//! Verification 2 (p4-lutris-v2-spec-1, p4-lutris-v2-defects-2): `LCO_LUTRIS_DATA_DIR` exported by mistake
//! outside test mode never sends a backup into Lutris's own data folder.
//!
//! The test runs itself again as a child process with a clean environment: `HOME` is a folder under the
//! cargo target's tmp folder (on disk, not the /tmp RAM disk), the variable names another, marked folder,
//! and nothing says test mode. The child finds the Lutris folder with `policy::discover_paths(false)` (the
//! one resolver, which ignores the variable there), takes the backup folder from
//! `categories::backup_dir_for` and writes a flag. The parent then checks where the first-write backup
//! went. Only public items that existed before the fix are used, so this file also runs on that code.

use lco_core::categories::{self, Flag};
use lco_core::policy;
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

const CHILD: &str = "LCO_BACKUP_DIR_TEST_CHILD";
const NAME: &str = "core_backups_never_land_in_the_lutris_folder_outside_test_mode";
/// An old-style backup name (`pga.db.<stamp>`, before the per-database names).
const LEGACY: &str = "pga.db.20200101-000000";

fn lutris_db(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    let c = Connection::open(dir.join("pga.db")).unwrap();
    c.execute_batch(
        "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, slug TEXT);
         CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT UNIQUE);
         CREATE TABLE games_categories (game_id INTEGER, category_id INTEGER);
         INSERT INTO games VALUES (1, 'Alpha', 'alpha');",
    )
    .unwrap();
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|r| {
            r.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

#[test]
fn core_backups_never_land_in_the_lutris_folder_outside_test_mode() {
    if std::env::var_os(CHILD).is_some() {
        child();
        return;
    }
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join("backup-dir-outside-test-mode");
    let _ = std::fs::remove_dir_all(&base);
    let home = base.join("home");
    let lutris = home.join(".local/share/lutris");
    let console = home.join(".local/share/lutris-console/backups");
    let other = base.join("other");
    lutris_db(&lutris);
    lutris_db(&other);
    std::fs::write(other.join(policy::MARKER), "a test fixture\n").unwrap();
    std::fs::create_dir_all(&console).unwrap();
    // an old-style backup in the console's own folder, older than the 30 days they are kept
    let legacy = console.join(LEGACY);
    std::fs::write(&legacy, b"x").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&legacy)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(40 * 86400))
        .unwrap();

    let out = Command::new(std::env::current_exe().unwrap())
        .args([NAME, "--exact", "--nocapture", "--test-threads=1"])
        .env_clear()
        .env("HOME", &home)
        .env(lco_core::paths::ENV_DATA_DIR, &other)
        .env(CHILD, "1")
        .output()
        .unwrap();
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{said}");
    assert!(said.contains("1 passed"), "the child ran the test: {said}");

    assert!(
        !lutris.join("backups").exists(),
        "a backup folder inside Lutris's own data folder: {:?}",
        names(&lutris.join("backups"))
    );
    assert!(
        !other.join("backups").exists(),
        "nor in the variable's folder"
    );
    let made: Vec<String> = names(&console)
        .into_iter()
        .filter(|n| n.starts_with("pga.db.") && n != LEGACY)
        .collect();
    assert_eq!(
        made.len(),
        1,
        "the first-write backup, in the console's folder: {made:?}"
    );
    assert!(
        !legacy.exists(),
        "old-style names are pruned in the console's folder"
    );
    let fav: i64 = Connection::open(lutris.join("pga.db"))
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM games_categories gc JOIN categories c ON c.id = gc.category_id \
             WHERE c.name = 'favorite' AND gc.game_id = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(fav, 1, "the write went to the folder discover_paths gave");
    std::fs::remove_dir_all(&base).unwrap();
}

/// The child: a run outside test mode with the variable exported by mistake.
fn child() {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    let paths = policy::discover_paths(false).unwrap();
    assert_eq!(
        paths.data_dir,
        home.join(".local/share/lutris"),
        "outside test mode the variable is ignored"
    );
    let dir = categories::backup_dir_for(&paths);
    println!("backup folder: {}", dir.display());
    categories::set_flag(&paths, 1, Flag::Favorite, true, Some(&dir)).unwrap();
}
