//! Where rules are used (5.8): badges, smart playlists, presets, and the rule editor's view (6.10).

use super::fixture::*;
use crate::badges::{BadgeSpec, CORE_KEYS, CORE_SOURCE, MAX_EXT_BADGES, check_badge_rule};
use crate::compile::DiagKind;
use crate::conn::{ListOpts, Outcome, QueryConn};
use crate::ids::Names;
use crate::preset::FilterState;
use crate::registry::testing::decl;
use crate::sort::Sort;
use crate::view::{NONE_HINT, view};
use rusqlite::params;
use serde_json::json;
use std::collections::HashSet;

const ALL: &str = r#"{"all":[]}"#;

/// The badge definitions of state.db (0002 seeds with 0005's values), as data's `badge_defs` gives them.
pub(super) fn badge_defs(fx: &Fx) -> Vec<BadgeSpec> {
    let mut st = fx
        .w
        .prepare(
            "SELECT key, label, icon, kind, tone, importance, scope, enabled, description, source, rule
             FROM badge_def ORDER BY id",
        )
        .unwrap();
    st.query_map([], |r| {
        Ok(BadgeSpec {
            key: r.get(0)?,
            label: r.get(1)?,
            icon: r.get(2)?,
            kind: r.get(3)?,
            tone: r.get(4)?,
            importance: r.get(5)?,
            scope: r.get(6)?,
            enabled: r.get::<_, i64>(7)? != 0,
            description: r.get(8)?,
            source: r.get(9)?,
            rule: r.get(10)?,
        })
    })
    .unwrap()
    .map(Result::unwrap)
    .collect()
}

fn badge_keys(
    fx: &Fx,
    q: &mut QueryConn,
    defs: &[BadgeSpec],
    running: &HashSet<String>,
    ids: &[i64],
) -> std::collections::BTreeMap<String, Vec<crate::badges::Badge>> {
    let window: Vec<String> = ids.iter().map(|i| key(*i)).collect();
    q.refresh(fx.identity_gen).unwrap();
    q.badges(
        &window,
        defs,
        running,
        &fx.registry(),
        fx.ext.as_ref(),
        fx.now,
    )
    .unwrap()
}

/// `badges_source_table` (5.8, D24, D85): one row per core badge. With its source known and true the badge
/// is present; with the source NULL or unknown (stale categories, no `installed_at`, no tracker state, no
/// status, no achievement row) it is absent; `new` is absent for 15 days and present for 13; every core
/// badge has `source` "core"; badges come in `importance` order; a disabled badge is absent.
#[test]
fn badges_source_table() {
    let mut stale_fav = G::new(2, "StaleFav", "wine");
    stale_fav.cats_stale = true;
    let mut stale_hid = G::new(5, "StaleHid", "wine");
    stale_hid.cats_stale = true;
    let at = |g: G, t: Option<i64>| G {
        installed_at: t,
        ..g
    };
    let fx = Fx::new(&[
        G::new(1, "Fav", "wine"),
        stale_fav,
        G::new(3, "Plain", "wine"),
        G::new(4, "Hid", "wine"),
        stale_hid,
        at(G::new(6, "New13", "wine"), Some(NOW - 13 * 86_400)),
        at(G::new(7, "Old15", "wine"), Some(NOW - 15 * 86_400)),
        at(G::new(8, "NoDate", "wine"), None),
        G::new(9, "Done", "wine"),
        G::new(10, "Busy", "wine"),
        G::new(11, "Ach", "wine"),
        G::new(12, "Gone", "wine").uninstalled(),
    ]);
    for id in [1, 2] {
        fx.favourite(id);
    }
    for id in [4, 5] {
        fx.hide(id);
    }
    fx.status(9, "beaten");
    fx.status(10, "playing");
    fx.w.execute(
        "INSERT INTO achievement_summary (game_key, unlocked, total, source, fetched_at) VALUES (?1, 3, 10, 'steam', 1)",
        params![key(11)],
    )
    .unwrap();
    let mut q = fx.q();
    let defs = badge_defs(&fx);
    let core: Vec<&str> = defs
        .iter()
        .filter(|d| d.source == CORE_SOURCE)
        .map(|d| d.key.as_str())
        .collect();
    assert_eq!(core.len(), 7);
    let running: HashSet<String> = [key(3)].into();
    let all: Vec<i64> = (1..=12).collect();
    let got = badge_keys(&fx, &mut q, &defs, &running, &all);
    let has = |id: i64, badge: &str| {
        got.get(&key(id))
            .is_some_and(|v| v.iter().any(|b| b.key == badge))
    };
    let table: [(&str, &[i64], &[i64]); 7] = [
        ("installed", &[1, 3], &[12]),
        ("favourite", &[1], &[2, 3]),
        ("running", &[3], &[1, 9]),
        ("hidden", &[4], &[5, 3]),
        ("new", &[6], &[7, 8]),
        ("completed", &[9], &[10, 3]),
        ("achievements", &[11], &[3]),
    ];
    assert_eq!(
        table.iter().map(|r| r.0).collect::<Vec<_>>(),
        CORE_KEYS,
        "one row per core badge"
    );
    for (badge, present, absent) in table {
        for id in present {
            assert!(has(*id, badge), "{badge} on game {id}");
        }
        for id in absent {
            assert!(!has(*id, badge), "no {badge} on game {id}");
        }
    }
    for b in got.values().flatten() {
        assert_eq!(
            b.source, CORE_SOURCE,
            "{}: a core badge's source is core",
            b.key
        );
    }
    let order: Vec<&str> = got[&key(1)].iter().map(|b| b.key.as_str()).collect();
    assert_eq!(order, ["favourite", "installed"], "importance 70, then 40");
    let order: Vec<&str> = got[&key(3)].iter().map(|b| b.key.as_str()).collect();
    assert_eq!(order, ["running", "installed"], "importance 90, then 40");
    assert_eq!(got[&key(1)][0].scope, "both");
    assert_eq!(
        got[&key(6)].iter().find(|b| b.key == "new").unwrap().label,
        "Recently installed"
    );
    // a disabled badge is absent; a game outside the window has none
    let mut off = defs.clone();
    off.iter_mut()
        .filter(|d| d.key == "favourite")
        .for_each(|d| d.enabled = false);
    let got = badge_keys(&fx, &mut q, &off, &running, &[1, 4]);
    assert!(got[&key(1)].iter().all(|b| b.key != "favourite"));
    assert!(!got.contains_key(&key(3)), "game 3 is not in the window");
}

