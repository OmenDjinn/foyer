//! Sorting and grouping (5.7, D15, D54).

use super::fixture::*;
use crate::conn::{ListOpts, Outcome};
use crate::query::{MAX_GROUPS, MORE, NO_VALUE};
use crate::registry::testing::decl;
use crate::sort::Sort;
use crate::types::FieldType;
use lco_base::ExtFieldDecl;
use serde_json::json;
use std::collections::BTreeSet;

const ALL: &str = r#"{"all":[]}"#;

fn year(mut g: G, y: Option<i64>) -> G {
    g.year = y;
    g
}

/// `rules_sort_nulls_last` (5.7, D15): unknown is last in both directions, ties break by the sort name
/// (natural order, `LCO_NAT`: "Tie 9" before "Tie 10") and then the key, so two runs give the same order;
/// the name sort uses Lutris's sort name ("Zulu" sorts as "Aardvark").
#[test]
fn rules_sort_nulls_last() {
    let fx = Fx::new(&[
        year(G::new(1, "Alpha", "wine"), Some(2001)),
        year(G::new(2, "Beta", "wine"), None),
        year(G::new(3, "Gamma", "wine"), Some(1999)),
        year(G::new(4, "Delta", "wine"), Some(2001)),
        year(G::new(5, "Epsilon", "wine"), None),
        year(G::new(7, "Same", "wine"), Some(1980)),
        year(G::new(6, "Same", "wine"), Some(1980)),
        year(G::new(8, "Tie 10", "wine"), Some(1980)),
        year(G::new(9, "Tie 9", "wine"), Some(1980)),
        G {
            sortname: Some("Aardvark".into()),
            ..year(G::new(10, "Zulu", "wine"), Some(2010))
        },
    ]);
    let score = fx.custom_def("score", "number", &[]);
    fx.custom_num(1, score, 5.0);
    fx.custom_num(3, score, 2.0);
    fx.custom_num(4, score, 5.0);
    let mut q = fx.q();
    let r = fx.registry();
    let keys = |q: &mut crate::conn::QueryConn, s: Sort| {
        let opts = ListOpts {
            sort: Some(s.resolve(&r)),
            ..ListOpts::default()
        };
        let c = q
            .prepare(ALL, &r, fx.ext.as_ref(), 1, fx.now, &opts)
            .unwrap();
        let Outcome::Rows { keys, .. } = q.run(&c, &opts, &clock()).unwrap() else {
            panic!("too slow")
        };
        keys
    };
    let k = |ids: &[i64]| ids.iter().map(|i| key(*i)).collect::<Vec<_>>();
    assert_eq!(
        keys(&mut q, Sort::new("core.year", false)),
        k(&[6, 7, 9, 8, 3, 1, 4, 10, 2, 5]),
        "ascending: unknown last, a tie by name (natural), then by key"
    );
    assert_eq!(
        keys(&mut q, Sort::new("core.year", true)),
        k(&[10, 1, 4, 3, 6, 7, 9, 8, 2, 5]),
        "descending: unknown still last, ties still by name ascending"
    );
    assert_eq!(
        keys(&mut q, Sort::new("custom.score", true)),
        k(&[1, 4, 3, 10, 2, 5, 6, 7, 9, 8])
    );
    assert_eq!(
        keys(&mut q, Sort::new("custom.score", false)),
        k(&[3, 1, 4, 10, 2, 5, 6, 7, 9, 8])
    );
    let again = keys(&mut q, Sort::new("custom.score", false));
    assert_eq!(again, keys(&mut q, Sort::new("custom.score", false)));
    // a field that is not sortable, or not there, is the name order in the same direction
    assert_eq!(
        keys(&mut q, Sort::new("state.tag", true)),
        keys(&mut q, Sort::new("core.name", true))
    );
    assert_eq!(
        fx.sorted(&mut q, &r, ALL, &Sort::new("core.name", false), false),
        [
            "Zulu", "Alpha", "Beta", "Delta", "Epsilon", "Gamma", "Same", "Same", "Tie 9", "Tie 10"
        ]
    );
}

