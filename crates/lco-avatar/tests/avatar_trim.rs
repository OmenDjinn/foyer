//! M2c second colours: the rows `top-trim`, `bottom-trim`, `hat-trim`, `scarf-trim`, `bag-trim`.
use lco_avatar::builtin;
use lco_avatar::choices::{Look, MATCHING, OUTFIT, PATTERN, PRINT, Rows, SLOT, TRIM};

const KINDS: [&str; 5] = ["top", "bottom", "hat", "scarf", "bag"];

/// the rows as they were before the trim rows (and before the patterns, the prints and the costumes, whose dice are thrown
/// after theirs)
fn old() -> Rows {
    let mut r = builtin::rows().clone();
    r.rows
        .retain(|r| !r.is_trim() && !r.is_pattern() && !r.is_print() && !r.is_outfit());
    r
}
fn is_old(k: &str) -> bool {
    !k.ends_with(TRIM) && !k.ends_with(PATTERN) && k != PRINT && !k.starts_with(OUTFIT)
}
fn some(l: &Look, pairs: &[(&str, &str)]) -> Look {
    let mut l = l.clone();
    for (k, v) in pairs {
        l.0.insert(k.to_string(), v.to_string());
    }
    l
}

#[test]
fn avatar_trim_rows_stand_after_their_colour_rows() {
    let rows = builtin::rows();
    for k in KINDS {
        let at = |id: &str| rows.rows.iter().position(|r| r.id == id).unwrap();
        let colour = at(&format!("{k}-color"));
        let trim = at(&format!("{k}-trim"));
        assert_eq!(trim, colour + 1, "{k}: right after its colour row");
        let r = &rows.rows[trim];
        assert!(r.is_trim());
        assert_eq!(r.slot, format!("{k}2"));
        assert_eq!(r.choices[0].id, MATCHING);
        assert_eq!(r.choices[0].label, "Matching");
        assert_eq!(r.choices[0].set, Default::default(), "{k}: sets nothing");
        assert_eq!(r.choices[r.usual].id, MATCHING);
        assert!(
            r.label.ends_with("second colour"),
            "{k}: label {:?}",
            r.label
        );
        assert!(r.choices.len() >= 12, "{k}: {}", r.choices.len());
        for c in &r.choices[1..] {
            assert_eq!(c.set.colors.len(), 1, "{k}/{}", c.id);
            assert!(c.set.colors.contains_key(&r.slot));
            assert!(!c.label.is_empty());
        }
        for want in ["white", "black", "grey"] {
            assert!(r.at(want).is_some(), "{k}: {want}");
        }
    }
    // the new rows are the only change: the colour rows keep both their colours
    let c = rows.row("top-color").unwrap();
    assert!(c.choices.iter().all(|c| c.set.colors.len() == 2));
}

#[test]
fn avatar_trim_old_looks_look_as_before() {
    let (new, old) = (builtin::rows(), old());
    let mut looks: Vec<Look> = builtin::presets().iter().map(|p| p.look.clone()).collect();
    looks.push(new.usual());
    for seed in 0..300 {
        looks.push(old.random(seed));
    }
    for l in looks {
        // a look that has no trim row (every look.toml saved before)
        let mut bare = l.clone();
        bare.0.retain(|k, _| is_old(k));
        assert!(
            new.clean(&bare)
                .0
                .get("top-trim")
                .is_some_and(|t| t == MATCHING)
        );
        assert_eq!(new.worn(&bare), old.worn(&bare), "{bare:?}");
        assert_eq!(new.worn(&new.clean(&bare)), old.worn(&old.clean(&bare)));
        assert_eq!(old.clean(&bare), {
            let mut c = new.clean(&bare);
            c.0.retain(|k, _| is_old(k));
            c
        });
    }
}

#[test]
fn avatar_trim_survives_a_main_colour() {
    let rows = builtin::rows();
    let navy = rows.row("top-trim").unwrap().at("navy").unwrap();
    let navy_hex = rows.row("top-trim").unwrap().choices[navy].set.colors["top2"].clone();
    let l = rows.with(&rows.usual(), "top-trim", "navy").unwrap();
    assert_eq!(rows.worn(&l).colors["top2"], navy_hex);
    // another main colour: the trim stays
    for c in ["red", "green", "white", "black"] {
        let m = rows.with(&l, "top-color", c).unwrap();
        assert_eq!(m.0["top-trim"], "navy");
        let w = rows.worn(&m);
        assert_eq!(w.colors["top2"], navy_hex, "{c}");
        let main = &rows.row("top-color").unwrap();
        assert_eq!(
            w.colors["top"],
            main.choices[main.at(c).unwrap()].set.colors["top"]
        );
    }
    // matching: the main row's own second colour
    let m = rows
        .with(
            &rows.with(&l, "top-color", "red").unwrap(),
            "top-trim",
            MATCHING,
        )
        .unwrap();
    let want = &rows.row("top-color").unwrap().choices
        [rows.row("top-color").unwrap().at("red").unwrap()]
    .set
    .colors["top2"];
    assert_eq!(&rows.worn(&m).colors["top2"], want);
    // free colours work as in the other colour rows
    let f = rows.with(&l, "top-trim", "#123456").unwrap();
    assert_eq!(rows.worn(&f).colors["top2"], "#123456");
    assert_eq!(rows.worn(&f).colors["top"], rows.worn(&l).colors["top"]);
    assert_eq!(rows.clean(&f).0["top-trim"], "#123456");
    assert!(rows.with(&l, "top-trim", "#12345").is_none());
    assert!(rows.with(&l, "top-trim", "no-such").is_none());
}

