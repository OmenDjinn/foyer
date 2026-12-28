//! Opening state.db: pragmas, migrations, backups, recovery.

use crate::{Error, Result};
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// A Rust step of a migration (phase 4 spec 4.2): runs inside the migration's transaction, right
/// after its SQL file and before `PRAGMA foreign_key_check` and the commit.
pub type PostStep = fn(&rusqlite::Transaction<'_>) -> Result<()>;

/// The numbered migrations, embedded in the binary: `(version, name, sql, post-step)`. Each file
/// inserts its own `schema_version` row. Every entry runs in one transaction: the SQL, the
/// post-step, then `PRAGMA foreign_key_check`, which must return no row; any failure rolls the
/// whole entry back, so the file stays at the version before it.
pub const MIGRATIONS: &[(i64, &str, &str, Option<PostStep>)] = &[
    (
        1,
        "init",
        include_str!("../../../docs/state-db/0001_init.sql"),
        None,
    ),
    (
        2,
        "organizing",
        include_str!("../../../docs/state-db/0002_organizing.sql"),
        None,
    ),
    (
        3,
        "extensions",
        include_str!("../../../docs/state-db/0003_extensions.sql"),
        None,
    ),
    (
        4,
        "hardening",
        include_str!("../../../docs/state-db/0004_hardening.sql"),
        None,
    ),
    (
        5,
        "phase4",
        include_str!("../../../docs/state-db/0005_phase4.sql"),
        Some(crate::names::migrate_0005_names),
    ),
];

/// Newest schema version this build understands.
pub const LATEST: i64 = 5;

/// How many `state.db.bak-v<old>` copies are kept.
pub const BACKUPS_KEPT: usize = 3;

/// How many `state.db.bak-fold-<old>-<new>` copies (taken before a fold re-run, spec 4.2) are
/// kept, counted apart from the `bak-v` copies. [`StateDb::recover`] never offers them.
pub const FOLD_BACKUPS_KEPT: usize = 3;

/// How many `state.db.daily-<YYYYMMDD>` copies are kept (one per day, taken at most once a day).
pub const DAILY_KEPT: usize = 7;

/// Unix seconds now (the one clock, `lco_base::now`).
pub use lco_base::now;

/// What opening the file did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenOutcome {
    /// New file created and migrated to the latest version.
    Fresh,
    /// Older file migrated (`from` to `to`); a backup `state.db.bak-v<from>` was written.
    Migrated { from: i64, to: i64 },
    /// Already at the latest version.
    Current,
    /// The file is from a newer app: opened read-only, nothing written.
    ReadOnlyNewer { found: i64 },
    /// The file was unreadable: moved to `bad`, a fresh database was created.
    Recovered { bad: PathBuf },
    /// The file was unreadable: moved to `bad`, and the newest valid backup (`from`) was restored
    /// (and migrated if it was older). Changes since that backup are lost.
    Restored { bad: PathBuf, from: PathBuf },
}

/// kv key that holds a restore or fresh-file notice until the console has shown it.
pub const RESTORE_NOTICE_KEY: &str = "last_restore_notice";
const NOTICE_SEP: &str = "\n---\n";
/// How many restore notices wait in the file for the console.
pub const NOTICES_KEPT: usize = 5;
/// kv key of the time of the last `quick_check` of the file (unix seconds).
pub const CHECKED_KEY: &str = "integrity_checked_at";
/// How often `open` runs `quick_check` on a file that opens fine.
pub const CHECK_EVERY_SECS: i64 = 86_400;

/// An open state.db connection (one per thread; the console is the main writer, `lco-ext` commands open it too).
pub struct StateDb {
    pub conn: Connection,
    path: Option<PathBuf>,
    pub outcome: OpenOutcome,
    read_only: bool,
}

fn setup(conn: &Connection, read_only: bool) -> rusqlite::Result<()> {
    conn.busy_timeout(std::time::Duration::from_millis(5000))?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    if !read_only {
        // journal_mode returns a row, so query it instead of executing
        let _: String = conn.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))?;
    }
    Ok(())
}

/// Schema version of an open connection, 0 when there is no `schema_version` table.
pub fn schema_version(conn: &Connection) -> rusqlite::Result<i64> {
    let has: i64 = conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='schema_version'",
        [],
        |r| r.get(0),
    )?;
    if has == 0 {
        return Ok(0);
    }
    conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_version",
        [],
        |r| r.get(0),
    )
}

