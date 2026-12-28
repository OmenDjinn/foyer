//! `lutris-console cats restore <snapshot> [--category NAME] [--yes]` (spec 4.8, D47, D62): the way back
//! after a mistaken category delete or merge, or the id-reuse clear, once the 10 s Undo is over.
//!
//! The snapshot is opened read-only. Its links name games and categories by raw ids, and Lutris reuses
//! both (`INTEGER PRIMARY KEY` without AUTOINCREMENT), so nothing is ever restored by id:
//!
//! * **a game** is found through its identity: the snapshot row's fingerprint and config-name suffix
//!   (the witness of 4.7, [`lco_base::ident`]) against the identity rows the caller passes
//!   ([`IdentityRow`]: `game_identity` of state.db, active and missing only, never retired; `lco-core`
//!   does not open state.db). An identity at the same id with the fingerprint or the suffix comes first
//!   (4.7 rule 1); else exactly one identity must have the fingerprint (rule 2; the suffix only breaks a
//!   tie, since one import batch gives all its games the same suffix); and **the game that sits at that
//!   id now must itself match the snapshot row** by the same rule (fingerprint or suffix at the same id,
//!   the fingerprint at another), so a link of a deleted game never lands on another game that took its
//!   id or shares its batch. A game with no single match is skipped and listed.
//! * **a category** is found by its exact name, then by fold ([`lco_base::fold`]); a category that is
//!   gone is created by name. User categories only; `favorite` and `.hidden` only when `--category`
//!   names them.
//!
//! Only links that are missing now are inserted, all in one transaction, after a fresh snapshot (D47);
//! nothing else Lutris did since the snapshot is reverted. [`restore_plan`] is the dry run (writes
//! nothing); [`Writer::restore`] makes the plan again inside its transaction and applies it.

use super::{
    BUSY_TIMEOUT, Found, Writer, after_commit, all_categories, insert_or_adopt, reserved_pga_name,
    snapshot_for_write,
};
use crate::{Error, Result};
use lco_base::ident::{LutrisFingerprint, detail_suffix, lutris_fingerprint};
use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// One identity of state.db as `cats restore` needs it (spec 4.8, F6): the Lutris id the identity is
/// bound to now (`game_identity.source_id`), its fingerprint, and the suffix of its config name
/// ([`lco_base::detail_suffix`] of `game_identity.detail`). The caller passes active and missing
/// identities only, never retired ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityRow {
    /// The Lutris `games.id` of the identity now.
    pub game_id: i64,
    /// `svc:<service>:<id>` or `slug:<slug>` (an older stored form with `:<runner>` after the slug, or
    /// `cfg:<config name>`, still matches).
    pub fingerprint: String,
    /// The config-name suffix (the whole stored detail is accepted too: it is cut here again).
    pub suffix: String,
}

/// What `cats restore` puts back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RestoreOpts {
    /// `--category NAME`: only the snapshot's category with this exact name (else the same fold). The
    /// flags `favorite` and `.hidden` are restored only when named here.
    pub category: Option<String>,
}

/// The plan of `cats restore`: per category of the snapshot, the links missing now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RestorePlan {
    /// The snapshot's categories that have links, in name order.
    pub categories: Vec<RestoreCategory>,
    /// Snapshot games that cannot be matched to one current game, each listed once.
    pub skipped: Vec<SkippedGame>,
}

impl RestorePlan {
    /// The links the restore would insert.
    pub fn missing_links(&self) -> usize {
        self.categories.iter().map(|c| c.missing.len()).sum()
    }
}

/// One category of the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreCategory {
    /// The snapshot's exact name (the name a missing category is created with).
    pub name: String,
    /// The pga row it maps to now (id, exact name), or `None`: the category is gone and is created by
    /// name when a link comes back.
    pub current: Option<(i64, String)>,
    /// The links missing now, which the restore inserts.
    pub missing: Vec<RestoreLink>,
    /// Snapshot links whose game is in the category now.
    pub present: usize,
    /// Snapshot links whose game was skipped (see [`RestorePlan::skipped`]).
    pub skipped: usize,
}

/// One link to put back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreLink {
    /// The game's id in the snapshot.
    pub snapshot_game_id: i64,
    /// The id of the same game now (the link is inserted with this one).
    pub game_id: i64,
    /// The game's name now.
    pub name: String,
}

/// A snapshot game that is not restored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedGame {
    /// Its id in the snapshot.
    pub snapshot_game_id: i64,
    /// Its name in the snapshot.
    pub name: String,
    /// Why.
    pub why: SkipReason,
}

