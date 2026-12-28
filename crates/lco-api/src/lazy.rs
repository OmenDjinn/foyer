//! Lists of games the `lco-view` thread builds, and the Slint model over them (phase perf spec
//! 8.3 (2) to (4), D-6).
//!
//! * [`Row`]: one game row as the worker builds it, every field of [`Game`] except the pictures.
//!   A row holds no image (`slint::Image` cannot leave the UI thread, and rows that held their
//!   cover kept every cover of the list alive): a read takes the cover from the art store.
//! * [`ViewList`]: the rows of one list with their ids, a revision per row (a hash of its
//!   fields), the positions by id and by key, a `version` that changes when the ids or a revision
//!   change, and the keyed diff against the list the UI shows ([`Diff`]). Everything is computed
//!   on the worker; the UI thread compares two versions and applies splices.
//! * [`LazyRows`]: a `slint::Model` over a `ViewList`. `row_data(i)` builds row `i` when the theme
//!   reads it (a windowed theme reads its visible rows only) and takes its cover from the
//!   [`RowSource`] at that moment. Up to [`MAX_SPLICES`] splices go out as row notifications, one
//!   at a time ([`LazyRows::step`], so the host can stop between two when its step is over), more
//!   as one `reset()`.
//!
//! Design reuse: Slint's own `ModelNotify` (row_changed, row_added, row_removed, reset) and the
//! row-model advice of slint-ui issue 12481 (rows over a custom model, not a copy per row); the
//! keyed diff is the one of `keyed.rs` (removals, one move, inserts, changed rows), run on the
//! worker with revisions instead of row compares.

use super::media::MediaBuilder;
use super::mirror::{Badge, Game};
use super::value::ToValue;
use slint::{Image, Model, ModelNotify, ModelTracker};
use slint_interpreter::Value;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

/// More splices than this are applied as one model `reset()` (D-6): the theme then re-reads only
/// the rows it shows.
pub const MAX_SPLICES: usize = 64;

/// One game row as the worker builds it: the fields of [`Game`] without its pictures (`tile`,
/// `cover`, `icon`, and the flags that follow them), which [`Row::game`] adds at read time.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// the library row id (not shown; the list's positions are by id)
    pub id: i64,
    pub key: String,
    pub name: String,
    pub sort_name: String,
    pub slug: String,
    pub runner: String,
    pub runner_label: String,
    pub platform: String,
    pub store: String,
    pub state: String,
    pub installed: bool,
    pub running: bool,
    pub favourite: bool,
    pub hidden: bool,
    pub is_new: bool,
    pub playtime_s: i32,
    pub last_played_s: i32,
    pub playtime_text: String,
    pub last_played_text: String,
    pub badges: Vec<Badge>,
    pub progress: f32,
    pub subtitle: String,
    /// the measures the playtime bars are drawn against (0 = not known: the bars stay at -1)
    pub totals: lco_core::profile_page::Totals,
}

impl Row {
    /// The row of `Game::new(key, name)`: the contract's defaults (unknown playtime and dates, no
    /// progress), ready and installed.
    pub fn new(id: i64, key: &str, name: &str) -> Row {
        Row {
            id,
            key: key.into(),
            name: name.into(),
            sort_name: name.to_lowercase(),
            slug: String::new(),
            runner: String::new(),
            runner_label: String::new(),
            platform: String::new(),
            store: String::new(),
            state: "ready".into(),
            installed: true,
            running: false,
            favourite: false,
            hidden: false,
            is_new: false,
            playtime_s: -1,
            last_played_s: -1,
            playtime_text: String::new(),
            last_played_text: String::new(),
            badges: Vec::new(),
            progress: -1.0,
            subtitle: String::new(),
            totals: Default::default(),
        }
    }

