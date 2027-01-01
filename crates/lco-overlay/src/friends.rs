//! The user's friends on Steam in the guide over a game (Theme API 1.60, the card 1.63): the list, a chat, and what they do. The state and the words are
//! `lco_core::friends`', as in the console; this process asks Steam's add-on for itself, and only while they are shown here. The pop-ups
//! of Steam are the console's, over a game too. SPDX-License-Identifier: GPL-3.0-only
use crate::globals;
use crate::style::Style;
use lco_core::friend_notes as words;
use lco_core::friends::{Effect, Friends, Place, Row, Said, Steam, Tab, View, Way};
use lco_core::guide_pictures::{Shape, Size, Sizes};
use lco_core::social::{self, From};
use lco_core::steam_bridge as bridge;
use lco_core::ui_words::{hint_face, tr};
use slint::{Image, ModelRc, VecModel};
use slint_interpreter::{Struct, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The property `sub` of the guide while they are in it, as the console has it in `GuidePages.sub`.
pub const SUB: &str = "friends";
/// The add-on's file is looked at so often.
const BEAT: Duration = Duration::from_millis(200);
/// A picture the console has not fetched yet is looked for again so often.
const FACES: Duration = Duration::from_secs(2);
/// So many lines around the cursor have their pictures.
const AROUND: usize = 24;
/// An order the user gave right before the guide closed may take so long to be heard.
const LAST_ORDER: Duration = Duration::from_millis(1500);

/// A callback of the global `Friends`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    Key(String),
    Select(i32),
    Tab(i32),
    Act(String),
    Room(i32),
}

/// What the loop has to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Out {
    Nothing,
    /// they are gone: the guide's own rows are there again
    Closed,
    /// the guide came up for them only: back to the game
    Back,
    /// the keyboard, for a message
    Write {
        who: String,
        name: String,
        text: String,
    },
    /// only the console can do it (start Steam, the settings)
    Console,
    /// into the game of this friend, which is the console's work; `here`: it is the one that runs, and comes back
    Join {
        who: String,
        here: bool,
    },
}

/// The friends in one overlay.
pub struct Chat {
    core: Friends,
    /// where the add-on's word that it is there lies
    bridge: PathBuf,
    faces: HashMap<String, Image>,
    faces_dir: PathBuf,
    /// how large the theme draws them, and whether as circles
    size: Option<Size>,
    round: bool,
    written: Option<View>,
    /// one of the pictures is not there yet, and when that was seen
    wait_face: Option<Instant>,
    /// they are shown; and the guide came up for nothing else
    on: bool,
    lent: bool,
    ticked: Option<Instant>,
    wrong: Vec<String>,
    told: Vec<String>,
}

fn s(t: &str) -> Value {
    Value::String(t.into())
}

fn b(on: bool) -> Value {
    Value::Bool(on)
}

fn n(x: f64) -> Value {
    Value::Number(x)
}

fn st(f: Vec<(&str, Value)>) -> Value {
    Value::Struct(Struct::from_iter(
        f.into_iter().map(|(k, v)| (k.to_string(), v)),
    ))
}

fn model(v: Vec<Value>) -> Value {
    Value::Model(ModelRc::new(VecModel::from(v)))
}

/// What a row, or a notice, leads to: the tab and the chat.
fn asked(what: &str) -> (Option<Tab>, &str) {
    match what.strip_prefix("chat:") {
        Some(id) => (None, id),
        None => (Some(Tab::named(what).unwrap_or_default()), ""),
    }
}

/// What a notice about a friend opens ("chat:<id>", "requests"); `None`: it is about something else.
pub fn leads(action: &str, key: &str) -> Option<String> {
    match action {
        words::CHAT if !key.is_empty() => Some(format!("chat:{key}")),
        words::REQUESTS => Some("requests".into()),
        _ => None,
    }
}

/// How many are there and what waits, before they are opened: a theme may show it at the way to them.
pub fn say_brief(ui: &Style, b: lco_core::guide::FriendsBrief) {
    if ui.draws_friends() {
        let set = |k: &str, x: usize| globals::set(&ui.ui, "Friends", k, n(x as f64));
        set("online", b.online.unwrap_or(0));
        set("unread", b.waiting);
    }
}

