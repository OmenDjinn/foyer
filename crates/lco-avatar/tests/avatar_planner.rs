//! What a figure does when nobody tells it anything (3.10).
mod common;
use common::stage::{clips, sided};
use lco_avatar::model::{Link, Says};
use lco_avatar::plan::*;

const TEN_MINUTES: f64 = 600.0;

fn plan(name: &str) -> Plan {
    Plan::new(hash(name), clips(), Some(0), 1000.0)
}
fn moves(name: &str) -> Vec<(f64, String)> {
    plan(name).sequence(1000.0, TEN_MINUTES)
}

#[test]
fn avatar_planner_deterministic() {
    for n in ["dashboard", "card 0", "card 1", ""] {
        assert_eq!(moves(n), moves(n), "{n}");
        // and whatever it was asked in between
        let (mut a, mut b) = (plan(n), plan(n));
        for i in 0..6000 {
            a.layers(1000.0 + i as f64 * 0.1);
        }
        for i in 0..600 {
            b.layers(1000.0 + i as f64);
        }
        assert_eq!(
            a.layers(1600.0),
            b.layers(1600.0),
            "{n}: the same at 10 and at 1 picture a second"
        );
    }
}

#[test]
fn avatar_planner_never_the_same_clip_twice() {
    for i in 0..60 {
        let m = moves(&format!("card {i}"));
        let moved: Vec<&String> = m.iter().map(|x| &x.1).filter(|n| *n != "idle").collect();
        assert!(moved.len() > 40, "{} moves in ten minutes", moved.len());
        assert!(
            moved.windows(2).all(|w| w[0] != w[1]),
            "card {i}: {moved:?}"
        );
        assert!(
            m.windows(2)
                .all(|w| (w[0].1 == "idle") != (w[1].1 == "idle")),
            "calm, a move, calm, a move"
        );
    }
}

#[test]
fn avatar_planner_a_long_one_in_every_three() {
    let long = |n: &str| clips().iter().any(|c| c.name == n && c.len >= LONG);
    for i in 0..60 {
        let m = moves(&format!("place {i}"));
        let moved: Vec<&String> = m.iter().map(|x| &x.1).filter(|n| *n != "idle").collect();
        assert!(
            moved.windows(3).all(|w| w.iter().any(|n| long(n))),
            "{moved:?}"
        );
        // all that may come do come
        for n in ["look", "shift", "stretch", "nod"] {
            assert!(moved.iter().any(|x| *x == n), "place {i}: never {n}");
        }
    }
}

#[test]
fn avatar_planner_only_what_nobody_has_to_ask_for() {
    for i in 0..60 {
        for (_, n) in moves(&format!("x {i}")) {
            assert!(
                !["cheer", "walk", "leave", "model"].contains(&n.as_str()),
                "{n}"
            );
        }
    }
}

fn info(n: &str, len: f32) -> ClipInfo {
    ClipInfo {
        name: n.into(),
        len,
        says: Says::default(),
        off: false,
    }
}

#[test]
fn avatar_planner_the_only_long_one() {
    // twenty short clips and one long one: it comes in every three all the same
    let mut c = vec![info("idle", 7.2), info("far", 5.0)];
    c.extend((0..20).map(|i| info(&format!("short {i}"), 1.5)));
    for seed in 0..40 {
        let m = Plan::new(seed, c.clone(), Some(0), 0.0).sequence(0.0, TEN_MINUTES);
        let moved: Vec<&String> = m.iter().map(|x| &x.1).filter(|n| *n != "idle").collect();
        assert!(
            moved.len() > 60 && moved.windows(3).all(|w| w.iter().any(|n| *n == "far")),
            "{seed}: {moved:?}"
        );
    }
}

#[test]
fn avatar_planner_what_is_no_move() {
    // a pose of the scripts, a clip that is over at once, the other clips that a figure can stand
    // in
    let mut c = vec![
        info("idle", 7.2),
        info("model", 3.0),
        info("blink", 0.05),
        info("idle-hip", 7.2),
        info("look", 6.0),
        info("nod", 1.1),
    ];
    c[0].says.stand = true;
    c[3].says.stand = true;
    for seed in 0..40 {
        for stand in [0, 3] {
            let m = Plan::new(seed, c.clone(), Some(stand), 0.0).sequence(0.0, TEN_MINUTES);
            for (_, n) in &m {
                let calm = n == &c[stand].name;
                assert!(calm || ["look", "nod"].contains(&n.as_str()), "{seed}: {n}");
            }
            assert!(m.iter().filter(|x| x.1 == c[stand].name).count() > 40);
        }
    }
    // but a theme may ask for every one that is a clip
    let mut p = Plan::new(1, c, Some(0), 0.0);
    assert!(p.play("idle-hip", 1.0) && p.play("blink", 2.0) && !p.play("model", 3.0));
}