    /// The row as the theme reads it, with `cover` (the art store's picture now, if any): the
    /// tile is the cover, else the generated tile of the key (`MediaBuilder::build_row`).
    pub fn game(&self, cover: Option<Image>) -> Game {
        let Row {
            id: _,
            key,
            name,
            sort_name,
            slug,
            runner,
            runner_label,
            platform,
            store,
            state,
            installed,
            running,
            favourite,
            hidden,
            is_new,
            playtime_s,
            last_played_s,
            playtime_text,
            last_played_text,
            badges,
            progress,
            subtitle,
            totals,
        } = self;
        let mut g = Game {
            key: key.clone(),
            name: name.clone(),
            sort_name: sort_name.clone(),
            slug: slug.clone(),
            runner: runner.clone(),
            runner_label: runner_label.clone(),
            platform: platform.clone(),
            store: store.clone(),
            state: state.clone(),
            installed: *installed,
            running: *running,
            favourite: *favourite,
            hidden: *hidden,
            is_new: *is_new,
            playtime_s: *playtime_s,
            last_played_s: *last_played_s,
            playtime_text: playtime_text.clone(),
            last_played_text: last_played_text.clone(),
            badges: badges.clone(),
            progress: *progress,
            subtitle: subtitle.clone(),
            // 1.22: the lines under the cover
            side_lines: lco_core::ui_words::game_side_lines(
                runner_label,
                playtime_text,
                &lco_core::ui_words::game_last_text(last_played_text),
            ),
            // 1.21: what a theme used to work out of the row, from the same helpers as the live host
            second_line: lco_core::ui_words::game_second_line(
                i64::from(*playtime_s),
                runner_label,
                subtitle,
            ),
            hours_text: lco_core::ui_words::hours_text(i64::from(*playtime_s)),
            last_text: lco_core::ui_words::game_last_text(last_played_text),
            played_line: lco_core::ui_words::game_played_line(
                playtime_text,
                &lco_core::ui_words::hours_text(i64::from(*playtime_s)),
            ),
            playtime_part: totals.part(*playtime_s as f32),
            playtime_share: totals.share(*playtime_s as f32),
            playtime_share_text: totals.share_text(*playtime_s as f32),
            ..Default::default()
        };
        g.apply_media(
            &MediaBuilder {
                cover,
                ..Default::default()
            }
            .build_row(key),
        );
        g
    }

    /// The row's revision: a hash of every field (FNV-1a, stable within a run). Two rows with the
    /// same revision show the same thing; the worker compares revisions, never whole rows.
    pub fn rev(&self) -> u64 {
        let mut h = Fnv::new();
        h.i64(self.id);
        for s in [
            &self.key,
            &self.name,
            &self.sort_name,
            &self.slug,
            &self.runner,
            &self.runner_label,
            &self.platform,
            &self.store,
            &self.state,
            &self.playtime_text,
            &self.last_played_text,
            &self.subtitle,
        ] {
            h.str(s);
        }
        for b in [
            self.installed,
            self.running,
            self.favourite,
            self.hidden,
            self.is_new,
        ] {
            h.u8(u8::from(b));
        }
        h.i64(i64::from(self.playtime_s));
        h.i64(i64::from(self.last_played_s));
        h.u32(self.progress.to_bits());
        h.u32(self.badges.len() as u32);
        for b in &self.badges {
            for s in [
                &b.key,
                &b.label,
                &b.icon,
                &b.kind,
                &b.tone,
                &b.value,
                &b.scope,
                &b.color_token,
                &b.source,
                &b.description,
            ] {
                h.str(s);
            }
            h.u32(b.progress.to_bits());
            h.i64(i64::from(b.importance));
        }
        h.0
    }
}

/// FNV-1a over the fields, with a length before every string (so "ab"+"c" is not "a"+"bc").
struct Fnv(u64);

impl Fnv {
    fn new() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
    fn bytes(&mut self, b: &[u8]) {
        for x in b {
            self.0 ^= u64::from(*x);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
    fn u8(&mut self, v: u8) {
        self.bytes(&[v]);
    }
    fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }
    fn i64(&mut self, v: i64) {
        self.bytes(&v.to_le_bytes());
    }
    fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.bytes(s.as_bytes());
    }
}

/// One change of a shown list, in the order they are applied: a splice's positions are those of
/// the list as the splices before it left it. Rows of the new list are named by their index in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Splice {
    /// `n` rows at `at` go
    Remove { at: u32, n: u32 },
    /// new rows `from..from + n` come in at `at`
    Insert { at: u32, from: u32, n: u32 },
    /// the rows at `at..at + n` become new rows `from..from + n` (same games, new revision)
    Change { at: u32, from: u32, n: u32 },
}

impl Splice {
    /// The rows this splice notifies (model writes).
    pub fn rows(&self) -> usize {
        match *self {
            Splice::Remove { n, .. } | Splice::Insert { n, .. } | Splice::Change { n, .. } => {
                n as usize
            }
        }
    }
}

/// How a list differs from the one the UI shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Diff {
    /// no list to compare with, or the order changed in more than one place, or more than
    /// [`MAX_SPLICES`] splices: the model is reset
    Reset,
    /// the splices from the list with this version (the base) to this one; none when equal
    Splices { base: u64, splices: Vec<Splice> },
}

