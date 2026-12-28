//! The mods of a game as one list (Theme API 1.38 `ModList`; extension protocol 1.3): the page "mods" of the route
//! "home", its params the game's key. An extension that looks after a game's own files answers `mods.open` with
//! `list: true` and the page opens. The rows come from `mods.list`; a press is one `mods.act`, a finished download one
//! `mods.install`. Changes wait in line and run one at a time off the UI thread; the list shows a change at once and is
//! read afresh when the line is empty. A file downloaded while the game runs goes in once it is closed, also after a
//! restart of the console (`mods-coming.json`). SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::downloads as dl;
use lco_core::guide_cards::OPEN_GAME;
use lco_core::notices::Told;
use lco_ext::host::{CallError, ModFile, ModList, ModRow};
use lco_ext::registry::GameRef;
use lco_services::downloads::AddRequest;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// the prefix of the page's menu ("modman:<game key>")
pub(super) const MENU: &str = "modman:";
/// the question before a mod is deleted
pub(super) const ASK: &str = "modman-remove";
/// how many downloaded files are kept in mind, and for how long (seconds)
const COMING_MOST: usize = 50;
const COMING_AGE: u64 = 30 * 86_400;
/// A file that did not go in is tried again this often in all, each time something may have changed.
const TRIES: u8 = 3;

/// The rows with the cursor and the mod picked up. Nothing in here talks to anybody.
#[derive(Clone, Debug, Default)]
pub(super) struct Board {
    pub(super) list: ModList,
    pub(super) cursor: usize,
    /// a mod is picked up: the rows as they were, and the cursor
    pub(super) lifted: Option<(Vec<ModRow>, usize)>,
}

impl Board {
    pub(super) fn front(&self) -> Option<&ModRow> {
        self.list.rows.get(self.cursor)
    }
    /// A fresh list: the cursor stays on its mod; when that one is gone its place is kept.
    pub(super) fn take(&mut self, list: ModList) {
        let id = self.front().map(|r| r.id.clone());
        self.list = list;
        self.lifted = None;
        if let Some(at) = id.and_then(|id| self.list.rows.iter().position(|r| r.id == id)) {
            self.cursor = at;
        }
        self.cursor = self.cursor.min(self.list.rows.len().saturating_sub(1));
    }
    pub(super) fn select(&mut self, i: i64) {
        if self.lifted.is_none() && !self.list.rows.is_empty() {
            self.cursor = i.clamp(0, self.list.rows.len() as i64 - 1) as usize;
        }
    }
    /// The mod in front turned on or off: its id and what it is now.
    pub(super) fn flip(&mut self) -> Option<(String, bool)> {
        let r = self.list.rows.get_mut(self.cursor)?;
        r.on = !r.on;
        Some((r.id.clone(), r.on))
    }
    pub(super) fn lift(&mut self) -> bool {
        if self.lifted.is_some() || !self.front().is_some_and(|r| r.movable) {
            return false;
        }
        self.lifted = Some((self.list.rows.clone(), self.cursor));
        true
    }
    /// The picked up mod trades places with the next one that can be moved.
    pub(super) fn step(&mut self, up: bool) -> bool {
        if self.lifted.is_none() {
            return false;
        }
        let rows = &self.list.rows;
        let other = if up {
            rows[..self.cursor].iter().rposition(|r| r.movable)
        } else {
            rows[self.cursor + 1..]
                .iter()
                .position(|r| r.movable)
                .map(|p| p + self.cursor + 1)
        };
        let Some(other) = other else {
            return false;
        };
        self.list.rows.swap(self.cursor, other);
        self.cursor = other;
        let mut n = 0;
        for r in self.list.rows.iter_mut().filter(|r| r.movable) {
            n += 1;
            r.order = n;
        }
        true
    }
    /// The picked up mod stays here: its id and its new place, `None` when it is where it was.
    pub(super) fn put_down(&mut self) -> Option<(String, u32)> {
        let (was, at) = self.lifted.take()?;
        let r = self.front()?;
        (was.get(at).map(|w| w.order) != Some(r.order)).then(|| (r.id.clone(), r.order))
    }
    /// The picked up mod goes back to where it was.
    pub(super) fn put_back(&mut self) -> bool {
        let Some((rows, at)) = self.lifted.take() else {
            return false;
        };
        self.list.rows = rows;
        self.cursor = at;
        true
    }
    pub(super) fn movables(&self) -> usize {
        self.list.rows.iter().filter(|r| r.movable).count()
    }
}

/// The order of a mod in words.
fn order_words(r: &ModRow, of: usize) -> String {
    if !r.movable {
        "The order does not matter for this mod".into()
    } else if of < 2 {
        "The only mod whose order counts".into()
    } else {
        format!("Place {} of {of} in the order", r.order)
    }
}

/// One change to a game's mods.
#[derive(Clone, Debug, PartialEq)]
enum Work {
    Act {
        act: &'static str,
        id: String,
        to: Option<u32>,
    },
    Install(Coming),
}

/// A change in line: the extension that makes it and the game.
#[derive(Clone, Debug, PartialEq)]
struct Job {
    ext: String,
    key: String,
    work: Work,
}

/// How a change ended.
enum Ended {
    Said(Result<serde_json::Value, CallError>),
    /// the mods cannot be changed now: why. The file waits
    Later(String),
}

