use super::*;
use crate::Error;
use crate::paths::LutrisPaths;
use rusqlite::{Connection, TransactionBehavior};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SCHEMA: &str = "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT);
        CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT UNIQUE);
        CREATE TABLE games_categories (game_id INTEGER, category_id INTEGER);";

fn fixture() -> (tempfile::TempDir, LutrisPaths) {
    let t = tempfile::tempdir().unwrap();
    let paths = LutrisPaths::for_data_dir(t.path());
    let con = Connection::open(&paths.pga_path).unwrap();
    con.execute_batch(SCHEMA).unwrap();
    con.execute_batch("INSERT INTO games VALUES (1,'A'),(2,'B'),(3,'C');")
        .unwrap();
    (t, paths)
}

fn rows(paths: &LutrisPaths, sql: &str) -> i64 {
    Connection::open(&paths.pga_path)
        .unwrap()
        .query_row(sql, [], |r| r.get(0))
        .unwrap()
}

#[test]
fn a_test_world_keeps_its_backups_next_to_the_fixture_database() {
    let (t, p) = fixture();
    let home = t.path().join("home");
    std::fs::create_dir_all(home.join(".local/share/lutris")).unwrap();
    let bk = p.data_dir.join("backups");
    // the variable names the folder of `paths` (a test world), in any spelling
    let var = p.data_dir.clone().into_os_string();
    assert_eq!(backup_dir_for_with(&p, Some(&var), Some(&home)), bk);
    let spelled = p.data_dir.join(".").into_os_string();
    assert_eq!(backup_dir_for_with(&p, Some(&spelled), Some(&home)), bk);
    assert_ne!(bk, backup_dir());
    // no variable, an empty one, or one that names another folder (Verification 2,
    // p4-lutris-v2-spec-1: the paths of discover_paths(false), which ignores it): the console's folder
    assert_eq!(backup_dir_for_with(&p, None, Some(&home)), backup_dir());
    let empty = std::ffi::OsString::new();
    assert_eq!(
        backup_dir_for_with(&p, Some(&empty), Some(&home)),
        backup_dir()
    );
    let other = t.path().join("other").into_os_string();
    assert_eq!(
        backup_dir_for_with(&p, Some(&other), Some(&home)),
        backup_dir()
    );
    // the variable set to the user's real Lutris folder: never a folder inside it
    let real = LutrisPaths::for_data_dir(home.join(".local/share/lutris"));
    let real_var = real.data_dir.clone().into_os_string();
    assert_eq!(
        backup_dir_for_with(&real, Some(&real_var), Some(&home)),
        backup_dir()
    );
}

#[test]
fn old_style_backups_are_pruned_only_in_the_console_folder() {
    // Verification 2 (p4-lutris-v2-spec-1): decided by the folder, not by LCO_LUTRIS_DATA_DIR
    let t = tempfile::tempdir().unwrap();
    let console = t.path().join("console");
    let fixture = t.path().join("fx/backups");
    std::fs::create_dir_all(&console).unwrap();
    std::fs::create_dir_all(&fixture).unwrap();
    assert!(legacy_prune_allowed(&console, &console));
    assert!(
        legacy_prune_allowed(&console.join("."), &console),
        "any spelling"
    );
    assert!(!legacy_prune_allowed(&fixture, &console));
    let gone = t.path().join("gone");
    assert!(!legacy_prune_allowed(&gone, &gone), "a missing folder");
}

