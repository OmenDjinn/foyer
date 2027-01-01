//! What the theme's GuideView reads, put into the globals of `@lco/api.slint`: the look from the
//! theme's `theme.toml` (tokens, motion, repeat), the rows and games from the console's snapshot
//! and the facts the overlay has itself. The row building is a pure function (`build_rows`).
//!
//! The callbacks the guide calls (`Session.launch`, `Actions.invoke`, `Nav.go`, `Nav.close-layer`)
//! only push an [`Ev`] on a list: the overlay's loop handles them after Slint is done with the key,
//! never from inside it.

use crate::friends::Asked;
use lco_core::friends::TABS;
use lco_core::guide::{self, GuideSnapshot, RunningFacts, SnapGame};
use lco_core::guide_cards::{self, Card};
use lco_core::guide_menu::{self as menu, CardRow, Fact, HotRows, Slot, Wishes};
use lco_core::guide_params;
use lco_core::guide_pictures::{self, Shape, Size, Sizes, Store};
use lco_core::notices;
use lco_core::share_tab::{Pixels, View};
use slint::{
    Image, Model, ModelRc, Rgb8Pixel, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel,
};
use slint_interpreter::{ComponentInstance, Struct, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// What the guide asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ev {
    /// A game's page was asked for: `Nav.go("game", key)` (a row of the Games tabs, the playing
    /// block) or `Session.launch(key, _)`. The overlay never starts a game.
    OpenGame(String),
    /// `Actions.invoke("game.menu", key)`: the menu of a game was asked for (1.53, the card at the foot).
    GameMenu(String),
    /// `Actions.invoke(id, _)`: a row was picked.
    Invoke(String),
    /// `Nav.go(route, _)`.
    Go(String),
    /// `Nav.close-layer()`: the guide wants to go (a click outside, Options).
    CloseLayer,
    /// `GuideMenu.nudge(id, dir)` (Theme API 1.35): one step of a hot row.
    Nudge(String, i32),
    /// `Captures.nudge(d)`: the strip of captures, -1 newer, +1 older (1.34).
    CaptureNudge(i32),
    /// `Captures.act(word)`: "open", "close", "toggle", "menu", ... (1.34).
    CaptureAct(String),
    /// `GuideMenu.share-drop(word)`: the Save gameplay dropdown, "open", "close" or "toggle" (1.34).
    ShareDrop(String),
    /// `GuideMenu.menu-close()`: B, a click beside it or another tab ends the open small menu (1.39).
    MenuClose,
    /// `Toasts.seen()`, `forget()`, `set-quiet(on)`: the list of what came by itself (1.49).
    Notices(notices::Ask),
    /// `Friends.key`, `select`, `set-tab`, `act`, `chat-room` (1.60).
    Friends(crate::friends::Asked),
}

pub type Events = Rc<RefCell<Vec<Ev>>>;

/// The numbers of a theme the overlay needs.
#[derive(Debug, Clone)]
pub struct ThemeCfg {
    /// The theme's folder (the one that holds `theme.toml`).
    pub dir: PathBuf,
    /// `@lco`: the widget library next to it.
    pub lib: PathBuf,
    /// Font files of the theme's `[[font]]`, absolute.
    pub fonts: Vec<PathBuf>,
    pub family: String,
    pub design: (f32, f32),
    pub tokens: toml::Table,
    pub motion: toml::Table,
    pub repeat_delay: Duration,
    pub repeat: Duration,
    /// The Theme API version the theme is written for (its `api`, "1.18"); "" when it names none.
    pub api: String,
    /// `[overlay] dim` (1.49): the host darkens what is behind the guide; `false`: the guide draws its own shade.
    pub dim: bool,
    /// `[overlay] cards` (1.49): the guide draws `GuideMenu.cards`.
    pub cards: bool,
    /// `[overlay] close_ms` (1.57): how long the guide takes to go; the wrapper waits so long before the game goes on.
    pub close_ms: u32,
    /// `[overlay.pictures]` (1.49): how large the guide draws each kind of picture, in pixels of the design.
    pub pictures: Sizes,
    /// `[guide]` (1.53): what the theme wants of the guide's rows.
    pub wishes: Wishes,
    /// `[notices]` (1.49): the theme has a list for what came by itself.
    pub notices: bool,
    /// `[friends]` (1.60): the guide draws the user's friends (`Friends`).
    pub friends: bool,
}

/// How long a guide takes to go when its theme says nothing (`[overlay] close_ms`), and the longest it may take.
pub const CLOSE_MS: u32 = 400;

impl ThemeCfg {
    /// The theme a `--style` file belongs to: the nearest folder above it with a `theme.toml`, and
    /// the library `lib` (`--lib`), else the one that lies with the theme: `<that>/../lib/lco` (NXE, in the
    /// source tree and in `shipped-nxe`) or `<that>/../lco` (the other themes, in `themes` and in `shipped-themes`).
    pub fn find(style: &Path, lib: Option<&Path>) -> Result<ThemeCfg, String> {
        let dir = style
            .ancestors()
            .skip(1)
            .find(|d| d.join("theme.toml").is_file())
            .ok_or_else(|| format!("no theme.toml above {}", style.display()))?
            .to_path_buf();
        let lib = lib
            .map(Path::to_path_buf)
            .into_iter()
            .chain([
                dir.join("../lib/lco"),
                dir.join("lib/lco"),
                dir.join("../lco"),
            ])
            .find(|l| l.join("api.slint").is_file())
            .ok_or_else(|| format!("no lib/lco/api.slint next to {}", dir.display()))?;
        let text = std::fs::read_to_string(dir.join("theme.toml")).map_err(|e| e.to_string())?;
        let t: toml::Table = text.parse().map_err(|e| format!("theme.toml: {e}"))?;
        let table = |k: &str| {
            t.get(k)
                .and_then(|v| v.as_table())
                .cloned()
                .unwrap_or_default()
        };
        let mut fonts = Vec::new();
        let mut family = String::from("sans-serif");
        if let Some(a) = t.get("font").and_then(|v| v.as_array()) {
            for f in a.iter().filter_map(|f| f.as_table()) {
                if let Some(file) = f.get("file").and_then(|v| v.as_str()) {
                    let p = dir.join(file);
                    if p.is_file() {
                        fonts.push(p);
                    }
                }
            }
            if let Some(n) = a
                .first()
                .and_then(|f| f.get("family"))
                .and_then(|v| v.as_str())
            {
                family = n.to_string();
            }
        }
        let design = table("design");
        let dim = |k: &str, d: f32| {
            design
                .get(k)
                .and_then(|v| v.as_integer())
                .map_or(d, |n| n as f32)
        };
        let overlay = table("overlay");
        let yes = |k: &str, d: bool| overlay.get(k).and_then(|v| v.as_bool()).unwrap_or(d);
        let input = table("input");
        let ms = |k: &str, d: u64| {
            Duration::from_millis(
                input
                    .get(k)
                    .and_then(|v| v.as_integer())
                    .map_or(d, |n| n.clamp(30, 5000) as u64),
            )
        };
        Ok(ThemeCfg {
            lib: lib.canonicalize().unwrap_or(lib),
            dir,
            fonts,
            family,
            // (as the console has them for a theme that does not say)
            design: (dim("width", 0.0), dim("height", 1080.0)),
            tokens: table("tokens"),
            motion: table("motion"),
            repeat_delay: ms("repeat_delay_ms", 400),
            repeat: ms("repeat_ms", 200),
            api: t
                .get("api")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            dim: yes("dim", true),
            cards: yes("cards", false),
            close_ms: overlay
                .get("close_ms")
                .and_then(|v| v.as_integer())
                .map_or(CLOSE_MS, |n| n.clamp(0, i64::from(CLOSE_MS)) as u32),
            pictures: Sizes::of_theme(&t),
            wishes: Wishes::of_theme(&t),
            notices: t.get("notices").is_some_and(|v| v.is_table()),
            friends: t
                .get("friends")
                .and_then(|v| v.as_table())
                .is_some_and(|f| f.get("guide").and_then(|v| v.as_bool()) != Some(false)),
        })
    }

    /// The theme is written for API `v` or later (a theme that names no version is not).
    pub fn api_at_least(&self, v: &str) -> bool {
        !self.api.is_empty()
            && lco_themes::vocab::version_cmp(&self.api, v) != std::cmp::Ordering::Less
    }

    /// One pixel of the design at a window of `w` x `h` (`Lco.px`).
    pub fn px(&self, w: f32, h: f32) -> f32 {
        let px = h / self.design.1;
        // a design without a width fits any
        if self.design.0 > 0.0 {
            px.min(w / self.design.0)
        } else {
            px
        }
    }
}

fn s(x: &str) -> Value {
    Value::String(SharedString::from(x))
}

fn st(f: Vec<(&str, Value)>) -> Value {
    Value::Struct(Struct::from_iter(
        f.into_iter().map(|(k, v)| (k.to_string(), v)),
    ))
}

fn model(v: Vec<Value>) -> Value {
    Value::Model(ModelRc::new(VecModel::from(v)))
}

fn num(n: f64) -> Value {
    Value::Number(n)
}

/// `#rrggbb` or `#rrggbbaa`.
fn color(hex: &str) -> Option<Value> {
    let h = hex.strip_prefix('#')?;
    if !(h.len() == 6 || h.len() == 8) || !h.is_ascii() {
        return None;
    }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    let a = if h.len() == 8 { p(6)? } else { 255 };
    Some(Value::Brush(slint::Brush::SolidColor(
        slint::Color::from_argb_u8(a, p(0)?, p(2)?, p(4)?),
    )))
}

