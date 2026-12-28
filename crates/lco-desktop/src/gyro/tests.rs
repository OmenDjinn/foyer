//! Unit tests of the gyro worker (the pure helpers and the state machine over a fake bus).

use super::bus::*;
use super::pure::*;
use super::*;
use crate::inputplumber::{Pad, pad_key};
use crate::layout::{GameLayouts, Gate, GyroCfg, GyroMode, Layouts, PlayerLayout, Space};
use crate::layout_apply::Active;
use lco_core::pad_combo::PadButton as P;
use lco_gyro::{Mode as EngineMode, Sample, Space as EngineSpace};
use std::collections::HashSet;
use std::sync::Arc;

fn caps(all: bool) -> SensorCaps {
    SensorCaps {
        accel_prop: true,
        abs_mask: if all { 0b11_1111 } else { 0b00_0111 },
        msc_timestamp: true,
        res: [8192, 8192, 8192, 1024, 1024, 1024],
    }
}

#[test]
fn classifies_motion_nodes() {
    assert!(is_motion(&caps(true)));
    assert!(!is_motion(&caps(false)), "only the accelerometer axes");
    let mut c = caps(true);
    c.accel_prop = false;
    assert!(!is_motion(&c), "a gamepad with six axes is not a sensor");
    let mut c = caps(true);
    c.msc_timestamp = false;
    assert!(!is_motion(&c));
    // extra axes bits (a gamepad's hat) do not matter
    let mut c = caps(true);
    c.abs_mask = 0xff;
    assert!(is_motion(&c));
}

#[test]
fn units_from_resolution_and_fallback() {
    let u = units([8192, 8192, 8192, 1024, 1024, 1024]);
    assert!(!u.fallback);
    assert_eq!(u.gyro, [1024.0; 3]);
    let u = units([0, 0, 0, 0, 0, 0]);
    assert!(u.fallback);
    assert_eq!(
        (u.accel, u.gyro),
        ([FALLBACK_ACCEL_RES; 3], [FALLBACK_GYRO_RES; 3])
    );
    // per axis
    let u = units([4096, 0, -1, 2000, 1024, 0]);
    assert_eq!(u.accel, [4096.0, FALLBACK_ACCEL_RES, FALLBACK_ACCEL_RES]);
    assert_eq!(u.gyro, [2000.0, 1024.0, FALLBACK_GYRO_RES]);
}

#[test]
fn dt_wraps() {
    assert!((dt_seconds(1000, 5000) - 0.004).abs() < 1e-9);
    assert!(
        (dt_seconds(u32::MAX - 1999, 2000) - 0.004).abs() < 1e-6,
        "across the wrap"
    );
    assert_eq!(dt_seconds(7, 7), 0.0);
}

fn report(d: &mut Decoder, ts: u32, gyro_y: i32) -> Option<Sample> {
    d.event(EV_ABS, 4, gyro_y);
    d.event(EV_MSC, MSC_TIMESTAMP, ts as i32);
    d.event(EV_SYN, SYN_REPORT, 0)
}

#[test]
fn decoder_makes_samples_with_units_and_dt() {
    let mut d = Decoder::new(
        units(
            [8192; 3]
                .iter()
                .chain([1024; 3].iter())
                .copied()
                .collect::<Vec<_>>()
                .try_into()
                .unwrap(),
        ),
        [0, 8192, 0, 0, 0, 0],
    );
    assert!(
        report(&mut d, 1_000, 0).is_none(),
        "the first report only starts the clock"
    );
    let s = report(&mut d, 5_000, 2048).unwrap();
    assert!((s.dt - 0.004).abs() < 1e-9);
    assert_eq!(s.gyro_dps, [0.0, 2.0, 0.0]);
    assert_eq!(s.accel_g, [0.0, 1.0, 0.0]);
    // a report without a timestamp gives nothing and does not move the clock
    d.event(EV_ABS, 4, 1);
    assert!(d.event(EV_SYN, SYN_REPORT, 0).is_none());
    let s = report(&mut d, 9_000, 0).unwrap();
    assert!((s.dt - 0.004).abs() < 1e-9);
    // a drop restarts the clock
    d.event(EV_SYN, SYN_DROPPED, 0);
    assert!(report(&mut d, 20_000, 0).is_none());
    assert!(report(&mut d, 24_000, 0).is_some());
}