impl Chat {
    /// `None`: Steam was not here since the computer started, or this theme has them not.
    pub fn new(ui: &Style, sizes: &Sizes) -> Option<Chat> {
        if !ui.draws_friends() {
            return None;
        }
        // (a trial has a folder of its own, as the console has)
        let own = std::env::var_os("NXE_STEAM_DIR").map(PathBuf::from);
        let faces = own.as_ref().map(|d| d.join("faces"));
        let dir = own.or_else(social::dir)?;
        let mut c = Chat::at(&dir, faces.unwrap_or_else(words::faces_dir));
        c.drawn_as(sizes);
        c.core.set_cards(ui.draws_invites());
        Some(c)
    }

    /// The theme draws the pictures of people so.
    pub fn drawn_as(&mut self, sizes: &Sizes) {
        (self.size, self.round) = (sizes.face, sizes.round_faces);
    }

    /// In this folder of the add-on, with the pictures in that one.
    pub fn at(dir: &Path, faces_dir: PathBuf) -> Chat {
        Chat {
            core: Friends::new(Some(dir), From::Overlay),
            bridge: dir.to_path_buf(),
            faces: HashMap::new(),
            faces_dir,
            size: None,
            round: false,
            written: None,
            wait_face: None,
            on: false,
            lent: false,
            ticked: None,
            wrong: vec![],
            told: vec![],
        }
    }

    /// They are shown now.
    pub fn on(&self) -> bool {
        self.on
    }

    /// "" (the friends), "messages", "requests", "chat:<Steam id>". `lent`: the guide is up for this only, B leads back to the game.
    pub fn open(&mut self, what: &str, lent: bool) {
        let (tab, chat) = asked(what);
        self.on = true;
        self.lent = lent;
        self.look_at_steam();
        self.core.show(Place::Guide, tab, chat);
        self.tick(Instant::now(), true);
    }

    fn look_at_steam(&mut self) {
        let b = bridge::read_state(&self.bridge);
        // (whether Steam starts just now is not looked for here: its add-on says so itself in a moment)
        let steam = Steam::of(true, b.as_ref(), bridge::now_ms(), false, Duration::ZERO);
        self.core.set_steam(steam);
    }

    /// They are not shown any more. What the user ordered last is still waited for ([`Chat::busy`]).
    pub fn close(&mut self) {
        self.on = false;
        self.core.hide();
        self.tick(Instant::now(), true);
    }

    /// An order was given that the add-on has not heard yet; `waited`: so long the overlay has been closing.
    pub fn busy(&self, waited: Duration) -> bool {
        waited < LAST_ORDER && self.core.ordered()
    }

    /// Looks at the add-on's file when it is time.
    pub fn tick(&mut self, now: Instant, at_once: bool) {
        let due = self.ticked.is_none_or(|t| now.duration_since(t) >= BEAT);
        if !(at_once || due && (self.on || self.core.ordered())) {
            return;
        }
        self.ticked = Some(now);
        if self.on {
            self.look_at_steam();
        }
        // (its pop-ups are said by the console)
        let t = self.core.tick(now);
        self.wrong.extend(t.wrong);
        self.told.extend(t.told);
    }

    /// When the loop has to wake for them.
    pub fn wake(&self, now: Instant) -> Option<Instant> {
        (self.on || self.core.ordered()).then(|| self.ticked.map_or(now, |t| t + BEAT))
    }

    /// What went wrong since the last call, in words.
    pub fn wrong(&mut self) -> Vec<String> {
        std::mem::take(&mut self.wrong)
    }

    /// What was done since the last call, where nothing else shows it.
    pub fn told(&mut self) -> Vec<String> {
        std::mem::take(&mut self.told)
    }

    /// A key of the pad ("up", "activate", ...).
    pub fn key(&mut self, key: &str) -> Out {
        let e = self.core.key(key);
        self.did(e)
    }

    /// A callback of the theme.
    pub fn asked(&mut self, a: &Asked) -> Out {
        let e = match a {
            Asked::Key(k) => self.core.key(k),
            Asked::Select(i) => self.core.select(*i),
            Asked::Tab(i) => self.core.to_tab(*i),
            Asked::Act(w) if w == "open" => self.core.key("activate"),
            Asked::Act(w) if w == "back" => self.core.key("back"),
            Asked::Act(w) => match w.strip_prefix("way:").and_then(|i| i.parse().ok()) {
                Some(i) => self.core.choose_way(i),
                None => Effect::None,
            },
            Asked::Room(steps) => {
                self.core.set_room(*steps);
                Effect::None
            }
        };
        self.did(e)
    }

