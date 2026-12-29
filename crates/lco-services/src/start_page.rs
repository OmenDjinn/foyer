//! When the start page of a game may go. A game has processes long before it has a window: Steam and Proton come first, then the
//! game reads its files, often behind a small picture. What stands behind all that is the start page, and it stays until the game's
//! own window has the screen. Home takes its place where nobody sees it. SPDX-License-Identifier: GPL-3.0-only
use std::time::{Duration, Instant};

/// The game's window has filled its screen for this long without a break: it stays. Many games close their first window and open
/// another one (a change of the mode), and what is behind them is seen for a moment then.
const SETTLED: Duration = Duration::from_secs(8);
/// Something that takes the front for less than this was only passing: a dialog of Steam that is hidden at once, a window of Wine's.
const PASSING: Duration = Duration::from_secs(3);
/// The console was behind something for this long: a game in a window, or one whose window is not known as its own.
const PATIENCE: Duration = Duration::from_secs(60);
/// A game that shows nothing at all for this long after its start
const LIMIT: Duration = Duration::from_secs(180);

/// What is seen of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    Nothing,
    /// A window that leaves much of the screen free
    Part,
    /// A window that fills its screen
    Full,
    /// Nobody can say (a desktop other than KDE's).
    Unknown,
}

/// What is to be done now, see [`StartPage::next`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// Somebody looks, and tells [`StartPage::said`].
    Look,
    /// Nothing: the last look is still on its way.
    Wait,
    /// The page goes.
    Leave,
}

/// The start page of one game, from the moment the game runs.
#[derive(Debug)]
pub struct StartPage {
    since: Instant,
    /// Since when the game's window fills the screen
    full: Option<Instant>,
    /// Since when the console is behind something
    behind: Option<Instant>,
    /// When it came back from behind something that was more than passing
    back: Option<Instant>,
    /// When the look that is on its way was asked for
    asked: Option<Instant>,
    /// The last look, and when it was asked for
    last: Option<(Seen, Instant)>,
}

impl StartPage {
    pub fn new(now: Instant) -> StartPage {
        StartPage {
            since: now,
            full: None,
            behind: None,
            back: None,
            asked: None,
            last: None,
        }
    }

    /// Once a second, and whenever the console gets the focus or loses it.
    pub fn next(&mut self, is_console_in_front: bool, now: Instant) -> Next {
        match self.behind {
            None if !is_console_in_front => {
                self.behind = Some(now);
                self.back = None;
            }
            Some(t) if is_console_in_front => {
                self.behind = None;
                self.back = (now.duration_since(t) >= PASSING).then_some(now);
            }
            _ => {}
        }
        if self.is_over(now) {
            Next::Leave
        } else if self.asked.is_some() {
            Next::Wait
        } else {
            self.asked = Some(now);
            Next::Look
        }
    }

    /// The answer to [`Next::Look`]. True: the page goes now.
    pub fn said(&mut self, seen: Seen, now: Instant) -> bool {
        let asked = self.asked.take().unwrap_or(now);
        // KWin may be too busy to answer while a game starts: what was seen last still counts then
        let is_silence = seen == Seen::Unknown && self.seen().is_some_and(|s| s != seen);
        if !is_silence {
            self.full = (seen == Seen::Full).then(|| self.full.unwrap_or(asked));
            self.last = Some((seen, asked));
        }
        self.is_over(now)
    }

    /// What the last look saw
    pub fn seen(&self) -> Option<Seen> {
        self.last.map(|l| l.0)
    }

    fn is_over(&self, now: Instant) -> bool {
        let is_long = |since: Option<Instant>, d| since.is_some_and(|t| now.duration_since(t) >= d);
        // where nobody can say what is in front, being behind it has to do
        let patience = if self.seen() == Some(Seen::Unknown) {
            SETTLED
        } else {
            PATIENCE
        };
        is_long(self.full, SETTLED)
            || is_long(self.behind, patience)
            || is_long(Some(self.since), LIMIT)
            || self.is_left_for_the_console()
    }

    /// The user came back to the console, and the game's window is still there. (One that closed gave the focus back by itself: a
    /// launcher, or a picture before the game.)
    fn is_left_for_the_console(&self) -> bool {
        match (self.back, self.last) {
            (Some(back), Some((Seen::Part | Seen::Full, asked))) => asked >= back,
            _ => false,
        }
    }

    /// The game has the screen, so B on a page that is still up behind it does not end it.
    pub fn is_game_there(&self) -> bool {
        self.full.is_some()
    }

    /// How long the game has been running
    pub fn age(&self) -> Duration {
        self.since.elapsed()
    }
}

#[cfg(test)]
#[path = "start_page_tests.rs"]
mod tests;
