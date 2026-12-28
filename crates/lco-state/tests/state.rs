use lco_state::db::{self, MIGRATIONS};
use lco_state::ext::{EXT_KV_KEY_MAX, EXT_KV_KEYS_MAX, EXT_KV_LIMIT, QUEUE_MAX};
use lco_state::identity::{self, SourceRow};
use lco_state::store::{CustomValue, FieldRow};
use lco_state::{Error, OpenOutcome, StateDb};
use rusqlite::Connection;

fn key(db: &StateDb, id: &str) -> String {
    let rows = [SourceRow {
        source_id: id.into(),
        fingerprint: format!("slug:{id}:wine"),
        slug: id.into(),
        name: id.into(),
        detail: id.into(),
        uninstalled: false,
    }];
    identity::scan(db, "lutris", &rows, true, 1).unwrap().keys[id].clone()
}

#[test]
fn empty_file_gets_every_migration() {
    let dir = tempfile::tempdir().unwrap();
    let db = StateDb::open(&dir.path().join("state.db")).unwrap();
    assert_eq!(db.outcome, OpenOutcome::Fresh);
    assert_eq!(db.version().unwrap(), db::LATEST);
    let jm: String = db
        .conn
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    assert_eq!(jm, "wal");
    let fk: i64 = db
        .conn
        .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
        .unwrap();
    assert_eq!(fk, 1);
    // reopening is a no-op
    drop(db);
    let db = StateDb::open(&dir.path().join("state.db")).unwrap();
    assert_eq!(db.outcome, OpenOutcome::Current);
}

#[test]
fn older_file_migrates_with_a_backup_and_keeps_its_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    {
        let c = Connection::open(&path).unwrap();
        c.execute_batch(MIGRATIONS[0].2).unwrap();
        c.execute("INSERT INTO kv VALUES ('keep','me')", [])
            .unwrap();
    }
    let db = StateDb::open(&path).unwrap();
    assert_eq!(
        db.outcome,
        OpenOutcome::Migrated {
            from: 1,
            to: db::LATEST
        }
    );
    assert_eq!(db.kv_get("keep").unwrap().as_deref(), Some("me"));
    assert!(dir.path().join("state.db.bak-v1").exists());
    // the backup is the OLD schema
    let b = Connection::open(dir.path().join("state.db.bak-v1")).unwrap();
    assert_eq!(db::schema_version(&b).unwrap(), 1);
}

#[test]
fn only_three_backups_are_kept() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    for v in 1..=5 {
        std::fs::write(dir.path().join(format!("state.db.bak-v{v}")), b"x").unwrap();
    }
    let c = Connection::open(&path).unwrap();
    c.execute_batch(MIGRATIONS[0].2).unwrap();
    drop(c);
    StateDb::open(&path).unwrap();
    let mut names: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.contains(".bak-v"))
        .collect();
    names.sort();
    assert_eq!(
        names,
        vec!["state.db.bak-v3", "state.db.bak-v4", "state.db.bak-v5"]
    );
    assert_eq!(names.len(), 3);
}

#[test]
fn corrupt_file_is_moved_aside_and_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    std::fs::write(
        &path,
        b"this is definitely not a sqlite database, it is long enough to have a header.....",
    )
    .unwrap();
    let db = StateDb::open(&path).unwrap();
    match &db.outcome {
        OpenOutcome::Recovered { bad } => assert!(bad.exists()),
        o => panic!("expected recovery, got {o:?}"),
    }
    assert_eq!(db.version().unwrap(), db::LATEST);
}

#[test]
fn newer_file_opens_read_only_and_refuses_writes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    {
        let db = StateDb::open(&path).unwrap();
        db.conn
            .execute("INSERT INTO schema_version VALUES (99, 'future', 1)", [])
            .unwrap();
        db.kv_set("a", "b").unwrap();
    }
    let db = StateDb::open(&path).unwrap();
    assert_eq!(db.outcome, OpenOutcome::ReadOnlyNewer { found: 99 });
    assert!(db.is_read_only());
    assert_eq!(db.kv_get("a").unwrap().as_deref(), Some("b"));
    assert!(matches!(db.kv_set("a", "c"), Err(Error::ReadOnly { .. })));
}

#[test]
fn foreign_keys_and_unique_active_identity_are_enforced() {
    let db = StateDb::open_memory().unwrap();
    assert!(
        db.tag_game("g1-doesnotexist", 1).is_err(),
        "unknown game key"
    );
    let k = key(&db, "1");
    let dup = db.conn.execute(
        "INSERT INTO game_identity (game_key, source, source_id, fingerprint, first_seen, last_seen)
         VALUES ('g1-x','lutris','1','cfg:other',1,1)",
        [],
    );
    assert!(dup.is_err(), "two active identities for one Lutris id");
    assert!(k.starts_with("g1-"));
}

