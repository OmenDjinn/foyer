//! Home after a game. It comes in once, and as soon as the game's window is gone: whoever quits a game sees Home then, and the word
//! that the game has ended follows only seconds later, with its last processes. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_desktop::activate::KwinScript;
use lco_services::start_page::Seen;

/// In front for this long, Home stands: it does not come in again before the user's eyes.
const STANDS: Duration = Duration::from_millis(400);
/// Once the window is gone, the end of the game is looked for this often, and this many times.
const END_IS_NEAR: Duration = Duration::from_millis(300);
const LOOKS: u32 = 30;

#[derive(Default)]
pub(super) struct ComesBack {
    /// the console is in front since then
    front: Cell<Option<Instant>>,
    /// how often the focus has changed: an answer that was asked for before that is late
    turn: Cell<u64>,
    /// Home has come in, and the game is still in the list
    is_in: Cell<bool>,
    /// The game has ended behind the black: Home comes in when the console is there.
    waits: Cell<bool>,
    timer: Timer,
}

impl Launching {
    /// Its window had the screen, and the start page has gone behind it: when KWin says that it has none, it was closed. Beside a
    /// smaller one Home was in sight all the time and has no need to come in; often that is a launcher, and the game comes yet.
    fn had_screen(&self) -> bool {
        self.away && self.page.as_ref().and_then(StartPage::seen) == Some(Seen::Full)
    }
}

impl Live {
    /// The console got the focus or lost it. `is_asked`: the user wants it over the game, which runs on.
    pub(super) fn comes_back_focus(self: &Rc<Live>, on: bool, is_asked: bool) {
        let c = &self.comes_back;
        c.front.set(on.then(Instant::now));
        c.turn.set(c.turn.get() + 1);
        c.timer.stop();
        if !on {
            // perhaps it has a window again
            c.is_in.set(false);
        } else if c.waits.take() {
            self.home_comes(true);
        } else if !is_asked && !self.trial {
            self.comes_back_ask();
        }
    }

    /// KWin gives the focus to the console when the game closes its window, and also when the user only comes by.
    fn comes_back_ask(self: &Rc<Live>) {
        let launching = self.launching.borrow();
        let Some(l) = launching.as_ref().filter(|l| l.had_screen()) else {
            return;
        };
        let (pids, appid) = self.windows_of(&l.key);
        if pids.is_empty() && appid.is_none() {
            return;
        }
        let turn = self.comes_back.turn.get();
        std::thread::spawn(move || match KwinScript::game_has_window(&pids, appid) {
            Ok(true) => {}
            Ok(false) => post(move |h| h.window_is_gone(turn)),
            Err(e) => tracing::debug!("the way back: no word on the game's window: {e}"),
        });
    }

    fn window_is_gone(self: &Rc<Live>, turn: u64) {
        let c = &self.comes_back;
        if c.turn.get() != turn || self.running.borrow().is_empty() {
            return;
        }
        tracing::info!("the game's window is gone: Home comes in");
        c.is_in.set(true);
        self.home_comes(true);
        let me = Rc::downgrade(self);
        let looks = Cell::new(LOOKS);
        c.timer.start(TimerMode::Repeated, END_IS_NEAR, move || {
            let Some(h) = me.upgrade() else { return };
            looks.set(looks.get().saturating_sub(1));
            if looks.get() == 0 || h.running.borrow().is_empty() {
                h.comes_back.timer.stop();
            }
            if let Some(t) = h.tracker.borrow().as_ref() {
                t.poke();
            }
        });
    }

    /// The last game has ended: Home comes in now, unless it did when the window closed or stands there anyway.
    pub(super) fn comes_back_end(self: &Rc<Live>) {
        if self.comes_back.is_in.take() {
            // the user may be somewhere else by now
            self.start_is_over();
            return;
        }
        if self.is_on_its_way() && !self.focused.get() {
            // it would come in where nobody sees it
            self.comes_back.waits.set(true);
            return;
        }
        let home = Place {
            route: "home".into(),
            ..Default::default()
        };
        let front = self.comes_back.front.get();
        let stands = front.is_some_and(|t| t.elapsed() >= STANDS) && self.top() == home;
        self.home_comes(!stands);
    }

    /// The console did not get to the front: Home is the page it has all the same.
    pub(super) fn home_comes_late(self: &Rc<Live>) {
        if self.comes_back.waits.take() {
            self.home_comes(false);
        }
    }
}

#[cfg(test)]
#[path = "comes_back_tests.rs"]
mod tests;
