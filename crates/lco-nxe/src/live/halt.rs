//! The game while the guide or the console is in front of it: paused (SIGSTOP), muted or left
//! alone, as the Overlay options setting "While you are away" says. The rules and the work are in
//! [`lco_core::game_halt`]; this file tells it when. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::game_halt::{self, Mode};
pub(super) use lco_services::halt::*;
use std::sync::atomic::{AtomicU64, Ordering};

impl Live {
    /// The game is known to have been in front (the overlay opens, the console is asked for): from
    /// now on leaving it halts it.
    pub(super) fn halt_note_front(self: &Rc<Live>) {
        let game = self.halt_game();
        self.halt
            .gate
            .borrow_mut()
            .front(game.as_ref().map(|g| g.0.as_str()), Instant::now());
        self.halt.look.borrow_mut().leave(Instant::now());
        self.halt_sync();
    }

    /// Home goes down over the game: KWin is asked about the game's window now, so that its answer is there
    /// early. The pause of the guide or the console does not wait for it, a game that is closing goes on by it.
    pub(super) fn halt_look_ahead(self: &Rc<Live>) {
        if self.trial || self.halt_mode() != Mode::Pause {
            return;
        }
        let Some((u, mut r)) = self.halt_game() else {
            return;
        };
        r.sort_unstable();
        if self.halt.look.borrow_mut().ahead() {
            self.halt_ask(u, r);
        }
    }

    /// Run `f` once the game stands still and the recorder has its last picture (at once when nothing is on its way to
    /// that): what shows over the game waits for it, so that a clip shows nothing of the pause.
    pub(super) fn halt_then(self: &Rc<Live>, f: impl FnOnce(&Rc<Live>) + 'static) {
        let me = Rc::downgrade(self);
        self.halt.seam.then(move || {
            if let Some(h) = me.upgrade() {
                f(&h);
            }
        });
    }

    /// A stop or a resume goes to the worker now; [`Live::halt_done`] ends it, at the latest after [`SEAM_MAX`].
    fn halt_begin(self: &Rc<Live>) -> u64 {
        let id = self.halt.seam.begin();
        let me = Rc::downgrade(self);
        slint::Timer::single_shot(SEAM_MAX, move || {
            if let Some(h) = me.upgrade()
                && h.halt.seam.busy()
                && h.halt_done(id)
            {
                tracing::warn!("game halt: no word from the worker");
            }
        });
        id
    }

    /// The stop or resume `id` is done, and it was the last word: what is still to be said to the recorder (a game that
    /// was only muted, one without an answer) is said plainly, then what waited goes on.
    fn halt_done(self: &Rc<Live>, id: u64) -> bool {
        let newest = self.halt.seam.end(id);
        if newest {
            self.share_pause_sync();
            self.halt.seam.go_on();
        }
        newest
    }

    /// The console did not come to the front in time: it is no longer waited for.
    pub(super) fn halt_asked_over(self: &Rc<Live>) {
        self.halt.asked.set(false);
        self.halt_sync();
    }

    /// The name of the newest running game.
    fn halt_game_name(&self) -> Option<String> {
        self.running
            .borrow()
            .iter()
            .rev()
            .find(|g| g.is_running())
            .map(|g| g.name.clone())
            .filter(|n| !n.is_empty())
    }

    /// What happens to the running game: its own word if it has one, the setting otherwise.
    /// An app of the Apps channel (Brave) keeps playing unless its own row says otherwise, and is
    /// never paused: a browser stopped whole loses its connections and its sound stream, so Pause
    /// mutes it.
    pub(super) fn halt_mode(&self) -> Mode {
        // a friend plays along in it: it goes on for them, with its sound
        if self.friends_along() {
            return Mode::Keep;
        }
        let name = self.halt_game_name();
        let own = name.as_deref().and_then(|n| self.shared.while_away_for(n));
        let app = self
            .running
            .borrow()
            .iter()
            .rev()
            .find(|g| g.is_running())
            .is_some_and(|g| g.is_app());
        match (app, own) {
            (true, Some(Mode::Pause)) => Mode::Mute,
            (true, Some(m)) => m,
            (true, None) => Mode::Keep,
            (false, own) => own.unwrap_or_else(|| self.shared.while_away()),
        }
    }