/// A mod file that was sent to the download queue, or came from it and is not in the game yet. Its address is not kept
/// (it carries the user's key).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Coming {
    owner: String,
    key: String,
    /// the name in the download queue
    file: String,
    /// the mod's name
    name: String,
    version: String,
    mod_id: u64,
    file_id: u64,
    at: u64,
    /// where the finished file is
    #[serde(skip)]
    path: PathBuf,
    /// how often it did not go in
    #[serde(default)]
    tries: u8,
}

/// The mod file a Nexus link belongs to.
#[derive(Clone, Debug, Default)]
pub(super) struct FromNexus {
    pub key: String,
    pub file: String,
    pub name: String,
    pub version: String,
    pub mod_id: u64,
    pub file_id: u64,
}

#[derive(Default)]
pub(super) struct ModMan {
    /// the extension and the game of the page
    pub(super) of: RefCell<(String, String)>,
    pub(super) board: RefCell<Board>,
    /// "" = no page yet, "starting", "ok", "empty", "failed"
    pub(super) state: Cell<&'static str>,
    pub(super) failed: RefCell<String>,
    /// the round of the last `mods.list` (an answer of an older round is dropped)
    round: Cell<u64>,
    jobs: RefCell<VecDeque<Job>>,
    /// the change under way, and the way to stop it
    now: RefCell<Option<(Job, Arc<AtomicBool>)>>,
    /// what the extension says about it
    told: RefCell<(String, Option<f64>)>,
    /// the mod a question is about
    removing: RefCell<Option<(String, String)>>,
    /// files on their way; `None` until read from the disk
    coming: RefCell<Option<Vec<Coming>>>,
    /// the files said to be waiting already (one toast each)
    waits_said: RefCell<Vec<String>>,
    /// a look at the waiting files is on its way, and how many there were since something happened
    again: Cell<bool>,
    agains: Cell<u32>,
    pushed: RefCell<HashMap<&'static str, String>>,
    /// the picture walk's made-up list (step `mods-page`): nothing is asked of any extension
    pub(super) fake: Cell<bool>,
}

fn now_s() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn coming_path() -> Option<PathBuf> {
    Some(lco_core::apps::apps_dir()?.join("mods-coming.json"))
}

/// The files in mind, without the ones nobody will ask for anymore.
fn coming_swept(mut l: Vec<Coming>, now: u64) -> Vec<Coming> {
    l.retain(|c| now.saturating_sub(c.at) < COMING_AGE);
    let over = l.len().saturating_sub(COMING_MOST);
    l.drain(..over);
    l
}

/// The files whose download is done, with their path.
fn coming_due(coming: &[Coming], records: &[dl::Record]) -> Vec<Coming> {
    coming
        .iter()
        .filter_map(|c| {
            let r = records.iter().find(|r| {
                r.owner == c.owner
                    && r.name == c.file
                    && r.state == dl::State::Done
                    && !r.path.is_empty()
            })?;
            Some(Coming {
                path: PathBuf::from(&r.path),
                ..c.clone()
            })
        })
        .collect()
}

/// Is that the last word on a file? A mod manager that crashed, was slow or says "not now" may do it the next time.
fn settled(r: &Result<serde_json::Value, CallError>) -> bool {
    use lco_ext::codes;
    match r {
        Ok(_) | Err(CallError::Cancelled) => true,
        Err(CallError::Remote { code, .. }) => {
            !matches!(*code, codes::UNAVAILABLE | codes::INTERNAL)
        }
        Err(_) => false,
    }
}

/// When to look again at files that have to wait: soon at first (a game that was just closed takes some seconds to be
/// gone), then once a minute (an update by Steam), and not forever.
fn look_again(times: u32) -> Option<std::time::Duration> {
    let s = match times {
        0..6 => 5,
        6..36 => 60,
        _ => return None,
    };
    Some(std::time::Duration::from_secs(s))
}

impl Live {
    // ---- the page
    pub(super) fn modman_open(self: &Rc<Live>, ext: &str, key: &str) {
        self.modman_set(ext, key);
        if self.mods_menu_is_flat() {
            self.go("home", key, "mods");
            self.modman_look();
            self.modman_due();
        } else {
            // the list is the Manage half of the Mods menu; opening it asks for the list
            self.go("home", key, "nexus");
            self.mods_menu_show(true);
        }
    }
    /// The list belongs to `key` and `ext` from here on. Another game's rows go; a mod in the hand goes back.
    pub(super) fn modman_set(self: &Rc<Live>, ext: &str, key: &str) {
        let mm = &self.modman;
        let new = *mm.of.borrow() != (ext.to_string(), key.to_string());
        if new {
            *mm.of.borrow_mut() = (ext.into(), key.into());
            *mm.board.borrow_mut() = Board::default();
            mm.state.set("starting");
        } else {
            mm.board.borrow_mut().put_back();
        }
        self.modman_push();
    }
    /// Nobody looks after the game's mods: no list, and nothing in flight for one.
    pub(super) fn modman_clear(self: &Rc<Live>) {
        let mm = &self.modman;
        *mm.of.borrow_mut() = Default::default();
        *mm.board.borrow_mut() = Board::default();
        mm.state.set("");
        self.modman_push();
    }
    /// The page is in front (its params name the game).
    pub(super) fn modman_here(&self) -> bool {
        let top = self.top();
        let key = self.modman.of.borrow().1.clone();
        (top.page == "mods" && top.params == key) || self.mods_menu_shows(&key)
    }
    /// The page may open: a list was asked for this game.
    pub(super) fn modman_ready(&self, params: &str) -> bool {
        let of = self.modman.of.borrow();
        !of.0.is_empty() && of.1 == params
    }