/// The notice of the waiting overlay (a download of the web browser, its zoom) as the one
/// `Toasts` item, or none. Its id is not "notice": the theme keeps that one until dealt with.
/// `ToastItem.serial`: rises with every notice this process shows (the waiting overlay is one process per game).
fn next_serial() -> i32 {
    thread_local!(static SERIAL: std::cell::Cell<i32> = const { std::cell::Cell::new(0) });
    SERIAL.with(|c| {
        c.set(c.get().saturating_add(1));
        c.get()
    })
}

/// The members a battery has in the API (1.43), as `GuideRow` names them; in `Input` they follow "pad-".
pub fn battery_fields(
    battery: Option<lco_desktop::pad_battery::Battery>,
) -> [(&'static str, Value); 4] {
    let b = battery.as_ref();
    [
        ("battery", num(b.map_or(-1.0, |b| f64::from(b.number())))),
        ("battery-bars", num(b.map_or(-1.0, |b| f64::from(b.bars())))),
        ("battery-text", s(&b.map(|b| b.short()).unwrap_or_default())),
        ("charging", Value::Bool(b.is_some_and(|b| b.charging))),
    ]
}

/// The pad in use: its battery (1.43) and which one it is for a picture (1.44).
pub fn set_pad(ui: &ComponentInstance, pad: Option<&lco_desktop::pad_battery::PadSeen>) {
    for (k, v) in battery_fields(pad.and_then(|p| p.battery)) {
        set(ui, "Input", &format!("pad-{k}"), v);
    }
    set(
        ui,
        "Input",
        "pad-model",
        s(pad.map_or("", |p| p.model.as_str())),
    );
}

pub fn set_notice(ui: &ComponentInstance, n: Option<&guide::Notice>, picture: Option<Image>) {
    let items = n
        .map(|n| {
            vec![st(vec![
                ("id", s("browser")),
                ("text", s(&n.text)),
                ("icon", s(&n.icon)),
                ("kind", s(&n.kind)),
                ("ms", num(f64::from(n.ms))),
                ("progress", num(-1.0)),
                ("action-label", s("")),
                ("shown", s(&lco_core::ui_words::toast_shown(&n.text, -1.0))),
                ("serial", num(f64::from(next_serial()))),
                (
                    "pinned",
                    Value::Bool(lco_core::ui_words::toast_pinned("browser")),
                ),
                ("head", s(&n.head)),
                ("has-picture", Value::Bool(picture.is_some())),
                ("picture", Value::Image(picture.unwrap_or_default())),
                ("when-text", s("")),
                ("action", s("")),
                ("key", s("")),
                (
                    "battery-bars",
                    num(n.charge.map_or(-1.0, |c| f64::from(c.bars))),
                ),
                (
                    "charging",
                    Value::Bool(n.charge.is_some_and(|c| c.charging)),
                ),
            ])]
        })
        .unwrap_or_default();
    set(ui, "Toasts", "items", model(items));
}

/// One row of `Toasts.history` (1.49), with the words for when it came.
pub fn told_value(t: &notices::Told, when: &str, picture: Option<Image>) -> Value {
    st(vec![
        ("id", s(&t.id)),
        ("text", s(&t.text)),
        ("icon", s("")),
        ("kind", s(&t.kind)),
        ("ms", num(0.0)),
        ("progress", num(-1.0)),
        ("action-label", s("")),
        ("shown", s(&t.text)),
        ("serial", num(0.0)),
        ("pinned", Value::Bool(false)),
        ("head", s(&t.head)),
        ("has-picture", Value::Bool(picture.is_some())),
        ("picture", Value::Image(picture.unwrap_or_default())),
        ("when-text", s(when)),
        ("action", s(&t.action)),
        ("key", s(&t.key)),
        ("battery-bars", num(-1.0)),
        ("charging", Value::Bool(false)),
    ])
}

/// `Toasts.history`, `unseen` and `quiet` (1.49).
pub fn set_told(ui: &ComponentInstance, list: Vec<Value>, unseen: usize, quiet: bool) {
    set(ui, "Toasts", "history", model(list));
    set(ui, "Toasts", "unseen", num(unseen as f64));
    set(ui, "Toasts", "quiet", Value::Bool(quiet));
}

pub(crate) fn set(ui: &ComponentInstance, global: &str, prop: &str, v: Value) {
    if let Err(e) = ui.set_global_property(global, prop, v) {
        tracing::debug!("overlay: {global}.{prop}: {e:?}");
    }
}

/// Tokens whose number is a length in design pixels (the host multiplies them by `Lco.px`).
const LENGTHS: &[&str] = &[
    "radius",
    "radius-panel",
    "radius-button",
    "radius-pill",
    "ring-width",
    "line-width",
    "shadow-blur",
    "shadow-y",
    "font-size",
];

/// The look: `Lco`, `Motion`, `Tokens`, `Params`, `Nav`, `Clock`, and the callbacks of `Lco`. Once,
/// when the window has its size.
pub fn seed_static(ui: &ComponentInstance, cfg: &ThemeCfg, w: f32, h: f32) {
    let px = cfg.px(w, h);
    set(ui, "Lco", "screen-w", num(w as f64));
    set(ui, "Lco", "screen-h", num(h as f64));
    set(ui, "Lco", "design-width", num(cfg.design.0 as f64));
    set(ui, "Lco", "design-height", num(cfg.design.1 as f64));
    set(ui, "Lco", "scale", num((h / 1080.0) as f64));
    set(ui, "Lco", "overlay", Value::Bool(true));
    set(ui, "Lco", "locale", s("en"));
    set(
        ui,
        "Lco",
        "api-major",
        num(lco_themes::vocab::API_MAJOR as f64),
    );
    set(
        ui,
        "Lco",
        "api-minor",
        num(lco_themes::vocab::API_MINOR as f64),
    );
    set(ui, "Lco", "starting", Value::Bool(false));
    set(ui, "Lco", "revision", num(1.0));
    set(ui, "Lco", "preview", Value::Bool(false));
    if cfg.friends {
        // (their names are drawn turned, before anything else of them is there)
        let names = TABS.iter().map(|t| s(&t.label())).collect();
        set(ui, "Friends", "tabs", model(names));
    }

    let family = cfg.family.clone();
    let _ = ui.set_global_callback("Lco", "tr", |a| a.first().cloned().unwrap_or(Value::Void));
    let icons = cfg.dir.join("icons");
    let cache: RefCell<HashMap<String, Image>> = RefCell::default();
    let _ = ui.set_global_callback("Lco", "icon", move |a| {
        let Some(Value::String(n)) = a.first() else {
            return Value::Image(Image::default());
        };
        let mut c = cache.borrow_mut();
        let img = c.entry(n.to_string()).or_insert_with(|| {
            Image::load_from_path(&icons.join(format!("{n}.svg"))).unwrap_or_default()
        });
        Value::Image(img.clone())
    });
    let _ = ui.set_global_callback("Lco", "asset", |_| Value::Image(Image::default()));
    let _ = ui.set_global_callback("Lco", "asset-source", |_| s(""));
    let fam = family.clone();
    let _ = ui.set_global_callback("Lco", "font", move |_| s(&fam));
    // the one feature this process has is the overlay itself (the NXE console lists it too)
    let _ = ui.set_global_callback("Lco", "has", |a| {
        Value::Bool(matches!(a.first(), Some(Value::String(f)) if f.as_str() == "overlay"))
    });
    set(ui, "Lco", "features", model(vec![s("overlay")]));
    set(ui, "Lco", "returning", Value::Bool(false));
    // 1.9: no button is held; the pad's battery follows when the console's file was read (`set_pad`)
    set(ui, "Input", "down", s(""));
    // the console plays it (the overlay has no audio)
    let _ = ui.set_global_callback("Lco", "sound", |a| {
        if let Some(Value::String(slot)) = a.first() {
            crate::sound::play(slot);
        }
        Value::Void
    });
    let _ = ui.set_global_callback("Lco", "token-color", |_| color("#888888").unwrap());
    let _ = ui.set_global_callback("Lco", "log", |_| Value::Void);

    // [motion]: the times and the curves as designed (Motion.scale and Motion.reduced are the user's, set by `set_motion`)
    for (k, v) in &cfg.motion {
        let k = k.replace('_', "-");
        match v {
            toml::Value::Integer(n) => set(ui, "Motion", &k, num(*n as f64)),
            toml::Value::String(t) => set(ui, "Motion", &k, s(t)),
            _ => {}
        }
    }
    // [tokens]
    for (k, v) in &cfg.tokens {
        let value = match v {
            toml::Value::String(t) if t.starts_with('#') => color(t),
            toml::Value::String(t) if k == "font" || k == "font-title" => {
                Some(s(if t.starts_with("slot:") { &family } else { t }))
            }
            toml::Value::String(t) => Some(s(t)),
            toml::Value::Integer(n) if LENGTHS.contains(&k.as_str()) => {
                Some(num(*n as f64 * px as f64))
            }
            toml::Value::Float(n) if LENGTHS.contains(&k.as_str()) => Some(num(*n * px as f64)),
            toml::Value::Integer(n) => Some(num(*n as f64)),
            toml::Value::Float(n) => Some(num(*n)),
            _ => None,
        };
        if let Some(v) = value {
            set(ui, "Tokens", k, v);
        }
    }
    // a theme without a font token still draws in its own family
    if !cfg.tokens.contains_key("font") {
        set(ui, "Tokens", "font", s(&family));
    }
    if !cfg.tokens.contains_key("font-title") {
        set(ui, "Tokens", "font-title", s(&family));
    }
    // no settings of the theme until the console's file was read ([`seed_params`])
    let _ = ui.set_global_callback("Params", "color-of", |_| color("#888888").unwrap());
    let _ = ui.set_global_callback("Params", "num-of", |_| num(0.0));
    let _ = ui.set_global_callback("Params", "flag-of", |_| Value::Bool(false));
    let _ = ui.set_global_callback("Params", "text-of", |_| s(""));
    // 1.10: no options to pick from, previews change nothing, no decks are made here
    let _ = ui.set_global_callback("Params", "options-of", |_| {
        Value::Model(ModelRc::from(Rc::new(VecModel::<Value>::default())))
    });
    let _ = ui.set_global_callback("Params", "preview", |_| Value::Void);
    let _ = ui.set_global_callback("Decks", "find", |_| num(0.0));
    set(ui, "Clock", "strength", num(0.0));
    set(ui, "Nav", "route", s(""));
    set(ui, "Nav", "layer", s("main-menu"));
}

/// `Nav.go(route, key)` as an event: the page of a game is a request, other routes are `Go`.
pub fn go_event(route: &str, key: &str) -> Ev {
    if route == "game" && !key.is_empty() {
        Ev::OpenGame(key.to_string())
    } else {
        Ev::Go(route.to_string())
    }
}

/// The callbacks of the guide that need an answer from the overlay: they queue an [`Ev`].
pub fn hook(ui: &ComponentInstance, events: &Events) {
    let arg = |a: &[Value], i: usize| match a.get(i) {
        Some(Value::String(t)) => t.to_string(),
        _ => String::new(),
    };
    let e = events.clone();
    let _ = ui.set_global_callback("Session", "launch", move |a| {
        e.borrow_mut().push(Ev::OpenGame(arg(a, 0)));
        Value::Void
    });
    let e = events.clone();
    let _ = ui.set_global_callback("Actions", "invoke", move |a| {
        let (id, mut key) = (arg(a, 0), arg(a, 1));
        if key.is_empty() {
            // 1.53: a row of the menu of the card at the foot is about the game of that card
            key = menu_game().unwrap_or_default();
        }
        // 1.49: the page of a game, from its card
        let ev = match id.as_str() {
            guide_cards::OPEN_GAME if !key.is_empty() => Ev::OpenGame(key),
            menu::GAME_MENU if !key.is_empty() => Ev::GameMenu(key),
            _ => Ev::Invoke(id),
        };
        e.borrow_mut().push(ev);
        Value::Void
    });
    // 1.35: a step of a hot row (a theme without the callback has no such row to step)
    let e = events.clone();
    let _ = ui.set_global_callback("GuideMenu", "nudge", move |a| {
        let dir = match a.get(1) {
            Some(Value::Number(n)) => *n as i32,
            _ => 0,
        };
        e.borrow_mut().push(Ev::Nudge(arg(a, 0), dir));
        Value::Void
    });
    let e = events.clone();
    let _ = ui.set_global_callback("Nav", "go", move |a| {
        e.borrow_mut().push(go_event(&arg(a, 0), &arg(a, 1)));
        Value::Void
    });
    let e = events.clone();
    let _ = ui.set_global_callback("Nav", "close-layer", move |_| {
        e.borrow_mut().push(Ev::CloseLayer);
        Value::Void
    });
    // 1.34: an older theme has neither global member, and setting the callback then fails quietly
    let e = events.clone();
    let _ = ui.set_global_callback("Captures", "nudge", move |a| {
        if let Some(Value::Number(n)) = a.first() {
            e.borrow_mut().push(Ev::CaptureNudge(*n as i32));
        }
        Value::Void
    });
    let e = events.clone();
    let _ = ui.set_global_callback("Captures", "act", move |a| {
        e.borrow_mut().push(Ev::CaptureAct(arg(a, 0)));
        Value::Void
    });
    let e = events.clone();
    let _ = ui.set_global_callback("GuideMenu", "share-drop", move |a| {
        e.borrow_mut().push(Ev::ShareDrop(arg(a, 0)));
        Value::Void
    });
    // 1.39
    let e = events.clone();
    let _ = ui.set_global_callback("GuideMenu", "menu-close", move |_| {
        e.borrow_mut().push(Ev::MenuClose);
        Value::Void
    });
    // 1.49
    for (cb, ask) in [
        ("seen", notices::Ask::Seen),
        ("forget", notices::Ask::Forget),
    ] {
        let e = events.clone();
        let _ = ui.set_global_callback("Toasts", cb, move |_| {
            e.borrow_mut().push(Ev::Notices(ask.clone()));
            Value::Void
        });
    }
    let e = events.clone();
    let _ = ui.set_global_callback("Toasts", "set-quiet", move |a| {
        let on = matches!(a.first(), Some(Value::Bool(true)));
        e.borrow_mut().push(Ev::Notices(notices::Ask::Quiet(on)));
        Value::Void
    });
    // 1.60
    for (cb, ask) in [
        ("key", Asked::Key as fn(String) -> Asked),
        ("act", Asked::Act),
    ] {
        let e = events.clone();
        let _ = ui.set_global_callback("Friends", cb, move |a| {
            e.borrow_mut().push(Ev::Friends(ask(arg(a, 0))));
            Value::Void
        });
    }
    for (cb, ask) in [
        ("select", Asked::Select as fn(i32) -> Asked),
        ("set-tab", Asked::Tab),
        ("chat-room", Asked::Room),
    ] {
        let e = events.clone();
        let _ = ui.set_global_callback("Friends", cb, move |a| {
            if let Some(Value::Number(n)) = a.first() {
                e.borrow_mut().push(Ev::Friends(ask(*n as i32)));
            }
            Value::Void
        });
    }
    let _ = ui.set_global_callback("Nav", "recall", |_| num(0.0));
    for cb in ["back", "open-layer", "remember", "step-root", "open-page"] {
        let _ = ui.set_global_callback("Nav", cb, |_| Value::Void);
    }
    for cb in ["stop", "focus-running", "cancel-launch"] {
        let _ = ui.set_global_callback("Session", cb, |_| Value::Void);
    }
    for cb in ["invoke-on", "open-sub", "close"] {
        let _ = ui.set_global_callback("Actions", cb, |_| Value::Void);
    }
}

// ---- rows

/// One row of `Actions.main` / `Actions.power`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub label: String,
    pub icon: String,
    pub group: &'static str,
    pub enabled: bool,
    pub hint: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rows {
    pub main: Vec<Row>,
    pub power: Vec<Row>,
}

/// The icon of a console row by its id (`nav.library` is `library`), when the theme has one.
fn icon_of(id: &str) -> &'static str {
    match id.strip_prefix("nav.").unwrap_or(id) {
        "home" => "home",
        "library" => "library",
        "search" => "search",
        "profile" | "figures" => "user",
        "themes" => "palette",
        "settings" => "settings",
        "extensions" => "extension",
        "controllers" | "controller-order" | "controller-settings" | "layout" => "pad",
        "friends" => "friends",
        "messages" => "message",
        _ => "",
    }
}

