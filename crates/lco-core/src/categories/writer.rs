//! The category [`Writer`] (spec 4.3): create, add, remove, rename, merge, delete and restore, each in
//! one short transaction with a precondition and a read-back.

use super::*;
use crate::paths::LutrisPaths;
use crate::{Error, Result};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// A clock for snapshot and backup stamps (the real one, or a fixed one in tests).
pub type Clock = Arc<dyn Fn() -> SystemTime + Send + Sync>;

/// The category writer of one run (spec 4.3): the database, the folder for backups and snapshots, and
/// the [`crate::policy::WritePolicy`] resolved at start. Every call is blocking (a 5 s busy wait at
/// most, a snapshot copy): run it on a worker thread, never on the UI thread.
#[derive(Clone)]
pub struct Writer {
    /// Lutris's paths; `pga_path` is the database written.
    pub paths: LutrisPaths,
    /// Where backups and snapshots go (`WritePolicy::backup_dir` of the policy below).
    pub backups: PathBuf,
    /// Whether and where writes are allowed.
    pub policy: crate::policy::WritePolicy,
    /// The busy timeout ([`BUSY_TIMEOUT`]; tests shorten it).
    pub busy_timeout: Duration,
    /// The clock for stamps.
    pub clock: Clock,
}

impl std::fmt::Debug for Writer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Writer")
            .field("pga", &self.paths.pga_path)
            .field("backups", &self.backups)
            .field("policy", &self.policy)
            .finish()
    }
}

/// Is this a name the console never treats as a user category (`favorite`, `.hidden`, `all`, any
/// `.` name)?
pub(super) fn reserved_pga_name(n: &str) -> bool {
    n.is_empty() || n.starts_with('.') || n == FAVORITE || n == "all"
}

// A test hook run between a write's commit and its read-back (Lutris pruning or changing a row in
// that gap, spec 4.3 "Add" and CW-5). Compiled only into the unit tests.
#[cfg(test)]
type CommitHook = Option<Box<dyn FnMut(&Path)>>;
#[cfg(test)]
thread_local! {
    pub(crate) static AFTER_COMMIT: std::cell::RefCell<CommitHook> =
        const { std::cell::RefCell::new(None) };
}

pub(crate) fn after_commit(pga: &Path) {
    #[cfg(test)]
    AFTER_COMMIT.with(|h| {
        if let Some(f) = h.borrow_mut().as_mut() {
            f(pga)
        }
    });
    #[cfg(not(test))]
    let _ = pga;
}

// A test hook run after a delete's or merge's snapshot, right before its transaction begins (Lutris
// linking a game in that gap, Verification 3). Compiled only into the unit tests.
#[cfg(test)]
thread_local! {
    pub(crate) static BEFORE_BEGIN: std::cell::RefCell<CommitHook> =
        const { std::cell::RefCell::new(None) };
}

fn before_begin(pga: &Path) {
    #[cfg(test)]
    BEFORE_BEGIN.with(|h| {
        if let Some(f) = h.borrow_mut().as_mut() {
            f(pga)
        }
    });
    #[cfg(not(test))]
    let _ = pga;
}

impl Writer {
    /// A writer with the real clock and the 5 s busy timeout.
    pub fn new(paths: LutrisPaths, backups: PathBuf, policy: crate::policy::WritePolicy) -> Self {
        Writer {
            paths,
            backups,
            policy,
            busy_timeout: BUSY_TIMEOUT,
            clock: Arc::new(SystemTime::now),
        }
    }

    /// The same for another library: what may be written is the same question, and its copies go into a folder of their own.
    pub fn beside(&self, paths: LutrisPaths) -> Self {
        Writer {
            paths,
            backups: self.backups.join("system-lutris"),
            ..self.clone()
        }
    }

