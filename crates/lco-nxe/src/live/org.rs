// SPDX-License-Identifier: GPL-3.0-only
//! The filter layer of NXE (E3-5e.3): `lco-org`'s brain (facets, sort, group, presets, the query engine) behind Live.
//!
//! The brain runs against [`lco_org::OrgHost`]; [`Host`] is that host for Live. The Org (its state connection, the
//! query engine and its worker thread) exists only while it is needed: it is made when the `filter` layer opens (or a
//! filter callback arrives) and dropped when the layer is closed and nothing is filtered, grouped or sorted by the engine
//! (a `Drop` of the slot ends the worker). Nothing of it exists after Live starts.
//!
//! The list: while the engine's answer is in use ([`lco_org::active`]) the games of the Library are the engine's keys,
//! mapped to Live's keys by the identity table of state.db (`game_identity`: engine key -> Lutris game id). A game with
//! no identity is left out of a filtered view and said once per layer ("N games are not in the filter yet"). Otherwise
//! the list is Live's own. The words of the panel (sorts, facets, chips, presets) go out as typed parts.
use super::*;
use lco_api::fill::{GameList, LibraryState, PresetsState};
use lco_api::mirror::Game;
use lco_api::page_family::{LibraryPart as L, PresetsPart as P};
use lco_org::query::{ListOut, SharedState};
use lco_org::{
    EntrySpec, Extras, Org, OrgAsk, OrgHost, OrgUndoSpec, OrgWrote, PickSpec, Place as OrgPlace,
    Plain, PlainChange, ViewScope, World,
};
use lco_rules::FilterState;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

/// One section of the engine's grouped list, as the Library draws it.
#[derive(Debug, PartialEq)]
pub(super) struct Sect {
    pub(super) id: String,
    pub(super) title: String,
    /// the games of the group (a collapsed one keeps its count and shows none)
    pub(super) count: usize,
    pub(super) keys: Vec<String>,
}

/// The engine's list in Live's keys.
#[derive(Debug, PartialEq)]
pub(super) struct Engined {
    /// Recently played keeps Live's own order and takes the engine's set
    pub(super) only: Option<HashSet<String>>,
    /// the games shown, in order (the sections' games concatenated when grouped)
    pub(super) order: Option<Vec<String>>,
    pub(super) sections: Option<Vec<Sect>>,
    /// how many games the grouped list has: one that is in several groups counts once, those of a collapsed group count
    pub(super) grouped: usize,
}

/// What `show_view_with` takes from the Org.
pub(super) struct ViewOrg {
    /// games with no identity: the engine's list does not have them
    pub(super) unknown: usize,
    pub(super) eng: Option<Engined>,
    /// the Org does not push the sort and group words (its fields have not arrived): the view puts its own
    pub(super) own_words: bool,
}

/// The engine's answer as Live's list. `allowed` says whether a Live key belongs to the view (a category, a source).
pub(super) fn engine_view(
    list: &ListOut,
    to_live: &HashMap<String, String>,
    allowed: impl Fn(&str) -> bool,
    collapsed: Option<&HashSet<String>>,
    recent: bool,
) -> Engined {
    let live_of = |k: &String| to_live.get(k).filter(|l| allowed(l)).cloned();
    match (&list.grouped, recent) {
        (Some(g), false) => {
            let (mut order, mut sections) = (Vec::new(), Vec::new());
            for grp in &g.groups {
                let keys: Vec<String> = grp.keys.iter().filter_map(live_of).collect();
                if keys.is_empty() {
                    continue;
                }
                let count = keys.len();
                let shown = if collapsed.is_some_and(|c| c.contains(&grp.id)) {
                    Vec::new()
                } else {
                    keys
                };
                order.extend(shown.iter().cloned());
                sections.push(Sect {
                    id: grp.id.clone(),
                    title: grp.title.clone(),
                    count,
                    keys: shown,
                });
            }
            Engined {
                only: None,
                order: Some(order),
                sections: Some(sections),
                grouped: g.keys.iter().filter_map(live_of).count(),
            }
        }
        (g, _) => {
            let all = match g {
                Some(g) => &g.keys,
                None => &list.keys,
            };
            let keys: Vec<String> = all.iter().filter_map(live_of).collect();
            if recent {
                Engined {
                    only: Some(keys.into_iter().collect()),
                    order: None,
                    sections: None,
                    grouped: 0,
                }
            } else {
                Engined {
                    only: None,
                    order: Some(keys),
                    sections: None,
                    grouped: 0,
                }
            }
        }
    }
}

/// The engine's key -> Live's key of the active identities, and how many of `rows` have none.
pub(super) fn build_idents<'a>(
    ids: &[lco_state::identity::Identity],
    rows: impl Iterator<Item = &'a str>,
) -> (HashMap<String, String>, usize) {
    let map: HashMap<String, String> = ids
        .iter()
        .filter(|i| i.state == lco_state::identity::IdState::Active)
        .map(|i| (i.game_key.clone(), i.source_id.clone()))
        .collect();
    let known: HashSet<&str> = map.values().map(String::as_str).collect();
    let unknown = rows.filter(|k| !known.contains(k)).count();
    (map, unknown)
}

/// The user's collections, each with its games.
fn collections_of(rows: &[Row]) -> BTreeMap<&str, BTreeSet<i64>> {
    let mut all: BTreeMap<&str, BTreeSet<i64>> = BTreeMap::new();
    for r in rows {
        for c in &r.categories {
            all.entry(c).or_default().insert(r.id);
        }
    }
    all
}

/// the words of "N games are not in the filter yet"
pub(super) fn unknown_text(n: usize) -> String {
    if n == 1 {
        "1 game is not in the filter yet".into()
    } else {
        format!("{n} games are not in the filter yet")
    }
}

fn view_id(v: &View) -> String {
    match v {
        View::All => "all".into(),
        View::Recent => "recent".into(),
        View::Favourites => "favourites".into(),
        View::Category(c) => format!("cat:{c}"),
        View::Source(x) => format!("source:{x}"),
        View::Hidden => "hidden".into(),
    }
}

/// The registry field the engine groups by for one of Live's own groups.
pub(super) fn seed_group(live: &str) -> Option<&'static str> {
    match live {
        "runner" => Some("core.runner"),
        "platform" => Some("core.platform"),
        "source" => Some("core.store"),
        _ => None,
    }
}

/// [`seed_group`] when no game is left out of the engine's list (`unknown` is 0), else nothing.
pub(super) fn group_seed(live: &str, unknown: usize) -> Option<&'static str> {
    if unknown == 0 { seed_group(live) } else { None }
}

/// The empty note while games wait for their identity and the engine shows none (never "Lutris has no games yet").
pub(super) const NOT_IN_FILTER_YET: &str = "These games are not in the filter yet.";

/// Run the identity scan on a connection of its own: the Org's connection sits behind a mutex the UI thread locks
/// (`org_idents`), and the scan holds its connection for seconds. WAL readers do not wait for the scan's writes.
fn scan_on_own(scan: &crate::IdentityScan, path: &std::path::Path) -> Option<usize> {
    let db = match lco_state::StateDb::open(path) {
        Ok(db) => db,
        Err(e) => {
            tracing::debug!("identity scan: state.db is not opened: {e}");
            return None;
        }
    };
    scan(std::sync::Arc::new(std::sync::Mutex::new(db)))
}

/// A write job on the writer thread: a panic ends as a failed write, so the busy mark still clears.
pub(super) fn run_job(job: Box<dyn FnOnce() -> OrgWrote + Send>) -> OrgWrote {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(job)).unwrap_or_else(|_| OrgWrote {
        result: Err(lco_state::Error::Io(std::io::Error::other(
            "the save stopped",
        ))),
        set_preset: None,
        clear_preset: None,
        editor: None,
        undo: None,
    })
}

/// The layer the brain's one-of lists use (the Picker's)
const PICK_LAYER: &str = "add-to-category";

