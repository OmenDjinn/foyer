//! 1.40: the Mods menu of a game: the page "nexus" with two tabs, Browse (Nexus Mods, `nexus.rs`) and Manage (the mods of the
//! game, `modman.rs`, and its downloads, `downloads.rs`). This file owns which tab, sub tab and row is in front and words what
//! Manage shows; the lists themselves stay where they are.
use super::shaders;
use super::*;
use lco_core::downloads as dl;
use lco_core::nexus as nx;

const TABS: [&str; 2] = ["Browse", "Manage"];
const SUBS: [&str; 3] = ["Installed", "Load order", "Downloads"];
const INSTALLED: usize = 0;
const ORDER: usize = 1;
const DOWNLOADS: usize = 2;

const NO_MANAGER: &str = "No mod manager looks after this game. Its downloads are under Downloads.";

#[derive(Default)]
pub(super) struct ModsMenu {
    /// the theme is older than 1.40: no menu, the pages "nexus" and "mods" stand alone
    flat: Cell<bool>,
    /// whose menu it is; "" = Nexus Mods is open without a game
    key: RefCell<String>,
    /// the tab in front: Manage, else Browse
    manage: Cell<bool>,
    /// the sub tab of Manage
    sub: Cell<usize>,
    /// the mod that was in front in Installed and in Load order
    front: RefCell<[String; 2]>,
    /// the download in front, and where it stood (it may be gone by the next look)
    file: RefCell<String>,
    file_at: Cell<usize>,
    /// a mod manager that could look after the game but is switched off
    off: RefCell<Option<String>>,
    /// the extension host did not stand
    no_host: Cell<bool>,
    pushed: RefCell<HashMap<&'static str, String>>,
    /// the words of the keys as last put (`mods_prompts` reads them on every poll)
    prompts: RefCell<Vec<(String, String)>>,
    /// Browse: what A, X, Y and Start do now, as the Nexus page put it last
    browse_words: Cell<[&'static str; 4]>,
}

/// One row of Manage.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    id: String,
    name: String,
    value: String,
    number: String,
    switched: i64,
    progress: f64,
}