/// The rows of one list (see the module docs). Built on the `lco-view` thread; shared read-only.
#[derive(Clone, Debug)]
pub struct ViewList {
    pub ids: Vec<i64>,
    pub rows: Vec<Row>,
    pub revs: Vec<u64>,
    /// position of each game id
    pub pos: HashMap<i64, u32>,
    /// position of each key (`Library.find-index`)
    pub key_pos: HashMap<String, u32>,
    /// changes when the ids or any revision change (a hash of both)
    pub version: u64,
    /// a hash of the ids alone (the order: `Lco.revision` moves when it changes)
    pub order: u64,
    pub diff: Diff,
    /// revisions compared to make the diff (one per game both lists hold), for the tests
    pub compared: usize,
}

impl Default for ViewList {
    fn default() -> ViewList {
        ViewList::build(Vec::new(), None)
    }
}

impl ViewList {
    /// The list of `rows`, with its keyed diff against `prev` (the list the UI shows; `None`: a
    /// reset). A game listed twice keeps its first row (ids and keys are unique in a list).
    pub fn build(mut rows: Vec<Row>, prev: Option<&ViewList>) -> ViewList {
        let mut seen = HashSet::with_capacity(rows.len());
        rows.retain(|r| seen.insert(r.id));
        let ids: Vec<i64> = rows.iter().map(|r| r.id).collect();
        let revs: Vec<u64> = rows.iter().map(Row::rev).collect();
        let pos: HashMap<i64, u32> = ids
            .iter()
            .enumerate()
            .map(|(i, id)| (*id, i as u32))
            .collect();
        let key_pos: HashMap<String, u32> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| (r.key.clone(), i as u32))
            .collect();
        let (mut v, mut o) = (Fnv::new(), Fnv::new());
        for (id, rev) in ids.iter().zip(&revs) {
            v.i64(*id);
            v.i64(*rev as i64);
            o.i64(*id);
        }
        v.u32(ids.len() as u32);
        let mut out = ViewList {
            ids,
            rows,
            revs,
            pos,
            key_pos,
            version: v.0,
            order: o.0,
            diff: Diff::Reset,
            compared: 0,
        };
        if let Some(p) = prev {
            let (diff, compared) = diff(p, &out);
            out.diff = diff;
            out.compared = compared;
        }
        out
    }

    /// Rows in the list.
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// Row of a game id.
    pub fn row_of(&self, id: i64) -> Option<&Row> {
        self.pos.get(&id).map(|&i| &self.rows[i as usize])
    }

    /// Position of a key.
    pub fn index_of_key(&self, key: &str) -> Option<usize> {
        self.key_pos.get(key).map(|&i| i as usize)
    }
}

/// The keyed diff of `old` (shown) to `new` (see [`Splice`]): removals from the end, at most one
/// moved row, then inserts and changed rows in new-list order. `Reset` when the order of the rows
/// both hold changed in more than one place or when it takes more than [`MAX_SPLICES`] splices.
/// Also returns how many revisions were compared.
fn diff(old: &ViewList, new: &ViewList) -> (Diff, usize) {
    let base = old.version;
    if old.version == new.version {
        return (
            Diff::Splices {
                base,
                splices: Vec::new(),
            },
            0,
        );
    }
    let mut splices = Vec::new();
    // removals, last first, in runs (positions of the old list stay valid going backwards)
    let mut i = old.ids.len();
    while i > 0 {
        i -= 1;
        if new.pos.contains_key(&old.ids[i]) {
            continue;
        }
        let end = i + 1;
        while i > 0 && !new.pos.contains_key(&old.ids[i - 1]) {
            i -= 1;
        }
        splices.push(Splice::Remove {
            at: i as u32,
            n: (end - i) as u32,
        });
        if splices.len() > MAX_SPLICES {
            return (Diff::Reset, 0);
        }
    }
    let kept_old: Vec<i64> = old
        .ids
        .iter()
        .copied()
        .filter(|id| new.pos.contains_key(id))
        .collect();
    let kept_new: Vec<i64> = new
        .ids
        .iter()
        .copied()
        .filter(|id| old.pos.contains_key(id))
        .collect();
    // the one row that moved, if the order changed (more than one: a sort, a reset)
    let mut fresh: Option<i64> = None;
    if kept_old != kept_new {
        let Some((from, to)) = one_move(&kept_old, &kept_new) else {
            return (Diff::Reset, 0);
        };
        let id = kept_old[from];
        splices.push(Splice::Remove {
            at: from as u32,
            n: 1,
        });
        splices.push(Splice::Insert {
            at: to as u32,
            from: new.pos[&id],
            n: 1,
        });
        fresh = Some(id);
    }
    // inserts and changes in new-list order: before row j the shown list is new[..j] followed by
    // the kept rows still to come, so a run of new rows goes in at its final place, and a changed
    // row is changed at its final place. One revision compare per game both lists hold.
    let n = new.ids.len();
    let mut kinds = vec![0u8; n];
    let mut compared = 0;
    for (j, id) in new.ids.iter().enumerate() {
        kinds[j] = match old.pos.get(id) {
            None => 1,
            Some(_) if Some(*id) == fresh => 0,
            Some(&o) => {
                compared += 1;
                if old.revs[o as usize] != new.revs[j] {
                    2
                } else {
                    0
                }
            }
        };
    }
    let mut j = 0;
    while j < n {
        let kind = kinds[j];
        if kind == 0 {
            j += 1;
            continue;
        }
        let start = j;
        while j < n && kinds[j] == kind {
            j += 1;
        }
        let (at, len) = (start as u32, (j - start) as u32);
        splices.push(if kind == 1 {
            Splice::Insert {
                at,
                from: at,
                n: len,
            }
        } else {
            Splice::Change {
                at,
                from: at,
                n: len,
            }
        });
        if splices.len() > MAX_SPLICES {
            return (Diff::Reset, 0);
        }
    }
    (Diff::Splices { base, splices }, compared)
}