/// An entry of the brain (a preset's name, a facet's search)?
pub(super) fn is_org_owner(owner: &str) -> bool {
    owner == lco_org::OWNER_PRESET_NEW
        || owner.starts_with(lco_org::OWNER_PRESET_RENAME)
        || owner.starts_with(lco_org::OWNER_FACET_SEARCH)
        || lco_org::is_manage_owner(owner)
        || lco_org::is_rules_owner(owner)
}

/// Everything of the Org: the state and the adapter's copies of what the brain fills.
pub(super) struct OrgSlot {
    org: Org,
    state: SharedState,
    state_path: PathBuf,
    pga_path: PathBuf,
    /// engine key -> Live key
    to_live: HashMap<String, String>,
    /// Live key -> engine key
    to_engine: HashMap<String, String>,
    unknown: usize,
    lib: LibraryState,
    presets: PresetsState,
    /// the toast of the unknown games was said for this open of the layer
    told: bool,
    pending_delete: Option<(i64, String)>,
    /// the filter left the Library family: the slot goes after the call
    leaving: bool,
    /// a write is out
    busy: bool,
    /// the empty state words were pushed by the brain (to be put back)
    empty_pushed: bool,
}

/// The routes that show the list itself.
fn is_list(route: &str) -> bool {
    matches!(route, "library" | "collection" | "hidden")
}

impl OrgSlot {
    /// Does anything of the Org still count (a filter, a preset, an engine sort or group, the layer, a write)?
    fn wanted(&self, layer: bool) -> bool {
        layer
            || self.busy
            || !lco_org::org_rule::is_empty(&self.org.filter)
            || !self.org.group.is_empty()
            || self.org.sort.is_some()
            || self.org.preset.is_some()
            // the editor's page holds the Org; a name, a field or a question on its way only while its entry,
            // list or dialog is up (`layer`), or the Org would stay for something nobody can answer
            || lco_org::pending_page(&self.org)
            || (layer && lco_org::pending(&self.org))
    }
}

/// The adapter: Live as the brain's host, for the length of one call.
pub(super) struct Host<'a> {
    live: &'a Rc<Live>,
    s: &'a mut OrgSlot,
}

pub(super) struct LiveOrg;

