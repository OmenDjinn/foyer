//! The console's registry of categories, `console_category` (spec 4.1, 4.3, 4.5, D80), and its
//! reconcile against pga.db.
//!
//! pga.db is the truth for the categories it holds; Lutris deletes a category with no games on every
//! sidebar refresh, so an empty one lives only here. Rules name a category by this registry's id,
//! never by name (D46); `console_category.id` is `AUTOINCREMENT`, so an id is never reused (D78).
//!
//! * [`reconcile_categories`] is the pure function of 4.5: pga.db's categories (with their members'
//!   game keys), the registry rows, whether this load may write at all, and the time, give the
//!   actions to apply ([`StateDb::apply_reconcile`]). Each row of the 4.5 tables is one branch.
//! * The registry side of the category writes of 4.3 (create, the id and exact text a pga write
//!   found, the last member removed, rename, merge, delete with its 10 s Undo, the tab pin) are
//!   [`StateDb`] methods here; the pga side is `lco_core::categories` (lutris row), which never opens
//!   state.db.

use crate::names::{
    NameError, NameKind, RuleIdMap, check_name, free_fold, name_fold, normalize_name, twin_base,
};
use crate::{Error, Result, StateDb};
use rusqlite::{OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// `attention`: the name folds like another category's; `name_fold` carries a suffix.
pub const ATTN_TWIN: &str = "twin-name";
/// `attention`: the pga row is gone (deleted or emptied in Lutris, or its id now names another
/// category). No tab, ignored by the create check, deleted after [`GONE_LOADS`] loads and
/// [`GONE_SECS`], whichever is later.
pub const ATTN_GONE: &str = "gone-in-lutris";
/// `attention`: renamed in Lutris with few members in common ("Renamed or replaced in Lutris").
pub const ATTN_MAYBE_RENAMED: &str = "maybe-renamed";
/// `attention`: deleted in the console, inside its 10 s Undo (4.3). Reconcile skips the row.
pub const ATTN_DELETED: &str = "deleted";

/// Consecutive loads a gone row waits before it is deleted.
pub const GONE_LOADS: i64 = 2;
/// Seconds a gone row waits before it is deleted (7 days).
pub const GONE_SECS: i64 = 7 * 86_400;
/// Member overlap (Jaccard) from which a name change in Lutris is a rename.
pub const RENAME_OVERLAP: f64 = 0.5;
/// The mass-vanish guard: at least this many linked rows gone in one load ...
pub const MASS_VANISH_MIN: usize = 3;
/// The toast of the mass-vanish guard.
pub const MASS_VANISH_TOAST: &str =
    "Lutris shows far fewer categories than before. Nothing was changed.";
/// The stable-set rule of the mass-vanish guard (4.5; review 1 of the build, p4-rv1-safety-3): a vanish is
/// accepted once the same set of pga category ids has been seen on this many loads in a row ...
pub const MASS_VANISH_STABLE_LOADS: i64 = 3;
/// ... and the first of them is at least this many seconds old (24 h).
pub const MASS_VANISH_STABLE_SECS: i64 = 86_400;
/// kv key of the stable-set rule: `<hash of the sorted ids> <loads> <first seen>`, removed by any load that
/// is not a mass vanish.
pub const MASS_VANISH_KV: &str = "category.mass_vanish";

/// One `console_category` row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsoleCategory {
    pub id: i64,
    /// As shown: D19-normalised (NFC).
    pub name: String,
    /// The exact `categories.name` text in pga.db (may be NFD); `None` when not in pga.db.
    pub lutris_name: Option<String>,
    /// The duplicate check: `fold(name)`, or with a suffix for a twin (`cafe#12`, ` (<id>)`; then
    /// `-2`, `-3` when a real name already folds to that).
    pub name_fold: String,
    /// `categories.id` in pga.db, when linked.
    pub lutris_id: Option<i64>,
    /// `console` (made here) or `lutris` (found in pga.db).
    pub origin: String,
    /// On the tab strip; set when the row is made, then only by `collection.pin` (D80).
    pub pinned: bool,
    pub last_count: i64,
    /// The member game keys at the last load (the overlap test of 4.5).
    pub member_keys: Vec<String>,
    pub gone_loads: i64,
    pub gone_since: Option<i64>,
    /// '' or one of [`ATTN_TWIN`], [`ATTN_GONE`], [`ATTN_MAYBE_RENAMED`], [`ATTN_DELETED`].
    pub attention: String,
    pub created_at: i64,
}

impl ConsoleCategory {
    /// Gone in Lutris or deleted in its Undo window: no tab, no page, no duplicate check, and a rule
    /// that names it shows a `missing` node (5.6).
    pub fn is_gone(&self) -> bool {
        self.attention == ATTN_GONE || self.attention == ATTN_DELETED
    }
    /// Has a tab: pinned and not gone (4.5: a `gone-in-lutris` row has no tab).
    pub fn on_strip(&self) -> bool {
        self.pinned && !self.is_gone()
    }
    /// A rule that names this id matches through it (it is not a `missing` node).
    pub fn rule_target(&self) -> bool {
        !self.is_gone()
    }
}

/// One category as pga.db has it in this load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PgaCategory {
    /// `categories.id`.
    pub id: i64,
    /// The exact `categories.name` text.
    pub name: String,
    /// The `game_key`s of its members (games without a key are left out by the caller).
    pub members: Vec<String>,
}

/// The input of [`reconcile_categories`].
#[derive(Debug, Clone, Copy)]
pub struct ReconcileInput<'a> {
    /// pga.db's categories; `None` when the read failed or pga.db has no `categories` table.
    pub pga: Option<&'a [PgaCategory]>,
    /// Every `console_category` row.
    pub registry: &'a [ConsoleCategory],
    /// D70: the world was loaded from a Lutris folder (not demo data) and the identity
    /// `check_signature` accepted this pga.db root in this load.
    pub accepted: bool,
    /// The identity scan of this load saw a mass reuse (4.7 (c): `identity::mass_reuse`).
    pub mass_reuse: bool,
    /// Unix seconds.
    pub now: i64,
}

