//! Guide chords: Guide plus a partner button does an action (screenshot, volume, quit the game, turn the pad
//! off). The matcher is `lco_core::guide_chord`; this is the driver that feeds it the held set of the pad
//! reader and says what the host does. Pure, so that it is tested without a window. A hold action (the
//! controller off) runs when `Live::chord_timer` (`guide_chord::HOLD`) runs out while the chord is still held.
//! SPDX-License-Identifier: GPL-3.0-only

use lco_core::guide_chord::{self as gc, ChordAction, ChordButton, ChordState, Held, Out};
use lco_core::pad_combo::PadButton;
use lco_desktop::pad_actions::{self, Outcome};
use std::collections::BTreeSet;
use std::path::Path;

/// What the host does after one event of the held set.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// Open (or close) the guide now: Guide was let go with no partner, and the console was in front when it went down.
    pub open_guide: bool,
    /// The actions to run, in order.
    pub fire: Vec<ChordAction>,
    /// A partner fired in this Guide hold: the 600 ms hold must not raise the console and the tap must not open the overlay.
    pub swallow: bool,
    /// The partner of a hold action went down: start the hold timer; `Driver::hold_elapsed` says what to run.
    pub hold_start: Option<ChordAction>,
    /// The pending hold was let go before its time: stop the timer.
    pub hold_stop: bool,
}

/// The memory of the driver between two events.
#[derive(Default)]
pub struct Driver {
    pub st: ChordState,
    pub prev: Held,
    /// the console was in front when Guide went down
    pub front_at_down: bool,
    /// the Guide press about to be seen woke attract mode or skipped the intro: it opens nothing
    pub woke: bool,
    /// the hold action whose partner is down with Guide, waiting for its time
    pub hold: Option<ChordAction>,
}

impl Driver {
    /// The held set changed. `enabled` is read now; `front`: the console window has the focus.
    pub fn step(
        &mut self,
        held: &BTreeSet<PadButton>,
        table: &gc::ChordTable,
        enabled: bool,
        front: bool,
    ) -> Plan {
        let now = Held::from_pressed(
            held.contains(&PadButton::Guide),
            held.iter()
                .copied()
                .filter_map(ChordButton::from_pad_button),
        );
        let mut plan = Plan::default();
        for ev in gc::edges(self.prev, now) {
            if ev == gc::Ev::GuideDown {
                self.front_at_down = front && !self.woke;
                self.woke = false;
                self.hold = None;
            }
            match gc::on_event(&mut self.st, ev, table, enabled) {
                // chords off: the Guide event of the pad opens the guide at once, as it always did
                Out::OpenGuide if enabled => plan.open_guide = self.front_at_down,
                Out::Fire(a) => plan.fire.push(a),
                Out::Hold(a) => {
                    self.hold = Some(a);
                    plan.hold_start = Some(a);
                }
                Out::Cancel => {
                    self.hold = None;
                    plan.hold_stop = true;
                }
                _ => {}
            }
        }
        self.prev = now;
        plan.swallow = enabled && now.guide() && self.st.consumed();
        plan
    }

    /// The Guide press that is coming (its `Buttons` event follows the `Guide` one) ended attract mode or
    /// the intro: letting it go must not open the guide.
    pub fn woke_by_guide(&mut self) {
        self.woke = true;
    }

    /// The hold timer ran out: the action to run now, `None` when the chord was let go in the meantime (or a
    /// pad went away). Runs it once.
    pub fn hold_elapsed(&mut self) -> Option<ChordAction> {
        self.st.hold_elapsed()?;
        self.hold.take()
    }

    /// A pad went away: nothing is held any more.
    pub fn reset(&mut self) {
        *self = Driver::default();
    }
}

/// What a fired action needs the host to do itself.
#[derive(Debug, PartialEq, Eq)]
pub enum Then {
    /// done: show this toast (when there is one)
    Toast(Option<String>),
    /// the quit question for the running game
    Quit,
    /// a clip of the last seconds from the recorder (Share), the length of the Captures setting
    SaveClip,
}

/// Runs one action; `pad` is the controller the player used last.
pub fn run_action(
    a: ChordAction,
    runner: &dyn pad_actions::Runner,
    plumber: &dyn lco_desktop::inputplumber::Plumber,
    pad: Option<&lco_desktop::inputplumber::Pad>,
    home: &Path,
    stamp: &str,
) -> Then {
    let ctx = pad_actions::Ctx {
        runner,
        plumber,
        pad,
        home,
        stamp,
    };
    match pad_actions::execute(a, &ctx) {
        Outcome::Silent => Then::Toast(None),
        Outcome::Toast(t) => Then::Toast(Some(t)),
        Outcome::Host if a == ChordAction::SaveClip => Then::SaveClip,
        Outcome::Host => Then::Quit,
    }
}

#[cfg(test)]
#[path = "chords_tests.rs"]
mod tests;