/// The rows of the guide over a game: the two session rows and the controller rows of
/// `guide::guide_rows(InGame, ..)`, then the rows the console put in the snapshot (greyed when the
/// console cannot be reached), and Restart / Shut down on the System tab (what the console says can be done to the computer, in a
/// guide with a menu for it). Without a snapshot the rows that need the console are simply not there. `cards`: the theme's guide has them.
pub fn build_rows(
    running: Option<&RunningFacts>,
    count: usize,
    snap: Option<&GuideSnapshot>,
    controllers: guide::ControllerFact,
    cards: bool,
) -> Rows {
    let facts = guide::GuideFacts {
        running: running.cloned(),
        running_count: count,
        console_reachable: snap.is_some(),
        layout_managed: true,
        controllers,
        cards,
        // (these rows come from the console, with the snapshot)
        friends: None,
    };
    let g = guide::guide_rows(guide::GuideContext::InGame, &facts);
    let mut main = Vec::new();
    for r in &g.session {
        main.push(Row {
            id: r.id.clone(),
            label: r.label.clone(),
            icon: r.icon.clone(),
            group: "main",
            enabled: r.enabled,
            hint: r.hint.clone().unwrap_or_default(),
        });
    }
    if let Some(sn) = snap {
        for r in sn.user_rows.iter().chain(&sn.settings_rows) {
            if main.iter().any(|m| m.id == r.id) {
                continue;
            }
            main.push(Row {
                id: r.id.clone(),
                label: r.label.clone(),
                icon: icon_of(&r.id).into(),
                group: "main",
                enabled: r.enabled && g.pages_enabled,
                hint: r.hint.clone(),
            });
        }
    }
    // the extras (the Controllers row) come after the console's rows: Home, Profile, Controllers
    for r in &g.extra {
        main.push(Row {
            id: r.id.clone(),
            label: r.label.clone(),
            icon: icon_of(&r.id).into(),
            group: "main",
            enabled: r.enabled,
            hint: r.reason.clone().unwrap_or_default(),
        });
    }
    let own = [
        ("power.restart", "Restart"),
        ("power.shutdown", "Shut down"),
    ];
    let power = |id: &str, label: &str, enabled| Row {
        id: id.into(),
        label: label.into(),
        icon: if id == "power.restart" {
            "restart"
        } else {
            "power"
        }
        .into(),
        group: "power",
        enabled,
        hint: String::new(),
    };
    let menu = WISHES.with_borrow(|w| w.power_menu);
    let power = match snap.and_then(|s| s.power_rows.as_ref()).filter(|_| menu) {
        Some(told) => told
            .iter()
            .map(|r| power(&r.id, &r.label, r.enabled))
            .collect(),
        None => own.map(|(id, label)| power(id, label, true)).into(),
    };
    Rows { main, power }
}