#[test]
fn state_attach_pga_read_only() {
    let dir = tempfile::tempdir().unwrap();
    let pga = dir.path().join("pga with space.db");
    {
        let c = Connection::open(&pga).unwrap();
        c.execute_batch("CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT); INSERT INTO games VALUES (900001,'Fixture');").unwrap();
    }
    let db = StateDb::open_memory().unwrap();
    db::attach_pga(&db.conn, &pga, "pga").unwrap();
    let n: String = db
        .conn
        .query_row("SELECT name FROM pga.games", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, "Fixture");
    for sql in [
        "INSERT INTO pga.games VALUES (1,'x')",
        "DELETE FROM pga.games",
        "UPDATE pga.games SET name='y'",
        "DROP TABLE pga.games",
    ] {
        assert!(db.conn.execute(sql, []).is_err(), "{sql} must fail");
    }
    // the file is untouched
    let c = Connection::open(&pga).unwrap();
    let n: i64 = c
        .query_row("SELECT count(*) FROM games", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);
    assert!(db::attach_pga(&db.conn, &pga, "bad alias;").is_err());
}

#[test]
fn wal_allows_a_reader_during_a_write_transaction() {
    let dir = tempfile::tempdir().unwrap();
    let db = StateDb::open(&dir.path().join("state.db")).unwrap();
    db.kv_set("a", "1").unwrap();
    let reader = db.connect_more().unwrap();
    db.conn
        .execute_batch("BEGIN IMMEDIATE; UPDATE kv SET value='2' WHERE key='a';")
        .unwrap();
    // reader sees the committed value, is not blocked
    assert_eq!(reader.kv_get("a").unwrap().as_deref(), Some("1"));
    db.conn.execute_batch("COMMIT").unwrap();
    assert_eq!(reader.kv_get("a").unwrap().as_deref(), Some("2"));
}

#[test]
fn play_view_prefers_external_playtime_then_sessions() {
    let db = StateDb::open_memory().unwrap();
    let k = key(&db, "1");
    // nothing known: NULL, never 0 (r4-SD-5)
    assert_eq!(db.play_of(&k).unwrap().unwrap().total_seconds, None);
    assert_eq!(db.play_of(&k).unwrap().unwrap().source, None);
    // the Lutris baseline is a source; a store number replaces it, and it never replaces a store
    assert!(db.set_lutris_baseline(&k, 12.5, Some(900), 1).unwrap());
    let p = db.play_of(&k).unwrap().unwrap();
    assert_eq!(
        (p.total_seconds, p.source.as_deref()),
        (Some(45000), Some("lutris"))
    );
    assert!(
        db.set_lutris_baseline(&k, 0.0, None, 2).unwrap(),
        "zero clears the baseline"
    );
    assert_eq!(db.play_of(&k).unwrap().unwrap().total_seconds, None);
    db.set_play_external(&k, 7200, None, "steam", 3).unwrap();
    assert!(!db.set_lutris_baseline(&k, 99.0, Some(5), 4).unwrap());
    assert_eq!(db.play_of(&k).unwrap().unwrap().total_seconds, Some(7200));
    db.conn.execute("DELETE FROM play_external", []).unwrap();
    let s = db.session_start(&k, 1000, "console").unwrap();
    db.session_heartbeat(s, 1100, 90, 10).unwrap();
    // crash: never ended; closed at the last heartbeat
    assert_eq!(db.close_stale_sessions().unwrap(), 1);
    let p = db.play_of(&k).unwrap().unwrap();
    assert_eq!(
        (
            p.total_seconds,
            p.sessions,
            p.last_played,
            p.source.as_deref()
        ),
        (Some(90), 1, Some(1100), Some("console"))
    );
    let s2 = db.session_start(&k, 2000, "console").unwrap();
    db.session_end(s2, 2600, 600, 0).unwrap();
    assert_eq!(db.play_of(&k).unwrap().unwrap().total_seconds, Some(690));
    db.set_play_external(&k, 36000, Some(5000), "steam", 1)
        .unwrap();
    let p = db.play_of(&k).unwrap().unwrap();
    assert_eq!(
        (p.total_seconds, p.source.as_deref(), p.sessions),
        (Some(36000), Some("steam"), 2)
    );
}

#[test]
fn tags_statuses_ratings_notes() {
    let db = StateDb::open_memory().unwrap();
    let k = key(&db, "1");
    let a = db.create_tag("Co-op", "").unwrap();
    assert_eq!(
        db.create_tag("co-op", "").unwrap(),
        a,
        "tag names are case-insensitive"
    );
    db.tag_game(&k, a).unwrap();
    db.tag_game(&k, a).unwrap();
    assert_eq!(db.game_tags(&k).unwrap().len(), 1);
    assert_eq!(db.games_with_tag(a).unwrap(), vec![k.clone()]);
    db.delete_tag(a).unwrap();
    assert!(db.game_tags(&k).unwrap().is_empty());
    assert_eq!(db.statuses().unwrap().len(), 7);
    db.set_status(&k, Some("beaten")).unwrap();
    assert_eq!(db.status_of(&k).unwrap().as_deref(), Some("beaten"));
    assert!(db.set_status(&k, Some("nonsense")).is_err());
    db.set_status(&k, None).unwrap();
    assert_eq!(db.status_of(&k).unwrap(), None);
    db.set_rating(&k, Some(8.5)).unwrap();
    assert_eq!(db.rating_of(&k).unwrap(), Some(8.5));
    assert!(db.set_rating(&k, Some(11.0)).is_err());
    db.set_notes(&k, "hello").unwrap();
    assert_eq!(db.notes_of(&k).unwrap(), "hello");
}

