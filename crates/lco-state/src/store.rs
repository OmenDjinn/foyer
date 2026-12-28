//! The console's own per-game state: kv values, a game's status, rating and notes, merged fields and
//! overrides, sessions and the Lutris playtime baseline, manual playlist items. The organizing stores
//! of phase 4 (tags, statuses, custom fields, presets, smart playlists, badges) are in
//! [`crate::organize`]; their types are re-exported here.

pub use crate::organize::{
    BadgeDef, CustomValue, FieldUndo, OptionsUndo, Playlist, PlaylistUndo, Preset, PresetUndo,
    Status, StatusUndo, Tag, TagUndo,
};
use crate::{Error, Result, StateDb};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

/// One row of `field_value`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldRow {
    pub field: String,
    pub source: String,
    pub v_text: Option<String>,
    pub v_num: Option<f64>,
    pub display: Option<String>,
    pub override_: bool,
    pub fetched_at: i64,
    pub as_of: Option<i64>,
    pub confidence: Option<f64>,
}

/// One row of `properties_edit` (phase 4 spec 4.4 step 9, 0005): the console writes it from the
/// helper's reply (a save, a restore, a journal reconcile) and marks it `overwritten` (D55).
#[derive(Debug, Clone, PartialEq)]
pub struct PropertiesEdit {
    pub game_key: String,
    pub configpath: String,
    pub at: i64,
    pub helper_version: String,
    pub lutris_version: String,
    pub backup_path: String,
    /// JSON `{"game":{"args":["old","new"]}}`, masked by the helper.
    pub changes: String,
    /// One of the CHECK list of 0005: ok, refused, conflict, verify-failed, restored, overwritten,
    /// recovered, interrupted.
    pub result: String,
}

/// What the `play` view reports for a game.
#[derive(Debug, Clone, PartialEq)]
pub struct Play {
    /// `None` when no source knows (never shown as 0).
    pub total_seconds: Option<i64>,
    pub last_played: Option<i64>,
    pub sessions: i64,
    pub first_played: Option<i64>,
    pub source: Option<String>,
}

