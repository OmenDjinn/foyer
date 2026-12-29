//! When a game was played last, as the console itself saw it. Lutris writes that down up to two seconds after the game has ended, and
//! Home is shown before that: by Lutris' word alone the game played before it would stand in front.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;

/// Lutris' word comes with its end; the look at it waits until Home stands still.
const AFTER_LUTRIS: Duration = Duration::from_millis(700);
/// The same after a game whose Lutris goes on (its window was open before).
const AFTER_GAME: Duration = Duration::from_secs(4);
/// Clocks of whole seconds, and a Lutris that is slow to end.
const SLACK_S: i64 = 5;

/// What the console knows better than Lutris
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Seen {
    /// It ended then.
    Ended(i64),
    /// Its launch was called off. Lutris takes that for a game that was played, between `from` and `to`; it was played at `was`.
    CalledOff {
        was: Option<i64>,
        from: i64,
        to: Option<i64>,
    },
}

/// When it was played last: `of_lutris` is what Lutris says.
fn last_played(of_lutris: Option<i64>, seen: Option<&Seen>) -> Option<i64> {
    match seen {
        None => of_lutris,
        Some(Seen::Ended(at)) => of_lutris.max(Some(*at)),
        Some(Seen::CalledOff { was, from, to }) => {
            let is_of_it = |t: i64| t >= *from && to.is_none_or(|to| t <= to);
            if of_lutris.is_some_and(is_of_it) {
                *was
            } else {
                of_lutris
            }
        }
    }
}

impl Live {
    /// These games have just ended.
    pub(super) fn played_now(&self, keys: &[String]) {
        let now = data::now();
        let mut seen = self.played.borrow_mut();
        for r in self.rows.borrow_mut().iter_mut() {
            if keys.contains(&r.key) {
                r.last = r.last.max(Some(now));
                seen.insert(r.id, Seen::Ended(now));
            }
        }
    }

    /// The launch of this game was called off: it does not count as played, whatever Lutris writes down from now on.
    pub(super) fn not_played(&self, key: &str) {
        let rows = self.rows.borrow();
        let Some(r) = rows.iter().find(|r| r.key == key) else {
            return;
        };
        let mut seen = self.played.borrow_mut();
        // called off twice: Lutris may still have the first one's time
        let (was, from) = match seen.get(&r.id) {
            Some(Seen::CalledOff { was, from, .. }) => (*was, *from),
            _ => (r.last, data::now()),
        };
        seen.insert(
            r.id,
            Seen::CalledOff {
                was,
                from,
                to: None,
            },
        );
    }

    /// Nothing is left of the launch that was called off: what Lutris writes down later is about another one.
    pub(super) fn not_played_until_now(&self, key: &str) {
        let id = key.parse().unwrap_or(0);
        if let Some(Seen::CalledOff { to, .. }) = self.played.borrow_mut().get_mut(&id) {
            *to = Some(data::now() + SLACK_S);
        }
    }

    /// The rows are fresh from Lutris.
    pub(super) fn played_into(&self, rows: &mut [Row]) {
        let seen = self.played.borrow();
        for r in rows {
            r.last = last_played(r.last, seen.get(&r.id));
        }
    }

    /// Games have ended: how long they were played is Lutris' to say, in a moment.
    pub(super) fn library_after_game(self: &Rc<Live>) {
        self.library_in(AFTER_GAME);
    }

    pub(super) fn library_after_lutris(self: &Rc<Live>) {
        self.library_in(AFTER_LUTRIS);
    }

    fn library_in(self: &Rc<Live>, wait: Duration) {
        if self.trial {
            return;
        }
        let me = Rc::downgrade(self);
        self.library_timer
            .start(TimerMode::SingleShot, wait, move || {
                if let Some(h) = me.upgrade() {
                    h.read_library();
                    h.channels();
                }
            });
    }
}

#[cfg(test)]
#[path = "played_tests.rs"]
mod tests;
