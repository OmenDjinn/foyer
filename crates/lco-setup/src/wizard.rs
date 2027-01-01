//! The wizard itself: which page is shown, what is on it, and what a press does.
//!
//! SPDX-License-Identifier: GPL-3.0-only

mod run;
mod summary;
mod view;

use crate::facts::{Facts, KEPT};
use crate::host::Host;
use crate::model::*;
use crate::pages::{self, Ctx, Page};
use crate::settings::{self, Notes, Paths, Set};
use lco_core::config::Config;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub struct Wizard {
    host: Arc<dyn Host>,
    page: PageId,
    facts: Option<Facts>,
    config: Config,
    notes: Notes,
    /// Switches and picks the user moved and that are not written yet.
    drafts: BTreeMap<String, usize>,
    open: Option<String>,
    /// A controller test runs: `true` is the Home button's.
    listening: Option<bool>,
    heard: String,
    heard_from: BTreeSet<String>,
    /// Pages left with Continue.
    passed: BTreeSet<PageId>,
    run: run::Run,
    /// Said once that Foyer has to be closed first.
    warned: bool,
    /// Pages whose choices could not be written yet, and why; their drafts are kept.
    unsaved: BTreeMap<PageId, String>,
    /// sudo turned a command away: page 1 then says how to fix it, whatever the groups say.
    sudo_refused: bool,
    /// Lutris, Steam or a web page was opened from here: what was done there is looked for on coming back.
    went_out: bool,
    /// Pages that have been shown.
    /// The screen picked, by name: its place in the list can move between two looks.
    picked_screen: Option<String>,
    igdb_id: Option<Secret>,
    igdb_secret: Option<Secret>,
    /// Shows "Welcome back": until the page is left or something is installed.
    welcome: bool,
}

const FOYER_OPEN: &str = "Foyer is running and would undo this. Close Foyer, then press Continue. Press Continue with Foyer still open to go on without saving.";

impl Wizard {
    /// Reads what the wizard noted earlier (what was skipped). The first [`Effect::Look`] is the window's own.
    pub fn new(host: Arc<dyn Host>) -> Wizard {
        let notes = Notes::load(host.as_ref());
        Wizard {
            host,
            page: PageId::YourPc,
            facts: None,
            config: Config::default(),
            notes,
            drafts: BTreeMap::new(),
            open: None,
            listening: None,
            heard: String::new(),
            heard_from: BTreeSet::new(),
            passed: BTreeSet::new(),
            run: run::Run::default(),
            warned: false,
            unsaved: BTreeMap::new(),
            sudo_refused: false,
            went_out: false,
            picked_screen: None,
            igdb_id: None,
            igdb_secret: None,
            welcome: false,
        }
    }

    /// Nobody asked for this window: the AppImage opened it on its own. From here until setup is done it is noted as
    /// unfinished, so the next start opens it again; if it was noted already, this is that next start, on the page where
    /// the user stopped.
    pub fn opened_by_itself(&mut self) {
        let paths = Paths::of(self.host.as_ref());
        if self.host.exists(&paths.done()) {
            return;
        }
        let mark = paths.unfinished();
        if !self.host.exists(&mark) {
            // unwritable: the next start is Foyer, as it was before there was a mark
            let page = PageId::YourPc.key().as_bytes();
            let _ = self.host.write(&mark, page, 0o644);
            return;
        }
        // a mark that cannot be read, or says something odd, starts on page 1
        self.page = self
            .host
            .read(&mark)
            .and_then(|t| PageId::noted(t.trim()))
            .unwrap_or(PageId::YourPc);
        self.welcome = true;
    }

    /// Keeps the page in the mark, where there is one.
    fn remember_page(&self) {
        let mark = Paths::of(self.host.as_ref()).unfinished();
        if self.host.exists(&mark) {
            let _ = self.host.write(&mark, self.page.key().as_bytes(), 0o644);
        }
    }

