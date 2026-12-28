//! M3c: what a figure has in its hand. The rows `prop` and `prop-color`, the pose of the arm that
//! goes with a thing (`hold`), and that it is the same wherever a figure is drawn.
mod common;
use common::{body, glb};
use glam::{Mat4, Quat, Vec3};
use lco_avatar::builtin;
use lco_avatar::choices::{Look, PROP, Rows, STAND};
use lco_avatar::figure::Dress;
use lco_avatar::held::Aloft;
use lco_avatar::hold::{Hold, Share, Turn, mix};
use lco_avatar::host::Play;
use lco_avatar::import;
use lco_avatar::live::Live;
use lco_avatar::loaded::Loaded;
use lco_avatar::look::View;
use lco_avatar::model::NONE;
use lco_avatar::plan::{Layer, Plan};
use lco_avatar::pose::Pose;
use lco_avatar::refused::Stop;
use serde_json::{Value, json};

const THINGS: [&str; 3] = ["controller", "mug", "plush"];

fn look(body: &str, pairs: &[(&str, &str)]) -> Look {
    let mut l = builtin::rows().usual();
    l.0.insert("body".into(), body.into());
    for (k, v) in pairs {
        l.0.insert(k.to_string(), v.to_string());
    }
    l
}
fn dress(l: &Loaded, body: &str, prop: &str) -> Dress {
    let look = look(body, &[(PROP, prop)]);
    Dress::new(&l.model, Some(&look), builtin::rows())
}
fn play(layers: Vec<Layer>, rest: f32, time: f64) -> Play {
    Play {
        layers,
        breath: 0.0,
        look: (0.0, 0.0),
        blink: 0.0,
        face: &[],
        turn: 0.0,
        own: 1.0,
        floor: 1.0,
        rest,
        time,
        eyes: (0.0, 0.0),
        held: None,
    }
}
fn clip(l: &Loaded, name: &str) -> usize {
    let at = l.clips.iter().position(|c| c.name == name);
    at.unwrap_or_else(|| panic!("no clip {name}"))
}
fn node(l: &Loaded, name: &str) -> usize {
    let at = l.model.nodes.iter().position(|n| n.name == name);
    at.unwrap_or_else(|| panic!("no bone {name}"))
}

#[test]
fn avatar_prop_rows() {
    let rows = builtin::rows();
    let at = |id: &str| rows.rows.iter().position(|r| r.id == id).expect("a row");
    assert_eq!(at("prop"), at("bag-trim") + 1);
    assert_eq!(at("prop-color"), at("prop") + 1);
    let (r, c) = (&rows.rows[at("prop")], &rows.rows[at("prop-color")]);
    assert!(r.is_prop() && c.is_prop());
    assert_eq!(rows.rows.iter().filter(|r| r.is_prop()).count(), 2);
    assert_eq!(r.label, "Held item");
    assert_eq!(c.label, "Held item colour");
    let ids = |r: &lco_avatar::choices::Row| -> Vec<String> {
        r.choices.iter().map(|c| c.id.clone()).collect()
    };
    assert_eq!(ids(r), ["none", "controller", "mug", "plush"]);
    let labels: Vec<&str> = r.choices.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, ["None", "Game controller", "Mug", "Plush toy"]);
    assert_eq!((r.usual, c.usual), (0, 0));
    assert_eq!(r.choices[0].set, Default::default(), "nothing by itself");
    for (k, t) in r.choices[1..].iter().zip(THINGS) {
        assert_eq!(k.set.parts, [format!("prop:{t}")]);
    }
    // its colours: the first says nothing, so that every thing has the ones it was made with
    assert_eq!(c.choices[0].label, "Usual");
    assert_eq!(c.choices[0].set, Default::default());
    assert_eq!(c.slot, "prop");
    assert!(c.at("gold").is_some(), "a prize later on; now a colour");
    for k in &c.choices[1..] {
        let slots: Vec<&str> = k.set.colors.keys().map(|s| s.as_str()).collect();
        assert_eq!(slots, ["prop", "prop2"], "{}", k.id);
    }
}

