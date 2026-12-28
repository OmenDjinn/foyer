use super::*;

/// A circle of `n` samples at `r` from (ox, oy), fed to the wizard from `t0`, one every 33 ms; answers the time after.
fn circle(w: &mut Wizard, t0: f32, r: f32, ox: f32, oy: f32, n: usize) -> f32 {
    let mut t = t0;
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        w.feed(t, ox + r * a.cos(), oy + r * a.sin());
        t += 0.033;
    }
    t
}

/// The stick still at (x, y) for `secs`, in ticks of 100 ms; answers the time after.
fn still(w: &mut Wizard, t0: f32, x: f32, y: f32, secs: f32) -> (f32, Act) {
    let mut t = t0;
    let mut last = w.feed(t, x, y);
    while t < t0 + secs {
        t += 0.1;
        last = w.tick(t);
        if last != Act::Nothing {
            break;
        }
    }
    (t, last)
}

#[test]
fn the_directions_start_at_the_right_and_go_clockwise() {
    assert_eq!(Rim::bin(1.0, 0.0), 0);
    assert_eq!(Rim::bin(0.0, 1.0), 8, "down, as drawn");
    assert_eq!(Rim::bin(-1.0, 0.0), 16);
    assert_eq!(Rim::bin(0.0, -1.0), 24);
    assert_eq!(Rim::bin(0.7, 0.7), 4);
    assert_eq!(Rim::bin(0.0, 0.0), 0, "the middle has a direction too");
}

#[test]
fn a_turn_along_the_edge_counts_once_every_direction_was_reached() {
    let mut r = Rim::default();
    // half a circle: no turn, half the edge
    for i in 0..=16 {
        let a = i as f32 / 32.0 * std::f32::consts::TAU;
        r.feed(a.cos(), a.sin());
    }
    assert_eq!(r.turns, 0);
    assert!(
        (r.progress() - 17.0 / 32.0).abs() < 0.001,
        "{}",
        r.progress()
    );
    // the rest of it at 0.9: the turn, and the farthest of each direction is kept
    let mut done = false;
    for i in 17..32 {
        let a = i as f32 / 32.0 * std::f32::consts::TAU;
        done |= r.feed(0.9 * a.cos(), 0.9 * a.sin());
    }
    assert!(done);
    assert_eq!(r.turns, 1);
    assert_eq!(r.progress(), 0.0, "the next turn starts clean");
    assert!((r.reach() - 0.9).abs() < 0.01, "{}", r.reach());
    // a stick inside the push radius counts for nothing; one past the edge is clipped to 1
    assert!(!r.feed(0.3, 0.0));
    r.feed(1.4, 0.0);
    assert_eq!(r.max()[0], 1.0);
    // short of EDGE a direction is measured but not reached
    let mut r = Rim::default();
    for i in 0..=32 {
        let a = i as f32 / 32.0 * std::f32::consts::TAU;
        r.feed(0.7 * a.cos(), 0.7 * a.sin());
    }
    assert_eq!(r.turns, 0);
    assert_eq!(r.progress(), 0.0);
    assert!((r.reach() - 0.7).abs() < 0.01);
}

#[test]
fn the_rest_is_the_median_of_a_still_window() {
    let mut r = Rest::default();
    assert_eq!(r.part(1.0), 0.0);
    assert_eq!(r.centre(1.0), None);
    r.feed(0.0, 0.03, 0.01);
    r.feed(0.5, 0.031, 0.012);
    r.feed(1.0, 0.029, 0.009);
    assert_eq!(r.part(1.0), 1.0);
    assert_eq!(r.part(2.0), 0.5);
    let (x, y, w) = r.centre(1.0).unwrap();
    assert!(
        (x - 0.03).abs() < 1e-6 && (y - 0.01).abs() < 1e-6,
        "{x} {y}"
    );
    assert!(w < 0.003, "{w}");
    // a move farther than the wobble starts the still run again (the window keeps the samples)
    r.feed(1.5, 0.3, 0.0);
    assert_eq!(r.part(1.0), 0.0);
    assert_eq!(r.centre(1.0).map(|c| c.0), Some(0.3));
    assert_eq!(r.window.len(), 4);
    // time passing keeps the last place
    r.tick(2.5);
    assert_eq!(r.part(1.0), 1.0);
    // a stick pushed out is not resting: the window goes, and it starts anew when the stick is back
    r.feed(2.6, 0.9, 0.0);
    assert!(r.window.is_empty());
    assert_eq!(r.part(1.0), 0.0);
    r.feed(2.7, 0.0, 0.0);
    r.tick(3.8);
    assert_eq!(r.part(1.0), 1.0);
}