/// a plan of the clips that say more of themselves
fn feet(name: &str, stand: &str) -> Plan {
    let c = sided();
    let at = c.iter().position(|c| c.name == stand);
    assert!(at.is_some(), "{stand}");
    Plan::new(hash(name), c, at, 1000.0)
}
/// the layers as names, places, weights
fn now(p: &mut Plan, t: f64) -> Vec<(String, f32, f32)> {
    let l = p.layers(t);
    let name = |i: usize| p.clips()[i].name.clone();
    l.iter().map(|l| (name(l.clip), l.at, l.weight)).collect()
}
/// the one clip that is seen, and where it is
fn only(p: &mut Plan, t: f64) -> (String, f32) {
    let l = now(p, t);
    assert!(l.len() == 1 && l[0].2 == 1.0, "{t}: {l:?}");
    (l[0].0.clone(), l[0].1)
}
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 2e-3
}

#[test]
fn avatar_planner_on_its_own_feet() {
    for (stand, end) in [("idle", ""), ("idle-m", "-m")] {
        let want: Vec<String> = ["idle", "look", "shift", "nod"]
            .map(|n| format!("{n}{end}"))
            .to_vec();
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..40 {
            let m = feet(&format!("x {i}"), stand).sequence(1000.0, TEN_MINUTES);
            assert!(m.len() > 80);
            // the rare moves that are asked for come in now and then: they are not what is tested
            let rare: Vec<String> = ["wave", "thumb", "sit", "hop", "sit-down", "get-up"]
                .map(|n| format!("{n}{end}"))
                .to_vec();
            seen.extend(m.into_iter().map(|x| x.1).filter(|n| !rare.contains(n)));
        }
        let want: std::collections::BTreeSet<String> = want.into_iter().collect();
        assert_eq!(seen, want);
    }
    // a file that says nothing of feet has one pair
    let m = moves("plain");
    assert!(m.iter().any(|x| x.1 == "look") && m.iter().any(|x| x.1 == "nod"));
}

#[test]
fn avatar_planner_what_goes_is_never_chosen() {
    // whatever they are called
    let says = |asked: bool, goes: Option<i8>| Says {
        asked,
        goes,
        ..Says::default()
    };
    let mut c = vec![info("idle", 7.2), info("look", 6.0), info("nod", 1.1)];
    for (n, s) in [
        ("jump", says(true, None)),
        ("stroll", says(false, Some(0))),
        ("out", says(false, Some(1))),
        ("in", says(false, Some(-1))),
    ] {
        c.push(ClipInfo {
            says: s,
            ..info(n, 2.0)
        });
    }
    for seed in 0..40 {
        for (_, n) in Plan::new(seed, c.clone(), Some(0), 0.0).sequence(0.0, TEN_MINUTES) {
            assert!(["idle", "look", "nod"].contains(&n.as_str()), "{n}");
        }
    }
}

#[test]
fn avatar_planner_what_a_theme_means() {
    let means = |p: &Plan, what: &str| p.means(what).map(|(c, t)| (p.clips()[c].name.clone(), t));
    for (stand, what, clip, turn) in [
        ("idle", "wave", "wave", 0.0),
        ("idle-m", "wave", "wave-m", 0.0),
        ("idle", "wave-m", "wave-m", 0.0),
        ("idle-m", "idle", "idle-m", 0.0),
        ("idle", "sit", "sit", 0.0),
        ("idle-m", "sit", "sit", 0.0),
        ("idle", "run", "run", 0.0),
        ("idle", "run:left", "run", -90.0),
        ("idle-m", "run:right", "run", 90.0),
        ("idle", "walk:left", "walk", -90.0),
        // the way it goes: whoever comes to the left comes from the right
        ("idle", "arrive:left", "arrive", 0.0),
        ("idle", "arrive:right", "arrive-2", 0.0),
        ("idle-m", "arrive:left", "arrive-2-m", 0.0),
        ("idle-m", "arrive:right", "arrive-m", 0.0),
        ("idle", "leave:right", "leave", 0.0),
        ("idle", "leave:left", "leave-2", 0.0),
        ("idle-m", "leave:right", "leave-2-m", 0.0),
        ("idle-m", "leave:left", "leave-m", 0.0),
        // without a side: to the right
        ("idle", "leave", "leave", 0.0),
        ("idle-m", "leave", "leave-2-m", 0.0),
        ("idle", "arrive", "arrive-2", 0.0),
    ] {
        let p = feet("a", stand);
        assert_eq!(
            means(&p, what),
            Some((clip.into(), turn)),
            "{what} on {stand}"
        );
    }
    let p = feet("a", "idle");
    for what in [
        "",
        ":",
        ":left",
        "left",
        "wave:left",
        "run:",
        "run:up",
        "run:left:left",
        "model",
        "model:left",
        "nothing",
        "loo",
        "look-",
        "look-r",
        "-m",
        "sit:left",
        "run-9",
    ] {
        assert_eq!(means(&p, what), None, "{what}");
    }
    // a file that says nothing: what there is
    let p = plan("plain");
    assert_eq!(means(&p, "wave"), Some(("wave".into(), 0.0)));
    assert_eq!(means(&p, "walk"), Some(("walk".into(), 0.0)));
    assert_eq!(means(&p, "walk:left"), None);
    // the shorter name before the longer one, wherever they stand in the file
    let c = ["x-2", "x-m", "idle", "x"].map(|n| info(n, 1.0)).to_vec();
    let p = Plan::new(1, c, Some(2), 0.0);
    assert_eq!(means(&p, "x"), Some(("x".into(), 0.0)));
    // one that has a clip for the other feet only
    let mut c = sided();
    c.retain(|c| c.name != "wave");
    let p = Plan::new(1, c, Some(0), 0.0);
    assert_eq!(means(&p, "wave"), Some(("wave-m".into(), 0.0)));
}