    /// The picture walk's step `mods-page KEY`: the page of a game's mods with made-up ones (a hidden walk never
    /// touches the user's extensions). `how`: "" = a full list, "notice" = one with a warning, "empty" = no mods;
    /// "slot" = only the Mods slot of the game's page in front.
    pub fn step_mods_page(self: &Rc<Live>, key: &str, how: &str) {
        let mm = &self.modman;
        if how == "slot" {
            self.put("GamePage", "mods-state", s("count"));
            self.put("GamePage", "mods-text", s("12 mods"));
            self.put("GamePage", "mods-detail", s("10 on"));
            return;
        }
        mm.fake.set(true);
        *mm.of.borrow_mut() = ("fake".into(), key.into());
        self.mods_put();
        let row =
            |name: &str, version: &str, detail: &str, on: bool, order: u32, note: &str| ModRow {
                id: name.into(),
                name: name.into(),
                version: version.into(),
                detail: detail.into(),
                on,
                movable: order > 0,
                order,
                note: note.into(),
            };
        let mut list = ModList {
            title: "Cyberpunk 2077 mods".into(),
            summary: "No mods yet".into(),
            notice: String::new(),
            can_change: true,
            rows: Vec::new(),
        };
        if how != "empty" {
            list.summary = "12 mods, 10 on".into();
            for i in 1..=5u32 {
                let name = [
                    "Night City textures",
                    "Better roads",
                    "Quiet radio",
                    "Neon rain",
                    "A mod with a name that is much too long for the row it stands in",
                ][i as usize - 1];
                list.rows
                    .push(row(name, "1.0", "Archive mod", i != 3, i, ""));
            }
            for (name, version, detail, note) in [
                (
                    "Appearance Menu Mod",
                    "2.9",
                    "Script mod",
                    "Needs Cyber Engine Tweaks",
                ),
                ("Codeware", "1.14", "Script mod", ""),
                ("Cyber Engine Tweaks", "1.39.2", "Loader", ""),
                ("Equipment-EX", "1.3.0", "Archive and script mod", ""),
                ("Red4ext", "1.27", "Loader", ""),
                ("Virtual Car Dealer", "3.0", "Script mod", ""),
                ("Windows runtime files", "14.52", "Loader", ""),
            ] {
                list.rows
                    .push(row(name, version, detail, name != "Codeware", 0, note));
            }
        }
        if how == "notice" {
            list.notice = "The game was updated. Put the mods in again, or turn them off if the game does not start.".into();
        }
        mm.state
            .set(if list.rows.is_empty() { "empty" } else { "ok" });
        *mm.board.borrow_mut() = Board::default();
        mm.board.borrow_mut().take(list);
        self.modman_push();
        if self.mods_menu_is_flat() {
            self.go("home", key, "mods");
        } else {
            self.mods_menu_step(key, how);
        }
    }

    /// Read the list afresh.
    pub(super) fn modman_look(self: &Rc<Live>) {
        let mm = &self.modman;
        let (ext, key) = mm.of.borrow().clone();
        if ext.is_empty() || mm.fake.get() {
            return;
        }
        let round = mm.round.get() + 1;
        mm.round.set(round);
        let (Some(host), Some(game)) = (self.ext_host(), self.mods_game(&key)) else {
            self.modman_fail("Extensions are not running.");
            return;
        };
        let spawned = std::thread::Builder::new()
            .name("modman-list".into())
            .spawn(move || {
                let r = host.mods_list(&ext, &game);
                post(move |l| l.modman_listed(round, r));
            });
        if let Err(e) = spawned {
            tracing::warn!("mods: no worker for the list: {e}");
            self.modman_fail("The list could not be read.");
        }
    }
    fn modman_fail(self: &Rc<Live>, why: &str) {
        let mm = &self.modman;
        // a list that is there stays there
        if mm.state.get() == "ok" {
            self.toast(why);
        } else {
            *mm.failed.borrow_mut() = why.into();
            mm.state.set("failed");
        }
        self.modman_push();
    }
    fn modman_listed(self: &Rc<Live>, round: u64, r: Result<ModList, CallError>) {
        let mm = &self.modman;
        if mm.round.get() != round {
            return;
        }
        match r {
            // a change in line, or a mod in the hand, is newer than this answer: the list is read again after it
            Ok(_) if self.modman_busy() || mm.board.borrow().lifted.is_some() => return,
            Ok(list) => {
                mm.state
                    .set(if list.rows.is_empty() { "empty" } else { "ok" });
                mm.board.borrow_mut().take(list);
            }
            Err(e) => {
                self.modman_fail(&mods::trouble(&e));
                return;
            }
        }
        self.modman_push();
    }
    fn modman_busy(&self) -> bool {
        self.modman.now.borrow().is_some() || !self.modman.jobs.borrow().is_empty()
    }

