//! Facets, counts and the field lists (5.3 "Which lists", 5.7).

use super::fixture::*;
use super::views::every_type;
use crate::conn::{ListOpts, Outcome, QueryConn, Scope};
use crate::query::{
    NO_DATA_YET, NO_VALUE, UNKNOWN, facet_fields, group_fields, rule_fields, sort_fields,
};
use crate::registry::FacetKind;
use crate::registry::testing::decl;
use crate::sort::Sort;
use lco_base::ExtFieldDecl;
use rusqlite::params;
use serde_json::json;
use std::collections::BTreeMap;

const ALL: &str = r#"{"all":[]}"#;

fn rows(v: &[(&str, u64)]) -> Vec<(String, u64)> {
    v.iter().map(|(l, n)| (l.to_string(), *n)).collect()
}

/// `rules_facet_counts_own_filter_removed` (5.7): six runners; with `runner in [wine, linux]` and
/// `store in [steam]` active, the Runner facet lists every runner with the count it has under the store
/// filter alone, the Store facet the reverse, a third facet keeps both filters, and the counts of the
/// selected runners add up to the result size. A toggle's `none` group is the facet's own filter too.
#[test]
fn rules_facet_counts_own_filter_removed() {
    let games = [
        (1, "wine", "steam"),
        (2, "wine", "gog"),
        (3, "linux", "steam"),
        (4, "linux", ""),
        (5, "steam", "steam"),
        (6, "dosbox", "gog"),
        (7, "scummvm", "steam"),
        (8, "flatpak", ""),
        (9, "wine", "steam"),
    ];
    let gs: Vec<G> = games
        .iter()
        .map(|(id, runner, store)| {
            let g = G::new(*id, &format!("G{id}"), runner);
            if store.is_empty() {
                g
            } else {
                g.service(store)
            }
        })
        .collect();
    let fx = Fx::new(&gs);
    let mut q = fx.q();
    let r = fx.registry();
    let rule = all(vec![
        leaf("core.runner", "in", json!(["wine", "linux"])),
        leaf("core.store", "in", json!(["steam"])),
    ]);
    let o = ListOpts::default();
    assert_eq!(fx.set(&mut q, &r, &rule), names(&["G1", "G3", "G9"]));
    let f = fx.facets(
        &mut q,
        &r,
        &rule,
        &["core.runner", "core.store", "core.platform"],
        &o,
    );
    assert_eq!(
        facet_rows(&f[0]),
        rows(&[
            ("linux", 1),
            ("scummvm", 1),
            ("steam", 1),
            ("wine", 2),
            ("?", 0)
        ]),
        "the runners under the store filter alone"
    );
    assert_eq!(
        facet_rows(&f[1]),
        rows(&[("gog", 1), ("lutris", 1), ("steam", 3), ("?", 0)]),
        "the stores under the runner filter alone"
    );
    assert_eq!(
        facet_rows(&f[2]),
        rows(&[("Linux", 3), ("?", 0)]),
        "another facet keeps both filters"
    );
    let selected: u64 = f[0]
        .values
        .iter()
        .filter(|v| v.value == "wine" || v.value == "linux")
        .map(|v| v.count)
        .sum();
    assert_eq!(selected, 3, "the selected runners add up to the result");
    // an exclude toggle writes a none group of leaves on the field: it is the facet's own filter too
    let rule = all(vec![
        json!({"none": [leaf("core.runner", "eq", json!("wine"))]}),
        leaf("core.store", "in", json!(["steam"])),
    ]);
    assert_eq!(fx.set(&mut q, &r, &rule), names(&["G3", "G5", "G7"]));
    let f = fx.facets(&mut q, &r, &rule, &["core.runner"], &o);
    assert_eq!(
        facet_rows(&f[0]),
        rows(&[
            ("linux", 1),
            ("scummvm", 1),
            ("steam", 1),
            ("wine", 2),
            ("?", 0)
        ])
    );
    // a search inside one facet, and the cap's marker
    let f = q
        .facets(
            ALL,
            &["core.runner"],
            Some(("core.runner", "IN")),
            &r,
            fx.ext.as_ref(),
            fx.now,
            &o,
            &clock(),
        )
        .unwrap()
        .done()
        .unwrap();
    assert_eq!(
        facet_rows(&f[0]),
        rows(&[("linux", 2), ("wine", 3), ("?", 0)])
    );
    assert!(!f[0].more);
}

