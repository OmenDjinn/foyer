//! The way from a game to the console, step by step without a screen. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::live::own_theme_tests::{Rig, rig_with};
use crate::live::start_page::tests::running;

/// A theme with a way in of its own, or without one; the console is on its way and the curtain comes down.
fn on_the_way(theme: &str) -> Rig {
    let r = rig_with(true, theme);
    r.live.focused.set(false);
    let a = &r.live.arrival;
    a.on.set(true);
    a.way.set(7);
    r
}

fn says(live: &Rc<Live>) -> String {
    text(&live.get("Lco", "arriving"))
}

/// Something that waits for the black, and whether it ran.
fn waits(live: &Rc<Live>) -> Rc<Cell<u32>> {
    let ran = Rc::new(Cell::new(0));
    let n = ran.clone();
    live.when_black(move |_| n.set(n.get() + 1));
    ran
}

const OWN: &str = "[motion]\narrive_ms = 600\n";

#[test]
fn a_theme_says_how_long_its_own_way_in_is() {
    let t = |s: &str| own_way(&s.parse::<toml::Table>().unwrap());
    assert_eq!(t("arrive_ms = 600"), Some(Duration::from_millis(600)));
    assert_eq!(t("arrive_ms = 90000"), Some(Duration::from_secs(3)));
    for none in ["", "arrive_ms = 0", "arrive_ms = -5", "arrive_ms = \"600\""] {
        assert_eq!(t(none), None, "{none:?}");
    }
}

#[test]
fn the_window_is_asked_for_when_the_game_has_gone_dark_and_at_once_without_a_way() {
    let r = on_the_way("");
    let live = &r.live;
    let ran = waits(live);
    live.curtain_told(6, Told::Black);
    assert_eq!(ran.get(), 0, "that was an earlier way");
    live.curtain_told(7, Told::Black);
    assert_eq!(ran.get(), 1);
    assert_eq!(waits(live).get(), 1, "black already");
    live.curtain_told(7, Told::Gone);
    assert_eq!(ran.get(), 1, "once");
    live.arrival_over();
    assert_eq!(waits(live).get(), 1, "nobody is on the way");
}

#[test]
fn a_desktop_without_a_curtain_goes_on_all_the_same() {
    let r = on_the_way(OWN);
    let ran = waits(&r.live);
    r.live.curtain_told(7, Told::Cannot);
    assert_eq!(ran.get(), 1);
    assert!(r.live.arrival.on.get(), "the theme still has its way in");
    r.live.come_in();
    assert_eq!(says(&r.live), "in");
}

#[test]
fn the_black_goes_when_the_console_was_drawn_in_front() {
    let r = on_the_way(OWN);
    let (live, a) = (&r.live, &r.live.arrival);
    live.arrival_drawn();
    assert_eq!(
        a.frames.get(),
        None,
        "drawn behind the game: that is no arrival"
    );
    live.curtain_told(7, Told::Black);
    live.arrival_focus(true);
    live.arrival_drawn();
    assert_eq!(a.frames.get(), Some(1));
    live.arrival_focus(false);
    assert_eq!(a.frames.get(), None, "it went behind again");
    live.arrival_focus(true);
    for _ in 0..FRAMES {
        assert!(a.frames.get().is_some());
        live.arrival_drawn();
    }
    assert_eq!(a.frames.get(), None);
}

#[test]
fn a_theme_with_a_way_in_is_told_and_any_other_one_is_not() {
    let r = on_the_way(OWN);
    r.live.come_in();
    assert_eq!(says(&r.live), "", "the game is still seen");
    r.live.curtain_told(7, Told::Black);
    r.live.come_in();
    assert_eq!(says(&r.live), "in");
    assert!(r.live.arrival.on.get());
    r.live.arrival_over();
    assert_eq!(
        (says(&r.live).as_str(), r.live.arrival.on.get()),
        ("", false)
    );

    let r = on_the_way("");
    r.live.curtain_told(7, Told::Black);
    r.live.come_in();
    assert_eq!(
        (says(&r.live).as_str(), r.live.arrival.on.get()),
        ("", false)
    );
}

#[test]
fn a_way_that_ends_early_leaves_nothing_behind() {
    let r = on_the_way(OWN);
    let ran = waits(&r.live);
    r.live.put("Lco", "arriving", s(IS_DARK));
    // back in the game, the guide opened again, or the time was over
    r.live.arrival_over();
    assert_eq!((says(&r.live).as_str(), ran.get()), ("", 0));
    r.live.curtain_told(7, Told::Black);
    r.live.arrival_focus(true);
    r.live.come_in();
    assert_eq!((says(&r.live).as_str(), ran.get()), ("", 0));
    assert_eq!(r.live.arrival.frames.get(), None);
}