#[test]
fn avatar_planner_runs_off() {
    for (stand, what, clip, from, turn) in [
        ("idle", "leave:right", "leave", 0.0667, 90.0),
        ("idle", "leave:left", "leave-2", 0.3333, -90.0),
        ("idle-m", "leave:left", "leave-m", 0.3333, -90.0),
        ("idle-m", "leave:right", "leave-2-m", 0.0667, 90.0),
    ] {
        let mut p = feet("off", stand);
        let t = 1010.0;
        assert!(p.lasts(what) && p.play(what, t));
        assert_eq!(p.goes(t + 0.01), Going::Runs);
        // to the end of the clip it turns by its own bones
        let (n, at) = only(&mut p, t + 0.36);
        assert!(
            n == clip && near(at, 0.36) && p.turn(t + 0.36) == 0.0,
            "{n}"
        );
        // a theme that asks for the run a little early does not cut it short
        let run = what.replace("leave", "run");
        assert!(p.again(&run, t + 0.361));
        assert_eq!(p.running(t + 0.362), Some(clip));
        // then it runs: no fade, at its place in the cycle, turned as it goes
        let (n, at) = only(&mut p, t + 0.3667 + 0.01);
        assert!(n == "run" && near(at, from + 0.01), "{n} {at}");
        assert_eq!(p.turn(t + 0.3667 + 0.01), turn);
        assert_eq!(p.goes(t + 0.5), Going::Runs);
        // by itself for two seconds and more
        assert_eq!(p.running(t + 2.3), Some("run"));
        // and for as long as somebody asks
        let mut now = t + 2.0;
        for _ in 0..20 {
            assert!(p.again(&run, now), "{now}");
            assert_eq!(p.running(now), Some("run"));
            assert_eq!(p.turn(now), turn);
            now += 0.4;
        }
        assert!(!p.again(&run, now + 5.0));
        assert_ne!(p.running(now + 5.0), Some("run"));
        assert!(p.turn(now + 5.0) == 0.0 && p.goes(now + 5.0) == Going::No);
        // the other way is another run
        assert!(p.play("run:left", now + 5.0) && !p.again("run:right", now + 5.1));
    }
}