#[test]
fn on_off_and_idempotent() {
    let (_t, p) = fixture();
    set_flag_with(&p, 1, Flag::Favorite, true, None, BUSY_TIMEOUT).unwrap();
    set_flag_with(&p, 1, Flag::Favorite, true, None, BUSY_TIMEOUT).unwrap();
    assert_eq!(rows(&p, "SELECT COUNT(*) FROM games_categories"), 1);
    assert_eq!(read_flags(&p).unwrap().favorites, HashSet::from([1]));
    set_flag_with(&p, 1, Flag::Favorite, false, None, BUSY_TIMEOUT).unwrap();
    set_flag_with(&p, 1, Flag::Favorite, false, None, BUSY_TIMEOUT).unwrap();
    assert_eq!(rows(&p, "SELECT COUNT(*) FROM games_categories"), 0);
    // the category row is kept
    assert_eq!(
        rows(&p, "SELECT COUNT(*) FROM categories WHERE name='favorite'"),
        1
    );
    // off on a database without the category creates nothing
    set_flag_with(&p, 2, Flag::Hidden, false, None, BUSY_TIMEOUT).unwrap();
    assert_eq!(rows(&p, "SELECT COUNT(*) FROM categories"), 1);
}

#[test]
fn flags_are_independent_and_names_exact() {
    let (_t, p) = fixture();
    let con = Connection::open(&p.pga_path).unwrap();
    con.execute_batch(
        "INSERT INTO categories (id,name) VALUES (7,'Favorites');
             INSERT INTO games_categories VALUES (3,7);",
    )
    .unwrap();
    drop(con);
    set_flag_with(&p, 1, Flag::Favorite, true, None, BUSY_TIMEOUT).unwrap();
    set_flag_with(&p, 2, Flag::Hidden, true, None, BUSY_TIMEOUT).unwrap();
    let f = read_flags(&p).unwrap();
    assert_eq!(f.favorites, HashSet::from([1]));
    assert_eq!(f.hidden, HashSet::from([2]));
    // the user's own "Favorites" is untouched
    assert_eq!(
        rows(
            &p,
            "SELECT COUNT(*) FROM games_categories WHERE category_id=7"
        ),
        1
    );
}

#[test]
fn hidden_recreated_with_other_id_is_found_by_name() {
    let (_t, p) = fixture();
    set_flag_with(&p, 1, Flag::Hidden, true, None, BUSY_TIMEOUT).unwrap();
    let con = Connection::open(&p.pga_path).unwrap();
    // what Lutris does when it removes and recreates the category
    con.execute_batch(
        "DELETE FROM games_categories; DELETE FROM categories;
             INSERT INTO categories (id,name) VALUES (42,'.hidden');",
    )
    .unwrap();
    drop(con);
    set_flag_with(&p, 2, Flag::Hidden, true, None, BUSY_TIMEOUT).unwrap();
    assert_eq!(
        rows(
            &p,
            "SELECT category_id FROM games_categories WHERE game_id=2"
        ),
        42
    );
    assert_eq!(rows(&p, "SELECT COUNT(*) FROM categories"), 1);
}

#[test]
fn contention_times_out_and_changes_nothing() {
    let (_t, p) = fixture();
    let mut holder = Connection::open(&p.pga_path).unwrap();
    let tx = holder
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .unwrap();
    let t0 = std::time::Instant::now();
    let err = set_flag_with(
        &p,
        1,
        Flag::Favorite,
        true,
        None,
        Duration::from_millis(200),
    )
    .unwrap_err();
    assert!(is_busy(&err), "{err}");
    assert!(t0.elapsed() >= Duration::from_millis(150));
    drop(tx);
    assert_eq!(rows(&p, "SELECT COUNT(*) FROM games_categories"), 0);
    // and works afterwards
    set_flag_with(&p, 1, Flag::Favorite, true, None, BUSY_TIMEOUT).unwrap();
}

#[test]
fn missing_database_is_an_error_and_not_created() {
    let t = tempfile::tempdir().unwrap();
    let p = LutrisPaths::for_data_dir(t.path());
    assert!(set_flag_with(&p, 1, Flag::Favorite, true, None, BUSY_TIMEOUT).is_err());
    assert!(!p.pga_path.exists());
}

fn pfx(p: &LutrisPaths) -> String {
    backup_prefix(&p.pga_path)
}

