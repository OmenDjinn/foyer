//! M2d: what is printed on the chest of a top. The row `print`: which tops take one, that a look from before there was the
//! row is drawn as ever, that Random draws it after everything else, and what lies on the cloth. That the card draws the
//! same is told by tests/avatar_gpu.rs.
mod common;

use glam::Vec3;
use lco_avatar::builtin;
use lco_avatar::choices::{CHEST, Look, PRINT, Rows};
use lco_avatar::figure::Dress;
use lco_avatar::look::{View, hex};
use lco_avatar::model::Model;
use lco_avatar::pattern;
use lco_avatar::refused::Stop;
use lco_avatar::still::{self, Want};
use std::collections::BTreeSet;

/// the tops that take a print
const TAKE: [&str; 6] = ["tee", "tank", "longsleeve", "hoodie", "hood", "blockhoodie"];
/// the prints there were before the row, and what there must be beside them
const OLD: [&str; 8] = [
    "peak", "arrows", "wave", "seven", "star", "leaf", "stripe", "sun",
];
const NEW: [&str; 8] = [
    "pad", "ghost", "cat", "bolt", "heart", "rocket", "crown", "dpad",
];

fn look(pairs: &[(&str, &str)]) -> Look {
    let mut l = builtin::rows().usual();
    for (k, v) in pairs {
        l.0.insert(k.to_string(), v.to_string());
    }
    l
}
fn dress(m: &Model, l: &Look) -> Dress {
    Dress::new(m, Some(l), builtin::rows())
}
/// the names of the parts that are drawn
fn shown(m: &Model, d: &Dress) -> BTreeSet<String> {
    let on = m.parts.iter().zip(&d.hidden).filter(|(_, off)| !**off);
    on.map(|(p, _)| p.name.clone()).collect()
}
fn chest(m: &Model) -> usize {
    let at = m.mats.iter().position(|x| x.name == CHEST);
    at.expect("the material of the prints")
}
fn draw(which: &'static str, l: &Look, height: u32) -> Vec<u8> {
    let b = common::body(which);
    let want = Want {
        view: View::Body,
        height,
        threads: 2,
        ..Want::default()
    };
    let p = still::draw(b, &dress(&b.model, l), &want, &Stop::new());
    p.expect("a picture").px
}

#[test]
fn avatar_print_row() {
    let rows = builtin::rows();
    let at = |id: &str| rows.rows.iter().position(|r| r.id == id).expect("a row");
    assert_eq!(at(PRINT), at("top-pattern") + 1, "with the top's rows");
    assert_eq!(rows.rows.iter().filter(|r| r.is_print()).count(), 1);
    let r = rows.row(PRINT).unwrap();
    assert!(r.is_print() && !r.is_pattern() && !r.is_trim() && !r.is_prop());
    assert_eq!((r.label.as_str(), r.usual), ("Print", 0));
    let first = |k: usize| (r.choices[k].id.as_str(), r.choices[k].label.as_str());
    assert_eq!(first(0), ("usual", "Usual"));
    assert_eq!(first(1), ("none", "None"));
    for c in &r.choices[..2] {
        assert_eq!(
            c.set,
            Default::default(),
            "{}: sets nothing by itself",
            c.id
        );
    }
    // every other one is a place of its own in the picture, and nothing else
    let mut places = BTreeSet::new();
    for c in &r.choices[2..] {
        let [x, y] = c.set.uv[CHEST];
        assert!((0.0..1.0).contains(&x) && (0.0..1.0).contains(&y));
        assert!(places.insert((x.to_bits(), y.to_bits())), "{}", c.id);
        let only = lco_avatar::choices::Set {
            uv: c.set.uv.clone(),
            ..Default::default()
        };
        assert_eq!(c.set, only, "{}", c.id);
        assert!(!c.label.is_empty());
    }
    for id in OLD.iter().chain(&NEW) {
        assert!(r.at(id).is_some(), "{id}");
    }
    // the tops it works on are the ones that the files have a patch for, and each is a top
    let want: BTreeSet<String> = TAKE.iter().map(|t| format!("top:{t}")).collect();
    assert_eq!(r.on.iter().cloned().collect::<BTreeSet<_>>(), want);
    let tops = rows.row("top").unwrap();
    for t in TAKE {
        assert!(tops.at(t).is_some(), "{t}");
    }
    for b in ["a", "b"] {
        let sets = common::body(b).model.sets.as_ref().expect("our own");
        let have: BTreeSet<&str> = sets
            .parts
            .keys()
            .filter_map(|p| p.strip_prefix("print:"))
            .collect();
        let want: BTreeSet<&str> = TAKE.into_iter().chain(["none"]).collect();
        assert_eq!(have, want, "body {b}");
    }
    // no other row depends on what is worn
    assert!(rows.rows.iter().all(|r| r.is_print() || r.on.is_empty()));
}

