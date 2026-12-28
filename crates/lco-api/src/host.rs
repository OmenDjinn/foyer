//! `ApiHost`: owns everything pushed into the theme's globals and survives theme swaps.
//!
//! Slint globals are per interpreted instance, so a swap needs every property and callback set
//! again (spec section 2). The host therefore keeps the last value of every property and the
//! shared list models: `attach(sink)` binds a new instance and replays all of it; later
//! `set*` calls push only what changed. Lists are `Rc<VecModel>` shared by all instances, so
//! late data updates rows in place (`patch_game`) and every attached theme sees it.
//!
//! Late updates are guarded per game (finding K6): an update carries a generation; one older than
//! the current generation of that game is dropped, an update for game A touches only A's rows,
//! and a detail update for a game that is no longer selected is dropped.

use super::assets::{AssetResolver, NoAssets};
use super::events::{ApiEvent, CALLBACKS};
use super::keyed::{Done, patch_index, patch_keyed, patch_values};
use super::lazy::{Begin, GameList, LazyRows, RowSource, ViewList};
use super::mirror::{Game, GameDetail, LibraryRow, Section};
use super::value::{ToValue, same_value};
use slint::{Model, ModelRc, VecModel};
use slint_interpreter::{ComponentInstance, Value};
use std::any::Any;
#[cfg(any(test, feature = "test-support"))]
use std::cell::Cell;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

#[cfg(any(test, feature = "test-support"))]
thread_local! {
    static ROW_COMPARES: Cell<usize> = const { Cell::new(0) };
}

/// Whole game rows compared by the host on this thread so far: plain lists compare rows to find
/// what changed; view lists compare versions only (tests: `ui_list_version_skips`,
/// `ui_row_rev_diff`).
#[cfg(any(test, feature = "test-support"))]
pub fn row_compares() -> usize {
    ROW_COMPARES.with(Cell::get)
}

#[cfg(any(test, feature = "test-support"))]
fn count_compares(n: usize) {
    ROW_COMPARES.with(|c| c.set(c.get() + n));
}

/// The count is for the tests; the app's row compare does not count.
#[cfg(not(any(test, feature = "test-support")))]
fn count_compares(_: usize) {}

/// A callback handler installed into the theme.
pub type Callback = Box<dyn Fn(&[Value]) -> Value>;
/// The kind of data a late update carries; each has its own generation counter per game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Data {
    /// The game's row in lists.
    Row,
    /// The selected game's detail (fields, media, description).
    Detail,
}

/// The memory table behind `Nav.recall`.
pub type NavMemory = Rc<RefCell<HashMap<String, i32>>>;
/// The notifier called when the theme queued an event.
pub type Notifier = Rc<dyn Fn()>;

/// Where values go. The real one is an interpreted theme instance; tests use a recorder.
pub trait Sink {
    /// Set a global property.
    fn set_property(&self, global: &str, prop: &str, value: Value) -> Result<(), String>;
    /// Read a global property.
    fn get_property(&self, global: &str, prop: &str) -> Option<Value>;
    /// Install a callback handler.
    fn set_callback(&self, global: &str, name: &str, f: Callback) -> Result<(), String>;
}

impl Sink for ComponentInstance {
    fn set_property(&self, global: &str, prop: &str, value: Value) -> Result<(), String> {
        self.set_global_property(global, prop, value)
            .map_err(|e| format!("{global}.{prop}: {e}"))
    }
    fn get_property(&self, global: &str, prop: &str) -> Option<Value> {
        self.get_global_property(global, prop).ok()
    }
    fn set_callback(&self, global: &str, name: &str, f: Callback) -> Result<(), String> {
        self.set_global_callback(global, name, move |a| f(a))
            .map_err(|e| format!("{global}.{name}: {e}"))
    }
}

/// An accepted `ThemeStore.set`: the theme whose instance called it, the key, the value.
pub type StoreSet = (String, String, String);

/// State the pure callbacks read. Separate from the host so a callback that fires while the host
/// is being updated never needs a second borrow.
#[derive(Default)]
pub struct Shared {
    nav_memory: RefCell<Option<NavMemory>>,
    /// the ThemeStore of every theme shown in this run, by theme id
    stores: RefCell<HashMap<String, HashMap<String, String>>>,
    /// the theme whose instance is attached next
    store_of: RefCell<String>,
    /// accepted `ThemeStore.set` calls the app has not taken yet: (theme, key) and the last value
    store_sets: RefCell<BTreeMap<(String, String), String>>,
    game_index: RefCell<HashMap<String, i32>>,
    /// `Library.games` when it is a view list: `find-index` asks its positions (no map is built
    /// on the UI thread)
    game_view: RefCell<Option<Rc<LazyRows>>>,
    assets: RefCell<Option<Rc<dyn AssetResolver>>>,
    translations: RefCell<HashMap<String, String>>,
    /// where the theme shown now has the logos, by game key ("" = of all games)
    logo_places: RefCell<LogoStore>,
    /// the logo editor's draft (E3-2b.1)
    logo: RefCell<super::logo::LogoWork>,
    /// `Decks.find` (1.10): the ids of the decks made, and the ids wanted and being made (one nothing came of
    /// is in neither: the theme hears 0)
    decks_known: RefCell<(Vec<String>, Vec<String>)>,
    /// `Avatar.frame-of` (1.8): the app's figures; `None`: a see-through picture
    figure: RefCell<Option<FigureFn>>,
    /// a theme asked for a figure while there was none: the app starts its figures
    figure_wanted: RefCell<Option<Rc<dyn Fn()>>>,
    errors: RefCell<Vec<String>>,
    /// `Lco.features`, for `Lco.has` (1.9)
    features: RefCell<Vec<String>>,
    /// `Params.items`, for the `Params.*-of` callbacks (1.9)
    params: RefCell<Vec<super::mirror::Param>>,
    /// the options of each select param, `checked` = the saved value, for `Params.options-of` (1.10)
    param_options: RefCell<Vec<(String, Vec<super::mirror::Choice>)>>,
    /// the font family behind each [[slot]] of kind "font" (its fallback), for `Lco.font` (1.9)
    slot_fonts: RefCell<BTreeMap<String, String>>,
}

/// What draws a figure: `Avatar.frame-of`'s arguments in, an image out.
pub type FigureFn = Rc<dyn Fn(&[Value]) -> Value>;

impl Shared {
    fn assets(&self) -> Rc<dyn AssetResolver> {
        self.assets
            .borrow()
            .clone()
            .unwrap_or_else(|| Rc::new(NoAssets))
    }
    fn err(&self, e: String) {
        let mut v = self.errors.borrow_mut();
        if v.len() < 100 {
            v.push(e);
        }
    }
}

/// The queue of callbacks from the theme.
pub type EventQueue = Rc<RefCell<VecDeque<ApiEvent>>>;

/// Result of a late update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Patch {
    /// Applied to this many rows.
    Applied(usize),
    /// Older than the current generation of that game: dropped.
    Stale,
    /// No row of that game is shown (or it is not the selected game): dropped.
    NotShown,
}

enum Kind {
    /// patched by index
    Plain,
    /// patched by `Game.key` (`set_games`)
    Games(Vec<Game>),
    /// patched by the keys `set_keyed_list` was given
    Keyed(Vec<String>),
    /// patched by `Section.id`, each section's games in its own model (`set_sections`)
    Sections(Vec<SectionModel>),
}

/// One section of a sectioned list (shelves, `Library.groups`) with its own persistent games
/// model (7.1): the outer row is written only when a header field changed, its `games` field is
/// the same `ModelRc` every time, and the games are patched by key inside that model.
struct SectionModel {
    /// the section without its games
    header: Section,
    games: Vec<Game>,
    model: Rc<VecModel<Value>>,
}

/// The section without its games. Every field is named, so a field added to the mirror is a
/// compile error here and not a header change that goes unseen.
fn header_of(s: &Section) -> Section {
    let Section {
        id,
        title,
        subtitle,
        kind,
        games: _,
        count,
        more,
        collapsed,
        color_token,
        icon,
        field,
        value,
        count_text,
    } = s;
    Section {
        id: id.clone(),
        title: title.clone(),
        subtitle: subtitle.clone(),
        kind: kind.clone(),
        games: GameList::default(),
        count: *count,
        more: *more,
        collapsed: *collapsed,
        color_token: color_token.clone(),
        icon: icon.clone(),
        field: field.clone(),
        value: value.clone(),
        count_text: count_text.clone(),
    }
}

/// `header_of(s) == *h` without building the header: every field but `games`.
fn same_header(h: &Section, s: &Section) -> bool {
    let Section {
        id,
        title,
        subtitle,
        kind,
        games: _,
        count,
        more,
        collapsed,
        color_token,
        icon,
        field,
        value,
        count_text,
    } = s;
    h.id == *id
        && h.title == *title
        && h.subtitle == *subtitle
        && h.kind == *kind
        && h.count == *count
        && h.more == *more
        && h.collapsed == *collapsed
        && h.color_token == *color_token
        && h.icon == *icon
        && h.field == *field
        && h.value == *value
        && h.count_text == *count_text
}

fn game_keys(games: &[Game]) -> Vec<&str> {
    games.iter().map(|g| g.key.as_str()).collect()
}

/// Two plain lists of rows are the same (counted: every row of two lists of one length).
fn same_rows(a: &[Game], b: &[Game]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    count_compares(a.len());
    a == b
}

