//! Backups of the games' saves: the page of the settings, the menu of a game, and the one made when a game closes. The
//! work is done by `lco_media::saves`, which asks Ludusavi. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_media::facts::disk;
use lco_media::ludusavi::{
    self, CLOUDS, Config as Ludu, Custom, REDIRECTS, Redirect, Root, STORES,
};
use lco_media::saves::{Cfg, Found, Game, Job, Said, Saves as Asker, Settings, folder_of};
use lco_services::saves::Ask;
pub(super) use lco_services::saves::*;

const FOLDER: &str = "A whole path, like /mnt/games/Steam. Ludusavi also takes ~ for your home and its own <home> and such.";
/// what opens the menu of a game's saves: this, then its key
pub(super) const MENU: &str = "saves:";

#[derive(Default)]
pub(super) struct Saves {
    pub(super) cfg: OnceCell<Cfg>,
    asker: OnceCell<Asker>,
    /// how many backups are still to be made or put back
    pub(super) left: Cell<usize>,
    /// the game whose saves are being put back; "": none
    back: RefCell<String>,
    /// of which game, and what there is of it
    key: RefCell<String>,
    found: RefCell<Option<Result<Found, String>>>,
    /// what was asked about: the game and the backup
    asked: RefCell<(String, String)>,
    /// the games that ran a moment ago
    ran: RefCell<Vec<String>>,
    /// how the last one ended
    last: RefCell<String>,
    /// the folder of Ludusavi's own settings; none in a test that gives none
    ludu: RefCell<Option<PathBuf>>,
    /// the game and the time (seconds since 1970) of the last backup made since the console started
    lately: RefCell<(String, i64)>,
    /// what the backups folder holds; none: not counted yet
    tally: RefCell<Option<Tally>>,
    /// a count is under way; the number of the folder state it counts, so that an old one is dropped
    counting: Cell<bool>,
    round: Cell<u32>,
    /// Ludusavi's own window, while it was opened from here
    gui: RefCell<Option<std::process::Child>>,
    /// its titles were asked for since the console started (`saves_own_titles`)
    titled: Cell<bool>,
    /// what the worker was asked for
    #[cfg(test)]
    pub(super) jobs: RefCell<Vec<Job>>,
}

/// A game of the library as the saves worker takes it.
pub(super) fn game_of(r: &Row) -> Game {
    Game {
        key: r.key.clone(),
        slug: r.slug.clone(),
        name: r.name.clone(),
        hidden: r.hidden,
        place: disk::Place {
            key: r.key.clone(),
            runner: r.runner.clone(),
            service: r.service.clone(),
            appid: r.appid.clone(),
            dir: r.dir.clone(),
            config: r.config.clone(),
        },
    }
}

