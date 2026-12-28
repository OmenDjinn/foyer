//! M3b costumes: the rows `outfit`, `outfit-color`, `outfit-trim`. A costume is worn instead of the top and the bottom,
//! and the look keeps what those rows are set to.
mod common;
use lco_avatar::builtin;
use lco_avatar::choices::{Look, MATCHING, OUTFIT, Rows};
use lco_avatar::figure::Dress;
use lco_avatar::host::Play;
use lco_avatar::live::Live;
use lco_avatar::look::View;
use lco_avatar::model::Model;
use lco_avatar::plan::Layer;
use lco_avatar::pose::skin_cpu;
use std::collections::BTreeSet;

/// a small form: what the rule needs, whatever the figure's file holds
fn small() -> Rows {
    let part = |k: &str, n: &str| format!(r#"{{"id":"{n}","label":"{n}","parts":["{k}:{n}"]}}"#);
    let tint = |s: &str, n: &str, c: &str| {
        format!(r#"{{"id":"{n}","label":"{n}","colors":{{"{s}":"{c}"}}}}"#)
    };
    let row = |id: &str, slot: &str, c: &[String]| {
        format!(
            r#"{{"id":"{id}","label":"{id}","slot":"{slot}","choices":[{}]}}"#,
            c.join(",")
        )
    };
    let none = r#"{"id":"none","label":"None"}"#.to_string();
    let same = r#"{"id":"matching","label":"Matching"}"#.to_string();
    let usual = r#"{"id":"usual","label":"Usual"}"#.to_string();
    let mut dress = part("outfit", "dress");
    dress.insert_str(1, r#""with":"b","#);
    let rows = [
        row(
            "body",
            "",
            &[
                r#"{"id":"a","label":"a","body":"a"}"#.into(),
                r#"{"id":"b","label":"b","body":"b"}"#.into(),
            ],
        ),
        row("hat", "", &[none.clone(), part("hat", "cap")]),
        row("outfit", "", &[none.clone(), dress, part("outfit", "robe")]),
        row(
            "outfit-color",
            "outfit",
            &[usual, tint("outfit", "red", "#ff0000")],
        ),
        row(
            "outfit-trim",
            "outfit2",
            &[same.clone(), tint("outfit2", "blue", "#0000ff")],
        ),
        row("top", "", &[part("top", "tee"), part("top", "shirt")]),
        row("top-color", "top", &[tint("top", "red", "#ff0000")]),
        row("top-trim", "top2", &[same, tint("top2", "blue", "#0000ff")]),
        row(
            "bottom",
            "",
            &[part("bottom", "jeans"), part("bottom", "shorts")],
        ),
        row(
            "bottom-color",
            "bottom",
            &[
                tint("bottom", "red", "#ff0000"),
                tint("bottom", "blue", "#0000ff"),
            ],
        ),
        row("shoes", "", &[part("shoes", "boots")]),
        row("scarf", "", &[none.clone(), part("scarf", "wrap")]),
    ];
    Rows::parse(&format!(
        r#"{{"rows":[{}],"faces":[],"stands":[],"slots":[],"kits":[]}}"#,
        rows.join(",")
    ))
    .unwrap()
}
/// the same form as it was before there were costumes
fn old(r: &Rows) -> Rows {
    let mut r = r.clone();
    r.rows.retain(|r| !r.is_outfit());
    r
}
fn set(r: &Rows, l: &Look, pairs: &[(&str, &str)]) -> Look {
    pairs
        .iter()
        .fold(l.clone(), |l, (k, v)| r.with(&l, k, v).unwrap())
}

#[test]
fn avatar_outfit_takes_the_place_of_top_and_bottom() {
    let r = small();
    let plain = set(
        &r,
        &r.usual(),
        &[
            ("top", "shirt"),
            ("bottom", "shorts"),
            ("bottom-color", "blue"),
            ("hat", "cap"),
            ("scarf", "wrap"),
        ],
    );
    assert_eq!(
        r.covered(&plain),
        Vec::<&str>::new(),
        "no costume hides nothing"
    );
    assert_eq!(
        r.worn(&plain).parts,
        [
            "hat:cap",
            "top:shirt",
            "bottom:shorts",
            "shoes:boots",
            "scarf:wrap"
        ]
    );
    for c in ["dress", "robe"] {
        let on = set(&r, &plain, &[(OUTFIT, c)]);
        // what the editor says "Hidden by the costume" of
        assert_eq!(
            r.covered(&on),
            ["top", "top-color", "top-trim", "bottom", "bottom-color"]
        );
        let w = r.worn(&on);
        assert_eq!(
            w.parts,
            [
                "hat:cap",
                &format!("outfit:{c}"),
                "shoes:boots",
                "scarf:wrap"
            ]
        );
        assert_eq!(
            w.colors,
            r.worn(&plain).colors,
            "colours may stay: nothing wears them"
        );
        // the look keeps the hidden choices, also through clean, and None brings them back
        for l in [on.clone(), r.clean(&on)] {
            assert_eq!(
                (
                    l.0["top"].as_str(),
                    l.0["bottom"].as_str(),
                    l.0["bottom-color"].as_str()
                ),
                ("shirt", "shorts", "blue")
            );
            let off = set(&r, &l, &[(OUTFIT, "none")]);
            assert_eq!(off, set(&r, &plain, &[(OUTFIT, "none")]));
            assert_eq!(r.worn(&off), r.worn(&plain));
        }
        // a top that is chosen under a costume waits for it to come off
        let l = set(&r, &on, &[("top", "tee")]);
        assert_eq!(r.worn(&l).parts, w.parts);
        assert!(
            r.worn(&set(&r, &l, &[(OUTFIT, "none")]))
                .parts
                .contains(&"top:tee".to_string())
        );
    }
}

#[test]
fn avatar_outfit_unknown_or_missing_hides_nothing() {
    let r = small();
    let mut l = r.usual();
    l.0.insert(OUTFIT.into(), "no-such".into());
    assert!(r.covered(&l).is_empty());
    assert_eq!(r.worn(&l).parts, r.worn(&r.usual()).parts);
    l.0.remove(OUTFIT);
    assert!(r.covered(&l).is_empty());
    // a file without costumes
    let o = old(&r);
    let mut l = o.usual();
    l.0.insert(OUTFIT.into(), "robe".into());
    assert!(o.covered(&l).is_empty());
    assert_eq!(o.worn(&l), o.worn(&o.usual()));
    // a row that only begins like a covered one is its own row
    let mut more = r.clone();
    let mut x = r.row("hat").unwrap().clone();
    x.id = "topping".into();
    more.rows.push(x);
    let l = set(
        &more,
        &more.usual(),
        &[(OUTFIT, "robe"), ("topping", "cap")],
    );
    assert!(!more.covered(&l).contains(&"topping"));
    assert!(more.worn(&l).parts.contains(&"hat:cap".to_string()));
}

#[test]
fn avatar_outfit_colours() {
    let r = small();
    let on = set(&r, &r.usual(), &[(OUTFIT, "robe")]);
    let w = r.worn(&on);
    assert!(
        !w.colors.contains_key("outfit") && !w.colors.contains_key("outfit2"),
        "Usual and Matching leave a costume its own colours"
    );
    let l = set(&r, &on, &[("outfit-color", "red"), ("outfit-trim", "blue")]);
    assert_eq!(
        (
            r.worn(&l).colors["outfit"].as_str(),
            r.worn(&l).colors["outfit2"].as_str()
        ),
        ("#ff0000", "#0000ff")
    );
    let l = set(
        &r,
        &l,
        &[("outfit-color", "#123456"), ("outfit-trim", MATCHING)],
    );
    assert_eq!(r.worn(&l).colors["outfit"], "#123456");
    assert!(!r.worn(&l).colors.contains_key("outfit2"));
}

#[test]
fn avatar_outfit_random_is_drawn_last() {
    let r = small();
    let before = old(&r);
    let (mut on, mut seen, n) = (0, BTreeSet::new(), 6000u64);
    for seed in 0..n {
        for body in [None, Some("a"), Some("b")] {
            let a = r.random_as(seed, body);
            let mut rest = a.clone();
            rest.0.retain(|k, _| !k.starts_with(OUTFIT));
            assert_eq!(
                rest,
                before.random_as(seed, body),
                "seed {seed}: the older rows keep their dice"
            );
            assert_eq!(r.random_as(seed, body), a, "deterministic");
            assert_eq!(r.clean(&a), a);
            assert!(
                a.0["body"] == "b" || a.0[OUTFIT] != "dress",
                "seed {seed}: the dress goes to body b only"
            );
            if body.is_none() {
                on += (a.0[OUTFIT] != "none") as u32;
                seen.insert(a.0[OUTFIT].clone());
            }
        }
    }
    let share = on as f64 / n as f64;
    assert!(
        (0.070..0.097).contains(&share),
        "one in twelve, not {share}"
    );
    assert_eq!(seen.len(), 3, "{seen:?}");
}

/// the costumes of our own files, in the form's order
const OURS: [&str; 6] = ["dress", "jumpsuit", "robe", "astronaut", "pirate", "ninja"];

#[test]
fn avatar_outfit_of_our_own_form() {
    let r = builtin::rows();
    let row = r.row(OUTFIT).expect("the costume row");
    let ids: Vec<&str> = row.choices.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids[0], "none");
    assert_eq!(ids[1..], OURS);
    assert_eq!(row.usual, 0, "a new figure wears its own clothes");
    // a dress is given to the second body by Random; the form offers it to both
    for c in &row.choices {
        assert_eq!(c.with.as_deref(), (c.id == "dress").then_some("b"));
    }
    let at = |id: &str| r.rows.iter().position(|x| x.id == id).unwrap();
    assert_eq!(at("outfit-color"), at(OUTFIT) + 1);
    assert_eq!(at("outfit-trim"), at(OUTFIT) + 2);
    assert_eq!(
        at("top"),
        at(OUTFIT) + 3,
        "the costumes stand before the clothes"
    );
    let (color, trim) = (
        r.row("outfit-color").unwrap(),
        r.row("outfit-trim").unwrap(),
    );
    assert_eq!(
        (color.slot.as_str(), trim.slot.as_str()),
        ("outfit", "outfit2")
    );
    // the first choice of both leaves a costume as it was made
    assert_eq!((color.choices[0].id.as_str(), color.usual), ("usual", 0));
    assert_eq!((trim.choices[0].id.as_str(), trim.usual), (MATCHING, 0));
    assert!(color.choices[0].set.colors.is_empty() && trim.choices[0].set.colors.is_empty());

    for c in OURS {
        for body in ["a", "b"] {
            let l = set(
                r,
                &r.usual(),
                &[
                    ("body", body),
                    ("top", "hoodie"),
                    ("bottom", "shorts"),
                    (OUTFIT, c),
                ],
            );
            let hidden = r.covered(&l);
            for id in ["top", "top-color", "top-trim", "bottom", "bottom-color"] {
                assert!(hidden.contains(&id), "{c}: {id} is under the costume");
            }
            assert!(
                hidden
                    .iter()
                    .all(|id| id.starts_with("top") || id.starts_with("bottom")),
                "{c}: {hidden:?}"
            );
            let w = r.worn(&l);
            assert!(w.parts.contains(&format!("outfit:{c}")));
            assert!(
                !w.parts
                    .iter()
                    .any(|p| p.starts_with("top:") || p.starts_with("bottom:"))
            );
            assert!(w.parts.iter().any(|p| p.starts_with("shoes:")));
            // both files have the part, with something to draw, and the skin under it is taken off
            let m = &common::body(body).model;
            let mine =
                |n: &str| n == format!("outfit:{c}") || n.starts_with(&format!("outfit:{c}/"));
            let n: usize = m
                .parts
                .iter()
                .filter(|p| mine(&p.name))
                .map(|p| p.idx.len() / 3)
                .sum();
            assert!(
                (9_000..=16_000).contains(&n),
                "{c} on {body}: {n} triangles"
            );
            let sets = m.sets.as_ref().unwrap();
            assert!(sets.parts[&format!("outfit:{c}")].contains(&"skin:torso".to_string()));
            // what cannot sit down in its skirts is not asked to
            let d = Dress::new(m, Some(&l), r);
            let sits = !d.not.iter().any(|x| x == "sit");
            let long = ["dress", "robe", "pirate"].contains(&c);
            assert_eq!(sits, !long, "{c}: {:?}", d.not);
        }
    }
}

/// everything of a look that can be told apart in a picture: the parts that are drawn with their colours, places and
/// patterns, and how the figure is built and moves
fn seen(m: &Model, r: &Rows, l: &Look) -> String {
    let d = Dress::new(m, Some(l), r);
    let mut out = format!(
        "{:?} {} {:?} {:?} {:?} {} {} {:?} {:?} {:?} {:?}\n",
        d.size, d.head, d.bones, d.face, d.stand, d.turn, d.phase, d.not, d.springs, d.hangs, d.hold
    );
    for (p, _) in m.parts.iter().zip(&d.hidden).filter(|(_, off)| !**off) {
        let (i, at) = (p.mat, |u: Option<&glam::Vec2>| format!("{u:?}"));
        out += &format!(
            "{} {i} {:?} {} {} {:?}\n",
            p.name,
            d.colors[i],
            at(d.uv.get(&i)),
            at(d.shift.get(&i)),
            d.patterns.get(i)
        );
    }
    out
}

/// `quiet` is what the page asks: the rows of the top, the bottom and the print that it names change nothing whatever they
/// are set to, and each of those that it does not name changes something.
#[test]
fn avatar_outfit_quiet_rows_are_those_that_change_nothing() {
    let r = builtin::rows();
    let about = |id: &str| ["top", "bottom", "print"].iter().any(|k| id.starts_with(k));
    let mut wrong = BTreeSet::new();
    for body in ["a", "b"] {
        let m = &common::body(body).model;
        let costumes = r.row(OUTFIT).unwrap().choices.iter().map(|c| &c.id);
        for (c, top) in costumes.flat_map(|c| r.row("top").unwrap().choices.iter().map(move |t| (c, &t.id))) {
            // under a costume it is enough to try the tops that take a print and one that takes none
            if c != "none" && !["tee", "hoodie", "blockhoodie", "poncho"].contains(&top.as_str()) {
                continue;
            }
            let on = [("body", body), (OUTFIT, c), ("top", top), ("print", "star")];
            let l = set(r, &r.usual(), &on);
            let quiet = r.quiet(&l);
            let (under, idle) = (r.covered(&l), r.idle(&l));
            assert_eq!(quiet.len(), under.len() + idle.len(), "{c} over {top}: each row once");
            assert!(under.iter().chain(&idle).all(|id| quiet.contains(id)));
            let now = seen(m, r, &l);
            if c != "none" {
                assert!(!now.contains("print:"), "{c} over {top} on {body}: a print is drawn");
                assert!(!now.contains("\ntop:") && !now.contains("\nbottom:"), "{c} over {top}");
                for id in r.rows.iter().map(|x| x.id.as_str()).filter(|id| about(id)) {
                    assert!(quiet.contains(&id), "{c} over {top}: {id} does nothing");
                }
            }
            for row in r.rows.iter().filter(|x| about(&x.id)) {
                let mut other = row.choices.iter().map(|x| seen(m, r, &set(r, &l, &[(&row.id, &x.id)])));
                let changes = other.any(|x| x != now);
                if changes == quiet.contains(&row.id.as_str()) {
                    wrong.insert(format!("{c} over {top}: {} changes something: {changes}", row.id));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // the overalls' bib covers most of a print, not all of it (the tee's own mountain stands beside it): the row stays in use
    for top in r.row("print").unwrap().on.iter().map(|p| &p[4..]) {
        let l = set(r, &r.usual(), &[("top", top), ("bottom", "overalls")]);
        assert!(r.quiet(&l).is_empty(), "{top}");
        let now = seen(&common::body("a").model, r, &l);
        assert_ne!(seen(&common::body("a").model, r, &set(r, &l, &[("print", "bolt")])), now, "{top}");
    }
}

#[test]
fn avatar_outfit_pack_makes_room_for_the_satchel_and_the_cape() {
    let r = builtin::rows();
    for body in ["a", "b"] {
        let m = &common::body(body).model;
        let seen = |(row, choice): (&str, &str), name: &str| {
            let on = [("body", body), (OUTFIT, "astronaut"), (row, choice)];
            let d = Dress::new(m, Some(&set(r, &r.usual(), &on)), r);
            let of: Vec<bool> = (0..m.parts.len())
                .filter(|&k| m.parts[k].name == name)
                .map(|k| !d.hidden[k])
                .collect();
            assert!(!of.is_empty(), "{name} on {body}");
            of
        };
        // the pack is a piece of its own: it is taken off for the bag and for the cape, the suit stays whole
        for stays in [("bag", "none"), ("scarf", "wrap"), ("scarf", "stripes")] {
            assert!(seen(stays, "outfit:astronaut/pack").iter().all(|&x| x), "{stays:?}");
        }
        for over in [("bag", "satchel"), ("scarf", "cape")] {
            assert!(!seen(over, "outfit:astronaut/pack").contains(&true), "{over:?}");
            assert!(seen(over, "outfit:astronaut").iter().all(|&x| x), "{over:?}");
        }
    }
}

#[test]
fn avatar_outfit_long_skirts_stay_over_the_floor() {
    // every clip the long costumes play, with the springs of the real figure: from standing, and
    // to a stop from a run, which goes on without a fade. No cloth is more than 15 mm in the floor
    let r = builtin::rows();
    for (c, body) in [
        ("robe", "a"),
        ("robe", "b"),
        ("pirate", "a"),
        ("pirate", "b"),
        ("dress", "b"),
    ] {
        let l = common::body(body);
        let m = &l.model;
        let d = Dress::new(
            m,
            Some(&set(r, &r.usual(), &[("body", body), (OUTFIT, c)])),
            r,
        );
        let name = format!("outfit:{c}");
        let hidden: Vec<bool> = (0..m.parts.len())
            .map(|k| d.hidden[k] || m.parts[k].name.split('/').next() != Some(name.as_str()))
            .collect();
        assert!(hidden.contains(&false));
        let run = l.clips.iter().position(|x| x.name == "run").unwrap();
        let stand = l.stand_of(&d).expect("it stands");
        let mut worst = (9.0f32, String::new(), 0.0);
        let (mut skin, mut n) = (vec![], 0);
        for (k, x) in l.clips.iter().enumerate() {
            let comes = x.name.starts_with("arrive");
            let halves = x.name.ends_with("-m") && !comes;
            if d.not.contains(&x.name) || x.name == "model" || halves {
                continue;
            }
            for before in [stand, run] {
                if before == run && !comes {
                    continue;
                }
                n += 1;
                let mut live = Live::new(l, &d);
                // it runs in from the side: this foot first, or the other half a run later
                let first = x.name == "arrive" || x.name == "arrive-2-m";
                let (side, step) = match (before == run, first) {
                    (false, _) => (0.0, 0.0),
                    (_, true) => (-90.0, 0.0),
                    (_, false) => (90.0, l.clips[run].len / 2.0),
                };
                let (lead, len) = (0.6, x.len as f64);
                for f in 0..=((lead + len) * 60.0) as usize {
                    let t = f as f64 / 60.0;
                    let at = (t - lead) as f32;
                    let was = &l.clips[before];
                    let turn = if at < 0.0 { side } else { 0.0 };
                    let mut layers = vec![Layer {
                        clip: before,
                        at: (at + step).rem_euclid(was.len),
                        weight: 1.0,
                    }];
                    if at >= 0.0 {
                        let fade = if before == run { 1.0 } else { at / 0.25 };
                        layers.push(Layer {
                            clip: k,
                            at: at.min(x.len),
                            weight: fade.min(1.0),
                        });
                    }
                    let play = Play {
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
                    live.play(l, &d, View::Body, &play);
                    if at < 0.0 || f % 3 != 0 {
                        continue;
                    }
                    skin_cpu(m, &live.rig.pal, &[], &hidden, &mut skin);
                    let low = skin.iter().flatten().map(|(v, _)| v.y);
                    let low = low.fold(9.0, f32::min);
                    if low < worst.0 {
                        worst = (low, format!("{} after {}", x.name, was.name), at);
                    }
                }
            }
        }
        println!(
            "{c} on {body}: {n} clips, lowest cloth {:+.0} mm in {} at {:.2} s",
            worst.0 * 1000.0,
            worst.1,
            worst.2
        );
        assert!(worst.0 > -0.015, "{c} on {body}: {worst:?}");
    }
}

#[test]
fn avatar_outfit_guests_wear_one_in_twelve() {
    let r = builtin::rows();
    let (mut n, mut seen) = (0u32, BTreeSet::new());
    for seed in 0..6000 {
        let l = r.random(seed);
        if l.0[OUTFIT] != "none" {
            n += 1;
            seen.insert(l.0[OUTFIT].clone());
            assert!(l.0["body"] == "b" || l.0[OUTFIT] != "dress", "seed {seed}");
        }
    }
    let share = n as f64 / 6000.0;
    println!("{share:.4} of the guests wear a costume");
    assert!((0.070..0.097).contains(&share), "{share}");
    assert_eq!(seen, OURS.iter().map(|c| c.to_string()).collect());
}
