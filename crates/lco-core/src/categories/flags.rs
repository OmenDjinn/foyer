//! The two flags `favorite` and `.hidden`: [`set_flag`], [`read_flags`] and the clean-up of the links of a
//! reused game id.

use super::*;
use crate::paths::LutrisPaths;
use crate::{Error, Result};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// Which flag to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flag {
    /// The `favorite` category.
    Favorite,
    /// The `.hidden` category.
    Hidden,
}

impl Flags {
    /// Is `game` flagged with `flag`?
    pub fn has(&self, flag: Flag, game: i64) -> bool {
        match flag {
            Flag::Favorite => self.favorites.contains(&game),
            Flag::Hidden => self.hidden.contains(&game),
        }
    }
}

impl Flag {
    /// Category name in the database.
    pub fn category(self) -> &'static str {
        match self {
            Flag::Favorite => FAVORITE,
            Flag::Hidden => HIDDEN,
        }
    }
}

/// Set or clear `flag` for `game_id`. When `backups` is `Some(dir)` and this process has not made a
/// backup yet, [`backup_once`] runs first (a backup failure aborts the write with [`Error::Backup`]:
/// nothing changes).
/// Errors: busy for more than [`BUSY_TIMEOUT`] gives `Error::Db` (see [`is_busy`]); the transaction is
/// rolled back and the flags are unchanged.
pub fn set_flag(
    paths: &LutrisPaths,
    game_id: i64,
    flag: Flag,
    on: bool,
    backups: Option<&Path>,
) -> Result<()> {
    set_flag_with(paths, game_id, flag, on, backups, BUSY_TIMEOUT)
}

pub(crate) fn set_flag_with(
    paths: &LutrisPaths,
    game_id: i64,
    flag: Flag,
    on: bool,
    backups: Option<&Path>,
    timeout: Duration,
) -> Result<()> {
    write_flag(paths, game_id, flag, on, backups, timeout)?;
    // Lutris may delete a category that looked orphaned (the empty `.hidden`) between our insert
    // and our commit, leaving the link without a category: the flag would not be set in either
    // app. Look again and, once, do it again.
    if on && !read_flags(paths)?.has(flag, game_id) {
        write_flag(paths, game_id, flag, on, backups, timeout)?;
    }
    Ok(())
}

fn write_flag(
    paths: &LutrisPaths,
    game_id: i64,
    flag: Flag,
    on: bool,
    backups: Option<&Path>,
    timeout: Duration,
) -> Result<()> {
    let db = &paths.pga_path;
    if let Some(dir) = backups {
        backup_before_write(db, dir, SystemTime::now(), FIRST_WRITE_BACKUP_AGE)?;
    }
    let wrap = |source| Error::Db {
        path: db.clone(),
        source,
    };
    // Read-write, never create: a missing database is an error, not a new empty file.
    let mut con = Connection::open_with_flags(
        db,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(wrap)?;
    con.busy_timeout(timeout).map_err(wrap)?;
    let tx = con
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(wrap)?;
    let name = flag.category();
    let cat: Option<i64> = tx
        .query_row(
            "SELECT id FROM categories WHERE name = ?1 ORDER BY id LIMIT 1",
            [name],
            |r| r.get(0),
        )
        .optional()
        .map_err(wrap)?;
    if on {
        let cid = match cat {
            Some(c) => c,
            None => {
                tx.execute("INSERT INTO categories (name) VALUES (?1)", [name])
                    .map_err(wrap)?;
                tx.last_insert_rowid()
            }
        };
        let present: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM games_categories WHERE game_id = ?1 AND category_id = ?2)",
                [game_id, cid],
                |r| r.get(0),
            )
            .map_err(wrap)?;
        if !present {
            tx.execute(
                "INSERT INTO games_categories (game_id, category_id) VALUES (?1, ?2)",
                [game_id, cid],
            )
            .map_err(wrap)?;
        }
    } else if let Some(cid) = cat {
        // The category row stays (Lutris keeps it too); only this game's link goes.
        tx.execute(
            "DELETE FROM games_categories WHERE game_id = ?1 AND category_id = ?2",
            [game_id, cid],
        )
        .map_err(wrap)?;
    }
    tx.commit().map_err(wrap)
}