#[test]
fn overrides_sit_beside_source_values() {
    let db = StateDb::open_memory().unwrap();
    let k = key(&db, "1");
    let src = FieldRow {
        field: "genre".into(),
        source: "igdb".into(),
        v_text: Some("RPG".into()),
        v_num: None,
        display: Some("RPG".into()),
        override_: false,
        fetched_at: 5,
        as_of: Some(4),
        confidence: None,
    };
    db.put_field(&k, &src).unwrap();
    db.set_override(&k, "genre", Some("Roguelike"), None, 10)
        .unwrap();
    let rows = db.field_rows(&k).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(
        rows[0].override_ && rows[0].v_text.as_deref() == Some("Roguelike"),
        "override sorts first"
    );
    db.clear_override(&k, "genre").unwrap();
    assert_eq!(db.field_rows(&k).unwrap().len(), 1);
    db.delete_source_fields(&k, "igdb").unwrap();
    assert!(db.field_rows(&k).unwrap().is_empty());
}

#[test]
fn custom_fields_presets_playlists() {
    let db = StateDb::open_memory().unwrap();
    let k = key(&db, "1");
    use lco_base::CustomKind;
    db.create_custom_field(
        "Mood",
        CustomKind::MultiEnum,
        &["calm".into(), "tense".into()],
    )
    .unwrap();
    db.create_custom_field("Score", CustomKind::Number, &[])
        .unwrap();
    db.create_custom_field("Owned", CustomKind::Bool, &[])
        .unwrap();
    db.set_custom(
        &k,
        "mood",
        Some(CustomValue::Multi(vec!["tense".into(), "calm".into()])),
    )
    .unwrap();
    assert_eq!(
        db.custom_of(&k, "mood").unwrap(),
        Some(CustomValue::Multi(vec!["calm".into(), "tense".into()]))
    );
    db.set_custom(&k, "score", Some(CustomValue::Num(7.5)))
        .unwrap();
    assert_eq!(
        db.custom_of(&k, "score").unwrap(),
        Some(CustomValue::Num(7.5))
    );
    db.set_custom(&k, "owned", Some(CustomValue::Bool(true)))
        .unwrap();
    assert_eq!(
        db.custom_of(&k, "owned").unwrap(),
        Some(CustomValue::Bool(true))
    );
    assert!(
        db.set_custom(&k, "score", Some(CustomValue::Text("x".into())))
            .is_err()
    );
    // the failed call must not have erased the stored value (r11-SS-10)
    assert_eq!(
        db.custom_of(&k, "score").unwrap(),
        Some(CustomValue::Num(7.5))
    );
    db.set_custom(&k, "score", None).unwrap();
    assert_eq!(db.custom_of(&k, "score").unwrap(), None);
    assert!(
        db.create_custom_field("X", CustomKind::Number, &["one".into()])
            .is_err(),
        "a number field has no options"
    );

    let rules = r#"{"all":[{"field":"core.installed","op":"eq","value":true}]}"#;
    let p = db
        .save_preset("Installed", rules, Some("core.platform"), "{}")
        .unwrap();
    assert_eq!(db.presets().unwrap()[0].id, p);
    assert!(db.save_preset("bad", "{not json", None, "{}").is_err());
    db.delete_preset(p).unwrap();
    assert!(db.presets().unwrap().is_empty());

    // a manual playlist (phase 4 makes none, D37; an older file may hold one)
    db.conn
        .execute(
            "INSERT INTO playlist (name, kind, rules) VALUES ('Weekend', 'manual', '{}')",
            [],
        )
        .unwrap();
    let pl = db.conn.last_insert_rowid();
    db.playlist_add(pl, &k).unwrap();
    db.playlist_add(pl, &k).unwrap();
    assert_eq!(db.playlist_items(pl).unwrap(), vec![k.clone()]);
    db.playlist_remove(pl, &k).unwrap();
    assert!(db.playlist_items(pl).unwrap().is_empty());
    db.delete_playlist(pl).unwrap();
}