/// Fail here when a test asked for it (a no-op in a normal build).
#[inline]
pub(crate) fn fail_point(_point: &str) -> Result<()> {
    #[cfg(test)]
    if fail::hit(_point) {
        return Err(Error::Invalid(format!("test failure at {_point}")));
    }
    Ok(())
}

/// Every row `PRAGMA foreign_key_check` reports, as `table rowid -> parent` text (empty = none).
pub fn foreign_key_problems(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut st = conn.prepare("PRAGMA foreign_key_check")?;
    let rows = st.query_map([], |r| {
        Ok(format!(
            "{} row {} -> {}",
            r.get::<_, String>(0)?,
            r.get::<_, Option<i64>>(1)?
                .map_or_else(|| "?".to_owned(), |v| v.to_string()),
            r.get::<_, String>(2)?
        ))
    })?;
    rows.collect()
}

/// Apply every migration above `from`, each in its own transaction. On a failure the entry is
/// rolled back and [`Error::MigrationFailed`] says which one and the version the file keeps.
fn apply_migrations(conn: &Connection, from: i64) -> Result<()> {
    let mut at = from;
    for (v, name, sql, post) in MIGRATIONS.iter().filter(|m| m.0 > from) {
        apply_one(conn, *v, sql, *post).map_err(|e| Error::MigrationFailed {
            failed: *v,
            at,
            backup: None,
            reason: format!("{name}: {e}"),
        })?;
        at = *v;
    }
    Ok(())
}

/// One migration entry: its SQL, its post-step, `PRAGMA foreign_key_check` (no row allowed),
/// then the commit. Dropping the transaction on any error rolls the whole entry back.
fn apply_one(conn: &Connection, v: i64, sql: &str, post: Option<PostStep>) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(sql)
        .map_err(|e| Error::Invalid(format!("its SQL: {e}")))?;
    fail_point(&format!("migration-{v}-sql"))?;
    if let Some(step) = post {
        step(&tx).map_err(|e| Error::Invalid(format!("its Rust step: {e}")))?;
    }
    let bad = foreign_key_problems(&tx)?;
    if !bad.is_empty() {
        return Err(Error::Invalid(format!(
            "foreign_key_check: {} row(s): {}",
            bad.len(),
            bad.join("; ")
        )));
    }
    tx.commit()?;
    Ok(())
}

pub(crate) fn backup_name(path: &Path, version: i64) -> PathBuf {
    let mut n = path.as_os_str().to_owned();
    n.push(format!(".bak-v{version}"));
    PathBuf::from(n)
}

/// `state.db.bak-fold-<old>-<new>`: the copy taken before a fold re-run (spec 4.2). Characters
/// other than ASCII letters, digits, `.`, `-` and `_` in a version are written as `_` (a stored
/// version is file content, so a `/` must never reach the file name).
pub fn fold_backup_name(path: &Path, old: &str, new: &str) -> PathBuf {
    let clean = |s: &str| -> String {
        s.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    };
    let mut n = path.as_os_str().to_owned();
    n.push(format!(".bak-fold-{}-{}", clean(old), clean(new)));
    PathBuf::from(n)
}

/// A consistent copy of the open database at `dest`, written with `VACUUM INTO` (it reads the
/// connection's newest committed state, WAL included, even while another connection holds an
/// older read snapshot) to `<dest>.tmp` and renamed over `dest`: an older file of that name is
/// replaced, never kept. Must run outside a transaction. Any failure is returned and leaves no
/// `.tmp` behind (spec 4.2, R3-4: the copy before a migration is never skipped).
pub(crate) fn copy_database(conn: &Connection, dest: &Path) -> Result<()> {
    let mut tmp = dest.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let _ = std::fs::remove_file(&tmp);
    let t = tmp
        .to_str()
        .ok_or_else(|| Error::Invalid("backup path is not UTF-8".into()))?;
    let made = fail_point("copy")
        .and_then(|()| Ok(conn.execute("VACUUM INTO ?1", [t]).map(|_| ())?))
        .and_then(|()| Ok(std::fs::rename(&tmp, dest)?));
    if made.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    made
}

