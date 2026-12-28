use super::*;

/// A pga.db whose game 900001 is linked to the favourite and to "Couch".
fn pga_with_links(dir: &std::path::Path) -> lco_core::paths::LutrisPaths {
    std::fs::create_dir_all(dir).unwrap();
    let con = rusqlite::Connection::open(dir.join("pga.db")).unwrap();
    con.execute_batch(
        "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT);
         CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT UNIQUE);
         CREATE TABLE games_categories (game_id INTEGER, category_id INTEGER);
         INSERT INTO games VALUES (900001, 'New owner');
         INSERT INTO categories VALUES (1, 'favorite'), (2, 'Couch');
         INSERT INTO games_categories VALUES (900001, 1), (900001, 2);",
    )
    .unwrap();
    lco_core::paths::LutrisPaths::for_data_dir(dir)
}

fn links_of(pga: &std::path::Path, id: i64) -> i64 {
    let c = rusqlite::Connection::open_with_flags(pga, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .unwrap();
    c.query_row(
        "SELECT count(*) FROM games_categories WHERE game_id = ?1",
        [id],
        |r| r.get(0),
    )
    .unwrap()
}

/// 4.7, D74: the id-reuse clean-up takes a fresh snapshot of pga.db (`pga-snap.*`) before
/// it deletes a game's category links; the snapshot still holds the links. When no snapshot
/// can be made, nothing is deleted and the mark stays for the next load.
#[test]
fn ui_identity_clear_takes_snapshot_first() {
    let dir =
        tempfile::tempdir_in(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"))
            .unwrap();
    let paths = pga_with_links(&dir.path().join("lutris"));
    let run = |backups: &std::path::Path| {
        let (mut saved, mut done) = (vec![], vec![]);
        let out = clean_stale_categories(
            &test_writer(&paths, backups),
            &[("g-new".to_string(), 900_001)],
            &mut CatsStore {
                links: &mut |_| None,
                save_links: &mut |k, l| saved.push((k.to_string(), l.to_vec())),
                done: &mut |k| done.push(k.to_string()),
            },
        );
        (out, done)
    };
    // the snapshot cannot be made (its folder is a file): nothing deleted, not done
    let bad = dir.path().join("not-a-folder");
    std::fs::write(&bad, b"file").unwrap();
    let (out, done) = run(&bad);
    assert!(out.cleared.is_empty(), "{out:?}");
    assert_eq!(out.failed.len(), 1, "{out:?}");
    assert!(done.is_empty(), "the mark stays");
    assert_eq!(links_of(&paths.pga_path, 900_001), 2, "nothing deleted");
    // a folder that works: the snapshot first, then the delete
    let backups = dir.path().join("backups");
    let (out, done) = run(&backups);
    assert_eq!(out.cleared, vec![("g-new".to_string(), 900_001, 2)]);
    assert_eq!(done, vec!["g-new".to_string()]);
    assert_eq!(links_of(&paths.pga_path, 900_001), 0);
    let snaps: Vec<std::path::PathBuf> = std::fs::read_dir(&backups)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("pga-snap."))
        })
        .collect();
    assert_eq!(snaps.len(), 1, "one snapshot: {snaps:?}");
    assert_eq!(links_of(&snaps[0], 900_001), 2, "taken before the delete");
}

fn game(id: i64, name: &str, dir: &str) -> Game {
    let mut g = Game::fake(id, name);
    g.directory = dir.into();
    g
}

fn scan(db: &lco_state::StateDb, games: &[Game], now: i64) -> Identity {
    Identity::scan_state(games, &[], "", db, now)
        .unwrap()
        .identity
}

#[test]
fn many_ids_changing_owner_at_once_delete_nothing() {
    // r21-LW-2: an older pga.db restored: every id means another game
    let dir = tempfile::tempdir().unwrap();
    let db = lco_state::StateDb::open(&dir.path().join("state.db")).unwrap();
    // Lutris names a config `<slug>-<timestamp>`; the witness is the timestamp (4.7), so each
    // install gets its own
    let mk = |n: i64, tag: &str| {
        let mut g = game(n, &format!("{tag} {n}"), "/g");
        let t = match tag {
            "old" => 1_600_000_000,
            "new" => 1_700_000_000,
            _ => 1_800_000_000,
        };
        g.configpath = format!("{tag}-{}", t + n);
        g
    };
    let old: Vec<Game> = (1..=8).map(|n| mk(n, "old")).collect();
    let new: Vec<Game> = (1..=8).map(|n| mk(n, "new")).collect();
    scan(&db, &old, 10);
    let s = Identity::scan_state(&new, &[], "", &db, 20).unwrap();
    assert!(s.stale_categories.is_empty(), "nothing is cleaned");
    assert_eq!(s.stale_blocked.len(), 8);
    assert!(
        lco_state::identity::stale_category_ids(&db)
            .unwrap()
            .is_empty()
    );
    // one id on its own is cleaned
    let mut one = new.clone();
    one[0] = mk(1, "third");
    let s = Identity::scan_state(&one, &[], "", &db, 30).unwrap();
    assert_eq!(s.stale_categories.len(), 1);
    assert!(too_many_stale(4, 1000) && !too_many_stale(1, 10) && too_many_stale(3, 40));
}

