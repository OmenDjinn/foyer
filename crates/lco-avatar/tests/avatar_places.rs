//! Who is live, how often, in which size, and what is freed (4.5 J, 2.6).
mod common;
use common::stage::*;
use lco_avatar::host::*;
use lco_avatar::look::{Stage, View};

/// thirteen places, each a little smaller than the one before
fn thirteen() -> World {
    let mut w = World::new();
    w.show(
        MAIN,
        (0..13)
            .map(|i| {
                el(
                    &format!("card {i}"),
                    &format!("preset:{}", i % 10 + 1),
                    800.0 - 32.0 * i as f32,
                )
            })
            .collect(),
    );
    w.window(MAIN).busy = true;
    w.run(2.0);
    w
}

#[test]
fn avatar_places_three_fast_nine_slow_one_still() {
    let mut w = thirteen();
    let t = w.now;
    w.run(4.0);
    let mut sum = 0;
    for i in 0..12 {
        let p = w
            .live(MAIN, &format!("card {i}"))
            .unwrap_or_else(|| panic!("card {i} is live"));
        let n = w.pictures(p, t) as f64 / 4.0;
        let want = if i < 3 { 60.0 } else { 15.0 };
        assert!(
            (n - want).abs() <= 1.0,
            "card {i}: {n} pictures a second, not {want}"
        );
        sum += n as usize;
    }
    assert!(
        matches!(w.image(MAIN, "card 12"), Shown::Still(_)),
        "the thirteenth is a still"
    );
    assert_eq!(w.stills_made.len(), 1, "made once");
    assert!(sum <= 3 * 60 + 9 * 15 + 13);
    // the slow ones are spread over the frames and do not all fall into one
    let mut in_one = std::collections::HashMap::new();
    for d in w.card.drawn.iter().filter(|d| d.0 >= t) {
        *in_one.entry((d.0 * 1000.0) as i64).or_insert(0) += 1;
    }
    let most = in_one.values().max().copied().unwrap_or(0);
    assert!(most <= 7, "{most} figures in one frame");
}

#[test]
fn avatar_places_the_largest_come_first() {
    let mut w = World::new();
    w.show(
        MAIN,
        (0..13)
            .map(|i| el(&format!("card {i}"), "preset:1", 200.0 + 40.0 * i as f32))
            .collect(),
    );
    w.run(1.0);
    assert!(
        matches!(w.image(MAIN, "card 0"), Shown::Still(_)),
        "the smallest is the still"
    );
    let t = w.now;
    w.run(1.0);
    for i in [10, 11, 12] {
        assert!(w.pictures(w.live(MAIN, &format!("card {i}")).expect("live"), t) >= 58);
    }
    // a place that grows overtakes the others
    w.element(MAIN, "card 1").h = 900.0;
    w.run(1.0);
    let t = w.now;
    w.run(1.0);
    assert!(w.pictures(w.live(MAIN, "card 1").expect("live"), t) >= 58);
    let third = w.live(MAIN, "card 10").expect("live");
    assert!(w.pictures(third, t) <= 17);
}

#[test]
fn avatar_places_walkers_get_thirty() {
    let mut w = thirteen();
    let t = w.now;
    // a place is told again and again, as the line-up does it while its figures come in
    for _ in 0..40 {
        for i in 0..12 {
            w.host.react(MAIN, &format!("card {i}"), "walk", w.now);
        }
        w.run(0.1);
    }
    let walk = |p: &Play| p.layers.iter().any(|l| clips()[l.clip].name == "walk");
    for i in 3..12 {
        let p = w.live(MAIN, &format!("card {i}")).expect("live");
        let n = w.pictures(p, t) as f64 / 4.0;
        assert!(
            (28.0..=31.0).contains(&n),
            "card {i}: {n} pictures a second while it walks"
        );
        assert!(
            w.card
                .drawn
                .iter()
                .rev()
                .find(|d| d.1 == p)
                .is_some_and(|d| walk(&d.2))
        );
    }
    // a walk is not begun anew every time it is asked for: the whole cycle is seen
    let p = w.live(MAIN, "card 0").expect("live");
    let far = w
        .card
        .drawn
        .iter()
        .filter(|d| d.1 == p && d.0 >= t && walk(&d.2))
        .map(|d| d.2.layers.last().map_or(0.0, |l| l.at))
        .fold(0.0, f32::max);
    assert!(far > 1.1, "{far} s of a cycle of 1.2 s");
    // and stops when nobody asks for it any more: a cycle is 1.2 s, at most one is in store
    w.run(3.0);
    // who leaves walks too
    let t = w.now;
    for _ in 0..20 {
        w.host.react(MAIN, "card 7", "leave", w.now);
        w.run(0.1);
    }
    let p = w.live(MAIN, "card 7").expect("live");
    let n = w.pictures(p, t) as f64 / 2.0;
    assert!((28.0..=31.0).contains(&n), "{n} pictures a second");
    w.run(4.0);
    let t = w.now;
    w.run(2.0);
    let p = w.live(MAIN, "card 8").expect("live");
    assert!((w.pictures(p, t) as f64 / 2.0 - 15.0).abs() <= 1.5);
    assert!(
        !w.card
            .drawn
            .iter()
            .rev()
            .find(|d| d.1 == p)
            .is_some_and(|d| walk(&d.2))
    );
}