#[test]
fn the_rest_keeps_only_the_last_seconds() {
    let mut r = Rest::default();
    let mut t = 0.0;
    while t < 60.0 {
        r.feed(t, 0.01, 0.0);
        t += 0.025;
    }
    assert!(
        r.window.len() <= ((KEEP + 0.1) / 0.025) as usize,
        "{}",
        r.window.len()
    );
    assert_eq!(r.part(1.0), 1.0);
}

#[test]
fn a_noisy_stick_near_the_middle_settles_after_a_while() {
    let mut r = Rest::default();
    let mut t = 0.0;
    let mut i = 0;
    // never still: every sample is a wobble and a half from the last
    while t < SETTLE_MAX - 0.2 {
        let j = if i % 2 == 0 { 0.025 } else { -0.025 };
        r.feed(t, 0.05 + j, j);
        t += 0.033;
        i += 1;
    }
    assert!(r.part(STILL_FOR) < 1.0, "{}", r.part(STILL_FOR));
    while t < SETTLE_MAX + 0.1 {
        let j = if i % 2 == 0 { 0.025 } else { -0.025 };
        r.feed(t, 0.05 + j, j);
        t += 0.033;
        i += 1;
    }
    assert_eq!(r.part(STILL_FOR), 1.0);
    let (x, y, w) = r.centre(STILL_FOR).unwrap();
    assert!((x - 0.05).abs() < 0.03 && y.abs() < 0.03, "{x} {y}");
    assert!(w > 0.02 && w < 0.05, "{w}");
}

#[test]
fn a_stick_held_still_away_from_the_middle_is_not_resting() {
    let mut w = Wizard::open(Stick::Left, vec![], false);
    w.step = Step::Centre;
    let (_, act) = still(&mut w, 0.0, 0.97, 0.0, STILL_FOR * 2.0);
    assert_eq!(act, Act::Nothing);
    assert_eq!(w.view().step, "centre");
    assert_eq!(w.view().progress, 0.0);
    // let go: it rests and is measured from then
    let (_, act) = still(&mut w, 4.0, 0.02, 0.0, STILL_FOR + 0.2);
    assert!(matches!(act, Act::Finish(_)), "{act:?}");
}

#[test]
fn a_quick_turn_counts_the_directions_it_passed() {
    // eight looks a turn (45 degrees apart): every direction between two looks is passed at the lesser reach
    let mut r = Rim::default();
    let mut done = false;
    for i in 0..=8 {
        let a = i as f32 / 8.0 * std::f32::consts::TAU;
        let m = if i % 2 == 0 { 0.95 } else { 0.9 };
        done |= r.feed(m * a.cos(), m * a.sin());
    }
    assert!(done);
    assert_eq!(r.turns, 1);
    assert!((r.reach() - 0.9).abs() < 0.01, "{}", r.reach());
    assert!(r.reached().iter().all(|x| *x));
    // a jump across (more than a quarter turn between looks) is not a rotation: only the look's direction counts
    let mut r = Rim::default();
    r.feed(1.0, 0.0);
    r.feed(-1.0, 0.0);
    assert!((r.progress() - 2.0 / 32.0).abs() < 1e-6, "{}", r.progress());
    // back inside the push radius, the sweep starts over
    r.feed(0.2, 0.0);
    r.feed(0.0, 1.0);
    assert!((r.progress() - 3.0 / 32.0).abs() < 1e-6, "{}", r.progress());
    assert_eq!(r.reached().iter().filter(|x| **x).count(), 3);
}

#[test]
fn the_view_keeps_the_dot_on_the_ring() {
    let mut w = Wizard::open(Stick::Left, vec![], false);
    w.feed(0.0, 1.0, 1.0);
    let v = w.view();
    assert!((v.x.hypot(v.y) - 1.0).abs() < 1e-5, "{} {}", v.x, v.y);
    assert!(v.x > 0.7 && v.y > 0.7);
    w.feed(0.1, 0.3, -0.4);
    assert_eq!((w.view().x, w.view().y), (0.3, -0.4));
    assert!(w.view().rim_reached.is_empty());
}

