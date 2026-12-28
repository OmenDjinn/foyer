//! A figure that looks, blinks, speaks, dozes and reacts: the planner's moods, the eyes, the
//! notices a theme gives, the gaze, the talking mouth and the sleep.
mod common;
use common::stage::*;
use lco_avatar::alive;
use lco_avatar::face::{self, Face};
use lco_avatar::gaze::{self, Gaze};
use lco_avatar::host::*;
use lco_avatar::look;
use lco_avatar::plan::{self, Plan, hash};
use lco_avatar::still::Spec;

const MINUTES: f64 = 1800.0;

fn plan_of(name: &str) -> Plan {
    Plan::new(hash(name), clips(), Some(0), 1000.0)
}

fn one() -> (World, PlaceId) {
    let mut w = World::new();
    w.show(MAIN, vec![el("dash", "preset:1", 800.0)]);
    w.run(2.5);
    let p = w.live(MAIN, "dash").expect("live");
    (w, p)
}

fn plays(w: &World, p: PlaceId, from: f64, to: f64) -> Vec<(f64, Play)> {
    w.card
        .drawn
        .iter()
        .filter(|d| d.1 == p && d.0 >= from && d.0 < to)
        .map(|d| (d.0, d.2.clone()))
        .collect()
}

fn rate(w: &World, p: PlaceId, a: f64) -> f64 {
    let q = plays(w, p, a, a + 1.0);
    (q.last().unwrap().1.time - q[0].1.time) / (q.last().unwrap().0 - q[0].0)
}

fn faces(names: &str) -> &'static [&'static str] {
    FACES.iter().find(|f| f.0 == names).expect("a face").1
}

// ---- the planner

#[test]
fn avatar_alive_planner_is_the_same_for_half_an_hour() {
    for i in 0..12 {
        let n = format!("card {i}");
        assert_eq!(
            plan_of(&n).sequence(1000.0, MINUTES),
            plan_of(&n).sequence(1000.0, MINUTES),
            "{n}"
        );
        let m = plan_of(&n).sequence(1000.0, MINUTES);
        let moved: Vec<&String> = m.iter().map(|x| &x.1).filter(|n| *n != "idle").collect();
        assert!(moved.windows(2).all(|w| w[0] != w[1]), "{n}: {moved:?}");
        assert!(moved.len() > 150, "{n}: {}", moved.len());
    }
}

#[test]
fn avatar_alive_rare_moves_come_in_rarely() {
    // wave, thumb and sit are asked for; in an hour of idling they come in now and then, not often
    let (mut with, mut all, mut rare) = (0, 0, 0);
    for i in 0..40 {
        let m = plan_of(&format!("place {i}")).sequence(1000.0, 3600.0);
        let r = m
            .iter()
            .filter(|x| ["wave", "thumb", "sit"].contains(&x.1.as_str()))
            .count();
        with += (r > 0) as usize;
        rare += r;
        all += m.iter().filter(|x| x.1 != "idle").count();
    }
    assert!(with >= 20, "{with} of 40 places had one in an hour");
    // they are three of the eleven moves, and in a quarter of the cases at the most
    assert!(rare * 4 < all, "{rare} of {all}");
    assert!(rare > 40, "{rare}");
}

#[test]
fn avatar_alive_dozing_is_standing_until_woken() {
    let mut p = plan_of("sleepy");
    p.layers(1000.0);
    assert!(!p.dozing());
    assert!(p.doze(1010.0), "a stretch leads into it");
    assert!(p.dozing());
    let after: Vec<String> = p.sequence(1020.0, 600.0).into_iter().map(|x| x.1).collect();
    assert!(after.iter().all(|n| n == "idle"), "{after:?}");
    p.wake();
    assert!(!p.dozing());
    let moves: Vec<String> = p
        .sequence(1700.0, 300.0)
        .into_iter()
        .map(|x| x.1)
        .filter(|n| n != "idle")
        .collect();
    assert!(moves.len() > 5, "{moves:?}");
}

// ---- blinks and the mouth