#[test]
fn avatar_planner_comes_running_and_stands() {
    let cycle = 0.5333f32 as f64;
    let mut p = feet("in", "idle");
    let t = 1010.0;
    assert!(p.play("run:left", t));
    // no jump at the beginning: it comes in as a pose does
    assert!(p.turn(t + 0.01) > -5.0 && p.turn(t + 0.29) < -85.0);
    for _ in 0..4 {
        assert!(p.again("run:left", t + 0.4));
    }
    assert_eq!(
        (only(&mut p, t + 0.4).0.as_str(), p.turn(t + 0.4)),
        ("run", -90.0)
    );
    // at the end of a cycle: the next picture is the other clip, and it is turned by its own bones
    let end = t + 2.0 * cycle;
    assert!(p.again("run:left", t + cycle) && p.play("arrive:left", end + 0.02));
    let (n, at) = only(&mut p, end + 0.03);
    assert!(
        n == "arrive" && near(at, 0.01) && p.turn(end + 0.03) == 0.0,
        "{n} {at}"
    );
    // a little before it too
    let mut p = feet("in", "idle");
    assert!(p.play("run:right", t) && p.again("run:right", t));
    assert!(p.play("arrive:right", t + cycle * 1.5 - 0.02));
    assert_eq!(only(&mut p, t + cycle * 1.5).0, "arrive-2");
    // in the middle of a cycle: a short fade
    let mut p = feet("in", "idle");
    assert!(p.play("run:left", t) && p.again("run:left", t) && p.play("arrive:left", t + 0.75));
    let l = now(&mut p, t + 0.75 + SNAP / 2.0);
    assert!(
        l.len() == 2 && l[1].0 == "arrive" && near(l[1].2, 0.5),
        "{l:?}"
    );
    assert!(near(p.turn(t + 0.75 + SNAP / 2.0), -45.0));
    assert_eq!(only(&mut p, t + 0.76 + SNAP).0, "arrive");
    // turned another way, or not running at all: a usual one
    for before in ["run", "run:right", "wave"] {
        let mut p = feet("in", "idle");
        let end = t + cycle * 1.9;
        assert!(p.play(before, t) && p.again(before, t) && p.play("arrive:left", end));
        let l = now(&mut p, end + FADE / 2.0);
        assert!(l.len() == 2 && near(l[1].2, 0.5), "{before}: {l:?}");
        // it stands afterwards
        assert_eq!(p.running(end + 1.25), Some("idle"));
    }
    // it arrives once and leaves once, however often it is asked to while it does
    for (what, seconds, next) in [("arrive:left", 1.2, "idle"), ("leave:left", 0.3667, "run")] {
        let mut p = feet("in", "idle");
        assert!(p.play(what, t));
        for i in 1..10 {
            assert!(p.again(what, t + seconds * 0.1 * i as f64));
        }
        assert_eq!(p.running(t + seconds + 0.01), Some(next), "{what}");
    }
}

#[test]
fn avatar_planner_sits_down_and_gets_up() {
    for stand in ["idle", "idle-m"] {
        let mut p = feet("sit", stand);
        let t = 1010.0;
        assert!(p.lasts("sit") && p.play("sit", t));
        assert_eq!(p.running(t), Some("sit-down"));
        // the floor goes while it sits down, and is there again when it gets up
        assert!(p.hangs(t + 0.1) && p.hangs(t + 3.0));
        assert!(p.again("sit", t + 0.4), "it comes by itself");
        let (n, at) = only(&mut p, t + 0.81);
        assert!(n == "sit" && near(at, 0.01), "{n} {at}");
        // one cycle, and one more when it is asked for
        assert_eq!(p.running(t + 7.1), Some("sit"));
        assert!(p.again("sit", t + 7.1));
        assert_eq!(p.running(t + 13.5), Some("sit"));
        // the way out is seamless
        let (n, at) = only(&mut p, t + 0.8 + 12.8 + 0.01);
        assert!(n == "get-up" && near(at, 0.01), "{n} {at}");
        assert!(!p.hangs(t + 13.7));
        assert_eq!(p.running(t + 14.5), Some(stand));
        // whoever sits can be told to wave
        assert!(p.play("sit", t + 20.0) && p.play("wave", t + 22.0));
        assert!(p.running(t + 22.1).is_some_and(|n| n.starts_with("wave")));
    }
    // on its own feet, if there are two ways
    for (stand, feet) in [("idle", ""), ("idle-m", "m")] {
        let mut c = sided();
        for (name, at) in [("sit-down", 0), ("get-up", c.len())] {
            let mut other = c.iter().find(|x| x.name == name).expect("it").clone();
            other.name += "-m";
            other.says.feet = "m".into();
            c.insert(at, other);
        }
        let k = c.iter().position(|c| c.name == stand);
        let mut p = Plan::new(1, c, k, 0.0);
        assert!(p.play("sit", 10.0));
        let end = if feet.is_empty() { "" } else { "-m" };
        assert_eq!(p.running(10.0), Some(format!("sit-down{end}").as_str()));
        assert_eq!(p.running(10.0 + 7.5), Some(format!("get-up{end}").as_str()));
    }
    // a loop that is entered in its middle is left at the same place, and at another with a fade
    for (out, weight) in [(0.3, 1.0), (0.27, 1.0), (0.33, 1.0), (0.5, 0.5), (0.0, 0.5)] {
        let link = |at: f32| {
            Some(Link {
                clip: "lie".into(),
                at,
                turn: 0.0,
            })
        };
        let mut c: Vec<ClipInfo> = ["idle", "lie", "down", "up"].map(|n| info(n, 1.0)).into();
        c[1].says.loops = true;
        c[2].says.then = link(0.3);
        c[3].says.needs = link(out);
        let mut p = Plan::new(1, c, Some(0), 0.0);
        assert!(p.play("down", 10.0));
        let (n, at) = only(&mut p, 11.1);
        assert!(n == "lie" && near(at, 0.4), "{n} {at}");
        // two seconds by itself
        let l = now(&mut p, 13.0 + SNAP / 2.0);
        let (n, at, w) = l.last().expect("a layer");
        assert!(n == "up" && near(*at, SNAP as f32 / 2.0), "{l:?}");
        assert!(near(*w, weight), "out at {out}: {l:?}");
    }
    // without a way in or out it sits with a fade
    let mut c = sided();
    c.retain(|c| c.name != "sit-down" && c.name != "get-up");
    let mut p = Plan::new(1, c, Some(0), 0.0);
    assert!(p.play("sit", 10.0));
    assert_eq!(p.running(10.0), Some("sit"));
    assert_eq!(p.running(16.5), Some("idle"));
    // a loop that goes is not entered by the way somebody leaves
    assert!(p.play("run:left", 20.0));
    assert_eq!(p.running(20.0), Some("run"));
}

