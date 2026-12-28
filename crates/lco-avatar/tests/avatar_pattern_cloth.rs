//! Which cloth of the clothes takes a pattern (cloth.rs): never a hem, a cuff, a waistband or a collar, never a stray
//! triangle of one, on both sides the same; and that a user's file is not looked at for it.
mod common;

use common::glb::Glb;
use glam::{Vec2, Vec3};
use lco_avatar::model::{Model, Part};
use lco_avatar::refused::{Refused, Stop};
use lco_avatar::{builtin, cloth, import};
use serde_json::json;
use std::collections::HashMap;

/// a vertex' byte above this takes the pattern (the CPU's and the card's own compare)
const HALF: f32 = 127.5;
/// ahead of the figure, behind it, and to its left
const FRONT: Vec3 = Vec3::Z;
const BACK: Vec3 = Vec3::NEG_Z;

fn pos(p: &Part, t: &[u32; 3]) -> [Vec3; 3] {
    t.map(|v| p.verts[v as usize].pos.into())
}
fn byte(p: &Part, t: &[u32; 3]) -> [f32; 3] {
    t.map(|v| p.verts[v as usize].col[1] as f32)
}

/// What one sees of a garment who looks at `at` from the side `from`: the slot of the cloth there, and whether it takes the
/// pattern. None: nothing is there.
fn seen<'a>(m: &'a Model, garment: &str, at: Vec3, from: Vec3) -> Option<(&'a str, bool)> {
    let mut best: Option<(f32, &str, bool)> = None;
    for p in m.parts.iter().filter(|p| p.name == garment) {
        for t in p.idx.as_chunks::<3>().0 {
            let [a, b, c] = pos(p, t);
            let (u, v) = (b - a, c - a);
            let n = u.cross(v);
            let d = n.dot(from);
            // (the back of a triangle isn't drawn, unless its material says so)
            if d.abs() < 1e-9 || d < 0.0 && !m.mats[p.mat].double {
                continue;
            }
            // `at` + from · far lies in the triangle's plane
            let far = n.dot(a - at) / d;
            let q = at + from * far - a;
            let s = n.length_squared();
            let (y, z) = (q.cross(v).dot(n) / s, u.cross(q).dot(n) / s);
            if y < 0.0 || z < 0.0 || y + z > 1.0 || best.is_some_and(|x| x.0 >= far) {
                continue;
            }
            let g = byte(p, t);
            let on = g[0] * (1.0 - y - z) + g[1] * y + g[2] * z > HALF;
            best = Some((far, m.mats[p.mat].slot.as_str(), on));
        }
    }
    best.map(|x| (x.1, x.2))
}

/// the cloth of a garment that carries its patterns
fn main_cloth<'a>(m: &'a Model, garment: &str) -> &'a Part {
    let main = |p: &&Part| p.name == garment && ["top", "bottom"].contains(&&*m.mats[p.mat].slot);
    let mut of = m.parts.iter().filter(main);
    let p = of.next().unwrap_or_else(|| panic!("{garment}"));
    assert!(of.next().is_none(), "{garment}: one part");
    p
}

