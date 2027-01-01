//! `cache.db`: disposable answers (docs/state-db/cache-0001.sql). Deleting the file loses only
//! cached answers. The rules (protocol.md section 11): a good answer is never replaced by an
//! error or an empty answer; "not found" is cached for its own ttl; after the ttl the value
//! is still shown, for up to a year (`KEEP_MAX_S`), while the source cannot refresh it.

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::Mutex;

pub const SCHEMA_SQL: &str = include_str!("../../../docs/state-db/cache-0001.sql");
/// Additive table for `host.cache.*` (8 MiB total per extension). Not part of the frozen file.
const EXTRA_SQL: &str = "CREATE TABLE IF NOT EXISTS ext_private_cache (
    ext_id TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL, expires_at INTEGER,
    PRIMARY KEY (ext_id, key));
CREATE TABLE IF NOT EXISTS ext_origin (ext_id TEXT PRIMARY KEY, origin TEXT NOT NULL);";
pub const STALE_WINDOW_S: i64 = 30 * 24 * 3600;
/// How long a saved answer is kept for display while its source cannot refresh it.
pub const KEEP_MAX_S: i64 = 365 * 24 * 3600;
/// The ttl an extension (or its manifest) asks for is clamped to this range.
pub const TTL_MIN_S: i64 = 1;
pub const TTL_MAX_S: i64 = 365 * 24 * 3600;
/// Brokered HTTP answers live at most this long, whatever `ttl_s` says.
pub const HTTP_TTL_MAX_S: i64 = 30 * 24 * 3600;
/// Per extension: brokered HTTP rows and bytes (oldest go first), media bytes.
pub const HTTP_CACHE_MAX_ROWS: i64 = 500;
pub const HTTP_CACHE_MAX_BYTES: i64 = 32 * 1024 * 1024;
pub const MEDIA_EXT_MAX_BYTES: i64 = 512 * 1024 * 1024;
/// All media of all extensions together.
pub const MEDIA_TOTAL_MAX_BYTES: i64 = 2 * 1024 * 1024 * 1024;
/// Rows of `ext_cache` per extension.
/// A media file nothing refers to is deleted only after this long: a download that is being
/// stored (written, renamed, not yet recorded) must survive a housekeeping run.
pub const MEDIA_ORPHAN_GRACE_S: u64 = 600;
pub const ANSWER_MAX_ROWS: i64 = 50_000;

/// A ttl from an extension: never below one second, never above a year, never overflowing.
pub fn clamp_ttl(t: i64) -> i64 {
    t.clamp(TTL_MIN_S, TTL_MAX_S)
}
pub const PRIVATE_CACHE_LIMIT: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub enum Lookup {
    Miss,
    /// Fresh answer.
    Fresh(Value),
    /// Past its ttl but within the stale window: show it, refresh in the background.
    Stale(Value),
    /// A cached "not found", still within its ttl.
    Absent,
}

pub struct Cache {
    conn: Mutex<Connection>,
    /// per extension: how often `host.http` handed out an old saved copy (see `note_stale_http`)
    stale_http: Mutex<std::collections::HashMap<String, u64>>,
    /// per extension: (a metadata call is being watched, a stale copy was handed out during it)
    stale_watch: Mutex<std::collections::HashMap<String, (bool, bool)>>,
}

pub fn hash(parts: &[&str]) -> String {
    let mut h = Sha256::new();
    for p in parts {
        h.update((p.len() as u64).to_le_bytes());
        h.update(p.as_bytes());
    }
    crate::digest::hex(&h.finalize())
}