/// One change of the registry.
#[derive(Debug, Clone, PartialEq)]
pub enum CategoryAction {
    /// A pga category with no registry row: `origin = 'lutris'`, pinned (D80).
    Create {
        name: String,
        lutris_name: String,
        name_fold: String,
        lutris_id: i64,
        members: Vec<String>,
        attention: String,
    },
    /// Same id and exact name: counts and members; a gone mark is cleared.
    Seen {
        id: i64,
        members: Vec<String>,
        clear_gone: bool,
    },
    /// Same id, another name: renamed in Lutris (`attention` '' or [`ATTN_TWIN`]) or unsure
    /// ([`ATTN_MAYBE_RENAMED`]); the row keeps its id, so rules keep matching.
    Rename {
        id: i64,
        name: String,
        lutris_name: String,
        name_fold: String,
        attention: String,
        members: Vec<String>,
    },
    /// The id now names another category: the old row lets go of it (`lutris_id = NULL`), is marked
    /// gone (`gone_loads = 1`, `gone_since` = now; a row already gone keeps both) and keeps
    /// `last_count`; a `Link` or a `Create` for the pga row follows.
    Detach { id: i64 },
    /// Lutris pruned an empty category: the row stays, pending, `lutris_id = NULL`.
    Pending { id: i64 },
    /// Gone in Lutris this load: marked, never deleted in one load.
    Gone {
        id: i64,
        gone_loads: i64,
        gone_since: i64,
    },
    /// Gone for [`GONE_LOADS`] loads and [`GONE_SECS`]: removed.
    Delete { id: i64, name: String },
    /// A registry row without a pga row meets a pga category of its fold: linked to it.
    Link {
        id: i64,
        lutris_id: i64,
        lutris_name: String,
        members: Vec<String>,
    },
}

/// Why a reconcile did nothing (4.5 guards, 4.7 (c)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skip {
    /// pga.db could not be read, or it has no `categories` table.
    ReadFailed,
    /// Not a real, accepted library (D70).
    NotAccepted,
    /// The identity scan saw a mass reuse (4.7 (c)).
    MassReuse,
    /// More than half of the linked rows, and at least [`MASS_VANISH_MIN`], vanished in this load.
    /// Both counts leave out rows already marked gone in an earlier load.
    MassVanish { vanished: usize, linked: usize },
}

/// The result of [`reconcile_categories`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reconcile {
    pub actions: Vec<CategoryAction>,
    pub skipped: Option<Skip>,
    /// At most one toast per load: the mass-vanish line, or the summary of deleted rows.
    pub toast: Option<String>,
}

/// Lutris's own reserved category names (`L/database/categories.py` `is_reserved_category`: empty,
/// a leading dot, `all`, `favorite`): never registry rows.
pub fn is_lutris_reserved(name: &str) -> bool {
    name.is_empty() || name.starts_with('.') || name == "all" || name == "favorite"
}

/// Jaccard overlap of two member sets: shared members divided by all members; 0 when both are empty.
pub fn overlap(old: &[String], new: &[String]) -> f64 {
    let a: HashSet<&str> = old.iter().map(String::as_str).collect();
    let b: HashSet<&str> = new.iter().map(String::as_str).collect();
    let union = a.union(&b).count();
    if union == 0 {
        return 0.0;
    }
    a.intersection(&b).count() as f64 / union as f64
}

/// The summary toast of the rows deleted in one load.
pub fn deleted_toast(names: &[String]) -> Option<String> {
    match names.len() {
        0 => None,
        1 => Some(format!("1 category was deleted in Lutris: {}", names[0])),
        n => Some(format!(
            "{n} categories were deleted in Lutris: {}",
            names.join(", ")
        )),
    }
}

/// The set of pga category ids of one load (reserved names left out) as a short stable text: FNV-1a over
/// the sorted ids, so the kv row stays small and the same set always gives the same text.
fn pga_set_hash(pga: &[PgaCategory]) -> String {
    let mut ids: Vec<i64> = pga
        .iter()
        .filter(|p| !is_lutris_reserved(&p.name))
        .map(|p| p.id)
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in ids.iter().flat_map(|i| i.to_le_bytes()) {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}:{}", ids.len())
}

/// The stable-set rule: given the kept count (`<set> <loads> <first seen>`) and this load's set, whether the
/// vanish is accepted now, and the count to keep. Another set, or no or a damaged count, starts at 1.
fn stable_set(kept: Option<&str>, set: &str, now: i64) -> (bool, String) {
    let parsed = kept.and_then(|k| {
        let mut it = k.split(' ');
        let (s, n, t) = (it.next()?, it.next()?, it.next()?);
        Some((s.to_owned(), n.parse::<i64>().ok()?, t.parse::<i64>().ok()?))
    });
    let (loads, first) = match parsed {
        Some((s, n, t)) if s == set && t <= now => (n.saturating_add(1), t),
        _ => (1, now),
    };
    let stable = loads >= MASS_VANISH_STABLE_LOADS && now - first >= MASS_VANISH_STABLE_SECS;
    (stable, format!("{set} {loads} {first}"))
}