/// The declarative badges of an extension (8.2): a rule that is a known true shows the badge (key
/// `<ext>/<key>`, source the extension), after every core badge whatever its importance; a rule naming
/// another extension's field and a badge without a rule are never shown; at most 20 per extension.
#[test]
fn declarative_badges_follow_core_and_their_limits() {
    let fx = Fx::new(&[G::new(1, "Gold", "wine"), G::new(2, "NoData", "wine")]);
    fx.ext
        .fields
        .lock()
        .unwrap()
        .push(decl("lco.demo", "x.lco.demo.tier", "tier", true));
    fx.ext
        .fields
        .lock()
        .unwrap()
        .push(decl("lco.other", "x.lco.other.tier", "tier", true));
    fx.ext.set_prio(&[("lco.demo", 50), ("lco.other", 50)]);
    fx.field_value(
        1,
        "x.lco.other.tier",
        "lco.other",
        Some("gold"),
        None,
        false,
        None,
        1,
    );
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
    let mut q = fx.q();
    let mut defs = badge_defs(&fx);
    let ext = |key: &str, rule: Option<&str>, importance: i64| BadgeSpec {
        key: key.into(),
        label: key.into(),
        icon: String::new(),
        kind: "flag".into(),
        tone: "good".into(),
        importance,
        scope: "both".into(),
        enabled: true,
        description: String::new(),
        source: "lco.demo".into(),
        rule: rule.map(str::to_string),
    };
    let gold = r#"{"all":[{"field":"x.lco.demo.tier","op":"in","value":["gold"]}]}"#;
    defs.push(ext("verified", Some(gold), 100));
    defs.push(ext("nosource", None, 100));
    defs.push(ext(
        "foreign",
        // a known true on another extension's field: never shown
        Some(r#"{"all":[{"field":"x.lco.other.tier","op":"in","value":["gold"]}]}"#),
        100,
    ));
    let got = badge_keys(&fx, &mut q, &defs, &HashSet::new(), &[1, 2]);
    let keys: Vec<&str> = got[&key(1)].iter().map(|b| b.key.as_str()).collect();
    assert_eq!(keys, ["installed", "lco.demo/verified"], "core first");
    assert_eq!(got[&key(1)][1].source, "lco.demo");
    assert_eq!(
        got[&key(2)]
            .iter()
            .map(|b| b.key.as_str())
            .collect::<Vec<_>>(),
        ["installed"],
        "no data: unknown, no badge"
    );
    assert!(check_badge_rule("lco.demo", gold).is_ok());
    assert!(
        check_badge_rule(
            "lco.demo",
            r#"{"all":[{"field":"x.other.a","op":"is_null"}]}"#
        )
        .is_err()
    );
    assert!(
        check_badge_rule(
            "lco.demo",
            r#"{"any":[{"field":"custom.x","op":"is_null"}]}"#
        )
        .is_err()
    );
    assert!(check_badge_rule("lco.demo", "not json").is_err());
    // 21 badges of one extension: only the first 20 are evaluated
    let mut many = badge_defs(&fx);
    for i in 0..=MAX_EXT_BADGES {
        many.push(ext(&format!("b{i:02}"), Some(gold), 50));
    }
    let got = badge_keys(&fx, &mut q, &many, &HashSet::new(), &[1]);
    let n = got[&key(1)]
        .iter()
        .filter(|b| b.source == "lco.demo")
        .count();
    assert_eq!(n, MAX_EXT_BADGES);
    // RU-22 (verification 2, p4-rules-v2-spec-3): a definition with no rule is never evaluated and is not
    // counted; a refused rule is counted. 20 rule-less definitions, then one with a rule: shown
    let mut ruleless = badge_defs(&fx);
    for i in 0..MAX_EXT_BADGES {
        ruleless.push(ext(&format!("def{i:02}"), None, 50));
    }
    ruleless.push(ext("the21st", Some(gold), 50));
    let got = badge_keys(&fx, &mut q, &ruleless, &HashSet::new(), &[1]);
    let shown: Vec<&str> = got[&key(1)]
        .iter()
        .filter(|b| b.source == "lco.demo")
        .map(|b| b.key.as_str())
        .collect();
    assert_eq!(
        shown,
        ["lco.demo/the21st"],
        "rule-less definitions do not count"
    );
    // 20 refused rules, then one that is allowed: past the 20, not evaluated
    let mut refused = badge_defs(&fx);
    for i in 0..MAX_EXT_BADGES {
        refused.push(ext(
            &format!("bad{i:02}"),
            Some(r#"{"all":[{"field":"custom.x","op":"is_null"}]}"#),
            50,
        ));
    }
    refused.push(ext("late", Some(gold), 50));
    let got = badge_keys(&fx, &mut q, &refused, &HashSet::new(), &[1]);
    assert!(
        got[&key(1)].iter().all(|b| b.source != "lco.demo"),
        "a refused rule counts toward the 20"
    );
    // nested extension ids (verification 2, p4-rules-v2-defects-4): a field name has no dot, so for the
    // extension `lco` the field `x.lco.demo.tier` is the extension `lco.demo`'s, not its own
    let nested = r#"{"all":[{"field":"x.lco.demo.tier","op":"in","value":["gold"]}]}"#;
    assert!(check_badge_rule("lco", nested).is_err());
    assert!(check_badge_rule("lco.demo", nested).is_ok());
    assert!(
        check_badge_rule(
            "acme",
            r#"{"all":[{"field":"x.acme.tracker.secret","op":"is_null"}]}"#
        )
        .is_err()
    );
    assert!(
        check_badge_rule(
            "acme",
            r#"{"all":[{"field":"x.acme.score","op":"is_null"}]}"#
        )
        .is_ok()
    );
    assert!(
        check_badge_rule("acme", r#"{"all":[{"field":"x.acme.","op":"is_null"}]}"#).is_err(),
        "no field name"
    );
    let mut outer = badge_defs(&fx);
    outer.push(BadgeSpec {
        source: "lco".into(),
        ..ext("peek", Some(nested), 50)
    });
    let got = badge_keys(&fx, &mut q, &outer, &HashSet::new(), &[1]);
    assert!(
        got[&key(1)].iter().all(|b| b.source != "lco"),
        "the extension lco may not read lco.demo's field"
    );
    // verification 3 (p4-rules-v3-defects-1): the field tables fail to build for the window. The badges
    // whose rule reads them are absent; the core badges (favourite, running) and an extension badge that
    // reads no lazy table stay, and the build is tried once per call, not once per badge
    fx.favourite(1);
    fx.field_value(
        2,
        "x.lco.demo.tier",
        "lco.demo",
        Some("gold"),
        None,
        false,
        None,
        2,
    );
    let mut mixed = badge_defs(&fx);
    mixed.push(ext("verified", Some(gold), 100));
    mixed.push(ext("verified2", Some(gold), 90));
    mixed.push(ext(
        "onwine",
        Some(r#"{"all":[{"field":"core.runner","op":"eq","value":"wine"}]}"#),
        10,
    ));
    let running: HashSet<String> = [key(2)].into_iter().collect();
    let tries = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen = std::sync::Arc::clone(&tries);
    q.hook = Some(Box::new(move |s, _| {
        if s == crate::conn::Stage::Field(2) {
            seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Err("disk I/O error".to_string())
        } else {
            Ok(())
        }
    }));
    q.refresh(fx.identity_gen).unwrap();
    let got = q
        .badges(
            &[key(1), key(2)],
            &mixed,
            &running,
            &fx.registry(),
            fx.ext.as_ref(),
            fx.now,
        )
        .expect("a failed extension build keeps the window's other badges");
    let keys_of = |got: &std::collections::BTreeMap<String, Vec<crate::badges::Badge>>, id| {
        got[&key(id)]
            .iter()
            .map(|b| b.key.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        keys_of(&got, 1),
        ["favourite", "installed", "lco.demo/onwine"],
        "core badges and the badge with no lazy table"
    );
    assert_eq!(
        keys_of(&got, 2),
        ["running", "installed", "lco.demo/onwine"]
    );
    assert_eq!(
        tries.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "one try of the build per call"
    );
    // the next window builds again
    q.hook = None;
    let got = badge_keys(&fx, &mut q, &mixed, &running, &[1, 2]);
    assert_eq!(
        keys_of(&got, 2),
        [
            "running",
            "installed",
            "lco.demo/verified",
            "lco.demo/verified2",
            "lco.demo/onwine"
        ]
    );
}

/// Verification 3 (p4-rules-v3-defects-1): a field-table build that runs over the 2 s limit for an
/// extension badge is the same as a failed one: that badge is absent, the core badges stay, the build is
/// tried once in the call (not 2 s per badge), and the next call builds again. 100 games, so the build runs
/// well over the 1000 steps between two looks at the clock (as `build_limit_2s_keeps_old_tables`).
#[test]
fn declarative_badges_skip_a_build_over_the_limit() {
    use super::dates_play::HandClock;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    let games: Vec<G> = (1..=100)
        .map(|i| G::new(i, &format!("Game {i}"), "wine"))
        .collect();
    let fx = Fx::new(&games);
    fx.ext
        .fields
        .lock()
        .unwrap()
        .push(decl("lco.demo", "x.lco.demo.tier", "tier", true));
    fx.ext.set_prio(&[("lco.demo", 50)]);
    for i in 1..=100 {
        fx.field_value(
            i,
            "x.lco.demo.tier",
            "lco.demo",
            Some("gold"),
            None,
            false,
            None,
            1,
        );
    }
    fx.favourite(1);
    let gold = r#"{"all":[{"field":"x.lco.demo.tier","op":"in","value":["gold"]}]}"#;
    let mut defs = badge_defs(&fx);
    for k in ["gold", "gold2"] {
        defs.push(BadgeSpec {
            key: k.into(),
            label: k.into(),
            icon: String::new(),
            kind: "flag".into(),
            tone: "good".into(),
            importance: 10,
            scope: "both".into(),
            enabled: true,
            description: String::new(),
            source: "lco.demo".into(),
            rule: Some(gold.into()),
        });
    }
    let mut q = fx.q();
    let ms = Arc::new(AtomicU64::new(0));
    q.build_clock = Arc::new(HandClock(Arc::clone(&ms)));
    let tries = Arc::new(AtomicUsize::new(0));
    let (jump, seen) = (Arc::clone(&ms), Arc::clone(&tries));
    q.hook = Some(Box::new(move |s, _| {
        if s == crate::conn::Stage::Field(2) {
            seen.fetch_add(1, Ordering::SeqCst);
            jump.fetch_add(2100, Ordering::SeqCst);
        }
        Ok(())
    }));
    q.refresh(fx.identity_gen).unwrap();
    let running: HashSet<String> = [key(2)].into_iter().collect();
    let window = [key(1), key(2)];
    let got = q
        .badges(
            &window,
            &defs,
            &running,
            &fx.registry(),
            fx.ext.as_ref(),
            fx.now,
        )
        .expect("a build over the limit keeps the window's other badges");
    let keys = |got: &std::collections::BTreeMap<String, Vec<crate::badges::Badge>>, id| {
        got[&key(id)]
            .iter()
            .map(|b| b.key.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(keys(&got, 1), ["favourite", "installed"]);
    assert_eq!(keys(&got, 2), ["running", "installed"]);
    assert_eq!(tries.load(Ordering::SeqCst), 1, "one try per call");
    assert_eq!(q.stats().field_builds, 0, "no build counted");
    // the next call builds again (under the limit now)
    q.hook = None;
    let got = q
        .badges(
            &window,
            &defs,
            &running,
            &fx.registry(),
            fx.ext.as_ref(),
            fx.now,
        )
        .unwrap();
    assert_eq!(
        keys(&got, 1),
        ["favourite", "installed", "lco.demo/gold", "lco.demo/gold2"]
    );
    assert_eq!(q.stats().field_builds, 1);
}

fn playlist(fx: &Fx, rules: &str, sort: &str, limit: Option<i64>) -> i64 {
    fx.w.execute(
        "INSERT INTO playlist (name, kind, rules, sort, limit_n, pinned, created_at) VALUES ('P', 'smart', ?1, ?2, ?3, 1, 1)",
        params![rules, sort, limit],
    )
    .unwrap();
    fx.w.last_insert_rowid()
}

fn stored_playlist(fx: &Fx, id: i64) -> (String, String, Option<i64>) {
    fx.w.query_row(
        "SELECT rules, sort, limit_n FROM playlist WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .unwrap()
}

fn eval(fx: &Fx, q: &mut QueryConn, id: i64) -> (crate::Compiled, Vec<String>, bool) {
    let (rules, sort, limit) = stored_playlist(fx, id);
    let r = fx.registry();
    let (c, out) = q
        .smart_playlist(
            &rules,
            &sort,
            limit,
            &r,
            fx.ext.as_ref(),
            fx.identity_gen,
            fx.now,
            false,
            &clock(),
        )
        .unwrap();
    let Outcome::Rows { keys, more } = out else {
        panic!("too slow")
    };
    (c, fx.names_of(&keys), more)
}

/// `rules_playlist_smart_eval` (5.8, D37): a smart playlist is evaluated from its stored rule, in its
/// stored order, cut at `limit_n` (with `more`), never stored as member rows; `limit_n` 0 or none is no
/// limit; its count is one query and equals the length of its list: with `limit_n` the count is cut the
/// same way (5.7: a count and the cards of a tab agree; verification 1).
#[test]
fn rules_playlist_smart_eval() {
    let fx = Fx::new(&[
        G::new(1, "A", "wine").play(1.0, Some(NOW - 100)),
        G::new(2, "B", "wine").play(5.0, Some(NOW - 100)),
        G::new(3, "C", "wine").play(10.0, Some(NOW - 100)),
        G::new(4, "D", "wine"),
        G::new(5, "E", "steam")
            .service("steam")
            .play(50.0, Some(NOW - 100)),
        G::new(6, "F", "wine").play(2.0, Some(NOW - 100)),
    ]);
    let rule = one("play.total_seconds", "ge", json!(3600));
    let sort = Sort::new("play.total_seconds", true).to_json();
    let limited = playlist(&fx, &rule, &sort, Some(3));
    let unlimited = playlist(&fx, &rule, &sort, Some(0));
    let none = playlist(&fx, &rule, "{}", None);
    let mut q = fx.q();
    assert_eq!(
        eval(&fx, &mut q, limited).1,
        ["C", "B", "F"],
        "its sort, cut at limit_n"
    );
    assert!(eval(&fx, &mut q, limited).2, "more");
    assert_eq!(eval(&fx, &mut q, unlimited).1, ["C", "B", "F", "A"]);
    assert!(!eval(&fx, &mut q, unlimited).2);
    assert_eq!(
        eval(&fx, &mut q, none).1,
        ["A", "B", "C", "F"],
        "{{}} is the name order"
    );
    let r = fx.registry();
    let c = q
        .prepare(&rule, &r, fx.ext.as_ref(), 1, fx.now, &ListOpts::default())
        .unwrap();
    assert_eq!(
        q.count(&c, &ListOpts::default(), &clock()).unwrap().done(),
        Some(4)
    );
    let limited_to = |n| ListOpts {
        limit: Some(n),
        ..ListOpts::default()
    };
    assert_eq!(
        q.count(&c, &limited_to(3), &clock()).unwrap().done(),
        Some(3),
        "limit_n 3 lists 3 of the 4"
    );
    assert_eq!(
        q.count(&c, &limited_to(10), &clock()).unwrap().done(),
        Some(4)
    );
    // grouped, a playlist shows the games of its list and its count, not every match (verification 2):
    // a scalar field, and a set field where one game is in two groups
    let x = fx.tag("x");
    let y = fx.tag("y");
    for (g, t) in [(3, x), (2, x), (6, x), (3, y), (1, y)] {
        fx.tag_game(g, t);
    }
    let ordered = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
    let by_playtime = |limit| ListOpts {
        limit,
        sort: Some(Sort::new("play.total_seconds", true).resolve(&r)),
        ..ListOpts::default()
    };
    /// (each section's title and games, the union, `more`)
    type Shape = (Vec<(String, Vec<String>)>, Vec<String>, bool);
    let shape = |g: &crate::query::Grouped| -> Shape {
        (
            g.groups
                .iter()
                .map(|s| (s.title.clone(), fx.names_of(&s.keys)))
                .collect(),
            fx.names_of(&g.keys),
            g.more,
        )
    };
    let two = by_playtime(Some(2));
    let c = q
        .prepare(&rule, &r, fx.ext.as_ref(), 1, fx.now, &two)
        .unwrap();
    let Outcome::Rows { keys: listed, .. } = q.run(&c, &two, &clock()).unwrap() else {
        panic!("too slow")
    };
    assert_eq!(fx.names_of(&listed), ["C", "B"]);
    assert_eq!(q.count(&c, &two, &clock()).unwrap().done(), Some(2));
    let by_runner = fx.grouped(&mut q, &r, &rule, "core.runner", &two);
    assert_eq!(
        shape(&by_runner),
        (
            vec![("wine".to_string(), ordered(&["C", "B"]))],
            ordered(&["C", "B"]),
            true
        ),
        "limit_n 2 grouped: the two listed games"
    );
    assert_eq!(by_runner.keys, listed);
    let by_tag = fx.grouped(&mut q, &r, &rule, "state.tag", &two);
    assert_eq!(
        shape(&by_tag),
        (
            vec![
                ("x".to_string(), ordered(&["C", "B"])),
                ("y".to_string(), ordered(&["C"]))
            ],
            ordered(&["C", "B"]),
            true
        ),
        "a set field: C in both groups, A (in y) is past the limit"
    );
    let ten = fx.grouped(&mut q, &r, &rule, "state.tag", &by_playtime(Some(10)));
    assert_eq!(
        shape(&ten),
        (
            vec![
                ("x".to_string(), ordered(&["C", "B", "F"])),
                ("y".to_string(), ordered(&["C", "A"]))
            ],
            ordered(&["C", "B", "F", "A"]),
            false
        ),
        "a limit above the matches cuts nothing"
    );
    let items: i64 =
        fx.w.query_row("SELECT COUNT(*) FROM playlist_item", [], |r| r.get(0))
            .unwrap();
    assert_eq!(items, 0, "never stored as member rows");
    assert_eq!(crate::query::playlist_limit(Some(9000)), Some(5000));
    assert_eq!(crate::query::playlist_limit(Some(-1)), None);
}

/// `rules_playlist_missing_node` (5.6, D46): a deleted tag, status or category makes a `missing` node in a
/// stored playlist: that node is NULL (an `all` matches nothing, an `any` keeps its other children), the
/// rule can still be saved, and the stored JSON is unchanged.
#[test]
fn rules_playlist_missing_node() {
    let fx = Fx::new(&[G::new(1, "One", "wine"), G::new(2, "Two", "linux")]);
    let t = fx.tag("Co-op");
    fx.tag_game(1, t);
    fx.status(1, "on-hold");
    let cat = fx.category(10, "RPG");
    fx.link(Some(1), Some(10));
    let nodes = vec![
        leaf("state.tag", "has", json!(t)),
        leaf("state.status", "eq", json!("on-hold")),
        leaf("lutris.category", "has", json!(cat)),
        leaf("core.runner", "eq", json!("wine")),
    ];
    let p_all = playlist(&fx, &all(nodes.clone()), "{}", None);
    let p_any = playlist(&fx, &json!({"v": 1, "any": nodes}).to_string(), "{}", None);
    let before = (stored_playlist(&fx, p_all), stored_playlist(&fx, p_any));
    let mut q = fx.q();
    assert_eq!(eval(&fx, &mut q, p_all).1, ["One"]);
    assert!(eval(&fx, &mut q, p_all).0.diags.is_empty());
    // delete the tag, the status (no game uses it then) and the category (its Undo window)
    fx.w.execute("DELETE FROM tag WHERE id = ?1", [t]).unwrap();
    fx.w.execute("UPDATE game_state SET completion_id = NULL", [])
        .unwrap();
    fx.w.execute("DELETE FROM completion_status WHERE key = 'on-hold'", [])
        .unwrap();
    fx.w.execute(
        "UPDATE console_category SET attention = 'deleted' WHERE id = ?1",
        [cat],
    )
    .unwrap();
    let (c, list, _) = eval(&fx, &mut q, p_all);
    let missing: Vec<Vec<usize>> = c
        .diags
        .iter()
        .filter(|d| d.kind == DiagKind::Missing)
        .map(|d| d.path.clone())
        .collect();
    assert_eq!(missing, [vec![0], vec![1], vec![2]]);
    assert!(
        list.is_empty(),
        "an all with a missing node matches nothing"
    );
    assert!(c.can_save(), "a missing node does not block Save");
    assert_eq!(
        eval(&fx, &mut q, p_any).1,
        ["One"],
        "the any keeps its runner child"
    );
    assert_eq!(
        (stored_playlist(&fx, p_all), stored_playlist(&fx, p_any)),
        before,
        "the stored rules are byte-identical"
    );
}

/// `rules_preset_roundtrip` (5.8, D13): save a preset (rules, group-by, sort), read it back, apply it: the
/// same list, groups and order; "dirty" is current != preset (the same JSON with other spaces or key order
/// is not dirty; a changed value, group or direction is).
#[test]
fn rules_preset_roundtrip() {
    let fx = Fx::new(&[
        G::new(1, "Alpha", "wine").play(3.0, Some(NOW - 10)),
        G::new(2, "Beta", "linux").play(1.0, Some(NOW - 10)),
        G::new(3, "Gamma", "wine").play(8.0, Some(NOW - 10)),
    ]);
    let current = FilterState {
        rules: all(vec![leaf("core.runner", "in", json!(["wine", "linux"]))]),
        group_by: Some("core.runner".into()),
        sort: Sort::new("play.total_seconds", true),
    };
    let (rules, group_by, sort) = current.to_preset();
    fx.w.execute(
        "INSERT INTO filter_preset (name, rules, group_by, sort, created_at) VALUES ('Mine', ?1, ?2, ?3, 1)",
        params![rules, group_by, sort],
    )
    .unwrap();
    let (rules, group_by, sort): (String, Option<String>, String) =
        fx.w.query_row("SELECT rules, group_by, sort FROM filter_preset", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .unwrap();
    let applied = FilterState::from_preset(&rules, group_by.as_deref(), &sort);
    assert_eq!(applied, current);
    assert!(!applied.is_dirty(&current));
    let mut q = fx.q();
    let r = fx.registry();
    let opts = |s: &FilterState| ListOpts {
        sort: Some(s.sort.resolve(&r)),
        ..ListOpts::default()
    };
    assert_eq!(
        fx.list_with(&mut q, &r, &applied.rules, opts(&applied)),
        ["Gamma", "Alpha", "Beta"]
    );
    assert_eq!(
        fx.groups(
            &mut q,
            &r,
            &applied.rules,
            applied.group_by.as_deref().unwrap(),
            &opts(&applied)
        ),
        gs(&[("linux", &["Beta"]), ("wine", &["Gamma", "Alpha"])])
    );
    // dirty detection
    let same_json = FilterState {
        rules:
            r#"{ "all" : [ {"value":["wine","linux"], "op":"in", "field":"core.runner"} ], "v":1 }"#
                .into(),
        ..current.clone()
    };
    assert!(
        !same_json.is_dirty(&applied),
        "spaces and key order do not count"
    );
    let other_value = FilterState {
        rules: all(vec![leaf("core.runner", "in", json!(["wine"]))]),
        ..current.clone()
    };
    assert!(other_value.is_dirty(&applied));
    let other_group = FilterState {
        group_by: None,
        ..current.clone()
    };
    assert!(other_group.is_dirty(&applied));
    let other_dir = FilterState {
        sort: Sort::new("play.total_seconds", false),
        ..current.clone()
    };
    assert!(other_dir.is_dirty(&applied));
    for none in [Some(""), Some("none"), None] {
        assert_eq!(
            FilterState::from_preset(ALL, none, "{}"),
            FilterState {
                rules: ALL.into(),
                group_by: None,
                sort: Sort::default()
            },
            "group_by {none:?} is no grouping"
        );
    }
}

/// `rules_value_text_not_parsed` (6.10, D84): `value-text` is made from the stored JSON and is display
/// only. Changing it changes nothing stored or compiled (the view is made again from the JSON alone), and
/// the text itself is never read as a value: put back into a rule it is a wrong value shape.
#[test]
fn rules_value_text_not_parsed() {
    let fx = Fx::new(&[G::new(1, "One", "wine")]);
    let t = fx.tag("Co-op");
    let defs_rule = json!({"v": 1, "all": [
        leaf("core.runner", "in", json!(["wine", "linux", "dosbox", "steam"])),
        leaf("play.total_seconds", "between", json!([18000, 72000])),
        leaf("play.last_played", "age_gt", json!({"days": 365})),
        leaf("state.tag", "has", json!(t)),
        leaf("state.status", "eq", json!("plan-to-play")),
        leaf("lutris.favourite", "eq", json!(true)),
        {"none": [leaf("core.year", "lt", json!(1990))]},
    ]})
    .to_string();
    let q = fx.q();
    let r = fx.registry();
    let names = Names::load(q.conn()).unwrap();
    let c = fx.compile_on(&q, &r, &defs_rule);
    let v = view(&defs_rule, &c, &r, &names, 0, &|_| None);
    let texts: Vec<(&str, &str)> = v
        .nodes
        .iter()
        .skip(1)
        .map(|n| (n.value_kind, n.value_text.as_str()))
        .collect();
    assert_eq!(
        texts,
        [
            ("list", "wine, linux and 2 more"),
            ("range", "5 to 20 hours"),
            ("days", "365 days"),
            ("tag", "Co-op"),
            ("status", "Plan to play"),
            ("bool", "Yes"),
            ("none", ""),
            ("number", "1990"),
        ]
    );
    assert_eq!(v.nodes[7].hint.as_deref(), Some(NONE_HINT));
    assert_eq!(
        v.sentence,
        "All of: Runner is one of wine, linux and 2 more; Playtime is from 5 to 20 hours; \
         Last played is older than 365 days; Tag has Co-op; Status is Plan to play; Favourite is Yes; \
         (None of: Year is under 1990)"
    );
    // a changed value_text is not read back: a new view and the compiled values come from the JSON
    let mut edited = v.clone();
    edited.nodes[2].value_text = "1 to 2 hours".into();
    edited.nodes[3].value_text = "7 days".into();
    assert_ne!(edited, v);
    let again = view(
        &defs_rule,
        &fx.compile_on(&q, &r, &defs_rule),
        &r,
        &names,
        0,
        &|_| None,
    );
    assert_eq!(again, v, "the view comes from the stored JSON alone");
    assert_eq!(fx.compile_on(&q, &r, &defs_rule).params, c.params);
    // and the words are no value: as a value they are the wrong shape
    for (field, op, text) in [
        ("play.total_seconds", "between", json!("5 to 20 hours")),
        ("play.total_seconds", "eq", json!("5 hours")),
        ("core.year", "lt", json!("1990")),
        ("play.last_played", "age_gt", json!("365 days")),
        ("state.tag", "has", json!("Co-op")),
        ("lutris.favourite", "eq", json!("Yes")),
    ] {
        let c = fx.compile_on(&q, &r, &one(field, op, text.clone()));
        assert_eq!(c.diags.len(), 1, "{field} {op} {text}");
        assert_eq!(c.diags[0].kind, DiagKind::BadValue, "{field} {op} {text}");
        assert!(c.params.is_empty(), "{field}: nothing of the text is bound");
    }
}

/// 5.3 "Labels" (verification 3, p4-rules-v3-defects-3 and p4-rules-v3-spec-4): the rule editor's row and
/// its sentence label an extension field as the field picker does, "<extension name>: <label>", from the
/// same `ext_name`; with no display name both show the extension id. A core field keeps its label.
#[test]
fn view_labels_an_extension_field_as_the_picker_does() {
    let fx = Fx::new(&[G::new(1, "A", "wine")]);
    fx.ext
        .fields
        .lock()
        .unwrap()
        .push(decl("lco.protondb", "x.lco.protondb.tier", "tier", true));
    let r = fx.registry();
    let mut q = fx.q();
    q.refresh(fx.identity_gen).unwrap();
    let counts = q.known_counts(&r, fx.ext.as_ref(), false).unwrap();
    let name = |id: &str| (id == "lco.protondb").then(|| "ProtonDB".to_string());
    let picker = |ext_name: &dyn Fn(&str) -> Option<String>| -> String {
        crate::query::rule_fields(&r, &counts, ext_name)
            .into_iter()
            .find(|c| c.id == "x.lco.protondb.tier")
            .map(|c| c.label)
            .unwrap()
    };
    assert_eq!(picker(&name), "ProtonDB: tier");
    let rule = r#"{"all":[{"field":"x.lco.protondb.tier","op":"in","value":["gold"]},{"field":"core.runner","op":"eq","value":"wine"}]}"#;
    let c = fx.compile_on(&q, &r, rule);
    assert!(c.diags.is_empty(), "{:?}", c.diags);
    let names = Names::load(q.conn()).unwrap();
    let v = view(rule, &c, &r, &names, 0, &name);
    assert_eq!(v.nodes[1].field_label, picker(&name));
    assert_eq!(v.nodes[2].field_label, "Runner");
    assert_eq!(
        v.sentence,
        "All of: ProtonDB: tier is one of gold; Runner is wine"
    );
    let v = view(rule, &c, &r, &names, 0, &|_| None);
    assert_eq!(v.nodes[1].field_label, picker(&|_| None));
    assert_eq!(v.nodes[1].field_label, "lco.protondb: tier");
}

/// The rule editor's operator picker (6.10, D44; verification 3, p4-rules-v3-spec-1): `editor_ops` is
/// `FieldDef.ops` without `in` on a text, number, duration or rating field, and only `contains` and
/// `starts_with` on `core.name`; an enum keeps `in` (the multi-toggle picker), sets, dates and flags keep
/// their list. `FieldDef.ops` stays the validator's list: a stored text or number `in` and an `eq` on the
/// name still compile and match.
#[test]
fn editor_ops_follow_6_10_and_d44() {
    use crate::types::{FieldType, Op::*};
    use crate::view::editor_ops;
    let fx = Fx::new(&[G {
        year: Some(1999),
        ..G::new(1, "One", "wine")
    }]);
    let note = fx.custom_def("note", "text", &[]);
    fx.custom_text(1, note, "abc");
    let r = fx.registry();
    let ops = |id: &str| editor_ops(r.get(id).unwrap());
    assert_eq!(ops("core.name"), [Contains, StartsWith]);
    assert_eq!(
        ops("core.year"),
        [Eq, Ne, Lt, Le, Gt, Ge, Between, IsNull, IsNotNull]
    );
    assert_eq!(ops("core.runner"), [Eq, Ne, In, IsNull, IsNotNull]);
    assert_eq!(
        ops("custom.note"),
        [Eq, Ne, Contains, StartsWith, IsNull, IsNotNull]
    );
    assert!(!ops("play.total_seconds").contains(&In), "a duration");
    assert!(!ops("state.rating").contains(&In), "a rating");
    for d in r.fields() {
        let offered = editor_ops(d);
        let kept: Vec<_> = d
            .ops
            .iter()
            .copied()
            .filter(|o| offered.contains(o))
            .collect();
        assert_eq!(offered, kept, "{}: a part of ops, in its order", d.id);
        assert_eq!(
            offered.contains(&In),
            d.ty == FieldType::Enum && d.ops.contains(&In),
            "{}",
            d.id
        );
        if d.id != "core.name" && !matches!(d.ty, FieldType::Text) && !d.ty.is_numeric() {
            assert_eq!(offered, d.ops, "{}: the type's whole list", d.id);
        }
    }
    // the validator still takes what the editor does not offer
    let mut q = fx.q();
    for rule in [
        one("core.name", "eq", json!("One")),
        one("custom.note", "in", json!(["abc"])),
        one("core.year", "in", json!([1999])),
    ] {
        let c = fx.compile_on(&q, &r, &rule);
        assert!(c.diags.is_empty() && c.can_save(), "{rule}: {:?}", c.diags);
        assert_eq!(fx.list(&mut q, &r, &rule), ["One"], "{rule}");
    }
}