#[test]
fn avatar_planner_a_loop_goes_on_while_it_fades() {
    let mut p = feet("fade", "idle");
    assert!(p.goes(1009.0) == Going::No && p.play("walk", 1010.0));
    assert_eq!(p.goes(1010.1), Going::Walks);
    let end = 1010.0 + 0.8f32 as f64;
    let l = now(&mut p, end + 0.1);
    assert!(
        l.len() == 2 && l[0].0 == "walk" && near(l[0].1, 0.1),
        "{l:?}"
    );
    // a clip that does not go round keeps its last pose
    let mut p = feet("fade", "idle");
    assert!(p.play("wave", 1010.0));
    let l = now(&mut p, 1010.0 + 2.9 + 0.1);
    assert!(
        l.len() == 2 && l[0].0 == "wave" && near(l[0].1, 2.9),
        "{l:?}"
    );
}

/// A link is between two clips, and only between them.
#[test]
fn avatar_planner_a_link_is_between_two() {
    let to = |clip: &str, turn: f32| {
        Some(Link {
            clip: clip.into(),
            at: 0.0,
            turn,
        })
    };
    let make = |names: &[&str], say: &dyn Fn(&str, &mut Says)| {
        let one = |n: &&str| {
            let mut c = info(n, 1.0);
            say(n, &mut c.says);
            c
        };
        Plan::new(1, names.iter().map(one).collect(), Some(0), 0.0)
    };
    // a pose follows nothing
    let mut p = make(&["idle", "in", "model"], &|n, s| {
        if n == "in" {
            s.then = to("model", 0.0);
        }
    });
    assert!(p.play("in", 10.0) && p.running(11.1) == Some("idle"));
    // what goes over the ground is nobody's way out
    let mut p = make(&["idle", "run", "arrive"], &|n, s| match n {
        "run" => (s.loops, s.goes) = (true, Some(0)),
        "arrive" => (s.needs, s.goes) = (to("run", 0.0), Some(1)),
        _ => {}
    });
    assert!(p.play("run", 10.0) && p.running(11.1) == Some("idle"));
    // the way out of one is not the way out of another, and comes after another with a usual fade
    let mut p = make(&["idle", "lie", "sit", "get-up"], &|n, s| {
        s.loops = n == "sit" || n == "lie";
        if n == "get-up" {
            s.needs = to("sit", 0.0);
        }
    });
    assert!(p.play("lie", 10.0) && p.running(11.1) == Some("idle"));
    assert!(p.play("sit", 20.0) && p.running(21.1) == Some("get-up"));
    assert!(p.play("lie", 30.0) && p.play("get-up", 30.5));
    let l = now(&mut p, 30.5 + FADE / 2.0);
    assert!(l.len() == 2 && near(l[1].2, 0.5), "{l:?}");
    // nor is the way in
    let mut p = make(&["idle", "lie-down", "lie", "sit"], &|n, s| {
        s.loops = n == "sit" || n == "lie";
        if n == "lie-down" {
            s.then = to("lie", 0.0);
        }
    });
    assert!(p.play("sit", 10.0) && p.running(10.0) == Some("sit"));
    assert!(p.play("lie", 20.0) && p.running(20.0) == Some("lie-down"));
    // what is no loop is over when it is over
    let mut p = make(&["idle", "fold", "unfold"], &|n, s| {
        if n == "unfold" {
            s.needs = to("fold", 0.0);
        }
    });
    assert!(p.play("fold", 10.0) && p.running(11.1) == Some("idle"));
    // whoever stands is not led away by what needs him to stand
    let mut p = make(&["idle", "bow"], &|n, s| match n {
        "idle" => s.loops = true,
        _ => (s.needs, s.asked) = (to("idle", 0.0), true),
    });
    assert!(p.sequence(10.0, 60.0).iter().all(|s| s.1 == "idle"));
    // nobody gets ready before he runs
    let mut p = make(&["idle", "ready", "run"], &|n, s| match n {
        "ready" => s.then = to("run", 0.0),
        "run" => (s.loops, s.goes) = (true, Some(0)),
        _ => {}
    });
    assert!(p.play("run", 10.0) && p.running(10.0) == Some("run"));
    // who leaves to the right does not run to the left by himself
    let mut p = make(&["idle", "leave", "run"], &|n, s| match n {
        "leave" => (s.then, s.goes) = (to("run", 90.0), Some(1)),
        "run" => (s.loops, s.goes) = (true, Some(0)),
        _ => {}
    });
    assert!(p.play("leave:right", 10.0) && p.again("run:right", 10.5));
    assert!(!p.again("run:left", 10.5) && !p.again("run", 10.5));
}

