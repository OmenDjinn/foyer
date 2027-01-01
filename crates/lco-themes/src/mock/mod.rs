//! The mock data driver: fills every contract global with plausible data so an author can see
//! every screen without Lutris, and so the validator can instantiate a theme.
//!
//! It plays the role of the app: `wire()` is called on every new theme instance (globals are
//! per instance), the state it keeps (route, layer, selection) lives here and not in the theme,
//! so a theme swap or reload restores it by simply wiring again.
//!
//! Phase 4 (spec 10.3): the cases of the golden states and r22-CC-8, the API 1.2 data (presets,
//! organizer pages, the rule editor, the Properties form with pairs, badges, empty states), a
//! state's route, params, layer, focus and flags ([`MockApp::set_page`], [`MockApp::set_focus`],
//! [`MockApp::set_flags`]) and its script of keys and pointer events ([`MockApp::inject`]).

use crate::schema::{ApiSchema, IntoValue};
use crate::vocab;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{
    Color, ComponentHandle, Image, LogicalPosition, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer,
    VecModel,
};
use slint_interpreter::{ComponentInstance, Value};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

mod backups;
mod callbacks;
mod captures;
mod data;
mod downloads;
mod forms;
mod frames;
mod friends;
mod mods;
mod nexus;
mod populate;
mod rig;
mod shaders;
#[cfg(test)]
mod tests;
mod updates;

pub use callbacks::{ScriptStep, parse_script};
pub use forms::ConfirmQuestion;
pub use rig::{Found, MockRig};

/// The cases of spec 9.2 (the conformance test runs a theme through all of them), and the phase 4
/// cases of spec 10.3 (the golden states and r22-CC-8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MockCase {
    Normal,
    /// no game matches: a filter is on (the mock always has one chip), so the empty reason is
    /// `filtered-out` with the Clear filters action
    Empty,
    One,
    Many(usize),
    LongNames,
    Rtl,
    NoArt,
    Running,
    /// three hidden games (4, 9, 14); the Hidden view lists them
    Hidden,
    NoTrailer,
    Unknown,
    /// the library read has not finished: no games yet, `Library.loading`, counts not computed
    Loading,
    /// every error text a screen can show is set (theme, extension, entry, rule, row, pair)
    ErrorText,
    /// an operation runs: `Themes.busy`, a "Saving..." toast, counts still computing
    Busy,
    /// `Motion.scale` 0 and `Motion.reduced` (every golden render also sets it, see [`MockFlags`])
    ReducedMotion,
    /// `Lco.dev-mode` and `Themes.dev-mode` as given (the app starts with false)
    DevMode(bool),
    /// the first game carries 12 badges, one with a key no theme knows
    Badges12,
    /// this many categories in `Library.collections`, the tab strip and the add-to-category picker
    Categories(usize),
    /// 40 tabs: All, Favourites, Recent and 37 categories
    Tabs40,
    /// every editor is dirty: the Properties form (dirty, inherited, error rows, pairs), the
    /// rule editor and the presets ("Modified")
    FormDirty,
    /// the app's confirmation window is open (`lco-theme dev` opens the real `ConfirmScreen`)
    ConfirmOpen,
    /// the rule editor holds a node whose field is gone and a node with a warning
    RuleMissing,
    /// three hidden games, one of them with unknown facts (D64): the Hidden view says "Status unknown"
    StaleGame,
    /// the first game's runner has no glyph (an open runner id the theme does not know)
    RunnerUnknown,
    /// the process list says Lutris runs: the Properties footer carries the notice (D55)
    LutrisOpen,
    /// the Lutris helper is missing (6.2 "Empty and error states"): Properties shows the Launch
    /// info block, one info row with the cause and the Organize page; the footer says where the
    /// helper belongs
    NoHelper,
    /// the app's confirmation window asks to save an overwritten change again (6.2, kind
    /// `overwritten-resave`): "Your change was overwritten, saved again?", Save again and Not now
    OverwrittenPrompt,
    /// the dialog's body is four paragraphs long (a theme's dialog scrolls or clips it)
    LongConfirm,
    /// the dialog is a progress dialog (`kind` "progress", `progress` 0.4) that still has two
    /// buttons: "Hide" and "Cancel" (B answers Cancel)
    ProgressDialog,
    /// the dialog asks which way to start the game (1.59): two choices short enough for tiles, a box to tick
    StartDialog,
    /// the same with eight choices of long words, some with a note, and the box ticked: a list
    StartDialogLong,
    /// the launch splash after the game failed to start: `failed`, a `message`, no `can-cancel`
    SplashFailed,
    /// the Properties form with the pages of the launch options of the NXE host (1.7 "dlss" for a
    /// Wine game, "env" for every game, both before "organize")
    LaunchPages,
    /// the launch splash after the soft timeout: `slow` with 45 seconds elapsed
    SplashSlow,
}