impl LiveOrg {
    /// Run `f` on the Org (made when there is none); `None` when it cannot be made or is running already.
    pub(super) fn run_host<R>(live: &Rc<Live>, f: impl FnOnce(&mut Host<'_>) -> R) -> Option<R> {
        Self::run_host_with(live, true, f)
    }

    /// [`Self::run_host`] that makes a plain Org when `seed` is false: no identity read, and Live's group stays
    /// Live's, so the Org holds nothing that keeps it past the one write it was made for (a context-menu Undo).
    pub(super) fn run_host_with<R>(
        live: &Rc<Live>,
        seed: bool,
        f: impl FnOnce(&mut Host<'_>) -> R,
    ) -> Option<R> {
        if live.org.borrow().is_none() && !live.org_make_with(seed) {
            return None;
        }
        let mut slot = live.org.borrow_mut().take()?;
        live.org_in.set(true);
        let r = {
            let mut h = Host { live, s: &mut slot };
            f(&mut h)
        };
        live.org_in.set(false);
        let layer = live.layers.borrow().iter().any(|l| l.0 == "filter") || live.org_ui_open();
        let leaving = slot.leaving;
        if !leaving && slot.wanted(layer) {
            *live.org.borrow_mut() = Some(slot);
            if live.org_again.replace(false) {
                Self::again(live);
            }
        } else {
            live.org_again.set(false);
            drop(slot);
            live.org_gone(leaving);
        }
        Some(r)
    }

    /// One more round for a `show_view` that came while the brain ran.
    fn again(live: &Rc<Live>) {
        Self::run_host(live, |h| h.rebuild());
    }

    /// The brain's handler on the Org when it is there: an answer (a wake, a write) that comes after the Org was
    /// dropped is dropped too and never makes a new one.
    pub(super) fn run(live: &Rc<Live>, f: impl FnOnce(&mut dyn OrgHost)) {
        if live.org.borrow().is_none() {
            tracing::debug!("org: a late answer for a dropped Org is dropped");
            return;
        }
        Self::run_host(live, |h| f(h));
    }

    /// The Org answers for the view: true when it did (or will, after the call that runs now).
    pub(super) fn rebuild(live: &Rc<Live>) -> bool {
        if live.org_in.get() {
            live.org_again.set(true);
            return true;
        }
        if live.org.borrow().is_none() {
            return false;
        }
        Self::run_host(live, |h| h.rebuild()).is_some()
    }
}

impl Live {
    /// An entry or list of the brain is on screen: the Org stays, whatever the filter says (its answer needs the state
    /// the call before left in it). Read off the layer stack, which is what is really open.
    fn org_ui_open(&self) -> bool {
        let layers = self.layers.borrow();
        (layers.iter().any(|l| l.0 == "osk")
            && self
                .entry
                .borrow()
                .as_ref()
                .is_some_and(|e| is_org_owner(&e.owner)))
            || (layers.iter().any(|l| l.0 == PICK_LAYER) && self.org_owns_picker())
    }

    /// Make the Org (its state connection; the worker starts with the first request). False with a toast when it cannot.
    pub(super) fn org_make(self: &Rc<Live>) -> bool {
        self.org_make_with(true)
    }

    /// [`Self::org_make`]; without `seed` the identities are not read and Live's group is not moved.
    fn org_make_with(self: &Rc<Live>, seed: bool) -> bool {
        if self.org.borrow().is_some() {
            return true;
        }
        let Some(state_path) = self.state_db_path() else {
            self.toast("Organizing is not available: the console's data file is not open");
            return false;
        };
        let db = match lco_state::StateDb::open(&state_path) {
            Ok(d) => d,
            Err(e) => {
                tracing::warn!("the organizing state is not open: {e}");
                self.toast("Organizing is not available: the console's data file is not open");
                return false;
            }
        };
        let mut slot = Box::new(OrgSlot {
            org: Org::default(),
            state: Arc::new(Mutex::new(db)),
            state_path,
            pga_path: self.paths.pga_path.clone(),
            to_live: HashMap::new(),
            to_engine: HashMap::new(),
            unknown: 0,
            lib: LibraryState::default(),
            presets: PresetsState::default(),
            told: false,
            pending_delete: None,
            leaving: false,
            busy: false,
            empty_pushed: false,
        });
        if seed {
            self.org_idents(&mut slot);
            self.org_seed(&mut slot);
        }
        *self.org.borrow_mut() = Some(slot);
        if seed {
            self.org_scan_start();
        }
        true
    }

    /// A group of Live's own list goes to the engine, which owns it from then on: only when every game Live lists has an
    /// identity (else the engine's list would be shorter than Live's and the grouped list would go empty).
    fn org_seed(&self, slot: &mut OrgSlot) {
        let live_group = self.group.borrow().clone();
        if slot.org.group.is_empty()
            && let Some(id) = group_seed(&live_group, slot.unknown)
        {
            slot.org.group = id.into();
            *self.group.borrow_mut() = "none".into();
        }
    }

    /// The identity table again (the games the engine knows, by the key of the library).
    fn org_idents(&self, slot: &mut OrgSlot) {
        let ids = {
            // never wait here: a writer holds this lock while it waits for the file (the identity scan's
            // transaction can be open for a while), and the UI thread must not stand in that queue. The
            // maps stay as they were; the scan's answer reads them again.
            let db = match slot.state.try_lock() {
                Ok(d) => d,
                Err(std::sync::TryLockError::Poisoned(p)) => p.into_inner(),
                Err(std::sync::TryLockError::WouldBlock) => {
                    tracing::debug!("org: the state is busy, the identity maps stay as they are");
                    return;
                }
            };
            lco_state::identity::identities(&db.conn, lco_state::identity::LUTRIS)
        };
        let ids = match ids {
            Ok(i) => i,
            Err(e) => {
                tracing::warn!("the game identities are not read: {e}");
                Vec::new()
            }
        };
        let rows = self.rows.borrow();
        let (map, unknown) = build_idents(&ids, rows.iter().map(|r| r.key.as_str()));
        slot.to_engine = map.iter().map(|(k, v)| (v.clone(), k.clone())).collect();
        slot.to_live = map;
        slot.unknown = unknown;
        if unknown > 0 {
            tracing::warn!(
                "{unknown} games have no identity yet and are left out of a filtered view"
            );
        }
    }

    /// `read_library` read the games again (`was`: those of the reading before, none at the start).
    pub(super) fn org_library_read(&self, was: &[Row]) {
        self.org_follow();
        // Collections are followed one change at a time, also while there is no Org: of several that went at once the
        // scan would believe none.
        let is_changed =
            || !was.is_empty() && collections_of(was) != collections_of(&self.rows.borrow());
        if self.org_on() || self.org_in.get() || is_changed() {
            self.org_scan_start();
        }
    }

    /// The identity table follows the games (only when the Org exists) and the engine asks anew.
    fn org_follow(&self) {
        self.org_gen.set(self.org_gen.get() + 1);
        let Some(mut slot) = self.org.borrow_mut().take() else {
            return;
        };
        self.org_idents(&mut slot);
        slot.org.sent.clear();
        slot.org.data_gen += 1;
        *self.org.borrow_mut() = Some(slot);
    }

    /// The layer set changed: the Org goes when the layer is gone and nothing needs it.
    pub(super) fn org_settle(&self) {
        if self.org.borrow().is_none() || self.org_in.get() {
            return;
        }
        if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) {
            LiveOrg::run_host(&h, |_| ());
        }
    }

    /// The filter layer opened: the Org is made, the layer's words are filled, the unknown games are said once
    /// (after the scan of their identities when one was started: its answer says what is left).
    pub(super) fn org_opened(self: &Rc<Live>) {
        let scanning = self.org_scan_on.get();
        LiveOrg::run_host(self, |h| {
            h.s.told = false;
            h.rebuild();
            if h.s.unknown > 0 && !h.s.told && !scanning {
                h.s.told = true;
                h.live.toast(&unknown_text(h.s.unknown));
            }
        });
    }

    /// Start the identity scan on a worker thread. It keys the games, and it brings into state.db what the engine does not
    /// read from Lutris itself: the collections, the hours, the last starts. So one runs whenever an Org is made, and after
    /// every reading of the library while there is one. True: one runs. Never at start.
    fn org_scan_start(&self) -> bool {
        let (Some(scan), Some(path)) = (self.identity_scan(), self.state_db_path()) else {
            return false;
        };
        if self.org_scan_on.replace(true) {
            // what that one has read may be older than what changed now
            self.org_scan_more.set(true);
            return true;
        }
        let is_started = std::thread::Builder::new()
            .name("lco-identity-scan".into())
            .spawn(move || {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    scan_on_own(&scan, &path)
                }))
                .unwrap_or(None);
                // its own way back: never `LiveOrg::run`, which would be an Org made by a late answer
                post(move |h| h.org_scan_done(r));
            })
            .is_ok();
        self.org_scan_on.set(is_started);
        is_started
    }

    /// The scan answered (UI thread). If the Org is alive its identity map is read again and the view follows; if it
    /// was dropped the next `org_make` reads the map anyway. An Org is never made here.
    pub(super) fn org_scan_done(self: &Rc<Live>, made: Option<usize>) {
        self.org_scan_on.set(false);
        match made {
            Some(n) => tracing::debug!("identity scan: {n} games got a key"),
            None => tracing::debug!("identity scan: refused or failed"),
        }
        if self.org_scan_more.replace(false) && self.org_scan_start() {
            return;
        }
        self.org_scan_apply();
    }

    /// Read the map again and follow it (UI thread). Inside a call of the brain it waits and comes back through the
    /// event loop, so the games a scan keyed are never left out.
    fn org_scan_apply(self: &Rc<Live>) {
        if self.org_in.get() {
            post(|h| h.org_scan_apply());
            return;
        }
        if self.org.borrow().is_none() {
            return;
        }
        // not `org_library_read`, which would start the next scan
        self.org_follow();
        let tell = LiveOrg::run_host(self, |h| {
            h.live.org_seed(h.s);
            h.rebuild();
            let say = h.s.unknown > 0 && !h.s.told;
            if say {
                h.s.told = true;
            }
            say.then_some(h.s.unknown)
        })
        .flatten();
        if let Some(n) = tell {
            self.toast(&unknown_text(n));
        }
    }

    /// The route changed: the filter leaves with the Library family.
    pub(super) fn org_route(self: &Rc<Live>) {
        let p = self.top();
        if self.org.borrow().is_none() {
            // back on the list (a start that was called off): it has Live's order and words again, not those that left
            if self.org_left.get() && is_list(&p.route) {
                self.show_view_with(None);
            }
            return;
        }
        if !lco_org::library_family(&p.route, &p.params) {
            LiveOrg::run_host(self, |h| h.left_family());
        }
    }

    /// The Org is gone: the words of the panel go with it and the view is Live's own again.
    fn org_gone(self: &Rc<Live>, left: bool) {
        for p in [
            L::GroupModes(vec![]),
            L::SortLabel(String::new()),
            L::Facets(vec![]),
            L::Filters(vec![]),
            L::FilterSummary(String::new()),
            L::EmptyAction(String::new()),
            L::EmptyNote(String::new()),
        ] {
            self.spike.take_lib(p);
        }
        for p in [
            P::Items(vec![]),
            P::ActiveId(String::new()),
            P::Dirty(false),
            P::ActiveName(String::new()),
            P::OverwriteText(String::new()),
        ] {
            self.spike.take_presets(p);
        }
        // Live puts these once at its start: they are Live's own again, not empty
        self.put_plain_sorts();
        self.org_left.set(left);
        if !left && is_list(&self.top().route) {
            self.show_view_with(None);
        }
    }

    /// The brain exists (a filter, the layer, or an engine sort or group is on)?
    pub(super) fn org_on(&self) -> bool {
        self.org.borrow().is_some()
    }

    /// Run a handler of the brain on the Org (made if it is not there).
    pub(super) fn org_do<R>(self: &Rc<Live>, f: impl FnOnce(&mut dyn OrgHost) -> R) -> Option<R> {
        LiveOrg::run_host(self, |h| f(h))
    }

    /// The text of a preset name or a facet search changed: the brain checks the name / narrows the values.
    pub(super) fn org_entry_edited(&self) {
        let owner = match self.entry.borrow().as_ref() {
            Some(e) if is_org_owner(&e.owner) => e.owner.clone(),
            _ => return,
        };
        let _ = owner;
        if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) {
            LiveOrg::run_host(&h, |h| lco_org::entry_edited(h));
        }
    }

    /// Done on one of the brain's entries: a preset name is saved (or its fault shown), a facet search just closes.
    pub(super) fn org_commit(self: &Rc<Live>, e: Entry, value: &str) {
        if e.owner.starts_with(lco_org::OWNER_FACET_SEARCH) {
            self.sound("accept-layer");
            self.close_layer();
            return;
        }
        let owner = e.owner.clone();
        if self.org.borrow().as_ref().is_some_and(|s| s.busy) {
            // a write is out: the name stays in the field and nothing closes as if it were saved
            *self.entry.borrow_mut() = Some(e);
            self.sound("error");
            self.toast("Still saving. Try again in a moment.");
            return;
        }
        // the brain reads the entry back for its fault line: it stays while it is asked
        *self.entry.borrow_mut() = Some(e);
        let ok = LiveOrg::run_host(self, |h| {
            if let Some(r) = lco_org::manage_commit(h, &owner, value) {
                return r;
            }
            if let Some(r) = lco_org::rules_commit(h, &owner, value) {
                return r;
            }
            lco_org::preset_commit(h, &owner, value)
        })
        .unwrap_or(true);
        if ok {
            *self.entry.borrow_mut() = None;
            self.sound("accept-layer");
            // the step may have opened a list over the entry (a new field's type): the entry goes from beneath it
            let list_over = self
                .layers
                .borrow()
                .last()
                .is_some_and(|l| l.0 == PICK_LAYER);
            if list_over {
                self.layers.borrow_mut().retain(|l| l.0 != "osk");
                self.push_layer();
            } else {
                self.close_layer();
            }
            self.org_settle();
        } else {
            self.sound("error");
        }
    }

    /// The list of the brain (the layer of the Picker) leaves the layer stack, wherever it is in it.
    pub(super) fn drop_pick_layer(&self) {
        self.put("Picker", "open", b(false));
        let had = {
            let mut l = self.layers.borrow_mut();
            let n = l.len();
            l.retain(|x| x.0 != PICK_LAYER);
            n != l.len()
        };
        if had {
            self.push_layer();
        }
    }

    /// B on an entry of the editors: the rule's half-made step goes (a value entry also takes its list down).
    pub(super) fn org_entry_cancelled(self: &Rc<Live>, owner: &str) {
        if !(lco_org::is_rules_owner(owner) || lco_org::is_manage_owner(owner)) {
            return;
        }
        let o = owner.to_string();
        LiveOrg::run(self, |h| lco_org::rules_entry_cancelled(h, &o));
        if owner == lco_org::OWNER_VALUE {
            self.drop_pick_layer();
        }
        self.org_settle();
    }

    /// The Picker on screen is one of the brain's lists?
    pub(super) fn org_owns_picker(&self) -> bool {
        lco_org::is_pick_owner(&text(&self.get("Picker", "owner")))
    }

    /// A row of the brain's list was chosen (`Picker.pick`): true when the list was the brain's.
    pub(super) fn org_picked(self: &Rc<Live>, id: &str) -> bool {
        let owner = text(&self.get("Picker", "owner"));
        if !lco_org::is_pick_owner(&owner) {
            return false;
        }
        let id = id.to_string();
        LiveOrg::run_host(self, |h| {
            lco_org::picked(h, &owner, &id);
        });
        true
    }

    /// B on the brain's list: true when the list was the brain's.
    pub(super) fn org_pick_cancelled(self: &Rc<Live>) -> bool {
        let owner = text(&self.get("Picker", "owner"));
        if !lco_org::is_pick_owner(&owner) {
            return false;
        }
        LiveOrg::run(self, |h| lco_org::pick_cancelled(h, &owner));
        self.sound("close");
        self.drop_pick_layer();
        self.org_settle();
        true
    }

    /// `Toasts.activate`: the Undo the toast offers runs on the writer, like any other organize write.
    pub(super) fn org_undo_run(self: &Rc<Live>) {
        // the spec stays on offer until the write is really under way: a busy writer or a failed Org keeps it
        let Some(spec) = self.org_undo.borrow().clone() else {
            return;
        };
        let what = self.org_undo_what.borrow().clone();
        let again = |live: &Rc<Live>, spec: OrgUndoSpec| {
            live.toast_with(
                lco_core::ui_words::UNDO_AGAIN_TOAST,
                "info",
                lco_core::ui_words::UNDO_WORD,
            );
            live.org_undo_set(spec, &what);
        };
        let spec2 = spec.clone();
        // a plain Org: no identity read and Live's group stays Live's, so it ends with this one write
        // (while the write runs `busy` keeps it; the answer ends it)
        let started = LiveOrg::run_host_with(self, false, |h| {
            let Some(db) = h.write_state() else {
                // the writer is busy: its own notice is replaced by the one that says the Undo stays
                again(h.live, spec2);
                return false;
            };
            h.live.org_undo_clear();
            h.live.put("Toasts", "items", rows(vec![]));
            let name_back = match &spec2 {
                OrgUndoSpec::Renamed { kind, id, old } if kind == "playlists" => {
                    Some((*id, old.clone()))
                }
                _ => None,
            };
            h.write(Box::new(move || {
                let r = {
                    let db = db.lock().unwrap_or_else(|p| p.into_inner());
                    lco_org::run_undo(&db, &spec2)
                };
                OrgWrote {
                    // an open editor on that playlist shows the name that came back
                    editor: name_back
                        .filter(|_| r.is_ok())
                        .map(|name| lco_org::EditorAfter {
                            saved: None,
                            name: Some(name),
                            id: None,
                        }),
                    result: r,
                    set_preset: None,
                    clear_preset: None,
                    undo: None,
                }
            }));
            true
        });
        // the Org could not be made: its own notice stays, and the Undo is put back with no notice of ours
        if started.is_none() && self.org_undo.borrow().is_none() {
            self.org_undo_set(spec, &what);
        }
    }

    /// B on the Rules editor's page: the brain's `rules_cancel` (it asks first when the rule has changes that are
    /// not saved, and the page goes back from `rules_left`). False when the page is not an editor's, or no Org
    /// holds one (then B is the plain back).
    pub(super) fn org_rules_back(self: &Rc<Live>) -> bool {
        if !self.top().params.starts_with("rules:") || self.org.borrow().is_none() {
            return false;
        }
        // B asks for itself: a change that waited from an earlier question is not this one
        self.rules_leave.borrow_mut().clear();
        LiveOrg::run(self, |h| lco_org::rules_cancel(h));
        true
    }

    /// May a route change leave the page it is on? A dirty Rules editor asks "Leave without saving?" first and the
    /// change waits (`rules_leave`); on Discard it is carried out (`org_rules_answered`). A change that stays on
    /// a `rules:` page, or leaves a page that is not an editor, goes through.
    pub(super) fn org_rules_may_leave(
        self: &Rc<Live>,
        old: &Place,
        new: &Place,
        next: &[Place],
        action: &str,
    ) -> bool {
        // an old waiting change goes first, whatever this change is (a dialog that went away unanswered, a change
        // that stays on a `rules:` page)
        self.rules_leave.borrow_mut().clear();
        if !old.params.starts_with("rules:")
            || new.params.starts_with("rules:")
            || self.org.borrow().is_none()
        {
            return true;
        }
        let mut asked = false;
        LiveOrg::run(self, |h| asked = lco_org::rules_guard(h));
        self.rules_leave
            .borrow_mut()
            .may_leave(|| asked, || (next.to_vec(), action.to_string()))
    }

    /// The answer to a question of the Rules editor. A Discard that was asked by a route change carries the change
    /// out (the editor's own `rules_left` stays where it is meanwhile); anything else drops the waiting change.
    pub(super) fn org_rules_answered(self: &Rc<Live>, yes: bool) {
        // the gate stays set while the answer runs: the editor's `rules_left` must not go back meanwhile
        let mut ask = None;
        LiveOrg::run(self, |h| ask = h.org().rules_ask);
        LiveOrg::run(self, |h| lco_org::rules_ask_answered(h, yes));
        let waiting = self.rules_leave.borrow_mut().answered(ask, yes);
        if let Some((next, action)) = waiting {
            self.change(move |st| *st = next, &action);
        }
    }

    /// A choice of the delete question was made.
    pub(super) fn org_delete_answered(self: &Rc<Live>, yes: bool) {
        LiveOrg::run_host(self, |h| {
            if let Some((id, name)) = h.s.pending_delete.take()
                && yes
            {
                lco_org::delete_preset(h, id, name);
            }
        });
    }
}

