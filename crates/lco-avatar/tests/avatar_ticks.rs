//! The tick rule (4.5 J): a figure moves as long as somebody shows it, and nothing is asked for,
//! drawn or kept when nobody does.
mod common;
use common::stage::*;

fn one() -> World {
    let mut w = World::new();
    w.show(MAIN, vec![el("dash", "preset:1", 800.0)]);
    w.run(1.0);
    assert!(w.ticking(), "a figure that is shown moves");
    assert!(w.live(MAIN, "dash").is_some());
    w
}

/// what has to be true a while after the last figure went
fn nothing(w: &mut World, what: &str) {
    let (drawn, timers, tick) = (w.card.drawn.len(), w.timers, w.host.tick());
    let asks: usize = w.windows.values().map(|x| x.asks).sum();
    w.run(5.0);
    assert!(!w.ticking(), "{what}: the timer still runs");
    assert_eq!(w.card.drawn.len(), drawn, "{what}: something is drawn");
    assert!(w.card.held.is_empty(), "{what}: the card holds something");
    assert!(!w.host.report().holding, "{what}: something is kept");
    assert!(
        w.timers - timers <= 1,
        "{what}: {} timer calls",
        w.timers - timers
    );
    assert_eq!(w.host.tick(), tick, "{what}: the tick goes up");
    assert_eq!(
        w.windows.values().map(|x| x.asks).sum::<usize>(),
        asks,
        "{what}: somebody is asked"
    );
}

#[test]
fn avatar_ticks_stop_when_gone() {
    let mut w = one();
    // an `if` that has become false: the element is not there any more, the window draws one frame
    // without it
    w.window(MAIN).elements.clear();
    w.window(MAIN).busy = true;
    let frames = w.windows[&MAIN].frames;
    let tick = w.host.tick();
    w.run(0.10);
    assert!(w.windows[&MAIN].frames > frames);
    assert!(
        w.host.tick() - tick <= 5,
        "three ticks with a frame each, and no more: {}",
        w.host.tick() - tick
    );
    assert!(!w.ticking());
    assert_eq!(w.host.report().places, 0);
    assert!(w.card.held.is_empty(), "its textures are freed at once");
    w.run(2.0);
    nothing(&mut w, "gone");
    assert_eq!(w.card.cleared, 1, "and the rest after a second");
}

#[test]
fn avatar_ticks_stop_when_the_window_draws_nothing_else() {
    // the same in a window in which nothing else moves: it draws the one frame in which the element
    // goes, and then nothing. The ticks end too, after half a second without a frame.
    let mut w = one();
    w.window(MAIN).elements.clear();
    w.run(0.2);
    assert!(w.ticking(), "nobody can tell yet: no frame was drawn since");
    w.run(1.0);
    assert!(!w.ticking());
    w.run(2.0);
    nothing(&mut w, "no frames");
}

#[test]
fn avatar_ticks_stop_when_hidden() {
    // invisible, opacity 0, clipped away, outside the window: the element is there, but Slint does
    // not ask for its picture
    let mut w = one();
    w.window(MAIN).busy = true;
    w.element(MAIN, "dash").visible = false;
    w.run(0.2);
    assert!(!w.ticking());
    assert_eq!(w.host.report().places, 0);
    w.run(2.0);
    nothing(&mut w, "hidden");
    // shown again: it asks by itself
    w.element(MAIN, "dash").visible = true;
    w.run(0.2);
    assert!(w.ticking());
    assert!(w.live(MAIN, "dash").is_some());
}

#[test]
fn avatar_ticks_stop_when_the_window_is_hidden() {
    let mut w = one();
    w.window(MAIN).shown = false;
    w.run(1.5);
    assert!(
        !w.ticking(),
        "a window that draws no frames has no moving figures"
    );
    w.run(2.0);
    nothing(&mut w, "window hidden");
    let before = w.card.drawn.len();
    w.window(MAIN).shown = true;
    w.run(0.5);
    assert!(w.ticking(), "it moves again with the first frame");
    assert!(w.card.drawn.len() > before + 10);
}

#[test]
fn avatar_ticks_go_on_when_covered() {
    // a layer over the dashboard: Slint still draws what lies under it and asks for it. The theme
    // hides its figures then.
    let mut w = one();
    w.window(MAIN).elements.push(el("cover", "", 800.0));
    let n = w.card.drawn.len();
    w.run(1.0);
    assert!(w.ticking());
    assert!(
        (55..=65).contains(&(w.card.drawn.len() - n)),
        "{}",
        w.card.drawn.len() - n
    );
}