#[test]
fn coalescer_stick_rules() {
    let mut c = Coalescer::default();
    assert_eq!(
        c.stick(0.0, 0.0, 0.0),
        None,
        "zero while zero sends nothing"
    );
    assert_eq!(c.stick(1.0, 0.5, 0.0), Some((0.5, 0.0)));
    assert_eq!(c.stick(1.004, 0.9, 0.0), None, "not faster than 125 Hz");
    assert_eq!(
        c.stick(1.009, 0.5005, 0.0),
        None,
        "a change below 0.002 is not sent"
    );
    assert_eq!(c.stick(1.010, 0.504, 0.0), Some((0.504, 0.0)));
    assert_eq!(c.stick(1.050, 0.504, 0.0), None);
    assert_eq!(
        c.stick(1.120, 0.504, 0.0),
        Some((0.504, 0.0)),
        "kept alive before IP's 250 ms timeout"
    );
    // zero goes at once, once
    assert_eq!(c.stick(1.121, 0.0, 0.0), Some((0.0, 0.0)));
    assert_eq!(c.stick(1.200, 0.0, 0.0), None);
    // reset gives the zero only when an offset is out
    assert_eq!(c.stick(2.0, 0.0, 0.3), Some((0.0, 0.3)));
    assert!(c.offset_out());
    assert_eq!(c.zero(), Some((0.0, 0.0)));
    assert_eq!(c.zero(), None);
}

#[test]
fn coalescer_mouse_collects_between_sends() {
    let mut c = Coalescer::default();
    assert_eq!(c.mouse(1.000, 2, -1), Some((2, -1)));
    assert_eq!(c.mouse(1.004, 3, 0), None);
    assert_eq!(c.mouse(1.006, 1, 1), None);
    assert_eq!(
        c.mouse(1.009, 0, 0),
        Some((4, 1)),
        "the pixels of the gap go together"
    );
    assert_eq!(c.mouse(1.020, 0, 0), None, "nothing to send");
    c.mouse(1.021, 5, 5);
    c.zero();
    assert_eq!(c.mouse(1.100, 0, 0), None, "zero drops what was collected");
}

fn pad(n: u32, key: &str) -> Pad {
    Pad {
        path: format!("/org/shadowblip/InputPlumber/CompositeDevice{n}"),
        name: "Pad".into(),
        key: key.into(),
        on: true,
        wireless: true,
        rumble: true,
        ..Pad::default()
    }
}

#[test]
fn node_key_matches_the_pad_key() {
    let k = node_key(0x054c, 0x0ce6, "aa:bb:cc:dd:ee:ff", "ignored");
    assert_eq!(k, "054c:0ce6@aa:bb:cc:dd:ee:ff");
    assert_eq!(
        node_key(0x054c, 0x0ce6, "", "usb-0000/input3"),
        "054c:0ce6@usb-0000/input3"
    );
    // exactly what the pad side builds from IP's strings
    assert_eq!(k, pad_key("054C", " 0ce6", "aa:bb:cc:dd:ee:ff", "x"));
}

#[test]
fn pairs_nodes_with_pads_and_numbers_duplicates() {
    let pads = vec![
        pad(1, "054c:0ce6@m1"),
        pad(2, "054c:0ce6@m1#2"),
        pad(3, "045e:028e@x"),
    ];
    let nodes = vec![
        ("/dev/input/event12".to_owned(), "054c:0ce6@m1".to_owned()),
        ("/dev/input/event9".to_owned(), "054c:0ce6@m1".to_owned()),
        (
            "/dev/input/event40".to_owned(),
            "1209:0001@nobody".to_owned(),
        ),
    ];
    let m = pair(&nodes, &pads);
    assert_eq!(
        m["/dev/input/event9"], "054c:0ce6@m1",
        "event9 sorts before event12"
    );
    assert_eq!(m["/dev/input/event12"], "054c:0ce6@m1#2");
    assert!(!m.contains_key("/dev/input/event40"), "a node of no pad");
}

#[test]
fn pairs_by_phys_without_the_input_number() {
    let pads = vec![pad(1, "054c:05c4@usb-1/input0")];
    let nodes = vec![(
        "/dev/input/event5".to_owned(),
        "054c:05c4@usb-1/input2".to_owned(),
    )];
    assert_eq!(
        pair(&nodes, &pads)["/dev/input/event5"],
        "054c:05c4@usb-1/input0"
    );
    // two pads with that stem: ambiguous, no pairing
    let pads = vec![
        pad(1, "054c:05c4@usb-1/input0"),
        pad(2, "054c:05c4@usb-1/input1"),
    ];
    assert!(pair(&nodes, &pads).is_empty());
}

