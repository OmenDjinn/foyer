use super::*;
use std::io::Write;

const SEC: Duration = Duration::from_secs(1);

fn at(s: u64) -> Duration {
    Duration::from_secs(s)
}

#[test]
fn xbox_style_face_buttons_keep_their_place() {
    let mut d = Decoder::new(false, &[]);
    assert!(d.feed(EV_KEY, 0x133, 1));
    assert_eq!(d.sample().buttons, BIT_X);
    d.feed(EV_KEY, 0x134, 1);
    assert_eq!(d.sample().buttons, BIT_X | BIT_Y);
    d.feed(EV_KEY, 0x133, 0);
    assert_eq!(d.sample().buttons, BIT_Y);
}

#[test]
fn a_sony_pad_is_read_by_position() {
    // BTN_NORTH (0x133) is the top button on a DualSense: Y; BTN_WEST (0x134) is the left: X
    let mut d = Decoder::new(true, &[]);
    d.feed(EV_KEY, 0x133, 1);
    assert_eq!(d.sample().buttons, BIT_Y);
    d.feed(EV_KEY, 0x133, 0);
    d.feed(EV_KEY, 0x134, 1);
    assert_eq!(d.sample().buttons, BIT_X);
    // A and B do not move
    d.feed(EV_KEY, 0x130, 1);
    d.feed(EV_KEY, 0x131, 1);
    assert_eq!(d.sample().buttons, BIT_X | BIT_A | BIT_B);
}

#[test]
fn every_bit_has_its_place() {
    let codes = [
        (0x130, 0),
        (0x131, 1),
        (0x133, 2),
        (0x134, 3),
        (0x136, 4),
        (0x137, 5),
        (0x13b, 6),
        (0x13a, 7),
        (0x220, 8),
        (0x221, 9),
        (0x222, 10),
        (0x223, 11),
        (0x13d, 12),
        (0x13e, 13),
        (0x13c, 14),
    ];
    for (code, bit) in codes {
        assert_eq!(key_bit(code, false), Some(1 << bit), "code {code:#x}");
    }
    assert_eq!(key_bit(0x138, false), None);
}

#[test]
fn sticks_triggers_and_the_hat() {
    let mut d = Decoder::new(false, &[]);
    d.feed(EV_ABS, ABS_X, 32767);
    d.feed(EV_ABS, ABS_Y, -32768);
    d.feed(EV_ABS, ABS_RX, 0);
    let s = d.sample();
    assert!((s.lx - 1.0).abs() < 0.001 && (s.ly + 1.0).abs() < 0.001);
    assert!(s.rx.abs() < 0.001);
    d.feed(EV_ABS, ABS_Z, 255);
    d.feed(EV_ABS, ABS_RZ, 128);
    let s = d.sample();
    assert!((s.lt - 1.0).abs() < 0.001 && (s.rt - 0.5).abs() < 0.01);
    d.feed(EV_ABS, ABS_HAT0X, -1);
    d.feed(EV_ABS, ABS_HAT0Y, 1);
    assert_eq!(d.sample().buttons, BIT_LEFT | BIT_DOWN);
    d.feed(EV_ABS, ABS_HAT0X, 0);
    assert_eq!(d.sample().buttons, BIT_DOWN);
}

#[test]
fn the_axis_range_comes_from_the_device() {
    let r = Range { min: 0, max: 1023 };
    let mut d = Decoder::new(false, &[(ABS_Z, r)]);
    d.feed(EV_ABS, ABS_Z, 1023);
    assert!((d.sample().lt - 1.0).abs() < 0.001);
}

#[test]
fn feed_reports_only_real_changes() {
    let mut d = Decoder::new(false, &[]);
    assert!(d.feed(EV_KEY, 0x130, 1));
    assert!(!d.feed(EV_KEY, 0x130, 2), "an autorepeat is no change");
    assert!(!d.feed(EV_SYN, 0, 0));
    assert!(!d.feed(EV_ABS, 0x30, 5), "an axis we do not read");
}

#[test]
fn set_keys_keeps_the_hat() {
    let mut d = Decoder::new(false, &[]);
    d.feed(EV_ABS, ABS_HAT0X, 1);
    d.feed(EV_KEY, 0x130, 1);
    d.set_keys([0x131]);
    assert_eq!(d.sample().buttons, BIT_RIGHT | BIT_B);
}

#[test]
fn a_steady_trigger_is_active() {
    let mut m = IdleMonitor::new(Some(at(60)));
    let held = Sample {
        rt: 0.8,
        ..Sample::default()
    };
    // the same sample again and again for ten minutes: still active
    for s in 0..600 {
        m.observe("k", held, at(s));
        assert!(m.idle(at(s), World::default()).is_empty(), "second {s}");
    }
    // released: idle after the timeout
    m.observe("k", Sample::default(), at(600));
    assert!(m.idle(at(659), World::default()).is_empty());
    assert_eq!(m.idle(at(660), World::default()), ["k"]);
}

#[test]
fn a_stick_inside_the_band_is_rest_outside_is_active() {
    assert!(
        !Sample {
            lx: 0.09,
            ry: -0.1,
            ..Sample::default()
        }
        .active()
    );
    assert!(
        Sample {
            ly: -0.11,
            ..Sample::default()
        }
        .active()
    );
    assert!(
        Sample {
            buttons: BIT_A,
            ..Sample::default()
        }
        .active()
    );
    assert!(
        Sample {
            lt: 0.2,
            ..Sample::default()
        }
        .active()
    );
}