    /// What the PC looks like now. Until the first one every page says "Looking at your PC".
    pub fn facts(&mut self, facts: Facts) -> Vec<Effect> {
        self.config = facts
            .config_text
            .as_deref()
            .and_then(|t| Config::parse(t, "config.toml").ok())
            .unwrap_or_default();
        if !facts.foyer_running {
            self.warned = false;
        }
        let first = self.facts.is_none();
        self.facts = Some(facts);
        if let Some(name) = &self.picked_screen {
            let at = self
                .built(PageId::Behave)
                .and_then(|p| screen_list(&p).iter().position(|o| o.0 == *name));
            match at {
                Some(at) => self.drafts.insert("screen".into(), at),
                None => {
                    // unplugged since: the list shows what is saved, so that is what stays
                    self.picked_screen = None;
                    self.drafts.remove("screen")
                }
            };
        }
        let mut out = Vec::new();
        if first && let Some(f) = &self.facts {
            out.push(Effect::Say(summary::of(f, &self.notes, self.host.now())));
        }
        out.extend(self.looked());
        if self.page == PageId::Finish {
            out.extend(self.note_done(false));
        }
        out
    }

    fn ctx<'a>(&'a self, facts: &'a Facts) -> Ctx<'a> {
        Ctx {
            facts,
            notes: &self.notes,
            config: &self.config,
            drafts: &self.drafts,
            pad_running: self.listening,
            pad_heard: &self.heard,
            unsaved: &self.unsaved,
            sudo_refused: self.sudo_refused,
            now: self.host.now(),
        }
    }

    fn built(&self, id: PageId) -> Option<Page> {
        let facts = self.facts.as_ref()?;
        Some(pages::page(&self.ctx(facts), id))
    }

    /// Is Foyer running right now? Asked at the moment of writing, not at the last look.
    pub fn foyer_runs(&self) -> bool {
        let data = Paths::of(self.host.as_ref()).data;
        self.host.locked(&data.join("lutris-console/app.lock"))
    }