#[test]
fn avatar_trim_replaces_slot_entries() {
    let rows = builtin::rows();
    for k in KINDS {
        let (trim, slot) = (format!("{k}-trim"), format!("{SLOT}{k}2"));
        let l = some(&rows.usual(), &[(&slot, "#abcdef")]);
        assert_eq!(rows.worn(&l).colors[&format!("{k}2")], "#abcdef");
        // a trim replaces the entry
        let t = rows.with(&l, &trim, "black").unwrap();
        assert!(!t.0.contains_key(&slot), "{k}");
        assert_eq!(rows.worn(&t).colors[&format!("{k}2")], "#26282c");
        // matching removes it, and the colour row's second colour shows again
        let m = rows.with(&l, &trim, MATCHING).unwrap();
        assert!(!m.0.contains_key(&slot), "{k}");
        assert_eq!(rows.worn(&m), rows.worn(&rows.usual()));
        // a free colour replaces it
        let f = rows.with(&l, &trim, "#010203").unwrap();
        assert!(!f.0.contains_key(&slot));
        assert_eq!(rows.worn(&f).colors[&format!("{k}2")], "#010203");
        // other slots stay
        let o = some(&l, &[("slot:top", "#111111")]);
        if k != "top" {
            assert!(
                rows.with(&o, &trim, "red")
                    .unwrap()
                    .0
                    .contains_key("slot:top")
            );
        }
    }
}

#[test]
fn avatar_trim_random() {
    let (new, old) = (builtin::rows(), old());
    let mut matching = 0;
    let mut total = 0;
    for seed in 0..2000u64 {
        let (a, b) = (new.random(seed), old.random(seed));
        let mut rest = a.clone();
        rest.0.retain(|k, _| is_old(k));
        assert_eq!(rest, b, "seed {seed}: the older rows keep their dice");
        let with = new.random_as(seed, Some("b"));
        let mut rest = with.clone();
        rest.0.retain(|k, _| is_old(k));
        assert_eq!(rest, old.random_as(seed, Some("b")), "seed {seed}");
        assert_eq!(new.clean(&a), a);
        assert_eq!(new.random(seed), a, "deterministic");
        for k in KINDS {
            let t = &a.0[&format!("{k}-trim")];
            total += 1;
            matching += (t == MATCHING) as u32;
        }
    }
    let share = matching as f64 / total as f64;
    assert!((0.66..0.74).contains(&share), "matching share {share}");
    // and the others turn up
    let trims: std::collections::BTreeSet<_> = (0..300u64)
        .map(|s| new.random(s).0["top-trim"].clone())
        .collect();
    assert!(trims.len() >= 10, "{trims:?}");
}

#[test]
fn avatar_trim_clean_and_harmless() {
    let rows = builtin::rows();
    let l = some(
        &rows.usual(),
        &[
            ("top-trim", "no-such"),
            ("hat-trim", "#zzzzzz"),
            ("bag-trim", "#a1b2c3"),
            ("bottom-trim", "red"),
        ],
    );
    let c = rows.clean(&l);
    assert_eq!(c.0["top-trim"], MATCHING);
    assert_eq!(c.0["hat-trim"], MATCHING);
    assert_eq!(c.0["bag-trim"], "#a1b2c3");
    assert_eq!(c.0["bottom-trim"], "red");
    // no hat, scarf or bag on: the colour only lands in a slot nothing wears
    let w = rows.worn(&c);
    assert!(
        !w.parts
            .iter()
            .any(|p| p.starts_with("hat:") || p.starts_with("bag:") || p.starts_with("scarf:"))
    );
    assert_eq!(w.colors["bag2"], "#a1b2c3");
    for k in ["top2", "bottom2", "hat2", "scarf2", "bag2"] {
        assert!(
            rows.slots.iter().any(|x| x == k),
            "{k} is a slot of the file"
        );
    }
    // a look.toml with a trim reads back
    use lco_avatar::choices::{Own, Saved, Use};
    let s = Saved {
        now: Own {
            used: Use::Look,
            made: true,
            look: c.clone(),
        },
        ..Default::default()
    };
    assert_eq!(Saved::parse(&s.text(), rows).now.look, c);
}