#[test]
fn core_backup_created_reused_and_pruned() {
    let (t, p) = fixture();
    let dir = t.path().join("bk");
    let t0 = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let b1 = backup_once_at(&p.pga_path, &dir, t0).unwrap();
    assert!(b1.file_name().unwrap().to_str().unwrap().contains(".2027"));
    // the copy is a readable database with our data
    let c = Connection::open(&b1).unwrap();
    assert_eq!(
        c.query_row("SELECT COUNT(*) FROM games", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        3
    );
    drop(c);
    // reuse inside 24 h: same path
    let again = backup_once_at(&p.pga_path, &dir, SystemTime::now()).unwrap();
    // (file mtime is "now", t0 is the future of the file: the reuse test uses real now)
    assert_eq!(again, b1);
    assert_eq!(list_backups(&dir, &pfx(&p)).len(), 1);
}

#[test]
fn backups_are_pruned_to_five() {
    let (t, p) = fixture();
    let dir = t.path().join("bk");
    std::fs::create_dir_all(&dir).unwrap();
    // 7 old backups with mtimes days apart
    let now = SystemTime::now();
    for i in 0..7u64 {
        let f = dir.join(format!("{}2026010{i}-000000", pfx(&p)));
        std::fs::write(&f, b"x").unwrap();
        let age = Duration::from_secs(86400 * (10 + i));
        std::fs::File::options()
            .write(true)
            .open(&f)
            .unwrap()
            .set_modified(now - age)
            .unwrap();
    }
    let b = backup_once_at(&p.pga_path, &dir, now).unwrap();
    let left = list_backups(&dir, &pfx(&p));
    assert_eq!(left.len(), BACKUPS_KEPT);
    assert!(left.iter().any(|(p, _)| *p == b));
    // the newest old ones survived, the oldest went
    assert!(!dir.join(format!("{}20260106-000000", pfx(&p))).exists());
    assert!(dir.join(format!("{}20260100-000000", pfx(&p))).exists());
}

#[test]
fn backups_of_another_database_are_not_reused_or_counted() {
    // CW-2a: a fixture backup must never stand in for the real database's backup
    let (t, p) = fixture();
    let t2 = tempfile::tempdir().unwrap();
    let other = LutrisPaths::for_data_dir(t2.path());
    Connection::open(&other.pga_path)
        .unwrap()
        .execute_batch(SCHEMA)
        .unwrap();
    let dir = t.path().join("bk");
    let b_other = backup_once(&other.pga_path, &dir).unwrap();
    let b = backup_once(&p.pga_path, &dir).unwrap();
    assert_ne!(
        b, b_other,
        "a young backup of another database is not reused"
    );
    assert_eq!(
        list_backups(&dir, &pfx(&p)),
        vec![(
            b.clone(),
            std::fs::metadata(&b).unwrap().modified().unwrap()
        )]
    );
}

#[test]
fn backups_made_before_the_rename_are_pruned_and_never_reused() {
    // CW-2: `pga.db.<stamp>` files from the old naming
    let (t, p) = fixture();
    let dir = t.path().join("bk");
    std::fs::create_dir_all(&dir).unwrap();
    let now = SystemTime::now();
    let old = |name: &str, days: u64| {
        let f = dir.join(name);
        std::fs::write(&f, b"x").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&f)
            .unwrap()
            .set_modified(now - Duration::from_secs(86400 * days))
            .unwrap();
        f
    };
    let young = old("pga.db.20261120-100000", 1);
    let ancient = old("pga.db.20260101-100000", 40);
    // not an old backup name: left alone
    let other = old("pga.db.notes.txt", 90);
    let hashed = old("pga.db.deadbeef.20200101-000000", 90); // another database's, not ours
    // in a folder that is not the console's own (a fixture's), old-style names are never pruned
    let elsewhere = t.path().join("console");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let b = backup_at_age_in(&p.pga_path, &dir, now, BACKUP_MAX_AGE, &elsewhere).unwrap();
    assert!(ancient.exists(), "not the console's folder: kept");
    std::fs::remove_file(b).unwrap();
    // in the console's folder: a young legacy backup is not reused (its database is unknown), an old one goes
    let b = backup_at_age_in(&p.pga_path, &dir, now, BACKUP_MAX_AGE, &dir).unwrap();
    assert!(b.to_string_lossy().contains(&pfx(&p)));
    assert!(young.exists(), "inside the daily window");
    assert!(!ancient.exists(), "older than 30 days: pruned");
    assert!(other.exists() && hashed.exists());
}

