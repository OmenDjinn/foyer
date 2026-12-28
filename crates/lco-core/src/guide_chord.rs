//! Guide button chords: Guide plus a partner button does something (screenshot, save what just
//! happened, volume, quit the game, turn the controller off) instead of opening the guide.
//!
//! Pure and std-only. The host (the console, in `Live::buttons_held`) turns the successive held
//! sets of `PadEvent::Buttons` into [`Ev`]s with [`edges`] and feeds them to [`on_event`]; this
//! module never reads a pad and never runs an action.
//!
//! # Rules
//!
//! * Chords off (`enabled == false`): Guide opens the guide at once, as without this module.
//! * Chords on: Guide DOWN only arms. A partner pressed while armed fires its action (a
//!   [`ChordAction::None`] partner fires nothing but still counts: it swallows the tap). Guide UP
//!   with no partner fired opens the guide; with one fired it does nothing. [`ChordState::consumed`]
//!   tells the host a partner fired during this hold, so it must not call the console on the 600 ms
//!   hold either.
//! * A partner pressed before Guide, or one that is held while Guide goes down, does not fire. A
//!   repeat of a partner that is already down does not fire twice. Two partners pressed one after
//!   the other both fire.
//! * A hold action ([`ChordAction::held`]: turning the controller off) does not fire on the press.
//!   The press gives [`Out::Hold`]: the host starts a timer of [`HOLD`] and runs the action when it
//!   runs out; the partner or Guide let go before that gives [`Out::Cancel`] and nothing is run.
//!   The press still counts as a chord (the tap is swallowed).
//!
//! # Deriving events from `PadEvent::Buttons`
//!
//! `PadEvent::Buttons` carries the whole held set (OR over every pad), there is no per-button
//! event. Keep the previous [`Held`] and on each `Buttons` event build the new one with
//! [`Held::from_pressed`] (Guide goes in as its first argument; call [`Held::press`] for each partner
//! in `down`, and for `lt`/`rt` if wanted), then `for ev in edges(prev, new) { on_event(&mut state, ev, &table, on) }`.
//! Order inside one change: Guide down, partner presses, partner releases, Guide up, so a Guide
//! that comes up in the same frame as a new partner still counts the partner.

/// A button that can be the partner of Guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[allow(missing_docs)]
pub enum ChordButton {
    A,
    B,
    X,
    Y,
    Lb,
    Rb,
    Up,
    Down,
    Left,
    Right,
    Start,
    Select,
}

impl ChordButton {
    /// Every partner button, in the order of the settings page.
    pub const ALL: [ChordButton; 12] = [
        ChordButton::A,
        ChordButton::B,
        ChordButton::X,
        ChordButton::Y,
        ChordButton::Lb,
        ChordButton::Rb,
        ChordButton::Up,
        ChordButton::Down,
        ChordButton::Left,
        ChordButton::Right,
        ChordButton::Start,
        ChordButton::Select,
    ];

    /// The name in `controllers.json`.
    pub fn token(self) -> &'static str {
        match self {
            ChordButton::A => "a",
            ChordButton::B => "b",
            ChordButton::X => "x",
            ChordButton::Y => "y",
            ChordButton::Lb => "lb",
            ChordButton::Rb => "rb",
            ChordButton::Up => "up",
            ChordButton::Down => "down",
            ChordButton::Left => "left",
            ChordButton::Right => "right",
            ChordButton::Start => "start",
            ChordButton::Select => "select",
        }
    }

    /// The button named by `token`, `None` for an unknown name.
    pub fn from_token(token: &str) -> Option<ChordButton> {
        ChordButton::ALL.into_iter().find(|b| b.token() == token)
    }

    /// The name on the settings page.
    pub fn label(self) -> &'static str {
        match self {
            ChordButton::A => "A",
            ChordButton::B => "B",
            ChordButton::X => "X",
            ChordButton::Y => "Y",
            ChordButton::Lb => "LB",
            ChordButton::Rb => "RB",
            ChordButton::Up => "D-pad Up",
            ChordButton::Down => "D-pad Down",
            ChordButton::Left => "D-pad Left",
            ChordButton::Right => "D-pad Right",
            ChordButton::Start => "Start",
            ChordButton::Select => "Select",
        }
    }

    /// The partner for a [`crate::pad_combo::PadButton`], `None` for buttons that cannot partner
    /// (Guide, triggers, stick clicks).
    pub fn from_pad_button(b: crate::pad_combo::PadButton) -> Option<ChordButton> {
        use crate::pad_combo::PadButton as P;
        Some(match b {
            P::A => ChordButton::A,
            P::B => ChordButton::B,
            P::X => ChordButton::X,
            P::Y => ChordButton::Y,
            P::Lb => ChordButton::Lb,
            P::Rb => ChordButton::Rb,
            P::Up => ChordButton::Up,
            P::Down => ChordButton::Down,
            P::Left => ChordButton::Left,
            P::Right => ChordButton::Right,
            P::Start => ChordButton::Start,
            P::Back => ChordButton::Select,
            _ => return None,
        })
    }

    fn bit(self) -> u16 {
        1 << (self as u16)
    }
}

