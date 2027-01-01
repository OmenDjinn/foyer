//! Backups of the games' saves: the page of the settings, the menu of a game, and the one made when a game closes. The
//! work is done by `lco_media::saves`, which asks Ludusavi. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_media::facts::disk;
use lco_media::ludusavi::{
    self, CLOUDS, Config as Ludu, Custom, REDIRECTS, Redirect, Root, STORES,
};
use lco_media::save_rule::{self, BY_HAND, Rule, games_of, platform, platform_name};
use lco_media::saves::{
    Cfg, Found, Game, Job, Said, Saves as Asker, Settings, find_dir, folder_of,
};
use lco_parts::parts::LUDUSAVI;
use lco_services::saves::Ask;
pub(super) use lco_services::saves::*;
use lco_services::saves_page::count;

const FOLDER: &str = "A whole path, like /mnt/games/Steam. Ludusavi also takes ~ for your home and its own <home> and such.";
/// what opens the menu of a game's saves: this, then its key
pub(super) const MENU: &str = "saves:";

/// One of a list with checks.
#[derive(Default)]
struct Check {
    id: String,
    name: String,
    /// what is said of it when it is in front
    about: String,
    on: bool,
    /// it stands so for another reason, and is not changed here
    fixed: bool,
}

/// A game that is left out with its platform, or that Ludusavi's settings name as one that is not.
#[derive(Debug, Clone, PartialEq)]
struct Anyway {
    /// what Ludusavi calls it, or its name here until that is known
    title: String,
    name: String,
    /// its platform; "": it is not in the library
    from: String,
    on: bool,
    /// the user leaves the saves of such games to that store's cloud, where it has one for them: that counts for this one too
    trusted: bool,
}

/// The titles take the place of a game's name in a list. It stays too when it can mean another game.
fn named_by(l: &mut Vec<String>, name: &str, titles: &[&String], stays: bool) {
    let Some(mut at) = l.iter().position(|x| x == name) else {
        return;
    };
    match stays {
        true => at = l.len(),
        false => drop(l.remove(at)),
    }
    for t in titles.iter().rev() {
        if !l.contains(t) {
            l.insert(at, t.to_string());
        }
    }
}

/// Which Ludusavi is asked, and where its settings are. It changes when the extension is installed or removed, which is so seldom that the
/// one before may stay in memory: whoever is reading it then goes on with it.
#[derive(Default)]
pub(super) struct Source(Cell<Option<&'static Cfg>>);

impl Source {
    pub(super) fn get(&self) -> Option<&'static Cfg> {
        self.0.get()
    }
    pub(super) fn set(&self, c: Cfg) {
        self.0.set(Some(Box::leak(Box::new(c))));
    }
}

#[derive(Default)]
pub(super) struct Saves {
    pub(super) cfg: Source,
    pub(super) asker: RefCell<Option<Asker>>,
    /// the console's data folder, for when Ludusavi is looked for again
    data: RefCell<PathBuf>,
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
    /// where one that is open says so, whoever opened it; none in a test
    runtime: RefCell<Option<PathBuf>>,
    /// its titles were asked for since the console started (`saves_own_titles`)
    titled: Cell<bool>,
    /// What it calls the games, by their keys ("": it does not know the game), as the page of the backups keeps it, or as it was said since;
    /// none: not read yet. And whether that was asked for from here (`saves_ask_names`).
    told: RefCell<Option<BTreeMap<String, String>>>,
    told_asked: Cell<bool>,
    /// where the games are from, by their keys (`saves_from`), and what that was told by
    from: RefCell<HashMap<String, (disk::Place, String)>>,
    /// what the worker was asked for
    #[cfg(test)]
    pub(super) jobs: RefCell<Vec<Job>>,
}

/// So many backups can be kept at most. Ludusavi's own settings may hold more: a press never takes that down to this.
fn most(now: u32) -> i64 {
    now.max(50).into()
}

