//! The settings page "Lutris": the launch options of every game, whether what is installed in Steam comes in by itself, and how Foyer's own
//! Lutris stands to the one of the system. `lco_core::steam_library` and `lco_core::library_sync` do the work; here are when they
//! look, what is asked before and what is said after. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::library_sync::{self as sync, Plan};
use lco_core::paths::LutrisPaths;
use lco_core::steam_library as steam;
use std::time::SystemTime;

/// The page, its rows and its questions.
pub(super) const PAGE: &str = "lutris";
const OPTIONS: &str = "launch-global";
const IMPORT: &str = "lutris-import";
const STEAM: &str = "steam-games";
const SYNC: &str = "lutris-sync";
const GONE: &str = "lutris-gone";
const WINDOW: &str = "lutris-open";
pub(super) const ASK_SYNC: &str = "lutris-sync";
pub(super) const ASK_GONE: &str = "lutris-gone";
pub(super) const ASK_IMPORT: &str = "lutris-import";

/// A look at the dates of a few files, so many seconds apart. The two looks and the one of the hidden games never want the library in
/// the same second.
const EVERY: u32 = 5;
const STEAM_AT: u32 = 3;
const SYNC_AT: u32 = 4;
/// Nothing is said while the console still opens (as [`super::updates`]).
const OPENED: u32 = 8;

type Dates = Vec<(PathBuf, SystemTime)>;
type Came = lco_core::Result<steam::Report>;
type Synced = lco_core::Result<Plan>;

#[derive(Default)]
pub(super) struct LutrisPage {
    ticks: Cell<u32>,
    /// what Steam's folders, and the two libraries, were like at the last look that went well
    steam_seen: RefCell<Option<Dates>>,
    sync_seen: RefCell<Option<Dates>>,
    /// how many games Steam had then
    in_steam: Cell<Option<usize>>,
    /// what the last look at the two libraries found
    plan: RefCell<Option<Plan>>,
    last: Cell<Option<SystemTime>>,
    /// said once that many games are gone
    told: Cell<bool>,
    /// what is said as soon as the console stands
    news: RefCell<Vec<String>>,
    /// the folders of a test: a test never sees the Steam and the Lutris of the PC it runs on
    #[cfg(test)]
    pub(super) world: RefCell<Option<World>>,
}

/// Where everything is.
#[derive(Clone)]
pub(super) struct World {
    pub(super) steam: Vec<PathBuf>,
    /// what was done for Steam's games
    pub(super) kept: PathBuf,
    /// the system's Lutris, when ours has a library of its own beside it
    pub(super) system: Option<LutrisPaths>,
}

/// The file that keeps what was done for Steam's games lies beside the library it is about.
#[cfg(not(test))]
fn kept_file() -> PathBuf {
    match lco_base::parts::own_lutris() {
        Some(own) => own.join("foyer-steam.json"),
        None => lco_core::lutris_helper::console_data_dir().join("steam-games.json"),
    }
}

fn world(_live: &Live) -> Option<World> {
    #[cfg(test)]
    return _live.lutris_page.world.borrow().clone();
    #[cfg(not(test))]
    Some(World {
        steam: lco_core::steam_names::home_roots(),
        kept: kept_file(),
        system: lco_base::parts::own_lutris().and_then(|_| {
            let home = PathBuf::from(std::env::var_os("HOME")?);
            sync::of_the_system(&home)
        }),
    })
}

/// When the files were written last.
fn dates(files: &[&Path]) -> Dates {
    (files.iter())
        .filter_map(|f| {
            let at = std::fs::metadata(f).ok()?.modified().ok()?;
            Some((f.to_path_buf(), at))
        })
        .collect()
}

