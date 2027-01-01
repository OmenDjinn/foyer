//! Which games people play, for InputPlumber ([`lco_desktop::playing`]): those the tracker sees, and those on their
//! way, which may look for controllers before the tracker sees them. An app (YouTube and the like) has no use for them.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_desktop::playing::{self, Playing};

/// A game that Lutris was asked for this long ago does not come any more.
const LONGEST_START: Duration = Duration::from_secs(180);

/// A game that the tracker has not seen yet
pub(super) struct Coming {
    key: String,
    /// Of its launch
    token: u64,
    /// None while the launch waits for Steam or for the controllers.
    asked: Option<Instant>,
}

impl Live {
    /// Once a second (from `watch`), and as soon as a game comes or goes or the overlay saved the layouts. Only a
    /// change goes out.
    pub(super) fn playing_tick(&self) {
        let playing = self.playing_now();
        if !self.trial {
            playing::tell(playing);
        }
    }

    fn playing_now(&self) -> Playing {
        let running = self.running.borrow();
        let seen: Vec<_> = running.iter().filter_map(running_key).collect();
        let current = self.launching.borrow().as_ref().map(|l| l.token);
        let mut coming = self.coming.borrow_mut();
        coming.retain(|game| {
            let is_late = game.asked.is_none_or(|t| t.elapsed() > LONGEST_START);
            let is_given_up = is_late && current != Some(game.token);
            !is_given_up && !seen.contains(&game.key)
        });

        let preparing = self.steam_starting.borrow();
        let games = running.iter().chain(preparing.iter());
        let games: Vec<_> = games.filter(|g| g.is_running() && !g.is_app()).collect();
        let keys = games.iter().filter_map(|g| running_key(g));
        let keys: Vec<_> = keys.chain(coming.iter().map(|g| g.key.clone())).collect();
        Playing {
            is_on: !games.is_empty() || !coming.is_empty(),
            is_xbox_only: self.is_xbox_only(&keys),
            processes: games.iter().flat_map(|g| lasting_processes(g)).collect(),
        }
    }

    /// Whether one of these games only knows Xbox controllers.
    pub(super) fn is_xbox_only(&self, keys: &[String]) -> bool {
        if keys.is_empty() {
            return false;
        }
        let layouts = self.layouts_in_force();
        let mut games = keys.iter().filter_map(|key| self.stable_of(key));
        games.any(|game| layouts.is_playstation_as_xbox(&game))
    }

    /// The launch of a game goes ahead.
    pub(super) fn game_comes(&self, key: &str, token: u64, is_asked: bool) {
        self.coming.borrow_mut().push(Coming {
            key: key.to_owned(),
            token,
            asked: is_asked.then(Instant::now),
        });
        self.playing_tick();
    }

    pub(super) fn game_does_not_come(&self, key: &str) {
        self.coming.borrow_mut().retain(|game| game.key != key);
    }

    /// Lutris gets the game now. If it only knows Xbox controllers, Lutris gets it as soon as everybody has one.
    pub(super) fn ask_in_time(self: &Rc<Live>, key: &str, token: u64) {
        if !self.is_xbox_only(&[key.to_owned()]) {
            return self.ask_late(key, token);
        }
        let key = key.to_owned();
        playing::when_settled(move || post(move |h| h.ask_late(&key, token)));
    }

    pub(super) fn ask_lutris(&self, launcher: &Launcher, key: &str) -> Result<(), String> {
        // into the game of a friend: that is Steam's to start, and its answer ends this as Lutris' end does
        if let Some(asked) = self.friends_start_join(key) {
            asked?;
        } else {
            let id = key.parse().unwrap_or(0);
            let ended = key.to_owned();
            let asked =
                launcher.launch_notify(id, move |code| post(move |h| h.lutris_ended(&ended, code)));
            asked.map_err(|e| e.to_string())?;
        }
        self.lutris_at_work(key);
        let mut coming = self.coming.borrow_mut();
        for game in coming.iter_mut().filter(|game| game.key == key) {
            game.asked = Some(Instant::now());
        }
        Ok(())
    }
}

/// Those that run for as long as the game does. The wrapper of a Steam game may run for as long as Steam.
fn lasting_processes(game: &RunningGame) -> impl Iterator<Item = u32> {
    let wrapper = game.steam.is_none().then_some(game.wrapper_pid);
    let of_windows = game
        .window_pids
        .iter()
        .filter_map(|id| u32::try_from(*id).ok());
    let oldest = of_windows.min_by_key(|id| (game.starts.get(id), *id));
    wrapper.into_iter().chain(oldest)
}

#[cfg(test)]
#[path = "playing_tests.rs"]
mod tests;