#[test]
fn a_damaged_young_backup_is_not_reused_and_stale_tmp_files_go() {
    // CW-2b, CW-2c
    let (t, p) = fixture();
    let dir = t.path().join("bk");
    let b = backup_once(&p.pga_path, &dir).unwrap();
    std::fs::write(
        &b,
        b"not a database at all, just text that is long enough for a header",
    )
    .unwrap();
    let tmp = dir.join(format!("{}20200101-000000.1.tmp", pfx(&p)));
    std::fs::write(&tmp, b"x").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&tmp)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(7200))
        .unwrap();
    let b2 = backup_once_at(
        &p.pga_path,
        &dir,
        SystemTime::now() + Duration::from_secs(5),
    )
    .unwrap();
    let c = Connection::open(&b2).unwrap();
    assert_eq!(
        c.query_row("SELECT COUNT(*) FROM games", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        3
    );
    assert!(!tmp.exists(), "stale .tmp deleted");
}

#[test]
fn one_backup_per_day_survives_a_day_of_sessions() {
    // r3-CD-5: five backups made today must not push out yesterday's and the days before
    let (t, p) = fixture();
    let dir = t.path().join("bk");
    std::fs::create_dir_all(&dir).unwrap();
    let now = SystemTime::now();
    let mk = |name: &str, age: Duration| {
        let f = dir.join(format!("{}{name}", pfx(&p)));
        std::fs::write(&f, b"x").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&f)
            .unwrap()
            .set_modified(now - age)
            .unwrap();
        f
    };
    let h = |n: u64| Duration::from_secs(3600 * n);
    let old: Vec<_> = (1..=3)
        .map(|d| mk(&format!("old{d}"), h(24 * d + 1)))
        .collect();
    let today: Vec<_> = (0..6)
        .map(|i| mk(&format!("today{i}"), Duration::from_secs(60 * (i + 1))))
        .collect();
    let newest = backup_once_at(&p.pga_path, &dir, now + Duration::from_secs(1)).unwrap();
    let _ = &newest;
    for f in &old {
        assert!(f.exists(), "{f:?} (one per day for a week) must survive");
    }
    assert!(
        !today[5].exists(),
        "the oldest of today surplus goes: {:?}",
        list_backups(&dir, &pfx(&p))
    );
    assert!(today[0].exists());
}

