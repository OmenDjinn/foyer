use super::*;
use crate::inputplumber::{Fake, Pad, State};
use crate::layout::{Activation, MouseBtn};
use crate::layout_apply::{Outcome, Report};
use crate::radial_client::Msg;
use std::cell::RefCell;

fn entry(label: &str, keys: &[&str]) -> MenuEntry {
    MenuEntry {
        label: label.into(),
        chord: keys.iter().map(|k| Target::Key((*k).into())).collect(),
    }
}

fn menu(n: usize, act: Activation) -> VirtualMenu {
    VirtualMenu {
        id: "m".into(),
        name: "Menu".into(),
        activation: act,
        entries: (0..n).map(|i| entry(&format!("e{i}"), &["KeyA"])).collect(),
        ..VirtualMenu::default()
    }
}

fn open(id: &str, down: bool) -> Ev {
    Ev::Open {
        id: id.into(),
        down,
    }
}

fn stick(x: f64, y: f64) -> Ev {
    Ev::Stick {
        x: Some(x),
        y: Some(y),
    }
}

/// the stick point (IP convention, y negative up) for clockwise angle `deg` from up
fn at(deg: f64, r: f64) -> (f64, f64) {
    let a = deg.to_radians();
    (r * a.sin(), -r * a.cos())
}

fn feed(m: &VirtualMenu, evs: &[(u64, Ev)], t0: Instant) -> (MState, Vec<Vec<Act>>) {
    let menus = [m.clone()];
    let mut st = MState::Closed;
    let mut all = Vec::new();
    for (ms, ev) in evs {
        let (s, a) = step(st, ev.clone(), t0 + Duration::from_millis(*ms), &menus);
        st = s;
        all.push(a);
    }
    (st, all)
}

#[test]
fn the_signal_names_are_parsed() {
    assert_eq!(parse_signal("lco_set_2", 1.0), Some(Signal::Set(2)));
    assert_eq!(parse_signal("lco_set_2", 0.0), None);
    assert_eq!(parse_signal("lco_set_x", 1.0), None);
    assert_eq!(
        parse_signal("lco_open_wheel", 1.0),
        Some(Signal::Menu(open("wheel", true)))
    );
    assert_eq!(
        parse_signal("lco_open_wheel", 0.0),
        Some(Signal::Menu(open("wheel", false)))
    );
    assert_eq!(parse_signal("lco_open_", 1.0), None);
    assert_eq!(
        parse_signal("lco_ms_x", -0.5),
        Some(Signal::Menu(Ev::Stick {
            x: Some(-0.5),
            y: None
        }))
    );
    assert_eq!(
        parse_signal("lco_ms_y", 0.25),
        Some(Signal::Menu(Ev::Stick {
            x: None,
            y: Some(0.25)
        }))
    );
    assert_eq!(parse_signal("lco_ms_x", f64::NAN), None);
    assert_eq!(
        parse_signal("lco_click", 1.0),
        Some(Signal::Menu(Ev::Click))
    );
    assert_eq!(parse_signal("lco_click", 0.0), None);
    assert_eq!(
        parse_signal("lco_cancel", 1.0),
        Some(Signal::Menu(Ev::Cancel))
    );
    assert_eq!(parse_signal("other", 1.0), None);
}

#[test]
fn sectors_for_2_4_8_and_12_entries() {
    for n in [2usize, 4, 8, 12] {
        let m = menu(n, Activation::Release);
        for k in 0..n {
            let deg = 360.0 * k as f64 / n as f64;
            assert_eq!(pick(&m, at(deg, 0.9), None), Some(k), "n={n} k={k}");
            // a little to either side stays in the slice
            let w = 360.0 / n as f64;
            assert_eq!(pick(&m, at(deg + w * 0.4, 0.9), None), Some(k));
            assert_eq!(pick(&m, at(deg - w * 0.4, 0.9), None), Some(k));
        }
    }
    // IP's y is negative up: up is slice 0, right is 1 of 4
    let m = menu(4, Activation::Release);
    assert_eq!(pick(&m, (0.0, -1.0), None), Some(0));
    assert_eq!(pick(&m, (1.0, 0.0), None), Some(1));
    assert_eq!(pick(&m, (0.0, 1.0), None), Some(2));
    assert_eq!(pick(&m, (-1.0, 0.0), None), Some(3));
}

