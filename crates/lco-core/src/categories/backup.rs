//! The backups and snapshots of `pga.db` taken before the console writes to it: the first-write and
//! daily backups ([`backup_once`]) and the fresh snapshot before every destructive write ([`snapshot`]).

use super::*;
use crate::paths::LutrisPaths;
use crate::{Error, Result};
use rusqlite::{Connection, OpenFlags};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A backup newer than this is reused instead of making another.
pub const BACKUP_MAX_AGE: Duration = Duration::from_secs(24 * 3600);
/// The backup taken before a process's first write is reused only if younger than this, so it
/// always reflects the database about as it was before our write.
pub const FIRST_WRITE_BACKUP_AGE: Duration = Duration::from_secs(3600);
/// How many dated backups are kept at least (the newest ones).
pub const BACKUPS_KEPT: usize = 5;
/// Besides those, one backup per day is kept for this many days.
pub const DAILY_DAYS: u64 = 7;

/// Where backups go: `~/.local/share/lutris-console/backups` (ours). Only computes the path.
pub fn backup_dir() -> PathBuf {
    crate::lutris_helper::console_data_dir().join("backups")
}

impl crate::policy::WritePolicy {
    /// The folder for the pga.db backups and snapshots of writes under this policy (spec 4.8): `Fixture`
    /// keeps them beside its fixture database (`<root>/backups`), `Real` and `Off` use the console's own
    /// folder ([`backup_dir`]). Decided by the policy, never by `LCO_LUTRIS_DATA_DIR`, so a variable
    /// exported by mistake outside test mode never sends backups into Lutris's own data folder (4.9 F7;
    /// Verification 2).
    pub fn backup_dir(&self) -> PathBuf {
        match self {
            crate::policy::WritePolicy::Fixture(f) => f.root.join("backups"),
            crate::policy::WritePolicy::Real | crate::policy::WritePolicy::Off(_) => backup_dir(),
        }
    }
}

/// The backup folder for writes to `paths` where no [`WritePolicy`](crate::policy::WritePolicy) is at hand
/// (new code uses [`WritePolicy::backup_dir`](crate::policy::WritePolicy::backup_dir)). A test world, whose
/// `paths` follow `LCO_LUTRIS_DATA_DIR`, keeps its backups next to its fixture database, so a test run
/// never touches the user's real `~/.local/share/lutris-console/backups`; anything else gets
/// [`backup_dir`]. The variable counts only when it names the folder of `paths` itself and that folder is
/// not the user's real Lutris folder, so the paths of `policy::discover_paths(false)` (which ignores the
/// variable) never get a backup folder inside Lutris's own data (4.9 F7; Verification 2).
pub fn backup_dir_for(paths: &LutrisPaths) -> PathBuf {
    backup_dir_for_with(
        paths,
        std::env::var_os(crate::paths::ENV_DATA_DIR).as_deref(),
        crate::policy::passwd_home().as_deref(),
    )
}

/// [`backup_dir_for`] with the variable and the passwd home given (tests).
pub(crate) fn backup_dir_for_with(
    paths: &LutrisPaths,
    data_dir_var: Option<&std::ffi::OsStr>,
    passwd_home: Option<&Path>,
) -> PathBuf {
    let canon = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let dir = canon(&paths.data_dir);
    let test_world = data_dir_var
        .filter(|v| !v.is_empty())
        .is_some_and(|v| canon(Path::new(v)) == dir)
        && !passwd_home.is_some_and(|h| dir.starts_with(crate::policy::real_lutris_dir(h)));
    if test_world {
        paths.data_dir.join("backups")
    } else {
        backup_dir()
    }
}