impl Live {
    pub(super) fn saves_set(&self, data: &Path, test: bool) {
        // the saves of a test are not the user's: only a stand-in is asked
        let program = match std::env::var_os("LCO_LUDUSAVI") {
            Some(p) => Some(lco_media::saves::Program {
                path: p.into(),
                first: vec![],
            }),
            None if test => None,
            None => std::env::var_os("HOME").and_then(|home| {
                let path = std::env::var("PATH").unwrap_or_default();
                lco_media::saves::find_program(&path, Path::new(&home))
            }),
        };
        let Some(mut program) = program else { return };
        // where Ludusavi's own settings are: a test gives a folder of its own, which Ludusavi is told of too
        let ludu = match std::env::var_os("LCO_LUDUSAVI_CONFIG") {
            Some(d) => {
                program.first.extend(["--config".into(), d.clone()]);
                Some(PathBuf::from(d))
            }
            None if test || std::env::var_os("LCO_LUDUSAVI").is_some() => None,
            None => std::env::var_os("HOME").map(|h| {
                let flatpak = program.first.iter().any(|a| a == "run");
                ludusavi::find_dir(Path::new(&h), flatpak)
            }),
        };
        *self.saves.ludu.borrow_mut() = ludu.clone();
        let _ = self.saves.cfg.set(Cfg {
            program,
            settings: page::keys_file().with_file_name("saves.toml"),
            data: data.into(),
            roots: self.disk_roots(),
            ludu,
        });
    }
    pub(super) fn saves_there(&self) -> bool {
        self.saves.cfg.get().is_some()
    }
    pub(super) fn saves_cfg(&self) -> Option<&Cfg> {
        self.saves.cfg.get()
    }
    pub(super) fn saves_settings(&self) -> Settings {
        self.saves
            .cfg
            .get()
            .map(|c| Settings::read(&c.settings))
            .unwrap_or_default()
    }
    pub(super) fn saves_ask(&self, j: Job) {
        let Some(cfg) = self.saves.cfg.get() else {
            return;
        };
        if !j.asks() {
            self.saves.left.set(self.saves.left.get() + 1);
        }
        if let Job::Restore(g, _) | Job::Undo(g, _) = &j {
            *self.saves.back.borrow_mut() = g.key.clone();
        }
        #[cfg(test)]
        self.saves.jobs.borrow_mut().push(j.clone());
        self.saves
            .asker
            .get_or_init(|| Asker::new(cfg.clone(), |s| post(move |h| h.saves_said(s))))
            .ask(j);
        self.saves_fill();
    }
    /// Of several games that are backed up no other one is begun.
    pub(super) fn saves_stop(&self) {
        if let Some(a) = self.saves.asker.get() {
            a.stop();
        }
    }
    /// Why a backup of this game cannot be put back now. Nothing else may be waiting: the game could be started before its turn
    /// comes, or a new backup push the chosen one out.
    pub(super) fn saves_hold(&self, key: &str) -> Option<&'static str> {
        if self.keys_there().iter().any(|k| k == key) {
            return Some("Close the game first.");
        }
        (self.saves.left.get() > 0)
            .then_some("The save backups are being worked on. Try again when that is done.")
    }
    /// The saves of this game are being put back: it must not run now.
    pub(super) fn saves_back(&self, key: &str) -> bool {
        !key.is_empty() && *self.saves.back.borrow() == key
    }
    /// Is this one of the games the user hid?
    pub(super) fn is_hidden(&self, key: &str) -> bool {
        let all = self.rows.borrow();
        all.iter().any(|r| r.key == key && r.hidden)
    }
    pub(super) fn saves_game(&self, key: &str) -> Option<Game> {
        let all = self.rows.borrow();
        all.iter().find(|r| r.key == key).map(game_of)
    }
    pub(super) fn saves_said(self: &Rc<Live>, x: Said) {
        self.backups_said(&x);
        match x {
            // the page of the backups alone goes by these
            Said::Began(_) | Said::Names(_) | Said::Checked(..) | Said::Step(..) => return,
            Said::Found(key, f) => {
                if *self.saves.key.borrow() != key {
                    return;
                }
                *self.saves.found.borrow_mut() = Some(f);
            }
            Said::Titles(l, t) => match t {
                Ok((t, other)) => self.ludu_named(&l, &t, other),
                Err(e) => self.toast(&e),
            },
            Said::Done(j, out) => {
                let left = self.saves.left.get();
                self.saves.left.set(left.saturating_sub(1));
                if matches!(j, Job::Restore(..) | Job::Undo(..)) {
                    self.saves.back.borrow_mut().clear();
                }
                // after a game nothing is said of one that has no saves
                let quiet = matches!(j, Job::BackUp(_, true));
                let (Ok(t) | Err(t)) = &out;
                if !quiet {
                    self.toast(t);
                }
                if !(quiet && out.is_err()) {
                    *self.saves.last.borrow_mut() = t.clone();
                }
                let who = match &j {
                    // (the settings show who that was)
                    Job::BackUp(g, _) if self.is_hidden(&g.key) => {
                        Some("A hidden game".to_string())
                    }
                    Job::BackUp(g, _) => Some(g.name.clone()),
                    Job::All | Job::Several(_) => Some("All games".to_string()),
                    _ => None,
                };
                if let (Some(w), Ok(_)) = (who, &out) {
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_secs() as i64);
                    *self.saves.lately.borrow_mut() = (w, now);
                }
                self.saves_recount();
            }
        }
        self.saves_fill();
        let top = self.layers.borrow().last().cloned();
        match top {
            Some((l, p)) if l == "submenu" => {
                if let Some(k) = p.strip_prefix(MENU) {
                    self.saves_rows(k);
                }
            }
            None if self.top().route == "settings"
                && FORMS[self.form.get()].0.starts_with("saves") =>
            {
                self.show_form()
            }
            _ => {}
        }
    }

    // ---- the theme API's `Saves` (1.6; NXE fills it since 1.14): what the menu of a game shows, for any theme
    /// Puts what is known of the game looked at into `Saves`.
    pub(super) fn saves_fill(&self) {
        let set = self.saves_settings();
        let nowhere = set.place == "own" && set.folder.is_empty();
        let key = self.saves.key.borrow().clone();
        let found = self.saves.found.borrow();
        let (state, title, why, list): (&str, &str, &str, &[lco_media::saves::Backup]) =
            match (&*found, key.is_empty()) {
                (_, true) => ("", "", "", &[]),
                _ if !set.on => ("", "", "Save backups are off", &[]),
                _ if nowhere => ("", "", "No folder is chosen for the backups", &[]),
                (None, false) => ("loading", "", "", &[]),
                (Some(Err(e)), false) => ("error", "", e.as_str(), &[]),
                (Some(Ok(f)), false) if f.title.is_empty() => {
                    ("unknown", "", "Ludusavi does not know this game", &[])
                }
                (Some(Ok(f)), false) if f.backups.is_empty() => {
                    ("none", f.title.as_str(), "No backups yet", &[])
                }
                (Some(Ok(f)), false) => ("ready", f.title.as_str(), "", f.backups.as_slice()),
            };
        let backups = list
            .iter()
            .map(|x| {
                // the system it was made on, only when it is not this one
                let os = match x.os.as_str() {
                    "" | "linux" => "",
                    "windows" => "Windows",
                    "mac" => "Mac",
                    o => o,
                };
                self.made(
                    "save-backup",
                    &[
                        ("id", s(&x.id)),
                        ("when-text", s(&x.when)),
                        ("comment", s(&x.comment)),
                        ("os", s(os)),
                        ("locked", b(x.locked)),
                    ],
                )
            })
            .collect();
        let message = if why.is_empty() {
            self.saves.last.borrow().clone()
        } else {
            why.to_string()
        };
        self.put("Saves", "available", b(self.saves_there()));
        self.put("Saves", "enabled", b(set.on && !nowhere));
        self.put("Saves", "after-play", b(set.on && set.after));
        self.put("Saves", "game-key", s(&key));
        self.put("Saves", "title", s(title));
        self.put("Saves", "state", s(state));
        self.put("Saves", "message", s(&message));
        self.put("Saves", "busy", b(self.saves.left.get() > 0));
        self.put("Saves", "backups", rows(backups));
    }
    /// `Saves.look`: the backups of this game are wanted ("" lets it go). True: the console knows the game.
    pub(super) fn saves_look(&self, key: &str) -> bool {
        let g = self.saves_game(key);
        if g.is_none() && !key.is_empty() {
            return false;
        }
        *self.saves.key.borrow_mut() = g.as_ref().map(|g| g.key.clone()).unwrap_or_default();
        *self.saves.found.borrow_mut() = None;
        match g {
            Some(g) if self.saves_settings().on => self.saves_ask(Job::Look(g)),
            _ => self.saves_fill(),
        }
        true
    }
    /// Whether the switch of the settings lets backups be made now.
    pub(super) fn saves_on(&self) -> bool {
        let set = self.saves_settings();
        self.saves_there() && set.on && !(set.place == "own" && set.folder.is_empty())
    }
    /// `Saves.back-up`: back this game's saves up now.
    pub(super) fn saves_back_up(&self, key: &str) {
        if let Some(g) = self.saves_game(key).filter(|_| self.saves_on()) {
            self.saves_ask(Job::BackUp(g, false));
        }
    }
    /// `Saves.back-up-all`
    pub(super) fn saves_back_up_all(&self) {
        if self.saves_on() {
            self.saves_ask(Job::All);
        }
    }
    /// `Saves.restore`: one of the backups of the game looked at; the console asks first, as in the menu of a game.
    pub(super) fn saves_put_back(self: &Rc<Live>, key: &str, id: &str) {
        if self.saves_on() && *self.saves.key.borrow() == key {
            self.saves_invoke(&format!("saves.back:{id}"), key);
        }
    }

    // ---- the menu of a game
    pub(super) fn saves_menu(&self, key: &str) -> bool {
        if key.is_empty() || !self.saves_look(key) {
            return false;
        }
        self.saves_rows(key);
        true
    }
    fn saves_rows(&self, key: &str) {
        let tell = |t: &str| with(&self.act("", t, ""), &[("enabled", b(false))]);
        let mut l = vec![];
        let set = self.saves_settings();
        let nowhere = set.place == "own" && set.folder.is_empty();
        if !set.on || nowhere {
            l.push(tell(if set.on {
                "No folder is chosen for the backups"
            } else {
                "Save backups are off"
            }));
            l.push(self.act("saves.settings", "Open the settings", "settings"));
        } else {
            let busy = self.saves.left.get() > 0;
            let now = self.act(
                "saves.now",
                if busy { "Working..." } else { "Back up now" },
                "down",
            );
            l.push(with(&now, &[("enabled", b(!busy))]));
            match &*self.saves.found.borrow() {
                None => l.push(tell("Looking for backups...")),
                Some(Err(e)) => l.push(tell(e)),
                Some(Ok(f)) if f.title.is_empty() => {
                    l.push(tell("Ludusavi does not know this game"))
                }
                Some(Ok(f)) if f.backups.is_empty() => l.push(tell("No backups yet")),
                Some(Ok(f)) => l.extend(f.backups.iter().map(|x| {
                    let mut t = vec![];
                    if x.locked {
                        t.push("kept".to_string());
                    }
                    let os = match x.os.as_str() {
                        "windows" => "Windows",
                        "linux" => "Linux",
                        "mac" => "Mac",
                        o => o,
                    };
                    t.extend(
                        [os, &x.comment]
                            .into_iter()
                            .filter(|t| !t.is_empty())
                            .map(str::to_string),
                    );
                    let row = self.act(&format!("saves.back:{}", x.id), &x.when, "undo");
                    with(&row, &[("hint", s(&t.join(", "))), ("enabled", b(!busy))])
                })),
            }
        }
        self.put("Actions", "menu", rows(l));
        self.put("Actions", "menu-title", s("Save backups"));
        self.put("Actions", "menu-target-kind", s("game"));
        self.put("Actions", "menu-target-id", s(key));
        self.put("Actions", "menu-depth", n(2.0));
        self.menu_subtitle();
    }
    /// A row of it. False: it is none of these.
    pub(super) fn saves_invoke(self: &Rc<Live>, id: &str, key: &str) -> bool {
        match id {
            "saves.settings" => {
                self.accept();
                self.close_layers();
                self.go("settings", "saves-home", "");
                self.show_form();
            }
            "saves.now" => {
                let Some(g) = self.saves_game(key) else {
                    return true;
                };
                self.accept();
                self.saves_ask(Job::BackUp(g, false));
                self.saves_rows(key);
            }
            _ => {
                let Some(x) = id.strip_prefix("saves.back:") else {
                    return false;
                };
                if self.keys_there().iter().any(|k| k == key) {
                    self.refuse("Close the game first.");
                    return true;
                }
                let when = match &*self.saves.found.borrow() {
                    Some(Ok(f)) => f.backups.iter().find(|b| b.id == x).map(|b| b.when.clone()),
                    _ => None,
                };
                let Some(when) = when else { return true };
                *self.saves.asked.borrow_mut() = (key.into(), x.into());
                let body = format!(
                    "The saves of {} become those of {when}. What is there now is copied first.",
                    self.name_of(key)
                );
                self.ask(
                    "saves",
                    "Restore this backup?",
                    &body,
                    &["Restore", "Cancel"],
                );
            }
        }
        true
    }
    /// The question was answered with yes.
    pub(super) fn saves_restore(self: &Rc<Live>) {
        let (key, id) = std::mem::take(&mut *self.saves.asked.borrow_mut());
        if let Some(why) = self.saves_hold(&key) {
            self.refuse(why);
            return;
        }
        if let Some(g) = self.saves_game(&key) {
            self.saves_ask(Job::Restore(g, id));
            if self
                .layers
                .borrow()
                .last()
                .is_some_and(|l| l.1.starts_with(MENU))
            {
                self.saves_rows(&key);
            }
        }
    }
    /// The games that run are others now.
    pub(super) fn saves_after(&self, now: &[String]) {
        let was = std::mem::replace(&mut *self.saves.ran.borrow_mut(), now.to_vec());
        if !self.saves_there() || was.iter().all(|k| now.contains(k)) {
            return;
        }
        let set = self.saves_settings();
        if set.on && set.after {
            for k in was.iter().filter(|k| !now.contains(k)) {
                if let Some(g) = self.saves_game(k) {
                    self.saves_ask(Job::BackUp(g, true));
                }
            }
        }
    }

    /// This game was called off before anybody could play it: there is nothing to back up at its end.
    pub(super) fn saves_leave_out(&self, key: &str) {
        self.saves.ran.borrow_mut().retain(|k| k != key);
    }

    // ---- its pages of the settings
    /// Games were left out under the name they have here. Ludusavi goes by its own titles, to the letter: those take the
    /// name's place, and are kept, so that the page still knows whose they are. The name stays for a game Ludusavi does not
    /// know, and when it is a title itself (`other`: of another game, which may have been left out in Ludusavi's own window).
    fn ludu_named(self: &Rc<Live>, games: &[Game], titles: &[String], other: bool) {
        let Some(name) = games.first().map(|g| &g.name) else {
            return;
        };
        let new: Vec<(&Game, &String)> = (games.iter().zip(titles))
            .filter(|(_, t)| !t.is_empty() && *t != name)
            .collect();
        if new.is_empty() {
            return;
        }
        self.saves_change(|s| {
            let l = new.iter().map(|(g, t)| (g.slug.clone(), t.to_string()));
            s.titles.extend(l);
        });
        let stays = other || new.len() < games.len();
        self.ludu_change(|c| {
            let mut l = c.ignored_games();
            let Some(mut at) = l.iter().position(|x| x == name) else {
                return;
            };
            if stays {
                at = l.len();
            } else {
                l.remove(at);
            }
            for (_, t) in new.iter().rev() {
                if !l.contains(t) {
                    l.insert(at, t.to_string());
                }
            }
            c.set_ignored_games(&l);
        });
    }
    /// Asks what Ludusavi calls the games that have this name here, as far as it is not known yet.
    fn saves_ask_titles(&self, name: &str, other: bool) {
        let set = self.saves_settings();
        let keys: Vec<String> = (self.rows.borrow().iter())
            .filter(|r| r.name == name && !set.titles.contains_key(&r.slug))
            .map(|r| r.key.clone())
            .collect();
        let l: Vec<Game> = keys.iter().filter_map(|k| self.saves_game(k)).collect();
        if !l.is_empty() {
            self.saves_ask(Job::Titles(l, other));
        }
    }
    /// Games an older Foyer left out are in Ludusavi's list under the name they have here, which it does not go by. Its own
    /// titles are asked for once, when its pages are first looked at.
    fn saves_own_titles(&self) {
        let left = self.ludu().map(|c| c.ignored_games());
        for name in left.unwrap_or_default() {
            self.saves_ask_titles(&name, true);
        }
    }
    fn ludu(&self) -> Result<Ludu, String> {
        let d = self.saves.ludu.borrow().clone();
        Ludu::read(&d.ok_or("Ludusavi's own settings are not at hand here.")?)
    }
    fn ludu_change(self: &Rc<Live>, f: impl FnOnce(&mut Ludu)) {
        let r = self.ludu().and_then(|mut c| {
            f(&mut c);
            c.write()
        });
        if let Err(e) = r {
            tracing::warn!("ludusavi: {e}");
            self.toast(&e);
        }
    }
    /// The folder the backups are in, when there is one.
    pub(super) fn saves_dir(&self, set: &Settings) -> Option<PathBuf> {
        self.saves.cfg.get()?.shelf(set)
    }
    /// The folder is another now, or holds other things: it is counted again when the page is drawn, and a count
    /// under way is dropped.
    fn saves_recount(&self) {
        self.saves.round.set(self.saves.round.get() + 1);
        *self.saves.tally.borrow_mut() = None;
    }
    /// Counts the backups folder in a thread of its own, unless it is counted or being counted.
    fn saves_count(&self, set: &Settings) {
        if self.saves.counting.get() || self.saves.tally.borrow().is_some() {
            return;
        }
        if self.trial {
            *self.saves.tally.borrow_mut() = Some(Tally::default());
            return;
        }
        let Some(dir) = self.saves_dir(set) else {
            *self.saves.tally.borrow_mut() = Some(Tally::default());
            return;
        };
        self.saves.counting.set(true);
        let round = self.saves.round.get();
        std::thread::spawn(move || {
            let t = tally(&dir);
            post(move |h| {
                h.saves.counting.set(false);
                if h.saves.round.get() == round {
                    *h.saves.tally.borrow_mut() = Some(t);
                }
                if h.top().route == "settings"
                    && h.layers.borrow().is_empty()
                    && FORMS[h.form.get()].0 == "saves-home"
                {
                    h.show_form();
                }
            });
        });
    }
    pub(super) fn saves_none(&self) -> Vec<Value> {
        let help = "Ludusavi makes the backups, and it is not installed on this computer. It is free: look for it in your software centre, then start the console again.";
        vec![self.row(
            "saves-none",
            "info",
            "Ludusavi is not here",
            &[("text", s(help))],
        )]
    }
    fn saves_mode(set: &Settings) -> usize {
        match (set.on, set.after) {
            (false, _) => 0,
            (true, false) => 1,
            (true, true) => 2,
        }
    }
    /// Where the backups are, in words.
    fn saves_where(&self, set: &Settings) -> String {
        let Some(c) = self.saves.cfg.get() else {
            return String::new();
        };
        match set.path(&c.data, &c.roots.home) {
            Some(p) => p.display().to_string(),
            None => self
                .ludu()
                .map(|l| l.backup_path())
                .ok()
                .filter(|p| !p.is_empty())
                .unwrap_or_else(|| "Where Ludusavi keeps its own".into()),
        }
    }
    pub(super) fn saves_summary(&self, id: &str) -> String {
        let set = self.saves_settings();
        let some = |k: usize, one: &str, many: &str| match k {
            0 => "None".to_string(),
            1 => format!("1 {one}"),
            k => format!("{k} {many}"),
        };
        let l = self.ludu();
        match id {
            "saves-home" => MODES[Self::saves_mode(&set)].1.into(),
            "saves-backup" => {
                let at = PLACES.iter().position(|p| p.0 == set.place).unwrap_or(0);
                if set.place == "ludusavi" {
                    PLACES[at].1.into()
                } else {
                    let how = if set.zip { "zip files" } else { "folders" };
                    format!("{}, {} of each game, as {how}", PLACES[at].1, set.full)
                }
            }
            _ => {
                let Ok(c) = l else {
                    return String::new();
                };
                match id {
                    "saves-games" => {
                        let k = c.ignored_paths().len() + c.ignored_registry().len();
                        let mut t = vec![];
                        if !c.ignored_games().is_empty() {
                            t.push(some(c.ignored_games().len(), "game", "games"));
                        }
                        if k > 0 {
                            t.push(some(k, "path or key", "paths and keys"));
                        }
                        if c.no_screenshots() {
                            t.push("no screenshots".into());
                        }
                        if c.cloud_left().0 {
                            t.push("saves in a store's cloud".into());
                        }
                        if t.is_empty() {
                            "Nothing: every game is backed up".into()
                        } else {
                            t.join(", ")
                        }
                    }
                    "saves-sources" => match c.roots().len() {
                        0 => "None added: Lutris's own are found".into(),
                        k => some(k, "place", "places"),
                    },
                    "saves-redirect" => match c.redirects().len() {
                        0 => "None".into(),
                        k => some(k, "redirect", "redirects"),
                    },
                    "saves-custom" => match c.customs().len() {
                        0 => "None".into(),
                        k => some(k, "game", "games"),
                    },
                    "saves-cloud" => match c.cloud().remote {
                        r if r.is_empty() => "None set up".into(),
                        r => r,
                    },
                    _ => String::new(),
                }
            }
        }
    }
    /// The games that can be left out, by what Ludusavi calls them: those of the library, then others it was told of.
    fn ludu_games(&self, c: &Ludu) -> Vec<(String, String)> {
        let set = self.saves_settings();
        let mut l: Vec<(String, String)> = self
            .rows
            .borrow()
            .iter()
            .map(|r| {
                let t = set
                    .titles
                    .get(&r.slug)
                    .cloned()
                    .unwrap_or_else(|| r.name.clone());
                (t, r.name.clone())
            })
            .collect();
        l.sort_by_key(|x| x.1.to_lowercase());
        l.dedup_by(|a, b| a.0.eq_ignore_ascii_case(&b.0));
        for g in c.ignored_games() {
            if !l.iter().any(|x| x.0.eq_ignore_ascii_case(&g)) {
                l.push((g.clone(), g));
            }
        }
        l
    }
    /// A row that opens what can be done with one thing of a list.
    fn ludu_item(
        &self,
        id: &str,
        label: &str,
        text: &str,
        ch: &[(&str, &str, &str)],
        at: i64,
        help: &str,
    ) -> Value {
        self.row(
            id,
            "choice",
            label,
            &[
                ("choices", self.choices_d(ch)),
                ("selected", n(at as f64)),
                ("text", s(text)),
                ("help", s(help)),
            ],
        )
    }
    fn checks(&self, l: &[(String, String, bool)]) -> Value {
        rows(
            l.iter()
                .map(|(i, t, on)| {
                    self.made(
                        "choice",
                        &[
                            ("id", s(i)),
                            ("label", s(t)),
                            ("checked", b(*on)),
                            ("enabled", b(true)),
                        ],
                    )
                })
                .collect(),
        )
    }
    pub(super) fn saves_page(&self, p: &str) -> Vec<Value> {
        if !self.saves_there() {
            return self.saves_none();
        }
        if !self.saves.titled.replace(true) {
            post(|h| h.saves_own_titles());
        }
        let set = self.saves_settings();
        let info = |id: &str, label: &str, t: &str| self.row(id, "info", label, &[("text", s(t))]);
        let section = |id: &str, label: &str| self.row(id, "section", label, &[]);
        let button = |id: &str, label: &str, help: &str, on: bool| {
            self.row(
                id,
                "button",
                label,
                &[("help", s(help)), ("enabled", b(on))],
            )
        };
        let number = |id: &str, label: &str, v: i64, min: i64, max: i64, help: &str| {
            let text = if v == 0 && min == 0 {
                "None".to_string()
            } else {
                v.to_string()
            };
            self.row(
                id,
                "number",
                label,
                &[
                    ("num", n(v as f64)),
                    ("min", n(min as f64)),
                    ("max", n(max as f64)),
                    ("step", n(1.0)),
                    ("text", s(&text)),
                    ("help", s(help)),
                ],
            )
        };
        let busy = self.saves.left.get() > 0;
        let mut l = vec![];
        match p {
            "saves-home" => {
                l.push(self.pick(
                    "saves-mode",
                    "Back up saves",
                    &MODES,
                    Self::saves_mode(&set),
                    "Ludusavi copies the saves of your games, so that they can be put back.",
                ));
                if !set.on {
                    return l;
                }
                self.saves_count(&set);
                let (who, at) = self.saves.lately.borrow().clone();
                let counted = self.saves.tally.borrow().clone();
                let when = match &counted {
                    _ if busy => "Working...".to_string(),
                    _ if at > 0 => format!("{}, {who}", lco_media::saves::when_text(at)),
                    Some(t) if t.newest > 0 => format!(
                        "{}, the newest in the folder",
                        lco_media::saves::when_text(t.newest)
                    ),
                    Some(_) => "None yet".into(),
                    None => "Looking...".into(),
                };
                let said = self.saves.last.borrow().clone();
                let held = match &counted {
                    Some(t) if t.games > 0 => format!(
                        "{}, {}",
                        match t.games {
                            1 => "1 game".to_string(),
                            k => format!("{k} games"),
                        },
                        disk::spoken(disk::Size {
                            bytes: t.bytes,
                            part: false
                        })
                    ),
                    Some(_) if set.place == "ludusavi" && self.ludu().is_err() => {
                        "Ludusavi's settings could not be read".into()
                    }
                    Some(_) if self.saves_dir(&set).is_none() => "No folder is chosen".into(),
                    Some(_) => "No game has a backup there yet".into(),
                    None => "Counting...".into(),
                };
                {
                    // not rows: the cursor goes over what does something, and these stand in the panel below the help
                    let mut t = self.told.borrow_mut();
                    t.fact("Last backup", &when);
                    if !said.is_empty() && !busy {
                        t.fact("What it said", &clipped(&said, 120));
                    }
                    t.fact("In the folder", &held);
                    t.foot = "To put saves back: on the game, More options, Save backups.".into();
                }
                l.push(button(
                    "saves-all",
                    "Back up all games now",
                    "The saves of every game that Ludusavi finds. It may take a minute.",
                    !busy,
                ));
                l.push(button(
                    "saves-open",
                    "Open the backups folder",
                    &format!("On your desktop: {}", self.saves_where(&set)),
                    true,
                ));
                l.push(button(
                    "saves-gui",
                    "Open Ludusavi",
                    "Its own window, for what is not here: what each game saved, its other settings and its own backups.",
                    true,
                ));
            }
            "saves-backup" => {
                let at = PLACES.iter().position(|p| p.0 == set.place).unwrap_or(0);
                l.push(self.pick(
                    "saves-place",
                    "Keep them in",
                    &PLACES,
                    at,
                    "Backups made before stay where they are.",
                ));
                if set.place == "own" {
                    l.push(self.row(
                        "saves-folder",
                        "text",
                        "Folder",
                        &[
                            ("text", s(&set.folder)),
                            ("help", s("A whole path, like /mnt/games/saves, or one that begins with ~/.")),
                        ],
                    ));
                }
                if set.place == "ludusavi" {
                    let theirs = self.ludu();
                    let mut t = self.told.borrow_mut();
                    t.title = "As Ludusavi has it".into();
                    match theirs {
                        Ok(c) => {
                            let (full, small) = c.retention();
                            t.fact("Full backups", &full.to_string());
                            t.fact(
                                "Quick ones",
                                &if small == 0 {
                                    "None".into()
                                } else {
                                    small.to_string()
                                },
                            );
                            t.fact(
                                "Kept as",
                                match c.format().as_str() {
                                    "zip" => "A zip file",
                                    _ => "A folder",
                                },
                            );
                            t.foot =
                                "Set in Ludusavi itself: Open Ludusavi, its Backup tab.".into();
                        }
                        Err(e) => {
                            t.bad("Its settings", &e);
                            t.foot =
                                "How many are kept, and how, is in Ludusavi's own settings.".into();
                        }
                    }
                    return l;
                }
                l.push(section("saves-many", "How many are kept"));
                l.push(number(
                    "saves-full",
                    "Full backups of a game",
                    set.full.into(),
                    1,
                    50,
                    "How many are kept; the oldest goes first. Left and right change it.",
                ));
                l.push(number(
                    "saves-small",
                    "Quick ones between",
                    set.small.into(),
                    0,
                    50,
                    "Between two full backups, smaller ones that hold only what changed since.",
                ));
                l.push(section("saves-how", "How each is written"));
                l.push(self.pick(
                    "saves-format",
                    "Kept as",
                    &[
                        (
                            "simple",
                            "A folder",
                            "The files as they are: easy to look into.",
                        ),
                        ("zip", "A zip file", "One file each: smaller, and tidier."),
                    ],
                    usize::from(set.zip),
                    "How a backup is written.",
                ));
                if set.zip {
                    let at = COMPRESSIONS
                        .iter()
                        .position(|c| c.0 == set.compression)
                        .unwrap_or(1);
                    l.push(self.pick(
                        "saves-compression",
                        "Compression",
                        &COMPRESSIONS,
                        at,
                        "How the zip file is packed.",
                    ));
                    if let (Some((a, b)), Some(v)) = (set.levels(), set.level_now()) {
                        l.push(number(
                            "saves-level",
                            "Compression level",
                            v.into(),
                            a.into(),
                            b.into(),
                            "Higher: smaller, and slower. Left and right change it.",
                        ));
                    }
                }
            }
            _ => {
                let c = match self.ludu() {
                    Ok(c) => c,
                    Err(e) => return vec![info("ludu-none", "Ludusavi's settings", &e)],
                };
                l.extend(self.ludu_page(p, &c, &set, &button));
            }
        }
        l
    }
    fn ludu_page(
        &self,
        p: &str,
        c: &Ludu,
        set: &Settings,
        button: &dyn Fn(&str, &str, &str, bool) -> Value,
    ) -> Vec<Value> {
        let section = |id: &str, label: &str| self.row(id, "section", label, &[]);
        let change: &[(&str, &str, &str)] =
            &[("change", "Change it", ""), ("remove", "Remove it", "")];
        let mut l = vec![];
        match p {
            "saves-sources" => {
                for (i, r) in c.roots().iter().enumerate() {
                    l.push(self.ludu_item(
                        &format!("ludu-root:{i}"),
                        ludusavi::store_name(&r.store),
                        &r.path,
                        change,
                        -1,
                        "A place Ludusavi looks for games and their saves. Lutris's own prefixes are found without these.",
                    ));
                }
                let stores: Vec<(&str, &str, &str)> =
                    STORES.iter().map(|s| (s.0, s.1, "")).collect();
                l.push(self.row(
                    "ludu-root-add",
                    "choice",
                    "Add a place",
                    &[
                        ("choices", self.choices_d(&stores)),
                        ("selected", n(-1.0)),
                        (
                            "help",
                            s("Lutris's own prefixes are found without one. Choose what kind of place it is, then type its folder."),
                        ),
                    ],
                ));
            }
            "saves-games" => {
                l.push(section("saves-whole", "Whole games"));
                let left = c.ignored_games();
                let games = self.ludu_games(c);
                let k = left.len();
                let l2: Vec<(String, String, bool)> = games
                    .into_iter()
                    .map(|(t, name)| {
                        let on = left.iter().any(|x| x.eq_ignore_ascii_case(&t));
                        (t, name, on)
                    })
                    .collect();
                l.push(self.row(
                    "saves-ignored",
                    "multichoice",
                    "Left out of the backups",
                    &[
                        ("choices", self.checks(&l2)),
                        (
                            "text",
                            s(&if k == 0 {
                                "None".to_string()
                            } else {
                                format!("{k} games")
                            }),
                        ),
                        (
                            "help",
                            s("A checked game is never backed up. Press A on one to change it."),
                        ),
                    ],
                ));
                l.push(section("saves-else", "Other things left out"));
                l.push(self.pick(
                    "saves-shots",
                    "Screenshots",
                    &[
                        (
                            "keep",
                            "Back them up",
                            "Screenshots a store keeps among the saves are backed up too.",
                        ),
                        (
                            "leave",
                            "Leave them out",
                            "Steam's and such: smaller backups.",
                        ),
                    ],
                    usize::from(c.no_screenshots()),
                    "The screenshots that stores keep with the saves.",
                ));
                let (on, stores) = c.cloud_left();
                l.push(self.pick(
                    "saves-cloudleft",
                    "Saves in a store's cloud",
                    &[
                        ("ours", "Back them up anyway", "A second copy never hurts."),
                        (
                            "leave",
                            "Leave them to the store",
                            "Games whose store keeps their saves in its own cloud are not backed up, for the stores checked below.",
                        ),
                    ],
                    usize::from(on),
                    "Steam Cloud and the like already keep some saves.",
                ));
                if on {
                    let l2: Vec<(String, String, bool)> = CLOUDS
                        .iter()
                        .map(|x| (x.0.into(), x.1.into(), stores.iter().any(|s| s == x.0)))
                        .collect();
                    let k = l2.iter().filter(|x| x.2).count();
                    l.push(self.row(
                        "saves-cloudstores",
                        "multichoice",
                        "Stores",
                        &[
                            ("choices", self.checks(&l2)),
                            ("text", s(&format!("{k} of {}", l2.len()))),
                            ("help", s("Whose cloud is trusted.")),
                        ],
                    ));
                }
                l.push(section("ludu-paths", "Files and folders left out"));
                for (i, x) in c.ignored_paths().iter().enumerate() {
                    l.push(self.ludu_item(
                        &format!("ludu-path:{i}"),
                        x,
                        "",
                        change,
                        -1,
                        "Left out of every game's backup.",
                    ));
                }
                l.push(button(
                    "ludu-path-add",
                    "Leave out a file or folder",
                    "Of every game. * stands for any name, as in */cache.",
                    true,
                ));
                l.push(section("ludu-regs", "Registry keys left out"));
                for (i, x) in c.ignored_registry().iter().enumerate() {
                    l.push(self.ludu_item(
                        &format!("ludu-reg:{i}"),
                        x,
                        "",
                        change,
                        -1,
                        "Left out of every Windows game's backup.",
                    ));
                }
                l.push(button(
                    "ludu-reg-add",
                    "Leave out a registry key",
                    "Of the Windows games, as HKEY_CURRENT_USER/Software/Some Maker.",
                    true,
                ));
            }
            "saves-redirect" => {
                let kinds: Vec<(&str, &str, &str)> = REDIRECTS
                    .iter()
                    .map(|k| (k.0, k.1, ""))
                    .chain([
                        ("source", "Change where from", ""),
                        ("target", "Change where to", ""),
                        ("remove", "Remove it", ""),
                    ])
                    .collect();
                for (i, x) in c.redirects().iter().enumerate() {
                    let at = REDIRECTS.iter().position(|k| k.0 == x.kind).unwrap_or(1);
                    l.push(self.ludu_item(
                        &format!("ludu-redir:{i}"),
                        &format!("{} \u{2192} {}", x.source, x.target),
                        REDIRECTS[at].1,
                        &kinds,
                        at as i64,
                        "Puts the saves of one folder in another, as when a game moved to another drive.",
                    ));
                }
                l.push(button(
                    "ludu-redir-add",
                    "Add a redirect",
                    "First the folder it is from, then the one it goes to.",
                    true,
                ));
                l.push(self.pick(
                    "saves-reverse",
                    "When restoring",
                    &[
                        ("as", "As they are", "Each redirect works as it is set."),
                        (
                            "reverse",
                            "Turned around",
                            "Redirects made for backing up work backwards: the saves go back where they came from.",
                        ),
                    ],
                    usize::from(c.reverse_redirects()),
                    "How redirects are used when a backup is put back.",
                ));
            }
            "saves-custom" => {
                for (i, g) in c.customs().iter().enumerate() {
                    let mut ch: Vec<(String, String)> = vec![
                        ("on".into(), "Back it up".into()),
                        ("off".into(), "Leave it out".into()),
                        ("add".into(), "Add a file or folder".into()),
                    ];
                    ch.extend(
                        g.files
                            .iter()
                            .map(|f| ("drop".into(), format!("Take out {f}"))),
                    );
                    ch.push(("remove".into(), "Remove the game".into()));
                    let ch: Vec<(&str, &str, &str)> = ch
                        .iter()
                        .map(|x| (x.0.as_str(), x.1.as_str(), ""))
                        .collect();
                    let k = g.files.len();
                    let t = format!(
                        "{} {}, {}",
                        k,
                        if k == 1 {
                            "file or folder"
                        } else {
                            "files or folders"
                        },
                        if g.ignore { "left out" } else { "backed up" }
                    );
                    l.push(self.ludu_item(
                        &format!("ludu-custom:{i}"),
                        &g.name,
                        &t,
                        &ch,
                        i64::from(g.ignore),
                        "A game Ludusavi does not know, or other places of one it knows. Press A to back it up, leave it out, or change its files.",
                    ));
                }
                l.push(button(
                    "ludu-custom-add",
                    "Add a game",
                    "Its name, then a file or folder of its saves.",
                    true,
                ));
            }
            "saves-cloud" => {
                let cl = c.cloud();
                {
                    let mut t = self.told.borrow_mut();
                    t.title = "Ludusavi's cloud".into();
                    if cl.remote.is_empty() {
                        t.fact("Sent to", "None set up");
                        t.foot = "Ludusavi sets one up in its own window: Other, Cloud.".into();
                    } else {
                        t.fact("Sent to", &cl.remote);
                        if !cl.path.is_empty() {
                            t.fact("Folder there", &cl.path);
                        }
                        t.fact(
                            "Its own backups",
                            if cl.synchronize {
                                "Sent too"
                            } else {
                                "Not sent"
                            },
                        );
                        if set.place != "ludusavi" {
                            t.fact("Made here", "Kept on this computer");
                            t.foot = "They can go to the cloud only when kept where Ludusavi keeps its own: Where and how many, Keep them in.".into();
                        }
                    }
                }
                if !cl.remote.is_empty() && set.place == "ludusavi" {
                    l.push(self.pick(
                        "saves-cloud",
                        "Backups made here",
                        &[
                            (
                                "off",
                                "Kept on this computer",
                                "Nothing is sent from the console.",
                            ),
                            (
                                "on",
                                "Sent to the cloud too",
                                "After each backup Ludusavi sends it to the cloud above.",
                            ),
                        ],
                        usize::from(set.cloud),
                        "Whether the console's backups go to the cloud.",
                    ));
                }
                l.push(section("saves-list-head", "Ludusavi's list of games"));
                l.push(button(
                    "saves-update",
                    "Update the game list",
                    "Where each game keeps its saves, from the internet. Ludusavi needs it to find the saves of newer games.",
                    self.saves.left.get() == 0,
                ));
            }
            _ => {}
        }
        l
    }
    pub(super) fn saves_choose(self: &Rc<Live>, id: &str, i: usize) {
        let (head, at) = match id.split_once(':') {
            Some((h, k)) => (h, k.parse::<usize>().ok()),
            None => (id, None),
        };
        let at = at.unwrap_or(0);
        match head {
            "saves-mode" => self.saves_change(|x| {
                x.on = i > 0;
                x.after = i == 2;
            }),
            "saves-place" => self.saves_place(i),
            "saves-format" => self.saves_change(|x| x.zip = i == 1),
            "saves-compression" => {
                self.saves_change(|x| x.compression = COMPRESSIONS[i.min(3)].0.into())
            }
            "saves-cloud" => self.saves_change(|x| x.cloud = i == 1),
            "saves-shots" => self.ludu_change(|c| c.set_no_screenshots(i == 1)),
            "saves-cloudleft" => self.ludu_change(|c| {
                let (_, l) = c.cloud_left();
                // the first time every store is trusted
                let l = if l.is_empty() {
                    CLOUDS.iter().map(|x| x.0.to_string()).collect()
                } else {
                    l
                };
                c.set_cloud_left(i == 1, &l);
            }),
            "saves-reverse" => self.ludu_change(|c| c.set_reverse_redirects(i == 1)),
            "ludu-root-add" => {
                let Some(st) = STORES.get(i) else { return };
                self.ask_text(&ask(
                    &format!("ludu-root-add:{}", st.0),
                    &format!("Folder of {}", st.1),
                    FOLDER,
                    "",
                ));
            }
            "ludu-root" | "ludu-path" | "ludu-reg" => {
                let Ok(c) = self.ludu() else { return };
                let now = match head {
                    "ludu-root" => c.roots().get(at).map(|r| r.path.clone()),
                    "ludu-path" => c.ignored_paths().get(at).cloned(),
                    _ => c.ignored_registry().get(at).cloned(),
                };
                let Some(now) = now else { return };
                if i == 0 {
                    self.ask_text(&ask(id, "Change it", FOLDER, &now));
                    return;
                }
                self.ludu_change(|c| match head {
                    "ludu-root" => {
                        let mut l = c.roots();
                        l.remove(at);
                        c.set_roots(&l);
                    }
                    "ludu-path" => {
                        let mut l = c.ignored_paths();
                        l.remove(at);
                        c.set_ignored_paths(&l);
                    }
                    _ => {
                        let mut l = c.ignored_registry();
                        l.remove(at);
                        c.set_ignored_registry(&l);
                    }
                });
            }
            "ludu-redir" => {
                let Some(r) = self
                    .ludu()
                    .ok()
                    .and_then(|c| c.redirects().get(at).cloned())
                else {
                    return;
                };
                match i {
                    0..=2 => self.ludu_change(|c| {
                        let mut l = c.redirects();
                        l[at].kind = REDIRECTS[i].0.into();
                        c.set_redirects(&l);
                    }),
                    3 => self.ask_text(&ask(
                        &format!("ludu-redir-src:{at}"),
                        "Redirect from",
                        FOLDER,
                        &r.source,
                    )),
                    4 => self.ask_text(&ask(
                        &format!("ludu-redir-dst:{at}"),
                        "Redirect to",
                        FOLDER,
                        &r.target,
                    )),
                    _ => self.ludu_change(|c| {
                        let mut l = c.redirects();
                        l.remove(at);
                        c.set_redirects(&l);
                    }),
                }
            }
            "ludu-custom" => {
                let Some(g) = self.ludu().ok().and_then(|c| c.customs().get(at).cloned()) else {
                    return;
                };
                let k = g.files.len();
                match i {
                    0 | 1 => self.ludu_change(|c| {
                        let mut l = c.customs();
                        l[at].ignore = i == 1;
                        c.set_customs(&l);
                    }),
                    2 => self.ask_text(&ask(
                        &format!("ludu-custom-file:{}", g.name),
                        "A file or folder of its saves",
                        FOLDER,
                        "",
                    )),
                    j if j < 3 + k => self.ludu_change(|c| {
                        let mut l = c.customs();
                        l[at].files.remove(j - 3);
                        c.set_customs(&l);
                    }),
                    _ => self.ludu_change(|c| {
                        let mut l = c.customs();
                        l.remove(at);
                        c.set_customs(&l);
                    }),
                }
            }
            _ => {}
        }
    }
    /// One of a list with checks was checked or not.
    pub(super) fn saves_check(self: &Rc<Live>, id: &str, i: usize) {
        match id {
            "saves-ignored" => {
                let Ok(c) = self.ludu() else { return };
                let Some((t, name)) = self.ludu_games(&c).get(i).cloned() else {
                    return;
                };
                let adds = !(c.ignored_games().iter()).any(|x| x.eq_ignore_ascii_case(&t));
                self.ludu_change(|c| {
                    let mut l = c.ignored_games();
                    match adds {
                        true => l.push(t.clone()),
                        false => l.retain(|x| !x.eq_ignore_ascii_case(&t)),
                    }
                    c.set_ignored_games(&l);
                });
                if adds && t == name {
                    self.saves_ask_titles(&name, false);
                }
            }
            "saves-cloudstores" => {
                let Some(st) = CLOUDS.get(i) else { return };
                self.ludu_change(|c| {
                    let (on, mut l) = c.cloud_left();
                    match l.iter().position(|x| x == st.0) {
                        Some(k) => {
                            l.remove(k);
                        }
                        None => l.push(st.0.into()),
                    }
                    c.set_cloud_left(on, &l);
                });
            }
            _ => {}
        }
    }
    /// What was typed for a page of the backups. None: it is not for them; an error: why it is wrong; else what is
    /// asked next.
    pub(super) fn saves_typed(
        self: &Rc<Live>,
        o: &str,
        v: &str,
    ) -> Option<Result<Option<Ask>, String>> {
        if o == "saves-folder" {
            return Some(self.saves_folder(v).map(|_| None));
        }
        if !o.starts_with("ludu-") {
            return None;
        }
        let v = v.trim().to_string();
        if v.is_empty() {
            return Some(Err("Type something first.".into()));
        }
        let (head, rest) = o.split_once(':').unwrap_or((o, ""));
        let at = rest.parse::<usize>().unwrap_or(usize::MAX);
        let mut next = None;
        let r = self.ludu().and_then(|mut c| {
            match head {
                "ludu-root" => {
                    let mut l = c.roots();
                    l.get_mut(at).ok_or("It is gone.")?.path = v;
                    c.set_roots(&l);
                }
                "ludu-root-add" => {
                    let mut l = c.roots();
                    l.push(Root {
                        store: rest.into(),
                        path: v,
                    });
                    c.set_roots(&l);
                }
                "ludu-path" | "ludu-path-add" => {
                    let mut l = c.ignored_paths();
                    match l.get_mut(at) {
                        Some(x) => *x = v,
                        None => l.push(v),
                    }
                    c.set_ignored_paths(&l);
                }
                "ludu-reg" | "ludu-reg-add" => {
                    let mut l = c.ignored_registry();
                    match l.get_mut(at) {
                        Some(x) => *x = v,
                        None => l.push(v),
                    }
                    c.set_ignored_registry(&l);
                }
                "ludu-redir-src" | "ludu-redir-dst" => {
                    let mut l = c.redirects();
                    let x = l.get_mut(at).ok_or("It is gone.")?;
                    if head == "ludu-redir-src" {
                        x.source = v
                    } else {
                        x.target = v
                    }
                    c.set_redirects(&l);
                }
                "ludu-redir-add" => {
                    next = Some(ask(
                        &format!("ludu-redir-to:{v}"),
                        "Redirect to",
                        FOLDER,
                        "",
                    ));
                    return Ok(());
                }
                "ludu-redir-to" => {
                    let mut l = c.redirects();
                    l.push(Redirect {
                        kind: "backup".into(),
                        source: rest.into(),
                        target: v,
                    });
                    c.set_redirects(&l);
                }
                "ludu-custom-add" => {
                    let mut l = c.customs();
                    if l.iter().any(|g| g.name.eq_ignore_ascii_case(&v)) {
                        return Err("There is one of that name already.".into());
                    }
                    l.push(Custom {
                        name: v.clone(),
                        files: vec![],
                        ignore: false,
                    });
                    c.set_customs(&l);
                    next = Some(ask(
                        &format!("ludu-custom-file:{v}"),
                        "A file or folder of its saves",
                        FOLDER,
                        "",
                    ));
                }
                "ludu-custom-file" => {
                    let mut l = c.customs();
                    let g = l.iter_mut().find(|g| g.name == rest).ok_or("It is gone.")?;
                    if !g.files.contains(&v) {
                        g.files.push(v);
                    }
                    c.set_customs(&l);
                }
                _ => return Err("Nothing takes this.".into()),
            }
            c.write()
        });
        Some(r.map(|()| next))
    }
    fn saves_change(self: &Rc<Live>, f: impl FnOnce(&mut Settings)) {
        let Some(cfg) = self.saves.cfg.get() else {
            return;
        };
        let mut set = Settings::read(&cfg.settings);
        f(&mut set);
        if let Err(e) = set.keep(&cfg.settings) {
            tracing::warn!("the save backup settings are not kept: {e}");
            self.toast("It could not be saved.");
        }
        // the place or the folder may be another now
        self.saves_recount();
        self.saves_fill();
        self.backups_changed();
    }
    /// A switch of the page. False: it is none of them.
    pub(super) fn saves_flag(self: &Rc<Live>, id: &str, on: bool) -> bool {
        self.saves_change(|x| match id {
            "saves-on" => x.on = on,
            "saves-after" => x.after = on,
            "saves-zip" => x.zip = on,
            "saves-cloud" => x.cloud = on,
            _ => {}
        });
        true
    }
    pub(super) fn saves_place(self: &Rc<Live>, i: usize) {
        if i == 1 && self.ludu().is_ok_and(|c| !c.cloud().remote.is_empty()) {
            // Ludusavi's cloud stays off for backups made here until it is chosen
            self.saves_change(|x| x.cloud = false);
        }
        self.saves_change(|x| x.place = PLACES[i.min(2)].0.into());
        if i == 2 && self.saves_settings().folder.is_empty() {
            self.toast("Now choose the folder.");
        }
    }
    pub(super) fn saves_step(self: &Rc<Live>, id: &str, d: f64) {
        self.saves_change(|x| {
            if id == "saves-level" {
                if let (Some((a, b)), Some(v)) = (x.levels(), x.level_now()) {
                    x.level = (v + d as i32).clamp(a, b);
                }
                return;
            }
            let (v, min) = match id {
                "saves-full" => (&mut x.full, 1.0),
                _ => (&mut x.small, 0.0),
            };
            *v = (f64::from(*v) + d).clamp(min, 50.0) as u32;
        });
        self.sound("list-click");
    }
    /// A button of the pages. False: it is none of them.
    pub(super) fn saves_press(self: &Rc<Live>, id: &str) -> bool {
        match id {
            "saves-all" => self.saves_ask(Job::All),
            "saves-update" => self.saves_ask(Job::Update),
            "saves-open" => {
                let p = self.saves_dir(&self.saves_settings());
                match p {
                    Some(p) if !self.trial => {
                        let _ = std::fs::create_dir_all(&p);
                        open(&p);
                        self.toast("The folder is open on your desktop.");
                    }
                    Some(_) => {}
                    None => self.toast("Ludusavi has no folder for them yet."),
                }
            }
            "saves-gui" => {
                let Some(c) = self.saves.cfg.get() else {
                    return true;
                };
                if self.trial {
                    return true;
                }
                // one window: a second one would fight the first over Ludusavi's settings
                let mut gui = self.saves.gui.borrow_mut();
                if let Some(c) = gui.as_mut() {
                    match c.try_wait() {
                        Ok(None) => {
                            drop(gui);
                            self.toast("Ludusavi is already open.");
                            return true;
                        }
                        _ => *gui = None,
                    }
                }
                let (exe, args) = gui_command(&c.program);
                let run = std::process::Command::new(exe)
                    .args(args)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn();
                match run {
                    Ok(child) => {
                        *gui = Some(child);
                        drop(gui);
                        self.toast("Ludusavi is opening on your desktop.");
                    }
                    Err(e) => {
                        drop(gui);
                        tracing::warn!("ludusavi: {e}");
                        self.toast("Ludusavi could not be opened.");
                    }
                }
            }
            "ludu-path-add" => self.ask_text(&ask(id, "Leave out a file or folder", FOLDER, "")),
            "ludu-reg-add" => self.ask_text(&ask(
                id,
                "Leave out a registry key",
                "As HKEY_CURRENT_USER/Software/Some Maker.",
                "",
            )),
            "ludu-redir-add" => self.ask_text(&ask(id, "Redirect from", FOLDER, "")),
            "ludu-custom-add" => {
                self.ask_text(&ask(id, "The game's name", "As you want it called.", ""))
            }
            _ => return false,
        }
        true
    }
    /// The folder was typed in. Wrong: why.
    pub(super) fn saves_folder(self: &Rc<Live>, typed: &str) -> Result<(), String> {
        let t = typed.trim();
        let home = &self
            .saves
            .cfg
            .get()
            .ok_or("Ludusavi is not here.")?
            .roots
            .home;
        if !t.is_empty() && folder_of(t, home).is_none() {
            return Err("It must be a whole path, like /mnt/games/saves.".into());
        }
        self.saves_change(|x| x.folder = t.into());
        Ok(())
    }
}

#[cfg(test)]
#[path = "saves_tests.rs"]
mod tests;
