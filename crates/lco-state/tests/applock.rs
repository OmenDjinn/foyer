//! The app lock's check in `StateDb::open` (phase 4 spec 4.6). A test binary of its own: the
//! check and the owner count are process-wide, so no other test may run beside it.

use lco_state::applock::{self, AppLock};
use lco_state::db::{self, LATEST, MIGRATIONS};
use lco_state::{Error, OpenOutcome, StateDb};
use rusqlite::Connection;
use std::path::Path;

/// A version 4 file (rollback journal, so opening it creates no side file) and its bytes.
fn v4_file(path: &Path) -> Vec<u8> {
    {
        let c = Connection::open(path).unwrap();
        c.pragma_update(None, "foreign_keys", "ON").unwrap();
        for m in &MIGRATIONS[..4] {
            c.execute_batch(m.2).unwrap();
        }
        c.execute("INSERT INTO kv VALUES ('keep','me')", [])
            .unwrap();
    }
    std::fs::read(path).unwrap()
}

fn files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    v.sort();
    v
}

#[test]
fn state_open_requires_app_lock() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a");
    let b = dir.path().join("b");
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    let (pa, pb) = (a.join("state.db"), b.join("state.db"));
    let (bytes_a, bytes_b) = (v4_file(&pa), v4_file(&pb));

    // the default (the data merge ships it off): open migrates as before
    assert!(!applock::enforced());
    assert!(applock::may_own_schema());

    // enforcement on, no lock: an old file is refused and untouched, a missing one not created
    applock::enforce(true);
    assert!(!applock::held());
    match StateDb::open(&pa) {
        Err(Error::NeedsOwner { found: 4, needs }) => assert_eq!(needs, LATEST),
        other => panic!("{:?}", other.map(|d| d.outcome)),
    }
    assert_eq!(
        std::fs::read(&pa).unwrap(),
        bytes_a,
        "the file is untouched"
    );
    assert_eq!(files(&a), vec!["state.db"], "no copy, no side file");
    let missing = dir.path().join("c").join("state.db");
    assert!(matches!(
        StateDb::open(&missing),
        Err(Error::NeedsOwner { found: 0, .. })
    ));
    assert!(!missing.exists() && !missing.parent().unwrap().exists());
    // a damaged file is not moved aside either
    let bad = dir.path().join("bad.db");
    std::fs::write(&bad, vec![b'x'; 4096]).unwrap();
    assert!(StateDb::open(&bad).is_err());
    assert!(bad.exists() && !dir.path().join("bad.db.bad").exists());

    // the holder of app.lock migrates
    let lock = AppLock::take(dir.path())
        .unwrap()
        .expect("the lock is free");
    assert!(applock::held());
    let db = StateDb::open(&pa).unwrap();
    assert_eq!(
        db.outcome,
        OpenOutcome::Migrated {
            from: 4,
            to: LATEST
        }
    );
    assert_eq!(db.kv_get("keep").unwrap().as_deref(), Some("me"));
    drop(db);
    // a second take in the same process is refused while the first lives
    assert!(AppLock::take(dir.path()).unwrap().is_none());
    drop(lock);
    assert!(!applock::held());
    // without the lock again: refused
    assert!(matches!(
        StateDb::open(&pb),
        Err(Error::NeedsOwner { found: 4, .. })
    ));
    assert_eq!(std::fs::read(&pb).unwrap(), bytes_b);

    // a test owner migrates
    applock::test_owner();
    let db = StateDb::open(&pb).unwrap();
    assert_eq!(
        db.outcome,
        OpenOutcome::Migrated {
            from: 4,
            to: LATEST
        }
    );
    assert_eq!(db.version().unwrap(), db::LATEST);
}