/// Every case with a plain name and its command-line name (`lco-theme dev --mock <name>`).
/// `Many`, `Categories` and `DevMode` take a value after a colon.
const CASE_NAMES: &[(&str, MockCase)] = &[
    ("normal", MockCase::Normal),
    ("empty", MockCase::Empty),
    ("one", MockCase::One),
    ("long-names", MockCase::LongNames),
    ("rtl", MockCase::Rtl),
    ("no-art", MockCase::NoArt),
    ("running", MockCase::Running),
    ("hidden", MockCase::Hidden),
    ("no-trailer", MockCase::NoTrailer),
    ("unknown", MockCase::Unknown),
    ("loading", MockCase::Loading),
    ("error-text", MockCase::ErrorText),
    ("busy", MockCase::Busy),
    ("reduced-motion", MockCase::ReducedMotion),
    ("badges12", MockCase::Badges12),
    ("tabs40", MockCase::Tabs40),
    ("form-dirty", MockCase::FormDirty),
    ("confirm-open", MockCase::ConfirmOpen),
    ("rule-missing", MockCase::RuleMissing),
    ("stale-game", MockCase::StaleGame),
    ("runner-unknown", MockCase::RunnerUnknown),
    ("lutris-open", MockCase::LutrisOpen),
    ("no-helper", MockCase::NoHelper),
    ("overwritten-prompt", MockCase::OverwrittenPrompt),
    ("launch-pages", MockCase::LaunchPages),
    ("long-confirm", MockCase::LongConfirm),
    ("progress-dialog", MockCase::ProgressDialog),
    ("start-dialog", MockCase::StartDialog),
    ("start-dialog-long", MockCase::StartDialogLong),
    ("splash-failed", MockCase::SplashFailed),
    ("splash-slow", MockCase::SplashSlow),
];

impl MockCase {
    /// The cases `lco-theme check`, `pack`, `install` and the conformance driver run (spec 9.2):
    /// the phase 3 cases, the five of r22-CC-8 (loading, error texts, busy, reduced motion, dev
    /// mode off) and the worst-case data of spec 7.3 (12 badges, 500 categories, 40 tabs) and of
    /// the editors (dirty rows and pairs, a missing rule node). The golden-only cases that change
    /// one string or nothing the validator reads are in [`MockCase::every`].
    pub fn all() -> Vec<MockCase> {
        use MockCase::*;
        vec![
            Normal,
            Empty,
            One,
            Many(5000),
            LongNames,
            Rtl,
            NoArt,
            Running,
            Hidden,
            NoTrailer,
            Unknown,
            Loading,
            ErrorText,
            Busy,
            ReducedMotion,
            DevMode(false),
            Badges12,
            Categories(500),
            Tabs40,
            FormDirty,
            RuleMissing,
        ]
    }

