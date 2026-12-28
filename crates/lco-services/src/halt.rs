//! The game while the guide or the console is in front of it: paused (SIGSTOP), muted or left
//! alone, as the Overlay options setting "While you are away" says. The rules and the work are in
//! [`lco_core::game_halt`]; this file tells it when. SPDX-License-Identifier: GPL-3.0-only

use lco_core::game_halt::{self, Gate, Halter, Mode};
use std::cell::{Cell, RefCell};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// The worker (any thread: the exit path of the console uses it too).
pub static HALTER: OnceLock<Option<Halter>> = OnceLock::new();

pub fn halter() -> Option<&'static Halter> {
    HALTER
        .get_or_init(|| {
            Halter::start(
                lco_core::guide::runtime_dir(),
                "/proc".into(),
                std::process::id(),
                true,
            )
        })
        .as_ref()
}

/// The choices of the setting, in the order of the row.
pub const CHOICES: [(Mode, &str); 3] = [
    (Mode::Pause, "Pause the game"),
    (Mode::Mute, "Mute the game"),
    (Mode::Keep, "Keep playing"),
];

/// The choices of one game's row: "As above" first, then the three; and the one in use.
pub fn game_row(own: Option<Mode>) -> (Vec<(String, String)>, usize) {
    let mut l = vec![("same".to_string(), "As above".to_string())];
    l.extend(
        CHOICES
            .iter()
            .map(|(m, t)| (m.name().to_string(), t.to_string())),
    );
    let at = own
        .and_then(|m| CHOICES.iter().position(|c| c.0 == m))
        .map_or(0, |i| i + 1);
    (l, at)
}

/// What choice `i` of that row asks for: `Some(None)` gives the game back to the setting, `None`
/// is no choice of the row.
pub fn game_pick(i: usize) -> Option<Option<Mode>> {
    match i {
        0 => Some(None),
        _ => CHOICES.get(i - 1).map(|c| Some(c.0)),
    }
}

/// How long after a pause KWin is asked once more whether the game still has its window: one that was
/// just closing at the first question is gone by then.
pub const LOOK_AGAIN: Duration = Duration::from_secs(1);

/// How long an answer that was asked for ahead ([`Look::ahead`]) counts.
pub const AHEAD: Duration = Duration::from_secs(2);

/// How long a stop or a resume of the worker is waited for at the most ([`Seam`]).
pub const SEAM_MAX: Duration = Duration::from_millis(1500);

/// A stop or a resume that is on its way in the worker, which has the recorder's ear meanwhile: until it is done the
/// console tells the recorder nothing of its own, and what would show over the game waits. Only the end of the newest
/// one counts.
#[derive(Default)]
pub struct Seam {
    count: Cell<u64>,
    open: Cell<bool>,
    waiting: RefCell<Vec<Box<dyn FnOnce()>>>,
}

impl Seam {
    /// A new one begins; the number is for [`Seam::end`].
    pub fn begin(&self) -> u64 {
        self.count.set(self.count.get() + 1);
        self.open.set(true);
        self.count.get()
    }

    /// The one with this number is done. True: it was the newest and nobody knew yet, so what waits may go on
    /// ([`Seam::go_on`]).
    pub fn end(&self, id: u64) -> bool {
        id == self.count.get() && self.open.replace(false)
    }

    /// Is one on its way?
    pub fn busy(&self) -> bool {
        self.open.get()
    }

    /// How many there were: what the recorder said of itself before the last one says nothing about now.
    pub fn count(&self) -> u64 {
        self.count.get()
    }

    /// Run `f` when none is on its way any more: at once, or by [`Seam::go_on`].
    pub fn then(&self, f: impl FnOnce() + 'static) {
        if self.busy() {
            self.waiting.borrow_mut().push(Box::new(f));
        } else {
            f();
        }
    }

    /// Run what waited, in the order it came (what begins a new one meanwhile makes the rest wait for that).
    pub fn go_on(&self) {
        let mut l = std::mem::take(&mut *self.waiting.borrow_mut()).into_iter();
        while let Some(f) = l.next() {
            f();
            if self.busy() {
                let mut rest: Vec<_> = l.collect();
                rest.append(&mut self.waiting.borrow_mut());
                *self.waiting.borrow_mut() = rest;
                return;
            }
        }
    }
}

/// What to do about a game that should be paused now, see [`Look::next`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// It has a window, or it was left on purpose a moment ago and KWin is asked already: pause it.
    Pause,
    /// It was left on purpose a moment ago: pause it now, and ask KWin all the same (one that is closing
    /// must go on).
    PauseAsk,
    /// It has none: it must not be stopped, and goes on if it was.
    Leave,
    /// Not known: ask KWin now.
    Ask,
    /// KWin is asked already: nothing changes until it has answered.
    Wait,
}