    // ---- what the theme draws
    fn modman_members(&self) -> Vec<(&'static str, Value)> {
        let mm = &self.modman;
        let bd = mm.board.borrow();
        let of = bd.movables();
        let moving = bd.lifted.is_some();
        let items = bd
            .list
            .rows
            .iter()
            .map(|r| {
                self.made(
                    "mod-item",
                    &[
                        ("id", s(&r.id)),
                        ("name", s(&r.name)),
                        ("version", s(&r.version)),
                        ("detail", s(&r.detail)),
                        ("on", b(r.on)),
                        ("movable", b(r.movable)),
                        ("order-text", s(&order_words(r, of))),
                        ("note", s(&r.note)),
                    ],
                )
            })
            .collect();
        let state = mm.state.get();
        let state_text = match state {
            "starting" => "Looking at the mods...".to_string(),
            "empty" => "No mods yet. The ones you download from Nexus Mods show up here.".into(),
            "failed" => mm.failed.borrow().clone(),
            _ => String::new(),
        };
        let front = bd.front();
        let (busy_text, progress) = self.modman_busy_words();
        vec![
            ("state", s(state)),
            ("state-text", s(&state_text)),
            (
                "title",
                s(if bd.list.title.is_empty() {
                    "Mods"
                } else {
                    &bd.list.title
                }),
            ),
            ("summary-line", s(&bd.list.summary)),
            ("notice", s(&bd.list.notice)),
            ("items", rows(items)),
            ("cursor", n(bd.cursor as f64)),
            (
                "position-text",
                s(&if bd.list.rows.is_empty() {
                    String::new()
                } else {
                    format!("{} of {}", bd.cursor + 1, bd.list.rows.len())
                }),
            ),
            ("moving", b(moving)),
            ("busy", b(!busy_text.is_empty())),
            ("busy-text", s(&busy_text)),
            ("progress", n(progress)),
            (
                "act-text",
                s(match front {
                    _ if moving => "Put it here",
                    Some(r) if r.on => "Turn off",
                    Some(_) => "Turn on",
                    None => "",
                }),
            ),
            (
                "move-text",
                s(if front.is_some_and(|r| r.movable) && of > 1 && !moving {
                    "Change the order"
                } else {
                    ""
                }),
            ),
            ("more-text", s(if moving { "" } else { "Delete and more" })),
            ("add-text", s(if moving { "" } else { "Find mods" })),
        ]
    }
    /// The line about the change under way and how far it is (0..1; -1 = not known).
    pub(super) fn modman_busy_words(&self) -> (String, f64) {
        let mm = &self.modman;
        let now = mm.now.borrow();
        let Some((job, _)) = now.as_ref().filter(|(j, _)| j.key == mm.of.borrow().1) else {
            return (String::new(), -1.0);
        };
        let (told, part) = mm.told.borrow().clone();
        let words = match (&job.work, told.is_empty()) {
            (_, false) => told,
            (Work::Install(c), _) => format!("Adding {}...", c.name),
            (Work::Act { act: "remove", .. }, _) => "Deleting the mod...".into(),
            _ => "Changing the mods...".into(),
        };
        (words, part.unwrap_or(-1.0))
    }
    pub(super) fn modman_push(self: &Rc<Live>) {
        for (k, v) in self.modman_members() {
            let sg = shaders::sig(&v);
            if self.modman.pushed.borrow().get(k) != Some(&sg) {
                self.modman.pushed.borrow_mut().insert(k, sg);
                self.put("ModList", k, v);
            }
        }
        self.mods_menu_push();
    }

    // ---- what the theme asks
    pub(super) fn modman_refresh(self: &Rc<Live>) {
        if self.modman.state.get() == "failed" {
            self.modman.state.set("starting");
            self.modman_push();
        }
        self.modman_look();
    }
    pub(super) fn modman_select(self: &Rc<Live>, i: i64) {
        self.modman.board.borrow_mut().select(i);
        self.modman_push();
    }
    pub(super) fn modman_act(self: &Rc<Live>, what: &str) {
        let mm = &self.modman;
        let lifted = mm.board.borrow().lifted.is_some();
        match what {
            // the pressed key puts a mod in the hand down first
            "toggle" | "drop" if lifted => {
                self.accept();
                let put = mm.board.borrow_mut().put_down();
                if let Some((id, to)) = put {
                    self.modman_send("move", id, Some(to));
                } else {
                    self.modman_look();
                }
            }
            "up" | "down" if lifted => {
                if mm.board.borrow_mut().step(what == "up") {
                    self.sound("list-click");
                }
            }
            "cancel" => {
                if mm.board.borrow_mut().put_back() {
                    self.sound("back-layer");
                    self.modman_look();
                }
            }
            _ if lifted => return,
            "add" => {
                self.accept();
                let key = mm.of.borrow().1.clone();
                self.nexus_for_game(&key);
                return;
            }
            "more" => {
                let key = mm.of.borrow().1.clone();
                self.open_layer("submenu", &format!("{MENU}{key}"));
                return;
            }
            "stop" => {
                if let Some((_, stop)) = &*mm.now.borrow() {
                    stop.store(true, Ordering::Relaxed);
                }
                return;
            }
            "toggle" | "move" | "remove" | "apply" => {
                if mm.state.get() != "ok" {
                    return;
                }
                // the reason is on the page too, but a press must not be silent
                let why = {
                    let bd = mm.board.borrow();
                    (!bd.list.can_change).then(|| bd.list.notice.clone())
                };
                if let Some(why) = why {
                    self.toast(if why.is_empty() {
                        "The mods cannot be changed now."
                    } else {
                        &why
                    });
                    // it may be over by now
                    self.modman_look();
                    return;
                }
                self.modman_change(what);
            }
            _ => return,
        }
        self.modman_push();
    }
    fn modman_change(self: &Rc<Live>, what: &str) {
        let mm = &self.modman;
        match what {
            "toggle" => {
                let flipped = mm.board.borrow_mut().flip();
                if let Some((id, on)) = flipped {
                    self.accept();
                    self.modman_send(if on { "enable" } else { "disable" }, id, None);
                }
            }
            "move" => {
                let (up, why) = {
                    let mut bd = mm.board.borrow_mut();
                    let why = match bd.front() {
                        Some(r) if !r.movable => Some("The order does not matter for this mod."),
                        _ if bd.movables() < 2 => Some("There is no other mod to order it with."),
                        _ => None,
                    };
                    (why.is_none() && bd.lift(), why)
                };
                if up {
                    self.sound("accept-layer");
                } else if let Some(why) = why {
                    self.toast(why);
                }
            }
            "remove" => {
                let front = mm
                    .board
                    .borrow()
                    .front()
                    .map(|r| (r.id.clone(), r.name.clone()));
                if let Some((id, name)) = front {
                    *mm.removing.borrow_mut() = Some((id, name.clone()));
                    self.ask(
                        ASK,
                        &format!("Delete {name}?"),
                        "It is taken out of the game and its files are deleted, the downloaded one too.",
                        &["Delete", "Cancel"],
                    );
                }
            }
            "apply" => {
                self.accept();
                self.modman_send("apply", String::new(), None);
            }
            _ => {}
        }
    }
    /// The question before a delete was answered with yes.
    pub(super) fn modman_remove_yes(self: &Rc<Live>) {
        let mm = &self.modman;
        let Some((id, _)) = mm.removing.borrow_mut().take() else {
            return;
        };
        self.modman_send("remove", id, None);
        self.modman_push();
    }

