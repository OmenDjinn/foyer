//! Stable game identity (finding K5, spec 7.2).
//!
//! `game_key` is minted once (`g1-` plus 16 hex characters from the OS random source) and
//! stored in `game_identity`. A reused Lutris id gets a NEW key; a game whose Lutris id changed
//! keeps its key. [`plan`] is a pure function over `(rows, identities)`; [`scan`] runs it and
//! applies the result in one transaction.
//!
//! Matching (r6-SE-1, r6-SE-2): the fingerprint is the stable part of a game (service and
//! service id, else the slug; the runner is NOT part of it, because Lutris blanks it when a game
//! is uninstalled, r21-IS-1); the Lutris config name's timestamp suffix is the tie-break
//! (`detail`, [`detail_suffix`], phase 4 D53): a rename keeps it, a reinstall writes a new one.
//! Both sides of every `detail` comparison are cut to the suffix, so a caller may pass the whole
//! config name or the suffix, and an older stored whole name still matches (it is rewritten to
//! the suffix by the first scan). The whole assignment is computed first:
//! 1. an active identity at the same id keeps its key when the fingerprint matches, or when the
//!    detail suffix matches (Lutris's `rename_config` changes the slug and keeps the timestamp);
//! 2. a row left over takes a not-retired identity with its fingerprint (a moved or returned
//!    game), the one with the same detail first, and only when exactly one qualifies;
//! 3. a row nobody claims gets a new key; an active identity nobody claims whose id is in the
//!    scan was replaced by another game (id reuse) and is retired; the others are counted missing.
//!
//! Uninstalled games (`installed = 0`) are rows like the others, so they are not "missing".

use crate::{Result, StateDb};
use rusqlite::{Connection, params};
use std::collections::{HashMap, HashSet};
use std::io::Read;

/// The source name of Lutris games.
pub const LUTRIS: &str = "lutris";

/// One game as a source reports it right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRow {
    /// Lutris `games.id` as text, or the library source's stable record id.
    pub source_id: String,
    pub fingerprint: String,
    pub slug: String,
    pub name: String,
    /// Tie-break witness: the Lutris config name or its timestamp suffix (compared and stored
    /// through [`detail_suffix`]); empty when the source has none.
    pub detail: String,
    /// The row is an uninstalled game (Lutris blanks the runner then). Its fingerprint, slug
    /// and config name are weak evidence either way (r21-LW-1).
    pub uninstalled: bool,
}

/// The identity witness is defined once, in `lco-base` (spec 12.1, D53, D75): the fingerprint
/// (`svc:<service>:<service_id>`, else `slug:<slug>`; no config name, no runner) and the config
/// name's suffix. Older databases hold `slug:<slug>:<runner>` or (before migration 0004)
/// `cfg:<configpath>`: [`same_fingerprint`] and the legacy check of the scan still match them,
/// and the first scan rewrites them.
pub use lco_base::ident::{LutrisFingerprint, detail_suffix, lutris_fingerprint};

/// Do two `detail` witnesses name the same Lutris config? Both sides are cut to their suffix
/// first, so a whole config name and its suffix compare equal; an empty suffix is no evidence.
fn same_detail(a: &str, b: &str) -> bool {
    let (a, b) = (detail_suffix(a), detail_suffix(b));
    !a.is_empty() && a == b
}

/// Does a pre-0004 fingerprint `cfg:<whole config name>` name the config of this `detail`?
fn legacy_cfg_matches(fingerprint: &str, detail: &str) -> bool {
    fingerprint
        .strip_prefix("cfg:")
        .is_some_and(|old| same_detail(old, detail))
}

/// The comparable part of a fingerprint: `slug:<slug>:<runner>` of older databases is
/// `slug:<slug>`.
fn norm_fp(fp: &str) -> &str {
    match fp.strip_prefix("slug:") {
        Some(rest) => {
            let n = rest.find(':').unwrap_or(rest.len());
            &fp[..5 + n]
        }
        None => fp,
    }
}

/// Do two fingerprints name the same game (the runner part of an old one is ignored)?
pub fn same_fingerprint(a: &str, b: &str) -> bool {
    norm_fp(a) == norm_fp(b)
}