/// Every look.toml from before there was the row, the ready-made figures and the guests: nothing about them changes.
#[test]
fn avatar_print_old_looks_look_as_before() {
    let rows = builtin::rows();
    // the fourteen ready-made ones that were there before it (some of the later ones wear a print)
    let old = &builtin::presets()[..14];
    let mut looks: Vec<Look> = old.iter().map(|p| p.look.clone()).collect();
    for t in &rows.row("top").unwrap().choices {
        looks.push(look(&[("top", &t.id)]));
        looks.push(look(&[("top", &t.id), ("body", "b")]));
    }
    for l in looks {
        assert_eq!(l.0.get(PRINT).map_or("usual", |p| p.as_str()), "usual");
        let mut bare = l.clone();
        bare.0.remove(PRINT);
        assert_eq!(rows.clean(&bare).0[PRINT], "usual");
        assert_eq!(rows.worn(&bare), rows.worn(&rows.clean(&bare)));
        let m = &common::body(builtin::body(Some(&l))).model;
        let on = shown(m, &dress(m, &bare));
        assert!(on.iter().all(|p| !p.starts_with("print:")), "{on:?}");
        // the tops that have a print of their own still have it, and a hoodie its long strings
        for (top, piece) in [
            ("tee", "own"),
            ("longsleeve", "own"),
            ("hoodie", "long"),
            ("hood", "long"),
            ("blockhoodie", "long"),
        ] {
            assert_eq!(
                on.contains(&format!("top:{top}/{piece}")),
                bare.0.get("top").is_some_and(|t| t == top),
                "{top}"
            );
        }
    }
}

/// A top that takes a print has the patch and nothing of its own there; for every other one the row does nothing, and the
/// page is told so.
#[test]
fn avatar_print_is_on_the_tops_that_take_one() {
    let rows = builtin::rows();
    for b in ["a", "b"] {
        let m = &common::body(b).model;
        for t in &rows.row("top").unwrap().choices {
            let with = |p: &str| look(&[("body", b), ("top", &t.id), (PRINT, p)]);
            let usual = shown(m, &dress(m, &with("usual")));
            let takes = TAKE.contains(&t.id.as_str());
            for p in ["usual", "none", "ghost", "star"] {
                let l = with(p);
                assert_eq!(rows.idle(&l).contains(&PRINT), !takes, "{} {p}", t.id);
                let on = shown(m, &dress(m, &l));
                let patch = format!("print:{}", t.id);
                let of: Vec<&String> = on.iter().filter(|x| x.starts_with("print:")).collect();
                if !takes || p == "usual" {
                    assert_eq!(on, usual, "{} {p}", t.id);
                } else if p == "none" {
                    assert!(of.is_empty(), "{} {p}: {of:?}", t.id);
                } else {
                    assert!(!of.is_empty(), "{} {p}", t.id);
                    assert!(of.iter().all(|x| x.split('/').next() == Some(&patch)));
                    assert!(!on.contains(&format!("top:{}/long", t.id)), "strings");
                }
                if takes && p != "usual" {
                    assert!(!on.contains(&format!("top:{}/own", t.id)), "two prints");
                }
            }
        }
    }
    // a top that is not worn has no print either: a costume in its place takes the print along
    let mut bare = rows.clone();
    bare.rows.retain(|r| r.id != "top");
    let l = look(&[(PRINT, "ghost")]);
    assert!(bare.idle(&l).contains(&PRINT));
    assert!(bare.worn(&l).parts.iter().all(|p| !p.starts_with("print:")));
    // a print nobody knows, or one of a newer version, is the usual one
    let l = rows.clean(&look(&[(PRINT, "no-such")]));
    assert_eq!(l.0[PRINT], "usual");
}

/// The guests that are made from seeds are who they were; four in ten of those that can have one get another print.
#[test]
fn avatar_print_random_changes_nothing_older() {
    let rows = builtin::rows();
    let mut old: Rows = rows.clone();
    old.rows.retain(|r| !r.is_print());
    let (mut can, mut other) = (0, 0);
    let mut seen = BTreeSet::new();
    for seed in 0..4000u64 {
        for b in [None, Some("a"), Some("b")] {
            let mut l = rows.random_as(seed, b);
            assert_eq!(rows.random_as(seed, b), l, "deterministic");
            assert_eq!(rows.clean(&l), l);
            // the costume's rows are drawn after the print: a guest in a costume keeps the print of the top that is under it
            let mut plain = l.clone();
            plain.0.remove("outfit");
            let idle = rows.idle(&plain).contains(&PRINT);
            let p = l.0.remove(PRINT).expect("the row is drawn");
            assert_eq!(l, old.random_as(seed, b), "seed {seed}");
            if idle {
                assert_eq!(p, "usual", "nothing turns up when the top is changed");
            } else {
                can += 1;
                other += (p != "usual") as u32;
                seen.insert(p);
            }
        }
    }
    let part = other as f64 / can as f64;
    assert!((0.36..0.44).contains(&part), "four in ten: {part}");
    assert_eq!(
        seen.len(),
        rows.row(PRINT).unwrap().choices.len(),
        "{seen:?}"
    );
}