/// Does the game that should be paused still have a window? A game that closes loses its window first
/// and the console gets the focus back while the game's processes still end. Stopped then, they never
/// end and the game "runs" for good, so only a game with a window is paused. One question to KWin at
/// a time; an answer counts for this game with these processes, until the game is no longer away.
///
/// A game that was left on purpose ([`Look::leave`]) was in front just now and is paused before KWin has
/// answered: what is drawn over it waits for that. If it was closing all the same it goes on again at once.
#[derive(Debug, Default)]
pub struct Look {
    asking: bool,
    /// the game came back to the front while KWin was asked: that answer is not used
    stale: bool,
    /// KWin is asked ahead, and nothing waits for the answer yet
    early: bool,
    answer: Option<(String, Vec<u32>, bool)>,
    /// the game asked for ahead has a window: when that was said, and for which game
    kept: Option<(Instant, String, Vec<u32>)>,
    /// the game was left on purpose
    left: bool,
}

impl Look {
    /// The game `uuid` with the processes `roots` should be paused. After [`Next::Ask`] and
    /// [`Next::PauseAsk`] the caller asks and gives the answer to [`Look::answered`].
    pub fn next(&mut self, uuid: &str, roots: &[u32]) -> Next {
        match &self.answer {
            Some((u, r, true)) if u == uuid && r == roots => Next::Pause,
            Some((u, r, false)) if u == uuid && r == roots => Next::Leave,
            _ if self.asking => {
                // asked ahead or not, the answer counts now
                self.early = false;
                if self.left { Next::Pause } else { Next::Wait }
            }
            _ => {
                self.asking = true;
                if self.left { Next::PauseAsk } else { Next::Ask }
            }
        }
    }

    /// The game may be left in a moment (Home goes down): KWin can be asked now, so that the pause does
    /// not wait for it. True: the caller asks, as after [`Next::Ask`].
    pub fn ahead(&mut self) -> bool {
        if self.asking {
            return false;
        }
        self.asking = true;
        self.early = true;
        true
    }

    /// The game is left on purpose at `now` (the guide, the console asked for): what was asked ahead a
    /// moment ago counts. Only here: a game that closes loses the front too, and must be looked at anew.
    pub fn leave(&mut self, now: Instant) {
        self.left = true;
        if let Some((at, uuid, roots)) = self.kept.take()
            && now.saturating_duration_since(at) <= AHEAD
            && self.answer.is_none()
        {
            self.answer = Some((uuid, roots, true));
        }
    }

    /// KWin's answer for the game `uuid` with the processes `roots`, at `now`. True: something waits for it
    /// and the halt has to be synced; false: it was asked ahead and is kept for [`Look::leave`] (only a yes:
    /// a no is asked again when it counts).
    pub fn answered(
        &mut self,
        uuid: String,
        roots: Vec<u32>,
        has_window: bool,
        now: Instant,
    ) -> bool {
        self.asking = false;
        if std::mem::take(&mut self.early) {
            self.kept = has_window.then_some((now, uuid, roots));
            return false;
        }
        if !std::mem::take(&mut self.stale) {
            self.answer = Some((uuid, roots, has_window));
        }
        true
    }

    /// Ask once more although the answer is known (it still counts until the new one comes)? True:
    /// the caller asks, as after [`Next::Ask`].
    pub fn again(&mut self) -> bool {
        !std::mem::replace(&mut self.asking, true)
    }

    /// Nothing is to be paused now: the next time KWin is asked again.
    pub fn forget(&mut self) {
        self.answer = None;
        self.left = false;
        self.stale = self.asking && !self.early;
    }
}

/// What the console remembers about it.
#[derive(Default)]
pub struct Halt {
    pub gate: RefCell<Gate>,
    /// whether the game to pause still has a window
    pub look: RefCell<Look>,
    /// the game halted now and how
    pub applied: RefCell<Option<(String, Mode, Vec<u32>)>>,
    /// the console was asked for and the focus has not come yet: still away
    pub asked: Cell<bool>,
    /// the worker is stopping the game or letting it go
    pub seam: Seam,
}

/// Undo what an earlier run left (a crash) and see to it that a crash of this one undoes it too.
pub fn start() {
    let dir = lco_core::guide::runtime_dir();
    lco_core::game_halt::recover(&dir, std::path::Path::new("/proc"), true);
    game_halt::thaw_on_panic(dir);
}