/// Keep the newest [`BACKUPS_KEPT`] `bak-v<n>` copies (by version) and, apart from them, the
/// newest [`FOLD_BACKUPS_KEPT`] `bak-fold-` copies (by modification time, then name).
pub(crate) fn prune_backups(path: &Path) {
    let Some(dir) = path.parent() else { return };
    let Some(stem) = path.file_name().and_then(|s| s.to_str()) else {
        return;
    };
    let prefix = format!("{stem}.bak-v");
    let fold_prefix = format!("{stem}.bak-fold-");
    let mut found: Vec<(i64, PathBuf)> = vec![];
    let mut folds: Vec<(SystemTime, String, PathBuf)> = vec![];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(n) = e.file_name().into_string() else {
            continue;
        };
        if let Some(v) = n.strip_prefix(&prefix).and_then(|v| v.parse::<i64>().ok()) {
            found.push((v, e.path()));
        } else if n.starts_with(&fold_prefix) && !n.ends_with(".tmp") {
            let at = e
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(UNIX_EPOCH);
            folds.push((at, n, e.path()));
        }
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    for (_, p) in found.into_iter().skip(BACKUPS_KEPT) {
        let _ = std::fs::remove_file(p);
    }
    folds.sort_by(|a, b| (&b.0, &b.1).cmp(&(&a.0, &a.1)));
    for (_, _, p) in folds.into_iter().skip(FOLD_BACKUPS_KEPT) {
        let _ = std::fs::remove_file(p);
    }
}

/// The marker file that carries a notice the state.db row could not (r2 E1).
fn notice_marker(path: &Path) -> PathBuf {
    let mut m = path.as_os_str().to_owned();
    m.push(".notice");
    PathBuf::from(m)
}

fn parse_notices(v: &str) -> Vec<OpenOutcome> {
    v.split(NOTICE_SEP)
        .filter_map(|e| {
            let mut it = e.lines();
            match (it.next()?, it.next(), it.next()) {
                ("restored", Some(bad), Some(from)) => Some(OpenOutcome::Restored {
                    bad: bad.into(),
                    from: from.into(),
                }),
                ("recovered", Some(bad), None) => Some(OpenOutcome::Recovered { bad: bad.into() }),
                _ => None,
            }
        })
        .collect()
}

/// Dated daily copies (newest first), then migration copies (newest version first). A fold copy
/// (`bak-fold-`) is never one: it is a manual way back (spec 4.2).
fn backup_candidates(path: &Path) -> Vec<PathBuf> {
    let Some(dir) = path.parent() else {
        return vec![];
    };
    let Some(stem) = path.file_name().and_then(|s| s.to_str()) else {
        return vec![];
    };
    let (daily_p, ver_p) = (format!("{stem}.daily-"), format!("{stem}.bak-v"));
    let mut daily: Vec<(String, PathBuf)> = vec![];
    let mut vers: Vec<(i64, PathBuf)> = vec![];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(n) = e.file_name().into_string() else {
            continue;
        };
        if let Some(d) = n
            .strip_prefix(&daily_p)
            .filter(|d| d.len() == 8 && d.bytes().all(|b| b.is_ascii_digit()))
        {
            daily.push((d.to_owned(), e.path()));
        } else if let Some(v) = n.strip_prefix(&ver_p).and_then(|v| v.parse().ok()) {
            vers.push((v, e.path()));
        }
    }
    daily.sort_by(|a, b| b.0.cmp(&a.0));
    vers.sort_by_key(|v| std::cmp::Reverse(v.0));
    daily
        .into_iter()
        .map(|d| d.1)
        .chain(vers.into_iter().map(|v| v.1))
        .collect()
}

/// A backup is usable when it opens, passes `integrity_check` and has a schema.
fn backup_is_valid(path: &Path) -> bool {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .ok()
        .is_some_and(|c| {
            c.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
                .is_ok_and(|r| r == "ok")
                && schema_version(&c).is_ok_and(|v| v > 0)
        })
}

/// `YYYYMMDD` (UTC) of unix seconds.
fn day_stamp(secs: i64) -> String {
    let (y, m, d) = lco_base::civil_from_days(secs.div_euclid(86400));
    format!("{y:04}{m:02}{d:02}")
}

fn is_corrupt(e: &rusqlite::Error) -> bool {
    use rusqlite::ErrorCode::*;
    matches!(e.sqlite_error_code(), Some(NotADatabase | DatabaseCorrupt))
}