fn action(r: &Row) -> Value {
    st(vec![
        ("id", s(&r.id)),
        ("label", s(&r.label)),
        ("icon", s(&r.icon)),
        ("group", s(r.group)),
        ("enabled", Value::Bool(r.enabled)),
        ("hint", s(&r.hint)),
    ])
}

// ---- games

/// A game of the shelves, the thumbnail decoded.
pub struct Game {
    pub key: String,
    pub name: String,
    pub art: Option<Image>,
    /// the large one, for a theme that names its size (`[overlay.pictures] cover`), or the upright one; `None`: `art` stands for it
    pub cover: Option<Image>,
}

/// The file is a vector picture.
fn is_drawn(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
}

/// The widest side a thumbnail is kept at: the tiles are small, and decoded pixels are the
/// overlay's biggest memory.
const ART_SIDE: u32 = 512;

/// Decode a thumbnail (png, jpeg, webp) into a Slint image; `None` when it cannot be read.
///
/// A picture that is small enough is loaded by Slint from its path, which keeps it for the next one that asks (half a millisecond for a
/// thumbnail; it is decoded here and now, not when it is painted). The header is read to see that it is a picture and how big it is.
///
/// A drawn picture (svg: the icon of an app that runs) stays one: it is painted as large as it is shown.
pub fn load_art(path: &Path) -> Option<Image> {
    if is_drawn(path) {
        return Image::load_from_path(path).ok();
    }
    if let Ok((w, h)) = image::image_dimensions(path)
        && w.max(h) <= ART_SIDE
        && let Ok(img) = Image::load_from_path(path)
    {
        return Some(img);
    }
    let img = image::open(path).ok()?;
    let img = if img.width().max(img.height()) > ART_SIDE {
        img.thumbnail(ART_SIDE, ART_SIDE)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        rgba.as_raw(),
        rgba.width(),
        rgba.height(),
    );
    Some(Image::from_rgba8(buf))
}

/// The pictures of the guide, as large as the theme draws them when it says how large that is (`[overlay.pictures]`, 1.49), else as
/// they are.
#[derive(Debug, Clone, Default)]
pub struct Pictures {
    /// in pixels of the window
    pub sizes: Sizes,
    /// where the made ones are kept; `None`: nowhere, each is made where it is needed (a preview)
    pub store: Option<Store>,
}

impl Pictures {
    /// For the guide of `theme` in a window of `w` by `h` pixels.
    pub fn of(theme: Option<&ThemeCfg>, (w, h): (u32, u32), store: Option<Store>) -> Pictures {
        Pictures {
            sizes: theme
                .map(|t| t.pictures.at(t.px(w as f32, h as f32)))
                .unwrap_or_default(),
            store,
        }
    }

    /// The picture in the file `src`. One that has not been made in this size yet is made now (`wait`), or comes as it is.
    pub fn load(&self, src: &Path, size: Option<Size>, wait: bool) -> Option<Image> {
        let Some(size) = size else {
            return load_art(src);
        };
        let shape = self.sizes.game(size);
        let Some(store) = &self.store else {
            return drawn(src, shape);
        };
        let file = if wait {
            store.make(src, shape)
        } else {
            store.there(src, shape)
        };
        file.and_then(|f| Image::load_from_path(&f).ok())
            .or_else(|| load_art(src))
    }

    /// What the console did not make of the games' pictures (its window has another size) is made beside the loop, for the next time.
    pub fn make_tiles(&self, snap: &GuideSnapshot) {
        let Some(store) = self.store.clone() else {
            return;
        };
        let l: Vec<(PathBuf, Shape)> = snap
            .favourites
            .iter()
            .chain(&snap.recent)
            .flat_map(|g| {
                let large = g.cover.as_ref().or(g.thumbnail.as_ref());
                [
                    (g.thumbnail.as_ref(), self.sizes.tile),
                    (large, self.sizes.cover),
                ]
            })
            .filter_map(|(file, size)| Some((file?.clone(), self.sizes.game(size?))))
            .filter(|(t, s)| t.is_file() && store.there(t, *s).is_none())
            .collect();
        if l.is_empty() {
            return;
        }
        let _ = std::thread::Builder::new()
            .name("lco-tiles".into())
            .spawn(move || {
                for (t, shape) in l {
                    let _ = store.make(&t, shape);
                }
            });
    }
}

/// The picture of a person, so large, as a circle: made now and kept nowhere.
pub fn drawn_round(src: &Path, (w, h): Size) -> Option<Image> {
    let i = guide_pictures::circle(&guide_pictures::draw(src, Shape::Fill(w, h)).ok()?);
    let b = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(i.as_raw(), i.width(), i.height());
    Some(Image::from_rgba8(b))
}

/// The picture in the file `src` in this shape, made now and kept nowhere.
pub fn drawn(src: &Path, shape: Shape) -> Option<Image> {
    let i = guide_pictures::draw(src, shape).ok()?;
    let (w, h) = i.dimensions();
    let b = SharedPixelBuffer::<Rgb8Pixel>::clone_from_slice(i.as_raw(), w, h);
    Some(Image::from_rgb8(b))
}

/// Each thumbnail decoded once however many shelves it is on (an image is
/// shared, not copied).
pub fn games_cached(
    list: &[SnapGame],
    pics: &Pictures,
    cache: &mut std::collections::HashMap<(std::path::PathBuf, Option<Size>), Option<Image>>,
) -> Vec<Game> {
    let mut of = |file: Option<&Path>, size: Option<Size>| {
        let t = file?;
        cache
            .entry((t.to_path_buf(), size))
            .or_insert_with(|| pics.load(t, size, false))
            .clone()
    };
    let large = pics.sizes.cover;
    list.iter()
        .map(|g| Game {
            key: g.uuid.clone(),
            name: g.name.clone(),
            art: of(g.thumbnail.as_deref(), pics.sizes.tile),
            cover: match g.cover.as_deref() {
                Some(c) => of(Some(c), large),
                None => large.and_then(|c| of(g.thumbnail.as_deref(), Some(c))),
            },
        })
        .collect()
}

fn game_value(g: &Game) -> Value {
    let img = g.art.clone().unwrap_or_default();
    st(vec![
        ("key", s(&g.key)),
        ("name", s(&g.name)),
        ("slug", s(&g.key)),
        ("tile", Value::Image(img.clone())),
        ("cover", Value::Image(g.cover.clone().unwrap_or(img))),
        ("has-cover", Value::Bool(g.art.is_some())),
        ("tile-generated", Value::Bool(g.art.is_none())),
        ("installed", Value::Bool(true)),
        ("state", s("ready")),
    ])
}

/// A card of the guide (Theme API 1.49) with its two pictures.
pub fn card_value(c: &guide_cards::Card, art: Option<Image>, wide: Option<Image>) -> Value {
    st(vec![
        ("has-wide", Value::Bool(wide.is_some())),
        ("wide", Value::Image(wide.unwrap_or_default())),
        ("capture", s(&c.capture)),
        ("id", s(&c.id)),
        ("kind", s(&c.kind)),
        ("head", s(&c.head)),
        ("title", s(&c.title)),
        ("line", s(&c.line)),
        ("text", s(&c.text)),
        ("icon", s(&c.icon)),
        ("has-picture", Value::Bool(art.is_some())),
        ("picture", Value::Image(art.unwrap_or_default())),
        ("progress", num(c.progress as f64)),
        ("action", s(&c.action)),
        ("key", s(&c.key)),
        (
            "rows",
            model(
                c.rows
                    .iter()
                    .map(|r| {
                        action(&Row {
                            id: r.id.clone(),
                            label: r.label.clone(),
                            icon: r.icon.clone(),
                            group: "main",
                            enabled: true,
                            hint: String::new(),
                        })
                    })
                    .collect(),
            ),
        ),
    ])
}

/// The data of the guide: rows, shelves, the person, the clock. The console's snapshot may be
/// missing (the game's own rows still show).
pub struct Data {
    pub rows: Rows,
    pub favourites: Vec<Game>,
    pub recent: Vec<Game>,
    pub profile: String,
    /// the picture beside the name, from the console's avatar
    pub portrait: Option<Image>,
    pub running: Option<RunningFacts>,
    /// the picture of the game that runs, from the console's snapshot (its own picture of it, else a shelf): its file
    pub running_file: Option<PathBuf>,
    /// the wide picture of the game that runs, when the console told one (`GuideMenu.foot`)
    pub running_wide: Option<PathBuf>,
    /// and as it stands beside the question whether to quit it
    pub running_art: Option<Image>,
    /// and in the lists' size, for `Session.primary` (1.49)
    pub running_tile: Option<Image>,
    /// how long it has been running (the overlay's own scan knows)
    pub running_for: Option<Duration>,
    /// how many pads the overlay reads: the guide shows the pad's sign when there is one, as the console does
    pub pads: usize,
    /// the user's motion setting, from the console's snapshot
    pub motion: guide::GuideMotion,
    /// 1.49: what the user has set in the theme, from the console's file
    pub params: guide_params::Set,
    /// 1.49: the theme's guide has cards
    pub cards: bool,
}