/// What is asked before the two libraries are kept in step for the first time.
fn question(p: &Plan) -> String {
    let mut l = vec![];
    if p.both > 0 {
        let steam = match p.of_steam {
            0 => String::new(),
            n if n == p.both => ", all from Steam".into(),
            n => format!(", {n} of them from Steam"),
        };
        let (are, stay) = if p.both == 1 {
            ("is", "stays")
        } else {
            ("are", "stay")
        };
        l.push(format!(
            "{} {are} in both and {stay} once{steam}.",
            games_text(p.both)
        ));
    }
    if p.to_ours > 0 {
        let come = if p.to_ours == 1 { "comes" } else { "come" };
        l.push(format!("{} {come} to Foyer.", games_text(p.to_ours)));
    }
    if p.to_theirs > 0 {
        let go = if p.to_theirs == 1 { "goes" } else { "go" };
        l.push(format!(
            "{} {go} to the Lutris of your system.",
            games_text(p.to_theirs)
        ));
    }
    if l.is_empty() {
        l.push("Neither of them has a game yet.".into());
    }
    format!(
        "{}\n\nThe games stay where they are on the disk. Both libraries are copied first, so this can be undone.",
        l.join("\n")
    )
}

/// "3 games are" gone on a side.
fn gone_text(p: &Plan) -> (String, &'static str) {
    let (k, place) = match p.out_of_ours >= p.out_of_theirs {
        true => (p.out_of_ours, "the Lutris of your system"),
        false => (p.out_of_theirs, "Foyer's Lutris"),
    };
    (
        format!(
            "{} {} gone",
            games_text(k),
            if k == 1 { "is" } else { "are" }
        ),
        place,
    )
}

fn came(r: &steam::Report) -> Option<String> {
    let text = |k: usize, what: &str| format!("{} {what}", games_text(k));
    match (r.added, r.gone) {
        (0, 0) => None,
        (0, k) => Some(text(k, "no longer in Steam, so not here either.")),
        (k, _) => Some(text(k, "from Steam came into your library.")),
    }
}

fn moved(p: &Plan) -> Option<String> {
    let (k, out) = (p.to_ours, if p.held { 0 } else { p.out_of_ours });
    match (k, out) {
        (0, 0) => None,
        (0, k) => Some(format!(
            "{} went out with the Lutris of your system.",
            games_text(k)
        )),
        (k, _) => Some(format!(
            "{} came from the Lutris of your system.",
            games_text(k)
        )),
    }
}

impl Live {
    /// Once a second. Nothing is looked at while somebody plays.
    pub(super) fn lutris_tick(self: &Rc<Live>) {
        let p = &self.lutris_page;
        let t = p.ticks.get();
        p.ticks.set(t.saturating_add(1));
        if self.library_rests() {
            return;
        }
        if t >= OPENED {
            let l = p.news.take();
            l.iter().for_each(|t| self.toast(t));
        }
        match t % EVERY {
            STEAM_AT => self.steam_games_look(),
            SYNC_AT => self.lutris_sync_look(),
            _ => {}
        }
    }

    /// A trial run leaves the libraries alone. The one that tries just this says so (`LCO_E2E_LIBRARY=1`), and writes
    /// below the folder of its own that it names and nowhere else (`lco_core::policy`).
    fn library_rests(&self) -> bool {
        self.trial && std::env::var_os("LCO_E2E_LIBRARY").is_none()
    }

    fn library_free(&self) -> bool {
        self.writer.is_some()
            && !self.writing.get()
            && self.running.borrow().is_empty()
            && self.launching.borrow().is_none()
    }

    /// What is installed in Steam comes in, when something there is not as it was.
    pub(super) fn steam_games_look(self: &Rc<Live>) {
        if let Some((at, job)) = self.steam_games_due() {
            self.write(job, move |h, r| h.steam_games_looked(at, r));
        }
    }

    fn steam_games_due(&self) -> Option<(Dates, impl FnOnce(&Writer) -> Came + Send + 'static)> {
        if !self.shared.steam_games() || !self.library_free() {
            return None;
        }
        let w = world(self)?;
        let at = steam::stamp(&w.steam);
        if self.lutris_page.steam_seen.borrow().as_ref() == Some(&at) {
            return None;
        }
        let follow_hidden = self.shared.steam_hidden();
        let job = move |library: &Writer| {
            // (those that are hidden in Steam come in hidden, by the look at them)
            let hidden = follow_hidden
                .then(|| lco_core::steam_hidden::read(&w.steam))
                .flatten()
                .map(|l| l.apps)
                .unwrap_or_default();
            steam::follow(library, &w.steam, &w.kept, &hidden)
        };
        Some((at, job))
    }