/// Why a snapshot game is skipped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkipReason {
    /// No identity at its id has its fingerprint or config suffix, and none at another id has its
    /// fingerprint (a game the console never saw, or one whose identity is retired).
    NoIdentity,
    /// More than one identity qualifies (the count); never guessed.
    Ambiguous(usize),
    /// Its identity points at an id that is no longer in `games`.
    GameGone(i64),
    /// The game at its identity's id now is another game (the id was reused).
    OtherGameAtId(i64),
}

impl std::fmt::Display for SkipReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SkipReason::NoIdentity => f.write_str("no identity matches it"),
            SkipReason::Ambiguous(n) => write!(f, "{n} identities match it"),
            SkipReason::GameGone(id) => write!(f, "game {id} is no longer in Lutris"),
            SkipReason::OtherGameAtId(id) => write!(f, "game {id} is another game now"),
        }
    }
}

/// The result of [`Writer::restore`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatsRestored {
    /// The snapshot taken before the write; `None` when nothing was missing (nothing was written).
    pub snapshot: Option<PathBuf>,
    /// The plan as made inside the write's transaction.
    pub plan: RestorePlan,
    /// Link rows inserted.
    pub linked: usize,
    /// Categories created by name (`(id, name)`).
    pub created: Vec<(i64, String)>,
    /// The links were committed, but the check after the commit failed: why (the read-back could not
    /// open or query pga.db, or a link or category written is gone again). The links, the categories
    /// and the snapshot above were written all the same. `None`: every link written was read back.
    pub check_failed: Option<String>,
}

/// The dry run of `cats restore` (spec 4.8): both databases are opened read-only and nothing is written.
/// Errors: the snapshot or `pga` cannot be opened or is not a Lutris database, or `opts.category` names a
/// category the snapshot does not have.
pub fn restore_plan(
    snapshot: &Path,
    pga: &Path,
    ids: &[IdentityRow],
    opts: &RestoreOpts,
) -> Result<RestorePlan> {
    let snap = open_lutris_ro(snapshot)?;
    let cur = open_lutris_ro(pga)?;
    plan_on(&snap, &cur, ids, opts).map_err(|e| db_err(pga, e))?
}

impl Writer {
    /// `cats restore ... --yes` (spec 4.8): the policy, then (when anything is missing) the first-write
    /// backup and a fresh snapshot (D47), then one `BEGIN IMMEDIATE` that makes the plan again on the
    /// live database, creates each missing category by name and inserts each missing link, and a
    /// read-back in a fresh connection. Under `Fixture` every game written must pass the policy's id rule,
    /// else nothing is written. Nothing is missing: no snapshot, no write. An `Err` means nothing was
    /// written to pga.db; once the transaction is committed the result is `Ok`, and a failed read-back
    /// is in [`CatsRestored::check_failed`] (Verification 2).
    pub fn restore(
        &self,
        snapshot: &Path,
        ids: &[IdentityRow],
        opts: &RestoreOpts,
    ) -> Result<CatsRestored> {
        self.policy.check_db(&self.paths.pga_path)?;
        let snap = open_lutris_ro(snapshot)?;
        let first = {
            let cur = self.open_ro()?;
            plan_on(&snap, &cur, ids, opts).map_err(self.wrap())??
        };
        for c in &first.categories {
            for l in &c.missing {
                self.policy.check_game(&self.paths.pga_path, l.game_id)?;
            }
        }
        if first.missing_links() == 0 {
            return Ok(CatsRestored {
                snapshot: None,
                plan: first,
                linked: 0,
                created: Vec::new(),
                check_failed: None,
            });
        }
        self.first_write_backup()?;
        let shot = snapshot_for_write(
            &self.paths.pga_path,
            &self.backups,
            (self.clock)(),
            "cats-restore",
            Some(snapshot),
        )?;
        let mut con = self.open_rw()?;
        let w = self.wrap();
        let tx = con
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(&w)?;
        let plan = plan_on(&snap, &tx, ids, opts).map_err(&w)??;
        for c in &plan.categories {
            for l in &c.missing {
                self.policy.check_game(&self.paths.pga_path, l.game_id)?;
            }
        }
        let mut linked = 0;
        let mut created = Vec::new();
        let mut written: Vec<(i64, i64, String)> = Vec::new();
        for c in plan.categories.iter().filter(|c| !c.missing.is_empty()) {
            let (cid, cname) = match &c.current {
                Some((id, name)) => (*id, name.clone()),
                None => {
                    let (id, name, found) = insert_or_adopt(&tx, &c.name).map_err(&w)?;
                    if found == Found::Created {
                        created.push((id, name.clone()));
                    }
                    (id, name)
                }
            };
            for l in &c.missing {
                linked += tx
                    .execute(
                        "INSERT INTO games_categories (game_id, category_id) SELECT ?1, ?2 \
                         WHERE NOT EXISTS (SELECT 1 FROM games_categories WHERE game_id = ?1 AND category_id = ?2)",
                        [l.game_id, cid],
                    )
                    .map_err(&w)?;
                written.push((l.game_id, cid, cname.clone()));
            }
        }
        tx.commit().map_err(&w)?;
        after_commit(&self.paths.pga_path);
        // committed: from here on nothing may be reported as "not written"
        let check_failed = self.read_back(&written).err();
        Ok(CatsRestored {
            snapshot: Some(shot),
            plan,
            linked,
            created,
            check_failed,
        })
    }

