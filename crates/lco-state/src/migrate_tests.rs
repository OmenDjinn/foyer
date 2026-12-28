//! Tests of the migration runner and of migration 0005 (phase 4 spec 4.2, 4.8, 10.1). They are unit
//! tests so they can use the failure points of [`crate::db::fail`].

use crate::db::{self, LATEST, MIGRATIONS, fail};
use crate::names::{
    FOLD_NOTICE_KEY, FOLD_VERSION, FOLD_VERSION_KEY, FoldNotice, MERGED_KEY, NameMerge, name_fold,
};
use crate::{Error, OpenOutcome, StateDb};
use rusqlite::Connection;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// An NFD `Café`: `e` plus a combining acute.
const NFD_CAFE: &str = "Cafe\u{301}";

/// A version 4 file as the phase 3 runner leaves it: WAL, foreign keys on, each file in its own
/// transaction.
fn v4_file(path: &Path) -> Connection {
    let c = Connection::open(path).unwrap();
    let _: String = c
        .query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))
        .unwrap();
    c.pragma_update(None, "foreign_keys", "ON").unwrap();
    for m in &MIGRATIONS[..4] {
        let tx = c.unchecked_transaction().unwrap();
        tx.execute_batch(m.2).unwrap();
        tx.commit().unwrap();
    }
    assert_eq!(db::schema_version(&c).unwrap(), 4);
    c
}

/// Fill a version 4 database the way phase 3 does: identities, tags with twin spellings (`Café`
/// id 3, `CAFÉ` id 9, an NFD `Café` id 12; `cafe` id 5 is another name), links, a status twin,
/// presets (one damaged), playlists, a user badge with a rule, play rows, custom fields, metadata,
/// extension rows. The rules name the ids that 0005 merges away.
fn populate_v4(c: &Connection) {
    c.execute_batch(
        "INSERT INTO game_identity (game_key, source, source_id, fingerprint, slug, name, first_seen, last_seen, detail)
           VALUES ('g1-a','lutris','1','slug:a','a','A',1,1,'1700000001'),
                  ('g1-b','lutris','2','slug:b','b','B',1,1,'1700000002'),
                  ('g1-c','lutris','3','slug:c','c','C',1,1,'1700000003'),
                  ('g1-d','lutris','4','slug:d','d','D',1,1,'1700000004'),
                  ('g1-e','lutris','5','slug:e','e','E',1,1,'1700000005');
         INSERT INTO completion_status (key, label) VALUES ('wish','Wishlist'), ('wish2','WISHLIST');
         INSERT INTO game_state (game_key, completion_id, user_rating, notes) VALUES
           ('g1-a', (SELECT id FROM completion_status WHERE key='wish'), 7.5, 'note a'),
           ('g1-b', (SELECT id FROM completion_status WHERE key='wish2'), NULL, ''),
           ('g1-c', (SELECT id FROM completion_status WHERE key='playing'), NULL, '');
         INSERT INTO filter_preset (id, name, rules) VALUES
           (1, 'p', '{\"v\":1,\"all\":[{\"field\":\"state.tag\",\"op\":\"has\",\"value\":9},{\"field\":\"state.status\",\"op\":\"eq\",\"value\":\"wish2\"}]}'),
           (2, 'broken', '{not json');
         INSERT INTO playlist (id, name, kind, rules) VALUES
           (1, 'smart', 'smart', '{\"v\":1,\"all\":[{\"field\":\"state.tag\",\"op\":\"has_all\",\"value\":[12,7]}]}'),
           (2, 'manual', 'manual', '{}');
         INSERT INTO playlist_item VALUES (2,'g1-a',0), (2,'g1-b',1);
         INSERT INTO badge_def (key, label, rule, source) VALUES
           ('mine', 'Mine', '{\"v\":1,\"any\":[{\"field\":\"state.tag\",\"op\":\"has\",\"value\":9}]}', 'user');
         INSERT INTO play_session (game_key, started, ended, seconds_active) VALUES ('g1-a',100,200,100), ('g1-b',300,NULL,5);
         INSERT INTO play_external VALUES ('g1-a',3600,5,'steam-local',1), ('g1-c',7200,9,'lutris',1);
         INSERT INTO custom_field_def (id, key, label, type, options) VALUES (1,'disc','Disc','enum','[\"a\",\"b\"]'), (2,'mods','Mods','multi_enum','[\"x\",\"y\"]');
         INSERT INTO custom_field_val (game_key, field_id, v_text) VALUES ('g1-a',1,'a');
         INSERT INTO custom_field_multi VALUES ('g1-a',2,'x'), ('g1-b',2,'y');
         INSERT INTO field_value (game_key, field, source, v_num, fetched_at) VALUES ('g1-a','meta.year','ext.x',1999,1);
         INSERT INTO kv VALUES ('keep','me');
         INSERT INTO ext_state (ext_id, enabled) VALUES ('ext.x',1);
         INSERT INTO ext_kv VALUES ('ext.x','k','v');
         INSERT INTO ext_consent VALUES ('ext.x','1.0','abc',1);
         INSERT INTO ext_event_queue (ext_id, event, payload, created_at) VALUES ('ext.x','game.started','{}',1);
         INSERT INTO library_record (source, external_id, game_key, record, fetched_at) VALUES ('steam-local','steam:1','g1-e','{}',1);
         INSERT INTO game_key_alias VALUES ('g1-old','g1-a','rekey',1);
         INSERT INTO theme_store VALUES ('base','k','v');
         INSERT INTO achievement_summary VALUES ('g1-a',1,2,NULL,'ext.x',1);",
    )
    .unwrap();
    c.execute(
        "INSERT INTO tag (id, name, color_token) VALUES (3,'Café',''), (9,'CAFÉ','red'), (12,?1,''), (5,'cafe',''), (7,'Co-op','')",
        [NFD_CAFE],
    )
    .unwrap();
    c.execute_batch(
        "INSERT INTO game_tag VALUES ('g1-a',3), ('g1-b',9), ('g1-a',9), ('g1-c',12), ('g1-d',5), ('g1-e',7);",
    )
    .unwrap();
}