fn mouse_cfg() -> GyroCfg {
    GyroCfg {
        mode: GyroMode::Mouse,
        enable: Gate::Hold(P::Lt),
        smoothing_ms: 0,
        ..GyroCfg::default()
    }
}

fn lay_with(g: Option<GyroCfg>) -> Layouts {
    let mut l = Layouts::default();
    l.games.insert(
        "steam:1".into(),
        GameLayouts {
            name: "G".into(),
            players: [(
                "054c:0ce6@m1".to_owned(),
                PlayerLayout {
                    gyro: g,
                    ..Default::default()
                },
            )]
            .into(),
            ..Default::default()
        },
    );
    l
}

#[test]
fn activation_rule() {
    let lay = lay_with(Some(mouse_cfg()));
    let on = Active {
        game: Some("steam:1".into()),
        ui_front: false,
        overlay_open: false,
    };
    assert!(wanted(&on, &lay, "054c:0ce6@m1", 0).is_some());
    assert!(
        wanted(
            &Active {
                ui_front: true,
                ..on.clone()
            },
            &lay,
            "054c:0ce6@m1",
            0
        )
        .is_none(),
        "console in front"
    );
    assert!(
        wanted(
            &Active {
                overlay_open: true,
                ..on.clone()
            },
            &lay,
            "054c:0ce6@m1",
            0
        )
        .is_none(),
        "overlay open"
    );
    assert!(
        wanted(
            &Active {
                game: None,
                ..on.clone()
            },
            &lay,
            "054c:0ce6@m1",
            0
        )
        .is_none(),
        "no game"
    );
    assert!(
        wanted(
            &Active {
                game: Some("steam:2".into()),
                ..on.clone()
            },
            &lay,
            "054c:0ce6@m1",
            0
        )
        .is_none(),
        "another game, no layout"
    );
    assert!(wanted(&on, &lay, "other", 3).is_none(), "another pad");
    let off = lay_with(Some(GyroCfg {
        mode: GyroMode::Off,
        ..mouse_cfg()
    }));
    assert!(wanted(&on, &off, "054c:0ce6@m1", 0).is_none(), "mode Off");
    assert!(
        wanted(&on, &lay_with(None), "054c:0ce6@m1", 0).is_none(),
        "no gyro in the layout"
    );
}

#[test]
fn gate_names() {
    assert_eq!(gate_args(&Gate::Always), (1, String::new()));
    assert_eq!(gate_args(&Gate::Hold(P::Lt)), (2, "LeftTrigger".into()));
    assert_eq!(gate_args(&Gate::Toggle(P::Rb)), (3, "RightBumper".into()));
}

#[test]
fn engine_config_maps_the_layout() {
    let g = GyroCfg {
        mode: GyroMode::Stick,
        sens: 2.0,
        stick_max_dps: 360.0,
        smoothing_ms: 30,
        invert_y: true,
        space: Space::Local,
        ..GyroCfg::default()
    };
    let c = engine_config(&g);
    assert_eq!((c.mode, c.space), (EngineMode::Stick, EngineSpace::Local));
    assert_eq!(c.stick_max_dps, 180.0);
    assert_eq!((c.smoothing_ms, c.invert_y), (30.0, true));
    assert_eq!(
        engine_config(&GyroCfg {
            sens: f32::NAN,
            ..g
        })
        .sens,
        1.0
    );
}

// ---- the state machine over a fake bus

#[derive(Clone)]
struct FakeBus {
    log: Arc<Mutex<Vec<(String, Call, bool)>>>,
    owner: Arc<Mutex<String>>,
    patched: Arc<Mutex<bool>>,
    deny: Arc<Mutex<bool>>,
    probe_fails: Arc<Mutex<bool>>,
    probes: Arc<Mutex<u32>>,
}