/// The natural order of `LCO_NAT` on a text sort, and a status sorts by its place in the status list.
#[test]
fn sort_text_natural_and_status_by_place() {
    let fx = Fx::new(&[
        G::new(1, "Game 10", "wine"),
        G::new(2, "game 2", "wine"),
        G::new(3, "Game 1", "wine"),
    ]);
    fx.status(1, "plan-to-play"); // place 70
    fx.status(2, "not-played"); // place 10
    fx.status(3, "beaten"); // place 30
    let mut q = fx.q();
    let r = fx.registry();
    assert_eq!(
        fx.sorted(&mut q, &r, ALL, &Sort::default(), false),
        ["Game 1", "game 2", "Game 10"]
    );
    assert_eq!(
        fx.sorted(&mut q, &r, ALL, &Sort::new("state.status", false), false),
        ["game 2", "Game 1", "Game 10"]
    );
}

/// `rules_sort_steam_unknown_last` (5.7, review 1; requests-4): a Steam game with 40 Lutris hours and two
/// wine games with 1 h and 3 h: the registry's Playtime sort puts the Steam game last in both directions,
/// in the Library, the Hidden view and a search; the Last played sort too (its Lutris date is no Steam
/// date).
#[test]
fn rules_sort_steam_unknown_last() {
    let fx = Fx::new(&[
        G::new(1, "Steam Game", "steam")
            .service("steam")
            .play(40.0, Some(NOW - 60)),
        G::new(2, "Wine One", "wine").play(1.0, Some(NOW - 86_400 * 3)),
        G::new(3, "Wine Three", "wine").play(3.0, Some(NOW - 86_400 * 2)),
    ]);
    let mut q = fx.q();
    let r = fx.registry();
    let pt = |desc| Sort::new("play.total_seconds", desc);
    assert_eq!(
        fx.sorted(&mut q, &r, ALL, &pt(true), false),
        ["Wine Three", "Wine One", "Steam Game"]
    );
    assert_eq!(
        fx.sorted(&mut q, &r, ALL, &pt(false), false),
        ["Wine One", "Wine Three", "Steam Game"]
    );
    assert_eq!(
        fx.sorted(&mut q, &r, ALL, &Sort::new("play.last_played", true), false),
        ["Wine Three", "Wine One", "Steam Game"]
    );
    assert_eq!(
        fx.sorted(&mut q, &r, ALL, &Sort::from_key("playtime").unwrap(), false),
        ["Wine Three", "Wine One", "Steam Game"],
        "the phase 2 key gives the same order"
    );
    // a search over all three keeps the order
    q.set_search(&[key(1), key(2), key(3)]).unwrap();
    assert_eq!(
        fx.sorted(&mut q, &r, ALL, &pt(false), false),
        ["Wine One", "Wine Three", "Steam Game"]
    );
    q.clear_search().unwrap();
    // the Hidden view
    for id in 1..=3 {
        fx.hide(id);
    }
    let hidden = |q: &mut crate::conn::QueryConn, sort: &Sort| {
        let key = sort.resolve(&r);
        let Outcome::Rows { keys, .. } = q
            .run_hidden_sorted(Some(&key), &r, fx.ext.as_ref(), &clock())
            .unwrap()
        else {
            panic!("too slow")
        };
        fx.names_of(&keys)
    };
    q.refresh(fx.identity_gen).unwrap();
    for desc in [false, true] {
        assert_eq!(
            hidden(&mut q, &pt(desc)).last().unwrap(),
            "Steam Game",
            "desc {desc}"
        );
    }
    // verification 1: the Hidden view builds what its sort reads, on a connection that never built
    // t_play and again after a play bump (a game stopped)
    let mut fresh = fx.q();
    fresh.refresh(fx.identity_gen).unwrap();
    assert_eq!(
        hidden(&mut fresh, &pt(true)),
        ["Wine Three", "Wine One", "Steam Game"],
        "a fresh connection"
    );
    assert_eq!(
        hidden(&mut fresh, &Sort::new("play.last_played", true)),
        ["Wine Three", "Wine One", "Steam Game"]
    );
    fx.play_external(2, 10 * 3600, Some(NOW - 30), "lutris"); // Wine One played 10 h, just now
    assert_eq!(
        hidden(&mut fresh, &pt(true)),
        ["Wine One", "Wine Three", "Steam Game"],
        "after a play bump"
    );
    assert_eq!(
        hidden(&mut fresh, &Sort::new("play.last_played", true)),
        ["Wine One", "Wine Three", "Steam Game"]
    );
}