#[test]
fn avatar_prop_random_changes_nothing_older() {
    let rows = builtin::rows();
    let mut old: Rows = rows.clone();
    old.rows.retain(|r| !r.is_prop());
    let (n, mut has, mut coloured, mut each) = (4000, 0, 0, [0; 3]);
    for seed in 0..n {
        for b in [None, Some("a"), Some("b")] {
            let mut l = rows.random_as(seed, b);
            let (p, c) = (l.0.remove("prop"), l.0.remove("prop-color"));
            assert_eq!(l, old.random_as(seed, b), "seed {seed}");
            if b.is_some() {
                continue;
            }
            let p = p.expect("the row is drawn");
            if let Some(k) = THINGS.iter().position(|t| *t == p) {
                (has, each[k]) = (has + 1, each[k] + 1);
                coloured += (c.as_deref() != Some("usual")) as usize;
            }
        }
    }
    let part = has as f64 / n as f64;
    assert!((0.08..0.12).contains(&part), "one in ten: {part}");
    assert!(each.iter().all(|k| *k > has / 5), "{each:?}");
    let part = coloured as f64 / has as f64;
    assert!((0.4..0.6).contains(&part), "half in another colour: {part}");
}

/// What the files say of the things: a bone in the right hand, the arm that brings it up, the feet.
#[test]
fn avatar_prop_files() {
    for b in ["a", "b"] {
        let l = body(b);
        let bone = node(l, "prop");
        assert_eq!(l.model.nodes[bone].parent, node(l, "rightHand"));
        for t in THINGS {
            let d = dress(l, b, t);
            let h = d.hold.as_ref().expect("it is held");
            assert_eq!((h.bone, h.feet.as_str()), (bone, "m"));
            let side = |list: &[Turn], s: &str| {
                list.iter().all(|(i, q, high)| {
                    let name = l.model.nodes[*i].name.to_lowercase();
                    q.is_normalized() && high.is_normalized() && name.contains(s)
                })
            };
            assert!(h.arm.len() >= 4 && side(&h.arm, "right"), "{b} {t}");
            assert_eq!(h.grip.len(), 15, "{b} {t}: five fingers");
            assert!(side(&h.grip, "right"));
            assert_eq!(
                h.other.len(),
                if t == "controller" {
                    15 + h.arm.len()
                } else {
                    0
                }
            );
            assert!(side(&h.other, "left"));
            // the upper arm lifts it, with the two helper bones that follow that; nothing else is
            // another turn then
            let up = |list: &[Turn]| -> Vec<String> {
                let of = list.iter().filter(|(_, q, high)| q != high);
                of.map(|x| l.model.nodes[x.0].name.clone()).collect()
            };
            let lifts =
                |s: &str| ["UpperArm", "ShoulderHalf", "UpperArmSwing"].map(|n| format!("{s}{n}"));
            assert_eq!(up(&h.arm), lifts("right"), "{b} {t}");
            assert!(up(&h.grip).is_empty(), "{b} {t}");
            if t == "controller" {
                assert_eq!(up(&h.other), lifts("left"), "{b} {t}");
            }
            for (c, s) in &h.clips {
                clip(l, c);
                // it is on those feet, or there is only one such clip
                let twin = l.clips.iter().any(|x| x.name == format!("{c}-m"));
                assert!(c.ends_with("-m") || !twin, "{t}: {c} is never played");
                assert!(s.iter().all(|x| (0.0..=1.0).contains(x)));
            }
            // it is worn by nobody else, and it is there
            let shown = l
                .model
                .parts
                .iter()
                .zip(&d.hidden)
                .filter(|(_, off)| !**off);
            let held: Vec<&str> = shown
                .map(|(p, _)| p.name.split('/').next().unwrap_or(""))
                .filter(|n| n.starts_with("prop:"))
                .collect();
            assert!(!held.is_empty());
            assert!(held.iter().all(|n| *n == format!("prop:{t}")), "{held:?}");
        }
        assert_eq!(dress(l, b, "none").hold, None);
        assert_eq!(Dress::plain(&l.model).hold, None);
    }
}