    pub(crate) fn wrap(&self) -> impl Fn(rusqlite::Error) -> Error + '_ {
        |source| Error::Db {
            path: self.paths.pga_path.clone(),
            source,
        }
    }

    pub(crate) fn open_rw(&self) -> Result<Connection> {
        // read-write, never create: a missing database is an error, not a new empty file
        let con = Connection::open_with_flags(
            &self.paths.pga_path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(self.wrap())?;
        con.busy_timeout(self.busy_timeout).map_err(self.wrap())?;
        Ok(con)
    }

    pub(crate) fn open_ro(&self) -> Result<Connection> {
        let con = Connection::open_with_flags(
            &self.paths.pga_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(self.wrap())?;
        con.busy_timeout(self.busy_timeout).map_err(self.wrap())?;
        Ok(con)
    }

    /// The first-write backup of the process (the existing rule, [`FIRST_WRITE_BACKUP_AGE`]).
    pub(crate) fn first_write_backup(&self) -> Result<()> {
        backup_before_write(
            &self.paths.pga_path,
            &self.backups,
            (self.clock)(),
            FIRST_WRITE_BACKUP_AGE,
        )
    }

    /// The check after a committed write (spec 4.3 "Verification after each write"): `rows_hold`
    /// reads pga.db in a fresh connection and says whether the rows are as written; `what` says what
    /// did not hold. The write is committed, so a failure is never an `Err`: it is the text for the
    /// result's `check_failed` (Verification 3; [`Writer::restore`] does the same).
    fn check_after_commit(
        &self,
        rows_hold: impl FnOnce(&Connection) -> rusqlite::Result<bool>,
        what: impl FnOnce() -> String,
    ) -> Option<String> {
        let why = match self
            .open_ro()
            .and_then(|con| rows_hold(&con).map_err(self.wrap()))
        {
            Ok(true) => return None,
            Ok(false) => format!("{} after the write (changed outside the console)", what()),
            Err(e) => format!("the check after the write could not read pga.db: {e}"),
        };
        tracing::warn!("a category write was committed, but its check failed: {why}");
        Some(why)
    }

    /// The policy's game rule (spec 4.9) for every game linked to category `cid`: a delete or merge
    /// deletes or moves the links of all of them, so under a `Fixture` without `mode=copy` each must
    /// be a fixture game, as in add, remove and `cats restore` (Verification 3).
    fn check_members(&self, con: &Connection, cid: i64) -> Result<()> {
        let w = self.wrap();
        let mut st = con
            .prepare("SELECT DISTINCT game_id FROM games_categories WHERE category_id = ?1")
            .map_err(&w)?;
        let games = st
            .query_map([cid], |r| r.get::<_, i64>(0))
            .map_err(&w)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(&w)?;
        for g in games {
            self.policy.check_game(&self.paths.pga_path, g)?;
        }
        Ok(())
    }

    /// A fresh [`snapshot`] before a destructive write; refused under the policy like the write.
    pub fn snapshot(&self, reason: &str) -> Result<PathBuf> {
        self.policy.check_db(&self.paths.pga_path)?;
        snapshot_for_write(
            &self.paths.pga_path,
            &self.backups,
            (self.clock)(),
            reason,
            None,
        )
    }

    /// Every category of pga.db as `(id, exact name)`, read-only (for the create and rename checks).
    pub fn pga_categories(&self) -> Result<Vec<(i64, String)>> {
        let con = self.open_ro()?;
        all_categories(&con).map_err(self.wrap())
    }

    /// Before another program changes `game_id` in Lutris for the console (its pictures): whether this
    /// run may change it at all, and the backup that comes before a write of our own.
    pub fn before_outside_change(&self, game_id: i64) -> Result<()> {
        self.policy.check_game(&self.paths.pga_path, game_id)?;
        self.first_write_backup()
    }

    /// [`set_flag`] under the policy (a fixture game only under `Fixture`, nothing under `Off`).
    pub fn set_flag(&self, game_id: i64, flag: Flag, on: bool) -> Result<()> {
        self.policy.check_game(&self.paths.pga_path, game_id)?;
        set_flag_with(
            &self.paths,
            game_id,
            flag,
            on,
            Some(&self.backups),
            self.busy_timeout,
        )
    }

    /// [`clear_game_categories`] under the policy, with its backup and its `id-reuse` snapshot.
    pub fn clear_game_categories(&self, game_id: i64, only: Option<&[i64]>) -> Result<usize> {
        self.policy.check_game(&self.paths.pga_path, game_id)?;
        clear_game_categories_at(
            &self.paths,
            game_id,
            only,
            Some(&self.backups),
            (self.clock)(),
        )
    }

    /// Add `game_id` to the category `cat` (spec 4.3 "Add game to category"). In one `BEGIN
    /// IMMEDIATE`: the game must exist; the category is the registry's row (id AND exact name), else
    /// the row with the same fold (adopted with its exact text), else a new row with the display
    /// name (a UNIQUE failure there means it was made meanwhile: that row is used); the link is
    /// inserted only if absent. After the commit a fresh connection reads the link and the category
    /// back; if Lutris pruned the category in between, the write is repeated once, and a second miss
    /// is [`Refusal::Pruned`]. A read-back that cannot read pga.db is [`Added::check_failed`].
    pub fn add_game(&self, game_id: i64, cat: &CatRef) -> Result<Added> {
        self.policy.check_game(&self.paths.pga_path, game_id)?;
        if cat.lutris_name.as_deref().is_some_and(reserved_pga_name) || reserved_pga_name(&cat.name)
        {
            return Err(Error::Refused(Refusal::Reserved));
        }
        self.first_write_backup()?;
        let mut cur = cat.clone();
        for _attempt in 0..2 {
            let mut added = self.add_once(game_id, &cur)?;
            match self.link_present(game_id, added.lutris_id, &added.lutris_name) {
                Ok(true) => return Ok(added),
                Ok(false) => {}
                Err(e) => {
                    // committed: the add is the result, with why its check could not be made
                    let why = format!("the check after the write could not read pga.db: {e}");
                    tracing::warn!("a category write was committed, but its check failed: {why}");
                    added.check_failed = Some(why);
                    return Ok(added);
                }
            }
            tracing::info!(
                game_id,
                category = added.lutris_id,
                "the category vanished after the add (Lutris pruned it?); adding again"
            );
            cur.lutris_id = Some(added.lutris_id);
            cur.lutris_name = Some(added.lutris_name);
        }
        Err(Error::Refused(Refusal::Pruned))
    }

    fn add_once(&self, game_id: i64, cat: &CatRef) -> Result<Added> {
        let mut con = self.open_rw()?;
        let w = self.wrap();
        let tx = con
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(&w)?;
        let game: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM games WHERE id = ?1)",
                [game_id],
                |r| r.get(0),
            )
            .map_err(&w)?;
        if !game {
            return Err(Error::Refused(Refusal::GameGone));
        }
        let (cid, cname, found) = match find_category(&tx, cat).map_err(&w)? {
            Some(hit) => hit,
            None => insert_or_adopt(&tx, &cat.name).map_err(&w)?,
        };
        let linked = tx
            .execute(
                "INSERT INTO games_categories (game_id, category_id) SELECT ?1, ?2 \
                 WHERE NOT EXISTS (SELECT 1 FROM games_categories WHERE game_id = ?1 AND category_id = ?2)",
                [game_id, cid],
            )
            .map_err(&w)?
            > 0;
        tx.commit().map_err(&w)?;
        after_commit(&self.paths.pga_path);
        Ok(Added {
            lutris_id: cid,
            lutris_name: cname,
            found,
            linked,
            check_failed: None,
        })
    }

    /// The read-back of an add: the category row (id and exact name) and the link exist.
    fn link_present(&self, game_id: i64, cid: i64, name: &str) -> Result<bool> {
        let con = self.open_ro()?;
        con.query_row(
            "SELECT EXISTS(SELECT 1 FROM categories WHERE id = ?2 AND name = ?3) \
             AND EXISTS(SELECT 1 FROM games_categories WHERE game_id = ?1 AND category_id = ?2)",
            rusqlite::params![game_id, cid, name],
            |r| r.get(0),
        )
        .map_err(self.wrap())
    }

    /// Remove `game_id` from `cat` (spec 4.3 "Remove game from category"). In one `BEGIN IMMEDIATE`:
    /// the precondition (id AND exact name, r28-LD-2: an id alone can name a category Lutris re-made),
    /// then every link row of the pair goes; when it was the last member the category row goes too
    /// (Lutris would prune it). A category with no pga row has nothing to remove. A check after the
    /// commit that fails is [`Removed::check_failed`]: an `Err` means nothing was written.
    pub fn remove_game(&self, game_id: i64, cat: &CatRef) -> Result<Removed> {
        self.policy.check_game(&self.paths.pga_path, game_id)?;
        let Some((cid, cname)) = cat.pga() else {
            return Ok(Removed {
                unlinked: 0,
                category_deleted: false,
                check_failed: None,
            });
        };
        if reserved_pga_name(cname) {
            return Err(Error::Refused(Refusal::Reserved));
        }
        self.first_write_backup()?;
        let mut con = self.open_rw()?;
        let w = self.wrap();
        let tx = con
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(&w)?;
        precondition(&tx, cid, cname).map_err(&w)??;
        let unlinked = tx
            .execute(
                "DELETE FROM games_categories WHERE game_id = ?1 AND category_id = ?2",
                [game_id, cid],
            )
            .map_err(&w)?;
        let left: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM games_categories WHERE category_id = ?1",
                [cid],
                |r| r.get(0),
            )
            .map_err(&w)?;
        let category_deleted = left == 0;
        if category_deleted {
            tx.execute("DELETE FROM categories WHERE id = ?1", [cid])
                .map_err(&w)?;
        }
        tx.commit().map_err(&w)?;
        after_commit(&self.paths.pga_path);
        // committed: from here on a failed check is in the result, never an error.
        // read back in a fresh connection: while the row (id AND exact name) stands, the link must be
        // gone, and a row we deleted must not stand. A row that vanished or now has another name is
        // no longer ours (Lutris pruned or re-made it), so it says nothing about this write.
        let check_failed = self.check_after_commit(
            |con| {
                let (link, row): (bool, bool) = con.query_row(
                    "SELECT EXISTS(SELECT 1 FROM games_categories WHERE game_id = ?1 AND category_id = ?2), \
                     EXISTS(SELECT 1 FROM categories WHERE id = ?2 AND name = ?3)",
                    rusqlite::params![game_id, cid, cname],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                Ok(!(row && (link || category_deleted)))
            },
            || format!("game {game_id} or its category {cname:?} is back"),
        );
        Ok(Removed {
            unlinked,
            category_deleted,
            check_failed,
        })
    }

    /// The Undo of [`Writer::add_game`] (D35; spec 6.4 "one Undo covers both"): remove the link the
    /// add made, with the same rules as [`Writer::remove_game`] (precondition, the emptied category
    /// goes). Nothing is done when the add made no link (the game was in the category already: its
    /// own link stays) or when the link is gone already (a second Undo, or Lutris pruned the
    /// category): `Removed { unlinked: 0, .. }`, no error. A link that is still there under a category
    /// renamed or re-made outside the console is [`Refusal::Changed`], as in a remove.
    pub fn undo_add(&self, game_id: i64, added: &Added) -> Result<Removed> {
        let none = Removed {
            unlinked: 0,
            category_deleted: false,
            check_failed: None,
        };
        if !added.linked {
            return Ok(none);
        }
        self.policy.check_game(&self.paths.pga_path, game_id)?;
        let con = self.open_ro()?;
        let link: bool = con
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM games_categories WHERE game_id = ?1 AND category_id = ?2)",
                [game_id, added.lutris_id],
                |r| r.get(0),
            )
            .map_err(self.wrap())?;
        drop(con);
        if !link {
            return Ok(none);
        }
        let cat = CatRef {
            name: added.lutris_name.clone(),
            lutris_id: Some(added.lutris_id),
            lutris_name: Some(added.lutris_name.clone()),
        };
        self.remove_game(game_id, &cat)
    }

    /// Rename `cat` to `new_name` (spec 4.3 "Rename", D19, D41). The name is checked (D19 against the
    /// other pga names; the caller has checked it against the registry). A new name with the fold of
    /// **another** pga category writes nothing and returns [`Renamed::Merge`]; a rename to another
    /// spelling of itself (`rpg` to `RPG`) is a plain rename. The pga write is `UPDATE ... WHERE id AND
    /// name = lutris_name`; no row changed is [`Refusal::Changed`]. After the commit a failed check is
    /// `Renamed::Done::check_failed`.
    pub fn rename(&self, cat: &CatRef, new_name: &str) -> Result<Renamed> {
        self.policy.check_db(&self.paths.pga_path)?;
        if cat.lutris_name.as_deref().is_some_and(reserved_pga_name) {
            return Err(Error::Refused(Refusal::Reserved));
        }
        let name = check_name(new_name, std::iter::empty())
            .map_err(|e| Error::Refused(Refusal::Name(e)))?;
        let f = lco_base::fold(&name);
        let own = cat.pga().map(|(id, _)| id);
        self.first_write_backup()?;
        let mut con = self.open_rw()?;
        let w = self.wrap();
        let tx = con
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(&w)?;
        // the precondition first: a category changed outside the console is refused, never offered
        // for a merge
        if let Some((cid, cname)) = cat.pga() {
            precondition(&tx, cid, cname).map_err(&w)??;
        }
        if let Some((id, exact)) = all_categories(&tx)
            .map_err(&w)?
            .into_iter()
            .filter(|(id, n)| Some(*id) != own && !reserved_pga_name(n))
            .find(|(_, n)| lco_base::fold(n) == f)
        {
            return Ok(Renamed::Merge {
                target: CatRef {
                    name: normalize_name(&exact),
                    lutris_id: Some(id),
                    lutris_name: Some(exact),
                },
            });
        }
        let Some((cid, cname)) = cat.pga() else {
            // only in the registry: nothing to change in pga.db
            return Ok(Renamed::Done {
                name,
                lutris_name: None,
                check_failed: None,
            });
        };
        if cname != name {
            let n = tx
                .execute(
                    "UPDATE categories SET name = ?1 WHERE id = ?2 AND name = ?3",
                    rusqlite::params![name, cid, cname],
                )
                .map_err(&w)?;
            if n == 0 {
                return Err(Error::Refused(Refusal::Changed));
            }
        }
        tx.commit().map_err(&w)?;
        after_commit(&self.paths.pga_path);
        // committed: a failed check is in the result
        let check_failed = self.check_after_commit(
            |con| {
                let now: Option<String> = con
                    .query_row("SELECT name FROM categories WHERE id = ?1", [cid], |r| {
                        r.get(0)
                    })
                    .optional()?;
                Ok(now.as_deref() == Some(name.as_str()))
            },
            || format!("category {cid} is not named {name:?}"),
        );
        Ok(Renamed::Done {
            lutris_name: Some(name.clone()),
            name,
            check_failed,
        })
    }

    /// Merge `from` into `into` (D41, spec 4.3): a [`snapshot`] first, then one transaction that
    /// begins with both preconditions (review 1; safety-6), moves the links of `from` into `into`
    /// without duplicates and deletes `from`'s pga row. When `into` has no pga row yet, `from`'s
    /// pga row takes `into`'s display name (or a row of the same fold is adopted). The registry side
    /// (rules rewritten to `into`'s id, `from`'s row deleted) is the caller's, in one state.db
    /// transaction, also when [`Merged::check_failed`] says the check after the commit failed. Under a
    /// `Fixture` policy every game of `from` must pass its game rule.
    pub fn merge(&self, from: &CatRef, into: &CatRef) -> Result<Merged> {
        self.policy.check_db(&self.paths.pga_path)?;
        for c in [from, into] {
            if c.lutris_name.as_deref().is_some_and(reserved_pga_name) {
                return Err(Error::Refused(Refusal::Reserved));
            }
        }
        let Some((fid, fname)) = from.pga() else {
            // only in the registry: nothing changes in pga.db (and there is nothing to snapshot)
            return Ok(Merged {
                snapshot: None,
                lutris_id: into.lutris_id,
                lutris_name: into.lutris_name.clone(),
                moved: 0,
                check_failed: None,
            });
        };
        if into.pga().is_some_and(|(tid, _)| tid == fid) {
            return Err(Error::Other(format!("merge of category {fid} into itself")));
        }
        // the policy's game rule for every game whose link moves: first before the snapshot (a
        // refused merge leaves nothing behind), then again inside the transaction
        self.check_members(&self.open_ro()?, fid)?;
        self.first_write_backup()?;
        let snapshot = snapshot_for_write(
            &self.paths.pga_path,
            &self.backups,
            (self.clock)(),
            "merge",
            None,
        )?;
        before_begin(&self.paths.pga_path);
        let mut con = self.open_rw()?;
        let w = self.wrap();
        let tx = con
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(&w)?;
        precondition(&tx, fid, fname).map_err(&w)??;
        if let Some((tid, tname)) = into.pga() {
            precondition(&tx, tid, tname).map_err(&w)??;
        }
        self.check_members(&tx, fid)?;
        let moved_games: i64 = tx
            .query_row(
                "SELECT COUNT(DISTINCT game_id) FROM games_categories WHERE category_id = ?1",
                [fid],
                |r| r.get(0),
            )
            .map_err(&w)?;
        // the target's pga row: the registry's, else (a target only in the registry) a row of its
        // fold, else from's own row takes the target's name
        let target = match into.pga() {
            Some((tid, tname)) => Some((tid, tname.to_string())),
            None => find_category(&tx, &CatRef::new(into.name.clone()))
                .map_err(&w)?
                .map(|(tid, tname, _)| (tid, tname))
                .filter(|(tid, _)| *tid != fid),
        };
        let (tid, tname, moved) = match target {
            Some((tid, tname)) => {
                let moved = tx
                    .execute(
                        "INSERT INTO games_categories (game_id, category_id) \
                         SELECT DISTINCT gc.game_id, ?2 FROM games_categories gc WHERE gc.category_id = ?1 \
                         AND NOT EXISTS (SELECT 1 FROM games_categories t WHERE t.category_id = ?2 AND t.game_id = gc.game_id)",
                        [fid, tid],
                    )
                    .map_err(&w)?;
                tx.execute("DELETE FROM games_categories WHERE category_id = ?1", [fid])
                    .map_err(&w)?;
                tx.execute(
                    "DELETE FROM categories WHERE id = ?1 AND name = ?2",
                    rusqlite::params![fid, fname],
                )
                .map_err(&w)?;
                (tid, tname, moved)
            }
            None => {
                tx.execute(
                    "UPDATE categories SET name = ?1 WHERE id = ?2 AND name = ?3",
                    rusqlite::params![into.name, fid, fname],
                )
                .map_err(&w)?;
                (fid, into.name.clone(), moved_games as usize)
            }
        };
        tx.commit().map_err(&w)?;
        after_commit(&self.paths.pga_path);
        // committed: a failed check is in the result.
        // read back: the target row stands, and from's row is gone unless it became the target
        let check_failed = self.check_after_commit(
            |con| {
                let (target_ok, from_left): (bool, bool) = con.query_row(
                    "SELECT EXISTS(SELECT 1 FROM categories WHERE id = ?1 AND name = ?2), \
                     EXISTS(SELECT 1 FROM categories WHERE id = ?3 AND name = ?4)",
                    rusqlite::params![tid, tname, fid, fname],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                Ok(target_ok && !(tid != fid && from_left))
            },
            || format!("the merge of {fname:?} into {tname:?} is not in pga.db"),
        );
        Ok(Merged {
            snapshot: Some(snapshot),
            lutris_id: Some(tid),
            lutris_name: Some(tname),
            moved,
            check_failed,
        })
    }

    /// Delete the category `cat` (spec 4.3 "Delete", D47): a [`snapshot`] first, then in **one**
    /// transaction the precondition (id AND exact name, r28-LD-2), the member ids (for the Undo), the
    /// links and the row. Games are untouched. The caller marks the registry row `deleted` with
    /// `lutris_id = NULL` and keeps the returned [`Deleted`] for the 10 s Undo, also when
    /// [`Deleted::check_failed`] says the check after the commit failed (an `Err` means nothing was
    /// written). A category that is only in the registry changes nothing in pga.db and takes no
    /// snapshot. Under a `Fixture` policy every member must pass its game rule.
    pub fn delete(&self, cat: &CatRef) -> Result<Deleted> {
        self.policy.check_db(&self.paths.pga_path)?;
        if cat.lutris_name.as_deref().is_some_and(reserved_pga_name) {
            return Err(Error::Refused(Refusal::Reserved));
        }
        let Some((cid, cname)) = cat.pga() else {
            return Ok(Deleted {
                snapshot: None,
                lutris_id: None,
                lutris_name: None,
                members: Vec::new(),
                check_failed: None,
            });
        };
        // the policy's game rule for every member: first before the snapshot (a refused delete
        // leaves nothing behind), then again inside the transaction
        self.check_members(&self.open_ro()?, cid)?;
        self.first_write_backup()?;
        let snapshot = snapshot_for_write(
            &self.paths.pga_path,
            &self.backups,
            (self.clock)(),
            "delete",
            None,
        )?;
        before_begin(&self.paths.pga_path);
        let mut con = self.open_rw()?;
        let w = self.wrap();
        let tx = con
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(&w)?;
        precondition(&tx, cid, cname).map_err(&w)??;
        self.check_members(&tx, cid)?;
        let members = {
            let mut st = tx
                .prepare(
                    "SELECT DISTINCT game_id FROM games_categories WHERE category_id = ?1 ORDER BY game_id",
                )
                .map_err(&w)?;
            st.query_map([cid], |r| r.get::<_, i64>(0))
                .map_err(&w)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(&w)?
        };
        tx.execute("DELETE FROM games_categories WHERE category_id = ?1", [cid])
            .map_err(&w)?;
        tx.execute("DELETE FROM categories WHERE id = ?1", [cid])
            .map_err(&w)?;
        tx.commit().map_err(&w)?;
        after_commit(&self.paths.pga_path);
        // committed: a failed check is in the result, and the Undo keeps its members and snapshot.
        // read back: our row is gone, and no link points at an id that has no row (a row re-made
        // under that id by Lutris since the commit is not ours and may have links)
        let check_failed = self.check_after_commit(
            |con| {
                let still: bool = con.query_row(
                    "SELECT EXISTS(SELECT 1 FROM categories WHERE id = ?1 AND name = ?2) \
                     OR (NOT EXISTS(SELECT 1 FROM categories WHERE id = ?1) \
                         AND EXISTS(SELECT 1 FROM games_categories WHERE category_id = ?1))",
                    rusqlite::params![cid, cname],
                    |r| r.get(0),
                )?;
                Ok(!still)
            },
            || format!("category {cname:?} or its links are back"),
        );
        Ok(Deleted {
            snapshot: Some(snapshot),
            lutris_id: Some(cid),
            lutris_name: Some(cname.to_string()),
            members,
            check_failed,
        })
    }

    /// The Undo of [`Writer::delete`] (D35, spec 4.3): re-create the pga category with the exact old
    /// text and link the saved members again (each only if the game still exists), in one transaction.
    /// Refused with [`Refusal::NameExists`] when a category with the same fold exists meanwhile. When
    /// no member game is left, no pga row is made (Lutris would prune an empty one): `lutris_id` is
    /// `None` and the registry row comes back pending. The caller clears the registry row's `deleted`
    /// mark and stores the returned `lutris_id` on the same row, also when [`Restored::check_failed`]
    /// says the check after the commit failed. Under a `Fixture` policy every member must pass its game
    /// rule.
    pub fn undo_delete(&self, d: &Deleted) -> Result<Restored> {
        self.policy.check_db(&self.paths.pga_path)?;
        let none = Restored {
            lutris_id: None,
            relinked: 0,
            check_failed: None,
        };
        let Some(name) = d.lutris_name.as_deref() else {
            return Ok(none);
        };
        if reserved_pga_name(name) {
            return Err(Error::Refused(Refusal::Reserved));
        }
        // the policy's game rule for every game the Undo links again (spec 4.9)
        for g in &d.members {
            self.policy.check_game(&self.paths.pga_path, *g)?;
        }
        self.first_write_backup()?;
        let f = lco_base::fold(name);
        let mut con = self.open_rw()?;
        let w = self.wrap();
        let tx = con
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(&w)?;
        if all_categories(&tx)
            .map_err(&w)?
            .iter()
            .any(|(_, n)| lco_base::fold(n) == f)
        {
            return Err(Error::Refused(Refusal::NameExists));
        }
        let mut alive = Vec::new();
        for g in &d.members {
            let exists: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM games WHERE id = ?1)",
                    [*g],
                    |r| r.get(0),
                )
                .map_err(&w)?;
            if exists && !alive.contains(g) {
                alive.push(*g);
            }
        }
        if alive.is_empty() {
            return Ok(none);
        }
        tx.execute("INSERT INTO categories (name) VALUES (?1)", [name])
            .map_err(&w)?;
        let cid = tx.last_insert_rowid();
        for g in &alive {
            tx.execute(
                "INSERT INTO games_categories (game_id, category_id) VALUES (?1, ?2)",
                [*g, cid],
            )
            .map_err(&w)?;
        }
        tx.commit().map_err(&w)?;
        after_commit(&self.paths.pga_path);
        // committed: a failed check is in the result
        let check_failed = self.check_after_commit(
            |con| {
                con.query_row(
                    "SELECT EXISTS(SELECT 1 FROM categories WHERE id = ?1 AND name = ?2)",
                    rusqlite::params![cid, name],
                    |r| r.get(0),
                )
            },
            || format!("the re-made category {name:?} is gone"),
        );
        Ok(Restored {
            lutris_id: Some(cid),
            relinked: alive.len(),
            check_failed,
        })
    }
}

