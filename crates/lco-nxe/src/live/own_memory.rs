//! The console's memory while something else has the screen, a game most of all: the host side of
//! `lco_core::own_memory`. When nobody has asked for the console for a while, its memory and the waiting overlay's go to
//! zram. The overlay's comes back when its button goes down, so that it opens from RAM when the button comes up; the
//! console's once the overlay shows, just before a hold shows the console, when the last game ends and when the pointer
//! comes over the window; on any other way it is read in with the focus. A chord in the middle of a game (Home and a
//! partner) brings back the overlay's alone.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::own_memory::{self as memory, Word};
use lco_core::pad_combo;

/// so long a game has the screen and nobody asked for the console or the overlay. What goes away for good is gone by
/// then (`heap.rs`, after 8 s)
const AFTER: Duration = Duration::from_secs(20);
/// the same behind any other window, an app of the Apps channel too: one goes back and forth between it and the console
const BEHIND: Duration = Duration::from_secs(120);
/// how often it is looked at again in the same stretch
const AGAIN: Duration = Duration::from_secs(300);
/// moved again when so much came back by itself since (bytes)
const GROWN: u64 = 32 << 20;
/// the console's memory comes back so long after the overlay was told to show: it has moved into place by then (0.56 s)
/// and draws nothing until somebody presses
const SHOWN: Duration = Duration::from_millis(700);
/// ... and so long before the hold of the overlay's button is through and shows the console: about twice what reading it
/// in takes, and most partners of a chord have come by then
const LEAD: Duration = Duration::from_millis(120);

/// What the look of every second says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    Nothing,
    /// the memory goes out
    Out,
    /// it went out a good while ago: has it grown?
    Again,
}

/// What the console keeps for this.
#[derive(Default)]
pub(super) struct OwnMemory {
    quiet: Cell<Quiet>,
    /// runs while a press of the overlay's button may become the hold that shows the console
    ahead: slint::Timer,
}

/// The time in which nobody asked for the console, pure so that it is tested without a window.
#[derive(Debug, Clone, Copy, Default)]
struct Quiet {
    since: Option<Instant>,
    /// the last [`Look::Out`] or [`Look::Again`]
    looked: Option<Instant>,
}

impl Quiet {
    /// `away`: something else has the screen and nobody asks for the console; `after`: [`AFTER`] or [`BEHIND`].
    fn look(&mut self, away: bool, now: Instant, after: Duration) -> Look {
        if !away {
            *self = Quiet::default();
            return Look::Nothing;
        }
        let since = *self.since.get_or_insert(now);
        let (due, look) = match self.looked {
            None => (since + after, Look::Out),
            Some(t) => (t + AGAIN, Look::Again),
        };
        if now < due {
            return Look::Nothing;
        }
        self.looked = Some(now);
        look
    }
}

impl Live {
    /// How long it has to be away. A trial stays where it is, unless a test says after how many seconds.
    fn memory_after(&self) -> Option<Duration> {
        if self.trial {
            let t = std::env::var("NXE_MEMORY_SECONDS").ok()?;
            return t.parse().ok().map(Duration::from_secs);
        }
        Some(if self.a_game_runs() { AFTER } else { BEHIND })
    }

    /// A game runs, not just an app of the Apps channel.
    pub(super) fn a_game_runs(&self) -> bool {
        self.running
            .borrow()
            .iter()
            .any(|g| g.is_running() && !g.is_app())
    }

    /// Once a second (from `watch`).
    pub(super) fn memory_tick(&self) {
        let Some(after) = self.memory_after() else {
            return;
        };
        // a press says in a moment what it is
        if self.overlay_pressed() {
            return;
        }
        let away = !self.focused.get() && !self.overlay_child();
        let mut quiet = self.own_memory.quiet.get();
        let look = quiet.look(away, Instant::now(), after);
        self.own_memory.quiet.set(quiet);
        if look == Look::Nothing {
            return;
        }
        if look == Look::Out || memory::grown(GROWN) {
            memory::move_out();
        }
        // said again now and then: a notice it showed took some of its memory back, or it is another one by now. Over an
        // app it stays: a click into a page opens it with no button before
        if self.a_game_runs() {
            self.overlay_word(Word::Rest);
        }
    }

    /// Another overlay waits now, or something else changed: the time until the memory goes out starts anew.
    pub(super) fn memory_anew(&self) {
        self.own_memory.quiet.take();
    }

    /// The overlay's button went down. A tap opens the overlay when it comes up: that one's memory (small) comes back
    /// now, and what the console reads for it is read once. When it is still down [`LEAD`] before the hold is through
    /// and no partner of a chord came, the console shows next: its memory comes back then, and not in every chord.
    pub(super) fn memory_ahead(self: &Rc<Live>) {
        self.overlay_word(Word::Wake);
        self.guide_rehearse();
        let me = Rc::downgrade(self);
        // the next press starts it anew: this one's never runs into that
        self.own_memory.ahead.start(
            slint::TimerMode::SingleShot,
            pad_combo::HOLD - LEAD,
            move || {
                if let Some(h) = me.upgrade()
                    && h.overlay_pressed()
                {
                    h.memory_back();
                }
            },
        );
    }

    /// The overlay was told to show: one may go on to the console from it, whose memory comes back once it is in place.
    /// Not when it was closed again meanwhile: the game goes on.
    pub(super) fn memory_soon(self: &Rc<Live>) {
        let me = Rc::downgrade(self);
        slint::Timer::single_shot(SHOWN, move || {
            if let Some(h) = me.upgrade()
                && h.overlay_child()
            {
                h.memory_back_calmly();
            }
        });
    }

    /// The console may be wanted next, and something else draws until then: its memory comes back without a rush.
    pub fn memory_back_calmly(&self) {
        if !self.focused.get() {
            self.memory_anew();
            memory::bring_back_calmly();
        }
    }

    /// The console or the overlay shows in a moment (or the console does already): their memory comes back now, and the
    /// time until it goes out starts anew.
    pub fn memory_back(&self) {
        self.memory_anew();
        // the smaller one first: it is the first to show
        self.overlay_word(Word::Wake);
        memory::bring_back();
    }
}

#[cfg(test)]
#[path = "own_memory_tests.rs"]
mod tests;