/// The ribs, cuffs, hems and waistbands of a garment are cloth of their own: rings without the pattern.
#[test]
fn avatar_pattern_leaves_the_ribs() {
    // how much of the main cloth is ribs, at least and at most (of the last seven the ribs are in the second colour)
    let share = [
        ("top:tee", 0.2, 0.3),
        ("top:hoodie", 0.14, 0.22),
        ("top:shirt", 0.27, 0.38),
        ("top:puffer", 0.18, 0.27),
        // (long trousers come in two parts, cut under the hem of a trench coat, which hides the upper one)
        ("bottom:jeans", 0.27, 0.38),
        // (nor is there cloth over 0.776, where every top covers it: of a waistband its lower half is left)
        ("bottom:jeans/upper", 0.06, 0.10),
        ("bottom:shorts", 0.3, 0.38),
        // (its short trousers end inside it: 562 triangles without ribs that nobody saw are out)
        ("bottom:skirt", 0.34, 0.43),
        ("bottom:cargo", 0.32, 0.42),
        // (and the calf of the two wide pairs is there twice: as it is, and slimmer for the trench coat)
        ("bottom:cargo/calf", 0.0, 0.0),
        ("bottom:cargo/calf-slim", 0.0, 0.0),
        ("bottom:cargo/upper", 0.0, 0.0),
        ("bottom:overalls", 0.0, 0.0),
        ("bottom:overalls/calf", 0.0, 0.0),
        ("bottom:overalls/calf-slim", 0.0, 0.0),
        ("bottom:overalls/upper", 0.10, 0.15),
        ("bottom:overalls/bib", 0.0, 0.0),
        ("bottom:overalls/bib-wide", 0.0, 0.0),
        ("bottom:overalls/bib-open", 0.0, 0.0),
        ("bottom:longskirt", 0.08, 0.13),
        ("top:vest", 0.14, 0.22),
        ("top:varsity", 0.41, 0.51),
        ("top:cardigan", 0.28, 0.39),
        ("top:hood", 0.09, 0.14),
        ("top:trench", 0.15, 0.22),
        ("top:tank", 0.0, 0.0),
        ("top:poncho", 0.0, 0.0),
        ("top:team", 0.0, 0.0),
        ("top:longsleeve", 0.0, 0.0),
        ("top:jacket", 0.0, 0.0),
        // (the star on its chest too)
        ("top:fan", 0.19, 0.29),
        // (its lower half, cuffs and waistband are in the second colour, which takes no pattern anywhere)
        ("top:blockhoodie", 0.0, 0.0),
        ("top:paneljacket", 0.19, 0.30),
        ("bottom:joggers", 0.0, 0.0),
        ("bottom:joggers/upper", 0.0, 0.0),
    ];
    // (garment, what, where, on both sides, from where it is seen). A waistband is left up to 0.776: the hem of every top
    // lies over the rest
    let ribs = [
        ("top:tee", "collar in front", [0.0, 1.142], false),
        ("top:tee", "collar behind", [0.0, 1.170], false),
        ("top:tee", "sleeve's hem", [0.272, 1.085], true),
        ("top:fan", "sleeve's hem", [0.272, 1.085], true),
        ("top:hoodie", "waistband", [0.0, 0.740], false),
        ("top:hoodie", "waistband", [0.10, 0.740], true),
        ("top:hoodie", "cuff", [0.572, 1.085], true),
        ("top:blockhoodie", "belly", [0.05, 0.80], true),
        ("top:blockhoodie", "cuff", [0.572, 1.085], true),
        ("top:shirt", "sleeve's hem", [0.345, 1.08], true),
        ("top:shirt", "buttons in front", [0.0, 0.90], false),
        ("bottom:jeans/upper", "waistband", [0.09, 0.766], true),
        // (it lies on the shoe: behind it is lower)
        ("bottom:jeans", "hem in front", [0.08, 0.062], true),
        ("bottom:jeans", "hem behind", [0.08, 0.030], true),
        ("bottom:shorts", "waistband", [0.09, 0.766], true),
        ("bottom:shorts", "hem", [0.08, 0.405], true),
        ("bottom:skirt", "waistband", [0.05, 0.766], true),
        ("bottom:skirt", "hem", [0.08, 0.460], true),
        ("bottom:joggers/upper", "waistband", [0.08, 0.766], true),
        ("bottom:joggers", "cuff", [0.08, 0.12], true),
        ("bottom:cargo", "hem in front", [0.08, 0.062], true),
        ("bottom:overalls/upper", "waistband", [0.09, 0.776], true),
        ("bottom:longskirt", "border", [0.05, 0.250], true),
    ];
    let cloth = [
        ("top:tee", "chest", [0.05, 0.90], true),
        ("top:tee", "sleeve", [0.215, 1.085], true),
        ("top:team", "belly", [0.05, 0.80], true),
        ("top:longsleeve", "belly", [0.05, 0.80], true),
        ("top:hoodie", "chest", [0.05, 1.02], true),
        ("top:hoodie", "sleeve", [0.40, 1.085], true),
        ("top:shirt", "chest", [0.05, 0.95], true),
        ("top:shirt", "sleeve", [0.25, 1.085], true),
        ("top:jacket", "chest", [0.07, 0.95], true),
        ("top:puffer", "chest", [0.07, 0.95], true),
        ("top:puffer", "sleeve", [0.40, 1.085], true),
        ("top:fan", "belly", [0.05, 0.80], true),
        ("top:blockhoodie", "chest", [0.05, 1.02], true),
        ("top:paneljacket", "chest", [0.07, 0.88], true),
        ("bottom:jeans/upper", "thigh", [0.08, 0.60], true),
        ("bottom:jeans", "shin", [0.08, 0.25], true),
        ("bottom:joggers/upper", "thigh", [0.08, 0.60], true),
        ("bottom:joggers", "shin", [0.08, 0.25], true),
        ("bottom:shorts", "thigh", [0.08, 0.60], true),
        ("bottom:skirt", "thigh", [0.08, 0.60], true),
        ("bottom:cargo/upper", "thigh", [0.08, 0.60], true),
        ("bottom:cargo/calf", "shin", [0.08, 0.25], true),
        ("bottom:overalls/upper", "thigh", [0.08, 0.60], true),
        ("bottom:overalls/calf", "shin", [0.08, 0.25], true),
        // (the same cloth, turned up)
        ("bottom:overalls", "turn-up in front", [0.08, 0.085], true),
        ("bottom:overalls/bib", "chest", [0.05, 0.90], true),
        ("bottom:overalls/bib-wide", "chest", [0.05, 0.90], true),
        ("bottom:longskirt", "thigh", [0.08, 0.60], true),
        ("bottom:longskirt", "shin", [0.08, 0.35], true),
    ];
    let mut wrong: Vec<String> = vec![];
    for which in ["a", "b"] {
        let m = &common::body(which).model;
        for (garment, lo, hi) in share {
            let p = main_cloth(m, garment);
            let tris = p.idx.as_chunks::<3>().0;
            let plain = tris.iter().filter(|t| byte(p, t) == [0.0; 3]).count();
            let is = plain as f32 / tris.len() as f32;
            if !(lo..=hi).contains(&is) {
                wrong.push(format!("{which} {garment}: {is} is plain"));
            }
        }
        for (places, on) in [(&ribs[..], false), (&cloth[..], true)] {
            for (garment, what, [x, y], both) in places {
                // (the arms of body b are shorter)
                let x = x - if which == "b" && *x > 0.2 { 0.018 } else { 0.0 };
                for x in if *both { vec![x, -x] } else { vec![x] } {
                    for from in [FRONT, BACK] {
                        if what.contains(if from == BACK { "front" } else { "behind" }) {
                            continue;
                        }
                        let q = Vec3::new(x, *y, 0.0);
                        let Some((slot, is)) = seen(m, garment, q, from) else {
                            wrong.push(format!("{which} {garment}: no {what} at {q}"));
                            continue;
                        };
                        // the second colour's cloth has no pattern, whatever its bytes say
                        let is = is && !slot.ends_with('2');
                        if is != on {
                            wrong.push(format!(
                                "{which} {garment}: {what} at {q} from {from}: {is}"
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The parts of a mesh that hang together (by corners in one place) among the triangles that `of` names.
fn islands(p: &Part, of: impl Fn(&[u32; 3]) -> bool) -> Vec<Vec<[u32; 3]>> {
    fn root(up: &mut [usize], mut i: usize) -> usize {
        while up[i] != i {
            up[i] = up[up[i]];
            i = up[i];
        }
        i
    }
    let tris = p.idx.as_chunks::<3>().0.iter().copied();
    let tris: Vec<[u32; 3]> = tris.filter(|t| of(t)).collect();
    let mut up: Vec<usize> = (0..tris.len()).collect();
    let mut first: HashMap<[u32; 3], usize> = HashMap::new();
    for (i, t) in tris.iter().enumerate() {
        for q in pos(p, t) {
            let j = *first.entry(q.to_array().map(f32::to_bits)).or_insert(i);
            let (a, b) = (root(&mut up, i), root(&mut up, j));
            up[a] = b;
        }
    }
    let mut all: HashMap<usize, Vec<[u32; 3]>> = HashMap::new();
    for (i, t) in tris.iter().enumerate() {
        let r = root(&mut up, i);
        all.entry(r).or_default().push(*t);
    }
    all.into_values().collect()
}

/// Points all over a triangle, each with the byte that a pixel there would have.
fn dots(p: &Part, t: &[u32; 3]) -> impl Iterator<Item = (Vec3, f32)> {
    let ([a, b, c], g) = (pos(p, t), byte(p, t));
    (0..45).map(move |i| {
        // (rows of 9, 8, 7 ... points)
        let row = (0..9).rev().find(|r| r * (r + 1) / 2 <= i).unwrap_or(0);
        let (y, z) = (
            (i - row * (row + 1) / 2) as f32 / 8.0,
            (8 - row) as f32 / 8.0,
        );
        let x = 1.0 - y - z;
        (a * x + b * y + c * z, g[0] * x + g[1] * y + g[2] * z)
    })
}

/// The hem of one leg of the shorts is that of the other, seen from in front, from behind and from the side: plain up to
/// the same edge, and above it the pattern begins.
#[test]
fn avatar_pattern_has_the_same_hem_on_both_legs() {
    const STEP: f32 = 0.002;
    let flip = |q: Vec3| q * Vec3::new(-1.0, 1.0, 1.0);
    for which in ["a", "b"] {
        let m = &common::body(which).model;
        let takes = |q: Vec3, from: Vec3| {
            seen(m, "bottom:shorts", q, from).map(|(slot, on)| on && slot == "bottom")
        };
        let (mut plain, mut on) = (0, 0);
        for from in [FRONT, BACK, Vec3::X] {
            for i in 0..=90 {
                let i = i as f32 * STEP;
                let side = from == Vec3::X;
                let q = if side {
                    Vec3::Z * (i - 0.09)
                } else {
                    Vec3::X * i
                };
                for y in 0..=50 {
                    let q = q.with_y(0.38 + y as f32 * STEP);
                    let is = takes(q, from);
                    match is {
                        Some(true) => on += 1,
                        Some(false) => plain += 1,
                        None => continue,
                    }
                    // (the meshes of the two differ by a hair)
                    let near = [0.0, 0.7, -0.7, 1.4, -1.4]
                        .map(|y| takes(flip(q) + Vec3::Y * y * STEP, flip(from)));
                    let same = near.contains(&is) || near == [None; 5];
                    assert!(same, "{which} at {q} from {from}: {is:?}");
                }
            }
        }
        assert!(plain > 1000 && on > 1000, "{which}: {plain} {on}");
    }
}

/// The box round some points, and in how many of 16 equal angles about its middle there are any, seen from above (a hem, a
/// waistband) or from the side (a cuff): the larger of both.
fn round(all: &[Vec3]) -> ([Vec3; 2], u32) {
    let lo = all.iter().fold(Vec3::MAX, |a, q| a.min(*q));
    let hi = all.iter().fold(Vec3::MIN, |a, q| a.max(*q));
    let (mid, half) = ((lo + hi) / 2.0, ((hi - lo) / 2.0).max(Vec3::splat(1e-6)));
    let angles = |of: fn(Vec3) -> Vec2| {
        let on = all.iter().fold(0u32, |on, q| {
            let turn = of((*q - mid) / half).to_angle() / std::f32::consts::TAU + 0.5;
            on | 1 << ((turn * 16.0) as u32).min(15)
        });
        on.count_ones()
    };
    let most = angles(|q| Vec2::new(q.x, q.z)).max(angles(|q| Vec2::new(q.y, q.z)));
    ([lo, hi], most)
}

/// What stays plain on the main cloth lies in whole rings (or in the mirror image of one, where the thinning of the mesh has
/// sewn a hem to the leg), and nowhere are there a few plain triangles in the middle of a leg.
#[test]
fn avatar_pattern_has_no_holes() {
    for which in ["a", "b"] {
        let m = &common::body(which).model;
        let mut rings: Vec<(&str, usize)> = vec![];
        for p in &m.parts {
            let slot = &m.mats[p.mat].slot;
            if slot != "top" && slot != "bottom" {
                continue;
            }
            let mut plain: Vec<Vec<Vec3>> = islands(p, |t| byte(p, t).iter().any(|g| *g < HALF))
                .iter()
                .map(|i| i.iter().flat_map(|t| dots(p, t)))
                .map(|i| i.filter(|x| x.1 < HALF).map(|x| x.0).collect())
                .collect();
            // (a trench coat's cloth is plain where its belt lies on it)
            let belt = |q: &Vec3| p.name == "top:trench" && (0.838..0.873).contains(&q.y);
            plain.retain(|i| !i.iter().all(belt));
            // (and so is the emblem in the middle of the fan T-shirt's chest)
            let emblem = |q: &Vec3| p.name == "top:fan" && q.x.abs() < 0.08 && q.z > 0.05;
            plain.retain(|i| !i.iter().all(emblem));
            // (and the stripe under the panel jacket's yoke, in front and behind)
            let stripe = |q: &Vec3| q.x.abs() < 0.12 && (0.915..1.018).contains(&q.y);
            if p.name == "top:paneljacket" {
                let n = plain.len();
                plain.retain(|i| !i.iter().all(stripe));
                assert_eq!(n - plain.len(), 2, "{which} {}: its stripes", p.name);
            }
            // whole ones: all the way round, and no scrap. The cardigan's band goes round the nape from one edge of the
            // opening to the other, so one direction of the sixteen may be free, as in `cloth::mark`
            let whole = |i: &&Vec<Vec3>| i.len() > 5000 && round(i).1 >= 15;
            let mut at: Vec<[Vec3; 2]> = plain.iter().filter(whole).map(|i| round(i).0).collect();
            if !at.is_empty() {
                rings.push((&p.name, at.len()));
            }
            let flip =
                |[lo, hi]: [Vec3; 2]| [Vec3::new(-hi.x, lo.y, lo.z), Vec3::new(-lo.x, hi.y, hi.z)];
            at.extend(at.clone().into_iter().map(flip));
            for q in plain.iter().flatten() {
                let within =
                    |b: &[Vec3; 2]| q.cmpge(b[0] - 0.003).all() && q.cmple(b[1] + 0.003).all();
                assert!(at.iter().any(within), "{which} {}: a hole at {q}", p.name);
            }
        }
        // hems, cuffs, waistbands and collars
        let all = [
            ("bottom:jeans", 2),
            ("bottom:jeans/upper", 1),
            ("bottom:shorts", 3),
            ("bottom:skirt", 2),
            ("bottom:cargo", 2),
            ("bottom:overalls/upper", 1),
            ("bottom:longskirt", 1),
            ("top:tee", 3),
            ("top:hoodie", 3),
            ("top:shirt", 4),
            ("top:puffer", 1),
            ("top:vest", 1),
            ("top:varsity", 5),
            ("top:cardigan", 4),
            ("top:hood", 3),
            ("top:trench", 3),
            ("top:fan", 2),
            ("top:paneljacket", 1),
        ];
        assert_eq!(rings, all, "{which}");
    }
}

/// Marking asks `Stop` all the time, whatever it is at, and gives up at once.
#[test]
fn avatar_pattern_marking_can_be_stopped() {
    // (marking what is marked gives the same)
    let mut m = import::read_builtin(builtin::file("b"), &Stop::new()).unwrap();
    let cuts = m.cuts.clone();
    let tris = |m: &Model| {
        let slot = |p: &&Part| ["top", "bottom"].contains(&&*m.mats[p.mat].slot);
        let main = m.parts.iter().filter(slot);
        main.map(|p| p.idx.len() / 3).sum::<usize>()
    };
    let tris = tris(&m);
    let mut again = |stop: &Stop| {
        m.cuts.clear();
        let got = cloth::mark(&mut m, stop);
        (got, m.cuts.clone())
    };
    // how often it asks
    let stop = Stop::after(100_000);
    assert_eq!(again(&stop), (Ok(()), cuts));
    let asks = 100_000 - stop.left();
    assert!(asks as usize > tris / 512 * 3, "{asks} times for {tris}");
    for n in (0..asks).step_by(asks as usize / 40) {
        let got = again(&Stop::after(n));
        assert_eq!(got, (Err(Refused::Stopped), vec![]), "after {n}");
    }
}

/// a file with the names of our clothes: `n` tiny rings of cloth on the left side, and as many loose triangles on the right,
/// where the rings of the other arm would be
fn many_rings(n: usize) -> Vec<u8> {
    let (mut at, mut idx) = (vec![], vec![]);
    let mut put = |x: f32, i: usize, of: &[[f32; 2]], tris: &[u32]| {
        // (scattered over 4 mm, and always the same)
        let (y, z) = (
            (i * 7919 % 4001) as f32 * 1e-6,
            (i * 104_729 % 4001) as f32 * 1e-6,
        );
        let first = at.len() as u32;
        at.extend(of.iter().map(|q| [x, 1.0 + y + q[0], z + q[1]]));
        idx.extend(tris.iter().map(|t| first + t));
    };
    for i in 0..n {
        let ring = [[0.0, 0.0], [0.001, 0.0], [0.0001, 0.0001], [0.0, 0.001]];
        put(0.01, i, &ring, &[0, 1, 2, 0, 2, 3]);
        put(
            -0.01,
            i,
            &[[0.0, 0.0], [0.001, 0.0], [0.0005, 0.001]],
            &[0, 1, 2],
        );
    }
    let mut g = Glb::one_box();
    let look = json!({ "slot": "top", "kind": "cloth", "ao": 1.0 });
    let mt = g.material(json!({ "name": "cloth", "extras": look }));
    let (at, idx) = (g.places(&at), g.whole(&idx));
    let mesh = g.mesh("cloth", at, Some(idx), Some(mt));
    g.node(json!({ "name": "cloth", "mesh": mesh }));
    g.extension("LCO_avatar", json!({}));
    g.bytes()
}

/// A user's file is never marked: one that is made to look like our clothes, with thousands of rings that would have to be
/// looked up on the other side, costs nothing and can be stopped. (Marking such a file took minutes once.)
#[test]
fn avatar_pattern_is_not_looked_for_in_a_users_file() {
    let file = many_rings(4000);
    let start = common::cpu();
    let m = import::read(&file, &Stop::new()).unwrap();
    let took = common::cpu() - start;
    assert!(took < 3.0, "{took} s");
    // (the names are taken, so it is this that keeps it from being marked)
    assert!(m.sets.is_some() && m.mats.iter().any(|x| x.slot == "top" && x.ao));
    assert!(m.cuts.is_empty());
    let got = import::read(&file, &Stop::after(3));
    assert!(matches!(got, Err(Refused::Stopped)));
}