#[test]
fn what_was_found_becomes_the_zones() {
    // a stick that truly rests in the middle and reaches the edge: nothing to set
    let f = Found::from(0.004, 0.001, 0.995);
    assert_eq!((f.inner, f.outer), (0.0, 1.0));
    assert_eq!(f.lines()[0], "At rest the stick sat in the middle");
    assert_eq!(f.lines()[2], "Dead zone: none needed");
    assert_eq!(f.lines()[3], "Outer limit: the full range");
    // a drift of 3 % with a wobble of 0.5 %: 3 + 1.5 + 1 = 5.5 → 6 %; a reach of 93.7 %: 93 %
    let f = Found::from(0.03, 0.005, 0.937);
    assert!((f.inner - 0.06).abs() < 1e-6, "{}", f.inner);
    assert!((f.outer - 0.93).abs() < 1e-6, "{}", f.outer);
    assert_eq!(f.lines()[0], "At rest the stick sat 3 % from the middle");
    assert_eq!(f.lines()[1], "Fully pressed it reached 94 % of the way");
    assert_eq!(f.lines()[2], "Dead zone set to 6 %");
    assert_eq!(f.lines()[3], "Outer limit set to 93 %");
    // the ends: a huge drift stops at INNER_MAX, a short reach at OUTER_MIN
    let f = Found::from(0.6, 0.1, 0.3);
    assert_eq!(
        (f.inner, f.outer),
        (Deadzone::INNER_MAX, Deadzone::OUTER_MIN)
    );
    // applied to one stick, the other stick and the triggers stay; the rules hold
    let z = Deadzone {
        right_inner: 0.1,
        lt_min: 0.2,
        ..Deadzone::default()
    };
    let was = PadCal {
        zones: z,
        ..PadCal::default()
    };
    let z2 = Found::from(0.03, 0.005, 0.937)
        .apply(was, Stick::Left)
        .zones;
    assert!((z2.left_inner - 0.06).abs() < 1e-6 && (z2.left_outer - 0.93).abs() < 1e-6);
    assert_eq!((z2.right_inner, z2.right_outer, z2.lt_min), (0.1, 1.0, 0.2));
    let z3 = Found::from(0.03, 0.005, 0.937)
        .apply(was, Stick::Right)
        .zones;
    assert_eq!((z3.left_inner, z3.left_outer), (0.0, 1.0));
    assert!((z3.right_inner - 0.06).abs() < 1e-6);
}