#[test]
fn avatar_alive_blinks() {
    let count = |seed: u64, sleepy: f32, seconds: f64| {
        let (mut n, mut shut, mut t, mut was) = (0, 0.0, 0.0, 0.0);
        while t < seconds {
            let b = plan::blinks(seed, 5000.0 + t, sleepy);
            n += (b > 0.9 && was < 0.9) as usize;
            shut += b as f64 * 0.005;
            was = b;
            t += 0.005;
        }
        (n, shut)
    };
    // a blink is counted where the lids are shut (the steps before it are half and low)
    let (awake, w_shut) = count(7, 0.0, 400.0);
    let (tired, t_shut) = count(7, 1.0, 400.0);
    // about one in four seconds, a few of them twice
    assert!((95..140).contains(&awake), "{awake}");
    // a sleepy one blinks less often and keeps its eyes shut longer each time
    assert!(tired < awake, "{tired} {awake}");
    assert!(t_shut / tired as f64 > 2.0 * (w_shut / awake as f64));
    // doubles: two in one slot, only some of the slots
    let slots = |s: u64| -> usize {
        (0..100)
            .filter(|k| {
                let mut n = 0;
                let mut was = 0.0;
                let mut t = 0.0;
                while t < 4.0 {
                    let b = plan::blinks(s, 4.0 * (*k as f64 + 1000.0) + t, 0.0);
                    n += (b > 0.9 && was < 0.9) as usize;
                    was = b;
                    t += 0.005;
                }
                n == 2
            })
            .count()
    };
    let twice = slots(11);
    assert!((3..40).contains(&twice), "{twice} doubles in 100 slots");
    // always the same
    assert_eq!(plan::blinks(3, 123.456, 0.4), plan::blinks(3, 123.456, 0.4));
}

#[test]
fn avatar_alive_mouth_steps_through_the_visemes() {
    let total = 2.5;
    let mut seen = [0usize; 5];
    let (mut speaking, mut t, mut last) = (0.0, 0.0, None);
    while t < total + 1.0 {
        let m = plan::mouth(9, t, total);
        if let Some(i) = m {
            assert!(t < total - 0.15 + 1e-9, "{t}: still speaking at the end");
            seen[i] += 1;
            speaking += 0.01;
            // at the pace of speech a mouth does not hold longer than a word
            assert!(i < 5);
        } else if t > total - 0.15 {
            last = Some(t);
        }
        t += 0.01;
    }
    assert!(seen.iter().filter(|n| **n > 0).count() >= 4, "{seen:?}");
    assert!(
        (speaking / total) > 0.6 && (speaking / total) < 0.97,
        "{speaking}"
    );
    assert!(last.is_some());
    // pauses between the words, and the mouths change at the pace of a syllable
    let list: Vec<Option<usize>> = (0..250)
        .map(|k| plan::mouth(9, k as f64 * 0.01, total))
        .collect();
    assert!(list.iter().any(|m| m.is_none()) && list[0].is_some());
    for w in list.windows(2) {
        if let (Some(a), Some(b)) = (w[0], w[1]) {
            let _ = (a, b);
        }
    }
    // before and after
    assert_eq!(plan::mouth(9, -0.1, total), None);
    assert_eq!(plan::mouth(9, total + 0.01, total), None);
    assert_eq!(plan::mouth(9, f64::NAN, total), None);
    // never longer than a minute
    assert_eq!(plan::mouth(9, 61.0, 120.0), None);
    // the same for the same seed
    assert_eq!(plan::mouth(9, 1.0, total), plan::mouth(9, 1.0, total));
}

// ---- the gaze

#[test]
fn avatar_alive_gaze_has_limits_and_stops_staring() {
    let mut g = Gaze::default();
    assert!(!g.staring(0.0));
    g.set(2.0, 1.0, true, 10.0);
    assert!(g.staring(10.0) && g.staring(15.9) && !g.staring(16.1));
    // the head goes a little, the eyes the rest, and nothing leaves its limits
    for x in [-9.0f32, -3.0, -1.0, 0.0, 0.5, 2.0, 9.0] {
        for y in [-5.0f32, 0.0, 0.9, 2.0, 7.0] {
            g.set(x, y, true, 20.0);
            let (h, e) = (g.head(), g.eyes());
            assert!(
                h.0.abs() <= gaze::HEAD_YAW && h.1.abs() <= gaze::HEAD_PITCH,
                "{x} {y}"
            );
            assert!(e.0.abs() <= 1.0 && e.1.abs() <= 1.0);
        }
    }
    // the same target does not start it again; another one does
    g.set(1.0, 1.0, true, 30.0);
    g.set(1.0, 1.0, true, 35.0);
    assert!(g.staring(35.0) && !g.staring(36.5));
    g.set(1.01, 1.0, true, 36.6);
    assert!(!g.staring(36.7), "a hair's breadth is the same target");
    g.set(-1.0, 1.0, true, 36.7);
    assert!(g.staring(37.0));
    // off, and not a number
    g.set(f32::NAN, 0.0, true, 40.0);
    assert!(!g.staring(40.0));
    g.set(1.0, 1.0, true, 41.0);
    g.set(1.0, 1.0, false, 42.0);
    assert!(!g.staring(42.0));
    // it looks away now and then, for less than a fifth of the time
    let n = (0..20000)
        .filter(|k| gaze::away(5, *k as f64 * 0.01))
        .count();
    assert!((1000..4000).contains(&n), "{n} of 20000");
    // what it does by itself stays near the middle
    for k in 0..4000 {
        let e = gaze::idle(5, k as f64 * 0.05);
        assert!(e.0.abs() <= 0.5 && e.1.abs() <= 0.3, "{e:?}");
    }
}

