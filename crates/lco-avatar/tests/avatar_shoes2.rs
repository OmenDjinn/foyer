//! The high-tops and the sandals (scripts/avatar/figure/blender/shoes2.py): offered, called by their names, in both
//! bodies, coloured by the shoe colour row, and worn with the right skin under them.

mod common;

use lco_avatar::builtin;
use lco_avatar::figure::Dress;

const NEW: [(&str, &str); 2] = [("hightops", "High-tops"), ("sandals", "Sandals")];

#[test]
fn avatar_shoes2_are_offered_after_the_old_ones() {
    let rows = builtin::rows();
    let shoes = rows.row("shoes").expect("the shoes row");
    let got: Vec<(&str, &str)> = shoes
        .choices
        .iter()
        .map(|c| (c.id.as_str(), c.label.as_str()))
        .collect();
    for (id, label) in NEW {
        assert!(got.contains(&(id, label)), "{id}: {got:?}");
        let c = &shoes.choices[shoes.at(id).expect("the choice")];
        assert_eq!(c.set.parts, [format!("shoes:{id}")]);
    }
    // ids are for ever and new choices come after the old ones: a saved look keeps its shoes
    let old: Vec<&str> = got.iter().take(3).map(|x| x.0).collect();
    assert_eq!(old, ["sneakers", "boots", "loafers"]);
    assert!(
        !NEW.iter().any(|n| n.0 == shoes.choices[shoes.usual].id),
        "the usual shoes are still old ones"
    );
}

#[test]
fn avatar_shoes2_are_in_both_bodies() {
    let rows = builtin::rows();
    for which in ["a", "b"] {
        let m = &common::body(which).model;
        let shown = |shoes: &str, bottom: &str| -> Vec<&str> {
            let l = rows.with(&rows.usual(), "shoes", shoes).expect("shoes");
            let l = rows.with(&l, "bottom", bottom).expect("a bottom");
            let d = Dress::new(m, Some(&l), rows);
            let on = m.parts.iter().zip(&d.hidden).filter(|(_, h)| !**h);
            on.map(|(p, _)| p.name.as_str()).collect()
        };
        for (id, _) in NEW {
            let name = format!("shoes:{id}");
            let own = |p: &str| p == name || p.starts_with(&format!("{name}/"));
            let tris: usize = m
                .parts
                .iter()
                .filter(|p| own(&p.name))
                .map(|p| p.idx.len() / 3)
                .sum();
            assert!(
                (3000..=6000).contains(&tris),
                "{which}: {name}: {tris} triangles"
            );
            // the three slots of the shoe colour row, and skin only where a foot is bare
            let mut slots: Vec<&str> = m
                .parts
                .iter()
                .filter(|p| own(&p.name))
                .map(|p| m.mats[p.mat].slot.as_str())
                .collect();
            slots.sort();
            slots.dedup();
            let bare: &[&str] = if id == "sandals" { &["skin"] } else { &[] };
            assert_eq!(slots, [&["shoe", "shoe2", "shoe3"], bare].concat());
            // with bare legs the whole shoe shows; long trousers hide the high-tops' shaft, but never the sandals'
            // ankle strap: the open end of the bare foot lies under it. No other shoe with it
            let (top, stays) = match id {
                "sandals" => (format!("{name}/strap"), true),
                _ => (format!("{name}/shaft"), false),
            };
            let shorts = shown(id, "shorts");
            assert!(shorts.contains(&name.as_str()) && shorts.contains(&top.as_str()));
            for long in ["jeans", "joggers", "cargo", "overalls"] {
                let on = shown(id, long);
                assert!(on.contains(&name.as_str()), "{which}: {name}, {long}");
                assert_eq!(on.contains(&top.as_str()), stays, "{which}: {top}, {long}");
            }
            let jeans = shown(id, "jeans");
            for on in [&shorts, &jeans] {
                assert!(on.iter().all(|p| !p.starts_with("shoes:") || own(p)));
            }
            // the leg above it is there; what the shoe holds itself is not there a second time
            assert!(shorts.contains(&"skin:calves"), "{which}: {name}");
            assert!(!shorts.contains(&"skin:heels"), "{which}: {name}");
            assert_eq!(
                shorts.contains(&"skin:ankles"),
                id == "sandals",
                "{which}: {name}"
            );
        }
    }
}
