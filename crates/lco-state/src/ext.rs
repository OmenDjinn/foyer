//! Extension host state that must survive restarts (migration 0003): enable state, consent,
//! the reliable event queue, private kv, library records.

use crate::{Error, Result, StateDb};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

/// Per extension: the private `host.state` store is limited to this many bytes in total.
pub const EXT_KV_LIMIT: usize = 64 * 1024;
/// A `host.state` key is at most this many bytes, and an extension holds at most this many keys.
pub const EXT_KV_KEY_MAX: usize = 256;
pub const EXT_KV_KEYS_MAX: usize = 256;
/// Reliable events: at most this many pending per extension, each at most this old.
pub const QUEUE_MAX: i64 = 50;
pub const QUEUE_MAX_AGE_S: i64 = 7 * 24 * 3600;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ExtState {
    pub ext_id: String,
    pub enabled: bool,
    pub disabled_reason: String,
    pub failures: i64,
    pub last_failure_at: Option<i64>,
    pub last_error: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueuedEvent {
    pub id: i64,
    pub ext_id: String,
    pub event: String,
    pub payload: String,
    pub created_at: i64,
    pub attempts: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LibraryRecord {
    pub source: String,
    pub external_id: String,
    pub game_key: Option<String>,
    pub record: String,
    pub fetched_at: i64,
    pub missing_scans: i64,
}

impl StateDb {
    pub fn ext_state(&self, ext_id: &str) -> Result<ExtState> {
        Ok(self
            .conn
            .query_row(
                "SELECT ext_id, enabled, disabled_reason, failures, last_failure_at, last_error FROM ext_state WHERE ext_id=?1",
                [ext_id],
                |r| {
                    Ok(ExtState {
                        ext_id: r.get(0)?,
                        enabled: r.get::<_, i64>(1)? != 0,
                        disabled_reason: r.get(2)?,
                        failures: r.get(3)?,
                        last_failure_at: r.get(4)?,
                        last_error: r.get(5)?,
                    })
                },
            )
            .optional()?
            .unwrap_or(ExtState { ext_id: ext_id.into(), disabled_reason: "consent".into(), ..Default::default() }))
    }

    pub fn ext_set_enabled(&self, ext_id: &str, enabled: bool, reason: &str) -> Result<()> {
        self.writable()?;
        self.conn.execute(
            "INSERT INTO ext_state (ext_id, enabled, disabled_reason, failures) VALUES (?1,?2,?3,0)
             ON CONFLICT(ext_id) DO UPDATE SET enabled=?2, disabled_reason=?3,
               failures=CASE WHEN ?2=1 THEN 0 ELSE failures END",
            params![ext_id, enabled as i64, if enabled { "" } else { reason }],
        )?;
        Ok(())
    }

    /// Record a failure; returns the consecutive count after this one.
    pub fn ext_record_failure(&self, ext_id: &str, now: i64, error: &str) -> Result<i64> {
        self.writable()?;
        self.conn.execute(
            "INSERT INTO ext_state (ext_id, enabled, disabled_reason, failures, last_failure_at, last_error)
             VALUES (?1,0,'consent',1,?2,?3)
             ON CONFLICT(ext_id) DO UPDATE SET failures=failures+1, last_failure_at=?2, last_error=?3",
            params![ext_id, now, error],
        )?;
        Ok(self.conn.query_row(
            "SELECT failures FROM ext_state WHERE ext_id=?1",
            [ext_id],
            |r| r.get(0),
        )?)
    }

    pub fn ext_reset_failures(&self, ext_id: &str) -> Result<()> {
        self.writable()?;
        self.conn
            .execute("UPDATE ext_state SET failures=0 WHERE ext_id=?1", [ext_id])?;
        Ok(())
    }

    /// Remove everything stored for an extension: its state row, private kv, queued events and
    /// the library records it supplied (`source` = the extension id). Consent is separate
    /// ([`Self::consent_revoke`]); game identities stay (they belong to the library).
    pub fn ext_forget(&self, ext_id: &str) -> Result<()> {
        self.writable()?;
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        for sql in [
            "DELETE FROM ext_state WHERE ext_id=?1",
            "DELETE FROM ext_kv WHERE ext_id=?1",
            "DELETE FROM ext_event_queue WHERE ext_id=?1",
            "DELETE FROM library_record WHERE source=?1",
        ] {
            tx.execute(sql, [ext_id])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Forget everything the host keeps for one extension, in one transaction: state row,
    /// private kv, queued events, consent and the library records of `library_source` (when the
    /// extension was a library source and `keep_library` is false).
    pub fn ext_forget_all(
        &self,
        ext_id: &str,
        library_source: Option<&str>,
        keep_library: bool,
    ) -> Result<()> {
        self.writable()?;
        let tx = self.conn.unchecked_transaction()?;
        for t in ["ext_state", "ext_kv", "ext_event_queue", "ext_consent"] {
            tx.execute(&format!("DELETE FROM {t} WHERE ext_id=?1"), [ext_id])?;
        }
        if let (Some(src), false) = (library_source, keep_library) {
            tx.execute("DELETE FROM library_record WHERE source=?1", [src])?;
        }
        tx.commit()?;
        Ok(())
    }

    // ---- consent --------------------------------------------------------------------------
    pub fn consent_grant(
        &self,
        ext_id: &str,
        version: &str,
        perms_hash: &str,
        now: i64,
    ) -> Result<()> {
        self.writable()?;
        self.conn.execute(
            "INSERT INTO ext_consent (ext_id, version, perms_hash, granted_at) VALUES (?1,?2,?3,?4)
             ON CONFLICT(ext_id) DO UPDATE SET version=?2, perms_hash=?3, granted_at=?4",
            params![ext_id, version, perms_hash, now],
        )?;
        Ok(())
    }
    pub fn consent_hash(&self, ext_id: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT perms_hash FROM ext_consent WHERE ext_id=?1",
                [ext_id],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn consent_revoke(&self, ext_id: &str) -> Result<()> {
        self.writable()?;
        self.conn
            .execute("DELETE FROM ext_consent WHERE ext_id=?1", [ext_id])?;
        Ok(())
    }

    // ---- reliable events ------------------------------------------------------------------
    /// Queue an event for an extension. Keeps at most [`QUEUE_MAX`] undelivered per extension
    /// (the oldest are dropped).
    pub fn queue_event(&self, ext_id: &str, event: &str, payload: &str, now: i64) -> Result<i64> {
        self.writable()?;
        self.conn.execute(
            "INSERT INTO ext_event_queue (ext_id, event, payload, created_at) VALUES (?1,?2,?3,?4)",
            params![ext_id, event, payload, now],
        )?;
        let id = self.conn.last_insert_rowid();
        self.conn.execute(
            "DELETE FROM ext_event_queue WHERE ext_id=?1 AND delivered_at IS NULL AND id NOT IN
             (SELECT id FROM ext_event_queue WHERE ext_id=?1 AND delivered_at IS NULL ORDER BY id DESC LIMIT ?2)",
            params![ext_id, QUEUE_MAX],
        )?;
        Ok(id)
    }
    /// Undelivered, unexpired events in order.
    pub fn pending_events(&self, ext_id: &str, now: i64) -> Result<Vec<QueuedEvent>> {
        let mut st = self.conn.prepare(
            "SELECT id, ext_id, event, payload, created_at, attempts FROM ext_event_queue
             WHERE ext_id=?1 AND delivered_at IS NULL AND created_at >= ?2 ORDER BY id",
        )?;
        Ok(st
            .query_map(params![ext_id, now - QUEUE_MAX_AGE_S], |r| {
                Ok(QueuedEvent {
                    id: r.get(0)?,
                    ext_id: r.get(1)?,
                    event: r.get(2)?,
                    payload: r.get(3)?,
                    created_at: r.get(4)?,
                    attempts: r.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn event_attempt(&self, id: i64, now: i64) -> Result<()> {
        self.writable()?;
        self.conn.execute(
            "UPDATE ext_event_queue SET attempts=attempts+1, last_attempt=?2 WHERE id=?1",
            params![id, now],
        )?;
        Ok(())
    }
    pub fn event_ack(&self, id: i64, now: i64) -> Result<()> {
        self.writable()?;
        self.conn.execute(
            "UPDATE ext_event_queue SET delivered_at=?2 WHERE id=?1",
            params![id, now],
        )?;
        Ok(())
    }
    /// Delete delivered events older than a day and undelivered ones older than the maximum age.
    pub fn prune_events(&self, now: i64) -> Result<usize> {
        self.writable()?;
        Ok(self.conn.execute(
            "DELETE FROM ext_event_queue WHERE (delivered_at IS NOT NULL AND delivered_at < ?1) OR created_at < ?2",
            params![now - 86_400, now - QUEUE_MAX_AGE_S],
        )?)
    }

    /// Housekeeping that must run at start and about once a day: [`Self::prune_events`] and the rolling [`StateDb::daily_backup`]. The
    /// time of the last run is kept in `kv` (`housekeeping_at`), so calling this on every library
    /// load is cheap. Returns the number of rows deleted when it ran, `None` when it was not due.
    pub fn housekeeping(&self, now: i64) -> Result<Option<usize>> {
        self.writable()?;
        let last: Option<i64> = self.kv_get("housekeeping_at")?.and_then(|v| v.parse().ok());
        if matches!(last, Some(t) if now - t < 86_400 && now >= t) {
            return Ok(None);
        }
        let n = self.prune_events(now)?;
        // a damaged backup step must not stop the rest
        if let Err(e) = self.daily_backup(now) {
            tracing::warn!("state.db daily backup failed: {e}");
        }
        self.kv_set("housekeeping_at", &now.to_string())?;
        Ok(Some(n))
    }

    // ---- host.state (private kv, 64 KiB per extension) --------------------------------------
    pub fn ext_kv_get(&self, ext_id: &str, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT value FROM ext_kv WHERE ext_id=?1 AND key=?2",
                [ext_id, key],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn ext_kv_set(&self, ext_id: &str, key: &str, value: &str) -> Result<()> {
        self.writable()?;
        if key.is_empty() || key.contains('\0') {
            return Err(Error::Invalid(
                "host.state keys must not be empty or contain NUL".into(),
            ));
        }
        if key.len() > EXT_KV_KEY_MAX {
            return Err(Error::Limit(format!(
                "host.state keys are limited to {EXT_KV_KEY_MAX} bytes"
            )));
        }
        // The size check and the insert run in one write transaction, so two writers cannot
        // both pass the check. Sizes are counted in bytes (a CAST to BLOB), not characters.
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        let (other, keys): (i64, i64) = tx.query_row(
            "SELECT COALESCE(SUM(length(CAST(key AS BLOB))+length(CAST(value AS BLOB))),0), COUNT(*)
             FROM ext_kv WHERE ext_id=?1 AND key<>?2",
            [ext_id, key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if other as usize + key.len() + value.len() > EXT_KV_LIMIT {
            return Err(Error::Limit(format!(
                "host.state is limited to {EXT_KV_LIMIT} bytes per extension"
            )));
        }
        if keys as usize >= EXT_KV_KEYS_MAX {
            return Err(Error::Limit(format!(
                "host.state is limited to {EXT_KV_KEYS_MAX} keys per extension"
            )));
        }
        tx.execute(
            "INSERT INTO ext_kv (ext_id, key, value) VALUES (?1,?2,?3) ON CONFLICT(ext_id, key) DO UPDATE SET value=?3",
            [ext_id, key, value],
        )?;
        tx.commit()?;
        Ok(())
    }

    // ---- library records ----------------------------------------------------------------------
    pub fn upsert_library_record(
        &self,
        source: &str,
        external_id: &str,
        game_key: Option<&str>,
        record: &str,
        now: i64,
    ) -> Result<()> {
        self.writable()?;
        self.conn.execute(
            "INSERT INTO library_record (source, external_id, game_key, record, fetched_at, missing_scans)
             VALUES (?1,?2,?3,?4,?5,0)
             ON CONFLICT(source, external_id) DO UPDATE SET game_key=?3, record=?4, fetched_at=?5, missing_scans=0",
            params![source, external_id, game_key, record, now],
        )?;
        Ok(())
    }
    /// Upsert many records of one source in a single transaction (one fsync, not one per row).
    /// `rows` are `(external_id, game_key, record json)`.
    pub fn upsert_library_records(
        &self,
        source: &str,
        rows: &[(String, Option<String>, String)],
        now: i64,
    ) -> Result<()> {
        self.writable()?;
        let tx = self.conn.unchecked_transaction()?;
        {
            let mut st = tx.prepare(
                "INSERT INTO library_record (source, external_id, game_key, record, fetched_at, missing_scans)
                 VALUES (?1,?2,?3,?4,?5,0)
                 ON CONFLICT(source, external_id) DO UPDATE SET game_key=?3, record=?4, fetched_at=?5, missing_scans=0",
            )?;
            for (id, key, rec) in rows {
                st.execute(params![source, id, key, rec, now])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
    pub fn library_record_count(&self, source: &str) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT count(*) FROM library_record WHERE source=?1",
            [source],
            |r| r.get(0),
        )?)
    }
    /// Keep at most `max_rows` records of a source: the ones missing longest go first.
    pub fn library_records_trim(&self, source: &str, max_rows: i64) -> Result<usize> {
        self.writable()?;
        Ok(self.conn.execute(
            "DELETE FROM library_record WHERE source=?1 AND external_id IN (
               SELECT external_id FROM library_record WHERE source=?1
               ORDER BY missing_scans DESC, fetched_at ASC
               LIMIT max(0, (SELECT count(*) FROM library_record WHERE source=?1) - ?2))",
            params![source, max_rows],
        )?)
    }
    /// After a COMPLETE scan: bump `missing_scans` of every record of `source` not in `seen`.
    /// Records are never deleted automatically.
    pub fn library_records_scan_done(&self, source: &str, seen: &[String]) -> Result<()> {
        self.writable()?;
        let tx = self.conn.unchecked_transaction()?;
        // one statement for all the missing ones, not one per record
        tx.execute_batch(
            "CREATE TEMP TABLE IF NOT EXISTS scan_seen (id TEXT PRIMARY KEY) WITHOUT ROWID;
             DELETE FROM scan_seen;",
        )?;
        {
            let mut ins = tx.prepare("INSERT OR IGNORE INTO scan_seen (id) VALUES (?1)")?;
            for id in seen {
                ins.execute([id])?;
            }
        }
        tx.execute(
            "UPDATE library_record SET missing_scans=missing_scans+1
             WHERE source=?1 AND external_id NOT IN (SELECT id FROM scan_seen)",
            [source],
        )?;
        tx.execute_batch("DELETE FROM scan_seen;")?;
        tx.commit()?;
        Ok(())
    }
    pub fn library_records(&self, source: &str) -> Result<Vec<LibraryRecord>> {
        let mut st = self.conn.prepare(
            "SELECT source, external_id, game_key, record, fetched_at, missing_scans FROM library_record
             WHERE source=?1 ORDER BY external_id",
        )?;
        Ok(st
            .query_map([source], |r| {
                Ok(LibraryRecord {
                    source: r.get(0)?,
                    external_id: r.get(1)?,
                    game_key: r.get(2)?,
                    record: r.get(3)?,
                    fetched_at: r.get(4)?,
                    missing_scans: r.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }
}
