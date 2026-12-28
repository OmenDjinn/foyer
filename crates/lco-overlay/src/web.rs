//! The web browser's bar in the guide overlay (Theme API 1.18, the global `Browser`): the console
//! opens the overlay on it when Start is pressed over the browser (Y until 1.20). Back, Forward, Reload or Stop, Home and
//! the address in the top line, the tabs under it, and the console's keyboard for the address or for a
//! field of the page.
//!
//! The browser's state comes from the console's file ([`bar::state_path`], read again while the bar is
//! up) and goes to the theme in `Browser`; the theme draws the bar, keeps its cursor and calls
//! `Browser`'s callbacks. Here they are decided ([`Model::call`]: what cannot be done now is refused)
//! and what was asked for goes to the console on the sound socket ([`crate::sound::send_web`]), which
//! passes it to the browser's helper. The keyboard is the console's (`keyboard.slint` through the
//! `TextEntry` global); its callbacks come back here.
//! SPDX-License-Identifier: GPL-3.0-only
use crate::pad::Act;
use crate::style::Style;
use lco_core::apps::BROWSER_HOME;
use lco_core::browser::bar;
use lco_core::browser::link::{Cmd, Edit, State, Tab};
use lco_core::osk::{self, Entry};
use slint_interpreter::{SharedString, Struct, Value};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How often the browser's state is read again while the bar is up.
pub const READ_EVERY: Duration = Duration::from_millis(150);
/// The keyboard's owners: the address, or the field of the page that has the focus.
pub const OWNER_ADDRESS: &str = "web-address";
pub const OWNER_PAGE: &str = "web-page";
/// Said in place of the tabs while the browser does not answer.
pub const NOT_ANSWERING: &str =
    "The browser is not answering. Close it from the guide and open it again.";
/// `Nav.layer` while the bar is up, and while the keyboard is over it.
pub const LAYER: &str = "browser";
pub const LAYER_TYPING: &str = "text-entry";
/// `Nav.zone` on a tab (X closes it).
pub const ZONE_TAB: &str = "browser-tab";

/// What a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Nothing to hear.
    Nothing,
    /// A button was taken.
    Took,
    /// It cannot be done now.
    Refused,
    /// The keyboard came up.
    Typing,
    /// The overlay closes, back to the browser.
    Close,
}

/// A callback of `Browser`, as the theme called it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    Go(String),
    Back,
    Forward,
    Reload,
    Stop,
    Home,
    TabNew,
    TabSelect(String),
    TabClose(String),
    EditUrl,
    TypeInPage,
    Close,
    /// Zoom in (1), out (-1) or back to 100 % (0).
    Zoom(i32),
}

/// The field of the page the keyboard types into. Each key acts there at once; the keyboard shows
/// the same text, as far as it is known.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PageField {
    /// A password field: the keyboard shows dots, and starts empty (its text is never sent).
    pub secret: bool,
    /// It takes more than one line: Enter adds one, and Done only closes.
    pub multiline: bool,
}

/// The dot a password's chars are shown as.
pub const DOT: char = '\u{2022}';

/// The bar, without the window.
#[derive(Debug, Default)]
pub struct Model {
    /// The browser as the console last wrote it (`connected` false: it does not answer).
    pub state: State,
    /// The text being typed, while the keyboard is up.
    pub entry: Option<Entry>,
    /// What goes to the browser.
    pub out: Vec<Cmd>,
    /// While the keyboard types into the page: its field.
    pub field: Option<PageField>,
}

impl Model {
    /// The bar as it opens; `keys`: on the keyboard at once, over the field of the page that was
    /// clicked (the bar alone is what Y opens).
    pub fn open(state: Option<State>, keys: bool) -> Model {
        let mut m = Model::default();
        m.take(state);
        if keys && m.state.connected {
            m.type_in_page();
        }
        m
    }

    /// The keyboard over the page's field: its text and cursor as the page gave them.
    fn type_in_page(&mut self) {
        let f = self.state.field.clone().unwrap_or_default();
        let secret = f.secret || self.state.secret;
        let mut e = Entry::new(OWNER_PAGE, if secret { "" } else { &f.value });
        if !secret {
            e.cursor = f.caret.min(e.value.len());
        }
        self.entry = Some(e);
        self.field = Some(PageField {
            secret,
            multiline: f.multiline,
        });
    }

    /// The text the keyboard shows and the part before its cursor (dots for a password).
    pub fn shown(&self) -> Option<(String, String)> {
        let e = self.entry.as_ref()?;
        if self.field.is_some_and(|f| f.secret) {
            let dots = |n: usize| std::iter::repeat_n(DOT, n).collect::<String>();
            return Some((dots(e.value.len()), dots(e.cursor)));
        }
        Some((e.text(), e.before()))
    }

