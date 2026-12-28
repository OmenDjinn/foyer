//! What the radial overlay shows, as a state machine with no Wayland and no Slint in it: closed, open (fading in
//! for 80 ms), or fired (the chosen slice flashes for 120 ms, then it closes). Time is a parameter, so the tests
//! step it by hand. SPDX-License-Identifier: GPL-3.0-only

use super::proto::{Menu, Msg};
use std::time::{Duration, Instant};

/// The fade-in of an opening menu.
pub const FADE_IN: Duration = Duration::from_millis(80);
/// How long the chosen slice flashes before the menu goes.
pub const FLASH: Duration = Duration::from_millis(120);
/// The animation's frame step (about 60 Hz).
pub const STEP: Duration = Duration::from_millis(16);

/// What the host has to do after a message or a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Nothing changed.
    None,
    /// A menu was opened (or replaced): map the surface for it.
    Show,
    /// Something to draw changed.
    Redraw,
    /// The menu is over: unmap.
    Hide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Closed,
    Open {
        since: Instant,
    },
    /// slice `i` was chosen at `at`
    Fired {
        at: Instant,
        i: usize,
    },
}

/// The menu on show.
pub struct Model {
    phase: Phase,
    menu: Option<Menu>,
    output: Option<String>,
    sel: Option<usize>,
    /// the first frame of the fade-in is still to come (the fade starts when it is drawn, not when the
    /// message came)
    fresh: bool,
}

impl Default for Model {
    fn default() -> Self {
        Model::new()
    }
}

impl Model {
    pub fn new() -> Model {
        Model {
            phase: Phase::Closed,
            menu: None,
            output: None,
            sel: None,
            fresh: false,
        }
    }

    /// A menu is mapped (open or flashing).
    pub fn is_shown(&self) -> bool {
        self.phase != Phase::Closed
    }

    /// The menu, while one is shown.
    pub fn menu(&self) -> Option<&Menu> {
        self.menu.as_ref().filter(|_| self.is_shown())
    }

    /// The connector the console asked for.
    pub fn output(&self) -> Option<&str> {
        self.output.as_deref()
    }

    /// The selected slice (still shown while the slice flashes).
    pub fn selected(&self) -> Option<usize> {
        self.sel
    }

    /// The chosen slice flashes.
    pub fn fired(&self) -> bool {
        matches!(self.phase, Phase::Fired { .. })
    }

    /// One message of the console.
    pub fn apply(&mut self, m: Msg, now: Instant) -> Effect {
        match m {
            Msg::Open { menu, output } => {
                let was = self.is_shown();
                self.sel = None;
                self.menu = Some(menu);
                self.output = output;
                if !was || self.fired() {
                    self.phase = Phase::Open { since: now };
                    self.fresh = true;
                }
                Effect::Show
            }
            Msg::Sel(i) => {
                let n = self.menu.as_ref().map_or(0, |m| m.labels.len());
                let i = i.map(usize::from).filter(|i| *i < n);
                if !matches!(self.phase, Phase::Open { .. }) || i == self.sel {
                    return Effect::None;
                }
                self.sel = i;
                Effect::Redraw
            }
            Msg::Fire(i) => {
                let n = self.menu.as_ref().map_or(0, |m| m.labels.len());
                match self.phase {
                    // a slice that is not there: the menu just closes
                    Phase::Open { .. } if usize::from(i) >= n => self.close(),
                    Phase::Open { .. } => {
                        self.sel = Some(usize::from(i));
                        self.phase = Phase::Fired {
                            at: now,
                            i: usize::from(i),
                        };
                        Effect::Redraw
                    }
                    _ => Effect::None,
                }
            }
            // a flash that has begun is let finish; the tick ends it
            Msg::Close => match self.phase {
                Phase::Fired { .. } | Phase::Closed => Effect::None,
                Phase::Open { .. } => self.close(),
            },
        }
    }

    /// The console's connection ended: whatever is shown goes at once (nobody is left to fire or close it).
    pub fn eof(&mut self) -> Effect {
        self.close()
    }

    fn close(&mut self) -> Effect {
        if self.phase == Phase::Closed {
            return Effect::None;
        }
        self.phase = Phase::Closed;
        self.menu = None;
        self.sel = None;
        self.fresh = false;
        Effect::Hide
    }

    /// Time passed: the flash ends, the fade steps.
    pub fn tick(&mut self, now: Instant) -> Effect {
        match self.phase {
            Phase::Fired { at, .. } if now.duration_since(at) >= FLASH => self.close(),
            Phase::Open { .. } if self.fading(now) => Effect::Redraw,
            _ => Effect::None,
        }
    }

    fn since(&self) -> Option<Instant> {
        match self.phase {
            Phase::Open { since } => Some(since),
            _ => None,
        }
    }

    fn fading(&self, now: Instant) -> bool {
        self.since()
            .is_some_and(|s| now.saturating_duration_since(s) < FADE_IN + STEP)
    }

    /// 0 to 1, the fade-in. A flashing menu is fully there.
    pub fn appear(&self, now: Instant) -> f32 {
        match self.phase {
            Phase::Closed => 0.0,
            Phase::Fired { .. } => 1.0,
            Phase::Open { since } => {
                let t = now.saturating_duration_since(since).as_secs_f32();
                (t / FADE_IN.as_secs_f32()).clamp(0.0, 1.0)
            }
        }
    }

    /// The first frame is drawn: the fade counts from here (the map takes a while; a fade that ran during it
    /// would never be seen).
    pub fn first_frame(&mut self, now: Instant) {
        if self.fresh {
            self.fresh = false;
            if let Phase::Open { since } = &mut self.phase {
                *since = now;
            }
        }
    }

    /// When the host has to wake for the animation, if one runs.
    pub fn wake_at(&self, now: Instant) -> Option<Instant> {
        match self.phase {
            Phase::Closed => None,
            Phase::Fired { at, .. } => Some(at + FLASH),
            Phase::Open { .. } if self.fresh => None,
            Phase::Open { .. } if self.fading(now) => Some(now + STEP),
            Phase::Open { .. } => None,
        }
    }
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