#[test]
fn the_edge_between_slices_has_8_degrees_of_hysteresis() {
    let m = menu(4, Activation::Release);
    // the edge of 0 and 1 is at 45 degrees
    assert_eq!(pick(&m, at(46.0, 0.9), None), Some(1));
    assert_eq!(pick(&m, at(46.0, 0.9), Some(0)), Some(0));
    assert_eq!(pick(&m, at(52.0, 0.9), Some(0)), Some(0));
    assert_eq!(pick(&m, at(54.0, 0.9), Some(0)), Some(1));
    // the same the other way, across the top
    assert_eq!(pick(&m, at(-52.0, 0.9), Some(0)), Some(0));
    assert_eq!(pick(&m, at(-54.0, 0.9), Some(0)), Some(3));
}

#[test]
fn low_deflection_selects_nothing_with_a_cancel_zone() {
    let mut m = menu(4, Activation::Release);
    assert_eq!(pick(&m, at(90.0, 0.2), Some(1)), None);
    m.center_cancel = false;
    assert_eq!(pick(&m, at(90.0, 0.2), Some(1)), Some(1));
    assert_eq!(pick(&m, at(90.0, 0.2), None), None);
}

#[test]
fn a_quick_tap_shows_and_fires_nothing() {
    let t0 = Instant::now();
    let m = menu(4, Activation::Release);
    let (st, acts) = feed(
        &m,
        &[
            (0, open("m", true)),
            (20, stick(at(90.0, 1.0).0, at(90.0, 1.0).1)),
            (60, open("m", false)),
        ],
        t0,
    );
    assert_eq!(st, MState::Closed);
    assert!(acts.iter().all(|a| a.is_empty()), "{acts:?}");
}

#[test]
fn release_fires_the_selected_slice() {
    let t0 = Instant::now();
    let m = menu(4, Activation::Release);
    let (x, y) = at(90.0, 1.0);
    let (st, acts) = feed(
        &m,
        &[
            (0, open("m", true)),
            (150, Ev::Tick),
            (160, stick(x, y)),
            (400, open("m", false)),
        ],
        t0,
    );
    assert_eq!(st, MState::Closed);
    assert!(matches!(acts[1].as_slice(), [Act::OverlayOpen(s)] if s.entries.len() == 4));
    assert_eq!(acts[2], [Act::OverlaySel(Some(1))]);
    assert!(matches!(acts[3].as_slice(), [Act::OverlayFire(1), Act::Output(e)] if e.label == "e1"));
}

#[test]
fn selection_updates_are_sent_only_on_change() {
    let t0 = Instant::now();
    let m = menu(4, Activation::Release);
    let (_, acts) = feed(
        &m,
        &[
            (0, open("m", true)),
            (150, Ev::Tick),
            (160, stick(at(0.0, 1.0).0, at(0.0, 1.0).1)),
            (170, stick(at(5.0, 1.0).0, at(5.0, 1.0).1)),
            (180, stick(at(90.0, 1.0).0, at(90.0, 1.0).1)),
            (190, stick(0.0, 0.0)),
        ],
        t0,
    );
    assert_eq!(acts[2], [Act::OverlaySel(Some(0))]);
    assert!(acts[3].is_empty());
    assert_eq!(acts[4], [Act::OverlaySel(Some(1))]);
    assert_eq!(acts[5], [Act::OverlaySel(None)]);
}

#[test]
fn release_with_nothing_selected_is_a_cancel() {
    let t0 = Instant::now();
    let m = menu(4, Activation::Release);
    let (st, acts) = feed(
        &m,
        &[
            (0, open("m", true)),
            (150, Ev::Tick),
            (300, open("m", false)),
        ],
        t0,
    );
    assert_eq!(st, MState::Closed);
    assert_eq!(acts[2], [Act::OverlayClose]);
    assert!(!acts.iter().flatten().any(|a| matches!(a, Act::Output(_))));
}