/// The console ends: a halted game goes on.
pub fn thaw_at_exit() {
    if let Some(Some(h)) = HALTER.get() {
        h.quit(Duration::from_secs(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An answer somebody waits for.
    fn say(l: &mut Look, uuid: String, roots: Vec<u32>, has: bool) {
        assert!(l.answered(uuid, roots, has, Instant::now()));
    }

    #[test]
    fn the_row_has_the_three_choices_and_pause_first() {
        assert_eq!(CHOICES.map(|c| c.0), [Mode::Pause, Mode::Mute, Mode::Keep]);
        assert_eq!(CHOICES[0].1, "Pause the game");
        assert_eq!(CHOICES[1].1, "Mute the game");
        assert_eq!(CHOICES[2].1, "Keep playing");
    }

    #[test]
    fn a_games_own_row_starts_with_as_above_and_picks_back_what_it_shows() {
        let (l, at) = game_row(None);
        assert_eq!(l.len(), 4);
        assert_eq!((l[0].1.as_str(), at), ("As above", 0));
        assert_eq!(game_pick(0), Some(None));
        for (i, (m, t)) in CHOICES.iter().enumerate() {
            let (l, at) = game_row(Some(*m));
            assert_eq!((at, l[at].1.as_str()), (i + 1, *t));
            assert_eq!(game_pick(at), Some(Some(*m)));
        }
        assert_eq!(game_pick(4), None);
    }

    #[test]
    fn a_game_with_a_window_is_paused_after_one_question() {
        let mut l = Look::default();
        assert_eq!(l.next("g", &[1, 2]), Next::Ask);
        assert_eq!(l.next("g", &[1, 2]), Next::Wait, "one question at a time");
        say(&mut l, "g".into(), vec![1, 2], true);
        assert_eq!(l.next("g", &[1, 2]), Next::Pause);
        assert_eq!(
            l.next("g", &[1, 2]),
            Next::Pause,
            "and it is not asked again"
        );
    }

    #[test]
    fn a_game_that_closed_its_window_is_left_alone() {
        let mut l = Look::default();
        assert_eq!(l.next("g", &[1, 2, 3]), Next::Ask);
        say(&mut l, "g".into(), vec![1, 2, 3], false);
        assert_eq!(l.next("g", &[1, 2, 3]), Next::Leave);
        // its processes end one after the other: a new look, never a pause without one
        assert_eq!(l.next("g", &[1, 2]), Next::Ask);
        assert_eq!(l.next("g", &[1]), Next::Wait);
        say(&mut l, "g".into(), vec![1, 2], false);
        assert_eq!(l.next("g", &[1]), Next::Ask, "the answer was for others");
        say(&mut l, "g".into(), vec![1], false);
        assert_eq!(l.next("g", &[1]), Next::Leave);
        // a launcher that ends and leaves the game's window behind: paused as ever
        assert_eq!(l.next("g", &[1, 9]), Next::Ask);
        say(&mut l, "g".into(), vec![1, 9], true);
        assert_eq!(l.next("g", &[1, 9]), Next::Pause);
    }

    #[test]
    fn a_paused_game_that_loses_its_window_goes_on() {
        let mut l = Look::default();
        l.next("g", &[1]);
        say(&mut l, "g".into(), vec![1], true);
        assert!(l.again());
        assert!(!l.again(), "one question at a time");
        assert_eq!(l.next("g", &[1]), Next::Pause, "until the answer is there");
        say(&mut l, "g".into(), vec![1], false);
        assert_eq!(l.next("g", &[1]), Next::Leave);
    }

    #[test]
    fn an_answer_does_not_outlive_the_time_away() {
        let mut l = Look::default();
        l.next("g", &[1]);
        say(&mut l, "g".into(), vec![1], false);
        l.forget();
        assert_eq!(l.next("g", &[1]), Next::Ask);
        // back in front while KWin is asked, and away again: the late answer is not used
        l.forget();
        assert_eq!(l.next("g", &[1]), Next::Wait);
        say(&mut l, "g".into(), vec![1], false);
        assert_eq!(l.next("g", &[1]), Next::Ask);
        say(&mut l, "g".into(), vec![1], true);
        assert_eq!(l.next("g", &[1]), Next::Pause);
        // another game
        assert_eq!(l.next("h", &[1]), Next::Ask);
    }

    #[test]
    fn a_window_asked_for_ahead_pauses_at_once_when_the_game_is_left() {
        let t = Instant::now();
        let mut l = Look::default();
        assert!(l.ahead());
        assert!(!l.ahead(), "one question at a time");
        assert!(
            !l.answered("g".into(), vec![1, 2], true, t),
            "nothing waits"
        );
        // the game is played on in between: that takes nothing away
        l.forget();
        l.leave(t + AHEAD);
        assert_eq!(l.next("g", &[1, 2]), Next::Pause);
        // used once: the next time away is asked again
        l.forget();
        l.leave(t);
        assert_eq!(l.next("g", &[1, 2]), Next::PauseAsk);
    }

    #[test]
    fn an_answer_asked_for_ahead_counts_for_a_moment_and_only_for_leaving_on_purpose() {
        let t = Instant::now();
        let ready = || {
            let mut l = Look::default();
            assert!(l.ahead());
            assert!(!l.answered("g".into(), vec![1], true, t));
            l
        };
        // the front is lost without a word (the game closes): looked at anew
        assert_eq!(ready().next("g", &[1]), Next::Ask);
        // too old
        let mut l = ready();
        l.leave(t + AHEAD + Duration::from_millis(1));
        assert_eq!(l.next("g", &[1]), Next::PauseAsk);
        // its processes changed, or it is another game
        let mut l = ready();
        l.leave(t);
        assert_eq!(l.next("g", &[1, 2]), Next::PauseAsk);
        let mut l = ready();
        l.leave(t);
        assert_eq!(l.next("h", &[1]), Next::PauseAsk);
        // no window: asked again when it counts, never left alone on an old word
        let mut l = Look::default();
        assert!(l.ahead());
        assert!(!l.answered("g".into(), vec![1], false, t));
        l.leave(t);
        assert_eq!(l.next("g", &[1]), Next::PauseAsk);
    }

    #[test]
    fn a_pause_nobody_asked_for_waits_for_the_answer_asked_for_ahead() {
        let mut l = Look::default();
        assert!(l.ahead());
        assert_eq!(l.next("g", &[1]), Next::Wait);
        say(&mut l, "g".into(), vec![1], true);
        assert_eq!(l.next("g", &[1]), Next::Pause);
        // back in front before the answer: it is not used, as ever
        let mut l = Look::default();
        assert!(l.ahead());
        assert_eq!(l.next("g", &[1]), Next::Wait);
        l.forget();
        say(&mut l, "g".into(), vec![1], true);
        assert_eq!(l.next("g", &[1]), Next::Ask);
    }

    #[test]
    fn only_the_end_of_the_newest_step_counts_and_only_once() {
        let s = Seam::default();
        assert!(!s.busy());
        let a = s.begin();
        assert!(s.busy());
        let b = s.begin();
        assert!(!s.end(a), "a newer one is on its way");
        assert!(s.busy());
        assert!(s.end(b));
        assert!(!s.busy());
        assert!(!s.end(b), "its time limit comes after its end");
        assert_eq!(s.count(), 2);
    }

    #[test]
    fn what_shows_over_the_game_waits_until_it_stands_still() {
        use std::rc::Rc;
        let s = Rc::new(Seam::default());
        let seen = Rc::new(RefCell::new(Vec::new()));
        let note = |n: u32| {
            let seen = seen.clone();
            move || seen.borrow_mut().push(n)
        };
        s.then(note(1));
        assert_eq!(*seen.borrow(), [1], "nothing on its way: at once");
        let id = s.begin();
        s.then(note(2));
        // this one begins a step of its own (the console asked for from the guide)
        let (again, seen2) = (s.clone(), seen.clone());
        s.then(move || {
            seen2.borrow_mut().push(3);
            again.begin();
        });
        s.then(note(4));
        assert_eq!(*seen.borrow(), [1]);
        assert!(s.end(id));
        s.go_on();
        assert_eq!(
            *seen.borrow(),
            [1, 2, 3],
            "the last one waits for the new step"
        );
        assert!(s.end(id + 1));
        s.go_on();
        assert_eq!(*seen.borrow(), [1, 2, 3, 4]);
        s.go_on();
        assert_eq!(*seen.borrow(), [1, 2, 3, 4]);
    }

    #[test]
    fn a_game_left_on_purpose_is_paused_before_kwin_answers() {
        let now = Instant::now();
        let mut l = Look::default();
        // Home goes down, KWin is asked; the overlay opens before it has answered
        assert!(l.ahead());
        l.leave(now);
        assert_eq!(l.next("a", &[7]), Next::Pause);
        // the answer counts all the same: it is closing, so it goes on
        assert!(l.answered("a".into(), vec![7], false, now));
        assert_eq!(l.next("a", &[7]), Next::Leave);
        // back in the game, and once more, with nothing asked ahead
        l.forget();
        l.leave(now);
        assert_eq!(l.next("a", &[7]), Next::PauseAsk);
        assert_eq!(l.next("a", &[7]), Next::Pause, "asked already");
        assert!(l.answered("a".into(), vec![7], true, now));
        assert_eq!(l.next("a", &[7]), Next::Pause);
        // another process of it has the window now: it is still away on purpose
        assert_eq!(l.next("a", &[7, 8]), Next::PauseAsk);
        // back, and then the front is lost without a word: KWin first, as it may be closing
        l.forget();
        assert_eq!(l.next("a", &[7, 8]), Next::Wait);
        assert!(l.answered("a".into(), vec![7, 8], true, now));
        assert_eq!(
            l.next("a", &[7, 8]),
            Next::Ask,
            "an answer from before is not used"
        );
    }
}
