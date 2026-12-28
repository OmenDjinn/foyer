//! Three-valued logic, known-empty sets, the stale gate, the reserved links, folds (5.3 to 5.5).

use super::fixture::*;
use crate::conn::ListOpts;
use crate::registry::{FacetKind, FieldDef, Ns, Source};
use crate::types::FieldType;
use serde_json::json;

fn base() -> Fx {
    let mut a = G::new(1, "Alpha", "wine");
    a.year = Some(1995);
    let mut b = G::new(2, "Beta", "linux");
    b.year = None; // unknown year
    let c = G::new(3, "Gamma", "wine").play(2.5, Some(NOW - 86_400));
    Fx::new(&[a, b, c])
}

/// `rules_unknown_ne` (5.5): `ne` on an unknown value does not match.
#[test]
fn rules_unknown_ne() {
    let fx = base();
    let mut q = fx.q();
    let r = fx.registry();
    assert_eq!(
        fx.set(&mut q, &r, &one("core.year", "ne", json!(2000))),
        names(&["Alpha"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("core.year", "ne", json!(1995))),
        Vec::<String>::new()
    );
}

/// `rules_unknown_lt` (5.5): `lt 3600` does not match an unknown playtime.
#[test]
fn rules_unknown_lt() {
    let fx = base();
    let mut q = fx.q();
    let r = fx.registry();
    assert_eq!(
        fx.set(&mut q, &r, &one("play.total_seconds", "lt", json!(3600))),
        Vec::<String>::new(),
        "Alpha and Beta have no play record: unknown, not 0"
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("play.total_seconds", "lt", json!(10_000))),
        names(&["Gamma"])
    );
}

/// `rules_unknown_none` (5.5): `none [play.total_seconds > 0]` does not match a game with unknown
/// playtime; the compiler never wraps a leaf in COALESCE.
#[test]
fn rules_unknown_none() {
    let fx = base();
    let mut q = fx.q();
    let r = fx.registry();
    let rule = json!({"v": 1, "none": [leaf("play.total_seconds", "gt", json!(0))]}).to_string();
    assert_eq!(fx.set(&mut q, &r, &rule), Vec::<String>::new());
    let c = fx.compile_on(&q, &r, &rule);
    assert!(
        !c.expr.to_ascii_uppercase().contains("COALESCE"),
        "{}",
        c.expr
    );
    let rule = json!({"v": 1, "none": [leaf("core.year", "eq", json!(2000))]}).to_string();
    assert_eq!(
        fx.set(&mut q, &r, &rule),
        names(&["Alpha"]),
        "Beta's year is unknown"
    );
}

