//! M2b: cargo trousers, overalls and a long skirt. The form offers them, both bodies have them, and
//! the overalls show the bib that fits the top they are worn over.
mod common;
use lco_avatar::builtin;
use lco_avatar::figure::Dress;
use lco_avatar::loaded::Loaded;
use lco_avatar::pose::{Pose, sample};
use lco_avatar::spring::Springs;

const NEW: [(&str, &str); 3] = [
    ("cargo", "Cargo trousers"),
    ("overalls", "Overalls"),
    ("longskirt", "Long skirt"),
];

fn dress(l: &Loaded, set: &[(&str, &str)]) -> Dress {
    let rows = builtin::rows();
    let mut look = rows.usual();
    for (k, v) in set {
        look = rows.with(&look, k, v).expect("the form offers it");
    }
    Dress::new(&l.model, Some(&look), rows)
}

/// names of the bottoms' parts that are drawn
fn drawn(l: &Loaded, d: &Dress) -> Vec<String> {
    let parts = l.model.parts.iter().zip(&d.hidden);
    let mut v: Vec<String> = parts
        .filter(|(p, h)| !**h && p.name.starts_with("bottom:"))
        .map(|(p, _)| p.name.clone())
        .collect();
    v.sort();
    v.dedup(); // one part for each colour slot, all of one name
    v
}

#[test]
fn avatar_bottoms_are_offered_labelled_and_in_both_bodies() {
    let row = builtin::rows().row("bottom").expect("the row");
    for (id, label) in NEW {
        let c = &row.choices[row.at(id).unwrap_or_else(|| panic!("{id} is not offered"))];
        assert_eq!(c.label, label);
        for which in ["a", "b"] {
            let l = common::body(which);
            let name = format!("bottom:{id}");
            // cut under the hem of a long coat, which hides the upper part (of the long skirt: the legs in it)
            let mut want = vec![name.clone()];
            want.push(if id == "longskirt" {
                format!("{name}/legs")
            } else {
                format!("{name}/calf") // (it exists twice, see the test of the trench coat)
            });
            want.push(format!("{name}/upper"));
            let ours = |p: &&lco_avatar::model::Part| want.contains(&p.name);
            let parts = l.model.parts.iter().filter(ours);
            let tris: usize = parts.map(|p| p.idx.len() / 3).sum();
            assert!(
                (4_000..13_000).contains(&tris),
                "{which}: {name} has {tris} triangles"
            );
            let d = dress(l, &[("top", "puffer"), ("bottom", id)]);
            assert_eq!(drawn(l, &d), want, "{which}: only the one worn");
        }
    }
}

/// A trench coat ends at the shins: over the long skirt the whole skirt goes, and below the coat there are bare legs. The
/// two wide pairs of trousers have a slimmer calf for it, which no other top shows; what hides them hides both calves.
#[test]
fn avatar_bottoms_a_trench_coat_goes_over_them() {
    for which in ["a", "b"] {
        let l = common::body(which);
        for (id, want) in [
            ("jeans", &["bottom:jeans"][..]),
            ("cargo", &["bottom:cargo", "bottom:cargo/calf-slim"]),
            (
                "overalls",
                &["bottom:overalls", "bottom:overalls/calf-slim"],
            ),
            ("longskirt", &["bottom:longskirt/legs"]),
        ] {
            let d = dress(l, &[("top", "trench"), ("bottom", id)]);
            assert_eq!(drawn(l, &d), want, "{which}: {id}");
        }
        for top in &builtin::rows().row("top").expect("the row").choices {
            for id in ["cargo", "overalls"] {
                let d = dress(l, &[("top", &top.id), ("bottom", id)]);
                let slim = drawn(l, &d).contains(&format!("bottom:{id}/calf-slim"));
                let wide = drawn(l, &d).contains(&format!("bottom:{id}/calf"));
                assert_eq!(
                    (wide, slim),
                    (top.id != "trench", top.id == "trench"),
                    "{which}: {id} under {}",
                    top.id
                );
            }
        }
    }
}

/// The overalls' own hip lies where the vest's shirt hangs out: that tail goes, its sleeves stay.
#[test]
fn avatar_bottoms_overalls_hide_the_shirt_tail() {
    for which in ["a", "b"] {
        let l = common::body(which);
        let tail = |bottom| {
            let d = dress(l, &[("top", "vest"), ("bottom", bottom)]);
            let mut parts = l.model.parts.iter().zip(&d.hidden);
            (
                parts.any(|(p, h)| p.name == "top:vest/tail" && !h),
                (l.model.parts.iter().zip(&d.hidden)).any(|(p, h)| p.name == "top:vest" && !h),
            )
        };
        assert_eq!(tail("jeans"), (true, true), "{which}");
        assert_eq!(tail("overalls"), (false, true), "{which}");
    }
}

