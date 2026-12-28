//! M3a whole-garment patterns: the rows `top-pattern` and `bottom-pattern`, and what is drawn for them. That the card and
//! the CPU draw the same is told by tests/avatar_shader.rs and tests/avatar_gpu.rs; which cloth takes a pattern by
//! tests/avatar_pattern_cloth.rs, what becomes of its colours by tests/avatar_pattern_colors.rs, and what a picture of it
//! looks like by tests/avatar_pattern_drawn.rs.
mod common;

use glam::{Vec2, Vec3};
use lco_avatar::builtin;
use lco_avatar::choices::{Look, PATTERN, Rows, TRIM};
use lco_avatar::face::Face;
use lco_avatar::figure::Dress;
use lco_avatar::look::{self, PART_FLOATS};
use lco_avatar::model::Model;
use lco_avatar::pattern::{self, KINDS};
use std::collections::BTreeSet;

const TOPS: [&str; 10] = [
    "tee",
    "team",
    "longsleeve",
    "hoodie",
    "shirt",
    "jacket",
    "puffer",
    "fan",
    "blockhoodie",
    "paneljacket",
];
const BOTTOMS: [&str; 4] = ["jeans", "joggers", "shorts", "skirt"];
/// a hair's breadth: the pixel of a very big picture
const DX: Vec3 = Vec3::new(1e-5, 0.0, 0.0);
const DY: Vec3 = Vec3::new(0.0, -1e-5, 0.0);

fn look(pairs: &[(&str, &str)]) -> Look {
    let mut l = builtin::rows().usual();
    for (k, v) in pairs {
        l.0.insert(k.to_string(), v.to_string());
    }
    l
}
fn wear(top: &str, bottom: &str, kind: &str) -> Look {
    look(&[
        ("top", top),
        ("top-color", "navy"),
        ("top-pattern", kind),
        ("bottom", bottom),
        ("bottom-color", "sand"),
        ("bottom-pattern", kind),
    ])
}
fn dress(m: &Model, l: &Look) -> Dress {
    Dress::new(m, Some(l), builtin::rows())
}
fn numbers(m: &Model, i: usize, d: &Dress) -> [f32; PART_FLOATS] {
    look::material(m, i, &Face::default(), d, None)
}
fn mat(m: &Model, name: &str) -> usize {
    m.mats.iter().position(|x| x.name == name).expect(name)
}
/// 0 where the first colour is, 1 where the second one is
fn share(u: &[f32; PART_FLOATS], q: Vec3) -> f32 {
    wide(u, q, DX, DY)
}
fn wide(u: &[f32; PART_FLOATS], q: Vec3, dx: Vec3, dy: Vec3) -> f32 {
    let (a, b) = (Vec3::new(u[0], u[1], u[2]), Vec3::from_slice(&u[28..31]));
    (pattern::paint(u, q, dx, dy) - a).dot(b - a) / (b - a).length_squared()
}
fn is_new(k: &str) -> bool {
    k.ends_with(PATTERN)
}

#[test]
fn avatar_pattern_rows() {
    let rows = builtin::rows();
    for k in ["top", "bottom"] {
        let at = |id: String| rows.rows.iter().position(|r| r.id == id).unwrap();
        let n = at(format!("{k}{PATTERN}"));
        assert_eq!(n, at(format!("{k}{TRIM}")) + 1, "after both colour rows");
        let r = &rows.rows[n];
        assert!(r.is_pattern() && !r.is_trim());
        assert_eq!(r.usual, 0);
        assert_eq!(r.choices[0].id, "plain");
        assert_eq!(r.choices[0].set, Default::default(), "plain sets nothing");
        let ids: Vec<&str> = r.choices[1..].iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, KINDS);
        let labels: Vec<&str> = r.choices.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(
            labels,
            ["Plain", "Stripes", "Hoops", "Checks", "Dots", "Camo"]
        );
        for c in &r.choices[1..] {
            assert_eq!(c.set.pattern.get(k), Some(&c.id));
        }
    }
    assert_eq!(rows.rows.iter().filter(|r| r.is_pattern()).count(), 2);
    // a pattern nobody knows is none, in the rows and in a saved look
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/rows.json");
    let text = std::fs::read_to_string(file).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let r = v["rows"].as_array_mut().unwrap();
    let r = r.iter_mut().find(|r| r["id"] == "top-pattern").unwrap();
    r["choices"][1]["pattern"]["top"] = "zebra".into();
    r["choices"][2]["pattern"]["top"] = 3.into();
    let own = Rows::parse(&v.to_string()).expect("still rows");
    let c = &own.row("top-pattern").unwrap().choices;
    assert!(c[1].set.pattern.is_empty() && c[2].set.pattern.is_empty());
    assert_eq!(c[3].set.pattern.len(), 1);
    let l = rows.clean(&look(&[
        ("top-pattern", "zebra"),
        ("bottom-pattern", "#ff0000"),
    ]));
    assert_eq!(rows.chosen(&l, "top-pattern").unwrap_or(0), 0);
    assert_eq!(rows.chosen(&l, "bottom-pattern").unwrap_or(0), 0);
    assert!(rows.worn(&l).pattern.is_empty());
}

