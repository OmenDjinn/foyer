//! Epochs and writers (spec 4.2 item 7, 9, D71): every table's write is seen by the query
//! connection, the play and field epochs follow their tables only, and in-process writers share one
//! connection and never meet `SQLITE_BUSY`.

use lco_state::identity::{self, SourceRow};
use lco_state::{Epochs, PgaCategory, StateDb};
use rusqlite::params;
use std::collections::HashMap;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn row(id: &str, slug: &str, stamp: &str) -> SourceRow {
    SourceRow {
        source_id: id.into(),
        fingerprint: format!("slug:{slug}"),
        slug: slug.into(),
        name: slug.into(),
        detail: format!("{slug}-{stamp}"),
        uninstalled: false,
    }
}

fn file_db(dir: &tempfile::TempDir) -> StateDb {
    StateDb::open(&dir.path().join("state.db")).unwrap()
}

fn tables(db: &StateDb) -> Vec<String> {
    let mut st = db
        .conn
        .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .unwrap();
    st.query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

/// At least one row in every table of a version 5 file.
fn populate(db: &StateDb) -> String {
    let plan = identity::scan(db, "lutris", &[row("1", "one", "1700000001")], true, 1).unwrap();
    let k = plan.keys["1"].clone();
    let t = db.create_tag("Co-op", "").unwrap();
    db.tag_game(&k, t).unwrap();
    db.set_status(&k, Some("playing")).unwrap();
    let f = db
        .create_custom_field("Mood", lco_base::CustomKind::MultiEnum, &["calm".into()])
        .unwrap();
    db.set_custom(
        &k,
        &f.key,
        Some(lco_state::store::CustomValue::Multi(vec!["calm".into()])),
    )
    .unwrap();
    db.create_custom_field("Score", lco_base::CustomKind::Number, &[])
        .unwrap();
    db.set_custom(&k, "score", Some(lco_state::store::CustomValue::Num(3.0)))
        .unwrap();
    db.set_override(&k, "genre", Some("RPG"), None, 2).unwrap();
    let s = db.session_start(&k, 3, "console").unwrap();
    db.session_end(s, 9, 6, 0).unwrap();
    db.set_play_external(&k, 60, Some(5), "steam", 5).unwrap();
    db.save_preset("P", r#"{"all":[]}"#, None, "{}").unwrap();
    db.create_smart_playlist("S", r#"{"all":[]}"#, "{}", None, &[])
        .unwrap();
    db.reconcile_console_categories(
        Some(&[PgaCategory {
            id: 3,
            name: "RPG".into(),
            members: vec![k.clone()],
        }]),
        true,
        false,
        5,
    )
    .unwrap();
    db.kv_set("x", "1").unwrap();
    db.theme_store_set("base", "k", "v").unwrap();
    db.conn
        .execute_batch(
            "INSERT INTO playlist (name, kind, rules) VALUES ('M', 'manual', '{}');
             INSERT INTO ext_state (ext_id, enabled) VALUES ('lco.x', 1);
             INSERT INTO ext_consent (ext_id, version, perms_hash, granted_at) VALUES ('lco.x', '1', 'h', 1);
             INSERT INTO ext_event_queue (ext_id, event, payload, created_at) VALUES ('lco.x', 'e', '{}', 1);
             INSERT INTO ext_kv (ext_id, key, value) VALUES ('lco.x', 'k', 'v');",
        )
        .unwrap();
    for sql in [
        "INSERT INTO game_key_alias (old_key, new_key, reason, created_at) VALUES ('g1-old', ?1, 'rekey', 1)",
        "INSERT INTO achievement_summary (game_key, unlocked, total, source, fetched_at) VALUES (?1, 1, 2, 'steam', 1)",
        "INSERT INTO playlist_item (playlist_id, game_key, pos)
         VALUES ((SELECT id FROM playlist WHERE name = 'M'), ?1, 1)",
        "INSERT INTO properties_edit (game_key, configpath, at, helper_version, lutris_version, backup_path, changes, result)
         VALUES (?1, 'one-1700000001', 1, '1', '0.5.22', '/b', '{}', 'ok')",
        "INSERT INTO library_record (source, external_id, game_key, record, fetched_at) VALUES ('lco.x', 'r1', ?1, '{}', 1)",
    ] {
        db.conn.execute(sql, [&k]).unwrap();
    }
    k
}

#[test]
fn state_epoch_every_table() {
    let dir = tempfile::tempdir().unwrap();
    let w = file_db(&dir);
    let k = populate(&w);
    let empty: Vec<String> = tables(&w)
        .into_iter()
        .filter(|t| {
            w.conn
                .query_row(&format!("SELECT COUNT(*) FROM \"{t}\""), [], |r| {
                    r.get::<_, i64>(0)
                })
                .unwrap()
                == 0
        })
        .collect();
    assert!(
        empty.is_empty(),
        "populate() must give these tables a row: {empty:?}"
    );
    let reader = w.connect_more().unwrap();
    // one minimal write per table, on the writer connection: the reader's state epoch moves. The write
    // takes one row out and puts it back unchanged (an UPDATE to the same value writes no page, so it
    // is no write); foreign keys are off on the writer for it, so nothing cascades.
    w.conn.pragma_update(None, "foreign_keys", "OFF").unwrap();
    for t in tables(&w) {
        let cols: Vec<String> = {
            let mut st = w
                .conn
                .prepare(&format!("PRAGMA table_info(\"{t}\")"))
                .unwrap();
            st.query_map([], |r| r.get(1))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap()
        };
        let list = cols
            .iter()
            .map(|c| format!("\"{c}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let has_rowid = w
            .conn
            .prepare(&format!("SELECT rowid FROM \"{t}\" LIMIT 0"))
            .is_ok();
        let sql = if has_rowid {
            format!(
                "CREATE TEMP TABLE c AS SELECT rowid AS rid, {list} FROM \"{t}\" WHERE rowid = (SELECT MIN(rowid) FROM \"{t}\");
                 DELETE FROM \"{t}\" WHERE rowid = (SELECT rid FROM c);
                 INSERT INTO \"{t}\" (rowid, {list}) SELECT rid, {list} FROM c;"
            )
        } else {
            format!(
                "CREATE TEMP TABLE c AS SELECT {list} FROM \"{t}\";
                 DELETE FROM \"{t}\";
                 INSERT INTO \"{t}\" ({list}) SELECT {list} FROM c;"
            )
        };
        let before = reader.epochs().unwrap();
        let rows_before: i64 = w
            .conn
            .query_row(&format!("SELECT COUNT(*) FROM \"{t}\""), [], |r| r.get(0))
            .unwrap();
        w.conn
            .execute_batch(&format!("BEGIN; {sql} DROP TABLE c; COMMIT;"))
            .unwrap();
        let rows_after: i64 = w
            .conn
            .query_row(&format!("SELECT COUNT(*) FROM \"{t}\""), [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows_before, rows_after, "{t}");
        let after = reader.epochs().unwrap();
        assert_ne!(
            before.state, after.state,
            "a write of {t} is not seen by the query connection"
        );
    }
    w.conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    assert!(
        lco_state::db::foreign_key_problems(&w.conn)
            .unwrap()
            .is_empty()
    );
    // the trigger tables: each of insert, update and delete bumps its own epoch and not the other
    let kk = k.as_str();
    let bump = |sql: &str, name: &str| {
        let before = reader.epochs().unwrap();
        // a statement with `?1` gets the game key
        let n = w.conn.prepare(sql).unwrap().parameter_count();
        w.conn
            .execute(sql, rusqlite::params_from_iter(std::iter::repeat_n(kk, n)))
            .unwrap();
        let after = reader.epochs().unwrap();
        let (own, other) = match name {
            "play" => ((before.play, after.play), (before.field, after.field)),
            _ => ((before.field, after.field), (before.play, after.play)),
        };
        assert_eq!(own.1, own.0 + 1, "{sql}: the {name} epoch");
        assert_eq!(other.0, other.1, "{sql}: the other epoch");
    };
    bump(
        "INSERT INTO play_session (game_key, started) VALUES (?1, 20)",
        "play",
    );
    bump(
        "UPDATE play_session SET seconds_active = 7 WHERE started = 20",
        "play",
    );
    bump("DELETE FROM play_session WHERE started = 20", "play");
    bump("DELETE FROM play_external WHERE game_key = ?1", "play");
    bump(
        "INSERT INTO play_external (game_key, total_seconds, source, fetched_at) VALUES (?1, 1, 'steam', 1)",
        "play",
    );
    bump("UPDATE play_external SET total_seconds = 2", "play");
    bump(
        "INSERT INTO field_value (game_key, field, source, v_num, fetched_at) VALUES (?1, 'x.a.b', 'lco.x', 1, 1)",
        "field",
    );
    bump(
        "UPDATE field_value SET v_num = 2 WHERE field = 'x.a.b'",
        "field",
    );
    bump("DELETE FROM field_value WHERE field = 'x.a.b'", "field");
    // a tag, status, preset or category commit moves the state epoch only
    let before = reader.epochs().unwrap();
    let t = w.create_tag("Another", "").unwrap();
    w.tag_game(&k, t).unwrap();
    w.set_status(&k, Some("beaten")).unwrap();
    w.save_preset("Q", r#"{"all":[]}"#, None, "{}").unwrap();
    let after = reader.epochs().unwrap();
    assert_ne!(before.state, after.state);
    assert_eq!((before.play, before.field), (after.play, after.field));
}

#[test]
fn state_epoch_trigger_cost() {
    let dir = tempfile::tempdir().unwrap();
    let db = file_db(&dir);
    db.conn
        .execute_batch(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000)
             INSERT INTO game_identity (game_key, source, source_id, fingerprint, first_seen, last_seen)
             SELECT printf('g1-%016x', i), 'lutris', i, 'slug:' || i, 1, 1 FROM n;",
        )
        .unwrap();
    let field_before: i64 = db.epochs().unwrap().field;
    // 20,000 field_value rows in one transaction, each firing the field epoch trigger: under 300 ms
    // (the best of three runs, so a busy machine does not fail it by chance)
    let mut best = Duration::MAX;
    for _ in 0..3 {
        db.conn.execute("DELETE FROM field_value", []).unwrap();
        let start = Instant::now();
        let tx = db.conn.unchecked_transaction().unwrap();
        {
            let mut st = tx
                .prepare(
                    "INSERT INTO field_value (game_key, field, source, v_num, fetched_at) VALUES (?1, ?2, 'lco.x', ?3, 1)",
                )
                .unwrap();
            for g in 1..=1000 {
                let key = format!("g1-{g:016x}");
                for f in 0..20 {
                    st.execute(params![key, format!("x.lco.x.f{f}"), f])
                        .unwrap();
                }
            }
        }
        tx.commit().unwrap();
        best = best.min(start.elapsed());
    }
    let n: i64 = db
        .conn
        .query_row("SELECT COUNT(*) FROM field_value", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 20_000);
    let field_after = db.epochs().unwrap().field;
    // three runs of 20,000 inserts and two deletes of 20,000 rows, each row firing the trigger
    assert_eq!(
        field_after - field_before,
        3 * 20_000 + 2 * 20_000,
        "the trigger fired per row"
    );
    eprintln!("20,000 field_value rows with the epoch trigger: {best:?} (best of 3)");
    assert!(best < Duration::from_millis(300), "{best:?}");
}

#[test]
fn state_two_writers_epoch() {
    let dir = tempfile::tempdir().unwrap();
    let writer = Arc::new(Mutex::new(file_db(&dir)));
    let (cat_id, first_key) = {
        let w = writer.lock().unwrap();
        let p = identity::scan(&w, "lutris", &[row("7", "army", "1794921589")], true, 1).unwrap();
        let k = p.keys["7"].clone();
        w.reconcile_console_categories(
            Some(&[PgaCategory {
                id: 3,
                name: "RPG".into(),
                members: vec![k.clone()],
            }]),
            true,
            false,
            1,
        )
        .unwrap();
        (w.console_categories().unwrap()[0].id, k)
    };
    // thread B, the query thread: its own connection and a cache keyed on the epochs it read
    let reader = writer.lock().unwrap().connect_more().unwrap();
    let mut cache: HashMap<Epochs, (Vec<String>, Vec<i64>)> = HashMap::new();
    let misses = std::cell::Cell::new(0);
    let mut lookup = |reader: &StateDb| {
        let e = reader.epochs().unwrap();
        cache
            .entry(e)
            .or_insert_with(|| {
                misses.set(misses.get() + 1);
                let keys: Vec<String> = {
                    let mut st = reader
                        .conn
                        .prepare("SELECT game_key FROM game_identity WHERE state='active' ORDER BY game_key")
                        .unwrap();
                    st.query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
                };
                // the registry ids a rule on `lutris.category` can match (the others are `missing`)
                let live: Vec<i64> = reader
                    .console_categories()
                    .unwrap()
                    .into_iter()
                    .filter(|c| c.rule_target())
                    .map(|c| c.id)
                    .collect();
                (keys, live)
            })
            .clone()
    };
    let r0 = lookup(&reader);
    assert_eq!(r0, (vec![first_key.clone()], vec![cat_id]));
    assert_eq!(lookup(&reader), r0);
    assert_eq!(misses.get(), 1, "a second lookup with no commit is a hit");
    // thread A: an identity scan that retires the key and mints another (id 7 now another game)
    let (go, done) = (mpsc::channel::<()>(), mpsc::channel::<String>());
    let w2 = Arc::clone(&writer);
    let a = std::thread::spawn(move || {
        go.1.recv().unwrap();
        let w = w2.lock().unwrap();
        let p = identity::scan(&w, "lutris", &[row("7", "zelda", "1800000000")], true, 2).unwrap();
        done.0.send(p.keys["7"].clone()).unwrap();
        // the next step: a reconcile that finds RPG gone
        go.1.recv().unwrap();
        w.reconcile_console_categories(Some(&[]), true, false, 3)
            .unwrap();
        done.0.send(String::new()).unwrap();
    });
    go.0.send(()).unwrap();
    let new_key = done.1.recv().unwrap();
    assert_ne!(new_key, first_key);
    let r1 = lookup(&reader);
    assert_eq!(misses.get(), 2, "A's commit changed B's key");
    assert_eq!(
        r1.0,
        std::slice::from_ref(&new_key),
        "the new result lists the new key, not the retired one"
    );
    go.0.send(()).unwrap();
    done.1.recv().unwrap();
    let r2 = lookup(&reader);
    assert_eq!(misses.get(), 3);
    assert!(
        r2.1.is_empty(),
        "the gone row gives the rule a missing node"
    );
    a.join().unwrap();
}

#[test]
fn state_no_busy_between_inproc_writers() {
    let dir = tempfile::tempdir().unwrap();
    let writer = Arc::new(Mutex::new(file_db(&dir)));
    let keys: Vec<String> = {
        let w = writer.lock().unwrap();
        let rows: Vec<SourceRow> = (1..=4)
            .map(|i| row(&i.to_string(), &format!("g{i}"), "1700000000"))
            .collect();
        let p = identity::scan(&w, "lutris", &rows, true, 1).unwrap();
        (1..=4).map(|i| p.keys[&i.to_string()].clone()).collect()
    };
    // the query thread reads all the time on its own connection
    let reader = writer.lock().unwrap().connect_more().unwrap();
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop_r = Arc::clone(&stop);
    let reads = std::thread::spawn(move || {
        let mut n = 0u64;
        let mut errors = Vec::new();
        while !stop_r.load(std::sync::atomic::Ordering::Relaxed) {
            match reader.epochs().and_then(|_| reader.tags()) {
                Ok(_) => n += 1,
                Err(e) => errors.push(e.to_string()),
            }
        }
        (n, errors)
    });
    // four writer threads, 200 transactions each, through the one writer connection (D71)
    let threads: Vec<_> = (0..4)
        .map(|t| {
            let w = Arc::clone(&writer);
            let k = keys[t].clone();
            std::thread::spawn(move || {
                let mut errors = Vec::new();
                for i in 0..200 {
                    let db = w.lock().unwrap();
                    let r = db
                        .create_tag(&format!("t{t}-{i}"), "")
                        .and_then(|id| db.tag_game(&k, id))
                        .and_then(|_| {
                            db.set_status(&k, Some(if i % 2 == 0 { "playing" } else { "beaten" }))
                        });
                    if let Err(e) = r {
                        errors.push(e.to_string());
                    }
                }
                errors
            })
        })
        .collect();
    let mut errors: Vec<String> = threads
        .into_iter()
        .flat_map(|t| t.join().unwrap())
        .collect();
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let (reads_done, read_errors) = reads.join().unwrap();
    errors.extend(read_errors);
    assert!(
        errors.is_empty(),
        "{} errors, first: {:?}",
        errors.len(),
        errors.first()
    );
    let w = writer.lock().unwrap();
    assert_eq!(w.tags().unwrap().len(), 800);
    assert!(reads_done > 0);
}

#[test]
fn baseline_bumps_the_play_epoch_only_when_it_changes() {
    let db = StateDb::open_memory().unwrap();
    let k = identity::scan(&db, "lutris", &[row("1", "one", "1")], true, 1)
        .unwrap()
        .keys["1"]
        .clone();
    let e = |db: &StateDb| db.epochs().unwrap().play;
    let e0 = e(&db);
    assert!(db.set_lutris_baseline(&k, 2.0, Some(100), 5).unwrap());
    assert_eq!(e(&db), e0 + 1);
    // every library read calls it again with the same values: no write, no rebuild of t_play
    for _ in 0..3 {
        assert!(!db.set_lutris_baseline(&k, 2.0, Some(100), 6).unwrap());
    }
    assert_eq!(e(&db), e0 + 1);
}