#[test]
fn avatar_places_runners_get_sixty() {
    let mut w = World::new();
    w.card.clips = (sided(), Some(0));
    let all = (0..12).map(|i| {
        el(
            &format!("card {i}"),
            &format!("preset:{}", i % 10 + 1),
            400.0,
        )
    });
    w.show(MAIN, all.collect());
    w.run(1.0);
    for what in ["run:left", "arrive:left", "leave:right", "walk:left"] {
        let t = w.now;
        for _ in 0..10 {
            for i in 0..12 {
                w.host.react(MAIN, &format!("card {i}"), what, w.now);
            }
            w.run(0.1);
        }
        let want = if what == "walk:left" { 30.0 } else { 60.0 };
        for i in 0..12 {
            let p = w.live(MAIN, &format!("card {i}")).expect("live");
            let n = w.pictures(p, t) as f64;
            let want = if i < FAST { 60.0 } else { want };
            assert!((n - want).abs() <= 3.0, "card {i}, {what}: {n} a second");
        }
    }
}

#[test]
fn avatar_places_a_place_that_goes_makes_room() {
    let mut w = thirteen();
    let p = w.live(MAIN, "card 4").expect("live");
    w.window(MAIN).elements.retain(|e| e.place != "card 4");
    w.run(0.3);
    assert!(!w.card.held.contains_key(&p), "freed at once");
    assert!(w.live(MAIN, "card 12").is_some(), "the thirteenth moves up");
    assert_eq!(w.host.report().places, 12);
}

#[test]
fn avatar_places_freed_after_three_ticks() {
    let mut w = thirteen();
    let p = w.live(MAIN, "card 0").expect("live");
    w.element(MAIN, "card 0").visible = false;
    let tick = w.host.tick();
    while w.card.held.contains_key(&p) {
        w.run(1.0 / 480.0);
        assert!(w.host.tick() - tick < 10, "never freed");
    }
    let n = w.host.tick() - tick;
    assert!((3..=5).contains(&n), "after {n} ticks");
    // counted one by one: asked for once, then frame after frame without it
    let mut w = World::new();
    w.host
        .ask(&mut w.card, MAIN, "x", "preset:1", "body", 300.0, w.now);
    let mut ticks = 0;
    while !w.card.held.is_empty() {
        w.now += 1.0 / 60.0;
        w.host.before(&mut w.card, MAIN, w.now);
        w.host.after(&mut w.card, MAIN, w.now);
        w.host.timer(&mut w.card, w.now);
        ticks += 1;
        assert!(ticks < 10, "never freed");
    }
    // the first tick is the one it was asked for in
    assert_eq!(ticks, 1 + GONE as usize);
}

#[test]
fn avatar_places_heights() {
    assert_eq!(
        [
            f32::NAN,
            0.0,
            -0.0,
            -50.0,
            f32::NEG_INFINITY,
            1.0,
            63.9,
            64.0
        ]
        .map(height),
        [64; 8]
    );
    assert_eq!(
        [100_000.0, f32::INFINITY, f32::MAX, 2160.0, 2159.0].map(height),
        [2160; 5]
    );
    for h in [71.9, 72.1, 480.0, 878.0, 1171.0, 1756.0] {
        let n = height(h);
        assert!(
            n.is_multiple_of(16) && (n as f32 - h).abs() <= 8.0,
            "{h} became {n}"
        );
    }
    for (h, want) in [(f32::NAN, 64), (0.0, 64), (100_000.0, 2160)] {
        let mut w = World::new();
        w.show(MAIN, vec![el("x", "preset:1", h)]);
        w.run(0.5);
        let p = w.live(MAIN, "x").expect("live");
        let s = Stage::default();
        assert_eq!(
            (w.card.held[&p].2, w.card.held[&p].3),
            s.size(View::Body, want),
            "{h} px"
        );
    }
}