impl Cache {
    pub fn open(path: &Path) -> rusqlite::Result<Cache> {
        if let Some(d) = path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let conn = Connection::open(path)?;
        Self::init(conn)
    }
    pub fn open_memory() -> rusqlite::Result<Cache> {
        Self::init(Connection::open_in_memory()?)
    }
    fn init(conn: Connection) -> rusqlite::Result<Cache> {
        conn.busy_timeout(std::time::Duration::from_millis(5000))?;
        let _: String = conn.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))?;
        let has: i64 = conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE name='cache_meta'",
            [],
            |r| r.get(0),
        )?;
        if has == 0 {
            conn.execute_batch(SCHEMA_SQL)?;
        } else {
            let v: Option<String> = conn
                .query_row("SELECT value FROM cache_meta WHERE key='schema'", [], |r| {
                    r.get(0)
                })
                .optional()?;
            if v.as_deref() != Some("1") {
                migrate(&conn)?;
            }
        }
        conn.execute_batch(EXTRA_SQL)?;
        // additive columns (the frozen file is not edited): when the last refresh was tried
        let cols: Vec<String> = table_columns(&conn, "ext_cache");
        if !cols.iter().any(|c| c == "last_attempt") {
            conn.execute_batch("ALTER TABLE ext_cache ADD COLUMN last_attempt INTEGER")?;
        }
        Ok(Cache {
            conn: Mutex::new(conn),
            stale_http: Mutex::new(Default::default()),
            stale_watch: Mutex::new(Default::default()),
        })
    }

    /// The broker served a saved copy because the web was unreachable.
    pub fn note_stale_http(&self, ext: &str) {
        if let Some(w) = self.stale_watch.lock().unwrap().get_mut(ext)
            && w.0
        {
            w.1 = true;
        }
        *self
            .stale_http
            .lock()
            .unwrap()
            .entry(ext.into())
            .or_insert(0) += 1;
    }
    /// Start watching one call of `ext` (its `metadata.get`): stale copies handed out from now
    /// on are remembered for [`Cache::end_stale_watch`]. The caller keeps calls of one
    /// extension apart (one watch at a time per extension).
    pub fn begin_stale_watch(&self, ext: &str) {
        self.stale_watch
            .lock()
            .unwrap()
            .insert(ext.into(), (true, false));
    }
    /// Stop watching; true when a stale copy was handed out since `begin_stale_watch`.
    pub fn end_stale_watch(&self, ext: &str) -> bool {
        self.stale_watch
            .lock()
            .unwrap()
            .remove(ext)
            .is_some_and(|w| w.1)
    }
    pub fn stale_http_count(&self, ext: &str) -> u64 {
        self.stale_http
            .lock()
            .unwrap()
            .get(ext)
            .copied()
            .unwrap_or(0)
    }

    /// Look an answer up. `now` is unix seconds.
    pub fn get(
        &self,
        ext: &str,
        major: u32,
        method: &str,
        game: &str,
        req: &str,
        now: i64,
    ) -> Lookup {
        self.get_aged(ext, major, method, game, req, now).0
    }

    /// Like [`Cache::get`], with the time the value was fetched (what the details view shows as
    /// its age). A value past its ttl stays `Stale` for up to a year, so a source that is down
    /// (or an extension that is off) still shows what was saved.
    pub fn get_aged(
        &self,
        ext: &str,
        major: u32,
        method: &str,
        game: &str,
        req: &str,
        now: i64,
    ) -> (Lookup, Option<i64>) {
        let c = self.conn.lock().unwrap();
        let row: Option<(String, Option<String>, i64, i64)> = c
            .query_row(
                "SELECT status, payload, expires_at, fetched_at FROM ext_cache
                 WHERE ext_id=?1 AND ext_major=?2 AND method=?3 AND game_key=?4 AND request_hash=?5",
                params![ext, major, method, game, req],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .ok()
            .flatten();
        let Some((status, payload, expires, fetched)) = row else {
            return (Lookup::Miss, None);
        };
        match status.as_str() {
            "ok" => {
                let Some(v) = payload.and_then(|p| serde_json::from_str(&p).ok()) else {
                    return (Lookup::Miss, None);
                };
                if now < expires {
                    (Lookup::Fresh(v), Some(fetched))
                } else if now < fetched.saturating_add(KEEP_MAX_S) {
                    (Lookup::Stale(v), Some(fetched))
                } else {
                    (Lookup::Miss, None)
                }
            }
            "absent" if now < expires => (Lookup::Absent, Some(fetched)),
            _ => (Lookup::Miss, None),
        }
    }

    /// Store a good answer.
    #[allow(clippy::too_many_arguments)]
    pub fn put_ok(
        &self,
        ext: &str,
        major: u32,
        method: &str,
        game: &str,
        req: &str,
        value: &Value,
        ttl_s: i64,
        now: i64,
    ) {
        let ttl_s = clamp_ttl(ttl_s);
        let c = self.conn.lock().unwrap();
        let _ = c.execute(
            "INSERT INTO ext_cache (ext_id, ext_major, method, game_key, request_hash, status, payload, fetched_at, expires_at, stale_until, last_attempt)
             VALUES (?1,?2,?3,?4,?5,'ok',?6,?7,?8,?9,?7)
             ON CONFLICT(ext_id, ext_major, method, game_key, request_hash) DO UPDATE SET
               status='ok', payload=?6, fetched_at=?7, expires_at=?8, stale_until=?9, error=NULL, last_attempt=?7",
            params![ext, major, method, game, req, value.to_string(), now, now.saturating_add(ttl_s), now.saturating_add(ttl_s.max(STALE_WINDOW_S))],
        );
        // one extension cannot fill the cache: the oldest rows go first
        let _ = c.execute(
            "DELETE FROM ext_cache WHERE ext_id=?1 AND rowid IN (
               SELECT rowid FROM ext_cache WHERE ext_id=?1 ORDER BY fetched_at ASC
               LIMIT max(0, (SELECT count(*) FROM ext_cache WHERE ext_id=?1) - ?2))",
            params![ext, ANSWER_MAX_ROWS],
        );
    }

    /// Store "the source has nothing for this game". Never overwrites a good answer.
    #[allow(clippy::too_many_arguments)]
    pub fn put_absent(
        &self,
        ext: &str,
        major: u32,
        method: &str,
        game: &str,
        req: &str,
        ttl_s: i64,
        now: i64,
    ) {
        let ttl_s = ttl_s.clamp(TTL_MIN_S, HTTP_TTL_MAX_S);
        let c = self.conn.lock().unwrap();
        let _ = c.execute(
            "INSERT INTO ext_cache (ext_id, ext_major, method, game_key, request_hash, status, payload, fetched_at, expires_at, stale_until)
             VALUES (?1,?2,?3,?4,?5,'absent',NULL,?6,?7,?7)
             ON CONFLICT(ext_id, ext_major, method, game_key, request_hash) DO UPDATE SET
               status='absent', payload=NULL, fetched_at=?6, expires_at=?7, stale_until=?7
               WHERE ext_cache.status <> 'ok'",
            params![ext, major, method, game, req, now, now.saturating_add(ttl_s)],
        );
    }

    /// A refresh failed and there is no saved answer: keep a short "failed" row (never shown as
    /// a value, never replacing one) so the caller can hold the source off for `wait_s`.
    #[allow(clippy::too_many_arguments)]
    pub fn put_failed(
        &self,
        ext: &str,
        major: u32,
        method: &str,
        game: &str,
        req: &str,
        error: &str,
        wait_s: i64,
        now: i64,
    ) {
        let c = self.conn.lock().unwrap();
        let _ = c.execute(
            "INSERT INTO ext_cache (ext_id, ext_major, method, game_key, request_hash, status, payload, fetched_at, expires_at, stale_until, error, last_attempt)
             VALUES (?1,?2,?3,?4,?5,'error',NULL,?6,?7,?7,?8,?6)
             ON CONFLICT(ext_id, ext_major, method, game_key, request_hash) DO UPDATE SET
               error=?8, last_attempt=?6, expires_at=?7, stale_until=?7
               WHERE ext_cache.status <> 'ok'",
            params![ext, major, method, game, req, now, now.saturating_add(wait_s.clamp(TTL_MIN_S, HTTP_TTL_MAX_S)), error],
        );
    }

    /// Record that a refresh failed. Errors are not cached as "not found" and never replace a
    /// good answer; this only notes the error text on an existing good row.
    #[allow(clippy::too_many_arguments)]
    pub fn note_error(
        &self,
        ext: &str,
        major: u32,
        method: &str,
        game: &str,
        req: &str,
        error: &str,
        now: i64,
    ) {
        let c = self.conn.lock().unwrap();
        let _ = c.execute(
            "UPDATE ext_cache SET error=?6, last_attempt=?7 WHERE ext_id=?1 AND ext_major=?2 AND method=?3 AND game_key=?4 AND request_hash=?5",
            params![ext, major, method, game, req, error, now],
        );
    }

    /// The saved error text and the time of the last refresh try of one row.
    pub fn last_error(
        &self,
        ext: &str,
        major: u32,
        method: &str,
        game: &str,
        req: &str,
    ) -> Option<(Option<String>, Option<i64>)> {
        let c = self.conn.lock().unwrap();
        c.query_row(
            "SELECT error, last_attempt FROM ext_cache WHERE ext_id=?1 AND ext_major=?2 AND method=?3 AND game_key=?4 AND request_hash=?5",
            params![ext, major, method, game, req],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .ok()
        .flatten()
    }

    /// The saved answers of the given (built-in, local) sources for one game: "not found" rows
    /// are dropped and good rows are marked past their ttl, so they are asked again. Used when a
    /// game stops: what Lutris knows about it has just changed. Other extensions are left alone
    /// (their sources are on the web and do not change when a game ends).
    pub fn refresh_game(&self, game: &str, sources: &[&str], now: i64) {
        let c = self.conn.lock().unwrap();
        for src in sources {
            let _ = c.execute(
                "DELETE FROM ext_cache WHERE game_key=?1 AND ext_id=?2 AND status<>'ok'",
                params![game, src],
            );
            let _ = c.execute(
                "UPDATE ext_cache SET expires_at=MIN(expires_at, ?3), error=NULL WHERE game_key=?1 AND ext_id=?2 AND status='ok'",
                params![game, src, now],
            );
        }
    }

    /// Mark the saved answers of one extension as past their ttl (a setting changed): they are
    /// asked again, but stay available as the old value if that fails. "Not found" rows go.
    pub fn expire_answers(&self, ext: &str, now: i64) {
        let c = self.conn.lock().unwrap();
        let _ = c.execute(
            "DELETE FROM ext_cache WHERE ext_id=?1 AND status<>'ok'",
            [ext],
        );
        let _ = c.execute(
            "UPDATE ext_cache SET expires_at=MIN(expires_at, ?2), error=NULL WHERE ext_id=?1",
            params![ext, now],
        );
    }

    /// Mark one row stale (keep its old payload and expiry) after it was built from an old copy.
    pub fn expire_row(&self, ext: &str, major: u32, method: &str, game: &str, req: &str, now: i64) {
        let c = self.conn.lock().unwrap();
        let _ = c.execute(
            "UPDATE ext_cache SET expires_at=MIN(expires_at, ?6) WHERE ext_id=?1 AND ext_major=?2 AND method=?3 AND game_key=?4 AND request_hash=?5",
            params![ext, major, method, game, req, now],
        );
    }

    /// Drop the saved answers (not brokered HTTP) of one extension, e.g. after its settings changed.
    pub fn forget_answers(&self, ext: &str) {
        let c = self.conn.lock().unwrap();
        let _ = c.execute("DELETE FROM ext_cache WHERE ext_id=?1", [ext]);
    }

    /// The answers of a source are shown on, but asked for again at the next look: another version of it reads them now.
    pub fn answers_are_old(&self, ext: &str) {
        let c = self.conn.lock().unwrap();
        let _ = c.execute("UPDATE ext_cache SET expires_at=0 WHERE ext_id=?1", [ext]);
    }

    /// Record where the extension with this id comes from (`bundled`, `user`, `dev`). When it
    /// differs from the last recorded origin, everything saved for the id (answers, brokered
    /// HTTP, private cache, media references) is dropped: a user folder that takes over a
    /// shipped id must not leave answers that the shipped extension shows later, and the other
    /// way round. The first record keeps what is there. Returns true when data was dropped.
    pub fn bind_origin(&self, ext: &str, origin: &str) -> bool {
        let c = self.conn.lock().unwrap();
        let old: Option<String> = c
            .query_row(
                "SELECT origin FROM ext_origin WHERE ext_id=?1",
                [ext],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten();
        match old.as_deref() {
            Some(o) if o == origin => return false,
            Some(_) => {
                for sql in [
                    "DELETE FROM ext_cache WHERE ext_id=?1",
                    "DELETE FROM http_cache WHERE ext_id=?1",
                    "DELETE FROM ext_private_cache WHERE ext_id=?1",
                    "DELETE FROM media_ref WHERE source=?1",
                ] {
                    let _ = c.execute(sql, [ext]);
                }
            }
            None => {}
        }
        let _ = c.execute(
            "INSERT INTO ext_origin (ext_id, origin) VALUES (?1, ?2)
             ON CONFLICT(ext_id) DO UPDATE SET origin=excluded.origin",
            params![ext, origin],
        );
        old.is_some()
    }

    pub fn forget_extension(&self, ext: &str) {
        let c = self.conn.lock().unwrap();
        let _ = c.execute("DELETE FROM ext_cache WHERE ext_id=?1", [ext]);
        let _ = c.execute("DELETE FROM http_cache WHERE ext_id=?1", [ext]);
        let _ = c.execute("DELETE FROM ext_private_cache WHERE ext_id=?1", [ext]);
        // the files of the media references are removed by the next `prune_media`
        let _ = c.execute("DELETE FROM media_ref WHERE source=?1", [ext]);
        let _ = c.execute("DELETE FROM ext_origin WHERE ext_id=?1", [ext]);
    }

    /// Housekeeping, at start and about once a day: expired "not found" rows, answers kept
    /// longer than a year, brokered HTTP past its keep time. Good answers that are only old
    /// stay (a source that is down must not make them vanish).
    pub fn prune(&self, now: i64) {
        let c = self.conn.lock().unwrap();
        let _ = c.execute(
            "DELETE FROM ext_cache WHERE (status<>'ok' AND expires_at < ?1) OR fetched_at < ?1 - ?2",
            params![now, KEEP_MAX_S],
        );
        let _ = c.execute(
            "DELETE FROM http_cache WHERE expires_at + ?2 < ?1",
            params![now, STALE_WINDOW_S],
        );
        let _ = c.execute(
            "DELETE FROM ext_private_cache WHERE expires_at IS NOT NULL AND expires_at < ?1",
            [now],
        );
    }

    /// Delete media past the size caps (least recently used first), rows without a file, and
    /// files without a row. `dir` is the media folder. Returns the number of files removed.
    ///
    /// The rows are read first (one short hold), then the folder is listed once with no lock
    /// held, and the lock is taken only for short statements afterwards: a run over thousands
    /// of files never makes `get` and the others wait. The order matters: a file stored while
    /// the prune runs has its row written after the file, so a row that was read always has
    /// its file in the listing. (The other order dropped the row of a fresh file.)
    pub fn prune_media(&self, dir: &Path, total_max: i64) -> usize {
        self.prune_media_keeping(dir, total_max, None)
    }

    /// Bytes of all saved media files.
    pub fn media_total_bytes(&self) -> i64 {
        let c = self.conn.lock().unwrap();
        c.query_row("SELECT COALESCE(SUM(bytes),0) FROM media_cache", [], |r| {
            r.get(0)
        })
        .unwrap_or(0)
    }

    /// [`Cache::prune_media`] that never removes the file `keep` (the one just stored).
    pub fn prune_media_keeping(&self, dir: &Path, total_max: i64, keep: Option<&str>) -> usize {
        self.prune_media_keeping_with(dir, total_max, keep, &mut || {})
    }

    /// [`Cache::prune_media_keeping`] that calls `between` after the rows are read and before
    /// the folder is listed: where a store from another thread can land (tests).
    #[doc(hidden)]
    pub fn prune_media_keeping_with(
        &self,
        dir: &Path,
        total_max: i64,
        keep: Option<&str>,
        between: &mut dyn FnMut(),
    ) -> usize {
        let mut removed = 0;
        // the rows, read in one short hold, oldest use first
        let rows: Vec<(String, i64)> = {
            let c = self.conn.lock().unwrap();
            c.prepare("SELECT sha256, bytes FROM media_cache ORDER BY last_used ASC")
                .and_then(|mut st| {
                    st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                        .collect::<rusqlite::Result<_>>()
                })
                .unwrap_or_default()
        };
        between();
        // one listing: stem -> path, and every file with its age
        let mut files: std::collections::HashMap<String, std::path::PathBuf> = Default::default();
        let mut all: Vec<(String, std::path::PathBuf, bool)> = vec![];
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let path = e.path();
                if !path.is_file() {
                    continue;
                }
                let young = e
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_none_or(|age| age.as_secs() < MEDIA_ORPHAN_GRACE_S);
                let stem = if name.starts_with('.') {
                    String::new()
                } else {
                    path.file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_string()
                };
                if !stem.is_empty() {
                    files.insert(stem.clone(), path.clone());
                }
                all.push((stem, path, young));
            }
        }
        let known: std::collections::HashSet<&str> =
            rows.iter().map(|(sha, _)| sha.as_str()).collect();
        // rows whose file is gone, then rows over the cap
        let mut drop_rows: Vec<&str> = vec![];
        let mut total: i64 = 0;
        for (sha, bytes) in &rows {
            if files.contains_key(sha) {
                total += bytes;
            } else {
                drop_rows.push(sha);
            }
        }
        let mut victims: Vec<&std::path::PathBuf> = vec![];
        if total > total_max {
            for (sha, bytes) in &rows {
                if total <= total_max {
                    break;
                }
                if keep == Some(sha.as_str()) {
                    continue;
                }
                if let Some(f) = files.get(sha) {
                    victims.push(f);
                    drop_rows.push(sha);
                    total -= bytes;
                }
            }
        }
        // the database part, a few statements per hold
        for chunk in drop_rows.chunks(200) {
            let c = self.conn.lock().unwrap();
            for sha in chunk {
                let _ = c.execute("DELETE FROM media_ref WHERE sha256=?1", [sha]);
                let _ = c.execute("DELETE FROM media_cache WHERE sha256=?1", [sha]);
            }
        }
        for f in victims {
            if std::fs::remove_file(f).is_ok() {
                removed += 1;
            }
        }
        // files nothing refers to (a download that was never recorded, a leftover .tmp), once
        // they are older than the grace period (a store in progress is not an orphan)
        for (stem, path, young) in &all {
            if !known.contains(stem.as_str()) && !young && std::fs::remove_file(path).is_ok() {
                removed += 1;
            }
        }
        removed
    }

    /// Bytes of media that one extension's references point at.
    pub fn media_bytes_of(&self, ext: &str) -> i64 {
        let c = self.conn.lock().unwrap();
        c.query_row(
            "SELECT COALESCE(SUM(bytes),0) FROM media_cache WHERE sha256 IN (SELECT sha256 FROM media_ref WHERE source=?1 AND sha256 IS NOT NULL)",
            [ext],
            |r| r.get(0),
        )
        .unwrap_or(0)
    }

    /// Keep one extension's media under `max` bytes: its references go oldest-used first and
    /// their files are deleted unless another extension still uses them.
    pub fn evict_media_of(&self, ext: &str, dir: &Path, max: i64, keep_sha: Option<&str>) -> usize {
        let mut removed = 0;
        loop {
            if self.media_bytes_of(ext) <= max {
                return removed;
            }
            let c = self.conn.lock().unwrap();
            let victim: Option<(String, i64)> = c
                .query_row(
                    "SELECT m.sha256, m.bytes FROM media_cache m WHERE m.sha256 IN (SELECT sha256 FROM media_ref WHERE source=?1 AND sha256 IS NOT NULL) AND (?2 IS NULL OR m.sha256<>?2) ORDER BY m.last_used ASC LIMIT 1",
                    params![ext, keep_sha],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .ok()
                .flatten();
            let Some((sha, _)) = victim else {
                return removed;
            };
            let _ = c.execute(
                "DELETE FROM media_ref WHERE sha256=?1 AND source=?2",
                params![sha, ext],
            );
            let still: i64 = c
                .query_row(
                    "SELECT count(*) FROM media_ref WHERE sha256=?1",
                    [&sha],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            if still == 0 {
                let _ = c.execute("DELETE FROM media_cache WHERE sha256=?1", [&sha]);
                drop(c);
                if let Some(f) = find_file(dir, &sha) {
                    let _ = std::fs::remove_file(f);
                    removed += 1;
                }
            }
        }
    }

    /// When a media file was last shown (unix seconds); `None` for an unknown hash.
    pub fn media_last_used(&self, sha: &str) -> Option<i64> {
        let c = self.conn.lock().unwrap();
        c.query_row(
            "SELECT last_used FROM media_cache WHERE sha256=?1",
            [sha],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten()
    }

    /// Number of saved answers (`ext_cache` rows) of one extension.
    pub fn answer_rows(&self, ext: &str) -> i64 {
        let c = self.conn.lock().unwrap();
        c.query_row(
            "SELECT count(*) FROM ext_cache WHERE ext_id=?1",
            [ext],
            |r| r.get(0),
        )
        .unwrap_or(0)
    }

    /// Mark several files as used now, in one hold of the lock.
    pub fn media_touch_many(&self, shas: &[&str], now: i64) {
        let c = self.conn.lock().unwrap();
        for sha in shas {
            let _ = c.execute(
                "UPDATE media_cache SET last_used=?2 WHERE sha256=?1",
                params![sha, now],
            );
        }
    }

    pub fn media_touch(&self, sha: &str, now: i64) {
        let c = self.conn.lock().unwrap();
        let _ = c.execute(
            "UPDATE media_cache SET last_used=?2 WHERE sha256=?1",
            params![sha, now],
        );
    }

    // ---- brokered HTTP ----------------------------------------------------------------
    pub fn http_get(&self, ext: &str, url_hash: &str) -> Option<HttpEntry> {
        let c = self.conn.lock().unwrap();
        c.query_row(
            "SELECT status, headers, body, fetched_at, expires_at FROM http_cache WHERE ext_id=?1 AND url_hash=?2",
            [ext, url_hash],
            |r| {
                Ok(HttpEntry {
                    status: r.get::<_, i64>(0)? as u16,
                    headers: r.get(1)?,
                    body: r.get::<_, Option<Vec<u8>>>(2)?.unwrap_or_default(),
                    fetched_at: r.get(3)?,
                    expires_at: r.get(4)?,
                })
            },
        )
        .optional()
        .ok()
        .flatten()
    }

    /// Store a response. Only a 2xx with a non-empty body is stored, so a good copy is never
    /// replaced by an error, an empty body or a 4xx.
    pub fn http_put(&self, ext: &str, url_hash: &str, e: &HttpEntry) -> bool {
        if !(200..300).contains(&e.status) || e.body.is_empty() {
            return false;
        }
        if e.body.len() as i64 > HTTP_CACHE_MAX_BYTES / 4 {
            return false; // one answer may not take a quarter of the budget
        }
        let c = self.conn.lock().unwrap();
        let ok = c
            .execute(
                "INSERT INTO http_cache (ext_id, url_hash, status, headers, body, fetched_at, expires_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7)
                 ON CONFLICT(ext_id, url_hash) DO UPDATE SET status=?3, headers=?4, body=?5, fetched_at=?6, expires_at=?7",
                params![ext, url_hash, e.status as i64, e.headers, e.body, e.fetched_at, e.expires_at],
            )
            .is_ok();
        // rows and bytes per extension: oldest first
        let _ = c.execute(
            "DELETE FROM http_cache WHERE ext_id=?1 AND url_hash IN (
               SELECT url_hash FROM http_cache WHERE ext_id=?1 ORDER BY fetched_at ASC
               LIMIT max(0, (SELECT count(*) FROM http_cache WHERE ext_id=?1) - ?2))",
            params![ext, HTTP_CACHE_MAX_ROWS],
        );
        loop {
            let total: i64 = c
                .query_row(
                    "SELECT COALESCE(SUM(length(body)+length(headers)),0) FROM http_cache WHERE ext_id=?1",
                    [ext],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            if total <= HTTP_CACHE_MAX_BYTES {
                break;
            }
            let n = c
                .execute(
                    "DELETE FROM http_cache WHERE ext_id=?1 AND url_hash=(SELECT url_hash FROM http_cache WHERE ext_id=?1 ORDER BY fetched_at ASC, url_hash LIMIT 1)",
                    [ext],
                )
                .unwrap_or(0);
            if n == 0 {
                break;
            }
        }
        ok
    }

    pub fn http_rows(&self, ext: &str) -> i64 {
        let c = self.conn.lock().unwrap();
        c.query_row(
            "SELECT count(*) FROM http_cache WHERE ext_id=?1",
            [ext],
            |r| r.get(0),
        )
        .unwrap_or(0)
    }

    // ---- host.cache.* ---------------------------------------------------------------------
    pub fn private_get(&self, ext: &str, key: &str, now: i64) -> Option<String> {
        let c = self.conn.lock().unwrap();
        c.query_row(
            "SELECT value FROM ext_private_cache WHERE ext_id=?1 AND key=?2 AND (expires_at IS NULL OR expires_at > ?3)",
            params![ext, key, now],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten()
    }
    pub fn private_set(
        &self,
        ext: &str,
        key: &str,
        value: &str,
        ttl_s: Option<i64>,
        now: i64,
    ) -> Result<(), String> {
        let c = self.conn.lock().unwrap();
        let _ = c.execute("DELETE FROM ext_private_cache WHERE ext_id=?1 AND expires_at IS NOT NULL AND expires_at <= ?2", params![ext, now]);
        let other: i64 = c
            .query_row(
                "SELECT COALESCE(SUM(length(key)+length(value)),0) FROM ext_private_cache WHERE ext_id=?1 AND key<>?2",
                [ext, key],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if other as usize + key.len() + value.len() > PRIVATE_CACHE_LIMIT {
            return Err("host.cache is limited to 8 MiB per extension".into());
        }
        c.execute(
            "INSERT INTO ext_private_cache (ext_id, key, value, expires_at) VALUES (?1,?2,?3,?4)
             ON CONFLICT(ext_id, key) DO UPDATE SET value=?3, expires_at=?4",
            params![
                ext,
                key,
                value,
                ttl_s.map(|t| now.saturating_add(clamp_ttl(t)))
            ],
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
    }
    pub fn private_delete(&self, ext: &str, key: &str) {
        let c = self.conn.lock().unwrap();
        let _ = c.execute(
            "DELETE FROM ext_private_cache WHERE ext_id=?1 AND key=?2",
            [ext, key],
        );
    }

    // ---- media ----------------------------------------------------------------------------
    pub fn media_put(
        &self,
        sha: &str,
        mime: &str,
        bytes: i64,
        w: Option<u32>,
        h: Option<u32>,
        now: i64,
    ) {
        let c = self.conn.lock().unwrap();
        let _ = c.execute(
            "INSERT INTO media_cache (sha256, mime, bytes, width, height, last_used) VALUES (?1,?2,?3,?4,?5,?6)
             ON CONFLICT(sha256) DO UPDATE SET last_used=?6",
            params![sha, mime, bytes, w, h, now],
        );
    }
    #[allow(clippy::too_many_arguments)]
    pub fn media_ref_put(
        &self,
        game: &str,
        role: &str,
        ordinal: i64,
        source: &str,
        url: &str,
        sha: Option<&str>,
        status: &str,
        now: i64,
    ) {
        let c = self.conn.lock().unwrap();
        let _ = c.execute(
            "INSERT INTO media_ref (game_key, role, ordinal, source, url, sha256, status, fetched_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8)
             ON CONFLICT(game_key, role, ordinal, source) DO UPDATE SET
               url=CASE WHEN ?7='ok' OR media_ref.status<>'ok' THEN ?5 ELSE media_ref.url END,
               sha256=CASE WHEN ?7='ok' THEN ?6 ELSE COALESCE(media_ref.sha256, ?6) END,
               status=CASE WHEN ?7='ok' OR media_ref.status<>'ok' THEN ?7 ELSE media_ref.status END, fetched_at=?8",
            params![game, role, ordinal, source, url, sha, status, now],
        );
    }
    pub fn media_refs(&self, game: &str) -> Vec<(String, i64, String, Option<String>, String)> {
        let c = self.conn.lock().unwrap();
        let mut st = match c.prepare("SELECT role, ordinal, source, sha256, status FROM media_ref WHERE game_key=?1 ORDER BY role, ordinal") {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        st.query_map([game], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .map(|i| i.flatten().collect())
        .unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HttpEntry {
    pub status: u16,
    /// JSON object text
    pub headers: String,
    pub body: Vec<u8>,
    pub fetched_at: i64,
    pub expires_at: i64,
}

fn table_columns(conn: &Connection, table: &str) -> Vec<String> {
    conn.prepare(&format!("PRAGMA table_info({table})"))
        .and_then(|mut st| {
            st.query_map([], |r| r.get::<_, String>(1))?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
        .unwrap_or_default()
}

/// The extensions `media::store` gives its files.
const MEDIA_EXTS: [&str; 8] = ["png", "jpg", "jpeg", "webp", "gif", "avif", "mp4", "webm"];

/// The file of a media hash: tried by its possible names first, and a listing of the folder
/// only when none of those exists.
pub fn find_file(dir: &Path, sha: &str) -> Option<std::path::PathBuf> {
    for e in MEDIA_EXTS {
        let p = dir.join(format!("{sha}.{e}"));
        if p.is_file() {
            return Some(p);
        }
    }
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.file_stem().and_then(|s| s.to_str()) == Some(sha))
}

/// The schema number is not the one this build knows. A newer file is left alone by nothing
/// but the app that wrote it, so here: rebuild the tables in the current layout and copy over
/// every row whose columns still exist (answers, brokered HTTP, media records), instead of
/// dropping the cache.
fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    let tables = ["ext_cache", "http_cache", "media_cache", "media_ref"];
    for t in tables {
        let has: i64 = conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1",
            [t],
            |r| r.get(0),
        )?;
        if has > 0 {
            conn.execute_batch(&format!("ALTER TABLE {t} RENAME TO {t}_old"))?;
        }
    }
    conn.execute_batch("DROP TABLE IF EXISTS cache_meta; DROP INDEX IF EXISTS ext_cache_expiry;")?;
    conn.execute_batch(SCHEMA_SQL)?;
    for t in tables {
        let old = table_columns(conn, &format!("{t}_old"));
        if old.is_empty() {
            continue;
        }
        let new = table_columns(conn, t);
        let common: Vec<&String> = new.iter().filter(|c| old.contains(c)).collect();
        if !common.is_empty() {
            let cols = common
                .iter()
                .map(|c| c.as_str())
                .collect::<Vec<_>>()
                .join(",");
            // rows that do not fit the new constraints are simply left behind
            let _ = conn.execute_batch(&format!(
                "INSERT OR IGNORE INTO {t} ({cols}) SELECT {cols} FROM {t}_old"
            ));
        }
        conn.execute_batch(&format!("DROP TABLE {t}_old"))?;
    }
    Ok(())
}