/// Library-source games: the fingerprint is the record id.
pub fn record_fingerprint(id: &str) -> String {
    id.to_owned()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdState {
    Active,
    Missing,
    Retired,
}

impl IdState {
    fn parse(s: &str) -> IdState {
        match s {
            "missing" => IdState::Missing,
            "retired" => IdState::Retired,
            _ => IdState::Active,
        }
    }
    fn as_str(self) -> &'static str {
        match self {
            IdState::Active => "active",
            IdState::Missing => "missing",
            IdState::Retired => "retired",
        }
    }
}

/// A `game_identity` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub game_key: String,
    pub source: String,
    pub source_id: String,
    pub fingerprint: String,
    pub detail: String,
    pub state: IdState,
    pub missing_scans: i64,
    /// The last scan saw the row uninstalled (kv `uninstalled:<key>`).
    pub uninstalled: bool,
}

/// A change to apply. Order matters (a retire comes before a rebind to the same id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    Touch {
        key: String,
        name: String,
        slug: String,
        fingerprint: String,
        detail: String,
    },
    Retire {
        key: String,
    },
    Mint {
        key: String,
        source_id: String,
        fingerprint: String,
        name: String,
        slug: String,
        detail: String,
        /// The id belonged to another game until this scan: Lutris category rows of the id
        /// (favourite, hidden, user categories) may still be the previous game's.
        reused: bool,
    },
    Rebind {
        key: String,
        source_id: String,
        name: String,
        slug: String,
        fingerprint: String,
        detail: String,
    },
    Miss {
        key: String,
        scans: i64,
        now_missing: bool,
    },
    /// The installed/uninstalled state of the row changed since the last scan.
    Uninstalled {
        key: String,
        on: bool,
    },
}

/// Result of a scan.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Plan {
    /// source_id to key for every row of this scan.
    pub keys: HashMap<String, String>,
    pub ops: Vec<Op>,
    /// The scan was ignored (failed read, or empty result while identities were active).
    pub skipped: bool,
    /// Many ids changed owner at once (see [`mass_reuse`]): nothing was flagged `cats_stale` and
    /// the replaced identities were marked `missing`, not retired.
    pub mass_reuse: bool,
    /// The source ids whose row is [`clearly_another_game`] than the identity that held the id
    /// (sorted), whether or not they count as a mass reuse: the caller tells the user about them.
    pub replaced: Vec<String>,
    /// The plan changes an identity row that `t_game` reads (spec 5.4, the identity epoch): a key
    /// minted, retired or moved to another id (`Mint`, `Retire`, `Rebind`), an identity that becomes
    /// `missing` (a `Miss` with `now_missing`), or a `missing` identity that is active again at its
    /// own id (that `Touch`). A `Touch` of an active identity, a `Miss` that only counts and
    /// `Uninstalled` change nothing `t_game` reads. `lco-library` bumps `identity_gen` when this is
    /// true, after the whole plan is applied ([`scan`], or every slice of [`apply_ops`]). False
    /// when `skipped`.
    pub wrote: bool,
}

/// Does this operation change an identity row that `t_game` reads ([`Plan::wrote`])? A `Touch`
/// does only when the identity was not active; [`plan`] checks that itself.
fn op_writes(op: &Op) -> bool {
    match op {
        Op::Mint { .. } | Op::Retire { .. } | Op::Rebind { .. } => true,
        Op::Miss { now_missing, .. } => *now_missing,
        Op::Touch { .. } | Op::Uninstalled { .. } => false,
    }
}