#[test]
fn the_whole_flow_of_a_drifting_stick() {
    let mut w = Wizard::open(Stick::Left, vec!["a line".into()], false);
    let v = w.view();
    assert_eq!((v.step, v.stick, v.buttons.len()), ("test", "left", 1));
    assert_eq!(v.heading, "Left stick test");
    assert_eq!(v.legend, LEGEND);
    // up and down do nothing on one button; the stick drifting makes the chart say so after REST_FOR
    assert_eq!(w.key("down"), Act::Nothing);
    let (t, _) = still(&mut w, 0.0, 0.08, 0.0, REST_FOR + 0.2);
    assert_eq!(w.view().centre_verdict, "bad");
    assert_eq!(w.view().range_verdict, "", "not pushed yet");
    // Recalibrate: the host drops the zones, then arms
    assert_eq!(w.key("activate"), Act::Measure);
    assert_eq!(w.view().step, "rotate");
    assert_eq!(w.view().heading, "Left rotation");
    assert!(w.view().buttons.is_empty());
    assert_eq!(w.view().hint, "Press B to cancel");
    // samples before the arm, and within ARM_FOR of it, are not measured
    circle(&mut w, t, 0.97, 0.0, 0.0, 32);
    w.arm(t);
    let t2 = circle(&mut w, t, 0.97, 0.0, 0.0, 8);
    assert!(t2 < t + ARM_FOR, "the short circle ends within the arm");
    assert_eq!(w.view().turns, 0);
    assert!(w.view().rim.iter().all(|r| *r == 0.0), "{:?}", w.view().rim);
    assert!(w.view().rim_reached.iter().all(|r| !*r));
    // then six turns (the stick a little off its middle) take it to the rest step
    let mut t3 = t + ARM_FOR + 0.05;
    for turn in 1..=TURNS {
        t3 = circle(&mut w, t3, 0.96, 0.03, 0.0, 48);
        if turn < TURNS {
            assert_eq!(w.view().turns, turn, "turn {turn}");
            assert_eq!(w.view().step, "rotate");
            assert!(w.view().rim_reached.iter().all(|r| *r), "every direction");
        }
    }
    assert_eq!(w.view().step, "centre");
    assert_eq!(w.view().turns, TURNS);
    assert_eq!(w.view().heading, "Left stick at rest");
    assert!(w.view().rim.is_empty(), "the rim is the rotate step's");
    // the stick let go: it rests 3 % off; a wobble before it is still does not count
    w.feed(t3, 0.3, 0.1);
    let (t4, act) = still(&mut w, t3 + 0.1, 0.03, 0.0, STILL_FOR + 0.3);
    let Act::Finish(found) = act else {
        panic!("{act:?}")
    };
    assert!((found.offset - 0.03).abs() < 1e-4, "{}", found.offset);
    assert!(
        (found.inner - 0.04).abs() < 1e-6,
        "3 % + 1 % → 4 %: {}",
        found.inner
    );
    // the reach: 0.96 along the circle, less where the offset pulls it in (0.93 at the left)
    assert!(found.reach > 0.92 && found.reach < 0.97, "{}", found.reach);
    assert_eq!(found.outer, (found.reach * 100.0).floor() / 100.0);
    let v = w.view();
    assert_eq!((v.step, v.current), ("done", 0));
    assert_eq!(v.heading, "Calibration complete!");
    assert_eq!(v.buttons, ["Exit", "Try again", "Get help"]);
    assert_eq!(v.lines.len(), 4);
    assert_eq!(v.progress, 0.0);
    // the chart judges anew on the result (the pad's output now, not the raw stick)
    let (t5, _) = still(&mut w, t4, 0.0, 0.0, REST_FOR + 0.2);
    assert_eq!(w.view().centre_verdict, "good");
    w.feed(t5, 0.0, -0.98);
    assert_eq!(w.view().range_verdict, "good");
    // the cursor among the three buttons, at the ends it stays
    assert_eq!(w.key("down"), Act::Moved);
    assert_eq!(w.key("right"), Act::Moved);
    assert_eq!(w.key("down"), Act::Nothing);
    assert_eq!(w.view().current, 2);
    // Get help, then back to Done on the same button
    assert_eq!(w.key("activate"), Act::Moved);
    assert_eq!(w.view().step, "help");
    assert_eq!(w.view().lines, ["a line"]);
    assert_eq!(w.view().buttons, ["Back"]);
    assert_eq!(w.key("back"), Act::Back);
    assert_eq!((w.view().step, w.view().current), ("done", 2));
    // Try again measures anew; B there puts the old zones back
    assert_eq!(w.key("up"), Act::Moved);
    assert_eq!(w.key("activate"), Act::Measure);
    assert_eq!(w.view().step, "rotate");
    assert_eq!(w.key("back"), Act::Close { keep: false });
    // Exit keeps what was saved
    w.step = Step::Done;
    w.current = 0;
    assert_eq!(w.key("activate"), Act::Close { keep: true });
    assert_eq!(w.key("back"), Act::Close { keep: true });
}

#[test]
fn the_chart_judges_a_push_when_it_ends_or_reaches_the_edge() {
    let mut w = Wizard::open(Stick::Right, vec![], false);
    // a push to 0.9 and back: bad
    w.feed(0.0, 0.6, 0.0);
    assert_eq!(w.view().range_verdict, "", "still pushing");
    w.feed(0.1, 0.9, 0.0);
    w.feed(0.2, 0.2, 0.0);
    assert_eq!(w.view().range_verdict, "bad");
    // a push that reaches the edge is good at once, and stays good
    w.feed(0.3, 0.0, 0.97);
    assert_eq!(w.view().range_verdict, "good");
    w.feed(0.4, 0.0, 0.0);
    w.feed(0.5, 0.8, 0.0);
    w.feed(0.6, 0.0, 0.0);
    assert_eq!(w.view().range_verdict, "good");
    // the test step's B leaves with nothing to put back
    assert_eq!(w.key("back"), Act::Close { keep: true });
    // on the rotate and centre steps the keys but B do nothing
    w.key("activate");
    assert_eq!(w.key("down"), Act::Nothing);
    assert_eq!(w.key("activate"), Act::Nothing);
    w.step = Step::Centre;
    assert_eq!(w.key("activate"), Act::Nothing);
    assert_eq!(w.key("back"), Act::Close { keep: false });
}