#[test]
fn avatar_prop_hold_is_laid_over_a_pose() {
    let l = body("a");
    let q = |a: f32| Quat::from_rotation_z(a);
    let (arm, other, finger, bone) = (3, 4, 5, 6);
    let h = Hold {
        bone,
        arm: vec![(arm, q(1.0), q(1.4))],
        other: vec![(other, -q(1.0), -q(1.0))],
        grip: vec![(finger, q(0.5), q(0.5)), (100_000, q(1.0), q(1.0))],
        usual: [1.0, 1.0, 1.0, 0.0],
        ..Hold::default()
    };
    let rest = || {
        let mut p = Pose::rest(&l.model);
        for i in [arm, other, finger] {
            p.r[i] = Quat::IDENTITY;
        }
        p
    };
    let posed = |s: Share| {
        let mut p = rest();
        h.pose(&mut p, s);
        p
    };
    // nothing of it: the clip as it is, and the thing is put away
    let p = posed([0.0; 4]);
    assert_eq!(p.r, rest().r);
    assert!(p.s[bone].max_element() < 0.01 && p.s[bone].min_element() > 0.0);
    // all of it: whatever the clip did there is gone
    let p = posed([1.0, 1.0, 1.0, 0.0]);
    assert!(p.r[arm].abs_diff_eq(q(1.0), 1e-6));
    assert!(p.r[other].dot(q(1.0)).abs() > 0.999_999, "the short way");
    assert!(p.r[finger].abs_diff_eq(q(0.5), 1e-6));
    assert_eq!(p.s[bone], Vec3::ONE);
    // half: halfway, each of the three by itself
    let p = posed([0.5, 0.0, 0.0, 0.0]);
    assert!(p.r[arm].abs_diff_eq(q(0.5), 1e-6));
    assert_eq!((p.r[other], p.r[finger]), (Quat::IDENTITY, Quat::IDENTITY));
    let p = posed([0.0, 0.5, 0.0, 0.0]);
    assert!(p.r[other].dot(q(0.5)).abs() > 0.999_999);
    // raised, and half raised
    let p = posed([1.0, 1.0, 1.0, 1.0]);
    assert!(p.r[arm].abs_diff_eq(q(1.4), 1e-6));
    let p = posed([1.0, 1.0, 1.0, 0.5]);
    assert!(p.r[arm].abs_diff_eq(q(1.2), 1e-6));
    // and what no figure is left with
    let all = p.r.iter().all(|r| r.is_finite() && r.is_normalized());
    assert!(all);
    assert_eq!(h.of("anything"), [1.0, 1.0, 1.0, 0.0]);
    let m = mix([0.0, 1.0, 0.0, 0.0], [1.0, 1.0, 0.5, 1.0], 0.5);
    assert_eq!(m, [0.5, 1.0, 0.25, 0.5]);
}

/// With something in its hand it stands on the feet whose clips leave that hand alone, whichever
/// way of standing is chosen; without it as ever.
#[test]
fn avatar_prop_changes_the_feet() {
    for b in ["a", "b"] {
        let l = body(b);
        for idle in ["idle", "idle-2", "idle-3"] {
            let d = |prop: &str| {
                let look = look(b, &[(PROP, prop), (STAND, idle)]);
                Dress::new(&l.model, Some(&look), builtin::rows())
            };
            let name = |d: &Dress| l.clips[l.stand_of(d).expect("it stands")].name.clone();
            assert_eq!(name(&d("none")), idle);
            for t in THINGS {
                assert_eq!(name(&d(t)), format!("{idle}-m"));
            }
        }
        // what it is asked for is done with the other hand
        let (clips, stand) = l.clips_of(&dress(l, b, "mug"));
        let p = Plan::new(5, clips, stand, 0.0);
        for ask in ["wave", "thumb", "point", "ponder"] {
            let (c, _) = p.means(ask).expect("it can");
            assert_eq!(l.clips[c].name, format!("{ask}-m"));
        }
    }
}

/// The arm goes from one clip to the next as smoothly with a thing as without. A jump is one frame
/// in which the hand goes much further than in the one before and in the one after; the clips that
/// follow each other without a blend (sit down, sit, get up) are where one would be.
#[test]
fn avatar_prop_moves_smoothly() {
    let l = body("a");
    let hand = node(l, "rightHand");
    let (fps, each) = (60, 14);
    let asks = [
        "wave", "clap", "cheer", "walk", "sit", "bow", "dance", "point", "thumb", "ponder",
        "shrug", "stretch", "stumble", "look-up",
    ];
    // the largest jump, when, and in which clips
    let run = |prop: &str| {
        let d = dress(l, "a", prop);
        let (clips, stand) = l.clips_of(&d);
        let mut plan = Plan::new(11, clips, stand, 0.0);
        let mut live = Live::new(l, &d);
        let (mut at, mut on) = (vec![], vec![]);
        for k in 0..fps * each * asks.len() {
            let t = k as f64 / fps as f64;
            if k % (fps * each) == 60 {
                plan.play(asks[k / (fps * each)], t);
            }
            let layers = plan.layers(t);
            on.push(layers.last().map_or("", |y| l.clips[y.clip].name.as_str()));
            live.play(l, &d, View::Body, &play(layers, 0.0, t));
            at.push(live.rig.world[hand].w_axis.truncate());
        }
        for c in ["sit", "walk", "clap", "wave"] {
            assert!(on.iter().any(|x| x.trim_end_matches("-m") == c), "no {c}");
        }
        let way: Vec<f32> = at.windows(2).map(|x| x[0].distance(x[1])).collect();
        let jump = way.windows(3).map(|w| w[1] - w[0].max(w[2]));
        let (k, far) = jump
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .expect("frames");
        (far, k / fps, on[k + 1], on[k + 2])
    };
    let free = run("none");
    for t in THINGS {
        let with = run(t);
        println!("{t}: {with:?}, without {free:?}");
        assert!(with.0 < free.0.max(0.01), "{t}: {with:?} {free:?}");
    }
}

