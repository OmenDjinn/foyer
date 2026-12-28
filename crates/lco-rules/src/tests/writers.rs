//! The stored rules against data's category writers (D41, D46, D61): a delete with its Undo, and a merge.
//! The registry half is data's real code (`lco_state::StateDb`); the pga half is written with SQL as
//! Lutris's own writer leaves it (`lco_core::categories` is the lutris row's and not a dependency here).

use super::fixture::*;
use super::uses::badge_defs;
use crate::compile::DiagKind;
use crate::conn::{Outcome, QueryConn};
use serde_json::json;
use std::collections::HashSet;

/// A preset, a smart playlist and an extension badge whose rules name `rule`; returns their ids.
fn store_three(fx: &Fx, rule: &str) -> (i64, i64, i64) {
    fx.w.execute(
        "INSERT INTO filter_preset (name, rules, group_by, sort, created_at) VALUES ('Mine', ?1, NULL, '{}', 1)",
        [rule],
    )
    .unwrap();
    let preset = fx.w.last_insert_rowid();
    fx.w.execute(
        "INSERT INTO playlist (name, kind, rules, sort, limit_n, pinned, created_at) VALUES ('P', 'smart', ?1, '{}', NULL, 1, 1)",
        [rule],
    )
    .unwrap();
    let playlist = fx.w.last_insert_rowid();
    fx.w.execute(
        "INSERT INTO badge_def (key, label, rule, source) VALUES ('rpg', 'RPG', ?1, 'lco.demo')",
        [rule],
    )
    .unwrap();
    let badge = fx.w.last_insert_rowid();
    (preset, playlist, badge)
}

/// The stored texts of the three rules.
fn stored(fx: &Fx, ids: (i64, i64, i64)) -> [String; 3] {
    let one = |sql: &str, id: i64| -> String { fx.w.query_row(sql, [id], |r| r.get(0)).unwrap() };
    [
        one("SELECT rules FROM filter_preset WHERE id = ?1", ids.0),
        one("SELECT rules FROM playlist WHERE id = ?1", ids.1),
        one("SELECT rule FROM badge_def WHERE id = ?1", ids.2),
    ]
}

/// What each of the three gives now: (the preset's list, the playlist's list, the games with the badge,
/// whether any of the three compiled with a missing node).
fn evaluate(
    fx: &Fx,
    q: &mut QueryConn,
    ids: (i64, i64, i64),
) -> (Vec<String>, Vec<String>, Vec<String>, bool) {
    let r = fx.registry();
    let [preset, playlist, _] = stored(fx, ids);
    let opts = crate::conn::ListOpts::default();
    let pc = q
        .prepare(&preset, &r, fx.ext.as_ref(), fx.identity_gen, fx.now, &opts)
        .unwrap();
    let Outcome::Rows { keys, .. } = q.run(&pc, &opts, &clock()).unwrap() else {
        panic!("too slow")
    };
    let preset_list = fx.names_of(&keys);
    let (lc, out) = q
        .smart_playlist(
            &playlist,
            "{}",
            None,
            &r,
            fx.ext.as_ref(),
            fx.identity_gen,
            fx.now,
            false,
            &clock(),
        )
        .unwrap();
    let Outcome::Rows { keys, .. } = out else {
        panic!("too slow")
    };
    let playlist_list = fx.names_of(&keys);
    let window = vec![key(1), key(2)];
    q.refresh(fx.identity_gen).unwrap();
    let badges = q
        .badges(
            &window,
            &badge_defs(fx),
            &HashSet::new(),
            &r,
            fx.ext.as_ref(),
            fx.now,
        )
        .unwrap();
    let mut with_badge: Vec<String> = badges
        .iter()
        .filter(|(_, v)| v.iter().any(|b| b.key == "lco.demo/rpg"))
        .map(|(k, _)| k.clone())
        .collect();
    with_badge.sort();
    let missing = [&pc, &lc]
        .iter()
        .any(|c| c.diags.iter().any(|d| d.kind == DiagKind::Missing));
    (
        preset_list,
        playlist_list,
        fx.names_of(&with_badge),
        missing,
    )
}

fn state(fx: &Fx) -> lco_state::StateDb {
    lco_state::StateDb::open_no_migrate(&fx.state, false).unwrap()
}