#[test]
fn a_still_stick_in_the_middle_needs_no_dead_zone() {
    let mut w = Wizard::open(Stick::Left, vec![], false);
    w.key("activate");
    w.arm(0.0);
    let mut t = ARM_FOR + 0.1;
    for _ in 0..TURNS {
        t = circle(&mut w, t, 1.0, 0.0, 0.0, 40);
    }
    assert_eq!(w.view().step, "centre");
    let (_, act) = still(&mut w, t, 0.002, -0.001, STILL_FOR + 0.2);
    let Act::Finish(f) = act else {
        panic!("{act:?}")
    };
    assert_eq!((f.inner, f.outer), (0.0, 1.0));
    // the view while it rested showed the progress of the still time
    let mut w2 = Wizard::open(Stick::Left, vec![], false);
    w2.step = Step::Centre;
    w2.feed(0.0, 0.0, 0.0);
    w2.tick(STILL_FOR / 2.0);
    assert!(
        (w2.view().progress - 0.5).abs() < 0.01,
        "{}",
        w2.view().progress
    );
}

#[test]
fn the_words_and_the_help_by_controller() {
    assert_eq!(heading(Step::Test, Stick::Right, None), "Right stick test");
    assert_eq!(heading(Step::Rotate, Stick::Right, None), "Right rotation");
    assert!(body(Step::Rotate, None).contains("6 rotations"));
    assert_eq!(buttons(Step::Centre), &[] as &[&str]);
    assert_eq!(hint(Step::Help), "");
    assert_eq!(Stick::of_row("calib-left"), Some(Stick::Left));
    assert_eq!(Stick::of_row("calib-right"), Some(Stick::Right));
    assert_eq!(Stick::of_row("calib-zones"), None);
    assert_eq!(Stick::Right.axes(0.1, 0.2, 0.3, 0.4), (0.3, 0.4));
    assert!(help_lines("3537:100a@usb-1", "GameSir G7 Pro")[0].starts_with("GameSir G7 Pro"));
    assert!(help_lines("3537:1098@x", "")[0].starts_with("GameSir Nova 2 Lite"));
    assert!(help_lines("3537:1234@x", "")[0].starts_with("Most GameSir"));
    assert!(help_lines("045E:0B12@x", "")[0].starts_with("Xbox controllers"));
    assert!(help_lines("054c:0ce6@x", "")[0].starts_with("DualShock 4 and DualSense"));
    assert!(help_lines("057e:2009@x", "")[0].starts_with("Switch Pro"));
    assert!(help_lines("1209:0001@fake0", "Pad A")[0].contains("no calibration routine"));
    assert!(help_lines("", "")[0].contains("no calibration routine"));
    assert_eq!(View::closed().step, "");
    assert_eq!(View::closed().legend, LEGEND);
    // the arm is the rotate step's: on any other it is nothing
    let mut w = Wizard::open(Stick::Left, vec![], false);
    w.arm(1.0);
    assert_eq!(w.armed, None);
    w.key("activate");
    w.arm(1.0);
    assert_eq!(w.armed, Some(1.0 + ARM_FOR));
}

/// One whole measuring of a made-up stick by a wizard that `corrects`: it rests at (ox, oy) and its farthest way is
/// `r` round (ox, oy), or what `squash` makes of a point.
fn measured(
    corrects: bool,
    r: f32,
    ox: f32,
    oy: f32,
    squash: impl Fn(f32, f32) -> (f32, f32),
) -> (Wizard, Found) {
    let mut w = Wizard::open(Stick::Left, vec![], corrects);
    assert_eq!(w.key("activate"), Act::Measure);
    w.arm(0.0);
    let mut t = 1.0;
    for i in 0..=(TURNS as usize * 40) {
        let a = i as f32 / 40.0 * std::f32::consts::TAU;
        let (x, y) = squash(ox + r * a.cos(), oy + r * a.sin());
        w.feed(t, x, y);
        t += 0.033;
    }
    assert_eq!(w.step, Step::Centre, "the turns are done");
    let (_, act) = still(&mut w, t, ox, oy, 5.0);
    match act {
        Act::Finish(f) => (w, f),
        a => panic!("{a:?}"),
    }
}