    /// The page's menu: the mod in front, then the list.
    pub(super) fn modman_menu(&self, key: &str) -> bool {
        let mm = &self.modman;
        if !self.modman_ready(key) {
            return false;
        }
        let row = |id, label: &str, icon, hint: &str| {
            with(&self.act(id, label, icon), &[("hint", s(hint))])
        };
        let mut l = vec![];
        let bd = mm.board.borrow();
        if let Some(r) = bd.front() {
            l.push(row("modman.remove", "Delete this mod", "trash", &r.name));
        }
        l.push(row("modman.add", "Find mods", "search", "on Nexus Mods"));
        if bd.list.rows.iter().any(|r| r.on) {
            l.push(row(
                "modman.apply",
                "Put the mods in again",
                "refresh",
                "after an update of the game",
            ));
        }
        let adding = mm
            .now
            .borrow()
            .as_ref()
            .is_some_and(|(j, _)| matches!(j.work, Work::Install(_)));
        if adding {
            l.push(row("modman.stop", "Stop adding the mod", "stop", ""));
        }
        self.put("Actions", "menu", rows(l));
        self.put(
            "Actions",
            "menu-title",
            s(if bd.list.title.is_empty() {
                "Mods"
            } else {
                &bd.list.title
            }),
        );
        self.put("Actions", "menu-target-id", s(&format!("{MENU}{key}")));
        self.put("Actions", "menu-target-kind", s("mods"));
        self.menu_subtitle();
        self.put("Actions", "menu-depth", n(2.0));
        true
    }
    /// A row of that menu ("modman.<act>").
    pub(super) fn modman_menu_do(self: &Rc<Live>, id: &str) {
        self.close_layers();
        self.modman_act(id.strip_prefix("modman.").unwrap_or(id));
    }