#[test]
fn jitter_inside_the_band_is_not_activity_but_a_release_is() {
    let mut m = IdleMonitor::new(Some(at(10)));
    m.observe("k", Sample::default(), at(0));
    for (i, v) in [0.02f32, 0.05, 0.03, 0.06].into_iter().enumerate() {
        m.observe(
            "k",
            Sample {
                lx: v,
                ..Sample::default()
            },
            at(2 + 2 * i as u64),
        );
    }
    assert_eq!(m.idle(at(10), World::default()), ["k"]);
    // a button press and its release both count
    let down = Sample {
        buttons: BIT_A,
        ..Sample::default()
    };
    m.observe("k", down, at(12));
    m.observe("k", Sample::default(), at(14));
    assert!(m.idle(at(23), World::default()).is_empty());
    assert_eq!(m.idle(at(24), World::default()), ["k"]);
}

#[test]
fn a_running_game_means_never_idle_and_the_clock_restarts_after() {
    let mut m = IdleMonitor::new(Some(at(10)));
    m.observe("k", Sample::default(), at(0));
    let game = World {
        game_running: true,
        ..World::default()
    };
    assert!(m.idle(at(500), game).is_empty());
    // the game ended at 500: a full timeout from there
    assert!(m.idle(at(509), World::default()).is_empty());
    assert_eq!(m.idle(at(510), World::default()), ["k"]);
}

#[test]
fn the_guide_open_counts_as_use() {
    let mut m = IdleMonitor::new(Some(at(10)));
    m.observe("k", Sample::default(), at(0));
    let open = World {
        guide_open: true,
        ..World::default()
    };
    assert!(m.idle(at(30), open).is_empty());
    assert!(m.idle(at(35), World::default()).is_empty());
}

#[test]
fn rumble_touches_the_clock_and_never_means_never() {
    let mut m = IdleMonitor::new(Some(at(10)));
    m.observe("k", Sample::default(), at(0));
    m.touch("k", at(9));
    assert!(m.idle(at(18), World::default()).is_empty());
    assert_eq!(m.idle(at(19), World::default()), ["k"]);
    m.set_timeout(None);
    assert!(m.idle(at(10_000), World::default()).is_empty());
    m.set_timeout(Some(Duration::ZERO));
    assert!(m.idle(at(10_000), World::default()).is_empty());
}

#[test]
fn pads_are_independent_and_leavers_are_forgotten() {
    let mut m = IdleMonitor::new(Some(at(10)));
    m.observe("a", Sample::default(), at(0));
    m.observe("b", Sample::default(), at(0));
    m.observe(
        "b",
        Sample {
            buttons: BIT_A,
            ..Sample::default()
        },
        at(9),
    );
    assert_eq!(m.idle(at(10), World::default()), ["a"]);
    m.retain(&["b"]);
    assert!(m.idle(at(10), World::default()).is_empty());
    assert_eq!(SEC.as_secs(), 1);
}

fn raw(ty: u16, code: u16, value: i32) -> [u8; 24] {
    let mut e = [0u8; 24];
    e[16..18].copy_from_slice(&ty.to_ne_bytes());
    e[18..20].copy_from_slice(&code.to_ne_bytes());
    e[20..24].copy_from_slice(&value.to_ne_bytes());
    e
}

#[test]
fn raw_events_from_a_nonblocking_fd_are_decoded() {
    let mut fds = [0i32; 2];
    // SAFETY: a fresh pipe into our own array
    assert_eq!(
        unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) },
        0
    );
    // SAFETY: both fds are fresh and ours
    let (r, w) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
    let mut w = std::fs::File::from(w);
    let mut d = Decoder::new(true, &[]);
    let (c, gone) = drain_fd(r.as_raw_fd(), &mut d, || {});
    assert!(!c && !gone, "nothing waiting");
    for e in [
        raw(EV_KEY, 0x133, 1),
        raw(EV_ABS, ABS_RZ, 255),
        raw(EV_SYN, 0, 0),
    ] {
        w.write_all(&e).unwrap();
    }
    let (c, gone) = drain_fd(r.as_raw_fd(), &mut d, || {});
    assert!(c && !gone);
    assert_eq!(d.sample().buttons, BIT_Y);
    assert!((d.sample().rt - 1.0).abs() < 0.001);
    let mut dropped = 0;
    w.write_all(&raw(EV_SYN, SYN_DROPPED, 0)).unwrap();
    drain_fd(r.as_raw_fd(), &mut d, || dropped += 1);
    assert_eq!(dropped, 1);
}

#[test]
fn a_pad_without_nodes_opens_nothing() {
    let mut w = PadWatch::new();
    w.sync(&[Pad {
        key: "k".into(),
        ..Pad::default()
    }]);
    assert!(!w.is_open());
    assert!(w.poll().is_empty());
    assert_eq!(w.last_input(), None);
    // a node that is not there is skipped, not an error
    w.sync(&[Pad {
        key: "k".into(),
        dev_nodes: vec!["/nonexistent/event99".into()],
        ..Pad::default()
    }]);
    assert!(!w.is_open());
}