/// A skirt does not sit: what a figure wears takes clips out of what it can play.
#[test]
fn avatar_planner_what_does_not_go_with_its_clothes() {
    let off = |names: &[&str]| {
        let mut c = sided();
        for n in names {
            let c = c.iter_mut().find(|c| c.name == *n).expect("a clip");
            c.off = true;
        }
        Plan::new(1, c, Some(0), 0.0)
    };
    let mut p = off(&["sit", "sit-down", "get-up"]);
    assert!(!p.play("sit", 10.0) && !p.again("sit", 10.0) && !p.lasts("sit"));
    assert!(!p.play("sit-down", 10.0) && p.means("get-up").is_none());
    assert!(p.play("wave", 10.0));
    // of two feet the other one's can go
    let mut p = off(&["wave"]);
    assert!(p.play("wave", 10.0) && p.running(10.0) == Some("wave-m"));
    // nobody chooses it
    let mut p = off(&["look"]);
    let names: Vec<String> = p.sequence(0.0, 600.0).into_iter().map(|s| s.1).collect();
    assert!(names.iter().any(|n| n == "nod") && !names.iter().any(|n| n == "look"));
    // it is not a way into anything, nor out of it, nor does anything lead to it
    let mut p = off(&["sit-down"]);
    assert!(p.play("sit", 10.0) && p.running(10.0) == Some("sit"));
    let mut p = off(&["get-up"]);
    assert!(p.play("sit", 10.0) && p.running(10.0 + 7.5) == Some("idle"));
    let mut p = off(&["run"]);
    assert!(p.play("leave:left", 10.0) && p.running(10.5) == Some("idle"));
}

/// Files that say nothing of it have names for it.
#[test]
fn avatar_planner_what_goes() {
    let mut c: Vec<ClipInfo> = ["idle", "walk", "leave", "stroll", "dash", "wave"]
        .map(|n| info(n, 1.0))
        .into();
    c[3].says.goes = Some(1);
    (c[4].says.goes, c[4].says.fast) = (Some(1), true);
    let mut p = Plan::new(1, c, Some(0), 0.0);
    for (i, (name, goes)) in [
        ("walk", Going::Walks),
        ("leave", Going::Walks),
        ("stroll", Going::Walks),
        ("dash", Going::Runs),
        ("wave", Going::No),
    ]
    .iter()
    .enumerate()
    {
        let t = 10.0 + 10.0 * i as f64;
        assert!(p.play(name, t));
        assert_eq!(p.goes(t + 0.5), *goes, "{name}");
        // what goes round and goes looks to where it goes
        let stays = !matches!(*name, "walk" | "leave");
        assert_eq!(p.stays(t + 0.5), stays, "{name}");
        assert_eq!(p.goes(t + 1.1), Going::No, "after {name}");
    }
}

