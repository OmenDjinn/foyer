use super::*;

fn added(id: u32, vid: u16, pid: u16, path: Option<&str>, ty: &str) -> RawEvent {
    RawEvent::Added {
        id,
        name: format!("pad{id}"),
        vid,
        pid,
        path: path.map(str::to_string),
        type_name: ty.to_string(),
    }
}

fn btn(id: u32, b: Btn, down: bool) -> RawEvent {
    RawEvent::Button {
        id,
        button: b,
        down,
    }
}

#[test]
fn buttons_event_carries_the_held_set_when_asked() {
    let mut t = Translator::new().with_buttons();
    t.feed(added(1, 0x045e, 0x028e, None, "Standard"));
    let set = |t: &mut Translator, e| {
        t.feed(e).into_iter().find_map(|e| match e {
            PadEvent::Buttons { down, lt, rt } => Some((down, lt, rt)),
            _ => None,
        })
    };
    assert_eq!(
        set(&mut t, btn(1, Btn::Select, true)),
        Some((vec![Btn::Select], false, false))
    );
    assert_eq!(
        set(&mut t, btn(1, Btn::Start, true)),
        Some((vec![Btn::Start, Btn::Select], false, false))
    );
    assert_eq!(
        set(
            &mut t,
            RawEvent::Axis {
                id: 1,
                axis: Ax::LeftTrigger,
                value: 0.9
            }
        ),
        Some((vec![Btn::Start, Btn::Select], true, false))
    );
    assert_eq!(
        set(&mut t, btn(1, Btn::Start, true)),
        None,
        "no change, no event"
    );
    // off by default
    let mut q = Translator::new();
    q.feed(added(1, 0x045e, 0x028e, None, "Standard"));
    assert!(set(&mut q, btn(1, Btn::Select, true)).is_none());
}

#[test]
fn added_reports_family_and_ids() {
    let mut t = Translator::new();
    let e = t.feed(added(
        1,
        0x3537,
        0x1004,
        Some("/dev/input/event15"),
        "Standard",
    ));
    assert_eq!(
        e,
        vec![PadEvent::PadAdded {
            name: "pad1".into(),
            vid: 0x3537,
            pid: 0x1004,
            family: crate::GlyphFamily::Xbox
        }]
    );
    let e = t.feed(added(2, 0x054c, 0x0ce6, Some("/dev/input/event16"), "PS5"));
    assert!(matches!(
        e[0],
        PadEvent::PadAdded {
            family: crate::GlyphFamily::PlayStation,
            ..
        }
    ));
}

#[test]
fn steam_virtual_pad_is_filtered_entirely() {
    let mut t = Translator::new();
    assert!(
        t.feed(added(
            7,
            0x28de,
            0x11ff,
            Some("/dev/input/event9"),
            "Xbox360"
        ))
        .is_empty()
    );
    assert_eq!(t.pad_count(), 0);
    assert!(t.feed(btn(7, Btn::South, true)).is_empty());
    assert!(t.feed(RawEvent::Removed { id: 7 }).is_empty());
}

#[test]
fn duplicate_ids_and_duplicate_nodes_are_dropped() {
    let mut t = Translator::new();
    assert_eq!(t.feed(added(1, 1, 2, Some("/dev/a"), "Standard")).len(), 1);
    assert!(
        t.feed(added(1, 1, 2, Some("/dev/a"), "Standard"))
            .is_empty()
    );
    assert!(
        t.feed(added(2, 1, 2, Some("/dev/a"), "Standard"))
            .is_empty()
    );
    // Same VID/PID on another node is a second physical pad.
    assert_eq!(t.feed(added(3, 1, 2, Some("/dev/b"), "Standard")).len(), 1);
    // Without paths two identical pads are kept (cannot tell them apart).
    assert_eq!(t.feed(added(4, 5, 6, None, "Standard")).len(), 1);
    assert_eq!(t.feed(added(5, 5, 6, None, "Standard")).len(), 1);
    assert_eq!(t.pad_count(), 4);
}

