//! The long scarves as they are SEEN: with the springs stepped, settled and in clips, over every top that the form
//! offers, on both bodies. `figure/check.py` judges the files' own rest pose; there a scarf's end can lie on a top that it
//! sinks into as soon as it hangs. Here the skinned figure is judged: does anything come out through the scarf's end or
//! the cape. A new top is taken in by itself, as the tops come from the rows.
mod common;
use glam::Vec3;
use lco_avatar::choices::Look;
use lco_avatar::figure::Dress;
use lco_avatar::host::Play;
use lco_avatar::live::Live;
use lco_avatar::loaded::Loaded;
use lco_avatar::look::View;
use lco_avatar::plan::Layer;
use lco_avatar::pose::{Skinned, skin_cpu};
use lco_avatar::{builtin, face};
use std::collections::HashMap;

const DT: f64 = 1.0 / 60.0;
/// seconds of standing before a clip begins, in which the chains come to rest
const LEAD: f64 = 1.0;
/// every so many steps the skin is judged (12 pictures a second)
const EACH: usize = 5;
/// how far out of the cloth something is looked for, and how far out counts as through it, in metres
const NEAR: f32 = 0.035;
const THROUGH: f32 = 0.0015;
/// tops with something that lies over a cape by design, above this height: a hood, or one that is up
const HOODS: [&str; 3] = ["hoodie", "hood", "blockhoodie"];
const HOOD_FROM: f32 = 1.0;

/// An arm is judged by eye, not here: it swings past the cloth's edge, and in front of it.
fn arm(bone: &str) -> bool {
    [
        "Arm", "Elbow", "Hand", "Shoulder", "Thumb", "Index", "Middle", "Ring", "Little",
    ]
    .iter()
    .any(|a| bone.contains(a))
}

/// (clip, seconds of it, where in it to begin, the whole figure's turn in degrees)
type Part = (&'static str, f64, f64, f32);
/// what is played: a name and clips one after the other
type Case = (&'static str, &'static [Part]);

/// what the end of a striped scarf is judged in
const SCARF: [Case; 6] = [
    ("settled", &[]),
    ("walk", &[("walk", 1.6, 0.0, 0.0)]),
    ("cheer", &[("cheer", 2.9, 0.0, 0.0)]),
    ("arrive", &[("arrive", 1.2, 0.0, 0.0)]),
    ("bow", &[("bow", 3.0, 0.0, 0.0)]),
    ("stumble", &[("stumble", 2.6, 0.0, 0.0)]),
];
/// and a cape. A figure that leaves turns on its heel, and runs on with the whole of it turned, as the planner has it.
const CAPE: [Case; 7] = [
    ("settled", &[]),
    ("walk", &[("walk", 1.6, 0.0, 0.0)]),
    ("run", &[("run", 1.4, 0.0, 0.0)]),
    ("arrive", &[("arrive", 1.2, 0.0, 0.0)]),
    ("bow", &[("bow", 3.0, 0.0, 0.0)]),
    (
        "leave",
        &[("leave", 0.36, 0.0, 0.0), ("run", 1.0, 0.0667, 90.0)],
    ),
    (
        "sit-down",
        &[("sit-down", 0.8, 0.0, 0.0), ("sit", 0.8, 0.0, 0.0)],
    ),
];

/// The nearest point of a triangle, and whether it lies inside (not on a side or a corner).
fn near(p: Vec3, [a, b, c]: [Vec3; 3]) -> (Vec3, bool) {
    let (ab, ac) = (b - a, c - a);
    let (d1, d2) = (ab.dot(p - a), ac.dot(p - a));
    if d1 <= 0.0 && d2 <= 0.0 {
        return (a, false);
    }
    let (d3, d4) = (ab.dot(p - b), ac.dot(p - b));
    if d3 >= 0.0 && d4 <= d3 {
        return (b, false);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return (a + ab * (d1 / (d1 - d3)), false);
    }
    let (d5, d6) = (ab.dot(p - c), ac.dot(p - c));
    if d6 >= 0.0 && d5 <= d6 {
        return (c, false);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return (a + ac * (d2 / (d2 - d6)), false);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 >= d3 && d5 >= d6 {
        return (b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6))), false);
    }
    let k = 1.0 / (va + vb + vc);
    (a + ab * (vb * k) + ac * (vc * k), true)
}

type Cell = (i32, i32, i32);
fn cell(p: Vec3) -> Cell {
    let c = (p / 0.04).floor();
    (c.x as i32, c.y as i32, c.z as i32)
}