/// Links that lead nowhere, to themselves, round in a ring; numbers of any kind: it goes on, and
/// what comes out of it can be drawn.
#[test]
fn avatar_planner_links_of_any_kind() {
    let names = ["idle", "a", "b", "c", "a-m", "a-2", "model", ""];
    for seed in 0..3000u64 {
        let mut d = Dice::new(seed);
        let link = |d: &mut Dice| {
            let l = Link {
                clip: names[d.below(8)].into(),
                at: [0.0, 0.3, -5.0, 1e30, f32::NAN][d.below(5)],
                turn: [0.0, 90.0, -90.0][d.below(3)],
            };
            (d.below(2) == 0).then_some(l)
        };
        let c: Vec<ClipInfo> = (0..1 + d.below(8))
            .map(|i| ClipInfo {
                name: names[if d.below(4) == 0 { d.below(8) } else { i }].into(),
                len: [0.0, 1e-9, 0.04, 0.2, 1.0, 5.0, 600.0][d.below(7)],
                says: Says {
                    stand: d.below(4) == 0,
                    loops: d.below(2) == 0,
                    asked: d.below(3) == 0,
                    feet: ["", "m"][d.below(2)].into(),
                    goes: [None, Some(0), Some(1), Some(-1)][d.below(4)],
                    fast: d.below(2) == 0,
                    hangs: d.below(3) == 0,
                    then: link(&mut d),
                    needs: link(&mut d),
                },
                off: d.below(8) == 0,
            })
            .collect();
        let stand = (d.below(5) > 0).then(|| d.below(c.len()));
        let mut p = Plan::new(seed, c.clone(), stand, 0.0);
        let mut t = 0.0;
        for _ in 0..120 {
            t += d.part() * 2.0;
            if d.below(5) == 0 {
                t += 100.0;
            }
            let what = format!(
                "{}{}",
                names[d.below(8)],
                ["", ":left", ":right"][d.below(3)]
            );
            match d.below(4) {
                0 => _ = p.play(&what, t),
                1 => _ = p.again(&what, t),
                2 => _ = p.lasts(&what),
                _ => {}
            }
            for l in p.layers(t) {
                let len = c[l.clip].len;
                assert!(
                    l.at >= 0.0 && l.at <= len + 1e-3 && (0.0..=1.0).contains(&l.weight),
                    "{seed}: {l:?} of {len}"
                );
            }
            assert!(p.turn(t).abs() <= 90.001, "{seed}: {}", p.turn(t));
            assert!(p.layers(t).len() <= 5);
            p.goes(t);
            p.hangs(t);
        }
    }
}

#[test]
fn avatar_planner_calm_for_three_to_six_seconds() {
    for i in 0..20 {
        let m = moves(&format!("calm {i}"));
        for w in m.windows(2).filter(|w| w[0].1 == "idle") {
            let s = w[1].0 - w[0].0;
            assert!((2.0..=6.01).contains(&s), "{s} s of calm");
        }
    }
}

#[test]
fn avatar_planner_places_differ() {
    let all: Vec<Vec<(f64, String)>> = (0..10).map(|i| moves(&format!("card {i}"))).collect();
    for i in 0..10 {
        for j in 0..i {
            assert_ne!(all[i], all[j]);
            // they do not move at the same time either: of the moves of one, few begin with one of
            // the other
            let near = all[i]
                .iter()
                .filter(|a| {
                    a.1 != "idle"
                        && all[j]
                            .iter()
                            .any(|b| b.1 != "idle" && (a.0 - b.0).abs() < 0.1)
                })
                .count();
            assert!(near * 4 < all[i].len(), "cards {i} and {j} move in step");
        }
    }
    // the standing clip too begins somewhere else in each
    let at: Vec<f32> = (0..10)
        .map(|i| plan(&format!("card {i}")).layers(1000.0)[0].at)
        .collect();
    for i in 0..10 {
        assert!((0..i).all(|j| (at[i] - at[j]).abs() > 1e-3), "{at:?}");
    }
}

#[test]
fn avatar_planner_layers_are_a_pose_at_any_time() {
    let mut p = plan("layers");
    let all = clips();
    let mut last: Option<(f64, Vec<Layer>)> = None;
    for i in 0..36_000 {
        let t = 1000.0 + i as f64 / 60.0;
        if i % 1777 == 0 {
            p.play(["wave", "cheer", "idle", "look"][i / 1777 % 4], t);
        }
        let l = p.layers(t);
        assert!(!l.is_empty() && l.len() <= 5 && l[0].weight == 1.0, "{l:?}");
        assert!(
            l.iter().all(|x| x.at >= 0.0
                && x.at <= all[x.clip].len + 1e-3
                && (0.0..=1.0).contains(&x.weight)),
            "{l:?}"
        );
        // no jumps: from one picture to the next no clip gains or loses more than the fade allows
        if let Some((_, b)) = &last {
            for x in &l {
                let w = b.iter().find(|y| y.clip == x.clip).map(|y| y.weight);
                assert!(
                    x.weight - w.unwrap_or(0.0) <= 0.11
                        || w.is_none() && l.len() == 1 && b.len() == 1,
                    "{b:?} then {l:?}"
                );
            }
        }
        last = Some((t, l));
    }
}