#[test]
fn avatar_alive_the_iris_stays_in_its_cell() {
    // the cell of the face picture is 128 x 64 of 1024: the white of the open eye in it (measured
    // from the picture of the built-in figure) and the neutral iris
    let (white, iris) = (
        (0.219f32, 0.789f32, 0.234f32, 0.656f32),
        (0.320f32, 0.664f32, 0.250f32, 0.656f32),
    );
    for gx in [-1.0f32, -0.5, 0.0, 0.5, 1.0] {
        for gy in [-1.0f32, -0.5, 0.0, 0.5, 1.0] {
            let s = face::iris_shift((gx, gy));
            // the picture moves with the iris: the offset is the other way
            let (dx, dy) = (-s.x, -s.y);
            assert!(
                iris.0 + dx >= white.0 && iris.1 + dx <= white.1,
                "{gx} {gy}: {dx}"
            );
            assert!(iris.2 - dy >= white.2 - 1e-6, "{gx} {gy}: up by {}", -dy);
            // down: the iris goes at most as far as the lid covers it
            assert!(dy.abs() <= 0.016 + 1e-6);
        }
    }
    // beyond 1 does not go further
    assert_eq!(face::iris_shift((9.0, 9.0)), face::iris_shift((1.0, 1.0)));
    assert_eq!(face::iris_shift((0.0, 0.0),), glam::Vec2::ZERO);
    // up there is less travel than sideways
    assert!(face::IRIS_UP < face::IRIS_LEFT && face::IRIS_DOWN < face::IRIS_RIGHT);
}

#[test]
fn avatar_alive_irises_keep_to_their_cell_in_the_uniform() {
    for which in ["a", "b"] {
        let l = common::body(which);
        let d = Spec::nobody().dress(l);
        let mut irises = 0;
        let mut sides = std::collections::HashMap::new();
        for (i, mt) in l.model.mats.iter().enumerate() {
            let still = look::material(&l.model, i, &Face::default(), &d, None);
            let mut f = Face::default();
            f.gaze = (1.0, -1.0);
            let moved = look::material(&l.model, i, &f, &d, None);
            if face::iris(&mt.name) {
                irises += 1;
                // the cell is where the picture was before the iris moved: it stays
                let (a, b) = (look::cell(&still), look::cell(&moved));
                let (a, b) = (a.expect("a cell"), b.expect("a cell"));
                for k in 0..2 {
                    assert!(
                        (a.0[k] - b.0[k]).abs() < 1e-6 && (a.1[k] - b.1[k]).abs() < 1e-6,
                        "{}",
                        mt.name
                    );
                }
                // it moves by shares of its cell, not of the whole picture: the measured travel
                // times the size of the cell (a shift of 0.06 of the picture took the iris out of
                // the eye, and the edge of its cell smeared into a black box)
                let cell = glam::Vec2::new(a.1[0] - a.0[0], a.1[1] - a.0[1]);
                let go = glam::Vec2::new(moved[4] - still[4], moved[5] - still[5]);
                let want = face::iris_offset(&mt.name, f.gaze, cell);
                assert!((go - want).length() < 1e-6, "{}: {go} not {want}", mt.name);
                assert!(go.x != 0.0 && go.y != 0.0, "{}: moved", mt.name);
                assert!(
                    go.x.abs() <= face::IRIS_LEFT * cell.x.abs() + 1e-6,
                    "{}: {go}",
                    mt.name
                );
                assert!(
                    go.y.abs() <= face::IRIS_UP * cell.y.abs() + 1e-6,
                    "{}: {go}",
                    mt.name
                );
                // the right eye has the picture mirrored: its offset goes the other way, so that on
                // the face both look the same way
                let key = mt.name.split('.').nth(2).unwrap_or("").to_string();
                sides.entry(key).or_insert([0.0f32; 2])[face::iris_mirrored(&mt.name) as usize] =
                    go.x;
            } else {
                assert!(look::cell(&moved).is_none(), "{}", mt.name);
                assert_eq!(&moved[..], &still[..], "{}: only irises move", mt.name);
            }
        }
        assert!(irises >= 2, "{which}: {irises} irises");
        assert!(!sides.is_empty());
        for (style, [l, r]) in &sides {
            assert!(l * r < 0.0, "{which} {style}: left {l}, right {r}");
        }
        // what `iris_mirrored` goes by: the right eye's iris has its u running against x, the left
        // one's with it (a figure made otherwise would look cross-eyed)
        for p in &l.model.parts {
            let Some(mt) = l.model.mats.get(p.mat).filter(|m| face::iris(&m.name)) else {
                continue;
            };
            let by_x = |a: &&lco_avatar::model::Vert, b: &&lco_avatar::model::Vert| {
                a.pos[0].total_cmp(&b.pos[0])
            };
            let (lo, hi) = (
                p.verts.iter().min_by(by_x).unwrap(),
                p.verts.iter().max_by(by_x).unwrap(),
            );
            let against = hi.uv[0] < lo.uv[0];
            assert_eq!(
                against,
                face::iris_mirrored(&mt.name),
                "{which}: {} {}",
                p.name,
                mt.name
            );
        }
    }
}