/// How long Guide and the partner of a hold action ([`ChordAction::held`]) stay down before it runs: long
/// enough that a thumb that slips onto Y while Guide is held turns nothing off.
pub const HOLD: std::time::Duration = std::time::Duration::from_millis(1000);

/// What a chord does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum ChordAction {
    None,
    Screenshot,
    QuitGame,
    VolumeUp,
    VolumeDown,
    Mute,
    ControllerOff,
    /// Save the last seconds of the game from the recorder (Share), the length of the Captures setting.
    SaveClip,
}

impl ChordAction {
    /// Every action, in the order of the choice list.
    pub const ALL: [ChordAction; 8] = [
        ChordAction::None,
        ChordAction::Screenshot,
        ChordAction::SaveClip,
        ChordAction::QuitGame,
        ChordAction::VolumeUp,
        ChordAction::VolumeDown,
        ChordAction::Mute,
        ChordAction::ControllerOff,
    ];

    /// The name in `controllers.json`.
    pub fn token(self) -> &'static str {
        match self {
            ChordAction::None => "none",
            ChordAction::Screenshot => "screenshot",
            ChordAction::QuitGame => "quit_game",
            ChordAction::VolumeUp => "volume_up",
            ChordAction::VolumeDown => "volume_down",
            ChordAction::Mute => "mute",
            ChordAction::ControllerOff => "controller_off",
            ChordAction::SaveClip => "save_clip",
        }
    }

    /// The action named by `token`, `None` for an unknown name.
    pub fn from_token(token: &str) -> Option<ChordAction> {
        ChordAction::ALL.into_iter().find(|a| a.token() == token)
    }

    /// The name in the choice list.
    pub fn label(self) -> &'static str {
        match self {
            ChordAction::None => "Nothing",
            ChordAction::Screenshot => "Take screenshot",
            ChordAction::QuitGame => "Quit game (asks first)",
            ChordAction::VolumeUp => "Volume up",
            ChordAction::VolumeDown => "Volume down",
            ChordAction::Mute => "Mute / unmute",
            ChordAction::ControllerOff => "Turn off this controller (hold)",
            ChordAction::SaveClip => "Save what just happened",
        }
    }

    /// The action runs after Guide and the partner were held for [`HOLD`], not on the press.
    pub fn held(self) -> bool {
        self == ChordAction::ControllerOff
    }
}

/// One partner and what it does.
pub type ChordTable = Vec<(ChordButton, ChordAction)>;

/// The table of a user who changed nothing: RB screenshot, X saves what just happened, B quit game,
/// D-pad up and down the volume, Y turns the controller off, every other partner nothing. One entry
/// per partner, in [`ChordButton::ALL`] order.
pub fn default_table() -> ChordTable {
    ChordButton::ALL
        .into_iter()
        .map(|b| {
            let a = match b {
                ChordButton::Rb => ChordAction::Screenshot,
                ChordButton::X => ChordAction::SaveClip,
                ChordButton::B => ChordAction::QuitGame,
                ChordButton::Up => ChordAction::VolumeUp,
                ChordButton::Down => ChordAction::VolumeDown,
                ChordButton::Y => ChordAction::ControllerOff,
                _ => ChordAction::None,
            };
            (b, a)
        })
        .collect()
}

/// The table from the saved (button token, action token) pairs: the defaults, with every pair that
/// names two known tokens laid over them (the last pair of a button wins). An empty list gives the
/// defaults; unknown tokens are skipped. Always one entry per partner.
pub fn table_from_pairs(pairs: &[(String, String)]) -> ChordTable {
    let mut t = default_table();
    for (b, a) in pairs {
        if let (Some(b), Some(a)) = (ChordButton::from_token(b), ChordAction::from_token(a))
            && let Some(e) = t.iter_mut().find(|(x, _)| *x == b)
        {
            e.1 = a;
        }
    }
    t
}

/// What the table does for `b`.
pub fn action_for(table: &[(ChordButton, ChordAction)], b: ChordButton) -> ChordAction {
    table
        .iter()
        .rev()
        .find(|(x, _)| *x == b)
        .map(|(_, a)| *a)
        .unwrap_or(ChordAction::None)
}