#[test]
fn core_backup_first_write_makes_one_backup() {
    let (t, p) = fixture();
    let dir = t.path().join("bk");
    set_flag_with(&p, 1, Flag::Favorite, true, Some(&dir), BUSY_TIMEOUT).unwrap();
    set_flag_with(&p, 2, Flag::Favorite, true, Some(&dir), BUSY_TIMEOUT).unwrap();
    assert_eq!(list_backups(&dir, &pfx(&p)).len(), 1);
    // the backup holds the state before the write
    let b = &list_backups(&dir, &pfx(&p))[0].0;
    let c = Connection::open(b).unwrap();
    assert_eq!(
        c.query_row("SELECT COUNT(*) FROM games_categories", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
}

#[test]
fn concurrent_first_writes_all_succeed() {
    let (t, p) = fixture();
    let dir = t.path().join("bk");
    let hs: Vec<_> = (0..6)
        .map(|i| {
            let (p, dir) = (p.clone(), dir.clone());
            std::thread::spawn(move || {
                set_flag_with(
                    &p,
                    1 + i % 3,
                    Flag::Favorite,
                    true,
                    Some(&dir),
                    BUSY_TIMEOUT,
                )
            })
        })
        .collect();
    for h in hs {
        h.join().unwrap().unwrap();
    }
    assert_eq!(list_backups(&dir, &pfx(&p)).len(), 1);
    assert_eq!(read_flags(&p).unwrap().favorites, HashSet::from([1, 2, 3]));
}

#[test]
fn a_backup_noted_after_a_writes_clock_read_counts_as_fresh() {
    // the 6a gate: of two first writes at once, the one that read the clock first can take the
    // lock second; it saw the other's backup as made after its `now` and made a second one
    // (`concurrent_first_writes_all_succeed` failed now and then)
    let (t, p) = fixture();
    let dir = t.path().join("bk");
    let count = || list_backups(&dir, &backup_prefix(&p.pga_path)).len();
    let t0 = SystemTime::now();
    backup_before_write(&p.pga_path, &dir, t0, FIRST_WRITE_BACKUP_AGE).unwrap();
    assert_eq!(count(), 1);
    let early = t0 - Duration::from_secs(1);
    backup_before_write(&p.pga_path, &dir, early, FIRST_WRITE_BACKUP_AGE).unwrap();
    assert_eq!(
        count(),
        1,
        "a backup noted after the write read the clock is fresh"
    );
    // a clock set back by more than the window: the noted backup does not count
    let back = t0 - FIRST_WRITE_BACKUP_AGE - Duration::from_secs(60);
    backup_before_write(&p.pga_path, &dir, back, FIRST_WRITE_BACKUP_AGE).unwrap();
    assert_eq!(
        count(),
        2,
        "a clock set back by more than the window makes a backup"
    );
}

#[test]
fn first_write_backup_is_not_a_day_old() {
    let (t, p) = fixture();
    let dir = t.path().join("bk");
    let now = SystemTime::now();
    let old = backup_once_at(&p.pga_path, &dir, now).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&old)
        .unwrap()
        .set_modified(now - Duration::from_secs(7200))
        .unwrap();
    // the backup is 2 h old: reused under the 24 h rule, not under the first-write rule
    assert_eq!(backup_once_at(&p.pga_path, &dir, now).unwrap(), old);
    // (same second: a new file beside the old one, review 1 of the build, p4-rv1-safety-6)
    let fresh = backup_at_age(&p.pga_path, &dir, now, FIRST_WRITE_BACKUP_AGE).unwrap();
    let m = std::fs::metadata(&fresh).unwrap().modified().unwrap();
    assert!(m > now - Duration::from_secs(60), "{m:?}");
}

/// Review 1 of the build (p4-rv1-safety-6): two backups of one database in the same second
/// both stay: the second is put in place under the next free name of that second, and the
/// first file is neither deleted nor replaced (it used to be removed, then the new copy renamed
/// over its name); no temp file is left.
#[test]
fn core_backup_same_second_keeps_both() {
    use std::os::unix::fs::MetadataExt;
    let (t, p) = fixture();
    let dir = t.path().join("bk");
    let now = SystemTime::now();
    let ino = |f: &Path| std::fs::metadata(f).unwrap().ino();
    let a = backup_at_age(&p.pga_path, &dir, now, Duration::ZERO).unwrap();
    let first = ino(&a);
    let b = backup_at_age(&p.pga_path, &dir, now, Duration::ZERO).unwrap();
    let c = backup_at_age(&p.pga_path, &dir, now, Duration::ZERO).unwrap();
    assert_ne!(a, b);
    assert_ne!(b, c);
    assert_eq!(ino(&a), first, "the first backup is the same file");
    assert!(b.to_string_lossy().ends_with(".1") && c.to_string_lossy().ends_with(".2"));
    for f in [&a, &b, &c] {
        assert!(backup_is_valid(f), "{}", f.display());
    }
    let tmp: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(tmp.is_empty(), "{tmp:?}");
}

#[test]
fn a_category_row_deleted_right_after_the_commit_is_restored_once() {
    // CW-5: Lutris deletes the empty-looking category between our insert and our commit
    let (_t, p) = fixture();
    let c = Connection::open(&p.pga_path).unwrap();
    c.execute_batch(
        "CREATE TABLE once (x INTEGER); INSERT INTO once VALUES (1);
             CREATE TRIGGER lutris_cleanup AFTER INSERT ON games_categories
             WHEN EXISTS (SELECT 1 FROM once)
             BEGIN DELETE FROM categories WHERE id = NEW.category_id; DELETE FROM once; END;",
    )
    .unwrap();
    drop(c);
    set_flag_with(&p, 1, Flag::Hidden, true, None, BUSY_TIMEOUT).unwrap();
    assert!(
        read_flags(&p).unwrap().hidden.contains(&1),
        "the flag is really set"
    );
}

#[test]
fn clearing_a_game_removes_only_its_rows() {
    let (_t, p) = fixture();
    set_flag_with(&p, 1, Flag::Hidden, true, None, BUSY_TIMEOUT).unwrap();
    set_flag_with(&p, 1, Flag::Favorite, true, None, BUSY_TIMEOUT).unwrap();
    set_flag_with(&p, 2, Flag::Hidden, true, None, BUSY_TIMEOUT).unwrap();
    assert_eq!(clear_game_categories(&p, 1, None, None).unwrap(), 2);
    let f = read_flags(&p).unwrap();
    assert!(f.favorites.is_empty());
    assert_eq!(f.hidden, HashSet::from([2]));
    let c = Connection::open(&p.pga_path).unwrap();
    let n: i64 = c
        .query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 2, "the category rows stay");
}