/// The still picture (the CPU's way) and what moves (the card gets the same bones) put a thing at
/// the same place; it is gone in the clip that puts it away.
#[test]
fn avatar_prop_is_the_same_everywhere() {
    for b in ["a", "b"] {
        let l = body(b);
        let bone = node(l, "prop");
        for t in THINGS {
            let d = dress(l, b, t);
            let mut live = Live::new(l, &d);
            for name in ["idle-m", "walk", "sit", "wave-m", "clap-m", "bow-m"] {
                let c = clip(l, name);
                let at = l.clips[c].len * 0.4;
                let one = Layer {
                    clip: c,
                    at,
                    weight: 1.0,
                };
                live.play(l, &d, View::Body, &play(vec![one], 0.0, 0.0));
                let p = l.moment(&d, Some(c), at);
                // a bone against the one it hangs on: what the card gets, and what the still has
                let mut held = vec![bone];
                held.extend(d.hold.as_ref().expect("held").arm.iter().map(|x| x.0));
                for i in held {
                    let w = &live.rig.world;
                    let is = w[l.model.nodes[i].parent].inverse() * w[i];
                    let want = Mat4::from_scale_rotation_translation(p.s[i], p.r[i], p.t[i]);
                    let bone = &l.model.nodes[i].name;
                    assert!(is.abs_diff_eq(want, 1e-4), "{b} {t} {name}: {bone}");
                }
                let there = p.s[bone].x > 0.5;
                assert_eq!(there, name != "clap-m", "{b} {t} {name}");
            }
        }
    }
}

/// A figure that comes to rest ends in the pose of its still, with all of its hold, whatever it did
/// before: a picture takes the place of the other without a step.
#[test]
fn avatar_prop_rests_in_its_still() {
    for b in ["a", "b"] {
        let l = body(b);
        for prop in ["none", "controller", "mug", "plush"] {
            for idle in ["idle", "idle-2", "idle-3"] {
                let look = look(b, &[(PROP, prop), (STAND, idle)]);
                let mut d = Dress::new(&l.model, Some(&look), builtin::rows());
                d.phase = 1.3;
                let want = l.stand_pose(&d);
                // what swings hangs as it likes
                let mut live = Live::new_in(l, &d, false);
                for (clip, c) in l.clips.iter().enumerate() {
                    let at = c.len * 0.37;
                    let one = Layer {
                        clip,
                        at,
                        weight: 1.0,
                    };
                    live.play(l, &d, View::Body, &play(vec![one], 1.0, 0.0));
                    let w = &live.rig.world;
                    for (i, n) in l.model.nodes.iter().enumerate() {
                        // the head has a size of its own in the palette
                        if n.parent == NONE || i == live.rig.head_node() {
                            continue;
                        }
                        let is = w[n.parent].inverse() * w[i];
                        let is_at =
                            Mat4::from_scale_rotation_translation(want.s[i], want.r[i], want.t[i]);
                        assert!(
                            is.abs_diff_eq(is_at, 1e-3),
                            "{b} {prop} {idle} after {}: {}",
                            c.name,
                            n.name
                        );
                    }
                }
            }
        }
    }
}

