//! A style: one `.slint` file that draws the menu (docs/overlay-api.md). Compiled with
//! slint-interpreter; the built-in style stands in when there is none or it does not compile.

use crate::globals::{self, Ev, Events, ThemeCfg};
use crate::words_cache;
use lco_themes::loader::block_on;
use slint::{Image, ModelRc, SharedString, VecModel};
use slint_interpreter::{
    Compiler, ComponentHandle, ComponentInstance, DiagnosticLevel, Struct, Value,
};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

const BUILTIN: &str = include_str!("builtin.slint");

/// What the console needs to begin with the black once it was told, and a little more: a guide that goes too early shows the
/// bare game (1.51).
const DARK_SLACK: std::time::Duration = std::time::Duration::from_millis(50);

/// One menu row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    /// Right-aligned text ("Player 1", "Ignored"); empty for none.
    pub detail: String,
    /// Shown dimmed, still focusable (a controller InputPlumber is told to ignore).
    pub off: bool,
    /// A controller row.
    pub pad: bool,
    /// A controller on the bluetooth bus (it can be turned off).
    pub wireless: bool,
    /// The player slot the row stands for (1 = player 1); 0 for rows that are not a slot.
    pub slot: i32,
    /// The pad can move one slot up / down (the row's ▲ and ▼ are live).
    pub up: bool,
    pub down: bool,
    /// The pad can be told to show itself (rumble): the row's identify button is live.
    pub ident: bool,
    /// What the controller looks like: "xbox", "playstation", or "" (not a pad).
    pub family: String,
    /// On a slot row, the layout profile the slot uses (1.29).
    pub profile: String,
    /// On a profile row, the one the slot uses now (1.29).
    pub checked: bool,
    /// On a controller row, its battery when it is known (1.43).
    pub battery: Option<lco_desktop::pad_battery::Battery>,
    /// On a controller row, which one it is for a picture, and how it is connected, in words (1.44).
    pub model: String,
    pub link: String,
}

impl Item {
    /// A plain row: no detail, not a pad.
    pub fn plain(id: &str, label: &str, enabled: bool) -> Item {
        Item {
            id: id.into(),
            label: label.into(),
            enabled,
            detail: String::new(),
            off: false,
            pad: false,
            wireless: false,
            slot: 0,
            up: false,
            down: false,
            ident: false,
            family: String::new(),
            profile: String::new(),
            checked: false,
            battery: None,
            model: String::new(),
            link: String::new(),
        }
    }
}

pub struct Style {
    pub ui: ComponentInstance,
    items: Rc<VecModel<Value>>,
    /// Some: the theme's GuideView is drawn (API v4); the v3 names below are mapped onto it.
    guide: Option<GuideMode>,
    /// false: the turned tab words are drawn fresh and never kept in the runtime folder (previews, tests)
    keep_words: Cell<bool>,
}

/// What a Style that draws the GuideView keeps.
struct GuideMode {
    cfg: ThemeCfg,
    events: Events,
    /// the row the pointer or the keys are on, as the page told us
    cur: Rc<Cell<i32>>,
    note: RefCell<String>,
    status: RefCell<String>,
    /// what the confirm's pointer picks said: 0 stop, 1 cancel, -1 outside
    asks: Rc<RefCell<Vec<i32>>>,
}

/// What `Style::take_asks` returns for "the mouse went over button i": this plus i.
pub const ASK_POINTED: i32 = 100;

/// The confirm over the guide: the question, and the game it is about when there is one.
pub struct Ask<'a> {
    pub title: &'a str,
    pub body: &'a str,
    /// the two choices: the one that goes on (the dangerous one) and Cancel
    pub buttons: [&'a str; 2],
    pub subject: Option<AskGame<'a>>,
}

/// The game (or app) a question is about: its name, and its picture when it has one.
pub struct AskGame<'a> {
    pub name: &'a str,
    pub picture: Option<Image>,
    /// `lco_core::guide::SUBJECT_GAME` or `SUBJECT_APP`: an app is closed, not stopped
    pub kind: &'a str,
}