/// The outer side of a garment: its triangles (part, corners) and their edges with the length they have at rest.
struct Cloth {
    tris: Vec<(usize, [usize; 3])>,
    edges: Vec<(usize, usize, usize, f32)>,
}

impl Cloth {
    /// `item` with all of its zones ("scarf:cape" and "scarf:cape/shoulders"), as far as the outfit shows them
    fn of(l: &Loaded, d: &Dress, item: &str) -> Cloth {
        let (mut tris, mut edges) = (vec![], vec![]);
        let parts = &l.model.parts;
        let of = (0..parts.len())
            .filter(|&k| parts[k].name.split('/').next() == Some(item) && !d.hidden[k]);
        for k in of {
            let p = &parts[k];
            // the first part of a zone is its first colour: a cape's outer side, a poncho's cloth
            let first = parts.iter().position(|q| q.name == p.name) == Some(k);
            for t in p.idx.chunks(3) {
                let t = [t[0] as usize, t[1] as usize, t[2] as usize];
                let q = t.map(|i| Vec3::from(p.verts[i].pos));
                let n = (q[1] - q[0]).cross(q[2] - q[0]).normalize_or_zero();
                let c = (q[0] + q[1] + q[2]) / 3.0;
                let on = match item {
                    // the cape's first part is its outer colour: what looks back, below the shoulders
                    "scarf:cape" => first && c.y < 1.09 && n.z < -0.25 && c.z < -0.06,
                    "top:poncho" => first && c.y < 1.09 && n.z < -0.25 && c.z < -0.06,
                    // the end that hangs from the loop
                    _ => c.y < 1.045 && n.z > 0.5 && c.x < 0.12,
                };
                if !on {
                    continue;
                }
                tris.push((k, t));
                for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                    let r = (q[i] - q[j]).length();
                    if r > 0.012 {
                        edges.push((k, t[i], t[j], r));
                    }
                }
            }
        }
        assert!(
            tris.len() > 100,
            "{item}: {} triangles look out",
            tris.len()
        );
        Cloth { tris, edges }
    }
}

/// What was seen over a case: the most places through the cloth in one picture, how deep, where; the most an edge is drawn out.
#[derive(Default)]
struct Seen {
    places: usize,
    deep: f32,
    who: String,
    at: f64,
    stretch: f32,
}