    fn steam_games_looked(self: &Rc<Live>, at: Dates, r: Came) {
        let p = &self.lutris_page;
        let r = match r {
            Ok(r) => r,
            // (the next look tries it again)
            Err(e) => return tracing::warn!("the games of Steam: {e}"),
        };
        *p.steam_seen.borrow_mut() = Some(at);
        p.in_steam.set(r.found.then_some(r.installed));
        if let Some(t) = came(&r) {
            tracing::info!("the games of Steam: {} new, {} gone", r.added, r.gone);
            p.news.borrow_mut().push(t);
            self.reread();
        }
        self.lutris_page_put();
    }

    /// The two libraries are looked at when one of them was written.
    fn lutris_sync_look(self: &Rc<Live>) {
        if self.shared.lutris_sync() && self.library_free() {
            self.lutris_sync_now(false);
        }
    }

    fn lutris_sync_now(self: &Rc<Live>, all: bool) {
        if let Some((at, job)) = self.lutris_sync_due(all) {
            self.write(job, move |h, r| h.lutris_synced(at, all, r));
        }
    }

    /// `all`: what was held goes out too, for somebody said so.
    fn lutris_sync_due(
        &self,
        all: bool,
    ) -> Option<(Dates, impl FnOnce(&Writer) -> Synced + Send + 'static)> {
        let (ours, theirs) = self.both_libraries()?;
        let at = dates(&[&ours.pga_path, &theirs.pga_path]);
        if !all && self.lutris_page.sync_seen.borrow().as_ref() == Some(&at) {
            return None;
        }
        let job = move |w: &Writer| {
            let theirs = w.beside(theirs);
            let p = sync::look(w, &theirs)?;
            sync::carry_out(w, &theirs, &p, all)?;
            Ok(p)
        };
        Some((at, job))
    }

    fn both_libraries(&self) -> Option<(LutrisPaths, LutrisPaths)> {
        let ours = self.writer.as_ref()?.paths.clone();
        Some((ours, world(self)?.system?))
    }

    fn lutris_synced(self: &Rc<Live>, at: Dates, all: bool, r: Synced) {
        let page = &self.lutris_page;
        let mut p = match r {
            Ok(p) => p,
            Err(e) => {
                tracing::warn!("the system's Lutris: {e}");
                if all {
                    self.refuse("It could not be done. Foyer tries it again.");
                }
                return;
            }
        };
        // (what was written just now is looked at once more: then there is nothing to do)
        *page.sync_seen.borrow_mut() = Some(at);
        page.last.set(Some(SystemTime::now()));
        p.held &= !all;
        if p.changes() {
            tracing::info!(
                "the system's Lutris: {} came, {} went there, {} and {} gone{}",
                p.to_ours,
                p.to_theirs,
                p.out_of_ours,
                p.out_of_theirs,
                if p.held { ", held" } else { "" }
            );
        }
        if let Some(t) = moved(&p) {
            page.news.borrow_mut().push(t);
        }
        if !p.held {
            page.told.set(false);
        } else if !page.told.replace(true) {
            let (what, place) = gone_text(&p);
            let t = format!("{what} in {place}. Nothing was changed: see Settings, under Lutris.");
            page.news.borrow_mut().push(t);
        }
        if p.to_ours > 0 || (!p.held && p.out_of_ours > 0) {
            self.reread();
        }
        *page.plan.borrow_mut() = Some(p);
        self.lutris_page_put();
    }

    /// The page is made anew when it is the one that shows.
    fn lutris_page_put(&self) {
        if self.on_form(PAGE) {
            self.show_form();
        }
    }