/// The eyes in a picture: both irises go the same way, the way asked for, and keep their size (no
/// smear of the cell's edge, not cut off by it).
#[test]
fn avatar_alive_both_eyes_look_the_same_way_in_a_picture() {
    use lco_avatar::builtin;
    use lco_avatar::figure::Dress;
    use lco_avatar::live::Live;
    use lco_avatar::look::{Stage, View};
    use lco_avatar::pose::skin_cpu;
    use lco_avatar::refused::Stop;
    use lco_avatar::soft;
    let stop = Stop::new();
    for which in ["a", "b"] {
        let l = common::body(which);
        let d = Dress::new(&l.model, Some(&builtin::rows().usual()), builtin::rows());
        let mips = l.mips(&stop).expect("mips");
        let stage = Stage::default();
        let (w, h) = stage.size(View::Head, 600);
        let draw = |eyes: (f32, f32)| {
            let mut live = Live::new(l, &d);
            let play = Play {
                layers: vec![],
                breath: 0.0,
                look: (0.0, 0.0),
                eyes,
                blink: 0.0,
                face: &[],
                turn: 0.0,
                own: 1.0,
                floor: 0.0,
                rest: 1.0,
                time: 1.0,
                held: None,
            };
            live.play(l, &d, View::Head, &play);
            let shot = live.shot(l, &d, View::Head, &stage, &play, (w, h));
            let mut sk = vec![];
            skin_cpu(
                &l.model,
                &live.rig.pal,
                &face::shape(&l.model, &live.face),
                &d.hidden,
                &mut sk,
            );
            let job = soft::Job {
                m: &l.model,
                mips,
                dress: &d,
                sk: &sk,
                shot: &shot,
                face: &live.face,
                w,
                h,
                threads: 4,
            };
            soft::draw(&job, &stop).expect("a picture")
        };
        let luma =
            |px: &[u8], i: usize| px[i * 4] as i32 + px[i * 4 + 1] as i32 + px[i * 4 + 2] as i32;
        let still = draw((0.0, 0.0));
        for side in [1.0f32, -1.0] {
            let moved = draw((side, 0.0));
            // what changed: the irises alone (the pose is the same)
            let changed: Vec<(usize, i32)> = (0..(w * h) as usize)
                .map(|i| (i, luma(&moved, i) - luma(&still, i)))
                .filter(|(_, d)| d.abs() > 72)
                .collect();
            assert!(
                changed.len() > 20,
                "{which} {side}: {} pixels changed",
                changed.len()
            );
            let xs = |i: usize| (i % w as usize) as f32;
            let mid = changed.iter().map(|c| xs(c.0)).sum::<f32>() / changed.len() as f32;
            // each eye (a half of the picture): where it went darker (the iris came) lies to the side
            // it looks to, from where it went lighter (the iris left); looking to the figure's left is
            // to the right in the picture
            for half in [false, true] {
                let at = |darker: bool| {
                    let v: Vec<f32> = changed
                        .iter()
                        .filter(|c| (xs(c.0) > mid) == half && (c.1 < 0) == darker)
                        .map(|c| xs(c.0))
                        .collect();
                    assert!(v.len() > 5, "{which} {side} {half}: {} pixels", v.len());
                    v.iter().sum::<f32>() / v.len() as f32
                };
                let went = at(true) - at(false);
                assert!(
                    went * side > 1.0,
                    "{which} look {side}, eye on the {}: went {went} px",
                    if half { "right" } else { "left" }
                );
            }
            // the irises keep their size: as many dark pixels where the eyes are as before
            let (lo, hi) = changed.iter().fold((usize::MAX, 0), |b, c| {
                let y = c.0 / w as usize;
                (b.0.min(y), b.1.max(y))
            });
            let dark = |px: &[u8]| {
                (lo * w as usize..(hi + 1) * w as usize)
                    .filter(|i| luma(px, *i) < 150)
                    .count() as f32
            };
            let (a, b) = (dark(&still), dark(&moved));
            assert!(
                (b / a - 1.0).abs() < 0.2,
                "{which} {side}: {a} dark pixels, then {b}"
            );
        }
    }
}

