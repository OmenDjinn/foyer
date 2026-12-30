//! The web browser and YouTube run in Brave Origin since 0.2.3, in the regular Brave before. An update of Foyer changes no
//! package, so a PC that still has the regular Brave is asked about it: once by itself at Home, when somebody used the
//! apps, and whenever an app cannot start for it. The work is `lco_core::apps::swap`'s, in a terminal window.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::apps::swap::{self, State};
use lco_core::notices::Told;

pub(super) const ASK: &str = "brave-origin";

/// Not while the console still opens, and after what an update has to say itself.
const FIRST: u32 = 15;
/// The terminal window is looked after so long: somebody may have to find a password.
const LOOKS: Duration = Duration::from_secs(3600);

#[derive(Default)]
pub(super) struct BraveSwap {
    ticks: Cell<u32>,
    /// nothing (more) to ask by itself
    settled: Cell<bool>,
    /// what the question that is open is about: its buttons depend on it
    about: Cell<Option<State>>,
    /// the terminal window was opened then, for this
    open: Cell<Option<(Instant, State)>>,
    /// a test run looks at no program of the PC
    pub(super) pretend: Cell<State>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    Replace,
    Keep,
    No,
}

/// What each button of the question does, in their order; the last one changes nothing.
fn answers(s: State) -> &'static [(&'static str, Answer)] {
    match s {
        State { origin: true, .. } => &[
            ("Remove the old Brave", Answer::Replace),
            ("Not now", Answer::No),
        ],
        State { own: true, .. } => &[
            ("Replace Brave", Answer::Replace),
            ("Keep both", Answer::Keep),
            ("Not now", Answer::No),
        ],
        _ => &[("Replace Brave", Answer::Replace), ("Not now", Answer::No)],
    }
}

fn question(s: State) -> (&'static str, String) {
    const WINDOW: &str =
        "A window opens on the desktop and may ask for your password, so have a keyboard at hand.";
    if s.origin {
        return (
            "Remove the old Brave?",
            format!(
                "The web browser and YouTube now run in Brave Origin, which is here already. Foyer does not need the old Brave any more.\n\n{WINDOW}"
            ),
        );
    }
    // short enough for NXE's panel with three buttons: what the window asks for has to be read without scrolling
    let more = if s.own {
        "\n\nYou also use Brave yourself. Brave Origin does not show its bookmarks and passwords: keep both if you need them."
    } else {
        " You stay signed in to what you use in Foyer."
    };
    (
        "Foyer now uses Brave Origin",
        format!(
            "The web browser and YouTube need it. This installs Brave Origin and removes the old Brave.{more}\n\n{WINDOW}"
        ),
    )
}

/// Did the window do what it was opened for? The apps work as soon as Brave Origin is there; the old one goes after it.
fn done(before: State, now: State) -> bool {
    if before.origin { !now.old } else { now.origin }
}

impl Live {
    fn brave_state(&self) -> State {
        if self.trial {
            self.brave.pretend.get()
        } else {
            swap::state()
        }
    }

    /// Once a second.
    pub(super) fn brave_tick(self: &Rc<Live>) {
        let v = &self.brave;
        let t = v.ticks.get().saturating_add(1);
        v.ticks.set(t);
        if v.open.get().is_some() && t.is_multiple_of(2) {
            self.brave_look();
        }
        if v.settled.get() || t < FIRST || self.trial || !self.quiet_moment() {
            return;
        }
        if self.top().route != "home" || !self.top().page.is_empty() {
            return;
        }
        // the disk is asked once, at the first good moment
        v.settled.set(true);
        let s = self.brave_state();
        if s.asks() && !swap::was_asked() {
            if let Err(e) = swap::note_asked() {
                tracing::warn!("brave origin: not noted as asked: {e}");
            }
            self.brave_ask(s);
        }
    }

    /// An app was asked for. True: it cannot start for the old Brave, and the question about that is up instead.
    pub(super) fn brave_blocks(self: &Rc<Live>) -> bool {
        let s = self.brave_state();
        if s.blocks() {
            self.brave_ask(s);
        }
        s.blocks()
    }

    fn brave_ask(self: &Rc<Live>, s: State) {
        self.brave.about.set(Some(s));
        let (title, body) = question(s);
        let buttons: Vec<&str> = answers(s).iter().map(|a| a.0).collect();
        self.sound("open");
        self.updates_dialog(ASK, title, &body, &buttons);
    }

    /// The test pictures: the question as it is asked on such a PC.
    pub(crate) fn step_brave(self: &Rc<Live>, what: &str) {
        if self.trial {
            self.brave_ask(State {
                origin: what == "remove",
                old: true,
                own: what == "own",
                used: true,
            });
        }
    }

    pub(super) fn brave_answered(self: &Rc<Live>, i: i64) {
        let Some(s) = self.brave.about.take() else {
            return;
        };
        let answer = usize::try_from(i).ok().and_then(|i| answers(s).get(i));
        let keep = match answer {
            Some((_, Answer::Replace)) => false,
            Some((_, Answer::Keep)) => true,
            _ => return,
        };
        if self.trial {
            return;
        }
        match swap::start(keep) {
            Ok(()) => self.brave.open.set(Some((Instant::now(), s))),
            Err(e) => self.refuse(&e),
        }
    }

    /// The terminal window may still be at it. A terminal does not say when it is done, so the browsers are looked at.
    fn brave_look(self: &Rc<Live>) {
        let Some((since, before)) = self.brave.open.get() else {
            return;
        };
        let now = self.brave_state();
        if done(before, now) {
            self.brave.open.set(None);
            let t = if before.origin {
                "The old Brave is gone."
            } else {
                "Brave Origin is ready."
            };
            // Foyer's own file for the old one
            lco_core::browser::remove_old_host_manifest();
            // the tiles say no longer that it is missing
            self.channels();
            self.tell(t, Told::of("ok", "Web browser", t));
        } else if since.elapsed() > LOOKS {
            self.brave.open.set(None);
        }
    }
}

#[cfg(test)]
#[path = "brave_swap_tests.rs"]
mod tests;
