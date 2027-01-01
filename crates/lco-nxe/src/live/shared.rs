//! Settings that are the console's, the same for every theme: may things be looked up online, are
//! there trailers, is the Welcome channel shown. NXE shows and changes them. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::config::Config;
use std::path::Path;

/// In settings.toml once what NXE had itself has been handed over.
const MARK: &str = "online-shared";
pub(super) const ONLINE: &str = "online-info";
pub(super) const TRAILER: &str = "trailer";
pub(super) const XBOX: &str = "xbox-trailers";
pub(super) const WELCOME: &str = "welcome";

pub(super) struct Shared {
    path: PathBuf,
    write: bool,
    pub online: Cell<bool>,
    pub trailers: Cell<bool>,
    /// trailers may come from the Xbox store (`config.toml` `xbox_trailers`)
    pub xbox: Cell<bool>,
    /// the Welcome channel is shown (`config.toml` `welcome`)
    pub welcome: Cell<bool>,
    /// the overlay button, as `config.toml` writes it
    overlay: RefCell<String>,
    /// the overlay over games is wanted (`config.toml` `in_game_overlay`)
    in_game: Cell<bool>,
    /// a tap of the overlay button goes home and holding it opens the overlay (`home_button`)
    home_first: Cell<bool>,
    /// why this desktop cannot draw the overlay; `None` until it says so (not saved)
    cannot: Cell<Option<&'static str>>,
    /// what happens to a game while the guide or the console is in front of it
    away: Cell<lco_core::game_halt::Mode>,
    /// the same for single games, by name
    away_for: RefCell<BTreeMap<String, lco_core::game_halt::Mode>>,
    /// Steam's memory goes to swap while a game runs (`config.toml` `steam_reclaim`)
    steam_reclaim: Cell<bool>,
    /// a Steam the console starts is a lean one (`config.toml` `steam_lean`)
    steam_lean: Cell<bool>,
    /// what is hidden in Steam is hidden here too (`config.toml` `steam_hidden`)
    steam_hidden: Cell<bool>,
    /// what is installed in Steam is in the library by itself (`steam_games`)
    steam_games: Cell<bool>,
    /// our Lutris and the system's hold the same games (`lutris_sync`)
    lutris_sync: Cell<bool>,
    /// Steam's friends are here too (`config.toml` `steam_friends`)
    steam_friends: Cell<bool>,
    /// Foyer says what Steam would pop up (`steam_notices`), without these groups (`steam_notices_off`)
    steam_notices: Cell<bool>,
    steam_notices_off: RefCell<Vec<String>>,
    /// Share's view of the settings file, read once and refreshed on each edit (`reload` drops it). A run that does not
    /// write (a hidden test run) keeps its edits only here.
    mem: RefCell<Option<Config>>,
    /// the file's modification time when `mem` was read or written (a writing run drops `mem` when it changed)
    mem_at: Cell<Option<std::time::SystemTime>>,
}

/// The games of `game_while_away_for` whose word is one of the three.
fn away_games(c: &Config) -> BTreeMap<String, lco_core::game_halt::Mode> {
    c.game_while_away_for
        .iter()
        .filter_map(|(k, v)| Some((k.clone(), lco_core::game_halt::Mode::named(v)?)))
        .collect()
}