    // ---- the line of changes
    fn modman_send(self: &Rc<Live>, act: &'static str, id: String, to: Option<u32>) {
        if self.modman.fake.get() {
            return;
        }
        let (ext, key) = self.modman.of.borrow().clone();
        self.modman.jobs.borrow_mut().push_back(Job {
            ext,
            key,
            work: Work::Act { act, id, to },
        });
        self.modman_next();
    }
    fn modman_next(self: &Rc<Live>) {
        let mm = &self.modman;
        if mm.now.borrow().is_some() {
            return;
        }
        let Some(job) = mm.jobs.borrow_mut().pop_front() else {
            return;
        };
        let (Some(host), Some(game)) = (self.ext_host(), self.mods_game(&job.key)) else {
            // a file waits for the next time; the rest has nobody to do it
            mm.jobs.borrow_mut().clear();
            if matches!(job.work, Work::Act { .. }) {
                self.toast("Extensions are not running.");
            }
            return;
        };
        let stop = Arc::new(AtomicBool::new(false));
        *mm.now.borrow_mut() = Some((job.clone(), stop.clone()));
        *mm.told.borrow_mut() = Default::default();
        let spawned = std::thread::Builder::new()
            .name("modman".into())
            .spawn(move || {
                let r = run(&host, &game, &job, &stop);
                post(move |l| l.modman_done(job, r));
            });
        if let Err(e) = spawned {
            tracing::warn!("mods: no worker: {e}");
            *mm.now.borrow_mut() = None;
        }
    }
    /// What became of a file that came for this game: the game is the head.
    fn mod_news(&self, kind: &str, text: &str, key: &str) -> Told {
        Told::of(kind, &self.name_of(key), text).opens(OPEN_GAME, key)
    }
    fn modman_done(self: &Rc<Live>, job: Job, r: Ended) {
        let mm = &self.modman;
        *mm.now.borrow_mut() = None;
        *mm.told.borrow_mut() = Default::default();
        match (&job.work, r) {
            (Work::Install(c), Ended::Later(why)) => {
                // the others of this game wait too
                mm.jobs
                    .borrow_mut()
                    .retain(|j| j.key != job.key || !matches!(j.work, Work::Install(_)));
                let said = mm.waits_said.borrow().contains(&c.file);
                if !said {
                    mm.waits_said.borrow_mut().push(c.file.clone());
                    let t = format!("{} waits to go into the game. {why}", c.name);
                    self.tell(&t, self.mod_news("info", &t, &job.key));
                }
                self.modman_again(&job.key);
            }
            (work, Ended::Said(r)) => {
                let mut last = false;
                if let Work::Install(c) = work {
                    if settled(&r) {
                        self.modman_forget(c);
                    } else {
                        last = self.modman_tried(c);
                    }
                }
                match r {
                    Ok(v) => {
                        // what the user did in the list is answered there; a file that came goes in by itself
                        if let Some(t) = v.get("toast").and_then(|t| t.as_str()) {
                            match work {
                                Work::Install(_) => {
                                    self.tell(t, self.mod_news("ok", t, &job.key));
                                }
                                _ => self.toast(t),
                            }
                        }
                    }
                    // the user stopped it
                    Err(CallError::Cancelled) => {}
                    Err(e) => {
                        // what was pressed after it counted on it
                        mm.jobs
                            .borrow_mut()
                            .retain(|j| j.key != job.key || matches!(j.work, Work::Install(_)));
                        let mut text = mods::trouble(&e);
                        if last && let Work::Install(c) = work {
                            text = format!(
                                "{} could not be added. Download it again to try once more. {text}",
                                c.name
                            );
                        }
                        match work {
                            Work::Install(_) => {
                                self.tell(&text, self.mod_news("error", &text, &job.key));
                            }
                            _ => self.toast(&text),
                        }
                    }
                }
            }
            _ => {}
        }
        self.modman_next();
        if !self.modman_busy() {
            // the page and the slot of the game's page tell what is true now
            if mm.of.borrow().1 == job.key {
                self.modman_look();
            }
            // the slot only when that game's page is the last one shown: the answer would fill another game's slot
            if self.page_key() == job.key {
                if let Some(host) = self.ext_host() {
                    host.forget_game(&job.ext, &job.key);
                }
                self.mods_ask_keep(&job.key, true);
            }
        }
        self.modman_push();
    }
    /// The extension tells how far it is.
    pub(super) fn modman_progress(
        self: &Rc<Live>,
        ext: &str,
        fraction: Option<f64>,
        text: &str,
        done: bool,
    ) {
        let mm = &self.modman;
        let ours = mm.now.borrow().as_ref().is_some_and(|(j, _)| j.ext == ext);
        if !ours || done {
            return;
        }
        *mm.told.borrow_mut() = (text.to_string(), fraction);
        self.modman_push();
    }