#[test]
fn a_retry_deletes_only_the_links_seen_when_the_id_was_flagged() {
    // r21-LW-3: the first delete fails; the user adds a category in Lutris; the retry keeps it
    let dir = tempfile::tempdir().unwrap();
    let db = lco_state::StateDb::open(&dir.path().join("state.db")).unwrap();
    let paths = lco_core::paths::LutrisPaths::for_data_dir(dir.path());
    let con = rusqlite::Connection::open(&paths.pga_path).unwrap();
    con.execute_batch(
        "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT);
         CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
         CREATE TABLE games_categories (game_id INTEGER, category_id INTEGER);
         INSERT INTO games VALUES (5,'x');
         INSERT INTO categories VALUES (1,'favorite'),(2,'mine');
         INSERT INTO games_categories VALUES (5,1);",
    )
    .unwrap();
    let key = "g1-0000000000000005".to_string();
    let stale = vec![(key.clone(), 5i64)];
    let bk = dir.path().join("bk");
    let run = |db: &lco_state::StateDb| {
        let mut links = |k: &str| lco_state::identity::cats_links(db, k);
        let mut save = |k: &str, l: &[i64]| lco_state::identity::set_cats_links(db, k, l).unwrap();
        let mut done = |_: &str| {};
        clean_stale_categories(
            &test_writer(&paths, &bk),
            &stale,
            &mut CatsStore {
                links: &mut links,
                save_links: &mut save,
                done: &mut done,
            },
        )
    };
    // make the first delete fail with a trigger that raises: works for root too, unlike a
    // read-only file (TS-10)
    con.execute_batch(
        "CREATE TRIGGER no_delete BEFORE DELETE ON games_categories
         BEGIN SELECT RAISE(ABORT, 'locked by the test'); END;",
    )
    .unwrap();
    let first = run(&db);
    assert_eq!(
        first.failed.len(),
        1,
        "the first delete must fail: {first:?}"
    );
    con.execute_batch("DROP TRIGGER no_delete").unwrap();
    assert_eq!(lco_state::identity::cats_links(&db, &key), Some(vec![1]));
    con.execute("INSERT OR IGNORE INTO games_categories VALUES (5, 2)", [])
        .unwrap();
    let second = run(&db);
    assert!(second.failed.is_empty(), "{second:?}");
    let left: Vec<i64> = con
        .prepare("SELECT category_id FROM games_categories WHERE game_id = 5")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    assert_eq!(left, vec![2], "the link added after the snapshot survives");
}

#[test]
fn state_db_keys_survive_a_restart_with_several_games() {
    // r13-XT-10: the file is closed and opened again; one game is deleted, one renamed
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    let mut a = game(1, "Alpha", "/g/a");
    a.configpath = "alpha-1".into();
    let mut b = game(2, "Beta", "/g/b");
    b.configpath = "beta-1".into();
    let mut c = game(3, "Gamma", "/g/c");
    c.configpath = "gamma-1".into();
    let first = {
        let db = lco_state::StateDb::open(&path).unwrap();
        scan(&db, &[a.clone(), b.clone(), c.clone()], 10)
    };
    // restart: Beta was deleted, Gamma was renamed (and got a new slug), Alpha untouched
    let db = lco_state::StateDb::open(&path).unwrap();
    let mut c2 = c.clone();
    c2.name = "Gamma Reloaded".into();
    c2.slug = "gamma-reloaded".into();
    let second = scan(&db, &[a.clone(), c2], 20);
    assert_eq!(first.key(1), second.key(1));
    assert_eq!(first.key(3), second.key(3), "a renamed game keeps its key");
    assert_eq!(second.id(&first.key(2)), None, "the deleted game is gone");
    // Beta comes back later (re-added under a new id): its old key returns with it
    let mut b2 = b.clone();
    b2.id = 9;
    let third = scan(&db, &[a, c, b2], 30);
    assert_eq!(first.key(2), third.key(9));
}