    fn did(&mut self, e: Effect) -> Out {
        let sound = |slot| crate::sound::play(slot);
        match e {
            Effect::None => return Out::Nothing,
            Effect::Moved | Effect::Turned => sound("move"),
            Effect::Opened | Effect::Ordered => sound("accept"),
            Effect::Back => sound("back"),
            Effect::Refused(why) => {
                sound("error");
                self.wrong.push(why);
            }
            Effect::Leave if self.lent => return Out::Back,
            Effect::Leave => {
                sound("back");
                self.close();
                return Out::Closed;
            }
            Effect::Write { who, name, text } => {
                sound("accept");
                return Out::Write { who, name, text };
            }
            Effect::Join(to) => {
                sound("accept");
                let here = self.core.plays(to.app) && !to.stream;
                return Out::Join { who: to.who, here };
            }
            // (there is no menu of a friend here, and none is offered)
            Effect::Menu(_) => return Out::Nothing,
            Effect::StartSteam | Effect::Setup | Effect::Settings => {
                sound("accept");
                return Out::Console;
            }
        }
        self.tick(Instant::now(), true);
        Out::Nothing
    }

    /// What is typed is kept, and the friend sees that the user types.
    pub fn typing(&mut self, who: &str, text: &str) {
        self.core.typing(who, text);
    }

    /// The user sends this.
    pub fn send(&mut self, who: &str, text: &str) {
        if text.trim().is_empty() {
            self.core.typing(who, "");
            return;
        }
        if self.core.send(who, text) {
            crate::sound::play("accept");
        } else {
            self.core.typing(who, text);
            self.wrong
                .push(tr("Your message was not sent: Steam does not answer."));
        }
        self.tick(Instant::now(), true);
    }

    fn face(&mut self, hash: &str) -> Option<Image> {
        if hash.is_empty() {
            return None;
        }
        if let Some(i) = self.faces.get(hash) {
            return Some(i.clone());
        }
        let file = words::face_file(&self.faces_dir, hash)?;
        if !file.is_file() {
            self.wait_face = Some(Instant::now());
            return None;
        }
        let i = match self.size {
            Some((w, h)) if self.round => globals::drawn_round(&file, (w, h)),
            Some((w, h)) => globals::drawn(&file, Shape::Fill(w, h)),
            None => globals::load_art(&file),
        }?;
        self.faces.insert(hash.into(), i.clone());
        Some(i)
    }

    fn friend(&mut self, r: &Row, picture: bool) -> Value {
        let face = picture.then(|| self.face(&r.face)).flatten();
        st(vec![
            ("id", s(&r.id)),
            ("name", s(&r.name)),
            ("state", s(r.state)),
            ("line", s(&r.line)),
            ("detail", s(&r.detail)),
            ("has-picture", b(face.is_some())),
            ("picture", Value::Image(face.unwrap_or_default())),
            ("initial", s(&lco_core::guide::initial(&r.name))),
            ("figure-id", s("")),
            ("unread", n(f64::from(r.unread))),
            ("typing", b(r.typing)),
            ("joins", b(r.joins)),
            ("invites", b(r.invites)),
            ("favourite", b(r.favourite)),
            ("when-text", s(&r.when)),
            ("section", s(r.section)),
            ("heading", s(&r.heading)),
            ("asked", s(&r.asked)),
        ])
    }