/// A fixture with a field of every type: core fields, custom fields of the eight kinds, tags,
/// categories (with the reserved names linked), statuses, ratings, play and two extension fields.
pub(super) fn every_type() -> Fx {
    let mut a = G::new(1, "Alpha", "wine").play(2.0, Some(NOW - 86_400 * 400));
    a.year = Some(1995);
    a.installed_at = Some(NOW - 86_400 * 800);
    let mut b = G::new(2, "Beta", "linux");
    b.year = Some(2004);
    b.installed_at = Some(NOW - 86_400 * 3);
    let c = G::new(3, "Gamma", "steam")
        .service("steam")
        .play(9.0, Some(NOW - 60));
    let d = G::new(4, "Delta", "dosbox").play(30.0, Some(NOW - 86_400 * 40));
    let mut e = G::new(5, "Epsilon", "wine");
    e.platform = None;
    let fx = Fx::new(&[a, b, c, d, e]);
    let defs = [
        ("t", "text"),
        ("n", "number"),
        ("b", "bool"),
        ("d", "date"),
        ("e", "enum"),
        ("m", "multi_enum"),
        ("r", "rating"),
        ("du", "duration"),
    ];
    let mut id = std::collections::HashMap::new();
    for (k, kind) in defs {
        id.insert(k, fx.custom_def(k, kind, &["x", "y", "z"]));
    }
    fx.custom_text(1, id["t"], "red");
    fx.custom_text(2, id["t"], "blue");
    fx.custom_num(1, id["n"], 3.0);
    fx.custom_num(2, id["n"], 8.0);
    fx.custom_num(3, id["n"], 8.0);
    fx.custom_num(1, id["b"], 1.0);
    fx.custom_num(2, id["b"], 0.0);
    fx.custom_text(1, id["d"], "2024-05");
    fx.custom_text(2, id["d"], "1999");
    fx.custom_text(1, id["e"], "x");
    fx.custom_text(3, id["e"], "z");
    fx.custom_multi(1, id["m"], "x");
    fx.custom_multi(1, id["m"], "y");
    fx.custom_multi(2, id["m"], "y");
    fx.custom_num(4, id["r"], 4.5);
    fx.custom_num(4, id["du"], 7200.0);
    fx.custom_num(5, id["du"], 60.0);
    let coop = fx.tag("Co-op");
    let rpg = fx.tag("RPG");
    fx.tag_game(1, coop);
    fx.tag_game(1, rpg);
    fx.tag_game(2, rpg);
    fx.status(1, "beaten");
    fx.status(4, "playing");
    fx.rating(1, 7.5);
    fx.rating(2, 10.0);
    fx.favourite(1);
    fx.hide(5); // hidden games are listed with "show hidden"
    let local = fx.category(10, "Local");
    fx.category(11, "Empty");
    fx.reserved_all();
    fx.link(Some(1), Some(10));
    fx.link(Some(2), Some(10));
    fx.link(Some(2), Some(3)); // "all"
    let _ = local;
    fx.session(3, NOW - 7200, 600);
    {
        let mut f = fx.ext.fields.lock().unwrap();
        f.push(ExtFieldDecl {
            groupable: true,
            sortable: true,
            ..decl("lco.demo", "x.lco.demo.tier", "tier", true)
        });
        f.push(ExtFieldDecl {
            groupable: true,
            sortable: true,
            ..decl("lco.demo", "x.lco.demo.score", "number", true)
        });
    }
    fx.ext.set_prio(&[("lco.demo", 50)]);
    fx.field_value(
        1,
        "x.lco.demo.tier",
        "lco.demo",
        Some("gold"),
        None,
        false,
        None,
        1,
    );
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
    fx.field_value(
        3,
        "x.lco.demo.tier",
        "lco.demo",
        Some("silver"),
        None,
        false,
        None,
        1,
    );
    fx.field_value(
        1,
        "x.lco.demo.score",
        "lco.demo",
        None,
        Some(91.0),
        false,
        None,
        1,
    );
    fx.field_value(
        4,
        "x.lco.demo.score",
        "lco.demo",
        None,
        Some(40.0),
        false,
        None,
        1,
    );
    fx
}

