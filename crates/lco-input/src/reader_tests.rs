use super::*;
use crate::source::FakePadSource;
use crate::{Dir, GlyphFamily};

#[test]
fn map_button_covers_every_variant_exactly() {
    // r2-PR-3: a swap of West and North, or Start mapped to Back, must fail here
    let table = [
        (Button::DPadUp, Btn::DPadUp),
        (Button::DPadDown, Btn::DPadDown),
        (Button::DPadLeft, Btn::DPadLeft),
        (Button::DPadRight, Btn::DPadRight),
        (Button::South, Btn::South),
        (Button::East, Btn::East),
        (Button::West, Btn::West),
        (Button::North, Btn::North),
        (Button::Start, Btn::Start),
        (Button::Back, Btn::Select),
        (Button::LeftShoulder, Btn::LeftShoulder),
        (Button::RightShoulder, Btn::RightShoulder),
        (Button::Guide, Btn::Guide),
        (Button::LeftStick, Btn::LeftStick),
        (Button::RightStick, Btn::RightStick),
    ];
    for (sdl, ours) in table {
        assert_eq!(map_button(sdl), Some(ours), "{sdl:?}");
    }
    // buttons the app does not use stay unmapped
    assert_eq!(map_button(Button::Misc1), None);
    assert_eq!(map_button(Button::Touchpad), None);
}

#[test]
fn a_held_direction_keeps_the_fast_poll_until_it_is_released() {
    // r21-CI-6: nothing arrives while Down is held (12 s here); the release must be seen
    // within POLL_ACTIVE, not POLL_IDLE
    use std::time::Instant;
    let t0 = Instant::now();
    let at = |s: f64| t0 + Duration::from_secs_f64(s);
    let down = |d| RawEvent::Button {
        id: 1,
        button: Btn::DPadDown,
        down: d,
    };
    let mut g = PollGovernor::new();
    assert_eq!(g.step(at(0.0)), POLL_IDLE, "nothing yet");
    g.note(&down(true), at(0.0));
    assert_eq!(g.step(at(0.001)), POLL_ACTIVE);
    assert_eq!(
        g.step(at(12.0)),
        POLL_ACTIVE,
        "still held after the active window"
    );
    g.note(&down(false), at(12.0));
    assert!(!g.holding());
    assert_eq!(g.step(at(12.001)), POLL_ACTIVE, "just after the release");
    assert_eq!(
        g.step(at(12.0) + ACTIVE_WINDOW + Duration::from_millis(1)),
        POLL_IDLE
    );
    // a stick held away from the centre, a trigger held, and a pad unplugged while held
    let stick = |v| RawEvent::Axis {
        id: 2,
        axis: Ax::LeftY,
        value: v,
    };
    g.note(&stick(1.0), at(20.0));
    assert_eq!(g.step(at(40.0)), POLL_ACTIVE);
    g.note(&RawEvent::Removed { id: 2 }, at(41.0));
    assert!(!g.holding(), "an unplugged pad holds nothing");
    g.note(&stick(0.05), at(50.0));
    assert!(!g.holding(), "noise near the centre is not a hold");
}

/// Ends the loop when it is asked for the third time.
struct Thrice<'a>(FakePadSource, &'a AtomicBool, u32);

impl PadSource for Thrice<'_> {
    fn next_event(&mut self, timeout: Duration) -> Option<RawEvent> {
        self.2 += 1;
        self.1.store(self.2 >= 3, Ordering::SeqCst);
        self.0.next_event(timeout)
    }
}

#[test]
fn the_loop_asks_its_source_for_a_long_wait() {
    // the loop used to ask for 100 ms: ten wake-ups a second, for nothing
    assert!(IDLE_WAIT >= Duration::from_secs(1));
    let stop = AtomicBool::new(false);
    let mut src = Thrice(FakePadSource::new(), &stop, 0);
    let (tx, _rx) = mpsc::channel();
    run(&mut src, &mut Translator::new(), &tx, &stop);
    assert_eq!((src.2, src.0.shortest_wait), (3, Some(IDLE_WAIT)));
}

#[test]
fn steam_pad_filter() {
    assert!(is_filtered(0x28de, 0x11ff));
    assert!(!is_filtered(0x28de, 0x1205));
    assert!(!is_filtered(0x3537, 0x1004));
}