/// `rules_facet_unknown_or_range` (5.7, r28-RQ-4): the Tags and Categories facets have no Unknown row;
/// every other facet has it as its last row (`value` empty, `unknown` true); a ranged facet holds exactly
/// that row, with its `min`, `max` and step.
#[test]
fn rules_facet_unknown_or_range() {
    let fx = every_type();
    let mut q = fx.q();
    let r = fx.registry();
    let o = ListOpts {
        show_hidden: true,
        ..ListOpts::default()
    };
    let ids: Vec<&str> = r
        .fields()
        .iter()
        .filter(|d| d.facet != FacetKind::None)
        .map(|d| d.id.as_str())
        .collect();
    assert!(ids.len() > 15, "{ids:?}");
    let facets = fx.facets(&mut q, &r, ALL, &ids, &o);
    assert_eq!(facets.len(), ids.len());
    for f in &facets {
        let unknowns = f.values.iter().filter(|v| v.unknown).count();
        if f.field == "state.tag" || f.field == "lutris.category" {
            assert_eq!(unknowns, 0, "{}: no Unknown row", f.field);
            assert!(!f.values.is_empty(), "{}", f.field);
            continue;
        }
        assert_eq!(unknowns, 1, "{}", f.field);
        let last = f.values.last().unwrap();
        assert!(
            last.unknown && last.value.is_empty(),
            "{}: last row",
            f.field
        );
        let total: u64 = f.values.iter().map(|v| v.count).sum();
        if f.kind == FacetKind::Range {
            assert_eq!(f.values.len(), 1, "{}: only the Unknown row", f.field);
            let span = f.range.expect("a known value exists");
            assert!(span.min <= span.max && span.step > 0.0, "{}", f.field);
        } else if !f.field.starts_with("custom.m") {
            assert_eq!(total, 5, "{}: every listed game is counted once", f.field);
        }
    }
    let by: BTreeMap<&str, &crate::query::Facet> =
        facets.iter().map(|f| (f.field.as_str(), f)).collect();
    assert_eq!(
        facet_rows(by["core.year"]),
        rows(&[("?", 3)]),
        "a ranged facet: the Unknown row only"
    );
    assert_eq!(
        by["core.year"].range.map(|s| (s.min, s.max, s.step)),
        Some((1995.0, 2004.0, 1.0))
    );
    assert_eq!(
        facet_rows(by["state.tag"]),
        rows(&[("Co-op", 1), ("RPG", 2)])
    );
    assert_eq!(facet_rows(by["lutris.category"]), rows(&[("Local", 2)]));
    assert_eq!(
        facet_rows(by["custom.m"]),
        rows(&[("x", 1), ("y", 2), ("?", 3)]),
        "a custom multi_enum: games, not rows; no value row is unknown"
    );
    assert_eq!(
        facet_rows(by["lutris.favourite"]),
        rows(&[("Yes", 1), ("No", 4), ("?", 0)])
    );
    assert_eq!(by["lutris.favourite"].values[0].value, "true");
    assert_eq!(
        facet_rows(by["state.status"]),
        rows(&[("Playing", 1), ("Beaten", 1), ("?", 3)])
    );
    assert_eq!(by["state.status"].values[0].value, "playing");
    assert_eq!(by["play.total_seconds"].range.map(|s| s.step), Some(3600.0));
    assert_eq!(
        by["core.installed_at"].range.map(|s| s.step),
        Some(86_400.0)
    );
    assert_eq!(by["state.rating"].range.map(|s| s.step), Some(0.1));
}

/// `rules_ext_facet_unknown_count` (8.1): an extension field's facet ends with "No data yet" and the
/// number of games that have no value.
#[test]
fn rules_ext_facet_unknown_count() {
    let fx = Fx::new(&[
        G::new(1, "A", "wine"),
        G::new(2, "B", "wine"),
        G::new(3, "C", "wine"),
        G::new(4, "D", "wine"),
        G::new(5, "E", "wine"),
    ]);
    fx.ext
        .fields
        .lock()
        .unwrap()
        .push(decl("lco.protondb", "x.lco.protondb.tier", "tier", true));
    fx.ext.set_prio(&[("lco.protondb", 50)]);
    fx.field_value(
        1,
        "x.lco.protondb.tier",
        "lco.protondb",
        Some("gold"),
        None,
        false,
        None,
        1,
    );
    fx.field_value(
        2,
        "x.lco.protondb.tier",
        "lco.protondb",
        Some("platinum"),
        None,
        false,
        None,
        1,
    );
    let mut q = fx.q();
    let r = fx.registry();
    let f = fx.facets(
        &mut q,
        &r,
        ALL,
        &["x.lco.protondb.tier"],
        &ListOpts::default(),
    );
    let last = f[0].values.last().unwrap();
    assert!(last.unknown);
    assert_eq!((last.label.as_str(), last.count), (NO_DATA_YET, 3));
    assert_eq!(
        facet_rows(&f[0]),
        rows(&[("gold", 1), ("platinum", 1), ("?", 3)])
    );
    // a core field's row says Unknown
    let f = fx.facets(&mut q, &r, ALL, &["core.platform"], &ListOpts::default());
    assert_eq!(f[0].values.last().unwrap().label, UNKNOWN);
}