    /// The newest running game: its uuid and the pids of its windows.
    fn halt_game(&self) -> Option<(String, Vec<u32>)> {
        self.running
            .borrow()
            .iter()
            .rev()
            .find(|g| g.is_running())
            .map(|g| {
                (
                    g.uuid.clone(),
                    game_halt::same_roots(
                        std::path::Path::new("/proc"),
                        &g.window_pids
                            .iter()
                            .filter(|p| **p > 0)
                            .map(|p| (*p as u32, g.starts.get(&(*p as u32)).copied().unwrap_or(0)))
                            .collect::<Vec<_>>(),
                    ),
                )
            })
    }

    /// Halt or let go of the game, whatever the state is now. Called wherever the focus, the overlay
    /// or the running games change.
    pub(super) fn halt_sync(self: &Rc<Live>) {
        let away = self.focused.get() || self.overlay_child() || self.halt.asked.get();
        if self.quit_goes_on() {
            // it stands still until it has ended: let go now it would be heard and seen once more
            return self.share_sync(away);
        }
        let game = self.halt_game();
        let mode = self.halt_mode();
        let halt = self.halt.gate.borrow_mut().update(
            game.as_ref().map(|g| g.0.as_str()),
            away,
            Instant::now(),
        );
        let halt = halt && mode != Mode::Keep;
        let want = match (&game, halt) {
            (Some((u, roots)), true) => {
                let mut r = roots.clone();
                r.sort_unstable();
                Some((u.clone(), mode, r))
            }
            _ => None,
        };
        // only a game that still has a window is paused: one that is closing has to end
        let want = match want {
            Some((u, Mode::Pause, r)) if !self.trial => {
                let next = self.halt.look.borrow_mut().next(&u, &r);
                match next {
                    Next::Pause => Some((u, Mode::Pause, r)),
                    Next::PauseAsk => {
                        self.halt_ask(u.clone(), r.clone());
                        Some((u, Mode::Pause, r))
                    }
                    Next::Leave => None,
                    // the front was lost without a word: what is there now is not the game's, so the recorder does
                    // not wait for the answer
                    Next::Ask => {
                        self.share_sync(away);
                        return self.halt_ask(u, r);
                    }
                    Next::Wait => return self.share_sync(away),
                }
            }
            want => {
                self.halt.look.borrow_mut().forget();
                want
            }
        };
        let same = *self.halt.applied.borrow() == want;
        if !same {
            tracing::info!("game halt: {want:?}");
            *self.halt.applied.borrow_mut() = want.clone();
        }
        let worker = if same || self.trial { None } else { halter() };
        // the recorder pauses exactly while the game is away, whatever the game itself is told to do: the plain word, not
        // the gate's (which waits out a short stay in front). A game that is only muted moves on under the overlay, so the
        // recorder is told first. But around a stop and at every way back the worker tells it, at the moments that leave no
        // trace in a clip: until that is done nothing else is said
        let muted = matches!(want, Some((_, Mode::Mute, _)));
        let id = (worker.is_some() && !muted).then(|| self.halt_begin());
        self.share_sync(away);
        let Some(h) = worker else {
            return;
        };
        let word = next_word();
        let done = move |_| {
            if let Some(id) = id {
                post(move |h| {
                    h.halt_done(id);
                });
            }
        };
        match (want, game) {
            (Some((_, m, _)), Some((_, roots))) => {
                let real = !self.trial && !lco_desktop::fakes_required();
                let still = real.then_some(move || stop_rumble(word));
                let done = after_pause(still, done);
                h.halt_then(roots, m, self.share_witness(), done);
                if m == Mode::Pause {
                    let me = Rc::downgrade(self);
                    slint::Timer::single_shot(LOOK_AGAIN, move || {
                        if let Some(h) = me.upgrade() {
                            h.halt_look_again();
                        }
                    });
                }
            }
            // back to the game
            (_, Some(_)) if !away => h.resume_then(self.share_witness(), done),
            // it goes on under the guide or the console (it is closing, or the setting was changed), or it is gone: the
            // recorder stays paused
            _ => h.resume_then(game_halt::no_witness(), done),
        }
    }