    /// The check after a committed restore: each written `(game, category id, category name)` is in pga.db
    /// now. `Err`: why not.
    fn read_back(&self, written: &[(i64, i64, String)]) -> std::result::Result<(), String> {
        let con = self.open_ro().map_err(|e| e.to_string())?;
        for (game, cid, cname) in written {
            let back: bool = con
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM categories WHERE id = ?2 AND name = ?3) \
                     AND EXISTS(SELECT 1 FROM games_categories WHERE game_id = ?1 AND category_id = ?2)",
                    rusqlite::params![game, cid, cname],
                    |r| r.get(0),
                )
                .map_err(|e| db_err(&self.paths.pga_path, e).to_string())?;
            if !back {
                return Err(format!(
                    "game {game} in category {cname:?} is not in pga.db after the write \
                     (changed outside the console)"
                ));
            }
        }
        Ok(())
    }
}

fn db_err(path: &Path, source: rusqlite::Error) -> Error {
    Error::Db {
        path: path.to_owned(),
        source,
    }
}

/// Open the SQLite file `path` read-only without writing anything beside it (the state.db `cats
/// restore` reads: spec 4.9 "never written"; L3-16, Verification 1). With neither `<path>-wal` nor
/// `<path>-journal` there the file is closed and is opened as immutable: a plain read-only open of a
/// closed WAL database leaves `-wal` and `-shm` files beside it. With one of them its owner has it
/// open (or stopped while writing), and the normal read-only open also reads the rows still in the
/// `-wal`. The caller names the file; lco-core does not choose to open state.db (F6).
pub fn open_read_only_quiet(path: &Path) -> rusqlite::Result<Connection> {
    let in_use = ["-wal", "-journal"].iter().any(|s| {
        let mut p = path.as_os_str().to_owned();
        p.push(s);
        Path::new(&p).exists()
    });
    let con = if in_use {
        Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?
    } else {
        Connection::open_with_flags(
            immutable_uri(path),
            OpenFlags::SQLITE_OPEN_READ_ONLY
                | OpenFlags::SQLITE_OPEN_URI
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?
    };
    con.busy_timeout(BUSY_TIMEOUT)?;
    Ok(con)
}

/// `file:<path>?mode=ro&immutable=1`, every byte of the path but `[A-Za-z0-9/._~-]` written as `%XX`.
fn immutable_uri(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut uri = String::from("file:");
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"/._~-".contains(&b) {
            uri.push(b as char);
        } else {
            uri.push_str(&format!("%{b:02X}"));
        }
    }
    uri.push_str("?mode=ro&immutable=1");
    uri
}

#[cfg(test)]
pub(crate) fn immutable_uri_for_test(path: &Path) -> String {
    immutable_uri(path)
}

/// Open a Lutris database read-only (never created) and check that it has Lutris's three tables.
fn open_lutris_ro(path: &Path) -> Result<Connection> {
    if !path.is_file() {
        return Err(Error::Other(format!("{}: no such file", path.display())));
    }
    let con = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| db_err(path, e))?;
    con.busy_timeout(BUSY_TIMEOUT)
        .map_err(|e| db_err(path, e))?;
    let n: i64 = con
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' \
             AND name IN ('games', 'categories', 'games_categories')",
            [],
            |r| r.get(0),
        )
        .map_err(|e| db_err(path, e))?;
    if n != 3 {
        return Err(Error::Other(format!(
            "{}: not a Lutris database (no games, categories and games_categories tables)",
            path.display()
        )));
    }
    Ok(con)
}