/// Rows per table (sqlite_sequence left out: it is SQLite's own bookkeeping).
fn counts(c: &Connection) -> Vec<(String, i64)> {
    let names: Vec<String> = {
        let mut st = c
            .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
            .unwrap();
        st.query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    names
        .into_iter()
        .map(|n| {
            let k: i64 = c
                .query_row(&format!("SELECT count(*) FROM \"{n}\""), [], |r| r.get(0))
                .unwrap();
            (n, k)
        })
        .collect()
}

/// The whole database as text: the schema and every row of every table, in a fixed order. Two
/// equal dumps mean nothing was changed (the file's bytes may differ: WAL, header counters).
fn dump(c: &Connection) -> Vec<String> {
    let mut out = vec![];
    let schema: Vec<(String, String, Option<String>)> = {
        let mut st = c
            .prepare("SELECT type, name, sql FROM sqlite_master ORDER BY type, name")
            .unwrap();
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    for (ty, name, sql) in &schema {
        out.push(format!("{ty} {name} {sql:?}"));
        if ty != "table" {
            continue;
        }
        let mut st = c
            .prepare(&format!("SELECT * FROM \"{name}\" ORDER BY 1, 2"))
            .or_else(|_| c.prepare(&format!("SELECT * FROM \"{name}\" ORDER BY 1")))
            .unwrap();
        let n = st.column_count();
        let rows = st
            .query_map([], |r| {
                (0..n)
                    .map(|i| {
                        r.get::<_, rusqlite::types::Value>(i)
                            .map(|v| format!("{v:?}"))
                    })
                    .collect::<rusqlite::Result<Vec<_>>>()
            })
            .unwrap();
        for row in rows {
            out.push(format!("{name}: {}", row.unwrap().join(" | ")));
        }
    }
    out
}

fn open_plain(path: &Path) -> Connection {
    let c = Connection::open(path).unwrap();
    c.pragma_update(None, "foreign_keys", "ON").unwrap();
    c
}

fn bak(dir: &Path, v: i64) -> PathBuf {
    dir.join(format!("state.db.bak-v{v}"))
}

fn kv(c: &Connection, key: &str) -> Option<String> {
    c.query_row("SELECT value FROM kv WHERE key=?1", [key], |r| r.get(0))
        .ok()
}

fn fk_check_empty(c: &Connection) {
    assert_eq!(db::foreign_key_problems(c).unwrap(), Vec::<String>::new());
}

fn one(c: &Connection, sql: &str) -> i64 {
    c.query_row(sql, [], |r| r.get(0)).unwrap()
}

fn rule_of(c: &Connection, sql: &str) -> Value {
    let t: String = c.query_row(sql, [], |r| r.get(0)).unwrap();
    serde_json::from_str(&t).unwrap()
}

/// Every `state.tag` id and `state.status` key a rule names, at any depth.
fn named_ids(v: &Value, tags: &mut Vec<i64>, statuses: &mut Vec<String>) {
    let Some(o) = v.as_object() else { return };
    for g in ["all", "any", "none"] {
        if let Some(Value::Array(k)) = o.get(g) {
            k.iter().for_each(|n| named_ids(n, tags, statuses));
        }
    }
    let vals = |x: &Value| -> Vec<Value> {
        match x {
            Value::Array(a) => a.clone(),
            one => vec![one.clone()],
        }
    };
    match (o.get("field").and_then(Value::as_str), o.get("value")) {
        (Some("state.tag"), Some(x)) => tags.extend(vals(x).iter().filter_map(Value::as_i64)),
        (Some("state.status"), Some(x)) => {
            statuses.extend(vals(x).iter().filter_map(Value::as_str).map(str::to_owned))
        }
        _ => {}
    }
}

#[test]
fn state_migration_0005_fresh() {
    let dir = tempfile::tempdir().unwrap();
    let file = StateDb::open(&dir.path().join("state.db")).unwrap();
    let mem = StateDb::open_memory().unwrap();
    for db in [&file, &mem] {
        assert_eq!(db.outcome, OpenOutcome::Fresh);
        assert_eq!(db.version().unwrap(), 5);
        assert_eq!(LATEST, 5);
        let c = &db.conn;
        let versions: Vec<i64> = c
            .prepare("SELECT version FROM schema_version ORDER BY version")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(versions, vec![1, 2, 3, 4, 5]);
        let sql_of = |name: &str| -> String {
            c.query_row("SELECT sql FROM sqlite_master WHERE name=?1", [name], |r| {
                r.get(0)
            })
            .unwrap_or_else(|_| panic!("{name} exists"))
        };
        for (t, needle) in [
            ("tag", "AUTOINCREMENT"),
            ("console_category", "AUTOINCREMENT"),
            (
                "console_category",
                "pinned       INTEGER NOT NULL DEFAULT 1",
            ),
            ("properties_edit", "game_key"),
            ("epoch", "WITHOUT ROWID"),
        ] {
            assert!(sql_of(t).contains(needle), "{t}: {needle}");
        }
        for unique in [
            "tag_name_fold",
            "completion_status_name_fold",
            "console_category_fold",
        ] {
            assert!(
                sql_of(unique).starts_with("CREATE UNIQUE INDEX"),
                "{unique}"
            );
        }
        assert!(sql_of("game_tag_tag").contains("game_tag (tag_id)"));
        assert!(sql_of("custom_field_multi_field").contains("(field_id, value)"));
        assert_eq!(
            one(
                c,
                "SELECT count(*) FROM sqlite_master WHERE type='trigger' AND name LIKE '%_epoch_%'"
            ),
            9
        );
        assert_eq!(one(c, "SELECT count(*) FROM epoch WHERE n = 0"), 2);
        assert_eq!(kv(c, FOLD_VERSION_KEY).as_deref(), Some(FOLD_VERSION));
        assert_eq!(kv(c, MERGED_KEY), None, "nothing merged on a fresh file");
        assert_eq!(
            one(
                c,
                "SELECT count(*) FROM completion_status WHERE name_fold IS NULL"
            ),
            0
        );
        assert_eq!(
            one(
                c,
                "SELECT count(*) FROM completion_status WHERE name_fold = 'not played'"
            ),
            1
        );
        let label: String = c
            .query_row("SELECT label FROM badge_def WHERE key='new'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(label, "Recently installed");
        assert_eq!(
            one(c, "SELECT count(*) FROM playlist"),
            0,
            "no playlist is seeded"
        );
        fk_check_empty(c);
        assert_eq!(db.take_name_merge().unwrap(), None);
    }
}

#[test]
fn state_migration_0005_populated() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    let before = {
        let c = v4_file(&path);
        populate_v4(&c);
        counts(&c)
    };
    let db = StateDb::open(&path).unwrap();
    assert_eq!(db.outcome, OpenOutcome::Migrated { from: 4, to: 5 });
    // the copy before the update holds the version 4 file with every row
    {
        let copy = Connection::open(bak(dir.path(), 4)).unwrap();
        assert_eq!(db::schema_version(&copy).unwrap(), 4);
        assert_eq!(counts(&copy), before);
    }
    let after: std::collections::HashMap<String, i64> = counts(&db.conn).into_iter().collect();
    for (table, n) in &before {
        let want = match table.as_str() {
            "tag" => n - 2,               // CAFÉ and the NFD Café merged into Café
            "game_tag" => n - 1,          // g1-a had both Café and CAFÉ
            "completion_status" => n - 1, // WISHLIST merged into Wishlist
            "schema_version" => n + 1,
            "kv" => n + 3, // fold.version, the merge notice, integrity_checked_at
            _ => *n,
        };
        assert_eq!(after[table], want, "{table}");
    }
    for (new, n) in [
        ("console_category", 0),
        ("properties_edit", 0),
        ("epoch", 2),
    ] {
        assert_eq!(after[new], n, "{new}");
    }
    let c = &db.conn;
    // the 0004 indexes are there once, with the 0004 definition (none created twice)
    for idx in [
        "game_identity_active",
        "game_identity_fingerprint",
        "game_identity_state",
        "game_state_completion",
        "game_tag_tag",
        "custom_field_val_field",
        "field_value_num",
        "play_session_game",
        "playlist_item_game",
        "library_record_game",
    ] {
        assert_eq!(
            one(
                c,
                &format!("SELECT count(*) FROM sqlite_master WHERE name='{idx}'")
            ),
            1,
            "{idx}"
        );
    }
    let names: Vec<(i64, String, String)> = c
        .prepare("SELECT id, name, name_fold FROM tag ORDER BY id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(
        names,
        vec![
            (3, "Café".into(), "café".into()),
            (5, "cafe".into(), "cafe".into()),
            (7, "Co-op".into(), "co-op".into()),
        ]
    );
    let mut links: Vec<(String, i64)> = c
        .prepare("SELECT game_key, tag_id FROM game_tag")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    links.sort();
    assert_eq!(
        links,
        vec![
            ("g1-a".into(), 3),
            ("g1-b".into(), 3),
            ("g1-c".into(), 3),
            ("g1-d".into(), 5),
            ("g1-e".into(), 7),
        ]
    );
    assert_eq!(db.status_of("g1-b").unwrap().as_deref(), Some("wish"));
    assert_eq!(db.status_of("g1-c").unwrap().as_deref(), Some("playing"));
    assert_eq!(db.rating_of("g1-a").unwrap(), Some(7.5));
    assert_eq!(
        one(c, "SELECT seq FROM sqlite_sequence WHERE name='tag'"),
        12,
        "the sequence starts at the highest id in use"
    );
    assert_eq!(kv(c, FOLD_VERSION_KEY).as_deref(), Some(FOLD_VERSION));
    fk_check_empty(c);
    let ok: String = c
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(ok, "ok");
    assert_eq!(
        db.take_name_merge().unwrap(),
        Some(NameMerge {
            tags: 2,
            statuses: 1,
            rules: 3,
            rules_skipped: 1
        })
    );
    assert_eq!(db.take_name_merge().unwrap(), None, "shown once");
    // a tag spelled like a merged twin is the kept one
    assert_eq!(db.create_tag("CAFÉ", "").unwrap(), 3);
    assert_eq!(db.create_tag(NFD_CAFE, "").unwrap(), 3);
    assert_eq!(db.create_tag("CAFE", "").unwrap(), 5);
}

#[test]
fn migrate_merge_rewrites_rules() {
    // spec 4.2 (RL-4, D46): a preset, a smart playlist and a badge name the tags 9 and 12 that
    // merge into 3, and a preset names the status key of the merged status twin
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    let damaged_before = {
        let c = v4_file(&path);
        populate_v4(&c);
        c.query_row("SELECT rules FROM filter_preset WHERE id=2", [], |r| {
            r.get::<_, String>(0)
        })
        .unwrap()
    };
    let db = StateDb::open(&path).unwrap();
    let c = &db.conn;
    let preset = rule_of(c, "SELECT rules FROM filter_preset WHERE id=1");
    assert_eq!(preset["all"][0]["value"], 3);
    assert_eq!(preset["all"][1]["value"], "wish");
    let playlist = rule_of(c, "SELECT rules FROM playlist WHERE id=1");
    assert_eq!(playlist["all"][0]["value"], serde_json::json!([3, 7]));
    let badge = rule_of(c, "SELECT rule FROM badge_def WHERE key='mine'");
    assert_eq!(badge["any"][0]["value"], 3);
    // a rule that is not JSON stays byte-identical
    let damaged: String = c
        .query_row("SELECT rules FROM filter_preset WHERE id=2", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(damaged, damaged_before);
    // no node is missing: every id and key a stored rule names exists
    let (mut tags, mut statuses) = (vec![], vec![]);
    for sql in [
        "SELECT rules FROM filter_preset WHERE id=1",
        "SELECT rules FROM playlist WHERE id=1",
        "SELECT rule FROM badge_def WHERE key='mine'",
    ] {
        named_ids(&rule_of(c, sql), &mut tags, &mut statuses);
    }
    assert!(!tags.is_empty() && !statuses.is_empty());
    for t in tags {
        assert_eq!(
            one(c, &format!("SELECT count(*) FROM tag WHERE id={t}")),
            1,
            "tag {t}"
        );
    }
    for s in statuses {
        assert!(
            db.statuses().unwrap().iter().any(|x| x.key == s),
            "status {s}"
        );
    }
    // the playlist's games are still the games of its tags: every game that had 9 or 12 has 3
    let mut with3 = db.games_with_tag(3).unwrap();
    with3.sort();
    assert_eq!(with3, vec!["g1-a", "g1-b", "g1-c"]);
    assert_eq!(db.games_with_tag(7).unwrap(), vec!["g1-e"]);
    fk_check_empty(c);
    drop(db);
    // again after a fold-version bump that merges two more tags (and a status): `CO-OP` (13)
    // into `Co-op` (7) and `CAFE` (14) into `cafe` (5), named by a preset and a playlist
    {
        let c = open_plain(&path);
        age_folds(&c, OLD_FOLD);
        c.execute_batch(
            "INSERT INTO tag (id, name, name_fold) VALUES (13,'CO-OP','CO-OP'), (14,'CAFE','CAFE');
             INSERT INTO game_tag VALUES ('g1-a',13), ('g1-e',13), ('g1-b',14);
             INSERT INTO completion_status (key, label, name_fold) VALUES ('wish3','WISHLIST','WISHLIST');
             INSERT INTO filter_preset (id, name, rules) VALUES
               (3, 'q', '{\"v\":1,\"none\":[{\"field\":\"state.tag\",\"op\":\"has_none\",\"value\":[13,14]},{\"field\":\"state.status\",\"op\":\"in\",\"value\":[\"wish3\",\"beaten\"]}]}');
             UPDATE playlist SET rules = '{\"v\":1,\"all\":[{\"field\":\"state.tag\",\"op\":\"has\",\"value\":13}]}' WHERE id = 1;",
        )
        .unwrap();
    }
    let db = StateDb::open(&path).unwrap();
    let c = &db.conn;
    assert_eq!(kv(c, FOLD_VERSION_KEY).as_deref(), Some(FOLD_VERSION));
    let preset = rule_of(c, "SELECT rules FROM filter_preset WHERE id=3");
    assert_eq!(preset["none"][0]["value"], serde_json::json!([7, 5]));
    assert_eq!(
        preset["none"][1]["value"],
        serde_json::json!(["wish", "beaten"])
    );
    let playlist = rule_of(c, "SELECT rules FROM playlist WHERE id=1");
    assert_eq!(playlist["all"][0]["value"], 7);
    let damaged: String = c
        .query_row("SELECT rules FROM filter_preset WHERE id=2", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(damaged, damaged_before);
    let (mut tags, mut statuses) = (vec![], vec![]);
    for sql in [
        "SELECT rules FROM filter_preset WHERE id=1",
        "SELECT rules FROM filter_preset WHERE id=3",
        "SELECT rules FROM playlist WHERE id=1",
        "SELECT rule FROM badge_def WHERE key='mine'",
    ] {
        named_ids(&rule_of(c, sql), &mut tags, &mut statuses);
    }
    for t in tags {
        assert_eq!(
            one(c, &format!("SELECT count(*) FROM tag WHERE id={t}")),
            1,
            "tag {t}"
        );
    }
    for s in statuses {
        assert!(
            db.statuses().unwrap().iter().any(|x| x.key == s),
            "status {s}"
        );
    }
    // the playlist's games: everything that had CO-OP has Co-op
    assert_eq!(db.games_with_tag(7).unwrap(), vec!["g1-a", "g1-e"]);
    fk_check_empty(c);
}

#[test]
fn migrate_0005_keeps_game_tag() {
    // a version 4 file with tags (no twins, a gap in the ids) and links: the rebuild of `tag`
    // keeps every id, name, colour and link; foreign_key_check is empty
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    let (tags_before, links_before) = {
        let c = v4_file(&path);
        c.execute_batch(
            "INSERT INTO game_identity (game_key, source, source_id, fingerprint, first_seen, last_seen)
               VALUES ('g1-a','lutris','1','slug:a',1,1), ('g1-b','lutris','2','slug:b',1,1);
             INSERT INTO tag (id, name, color_token) VALUES (1,'RPG','red'), (2,'Co-op',''), (5,'Short','blue');
             INSERT INTO game_tag VALUES ('g1-a',1), ('g1-a',5), ('g1-b',2), ('g1-b',5);",
        )
        .unwrap();
        let t = dump(&c)
            .into_iter()
            .filter(|l| l.starts_with("tag: "))
            .collect::<Vec<_>>();
        let g = dump(&c)
            .into_iter()
            .filter(|l| l.starts_with("game_tag: "))
            .collect::<Vec<_>>();
        (t, g)
    };
    assert_eq!(links_before.len(), 4);
    let db = StateDb::open(&path).unwrap();
    assert_eq!(db.outcome, OpenOutcome::Migrated { from: 4, to: 5 });
    let after = dump(&db.conn);
    // the tag rows are the same apart from the new fold column
    let tags_after: Vec<String> = after
        .iter()
        .filter(|l| l.starts_with("tag: "))
        .map(|l| l.rsplit_once(" | ").unwrap().0.to_owned())
        .collect();
    assert_eq!(tags_after, tags_before);
    let links_after: Vec<String> = after
        .into_iter()
        .filter(|l| l.starts_with("game_tag: "))
        .collect();
    assert_eq!(links_after, links_before);
    fk_check_empty(&db.conn);
    // from here on a tag id is never reused (AUTOINCREMENT, D78)
    assert_eq!(db.create_tag("New", "").unwrap(), 6);
    db.delete_tag(6).unwrap();
    assert_eq!(db.create_tag("Newer", "").unwrap(), 7);
    // and a delete still cascades to the links
    db.delete_tag(5).unwrap();
    assert_eq!(one(&db.conn, "SELECT count(*) FROM game_tag"), 2);
}

#[test]
fn state_migration_failure_rolls_back() {
    // an error in 0005's SQL, in its Rust step, or a foreign key row found at the end: the file
    // stays at version 4, unchanged; the copy is kept; the next open migrates
    struct Clear;
    impl Drop for Clear {
        fn drop(&mut self) {
            fail::clear();
        }
    }
    let _clear = Clear;
    for case in ["sql", "rust-step", "foreign-key"] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.db");
        let before = {
            let c = v4_file(&path);
            populate_v4(&c);
            if case == "foreign-key" {
                // a session of a game that does not exist, written with the check off, in a
                // table 0005 does not copy: only the final foreign_key_check sees it
                c.pragma_update(None, "foreign_keys", "OFF").unwrap();
                c.execute(
                    "INSERT INTO play_session (game_key, started) VALUES ('g1-gone', 1)",
                    [],
                )
                .unwrap();
            }
            dump(&c)
        };
        match case {
            "sql" => fail::set("migration-5-sql"),
            "rust-step" => fail::set("0005-names"),
            _ => fail::clear(),
        }
        let err = StateDb::open(&path).err().expect(case);
        match &err {
            Error::MigrationFailed {
                failed,
                at,
                backup,
                reason,
            } => {
                assert_eq!((*failed, *at), (5, 4), "{case}");
                assert_eq!(backup.as_deref(), Some(bak(dir.path(), 4).as_path()));
                let want = match case {
                    "sql" => "test failure at migration-5-sql",
                    "rust-step" => "its Rust step",
                    _ => "foreign_key_check: 1 row(s): play_session",
                };
                assert!(reason.contains(want), "{case}: {reason}");
            }
            other => panic!("{case}: {other:?}"),
        }
        assert!(err.to_string().contains("state.db.bak-v4"), "{err}");
        fail::clear();
        {
            let c = open_plain(&path);
            assert_eq!(db::schema_version(&c).unwrap(), 4, "{case}");
            assert_eq!(dump(&c), before, "{case}: the file is unchanged");
        }
        assert!(bak(dir.path(), 4).exists(), "{case}: the copy is kept");
        if case == "foreign-key" {
            let c = open_plain(&path);
            c.execute("DELETE FROM play_session WHERE game_key='g1-gone'", [])
                .unwrap();
        }
        // the cause removed, the next start migrates
        let db = StateDb::open(&path).unwrap();
        assert_eq!(
            db.outcome,
            OpenOutcome::Migrated { from: 4, to: 5 },
            "{case}"
        );
    }
}

#[test]
fn migrate_copy_failure_aborts() {
    // R3-4: the copy before a migration is never skipped; when it cannot be made the migration
    // does not run and no `.tmp` is left
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    let before = {
        let c = v4_file(&path);
        populate_v4(&c);
        dump(&c)
    };
    fail::set("copy");
    let err = StateDb::open(&path).err();
    fail::clear();
    match err {
        Some(Error::MigrationFailed {
            failed: 5,
            at: 4,
            backup: None,
            ..
        }) => {}
        other => panic!("{other:?}"),
    }
    let c = open_plain(&path);
    assert_eq!(dump(&c), before);
    assert!(!bak(dir.path(), 4).exists());
    assert!(!dir.path().join("state.db.bak-v4.tmp").exists());
}

#[test]
fn migrate_backup_overwrites_stale_copy() {
    // spec 4.2 (R3-4): an old `state.db.bak-v4` is replaced, never kept, on every attempt: the
    // copy holds the newest rows, and so does a second attempt after a failure of 0005. The same
    // for the fold copy of one version pair.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    {
        let c = v4_file(&path);
        populate_v4(&c);
        c.execute("INSERT INTO kv VALUES ('gen','1')", []).unwrap();
    }
    // a stale copy from an earlier, abandoned attempt
    {
        let stale = v4_file(&bak(dir.path(), 4));
        stale
            .execute("INSERT INTO kv VALUES ('gen','0')", [])
            .unwrap();
    }
    fail::set("0005-names");
    let first = StateDb::open(&path);
    fail::clear();
    assert!(matches!(first, Err(Error::MigrationFailed { .. })));
    assert_eq!(
        kv(&Connection::open(bak(dir.path(), 4)).unwrap(), "gen").as_deref(),
        Some("1"),
        "the failed attempt replaced the stale copy"
    );
    open_plain(&path)
        .execute("UPDATE kv SET value='2' WHERE key='gen'", [])
        .unwrap();
    let db = StateDb::open(&path).unwrap();
    assert_eq!(db.outcome, OpenOutcome::Migrated { from: 4, to: 5 });
    let copy = Connection::open(bak(dir.path(), 4)).unwrap();
    assert_eq!(kv(&copy, "gen").as_deref(), Some("2"));
    assert_eq!(db::schema_version(&copy).unwrap(), 4);
    assert!(!dir.path().join("state.db.bak-v4.tmp").exists());
    drop(db);
    // the fold copy: a stale one of the same pair is replaced by the attempt that fails and again
    // by the one that works
    let fold_copy = db::fold_backup_name(&path, OLD_FOLD, FOLD_VERSION);
    {
        let c = open_plain(&path);
        age_folds(&c, OLD_FOLD);
        c.execute("UPDATE kv SET value='3' WHERE key='gen'", [])
            .unwrap();
        std::fs::copy(bak(dir.path(), 4), &fold_copy).unwrap();
    }
    assert_eq!(
        kv(&Connection::open(&fold_copy).unwrap(), "gen").as_deref(),
        Some("2")
    );
    fail::set("fold-rerun-step4");
    let db = StateDb::open(&path).unwrap();
    fail::clear();
    assert_eq!(kv(&db.conn, FOLD_VERSION_KEY).as_deref(), Some(OLD_FOLD));
    assert_eq!(
        kv(&Connection::open(&fold_copy).unwrap(), "gen").as_deref(),
        Some("3")
    );
    db.conn
        .execute("UPDATE kv SET value='4' WHERE key='gen'", [])
        .unwrap();
    drop(db);
    let db = StateDb::open(&path).unwrap();
    assert_eq!(
        kv(&db.conn, FOLD_VERSION_KEY).as_deref(),
        Some(FOLD_VERSION)
    );
    let copy = Connection::open(&fold_copy).unwrap();
    assert_eq!(kv(&copy, "gen").as_deref(), Some("4"));
    assert_eq!(kv(&copy, FOLD_VERSION_KEY).as_deref(), Some(OLD_FOLD));
}

#[test]
fn migrate_backup_with_held_reader() {
    // spec 4.2 (safety-9): another connection holds a read transaction while the copy is made
    // (an lco-ext reader); the copy holds the newest committed row. A WAL checkpoint cannot pass
    // the reader's snapshot, so a copy of the main file alone would miss it.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    let writer = v4_file(&path);
    populate_v4(&writer);
    let reader = Connection::open(&path).unwrap();
    reader.execute_batch("BEGIN").unwrap();
    let seen: i64 = reader
        .query_row("SELECT count(*) FROM kv", [], |r| r.get(0))
        .unwrap();
    writer
        .execute("INSERT INTO kv VALUES ('newest','row')", [])
        .unwrap();
    let db = StateDb::open(&path).unwrap();
    assert_eq!(db.outcome, OpenOutcome::Migrated { from: 4, to: 5 });
    // the reader still has its snapshot
    let still: i64 = reader
        .query_row("SELECT count(*) FROM kv", [], |r| r.get(0))
        .unwrap();
    assert_eq!(still, seen);
    let copy = Connection::open(bak(dir.path(), 4)).unwrap();
    assert_eq!(kv(&copy, "newest").as_deref(), Some("row"));
    assert_eq!(db::schema_version(&copy).unwrap(), 4);
    reader.execute_batch("COMMIT").unwrap();
}

#[test]
fn migrate_fold_backup_pruned_to_three() {
    // spec 4.2 (code-8): five fold copies, three stay (the newest), the bak-v copies are counted
    // apart and untouched; `recover` never offers a fold copy, even a valid one
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    {
        let c = v4_file(&path);
        populate_v4(&c);
        c.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
            .unwrap();
    }
    let t0 = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    let mut folds = vec![];
    for i in 0..5u64 {
        let f = db::fold_backup_name(&path, &format!("old{i}"), "f1-x-1.0");
        std::fs::copy(&path, &f).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&f)
            .unwrap()
            .set_modified(t0 + std::time::Duration::from_secs(60 * i))
            .unwrap();
        folds.push(f);
    }
    for v in [2, 3] {
        std::fs::copy(&path, bak(dir.path(), v)).unwrap();
    }
    let db = StateDb::open(&path).unwrap();
    assert_eq!(db.outcome, OpenOutcome::Migrated { from: 4, to: 5 });
    drop(db);
    let exists: Vec<bool> = folds.iter().map(|f| f.exists()).collect();
    assert_eq!(
        exists,
        vec![false, false, true, true, true],
        "newest three kept"
    );
    for v in [2, 3, 4] {
        assert!(bak(dir.path(), v).exists(), "bak-v{v}");
    }
    // recover: no daily and no bak-v copy left, only valid fold copies: a fresh file, not one
    // of them
    for v in [2, 3, 4] {
        std::fs::remove_file(bak(dir.path(), v)).unwrap();
    }
    for ext in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(dir.path().join(format!("state.db{ext}")));
    }
    std::fs::write(&path, vec![b'x'; 4096]).unwrap();
    let db = StateDb::open(&path).unwrap();
    assert!(
        matches!(db.outcome, OpenOutcome::Recovered { .. }),
        "{:?}",
        db.outcome
    );
    assert_eq!(one(&db.conn, "SELECT count(*) FROM game_identity"), 0);
    assert!(
        folds[2..].iter().all(|f| f.exists()),
        "fold copies untouched"
    );
}

