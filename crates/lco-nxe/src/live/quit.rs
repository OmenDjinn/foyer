//! The game under the guide is quit. The guide has asked, and the console does it: once nothing of the game is seen any more it is ended,
//! and from that moment on it counts as ended, so that Home comes in once and at once. (Its last processes can take seconds, and its window
//! closes before them: whoever goes by them shows the game, then Home, then its window again on the way out.) What works on its files and a
//! new start of it wait until it is really gone. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::stop::{ALREADY_STOPPING, StopOutcome, spawn_stop};

/// Processes that do not end are told again, for so long.
const AGAIN: Duration = Duration::from_millis(500);
const GIVE_UP: Duration = Duration::from_secs(10);
/// The Lutris that started it puts its things in order and ends. What it is asked for in between can be lost.
const LUTRIS_ENDS: Duration = Duration::from_secs(15);

#[derive(Default)]
pub(super) struct Quits {
    /// It is ended as soon as nothing of it is seen.
    due: RefCell<Option<RunningGame>>,
    all: RefCell<Vec<Quitting>>,
    /// The games whose Lutris, asked by this console, has not ended yet
    lutris: RefCell<Vec<String>>,
}

struct Quitting {
    game: RunningGame,
    since: Instant,
    /// Since then none of its processes is left.
    gone: Option<Instant>,
}

impl Quitting {
    fn is_key(&self, key: &str) -> bool {
        running_key(&self.game).as_deref() == Some(key)
    }

    /// The tracker still has it. Once it is gone the same game can be another run of it.
    fn is_it(&self, g: &RunningGame) -> bool {
        let same = |(pid, start)| g.starts.get(pid) == Some(start);
        self.game.starts.iter().any(same) || self.gone.is_none() && self.game.uuid == g.uuid
    }
}

impl Live {
    /// The guide's question was answered with yes. `uuid`: the game it was about, empty for the newest one. The console comes next.
    pub(super) fn quit_game(self: &Rc<Live>, uuid: &str) {
        let game = {
            let l = self.running.borrow();
            let is_it = |g: &&RunningGame| uuid.is_empty() || g.uuid == uuid;
            l.iter().rev().find(is_it).cloned()
        };
        let Some(game) = game else {
            // the pretend game of a trial, or one that has just ended by itself
            if let Some((key, _)) = quit_target(&self.guide_facts()).filter(|_| self.trial) {
                self.stop_game(&key);
            }
            return;
        };
        tracing::info!("{} is quit from the guide", game.name);
        self.quits.due.replace(Some(game));
        self.leave_game();
        self.halt_then(|h| h.when_black(|h| h.quit_due()));
    }

    /// Nothing of it is seen any more, or nothing hides it after all.
    pub(super) fn quit_due(self: &Rc<Live>) {
        let Some(game) = self.quits.due.take() else {
            return;
        };
        self.quits.all.borrow_mut().push(Quitting {
            game: game.clone(),
            since: Instant::now(),
            gone: None,
        });
        self.quit_stop(game);
        self.tracked_again();
    }

    fn quit_stop(self: &Rc<Live>, game: RunningGame) {
        if self.trial {
            return;
        }
        let uuid = game.uuid.clone();
        let done = move |o| post(move |h: &Rc<Live>| h.quit_answer(&uuid, &o));
        let _ = spawn_stop(game, Default::default(), done);
    }

