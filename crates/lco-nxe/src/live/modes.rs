//! Graphics modes of a game, as a console has its Performance and Fidelity: the game's own settings as they stand are kept
//! under a name, and a kept one is put back with A. The work is done by `lco_media::modes`, which knows where each game
//! keeps its settings. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_media::modes::{self as engine, Entry as Known, Spot};
pub(super) use lco_services::modes::*;

impl Live {
    /// `data`: the console's own folder. A test has modes only in a home of its own (`LCO_MODES_HOME`), so that it never
    /// reaches the settings of the user's games.
    pub(super) fn modes_set(&self, data: &Path, test: bool) {
        let mut roots = self.disk_roots();
        match std::env::var_os("LCO_MODES_HOME") {
            Some(h) => roots.home = h.into(),
            None if test => return,
            None => {}
        }
        let _ = self.modes.at.set((data.into(), roots));
    }
    /// Modes are kept here (not in a test without a world of its own).
    pub(super) fn modes_kept(&self) -> bool {
        self.modes.at.get().is_some()
    }
    fn modes_book(&self) -> &[Known] {
        self.modes.book.get_or_init(|| {
            let own = page::keys_file().with_file_name("modes.yaml");
            engine::book(Some(&own))
        })
    }
    /// The game, where its settings are, and the folder of its modes.
    fn modes_spot(&self, key: &str) -> Option<(Spot, PathBuf)> {
        let (data, roots) = self.modes.at.get()?;
        let g = self.saves_game(key)?;
        let e = engine::entry(self.modes_book(), &g, roots)?;
        let spot = engine::spot(e, &g, roots);
        let dir = engine::dir_of(data, &spot);
        Some((spot, dir))
    }
    /// The game's settings are known.
    pub(super) fn modes_there(&self, key: &str) -> bool {
        let Some((_, roots)) = self.modes.at.get() else {
            return false;
        };
        self.saves_game(key)
            .is_some_and(|g| engine::entry(self.modes_book(), &g, roots).is_some())
    }

    // ---- the menu of a game
    pub(super) fn modes_menu(&self, key: &str) -> bool {
        if !self.modes_there(key) {
            return false;
        }
        self.modes.removing.set(false);
        self.modes_rows(key);
        true
    }
    fn modes_rows(&self, key: &str) {
        let tell = |t: &str| with(&self.act("", t, ""), &[("enabled", b(false))]);
        let mut l = vec![];
        let mut title = "Graphics modes";
        if let Some((spot, dir)) = self.modes_spot(key) {
            let all = engine::list(&dir);
            if self.modes.removing.get() && !all.is_empty() {
                title = "Remove a mode";
                l.extend(
                    all.iter()
                        .map(|p| self.act(&format!("modes.rm:{}", p.id), &p.name, "trash")),
                );
                l.push(self.act("modes.keep", "Back", "undo"));
            } else {
                self.modes.removing.set(false);
                let on = engine::on(&spot, &dir, &all);
                let last = engine::last(&dir);
                l.extend(all.iter().map(|p| {
                    let m = mark(&p.id, &on, last.as_deref());
                    let icon = if m == "On now" { "check" } else { "play" };
                    let row = self.act(&format!("modes.use:{}", p.id), &p.name, icon);
                    with(&row, &[("hint", s(m))])
                }));
                if spot.written() {
                    // no row that cannot be pressed comes first: the cursor starts on the first
                    let none = if all.is_empty() { "No modes yet" } else { "" };
                    let row = self.act("modes.save", "Save current settings as...", "new");
                    l.push(with(&row, &[("hint", s(none))]));
                } else {
                    l.push(tell("This game has no settings yet"));
                    l.push(tell("Start it once, then come back"));
                }
                if !all.is_empty() {
                    l.push(self.act("modes.remove", "Remove a mode...", "trash"));
                }
                if engine::undo_there(&spot, &dir) {
                    l.push(self.act("modes.undo", "Put back what was before", "undo"));
                }
            }
        }
        self.put("Actions", "menu", rows(l));
        self.put("Actions", "menu-title", s(title));
        self.put("Actions", "menu-target-kind", s("game"));
        self.put("Actions", "menu-target-id", s(key));
        self.put("Actions", "menu-depth", n(2.0));
        self.menu_subtitle();
    }
    /// the rows anew, when the menu of the modes is what shows, and what a theme looks at
    fn modes_show(&self, key: &str) {
        let top = self.layers.borrow().last().cloned();
        if top.is_some_and(|l| l.0 == "submenu" && l.1.starts_with(MENU)) {
            self.modes_rows(key);
        }
        self.modes_fill(key);
    }

