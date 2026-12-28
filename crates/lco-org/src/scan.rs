//! Stable console identity of a game (finding K5). Lutris reuses `games.id` after a game is deleted
//! and another one is added, so console data (selection, in-flight flags, the started set, theme
//! memory) is keyed by a key derived from what the game *is*, never from its row id.
//!
//! [`Identity::new`] is the interim rule of spec 7.2 used when state.db cannot be written
//! (the persistent keys live in the state.db crate): `svc:<service>:<service_id>` when the game comes from a
//! service, else `slug:<runner>:<slug>:<directory>`. Two games with the same fingerprint get
//! `-2`, `-3` ... in library order. The key is `g1-` plus 16 hex digits (FNV-1a 64).

use lco_core::library::Game;
use std::collections::HashMap;

/// The fingerprint a game is recognised by.
pub fn fingerprint(g: &Game) -> String {
    if !g.service.is_empty() && !g.service_id.is_empty() {
        format!("svc:{}:{}", g.service, g.service_id)
    } else {
        format!("slug:{}:{}:{}", g.runner, g.slug, g.directory)
    }
}

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// `g1-<16 hex>` of a fingerprint (`n` is the duplicate counter, 1 for the first).
pub fn key_of_fingerprint(fp: &str, n: u32) -> String {
    if n <= 1 {
        format!("g1-{:016x}", fnv(fp))
    } else {
        format!("g1-{:016x}", fnv(&format!("{fp}#{n}")))
    }
}

/// Result of [`Identity::scan_state`].
#[derive(Debug, Clone)]
pub struct StateScan {
    pub identity: Identity,
    /// (key, Lutris id) of identities minted for a reused id whose Lutris category rows have not
    /// been cleaned yet.
    pub stale_categories: Vec<(String, i64)>,
    /// Ids that looked like reuse but were too many (see [`too_many_stale`]): their marks are
    /// dropped and nothing is deleted. The caller tells the user once.
    pub stale_blocked: Vec<(String, i64)>,
    /// The scan saw a mass reuse (4.7 (c)): the reconcile of this load is skipped.
    pub mass_reuse: bool,
    /// How many games another game replaced in this scan (the N of the 4.7 (d) notice).
    pub replaced: usize,
    /// The key of every scanned row, installed or not (the members of a pga category, 4.5).
    pub row_keys: HashMap<i64, String>,
    /// The `console_category` registry after this load's reconcile (4.5, D80). `None` when it could
    /// not be read: the tabs the user has stay (an empty list would say every tab was deleted).
    pub categories: Option<Vec<lco_state::ConsoleCategory>>,
    /// The one toast of this load's reconcile (a summary of deleted rows, or the mass-vanish line).
    pub reconcile_toast: Option<String>,
}

/// What [`clean_stale_categories`] did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CatsCleaned {
    /// (key, Lutris id, rows deleted).
    pub cleared: Vec<(String, i64, usize)>,
    /// (key, Lutris id, why). Not retried in this run.
    pub failed: Vec<(String, i64, String)>,
}

/// What the clean-up reads and writes in state.db (kept out of the signature as closures so the
/// caller decides how the lock is taken).
pub struct CatsStore<'a> {
    /// The link set stored for a key at the first attempt.
    pub links: &'a mut dyn FnMut(&str) -> Option<Vec<i64>>,
    /// Store the link set seen now.
    pub save_links: &'a mut dyn FnMut(&str, &[i64]),
    /// The id is clean: clear its mark.
    pub done: &'a mut dyn FnMut(&str),
}