/// Seven in ten are plain, and the guests that are made from seeds are who they were.
#[test]
fn avatar_pattern_random() {
    let new = builtin::rows();
    let mut old = new.clone();
    old.rows.retain(|r| !r.is_pattern());
    let mut plain = 0;
    let mut seen = BTreeSet::new();
    for seed in 0..2000u64 {
        for body in [None, Some("b")] {
            let a = new.random_as(seed, body);
            let mut rest = a.clone();
            rest.0.retain(|k, _| !is_new(k));
            assert_eq!(rest, old.random_as(seed, body), "seed {seed}");
            assert_eq!(new.clean(&a), a);
            assert_eq!(new.random_as(seed, body), a, "deterministic");
            for k in ["top-pattern", "bottom-pattern"] {
                plain += (a.0[k] == "plain") as u32;
                seen.insert((k, a.0[k].clone()));
            }
        }
    }
    let is = plain as f64 / 8000.0;
    assert!((0.67..0.73).contains(&is), "plain: {is}");
    assert_eq!(seen.len(), 12, "every one turns up: {seen:?}");
}

/// Without a pattern there is nothing to work out and nothing to say to the card.
#[test]
fn avatar_pattern_none_costs_nothing() {
    let mut looks: Vec<Look> = builtin::presets().iter().map(|p| p.look.clone()).collect();
    // (two of the ready-made ones wear a pattern)
    looks.retain(|l| l.0.iter().all(|(k, c)| !is_new(k) || c == "plain"));
    assert_eq!(looks.len(), builtin::presets().len() - 2);
    looks.push(look(&[]));
    looks.push(look(&[("top-pattern", "plain"), ("top-trim", "red")]));
    for l in looks {
        let m = &common::body(builtin::body(Some(&l))).model;
        let d = dress(m, &l);
        assert!(d.patterns.is_empty());
        for i in 0..m.mats.len() {
            assert_eq!(numbers(m, i, &d)[look::PATTERN..], [0.0; 20]);
        }
        let mut bare = l.clone();
        bare.0.retain(|k, _| !is_new(k));
        assert_eq!(dress(m, &bare).colors, d.colors);
    }
}

/// Only the main cloth of what is worn has a pattern, and an outline of one tone has none. (The stripe down the side of
/// the joggers is sewn on that cloth and has the same one; the longsleeve's sleeves and every cuff have none.)
#[test]
fn avatar_pattern_is_on_the_main_cloth_only() {
    for which in ["a", "b"] {
        let m = &common::body(which).model;
        for (k, top) in TOPS.iter().enumerate() {
            for (n, kind) in KINDS.iter().enumerate() {
                let d = dress(m, &wear(top, BOTTOMS[(k + n) % 4], kind));
                assert_eq!(d.patterns.len(), m.mats.len());
                for (i, mt) in m.mats.iter().enumerate() {
                    let stripe = mt.name == "bottom2.cloth" && BOTTOMS[(k + n) % 4] == "joggers";
                    let on = mt.name == "top.cloth" || mt.name == "bottom.cloth" || stripe;
                    let u = numbers(m, i, &d);
                    let want = if on { (n + 1) as f32 } else { 0.0 };
                    assert_eq!(u[look::PATTERN + 3], want, "{} {kind}", mt.name);
                    let flat = look::material(m, i, &Face::default(), &d, Some([0.1; 3]));
                    assert_eq!(flat[look::PATTERN..], [0.0; 20], "{}", mt.name);
                }
            }
        }
        // one of the two alone
        let m = &common::body(which).model;
        let d = dress(m, &look(&[("bottom", "jeans"), ("bottom-pattern", "dots")]));
        assert_eq!(numbers(m, mat(m, "top.cloth"), &d)[31], 0.0);
        assert_eq!(numbers(m, mat(m, "bottom.cloth"), &d)[31], 4.0);
    }
}