#[test]
fn the_scan_stores_the_config_name_suffix_as_the_witness() {
    // spec 12.1 (the ui row's first commit) and 4.7, D75: `SourceRow.detail` is
    // `detail_suffix(configpath)`, the part after the last `-`, never the whole config name
    // (verification 1, spec-13)
    let dir = tempfile::tempdir().unwrap();
    let db = lco_state::StateDb::open(&dir.path().join("state.db")).unwrap();
    let mut a = game(5, "The Witcher 3", "/g/w3");
    a.configpath = "the-witcher-3-1612345678".into();
    let mut b = game(6, "Plain", "/g/p");
    b.configpath = "1700000000".into();
    scan(&db, &[a, b], 10);
    let ids = lco_state::identity::identities(&db.conn, "lutris").unwrap();
    let detail = |id: &str| {
        ids.iter()
            .find(|i| i.source_id == id)
            .map(|i| i.detail.clone())
            .unwrap()
    };
    assert_eq!(detail("5"), "1612345678");
    assert_eq!(detail("6"), "1700000000", "no dash: the whole name");
}

#[test]
fn a_reused_id_gets_a_new_key_and_a_reinstall_keeps_its_key() {
    let dir = tempfile::tempdir().unwrap();
    let db = lco_state::StateDb::open(&dir.path().join("state.db")).unwrap();
    let mut a = game(5, "Old Game", "/g/old");
    a.configpath = "old-game-1600000001".into();
    let first = scan(&db, std::slice::from_ref(&a), 10);
    // reinstall: same id and game, Lutris wrote a new config name
    a.configpath = "old-game-1600000002".into();
    assert_eq!(first.key(5), scan(&db, std::slice::from_ref(&a), 11).key(5));
    // Old Game was deleted, a new game got id 5
    let mut b = game(5, "New Game", "/g/new");
    b.configpath = "new-game-1600000003".into();
    b.runner = "wine".into(); // slug, runner and config name all differ: clearly another game
    let s = Identity::scan_state(std::slice::from_ref(&b), &[], "", &db, 12).unwrap();
    assert_ne!(first.key(5), s.identity.key(5));
    assert_eq!(
        s.stale_categories,
        vec![(s.identity.key(5), 5)],
        "its Lutris category rows are suspect"
    );
}

#[test]
fn an_uninstalled_game_is_not_missing_and_lutris_playtime_is_the_baseline() {
    let dir = tempfile::tempdir().unwrap();
    let db = lco_state::StateDb::open(&dir.path().join("state.db")).unwrap();
    let mut a = game(1, "Alpha", "/g/a");
    a.playtime_hours = 40.0;
    a.lastplayed = Some(1234);
    let mut u = game(2, "Gone", "/g/u");
    u.installed = false;
    for t in [10, 20, 30] {
        Identity::scan_state(
            std::slice::from_ref(&a),
            std::slice::from_ref(&u),
            "",
            &db,
            t,
        )
        .unwrap();
    }
    let ids = lco_state::identity::identities(&db.conn, "lutris").unwrap();
    assert!(
        ids.iter()
            .all(|i| i.state == lco_state::identity::IdState::Active)
    );
    let key_of = |id: &str| {
        ids.iter()
            .find(|i| i.source_id == id)
            .unwrap()
            .game_key
            .clone()
    };
    let p = db.play_of(&key_of("1")).unwrap().unwrap();
    assert_eq!(
        (p.total_seconds, p.source.as_deref()),
        (Some(144_000), Some("lutris"))
    );
    let unplayed = db.play_of(&key_of("2")).unwrap().unwrap();
    assert_eq!(unplayed.total_seconds, None, "never 0 for unknown");
}

#[test]
fn a_scan_of_another_library_root_falls_back_to_interim_keys_and_leaves_state_alone() {
    // r13-XT-10: with_state yields None; the caller's fallback is Identity::new
    let dir = tempfile::tempdir().unwrap();
    let db = lco_state::StateDb::open(&dir.path().join("state.db")).unwrap();
    let g = [game(1, "Alpha", "/g/a")];
    assert!(Identity::scan_state(&g, &[], "/home/u/.local/share/lutris/pga.db", &db, 10).is_some());
    let before = lco_state::identity::identities(&db.conn, "lutris").unwrap();
    let mock = [game(900001, "Mock", "/m")];
    assert!(Identity::scan_state(&mock, &[], "/tmp/fixture/pga.db", &db, 20).is_none());
    assert_eq!(
        before,
        lco_state::identity::identities(&db.conn, "lutris").unwrap(),
        "nothing aged or minted"
    );
    let interim = Identity::new(&mock);
    assert_eq!(
        interim.key(900001),
        Identity::new(&mock).key(900001),
        "interim keys are deterministic"
    );
    assert_ne!(
        interim.key(900001),
        "",
        "the fallback still keys every game"
    );
}