/// Lifted, let go and landed (the line-up does it with the figure that is chosen): the thing stays
/// in its hold and upright, whichever way the figure floats, and it goes there without a jump.
#[test]
fn avatar_prop_stays_upright_in_the_air() {
    let fps = 60.0;
    for b in ["a", "b"] {
        let l = body(b);
        let (bone, chest) = (node(l, "prop"), l.model.human["chest"]);
        let hand = node(l, "rightHand");
        for t in THINGS {
            let d = dress(l, b, t);
            let c = l.stand_of(&d).expect("it stands");
            let mut kinds = [false; 4];
            for seed in 0..12 {
                let mut live = Live::new(l, &d);
                let mut air = Aloft::new(0.5, seed);
                let (mut turns, mut hands) = (vec![], vec![]);
                let (mut kind, mut high) = (0, 0.0f32);
                for k in 0..(5.5 * fps) as usize {
                    let now = k as f64 / fps;
                    let mut p = play(
                        vec![Layer {
                            clip: c,
                            at: now as f32 % l.clips[c].len,
                            weight: 1.0,
                        }],
                        0.0,
                        now,
                    );
                    if now >= 0.5 {
                        if now < 3.0 {
                            air.again(now);
                        } else {
                            air.land(now);
                        }
                        if (now - 1.5).abs() < 1e-6 {
                            air.knock(now, 1.0);
                        }
                        let h = air.held(now, 1.0 / fps);
                        (kind, high) = (h.kind, high.max(h.k));
                        p.held = Some(h);
                    }
                    live.play(l, &d, View::Body, &p);
                    let w = &live.rig.world;
                    let of = |i: usize| w[i].to_scale_rotation_translation().1;
                    turns.push((of(chest).inverse() * of(bone), of(bone)));
                    let from_chest = w[chest].inverse() * w[hand].w_axis;
                    hands.push(from_chest.truncate());
                }
                assert!(high > 0.99, "it was in the air");
                kinds[kind as usize] = true;
                let first = turns[0];
                let far = |q: Quat, a: Quat| q.angle_between(a).to_degrees();
                let most = turns.iter().map(|q| far(q.0, first.0)).fold(0.0, f32::max);
                let tilt = |q: Quat| ((q * first.1.inverse()) * Vec3::Y).angle_between(Vec3::Y);
                let tips = turns
                    .iter()
                    .map(|q| tilt(q.1).to_degrees())
                    .fold(0.0, f32::max);
                let slip = hands
                    .iter()
                    .map(|h| h.distance(hands[0]))
                    .fold(0.0, f32::max);
                let step = turns
                    .windows(2)
                    .map(|q| far(q[0].1, q[1].1))
                    .fold(0.0, f32::max);
                let is = format!(
                    "{b} {t} kind {kind}: against the chest {most:.1}°, from upright {tips:.1}°, hand {slip:.3} m, a frame {step:.1}°"
                );
                // the chest takes it along, 22° at most when it lands in its knees
                assert!(most < 3.0 && tips < 25.0, "{is}");
                assert!(slip < 0.01 && step < 5.0, "{is}");
            }
            assert_eq!(kinds, [true; 4], "every way to float");
        }
    }
}

/// Files of other people may say anything about a hold: what is no turn is left out, a share stays
/// between nothing and all, and a bone that is not there moves nothing.
#[test]
fn avatar_prop_hold_of_a_strange_file() {
    let data = builtin::file("a");
    let n = u32::from_le_bytes(data[12..16].try_into().expect("four")) as usize;
    let (text, bin) = (&data[20..20 + n], &data[20 + n + 8..]);
    let whole: Value = serde_json::from_slice(text).expect("json");
    let read = |hold: Value| {
        let mut j = whole.clone();
        j["extensions"]["LCO_avatar"]["parts"]["prop:mug"]["hold"] = hold;
        let file = glb::raw(&serde_json::to_vec(&j).expect("json"), Some(bin));
        // the same reader as for a file of the user's; only the number of triangles is ours
        let m = import::read_builtin(&file, &Stop::new()).expect("it is read all the same");
        let d = Dress::new(&m, Some(&look("a", &[(PROP, "mug")])), builtin::rows());
        let mut p = Pose::rest(&m);
        if let Some(h) = &d.hold {
            h.pose(&mut p, h.of("idle-m"));
        }
        assert!(p.r.iter().all(|r| r.is_finite() && r.is_normalized()));
        assert!(p.s.iter().all(|s| s.is_finite() && s.min_element() > 0.0));
        d.hold
    };
    assert!(read(Value::Null).is_none());
    assert!(read(json!("a mug")).is_none());
    assert!(read(json!({ "bone": -1 })).is_none());
    let h = read(json!({
        "bone": 4_000_000_000u32,
        "arm": [[3, 0, 0, 0, 0], [3, 1e300, 0, 0, 1], [3], "x", [4_000_000_000u32, 0, 0, 0, 1], [3, 0, 0, 0, 9, 0, 0, 0, 0]],
        "other": { "a": 1 },
        "grip": vec![json!([3, 0, 0, 0, 1]); 100_000],
        "feet": 5,
        "usual": [1e300, -5, "x"],
        "clips": { "idle-m": [-1, 2, 0.5, 7] }
    }));
    let h = h.expect("what is left of it");
    assert_eq!(h.arm.len(), 2, "two are turns: {:?}", h.arm);
    assert!(h.arm.iter().all(|(_, q, high)| q == high));
    assert!(h.other.is_empty() && h.grip.len() < 10_000);
    assert_eq!(h.of("idle-m"), [0.0, 1.0, 0.5, 1.0]);
    assert_eq!(h.of("walk"), [1.0, 0.0, 1.0, 0.0]);
}