impl StateDb {
    /// Open (creating, migrating or recovering) the file at `path`. Only the owner of the schema
    /// does that (spec 4.6): while [`crate::applock::enforce`] is on and this process does not
    /// hold the app lock, this is [`StateDb::open_no_migrate`] instead: an older file gives
    /// [`Error::NeedsOwner`] and stays untouched, a missing one is not created, a damaged one is
    /// not moved aside.
    pub fn open(path: &Path) -> Result<StateDb> {
        if !crate::applock::may_own_schema() {
            if !path.exists() {
                return Err(Error::NeedsOwner {
                    found: 0,
                    needs: LATEST,
                });
            }
            return Self::open_no_migrate(path, false);
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let db = match Self::try_open(path) {
            Ok(db) => db.scheduled_check(path),
            Err(Error::Sqlite(e)) if is_corrupt(&e) => Self::recover(path),
            Err(e) => Err(e),
        }?;
        // the names, when the fold changed since they were computed (spec 4.2); never fails
        db.rerun_fold_if_needed();
        Ok(db)
    }

    /// A file can open and still have a damaged page (r21-IS-5). Once a day (kv
    /// [`CHECKED_KEY`]) `quick_check` runs; on a failure the file takes the restore path of an
    /// unreadable one: moved to `.bad`, the newest valid daily copy put back, and the notice kept.
    fn scheduled_check(self, path: &Path) -> Result<StateDb> {
        self.scheduled_check_at(path, now())
    }

    pub(crate) fn scheduled_check_at(self, path: &Path, at: i64) -> Result<StateDb> {
        if self.read_only || matches!(self.outcome, OpenOutcome::Fresh) {
            return Ok(self);
        }
        let last = self
            .kv_get(CHECKED_KEY)
            .ok()
            .flatten()
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(0);
        if at - last < CHECK_EVERY_SECS && last <= at {
            return Ok(self);
        }
        let res: rusqlite::Result<String> =
            self.conn.query_row("PRAGMA quick_check", [], |r| r.get(0));
        match res {
            Ok(r) if r == "ok" => {
                let _ = self.kv_set(CHECKED_KEY, &at.to_string());
                Ok(self)
            }
            // a lock or a busy file says nothing about damage: look again in a day
            Err(e) if !is_corrupt(&e) => {
                tracing::warn!("state.db quick_check could not run: {e}");
                Ok(self)
            }
            bad => {
                // Replacing the file by an empty one would lose more than the damaged page:
                // without a valid copy the file stays, and the next look is a day away.
                if !backup_candidates(path).iter().any(|b| backup_is_valid(b)) {
                    tracing::warn!(
                        ?bad,
                        "state.db failed quick_check and no backup is valid; left as it is"
                    );
                    let _ = self.kv_set(CHECKED_KEY, &at.to_string());
                    return Ok(self);
                }
                tracing::warn!(
                    ?bad,
                    "state.db failed quick_check; restoring it from a backup"
                );
                drop(self);
                Self::recover(path)
            }
        }
    }

    /// Open a file another process may be using: never migrate it, never move it aside, never
    /// switch its journal mode. A file at an older version or an unreadable one is an error (the
    /// process that owns the file upgrades or recovers it). One from a newer app opens read-only
    /// as usual. With `read_only` the connection cannot write at all; a missing file then gives
    /// an empty in-memory database that cannot write either.
    pub fn open_no_migrate(path: &Path, read_only: bool) -> Result<StateDb> {
        if !path.exists() {
            if read_only {
                let mut db = Self::open_memory()?;
                db.read_only = true;
                return Ok(db);
            }
            return Self::open(path);
        }
        let flags = if read_only {
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI
        } else {
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_URI
        };
        let conn = Connection::open_with_flags(path, flags)?;
        // no journal mode switch: that writes the header of a file we may not touch
        setup(&conn, true)?;
        let ver = schema_version(&conn)?;
        if ver < LATEST {
            return Err(Error::NeedsOwner {
                found: ver,
                needs: LATEST,
            });
        }
        if ver > LATEST {
            drop(conn);
            let ro = Connection::open_with_flags(
                path,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
            )?;
            setup(&ro, true)?;
            return Ok(StateDb {
                conn: ro,
                path: Some(path.to_owned()),
                outcome: OpenOutcome::ReadOnlyNewer { found: ver },
                read_only: true,
            });
        }
        Ok(StateDb {
            conn,
            path: Some(path.to_owned()),
            outcome: OpenOutcome::Current,
            read_only,
        })
    }

    /// The restore notices already waiting in the file at `path` (best effort: it may be damaged).
    fn prior_notices(path: &Path) -> Option<String> {
        let c = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
        )
        .ok()?;
        c.query_row(
            "SELECT value FROM kv WHERE key=?1",
            [RESTORE_NOTICE_KEY],
            |r| r.get(0),
        )
        .ok()
    }