/// Patch a model holding `old` games to `new` by key (by index when a key is listed twice).
fn patch_games(model: &VecModel<Value>, old: &[Game], new: &[Game]) -> Done {
    patch_keyed(
        model,
        &game_keys(old),
        &game_keys(new),
        &mut |o, n| {
            count_compares(1);
            old[o] != new[n]
        },
        &mut |n| new[n].to_value(),
    )
    .unwrap_or_else(|| {
        patch_index(
            model,
            new.len(),
            &mut |i| {
                count_compares(1);
                old.get(i).is_none_or(|g| *g != new[i])
            },
            &mut |i| new[i].to_value(),
        )
    })
}

impl SectionModel {
    fn new(s: &Section) -> SectionModel {
        SectionModel {
            header: header_of(s),
            games: s.games.as_vec().clone(),
            model: Rc::new(VecModel::from(
                s.games.iter().map(ToValue::to_value).collect::<Vec<_>>(),
            )),
        }
    }

    /// The outer row: the header with this section's own games model.
    fn row(&self) -> Value {
        let mut v = self.header.to_value();
        if let Value::Struct(st) = &mut v {
            st.set_field(
                "games".into(),
                Value::Model(ModelRc::from(self.model.clone())),
            );
        }
        v
    }

    /// Patch the games model to the section's games; the header is taken as given.
    fn patch(&mut self, s: &Section) -> Done {
        if !same_header(&self.header, s) {
            self.header = header_of(s);
        }
        // the same rows in the same order (a name or a badge changed): one pass that compares,
        // then writes and keeps only the changed rows, no key maps and no copy of the section
        // (`bench_group_push`: a section holds up to 5000 games)
        if self.games.len() == s.games.len() {
            let mut changed = Vec::new();
            let same_keys = self
                .games
                .iter()
                .zip(s.games.iter())
                .enumerate()
                .all(|(i, (o, n))| {
                    // a whole row compared once (its key is its first field)
                    count_compares(1);
                    if o == n {
                        return true;
                    }
                    changed.push(i);
                    o.key == n.key
                });
            if same_keys {
                for &i in &changed {
                    self.model.set_row_data(i, s.games[i].to_value());
                    self.games[i].clone_from(&s.games[i]);
                }
                return Done {
                    writes: changed.len(),
                    reset: false,
                };
            }
        }
        let d = patch_games(&self.model, &self.games, &s.games);
        self.games = s.games.as_vec().clone();
        d
    }
}

/// Model writes of one list (tests, `make perf-nav` and the bench read them).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ListCounts {
    /// rows of the list itself written (pushes and `patch_game`)
    pub writes: usize,
    /// rows written inside the games models of its sections
    pub inner_writes: usize,
    /// `set_vec` resets of the list or of a section's games model
    pub resets: usize,
}

struct List {
    model: Rc<VecModel<Value>>,
    kind: Kind,
    counts: ListCounts,
}

fn k(g: &str, p: &str) -> (String, String) {
    (g.to_string(), p.to_string())
}

/// See the module docs.
pub struct ApiHost {
    sink: Option<Rc<dyn Sink>>,
    values: HashMap<(String, String), Value>,
    lists: HashMap<(String, String), List>,
    touched: BTreeSet<(String, String)>,
    gens: HashMap<(String, Data), u64>,
    selected_key: Option<String>,
    shared: Rc<Shared>,
    queue: EventQueue,
    /// Counts attaches and detaches. A handler remembers the epoch it was installed in and
    /// drops its events when the epoch moved on (an old instance firing after a swap).
    epoch: Rc<std::cell::Cell<u64>>,
    notify: Rc<RefCell<Option<Notifier>>>,
    set_errors: Vec<String>,
    /// Model writes (row sets, inserts, removals) done by list pushes; each one notifies the
    /// theme's views. Unchanged lists write nothing.
    list_writes: usize,
    /// Game and section lists skipped because they equal the last push.
    list_skips: usize,
    /// Pushes that replaced a model's rows with `set_vec` (a sort, a view change).
    list_resets: usize,
    /// The rows each plain or keyed list was last pushed from: the same rows again build no
    /// values and compare none (phase perf: `Library.tabs` and `collections` of 200 categories
    /// cost about 1 ms a push)
    sources: HashMap<(String, String), Box<dyn Any>>,
    /// Plain and keyed list pushes skipped that way
    source_skips: usize,
    /// Game lists shown as [`LazyRows`] over the worker's view lists (phase perf 8.3)
    views: HashMap<(String, String), View>,
    /// Covers and patched rows every view list reads
    src: Rc<RowSource>,
    /// the hub's `selected-index` and 1.3 section indices (see `set_selection_index`)
    sel_index: i32,
    sel_section: (i32, i32),
    /// 1.21: the games of each group, for `Library.selected-row`
    row_lens: Vec<usize>,
}

/// A list the host shows over view lists.
enum View {
    /// one list of games
    Games(Rc<LazyRows>),
    /// sections (`Library.groups`, `Library.shelves`), each with its own games model
    Sections(SectionsView),
}

/// A sectioned list of view lists: the outer model holds the headers; a section keeps its
/// [`LazyRows`] while its id stays (the theme keeps that section's items).
struct SectionsView {
    outer: Rc<VecModel<Value>>,
    secs: Vec<SecView>,
    counts: ListCounts,
}

struct SecView {
    /// the section without its games
    header: Section,
    rows: Rc<LazyRows>,
}

impl SecView {
    fn row(&self) -> Value {
        let mut v = self.header.to_value();
        if let Value::Struct(st) = &mut v {
            st.set_field(
                "games".into(),
                Value::Model(ModelRc::from(self.rows.clone())),
            );
        }
        v
    }
}

impl View {
    fn model(&self) -> Value {
        match self {
            View::Games(r) => Value::Model(ModelRc::from(r.clone())),
            View::Sections(sv) => Value::Model(ModelRc::from(sv.outer.clone())),
        }
    }

    /// Every games model of the entry.
    fn rows(&self) -> Vec<Rc<LazyRows>> {
        match self {
            View::Games(r) => vec![r.clone()],
            View::Sections(sv) => sv.secs.iter().map(|s| s.rows.clone()).collect(),
        }
    }

    #[cfg(any(test, feature = "e2e"))]
    fn counts(&self) -> ListCounts {
        match self {
            View::Games(r) => {
                let (writes, resets) = r.counts();
                ListCounts {
                    writes,
                    inner_writes: 0,
                    resets,
                }
            }
            View::Sections(sv) => {
                let mut c = sv.counts;
                for s in &sv.secs {
                    let (w, r) = s.rows.counts();
                    c.inner_writes += w;
                    c.resets += r;
                }
                c
            }
        }
    }
}

impl Default for ApiHost {
    fn default() -> ApiHost {
        ApiHost::new()
    }
}

/// The detail with the words a theme used to work out of it, said by the same helpers as the live host: `about`,
/// `about-label`, `size-text` and `source-text` out of the fields, `Field.badge` on each field, and (1.22) `side-lines`, the
/// lines under the cover with the source in place of how it is started.
fn with_side_lines(d: &GameDetail) -> GameDetail {
    use lco_core::ui_words as w;
    let mut d = d.clone();
    for f in &mut d.fields {
        f.badge = w::badge_text(&f.key, &f.label, &f.text);
    }
    let view: Vec<w::DetailField> = d
        .fields
        .iter()
        .map(|f| {
            (
                f.key.as_str(),
                f.label.as_str(),
                f.state.as_str(),
                f.text.as_str(),
            )
        })
        .collect();
    let (about, about_label, size) = w::detail_words(&view);
    d.source_text = w::source_line(&d.game.runner_label, &size);
    d.about = about;
    d.about_label = about_label;
    d.size_text = size;
    d.side_lines = w::game_side_lines(
        &d.source_text,
        &d.game.playtime_text,
        &w::game_last_text(&d.game.last_played_text),
    );
    d
}

/// What the host keeps of `Library.selected` (End 3, E3-5b.2c.2b): the last detail it sent (`None`: the sink's struct was
/// patched since, so the next put is sent), and the two picture lists the theme holds. They are the same two models for
/// every game and every put, patched in place the way Live's `keep_rows` did, so the repeaters over them draw only the
/// rows that changed.
struct SelState {
    detail: Option<GameDetail>,
    shots: Rc<VecModel<Value>>,
    screens: Rc<VecModel<Value>>,
}

/// `m` made to hold `l`: an equal row is left alone, another is changed in place, the list grows or shrinks at its end.
fn keep_rows(m: &VecModel<Value>, l: Vec<Value>) {
    let n = l.len();
    for (i, v) in l.into_iter().enumerate() {
        match m.row_data(i) {
            Some(old) if old == v => {}
            Some(_) => m.set_row_data(i, v),
            None => m.push(v),
        }
    }
    for i in (n..m.row_count()).rev() {
        m.remove(i);
    }
}

fn rows_of(v: Option<&Value>) -> Vec<Value> {
    match v {
        Some(Value::Model(m)) => (0..m.row_count()).filter_map(|i| m.row_data(i)).collect(),
        _ => Vec::new(),
    }
}

