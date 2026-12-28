//! The database after the program went back to an older version of itself (docs/updates.md).

use crate::db::{LATEST, backup_name, copy_database, schema_version};
use crate::{Error, Result};
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

fn beside(path: &Path, end: &str) -> PathBuf {
    let mut n = path.as_os_str().to_owned();
    n.push(end);
    PathBuf::from(n)
}

/// A `state.db` from a newer version (this one could only read it) is kept as `state.db.newer-v<n>`, and the copy that its
/// migration made, `state.db.bak-v<LATEST>`, takes its place. `Some(n)`: that was done. `None`: there was nothing to do,
/// or there is no such copy, and the database stays the way it is.
///
/// For the holder of the app lock, before it opens the database. The path never names nothing or half a file.
pub fn step_back(path: &Path) -> Result<Option<i64>> {
    if !path.exists() {
        return Ok(None);
    }
    let copy = backup_name(path, LATEST);
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    conn.busy_timeout(Duration::from_secs(2))?;
    let found = schema_version(&conn)?;
    if found <= LATEST || version_of(&copy) != Some(LATEST) {
        return Ok(None);
    }
    let newer = beside(path, &format!(".newer-v{found}"));
    copy_database(&conn, &newer)?;
    // what is still in the log goes into the file: a log that stays would be played into the other database
    let busy: i64 = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0))?;
    drop(conn);
    let log = std::fs::metadata(beside(path, "-wal")).map_or(0, |m| m.len());
    if busy != 0 || log != 0 {
        return Err(Error::Invalid(format!(
            "{} is in use by another program",
            path.display()
        )));
    }
    for end in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(beside(path, end));
    }
    let tmp = beside(path, ".step");
    std::fs::copy(&copy, &tmp)?;
    for f in [&newer, &tmp] {
        std::fs::File::open(f)?.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    if let Some(d) = path.parent() {
        std::fs::File::open(d)?.sync_all()?;
    }
    Ok(Some(found))
}

/// Since when an older version that writes schema `db` would miss changes: its copy was made then. `None`: it reads the
/// database as it is.
pub fn missing_since(path: &Path, db: i64) -> Option<SystemTime> {
    if db >= LATEST {
        return None;
    }
    std::fs::metadata(backup_name(path, db))
        .and_then(|m| m.modified())
        .ok()
}

/// The schema of a copy that is whole.
fn version_of(copy: &Path) -> Option<i64> {
    let c = Connection::open_with_flags(copy, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let ok: String = c
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .ok()?;
    (ok == "ok").then(|| schema_version(&c).ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StateDb;

    fn kv(path: &Path) -> Option<String> {
        let c = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        c.query_row("SELECT value FROM kv WHERE key='who'", [], |r| r.get(0))
            .ok()
    }

    /// A newer version migrated the database (it kept the copy) and wrote something, the last of it only in the log.
    fn newer(dir: &Path) -> PathBuf {
        crate::applock::test_owner();
        let f = dir.join("state.db");
        let db = StateDb::open(&f).unwrap();
        db.kv_set("who", "the older one").unwrap();
        drop(db);
        let c = Connection::open(&f).unwrap();
        copy_database(&c, &backup_name(&f, LATEST)).unwrap();
        // stopped in the middle: the log is not played into the file
        c.pragma_update(None, "journal_mode", "WAL").unwrap();
        c.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
        c.execute(
            "UPDATE schema_version SET version=?1 WHERE version=?2",
            [LATEST + 1, LATEST],
        )
        .unwrap();
        c.execute("UPDATE kv SET value='the newer one' WHERE key='who'", [])
            .unwrap();
        std::mem::forget(c);
        f
    }

    #[test]
    fn a_newer_database_goes_aside_and_the_copy_from_before_comes_back() {
        let t = tempfile::tempdir().unwrap();
        let f = newer(t.path());
        assert!(StateDb::open(&f).unwrap().is_read_only(), "only readable");
        assert_eq!(step_back(&f).unwrap(), Some(LATEST + 1));
        let db = StateDb::open(&f).unwrap();
        assert!(!db.is_read_only());
        assert_eq!(db.kv_get("who").unwrap().as_deref(), Some("the older one"));
        drop(db);
        let aside = beside(&f, &format!(".newer-v{}", LATEST + 1));
        assert_eq!(
            kv(&aside).as_deref(),
            Some("the newer one"),
            "with what was only in the log"
        );
        assert_eq!(step_back(&f).unwrap(), None, "once is enough");
        let left: Vec<_> = std::fs::read_dir(t.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().into_string().unwrap())
            .filter(|n| n.contains(".step") || n.contains(".tmp"))
            .collect();
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn without_a_good_copy_the_database_stays_as_it_is() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(step_back(&t.path().join("state.db")).unwrap(), None);
        let f = newer(t.path());
        let copy = backup_name(&f, LATEST);
        std::fs::write(&copy, "no database").unwrap();
        assert_eq!(step_back(&f).unwrap(), None);
        std::fs::remove_file(&copy).unwrap();
        assert_eq!(step_back(&f).unwrap(), None);
        assert_eq!(kv(&f).as_deref(), Some("the newer one"));
    }

    #[test]
    fn a_database_of_this_version_is_not_touched() {
        let t = tempfile::tempdir().unwrap();
        crate::applock::test_owner();
        let f = t.path().join("state.db");
        StateDb::open(&f).unwrap().kv_set("who", "me").unwrap();
        let c = Connection::open(&f).unwrap();
        copy_database(&c, &backup_name(&f, LATEST)).unwrap();
        c.execute("UPDATE kv SET value='later' WHERE key='who'", [])
            .unwrap();
        drop(c);
        assert_eq!(step_back(&f).unwrap(), None);
        assert_eq!(kv(&f).as_deref(), Some("later"));
        assert_eq!(missing_since(&f, LATEST), None);
        assert!(missing_since(&f, LATEST - 1).is_none(), "no copy, no date");
        std::fs::write(backup_name(&f, LATEST - 1), "x").unwrap();
        assert!(missing_since(&f, LATEST - 1).is_some());
    }
}