#[test]
fn avatar_places_small_steps_change_nothing() {
    let mut w = World::new();
    w.show(MAIN, vec![el("x", "preset:1", 800.0)]);
    w.run(0.5);
    let n = w.card.prepared;
    for h in [801.0, 803.0, 799.0, 805.0] {
        w.element(MAIN, "x").h = h;
        w.run(0.1);
    }
    assert_eq!(
        w.card.prepared, n,
        "a few pixels more or less make no new picture"
    );
}

#[test]
fn avatar_places_sizes_of_the_views() {
    let mut w = World::new();
    w.show(
        MAIN,
        vec![
            el("a", "preset:1", 700.0),
            el("b", "preset:1", 700.0),
            el("c", "preset:1", 700.0),
            el("d", "preset:1", 700.0),
        ],
    );
    for (n, v) in [("b", "head"), ("c", "back"), ("d", "something else")] {
        w.element(MAIN, n).view = v;
    }
    w.run(0.5);
    let get = |n: &str| w.card.held[&w.live(MAIN, n).expect("live")].clone();
    assert_eq!((get("a").1, get("a").2, get("a").3), (View::Body, 310, 704));
    assert_eq!((get("b").1, get("b").2, get("b").3), (View::Head, 704, 704));
    assert_eq!((get("c").1, get("c").2, get("c").3), (View::Back, 310, 704));
    assert_eq!(
        get("d").1,
        View::Body,
        "an unknown word is the whole figure"
    );
}

#[test]
fn avatar_places_number_and_names_are_bounded() {
    // a theme that asks for a thousand places gets 64; one that goes on making up names does not
    // make the host grow
    let mut w = World::new();
    w.show(MAIN, vec![]);
    for i in 0..1000 {
        w.host.ask(
            &mut w.card,
            MAIN,
            &format!("n{i}"),
            "preset:1",
            "body",
            100.0,
            w.now,
        );
    }
    assert_eq!(w.host.report().places, PLACES);
    assert!(w.card.held.len() <= LIVE);
    assert!(w.host.report().stills <= PLACES + STILLS);
    let long = "x".repeat(1000);
    assert_eq!(
        w.host
            .ask(&mut w.card, SECOND, &long, &long, "body", 100.0, w.now),
        Shown::Nothing
    );
    // what nobody asks for any more makes room, also where no frame is ever reported
    w.now += 6.0;
    assert_ne!(w.host.report().live, 0);
    w.host
        .ask(&mut w.card, MAIN, "new", "preset:1", "body", 2000.0, w.now);
    assert_eq!(w.host.report().places, PLACES);
    assert!(
        w.card.held.values().any(|h| h.3 == 2000),
        "the new one got a place"
    );
}

#[test]
fn avatar_places_names_are_cut() {
    // what lies behind the sixty-fourth letter is not kept, so two such names are one place
    let mut w = World::new();
    let ask = |w: &mut World, end: &str| {
        let name = format!("{}{end}", "é".repeat(NAME));
        w.host
            .ask(&mut w.card, MAIN, &name, "preset:1", "body", 100.0, w.now);
    };
    ask(&mut w, "");
    ask(&mut w, "a");
    ask(&mut w, &"b".repeat(100_000));
    assert_eq!(w.host.report().places, 1);
}