impl ApiHost {
    /// `Library.selected`, put by `set_selected` and `patch_detail` alike. `shots` and `screenshots` are two models the
    /// host keeps (patched in place, never replaced); `fields`, `versions`, `media.extra` and `game.badges` are handed
    /// the model the theme holds when the last detail had equal rows. The struct is sent when the detail changed in
    /// anything but the two picture lists (those reach the theme through their models).
    fn put_detail(&mut self, detail: &GameDetail) {
        let key = k("Library", "selected");
        let new = with_side_lines(detail);
        let (prev, shots, screens) = match self
            .sources
            .get(&key)
            .and_then(|b| b.downcast_ref::<SelState>())
        {
            Some(s) => (s.detail.clone(), s.shots.clone(), s.screens.clone()),
            None => (
                None,
                Rc::new(VecModel::default()),
                Rc::new(VecModel::default()),
            ),
        };
        let mut val = new.to_value();
        if let Value::Struct(st) = &mut val {
            keep_rows(&shots, rows_of(st.get_field("shots")));
            keep_rows(&screens, rows_of(st.get_field("screenshots")));
            st.set_field("shots".into(), Value::Model(ModelRc::from(shots.clone())));
            st.set_field(
                "screenshots".into(),
                Value::Model(ModelRc::from(screens.clone())),
            );
            if let (Some(p), Some(Value::Struct(old))) = (prev.as_ref(), self.values.get(&key)) {
                let reuse =
                    |st: &mut slint_interpreter::Struct, outer: Option<&str>, name: &str| {
                        let src = match outer {
                            None => old.get_field(name).cloned(),
                            Some(o) => match old.get_field(o) {
                                Some(Value::Struct(os)) => os.get_field(name).cloned(),
                                _ => None,
                            },
                        };
                        let Some(m) = src else { return };
                        match outer {
                            None => st.set_field(name.to_string(), m),
                            Some(o) => {
                                if let Some(Value::Struct(mut ns)) = st.get_field(o).cloned() {
                                    ns.set_field(name.to_string(), m);
                                    st.set_field(o.to_string(), Value::Struct(ns));
                                }
                            }
                        }
                    };
                if p.fields == new.fields {
                    reuse(st, None, "fields");
                }
                if p.versions == new.versions {
                    reuse(st, None, "versions");
                }
                if p.media.extra == new.media.extra {
                    reuse(st, Some("media"), "extra");
                }
                if p.game.badges == new.game.badges {
                    reuse(st, Some("game"), "badges");
                }
            }
        }
        let same = prev.as_ref().is_some_and(|p| {
            let (mut a, mut b) = (p.clone(), new.clone());
            for d in [&mut a, &mut b] {
                d.shots.clear();
                d.screenshots.clear();
            }
            a == b
        }) && self.values.contains_key(&key);
        self.sources.insert(
            key.clone(),
            Box::new(SelState {
                detail: Some(new),
                shots,
                screens,
            }),
        );
        self.touched.insert(key.clone());
        if same {
            return;
        }
        self.values.insert(key.clone(), val.clone());
        self.push(&key, val);
    }

    /// A host with nothing attached.
    pub fn new() -> ApiHost {
        ApiHost {
            sink: None,
            values: HashMap::new(),
            lists: HashMap::new(),
            touched: BTreeSet::new(),
            gens: HashMap::new(),
            selected_key: None,
            shared: Rc::new(Shared::default()),
            queue: Rc::default(),
            epoch: Rc::default(),
            notify: Rc::default(),
            set_errors: Vec::new(),
            list_writes: 0,
            list_skips: 0,
            list_resets: 0,
            sources: HashMap::new(),
            source_skips: 0,
            views: HashMap::new(),
            src: RowSource::new(),
            sel_index: 0,
            sel_section: (-1, -1),
            row_lens: Vec::new(),
        }
    }

    /// The covers and patched rows every view list reads (shared with the hub's art store).
    pub fn row_source(&self) -> Rc<RowSource> {
        self.src.clone()
    }

    // ---- wiring -----------------------------------------------------------------------

    /// Asset lookup for `Lco.asset` and `Lco.icon`.
    pub fn set_assets(&mut self, a: Rc<dyn AssetResolver>) {
        *self.shared.assets.borrow_mut() = Some(a);
    }

    /// The figures behind `Avatar.frame-of` (1.8), and what is called when a theme asks for one
    /// before there are any.
    pub fn set_figure(&mut self, f: Option<FigureFn>) {
        *self.shared.figure.borrow_mut() = f;
    }
    pub fn set_figure_wanted(&mut self, f: Option<Rc<dyn Fn()>>) {
        *self.shared.figure_wanted.borrow_mut() = f;
    }