    /// The word on the keyboard's Done key ("" for the theme's own).
    pub fn done_label(&self) -> &'static str {
        match self.field {
            Some(f) if !f.multiline => "Enter",
            _ => "",
        }
    }

    /// A new state of the browser.
    pub fn take(&mut self, state: Option<State>) {
        self.state = state.unwrap_or_default();
    }

    fn active(&self) -> Option<&Tab> {
        self.state.active_tab()
    }

    /// Where the tab in front is in the tabs.
    pub fn active_index(&self) -> Option<usize> {
        self.state
            .tabs
            .iter()
            .position(|t| t.id == self.state.active)
    }

    /// The address shown: the active tab's.
    pub fn url(&self) -> &str {
        self.active().map_or("", |t| t.url.as_str())
    }

    /// The title over the bar: the active tab's, else its address.
    pub fn title(&self) -> &str {
        match self.active() {
            Some(t) if !t.title.trim().is_empty() => t.title.as_str(),
            Some(t) => t.url.as_str(),
            None => "",
        }
    }

    /// `Browser.secure`: "https" (a padlock), "http", "error" (the page failed) or "" (no web page).
    pub fn secure(&self) -> &'static str {
        match self.active() {
            Some(t) if t.error => "error",
            Some(t) if t.url.starts_with("https://") => "https",
            Some(t) if t.url.starts_with("http://") => "http",
            _ => "",
        }
    }

    pub fn can_back(&self) -> bool {
        self.active().is_some_and(|t| t.back)
    }

    pub fn can_forward(&self) -> bool {
        self.active().is_some_and(|t| t.forward)
    }

    /// Said in place of the tabs, or "".
    pub fn note(&self) -> &'static str {
        if self.state.connected {
            ""
        } else {
            NOT_ANSWERING
        }
    }

    /// The tab with this id (`BrowserTab.id`, as the theme gives it back).
    fn tab(&self, id: &str) -> Option<i64> {
        let id: i64 = id.trim().parse().ok()?;
        self.state.tabs.iter().any(|t| t.id == id).then_some(id)
    }

    /// LB or RB: the tab before or after the one in front comes to the front; the bar stays.
    pub fn turn(&mut self, act: Act) -> Step {
        let n = self.state.tabs.len();
        if !self.state.connected || n < 2 {
            return Step::Nothing;
        }
        let at = self.active_index().unwrap_or(0);
        let to = if act == Act::Lb {
            at.checked_sub(1)
        } else {
            (at + 1 < n).then_some(at + 1)
        };
        match to {
            Some(to) => {
                let id = self.state.tabs[to].id;
                self.state.active = id;
                self.out.push(Cmd::TabSelect { tab: id });
                Step::Took
            }
            None => Step::Refused,
        }
    }

    /// A callback of `Browser`: what is asked for goes out, or it is refused.
    pub fn call(&mut self, c: Call) -> Step {
        if c == Call::Close {
            return Step::Close;
        }
        if !self.state.connected {
            return Step::Refused;
        }
        match c {
            Call::Back if self.can_back() => self.out.push(Cmd::Back),
            Call::Forward if self.can_forward() => self.out.push(Cmd::Forward),
            Call::Back | Call::Forward => return Step::Refused,
            Call::Reload => self.out.push(Cmd::Reload),
            Call::Stop => self.out.push(Cmd::Stop),
            Call::Home => self.out.push(Cmd::Go {
                url: BROWSER_HOME.to_string(),
            }),
            Call::Go(text) => {
                return match bar::address(&text) {
                    Some(url) => {
                        self.out.push(Cmd::Go { url });
                        Step::Close
                    }
                    None => Step::Refused,
                };
            }
            // New tab: where it goes is typed at once; Cancel leaves it on the browser's new tab page
            Call::TabNew => {
                self.out.push(Cmd::TabNew { url: None });
                self.entry = Some(Entry::new(OWNER_ADDRESS, ""));
                return Step::Typing;
            }
            Call::TabSelect(id) => {
                return match self.tab(&id) {
                    Some(tab) => {
                        self.out.push(Cmd::TabSelect { tab });
                        Step::Close
                    }
                    None => Step::Refused,
                };
            }
            Call::TabClose(id) => {
                let Some(tab) = self.tab(&id) else {
                    return Step::Refused;
                };
                self.close_tab(tab);
            }
            Call::EditUrl => {
                self.entry = Some(Entry::new(OWNER_ADDRESS, self.url()));
                return Step::Typing;
            }
            Call::TypeInPage => {
                self.type_in_page();
                return Step::Typing;
            }
            Call::Zoom(step) => self.out.push(Cmd::Zoom {
                step: step.signum(),
            }),
            Call::Close => return Step::Close,
        }
        Step::Took
    }

    /// The tab closes: the last one goes home and stays; another is gone at once (the next state says
    /// what is in front).
    fn close_tab(&mut self, id: i64) {
        self.out.push(Cmd::TabClose {
            tab: Some(id),
            home: Some(BROWSER_HOME.to_string()),
        });
        let n = self.state.tabs.len();
        let Some(at) = self.state.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        if n > 1 {
            self.state.tabs.remove(at);
            if self.state.active == id {
                self.state.active = self.state.tabs[at.min(n - 2)].id;
            }
        }
    }

    /// The hints for where the theme's cursor is (`Nav.zone`).
    pub fn hints(&self, zone: &str) -> Vec<(String, String)> {
        let typing = self.entry.is_some();
        let mut h: Vec<(&str, &str)> = if let Some(f) = self.field {
            // into the page: what is typed is there already; B only closes
            let start = if f.multiline { "Done" } else { "Enter" };
            vec![
                ("a", "Select"),
                ("b", "Close"),
                ("x", "Backspace"),
                ("y", "Space"),
                ("start", start),
            ]
        } else if typing {
            vec![
                ("a", "Select"),
                ("b", "Cancel"),
                ("x", "Backspace"),
                ("y", "Space"),
            ]
        } else if zone == ZONE_TAB {
            vec![("a", "Go to tab"), ("b", "Close"), ("x", "Close tab")]
        } else {
            vec![("a", "Select"), ("b", "Close")]
        };
        // LB and RB turn the tabs, as over the page (back and forward are the bar's own buttons):
        // only when there is another tab
        if !typing && self.state.connected {
            if self.state.tabs.len() > 1 {
                h.push(("lb+rb", "Tabs"));
            }
            // a field of the page has the focus: Start types into it
            if self.state.text {
                h.push(("start", "Keyboard"));
            }
            h.push(("l3", "Zoom out"));
            h.push(("r3", "Zoom in"));
        }
        h.into_iter()
            .map(|(g, l)| (g.to_string(), l.to_string()))
            .collect()
    }

    /// A key of the keyboard (`osk::Entry::press`'s names, "enter" and "done").
    pub fn key(&mut self, k: &str) -> Step {
        if k == "done" {
            return self.commit();
        }
        if self.field.is_some() {
            return self.page_key(k);
        }
        if let Some(e) = self.entry.as_mut() {
            e.press(k, bar::MAX_TYPED);
        }
        Step::Nothing
    }

    /// A key while typing into the page: it acts there at once, and on the text shown.
    fn page_key(&mut self, k: &str) -> Step {
        let multiline = self.field.is_some_and(|f| f.multiline);
        let Some(e) = self.entry.as_mut() else {
            return Step::Nothing;
        };
        let edit = |op| Some(Cmd::Edit { op });
        let cmd = match k {
            "space" => Some(Cmd::InsertText { text: " ".into() }),
            "backspace" => edit(Edit::Backspace),
            "delete" => edit(Edit::Delete),
            "left" => edit(Edit::Left),
            "right" => edit(Edit::Right),
            "clear" => edit(Edit::Clear),
            // Enter: a new line where the field takes one, else it is done
            "enter" if multiline => {
                e.value.insert(e.cursor.min(e.value.len()), '\n');
                e.cursor += 1;
                edit(Edit::Enter)
            }
            "enter" => return self.commit(),
            // the key's word has its case already
            k => k
                .strip_prefix("char:")
                .map(|t| Cmd::InsertText { text: t.to_owned() }),
        };
        if k != "enter" {
            e.press(k, usize::MAX);
        }
        self.out.extend(cmd);
        Step::Nothing
    }

    /// Text typed on a real keyboard, or pasted.
    pub fn typed(&mut self, t: &str) {
        let Some(e) = self.entry.as_mut() else {
            return;
        };
        if self.field.is_none() {
            e.type_text(t, bar::MAX_TYPED);
            return;
        }
        let text: String = t
            .chars()
            .filter(|c| !c.is_control())
            .take(bar::MAX_TYPED)
            .collect();
        if !text.is_empty() {
            e.type_text(&text, usize::MAX);
            self.out.push(Cmd::InsertText { text });
        }
    }

    /// The cursor moved by `d` (far: to an end). In the page as far as the text shown goes.
    pub fn move_cursor(&mut self, d: i64) {
        let Some(e) = self.entry.as_mut() else {
            return;
        };
        let was = e.cursor;
        e.move_by(d);
        if self.field.is_some() {
            let op = if e.cursor < was {
                Edit::Left
            } else {
                Edit::Right
            };
            let n = e.cursor.abs_diff(was);
            self.out.extend((0..n).map(|_| Cmd::Edit { op }));
        }
    }

    /// The keyboard's clear.
    pub fn clear(&mut self) {
        if self.field.is_some() {
            self.page_key("clear");
        } else if let Some(e) = self.entry.as_mut() {
            e.value.clear();
            e.cursor = 0;
        }
    }

    /// Done: the address is opened (words are searched for). Into the page, the text is there
    /// already: a one-line field gets Enter (a search, a sign-in), a text area nothing more.
    pub fn commit(&mut self) -> Step {
        let Some(e) = self.entry.take() else {
            return Step::Nothing;
        };
        if let Some(f) = self.field.take() {
            if !f.multiline {
                self.out.push(Cmd::Edit { op: Edit::Enter });
            }
            return Step::Close;
        }
        let text = e.text();
        match bar::address(&text) {
            Some(url) => {
                self.out.push(Cmd::Go { url });
                Step::Close
            }
            // nothing typed: back to the bar
            None => Step::Took,
        }
    }

    /// Cancel: from the address back to the bar; from a field of the page (what was typed stays
    /// there), the overlay closes.
    pub fn cancel(&mut self) -> Step {
        self.field = None;
        match self.entry.take() {
            Some(e) if e.owner == OWNER_PAGE => Step::Close,
            _ => Step::Took,
        }
    }
}