/// Delete the Lutris category links of ids that another game took over (r6-SE-3), then call
/// `store.done(key)` for each id that worked (the caller clears `cats_stale`). Only the links the
/// id had at the first attempt are deleted: that set is stored with the mark, so a category the
/// user adds in Lutris later survives a retry (r21-LW-3). Blocking (a backup of pga.db, a 5 s
/// lock wait): run it on a worker thread, never with the state.db lock held. Every cleared id and
/// row count is logged at info level.
pub fn clean_stale_categories(
    writer: &lco_core::categories::Writer,
    stale: &[(String, i64)],
    store: &mut CatsStore,
) -> CatsCleaned {
    let paths = &writer.paths;
    let mut out = CatsCleaned::default();
    for (key, id) in stale {
        let links = match (store.links)(key) {
            Some(l) => Ok(l),
            None => {
                lco_core::categories::game_links(paths, *id).inspect(|l| (store.save_links)(key, l))
            }
        };
        let res = links.and_then(|l| {
            if l.is_empty() {
                Ok(0)
            } else {
                // under the run's WritePolicy, with its backup and the id-reuse snapshot (4.8, 4.9)
                writer.clear_game_categories(*id, Some(&l))
            }
        });
        match res {
            Ok(n) => {
                tracing::info!(id, key = %key, rows = n, "cleared the Lutris category links of a reused game id");
                (store.done)(key);
                out.cleared.push((key.clone(), *id, n));
            }
            Err(e) => {
                tracing::warn!(id, key = %key, "could not clear the category links of a reused id: {e}");
                out.failed.push((key.clone(), *id, e.to_string()));
            }
        }
    }
    out
}

/// The category writer of a test on a scratch pga.db (a `Fixture` policy whose marker says
/// `mode=copy`, so any game id is written; backups go to `backups`).
#[cfg(any(test, feature = "test-util"))]
pub fn test_writer(
    paths: &lco_core::paths::LutrisPaths,
    backups: &std::path::Path,
) -> lco_core::categories::Writer {
    let root = paths
        .data_dir
        .canonicalize()
        .expect("the test's Lutris folder exists");
    let policy = lco_core::policy::WritePolicy::Fixture(lco_core::policy::FixtureRoot {
        root: root.clone(),
        marker: lco_core::policy::Marker {
            dir: root,
            copy: true,
        },
    });
    lco_core::categories::Writer::new(paths.clone(), backups.to_path_buf(), policy)
}

/// More stale ids than this in one scan are not one game being replaced but another library
/// (an older pga.db restored, a rebuilt database): nothing is deleted (r21-LW-2).
pub const MAX_STALE_IDS: usize = 3;

/// Is this many flagged ids too many to be id reuse? More than [`MAX_STALE_IDS`], or (with more
/// than one) over 5 % of the games.
pub fn too_many_stale(stale: usize, games: usize) -> bool {
    stale > MAX_STALE_IDS || (stale > 1 && stale * 20 > games)
}

/// [`clean_stale_categories`] with the marks and link sets in `host`'s state.db.
pub fn clean_with_state(
    state: &crate::query::SharedState,
    writer: &lco_core::categories::Writer,
    stale: &[(String, i64)],
) -> CatsCleaned {
    let with = |f: &mut dyn FnMut(&lco_state::StateDb)| {
        f(&state.lock().unwrap_or_else(|p| p.into_inner()))
    };
    let mut links = |k: &str| {
        let mut out = None;
        with(&mut |db| out = lco_state::identity::cats_links(db, k));
        out
    };
    let mut save = |k: &str, l: &[i64]| {
        with(&mut |db| {
            let _ = lco_state::identity::set_cats_links(db, k, l);
        })
    };
    let mut done = |k: &str| {
        with(&mut |db| {
            let _ = lco_state::identity::clear_cats_stale(db, k);
        })
    };
    clean_stale_categories(
        writer,
        stale,
        &mut CatsStore {
            links: &mut links,
            save_links: &mut save,
            done: &mut done,
        },
    )
}

/// Keys of one library snapshot, both ways.
#[derive(Debug, Clone, Default)]
pub struct Identity {
    by_id: HashMap<i64, String>,
    by_key: HashMap<String, i64>,
}

impl Identity {
    /// Mint keys for `games` (in library order).
    pub fn new(games: &[Game]) -> Identity {
        let mut seen: HashMap<String, u32> = HashMap::new();
        let mut out = Identity::default();
        for g in games {
            let fp = fingerprint(g);
            let n = seen.entry(fp.clone()).or_insert(0);
            *n += 1;
            let key = key_of_fingerprint(&fp, *n);
            out.by_key.insert(key.clone(), g.id);
            out.by_id.insert(g.id, key);
        }
        out
    }