fn tab_len(fx: &Fx, q: &mut QueryConn, reg: &crate::Registry, scope: Scope, hidden: bool) -> usize {
    let opts = ListOpts {
        show_hidden: hidden,
        scope,
        ..ListOpts::default()
    };
    fx.list_with(q, reg, ALL, opts).len()
}

/// `rules_counts_equal_list_len` (5.7): a duplicate link, a hidden game, a stale game, a link to a game
/// with an empty runner and a link to a missing game: for every category the count equals the length of
/// the tab's list, with "show hidden" off and on. With a search active (a fuzzy-only hit, an NFD name and a
/// name with `ß`), the list length, every facet count and the tab counts agree.
#[test]
fn rules_counts_equal_list_len() {
    let mut stale = G::new(3, "Stale", "wine");
    stale.cats_stale = true;
    let fx = Fx::new(&[
        G::new(1, "Counter-Strike", "wine"),
        G::new(2, "Hidden One", "wine"),
        stale,
        G::new(4, "NoRunner", ""),
        G::new(5, "Cafe\u{301} Racer", "linux"),
        G::new(6, "Straße", "linux"),
        G::new(7, "Other", "dosbox"),
    ]);
    let a = fx.category(10, "A");
    let b = fx.category(11, "B");
    for g in [1, 1, 2, 3, 4, 999] {
        fx.link(Some(g), Some(10));
    }
    for g in [5, 6, 7] {
        fx.link(Some(g), Some(11));
    }
    fx.hide(2);
    fx.favourite(5);
    let mut q = fx.q();
    let r = fx.registry();
    for hidden in [false, true] {
        q.refresh(fx.identity_gen).unwrap();
        let counts = q.collection_counts(hidden).unwrap();
        for cat in [a, b] {
            let n = tab_len(&fx, &mut q, &r, Scope::Category(cat), hidden);
            assert_eq!(
                counts.categories.get(&cat).copied().unwrap_or(0),
                n as u64,
                "category {cat}, show hidden {hidden}"
            );
        }
        assert_eq!(
            counts.all,
            tab_len(&fx, &mut q, &r, Scope::All, hidden) as u64
        );
        assert_eq!(
            counts.favourites,
            tab_len(&fx, &mut q, &r, Scope::Favourites, hidden) as u64
        );
        let opts = ListOpts {
            show_hidden: hidden,
            ..ListOpts::default()
        };
        assert_eq!(
            fx.count(&mut q, &r, &one("lutris.category", "has", json!(a)), &opts),
            n_list(
                &fx,
                &mut q,
                &r,
                &one("lutris.category", "has", json!(a)),
                &opts
            )
        );
    }
    q.refresh(fx.identity_gen).unwrap();
    let off = q.collection_counts(false).unwrap();
    assert_eq!(
        off.categories.get(&a),
        Some(&1),
        "the duplicate link counts once"
    );
    assert_eq!(
        q.collection_counts(true).unwrap().categories.get(&a),
        Some(&2)
    );
    assert_eq!(
        off.hidden, 2,
        "the Hidden view: the hidden game and the stale one"
    );

    // a search: the keys the Rust matcher accepted ("ctrs" for Counter-Strike, an NFD and a ß name)
    q.set_search(&[key(1), key(5), key(6)]).unwrap();
    let opts = ListOpts::default();
    let listed = fx.list_with(&mut q, &r, ALL, opts.clone());
    assert_eq!(listed.len(), 3);
    let counts = q.collection_counts(false).unwrap();
    assert_eq!(counts.all, 3);
    assert_eq!(counts.categories.get(&a), Some(&1));
    assert_eq!(counts.categories.get(&b), Some(&2));
    assert_eq!(
        counts.categories.get(&b).copied(),
        Some(tab_len(&fx, &mut q, &r, Scope::Category(b), false) as u64)
    );
    assert_eq!(counts.favourites, 1);
    for f in fx.facets(
        &mut q,
        &r,
        ALL,
        &[
            "core.runner",
            "core.store",
            "lutris.favourite",
            "play.played",
        ],
        &opts,
    ) {
        let total: u64 = f.values.iter().map(|v| v.count).sum();
        assert_eq!(total, 3, "{}: the facet counts the search result", f.field);
    }
    let g = fx.grouped(&mut q, &r, ALL, "core.runner", &opts);
    assert_eq!(g.keys.len(), 3, "group-by holds the search result");
    assert_eq!(counts.hidden, 2, "the Hidden count ignores the search");
}

fn n_list(fx: &Fx, q: &mut QueryConn, r: &crate::Registry, rule: &str, o: &ListOpts) -> u64 {
    fx.list_with(q, r, rule, o.clone()).len() as u64
}