#[test]
fn buttons_map_and_release_edges_are_quiet() {
    let mut t = Translator::new();
    t.feed(added(1, 1, 1, None, "Standard"));
    assert_eq!(t.feed(btn(1, Btn::South, true)), vec![PadEvent::Accept]);
    assert!(t.feed(btn(1, Btn::South, false)).is_empty());
    assert_eq!(
        t.feed(btn(1, Btn::East, true)),
        vec![
            PadEvent::Back,
            PadEvent::Held {
                select: false,
                start: false,
                back: true
            }
        ]
    );
    t.feed(btn(1, Btn::East, false));
    assert_eq!(
        t.feed(btn(1, Btn::LeftShoulder, true)),
        vec![PadEvent::PageUp]
    );
    assert_eq!(
        t.feed(btn(1, Btn::RightShoulder, true)),
        vec![PadEvent::PageDown]
    );
    assert_eq!(t.feed(btn(1, Btn::Guide, true)), vec![PadEvent::Guide]);
    assert_eq!(t.feed(btn(1, Btn::West, true)), vec![PadEvent::Secondary]);
    assert_eq!(t.feed(btn(1, Btn::North, true)), vec![PadEvent::Search]);
    // Select and Start act on release (see the tap tests); pressing only reports Held
    assert_eq!(
        t.feed(btn(1, Btn::Start, true)),
        vec![PadEvent::Held {
            select: false,
            start: true,
            back: false
        }]
    );
    assert_eq!(
        t.feed(btn(1, Btn::Start, false)),
        vec![
            PadEvent::Start,
            PadEvent::Held {
                select: false,
                start: false,
                back: false
            }
        ]
    );
    t.feed(btn(1, Btn::Select, true));
    assert_eq!(
        t.feed(btn(1, Btn::Select, false)),
        vec![
            PadEvent::Select,
            PadEvent::Held {
                select: false,
                start: false,
                back: false
            }
        ]
    );
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn held(select: bool, start: bool, back: bool) -> PadEvent {
    PadEvent::Held {
        select,
        start,
        back,
    }
}

#[test]
fn select_and_start_are_taps_on_release_and_a_chord_or_a_long_hold_sends_nothing() {
    // r18-IE-5
    let mut t = Translator::new();
    t.feed_at(added(1, 1, 1, None, "Standard"), ms(0));
    // short tap: the key comes on release
    assert_eq!(
        t.feed_at(btn(1, Btn::Select, true), ms(100)),
        vec![held(true, false, false)]
    );
    assert_eq!(
        t.feed_at(btn(1, Btn::Select, false), ms(250)),
        vec![PadEvent::Select, held(false, false, false)]
    );
    // Select then Start held together (the panic chord): no Select, no Start, however it ends
    t.feed_at(btn(1, Btn::Select, true), ms(1000));
    t.feed_at(btn(1, Btn::Start, true), ms(1100));
    assert_eq!(
        t.feed_at(btn(1, Btn::Select, false), ms(1200)),
        vec![held(false, true, false)]
    );
    assert_eq!(
        t.feed_at(btn(1, Btn::Start, false), ms(1300)),
        vec![held(false, false, false)]
    );
    // the chord ended: a fresh short tap works again
    t.feed_at(btn(1, Btn::Start, true), ms(2000));
    assert_eq!(
        t.feed_at(btn(1, Btn::Start, false), ms(2100)),
        vec![PadEvent::Start, held(false, false, false)]
    );
    // a hold longer than TAP_MAX is not a tap
    t.feed_at(btn(1, Btn::Select, true), ms(3000));
    assert_eq!(
        t.feed_at(btn(1, Btn::Select, false), ms(3000) + TAP_MAX),
        vec![held(false, false, false)]
    );
}

#[test]
fn a_long_hold_of_start_is_not_a_tap() {
    // r18-IE-5: the TAP_MAX limit holds for Start as it does for Select
    let mut t = Translator::new();
    t.feed_at(added(1, 1, 1, None, "Standard"), ms(0));
    t.feed_at(btn(1, Btn::Start, true), ms(100));
    assert_eq!(
        t.feed_at(btn(1, Btn::Start, false), ms(100) + TAP_MAX),
        vec![held(false, false, false)]
    );
    // just under the limit is still a tap
    t.feed_at(btn(1, Btn::Start, true), ms(2000));
    assert_eq!(
        t.feed_at(btn(1, Btn::Start, false), ms(2000) + TAP_MAX - ms(1)),
        vec![PadEvent::Start, held(false, false, false)]
    );
}

#[test]
fn unplugging_another_pad_changes_nothing_for_the_pad_that_holds() {
    // r18-IE-8: pad 1 holds Select; pad 2 comes and goes
    let mut t = Translator::new();
    t.feed_at(added(1, 1, 1, Some("/a"), "Standard"), ms(0));
    t.feed_at(added(2, 1, 1, Some("/b"), "Standard"), ms(0));
    t.feed_at(btn(1, Btn::Select, true), ms(10));
    assert_eq!(
        t.feed_at(RawEvent::Removed { id: 2 }, ms(20)),
        vec![PadEvent::PadRemoved],
        "pad 1 still holds Select: no Held event"
    );
    assert_eq!(
        t.feed_at(btn(1, Btn::Select, false), ms(100)),
        vec![PadEvent::Select, held(false, false, false)],
        "Held was still true, so the release ends it; the tap still works"
    );
    // pad 1 holds the Select+Start chord, then pad 2 is unplugged: the chord stays cancelled
    t.feed_at(added(2, 1, 1, Some("/b"), "Standard"), ms(200));
    t.feed_at(btn(1, Btn::Select, true), ms(300));
    t.feed_at(btn(1, Btn::Start, true), ms(310));
    let out = t.feed_at(RawEvent::Removed { id: 2 }, ms(320));
    assert_eq!(out, vec![PadEvent::PadRemoved]);
    let a = t.feed_at(btn(1, Btn::Select, false), ms(330));
    let b = t.feed_at(btn(1, Btn::Start, false), ms(340));
    for e in a.iter().chain(&b) {
        assert!(
            !matches!(e, PadEvent::Select | PadEvent::Start),
            "no tap out of a chord: {e:?}"
        );
    }
    assert_eq!(b, vec![held(false, false, false)]);
}

#[test]
fn held_state_follows_one_pad_for_the_chord_and_the_or_for_b() {
    // r18-IE-8 / r21-CI-1: pad 2 releasing Select must not end pad 1's hold, and Select on one
    // pad with Start on another is NOT the chord
    let mut t = Translator::new();
    t.feed_at(added(1, 1, 1, Some("/a"), "Standard"), ms(0));
    t.feed_at(added(2, 1, 1, Some("/b"), "Standard"), ms(0));
    assert_eq!(
        t.feed_at(btn(1, Btn::Select, true), ms(10)),
        vec![held(true, false, false)]
    );
    assert!(
        t.feed_at(btn(2, Btn::Select, true), ms(20)).is_empty(),
        "already held"
    );
    assert!(
        t.feed_at(btn(2, Btn::Start, true), ms(30))
            .iter()
            .any(|e| *e == held(true, true, false)),
        "Select and Start on the SAME pad (pad 2) are the chord"
    );
    assert_eq!(
        t.feed_at(btn(2, Btn::Start, false), ms(40)),
        vec![held(true, false, false)]
    );
    assert!(
        t.feed_at(btn(2, Btn::Select, false), ms(50))
            .iter()
            .all(|e| !matches!(e, PadEvent::Held { .. })),
        "pad 1 still holds Select"
    );
    // removing pad 1 ends the hold
    assert_eq!(
        t.feed_at(RawEvent::Removed { id: 1 }, ms(60)),
        vec![held(false, false, false), PadEvent::PadRemoved]
    );
}

#[test]
fn select_on_one_pad_and_start_on_another_is_not_the_chord() {
    let mut t = Translator::new();
    t.feed_at(added(1, 1, 1, Some("/a"), "Standard"), ms(0));
    t.feed_at(added(2, 1, 1, Some("/b"), "Standard"), ms(0));
    let mut all = vec![];
    all.extend(t.feed_at(btn(1, Btn::Select, true), ms(10)));
    all.extend(t.feed_at(btn(2, Btn::Start, true), ms(20)));
    assert!(
        !all.contains(&held(true, true, false)),
        "no chord from two pads: {all:?}"
    );
    // pad 1 lets go: pad 2's Start alone is reported
    assert_eq!(
        t.feed_at(btn(1, Btn::Select, false), ms(30))
            .into_iter()
            .filter(|e| matches!(e, PadEvent::Held { .. }))
            .collect::<Vec<_>>(),
        vec![held(false, true, false)]
    );
    // B on another pad is still the OR (a hold of B on any pad cancels)
    t.feed_at(btn(1, Btn::East, true), ms(40));
    assert!(
        t.feed_at(btn(2, Btn::East, true), ms(41))
            .iter()
            .all(|e| !matches!(e, PadEvent::Held { .. }))
    );
    t.feed_at(btn(1, Btn::East, false), ms(42));
    // pad 2 unplugged: its B and Start go with it
    assert_eq!(
        t.feed_at(RawEvent::Removed { id: 2 }, ms(60)),
        vec![held(false, false, false), PadEvent::PadRemoved]
    );
}

#[test]
fn releasing_west_north_and_start_is_silent_except_the_tap() {
    // r2-PR-3: the release edge of the action buttons must not fire a second event
    let mut t = Translator::new();
    t.feed_at(added(1, 1, 1, None, "Standard"), ms(0));
    for b in [
        Btn::West,
        Btn::North,
        Btn::South,
        Btn::LeftShoulder,
        Btn::RightShoulder,
        Btn::Guide,
    ] {
        assert_eq!(t.feed_at(btn(1, b, true), ms(10)).len(), 1, "{b:?}");
        assert!(
            t.feed_at(btn(1, b, false), ms(20)).is_empty(),
            "{b:?} release"
        );
    }
    // West is Secondary and North is Search, not the other way round
    assert_eq!(
        t.feed_at(btn(1, Btn::West, true), ms(30)),
        vec![PadEvent::Secondary]
    );
    assert_eq!(
        t.feed_at(btn(1, Btn::North, true), ms(30)),
        vec![PadEvent::Search]
    );
}

#[test]
fn triggers_sticks_clicks_and_the_right_stick_have_events() {
    // r6-SF-01 / r6-ST-1
    let mut t = Translator::new().with_right_stick(Arc::new(AtomicBool::new(true)));
    t.feed_at(added(1, 1, 1, None, "Standard"), ms(0));
    let axis = |axis, value| RawEvent::Axis { id: 1, axis, value };
    assert!(t.feed_at(axis(Ax::LeftTrigger, 0.3), ms(1)).is_empty());
    assert_eq!(
        t.feed_at(axis(Ax::LeftTrigger, 0.9), ms(2)),
        vec![PadEvent::TriggerLeft]
    );
    assert!(
        t.feed_at(axis(Ax::LeftTrigger, 1.0), ms(3)).is_empty(),
        "one event per pull"
    );
    assert!(
        t.feed_at(axis(Ax::LeftTrigger, 0.5), ms(4)).is_empty(),
        "hysteresis"
    );
    assert!(t.feed_at(axis(Ax::LeftTrigger, 0.1), ms(5)).is_empty());
    assert_eq!(
        t.feed_at(axis(Ax::LeftTrigger, 0.8), ms(6)),
        vec![PadEvent::TriggerLeft]
    );
    assert_eq!(
        t.feed_at(axis(Ax::RightTrigger, 0.8), ms(7)),
        vec![PadEvent::TriggerRight]
    );
    assert_eq!(
        t.feed_at(btn(1, Btn::LeftStick, true), ms(8)),
        vec![PadEvent::LeftStickClick]
    );
    assert_eq!(
        t.feed_at(btn(1, Btn::RightStick, true), ms(9)),
        vec![PadEvent::RightStickClick]
    );
    assert!(t.feed_at(btn(1, Btn::RightStick, false), ms(10)).is_empty());
    // the right stick is analog and never navigates; rest is exactly zero
    assert!(
        t.feed_at(axis(Ax::RightX, 0.05), ms(11)).is_empty(),
        "inside the dead zone"
    );
    let e = t.feed_at(axis(Ax::RightX, 1.0), ms(12));
    assert_eq!(e, vec![PadEvent::RightStick { x: 1.0, y: 0.0 }]);
    let e = t.feed_at(axis(Ax::RightY, -1.0), ms(40));
    let PadEvent::RightStick { x, y } = e[0] else {
        panic!("{e:?}")
    };
    assert!(
        x > 0.6 && x < 0.8 && y < -0.6 && y > -0.8,
        "{x} {y}: unit circle, not a square"
    );
    t.feed_at(axis(Ax::RightX, 0.0), ms(41));
    assert_eq!(
        t.feed_at(axis(Ax::RightY, 0.0), ms(42)),
        vec![PadEvent::RightStick { x: 0.0, y: 0.0 }]
    );
}

#[test]
fn a_right_stick_value_inside_the_gap_is_flushed_when_the_gap_has_passed() {
    // r21-CI-3: the stick stops inside the 16 ms gap; no later event comes
    let flag = Arc::new(AtomicBool::new(true));
    let mut t = Translator::new().with_right_stick(flag.clone());
    t.feed_at(added(1, 1, 1, None, "Standard"), ms(0));
    let rs = |v| {
        let (x, y) = super::right_stick(v, 0.0);
        PadEvent::RightStick { x, y }
    };
    let ax = |a, v| RawEvent::Axis {
        id: 1,
        axis: a,
        value: v,
    };
    assert_eq!(t.feed_at(ax(Ax::RightX, 0.5), ms(100)), vec![rs(0.5)]);
    // 5 ms later: held back
    assert!(t.feed_at(ax(Ax::RightX, 0.9), ms(105)).is_empty());
    assert!(t.has_pending());
    assert!(t.flush_at(ms(110)).is_empty(), "the gap has not passed yet");
    assert_eq!(t.flush_at(ms(125)), vec![rs(0.9)]);
    assert!(!t.has_pending());
    assert!(t.flush_at(ms(200)).is_empty());
    // the flag goes off while the stick is deflected: the centre goes out, once
    flag.store(false, Ordering::Relaxed);
    assert!(t.has_pending());
    assert_eq!(
        t.flush_at(ms(201)),
        vec![PadEvent::RightStick { x: 0.0, y: 0.0 }]
    );
    assert!(!t.has_pending());
    // the flag goes on while the stick is still held: the value is sent
    flag.store(true, Ordering::Relaxed);
    assert_eq!(t.flush_at(ms(300)), vec![rs(0.9)]);
    // off, and the stick returns to the centre while off: the old value is cleared by the event
    flag.store(false, Ordering::Relaxed);
    let e = t.feed_at(ax(Ax::RightX, 0.0), ms(400));
    assert_eq!(e, vec![PadEvent::RightStick { x: 0.0, y: 0.0 }]);
}

#[test]
fn a_thousand_right_stick_events_in_100_ms_make_a_handful_and_none_when_nobody_reads_it() {
    // r21-CI-3
    let flag = Arc::new(AtomicBool::new(true));
    let mut on = Translator::new().with_right_stick(flag.clone());
    let mut off = Translator::new();
    for t in [&mut on, &mut off] {
        t.feed_at(added(1, 1, 1, None, "Standard"), ms(0));
    }
    let (mut n_on, mut n_off) = (0, 0);
    for i in 0..1000u64 {
        let v = 0.3 + (i % 7) as f32 * 0.1;
        let ev = RawEvent::Axis {
            id: 1,
            axis: if i % 2 == 0 { Ax::RightX } else { Ax::RightY },
            value: v,
        };
        n_on += on.feed_at(ev.clone(), ms(1 + i / 10)).len();
        n_off += off.feed_at(ev, ms(1 + i / 10)).len();
    }
    assert!(
        (1..=8).contains(&n_on),
        "{n_on} events for 1000 axis events in 100 ms"
    );
    assert_eq!(n_off, 0, "nobody reads it: nothing is made");
    // the centre is never held back by the gap
    let ev = |v| RawEvent::Axis {
        id: 1,
        axis: Ax::RightX,
        value: v,
    };
    on.feed_at(ev(1.0), ms(500));
    on.feed_at(
        RawEvent::Axis {
            id: 1,
            axis: Ax::RightY,
            value: 0.0,
        },
        ms(500),
    );
    assert_eq!(
        on.feed_at(ev(0.0), ms(501)),
        vec![PadEvent::RightStick { x: 0.0, y: 0.0 }]
    );
    // and turning the flag off stops it again
    flag.store(false, Ordering::Relaxed);
    assert!(on.feed_at(ev(1.0), ms(900)).is_empty());
}

#[test]
fn events_from_unknown_pads_are_ignored() {
    let mut t = Translator::new();
    assert!(t.feed(btn(9, Btn::South, true)).is_empty());
    assert!(
        t.feed(RawEvent::Axis {
            id: 9,
            axis: Ax::LeftX,
            value: 1.0
        })
        .is_empty()
    );
}

#[test]
fn dpad_press_release_and_repeated_down_is_ignored() {
    let mut t = Translator::new();
    t.feed(added(1, 1, 1, None, "Standard"));
    assert_eq!(
        t.feed(btn(1, Btn::DPadUp, true)),
        vec![PadEvent::NavPress(Dir::Up)]
    );
    assert!(t.feed(btn(1, Btn::DPadUp, true)).is_empty());
    assert_eq!(
        t.feed(btn(1, Btn::DPadUp, false)),
        vec![PadEvent::NavRelease(Dir::Up)]
    );
    assert!(t.feed(btn(1, Btn::DPadUp, false)).is_empty());
}

fn ax(id: u32, x: f32, y: f32) -> Vec<RawEvent> {
    vec![
        RawEvent::Axis {
            id,
            axis: Ax::LeftX,
            value: x,
        },
        RawEvent::Axis {
            id,
            axis: Ax::LeftY,
            value: y,
        },
    ]
}

fn feed_all(t: &mut Translator, evs: Vec<RawEvent>) -> Vec<PadEvent> {
    evs.into_iter().flat_map(|e| t.feed(e)).collect()
}

#[test]
fn stick_and_dpad_in_same_direction_merge() {
    let mut t = Translator::new();
    t.feed(added(1, 1, 1, None, "Standard"));
    assert_eq!(
        t.feed(btn(1, Btn::DPadRight, true)),
        vec![PadEvent::NavPress(Dir::Right)]
    );
    // stick also right: no second press
    assert!(feed_all(&mut t, ax(1, 1.0, 0.0)).is_empty());
    // dpad up: stick still holds Right, no release yet
    assert!(t.feed(btn(1, Btn::DPadRight, false)).is_empty());
    assert_eq!(
        feed_all(&mut t, ax(1, 0.0, 0.0)),
        vec![PadEvent::NavRelease(Dir::Right)]
    );
}

#[test]
fn stick_down_is_down_positive() {
    let mut t = Translator::new();
    t.feed(added(1, 1, 1, None, "Standard"));
    assert_eq!(
        feed_all(&mut t, ax(1, 0.0, 0.9)),
        vec![PadEvent::NavPress(Dir::Down)]
    );
    assert_eq!(
        feed_all(&mut t, ax(1, 0.0, -0.9)),
        vec![PadEvent::NavRelease(Dir::Down), PadEvent::NavPress(Dir::Up)]
    );
}

#[test]
fn removal_releases_everything_the_pad_held() {
    let mut t = Translator::new();
    t.feed(added(1, 1, 1, Some("/a"), "Standard"));
    t.feed(added(2, 1, 1, Some("/b"), "Standard"));
    t.feed(btn(1, Btn::DPadLeft, true));
    feed_all(&mut t, ax(1, 0.0, 1.0));
    t.feed(btn(2, Btn::DPadLeft, true)); // second source of Left: no new press
    let out = t.feed(RawEvent::Removed { id: 1 });
    // Left is still held by pad 2, Down is released.
    assert_eq!(
        out,
        vec![PadEvent::NavRelease(Dir::Down), PadEvent::PadRemoved]
    );
    let out = t.feed(RawEvent::Removed { id: 2 });
    assert_eq!(
        out,
        vec![PadEvent::NavRelease(Dir::Left), PadEvent::PadRemoved]
    );
    assert!(t.feed(RawEvent::Removed { id: 2 }).is_empty());
}

#[test]
fn enumerate_only_passes_hotplug_but_never_input() {
    let mut t = Translator::enumerate_only();
    assert_eq!(t.feed(added(1, 1, 1, None, "Standard")).len(), 1);
    assert!(t.feed(btn(1, Btn::South, true)).is_empty());
    assert!(t.feed(btn(1, Btn::DPadUp, true)).is_empty());
    assert!(feed_all(&mut t, ax(1, 1.0, 1.0)).is_empty());
    assert_eq!(
        t.feed(RawEvent::Removed { id: 1 }),
        vec![PadEvent::PadRemoved]
    );
}