/// Everything `ModsMenu` says about the tab in front.
#[derive(Clone, Debug, PartialEq)]
struct Face {
    state: &'static str,
    state_text: String,
    count: String,
    rows: Vec<Row>,
    cursor: Option<usize>,
    head: String,
    facts: Vec<(&'static str, String)>,
    note: String,
    foot: String,
    progress: f64,
    percent: String,
    left: String,
    right: String,
    notice: String,
    act: &'static str,
    x: &'static str,
    start: &'static str,
}
impl Default for Face {
    fn default() -> Face {
        Face {
            state: "",
            state_text: String::new(),
            count: String::new(),
            rows: vec![],
            cursor: None,
            head: String::new(),
            facts: vec![],
            note: String::new(),
            foot: String::new(),
            progress: -1.0,
            percent: String::new(),
            left: String::new(),
            right: String::new(),
            notice: String::new(),
            act: "",
            x: "",
            start: "",
        }
    }
}

/// A step along tabs that end: `None` = there is no tab on that side.
fn step(at: usize, d: i64, len: usize) -> Option<usize> {
    let to = i64::try_from(at).ok()?.checked_add(d.signum())?;
    usize::try_from(to).ok().filter(|t| d != 0 && *t < len)
}

/// "1 mod", "9 mods"
fn mods_text(n: usize) -> String {
    format!("{n} {}", if n == 1 { "mod" } else { "mods" })
}

/// The words of a list that has no rows to show.
fn waiting(state: &'static str, failed: &str) -> Face {
    Face {
        state: if state.is_empty() { "starting" } else { state },
        state_text: match state {
            "failed" => failed.to_string(),
            "empty" => {
                "No mods yet. The ones you download from Nexus Mods show up here.".to_string()
            }
            _ => "Looking at the mods...".to_string(),
        },
        act: match state {
            "failed" => "Look again",
            "empty" => "Find mods",
            _ => "",
        },
        ..Face::default()
    }
}

/// Manage, Installed: every mod with its switch.
fn installed_face(bd: &modman::Board, state: &'static str, failed: &str) -> Face {
    let list = &bd.list;
    if state != "ok" || list.rows.is_empty() {
        let mut f = waiting(state, failed);
        f.notice = list.notice.clone();
        return f;
    }
    let of = bd.movables();
    let on = list.rows.iter().filter(|r| r.on).count();
    let mut f = Face {
        state: "ok",
        count: format!("{}, {on} on", mods_text(list.rows.len())),
        notice: list.notice.clone(),
        cursor: Some(bd.cursor.min(list.rows.len() - 1)),
        rows: list
            .rows
            .iter()
            .map(|r| Row {
                id: r.id.clone(),
                name: r.name.clone(),
                value: r.version.clone(),
                number: String::new(),
                switched: if r.on { 2 } else { 1 },
                progress: -1.0,
            })
            .collect(),
        ..Face::default()
    };
    if let Some(r) = f.cursor.and_then(|i| list.rows.get(i)) {
        f.head = r.name.clone();
        f.facts = vec![("State", if r.on { "On" } else { "Off" }.to_string())];
        if !r.version.is_empty() {
            f.facts.push(("Version", r.version.clone()));
        }
        if !r.detail.is_empty() {
            f.facts.push(("Kind", r.detail.clone()));
        }
        f.facts.push((
            "Place in the order",
            if r.movable {
                format!("{} of {of}", r.order)
            } else {
                "Not needed".into()
            },
        ));
        f.note = r.note.clone();
        if list.can_change {
            f.act = if r.on { "Turn off" } else { "Turn on" };
        }
        f.start = "Delete and more";
    }
    f
}

/// Manage, Load order: only the mods whose order counts, they come first in the board.
fn order_face(bd: &modman::Board, state: &'static str, failed: &str) -> Face {
    let list = &bd.list;
    let of = bd.movables();
    if state != "ok" {
        let mut f = waiting(state, failed);
        f.notice = list.notice.clone();
        return f;
    }
    if of == 0 {
        return Face {
            state: "empty",
            state_text: "None of the mods needs a place in the order.".into(),
            notice: list.notice.clone(),
            ..Face::default()
        };
    }
    let held = bd.lifted.is_some();
    let mut f = Face {
        state: "ok",
        count: "Number 1 loads first".into(),
        foot: "Only mods where the order matters are listed here.".into(),
        notice: list.notice.clone(),
        cursor: Some(bd.cursor.min(of - 1)),
        rows: list
            .rows
            .iter()
            .take(of)
            .enumerate()
            .map(|(i, r)| Row {
                id: r.id.clone(),
                name: r.name.clone(),
                value: if r.on { "" } else { "off" }.into(),
                number: (i + 1).to_string(),
                switched: 0,
                progress: -1.0,
            })
            .collect(),
        ..Face::default()
    };
    if let Some((i, r)) = f.cursor.and_then(|i| list.rows.get(i).map(|r| (i, r))) {
        f.head = r.name.clone();
        f.facts = vec![("Place", format!("{} of {of}", i + 1))];
        f.note = if held {
            "Move it with up and down, then put it down."
        } else if of < 2 {
            "It is the only mod whose order counts."
        } else {
            "When two mods change the same thing, the one that loads first wins."
        }
        .into();
        if held {
            f.act = "Put down";
        } else {
            if list.can_change && of > 1 {
                f.act = "Pick up";
            }
            f.start = "Delete and more";
        }
    }
    f
}

fn prompt(key: &str, label: &str) -> (String, String) {
    (key.to_string(), label.to_string())
}

/// A prompt per key that has a word ("" = the key does nothing now).
pub(super) fn word_prompts(words: &[(&str, &str)]) -> Vec<(String, String)> {
    words
        .iter()
        .filter(|(_, word)| !word.is_empty())
        .map(|(key, word)| prompt(key, word))
        .collect()
}

/// Browse: the words the Nexus page put for A, X, Y and Start.
fn browse_prompts(words: &[&str; 4]) -> Vec<(String, String)> {
    let [a, x, y, start] = *words;
    word_prompts(&[
        ("a", a),
        ("x", x),
        ("y", y),
        ("start", start),
        ("b", "Back"),
    ])
}

/// Manage: what the row in front allows; a mod in the hand has keys of its own.
fn manage_prompts(f: &Face, held: bool) -> Vec<(String, String)> {
    if held {
        return vec![
            prompt("dpad", "Move"),
            prompt("a", f.act),
            prompt("b", "Put back"),
        ];
    }
    let mut p: Vec<_> = [("a", f.act), ("x", f.x), ("start", f.start)]
        .iter()
        .filter(|(_, word)| !word.is_empty())
        .map(|(key, word)| prompt(key, word))
        .collect();
    p.push(prompt("b", "Back"));
    p
}

/// The word at the end of a download's row, and beside its bar.
fn file_word(r: &dl::Record) -> String {
    match r.state {
        dl::State::Active => dl::percent_text(r.progress()),
        dl::State::Waiting => "waiting".into(),
        dl::State::Paused => "paused".into(),
        dl::State::Done => "done".into(),
        dl::State::Failed => "failed".into(),
    }
}

/// Manage, Downloads: the files of this game. `name` = how a record is called, `managed` = a mod manager takes them in.
fn files_face(
    rs: &[dl::Record],
    at: usize,
    managed: bool,
    name: impl Fn(&dl::Record) -> String,
    saved_in: impl Fn(&dl::Record) -> String,
) -> Face {
    if rs.is_empty() {
        return Face {
            state: "empty",
            state_text: "Nothing downloaded for this game yet.".into(),
            act: "Find mods",
            ..Face::default()
        };
    }
    let count = |f: fn(dl::State) -> bool| rs.iter().filter(|r| f(r.state)).count();
    let failed = count(|s| s == dl::State::Failed);
    let words: Vec<String> = [
        (count(|s| !s.finished()), "on the way"),
        (count(|s| s == dl::State::Done), "done"),
        (failed, "failed"),
    ]
    .iter()
    .filter(|(k, _)| *k > 0)
    .map(|(k, w)| format!("{k} {w}"))
    .collect();
    let at = at.min(rs.len() - 1);
    let mut f = Face {
        state: "ok",
        count: words.join(", "),
        cursor: Some(at),
        rows: rs
            .iter()
            .map(|r| Row {
                id: r.id.clone(),
                name: name(r),
                value: file_word(r),
                number: String::new(),
                switched: 0,
                progress: if r.state.finished() || r.total == 0 {
                    -1.0
                } else {
                    f64::from(r.progress())
                },
            })
            .collect(),
        ..Face::default()
    };
    let r = &rs[at];
    f.head = name(r);
    if r.state != dl::State::Failed {
        f.progress = f64::from(r.progress());
        f.percent = dl::percent_text(r.progress());
        f.left = dl::size_of_text(r.done, r.total);
        f.right = match r.state {
            dl::State::Active if r.speed > 0 => dl::rate_text(r.speed),
            dl::State::Active => String::new(),
            _ => file_word(r),
        };
    }
    f.note = match r.state {
        dl::State::Failed if r.error.is_empty() => "The download failed.".into(),
        dl::State::Failed => r.error.clone(),
        dl::State::Active => r.left().map(dl::left_text).unwrap_or_default(),
        dl::State::Done if managed => {
            "The file is here. Mods that are in the game are listed in Installed.".into()
        }
        dl::State::Done => saved_in(r),
        dl::State::Waiting if !r.hold.is_empty() => {
            format!("It is {}, and goes on by itself.", r.hold)
        }
        _ => String::new(),
    };
    (f.act, f.x) = match r.state {
        dl::State::Active | dl::State::Waiting => ("Pause", "Cancel"),
        dl::State::Paused => ("Resume", "Cancel"),
        dl::State::Failed => ("Try again", "Remove"),
        dl::State::Done => (if managed { "Open" } else { "" }, "Remove"),
    };
    f
}

impl Live {
    /// The theme in front knows no menu (its `api` is older than 1.40).
    pub(crate) fn mods_menu_flat(&self) {
        self.mods_menu.flat.set(true);
    }
    pub(super) fn mods_menu_is_flat(&self) -> bool {
        self.mods_menu.flat.get()
    }
    /// The page "nexus" is a game's menu.
    pub(super) fn mods_menu_on(&self) -> bool {
        !self.mods_menu.flat.get() && !self.mods_menu.key.borrow().is_empty()
    }
    /// The menu is the page in front.
    fn mods_menu_here(&self) -> bool {
        let top = self.top();
        self.mods_menu_on() && top.page == "nexus" && top.params == *self.mods_menu.key.borrow()
    }
    /// Manage is in front (the list of mods is looked at).
    pub(super) fn mods_menu_shows(&self, key: &str) -> bool {
        self.mods_menu_here() && *self.mods_menu.key.borrow() == key
    }
    /// An extension looks after the mods of the menu's game.
    fn mods_menu_managed(&self) -> bool {
        self.modman_ready(&self.mods_menu.key.borrow())
    }
    /// What the keys of the menu do, for the prompts at the foot of the screen (`Live::poll` puts them in `Input.hints`); None
    /// without a menu, and in NXE on a mod's own page and its files (it has a legend of its own there). `tabs`: the keys are on
    /// the tabs of the page (its zone "tabs"; NXE has none), where A goes back into the list.
    pub(super) fn mods_prompts(&self, tabs: bool) -> Option<Vec<(String, String)>> {
        let mm = &self.mods_menu;
        let on_mod =
            !mm.manage.get() && matches!(self.nexus.page.borrow().as_str(), "mod" | "files");
        if on_mod && self.theme_id.is_none() {
            return None;
        }
        let mut p = mm.prompts.borrow().clone();
        // (NXE has no words for it, as ever)
        if self.theme_id.is_some() && mm.manage.get() && !self.mods_menu_locked() {
            // before B, which is always the last
            let at = p.len().checked_sub(1)?;
            p.insert(at, prompt("dpad-h", "Tab"));
        }
        if tabs && !p.is_empty() {
            p.retain(|(k, _)| k != "a");
            p.insert(0, prompt("a", "Select"));
        }
        if p.is_empty() {
            return self.nexus_bare_prompts();
        }
        Some(p)
    }
    /// NXE's Nexus page outside a game's menu with nothing in its list: only the keys that do something then.
    fn nexus_bare_prompts(&self) -> Option<Vec<(String, String)>> {
        let nx = &self.nexus;
        if self.theme_id.is_some()
            || self.mods_menu_on()
            || matches!(nx.page.borrow().as_str(), "mod" | "files")
            || !nx.rows.borrow().is_empty()
            || nx.loading.get()
        {
            return None;
        }
        let words = self.mods_menu.browse_words.get();
        let mut p = browse_prompts(&words);
        // the tabs are searches: they turn only where one can be made
        if !words[1].is_empty() {
            let at = p.iter().position(|(k, _)| k == "start" || k == "b")?;
            p.insert(at, prompt("lb+rb", "Tabs"));
        }
        Some(p)
    }
    /// The Nexus page put its words: the prompts of Browse follow them.
    pub(super) fn mods_menu_browse_words(&self, words: [&'static str; 4]) {
        let mm = &self.mods_menu;
        mm.browse_words.set(words);
        if self.mods_menu_on() && !mm.manage.get() {
            *mm.prompts.borrow_mut() = browse_prompts(&words);
        }
    }
    /// The mod in the hand belongs to this menu: its tabs stand still.
    fn mods_menu_locked(&self) -> bool {
        self.mods_menu_managed() && self.modman.board.borrow().lifted.is_some()
    }
    /// The tabs are there to be changed: the page is a menu, nothing is in the hand, and no mod is open over Browse.
    fn mods_menu_free(&self) -> bool {
        let mm = &self.mods_menu;
        self.mods_menu_on()
            && !self.mods_menu_locked()
            && (mm.manage.get() || !matches!(self.nexus.page.borrow().as_str(), "mod" | "files"))
    }

    /// GamePage.open-mods(), "Mods" in a game's Options: the menu of a game. A game nobody has looked up on Nexus Mods yet is looked up now,
    /// or shows Manage when a mod manager looks after it or could, if it were on (the first time: after that it comes back as it was left).
    pub(super) fn mods_menu_open(self: &Rc<Live>, key: &str) {
        let first = *self.mods_menu.key.borrow() != key;
        self.go("home", key, "nexus");
        if !self.mods_menu_shows(key) {
            return;
        }
        if first && self.mods_menu.off.borrow().is_some() {
            // its mod manager is off: Manage says so and leads to its switch
            self.mods_menu_show(true);
            return;
        }
        if self.nexus_mapping(key).is_some() {
            return;
        }
        if self.mods_menu_managed() {
            if first {
                self.mods_menu_show(true);
            }
        } else {
            self.nexus_for_game(key);
        }
    }
    /// The page "nexus" opens (`params` = the game, "" = none). The same game comes back as it was left.
    pub(super) fn mods_menu_enter(self: &Rc<Live>, params: &str) {
        let mm = &self.mods_menu;
        if mm.flat.get() {
            return;
        }
        if *mm.key.borrow() != params {
            *mm.key.borrow_mut() = params.to_string();
            mm.manage.set(false);
            mm.sub.set(INSTALLED);
            *mm.front.borrow_mut() = Default::default();
            mm.file.borrow_mut().clear();
            mm.file_at.set(0);
        }
        self.mods_menu_manager();
        self.mods_menu_put();
    }
    /// Browse or Manage comes to the front, whatever was there.
    pub(super) fn mods_menu_show(self: &Rc<Live>, manage: bool) {
        if self.mods_menu_on() && self.mods_menu.manage.replace(manage) != manage {
            self.mods_menu_put();
        }
    }
    /// Who looks after the game's mods? Its list is asked for.
    fn mods_menu_manager(self: &Rc<Live>) {
        let key = self.mods_menu.key.borrow().clone();
        *self.mods_menu.off.borrow_mut() = None;
        if key.is_empty() || (self.modman.fake.get() && self.modman_ready(&key)) {
            return;
        }
        let (Some(host), Some(game)) = (self.ext_host(), self.mods_game(&key)) else {
            self.mods_host_wake();
            return;
        };
        match host.mods_manager(&game) {
            Some(ext) => {
                self.modman_set(&ext, &key);
                self.modman_look();
                self.modman_due();
            }
            None => {
                *self.mods_menu.off.borrow_mut() = host.mods_manager_off(&game);
                self.modman_clear();
            }
        }
    }
    /// The extension host stands now (or did not): the menu in front asks again who looks after its game.
    pub(super) fn mods_menu_host(self: &Rc<Live>, stands: bool) {
        self.mods_menu.no_host.set(!stands);
        if self.mods_menu_here() {
            self.mods_menu_manager();
            self.mods_menu_put();
        }
    }

    /// ModsMenu.refresh
    pub(crate) fn mods_menu_refresh(self: &Rc<Live>) {
        if !self.mods_menu_on() || self.mods_menu_locked() {
            return;
        }
        if self.mods_menu_managed() {
            self.modman_refresh();
        } else {
            self.mods_menu_manager();
        }
        self.mods_menu_put();
    }
    pub(crate) fn mods_menu_step_tab(self: &Rc<Live>, d: i64) {
        let at = usize::from(self.mods_menu.manage.get());
        if let Some(to) = step(at, d, TABS.len()) {
            self.mods_menu_set_tab(to as i64);
        }
    }
    pub(crate) fn mods_menu_set_tab(self: &Rc<Live>, i: i64) {
        let mm = &self.mods_menu;
        if !self.mods_menu_free() || !(0..TABS.len() as i64).contains(&i) {
            return;
        }
        if mm.manage.replace(i == 1) != (i == 1) {
            self.tab_sound();
            self.mods_menu_put();
        }
    }
    pub(crate) fn mods_menu_step_sub(self: &Rc<Live>, d: i64) {
        let (at, len) = if self.mods_menu.manage.get() {
            (self.mods_menu.sub.get(), SUBS.len())
        } else {
            (
                usize::try_from(self.nexus.tab.get()).unwrap_or(0),
                nx::TABS.len(),
            )
        };
        if let Some(to) = step(at, d, len) {
            self.mods_menu_set_sub(to as i64);
        }
    }
    pub(crate) fn mods_menu_set_sub(self: &Rc<Live>, i: i64) {
        let mm = &self.mods_menu;
        let Ok(to) = usize::try_from(i) else { return };
        if !self.mods_menu_free() {
            return;
        }
        if !mm.manage.get() {
            if to < nx::TABS.len() && i64::from(self.nexus.tab.get()) != i {
                self.tab_sound();
                self.nexus_set_tab(i);
            }
            return;
        }
        let was = mm.sub.get();
        if to >= SUBS.len() || to == was {
            return;
        }
        // one board carries Installed and Load order: each finds the mod it had in front again
        if self.mods_menu_managed() {
            let mut bd = self.modman.board.borrow_mut();
            let mut front = mm.front.borrow_mut();
            if was < DOWNLOADS {
                front[was] = bd.front().map(|r| r.id.clone()).unwrap_or_default();
            }
            if to < DOWNLOADS {
                let len = if to == ORDER {
                    bd.movables()
                } else {
                    bd.list.rows.len()
                };
                let at = bd.list.rows[..len]
                    .iter()
                    .position(|r| r.id == front[to])
                    .unwrap_or(0);
                bd.select(at as i64);
            }
        }
        mm.sub.set(to);
        self.tab_sound();
        self.mods_menu_put();
    }
    pub(crate) fn mods_menu_select(self: &Rc<Live>, i: i64) {
        let mm = &self.mods_menu;
        if !self.mods_menu_on() || !mm.manage.get() {
            return;
        }
        if mm.sub.get() == DOWNLOADS {
            let rs = self.mods_menu_files();
            if let Some(r) = usize::try_from(i).ok().and_then(|i| rs.get(i)) {
                *mm.file.borrow_mut() = r.id.clone();
                mm.file_at.set(i as usize);
            }
            self.mods_menu_put();
            return;
        }
        let len = {
            let bd = self.modman.board.borrow();
            if mm.sub.get() == ORDER {
                bd.movables()
            } else {
                bd.list.rows.len()
            }
        };
        if self.mods_menu_managed() && (0..len as i64).contains(&i) {
            self.modman_select(i);
        }
    }
    pub(crate) fn mods_menu_act(self: &Rc<Live>, what: &str) {
        let mm = &self.mods_menu;
        if !self.mods_menu_on() {
            return;
        }
        if !mm.manage.get() {
            if matches!(what, "act" | "x" | "y" | "start") {
                self.nexus_act(what);
            }
            return;
        }
        if self.mods_menu_locked() {
            match what {
                "act" => self.modman_act("drop"),
                "up" | "down" | "cancel" => self.modman_act(what),
                _ => {}
            }
            return;
        }
        let face = self.mods_menu_face();
        let key = mm.key.borrow().clone();
        match (what, face.act, face.start) {
            ("act", "", _) | ("start", _, "") => {}
            ("act", "Find mods", _) => {
                self.accept();
                self.nexus_for_game(&key);
            }
            ("act", "Look again", _) => {
                self.accept();
                self.mods_menu_refresh();
            }
            ("act", "Open Extensions", _) => {
                self.accept();
                let name = mm.off.borrow().clone().unwrap_or_default();
                self.go("extensions", &name, "");
            }
            ("act" | "x", ..) if mm.sub.get() == DOWNLOADS => {
                self.mods_menu_file(if what == "x" { face.x } else { face.act })
            }
            ("act", ..) if mm.sub.get() == ORDER => self.modman_act("move"),
            ("act", ..) => self.modman_act("toggle"),
            ("start", ..) => self.modman_act("more"),
            _ => {}
        }
    }
    /// What A and X do to the download in front (their word says what).
    fn mods_menu_file(self: &Rc<Live>, word: &str) {
        let mm = &self.mods_menu;
        let rs = self.mods_menu_files();
        let Some(r) = rs.get(self.mods_menu_file_at(&rs)) else {
            return;
        };
        let what = match word {
            "Pause" => "pause",
            "Resume" => "resume",
            "Try again" => "retry",
            "Cancel" => "cancel",
            "Remove" => "remove",
            "Open" => {
                mm.sub.set(INSTALLED);
                self.accept();
                self.mods_menu_put();
                return;
            }
            _ => return,
        };
        // the row stays in front while its state changes, and its place when it goes
        mm.file_at.set(self.mods_menu_file_at(&rs));
        *mm.file.borrow_mut() = r.id.clone();
        self.accept();
        self.downloads_do(&r.id, what);
    }

    /// This game's files, in the order the page Downloads has.
    fn mods_menu_files(&self) -> Vec<dl::Record> {
        let key = self.mods_menu.key.borrow().clone();
        let mut dirs: Vec<PathBuf> = Vec::new();
        if let Some((_, dir)) = self.modman_for(&key) {
            dirs.push(dir);
        }
        if let Some((_, name)) = self.nexus_mapping(&key) {
            dirs.push(self.downloads_folder().join(dl::safe_name(&name)));
        }
        let mine: Vec<dl::Record> = if self.modman.fake.get() {
            made_up_files()
        } else {
            self.downloads_records()
                .into_iter()
                .filter(|r| dirs.iter().any(|d| Path::new(&r.dir) == d))
                .collect()
        };
        dl::sections(&mine)
            .iter()
            .flat_map(|sec| sec.rows.iter().map(|i| mine[*i].clone()))
            .collect()
    }
    fn mods_menu_file_at(&self, rs: &[dl::Record]) -> usize {
        let id = self.mods_menu.file.borrow();
        rs.iter()
            .position(|r| r.id == *id)
            .unwrap_or_else(|| self.mods_menu.file_at.get().min(rs.len().saturating_sub(1)))
    }

    fn mods_menu_face(&self) -> Face {
        let mm = &self.mods_menu;
        if mm.sub.get() == DOWNLOADS {
            let rs = self.mods_menu_files();
            return files_face(
                &rs,
                self.mods_menu_file_at(&rs),
                self.mods_menu_managed(),
                downloads::shown_name,
                |r| match r.dir.is_empty() {
                    true => String::new(),
                    false => format!("Saved in {}.", downloads::dir_text(Path::new(&r.dir))),
                },
            );
        }
        if self.mods_menu_managed() {
            let bd = self.modman.board.borrow();
            let failed = self.modman.failed.borrow();
            let state = self.modman.state.get();
            return if mm.sub.get() == ORDER {
                order_face(&bd, state, &failed)
            } else {
                installed_face(&bd, state, &failed)
            };
        }
        if let Some(name) = &*mm.off.borrow() {
            return Face {
                state: "none",
                state_text: format!(
                    "{name} can look after the mods of this game, but it is off. Turn it on in Extensions."
                ),
                act: "Open Extensions",
                ..Face::default()
            };
        }
        if self.ext_host().is_none() && !mm.no_host.get() && self.ext_installed_any() {
            return waiting("starting", "");
        }
        Face {
            state: "none",
            state_text: NO_MANAGER.into(),
            ..Face::default()
        }
    }

    /// Something the menu shows may have changed: it is said again when the menu is in front.
    pub(super) fn mods_menu_push(&self) {
        if self.mods_menu_here() {
            self.mods_menu_put();
        }
    }
    fn mods_menu_put(&self) {
        let mm = &self.mods_menu;
        if mm.flat.get() {
            return;
        }
        let key = mm.key.borrow().clone();
        let on = !key.is_empty();
        let manage = on && mm.manage.get();
        let mut face = Face::default();
        if manage {
            // a list that came anew may have left the cursor on a mod without a place
            if mm.sub.get() == ORDER && self.mods_menu_managed() {
                let mut bd = self.modman.board.borrow_mut();
                let of = bd.movables();
                if of > 0 && bd.cursor >= of {
                    bd.select(of as i64 - 1);
                }
            }
            face = self.mods_menu_face();
            // the bar stays on the download it is on, also when nobody has moved it yet and the row above it goes
            if mm.sub.get() == DOWNLOADS
                && let Some(i) = face.cursor
                && let Some(r) = face.rows.get(i)
            {
                *mm.file.borrow_mut() = r.id.clone();
                mm.file_at.set(i);
            }
        }
        let subs: &[&str] = match (on, manage) {
            (false, _) => &[],
            (true, true) => &SUBS,
            (true, false) => &nx::TABS,
        };
        let sub = match (on, manage) {
            (false, _) => 0,
            (true, true) => mm.sub.get() as i64,
            (true, false) => i64::from(self.nexus.tab.get()),
        };
        let (busy_text, busy_progress) = match manage && self.mods_menu_managed() {
            true => self.modman_busy_words(),
            false => (String::new(), -1.0),
        };
        let words = |l: &[&str]| rows(l.iter().map(|t| s(t)).collect());
        let items = face
            .rows
            .iter()
            .map(|r| {
                self.made(
                    "mods-row",
                    &[
                        ("id", s(&r.id)),
                        ("name", s(&r.name)),
                        ("value", s(&r.value)),
                        ("number", s(&r.number)),
                        ("switched", n(r.switched as f64)),
                        ("progress", n(r.progress)),
                    ],
                )
            })
            .collect();
        let facts = face
            .facts
            .iter()
            .map(|(k, v)| self.made("nexus-fact", &[("label", s(k)), ("value", s(v))]))
            .collect();
        let position = match face.cursor {
            Some(i) => format!("{} of {}", i + 1, face.rows.len()),
            None => String::new(),
        };
        *mm.prompts.borrow_mut() = match (on, manage) {
            (false, _) => Vec::new(),
            (true, true) => manage_prompts(&face, self.mods_menu_locked()),
            (true, false) => browse_prompts(&mm.browse_words.get()),
        };
        let out = vec![
            ("tabbed", b(on)),
            ("tabs", words(if on { &TABS } else { &[] })),
            ("tab", n(f64::from(u8::from(manage)))),
            ("sub-tabs", words(subs)),
            ("sub-tab", n(sub as f64)),
            ("title", s(&self.mods_menu_title(&key))),
            ("locked", b(manage && self.mods_menu_locked())),
            ("state", s(face.state)),
            ("state-text", s(&face.state_text)),
            ("count-text", s(&face.count)),
            ("items", rows(items)),
            ("cursor", n(face.cursor.map_or(-1.0, |i| i as f64))),
            ("position-text", s(&position)),
            ("head", s(&face.head)),
            ("facts", rows(facts)),
            ("note", s(&face.note)),
            ("foot", s(&face.foot)),
            ("progress", n(face.progress)),
            ("percent-text", s(&face.percent)),
            ("left-text", s(&face.left)),
            ("right-text", s(&face.right)),
            ("notice", s(&face.notice)),
            ("busy", b(!busy_text.is_empty())),
            ("busy-text", s(&busy_text)),
            ("busy-progress", n(busy_progress)),
            ("act-text", s(face.act)),
            ("x-text", s(face.x)),
            ("y-text", s("")),
            ("start-text", s(face.start)),
        ];
        for (k, v) in out {
            let sg = shaders::sig(&v);
            if mm.pushed.borrow().get(k) != Some(&sg) {
                mm.pushed.borrow_mut().insert(k, sg);
                self.put("ModsMenu", k, v);
            }
        }
    }
    fn mods_menu_title(&self, key: &str) -> String {
        if key.is_empty() {
            return String::new();
        }
        if self.modman.fake.get() && self.mods_menu_managed() {
            return self.modman.board.borrow().list.title.clone();
        }
        let name = self
            .mods_game(key)
            .map(|g| g.name)
            .or_else(|| self.nexus_mapping(key).map(|(_, name)| name))
            .unwrap_or_default();
        if name.is_empty() {
            "Mods".into()
        } else {
            format!("{name} mods")
        }
    }

    /// The picture walk: a sub tab of Manage, or a mod in the hand (step `mods-page`, after its list is made up).
    pub(super) fn mods_menu_step(self: &Rc<Live>, key: &str, how: &str) {
        self.go("home", key, "nexus");
        self.mods_menu.manage.set(how != "browse");
        self.mods_menu.sub.set(match how {
            "order" | "held" => ORDER,
            "downloads" => DOWNLOADS,
            _ => INSTALLED,
        });
        if how == "none" {
            self.modman_clear();
            self.mods_put();
        }
        if how == "held" {
            self.modman_act("move");
        }
        self.mods_menu_put();
    }
}

/// The made-up downloads of the picture walk (`mods_menu_step`).
fn made_up_files() -> Vec<dl::Record> {
    const MB: u64 = 1_000_000;
    [
        ("Appearance Menu Mod", dl::State::Active, 41, 66, 6),
        ("Vehicle handling", dl::State::Waiting, 0, 12, 0),
        ("Street lights in 4K", dl::State::Paused, 310, 940, 0),
        ("Neon rain", dl::State::Done, 88, 88, 0),
        ("Quiet radio", dl::State::Done, 3, 3, 0),
    ]
    .into_iter()
    .map(|(name, state, done, total, speed)| dl::Record {
        id: name.into(),
        name: name.into(),
        state,
        done: done * MB,
        total: total * MB,
        speed: speed * MB,
        ..Default::default()
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use lco_ext::host::{ModList, ModRow};

    fn board() -> modman::Board {
        let row = |id: &str, on: bool, order: u32| ModRow {
            id: id.into(),
            name: id.to_uppercase(),
            version: "1.0".into(),
            detail: "Archive mod".into(),
            on,
            movable: order > 0,
            order,
            note: String::new(),
        };
        let mut bd = modman::Board::default();
        bd.take(ModList {
            title: "Game mods".into(),
            summary: String::new(),
            notice: String::new(),
            can_change: true,
            rows: vec![row("a", true, 1), row("b", false, 2), row("c", true, 0)],
        });
        bd
    }
    fn file(id: &str, state: dl::State, done: u64, speed: u64) -> dl::Record {
        dl::Record {
            id: id.into(),
            name: format!("{id}.zip"),
            state,
            done,
            total: 100,
            speed,
            ..Default::default()
        }
    }

    #[test]
    fn tabs_end_and_do_not_go_round() {
        assert_eq!(step(0, 1, 3), Some(1));
        assert_eq!(step(2, 1, 3), None);
        assert_eq!(step(0, -1, 3), None);
        assert_eq!(step(1, 0, 3), None);
        assert_eq!(step(1, -5, 3), Some(0));
        assert_eq!(step(0, 1, 0), None);
    }

    #[test]
    fn installed_lists_every_mod_with_its_switch() {
        let mut bd = board();
        let f = installed_face(&bd, "ok", "");
        assert_eq!(f.count, "3 mods, 2 on");
        assert_eq!(
            f.rows.iter().map(|r| r.switched).collect::<Vec<_>>(),
            [2, 1, 2]
        );
        assert_eq!((f.act, f.start), ("Turn off", "Delete and more"));
        assert!(f.facts.contains(&("Place in the order", "1 of 2".into())));
        bd.select(2);
        let f = installed_face(&bd, "ok", "");
        assert!(
            f.facts
                .contains(&("Place in the order", "Not needed".into()))
        );
        bd.select(1);
        assert_eq!(installed_face(&bd, "ok", "").act, "Turn on");
        // nothing may be changed while the game runs
        bd.list.can_change = false;
        assert_eq!(installed_face(&bd, "ok", "").act, "");
    }

    #[test]
    fn load_order_lists_only_mods_with_a_place() {
        let mut bd = board();
        let f = order_face(&bd, "ok", "");
        assert_eq!(f.rows.len(), 2);
        assert_eq!(
            (f.rows[0].number.as_str(), f.rows[1].value.as_str()),
            ("1", "off")
        );
        assert_eq!(f.act, "Pick up");
        assert!(bd.lift());
        let f = order_face(&bd, "ok", "");
        assert_eq!((f.act, f.start), ("Put down", ""));
        // a game whose mods need no order
        let mut bd = board();
        bd.list.rows.drain(..2);
        let f = order_face(&bd, "ok", "");
        assert_eq!((f.state, f.act, f.cursor), ("empty", "", None));
    }

    #[test]
    fn a_list_that_is_not_there_says_why() {
        let bd = modman::Board::default();
        assert_eq!(installed_face(&bd, "", "").state, "starting");
        assert_eq!(installed_face(&bd, "empty", "").act, "Find mods");
        let f = order_face(&bd, "failed", "No answer.");
        assert_eq!((f.state_text.as_str(), f.act), ("No answer.", "Look again"));
    }

    #[test]
    fn downloads_word_their_keys() {
        let rs = [
            file("a", dl::State::Active, 62, 10),
            file("b", dl::State::Paused, 10, 0),
            file("c", dl::State::Done, 100, 0),
            file("d", dl::State::Failed, 5, 0),
        ];
        let face =
            |at, managed| files_face(&rs, at, managed, |r| r.name.clone(), |_| "Saved.".into());
        let f = face(0, true);
        assert_eq!(f.count, "2 on the way, 1 done, 1 failed");
        assert_eq!((f.act, f.x, f.percent.as_str()), ("Pause", "Cancel", "62%"));
        assert!(f.rows[0].progress > 0.6 && f.rows[2].progress < 0.0);
        assert_eq!((face(1, true).act, face(1, true).x), ("Resume", "Cancel"));
        assert_eq!((face(2, true).act, face(2, true).x), ("Open", "Remove"));
        assert_eq!(
            (face(2, false).act, face(2, false).note.as_str()),
            ("", "Saved.")
        );
        assert_eq!(
            (face(3, true).act, face(3, true).progress),
            ("Try again", -1.0)
        );
        assert_eq!(
            files_face(&[], 0, true, |_| String::new(), |_| String::new()).act,
            "Find mods"
        );
    }
    #[test]
    fn the_prompts_follow_what_the_keys_do() {
        let keys = |p: Vec<(String, String)>| {
            p.iter()
                .map(|(k, w)| format!("{k} {w}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        assert_eq!(
            keys(browse_prompts(&["Open", "Search", "", "Options"])),
            "a Open, x Search, start Options, b Back"
        );
        assert_eq!(keys(browse_prompts(&[""; 4])), "b Back");
        let face = Face {
            act: "Put down",
            start: "More",
            ..Default::default()
        };
        assert_eq!(
            keys(manage_prompts(&face, false)),
            "a Put down, start More, b Back"
        );
        assert_eq!(
            keys(manage_prompts(&face, true)),
            "dpad Move, a Put down, b Put back"
        );
    }

    /// NXE's Nexus page with nothing in its list offers only what works.
    #[test]
    fn an_empty_nexus_list_says_only_what_works() {
        let keys = |l: &Rc<Live>| {
            l.mods_prompts(false).map(|p| {
                let p: Vec<String> = p.iter().map(|(k, w)| format!("{k} {w}")).collect();
                p.join(", ")
            })
        };
        let r = crate::live::own_theme_tests::rig(false);
        let l = &r.live;
        l.mods_menu_browse_words(["", "Search", "", "Options"]);
        let said = "x Search, lb+rb Tabs, start Options, b Back";
        assert_eq!(keys(l).as_deref(), Some(said));
        l.mods_menu_browse_words(["Find it", "", "", ""]);
        assert_eq!(keys(l).as_deref(), Some("a Find it, b Back"));
        // with mods in the list the theme's zone speaks
        l.nexus.rows.borrow_mut().push(Default::default());
        assert_eq!(keys(l), None);
        assert_eq!(keys(&crate::live::own_theme_tests::rig(true).live), None);
    }

    /// The prompts of a mod's own page and of its files follow what the keys do there. In NXE the pages have a legend of their own.
    #[test]
    fn a_mods_own_page_says_what_its_keys_do() {
        for (own, said) in [
            (
                true,
                Some("a Files, x Open on the site, start Options, b Back"),
            ),
            (false, None),
        ] {
            let r = crate::live::own_theme_tests::rig(own);
            let l = &r.live;
            *l.mods_menu.key.borrow_mut() = "nexus:game".into();
            let keys = |tabs: bool| {
                l.mods_prompts(tabs).map(|p| {
                    let l: Vec<String> = p.iter().map(|(k, w)| format!("{k} {w}")).collect();
                    l.join(", ")
                })
            };
            for page in ["mod", "files"] {
                *l.nexus.page.borrow_mut() = page.into();
                l.mods_menu_browse_words(["Files", "Open on the site", "", "Options"]);
                assert_eq!(keys(false).as_deref(), said, "{page}");
            }
            // the list of mods has them in every look
            *l.nexus.page.borrow_mut() = "browse".into();
            l.mods_menu_browse_words(["Open", "Search", "", "Options"]);
            let all = "a Open, x Search, start Options, b Back";
            assert_eq!(keys(false).as_deref(), Some(all));
            // on the tabs A does not open what stands in the list
            let tabs = "a Select, x Search, start Options, b Back";
            assert_eq!(keys(true).as_deref(), Some(tabs));
        }
    }
}
