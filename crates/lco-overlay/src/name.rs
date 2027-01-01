//! The name of a layout profile, typed on the console's keyboard inside the overlay (a new profile or
//! a rename), and since 1.60 a message to a friend. The keyboard is the theme's (`keyboard.slint` through the `TextEntry` global) as the
//! browser bar uses it ([`crate::web`]); here only the text and what its keys do are decided
//! ([`Name`], testable without a window) and put in the window ([`NameBar`]).
//! SPDX-License-Identifier: GPL-3.0-only
use crate::menu::Named;
use crate::pad::Act;
use crate::style::Style;
use crate::web::{model, put, s, st};
use lco_core::osk::{self, Entry};
use lco_core::ui_words::tr;
use lco_desktop::profile_rows::NAME_MAX;
use slint_interpreter::Value;
use std::cell::RefCell;
use std::rc::Rc;

/// `TextEntry.owner` while a profile is named.
pub const OWNER: &str = "form:profile-name";
/// `Nav.layer` while the keyboard is up.
pub const LAYER: &str = "text-entry";
/// Said when the name is empty.
pub const EMPTY: &str = "Give the profile a name.";

/// What is typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum For {
    /// The name of a layout profile.
    Profile(Named),
    /// A message to a friend on Steam.
    Message { who: String, name: String },
}

impl For {
    fn owner(&self) -> String {
        match self {
            For::Profile(_) => OWNER.into(),
            For::Message { who, .. } => format!("chat:{who}"),
        }
    }
    /// So many letters fit.
    fn most(&self) -> usize {
        match self {
            For::Profile(_) => NAME_MAX,
            For::Message { .. } => lco_core::friends::MOST,
        }
    }
    fn title(&self) -> String {
        match self {
            For::Profile(_) => String::new(),
            For::Message { name, .. } => format!("{} {name}", tr("Message to")),
        }
    }
    fn hint(&self) -> String {
        match self {
            For::Profile(_) => format!("Up to {NAME_MAX} letters."),
            For::Message { .. } => tr("It is sent when you choose Send."),
        }
    }
    fn placeholder(&self) -> String {
        match self {
            For::Profile(_) => "Profile name".into(),
            For::Message { .. } => tr("Write a message"),
        }
    }
    /// The word on the key that ends it, "" for the keyboard's own.
    fn done(&self) -> String {
        match self {
            For::Profile(_) => String::new(),
            For::Message { .. } => tr("Send"),
        }
    }
}

/// What a key or a callback did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Still typing.
    Nothing,
    /// The name was accepted.
    Done(String),
    /// B on the keyboard: no name, back to the page.
    Cancel,
}

/// The text being typed and what it names.
#[derive(Debug, Clone)]
pub struct Name {
    /// what the text is for
    pub what: For,
    /// the keyboard's text
    pub entry: Entry,
    /// the line under the text, empty when the name is fine
    pub error: String,
}

impl Name {
    /// A keyboard on `start` (the old name when renaming).
    pub fn new(what: For, start: &str) -> Name {
        Name {
            entry: Entry::new(&what.owner(), start),
            what,
            error: String::new(),
        }
    }

    /// A key of the keyboard (`osk::Entry::press`'s words, and "done").
    pub fn key(&mut self, k: &str) -> Step {
        if k == "done" {
            return self.commit();
        }
        self.error.clear();
        self.entry.press(k, self.what.most());
        Step::Nothing
    }

    /// Text typed on a real keyboard.
    pub fn typed(&mut self, t: &str) {
        self.error.clear();
        self.entry.type_text(t, self.what.most());
    }

    /// The cursor moves `d` chars.
    pub fn move_cursor(&mut self, d: i64) {
        self.entry.move_by(d);
    }

    /// Accept the text: an empty name is not one (an empty message only ends the typing).
    pub fn commit(&mut self) -> Step {
        if matches!(self.what, For::Message { .. }) {
            return Step::Done(self.entry.text());
        }
        let name = self.entry.text().trim().to_string();
        if name.is_empty() {
            self.error = EMPTY.into();
            return Step::Nothing;
        }
        Step::Done(name)
    }
}

/// A callback of the keyboard, as the theme called it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Ev {
    Key(String),
    Typed(String),
    Cursor(i64),
    Clear,
    Commit,
    Cancel,
}

/// The keyboard in the window while a profile is named.
pub struct NameBar {
    name: Name,
    evs: Rc<RefCell<Vec<Ev>>>,
    rows: Option<(&'static str, bool)>,
}

impl NameBar {
    /// The keyboard up on `start`, its callbacks hooked.
    pub fn open(ui: &Style, what: For, start: &str) -> NameBar {
        let evs: Rc<RefCell<Vec<Ev>>> = Rc::default();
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
        hook("pick-suggestion", |_| None);
        put(ui, "Input", "last-device", s("pad"));
        put(ui, "TextEntry", "title", s(&what.title()));
        put(
            ui,
            "TextEntry",
            "max-length",
            Value::Number(what.most() as f64),
        );
        put(ui, "TextEntry", "suggestions", model(vec![]));
        let mut b = NameBar {
            name: Name::new(what, start),
            evs,
            rows: None,
        };
        b.show(ui, true);
        b
    }