#[test]
fn click_menus_fire_on_click_and_only_close_on_release() {
    let t0 = Instant::now();
    let m = menu(4, Activation::Click);
    let (x, y) = at(180.0, 1.0);
    let (st, acts) = feed(
        &m,
        &[
            (0, open("m", true)),
            (150, stick(x, y)),
            (200, Ev::Click),
            (210, open("m", false)),
        ],
        t0,
    );
    assert_eq!(st, MState::Closed);
    assert!(
        matches!(acts[2].as_slice(), [Act::OverlayFire(2), Act::Output(_)]),
        "{acts:?}"
    );
    assert!(acts[3].is_empty());
    // released without a click: closes, fires nothing
    let (st, acts) = feed(
        &m,
        &[
            (0, open("m", true)),
            (150, stick(x, y)),
            (400, open("m", false)),
        ],
        t0,
    );
    assert_eq!(st, MState::Closed);
    assert_eq!(acts[2], [Act::OverlayClose]);
    // a click with nothing selected stays open
    let (st, _) = feed(
        &m,
        &[(0, open("m", true)), (150, Ev::Tick), (200, Ev::Click)],
        t0,
    );
    assert!(matches!(st, MState::Open(_)));
    // a click on a release menu does nothing
    let r = menu(4, Activation::Release);
    let (st, acts) = feed(
        &r,
        &[(0, open("m", true)), (150, stick(x, y)), (200, Ev::Click)],
        t0,
    );
    assert!(matches!(st, MState::Open(_)));
    assert!(acts[2].is_empty());
}

#[test]
fn cancel_closes_without_firing() {
    let t0 = Instant::now();
    let m = menu(4, Activation::Release);
    let (x, y) = at(90.0, 1.0);
    let (st, acts) = feed(
        &m,
        &[
            (0, open("m", true)),
            (150, stick(x, y)),
            (200, Ev::Cancel),
            (300, open("m", false)),
        ],
        t0,
    );
    assert_eq!(st, MState::Closed);
    assert_eq!(acts[2], [Act::OverlayClose]);
    assert!(acts[3].is_empty());
}

#[test]
fn the_centre_cancels_and_a_menu_that_never_showed_closes_quietly() {
    let t0 = Instant::now();
    let m = menu(4, Activation::Release);
    let (x, y) = at(90.0, 1.0);
    // out to a slice and back to the centre: the release cancels
    let (_, acts) = feed(
        &m,
        &[
            (0, open("m", true)),
            (150, stick(x, y)),
            (200, stick(0.0, 0.0)),
            (300, open("m", false)),
        ],
        t0,
    );
    assert_eq!(acts[3], [Act::OverlayClose]);
    // aborted before it was shown: the overlay is not bothered
    let (st, acts) = feed(&m, &[(0, open("m", true)), (40, Ev::Abort)], t0);
    assert_eq!(st, MState::Closed);
    assert!(acts[1].is_empty());
}

#[test]
fn thirty_seconds_close_the_menu() {
    let t0 = Instant::now();
    let m = menu(4, Activation::Release);
    let (x, y) = at(90.0, 1.0);
    let (st, acts) = feed(
        &m,
        &[
            (0, open("m", true)),
            (150, stick(x, y)),
            (29_000, Ev::Tick),
            (30_000, Ev::Tick),
        ],
        t0,
    );
    assert_eq!(st, MState::Closed);
    assert!(acts[2].is_empty());
    assert_eq!(acts[3], [Act::OverlayClose]);
}

#[test]
fn abort_closes_and_a_dead_overlay_gives_up_only_blind() {
    let t0 = Instant::now();
    let m = menu(4, Activation::Release);
    let (x, y) = at(90.0, 1.0);
    let (st, acts) = feed(
        &m,
        &[(0, open("m", true)), (150, Ev::Tick), (200, Ev::Abort)],
        t0,
    );
    assert_eq!(st, MState::Closed);
    assert_eq!(acts[2], [Act::OverlayClose]);
    let (st, _) = feed(
        &m,
        &[
            (0, open("m", true)),
            (150, Ev::Tick),
            (3000, Ev::OverlayDead),
        ],
        t0,
    );
    assert_eq!(st, MState::Closed);
    let (st, _) = feed(
        &m,
        &[
            (0, open("m", true)),
            (150, stick(x, y)),
            (3000, Ev::OverlayDead),
        ],
        t0,
    );
    assert!(matches!(st, MState::Open(_)));
}