    // ---- the public `Modes` (1.13): what a theme draws a page of its own from
    /// A theme asks for the modes of this game ("" lets it go).
    pub(super) fn modes_look(&self, key: &str) {
        *self.modes.looked.borrow_mut() = (key.into(), String::new());
        self.modes_fill(key);
    }
    /// What is said of the game a theme looks at: the outcome of what it asked for.
    fn modes_say(&self, key: &str, t: &str) {
        let mut l = self.modes.looked.borrow_mut();
        if l.0 == key {
            l.1 = t.into();
        }
    }
    /// The public global anew, when this is the game a theme looks at.
    fn modes_fill(&self, key: &str) {
        let (looked, said) = self.modes.looked.borrow().clone();
        if looked != key {
            return;
        }
        let mut state = if key.is_empty() { "" } else { "unknown" };
        let mut message = said;
        let (mut list, mut name, mut back) = (vec![], "", false);
        if let Some((spot, dir)) = self.modes_spot(key) {
            let all = engine::list(&dir);
            let on = engine::on(&spot, &dir, &all);
            let last = engine::last(&dir);
            state = match (all.is_empty(), spot.written()) {
                (false, _) => "ready",
                (true, true) => "none",
                (true, false) => "unwritten",
            };
            if message.is_empty() && self.running_keys().iter().any(|k| k == key) {
                message = RUNS.into();
            } else if message.is_empty() && !spot.written() {
                message = "This game has no settings yet. Start it once, then come back.".into();
            }
            name = free_name(&all);
            back = engine::undo_there(&spot, &dir);
            list = all
                .iter()
                .map(|p| {
                    let m = mark(&p.id, &on, last.as_deref());
                    self.made(
                        "graphics-mode",
                        &[
                            ("id", s(&p.id)),
                            ("name", s(&p.name)),
                            ("on-now", b(m == "On now")),
                            ("last-used", b(last.as_deref() == Some(p.id.as_str()))),
                            ("when-text", s(&lco_media::saves::when_text(p.made))),
                        ],
                    )
                })
                .collect();
        } else if !key.is_empty() && message.is_empty() {
            message =
                "The console does not know where this game keeps its graphics settings.".into();
        }
        self.put("Modes", "game-key", s(key));
        self.put("Modes", "state", s(state));
        self.put("Modes", "message", s(&message));
        self.put("Modes", "modes", rows(list));
        self.put("Modes", "suggested-name", s(name));
        self.put("Modes", "can-put-back", b(back));
    }
    /// A theme keeps the game's settings as they are now under this name; the console asks before one is replaced.
    pub(super) fn modes_save(self: &Rc<Live>, key: &str, typed: &str) {
        if self.modes_spot(key).is_none() {
            return;
        }
        match engine::name_ok(typed) {
            Ok(name) => self.modes_name(key, &name),
            Err(why) => {
                self.modes_say(key, &why);
                self.refuse(&why);
                self.modes_fill(key);
            }
        }
    }
    /// What comes of it: told in a toast, and to the theme that looks at this game.
    fn modes_out(self: &Rc<Live>, key: &str, r: Result<String, String>) {
        match &r {
            Ok(t) => self.toast(t),
            Err(why) => self.refuse(why),
        }
        let (Ok(t) | Err(t)) = r;
        self.modes_say(key, &t);
    }
    /// A row of it. False: it is none of these.
    pub(super) fn modes_invoke(self: &Rc<Live>, id: &str, key: &str) -> bool {
        if !id.starts_with("modes.") {
            return false;
        }
        let Some((spot, dir)) = self.modes_spot(key) else {
            return true;
        };
        // the game holds its settings while it runs, and writes them when it closes
        let runs = self.running_keys().iter().any(|k| k == key);
        match id {
            "modes.remove" | "modes.keep" => {
                self.modes.removing.set(id == "modes.remove");
                self.sound("list-click");
                self.modes_rows(key);
            }
            _ if id.starts_with("modes.rm:") => {
                let Some(p) = engine::read(&dir, &id["modes.rm:".len()..]) else {
                    self.modes_show(key);
                    return true;
                };
                *self.modes.asked.borrow_mut() = (key.into(), p.id.clone());
                self.ask(
                    "modes-remove",
                    &format!("Remove {}?", p.name),
                    "Only the kept mode goes. The game's settings stay as they are now.",
                    &["Remove", "Cancel"],
                );
            }
            _ if runs => self.refuse(RUNS),
            "modes.save" => {
                let all = engine::list(&dir);
                self.put("TextEntry", "title", s("Name this mode"));
                self.put(
                    "TextEntry",
                    "hint",
                    s("The game's graphics settings as they are now are kept under this name."),
                );
                let value: Vec<char> = free_name(&all).chars().collect();
                self.type_in(
                    "osk",
                    Entry {
                        owner: format!("{MENU}{key}"),
                        cursor: value.len(),
                        shift: value.is_empty(),
                        value,
                        page: "alpha",
                    },
                );
            }
            "modes.undo" => {
                let r = engine::undo(&spot, &dir, now());
                if r.is_ok() {
                    self.sound("accept");
                }
                self.modes_out(key, r.map(|()| "The settings are as before".into()));
                self.modes_show(key);
            }
            _ => {
                let Some(x) = id.strip_prefix("modes.use:") else {
                    return true;
                };
                let r = engine::apply(&spot, &dir, x, now());
                if r.is_ok() {
                    self.sound("accept");
                }
                self.modes_out(key, r.map(|p| format!("{} is on", p.name)));
                self.modes_show(key);
            }
        }
        // a refusal clears what was said before, so that the theme tells why (the game runs)
        if runs {
            self.modes_say(key, "");
            self.modes_fill(key);
        }
        true
    }
    /// A name was typed for the settings as they are now.
    pub(super) fn modes_named(self: &Rc<Live>, e: Entry, typed: &str) {
        let key = e.owner[MENU.len()..].to_string();
        let name = match engine::name_ok(typed) {
            Err(why) => {
                *self.entry.borrow_mut() = Some(e);
                self.sound("error");
                self.put("TextEntry", "error", s(&why));
                return;
            }
            Ok(n) => n,
        };
        self.sound("accept-layer");
        self.close_layer();
        self.modes_name(&key, &name);
    }
    /// A good name for the settings as they are now.
    fn modes_name(self: &Rc<Live>, key: &str, name: &str) {
        let Some((_, dir)) = self.modes_spot(key) else {
            return;
        };
        // the same name again: the old one is not lost without a yes
        if let Some(old) = engine::read(&dir, &engine::id_of(name)) {
            *self.modes.asked.borrow_mut() = (key.into(), name.into());
            self.ask(
                "modes-replace",
                &format!("Replace {}?", old.name),
                "It becomes the settings the game has now.",
                &["Replace", "Cancel"],
            );
            return;
        }
        self.modes_keep(key, name);
    }
    fn modes_keep(self: &Rc<Live>, key: &str, name: &str) {
        let Some((spot, dir)) = self.modes_spot(key) else {
            return;
        };
        if self.running_keys().iter().any(|k| k == key) {
            self.modes_out(key, Err(RUNS.into()));
            self.modes_fill(key);
            return;
        }
        let r = engine::save(&spot, &dir, name, now());
        self.modes_out(key, r.map(|p| format!("Saved {}", p.name)));
        self.modes_show(key);
    }
    /// The question was answered with yes.
    pub(super) fn modes_yes(self: &Rc<Live>, id: &str) {
        let (key, what) = std::mem::take(&mut *self.modes.asked.borrow_mut());
        if id == "modes-replace" {
            self.modes_keep(&key, &what);
            return;
        }
        let Some((_, dir)) = self.modes_spot(&key) else {
            return;
        };
        let r = engine::remove(&dir, &what);
        self.modes_out(&key, r.map(|()| "Removed".into()));
        self.modes_show(&key);
    }
}

#[cfg(test)]
#[path = "modes_tests.rs"]
mod tests;
