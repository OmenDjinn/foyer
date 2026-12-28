//! The figure's new moves: the assets with their rows and clips, the rare idle moves, the doze and
//! the start, the dizzy edge, the steps of a blink and the new faces.
mod common;
use common::stage::*;
use lco_avatar::builtin;
use lco_avatar::host::*;
use lco_avatar::plan::{self, ClipInfo, Plan, hash};

/// the clips of the built-in figures, as the planner gets them
fn real(which: &'static str) -> (Vec<ClipInfo>, Option<usize>) {
    let l = common::body(which);
    (l.info.clone(), l.stand)
}

fn plan_of(name: &str, which: &'static str) -> Plan {
    let (c, s) = real(which);
    Plan::new(hash(name), c, s, 1000.0)
}

const NEW: [&str; 12] = [
    "clap", "point", "bow", "nod", "shake", "laugh", "dance", "doze", "startle", "sneeze",
    "stumble", "dizzy",
];

fn base(n: &str) -> &str {
    n.strip_suffix("-m").unwrap_or(n)
}

// ---- the assets

#[test]
fn avatar_moves_both_figures_have_the_new_clips_and_faces() {
    for which in ["a", "b"] {
        let l = common::body(which);
        let names: Vec<&str> = l.info.iter().map(|c| c.name.as_str()).collect();
        for n in NEW {
            for end in ["", "-m"] {
                let full = format!("{n}{end}");
                assert!(names.contains(&full.as_str()), "{which}: no {full}");
            }
        }
        for e in ["half", "low", "sleepy", "dizzy"] {
            assert!(l.model.exprs.contains_key(e), "{which}: no face {e}");
        }
        // every face a clip asks for is one the figure has or can name
        for c in &l.clips {
            for a in &c.acts {
                let ok = l.model.exprs.contains_key(&a.face)
                    || FACES.iter().any(|f| {
                        f.0 == a.face && f.1.iter().any(|n| l.model.exprs.contains_key(*n))
                    });
                assert!(ok, "{which}: {} asks for {}", c.name, a.face);
            }
        }
        // all of them are asked for, but two that come by themselves now and then
        for c in &l.info {
            if NEW.contains(&base(&c.name)) {
                let rare = ["sneeze", "stumble"].contains(&base(&c.name));
                assert_eq!(c.says.asked, !rare, "{which}: {}", c.name);
            }
        }
    }
}

#[test]
fn avatar_moves_every_preset_resolves_and_the_usual_look_is_the_old_one() {
    let rows = builtin::rows();
    assert_eq!(builtin::presets().len(), 30);
    for p in builtin::presets() {
        for r in &rows.rows {
            let c = p
                .look
                .0
                .get(&r.id)
                .unwrap_or_else(|| panic!("{}: {}", p.id, r.id));
            assert!(
                r.at(c).is_some() || c.starts_with('#'),
                "{}: {}: {c}",
                p.id,
                r.id
            );
        }
    }
    // the new rows start on nothing, so a look that does not name them is drawn as it was
    let usual = rows.usual();
    for id in ["hat", "scarf", "bag", "outfit"] {
        let r = rows.row(id).expect("a row");
        assert!(
            r.choices[r.usual].set.parts.is_empty(),
            "{id} is on by default"
        );
        assert_eq!(usual.0.get(id), Some(&r.choices[r.usual].id));
        assert!(rows.row(&format!("{id}-color")).is_some());
    }
    // the first ten ready-made ones stay as they were
    for p in &builtin::presets()[..10] {
        for id in ["hat", "scarf", "bag", "outfit"] {
            let r = rows.row(id).unwrap();
            let got = p.look.0.get(id).map(String::as_str);
            assert!(
                got.is_none() || got == Some(r.choices[r.usual].id.as_str()),
                "{}",
                p.id
            );
        }
    }
}

// ---- the planner

#[test]
fn avatar_moves_the_same_seed_gives_the_same_clips() {
    for which in ["a", "b"] {
        for i in 0..6 {
            let n = format!("moves {i}");
            let a = plan_of(&n, which).sequence(1000.0, 3600.0);
            let b = plan_of(&n, which).sequence(1000.0, 3600.0);
            assert_eq!(a, b, "{which}: {n}");
        }
    }
    // and another seed gives another round
    let x = plan_of("one", "a").sequence(1000.0, 600.0);
    let y = plan_of("two", "a").sequence(1000.0, 600.0);
    assert_ne!(x, y);
}