#[test]
fn a_release_in_closed_is_nothing_and_a_second_press_changes_nothing() {
    let t0 = Instant::now();
    let m = menu(4, Activation::Release);
    let (st, acts) = feed(
        &m,
        &[(0, open("m", false)), (10, Ev::Click), (20, Ev::Cancel)],
        t0,
    );
    assert_eq!(st, MState::Closed);
    assert!(acts.iter().all(|a| a.is_empty()));
    // unknown id and empty menus do not open
    let (st, _) = feed(&m, &[(0, open("zzz", true))], t0);
    assert_eq!(st, MState::Closed);
    let (st, _) = feed(&menu(0, Activation::Release), &[(0, open("m", true))], t0);
    assert_eq!(st, MState::Closed);
    // press again while open
    let (st1, _) = feed(&m, &[(0, open("m", true))], t0);
    let (st2, a) = feed(&m, &[(0, open("m", true)), (10, open("m", true))], t0);
    assert_eq!(st1, st2);
    assert!(a[1].is_empty());
}

// ---- the output ----

#[test]
fn a_chord_goes_out_in_order_and_comes_back_in_reverse() {
    let f = Fake::new(State::default());
    let chord = [
        Target::Key("KeyLeftCtrl".into()),
        Target::Key("KeyC".into()),
        Target::Mouse(MouseBtn::Left),
    ];
    output_chord(&f, "/c0", &chord, Duration::ZERO).unwrap();
    assert_eq!(
        f.sent(),
        [
            "/c0 Keyboard:KeyLeftCtrl down",
            "/c0 Keyboard:KeyC down",
            "/c0 Mouse:Button:Left down",
            "/c0 Mouse:Button:Left up",
            "/c0 Keyboard:KeyC up",
            "/c0 Keyboard:KeyLeftCtrl up",
        ]
    );
}

#[test]
fn a_failed_press_still_lets_go_of_what_went_down() {
    let f = Fake::new(State::default());
    f.set_fail_send(true);
    let chord = [Target::Key("KeyA".into()), Target::Key("KeyB".into())];
    assert!(output_chord(&f, "/c1", &chord, Duration::ZERO).is_err());
    // the press that failed may have arrived: it is released too, nothing stays held
    let sent = f.sent();
    assert!(
        sent.is_empty() || sent.last().unwrap().ends_with("up"),
        "{sent:?}"
    );
    f.set_fail_send(false);
    release_held(&f);
}

// ---- the engine ----

struct TestEnv {
    p: Fake,
    out: RefCell<Vec<Msg>>,
    menus: Vec<VirtualMenu>,
    sets: usize,
    cur: RefCell<usize>,
    applied: RefCell<Vec<(String, usize)>>,
    armed: RefCell<u32>,
    reach: bool,
    on: std::cell::Cell<bool>,
}

impl TestEnv {
    fn new(menus: Vec<VirtualMenu>) -> TestEnv {
        let p = Fake::new(State {
            managing: true,
            pads: vec![Pad {
                path: "/c0".into(),
                key: "eng-pad".into(),
                on: true,
                ..Pad::default()
            }],
        });
        p.set_dbus_paths(
            "/c0",
            &["/org/shadowblip/InputPlumber/devices/target/dbus0"],
        );
        TestEnv {
            p,
            out: RefCell::default(),
            menus,
            sets: 3,
            cur: RefCell::new(0),
            applied: RefCell::default(),
            armed: RefCell::new(0),
            reach: true,
            on: true.into(),
        }
    }
}

impl Env for TestEnv {
    fn plumber(&self) -> &dyn Plumber {
        &self.p
    }
    fn overlay(&self, m: &Msg) -> bool {
        self.out.borrow_mut().push(m.clone());
        self.reach
    }
    fn arm(&self) {
        *self.armed.borrow_mut() += 1;
    }
    fn output(&self) -> Option<String> {
        Some("DP-1".into())
    }
    fn overlay_on(&self) -> bool {
        self.on.get()
    }
    fn menus(&self, _: &str) -> Vec<VirtualMenu> {
        self.menus.clone()
    }
    fn set_count(&self, _: &str) -> usize {
        self.sets
    }
    fn current_set(&self, _: &str) -> usize {
        *self.cur.borrow()
    }
    fn apply_set(&self, k: &str, n: usize) -> Report {
        *self.cur.borrow_mut() = n;
        self.applied.borrow_mut().push((k.to_owned(), n));
        Report::Ran(Outcome::default())
    }
    fn pad_alive(&self, _: &str) -> bool {
        true
    }
}

fn pad_ref() -> PadRef {
    PadRef {
        key: "eng-pad".into(),
        path: "/c0".into(),
    }
}