    /// Ask KWin whether the game `uuid` with the processes `roots` still has a window; the answer goes
    /// to [`Live::halt_sync`]. Without an answer the game counts as having one: paused, as asked for.
    fn halt_ask(self: &Rc<Live>, uuid: String, roots: Vec<u32>) {
        let appid = self
            .running
            .borrow()
            .iter()
            .rev()
            .find(|g| g.is_running())
            .and_then(|g| g.steam_appid);
        std::thread::spawn(move || {
            use lco_desktop::activate::KwinScript;
            let has = KwinScript::game_has_window(&roots, appid).unwrap_or_else(|e| {
                tracing::warn!("game halt: no word on the game's window: {e}");
                true
            });
            if !has {
                tracing::info!(
                    "game halt: the game has no window (it is closing), it is left alone"
                );
            }
            post(move |h| {
                let now = Instant::now();
                let waited = h.halt.look.borrow_mut().answered(uuid, roots, has, now);
                if waited {
                    h.halt_sync();
                }
            });
        });
    }

    /// A little after a pause: a window that was closing just then is gone by now, and the game has to
    /// go on to end.
    fn halt_look_again(self: &Rc<Live>) {
        let applied = self.halt.applied.borrow().clone();
        if let Some((u, Mode::Pause, r)) = applied
            && self.halt.look.borrow_mut().again()
        {
            self.halt_ask(u, r);
        }
    }

    /// The row of Settings: what happens to the game, and the one in use.
    pub(super) fn away_choices(&self) -> (Vec<(String, String)>, usize) {
        let now = self.shared.while_away();
        (
            CHOICES
                .iter()
                .map(|(m, t)| (m.name().to_string(), t.to_string()))
                .collect(),
            CHOICES.iter().position(|c| c.0 == now).unwrap_or(0),
        )
    }

    pub(super) fn away_choose(self: &Rc<Live>, i: usize) {
        if let Some((m, _)) = CHOICES.get(i)
            && !self.shared.set_while_away(*m)
        {
            self.toast("It could not be saved.");
        }
        self.halt_sync();
    }

    /// The row of the running game: its name, "As above" and the three choices, and the one in use.
    /// `None`: no game runs.
    pub(super) fn away_game_choices(&self) -> Option<(String, Vec<(String, String)>, usize)> {
        let name = self.halt_game_name()?;
        let (l, at) = game_row(self.shared.while_away_for(&name));
        Some((name, l, at))
    }

    pub(super) fn away_game_choose(self: &Rc<Live>, i: usize) {
        let Some(name) = self.halt_game_name() else {
            return;
        };
        if let Some(m) = game_pick(i)
            && !self.shared.set_while_away_for(&name, m)
        {
            self.toast("It could not be saved.");
        }
        self.halt_sync();
    }
}

/// `done`, and after a stop that took effect `still` too: a stopped game cannot end the vibration it started.
/// `still` has a thread of its own, so that the worker and the recorder behind it are not kept waiting.
fn after_pause(
    still: Option<impl FnOnce() + Send + 'static>,
    done: impl FnOnce(Mode) + Send + 'static,
) -> impl FnOnce(Mode) + Send + 'static {
    move |used| {
        if used == Mode::Pause
            && let Some(still) = still
        {
            std::thread::spawn(still);
        }
        done(used);
    }
}

/// Goes up with every stop and resume the worker is told.
static WORDS: AtomicU64 = AtomicU64::new(0);

fn next_word() -> u64 {
    WORDS.fetch_add(1, Ordering::SeqCst) + 1
}

/// Whether the worker was told nothing after `word`: if it was, the game may run again.
fn is_last_word(word: u64) -> bool {
    WORDS.load(Ordering::SeqCst) == word
}