impl StateDb {
    // ---- kv -------------------------------------------------------------------------------
    pub fn kv_get(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM kv WHERE key=?1", [key], |r| r.get(0))
            .optional()?)
    }
    pub fn kv_set(&self, key: &str, value: &str) -> Result<()> {
        self.writable()?;
        crate::names::kv_put(&self.conn, key, value)
    }
    pub fn theme_store_get(&self, theme: &str, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT value FROM theme_store WHERE theme_id=?1 AND key=?2",
                [theme, key],
                |r| r.get(0),
            )
            .optional()?)
    }
    /// Every key of one theme's store, for the ThemeStore load when the theme becomes active (phase 6a,
    /// spec 3.5).
    pub fn theme_store_all(&self, theme: &str) -> Result<Vec<(String, String)>> {
        let mut st = self
            .conn
            .prepare("SELECT key, value FROM theme_store WHERE theme_id=?1 ORDER BY key")?;
        let rows = st
            .query_map([theme], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<Vec<(String, String)>, _>>()?;
        Ok(rows)
    }
    pub fn theme_store_set(&self, theme: &str, key: &str, value: &str) -> Result<()> {
        self.theme_store_put(theme, &[(key.to_string(), value.to_string())])
    }
    /// Write keys of one theme's store: all of them, or none when one fails.
    pub fn theme_store_put(&self, theme: &str, rows: &[(String, String)]) -> Result<()> {
        self.writable()?;
        let tx = self.conn.unchecked_transaction()?;
        for (key, value) in rows {
            tx.execute(
                "INSERT INTO theme_store (theme_id, key, value) VALUES (?1,?2,?3)
                 ON CONFLICT(theme_id, key) DO UPDATE SET value=?3",
                [theme, key.as_str(), value.as_str()],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    fn ensure_game_state(&self, key: &str) -> Result<()> {
        self.writable()?;
        self.conn.execute("INSERT OR IGNORE INTO game_state (game_key, added_at) VALUES (?1, strftime('%s','now'))", [key])?;
        Ok(())
    }

    // ---- statuses, rating, notes ----------------------------------------------------------
    /// Set the completion status of a game by status key; `None` clears it.
    pub fn set_status(&self, game: &str, status_key: Option<&str>) -> Result<()> {
        self.ensure_game_state(game)?;
        let id: Option<i64> = match status_key {
            Some(k) => Some(
                self.conn
                    .query_row("SELECT id FROM completion_status WHERE key=?1", [k], |r| {
                        r.get(0)
                    })
                    .map_err(|_| Error::Invalid(format!("unknown status {k}")))?,
            ),
            None => None,
        };
        self.conn.execute(
            "UPDATE game_state SET completion_id=?2 WHERE game_key=?1",
            params![game, id],
        )?;
        Ok(())
    }
    pub fn status_of(&self, game: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT c.key FROM game_state g JOIN completion_status c ON c.id=g.completion_id WHERE g.game_key=?1",
                [game],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn set_rating(&self, game: &str, rating: Option<f64>) -> Result<()> {
        if let Some(r) = rating
            && !(0.0..=10.0).contains(&r)
        {
            return Err(Error::Invalid("ratings are 0 to 10".into()));
        }
        self.ensure_game_state(game)?;
        self.conn.execute(
            "UPDATE game_state SET user_rating=?2 WHERE game_key=?1",
            params![game, rating],
        )?;
        Ok(())
    }
    pub fn rating_of(&self, game: &str) -> Result<Option<f64>> {
        Ok(self
            .conn
            .query_row(
                "SELECT user_rating FROM game_state WHERE game_key=?1",
                [game],
                |r| r.get(0),
            )
            .optional()?
            .flatten())
    }
    pub fn set_notes(&self, game: &str, notes: &str) -> Result<()> {
        if notes.len() > 20_000 {
            return Err(Error::Limit("notes are limited to 20000 bytes".into()));
        }
        self.ensure_game_state(game)?;
        self.conn.execute(
            "UPDATE game_state SET notes=?2 WHERE game_key=?1",
            params![game, notes],
        )?;
        Ok(())
    }
    pub fn notes_of(&self, game: &str) -> Result<String> {
        Ok(self
            .conn
            .query_row(
                "SELECT notes FROM game_state WHERE game_key=?1",
                [game],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or_default())
    }

    // ---- merged fields and overrides --------------------------------------------------------
    /// Store (or replace) the value one source gave for one field of one game.
    pub fn put_field(&self, game: &str, row: &FieldRow) -> Result<()> {
        self.writable()?;
        self.conn.execute(
            "INSERT INTO field_value (game_key, field, source, v_text, v_num, display, override, fetched_at, as_of, confidence)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
             ON CONFLICT(game_key, field, source) DO UPDATE SET v_text=?4, v_num=?5, display=?6,
               override=?7, fetched_at=?8, as_of=?9, confidence=?10",
            params![
                game, row.field, row.source, row.v_text, row.v_num, row.display, row.override_ as i64,
                row.fetched_at, row.as_of, row.confidence
            ],
        )?;
        Ok(())
    }
    /// The user's own value for a field: source `user`, `override = 1`. It beats every source.
    pub fn set_override(
        &self,
        game: &str,
        field: &str,
        text: Option<&str>,
        num: Option<f64>,
        now: i64,
    ) -> Result<()> {
        self.put_field(
            game,
            &FieldRow {
                field: field.into(),
                source: "user".into(),
                v_text: text.map(Into::into),
                v_num: num,
                display: text.map(Into::into),
                override_: true,
                fetched_at: now,
                as_of: Some(now),
                confidence: Some(1.0),
            },
        )
    }
    /// Test and bench support.
    pub fn clear_override(&self, game: &str, field: &str) -> Result<()> {
        self.writable()?;
        self.conn.execute(
            "DELETE FROM field_value WHERE game_key=?1 AND field=?2 AND source='user' AND override=1",
            params![game, field],
        )?;
        Ok(())
    }
    /// Drop everything one source stored for a game (a refresh that found nothing).
    pub fn delete_source_fields(&self, game: &str, source: &str) -> Result<()> {
        self.writable()?;
        self.conn.execute(
            "DELETE FROM field_value WHERE game_key=?1 AND source=?2 AND override=0",
            params![game, source],
        )?;
        Ok(())
    }
    /// Every stored row of a game (all sources), overrides first.
    pub fn field_rows(&self, game: &str) -> Result<Vec<FieldRow>> {
        let mut st = self.conn.prepare(
            "SELECT field, source, v_text, v_num, display, override, fetched_at, as_of, confidence
             FROM field_value WHERE game_key=?1 ORDER BY field, override DESC, source",
        )?;
        Ok(st
            .query_map([game], |r| {
                Ok(FieldRow {
                    field: r.get(0)?,
                    source: r.get(1)?,
                    v_text: r.get(2)?,
                    v_num: r.get(3)?,
                    display: r.get(4)?,
                    override_: r.get::<_, i64>(5)? != 0,
                    fetched_at: r.get(6)?,
                    as_of: r.get(7)?,
                    confidence: r.get(8)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    // ---- sessions (only the tests and the bench write them so far) --------------------------
    pub fn session_start(&self, game: &str, started: i64, source: &str) -> Result<i64> {
        self.writable()?;
        self.conn.execute(
            "INSERT INTO play_session (game_key, started, heartbeat, source) VALUES (?1,?2,?2,?3)",
            params![game, started, source],
        )?;
        Ok(self.conn.last_insert_rowid())
    }
    /// Test and bench support.
    pub fn session_heartbeat(&self, id: i64, now: i64, active_s: i64, paused_s: i64) -> Result<()> {
        self.writable()?;
        self.conn.execute(
            "UPDATE play_session SET heartbeat=?2, seconds_active=?3, seconds_paused=?4 WHERE id=?1 AND ended IS NULL",
            params![id, now, active_s, paused_s],
        )?;
        Ok(())
    }
    pub fn session_end(&self, id: i64, ended: i64, active_s: i64, paused_s: i64) -> Result<()> {
        self.writable()?;
        self.conn.execute(
            "UPDATE play_session SET ended=?2, heartbeat=?2, seconds_active=?3, seconds_paused=?4 WHERE id=?1",
            params![id, ended, active_s, paused_s],
        )?;
        Ok(())
    }
    /// Close sessions that never ended (a crash) at their last heartbeat. Returns how many.
    /// Test and bench support.
    pub fn close_stale_sessions(&self) -> Result<usize> {
        self.writable()?;
        Ok(self.conn.execute(
            "UPDATE play_session SET ended=COALESCE(heartbeat, started) WHERE ended IS NULL",
            [],
        )?)
    }
    pub fn play_of(&self, game: &str) -> Result<Option<Play>> {
        Ok(self
            .conn
            .query_row(
                "SELECT total_seconds, last_played, sessions, first_played, source FROM play WHERE game_key=?1",
                [game],
                |r| {
                    Ok(Play {
                        total_seconds: r.get(0)?,
                        last_played: r.get(1)?,
                        sessions: r.get(2)?,
                        first_played: r.get(3)?,
                        source: r.get(4)?,
                    })
                },
            )
            .optional()?)
    }
    pub fn set_play_external(
        &self,
        game: &str,
        total: i64,
        last: Option<i64>,
        source: &str,
        now: i64,
    ) -> Result<()> {
        self.writable()?;
        self.conn.execute(
            "INSERT INTO play_external (game_key, total_seconds, last_played, source, fetched_at) VALUES (?1,?2,?3,?4,?5)
             ON CONFLICT(game_key) DO UPDATE SET total_seconds=?2, last_played=?3, source=?4, fetched_at=?5",
            params![game, total, last, source, now],
        )?;
        Ok(())
    }

    /// The Lutris baseline: what `games.playtime` and `games.lastplayed` say for a game no store
    /// reports. Written only when the game has no `play_external` row or its row is the
    /// 'lutris' one (a store or extension number always wins). Zero hours and no last play mean
    /// unknown: the baseline row is removed, so `play` returns NULL. Returns true when a row
    /// was written or removed.
    pub fn set_lutris_baseline(
        &self,
        game: &str,
        hours: f64,
        last: Option<i64>,
        now: i64,
    ) -> Result<bool> {
        self.writable()?;
        let have: Option<(String, i64, Option<i64>)> = self
            .conn
            .query_row(
                "SELECT source, total_seconds, last_played FROM play_external WHERE game_key=?1",
                [game],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        if matches!(&have, Some((s, _, _)) if s != "lutris") {
            return Ok(false);
        }
        let secs = (hours * 3600.0).round().max(0.0) as i64;
        if have == Some(("lutris".to_string(), secs, last)) {
            return Ok(false); // unchanged: no write on every library read
        }
        if secs == 0 && last.is_none() {
            return Ok(self.conn.execute(
                "DELETE FROM play_external WHERE game_key=?1 AND source='lutris'",
                [game],
            )? > 0);
        }
        self.set_play_external(game, secs, last, "lutris", now)?;
        Ok(true)
    }

    // ---- properties_edit (phase 4 spec 4.4 step 9, D55, D56) ----------------------------------
    /// Log one Properties edit; returns the row id.
    pub fn add_properties_edit(&self, e: &PropertiesEdit) -> Result<i64> {
        self.writable()?;
        self.conn.execute(
            "INSERT INTO properties_edit
               (game_key, configpath, at, helper_version, lutris_version, backup_path, changes, result)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![
                e.game_key,
                e.configpath,
                e.at,
                e.helper_version,
                e.lutris_version,
                e.backup_path,
                e.changes,
                e.result
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }
    /// The overwritten-edit watch found a game's saved values gone (D55): its newest `ok` row
    /// becomes `overwritten`. False when the game has no such row.
    pub fn mark_properties_edit_overwritten(&self, game_key: &str) -> Result<bool> {
        self.writable()?;
        let n = self.conn.execute(
            "UPDATE properties_edit SET result='overwritten'
              WHERE id = (SELECT id FROM properties_edit WHERE game_key=?1 AND result='ok'
                           ORDER BY at DESC, id DESC LIMIT 1)",
            [game_key],
        )?;
        Ok(n > 0)
    }
    /// A game's Properties edits, oldest first.
    pub fn properties_edits(&self, game_key: &str) -> Result<Vec<PropertiesEdit>> {
        let mut st = self.conn.prepare(
            "SELECT game_key, configpath, at, helper_version, lutris_version, backup_path, changes, result
               FROM properties_edit WHERE game_key=?1 ORDER BY at, id",
        )?;
        Ok(st
            .query_map([game_key], |r| {
                Ok(PropertiesEdit {
                    game_key: r.get(0)?,
                    configpath: r.get(1)?,
                    at: r.get(2)?,
                    helper_version: r.get(3)?,
                    lutris_version: r.get(4)?,
                    backup_path: r.get(5)?,
                    changes: r.get(6)?,
                    result: r.get(7)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    // ---- manual playlist items (phase 4 lists manual playlists read-only, D37) ----------------
    pub fn playlist_add(&self, id: i64, game: &str) -> Result<()> {
        self.writable()?;
        self.conn.execute(
            "INSERT OR IGNORE INTO playlist_item (playlist_id, game_key, pos)
             VALUES (?1,?2,(SELECT COALESCE(MAX(pos),0)+1 FROM playlist_item WHERE playlist_id=?1))",
            params![id, game],
        )?;
        Ok(())
    }
    pub fn playlist_remove(&self, id: i64, game: &str) -> Result<()> {
        self.writable()?;
        self.conn.execute(
            "DELETE FROM playlist_item WHERE playlist_id=?1 AND game_key=?2",
            params![id, game],
        )?;
        Ok(())
    }
    pub fn playlist_items(&self, id: i64) -> Result<Vec<String>> {
        let mut st = self
            .conn
            .prepare("SELECT game_key FROM playlist_item WHERE playlist_id=?1 ORDER BY pos")?;
        Ok(st
            .query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(test)]
mod theme_store_tests {
    use crate::StateDb;

    #[test]
    fn every_key_of_one_theme_and_no_other() {
        let db = StateDb::open_memory().unwrap();
        db.theme_store_set("orbit", "tab", "2").unwrap();
        db.theme_store_set("orbit", "a", "x").unwrap();
        db.theme_store_set("base", "tab", "9").unwrap();
        assert_eq!(
            db.theme_store_all("orbit").unwrap(),
            vec![("a".into(), "x".into()), ("tab".into(), "2".into())]
        );
        assert_eq!(
            db.theme_store_all("base").unwrap(),
            vec![("tab".into(), "9".into())]
        );
        assert!(db.theme_store_all("none").unwrap().is_empty());
    }

    #[test]
    fn a_batch_is_written_whole_or_not_at_all() {
        let db = StateDb::open_memory().unwrap();
        let rows = |v: &str| -> Vec<(String, String)> {
            ["a", "b", "c"].map(|k| (k.into(), v.into())).to_vec()
        };
        db.theme_store_put("orbit", &rows("1")).unwrap();
        assert_eq!(db.theme_store_all("orbit").unwrap(), rows("1"));
        db.conn
            .execute_batch(
                "CREATE TRIGGER no_c BEFORE UPDATE ON theme_store WHEN old.key = 'c'
                 BEGIN SELECT RAISE(ABORT, 'no write'); END;",
            )
            .unwrap();
        assert!(db.theme_store_put("orbit", &rows("2")).is_err());
        assert_eq!(db.theme_store_all("orbit").unwrap(), rows("1"));
        db.conn.execute_batch("DROP TRIGGER no_c;").unwrap();
        db.theme_store_put("orbit", &rows("2")).unwrap();
        assert_eq!(db.theme_store_all("orbit").unwrap(), rows("2"));
    }
}