/// `rules_group_by_every_field` (5.7, D54, D14): every field of the registry groups; each listed game is in
/// a group, once for a scalar field and once per member for a set field; "No value" is last;
/// `lutris.category` never makes a group named `favorite`, `.hidden` or `all`; at most 500 groups, the rest
/// in "More".
#[test]
fn rules_group_by_every_field() {
    let fx = every_type();
    let mut q = fx.q();
    let r = fx.registry();
    let opts = ListOpts {
        show_hidden: true,
        ..ListOpts::default()
    };
    let listed: BTreeSet<String> = fx
        .list_with(&mut q, &r, ALL, opts.clone())
        .into_iter()
        .collect();
    assert_eq!(listed.len(), 5);
    let mut types = BTreeSet::new();
    for def in r.fields().iter().filter(|d| d.groupable) {
        let g = fx.grouped(&mut q, &r, ALL, &def.id, &opts);
        types.insert(format!("{:?}", def.ty));
        let union: BTreeSet<String> = fx.names_of(&g.keys).into_iter().collect();
        assert_eq!(union, listed, "{}: every listed game is in a group", def.id);
        let ids: BTreeSet<&str> = g.groups.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(
            ids.len(),
            g.groups.len(),
            "{}: group ids are unique",
            def.id
        );
        let total: usize = g.groups.iter().map(|x| x.keys.len()).sum();
        if def.ty == FieldType::Set {
            assert!(total >= listed.len(), "{}", def.id);
        } else {
            assert_eq!(total, listed.len(), "{}: one group per game", def.id);
        }
        if let Some(i) = g.groups.iter().position(|x| x.unknown) {
            assert_eq!(i, g.groups.len() - 1, "{}: No value is last", def.id);
            assert_eq!(g.groups[i].title, NO_VALUE);
        }
        assert!(g.groups.iter().all(|x| !x.keys.is_empty()), "{}", def.id);
        assert_eq!(g.ranges, def.ty.is_numeric(), "{}", def.id);
    }
    assert_eq!(types.len(), 8, "a field of every type grouped: {types:?}");
    let groups = |q: &mut crate::conn::QueryConn, f: &str| fx.groups(q, &r, ALL, f, &opts);
    assert_eq!(
        groups(&mut q, "core.runner"),
        gs(&[
            ("dosbox", &["Delta"]),
            ("linux", &["Beta"]),
            ("steam", &["Gamma"]),
            ("wine", &["Alpha", "Epsilon"]),
        ])
    );
    assert_eq!(
        groups(&mut q, "state.tag"),
        gs(&[
            ("Co-op", &["Alpha"]),
            ("RPG", &["Alpha", "Beta"]),
            (NO_VALUE, &["Delta", "Epsilon", "Gamma"]),
        ]),
        "a game with two tags is in both groups; no tags is No value"
    );
    assert_eq!(
        groups(&mut q, "lutris.category"),
        gs(&[
            ("Local", &["Alpha", "Beta"]),
            (NO_VALUE, &["Delta", "Epsilon", "Gamma"])
        ]),
        "favorite, .hidden and all make no group"
    );
    assert_eq!(
        groups(&mut q, "custom.m"),
        gs(&[
            ("x", &["Alpha"]),
            ("y", &["Alpha", "Beta"]),
            (NO_VALUE, &["Delta", "Epsilon", "Gamma"]),
        ])
    );
    assert_eq!(
        groups(&mut q, "lutris.favourite"),
        gs(&[
            ("Yes", &["Alpha"]),
            ("No", &["Beta", "Delta", "Epsilon", "Gamma"])
        ])
    );
    assert_eq!(
        groups(&mut q, "custom.b"),
        gs(&[
            ("Yes", &["Alpha"]),
            ("No", &["Beta"]),
            (NO_VALUE, &["Delta", "Epsilon", "Gamma"])
        ])
    );
    assert_eq!(
        groups(&mut q, "state.status"),
        gs(&[
            ("Playing", &["Delta"]),
            ("Beaten", &["Alpha"]),
            (NO_VALUE, &["Beta", "Epsilon", "Gamma"])
        ]),
        "statuses in the order of the status list"
    );
    assert_eq!(
        groups(&mut q, "custom.d"),
        gs(&[
            ("1999", &["Beta"]),
            ("2024", &["Alpha"]),
            (NO_VALUE, &["Delta", "Epsilon", "Gamma"])
        ]),
        "a date groups by year"
    );
    assert_eq!(
        groups(&mut q, "core.installed_at"),
        gs(&[
            ("2024", &["Alpha"]),
            ("2026", &["Beta"]),
            (NO_VALUE, &["Delta", "Epsilon", "Gamma"])
        ])
    );
    assert_eq!(
        groups(&mut q, "core.platform"),
        gs(&[
            ("Linux", &["Alpha", "Beta", "Delta", "Gamma"]),
            (NO_VALUE, &["Epsilon"])
        ])
    );
    assert_eq!(
        groups(&mut q, "x.lco.demo.tier"),
        gs(&[
            ("gold", &["Alpha", "Beta"]),
            ("silver", &["Gamma"]),
            (NO_VALUE, &["Delta", "Epsilon"])
        ])
    );
    assert_eq!(
        groups(&mut q, "custom.t"),
        gs(&[
            ("blue", &["Beta"]),
            ("red", &["Alpha"]),
            (NO_VALUE, &["Delta", "Epsilon", "Gamma"])
        ])
    );
    assert_eq!(
        groups(&mut q, "play.total_seconds"),
        gs(&[
            ("1 to 5 h", &["Alpha"]),
            ("20 to 50 h", &["Delta"]),
            (NO_VALUE, &["Beta", "Epsilon", "Gamma"]),
        ]),
        "a Steam game without Steam time and a game with no record are No value, never Under 1 h"
    );
    assert_eq!(
        groups(&mut q, "custom.du"),
        gs(&[
            ("0.02 h", &["Epsilon"]),
            ("2 h", &["Delta"]),
            (NO_VALUE, &["Alpha", "Beta", "Gamma"])
        ]),
        "two distinct whole values: one group each, in hours"
    );
    assert!(
        fx.grouped(&mut q, &r, ALL, "lutris.category", &opts)
            .groups
            .iter()
            .all(|g| !["favorite", ".hidden", "all"].contains(&g.title.as_str()))
    );

    // the cap: 502 names give 500 groups and "More" with the last two
    let games: Vec<G> = (1..=502)
        .map(|i| G::new(i, &format!("N{i:04}"), "wine"))
        .collect();
    let big = Fx::new(&games);
    let mut q = big.q();
    let r = big.registry();
    let g = big.grouped(&mut q, &r, ALL, "core.name", &ListOpts::default());
    assert_eq!(g.groups.len(), MAX_GROUPS + 1);
    let more = g.groups.last().unwrap();
    assert_eq!(more.title, MORE);
    assert_eq!(big.names_of(&more.keys), ["N0501", "N0502"]);
    assert_eq!(g.keys.len(), 502);
}