#[test]
fn family_table() {
    for (vid, ty, want) in [
        (0x3537, "Standard", GlyphFamily::Xbox),
        (0x3537, "Unknown", GlyphFamily::Xbox),
        (0, "", GlyphFamily::Xbox),
        (0x045e, "Xbox360", GlyphFamily::Xbox),
        (0x045e, "XboxOne", GlyphFamily::Xbox),
        (0x054c, "PS3", GlyphFamily::PlayStation),
        (0x054c, "PS4", GlyphFamily::PlayStation),
        (0x054c, "PS5", GlyphFamily::PlayStation),
        (0x1234, "PS5", GlyphFamily::PlayStation),
        (0x057e, "NintendoSwitchPro", GlyphFamily::Nintendo),
        (0x057e, "NintendoSwitchJoyconPair", GlyphFamily::Nintendo),
        // SDL's Nintendo type names all start with "Nintendo": a pad of another vendor that SDL
        // reports as one is Nintendo by its type alone
        (0x1234, "NintendoSwitchJoyconLeft", GlyphFamily::Nintendo),
        (0x1234, "GameCube", GlyphFamily::Nintendo),
        // Standard from a known console vendor follows the vendor
        (0x054c, "Standard", GlyphFamily::PlayStation),
        (0x057e, "Standard", GlyphFamily::Nintendo),
    ] {
        assert_eq!(family_for(vid, ty), want, "{vid:04x} {ty}");
    }
}

#[test]
fn run_pumps_a_fake_source_into_the_channel() {
    let mut src = FakePadSource::new();
    src.add_pad(1, "Pad", 0x3537, 0x1004, "Standard");
    src.tap(1, Btn::DPadDown);
    src.tap(1, Btn::South);
    let mut tr = Translator::new();
    let evs = drain(&mut src, &mut tr);
    assert_eq!(src.remaining(), 0);
    assert!(matches!(evs[0], PadEvent::PadAdded { .. }));
    assert_eq!(
        &evs[1..],
        &[
            PadEvent::NavPress(Dir::Down),
            PadEvent::NavRelease(Dir::Down),
            PadEvent::Accept
        ]
    );
}

#[test]
fn run_sends_the_last_right_stick_value_after_the_stick_stopped() {
    // r21-CI-3: two values back to back, then silence: the second must still arrive
    let mut src = FakePadSource::new();
    src.add_pad(1, "Pad", 1, 1, "Standard");
    src.push(RawEvent::Axis {
        id: 1,
        axis: Ax::RightX,
        value: 0.5,
    });
    src.push(RawEvent::Axis {
        id: 1,
        axis: Ax::RightX,
        value: 1.0,
    });
    let flag = Arc::new(AtomicBool::new(true));
    let mut tr = Translator::new().with_right_stick(flag);
    let (tx, rx) = mpsc::channel();
    let stop = AtomicBool::new(false);
    let mut got = Vec::new();
    std::thread::scope(|sc| {
        sc.spawn(|| run(&mut src, &mut tr, &tx, &stop));
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while std::time::Instant::now() < deadline {
            if let Ok(ev) = rx.recv_timeout(Duration::from_millis(50)) {
                got.push(ev);
                if matches!(got.last(), Some(PadEvent::RightStick { x, .. }) if *x == 1.0) {
                    break;
                }
            }
        }
        stop.store(true, Ordering::SeqCst);
    });
    let sticks: Vec<_> = got
        .iter()
        .filter_map(|e| match e {
            PadEvent::RightStick { x, .. } => Some(*x),
            _ => None,
        })
        .collect();
    assert_eq!(sticks.last(), Some(&1.0), "{got:?}");
}

#[test]
fn run_stops_on_flag_and_on_dropped_receiver() {
    // stop flag already set: returns at once, consuming nothing
    let mut src = FakePadSource::new();
    src.add_pad(1, "Pad", 1, 1, "Standard");
    let (tx, rx) = mpsc::channel();
    let stop = AtomicBool::new(true);
    run(&mut src, &mut Translator::new(), &tx, &stop);
    assert_eq!(src.remaining(), 1);
    assert!(rx.try_recv().is_err());

    // receiver gone: returns after the first send fails
    let (tx, rx) = mpsc::channel();
    drop(rx);
    let stop = AtomicBool::new(false);
    run(&mut src, &mut Translator::new(), &tx, &stop);
    assert_eq!(src.remaining(), 0);
}