/// 64 places where no frame is ever reported (there is no card): nobody finds out who has gone.
#[test]
fn avatar_places_who_makes_room() {
    let full = || {
        let mut w = World::new();
        w.gate(Gate::Card, false);
        w.host.ask(
            &mut w.card,
            Asker::App,
            lco_avatar::bridge::PORTRAIT,
            "me",
            "head",
            100.0,
            w.now,
        );
        for i in 0..PLACES - 1 {
            w.now += 0.01;
            w.host.ask(
                &mut w.card,
                MAIN,
                &format!("n{i}"),
                "preset:1",
                "body",
                100.0,
                w.now,
            );
        }
        w.settle();
        w.run(1.0);
        assert_eq!(w.host.report().places, PLACES);
        w
    };
    let is = |w: &mut World, place: &str| {
        // the still of a place that is there comes at once, a new one has to wait for it
        let was = w.host.report().places;
        let s = w
            .host
            .ask(&mut w.card, MAIN, place, "preset:2", "head", 2000.0, w.now);
        assert_eq!(w.host.report().places, was);
        s != Shown::Nothing
    };
    let mut w = full();
    let freed = w.card.freed;
    assert!(!is(&mut w, "new"));
    assert_eq!(
        w.card.freed, freed,
        "somebody may be looking at all of them"
    );
    w.now += 6.0;
    assert!(is(&mut w, "n5"), "asked for again, with another figure");
    assert!(!is(&mut w, "new"), "it has a place and waits for its still");
    assert!(is(&mut w, "n5"), "who was asked for just now stays");
    // the one that was asked for longest ago has gone, and it is not the app's own
    assert!(w.host.portrait().is_some());
    let gone = |w: &mut World, place: &str| {
        let (n, before) = (w.host.report().places, w.card.freed);
        w.host
            .ask(&mut w.card, MAIN, place, "preset:1", "body", 100.0, w.now);
        assert_eq!(w.host.report().places, n);
        w.card.freed > before
    };
    assert!(!gone(&mut w, "n1"), "the second one is still there");
    assert!(
        gone(&mut w, "n0"),
        "the first one is made anew: somebody else goes for it"
    );
    assert!(w.host.portrait().is_some());
    // everybody else was asked for longest ago: the app's own stays even then
    let mut w = full();
    w.now += 6.0;
    for i in 0..PLACES * 2 {
        w.host.ask(
            &mut w.card,
            MAIN,
            &format!("m{i}"),
            "preset:1",
            "body",
            100.0,
            w.now,
        );
        w.now += 6.0;
    }
    assert!(w.host.portrait().is_some());
}

#[test]
fn avatar_places_the_pixels_of_live_figures_are_bounded() {
    let mut w = World::new();
    w.show(
        MAIN,
        (0..12)
            .map(|i| el(&format!("{i}"), "preset:1", 100_000.0))
            .collect(),
    );
    w.run(1.0);
    let sum: u64 = w.card.held.values().map(|h| h.2 as u64 * h.3 as u64).sum();
    assert!(
        w.host.report().live >= 1 && sum <= LIVE_PIXELS,
        "{sum} pixels"
    );
    // the stills too: what does not fit is not made, and it is not tried for ever
    w.run(5.0);
    let made = w.stills_made.len();
    let r = w.host.report();
    assert!(r.still_bytes <= STILL_BYTES, "{} bytes", r.still_bytes);
    w.run(5.0);
    assert_eq!(w.stills_made.len(), made, "stills are made again and again");
    // heads are as wide as tall: five of the largest fill the room for stills, the others wait
    let mut w = World::new();
    w.gate(Gate::Card, false);
    w.show(
        MAIN,
        (0..12)
            .map(|i| {
                el(
                    &format!("{i}"),
                    &format!("preset:{}", i % 10 + 1),
                    100_000.0,
                )
            })
            .collect(),
    );
    (0..12).for_each(|i| w.element(MAIN, &format!("{i}")).view = "head");
    w.window(MAIN).busy = true;
    w.run(5.0);
    let made = w.stills_made.len();
    let r = w.host.report();
    assert!(
        r.still_bytes <= STILL_BYTES && made == STILL_BYTES / (2160 * 2160 * 4),
        "{made} stills, {} bytes",
        r.still_bytes
    );
    w.run(5.0);
    assert_eq!(w.stills_made.len(), made, "stills are made again and again");
    // one of them goes: somebody else's turn
    w.window(MAIN)
        .elements
        .retain(|e| e.image == Shown::Nothing);
    w.run(8.0);
    assert!(w.stills_made.len() > made);
    assert!(w.host.report().still_bytes <= STILL_BYTES);
}

#[test]
fn avatar_places_unknown_figures_are_nothing() {
    let mut w = World::new();
    let long = format!("preset:{}", "9".repeat(5000));
    for f in [
        "",
        "me2",
        "preset:",
        "preset:999",
        "preset:r0-1",
        "preset:r1-10",
        "preset:r99999999999999-1",
        "file:",
        "file:../../etc/passwd",
        "file:0123",
        "try:",
        "try:hair",
        "try:hair=",
        "try:hair=nothing",
        "try:x=y",
        &long,
    ] {
        assert_eq!(
            w.host.ask(&mut w.card, MAIN, "x", f, "body", 500.0, w.now),
            Shown::Nothing,
            "{f:.40}"
        );
    }
    assert_eq!(w.host.report().places, 0);
    assert_eq!(w.card.prepared, 0);
    // a place whose figure becomes one is dropped
    w.host
        .ask(&mut w.card, MAIN, "x", "preset:1", "body", 500.0, w.now);
    assert_eq!(w.host.report().places, 1);
    assert_eq!(
        w.host
            .ask(&mut w.card, MAIN, "x", "nobody", "body", 500.0, w.now),
        Shown::Nothing
    );
    assert_eq!(w.host.report().places, 0);
}