/// The 4.5 reconcile, a pure function: what to change in the registry after a load.
///
/// Guards first (nothing done, nothing said, except the mass-vanish toast): not accepted, the
/// read failed, a mass reuse, or a mass vanish (counted over the rows that were in pga.db at the
/// last load: linked and not already gone). Then per pga category (reserved names skipped): the
/// row with its id (same name: [`CategoryAction::Seen`]; another name: rename, unsure or reuse by
/// member overlap; one row per id, any other holder is detached), else (or after a reuse detached
/// the holder) a registry row of the same name with no live pga row ([`CategoryAction::Link`], most
/// members in common first), else a new row ([`CategoryAction::Create`], a fold twin gets
/// `#<lutris id>`, or the first free `-2`, `-3` after it). Then per registry row whose pga row is
/// gone: pending when it was empty, else marked gone and deleted only after two loads and 7 days,
/// whichever is later. Rows in their delete Undo window are never touched; `pinned` is never
/// changed.
pub fn reconcile_categories(input: &ReconcileInput) -> Reconcile {
    reconcile_guarded(input, true)
}

/// [`reconcile_categories`]; `mass_guard` false once the stable-set rule accepted a mass vanish.
fn reconcile_guarded(input: &ReconcileInput, mass_guard: bool) -> Reconcile {
    let skip = |s: Skip, toast: Option<String>| Reconcile {
        actions: Vec::new(),
        skipped: Some(s),
        toast,
    };
    if !input.accepted {
        return skip(Skip::NotAccepted, None);
    }
    let Some(pga) = input.pga else {
        return skip(Skip::ReadFailed, None);
    };
    if input.mass_reuse {
        return skip(Skip::MassReuse, None);
    }
    let rows: Vec<&ConsoleCategory> = input
        .registry
        .iter()
        .filter(|r| r.attention != ATTN_DELETED)
        .collect();
    let mut pga: Vec<&PgaCategory> = pga
        .iter()
        .filter(|p| !is_lutris_reserved(&p.name))
        .collect();
    pga.sort_by_key(|p| p.id);
    let pga_ids: HashSet<i64> = pga.iter().map(|p| p.id).collect();
    // "vanished in one load": only the rows that were in pga.db at the last load count. A gone row
    // keeps its lutris_id (DA-25) and must not be counted again at every later load
    let was_live: Vec<&ConsoleCategory> = rows
        .iter()
        .copied()
        .filter(|r| r.lutris_id.is_some() && r.attention != ATTN_GONE)
        .collect();
    let linked = was_live.len();
    let vanished = was_live
        .iter()
        .filter(|r| r.lutris_id.is_some_and(|id| !pga_ids.contains(&id)))
        .count();
    if mass_guard && vanished >= MASS_VANISH_MIN && vanished * 2 > linked {
        return skip(
            Skip::MassVanish { vanished, linked },
            Some(MASS_VANISH_TOAST.to_owned()),
        );
    }

    let mut actions = Vec::new();
    // every fold the registry holds after this load (deleted rows keep theirs until purged)
    let mut folds: HashSet<String> = input.registry.iter().map(|r| r.name_fold.clone()).collect();
    // the rows that hold each Lutris id: one, unless an older build or a stale registry left two
    let mut holders: HashMap<i64, Vec<&ConsoleCategory>> = HashMap::new();
    for r in &rows {
        if let Some(l) = r.lutris_id {
            holders.entry(l).or_default().push(*r);
        }
    }
    let mut done: HashSet<i64> = HashSet::new(); // registry ids handled in the pga pass
    // a fold for a row: the plain fold when no other row holds it, else the suffix of a twin
    let mut fold_for = |name: &str, lutris_id: i64, own: Option<&str>| -> (String, String) {
        let f = name_fold(name);
        if own == Some(f.as_str()) || !folds.contains(&f) {
            folds.insert(f.clone());
            return (f, String::new());
        }
        let s = free_fold(format!("{f}#{lutris_id}"), |c| {
            own != Some(c) && folds.contains(c)
        });
        folds.insert(s.clone());
        (s, ATTN_TWIN.to_owned())
    };
    let mut creates: Vec<&PgaCategory> = Vec::new();
    for p in &pga {
        if let Some(hs) = holders.get(&p.id) {
            // one row per id: a live row with the exact pga text first, then the lowest id; any
            // other holder lost its pga row to a reused id and lets go of it
            let r = *hs
                .iter()
                .min_by_key(|r| {
                    (
                        r.attention == ATTN_GONE,
                        r.lutris_name.as_deref() != Some(p.name.as_str()),
                        r.id,
                    )
                })
                .expect("a holder");
            for x in hs.iter().filter(|x| x.id != r.id) {
                done.insert(x.id);
                actions.push(CategoryAction::Detach { id: x.id });
            }
            done.insert(r.id);
            if r.lutris_name.as_deref() == Some(p.name.as_str()) {
                actions.push(CategoryAction::Seen {
                    id: r.id,
                    members: p.members.clone(),
                    clear_gone: r.attention == ATTN_GONE || r.gone_loads > 0,
                });
                continue;
            }
            let o = overlap(&r.member_keys, &p.members);
            if o > 0.0 {
                let (name_fold, twin) =
                    fold_for(&normalize_name(&p.name), p.id, Some(&r.name_fold));
                let attention = if o >= RENAME_OVERLAP {
                    twin
                } else {
                    ATTN_MAYBE_RENAMED.to_owned()
                };
                actions.push(CategoryAction::Rename {
                    id: r.id,
                    name: normalize_name(&p.name),
                    lutris_name: p.name.clone(),
                    name_fold,
                    attention,
                    members: p.members.clone(),
                });
                continue;
            }
            // no shared member (or the old row had none): another category reused the id. The old
            // row lets go of it; the pga row is then matched like one that no row holds
            actions.push(CategoryAction::Detach { id: r.id });
        }
        // no row holds this id: a row of the same name whose own pga row is not live takes it (the
        // name, not the stored fold, which may carry a twin suffix); most members in common first
        let f = name_fold(&normalize_name(&p.name));
        let free = rows
            .iter()
            .copied()
            .filter(|r| {
                !done.contains(&r.id)
                    && name_fold(&r.name) == f
                    && r.lutris_id.is_none_or(|id| !pga_ids.contains(&id))
            })
            .max_by(|a, b| {
                overlap(&a.member_keys, &p.members)
                    .total_cmp(&overlap(&b.member_keys, &p.members))
                    .then(b.id.cmp(&a.id))
            });
        if let Some(r) = free {
            done.insert(r.id);
            actions.push(CategoryAction::Link {
                id: r.id,
                lutris_id: p.id,
                lutris_name: p.name.clone(),
                members: p.members.clone(),
            });
        } else if input
            .registry
            .iter()
            .any(|r| r.attention == ATTN_DELETED && name_fold(&r.name) == f)
        {
            // deleted in the console moments ago and its Undo has re-made the pga row: the Undo
            // links the deleted row to it (4.3); a second row for it is never made
            continue;
        } else {
            creates.push(p);
        }
    }
    for p in creates {
        let name = normalize_name(&p.name);
        let (name_fold, attention) = fold_for(&name, p.id, None);
        actions.push(CategoryAction::Create {
            name,
            lutris_name: p.name.clone(),
            name_fold,
            lutris_id: p.id,
            members: p.members.clone(),
            attention,
        });
    }
    // registry rows whose pga row is not there
    let mut deleted = Vec::new();
    for r in &rows {
        if done.contains(&r.id) {
            continue; // seen, renamed, linked or detached (marked by its Detach) this load
        }
        let gone_now = match r.lutris_id {
            Some(id) => !pga_ids.contains(&id),
            None => r.attention == ATTN_GONE,
        };
        if !gone_now {
            continue; // a pending console category: nothing to do
        }
        if r.lutris_id.is_some() && r.last_count == 0 {
            actions.push(CategoryAction::Pending { id: r.id });
            continue;
        }
        if r.last_count == 0 && r.attention != ATTN_GONE {
            continue;
        }
        let gone_loads = r.gone_loads + 1;
        let gone_since = r.gone_since.unwrap_or(input.now);
        if gone_loads >= GONE_LOADS && input.now - gone_since >= GONE_SECS {
            deleted.push(r.name.clone());
            actions.push(CategoryAction::Delete {
                id: r.id,
                name: r.name.clone(),
            });
        } else {
            actions.push(CategoryAction::Gone {
                id: r.id,
                gone_loads,
                gone_since,
            });
        }
    }
    Reconcile {
        actions,
        skipped: None,
        toast: deleted_toast(&deleted),
    }
}