#[test]
fn clearing_only_the_listed_links_keeps_a_link_added_later() {
    // r21-LW-3: the user adds a category in Lutris after the id was flagged
    let (_t, p) = fixture();
    set_flag_with(&p, 1, Flag::Hidden, true, None, BUSY_TIMEOUT).unwrap();
    let seen = game_links(&p, 1).unwrap();
    assert_eq!(seen.len(), 1);
    set_flag_with(&p, 1, Flag::Favorite, true, None, BUSY_TIMEOUT).unwrap();
    assert_eq!(game_links(&p, 1).unwrap().len(), 2);
    assert_eq!(clear_game_categories(&p, 1, Some(&seen), None).unwrap(), 1);
    let f = read_flags(&p).unwrap();
    assert!(f.favorites.contains(&1), "the later link survives");
    assert!(f.hidden.is_empty());
}

#[test]
fn a_delete_after_the_window_makes_a_new_backup_and_one_right_after_reuses_it() {
    // r21-LW-4: a console that runs for days must not delete with a days-old backup
    let (t, p) = fixture();
    let dir = t.path().join("bk");
    let t0 = SystemTime::now();
    let count = || list_backups(&dir, &backup_prefix(&p.pga_path)).len();
    set_flag_with(&p, 1, Flag::Hidden, true, None, BUSY_TIMEOUT).unwrap();
    clear_game_categories_at(&p, 1, None, Some(&dir), t0).unwrap();
    assert_eq!(count(), 1);
    set_flag_with(&p, 1, Flag::Hidden, true, None, BUSY_TIMEOUT).unwrap();
    // 60 s later: the first backup still stands
    clear_game_categories_at(&p, 1, None, Some(&dir), t0 + Duration::from_secs(60)).unwrap();
    assert_eq!(count(), 1, "reused inside the window");
    set_flag_with(&p, 1, Flag::Hidden, true, None, BUSY_TIMEOUT).unwrap();
    // a day later: a fresh backup (it holds the link that is about to go)
    clear_game_categories_at(&p, 1, None, Some(&dir), t0 + Duration::from_secs(86_400)).unwrap();
    assert_eq!(count(), 2, "a new backup after the window");
}