/// `b` is `a` with one row moved: `(from, to)` in `a`'s indices, else `None` (as in `keyed.rs`).
fn one_move(a: &[i64], b: &[i64]) -> Option<(usize, usize)> {
    let lo = (0..a.len()).find(|&i| a[i] != b[i])?;
    let hi = (0..a.len()).rev().find(|&i| a[i] != b[i])?;
    if b[hi] == a[lo] && a[lo + 1..=hi] == b[lo..hi] {
        return Some((lo, hi));
    }
    if b[lo] == a[hi] && a[lo..hi] == b[lo + 1..=hi] {
        return Some((hi, lo));
    }
    None
}

/// What a row read takes besides its list: the decoded covers of the art store and the rows the
/// UI thread patched since the list was built (a launch state, `Hub::patch_game`). Shared by every
/// [`LazyRows`] of the app; borrowed only for the moment of a read or a write.
#[derive(Default)]
pub struct RowSource {
    covers: RefCell<HashMap<i64, Image>>,
    /// rows patched on the UI thread, with the generation of the last view request sent before
    /// the patch: a view answer to a newer request has them and clears them
    overlay: RefCell<HashMap<i64, (Row, u64)>>,
    /// ids a read found without a cover: the art store asks for them (`take_wanted`)
    wanted: RefCell<Vec<i64>>,
    wanted_set: RefCell<HashSet<i64>>,
    /// called once when the first id is wanted after a `take_wanted` (the hub arms a timer)
    on_want: RefCell<Option<Rc<dyn Fn()>>>,
    /// row values built since the start (tests: a 5000-game view builds only what is read)
    built: Cell<u64>,
}

impl RowSource {
    pub fn new() -> Rc<RowSource> {
        Rc::new(RowSource::default())
    }

    /// The hub's hook for wanted covers.
    pub fn set_on_want(&self, f: Option<Rc<dyn Fn()>>) {
        *self.on_want.borrow_mut() = f;
    }

    /// The cover now, if the art store holds one.
    pub fn cover(&self, id: i64) -> Option<Image> {
        self.covers.try_borrow().ok()?.get(&id).cloned()
    }

    /// Hold `img` as the cover of `id` (the art store).
    pub fn set_cover(&self, id: i64, img: Image) {
        self.covers.borrow_mut().insert(id, img);
    }

    /// Drop the cover of `id` (the art store's trim); true when one was held.
    pub fn drop_cover(&self, id: i64) -> bool {
        self.covers.borrow_mut().remove(&id).is_some()
    }

    /// Drop every cover whose id `keep` refuses.
    pub fn retain_covers(&self, keep: impl Fn(i64) -> bool) {
        self.covers.borrow_mut().retain(|id, _| keep(*id));
    }

    pub fn has_cover(&self, id: i64) -> bool {
        self.covers.borrow().contains_key(&id)
    }

    pub fn cover_count(&self) -> usize {
        self.covers.borrow().len()
    }

    /// A row the UI thread built for `id` after the lists were made: reads take it instead of the
    /// list's row until a view answer to a request newer than `sent` is applied
    /// ([`RowSource::clear_overlay_before`]). `sent`: the generation of the last request sent.
    pub fn set_row(&self, row: Row, sent: u64) {
        self.overlay.borrow_mut().insert(row.id, (row, sent));
    }

    /// The answer to request `gen` is applied: it holds every patch made before `gen` was sent.
    pub fn clear_overlay_before(&self, gen_: u64) {
        self.overlay
            .borrow_mut()
            .retain(|_, (_, sent)| *sent >= gen_);
    }