/// `rules_group_auto_ranges` (D54, 5.7): a custom number field with values 1 to 100 gives five equal
/// ranges that cover every value; a field whose smallest equals its largest gives one group; fewer than
/// five whole values give one group per value; unknown goes last; the groups do not move when a filter
/// is applied; the fixed lists hold for `play.total_seconds`, `play.sessions`, `core.year` and
/// `state.rating`.
#[test]
fn rules_group_auto_ranges() {
    let games: Vec<G> = (1..=101)
        .map(|i| G::new(i, &format!("G{i:03}"), "wine"))
        .collect();
    let fx = Fx::new(&games);
    let score = fx.custom_def("score", "number", &[]);
    let same = fx.custom_def("same", "number", &[]);
    let few = fx.custom_def("few", "number", &[]);
    let real = fx.custom_def("real", "number", &[]);
    for i in 1..=100 {
        fx.custom_num(i, score, i as f64);
        fx.custom_num(i, same, 7.0);
        fx.custom_num(i, real, i as f64 / 4.0);
    }
    for (i, v) in [(1, 1.0), (2, 2.0), (3, 3.0), (4, 3.0)] {
        fx.custom_num(i, few, v);
    }
    let mut q = fx.q();
    let r = fx.registry();
    let o = ListOpts::default();
    let summary = |g: Vec<(String, Vec<String>)>| -> Vec<(String, usize)> {
        g.into_iter().map(|(t, n)| (t, n.len())).collect()
    };
    let s = |v: &[(&str, usize)]| -> Vec<(String, usize)> {
        v.iter().map(|(t, n)| (t.to_string(), *n)).collect()
    };
    let score_groups = fx.groups(&mut q, &r, ALL, "custom.score", &o);
    assert_eq!(
        summary(score_groups.clone()),
        s(&[
            ("1 to 20", 20),
            ("21 to 40", 20),
            ("41 to 60", 20),
            ("61 to 80", 20),
            ("81 to 100", 20),
            (NO_VALUE, 1),
        ])
    );
    assert_eq!(score_groups[0].1[0], "G001");
    assert_eq!(score_groups[4].1[19], "G100");
    // a filter does not move the edges
    assert_eq!(
        summary(fx.groups(
            &mut q,
            &r,
            &one("custom.score", "le", json!(30)),
            "custom.score",
            &o
        )),
        s(&[("1 to 20", 20), ("21 to 40", 10)])
    );
    assert_eq!(
        summary(fx.groups(&mut q, &r, ALL, "custom.same", &o)),
        s(&[("7", 100), (NO_VALUE, 1)])
    );
    assert_eq!(
        summary(fx.groups(&mut q, &r, ALL, "custom.few", &o)),
        s(&[("1", 1), ("2", 1), ("3", 2), (NO_VALUE, 97)])
    );
    assert_eq!(
        summary(fx.groups(&mut q, &r, ALL, "custom.real", &o)),
        s(&[
            ("0.25 to 5.2", 20),
            ("5.2 to 10.15", 20),
            ("10.15 to 15.1", 20),
            ("15.1 to 20.05", 20),
            ("20.05 to 25", 20),
            (NO_VALUE, 1),
        ]),
        "values that are not whole: five equal ranges, the last one closed"
    );
    // verification 1 (defects-3): values far apart give true ranges, no overflow (a panic in a debug
    // build, a wrapped made-up range in release) and no NaN; whole values beyond 2^53 use the real
    // ranges, whose edges are exact here
    let big = fx.custom_def("big", "number", &[]);
    let wide = fx.custom_def("wide", "number", &[]);
    let huge = fx.custom_def("huge", "number", &[]);
    for (i, b, w, h) in [
        (1, 0.0, -1.0e18, -1.5e308),
        (2, 1.0, 0.0, 0.5),
        (3, 2.0, 1.0, 1.5e308),
        (4, 3.0, 2.0, 1.5e308),
        (5, 4.0e18, 1.0e18, 1.5e308),
    ] {
        fx.custom_num(i, big, b);
        fx.custom_num(i, wide, w);
        fx.custom_num(i, huge, h);
    }
    let r = fx.registry(); // with the three new fields
    assert_eq!(
        summary(fx.groups(&mut q, &r, ALL, "custom.big", &o)),
        s(&[
            ("0 to 800000000000000000", 4),
            ("3200000000000000000 to 4000000000000000000", 1),
            (NO_VALUE, 96),
        ])
    );
    assert_eq!(
        summary(fx.groups(&mut q, &r, ALL, "custom.wide", &o)),
        s(&[
            ("-1000000000000000000 to -600000000000000000", 1),
            ("-200000000000000000 to 200000000000000000", 3),
            ("600000000000000000 to 1000000000000000000", 1),
            (NO_VALUE, 96),
        ])
    );
    let huge_groups = summary(fx.groups(&mut q, &r, ALL, "custom.huge", &o));
    assert_eq!(
        huge_groups.iter().map(|g| g.1).collect::<Vec<_>>(),
        [1, 1, 3, 96],
        "{huge_groups:?}"
    );
    for (title, _) in &huge_groups[..3] {
        let (lo, hi) = title.split_once(" to ").unwrap();
        let (lo, hi): (f64, f64) = (lo.parse().unwrap(), hi.parse().unwrap());
        assert!(lo.is_finite() && hi.is_finite() && lo < hi, "{title}");
    }
    let edge = |t: &str| t.split_once(" to ").unwrap().0.parse::<f64>().unwrap();
    assert_eq!(edge(&huge_groups[0].0), -1.5e308);
    assert!(edge(&huge_groups[1].0) <= 0.5 && edge(&huge_groups[2].0) <= 1.5e308);

    // the fixed lists
    let mut y1 = G::new(1, "A", "wine").play(0.5, Some(NOW - 10));
    y1.year = Some(1995);
    let mut y2 = G::new(2, "B", "wine").play(2.0, Some(NOW - 10));
    y2.year = Some(1990);
    let mut y3 = G::new(3, "C", "wine").play(10.0, Some(NOW - 10));
    y3.year = Some(2004);
    let y4 = G::new(4, "D", "wine").play(30.0, Some(NOW - 10));
    let y5 = G::new(5, "E", "wine").play(60.0, Some(NOW - 10));
    let y6 = G::new(6, "F", "wine");
    let fx = Fx::new(&[y1, y2, y3, y4, y5, y6]);
    for (id, n) in [(1, 1), (2, 3), (3, 10), (4, 25)] {
        for i in 0..n {
            fx.session(id, NOW - 100_000 + i * 1000, 60);
        }
    }
    fx.rating(1, 7.5);
    fx.rating(2, 10.0);
    fx.rating(3, 0.0);
    fx.rating(4, 7.0);
    let mut q = fx.q();
    let r = fx.registry();
    assert_eq!(
        fx.groups(&mut q, &r, ALL, "play.total_seconds", &o),
        gs(&[
            ("Under 1 h", &["A"]),
            ("1 to 5 h", &["B"]),
            ("5 to 20 h", &["C"]),
            ("20 to 50 h", &["D"]),
            ("Over 50 h", &["E"]),
            (NO_VALUE, &["F"]),
        ])
    );
    assert_eq!(
        fx.groups(&mut q, &r, ALL, "play.sessions", &o),
        gs(&[
            ("1", &["A"]),
            ("2 to 5", &["B"]),
            ("6 to 20", &["C"]),
            ("Over 20", &["D"]),
            (NO_VALUE, &["E", "F"]),
        ]),
        "no console session is No value, never a group 0"
    );
    assert_eq!(
        fx.groups(&mut q, &r, ALL, "core.year", &o),
        gs(&[
            ("1990s", &["A", "B"]),
            ("2000s", &["C"]),
            (NO_VALUE, &["D", "E", "F"])
        ])
    );
    assert_eq!(
        fx.groups(&mut q, &r, ALL, "state.rating", &o),
        gs(&[
            ("0", &["C"]),
            ("7", &["A", "D"]),
            ("10", &["B"]),
            (NO_VALUE, &["E", "F"]),
        ])
    );
}