    /// Keys minted and remembered in state.db (spec 7.2): a reused Lutris id gets a new key and a
    /// game whose id changed keeps its own. `None` when the database cannot be written (the caller
    /// falls back to [`Identity::new`]); a failed scan changes nothing.
    /// The full scan: installed games and the uninstalled rows (so an uninstalled game is not
    /// "missing"), the library root (`pga.db` path, empty = no guard: a scan of another root than
    /// the stored one is refused and returns `None`), the Lutris playtime baseline, and the
    /// identities whose Lutris category rows must be cleaned (id reuse).
    pub fn scan_state(
        games: &[Game],
        uninstalled: &[Game],
        root: &str,
        db: &lco_state::StateDb,
        now: i64,
    ) -> Option<StateScan> {
        use lco_state::identity::{
            LUTRIS, LutrisFingerprint, SourceRow, check_signature, lutris_fingerprint, scan,
            stale_category_ids,
        };
        let n_installed = games.len();
        let rows: Vec<SourceRow> = games
            .iter()
            .chain(uninstalled)
            .enumerate()
            .map(|(n, g)| SourceRow {
                uninstalled: n >= n_installed,
                source_id: g.id.to_string(),
                fingerprint: lutris_fingerprint(&LutrisFingerprint {
                    configpath: &g.configpath,
                    service: &g.service,
                    service_id: &g.service_id,
                    slug: &g.slug,
                    runner: &g.runner,
                }),
                slug: g.slug.clone(),
                name: g.name.clone(),
                // the witness is the config name's suffix (4.7, D75); the data row's comparison in
                // lco-state takes the suffix of both sides, so stored whole names still match
                detail: lco_base::detail_suffix(&g.configpath).to_string(),
            })
            .collect();
        if !root.is_empty() && !check_signature(db, LUTRIS, root, &rows).ok()? {
            tracing::warn!(
                root,
                "state.db describes another Lutris library; identities not scanned"
            );
            return None;
        }
        let plan = scan(db, LUTRIS, &rows, true, now).ok()?;
        if plan.skipped {
            return None;
        }
        let mut out = Identity::default();
        for g in games {
            let key = plan.keys.get(&g.id.to_string())?.clone();
            out.by_key.insert(key.clone(), g.id);
            out.by_id.insert(g.id, key);
        }
        // Lutris's own playtime is the baseline for games no store reports (r6-SE-7)
        if db.conn.execute_batch("BEGIN IMMEDIATE").is_ok() {
            for g in games.iter().chain(uninstalled) {
                if let Some(key) = plan.keys.get(&g.id.to_string()) {
                    let _ = db.set_lutris_baseline(key, g.playtime_hours, g.lastplayed, now);
                }
            }
            let _ = db.conn.execute_batch("COMMIT");
        }
        let mut stale = stale_category_ids(db).unwrap_or_default();
        let mut blocked = Vec::new();
        if too_many_stale(stale.len(), games.len() + uninstalled.len()) {
            tracing::warn!(
                ids = stale.len(),
                "many game ids changed owner at once (an older Lutris database?); \
                 their Lutris categories are left alone"
            );
            for (k, _) in &stale {
                let _ = lco_state::identity::clear_cats_stale(db, k);
            }
            blocked = std::mem::take(&mut stale);
        }
        // phase 4 spec 4.7 (r28-LD-1): many ids taken over at once (an older pga.db put back):
        // lco-state flags none of them and parks the old identities; the user is told as above
        if lco_state::identity::mass_reuse(&plan) {
            blocked.extend(
                plan.replaced
                    .iter()
                    .filter_map(|id| Some((plan.keys.get(id)?.clone(), id.parse::<i64>().ok()?))),
            );
        }
        let row_keys = games
            .iter()
            .chain(uninstalled)
            .filter_map(|g| Some((g.id, plan.keys.get(&g.id.to_string())?.clone())))
            .collect();
        Some(StateScan {
            identity: out,
            stale_categories: stale,
            stale_blocked: blocked,
            mass_reuse: lco_state::identity::mass_reuse(&plan),
            replaced: plan.replaced.len(),
            row_keys,
            categories: None,
            reconcile_toast: None,
        })
    }

    /// Key of a library row.
    pub fn key(&self, id: i64) -> String {
        self.by_id.get(&id).cloned().unwrap_or_default()
    }

    /// [`Identity::key`] without a copy ("" when the row has no key).
    pub fn key_str(&self, id: i64) -> &str {
        self.by_id.get(&id).map_or("", String::as_str)
    }