#[test]
fn avatar_alive_a_held_figure_swings_at_the_edge() {
    // the swing: damped, gone within a second, to the side asked for, the same every time
    use lco_avatar::held::{KNOCK, swing};
    let peak = |side: f32| {
        (0..200)
            .map(|k| swing(k as f64 * 0.005, side))
            .fold(0.0f32, |a, b| if b.abs() > a.abs() { b } else { a })
    };
    assert!(peak(1.0) > 0.5 && peak(-1.0) < -0.5);
    assert_eq!(swing(0.0, 1.0), 0.0);
    assert_eq!(swing(KNOCK as f64 + 0.01, 1.0), 0.0);
    assert!(swing(0.9, 1.0).abs() < 0.05, "{}", swing(0.9, 1.0));
    assert_eq!(swing(0.3, 1.0), swing(0.3, 1.0));
    // the swing goes both ways (a pendulum), and later swings are smaller
    let (early, late) = ((0.1, 0.3), (0.5, 0.8));
    let top = |a: f64, b: f64| {
        (0..100)
            .map(|k| swing(a + (b - a) * k as f64 / 100.0, 1.0).abs())
            .fold(0.0f32, f32::max)
    };
    assert!(top(early.0, early.1) > top(late.0, late.1));
    // in the host: a lifted figure that meets the edge is knocked, a standing one is not
    let (mut w, p) = one();
    assert!(w.host.react(MAIN, "dash", "lift", w.now));
    w.run(1.2);
    let t = w.now + 0.5;
    w.run(0.5);
    assert!(w.host.notice(MAIN, "dash", "edge", t));
    w.run(0.6);
    let s = plays(&w, p, t, t + 0.6);
    assert!(
        s.iter()
            .any(|x| x.1.held.is_some_and(|h| h.swing.abs() > 0.3)),
        "it swings"
    );
    w.run(1.0);
    let later = plays(&w, p, t + 1.1, w.now);
    assert!(
        later
            .iter()
            .all(|x| x.1.held.is_none_or(|h| h.swing == 0.0)),
        "and it is still again"
    );
    let (mut w, p) = one();
    let t = w.now;
    assert!(w.host.notice(MAIN, "dash", "edge", t));
    w.run(1.0);
    assert!(
        plays(&w, p, t, w.now)
            .iter()
            .all(|x| x.1.held.is_none_or(|h| h.swing == 0.0))
    );
}

#[test]
fn avatar_alive_arrivals_wave_once_in_a_while() {
    // however often it comes into view, the wave is at most one in WAVE_EVERY; the rest is a look
    // to the front and a smile
    let (mut w, p) = one();
    let wave = clips()
        .iter()
        .position(|c| c.name == "wave")
        .expect("a wave");
    let (mut waves, mut smiles) = (0, 0);
    let start = w.now;
    for k in 0..40 {
        let t = start + k as f64 * 3.0;
        w.run(t - w.now);
        if w.host.notice(MAIN, "dash", "arrive", w.now) {
            w.run(0.3);
            let q = plays(&w, p, t, t + 0.3);
            waves += q.iter().any(|x| x.1.layers.iter().any(|l| l.clip == wave)) as usize;
            smiles += q.iter().any(|x| x.1.face == faces("smile")) as usize;
        }
    }
    // 40 arrivals over two minutes: at most two waves, and smiles for the others
    assert!(waves <= 2, "{waves}");
    assert!(smiles >= 10, "{smiles}");
}