/// The theme's key for a press on the bar (the guide view's `key-*`); None: the host keeps it.
pub fn theme_key(a: Act) -> Option<&'static str> {
    Some(match a {
        Act::Up => "up",
        Act::Down => "down",
        Act::Left => "left",
        Act::Right => "right",
        Act::Accept => "activate",
        Act::X => "secondary",
        Act::Back => "back",
        _ => return None,
    })
}

/// What the window's callbacks said, taken in the overlay's loop.
#[derive(Debug, Clone, PartialEq)]
enum Ev {
    /// `Browser`'s callbacks, as the theme called them
    Call(Call),
    Key(String),
    Typed(String),
    Cursor(i64),
    Clear,
    Commit,
    Cancel,
}

/// The bar in the window.
pub struct Bar {
    pub model: Model,
    path: std::path::PathBuf,
    read_at: Instant,
    evs: Rc<RefCell<Vec<Ev>>>,
    /// the keyboard's rows as last put: its page and shift
    rows: Option<(&'static str, bool, bool)>,
    /// the keyboard's six side keys as last put: address, page, multiline, shift and the done label
    side: Option<(bool, &'static str, bool, bool, String)>,
    /// whether the keyboard was up when last shown
    was_typing: bool,
    /// the tabs as last put in `Browser.tabs` (a model set again is a change to the theme)
    tabs_put: TabsPut,
    /// `Nav.zone` and the typing the hints were last worded for
    hints_for: Option<(String, bool, bool)>,
    /// The last commands sent to the browser, the newest last (at most [`SENT_KEPT`]).
    pub sent: std::collections::VecDeque<Cmd>,
}

/// How many sent commands [`Bar::sent`] keeps.
const SENT_KEPT: usize = 16;

pub(crate) fn s(x: &str) -> Value {
    Value::String(SharedString::from(x))
}

pub(crate) fn st(f: Vec<(&str, Value)>) -> Value {
    Value::Struct(Struct::from_iter(
        f.into_iter().map(|(k, v)| (k.to_string(), v)),
    ))
}

pub(crate) fn model(v: Vec<Value>) -> Value {
    Value::Model(slint::ModelRc::new(slint::VecModel::from(v)))
}

pub(crate) fn put(ui: &Style, global: &str, prop: &str, v: Value) {
    if let Err(e) = ui.ui.set_global_property(global, prop, v) {
        tracing::debug!("overlay: {global}.{prop}: {e:?}");
    }
}

fn arg(a: &[Value]) -> String {
    match a.first() {
        Some(Value::String(t)) => t.to_string(),
        _ => String::new(),
    }
}

fn int_arg(a: &[Value]) -> i32 {
    match a.first() {
        Some(Value::Number(n)) if n.is_finite() => *n as i32,
        _ => 0,
    }
}

/// The tabs as last put in `Browser.tabs`: id, title, loading, audible, active.
type TabsPut = Option<Vec<(i64, String, bool, bool, bool)>>;

/// The browser's state in `Browser` (all but `open`, `strip` and `strip-held`); the tabs only when
/// they changed since `tabs_put`.
fn put_browser(ui: &Style, m: &Model, tabs_put: &mut TabsPut) {
    let b = |prop: &str, v: Value| put(ui, "Browser", prop, v);
    b("connected", Value::Bool(m.state.connected));
    b("url", s(m.url()));
    b("title", s(m.title()));
    let t = m.state.active_tab();
    b("loading", Value::Bool(t.is_some_and(|t| t.loading)));
    b(
        "progress",
        Value::Number(t.map_or(0.0, |t| f64::from(t.progress))),
    );
    b("secure", s(m.secure()));
    b("can-back", Value::Bool(m.can_back()));
    b("can-forward", Value::Bool(m.can_forward()));
    b("field", Value::Bool(m.state.connected && m.state.text));
    b("zoom", Value::Number(f64::from(m.state.zoom)));
    b("zoom-text", s(&lco_core::ui_words::zoom_text(m.state.zoom)));
    b("note", s(m.note()));
    // the tabs only when they changed: a model set again is news to the theme
    let shape: Vec<(i64, String, bool, bool, bool)> = m
        .state
        .tabs
        .iter()
        .map(|t| {
            let title = if t.title.trim().is_empty() {
                &t.url
            } else {
                &t.title
            };
            (
                t.id,
                title.clone(),
                t.loading,
                t.audible,
                t.id == m.state.active,
            )
        })
        .collect();
    if tabs_put.as_ref() != Some(&shape) {
        let tabs = m
            .state
            .tabs
            .iter()
            .zip(&shape)
            .map(|(t, (id, title, loading, audible, active))| {
                st(vec![
                    ("id", s(&id.to_string())),
                    ("title", s(title)),
                    ("url", s(&t.url)),
                    ("loading", Value::Bool(*loading)),
                    ("audible", Value::Bool(*audible)),
                    ("active", Value::Bool(*active)),
                ])
            })
            .collect();
        b("tabs", model(tabs));
        *tabs_put = Some(shape);
    }
    let active = m.active_index();
    b(
        "active",
        s(&active.map_or(String::new(), |_| m.state.active.to_string())),
    );
    b(
        "active-index",
        Value::Number(active.map_or(-1.0, |i| i as f64)),
    );
}

/// The tab strip over the browser while the overlay waits (API 1.20 `Browser.strip`): the tabs as
/// the console last wrote them, read again while it stands. It takes no input: the console turns
/// the tabs (Y held with LB or RB) and says what to show ([`lco_core::guide::Strip`]).
pub struct StripView {
    model: Model,
    path: std::path::PathBuf,
    read_at: Instant,
    tabs_put: TabsPut,
    on: bool,
}

impl Default for StripView {
    fn default() -> StripView {
        StripView::at(bar::state_path())
    }
}

impl StripView {
    /// A strip that reads the browser's state from `path`; down.
    pub fn at(path: std::path::PathBuf) -> StripView {
        StripView {
            model: Model::default(),
            path,
            read_at: Instant::now(),
            tabs_put: None,
            on: false,
        }
    }

    /// It stands.
    pub fn on(&self) -> bool {
        self.on
    }

    /// The strip as the console wants it: the state read at once when it comes up (or Y is
    /// pressed or let go: the tab in front may have changed).
    pub fn set(&mut self, ui: &Style, strip: lco_core::guide::Strip) {
        if strip.on {
            self.read(ui, true);
        }
        self.on = strip.on;
        put(ui, "Browser", "strip", Value::Bool(strip.on));
        put(
            ui,
            "Browser",
            "strip-held",
            Value::Bool(strip.on && strip.held),
        );
    }

    /// When the state is read next.
    pub fn next_read(&self) -> Instant {
        self.read_at + READ_EVERY
    }

    /// Read the browser's state again when it is time.
    pub fn tick(&mut self, ui: &Style) {
        if self.on && self.read_at.elapsed() >= READ_EVERY {
            self.read(ui, false);
        }
    }

    fn read(&mut self, ui: &Style, always: bool) {
        self.read_at = Instant::now();
        let st = bar::read_state(&self.path);
        if always || st.as_ref() != Some(&self.model.state) {
            self.model.take(st);
            put_browser(ui, &self.model, &mut self.tabs_put);
        }
    }
}

/// `Browser`'s callbacks and what each one asks for.
const CALLS: [(&str, fn(&[Value]) -> Call); 13] = [
    ("go", |a| Call::Go(arg(a))),
    ("back", |_| Call::Back),
    ("forward", |_| Call::Forward),
    ("reload", |_| Call::Reload),
    ("stop", |_| Call::Stop),
    ("home", |_| Call::Home),
    ("tab-new", |_| Call::TabNew),
    ("tab-select", |a| Call::TabSelect(arg(a))),
    ("tab-close", |a| Call::TabClose(arg(a))),
    ("edit-url", |_| Call::EditUrl),
    ("type-in-page", |_| Call::TypeInPage),
    ("close", |_| Call::Close),
    ("zoom-step", |a| Call::Zoom(int_arg(a))),
];

impl Bar {
    /// The bar over the browser: the state read now, the window's callbacks hooked, `Browser.open`.
    /// `keys`: the keyboard at once, over the page's field that was clicked.
    pub fn open(ui: &Style, path: std::path::PathBuf, keys: bool) -> Bar {
        let first = Model::open(bar::read_state(&path), keys);
        let evs: Rc<RefCell<Vec<Ev>>> = Rc::default();
        for (name, f) in CALLS {
            let q = evs.clone();
            if let Err(e) = ui.ui.set_global_callback("Browser", name, move |a| {
                q.borrow_mut().push(Ev::Call(f(a)));
                Value::Void
            }) {
                tracing::debug!("overlay: Browser.{name}: {e:?}");
            }
        }
        let hook = |name: &str, f: fn(&[Value]) -> Option<Ev>| {
            let q = evs.clone();
            let _ = ui.ui.set_global_callback("TextEntry", name, move |a| {
                if let Some(e) = f(a) {
                    q.borrow_mut().push(e);
                }
                Value::Void
            });
        };
        hook("press", |a| match a.first() {
            Some(Value::String(t)) => Some(Ev::Key(t.to_string())),
            _ => None,
        });
        hook("type", |a| match a.first() {
            Some(Value::String(t)) => Some(Ev::Typed(t.to_string())),
            _ => None,
        });
        hook("move-cursor", |a| match a.first() {
            Some(Value::Number(n)) => Some(Ev::Cursor(*n as i64)),
            _ => None,
        });
        hook("clear", |_| Some(Ev::Clear));
        hook("commit", |_| Some(Ev::Commit));
        hook("cancel", |_| Some(Ev::Cancel));
        // the bar shows no suggestions
        hook("pick-suggestion", |_| None);
        put(ui, "Input", "last-device", s("pad"));
        put(ui, "TextEntry", "title", s(""));
        put(
            ui,
            "TextEntry",
            "max-length",
            Value::Number(bar::MAX_TYPED as f64),
        );
        put(ui, "TextEntry", "suggestions", model(vec![]));
        let mut b = Bar {
            model: first,
            path,
            read_at: Instant::now(),
            evs,
            rows: None,
            side: None,
            was_typing: false,
            tabs_put: None,
            hints_for: None,
            sent: std::collections::VecDeque::new(),
        };
        b.show(ui);
        put(ui, "Browser", "open", Value::Bool(true));
        b
    }

    /// When the state is read next.
    pub fn next_read(&self) -> Instant {
        self.read_at + READ_EVERY
    }

    /// Read the browser's state again when it is time; the hints follow the theme's cursor.
    pub fn tick(&mut self, ui: &Style) {
        if self.read_at.elapsed() >= READ_EVERY {
            self.read_at = Instant::now();
            let st = bar::read_state(&self.path);
            if st.as_ref() != Some(&self.model.state) {
                self.model.take(st);
                self.show(ui);
                return;
            }
        }
        self.hints(ui);
    }

    /// A press of the pad. Some: the overlay closes with this code.
    pub fn act(&mut self, ui: &Style, act: Act, repeating: bool) -> Option<i32> {
        if act == Act::ComboHold {
            return Some(crate::EXIT_TO_CONSOLE);
        }
        if self.model.entry.is_some() {
            let step = self.keyboard(ui, act, repeating);
            return self.after(ui, step);
        }
        let step = match act {
            Act::Y | Act::ComboTap => Step::Close,
            // the tab before / after, as over the page (1.20; before, LT and RT turned them and LB
            // and RB went back and forward)
            Act::Lb | Act::Rb => self.model.turn(act),
            // over the page they click; the bar has no pointer
            Act::Lt | Act::Rt => Step::Nothing,
            // L3 / R3: the page smaller / bigger, as over the browser
            Act::Ls => self.model.call(Call::Zoom(-1)),
            Act::Rs => self.model.call(Call::Zoom(1)),
            // Start: the keyboard on the page's field that has the focus; else the bar closes, as
            // Start opened it (1.20)
            Act::Start if self.model.state.text => self.model.call(Call::TypeInPage),
            Act::Start => Step::Close,
            _ => {
                // the theme moves its cursor (and plays its own sound) or calls `Browser`'s callbacks
                if let Some(k) = theme_key(act) {
                    ui.key(k, repeating);
                }
                return self.events(ui);
            }
        };
        self.after(ui, step)
    }

    /// A press while the keyboard is up: the keyboard's own functions, as its page in the console does.
    fn keyboard(&mut self, ui: &Style, act: Act, repeating: bool) -> Step {
        let n = |v: f64| Value::Number(v);
        match act {
            Act::ComboTap => return Step::Close,
            Act::Left | Act::Right => {
                ui.call("kb-across", &[n(if act == Act::Left { -1.0 } else { 1.0 })])
            }
            Act::Up | Act::Down => ui.call(
                "kb-along",
                &[
                    n(if act == Act::Up { -1.0 } else { 1.0 }),
                    Value::Bool(repeating),
                ],
            ),
            Act::Accept => ui.call("kb-press", &[]),
            Act::X => {
                ui.call("kb-lit", &[n(1.0), n(0.0)]);
                self.model.key("backspace");
            }
            Act::Y => {
                ui.call("kb-lit", &[n(1.0), n(1.0)]);
                self.model.key("space");
            }
            Act::Lb | Act::Rb => {
                let right = act == Act::Rb;
                ui.call("kb-lit", &[n(if right { 3.0 } else { 2.0 }), n(0.0)]);
                self.model.key(if right { "right" } else { "left" });
            }
            // the side keys' own buttons, as the keyboard draws them: LT symbols, RT clear, L3
            // capitals, Start done
            Act::Lt => {
                ui.call("kb-lit", &[n(2.0), n(1.0)]);
                ui.call("kb-symbols", &[]);
            }
            Act::Rt => {
                ui.call("kb-lit", &[n(3.0), n(1.0)]);
                ui.call("kb-third", &[]);
            }
            Act::Ls => {
                ui.call("kb-lit", &[n(2.0), n(2.0)]);
                ui.call("kb-shift", &[]);
            }
            Act::Start => {
                ui.call("kb-lit", &[n(3.0), n(2.0)]);
                return self.model.commit();
            }
            Act::Back => {
                let back = matches!(
                    ui.ui.invoke("kb-from-suggestions", &[]),
                    Ok(Value::Bool(true))
                );
                if !back {
                    return self.model.cancel();
                }
            }
            _ => {}
        }
        Step::Nothing
    }

    /// The callbacks of the window since the last look. Some: the overlay closes with this code.
    pub fn events(&mut self, ui: &Style) -> Option<i32> {
        let mut leave = None;
        // a callback may call another (a step shows the bar again): take them until none are left
        loop {
            let evs: Vec<Ev> = self.evs.borrow_mut().drain(..).collect();
            if evs.is_empty() {
                break;
            }
            for e in evs {
                let step = match e {
                    // the keyboard is over the bar: what the bar still asks for is not taken
                    Ev::Call(c) if self.model.entry.is_some() && c != Call::Close => Step::Nothing,
                    Ev::Call(c) => self.model.call(c),
                    Ev::Key(k) => {
                        crate::sound::play("key");
                        self.model.key(&k)
                    }
                    Ev::Typed(t) => {
                        self.model.typed(&t);
                        Step::Nothing
                    }
                    Ev::Cursor(d) => {
                        self.model.move_cursor(d);
                        Step::Nothing
                    }
                    Ev::Clear => {
                        crate::sound::play("back-layer");
                        self.model.clear();
                        Step::Nothing
                    }
                    Ev::Commit => self.model.commit(),
                    Ev::Cancel => self.model.cancel(),
                };
                if let Some(code) = self.after(ui, step) {
                    leave = Some(code);
                    break;
                }
            }
            if leave.is_some() {
                self.evs.borrow_mut().clear();
                break;
            }
        }
        if leave.is_none() {
            self.hints(ui);
        }
        leave
    }

    /// Send what the model asked for, play the step's sound, show the bar again.
    fn after(&mut self, ui: &Style, step: Step) -> Option<i32> {
        for c in self.model.out.drain(..) {
            if !crate::sound::send_web(&c) {
                tracing::warn!("overlay: browser: {c:?} not sent");
            }
            if self.sent.len() == SENT_KEPT {
                self.sent.pop_front();
            }
            self.sent.push_back(c);
        }
        match step {
            Step::Took => crate::sound::play("accept"),
            Step::Typing => crate::sound::play("accept-layer"),
            Step::Refused => crate::sound::play("error"),
            Step::Nothing | Step::Close => {}
        }
        // closing: the bar stays as it is while the overlay fades
        if step == Step::Close {
            return Some(0);
        }
        self.show(ui);
        None
    }

    /// The hints, worded again when the theme's cursor went to another kind of item.
    fn hints(&mut self, ui: &Style) {
        let zone = match ui.ui.get_global_property("Nav", "zone") {
            Ok(Value::String(z)) => z.to_string(),
            _ => String::new(),
        };
        let m = &self.model;
        let turns = m.state.connected && m.state.tabs.len() > 1;
        let want = (zone, m.entry.is_some(), turns);
        if self.hints_for.as_ref() == Some(&want) {
            return;
        }
        crate::globals::set_hints(&ui.ui, &m.hints(&want.0));
        self.hints_for = Some(want);
    }

    /// Put the model in the window: `Browser`, `TextEntry` and `Nav.layer`.
    pub fn show(&mut self, ui: &Style) {
        put_browser(ui, &self.model, &mut self.tabs_put);
        let m = &self.model;
        let typing = m.entry.is_some();
        put(
            ui,
            "Nav",
            "layer",
            s(if typing { LAYER_TYPING } else { LAYER }),
        );
        if let Some(e) = &m.entry {
            let url = e.owner == OWNER_ADDRESS;
            let f = m.field.unwrap_or_default();
            put(ui, "TextEntry", "owner", s(&e.owner));
            put(
                ui,
                "TextEntry",
                "layout",
                s(if url { "url" } else { "text" }),
            );
            put(
                ui,
                "TextEntry",
                "hint",
                s(if url {
                    "Type an address, or words to search for."
                } else if f.secret {
                    "Each key goes into the password field as you type."
                } else {
                    "Each key goes into the page as you type."
                }),
            );
            put(
                ui,
                "TextEntry",
                "placeholder",
                s(if url { "Address or search" } else { "" }),
            );
            put(ui, "TextEntry", "error", s(""));
            let (value, before) = m.shown().unwrap_or_default();
            put(ui, "TextEntry", "cursor", Value::Number(e.cursor as f64));
            put(ui, "TextEntry", "before-cursor", s(&before));
            put(ui, "TextEntry", "value", s(&value));
            put(ui, "TextEntry", "secret", Value::Bool(f.secret));
            put(ui, "TextEntry", "multiline", Value::Bool(f.multiline));
            put(ui, "TextEntry", "done-label", s(m.done_label()));
            put(ui, "TextEntry", "shift", Value::Bool(e.shift));
            let want = (e.page, e.shift, url);
            if self.rows != Some(want) {
                self.rows = Some(want);
                let key = |k: &osk::Key| {
                    st(vec![
                        ("label", s(&k.label)),
                        ("action", s(&k.action)),
                        ("wide", Value::Number(f64::from(k.wide))),
                        ("kind", s(k.kind)),
                        ("enabled", Value::Bool(k.enabled)),
                        ("active", Value::Bool(k.active)),
                    ])
                };
                let all = osk::rows(e.page, e.shift, url);
                let rows: Vec<Value> = all
                    .iter()
                    .map(|r| st(vec![("keys", model(r.iter().map(key).collect()))]))
                    .collect();
                put(ui, "TextEntry", "keys", model(rows));
                // 1.21: the typing keys alone (only the keys of the rows, never the typed text)
                let grid = |g: Vec<Vec<osk::Key>>| -> Vec<Value> {
                    g.iter()
                        .map(|r| st(vec![("keys", model(r.iter().map(key).collect()))]))
                        .collect()
                };
                let pad = grid(pad_grid(e.page, e.shift, url));
                put(ui, "TextEntry", "pad-grid", model(pad));
                let typed = grid(type_grid(e.page, e.shift, url));
                put(ui, "TextEntry", "type-grid", model(typed));
                put(ui, "TextEntry", "page", s(e.page));
            }
            let want = (url, e.page, f.multiline, e.shift, m.done_label().to_owned());
            if self.side.as_ref() != Some(&want) {
                let key = |k: &osk::Key| {
                    st(vec![
                        ("label", s(&k.label)),
                        ("action", s(&k.action)),
                        ("wide", Value::Number(f64::from(k.wide))),
                        ("kind", s(k.kind)),
                        ("enabled", Value::Bool(k.enabled)),
                        ("active", Value::Bool(k.active)),
                    ])
                };
                let layout = if url { "url" } else { "text" };
                let keys = osk::side_keys(layout, e.page, f.multiline, e.shift, false, &want.4);
                put(
                    ui,
                    "TextEntry",
                    "side-keys",
                    model(keys.iter().map(key).collect()),
                );
                self.side = Some(want);
            }
        }
        put(ui, "TextEntry", "active", Value::Bool(typing));
        if typing && !self.was_typing {
            ui.call("kb-start", &[]);
        }
        self.was_typing = typing;
        self.hints(ui);
    }
}

/// `TextEntry.pad-grid` of the browser's keyboard: the typing keys, all of them on (every key goes into the page).
pub(crate) fn pad_grid(page: &'static str, shift: bool, url: bool) -> Vec<Vec<osk::Key>> {
    let layout = if url { "url" } else { "text" };
    osk::pad_grid(page, layout, shift, &osk::rows(page, shift, url))
}

/// `TextEntry.type-grid` (1.49) of the overlay's keyboards: the same keys in the order of a typewriter.
pub(crate) fn type_grid(page: &'static str, shift: bool, url: bool) -> Vec<Vec<osk::Key>> {
    let layout = if url { "url" } else { "text" };
    osk::type_grid(page, layout, shift, &osk::rows(page, shift, url))
}

#[cfg(test)]
#[path = "web_tests.rs"]
mod tests;