/// Group-by holds the games the list holds: with no `limit_n` the list's cap of 5000 games
/// (`DEFAULT_LIMIT`, 5.6, D30) cuts the sections too, and `more` says so (5.7: the cards and the counts of
/// a tab agree; verification 2, p4-rules-v2-defects-1).
#[test]
fn groups_are_cut_at_the_list_cap() {
    let n = crate::conn::DEFAULT_LIMIT as i64 + 1;
    let games: Vec<G> = (1..=n)
        .map(|i| {
            G::new(
                i,
                &format!("Game {i}"),
                if i % 2 == 0 { "wine" } else { "linux" },
            )
        })
        .collect();
    let fx = Fx::new(&games);
    let r = fx.registry();
    let mut q = fx.q();
    let o = ListOpts::default();
    let c = q
        .prepare(ALL, &r, fx.ext.as_ref(), fx.identity_gen, fx.now, &o)
        .unwrap();
    let Outcome::Rows { keys, more } = q.run(&c, &o, &clock()).unwrap() else {
        panic!("too slow")
    };
    assert_eq!((keys.len(), more), (5000, true));
    let g = fx.grouped(&mut q, &r, ALL, "core.runner", &o);
    assert!(g.more);
    assert_eq!(
        g.keys.iter().collect::<BTreeSet<_>>(),
        keys.iter().collect::<BTreeSet<_>>(),
        "the sections hold the listed games"
    );
    assert_eq!(g.groups.iter().map(|s| s.keys.len()).sum::<usize>(), 5000);
}