/// The Slint source of the guide's window: the theme's GuideView in a transparent window, the
/// globals it reads re-exported so the host can set them, and the pane of the quit confirm.
fn wrapper(cfg: &ThemeCfg) -> String {
    let close_ms = cfg.close_ms;
    let fonts: String = cfg
        .fonts
        .iter()
        .map(|f| {
            format!(
                "import \"{}\";\n",
                f.display()
                    .to_string()
                    .replace('\\', "\\\\")
                    .replace('"', "\\\"")
            )
        })
        .collect();
    // 1.34: the captures strip and Start over it; an older theme has neither
    let (captures, start_key) = if cfg.api_at_least("1.34") {
        (
            r#"export { Captures } from "@lco/api.slint";"#,
            r#"if (k == "start") { gv.key-options(); }"#,
        )
    } else {
        ("", "")
    };
    // 1.49: the overlay asks the view whether B is its own just now, and Select and the triggers reach it
    let (own_back, view_key) = if cfg.api_at_least("1.49") {
        (
            "out property <bool> own-back: gv.own-back;",
            r#"if (k == "view") { gv.key-view(); }
        if (k == "lt") { gv.key-trigger(-1); }
        if (k == "rt") { gv.key-trigger(1); }"#,
        )
    } else {
        ("", "")
    };
    // 1.60: the user's friends. Their tabs are turned words, too (they stand after the guide's own: `word-images`, `side-words`)
    let (friends, friend_words) = if cfg.friends && cfg.api_at_least("1.60") {
        (
            r#"import { Friends } from "@lco/api.slint"; export { Friends }"#,
            r##"for n[i] in Friends.tabs : TextGuide {
            x: 8 * Lco.px; baseline: (30 + 40 * (i + gv.names.length)) * Lco.px; cap: 16 * Lco.px; spacing: 0.005; embolden: Type.own ? 0 : 0.008; color: #ffffff;
            text: n; width: Math.min(self.text-width, 232 * Lco.px);
        }
        for n[i] in Friends.tabs : TextGuide {
            x: 300 * Lco.px; baseline: (30 + 40 * (i + gv.names.length)) * Lco.px; cap: 14.7 * Lco.px; spacing: 0.038; embolden: Type.own ? 0 : 0.042; color: #ffffff;
            text: n; width: Math.min(self.text-width, 240 * Lco.px);
        }"##,
        )
    } else {
        ("", "")
    };
    // 1.49, `[overlay] dim = false`: the guide draws its own shade
    let dim = if cfg.dim {
        r##"Rectangle { x: 0px; y: 0px; width: parent.width; height: parent.height; background: #000000.with-alpha((Browser.open && !TextEntry.active ? 120 : 224) / 255 * root.shade); visible: !root.probe; }"##
    } else {
        ""
    };
    // 1.39: with the bar in the small menu of a row it is that menu's row
    let cur_id = if cfg.api_at_least("1.39") {
        "gv.cur-id"
    } else {
        "gv.id-at(gv.tab, gv.cur-row)"
    };
    format!(
        r#"{fonts}import {{ GuideView, PageRow }} from "@nxe/guide/guide-view.slint";
import {{ Tokens, Lco, TextEntry, Browser }} from "@lco/api.slint";
import {{ TextGuide, Type }} from "@nxe/components/text.slint";
import {{ Overlay }} from "@nxe/components/overlay.slint";
import {{ Calm }} from "@nxe/components/calm.slint";
import {{ AskLayout }} from "@nxe/components/quit-ask.slint";
import {{ Keyboard }} from "@nxe/components/keyboard.slint";
import {{ Screen as ToastScreen }} from "@nxe/screens/toast.slint";
export {{ Lco, Motion, Nav, Library, Actions, Profile, Session, Input, System, Tokens, Params, TextEntry, Browser, BrowserTab, Toasts, GuideMenu }} from "@lco/api.slint";
{captures}
{friends}
export {{ Clock, Test }} from "@nxe/components/look.slint";
export {{ PageRow }}
export component OverlayGuide inherits Window {{
    background: transparent;
    default-font-family: Tokens.font;
    default-font-size: Tokens.font-size;
    in property <string> sub: "";
    in property <[PageRow]> page-items;
    in property <int> page-current: 0;
    in property <int> page-cell: 0;
    in property <int> page-pressed: -1;
    in property <string> page-heading;
    in property <string> page-note;
    in property <string> page-family: "xbox";
    in property <bool> repeating: false;
    /// the names of the tabs, each drawn upright in a row of its own while `probe` is on (the host cuts them out and turns them)
    in property <bool> probe: false;
    in property <[image]> word-images;
    in property <[image]> side-words;
    out property <[string]> tab-names: gv.names;
    out property <int> tab: gv.tab;
    out property <int> cur-row: gv.cur-row;
    /// the id (a game's key) of the row with the bar, for the tests
    out property <string> cur-id: {cur_id};
    {own_back}
    callback page-activate(int);
    callback page-activate-cell(int, int);
    callback page-pointed(int);
    public function enter() {{ gv.enter(); }}
    public function open-on(t: int, r: int) {{ gv.open-on(t, r); }}
    public function key(k: string) {{
        if (k == "up") {{ gv.key-up(); }}
        else if (k == "down") {{ gv.key-down(); }}
        else if (k == "left") {{ gv.key-left(); }}
        else if (k == "right") {{ gv.key-right(); }}
        else if (k == "activate") {{ gv.key-activate(); }}
        else if (k == "secondary") {{ gv.key-secondary(); }}
        else if (k == "tertiary") {{ gv.key-tertiary(); }}
        else if (k == "lb") {{ gv.key-shoulder(-1); }}
        else if (k == "rb") {{ gv.key-shoulder(1); }}
        else if (k == "back") {{ gv.key-back(); }}
        {start_key}
        {view_key}
    }}
    /// the guide is open: false, then true, plays the opening; true, then false, the closing
    in property <bool> open: false;
    in property <bool> ask: false;
    in property <string> ask-title;
    in property <string> ask-body;
    in property <string> ask-stop;
    in property <string> ask-cancel;
    in property <int> ask-sel: 1;
    /// the game the question is about (a quit): its name, its letter and its picture; false: only the text (a power action)
    in property <bool> ask-subject: false;
    in property <string> ask-name;
    in property <string> ask-initial;
    in property <image> ask-picture;
    in property <bool> ask-has-picture: false;
    callback ask-pick(int);
    /// the mouse went over a button
    callback ask-pointed(int);
    /// over the web browser (1.18, `Browser.open`): the guide view draws its bar in place of the panel; the keyboard over it is drawn here
    /// the keyboard comes up: its bar starts on the first letter
    public function kb-start() {{ kb.start(); }}
    public function kb-across(d: int) {{ kb.across(d); }}
    public function kb-along(d: int, repeating: bool) {{ kb.along(d, repeating); }}
    public function kb-press() {{ kb.press(); }}
    public function kb-lit(part: int, k: int) {{ kb.lit(part, k); }}
    public function kb-from-suggestions() -> bool {{ return kb.from-suggestions(); }}
    public function kb-symbols() {{ kb.symbols(); }}
    public function kb-third() {{ kb.third(); }}
    public function kb-shift() {{ kb.shift(); }}
    // what is behind the panel, dimmed exactly as the console's own guide dims (`dim` in components/overlay.slint): the first
    // frame has 63 % black at once (0.716 of the full 224 / 255), the rest comes in 298 ms. When it closes it
    // clears in the time the panel shrinks (`close_time`), so the game comes back with it and not in one step when the window goes
    property <float> there: root.open ? 1 : 0;
    animate there {{ duration: root.open ? 0ms : {close_ms}ms * Calm.scale; easing: ease-in-out-sine; }}
    // it keeps its value until the close is over (the delay), else the closing would begin with a jump
    property <float> deep: root.open ? 1 : 0;
    animate deep {{ duration: root.open ? 298ms * Calm.scale : 0ms; delay: root.open ? 0ms : {close_ms}ms * Calm.scale; easing: linear; }}
    property <float> shade: root.there * (0.716 + 0.284 * root.deep);
    {dim}
    gv := GuideView {{
        x: 0px; y: 0px; width: parent.width; height: parent.height; visible: !root.probe;
        word-images: root.word-images; side-words: root.side-words;
        sub: root.sub; page-items: root.page-items; page-current: root.page-current; page-cell: root.page-cell;
        page-pressed: root.page-pressed; page-heading: root.page-heading; page-note: root.page-note; page-family: root.page-family;
        repeating: root.repeating; on-top: root.open;
        page-activate(i) => {{ root.page-activate(i); }}
        page-activate-cell(i, c) => {{ root.page-activate-cell(i, c); }}
        page-pointed(i) => {{ root.page-pointed(i); }}
    }}
    if root.probe : Rectangle {{
        for n[i] in gv.names : TextGuide {{
            x: 8 * Lco.px; baseline: (30 + 40 * i) * Lco.px; cap: 16 * Lco.px; spacing: 0.005; embolden: Type.own ? 0 : 0.008; color: #ffffff;
            text: n; width: Math.min(self.text-width, 232 * Lco.px);
        }}
        for n[i] in gv.names : TextGuide {{
            x: 300 * Lco.px; baseline: (30 + 40 * i) * Lco.px; cap: 14.7 * Lco.px; spacing: 0.038; embolden: Type.own ? 0 : 0.042; color: #ffffff;
            text: n; width: Math.min(self.text-width, 240 * Lco.px);
        }}
        {friend_words}
    }}
    kb := Keyboard {{
        x: 0px; y: 0px; width: parent.width; height: parent.height;
        open: root.open && TextEntry.active;
        game: true;
        moved => {{ Lco.sound("list-click"); }}
        pressed-outside => {{ TextEntry.cancel(); }}
    }}
    // the question of a quit or of a power action: the console's own panel (`quit-ask.slint`), the dim of the guide behind it
    Rectangle {{ visible: ov.there; background: #000000; opacity: ov.part-a; }}
    ov := Overlay {{
        open: root.ask;
        game: true;
        title: root.ask-title;
        slab-x: al.slab-x; slab-y: al.slab-y; slab-w: al.slab-w; slab-h: al.slab-h;
        pressed-outside => {{ root.ask-pick(-1); }}
        al := AskLayout {{
            subject: root.ask-subject;
            name: root.ask-name; initial: root.ask-initial; picture: root.ask-picture; has-picture: root.ask-has-picture;
            body: root.ask-body;
            buttons: [root.ask-stop, root.ask-cancel];
            live: root.ask;
            bar-strength: ov.bar-strength;
            chosen(i) => {{ ov.choose(); root.ask-pick(i); }}
            moved(i) => {{ Lco.sound("list-click"); }}
            pointed(i) => {{ root.ask-pointed(i); }}
        }}
    }}
    changed ask-sel => {{ al.go(root.ask-sel); }}
    changed ask => {{ if (root.ask) {{ al.jump(root.ask-sel); }} }}
    /// the answer was given by the pad: the bar fades and the panel shrinks the long way, as after a click
    public function ask-choose() {{ ov.choose(); }}
    out property <length> ask-name-top: al.name-top;
    out property <length> ask-name-bottom: al.name-bottom;
    out property <length> ask-warn-top: al.warn-top;
    out property <length> ask-warn-bottom: al.warn-bottom;
    out property <length> ask-rows-top: al.rows-top;
    out property <length> ask-picture-top: al.picture-top;
    out property <length> ask-picture-bottom: al.picture-bottom;
    out property <length> ask-slab-top: al.slab-y;
    out property <length> ask-slab-bottom: al.slab-y + al.slab-h;
    out property <int> ask-name-lines: al.shown-name-lines;
    out property <int> ask-warn-lines: al.shown-warn-lines;
    out property <bool> ask-there: ov.there;
    // a notice while the overlay waits (a download of the web browser, its zoom): the theme's own toast, the guide closed
    ToastScreen {{ x: 0px; y: 0px; width: parent.width; height: parent.height; }}
}}
"#
    )
}

fn compile(path: Option<&Path>) -> Option<ComponentInstance> {
    let c = Compiler::default();
    let r = match path {
        Some(p) => block_on(c.build_from_path(p)),
        None => block_on(c.build_from_source(BUILTIN.into(), "builtin.slint".into())),
    };
    for d in r.diagnostics() {
        if d.level() == DiagnosticLevel::Error {
            tracing::error!("overlay style: {d}");
        }
    }
    if r.has_errors() {
        return None;
    }
    let name = r.component_names().last()?.to_string();
    r.component(&name)?.create().ok()
}

impl Style {
    /// Load `path`, or the built-in style.
    pub fn load(path: Option<&Path>) -> anyhow::Result<Style> {
        let t = std::time::Instant::now();
        let ui = path
            .and_then(|p| {
                let ui = compile(Some(p));
                if ui.is_none() {
                    tracing::warn!("overlay: style {} failed, built-in style", p.display());
                }
                ui
            })
            .or_else(|| compile(None))
            .ok_or_else(|| anyhow::anyhow!("the built-in overlay style does not compile"))?;
        tracing::info!("overlay style ready in {} ms", t.elapsed().as_millis());
        Ok(Style {
            ui,
            items: Rc::new(VecModel::default()),
            guide: None,
            keep_words: Cell::new(true),
        })
    }

    /// Compile the GuideView of the theme the style file `path` belongs to (API v4). `Err` says why
    /// it cannot be had; the caller falls back to [`Style::load`] (the v3 style). `lib` is the folder of `@lco`, where the caller
    /// knows it.
    pub fn load_guide(path: &Path, lib: Option<&Path>) -> Result<Style, String> {
        let t = std::time::Instant::now();
        let cfg = ThemeCfg::find(path, lib)?;
        let view = cfg.dir.join("guide/guide-view.slint");
        if !view.is_file() {
            return Err(format!("the theme has no {}", view.display()));
        }
        let mut c = Compiler::default();
        c.set_library_paths(HashMap::from([
            ("lco".to_string(), cfg.lib.clone()),
            (
                "nxe".to_string(),
                cfg.dir.canonicalize().unwrap_or_else(|_| cfg.dir.clone()),
            ),
        ]));
        let src = wrapper(&cfg);
        let r = block_on(c.build_from_source(src, cfg.dir.join("overlay-guide.slint")));
        let errors: Vec<String> = r
            .diagnostics()
            .filter(|d| d.level() == DiagnosticLevel::Error)
            .map(|d| d.to_string())
            .collect();
        if r.has_errors() {
            return Err(format!("it does not compile: {}", errors.join("; ")));
        }
        let ui = r
            .component("OverlayGuide")
            .ok_or("no component OverlayGuide")?
            .create()
            .map_err(|e| e.to_string())?;
        tracing::info!("overlay guide compiled in {} ms", t.elapsed().as_millis());
        let events = Events::default();
        globals::hook(&ui, &events);
        globals::set_menus(cfg.api_at_least("1.39"), &cfg.wishes);
        let asks: Rc<RefCell<Vec<i32>>> = Rc::default();
        {
            let picks = asks.clone();
            let _ = ui.set_callback("ask-pick", move |a| {
                if let Some(Value::Number(n)) = a.first() {
                    picks.borrow_mut().push(*n as i32);
                }
                Value::Void
            });
            let asks = asks.clone();
            let _ = ui.set_callback("ask-pointed", move |a| {
                if let Some(Value::Number(n)) = a.first() {
                    asks.borrow_mut().push(ASK_POINTED + *n as i32);
                }
                Value::Void
            });
        }
        Ok(Style {
            ui,
            items: Rc::new(VecModel::default()),
            keep_words: Cell::new(true),
            guide: Some(GuideMode {
                cfg,
                events,
                cur: Rc::new(Cell::new(0)),
                note: RefCell::default(),
                status: RefCell::default(),
                asks,
            }),
        })
    }

    /// The theme's GuideView is what is drawn.
    pub fn is_guide(&self) -> bool {
        self.guide.is_some()
    }

    /// The theme's guide draws the web browser's bar (1.18, `Browser`). An older theme, or the built-in style, has
    /// none: over the browser the overlay opens the guide as it does over a game.
    pub fn draws_browser(&self) -> bool {
        self.theme().is_some_and(|c| c.api_at_least("1.18"))
    }

    /// The theme draws the web browser's tab strip over the page (`Browser.strip`, API 1.20).
    pub fn draws_strip(&self) -> bool {
        self.theme().is_some_and(|c| c.api_at_least("1.20"))
    }

    /// The theme draws the Share tab's dropdown and the captures under it (`GuideMenu.share-options`, `Captures`, API
    /// 1.34).
    pub fn draws_captures(&self) -> bool {
        self.theme().is_some_and(|c| c.api_at_least("1.34"))
    }

    /// The guide of the theme has the user's friends (`[friends]`, API 1.60).
    pub fn draws_friends(&self) -> bool {
        self.theme()
            .is_some_and(|c| c.friends && c.api_at_least("1.60"))
    }

    /// The theme draws the card about playing together (`Friends.asking`, API 1.63).
    pub fn draws_invites(&self) -> bool {
        self.theme().is_some_and(|c| c.api_at_least("1.63"))
    }

    /// The theme draws a clip being trimmed (`Captures.trim-*`, API 1.46).
    pub fn draws_trim(&self) -> bool {
        self.theme().is_some_and(|c| c.api_at_least("1.46"))
    }

    /// A small menu of a row is open in the guide (`GuideMenu.menu-id`, API 1.39).
    pub fn small_menu(&self) -> bool {
        self.guide.is_some() && globals::small_menu_open(&self.ui)
    }

    /// B belongs to the guide just now (`GuideView.own-back`, asked since API 1.49): it closes something of its own, and the
    /// guide stays. A theme made for an older version is not asked.
    pub fn own_back(&self) -> bool {
        self.theme().is_some_and(|c| c.api_at_least("1.49"))
            && matches!(self.ui.get_property("own-back"), Ok(Value::Bool(true)))
    }

    pub fn theme(&self) -> Option<&ThemeCfg> {
        self.guide.as_ref().map(|g| &g.cfg)
    }

    /// What the guide asked for since the last call.
    pub fn take_events(&self) -> Vec<Ev> {
        self.guide
            .as_ref()
            .map(|g| g.events.borrow_mut().drain(..).collect())
            .unwrap_or_default()
    }

    /// What the pointer did in the confirm since the last call: 0 and 1 a button was clicked, -1 the
    /// click was outside the panel, `ASK_POINTED + i` the mouse went over button i (the bar is there now).
    pub fn take_asks(&self) -> Vec<i32> {
        self.guide
            .as_ref()
            .map(|g| g.asks.borrow_mut().drain(..).collect())
            .unwrap_or_default()
    }

    /// Put everything the GuideView reads into the globals for a window of `w` x `h` pixels and
    /// open it at the first tab.
    pub fn seed_guide(
        &self,
        w: f32,
        h: f32,
        data: &globals::Data,
        time: &str,
        date: &str,
        family: &str,
    ) {
        let Some(g) = &self.guide else { return };
        globals::seed_static(&self.ui, &g.cfg, w, h);
        globals::seed_data(&self.ui, data, time, date);
        globals::set_motion(&self.ui, data.motion);
        // the guide's clock is the console's: 12 hours
        let _ = self
            .ui
            .set_global_property("System", "clock-24h", Value::Bool(false));
        globals::set_family(&self.ui, family);
        let _ = self
            .ui
            .set_property("page-family", Value::String(family.into()));
        globals::set_hints(&self.ui, &globals::top_hints());
        self.call("enter", &[]);
    }

    /// A notice (`None` takes it away): the theme's toast over the screen. Its picture (1.49) was made by who sent it, as large as
    /// `pics` says; else it is made now.
    pub fn set_notice(&self, n: Option<&lco_core::guide::Notice>, pics: &globals::Pictures) {
        if self.guide.is_some() {
            let size = pics.sizes.notice;
            let picture = n
                .and_then(|n| n.picture.as_deref())
                .filter(|_| size.is_some())
                .and_then(|p| match size {
                    // (1.60: the renderer over a game cuts no circles)
                    Some(size) if n.is_some_and(|n| pics.sizes.round_notices.is(&n.kind)) => {
                        globals::drawn_round(p, size)
                    }
                    _ => pics.load(p, size, true),
                });
            globals::set_notice(&self.ui, n, picture);
        }
    }

    /// What was done with the list of notices since the last call (a preview; the overlay's loop takes all events together).
    pub fn take_asked(&self) -> Vec<lco_core::notices::Ask> {
        let mut asked = Vec::new();
        if let Some(g) = &self.guide {
            g.events.borrow_mut().retain(|e| match e {
                globals::Ev::Notices(a) => {
                    asked.push(a.clone());
                    false
                }
                _ => true,
            });
        }
        asked
    }

    /// The theme has a list for what came by itself (`[notices]`, 1.49).
    pub fn keeps_notices(&self) -> bool {
        self.theme().is_some_and(|t| t.notices)
    }

    /// The waiting overlay is about to draw over the app in front (a notice, the tab strip): the
    /// screen's size and the theme's static globals.
    pub fn seed(&self, w: f32, h: f32) {
        if let Some(g) = &self.guide {
            globals::seed_static(&self.ui, &g.cfg, w, h);
        }
    }

    /// Previews and tests: the turned words are never read from or kept in the runtime folder.
    pub fn no_word_cache(&self) {
        self.keep_words.set(false);
    }

    /// The names of the tabs are turned a quarter in the console, and the software renderer cannot turn text: draw them upright
    /// (the wrapper's `probe`), cut each out, turn it here and hand the pictures to the guide. Needs the window shown and sized;
    /// without that it does nothing and the guide has no word.
    pub fn prerender_words(&self) {
        if self.guide.is_none() {
            return;
        }
        let px = match self.ui.get_global_property("Lco", "px") {
            Ok(Value::Number(n)) => n as f32,
            _ => {
                tracing::warn!("overlay: the tab names were not drawn (no Lco.px)");
                return;
            }
        };
        let Ok(Value::Model(names)) = self.ui.get_property("tab-names") else {
            tracing::warn!("overlay: the tab names were not drawn (no tab-names)");
            return;
        };
        let mut names: Vec<Value> = slint::Model::iter(&names).collect();
        if let Ok(Value::Model(l)) = self.ui.get_global_property("Friends", "tabs") {
            names.extend(slint::Model::iter(&l));
        }
        let value = |r: &words_cache::Raw| -> Value {
            if r.2.is_empty() {
                return Value::Image(slint::Image::default());
            }
            let mut buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(r.0, r.1);
            let o = buf.make_mut_slice();
            for (px, b) in o.iter_mut().zip(r.2.chunks_exact(4)) {
                *px = slint::Rgba8Pixel::new(b[0], b[1], b[2], b[3]);
            }
            Value::Image(slint::Image::from_rgba8(buf))
        };
        let set = |words: &[words_cache::Raw], sides: &[words_cache::Raw]| {
            let to = |l: &[words_cache::Raw]| {
                ModelRc::new(VecModel::from(l.iter().map(&value).collect::<Vec<_>>()))
            };
            let _ = self.ui.set_property("side-words", Value::Model(to(sides)));
            let _ = self.ui.set_property("word-images", Value::Model(to(words)));
        };
        // the same names, fonts and size as an earlier show: the pictures are read back, and the
        // snapshot of the whole window is not taken
        let cache = self
            .guide
            .as_ref()
            .filter(|_| self.keep_words.get())
            .map(|g| {
                let text = |g: &str, p: &str| match self.ui.get_global_property(g, p) {
                    Ok(Value::String(s)) => s.to_string(),
                    _ => String::new(),
                };
                let mut parts: Vec<String> = names
                    .iter()
                    .filter_map(|n| match n {
                        Value::String(s) => Some(s.to_string()),
                        _ => None,
                    })
                    .collect();
                parts.push(text("Tokens", "font"));
                parts.push(text("Tokens", "font-title"));
                let lib = g.cfg.lib.clone();
                let size = self.ui.window().size();
                parts.push(format!("{}x{}", size.width, size.height));
                (
                    lco_core::guide::runtime_dir(),
                    words_cache::key(px, &parts, &g.cfg.dir, &lib),
                )
            });
        if let Some((dir, key)) = &cache
            && let Some(l) = words_cache::load(dir, *key)
            && l.len() == 2
            && l[0].len() == names.len()
        {
            set(&l[0], &l[1]);
            return;
        }
        let _ = self.ui.set_property("probe", Value::Bool(true));
        let shot = self.ui.window().take_snapshot();
        let _ = self.ui.set_property("probe", Value::Bool(false));
        let shot = match shot {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!("overlay: the tab names were not drawn (snapshot failed: {e})");
                return;
            }
        };
        let (sw, sh) = (shot.width() as usize, shot.height() as usize);
        let pix = shot.as_slice();
        let turned = |x0: f32, cap: f32, room: f32| -> Vec<words_cache::Raw> {
            let (x0, cap) = ((x0 * px).round() as usize, (cap * px).round() as usize);
            let m = (0.4 * cap as f32).ceil() as usize;
            let hh = cap + 2 * m;
            (0..names.len())
                .map(|i| {
                    let top = ((30.0 + 40.0 * i as f32) * px).round() as usize - cap;
                    let y0 = top.saturating_sub(m);
                    let none = || (0, 0, Vec::new());
                    if y0 + hh > sh || x0 >= sw {
                        return none();
                    }
                    let at = |c: usize, r: usize| pix[(y0 + r) * sw + x0 + c];
                    let Some(right) = (0..((room * px) as usize).min(sw - x0))
                        .rev()
                        .find(|&c| (0..hh).any(|r| at(c, r).a > 0))
                    else {
                        return none();
                    };
                    let w = right + 1;
                    let mut out = vec![0u8; w * hh * 4];
                    for c in 0..w {
                        for r in 0..hh {
                            let p = at(c, r);
                            let o = (c * hh + (hh - 1 - r)) * 4;
                            out[o..o + 4].copy_from_slice(&[p.r, p.g, p.b, p.a]);
                        }
                    }
                    (hh as u32, w as u32, out)
                })
                .collect()
        };
        let (words, sides) = (turned(8.0, 16.0, 280.0), turned(300.0, 14.7, 400.0));
        set(&words, &sides);
        if let Some((dir, key)) = &cache {
            words_cache::store(dir, *key, &[&words, &sides]);
        }
    }

    /// The clock of the panel.
    pub fn set_time(&self, time: &str) {
        if self.guide.is_some() {
            globals::set_time(&self.ui, time);
        }
    }

    /// The row the page has the focus on (the pointer moves it too).
    pub fn current(&self) -> Option<i32> {
        match &self.guide {
            Some(g) => Some(g.cur.get()),
            None => match self.ui.get_property("current") {
                Ok(Value::Number(n)) => Some(n as i32),
                _ => None,
            },
        }
    }

    /// Call a public function of the wrapper.
    pub fn call(&self, name: &str, args: &[Value]) {
        if let Err(e) = self.ui.invoke(name, args) {
            tracing::debug!("overlay: {name}: {e:?}");
        }
    }

    /// A key for the GuideView at the top level ("up" "down" "left" "right" "activate" "secondary"
    /// "tertiary" "lb" "rb" "back", and "start" with a theme of 1.34).
    pub fn key(&self, k: &str, repeating: bool) {
        self.set("repeating", Value::Bool(repeating));
        self.call("key", &[Value::String(k.into())]);
        self.set("repeating", Value::Bool(false));
    }

    /// The confirm over the guide: `None` takes it away at once (what was asked is not answered: the
    /// panel shrinks the short way).
    pub fn ask(&self, a: Option<Ask>) {
        let Some(a) = a else {
            self.set("ask", Value::Bool(false));
            return;
        };
        let [stop, cancel] = a.buttons;
        // a style that was made before the game was a part of the question knows only a title and a text
        let named;
        let title = match (&a.subject, self.has("ask-name")) {
            (Some(g), false) if !g.name.is_empty() => {
                named = lco_core::guide::stop_title(g.kind, g.name);
                named.as_str()
            }
            _ => a.title,
        };
        self.set_str("ask-title", title);
        self.set_str("ask-body", a.body);
        self.set_str("ask-stop", stop);
        self.set_str("ask-cancel", cancel);
        // the properties of the game are an extra of the style that has them
        self.set("ask-subject", Value::Bool(a.subject.is_some()));
        if let Some(g) = a.subject {
            self.set_str(
                "ask-name",
                &lco_core::ui_words::subject_shown(g.kind, g.name),
            );
            self.set_str("ask-initial", &lco_core::guide::initial(g.name));
            self.set("ask-has-picture", Value::Bool(g.picture.is_some()));
            if let Some(img) = g.picture {
                self.set("ask-picture", Value::Image(img));
            }
        }
        self.set_int("ask-sel", 1);
        self.set("ask", Value::Bool(true));
    }

    /// The confirm was answered: `chosen` (a button was pressed, by the pad too) lets the bar fade and
    /// the panel shrink the long way, as after a click; else (B, a click outside) it goes the short way.
    pub fn ask_close(&self, chosen: bool) {
        if chosen {
            self.call("ask-choose", &[]);
        }
        self.set("ask", Value::Bool(false));
    }

    /// Set a property if the style has it. Over the GuideView the names of the v3 style are the
    /// names of its page: current, cell, pressed, heading, items. The rest is the wrapper's own.
    pub fn set(&self, name: &str, v: Value) {
        let name = if self.guide.is_some() {
            match name {
                "current" => "page-current",
                "cell" => "page-cell",
                "pressed" => "page-pressed",
                "heading" => "page-heading",
                "items" => "page-items",
                // the wrapper has no such property: the guide draws its own clock, title and opening
                "clock" | "game-title" | "hint" | "legend" | "glyphs" | "note" | "status"
                | "page" => return,
                other => other,
            }
        } else {
            name
        };
        let _ = self.ui.set_property(name, v);
    }

    /// The id of the row with the bar at the top level of the guide (`cur-id`: an action's id, a game's key); "" in a
    /// style without it.
    pub fn cur_id(&self) -> String {
        match self.ui.get_property("cur-id") {
            Ok(Value::String(s)) => s.to_string(),
            _ => String::new(),
        }
    }

    /// The style declares this property.
    pub fn has(&self, name: &str) -> bool {
        self.guide.is_some() || self.ui.get_property(name).is_ok()
    }

    pub fn set_str(&self, name: &str, s: &str) {
        if let Some(g) = &self.guide {
            match name {
                "page" => {
                    let sub = match s {
                        "main" => "",
                        "controllers" => "controllers",
                        _ => "layout",
                    };
                    let _ = self.ui.set_property("sub", Value::String(sub.into()));
                    return;
                }
                "glyphs" => {
                    globals::set_family(&self.ui, s);
                    let _ = self.ui.set_property("page-family", Value::String(s.into()));
                    return;
                }
                "note" | "status" => {
                    *(if name == "note" { &g.note } else { &g.status }).borrow_mut() =
                        s.to_string();
                    let (n, st) = (g.note.borrow(), g.status.borrow());
                    let line = if st.is_empty() { &*n } else { &*st };
                    // the tab line of the guide is narrow: the long note would be cut off
                    let line = if line == crate::menu::APPLIES {
                        "Applies on close"
                    } else {
                        line
                    };
                    let _ = self
                        .ui
                        .set_property("page-note", Value::String(line.into()));
                    return;
                }
                _ => {}
            }
        }
        self.set(name, Value::String(SharedString::from(s)));
    }

    /// The page in the panel of the guide ("" = its rows).
    pub fn sub(&self) -> String {
        match self.ui.get_property("sub") {
            Ok(Value::String(s)) => s.to_string(),
            _ => String::new(),
        }
    }

    /// See [`Style::sub`].
    pub fn set_sub(&self, sub: &str) {
        let _ = self.ui.set_property("sub", Value::String(sub.into()));
    }

    pub fn set_int(&self, name: &str, n: i32) {
        if name == "current"
            && let Some(g) = &self.guide
        {
            g.cur.set(n);
        }
        self.set(name, Value::Number(n as f64));
    }

    /// Send the rows. The interpreter refuses rows with fields the style's items type does not
    /// declare, so a style of an older API gets the fields it knows: v6 all (1.44: the model and the connection), v5 up to the battery (1.43), v4 up to `checked` (1.29), v3 up to `family`,
    /// v2 up to `wireless`, v1 {id, label, enabled}.
    pub fn set_items(&self, items: &[Item]) {
        let row = |i: &Item, level: u8| {
            let mut f = vec![
                ("id".to_string(), Value::String(i.id.as_str().into())),
                ("label".to_string(), Value::String(i.label.as_str().into())),
                ("enabled".to_string(), Value::Bool(i.enabled)),
            ];
            if level >= 2 {
                f.push((
                    "detail".to_string(),
                    Value::String(i.detail.as_str().into()),
                ));
                f.push(("off".to_string(), Value::Bool(i.off)));
                f.push(("pad".to_string(), Value::Bool(i.pad)));
                f.push(("wireless".to_string(), Value::Bool(i.wireless)));
            }
            if level >= 3 {
                f.push(("slot".to_string(), Value::Number(i.slot as f64)));
                f.push(("up".to_string(), Value::Bool(i.up)));
                f.push(("down".to_string(), Value::Bool(i.down)));
                f.push(("ident".to_string(), Value::Bool(i.ident)));
                f.push((
                    "family".to_string(),
                    Value::String(i.family.as_str().into()),
                ));
            }
            if level >= 4 {
                f.push((
                    "profile".to_string(),
                    Value::String(i.profile.as_str().into()),
                ));
                f.push(("checked".to_string(), Value::Bool(i.checked)));
            }
            if level >= 5 {
                let b = globals::battery_fields(i.battery);
                f.extend(b.map(|(k, v)| (k.to_string(), v)));
            }
            if level >= 6 {
                f.push(("model".to_string(), Value::String(i.model.as_str().into())));
                f.push(("link".to_string(), Value::String(i.link.as_str().into())));
            }
            Value::Struct(Struct::from_iter(f))
        };
        let prop = if self.guide.is_some() {
            "page-items"
        } else {
            "items"
        };
        for level in [6, 5, 4, 3, 2, 1] {
            self.items
                .set_vec(items.iter().map(|i| row(i, level)).collect::<Vec<_>>());
            if self
                .ui
                .set_property(prop, Value::Model(ModelRc::from(self.items.clone())))
                .is_ok()
            {
                return;
            }
        }
        tracing::warn!("overlay style: it does not take the items");
    }

    /// The key legend of a layout page (`legend`, a list of {key, text}): only for a style that
    /// declares it. An empty list tells the style to draw its own legend from `page` and the row.
    pub fn set_legend(&self, keys: &[(&str, String)]) {
        if self.guide.is_some() {
            // the prompts line under the panel: a b x y and the shoulders together
            let hints: Vec<(String, String)> = keys
                .iter()
                .filter(|(_, t)| !t.is_empty())
                .map(|(k, t)| {
                    (
                        (if *k == "pages" { "lb+rb" } else { k }).to_string(),
                        t.clone(),
                    )
                })
                .collect();
            globals::set_hints(&self.ui, &hints);
            return;
        }
        let rows: Vec<Value> = keys
            .iter()
            .map(|(k, t)| {
                Value::Struct(Struct::from_iter([
                    ("key".to_string(), Value::String((*k).into())),
                    ("text".to_string(), Value::String(t.as_str().into())),
                ]))
            })
            .collect();
        self.set(
            "legend",
            Value::Model(ModelRc::from(Rc::new(VecModel::from(rows)))),
        );
    }

    /// A time of the guide by the user's motion setting (none without motion).
    fn moved(&self, time: std::time::Duration) -> std::time::Duration {
        match self.ui.get_global_property("Motion", "scale") {
            Ok(Value::Number(n)) if n > 0.0 => time.mul_f64(n.min(4.0)),
            _ => std::time::Duration::ZERO,
        }
    }

    /// How long the overlay stays when the console comes next: the guide until the console has made everything dark
    /// (1.51), a pause menu for its closing animation.
    pub fn dark_time(&self) -> std::time::Duration {
        if self.guide.is_none() {
            return self.close_time();
        }
        match self.moved(lco_core::guide_sound::GOES_DARK) {
            std::time::Duration::ZERO => std::time::Duration::ZERO,
            t => t + DARK_SLACK,
        }
    }

    /// How long the style's closing animation runs.
    pub fn close_time(&self) -> std::time::Duration {
        if self.guide.is_some() {
            let ms = self.theme().map_or(globals::CLOSE_MS, |t| t.close_ms);
            return self.moved(std::time::Duration::from_millis(u64::from(ms)));
        }
        match self.ui.get_property("close-time") {
            Ok(Value::Number(ms)) if ms > 0.0 => {
                std::time::Duration::from_millis(ms.min(2000.0) as u64)
            }
            _ => std::time::Duration::from_millis(250),
        }
    }

    /// The style's callbacks: `activate(int)` (a row), `activate-cell(int, int)` (a row's
    /// button, API v3) and `dismiss()`.
    pub fn on(
        &self,
        activate: impl Fn(i32) + 'static,
        activate_cell: impl Fn(i32, i32) + 'static,
        dismiss: impl Fn() + 'static,
    ) {
        if let Some(g) = &self.guide {
            let _ = self.ui.set_callback("page-activate", move |a| {
                if let Some(Value::Number(n)) = a.first() {
                    activate(*n as i32);
                }
                Value::Void
            });
            let _ = self.ui.set_callback("page-activate-cell", move |a| {
                if let [Value::Number(r), Value::Number(c)] = a {
                    activate_cell(*r as i32, *c as i32);
                }
                Value::Void
            });
            let cur = g.cur.clone();
            let _ = self.ui.set_callback("page-pointed", move |a| {
                if let Some(Value::Number(n)) = a.first() {
                    cur.set(*n as i32);
                }
                Value::Void
            });
            drop(dismiss);
            return;
        }
        let _ = self.ui.set_callback("activate", move |a| {
            if let Some(Value::Number(n)) = a.first() {
                activate(*n as i32);
            }
            Value::Void
        });
        let _ = self.ui.set_callback("activate-cell", move |a| {
            if let [Value::Number(r), Value::Number(c)] = a {
                activate_cell(*r as i32, *c as i32);
            }
            Value::Void
        });
        let _ = self.ui.set_callback("dismiss", move |_| {
            dismiss();
            Value::Void
        });
    }

    pub fn show(&self) -> anyhow::Result<()> {
        self.ui.show()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The style of contract v1: its items type has only id, label and enabled.
    const V1: &str = include_str!("../tests/builtin_v1.slint");
    /// The style of contract v2: no slot, up, down, ident or family.
    const V2: &str = include_str!("../tests/builtin_v2.slint");

    #[test]
    fn a_theme_older_than_1_34_gets_no_captures_and_no_start() {
        let style =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint");
        let mut cfg = ThemeCfg::find(&style, None).expect("the NXE theme");
        for (api, has) in [("1.34", true), ("1.33", false), ("", false)] {
            cfg.api = api.into();
            let src = wrapper(&cfg);
            assert_eq!(src.contains("export { Captures }"), has, "api {api:?}");
            assert_eq!(src.contains("gv.key-options()"), has, "api {api:?}");
        }
    }

    #[test]
    fn a_theme_older_than_1_49_is_not_asked_about_b_and_gets_no_select_and_no_trigger() {
        let style =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint");
        let mut cfg = ThemeCfg::find(&style, None).expect("the NXE theme");
        for (api, has) in [("1.49", true), ("1.48", false), ("", false)] {
            cfg.api = api.into();
            let src = wrapper(&cfg);
            assert_eq!(src.contains("gv.own-back"), has, "api {api:?}");
            assert_eq!(src.contains("gv.key-view()"), has, "api {api:?}");
            assert_eq!(src.contains("gv.key-trigger(1)"), has, "api {api:?}");
        }
    }

    /// `lco-theme check` asks a theme with a guide of its own for the files the wrapper imports, no more and no fewer.
    #[test]
    fn the_checker_knows_every_theme_file_the_wrapper_imports() {
        use lco_themes::vocab::{GUIDE_VIEW, OVERLAY_GUIDE_FILES};
        let style =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe/nxe/overlay/overlay.slint");
        let mut cfg = ThemeCfg::find(&style, None).expect("the NXE theme");
        let mut known = OVERLAY_GUIDE_FILES.to_vec();
        known.push(GUIDE_VIEW);
        known.sort_unstable();
        // the imports of an old theme and of a new one
        for api in ["1.42", ""] {
            cfg.api = api.into();
            let src = wrapper(&cfg);
            // written any other way, an import from the theme's folder would not be seen below
            assert!(src.split(" from \"").skip(1).all(|s| s.starts_with('@')));
            let mut files: Vec<&str> = src
                .split("\"@nxe/")
                .skip(1)
                .filter_map(|s| s.split('"').next())
                .collect();
            files.sort_unstable();
            files.dedup();
            assert_eq!(files, known, "api {api:?}");
        }
    }

    fn rows() -> Vec<Item> {
        let mut pad = Item::plain("/p/1", "Pad one", true);
        pad.detail = "Player 1".into();
        pad.pad = true;
        pad.wireless = true;
        pad.slot = 1;
        pad.ident = true;
        pad.family = "playstation".into();
        let mut off = Item::plain("/p/2", "Pad two", true);
        off.detail = "Ignored".into();
        off.off = true;
        off.pad = true;
        vec![pad, off]
    }

    /// A window that is never drawn, so a style can be created without a screen.
    struct Headless(Rc<slint::platform::software_renderer::MinimalSoftwareWindow>);
    impl slint::platform::Platform for Headless {
        fn create_window_adapter(
            &self,
        ) -> Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
            Ok(self.0.clone())
        }
    }

    fn load(src: &str) -> Style {
        use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
        // the platform is per thread; each test runs on its own
        let _ = slint::platform::set_platform(Box::new(Headless(MinimalSoftwareWindow::new(
            RepaintBufferType::NewBuffer,
        ))));
        let r = block_on(Compiler::default().build_from_source(src.into(), "t.slint".into()));
        assert!(
            !r.has_errors(),
            "{:?}",
            r.diagnostics().map(|d| d.to_string()).collect::<Vec<_>>()
        );
        let name = r.component_names().last().unwrap().to_string();
        let ui = r.component(&name).unwrap().create().unwrap();
        Style {
            ui,
            items: Rc::new(VecModel::default()),
            guide: None,
            keep_words: Cell::new(true),
        }
    }

    fn count(s: &Style) -> usize {
        match s.ui.get_property("items") {
            Ok(Value::Model(m)) => {
                use slint::Model;
                m.row_count()
            }
            other => panic!("items: {other:?}"),
        }
    }

    #[test]
    fn an_old_style_takes_the_new_fields() {
        let s = load(V1);
        s.set_items(&rows());
        s.set_str("page", "controllers");
        s.set_str("heading", "Controllers");
        s.set_str("hint", "A Ignore");
        assert_eq!(count(&s), 2);
    }

    fn field(s: &Style, row: usize, name: &str) -> Option<Value> {
        use slint::Model;
        match s.ui.get_property("items") {
            Ok(Value::Model(m)) => match m.row_data(row) {
                Some(Value::Struct(st)) => st.get_field(name).cloned(),
                other => panic!("row: {other:?}"),
            },
            other => panic!("items: {other:?}"),
        }
    }

    #[test]
    fn only_a_v3_style_has_buttons_to_step_through() {
        assert!(!load(V1).has("cell"));
        assert!(!load(V2).has("cell"));
        assert!(load(BUILTIN).has("cell"));
    }

    #[test]
    fn a_v2_style_takes_the_rows_without_the_slot_fields() {
        let s = load(V2);
        s.set_items(&rows());
        s.set_int("cell", 3);
        s.set_str("glyphs", "playstation");
        assert_eq!(count(&s), 2);
        assert_eq!(field(&s, 0, "wireless"), Some(Value::Bool(true)));
        assert_eq!(field(&s, 0, "slot"), None);
    }

    #[test]
    fn the_builtin_style_takes_the_slot_fields() {
        let s = load(BUILTIN);
        s.set_items(&rows());
        s.set_int("cell", 3);
        assert_eq!(field(&s, 0, "slot"), Some(Value::Number(1.0)));
        assert_eq!(field(&s, 0, "ident"), Some(Value::Bool(true)));
        assert_eq!(
            field(&s, 0, "family"),
            Some(Value::String("playstation".into()))
        );
        assert_eq!(s.ui.get_property("cell").unwrap(), Value::Number(3.0));
    }

    #[test]
    fn the_builtin_style_shows_the_rows_and_the_new_properties() {
        let s = load(BUILTIN);
        s.set_items(&rows());
        s.set_str("page", "controllers");
        s.set_str("heading", "Controllers");
        s.set_str("hint", "A Ignore");
        assert_eq!(count(&s), 2);
        assert_eq!(
            s.ui.get_property("heading").unwrap(),
            Value::String("Controllers".into())
        );
        assert_eq!(
            s.ui.get_property("hint").unwrap(),
            Value::String("A Ignore".into())
        );
    }
}