/// Plays a case and looks at what `counts` (part, where it is at rest, the bone that holds it most).
fn play(
    l: &Loaded,
    d: &Dress,
    cloth: &Cloth,
    parts: &[Part],
    counts: &dyn Fn(&str, Vec3, &str) -> bool,
) -> Seen {
    let m = &l.model;
    let chain: Vec<(usize, Part)> = parts
        .iter()
        .map(|p| {
            (
                l.clips
                    .iter()
                    .position(|c| c.name == p.0)
                    .unwrap_or_else(|| panic!("no clip {}", p.0)),
                *p,
            )
        })
        .collect();
    let secs: f64 = chain.iter().map(|c| c.1.1).sum();
    let mut live = Live::new(l, d);
    let (stand, mut sk, mut seen) = (l.stand_of(d), Skinned::new(), Seen::default());
    for k in 0..=((LEAD + secs) / DT) as usize {
        let t = k as f64 * DT;
        let (mut layers, mut turn) = (vec![], 0.0);
        if let Some(clip) = stand {
            layers.push(Layer {
                clip,
                at: t as f32 % l.clips[clip].len,
                weight: 1.0,
            });
        }
        let mut at = t - LEAD;
        for (i, &(clip, (_, secs, from, own))) in chain.iter().enumerate() {
            if at < 0.0 {
                break;
            }
            if at < secs - 1e-6 || i + 1 == chain.len() {
                let w = if i == 0 {
                    (at / 0.3).min(1.0) as f32
                } else {
                    1.0
                };
                let (w, len) = (w * w * (3.0 - 2.0 * w), l.clips[clip].len);
                let now = (at + from) as f32;
                let now = if from > 0.0 || secs > len as f64 + 1e-4 {
                    now % len
                } else {
                    now.min(len)
                };
                layers.push(Layer {
                    clip,
                    at: now,
                    weight: w,
                });
                turn = own * w;
                break;
            }
            at -= secs;
        }
        let p = Play {
            layers,
            breath: 0.0,
            look: (0.0, 0.0),
            eyes: (0.0, 0.0),
            blink: 0.0,
            face: &[],
            turn,
            own: 1.0,
            floor: 0.0,
            rest: 0.0,
            time: t,
            held: None,
        };
        live.play(l, d, View::parse("body"), &p);
        if t < LEAD - 0.1 || k % EACH != 0 {
            continue;
        }
        skin_cpu(
            m,
            &live.rig.pal,
            &face::shape(m, &live.face),
            &d.hidden,
            &mut sk,
        );
        let mut grid: HashMap<Cell, Vec<usize>> = HashMap::new();
        let mut now = Vec::with_capacity(cloth.tris.len());
        for (n, &(k, t)) in cloth.tris.iter().enumerate() {
            let q = t.map(|i| sk[k][i].0);
            let lo = cell(q[0].min(q[1]).min(q[2]) - NEAR);
            let hi = cell(q[0].max(q[1]).max(q[2]) + NEAR);
            for x in lo.0..=hi.0 {
                for y in lo.1..=hi.1 {
                    for z in lo.2..=hi.2 {
                        grid.entry((x, y, z)).or_default().push(n);
                    }
                }
            }
            now.push(q);
        }
        let mut places = 0;
        for (k, part) in m.parts.iter().enumerate() {
            if d.hidden[k] {
                continue;
            }
            for (v, s) in part.verts.iter().zip(&sk[k]) {
                let Some(list) = grid.get(&cell(s.0)) else {
                    continue;
                };
                let (mut best, mut out, mut inside) = (NEAR, 0.0, false);
                for &n in list {
                    let q = now[n];
                    let (c, on) = near(s.0, q);
                    let far = (s.0 - c).length();
                    if far < best {
                        best = far;
                        out = (s.0 - c).dot((q[1] - q[0]).cross(q[2] - q[0]).normalize_or_zero());
                        inside = on;
                    }
                }
                if !inside || out <= THROUGH {
                    continue;
                }
                let most = (0..4).max_by_key(|&a| v.weight[a]).unwrap_or(0);
                let bone = m.nodes[m.palette[v.joint[most] as usize].0].name.as_str();
                if !counts(&part.name, Vec3::from(v.pos), bone) {
                    continue;
                }
                places += 1;
                if out > seen.deep {
                    seen.deep = out;
                    seen.who = format!("{} at the {bone}", part.name);
                }
            }
        }
        if places > seen.places {
            seen.places = places;
            seen.at = t - LEAD;
        }
        for &(k, i, j, r) in &cloth.edges {
            seen.stretch = seen.stretch.max((sk[k][i].0 - sk[k][j].0).length() / r);
        }
    }
    seen
}

/// every top of the form
fn tops() -> Vec<String> {
    let r = builtin::rows().row("top").expect("the tops' row");
    r.choices.iter().map(|c| c.id.clone()).collect()
}

fn wears(set: &[(&str, &str)]) -> Look {
    let rows = builtin::rows();
    set.iter().fold(rows.usual(), |l, (k, v)| {
        rows.with(&l, k, v).unwrap_or_else(|| panic!("no {k} {v}"))
    })
}

/// Whether the outfit hides this zone of its scarf ("ends", "shoulders"), as a top does that goes over it.
fn hides(l: &Loaded, d: &Dress, zone: &str) -> bool {
    let mut all = (0..l.model.parts.len()).filter(|&k| {
        let n = &l.model.parts[k].name;
        n.starts_with("scarf:") && n.ends_with(&format!("/{zone}"))
    });
    all.all(|k| d.hidden[k])
}