#[test]
fn state_corrupt_then_restore() {
    // spec 4.2, 4.8: a damaged state.db is moved aside and the newest valid copy comes back,
    // migrated when it is older
    // 1. a version 5 file with its daily copy
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    {
        let db = StateDb::open(&path).unwrap();
        db.create_tag("kept", "").unwrap();
        db.daily_backup(1_800_000_000).unwrap().unwrap();
        db.create_tag("lost", "").unwrap();
    }
    std::fs::write(&path, vec![b'x'; 4096]).unwrap();
    let db = StateDb::open(&path).unwrap();
    match &db.outcome {
        OpenOutcome::Restored { bad, from } => {
            assert!(bad.exists());
            assert!(from.to_string_lossy().contains(".daily-"), "{from:?}");
        }
        o => panic!("{o:?}"),
    }
    assert_eq!(db.version().unwrap(), 5);
    let names: Vec<String> = db.tags().unwrap().into_iter().map(|t| t.name).collect();
    assert_eq!(names, vec!["kept"]);
    drop(db);
    // 2. the only copy is the one made before migration 0005 (version 4): restored and migrated
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    {
        let c = v4_file(&bak(dir.path(), 4));
        populate_v4(&c);
        c.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
            .unwrap();
    }
    std::fs::write(&path, vec![b'x'; 4096]).unwrap();
    let db = StateDb::open(&path).unwrap();
    match &db.outcome {
        OpenOutcome::Restored { from, .. } => assert_eq!(from, &bak(dir.path(), 4)),
        o => panic!("{o:?}"),
    }
    assert_eq!(db.version().unwrap(), 5);
    assert_eq!(db.games_with_tag(3).unwrap().len(), 3, "merged by 0005");
    assert_eq!(
        kv(&db.conn, FOLD_VERSION_KEY).as_deref(),
        Some(FOLD_VERSION)
    );
    fk_check_empty(&db.conn);
}