    /// Writes what was changed on the page being left. `Err`: the page is not to be left yet.
    fn commit(&mut self, from: PageId) -> Result<Vec<Effect>, Vec<Effect>> {
        // what Foyer wrote while it ran is what the choices are compared with
        if self.unsaved.contains_key(&from) {
            self.reread();
        }
        let Some(facts) = &self.facts else {
            return Ok(Vec::new());
        };
        let c = &self.config;
        let draft = |id: &str| self.drafts.get(id).copied();
        let mut config: Vec<Set> = Vec::new();
        let flag = |out: &mut Vec<Set>, id: &str, key: &'static str, set: bool| {
            if let Some(v) = draft(id)
                && (v != 0) != set
            {
                out.push(Set::Bool(key, v != 0));
            }
        };
        let mut nxe: Vec<Set> = Vec::new();
        let mut login = None;
        let ids = choices(from);
        match from {
            PageId::Overlay => {
                // the cards count the other way round: the first one is on
                if let Some(v) = draft("overlay")
                    && (v == 0) != c.in_game_overlay
                {
                    config.push(Set::Bool("in_game_overlay", v == 0));
                }
            }
            PageId::Steam => {
                flag(&mut config, "reclaim", "steam_reclaim", c.steam_reclaim);
            }
            PageId::Recording => {
                // a skipped page promises that nothing is switched on
                if !self.notes.skips(from) {
                    flag(&mut config, "record", "share_recording", c.share_recording);
                }
            }
            PageId::Behave => {
                if let Some(name) = &self.picked_screen
                    && *name != c.output
                {
                    config.push(Set::Text("output", name.clone()));
                }
                if let Some(v) = draft("away") {
                    let v = pages::away_value(v);
                    if v != c.game_while_away {
                        config.push(Set::Text("game_while_away", v.into()));
                    }
                }
                flag(&mut config, "focus", "take_focus", c.take_focus);
                flag(&mut config, "online", "online_details", c.online_details);
                if let Some(v) = draft("music") {
                    let on = v != 0;
                    if on != pages::theme_music(facts.nxe_text.as_deref()) {
                        if on {
                            nxe.push(Set::Bool("game-themes", true));
                        }
                        nxe.push(Set::Bool("game-themes-online", on));
                    }
                }
                login = draft("login")
                    .map(|v| v != 0)
                    .filter(|v| *v != facts.autostart);
            }
            _ => {}
        }
        let holds = !config.is_empty() || !nxe.is_empty();
        let running = holds && self.foyer_runs();
        if holds && let Some(f) = &mut self.facts {
            f.foyer_running = running;
        }
        if running {
            // Foyer does not touch the login entry, so that one can be written at once
            config.clear();
            nxe.clear();
        } else if holds {
            self.warned = false;
        }
        let host = self.host.as_ref();
        // each file on its own: one that cannot be written does not hold up the others
        let mut done = Ok(());
        if !config.is_empty() {
            done = settings::write_config(host, &config);
        }
        if !nxe.is_empty() {
            done = done.and(settings::write_nxe(host, &nxe));
        }
        if let Some(on) = login {
            done = done.and(settings::write_autostart(host, on));
        }
        if let Err(why) = done {
            // said once: the foot and the Finish page go on saying it
            let said = self.unsaved.values().any(|w| *w == why);
            self.unsaved.insert(from, why.clone());
            self.reread();
            let toast = (!said).then_some(Effect::Toast(why));
            return Ok(toast.into_iter().collect());
        }
        let changed = !config.is_empty() || !nxe.is_empty() || login.is_some();
        if running {
            self.unsaved.insert(from, FOYER_RUNS.into());
            self.drafts.remove("login");
        } else {
            self.unsaved.remove(&from);
            for id in ids {
                self.drafts.remove(*id);
            }
            if from == PageId::Behave {
                self.picked_screen = None;
            }
        }
        if changed {
            self.reread();
        }
        if running && !self.warned {
            self.warned = true;
            return Err(vec![Effect::Toast(FOYER_OPEN.into())]);
        }
        Ok(Vec::new())
    }

    fn leave_out(&mut self) -> Vec<Effect> {
        for page in std::mem::take(&mut self.unsaved).into_keys() {
            for id in choices(page) {
                self.drafts.remove(*id);
            }
            if page == PageId::Behave {
                self.picked_screen = None;
            }
        }
        Vec::new()
    }

    /// Writes the choices that are still waiting, as far as that works now.
    fn flush(&mut self) -> Vec<Effect> {
        let mut out = Vec::new();
        for page in self.unsaved.keys().copied().collect::<Vec<_>>() {
            match self.commit(page) {
                Ok(o) | Err(o) => out.extend(o),
            }
        }
        out
    }

    /// Notes that setup is done, so the window does not open by itself again: when "Open Foyer" is pressed
    /// (`opening`), or on the last page with nothing required missing.
    fn note_done(&mut self, opening: bool) -> Vec<Effect> {
        let Some(facts) = &self.facts else {
            return Vec::new();
        };
        if !opening && !pages::nothing_required_missing(&self.ctx(facts)) {
            return Vec::new();
        }
        let paths = Paths::of(self.host.as_ref());
        let done = paths.done();
        if !self.host.exists(&done)
            && let Err(e) = self.host.write(&done, b"", 0o644)
        {
            return vec![Effect::Toast(format!(
                "Could not note that setup is done: {e}"
            ))];
        }
        // left behind it does no harm: the start file also looks for setup-done
        let _ = self.host.remove(&paths.unfinished());
        Vec::new()
    }

    /// Takes in what was just written, without a whole new look.
    fn reread(&mut self) {
        let paths = Paths::of(self.host.as_ref());
        if let Some(f) = &mut self.facts {
            f.config_text = self.host.read(&paths.config_toml());
            f.nxe_text = self.host.read(&paths.nxe_toml());
            f.autostart = self.host.exists(&paths.autostart());
            self.config = f
                .config_text
                .as_deref()
                .and_then(|t| Config::parse(t, "config.toml").ok())
                .unwrap_or_default();
        }
        let _ = self.notes.save(self.host.as_ref());
    }

    fn go(&mut self, to: PageId) -> Vec<Effect> {
        let mut out = Vec::new();
        if self.listening.take().is_some() {
            out.push(Effect::Listen(false));
        }
        self.heard.clear();
        self.welcome &= to == self.page;
        self.page = to;
        self.remember_page();
        self.open = None;
        self.run.forget_result();
        if to == PageId::Finish {
            out.extend(self.flush());
            out.extend(self.note_done(false));
        }
        out
    }

    /// Leaves by Back or the page list.
    fn leave(&mut self, to: PageId) -> Vec<Effect> {
        if to == self.page {
            return self.go(to);
        }
        match self.commit(self.page) {
            Ok(mut out) => {
                out.extend(self.go(to));
                out
            }
            Err(stay) => stay,
        }
    }

    fn step_by(&self, by: isize) -> PageId {
        let at = self.page.number() as isize - 1 + by;
        PAGES[at.clamp(0, PAGES.len() as isize - 1) as usize]
    }

    fn skip(&mut self, skip: bool) -> Vec<Effect> {
        if skip {
            if self.run.on(self.page) || self.built(self.page).is_none_or(|p| p.skip_text.is_none())
            {
                return Vec::new();
            }
        }
        self.notes.skip(self.page, skip);
        if let Err(e) = self.notes.save(self.host.as_ref()) {
            return vec![Effect::Toast(format!("Could not remember this: {e}"))];
        }
        if skip && self.page == PageId::Recording {
            // "Foyer will not record anything"
            self.drafts.remove("record");
        }
        Vec::new()
    }

    fn typed(&mut self, id: &str, text: Secret) -> Vec<Effect> {
        const BAD: &str = "That does not look like a key. Copy it again and paste it.";
        let text = Secret(text.0.trim().to_owned());
        if !settings::is_key(&text.0) {
            return vec![Effect::Toast(BAD.into())];
        }
        let host = self.host.as_ref();
        let done = match id {
            "sgdb" => settings::write_steamgrid(host, &text.0).map(|()| {
                if let Some(f) = &mut self.facts {
                    f.steamgrid_key = true;
                }
                "Key saved."
            }),
            "igdb.id" | "igdb.secret" => {
                if id == "igdb.id" {
                    self.igdb_id = Some(text);
                } else {
                    self.igdb_secret = Some(text);
                }
                match (&self.igdb_id, &self.igdb_secret) {
                    (Some(a), Some(b)) => settings::write_igdb(host, &a.0, &b.0).map(|()| {
                        if let Some(f) = &mut self.facts {
                            f.igdb_key = true;
                        }
                        self.igdb_id = None;
                        self.igdb_secret = None;
                        "Keys saved."
                    }),
                    _ => Ok("Now paste the other one."),
                }
            }
            _ => return Vec::new(),
        };
        vec![Effect::Toast(done.map_or_else(|e| e, str::to_owned))]
    }

    fn open_foyer(&mut self) -> Vec<Effect> {
        if self.run.job.is_some() {
            return vec![Effect::Toast(
                "Something is still being installed. Open Foyer when it has ended.".into(),
            )];
        }
        let mut out = match self.commit(self.page) {
            Ok(out) => out,
            Err(stay) => return stay,
        };
        out.extend(self.flush());
        if !self.unsaved.is_empty() {
            let why = waiting(&self.unsaved);
            // one toast, not the same words twice
            out.retain(|e| !matches!(e, Effect::Toast(_)));
            out.push(Effect::Toast(format!("Not saved yet. {why}")));
            return out;
        }
        // the copy that was kept, when there is one: that is what the menu starts, so an update belongs there
        let kept = self.facts.as_ref().filter(|f| f.kept);
        let program = match (kept.map(|f| f.home.join(KEPT))).or(self.host.appimage()) {
            Some(a) => match a.to_str() {
                Some(a) => vec![a.to_owned(), "--foyer".into()],
                None => return vec![Effect::Toast("Start Foyer from its file.".into())],
            },
            None => vec!["lutris-console".into()],
        };
        out.extend(self.note_done(true));
        out.push(Effect::Start(program));
        out.push(Effect::Quit);
        out
    }

    fn restart(&self) -> Vec<Effect> {
        let Some(f) = &self.facts else {
            return Vec::new();
        };
        let words: &[&str] = if f.system.kde {
            &[
                "busctl",
                "--user",
                "call",
                "org.kde.LogoutPrompt",
                "/LogoutPrompt",
                "org.kde.LogoutPrompt",
                "promptReboot",
            ]
        } else if f.system.gnome {
            &["gnome-session-quit", "--reboot"]
        } else {
            return vec![Effect::Toast("Restart your PC from its menu.".into())];
        };
        vec![Effect::Start(
            words.iter().map(|w| (*w).to_owned()).collect(),
        )]
    }

    pub fn act(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Go(to) => self.leave(to),
            Action::Back => self.leave(self.step_by(-1)),
            Action::Next => match self.commit(self.page) {
                Ok(mut out) => {
                    self.passed.insert(self.page);
                    out.extend(self.go(self.step_by(1)));
                    out
                }
                Err(stay) => stay,
            },
            Action::Skip => self.skip(true),
            Action::Unskip => self.skip(false),
            // what was true when the user left may not be any more
            Action::Run(id) => {
                self.welcome = false;
                self.run_row(&id)
            }
            Action::RunAll => {
                self.welcome = false;
                self.run_all()
            }
            Action::Stop => self.stop(),
            Action::Copy(id) => self.copy_command(&id),
            Action::LeaveOut => self.leave_out(),
            Action::Check => {
                // only the next command can tell whether sudo still says no
                self.sudo_refused = false;
                vec![Effect::Look]
            }
            Action::OpenUrl(url) => {
                self.went_out();
                vec![Effect::OpenUrl(url)]
            }
            Action::Start(id) => {
                // ours lies where no name finds it
                let ours = (self.facts.as_ref())
                    .filter(|f| f.parts.fetched(lco_parts::parts::LUTRIS).is_some())
                    .and_then(|f| f.lutris.program.as_ref()?.to_str());
                let program = match id.starts_with("lutris.") {
                    true => ours.unwrap_or("lutris"),
                    false => "steam",
                };
                let program = program.to_owned();
                self.went_out();
                vec![Effect::Start(vec![program])]
            }
            Action::Switch(id, on) => {
                self.drafts.insert(id, usize::from(on));
                Vec::new()
            }
            Action::Pick(id, picked) => {
                if id == "screen" {
                    self.picked_screen = self
                        .built(PageId::Behave)
                        .and_then(|p| screen_list(&p).get(picked).map(|o| o.0.clone()));
                }
                self.drafts.insert(id, picked);
                Vec::new()
            }
            Action::Typed(id, text) => self.typed(&id, text),
            Action::Fold(id) => {
                self.open = (self.open.as_deref() != Some(id.as_str())).then_some(id);
                Vec::new()
            }
            Action::PadTest { home, on } => {
                self.listening = on.then_some(home);
                self.heard.clear();
                self.heard_from.clear();
                vec![Effect::Listen(on)]
            }
            Action::FocusTerminal => vec![Effect::FocusTerminal],
            Action::OpenFoyer => self.open_foyer(),
            Action::Restart => self.restart(),
        }
    }

    /// Something was opened outside the window.
    pub fn went_out(&mut self) {
        self.went_out = true;
    }

    /// The window is in front again.
    pub fn returned(&mut self) -> Vec<Effect> {
        if std::mem::take(&mut self.went_out) {
            vec![Effect::Look]
        } else {
            Vec::new()
        }
    }

    /// A button of a controller was pressed: the controller's name, and whether it was Home.
    pub fn pad(&mut self, name: &str, home: bool) {
        match self.listening {
            Some(true) if home => self.heard = format!("Home seen on {name}."),
            Some(false) => {
                self.heard_from.insert(name.to_owned());
                let all: Vec<&str> = self.heard_from.iter().map(String::as_str).collect();
                self.heard = format!("Heard: {}.", all.join(", "));
            }
            _ => {}
        }
    }
}