/// In front there is no seam, and the left half is the right half in a mirror (but for the camouflage). The hoodie has no
/// print; behind one the cloth is plain, and the tee's is on one side of the chest.
#[test]
fn avatar_pattern_has_no_seam_in_front() {
    let m = &common::body("a").model;
    for (slot, bottom) in [("top", "jeans"), ("bottom", "jeans"), ("bottom", "skirt")] {
        for kind in &KINDS[..4] {
            let d = dress(m, &wear("hoodie", bottom, kind));
            let u = numbers(m, mat(m, &format!("{slot}.cloth")), &d);
            let (lo, hi) = if slot == "top" {
                (0.80, 1.14)
            } else {
                (0.25, 0.80)
            };
            for i in 0..400 {
                let y = lo + (hi - lo) * i as f32 / 399.0;
                for x in [0.0004, 0.03, 0.09, 0.15, 0.22, 0.31] {
                    for z in [0.11, 0.02, -0.06, -0.11] {
                        let q = Vec3::new(x, y, z);
                        let (l, r) = (share(&u, q), share(&u, q * Vec3::new(-1.0, 1.0, 1.0)));
                        assert!((l - r).abs() < 0.02, "{kind} {bottom} {q}: {l} {r}");
                        assert!((-0.001..=1.001).contains(&l), "{l}");
                    }
                }
            }
        }
    }
}

/// Hoops run round a sleeve and round a leg, stripes run along them.
#[test]
fn avatar_pattern_goes_the_way_of_the_limb() {
    let m = &common::body("a").model;
    // how often the colour changes on a way of many small steps
    let turns = |u: &[f32; PART_FLOATS], way: &dyn Fn(f32) -> Vec3| {
        let on: Vec<bool> = (0..=2000)
            .map(|i| share(u, way(i as f32 / 2000.0)) > 0.5)
            .collect();
        on.windows(2).filter(|w| w[0] != w[1]).count()
    };
    let round = |t: f32, r: f32| Vec2::from_angle(t * std::f32::consts::TAU) * r;
    for side in [1.0, -1.0] {
        let of = |kind: &str, slot: &str| {
            let d = dress(m, &wear("hoodie", "jeans", kind));
            numbers(m, mat(m, &format!("{slot}.cloth")), &d)
        };
        let (s, h) = (of("stripes", "top"), of("hoops", "top"));
        let arm = Vec3::new(s[32], s[33], s[34]);
        let along = |t: f32| Vec3::new(side * (0.20 + 0.2 * t), arm.y + 0.03, arm.z + 0.02);
        let about = |t: f32| {
            let p = round(t, 0.045);
            Vec3::new(side * 0.26, arm.y + p.x, arm.z + p.y)
        };
        assert_eq!(turns(&s, &along), 0, "a stripe runs along the arm");
        assert_eq!(turns(&h, &about), 0, "a hoop runs round the arm");
        assert!(turns(&h, &along) >= 5);
        assert!(turns(&s, &about) >= 8, "{}", turns(&s, &about));
        let (s, h) = (of("stripes", "bottom"), of("hoops", "bottom"));
        let hip = Vec3::new(s[32], s[33], s[34]);
        let along = |t: f32| Vec3::new(side * (hip.x + 0.03), 0.2 + 0.4 * t, hip.z + 0.05);
        let about = |t: f32| {
            let p = round(t, 0.07);
            Vec3::new(side * (hip.x + p.x), 0.45, hip.z + p.y)
        };
        assert_eq!(turns(&s, &along), 0, "a stripe runs down the leg");
        assert_eq!(turns(&h, &about), 0, "a hoop runs round the leg");
        assert!(turns(&h, &along) >= 10);
        assert_eq!(turns(&s, &about), 12, "six stripes round a leg");
    }
}