#[test]
fn extension_tables() {
    let db = StateDb::open_memory().unwrap();
    // state and consent
    assert!(!db.ext_state("a.b").unwrap().enabled);
    db.consent_grant("a.b", "1.0.0", "h1", 1).unwrap();
    assert_eq!(db.consent_hash("a.b").unwrap().as_deref(), Some("h1"));
    db.ext_set_enabled("a.b", true, "").unwrap();
    assert_eq!(db.ext_record_failure("a.b", 5, "boom").unwrap(), 1);
    assert_eq!(db.ext_record_failure("a.b", 6, "boom").unwrap(), 2);
    db.ext_reset_failures("a.b").unwrap();
    assert_eq!(db.ext_state("a.b").unwrap().failures, 0);
    db.consent_revoke("a.b").unwrap();
    assert_eq!(db.consent_hash("a.b").unwrap(), None);
    // events: ordered, ack, cap, expiry
    let now = 1_000_000;
    for i in 0..(QUEUE_MAX + 5) {
        db.queue_event("a.b", "game.stopped", &format!("{{\"n\":{i}}}"), now + i)
            .unwrap();
    }
    let p = db.pending_events("a.b", now + 100).unwrap();
    assert_eq!(p.len() as i64, QUEUE_MAX);
    assert!(p[0].payload.contains("\"n\":5"), "the oldest were dropped");
    db.event_attempt(p[0].id, now).unwrap();
    db.event_ack(p[0].id, now).unwrap();
    assert_eq!(
        db.pending_events("a.b", now + 100).unwrap().len() as i64,
        QUEUE_MAX - 1
    );
    assert!(
        db.pending_events("a.b", now + 8 * 24 * 3600)
            .unwrap()
            .is_empty(),
        "expired after 7 days"
    );
    // kv limit
    db.ext_kv_set("a.b", "k", "v").unwrap();
    assert_eq!(db.ext_kv_get("a.b", "k").unwrap().as_deref(), Some("v"));
    assert!(matches!(
        db.ext_kv_set("a.b", "big", &"x".repeat(EXT_KV_LIMIT)),
        Err(Error::Limit(_))
    ));
    db.ext_kv_set("a.b", "k", &"y".repeat(EXT_KV_LIMIT - 10))
        .unwrap();
    // housekeeping prunes at start and then at most daily (r11-SS-8)
    db.queue_event("hk", "game.stopped", "{}", 1).unwrap();
    assert_eq!(
        db.housekeeping(10 * 86_400).unwrap(),
        Some(1),
        "the 9-day-old event goes"
    );
    assert_eq!(
        db.housekeeping(10 * 86_400 + 60).unwrap(),
        None,
        "not due again"
    );
    assert!(db.housekeeping(11 * 86_400 + 1).unwrap().is_some());
    // keys count bytes, reject NUL and long keys, and the number of keys is capped (r11-SS-4)
    assert!(matches!(
        db.ext_kv_set("nul", "\0a", "v"),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        db.ext_kv_set("nul", &"k".repeat(EXT_KV_KEY_MAX + 1), "v"),
        Err(Error::Limit(_))
    ));
    // 3-byte characters: 30_000 chars are 90_000 bytes, over the limit although under it as chars
    assert!(matches!(
        db.ext_kv_set("nul", "k", &"\u{20ac}".repeat(30_000)),
        Err(Error::Limit(_))
    ));
    for i in 0..EXT_KV_KEYS_MAX {
        db.ext_kv_set("many", &format!("k{i}"), "v").unwrap();
    }
    assert!(matches!(
        db.ext_kv_set("many", "one-too-many", "v"),
        Err(Error::Limit(_))
    ));
    db.ext_kv_set("many", "k0", "w").unwrap(); // replacing a key is still fine
    // ext_forget removes kv, queued events and library records too (r11-SS-8)
    db.queue_event("many", "game.stopped", "{}", 1).unwrap();
    db.upsert_library_record("many", "x:1", None, "{}", 1)
        .unwrap();
    db.ext_forget("many").unwrap();
    assert_eq!(db.ext_kv_get("many", "k0").unwrap(), None);
    assert!(db.pending_events("many", 2).unwrap().is_empty());
    assert!(db.library_records("many").unwrap().is_empty());
    // library records are never deleted by a scan
    db.upsert_library_record("steam-local", "steam:1", None, "{}", 1)
        .unwrap();
    db.upsert_library_record("steam-local", "steam:2", None, "{}", 1)
        .unwrap();
    db.library_records_scan_done("steam-local", &["steam:1".into()])
        .unwrap();
    db.library_records_scan_done("steam-local", &["steam:1".into()])
        .unwrap();
    let r = db.library_records("steam-local").unwrap();
    assert_eq!(r.len(), 2);
    assert_eq!((r[0].missing_scans, r[1].missing_scans), (0, 2));
    db.upsert_library_record("steam-local", "steam:2", None, "{}", 2)
        .unwrap();
    assert_eq!(
        db.library_records("steam-local").unwrap()[1].missing_scans,
        0
    );
}

#[test]
fn migration_4_keeps_data_and_a_deleted_status_clears_instead_of_failing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    {
        let c = Connection::open(&path).unwrap();
        c.pragma_update(None, "foreign_keys", "ON").unwrap();
        for m in &MIGRATIONS[..3] {
            c.execute_batch(m.2).unwrap();
        }
        c.execute_batch(
            "INSERT INTO game_identity (game_key, source, source_id, fingerprint, first_seen, last_seen)
               VALUES ('g1-a','lutris','1','cfg:a',1,1);
             INSERT INTO completion_status (key, label) VALUES ('wishlist','Wishlist');
             INSERT INTO game_state (game_key, completion_id, user_rating)
               VALUES ('g1-a', (SELECT id FROM completion_status WHERE key='wishlist'), 7.5);
             INSERT INTO play_external VALUES ('g1-a', 3600, 5, 'steam-local', 1);
             INSERT INTO tag (name) VALUES ('t'); INSERT INTO game_tag VALUES ('g1-a', 1);",
        )
        .unwrap();
    }
    let db = StateDb::open(&path).unwrap();
    assert_eq!(
        db.outcome,
        OpenOutcome::Migrated {
            from: 3,
            to: db::LATEST
        }
    );
    assert_eq!(
        db.play_of("g1-a").unwrap().unwrap().total_seconds,
        Some(3600)
    );
    assert_eq!(db.status_of("g1-a").unwrap().as_deref(), Some("wishlist"));
    // deleting a status in use used to fail on the foreign key; now the games lose the status
    db.conn
        .execute("DELETE FROM completion_status WHERE key='wishlist'", [])
        .unwrap();
    assert_eq!(db.status_of("g1-a").unwrap(), None);
    // the rating CHECK holds
    assert!(
        db.conn
            .execute("UPDATE game_state SET user_rating = 11", [])
            .is_err()
    );
    // children follow their game
    db.conn.execute("DELETE FROM game_identity", []).unwrap();
    for t in ["game_state", "game_tag", "play_external"] {
        let n: i64 = db
            .conn
            .query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0, "{t} should cascade");
    }
}