fn sig(name: &str, v: f64) -> Signal {
    parse_signal(name, v).unwrap()
}

#[test]
fn the_engine_sends_the_menu_and_presses_the_entry_after_the_overlay_fire() {
    let env = TestEnv::new(vec![menu(4, Activation::Release)]);
    let mut e = Engine::new(Duration::ZERO, Instant::now());
    let t0 = Instant::now();
    let pad = pad_ref();
    e.signal(&env, &pad, sig("lco_open_m", 1.0), t0);
    assert_eq!(*env.armed.borrow(), 1);
    assert!(env.out.borrow().is_empty());
    let (x, y) = at(90.0, 1.0);
    e.signal(
        &env,
        &pad,
        sig("lco_ms_x", x),
        t0 + Duration::from_millis(150),
    );
    e.signal(
        &env,
        &pad,
        sig("lco_ms_y", y),
        t0 + Duration::from_millis(160),
    );
    e.signal(
        &env,
        &pad,
        sig("lco_open_m", 0.0),
        t0 + Duration::from_millis(400),
    );
    let out = env.out.borrow();
    assert!(matches!(&out[0], Msg::Open { output: Some(o), .. } if o == "DP-1"));
    assert_eq!(out[1], Msg::Sel(Some(1)));
    assert_eq!(out[2], Msg::Fire(1));
    assert_eq!(
        env.p.sent(),
        ["/c0 Keyboard:KeyA down", "/c0 Keyboard:KeyA up"]
    );
    assert!(!e.is_open());
}

#[test]
fn with_the_overlay_off_no_menu_opens_and_an_open_one_closes_without_typing() {
    let env = TestEnv::new(vec![menu(4, Activation::Release)]);
    env.on.set(false);
    let mut e = Engine::new(Duration::ZERO, Instant::now());
    let t0 = Instant::now();
    let pad = pad_ref();
    e.signal(&env, &pad, sig("lco_open_m", 1.0), t0);
    e.tick(&env, t0 + Duration::from_millis(200));
    e.signal(&env, &pad, sig("lco_open_m", 0.0), t0 + PEEK * 3);
    assert!(!e.is_open());
    assert_eq!(*env.armed.borrow(), 0, "no overlay process for it");
    assert!(env.out.borrow().is_empty() && env.p.sent().is_empty());
    // switched off while a menu is shown
    env.on.set(true);
    e.signal(&env, &pad, sig("lco_open_m", 1.0), t0);
    let (x, y) = at(90.0, 1.0);
    e.signal(&env, &pad, sig("lco_ms_x", x), t0 + PEEK * 2);
    e.signal(&env, &pad, sig("lco_ms_y", y), t0 + PEEK * 2);
    assert!(e.is_open() && !env.out.borrow().is_empty());
    env.on.set(false);
    e.abort(&env);
    assert!(!e.is_open());
    assert_eq!(env.out.borrow().last(), Some(&Msg::Close));
    e.signal(&env, &pad, sig("lco_open_m", 0.0), t0 + PEEK * 4);
    assert!(env.p.sent().is_empty(), "nothing is typed");
}

#[test]
fn a_neutral_stick_after_the_release_does_not_lose_the_pick() {
    let env = TestEnv::new(vec![menu(4, Activation::Release)]);
    let mut e = Engine::new(Duration::ZERO, Instant::now());
    let t0 = Instant::now();
    let pad = pad_ref();
    e.signal(&env, &pad, sig("lco_open_m", 1.0), t0);
    let (x, y) = at(90.0, 1.0);
    e.signal(
        &env,
        &pad,
        sig("lco_ms_x", x),
        t0 + Duration::from_millis(150),
    );
    e.signal(
        &env,
        &pad,
        sig("lco_ms_y", y),
        t0 + Duration::from_millis(160),
    );
    // IP: the release, then the layer pop's neutral, in the stream's order
    e.signal(
        &env,
        &pad,
        sig("lco_open_m", 0.0),
        t0 + Duration::from_millis(400),
    );
    e.signal(
        &env,
        &pad,
        sig("lco_ms_x", 0.0),
        t0 + Duration::from_millis(401),
    );
    e.signal(
        &env,
        &pad,
        sig("lco_ms_y", 0.0),
        t0 + Duration::from_millis(401),
    );
    assert_eq!(env.out.borrow()[2], Msg::Fire(1));
    assert_eq!(env.p.sent().len(), 2);
}