/// `rules_category_registry_id_differs` (5.7, F3): a category whose registry id is 7 and whose pga id is
/// 3: a rule, the tab count and group-by-category use the same games; a console-only empty category
/// (`lutris_id` NULL) matches nothing and counts 0; after a delete with its Lutris data and the Undo (the pga
/// id becomes 9 on the same registry row, 4.3) the rule, the count and the group still agree. A registry
/// row marked `gone-in-lutris` or `deleted` that still holds that pga id (Lutris reused it) is no tab, no
/// count and no group (D17, 6.5).
#[test]
fn rules_category_registry_id_differs() {
    let fx = Fx::new(&[
        G::new(1, "One", "wine"),
        G::new(2, "Two", "wine"),
        G::new(3, "Three", "wine"),
    ]);
    for i in 1..=6 {
        fx.w.execute(
            "INSERT INTO console_category (name, name_fold, origin, created_at) VALUES (?1, ?1, 'console', 1)",
            [format!("pad{i}")],
        )
        .unwrap();
    }
    let seven = fx.category(3, "Seven");
    assert_eq!(seven, 7);
    let console_only = 1; // "pad1", lutris_id NULL
    fx.link(Some(1), Some(3));
    fx.link(Some(2), Some(3));
    let mut q = fx.q();
    let r = fx.registry();
    let check = |q: &mut QueryConn| {
        let rule = one("lutris.category", "has", json!(seven));
        assert_eq!(fx.set(q, &r, &rule), names(&["One", "Two"]));
        q.refresh(fx.identity_gen).unwrap();
        let counts = q.collection_counts(false).unwrap();
        assert_eq!(counts.categories.get(&seven), Some(&2));
        assert_eq!(counts.categories.get(&console_only), None, "count 0");
        assert_eq!(
            counts.categories.get(&3),
            None,
            "the pga id is not a registry id here"
        );
        assert_eq!(tab_len(&fx, q, &r, Scope::Category(seven), false), 2);
        assert_eq!(tab_len(&fx, q, &r, Scope::Category(console_only), false), 0);
        assert_eq!(
            fx.groups(q, &r, ALL, "lutris.category", &ListOpts::default()),
            gs(&[("Seven", &["One", "Two"]), (NO_VALUE, &["Three"])])
        );
        assert_eq!(
            fx.set(q, &r, &one("lutris.category", "has", json!(console_only))),
            Vec::<String>::new()
        );
    };
    check(&mut q);
    // delete with the Lutris data, then Undo: Lutris makes a new pga id; the registry row keeps its id
    fx.lutris
        .execute_batch(
            "DELETE FROM games_categories WHERE category_id = 3; DELETE FROM categories WHERE id = 3;
             INSERT INTO categories (id, name) VALUES (9, 'Seven');
             INSERT INTO games_categories (game_id, category_id) VALUES (1, 9), (2, 9);",
        )
        .unwrap();
    fx.w.execute(
        "UPDATE console_category SET lutris_id = 9 WHERE id = ?1",
        params![seven],
    )
    .unwrap();
    check(&mut q);
    for mark in ["gone-in-lutris", "deleted"] {
        fx.w.execute(
            "INSERT INTO console_category (name, name_fold, lutris_id, origin, created_at, attention)
             VALUES (?1, ?1, 9, 'lutris', 1, ?2)",
            params![format!("old {mark}"), mark],
        )
        .unwrap();
        let old = fx.w.last_insert_rowid();
        q.refresh(fx.identity_gen).unwrap();
        let counts = q.collection_counts(false).unwrap();
        assert_eq!(counts.categories.get(&old), None, "{mark}: no count");
        assert_eq!(counts.categories.get(&seven), Some(&2), "{mark}");
        assert_eq!(
            tab_len(&fx, &mut q, &r, Scope::Category(old), false),
            0,
            "{mark}: no tab list"
        );
        assert_eq!(
            fx.groups(&mut q, &r, ALL, "lutris.category", &ListOpts::default()),
            gs(&[("Seven", &["One", "Two"]), (NO_VALUE, &["Three"])]),
            "{mark}: no group"
        );
        fx.w.execute("DELETE FROM console_category WHERE id = ?1", [old])
            .unwrap();
    }
}