#[test]
fn avatar_planner_walks_as_long_as_it_is_asked() {
    let mut p = plan("walk");
    let mut t = 1010.0;
    assert!(!p.again("walk", t), "it does not walk yet");
    assert!(p.play("walk", t));
    for _ in 0..120 {
        assert_eq!(p.running(t), Some("walk"));
        p.again("walk", t);
        // seamless: the clip goes round, it does not begin anew with a fade
        let l = p.layers(t + 0.35);
        assert!(
            l.iter()
                .any(|x| clips()[x.clip].name == "walk" && x.weight == 1.0),
            "{l:?}"
        );
        t += 0.5;
    }
    // at most one cycle is in store
    t += 2.5;
    assert_ne!(p.running(t), Some("walk"));
}

#[test]
fn avatar_planner_a_walk_goes_round() {
    let mut p = plan("round");
    let t = 1010.0;
    assert!(p.play("walk", t));
    let len = clips().iter().find(|c| c.name == "walk").expect("it").len as f64;
    for k in 0..40 {
        let now = t + k as f64 * 0.1;
        p.again("walk", now);
        let l = *p.layers(now).last().expect("a layer");
        assert_eq!(clips()[l.clip].name, "walk");
        let want = (now - t) % len;
        let off = (l.at as f64 - want).abs();
        assert!(
            off < 1e-3 || (off - len).abs() < 1e-3,
            "{k}: {} and not {want}",
            l.at
        );
    }
}

#[test]
fn avatar_planner_holds_no_more_after_a_day() {
    let mut p = plan("day");
    let size = |p: &Plan| format!("{p:?}").len();
    p.layers(1001.0);
    let first = size(&p);
    let mut t = 1001.0;
    while t < 1001.0 + 86_400.0 {
        t += 1.5;
        p.layers(t);
    }
    assert!(size(&p) < first * 3 + 1000, "{first}, then {}", size(&p));
}

#[test]
fn avatar_planner_a_figure_with_odd_clips() {
    // none at all, only the standing one, none that stands, one of no length, hundreds
    let cases: Vec<(Vec<ClipInfo>, Option<usize>)> = vec![
        (vec![], None),
        (vec![info("idle", 5.0)], Some(0)),
        (vec![info("run", 1.0)], Some(0)),
        (vec![info("idle", 0.0)], Some(0)),
        (
            vec![info("idle", 0.0), info("a", 0.0), info("b", 1e-9)],
            Some(0),
        ),
        (vec![info("a", 2.0), info("b", 3.0)], None),
        (vec![info("idle", 4.0), info("only", 5.0)], Some(0)),
        (
            (0..200).map(|i| info(&format!("c{i}"), 600.0)).collect(),
            Some(0),
        ),
    ];
    for (c, stand) in cases {
        let what = format!("{:?}", c.first());
        let mut p = Plan::new(5, c.clone(), stand, 0.0);
        for i in 0..4000 {
            for x in p.layers(i as f64 * 0.37) {
                assert!(
                    x.clip < c.len() && x.at.is_finite() && x.at >= 0.0 && x.weight.is_finite(),
                    "{what}"
                );
            }
        }
        p.sequence(1500.0, 50.0);
        assert!(!p.play("nothing", 1600.0));
    }
}

#[test]
fn avatar_planner_after_a_long_pause() {
    // a place that nobody showed for a day does not play the day
    let mut p = plan("pause");
    p.layers(1001.0);
    let t = std::time::Instant::now();
    p.layers(1001.0 + 86_400.0 * 365.0);
    assert!(t.elapsed().as_millis() < 50);
}

#[test]
fn avatar_planner_blinks_and_glances() {
    let t = |i: usize| i as f64 / 60.0;
    let n = 60 * 600;
    let a: Vec<Aside> = (0..n).map(|i| aside(7, t(i))).collect();
    let blinks = a
        .windows(2)
        .filter(|w| w[0].blink == 0.0 && w[1].blink > 0.0)
        .count();
    assert!(
        (130..=160).contains(&blinks),
        "{blinks} blinks in ten minutes"
    );
    let shut = a.iter().filter(|x| x.blink > 0.0).count();
    assert!((shut as f64 / blinks as f64 / 60.0 - 0.11).abs() < 0.03);
    assert!(
        a.iter()
            .all(|x| x.glance.0.abs() <= 9.0 && x.glance.1.abs() <= 3.5)
    );
    // the head does not jump
    let jump = a
        .windows(2)
        .map(|w| (w[1].glance.0 - w[0].glance.0).abs())
        .fold(0.0, f32::max);
    assert!(jump < 1.5, "{jump} degrees in one picture");
    assert_eq!(a, (0..n).map(|i| aside(7, t(i))).collect::<Vec<_>>());
    assert_ne!(
        a[..600],
        (0..600).map(|i| aside(8, t(i))).collect::<Vec<_>>()[..]
    );
}