#[test]
fn an_unknown_menu_id_does_not_arm_the_overlay() {
    let env = TestEnv::new(vec![menu(4, Activation::Release)]);
    let mut e = Engine::new(Duration::ZERO, Instant::now());
    e.signal(&env, &pad_ref(), sig("lco_open_stale", 1.0), Instant::now());
    assert_eq!(*env.armed.borrow(), 0);
    assert!(!e.is_open());
    assert!(env.out.borrow().is_empty());
}

#[test]
fn a_quick_tap_in_the_engine_touches_nothing() {
    let env = TestEnv::new(vec![menu(4, Activation::Release)]);
    let mut e = Engine::new(Duration::ZERO, Instant::now());
    let t0 = Instant::now();
    e.signal(&env, &pad_ref(), sig("lco_open_m", 1.0), t0);
    e.signal(
        &env,
        &pad_ref(),
        sig("lco_open_m", 0.0),
        t0 + Duration::from_millis(50),
    );
    assert!(env.out.borrow().is_empty());
    assert!(env.p.sent().is_empty());
    assert!(!e.is_open());
}

#[test]
fn a_set_switch_loads_once_and_closes_an_open_menu_without_firing() {
    let env = TestEnv::new(vec![menu(4, Activation::Release)]);
    let mut e = Engine::new(Duration::ZERO, Instant::now());
    let t0 = Instant::now();
    let pad = pad_ref();
    e.signal(&env, &pad, sig("lco_open_m", 1.0), t0);
    let (x, y) = at(90.0, 1.0);
    e.signal(
        &env,
        &pad,
        sig("lco_ms_x", x),
        t0 + Duration::from_millis(150),
    );
    e.signal(
        &env,
        &pad,
        sig("lco_ms_y", y),
        t0 + Duration::from_millis(160),
    );
    e.signal(
        &env,
        &pad,
        sig("lco_set_2", 1.0),
        t0 + Duration::from_millis(200),
    );
    assert!(!e.is_open());
    assert_eq!(*env.applied.borrow(), [("eng-pad".to_owned(), 2)]);
    assert_eq!(env.out.borrow().last(), Some(&Msg::Close));
    assert!(env.p.sent().is_empty());
    // the same set again, a set that does not exist: nothing
    e.signal(&env, &pad, sig("lco_set_2", 1.0), t0);
    e.signal(&env, &pad, sig("lco_set_3", 1.0), t0);
    assert_eq!(env.applied.borrow().len(), 1);
}

#[test]
fn the_engine_closes_on_game_stop_pad_loss_and_a_dead_overlay() {
    let t0 = Instant::now();
    let (x, y) = at(90.0, 1.0);
    let go = |e: &mut Engine, env: &TestEnv| {
        let pad = pad_ref();
        e.signal(env, &pad, sig("lco_open_m", 1.0), t0);
        e.signal(
            env,
            &pad,
            sig("lco_ms_x", x),
            t0 + Duration::from_millis(150),
        );
        e.signal(
            env,
            &pad,
            sig("lco_ms_y", y),
            t0 + Duration::from_millis(160),
        );
    };
    // another pad's profile does not close it, this pad's does
    let env = TestEnv::new(vec![menu(4, Activation::Release)]);
    let mut e = Engine::new(Duration::ZERO, Instant::now());
    go(&mut e, &env);
    e.loaded(&env, "someone-else");
    assert!(e.is_open());
    e.loaded(&env, "eng-pad");
    assert!(!e.is_open());
    assert_eq!(env.out.borrow().last(), Some(&Msg::Close));
    // game stop
    let mut e = Engine::new(Duration::ZERO, Instant::now());
    go(&mut e, &env);
    e.abort(&env);
    assert!(!e.is_open());
    assert!(env.p.sent().is_empty());
    // a menu with nothing selected and no overlay: closes after 2 s
    let mut dead = TestEnv::new(vec![menu(4, Activation::Release)]);
    dead.reach = false;
    let mut e = Engine::new(Duration::ZERO, Instant::now());
    e.signal(&dead, &pad_ref(), sig("lco_open_m", 1.0), t0);
    e.signal(
        &dead,
        &pad_ref(),
        Signal::Menu(Ev::Tick),
        t0 + Duration::from_millis(150),
    );
    assert!(e.is_open());
    e.tick(&dead, Instant::now() + Duration::from_secs(3));
    assert!(!e.is_open());
    assert!(dead.p.sent().is_empty());
}