/// The running game of the overlay. The overlay scans `/proc` without the library, so a Steam game
/// there has no library id and may have only a placeholder name; the console's snapshot knows the
/// game by its library id and name. The snapshot's game is used when it is the scanned game (same
/// uuid; `key` is the console's stable id, so it only matches a plain id) or when the scan found
/// only a placeholder; else the
/// scan's own game; with no scan result (another user, a sandbox) the snapshot's.
pub fn running_facts(
    scan: Option<&lco_core::tracker::RunningGame>,
    key: Option<&str>,
    snap: Option<&GuideSnapshot>,
) -> Option<RunningFacts> {
    let theirs = snap.and_then(|s| s.running.as_ref());
    let Some(g) = scan else {
        return theirs.cloned();
    };
    theirs
        .filter(|r| {
            key == Some(r.id.as_str())
                || (!r.uuid.is_empty() && r.uuid == g.uuid)
                || (g.game_id.is_none() && lco_core::steam_names::is_placeholder(&g.name))
        })
        .cloned()
        .or_else(|| Some(RunningFacts::of(g)))
}

/// What runs is an app, not a game.
pub(crate) fn is_app(r: &RunningFacts) -> bool {
    r.kind() == lco_core::guide::SUBJECT_APP
}

/// The picture of the running game `r`: the one the console made for it when the snapshot's
/// running game is this one, else a shelf game of the same id, else (a Steam game that is on no
/// shelf) the one the console made for the newest such game, else Steam's own cached cover.
fn running_art(r: &RunningFacts, snap: &GuideSnapshot) -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let roots = home
        .map(|h| lco_core::steam_names::roots(&h))
        .unwrap_or_default();
    running_art_in(r, snap, &roots)
}

/// [`running_art`] with the Steam folders given.
fn running_art_in(
    r: &RunningFacts,
    snap: &GuideSnapshot,
    roots: &[std::path::PathBuf],
) -> Option<PathBuf> {
    // a file that is no picture does not count
    let good = |p: &Path| {
        let is = (is_drawn(p) && p.is_file()) || image::image_dimensions(p).is_ok();
        is.then(|| p.to_path_buf())
    };
    if snap
        .running
        .as_ref()
        .is_some_and(|k| k.id == r.id || (!k.uuid.is_empty() && k.uuid == r.uuid))
        && let Some(p) = snap.running_thumbnail.as_deref().and_then(good)
    {
        return Some(p);
    }
    let shelf = snap
        .favourites
        .iter()
        .chain(snap.recent.iter())
        .find(|g| (g.id == r.id || g.uuid == r.id) && g.thumbnail.is_some())
        .and_then(|g| good(g.thumbnail.as_deref()?));
    if shelf.is_some() {
        return shelf;
    }
    // a Steam game with no library entry: the console names its picture after the game's uuid
    let appid = lco_core::steam_names::appid_of_uuid(&r.uuid)?;
    snap.running_thumbnail
        .as_deref()
        .filter(|t| t.file_stem().is_some_and(|f| *f == *r.uuid))
        .and_then(good)
        .or_else(|| good(&lco_core::steam_names::cover_in(roots, appid)?))
}

impl Data {
    pub fn new(
        running: Option<RunningFacts>,
        count: usize,
        snap: Option<&GuideSnapshot>,
        pics: &Pictures,
        cards: bool,
    ) -> Data {
        let mut cache = std::collections::HashMap::new();
        let file = running.as_ref().and_then(|r| running_art(r, snap?));
        // an icon has empty corners, which a picture made in the theme's size would lose
        let icon = running.as_ref().is_some_and(is_app);
        let of = |size| {
            let f = file.as_deref()?;
            if icon {
                load_art(f)
            } else {
                pics.load(f, size, true)
            }
        };
        let wide = running.as_ref().zip(snap).and_then(|(r, s)| {
            let theirs = s.running.as_ref()?;
            let same = theirs.id == r.id || (!r.uuid.is_empty() && theirs.uuid == r.uuid);
            s.running_wide.clone().filter(|_| same)
        });
        Data {
            running_wide: wide,
            running_art: of(pics.sizes.ask),
            running_tile: of(pics.sizes.tile),
            rows: build_rows(running.as_ref(), count, snap, Default::default(), cards),
            favourites: snap
                .map(|s| games_cached(&s.favourites, pics, &mut cache))
                .unwrap_or_default(),
            recent: snap
                .map(|s| games_cached(&s.recent, pics, &mut cache))
                .unwrap_or_default(),
            profile: snap.map_or_else(String::new, |s| s.profile_name.clone()),
            portrait: snap.and_then(|s| s.portrait.as_deref()).and_then(load_art),
            running_file: file,
            running_for: None,
            running,
            pads: count,
            motion: snap.map(|s| s.motion).unwrap_or_default(),
            params: Default::default(),
            cards,
        }
    }

    /// The rows again for what InputPlumber answered since (same ids in the same order, so the
    /// guide's cursor stays on its row).
    pub fn set_controllers(&mut self, snap: Option<&GuideSnapshot>, c: guide::ControllerFact) {
        self.rows = build_rows(self.running.as_ref(), self.pads, snap, c, self.cards);
    }
}

/// The motion the guide runs at: the user's setting, or none (`calm`: the escape hatch `LCO_OVERLAY_CALM=1` for a slow machine).
pub fn motion_for(m: guide::GuideMotion, calm: bool) -> guide::GuideMotion {
    let scale = if calm { 0.0 } else { m.effective() };
    guide::GuideMotion {
        scale,
        reduced: scale <= 0.0,
    }
}

/// Whether the environment asks for no motion in the guide.
pub fn calm_env() -> bool {
    std::env::var_os("LCO_OVERLAY_CALM").is_some_and(|v| !v.is_empty() && v != "0")
}

/// `Motion.scale` and `Motion.reduced`, as the console sets them from the user's setting.
pub fn set_motion(ui: &ComponentInstance, m: guide::GuideMotion) {
    let m = motion_for(m, calm_env());
    set(ui, "Motion", "scale", num(m.scale as f64));
    set(ui, "Motion", "reduced", Value::Bool(m.reduced));
}

/// `Actions.main` and `Actions.power` from the rows of `d`.
pub fn seed_rows(ui: &ComponentInstance, d: &Data) {
    write_rows(ui, d);
    refresh_guide_menu(ui);
}

fn write_rows(ui: &ComponentInstance, d: &Data) {
    set(
        ui,
        "Actions",
        "main",
        model(d.rows.main.iter().map(action).collect()),
    );
    set(
        ui,
        "Actions",
        "power",
        model(d.rows.power.iter().map(action).collect()),
    );
}

fn items(v: Option<Value>) -> Vec<Value> {
    match v {
        Some(Value::Model(m)) => m.iter().collect(),
        _ => Vec::new(),
    }
}

fn str_of(v: &Value, k: &str) -> String {
    match v {
        Value::Struct(t) => match t.get_field(k) {
            Some(Value::String(x)) => x.to_string(),
            _ => String::new(),
        },
        _ => String::new(),
    }
}

thread_local! {
    /// 1.35: what the hot rows of the guide show (`set_hot`); nothing until the overlay knows it.
    static HOT: std::cell::Cell<lco_core::hot::State> = const { std::cell::Cell::new(lco_core::hot::State {
        volume: None,
        brightness: None,
        game: lco_core::hot::GameSound::NoGame,
        mangohud: lco_core::hot::Hud::Absent,
        presentmon: lco_core::hot::Hud::Absent,
    }) };
    /// 1.39: the theme draws the small menu of a row (`set_menus`), so the System tab has one row for the volume and the
    /// brightness.
    static MENUS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// 1.39: the small menu that is open, of those [`menu::opens`] knows ("" for none).
    static OPEN: std::cell::Cell<&'static str> = const { std::cell::Cell::new("") };
    /// The ids of the rows of whichever small menu is open.
    static IN_MENU: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// 1.53: what the theme wants of the guide's rows (`set_menus`).
    static WISHES: RefCell<Wishes> = RefCell::default();
    /// 1.53: the card at the foot (`set_foot`).
    static FOOT: RefCell<Card> = RefCell::default();
}

/// The theme draws `GuideMenu.menu-items` (1.39) or not, and what it wants of the rows (1.53); said before the first
/// `refresh_guide_menu`.
pub fn set_menus(draws: bool, wishes: &Wishes) {
    MENUS.set(draws);
    OPEN.set("");
    WISHES.set(wishes.clone());
    FOOT.take();
}

/// A on what opens a small menu ("Volume and brightness"; 1.53: "Power", the card at the foot): it opens, or closes again.
/// False: `id` is none of them.
pub fn menu_press(ui: &ComponentInstance, id: &str) -> bool {
    let Some(id) = menu::opens(id) else {
        return false;
    };
    OPEN.set(if OPEN.get() == id { "" } else { id });
    write_menu(ui);
    true
}

/// Close it; true when one was open.
pub fn menu_close(ui: &ComponentInstance) -> bool {
    let was = !OPEN.replace("").is_empty();
    if was {
        write_menu(ui);
    }
    was
}

/// The game the open small menu is about: the one of the card at the foot, while the menu of that card is open.
fn menu_game() -> Option<String> {
    (OPEN.get() == lco_core::hot::CARD).then(|| FOOT.with_borrow(|c| c.key.clone()))
}

