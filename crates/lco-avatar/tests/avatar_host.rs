//! Gates, rest, stills, reactions (2.6, 3.10, 4.5 J).
mod common;
use common::stage::*;
use lco_avatar::host::*;
use lco_avatar::look::Stage;
use lco_avatar::plan;
use lco_avatar::refused::Refused;

fn one() -> World {
    let mut w = World::new();
    w.show(MAIN, vec![el("dash", "preset:1", 800.0)]);
    w.run(1.0);
    assert!(w.live(MAIN, "dash").is_some());
    w
}

fn plays(w: &World, p: PlaceId) -> Vec<(f64, Play)> {
    w.card
        .drawn
        .iter()
        .filter(|d| d.1 == p)
        .map(|d| (d.0, d.2.clone()))
        .collect()
}

/// the clips that run in a place's newest picture
fn runs(w: &World, p: PlaceId) -> Vec<String> {
    plays(w, p)
        .last()
        .map(|x| {
            x.1.layers
                .iter()
                .map(|l| clips()[l.clip].name.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// how much of its still is left in each picture of a place since a moment
fn rests(w: &World, p: PlaceId, since: f64) -> Vec<(f64, f32)> {
    let seen = plays(w, p).into_iter().filter(|x| x.0 >= since);
    seen.map(|x| (x.0 - since, x.1.rest)).collect()
}

#[test]
fn avatar_wakes_out_of_its_still() {
    // what moves begins exactly as the still stood that was shown before, and takes a second
    let mut w = World::new();
    w.show(MAIN, vec![el("dash", "preset:1", 800.0)]);
    w.run(2.0);
    let p = w.live(MAIN, "dash").expect("live");
    let seen = plays(&w, p);
    let (t, first) = seen[0].clone();
    let still = (first.rest, first.breath, first.look, first.blink);
    assert_eq!(still, (1.0, 0.0, (0.0, 0.0), 0.0));
    assert_eq!((first.own, first.floor, first.turn), (1.0, 1.0, 0.0));
    for (at, x) in &seen {
        assert!((x.breath - (1.0 - x.rest)).abs() < 1e-6);
        let k = (1.0 - (at - t)).max(0.0) as f32;
        let want = k * k * (3.0 - 2.0 * k);
        assert!((x.rest - want).abs() < 0.03, "{}: {}", at - t, x.rest);
    }
    let list = rests(&w, p, t);
    assert!(
        list.windows(2)
            .all(|r| r[1].1 <= r[0].1 && r[0].1 - r[1].1 < 0.04)
    );
    assert!(list.iter().all(|r| r.0 < 1.05 || r.1 == 0.0));
    // asked for something meanwhile it does not take its time
    let mut w = World::new();
    w.show(MAIN, vec![el("dash", "preset:1", 800.0)]);
    w.run(0.2);
    let p = w.live(MAIN, "dash").expect("live");
    let t = w.now;
    w.host.react(MAIN, "dash", "wave", w.now);
    w.run(0.5);
    let list = rests(&w, p, t);
    assert!(list[0].1 > 0.8 && list.windows(2).all(|r| r[0].1 - r[1].1 < 0.15));
    assert!(list.iter().all(|r| r.0 < 0.35 || r.1 == 0.0), "{list:?}");
    // and after a rest it wakes up again: from the still it was in when it stands calm, at once
    // when it was in the middle of a move; the gaps are tried one after the other so that both
    // happen, and no gap leaves it half way
    let mut calm = 0;
    for gap in [5.0, 5.5, 6.0, 6.5, 7.0, 7.5, 8.0, 8.5, 9.0, 9.5, 10.0] {
        let mut w = one();
        w.gate(Gate::Awake, false);
        w.run(gap);
        let t = w.now;
        w.gate(Gate::Awake, true);
        w.run(2.0);
        let p = w.live(MAIN, "dash").expect("live");
        let list = rests(&w, p, t);
        assert!(list.last().is_some_and(|r| r.1 == 0.0), "{gap}: {list:?}");
        assert!(
            list.windows(2)
                .all(|r| r[1].1 <= r[0].1 && r[0].1 - r[1].1 < 0.04),
            "{gap}"
        );
        calm += (list[0].1 == 1.0) as u32;
    }
    assert!(calm >= 1, "never woke from a still");
    // also a window that was not shown for a while
    let mut w = one();
    w.window(MAIN).shown = false;
    w.run(3.0);
    let t = w.now;
    w.window(MAIN).shown = true;
    w.run(2.0);
    let p = w.live(MAIN, "dash").expect("live");
    let list = rests(&w, p, t);
    assert!(
        list[0].1 == 1.0 && list.last().is_some_and(|r| r.1 == 0.0),
        "{list:?}"
    );
}

#[test]
fn avatar_wakes_from_nothing_when_it_comes_in() {
    // whoever comes into sight running, waving or seated was in no still
    for what in ["run:right", "arrive:left", "wave", "sit", "walk"] {
        let mut w = World::new();
        w.card.clips = (sided(), Some(0));
        w.host.react(MAIN, "dash", what, w.now);
        w.show(MAIN, vec![el("dash", "preset:1", 800.0)]);
        w.run(0.5);
        let p = w.live(MAIN, "dash").expect("live");
        let list = rests(&w, p, 0.0);
        assert!(list.iter().all(|r| r.1 == 0.0), "{what}: {:?}", list[0]);
    }
}

#[test]
fn avatar_gates_shut_while_it_wakes() {
    // it goes to rest from where it is: nothing jumps
    for after in [0.1, 0.4, 0.8] {
        let mut w = World::new();
        w.show(MAIN, vec![el("dash", "preset:1", 800.0)]);
        w.run(after);
        let p = w.live(MAIN, "dash").expect("live");
        w.gate(Gate::Awake, false);
        w.run(1.2);
        let list = rests(&w, p, 0.0);
        assert!(
            list.windows(2).all(|r| (r[0].1 - r[1].1).abs() < 0.05),
            "{after}"
        );
        assert_eq!(list.last().map(|r| r.1), Some(1.0), "{after}");
    }
}

#[test]
fn avatar_gates_come_to_rest_then_nothing() {
    for g in [Gate::Awake, Gate::NoGame] {
        let mut w = one();
        let p = w.live(MAIN, "dash").expect("live");
        let t = w.now;
        w.gate(g, false);
        assert!(!w.host.live());
        w.run(0.9);
        assert!(w.ticking(), "{g:?}: it comes to rest first");
        let seen = plays(&w, p);
        let rest: Vec<f32> = seen.iter().filter(|x| x.0 >= t).map(|x| x.1.rest).collect();
        assert!(
            rest.len() > 45 && rest.windows(2).all(|r| r[1] >= r[0]),
            "{g:?}: {rest:?}"
        );
        assert!(rest[0] < 0.05 && rest[rest.len() - 1] > 0.8);
        w.run(0.3);
        let last = plays(&w, p).last().expect("a picture").1.clone();
        assert_eq!(
            (last.rest, last.breath, last.look, last.blink),
            (1.0, 0.0, (0.0, 0.0), 0.0),
            "{g:?}: the last one is at rest"
        );
        assert!(!w.ticking(), "{g:?}");
        assert_eq!(w.card.backs_total, 1, "{g:?}: read back once");
        assert!(
            matches!(w.image(MAIN, "dash"), Shown::Still(_)),
            "{g:?}: its last picture as a still"
        );
        assert!(w.stills_made.is_empty(), "{g:?}: the CPU draws nothing");
        assert!(!w.card.held.contains_key(&p), "{g:?}");
        w.run(1.5);
        assert_eq!(
            w.card.cleared, 1,
            "{g:?}: everything is given back after a second"
        );
        assert!(!w.host.report().holding);
        let n = w.timers;
        w.run(60.0);
        assert_eq!(
            (w.timers, w.last_pace),
            (n, Pace::Off),
            "{g:?}: and then nothing at all"
        );
        // and back
        w.gate(g, true);
        w.run(0.5);
        assert!(w.live(MAIN, "dash").is_some(), "{g:?}: it lives again");
        assert!(w.ticking());
    }
}

#[test]
fn avatar_gates_opened_again_in_the_middle() {
    let mut w = one();
    let p = w.live(MAIN, "dash").expect("live");
    w.gate(Gate::Awake, false);
    w.run(0.5);
    w.gate(Gate::Awake, true);
    w.run(1.0);
    assert!(w.ticking());
    assert_eq!(w.live(MAIN, "dash"), Some(p));
    assert_eq!(w.card.cleared + w.card.backs_total, 0);
    assert_eq!(plays(&w, p).last().expect("a picture").1.rest, 0.0);
}

#[test]
fn avatar_gates_two_shut_one_opened() {
    let mut w = one();
    w.gate(Gate::Awake, false);
    w.gate(Gate::NoGame, false);
    w.run(4.0);
    w.gate(Gate::Awake, true);
    w.run(2.0);
    assert!(!w.host.live() && !w.ticking() && w.live(MAIN, "dash").is_none());
    w.gate(Gate::NoGame, true);
    w.run(0.5);
    assert!(w.live(MAIN, "dash").is_some());
}

#[test]
fn avatar_gates_rest_ends_also_without_frames() {
    // the window goes away while the figures come to rest: nobody draws the last picture, the end
    // comes all the same
    let mut w = one();
    w.gate(Gate::Awake, false);
    w.run(0.3);
    w.window(MAIN).shown = false;
    w.run(3.0);
    assert!(!w.ticking() && !w.host.report().closing && !w.host.report().holding);
    assert_eq!(w.card.cleared, 1);
    // also when it stops to draw in the last moment: a window that draws slowly is not waited for
    let mut w = one();
    w.gate(Gate::Awake, false);
    w.run(0.95);
    w.window(MAIN).shown = false;
    w.run(0.36);
    assert!(!w.ticking() && !w.host.report().closing, "1.31 s after");
    // all places go while it comes to rest
    let mut w = one();
    w.gate(Gate::Awake, false);
    w.run(0.3);
    w.window(MAIN).elements.clear();
    w.window(MAIN).busy = true;
    w.run(3.0);
    assert!(!w.ticking() && !w.host.report().closing && !w.host.report().holding);
    assert_eq!(w.card.cleared, 1);
}

/// Figures that the worker is still making ready when everybody goes to sleep: they are not waited
/// for.
#[test]
fn avatar_gates_figures_that_are_not_ready_yet() {
    let mut w = World::new();
    w.card.says = Ready::Wait;
    w.show(MAIN, vec![el("dash", "preset:1", 800.0)]);
    w.run(0.5);
    assert_eq!(w.host.report().waiting, 1);
    w.gate(Gate::Awake, false);
    assert_eq!(w.host.report().waiting, 0);
    w.run(3.0);
    assert!(matches!(w.image(MAIN, "dash"), Shown::Still(_)));
    assert!(!w.host.report().holding && !w.host.report().closing);
    assert_eq!(w.card.cleared, 1);
    // the worker's answer comes late: nobody begins now
    w.card.says = Ready::Yes;
    w.host.event(&mut w.card, Event::Ready, w.now);
    w.settle();
    w.run(2.0);
    assert!(w.card.held.is_empty() && !w.ticking());
    w.gate(Gate::Awake, true);
    w.run(0.5);
    assert!(w.live(MAIN, "dash").is_some());
}

#[test]
fn avatar_gates_motion_stops_at_once() {
    let mut w = one();
    let n = w.card.drawn.len();
    w.gate(Gate::Motion, false);
    w.run(2.0);
    assert_eq!(w.card.drawn.len(), n, "no motion, not even that to a rest");
    assert!(matches!(w.image(MAIN, "dash"), Shown::Still(_)));
    assert_eq!(w.stills_made.len(), 1);
    assert!(!w.ticking() && !w.host.report().holding);
}

#[test]
fn avatar_gates_the_card_goes() {
    let mut w = one();
    w.gate(Gate::Card, false);
    assert_eq!(w.card.cleared, 1);
    w.run(1.0);
    assert!(
        matches!(w.image(MAIN, "dash"), Shown::Still(_)),
        "the CPU draws one"
    );
    assert!(!w.ticking());
    w.gate(Gate::Card, true);
    w.run(0.5);
    assert!(w.live(MAIN, "dash").is_some());
}

#[test]
fn avatar_gates_without_a_card_everything_is_a_still() {
    let mut w = World::new();
    w.gate(Gate::Card, false);
    w.show(
        MAIN,
        (0..5)
            .map(|i| el(&format!("{i}"), &format!("preset:{}", i + 1), 400.0))
            .collect(),
    );
    w.window(MAIN).reports = false;
    w.run(2.0);
    assert!((0..5).all(|i| matches!(w.image(MAIN, &format!("{i}")), Shown::Still(_))));
    assert_eq!(w.stills_made.len(), 5);
    assert!(!w.ticking() && w.card.prepared == 0);
    w.run(2.0);
    assert!(
        w.forgotten >= 1,
        "the worker drops its models when it has nothing more to draw"
    );
    let n = w.timers;
    w.run(30.0);
    assert_eq!((w.timers, w.last_pace), (n, Pace::Off));
}

#[test]
fn avatar_gates_switched_off() {
    let mut w = one();
    w.show(SECOND, vec![el("s", "preset:2", 300.0)]);
    w.run(0.5);
    w.gate(Gate::Enabled, false);
    assert!(!w.host.available() && !w.host.live());
    w.run(0.5);
    assert_eq!(
        (w.image(MAIN, "dash"), w.image(SECOND, "s")),
        (Shown::Nothing, Shown::Nothing)
    );
    let r = w.host.report();
    assert_eq!(
        (r.places, r.stills, r.still_bytes, r.holding),
        (0, 0, 0, false)
    );
    assert!(w.card.held.is_empty() && !w.ticking() && w.forgotten == 1);
    w.run(10.0);
    assert!(!w.ticking());
    w.gate(Gate::Enabled, true);
    w.run(0.5);
    assert!(w.live(MAIN, "dash").is_some() && w.live(SECOND, "s").is_some());
    // also when it is switched on while something else keeps the figures still
    w.gate(Gate::Enabled, false);
    w.gate(Gate::NoGame, false);
    w.run(0.5);
    w.gate(Gate::Enabled, true);
    w.run(1.0);
    assert!(matches!(w.image(MAIN, "dash"), Shown::Still(_)));
}

#[test]
fn avatar_gates_a_place_that_comes_while_idle_gets_a_still() {
    let mut w = World::new();
    w.gate(Gate::Awake, false);
    w.show(MAIN, vec![el("dash", "preset:1", 800.0)]);
    w.run(1.0);
    assert!(matches!(w.image(MAIN, "dash"), Shown::Still(_)));
    assert_eq!((w.card.prepared, w.stills_made.len()), (0, 1));
    // one that changes its figure while it comes to rest
    let mut w = one();
    w.gate(Gate::Awake, false);
    w.run(0.4);
    w.element(MAIN, "dash").figure = "preset:3".into();
    w.run(4.0);
    assert!(matches!(w.image(MAIN, "dash"), Shown::Still(_)));
    assert!(!w.ticking() && !w.host.report().holding && w.card.held.is_empty());
}

#[test]
fn avatar_gates_a_worker_that_never_answers() {
    let mut w = one();
    w.card.lost = true;
    w.gate(Gate::Awake, false);
    w.run(3.5);
    assert!(
        !w.host.report().holding,
        "the card's memory is given back whether the picture has come or not"
    );
    w.run(1.0);
    assert!(
        matches!(w.image(MAIN, "dash"), Shown::Still(_)),
        "the CPU draws one in its place"
    );
}

#[test]
fn avatar_rest_if_nothing_can_be_read_back() {
    let mut w = one();
    w.card.dumb = true;
    w.gate(Gate::Awake, false);
    w.run(2.0);
    assert!(matches!(w.image(MAIN, "dash"), Shown::Still(_)));
    assert_eq!(w.stills_made.len(), 1);
    assert!(w.card.held.is_empty());
}

#[test]
fn avatar_presets_freed() {
    // the line-up and its pages of ten others, a hundred times: nothing grows
    let mut w = World::new();
    w.show(MAIN, vec![]);
    w.window(MAIN).busy = true;
    let mut most = 0;
    for n in 0..100 {
        let e = |i: usize| {
            el(
                &format!("row {i}"),
                &if n == 0 {
                    format!("preset:{}", i + 1)
                } else {
                    format!("preset:r{n}-{i}")
                },
                500.0,
            )
        };
        w.window(MAIN).elements = (0..10).map(e).collect();
        w.run(0.4);
        let r = w.host.report();
        assert_eq!((r.places, r.live), (10, 10), "set {n}");
        most = most.max(r.stills);
    }
    assert!(most <= STILLS + 10, "{most} stills");
    w.window(MAIN).elements.clear();
    w.run(3.0);
    let r = w.host.report();
    assert_eq!((r.places, r.live, r.holding), (0, 0, false));
    assert!(w.card.held.is_empty());
    // and as stills (the editor's choices)
    let mut w = World::new();
    w.gate(Gate::Card, false);
    w.show(MAIN, vec![]);
    for n in 1..40 {
        w.window(MAIN).elements = (0..10)
            .map(|i| el(&format!("row {i}"), &format!("preset:r{n}-{i}"), 300.0))
            .collect();
        w.run(0.5);
        let r = w.host.report();
        assert!(
            r.stills <= STILLS + 1 && r.still_bytes <= STILL_BYTES,
            "set {n}: {} stills, {} bytes",
            r.stills,
            r.still_bytes
        );
        assert!(
            (0..10).all(|i| matches!(w.image(MAIN, &format!("row {i}")), Shown::Still(_))),
            "set {n}"
        );
    }
    // pictures that were dropped are gone, and nothing that is shown was dropped
    for e in &w.windows[&MAIN].elements {
        let Shown::Still(id) = e.image else {
            panic!("a still")
        };
        assert!(w.ready.contains(&id));
    }
    assert!(w.ready.len() <= STILLS + 1);
}

#[test]
fn avatar_stills_of_choices() {
    // the editor's grid: the user's figure with one choice changed, made by the worker, kept
    let mut w = World::new();
    let hair = lco_avatar::builtin::rows()
        .row("hair")
        .expect("such a row")
        .clone();
    w.show(
        MAIN,
        hair.choices
            .iter()
            .map(|c| {
                el(
                    &format!("tile {}", c.id),
                    &format!("try:hair={}", c.id),
                    300.0,
                )
            })
            .collect(),
    );
    w.run(2.0);
    assert_eq!(w.stills_made.len(), hair.choices.len());
    assert!(!w.ticking() && w.card.prepared == 0, "tiles do not move");
    let mut looks: Vec<_> = w
        .stills_made
        .iter()
        .map(|s| s.0.look.clone().expect("a look").0["hair"].clone())
        .collect();
    looks.sort();
    let mut want: Vec<_> = hair.choices.iter().map(|c| c.id.clone()).collect();
    want.sort();
    assert_eq!(looks, want);
    // a second time they come off the shelf
    w.window(MAIN).elements.clear();
    w.window(MAIN).busy = true;
    w.run(5.0);
    assert_eq!(w.host.report().places, 0);
    let made = w.stills_made.len();
    w.window(MAIN).elements = hair
        .choices
        .iter()
        .map(|c| {
            el(
                &format!("again {}", c.id),
                &format!("try:hair={}", c.id),
                300.0,
            )
        })
        .collect();
    w.run(0.1);
    assert_eq!(w.stills_made.len(), made);
    assert!(
        w.windows[&MAIN]
            .elements
            .iter()
            .all(|e| matches!(e.image, Shown::Still(_)))
    );
}

#[test]
fn avatar_stills_nobody_shows_stay_a_minute() {
    let row = |n: usize| -> Vec<Element> {
        (0..n)
            .map(|i| el(&format!("card {i}"), &format!("preset:{}", i + 1), 200.0))
            .collect()
    };
    let mut w = World::new();
    w.gate(Gate::Card, false);
    w.show(MAIN, row(6));
    w.run(2.0);
    assert_eq!(w.host.report().stills, 6);
    // a page that comes back within the minute finds them
    w.window(MAIN).elements.clear();
    w.window(MAIN).busy = true;
    w.run(50.0);
    let r = w.host.report();
    assert_eq!((r.places, r.stills), (0, 6));
    w.window(MAIN).elements = row(6);
    w.run(0.1);
    let is = |e: &Element| matches!(e.image, Shown::Still(_));
    assert!(w.windows[&MAIN].elements.iter().all(is));
    assert_eq!(w.stills_made.len(), 6, "nothing is drawn anew");
    // that began the minute anew; after it nothing is left, and the app is told to give it back
    w.run(1.0);
    w.window(MAIN).elements.clear();
    w.run(3.0);
    let (n, at) = (w.forgotten, w.now);
    while w.host.report().stills > 0 {
        w.run(0.5);
        assert!(w.now - at < SHELF + 2.0, "never");
    }
    assert!(w.now - at > SHELF - 4.0, "{}", w.now - at);
    let r = w.host.report();
    assert_eq!((r.stills, r.still_bytes, r.holding), (0, 0, false));
    assert!(w.ready.is_empty() && w.forgotten > n);
    // and nobody is woken any more
    w.window(MAIN).busy = false;
    let n = w.timers;
    w.run(130.0);
    assert_eq!((w.timers, w.last_pace), (n, Pace::Off));
}

#[test]
fn avatar_stills_nobody_shows_stay_a_minute_from_the_last_that_went() {
    let mut w = World::new();
    w.gate(Gate::Card, false);
    let e = |k: usize| el(&format!("card {k}"), &format!("preset:{k}"), 200.0);
    w.show(MAIN, vec![e(1), e(2)]);
    w.window(MAIN).busy = true;
    w.run(2.0);
    w.window(MAIN).elements = vec![e(1)];
    w.run(50.0);
    w.window(MAIN).elements.clear();
    w.run(40.0);
    let r = w.host.report();
    assert_eq!((r.places, r.stills), (0, 2));
    w.run(30.0);
    assert_eq!((w.host.report().stills, w.last_pace), (0, Pace::Off));
}

#[test]
fn avatar_stills_nobody_waited_for_go_too() {
    // the place goes while its still is being made, or wants another one
    for change in [false, true] {
        let mut w = World::new();
        w.still_seconds = 8.0;
        w.gate(Gate::Card, false);
        w.show(MAIN, vec![el("card", "preset:1", 200.0)]);
        w.window(MAIN).busy = true;
        w.run(0.5);
        if change {
            w.element(MAIN, "card").figure = "preset:2".into();
        } else {
            w.window(MAIN).elements.clear();
        }
        w.run(20.0);
        let shown = usize::from(change);
        let r = w.host.report();
        assert_eq!((r.places, r.stills), (shown, shown + 1));
        w.run(SHELF);
        assert_eq!(w.host.report().stills, shown);
        assert_eq!(w.last_pace, Pace::Off);
    }
}

#[test]
fn avatar_stills_nobody_shows_while_figures_rest() {
    // a game runs, or nobody is at the pad: what is shown stays, what is not goes after a minute
    for g in [Gate::NoGame, Gate::Awake, Gate::Motion] {
        let mut w = World::new();
        w.show(MAIN, vec![el("dash", "preset:1", 800.0)]);
        w.run(1.0);
        for k in 2..6 {
            w.window(MAIN).elements = vec![
                el("dash", "preset:1", 800.0),
                el(
                    "tile",
                    &format!("try:height={}", ["small", "tall"][k % 2]),
                    200.0 + k as f32 * 16.0,
                ),
            ];
            w.run(0.5);
        }
        let before = w.host.report().stills;
        assert!(before >= 4, "{before}");
        w.gate(g, false);
        w.run(10.0);
        let shown = [w.image(MAIN, "dash"), w.image(MAIN, "tile")];
        assert!(shown.iter().all(|s| matches!(s, Shown::Still(_))));
        w.run(SHELF);
        assert_eq!(w.host.report().stills, 2, "{g:?}");
        assert_eq!([w.image(MAIN, "dash"), w.image(MAIN, "tile")], shown);
        for s in shown {
            let Shown::Still(id) = s else { unreachable!() };
            assert!(w.ready.contains(&id), "{g:?}");
        }
        assert_eq!(w.last_pace, Pace::Off);
        // and it begins again when the figures may move, off the shelf or not
        w.gate(g, true);
        w.run(1.0);
        assert!(w.live(MAIN, "dash").is_some());
    }
}

#[test]
fn avatar_stills_nobody_shows_wait_while_figures_move() {
    // as long as figures are shown and move, the shelf keeps what a page may show again
    let mut w = World::new();
    let dash = || el("dash", "preset:1", 800.0);
    w.show(MAIN, vec![dash(), el("tile", "try:height=tall", 200.0)]);
    w.run(1.0);
    let n = w.host.report().stills;
    w.window(MAIN).elements = vec![dash()];
    w.run(2.0 * SHELF);
    assert_eq!(w.host.report().stills, n);
    assert!(w.ticking());
    // nor do those go that a page of stills does not show at the moment
    let mut w = World::new();
    w.show(MAIN, vec![el("tile", "try:height=tall", 200.0)]);
    w.run(1.0);
    w.element(MAIN, "tile").figure = "try:height=small".into();
    w.run(2.0 * SHELF);
    let r = w.host.report();
    assert_eq!((r.stills, r.live, w.last_pace), (2, 0, Pace::Off));
}

#[test]
fn avatar_portrait_keeps_nothing_but_itself() {
    // the app's own still does not count as somebody who shows figures
    let mut w = World::new();
    w.show(MAIN, vec![el("dash", "preset:1", 800.0)]);
    w.host.ask(
        &mut w.card,
        Asker::App,
        "portrait",
        "preset:2",
        "head",
        256.0,
        w.now,
    );
    w.settle();
    w.run(2.0);
    assert!(w.ticking() && w.host.portrait().is_some());
    w.window(MAIN).elements.clear();
    w.window(MAIN).busy = true;
    w.run(4.0);
    let r = w.host.report();
    assert_eq!(
        (r.places, r.live, r.holding),
        (1, 0, false),
        "models go after a second"
    );
    assert!(w.forgotten > 0 && w.card.held.is_empty());
    w.run(SHELF);
    assert_eq!(w.host.report().stills, 1);
    let id = w.host.portrait().expect("it stays");
    assert!(w.ready.contains(&id));
    assert_eq!(w.last_pace, Pace::Off);
    // the same after a page that had only stills
    w.window(MAIN).elements = vec![el("tile", "try:height=tall", 200.0)];
    w.run(1.0);
    let r = w.host.report();
    assert_eq!((r.places, r.stills, r.holding), (2, 2, true));
    w.window(MAIN).elements.clear();
    w.run(6.0);
    let r = w.host.report();
    assert_eq!((r.places, r.stills, r.holding), (1, 2, false));
    w.run(SHELF);
    let r = w.host.report();
    assert_eq!((r.stills, w.last_pace), (1, Pace::Off));
    w.host.release(&mut w.card, "portrait");
    w.settle();
    w.run(SHELF + 1.0);
    let r = w.host.report();
    assert_eq!((r.places, r.stills, w.last_pace), (0, 0, Pace::Off));
}

#[test]
fn avatar_stills_newest_first_and_what_is_gone_never() {
    let mut w = World::new();
    w.gate(Gate::Card, false);
    w.show(MAIN, vec![]);
    // a page is scrolled quickly past thirty tiles; only the first one had begun
    for i in 0..30 {
        w.host.ask(
            &mut w.card,
            MAIN,
            &format!("tile {}", i % 3),
            &format!("preset:r{}-{}", i / 10 + 1, i % 10),
            "body",
            300.0,
            w.now,
        );
        w.settle();
    }
    w.run(3.0);
    assert!(
        w.stills_made.len() <= 4,
        "{} stills were made",
        w.stills_made.len()
    );
    // of those that are wanted, the one that was asked for last is made next
    let mut w = World::new();
    w.gate(Gate::Card, false);
    for i in 1..=5 {
        w.host.ask(
            &mut w.card,
            MAIN,
            &format!("tile {i}"),
            &format!("preset:{i}"),
            "body",
            300.0,
            w.now,
        );
        w.settle();
    }
    w.run(3.0);
    let look = |k: usize| w.host.cast.spec(&format!("preset:{k}")).expect("a figure");
    let made: Vec<_> = w.stills_made.iter().map(|s| s.0.clone()).collect();
    assert_eq!(made, [1, 5, 4, 3, 2].map(look));
}

/// A file of the user's that can be read and not drawn: he is told once, the place shows the figure
/// that stands for it, and nobody tries for ever.
#[test]
fn avatar_stills_of_a_file_that_cannot_be_drawn() {
    use lco_avatar::cast::OwnFile;
    let mut w = World::new();
    w.gate(Gate::Card, false);
    let f = OwnFile {
        id: "00000000000000aa".into(),
        label: "robot".into(),
        stamp: 7,
    };
    w.host.cast.folder(vec![f], None);
    w.host.recast(&mut w.card);
    w.refuse = Some(Refused::Cover);
    w.show(MAIN, vec![el("x", "file:00000000000000aa", 300.0)]);
    w.window(MAIN).busy = true;
    while w.host.cast.refused("00000000000000aa").is_none() {
        w.run(1.0 / 480.0);
        assert!(w.now < 102.0, "nobody is told");
    }
    assert_eq!(
        w.host.cast.refused("00000000000000aa"),
        Some(Refused::Cover.sentence())
    );
    let spec = w.host.cast.spec("file:00000000000000aa").expect("a figure");
    assert!(spec.outline, "{spec:?}");
    w.refuse = None;
    w.run(5.0);
    assert!(matches!(w.image(MAIN, "x"), Shown::Still(_)));
    assert!(w.stills_made.iter().all(|s| s.0.outline));
    assert_eq!(w.stills_made.len(), 1);
}

/// The worker was at it when its place went away: whoever keeps the pictures is told that nobody
/// wants this one.
#[test]
fn avatar_stills_that_come_too_late() {
    let mut w = World::new();
    w.gate(Gate::Card, false);
    w.host
        .ask(&mut w.card, MAIN, "x", "preset:1", "body", 300.0, w.now);
    let id = match &w.host.jobs()[..] {
        [Job::Still { id, .. }] => *id,
        l => panic!("{l:?}"),
    };
    w.host.leave(&mut w.card, MAIN, w.now);
    w.host.gate(&mut w.card, Gate::Enabled, false, w.now);
    w.host.gate(&mut w.card, Gate::Enabled, true, w.now);
    w.host.dropped();
    let late = Event::Still {
        id,
        bytes: 1000,
        result: Ok(()),
    };
    w.host.event(&mut w.card, late, w.now);
    assert_eq!(w.host.dropped(), [id]);
    assert_eq!(w.host.report().still_bytes, 0);
}

#[test]
fn avatar_stills_one_job_at_a_time() {
    let mut w = World::new();
    w.gate(Gate::Card, false);
    w.show(
        MAIN,
        (0..10)
            .map(|i| el(&format!("{i}"), &format!("preset:{}", i + 1), 300.0))
            .collect(),
    );
    for _ in 0..400 {
        w.run(1.0 / 240.0);
        assert!(
            w.jobs
                .iter()
                .filter(|j| matches!(j.1, Job::Still { .. }))
                .count()
                <= 1
        );
    }
    assert_eq!(w.stills_made.len(), 10);
    // places that show the same thing share one
    w.window(MAIN).elements.push(el("again", "preset:1", 300.0));
    w.run(0.5);
    assert_eq!(w.stills_made.len(), 10);
    assert_eq!(w.image(MAIN, "again"), w.image(MAIN, "0"));
}

/// A picture that grows while the worker is at something long: what was wanted in between is forgotten at once and does not pile up.
#[test]
fn avatar_stills_do_not_pile_up_behind_a_busy_worker() {
    let mut w = World::new();
    w.gate(Gate::Card, false);
    w.still_seconds = 20.0;
    w.show(
        MAIN,
        (0..8)
            .map(|k| el(&format!("p{k}"), "preset:1", 64.0))
            .collect(),
    );
    w.window(MAIN).busy = true;
    for k in 0..600 {
        for p in 0..8 {
            w.element(MAIN, &format!("p{p}")).h = 64.0 + ((k * 8 + p) % 120) as f32 * 16.0;
        }
        for p in 0..8 {
            let h = w.element(MAIN, &format!("p{p}")).h;
            w.host.ask(
                &mut w.card,
                MAIN,
                &format!("p{p}"),
                "preset:1",
                "body",
                h,
                w.now,
            );
        }
        w.settle();
        w.run(1.0 / 60.0);
        let n = w.host.report().stills;
        assert!(n <= 8 + 2, "{n} stills are wanted by eight places");
    }
}

#[test]
fn avatar_stills_that_fail() {
    let mut w = World::new();
    w.gate(Gate::Card, false);
    w.refuse = Some(Refused::Failed);
    w.show(MAIN, vec![el("x", "preset:1", 300.0)]);
    w.window(MAIN).busy = true;
    w.run(5.0);
    assert_eq!(w.image(MAIN, "x"), Shown::Nothing);
    assert!(w.jobs.is_empty(), "it is not tried for ever");
    assert_eq!(w.host.report().waiting, 0);
}

#[test]
fn avatar_reactions_and_their_cooldown() {
    let mut w = one();
    let p = w.live(MAIN, "dash").expect("live");
    assert!(w.host.react(MAIN, "dash", "wave", w.now));
    w.run(0.4);
    assert_eq!(
        runs(&w, p),
        ["wave"],
        "a reaction interrupts, with a cross-fade of 0.3 s"
    );
    assert!(
        !w.host.react(MAIN, "dash", "wave", w.now),
        "not twice in 20 s"
    );
    assert!(
        w.host.react(MAIN, "dash", "cheer", w.now),
        "another one is another one"
    );
    w.run(19.0);
    assert!(!w.host.react(MAIN, "dash", "wave", w.now));
    w.run(1.0);
    assert!(w.host.react(MAIN, "dash", "wave", w.now));
    // nobody is kept from leaving or from walking in
    for what in ["leave", "walk", "leave", "walk"] {
        assert!(w.host.react(MAIN, "dash", what, w.now), "{what}");
        w.run(0.1);
    }
    // unknown words, poses, and places nobody shows do nothing
    for what in [
        "",
        "dance",
        "model",
        "face:",
        "face:nothing",
        &"x".repeat(100),
    ] {
        assert!(!w.host.react(MAIN, "dash", what, w.now), "{what:.20}");
    }
    assert!(!w.host.react(MAIN, "nowhere", "wave", w.now));
    // while figures do not move, reactions do nothing
    w.gate(Gate::Awake, false);
    w.run(3.0);
    assert!(!w.host.react(MAIN, "dash", "stretch", w.now));
}

/// A theme that makes up names does not make the host remember them.
#[test]
fn avatar_reactions_made_up_names_are_not_kept() {
    let mut w = one();
    for k in 0..5000 {
        w.host.react(MAIN, "dash", &format!("dance {k}"), w.now);
        w.host.react(MAIN, &format!("nowhere {k}"), "wave", w.now);
    }
    assert!(w.host.report().gestures <= PLACES);
    for c in clips() {
        w.host.react(MAIN, "dash", &c.name, w.now);
    }
    assert!(w.host.report().gestures <= PLACES + clips().len());
    w.run(EARLY + 1.0);
    w.window(MAIN).elements.push(el("new", "preset:2", 300.0));
    w.run(0.5);
    assert!(w.host.report().gestures <= clips().len());
}

#[test]
fn avatar_reactions_cooldown_is_each_places_own() {
    let mut w = one();
    w.window(MAIN).elements.push(el("other", "preset:2", 300.0));
    w.run(0.5);
    assert!(w.host.react(MAIN, "dash", "wave", w.now));
    assert!(w.host.react(MAIN, "other", "wave", w.now));
}

#[test]
fn avatar_reactions_cross_fade() {
    let mut w = one();
    let p = w.live(MAIN, "dash").expect("live");
    let t = w.now;
    w.host.react(MAIN, "dash", "wave", w.now);
    w.run(1.0);
    let wave = clips()
        .iter()
        .position(|c| c.name == "wave")
        .expect("a clip");
    let weights: Vec<(f64, f32)> = plays(&w, p)
        .into_iter()
        .filter(|x| x.0 >= t)
        .map(|x| {
            (
                x.0 - t,
                x.1.layers
                    .iter()
                    .find(|l| l.clip == wave)
                    .map_or(0.0, |l| l.weight),
            )
        })
        .collect();
    assert!(
        weights.windows(2).all(|k| k[1].1 >= k[0].1 - 1e-6),
        "{weights:?}"
    );
    let full = weights
        .iter()
        .find(|k| k.1 >= 1.0)
        .expect("it is there in the end")
        .0;
    assert!((full - plan::FADE).abs() < 0.05, "after {full} s");
    assert!(weights.iter().any(|k| k.1 > 0.2 && k.1 < 0.8));
}

#[test]
fn avatar_reactions_wait_for_a_figure_that_comes() {
    // the line-up tells its figures to walk in before they were asked for, and while the worker
    // makes them ready
    let mut w = World::new();
    w.card.says = Ready::Wait;
    w.host.react(MAIN, "row 1", "walk", w.now);
    w.show(
        MAIN,
        vec![
            el("row 1", "preset:1", 400.0),
            el("row 2", "preset:2", 400.0),
        ],
    );
    w.run(0.2);
    w.host.react(MAIN, "row 2", "walk", w.now);
    w.card.says = Ready::Yes;
    w.host.event(&mut w.card, Event::Ready, w.now);
    w.settle();
    w.run(0.4);
    for n in ["row 1", "row 2"] {
        assert_eq!(runs(&w, w.live(MAIN, n).expect("live")), ["walk"], "{n}");
    }
    // but not for ever
    let mut w = World::new();
    w.host.react(MAIN, "late", "wave", w.now);
    w.run(EARLY + 0.5);
    w.show(MAIN, vec![el("late", "preset:1", 400.0)]);
    w.run(0.5);
    assert!(!runs(&w, w.live(MAIN, "late").expect("live")).contains(&"wave".to_string()));
}

/// a figure whose clips say more of themselves, on one pair of feet or the other
fn sided_one(stand: &str) -> (World, PlaceId) {
    let mut w = World::new();
    let c = sided();
    let at = c.iter().position(|c| c.name == stand);
    w.card.clips = (c, at);
    w.show(MAIN, vec![el("dash", "preset:1", 800.0)]);
    w.run(1.0);
    let p = w.live(MAIN, "dash").expect("live");
    (w, p)
}
/// what is seen of it now: the newest clip, the turn, the floor
fn seen(w: &World, p: PlaceId) -> (String, f32, f32) {
    let (_, x) = plays(w, p).pop().expect("a picture");
    let c = x.layers.last().map(|l| sided()[l.clip].name.clone());
    (c.unwrap_or_default(), x.turn, x.floor)
}

#[test]
fn avatar_reactions_to_a_side() {
    // the line-up: it runs in as long as the theme says so, brakes, stands, runs off
    let (mut w, p) = sided_one("idle");
    for _ in 0..8 {
        assert!(
            w.host.react(MAIN, "dash", "run:left", w.now),
            "no pause between"
        );
        w.run(0.4);
    }
    let (c, turn, floor) = seen(&w, p);
    assert_eq!((c.as_str(), turn, floor), ("run", -90.0, 1.0));
    assert!(w.host.react(MAIN, "dash", "arrive:left", w.now));
    w.run(0.2);
    let (c, turn, _) = seen(&w, p);
    assert_eq!((c.as_str(), turn), ("arrive", 0.0));
    w.run(1.5);
    assert_eq!(seen(&w, p).0, "idle");
    // the theme's own turn is added to it
    w.host.turn(MAIN, "dash", 30.0, w.now);
    assert!(w.host.react(MAIN, "dash", "leave:left", w.now));
    w.run(1.0);
    let (c, turn, _) = seen(&w, p);
    assert_eq!((c.as_str(), turn), ("run", -60.0));
    // nor is there a pause before it comes or leaves once more
    for what in ["arrive:left", "leave:left", "arrive:right", "leave:left"] {
        assert!(w.host.react(MAIN, "dash", what, w.now), "{what}");
        w.run(0.4);
    }
    w.run(0.6);
    // a rest is a rest: it stands as the theme has turned it
    w.gate(Gate::Awake, false);
    w.run(0.5);
    let (_, turn, _) = seen(&w, p);
    assert!(turn > -60.0 && turn < 30.0, "{turn}");
    w.run(0.7);
    let (_, turn, _) = seen(&w, p);
    assert_eq!(turn, 30.0);
    // on the other feet the other clips
    let (mut w, p) = sided_one("idle-m");
    for (what, want) in [
        ("leave:left", "leave-m"),
        ("arrive:left", "arrive-2-m"),
        ("wave", "wave-m"),
    ] {
        assert!(w.host.react(MAIN, "dash", what, w.now), "{what}");
        w.run(0.1);
        assert_eq!(seen(&w, p).0, want);
    }
    assert!(
        !w.host.react(MAIN, "dash", "wave", w.now),
        "not twice in 20 s"
    );
    // a clip to stand in goes round too, and is a gesture like any other when a theme asks for it
    assert!(w.host.react(MAIN, "dash", "idle", w.now));
    assert!(!w.host.react(MAIN, "dash", "idle", w.now));
    for what in ["wave:left", "run:", "run:up", ":left", "model"] {
        assert!(!w.host.react(MAIN, "dash", what, w.now), "{what}");
    }
    // the app's own words find the other feet too
    let mut w = World::new();
    let mut c = sided();
    c.iter_mut()
        .for_each(|c| c.name = c.name.replace("jump", "cheer"));
    let at = c.iter().position(|c| c.name == "idle-m");
    w.card.clips = (c, at);
    w.show(MAIN, vec![el("me", "me", 800.0)]);
    w.run(0.5);
    w.host.cast.press(w.now);
    w.host.cast.choose("preset:2", w.now);
    w.host.recast(&mut w.card);
    w.settle();
    w.run(0.6);
    let p = w.live(MAIN, "me").expect("live");
    let (_, x) = plays(&w, p).pop().expect("a picture");
    let last = x.layers.last().expect("a layer").clip;
    assert_eq!(w.card.clips.0[last].name, "cheer-m");
}

#[test]
fn avatar_reactions_take_its_own_turn_away() {
    // whoever runs looks to where he runs; he stands as he was made from the moment he arrives
    let own = |w: &World, p| plays(w, p).pop().expect("a picture").1.own;
    let (mut w, p) = sided_one("idle");
    assert_eq!(own(&w, p), 1.0);
    let t = w.now;
    for _ in 0..4 {
        w.host.react(MAIN, "dash", "run:left", w.now);
        w.run(0.4);
    }
    let list: Vec<(f64, f32)> = plays(&w, p)
        .iter()
        .filter(|x| x.0 >= t)
        .map(|x| (x.0 - t, x.1.own))
        .collect();
    let at = |s: f64| list.iter().find(|f| f.0 >= s).expect("a picture").1;
    assert!(at(0.0) > 0.8 && at(0.15) > 0.2 && at(0.15) < 0.6 && at(1.0) == 0.0);
    assert!(list.windows(2).all(|f| (f[0].1 - f[1].1).abs() < 0.2));
    // it comes back while it brakes
    w.host.react(MAIN, "dash", "arrive:left", w.now);
    w.run(0.4);
    assert!(seen(&w, p).0 == "arrive" && own(&w, p) > 0.8);
    w.run(1.5);
    assert_eq!(own(&w, p), 1.0);
    // and goes while it turns away
    w.host.react(MAIN, "dash", "leave:left", w.now);
    w.run(0.3);
    assert_eq!(seen(&w, p).0, "leave-2");
    assert!(own(&w, p) < 0.3, "{}", own(&w, p));
    // a rest is a rest
    w.gate(Gate::Awake, false);
    w.run(1.2);
    assert_eq!(own(&w, p), 1.0);
    // who walks and sits stands as he was made
    let (mut w, p) = sided_one("idle");
    w.host.react(MAIN, "dash", "sit", w.now);
    w.run(1.0);
    assert_eq!(own(&w, p), 1.0);
    w.host.react(MAIN, "dash", "walk", w.now);
    w.run(0.7);
    assert!(own(&w, p) < 0.1);
    // one that comes into sight running has not stood there before, nor has one that sits
    let mut w = World::new();
    w.card.clips = (sided(), Some(0));
    w.host.react(MAIN, "row 1", "run:right", w.now);
    w.host.react(MAIN, "row 2", "sit", w.now);
    w.show(
        MAIN,
        vec![
            el("row 1", "preset:1", 400.0),
            el("row 2", "preset:2", 400.0),
        ],
    );
    w.run(0.5);
    let first = |w: &World, place: &str| {
        let p = w.live(MAIN, place).expect("live");
        plays(w, p).remove(0).1
    };
    assert_eq!(first(&w, "row 1").own, 0.0);
    assert_eq!(
        (first(&w, "row 2").own, first(&w, "row 2").floor),
        (1.0, 0.0)
    );
}

#[test]
fn avatar_reactions_to_a_side_wait_for_the_figure() {
    let mut w = World::new();
    w.card.clips = (sided(), Some(0));
    w.host.react(MAIN, "row 1", "run:right", w.now);
    w.show(MAIN, vec![el("row 1", "preset:1", 400.0)]);
    w.run(0.5);
    let p = w.live(MAIN, "row 1").expect("live");
    let (c, turn, _) = seen(&w, p);
    assert_eq!((c.as_str(), turn), ("run", 90.0));
}

#[test]
fn avatar_floor_goes_and_comes() {
    let (mut w, p) = sided_one("idle");
    let t = w.now;
    assert!(w.host.react(MAIN, "dash", "sit", w.now));
    w.run(1.5);
    assert_eq!(seen(&w, p).0, "sit");
    assert!(w.host.react(MAIN, "dash", "sit", w.now), "it stays seated");
    w.run(15.0);
    let floor: Vec<(f64, f32)> = plays(&w, p)
        .iter()
        .filter(|x| x.0 >= t)
        .map(|x| (x.0 - t, x.1.floor))
        .collect();
    let at = |s: f64| floor.iter().find(|f| f.0 >= s).expect("a picture").1;
    assert!(at(0.0) > 0.8 && at(0.15) > 0.2 && at(0.15) < 0.6);
    assert!(at(0.9) == 0.0 && at(10.0) == 0.0);
    // it gets up after two rounds, and the floor is back
    assert!(at(0.8 + 12.8 + 0.2) > 0.3 && at(15.5) == 1.0);
    // never in one step
    assert!(floor.windows(2).all(|f| (f[0].1 - f[1].1).abs() < 0.2));
    // a rest has a floor
    assert!(w.host.react(MAIN, "dash", "sit", w.now));
    w.run(2.0);
    assert_eq!(seen(&w, p).2, 0.0);
    w.gate(Gate::NoGame, false);
    w.run(1.2);
    assert_eq!(seen(&w, p).2, 1.0);
}

#[test]
fn avatar_faces_stay_two_seconds() {
    let mut w = one();
    let p = w.live(MAIN, "dash").expect("live");
    let t = w.now;
    assert!(w.host.react(MAIN, "dash", "face:smile", w.now));
    w.run(3.0);
    let on: Vec<f64> = plays(&w, p)
        .into_iter()
        .filter(|x| !x.1.face.is_empty())
        .map(|x| x.0 - t)
        .collect();
    let last = on.last().copied().unwrap_or(0.0);
    assert!(
        on[0] < 0.05 && (last - FACE).abs() < 0.05,
        "{:?} to {last}",
        on[0]
    );
    // while a face is on the blink is still sent: the figure decides (`face::owns_eyes`) whether
    // the face has the eyes; asleep nobody blinks
    let mut x = World::new();
    let name = |k: usize| format!("card {k}");
    x.show(
        MAIN,
        (0..12).map(|k| el(&name(k), "preset:1", 300.0)).collect(),
    );
    x.run(0.5);
    let mut blinks = [0, 0];
    for round in 0..4 {
        if round % 2 == 1 {
            (0..12).for_each(|k| {
                x.host.react(MAIN, &name(k), "face:smile", x.now);
            });
        }
        let t = x.now;
        x.run(FACE - 0.05);
        let seen = x.card.drawn.iter().filter(|d| d.0 > t + 0.1);
        blinks[round % 2] += seen.filter(|d| d.2.blink > 0.0).count();
        x.run(0.3);
    }
    assert!(blinks[0] > 0 && blinks[1] > 0, "{blinks:?}");
    // the pad's bumper is pressed again and again: every press counts, there is no cooldown for
    // faces
    for _ in 0..5 {
        assert!(w.host.react(MAIN, "dash", "face:wow", w.now));
        w.run(0.1);
    }
    // every face is known by a name the built-in figure has
    let m = &common::body("a").model;
    for (f, names) in FACES {
        assert!(
            names.iter().any(|n| m.exprs.contains_key(*n)),
            "face:{f}: the figure has none of {names:?}"
        );
    }
    for f in ["smile", "frown", "wow", "wink"] {
        assert!(FACES.iter().any(|x| x.0 == f), "the API names face:{f}");
    }
}

#[test]
fn avatar_turn_and_look() {
    let mut w = one();
    let p = w.live(MAIN, "dash").expect("live");
    w.host.turn(MAIN, "dash", 90.0, w.now);
    w.host.look(MAIN, "dash", 1.0, -1.0, w.now);
    w.run(1.0);
    let x = plays(&w, p).last().expect("a picture").1.clone();
    assert!(
        (x.turn - 90.0).abs() < 0.5
            && (x.look.0 - 40.0).abs() < 0.5
            && (x.look.1 + 22.0).abs() < 0.5,
        "{x:?}"
    );
    // more than a turn: never spins back through all of it
    for _ in 0..50 {
        w.host.turn(MAIN, "dash", 300.0, w.now);
        w.run(0.05);
    }
    w.run(2.0);
    let x = plays(&w, p).last().expect("a picture").1.clone();
    assert!(x.turn.abs() <= 720.0);
    // what is no number changes nothing
    let before = plays(&w, p).last().expect("a picture").1.turn;
    for v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        w.host.turn(MAIN, "dash", v, w.now);
        w.host.look(MAIN, "dash", v, v, w.now);
    }
    w.run(1.5);
    let x = plays(&w, p).last().expect("a picture").1.clone();
    assert!(
        x.turn == before && x.look.0.is_finite() && x.look.1.is_finite(),
        "{x:?}"
    );
    w.host.turn(MAIN, "dash", f32::MAX, w.now);
    w.run(0.5);
    assert!(plays(&w, p).last().expect("a picture").1.turn.abs() <= 1080.0);
    // while figures do not move, turning does nothing: no stills are made for it
    w.gate(Gate::Awake, false);
    w.run(3.0);
    let n = w.stills_made.len();
    for _ in 0..24 {
        w.host.turn(MAIN, "dash", 15.0, w.now);
        w.run(0.1);
    }
    assert_eq!(w.stills_made.len(), n);
}

#[test]
fn avatar_turn_of_a_still_goes_in_steps() {
    // the thirteenth place is a still although figures may move: it can be turned, in steps of 15
    // degrees, so at most 24 pictures
    let mut w = World::new();
    w.show(
        MAIN,
        (0..13)
            .map(|i| {
                el(
                    &format!("{i}"),
                    "preset:1",
                    if i == 12 { 300.0 } else { 600.0 },
                )
            })
            .collect(),
    );
    w.run(1.0);
    let n = w.stills_made.len();
    for _ in 0..200 {
        w.host.turn(MAIN, "12", 4.0, w.now);
        w.settle();
        w.run(0.05);
    }
    let made = w.stills_made.len() - n;
    assert!((1..=24).contains(&made), "{made} stills");
    assert!(
        w.stills_made
            .iter()
            .all(|s| s.3 % 15 == 0 && (0..360).contains(&s.3))
    );
}

/// A figure that was live has its own last picture when somebody larger takes its place. Turned, it
/// needs another one.
#[test]
fn avatar_turn_of_a_still_that_has_its_last_picture() {
    let mut w = World::new();
    w.show(
        MAIN,
        (0..12)
            .map(|i| el(&format!("{i}"), "preset:1", 300.0 + 16.0 * i as f32))
            .collect(),
    );
    w.run(1.0);
    assert!(w.live(MAIN, "0").is_some());
    w.window(MAIN).elements.push(el("large", "preset:2", 900.0));
    w.run(1.0);
    let own = w.image(MAIN, "0");
    assert!(matches!(own, Shown::Still(_)) && w.stills_made.is_empty());
    w.host.turn(MAIN, "0", 90.0, w.now);
    w.settle();
    w.run(1.0);
    assert_eq!(w.stills_made.last().map(|s| s.3), Some(90));
    assert!(matches!(w.image(MAIN, "0"), Shown::Still(_)) && w.image(MAIN, "0") != own);
}

/// The app's own words go to the user's figure, in every window, and to nobody else.
#[test]
fn avatar_says_it_to_me_alone() {
    for (say, clip) in [
        (Say::Chosen, "cheer"),
        (Say::GameStarts, "thumb"),
        (Say::BackFromLongGame, "stretch"),
    ] {
        let mut w = World::new();
        w.host.cast.form_open();
        w.host.recast(&mut w.card);
        w.show(MAIN, vec![el("a", "me", 500.0), el("b", "preset:1", 400.0)]);
        w.show(SECOND, vec![el("c", "me", 500.0)]);
        w.run(1.0);
        w.host.say(say, w.now);
        w.run(0.4);
        let of = |a, n| runs(&w, w.live(a, n).expect("live"));
        assert_eq!(of(MAIN, "a"), [clip], "{say:?}");
        assert_eq!(of(SECOND, "c"), [clip], "{say:?}");
        assert!(!of(MAIN, "b").contains(&clip.to_string()), "{say:?}");
        // it is not kept back by a cooldown: that is for themes
        w.run(0.3);
        w.host.say(say, w.now);
        w.run(0.4);
        let of = |a, n| runs(&w, w.live(a, n).expect("live"));
        assert_eq!(of(MAIN, "a"), [clip], "{say:?}");
    }
}

#[test]
fn avatar_never_in_step() {
    let mut w = World::new();
    w.show(
        MAIN,
        vec![el("a", "preset:1", 500.0), el("b", "preset:1", 500.0)],
    );
    w.show(SECOND, vec![el("a", "preset:1", 500.0)]);
    w.run(20.0);
    let at = |a: Asker, n: &str| {
        plays(&w, w.live(a, n).expect("live"))
            .last()
            .expect("a picture")
            .1
            .clone()
    };
    let (x, y, z) = (at(MAIN, "a"), at(MAIN, "b"), at(SECOND, "a"));
    assert!(x.layers != y.layers && x.layers != z.layers && y.layers != z.layers);
    assert!(x.time != y.time && x.time != z.time);
}

#[test]
fn avatar_stage_changes_everything_shown() {
    let mut w = one();
    w.show(SECOND, vec![el("s", "preset:2", 300.0)]);
    w.run(0.5);
    let s = Stage {
        aspect: 0.6,
        fill: 0.5,
        ..Stage::default()
    };
    w.host.set_stage(&mut w.card, s, w.now);
    w.settle();
    w.run(1.0);
    let p = w.live(MAIN, "dash").expect("live");
    assert_eq!((w.card.held[&p].2, w.card.held[&p].3), (480, 800));
    // stills too, and not those of before off the shelf
    let mut x = World::new();
    x.gate(Gate::Card, false);
    x.show(MAIN, vec![el("still", "preset:1", 800.0)]);
    x.window(MAIN).busy = true;
    x.run(1.0);
    let before = x.image(MAIN, "still");
    assert_eq!(x.stills_made.len(), 1);
    x.host.set_stage(&mut x.card, s, x.now);
    x.settle();
    assert!(!x.ready.iter().any(|id| Shown::Still(*id) == before));
    x.run(1.0);
    assert_eq!(x.stills_made.len(), 2);
    assert!(matches!(x.image(MAIN, "still"), Shown::Still(_)) && x.image(MAIN, "still") != before);
    // numbers that cannot be drawn are put right
    for s in [
        Stage {
            fill: f32::NAN,
            fov: 0.0,
            aspect: 1e9,
            eye: -5.0,
            feet: f32::INFINITY,
            mirror: -1.0,
            mirror_length: 0.0,
            shadow: 9.0,
            fps: 0,
        },
        Stage {
            fps: 100_000,
            ..Stage::default()
        },
    ] {
        w.host.set_stage(&mut w.card, s, w.now);
        let g = *w.host.stage();
        assert!(g == g.sane() && (g.fps == 30 || g.fps == 60), "{g:?}");
    }
}

#[test]
fn avatar_portrait_stays_until_it_is_let_go() {
    let mut w = World::new();
    w.host.cast.form_open();
    w.host.recast(&mut w.card);
    w.host.ask(
        &mut w.card,
        Asker::App,
        lco_avatar::bridge::PORTRAIT,
        "me",
        "head",
        256.0,
        w.now,
    );
    w.settle();
    w.show(MAIN, vec![el("x", "preset:1", 300.0)]);
    w.window(MAIN).busy = true;
    w.run(10.0);
    assert!(
        w.host.portrait().is_some(),
        "nobody asks for it in every frame, it stays"
    );
    assert_eq!(
        w.stills_made
            .iter()
            .filter(|s| s.1 == lco_avatar::look::View::Head)
            .count(),
        1
    );
    // a hundred other stills later, too: what is shown is not what makes room
    let first = w.host.portrait();
    w.gate(Gate::Card, false);
    for n in 1..=10 {
        for i in 0..10 {
            w.element(MAIN, "x").figure = format!("preset:r{n}-{i}");
            w.run(0.2);
        }
    }
    let (made, kept) = (w.stills_made.len(), w.host.report().stills);
    assert!(
        made > STILLS && kept <= STILLS + 1,
        "{made} made, {kept} kept"
    );
    assert_eq!(w.host.portrait(), first);
    assert!(w.ready.iter().any(|id| Some(*id) == first));
    w.gate(Gate::Card, true);
    // another figure: another portrait, and the old one stays until that is there
    w.host.cast.form_set(
        "hair",
        lco_avatar::builtin::rows()
            .row("hair")
            .expect("hair")
            .choices
            .last()
            .expect("one")
            .id
            .as_str(),
    );
    w.host.recast(&mut w.card);
    w.settle();
    w.run(0.5);
    assert!(w.host.portrait().is_some() && w.host.portrait() != first);
    w.host.release(&mut w.card, lco_avatar::bridge::PORTRAIT);
    assert_eq!(w.host.portrait(), None);
}

/// A light lifts it: it floats and makes faces for as long as it is asked to, lands in its knees,
/// is glad, and is itself again.
#[test]
fn avatar_is_lifted_and_lands() {
    let mut w = one();
    let p = w.live(MAIN, "dash").expect("live");
    assert!(!w.host.react(MAIN, "dash", "land", w.now), "it stands");
    for k in 0..5 {
        assert!(w.host.react(MAIN, "dash", "lift", w.now), "{k}");
        w.run(1.0);
    }
    let x = plays(&w, p).pop().expect("a picture").1;
    let h = x.held.expect("it is held");
    assert!(h.k > 0.95 && h.land < 0.0 && h.t > 4.5, "{h:?}");
    let faces: std::collections::BTreeSet<_> = plays(&w, p).into_iter().map(|x| x.1.face).collect();
    assert!(faces.len() >= 4, "{faces:?}");
    assert!(w.host.react(MAIN, "dash", "land", w.now));
    w.run(0.6);
    let x = plays(&w, p).pop().expect("a picture").1;
    let h = x.held.expect("it lands");
    assert!(h.k < 0.2 && h.land > 0.5, "{h:?}");
    w.run(3.0);
    let x = plays(&w, p).pop().expect("a picture").1;
    assert!(x.held.is_none() && x.face.is_empty());
    // nobody asks any more: it comes down by itself
    assert!(w.host.react(MAIN, "dash", "lift", w.now));
    w.run(3.0);
    assert!(plays(&w, p).pop().expect("a picture").1.held.is_none());
}