/// The category ids `game_id` is linked to (favourite, hidden and the user's own), read-only.
/// The clean-up for a reused id deletes only the links seen when the id was flagged (r21-LW-3).
pub fn game_links(paths: &LutrisPaths, game_id: i64) -> Result<Vec<i64>> {
    let db = &paths.pga_path;
    let wrap = |source| Error::Db {
        path: db.clone(),
        source,
    };
    let con = Connection::open_with_flags(
        db,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(wrap)?;
    con.busy_timeout(Duration::from_millis(500)).map_err(wrap)?;
    let mut st = con
        .prepare("SELECT category_id FROM games_categories WHERE game_id = ?1 ORDER BY category_id")
        .map_err(wrap)?;
    let v = st
        .query_map([game_id], |r| r.get::<_, i64>(0))
        .map_err(wrap)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(wrap)?;
    Ok(v)
}

/// Remove the `games_categories` rows of `game_id` (favourite, hidden and the user's own
/// categories): all of them, or only those of the categories in `only`. Used when the console
/// finds that Lutris gave this id to a different game than the one the rows were made for (id
/// reuse, r6-SE-3). `only` is the link set seen when the id was flagged, so a category the user
/// adds in Lutris afterwards survives (r21-LW-3). Same rules as [`set_flag`]: a backup first
/// when this process has made none in the last [`CLEAR_BACKUP_WINDOW`], and with `backups` given a
/// fresh [`snapshot`] (`id-reuse`, D74) before the delete, whose failure refuses the clear (the
/// caller retries on the next load); one `BEGIN IMMEDIATE` transaction, categories are never
/// deleted. Returns how many rows went. After the commit a fresh connection checks that none of the
/// cleared links is back; a link that is back is [`Refusal::Changed`] and a failed read is its error,
/// so the caller keeps the mark and retries (as with [`set_flag`], an `Err` can follow the commit).
pub fn clear_game_categories(
    paths: &LutrisPaths,
    game_id: i64,
    only: Option<&[i64]>,
    backups: Option<&Path>,
) -> Result<usize> {
    clear_game_categories_at(paths, game_id, only, backups, SystemTime::now())
}

pub(crate) fn clear_game_categories_at(
    paths: &LutrisPaths,
    game_id: i64,
    only: Option<&[i64]>,
    backups: Option<&Path>,
    now: SystemTime,
) -> Result<usize> {
    let db = &paths.pga_path;
    if let Some(dir) = backups {
        backup_before_write(db, dir, now, CLEAR_BACKUP_WINDOW)?;
        snapshot_for_write(db, dir, now, "id-reuse", None)?;
    }
    let wrap = |source| Error::Db {
        path: db.clone(),
        source,
    };
    let mut con = Connection::open_with_flags(
        db,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(wrap)?;
    con.busy_timeout(BUSY_TIMEOUT).map_err(wrap)?;
    let tx = con
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(wrap)?;
    let n = match only {
        None => tx
            .execute("DELETE FROM games_categories WHERE game_id = ?1", [game_id])
            .map_err(wrap)?,
        Some(ids) => {
            let mut n = 0;
            for c in ids {
                n += tx
                    .execute(
                        "DELETE FROM games_categories WHERE game_id = ?1 AND category_id = ?2",
                        [game_id, *c],
                    )
                    .map_err(wrap)?;
            }
            n
        }
    };
    tx.commit().map_err(wrap)?;
    after_commit(db);
    // the check after the commit (spec 4.3), in a fresh connection: none of the cleared links is back.
    // Unlike the Writer's other writes, an `Err` here comes after the commit: the clear is safe to run
    // again and its result holds nothing to keep, so the caller keeps the id's mark and retries at
    // the next load (Verification 3)
    let con = Connection::open_with_flags(
        db,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(wrap)?;
    con.busy_timeout(BUSY_TIMEOUT).map_err(wrap)?;
    let back = match only {
        None => con.query_row(
            "SELECT EXISTS(SELECT 1 FROM games_categories WHERE game_id = ?1)",
            [game_id],
            |r| r.get::<_, bool>(0),
        ),
        Some(ids) => ids.iter().try_fold(false, |any, c| {
            con.query_row(
                "SELECT EXISTS(SELECT 1 FROM games_categories WHERE game_id = ?1 AND category_id = ?2)",
                [game_id, *c],
                |r| r.get::<_, bool>(0),
            )
            .map(|b| any || b)
        }),
    }
    .map_err(wrap)?;
    if back {
        return Err(Error::Refused(Refusal::Changed));
    }
    Ok(n)
}

/// True when `e` is SQLite's "database is locked/busy" (the UI shows "Lutris database is busy").
pub fn is_busy(e: &Error) -> bool {
    matches!(e, Error::Db { source: rusqlite::Error::SqliteFailure(f, _), .. }
        if matches!(f.code, rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked))
}

/// Ids of favourite and hidden games, read-only. A reader never blocks a writer for long.
pub fn read_flags(paths: &LutrisPaths) -> Result<Flags> {
    let db = &paths.pga_path;
    let wrap = |source| Error::Db {
        path: db.clone(),
        source,
    };
    let con = Connection::open_with_flags(
        db,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(wrap)?;
    con.busy_timeout(Duration::from_millis(500)).map_err(wrap)?;
    let mut flags = Flags::default();
    let mut st = con
        .prepare(
            "SELECT gc.game_id, c.name FROM games_categories gc \
             JOIN categories c ON c.id = gc.category_id WHERE c.name IN (?1, ?2)",
        )
        .map_err(wrap)?;
    let rows = st
        .query_map([FAVORITE, HIDDEN], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(wrap)?;
    for row in rows {
        let (id, name) = row.map_err(wrap)?;
        if name == FAVORITE {
            flags.favorites.insert(id);
        } else {
            flags.hidden.insert(id);
        }
    }
    Ok(flags)
}

/// The two id sets. `Library::load` fills `Game::favorite/hidden` from the same query already;
/// this is for refreshing them after a write without a full reload.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Flags {
    /// Favourite game ids.
    pub favorites: HashSet<i64>,
    /// Hidden game ids.
    pub hidden: HashSet<i64>,
}