impl FakeBus {
    fn new() -> FakeBus {
        FakeBus {
            log: Default::default(),
            owner: Arc::new(Mutex::new(":1.10".into())),
            patched: Arc::new(Mutex::new(true)),
            deny: Default::default(),
            probe_fails: Default::default(),
            probes: Default::default(),
        }
    }
    fn calls(&self) -> Vec<(Call, bool)> {
        self.log
            .lock()
            .unwrap()
            .iter()
            .map(|(_, c, r)| (c.clone(), *r))
            .collect()
    }
    fn clear(&self) {
        self.log.lock().unwrap().clear();
    }
}

impl GyroBus for FakeBus {
    fn owner(&self) -> Result<String, String> {
        let o = self.owner.lock().unwrap().clone();
        if o.is_empty() {
            Err("no bus".into())
        } else {
            Ok(o)
        }
    }
    fn has_methods(&self, _: &str) -> Result<bool, String> {
        *self.probes.lock().unwrap() += 1;
        if *self.probe_fails.lock().unwrap() {
            return Err("busy".into());
        }
        Ok(*self.patched.lock().unwrap())
    }
    fn send(&self, path: &str, call: &Call, reply: bool) -> Result<(), String> {
        self.log
            .lock()
            .unwrap()
            .push((path.to_owned(), call.clone(), reply));
        if reply && *self.deny.lock().unwrap() {
            return Err("org.freedesktop.DBus.Error.AccessDenied".into());
        }
        Ok(())
    }
}

fn setup() -> (Core<FakeBus>, FakeBus, Vec<Pad>, HashSet<String>) {
    let bus = FakeBus::new();
    let mut core = Core::new(bus.clone());
    core.check_owner();
    let pads = vec![pad(1, "054c:0ce6@m1")];
    let motion: HashSet<String> = ["054c:0ce6@m1".to_owned()].into();
    (core, bus, pads, motion)
}

/// Feeds `secs` of samples at 250 Hz with a constant yaw rate (deg/s); returns the time reached.
fn run_samples(core: &mut Core<FakeBus>, key: &str, t0: f64, secs: f64, yaw_dps: f32) -> f64 {
    let n = (secs * 250.0) as usize;
    for i in 0..n {
        let s = Sample {
            gyro_dps: [0.0, yaw_dps, 0.0],
            accel_g: [0.0, 1.0, 0.0],
            dt: 0.004,
        };
        core.feed(key, s, t0 + i as f64 * 0.004);
    }
    t0 + secs
}

#[test]
fn activation_sends_the_gate_once_with_reply_then_moves_the_mouse() {
    let (mut core, bus, pads, motion) = setup();
    let cfg = mouse_cfg();
    core.apply(&pads, &motion, &|_, _| Some(cfg.clone()));
    core.apply(&pads, &motion, &|_, _| Some(cfg.clone()));
    assert_eq!(
        bus.calls(),
        vec![(
            Call::Gate {
                mode: 2,
                button: "LeftTrigger".into()
            },
            true
        )],
        "once, with a reply"
    );
    assert!(core.listening("054c:0ce6@m1"));
    assert_eq!(core.status.patched_ip, Some(true));
    let t = run_samples(&mut core, "054c:0ce6@m1", 0.0, 3.5, 0.0);
    bus.clear();
    run_samples(&mut core, "054c:0ce6@m1", t, 0.5, 90.0);
    let calls = bus.calls();
    assert!(!calls.is_empty());
    assert!(
        calls
            .iter()
            .all(|(c, reply)| matches!(c, Call::Mouse { .. }) && !reply),
        "later calls are no-reply mouse moves"
    );
    // 0.5 s at 90 dps (player space), sens 1 = 10 px per degree: about 450 px, x only
    let (sx, sy) = calls.iter().fold((0.0, 0.0), |a, (c, _)| match c {
        Call::Mouse { dx, dy } => (a.0 + dx, a.1 + dy),
        _ => a,
    });
    assert!((sx.abs() - 450.0).abs() < 25.0, "dx {sx}");
    assert!(sy.abs() < 5.0, "dy {sy}");
    // at most 125 per second
    assert!(calls.len() <= 63, "{} sends in 0.5 s", calls.len());
}