/// `rules_hidden_uninstalled_count_equals_list` (5.4, review 3; requests-2): a game is hidden and then
/// uninstalled in Lutris, and a second game in a category is uninstalled too: the Hidden n of the menu
/// row, the category tab count and a playlist count equal the lengths of their lists; a reinstalled game
/// is back in all of them with its old key and links.
#[test]
fn rules_hidden_uninstalled_count_equals_list() {
    let fx = Fx::new(&[
        G::new(1, "HiddenThenGone", "wine"),
        G::new(2, "GoneFromRpg", "wine"),
        G::new(3, "StaysInRpg", "wine"),
        G::new(4, "HiddenStays", "wine"),
    ]);
    let rpg = fx.category(10, "RPG");
    fx.link(Some(2), Some(10));
    fx.link(Some(3), Some(10));
    fx.hide(1);
    fx.hide(4);
    let uninstall = |id: i64| {
        fx.lutris
            .execute(
                "UPDATE games SET installed = 0, runner = '' WHERE id = ?1",
                [id],
            )
            .unwrap();
    };
    let reinstall = |id: i64| {
        fx.lutris
            .execute(
                "UPDATE games SET installed = 1, runner = 'wine' WHERE id = ?1",
                [id],
            )
            .unwrap();
    };
    let mut q = fx.q();
    let r = fx.registry();
    let playlist = one("lutris.category", "has", json!(rpg));
    let agree = |q: &mut QueryConn, hidden: u64, in_rpg: u64| {
        q.refresh(fx.identity_gen).unwrap();
        let counts = q.collection_counts(false).unwrap();
        let Outcome::Rows { keys, .. } = q.run_hidden(&clock()).unwrap() else {
            panic!("too slow")
        };
        assert_eq!(counts.hidden, keys.len() as u64);
        assert_eq!(counts.hidden, hidden);
        let tab = tab_len(&fx, q, &r, Scope::Category(rpg), false) as u64;
        assert_eq!(counts.categories.get(&rpg).copied().unwrap_or(0), tab);
        assert_eq!(tab, in_rpg);
        let (c, out) = q
            .smart_playlist(
                &playlist,
                "{}",
                None,
                &r,
                fx.ext.as_ref(),
                1,
                fx.now,
                false,
                &clock(),
            )
            .unwrap();
        let Outcome::Rows { keys, .. } = out else {
            panic!("too slow")
        };
        let n = q
            .count(&c, &ListOpts::default(), &clock())
            .unwrap()
            .done()
            .unwrap();
        assert_eq!(n, keys.len() as u64);
        assert_eq!(n, in_rpg);
        keys
    };
    assert_eq!(agree(&mut q, 2, 2), [key(2), key(3)]);
    uninstall(1);
    uninstall(2);
    assert_eq!(agree(&mut q, 1, 1), [key(3)]);
    reinstall(1);
    reinstall(2);
    assert_eq!(
        agree(&mut q, 2, 2),
        [key(2), key(3)],
        "back, with the old key and links"
    );
    let Outcome::Rows { keys, .. } = q.run_hidden(&clock()).unwrap() else {
        panic!()
    };
    assert_eq!(
        keys,
        [key(4), key(1)],
        "HiddenStays, HiddenThenGone: the name order"
    );
}

/// `rules_lists_only_fields_with_values` (5.3 "Which lists a field appears in", v2-3): the group, sort and
/// facet lists hold only fields with at least one known value; the field picker lists every rule field
/// with its count (0 is "no data yet"); `play.sessions` is in none of the three lists before phase 10, even
/// with a session; an extension field appears once it has a value, with the "<extension name>: " prefix.
#[test]
fn rules_lists_only_fields_with_values() {
    let fx = Fx::new(&[G::new(1, "A", "wine"), G::new(2, "B", "linux")]);
    fx.ext.fields.lock().unwrap().push(ExtFieldDecl {
        groupable: true,
        sortable: true,
        ..decl("lco.demo", "x.lco.demo.tier", "tier", true)
    });
    let mut q = fx.q();
    let r = fx.registry();
    let name = |e: &str| (e == "lco.demo").then(|| "Demo".to_string());
    let ids = |v: Vec<crate::query::FieldChoice>| -> Vec<String> {
        v.into_iter().map(|c| c.id).collect()
    };
    q.refresh(fx.identity_gen).unwrap();
    let counts = q.known_counts(&r, fx.ext.as_ref(), false).unwrap();
    assert_eq!(counts["play.sessions"], 0);
    assert_eq!(counts["x.lco.demo.tier"], 0);
    assert_eq!(counts["core.year"], 0);
    assert_eq!(counts["core.runner"], 2);
    for list in [
        ids(group_fields(&r, &counts, &name)),
        ids(sort_fields(&r, &counts, &name)),
        ids(facet_fields(&r, &counts, &name)),
    ] {
        assert!(list.contains(&"core.runner".to_string()));
        for absent in ["play.sessions", "x.lco.demo.tier", "core.year", "state.tag"] {
            assert!(!list.contains(&absent.to_string()), "{absent} in {list:?}");
        }
    }
    let picker = rule_fields(&r, &counts, &name);
    let tier = picker.iter().find(|c| c.id == "x.lco.demo.tier").unwrap();
    assert_eq!((tier.label.as_str(), tier.count), ("Demo: tier", 0));
    assert!(
        picker
            .iter()
            .any(|c| c.id == "play.sessions" && c.count == 0)
    );

    fx.session(1, NOW - 600, 60);
    fx.ext.set_prio(&[("lco.demo", 50)]);
    fx.field_value(
        2,
        "x.lco.demo.tier",
        "lco.demo",
        Some("gold"),
        None,
        false,
        None,
        1,
    );
    let counts = q.known_counts(&r, fx.ext.as_ref(), false).unwrap();
    assert_eq!(counts["play.sessions"], 1);
    assert_eq!(counts["x.lco.demo.tier"], 1);
    for list in [
        ids(group_fields(&r, &counts, &name)),
        ids(sort_fields(&r, &counts, &name)),
        ids(facet_fields(&r, &counts, &name)),
    ] {
        assert!(list.contains(&"x.lco.demo.tier".to_string()), "{list:?}");
        assert!(
            !list.contains(&"play.sessions".to_string()),
            "not before phase 10"
        );
    }
    let groups = group_fields(&r, &counts, &name);
    assert_eq!(
        groups
            .iter()
            .find(|c| c.id == "x.lco.demo.tier")
            .unwrap()
            .label,
        "Demo: tier"
    );
    let long = |_: &str| Some("E".repeat(70));
    assert_eq!(
        rule_fields(&r, &counts, &long)
            .iter()
            .find(|c| c.id == "x.lco.demo.tier")
            .unwrap()
            .label
            .chars()
            .count(),
        60,
        "the prefixed label is cut to 60 characters"
    );
    // a set field counts the games with a member
    let t = fx.tag("Co-op");
    fx.tag_game(1, t);
    let counts = q.known_counts(&r, fx.ext.as_ref(), false).unwrap();
    assert_eq!(counts["state.tag"], 1);
    assert!(ids(group_fields(&r, &counts, &name)).contains(&"state.tag".to_string()));
}