#[test]
fn a_menu_stays_open_while_somebody_elses_controller_comes_back() {
    let env = TestEnv::new(vec![menu(4, Activation::Release)]);
    let mut e = Engine::new(Duration::ZERO, Instant::now());
    let other = PadRef {
        key: "other".into(),
        path: "/c9".into(),
    };
    e.signal(&env, &pad_ref(), sig("lco_open_m", 1.0), Instant::now());
    e.controller_back(&env, &[other.clone(), pad_ref()]);
    assert!(e.is_open());
    // the controller of the menu went in the meantime
    e.controller_back(&env, &[other]);
    assert!(!e.is_open());
    assert!(env.p.sent().is_empty());
}

#[test]
fn a_neutral_stick_before_the_release_does_not_lose_the_pick() {
    // IP pops the layer (neutral stick) first and reports the release after
    let env = TestEnv::new(vec![menu(4, Activation::Release)]);
    let mut e = Engine::new(Duration::ZERO, Instant::now());
    let t0 = Instant::now();
    let pad = pad_ref();
    e.signal(&env, &pad, sig("lco_open_m", 1.0), t0);
    let (x, y) = at(90.0, 1.0);
    let ms = |e: &mut Engine, n: &str, v: f64, ms: u64| {
        e.signal(&env, &pad, sig(n, v), t0 + Duration::from_millis(ms));
    };
    ms(&mut e, "lco_ms_x", x, 150);
    ms(&mut e, "lco_ms_y", y, 160);
    ms(&mut e, "lco_ms_x", 0.0, 400);
    ms(&mut e, "lco_ms_y", 0.0, 400);
    ms(&mut e, "lco_open_m", 0.0, 402);
    assert!(env.out.borrow().contains(&Msg::Fire(1)));
    assert_eq!(env.p.sent().len(), 2);
}

#[test]
fn a_stick_let_home_well_before_the_release_still_cancels() {
    let env = TestEnv::new(vec![menu(4, Activation::Release)]);
    let mut e = Engine::new(Duration::ZERO, Instant::now());
    let t0 = Instant::now();
    let pad = pad_ref();
    e.signal(&env, &pad, sig("lco_open_m", 1.0), t0);
    let (x, y) = at(90.0, 1.0);
    for (n, v, t) in [
        ("lco_ms_x", x, 150),
        ("lco_ms_y", y, 160),
        ("lco_ms_x", 0.0, 400),
        ("lco_ms_y", 0.0, 400),
        ("lco_open_m", 0.0, 700),
    ] {
        e.signal(&env, &pad, sig(n, v), t0 + Duration::from_millis(t));
    }
    assert!(!env.out.borrow().iter().any(|m| matches!(m, Msg::Fire(_))));
    assert!(env.p.sent().is_empty());
}

#[test]
fn a_stick_pushed_before_the_opener_is_the_first_position() {
    // IP replays the stick when the layer comes on, before it reports the opener, and sends no more
    let env = TestEnv::new(vec![menu(4, Activation::Release)]);
    let mut e = Engine::new(Duration::ZERO, Instant::now());
    let t0 = Instant::now();
    let pad = pad_ref();
    let (x, y) = at(180.0, 1.0);
    e.signal(&env, &pad, sig("lco_ms_x", x), t0);
    e.signal(&env, &pad, sig("lco_ms_y", y), t0);
    e.signal(&env, &pad, sig("lco_open_m", 1.0), t0);
    let MState::Open(o) = e.state() else {
        panic!("not open")
    };
    assert_eq!(o.sel, Some(2));
    e.signal(
        &env,
        &pad,
        sig("lco_open_m", 0.0),
        t0 + Duration::from_millis(300),
    );
    assert!(env.out.borrow().contains(&Msg::Fire(2)));
}