#[test]
fn a_flag_write_that_reuses_an_old_backup_does_not_make_it_count_as_fresh_for_a_delete() {
    // r2b-core-1-2: the reused backup's age is kept, so a delete a minute later makes its own
    let (t, p) = fixture();
    let dir = t.path().join("bk");
    let t0 = SystemTime::now();
    let count = || list_backups(&dir, &backup_prefix(&p.pga_path)).len();
    let old = backup_at_age(&p.pga_path, &dir, t0, FIRST_WRITE_BACKUP_AGE).unwrap();
    // it is 50 minutes old
    std::fs::File::options()
        .write(true)
        .open(&old)
        .unwrap()
        .set_modified(t0 - Duration::from_secs(50 * 60))
        .unwrap();
    assert_eq!(count(), 1);
    // a flag write inside the one-hour window reuses it
    backup_before_write(&p.pga_path, &dir, t0, FIRST_WRITE_BACKUP_AGE).unwrap();
    assert_eq!(count(), 1, "the 50 minute old backup was reused");
    set_flag_with(&p, 1, Flag::Hidden, true, None, BUSY_TIMEOUT).unwrap();
    // a clean-up delete a minute later: that backup is far outside the 5 minute window
    clear_game_categories_at(&p, 1, None, Some(&dir), t0 + Duration::from_secs(60)).unwrap();
    assert_eq!(count(), 2, "the delete made a backup of its own");
}

// ---- phase 4: the backup and flag pins, snapshots (spec 4.3, 4.8, 10.1) ----

#[test]
fn core_backup_failure_aborts_write() {
    let (t, p) = fixture();
    // the backup folder cannot be made: a file stands where it should be
    let blocked = t.path().join("bk");
    std::fs::write(&blocked, b"not a folder").unwrap();
    let before = std::fs::read(&p.pga_path).unwrap();
    let e = set_flag_with(&p, 1, Flag::Favorite, true, Some(&blocked), BUSY_TIMEOUT).unwrap_err();
    assert!(matches!(e, Error::Backup(_)), "{e:?}");
    assert!(
        e.to_string().starts_with("Backup failed, nothing changed"),
        "{e}"
    );
    assert_eq!(
        std::fs::read(&p.pga_path).unwrap(),
        before,
        "nothing written"
    );
    assert!(read_flags(&p).unwrap().favorites.is_empty());
    // the id-reuse clear too
    set_flag_with(&p, 2, Flag::Hidden, true, None, BUSY_TIMEOUT).unwrap();
    let e = clear_game_categories(&p, 2, None, Some(&blocked)).unwrap_err();
    assert!(matches!(e, Error::Backup(_)), "{e:?}");
    assert!(
        read_flags(&p).unwrap().hidden.contains(&2),
        "the link stays"
    );
}

fn pin_flag(flag: Flag, other: Flag) {
    let (t, p) = fixture();
    let dir = t.path().join("bk");
    // the other flag is set on the same game and must not move
    set_flag_with(&p, 2, other, true, Some(&dir), BUSY_TIMEOUT).unwrap();
    set_flag_with(&p, 2, flag, true, Some(&dir), BUSY_TIMEOUT).unwrap();
    let f = read_flags(&p).unwrap();
    assert!(f.has(flag, 2) && f.has(other, 2));
    // read_flags and the pga.db row agree
    let links_of_2 = |name: &str| -> i64 {
        Connection::open(&p.pga_path)
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM games_categories gc JOIN categories c ON c.id = gc.category_id \
                     WHERE gc.game_id = 2 AND c.name = ?1",
                [name],
                |r| r.get(0),
            )
            .unwrap()
    };
    assert_eq!(links_of_2(flag.category()), 1);
    set_flag_with(&p, 2, flag, false, Some(&dir), BUSY_TIMEOUT).unwrap();
    let f = read_flags(&p).unwrap();
    assert!(!f.has(flag, 2), "cleared");
    assert!(f.has(other, 2), "the other flag is untouched");
    assert_eq!(links_of_2(flag.category()), 0);
    assert_eq!(links_of_2(other.category()), 1);
}

#[test]
fn core_flag_favorite() {
    pin_flag(Flag::Favorite, Flag::Hidden);
}

#[test]
fn core_flag_hidden() {
    pin_flag(Flag::Hidden, Flag::Favorite);
}