/// Pure planning step. `mint` produces fresh keys.
pub fn plan(
    rows: &[SourceRow],
    identities: &[Identity],
    read_ok: bool,
    mint: &mut dyn FnMut() -> String,
) -> Plan {
    let mut plan = Plan::default();
    let any_active = identities.iter().any(|i| i.state == IdState::Active);
    if !read_ok || (rows.is_empty() && any_active) {
        plan.skipped = true;
        return plan;
    }
    let scan_ids: HashSet<&str> = rows.iter().map(|r| r.source_id.as_str()).collect();
    // same fingerprint, or the pre-0004 `cfg:` fingerprint of this row's config name
    let same_game = |i: &Identity, r: &SourceRow| {
        same_fingerprint(&i.fingerprint, &r.fingerprint)
            || legacy_cfg_matches(&i.fingerprint, &r.detail)
    };
    let mut claimed: HashMap<usize, usize> = HashMap::new(); // row index -> identity index
    let mut taken: HashSet<usize> = HashSet::new(); // identity indexes

    // 1. the active identity at the same id keeps its key: first the same game (fingerprint) ...
    for (ri, row) in rows.iter().enumerate() {
        let hit = identities.iter().enumerate().find(|(ii, i)| {
            i.state == IdState::Active
                && i.source_id == row.source_id
                && !taken.contains(ii)
                && same_game(i, row)
        });
        if let Some((ii, _)) = hit {
            claimed.insert(ri, ii);
            taken.insert(ii);
        }
    }
    // ... then the same config suffix (a Lutris rename, D53), but only when no other unclaimed row
    // carries both the identity's fingerprint and its suffix: Lutris gives every game made in one
    // second the same timestamp (a service sync makes dozens at once), so after shifted ids the
    // suffix alone could hand one game's key to another. A row with the old fingerprint and another
    // suffix is another install (a new game with the renamed game's old slug), no evidence that
    // the game at this id moved (DA-39).
    for (ri, row) in rows.iter().enumerate() {
        if claimed.contains_key(&ri) {
            continue;
        }
        let hit = identities.iter().enumerate().find(|(ii, i)| {
            i.state == IdState::Active
                && i.source_id == row.source_id
                && !taken.contains(ii)
                && same_detail(&i.detail, &row.detail)
                && !rows.iter().enumerate().any(|(rj, r)| {
                    rj != ri
                        && !claimed.contains_key(&rj)
                        && same_game(i, r)
                        && same_detail(&i.detail, &r.detail)
                })
        });
        if let Some((ii, _)) = hit {
            claimed.insert(ri, ii);
            taken.insert(ii);
        }
    }
    // 2. leftover rows take a not-retired identity with their fingerprint, if exactly one fits
    for (ri, row) in rows.iter().enumerate() {
        if claimed.contains_key(&ri) {
            continue;
        }
        let fits: Vec<usize> = identities
            .iter()
            .enumerate()
            .filter(|(ii, i)| {
                i.state != IdState::Retired && !taken.contains(ii) && same_game(i, row)
            })
            .map(|(ii, _)| ii)
            .collect();
        let by_detail: Vec<usize> = fits
            .iter()
            .copied()
            .filter(|ii| same_detail(&identities[*ii].detail, &row.detail))
            .collect();
        let pick = match (by_detail.as_slice(), fits.as_slice()) {
            ([one], _) => Some(*one),
            ([], [one]) => Some(*one),
            _ => None,
        };
        if let Some(ii) = pick {
            claimed.insert(ri, ii);
            taken.insert(ii);
        }
    }
    // 3. retire what another game replaced, then touch, rebind and mint in row order
    let mut retired: HashSet<usize> = HashSet::new();
    let mut replaced_ids: HashSet<&str> = HashSet::new();
    for (ii, i) in identities.iter().enumerate() {
        if i.state == IdState::Active
            && !taken.contains(&ii)
            && scan_ids.contains(i.source_id.as_str())
        {
            retired.insert(ii);
            // The Lutris category rows are cleaned only when the row at this id is clearly
            // another game. A reinstall under a new slug (same runner) is not enough: the user's
            // flags are not wiped on a guess.
            if rows
                .iter()
                .any(|r| r.source_id == i.source_id && clearly_another_game(i, r))
            {
                replaced_ids.insert(i.source_id.as_str());
            }
        }
    }
    // An older pga.db copied over the live one looks like many games deleted and others added
    // under their ids at once; no ordinary use does that (spec 4.7, r28-LD-1). Then nothing is
    // flagged and the replaced identities are only `missing`, so rule 2 gives each game its key
    // back when the original rows return.
    let active = identities
        .iter()
        .filter(|i| i.state == IdState::Active)
        .count();
    plan.mass_reuse = is_mass_reuse(replaced_ids.len(), active);
    plan.replaced = replaced_ids.iter().map(|s| (*s).to_owned()).collect();
    plan.replaced.sort();
    if plan.mass_reuse {
        replaced_ids.clear();
    }
    let mut parked: Vec<usize> = retired.iter().copied().collect();
    parked.sort_unstable();
    for ii in parked {
        let i = &identities[ii];
        plan.ops.push(if plan.mass_reuse {
            Op::Miss {
                key: i.game_key.clone(),
                scans: i.missing_scans + 1,
                now_missing: true,
            }
        } else {
            Op::Retire {
                key: i.game_key.clone(),
            }
        });
    }
    for (ri, row) in rows.iter().enumerate() {
        let key = match claimed.get(&ri) {
            Some(&ii) => {
                let i = &identities[ii];
                if i.source_id == row.source_id {
                    // a missing identity back at its own id is active again (rule 2)
                    plan.wrote |= i.state != IdState::Active;
                    plan.ops.push(Op::Touch {
                        key: i.game_key.clone(),
                        name: row.name.clone(),
                        slug: row.slug.clone(),
                        fingerprint: row.fingerprint.clone(),
                        detail: row.detail.clone(),
                    });
                } else {
                    plan.ops.push(Op::Rebind {
                        key: i.game_key.clone(),
                        source_id: row.source_id.clone(),
                        name: row.name.clone(),
                        slug: row.slug.clone(),
                        fingerprint: row.fingerprint.clone(),
                        detail: row.detail.clone(),
                    });
                }
                i.game_key.clone()
            }
            None => {
                let k = mint();
                plan.ops.push(Op::Mint {
                    key: k.clone(),
                    source_id: row.source_id.clone(),
                    fingerprint: row.fingerprint.clone(),
                    name: row.name.clone(),
                    slug: row.slug.clone(),
                    detail: row.detail.clone(),
                    reused: replaced_ids.contains(row.source_id.as_str()),
                });
                k
            }
        };
        let was = claimed
            .get(&ri)
            .map(|&ii| identities[ii].uninstalled)
            .unwrap_or(false);
        if row.uninstalled != was {
            plan.ops.push(Op::Uninstalled {
                key: key.clone(),
                on: row.uninstalled,
            });
        }
        plan.keys.insert(row.source_id.clone(), key);
    }
    // Active identities nobody claimed and whose id is not in the scan: one more consecutive
    // miss; two make them "missing".
    for (ii, i) in identities.iter().enumerate() {
        if i.state != IdState::Active || taken.contains(&ii) || retired.contains(&ii) {
            continue;
        }
        let scans = i.missing_scans + 1;
        plan.ops.push(Op::Miss {
            key: i.game_key.clone(),
            scans,
            now_missing: scans >= 2,
        });
    }
    plan.wrote |= plan.ops.iter().any(op_writes);
    plan
}