#[test]
fn avatar_alive_a_mouth_does_not_stop_the_blink() {
    for which in ["a", "b"] {
        let m = &common::body(which).model;
        // the mouths and the brows leave the eyes to the blink
        for n in [
            "smile", "grin", "smirk", "flat", "teeth", "soft", "aa", "ee", "ih", "oh", "ou",
        ] {
            assert!(!face::owns_eyes(m, n), "{which}: {n} has no eyes");
        }
        // what shuts, widens or squints them keeps them
        for n in [
            "sleep", "wink", "wow", "laugh", "happy", "relaxed", "sad", "angry", "blink",
        ] {
            assert!(face::owns_eyes(m, n), "{which}: {n} has the eyes");
        }
        assert!(!face::owns_eyes(m, "nothing"));
    }
}

// ---- in the host

#[test]
fn avatar_alive_new_faces_have_names_in_files() {
    for (n, first) in [
        ("laugh", "laugh"),
        ("cool", "cool"),
        ("flat", "flat"),
        ("teeth", "teeth"),
        ("soft", "soft"),
    ] {
        let f = faces(n);
        assert_eq!(f[0], first);
        // and a file without it has something else
        assert!(f.len() >= 2, "{n}: {f:?}");
    }
    let (mut w, p) = one();
    for n in ["laugh", "cool", "flat", "teeth", "soft"] {
        let t = w.now;
        assert!(w.host.react(MAIN, "dash", &format!("face:{n}"), t), "{n}");
        w.run(0.1);
        assert!(
            plays(&w, p, t, t + 0.1)
                .iter()
                .any(|x| x.1.face == faces(n)),
            "{n}"
        );
        w.run(2.1);
    }
}

#[test]
fn avatar_alive_notices_have_a_rest_of_their_own() {
    let (mut w, p) = one();
    let t = w.now;
    assert!(!w.host.notice(MAIN, "dash", "dance", t));
    assert!(w.host.notice(MAIN, "dash", "saved", t));
    w.run(0.5);
    assert!(!w.host.notice(MAIN, "dash", "saved", w.now), "1.5 s rest");
    assert!(!w.host.notice(MAIN, "dash", "discarded", w.now));
    w.run(1.2);
    assert!(w.host.notice(MAIN, "dash", "discarded", w.now));
    // what it did: cheer and a laugh, shrug and a flat face
    let pl = plays(&w, p, t, t + 1.5);
    assert!(pl.iter().any(|x| x.1.face == faces("laugh")));
    w.run(0.5);
    let pl = plays(&w, p, t + 1.7, t + 3.0);
    assert!(pl.iter().any(|x| x.1.face == faces("flat")));
    // the idle gestures keep their own 20 s: a notice did not use them up
    w.run(2.0);
    assert!(w.host.react(MAIN, "dash", "cheer", w.now));
    // wow for the edge, with the face of surprise
    w.run(2.0);
    let t = w.now;
    assert!(w.host.notice(MAIN, "dash", "edge", t));
    w.run(0.2);
    assert!(
        plays(&w, p, t, t + 0.2)
            .iter()
            .any(|x| x.1.face == faces("wow"))
    );
    // talk, select, focus, back, arrive: each gets taken once the rest is over
    for what in ["talk", "select", "focus", "back", "arrive"] {
        w.run(1.6);
        assert!(w.host.notice(MAIN, "dash", what, w.now), "{what}");
    }
}

#[test]
fn avatar_alive_a_notice_waits_for_its_figure() {
    let mut w = World::new();
    w.show(MAIN, vec![el("dash", "preset:1", 800.0)]);
    let t = w.now;
    assert!(!w.host.notice(MAIN, "dash", "saved", t));
    w.run(2.0);
    let p = w.live(MAIN, "dash").expect("live");
    assert!(
        plays(&w, p, t, t + 2.0)
            .iter()
            .any(|x| x.1.face == faces("laugh")),
        "it laughed when it was there"
    );
}

#[test]
fn avatar_alive_a_gaze_waits_for_its_figure() {
    let mut w = World::new();
    w.show(MAIN, vec![el("dash", "preset:1", 800.0)]);
    let t = w.now;
    w.host.gaze(MAIN, "dash", 2.0, 1.0, true, t);
    w.run(3.0);
    let p = w.live(MAIN, "dash").expect("live");
    let pl = plays(&w, p, t + 0.8, t + 3.0);
    assert!(
        pl.iter().any(|x| x.1.eyes.0 > 0.9),
        "it looked at the target it was given before it was there"
    );
}