    /// Every case: [`MockCase::all`] and the cases only golden states use (the confirmation
    /// window open, a stale hidden game, a runner with no glyph, Lutris running, the helper
    /// missing, the overwritten-change question).
    pub fn every() -> Vec<MockCase> {
        let mut v = Self::all();
        v.extend([
            MockCase::ConfirmOpen,
            MockCase::StaleGame,
            MockCase::RunnerUnknown,
            MockCase::LutrisOpen,
            MockCase::NoHelper,
            MockCase::OverwrittenPrompt,
            MockCase::LaunchPages,
            MockCase::LongConfirm,
            MockCase::ProgressDialog,
            MockCase::StartDialog,
            MockCase::StartDialogLong,
            MockCase::SplashFailed,
            MockCase::SplashSlow,
        ]);
        v
    }

    /// The cases with hidden games (4, 9 and 14): the hide toast and its Undo row name one of
    /// them, so a flag that shows the toast needs one of these cases.
    pub fn has_hidden(&self) -> bool {
        matches!(self, MockCase::Hidden | MockCase::StaleGame)
    }

    /// Read a case name: `normal`, `tabs40`, `many:N` (or a bare number, the old `--mock N`),
    /// `categories:N`, `dev-mode:false`, ... (see [`MockCase::name`]).
    pub fn parse(s: &str) -> Result<MockCase, String> {
        let s = s.trim();
        if let Ok(n) = s.parse::<usize>() {
            return Ok(MockCase::Many(n));
        }
        if let Some((_, c)) = CASE_NAMES.iter().find(|(n, _)| *n == s) {
            return Ok(*c);
        }
        let num = |v: &str| {
            v.parse::<usize>()
                .map_err(|_| format!("mock case '{s}': '{v}' is not a whole number"))
        };
        match s.split_once(':') {
            Some(("many", v)) => Ok(MockCase::Many(num(v)?)),
            Some(("categories", v)) => Ok(MockCase::Categories(num(v)?)),
            Some(("dev-mode", "true")) => Ok(MockCase::DevMode(true)),
            Some(("dev-mode", "false")) => Ok(MockCase::DevMode(false)),
            _ => Err(format!(
                "unknown mock case '{s}' (known: {}, many:N, categories:N, dev-mode:true|false)",
                CASE_NAMES
                    .iter()
                    .map(|(n, _)| *n)
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        }
    }

    /// The command-line name; `MockCase::parse(&c.name()) == Ok(c)`.
    pub fn name(&self) -> String {
        match self {
            MockCase::Many(n) => format!("many:{n}"),
            MockCase::Categories(n) => format!("categories:{n}"),
            MockCase::DevMode(b) => format!("dev-mode:{b}"),
            c => CASE_NAMES
                .iter()
                .find(|(_, x)| x == c)
                .map(|(n, _)| n.to_string())
                .unwrap_or_default(),
        }
    }
}

/// Small switches a golden state adds to its case (spec 10.3): each changes one thing on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MockFlags {
    /// `Motion.scale` 0 and `Motion.reduced`: a golden is never decided by an animation
    pub reduced_motion: bool,
    /// the negative control of the default regions: one hint label changes ("Unhide" becomes
    /// "Hide", else the first hint's label), the first tab's name and the dialog's second button
    pub hint_label: bool,
    /// an undo is pending: the context menu ends with an Undo row (6.0 rule 5, 6.1)
    pub undo: bool,
    /// no toast: the mock's one toast would sit on every golden (`lco-theme dev --snapshot`
    /// sets it unless the state asks for `toast`)
    pub no_toast: bool,
    /// the negative control of a glyph region: `Lco.icon("runner-...")` gives no image, the
    /// runner and its chip text stay (spec 10.3: a chip cannot stand in for a glyph)
    pub no_glyph: bool,
    /// the negative control of a chip region: every game's `runner-label` is empty, the runner
    /// id (and so its glyph) and the focus stay
    pub no_runner_label: bool,
    /// the negative control of `text-entry-long`: `TextEntry.before-cursor` stays empty
    pub no_before_cursor: bool,
    /// the hide toast of 6.6 ("<name> hidden. Find it in Main menu > Hidden games", action Undo)
    /// instead of the mock's toast, shown even where a golden drops the toast
    pub hide_toast: bool,
    /// `Motion.idle` (API 1.4): the host's idle flag is on (`lco-theme dev --flag idle`)
    pub idle: bool,
    /// `Lco.overlay` (API 1.9): the theme is drawn by the in-game overlay process
    /// (`lco-theme dev --flag overlay`)
    pub overlay: bool,
}

impl MockFlags {
    pub const NAMES: &'static [&'static str] = &[
        "reduced-motion",
        "hint-label",
        "undo",
        "no-toast",
        "no-glyph",
        "no-runner-label",
        "no-before-cursor",
        "hide-toast",
        "toast",
        "idle",
        "overlay",
    ];