/// `GuideMenu.foot` (1.53): `card` as this theme has it, with its pictures.
pub fn set_foot(ui: &ComponentInstance, card: Card, picture: Option<Image>, wide: Option<Image>) {
    set(ui, "GuideMenu", "foot", card_value(&card, picture, wide));
    FOOT.set(card);
    if OPEN.get() == lco_core::hot::CARD {
        write_menu(ui);
    }
}

/// `card` as this guide has it: with the menu of its game where the theme wants that one.
pub fn wished_foot(card: Card) -> Card {
    WISHES.with_borrow(|w| w.foot(card, &HOT.get()))
}

/// `Lco.overlay`: this guide stands over a game (the preview may say that it does not).
fn over_a_game(ui: &ComponentInstance) -> bool {
    matches!(
        ui.get_global_property("Lco", "overlay"),
        Ok(Value::Bool(true))
    )
}

/// The rows of the small menu `id` as they are now.
fn own_rows(ui: &ComponentInstance, id: &str) -> Vec<Value> {
    let hot = HOT.get();
    let rows: Vec<Value> = match id {
        lco_core::hot::LEVELS => lco_core::hot::system_rows(&hot)
            .iter()
            .map(|r| hot_action(r, true))
            .collect(),
        menu::POWER_MENU => {
            let power = items(ui.get_global_property("Actions", "power").ok());
            menu::power_menu(&Words::of(&power).facts(), over_a_game(ui))
                .into_iter()
                .map(|i| power[i].clone())
                .collect()
        }
        lco_core::hot::CARD => FOOT
            .with_borrow(|c| menu::card_menu(c, &hot))
            .iter()
            .map(|r| match r {
                CardRow::Hot(r) => hot_action(r, true),
                CardRow::Do(id, label) => own_row(id, label, "main"),
            })
            .collect(),
        _ => Vec::new(),
    };
    rows.iter()
        .filter(|r| WISHES.with_borrow(|w| w.has(&str_of(r, "id"))))
        .map(guide_row)
        .collect()
}

/// A row the host makes itself.
fn own_row(id: &str, label: &str, group: &str) -> Value {
    st(vec![
        ("id", s(id)),
        ("label", s(label)),
        ("icon", s("")),
        ("group", s(group)),
        ("enabled", Value::Bool(true)),
        ("hint", s("")),
        (
            "has-submenu",
            Value::Bool(group == lco_core::hot::MENU_GROUP),
        ),
    ])
}

/// A row as the guide shows it, in a tab and in a small menu: with its sign, the icon blank where the guide shows a place of the app without one, and called
/// what the theme calls it.
fn guide_row(r: &Value) -> Value {
    let Value::Struct(a) = r else {
        return r.clone();
    };
    let mut a = a.clone();
    let (id, group, hint) = (str_of(r, "id"), str_of(r, "group"), str_of(r, "hint"));
    a.set_field("sign".into(), s(menu::sign(&id)));
    if let Some(name) = WISHES.with_borrow(|w| w.name(&id)) {
        a.set_field("label".into(), s(&name));
    }
    if menu::blank_icon(&group, &id, &hint) {
        a.set_field("icon".into(), s(""));
    }
    Value::Struct(a)
}

/// What the sort needs to know of rows.
struct Words(Vec<(String, String, String, bool)>);

impl Words {
    fn of(l: &[Value]) -> Words {
        let quit = |r: &Value| matches!(r, Value::Struct(t) if t.get_field("quit") == Some(&Value::Bool(true)));
        Words(
            l.iter()
                .map(|r| {
                    let word = |f: &str| str_of(r, f);
                    (word("id"), word("group"), word("hint"), quit(r))
                })
                .collect(),
        )
    }

    fn facts(&self) -> Vec<Fact<'_>> {
        self.0
            .iter()
            .map(|(id, group, hint, quit)| Fact {
                id,
                group,
                hint,
                quit: *quit,
            })
            .collect()
    }
}

/// A small menu of a row is open (1.39), whichever it is.
pub fn small_menu_open(ui: &ComponentInstance) -> bool {
    matches!(ui.get_global_property("GuideMenu", "menu-id"), Ok(Value::String(id)) if !id.is_empty())
}

/// `GuideMenu.menu-id` and `menu-items` (1.39) from what is open: the lengths of Save gameplay (`set_share` wrote them),
/// else the rows of the guide's own ([`menu::opens`]).
fn write_menu(ui: &ComponentInstance) {
    let own = own_rows(ui, OPEN.get());
    if own.is_empty() || !MENUS.get() {
        OPEN.set("");
    }
    let share = matches!(
        ui.get_global_property("GuideMenu", "share-open"),
        Ok(Value::Bool(true))
    );
    let id = menu::menu_id(false, share, OPEN.get());
    let list = match (share, id) {
        (true, _) => items(ui.get_global_property("GuideMenu", "share-options").ok()),
        (false, "") => Vec::new(),
        _ => own,
    };
    IN_MENU.set(list.iter().map(|r| str_of(r, "id")).collect());
    set(ui, "GuideMenu", "menu-items", model(list));
    set(ui, "GuideMenu", "menu-id", s(id));
}

/// The hot rows of the guide (Theme API 1.35) show `state` from now on: the lists are written again.
pub fn set_hot(ui: &ComponentInstance, state: lco_core::hot::State) {
    HOT.set(state);
    refresh_guide_menu(ui);
}

/// A hot row as an `ActionItem`: the value as words in `hint`, the meter in `level`. `in_menu`: a row of the small menu (1.39).
fn hot_action(r: &lco_core::hot::Row, in_menu: bool) -> Value {
    st(vec![
        ("id", s(r.id)),
        ("label", s(&r.label)),
        ("icon", s("")),
        ("group", s(r.group())),
        ("enabled", Value::Bool(r.enabled)),
        ("checked", Value::Bool(r.checked(in_menu))),
        ("has-submenu", Value::Bool(r.opens())),
        ("hint", s(&r.hint)),
        (
            "glyph",
            s(if r.switch {
                lco_core::hot::SWITCH_GLYPH
            } else {
                ""
            }),
        ),
        ("level", num(f64::from(r.level))),
    ])
}

/// `GuideMenu` (Theme API 1.21): the guide's lists, sorted from `Actions.main` and `Actions.power` as they stand in `ui`
/// (and `Lco.overlay`), with the tab names and texts. Called after each write of the rows or the profile.
pub fn refresh_guide_menu(ui: &ComponentInstance) {
    let overlay = over_a_game(ui);
    let main = items(ui.get_global_property("Actions", "main").ok());
    let power = items(ui.get_global_property("Actions", "power").ok());
    // 1.35: with the hot rows (above Settings; the game's volume after the game's own rows)
    let hot = HOT.get();
    let (hot_player, hot_system) = (
        lco_core::hot::player_rows(&hot),
        WISHES.with_borrow(|w| w.system_top(&hot, MENUS.get())),
    );
    let (mt, pt) = (Words::of(&main), Words::of(&power));
    let l = WISHES.with_borrow(|w| {
        // (over a game the card at the foot is always the one of that game)
        let rows = HotRows::of(&hot, MENUS.get(), true, w);
        menu::arrange(&mt.facts(), &pt.facts(), overlay, &rows, w)
    });
    let row = |sl: Slot| -> Value {
        guide_row(&match sl {
            Slot::HotPlayer(i) => hot_action(&hot_player[i], false),
            Slot::HotSystem(i) => hot_action(&hot_system[i], false),
            Slot::Main(i) => main[i].clone(),
            Slot::Power(i) => power[i].clone(),
            Slot::Quick => own_row(menu::QUICK, &menu::quick_label(), "quick"),
            Slot::PowerMenu => own_row(
                menu::POWER_MENU,
                &menu::power_label(),
                lco_core::hot::MENU_GROUP,
            ),
        })
    };
    for (prop, list) in [
        ("player", &l.player),
        ("controllers", &l.controllers),
        ("system", &l.system),
    ] {
        set(
            ui,
            "GuideMenu",
            prop,
            model(list.iter().map(|x| row(*x)).collect()),
        );
    }
    let strings = |v: Vec<String>| model(v.iter().map(|t| s(t)).collect());
    let name = match ui.get_global_property("Profile", "name") {
        Ok(Value::String(n)) => n.to_string(),
        _ => String::new(),
    };
    let title = match ui.get_global_property("Library", "view-title") {
        Ok(Value::String(n)) => n.to_string(),
        _ => String::new(),
    };
    let tabs = menu::tabs(&name);
    set(ui, "GuideMenu", "tabs", strings(tabs.clone()));
    // 1.25: the sixth tab is there when the Share rows are (`set_share`)
    let shared = matches!(ui.get_global_property("GuideMenu", "share-name"), Ok(Value::String(n)) if !n.is_empty());
    set(
        ui,
        "GuideMenu",
        "all-tabs",
        strings(lco_core::share::all_tabs(&tabs, shared)),
    );
    set(ui, "GuideMenu", "empty", strings(menu::empty_texts()));
    // 1.27: the tabs by kind (Share before System over a game that has Share rows)
    set(
        ui,
        "GuideMenu",
        "tab-list",
        strings(menu::tab_list(&name, shared)),
    );
    set(
        ui,
        "GuideMenu",
        "tab-kinds",
        strings(
            menu::tab_kinds(shared)
                .iter()
                .map(|k| k.to_string())
                .collect(),
        ),
    );
    set(
        ui,
        "GuideMenu",
        "tab-empty",
        strings(menu::tab_empty(shared)),
    );
    // 1.29: the tab the guide opens on, the player's
    set(
        ui,
        "GuideMenu",
        "tab-start",
        Value::Number(
            menu::tab_kinds(shared)
                .iter()
                .position(|k| *k == "player")
                .unwrap_or(0) as f64,
        ),
    );
    set(ui, "GuideMenu", "quick-head", s(&menu::quick_label()));
    let shelves = menu::shelves(&title)
        .iter()
        .map(|(label, icon)| st(vec![("label", s(label)), ("icon", s(icon))]))
        .collect();
    set(ui, "GuideMenu", "shelves", model(shelves));
    set(
        ui,
        "GuideMenu",
        "shelf-empty",
        strings(menu::shelf_empty_texts()),
    );
    // 1.39: the open menu shows the same values
    write_menu(ui);
}

