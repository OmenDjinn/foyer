use super::*;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[test]
fn only_a_pause_in_a_movement_is_a_stutter() {
    let t = Instant::now();
    let mut f = Frames::default();
    // (it begins at, something moves in it); each takes 2 ms
    for (at, moving) in [
        (0, true),
        (16, true),
        // 30 ms after the one before, in a movement
        (46, true),
        (62, false),
        // nothing moved: three seconds without a frame are none too many
        (3062, true),
        (3087, false),
    ] {
        f.begins(t + ms(at));
        f.ends(t + ms(at + 2), moving);
    }
    assert_eq!((f.n, f.late, f.gap), (6, 1, ms(30)));
    assert_eq!(f.told(), "frames=6 late=1 gap=30 draw=2.00 longest=2.0");
    // they start anew
    assert_eq!(f.told(), "frames=0 late=0 gap=0 draw=0.00 longest=0.0");
}

#[test]
fn the_time_behind_a_game_is_no_stutter_and_the_way_back_is_timed() {
    let t = Instant::now();
    let mut f = Frames::default();
    f.begins(t);
    // a movement goes on when the game comes to the front
    f.ends(t + ms(2), true);
    f.focus(false, t + ms(10));
    f.focus(true, t + ms(60_000));
    f.begins(t + ms(60_017));
    f.ends(t + ms(60_019), true);
    f.begins(t + ms(60_034));
    f.ends(t + ms(60_036), false);
    assert_eq!(
        f.told(),
        "frames=3 late=0 gap=17 draw=2.00 longest=2.0 back=19"
    );
    // said once
    assert!(!f.told().contains("back"));
    // twice in one minute: the slower one counts
    for (at, first) in [(70_000, 140), (80_000, 12)] {
        f.focus(true, t + ms(at));
        f.begins(t + ms(at + first - 2));
        f.ends(t + ms(at + first), false);
    }
    assert!(f.told().ends_with(" back=140"));
    // a frame whose begin nobody counted
    let mut f = Frames::default();
    f.ends(t, true);
    assert_eq!(f.n, 0);
}

#[test]
fn a_dark_screen_is_told_by_itself() {
    let t = Instant::now();
    let mut f = Frames::default();
    // something moves, and the screen goes off for an hour
    for at in [0, 1_900, 3_601_900] {
        f.begins(t + ms(at));
        f.ends(t + ms(at + 1), true);
    }
    assert_eq!(
        f.told(),
        "frames=3 late=1 gap=1900 draw=1.00 longest=1.0 pause=3600000"
    );
}

/// The hooks stay where the record needs them.
#[test]
fn the_hooks_are_in_place() {
    fn body<'a>(src: &'a str, name: &str) -> &'a str {
        let from = src.find(name).unwrap_or_else(|| panic!("no {name}"));
        let rest = &src[from..];
        &rest[..rest.find("\n    }\n").expect("its end")]
    }
    // switched on in the middle of a run: the way back before it is none it could time
    let tick = body(include_str!("memory_log.rs"), "fn memory_log_tick(");
    let (anew, words) = (
        tick.find("m.frames.take();").unwrap(),
        tick.find("self.memory_log_words()").unwrap(),
    );
    assert!(tick.contains("if begins || !on {") && anew < words);
    let watch = body(include_str!("../live.rs"), "fn watch(");
    assert!(watch.contains("self.memory_log_tick();"));
    let focus = body(include_str!("controller.rs"), "pub fn focus_changed(");
    let (log, back) = (
        focus.find("self.memory_log_focus(on);").unwrap(),
        focus.find("self.memory_back();").unwrap(),
    );
    assert!(log < back, "the way back is timed from its begin");
    let trim = body(include_str!("heap.rs"), "fn heap_tick(");
    assert!(trim.contains("memory_log::group()") && trim.contains("memory_log::trimmed("));
    let lib = include_str!("../lib.rs");
    for hook in [
        "l.frame_begins();",
        "l.frame_ends(",
        "live.memory_log_end();",
    ] {
        assert_eq!(lib.matches(hook).count(), 1, "{hook}");
    }
}