fn daily_names(dir: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.contains(".daily-"))
        .collect();
    v.sort();
    v
}

#[test]
fn rolling_daily_backup_is_taken_once_a_day_and_pruned() {
    let dir = tempfile::tempdir().unwrap();
    let db = StateDb::open(&dir.path().join("state.db")).unwrap();
    db.kv_set("a", "1").unwrap();
    let day = 86_400;
    let t0 = 1_800_000_000;
    assert!(db.daily_backup(t0).unwrap().is_some());
    assert!(db.daily_backup(t0 + 60).unwrap().is_none(), "one per day");
    for d in 1..=9 {
        db.daily_backup(t0 + d * day).unwrap();
    }
    let names = daily_names(dir.path());
    assert_eq!(names.len(), lco_state::db::DAILY_KEPT);
    assert!(names.last().unwrap().ends_with("20270124"), "{names:?}");
    // the copy is a complete database
    let c = Connection::open(dir.path().join(names.last().unwrap())).unwrap();
    let v: String = c
        .query_row("SELECT value FROM kv WHERE key='a'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(v, "1");
}

#[test]
fn a_corrupt_file_is_restored_from_the_newest_valid_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    {
        let db = StateDb::open(&path).unwrap();
        db.kv_set("tags", "kept").unwrap();
        db.daily_backup(1_800_000_000).unwrap().unwrap();
        db.kv_set("later", "lost").unwrap();
    }
    // a newer but damaged daily copy must be skipped
    std::fs::write(
        dir.path().join("state.db.daily-20270116"),
        b"garbage garbage garbage garbage garbage garbage garbage",
    )
    .unwrap();
    std::fs::write(
        &path,
        b"this is definitely not a sqlite database, it is long enough to have a header.....",
    )
    .unwrap();
    let db = StateDb::open(&path).unwrap();
    match &db.outcome {
        OpenOutcome::Restored { bad, from } => {
            assert!(bad.exists());
            assert!(
                from.to_string_lossy().ends_with("daily-20270115"),
                "{from:?}"
            );
        }
        o => panic!("expected a restore, got {o:?}"),
    }
    assert_eq!(db.kv_get("tags").unwrap().as_deref(), Some("kept"));
    assert_eq!(
        db.kv_get("later").unwrap(),
        None,
        "changes after the backup are lost"
    );
}

#[test]
fn a_restore_or_fresh_file_is_kept_for_the_next_opener_once() {
    // r4-SD-7: the first opener (an lco-ext command) does the restore; the console opens a clean
    // file later and must still be able to tell the user
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    {
        let db = StateDb::open(&path).unwrap();
        db.kv_set("tags", "kept").unwrap();
        db.daily_backup(1_800_000_000).unwrap().unwrap();
    }
    let garbage =
        b"this is definitely not a sqlite database, it is long enough to have a header.....";
    std::fs::write(&path, garbage).unwrap();
    let first = StateDb::open(&path).unwrap();
    assert!(matches!(first.outcome, OpenOutcome::Restored { .. }));
    drop(first);
    let second = StateDb::open(&path).unwrap();
    assert!(matches!(second.outcome, OpenOutcome::Current));
    match second.take_restore_notice() {
        Some(OpenOutcome::Restored { bad, from }) => {
            assert!(bad.to_string_lossy().ends_with("state.db.bad"), "{bad:?}");
            assert!(
                from.to_string_lossy().ends_with("daily-20270115"),
                "{from:?}"
            );
        }
        o => panic!("{o:?}"),
    }
    assert!(second.take_restore_notice().is_none(), "taken once");
    // no copies: a fresh file is kept the same way
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    std::fs::write(&path, garbage).unwrap();
    drop(StateDb::open(&path).unwrap());
    assert!(matches!(
        StateDb::open(&path).unwrap().take_restore_notice(),
        Some(OpenOutcome::Recovered { .. })
    ));
}

#[test]
fn damaged_daily_copies_are_skipped_for_an_older_migration_copy() {
    let dir = tempfile::tempdir().unwrap();
    let db = StateDb::open(&dir.path().join("state.db")).unwrap();
    assert!(db.daily_backup(1_800_000_000).unwrap().is_some());
    // an old migration copy is used when no daily copy is valid
    drop(db);
    for n in daily_names(dir.path()) {
        std::fs::write(dir.path().join(n), b"x").unwrap();
    }
    let path = dir.path().join("state.db");
    {
        let c = Connection::open(&path).unwrap();
        c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)").unwrap();
    }
    std::fs::copy(&path, dir.path().join("state.db.bak-v3")).unwrap();
    std::fs::write(
        &path,
        b"this is definitely not a sqlite database, it is long enough to have a header.....",
    )
    .unwrap();
    let db = StateDb::open(&path).unwrap();
    assert!(
        matches!(db.outcome, OpenOutcome::Restored { .. }),
        "{:?}",
        db.outcome
    );
}