#[test]
fn an_entry_the_pad_has_no_target_for_is_not_sent() {
    let mut m = menu(4, Activation::Release);
    m.entries[1].chord = vec![Target::Mouse(MouseBtn::Left)];
    let env = TestEnv::new(vec![m]);
    env.p.set_target_types("/c0", &["xb360"]);
    let mut e = Engine::new(Duration::ZERO, Instant::now());
    let t0 = Instant::now();
    let pad = pad_ref();
    e.signal(&env, &pad, sig("lco_open_m", 1.0), t0);
    let (x, y) = at(90.0, 1.0);
    e.signal(
        &env,
        &pad,
        sig("lco_ms_x", x),
        t0 + Duration::from_millis(150),
    );
    e.signal(
        &env,
        &pad,
        sig("lco_ms_y", y),
        t0 + Duration::from_millis(160),
    );
    e.signal(
        &env,
        &pad,
        sig("lco_open_m", 0.0),
        t0 + Duration::from_millis(300),
    );
    assert!(env.p.sent().is_empty());
    // with a mouse target it goes out
    env.p.set_target_types("/c0", &["xb360", "mouse"]);
    e.signal(&env, &pad, sig("lco_open_m", 1.0), t0);
    e.signal(
        &env,
        &pad,
        sig("lco_ms_x", x),
        t0 + Duration::from_millis(150),
    );
    e.signal(
        &env,
        &pad,
        sig("lco_ms_y", y),
        t0 + Duration::from_millis(160),
    );
    e.signal(
        &env,
        &pad,
        sig("lco_open_m", 0.0),
        t0 + Duration::from_millis(300),
    );
    assert_eq!(env.p.sent().len(), 2);
}

#[test]
fn the_two_axes_of_the_stick_are_taken_as_one_position() {
    let (t, rx) = mpsc::channel();
    let sg = |n: &str, v: f64| In::Signal {
        path: "/t0".into(),
        name: n.into(),
        value: v,
    };
    let mut later = VecDeque::new();
    t.send(sg("lco_ms_y", -0.5)).unwrap();
    let m = pair_stick(sg("lco_ms_x", 0.25), &rx, &mut later);
    assert!(matches!(m, In::Stick { x: Some(x), y: Some(y), .. } if x == 0.25 && y == -0.5));
    assert!(later.is_empty());
    // an unrelated message in between is kept, in order, and the stick goes on alone
    t.send(sg("lco_open_m", 0.0)).unwrap();
    let m = pair_stick(sg("lco_ms_x", 0.25), &rx, &mut later);
    assert!(matches!(
        m,
        In::Stick {
            x: Some(_),
            y: None,
            ..
        }
    ));
    assert_eq!(later.len(), 1);
    // nothing else comes: it does not wait for long
    let t1 = Instant::now();
    let _ = pair_stick(sg("lco_ms_y", 0.1), &rx, &mut VecDeque::new());
    assert!(t1.elapsed() < Duration::from_millis(100));
    // a message that is not a stick passes untouched
    assert!(matches!(
        pair_stick(sg("lco_click", 1.0), &rx, &mut later),
        In::Signal { .. }
    ));
}

#[test]
fn what_a_dead_console_left_held_is_let_go_by_the_next() {
    let dir = std::env::temp_dir().join(format!("lco-held-{}", std::process::id()));
    let file = dir.join("held-keys.txt");
    write_held(
        &file,
        &[
            ("/c0".into(), "Keyboard:KeyW".into()),
            ("/c0".into(), "Mouse:Button:Left".into()),
        ],
    );
    let p = Fake::new(State::default());
    recover_held_from(&p, &file);
    assert_eq!(
        p.sent(),
        ["/c0 Mouse:Button:Left up", "/c0 Keyboard:KeyW up"]
    );
    assert!(!file.exists());
    write_held(&file, &[]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn events_of_a_pad_that_is_not_the_menus_owner_are_ignored() {
    let env = TestEnv::new(vec![menu(4, Activation::Release)]);
    let mut e = Engine::new(Duration::ZERO, Instant::now());
    let t0 = Instant::now();
    e.signal(&env, &pad_ref(), sig("lco_open_m", 1.0), t0);
    let other = PadRef {
        key: "other".into(),
        path: "/c9".into(),
    };
    e.signal(
        &env,
        &other,
        sig("lco_open_m", 0.0),
        t0 + Duration::from_millis(300),
    );
    assert!(e.is_open());
}

#[test]
fn a_chord_has_no_single_event_name() {
    let c = Target::Chord(vec![Target::Key("KeyW".into()), Target::Key("KeyA".into())]);
    assert_eq!(event_name(&c), None);
}