/// One row of `GuideMenu.share` or `share-options`; `share.save` alone opens more rows.
fn share_row(r: &lco_core::share::Row) -> Value {
    st(vec![
        ("id", s(&r.id)),
        ("label", s(&r.label)),
        ("icon", s("")),
        ("group", s("share")),
        ("enabled", Value::Bool(r.enabled)),
        ("hint", s(&r.hint)),
        (
            "has-submenu",
            Value::Bool(r.id == lco_core::share::SAVE_ROW),
        ),
        ("sign", s(lco_core::guide_menu::sign(&r.id))),
    ])
}

/// `GuideMenu.share`, `share-name` and `all-tabs` (Theme API 1.25), and the Save gameplay dropdown `share-open` and
/// `share-options` (1.34, empty while it is closed). No rows = no tab.
pub fn set_share(ui: &ComponentInstance, menu: &lco_core::share::Menu, open: bool) {
    let open = open && !menu.options.is_empty();
    set(
        ui,
        "GuideMenu",
        "share",
        model(menu.top.iter().map(share_row).collect()),
    );
    let options = if open {
        menu.options.iter().map(share_row).collect()
    } else {
        Vec::new()
    };
    set(ui, "GuideMenu", "share-options", model(options));
    set(ui, "GuideMenu", "share-open", Value::Bool(open));
    write_menu(ui);
    set(
        ui,
        "GuideMenu",
        "share-name",
        s(if menu.top.is_empty() {
            ""
        } else {
            lco_core::share::TAB_NAME
        }),
    );
    refresh_guide_menu(ui);
}

/// A slint picture of straight RGBA; a size that does not fit the bytes gives the blank picture. One with nothing
/// see-through in it (a frame of a clip, a screenshot) becomes RGB: the software renderer then writes its pixels as they
/// are and skips what lies under them, which is most of what a frame of a big clip costs.
fn rgba_image(rgba: &[u8], (w, h): (u32, u32)) -> Image {
    if w == 0 || h == 0 || rgba.len() != w as usize * h as usize * 4 {
        return Image::default();
    }
    let px = rgba.as_chunks::<4>().0;
    if px.iter().fold(u8::MAX, |a, p| a & p[3]) != u8::MAX {
        return Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
            rgba, w, h,
        ));
    }
    let mut buf = SharedPixelBuffer::<Rgb8Pixel>::new(w, h);
    for (d, p) in buf.make_mut_slice().iter_mut().zip(px) {
        *d = Rgb8Pixel::new(p[0], p[1], p[2]);
    }
    Image::from_rgb8(buf)
}

/// The writer of the `Captures` global (1.34). It keeps the thumbnails it made into pictures, so each is copied once
/// however often the strip is written; one per window.
#[derive(Default)]
pub struct CapturesWriter {
    thumbs: Vec<(Arc<Pixels>, Image)>,
    strip: Option<(Arc<Pixels>, Image)>,
}

impl CapturesWriter {
    fn thumb(&self, p: &Arc<Pixels>) -> Option<Image> {
        let found = self.thumbs.iter().find(|t| Arc::ptr_eq(&t.0, p));
        found.map(|t| t.1.clone())
    }

    /// Every member of `Captures` from the view; `picture` is [`lco_core::share_tab::ShareTab::picture`].
    pub fn write(
        &mut self,
        ui: &ComponentInstance,
        v: &View,
        picture: Option<(&[u8], (u32, u32))>,
    ) {
        let mut kept = Vec::new();
        let items: Vec<Value> = v
            .items
            .iter()
            .map(|i| {
                let thumb = i.thumb.as_ref().map(|p| {
                    let img = self
                        .thumb(p)
                        .unwrap_or_else(|| rgba_image(&p.rgba, (p.w, p.h)));
                    kept.push((p.clone(), img.clone()));
                    img
                });
                st(vec![
                    ("id", s(&i.id)),
                    ("kind", s(i.kind)),
                    ("title", s(&i.title)),
                    ("line", s(&i.line)),
                    ("has-thumb", Value::Bool(thumb.is_some())),
                    ("thumb", Value::Image(thumb.unwrap_or_default())),
                    ("length-text", s(&i.length_text)),
                    ("when-text", s(&i.when_text)),
                ])
            })
            .collect();
        self.thumbs = kept;
        set(ui, "Captures", "count", num(items.len() as f64));
        set(ui, "Captures", "items", model(items));
        set(ui, "Captures", "empty-text", s(&v.empty_text));
        set(ui, "Captures", "cursor", num(v.cursor as f64));
        set(ui, "Captures", "preview-id", s(&v.preview_id));
        set(ui, "Captures", "preview-note", s(&v.preview_note));
        let family = match ui.get_global_property("Input", "pad-family") {
            Ok(Value::String(f)) => f.to_string(),
            _ => String::new(),
        };
        let hints = v
            .preview_hints
            .iter()
            .map(|(g, l)| {
                st(vec![
                    ("glyph", s(g)),
                    ("label", s(l)),
                    ("enabled", Value::Bool(true)),
                    ("face", s(lco_core::ui_words::hint_face(&family, g))),
                ])
            })
            .collect();
        set(ui, "Captures", "preview-hints", model(hints));
        set(ui, "Captures", "menu-title", s(&v.menu_title));
        let rows = v
            .menu
            .iter()
            .map(|r| {
                st(vec![
                    ("id", s(r.id)),
                    ("label", s(&lco_core::ui_words::tr(r.label))),
                    ("icon", s("")),
                    ("group", s("main")),
                    ("enabled", Value::Bool(true)),
                    ("danger", Value::Bool(r.id == "delete")),
                    ("hint", s(&lco_core::ui_words::tr(r.hint))),
                ])
            })
            .collect();
        set(ui, "Captures", "menu", model(rows));
        set(ui, "Captures", "menu-open", Value::Bool(v.menu_open));
        // the filmstrip of a clip that is trimmed (1.46): made into a picture once
        let strip = v.trim.strip.as_ref().map(|p| match &self.strip {
            Some((old, img)) if Arc::ptr_eq(old, p) => img.clone(),
            _ => rgba_image(&p.rgba, (p.w, p.h)),
        });
        self.strip = v.trim.strip.clone().zip(strip.clone());
        set(
            ui,
            "Captures",
            "trim-has-strip",
            Value::Bool(strip.is_some()),
        );
        set(
            ui,
            "Captures",
            "trim-strip",
            Value::Image(strip.unwrap_or_default()),
        );
        self.moved(ui, v, picture);
    }

    /// Only the moving part: a new frame, the time, the state. The lists stay as they are, so a theme's strip is not
    /// built again for every frame of a playing clip.
    pub fn moved(&self, ui: &ComponentInstance, v: &View, picture: Option<(&[u8], (u32, u32))>) {
        // until there is a frame the poster stands in: the thumbnail of the grown card
        let image = match picture {
            Some((rgba, size)) => Some(rgba_image(rgba, size)),
            None => v
                .items
                .iter()
                .find(|i| i.id == v.preview_id)
                .and_then(|i| i.thumb.as_ref())
                .and_then(|p| self.thumb(p)),
        };
        set(
            ui,
            "Captures",
            "preview-has-image",
            Value::Bool(image.is_some()),
        );
        set(
            ui,
            "Captures",
            "preview-image",
            Value::Image(image.unwrap_or_default()),
        );
        set(ui, "Captures", "preview-state", s(v.preview_state));
        set(
            ui,
            "Captures",
            "preview-progress",
            num(f64::from(v.preview_progress)),
        );
        set(ui, "Captures", "preview-time-text", s(&v.preview_time_text));
        // 1.49
        for (member, on) in [
            ("preview-at-start", v.preview_at_start),
            ("preview-at-end", v.preview_at_end),
        ] {
            set(ui, "Captures", member, Value::Bool(on));
        }
        let t = &v.trim;
        set(ui, "Captures", "trim-from", num(f64::from(t.from)));
        set(ui, "Captures", "trim-to", num(f64::from(t.to)));
        set(ui, "Captures", "trim-start-text", s(&t.start_text));
        set(ui, "Captures", "trim-title", s(&t.title));
        set(ui, "Captures", "trim-end-text", s(&t.end_text));
        set(ui, "Captures", "trim-state", s(t.state));
    }
}