    /// The rows of the page.
    pub(super) fn lutris_page(&self) -> Vec<Value> {
        let p = &self.lutris_page;
        let system = world(self).and_then(|w| w.system);
        let on = self.shared.lutris_sync();
        let plan = p.plan.borrow();
        let plan = plan.as_ref().filter(|_| on && system.is_some());
        {
            let mut t = self.told.borrow_mut();
            t.title = "Games".into();
            let here = self.rows.borrow().len();
            t.fact("In your library", &here.to_string());
            if let Some(k) = p.in_steam.get().filter(|_| self.shared.steam_games()) {
                t.fact("Installed in Steam", &k.to_string());
            }
            if let Some(p) = plan {
                let both = p.both + p.to_ours + p.to_theirs;
                t.fact("Also in the system's Lutris", &both.to_string());
            }
            if let Some(at) = p.last.get().filter(|_| plan.is_some()) {
                t.fact(
                    "Last sync",
                    &lco_core::captures::when_text(at, SystemTime::now()),
                );
            }
        }
        let there = self.launch_there(launch::GLOBAL);
        let mut l = vec![self.row(
            OPTIONS,
            "button",
            "Global launch options",
            &[
                ("text", s("Open")),
                ("enabled", b(there)),
                (
                    "help",
                    s(if there {
                        "Wine, display, environment and more, for every game. What a game has of its own goes over them."
                    } else {
                        "Lutris' helper is not set up."
                    }),
                ),
            ],
        )];
        if let Some(from) = &system {
            let some = !sync::global_options(from).is_empty();
            l.push(self.row(
                IMPORT,
                "button",
                "Import global launch options",
                &[
                    ("text", s(if some { "From system Lutris" } else { "None there" })),
                    ("enabled", b(some)),
                    (
                        "help",
                        s("Takes over the global launch options of the Lutris of your system, once. What you change later, here or there, \
                           stays on its side."),
                    ),
                ],
            ));
        }
        l.push(self.row(
            STEAM,
            "toggle",
            "Find Steam games by itself",
            &[
                ("flag", b(self.shared.steam_games())),
                (
                    "help",
                    s("What you install in Steam is in your library by itself, and leaves it when you take it off in Steam."),
                ),
            ],
        ));
        if system.is_some() {
            l.push(self.row(
                SYNC,
                "toggle",
                "Sync with system Lutris",
                &[
                    ("flag", b(on)),
                    (
                        "help",
                        s("Foyer and the Lutris of your system keep the same games, each of them once. Launch options stay apart."),
                    ),
                ],
            ));
        }
        if let Some(p) = plan.filter(|p| p.held) {
            let (what, place) = gone_text(p);
            l.push(self.row(
                GONE,
                "button",
                &format!("{what} there"),
                &[
                    ("text", s("Decide")),
                    (
                        "help",
                        s(&format!(
                            "So many at once are missing in {place} that nothing was changed yet."
                        )),
                    ),
                ],
            ));
        }
        l.push(self.row(
            WINDOW,
            "button",
            "Open Lutris",
            &[
                ("text", s("On the desktop")),
                (
                    "help",
                    s("Foyer's own Lutris with its window, to add a game, install one or set up a runner."),
                ),
            ],
        ));
        l
    }

    /// A row of the page was pressed.
    pub(super) fn lutris_press(self: &Rc<Live>, id: &str) -> bool {
        match id {
            OPTIONS => {
                // B comes back to this row
                self.under_row_left(PAGE, id);
                self.launch_open_global_direct();
            }
            IMPORT => {
                self.sound("open");
                self.updates_dialog(
                    ASK_IMPORT,
                    "Import global launch options?",
                    "The global launch options of Foyer are replaced with those of your system's Lutris: Wine, display, environment. \
                     Yours are kept as a copy.\n\nThis happens once. What you change later stays on its side.",
                    &["Import", "Cancel"],
                );
            }
            GONE => {
                let p = self.lutris_page.plan.borrow().clone().unwrap_or_default();
                let (what, place) = gone_text(&p);
                let (out, back) = match p.out_of_ours >= p.out_of_theirs {
                    true => ("Remove here too", "Put them back there"),
                    false => ("Remove there too", "Put them back here"),
                };
                self.sound("open");
                self.updates_dialog(
                    ASK_GONE,
                    &format!("{what} in {place}"),
                    "They can go out of the other library too, or come back from it. The games themselves stay on the disk either way.",
                    &[out, back, "Not now"],
                );
            }
            WINDOW => self.lutris_window(),
            _ => return false,
        }
        true
    }