/// The fold version an older build stored in the tests below.
const OLD_FOLD: &str = "f0-old";

/// Make the stored folds look as an older fold left them (the raw name: case and form kept) and
/// store `fold.version` = `old`. Names the current fold makes equal are then twins only for the
/// re-run, which runs at the next open.
fn age_folds(c: &Connection, old: &str) {
    c.execute_batch(
        "DROP INDEX tag_name_fold; DROP INDEX completion_status_name_fold; DROP INDEX console_category_fold;
         UPDATE tag SET name_fold = name;
         UPDATE completion_status SET name_fold = label;
         UPDATE console_category SET name_fold = name;
         CREATE UNIQUE INDEX tag_name_fold ON tag (name_fold);
         CREATE UNIQUE INDEX completion_status_name_fold ON completion_status (name_fold);
         CREATE UNIQUE INDEX console_category_fold ON console_category (name_fold);",
    )
    .unwrap();
    c.execute(
        "UPDATE kv SET value=?1 WHERE key=?2",
        [old, FOLD_VERSION_KEY],
    )
    .unwrap();
}

/// A populated version 5 file whose folds an older fold made, with names that fold equal only
/// now: tag `CAFÉ` (13, a twin of `Café` 3, on g1-d, named by preset 3), status `WISHLIST` (key
/// `wish3`, a twin of `Wishlist`, on g1-b), the Lutris category `rpg` (lutris id 9, a twin of
/// `RPG`) and the console-only `LOCAL MULTIPLAYER` (a twin of `Local Multiplayer`).
fn aged_v5(dir: &Path) -> PathBuf {
    let path = dir.join("state.db");
    {
        let c = v4_file(&path);
        populate_v4(&c);
    }
    let db = StateDb::open(&path).unwrap();
    assert_eq!(db.outcome, OpenOutcome::Migrated { from: 4, to: 5 });
    db.take_name_merge().unwrap();
    drop(db);
    let c = open_plain(&path);
    c.execute_batch(
        "INSERT INTO console_category (name, lutris_name, name_fold, lutris_id, origin, created_at) VALUES
           ('RPG', 'RPG', 'rpg', 4, 'lutris', 1),
           ('Local Multiplayer', NULL, 'local multiplayer', NULL, 'console', 1);",
    )
    .unwrap();
    age_folds(&c, OLD_FOLD);
    c.execute_batch(
        "INSERT INTO tag (id, name, name_fold) VALUES (13, 'CAFÉ', 'CAFÉ');
         INSERT INTO game_tag VALUES ('g1-d', 13);
         INSERT INTO completion_status (key, label, name_fold) VALUES ('wish3', 'WISHLIST', 'WISHLIST');
         UPDATE game_state SET completion_id = (SELECT id FROM completion_status WHERE key='wish3')
           WHERE game_key = 'g1-b';
         INSERT INTO filter_preset (id, name, rules) VALUES
           (3, 'q', '{\"v\":1,\"all\":[{\"field\":\"state.tag\",\"op\":\"has\",\"value\":13},{\"field\":\"state.status\",\"op\":\"eq\",\"value\":\"wish3\"}]}');
         INSERT INTO console_category (name, lutris_name, name_fold, lutris_id, origin, created_at) VALUES
           ('rpg', 'rpg', 'rpg', 9, 'lutris', 2),
           ('LOCAL MULTIPLAYER', NULL, 'LOCAL MULTIPLAYER', NULL, 'console', 2);",
    )
    .unwrap();
    path
}