fn stop_rumble(word: u64) {
    let pads = lco_desktop::inputplumber::select();
    if let Err(e) = pads.stop_rumble(&|| is_last_word(word)) {
        tracing::warn!("game halt: the pads were not told to stop vibrating: {e}");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_running_games_own_word_wins_over_the_setting() {
        let src = include_str!("halt.rs");
        let at = src.find("fn halt_sync").unwrap();
        let end = src[at..].find("fn away_choices").unwrap();
        assert!(src[at..at + end].contains("self.halt_mode()"));
        assert!(!src[at..at + end].contains("shared.while_away()"));
    }

    #[test]
    fn a_pause_waits_for_the_word_on_the_games_window() {
        let src = include_str!("halt.rs");
        let at = src.find("fn halt_sync").unwrap();
        let body = &src[at..at + src[at..].find("fn halt_ask").unwrap()];
        let look = body.find(".next(&u, &r)").unwrap();
        assert!(look < body.find("h.halt_then(roots, m,").unwrap());
        assert!(body.contains("Next::Leave => None"));
        // a trial (the picture net) asks KWin nothing
        assert!(body.contains("Some((u, Mode::Pause, r)) if !self.trial"));
    }

    #[test]
    fn only_a_stop_that_took_effect_stills_the_pads() {
        use super::{Mode, after_pause};
        use std::sync::mpsc::channel;
        // an anti-cheat turns a wanted pause into a mute: the game runs on and ends its own vibration
        for used in [Mode::Pause, Mode::Mute, Mode::Keep] {
            let (still, stilled) = channel();
            let (end, ended) = channel();
            let still = move || still.send(()).unwrap();
            after_pause(Some(still), move |m| end.send(m).unwrap())(used);
            assert_eq!(ended.recv(), Ok(used));
            // the sender goes with the closure, so this does not wait for a word that never comes
            assert_eq!(stilled.recv().is_ok(), used == Mode::Pause);
        }
    }

    #[test]
    fn a_trial_and_the_fakes_still_no_pads_and_neither_does_a_resume() {
        let src = include_str!("halt.rs");
        let at = src.find("fn halt_sync").unwrap();
        let body = &src[at..at + src[at..].find("fn halt_ask").unwrap()];
        assert!(body.contains("!self.trial && !lco_desktop::fakes_required()"));
        assert!(body.contains("real.then_some(move || stop_rumble(word))"));
        // a resume is a word too, so it is counted before the two part
        assert!(body.find("next_word()").unwrap() < body.find("h.resume_then(").unwrap());
        let wrap = body.find("after_pause(").unwrap();
        assert!(wrap < body.find("h.halt_then(roots, m,").unwrap());
        assert_eq!(body.matches("after_pause(").count(), 1);
    }

    #[test]
    fn a_stop_of_the_vibration_is_late_once_the_worker_was_told_something_else() {
        use super::{is_last_word, next_word};
        let stop = next_word();
        assert!(is_last_word(stop));
        next_word();
        assert!(!is_last_word(stop));
    }

    #[test]
    fn a_failed_overlay_spawn_lets_the_game_go() {
        let ov = include_str!("overlay.rs");
        let at = ov.find("fn overlay_spawn").unwrap();
        let end = ov[at..].find("fn spawn_child").unwrap();
        assert!(ov[at..at + end].contains("halt_sync"));
    }

    #[test]
    fn the_wiring_is_at_the_moments_the_brief_names() {
        let ov = include_str!("overlay.rs");
        let body = |name: &str| {
            let at = ov.find(name).unwrap();
            let end = ov[at + 1..]
                .find("\n    fn ")
                .or(ov[at + 1..].find("\n    pub(super) fn "))
                .unwrap();
            &ov[at..at + 1 + end]
        };
        // the overlay opens over the game: halted at once, before the pads are switched, and shown only then
        let open = body("fn overlay_open_on");
        let stop = open.find("self.halt_note_front()").unwrap();
        assert!(open.find("overlay.child.set(true)").unwrap() < stop);
        assert!(stop < open.find("self.layout_reconcile_then(").unwrap());
        assert!(open.contains("h.halt_then(move |h| h.overlay_show(args))"));
        // it closes: the sync lets the game go or keeps it
        assert!(body("fn overlay_done").contains("halt_sync"));
        // the console asked for from the guide: still away before anything can let the game go
        let done = body("fn overlay_done");
        assert!(
            done.find("halt.asked.set(true)").unwrap() < done.find("layout_reconcile").unwrap()
        );
        assert!(body("fn overlay_exited").contains("halt_sync"));
        // the console is away before the front is noted, or the answer asked ahead is thrown away
        let con = body("pub(super) fn to_console");
        assert!(con.find("halt.asked.set(true)").unwrap() < con.find("halt_note_front").unwrap());
        // and it comes to the front once the game stands still
        assert!(con.find("halt_note_front").unwrap() < con.find("self.halt_then(").unwrap());
        assert!(!con.contains("bring_to_front"));
        assert!(body("fn raise_game_for").contains("halt.asked"));
        // the console's focus and the list of games
        assert!(include_str!("controller.rs").contains("self.halt_sync()"));
        assert!(include_str!("../live.rs").contains("self.halt_sync();"));
        // the end of the console and its start
        assert!(ov.contains("super::halt::thaw_at_exit()"));
        assert!(include_str!("../live.rs").contains("halt::start()"));
    }
}