    fn recover(path: &Path) -> Result<StateDb> {
        // `Some` even when the damaged file had no notice: the copy we restore must not bring
        // back the notice row it was saved with, which was shown and removed long ago (r25-EK-2)
        let prior = Some(Self::prior_notices(path).unwrap_or_default());
        let mut bad = path.as_os_str().to_owned();
        bad.push(".bad");
        let mut bad = PathBuf::from(bad);
        if bad.exists() {
            // keep the earlier bad file too
            let mut n = bad.as_os_str().to_owned();
            n.push(format!(".{}", now()));
            bad = PathBuf::from(n);
        }
        std::fs::rename(path, &bad)?;
        for ext in ["-wal", "-shm"] {
            let mut side = path.as_os_str().to_owned();
            side.push(ext);
            let side = PathBuf::from(side);
            // the commits that were only in the WAL stay next to the .bad file, so opening it finds them;
            // a sidecar left beside the new database would be replayed into it, so it must move or go
            let mut to = bad.as_os_str().to_owned();
            to.push(ext);
            if side.exists() && std::fs::rename(&side, PathBuf::from(to)).is_err() {
                let _ = std::fs::remove_file(&side);
            }
        }
        // the newest valid backup first: the user's tags, statuses and notes are in there
        for from in backup_candidates(path) {
            if !backup_is_valid(&from) || std::fs::copy(&from, path).is_err() {
                continue;
            }
            match Self::try_open(path) {
                Ok(mut db) => {
                    tracing::warn!(bad = %bad.display(), from = %from.display(),
                        "state.db was unreadable; moved aside, restored from a backup");
                    db.outcome = OpenOutcome::Restored { bad, from };
                    db.keep_notice_or_marker(prior.as_deref());
                    return Ok(db);
                }
                Err(_) => {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
        tracing::warn!(bad = %bad.display(), "state.db was unreadable; moved aside, starting fresh");
        let mut db = Self::try_open(path)?;
        db.outcome = OpenOutcome::Recovered { bad };
        db.keep_notice_or_marker(prior.as_deref());
        Ok(db)
    }

    /// Keep a data-loss outcome in the file itself (kv row [`RESTORE_NOTICE_KEY`]), so the
    /// console can still tell the user when another opener (an `lco-ext` command) did the
    /// restore first (r4-SD-7). The row holds a short list, oldest first and capped at
    /// [`NOTICES_KEPT`]: a second restore before the console ran does not hide the first
    /// (r25-EK-2). An error is returned, not only logged.
    #[doc(hidden)]
    pub fn remember_outcome(&self) -> Result<()> {
        self.remember_outcome_after(None)
    }

    /// The notice text of a data-loss outcome, or `None` for any other outcome.
    fn notice_entry(&self) -> Option<String> {
        match &self.outcome {
            OpenOutcome::Restored { bad, from } => {
                Some(format!("restored\n{}\n{}", bad.display(), from.display()))
            }
            OpenOutcome::Recovered { bad } => Some(format!("recovered\n{}", bad.display())),
            _ => None,
        }
    }

    /// The restore path: write the notice row; when that fails, retry once and then leave a
    /// marker file next to state.db (`state.db.notice`), which [`StateDb::take_restore_notices`]
    /// reads too. So an opener that cannot tell the user (an `lco-ext` command) never makes the
    /// notice vanish (r2 E1). Only when the marker cannot be written either is it logged.
    fn keep_notice_or_marker(&self, prior: Option<&str>) {
        let Err(first) = self.remember_outcome_after(prior) else {
            return;
        };
        if self.remember_outcome_after(prior).is_ok() {
            return;
        }
        let (Some(entry), Some(path)) = (self.notice_entry(), self.path.as_deref()) else {
            return;
        };
        let marker = notice_marker(path);
        let mut text = std::fs::read_to_string(&marker).unwrap_or_default();
        if !text.is_empty() {
            text.push_str(NOTICE_SEP);
        }
        text.push_str(&entry);
        match std::fs::write(&marker, text) {
            Ok(()) => tracing::warn!(
                "could not write the restore notice into state.db ({first}); kept it in {}",
                marker.display()
            ),
            Err(e) => {
                tracing::error!("could not keep the restore notice: {first}; marker file: {e}")
            }
        }
    }

    /// [`StateDb::remember_outcome`], with the notices that waited in the file this one replaced.
    fn remember_outcome_after(&self, prior: Option<&str>) -> Result<()> {
        let Some(entry) = self.notice_entry() else {
            return Ok(());
        };
        let mut all: Vec<String> = prior
            .map(str::to_owned)
            .or_else(|| self.kv_get(RESTORE_NOTICE_KEY).ok().flatten())
            .map(|v| {
                v.split(NOTICE_SEP)
                    .filter(|e| !e.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        all.push(entry);
        if all.len() > NOTICES_KEPT {
            all.drain(..all.len() - NOTICES_KEPT);
        }
        self.kv_set(RESTORE_NOTICE_KEY, &all.join(NOTICE_SEP))
    }

    /// The restore or fresh-file outcomes kept by earlier openers, oldest first, once: the row is
    /// removed. Empty when there are none (or the file is read only and the row cannot be removed).
    pub fn take_restore_notices(&self) -> Vec<OpenOutcome> {
        let mut out = vec![];
        if let Some(v) = self.kv_get(RESTORE_NOTICE_KEY).ok().flatten()
            && self
                .conn
                .execute("DELETE FROM kv WHERE key=?1", [RESTORE_NOTICE_KEY])
                .is_ok()
        {
            out = parse_notices(&v);
        }
        // a marker file left by a restore that could not write the row (see keep_notice_or_marker)
        if let Some(marker) = self.path.as_deref().map(notice_marker)
            && let Ok(v) = std::fs::read_to_string(&marker)
            && std::fs::remove_file(&marker).is_ok()
        {
            out.extend(parse_notices(&v));
        }
        out
    }

    /// The newest of [`StateDb::take_restore_notices`] (all of them are taken).
    pub fn take_restore_notice(&self) -> Option<OpenOutcome> {
        self.take_restore_notices().pop()
    }

    fn try_open(path: &Path) -> Result<StateDb> {
        let existed = path.exists();
        let mut conn = Connection::open(path)?;
        // force the header check now: a garbage file fails here, not later
        let ver = {
            setup(&conn, false)?;
            schema_version(&conn)?
        };
        if ver > LATEST {
            drop(conn);
            let ro = Connection::open_with_flags(
                path,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
            )?;
            setup(&ro, true)?;
            return Ok(StateDb {
                conn: ro,
                path: Some(path.to_owned()),
                outcome: OpenOutcome::ReadOnlyNewer { found: ver },
                read_only: true,
            });
        }
        let outcome = if ver == LATEST {
            OpenOutcome::Current
        } else if ver == 0 && !has_user_tables(&conn)? {
            apply_migrations(&conn, 0)?;
            OpenOutcome::Fresh
        } else {
            let mut copy = None;
            if existed && ver > 0 {
                // never skipped: a failed copy aborts the migration (spec 4.2, R3-4)
                let dest = backup_name(path, ver);
                copy_database(&conn, &dest).map_err(|e| Error::MigrationFailed {
                    failed: ver + 1,
                    at: ver,
                    backup: None,
                    reason: format!("the copy before the update could not be made: {e}"),
                })?;
                prune_backups(path);
                copy = Some(dest);
            }
            apply_migrations(&conn, ver).map_err(|e| match e {
                Error::MigrationFailed {
                    failed, at, reason, ..
                } => {
                    tracing::warn!(failed, at, backup = ?copy, %reason, "state.db migration failed; the file was not changed");
                    Error::MigrationFailed {
                        failed,
                        at,
                        backup: copy.clone(),
                        reason,
                    }
                }
                other => other,
            })?;
            OpenOutcome::Migrated {
                from: ver,
                to: LATEST,
            }
        };
        let _ = &mut conn;
        Ok(StateDb {
            conn,
            path: Some(path.to_owned()),
            outcome,
            read_only: false,
        })
    }

    /// An in-memory database at the latest version (tests).
    pub fn open_memory() -> Result<StateDb> {
        let conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        apply_migrations(&conn, 0)?;
        Ok(StateDb {
            conn,
            path: None,
            outcome: OpenOutcome::Fresh,
            read_only: false,
        })
    }

    /// Another connection to the same file (one connection per thread).
    pub fn connect_more(&self) -> Result<StateDb> {
        let path = self.path.as_ref().ok_or_else(|| {
            Error::Invalid("an in-memory database has no second connection".into())
        })?;
        let conn = if self.read_only {
            Connection::open_with_flags(
                path,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
            )?
        } else {
            Connection::open(path)?
        };
        setup(&conn, self.read_only)?;
        Ok(StateDb {
            conn,
            path: self.path.clone(),
            outcome: OpenOutcome::Current,
            read_only: self.read_only,
        })
    }

    /// Rolling backup: at most one `state.db.daily-<YYYYMMDD>` per day, written with `VACUUM INTO`
    /// (a consistent copy while the file is in use) and only when `integrity_check` passes, so a
    /// damaged file never replaces a good copy. The newest [`DAILY_KEPT`] stay. Returns the new
    /// copy, or `None` when today's exists, there is no file, or the check failed.
    pub fn daily_backup(&self, now: i64) -> Result<Option<PathBuf>> {
        let Some(path) = &self.path else {
            return Ok(None);
        };
        if self.read_only {
            return Ok(None);
        }
        let mut dest = path.as_os_str().to_owned();
        dest.push(format!(".daily-{}", day_stamp(now)));
        let dest = PathBuf::from(dest);
        if dest.exists() {
            return Ok(None);
        }
        let ok: String = self
            .conn
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        if ok != "ok" {
            tracing::warn!("state.db failed integrity_check ({ok}); no backup made");
            return Ok(None);
        }
        copy_database(&self.conn, &dest)?;
        // prune
        if let (Some(dir), Some(stem)) = (path.parent(), path.file_name().and_then(|s| s.to_str()))
        {
            let prefix = format!("{stem}.daily-");
            let mut all: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|e| {
                    let n = e.file_name().into_string().ok()?;
                    let d = n.strip_prefix(&prefix)?;
                    (d.len() == 8 && d.bytes().all(|b| b.is_ascii_digit()))
                        .then(|| (d.to_owned(), e.path()))
                })
                .collect();
            all.sort_by(|a, b| b.0.cmp(&a.0));
            for (_, p) in all.into_iter().skip(DAILY_KEPT) {
                let _ = std::fs::remove_file(p);
            }
        }
        Ok(Some(dest))
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// True when the file is from a newer app and nothing may be written.
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    pub fn version(&self) -> Result<i64> {
        Ok(schema_version(&self.conn)?)
    }

    pub(crate) fn writable(&self) -> Result<()> {
        if self.read_only {
            let found = self.version().unwrap_or(0);
            return Err(Error::ReadOnly {
                found,
                known: LATEST,
            });
        }
        Ok(())
    }
}

fn has_user_tables(conn: &Connection) -> rusqlite::Result<bool> {
    let n: i64 = conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
        [],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

/// Attach Lutris' `pga.db` as `alias` read-only. Any write through the alias fails.
pub fn attach_pga(conn: &Connection, pga: &Path, alias: &str) -> Result<()> {
    if !alias.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(Error::Invalid("bad alias".into()));
    }
    let mut uri = String::from("file:");
    for b in pga.to_string_lossy().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                uri.push(b as char)
            }
            _ => uri.push_str(&format!("%{b:02X}")),
        }
    }
    uri.push_str("?mode=ro");
    conn.execute(&format!("ATTACH DATABASE ?1 AS {alias}"), [uri])?;
    Ok(())
}

/// Test-only failure points (thread-local, so parallel tests do not see each other's).
#[cfg(test)]
pub(crate) mod fail {
    use std::cell::Cell;
    thread_local! {
        static AT: Cell<Option<&'static str>> = const { Cell::new(None) };
    }
    /// Make the named point fail on this thread until [`clear`].
    pub(crate) fn set(point: &'static str) {
        AT.with(|a| a.set(Some(point)));
    }
    pub(crate) fn clear() {
        AT.with(|a| a.set(None));
    }
    pub(crate) fn hit(point: &str) -> bool {
        AT.with(|a| a.get() == Some(point))
    }
}

#[cfg(test)]
mod day_stamp_tests {
    use super::day_stamp;

    #[test]
    fn known_days() {
        assert_eq!(day_stamp(0), "19700101");
        assert_eq!(day_stamp(951_782_400 + 86_399), "20000229");
        assert_eq!(day_stamp(4_107_542_400), "21000301");
        assert_eq!(day_stamp(-1), "19691231");
        assert_eq!(day_stamp(-2_203_891_200), "19000301");
    }
}