    /// Add one flag by name.
    pub fn set(&mut self, name: &str) -> Result<(), String> {
        match name.trim() {
            "reduced-motion" => self.reduced_motion = true,
            "hint-label" => self.hint_label = true,
            "undo" => self.undo = true,
            "no-toast" => self.no_toast = true,
            "no-glyph" => self.no_glyph = true,
            "no-runner-label" => self.no_runner_label = true,
            "no-before-cursor" => self.no_before_cursor = true,
            "hide-toast" => self.hide_toast = true,
            "idle" => self.idle = true,
            "overlay" => self.overlay = true,
            // the opposite: keep the toast where a golden run would drop it
            "toast" => self.no_toast = false,
            o => {
                return Err(format!(
                    "unknown mock flag '{o}' (known: {})",
                    Self::NAMES.join(", ")
                ));
            }
        }
        Ok(())
    }

    /// Refuse flags whose data `case` does not have: the hide toast names a hidden game, so it
    /// needs a case with hidden games (a toast about a game that is still in the Library would
    /// contradict the Hidden view and the menu's "Hidden games (0)").
    pub fn fit(&self, case: MockCase) -> Result<(), String> {
        if self.hide_toast && !case.has_hidden() {
            return Err(format!(
                "flag hide-toast needs a case with hidden games (hidden, stale-game), not '{}'",
                case.name()
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct MockState {
    pub route: String,
    pub route_params: String,
    pub stack: Vec<(String, String)>,
    pub layer: String,
    /// `Nav.layer-params`: the open layer's owner or target (`create:category`, `form:args`, ...)
    pub layer_params: String,
    /// index in the current view's list (all games, or the hidden ones on route `hidden`)
    pub selected: usize,
    /// the active tab of the Library strip (`Library.select-tab`, `select-tab-id`)
    pub active_tab: usize,
    /// `Picker.selected` and `Manage.selected` as presented (a golden state's `focus`)
    pub picker_selected: usize,
    pub manage_selected: usize,
    /// the Properties form's page (`Forms.set-page`, `set-page-id`)
    pub form_page: usize,
    /// every callback a theme made, as `Global.callback(args)`, and every injected script step
    /// (`key Down`, `text abc`, `pointer click 10,20`); tests read and clear it
    pub log: Vec<String>,
    pub toggled_favourites: Vec<String>,
    /// `toggled_favourites.len()`, kept in the copy `dynamic` takes
    pub toggled_favourites_len: usize,
    /// `Dialog.spec.default-index` the mock presents (a dialog conformance case sets 1)
    pub dialog_default: i32,
    /// the dialog's buttons in the order of the NXE host (`[Stop, Cancel]`, `danger-index` 0,
    /// `cancel-index` 1) instead of the console's (`[Cancel, Stop]`, 1 and 0)
    pub dialog_stop_first: bool,
    /// the box of the dialog as the theme left it (`Dialog.tick`); `None`: as the case has it
    pub dialog_ticked: Option<bool>,
    /// the target the theme opened the context menu for (`Nav.open-layer("context-menu", <id>)`):
    /// a game key, a collection id, "" (the Undo menu of 6.0) or another 1.2 target; `None` when
    /// the layer was set by the page (`set_page`): the selected game's menu
    pub menu_target: Option<String>,
}

pub struct MockApp {
    schema: Rc<ApiSchema>,
    case: MockCase,
    games: Rc<VecModel<Value>>,
    /// the Hidden view's list (route `hidden`): the hidden games, in library order
    hidden_games: Rc<VecModel<Value>>,
    hidden_idx: Vec<usize>,
    names: Vec<String>,
    /// the tab strip and the collection list, built once and shared by every instance
    tabs: Rc<VecModel<Value>>,
    collections: Rc<VecModel<Value>>,
    tab_ids: Vec<String>,
    state: RefCell<MockState>,
    flags: Cell<MockFlags>,
    /// `Lco.screen-w` and `screen-h`: the window size the app reports (`set_screen`)
    screen: Cell<(u32, u32)>,
    /// the theme's `design.aspects` (`Params.aspect`, API 1.4; `set_aspects`)
    aspects: RefCell<Vec<String>>,
    /// what the wired instance was last given, by part (`games`, `form`, `rules`, ...): a part
    /// is pushed again only when its key changes. Setting a model again makes the theme rebuild
    /// every row (5000 games), and the validator refreshes about 50 times per case.
    pushed: RefCell<std::collections::HashMap<&'static str, String>>,
    current: RefCell<Option<slint::Weak<ComponentInstance>>>,
    pub wires: std::cell::Cell<u32>,
    errors: RefCell<Vec<String>>,
    touched: RefCell<std::collections::BTreeSet<String>>,
    /// Folders `Lco.asset` / `Lco.icon` read, in order (see [`MockApp::set_art_dirs`])
    art_dirs: RefCell<Vec<PathBuf>>,
}

fn px(seed: u32, w: u32, h: u32) -> Image {
    let mut b = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    let bytes = b.make_mut_bytes();
    for (i, p) in bytes.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = (i as u32 % w) * 255 / w;
        let y = (i as u32 / w) * 255 / h;
        p.copy_from_slice(&[
            (x as u8).wrapping_add((seed as u8).wrapping_mul(40)),
            y as u8,
            (seed.wrapping_mul(53)) as u8,
            255,
        ]);
    }
    Image::from_rgba8(b)
}

fn s(v: &str) -> Value {
    Value::String(v.into())
}

fn n(v: f64) -> Value {
    Value::Number(v)
}

fn b(v: bool) -> Value {
    Value::Bool(v)
}

/// A collection row before it becomes a `Collection` (tabs and the categories page).
struct Coll {
    id: String,
    name: String,
    kind: &'static str,
    count: i32,
    builtin: bool,
    smart: bool,
    summary: &'static str,
    token: &'static str,
    /// on the tab strip (D17, D80); an unpinned one is listed on the Categories page only
    pinned: bool,
}

/// The statuses of the organizer page and of the game menu's Status submenu (6.1, 6.9).
const STATUSES: [(&str, &str); 4] = [
    ("s1", "Playing"),
    ("s2", "Finished"),
    ("s3", "Completed 100%"),
    ("s4", "Abandoned"),
];

/// The list a route shows (6.5, 6.6): its id, title and `Library.view-kind`, and the library
/// indexes of its games (`None`: every game, in library order).
struct View {
    id: String,
    title: String,
    kind: &'static str,
    idx: Option<Vec<usize>>,
}

impl View {
    fn len(&self, all: usize) -> usize {
        self.idx.as_ref().map_or(all, Vec::len)
    }
}

/// A 150-character Proton launch line for the long text entry (spec 10.3 `text-entry-long`: 150
/// characters, the cursor 3 from the end, at 147).
const LONG_ARGS: &str = "PROTON_ENABLE_NVAPI=1 DXVK_ASYNC=1 PROTON_HIDE_NVIDIA_GPU=0 VKD3D_CONFIG=dxr11 mangohud gamemoderun %command% -skipintro -windowed -nolauncher -fps120";

impl MockApp {
    pub fn new(schema: Rc<ApiSchema>, case: MockCase) -> Rc<MockApp> {
        let count = match case {
            MockCase::Empty | MockCase::Loading => 0,
            MockCase::One => 1,
            MockCase::Many(k) => k,
            _ => 42,
        };
        let names: Vec<String> = (0..count)
            .map(|i| match case {
                // every second name is one spaceless run of Thai: no space to wrap at, and a
                // width rule that looks for "a long word" does not see it
                MockCase::LongNames if i % 2 == 1 => format!("เกมที่มีชื่อยาวมากๆไม่มีช่องว่างเลยสักนิดเดียวแต่ยาวมากจริงๆนะครับ{i}เกมที่มีชื่อยาวมากๆไม่มีช่องว่างเลย"),
                MockCase::LongNames => format!("An Extraordinarily Long Game Title Number {i} That Keeps Going And Going Past Any Reasonable Tile Width: The Subtitle Edition"),
                MockCase::Rtl => format!("لعبة رقم {i} \u{202B}משחק מספר {i}\u{202C}"),
                _ => format!("Mock Game {i:02}"),
            })
            .collect();
        let hidden_idx: Vec<usize> = (0..count)
            .filter(|i| Self::is_hidden_in(case, *i))
            .collect();
        let mut app = MockApp {
            schema,
            case,
            games: Rc::new(VecModel::default()),
            hidden_games: Rc::new(VecModel::default()),
            hidden_idx,
            names,
            tabs: Rc::new(VecModel::default()),
            collections: Rc::new(VecModel::default()),
            tab_ids: vec![],
            state: RefCell::new(MockState {
                route: "home".into(),
                route_params: String::new(),
                stack: vec![("home".into(), String::new())],
                layer: "none".into(),
                layer_params: String::new(),
                selected: 0,
                active_tab: 0,
                picker_selected: 0,
                manage_selected: 0,
                form_page: 0,
                log: vec![],
                toggled_favourites: vec![],
                toggled_favourites_len: 0,
                dialog_default: 0,
                dialog_stop_first: false,
                dialog_ticked: None,
                menu_target: None,
            }),
            flags: Cell::new(MockFlags::default()),
            pushed: Default::default(),
            screen: Cell::new((1920, 1080)),
            aspects: RefCell::new(vec![]),
            current: RefCell::new(None),
            wires: Default::default(),
            errors: Default::default(),
            touched: Default::default(),
            art_dirs: Default::default(),
        };
        app.tab_ids = app.tab_rows().iter().map(|c| c.id.clone()).collect();
        let app = Rc::new(app);
        let tiles: Vec<Image> = (0..6).map(|i| px(i, 64, 36)).collect();
        let rows: Vec<Value> = (0..count)
            .map(|i| app.game_row(i, &tiles[i % tiles.len()], false))
            .collect();
        app.hidden_games.set_vec(
            app.hidden_idx
                .iter()
                .map(|i| rows[*i].clone())
                .collect::<Vec<_>>(),
        );
        app.games.set_vec(rows);
        let tabs: Vec<Value> = app
            .tab_rows()
            .iter()
            .enumerate()
            .map(|(i, c)| app.collection(c, i == 0))
            .collect();
        app.tabs.set_vec(tabs);
        let colls: Vec<Value> = app
            .collection_rows()
            .iter()
            .map(|c| app.collection(c, false))
            .collect();
        app.collections.set_vec(colls);
        app
    }

    fn is_hidden_in(case: MockCase, i: usize) -> bool {
        case.has_hidden() && i % 5 == 4 && i < 15
    }

    /// Set one global property; a rejected value is recorded (spec 5.7: a wrong field makes the
    /// interpreter reject the value, and the conformance test asserts there are none).
    fn set(&self, inst: &ComponentInstance, g: &str, p: &str, v: Value) {
        self.touched.borrow_mut().insert(format!("{g}.{p}"));
        if let Err(e) = inst.set_global_property(g, p, v) {
            self.errors.borrow_mut().push(format!("{g}.{p}: {e:?}"));
        }
    }

    /// Point `Lco.asset` and `Lco.icon` at folders (the edited theme's `assets/` and `icons/`,
    /// its parents', the user's `user-assets/<id>`), so `lco-theme dev` shows the same art as the
    /// app. A slot nobody has gives an empty image.
    pub fn set_art_dirs(&self, dirs: Vec<PathBuf>) {
        *self.art_dirs.borrow_mut() = dirs;
    }

    fn safe_art(name: &str) -> bool {
        !name.is_empty()
            && !name.starts_with(['/', '.'])
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/'))
            && !name.contains("..")
    }

    fn art(&self, name: &str) -> Image {
        if !Self::safe_art(name) {
            return Image::default();
        }
        for dir in self.art_dirs.borrow().iter() {
            let Ok(root) = dir.canonicalize() else {
                continue;
            };
            for ext in ["png", "svg", "webp", "jpg", "jpeg"] {
                if let Ok(real) = root.join(format!("{name}.{ext}")).canonicalize()
                    && real.starts_with(&root)
                    && let Ok(img) = Image::load_from_path(&real)
                {
                    return img;
                }
            }
        }
        Image::default()
    }

    /// Properties the interpreter refused during `wire` (empty when the mock matches the contract).
    pub fn set_errors(&self) -> Vec<String> {
        self.errors.borrow().clone()
    }

    /// Every `Global.property` this mock has set so far. A test compares it with the contract so a
    /// new `in` property cannot be left at its zero value without somebody deciding that.
    pub fn touched(&self) -> std::collections::BTreeSet<String> {
        self.touched.borrow().clone()
    }

    pub fn case(&self) -> MockCase {
        self.case
    }

    pub fn flags(&self) -> MockFlags {
        self.flags.get()
    }

    /// Change the flags (before `wire`, or followed by a refresh of the wired instance).
    pub fn set_flags(&self, f: MockFlags) {
        let before = self.flags.replace(f);
        if before.no_runner_label != f.no_runner_label {
            // the rows are shared by every instance: change the one field in place
            for m in [&self.games, &self.hidden_games] {
                for i in 0..m.row_count() {
                    if let Some(Value::Struct(mut g)) = m.row_data(i) {
                        let runner = match g.get_field("runner") {
                            Some(Value::String(r)) => r.to_string(),
                            _ => String::new(),
                        };
                        let label = if f.no_runner_label {
                            String::new()
                        } else {
                            self.runner_label_of(&runner)
                        };
                        g.set_field("runner-label".into(), s(&label));
                        m.set_row_data(i, Value::Struct(g));
                    }
                }
            }
        }
        // the first tab's name follows `hint_label`
        let active = self.state.borrow().active_tab;
        let rows = self.tab_rows();
        if let Some(c) = rows.first() {
            self.tabs.set_row_data(0, self.collection(c, active == 0));
        }
        self.refresh();
    }

    /// Run `push` only when `key` differs from the key last pushed under `part` to the wired
    /// instance (see `pushed`).
    fn push_part(&self, part: &'static str, key: String, push: impl FnOnce()) {
        let mut m = self.pushed.borrow_mut();
        if m.get(part) == Some(&key) {
            return;
        }
        m.insert(part, key);
        drop(m);
        push();
    }

    /// The window size `Lco.screen-w` and `screen-h` report (1920 x 1080 until set); takes
    /// effect at the next `wire`.
    pub fn set_screen(&self, w: u32, h: u32) {
        self.screen.set((w, h));
    }

    /// The theme's `design.aspects`, for `Params.aspect` (API 1.4); takes effect at the next refresh.
    pub fn set_aspects(&self, a: Vec<String>) {
        *self.aspects.borrow_mut() = a;
    }

    /// `Motion.idle` on or off (the host's idle flag), pushed at once to the wired instance.
    pub fn set_idle(&self, on: bool) {
        let mut f = self.flags.get();
        f.idle = on;
        self.flags.set(f);
        self.refresh();
    }

    pub fn state(&self) -> std::cell::Ref<'_, MockState> {
        self.state.borrow()
    }

    pub fn set_route(&self, route: &str, layer: &str) {
        self.set_page(route, "", layer, "");
    }

    /// A golden state's page (spec 10.3): route and its params, layer and its params, with the
    /// stack Home > route, as `set_route` does.
    pub fn set_page(&self, route: &str, params: &str, layer: &str, layer_params: &str) {
        {
            let mut st = self.state.borrow_mut();
            st.route = route.to_string();
            st.route_params = params.to_string();
            st.layer = layer.to_string();
            st.layer_params = layer_params.to_string();
            st.menu_target = None;
            st.stack = vec![
                ("home".into(), String::new()),
                (route.to_string(), params.to_string()),
            ];
        }
        self.refresh();
    }

    /// What a state's `focus` moves (spec 10.3), by the page that is shown: the picker's row on
    /// the picker layers, the organizer's row on `categories` with `organizer:*`, else the game
    /// in the current view.
    fn focus_list(&self) -> (&'static str, usize) {
        let st = self.state.borrow();
        if matches!(st.layer.as_str(), "picker" | "add-to-category") {
            (
                "picker",
                self.picker_rows(&st.layer, &st.layer_params).len(),
            )
        } else if st.route == "categories" && st.route_params.starts_with("organizer:") {
            ("manage", self.managed_rows(&st.route_params).len())
        } else {
            ("game", self.view_len())
        }
    }

    /// Fix the focus: `last`, an index, or a game key (`g1-...`). An index past the end, `last`
    /// on an empty list or a key that is not in the view is an error, never a silent 0.
    pub fn set_focus(&self, f: &str) -> Result<(), String> {
        let (what, len) = self.focus_list();
        let f = f.trim();
        let i = if f == "last" {
            len.checked_sub(1)
                .ok_or(format!("focus 'last': the {what} list is empty"))?
        } else if let Ok(i) = f.parse::<usize>() {
            if i >= len {
                return Err(format!(
                    "focus {i}: the {what} list has {len} row(s) (0 to {})",
                    len.saturating_sub(1)
                ));
            }
            i
        } else if what == "game" {
            self.view_find(f)
                .ok_or(format!("focus '{f}': no game with that key in the view"))?
        } else {
            return Err(format!(
                "focus '{f}': a {what} row takes an index or 'last'"
            ));
        };
        {
            let mut st = self.state.borrow_mut();
            match what {
                "picker" => st.picker_selected = i,
                "manage" => st.manage_selected = i,
                _ => st.selected = i,
            }
        }
        self.refresh();
        Ok(())
    }

    pub fn take_log(&self) -> Vec<String> {
        std::mem::take(&mut self.state.borrow_mut().log)
    }

    pub fn games_model(&self) -> ModelRc<Value> {
        ModelRc::from(self.games.clone())
    }

    pub fn len(&self) -> usize {
        self.games.row_count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Re-push the dynamic state into the instance this app last wired.
    pub fn refresh(&self) {
        if let Some(i) = self.current.borrow().as_ref().and_then(|w| w.upgrade()) {
            self.dynamic(&i);
        }
    }

    fn log(&self, line: String) {
        self.state.borrow_mut().log.push(line);
    }
}