    // ---- files from the download queue
    /// Who looks after the mods of a game, and the folder their files are downloaded to.
    pub(super) fn modman_for(&self, key: &str) -> Option<(String, PathBuf)> {
        let host = self.ext_host()?;
        let game = self.mods_game(key)?;
        let ext = host.mods_manager(&game)?;
        Some((ext, host.mods_dir(&game)?.join("Downloads")))
    }
    /// A mod file from Nexus Mods is about to be downloaded: when an extension looks after the game's mods the request
    /// is marked as its, goes to its folder, and the file goes into the game once it is there.
    pub(super) fn modman_claim(&self, req: &mut AddRequest, f: FromNexus) {
        let Some((ext, dir)) = self.modman_for(&f.key) else {
            return;
        };
        req.owner = ext.clone();
        req.dir = dir;
        self.modman_coming(|l| {
            l.retain(|c| !(c.owner == ext && c.file == f.file));
            l.push(Coming {
                owner: ext.clone(),
                key: f.key.clone(),
                file: f.file.clone(),
                name: f.name.clone(),
                version: f.version.clone(),
                mod_id: f.mod_id,
                file_id: f.file_id,
                at: now_s(),
                path: PathBuf::new(),
                tries: 0,
            });
        });
    }
    /// Is this finished download a mod file that goes into a game here? (Its extension is not told with `downloads.done`.)
    pub(super) fn modman_owns(&self, r: &dl::Record) -> bool {
        self.modman_coming(|l| l.iter().any(|c| c.owner == r.owner && c.file == r.name))
    }
    /// Read or change the files in mind; a change is written down.
    fn modman_coming<T>(&self, f: impl FnOnce(&mut Vec<Coming>) -> T) -> T {
        let real = !self.trial && std::env::var_os("LCO_FROZEN_NOW").is_none();
        let mut kept = self.modman.coming.borrow_mut();
        let l = kept.get_or_insert_with(|| {
            let raw = if real {
                coming_path()
                    .and_then(|p| std::fs::read(p).ok())
                    .unwrap_or_default()
            } else {
                vec![]
            };
            coming_swept(serde_json::from_slice(&raw).unwrap_or_default(), now_s())
        });
        let before = l.clone();
        let out = f(l);
        if *l != before {
            *l = coming_swept(std::mem::take(l), now_s());
            if real {
                write_coming(l);
            }
        }
        out
    }
    fn modman_forget(&self, c: &Coming) {
        self.modman_coming(|l| l.retain(|x| !(x.owner == c.owner && x.file == c.file)));
        self.modman.waits_said.borrow_mut().retain(|f| *f != c.file);
    }
    /// A file did not go in. True when it was the last try: it is forgotten then.
    fn modman_tried(&self, c: &Coming) -> bool {
        let last = self.modman_coming(|l| {
            l.iter_mut()
                .find(|x| x.owner == c.owner && x.file == c.file)
                .is_none_or(|x| {
                    x.tries = x.tries.saturating_add(1);
                    x.tries >= TRIES
                })
        });
        if last {
            self.modman_forget(c);
        }
        last
    }
    /// A file waits: look again in a while. A game that runs tells when it ends, no need to look then.
    fn modman_again(self: &Rc<Live>, key: &str) {
        let mm = &self.modman;
        if mm.again.get() || self.running_keys().iter().any(|k| k == key) {
            return;
        }
        let Some(wait) = look_again(mm.agains.get()) else {
            return;
        };
        mm.again.set(true);
        mm.agains.set(mm.agains.get() + 1);
        let me = Rc::downgrade(self);
        slint::Timer::single_shot(wait, move || {
            let Some(l) = me.upgrade() else { return };
            l.modman.again.set(false);
            l.modman_line_up();
        });
    }
    /// Something happened (a download is done, a game ended, the extensions started): finished files go into their game.
    pub(super) fn modman_due(self: &Rc<Live>) {
        self.modman.agains.set(0);
        self.modman_line_up();
    }
    /// Finished files go in line for their game. One that cannot go in now waits (`modman_again`).
    fn modman_line_up(self: &Rc<Live>) {
        if self.modman_coming(|l| l.is_empty()) {
            return;
        }
        let mine = self.modman_coming(|l| l.clone());
        let mut records: Vec<dl::Record> = vec![];
        let mut owners: Vec<&str> = mine.iter().map(|c| c.owner.as_str()).collect();
        owners.sort_unstable();
        owners.dedup();
        for o in owners {
            records.extend(self.downloads_records_of(o));
        }
        let due = coming_due(&mine, &records);
        if !due.is_empty() && self.ext_host().is_none() {
            // `ext_started` comes back here
            self.mods_host_wake();
            return;
        }
        for c in due {
            let job = Job {
                ext: c.owner.clone(),
                key: c.key.clone(),
                work: Work::Install(c),
            };
            let there = self.modman.jobs.borrow().contains(&job)
                || self
                    .modman
                    .now
                    .borrow()
                    .as_ref()
                    .is_some_and(|(j, _)| *j == job);
            if !there {
                self.modman.jobs.borrow_mut().push_back(job);
            }
        }
        self.modman_next();
        self.modman_push();
    }
}

fn write_coming(l: &[Coming]) {
    let Some(path) = coming_path() else {
        return;
    };
    let r = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| {
            let tmp = path.with_extension("json.new");
            std::fs::write(&tmp, serde_json::to_vec_pretty(l).unwrap_or_default())?;
            std::fs::rename(&tmp, &path)
        });
    if let Err(e) = r {
        tracing::warn!("mods: {}: {e}", path.display());
    }
}