/// Where a repeat is smaller than two pixels only the mean of the colours is left, on the way there it gets no harder. (The
/// hoodie, because nothing is printed on it.)
#[test]
fn avatar_pattern_fades_to_the_mean() {
    let m = &common::body("a").model;
    for kind in &KINDS[..4] {
        let d = dress(m, &wear("hoodie", "joggers", kind));
        for name in ["top.cloth", "bottom.cloth"] {
            let u = numbers(m, mat(m, name), &d);
            // of checks half of the cloth has the tone between the two colours: (the root of a + that of b)² / 4
            let b = Vec3::from_slice(&u[28..]);
            let a = Vec3::from_slice(&u);
            let tone = (a + b + (a * b).powf(0.5) * 2.0) / 4.0;
            let tone = (tone - a).dot(b - a) / (b - a).length_squared();
            let mean = match *kind {
                "dots" => 0.12..0.45,
                "checks" => 0.249 + tone * 0.5..0.251 + tone * 0.5,
                _ => 0.499..0.501,
            };
            let range = |px: f32| {
                let (dx, dy) = (Vec3::new(px, 0.0, 0.0), Vec3::new(0.0, -px, 0.0));
                let (mut lo, mut hi) = (f32::MAX, f32::MIN);
                for i in 0..4000 {
                    let (a, b) = (i as f32 * 0.618_034 % 1.0, i as f32 / 4000.0);
                    let q = match name {
                        "top.cloth" => Vec3::new(a * 0.2 - 0.1, 0.84 + b * 0.12, 0.1),
                        _ => Vec3::new(0.04 + a * 0.07, 0.2 + b * 0.35, 0.06),
                    };
                    let t = wide(&u, q, dx, dy);
                    (lo, hi) = (lo.min(t), hi.max(t));
                }
                (lo, hi)
            };
            let near = range(0.0005);
            assert!(near.0 < 0.01 && near.1 > 0.99, "{kind} {name}: {near:?}");
            let far = range(0.08);
            assert!(far.1 - far.0 < 0.12, "{kind} {name}: {far:?}");
            let mid = (far.0 + far.1) / 2.0;
            assert!(mean.contains(&mid), "{kind} {name}: {mid} not {mean:?}");
            let mut last = near.1 - near.0 + 1e-3;
            for px in [0.004, 0.012, 0.02, 0.03, 0.05, 0.08] {
                let (lo, hi) = range(px);
                assert!(hi - lo <= last + 1e-3, "{kind} {name} {px}");
                last = hi - lo;
            }
        }
    }
}

/// From far away a camouflage has the one tone that all of its patches have together.
#[test]
fn avatar_pattern_camo_fades_to_its_mean() {
    let m = &common::body("a").model;
    for (one, two) in [("navy", "cream"), ("white", "green"), ("red", "black")] {
        let l = look(&[
            ("top", "hoodie"),
            ("top-color", one),
            ("top-trim", two),
            ("top-pattern", "camo"),
        ]);
        let u = numbers(m, mat(m, "top.cloth"), &dress(m, &l));
        let mut all = Vec3::ZERO;
        for i in 0..200_000 {
            let by = |k: f64| (i as f64 * k).fract() as f32 * 2.0 - 1.0;
            let q = Vec3::new(by(0.819_172_5), by(0.671_043_6), by(0.549_700_5)) * 3.0;
            all += pattern::paint(&u, q, DX, DY);
        }
        let near = all / 200_000.0;
        let far = pattern::paint(&u, Vec3::new(0.1, 1.0, 0.1), DX * 1e4, DY * 1e4);
        let off = (near - far).abs().max_element();
        assert!(off < 0.02, "{one} {two}: {near} is drawn as {far}");
    }
}

/// Height, build and head change bones: the pattern does not move on the cloth.
#[test]
fn avatar_pattern_stays_put() {
    let rows = builtin::rows();
    for which in ["a", "b"] {
        let m = &common::body(which).model;
        let base = wear("shirt", "shorts", "checks");
        let want = dress(m, &base).patterns;
        for row in ["height", "width", "head"] {
            for c in &rows.row(row).unwrap().choices {
                let l = rows.with(&base, row, &c.id).unwrap();
                assert_eq!(dress(m, &l).patterns, want, "{row}={}", c.id);
            }
        }
    }
}

/// No place and no footprint breaks the sums.
#[test]
fn avatar_pattern_bears_everything() {
    let m = &common::body("a").model;
    let far = [0.0, -0.0, 1e-30, 0.1, -1e9, 1e30, f32::MAX];
    for kind in KINDS {
        for bottom in ["jeans", "skirt"] {
            let d = dress(m, &wear("tee", bottom, kind));
            for name in ["top.cloth", "bottom.cloth"] {
                let u = numbers(m, mat(m, name), &d);
                for x in far {
                    for y in far {
                        for z in [0.0, 0.1, -1e9] {
                            let q = Vec3::new(x, y, z);
                            for dx in [Vec3::ZERO, Vec3::splat(1e-9), Vec3::splat(1e6)] {
                                pattern::paint(&u, q, dx, -dx);
                            }
                            if q.abs().max_element() < 1.0 {
                                let c = pattern::paint(&u, q, Vec3::ZERO, Vec3::ZERO);
                                assert!(c.is_finite() && c.min_element() >= 0.0, "{q}: {c}");
                            }
                        }
                    }
                }
                pattern::paint(&u, Vec3::NAN, DX, DY);
            }
        }
    }
}