#[test]
fn avatar_ticks_two_windows() {
    let mut w = one();
    w.show(SECOND, vec![el("dash", "preset:2", 600.0)]);
    w.run(1.0);
    assert!(w.live(MAIN, "dash").is_some() && w.live(SECOND, "dash").is_some());
    assert_ne!(
        w.live(MAIN, "dash"),
        w.live(SECOND, "dash"),
        "the same name in two windows is two places"
    );
    // the second window goes out of sight: its figure stops, the first one's does not
    let second = w.live(SECOND, "dash").expect("live");
    w.window(SECOND).shown = false;
    w.run(1.5);
    let t = w.now;
    w.run(1.0);
    assert!(w.ticking());
    assert!(w.pictures(w.live(MAIN, "dash").expect("live"), t) >= 55);
    assert_eq!(w.pictures(second, t), 0);
    assert!(
        !w.card.held.contains_key(&second),
        "and what it had on the card is given back"
    );
    // frames of the first window say nothing about the second: its place stays, as a still
    assert_eq!(w.host.report().places, 2);
    w.window(SECOND).shown = true;
    w.run(0.5);
    assert!(w.live(SECOND, "dash").is_some());
}

#[test]
fn avatar_ticks_never_stop_too_early() {
    // a window that draws fewer frames than there are ticks (5 a second), and one that draws many
    // more
    for fps in [5.0, 24.0, 60.0, 144.0, 240.0] {
        let mut w = World::new();
        w.show(MAIN, vec![el("dash", "preset:1", 800.0)]);
        w.window(MAIN).fps = fps;
        w.run(1.0);
        let id = w
            .live(MAIN, "dash")
            .unwrap_or_else(|| panic!("live at {fps}"));
        for _ in 0..20 {
            w.run(0.5);
            assert!(w.ticking(), "{fps} frames a second");
            assert_eq!(w.live(MAIN, "dash"), Some(id), "{fps} frames a second");
        }
    }
}

#[test]
fn avatar_ticks_one_frame_each() {
    // the figure causes one frame for each tick, however fast the window could draw
    let mut w = one();
    let f = w.windows[&MAIN].frames;
    let a = w.windows[&MAIN].asks;
    w.run(10.0);
    let (f, a) = (w.windows[&MAIN].frames - f, w.windows[&MAIN].asks - a);
    assert!((590..=610).contains(&f), "{f} frames in ten seconds");
    assert!((590..=610).contains(&a), "{a} asks in ten seconds");
}

#[test]
fn avatar_ticks_by_the_stage() {
    let mut w = one();
    let s = lco_avatar::look::Stage {
        fps: 30,
        ..Default::default()
    };
    w.host.set_stage(&mut w.card, s, w.now);
    w.settle();
    w.run(1.0);
    let n = w.card.drawn.len();
    w.run(10.0);
    assert!(
        (295..=305).contains(&(w.card.drawn.len() - n)),
        "{}",
        w.card.drawn.len() - n
    );
}

#[test]
fn avatar_ticks_without_a_figure() {
    // windows that show no figure cost nothing, however much they draw
    let mut w = World::new();
    w.show(MAIN, vec![]);
    w.window(MAIN).busy = true;
    w.run(3.0);
    assert_eq!((w.timers, w.host.tick(), w.card.prepared), (0, 1, 0));
}

#[test]
fn avatar_ticks_calls_too_often_change_nothing() {
    let mut w = one();
    let t = w.host.tick();
    for _ in 0..1000 {
        w.host.timer(&mut w.card, w.now);
    }
    assert!(w.host.tick() - t <= 1);
    // a clock that stands still, goes back or is not a number does no harm
    for now in [w.now, 0.0, -5.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        w.host.timer(&mut w.card, now);
        w.host.before(&mut w.card, MAIN, now);
        w.host.after(&mut w.card, MAIN, now);
    }
    w.run(1.0);
    assert!(w.ticking());
}

/// It is a pull (the plan's 4.5 J): nobody has to be told that a figure is not shown any more, so
/// nobody can forget it.
#[test]
fn avatar_ticks_stop_has_no_show() {
    for (name, text) in [
        ("host.rs", include_str!("../src/host.rs")),
        ("bridge.rs", include_str!("../src/bridge.rs")),
    ] {
        for line in text.lines().filter(|l| l.contains("pub fn ")) {
            let f = line.split("pub fn ").nth(1).unwrap_or("");
            let f = f.split(['(', '<']).next().unwrap_or("");
            for word in [
                "show",
                "hide",
                "start",
                "stop",
                "begin",
                "end",
                "register",
                "unregister",
            ] {
                assert!(
                    f != word && !f.starts_with(&format!("{word}_")),
                    "{name}: `{f}`: figures are asked for, nobody switches them on or off"
                );
            }
        }
    }
}