/// Lco.starting: Home comes in.
fn comes_in(live: &Rc<Live>) -> bool {
    live.get("Lco", "starting") == b(true)
}

fn with_a_game() -> Rig {
    let r = on_the_way(OWN);
    r.live.tracked(vec![running()]);
    r
}

/// Whoever quits a game from the guide sees it go dark, and then Home: never the game once more, never Home twice.
#[test]
fn a_game_is_quit_in_the_dark_and_home_comes_in_with_the_console() {
    let r = with_a_game();
    let live = &r.live;
    live.quit_game("game 1");
    assert!(!live.running.borrow().is_empty(), "it is still seen");
    live.curtain_told(7, Told::Black);
    assert!(live.running.borrow().is_empty());
    assert!(!comes_in(live), "the console is not there yet");
    live.focus_changed(true);
    assert!(comes_in(live));
    live.come_in();
    live.start_is_over();
    live.arrival_over();
    assert!(!comes_in(live), "once");
}

/// The guide opened again, or the console never came: it is quit all the same, and Home is there without a show.
#[test]
fn a_game_that_was_quit_ends_whatever_becomes_of_the_way() {
    let r = with_a_game();
    r.live.quit_game("game 1");
    r.live.arrival_over();
    assert!(r.live.running.borrow().is_empty());

    let r = with_a_game();
    r.live.quit_game("game 1");
    r.live.curtain_told(7, Told::Black);
    r.live.arrival_over();
    assert!(!comes_in(&r.live));
    assert_eq!(r.live.get("Lco", "returning"), b(true));
}

/// The window asked for is still asked for when the black never came, and one that is there already is not hidden.
#[test]
fn a_way_that_was_too_long_or_not_needed_still_brings_the_console() {
    let r = on_the_way(OWN);
    let ran = waits(&r.live);
    r.live.arrival_no_more();
    assert_eq!((ran.get(), r.live.arrival.on.get()), (1, false));

    let r = on_the_way(OWN);
    let ran = waits(&r.live);
    r.live.put("Lco", "arriving", s(IS_DARK));
    r.live.arrival_focus(true);
    assert_eq!((ran.get(), r.live.arrival.on.get()), (1, false));
    assert_eq!(says(&r.live), "");
    // the curtain's thread says so a moment later
    r.live.curtain_told(7, Told::Black);
    r.live.come_in();
    assert_eq!(says(&r.live), "");
}

#[test]
fn a_trial_and_a_console_in_front_have_no_way_to_go() {
    let r = rig_with(true, OWN);
    r.live.focused.set(false);
    r.live.leave_game();
    assert!(!r.live.arrival.on.get(), "a trial never darkens a screen");
    r.live.arrival_over();
    assert_eq!(says(&r.live), "");
}

/// The order that keeps the pause out of a clip and the game's window out of sight, as it is written.
#[test]
fn the_black_waits_for_the_game_to_stand_still_and_the_window_for_the_black() {
    let src = include_str!("overlay.rs");
    let body = |f: &str| {
        let at = src.find(f).unwrap();
        &src[at..at + src[at..].find("\n    }\n").unwrap()]
    };
    let con = body("pub(super) fn to_console");
    let (still, dark) = (con.find("halt_note_front").unwrap(), con.find("leave_game"));
    assert!(still < dark.unwrap());
    assert!(con.contains("halt_then(|h| h.when_black(|h| h.console_front()))"));
    for f in [
        "fn overlay_open_on",
        "fn raise_game_for",
        "fn overlay_done",
        "fn console_front",
    ] {
        assert!(body(f).contains("arrival_over"), "{f}");
    }
}

/// Lumen and Iris have a way in and a sound of their own: the clock of their parts fits into the time they give.
#[test]
fn a_looks_parts_are_there_when_its_time_is_over() {
    for look in ["lumen", "iris"] {
        parts_are_there_when_the_time_is_over(look);
    }
}

fn parts_are_there_when_the_time_is_over(look: &str) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../themes")
        .join(look);
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap();
    let t: toml::Table = read("theme.toml").parse().unwrap();
    let time = own_way(t["motion"].as_table().unwrap()).unwrap();
    let src = read("theme.slint");
    let clock = src.split("comes-in := Timeline { length: ").nth(1).unwrap();
    let clock: u64 = clock.split("ms").next().unwrap().parse().unwrap();
    assert!(
        time >= Duration::from_millis(clock + 20),
        "{time:?}, {clock}"
    );
    let home = t["slot"].as_array().unwrap().iter().find(|s| {
        s.get("id").and_then(|v| v.as_str()) == Some(HOME)
            && s.get("kind").and_then(|v| v.as_str()) == Some("sound")
    });
    let file = home.unwrap()["fallback"].as_str().unwrap();
    assert!(dir.join(file).is_file(), "{file}");
}