/// Old-style backup names (`pga.db.<stamp>`) were only ever written to the console's own folder, so they
/// are pruned only there: `dir` is `console` ([`backup_dir`]), compared as folders, any spelling. A
/// fixture's folder, or any other, never prunes them. Decided by the folder, not by `LCO_LUTRIS_DATA_DIR`
/// (Verification 2).
pub(super) fn legacy_prune_allowed(dir: &Path, console: &Path) -> bool {
    match (dir.canonicalize(), console.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Copy `pga_path` to `<dir>/pga.db.<hash>.<YYYYMMDD-HHMMSS>` (UTC, hash of the path) with `VACUUM INTO` on a read-only
/// source connection (a consistent snapshot, no extra rusqlite feature needed), unless a valid backup
/// of this database younger than [`BACKUP_MAX_AGE`] exists (so "reused" means at most that old);
/// then prune: the newest [`BACKUPS_KEPT`] and one per day for [`DAILY_DAYS`] days stay. Returns the backup path
/// (new or reused). Creates `dir` (ours) if missing.
pub fn backup_once(pga_path: &Path, dir: &Path) -> Result<PathBuf> {
    backup_once_at(pga_path, dir, SystemTime::now())
}

/// Backups are per database: `pga.db.<8 hex of the pga path>.<stamp>`, so a fixture or a second
/// Lutris data folder never replaces or counts against the backups of another database.
pub(super) fn backup_prefix(pga_path: &Path) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for b in pga_path.as_os_str().as_encoded_bytes() {
        h ^= u32::from(*b);
        h = h.wrapping_mul(0x0100_0193);
    }
    format!("pga.db.{h:08x}.")
}

/// Backups made before the per-database names (`pga.db.<YYYYMMDD-HHMMSS>`) belong to no known
/// database, so they are never reused. They are pruned with the same newest/daily rule, and any
/// older than this is deleted.
const LEGACY_MAX_AGE: Duration = Duration::from_secs(30 * 86400);

/// A leftover `.tmp` (a failed `VACUUM INTO`) older than this is deleted.
const STALE_TMP_AGE: Duration = Duration::from_secs(3600);

/// A reused backup must open as SQLite and pass a quick check.
pub(super) fn backup_is_valid(path: &Path) -> bool {
    use std::io::Read;
    let mut magic = [0u8; 16];
    let has_header = std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut magic))
        .is_ok()
        && &magic == b"SQLite format 3\0";
    has_header
        && Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .and_then(|c| c.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0)))
        .is_ok_and(|r| r == "ok")
}

fn io_err(path: &Path, source: std::io::Error) -> Error {
    Error::Io {
        path: path.to_owned(),
        source,
    }
}

/// Existing backups as (path, mtime), newest first.
pub(super) fn list_backups(dir: &Path, prefix: &str) -> Vec<(PathBuf, SystemTime)> {
    let mut v: Vec<(PathBuf, SystemTime)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let n = e.file_name();
            let n = n.to_string_lossy();
            n.starts_with(prefix) && !n.ends_with(".tmp")
        })
        .filter_map(|e| {
            let m = e.metadata().ok()?.modified().ok()?;
            Some((e.path(), m))
        })
        .collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.cmp(&a.0)));
    v
}

pub(crate) fn backup_once_at(pga_path: &Path, dir: &Path, now: SystemTime) -> Result<PathBuf> {
    backup_at_age(pga_path, dir, now, BACKUP_MAX_AGE)
}

pub(crate) fn backup_at_age(
    pga_path: &Path,
    dir: &Path,
    now: SystemTime,
    max_age: Duration,
) -> Result<PathBuf> {
    backup_at_age_in(pga_path, dir, now, max_age, &backup_dir())
}