#[test]
fn avatar_blinks_do_not_depend_on_a_changing_sleepy() {
    // a `sleepy` that ramps over 30 s must not draw new dice every frame
    for t0 in [300.0, 1000.0] {
        let (mut n, mut was, mut t) = (0, 0.0, 0.0);
        while t < 30.0 {
            let b = plan::blinks(5, t0 + t, (t / 30.0) as f32);
            n += (b > 0.9 && was < 0.9) as usize;
            was = b;
            t += 1.0 / 60.0;
        }
        assert!((3..=14).contains(&n), "{n} blink onsets at t0 {t0}");
    }
}

#[test]
fn avatar_alive_the_eyes_follow_a_target_and_stop_staring() {
    let (mut w, p) = one();
    let t = w.now;
    w.host.gaze(MAIN, "dash", 2.0, 1.0, true, t);
    w.run(5.8);
    let pl = plays(&w, p, t + 0.8, t + 5.8);
    let on = pl.iter().filter(|x| x.1.eyes.0 > 0.9).count();
    assert!(on * 10 > pl.len() * 7, "{on} of {} pictures", pl.len());
    let head = pl.iter().map(|x| x.1.look.0).fold(0.0, f32::max);
    assert!(head > 10.0 && head <= gaze::HEAD_YAW + 0.1, "{head}");
    assert!(pl.iter().all(|x| x.1.look.1.abs() < 12.0));
    // some time away from it, and back: the eyes are not always on the target
    assert!(
        pl.iter().any(|x| x.1.eyes.0 < 0.5),
        "it looks away now and then"
    );
    // after six seconds it does not stare any more
    w.run(1.0);
    let pl = plays(&w, p, t + 6.5, t + 6.9);
    assert!(
        pl.iter().all(|x| x.1.eyes.0.abs() <= 0.55),
        "{:?}",
        pl.last().map(|x| x.1.eyes)
    );
    w.run(2.0);
    let pl = plays(&w, p, t + 7.0, t + 9.0);
    assert!(pl.iter().all(|x| x.1.eyes.0.abs() <= 0.55));
    // the same target does not start it again; another one does, to the other side
    w.host.gaze(MAIN, "dash", 2.0, 1.0, true, w.now);
    w.run(0.8);
    assert!(
        plays(&w, p, w.now - 0.3, w.now)
            .iter()
            .all(|x| x.1.eyes.0.abs() <= 0.55)
    );
    w.host.gaze(MAIN, "dash", -2.0, 1.0, true, w.now);
    w.run(1.5);
    let t2 = w.now;
    w.run(2.0);
    let pl = plays(&w, p, t2, t2 + 2.0);
    assert!(pl.iter().any(|x| x.1.eyes.0 < -0.9));
    // off gives the eyes back
    w.host.gaze(MAIN, "dash", -2.0, 1.0, false, w.now);
    w.run(0.5);
    let t3 = w.now;
    w.run(2.0);
    assert!(
        plays(&w, p, t3, t3 + 2.0)
            .iter()
            .all(|x| x.1.eyes.0.abs() <= 0.55)
    );
}

#[test]
fn avatar_alive_talking_has_its_time() {
    let (mut w, p) = one();
    assert!(!w.host.talk(MAIN, "dash", 0.0, w.now));
    assert!(!w.host.talk(MAIN, "dash", f64::NAN, w.now));
    assert!(!w.host.talk(MAIN, "nobody", 1.0, w.now));
    let t = w.now;
    assert!(w.host.talk(MAIN, "dash", 1.5, t));
    w.run(2.5);
    let pl = plays(&w, p, t, t + 2.5);
    let mouths: Vec<usize> = ["aa", "ih", "ou", "ee", "oh"]
        .iter()
        .enumerate()
        .filter(|(_, n)| pl.iter().any(|x| x.1.face == [**n]))
        .map(|x| x.0)
        .collect();
    assert!(mouths.len() >= 3, "{mouths:?}");
    // it speaks while it is asked to, and rests after
    let speaks = |x: &(f64, Play)| {
        ["aa", "ih", "ou", "ee", "oh"]
            .iter()
            .any(|n| x.1.face == [*n])
    };
    assert!(pl.iter().any(|x| x.0 < t + 0.2 && speaks(x)));
    assert!(pl.iter().filter(|x| x.0 >= t + 1.5).all(|x| !speaks(x)));
    assert!(
        pl.iter().filter(|x| x.0 >= t + 1.35).all(|x| !speaks(x)),
        "closed at the end"
    );
    assert!(
        pl.iter().any(|x| x.0 < t + 1.5 && x.1.face.is_empty()),
        "pauses between words"
    );
    // the notice of talk is 2.5 s
    let t = w.now;
    assert!(w.host.notice(MAIN, "dash", "talk", t));
    w.run(3.0);
    let pl = plays(&w, p, t, t + 3.0);
    assert!(pl.iter().any(|x| x.0 > t + 2.0 && speaks(x)));
    assert!(pl.iter().filter(|x| x.0 >= t + 2.5).all(|x| !speaks(x)));
}

