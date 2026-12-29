//! A launch that was called off (B on its page). Lutris has the game by then and cannot be told otherwise: it may be fetching what the game
//! needs, and a Lutris that is ended in the middle of that leaves halves behind. So it goes on, and what it starts is ended the moment it is
//! there. The console shows nothing of that: no running game, no way back out of one.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::lutris_probe::{LutrisProbe, ProcScan};
use lco_core::steam_bridge::{self as bridge, Answer};
use lco_core::stop::{ALREADY_STOPPING, StopOutcome, spawn_stop};

/// The time a game has to show up, as for any launch (`watch`)
const MAY_COME: Duration = Duration::from_secs(180);
/// The same while Lutris itself is still at work for it: it may be fetching a whole Wine
const MAY_COME_LATE: Duration = Duration::from_secs(30 * 60);
/// The game is gone: Lutris puts its things in order and ends.
const LUTRIS_ENDS: Duration = Duration::from_secs(15);
/// The same for a Lutris with a window, which goes on (it looks every two seconds), and for Steam
const OTHERS_END: Duration = Duration::from_secs(3);
/// How often somebody looks, so that no window of the game is seen, and for how long that often
const LOOK: Duration = Duration::from_millis(200);
const LOOK_LATER: Duration = Duration::from_secs(1);
const LOOK_FOR: Duration = Duration::from_secs(20);

/// The Lutris that was asked (for an app: the app itself)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// It is there.
    AtWork,
    /// It has ended, and somebody else has the game: a Lutris with a window, or Steam.
    HandedOver,
    /// It has ended, and nobody else has the game.
    Ended,
}

pub(super) struct CalledOff {
    key: String,
    /// Steam starts it.
    appid: Option<u32>,
    from: Instant,
    /// The last sign of it
    since: Instant,
    /// It has processes.
    there: bool,
    /// Steam is at work on it.
    busy: bool,
    /// The Steam action that was cancelled
    cancelled: Option<String>,
    /// The groups (by uuid) that were told to end
    ended: Vec<String>,
    lutris: Asked,
}

/// What a launch does about the same launch, called off a moment ago
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Again {
    /// There is none.
    New,
    /// That game is still on its way: it is the one that is wanted now.
    OnItsWay { lutris_ended: bool },
    /// It is being ended: Lutris is asked after that.
    Wait,
}

impl CalledOff {
    fn new(l: &Launching, lutris: Asked, now: Instant) -> CalledOff {
        CalledOff {
            key: l.key.clone(),
            appid: l.appid,
            from: now,
            since: now,
            there: false,
            busy: false,
            cancelled: None,
            ended: vec![],
            lutris,
        }
    }

    /// Takes what is its own out of `l`, and gives what can be ended now. (Before Steam has started the game there is nothing to end.)
    fn take(&mut self, l: &mut Vec<RunningGame>, now: Instant) -> Vec<RunningGame> {
        let own = l.extract_if(.., |g| running_key(g).as_ref() == Some(&self.key));
        let own: Vec<_> = own.collect();
        if self.there || !own.is_empty() {
            self.since = now;
        }
        self.there = !own.is_empty();
        let due = own
            .into_iter()
            .filter(|g| g.steam != Some(SteamPhase::Launching) && !self.ended.contains(&g.uuid));
        let due: Vec<_> = due.collect();
        self.ended.extend(due.iter().map(|g| g.uuid.clone()));
        due
    }

    /// The action of Steam that is to be cancelled, if it was not yet
    fn steam_says(&mut self, state: Option<&bridge::BridgeState>, now: Instant) -> Option<String> {
        let action = state.and_then(|s| {
            let mut actions = s.actions.iter();
            actions.find(|a| Some(a.appid) == self.appid && a.action == "LaunchApp")
        });
        if self.busy || action.is_some() {
            self.since = now;
        }
        self.busy = action.is_some();
        let id = &action?.id;
        if self.cancelled.as_ref() == Some(id) {
            return None;
        }
        self.cancelled = Some(id.clone());
        self.cancelled.clone()
    }

    /// Nothing of it is left, and nothing comes any more.
    fn is_over(&self, now: Instant) -> bool {
        let wait = match self.lutris {
            _ if self.there || self.busy => return false,
            Asked::Ended => return true,
            Asked::AtWork if !self.ended.is_empty() => LUTRIS_ENDS,
            _ if self.is_ended() => OTHERS_END,
            Asked::AtWork => MAY_COME_LATE,
            Asked::HandedOver => MAY_COME,
        };
        now.duration_since(self.since) >= wait
    }

    /// It was on its way no longer: its processes were ended, or Steam was told.
    fn is_ended(&self) -> bool {
        !self.ended.is_empty() || self.cancelled.is_some()
    }

    fn again(&self) -> Again {
        if self.is_ended() {
            Again::Wait
        } else {
            Again::OnItsWay {
                lutris_ended: self.lutris != Asked::AtWork,
            }
        }
    }

    /// The tracker's own pace is too slow for it.
    fn is_urgent(&self, now: Instant) -> bool {
        self.there || now.duration_since(self.from) < LOOK_FOR
    }
}

impl Live {
    /// `Session.cancel-launch`: the game is not wanted after all.
    pub(super) fn call_off(self: &Rc<Live>) {
        let launch = self.launching.take();
        self.put("Session", "splash", self.made("splash", &[]));
        let launch = launch.filter(Launching::can_call_off);
        if let Some(l) = &launch {
            self.call_off_launch(l);
        }
        self.film_look();
        // B on the splash: the page goes too (only when it is the one on top, so a back is not done twice)
        if self.top().route == "splash" {
            self.back_pressed();
        }
        // it ran already: it leaves the lists now that the user is back where they were
        if let Some(l) = &launch {
            self.look_at_tracked(&l.key);
        }
    }