impl Host<'_> {
    fn toast(&self, t: &str) {
        self.live.toast(t);
    }

    fn engined(&self) -> Option<Engined> {
        if !lco_org::active(self) {
            return None;
        }
        let list = self.s.org.list.clone()?;
        let v = self.live.view.borrow().clone();
        let recent = matches!(v, View::Recent);
        let rows = self.live.rows.borrow();
        let by_key: HashMap<&str, &Row> = rows.iter().map(|r| (r.key.as_str(), r)).collect();
        let allowed = |k: &str| by_key.get(k).is_some_and(|r| self.live.in_view(r, &v));
        let id = view_id(&v);
        Some(engine_view(
            &list,
            &self.s.to_live,
            allowed,
            self.s.org.collapsed.get(&id),
            recent,
        ))
    }

    /// The words of the panel out of what `fill` made (typed parts).
    fn push_words(&mut self, own_words: bool) {
        let live = self.live;
        let l = &self.s.lib;
        live.spike.take_lib(L::Filters(l.filters.clone()));
        let labels: Vec<String> = l.filters.iter().map(|f| f.label.clone()).collect();
        live.spike
            .take_lib(L::FilterSummary(lco_core::ui_words::filter_summary(
                &labels,
            )));
        // the empty state: the brain's words when it made them, else the view's own
        if l.empty_reason.is_empty() {
            if std::mem::replace(&mut self.s.empty_pushed, false) {
                live.spike.take_lib(L::EmptyAction(String::new()));
                live.spike.take_lib(L::EmptyNote(String::new()));
            }
        } else {
            self.s.empty_pushed = true;
            live.spike.take_lib(L::EmptyReason(l.empty_reason.clone()));
            live.spike.take_lib(L::EmptyAction(l.empty_action.clone()));
            live.spike.take_lib(L::EmptyNote(l.empty_note.clone()));
            let text = if l.empty_reason == "no-games" && self.s.unknown > 0 {
                NOT_IN_FILTER_YET.to_string()
            } else {
                lco_core::ui_words::library_empty_text(&l.empty_reason, &l.empty_note)
            };
            live.spike.take_lib(L::EmptyText(text));
            live.spike
                .take_lib(L::EmptyActionLabel(lco_core::ui_words::empty_action_label(
                    &l.empty_action,
                )));
        }
        if !own_words {
            live.spike.take_lib(L::Sorts(l.sorts.clone()));
            live.spike.take_lib(L::GroupModes(l.group_modes.clone()));
            live.spike.take_lib(L::Sort(l.sort.clone()));
            live.spike.take_lib(L::SortDesc(l.sort_desc));
            live.spike.take_lib(L::SortLabel(l.sort_label.clone()));
            live.spike
                .take_lib(L::SortDirText(lco_core::ui_words::sort_dir_text(
                    l.sort_desc,
                )));
            let sort_ids: Vec<&str> = l.sorts.iter().map(|c| c.id.as_str()).collect();
            live.spike
                .take_lib(L::SortIndex(lco_core::ui_words::index_of_id(
                    &sort_ids, &l.sort,
                )));
            let group_ids: Vec<&str> = l.group_modes.iter().map(|c| c.id.as_str()).collect();
            live.spike
                .take_lib(L::GroupIndex(lco_core::ui_words::group_index(
                    &group_ids,
                    &l.group_by,
                )));
            live.spike.take_lib(L::GroupBy(if l.group_by.is_empty() {
                "none".into()
            } else {
                l.group_by.clone()
            }));
            live.spike.take_lib(L::Facets(
                l.facets.iter().map(lco_api::fill::facet_words).collect(),
            ));
        }
        let p = &self.s.presets;
        live.spike.take_presets(P::Items(
            p.items
                .iter()
                .map(|x| lco_api::mirror::Preset {
                    count_text: lco_core::ui_words::plain_count_or_dash(
                        i64::from(x.count),
                        x.has_count,
                    ),
                    ..x.clone()
                })
                .collect(),
        ));
        live.spike.take_presets(P::ActiveId(p.active_id.clone()));
        live.spike.take_presets(P::Dirty(p.dirty));
        live.spike
            .take_presets(P::ActiveName(p.active_name.clone()));
        live.spike.take_presets(P::OverwriteText(
            lco_core::ui_words::presets_overwrite_text(&p.active_name),
        ));
    }
}