fn fold_copies(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.unwrap().file_name().into_string().ok())
        .filter(|n| {
            n.starts_with("state.db.bak-fold-") && !n.ends_with("-wal") && !n.ends_with("-shm")
        })
        .collect();
    v.sort();
    v
}

fn unique_fold_indexes(c: &Connection) -> i64 {
    one(
        c,
        "SELECT count(*) FROM sqlite_master WHERE type='index' AND sql LIKE 'CREATE UNIQUE INDEX%'
           AND name IN ('tag_name_fold', 'completion_status_name_fold', 'console_category_fold')",
    )
}

#[test]
fn migrate_fold_version_bump_populated() {
    // spec 4.2: the stored fold.version is older and two names now fold equal: at start every
    // name_fold is computed again, the twins merge, the unique indexes are back,
    // foreign_key_check is empty, one notice; a second start does nothing
    let dir = tempfile::tempdir().unwrap();
    let path = aged_v5(dir.path());
    let tags_before = one(&open_plain(&path), "SELECT count(*) FROM tag");
    let db = StateDb::open(&path).unwrap();
    assert_eq!(db.outcome, OpenOutcome::Current);
    let c = &db.conn;
    assert_eq!(kv(c, FOLD_VERSION_KEY).as_deref(), Some(FOLD_VERSION));
    for (table, col) in [("tag", "name"), ("completion_status", "label")] {
        let rows: Vec<(String, String)> = c
            .prepare(&format!("SELECT {col}, name_fold FROM {table}"))
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        for (name, f) in rows {
            assert_eq!(f, name_fold(&name), "{table}: {name}");
        }
    }
    assert_eq!(one(c, "SELECT count(*) FROM tag"), tags_before - 1);
    assert_eq!(one(c, "SELECT count(*) FROM tag WHERE id=13"), 0);
    let mut d = db
        .game_tags("g1-d")
        .unwrap()
        .into_iter()
        .map(|t| t.id)
        .collect::<Vec<_>>();
    d.sort();
    assert_eq!(d, vec![3, 5], "CAFÉ's link moved to Café");
    assert_eq!(db.status_of("g1-b").unwrap().as_deref(), Some("wish"));
    assert!(!db.statuses().unwrap().iter().any(|s| s.key == "wish3"));
    assert_eq!(unique_fold_indexes(c), 3);
    fk_check_empty(c);
    let notice = db.take_fold_notice().unwrap().expect("one notice");
    match &notice {
        FoldNotice::Compared {
            from,
            to,
            tags,
            statuses,
            categories,
            rules,
            ..
        } => {
            assert_eq!((from.as_str(), to.as_str()), (OLD_FOLD, FOLD_VERSION));
            assert_eq!((*tags, *statuses, *categories, *rules), (1, 1, 2, 1));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        notice.text(),
        "Names were compared again: 1 tags and 1 statuses merged, a copy was kept."
    );
    assert_eq!(db.take_fold_notice().unwrap(), None, "shown once");
    drop(db);
    // a second start does nothing: no change, no copy, no notice
    let (before, copies) = (dump(&open_plain(&path)), fold_copies(dir.path()));
    let db = StateDb::open(&path).unwrap();
    assert_eq!(dump(&db.conn), before);
    assert_eq!(fold_copies(dir.path()), copies);
    assert_eq!(db.take_fold_notice().unwrap(), None);
}

#[test]
fn migrate_fold_rerun_backup_first() {
    // spec 4.2 (r28-RQ-7): state.db is copied to state.db.bak-fold-<old>-<new> before any row
    // changes: the copy has the old folds, the twin and the old fold.version
    let dir = tempfile::tempdir().unwrap();
    let path = aged_v5(dir.path());
    let before = dump(&open_plain(&path));
    assert!(fold_copies(dir.path()).is_empty());
    drop(StateDb::open(&path).unwrap());
    let name = format!("state.db.bak-fold-{OLD_FOLD}-{FOLD_VERSION}");
    assert_eq!(fold_copies(dir.path()), vec![name.clone()]);
    let copy = open_plain(&dir.path().join(&name));
    assert_eq!(
        dump(&copy),
        before,
        "the copy is the file as it was before the re-run"
    );
    assert_eq!(kv(&copy, FOLD_VERSION_KEY).as_deref(), Some(OLD_FOLD));
    // never a candidate of recover (migrate_fold_backup_pruned_to_three)
    assert!(!dir.path().join(format!("{name}.tmp")).exists());
}

#[test]
fn migrate_fold_rerun_skips_unparsable_rule() {
    // spec 4.2: a stored rule that is not JSON is left byte-identical and counted; the others
    // are rewritten from the merged ids
    let dir = tempfile::tempdir().unwrap();
    let path = aged_v5(dir.path());
    let damaged_before: String = open_plain(&path)
        .query_row("SELECT rules FROM filter_preset WHERE id=2", [], |r| {
            r.get(0)
        })
        .unwrap();
    let db = StateDb::open(&path).unwrap();
    let c = &db.conn;
    let damaged: String = c
        .query_row("SELECT rules FROM filter_preset WHERE id=2", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(damaged.as_bytes(), damaged_before.as_bytes());
    let q = rule_of(c, "SELECT rules FROM filter_preset WHERE id=3");
    assert_eq!(q["all"][0]["value"], 3);
    assert_eq!(q["all"][1]["value"], "wish");
    match db.take_fold_notice().unwrap() {
        Some(FoldNotice::Compared {
            rules,
            rules_skipped,
            ..
        }) => assert_eq!((rules, rules_skipped), (1, 1)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn migrate_fold_rerun_console_twin_suffix() {
    // spec 4.2, 4.5: category twins are never merged: both rows stay, the unique index is back,
    // the later console-only one carries its registry id and the later Lutris one its Lutris id,
    // both marked twin-name; the names shown do not change
    let dir = tempfile::tempdir().unwrap();
    let path = aged_v5(dir.path());
    let db = StateDb::open(&path).unwrap();
    let rows: Vec<(i64, String, String, Option<i64>, String)> = db
        .conn
        .prepare(
            "SELECT id, name, name_fold, lutris_id, attention FROM console_category ORDER BY id",
        )
        .unwrap()
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(rows.len(), 4, "both rows of each pair exist");
    let (ids, rest): (Vec<i64>, Vec<_>) = rows
        .into_iter()
        .map(|(id, n, f, l, a)| (id, (n, f, l, a)))
        .unzip();
    let later_console = ids[3];
    assert_eq!(
        rest,
        vec![
            ("RPG".into(), "rpg".into(), Some(4), String::new()),
            (
                "Local Multiplayer".into(),
                "local multiplayer".into(),
                None,
                String::new()
            ),
            ("rpg".into(), "rpg#9".into(), Some(9), "twin-name".into()),
            (
                "LOCAL MULTIPLAYER".into(),
                format!("local multiplayer ({later_console})"),
                None,
                "twin-name".into()
            ),
        ]
    );
    assert_eq!(unique_fold_indexes(&db.conn), 3);
    fk_check_empty(&db.conn);
}

#[test]
fn migrate_fold_rerun_twin_suffix_unique() {
    // verification 1 (defects-4): a category really named `rpg#9` holds the fold the Lutris twin
    // `rpg` (id 9) would get: the twin gets another free fold, the re-run succeeds (it is not rolled
    // back at every start) and the unique index is back
    let dir = tempfile::tempdir().unwrap();
    let path = aged_v5(dir.path());
    open_plain(&path)
        .execute_batch(
            "INSERT INTO console_category (name, lutris_name, name_fold, lutris_id, origin, created_at)
               VALUES ('rpg#9', 'rpg#9', 'rpg#9', 11, 'lutris', 3);",
        )
        .unwrap();
    let db = StateDb::open(&path).unwrap();
    assert_eq!(
        kv(&db.conn, FOLD_VERSION_KEY).as_deref(),
        Some(FOLD_VERSION)
    );
    assert!(matches!(
        db.take_fold_notice().unwrap(),
        Some(FoldNotice::Compared { .. })
    ));
    let folds: Vec<(String, Option<i64>, String)> = db
        .conn
        .prepare("SELECT name, lutris_id, name_fold FROM console_category ORDER BY id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert!(
        folds.contains(&("rpg".into(), Some(9), "rpg#9-2".into())),
        "{folds:?}"
    );
    assert!(folds.contains(&("rpg#9".into(), Some(11), "rpg#9".into())));
    assert_eq!(unique_fold_indexes(&db.conn), 3);
}

#[test]
fn migrate_fold_rerun_failure_starts() {
    // spec 4.2: a forced failure in step (4): the re-run is rolled back, fold.version and every
    // row stay, the start completes, one notice; the next start tries again and succeeds
    let dir = tempfile::tempdir().unwrap();
    let path = aged_v5(dir.path());
    let before = dump(&open_plain(&path));
    fail::set("fold-rerun-step4");
    let db = StateDb::open(&path);
    fail::clear();
    let db = db.expect("the start completes");
    assert_eq!(kv(&db.conn, FOLD_VERSION_KEY).as_deref(), Some(OLD_FOLD));
    let notice_line = format!("kv: Text({FOLD_NOTICE_KEY:?})");
    let after: Vec<String> = dump(&db.conn)
        .into_iter()
        .filter(|l| !l.starts_with(&notice_line))
        .collect();
    assert_eq!(after, before, "nothing changed but the notice");
    assert_eq!(
        one(
            &db.conn,
            &format!("SELECT count(*) FROM kv WHERE key='{FOLD_NOTICE_KEY}'")
        ),
        1
    );
    match db.take_fold_notice().unwrap() {
        Some(FoldNotice::Failed { from, to, error }) => {
            assert_eq!((from.as_str(), to.as_str()), (OLD_FOLD, FOLD_VERSION));
            assert!(error.contains("fold-rerun-step4"), "{error}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(db.take_fold_notice().unwrap(), None, "one notice");
    assert_eq!(unique_fold_indexes(&db.conn), 3, "the old indexes are back");
    drop(db);
    let db = StateDb::open(&path).unwrap();
    assert_eq!(
        kv(&db.conn, FOLD_VERSION_KEY).as_deref(),
        Some(FOLD_VERSION)
    );
    assert!(matches!(
        db.take_fold_notice().unwrap(),
        Some(FoldNotice::Compared { .. })
    ));
}

#[test]
fn migrate_fold_rerun_keeps_gone_and_deleted_marks() {
    // verification 2 (p4-data-v2-spec-3): later twins get a unique fold, but only a row with no mark
    // becomes `twin-name`. A gone row stays gone (no tab, its clock kept), a deleted row stays deleted
    // (the start-up purge removes it) and a maybe-renamed row keeps its notice
    let dir = tempfile::tempdir().unwrap();
    let path = aged_v5(dir.path());
    let c = open_plain(&path);
    let add = |name: &str, attention: &str, gone_loads: i64, gone_since: Option<i64>| -> i64 {
        c.execute(
            "INSERT INTO console_category (name, name_fold, origin, attention, gone_loads, gone_since,
                 last_count, created_at)
             VALUES (?1, ?1, 'console', ?2, ?3, ?4, 2, 3)",
            rusqlite::params![name, attention, gone_loads, gone_since],
        )
        .unwrap();
        c.last_insert_rowid()
    };
    let plain = add("Café", "", 0, None);
    let gone = add("CAFÉ", crate::category::ATTN_GONE, 1, Some(1_790_000_000));
    let deleted = add(
        NFD_CAFE,
        crate::category::ATTN_DELETED,
        0,
        Some(1_790_000_100),
    );
    let unsure = add("cafÉ", crate::category::ATTN_MAYBE_RENAMED, 0, None);
    let marked = add("CAFé", "", 0, None);
    drop(c);
    let db = StateDb::open(&path).unwrap();
    assert!(matches!(
        db.take_fold_notice().unwrap(),
        Some(FoldNotice::Compared { .. })
    ));
    let row = |id: i64| db.console_category(id).unwrap().unwrap();
    let p = row(plain);
    assert_eq!((p.name_fold.as_str(), p.attention.as_str()), ("café", ""));
    let g = row(gone);
    assert!(!g.on_strip(), "a gone row has no tab");
    assert_eq!(
        (
            g.name_fold,
            g.attention.as_str(),
            g.gone_loads,
            g.gone_since
        ),
        (
            format!("café ({gone})"),
            crate::category::ATTN_GONE,
            1,
            Some(1_790_000_000)
        )
    );
    let d = row(deleted);
    assert_eq!(
        (d.name_fold, d.attention.as_str()),
        (format!("café ({deleted})"), crate::category::ATTN_DELETED)
    );
    let u = row(unsure);
    assert_eq!(
        (u.name_fold, u.attention.as_str()),
        (
            format!("café ({unsure})"),
            crate::category::ATTN_MAYBE_RENAMED
        )
    );
    let m = row(marked);
    assert_eq!(
        (m.name_fold, m.attention.as_str()),
        (format!("café ({marked})"), crate::category::ATTN_TWIN)
    );
    assert_eq!(db.purge_deleted_categories(1_790_000_100).unwrap(), 1);
    assert!(db.console_category(deleted).unwrap().is_none());
    assert!(!row(gone).on_strip());
    assert_eq!(unique_fold_indexes(&db.conn), 3);
}