const FOYER_RUNS: &str = "Foyer is running. Close it before you press Open Foyer.";

/// The switches and lists of a page that are written when it is left.
fn choices(page: PageId) -> &'static [&'static str] {
    match page {
        PageId::Overlay => &["overlay"],
        PageId::Steam => &["reclaim"],
        PageId::Recording => &["record"],
        PageId::Behave => &["screen", "away", "focus", "online", "music", "login"],
        _ => &[],
    }
}

/// Why choices are not saved, each reason once.
pub(crate) fn waiting(unsaved: &BTreeMap<PageId, String>) -> String {
    let mut reasons: Vec<&str> = Vec::new();
    for why in unsaved.values() {
        if !reasons.contains(&why.as_str()) {
            reasons.push(why);
        }
    }
    reasons.join(" ")
}

/// GNOME's Large Text, which GTK does not hear of here: the wizard reads no settings of the desktop's own.
pub fn gnome_text_scale(host: &dyn Host) -> Option<f64> {
    let desktop = host.env("XDG_CURRENT_DESKTOP")?;
    if !desktop.split(':').any(|d| d.eq_ignore_ascii_case("GNOME")) {
        return None;
    }
    let words = ["get", "org.gnome.desktop.interface", "text-scaling-factor"];
    let (code, out) = host.run("gsettings", &words, std::time::Duration::from_secs(3))?;
    let scale: f64 = out.trim().parse().ok()?;
    (code == 0 && scale.is_finite()).then(|| scale.clamp(0.8, 2.5))
}

/// The screens offered: the value of each and its words.
fn screen_list(page: &Page) -> &[(String, String, String)] {
    page.blocks
        .iter()
        .flat_map(|(_, items)| items)
        .find_map(|e| match e {
            pages::Entry::Item(Item::Pick(p)) if p.id == "screen" => Some(p.options.as_slice()),
            _ => None,
        })
        .unwrap_or_default()
}