    /// Library row of a key (None when the game is gone).
    pub fn id(&self, key: &str) -> Option<i64> {
        self.by_key.get(key).copied()
    }

    /// Give `id` the key `key` (an id the scan did not key keeps the one it had).
    pub fn insert(&mut self, id: i64, key: String) {
        if key.is_empty() {
            return;
        }
        if let Some(old) = self.by_id.insert(id, key.clone()) {
            self.by_key.remove(&old);
        }
        self.by_key.insert(key, id);
    }

    /// Every key of this snapshot.
    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.by_key.keys()
    }

    /// The keys of `games` for a new library snapshot before the state.db scan answers (spec 9,
    /// r24-HX-5): an id that is still the same game (same fingerprint as in `old`) keeps its key;
    /// any other game gets the interim key of its fingerprint, never one already in use and never
    /// one `used` names (a key the session gave out before: an old key that a remap still points
    /// at another game, verification 3, defects-1). Returns the keys, the ids that got an interim
    /// key, and the ids that are another game now.
    pub fn provisional(
        &self,
        old: &HashMap<i64, String>,
        games: &[Game],
        used: &dyn Fn(&str) -> bool,
    ) -> (
        Identity,
        std::collections::HashSet<i64>,
        std::collections::HashSet<i64>,
    ) {
        let mut out = Identity::default();
        let mut interim = std::collections::HashSet::new();
        let mut other = std::collections::HashSet::new();
        let mut later = Vec::new();
        for g in games {
            let fp = fingerprint(g);
            match old.get(&g.id) {
                Some(ofp) if *ofp == fp && !self.key(g.id).is_empty() => {
                    out.insert(g.id, self.key(g.id));
                }
                prev => {
                    if prev.is_some() {
                        other.insert(g.id);
                    }
                    later.push((g.id, fp));
                }
            }
        }
        let mut seen: HashMap<String, u32> = HashMap::new();
        for (id, fp) in later {
            let n = seen.entry(fp.clone()).or_insert(0);
            let key = loop {
                *n += 1;
                let k = key_of_fingerprint(&fp, *n);
                if out.id(&k).is_none() && !used(&k) {
                    break k;
                }
            };
            out.insert(id, key);
            interim.insert(id);
        }
        (out, interim, other)
    }
}

/// What one identity scan needs (E3-5f.3: moved from the Hub so the NXE console runs it without lco-ui).
pub struct ScanJob<'a> {
    /// the one state.db connection
    pub state: &'a crate::query::SharedState,
    /// the Lutris folders of a world loaded from Lutris (`None`: demo data, never reconciled, D70)
    pub paths: Option<&'a lco_core::paths::LutrisPaths>,
    /// the installed games and the uninstalled rows of the snapshot to key
    pub games: &'a [Game],
    pub uninstalled: &'a [Game],
    /// the canonical path of pga.db ("" = no library guard)
    pub root: &'a str,
    pub now: i64,
    /// `Config::clean_stale_categories`
    pub clean_stale: bool,
    /// this request's number, and the newest request's: a scan older than the newest writes nothing
    pub seq: u64,
    pub newest: &'a std::sync::atomic::AtomicU64,
}