impl OrgHost for Host<'_> {
    fn org(&mut self) -> &mut Org {
        &mut self.s.org
    }
    fn org_ref(&self) -> &Org {
        &self.s.org
    }
    fn place(&self) -> OrgPlace {
        let p = self.live.top();
        OrgPlace {
            route: p.route,
            params: p.params,
            filter_open: self.live.layers.borrow().iter().any(|l| l.0 == "filter"),
            playlist_tab: None,
        }
    }
    fn view_scope(&self) -> ViewScope {
        let v = self.live.view.borrow();
        ViewScope {
            scope: match &*v {
                View::Favourites => lco_org::query::ScopeReq::Favourites,
                _ => lco_org::query::ScopeReq::All,
            },
            recent: matches!(*v, View::Recent),
        }
    }
    fn plain(&self) -> Plain {
        let (by, desc) = self.live.sort.borrow().clone();
        Plain {
            library_sort: by,
            desc,
            show_hidden: matches!(*self.live.view.borrow(), View::Hidden),
        }
    }
    fn set_plain(&mut self, change: PlainChange) {
        match change {
            PlainChange::Mode { key, desc, .. } => *self.live.sort.borrow_mut() = (key, desc),
            PlainChange::Desc(d) => self.live.sort.borrow_mut().1 = d,
            PlainChange::ClearGroup => *self.live.group.borrow_mut() = "none".into(),
        }
    }
    fn can_query(&self) -> bool {
        true
    }
    fn world(&self) -> World {
        let mut running: Vec<String> = self
            .live
            .running_keys()
            .iter()
            .filter_map(|k| self.s.to_engine.get(k).cloned())
            .collect();
        running.sort();
        let selected = self.live.selected.borrow().clone();
        World {
            state: Some(self.s.state.clone()),
            state_path: Some(self.s.state_path.clone()),
            pga_path: Some(self.s.pga_path.clone()),
            ext: None,
            ident_gen: self.live.org_gen.get(),
            now: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs() as i64),
            inline: false,
            running,
            selected: self.s.to_engine.get(&selected).cloned(),
        }
    }
    fn wake_fn(&self) -> Box<dyn Fn() + Send> {
        Box::new(|| {
            post(|h| {
                LiveOrg::run(h, |o| {
                    lco_org::drain_one(o);
                });
            });
        })
    }
    fn library(&mut self) -> &mut LibraryState {
        &mut self.s.lib
    }
    fn library_ref(&self) -> &LibraryState {
        &self.s.lib
    }
    fn presets_state(&mut self) -> &mut PresetsState {
        &mut self.s.presets
    }
    fn rebuild(&mut self) {
        lco_org::request(self);
        let own_words = !(lco_org::engine_ok(self) && self.s.org.fields.is_some());
        let eng = self.engined();
        let shown = self.live.show_view_with(Some(&ViewOrg {
            unknown: self.s.unknown,
            eng,
            own_words,
        }));
        // what `fill` reads of the view
        let id = view_id(&self.live.view.borrow());
        {
            let l = &mut self.s.lib;
            l.view_id = id;
            l.empty_reason.clear();
            l.games = if shown > 0 {
                GameList::from(vec![Game::new("shown", "shown")])
            } else {
                GameList::default()
            };
        }
        lco_org::fill(self);
        self.push_words(own_words);
    }
    fn refresh_due(&mut self) {}
    fn event(&mut self, text: String) {
        tracing::debug!("org: {text}");
    }
    fn failed_toast(&mut self, text: String) {
        self.toast(&text);
    }
    fn open_entry(&mut self, spec: EntrySpec) {
        self.live.put("TextEntry", "title", s(&spec.title));
        self.live.put("TextEntry", "hint", s(""));
        self.live
            .type_in("osk", Entry::new(&spec.owner, &spec.value));
    }
    fn entry(&self) -> (String, String) {
        self.live
            .entry
            .borrow()
            .as_ref()
            .map(|e| (e.owner.clone(), e.value.iter().collect()))
            .unwrap_or_default()
    }
    fn pick(&mut self, spec: PickSpec) -> bool {
        let live = self.live;
        let cur = spec
            .choices
            .iter()
            .position(|(i, _)| *i == spec.current)
            .unwrap_or(0);
        let m: Vec<Value> = spec
            .choices
            .iter()
            .map(|(id, label)| {
                let c = live.made(
                    "choice",
                    &[
                        ("id", s(id)),
                        ("label", s(label)),
                        ("enabled", b(true)),
                        ("checked", b(*id == spec.current)),
                        ("detail", s(" ")),
                    ],
                );
                live.choice_shown(&c)
            })
            .collect();
        live.put("Picker", "items", rows(m));
        live.put("Picker", "owner", s(&spec.owner));
        live.put("Picker", "title", s(&spec.title));
        live.put("Picker", "multi", b(false));
        live.put("Picker", "selected", n(cur as f64));
        live.put("Picker", "open", b(true));
        live.open_layer(PICK_LAYER, "");
        true
    }
    fn close_pick(&mut self) {
        self.live.drop_pick_layer();
    }
    fn rules_left(&mut self) {
        // the editor was cancelled (or its Discard was answered): the page goes back the way B would
        // (a route change that asked is carried out by `org_rules_answered`)
        if self.live.top().params.starts_with("rules:")
            && !self.live.rules_leave.borrow().is_waiting()
        {
            self.live.back();
        }
    }
    fn entry_error(&mut self, e: &str) {
        self.live.put("TextEntry", "error", s(e));
    }
    fn ask(&mut self, ask: OrgAsk) -> bool {
        match ask {
            OrgAsk::PresetDelete {
                id,
                name,
                title,
                body,
                allow,
            } => {
                self.s.pending_delete = Some((id, name));
                self.live
                    .ask("preset-delete", &title, &body, &[allow.as_str(), "Cancel"]);
            }
            OrgAsk::Rules { title, body, allow } => {
                // a waiting route change belongs to a Discard question only
                self.live
                    .rules_leave
                    .borrow_mut()
                    .ask_opened(self.s.org.rules_ask);
                self.live
                    .ask("rules-ask", &title, &body, &[allow.as_str(), "Cancel"]);
            }
        }
        true
    }
    fn write(&mut self, job: Box<dyn FnOnce() -> OrgWrote + Send>) {
        std::thread::spawn(move || {
            let w = run_job(job);
            post(move |h| {
                LiveOrg::run(h, |o| lco_org::wrote(o, w));
            });
        });
    }
    fn write_state(&mut self) -> Option<SharedState> {
        if self.s.busy {
            self.toast("Still saving. Try again in a moment.");
            return None;
        }
        self.s.busy = true;
        Some(self.s.state.clone())
    }
    fn written(&mut self, r: lco_state::Result<String>, undo: Option<(String, OrgUndoSpec)>) {
        self.s.busy = false;
        match r {
            Ok(t) => match undo {
                // the Undo word on the toast; the spec waits in Live until it is pressed or the toast goes
                Some((what, spec)) => {
                    self.live
                        .toast_with(&t, "info", lco_core::ui_words::UNDO_WORD);
                    self.live.org_undo_set(spec, &what);
                }
                None => self.toast(&t),
            },
            Err(e) => self.toast(&format!("Could not save: {e}")),
        }
        lco_org::changed(self);
        self.rebuild();
    }
    fn save_later(&mut self) {}
    fn left_family(&mut self) {
        if !lco_org::org_rule::is_empty(&self.s.org.filter)
            || !self.s.org.group.is_empty()
            || self.s.org.preset.is_some()
        {
            self.toast(lco_org::FILTER_CLEARED);
        }
        self.s.leaving = true;
    }
    fn extras(&self) -> Extras {
        Extras {
            rules: lco_org::rules_req(&self.s.org),
            values_of: lco_org::rules_values_field(&self.s.org),
        }
    }
    fn values_arrived(&mut self) {}
    fn manage_entry_edited(&mut self) {
        if !lco_org::manage_entry_edited(self) {
            lco_org::rules_entry_edited(self);
        }
    }
}