/// At least this many ids in one scan must be [`clearly_another_game`] for [`mass_reuse`].
pub const MASS_REUSE_MIN_IDS: usize = 3;
/// ... and at least this share (in percent) of the active identities.
pub const MASS_REUSE_MIN_PERCENT: usize = 25;

fn is_mass_reuse(replaced: usize, active: usize) -> bool {
    replaced >= MASS_REUSE_MIN_IDS && replaced * 100 >= active * MASS_REUSE_MIN_PERCENT
}

/// The content guard against a replaced or restored pga.db (spec 4.7, r28-LD-1): true when, in
/// this scan, at least [`MASS_REUSE_MIN_IDS`] ids and at least [`MASS_REUSE_MIN_PERCENT`] percent
/// of the active identities were taken over by clearly another game. Such a plan flags nothing
/// `cats_stale` (no clean-up, no hidden-by-stale state), still mints keys for the new rows, and
/// marks the replaced identities `missing` instead of retiring them. The caller skips the
/// category reconcile of this load and shows one notice.
pub fn mass_reuse(plan: &Plan) -> bool {
    plan.mass_reuse
}

/// Is the row at an id evidence enough that the old game there is gone and another one took the
/// id? The slug AND the config name's suffix differ (a service game: another service id and
/// suffix), whatever the runner: same-runner reuse is the commonest case (r21-IS-3); a Lutris
/// rename keeps the suffix (D53). A missing config name or suffix on either side is no evidence. A row that is uninstalled now is no evidence either. One
/// that was uninstalled when the identity was last scanned counts only when the new slug and the
/// old one have nothing in common: Lutris keeps the row (and its id) through an uninstall and
/// blanks its runner, and a reinstall through another installer may write a new slug and config
/// name (r21-LW-1), but a new game under the same id has an unrelated name. This decides whether Lutris's category rows of the id are
/// deleted, so it errs on the side of leaving them.
fn clearly_another_game(i: &Identity, r: &SourceRow) -> bool {
    if r.uninstalled
        || detail_suffix(&i.detail).is_empty()
        || detail_suffix(&r.detail).is_empty()
        || same_detail(&i.detail, &r.detail)
    {
        return false;
    }
    if same_fingerprint(&i.fingerprint, &r.fingerprint) {
        return false;
    }
    if i.uninstalled {
        // Lutris keeps the row through an uninstall, and a reinstall through another installer
        // may write a new slug and config name (r21-LW-1). But an id whose game was uninstalled,
        // deleted, and then given to a new game looks the same. The slugs tell them apart: a
        // reinstall keeps the old slug as a part of the new one (foo, foo-gog); a different name
        // does not (r21-IS-3). With no slug in the old fingerprint there is no evidence.
        let Some(old) = norm_fp(&i.fingerprint).strip_prefix("slug:") else {
            return false;
        };
        let new = r.slug.to_ascii_lowercase();
        let old = old.to_ascii_lowercase();
        return !(old.is_empty() || new.is_empty() || old.contains(&new) || new.contains(&old));
    }
    true
}