    /// The row a read shows for `row` (its patched copy when there is one).
    fn with_row<T>(&self, row: &Row, f: impl FnOnce(&Row) -> T) -> T {
        match self.overlay.try_borrow() {
            Ok(o) => match o.get(&row.id) {
                Some((p, _)) => f(p),
                None => f(row),
            },
            Err(_) => f(row),
        }
    }

    /// The value of `row` as the theme reads it now.
    pub fn value(&self, row: &Row) -> Value {
        self.built.set(self.built.get() + 1);
        let cover = self.cover(row.id);
        if cover.is_none() {
            self.want(row.id);
        }
        self.with_row(row, |r| r.game(cover).to_value())
    }

    /// The row as a [`Game`] (one row read on the UI thread: the selected game's detail).
    pub fn game(&self, row: &Row) -> Game {
        let cover = self.cover(row.id);
        self.with_row(row, |r| r.game(cover))
    }

    /// The patched row of `id`, else `row`.
    pub fn current(&self, row: &Row) -> Row {
        self.with_row(row, Row::clone)
    }

    fn want(&self, id: i64) {
        let Ok(mut set) = self.wanted_set.try_borrow_mut() else {
            return;
        };
        if !set.insert(id) {
            return;
        }
        let first = {
            let mut w = self.wanted.borrow_mut();
            w.push(id);
            w.len() == 1
        };
        if first {
            let f = self.on_want.borrow().clone();
            if let Some(f) = f {
                f();
            }
        }
    }

    /// The ids reads found without a cover since the last call.
    pub fn take_wanted(&self) -> Vec<i64> {
        self.wanted_set.borrow_mut().clear();
        std::mem::take(&mut *self.wanted.borrow_mut())
    }

    /// Row values built so far.
    pub fn built(&self) -> u64 {
        self.built.get()
    }
}

/// Where a shown row comes from while a list is applied in steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Src {
    Old(u32),
    New(u32),
}

enum Shown {
    /// the model shows this list
    Settled(Arc<ViewList>),
    /// splices `next..` of `to` are not applied yet; `rows` is what the model shows
    Applying {
        from: Arc<ViewList>,
        to: Arc<ViewList>,
        rows: Vec<Src>,
        next: usize,
    },
}

/// What [`LazyRows::begin`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Begin {
    /// the list is the one shown (same version): nothing notified
    Same,
    /// the model was reset to the list (one notification)
    Reset,
    /// splices are pending: call [`LazyRows::step`]
    Steps,
}

/// The lazy model (see the module docs).
pub struct LazyRows {
    shown: RefCell<Shown>,
    notify: ModelNotify,
    src: Rc<RowSource>,
    /// rows notified (removed, inserted, changed) and resets, for the host's counters
    writes: Cell<usize>,
    resets: Cell<usize>,
}

impl LazyRows {
    pub fn new(list: Arc<ViewList>, src: Rc<RowSource>) -> LazyRows {
        LazyRows {
            shown: RefCell::new(Shown::Settled(list)),
            notify: ModelNotify::default(),
            src,
            writes: Cell::new(0),
            resets: Cell::new(0),
        }
    }

    /// The version shown, `None` while splices are pending.
    pub fn version(&self) -> Option<u64> {
        match &*self.shown.borrow() {
            Shown::Settled(l) => Some(l.version),
            Shown::Applying { .. } => None,
        }
    }

    /// Start showing `to`. The same version: nothing. A diff from the shown version: its splices
    /// wait for [`LazyRows::step`] (none at all: settled at once). Anything else (no diff, a diff
    /// from another version): one reset.
    pub fn begin(&self, to: Arc<ViewList>) -> Begin {
        // a list still applying is finished first (its splices are whole and few), so the new
        // diff, made against the list the last request named, applies on top of it
        self.finish();
        let shown = self.version();
        if shown == Some(to.version) {
            // the same rows; take the new object so later diffs see the newest base
            *self.shown.borrow_mut() = Shown::Settled(to);
            return Begin::Same;
        }
        let from = match (&*self.shown.borrow(), &to.diff) {
            (Shown::Settled(f), Diff::Splices { base, splices })
                if Some(*base) == shown && !splices.is_empty() =>
            {
                Some(f.clone())
            }
            _ => None,
        };
        match from {
            Some(from) => {
                let rows = (0..from.ids.len() as u32).map(Src::Old).collect();
                *self.shown.borrow_mut() = Shown::Applying {
                    from,
                    to,
                    rows,
                    next: 0,
                };
                Begin::Steps
            }
            None => {
                *self.shown.borrow_mut() = Shown::Settled(to);
                self.resets.set(self.resets.get() + 1);
                self.writes.set(self.writes.get() + 1);
                self.notify.reset();
                Begin::Reset
            }
        }
    }