    fn quit_answer(self: &Rc<Live>, uuid: &str, o: &StopOutcome) {
        let mut all = self.quits.all.borrow_mut();
        let is_it = |q: &Quitting| q.gone.is_none() && q.game.uuid == uuid;
        let Some(i) = all.iter().position(is_it) else {
            return;
        };
        if o.ok() {
            all[i].gone = Some(Instant::now());
            drop(all);
            return self.quit_is_gone();
        }
        let is_ending = match o {
            StopOutcome::Refused(why) => why == ALREADY_STOPPING,
            _ => true,
        };
        if is_ending && all[i].since.elapsed() < GIVE_UP {
            // (as it is by now: it can have other processes)
            let said = self.tracker_said.borrow();
            let now = said.iter().find(|g| g.uuid == uuid);
            let game = now.unwrap_or(&all[i].game).clone();
            let me = Rc::downgrade(self);
            slint::Timer::single_shot(AGAIN, move || {
                if let Some(h) = me.upgrade() {
                    h.quit_stop(game);
                }
            });
            return;
        }
        // it goes on: then it is shown as what it is, a game that runs
        let q = all.remove(i);
        drop(all);
        self.halt.applied.replace(None);
        self.tracked_again();
        self.toast(&o.toast(&q.game.name));
    }

    /// None of its processes is left: what waited for that.
    fn quit_is_gone(self: &Rc<Live>) {
        let keys = self.keys_there();
        self.saves_after(&keys);
        self.pm_after(&keys);
        self.modman_due();
        // Lutris writes down how long it was played from now on
        self.library_after_game();
        self.halt_sync();
        self.poke();
        self.quit_look();
        let me = Rc::downgrade(self);
        slint::Timer::single_shot(LUTRIS_ENDS, move || {
            if let Some(h) = me.upgrade() {
                h.quit_look();
            }
        });
    }

    /// Is one of them over: gone, out of the tracker's list, and its Lutris has ended? Then it can be started again.
    pub(super) fn quit_look(self: &Rc<Live>) {
        let mut all = self.quits.all.borrow_mut();
        let said = self.tracker_said.borrow().clone();
        let lutris = self.quits.lutris.borrow().clone();
        let is_over = |q: &mut Quitting| {
            let is_late = |t: Instant| t.elapsed() >= LUTRIS_ENDS;
            let is_ending = said.iter().any(|g| q.is_it(g)) || lutris.iter().any(|k| q.is_key(k));
            q.gone.is_some_and(|t| !is_ending || is_late(t))
        };
        let over: Vec<_> = all.extract_if(.., is_over).collect();
        drop(all);
        for key in over.iter().filter_map(|q| running_key(&q.game)) {
            self.launch_goes_on(&key);
        }
    }

    /// The tracker's list without the games that were quit
    pub(super) fn without_quit(&self, mut l: Vec<RunningGame>) -> Vec<RunningGame> {
        let all = self.quits.all.borrow();
        l.retain(|g| !all.iter().any(|q| q.is_it(g)));
        l
    }

    pub(super) fn quit_there(&self) -> bool {
        !self.quits.all.borrow().is_empty()
    }

    /// Some of them still have processes.
    pub(super) fn quit_goes_on(&self) -> bool {
        self.quits.all.borrow().iter().any(|q| q.gone.is_none())
    }

    pub(super) fn is_quit(&self, key: &str) -> bool {
        self.quits.all.borrow().iter().any(|q| q.is_key(key))
    }

    /// The games that have processes: nobody may touch their files. Those that run, and those that are being ended.
    pub(super) fn keys_there(&self) -> Vec<String> {
        let mut keys = self.running_keys();
        let all = self.quits.all.borrow();
        let ending = all.iter().filter(|q| q.gone.is_none());
        keys.extend(ending.filter_map(|q| running_key(&q.game)));
        keys
    }

    pub(super) fn lutris_at_work(&self, key: &str) {
        self.quits.lutris.borrow_mut().push(key.to_owned());
    }

    /// The Lutris that was asked for this game has ended. Was that the one of a game that was quit?
    pub(super) fn quit_lutris(self: &Rc<Live>, key: &str) -> bool {
        self.quits.lutris.borrow_mut().retain(|k| k != key);
        let is_quit = self.is_quit(key);
        if is_quit {
            self.library_after_lutris();
            self.quit_look();
        }
        is_quit
    }
}

#[cfg(test)]
#[path = "quit_tests.rs"]
mod tests;