#[test]
fn stick_mode_sends_offsets_and_zero_on_deactivate() {
    let (mut core, bus, pads, motion) = setup();
    let cfg = GyroCfg {
        mode: GyroMode::Stick,
        enable: Gate::Always,
        smoothing_ms: 0,
        stick_deadzone: 0.0,
        ..GyroCfg::default()
    };
    core.apply(&pads, &motion, &|_, _| Some(cfg.clone()));
    let t = run_samples(&mut core, "054c:0ce6@m1", 0.0, 3.5, 0.0);
    bus.clear();
    run_samples(&mut core, "054c:0ce6@m1", t, 0.3, 90.0);
    let calls = bus.calls();
    assert!(calls.iter().all(|(c, _)| matches!(c, Call::Offset { .. })));
    let Some((Call::Offset { x, .. }, _)) = calls.last() else {
        panic!("no offsets")
    };
    assert!(x.abs() > 0.2, "x {x}");
    bus.clear();
    core.apply(&pads, &motion, &|_, _| None);
    assert_eq!(
        bus.calls(),
        vec![
            (Call::Offset { x: 0.0, y: 0.0 }, false),
            (
                Call::Gate {
                    mode: 0,
                    button: String::new()
                },
                false
            )
        ],
        "zero offset first, then the gate off"
    );
    assert!(!core.listening("054c:0ce6@m1"));
    // nothing more is sent while off
    bus.clear();
    core.apply(&pads, &motion, &|_, _| None);
    run_samples(&mut core, "054c:0ce6@m1", 10.0, 0.1, 90.0);
    assert!(bus.calls().is_empty());
}

#[test]
fn nothing_is_sent_for_a_pad_that_never_had_gyro() {
    let (mut core, bus, pads, motion) = setup();
    core.apply(&pads, &motion, &|_, _| None);
    assert!(bus.calls().is_empty());
    assert!(!core.any_active());
}

#[test]
fn unpatched_ip_gets_no_calls_and_is_flagged() {
    let (mut core, bus, pads, motion) = setup();
    *bus.patched.lock().unwrap() = false;
    core.apply(&pads, &motion, &|_, _| Some(mouse_cfg()));
    assert!(bus.calls().is_empty());
    assert!(!core.listening("054c:0ce6@m1"));
    assert_eq!(core.status.patched_ip, Some(false));
}

#[test]
fn a_refusal_stops_sending_and_is_remembered() {
    let (mut core, bus, pads, motion) = setup();
    *bus.deny.lock().unwrap() = true;
    core.apply(&pads, &motion, &|_, _| Some(mouse_cfg()));
    core.apply(&pads, &motion, &|_, _| Some(mouse_cfg()));
    assert_eq!(bus.calls().len(), 1, "no retry storm");
    assert!(
        core.status
            .error
            .as_deref()
            .unwrap()
            .contains("AccessDenied")
    );
    assert!(!core.listening("054c:0ce6@m1"));
    // another config tries again (the user may have fixed polkit)
    *bus.deny.lock().unwrap() = false;
    core.apply(&pads, &motion, &|_, _| {
        Some(GyroCfg {
            sens: 2.0,
            ..mouse_cfg()
        })
    });
    assert!(core.listening("054c:0ce6@m1"));
}

#[test]
fn config_change_updates_the_gate_only_when_it_changed() {
    let (mut core, bus, pads, motion) = setup();
    core.apply(&pads, &motion, &|_, _| Some(mouse_cfg()));
    bus.clear();
    core.apply(&pads, &motion, &|_, _| {
        Some(GyroCfg {
            sens: 3.0,
            ..mouse_cfg()
        })
    });
    assert!(bus.calls().is_empty(), "same gate, no call");
    core.apply(&pads, &motion, &|_, _| {
        Some(GyroCfg {
            enable: Gate::Toggle(P::Rb),
            ..mouse_cfg()
        })
    });
    assert_eq!(
        bus.calls(),
        vec![(
            Call::Gate {
                mode: 3,
                button: "RightBumper".into()
            },
            false
        )]
    );
}

#[test]
fn an_inputplumber_restart_sends_the_gate_again() {
    let (mut core, bus, pads, motion) = setup();
    core.apply(&pads, &motion, &|_, _| Some(mouse_cfg()));
    bus.clear();
    *bus.owner.lock().unwrap() = ":1.77".into();
    core.check_owner();
    core.apply(&pads, &motion, &|_, _| Some(mouse_cfg()));
    assert_eq!(
        bus.calls(),
        vec![(
            Call::Gate {
                mode: 2,
                button: "LeftTrigger".into()
            },
            true
        )]
    );
    // a new composite path (pad replugged) does too
    bus.clear();
    let mut moved = pads.clone();
    moved[0].path = "/org/shadowblip/InputPlumber/CompositeDevice9".into();
    core.apply(&moved, &motion, &|_, _| Some(mouse_cfg()));
    let log = bus.log.lock().unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].0, "/org/shadowblip/InputPlumber/CompositeDevice9");
}