/// 16 hex characters from the OS random source, prefixed `g1-`.
pub fn mint_key() -> String {
    let mut b = [0u8; 8];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .expect("/dev/urandom must be readable");
    let mut s = String::from("g1-");
    for x in b {
        s.push_str(&format!("{x:02x}"));
    }
    s
}

/// Load the identities of one source.
pub fn identities(conn: &Connection, source: &str) -> Result<Vec<Identity>> {
    let mut st = conn.prepare(
        "SELECT game_key, source, source_id, fingerprint, state, missing_scans, detail,
                EXISTS(SELECT 1 FROM kv WHERE kv.key = 'uninstalled:' || game_identity.game_key)
         FROM game_identity WHERE source = ?1 ORDER BY first_seen, game_key",
    )?;
    let v = st
        .query_map([source], |r| {
            Ok(Identity {
                game_key: r.get(0)?,
                source: r.get(1)?,
                source_id: r.get(2)?,
                fingerprint: r.get(3)?,
                state: IdState::parse(&r.get::<_, String>(4)?),
                missing_scans: r.get(5)?,
                detail: r.get(6)?,
                uninstalled: r.get::<_, i64>(7)? != 0,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(v)
}

/// Run one scan for `source` (call each time the library loads). `read_ok` is false when the
/// source could not be read; nothing changes then. Returns the plan (keys per source id, and
/// [`Plan::wrote`]: bump the identity epoch when it is true, spec 5.4).
pub fn scan(
    db: &StateDb,
    source: &str,
    rows: &[SourceRow],
    read_ok: bool,
    now: i64,
) -> Result<Plan> {
    let p = scan_plan(db, source, rows, read_ok)?;
    apply_ops(db, source, &p.ops, now)?;
    Ok(p)
}

/// The reading half of [`scan`]: read the saved identities of `source` and plan. Writes
/// nothing; [`apply_ops`] does that, so a big library can be written in short steps.
pub fn scan_plan(db: &StateDb, source: &str, rows: &[SourceRow], read_ok: bool) -> Result<Plan> {
    db.writable()?;
    let ids = identities(&db.conn, source)?;
    Ok(plan(rows, &ids, read_ok, &mut mint_key))
}

/// Park every identity that a `Rebind` in `ops` is about to move, in one transaction. A caller
/// that applies one plan in several slices (chunks of [`apply_ops`]) calls this first with the
/// whole plan: ids may swap or shift (A moves to the id B still holds and B moves on in a later
/// slice), and the unique index on active (source, source_id) would refuse the first move.
/// Does nothing when the plan has no `Rebind`.
pub fn park_moving(db: &StateDb, ops: &[Op]) -> Result<()> {
    db.writable()?;
    let tx = db.conn.unchecked_transaction()?;
    for op in ops {
        if let Op::Rebind { key, .. } = op {
            tx.execute(
                "UPDATE game_identity SET source_id='~moving:'||game_key WHERE game_key=?1 AND state='active'",
                [key],
            )?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// The writing half of [`scan`]: apply planned operations in one transaction. A slice of
/// `Plan::ops` may be applied on its own only after [`park_moving`] was called with the whole
/// plan (a `Rebind` can need the id another slice's `Rebind` frees); `scan` does that itself.
pub fn apply_ops(db: &StateDb, source: &str, ops: &[Op], now: i64) -> Result<()> {
    db.writable()?;
    let tx = db.conn.unchecked_transaction()?;
    // Ids may shift (A moves to B's old id and B moves on): park every identity that is about to
    // move, so the unique index on active (source, source_id) never sees two at once.
    for op in ops {
        if let Op::Rebind { key, source_id, .. } = op {
            tx.execute(
                "UPDATE game_identity SET source_id='~moving:'||game_key WHERE game_key=?1 AND state='active'",
                [key],
            )?;
            // The identity that holds the target id now moves on in another slice of the same
            // plan (a swap whose halves land in different slices, r-P1M-6): the plan is
            // consistent, so an active identity still at the target can only be one that is
            // about to leave. Park it too; its own Rebind puts it right.
            tx.execute(
                "UPDATE game_identity SET source_id='~moving:'||game_key
                 WHERE source=?1 AND source_id=?2 AND game_key<>?3 AND state='active'",
                params![source, source_id, key],
            )?;
            // a parked identity is only matched by key again below; non-active ones do not collide
        }
    }
    // `detail` is stored as the config name's suffix whatever the caller passed (D53), so an older
    // whole name is rewritten by the first scan
    for op in ops {
        match op {
            Op::Touch {
                key,
                name,
                slug,
                fingerprint,
                detail,
            } => {
                tx.execute(
                    "UPDATE game_identity SET name=?2, slug=?3, last_seen=?4, state='active',
                     missing_since=NULL, missing_scans=0, fingerprint=?5, detail=?6 WHERE game_key=?1",
                    params![key, name, slug, now, fingerprint, detail_suffix(detail)],
                )?;
            }
            Op::Retire { key } => {
                tx.execute(
                    "UPDATE game_identity SET state='retired' WHERE game_key=?1",
                    [key],
                )?;
            }
            Op::Mint {
                key,
                source_id,
                fingerprint,
                name,
                slug,
                detail,
                reused,
            } => {
                tx.execute(
                    "INSERT INTO game_identity (game_key, source, source_id, fingerprint, slug, name,
                     first_seen, last_seen, detail, cats_stale) VALUES (?1,?2,?3,?4,?5,?6,?7,?7,?8,?9)",
                    params![
                        key,
                        source,
                        source_id,
                        fingerprint,
                        slug,
                        name,
                        now,
                        detail_suffix(detail),
                        *reused as i64
                    ],
                )?;
            }
            Op::Rebind {
                key,
                source_id,
                name,
                slug,
                fingerprint,
                detail,
            } => {
                tx.execute(
                    "UPDATE game_identity SET source_id=?2, name=?3, slug=?4, last_seen=?5,
                     state='active', missing_since=NULL, missing_scans=0, fingerprint=?6, detail=?7
                     WHERE game_key=?1",
                    params![
                        key,
                        source_id,
                        name,
                        slug,
                        now,
                        fingerprint,
                        detail_suffix(detail)
                    ],
                )?;
            }
            Op::Uninstalled { key, on } => {
                let k = format!("uninstalled:{key}");
                if *on {
                    tx.execute(
                        "INSERT INTO kv (key, value) VALUES (?1, '1') ON CONFLICT(key) DO UPDATE SET value='1'",
                        [&k],
                    )?;
                } else {
                    tx.execute("DELETE FROM kv WHERE key=?1", [&k])?;
                }
            }
            Op::Miss {
                key,
                scans,
                now_missing,
            } => {
                if *now_missing {
                    tx.execute(
                        "UPDATE game_identity SET missing_scans=?2, state='missing',
                         missing_since=COALESCE(missing_since, ?3) WHERE game_key=?1",
                        params![key, scans, now],
                    )?;
                } else {
                    tx.execute(
                        "UPDATE game_identity SET missing_scans=?2 WHERE game_key=?1",
                        params![key, scans],
                    )?;
                }
            }
        }
    }
    tx.commit()?;
    Ok(())
}

/// Keys whose Lutris category rows may still belong to the previous game of the id
/// (`cats_stale = 1`), with their Lutris id. Empty after [`clear_cats_stale`].
pub fn stale_category_ids(db: &StateDb) -> Result<Vec<(String, i64)>> {
    let mut st = db.conn.prepare(
        "SELECT game_key, source_id FROM game_identity
         WHERE source=?1 AND state='active' AND cats_stale=1",
    )?;
    let v = st
        .query_map([LUTRIS], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(v.into_iter()
        .filter_map(|(k, id)| id.parse::<i64>().ok().map(|id| (k, id)))
        .collect())
}

/// The note of the Hidden view for a game whose Lutris facts are unknown (D64, 6.6).
pub const STALE_NOTE: &str = "Status unknown";

/// A game's Lutris facts as the console may show them (D64). While its identity has
/// `cats_stale = 1` the link rows of its Lutris id may belong to the game that had the id before,
/// so favourite, hidden and the category links are unknown (`None`): never false, and never the
/// old game's true. The SQL lists get the same rule from `lco-rules` (`v_game`, `list_predicate`,
/// test `rules_stale_cats_unknown`); this is the rule for Rust callers (the game page, the menu).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LutrisFacts {
    pub favourite: Option<bool>,
    pub hidden: Option<bool>,
    /// The game's pga category ids.
    pub categories: Option<Vec<i64>>,
}

impl LutrisFacts {
    /// The facts pga.db reports for a game, through its `cats_stale` mark.
    pub fn read(cats_stale: bool, favourite: bool, hidden: bool, categories: Vec<i64>) -> Self {
        if cats_stale {
            LutrisFacts {
                favourite: None,
                hidden: None,
                categories: None,
            }
        } else {
            LutrisFacts {
                favourite: Some(favourite),
                hidden: Some(hidden),
                categories: Some(categories),
            }
        }
    }
    /// The default view lists a game known not to be hidden (an unknown is not 0, D64).
    /// Test and bench support.
    pub fn in_default_view(&self) -> bool {
        self.hidden == Some(false)
    }
    /// The Hidden view lists a hidden game and a game whose hidden fact is unknown.
    pub fn in_hidden_view(&self) -> bool {
        self.hidden != Some(false)
    }
    /// The note beside the game in the Hidden view and on its page: [`STALE_NOTE`] when unknown.
    pub fn note(&self) -> Option<&'static str> {
        self.hidden.is_none().then_some(STALE_NOTE)
    }
}

/// The active keys of `source` whose Lutris facts are unknown (`cats_stale = 1`).
/// Test and bench support.
pub fn stale_keys(db: &StateDb, source: &str) -> Result<HashSet<String>> {
    let mut st = db.conn.prepare(
        "SELECT game_key FROM game_identity WHERE source=?1 AND state='active' AND cats_stale=1",
    )?;
    Ok(st
        .query_map([source], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// The category rows of this identity's id were cleaned: stop ignoring them. Drops the stored
/// link set too.
pub fn clear_cats_stale(db: &StateDb, key: &str) -> Result<()> {
    db.writable()?;
    db.conn.execute(
        "UPDATE game_identity SET cats_stale=0 WHERE game_key=?1",
        [key],
    )?;
    db.conn
        .execute("DELETE FROM kv WHERE key=?1", [format!("cats_links:{key}")])?;
    Ok(())
}

/// The Lutris category ids the flagged id was linked to when the clean-up first looked (kv
/// `cats_links:<key>`, comma separated), or `None` when nothing was stored yet. The clean-up
/// deletes only these links, so a category the user adds in Lutris later survives (r21-LW-3).
pub fn cats_links(db: &StateDb, key: &str) -> Option<Vec<i64>> {
    let v: String = db
        .conn
        .query_row(
            "SELECT value FROM kv WHERE key=?1",
            [format!("cats_links:{key}")],
            |r| r.get(0),
        )
        .ok()?;
    Some(v.split(',').filter_map(|x| x.parse().ok()).collect())
}

/// Store the link set of [`cats_links`]. Never replaces a set already stored.
pub fn set_cats_links(db: &StateDb, key: &str, links: &[i64]) -> Result<()> {
    db.writable()?;
    let v: Vec<String> = links.iter().map(|c| c.to_string()).collect();
    db.conn.execute(
        "INSERT OR IGNORE INTO kv (key, value) VALUES (?1, ?2)",
        params![format!("cats_links:{key}"), v.join(",")],
    )?;
    Ok(())
}

/// Library root guard (r6-SE-2c): identities describe one Lutris database. `signature` is the
/// canonical pga.db path; a scan against another one is refused (`Ok(false)`), so a mock or test
/// library never ages or re-mints the real games.
///
/// Nothing stored yet: a database without identities of `source` stores it; one that has them
/// (made before the guard existed) stores it only when `rows` match at least one of them, so a
/// fixture run cannot claim the user's state.db first. A stored path that no longer exists (the
/// user moved Lutris's data folder) is replaced by `signature` when `rows` match.
pub fn check_signature(
    db: &StateDb,
    source: &str,
    signature: &str,
    rows: &[SourceRow],
) -> Result<bool> {
    db.writable()?;
    let key = format!("identity_signature:{source}");
    let stored: Option<String> = db
        .conn
        .query_row("SELECT value FROM kv WHERE key=?1", [&key], |r| r.get(0))
        .ok();
    let store = |sig: &str| -> Result<bool> {
        db.conn.execute(
            "INSERT INTO kv (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value=?2",
            params![key, sig],
        )?;
        Ok(true)
    };
    match stored {
        None => {
            let ids = identities(&db.conn, source)?;
            if ids.is_empty() || matches_any(&ids, rows) {
                store(signature)
            } else {
                Ok(false)
            }
        }
        Some(s) if s == signature => Ok(true),
        Some(s) => {
            if !std::path::Path::new(&s).exists()
                && matches_any(&identities(&db.conn, source)?, rows)
            {
                tracing::info!(old = %s, new = signature, "the library root moved; adopted");
                store(signature)
            } else {
                Ok(false)
            }
        }
    }
}

/// Does any row look like a game that has an identity (same fingerprint, or the config suffix of
/// a pre-0004 `cfg:` fingerprint)?
fn matches_any(ids: &[Identity], rows: &[SourceRow]) -> bool {
    rows.iter().any(|r| {
        ids.iter().any(|i| {
            same_fingerprint(&i.fingerprint, &r.fingerprint)
                || legacy_cfg_matches(&i.fingerprint, &r.detail)
        })
    })
}

/// Accept a new library root on purpose (the user moved Lutris's data folder).
pub fn adopt_signature(db: &StateDb, source: &str, signature: &str) -> Result<()> {
    db.writable()?;
    db.conn.execute(
        "INSERT INTO kv (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value=?2",
        params![format!("identity_signature:{source}"), signature],
    )?;
    Ok(())
}

/// Resolve an old key through `game_key_alias` (a merged or split game). Unknown keys come back as given.
#[cfg(test)]
pub fn resolve_key(conn: &Connection, key: &str) -> Result<String> {
    let mut cur = key.to_owned();
    for _ in 0..8 {
        let next: Option<String> = conn
            .query_row(
                "SELECT new_key FROM game_key_alias WHERE old_key=?1",
                [&cur],
                |r| r.get(0),
            )
            .ok();
        match next {
            Some(n) if n != cur => cur = n,
            _ => break,
        }
    }
    Ok(cur)
}

/// The state of an identity, if the key exists.
pub fn state_of(conn: &Connection, key: &str) -> Result<Option<IdState>> {
    Ok(conn
        .query_row(
            "SELECT state FROM game_identity WHERE game_key=?1",
            [key],
            |r| r.get::<_, String>(0),
        )
        .ok()
        .map(|s| IdState::parse(&s)))
}

impl IdState {
    pub fn name(self) -> &'static str {
        self.as_str()
    }
}

#[cfg(test)]
mod tests;