    /// The launch leads to nothing from here on.
    pub(super) fn call_off_launch(self: &Rc<Live>, l: &Launching) {
        self.game_does_not_come(&l.key);
        self.pads_go_back(&l.key);
        if !l.asked {
            // Lutris never heard of it, or could not start it
            return;
        }
        tracing::info!("the launch of {} is called off", l.key);
        self.not_played(&l.key);
        self.saves_leave_out(&l.key);
        let lutris = if l.lutris_ended {
            self.asked_lutris_ended(l.appid.is_some(), Some(0))
        } else {
            Asked::AtWork
        };
        let mut all = self.called_off.borrow_mut();
        all.retain(|c| c.key != l.key);
        all.push(CalledOff::new(l, lutris, Instant::now()));
        drop(all);
        let me = Rc::downgrade(self);
        self.call_off_timer
            .start(TimerMode::Repeated, LOOK, move || {
                if let Some(h) = me.upgrade() {
                    h.called_off_look();
                }
            });
    }

    /// What an ended Lutris leaves
    fn asked_lutris_ended(&self, is_steam: bool, code: Option<i32>) -> Asked {
        let is_open = || !self.trial && ProcScan::new().lutris_open();
        let is_on_its_way = code == Some(0) && (is_steam || is_open());
        if is_on_its_way {
            Asked::HandedOver
        } else {
            Asked::Ended
        }
    }

    pub(super) fn is_called_off(&self, key: &str) -> bool {
        self.called_off.borrow().iter().any(|c| c.key == key)
    }

    /// The tracker's list without the launches that were called off. What there is of them ends.
    pub(super) fn without_called_off(self: &Rc<Live>, mut l: Vec<RunningGame>) -> Vec<RunningGame> {
        self.tracker_said.replace(l.clone());
        let now = Instant::now();
        let mut due = vec![];
        for c in self.called_off.borrow_mut().iter_mut() {
            due.extend(c.take(&mut l, now).into_iter().map(|g| (c.key.clone(), g)));
        }
        if self.trial {
            return l;
        }
        for (key, game) in due {
            let name = game.name.clone();
            tracing::info!("{name} was called off: it ends");
            let done = move |o| post(move |h: &Rc<Live>| h.called_off_stopped(&key, &name, &o));
            let _ = spawn_stop(game, Default::default(), done);
        }
        l
    }

    fn called_off_stopped(self: &Rc<Live>, key: &str, name: &str, o: &StopOutcome) {
        let is_ending = matches!(o, StopOutcome::Refused(why) if why == ALREADY_STOPPING);
        if o.ok() || is_ending {
            return self.poke();
        }
        // it goes on: then it is shown as what it is, a game that runs
        self.called_off.borrow_mut().retain(|c| c.key != key);
        self.toast(&o.toast(name));
        self.look_at_tracked(key);
    }

    /// What the tracker said last is looked at again if this game is in it.
    pub(super) fn look_at_tracked(self: &Rc<Live>, key: &str) {
        let is_in_it = |g: &RunningGame| running_key(g).as_deref() == Some(key);
        if self.tracker_said.borrow().iter().any(is_in_it) {
            self.tracked_again();
        }
    }

    pub(super) fn poke(&self) {
        if let Some(t) = self.tracker.borrow().as_ref() {
            t.poke();
        }
    }

    /// Several times a second while there is one
    fn called_off_look(self: &Rc<Live>) {
        let now = Instant::now();
        let mut all = self.called_off.borrow_mut();
        if !self.trial && all.iter().any(|c| c.appid.is_some()) {
            let state = bridge::read_state(&self.steam.dir);
            let state = state.filter(|s| bridge::alive(s, bridge::now_ms()));
            for id in all
                .iter_mut()
                .filter_map(|c| c.steam_says(state.as_ref(), now))
            {
                match bridge::answer(&self.steam.dir, &id, Answer::Cancel) {
                    Ok(_) => tracing::info!("steam: the launch {id} is cancelled"),
                    Err(e) => tracing::warn!("steam: the launch {id} was not cancelled: {e}"),
                }
            }
        }
        let over: Vec<_> = all
            .extract_if(.., |c| c.is_over(now))
            .map(|c| c.key)
            .collect();
        let is_urgent = all.iter().any(|c| c.is_urgent(now));
        if all.is_empty() {
            self.call_off_timer.stop();
        } else if !is_urgent && self.call_off_timer.interval() != LOOK_LATER {
            self.call_off_timer.set_interval(LOOK_LATER);
        }
        drop(all);
        if is_urgent {
            self.poke();
        }
        for key in over {
            tracing::info!("nothing is left of the launch of {key}");
            self.not_played_until_now(&key);
            self.library_after_lutris();
            self.launch_goes_on(&key);
        }
    }

    /// The Lutris that was asked for this game has ended. Was that a launch that was called off?
    pub(super) fn called_off_lutris(self: &Rc<Live>, key: &str, code: Option<i32>) -> bool {
        let mut all = self.called_off.borrow_mut();
        let Some(c) = all.iter_mut().find(|c| c.key == key) else {
            return false;
        };
        c.lutris = self.asked_lutris_ended(c.appid.is_some(), code);
        drop(all);
        self.poke();
        self.called_off_look();
        true
    }

    /// The same game is launched: see [`Again`].
    pub(super) fn called_off_again(&self, key: &str) -> Again {
        let mut all = self.called_off.borrow_mut();
        let Some(i) = all.iter().position(|c| c.key == key) else {
            return Again::New;
        };
        let again = all[i].again();
        if again != Again::Wait {
            all.remove(i);
        }
        again
    }
}

#[cfg(test)]
#[path = "call_off_tests.rs"]
mod tests;