    /// Whose file stands behind a slot now ("user", "theme" or ""): what `Lco.asset-source` answers.
    pub fn asset_source(&self, slot: &str) -> &'static str {
        self.shared.assets().source(slot)
    }

    /// The features `Lco.has` answers from (the ones `Lco.features` holds).
    pub fn know_features(&mut self, f: &[String]) {
        if *self.shared.features.borrow() != f {
            *self.shared.features.borrow_mut() = f.to_vec();
        }
    }

    /// The decks made and the ones wanted but not there yet (1.10, `Decks.find`).
    pub fn know_decks(&mut self, made: &[String], wanted: &[String]) {
        let mut k = self.shared.decks_known.borrow_mut();
        if k.0 != made || k.1 != wanted {
            *k = (made.to_vec(), wanted.to_vec());
        }
    }

    /// The parameters the `Params.*-of` callbacks answer from (the ones `Params.items` holds).
    pub fn know_params(&mut self, p: &[super::mirror::Param]) {
        if *self.shared.params.borrow() != p {
            *self.shared.params.borrow_mut() = p.to_vec();
        }
    }

    /// The options of each select parameter of the theme that is shown (`Params.options-of`).
    pub fn know_param_options(&mut self, p: &[(String, Vec<super::mirror::Choice>)]) {
        if *self.shared.param_options.borrow() != p {
            *self.shared.param_options.borrow_mut() = p.to_vec();
        }
    }

    /// The font family of each font slot of the theme that is shown (`Lco.font`).
    pub fn know_slot_fonts(&mut self, m: BTreeMap<String, String>) {
        *self.shared.slot_fonts.borrow_mut() = m;
    }

    /// The memory table behind `Nav.recall` (from `NavState::memory_handle`).
    pub fn set_nav_memory(&mut self, m: NavMemory) {
        *self.shared.nav_memory.borrow_mut() = Some(m);
    }

    /// Translations for `Lco.tr` (English text -> translated text).
    #[allow(dead_code)] // no caller in the app yet (`Lco.tr` answers the English text); the tests use it
    pub fn set_translations(&mut self, t: HashMap<String, String>) {
        *self.shared.translations.borrow_mut() = t;
    }

    /// The instance attached next is one of theme `id`: its `ThemeStore` is that theme's. The instance that
    /// is attached now keeps its own theme's, whenever it calls.
    pub fn theme_shown(&mut self, id: &str) {
        *self.shared.store_of.borrow_mut() = id.to_string();
    }

    /// What the `ThemeStore` of theme `id` holds (from state.db).
    pub fn load_theme_store(&mut self, id: &str, m: HashMap<String, String>) {
        self.shared.stores.borrow_mut().insert(id.to_string(), m);
    }

    /// The logo places of the theme that is shown (x, y and size by game key, "" = of all games).
    pub fn load_logo_places(&mut self, m: LogoStore) {
        *self.shared.logo_places.borrow_mut() = m;
    }

    /// The place of the logo of the game with this key as a theme reads it: its own place, else the one of all games
    /// ("" is the place of all games).
    pub fn logo_place_of(&self, key: &str) -> super::mirror::LogoPlace {
        place_value(&self.shared.logo_places.borrow(), key)
    }

    /// Work on the logo editor's state.
    pub fn logo_with<R>(&self, f: impl FnOnce(&mut super::logo::LogoWork) -> R) -> R {
        f(&mut self.shared.logo.borrow_mut())
    }

    /// Did the editor change by something no queued event pushed (`frame`, `grow`)? Asked once per change.
    pub fn logo_take_dirty(&self) -> bool {
        self.shared.logo.borrow_mut().take_dirty()
    }

    /// The `ThemeStore.set` calls accepted since the last call (of each key the last one).
    pub fn take_store_sets(&self) -> Vec<StoreSet> {
        let sets = self.shared.store_sets.take();
        sets.into_iter().map(|((t, k), v)| (t, k, v)).collect()
    }

    /// Called whenever the theme queued an event, so the app can schedule a drain.
    pub fn set_notify(&mut self, f: Option<Notifier>) {
        *self.notify.borrow_mut() = f;
    }

    /// Are callbacks waiting?
    pub fn has_events(&self) -> bool {
        !self.queue.borrow().is_empty()
    }

    /// Take the queued callbacks, oldest first.
    pub fn drain_events(&self) -> Vec<ApiEvent> {
        self.queue.borrow_mut().drain(..).collect()
    }

    /// Callback argument errors and property set errors since the last call.
    pub fn take_errors(&mut self) -> Vec<String> {
        let mut e = std::mem::take(&mut self.set_errors);
        e.append(&mut self.shared.errors.borrow_mut());
        e
    }

    /// Bind a new theme instance: install every callback, then replay every property. The
    /// previous instance is forgotten (the caller drops it).
    pub fn attach(&mut self, sink: Rc<dyn Sink>) {
        self.epoch.set(self.epoch.get() + 1);
        self.queue.borrow_mut().clear();
        self.install_callbacks(sink.as_ref());
        // fixed order keeps replay deterministic
        let mut keys: Vec<_> = self
            .values
            .keys()
            .cloned()
            .chain(self.lists.keys().cloned())
            .chain(self.views.keys().cloned())
            .collect();
        keys.sort();
        keys.dedup();
        for key in keys {
            let v = match (self.lists.get(&key), self.views.get(&key)) {
                (_, Some(v)) => v.model(),
                (Some(l), None) => Value::Model(ModelRc::from(l.model.clone())),
                (None, None) => self.values[&key].clone(),
            };
            if let Err(e) = sink.set_property(&key.0, &key.1, v) {
                self.set_errors.push(e);
            }
        }
        self.sink = Some(sink);
    }

    /// Forget the instance (before a swap, or in safe mode).
    #[allow(dead_code)] // no caller in the app yet; the tests use it
    pub fn detach(&mut self) {
        self.epoch.set(self.epoch.get() + 1);
        self.queue.borrow_mut().clear();
        self.sink = None;
    }

    /// Is a theme attached?
    pub fn attached(&self) -> bool {
        self.sink.is_some()
    }

    fn install_callbacks(&self, sink: &dyn Sink) {
        let store_of: Rc<str> = self.shared.store_of.borrow().as_str().into();
        for (g, c) in CALLBACKS {
            let queue = self.queue.clone();
            let notify = self.notify.clone();
            let shared = self.shared.clone();
            let (g, c) = (*g, *c);
            let epoch = self.epoch.clone();
            let mine = epoch.get();
            let store_of = store_of.clone();
            // 1.21: `Forms.press` and `Forms.back` answer a list index; -1 is "the cursor stays", what the Hub always says
            let none = if g == "Forms" && (c == "press" || c == "back") {
                Value::Number(-1.0)
            } else {
                Value::Void
            };
            let handler = move |args: &[Value]| -> Value {
                if epoch.get() != mine {
                    return none.clone();
                }
                match ApiEvent::parse(g, c, args) {
                    Some(ev) => {
                        // phase 6a: the caps of a store; a refused set is dropped here, so `get`
                        // never answers it and nothing is written
                        if let ApiEvent::ThemeStoreSet { key, value } = &ev {
                            let mut stores = shared.stores.borrow_mut();
                            let store = stores.entry(store_of.to_string()).or_default();
                            if !super::store_caps::admit(store, key, value) {
                                return Value::Void;
                            }
                            let at = (store_of.to_string(), key.clone());
                            shared.store_sets.borrow_mut().insert(at, value.clone());
                        }
                        queue.borrow_mut().push_back(ev);
                        // clone out of the RefCell: the notifier may re-enter
                        let n = notify.borrow().clone();
                        if let Some(n) = n {
                            n();
                        }
                    }
                    None => shared.err(format!("{g}.{c}: bad arguments {args:?}")),
                }
                none.clone()
            };
            if let Err(e) = sink.set_callback(g, c, Box::new(handler)) {
                self.shared.err(e);
            }
        }
        let s = self.shared.clone();
        let pure: Vec<(&str, &str, Callback)> = vec![
            (
                "Avatar",
                "frame-of",
                Box::new({
                    let s = s.clone();
                    move |a| {
                        // (cloned out first: the figures may set nothing here, but take no chances
                        // with a borrow held across them)
                        let f = s.figure.borrow().clone();
                        match f {
                            Some(f) => f(a),
                            None => {
                                let w = s.figure_wanted.borrow().clone();
                                if let Some(w) = w {
                                    w();
                                }
                                Value::Image(slint::Image::default())
                            }
                        }
                    }
                }),
            ),
            (
                "Lco",
                "asset",
                Box::new({
                    let s = s.clone();
                    move |a| Value::Image(s.assets().asset(&str_arg(a, 0)))
                }),
            ),
            (
                "Lco",
                "icon",
                Box::new({
                    let s = s.clone();
                    move |a| Value::Image(s.assets().icon(&str_arg(a, 0)))
                }),
            ),
            (
                "Lco",
                "has",
                Box::new({
                    let s = s.clone();
                    move |a| {
                        let name = str_arg(a, 0);
                        Value::Bool(s.features.borrow().contains(&name))
                    }
                }),
            ),
            (
                "Lco",
                "asset-source",
                Box::new({
                    let s = s.clone();
                    move |a| s.assets().source(&str_arg(a, 0)).to_string().to_value()
                }),
            ),
            (
                "Lco",
                "font",
                Box::new({
                    let s = s.clone();
                    move |a| {
                        s.slot_fonts
                            .borrow()
                            .get(&str_arg(a, 0))
                            .cloned()
                            .unwrap_or_default()
                            .to_value()
                    }
                }),
            ),
            (
                "Params",
                "color-of",
                Box::new({
                    let s = s.clone();
                    move |a| {
                        let key = str_arg(a, 0);
                        let p = s.params.borrow();
                        match p.iter().find(|p| p.key == key) {
                            Some(p) => p.color.to_value(),
                            None => slint::Color::from_argb_u8(0, 0, 0, 0).to_value(),
                        }
                    }
                }),
            ),
            (
                "Params",
                "num-of",
                Box::new({
                    let s = s.clone();
                    move |a| {
                        let key = str_arg(a, 0);
                        let p = s.params.borrow();
                        Value::Number(
                            p.iter()
                                .find(|p| p.key == key)
                                .map_or(0.0, |p| f64::from(p.num)),
                        )
                    }
                }),
            ),
            (
                "Params",
                "flag-of",
                Box::new({
                    let s = s.clone();
                    move |a| {
                        let key = str_arg(a, 0);
                        let p = s.params.borrow();
                        Value::Bool(p.iter().find(|p| p.key == key).is_some_and(|p| p.flag))
                    }
                }),
            ),
            (
                "Params",
                "text-of",
                Box::new({
                    let s = s.clone();
                    move |a| {
                        let key = str_arg(a, 0);
                        let p = s.params.borrow();
                        p.iter()
                            .find(|p| p.key == key)
                            .map(|p| p.text.clone())
                            .unwrap_or_default()
                            .to_value()
                    }
                }),
            ),
            (
                "Decks",
                "find",
                // 1.10: where the deck of an id stands: 1 and up = items[n - 1], -1 = wanted and being made, 0 = no deck
                // of it here (never asked, nothing came of it, or it fell out of the kept 24)
                Box::new({
                    let s = s.clone();
                    move |a| {
                        let id = str_arg(a, 0);
                        let k = s.decks_known.borrow();
                        let n = match k.0.iter().position(|x| *x == id) {
                            Some(p) => (p + 1) as f64,
                            None if k.1.contains(&id) => -1.0,
                            None => 0.0,
                        };
                        Value::Number(n)
                    }
                }),
            ),
            (
                "Params",
                "options-of",
                // 1.10: the options of a select param of the theme that is shown (`checked` = the saved
                // value); a key without options gives an empty list
                Box::new({
                    let s = s.clone();
                    move |a| {
                        let key = str_arg(a, 0);
                        let o = s.param_options.borrow();
                        o.iter()
                            .find(|(k, _)| *k == key)
                            .map(|(_, c)| c.clone())
                            .unwrap_or_default()
                            .to_value()
                    }
                }),
            ),
            (
                "Lco",
                "tr",
                Box::new({
                    let s = s.clone();
                    move |a| {
                        let key = str_arg(a, 0);
                        let out = s.translations.borrow().get(&key).cloned().unwrap_or(key);
                        out.to_value()
                    }
                }),
            ),
            (
                "Lco",
                "token-color",
                // 1.2: a neutral colour for a token the theme did not map: one grey for every token
                Box::new(|_a| slint::Color::from_rgb_u8(0x8a, 0x8f, 0x98).to_value()),
            ),
            (
                "LogoPlaces",
                "place-of",
                Box::new({
                    let s = s.clone();
                    move |a| place_value(&s.logo_places.borrow(), &str_arg(a, 0)).to_value()
                }),
            ),
            // 1.21: the logo editor lives in the NXE host; the Hub takes the frame and never changes a size
            (
                "LogoEditor",
                "frame",
                Box::new({
                    let s = s.clone();
                    let notify = self.notify.clone();
                    move |a| {
                        if let Some(Value::Struct(t)) = a.first() {
                            let g = |k: &str| match t.get_field(k) {
                                Some(Value::Number(n)) => *n,
                                _ => 0.0,
                            };
                            s.logo.borrow_mut().set_frame(lco_core::logo_draft::Frame {
                                w: g("w"),
                                h: g("h"),
                                room: g("room"),
                                left: g("left"),
                                low: g("low"),
                                unit: g("unit"),
                                px: g("px"),
                            });
                            // the size drawn changed: the next pass pushes it
                            let n = notify.borrow().clone();
                            if let Some(n) = n {
                                n();
                            }
                        }
                        Value::Void
                    }
                }),
            ),
            (
                "LogoEditor",
                "grow",
                Box::new({
                    let s = s.clone();
                    let notify = self.notify.clone();
                    move |a| {
                        let by = match a.first() {
                            Some(Value::Number(n)) => *n,
                            _ => 0.0,
                        };
                        // answered at once from the draft; the pass that follows pushes the new size
                        let changed = s.logo.borrow_mut().grow(by);
                        if changed {
                            let n = notify.borrow().clone();
                            if let Some(n) = n {
                                n();
                            }
                        }
                        Value::Bool(changed)
                    }
                }),
            ),
            (
                "Nav",
                "recall",
                Box::new({
                    let s = s.clone();
                    move |a| {
                        let screen = str_arg(a, 0);
                        let n = s
                            .nav_memory
                            .borrow()
                            .as_ref()
                            .and_then(|m| m.borrow().get(&screen).copied())
                            .unwrap_or(0);
                        Value::Number(f64::from(n))
                    }
                }),
            ),
            (
                "Library",
                "find-index",
                Box::new({
                    let s = s.clone();
                    move |a| {
                        let key = str_arg(a, 0);
                        let view = s.game_view.borrow().clone();
                        let at = match view {
                            Some(v) => v.position_of_key(&key).map_or(-1, |i| i as i32),
                            None => s.game_index.borrow().get(&key).copied().unwrap_or(-1),
                        };
                        Value::Number(f64::from(at))
                    }
                }),
            ),
            (
                "ThemeStore",
                "get",
                Box::new({
                    let s = s.clone();
                    let store_of = store_of.clone();
                    move |a| {
                        s.stores
                            .borrow()
                            .get(&*store_of)
                            .and_then(|m| m.get(&str_arg(a, 0)).cloned())
                            .unwrap_or_default()
                            .to_value()
                    }
                }),
            ),
        ];
        for (g, c, f) in pure {
            if let Err(e) = sink.set_callback(g, c, f) {
                self.shared.err(e);
            }
        }
    }

    // ---- properties --------------------------------------------------------------------

    fn push(&mut self, key: &(String, String), v: Value) {
        if let Some(s) = &self.sink
            && let Err(e) = s.set_property(&key.0, &key.1, v)
        {
            self.set_errors.push(e);
        }
    }

    /// Write an in-out property the theme owns (`Nav.zone`, D82) into the attached instance
    /// only: the value is neither kept nor replayed, so it never shadows the theme's own later
    /// writes and never compares equal to a stale copy.
    pub fn set_theme_owned<T: ToValue>(&mut self, global: &str, prop: &str, v: &T) {
        self.push(&k(global, prop), v.to_value());
    }

    /// Set a scalar or struct property. Unchanged scalars are not pushed again.
    pub fn set<T: ToValue>(&mut self, global: &str, prop: &str, v: &T) {
        let key = k(global, prop);
        let val = v.to_value();
        self.touched.insert(key.clone());
        if self
            .values
            .get(&key)
            .is_some_and(|old| same_value(old, &val))
        {
            return;
        }
        self.values.insert(key.clone(), val.clone());
        self.push(&key, val);
    }

    /// `Forms.current` (End 3, E3-5b.2c.2b): the whole form, as Live puts it. Every list of the struct that holds the
    /// rows of the last form again (`rows`, `pages`, `page-icons`, `page-ids`, `page-glyphs`, `ring`) is handed the
    /// SAME model the theme holds, so a re-put that changes only `direct`, `level`, `sub-row` or `own-back` does not
    /// fire `changed rows` (settings.slint, layout.slint); a list with other rows is a NEW model, so it does. The scalars
    /// update either way. The last form is kept in `sources` (`forget` drops it with the value).
    pub fn set_form(&mut self, f: &super::mirror::Form) {
        let key = k("Forms", "current");
        // the same form again (three puts per form change): nothing to build
        if self.values.contains_key(&key)
            && self
                .sources
                .get(&key)
                .and_then(|b| b.downcast_ref::<super::mirror::Form>())
                .is_some_and(|prev| prev == f)
        {
            self.touched.insert(key);
            return;
        }
        let mut val = f.to_value();
        if let (Some(prev), Some(Value::Struct(old)), Value::Struct(new)) = (
            self.sources
                .get(&key)
                .and_then(|b| b.downcast_ref::<super::mirror::Form>()),
            self.values.get(&key),
            &mut val,
        ) {
            let same = [
                ("rows", prev.rows == f.rows),
                ("pages", prev.pages == f.pages),
                ("page-icons", prev.page_icons == f.page_icons),
                ("page-ids", prev.page_ids == f.page_ids),
                ("page-glyphs", prev.page_glyphs == f.page_glyphs),
                ("ring", prev.ring == f.ring),
            ];
            for (name, same) in same {
                if same && let Some(m) = old.get_field(name) {
                    new.set_field(name.to_string(), m.clone());
                }
            }
        }
        self.sources.insert(key.clone(), Box::new(f.clone()));
        self.touched.insert(key.clone());
        if self
            .values
            .get(&key)
            .is_some_and(|old| same_value(old, &val))
        {
            return;
        }
        self.values.insert(key.clone(), val.clone());
        self.push(&key, val);
    }

    /// Set a list property. The model is created once and shared with every theme instance;
    /// later calls replace its contents in place (patched by index).
    pub fn set_list<T: ToValue + PartialEq + Clone + 'static>(
        &mut self,
        global: &str,
        prop: &str,
        items: &[T],
    ) {
        let key = k(global, prop);
        if matches!(
            self.lists.get(&key),
            Some(List {
                kind: Kind::Plain,
                ..
            })
        ) && self.same_source(&key, items)
        {
            self.touched.insert(key);
            self.source_skips += 1;
            return;
        }
        self.sources.insert(key.clone(), Box::new(items.to_vec()));
        let vals: Vec<Value> = items.iter().map(ToValue::to_value).collect();
        self.touched.insert(key.clone());
        match self.lists.get_mut(&key) {
            Some(l) => {
                let done = patch_values(&l.model, vals);
                l.kind = Kind::Plain;
                Self::count(&mut self.list_writes, &mut self.list_resets, l, done, false);
            }
            None => self.new_list(key, vals, Kind::Plain),
        }
    }

    /// A list the theme keeps copies of or watches with `changed` (End 3, E3-5b.2b): changed
    /// rows go out as a NEW model, the way Live puts every list. A copy the theme took (the
    /// page's prompts kept while a layer is open, a fade's old rows, a picker's rows behind
    /// another layer) keeps its own rows, and `changed` fires, which a model patched in place
    /// never does. The same rows again send nothing, as in [`Self::set_list`].
    pub fn set_list_fresh<T: ToValue + PartialEq + Clone + 'static>(
        &mut self,
        global: &str,
        prop: &str,
        items: &[T],
    ) {
        let key = k(global, prop);
        if matches!(
            self.lists.get(&key),
            Some(List {
                kind: Kind::Plain,
                ..
            })
        ) && self.same_source(&key, items)
        {
            self.touched.insert(key);
            self.source_skips += 1;
            return;
        }
        self.sources.insert(key.clone(), Box::new(items.to_vec()));
        let vals: Vec<Value> = items.iter().map(ToValue::to_value).collect();
        self.touched.insert(key.clone());
        // a replaced model counts as one write and one reset of the list
        let before = self.lists.get(&key).map(|l| l.counts);
        let rows = vals.len();
        self.new_list(key.clone(), vals, Kind::Plain);
        if let (Some(mut c), Some(l)) = (before, self.lists.get_mut(&key)) {
            c.writes += rows.max(1);
            c.resets += 1;
            l.counts = c;
            self.list_writes += rows.max(1);
            self.list_resets += 1;
        }
    }

    /// A list whose rows are matched by `key_of` (spec 9): an insert or a removal is one
    /// `insert` or `remove`, a changed row one `set_row_data`, a moved row a `remove` plus an
    /// `insert`, and a reorder or a list of mostly new rows one `set_vec`. A key listed twice
    /// falls back to the index patch.
    pub fn set_keyed_list<T: ToValue + PartialEq + Clone + 'static>(
        &mut self,
        global: &str,
        prop: &str,
        rows: &[T],
        key_of: impl Fn(&T) -> String,
    ) {
        let key = k(global, prop);
        if matches!(
            self.lists.get(&key),
            Some(List {
                kind: Kind::Keyed(_),
                ..
            })
        ) && self.same_source(&key, rows)
        {
            self.touched.insert(key);
            self.source_skips += 1;
            return;
        }
        self.sources.insert(key.clone(), Box::new(rows.to_vec()));
        self.touched.insert(key.clone());
        let keys: Vec<String> = rows.iter().map(key_of).collect();
        let vals: Vec<Value> = rows.iter().map(ToValue::to_value).collect();
        match self.lists.get_mut(&key) {
            Some(l) => {
                let done = match &l.kind {
                    Kind::Keyed(old) => {
                        let olds: Vec<Value> = (0..l.model.row_count())
                            .map(|i| l.model.row_data(i).unwrap_or_default())
                            .collect();
                        let ok: Vec<&str> = old.iter().map(String::as_str).collect();
                        let nk: Vec<&str> = keys.iter().map(String::as_str).collect();
                        patch_keyed(
                            &l.model,
                            &ok,
                            &nk,
                            &mut |o, n| olds.get(o).is_none_or(|v| !same_value(v, &vals[n])),
                            &mut |n| vals[n].clone(),
                        )
                    }
                    _ => None,
                }
                .unwrap_or_else(|| patch_values(&l.model, vals.clone()));
                l.kind = Kind::Keyed(keys);
                Self::count(&mut self.list_writes, &mut self.list_resets, l, done, false);
            }
            None => self.new_list(key, vals, Kind::Keyed(keys)),
        }
    }

    /// A list of games that can be patched row by row, matched by `Game.key`.
    /// `Library.games` also feeds `find-index`.
    pub fn set_games(&mut self, global: &str, prop: &str, games: &[Game]) {
        let key = k(global, prop);
        if self.views.remove(&key).is_some() {
            // a view list goes back to plain rows: a new model
            self.lists.remove(&key);
            if (global, prop) == ("Library", "games") {
                *self.shared.game_view.borrow_mut() = None;
            }
        }
        if let Some(List {
            kind: Kind::Games(old),
            ..
        }) = self.lists.get(&key)
            && same_rows(old, games)
        {
            // the same rows as the last push: no values are built, nothing is compared
            self.touched.insert(key);
            self.list_skips += 1;
            return;
        }
        if (global, prop) == ("Library", "games") {
            *self.shared.game_index.borrow_mut() = games
                .iter()
                .enumerate()
                .map(|(i, g)| (g.key.clone(), i as i32))
                .collect();
        }
        self.touched.insert(key.clone());
        match self.lists.get_mut(&key) {
            Some(l) => {
                let done = match &l.kind {
                    Kind::Games(old) => patch_games(&l.model, old, games),
                    _ => patch_values(&l.model, games.iter().map(ToValue::to_value).collect()),
                };
                l.kind = Kind::Games(games.to_vec());
                Self::count(&mut self.list_writes, &mut self.list_resets, l, done, false);
            }
            None => self.new_list(
                key,
                games.iter().map(ToValue::to_value).collect(),
                Kind::Games(games.to_vec()),
            ),
        }
    }

    /// A list of sections (shelves, groups) whose games can be patched. Sections are matched
    /// by `Section.id`; each keeps one games model for as long as it is listed (7.1).
    pub fn set_sections(&mut self, global: &str, prop: &str, sections: &[Section]) {
        let key = k(global, prop);
        // sections of view lists (the hub): kept per id, skipped by version
        if sections.iter().all(|s| s.games.view().is_some())
            && (!sections.is_empty() || self.views.contains_key(&key))
        {
            self.set_view_sections(key, sections);
            return;
        }
        if self.views.remove(&key).is_some() {
            self.lists.remove(&key);
        }
        if let Some(l) = self.lists.get_mut(&key)
            && let Kind::Sections(old) = &mut l.kind
            && old.len() == sections.len()
            && old
                .iter()
                .zip(sections)
                .all(|(o, s)| same_header(&o.header, s))
        {
            // the same sections with the same headers: only rows inside them can differ, and
            // each section is compared once (`bench_group_push`, 5000 games in 20 groups)
            let mut writes = 0;
            let mut resets = 0;
            for (o, s) in old.iter_mut().zip(sections) {
                let d = o.patch(s);
                writes += d.writes;
                resets += usize::from(d.reset);
            }
            self.touched.insert(key);
            if writes == 0 && resets == 0 {
                self.list_skips += 1;
                return;
            }
            l.counts.resets += resets;
            self.list_resets += resets;
            Self::count(
                &mut self.list_writes,
                &mut self.list_resets,
                l,
                Done {
                    writes,
                    reset: false,
                },
                true,
            );
            return;
        }
        self.touched.insert(key.clone());
        let Some(l) = self.lists.get_mut(&key) else {
            let secs: Vec<SectionModel> = sections.iter().map(SectionModel::new).collect();
            let vals = secs.iter().map(SectionModel::row).collect();
            self.new_list(key, vals, Kind::Sections(secs));
            return;
        };
        let old = match std::mem::replace(&mut l.kind, Kind::Plain) {
            Kind::Sections(o) => o,
            _ => Vec::new(),
        };
        let old_headers: Vec<Section> = old.iter().map(|o| o.header.clone()).collect();
        let had_rows = l.model.row_count() == old.len();
        // a section that stays keeps its games model and is patched inside it
        let mut by_id: HashMap<String, SectionModel> = HashMap::new();
        for o in old {
            by_id.entry(o.header.id.clone()).or_insert(o);
        }
        let mut inner = Done::default();
        let mut inner_resets = 0;
        let new: Vec<SectionModel> = sections
            .iter()
            .map(|s| match by_id.remove(&s.id) {
                Some(mut sm) => {
                    let d = sm.patch(s);
                    inner.writes += d.writes;
                    inner_resets += usize::from(d.reset);
                    sm
                }
                None => SectionModel::new(s),
            })
            .collect();
        let ok: Vec<&str> = old_headers.iter().map(|h| h.id.as_str()).collect();
        let nk: Vec<&str> = new.iter().map(|s| s.header.id.as_str()).collect();
        let keyed = if had_rows {
            patch_keyed(
                &l.model,
                &ok,
                &nk,
                &mut |o, n| old_headers[o] != new[n].header,
                &mut |n| new[n].row(),
            )
        } else {
            None
        };
        let done = keyed.unwrap_or_else(|| {
            // a section id listed twice: the rows are compared by index (models by pointer)
            patch_values(&l.model, new.iter().map(SectionModel::row).collect())
        });
        l.kind = Kind::Sections(new);
        Self::count(&mut self.list_writes, &mut self.list_resets, l, done, false);
        l.counts.resets += inner_resets;
        self.list_resets += inner_resets;
        Self::count(
            &mut self.list_writes,
            &mut self.list_resets,
            l,
            Done {
                writes: inner.writes,
                reset: false,
            },
            true,
        );
    }

    // ---- view lists (phase perf 8.3 (3), (4)) ----------------------------------------------

    /// A list of games from the API state: a view list goes out as a [`LazyRows`] and returns at
    /// once when its version is the one shown; plain rows take [`ApiHost::set_games`].
    pub fn set_game_list(&mut self, global: &str, prop: &str, games: &GameList) {
        match games.view() {
            Some(list) => self.set_view_games(k(global, prop), list),
            None => self.set_games(global, prop, games.as_vec()),
        }
    }

    fn set_view_games(&mut self, key: (String, String), list: &Arc<ViewList>) {
        self.touched.insert(key.clone());
        if let Some(View::Games(rows)) = self.views.get(&key) {
            match rows.begin(list.clone()) {
                Begin::Same => self.list_skips += 1,
                Begin::Reset => {
                    self.list_writes += 1;
                    self.list_resets += 1;
                }
                // the splices go out in steps (`apply_steps`)
                Begin::Steps => {}
            }
            return;
        }
        // a new model: the first view list, or plain rows before
        self.lists.remove(&key);
        let rows = Rc::new(LazyRows::new(list.clone(), self.src.clone()));
        if key.0 == "Library" && key.1 == "games" {
            *self.shared.game_view.borrow_mut() = Some(rows.clone());
            self.shared.game_index.borrow_mut().clear();
        }
        let v = View::Games(rows);
        let val = v.model();
        self.views.insert(key.clone(), v);
        self.push(&key, val);
    }

    fn set_view_sections(&mut self, key: (String, String), sections: &[Section]) {
        self.touched.insert(key.clone());
        let lists: Vec<&Arc<ViewList>> = sections
            .iter()
            .map(|s| s.games.view().expect("checked by the caller"))
            .collect();
        if let Some(View::Sections(sv)) = self.views.get(&key)
            && sv.secs.len() == sections.len()
            && sv
                .secs
                .iter()
                .zip(sections)
                .zip(&lists)
                .all(|((o, s), l)| same_header(&o.header, s) && o.rows.version() == Some(l.version))
        {
            // the same sections, headers and list versions: nothing is compared or written
            self.list_skips += 1;
            return;
        }
        let src = self.src.clone();
        let Some(View::Sections(sv)) = self.views.get_mut(&key) else {
            self.lists.remove(&key);
            let secs: Vec<SecView> = sections
                .iter()
                .zip(&lists)
                .map(|(s, l)| SecView {
                    header: header_of(s),
                    rows: Rc::new(LazyRows::new((*l).clone(), src.clone())),
                })
                .collect();
            let outer = Rc::new(VecModel::from(
                secs.iter().map(SecView::row).collect::<Vec<_>>(),
            ));
            let v = View::Sections(SectionsView {
                outer,
                secs,
                counts: ListCounts::default(),
            });
            let val = v.model();
            self.views.insert(key.clone(), v);
            self.push(&key, val);
            return;
        };
        let old = std::mem::take(&mut sv.secs);
        let old_headers: Vec<Section> = old.iter().map(|o| o.header.clone()).collect();
        let old_rows: Vec<Rc<LazyRows>> = old.iter().map(|o| o.rows.clone()).collect();
        let mut by_id: HashMap<String, SecView> = HashMap::new();
        for o in old {
            by_id.entry(o.header.id.clone()).or_insert(o);
        }
        let mut resets = 0;
        let new: Vec<SecView> = sections
            .iter()
            .zip(&lists)
            .map(|(s, l)| match by_id.remove(&s.id) {
                // the section stays: its games model goes to the new list (splices or a reset)
                Some(mut o) => {
                    if o.rows.begin((*l).clone()) == Begin::Reset {
                        resets += 1;
                    }
                    if !same_header(&o.header, s) {
                        o.header = header_of(s);
                    }
                    o
                }
                None => SecView {
                    header: header_of(s),
                    rows: Rc::new(LazyRows::new((*l).clone(), src.clone())),
                },
            })
            .collect();
        let ok: Vec<&str> = old_headers.iter().map(|h| h.id.as_str()).collect();
        let nk: Vec<&str> = new.iter().map(|s| s.header.id.as_str()).collect();
        let done = patch_keyed(
            &sv.outer,
            &ok,
            &nk,
            &mut |o, n| old_headers[o] != new[n].header || !Rc::ptr_eq(&old_rows[o], &new[n].rows),
            &mut |n| new[n].row(),
        )
        .unwrap_or_else(|| patch_values(&sv.outer, new.iter().map(SecView::row).collect()));
        sv.secs = new;
        sv.counts.writes += done.writes;
        if done.reset {
            sv.counts.resets += 1;
            self.list_resets += 1;
        }
        self.list_writes += done.writes;
        self.list_resets += resets;
    }

    /// Are splices of a view list waiting?
    pub fn view_pending(&self) -> bool {
        self.views
            .values()
            .any(|v| v.rows().iter().any(|r| r.pending()))
    }

    /// Apply waiting splices, whole ones, `Library.games` first, until `over()` says the step's
    /// time is used up (checked after each splice, so a step applies at least one). Then the
    /// selection indices follow the rows as shown. True when splices are still waiting.
    pub fn apply_steps(&mut self, over: &mut dyn FnMut() -> bool) -> bool {
        let mut keys: Vec<&(String, String)> = self.views.keys().collect();
        keys.sort_by_key(|k| (k.0 != "Library" || k.1 != "games", (*k).clone()));
        let rows: Vec<Rc<LazyRows>> = keys
            .into_iter()
            .flat_map(|k| self.views[k].rows())
            .filter(|r| r.pending())
            .collect();
        'all: for r in rows {
            while r.step() {
                if over() {
                    break 'all;
                }
            }
        }
        self.sync_selection();
        self.view_pending()
    }

    /// The hub's `Library.selected-index`. Pushed as given unless `Library.games` is a view list
    /// that holds the selected game: then where the model shows it (the same once its splices
    /// are applied; between two steps, where the rows are now).
    pub fn set_selection_index(&mut self, hub_index: i32) {
        self.sel_index = hub_index;
        self.push_selected_index();
    }

    /// The hub's `selected-section-index` and `selected-in-section` (1.3). Pushed as given unless
    /// `Library.groups` is made of view lists: then where the shown sections hold the selected
    /// game (the section named by `selected-section` when it holds it, else the first that does;
    /// -1 and -1 when none). Push `groups` and `selected-section` first: the three go out in one
    /// step (spec 3.3).
    pub fn set_section_selection(&mut self, section_index: i32, in_section: i32) {
        self.sel_section = (section_index, in_section);
        self.push_section_selection();
    }

    /// 1.21: `Library.rows` for these groups (none = an ungrouped list of `games_len` games), and the
    /// selected row that goes with them.
    pub fn set_rows(&mut self, lens: Vec<usize>, games_len: usize) {
        let rows: Vec<LibraryRow> = lco_core::ui_words::library_rows(&lens, games_len)
            .into_iter()
            .map(|r| LibraryRow {
                heading: r.heading,
                group: r.group,
                at: r.at,
            })
            .collect();
        self.row_lens = lens;
        self.set_list("Library", "rows", &rows);
        self.push_selected_row();
    }

    fn push_selected_row(&mut self) {
        let int = |h: &Self, p: &str| match h.values.get(&k("Library", p)) {
            Some(Value::Number(n)) => *n as i64,
            _ => -1,
        };
        let r = lco_core::ui_words::selected_row(
            &self.row_lens,
            int(self, "selected-index"),
            int(self, "selected-section-index"),
            int(self, "selected-in-section"),
        );
        self.set("Library", "selected-row", &r);
    }

    fn push_selected_index(&mut self) {
        let shown = match (&self.selected_key, self.views.get(&k("Library", "games"))) {
            (Some(key), Some(View::Games(rows))) => rows.position_of_key(key).map(|i| i as i32),
            _ => None,
        };
        let v = shown.unwrap_or(self.sel_index);
        self.set("Library", "selected-index", &v);
        self.push_selected_row();
    }

    fn push_section_selection(&mut self) {
        let (si, ii) = if matches!(
            self.views.get(&k("Library", "groups")),
            Some(View::Sections(_))
        ) {
            self.section_position(self.selected_key.as_deref())
        } else {
            self.sel_section
        };
        self.set("Library", "selected-section-index", &si);
        self.set("Library", "selected-in-section", &ii);
        self.push_selected_row();
    }

    /// After a step: the indices follow the rows as shown.
    pub fn sync_selection(&mut self) {
        self.push_selected_index();
        self.push_section_selection();
    }

    /// `(section, index)` of the game `key` in the shown view sections of `Library.groups`,
    /// `(-1, -1)` when none holds it.
    fn section_position(&self, key: Option<&str>) -> (i32, i32) {
        let Some(key) = key else {
            return (-1, -1);
        };
        let Some(View::Sections(sv)) = self.views.get(&k("Library", "groups")) else {
            return (-1, -1);
        };
        let want = match self.values.get(&k("Library", "selected-section")) {
            Some(Value::String(s)) => s.to_string(),
            _ => String::new(),
        };
        let found: Vec<(usize, usize, bool)> = sv
            .secs
            .iter()
            .enumerate()
            .filter_map(|(si, s)| {
                s.rows
                    .position_of_key(key)
                    .map(|ii| (si, ii, s.header.id == want))
            })
            .collect();
        found
            .iter()
            .find(|f| f.2)
            .or(found.first())
            .map_or((-1, -1), |&(si, ii, _)| (si as i32, ii as i32))
    }

    /// The game id a view list's model shows at `i` now (`None`: not a view list, or past its end).
    pub fn view_id_at(&self, global: &str, prop: &str, i: usize) -> Option<i64> {
        match self.views.get(&k(global, prop))? {
            View::Games(r) => r.id_at(i),
            View::Sections(_) => None,
        }
    }

    /// The key of the game a view list's model shows at `i` now (`None`: not a view list, or
    /// past its end). `Nav.remember` reads its index against these rows (pperf after the install).
    pub fn view_key_at(&self, global: &str, prop: &str, i: usize) -> Option<String> {
        match self.views.get(&k(global, prop))? {
            View::Games(r) => r.key_at(i),
            View::Sections(_) => None,
        }
    }

    /// Forget the value pushed last for a property, so the next `set` sends it even when it is
    /// the same: for a two-way property the theme may have written since (`Library.selected-index`
    /// after a page opened, `Hub::follow_ring`). For a plain list it forgets the rows it was last pushed from: the next
    /// `set_list` compares with the rows the model holds now (Live edits `Channels.sub` rows in place, E3-4c).
    pub fn forget(&mut self, global: &str, prop: &str) {
        let key = k(global, prop);
        self.values.remove(&key);
        self.sources.remove(&key);
    }

    /// The lazy models of a view list entry: the one of a games list, one per section (tests).
    #[cfg(any(test, feature = "test-support"))]
    pub fn view_models(&self, global: &str, prop: &str) -> Vec<Rc<LazyRows>> {
        self.views
            .get(&k(global, prop))
            .map(View::rows)
            .unwrap_or_default()
    }

    /// A cover arrived or went for game `id`: notify its rows in every view list (the row is read
    /// again with the cover the store holds now). Rows notified.
    pub fn patch_view_id(&mut self, id: i64) -> usize {
        self.views
            .values()
            .flat_map(|v| v.rows())
            .filter(|r| r.patch(id))
            .count()
    }

    fn new_list(&mut self, key: (String, String), vals: Vec<Value>, kind: Kind) {
        let model = Rc::new(VecModel::from(vals));
        let v = Value::Model(ModelRc::from(model.clone()));
        self.lists.insert(
            key.clone(),
            List {
                model,
                kind,
                counts: ListCounts::default(),
            },
        );
        self.push(&key, v);
    }

    /// Add one patch to the counters of the host and of the list.
    fn count(writes: &mut usize, resets: &mut usize, l: &mut List, done: Done, inner: bool) {
        *writes += done.writes;
        if inner {
            l.counts.inner_writes += done.writes;
        } else {
            l.counts.writes += done.writes;
        }
        if done.reset {
            *resets += 1;
            l.counts.resets += 1;
        }
    }

    /// Number of owners of a list's model (host, theme instances). Tests use it to see that
    /// swapped-out instances do not pile up.
    #[cfg(any(test, feature = "test-support"))]
    pub fn list_model_refs(&self, global: &str, prop: &str) -> Option<usize> {
        let key = (global.to_string(), prop.to_string());
        match self.views.get(&key) {
            Some(View::Games(r)) => Some(Rc::strong_count(r)),
            Some(View::Sections(sv)) => Some(Rc::strong_count(&sv.outer)),
            None => self.lists.get(&key).map(|l| Rc::strong_count(&l.model)),
        }
    }

    /// Game and section list pushes skipped because the rows were the same as before.
    #[cfg(any(test, feature = "test-support"))]
    pub fn list_skips(&self) -> usize {
        self.list_skips
    }

    /// Plain and keyed list pushes skipped because their rows were the ones pushed last.
    #[cfg(any(test, feature = "test-support"))]
    pub fn source_skips(&self) -> usize {
        self.source_skips
    }

    /// The rows `key` was last pushed from are `items` (the same type, equal rows).
    fn same_source<T: PartialEq + 'static>(&self, key: &(String, String), items: &[T]) -> bool {
        self.sources
            .get(key)
            .and_then(|b| b.downcast_ref::<Vec<T>>())
            .is_some_and(|old| old.as_slice() == items)
    }

    /// Model writes done by list pushes so far (see the field).
    #[cfg(any(test, feature = "test-support"))]
    pub fn list_writes(&self) -> usize {
        self.list_writes
    }

    /// Model resets (`set_vec` on a model that had rows and gets rows) done by pushes so far.
    #[cfg(any(test, feature = "test-support"))]
    pub fn list_resets(&self) -> usize {
        self.list_resets
    }

    /// The write counts of every list that wrote rows, by `(global, property)` (diagnostics).
    #[cfg(any(test, feature = "test-support"))]
    pub fn all_list_counts(&self) -> Vec<((String, String), ListCounts)> {
        let mut v: Vec<_> = self
            .lists
            .iter()
            .map(|(k, l)| (k.clone(), l.counts))
            .chain(self.views.iter().map(|(k, v)| (k.clone(), v.counts())))
            .filter(|(_, c)| *c != ListCounts::default())
            .collect();
        v.sort();
        v
    }

    /// The write counts of one list, `None` when it was never pushed.
    #[cfg(any(test, feature = "e2e"))]
    pub fn list_counts(&self, global: &str, prop: &str) -> Option<ListCounts> {
        let key = k(global, prop);
        match self.views.get(&key) {
            Some(v) => Some(v.counts()),
            None => self.lists.get(&key).map(|l| l.counts),
        }
    }

    /// Read a property back from the attached theme (for in-out properties such as `Nav.zone`).
    pub fn get(&self, global: &str, prop: &str) -> Option<Value> {
        self.sink.as_ref()?.get_property(global, prop)
    }

    /// `Nav.zone` as reported by the theme.
    pub fn zone(&self) -> String {
        match self.get("Nav", "zone") {
            Some(Value::String(s)) => s.to_string(),
            _ => String::new(),
        }
    }

    /// Every `(global, property)` set at least once (the coverage test uses this).
    #[cfg(any(test, feature = "test-support"))]
    pub fn touched(&self) -> &BTreeSet<(String, String)> {
        &self.touched
    }

    /// The last value pushed for a property (tests and diagnostics).
    #[cfg(any(test, feature = "test-support"))]
    pub fn last_value(&self, global: &str, prop: &str) -> Option<Value> {
        let key = k(global, prop);
        if let Some(v) = self.views.get(&key) {
            return Some(v.model());
        }
        match self.lists.get(&key) {
            Some(l) => Some(Value::Model(ModelRc::from(l.model.clone()))),
            None => self.values.get(&key).cloned(),
        }
    }

    // ---- late updates (K6) -------------------------------------------------------------

    /// Start a fetch generation for one kind of data of a game; the fetcher passes it back with
    /// its result. Generations are counted per (game, kind): a newer row does not make an older
    /// detail stale. Two fetches of the SAME kind do not both land: the one that started last
    /// wins, whatever order they finish in, and the older one is dropped as stale. (The hub
    /// takes the generation when it applies a result and builds the row from its current state,
    /// so two sources never overwrite each other with an old snapshot.)
    pub fn next_generation(&mut self, key: &str, kind: Data) -> u64 {
        let g = self.gens.entry((key.to_string(), kind)).or_insert(0);
        *g += 1;
        *g
    }

    /// Update the rows of one game everywhere it is listed. Dropped when `generation` is older
    /// than the current one for that key.
    pub fn patch_game(&mut self, game: &Game, generation: u64) -> Patch {
        let gk = (game.key.clone(), Data::Row);
        if generation < self.gens.get(&gk).copied().unwrap_or(0) {
            return Patch::Stale;
        }
        self.gens.insert(gk, generation);
        let mut n = 0;
        for l in self.lists.values_mut() {
            match &mut l.kind {
                Kind::Plain | Kind::Keyed(_) => {}
                Kind::Games(games) => {
                    for (i, row) in games.iter_mut().enumerate() {
                        if row.key == game.key {
                            *row = game.clone();
                            l.model.set_row_data(i, game.to_value());
                            l.counts.writes += 1;
                            n += 1;
                        }
                    }
                }
                Kind::Sections(secs) => {
                    // the rows inside the sections' own models; the outer list is not written
                    for s in secs.iter_mut() {
                        for (i, row) in s.games.iter_mut().enumerate() {
                            if row.key == game.key {
                                *row = game.clone();
                                s.model.set_row_data(i, game.to_value());
                                l.counts.inner_writes += 1;
                                n += 1;
                            }
                        }
                    }
                }
            }
        }
        // view lists read the row again (the hub put the patched row in the row source)
        for v in self.views.values() {
            for r in v.rows() {
                if let Some(i) = r.position_of_key(&game.key)
                    && r.patch_at(i)
                {
                    n += 1;
                }
            }
        }
        // the detail struct carries its own copy of the game row
        if self.selected_key.as_deref() == Some(game.key.as_str())
            && let Some(Value::Struct(mut st)) = self.values.get(&k("Library", "selected")).cloned()
        {
            st.set_field("game".into(), game.to_value());
            let v = Value::Struct(st);
            let key = k("Library", "selected");
            self.values.insert(key.clone(), v.clone());
            // the held detail follows the struct: its game row is the patched one, so a later put of a detail
            // that differs only in what the patch did not touch is compared against what the sink really has
            if let Some(s) = self
                .sources
                .get_mut(&key)
                .and_then(|b| b.downcast_mut::<SelState>())
                && let Some(d) = s.detail.as_mut()
            {
                d.game = game.clone();
            }
            self.push(&key, v);
            n += 1;
        }
        if n == 0 {
            Patch::NotShown
        } else {
            Patch::Applied(n)
        }
    }

    /// Set the selected game's detail (`Library.selected`) and remember whose it is.
    pub fn set_selected(&mut self, detail: &GameDetail, has_selected: bool) {
        self.selected_key = if has_selected {
            Some(detail.game.key.clone())
        } else {
            None
        };
        self.put_detail(detail);
        self.set("Library", "has-selected", &has_selected);
    }

    /// A late detail (fields, media, description) for a game. Dropped when it is not the selected
    /// game any more or its generation is old.
    pub fn patch_detail(&mut self, detail: &GameDetail, generation: u64) -> Patch {
        if self.selected_key.as_deref() != Some(detail.game.key.as_str()) {
            return Patch::NotShown;
        }
        let gk = (detail.game.key.clone(), Data::Detail);
        if generation < self.gens.get(&gk).copied().unwrap_or(0) {
            return Patch::Stale;
        }
        self.gens.insert(gk, generation);
        self.put_detail(detail);
        Patch::Applied(1)
    }

    /// The key of the game the details belong to.
    #[cfg(any(test, feature = "test-support"))]
    pub fn selected_key(&self) -> Option<&str> {
        self.selected_key.as_deref()
    }

    /// Row keys currently listed in a game list property.
    #[cfg(any(test, feature = "test-support"))]
    pub fn listed_keys(&self, global: &str, prop: &str) -> Vec<String> {
        if let Some(View::Games(r)) = self.views.get(&k(global, prop)) {
            return (0..r.row_count())
                .filter_map(|i| r.row_at(i).map(|row| row.key))
                .collect();
        }
        match self.lists.get(&k(global, prop)).map(|l| &l.kind) {
            Some(Kind::Games(g)) => g.iter().map(|g| g.key.clone()).collect(),
            _ => Vec::new(),
        }
    }
}