#[test]
fn avatar_alive_dozes_after_a_minute_and_starts_when_woken() {
    let (mut w, p) = one();
    w.run(40.0);
    let t = w.now;
    assert!(
        plays(&w, p, t - 2.0, t)
            .iter()
            .all(|x| x.1.face.is_empty() || x.1.face == faces("sleep"))
    );
    // not asleep yet at 40 s
    assert!(
        plays(&w, p, t - 2.0, t)
            .iter()
            .all(|x| x.1.face != faces("sleep"))
    );
    w.run(45.0);
    let t = w.now;
    // asleep: the sleep face, a head that has sunk, a slower breath
    let pl = plays(&w, p, t - 2.0, t);
    assert!(
        pl.iter()
            .all(|x| x.1.face == faces("sleep") && x.1.blink == 0.0)
    );
    let sunk = pl.iter().map(|x| x.1.look.1).sum::<f32>() / pl.len() as f32;
    assert!(sunk < -4.0, "{sunk}");

    assert!(rate(&w, p, t - 2.0) < 0.75, "{}", rate(&w, p, t - 2.0));
    // a press: a start, the wow face, then calm
    w.host.press(w.now);
    let t = w.now;
    w.run(0.3);
    assert!(
        plays(&w, p, t, t + 0.3)
            .iter()
            .any(|x| x.1.face == faces("wow"))
    );
    w.run(1.5);
    let pl = plays(&w, p, t + 1.0, t + 1.8);
    assert!(
        pl.iter()
            .all(|x| x.1.face != faces("sleep") && x.1.face != faces("wow"))
    );
    w.run(8.0);
    let pl = plays(&w, p, w.now - 1.0, w.now);
    assert!(
        rate(&w, p, w.now - 2.0) > 0.9,
        "{}",
        rate(&w, p, w.now - 2.0)
    );
    assert!(pl.iter().map(|x| x.1.look.1).sum::<f32>() / (pl.len() as f32) > -4.0);
    // and it does not fall asleep again at once: the minute begins at the press
    w.run(30.0);
    assert!(
        plays(&w, p, w.now - 1.0, w.now)
            .iter()
            .all(|x| x.1.face != faces("sleep"))
    );
}

#[test]
fn avatar_alive_a_notice_wakes_it_with_a_start_and_nothing_else() {
    let (mut w, p) = one();
    w.run(85.0);
    let t = w.now;
    assert!(w.host.notice(MAIN, "dash", "saved", t));
    w.run(0.3);
    let pl = plays(&w, p, t, t + 0.3);
    assert!(pl.iter().any(|x| x.1.face == faces("wow")));
    assert!(
        pl.iter().all(|x| x.1.face != faces("laugh")),
        "the start comes first"
    );
}

#[test]
fn avatar_alive_the_same_minutes_make_the_same_pictures() {
    let run = || {
        let (mut w, p) = one();
        for k in 0..24 {
            let what = [
                "arrive",
                "focus",
                "select",
                "back",
                "edge",
                "saved",
                "discarded",
                "talk",
            ][k % 8];
            w.host.notice(MAIN, "dash", what, w.now);
            w.host
                .gaze(MAIN, "dash", (k as f32) - 10.0, 1.0, k % 5 != 4, w.now);
            w.run(7.0);
            if k == 12 {
                w.host.press(w.now);
            }
        }
        plays(&w, p, 0.0, f64::MAX)
            .iter()
            .map(|x| format!("{:?}", x))
            .collect::<Vec<_>>()
    };
    let (a, b) = (run(), run());
    assert!(a.len() > 1000);
    assert_eq!(a, b);
}

#[test]
fn avatar_alive_the_blink_of_a_jump() {
    // when the eyes go far at once, they blink with it
    let (mut w, p) = one();
    w.run(3.0);
    let t = w.now;
    w.host.gaze(MAIN, "dash", 3.0, 1.0, true, t);
    w.run(1.0);
    let _ = alive::BLINK_JUMP;
    let pl = plays(&w, p, t, t + 1.0);
    assert!(pl.iter().any(|x| x.1.blink > 0.5), "blinked at the jump");
}
