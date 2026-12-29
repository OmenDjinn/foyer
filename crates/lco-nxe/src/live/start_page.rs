//! The start page of a game stays until the game's own window has the screen, and Home takes its place behind that. When: the rule is
//! in [`lco_services::start_page`]; this file asks KWin and does it, in every theme. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_desktop::activate::{KwinScript, Shows};
use lco_services::start_page::{Next, Seen, StartPage};

/// The processes of the game are there for this long and no window: the page says "Still starting...".
pub(super) const SLOW: Duration = Duration::from_secs(15);

fn seen_of(shows: Shows) -> Seen {
    match shows {
        Shows::Nothing => Seen::Nothing,
        Shows::Part => Seen::Part,
        Shows::Full => Seen::Full,
    }
}

impl Launching {
    /// The start page of this game is up, and the game runs.
    fn page_up(&mut self) -> Option<&mut StartPage> {
        self.page.as_mut().filter(|_| self.seen && !self.away)
    }

    /// B on the start page ends the launch. (Not once the game has the screen, whatever a page that is still leaving says.)
    pub(super) fn can_call_off(&self) -> bool {
        !self.away && !self.page.as_ref().is_some_and(StartPage::is_game_there)
    }
}

impl Live {
    /// The running games are `keys`: is the one that was launched among them for the first time?
    pub(super) fn start_page_begins(&self, keys: &[String]) {
        let mut launching = self.launching.borrow_mut();
        let launch = launching.as_mut();
        let Some(l) = launch.filter(|l| !l.seen && keys.contains(&l.key)) else {
            return;
        };
        l.seen = true;
        l.page = Some(StartPage::new(Instant::now()));
        drop(launching);
        // what Steam did last is no longer what goes on
        let page = self.get("Session", "splash");
        let is_old = !text(&field(&page, "message")).is_empty();
        if is_old && field(&page, "active") == b(true) && field(&page, "failed") != b(true) {
            let says = with(&page, &[("message", s("")), ("slow", b(true))]);
            self.put("Session", "splash", says);
        }
    }

    /// Once a second, and when the console gets the focus or loses it
    pub(super) fn start_page_look(self: &Rc<Live>) {
        if self.trial {
            return;
        }
        let mut launching = self.launching.borrow_mut();
        let Some(l) = launching.as_mut() else { return };
        let (key, token) = (l.key.clone(), l.token);
        let Some(page) = l.page_up() else { return };
        let next = page.next(self.focused.get(), Instant::now());
        drop(launching);
        match next {
            Next::Wait => {}
            Next::Leave => self.start_page_goes(),
            Next::Look => self.start_page_ask(&key, token),
        }
    }

    /// Whose windows are those of the running game `key`: its processes, and its app id when it is Steam's.
    pub(super) fn windows_of(&self, key: &str) -> (Vec<u32>, Option<u32>) {
        let running = self.running.borrow();
        let mut newest = running.iter().rev();
        let game = newest.find(|g| running_key(g).as_deref() == Some(key));
        game.map_or((vec![], None), |g| {
            let pids = g.window_pids.iter().filter(|p| **p > 0);
            (pids.map(|p| p.unsigned_abs()).collect(), g.steam_appid)
        })
    }

    /// KWin is asked what is seen of the game.
    fn start_page_ask(self: &Rc<Live>, key: &str, token: u64) {
        let (pids, appid) = self.windows_of(key);
        std::thread::spawn(move || {
            let seen = if pids.is_empty() && appid.is_none() {
                Seen::Unknown
            } else {
                KwinScript::game_shows(&pids, appid).map_or_else(
                    |e| {
                        tracing::debug!("the game's window: no word from KWin: {e}");
                        Seen::Unknown
                    },
                    seen_of,
                )
            };
            post(move |h| h.start_page_said(token, seen));
        });
    }

    pub(super) fn start_page_said(self: &Rc<Live>, token: u64, seen: Seen) {
        let mut launching = self.launching.borrow_mut();
        let launch = launching.as_mut().filter(|l| l.token == token);
        let Some(page) = launch.and_then(Launching::page_up) else {
            return;
        };
        let before = page.seen();
        let is_over = page.said(seen, Instant::now());
        if page.seen() != before {
            let age = page.age();
            tracing::info!("the game's window: {seen:?}, {age:.1?} after the game");
        }
        drop(launching);
        if is_over {
            self.start_page_goes();
        }
    }

    /// The game is there, or the user asks for the console: Home stands behind the game from now on.
    pub(super) fn start_page_goes(self: &Rc<Live>) {
        let mut launching = self.launching.borrow_mut();
        let Some(l) = launching.as_mut().filter(|l| l.seen && !l.away) else {
            return;
        };
        l.away = true;
        drop(launching);
        tracing::info!("the start page makes room for Home");
        self.leave_splash("none");
    }
}

#[cfg(test)]
#[path = "start_page_tests.rs"]
pub(super) mod tests;