/// [`backup_at_age`] with the console's own folder given (`console`, where old-style names are pruned).
pub(crate) fn backup_at_age_in(
    pga_path: &Path,
    dir: &Path,
    now: SystemTime,
    max_age: Duration,
    console: &Path,
) -> Result<PathBuf> {
    std::fs::create_dir_all(dir).map_err(|e| io_err(dir, e))?;
    let prefix = backup_prefix(pga_path);
    remove_stale_tmp(dir, &prefix, now);
    // reuse the newest backup of THIS database when it is young enough and a valid database
    if let Some((p, m)) = list_backups(dir, &prefix).into_iter().next()
        && now.duration_since(m).is_ok_and(|age| age < max_age)
        && backup_is_valid(&p)
    {
        return Ok(p);
    }
    let stamp = utc_stamp(now);
    // unique per process and call, so two writers never share a half-written file
    let seq = BACKUP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = dir.join(format!("{prefix}{stamp}.{}.{seq}.tmp", std::process::id()));
    let _ = std::fs::remove_file(&tmp); // ours: this pid and sequence
    let wrap = |source| Error::Db {
        path: pga_path.to_owned(),
        source,
    };
    {
        let con = Connection::open_with_flags(
            pga_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(wrap)?;
        con.busy_timeout(BUSY_TIMEOUT).map_err(wrap)?;
        let target = tmp
            .to_str()
            .ok_or_else(|| Error::Other(format!("backup path not UTF-8: {}", tmp.display())))?;
        con.execute("VACUUM INTO ?1", [target]).map_err(wrap)?;
    }
    // put in place with `hard_link` under the first free name of its second (`<stamp>`, then
    // `<stamp>.1` and on): it fails when the name exists, so a backup made in the same second never
    // deletes or replaces another, as snapshots do (review 1 of the build, p4-rv1-safety-6)
    let placed = std::iter::once(format!("{prefix}{stamp}"))
        .chain((1..=999).map(|n| format!("{prefix}{stamp}.{n}")))
        .find_map(|name| {
            let dest = dir.join(name);
            match std::fs::hard_link(&tmp, &dest) {
                Ok(()) => Some(Ok(dest)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
                Err(e) => Some(Err(io_err(&dest, e))),
            }
        });
    let _ = std::fs::remove_file(&tmp);
    let dest = placed.unwrap_or_else(|| {
        Err(Error::Other(format!(
            "no free backup name for {prefix}{stamp} (1000 taken)"
        )))
    })?;
    prune_backups(dir, &prefix, now);
    // old-style names belong to the console's own backups: pruned only in that folder
    if legacy_prune_allowed(dir, console) {
        prune_legacy_backups(dir, now);
    }
    Ok(dest)
}

fn remove_stale_tmp(dir: &Path, prefix: &str, now: SystemTime) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let n = e.file_name();
        let n = n.to_string_lossy();
        if n.starts_with(prefix)
            && n.ends_with(".tmp")
            && e.metadata()
                .and_then(|m| m.modified())
                .is_ok_and(|m| now.duration_since(m).is_ok_and(|a| a > STALE_TMP_AGE))
        {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Keep the [`BACKUPS_KEPT`] newest, plus the newest one of each of the last [`DAILY_DAYS`]
/// days, so a run of sessions in one day cannot replace the whole history.
fn prune_backups(dir: &Path, prefix: &str, now: SystemTime) {
    let mut days: HashSet<u64> = HashSet::new();
    for (i, (path, m)) in list_backups(dir, prefix).into_iter().enumerate() {
        let age_days = now
            .duration_since(m)
            .map(|a| a.as_secs() / 86400)
            .unwrap_or(0);
        let day = m
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() / 86400)
            .unwrap_or(0);
        let daily = age_days < DAILY_DAYS && days.insert(day);
        if i >= BACKUPS_KEPT && !daily {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// The old backup names: `pga.db.` and a stamp, no path hash.
fn is_legacy_backup(name: &str) -> bool {
    name.strip_prefix("pga.db.").is_some_and(|s| {
        s.len() == 15
            && s.bytes().enumerate().all(|(i, b)| {
                if i == 8 {
                    b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            })
    })
}

/// Prune the old-style backups: the same count and daily rule as [`prune_backups`], and nothing
/// older than [`LEGACY_MAX_AGE`] stays.
fn prune_legacy_backups(dir: &Path, now: SystemTime) {
    let mut v: Vec<(PathBuf, SystemTime)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| is_legacy_backup(&e.file_name().to_string_lossy()))
        .filter_map(|e| Some((e.path(), e.metadata().ok()?.modified().ok()?)))
        .collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.cmp(&a.0)));
    let mut days: HashSet<u64> = HashSet::new();
    for (i, (path, m)) in v.into_iter().enumerate() {
        let age = now.duration_since(m).unwrap_or_default();
        let day = m
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() / 86400)
            .unwrap_or(0);
        let daily = age.as_secs() / 86400 < DAILY_DAYS && days.insert(day);
        if age > LEGACY_MAX_AGE || (i >= BACKUPS_KEPT && !daily) {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// `YYYYMMDD-HHMMSS` in UTC without a date crate.
pub(super) fn utc_stamp(t: SystemTime) -> String {
    let secs = t
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    let (y, m, d) = lco_base::civil_from_days(days);
    format!(
        "{y:04}{m:02}{d:02}-{:02}{:02}{:02}",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// How long a backup made by a clean-up delete stays good for the next delete (r21-LW-4).
pub const CLEAR_BACKUP_WINDOW: Duration = Duration::from_secs(300);

/// Databases backed up in this process and when: a write makes a new backup when the last one of
/// this process is older than the window of that kind of write (r21-LW-4: a console that runs
/// for days must not delete links with a days-old backup).
static BACKED_UP: Mutex<Vec<(PathBuf, SystemTime)>> = Mutex::new(Vec::new());

/// Counts the temp files of the first-write and daily backups of this process.
static BACKUP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Back `db` up unless this process did it less than `window` away from `now`. One lock across
/// check, backup and note: concurrent first writes wait for the one that makes the backup instead
/// of all racing on the same temp file. A backup noted after `now` was read counts as fresh: it is
/// another thread's, made while this one waited for the lock (the 6a gate: of two first writes at
/// once, the one that read the clock first could take the lock second and make a second backup;
/// `concurrent_first_writes_all_succeed` failed now and then). A clock set back by more than the
/// window still makes a backup. A backup failure is returned (the write must not go on).
pub(super) fn backup_before_write(
    db: &Path,
    dir: &Path,
    now: SystemTime,
    window: Duration,
) -> Result<()> {
    let mut done = BACKED_UP.lock().unwrap_or_else(|e| e.into_inner());
    let last = done.iter().find(|(p, _)| p == db).map(|(_, t)| *t);
    let fresh = |t: SystemTime| match now.duration_since(t) {
        Ok(age) => age < window,
        Err(ahead) => ahead.duration() < window,
    };
    if last.is_some_and(fresh) {
        return Ok(());
    }
    let b = backup_at_age(db, dir, now, window).map_err(|e| Error::Backup(Box::new(e)))?;
    tracing::info!("pga.db backup: {}", b.display());
    // the age of the backup that stands, not "now": a flag write may reuse one that is nearly an
    // hour old, and a clean-up delete a minute later must not count that as fresh (r2b-core-1-2)
    let made = std::fs::metadata(&b)
        .and_then(|m| m.modified())
        .ok()
        .filter(|t| *t <= now)
        .unwrap_or(now);
    done.retain(|(p, _)| p != db);
    done.push((db.to_owned(), made));
    Ok(())
}

/// How many snapshots of one database are kept (D47, D74). They have their own prefix, so they never
/// rotate out the first-write and daily backups (`pga.db.<hash>.`), and those never rotate them out.
pub const SNAPSHOTS_KEPT: usize = 20;

/// Snapshots are `pga-snap.<8 hex of the pga path>.<UTC stamp>.<NNN>`: a prefix the `pga.db.<hash>.`
/// pruning does not match.
pub(super) fn snapshot_prefix(pga_path: &Path) -> String {
    let p = backup_prefix(pga_path);
    format!("pga-snap.{}", p.strip_prefix("pga.db.").unwrap_or(&p))
}

/// Counts the temp files of this process, so two snapshots never share one.
static SNAP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A fresh copy of `pga_path` in `dir` before a destructive write (D47, D74, spec 4.8): always, with no
/// debounce. `VACUUM INTO` a unique `.tmp`, then put in place under the lowest free three-digit
/// sequence of its UTC stamp with `hard_link` (which fails when the name exists, so a snapshot never
/// replaces another, review 3; safety-2), then the `.tmp` is removed and the oldest snapshots beyond
/// [`SNAPSHOTS_KEPT`] go. `reason` is logged. An error means the destructive write must not run.
pub fn snapshot(pga_path: &Path, dir: &Path, reason: &str) -> Result<PathBuf> {
    snapshot_at(pga_path, dir, SystemTime::now(), reason)
}

pub(crate) fn snapshot_at(
    pga_path: &Path,
    dir: &Path,
    now: SystemTime,
    reason: &str,
) -> Result<PathBuf> {
    snapshot_keeping(pga_path, dir, now, reason, None)
}

/// The file identity (device, inode) of `p`, when it exists.
fn file_id(p: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(p).ok().map(|m| (m.dev(), m.ino()))
}

/// [`snapshot_at`], and the rotation never removes the file `keep` (the snapshot `cats restore` reads,
/// Verification 1: restoring from the oldest of the 20 kept must not delete it, a second `--category`
/// restore needs it). It is compared as a file (device and inode), so any spelling of its path counts.
pub(crate) fn snapshot_keeping(
    pga_path: &Path,
    dir: &Path,
    now: SystemTime,
    reason: &str,
    keep: Option<&Path>,
) -> Result<PathBuf> {
    let keep = keep.and_then(file_id);
    std::fs::create_dir_all(dir).map_err(|e| io_err(dir, e))?;
    let prefix = snapshot_prefix(pga_path);
    remove_stale_tmp(dir, &prefix, now);
    let stamp = utc_stamp(now);
    let seq = SNAP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = dir.join(format!("{prefix}{stamp}.{}.{seq}.tmp", std::process::id()));
    let _ = std::fs::remove_file(&tmp); // ours: this pid and sequence
    let wrap = |source| Error::Db {
        path: pga_path.to_owned(),
        source,
    };
    {
        let con = Connection::open_with_flags(
            pga_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(wrap)?;
        con.busy_timeout(BUSY_TIMEOUT).map_err(wrap)?;
        let target = tmp
            .to_str()
            .ok_or_else(|| Error::Other(format!("snapshot path not UTF-8: {}", tmp.display())))?;
        con.execute("VACUUM INTO ?1", [target]).map_err(wrap)?;
    }
    let placed = (1..=999).find_map(|n| {
        let dest = dir.join(format!("{prefix}{stamp}.{n:03}"));
        match std::fs::hard_link(&tmp, &dest) {
            Ok(()) => Some(Ok(dest)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
            Err(e) => Some(Err(io_err(&dest, e))),
        }
    });
    let _ = std::fs::remove_file(&tmp);
    let dest = placed.unwrap_or_else(|| {
        Err(Error::Other(format!(
            "no free snapshot name for {prefix}{stamp} (999 taken)"
        )))
    })?;
    tracing::info!("pga.db snapshot ({reason}): {}", dest.display());
    for (old, _) in list_backups(dir, &prefix).into_iter().skip(SNAPSHOTS_KEPT) {
        if keep.is_some() && file_id(&old) == keep {
            continue;
        }
        let _ = std::fs::remove_file(old);
    }
    Ok(dest)
}

/// [`snapshot`] for a write: a failure becomes [`Error::Backup`] ("Backup failed, nothing changed").
/// `keep`: a file the rotation must leave (the source of `cats restore`), see [`snapshot_keeping`].
pub(super) fn snapshot_for_write(
    pga_path: &Path,
    dir: &Path,
    now: SystemTime,
    reason: &str,
    keep: Option<&Path>,
) -> Result<PathBuf> {
    snapshot_keeping(pga_path, dir, now, reason, keep).map_err(|e| Error::Backup(Box::new(e)))
}