/// What the fork makes of a sample with a correction (`Calibration::apply` there).
fn fixed(c: &StickCal, x: f32, y: f32) -> (f32, f32) {
    let one = |v: f32, less: f32, more: f32| {
        (if v >= 0.0 { v / more } else { v / less }).clamp(-1.0, 1.0)
    };
    (
        one(x - c.center_x, c.left, c.right),
        one(y - c.center_y, c.up, c.down),
    )
}

#[test]
fn a_drifting_stick_that_falls_short_is_corrected_to_the_middle_and_the_full_way() {
    // rests 8 % right and 5 % down, and cannot go past 0.84 to the right
    let short = |x: f32, y: f32| (x.clamp(-1.0, 0.84), y.clamp(-1.0, 1.0));
    let (w, f) = measured(true, 0.95, 0.08, 0.05, short);
    assert_eq!(f.written, Written::Correction);
    assert_eq!(
        (f.inner, f.outer),
        (0.0, 1.0),
        "no zones: the correction does it"
    );
    let (x, y) = fixed(&f.cal, 0.08, 0.05);
    assert!(x.hypot(y) < 0.002, "rests in the middle: {x} {y}");
    for (what, (x, y), want) in [
        ("right", (0.84, 0.05), (1.0, 0.0)),
        ("left", (-0.87, 0.05), (-1.0, 0.0)),
        ("down", (0.08, 1.0), (0.0, 1.0)),
        ("up", (0.08, -0.90), (0.0, -1.0)),
    ] {
        let (x, y) = fixed(&f.cal, x, y);
        assert!(
            (x - want.0).abs() < 0.03 && (y - want.1).abs() < 0.03,
            "{what}: {x} {y} {:?}",
            f.cal
        );
    }
    let v = w.view();
    assert_eq!(
        (v.written, v.written_text),
        ("correction", "Centre and range corrected")
    );
    assert_eq!(v.heading, "Calibration complete!");
    assert!(v.body.contains("before any game sees them"));
    assert!(
        !v.lines.iter().any(|l| l.contains("Outer limit")),
        "{:?}",
        v.lines
    );
    // the same stick where the running InputPlumber cannot correct: slice 1, zones and nothing else. A side short of
    // EDGE never finishes a turn there, 0.84 does.
    let (w, f) = measured(false, 0.95, 0.08, 0.05, short);
    assert_eq!(f.written, Written::Zones);
    assert!(f.cal.is_identity());
    assert!(f.inner > 0.09 && f.outer < 0.9, "{f:?}");
    let v = w.view();
    assert_eq!(
        (v.written, v.written_text),
        ("zones", "Dead zone and outer limit set")
    );
    assert!(
        v.body
            .contains("The dead zone and the outer limit of this stick were set")
    );
}

#[test]
fn a_good_stick_gets_no_correction() {
    let (w, f) = measured(true, 1.0, 0.0, 0.0, |x, y| (x, y));
    assert_eq!(f.written, Written::Nothing);
    assert!(f.cal.is_identity(), "{:?}", f.cal);
    assert_eq!((f.inner, f.outer), (0.0, 1.0));
    assert_eq!(f.apply(PadCal::default(), Stick::Left), PadCal::default());
    assert_eq!(w.view().written, "nothing");
}

#[test]
fn a_side_short_of_the_edge_still_finishes_its_turns_when_it_can_be_corrected() {
    // 0.65 to the left: EDGE would never count that side
    let (_, f) = measured(true, 1.0, 0.0, 0.0, |x, y| (x.max(-0.65), y));
    assert_eq!(f.written, Written::Correction);
    assert!((f.cal.left - 0.637).abs() < 0.005, "{:?}", f.cal);
    assert_eq!((f.cal.right, f.cal.up, f.cal.down), (1.0, 1.0, 1.0));
    // a lazy circle short of the edge all round is no turn: the stick was not pushed all the way
    let mut r = Rim::new(EDGE_SHORT);
    for i in 0..=96 {
        let a = i as f32 / 32.0 * std::f32::consts::TAU;
        r.feed(0.7 * a.cos(), 0.7 * a.sin());
    }
    assert_eq!(r.turns, 0);
}