/// One change, off the UI thread.
fn run(host: &lco_ext::host::ExtHost, game: &GameRef, job: &Job, stop: &AtomicBool) -> Ended {
    match &job.work {
        Work::Act { act, id, to } => {
            Ended::Said(host.mods_act(&job.ext, game, act, id, *to, Some(stop)))
        }
        Work::Install(c) => {
            // a game that runs, is being updated or has mods that need a look first: the file waits
            match host.mods_list(&job.ext, game) {
                Ok(l) if !l.can_change => return Ended::Later(l.notice),
                Ok(_) => {}
                Err(e) => return Ended::Said(Err(e)),
            }
            let file = ModFile {
                path: c.path.clone(),
                name: c.name.clone(),
                version: c.version.clone(),
                mod_id: c.mod_id,
                file_id: c.file_id,
            };
            let r = host.mods_install(&job.ext, game, &file, Some(stop));
            // the game was started, or an update began, in between
            if !settled(&r)
                && let Ok(l) = host.mods_list(&job.ext, game)
                && !l.can_change
            {
                return Ended::Later(l.notice);
            }
            Ended::Said(r)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, order: u32) -> ModRow {
        ModRow {
            id: id.into(),
            name: id.into(),
            on: true,
            order,
            movable: order > 0,
            ..Default::default()
        }
    }
    fn board(rows: Vec<ModRow>) -> Board {
        let mut bd = Board::default();
        bd.take(ModList {
            can_change: true,
            rows,
            ..Default::default()
        });
        bd
    }
    fn ids(bd: &Board) -> String {
        bd.list.rows.iter().map(|r| r.id.as_str()).collect()
    }

    #[test]
    fn a_mod_moves_among_the_ones_whose_order_counts() {
        let mut bd = board(vec![row("a", 1), row("b", 2), row("c", 3), row("x", 0)]);
        assert!(!bd.step(false), "nothing is picked up");
        assert!(bd.lift());
        assert!(!bd.lift(), "it is in the hand already");
        assert!(!bd.step(true), "it is the first");
        assert!(bd.step(false) && bd.step(false));
        assert!(!bd.step(false), "never below a mod without an order");
        assert_eq!(ids(&bd), "bcax");
        assert_eq!(
            bd.list.rows.iter().map(|r| r.order).collect::<Vec<_>>(),
            [1, 2, 3, 0]
        );
        // the cursor does not leave the mod in the hand
        bd.select(0);
        assert_eq!(bd.cursor, 2);
        assert_eq!(bd.put_down(), Some(("a".into(), 3)));
        assert_eq!(bd.put_down(), None);
        // back where it was: nothing to tell
        assert!(bd.lift() && bd.step(true) && bd.step(false));
        assert_eq!(bd.put_down(), None);
        // and a move given up
        assert!(bd.lift() && bd.step(true) && bd.put_back());
        assert_eq!((ids(&bd).as_str(), bd.cursor), ("bcax", 2));
        bd.select(3);
        assert!(!bd.lift(), "the order does not matter for x");
    }

    #[test]
    fn the_cursor_stays_on_its_mod() {
        let mut bd = board(vec![row("a", 1), row("b", 2), row("c", 3)]);
        bd.select(9);
        assert_eq!(bd.cursor, 2);
        let l = |rows| ModList {
            rows,
            ..Default::default()
        };
        bd.take(l(vec![row("c", 1), row("a", 2), row("b", 3)]));
        assert_eq!(bd.cursor, 0);
        // its mod is gone: the place is kept, and the last one when the list got shorter
        bd.select(1);
        bd.take(l(vec![row("c", 1), row("b", 2)]));
        assert_eq!(bd.cursor, 1);
        bd.take(l(vec![row("d", 1)]));
        assert_eq!(bd.cursor, 0);
        bd.take(l(vec![]));
        assert_eq!((bd.cursor, bd.front()), (0, None));
        assert_eq!(bd.flip(), None);
        bd.select(4);
        assert_eq!(bd.cursor, 0);
    }

    #[test]
    fn a_switch_shows_at_once() {
        let mut bd = board(vec![row("a", 0)]);
        assert_eq!(bd.flip(), Some(("a".into(), false)));
        assert!(!bd.list.rows[0].on);
        assert_eq!(bd.flip(), Some(("a".into(), true)));
    }

    #[test]
    fn the_order_is_told_in_words() {
        assert_eq!(order_words(&row("a", 2), 5), "Place 2 of 5 in the order");
        assert_eq!(
            order_words(&row("a", 1), 1),
            "The only mod whose order counts"
        );
        assert_eq!(
            order_words(&row("a", 0), 5),
            "The order does not matter for this mod"
        );
    }

    #[test]
    fn a_file_is_kept_until_there_is_a_last_word_on_it() {
        let no = |code| {
            Err(CallError::Remote {
                code,
                message: "no".into(),
                data: None,
            })
        };
        assert!(settled(&Ok(serde_json::Value::Null)));
        assert!(settled(&Err(CallError::Cancelled)));
        assert!(settled(&no(lco_ext::codes::INVALID_PARAMS)));
        assert!(!settled(&no(lco_ext::codes::UNAVAILABLE)));
        assert!(!settled(&no(lco_ext::codes::INTERNAL)));
        assert!(!settled(&Err(CallError::Timeout)));
        assert!(!settled(&Err(CallError::Crashed("it fell over".into()))));
        // a list written by an older build has no count
        let old: Coming = serde_json::from_str(
            r#"{"owner":"a","key":"49","file":"f.zip","name":"F","version":"1","mod_id":1,"file_id":2,"at":3}"#,
        )
        .unwrap();
        assert_eq!(old.tries, 0);
    }
    #[test]
    fn a_waiting_file_is_looked_at_soon_then_seldom_then_no_more() {
        let s = |n| look_again(n).map(|d| d.as_secs());
        assert_eq!(
            (s(0), s(5), s(6), s(35)),
            (Some(5), Some(5), Some(60), Some(60))
        );
        assert_eq!(s(36), None);
    }
    #[test]
    fn a_file_goes_in_when_its_download_is_done() {
        let c = |file: &str, at| Coming {
            owner: "app.mods".into(),
            key: "lutris:49".into(),
            file: file.into(),
            at,
            ..Default::default()
        };
        let r = |name: &str, owner: &str, state, path: &str| dl::Record {
            name: name.into(),
            owner: owner.into(),
            state,
            path: path.into(),
            ..Default::default()
        };
        let coming = vec![c("one", 5), c("two", 5), c("three", 5)];
        let due = coming_due(
            &coming,
            &[
                r("one", "app.mods", dl::State::Active, "/m/one.zip"),
                r("two", "app.mods", dl::State::Done, "/m/two.zip"),
                r("three", "", dl::State::Done, "/m/three.zip"),
            ],
        );
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].path, PathBuf::from("/m/two.zip"));
        // what is written down has no address and no path, and old or too many ones go
        let text = serde_json::to_string(&due).unwrap();
        assert!(!text.contains("/m/"), "{text}");
        assert_eq!(coming_swept(coming.clone(), 5 + COMING_AGE), vec![]);
        let many = (0..60).map(|i| c(&i.to_string(), 5)).collect();
        let kept = coming_swept(many, 6);
        assert_eq!((kept.len(), kept[0].file.as_str()), (50, "10"));
    }
}