/// A game row as the witness needs it.
#[derive(Debug, Clone)]
struct GameRow {
    name: String,
    fingerprint: String,
    suffix: String,
}

fn games_of(con: &Connection) -> rusqlite::Result<BTreeMap<i64, GameRow>> {
    let mut st = con.prepare(
        "SELECT id, COALESCE(name, ''), COALESCE(slug, ''), COALESCE(configpath, ''), \
         COALESCE(service, ''), service_id FROM games",
    )?;
    let rows = st.query_map([], |r| {
        let (id, name, slug, configpath, service): (i64, String, String, String, String) =
            (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?);
        // service_id is stored as text or as an integer (as `library::read_games` reads it)
        let service_id = match r.get_ref(5)? {
            rusqlite::types::ValueRef::Integer(i) => i.to_string(),
            rusqlite::types::ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned(),
            _ => String::new(),
        };
        let fingerprint = lutris_fingerprint(&LutrisFingerprint {
            configpath: &configpath,
            service: &service,
            service_id: &service_id,
            slug: &slug,
            runner: "",
        });
        Ok((
            id,
            GameRow {
                name,
                fingerprint,
                suffix: detail_suffix(&configpath).to_string(),
            },
        ))
    })?;
    rows.collect()
}

/// Does a stored fingerprint name the game whose current fingerprint is `fp` and config suffix `suffix`?
/// The current form is equal; an older stored form carried the runner after the slug (`<fp>:<runner>`),
/// and the oldest one is `cfg:<config name>`, compared by its suffix.
fn fingerprint_matches(stored: &str, fp: &str, suffix: &str) -> bool {
    if let Some(name) = stored.strip_prefix("cfg:") {
        return !suffix.is_empty() && detail_suffix(name) == suffix;
    }
    stored == fp
        || stored
            .strip_prefix(fp)
            .is_some_and(|rest| rest.starts_with(':') && rest.len() > 1)
}

/// The config-suffix witness: `suffix_a` (a stored detail, cut again) is the snapshot row's `suffix_b`.
fn same_suffix(suffix_a: &str, suffix_b: &str) -> bool {
    !suffix_b.is_empty() && detail_suffix(suffix_a) == suffix_b
}

/// Rule 1 of 4.7, for a row or identity at the snapshot row's own id: fingerprint or suffix.
fn same_game(fp_a: &str, suffix_a: &str, fp_b: &str, suffix_b: &str) -> bool {
    fingerprint_matches(fp_a, fp_b, suffix_b) || same_suffix(suffix_a, suffix_b)
}

/// The current game of snapshot row `snap_id`, or why there is none, by the rules of 4.7 (Verification 2,
/// p4-lutris-v2-defects-1). Rule 1: one identity at `snap_id` with the row's fingerprint or config suffix.
/// Rule 2, when rule 1 finds none: exactly one identity with the row's fingerprint, the suffix only
/// breaking a tie. A suffix alone never counts across ids: Lutris names configs `<slug>-<timestamp>` and
/// one import batch (a Steam sync) gives all its games the same timestamp. The game at the chosen id now
/// must match the row by the same rule: fingerprint or suffix at `snap_id`, the fingerprint elsewhere.
fn map_game(
    snap_id: i64,
    s: &GameRow,
    ids: &[IdentityRow],
    current: &BTreeMap<i64, GameRow>,
) -> std::result::Result<(i64, String), SkipReason> {
    let by_fp = |i: &IdentityRow| fingerprint_matches(&i.fingerprint, &s.fingerprint, &s.suffix);
    let same_id: Vec<&IdentityRow> = ids
        .iter()
        .filter(|i| i.game_id == snap_id && (by_fp(i) || same_suffix(&i.suffix, &s.suffix)))
        .collect();
    let pick: &IdentityRow = match same_id.as_slice() {
        [one] => one,
        [_, _, ..] => return Err(SkipReason::Ambiguous(same_id.len())),
        [] => {
            let fits: Vec<&IdentityRow> = ids.iter().filter(|i| by_fp(i)).collect();
            match fits.as_slice() {
                [] => return Err(SkipReason::NoIdentity),
                [one] => one,
                many => {
                    let tie: Vec<&&IdentityRow> = many
                        .iter()
                        .filter(|i| same_suffix(&i.suffix, &s.suffix))
                        .collect();
                    match tie.as_slice() {
                        [one] => one,
                        _ => return Err(SkipReason::Ambiguous(many.len())),
                    }
                }
            }
        }
    };
    let same = |c: &GameRow| {
        if pick.game_id == snap_id {
            same_game(&c.fingerprint, &c.suffix, &s.fingerprint, &s.suffix)
        } else {
            fingerprint_matches(&c.fingerprint, &s.fingerprint, &s.suffix)
        }
    };
    match current.get(&pick.game_id) {
        None => Err(SkipReason::GameGone(pick.game_id)),
        Some(c) if same(c) => Ok((pick.game_id, c.name.clone())),
        Some(_) => Err(SkipReason::OtherGameAtId(pick.game_id)),
    }
}