/// The patch lies on the front of the chest, as wide as it is made, and on both bodies every part of the picture is on it.
#[test]
fn avatar_print_lies_on_the_chest() {
    for b in ["a", "b"] {
        let m = &common::body(b).model;
        let mat = chest(m);
        for t in TAKE {
            let name = format!("print:{t}");
            let mut tris = 0;
            let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
            let mut area = 0.0;
            for p in m.parts.iter().filter(|p| p.name.starts_with(&name)) {
                if p.mat != mat || p.name.split('/').next() != Some(&name) {
                    continue;
                }
                for t in p.idx.as_chunks::<3>().0 {
                    let v = t.map(|i| &p.verts[i as usize]);
                    tris += 1;
                    for v in v {
                        let q = Vec3::from(v.pos);
                        (lo, hi) = (lo.min(q), hi.max(q));
                        assert!(v.nrm[2] > 0.0, "{b} {t:?}: it looks to the front");
                        let total: u32 = v.weight.iter().map(|w| *w as u32).sum();
                        assert!(total.abs_diff(65535) < 700, "{b}: {total}");
                    }
                    // how much of the cell it has
                    let [x, y, z] = v.map(|v| glam::Vec2::from(v.uv));
                    area += (y - x).perp_dot(z - x).abs() / 2.0;
                }
            }
            assert!((60..600).contains(&tris), "{b} {t}: {tris} triangles");
            assert!((area - 1.0).abs() < 0.02, "{b} {t}: {area} of the cell");
            let (mid, size) = ((lo + hi) / 2.0, hi - lo);
            assert!(mid.x.abs() < 0.004, "{b} {t}: {mid}");
            assert!((0.12..0.19).contains(&size.x), "{b} {t}: {size}");
            assert!((0.88..1.0).contains(&mid.y) && lo.z > 0.0, "{b} {t}: {mid}");
        }
    }
}

/// Every print is another picture, in the second colour of the top; "none" is the bare cloth.
#[test]
fn avatar_print_every_one_is_seen() {
    let rows = builtin::rows();
    let ids: Vec<&str> = rows.row(PRINT).unwrap().choices[1..]
        .iter()
        .map(|c| c.id.as_str())
        .collect();
    for (b, top) in [("a", "tee"), ("b", "hoodie")] {
        let mut all: Vec<Vec<u8>> = vec![];
        for p in &ids {
            let px = draw(b, &look(&[("body", b), ("top", top), (PRINT, p)]), 260);
            assert!(!all.contains(&px), "{top} {p} is like another one");
            all.push(px);
        }
        let red = [
            ("body", b),
            ("top", top),
            (PRINT, "ghost"),
            ("top-trim", "red"),
        ];
        assert!(!all.contains(&draw(b, &look(&red), 260)));
    }
}

/// A chosen print can be read on any cloth: near colours are taken apart, and on a pattern it lies on a plain patch. The
/// print that a top is made with keeps the colour it always had.
#[test]
fn avatar_print_can_be_read() {
    let rows = builtin::rows();
    let m = &common::body("a").model;
    let mat = chest(m);
    let color = |l: &Look| Vec3::from(dress(m, l).colors[mat].expect("a colour"));
    let of = |c: &str| Vec3::from(hex(c).expect("a colour"));
    let near = [
        ("top", "tee"),
        ("top-color", "#2f7f80"),
        ("slot:top2", "#2f7f80"),
    ];
    let with = |p: &str| {
        let mut all = near.to_vec();
        all.push((PRINT, p));
        rows.clean(&look(&all))
    };
    assert_eq!(rows.worn(&with("ghost")).colors["top2"], "#2f7f80");
    let ghost = color(&with("ghost"));
    assert!((ghost - of("#2f7f80")).length() > 0.05, "{ghost}");
    // (the usual one, and the cuffs beside a chosen one, are what they were)
    assert_eq!(color(&with("usual")), of("#2f7f80"));
    let cuff = m.mats.iter().position(|x| x.name == "top2.cloth").unwrap();
    let c = dress(m, &with("ghost")).colors[cuff];
    assert_eq!(Vec3::from(c.unwrap()), of("#2f7f80"));
    // two colours that can be told apart stay as they are
    let far = look(&[("top", "tee"), ("top-color", "blue"), (PRINT, "ghost")]);
    assert_eq!(color(&far), of(&rows.worn(&far).colors["top2"]));
    for t in TAKE {
        let l = look(&[("top", t), ("top-pattern", "stripes"), (PRINT, "ghost")]);
        let d = dress(m, &l);
        let main = m.mats.iter().position(|x| x.name == "top.cloth").unwrap();
        let n = pattern::of(m, &d.hidden, &rows.worn(&l))[main];
        assert!(n[3] > 0.0, "{t}: it has a pattern");
        assert!(n[14] > 0.07 && n[15] > 0.07, "{t}: a plain patch, {n:?}");
        assert!((0.88..1.0).contains(&n[13]), "{t}: {n:?}");
    }
}