/// `(id, exact name)` of every category, lowest id first.
pub(super) fn all_categories(con: &Connection) -> rusqlite::Result<Vec<(i64, String)>> {
    let mut st = con.prepare("SELECT id, name FROM categories ORDER BY id")?;
    st.query_map([], |r| Ok((r.get(0)?, r.get::<_, Option<String>>(1)?)))?
        .filter_map(|r| match r {
            Ok((id, Some(n))) => Some(Ok((id, n))),
            Ok((_, None)) => None,
            Err(e) => Some(Err(e)),
        })
        .collect()
}

/// The last part of step 2 of "Add": insert the category with its display name; a UNIQUE failure
/// means a row of exactly that name exists (made meanwhile, spec 4.3), and that row is used. Inside a
/// `BEGIN IMMEDIATE` after [`find_category`] missed, the UNIQUE branch is a defence only.
pub(super) fn insert_or_adopt(
    con: &Connection,
    name: &str,
) -> rusqlite::Result<(i64, String, Found)> {
    match con.execute("INSERT INTO categories (name) VALUES (?1)", [name]) {
        Ok(_) => Ok((con.last_insert_rowid(), name.to_string(), Found::Created)),
        Err(rusqlite::Error::SqliteFailure(f, _))
            if f.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            let id: i64 =
                con.query_row("SELECT id FROM categories WHERE name = ?1", [name], |r| {
                    r.get(0)
                })?;
            Ok((id, name.to_string(), Found::Adopted))
        }
        Err(e) => Err(e),
    }
}