#[test]
fn a_pad_turned_off_for_games_is_not_driven() {
    let (mut core, bus, mut pads, motion) = setup();
    pads[0].on = false;
    core.apply(&pads, &motion, &|_, _| Some(mouse_cfg()));
    assert!(bus.calls().is_empty());
}

#[test]
fn pad_status_lists_the_pads_with_a_sensor() {
    let (mut core, _bus, mut pads, motion) = setup();
    pads.push(pad(2, "045e:028e@x"));
    core.apply(&pads, &motion, &|_, _| None);
    assert_eq!(core.status.motion_pads, vec!["054c:0ce6@m1".to_owned()]);
}

#[test]
fn a_failed_introspection_is_not_retried_at_once() {
    let (mut core, bus, pads, motion) = setup();
    *bus.probe_fails.lock().unwrap() = true;
    for _ in 0..10 {
        core.apply(&pads, &motion, &|_, _| Some(mouse_cfg()));
    }
    assert_eq!(*bus.probes.lock().unwrap(), 1);
    assert!(!core.listening("054c:0ce6@m1"));
}

#[test]
fn a_pad_that_goes_is_switched_off_before_it_is_forgotten() {
    let (mut core, bus, pads, motion) = setup();
    let cfg = GyroCfg {
        mode: GyroMode::Stick,
        enable: Gate::Always,
        smoothing_ms: 0,
        stick_deadzone: 0.0,
        ..GyroCfg::default()
    };
    core.apply(&pads, &motion, &|_, _| Some(cfg.clone()));
    let t = run_samples(&mut core, "054c:0ce6@m1", 0.0, 3.5, 0.0);
    run_samples(&mut core, "054c:0ce6@m1", t, 0.3, 90.0);
    bus.clear();
    core.apply(&[], &HashSet::new(), &|_, _| None);
    let calls = bus.calls();
    assert!(
        calls
            .iter()
            .any(|(c, _)| matches!(c, Call::Gate { mode: 0, .. })),
        "{calls:?}"
    );
    assert!(
        calls
            .iter()
            .any(|(c, _)| matches!(c, Call::Offset { x, y } if *x == 0.0 && *y == 0.0)),
        "{calls:?}"
    );
    assert!(
        core.status.motion_pads.is_empty(),
        "status follows the pads"
    );
    assert!(!core.listening("054c:0ce6@m1"));
}

#[test]
fn a_failed_owner_read_keeps_the_runs() {
    let (mut core, bus, pads, motion) = setup();
    core.apply(&pads, &motion, &|_, _| Some(mouse_cfg()));
    bus.clear();
    *bus.owner.lock().unwrap() = String::new();
    // FakeBus reports an empty owner as a failed read
    core.check_owner();
    core.apply(&pads, &motion, &|_, _| Some(mouse_cfg()));
    assert!(bus.calls().is_empty(), "no new gate: {:?}", bus.calls());
    assert!(core.listening("054c:0ce6@m1"));
}

#[test]
fn the_refusal_is_forgotten_when_the_retry_works() {
    let (mut core, bus, pads, motion) = setup();
    *bus.deny.lock().unwrap() = true;
    core.apply(&pads, &motion, &|_, _| Some(mouse_cfg()));
    assert!(core.status.error.is_some());
    *bus.deny.lock().unwrap() = false;
    let other = GyroCfg {
        enable: Gate::Always,
        ..mouse_cfg()
    };
    core.apply(&pads, &motion, &|_, _| Some(other.clone()));
    assert_eq!(core.status.error, None);
    assert!(core.listening("054c:0ce6@m1"));
    // and an InputPlumber restart clears it too
    *bus.deny.lock().unwrap() = true;
    *bus.owner.lock().unwrap() = ":1.99".into();
    core.check_owner();
    core.apply(&pads, &motion, &|_, _| Some(mouse_cfg()));
    assert!(core.status.error.is_some());
    *bus.owner.lock().unwrap() = ":1.100".into();
    core.check_owner();
    assert_eq!(core.status.error, None);
}