#[test]
fn avatar_places_overlay_and_preview_get_stills() {
    let mut w = World::new();
    w.show(Asker::Overlay, vec![el("o", "preset:1", 500.0)]);
    w.show(Asker::Preview, vec![el("p", "preset:2", 500.0)]);
    w.run(1.0);
    assert!(matches!(w.image(Asker::Overlay, "o"), Shown::Still(_)));
    assert!(matches!(w.image(Asker::Preview, "p"), Shown::Still(_)));
    assert!(!w.ticking() && w.card.prepared == 0);
    // the preview is closed: what it had goes with it
    w.host.leave(&mut w.card, Asker::Preview, w.now);
    assert_eq!(w.host.report().places, 1);
}

#[test]
fn avatar_places_the_last_picture_stays_until_the_next_is_there() {
    let mut w = World::new();
    w.show(MAIN, vec![el("x", "preset:1", 800.0)]);
    w.run(0.5);
    let p = w.live(MAIN, "x").expect("live");
    // the worker is busy making the new figure ready: the old one stays to be seen
    w.card.says = Ready::Wait;
    w.element(MAIN, "x").figure = "preset:2".into();
    w.run(0.5);
    assert_eq!(w.image(MAIN, "x"), Shown::Live(p));
    assert!(!w.ticking(), "nothing to draw while it waits");
    w.card.says = Ready::Yes;
    w.host.event(&mut w.card, Event::Ready, w.now);
    w.settle();
    w.run(0.5);
    assert!(w.ticking());
    assert_eq!(w.image(MAIN, "x"), Shown::Live(p));
    // the first one of a new place: see-through until it is there
    w.card.says = Ready::Wait;
    w.show(SECOND, vec![el("y", "preset:3", 300.0)]);
    w.run(0.3);
    assert_eq!(w.image(SECOND, "y"), Shown::Nothing);
    w.card.says = Ready::Yes;
    w.host.event(&mut w.card, Event::Ready, w.now);
    w.settle();
    w.run(0.3);
    assert!(w.live(SECOND, "y").is_some());
}

/// The same for a place that shows a still.
#[test]
fn avatar_places_the_last_still_stays_until_the_next_is_there() {
    let mut w = World::new();
    w.gate(Gate::Card, false);
    w.show(MAIN, vec![el("x", "preset:1", 300.0)]);
    w.run(1.0);
    let first = w.image(MAIN, "x");
    assert!(matches!(first, Shown::Still(_)));
    w.still_seconds = 2.0;
    w.element(MAIN, "x").figure = "preset:2".into();
    w.run(1.0);
    assert_eq!(w.image(MAIN, "x"), first, "the old one, meanwhile");
    // it changes again before the second one was there
    w.element(MAIN, "x").figure = "preset:3".into();
    w.window(MAIN).busy = true;
    w.run(0.5);
    assert_eq!(w.image(MAIN, "x"), first);
    w.run(6.0);
    let last = w.image(MAIN, "x");
    assert!(matches!(last, Shown::Still(_)) && last != first);
}

#[test]
fn avatar_places_what_the_card_cannot_have_is_a_still() {
    let mut w = World::new();
    w.card.says = Ready::No;
    w.show(MAIN, vec![el("x", "preset:1", 800.0)]);
    w.window(MAIN).busy = true;
    w.run(1.0);
    assert!(matches!(w.image(MAIN, "x"), Shown::Still(_)));
    let n = w.card.prepared;
    assert_eq!(n, 1);
    for k in 0..180 {
        // a theme may make it ask, too
        w.host
            .ask(&mut w.card, MAIN, "x", "preset:1", "body", 800.0, w.now);
        w.run(1.0 / 60.0);
        assert_eq!(w.card.prepared, n, "it is asked again after {k} frames");
    }
    assert!(!w.ticking());
    // another figure is another question
    w.element(MAIN, "x").figure = "preset:2".into();
    w.run(1.0);
    assert_eq!(w.card.prepared, n + 1);
    // a figure that can be had, but never drawn (its pose is unfit)
    let mut w = World::new();
    w.card.blind = true;
    w.show(MAIN, vec![el("x", "preset:1", 800.0)]);
    w.run(2.0);
    assert!(matches!(w.image(MAIN, "x"), Shown::Still(_)));
    assert!(!w.ticking() && w.card.held.is_empty());
}