/// one body each on a thread of its own
fn both(f: impl Fn(&'static str) + Sync) {
    std::thread::scope(|s| {
        for b in ["a", "b"] {
            let f = &f;
            s.spawn(move || f(b));
        }
    });
}

/// The end of a striped scarf lies on the top, whichever it is: no place of a top comes out through it, settled or in a clip.
/// (A thigh that comes up in a run or a seat, or a forearm that sweeps by in an arrival, may touch it for a picture or two;
/// that is not the top it lies on. The same with a coat's cloth on that thigh: one corner in a cheer and in a stumble.)
#[test]
fn avatar_sprung_a_striped_scarf_lies_on_every_top() {
    both(|body| {
        let l = common::body(body);
        let mut bad = Vec::new();
        for top in tops() {
            let d = Dress::new(
                &l.model,
                Some(&wears(&[
                    ("body", body),
                    ("top", &top),
                    ("scarf", "stripes"),
                ])),
                builtin::rows(),
            );
            // a poncho goes over the scarf's ends, which are not drawn then
            if hides(l, &d, "ends") {
                assert_eq!(top, "poncho", "{top} hides the ends of a striped scarf");
                continue;
            }
            let cloth = Cloth::of(l, &d, "scarf:stripes");
            for (name, parts) in SCARF {
                // (what a coat has below the belt goes with the thighs)
                let s = play(l, &d, &cloth, parts, &|p, _, bone| {
                    p.starts_with("top:") && !arm(bone) && !bone.ends_with("UpperLeg")
                });
                println!(
                    "{body} {top} {name}: {} places, {:.1} mm {}, drawn out {:.2}",
                    s.places,
                    s.deep * 1e3,
                    s.who,
                    s.stretch
                );
                if s.places > 0 {
                    bad.push(format!(
                        "{body}, {top}, {name}: {} places of the top come through the scarf's end at {:.2} s, {:.1} mm ({})",
                        s.places,
                        s.at,
                        s.deep * 1e3,
                        s.who
                    ));
                }
                if s.stretch >= 2.0 {
                    bad.push(format!(
                        "{body}, {top}, {name}: the scarf's end is drawn out {:.2} times",
                        s.stretch
                    ));
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    });
}

/// Nothing comes through a cape but an arm that swings back past its edge, and it is not torn along its folds: over every top,
/// over the satchel, the skirts and every costume, whose choices move the shapes that the cape lies on.
#[test]
fn avatar_sprung_a_cape_is_not_pierced() {
    both(|body| {
        let l = common::body(body);
        let mut bad = Vec::new();
        let mut looks: Vec<(String, Vec<(&str, &str)>)> =
            tops().into_iter().map(|t| (t, vec![])).collect();
        for more in [
            vec![("bag", "satchel")],
            vec![("bottom", "skirt")],
            vec![("bottom", "skirt"), ("bag", "satchel")],
        ] {
            looks.push(("tee".into(), more));
        }
        looks.push(("tee".into(), vec![("bottom", "longskirt")]));
        let suits = builtin::rows().row("outfit").expect("the costumes' row");
        for c in suits.choices.iter().filter(|c| c.id != "none") {
            looks.push(("tee".into(), vec![("outfit", c.id.as_str())]));
        }
        for (top, more) in &looks {
            let mut set = vec![("body", body), ("top", top.as_str()), ("scarf", "cape")];
            set.extend(more);
            let d = Dress::new(&l.model, Some(&wears(&set)), builtin::rows());
            // a poncho goes over the cape's shoulders, and the cape comes out under its hem: there the question is
            // whether the cape comes out through the poncho
            let over = hides(l, &d, "shoulders");
            assert_eq!(over, top == "poncho", "{top} hides the shoulders of a cape");
            let cloth = Cloth::of(l, &d, if over { "top:poncho" } else { "scarf:cape" });
            let hood = HOODS.contains(&top.as_str());
            for (name, parts) in CAPE {
                let s = play(l, &d, &cloth, parts, &|p, rest, bone| {
                    if over {
                        return p.starts_with("scarf:");
                    }
                    !(p.starts_with("scarf:") || p.starts_with("hair") || arm(bone))
                        && !(hood && p.starts_with("top:") && rest.y > HOOD_FROM)
                });
                println!(
                    "{body} {top} {more:?} {name}: {} places, {:.1} mm {}, drawn out {:.2}",
                    s.places,
                    s.deep * 1e3,
                    s.who,
                    s.stretch
                );
                // settled: nothing at all. In a clip a hem's corner or a heel may touch the cloth's edge for a few pictures:
                // 21 places at most, with the puffer in an arrival (it was 452 when a boot and a trouser leg went through it in a run)
                let most = if parts.is_empty() { 0 } else { 24 };
                if s.places > most {
                    bad.push(format!(
                        "{body}, {top} {more:?}, {name}: {} places come through the cape at {:.2} s, {:.1} mm ({})",
                        s.places,
                        s.at,
                        s.deep * 1e3,
                        s.who
                    ));
                }
                // chains that go apart draw the cloth between them out, until its lining shows (it was 3.1 to 3.8). A seat on the
                // floor spreads it, which does not tear it. (A poncho is made with the arms held out: they draw it out as they please.)
                let far = if name == "sit-down" { 7.0 } else { 3.0 };
                if !over && s.stretch >= far {
                    bad.push(format!(
                        "{body}, {top} {more:?}, {name}: the cape is drawn out {:.2} times",
                        s.stretch
                    ));
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    });
}