#[test]
fn avatar_moves_the_rare_ones_are_rare() {
    let (mut all, mut rare, mut with) = (0, 0, 0);
    let mut others = 0;
    for i in 0..40 {
        let m = plan_of(&format!("place {i}"), "a").sequence(1000.0, 3600.0);
        let r = m
            .iter()
            .filter(|x| ["sneeze", "stumble"].contains(&base(&x.1)))
            .count();
        // the asked ones never come by themselves, but the three rare old ones
        others += m
            .iter()
            .filter(|x| {
                [
                    "clap", "point", "bow", "nod", "shake", "laugh", "dance", "doze", "startle",
                    "dizzy",
                ]
                .contains(&base(&x.1))
            })
            .count();
        with += (r > 0) as usize;
        rare += r;
        all += m.iter().filter(|x| x.1 != "idle").count();
    }
    assert_eq!(others, 0, "a move that is asked for came by itself");
    assert!(rare > 0, "never in 40 hours");
    assert!(with >= 5, "{with} of 40 places had one in an hour");
    // two of the twelve moves, and in one of twelve cases at the most
    assert!(rare * 12 < all, "{rare} of {all}");
}

#[test]
fn avatar_moves_no_rare_move_while_held_or_dozing() {
    let rare = |m: &[(f64, String)]| {
        m.iter()
            .filter(|x| ["sneeze", "stumble"].contains(&base(&x.1)))
            .count()
    };
    // it comes by itself for an ordinary figure, so the places below are not just lucky
    let free: usize = (0..20)
        .map(|i| rare(&plan_of(&format!("held {i}"), "a").sequence(1000.0, 3600.0)))
        .sum();
    assert!(free > 0);
    for i in 0..20 {
        let mut p = plan_of(&format!("held {i}"), "a");
        p.layers(1000.0);
        p.hold(true);
        assert_eq!(rare(&p.sequence(1000.0, 3600.0)), 0, "held {i}");
        let mut q = plan_of(&format!("held {i}"), "a");
        q.layers(1000.0);
        q.doze(1010.0);
        assert_eq!(rare(&q.sequence(1020.0, 3600.0)), 0, "dozing {i}");
    }
}

#[test]
fn avatar_moves_a_figure_without_the_clips_goes_on() {
    // a figure of the user's: the old clips only
    for i in 0..4 {
        let mut p = Plan::new(hash(&format!("user {i}")), clips(), Some(0), 1000.0);
        let m = p.sequence(1000.0, 3600.0);
        assert!(m.iter().filter(|x| x.1 != "idle").count() > 100);
        assert!(!p.play("dizzy", 5000.0));
        assert!(!p.play("startle", 5000.0));
        assert!(!p.doze(5001.0) || p.dozing());
        p.wake();
    }
}

#[test]
fn avatar_moves_the_doze_clip_runs_while_dozing() {
    let mut p = plan_of("sleepy", "a");
    p.layers(1000.0);
    assert!(p.doze(1010.0));
    // the stretch (or yawn) leads in, the doze clip goes round after it
    let mut seen = vec![];
    let mut t = 1010.0;
    while t < 1100.0 {
        if let Some(n) = p.running(t) {
            if seen.last() != Some(&n.to_string()) {
                seen.push(n.to_string());
            }
        }
        t += 0.25;
    }
    assert!(seen.iter().any(|n| base(n) == "doze"), "{seen:?}");
    assert!(p.sinks(1090.0), "the clip sinks the head by itself");
    p.wake();
    assert!(!p.sinks(1091.0));
    // twins: the one on the other feet is just as good
    let mut q = plan_of("sleepy", "b");
    q.layers(1000.0);
    assert!(q.doze(1010.0));
}

// ---- the host

fn world() -> (World, PlaceId) {
    let mut w = World::new();
    w.card.clips = real("a");
    w.show(MAIN, vec![el("dash", "preset:1", 800.0)]);
    w.run(2.5);
    let p = w.live(MAIN, "dash").expect("live");
    (w, p)
}

fn on(w: &World, p: PlaceId, from: f64, to: f64) -> Vec<String> {
    let names: Vec<String> = w.card.clips.0.iter().map(|c| c.name.clone()).collect();
    let mut v: Vec<String> = vec![];
    for d in w
        .card
        .drawn
        .iter()
        .filter(|d| d.1 == p && d.0 >= from && d.0 < to)
    {
        for l in &d.2.layers {
            if l.weight > 0.3 {
                let n = base(&names[l.clip]).to_string();
                if v.last() != Some(&n) && !v.contains(&n) {
                    v.push(n);
                }
            }
        }
    }
    v
}