impl Shared {
    pub(super) fn new(path: &Path, write: bool) -> Shared {
        let c = Config::load_from(path).unwrap_or_default();
        Shared {
            path: path.into(),
            write,
            online: Cell::new(c.online_details),
            trailers: Cell::new(c.trailers),
            xbox: Cell::new(c.xbox_trailers),
            welcome: Cell::new(c.welcome),
            away: Cell::new(lco_core::game_halt::Mode::parse(&c.game_while_away)),
            away_for: RefCell::new(away_games(&c)),
            steam_reclaim: Cell::new(c.steam_reclaim),
            steam_lean: Cell::new(c.steam_lean),
            steam_hidden: Cell::new(c.steam_hidden),
            steam_games: Cell::new(c.steam_games),
            lutris_sync: Cell::new(c.lutris_sync),
            steam_friends: Cell::new(c.steam_friends),
            steam_notices: Cell::new(c.steam_notices),
            steam_notices_off: RefCell::new(c.steam_notices_off.clone()),
            overlay: RefCell::new(c.overlay_buttons),
            in_game: Cell::new(c.in_game_overlay),
            home_first: Cell::new(c.home_button == "home"),
            cannot: Cell::new(None),
            mem: RefCell::new(None),
            mem_at: Cell::new(None),
        }
    }
    /// The buttons of the overlay button.
    pub(super) fn combo(&self) -> Vec<lco_core::pad_combo::PadButton> {
        lco_core::pad_combo::parse_combo(&self.overlay.borrow())
    }
    /// Read the overlay button again: another theme or the file may have changed it.
    pub(super) fn reload(&self) {
        if let Ok(c) = Config::load_from(&self.path) {
            self.away
                .set(lco_core::game_halt::Mode::parse(&c.game_while_away));
            *self.away_for.borrow_mut() = away_games(&c);
            self.steam_reclaim.set(c.steam_reclaim);
            self.steam_lean.set(c.steam_lean);
            self.steam_hidden.set(c.steam_hidden);
            self.steam_games.set(c.steam_games);
            self.lutris_sync.set(c.lutris_sync);
            self.steam_friends.set(c.steam_friends);
            self.steam_notices.set(c.steam_notices);
            *self.steam_notices_off.borrow_mut() = c.steam_notices_off.clone();
            *self.overlay.borrow_mut() = c.overlay_buttons;
            self.in_game.set(c.in_game_overlay);
            self.home_first.set(c.home_button == "home");
        }
        if self.write {
            *self.mem.borrow_mut() = None;
        }
    }
    /// What happens to the game while the guide or the console is in front of it.
    pub(super) fn while_away(&self) -> lco_core::game_halt::Mode {
        self.away.get()
    }
    /// Change it. False: it could not be saved.
    pub(super) fn set_while_away(&self, m: lco_core::game_halt::Mode) -> bool {
        if self.write {
            let mut c = match Config::load_from(&self.path) {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!("the console's settings are not read: {e}");
                    return false;
                }
            };
            c.game_while_away = m.name().into();
            if let Err(e) = c.save_to(&self.path) {
                tracing::warn!("the console's settings are not saved: {e}");
                return false;
            }
        }
        self.away.set(m);
        true
    }
    /// Steam's memory goes to swap while a game runs.
    pub(super) fn steam_reclaim(&self) -> bool {
        self.steam_reclaim.get()
    }
    /// Change it. False: it could not be saved.
    pub(super) fn set_steam_reclaim(&self, on: bool) -> bool {
        if self.write {
            let mut c = match Config::load_from(&self.path) {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!("the console's settings are not read: {e}");
                    return false;
                }
            };
            c.steam_reclaim = on;
            if let Err(e) = c.save_to(&self.path) {
                tracing::warn!("the console's settings are not saved: {e}");
                return false;
            }
        }
        self.steam_reclaim.set(on);
        true
    }
    /// A Steam the console starts is a lean one.
    pub(super) fn steam_lean(&self) -> bool {
        self.steam_lean.get()
    }
    /// Change it. False: it could not be saved.
    pub(super) fn set_steam_lean(&self, on: bool) -> bool {
        if self.write {
            let mut c = match Config::load_from(&self.path) {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!("the console's settings are not read: {e}");
                    return false;
                }
            };
            c.steam_lean = on;
            if let Err(e) = c.save_to(&self.path) {
                tracing::warn!("the console's settings are not saved: {e}");
                return false;
            }
        }
        self.steam_lean.set(on);
        true
    }
    /// Changes the settings file. False: it could not be saved. (A run that does not write says yes.)
    fn edit(&self, change: impl FnOnce(&mut Config)) -> bool {
        if !self.write {
            return true;
        }
        let saved = Config::load_from(&self.path).and_then(|mut c| {
            change(&mut c);
            c.save_to(&self.path)
        });
        if let Err(e) = &saved {
            tracing::warn!("the console's settings are not changed: {e}");
        }
        saved.is_ok()
    }
    /// Steam's friends are here too.
    pub(super) fn steam_friends(&self) -> bool {
        self.steam_friends.get()
    }
    /// Change it. False: it could not be saved.
    pub(super) fn set_steam_friends(&self, on: bool) -> bool {
        let saved = self.edit(|c| c.steam_friends = on);
        if saved {
            self.steam_friends.set(on);
        }
        saved
    }
    /// Foyer says itself what Steam would pop up.
    pub(super) fn steam_notices(&self) -> bool {
        self.steam_notices.get()
    }
    /// Change it. False: it could not be saved.
    pub(super) fn set_steam_notices(&self, on: bool) -> bool {
        let saved = self.edit(|c| c.steam_notices = on);
        if saved {
            self.steam_notices.set(on);
        }
        saved
    }
    /// It says this group of them.
    pub(super) fn steam_says(&self, g: lco_core::friend_notes::Group) -> bool {
        !self
            .steam_notices_off
            .borrow()
            .iter()
            .any(|n| n == g.name())
    }
    /// Change it. False: it could not be saved.
    pub(super) fn set_steam_says(&self, g: lco_core::friend_notes::Group, on: bool) -> bool {
        let mut l = self.steam_notices_off.borrow().clone();
        l.retain(|n| n != g.name());
        if !on {
            l.push(g.name().into());
        }
        let saved = self.edit(|c| c.steam_notices_off = l.clone());
        if saved {
            *self.steam_notices_off.borrow_mut() = l;
        }
        saved
    }
    /// What is hidden in Steam is hidden here too.
    pub(super) fn steam_hidden(&self) -> bool {
        self.steam_hidden.get()
    }
    /// Change it. False: it could not be saved.
    pub(super) fn set_steam_hidden(&self, on: bool) -> bool {
        self.switch(&self.steam_hidden, on, |c| &mut c.steam_hidden)
    }
    /// What is installed in Steam is in the library by itself.
    pub(super) fn steam_games(&self) -> bool {
        self.steam_games.get()
    }
    pub(super) fn set_steam_games(&self, on: bool) -> bool {
        self.switch(&self.steam_games, on, |c| &mut c.steam_games)
    }
    /// Our Lutris and the system's hold the same games.
    pub(super) fn lutris_sync(&self) -> bool {
        self.lutris_sync.get()
    }
    pub(super) fn set_lutris_sync(&self, on: bool) -> bool {
        self.switch(&self.lutris_sync, on, |c| &mut c.lutris_sync)
    }
    fn switch(&self, here: &Cell<bool>, on: bool, of: fn(&mut Config) -> &mut bool) -> bool {
        if self.write {
            let mut c = match Config::load_from(&self.path) {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!("the console's settings are not read: {e}");
                    return false;
                }
            };
            *of(&mut c) = on;
            if let Err(e) = c.save_to(&self.path) {
                tracing::warn!("the console's settings are not saved: {e}");
                return false;
            }
        }
        here.set(on);
        true
    }
    /// Is the overlay on: the setting, and a desktop that can draw it. The one question everywhere.
    pub(super) fn overlay_on(&self) -> bool {
        self.in_game.get() && self.cannot.get().is_none()
    }
    /// Why the desktop cannot draw the overlay.
    pub(super) fn overlay_cannot(&self) -> Option<&'static str> {
        self.cannot.get()
    }
    /// The desktop's word: it cannot, and why.
    pub(super) fn set_overlay_cannot(&self, why: &'static str) {
        self.cannot.set(Some(why));
    }
    /// Change the setting. False: it could not be saved.
    pub(super) fn set_in_game_overlay(&self, on: bool) -> bool {
        if self.write {
            let mut c = match Config::load_from(&self.path) {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!("the console's settings are not read: {e}");
                    return false;
                }
            };
            c.in_game_overlay = on;
            if let Err(e) = c.save_to(&self.path) {
                tracing::warn!("the console's settings are not saved: {e}");
                return false;
            }
        }
        self.in_game.set(on);
        true
    }
    /// What this game has of its own; `None`: it follows the setting.
    pub(super) fn while_away_for(&self, game: &str) -> Option<lco_core::game_halt::Mode> {
        self.away_for.borrow().get(game).copied()
    }
    /// Change it (`None`: the game follows the setting again). False: it could not be saved.
    pub(super) fn set_while_away_for(
        &self,
        game: &str,
        m: Option<lco_core::game_halt::Mode>,
    ) -> bool {
        if game.is_empty() {
            return false;
        }
        if self.write {
            let mut c = match Config::load_from(&self.path) {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!("the console's settings are not read: {e}");
                    return false;
                }
            };
            match m {
                Some(m) => c.game_while_away_for.insert(game.into(), m.name().into()),
                None => c.game_while_away_for.remove(game),
            };
            if let Err(e) = c.save_to(&self.path) {
                tracing::warn!("the console's settings are not saved: {e}");
                return false;
            }
        }
        match m {
            Some(m) => self.away_for.borrow_mut().insert(game.into(), m),
            None => self.away_for.borrow_mut().remove(game),
        };
        true
    }
    /// The settings as Share reads them: read once, then kept; an edit through `share_edit` refreshes it.
    pub(super) fn share_config(&self) -> Config {
        // one stat, not a read: another setting's save changes the time and the file is read again then
        let at = self.file_time();
        if let Some(c) = self.mem.borrow().as_ref()
            && (!self.write || at == self.mem_at.get())
        {
            return c.clone();
        }
        let c = Config::load_from(&self.path).unwrap_or_default();
        *self.mem.borrow_mut() = Some(c.clone());
        self.mem_at.set(at);
        c
    }
    /// Change the Share keys. False: it could not be saved. A run that writes starts from the file as it is now, so
    /// what other settings changed meanwhile is kept.
    pub(super) fn share_edit(&self, change: impl Fn(&mut Config)) -> bool {
        let mut c = match (self.write, self.mem.borrow().clone()) {
            (false, Some(c)) => c,
            _ => match Config::load_from(&self.path) {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!("the console's settings are not read: {e}");
                    return false;
                }
            },
        };
        change(&mut c);
        if self.write
            && let Err(e) = c.save_to(&self.path)
        {
            tracing::warn!("the console's settings are not saved: {e}");
            return false;
        }
        *self.mem.borrow_mut() = Some(c);
        self.mem_at.set(self.file_time());
        true
    }
    fn file_time(&self) -> Option<std::time::SystemTime> {
        std::fs::metadata(&self.path)
            .and_then(|m| m.modified())
            .ok()
    }
    /// The screen the console fills, as Share last read it.
    pub(super) fn share_output(&self) -> String {
        self.share_config().output
    }
    /// The screen the console fills, for the overlay.
    pub(super) fn output(&self) -> String {
        Config::load_from(&self.path)
            .map(|c| c.output)
            .unwrap_or_default()
    }
    /// Does the console come back to the front when a game ends (`take_focus`, on by default)?
    pub(super) fn take_focus(&self) -> bool {
        Config::load_from(&self.path)
            .map(|c| c.take_focus)
            .unwrap_or(true)
    }
    /// Change the overlay button. False: it could not be saved.
    pub(super) fn set_combo(&self, v: &str) -> bool {
        if self.write {
            let mut c = match Config::load_from(&self.path) {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!("the console's settings are not read: {e}");
                    return false;
                }
            };
            c.overlay_buttons = v.into();
            if let Err(e) = c.save_to(&self.path) {
                tracing::warn!("the console's settings are not saved: {e}");
                return false;
            }
        }
        *self.overlay.borrow_mut() = v.into();
        true
    }
    /// A tap of the overlay button goes home, holding it opens the overlay.
    pub(super) fn home_first(&self) -> bool {
        self.home_first.get()
    }
    /// Change that. False: it could not be saved.
    pub(super) fn set_home_first(&self, home: bool) -> bool {
        if self.write {
            let mut c = match Config::load_from(&self.path) {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!("the console's settings are not read: {e}");
                    return false;
                }
            };
            c.home_button = if home { "home" } else { "menu" }.into();
            if let Err(e) = c.save_to(&self.path) {
                tracing::warn!("the console's settings are not saved: {e}");
                return false;
            }
        }
        self.home_first.set(home);
        true
    }
    /// What NXE had itself, once. True: the settings of NXE have to be saved.
    pub(super) fn take_over(&self, set: &mut toml::Table) -> bool {
        if !self.write || set.contains_key(MARK) {
            return false;
        }
        let had = |k: &str| {
            set.get("params")
                .and_then(|t| t.get(k))
                .and_then(|v| v.as_str())
                .map(String::from)
        };
        let (on, t) = (had(ONLINE), had(TRAILER));
        if !self.keep(|c| {
            c.online_details |= on.as_deref() == Some("true");
            c.trailers &= t.as_deref() != Some("off");
        }) {
            return false;
        }
        set.insert(MARK.into(), toml::Value::Boolean(true));
        true
    }
    fn keep(&self, change: impl Fn(&mut Config)) -> bool {
        // one that cannot be read is not written over
        let mut c = match Config::load_from(&self.path) {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("the console's settings are not read: {e}");
                return false;
            }
        };
        let ours = |c: &Config| (c.online_details, c.trailers, c.xbox_trailers, c.welcome);
        let before = ours(&c);
        change(&mut c);
        if self.write
            && before != ours(&c)
            && let Err(e) = c.save_to(&self.path)
        {
            tracing::warn!("the console's settings are not saved: {e}");
            return false;
        }
        self.online.set(c.online_details);
        self.trailers.set(c.trailers);
        self.xbox.set(c.xbox_trailers);
        self.welcome.set(c.welcome);
        true
    }
    /// What a setting of NXE is, with what the console says.
    pub(super) fn value(&self, key: &str, own: String) -> String {
        match key {
            ONLINE => self.online.get().to_string(),
            TRAILER if !self.trailers.get() => "off".into(),
            TRAILER if own == "off" => "auto".into(),
            XBOX => self.xbox.get().to_string(),
            WELCOME => self.welcome.get().to_string(),
            _ => own,
        }
    }
    /// A setting of NXE changes: the console is told. False: it could not be saved.
    pub(super) fn set(&self, key: &str, v: &str) -> bool {
        match key {
            ONLINE => {
                let on = v == "true";
                if self.write {
                    self.keep(|c| c.online_details = on)
                } else {
                    self.online.set(on);
                    true
                }
            }
            TRAILER => {
                let on = v != "off";
                if self.write {
                    self.keep(|c| c.trailers = on)
                } else {
                    self.trailers.set(on);
                    true
                }
            }
            XBOX => {
                let on = v == "true";
                if self.write {
                    self.keep(|c| c.xbox_trailers = on)
                } else {
                    self.xbox.set(on);
                    true
                }
            }
            WELCOME => {
                let on = v != "false";
                if self.write {
                    self.keep(|c| c.welcome = on)
                } else {
                    self.welcome.set(on);
                    true
                }
            }
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_home_button_does_is_saved() {
        let d = tempfile::tempdir().expect("a folder");
        let p = d.path().join("config.toml");
        assert!(!Shared::new(&p, true).home_first());
        assert!(Shared::new(&p, true).set_home_first(true));
        assert_eq!(Config::load_from(&p).expect("read").home_button, "home");
        assert!(Shared::new(&p, true).home_first());
    }

    #[test]
    fn what_nxe_had_is_handed_over_once_and_then_shared() {
        let d = tempfile::tempdir().expect("a folder");
        let p = d.path().join("config.toml");
        let mut set: toml::Table =
            toml::from_str("[params]\nonline-info = \"true\"\ntrailer = \"off\"\n").expect("toml");
        let s = Shared::new(&p, true);
        assert!(s.take_over(&mut set));
        assert_eq!(s.value(ONLINE, "false".into()), "true");
        assert_eq!(s.value(TRAILER, "window".into()), "off");
        // another theme changes them: NXE follows, and does not hand over again
        let mut c = Config::load_from(&p).expect("read");
        (c.online_details, c.trailers) = (false, true);
        c.save_to(&p).expect("saved");
        let s = Shared::new(&p, true);
        assert!(!s.take_over(&mut set));
        assert_eq!(s.value(ONLINE, "true".into()), "false");
        assert_eq!(s.value(TRAILER, "off".into()), "auto");
        assert_eq!(s.value(TRAILER, "window".into()), "window");
        // NXE changes one: the other stays, as does what else the console keeps
        assert!(s.set(TRAILER, "off") && s.set("layout", "hub"));
        let c = Config::load_from(&p).expect("read");
        assert!(!c.online_details && !c.trailers);
        // the Xbox store: asked until the user says no
        assert_eq!(s.value(XBOX, "false".into()), "true");
        assert!(s.set(XBOX, "false"));
        assert_eq!(s.value(XBOX, "true".into()), "false");
        assert!(!Config::load_from(&p).expect("read").xbox_trailers);
        assert!(!Shared::new(&p, true).xbox.get());
        // a try writes nothing
        let s = Shared::new(&p, false);
        assert!(s.set(ONLINE, "true") && s.online.get());
        assert!(!s.take_over(&mut toml::Table::new()));
        assert!(!Config::load_from(&p).expect("read").online_details);
    }

    #[test]
    fn share_reads_the_file_once_and_again_only_when_it_changed() {
        let d = tempfile::tempdir().expect("a folder");
        let p = d.path().join("config.toml");
        let s = Shared::new(&p, true);
        assert!(s.share_edit(|c| c.share_keep_minutes = 5));
        let t0 = s.file_time().expect("time");
        // the file changes behind its back but keeps its time: the cache answers, no read
        let mut c = Config::load_from(&p).expect("read");
        c.share_keep_minutes = 15;
        c.save_to(&p).expect("saved");
        std::fs::File::options()
            .write(true)
            .open(&p)
            .expect("open")
            .set_modified(t0)
            .expect("time set");
        assert_eq!(s.share_config().share_keep_minutes, 5);
        assert_eq!(s.share_config().share_keep_minutes, 5);
        // another setting saves with a new time: Share follows
        std::fs::File::options()
            .write(true)
            .open(&p)
            .expect("open")
            .set_modified(t0 + std::time::Duration::from_secs(5))
            .expect("time set");
        assert_eq!(s.share_config().share_keep_minutes, 15);
        // an edit starts from the file as it is and keeps what the other save changed
        c.welcome = false;
        c.save_to(&p).expect("saved");
        assert!(s.share_edit(|c| c.share_mic = true));
        let c = Config::load_from(&p).expect("read");
        assert!(c.share_mic && !c.welcome);
        assert!(s.share_config().share_mic);
        // a try keeps its edits only in memory, whatever the file does
        let s = Shared::new(&p, false);
        assert!(s.share_edit(|c| c.share_keep_minutes = 30));
        assert_eq!(s.share_config().share_keep_minutes, 30);
        assert_eq!(Config::load_from(&p).expect("read").share_keep_minutes, 15);
    }

    #[test]
    fn what_happens_to_the_game_is_kept_in_the_consoles_config() {
        use lco_core::game_halt::Mode;
        let d = tempfile::tempdir().expect("a folder");
        let p = d.path().join("config.toml");
        let s = Shared::new(&p, true);
        assert_eq!(s.while_away(), Mode::Pause);
        assert!(s.set_while_away(Mode::Mute));
        assert_eq!(Config::load_from(&p).expect("read").game_while_away, "mute");
        // a new start reads it back; another setting does not undo it
        let s = Shared::new(&p, true);
        assert_eq!(s.while_away(), Mode::Mute);
        assert!(s.set(WELCOME, "false"));
        assert_eq!(Shared::new(&p, true).while_away(), Mode::Mute);
        // a try writes nothing
        let s = Shared::new(&p, false);
        assert!(s.set_while_away(Mode::Keep) && s.while_away() == Mode::Keep);
        assert_eq!(Config::load_from(&p).expect("read").game_while_away, "mute");
    }

    #[test]
    fn steams_memory_switch_is_kept_in_the_consoles_config() {
        let d = tempfile::tempdir().expect("a folder");
        let p = d.path().join("config.toml");
        let s = Shared::new(&p, true);
        assert!(s.steam_reclaim(), "on until turned off");
        assert!(s.set_steam_reclaim(false));
        assert!(!Config::load_from(&p).expect("read").steam_reclaim);
        assert!(!Shared::new(&p, true).steam_reclaim());
        // a try writes nothing
        let s = Shared::new(&p, false);
        assert!(s.set_steam_reclaim(true) && s.steam_reclaim());
        assert!(!Config::load_from(&p).expect("read").steam_reclaim);
    }

    #[test]
    fn the_lean_start_of_steam_is_kept_in_the_consoles_config() {
        let d = tempfile::tempdir().expect("a folder");
        let p = d.path().join("config.toml");
        let s = Shared::new(&p, true);
        assert!(s.steam_lean(), "on until turned off");
        assert!(s.set_steam_lean(false) && !s.steam_lean());
        let c = Config::load_from(&p).expect("read");
        assert!(!c.steam_lean && c.steam_reclaim, "only this one");
        assert!(!Shared::new(&p, true).steam_lean());
        // a try writes nothing, and a reload reads the file again
        let s = Shared::new(&p, false);
        assert!(s.set_steam_lean(true) && s.steam_lean());
        assert!(!Config::load_from(&p).expect("read").steam_lean);
        s.reload();
        assert!(!s.steam_lean());
    }

    #[test]
    fn following_steams_hidden_games_is_kept_in_the_consoles_config() {
        let d = tempfile::tempdir().expect("a folder");
        let p = d.path().join("config.toml");
        let s = Shared::new(&p, true);
        assert!(s.steam_hidden(), "on until turned off");
        assert!(s.set_steam_hidden(false) && !s.steam_hidden());
        let c = Config::load_from(&p).expect("read");
        assert!(!c.steam_hidden && c.steam_lean, "only this one");
        assert!(!Shared::new(&p, true).steam_hidden());
        // a try writes nothing, and a reload reads the file again
        let s = Shared::new(&p, false);
        assert!(s.set_steam_hidden(true) && s.steam_hidden());
        s.reload();
        assert!(!s.steam_hidden());
    }

    #[test]
    fn the_overlay_switch_is_kept_and_a_desktop_that_cannot_wins() {
        let d = tempfile::tempdir().expect("a folder");
        let p = d.path().join("config.toml");
        let s = Shared::new(&p, true);
        assert!(s.overlay_on(), "on until turned off");
        assert!(s.set_in_game_overlay(false) && !s.overlay_on());
        assert!(!Config::load_from(&p).expect("read").in_game_overlay);
        assert!(!Shared::new(&p, true).overlay_on());
        // a try writes nothing
        let s = Shared::new(&p, false);
        assert!(s.set_in_game_overlay(true) && s.overlay_on());
        assert!(!Config::load_from(&p).expect("read").in_game_overlay);
        // the desktop's word is not the setting's, and a reload keeps it
        s.set_overlay_cannot("Why");
        s.reload();
        assert!(!s.overlay_on());
        assert_eq!(s.overlay_cannot(), Some("Why"));
    }

    #[test]
    fn a_game_can_have_its_own_word_and_give_it_back() {
        use lco_core::game_halt::Mode;
        let d = tempfile::tempdir().expect("a folder");
        let p = d.path().join("config.toml");
        let s = Shared::new(&p, true);
        assert_eq!(s.while_away_for("Ball"), None);
        assert!(s.set_while_away_for("Ball", Some(Mode::Mute)));
        assert_eq!(s.while_away_for("Ball"), Some(Mode::Mute));
        assert_eq!(s.while_away_for("Other"), None);
        // kept in the file, beside the setting for all games, and read back
        let c = Config::load_from(&p).expect("read");
        assert_eq!(c.game_while_away, "pause");
        assert_eq!(
            c.game_while_away_for.get("Ball").map(String::as_str),
            Some("mute")
        );
        assert!(s.set_while_away(Mode::Keep));
        let s = Shared::new(&p, true);
        assert_eq!(
            (s.while_away(), s.while_away_for("Ball")),
            (Mode::Keep, Some(Mode::Mute))
        );
        s.reload();
        assert_eq!(s.while_away_for("Ball"), Some(Mode::Mute));
        // given back: the key leaves the file
        assert!(s.set_while_away_for("Ball", None));
        assert_eq!(s.while_away_for("Ball"), None);
        assert!(
            Config::load_from(&p)
                .expect("read")
                .game_while_away_for
                .is_empty()
        );
        assert!(
            !std::fs::read_to_string(&p)
                .expect("file")
                .contains("game_while_away_for")
        );
        // no name, nothing kept; a try writes nothing; a word that is none of the three is passed over
        assert!(!s.set_while_away_for("", Some(Mode::Mute)));
        let t = Shared::new(&p, false);
        assert!(t.set_while_away_for("Ball", Some(Mode::Keep)));
        assert!(
            Config::load_from(&p)
                .expect("read")
                .game_while_away_for
                .is_empty()
        );
        std::fs::write(
            &p,
            "[game_while_away_for]\nBall = \"sleep\"\nPuck = \"keep\"\n",
        )
        .expect("write");
        let s = Shared::new(&p, true);
        assert_eq!(
            (s.while_away_for("Ball"), s.while_away_for("Puck")),
            (None, Some(Mode::Keep))
        );
    }

    #[test]
    fn hiding_the_welcome_channel_is_kept_in_the_consoles_config() {
        let d = tempfile::tempdir().expect("a folder");
        let p = d.path().join("config.toml");
        let s = Shared::new(&p, true);
        // shown until it is hidden, whatever NXE's own file says
        assert_eq!(s.value(WELCOME, "false".into()), "true");
        assert!(s.set(WELCOME, "false"));
        assert_eq!(s.value(WELCOME, "true".into()), "false");
        let c = Config::load_from(&p).expect("read");
        assert!(!c.welcome && !c.online_details && c.trailers);
        // a new start reads it back, and shows it again
        let s = Shared::new(&p, true);
        assert!(!s.welcome.get());
        assert!(s.set(WELCOME, "true") && s.welcome.get());
        assert!(Config::load_from(&p).expect("read").welcome);
        // a try writes nothing
        let s = Shared::new(&p, false);
        assert!(s.set(WELCOME, "false") && !s.welcome.get());
        assert!(Config::load_from(&p).expect("read").welcome);
    }

    #[test]
    fn the_console_comes_back_after_a_game_unless_take_focus_is_off() {
        let d = tempfile::tempdir().expect("a folder");
        let p = d.path().join("config.toml");
        // no file yet: the default is on
        assert!(Shared::new(&p, true).take_focus());
        let mut c = Config::default();
        c.take_focus = false;
        c.save_to(&p).expect("saved");
        assert!(!Shared::new(&p, true).take_focus());
        // read each time: a change in the file counts at once
        c.take_focus = true;
        c.save_to(&p).expect("saved");
        let s = Shared::new(&p, true);
        assert!(s.take_focus());
    }
}