    fn lutris_window(self: &Rc<Live>) {
        self.accept();
        if self.trial {
            return;
        }
        let r = match &*self.launcher.borrow() {
            Ok(l) => l.open_window(|code| {
                if code.is_some_and(|c| c != 0) {
                    post(|h| h.refuse("Lutris did not open."));
                }
            }),
            Err(e) => Err(lco_core::Error::Launch(e.clone())),
        };
        match r {
            Ok(_) => self.toast("Lutris opens on your desktop."),
            Err(e) => {
                tracing::warn!("the window of Lutris: {e}");
                self.refuse("Lutris did not open.");
            }
        }
    }

    /// A switch of the page was turned.
    pub(super) fn lutris_flag(self: &Rc<Live>, id: &str, on: bool) -> bool {
        match id {
            STEAM => {
                if !self.shared.set_steam_games(on) {
                    self.toast("It could not be saved.");
                }
                *self.lutris_page.steam_seen.borrow_mut() = None;
                if !self.library_rests() {
                    self.steam_games_look();
                }
            }
            SYNC if on => self.lutris_sync_ask(),
            SYNC => {
                if !self.shared.set_lutris_sync(false) {
                    self.toast("It could not be saved.");
                    return true;
                }
                // turned on again later it begins anew: what was taken out meanwhile stays out of that library only
                if let Some(w) = &self.writer {
                    sync::forget(w);
                }
                self.lutris_page.plan.take();
                self.lutris_page.sync_seen.take();
            }
            _ => return false,
        }
        true
    }

    /// What would happen is looked up first and said; the switch is on when that was answered with yes.
    fn lutris_sync_ask(self: &Rc<Live>) {
        if self.library_rests() {
            self.shared.set_lutris_sync(true);
            return;
        }
        let Some((_, theirs)) = self.both_libraries() else {
            return;
        };
        self.write(
            move |w| sync::look(w, &w.beside(theirs)),
            |h, r| match r {
                Ok(p) if !p.changes() && p.both > 0 => h.lutris_sync_on(),
                Ok(p) if h.on_form(PAGE) => {
                    h.sound("open");
                    h.updates_dialog(
                        ASK_SYNC,
                        "Sync with system Lutris?",
                        &question(&p),
                        &["Sync", "Not now"],
                    );
                }
                Ok(_) => {}
                Err(e) => {
                    tracing::warn!("the system's Lutris: {e}");
                    h.refuse("The library of your system's Lutris could not be read.");
                }
            },
        );
    }

    fn lutris_sync_on(self: &Rc<Live>) {
        if !self.shared.set_lutris_sync(true) {
            self.toast("It could not be saved.");
            return;
        }
        self.lutris_page.sync_seen.take();
        self.lutris_sync_now(false);
        self.lutris_page_put();
    }

    /// One of the page's questions was answered.
    pub(super) fn lutris_answered(self: &Rc<Live>, id: &str, i: i64) {
        match (id, i) {
            (ASK_SYNC, CONFIRM_YES) => self.lutris_sync_on(),
            (ASK_SYNC, _) => self.lutris_page_put(),
            (ASK_GONE, 0) => self.lutris_sync_now(true),
            (ASK_GONE, 1) => {
                if let Some(w) = &self.writer {
                    sync::forget(w);
                }
                self.lutris_page.sync_seen.take();
                self.lutris_sync_now(false);
            }
            (ASK_IMPORT, CONFIRM_YES) => self.lutris_import(),
            _ => {}
        }
    }

    fn lutris_import(self: &Rc<Live>) {
        let Some((_, from)) = self.both_libraries() else {
            return;
        };
        self.write(
            move |w| sync::import_global(w, &from, &w.backups),
            |h, r| match r {
                Ok(kept) => {
                    tracing::info!("launch options: taken over, ours are in {}", kept.display());
                    h.launch_global_changed();
                    h.toast("Foyer has the global launch options of your system's Lutris now.");
                }
                Err(e) => {
                    tracing::warn!("launch options: {e}");
                    h.refuse("The launch options could not be taken over.");
                }
            },
        );
    }
}

#[cfg(test)]
#[path = "lutris_page_tests.rs"]
mod tests;