/// The table at the top of scripts/avatar/figure/blender/bottoms2.py: a thin top gets the bib, a
/// hoodie the wide one, an open jacket what is seen in its opening, a closed coat covers it.
#[test]
fn avatar_bottoms_overalls_show_the_bib_that_fits_the_top() {
    for which in ["a", "b"] {
        let l = common::body(which);
        for (top, bib) in [
            ("tee", Some("bib")),
            ("team", Some("bib")),
            ("longsleeve", Some("bib")),
            ("shirt", Some("bib")),
            ("hoodie", Some("bib-wide")),
            ("jacket", Some("bib-open")),
            ("puffer", None),
            ("tank", Some("bib")),
            ("hood", Some("bib-wide")),
            ("cardigan", Some("bib-open")),
            ("vest", None),
            ("varsity", None),
            ("poncho", None),
            ("trench", None),
            ("fan", Some("bib")),
            ("blockhoodie", Some("bib-wide")),
            ("paneljacket", None),
        ] {
            let d = dress(l, &[("top", top), ("bottom", "overalls")]);
            let mut want = vec!["bottom:overalls".to_string()];
            want.extend(bib.map(|b| format!("bottom:overalls/{b}")));
            if top == "trench" {
                want.push("bottom:overalls/calf-slim".into());
            } else {
                want.push("bottom:overalls/calf".into());
                want.push("bottom:overalls/upper".into()); // the coat hides it: it is longer
            }
            assert_eq!(drawn(l, &d), want, "{which}: over {top}");
        }
    }
}

/// What is drawn of one dressed figure stays at what limits.rs says of it (2 to 5 heights squared),
/// also in the widest clothes: the sum over the whole wardrobe (avatar_limits_surface) says nothing
/// about that.
#[test]
fn avatar_bottoms_dressed_figures_keep_their_surface() {
    use lco_avatar::cover::{estimate, rest_palette};
    for which in ["a", "b"] {
        let l = common::body(which);
        let pal = rest_palette(&l.model);
        for (id, _) in NEW {
            for top in ["tee", "hoodie", "puffer"] {
                let d = dress(
                    l,
                    &[
                        ("hair", "braid"),
                        ("top", top),
                        ("bottom", id),
                        ("shoes", "boots"),
                    ],
                );
                let a = estimate(&l.model, &pal, Some(&d.hidden), usize::MAX, 0);
                assert!((1.0..5.0).contains(&a), "{which}: {top} and {id}: {a}");
            }
        }
    }
}

/// Seated, a skirt opens towards the camera: a figure in one is never asked to sit down. In the
/// other bottoms it may, and the skirts keep every other clip.
#[test]
fn avatar_bottoms_nobody_sits_down_in_a_skirt() {
    for which in ["a", "b"] {
        let l = common::body(which);
        let not = |bottom: &str| {
            let look = [("top", "tee"), ("bottom", bottom), ("scarf", "none")];
            let mut v = dress(l, &look).not;
            v.sort();
            v
        };
        for skirt in ["skirt", "longskirt"] {
            assert_eq!(
                not(skirt),
                ["get-up", "sit", "sit-down"],
                "{skirt} on {which}"
            );
        }
        for other in ["jeans", "joggers", "shorts", "cargo", "overalls"] {
            assert!(not(other).is_empty(), "{other} on {which}");
        }
    }
}

/// The long skirt has chains of its own (the short one's are not run with it), and at a run they
/// bend: the cloth is not a board.
#[test]
fn avatar_bottoms_the_long_skirt_swings_on_its_own_chains() {
    for which in ["a", "b"] {
        let l = common::body(which);
        let m = &l.model;
        let d = dress(
            l,
            &[
                ("hair", "crop"),
                ("top", "tee"),
                ("bottom", "longskirt"),
                ("scarf", "none"),
            ],
        );
        let on: Vec<&str> = (m.springs.springs.iter().zip(&d.springs))
            .filter(|(_, on)| **on)
            .map(|(s, _)| s.name.as_str())
            .collect();
        assert_eq!(
            on,
            ["swMaxiFL", "swMaxiBL", "swMaxiBR", "swMaxiFR"],
            "{which}"
        );
        let run = l.clips.iter().position(|c| c.name == "run").expect("run");
        let (mut s, mut p) = (Springs::new(m, &d.springs), Pose::rest(m));
        let mut most = 0.0f32;
        for k in 0..240 {
            let t = k as f64 / 60.0;
            let at = t as f32 % l.clips[run].len;
            p.copy_from(&Pose::rest(m));
            sample(&l.clips[run], at, &mut p);
            let before = p.r.clone();
            s.apply(m, &mut p, 0.0, (usize::MAX, 1.0), t);
            for sp in m
                .springs
                .springs
                .iter()
                .filter(|s| s.name.starts_with("swMaxi"))
            {
                let n = sp.joints[0].node;
                most = most.max(p.r[n].angle_between(before[n]).to_degrees());
            }
        }
        assert!(
            (5.0..80.0).contains(&most),
            "{which}: bends by {most} degrees"
        );
    }
}