#[test]
fn ext_kv_size_is_counted_in_bytes_across_keys() {
    // r11-SS-4: the SUM over the other keys must count bytes, not characters. 10_000 euro
    // characters are 30_000 bytes (3 bytes each), so the third key goes over 64 KiB. Counting
    // characters would let four or five of them in.
    let db = StateDb::open_memory().unwrap();
    db.ext_kv_set("e", "a", &"\u{20ac}".repeat(10_000)).unwrap();
    db.ext_kv_set("e", "b", &"\u{20ac}".repeat(10_000)).unwrap();
    assert!(
        matches!(
            db.ext_kv_set("e", "c", &"\u{20ac}".repeat(10_000)),
            Err(Error::Limit(_))
        ),
        "30000 + 30000 + 30000 bytes is over the limit"
    );
    // multi-byte KEYS count as bytes too (the key limit is in bytes)
    db.ext_kv_set("f", &"\u{20ac}".repeat(80), "v").unwrap(); // 240 bytes, under the key limit
    assert!(matches!(
        db.ext_kv_set("f", &"\u{20ac}".repeat(90), "v"), // 270 bytes
        Err(Error::Limit(_))
    ));
}

#[test]
fn the_lookup_indexes_exist_after_migration() {
    // r4-SD-12: dropping an index from 0004 must fail a test
    let db = StateDb::open_memory().unwrap();
    for ix in [
        "game_state_completion",
        "game_tag_tag",
        "custom_field_val_field",
        "field_value_num",
        "play_session_game",
        "playlist_item_game",
        "library_record_game",
        "ext_event_queue_created",
        "game_identity_state",
        "game_identity_active",
        "game_identity_fingerprint",
    ] {
        let n: i64 = db
            .conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='index' AND name=?1",
                [ix],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1, "index {ix} is missing");
    }
}

/// Make the file at `path` openable but damaged: the root page of an index gets a page type that
/// does not exist, so `integrity_check` fails while the schema still reads. (Cutting the index's
/// row out of `sqlite_master`, the way this worked up to version 4, no longer shows in
/// `integrity_check` on the `VACUUM INTO` copy of a version 5 file that
/// `a_backup_that_opens_but_is_damaged_is_not_restored` damages.) Asserts that the damage shows.
fn damage_but_keep_openable(path: &std::path::Path) {
    use std::io::{Seek, SeekFrom, Write};
    let (root, size): (i64, i64) = {
        let c = Connection::open(path).unwrap();
        c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)").unwrap();
        (
            c.query_row(
                "SELECT rootpage FROM sqlite_master WHERE type='index' AND name='play_session_game'",
                [],
                |r| r.get(0),
            )
            .unwrap(),
            c.query_row("PRAGMA page_size", [], |r| r.get(0)).unwrap(),
        )
    };
    {
        let mut f = std::fs::OpenOptions::new().write(true).open(path).unwrap();
        f.seek(SeekFrom::Start(((root - 1) * size) as u64)).unwrap();
        f.write_all(&[0x00; 8]).unwrap();
    }
    let c = Connection::open(path).unwrap();
    let r: String = c
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_ne!(r, "ok", "the damage must show in integrity_check");
    let v: i64 = c
        .query_row("SELECT max(version) FROM schema_version", [], |r| r.get(0))
        .unwrap();
    assert!(v > 0, "the file still has a schema (it opens)");
}

#[test]
fn daily_backup_refuses_a_database_that_fails_integrity_check() {
    // r4-SD-7: a damaged file must never become the newest backup
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    drop(StateDb::open(&path).unwrap());
    damage_but_keep_openable(&path);
    let db = StateDb::open(&path).unwrap();
    assert!(
        matches!(db.outcome, OpenOutcome::Current),
        "it opens fine: {:?}",
        db.outcome
    );
    assert_eq!(db.daily_backup(1_800_000_000).unwrap(), None);
    assert!(daily_names(dir.path()).is_empty(), "no copy was written");
}

#[test]
fn a_backup_that_opens_but_is_damaged_is_not_restored() {
    // r4-SD-7: valid header, bad content: skipped, so the fresh-file path runs
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    {
        let db = StateDb::open(&path).unwrap();
        db.daily_backup(1_800_000_000).unwrap().unwrap();
    }
    let copy = dir.path().join(&daily_names(dir.path())[0]);
    damage_but_keep_openable(&copy);
    std::fs::write(
        &path,
        b"this is definitely not a sqlite database, it is long enough to have a header.....",
    )
    .unwrap();
    let db = StateDb::open(&path).unwrap();
    assert!(
        matches!(db.outcome, OpenOutcome::Recovered { .. }),
        "a damaged backup must not be restored: {:?}",
        db.outcome
    );
    let r: String = db
        .conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(r, "ok");
}