    /// Apply the next pending splice (whole) and notify its rows. False when none was left (the
    /// model then shows its list).
    pub fn step(&self) -> bool {
        let (splice, done) = {
            let mut s = self.shown.borrow_mut();
            let Shown::Applying { to, rows, next, .. } = &mut *s else {
                return false;
            };
            let Diff::Splices { splices, .. } = &to.diff else {
                return false;
            };
            let Some(sp) = splices.get(*next).copied() else {
                return false;
            };
            *next += 1;
            match sp {
                Splice::Remove { at, n } => {
                    let at = (at as usize).min(rows.len());
                    let end = (at + n as usize).min(rows.len());
                    rows.drain(at..end);
                }
                Splice::Insert { at, from, n } => {
                    let at = (at as usize).min(rows.len());
                    rows.splice(at..at, (from..from + n).map(Src::New));
                }
                Splice::Change { at, from, n } => {
                    for k in 0..n {
                        if let Some(r) = rows.get_mut((at + k) as usize) {
                            *r = Src::New(from + k);
                        }
                    }
                }
            }
            let done = *next >= splices.len();
            (sp, done)
        };
        // notify after the borrow: a listener may read the model at once
        #[cfg(any(test, feature = "test-support"))]
        SPLICES.with(|c| c.set(c.get() + 1));
        self.writes.set(self.writes.get() + splice.rows());
        match splice {
            Splice::Remove { at, n } => self.notify.row_removed(at as usize, n as usize),
            Splice::Insert { at, n, .. } => self.notify.row_added(at as usize, n as usize),
            Splice::Change { at, n, .. } => {
                for k in 0..n {
                    self.notify.row_changed((at + k) as usize);
                }
            }
        }
        if done {
            self.settle();
        }
        true
    }

    /// The splices are all applied: the model shows `to` exactly (an unchanged row read from the
    /// old list has the same revision), so it reads from `to` from now on.
    fn settle(&self) {
        let mut s = self.shown.borrow_mut();
        if let Shown::Applying { to, .. } = &*s {
            let to = to.clone();
            *s = Shown::Settled(to);
        }
    }

    /// Apply every pending splice now.
    pub fn finish(&self) {
        while self.step() {}
    }

    /// Splices still pending.
    pub fn pending(&self) -> bool {
        matches!(&*self.shown.borrow(), Shown::Applying { .. })
    }

    /// While splices are pending: the list shown before, the list it goes to and how many of
    /// its splices are applied (tests check the shown rows between two steps).
    #[cfg(any(test, feature = "test-support"))]
    pub fn progress(&self) -> Option<(Arc<ViewList>, Arc<ViewList>, usize)> {
        match &*self.shown.borrow() {
            Shown::Settled(_) => None,
            Shown::Applying { from, to, next, .. } => Some((from.clone(), to.clone(), *next)),
        }
    }

    /// The game id the model shows at `i`.
    pub fn id_at(&self, i: usize) -> Option<i64> {
        match &*self.shown.borrow() {
            Shown::Settled(l) => l.ids.get(i).copied(),
            Shown::Applying { from, to, rows, .. } => rows.get(i).map(|s| match *s {
                Src::Old(k) => from.ids[k as usize],
                Src::New(k) => to.ids[k as usize],
            }),
        }
    }

    /// The key of the game the model shows at `i` (the row's key, as the theme reads it).
    pub fn key_at(&self, i: usize) -> Option<String> {
        match &*self.shown.borrow() {
            Shown::Settled(l) => l.rows.get(i).map(|r| r.key.clone()),
            Shown::Applying { from, to, rows, .. } => rows.get(i).map(|s| match *s {
                Src::Old(k) => from.rows[k as usize].key.clone(),
                Src::New(k) => to.rows[k as usize].key.clone(),
            }),
        }
    }

    /// Where the model shows game `id`.
    pub fn position_of(&self, id: i64) -> Option<usize> {
        match &*self.shown.borrow() {
            Shown::Settled(l) => l.pos.get(&id).map(|&i| i as usize),
            Shown::Applying { from, to, rows, .. } => rows.iter().position(|s| match *s {
                Src::Old(k) => from.ids[k as usize] == id,
                Src::New(k) => to.ids[k as usize] == id,
            }),
        }
    }

    /// Where the model shows the game with `key`.
    pub fn position_of_key(&self, key: &str) -> Option<usize> {
        match &*self.shown.borrow() {
            Shown::Settled(l) => l.index_of_key(key),
            Shown::Applying { from, to, rows, .. } => rows.iter().position(|s| match *s {
                Src::Old(k) => from.rows[k as usize].key == key,
                Src::New(k) => to.rows[k as usize].key == key,
            }),
        }
    }