/// What is said below a list of games of the hidden ones: that they are not in it.
fn not_named(hidden: usize) -> String {
    match hidden {
        0 => String::new(),
        1 => " A hidden game is not in this list.".into(),
        n => format!(" {n} hidden games are not in this list."),
    }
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
                // the extension, when that is the one in use (docs/components.md)
                let k = lco_parts::parts::known(LUDUSAVI)?;
                if let Some(path) = lco_base::parts::file(LUDUSAVI, k.program) {
                    let first = vec![];
                    return Some(lco_media::saves::Program { path, first });
                }
                let path = std::env::var("PATH").unwrap_or_default();
                lco_media::saves::find_program(&path, Path::new(&home))
            }),
        };
        *self.saves.data.borrow_mut() = data.into();
        let Some(mut program) = program else {
            self.saves.cfg.0.set(None);
            return;
        };
        // where Ludusavi's own settings are: a test gives a folder of its own, which Ludusavi is told of too
        let ludu = match std::env::var_os("LCO_LUDUSAVI_CONFIG") {
            Some(d) => {
                program.first.extend(["--config".into(), d.clone()]);
                Some(PathBuf::from(d))
            }
            None if test || std::env::var_os("LCO_LUDUSAVI").is_some() => None,
            None => std::env::var_os("HOME").map(|h| {
                let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
                find_dir(&program, Path::new(&h), config)
            }),
        };
        *self.saves.ludu.borrow_mut() = ludu.clone();
        let cfg = Cfg {
            program,
            settings: page::keys_file().with_file_name("saves.toml"),
            data: data.into(),
            roots: self.disk_roots(),
            ludu,
        };
        let own = |k| std::env::var_os(k).is_none();
        if !test && own("LCO_LUDUSAVI") && own("LCO_LUDUSAVI_CONFIG") {
            // (it is started for this once, for a few milliseconds)
            let path = std::env::var("PATH").unwrap_or_default();
            let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
            let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
            let r = lco_media::saves::go_over(&cfg, &path, runtime.as_deref())
                .and_then(|()| lco_media::saves::go_back(&cfg, config));
            if let Err(e) = r {
                tracing::warn!("the console's own Ludusavi: {e}");
            }
            *self.saves.runtime.borrow_mut() = runtime;
        }
        self.saves.cfg.set(cfg);
    }
    /// The extension was installed, updated or removed: the pages come, go, or ask the new one.
    pub(super) fn saves_look_again(self: &Rc<Live>) {
        let of = |l: &Live| {
            l.saves_cfg()
                .map(|c| (c.program.path.clone(), c.ludu.clone()))
        };
        let before = of(self);
        let data = self.saves.data.borrow().clone();
        self.saves_set(&data, self.trial);
        if before == of(self) {
            // (a new version lies behind the same path)
            return;
        }
        // the one that was asked goes with its thread. Nothing is under way: the update waited for that (`saves_at_work`)
        self.saves.asker.take();
        self.saves.found.take();
        self.saves.key.take();
        self.saves.told.take();
        self.saves.told_asked.set(false);
        self.saves.titled.set(false);
        self.saves_recount();
        self.saves_fill();
    }
    /// A backup is made or put back, or its window is open: no other version of it now.
    pub(super) fn saves_at_work(&self) -> bool {
        self.saves.left.get() > 0 || self.saves_window()
    }
    /// Where this game is from. For one that Steam starts a small file may have to be read, so it is kept in mind.
    pub(super) fn saves_from(&self, g: &Game) -> String {
        let Some(cfg) = self.saves.cfg.get() else {
            return String::new();
        };
        let mut l = self.saves.from.borrow_mut();
        if let Some((_, from)) = l.get(&g.key).filter(|x| x.0 == g.place) {
            return from.clone();
        }
        let from = platform(&g.place, &cfg.roots);
        l.insert(g.key.clone(), (g.place.clone(), from.clone()));
        from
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
    /// The settings as they count: how backups are made in Ludusavi's own folder is in its own settings.
    pub(super) fn saves_counted(&self) -> Result<Settings, String> {
        let set = self.saves_settings();
        match set.place == "ludusavi" {
            true => Ok(set.made(self.ludu()?.making())),
            false => Ok(set),
        }
    }
    /// Do the backups go to Ludusavi's cloud too?
    fn saves_in_cloud(&self) -> bool {
        self.saves_cfg()
            .is_some_and(|c| c.in_cloud(&self.saves_settings()))
    }
    /// Is it the console's own build of Ludusavi, the one with smart sync?
    fn saves_ours(&self) -> bool {
        self.saves_cfg().is_some_and(|c| c.program.is_ours())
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
            .borrow_mut()
            .get_or_insert_with(|| Asker::new(cfg.clone(), |s| post(move |h| h.saves_said(s))))
            .ask(j);
        self.saves_fill();
    }
    /// Of several games that are backed up no other one is begun.
    pub(super) fn saves_stop(&self) {
        if let Some(a) = &*self.saves.asker.borrow() {
            a.stop();
        }
    }
    /// Why a backup of this game cannot be put back now. Nothing else may be waiting: the game could be started before its turn
    /// comes, or a new backup push the chosen one out.
    pub(super) fn saves_hold(&self, key: &str) -> Option<&'static str> {
        if self.keys_there().iter().any(|k| k == key) {
            return Some("Close the game first.");
        }
        self.saves_busy()
    }
    /// Why nothing can be deleted now: what waits could make it another backup, or need it.
    pub(super) fn saves_busy(&self) -> Option<&'static str> {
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
            Said::Began(_) | Said::Checked(..) | Said::Step(..) => return,
            Said::Names(Err(e)) => {
                tracing::warn!("what Ludusavi calls the games: {e}");
                return;
            }
            Said::Names(Ok(l)) => {
                if self.saves.told.replace(Some(l.clone())) == Some(l) {
                    return;
                }
            }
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
                match &out {
                    Ok(_) => self.parts_worked(LUDUSAVI),
                    // (a game without saves says nothing about the program)
                    Err(e) if e.contains("could not be started") => self.parts_failed(LUDUSAVI, e),
                    Err(_) => {}
                }
                let left = self.saves.left.get();
                self.saves.left.set(left.saturating_sub(1));
                if matches!(j, Job::Restore(..) | Job::Undo(..)) {
                    self.saves.back.borrow_mut().clear();
                }
                // after a game nothing is said of one that has no saves
                let quiet = matches!(j, Job::After(..));
                let (Ok(t) | Err(t)) = &out;
                if !quiet {
                    self.toast(t);
                }
                if !(quiet && out.is_err()) {
                    *self.saves.last.borrow_mut() = t.clone();
                }
                if matches!(j, Job::Update) && out.is_ok() {
                    // (it may know games now that it did not)
                    self.saves.told_asked.set(false);
                }
                let who = match &j {
                    // (the settings show who that was)
                    Job::BackUp(g) | Job::After(g, _) if self.is_hidden(&g.key) => {
                        Some("A hidden game".to_string())
                    }
                    Job::BackUp(g) | Job::After(g, _) => Some(g.name.clone()),
                    Job::All(_) | Job::Several(_) => Some("All games".to_string()),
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
            self.saves_ask(Job::BackUp(g));
        }
    }
    /// `Saves.back-up-all`
    pub(super) fn saves_back_up_all(&self) {
        if self.saves_on() {
            self.saves_ask(self.saves_all());
        }
    }
    fn saves_all(&self) -> Job {
        Job::All(self.saves_library())
    }
    /// All games, the hidden ones too.
    fn saves_library(&self) -> Vec<Game> {
        self.rows.borrow().iter().map(game_of).collect()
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
    /// Why the saves of this game are backed up only when somebody asks for it, as far as the settings say it.
    fn saves_why_out(&self, key: &str) -> Option<String> {
        let g = self.saves_game(key)?;
        let set = self.saves_settings();
        let found = self.saves.found.borrow();
        let title = match (set.titles.get(&g.slug), &*found) {
            (Some(t), _) => t.as_str(),
            (None, Some(Ok(f))) => f.title.as_str(),
            _ => "",
        };
        let (from, rule) = (self.saves_from(&g), self.saves_rule());
        if rule.takes(&from, &g, title, &set)
            && !(self.saves_stays(&set, &rule)).contains(&self.saves_title(&set, &g))
        {
            return Some(format!("{} are left out", games_of(&from)));
        }
        let own = self.ludu().ok()?;
        lco_media::saves::left_by_name(&own, &g, title, &set)
            .then(|| "This game is left out".into())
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
            if let Some(why) = self.saves_why_out(key) {
                l.push(tell(&why));
            }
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
                self.saves_ask(Job::BackUp(g));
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
                    self.saves_ask(Job::After(g, self.saves_library()));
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
        if self.saves_window() {
            // while its window is open its list cannot be changed: they are asked for again when it is closed
            self.saves.titled.set(false);
            return;
        }
        let stays = other || new.len() < games.len();
        let titles: Vec<&String> = new.iter().map(|x| x.1).collect();
        self.saves_change(|s| {
            let l = new.iter().map(|(g, t)| (g.slug.clone(), t.to_string()));
            s.titles.extend(l);
            let mut but = s.but.iter().cloned().collect();
            named_by(&mut but, name, &titles, stays);
            s.but = but.into_iter().collect();
        });
        self.ludu_change(|c| {
            let mut l = c.ignored_games();
            if l.contains(name) {
                named_by(&mut l, name, &titles, stays);
                c.set_ignored_games(&l);
            }
            let (stores, mut but) = c.stores_out();
            if but.contains(name) {
                named_by(&mut but, name, &titles, stays);
                c.set_stores_out(stores, but);
            }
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
    /// What Ludusavi calls a game: as it is kept in the settings, or as it was said last. Until that is known, its name here.
    fn saves_title(&self, set: &Settings, g: &Game) -> String {
        if let Some(t) = set.titles.get(&g.slug) {
            return t.clone();
        }
        let t = self.saves_told(&g.key).filter(|t| !t.is_empty());
        t.unwrap_or_else(|| g.name.clone())
    }
    fn saves_told(&self, key: &str) -> Option<String> {
        let mut l = self.saves.told.borrow_mut();
        // (that page keeps it from one start of the console to the next)
        let l = l.get_or_insert_with(|| self.backups_titles());
        l.get(key).cloned()
    }
    /// The lists of Ludusavi's settings may hold a title that no game here goes by, as far as it is known: a game was chosen in its own window,
    /// and the library writes its name another way. What it calls all of them is asked for then, once.
    fn saves_ask_names(&self) {
        if self.saves.told_asked.get() {
            return;
        }
        let set = self.saves_settings();
        let mut l = self.saves_rule().but;
        l.extend(self.ludu().map(|c| c.ignored_games()).unwrap_or_default());
        for g in self.saves_library() {
            l.remove(&self.saves_title(&set, &g));
            l.remove(&g.name);
        }
        if !l.is_empty() {
            self.saves.told_asked.set(true);
            self.saves_ask(Job::Names(self.saves_library()));
        }
    }
    /// Games an older Foyer left out are in Ludusavi's list under the name they have here, which it does not go by. Its own
    /// titles are asked for once, when its pages are first looked at.
    fn saves_own_titles(&self) {
        let mut l = self.saves_settings().but;
        if let Ok(c) = self.ludu() {
            l.extend(c.ignored_games());
            l.extend(c.stores_out().1);
        }
        for name in l {
            self.saves_ask_titles(&name, true);
        }
    }

    // ---- whole platforms
    /// What is left out as a whole (`Cfg::rule`).
    pub(super) fn saves_rule(&self) -> Rule {
        let (cfg, own) = (self.saves.cfg.get(), self.ludu().ok());
        cfg.map(|c| c.rule(&self.saves_settings(), own.as_ref()))
            .unwrap_or_default()
    }
    /// The platforms that can be left out, and how many games are from there: those of the library, then the other stores. (A hidden
    /// game is not counted: the number could tell of it.)
    fn saves_platforms(&self, rule: &Rule) -> Vec<(String, usize)> {
        let mut n: BTreeMap<String, usize> = BTreeMap::new();
        for r in self.rows.borrow().iter().filter(|r| !r.hidden) {
            *n.entry(self.saves_from(&game_of(r))).or_default() += 1;
        }
        n.remove("");
        let mut l: Vec<String> = save_rule::STORES.iter().map(|s| s.0.into()).collect();
        for p in n.keys().chain(&rule.out) {
            if !l.contains(p) {
                l.push(p.clone());
            }
        }
        let mut l: Vec<(String, usize)> = l
            .into_iter()
            .map(|p| (p.clone(), n.get(&p).copied().unwrap_or(0)))
            .collect();
        l.sort_by_key(|x| x.1 == 0);
        l
    }
    /// The games that are left out with their platform, with those that are backed up all the same, and how many hidden ones there are:
    /// they are not named.
    fn saves_anyway(&self, set: &Settings, rule: &Rule) -> (Vec<Anyway>, usize) {
        let mut l: Vec<Anyway> = vec![];
        let mut others = rule.but.clone();
        let (mut hidden, mut sure) = (0, true);
        let own = self.ludu().ok();
        let stays = self.saves_stays(set, rule);
        for r in self.rows.borrow().iter() {
            let g = game_of(r);
            let title = self.saves_title(set, &g);
            others.remove(&title);
            others.remove(&g.name);
            sure &= !r.hidden || self.saves_sure(set, &g);
            let from = self.saves_from(&g);
            let takes = rule.takes(&from, &g, &title, set);
            // (another copy of it stays: there is nothing to choose)
            if !rule.out.contains(&from) || takes && stays.contains(&title) {
                continue;
            }
            if r.hidden {
                hidden += 1;
                continue;
            }
            // (it may be left out by itself, too: then it is not backed up all the same)
            let alone = own
                .as_ref()
                .is_some_and(|c| lco_media::saves::left_by_name(c, &g, &title, set));
            l.push(Anyway {
                on: !takes && !alone,
                trusted: (own.as_ref()).is_some_and(|c| save_rule::trusts_cloud(c, &from)),
                name: g.name,
                title,
                from,
            });
        }
        l.sort_by_key(|x| (x.name.to_lowercase(), x.title.clone()));
        l.dedup_by(|a, b| a.title == b.title);
        // Ludusavi's own window knows games that are not in the library. While it is not known what it calls the hidden ones, this may be one
        // of them.
        let ignored = own.map(|c| c.ignored_games()).unwrap_or_default();
        l.extend(others.into_iter().filter(|_| sure).map(|t| Anyway {
            on: !ignored.contains(&t),
            trusted: false,
            title: t.clone(),
            name: t,
            from: String::new(),
        }));
        (l, hidden)
    }
    /// The titles of the games that are not left out with their platform. (One that is there from two is not while one of them stays.)
    fn saves_stays(&self, set: &Settings, rule: &Rule) -> BTreeSet<String> {
        let l = self.rows.borrow();
        let l = l.iter().map(game_of).filter_map(|g| {
            let title = self.saves_title(set, &g);
            (!rule.takes(&self.saves_from(&g), &g, &title, set)).then_some(title)
        });
        l.collect()
    }
    /// The titles that are left out with their platform, and that one.
    fn saves_out_with(&self, set: &Settings, rule: &Rule) -> BTreeMap<String, String> {
        let stays = self.saves_stays(set, rule);
        let l = self.rows.borrow();
        let l = l.iter().map(game_of).filter_map(|g| {
            let title = self.saves_title(set, &g);
            (!stays.contains(&title)).then(|| (title, self.saves_from(&g)))
        });
        l.collect()
    }
    /// What is left out as a whole is changed where it stands: in the console's settings, and with `there` in Ludusavi's too.
    fn saves_rule_change(
        self: &Rc<Live>,
        there: bool,
        f: impl FnOnce(&mut Settings, Option<&mut Ludu>),
    ) {
        let mut set = self.saves_settings();
        let done = match there {
            false => {
                f(&mut set, None);
                Ok(())
            }
            true => self.ludu_to_change().and_then(|mut c| {
                f(&mut set, Some(&mut c));
                c.write()
            }),
        };
        match done {
            Ok(()) => self.saves_change(|s| *s = set),
            Err(e) => {
                tracing::warn!("ludusavi: {e}");
                self.toast(&e);
            }
        }
    }
    fn ludu(&self) -> Result<Ludu, String> {
        let d = self.saves.ludu.borrow().clone();
        Ludu::read(&d.ok_or("Ludusavi's own settings are not at hand here.")?)
    }
    /// Its settings, to change them. Its own window keeps them in mind and writes them as a whole, over anything that was changed while
    /// it was open.
    fn ludu_to_change(&self) -> Result<Ludu, String> {
        match self.saves_window() {
            true => Err("Close Ludusavi first (also in the system tray), then change this.".into()),
            false => self.ludu(),
        }
    }
    fn ludu_change(self: &Rc<Live>, f: impl FnOnce(&mut Ludu)) {
        let r = self.ludu_to_change().and_then(|mut c| {
            f(&mut c);
            c.write()
        });
        if let Err(e) = r {
            tracing::warn!("ludusavi: {e}");
            self.toast(&e);
        }
    }
    /// Is Ludusavi's own window open? The one that was opened from here, or any other as far as it can be told.
    fn saves_window(&self) -> bool {
        let mut gui = self.saves.gui.borrow_mut();
        let own = gui.as_mut();
        own.is_some_and(|c| matches!(c.try_wait(), Ok(None))) || self.saves_listens()
    }
    /// Does it listen, wherever it was started? Such a one shows its window when it is started again.
    fn saves_listens(&self) -> bool {
        let d = self.saves.runtime.borrow();
        let c = self.saves_cfg().zip(d.as_ref());
        c.is_some_and(|(c, d)| lco_media::saves::window_open(&c.program, d))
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
    /// The save backups: their page among the tools, or where there is no Ludusavi, its entry among the extensions.
    pub(super) fn saves_open(self: &Rc<Live>) {
        match self.saves_there() {
            true => self.go("home", "", "saves"),
            false => self.parts_point_to(LUDUSAVI),
        }
    }
    pub(super) fn saves_none(&self) -> Vec<Value> {
        let help = "Ludusavi makes the backups, and it is not on this computer. It is an official extension: press A to see it.";
        vec![self.row(
            "saves-none",
            "button",
            "Ludusavi is not installed",
            &[("text", s("Extensions")), ("help", s(help))],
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
                match self.saves_counted() {
                    Ok(set) => {
                        let how = if set.zip { "zip files" } else { "folders" };
                        format!("{}, {} of each game, as {how}", PLACES[at].1, set.full)
                    }
                    Err(_) => PLACES[at].1.into(),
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
                        let out = self.saves_rule().out;
                        match out.len() {
                            0 => {}
                            n @ 3.. => t.push(format!("all from {n} platforms")),
                            _ => {
                                let l: Vec<String> = out.iter().map(|p| games_of(p)).collect();
                                t.push(l.join(", "));
                            }
                        }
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
    /// The games that can be left out, by what Ludusavi calls them: those of the library, then others it was told of; and how many hidden
    /// ones there are: they are not named.
    fn ludu_games(&self, c: &Ludu) -> (Vec<(String, String)>, usize) {
        let set = self.saves_settings();
        let (mut l, mut hidden): (Vec<(String, String)>, Vec<(String, String)>) = (vec![], vec![]);
        let mut sure = true;
        for r in self.rows.borrow().iter() {
            let g = game_of(r);
            let x = (self.saves_title(&set, &g), g.name.clone());
            match r.hidden {
                true => {
                    sure &= self.saves_sure(&set, &g);
                    hidden.push(x);
                }
                false => l.push(x),
            }
        }
        l.sort_by_key(|x| x.1.to_lowercase());
        l.dedup_by(|a, b| a.0.eq_ignore_ascii_case(&b.0));
        // (a game that is there twice and hidden once is not hidden)
        hidden.retain(|h| !l.iter().any(|x| x.0.eq_ignore_ascii_case(&h.0)));
        for g in c.ignored_games() {
            let same = |x: &String| x.eq_ignore_ascii_case(&g);
            let secret = hidden.iter().any(|h| same(&h.0) || same(&h.1));
            // (while it is not known what Ludusavi calls the hidden ones, this may be one of them)
            if sure && !secret && !l.iter().any(|x| same(&x.0)) {
                l.push((g.clone(), g));
            }
        }
        (l, hidden.len())
    }
    /// Is it known what Ludusavi calls this game?
    fn saves_sure(&self, set: &Settings, g: &Game) -> bool {
        set.titles.contains_key(&g.slug) || self.saves_told(&g.key).is_some()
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
    fn checks(&self, l: &[Check]) -> Value {
        rows(
            l.iter()
                .map(|x| {
                    self.made(
                        "choice",
                        &[
                            ("id", s(&x.id)),
                            ("label", s(&x.name)),
                            ("detail", s(&x.about)),
                            ("checked", b(x.on)),
                            ("enabled", b(!x.fixed)),
                        ],
                    )
                })
                .collect(),
        )
    }
    /// The section about whole platforms. (What is said of a line of its lists stays short: the open list covers the right half of it.)
    fn saves_platform_rows(&self, set: &Settings, rule: &Rule) -> Vec<Value> {
        let platforms = self.saves_platforms(rule);
        let own = platforms.iter().any(|x| x.0 == BY_HAND);
        let list: Vec<Check> = platforms
            .iter()
            .map(|(p, n)| Check {
                id: p.clone(),
                name: platform_name(p),
                about: match (p.as_str(), n) {
                    // (it may be one that is hidden: that is not told)
                    (_, 0) => "No game shown in your library is from there.".into(),
                    (BY_HAND, n) => {
                        format!("{}. Steam Cloud keeps nothing of these.", count(*n, "game"))
                    }
                    ("steam", n) if own => {
                        format!("{}, not counting those added by hand.", count(*n, "game"))
                    }
                    (p, n) if !save_rule::is_store(p) => {
                        let run = if *n == 1 { "runs" } else { "run" };
                        let (n, p) = (count(*n, "game"), platform_name(p));
                        format!("{n} that {run} with {p}, from no store.")
                    }
                    (_, n) => format!("{} in your library.", count(*n, "game")),
                },
                on: rule.out.contains(p),
                fixed: false,
            })
            .collect();
        let out: Vec<&str> = list.iter().filter(|x| x.on).map(|x| &*x.name).collect();
        let mut l = vec![
            self.row("saves-from", "section", "Stores and platforms", &[]),
            self.row(
                "saves-platforms",
                "multichoice",
                "Leave out all games from",
                &[
                    ("choices", self.checks(&list)),
                    (
                        "text",
                        s(&match out.len() {
                            0 => "None".to_string(),
                            n @ 4.. => format!("{n} platforms"),
                            _ => out.join(", "),
                        }),
                    ),
                    (
                        "help",
                        s("Games from what is checked are not backed up, not counted and not asked about. Where no store keeps their saves in a cloud, there is no copy of them at all then."),
                    ),
                ],
            ),
        ];
        let (games, hidden) = self.saves_anyway(set, rule);
        if !out.is_empty() && !games.is_empty() {
            let mut help =
                "These are left out with their platform. A checked game is backed up all the same."
                    .to_string();
            if games.iter().any(|x| x.trusted) {
                help += " What is left to a store's cloud, further down, is still left to it.";
            }
            help += &not_named(hidden);
            let list: Vec<Check> = games
                .into_iter()
                .map(|x| Check {
                    about: match (x.from.as_str(), x.on) {
                        ("", _) => "It is not in your library.".into(),
                        (_, true) if x.trusted => {
                            "It is backed up, unless its store keeps its saves.".into()
                        }
                        (_, true) => "It is backed up all the same.".into(),
                        (p, false) => format!("{} are left out.", games_of(p)),
                    },
                    id: x.title,
                    name: x.name,
                    on: x.on,
                    fixed: false,
                })
                .collect();
            l.push(self.row(
                "saves-anyway",
                "multichoice",
                "Back up all the same",
                &[
                    (
                        "text",
                        s(&match list.iter().filter(|x| x.on).count() {
                            0 => "None".to_string(),
                            n => count(n, "game"),
                        }),
                    ),
                    ("choices", self.checks(&list)),
                    ("help", s(&help)),
                ],
            ));
        }
        l
    }
    pub(super) fn saves_page(&self, p: &str) -> Vec<Value> {
        if !self.saves_there() {
            return self.saves_none();
        }
        if !self.saves_window() && !self.saves.titled.replace(true) {
            post(|h| h.saves_own_titles());
        }
        if p == "saves-games" && !self.saves.told_asked.get() {
            post(|h| h.saves_ask_names());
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
                    match (self.saves_ours(), set.place == "ludusavi") {
                        (true, true) => "Its own window, for what is not here: smart sync with your other computers (Other, Cloud), what each game saved, and its other settings.",
                        (true, false) => "Its own window, for what is not here: what each game saved, its other settings, and smart sync with your other computers (Other, Cloud). That takes only backups kept where Ludusavi keeps its own: Where and how many, Keep them in.",
                        (false, _) => "Its own window, for what is not here: what each game saved, its other settings and its own backups. Smart sync with your other computers is in the extension Save backups, which is Foyer's own Ludusavi.",
                    },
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
                let set = match self.saves_counted() {
                    Ok(set) => set,
                    Err(e) => {
                        let mut t = self.told.borrow_mut();
                        t.title = "As Ludusavi has it".into();
                        t.bad("Its settings", &e);
                        t.foot =
                            "How many are kept, and how, is in Ludusavi's own settings.".into();
                        return l;
                    }
                };
                if set.place == "ludusavi" {
                    let mut t = self.told.borrow_mut();
                    t.title = "Ludusavi's own".into();
                    t.fact("Folder", &self.saves_where(&set));
                    t.foot = "What you set here is in Ludusavi's own settings: its window goes by it too.".into();
                }
                l.push(section("saves-many", "How many are kept"));
                l.push(number(
                    "saves-full",
                    "Full backups of a game",
                    set.full.into(),
                    1,
                    most(set.full),
                    "How many are kept; the oldest goes first. Left and right change it.",
                ));
                l.push(number(
                    "saves-small",
                    "Quick ones between",
                    set.small.into(),
                    0,
                    most(set.small),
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
                let rule = self.saves_rule();
                l.extend(self.saves_platform_rows(set, &rule));
                l.push(section("saves-whole", "Single games"));
                let left = c.ignored_games();
                let k = left.len();
                // those that are left out with their platform stand here as what they are, and are changed above
                let with = self.saves_out_with(set, &rule);
                let (games, hidden) = self.ludu_games(c);
                let l2: Vec<Check> = games
                    .into_iter()
                    .map(|(t, name)| {
                        let on = left.iter().any(|x| x.eq_ignore_ascii_case(&t));
                        let with = with.get(&t).filter(|_| !on);
                        Check {
                            about: with.map_or(String::new(), |from| {
                                format!("{} are left out.", games_of(from))
                            }),
                            on: on || with.is_some(),
                            fixed: with.is_some(),
                            id: t,
                            name,
                        }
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
                            s(&match k {
                                0 => "None".to_string(),
                                k => count(k, "game"),
                            }),
                        ),
                        (
                            "help",
                            s(&format!(
                                "A checked game is backed up only when you ask.{}",
                                not_named(hidden)
                            )),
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
                            "A game from a store checked below is not backed up when that store has its saves in its cloud. One that has a backup here already goes on getting them.",
                        ),
                    ],
                    usize::from(on),
                    "Steam Cloud and the like already keep some saves.",
                ));
                if on {
                    let l2: Vec<Check> = CLOUDS
                        .iter()
                        .map(|x| Check {
                            id: x.0.into(),
                            name: x.1.into(),
                            on: stores.iter().any(|s| s == x.0),
                            ..Default::default()
                        })
                        .collect();
                    let k = l2.iter().filter(|x| x.on).count();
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
                        t.foot = match (self.saves_ours(), set.place == "ludusavi") {
                            (true, true) => "Ludusavi sets one up in its own window: Other, Cloud. Smart sync is there too: it keeps your backups the same on all your computers.",
                            (true, false) => "Ludusavi sets one up in its own window: Other, Cloud. Smart sync is there too: it keeps backups the same on all your computers. Both take only what is kept where Ludusavi keeps its own: Where and how many, Keep them in.",
                            (false, _) => "Ludusavi sets one up in its own window: Other, Cloud. The extension Save backups, which is Foyer's own Ludusavi, can also keep your backups the same on all your computers.",
                        }
                        .into();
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
                        usize::from(self.saves_in_cloud()),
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
            "saves-format" => self.saves_make(|x| x.zip = i == 1),
            "saves-compression" => {
                self.saves_make(|x| x.compression = COMPRESSIONS[i.min(3)].0.into())
            }
            "saves-cloud" => self.saves_change(|x| x.cloud = Some(i == 1)),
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
            "saves-platforms" => {
                let rule = self.saves_rule();
                let Some((p, _)) = self.saves_platforms(&rule).into_iter().nth(i) else {
                    return;
                };
                let there = self.saves.cfg.get().is_some_and(|c| c.ruled_there(&p));
                let on = !rule.out.contains(&p);
                self.saves_rule_change(there, |s, c| save_rule::leave_out(&p, on, s, c));
            }
            "saves-anyway" => {
                let (rule, set) = (self.saves_rule(), self.saves_settings());
                let Some(x) = self.saves_anyway(&set, &rule).0.into_iter().nth(i) else {
                    return;
                };
                let Ok(c) = self.ludu() else { return };
                let on = !x.on;
                // (it can stand under either of its names)
                let of = |l: &[String]| l.contains(&x.title) || l.contains(&x.name);
                let there = self.saves.cfg.get().is_some_and(|c| c.ruled_there(&x.from));
                // what is to be backed up is not left out by itself either
                let alone = on && of(&c.ignored_games());
                // Ludusavi's settings are needed where something in them is another thing then
                let open = on && there || of(&c.stores_out().1) || alone;
                self.saves_rule_change(open, |s, mut c| {
                    if let Some(c) = c.as_deref_mut().filter(|_| alone) {
                        let mut l = c.ignored_games();
                        l.retain(|t| *t != x.title && *t != x.name);
                        c.set_ignored_games(&l);
                    }
                    save_rule::except(there, &x.name, false, s, c.as_deref_mut());
                    save_rule::except(there, &x.title, on, s, c);
                });
                if on && x.title == x.name {
                    self.saves_ask_titles(&x.name, false);
                }
            }
            "saves-ignored" => {
                let Ok(c) = self.ludu() else { return };
                let Some((t, name)) = self.ludu_games(&c).0.get(i).cloned() else {
                    return;
                };
                let adds = !(c.ignored_games().iter()).any(|x| x.eq_ignore_ascii_case(&t));
                let with = self.saves_out_with(&self.saves_settings(), &self.saves_rule());
                if let Some(from) = with.get(&t).filter(|_| adds) {
                    let of = games_of(from);
                    self.refuse(&format!(
                        "{of} are left out as a whole. To keep one, check it under Back up all the same."
                    ));
                    return;
                }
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
        let r = self.ludu_to_change().and_then(|mut c| {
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
    /// How backups are made is changed where it counts (`saves_counted`).
    fn saves_make(self: &Rc<Live>, f: impl FnOnce(&mut Settings)) {
        if self.saves_settings().place != "ludusavi" {
            return self.saves_change(f);
        }
        match self.saves_counted() {
            Ok(mut set) => {
                f(&mut set);
                self.ludu_change(|c| c.set_making(&set.making()));
                self.backups_changed();
            }
            Err(e) => self.toast(&e),
        }
    }
    /// A switch of the page. False: it is none of them.
    pub(super) fn saves_flag(self: &Rc<Live>, id: &str, on: bool) -> bool {
        if id == "saves-zip" {
            self.saves_make(|x| x.zip = on);
            return true;
        }
        self.saves_change(|x| match id {
            "saves-on" => x.on = on,
            "saves-after" => x.after = on,
            "saves-cloud" => x.cloud = Some(on),
            _ => {}
        });
        true
    }
    pub(super) fn saves_place(self: &Rc<Live>, i: usize) {
        let before = self.saves_in_cloud();
        let was = self.saves_settings();
        if i == 1 && was.place != "ludusavi" && self.ludu().is_ok_and(|c| c.making().is_usual()) {
            // nobody said there how many are kept: as many as here
            let r = self.ludu_to_change().and_then(|mut c| {
                match c.keep_at_least(was.full, was.small) {
                    true => c.write(),
                    false => Ok(()),
                }
            });
            if let Err(e) = r {
                return self.toast(&e);
            }
        }
        self.saves_change(|x| x.place = PLACES[i.min(2)].0.into());
        // its cloud goes with its folder
        if let Ok(c) = self.ludu()
            && self.saves_in_cloud()
            && !before
        {
            self.toast(&format!("New backups go to {} too.", c.cloud().remote));
        }
        if i == 2 && self.saves_settings().folder.is_empty() {
            self.toast("Now choose the folder.");
        }
    }
    pub(super) fn saves_step(self: &Rc<Live>, id: &str, d: f64) {
        self.saves_make(|x| {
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
            *v = (f64::from(*v) + d).clamp(min, most(*v) as f64) as u32;
        });
        self.sound("list-click");
    }
    /// A button of the pages. False: it is none of them.
    pub(super) fn saves_press(self: &Rc<Live>, id: &str) -> bool {
        match id {
            "saves-none" => self.parts_point_to(LUDUSAVI),
            "saves-all" => self.saves_ask(self.saves_all()),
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
                let open = self.saves_window();
                if open && !self.saves_listens() {
                    self.toast("Ludusavi is already open.");
                    return true;
                }
                let mut gui = self.saves.gui.borrow_mut();
                let (exe, args) = gui_command(&c.program);
                let run = std::process::Command::new(exe)
                    .args(args)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn();
                match run {
                    Ok(mut child) => {
                        match open {
                            // it says so to the one that is open, and is gone
                            true => drop(std::thread::spawn(move || child.wait())),
                            false => *gui = Some(child),
                        }
                        drop(gui);
                        self.toast("Ludusavi is opening on your desktop.");
                    }
                    Err(e) => {
                        *gui = None;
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