/// `rules_custom_field_types_filter_sort_group` (D25): a custom field of each of the eight types filters,
/// sorts (unknown last) and groups.
#[test]
fn rules_custom_field_types_filter_sort_group() {
    let fx = every_type();
    let mut q = fx.q();
    let r = fx.registry();
    let o = ListOpts {
        show_hidden: true,
        ..ListOpts::default()
    };
    let set = |q: &mut QueryConn, rule: &str| -> Vec<String> {
        let mut v = fx.list_with(q, &r, rule, o.clone());
        v.sort();
        v
    };
    let filters = [
        (one("custom.t", "eq", json!("red")), vec!["Alpha"]),
        (one("custom.n", "ge", json!(5)), vec!["Beta", "Gamma"]),
        (one("custom.b", "eq", json!(false)), vec!["Beta"]),
        (one("custom.d", "lt", json!("2000")), vec!["Beta"]),
        (
            one("custom.e", "in", json!(["x", "z"])),
            vec!["Alpha", "Gamma"],
        ),
        (one("custom.m", "has", json!("y")), vec!["Alpha", "Beta"]),
        (one("custom.r", "gt", json!(4)), vec!["Delta"]),
        (one("custom.du", "lt", json!(3600)), vec!["Epsilon"]),
    ];
    for (rule, want) in filters {
        assert_eq!(set(&mut q, &rule), names(&want), "{rule}");
    }
    let sorted =
        |q: &mut QueryConn, f: &str, desc: bool| fx.sorted(q, &r, ALL, &Sort::new(f, desc), true);
    assert_eq!(
        sorted(&mut q, "custom.t", false),
        ["Beta", "Alpha", "Delta", "Epsilon", "Gamma"]
    );
    assert_eq!(
        sorted(&mut q, "custom.n", true),
        ["Beta", "Gamma", "Alpha", "Delta", "Epsilon"]
    );
    assert_eq!(
        sorted(&mut q, "custom.d", true),
        ["Alpha", "Beta", "Delta", "Epsilon", "Gamma"]
    );
    assert_eq!(
        sorted(&mut q, "custom.du", false),
        ["Epsilon", "Delta", "Alpha", "Beta", "Gamma"]
    );
    assert_eq!(
        sorted(&mut q, "custom.b", true),
        ["Alpha", "Beta", "Delta", "Epsilon", "Gamma"]
    );
    assert_eq!(
        sorted(&mut q, "custom.e", true),
        ["Gamma", "Alpha", "Beta", "Delta", "Epsilon"]
    );
    assert_eq!(
        sorted(&mut q, "custom.r", false),
        ["Delta", "Alpha", "Beta", "Epsilon", "Gamma"]
    );
    assert_eq!(
        sorted(&mut q, "custom.m", false),
        sorted(&mut q, "core.name", false),
        "a set field does not sort: the name order"
    );
    assert_eq!(
        fx.groups(&mut q, &r, ALL, "custom.e", &o),
        gs(&[
            ("x", &["Alpha"]),
            ("z", &["Gamma"]),
            (NO_VALUE, &["Beta", "Delta", "Epsilon"])
        ])
    );
    assert_eq!(
        fx.groups(&mut q, &r, ALL, "custom.n", &o),
        gs(&[
            ("3", &["Alpha"]),
            ("8", &["Beta", "Gamma"]),
            (NO_VALUE, &["Delta", "Epsilon"])
        ])
    );
    assert_eq!(
        fx.groups(&mut q, &r, ALL, "custom.r", &o),
        gs(&[
            ("4.5", &["Delta"]),
            (NO_VALUE, &["Alpha", "Beta", "Epsilon", "Gamma"])
        ])
    );
}