    /// A press while the keyboard is up, the keyboard's own functions as the browser bar has them.
    pub fn act(&mut self, ui: &Style, act: Act, repeating: bool) -> Step {
        let n = Value::Number;
        let step = match act {
            Act::Left | Act::Right => {
                ui.call("kb-across", &[n(if act == Act::Left { -1.0 } else { 1.0 })]);
                Step::Nothing
            }
            Act::Up | Act::Down => {
                ui.call(
                    "kb-along",
                    &[
                        n(if act == Act::Up { -1.0 } else { 1.0 }),
                        Value::Bool(repeating),
                    ],
                );
                Step::Nothing
            }
            Act::Accept => {
                ui.call("kb-press", &[]);
                Step::Nothing
            }
            Act::X => {
                ui.call("kb-lit", &[n(1.0), n(0.0)]);
                self.name.key("backspace")
            }
            Act::Y => {
                ui.call("kb-lit", &[n(1.0), n(1.0)]);
                self.name.key("space")
            }
            Act::Lb | Act::Rb => {
                let right = act == Act::Rb;
                ui.call("kb-lit", &[n(if right { 3.0 } else { 2.0 }), n(0.0)]);
                self.name.key(if right { "right" } else { "left" })
            }
            Act::Lt => {
                ui.call("kb-lit", &[n(2.0), n(1.0)]);
                ui.call("kb-symbols", &[]);
                Step::Nothing
            }
            Act::Rt => {
                ui.call("kb-lit", &[n(3.0), n(1.0)]);
                ui.call("kb-third", &[]);
                Step::Nothing
            }
            Act::Ls => {
                ui.call("kb-lit", &[n(2.0), n(2.0)]);
                ui.call("kb-shift", &[]);
                Step::Nothing
            }
            Act::Start => {
                ui.call("kb-lit", &[n(3.0), n(2.0)]);
                self.name.commit()
            }
            Act::Back => Step::Cancel,
            _ => Step::Nothing,
        };
        if step == Step::Nothing {
            self.show(ui, false);
        }
        step
    }

    /// The callbacks of the window since the last look (a key pressed with the mouse or typed).
    pub fn events(&mut self, ui: &Style) -> Step {
        loop {
            let evs: Vec<Ev> = self.evs.borrow_mut().drain(..).collect();
            if evs.is_empty() {
                break;
            }
            for e in evs {
                let step = match e {
                    Ev::Key(k) => {
                        crate::sound::play("key");
                        self.name.key(&k)
                    }
                    Ev::Typed(t) => {
                        self.name.typed(&t);
                        Step::Nothing
                    }
                    Ev::Cursor(d) => {
                        self.name.move_cursor(d);
                        Step::Nothing
                    }
                    Ev::Clear => {
                        self.name.key("clear");
                        Step::Nothing
                    }
                    Ev::Commit => self.name.commit(),
                    Ev::Cancel => Step::Cancel,
                };
                if step != Step::Nothing {
                    return step;
                }
            }
        }
        self.show(ui, false);
        Step::Nothing
    }

    /// What is being typed for.
    pub fn what(&self) -> &For {
        &self.name.what
    }

    /// The friend a message is written to, and the message so far.
    pub fn message(&self) -> Option<(&str, String)> {
        match &self.name.what {
            For::Message { who, .. } => Some((who, self.name.entry.text())),
            For::Profile(_) => None,
        }
    }

    /// Put the text and the keys in the window.
    fn show(&mut self, ui: &Style, first: bool) {
        let e = &self.name.entry;
        put(ui, "Nav", "layer", s(LAYER));
        put(ui, "TextEntry", "owner", s(&e.owner));
        put(ui, "TextEntry", "layout", s("text"));
        let done = self.name.what.done();
        put(ui, "TextEntry", "hint", s(&self.name.what.hint()));
        put(
            ui,
            "TextEntry",
            "placeholder",
            s(&self.name.what.placeholder()),
        );
        put(ui, "TextEntry", "error", s(&self.name.error));
        put(ui, "TextEntry", "cursor", Value::Number(e.cursor as f64));
        put(ui, "TextEntry", "before-cursor", s(&e.before()));
        put(ui, "TextEntry", "value", s(&e.text()));
        put(ui, "TextEntry", "secret", Value::Bool(false));
        put(ui, "TextEntry", "multiline", Value::Bool(false));
        put(ui, "TextEntry", "done-label", s(&done));
        put(ui, "TextEntry", "shift", Value::Bool(e.shift));
        let want = (e.page, e.shift);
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
            let mut all = osk::rows(e.page, e.shift, false);
            if !done.is_empty() {
                let keys = all.iter_mut().flatten();
                keys.filter(|k| k.action == "done")
                    .for_each(|k| k.label.clone_from(&done));
            }
            let rows: Vec<Value> = all
                .iter()
                .map(|r| st(vec![("keys", model(r.iter().map(key).collect()))]))
                .collect();
            put(ui, "TextEntry", "keys", model(rows));
            let grid = |g: Vec<Vec<osk::Key>>| -> Vec<Value> {
                g.iter()
                    .map(|r| st(vec![("keys", model(r.iter().map(key).collect()))]))
                    .collect()
            };
            let pad = grid(crate::web::pad_grid(e.page, e.shift, false));
            put(ui, "TextEntry", "pad-grid", model(pad));
            let typed = grid(crate::web::type_grid(e.page, e.shift, false));
            put(ui, "TextEntry", "type-grid", model(typed));
            put(ui, "TextEntry", "page", s(e.page));
            let side = osk::side_keys("text", e.page, false, e.shift, false, &done);
            put(
                ui,
                "TextEntry",
                "side-keys",
                model(side.iter().map(key).collect()),
            );
        }
        put(ui, "TextEntry", "active", Value::Bool(true));
        if first {
            ui.call("kb-start", &[]);
        }
    }

    /// Take the keyboard down: the layer goes back to the guide's.
    pub fn close(self, ui: &Style) {
        put(ui, "TextEntry", "active", Value::Bool(false));
        put(ui, "Nav", "layer", s("main-menu"));
    }
}

#[cfg(test)]
#[path = "name_tests.rs"]
mod tests;