    /// The row of game `id` changed outside the list (its cover arrived or went, a patched row):
    /// notify its row. False when the model does not show it.
    pub fn patch(&self, id: i64) -> bool {
        let Some(i) = self.position_of(id) else {
            return false;
        };
        self.writes.set(self.writes.get() + 1);
        self.notify.row_changed(i);
        true
    }

    /// Notify row `i` (read again).
    pub fn patch_at(&self, i: usize) -> bool {
        if i >= self.row_count() {
            return false;
        }
        self.writes.set(self.writes.get() + 1);
        self.notify.row_changed(i);
        true
    }

    /// Rows notified and resets so far.
    #[cfg(any(test, feature = "e2e"))]
    pub fn counts(&self) -> (usize, usize) {
        (self.writes.get(), self.resets.get())
    }

    /// The row shown at `i`, as the list built it (no cover, no patch).
    #[cfg(any(test, feature = "test-support"))]
    pub fn row_at(&self, i: usize) -> Option<Row> {
        match &*self.shown.borrow() {
            Shown::Settled(l) => l.rows.get(i).cloned(),
            Shown::Applying { from, to, rows, .. } => rows.get(i).map(|s| match *s {
                Src::Old(k) => from.rows[k as usize].clone(),
                Src::New(k) => to.rows[k as usize].clone(),
            }),
        }
    }
}

impl Model for LazyRows {
    type Data = Value;

    fn row_count(&self) -> usize {
        match &*self.shown.borrow() {
            Shown::Settled(l) => l.ids.len(),
            Shown::Applying { rows, .. } => rows.len(),
        }
    }