/// The canonical path of pga.db, the library guard of the identity scan: a link or a ../
/// spelling is the same library. File work: the scan's worker calls it, never the UI thread.
pub fn pga_root(pga: &std::path::Path) -> String {
    std::fs::canonicalize(pga)
        .unwrap_or_else(|_| pga.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

/// pga.db's categories (id, exact name) for the reconcile of 4.5; `None` when the read failed
/// (the reconcile then does nothing, 4.5 guard). A read never writes.
fn read_pga_categories(paths: &lco_core::paths::LutrisPaths) -> Option<Vec<(i64, String)>> {
    // a read under `Off` never writes, so it needs no backup folder
    let w = lco_core::categories::Writer::new(
        paths.clone(),
        std::path::PathBuf::new(),
        lco_core::policy::WritePolicy::Off("a read".into()),
    );
    w.pga_categories()
        .inspect_err(|e| tracing::warn!("cannot read the Lutris categories: {e}"))
        .ok()
}

/// The identity scan (spec 9; r21-HB-3, r24-HX-9): the daily housekeeping of state.db, then the
/// keys of the games minted and remembered in state.db, the Lutris playtime baseline, and the
/// ids whose old category rows wait for the clean-up. It takes the state.db mutex and writes, so
/// it runs on a worker. `None`: the scan failed or was refused (another library), or a newer
/// request exists. The check and every write are under one hold of the lock.
pub fn run_scan(job: ScanJob<'_>) -> Option<StateScan> {
    use std::sync::atomic::Ordering::SeqCst;
    let ScanJob {
        state,
        paths,
        games,
        uninstalled,
        root,
        now,
        clean_stale,
        seq,
        newest,
    } = job;
    // pga.db's categories, read before the state.db lock is taken (a busy pga.db waits here)
    let pga = paths.map(read_pga_categories);
    let db = state.lock().unwrap_or_else(|p| p.into_inner());
    if seq < newest.load(SeqCst) {
        tracing::debug!("identity scan {seq} skipped: a newer one was asked for");
        return None;
    }
    let _ = db.housekeeping(now);
    let mut s = Identity::scan_state(games, uninstalled, root, &db, now)?;
    if !clean_stale && !s.stale_categories.is_empty() {
        // the user turned the clean-up off: keep the new keys, touch no category
        for (k, _) in std::mem::take(&mut s.stale_categories) {
            let _ = lco_state::identity::clear_cats_stale(&db, &k);
        }
    }
    // 4.5: the registry follows Lutris after every load of a real, accepted library (a scan
    // that got here with a root passed `check_signature`); demo data is never reconciled
    if let Some(read) = pga {
        let cats: Option<Vec<lco_state::PgaCategory>> = read.map(|cats| {
            cats.into_iter()
                .filter(|(_, n)| !lco_state::category::is_lutris_reserved(n))
                .map(|(id, name)| lco_state::PgaCategory {
                    id,
                    members: games
                        .iter()
                        .chain(uninstalled)
                        .filter(|g| g.categories.contains(&name))
                        .filter_map(|g| s.row_keys.get(&g.id).cloned())
                        .collect(),
                    name,
                })
                .collect()
        });
        match db.reconcile_console_categories(cats.as_deref(), !root.is_empty(), s.mass_reuse, now)
        {
            Ok(r) => {
                if let Some(skip) = r.skipped {
                    tracing::info!("category reconcile skipped: {skip:?}");
                }
                s.reconcile_toast = r.toast;
            }
            Err(e) => tracing::warn!("category reconcile failed: {e}"),
        }
    }
    s.categories = db
        .console_categories()
        .inspect_err(|e| tracing::warn!("cannot read the category registry: {e}"))
        .ok();
    Some(s)
}

/// The identity scan for a run with no Hub (the NXE console, E3-5e.3b): the library as Lutris has it now, keyed in
/// `state` by the same scan the Hub runs. Runs on a worker thread. The number of installed games that got a new key;
/// `None`: refused or failed.
pub fn scan_library(
    paths: &lco_core::paths::LutrisPaths,
    clean_stale: bool,
    state: crate::query::SharedState,
) -> Option<usize> {
    let active = |db: &lco_state::StateDb| -> std::collections::HashSet<String> {
        lco_state::identity::identities(&db.conn, lco_state::identity::LUTRIS)
            .unwrap_or_default()
            .into_iter()
            .filter(|i| i.state == lco_state::identity::IdState::Active)
            .map(|i| i.source_id)
            .collect()
    };
    let lib = match lco_core::library::Library::load(paths) {
        Ok(l) => l,
        Err(e) => {
            tracing::debug!("identity scan: the library is not read: {e}");
            return None;
        }
    };
    let before = active(&state.lock().unwrap_or_else(|p| p.into_inner()));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let root = pga_root(&paths.pga_path);
    let newest = std::sync::atomic::AtomicU64::new(1);
    run_scan(ScanJob {
        state: &state,
        paths: Some(paths),
        games: lib.games(),
        uninstalled: lib.uninstalled(),
        root: &root,
        now,
        clean_stale,
        seq: 1,
        newest: &newest,
    })?;
    let after = active(&state.lock().unwrap_or_else(|p| p.into_inner()));
    Some(after.difference(&before).count())
}

#[cfg(test)]
#[path = "scan_tests.rs"]
mod tests;