/// The plan on two open connections (the outer error is SQLite's, the inner one a refusal of the
/// request).
fn plan_on(
    snap: &Connection,
    cur: &Connection,
    ids: &[IdentityRow],
    opts: &RestoreOpts,
) -> rusqlite::Result<Result<RestorePlan>> {
    let snap_cats = all_categories(snap)?;
    let chosen: Vec<(i64, String)> = match &opts.category {
        Some(want) => {
            let exact: Vec<_> = snap_cats
                .iter()
                .filter(|(_, n)| n == want)
                .cloned()
                .collect();
            if !exact.is_empty() {
                exact
            } else {
                let f = lco_base::fold(want);
                snap_cats
                    .iter()
                    .filter(|(_, n)| !reserved_pga_name(n) && lco_base::fold(n) == f)
                    .cloned()
                    .collect()
            }
        }
        None => snap_cats
            .iter()
            .filter(|(_, n)| !reserved_pga_name(n))
            .cloned()
            .collect(),
    };
    if let (Some(want), true) = (&opts.category, chosen.is_empty()) {
        return Ok(Err(Error::Other(format!(
            "the snapshot has no category {want:?}"
        ))));
    }
    let snap_games = games_of(snap)?;
    let cur_games = games_of(cur)?;
    let cur_cats = all_categories(cur)?;
    let cur_links: BTreeSet<(i64, i64)> = {
        let mut st = cur.prepare("SELECT game_id, category_id FROM games_categories")?;
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    let mut skipped: BTreeMap<i64, SkippedGame> = BTreeMap::new();
    let mut out = Vec::new();
    for (sid, sname) in &chosen {
        let members: BTreeSet<i64> = {
            let mut st = snap.prepare(
                "SELECT DISTINCT game_id FROM games_categories WHERE category_id = ?1 ORDER BY game_id",
            )?;
            st.query_map([sid], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?
        };
        if members.is_empty() {
            continue;
        }
        // the category now: exact name first, then the same fold (a reserved name only exactly)
        let current = cur_cats
            .iter()
            .find(|(_, n)| n == sname)
            .or_else(|| {
                let f = lco_base::fold(sname);
                cur_cats
                    .iter()
                    .find(|(_, n)| !reserved_pga_name(n) && lco_base::fold(n) == f)
            })
            .cloned();
        let mut cat = RestoreCategory {
            name: sname.clone(),
            current: current.clone(),
            missing: Vec::new(),
            present: 0,
            skipped: 0,
        };
        let mut seen = BTreeSet::new();
        for g in members {
            let Some(row) = snap_games.get(&g) else {
                // a link to a game the snapshot itself no longer has: nothing to match it by
                skipped.entry(g).or_insert_with(|| SkippedGame {
                    snapshot_game_id: g,
                    name: String::new(),
                    why: SkipReason::NoIdentity,
                });
                cat.skipped += 1;
                continue;
            };
            match map_game(g, row, ids, &cur_games) {
                Ok((now, name)) => {
                    let linked = current
                        .as_ref()
                        .is_some_and(|(cid, _)| cur_links.contains(&(now, *cid)));
                    if linked {
                        cat.present += 1;
                    } else if seen.insert(now) {
                        cat.missing.push(RestoreLink {
                            snapshot_game_id: g,
                            game_id: now,
                            name,
                        });
                    }
                }
                Err(why) => {
                    skipped.entry(g).or_insert_with(|| SkippedGame {
                        snapshot_game_id: g,
                        name: row.name.clone(),
                        why,
                    });
                    cat.skipped += 1;
                }
            }
        }
        out.push(cat);
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Ok(RestorePlan {
        categories: out,
        skipped: skipped.into_values().collect(),
    }))
}

/// [`fingerprint_matches`] for the tests of `write_tests.rs`.
#[cfg(test)]
pub(super) fn fingerprint_matches_for_test(stored: &str, fp: &str, suffix: &str) -> bool {
    fingerprint_matches(stored, fp, suffix)
}