/// `rules_survive_category_delete_undo` (5.6, D61): delete a category that a preset, a playlist and a
/// badge rule name, Undo within the 10 s: the same registry id is back (on the new pga id Lutris gave
/// the re-created category) and the three match again; while the delete is pending and after the 10 s
/// (the row purged) they are `missing` and match nothing; the stored texts never change.
#[test]
fn rules_survive_category_delete_undo() {
    let fx = Fx::new(&[G::new(1, "One", "wine"), G::new(2, "Two", "wine")]);
    let rpg = fx.category(10, "RPG");
    fx.link(Some(1), Some(10));
    let rule = one("lutris.category", "has", json!(rpg));
    let ids = store_three(&fx, &rule);
    let before = stored(&fx, ids);
    let mut q = fx.q();
    let one_game = (names(&["One"]), names(&["One"]), names(&["One"]), false);
    assert_eq!(evaluate(&fx, &mut q, ids), one_game);
    let db = state(&fx);
    // Delete: the pga half (links, then the category), then the registry half
    let delete = |at: i64| {
        fx.lutris
            .execute_batch(
                "DELETE FROM games_categories WHERE category_id IN (SELECT id FROM categories WHERE name = 'RPG');
                 DELETE FROM categories WHERE name = 'RPG';",
            )
            .unwrap();
        db.mark_category_deleted(rpg, at).unwrap()
    };
    let undo = delete(fx.now);
    let none = (vec![], vec![], vec![], true);
    assert_eq!(evaluate(&fx, &mut q, ids), none, "pending delete: missing");
    // Undo inside the window: Lutris re-creates the category with a new pga id and its links
    fx.lutris
        .execute_batch(
            "INSERT INTO categories (id, name) VALUES (11, 'RPG');
             INSERT INTO games_categories (game_id, category_id) VALUES (1, 11);",
        )
        .unwrap();
    db.undo_category_delete(&undo, Some(11), Some("RPG"))
        .unwrap();
    assert_eq!(
        fx.w.query_row(
            "SELECT lutris_id FROM console_category WHERE id = ?1",
            [rpg],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        11,
        "the same registry id, the new pga id"
    );
    assert_eq!(evaluate(&fx, &mut q, ids), one_game, "after Undo");
    assert_eq!(stored(&fx, ids), before);
    // a second delete that is not undone: after the 10 s the row is purged
    delete(fx.now + 100);
    assert_eq!(db.purge_deleted_categories(fx.now + 110).unwrap(), 1);
    assert_eq!(evaluate(&fx, &mut q, ids), none, "purged: missing");
    assert_eq!(
        stored(&fx, ids),
        before,
        "the stored texts are byte-identical"
    );
}

/// `rules_category_merge_rewrites_ids` (D41, D46): merge category A into B: every stored rule that named A
/// (a preset, a playlist and a badge rule) names B afterwards, in data's one transaction, and matches the
/// games of both; no rule is left `missing`; a rule naming only B is unchanged.
#[test]
fn rules_category_merge_rewrites_ids() {
    let fx = Fx::new(&[
        G::new(1, "One", "wine"),
        G::new(2, "Two", "wine"),
        G::new(3, "Three", "wine"),
    ]);
    let a = fx.category(10, "A");
    let b = fx.category(11, "B");
    fx.link(Some(1), Some(10));
    fx.link(Some(2), Some(11));
    let ids = store_three(&fx, &one("lutris.category", "has", json!(a)));
    let only_b = one("lutris.category", "has", json!(b));
    fx.w.execute(
        "INSERT INTO filter_preset (name, rules, group_by, sort, created_at) VALUES ('B only', ?1, NULL, '{}', 1)",
        [&only_b],
    )
    .unwrap();
    let b_preset = fx.w.last_insert_rowid();
    let mut q = fx.q();
    assert_eq!(
        evaluate(&fx, &mut q, ids),
        (names(&["One"]), names(&["One"]), names(&["One"]), false)
    );
    // the pga half of the merge (D41): A's links move to B, A goes
    fx.lutris
        .execute_batch(
            "INSERT INTO games_categories (game_id, category_id) SELECT game_id, 11 FROM games_categories WHERE category_id = 10;
             DELETE FROM games_categories WHERE category_id = 10;
             DELETE FROM categories WHERE id = 10;",
        )
        .unwrap();
    let rewritten = state(&fx)
        .merge_console_category(a, b, Some(11), Some("B"))
        .unwrap();
    assert_eq!(rewritten, 3, "the preset, the playlist and the badge rule");
    for text in stored(&fx, ids) {
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["all"][0]["value"], json!(b), "{text}");
    }
    assert_eq!(
        evaluate(&fx, &mut q, ids),
        (
            names(&["One", "Two"]),
            names(&["One", "Two"]),
            names(&["One", "Two"]),
            false
        )
    );
    assert_eq!(
        fx.stored("SELECT rules FROM filter_preset WHERE id = ?1", b_preset),
        Some(only_b),
        "a rule naming only B is byte-identical"
    );
    // the old id no longer exists: a rule written with it now is missing
    let r = fx.registry();
    let c = fx.compile_on(&q, &r, &one("lutris.category", "has", json!(a)));
    assert_eq!(c.diags.len(), 1);
    assert_eq!(c.diags[0].kind, DiagKind::Missing);
}
