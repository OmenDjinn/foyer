//! "Start with...": which way a Steam game starts that has more than one (regular or VR), or that Steam asks every time. It is
//! Steam's own setting, the same as in the game's properties there: the console leaves a change to its plugin in Steam
//! (`lco_core::steam_starts`), which puts it in at once, or as soon as Steam runs again. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::steam_bridge as bridge;
use lco_core::steam_starts::{self as engine, Starts};

/// what opens the menu of a game's ways to start: this, then its key
pub(super) const MENU: &str = "starts:";
const ASK: &str = "Ask every time";

impl Live {
    /// Where the plugin keeps what it knows; none while it is not there, for a change would never reach Steam.
    fn starts_dir(&self) -> Option<PathBuf> {
        // a trial has a folder of its own, as it has for the bridge
        if let Some(d) = &self.steam.own {
            return Some(engine::dir(d));
        }
        if self.trial || !lco_core::steam_start::plugin_expected() {
            return None;
        }
        Some(engine::dir(&lco_desktop::pad_power::state_dir()?))
    }
    /// The appid of a game that Lutris starts through Steam.
    fn starts_appid(&self, key: &str) -> Option<u32> {
        let g = self.steam_game_of(key);
        g.appid.filter(|_| g.through_steam)
    }
    /// The ways to start this game: that folder, its appid and what the plugin has seen. None: there is one way only, or the plugin
    /// has not looked yet.
    fn starts_of(&self, key: &str) -> Option<(PathBuf, u32, Starts)> {
        let appid = self.starts_appid(key)?;
        let dir = self.starts_dir()?;
        let starts = engine::known(&dir, appid)?;
        Some((dir, appid, starts))
    }

    /// What stands at the right of the row "Start with..."; none: the game's menu has no such row.
    pub(super) fn starts_hint(&self, key: &str) -> Option<String> {
        let (_, _, s) = self.starts_of(key)?;
        let ways = engine::plain_ways(&s.options, &self.name_of(key));
        let on = ways.iter().find(|w| Some(w.index) == s.start);
        Some(on.map_or_else(|| ASK.into(), engine::Way::words))
    }
    /// The menu of a game comes up: Steam is asked what it remembers for it now, for it may have been changed there. That shows
    /// when the menu is opened the next time.
    pub(super) fn starts_look(&self, key: &str) {
        let dir = &self.steam.dir;
        if self.launching.borrow().is_some() || self.starts_dir().is_none() {
            return;
        }
        let there = bridge::read_state(dir).is_some_and(|s| bridge::alive(&s, bridge::now_ms()));
        if there
            && let Some(appid) = self.starts_appid(key)
            && let Err(e) = bridge::look_start(dir, appid)
        {
            tracing::warn!("steam: not asked about the ways to start {appid}: {e}");
        }
    }

    // ---- the menu
    pub(super) fn starts_menu(&self, key: &str) -> bool {
        let Some((_, _, known)) = self.starts_of(key) else {
            return false;
        };
        let row = |id: &str, label: &str, icon: &str, on: bool| {
            with(&self.act(id, label, icon), &[("checked", b(on))])
        };
        let mut l = vec![row("starts.ask", ASK, "question", known.start.is_none())];
        for w in engine::plain_ways(&known.options, &self.name_of(key)) {
            let id = format!("starts.with:{}", w.index);
            l.push(row(&id, &w.words(), w.sign, known.start == Some(w.index)));
        }
        self.put("Actions", "menu", rows(l));
        self.put("Actions", "menu-title", s("Start with"));
        self.put("Actions", "menu-target-kind", s("game"));
        self.put("Actions", "menu-target-id", s(key));
        self.put("Actions", "menu-depth", n(2.0));
        self.menu_subtitle();
        true
    }
    /// A row of it. False: it is none of these.
    pub(super) fn starts_invoke(self: &Rc<Live>, id: &str, key: &str) -> bool {
        let start = match id.strip_prefix("starts.") {
            None => return false,
            Some("ask") => None,
            Some(w) => match w.strip_prefix("with:").and_then(|i| i.parse().ok()) {
                Some(i) => Some(i),
                None => return true,
            },
        };
        let Some((dir, appid, _)) = self.starts_of(key) else {
            return true;
        };
        match engine::wish(&dir, appid, start) {
            Ok(()) => {
                tracing::info!("steam: {appid} is to start with {start:?}");
                self.sound("accept");
                self.starts_menu(key);
            }
            Err(e) => {
                tracing::warn!("steam: the start of {appid} was not kept: {e}");
                self.refuse("It could not be saved.");
            }
        }
        true
    }
}

#[cfg(test)]
#[path = "starts_tests.rs"]
mod tests;