#[test]
fn a_reused_row_id_gets_a_different_key() {
    let before = Identity::new(&[game(5, "Old Game", "/g/old")]);
    // the user deleted Old Game; Lutris gave id 5 to a new one
    let after = Identity::new(&[game(5, "New Game", "/g/new")]);
    assert_ne!(before.key(5), after.key(5));
    assert!(after.id(&before.key(5)).is_none());
}

#[test]
fn the_same_game_keeps_its_key_when_its_row_id_changes() {
    let a = Identity::new(&[game(5, "Same", "/g/same")]);
    let b = Identity::new(&[game(77, "Same", "/g/same")]);
    assert_eq!(a.key(5), b.key(77));
}

#[test]
fn service_games_are_recognised_by_their_service_id() {
    let mut g = game(1, "A", "/x");
    g.service = "steam".into();
    g.service_id = "42".into();
    let mut h = game(2, "Renamed", "/other");
    h.service = "steam".into();
    h.service_id = "42".into();
    assert_eq!(Identity::new(&[g]).key(1), Identity::new(&[h]).key(2));
}

#[test]
fn duplicates_are_told_apart_and_keys_are_well_formed() {
    let id = Identity::new(&[game(1, "Dup", "/d"), game(2, "Dup", "/d")]);
    assert_ne!(id.key(1), id.key(2));
    assert!(id.key(1).starts_with("g1-") && id.key(1).len() == 19);
    assert_eq!(id.id(&id.key(2)), Some(2));
}
// ---- identities against a library that REAL Lutris code changed (r6-SE-15) ----