/// The logo places the settings keep (the file the NXE host keeps them in): of all games, and of the games with a place of
/// their own by game key.
#[derive(Clone, Debug)]
pub struct LogoStore {
    /// the place of all games
    pub all: lco_core::logo_places::LogoBox,
    /// the places of games, by game key
    pub own: BTreeMap<String, lco_core::logo_places::LogoBox>,
}

impl Default for LogoStore {
    fn default() -> Self {
        LogoStore {
            all: lco_core::logo_places::LogoBox {
                pin: 1,
                x: 0.5,
                y: 0.5,
                ax: 0.5,
                ay: 0.5,
                size: 1.0,
            },
            own: BTreeMap::new(),
        }
    }
}

/// `LogoPlaces.place-of`: the own place of the game with this key, else the one of all games; "" = the one of all games.
fn place_value(m: &LogoStore, key: &str) -> super::mirror::LogoPlace {
    let mine = if key.is_empty() {
        None
    } else {
        m.own.get(key).copied()
    };
    let p = mine.unwrap_or(m.all);
    super::mirror::LogoPlace {
        x: p.x as f32,
        y: p.y as f32,
        size: p.size as f32,
        set: p.pin == 0,
        own: mine.is_some(),
        pin: p.pin as i32,
        ax: p.ax as f32,
        ay: p.ay as f32,
    }
}