/// The `FilterState` a preset keeps is the brain's; Live only needs the type to name it in a signature.
#[allow(dead_code)]
type Kept = FilterState;

#[cfg(test)]
#[path = "org_tests.rs"]
mod live_tests;

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use lco_rules::query::{Group, Grouped};
    use lco_state::identity::{IdState, Identity};

    fn ident(game_key: &str, source_id: &str, state: IdState) -> Identity {
        Identity {
            game_key: game_key.into(),
            source: "lutris".into(),
            source_id: source_id.into(),
            fingerprint: String::new(),
            detail: String::new(),
            state,
            missing_scans: 0,
            uninstalled: false,
        }
    }

    fn map() -> HashMap<String, String> {
        [("ka", "1"), ("kb", "2"), ("kc", "3")]
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn identities_map_active_ones_and_count_the_rest() {
        let ids = [
            ident("ka", "1", IdState::Active),
            ident("kb", "2", IdState::Missing),
            ident("kc", "3", IdState::Retired),
        ];
        let (m, unknown) = build_idents(&ids, ["1", "2", "9"].into_iter());
        assert_eq!(m.len(), 1);
        assert_eq!(m.get("ka").map(String::as_str), Some("1"));
        assert_eq!(unknown, 2, "games 2 and 9 have no active identity");
        assert_eq!(unknown_text(1), "1 game is not in the filter yet");
        assert_eq!(unknown_text(3), "3 games are not in the filter yet");
    }

    #[test]
    fn a_flat_list_is_the_engines_order_without_unknown_or_out_of_view_games() {
        let list = ListOut {
            keys: vec!["kc".into(), "ka".into(), "zz".into(), "kb".into()],
            ..Default::default()
        };
        let e = engine_view(&list, &map(), |k| k != "2", None, false);
        assert_eq!(e.order, Some(vec!["3".into(), "1".into()]));
        assert!(e.sections.is_none() && e.only.is_none());
    }

    #[test]
    fn recent_takes_the_set_and_no_order() {
        let list = ListOut {
            keys: vec!["kb".into(), "ka".into()],
            ..Default::default()
        };
        let e = engine_view(&list, &map(), |_| true, None, true);
        assert!(e.order.is_none());
        assert_eq!(e.only, Some(["1".to_string(), "2".to_string()].into()));
    }

    fn grouped() -> ListOut {
        let g = |id: &str, keys: &[&str]| Group {
            id: id.into(),
            title: id.to_uppercase(),
            value: String::new(),
            unknown: false,
            keys: keys.iter().map(|k| k.to_string()).collect(),
        };
        ListOut {
            grouped: Some(Grouped {
                field: "runner".into(),
                ranges: false,
                groups: vec![g("a", &["ka", "kb"]), g("empty", &["zz"]), g("c", &["kc"])],
                keys: vec!["ka".into(), "kb".into(), "kc".into()],
                more: false,
            }),
            ..Default::default()
        }
    }

    #[test]
    fn groups_keep_their_counts_skip_empty_ones_and_a_collapsed_one_shows_none() {
        let e = engine_view(&grouped(), &map(), |_| true, None, false);
        let s = e.sections.unwrap();
        assert_eq!(
            s.iter()
                .map(|x| (x.id.as_str(), x.count))
                .collect::<Vec<_>>(),
            [("a", 2), ("c", 1)]
        );
        assert_eq!(e.order, Some(vec!["1".into(), "2".into(), "3".into()]));
        assert_eq!(e.grouped, 3);
        let shut: HashSet<String> = ["a".to_string()].into();
        let e = engine_view(&grouped(), &map(), |_| true, Some(&shut), false);
        let s = e.sections.unwrap();
        assert_eq!((s[0].count, s[0].keys.len()), (2, 0));
        assert_eq!(e.order, Some(vec!["3".into()]));
        assert_eq!(e.grouped, 3);
    }

    #[test]
    fn a_grouped_list_in_recently_played_is_one_set() {
        let e = engine_view(&grouped(), &map(), |_| true, None, true);
        assert!(e.sections.is_none() && e.order.is_none());
        assert_eq!(e.only.map(|s| s.len()), Some(3));
    }

    #[test]
    fn live_groups_seed_the_engine_and_a_panicking_write_is_a_failed_one() {
        assert_eq!(seed_group("runner"), Some("core.runner"));
        assert_eq!(seed_group("none"), None);
        let w = run_job(Box::new(|| panic!("boom")));
        assert!(w.result.is_err());
        let w = run_job(Box::new(|| OrgWrote {
            result: Ok("ok".into()),
            set_preset: None,
            clear_preset: None,
            editor: None,
            undo: None,
        }));
        assert_eq!(w.result.unwrap(), "ok");
    }

    #[test]
    fn a_dropped_org_is_not_made_again_by_a_late_answer_and_its_words_go_back_to_lives() {
        let me = include_str!("org.rs");
        let run = &me[me.find("pub(super) fn run(live").unwrap()..];
        let run = &run[..run.find("\n    }\n").unwrap()];
        assert!(
            run.contains("is_none()")
                && run.find("return").unwrap() < run.find("run_host").unwrap()
        );
        // the wake and the write answer through `run`, never `run_host`
        let w = &me[me.find("fn wake_fn").unwrap()..me.find("fn library(&mut self)").unwrap()];
        assert!(w.contains("LiveOrg::run(") && !w.contains("run_host"));
        let wr = &me[me.find("fn write(&mut self").unwrap()..me.find("fn write_state").unwrap()];
        assert!(wr.contains("LiveOrg::run(") && wr.contains("run_job"));
        // org_gone puts Live's own sorts back and does not empty them
        let g = &me[me.find("fn org_gone").unwrap()..me.find("pub(super) fn org_on").unwrap()];
        assert!(g.contains("put_plain_sorts()") && !g.contains("L::Sorts("));
        // and Live puts them the same way at its start
        let live = include_str!("../live.rs");
        assert!(live.matches("self.put_plain_sorts();").count() == 1);
    }

    #[test]
    fn a_live_group_is_seeded_only_when_every_game_has_an_identity() {
        assert_eq!(group_seed("runner", 0), Some("core.runner"));
        assert_eq!(group_seed("runner", 2), None);
        assert_eq!(group_seed("none", 0), None);
        assert!(!NOT_IN_FILTER_YET.contains("no games"));
        let me = include_str!("org.rs");
        let m = &me[me.find("pub(super) fn org_make").unwrap()..me.find("fn org_seed").unwrap()];
        assert!(m.contains("self.org_seed(&mut slot)") && !m.contains("seed_group("));
        // a plain Org (the Undo of the context menu) is made with no seed and no identity read
        assert!(
            m.contains("if seed {") && m.contains("fn org_make_with(self: &Rc<Live>, seed: bool)")
        );
        // the scan's answer seeds too, before the view is made again. Source check: a Live needs a Slint component
        // instance, which no unit test builds, so this order cannot run here.
        let d =
            &me[me.find("fn org_scan_apply").unwrap()..me.find("/// The route changed").unwrap()];
        assert!(d.find("org_seed").unwrap() < d.find("h.rebuild()").unwrap());
    }

    #[test]
    fn the_scan_gets_a_connection_of_its_own_and_never_the_orgs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.db");
        // the Org's connection, locked by the UI thread for the whole time the scan runs
        let ui: SharedState = Arc::new(Mutex::new(lco_state::StateDb::open(&path).unwrap()));
        let held = ui.lock().unwrap();
        let seen = Arc::new(Mutex::new(None));
        let seen2 = seen.clone();
        let ui2 = ui.clone();
        let scan: crate::IdentityScan = Arc::new(move |own: SharedState| {
            assert!(!Arc::ptr_eq(&own, &ui2), "not the Org's connection");
            // it works and writes while the UI's lock is held
            own.lock().unwrap().kv_set("probe", "1").unwrap();
            *seen2.lock().unwrap() = Some(());
            Some(3)
        });
        let r = std::thread::scope(|sc| sc.spawn(|| scan_on_own(&scan, &path)).join().unwrap());
        drop(held);
        assert_eq!(r, Some(3));
        assert!(seen.lock().unwrap().is_some());
        // and the UI side reads what the scan wrote
        assert_eq!(
            ui.lock().unwrap().kv_get("probe").unwrap().as_deref(),
            Some("1")
        );
    }

    #[test]
    fn a_scan_whose_file_does_not_open_is_not_run_and_answers_none() {
        let dir = tempfile::tempdir().unwrap();
        // a directory where the file should be
        let path = dir.path().join("state.db");
        std::fs::create_dir(&path).unwrap();
        let ran = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let r2 = ran.clone();
        let scan: crate::IdentityScan = Arc::new(move |_| {
            r2.store(true, std::sync::atomic::Ordering::SeqCst);
            Some(1)
        });
        assert_eq!(scan_on_own(&scan, &path), None);
        assert!(!ran.load(std::sync::atomic::Ordering::SeqCst));
    }

    /// How the scan's answer comes in: without `LiveOrg::run`, and inside a call of the brain it waits for the event
    /// loop. (When a scan runs: `live_tests`.)
    #[test]
    fn the_answer_of_a_scan_never_makes_the_org_and_waits_for_the_brain() {
        let me = include_str!("org.rs");
        let o = &me
            [me.find("pub(super) fn org_opened").unwrap()..me.find("fn org_scan_start").unwrap()];
        let d = &me[me.find("pub(super) fn org_scan_done").unwrap()
            ..me.find("/// The route changed").unwrap()];
        assert!(!d.contains("LiveOrg::run(") && !d.contains("org_make"));
        assert!(d.contains("self.org.borrow().is_none()"));
        assert!(
            d.contains("post(|h| h.org_scan_apply())"),
            "inside the brain it comes back later"
        );
        assert!(
            o.contains("self.org_scan_on.get()"),
            "one toast: a scan that runs answers for it"
        );
        let st = &me[me.find("fn org_scan_start").unwrap()
            ..me.find("pub(super) fn org_scan_done").unwrap()];
        assert!(st.contains("scan_on_own") && !st.contains("s.state.clone()"));
        let live = include_str!("../live.rs");
        assert_eq!(live.matches("org_scan_start").count(), 0);
    }

    #[test]
    fn nothing_of_the_org_exists_until_the_layer_opens() {
        // the field starts empty and only `org_make` fills it (which only the filter layer and a filter callback reach)
        let live = include_str!("../live.rs");
        assert!(live.contains("org: Default::default(),"));
        let make: Vec<_> = live.match_indices("org_make()").collect();
        assert_eq!(make.len(), 1, "live.rs makes the Org in one place");
        let arm = live.find("\"filter\" => {").unwrap();
        assert!(
            make[0].0 > arm && make[0].0 < arm + 120,
            "and that is the filter layer's arm"
        );
        let me = include_str!("org.rs");
        let body = &me[me.find("fn run_host").unwrap()..];
        assert!(
            body.contains("org_make_with(seed)"),
            "run_host is the one maker"
        );
    }

    /// A pga.db the engine can open (the tables it reads).
    pub(in crate::live) const PGA: &str = "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, sortname TEXT, slug TEXT,
        installer_slug TEXT, parent_slug TEXT, platform TEXT, runner TEXT, executable TEXT,
        directory TEXT, updated DATETIME, lastplayed INTEGER, installed INTEGER, installed_at INTEGER,
        year INTEGER, configpath TEXT, has_custom_banner INTEGER, has_custom_icon INTEGER,
        has_custom_coverart_big INTEGER, playtime REAL, service TEXT, service_id TEXT, discord_id TEXT);
        CREATE TABLE service_games (id INTEGER PRIMARY KEY, service TEXT, appid TEXT, name TEXT, slug TEXT,
        icon TEXT, logo TEXT, url TEXT, details TEXT, lutris_slug TEXT);
        CREATE TABLE sources (id INTEGER PRIMARY KEY, uri TEXT UNIQUE);
        CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT UNIQUE);
        CREATE TABLE games_categories (game_id INTEGER, category_id INTEGER);
        CREATE TABLE saved_searches (id INTEGER PRIMARY KEY, name TEXT UNIQUE, search TEXT);";

    #[test]
    fn the_worker_thread_ends_when_the_org_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let pga = dir.path().join("pga.db");
        rusqlite::Connection::open(&pga)
            .unwrap()
            .execute_batch(PGA)
            .unwrap();
        let state_path = dir.path().join("state.db");
        let state: SharedState =
            Arc::new(Mutex::new(lco_state::StateDb::open(&state_path).unwrap()));
        // the closure the worker thread holds carries this marker: while the thread lives the count is 2
        let marker = Arc::new(());
        let held = marker.clone();
        let worker = lco_org::query::Worker::start(state_path, pga, state, move |_out| {
            let _ = &held;
        })
        .unwrap();
        let mut org = Org::default();
        org.worker = Some(worker);
        assert_eq!(
            Arc::strong_count(&marker),
            2,
            "the thread holds the closure"
        );
        drop(org);
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while Arc::strong_count(&marker) > 1 && std::time::Instant::now() < end {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(Arc::strong_count(&marker), 1, "the worker thread ended");
    }

    /// E3-5e.4: the editors' lists, the Undo and the new entries are wired to the brain (Live cannot be built in a
    /// unit test, so these read the source).
    #[test]
    fn the_editors_lists_the_undo_and_the_entries_are_wired() {
        let me = include_str!("org.rs");
        let live = include_str!("../live.rs");
        let events = include_str!("e3spike/events.rs");
        let search = include_str!("search.rs");
        // the Host opens a list and closes it, and keeps the Undo of a write for the toast
        assert!(me.contains("fn pick(&mut self, spec: PickSpec) -> bool"));
        assert!(me.contains("fn close_pick(&mut self)"));
        assert!(me.contains("toast_with(&t, \"info\", lco_core::ui_words::UNDO_WORD)"));
        // the toast row carries its action word; a toast with none drops the stored Undo
        assert!(live.contains("(\"action-label\", s(action_label))"));
        // Toasts.activate runs the Undo on the writer through lco-org's one body
        assert!(events.contains("E::ToastsActivate { .. } => h.org_undo_run()"));
        assert!(me.contains("lco_org::run_undo(&db, &spec)"));
        // the ten callbacks and Save as playlist reach lco-org
        for call in [
            "lco_org::manage_add",
            "lco_org::manage_rename(o, &id)",
            "lco_org::manage_edit(o, &id)",
            "lco_org::rules_pick_field(o, &node)",
            "lco_org::rules_set_mode(o, &node, &mode)",
            "lco_org::rules_edit_sort",
            "lco_org::rules_edit_limit",
            "lco_org::rules_set_name",
            "lco_org::rules_save",
            "lco_org::rules_cancel",
            "lco_org::playlist_ask_new(o, true)",
        ] {
            assert!(events.contains(call), "{call}");
        }
        // the picker's owner decides who gets the pick, and B cancels the right one
        assert!(events.contains("E::PickerPickId { id } if h.org_owns_picker()"));
        assert!(events.contains("E::PickerCancel {} if h.org_owns_picker()"));
        // entries: the commit tries the managers, then the rules, then the presets; B tells the editors
        assert!(me.contains("lco_org::manage_commit(h, &owner, value)"));
        assert!(me.contains("lco_org::rules_commit(h, &owner, value)"));
        assert!(search.contains("self.org_entry_cancelled(&o)"));
    }

    #[test]
    fn the_undo_stays_on_offer_while_the_writer_is_busy_and_the_org_waits_for_half_made_things() {
        let me = include_str!("org.rs");
        let u = &me[me.find("fn org_undo_run").unwrap()..me.find("fn org_rules_answered").unwrap()];
        // the spec is cleared only after the writer was given, and is put back when it was not
        assert!(u.find("write_state()").unwrap() < u.find("org_undo_clear()").unwrap());
        assert!(u.contains("again(h.live, spec2)") && u.contains("org_undo_set(spec, &what)"));
        // a failed make keeps its own notice (no second one on top), and the Undo's Org is a plain one
        assert!(!u.contains("again(self, spec)") && u.contains("run_host_with(self, false"));
        // the Org stays while a rule, a playlist or a field is half made, or an Org-owned entry is open
        let w = &me[me.find("fn wanted").unwrap()..];
        assert!(w[..w.find("\n    }\n").unwrap()].contains("lco_org::pending"));
        assert!(me.contains("|| live.org_ui_open()"));
        // the identity maps never wait on the writer's lock
        let i = &me[me.find("fn org_idents").unwrap()..];
        assert!(i[..i.find("\n    }\n").unwrap()].contains("try_lock()"));
    }

    #[test]
    fn a_pending_undo_is_the_last_menu_row_and_goes_with_the_undo() {
        assert_eq!(
            lco_core::ui_words::undo_row_label("Playlist X added"),
            "Undo: Playlist X added"
        );
        let live = include_str!("../live.rs");
        // the menu ends with the row, its id runs the same path as Toasts.activate
        let m = &live[live.find("fn menu(&self, title").unwrap()..];
        let m = &m[..m.find("\n    }\n").unwrap()];
        assert!(m.contains("m.extend(self.undo_row())"));
        assert!(live.contains("\"undo\" => {\n                self.close_layers();\n                self.org_undo_run();"));
        // every end of an Undo goes through org_undo_clear (the row goes), every start through org_undo_set
        assert_eq!(live.matches("org_undo.borrow_mut().take()").count(), 1);
        let me = include_str!("org.rs");
        let code = &me[..me.find("#[cfg(test)]").unwrap()];
        assert!(!code.contains("org_undo.borrow_mut() ="));
        assert!(code.contains("org_undo_set(spec, &what)"));
        // an open menu changes its last row on its own model (the cursor stays), and only falls back to a new one
        let sy =
            &live[live.find("fn menu_undo_sync").unwrap()..live.find("fn context_menu(").unwrap()];
        assert!(
            sy.contains("downcast_ref::<VecModel<Value>>()")
                && sy.contains("vm.push(row)")
                && sy.contains("vm.remove(n - 1)")
                && sy.contains("vm.set_row_data(n - 1, row)")
        );
    }

    /// R2 and R6: B on a rule page goes through the brain's guard, a confirmed Discard goes back, and a name, a
    /// field or a question on its way no longer keeps the Org once nothing of the brain is on screen.
    /// E3-5f.1: a route change out of the editor asks first and is carried out on Discard.
    #[test]
    fn a_route_change_out_of_a_dirty_editor_asks_and_waits_for_the_answer() {
        let live = include_str!("../live.rs");
        let me = include_str!("org.rs");
        let code = &me[..me.find("#[cfg(test)]").unwrap()];
        let ch = &live[live.find("fn change(self: &Rc<Live>").unwrap()..];
        let ch = &ch[..ch.find("self.org_route();").unwrap()];
        assert!(ch.contains("org_rules_may_leave(&old, &new, &next, action)"));
        assert!(
            ch.find("org_rules_may_leave").unwrap()
                < ch.find("*self.stack.borrow_mut() = next").unwrap()
        );
        assert!(code.contains("lco_org::rules_guard(h)"));
        let a = &code[code.find("fn org_rules_answered").unwrap()..];
        assert!(a.contains("self.change(move |st| *st = next, &action)"));
        assert!(a.contains(".answered(ask, yes)"));
        assert!(code.contains("!self.live.rules_leave.borrow().is_waiting()"));
    }

    #[test]
    fn the_rules_page_guards_b_and_a_stray_half_made_thing_does_not_keep_the_org() {
        let me = include_str!("org.rs");
        let live = include_str!("../live.rs");
        let code = &me[..me.find("#[cfg(test)]").unwrap()];
        let rl = &code[code.find("fn rules_left").unwrap()..];
        let rl = &rl[..rl.find("\n    }\n").unwrap()];
        assert!(rl.contains("starts_with(\"rules:\")") && rl.contains("self.live.back()"));
        assert!(live.contains("if !self.org_rules_back() {"));
        assert!(code.contains("lco_org::rules_cancel(h)"));
        // the dialog's B answers with the cancel index, which is not yes, and that clears the question
        assert!(live.contains("\"rules-ask\" => self.org_rules_answered(i == CONFIRM_YES)"));
        let w = &code[code.find("fn wanted").unwrap()..];
        let w = &w[..w.find("\n    }\n").unwrap()];
        assert!(w.contains("lco_org::pending_page(&self.org)"));
        assert!(w.contains("(layer && lco_org::pending(&self.org))"));
        assert!(!w.contains("|| lco_org::pending(&self.org)\n"));
    }
}