/// Run `tests/fixture/lutris_ops.py <op>` on the fixture through the sandbox, like the seed.
fn lutris_op(fx: &std::path::Path, op: &str) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = std::process::Command::new(root.join("tests/bench/isolate.sh"))
        .arg(fx)
        .args(["clean", "--", "/usr/bin/python3", "-I"])
        .arg(root.join("tests/fixture/lutris_ops.py"))
        .arg(fx)
        .arg(op)
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .env_remove("PULSE_SERVER")
        .env_remove("PIPEWIRE_REMOTE")
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .output()
        .expect("isolate.sh runs");
    assert!(
        out.status.success(),
        "lutris_ops {op}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn cat_rows(pga: &std::path::Path, id: i64) -> i64 {
    rusqlite::Connection::open(pga)
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM games_categories WHERE game_id=?1",
            [id],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
#[ignore = "needs a fixture; run tests/integration-core/run.sh identity"]
fn identity_with_real_lutris_operations() {
    use lco_core::library::Library;
    let fx = std::path::PathBuf::from(
        std::env::var("LCO_FIXTURE_IDENT").expect("LCO_FIXTURE_IDENT (run.sh identity)"),
    );
    let paths = lco_core::paths::LutrisPaths::for_data_dir(fx.join("data/lutris"));
    let pga = paths.pga_path.clone();
    let root = std::fs::canonicalize(&pga)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let load = || Library::load(&paths).unwrap();
    let scan_now = |db: &lco_state::StateDb, lib: &Library, t: i64| {
        Identity::scan_state(lib.games(), lib.uninstalled(), &root, db, t)
            .expect("the scan is accepted")
    };

    // phase 2 HOME: a v3 state.db whose identities are keyed `cfg:<configpath>` migrates and
    // keeps every key
    let lib0 = load();
    let v3 = fx.join("v3-state.db");
    {
        let c = rusqlite::Connection::open(&v3).unwrap();
        c.pragma_update(None, "foreign_keys", "ON").unwrap();
        for m in &lco_state::db::MIGRATIONS[..3] {
            c.execute_batch(m.2).unwrap();
        }
        for g in lib0.games() {
            c.execute(
                "INSERT INTO game_identity (game_key, source, source_id, fingerprint, first_seen, last_seen)
                 VALUES (?1,'lutris',?2,?3,1,1)",
                rusqlite::params![format!("g1-v3-{}", g.id), g.id.to_string(), format!("cfg:{}", g.configpath)],
            )
            .unwrap();
        }
    }
    let db3 = lco_state::StateDb::open(&v3).unwrap();
    assert_eq!(
        db3.outcome,
        lco_state::OpenOutcome::Migrated {
            from: 3,
            to: lco_state::db::LATEST
        }
    );
    let s3 = scan_now(&db3, &lib0, 5);
    for g in lib0.games() {
        assert_eq!(
            s3.identity.key(g.id),
            format!("g1-v3-{}", g.id),
            "{}",
            g.name
        );
    }
    assert!(s3.stale_categories.is_empty());
    drop(db3);

    // Lutris puts the newest game in two categories; our first scan
    lutris_op(&fx, "mark");
    let db = lco_state::StateDb::open(&fx.join("state.db")).unwrap();
    let lib1 = load();
    let first = scan_now(&db, &lib1, 10);
    let (k_bench, k_steam, k_fav) = (
        first.identity.key(900001),
        first.identity.key(900009),
        first.identity.key(900006),
    );
    assert!(!k_bench.is_empty() && !k_steam.is_empty());
    assert_eq!(cat_rows(&pga, 900009), 2);
    assert_eq!(cat_rows(&pga, 900001), 1, "Bench");

    // Lutris: uninstall (the row stays, installed=0, runner "") and reinstall under a new
    // config name: same id, same game
    let said = lutris_op(&fx, "reinstall");
    assert!(said.contains("\"installed\": 0"), "{said}");
    let lib2 = load();
    assert_eq!(
        lib2.by_id(900001).unwrap().configpath,
        "bench-sleeper-reinstalled"
    );
    let second = scan_now(&db, &lib2, 20);
    assert_eq!(
        second.identity.key(900001),
        k_bench,
        "a reinstall keeps its key"
    );
    assert!(
        second.stale_categories.is_empty(),
        "nothing to clean after a reinstall"
    );
    assert_eq!(cat_rows(&pga, 900001), 1, "its category stays");

    // Lutris: uninstall and delete the newest game, add another: it gets the freed id, and
    // Lutris leaves the category rows behind
    lutris_op(&fx, "reuse");
    assert_eq!(
        cat_rows(&pga, 900009),
        2,
        "Lutris keeps the rows of a deleted game"
    );
    let lib3 = load();
    assert_eq!(lib3.by_id(900009).unwrap().name, "New Thing");
    let third = scan_now(&db, &lib3, 30);
    assert_ne!(
        third.identity.key(900009),
        k_steam,
        "a reused id gets a new key"
    );
    assert_eq!(third.identity.key(900001), k_bench);
    assert_eq!(
        third.stale_categories,
        vec![(third.identity.key(900009), 900009)]
    );
    // the app's clean-up (the function the Hub runs on a worker)
    let backups = fx.join("pga-backups");
    let report = {
        let mut links = |k: &str| lco_state::identity::cats_links(&db, k);
        let mut save = |k: &str, l: &[i64]| lco_state::identity::set_cats_links(&db, k, l).unwrap();
        let mut done = |k: &str| lco_state::identity::clear_cats_stale(&db, k).unwrap();
        clean_stale_categories(
            &test_writer(&paths, &backups),
            &third.stale_categories,
            &mut CatsStore {
                links: &mut links,
                save_links: &mut save,
                done: &mut done,
            },
        )
    };
    assert_eq!(report.failed, vec![]);
    assert_eq!(report.cleared.len(), 1);
    assert_eq!(report.cleared[0].2, 2, "two rows went");
    assert_eq!(cat_rows(&pga, 900009), 0, "the new game starts clean");
    assert_eq!(cat_rows(&pga, 900001), 1, "other games keep their rows");
    assert_eq!(cat_rows(&pga, 900006), 1, "{k_fav}: the favourite stays");
    assert!(
        lco_state::identity::stale_category_ids(&db)
            .unwrap()
            .is_empty()
    );
    // the first-write backup, and the id-reuse snapshot clear_game_categories takes (D74)
    let mut names: Vec<String> = std::fs::read_dir(&backups)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names.len(), 2, "pga.db was backed up first: {names:?}");
    assert!(names[0].starts_with("pga-snap."), "{names:?}");
    assert!(names[1].starts_with("pga.db."), "{names:?}");
    // the next scan has nothing left to clean
    assert!(scan_now(&db, &lib3, 40).stale_categories.is_empty());
}
