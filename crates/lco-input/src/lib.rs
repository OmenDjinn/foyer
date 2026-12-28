//! lco-input: gamepad input for lutris-console.
//!
//! SDL3 lives only in [`reader`]. Everything else ([`deadzone`], [`repeat`], [`nav`]) is
//! pure logic that is unit tested without a device. Output is a [`PadEvent`] stream on a
//! `std::sync::mpsc` channel.
//!
//! Safety rules: gamepad subsystem only, no video; the reader never writes to a device
//! (no rumble, LEDs, force feedback); SDL hints are set in code, not through the
//! environment, so launched games never inherit them.
#![warn(missing_docs)]

pub mod deadzone;
pub mod nav;
pub mod reader;
pub mod repeat;
pub mod rescan;
pub mod source;
pub mod translate;

/// A direction on the D-pad, the left stick, or the keyboard arrows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Dir {
    /// Up.
    Up,
    /// Down.
    Down,
    /// Left.
    Left,
    /// Right.
    Right,
}

/// Button glyph family for the hint bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GlyphFamily {
    /// Xbox-style (A/B/X/Y). Also used for unknown and Standard pads.
    Xbox,
    /// PlayStation-style (cross/circle/square/triangle).
    PlayStation,
    /// Nintendo-style (labels swapped).
    Nintendo,
}

/// What the input thread sends to the UI.
#[derive(Debug, Clone, PartialEq)]
pub enum PadEvent {
    /// A direction went down (D-pad, or the stick crossed the enter threshold).
    NavPress(Dir),
    /// The direction went up (D-pad, or the stick fell below the leave threshold).
    NavRelease(Dir),
    /// South button (A / cross).
    Accept,
    /// East button (B / circle).
    Back,
    /// Left shoulder.
    PageUp,
    /// Right shoulder.
    PageDown,
    /// West button (X / square): sort, favourite, backspace.
    Secondary,
    /// North button (Y / triangle): search.
    Search,
    /// Start / menu button, sent on release like [`PadEvent::Select`].
    Start,
    /// Select / Back / View button, sent when it is RELEASED after a short tap that was not part
    /// of a Select+Start chord (so a panic hold never also opens the Details key).
    Select,
    /// The raw down state of Select, Start and B changed (the OR over all pads). The router uses it for the panic
    /// chords (hold Select+Start 3 s: safe mode, hold B 1.5 s: close the top layer), which
    /// must not depend on the theme.
    Held {
        /// Select is down.
        select: bool,
        /// Start is down.
        start: bool,
        /// B (East) is down.
        back: bool,
    },
    /// The set of buttons held over every pad changed (the OR over the pads; the triggers count
    /// as held past [`translate::TRIGGER_ON`] until below [`translate::TRIGGER_OFF`]). Sent
    /// alongside the other events, for themes that need a button combination (the overlay button).
    Buttons {
        /// Held buttons, in the order of [`source::Btn::ALL`].
        down: Vec<source::Btn>,
        /// Left trigger is held.
        lt: bool,
        /// Right trigger is held.
        rt: bool,
    },
    /// Guide / Home button, a separate event: the console opens or closes its guide menu on it.
    Guide,
    /// Left trigger went past the press threshold (key `Home`: first item). One event per pull.
    TriggerLeft,
    /// Right trigger went past the press threshold (key `End`: last item). One event per pull.
    TriggerRight,
    /// Left stick click, L3 (key `F7`, free for themes).
    LeftStickClick,
    /// Right stick click, R3 (key `F8`, free for themes).
    RightStickClick,
    /// The right stick moved: `x` right-positive, `y` down-positive, each -1.0..=1.0 with a
    /// dead zone applied, so a stick at rest is exactly `0.0`. Sent on change; the value that
    /// brings the stick back to rest is sent too (parallax in themes, `Input.right-stick-x/y`).
    RightStick {
        /// Horizontal position.
        x: f32,
        /// Vertical position, down-positive.
        y: f32,
    },
    /// A pad appeared. Steam's virtual pad (28de:11ff) is filtered out before this.
    PadAdded {
        /// Name SDL reports.
        name: String,
        /// USB vendor id (0 if unknown).
        vid: u16,
        /// USB product id (0 if unknown).
        pid: u16,
        /// Glyph family derived from the real pad type.
        family: GlyphFamily,
    },
    /// A pad went away.
    PadRemoved,
}