    fn row_data(&self, row: usize) -> Option<Value> {
        let s = self.shown.borrow();
        let r = match &*s {
            Shown::Settled(l) => l.rows.get(row)?,
            Shown::Applying { from, to, rows, .. } => match *rows.get(row)? {
                Src::Old(k) => &from.rows[k as usize],
                Src::New(k) => &to.rows[k as usize],
            },
        };
        Some(self.src.value(r))
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.notify
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// A list of game rows as the API state holds it (`Library.games`, `recent`, `favourites`,
/// `Search.results`, `Section.games`): plain rows (the mock, `HubLite`, tests) or a view list
/// the worker built (the hub). The host pushes a view list as a [`LazyRows`] and skips it when
/// its version is the one shown. Read as a `Vec<Game>` it builds every row once and keeps them
/// (counted by `materialized`: the hub's hot paths use [`GameList::len`], [`GameList::view`]
/// and the positions instead).
#[derive(Clone, Default)]
pub struct GameList {
    inner: Inner,
}

#[derive(Clone)]
enum Inner {
    Plain(Vec<Game>),
    View {
        list: Arc<ViewList>,
        src: Rc<RowSource>,
        rows: std::cell::OnceCell<Vec<Game>>,
    },
}

impl Default for Inner {
    fn default() -> Inner {
        Inner::Plain(Vec::new())
    }
}

// the counters the tests read (no counting in the app)
#[cfg(any(test, feature = "test-support"))]
thread_local! {
    static MATERIALIZED: Cell<usize> = const { Cell::new(0) };
    static SPLICES: Cell<u64> = const { Cell::new(0) };
}

/// Splices applied by every [`LazyRows`] of this thread so far (the step meter's fake clock in
/// the tests counts one millisecond per splice).
#[cfg(any(test, feature = "test-support"))]
pub fn splices_applied() -> u64 {
    SPLICES.with(Cell::get)
}

/// View lists read as whole `Vec<Game>`s on this thread so far (tests: a focus move or an apply
/// reads none).
#[cfg(any(test, feature = "test-support"))]
pub fn materialized() -> usize {
    MATERIALIZED.with(Cell::get)
}

impl GameList {
    /// A view list read through `src` (covers and patched rows).
    pub fn of_view(list: Arc<ViewList>, src: Rc<RowSource>) -> GameList {
        GameList {
            inner: Inner::View {
                list,
                src,
                rows: std::cell::OnceCell::new(),
            },
        }
    }

    /// The view list, when this is one.
    pub fn view(&self) -> Option<&Arc<ViewList>> {
        match &self.inner {
            Inner::View { list, .. } => Some(list),
            Inner::Plain(_) => None,
        }
    }

    /// The row source of a view list.
    pub fn source(&self) -> Option<&Rc<RowSource>> {
        match &self.inner {
            Inner::View { src, .. } => Some(src),
            Inner::Plain(_) => None,
        }
    }

    /// Rows in the list (no row is built).
    pub fn len(&self) -> usize {
        match &self.inner {
            Inner::Plain(v) => v.len(),
            Inner::View { list, .. } => list.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The key of row `i` (no row is built).
    pub fn key_at(&self, i: usize) -> Option<&str> {
        match &self.inner {
            Inner::Plain(v) => v.get(i).map(|g| g.key.as_str()),
            Inner::View { list, .. } => list.rows.get(i).map(|r| r.key.as_str()),
        }
    }

    /// The game of row `i`, as the theme reads it (one row is built for a view).
    pub fn game_at(&self, i: usize) -> Option<Game> {
        match &self.inner {
            Inner::Plain(v) => v.get(i).cloned(),
            Inner::View { list, src, .. } => list.rows.get(i).map(|r| src.game(r)),
        }
    }

    /// Where the game with `key` is (no row is built; a plain list is searched).
    pub fn position_of_key(&self, key: &str) -> Option<usize> {
        match &self.inner {
            Inner::Plain(v) => v.iter().position(|g| g.key == key),
            Inner::View { list, .. } => list.index_of_key(key),
        }
    }

    /// Does the list hold the game with `key`? (no row is built)
    pub fn has_key(&self, key: &str) -> bool {
        self.position_of_key(key).is_some()
    }

    /// The keys in order (no row is built).
    pub fn keys(&self) -> Vec<&str> {
        match &self.inner {
            Inner::Plain(v) => v.iter().map(|g| g.key.as_str()).collect(),
            Inner::View { list, .. } => list.rows.iter().map(|r| r.key.as_str()).collect(),
        }
    }

    /// Forget the rows built for a read (a row was patched or a cover changed since).
    pub fn invalidate(&mut self) {
        if let Inner::View { rows, .. } = &mut self.inner {
            rows.take();
        }
    }

    /// The rows as plain `Game`s (built once per list for a view; see `materialized`).
    pub fn as_vec(&self) -> &Vec<Game> {
        match &self.inner {
            Inner::Plain(v) => v,
            Inner::View { list, src, rows } => rows.get_or_init(|| {
                #[cfg(any(test, feature = "test-support"))]
                MATERIALIZED.with(|c| c.set(c.get() + 1));
                list.rows.iter().map(|r| src.game(r)).collect()
            }),
        }
    }
}

impl From<Vec<Game>> for GameList {
    fn from(v: Vec<Game>) -> GameList {
        GameList {
            inner: Inner::Plain(v),
        }
    }
}

impl FromIterator<Game> for GameList {
    fn from_iter<I: IntoIterator<Item = Game>>(it: I) -> GameList {
        GameList::from(it.into_iter().collect::<Vec<Game>>())
    }
}

impl<'a> IntoIterator for &'a GameList {
    type Item = &'a Game;
    type IntoIter = std::slice::Iter<'a, Game>;
    fn into_iter(self) -> Self::IntoIter {
        self.as_vec().iter()
    }
}

impl std::ops::Deref for GameList {
    type Target = Vec<Game>;
    fn deref(&self) -> &Vec<Game> {
        self.as_vec()
    }
}

impl std::ops::DerefMut for GameList {
    /// A write turns a view list into plain rows (tests and the rare plain edit).
    fn deref_mut(&mut self) -> &mut Vec<Game> {
        if let Inner::View { .. } = &self.inner {
            let v = self.as_vec().clone();
            self.inner = Inner::Plain(v);
        }
        match &mut self.inner {
            Inner::Plain(v) => v,
            Inner::View { .. } => unreachable!("made plain above"),
        }
    }
}

impl std::fmt::Debug for GameList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.inner {
            Inner::Plain(v) => v.fmt(f),
            Inner::View { list, .. } => f
                .debug_struct("GameList::View")
                .field("len", &list.len())
                .field("version", &list.version)
                .field(
                    "keys",
                    &list.rows.iter().map(|r| &r.key).collect::<Vec<_>>(),
                )
                .finish(),
        }
    }
}

impl PartialEq for GameList {
    fn eq(&self, other: &GameList) -> bool {
        match (self.view(), other.view()) {
            (Some(a), Some(b)) if a.version == b.version && a.len() == b.len() => true,
            _ => self.as_vec() == other.as_vec(),
        }
    }
}

impl ToValue for GameList {
    #[cfg(any(test, feature = "test-support"))]
    const KIND: super::value::Kind = <Vec<Game> as ToValue>::KIND;
    fn to_value(&self) -> Value {
        match &self.inner {
            Inner::Plain(v) => v.to_value(),
            Inner::View { list, src, .. } => Value::Model(slint::ModelRc::new(LazyRows::new(
                list.clone(),
                src.clone(),
            ))),
        }
    }
}

#[cfg(test)]
#[path = "lazy_tests.rs"]
mod tests;