fn snaps(dir: &Path, p: &LutrisPaths) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = list_backups(dir, &snapshot_prefix(&p.pga_path))
        .into_iter()
        .map(|(p, _)| p)
        .collect();
    v.sort();
    v
}

#[test]
fn core_snapshot_same_second() {
    let (t, p) = fixture();
    let dir = t.path().join("bk");
    // the real clock, read once: both snapshots carry the same one-second stamp
    let now = SystemTime::now();
    let a = snapshot_at(&p.pga_path, &dir, now, "test").unwrap();
    let a_bytes = std::fs::read(&a).unwrap();
    set_flag_with(&p, 1, Flag::Favorite, true, None, BUSY_TIMEOUT).unwrap();
    let b = snapshot_at(&p.pga_path, &dir, now, "test").unwrap();
    assert_ne!(a, b, "two distinct files");
    assert!(a.to_string_lossy().ends_with(".001"), "{a:?}");
    assert!(b.to_string_lossy().ends_with(".002"), "{b:?}");
    assert_eq!(
        std::fs::read(&a).unwrap(),
        a_bytes,
        "the first is unchanged"
    );
    let count = |f: &Path| {
        Connection::open(f)
            .unwrap()
            .query_row("SELECT COUNT(*) FROM games_categories", [], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap()
    };
    assert_eq!((count(&a), count(&b)), (0, 1));
    // and with the live clock: two more inside the same run never collide
    let c = snapshot(&p.pga_path, &dir, "test").unwrap();
    let d = snapshot(&p.pga_path, &dir, "test").unwrap();
    assert_ne!(c, d);
    assert_eq!(snaps(&dir, &p).len(), 4);
    // the snapshot prefix is not the backup prefix: snapshots are not "backups" to reuse
    assert!(list_backups(&dir, &backup_prefix(&p.pga_path)).is_empty());
}

#[test]
fn core_snapshot_rotation_keeps_session_backup() {
    let (t, p) = fixture();
    let dir = t.path().join("bk");
    set_flag_with(&p, 1, Flag::Favorite, true, Some(&dir), BUSY_TIMEOUT).unwrap();
    let session = list_backups(&dir, &backup_prefix(&p.pga_path));
    assert_eq!(session.len(), 1);
    // older than every snapshot: a rotation that counted it would remove it first
    std::fs::File::options()
        .write(true)
        .open(&session[0].0)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(3600))
        .unwrap();
    let session = list_backups(&dir, &backup_prefix(&p.pga_path));
    // mtimes in the past, one second apart, in the order the snapshots are made (a new file is
    // newer than all of them until its own mtime is set)
    let t0 = SystemTime::now() - Duration::from_secs(100);
    let mut made = Vec::new();
    for i in 0..25u64 {
        let at = t0 + Duration::from_secs(i);
        let s = snapshot_at(&p.pga_path, &dir, at, "test").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&s)
            .unwrap()
            .set_modified(at)
            .unwrap();
        made.push(s);
    }
    let left = snaps(&dir, &p);
    assert_eq!(left.len(), SNAPSHOTS_KEPT);
    // the oldest went first
    for s in &made[..5] {
        assert!(!s.exists(), "{s:?}");
    }
    for s in &made[5..] {
        assert!(s.exists(), "{s:?}");
    }
    assert_eq!(
        list_backups(&dir, &backup_prefix(&p.pga_path)),
        session,
        "the first-write backup survives"
    );
}

#[test]
fn stamp_format() {
    assert_eq!(utc_stamp(UNIX_EPOCH), "19700101-000000");
    assert_eq!(
        utc_stamp(UNIX_EPOCH + Duration::from_secs(1_800_000_000)),
        "20270115-080000"
    );
    for (secs, want) in [
        (951_782_400, "20000229-000000"),
        (4_107_542_400, "21000301-000000"),
        (4_107_542_399, "21000228-235959"),
    ] {
        assert_eq!(utc_stamp(UNIX_EPOCH + Duration::from_secs(secs)), want);
    }
}