/// One row per Lutris id. `lutris_id` is about to be stored on row `keep`: any other row that still
/// holds it lost its pga row (`categories.id` has no AUTOINCREMENT, so Lutris gives a deleted
/// category's id to the next one), so it lets go of the id and is marked gone. A row already gone
/// keeps its count and clock; any other starts counting at the next load.
fn release_lutris_id(tx: &Transaction<'_>, lutris_id: i64, keep: i64) -> Result<()> {
    tx.execute(
        "UPDATE console_category SET lutris_id=NULL, lutris_name=NULL, attention=?3
         WHERE lutris_id=?1 AND id<>?2",
        params![lutris_id, keep, ATTN_GONE],
    )?;
    Ok(())
}

/// A UNIQUE failure on `name_fold` (a gone or deleted row still holds the fold) is a duplicate name.
fn dup_fold(e: rusqlite::Error) -> Error {
    match e {
        rusqlite::Error::SqliteFailure(ref x, _)
            if x.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            Error::Name {
                kind: NameKind::Category,
                error: NameError::Duplicate,
            }
        }
        other => other.into(),
    }
}

fn dup_name() -> Error {
    Error::Name {
        kind: NameKind::Category,
        error: NameError::Duplicate,
    }
}

/// Make `fold` free for row `keep` (`None`: a new row) before it is written there (4.3, DA-41). A row
/// that holds it in `name_fold` moves to the next free suffix of its own ([`twin_base`],
/// [`free_fold`]) and keeps its mark: a gone row of the same name (its name is free, 4.3), or any row
/// whose stored fold is a twin suffix that a real name now has (a category named `x#5`). A deleted row
/// of the same name (its 10 s Undo) or a live row of the same name refuses: a duplicate.
fn move_fold_holder(tx: &Transaction<'_>, fold: &str, keep: Option<i64>) -> Result<()> {
    let holder: Option<(i64, String, Option<i64>, String)> = tx
        .query_row(
            "SELECT id, name, lutris_id, attention FROM console_category
             WHERE name_fold=?1 AND id IS NOT ?2",
            params![fold, keep],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((id, name, lutris_id, attention)) = holder else {
        return Ok(());
    };
    let own = name_fold(&name);
    if own == fold && attention != ATTN_GONE {
        return Err(dup_name());
    }
    let taken: HashSet<String> = {
        let mut st = tx.prepare("SELECT name_fold FROM console_category")?;
        st.query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    let moved = free_fold(twin_base(&own, lutris_id, id), |c| {
        c == fold || taken.contains(c)
    });
    tx.execute(
        "UPDATE console_category SET name_fold=?2 WHERE id=?1",
        params![id, moved],
    )?;
    Ok(())
}

/// Keep the twin marks true after a row left, was renamed or came back (4.5, DA-42). In id order,
/// every row that is not gone or deleted and whose stored fold is not the fold of its name: when no
/// row holds that plain fold any more (the other twin was deleted, purged, merged or renamed), it takes
/// it back and loses `twin-name`; else, with no other mark (a gone row that came back), it is marked
/// `twin-name`. A `twin-name` row with its plain fold loses the mark.
fn settle_twins(tx: &Transaction<'_>) -> Result<()> {
    let rows: Vec<(i64, String, String, String)> = {
        let mut st =
            tx.prepare("SELECT id, name, name_fold, attention FROM console_category ORDER BY id")?;
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    let mut held: HashSet<String> = rows.iter().map(|r| r.2.clone()).collect();
    for (id, name, stored, attention) in rows {
        if attention == ATTN_GONE || attention == ATTN_DELETED {
            continue;
        }
        let plain = name_fold(&name);
        if stored == plain {
            if attention == ATTN_TWIN {
                tx.execute("UPDATE console_category SET attention='' WHERE id=?1", [id])?;
            }
        } else if !held.contains(&plain) {
            tx.execute(
                "UPDATE console_category SET name_fold=?2,
                     attention=CASE WHEN attention=?3 THEN '' ELSE attention END
                 WHERE id=?1",
                params![id, plain, ATTN_TWIN],
            )?;
            held.remove(&stored);
            held.insert(plain);
        } else if attention.is_empty() {
            tx.execute(
                "UPDATE console_category SET attention=?2 WHERE id=?1",
                params![id, ATTN_TWIN],
            )?;
        }
    }
    Ok(())
}

macro_rules! cat_cols {
    () => {
        "id, name, lutris_name, name_fold, lutris_id, origin, pinned, last_count,
    member_keys, gone_loads, gone_since, attention, created_at"
    };
}

fn cat_row(r: &rusqlite::Row) -> rusqlite::Result<ConsoleCategory> {
    let keys: String = r.get(8)?;
    Ok(ConsoleCategory {
        id: r.get(0)?,
        name: r.get(1)?,
        lutris_name: r.get(2)?,
        name_fold: r.get(3)?,
        lutris_id: r.get(4)?,
        origin: r.get(5)?,
        pinned: r.get::<_, i64>(6)? != 0,
        last_count: r.get(7)?,
        member_keys: keys.lines().map(str::to_owned).collect(),
        gone_loads: r.get(9)?,
        gone_since: r.get(10)?,
        attention: r.get(11)?,
        created_at: r.get(12)?,
    })
}

fn keys_text(members: &[String]) -> String {
    let mut v: Vec<&str> = members.iter().map(String::as_str).collect();
    v.sort_unstable();
    v.dedup();
    v.join("\n")
}

/// What [`StateDb::create_console_category`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategoryCreated {
    /// A new row.
    New(i64),
    /// A `gone-in-lutris` row of the same fold came back in place (same id, so rules match again).
    Revived(i64),
    /// A `deleted` row of the same fold was purged (its Undo is cancelled) and a new row made.
    ReplacedDeleted { purged: i64, id: i64 },
    /// A `deleted` row of the same fold was purged (its Undo is cancelled) and a `gone-in-lutris` row
    /// of the fold came back in place.
    RevivedAfterPurge { purged: i64, id: i64 },
}

impl CategoryCreated {
    pub fn id(self) -> i64 {
        match self {
            CategoryCreated::New(id)
            | CategoryCreated::Revived(id)
            | CategoryCreated::ReplacedDeleted { id, .. }
            | CategoryCreated::RevivedAfterPurge { id, .. } => id,
        }
    }
}

/// A category deleted in the console, for its 10 s Undo (4.3): the whole row as it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryUndo {
    pub row: ConsoleCategory,
}

impl StateDb {
    /// Every registry row, by name (gone and deleted ones too: the Categories page lists a gone row
    /// as "gone in Lutris"; [`ConsoleCategory::on_strip`] says which have a tab).
    pub fn console_categories(&self) -> Result<Vec<ConsoleCategory>> {
        let mut st = self.conn.prepare(concat!(
            "SELECT ",
            cat_cols!(),
            " FROM console_category ORDER BY name_fold, id"
        ))?;
        Ok(st
            .query_map([], cat_row)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn console_category(&self, id: i64) -> Result<Option<ConsoleCategory>> {
        Ok(self
            .conn
            .query_row(
                concat!("SELECT ", cat_cols!(), " FROM console_category WHERE id=?1"),
                [id],
                cat_row,
            )
            .optional()?)
    }

    /// Apply a [`Reconcile`] in one transaction. Nothing is written for a skipped one.
    pub fn apply_reconcile(&self, rec: &Reconcile, now: i64) -> Result<()> {
        if rec.skipped.is_some() || rec.actions.is_empty() {
            return Ok(());
        }
        let tx = self.write_tx()?;
        for a in &rec.actions {
            match a {
                CategoryAction::Create {
                    name,
                    lutris_name,
                    name_fold,
                    lutris_id,
                    members,
                    attention,
                } => {
                    tx.execute(
                        "INSERT INTO console_category (name, lutris_name, name_fold, lutris_id, origin,
                             last_count, member_keys, attention, created_at)
                         VALUES (?1, ?2, ?3, ?4, 'lutris', ?5, ?6, ?7, ?8)",
                        params![
                            name,
                            lutris_name,
                            name_fold,
                            lutris_id,
                            members.len() as i64,
                            keys_text(members),
                            attention,
                            now
                        ],
                    )?;
                }
                CategoryAction::Seen {
                    id,
                    members,
                    clear_gone,
                } => {
                    tx.execute(
                        "UPDATE console_category SET last_count=?2, member_keys=?3 WHERE id=?1",
                        params![id, members.len() as i64, keys_text(members)],
                    )?;
                    if *clear_gone {
                        tx.execute(
                            "UPDATE console_category SET gone_loads=0, gone_since=NULL,
                                 attention=CASE WHEN attention=?2 THEN '' ELSE attention END
                             WHERE id=?1",
                            params![id, ATTN_GONE],
                        )?;
                    }
                }
                CategoryAction::Rename {
                    id,
                    name,
                    lutris_name,
                    name_fold,
                    attention,
                    members,
                } => {
                    tx.execute(
                        "UPDATE console_category SET name=?2, lutris_name=?3, name_fold=?4, attention=?5,
                             last_count=?6, member_keys=?7, gone_loads=0, gone_since=NULL
                         WHERE id=?1",
                        params![
                            id,
                            name,
                            lutris_name,
                            name_fold,
                            attention,
                            members.len() as i64,
                            keys_text(members)
                        ],
                    )?;
                }
                CategoryAction::Detach { id } => {
                    // a row already gone keeps its count and clock (deleted 7 days after its first
                    // missed load, not after the reuse)
                    tx.execute(
                        "UPDATE console_category SET lutris_id=NULL, lutris_name=NULL,
                             gone_loads=CASE WHEN attention=?2 THEN MAX(gone_loads, 1) ELSE 1 END,
                             gone_since=CASE WHEN attention=?2 THEN COALESCE(gone_since, ?3) ELSE ?3 END,
                             attention=?2
                         WHERE id=?1",
                        params![id, ATTN_GONE, now],
                    )?;
                }
                CategoryAction::Pending { id } => {
                    tx.execute(
                        "UPDATE console_category SET lutris_id=NULL, lutris_name=NULL WHERE id=?1",
                        [id],
                    )?;
                }
                CategoryAction::Gone {
                    id,
                    gone_loads,
                    gone_since,
                } => {
                    tx.execute(
                        "UPDATE console_category SET attention=?2, gone_loads=?3, gone_since=?4 WHERE id=?1",
                        params![id, ATTN_GONE, gone_loads, gone_since],
                    )?;
                }
                CategoryAction::Delete { id, .. } => {
                    tx.execute("DELETE FROM console_category WHERE id=?1", [id])?;
                }
                CategoryAction::Link {
                    id,
                    lutris_id,
                    lutris_name,
                    members,
                } => {
                    tx.execute(
                        "UPDATE console_category SET lutris_id=?2, lutris_name=?3, last_count=?4,
                             member_keys=?5, gone_loads=0, gone_since=NULL,
                             attention=CASE WHEN attention=?6 THEN '' ELSE attention END
                         WHERE id=?1",
                        params![
                            id,
                            lutris_id,
                            lutris_name,
                            members.len() as i64,
                            keys_text(members),
                            ATTN_GONE
                        ],
                    )?;
                }
            }
        }
        settle_twins(&tx)?;
        tx.commit()?;
        Ok(())
    }

    /// Read the registry, reconcile it with `pga` ([`reconcile_categories`]) and apply the result.
    /// Returns it for the toast.
    ///
    /// The stable-set rule of the mass-vanish guard (4.5; p4-rv1-safety-3): while the guard holds, the set
    /// of pga category ids of each load is counted in kv [`MASS_VANISH_KV`]; once the same set has been
    /// seen on [`MASS_VANISH_STABLE_LOADS`] loads in a row and the first of them is
    /// [`MASS_VANISH_STABLE_SECS`] old, the vanish is accepted and reconciled as usual (the vanished rows
    /// are only marked gone, and deleted on their own clock). Any load that is not a mass vanish removes
    /// the count. A read-only file keeps no count (and accepts nothing).
    pub fn reconcile_console_categories(
        &self,
        pga: Option<&[PgaCategory]>,
        accepted: bool,
        mass_reuse: bool,
        now: i64,
    ) -> Result<Reconcile> {
        let registry = self.console_categories()?;
        let input = ReconcileInput {
            pga,
            registry: &registry,
            accepted,
            mass_reuse,
            now,
        };
        let mut rec = reconcile_categories(&input);
        let kept = self.kv_get(MASS_VANISH_KV)?;
        match (rec.skipped, pga) {
            (Some(Skip::MassVanish { .. }), Some(pga)) if !self.is_read_only() => {
                let (stable, count) = stable_set(kept.as_deref(), &pga_set_hash(pga), now);
                if stable {
                    tracing::info!(
                        "the categories that vanished from Lutris are accepted: {count}"
                    );
                    rec = reconcile_guarded(&input, false);
                    self.kv_del(MASS_VANISH_KV)?;
                } else {
                    self.kv_set(MASS_VANISH_KV, &count)?;
                }
            }
            (Some(Skip::MassVanish { .. }), _) => {}
            _ if kept.is_some() && !self.is_read_only() => self.kv_del(MASS_VANISH_KV)?,
            _ => {}
        }
        self.apply_reconcile(&rec, now)?;
        Ok(rec)
    }

    fn kv_del(&self, key: &str) -> Result<()> {
        self.writable()?;
        self.conn.execute("DELETE FROM kv WHERE key=?1", [key])?;
        Ok(())
    }

    /// The registry half of "Create (empty)" (4.3): a new row (`origin = 'console'`, pinned). The name
    /// goes through D19 against the live rows (`gone-in-lutris` and `deleted` rows are ignored);
    /// `builtin` are the built-in tab titles. The pga half of the check (no fold twin among
    /// `categories.name`) is `lco_core::categories::plan_create`, which the caller runs first. A
    /// `deleted` row of the same fold is purged first (its Undo is cancelled); then a `gone-in-lutris`
    /// row of the same fold is revived in place (the one that holds the plain fold first, else the
    /// lowest id). Any other row that holds the fold (a gone twin, or a twin whose suffix is this very
    /// name, `x#5`) moves to its next free suffix (DA-41).
    pub fn create_console_category(
        &self,
        name: &str,
        builtin: &[&str],
        now: i64,
    ) -> Result<CategoryCreated> {
        let rows = self.console_categories()?;
        let taken: Vec<String> = rows
            .iter()
            .filter(|r| !r.is_gone())
            .map(|r| name_fold(&r.name))
            .collect();
        let name = check_name(
            name,
            NameKind::Category,
            taken.iter().map(String::as_str),
            builtin,
        )
        .map_err(|error| Error::Name {
            kind: NameKind::Category,
            error,
        })?;
        let f = name_fold(&name);
        let same = |a: &str| -> Vec<&ConsoleCategory> {
            rows.iter()
                .filter(|r| r.attention == a && name_fold(&r.name) == f)
                .collect()
        };
        let tx = self.write_tx()?;
        // a deleted row of the name is purged first, on both paths (4.3)
        let purged = same(ATTN_DELETED).iter().map(|r| r.id).min();
        for r in same(ATTN_DELETED) {
            tx.execute("DELETE FROM console_category WHERE id=?1", [r.id])?;
        }
        let revive = same(ATTN_GONE)
            .into_iter()
            .min_by_key(|r| (r.name_fold != f, r.id))
            .map(|r| r.id);
        move_fold_holder(&tx, &f, revive)?;
        let out = if let Some(id) = revive {
            tx.execute(
                "UPDATE console_category SET name=?2, name_fold=?3, origin='console', pinned=1,
                     attention='', gone_loads=0, gone_since=NULL, lutris_id=NULL, lutris_name=NULL,
                     last_count=0, member_keys=''
                 WHERE id=?1",
                params![id, name, f],
            )
            .map_err(dup_fold)?;
            match purged {
                Some(p) => CategoryCreated::RevivedAfterPurge { purged: p, id },
                None => CategoryCreated::Revived(id),
            }
        } else {
            tx.execute(
                "INSERT INTO console_category (name, name_fold, origin, pinned, created_at)
                 VALUES (?1, ?2, 'console', 1, ?3)",
                params![name, f, now],
            )
            .map_err(dup_fold)?;
            let id = tx.last_insert_rowid();
            match purged {
                Some(p) => CategoryCreated::ReplacedDeleted { purged: p, id },
                None => CategoryCreated::New(id),
            }
        };
        tx.commit()?;
        Ok(out)
    }

    /// After a pga write found or made the category (`lco_core::categories::Added`, a merge target):
    /// store its id and exact text (D61). A gone mark is cleared. Another row that still holds the id
    /// with another text, or is gone, lets go of it and is marked gone (Lutris reuses the id of a
    /// deleted category). A live row that holds the id with this very text is that category's own row
    /// (a fold twin found by the fold, 4.5: twins are never merged): refused with
    /// `Error::Invalid("Lutris category <lutris id> is held by category <id>")`, nothing written
    /// (DA-44).
    pub fn set_category_lutris(&self, id: i64, lutris_id: i64, lutris_name: &str) -> Result<()> {
        let tx = self.write_tx()?;
        let live: Option<i64> = tx
            .query_row(
                "SELECT id FROM console_category
                 WHERE lutris_id=?1 AND id<>?2 AND lutris_name=?3 AND attention NOT IN (?4, ?5)
                 ORDER BY id LIMIT 1",
                params![lutris_id, id, lutris_name, ATTN_GONE, ATTN_DELETED],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(holder) = live {
            return Err(Error::Invalid(format!(
                "Lutris category {lutris_id} is held by category {holder}"
            )));
        }
        release_lutris_id(&tx, lutris_id, id)?;
        if tx.execute(
            "UPDATE console_category SET lutris_id=?2, lutris_name=?3, gone_loads=0, gone_since=NULL,
                 attention=CASE WHEN attention=?4 THEN '' ELSE attention END
             WHERE id=?1",
            params![id, lutris_id, lutris_name, ATTN_GONE],
        )? == 0
        {
            return Err(Error::Invalid(format!("no category {id}")));
        }
        tx.commit()?;
        Ok(())
    }

    /// After the last member was removed (the pga row was deleted with it, 4.3 "Remove"): the row stays,
    /// pending and pinned, with `lutris_id = NULL`, `last_count = 0`, no members and no mark (F2), so
    /// the next reconcile keeps it.
    pub fn category_emptied(&self, id: i64) -> Result<()> {
        let tx = self.write_tx()?;
        if tx.execute(
            "UPDATE console_category SET lutris_id=NULL, lutris_name=NULL, last_count=0, member_keys='',
                 attention='', gone_loads=0, gone_since=NULL
             WHERE id=?1",
            [id],
        )? == 0
        {
            return Err(Error::Invalid(format!("no category {id}")));
        }
        tx.commit()?;
        Ok(())
    }

    /// The registry half of a rename (after `lco_core::categories::Renamed::Done`): the name, its fold,
    /// and the exact pga text when the category is in pga.db. A fold of another live row is refused
    /// (that is the merge of D41), and so is the fold a deleted row holds in its 10 s Undo. A gone row
    /// of the new name is ignored by the check (4.3): it moves to a suffixed fold and keeps its mark
    /// (DA-41). A twin whose plain fold this rename frees takes it back (DA-42).
    pub fn rename_console_category(
        &self,
        id: i64,
        name: &str,
        lutris_name: Option<&str>,
        builtin: &[&str],
    ) -> Result<()> {
        let rows = self.console_categories()?;
        let taken: Vec<String> = rows
            .iter()
            .filter(|r| r.id != id && !r.is_gone())
            .map(|r| name_fold(&r.name))
            .collect();
        let name = check_name(
            name,
            NameKind::Category,
            taken.iter().map(String::as_str),
            builtin,
        )
        .map_err(|error| Error::Name {
            kind: NameKind::Category,
            error,
        })?;
        let f = name_fold(&name);
        let tx = self.write_tx()?;
        move_fold_holder(&tx, &f, Some(id))?;
        if tx.execute(
            "UPDATE console_category SET name=?2, name_fold=?3,
                 lutris_name=CASE WHEN lutris_id IS NULL THEN lutris_name ELSE COALESCE(?4, lutris_name) END,
                 attention=CASE WHEN attention IN (?5, ?6) THEN '' ELSE attention END
             WHERE id=?1",
            params![id, name, f, lutris_name, ATTN_TWIN, ATTN_MAYBE_RENAMED],
        )
        .map_err(dup_fold)?
            == 0
        {
            return Err(Error::Invalid(format!("no category {id}")));
        }
        settle_twins(&tx)?;
        tx.commit()?;
        Ok(())
    }

    /// The registry half of the merge of D41 (after `lco_core::categories::Writer::merge`): in one
    /// transaction every stored rule that names `from` is rewritten to `into` (D46), the `from` row is
    /// deleted and `into` stores the pga id and text the merge left (any other row that still held
    /// that id lets go of it and is marked gone). Returns the rules rewritten.
    pub fn merge_console_category(
        &self,
        from: i64,
        into: i64,
        lutris_id: Option<i64>,
        lutris_name: Option<&str>,
    ) -> Result<usize> {
        if from == into {
            return Err(Error::Invalid("a category cannot merge into itself".into()));
        }
        let tx = self.write_tx()?;
        let exists = |id: i64| -> Result<bool> {
            Ok(tx
                .query_row("SELECT 1 FROM console_category WHERE id=?1", [id], |_| {
                    Ok(())
                })
                .optional()?
                .is_some())
        };
        if !exists(from)? || !exists(into)? {
            return Err(Error::Invalid(format!("no category {from} or {into}")));
        }
        let map = RuleIdMap {
            categories: HashMap::from([(from, into)]),
            ..Default::default()
        };
        let (rewritten, _skipped) = crate::names::rewrite_stored_rules(&tx, &map)?;
        tx.execute("DELETE FROM console_category WHERE id=?1", [from])?;
        if let Some(lid) = lutris_id {
            release_lutris_id(&tx, lid, into)?;
            tx.execute(
                "UPDATE console_category SET lutris_id=?2, lutris_name=?3, gone_loads=0, gone_since=NULL
                 WHERE id=?1",
                params![into, lid, lutris_name],
            )?;
        }
        settle_twins(&tx)?;
        tx.commit()?;
        Ok(rewritten)
    }

    /// The registry half of "Delete" (4.3): the row is marked `deleted` (`gone_since` = now) and lets
    /// go of its `lutris_id`, so the reload right after never takes it for a Lutris-side deletion.
    /// The row as it was is returned for the Undo.
    pub fn mark_category_deleted(&self, id: i64, now: i64) -> Result<CategoryUndo> {
        let row = self
            .console_category(id)?
            .ok_or_else(|| Error::Invalid(format!("no category {id}")))?;
        let tx = self.write_tx()?;
        tx.execute(
            "UPDATE console_category SET attention=?2, gone_since=?3, lutris_id=NULL, lutris_name=NULL
             WHERE id=?1",
            params![id, ATTN_DELETED, now],
        )?;
        tx.commit()?;
        Ok(CategoryUndo { row })
    }

    /// The registry half of the Undo of a delete: the same row (id, pin, origin) loses the mark and
    /// gets the pga id the re-created category got (`lco_core::categories::Restored`) and its exact
    /// text (any other row that still held that id lets go of it and is marked gone). Refused when
    /// the row was purged meanwhile.
    pub fn undo_category_delete(
        &self,
        undo: &CategoryUndo,
        lutris_id: Option<i64>,
        lutris_name: Option<&str>,
    ) -> Result<()> {
        let r = &undo.row;
        let linked = lutris_id.is_some();
        let tx = self.write_tx()?;
        if let Some(l) = lutris_id {
            release_lutris_id(&tx, l, r.id)?;
        }
        let n = tx.execute(
            "UPDATE console_category SET attention=?2, gone_since=?3, gone_loads=?4, lutris_id=?5,
                 lutris_name=?6, last_count=?7, member_keys=?8
             WHERE id=?1 AND attention=?9",
            params![
                r.id,
                r.attention,
                r.gone_since,
                r.gone_loads,
                lutris_id,
                if linked { lutris_name } else { None },
                if linked { r.last_count } else { 0 },
                if linked {
                    keys_text(&r.member_keys)
                } else {
                    String::new()
                },
                ATTN_DELETED
            ],
        )?;
        if n == 0 {
            return Err(Error::Invalid(format!(
                "category {} is no longer waiting for an Undo",
                r.id
            )));
        }
        tx.commit()?;
        Ok(())
    }

    /// Remove for good the rows deleted at or before `before` (the end of their 10 s Undo, or at the
    /// next start). Returns how many.
    pub fn purge_deleted_categories(&self, before: i64) -> Result<usize> {
        let tx = self.write_tx()?;
        let n = tx.execute(
            "DELETE FROM console_category WHERE attention=?1 AND COALESCE(gone_since, 0) <= ?2",
            params![ATTN_DELETED, before],
        )?;
        if n > 0 {
            settle_twins(&tx)?;
        }
        tx.commit()?;
        Ok(n)
    }

    /// "Show on tab strip" (`collection.pin`, D80): the only writer of `pinned` after creation.
    pub fn set_category_pinned(&self, id: i64, on: bool) -> Result<()> {
        let tx = self.write_tx()?;
        if tx.execute(
            "UPDATE console_category SET pinned=?2 WHERE id=?1",
            params![id, on as i64],
        )? == 0
        {
            return Err(Error::Invalid(format!("no category {id}")));
        }
        tx.commit()?;
        Ok(())
    }
}