/// One input edge for the matcher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ev {
    /// Guide went down.
    GuideDown,
    /// Guide came up.
    GuideUp,
    /// A partner button went down (`true`) or up (`false`). A repeat of `true` is harmless.
    Button(ChordButton, bool),
}

/// What the host does after an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Out {
    /// Nothing.
    None,
    /// Open (or close) the guide now.
    OpenGuide,
    /// Run this action.
    Fire(ChordAction),
    /// The partner of a hold action went down: start a timer of [`HOLD`] and run the action when it runs
    /// out, unless [`Out::Cancel`] comes first.
    Hold(ChordAction),
    /// The pending hold is off (its partner or Guide came up): stop the timer, run nothing.
    Cancel,
}

/// The matcher's memory. `Default` is "nothing held".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChordState {
    guide_down: bool,
    armed: bool,
    consumed: bool,
    held: u16,
    /// the partner of a hold action that is down and waits for its time
    pending: Option<ChordButton>,
}

impl ChordState {
    /// A partner fired (or swallowed the tap) during the current or last Guide hold. The host
    /// must not call the console on the 600 ms hold when this is true. Cleared by the next Guide
    /// down.
    pub fn consumed(&self) -> bool {
        self.consumed
    }

    /// Guide is down and waits for a partner or its release (chords on).
    pub fn armed(&self) -> bool {
        self.armed
    }

    /// The partner of a hold action is down with Guide and its time is not up yet.
    pub fn pending(&self) -> Option<ChordButton> {
        self.pending
    }

    /// The host's timer ran out: the pending hold is over, its action runs now. `None` when nothing
    /// was pending any more (it was cancelled, or ran already).
    pub fn hold_elapsed(&mut self) -> Option<ChordButton> {
        self.pending.take()
    }
}

/// Feed one edge. `enabled` is read now (the setting may change between events).
pub fn on_event(
    st: &mut ChordState,
    ev: Ev,
    table: &[(ChordButton, ChordAction)],
    enabled: bool,
) -> Out {
    match ev {
        Ev::GuideDown => {
            st.guide_down = true;
            st.consumed = false;
            st.pending = None;
            if enabled {
                st.armed = true;
                Out::None
            } else {
                st.armed = false;
                Out::OpenGuide
            }
        }
        Ev::GuideUp => {
            st.guide_down = false;
            let was = std::mem::replace(&mut st.armed, false);
            if st.pending.take().is_some() {
                Out::Cancel
            } else if was && !st.consumed {
                Out::OpenGuide
            } else {
                Out::None
            }
        }
        Ev::Button(b, down) => {
            let already = st.held & b.bit() != 0;
            if down {
                st.held |= b.bit();
            } else {
                st.held &= !b.bit();
            }
            if !down && st.pending == Some(b) {
                st.pending = None;
                return Out::Cancel;
            }
            if !down || already || !st.armed {
                return Out::None;
            }
            st.consumed = true;
            match action_for(table, b) {
                ChordAction::None => Out::None,
                a if a.held() => {
                    st.pending = Some(b);
                    Out::Hold(a)
                }
                a => Out::Fire(a),
            }
        }
    }
}

/// A held set as the matcher sees it: Guide and the partner buttons.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Held {
    guide: bool,
    buttons: u16,
}

impl Held {
    /// Nothing held.
    pub const NONE: Held = Held {
        guide: false,
        buttons: 0,
    };

    /// Mark a partner held.
    pub fn press(&mut self, b: ChordButton) {
        self.buttons |= b.bit();
    }

    /// The held set from a Guide flag and the partners held.
    pub fn from_pressed(guide: bool, down: impl IntoIterator<Item = ChordButton>) -> Held {
        let mut h = Held { guide, buttons: 0 };
        for b in down {
            h.press(b);
        }
        h
    }

    /// Guide is held.
    pub fn guide(&self) -> bool {
        self.guide
    }

    /// `b` is held.
    pub fn has(&self, b: ChordButton) -> bool {
        self.buttons & b.bit() != 0
    }
}

/// The edges between two successive held sets, in the order Guide down, partner presses (in
/// [`ChordButton::ALL`] order), partner releases, Guide up.
pub fn edges(prev: Held, new: Held) -> Vec<Ev> {
    let mut v = Vec::new();
    if new.guide && !prev.guide {
        v.push(Ev::GuideDown);
    }
    for b in ChordButton::ALL {
        if new.has(b) && !prev.has(b) {
            v.push(Ev::Button(b, true));
        }
    }
    for b in ChordButton::ALL {
        if !new.has(b) && prev.has(b) {
            v.push(Ev::Button(b, false));
        }
    }
    if !new.guide && prev.guide {
        v.push(Ev::GuideUp);
    }
    v
}

#[cfg(test)]
#[path = "guide_chord_tests.rs"]
mod tests;