#[test]
fn avatar_moves_a_standing_figure_is_dizzy_at_an_edge() {
    let (mut w, p) = world();
    let t = w.now;
    assert!(w.host.notice(MAIN, "dash", "edge", t));
    w.run(1.5);
    let names = on(&w, p, t, t + 1.5);
    assert!(names.iter().any(|n| n == "dizzy"), "{names:?}");
}

#[test]
fn avatar_moves_saved_and_discarded_play_their_clips() {
    let (mut w, p) = world();
    let t = w.now;
    w.host.notice(MAIN, "dash", "saved", t);
    w.run(2.0);
    let names = on(&w, p, t, t + 2.0);
    assert!(
        names.iter().any(|n| n == "clap" || n == "cheer"),
        "{names:?}"
    );
    w.run(10.0);
    let t = w.now;
    w.host.notice(MAIN, "dash", "discarded", t);
    w.run(2.0);
    let names = on(&w, p, t, t + 2.0);
    assert!(names.iter().any(|n| n == "shake"), "{names:?}");
}

#[test]
fn avatar_moves_a_press_wakes_a_dozing_figure_with_a_start() {
    let (mut w, p) = world();
    w.run(85.0);
    let t = w.now;
    let asleep = on(&w, p, t - 5.0, t);
    assert!(asleep.iter().any(|n| n == "doze"), "{asleep:?}");
    w.host.press(w.now);
    let t = w.now;
    w.run(1.0);
    let names = on(&w, p, t, t + 1.0);
    assert!(names.iter().any(|n| n == "startle"), "{names:?}");
    // the wow face stays with it
    assert!(
        w.card
            .drawn
            .iter()
            .filter(|d| d.1 == p && d.0 >= t && d.0 < t + 0.3)
            .any(|d| d.2.face == FACES.iter().find(|f| f.0 == "wow").unwrap().1)
    );
}

// ---- lids and faces

#[test]
fn avatar_moves_a_blink_steps_through_the_lids() {
    let mut seen = std::collections::BTreeSet::new();
    let mut order: Vec<f32> = vec![];
    let mut t = 0.0;
    while t < 400.0 {
        let b = plan::blinks(9, 5000.0 + t, 0.0);
        seen.insert((b * 100.0) as i32);
        if order.last() != Some(&b) {
            order.push(b);
        }
        t += 0.002;
    }
    // open, half, low, shut: nothing between
    let want: std::collections::BTreeSet<i32> = [0, 25, 50, 100].into();
    assert_eq!(seen, want);
    // one blink goes down the steps and up again
    let one: Vec<f32> = order.iter().take(8).copied().collect();
    assert_eq!(
        &one[..7],
        &[0.0, 0.25, 0.5, 1.0, 0.5, 0.25, 0.0][..],
        "{one:?}"
    );
    assert_eq!(plan::lid(0.0), (plan::Lid::Open, false));
    assert_eq!(plan::lid(plan::HALF), (plan::Lid::Half, false));
    assert_eq!(plan::lid(plan::LOW), (plan::Lid::Low, false));
    assert_eq!(plan::lid(plan::SHUT), (plan::Lid::Shut, false));
    assert!(plan::lid(plan::REST_LOW).1 && plan::lid(plan::REST_HALF).1);
}

#[test]
fn avatar_moves_a_sleepy_figure_rests_its_lids() {
    let lowest = |sleepy: f32| {
        (0..4000)
            .map(|k| plan::blinks(3, 100.0 + k as f64 * 0.01, sleepy))
            .fold(f32::MAX, f32::min)
    };
    assert_eq!(lowest(0.0), 0.0);
    assert_eq!(lowest(0.2), 0.0);
    assert_eq!(lowest(0.5), plan::REST_HALF);
    assert_eq!(lowest(1.0), plan::REST_LOW);
    // the slots do not move with it
    let n = |s: f32| {
        (0..1000)
            .filter(|k| plan::blinks(3, 100.0 + *k as f64 * 0.02, s) >= 1.0)
            .count()
            > 0
    };
    assert!(n(0.0) && n(1.0));
}

#[test]
fn avatar_moves_the_new_faces_have_names() {
    for (face, first) in [("sleepy", "sleepy"), ("dizzy", "dizzy")] {
        let f = FACES.iter().find(|f| f.0 == face).expect(face);
        assert_eq!(f.1[0], first);
    }
    assert_eq!(
        FACES.iter().find(|f| f.0 == "sleepy").unwrap().1,
        &["sleepy", "sleep", "blink"]
    );
    assert_eq!(
        FACES.iter().find(|f| f.0 == "dizzy").unwrap().1,
        &["dizzy", "surprised"]
    );
}