/// `rules_is_null` (5.5): `is_null` is the way to ask for unknown.
#[test]
fn rules_is_null() {
    let fx = base();
    let mut q = fx.q();
    let r = fx.registry();
    assert_eq!(
        fx.set(&mut q, &r, &one("core.year", "is_null", json!(null))),
        names(&["Beta", "Gamma"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("core.year", "is_not_null", json!(null))),
        names(&["Alpha"])
    );
    assert_eq!(
        fx.set(
            &mut q,
            &r,
            &one("play.total_seconds", "is_null", json!(null))
        ),
        names(&["Alpha", "Beta"])
    );
    let no_value = r#"{"all":[{"field":"core.year","op":"is_null"}]}"#;
    assert_eq!(
        fx.set(&mut q, &r, no_value),
        names(&["Beta", "Gamma"]),
        "value may be omitted"
    );
}

/// `rules_empty_groups` (5.2): `all: []` and `none: []` match every game, `any: []` none.
#[test]
fn rules_empty_groups() {
    let fx = base();
    let mut q = fx.q();
    let r = fx.registry();
    let every = names(&["Alpha", "Beta", "Gamma"]);
    assert_eq!(fx.set(&mut q, &r, r#"{"all":[]}"#), every);
    assert_eq!(fx.set(&mut q, &r, r#"{"none":[]}"#), every);
    assert_eq!(fx.set(&mut q, &r, r#"{"any":[]}"#), Vec::<String>::new());
    assert_eq!(
        fx.set(&mut q, &r, r#"{"all":[{"any":[]}]}"#),
        Vec::<String>::new()
    );
    assert_eq!(fx.set(&mut q, &r, r#"{"none":[{"any":[]}]}"#), every);
}

fn tags_fx() -> (Fx, i64, i64) {
    let fx = Fx::new(&[
        G::new(1, "Tagged", "wine"),
        G::new(2, "Untagged", "wine"),
        G::new(3, "Other", "linux"),
    ]);
    let coop = fx.tag("Co-op");
    let rpg = fx.tag("RPG");
    fx.tag_game(1, coop);
    fx.tag_game(3, rpg);
    (fx, coop, rpg)
}

/// `rules_known_empty_tags` (5.5, D77): no tags is a known state: `has_none` matches a game with no
/// tags and `is_null` is false for it.
#[test]
fn rules_known_empty_tags() {
    let (fx, coop, rpg) = tags_fx();
    let mut q = fx.q();
    let r = fx.registry();
    assert_eq!(
        fx.set(&mut q, &r, &one("state.tag", "has_none", json!([coop]))),
        names(&["Other", "Untagged"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("state.tag", "is_null", json!(null))),
        Vec::<String>::new()
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("state.tag", "is_not_null", json!(null))),
        names(&["Other", "Tagged", "Untagged"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("state.tag", "has", json!(coop))),
        names(&["Tagged"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("state.tag", "has_all", json!([coop, rpg]))),
        Vec::<String>::new()
    );
}

/// `rules_none_unknown_hint_semantics` (D38): `none[play.total_seconds > 0]` skips unknown-playtime games;
/// `none[state.tag has X]` includes games with no tags.
#[test]
fn rules_none_unknown_hint_semantics() {
    let (mut fx, coop, _) = tags_fx();
    fx.add_game(&G::new(4, "Played", "wine"));
    fx.play_external(4, 600, None, "console");
    let mut q = fx.q();
    let r = fx.registry();
    let rule = json!({"none": [leaf("play.total_seconds", "gt", json!(0))]}).to_string();
    assert_eq!(fx.set(&mut q, &r, &rule), Vec::<String>::new());
    let rule = json!({"none": [leaf("play.total_seconds", "gt", json!(1000))]}).to_string();
    assert_eq!(fx.set(&mut q, &r, &rule), names(&["Played"]));
    let rule = json!({"none": [leaf("state.tag", "has", json!(coop))]}).to_string();
    assert_eq!(
        fx.set(&mut q, &r, &rule),
        names(&["Other", "Played", "Untagged"])
    );
}

fn custom_fx() -> (Fx, i64, i64) {
    let fx = Fx::new(&[
        G::new(1, "Yes", "wine"),
        G::new(2, "No", "wine"),
        G::new(3, "Blank", "wine"),
    ]);
    let flag = fx.custom_def("beaten-boss", "bool", &[]);
    fx.custom_num(1, flag, 1.0);
    fx.custom_num(2, flag, 0.0);
    let modes = fx.custom_def("modes", "multi_enum", &["Local", "Online"]);
    fx.custom_multi(1, modes, "Local");
    fx.custom_multi(1, modes, "Online");
    fx.custom_multi(2, modes, "Online");
    (fx, flag, modes)
}

/// `rules_unknown_bool_custom` (5.5): a custom bool with no row: `eq false` does not list it, `is_null`
/// does.
#[test]
fn rules_unknown_bool_custom() {
    let (fx, _, _) = custom_fx();
    let mut q = fx.q();
    let r = fx.registry();
    assert_eq!(
        fx.set(&mut q, &r, &one("custom.beaten-boss", "eq", json!(false))),
        names(&["No"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("custom.beaten-boss", "eq", json!(true))),
        names(&["Yes"])
    );
    assert_eq!(
        fx.set(
            &mut q,
            &r,
            &one("custom.beaten-boss", "is_null", json!(null))
        ),
        names(&["Blank"])
    );
}

/// `rules_unknown_set_custom` (5.5, 5.3 `Custom`): a multi_enum with no value rows is unknown, so
/// `has_none` does not list it and `is_null` does; clearing every value makes it unknown again (6.12).
#[test]
fn rules_unknown_set_custom() {
    let (fx, _, modes) = custom_fx();
    let mut q = fx.q();
    let r = fx.registry();
    assert_eq!(
        fx.set(
            &mut q,
            &r,
            &one("custom.modes", "has_none", json!(["Local"]))
        ),
        names(&["No"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("custom.modes", "is_null", json!(null))),
        names(&["Blank"])
    );
    fx.w.execute(
        "DELETE FROM custom_field_multi WHERE game_key = 'k2' AND field_id = ?1",
        [modes],
    )
    .unwrap();
    assert_eq!(
        fx.set(&mut q, &r, &one("custom.modes", "is_null", json!(null))),
        names(&["Blank", "No"])
    );
    assert_eq!(
        fx.set(
            &mut q,
            &r,
            &one("custom.modes", "has_none", json!(["Local"]))
        ),
        Vec::<String>::new()
    );
}

/// `rules_set_custom_multi` (10.8): the shape of `rules_set_field_genre` on `custom_field_multi`. The
/// group-by half is step 2 (5.7).
#[test]
fn rules_set_custom_multi() {
    let fx = Fx::new(&[
        G::new(1, "One", "wine"),
        G::new(2, "Two", "wine"),
        G::new(3, "Three", "wine"),
        G::new(4, "Four", "wine"),
    ]);
    let g = fx.custom_def("genre", "multi_enum", &["RPG", "Co-op"]);
    fx.custom_multi(1, g, "RPG");
    fx.custom_multi(1, g, "Co-op");
    fx.custom_multi(2, g, "RPG");
    // game 3: no row (unknown); game 4: no row either
    let mut q = fx.q();
    let r = fx.registry();
    assert_eq!(
        fx.set(
            &mut q,
            &r,
            &one("custom.genre", "has_all", json!(["RPG", "Co-op"]))
        ),
        names(&["One"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("custom.genre", "has", json!("RPG"))),
        names(&["One", "Two"])
    );
    assert_eq!(
        fx.set(
            &mut q,
            &r,
            &one("custom.genre", "has_none", json!(["Co-op"]))
        ),
        names(&["Two"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("custom.genre", "is_null", json!(null))),
        names(&["Four", "Three"])
    );
    // group-by repeats game 1 and puts the unknown games in "No value"
    assert_eq!(
        fx.groups(
            &mut q,
            &r,
            r#"{"all":[]}"#,
            "custom.genre",
            &ListOpts::default()
        ),
        gs(&[
            ("Co-op", &["One"]),
            ("RPG", &["One", "Two"]),
            (crate::query::NO_VALUE, &["Four", "Three"]),
        ])
    );
}

fn genre_def() -> FieldDef {
    FieldDef {
        id: "meta.genre".into(),
        label: "Genre".into(),
        ns: Ns::Meta,
        ty: FieldType::Set,
        source: Source::Members("meta.genre".into()),
        ops: FieldType::Set.default_ops(),
        facet: FacetKind::Values,
        sortable: false,
        groupable: true,
        known_empty: false,
        stale_gate: false,
        buckets: None,
        options: Vec::new(),
        since_api: (1, 2),
    }
}

/// `rules_set_field_genre` (10.8, D76): the compiler path of a metadata set field, registered by a test
/// registry. Arrays `["RPG","Co-op"]`, `["RPG"]`, `[]`, no row, the invalid text `RPG, Co-op`, 51 members
/// and a 201-character member. The group-by half is step 2 (5.7).
#[test]
fn rules_set_field_genre() {
    let games: Vec<G> = (1..=7)
        .map(|i| G::new(i, &format!("G{i}"), "wine"))
        .collect();
    let fx = Fx::new(&games);
    let fifty_one: Vec<String> = (0..51).map(|i| format!("m{i}")).collect();
    let long = "x".repeat(201);
    let vals: [(i64, Option<String>); 6] = [
        (1, Some(r#"["RPG","Co-op"]"#.into())),
        (2, Some(r#"["RPG"]"#.into())),
        (3, Some("[]".into())),
        (5, Some("RPG, Co-op".into())),
        (6, Some(serde_json::to_string(&fifty_one).unwrap())),
        (
            7,
            Some(serde_json::to_string(&["RPG", long.as_str()]).unwrap()),
        ),
    ];
    for (id, v) in &vals {
        fx.field_value(
            *id,
            "meta.genre",
            "lco.meta",
            v.as_deref(),
            None,
            false,
            None,
            1,
        );
    }
    let mut q = fx.q();
    let r = fx.registry_with(vec![genre_def()]);
    assert_eq!(
        fx.set(
            &mut q,
            &r,
            &one("meta.genre", "has_all", json!(["RPG", "Co-op"]))
        ),
        names(&["G1"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("meta.genre", "has_none", json!(["Co-op"]))),
        names(&["G2", "G3"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("meta.genre", "is_null", json!(null))),
        names(&["G4", "G5", "G6", "G7"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("meta.genre", "has", json!("RPG"))),
        names(&["G1", "G2"])
    );
    // group-by repeats game 1; the known empty game 3 and the unknown games 4 to 7 are "No value"
    assert_eq!(
        fx.groups(
            &mut q,
            &r,
            r#"{"all":[]}"#,
            "meta.genre",
            &ListOpts::default()
        ),
        gs(&[
            ("Co-op", &["G1"]),
            ("RPG", &["G1", "G2"]),
            (crate::query::NO_VALUE, &["G3", "G4", "G5", "G6", "G7"]),
        ])
    );
}

/// `rules_fold_contains` (D44, D79): `contains` finds `CAFÉ` with `café` and an NFD name with NFC, and
/// does not find `Café` with `cafe`; `starts_with` likewise.
#[test]
fn rules_fold_contains() {
    let fx = Fx::new(&[
        G::new(1, "CAFÉ RACER", "wine"),
        G::new(2, "Cafe\u{301} Noir", "wine"),
        G::new(3, "Cafe Plain", "wine"),
        G::new(4, "Le Café", "wine"),
    ]);
    let mut q = fx.q();
    let r = fx.registry();
    assert_eq!(
        fx.set(&mut q, &r, &one("core.name", "contains", json!("café"))),
        names(&["CAFÉ RACER", "Cafe\u{301} Noir", "Le Café"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("core.name", "contains", json!("cafe"))),
        names(&["Cafe Plain"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("core.name", "starts_with", json!("café"))),
        names(&["CAFÉ RACER", "Cafe\u{301} Noir"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("core.name", "starts_with", json!("cafe"))),
        names(&["Cafe Plain"])
    );
}

/// `rules_name_ops_fold_vs_exact` (D44, r28-RQ-6): `contains straße` finds `STRASSE` and an NFD `Café`
/// typed `café`; `eq` and `in` on `core.name`, `core.runner` and `core.platform` compare the bytes as
/// Lutris stores them (an NFD name stays NFD, case matters).
#[test]
fn rules_name_ops_fold_vs_exact() {
    let mut nfd = G::new(2, "Cafe\u{301}", "wine");
    nfd.platform = Some("Linux".into());
    let mut upper = G::new(3, "STRASSE 2", "Wine");
    upper.platform = Some("linux".into());
    let fx = Fx::new(&[G::new(1, "Straße", "wine"), nfd, upper]);
    let mut q = fx.q();
    let r = fx.registry();
    assert_eq!(
        fx.set(&mut q, &r, &one("core.name", "contains", json!("straße"))),
        names(&["STRASSE 2", "Straße"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("core.name", "contains", json!("café"))),
        names(&["Cafe\u{301}"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("core.name", "eq", json!("Café"))),
        Vec::<String>::new(),
        "NFC is not the stored NFD"
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("core.name", "eq", json!("Cafe\u{301}"))),
        names(&["Cafe\u{301}"])
    );
    assert_eq!(
        fx.set(
            &mut q,
            &r,
            &one("core.name", "in", json!(["straße", "Straße"]))
        ),
        names(&["Straße"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("core.runner", "eq", json!("wine"))),
        names(&["Cafe\u{301}", "Straße"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("core.runner", "in", json!(["Wine"]))),
        names(&["STRASSE 2"])
    );
    assert_eq!(
        fx.set(&mut q, &r, &one("core.platform", "eq", json!("linux"))),
        names(&["STRASSE 2"])
    );
}

fn cats_fx() -> (Fx, i64, i64) {
    let mut stale = G::new(5, "Stale", "wine");
    stale.cats_stale = true;
    let fx = Fx::new(&[
        G::new(1, "FavOnly", "wine"),
        G::new(2, "HiddenOnly", "wine"),
        G::new(3, "NoLink", "wine"),
        G::new(4, "FavAndRpg", "wine"),
        stale,
        G::new(6, "AllOnly", "wine"),
    ]);
    fx.category(1, "favorite");
    fx.category(2, ".hidden");
    fx.category(3, "all");
    let rpg = fx.category(10, "RPG");
    let x = fx.category(11, "X");
    fx.link(Some(1), Some(1));
    fx.link(Some(2), Some(2));
    fx.link(Some(4), Some(1));
    fx.link(Some(4), Some(10));
    fx.link(Some(5), Some(11)); // the reused id's old link
    fx.link(Some(6), Some(3));
    (fx, rpg, x)
}

/// `rules_uncategorized_reserved_links` (review 3, code-3): a game linked only to `favorite` (or `all`)
/// is uncategorized, one linked only to `.hidden` is not, one with no link is, one linked to `favorite`
/// and `RPG` is not; after the copies the query reads no pga page.
#[test]
fn rules_uncategorized_reserved_links() {
    let (fx, _, _) = cats_fx();
    let mut q = fx.q();
    let r = fx.registry();
    let rule = one("lutris.uncategorized", "eq", json!(true));
    let opts = ListOpts {
        show_hidden: true,
        ..ListOpts::default()
    };
    let mut got = fx.list_with(&mut q, &r, &rule, opts.clone());
    got.sort();
    assert_eq!(got, names(&["AllOnly", "FavOnly", "NoLink"]));
    let c = fx.compile_on(&q, &r, &rule);
    assert!(!c.expr.contains("pga."), "{}", c.expr);
    // Lutris holds pga.db locked for writing (rollback journal: no reader may start): a query that
    // touched a pga page would wait the 5 s busy timeout and fail
    fx.lutris.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let clock: std::sync::Arc<dyn crate::conn::Clock> =
        std::sync::Arc::new(crate::conn::SystemClock::new());
    let t = std::time::Instant::now();
    let out = q.run(&c, &opts, &clock).unwrap();
    assert!(
        t.elapsed() < std::time::Duration::from_secs(4),
        "the query waited for pga.db"
    );
    fx.lutris.execute_batch("COMMIT").unwrap();
    assert!(
        matches!(out, crate::conn::Outcome::Rows { ref keys, .. } if keys.len() == 3),
        "{out:?}"
    );
}

/// `rules_stale_cats_unknown` (D64, D77): a game with `cats_stale = 1` whose reused id has link rows:
/// `lutris.uncategorized eq true`, `lutris.category has_none [X]` and `none [lutris.category has X]` do
/// not list it, `is_null` lists it. (Lists use the Hidden view for it, since a stale game is in no other
/// list; the group-by half is step 2.)
#[test]
fn rules_stale_cats_unknown() {
    let (fx, rpg, x) = cats_fx();
    let q = fx.q();
    let mut q = q;
    q.refresh(1).unwrap();
    let r = fx.registry();
    let tri = |rule: &str| {
        let c = fx.compile_on(&q, &r, rule);
        q.tristate(&c).unwrap()[&key(5)]
    };
    assert_eq!(tri(&one("lutris.uncategorized", "eq", json!(true))), None);
    assert_eq!(tri(&one("lutris.uncategorized", "eq", json!(false))), None);
    assert_eq!(tri(&one("lutris.category", "has_none", json!([x]))), None);
    assert_eq!(
        tri(&one("lutris.category", "has", json!(x))),
        None,
        "the old game's link is not shown"
    );
    assert_eq!(
        tri(&json!({"none": [leaf("lutris.category", "has", json!(x))]}).to_string()),
        None
    );
    assert_eq!(
        tri(&one("lutris.category", "is_null", json!(null))),
        Some(true)
    );
    assert_eq!(
        tri(&one("lutris.category", "is_not_null", json!(null))),
        Some(false)
    );
    assert_eq!(tri(&one("lutris.favourite", "eq", json!(false))), None);
    assert_eq!(
        tri(&one("lutris.hidden", "is_null", json!(null))),
        Some(true)
    );
    // a fresh game is known: has_none [X] true, is_null false
    let c = fx.compile_on(&q, &r, &one("lutris.category", "has_none", json!([x, rpg])));
    assert_eq!(q.tristate(&c).unwrap()[&key(3)], Some(true));
    // and the stale game is in no list but the Hidden view
    let mut q2 = fx.q();
    let every = fx.set(&mut q2, &r, r#"{"all":[]}"#);
    assert!(!every.contains(&"Stale".to_string()));
    let clock: std::sync::Arc<dyn crate::conn::Clock> =
        std::sync::Arc::new(crate::conn::SystemClock::new());
    let crate::conn::Outcome::Rows { keys, .. } = q2.run_hidden(&clock).unwrap() else {
        panic!()
    };
    assert_eq!(fx.names_of(&keys), ["HiddenOnly", "Stale"]);
    // group-by category: no group holds the stale game, not even the one its reused id links to
    let shown = ListOpts {
        show_hidden: true,
        ..ListOpts::default()
    };
    let g = fx.grouped(&mut q2, &r, r#"{"all":[]}"#, "lutris.category", &shown);
    assert!(!fx.names_of(&g.keys).contains(&"Stale".to_string()));
    assert!(g.groups.iter().all(|x| !x.keys.contains(&key(5))));
}

/// `rules_temp_tables_dirty_links` (5.4): a duplicate favourite row, a NULL `game_id`, a NULL
/// `category_id`, a link to a missing category and to a missing game: the copy succeeds, `t_fav` has the
/// game once, the category rule does not double.
#[test]
fn rules_temp_tables_dirty_links() {
    let fx = Fx::new(&[G::new(1, "Fav", "wine"), G::new(2, "Rpg", "wine")]);
    fx.category(1, "favorite");
    let rpg = fx.category(10, "RPG");
    fx.link(Some(1), Some(1));
    fx.link(Some(1), Some(1));
    fx.link(None, Some(1));
    fx.link(Some(2), None);
    fx.link(Some(2), Some(10));
    fx.link(Some(2), Some(10));
    fx.link(Some(2), Some(999)); // no such category
    fx.link(Some(777), Some(10)); // no such game
    let mut q = fx.q();
    assert_eq!(q.refresh(1).unwrap(), crate::conn::Refresh::Rebuilt);
    let n = |sql: &str| -> i64 { q.conn().query_row(sql, [], |r| r.get(0)).unwrap() };
    assert_eq!(n("SELECT COUNT(*) FROM t_fav"), 1);
    assert_eq!(
        n("SELECT COUNT(*) FROM t_link WHERE game_id = 2 AND cat_id = 10"),
        1
    );
    assert_eq!(n("SELECT COUNT(*) FROM t_link"), 4);
    let r = fx.registry();
    assert_eq!(
        fx.list(&mut q, &r, &one("lutris.category", "has", json!(rpg))),
        ["Rpg"]
    );
    assert_eq!(
        fx.list(&mut q, &r, &one("lutris.favourite", "eq", json!(true))),
        ["Fav"]
    );
}

/// `rules_uninstalled_kept_not_listed` (review 3, requests-2): an uninstalled game (`installed = 0`,
/// `runner = ''`) and a row with `installed` NULL are in `t_game` and `v_game` with their links, and no
/// list holds them; an installed game with an empty runner is skipped at load. (The tab, facet, group and
/// Runner "Unknown" counts are step 2, 5.7.)
#[test]
fn rules_uninstalled_kept_not_listed() {
    let mut null_installed = G::new(3, "NullInstalled", "wine");
    null_installed.installed = None;
    let mut no_runner = G::new(4, "NoRunner", "");
    no_runner.installed = Some(1);
    let fx = Fx::new(&[
        G::new(1, "Installed", "wine"),
        G::new(2, "Gone", "wine").uninstalled(),
        null_installed,
        no_runner,
    ]);
    let rpg = fx.category(10, "RPG");
    for g in 1..=3 {
        fx.link(Some(g), Some(10));
    }
    let mut q = fx.q();
    let r = fx.registry();
    assert_eq!(fx.list(&mut q, &r, r#"{"all":[]}"#), ["Installed"]);
    assert_eq!(
        fx.list(&mut q, &r, &one("lutris.category", "has", json!(rpg))),
        ["Installed"]
    );
    assert_eq!(
        fx.list(&mut q, &r, &one("core.runner", "is_null", json!(null))),
        Vec::<String>::new()
    );
    let keys: Vec<String> = q
        .conn()
        .prepare("SELECT game_key FROM v_game ORDER BY game_key")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(
        keys,
        [key(1), key(2), key(3)],
        "kept for their keys; no runner and installed: skipped"
    );
    let links: i64 = q
        .conn()
        .query_row("SELECT COUNT(*) FROM t_link WHERE cat_id = 10", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(links, 3);
    let runner: Option<String> = q
        .conn()
        .query_row("SELECT runner FROM v_game WHERE game_key = 'k2'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(
        runner, None,
        "the blank runner of an uninstalled game is unknown"
    );
    // no tab count, facet count, group or Runner "Unknown" count holds them
    q.refresh(fx.identity_gen).unwrap();
    for hidden in [false, true] {
        let counts = q.collection_counts(hidden).unwrap();
        assert_eq!((counts.all, counts.categories.get(&rpg)), (1, Some(&1)));
        let o = ListOpts {
            show_hidden: hidden,
            ..ListOpts::default()
        };
        let f = fx.facets(
            &mut q,
            &r,
            r#"{"all":[]}"#,
            &["core.runner", "lutris.category"],
            &o,
        );
        assert_eq!(
            facet_rows(&f[0]),
            [("wine".to_string(), 1), ("?".to_string(), 0)]
        );
        assert_eq!(facet_rows(&f[1]), [("RPG".to_string(), 1)]);
        assert_eq!(
            fx.groups(&mut q, &r, r#"{"all":[]}"#, "core.runner", &o),
            gs(&[("wine", &["Installed"])])
        );
    }
}

/// `rules_survive_tag_rename` and `rules_survive_category_rename` (D46): a preset, a playlist and a badge
/// rule that name a tag or a category keep matching after a rename (rules hold ids).
#[test]
fn rules_survive_tag_rename() {
    let (fx, coop, _) = tags_fx();
    let rule = one("state.tag", "has", json!(coop));
    let stored = stored_three(&fx, &rule);
    fx.w.execute(
        "UPDATE tag SET name = 'Couch co-op', name_fold = 'couch co-op' WHERE id = ?1",
        [coop],
    )
    .unwrap();
    let mut q = fx.q();
    let r = fx.registry();
    for text in stored {
        assert_eq!(fx.list(&mut q, &r, &text), ["Tagged"]);
    }
}

#[test]
fn rules_survive_category_rename() {
    let fx = Fx::new(&[G::new(1, "In", "wine"), G::new(2, "Out", "wine")]);
    let rpg = fx.category(10, "RPG");
    fx.link(Some(1), Some(10));
    let rule = one("lutris.category", "has", json!(rpg));
    let stored = stored_three(&fx, &rule);
    fx.lutris
        .execute(
            "UPDATE categories SET name = 'Role-playing' WHERE id = 10",
            [],
        )
        .unwrap();
    fx.w.execute(
        "UPDATE console_category SET name = 'Role-playing', lutris_name = 'Role-playing', name_fold = 'role-playing' WHERE id = ?1",
        [rpg],
    )
    .unwrap();
    let mut q = fx.q();
    let r = fx.registry();
    for text in stored {
        assert_eq!(fx.list(&mut q, &r, &text), ["In"]);
    }
}

/// Store one rule as a preset, a smart playlist and a badge rule; return the three stored texts.
fn stored_three(fx: &Fx, rule: &str) -> Vec<String> {
    fx.w.execute(
        "INSERT INTO filter_preset (name, rules) VALUES ('p', ?1)",
        [rule],
    )
    .unwrap();
    fx.w.execute(
        "INSERT INTO playlist (name, kind, rules) VALUES ('s', 'smart', ?1)",
        [rule],
    )
    .unwrap();
    fx.w.execute(
        "INSERT INTO badge_def (key, label, rule, source) VALUES ('b', 'B', ?1, 'user')",
        [rule],
    )
    .unwrap();
    ["filter_preset", "playlist"]
        .iter()
        .map(|t| {
            fx.w.query_row(
                &format!("SELECT rules FROM {t} ORDER BY id DESC LIMIT 1"),
                [],
                |r| r.get(0),
            )
            .unwrap()
        })
        .chain(std::iter::once(
            fx.w.query_row("SELECT rule FROM badge_def WHERE key = 'b'", [], |r| {
                r.get(0)
            })
            .unwrap(),
        ))
        .collect()
}

/// `rules_custom_field_delete_missing` (5.6): deleting a custom field definition makes the nodes that
/// name it `missing` (NULL: it matches nothing, also inside `none`); the stored rule is not changed.
#[test]
fn rules_custom_field_delete_missing() {
    let fx = Fx::new(&[G::new(1, "Hard", "wine"), G::new(2, "Easy", "wine")]);
    let d = fx.custom_def("difficulty", "number", &[]);
    fx.custom_num(1, d, 9.0);
    fx.custom_num(2, d, 2.0);
    let rule = one("custom.difficulty", "gt", json!(5));
    fx.w.execute(
        "INSERT INTO playlist (name, kind, rules) VALUES ('hard', 'smart', ?1)",
        [&rule],
    )
    .unwrap();
    let mut q = fx.q();
    assert_eq!(fx.list(&mut q, &fx.registry(), &rule), ["Hard"]);
    fx.w.execute("DELETE FROM custom_field_def WHERE id = ?1", [d])
        .unwrap();
    let r = fx.registry();
    let c = fx.compile_on(&q, &r, &rule);
    assert_eq!(c.diags.len(), 1);
    assert_eq!(c.diags[0].kind, crate::compile::DiagKind::Missing);
    assert_eq!(c.diags[0].message, crate::text::MISSING);
    assert_eq!(fx.list(&mut q, &r, &rule), Vec::<String>::new());
    let none_rule = json!({"none": [leaf("custom.difficulty", "gt", json!(5))]}).to_string();
    assert_eq!(
        fx.list(&mut q, &r, &none_rule),
        Vec::<String>::new(),
        "missing never widens a none"
    );
    let after: String =
        fx.w.query_row("SELECT rules FROM playlist WHERE name = 'hard'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(after, rule, "the stored JSON is untouched");
}
