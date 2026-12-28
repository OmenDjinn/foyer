//! Guide chords: Guide plus a partner button does an action (screenshot, volume, quit the game, turn the pad
//! off). The matcher is `lco_core::guide_chord`; this is the driver that feeds it the held set of the pad
//! reader and says what the host does. Pure, so that it is tested without a window. A hold action (the
//! controller off) runs when `Live::chord_timer` (`guide_chord::HOLD`) runs out while the chord is still held.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::guide_chord::{self as gc, ChordAction};
use lco_core::pad_combo::PadButton;
use lco_desktop::pad_actions::{self, SystemRunner};
pub(super) use lco_services::chords::*;

impl Live {
    /// Are the chords on (the setting, `true` unless it was turned off)?
    pub(super) fn chords_on(&self) -> bool {
        self.pads.chords_view().1
    }

    /// The held set changed: the chords, then the guide, then the actions. Called by `buttons_held`; returns
    /// true when a partner fired in this Guide hold (the overlay's press is then used up).
    pub(super) fn chords_step(self: &Rc<Live>, held: &BTreeSet<PadButton>) -> bool {
        let (table, on) = self.pads.chords_view();
        let plan = self
            .chords
            .borrow_mut()
            .step(held, &table, on, self.focused.get());
        // the attract mode and the intro take the buttons: nothing is opened or done while they show
        let busy = self.attract_on() || self.intro_on();
        if plan.open_guide && !busy {
            self.guide();
        }
        for a in plan.fire.into_iter().filter(|_| !busy) {
            self.chord_fire(a);
        }
        if plan.hold_stop {
            self.chord_timer.stop();
        }
        if plan.hold_start.is_some() && !busy {
            // the pad whose press made the chord: the one turned off, whatever is used in the second
            let pad = self.pads.last_pad();
            let me = Rc::downgrade(self);
            self.chord_timer
                .start(TimerMode::SingleShot, gc::HOLD, move || {
                    // the action is read back from the driver: None when the chord was let go in time (the
                    // borrow ends before the action runs)
                    let Some(h) = me.upgrade() else { return };
                    let due = h.chords.borrow_mut().hold_elapsed();
                    if let Some(a) = due {
                        h.chord_fire_on(a, pad.clone());
                    }
                });
        }
        plan.swallow
    }

    /// One action. The quit goes through the console's own question: the overlay takes no start page, so the
    /// console comes to the front first.
    fn chord_fire(self: &Rc<Live>, a: ChordAction) {
        self.chord_fire_on(a, self.pads.last_pad());
    }

    /// Runs `a` for `pad` (the pad the chord came from) off the UI thread and toasts the outcome. A clip, and a
    /// screenshot while the recorder runs, come from the recorder (Share): the files go where the guide's rows put
    /// them, and the game is not left.
    fn chord_fire_on(self: &Rc<Live>, a: ChordAction, pad: Option<lco_desktop::inputplumber::Pad>) {
        if a == ChordAction::QuitGame {
            self.chord_quit();
            return;
        }
        if a == ChordAction::SaveClip {
            self.share_quick(share::Quick::Clip);
            return;
        }
        if a == ChordAction::Screenshot && self.share_quick(share::Quick::Shot) {
            return;
        }
        let demo = self.trial || lco_desktop::fakes_required();
        std::thread::spawn(move || {
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_default();
            let p = pads::plumber(demo);
            let then = run_action(
                a,
                &SystemRunner,
                &*p,
                pad.as_ref(),
                &home,
                &pad_actions::stamp_now(),
            );
            post(move |h| match then {
                Then::Toast(Some(t)) => h.toast(&t),
                Then::Toast(None) => {}
                Then::Quit => h.chord_quit(),
                Then::SaveClip => {
                    h.share_quick(share::Quick::Clip);
                }
            });
        });
    }

    fn chord_quit(self: &Rc<Live>) {
        let Some((key, name)) = quit_target(&self.guide_facts()) else {
            self.toast("No game to quit");
            return;
        };
        if !self.focused.get() {
            self.to_console();
        }
        self.ask_stop_named(&key, &name);
    }
}

#[cfg(test)]
#[path = "chords_tests.rs"]
mod tests;