/// 1.49: `Params.text(key)` and its kin say what the user has set in the theme, as they do in the console. A console that tells
/// nothing (an older one, or NXE's own look, whose guide asks for none) leaves them as [`seed_static`] has them.
pub fn seed_params(ui: &ComponentInstance, all: &guide_params::Set) {
    set(ui, "Params", "font-scale", num(all.font_scale));
    let params = &all.values;
    if params.is_empty() {
        return;
    }
    let answer = |f: &str, say: fn(Option<&str>) -> Value| {
        let of = params.clone();
        let _ = ui.set_global_callback("Params", f, move |a| {
            say(match a.first() {
                Some(Value::String(k)) => of.get(k.as_str()).map(String::as_str),
                _ => None,
            })
        });
    };
    answer("text-of", |v| s(v.unwrap_or_default()));
    answer("flag-of", |v| Value::Bool(v == Some("true")));
    answer("num-of", |v| {
        num(v.and_then(|v| v.parse().ok()).unwrap_or(0.0))
    });
    answer("color-of", |v| {
        v.and_then(color)
            .unwrap_or_else(|| Value::Brush(slint::Color::default().into()))
    });
    // whoever has asked before asks again
    let Ok(Value::Number(n)) = ui.get_global_property("Params", "revision") else {
        return;
    };
    set(ui, "Params", "revision", num(n + 1.0));
}

pub fn seed_data(ui: &ComponentInstance, d: &Data, time: &str, date: &str) {
    seed_params(ui, &d.params);
    write_rows(ui, d);
    set(
        ui,
        "Library",
        "favourites",
        model(d.favourites.iter().map(game_value).collect()),
    );
    let recent: Vec<Value> = d.recent.iter().map(game_value).collect();
    set(ui, "Library", "recent", model(recent.clone()));
    set(ui, "Library", "games", model(recent));
    set(ui, "Library", "view-title", s(""));
    let name = if d.profile.is_empty() {
        "Player"
    } else {
        &d.profile
    };
    let initial = name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default();
    set(ui, "Profile", "name", s(name));
    set(ui, "Profile", "initial", s(&initial));
    set(
        ui,
        "Profile",
        "has-picture",
        Value::Bool(d.portrait.is_some()),
    );
    if let Some(p) = &d.portrait {
        set(ui, "Profile", "picture", Value::Image(p.clone()));
    }
    // the same name for a theme that shows it from System (`seed_guide` then makes the clock a 12-hour one)
    set(ui, "System", "user-name", s(name));
    set(ui, "System", "user-initial", s(&initial));
    set(ui, "System", "clock-24h", Value::Bool(true));
    set(ui, "System", "time-text", s(time));
    set(ui, "System", "date-text", s(date));
    set(ui, "Input", "pad-connected", Value::Bool(d.pads > 0));
    if let Some(r) = &d.running {
        let info = st(vec![
            ("key", s(&r.id)),
            ("name", s(&r.name)),
            // 1.49: its picture, and since when it runs
            (
                "tile",
                Value::Image(d.running_tile.clone().unwrap_or_default()),
            ),
            ("tile-generated", Value::Bool(d.running_tile.is_none())),
            ("state", s("running")),
            (
                "uptime-text",
                s(&d.running_for.map_or_else(String::new, |t| {
                    lco_core::ui_words::uptime_text(t.as_secs() as i64)
                })),
            ),
            ("can-stop", Value::Bool(r.can_stop)),
            ("steam", Value::Bool(!r.can_stop)),
        ]);
        set(ui, "Session", "has-running", Value::Bool(true));
        set(ui, "Session", "running", model(vec![info.clone()]));
        set(ui, "Session", "primary", info);
    } else {
        set(ui, "Session", "has-running", Value::Bool(false));
        set(ui, "Session", "running", model(vec![]));
    }
    refresh_guide_menu(ui);
}

/// `Actions.main` as the console would push it again: `(id, label)` rows, all enabled.
pub fn set_main(ui: &ComponentInstance, rows: &[(&str, &str)]) {
    let v = rows
        .iter()
        .map(|(id, label)| {
            action(&Row {
                id: id.to_string(),
                label: label.to_string(),
                icon: icon_of(id).into(),
                group: "main",
                enabled: true,
                hint: String::new(),
            })
        })
        .collect();
    set(ui, "Actions", "main", model(v));
    refresh_guide_menu(ui);
}

/// `Actions.power` replaced by these `(id, label, quit)` rows (`quit`: the row the host flags as the one that
/// ends the console). For tests of a theme that reads the flag.
pub fn set_power(ui: &ComponentInstance, rows: &[(&str, &str, bool)]) {
    let v = rows
        .iter()
        .map(|(id, label, quit)| {
            let Value::Struct(mut a) = action(&Row {
                id: id.to_string(),
                label: label.to_string(),
                icon: icon_of(id).into(),
                group: "power",
                enabled: true,
                hint: String::new(),
            }) else {
                unreachable!("action is a struct")
            };
            a.set_field("quit".into(), Value::Bool(*quit));
            Value::Struct(a)
        })
        .collect();
    set(ui, "Actions", "power", model(v));
    refresh_guide_menu(ui);
}

/// `System`'s battery and network (Theme API 1.57).
pub fn set_machine(ui: &ComponentInstance, m: &lco_desktop::machine::Machine) {
    set(ui, "System", "battery-pct", num(f64::from(m.battery_pct)));
    set(ui, "System", "charging", Value::Bool(m.charging));
    set(ui, "System", "net-ok", Value::Bool(m.net_ok()));
    set(ui, "System", "net-kind", s(m.net_kind));
    set(ui, "System", "net-level", num(f64::from(m.net_level)));
}

pub fn set_time(ui: &ComponentInstance, time: &str) {
    set(ui, "System", "time-text", s(time));
}

/// `Input.hints`: the line of prompts under the panel. Glyphs: "a" "b" "x" "y" "lb" "rb" "lb+rb" "lt+rt".
pub fn set_hints(ui: &ComponentInstance, hints: &[(String, String)]) {
    let family = match ui.get_global_property("Input", "pad-family") {
        Ok(Value::String(f)) => f.to_string(),
        _ => String::new(),
    };
    let v = hints
        .iter()
        .map(|(g, l)| {
            st(vec![
                ("glyph", s(g)),
                ("label", s(l)),
                ("enabled", Value::Bool(true)),
                ("face", s(lco_core::ui_words::hint_face(&family, g))),
            ])
        })
        .collect();
    set(ui, "Input", "hints", model(v));
}

pub fn set_family(ui: &ComponentInstance, family: &str) {
    set(ui, "Input", "pad-family", s(family));
    // the letters on the prompts' discs follow the family
    if let Ok(Value::Model(m)) = ui.get_global_property("Input", "hints") {
        let now: Vec<Value> = (0..m.row_count())
            .filter_map(|i| m.row_data(i))
            .map(|h| match h {
                Value::Struct(mut t) => {
                    let g = match t.get_field("glyph") {
                        Some(Value::String(g)) => g.to_string(),
                        _ => String::new(),
                    };
                    t.set_field("face".into(), s(lco_core::ui_words::hint_face(family, &g)));
                    Value::Struct(t)
                }
                o => o,
            })
            .collect();
        set(ui, "Input", "hints", model(now));
    }
    set(ui, "Input", "glyph-set", s(family));
}

/// The look of the prompts (`Input.pad-family`): the host-set values are xbox, playstation,
/// playstation-swapped, nintendo and universal. It is the look of the pad that last produced input
/// (`last_path` is its evdev node, matched with `Pad::dev_nodes`), else of the first pad with a
/// choice of its own (the Nintendo layout, universal glyphs), else `fallback` (what the evdev
/// reader knows of the last pad: Sony or not).
pub fn family_for(
    pads: &[lco_desktop::inputplumber::Pad],
    layouts: &lco_desktop::layout::Layouts,
    saved: &lco_desktop::inputplumber::Saved,
    last_path: Option<&str>,
    fallback: &str,
) -> String {
    let last = last_path.and_then(|n| {
        pads.iter()
            .find(|p| p.dev_nodes.iter().any(|d| d == n))
            .map(|p| p.path.as_str())
    });
    let choice = |p: &lco_desktop::inputplumber::Pad| {
        layouts.global.opts_for(&p.key).is_some()
            || saved.pad(&p.key).is_some_and(|x| x.universal_glyphs)
    };
    match lco_desktop::inputplumber::family_pad(pads, last, choice) {
        Some(p) => lco_desktop::inputplumber::prompt_family(
            p,
            layouts.global.opts_for(&p.key),
            saved.pad(&p.key),
        )
        .to_string(),
        None => fallback.to_string(),
    }
}

/// The prompts of the top level of the guide while the bar is on the row `id`: a hot row (1.35) that can be stepped
/// now has its own (one that cannot, a game with no sound yet, is a plain dim row).
pub fn row_hints(id: &str) -> Vec<(String, String)> {
    let hot = HOT.get();
    let words = |p: &[(&str, &str)]| {
        p.iter()
            .map(|(g, l)| (g.to_string(), l.to_string()))
            .collect()
    };
    // 1.39: a row of an open menu (`cur-id` says it): a value, a length of Save gameplay
    if IN_MENU.with_borrow(|l| l.iter().any(|x| x == id)) {
        return words(&lco_core::hot::menu_prompts(&hot, id));
    }
    let live = menu::opens(id).is_some()
        || lco_core::hot::system_rows(&hot)
            .iter()
            .chain(&lco_core::hot::player_rows(&hot))
            .any(|r| r.id == id && r.enabled);
    match lco_core::hot::prompts(id).filter(|_| live) {
        Some(p) => words(&p),
        None => top_hints(),
    }
}

/// The prompts of the top level of the guide.
pub fn top_hints() -> Vec<(String, String)> {
    [
        ("a", "Select"),
        ("b", "Back"),
        ("x", "Search"),
        ("y", "Home"),
    ]
    .map(|(g, l)| (g.to_string(), l.to_string()))
    .to_vec()
}

#[cfg(test)]
#[path = "globals_tests.rs"]
mod tests;