/// Step 2 of "Add": the registry's row by id AND exact name; else the row whose fold equals the
/// category's (lowest id; never `favorite`, `all` or a `.` name).
fn find_category(con: &Connection, cat: &CatRef) -> rusqlite::Result<Option<(i64, String, Found)>> {
    if let Some((id, name)) = cat.pga() {
        let hit: bool = con.query_row(
            "SELECT EXISTS(SELECT 1 FROM categories WHERE id = ?1 AND name = ?2)",
            rusqlite::params![id, name],
            |r| r.get(0),
        )?;
        if hit {
            return Ok(Some((id, name.to_string(), Found::Kept)));
        }
    }
    let f = lco_base::fold(&cat.name);
    Ok(all_categories(con)?
        .into_iter()
        .filter(|(_, n)| !reserved_pga_name(n))
        .find(|(_, n)| lco_base::fold(n) == f)
        .map(|(id, n)| (id, n, Found::Adopted)))
}

/// The precondition of Remove, Rename-merge and Delete: the row with this id still has this exact
/// name. The outer error is SQLite's, the inner one the refusal.
pub(super) fn precondition(con: &Connection, id: i64, name: &str) -> rusqlite::Result<Result<()>> {
    let ok: bool = con.query_row(
        "SELECT EXISTS(SELECT 1 FROM categories WHERE id = ?1 AND name = ?2)",
        rusqlite::params![id, name],
        |r| r.get(0),
    )?;
    Ok(if ok {
        Ok(())
    } else {
        Err(Error::Refused(Refusal::Changed))
    })
}