#[test]
fn open_no_migrate_leaves_old_and_damaged_files_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    {
        let c = Connection::open(&path).unwrap();
        c.execute_batch(MIGRATIONS[0].2).unwrap();
    }
    let before = std::fs::read(&path).unwrap();
    for ro in [false, true] {
        let e = StateDb::open_no_migrate(&path, ro)
            .err()
            .expect("an old file is refused");
        assert!(e.to_string().contains("version 1"), "{e}");
    }
    assert_eq!(std::fs::read(&path).unwrap(), before, "not migrated");
    assert!(
        !dir.path().join("state.db.bak-v1").exists(),
        "no backup is made either"
    );
    // a damaged file is not moved aside
    let junk = dir.path().join("junk.db");
    std::fs::write(
        &junk,
        b"this is definitely not a sqlite database, it is long enough to have a header.....",
    )
    .unwrap();
    assert!(StateDb::open_no_migrate(&junk, false).is_err());
    assert!(junk.exists());
    assert!(!dir.path().join("junk.db.bad").exists());
}

#[test]
fn open_no_migrate_read_only_cannot_write_and_current_files_still_work() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    StateDb::open(&path).unwrap().kv_set("a", "b").unwrap();
    let ro = StateDb::open_no_migrate(&path, true).unwrap();
    assert!(ro.is_read_only());
    assert_eq!(ro.kv_get("a").unwrap().as_deref(), Some("b"));
    assert!(matches!(ro.kv_set("a", "c"), Err(Error::ReadOnly { .. })));
    let rw = StateDb::open_no_migrate(&path, false).unwrap();
    rw.kv_set("a", "d").unwrap();
    // a file that does not exist: read-only gets an empty database, nothing is created
    let missing = dir.path().join("none.db");
    let e = StateDb::open_no_migrate(&missing, true).unwrap();
    assert!(e.is_read_only() && !missing.exists());
}

/// A state.db with a table of junk big enough that a page from its middle can be damaged without
/// touching the header or the schema pages.
fn big_db(path: &std::path::Path) {
    let db = StateDb::open(path).unwrap();
    db.conn
        .execute_batch(
            "CREATE TABLE junk (a INTEGER PRIMARY KEY, b TEXT); CREATE INDEX junk_b ON junk (b);",
        )
        .unwrap();
    let tx = db.conn.unchecked_transaction().unwrap();
    for i in 0..3000 {
        tx.execute(
            "INSERT INTO junk (b) VALUES (?1)",
            [format!("{i:05}-{}", "x".repeat(120))],
        )
        .unwrap();
    }
    tx.commit().unwrap();
    db.kv_set("tags", "kept").unwrap();
    db.daily_backup(1_800_000_000).unwrap().unwrap();
    db.conn
        .execute("DELETE FROM kv WHERE key='integrity_checked_at'", [])
        .unwrap();
    db.conn
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
        .ok();
}

fn damage_middle_page(path: &std::path::Path) {
    use std::io::{Seek, SeekFrom, Write};
    let len = std::fs::metadata(path).unwrap().len();
    let mut f = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    f.seek(SeekFrom::Start((len / 2) / 4096 * 4096 + 64))
        .unwrap();
    f.write_all(&[0xA5; 2000]).unwrap();
}

#[test]
fn a_file_that_opens_but_fails_quick_check_is_restored_from_a_daily_copy() {
    // r21-IS-5: the header is fine, a page in the middle is not
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    big_db(&path);
    damage_middle_page(&path);
    {
        let raw = Connection::open(&path).unwrap();
        assert!(
            db::schema_version(&raw).unwrap() > 0,
            "the file still opens"
        );
        let r: String = raw
            .query_row("PRAGMA quick_check", [], |r| r.get(0))
            .unwrap();
        assert_ne!(r, "ok", "the damage is real");
    }
    let db = StateDb::open(&path).unwrap();
    match &db.outcome {
        OpenOutcome::Restored { bad, from } => {
            assert!(bad.to_string_lossy().ends_with("state.db.bad"), "{bad:?}");
            assert!(from.to_string_lossy().contains("daily-"), "{from:?}");
        }
        o => panic!("{o:?}"),
    }
    assert_eq!(db.kv_get("tags").unwrap().as_deref(), Some("kept"));
    let n: i64 = db
        .conn
        .query_row("SELECT count(*) FROM junk", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 3000, "the copy has the rows");
    assert!(
        db.kv_get(db::RESTORE_NOTICE_KEY).unwrap().is_some(),
        "the notice is set"
    );
    // the check ran and passed on the restored file: the next open does not look again today
    drop(db);
    let again = StateDb::open(&path).unwrap();
    assert!(matches!(again.outcome, OpenOutcome::Current));
}

#[test]
fn a_healthy_file_is_checked_at_most_once_a_day() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    big_db(&path);
    let db = StateDb::open(&path).unwrap();
    let stamp = db.kv_get("integrity_checked_at").unwrap();
    assert!(stamp.is_some(), "the first open checked");
    db.conn
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
        .ok();
    drop(db);
    damage_middle_page(&path);
    // inside the day: not looked at (the damage waits for the next scheduled check)
    let db = StateDb::open(&path).unwrap();
    assert!(
        matches!(db.outcome, OpenOutcome::Current),
        "{:?}",
        db.outcome
    );
}