/// `rules_custom_field_order_follows_sort` (6.12): Move up and Move down set `custom_field_def.sort`, and
/// that is the order of the custom fields in the rule editor's field list and in the filter panel (and
/// the group and sort lists), not their labels. Verification 2 (p4-rules-v2-spec-1).
#[test]
fn rules_custom_field_order_follows_sort() {
    let fx = Fx::new(&[G::new(1, "A", "wine"), G::new(2, "B", "linux")]);
    let alpha = fx.custom_def("alpha", "number", &[]);
    let zeta = fx.custom_def("zeta", "number", &[]);
    let mid = fx.custom_def("mid", "number", &[]);
    for (i, d) in [alpha, zeta, mid].into_iter().enumerate() {
        fx.custom_num(1, d, i as f64);
    }
    let mut q = fx.q();
    q.refresh(fx.identity_gen).unwrap();
    let name = |_: &str| None;
    let customs = |v: Vec<crate::query::FieldChoice>| -> Vec<String> {
        v.into_iter()
            .map(|c| c.id)
            .filter(|id| id.starts_with("custom."))
            .collect()
    };
    let lists = |q: &mut QueryConn| -> Vec<Vec<String>> {
        let r = fx.registry();
        let counts = q.known_counts(&r, fx.ext.as_ref(), false).unwrap();
        vec![
            customs(rule_fields(&r, &counts, &name)),
            customs(facet_fields(&r, &counts, &name)),
            customs(group_fields(&r, &counts, &name)),
            customs(sort_fields(&r, &counts, &name)),
        ]
    };
    // zeta moved to the top, alpha to the bottom: the label order would be alpha, mid, zeta
    fx.custom_sort(zeta, 1);
    fx.custom_sort(mid, 2);
    fx.custom_sort(alpha, 3);
    for l in lists(&mut q) {
        assert_eq!(l, ["custom.zeta", "custom.mid", "custom.alpha"]);
    }
    // Move down on zeta: it changes places with mid
    fx.custom_sort(zeta, 2);
    fx.custom_sort(mid, 1);
    for l in lists(&mut q) {
        assert_eq!(l, ["custom.mid", "custom.zeta", "custom.alpha"]);
    }
    // an equal sort falls back to the definition id, as `custom_field_defs()` orders
    for d in [alpha, zeta, mid] {
        fx.custom_sort(d, 0);
    }
    for l in lists(&mut q) {
        assert_eq!(l, ["custom.alpha", "custom.zeta", "custom.mid"]);
    }
}