    /// Writes what changed into the window. True: the prompts are theirs and other ones now.
    pub fn write(&mut self, ui: &Style) -> bool {
        if !self.on && self.written.is_none() {
            return false;
        }
        let v = self.core.view();
        let look = self.wait_face.is_some_and(|t| t.elapsed() >= FACES);
        if self.written.as_ref() == Some(&v) && !look {
            return false;
        }
        self.wait_face = None;
        // (the first time everything is said, whatever the window has)
        let first = self.written.is_none();
        let was = self.written.take().unwrap_or_default();
        let set = |k: &str, v: Value| globals::set(&ui.ui, "Friends", k, v);
        let words = |l: Vec<String>| model(l.iter().map(|t| s(t)).collect());
        if self.on {
            set("available", b(true));
            set("state", s(v.state));
            set("state-text", s(&v.state_text));
            set("state-action", s(&v.state_action));
            set("online", n(v.online as f64));
            set("online-text", s(&v.online_text));
            set("unread", n(f64::from(v.unread)));
            set("requests", n(v.requests as f64));
            set("columns", n(1.0));
            set("write-text", s(&tr("Write a message")));
            set("empty-text", s(&v.empty_text));
            set("position-text", s(&v.count_text));
            set("me", self.friend(&v.me, true));
            if first || v.tabs != was.tabs {
                set("tabs", words(v.tabs.iter().map(|t| t.1.clone()).collect()));
                set(
                    "tab-notes",
                    words(v.tabs.iter().map(|t| t.2.clone()).collect()),
                );
                set(
                    "tab-kinds",
                    words(v.tabs.iter().map(|t| t.0.kind().into()).collect()),
                );
            }
            set("tab", n(v.tab as f64));
            // the pictures around the cursor only; the list is made anew when it, or that part of it, is another one
            let part = |v: &View| v.cursor.max(0) as usize / AROUND;
            if first || v.rows != was.rows || part(&v) != part(&was) || look {
                let at = part(&v) * AROUND;
                let near = at.saturating_sub(AROUND)..at + 2 * AROUND;
                let l = v
                    .rows
                    .iter()
                    .enumerate()
                    .map(|(i, r)| self.friend(r, near.contains(&i)))
                    .collect();
                set("items", model(l));
            }
            set("cursor", n(f64::from(v.cursor)));
            set("chat", self.friend(&v.chat, true));
            if first || v.lines != was.lines {
                set("lines", model(v.lines.iter().map(line).collect()));
            }
            set("chat-state", s(v.chat_state));
            set("chat-empty", s(&v.chat_empty));
            set("chat-more", b(v.chat_more));
            set("chat-note", s(&v.chat_note));
            set("chat-scroll", n(f64::from(v.scroll)));
            set("draft", s(&v.draft));
            let family = match ui.ui.get_global_property("Input", "pad-family") {
                Ok(Value::String(f)) => f.to_string(),
                _ => String::new(),
            };
            let hints = v.hints.iter().map(|(g, l)| {
                st(vec![
                    ("glyph", s(g)),
                    ("label", s(l)),
                    ("enabled", b(true)),
                    ("face", s(hint_face(&family, g))),
                ])
            });
            set("hints", model(hints.collect()));
            // (a card on its way out keeps what it shows)
            if let Some(c) = &v.card {
                set("ask-title", s(&c.title));
                set("ask-text", s(&c.text));
                if was.card.as_ref().is_none_or(|w| w.ways != c.ways) {
                    set("ask-rows", model(c.ways.iter().map(way).collect()));
                }
                set("ask-cursor", n(f64::from(c.cursor)));
            }
            set("asking", b(v.card.is_some()));
            set("chat-open", b(!v.chat.id.is_empty()));
        }
        // (the list on its way out keeps what it shows)
        set("place", s(v.place));
        let other = self.on && v.hints != was.hints;
        self.written = Some(v);
        other
    }

    /// The prompts under the panel.
    pub fn hints(&self) -> Vec<(String, String)> {
        let v = self.written.as_ref();
        let l = v.map(|v| v.hints.as_slice()).unwrap_or_default();
        l.iter().map(|(g, w)| ((*g).into(), w.clone())).collect()
    }
}

fn way(w: &Way) -> Value {
    st(vec![
        ("id", s(w.id)),
        ("label", s(&w.label)),
        ("detail", s(&w.detail)),
        ("icon", s(w.icon())),
        ("enabled", b(true)),
    ])
}

fn line(l: &Said) -> Value {
    st(vec![
        ("id", s(&l.id)),
        ("mine", b(l.mine)),
        ("text", s(&l.text)),
        ("clock", s(&l.clock)),
        ("when-text", s(&l.when)),
        ("first", b(l.first)),
        ("state", s(l.state)),
    ])
}