#[test]
fn two_restores_before_the_console_runs_keep_both_notices() {
    // r25-EK-2: the file is restored, then damaged again before the console showed the first
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    big_db(&path);
    for _ in 0..2 {
        damage_middle_page(&path);
        let db = StateDb::open(&path).unwrap();
        assert!(
            matches!(db.outcome, OpenOutcome::Restored { .. }),
            "{:?}",
            db.outcome
        );
    }
    let db = StateDb::open(&path).unwrap();
    let notes = db.take_restore_notices();
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(db.take_restore_notices().is_empty());
}

#[test]
fn a_notice_that_cannot_be_written_is_an_error_not_a_log_line() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    drop(StateDb::open(&path).unwrap());
    let mut ro = StateDb::open_no_migrate(&path, true).unwrap();
    ro.outcome = OpenOutcome::Recovered {
        bad: "/x/state.db.bad".into(),
    };
    assert!(ro.remember_outcome().is_err());
}

/// `big_db`, but the saved copy carries `extra` statements run before the copy is made.
fn big_db_with(path: &std::path::Path, extra: &str) {
    let db = StateDb::open(path).unwrap();
    db.conn
        .execute_batch(
            "CREATE TABLE junk (a INTEGER PRIMARY KEY, b TEXT); CREATE INDEX junk_b ON junk (b);",
        )
        .unwrap();
    let tx = db.conn.unchecked_transaction().unwrap();
    for i in 0..3000 {
        tx.execute(
            "INSERT INTO junk (b) VALUES (?1)",
            [format!("{i:05}-{}", "x".repeat(120))],
        )
        .unwrap();
    }
    tx.commit().unwrap();
    db.conn.execute_batch(extra).unwrap();
    db.daily_backup(1_800_000_000).unwrap().unwrap();
    db.conn
        .execute_batch(
            "DELETE FROM kv WHERE key IN ('integrity_checked_at','last_restore_notice'); \
             DROP TRIGGER IF EXISTS no_notice; PRAGMA wal_checkpoint(TRUNCATE)",
        )
        .unwrap();
}

#[test]
fn a_restore_does_not_bring_back_a_notice_saved_in_the_copy() {
    // r25-EK-2: the copy was made while a (since shown) notice was in it; the damaged file had none
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    big_db_with(
        &path,
        "INSERT INTO kv (key, value) VALUES ('last_restore_notice', 'recovered\n/old/state.db.bad')",
    );
    damage_middle_page(&path);
    let db = StateDb::open(&path).unwrap();
    assert!(
        matches!(db.outcome, OpenOutcome::Restored { .. }),
        "{:?}",
        db.outcome
    );
    let notes = db.take_restore_notices();
    assert_eq!(notes.len(), 1, "only this restore: {notes:?}");
    assert!(
        matches!(notes[0], OpenOutcome::Restored { .. }),
        "{notes:?}"
    );
}

#[test]
fn a_notice_that_cannot_be_written_during_a_restore_is_kept_in_a_marker_file() {
    // r2 E1, the real path: the saved copy has a trigger that refuses the notice row, so the
    // write fails after the restore. The notice must still reach a later opener.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    big_db_with(
        &path,
        "CREATE TRIGGER no_notice BEFORE INSERT ON kv WHEN NEW.key='last_restore_notice' \
         BEGIN SELECT RAISE(ABORT, 'no notice'); END",
    );
    damage_middle_page(&path);
    let db = StateDb::open(&path).unwrap();
    assert!(
        matches!(db.outcome, OpenOutcome::Restored { .. }),
        "{:?}",
        db.outcome
    );
    assert!(
        db.remember_outcome().is_err(),
        "the trigger really refuses the row"
    );
    drop(db);
    let later = StateDb::open(&path).unwrap();
    let got = later.take_restore_notices();
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(matches!(got[0], OpenOutcome::Restored { .. }));
    assert!(
        later.take_restore_notices().is_empty(),
        "shown once: the marker is removed"
    );
}

#[test]
fn a_recovered_state_db_keeps_its_wal_next_to_the_bad_file() {
    // r2 final: the WAL held commits that were never checkpointed; deleting it lost them for good
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    let con = Connection::open(&path).unwrap();
    con.execute_batch(
        "PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;
         CREATE TABLE t (x TEXT); INSERT INTO t VALUES ('in the main file');
         PRAGMA wal_checkpoint(TRUNCATE);
         INSERT INTO t VALUES ('only in the wal');",
    )
    .unwrap();
    let wal = dir.path().join("state.db-wal");
    assert!(
        std::fs::metadata(&wal).unwrap().len() > 0,
        "the test needs an un-checkpointed WAL"
    );
    // ruin the main file's header while the connection (and so the WAL) is alive
    let mut raw = std::fs::read(&path).unwrap();
    raw[..16].copy_from_slice(b"not a sqlite db!");
    let wal_bytes = std::fs::read(&wal).unwrap();
    std::fs::write(&path, raw).unwrap();
    let db = StateDb::open(&path).unwrap();
    assert!(
        matches!(db.outcome, OpenOutcome::Recovered { .. }),
        "{:?}",
        db.outcome
    );
    drop(db);
    drop(con);
    let kept = dir.path().join("state.db.bad-wal");
    assert_eq!(
        std::fs::read(&kept).unwrap(),
        wal_bytes,
        "the WAL was moved, not deleted"
    );
    // the new database is not polluted by the old WAL
    assert!(StateDb::open(&path).is_ok());
}