/// `rules_year_empty_text_is_unknown` (5.3, 5.5; review 1 of the build, p4-rv1-code-1): Lutris writes
/// `year = ''` (TEXT) for a game with no year (`game.py`: `self.year = game_data.get("year") or ""`, saved
/// as it is), and an INTEGER column keeps that text. A text year or `installed_at` is unknown, like NULL:
/// no comparison matches it, `is_null` does, a sort puts it last, the known count leaves it out, the
/// range facet ignores it, and the facets of every field still load. The second world is the user's
/// library shape: only `''` and NULL years.
#[test]
fn rules_year_empty_text_is_unknown() {
    let with = |mut g: G, year: Option<i64>, at: Option<i64>| {
        g.year = year;
        g.installed_at = at;
        g
    };
    let fx = Fx::new(&[
        with(G::new(1, "Alpha", "wine"), Some(1999), Some(NOW - 86_400)),
        G::new(2, "Beta", "wine"),
        G::new(3, "Gamma", "linux"),
    ]);
    // as Lutris stores them: '' stays text in the INTEGER columns of pga.db
    fx.lutris
        .execute(
            "UPDATE games SET year = '', installed_at = '' WHERE id = 2",
            [],
        )
        .unwrap();
    let kind: String = fx
        .lutris
        .query_row("SELECT typeof(year) FROM games WHERE id = 2", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(kind, "text", "the fixture stores the text Lutris writes");
    // a number field whose stored value is text (the REAL column has no check): unknown in its range
    let score = fx.custom_def("score", "number", &[]);
    fx.custom_num(1, score, 5.0);
    fx.w.execute(
        "INSERT INTO custom_field_val (game_key, field_id, v_num) VALUES (?1, ?2, '')",
        params![key(2), score],
    )
    .unwrap();
    let mut q = fx.q();
    let r = fx.registry();
    for (op, v, want) in [
        ("gt", json!(2000), vec![]),
        ("ge", json!(1990), vec!["Alpha"]),
        ("ne", json!(1999), vec![]),
        ("lt", json!(3000), vec!["Alpha"]),
        ("le", json!(1999), vec!["Alpha"]),
        ("between", json!([1000, 3000]), vec!["Alpha"]),
        ("is_null", json!(null), vec!["Beta", "Gamma"]),
        ("is_not_null", json!(null), vec!["Alpha"]),
    ] {
        assert_eq!(
            fx.set(&mut q, &r, &one("core.year", op, v)),
            names(&want),
            "core.year {op}"
        );
    }
    assert_eq!(
        fx.set(
            &mut q,
            &r,
            &one("core.installed_at", "is_null", json!(null))
        ),
        names(&["Beta", "Gamma"]),
        "an empty installed_at is no date"
    );
    assert_eq!(
        fx.set(
            &mut q,
            &r,
            &one("core.installed_at", "age_lt", json!({"days": 30}))
        ),
        names(&["Alpha"])
    );
    for desc in [false, true] {
        let order = fx.sorted(&mut q, &r, ALL, &Sort::new("core.year", desc), false);
        assert_eq!(
            order[0], "Alpha",
            "a known year first (desc {desc}): {order:?}"
        );
    }
    q.refresh(fx.identity_gen).unwrap();
    let counts = q.known_counts(&r, fx.ext.as_ref(), false).unwrap();
    assert_eq!(counts["core.year"], 1, "only the real year is known");
    assert_eq!(counts["core.installed_at"], 1);
    let o = ListOpts::default();
    let f = fx.facets(
        &mut q,
        &r,
        ALL,
        &["core.runner", "core.year", "custom.score"],
        &o,
    );
    assert_eq!(f.len(), 3, "every facet loads");
    let year = f.iter().find(|f| f.field == "core.year").unwrap();
    assert_eq!(
        year.range.map(|s| (s.min, s.max)),
        Some((1999.0, 1999.0)),
        "the range of the known years only"
    );
    assert_eq!(facet_rows(year), rows(&[("?", 2)]));
    let score = f.iter().find(|f| f.field == "custom.score").unwrap();
    assert_eq!(score.range.map(|s| (s.min, s.max)), Some((5.0, 5.0)));
    assert_eq!(
        facet_rows(score),
        rows(&[("?", 2)]),
        "the text value is unknown"
    );

    // the user's library: no real year at all, '' for some games and NULL for the others
    let fx = Fx::new(&[
        G::new(1, "Alpha", "wine"),
        G::new(2, "Beta", "wine"),
        G::new(3, "Gamma", "linux"),
    ]);
    fx.lutris
        .execute("UPDATE games SET year = '' WHERE id IN (1, 2)", [])
        .unwrap();
    let mut q = fx.q();
    let r = fx.registry();
    q.refresh(fx.identity_gen).unwrap();
    let counts = q.known_counts(&r, fx.ext.as_ref(), false).unwrap();
    assert_eq!(counts["core.year"], 0, "no game has a year");
    let name = |_: &str| None;
    let offered: Vec<String> = facet_fields(&r, &counts, &name)
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert!(!offered.contains(&"core.year".to_string()), "{offered:?}");
    let ids: Vec<&str> = offered.iter().map(String::as_str).collect();
    let f = fx.facets(&mut q, &r, ALL, &ids, &o);
    assert_eq!(f.len(), ids.len(), "every offered facet loads");
    let f = fx.facets(&mut q, &r, ALL, &["core.year"], &o);
    assert_eq!(f[0].range, None, "no known year, no range");
    assert_eq!(facet_rows(&f[0]), rows(&[("?", 3)]));
}

/// `rules_facet_error_drops_only_that_facet` (5.7; review 1 of the build, p4-rv1-code-1): a facet whose
/// query fails is left out with a log line; the other facets of the same call still load (before, one
/// failing facet made the whole call fail and the panel showed none).
#[test]
fn rules_facet_error_drops_only_that_facet() {
    let fx = Fx::new(&[G::new(1, "Alpha", "wine"), G::new(2, "Beta", "linux")]);
    let m = fx.custom_def("m", "multi_enum", &["x", "y"]);
    fx.custom_multi(1, m, "x");
    let mut q = fx.q();
    let r = fx.registry();
    let o = ListOpts::default();
    let f = fx.facets(&mut q, &r, ALL, &["core.runner", "custom.m"], &o);
    assert_eq!(f.len(), 2, "both load while the table is there");
    // the custom field's member table cannot be read any more: only that facet fails
    fx.w.execute_batch("DROP TABLE custom_field_multi").unwrap();
    let f = fx.facets(&mut q, &r, ALL, &["core.runner", "custom.m"], &o);
    let ids: Vec<&str> = f.iter().map(|f| f.field.as_str()).collect();
    assert_eq!(ids, ["core.runner"], "the runner facet still loads");
    assert_eq!(
        facet_rows(&f[0]),
        rows(&[("linux", 1), ("wine", 1), ("?", 0)])
    );
}