fn str_arg(a: &[Value], i: usize) -> String {
    match a.get(i) {
        Some(Value::String(s)) => s.to_string(),
        _ => String::new(),
    }
}

/// A sink that records what was set, for tests that need no interpreter.
#[cfg(any(test, feature = "test-support"))]
#[derive(Default)]
pub struct RecordingSink {
    /// every set, in order
    pub sets: RefCell<Vec<((String, String), Value)>>,
    /// installed callbacks
    pub callbacks: RefCell<HashMap<(String, String), Callback>>,
}

#[cfg(any(test, feature = "test-support"))]
impl RecordingSink {
    /// Invoke an installed callback as a theme would.
    pub fn call(&self, global: &str, name: &str, args: &[Value]) -> Option<Value> {
        self.callbacks
            .borrow()
            .get(&k(global, name))
            .map(|f| f(args))
    }
    /// How many property sets happened.
    pub fn set_count(&self) -> usize {
        self.sets.borrow().len()
    }
}

#[cfg(any(test, feature = "test-support"))]
impl Sink for RecordingSink {
    fn set_property(&self, g: &str, p: &str, v: Value) -> Result<(), String> {
        self.sets.borrow_mut().push((k(g, p), v));
        Ok(())
    }
    fn get_property(&self, g: &str, p: &str) -> Option<Value> {
        self.sets
            .borrow()
            .iter()
            .rev()
            .find(|(key, _)| *key == k(g, p))
            .map(|(_, v)| v.clone())
    }
    fn set_callback(&self, g: &str, n: &str, f: Callback) -> Result<(), String> {
        self.callbacks.borrow_mut().insert(k(g, n), f);
        Ok(())
    }
}

#[cfg(test)]
#[path = "host_tests.rs"]
mod tests;