#[test]
fn a_stick_too_far_off_is_refused_and_keeps_what_it_had() {
    let sides = Sides {
        left: 0.6,
        right: 1.0,
        up: 1.0,
        down: 1.0,
    };
    let was = PadCal {
        zones: Deadzone {
            left_inner: 0.12,
            ..Deadzone::default()
        },
        sticks: StickCals {
            left: Some(StickCal {
                center_x: 0.02,
                ..StickCal::default()
            }),
            right: None,
        },
    };
    for f in [
        Found::corrected((0.35, 0.0), 0.001, 0.6, sides),
        Found::corrected(
            (0.0, 0.0),
            0.001,
            0.4,
            Sides {
                left: 0.45,
                ..sides
            },
        ),
    ] {
        assert_eq!(f.written, Written::Refused, "{f:?}");
        assert_eq!(f.apply(was, Stick::Left), was);
        assert_eq!(f.lines().len(), 4);
    }
    // the limits themselves hold: what is written is what the layouts file keeps
    let f = Found::corrected((0.1, 0.0), 0.001, 0.7, Sides { left: 0.7, ..sides });
    assert_eq!(f.written, Written::Correction);
    assert_eq!(f.cal, f.cal.clamped());
}

#[test]
fn a_trembling_stick_gets_a_dead_zone_of_its_trembling_alone() {
    let sides = Sides {
        left: 1.0,
        right: 1.0,
        up: 1.0,
        down: 1.0,
    };
    let f = Found::corrected((0.001, 0.0), 0.01, 1.0, sides);
    assert_eq!(f.written, Written::DeadZone);
    assert!((f.inner - 0.04).abs() < 1e-6, "{}", f.inner);
    // beside a correction the resting place is not part of it, and a stretched side trembles more
    let f = Found::corrected(
        (0.1, 0.0),
        0.01,
        0.6,
        Sides {
            right: 0.8,
            ..sides
        },
    );
    assert_eq!(f.written, Written::Correction);
    assert!(f.inner > 0.04 && f.inner < 0.07, "{}", f.inner);
    assert_eq!(f.lines().last().unwrap(), "Dead zone set to 6 %");
}

#[test]
fn the_two_ways_never_add_up_and_the_rest_of_the_pad_stays() {
    let left = StickCal {
        center_x: 0.05,
        ..StickCal::default()
    };
    let right = StickCal {
        center_y: 0.07,
        ..StickCal::default()
    };
    let was = PadCal {
        zones: Deadzone {
            left_inner: 0.1,
            left_outer: 0.9,
            right_inner: 0.08,
            rt_min: 0.2,
            ..Deadzone::default()
        },
        sticks: StickCals {
            left: Some(left),
            right: Some(right),
        },
    };
    assert_eq!(
        (Stick::Left.cal(&was.sticks), Stick::Right.cal(&was.sticks)),
        (left, right)
    );
    // measuring drops the one stick's whole calibration
    let d = was.dropped(Stick::Left);
    assert_eq!(
        (d.zones.left_inner, d.zones.left_outer, d.sticks.left),
        (0.0, 1.0, None)
    );
    assert_eq!(
        (d.zones.right_inner, d.zones.rt_min, d.sticks.right),
        (0.08, 0.2, Some(right))
    );
    // zones take the correction away
    let c = Found::from(0.03, 0.005, 0.937).apply(was, Stick::Left);
    assert_eq!((c.sticks.left, c.sticks.right), (None, Some(right)));
    assert!((c.zones.left_inner - 0.06).abs() < 1e-6 && (c.zones.left_outer - 0.93).abs() < 1e-6);
    // a correction takes the zones away
    let sides = Sides {
        left: 1.0,
        right: 1.0,
        up: 1.0,
        down: 1.0,
    };
    let c = Found::corrected((0.1, 0.0), 0.001, 0.9, sides).apply(was, Stick::Right);
    assert_eq!((c.zones.right_inner, c.zones.right_outer), (0.0, 1.0));
    assert_eq!(
        (c.zones.left_inner, c.zones.rt_min, c.sticks.left),
        (0.1, 0.2, Some(left))
    );
    assert!((c.sticks.right.unwrap().center_x - 0.1).abs() < 1e-6);
}
