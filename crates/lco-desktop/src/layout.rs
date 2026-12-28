//! Controller layouts: which pad button does what, per game and per player, plus the gyro settings.
//! Pure data and a file (`$XDG_CONFIG_HOME/lutris-console/layouts.json`); no D-Bus, no InputPlumber.
//! [`crate::layout_profile`] turns a [`PlayerLayout`] into an InputPlumber profile.
//!
//! File shape (version 1; version 2 only when a layout uses action sets, layers or virtual menus, version 3
//! when it presses a chord, version 4 when a named profile or a slot table exists, see
//! [`Layouts::version_needed`]):
//! ```json
//! { "version": 1,
//!   "global": { "default": <PlayerLayout>|null, "pads": { "<pad key>": <PlayerLayout> },
//!               "profiles": { "<id>": { "name": "Racing", "layout": <PlayerLayout> } },
//!               "slots": { "0": "default" | "g:<id>" } },
//!   "games":  { "<GameKey::stable_id()>": { "name": "Hades", "players": { "<pad key|slotN>": <PlayerLayout> },
//!               "profiles": { ... }, "slots": { "0": "default" | "g:<id>" | "p:<id>" } } } }
//! ```
//! * The game key is `GameKey::stable_id()` (`steam:1145360`, `lutris:<slug>`). `name` is for display only.
//! * The pad key is the controller's stable key (`vid:pid@uniq-or-phys`, `#2` for duplicates). `slotN` (N = the
//!   zero-based index in the current player order, as given to [`Layouts::resolve`]) is for a slot with no pad.
//! * Resolution is whole-entry, nothing merges: see [`Layouts::resolve_slot`] (and [`Layouts::resolve`], its
//!   old tail).
//! * `profiles` (global, and per game) are named layouts. `slots` say which profile a player slot uses (the
//!   zero-based index in the player order, `0` = Player 1), so a profile follows the slot when the order
//!   changes. Both are left out of the file while empty, so a file that uses neither stays as old builds wrote it.
//!   The slot values are strings: `default` (the Default profile, `global.default`), `g:<id>` (a global
//!   profile) and `p:<id>` (a profile of this game); anything else reads as `default`.
//!
//! Loading never fails: a missing file is empty, a file that does not parse is renamed to
//! `layouts.json.corrupt` (once, and only by a locked save; a plain load just reads it as empty) and the layouts start empty, a file of a newer `version` is kept
//! untouched and the value is [`Layouts::read_only`] (every save is refused). Unknown fields are ignored on
//! read and dropped on write. Read-modify-write goes through [`Layouts::save_locked`], which holds an
//! exclusive `flock` on `layouts.json.lock`, re-reads, lets the caller change the value and writes it atomically.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use lco_core::pad_combo::PadButton;
use serde::{Deserialize, Serialize};

/// The newest file version this build reads (the writer emits [`Layouts::version_needed`]: 1 unless sets, layers or menus are used, 3 when a chord is, 4 when a profile or a slot table exists).
pub const VERSION: u32 = 4;
/// Extra action sets per layout (the base set is not counted).
pub const MAX_SETS: usize = 8;
/// Layers per set (InputPlumber's stack holds 8; one slot for a menu, one spare).
pub const MAX_LAYERS: usize = 6;
/// Virtual menus per layout.
pub const MAX_MENUS: usize = 8;
/// Entries of one virtual menu (at most).
pub const MAX_ENTRIES: usize = 12;
/// Entries of one virtual menu (at least).
pub const MIN_ENTRIES: usize = 2;
/// Keys and buttons of one menu entry's chord.
pub const MAX_CHORD: usize = 4;

/// `serde(with = ...)` for [`PadButton`], which has no serde impls of its own: the `config.toml` names
/// (`a`, `lb`, `back`, `ls`, ...); reading also takes the aliases `PadButton::parse` knows.
pub mod padbtn {
    use super::PadButton;
    use serde::{Deserialize, Deserializer, Serializer};

    /// Writes the button's name.
    pub fn serialize<S: Serializer>(b: &PadButton, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(b.name())
    }

    /// Reads a button by name or alias.
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<PadButton, D::Error> {
        let s = String::deserialize(d)?;
        PadButton::parse(&s)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown pad button {s:?}")))
    }
}

/// What a button is turned into.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    /// Another pad button.
    Pad(#[serde(with = "padbtn")] PadButton),
    /// A keyboard key, by InputPlumber's capability name (`KeyW`, `KeySpace`, ...; see [`KEYS`]).
    Key(String),
    /// A mouse button.
    Mouse(MouseBtn),
    /// Nothing: the button is swallowed.
    None,
    /// Switch to another action set (its id, or `"base"`); a tap. Only in a set view, never inside a layer.
    Set(String),
    /// Activate a layer of the same set while the button is held (or toggle it). Never inside a layer.
    Layer {
        /// The layer's id.
        id: String,
        /// Hold or toggle (hold when missing in the file).
        #[serde(default)]
        mode: LayerMode,
    },
    /// Open a [`VirtualMenu`] (its id) while the button is held. Never inside a layer.
    Menu(String),
    /// Keys and mouse buttons pressed together by one pad button (2 to [`MAX_CHORD`] members, keys and
    /// mouse buttons only).
    Chord(Vec<Target>),
}

/// How a layer button works.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayerMode {
    /// Active while the button is held.
    #[default]
    Hold,
    /// Each press switches it on or off.
    Toggle,
}

/// Which stick steers a [`VirtualMenu`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MenuStick {
    /// The left stick.
    #[default]
    Left,
    /// The right stick (wobbles when gyro-to-stick is on).
    Right,
}

/// When a [`VirtualMenu`] fires its entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Activation {
    /// When the opener button is released.
    #[default]
    Release,
    /// On the South button (the opener release only closes).
    Click,
}

/// Sparse binds of a layer; whatever it does not set falls through to its set.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ActionLayer {
    /// `[a-z0-9_]{1,16}`, unique in the whole [`PlayerLayout`].
    pub id: String,
    /// 1..=24 characters.
    pub name: String,
    /// Button remaps (an identity remap means "plain button here").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buttons: Vec<Remap>,
    /// Left stick, or fall through.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<StickMode>,
    /// Right stick, or fall through.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<StickMode>,
}

/// An extra set: sparse overrides over the base (the [`PlayerLayout`] fields are the base set).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ActionSet {
    /// `s1`.. style id, unique, never `base`.
    pub id: String,
    /// 1..=24 characters.
    pub name: String,
    /// Button remaps over the base (an identity remap resets a base remap).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buttons: Vec<Remap>,
    /// Left stick, or the base's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<StickMode>,
    /// Right stick, or the base's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<StickMode>,
    /// Layers of this set.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<ActionLayer>,
}

/// One slice of a radial menu: a label and the keys/mouse buttons it presses together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MenuEntry {
    /// 1..=16 characters.
    pub label: String,
    /// `Key`/`Mouse` targets only, 1..=4, pressed together.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chord: Vec<Target>,
}

/// A radial menu opened by holding a button and chosen with a stick.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VirtualMenu {
    /// `[a-z0-9_]{1,16}`, unique.
    pub id: String,
    /// 1..=24 characters.
    pub name: String,
    /// The stick that picks.
    pub stick: MenuStick,
    /// When the entry fires.
    pub activation: Activation,
    /// 2..=12 entries; entry 0 on top, clockwise.
    pub entries: Vec<MenuEntry>,
    /// Stick near the centre selects nothing (cancel).
    pub center_cancel: bool,
    /// Deflection (0.2..=0.9) from which a slice is selected.
    pub select_deflection: f32,
    /// Fraction of the output's shorter side (0.2..=0.7).
    pub size: f32,
    /// 0.3..=1.0.
    pub opacity: f32,
}

impl Default for VirtualMenu {
    fn default() -> Self {
        VirtualMenu {
            id: String::new(),
            name: String::new(),
            stick: MenuStick::Left,
            activation: Activation::Release,
            entries: Vec::new(),
            center_cancel: true,
            select_deflection: 0.35,
            size: 0.4,
            opacity: 0.92,
        }
    }
}

/// A mouse button as the layouts name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[allow(missing_docs)]
pub enum MouseBtn {
    Left,
    Right,
    Middle,
    Side,
    Extra,
}

impl MouseBtn {
    /// The name InputPlumber's `MouseButton::from_str` takes (capability.rs:497: `Extra1` is its `Extra`,
    /// `Extra2` its `Side`).
    pub fn ip_name(self) -> &'static str {
        match self {
            MouseBtn::Left => "Left",
            MouseBtn::Right => "Right",
            MouseBtn::Middle => "Middle",
            MouseBtn::Side => "Extra2",
            MouseBtn::Extra => "Extra1",
        }
    }
}

/// One button remap: pressing `from` does `to`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Remap {
    /// The physical button.
    #[serde(with = "padbtn")]
    pub from: PadButton,
    /// What it does instead.
    pub to: Target,
}

fn dz() -> f32 {
    0.3
}
fn speed() -> u32 {
    800
}

/// What a stick does.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StickMode {
    /// Unchanged.
    #[default]
    Stick,
    /// Left and right stick trade places. Only valid on the left stick, with the right one unchanged.
    Swap,
    /// Four directions press four keys.
    Keys {
        /// Key for up.
        up: String,
        /// Key for down.
        down: String,
        /// Key for left.
        left: String,
        /// Key for right.
        right: String,
        /// Stick deflection (0..1) where a direction counts as pressed.
        #[serde(default = "dz")]
        deadzone: f32,
    },
    /// W, A, S, D.
    Wasd(f32),
    /// The arrow keys.
    Arrows(f32),
    /// The stick moves the mouse pointer.
    Mouse {
        /// Pointer speed at full deflection, pixels per second.
        #[serde(default = "speed")]
        speed_pps: u32,
    },
}

impl StickMode {
    /// Whether the pad's dead zone and outer limit for this stick reach InputPlumber's output. Keys carry their
    /// own dead zone, and the axis-to-mouse conversion ignores calibration, so only a plain or swapped stick has it.
    pub fn calibration_applies(&self) -> bool {
        matches!(self, StickMode::Stick | StickMode::Swap)
    }
}

/// What the gyro does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GyroMode {
    /// Nothing.
    #[default]
    Off,
    /// Moves the mouse pointer.
    Mouse,
    /// Offsets the right stick (needs the right stick unchanged).
    Stick,
}

/// When the gyro is active. The button is the pad button AFTER the layout's remaps (the one a game sees).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Gate {
    /// Always.
    #[default]
    Always,
    /// Only while the button is held.
    Hold(#[serde(with = "padbtn")] PadButton),
    /// A press switches it on and off.
    Toggle(#[serde(with = "padbtn")] PadButton),
}

/// Which rotation drives the aim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Space {
    /// The pad's own axes: turning the pad about its own up axis turns left/right.
    Local,
    /// Referred to gravity: turning left/right is a turn about the world's up axis however the pad is held.
    #[default]
    Player,
}

fn one_f() -> f32 {
    1.0
}
fn smooth() -> u32 {
    30
}
fn max_dps() -> f32 {
    360.0
}
fn stick_dz() -> f32 {
    0.05
}

/// Gyro aiming settings.
///
/// Units: in [`GyroMode::Mouse`] the pointer moves `sens * 10` pixels per degree of rotation (`sens_y`
/// replaces `sens` for the vertical axis); in [`GyroMode::Stick`] a rotation speed of `stick_max_dps`
/// degrees per second is the full stick deflection (scaled by `sens`), and `stick_deadzone` is the
/// deflection (0..1) added on top so a game's own stick dead zone is skipped. `smoothing_ms` is the length of
/// the averaging window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GyroCfg {
    /// Off, mouse or stick.
    pub mode: GyroMode,
    /// When it is active.
    pub enable: Gate,
    /// Which rotation.
    pub space: Space,
    /// Sensitivity (see the type docs). Default 1.0.
    pub sens: f32,
    /// Vertical sensitivity; `None` = same as `sens`.
    pub sens_y: Option<f32>,
    /// Smoothing window in milliseconds (0 = none). Default 30.
    pub smoothing_ms: u32,
    /// Flip left/right.
    pub invert_x: bool,
    /// Flip up/down.
    pub invert_y: bool,
    /// Stick mode: rotation speed (degrees per second) that is full deflection. Default 360.
    pub stick_max_dps: f32,
    /// Stick mode: dead zone skipped, 0..0.5. Default 0.05.
    pub stick_deadzone: f32,
}

impl Default for GyroCfg {
    fn default() -> Self {
        GyroCfg {
            mode: GyroMode::Off,
            enable: Gate::Always,
            space: Space::Player,
            sens: one_f(),
            sens_y: None,
            smoothing_ms: smooth(),
            invert_x: false,
            invert_y: false,
            stick_max_dps: max_dps(),
            stick_deadzone: stick_dz(),
        }
    }
}

/// The layout of one player (one pad).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerLayout {
    /// Button remaps, at most one per source.
    pub buttons: Vec<Remap>,
    /// Left stick.
    pub left: StickMode,
    /// Right stick.
    pub right: StickMode,
    /// Gyro, if configured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gyro: Option<GyroCfg>,
    /// Extra action sets (the fields above are the base set).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sets: Vec<ActionSet>,
    /// Layers of the base set.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<ActionLayer>,
    /// Virtual (radial) menus, shared by all sets.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub menus: Vec<VirtualMenu>,
}

/// The layouts that hold for every game.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Global {
    /// For pads with no entry of their own.
    pub default: Option<PlayerLayout>,
    /// Per pad key.
    pub pads: BTreeMap<String, PlayerLayout>,
    /// Per pad key: the Nintendo button order and the stick/trigger calibration. A pad with no entry has
    /// neither, and its profile is generated exactly as before these options existed.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub pad_opts: BTreeMap<String, PadOpts>,
    /// Named layouts every game can use, by id (version 4). Not written while empty.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub profiles: BTreeMap<String, Profile>,
    /// Which profile a player slot uses in every game that does not pin its own (version 4); slot 0 is
    /// Player 1. An absent slot uses the Default profile. Only `Global(id)` entries are kept (`Default` is the
    /// same as absent and a `Game` reference has no game to point into). Not written while empty.
    #[serde(
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "slots_de"
    )]
    pub slots: BTreeMap<u32, SlotRef>,
}

/// Per-pad options that apply in every state (console, overlay, in game) through the InputPlumber profile.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PadOpts {
    /// Swap A/B and X/Y (the Nintendo order): the physical button in the A position acts as B and so on.
    pub nintendo: bool,
    /// Stick and trigger calibration; `None` is the identity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deadzone: Option<Deadzone>,
    /// While a stick calibration measures the raw stick (that stick's zones dropped from the pad): the zones from
    /// before, the identity as `Deadzone::default()`. Foyer puts them back at its next start when it stopped before
    /// the calibration ended (the console's `calib.rs`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calibrating: Option<Deadzone>,
    /// Where each stick rests and how far it reaches, corrected by the patched InputPlumber before anything else
    /// sees the stick; `None` corrects nothing. An InputPlumber that cannot do it ignores this.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sticks: Option<StickCals>,
    /// The corrections from before, while `calibrating` is set (the stick being measured has none meanwhile).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calibrating_sticks: Option<StickCals>,
}

impl PadOpts {
    /// Nothing set: the same as having no entry.
    pub fn is_neutral(&self) -> bool {
        !self.nintendo
            && self.deadzone.as_ref().is_none_or(Deadzone::is_identity)
            && self.calibrating.is_none()
            && self.sticks.as_ref().is_none_or(StickCals::is_identity)
    }

    /// Every value into its range; a correction that corrects nothing is none.
    fn clamp(&mut self) {
        let sticks = |c: Option<StickCals>| c.map(StickCals::clamped).filter(|c| !c.is_identity());
        self.deadzone = self.deadzone.map(Deadzone::clamped);
        self.sticks = sticks(self.sticks);
        // only a measuring that was cut short has something to put back
        self.calibrating_sticks = self.calibrating.and(sticks(self.calibrating_sticks));
    }
}

/// What is wrong with one stick: where it rests and how far it goes from there each way, as fractions of the
/// full way (x grows to the right, y grows down). A stick that rests at 0 and reaches 1 every way needs nothing.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StickCal {
    /// Where it rests, left (-) to right (+).
    pub center_x: f32,
    /// Where it rests, up (-) to down (+).
    pub center_y: f32,
    /// How far it goes left from where it rests.
    pub left: f32,
    /// How far it goes right.
    pub right: f32,
    /// How far it goes up.
    pub up: f32,
    /// How far it goes down.
    pub down: f32,
}

impl Default for StickCal {
    fn default() -> Self {
        StickCal {
            center_x: 0.0,
            center_y: 0.0,
            left: 1.0,
            right: 1.0,
            up: 1.0,
            down: 1.0,
        }
    }
}

impl StickCal {
    /// The farthest off the middle a stick may rest and still be corrected.
    pub const CENTER_MAX: f32 = 0.3;
    /// The shortest way a stick may go to one side and still be corrected.
    pub const REACH_MIN: f32 = 0.5;
    /// The longest: a stick that rests off the middle goes farther than 1 to the other side.
    pub const REACH_MAX: f32 = 1.5;

    /// Every value into its range (non-finite values go back to the identity).
    pub fn clamped(self) -> StickCal {
        let c = |v: f32| sane(v, -Self::CENTER_MAX, Self::CENTER_MAX, 0.0);
        let r = |v: f32| sane(v, Self::REACH_MIN, Self::REACH_MAX, 1.0);
        StickCal {
            center_x: c(self.center_x),
            center_y: c(self.center_y),
            left: r(self.left),
            right: r(self.right),
            up: r(self.up),
            down: r(self.down),
        }
    }

    /// Does this correct nothing?
    pub fn is_identity(&self) -> bool {
        *self == StickCal::default()
    }
}

/// The corrections of a pad's two sticks; `None` is a stick that needs none.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StickCals {
    /// The left stick.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left: Option<StickCal>,
    /// The right stick.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right: Option<StickCal>,
}

impl StickCals {
    /// Every value into its range; a stick that needs nothing has no entry.
    pub fn clamped(self) -> StickCals {
        let one = |c: Option<StickCal>| c.map(StickCal::clamped).filter(|c| !c.is_identity());
        StickCals {
            left: one(self.left),
            right: one(self.right),
        }
    }

    /// Does this correct nothing?
    pub fn is_identity(&self) -> bool {
        let none = |c: &Option<StickCal>| c.as_ref().is_none_or(StickCal::is_identity);
        none(&self.left) && none(&self.right)
    }
}

/// Stick and trigger calibration as fractions: inner dead zone and outer limit per stick, and the lowest
/// trigger value that counts as pressed.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Deadzone {
    /// Left stick inner dead zone, 0.0 to [`Deadzone::INNER_MAX`].
    pub left_inner: f32,
    /// Left stick outer limit, [`Deadzone::OUTER_MIN`] to 1.0.
    pub left_outer: f32,
    /// Right stick inner dead zone.
    pub right_inner: f32,
    /// Right stick outer limit.
    pub right_outer: f32,
    /// Left trigger lowest value, 0.0 to [`Deadzone::TRIGGER_MAX`].
    pub lt_min: f32,
    /// Right trigger lowest value.
    pub rt_min: f32,
}

impl Default for Deadzone {
    fn default() -> Self {
        Deadzone {
            left_inner: 0.0,
            left_outer: 1.0,
            right_inner: 0.0,
            right_outer: 1.0,
            lt_min: 0.0,
            rt_min: 0.0,
        }
    }
}

impl Deadzone {
    /// Largest inner dead zone.
    pub const INNER_MAX: f32 = 0.4;
    /// Smallest outer limit.
    pub const OUTER_MIN: f32 = 0.6;
    /// Largest trigger lowest value.
    pub const TRIGGER_MAX: f32 = 0.3;
    /// The outer limit stays at least this far above the inner dead zone.
    pub const GAP: f32 = 0.2;

    /// Every value into its range (non-finite values go back to the identity) and the outer limit at least
    /// [`Deadzone::GAP`] above the inner dead zone.
    pub fn clamped(mut self) -> Deadzone {
        let d = Deadzone::default();
        let inner = |v: f32, def: f32| sane(v, 0.0, Self::INNER_MAX, def);
        let outer = |v: f32, def: f32| sane(v, Self::OUTER_MIN, 1.0, def);
        let trig = |v: f32, def: f32| sane(v, 0.0, Self::TRIGGER_MAX, def);
        self.left_inner = inner(self.left_inner, d.left_inner);
        self.right_inner = inner(self.right_inner, d.right_inner);
        self.left_outer = outer(self.left_outer, d.left_outer).max(self.left_inner + Self::GAP);
        self.right_outer = outer(self.right_outer, d.right_outer).max(self.right_inner + Self::GAP);
        self.lt_min = trig(self.lt_min, d.lt_min);
        self.rt_min = trig(self.rt_min, d.rt_min);
        self
    }

    /// Is this the identity (no profile fields needed)?
    pub fn is_identity(&self) -> bool {
        *self == Deadzone::default()
    }
}

impl Global {
    /// The options of a pad, if it has any that do something.
    pub fn opts_for(&self, pad_key: &str) -> Option<&PadOpts> {
        self.pad_opts.get(pad_key).filter(|o| !o.is_neutral())
    }

    /// Stores the options of a pad (the calibration clamped); a neutral value removes the entry.
    pub fn set_opts(&mut self, pad_key: &str, mut opts: PadOpts) {
        opts.clamp();
        if opts.is_neutral() {
            self.pad_opts.remove(pad_key);
        } else {
            self.pad_opts.insert(pad_key.to_string(), opts);
        }
    }
}

/// The layouts of one game.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GameLayouts {
    /// Display name (nothing reads it back as identity).
    pub name: String,
    /// Per pad key or `slotN`.
    pub players: BTreeMap<String, PlayerLayout>,
    /// This game's own named layouts, by id (version 4). Not written while empty.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub profiles: BTreeMap<String, Profile>,
    /// The slots this game pins to a profile (version 4). An absent slot inherits [`Global::slots`]; a present
    /// one wins over it, `Default` included. Not written while empty.
    #[serde(
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "slots_de"
    )]
    pub slots: BTreeMap<u32, SlotRef>,
    /// The game only knows Xbox controllers: while it runs, every PlayStation controller is one to it. Not written
    /// while off. A version that does not know it leaves it out when it writes the file.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub playstation_as_xbox: bool,
}

impl GameLayouts {
    /// Whether nothing is stored for the game (any more).
    fn is_empty(&self) -> bool {
        self.players.is_empty()
            && self.profiles.is_empty()
            && self.slots.is_empty()
            && !self.playstation_as_xbox
    }
}

/// A named layout (version 4): what a player slot can be pointed at.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    /// What the user called it (at most 24 characters).
    pub name: String,
    /// The layout itself, whole.
    pub layout: PlayerLayout,
}

/// What a player slot points at (version 4). In the file it is one string: `default`, `g:<id>` or `p:<id>`.
/// Reading never fails: a string that is none of those (or has an id that is not a [`valid_id`]) reads as
/// `Default`, so a hand-edited or newer file cannot make the whole file unreadable.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SlotRef {
    /// The Default profile (`global.default`; none = the stock layout).
    #[default]
    Default,
    /// A global profile, by id.
    Global(String),
    /// A profile of the game whose table this is in, by id.
    Game(String),
}

impl SlotRef {
    /// Reads the file form; anything unknown is `Default`.
    pub fn parse(s: &str) -> SlotRef {
        let s = s.trim();
        if let Some(id) = s.strip_prefix("g:").filter(|i| valid_id(i)) {
            SlotRef::Global(id.to_owned())
        } else if let Some(id) = s.strip_prefix("p:").filter(|i| valid_id(i)) {
            SlotRef::Game(id.to_owned())
        } else {
            SlotRef::Default
        }
    }

    /// Reads the file form strictly: `None` for anything that is not `default`, `g:<valid id>` or
    /// `p:<valid id>`. The slot tables use it to drop an entry they cannot read.
    pub fn try_parse(s: &str) -> Option<SlotRef> {
        let s = s.trim();
        if s == "default" {
            Some(SlotRef::Default)
        } else if s.starts_with("g:") || s.starts_with("p:") {
            Some(SlotRef::parse(s)).filter(|r| *r != SlotRef::Default)
        } else {
            None
        }
    }

    /// The file form: `default`, `g:<id>` or `p:<id>`.
    pub fn as_str(&self) -> String {
        match self {
            SlotRef::Default => "default".to_owned(),
            SlotRef::Global(id) => format!("g:{id}"),
            SlotRef::Game(id) => format!("p:{id}"),
        }
    }
}

impl Serialize for SlotRef {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.as_str())
    }
}

impl<'de> Deserialize<'de> for SlotRef {
    /// Any JSON value is accepted: a string is [`SlotRef::parse`]d, everything else is `Default`.
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<SlotRef, D::Error> {
        let v = serde_json::Value::deserialize(d)?;
        Ok(v.as_str().map(SlotRef::parse).unwrap_or_default())
    }
}

/// `deserialize_with` of the two slot tables: the keys are the slot numbers as strings; a key that is not a
/// number is dropped (a table must not make the file unreadable), and so is an entry whose value is not
/// `default`, `g:<valid id>` or `p:<valid id>`: an unreadable entry means "inherit", never a silent pin to
/// the Default profile.
fn slots_de<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<u32, SlotRef>, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    let mut out = BTreeMap::new();
    if let serde_json::Value::Object(m) = v {
        for (k, val) in m {
            // only the canonical form ("1", not "+1" or "01"), so two keys cannot collapse onto one slot
            if let Some(n) = k.parse::<u32>().ok().filter(|n| n.to_string() == k) {
                if let Some(r) = val.as_str().and_then(SlotRef::try_parse) {
                    out.insert(n, r);
                }
            }
        }
    }
    Ok(out)
}

/// Where a profile lives, for the ops that create, rename, delete or assign ([`Layouts::profile_new`] and
/// friends). Not written to the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    /// The profiles and the slot table every game shares.
    Global,
    /// One game's own profiles and slot table (`name` is its display name, kept when the entry is created).
    Game {
        /// `GameKey::stable_id()`.
        key: String,
        /// Display name.
        name: String,
    },
}

/// What a new profile starts as ([`Layouts::profile_new`]): a copy, never a link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Template {
    /// The Default profile (`global.default`, or an empty layout when it is the stock one).
    Default,
    /// A global profile, by id.
    Global(String),
    /// Another profile of a game, by game key and id.
    Game {
        /// `GameKey::stable_id()`.
        key: String,
        /// The profile's id.
        id: String,
    },
}

/// Where a slot's profile comes from, for [`SlotLabel`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotSource {
    /// The game does not pin this slot: it follows the global table.
    Inherit,
    /// The Default profile.
    Default,
    /// A global profile.
    Global,
    /// A profile of this game.
    Game,
}

/// What a slot row shows: the profile's name and where it comes from ([`Layouts::slot_label`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotLabel {
    /// `Default`, or the profile's name.
    pub name: String,
    /// Where the name comes from.
    pub source: SlotSource,
}

/// The whole file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layouts {
    /// File version.
    pub version: u32,
    /// Layouts for every game.
    pub global: Global,
    /// Layouts per game key.
    pub games: BTreeMap<String, GameLayouts>,
    /// The file is of a newer version: saves are refused.
    #[serde(skip)]
    pub read_only: bool,
    /// What loading repaired or dropped ([`Layouts::validate`] with no combo), for the log.
    #[serde(skip)]
    pub notes: Vec<String>,
}

impl Default for Layouts {
    fn default() -> Self {
        Layouts {
            version: 1,
            global: Global::default(),
            games: BTreeMap::new(),
            read_only: false,
            notes: Vec::new(),
        }
    }
}

/// The store key of a slot that has no pad: `slot<N>`.
pub fn slot_key(slot: usize) -> String {
    format!("slot{slot}")
}

impl Layouts {
    /// `$XDG_CONFIG_HOME/lutris-console/layouts.json` (a relative or missing XDG_CONFIG_HOME falls back to
    /// `~/.config`), like the controller choices file.
    pub fn default_path() -> Option<PathBuf> {
        let base = match std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from) {
            Some(p) if p.is_absolute() => p,
            _ => PathBuf::from(std::env::var_os("HOME").filter(|h| !h.is_empty())?).join(".config"),
        };
        Some(base.join("lutris-console").join("layouts.json"))
    }

    /// [`Layouts::load_from`] the default file; no home gives the empty value.
    pub fn load() -> Layouts {
        Self::default_path()
            .map(|p| Self::load_from(&p))
            .unwrap_or_default()
    }

    /// Reads the file. Never fails: see the module docs for the three odd cases.
    ///
    /// This never touches the file, so it needs no lock: a broken file reads as empty and stays where it is.
    /// It is moved aside to `.corrupt` only by [`Layouts::save_locked_at`], under the lock.
    pub fn load_from(path: &Path) -> Layouts {
        // an unreadable file reads as empty here, but is never written over (see save_locked_at)
        Self::read_file(path, false).unwrap_or_default()
    }

    /// `Err` only when the file exists and cannot be read as text (permissions, I/O, not UTF-8): the caller
    /// that writes must not go on, or it would replace a file it never saw. A missing file is empty.
    fn read_file(path: &Path, rename_broken: bool) -> io::Result<Layouts> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Layouts::default()),
            Err(e) => {
                tracing::warn!("{} cannot be read ({e}): not touched", path.display());
                return Err(e);
            }
        };
        let move_aside = |why: String| {
            if !rename_broken {
                tracing::warn!("{} is broken ({why}): starting empty", path.display());
                return Layouts::default();
            }
            // never replace an earlier backup: .corrupt, then .corrupt.1, .corrupt.2, ...
            let mut broken = path.with_extension("json.corrupt");
            let mut n = 0u32;
            while broken.exists() {
                n += 1;
                broken = path.with_extension(format!("json.corrupt.{n}"));
            }
            match std::fs::rename(path, &broken) {
                Ok(()) => tracing::warn!(
                    "{} is broken ({why}): kept as {}, starting empty",
                    path.display(),
                    broken.display()
                ),
                Err(r) => tracing::warn!(
                    "{} is broken ({why}) and could not be moved aside ({r}): starting empty",
                    path.display()
                ),
            }
            Layouts::default()
        };
        let v: serde_json::Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(e) => return Ok(move_aside(e.to_string())),
        };
        let version = v.get("version").and_then(|n| n.as_u64()).unwrap_or(1);
        if version > u64::from(VERSION) {
            tracing::warn!(
                "{} is version {version}, newer than {VERSION}: read only",
                path.display()
            );
            let mut l = serde_json::from_value::<Layouts>(v).unwrap_or_default();
            l.read_only = true;
            return Ok(l);
        }
        if !v.is_object() {
            return Ok(move_aside("not an object".into()));
        }
        match serde_json::from_value::<Layouts>(v) {
            Ok(mut l) => {
                l.notes = l.validate(&[]);
                l.version = l.version_needed();
                for n in &l.notes {
                    tracing::warn!("layouts: {n}");
                }
                Ok(l)
            }
            Err(e) => Ok(move_aside(e.to_string())),
        }
    }

    /// Writes the file atomically (temp file in the same folder, synced, then renamed; the temp file is removed
    /// when a step fails). Refused for a read-only value. Does NOT lock: use [`Layouts::save_locked_at`] to
    /// change what is on disk.
    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        if self.read_only {
            return Err(io::Error::other(
                "layouts file is of a newer version: not written",
            ));
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut out = self.clone();
        out.version = out.version_needed();
        let body = serde_json::to_string_pretty(&out)?;
        crate::atomic::atomic_write(path, body.as_bytes())
    }

    /// Takes the exclusive lock on `<path>.lock` (`layouts.json.lock`), re-reads the file, runs `f` on it, writes
    /// the result atomically and returns what `f` returned. Several processes (the console, the overlay) can call
    /// this at once without losing each other's entries. A read-only file gives an error before `f` runs.
    pub fn save_locked_at<R>(path: &Path, f: impl FnOnce(&mut Layouts) -> R) -> io::Result<R> {
        use std::os::fd::AsRawFd;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path.with_extension("json.lock"))?;
        loop {
            // SAFETY: a plain flock(2) on a file descriptor this function owns.
            if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } == 0 {
                break;
            }
            let e = io::Error::last_os_error();
            if e.kind() != io::ErrorKind::Interrupted {
                return Err(e);
            }
        }
        let mut l = Self::read_file(path, true)?;
        if l.read_only {
            return Err(io::Error::other(
                "layouts file is of a newer version: not written",
            ));
        }
        let r = f(&mut l);
        l.save_to(path)?;
        Ok(r)
        // `lock` closes here and releases the flock
    }

    /// [`Layouts::save_locked_at`] on the default file.
    pub fn save_locked<R>(f: impl FnOnce(&mut Layouts) -> R) -> io::Result<R> {
        let p =
            Self::default_path().ok_or_else(|| io::Error::other("no home or config directory"))?;
        Self::save_locked_at(&p, f)
    }

    /// The file version a writer must use: 4 when any profile or slot table exists, else 3 when any layout
    /// (profiles included) uses a chord, 2 when any uses sets, layers or menus, else 1 (so old builds keep
    /// reading files that do not need the new shapes; a build that does not know a version keeps the file
    /// read only).
    pub fn version_needed(&self) -> u32 {
        if self.uses_profiles() {
            return 4;
        }
        let mut sets = false;
        for l in self.all_layouts() {
            if l.uses_chords() {
                return 3;
            }
            sets |= l.uses_sets();
        }
        if sets { 2 } else { 1 }
    }

    /// Does the file hold a profile or a slot table, global or of a game?
    fn uses_profiles(&self) -> bool {
        !self.global.profiles.is_empty()
            || !self.global.slots.is_empty()
            || self
                .games
                .values()
                .any(|g| !g.profiles.is_empty() || !g.slots.is_empty())
    }

    /// The layout that holds for a pad, the first hit of:
    /// 1. `games[game].players[pad_key]`; 2. `games[game].players["slot<slot>"]` (a slot with no pad or a new pad);
    /// 3. the layout an app comes with ([`shipped`], `app:<id>` keys only);
    /// 4. `global.pads[pad_key]`; 5. `global.default`; 6. none. The first hit wins whole; nothing merges.
    ///
    /// `game_key` `None` (a game outside the library) skips steps 1 to 3.
    pub fn resolve(
        &self,
        game_key: Option<&str>,
        pad_key: &str,
        slot: usize,
    ) -> Option<&PlayerLayout> {
        if let Some(g) = game_key.and_then(|k| self.games.get(k)) {
            if let Some(p) = g.players.get(pad_key) {
                return Some(p);
            }
            if let Some(p) = g.players.get(&slot_key(slot)) {
                return Some(p);
            }
        }
        if let Some(p) = game_key.and_then(shipped) {
            return Some(p);
        }
        self.global
            .pads
            .get(pad_key)
            .or(self.global.default.as_ref())
    }

    /// The layout a player slot gets in a game: the first hit of
    /// 1. the game's slot table (`games[game].slots[slot]`): when the entry is there and its profile exists, that
    ///    profile wins and the chain stops (`Default` is a hit too: `global.default`, or none = stock, even when
    ///    the global table says otherwise); an entry whose profile is gone (deleted behind the file's back)
    ///    counts as absent;
    /// 2. the global slot table (`global.slots[slot]`): the same, but only a `Global(id)` is a hit;
    /// 3. the legacy tail, [`Layouts::resolve`] (`players[pad_key]`, `players["slot<slot>"]`, [`shipped`],
    ///    `global.pads[pad_key]`, `global.default`), which keeps files from before profiles working as they did.
    ///
    /// `game` `None` gives none: layouts only apply while a game is in front, and the callers decide that.
    /// `slot` is the index of the pad in the player order (what the caller's `state.pads` position is).
    pub fn resolve_slot(
        &self,
        game: Option<&str>,
        slot: u32,
        pad_key: &str,
    ) -> Option<&PlayerLayout> {
        let game = game?;
        let g = self.games.get(game);
        if let Some(hit) = g
            .and_then(|g| g.slots.get(&slot))
            .and_then(|r| self.deref(g, r))
        {
            return hit;
        }
        if let Some(hit) = self
            .global
            .slots
            .get(&slot)
            .filter(|r| matches!(r, SlotRef::Global(_)))
            .and_then(|r| self.deref(None, r))
        {
            return hit;
        }
        self.resolve(Some(game), pad_key, slot as usize)
    }

    /// What a slot reference points at, from the table of `game` (none for the global table): the outer `None`
    /// is a dangling reference (no such profile), the inner one is `Default` with no `global.default`.
    fn deref<'a>(
        &'a self,
        game: Option<&'a GameLayouts>,
        r: &SlotRef,
    ) -> Option<Option<&'a PlayerLayout>> {
        match r {
            SlotRef::Default => Some(self.global.default.as_ref()),
            SlotRef::Global(id) => self.global.profiles.get(id).map(|p| Some(&p.layout)),
            SlotRef::Game(id) => game?.profiles.get(id).map(|p| Some(&p.layout)),
        }
    }

    /// What the order row of a slot shows: the profile's name and where it comes from. With `game` `None` (or a
    /// game that does not pin the slot, or pins one that no longer exists) it is the global table's answer, the
    /// latter two marked [`SlotSource::Inherit`]. It does not look at the legacy per-pad entries.
    pub fn slot_label(&self, game: Option<&str>, slot: u32) -> SlotLabel {
        let global = || match self.global.slots.get(&slot) {
            Some(SlotRef::Global(id)) => match self.global.profiles.get(id) {
                Some(p) => (p.name.clone(), SlotSource::Global),
                None => ("Default".to_owned(), SlotSource::Default),
            },
            _ => ("Default".to_owned(), SlotSource::Default),
        };
        let g = game.and_then(|k| self.games.get(k));
        let pinned = g.and_then(|g| match g.slots.get(&slot)? {
            SlotRef::Default => Some(("Default".to_owned(), SlotSource::Default)),
            SlotRef::Global(id) => self
                .global
                .profiles
                .get(id)
                .map(|p| (p.name.clone(), SlotSource::Global)),
            SlotRef::Game(id) => g
                .profiles
                .get(id)
                .map(|p| (p.name.clone(), SlotSource::Game)),
        });
        match (game, pinned) {
            (_, Some((name, source))) => SlotLabel { name, source },
            (Some(_), None) => SlotLabel {
                name: global().0,
                source: SlotSource::Inherit,
            },
            (None, None) => {
                let (name, source) = global();
                SlotLabel { name, source }
            }
        }
    }

    /// The profiles of a scope; none for a game with no entry.
    fn profiles_in(&self, scope: &Scope) -> Option<&BTreeMap<String, Profile>> {
        match scope {
            Scope::Global => Some(&self.global.profiles),
            Scope::Game { key, .. } => self.games.get(key).map(|g| &g.profiles),
        }
    }

    /// A copy of the layout `template` names.
    fn template_layout(&self, template: &Template) -> Result<PlayerLayout, String> {
        match template {
            Template::Default => Ok(self.global.default.clone().unwrap_or_default()),
            Template::Global(id) => self
                .global
                .profiles
                .get(id)
                .map(|p| p.layout.clone())
                .ok_or_else(|| "That profile no longer exists.".to_owned()),
            Template::Game { key, id } => self
                .games
                .get(key)
                .and_then(|g| g.profiles.get(id))
                .map(|p| p.layout.clone())
                .ok_or_else(|| "That profile no longer exists.".to_owned()),
        }
    }

    /// Makes a profile in `scope` from a copy of `template` (none = the Default profile) and returns its id
    /// (`p<unix ms>`, bumped by one until it is free in that scope; always a [`valid_id`]). The name is cut to 24
    /// characters (empty = `Profile`). A game scope creates the game's entry when it has none.
    pub fn profile_new(
        &mut self,
        scope: &Scope,
        name: &str,
        template: Option<Template>,
    ) -> Result<String, String> {
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        self.profile_new_at(scope, name, template, ms)
    }

    /// [`Layouts::profile_new`] with the clock given (for tests, and for a host that makes the same profile in
    /// its cache and in the file and needs the same id in both).
    pub fn profile_new_at(
        &mut self,
        scope: &Scope,
        name: &str,
        template: Option<Template>,
        ms: u64,
    ) -> Result<String, String> {
        let layout = self.template_layout(&template.unwrap_or(Template::Default))?;
        let taken =
            |l: &Layouts, id: &str| l.profiles_in(scope).is_some_and(|m| m.contains_key(id));
        let mut n = ms;
        while taken(self, &format!("p{n}")) {
            n += 1;
        }
        let id = format!("p{n}");
        let profile = Profile {
            name: clip(name, 24, "Profile"),
            layout,
        };
        match scope {
            Scope::Global => self.global.profiles.insert(id.clone(), profile),
            Scope::Game { key, name } => {
                let g = self.games.entry(key.clone()).or_default();
                if !name.is_empty() {
                    g.name = name.clone();
                }
                g.profiles.insert(id.clone(), profile)
            }
        };
        Ok(id)
    }

    /// Renames a profile (the name is cut to 24 characters, empty = `Profile`).
    pub fn profile_rename(&mut self, scope: &Scope, id: &str, name: &str) -> Result<(), String> {
        let name = clip(name, 24, "Profile");
        match self.profile_mut(scope, id) {
            Some(p) => {
                p.name = name;
                Ok(())
            }
            None => Err("That profile no longer exists.".to_owned()),
        }
    }

    fn profile_mut(&mut self, scope: &Scope, id: &str) -> Option<&mut Profile> {
        match scope {
            Scope::Global => self.global.profiles.get_mut(id),
            Scope::Game { key, .. } => self.games.get_mut(key)?.profiles.get_mut(id),
        }
    }

    /// Deletes a profile and every slot entry that pointed at it (a global profile: the global table and every
    /// game's table; a game profile: that game's table), so those slots fall back to what they inherit. Returns
    /// the slots that lost their profile as (game key or `None` for the global table, slot), for the message the
    /// user sees. A game left with nothing is dropped.
    #[allow(clippy::type_complexity)]
    pub fn profile_delete(
        &mut self,
        scope: &Scope,
        id: &str,
    ) -> Result<Vec<(Option<String>, u32)>, String> {
        let mut gone = Vec::new();
        match scope {
            Scope::Global => {
                if self.global.profiles.remove(id).is_none() {
                    return Err("That profile no longer exists.".to_owned());
                }
                let want = SlotRef::Global(id.to_owned());
                self.global.slots.retain(|n, r| {
                    let hit = *r == want;
                    if hit {
                        gone.push((None, *n));
                    }
                    !hit
                });
                for (k, g) in self.games.iter_mut() {
                    g.slots.retain(|n, r| {
                        let hit = *r == want;
                        if hit {
                            gone.push((Some(k.clone()), *n));
                        }
                        !hit
                    });
                }
            }
            Scope::Game { key, .. } => {
                let Some(g) = self.games.get_mut(key) else {
                    return Err("That profile no longer exists.".to_owned());
                };
                if g.profiles.remove(id).is_none() {
                    return Err("That profile no longer exists.".to_owned());
                }
                let want = SlotRef::Game(id.to_owned());
                g.slots.retain(|n, r| {
                    let hit = *r == want;
                    if hit {
                        gone.push((Some(key.clone()), *n));
                    }
                    !hit
                });
            }
        }
        self.prune_empty();
        Ok(gone)
    }

    /// Points a slot at a profile. In the global table `Default` removes the entry (it is the same as none) and
    /// a `Game` reference is refused; in a game's table every kind is allowed (`Default` pins the Default
    /// profile). A profile that does not exist is refused.
    pub fn slot_set(&mut self, scope: &Scope, slot: u32, r: SlotRef) -> Result<(), String> {
        let missing = || "That profile no longer exists.".to_owned();
        match scope {
            Scope::Global => match &r {
                SlotRef::Default => {
                    self.global.slots.remove(&slot);
                }
                SlotRef::Global(id) => {
                    if !self.global.profiles.contains_key(id) {
                        return Err(missing());
                    }
                    self.global.slots.insert(slot, r);
                }
                SlotRef::Game(_) => {
                    return Err(
                        "A layout of one game cannot be the setting for every game.".to_owned()
                    );
                }
            },
            Scope::Game { key, name } => {
                let ok = match &r {
                    SlotRef::Default => true,
                    SlotRef::Global(id) => self.global.profiles.contains_key(id),
                    SlotRef::Game(id) => self
                        .games
                        .get(key)
                        .is_some_and(|g| g.profiles.contains_key(id)),
                };
                if !ok {
                    return Err(missing());
                }
                let g = self.games.entry(key.clone()).or_default();
                if !name.is_empty() {
                    g.name = name.clone();
                }
                g.slots.insert(slot, r);
            }
        }
        Ok(())
    }

    /// Takes a game's pin off a slot, so it follows the global table again. `Ok(true)` when there was one; a
    /// game left with nothing is dropped.
    pub fn slot_clear(&mut self, game_key: &str, slot: u32) -> Result<bool, String> {
        let Some(g) = self.games.get_mut(game_key) else {
            return Ok(false);
        };
        let had = g.slots.remove(&slot).is_some();
        self.prune_empty();
        Ok(had)
    }

    /// Puts the Default profile back to the stock layout (`global.default` = none). `Ok(true)` when it was set.
    pub fn default_reset(&mut self) -> Result<bool, String> {
        Ok(self.reset(None, None))
    }

    /// The layout of a profile, to edit in place.
    pub fn profile_layout_mut(&mut self, scope: &Scope, id: &str) -> Option<&mut PlayerLayout> {
        self.profile_mut(scope, id).map(|p| &mut p.layout)
    }

    /// The Default profile's layout, to edit in place (created empty when it was the stock one).
    pub fn default_layout_mut(&mut self) -> &mut PlayerLayout {
        self.global.default.get_or_insert_with(Default::default)
    }

    /// Every layout of the pre-profile shapes: the default, the per-pad ones and the per-game players. Profile
    /// layouts are left out on purpose: a file with any profile is version 4 before this scan runs
    /// ([`Layouts::version_needed`]), so the chord and sets checks never need them.
    fn all_layouts(&self) -> impl Iterator<Item = &PlayerLayout> {
        self.global
            .default
            .iter()
            .chain(self.global.pads.values())
            .chain(self.games.values().flat_map(|g| g.players.values()))
    }

    /// The global layout of a pad (steps 3 and 4 of [`Layouts::resolve`]).
    pub fn global_for(&self, pad_key: &str) -> Option<&PlayerLayout> {
        self.global
            .pads
            .get(pad_key)
            .or(self.global.default.as_ref())
    }

    /// The layout a pad usually gets: what [`Layouts::resolve_slot`] would give it in a game that pins nothing,
    /// so the console can warn about it outside any game (the calibration page's "this stick is the mouse"
    /// note). The global slot table first (a `Global(id)` whose profile exists; `Default` there is read as
    /// absent, as `resolve_slot` does), then the legacy per-pad entry, then `global.default`. None = the stock
    /// layout.
    pub fn usual_for(&self, slot: u32, pad_key: &str) -> Option<&PlayerLayout> {
        if let Some(hit) = self
            .global
            .slots
            .get(&slot)
            .filter(|r| matches!(r, SlotRef::Global(_)))
            .and_then(|r| self.deref(None, r))
        {
            return hit;
        }
        self.global_for(pad_key)
    }

    /// Sets (replaces) a game's entry under `store_key` (a pad key or `slotN`), creating the game; `name` is kept as display name.
    pub fn set_game_player(
        &mut self,
        game_key: &str,
        game_name: &str,
        store_key: &str,
        layout: PlayerLayout,
    ) {
        let g = self.games.entry(game_key.to_owned()).or_default();
        if !game_name.is_empty() {
            g.name = game_name.to_owned();
        }
        g.players.insert(store_key.to_owned(), layout);
    }

    /// "Copy from global": a deep copy of the global layout of `pad_key` (own entry, else the default) into
    /// `games[game].players[store_key]`. False when there is no global layout (nothing changes).
    pub fn copy_global_to_game(
        &mut self,
        game_key: &str,
        game_name: &str,
        pad_key: &str,
        store_key: &str,
    ) -> bool {
        let Some(l) = self.global_for(pad_key).cloned() else {
            return false;
        };
        self.set_game_player(game_key, game_name, store_key, l);
        true
    }

    /// "Use global": deletes the game's entry under `store_key`; a game left with nothing goes too. False if there was none.
    pub fn use_global(&mut self, game_key: &str, store_key: &str) -> bool {
        let Some(g) = self.games.get_mut(game_key) else {
            return false;
        };
        let had = g.players.remove(store_key).is_some();
        if g.is_empty() {
            self.games.remove(game_key);
        }
        had
    }

    /// Whether the game gets an Xbox controller for every PlayStation one ([`GameLayouts::playstation_as_xbox`]).
    pub fn is_playstation_as_xbox(&self, game_key: &str) -> bool {
        self.games
            .get(game_key)
            .is_some_and(|g| g.playstation_as_xbox)
    }

    /// Switches that; a game left with nothing is dropped.
    pub fn set_playstation_as_xbox(&mut self, game_key: &str, game_name: &str, on: bool) {
        let g = self.games.entry(game_key.to_owned()).or_default();
        if !game_name.is_empty() {
            g.name = game_name.to_owned();
        }
        g.playstation_as_xbox = on;
        self.prune_empty();
    }

    /// Back to nothing, at the level the arguments name: `(Some(game), Some(key))` = [`Layouts::use_global`];
    /// `(Some(game), None)` = [`Layouts::prune_game`]; `(None, Some(pad))` = delete `global.pads[pad]`;
    /// `(None, None)` = clear `global.default`. True if something was removed.
    pub fn reset(&mut self, game_key: Option<&str>, key: Option<&str>) -> bool {
        match (game_key, key) {
            (Some(g), Some(k)) => self.use_global(g, k),
            (Some(g), None) => self.prune_game(g),
            (None, Some(k)) => self.global.pads.remove(k).is_some(),
            (None, None) => self.global.default.take().is_some(),
        }
    }

    /// Deletes everything stored for a game. False if it had nothing.
    pub fn prune_game(&mut self, game_key: &str) -> bool {
        self.games.remove(game_key).is_some()
    }

    /// Deletes the games that have nothing stored any more.
    pub fn prune_empty(&mut self) {
        self.games.retain(|_, g| !g.is_empty());
    }

    /// [`PlayerLayout::validate`] on every layout; the warnings say where each came from.
    pub fn validate(&mut self, combo: &[PadButton]) -> Vec<String> {
        let mut out = Vec::new();
        let mut extra = Vec::new();
        let mut run = |what: String, l: &mut PlayerLayout| {
            out.extend(
                l.validate(combo)
                    .into_iter()
                    .map(|w| format!("{what}: {w}")),
            );
        };
        if let Some(l) = self.global.default.as_mut() {
            run("global default".into(), l);
        }
        for (k, l) in self.global.pads.iter_mut() {
            run(format!("global pad {k}"), l);
        }
        for o in self.global.pad_opts.values_mut() {
            o.clamp();
        }
        let before = self.global.profiles.len();
        self.global.profiles.retain(|id, _| valid_id(id));
        if self.global.profiles.len() != before {
            extra.push("global profiles: dropped a profile with an unusable id".to_owned());
        }
        // a slot entry whose profile is gone is dropped with it (it would read as inherit anyway)
        {
            let ids = &self.global.profiles;
            self.global
                .slots
                .retain(|_, r| !matches!(r, SlotRef::Global(id) if !ids.contains_key(id)));
        }
        for p in self.global.profiles.values_mut() {
            run(format!("global profile {}", p.name), &mut p.layout);
        }
        // a Default entry is the same as none, and a game profile means nothing in the global table
        let before = self.global.slots.len();
        self.global
            .slots
            .retain(|_, r| matches!(r, SlotRef::Global(_)));
        if self.global.slots.len() != before {
            extra.push("global slots: dropped an entry that is not a global profile".to_owned());
        }
        for (gk, g) in self.games.iter_mut() {
            let label = if g.name.is_empty() {
                gk.clone()
            } else {
                format!("{} ({gk})", g.name)
            };
            for (k, l) in g.players.iter_mut() {
                run(format!("{label} player {k}"), l);
            }
            let before = g.profiles.len();
            g.profiles.retain(|id, _| valid_id(id));
            if g.profiles.len() != before {
                extra.push(format!("{label}: dropped a profile with an unusable id"));
            }
            for p in g.profiles.values_mut() {
                run(format!("{label} profile {}", p.name), &mut p.layout);
            }
            // pins to a game profile that is gone (a Global pin may name a global profile: kept as is)
            let ids = &g.profiles;
            g.slots
                .retain(|_, r| !matches!(r, SlotRef::Game(id) if !ids.contains_key(id)));
        }
        out.extend(extra);
        out
    }
}

/// Is `name` a keyboard key InputPlumber accepts?
pub fn is_key(name: &str) -> bool {
    KEYS.contains(&name)
}

fn sane_dz(v: f32, default: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.05, 0.95)
    } else {
        default
    }
}

fn sane(v: f32, lo: f32, hi: f32, default: f32) -> f32 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        default
    }
}

/// Repairs one stick; pushes a warning when the mode had to go back to [`StickMode::Stick`].
fn fix_stick(m: &mut StickMode, what: &str, warns: &mut Vec<String>) {
    match m {
        StickMode::Stick | StickMode::Swap => {}
        StickMode::Keys {
            up,
            down,
            left,
            right,
            deadzone,
        } => {
            let bad = [&*up, &*down, &*left, &*right]
                .into_iter()
                .find(|k| !is_key(k))
                .cloned();
            match bad {
                Some(bad) => {
                    warns.push(format!("{what}: unknown key {bad:?}, stick left unchanged"));
                    *m = StickMode::Stick;
                }
                None => *deadzone = sane_dz(*deadzone, 0.3),
            }
        }
        StickMode::Wasd(d) | StickMode::Arrows(d) => *d = sane_dz(*d, 0.3),
        StickMode::Mouse { speed_pps } => *speed_pps = (*speed_pps).clamp(1, 20_000),
    }
}

impl PlayerLayout {
    /// The layout with the A/B and X/Y positions exchanged, for a pad with [`PadOpts::nintendo`]. Sources keep
    /// their position: a source with a remap of its own is left alone, every other face button gets a remap to
    /// its partner (B pressed does A), and every remap that targets a face button targets the partner instead.
    /// Remaps that end up doing nothing are dropped. Apply once, to the layout that is about to be generated.
    pub fn with_face_swap(&self) -> PlayerLayout {
        fn partner(b: PadButton) -> PadButton {
            match b {
                PadButton::A => PadButton::B,
                PadButton::B => PadButton::A,
                PadButton::X => PadButton::Y,
                PadButton::Y => PadButton::X,
                other => other,
            }
        }
        let mut out = self.clone();
        for r in out.buttons.iter_mut() {
            if let Target::Pad(t) = &r.to {
                r.to = Target::Pad(partner(*t));
            }
        }
        for p in [PadButton::A, PadButton::B, PadButton::X, PadButton::Y] {
            if !self.buttons.iter().any(|r| r.from == p) {
                out.buttons.push(Remap {
                    from: p,
                    to: Target::Pad(partner(p)),
                });
            }
        }
        out.buttons.retain(|r| r.to != Target::Pad(r.from));
        out
    }

    /// Drops what cannot work and repairs numbers; every drop is one warning (never an error):
    /// * one remap per source (a later one replaces an earlier one);
    /// * Guide is never a source; a combo button (the overlay's Home combo) is never a source, a `Pad` target or a gyro gate;
    /// * a remap onto itself does nothing and is dropped; a `Key` must be one of [`KEYS`];
    /// * the right stick cannot be `Swap`; the left one can only when the right one is unchanged; keys must exist;
    /// * gyro `Stick` mode needs the right stick unchanged; the gate button must be a button a game still sees:
    ///   not remapped away to a key/mouse/nothing, and not remapped to another button unless something is remapped onto it.
    ///   A layout whose gyro cannot work keeps the settings with mode `Off`.
    pub fn validate(&mut self, combo: &[PadButton]) -> Vec<String> {
        let mut w = Vec::new();
        // buttons
        self.buttons = fix_remaps(std::mem::take(&mut self.buttons), combo, "", false, &mut w);
        // sticks
        fix_stick(&mut self.right, "right stick", &mut w);
        if self.right == StickMode::Swap {
            w.push("right stick: swap is set on the left stick only".into());
            self.right = StickMode::Stick;
        }
        fix_stick(&mut self.left, "left stick", &mut w);
        if self.left == StickMode::Swap && self.right != StickMode::Stick {
            w.push("left stick: swap needs the right stick unchanged".into());
            self.left = StickMode::Stick;
        }
        // gyro
        let right_plain = self.right == StickMode::Stick;
        let buttons = self.buttons.clone();
        if let Some(g) = self.gyro.as_mut() {
            g.sens = sane(g.sens, 0.01, 100.0, 1.0);
            g.sens_y = g.sens_y.map(|v| sane(v, 0.01, 100.0, 1.0));
            g.smoothing_ms = g.smoothing_ms.min(500);
            g.stick_max_dps = sane(g.stick_max_dps, 30.0, 2000.0, 360.0);
            g.stick_deadzone = sane(g.stick_deadzone, 0.0, 0.5, 0.05);
            if g.mode == GyroMode::Stick && !right_plain {
                w.push(
                    "gyro: stick mode needs the right stick unchanged, gyro switched off".into(),
                );
                g.mode = GyroMode::Off;
            }
            if let Gate::Hold(b) | Gate::Toggle(b) = g.enable {
                let is_source = buttons.iter().any(|r| r.from == b);
                let produced = !is_source || buttons.iter().any(|r| r.to == Target::Pad(b));
                if combo.contains(&b) {
                    w.push(format!("gyro: {} is part of the overlay button combo and cannot enable it, gyro switched off", b.label()));
                    g.mode = GyroMode::Off;
                } else if !produced {
                    w.push(format!(
                        "gyro: {} is remapped away, nothing presses it, gyro switched off",
                        b.label()
                    ));
                    g.mode = GyroMode::Off;
                }
            }
        }
        self.validate_sets(combo, &mut w);
        w
    }
}

/// Cleans a remap list; every drop is one warning starting with `prefix`. `keep_identity`: an identity remap
/// (a button onto itself) stays in the list (sets and layers need it to say "plain button here"); otherwise
/// it removes an earlier remap of that source and vanishes.
fn fix_remaps(
    list: Vec<Remap>,
    combo: &[PadButton],
    prefix: &str,
    keep_identity: bool,
    w: &mut Vec<String>,
) -> Vec<Remap> {
    let mut kept: Vec<Remap> = Vec::new();
    for mut r in list {
        let name = r.from.label();
        if r.from == PadButton::Guide {
            w.push(format!(
                "{prefix}{name}: the Home button cannot be remapped"
            ));
            continue;
        }
        if combo.contains(&r.from) {
            w.push(format!(
                "{prefix}{name}: part of the overlay button combo, cannot be remapped"
            ));
            continue;
        }
        if let Target::Chord(members) = &mut r.to {
            if members.is_empty() {
                w.push(format!("{prefix}{name}: a chord with no keys"));
                continue;
            }
            if !members.iter().all(|m| match m {
                Target::Key(k) => is_key(k),
                Target::Mouse(_) => true,
                _ => false,
            }) {
                w.push(format!(
                    "{prefix}{name}: a chord holds only keys and mouse buttons"
                ));
                continue;
            }
            // Keep the first of each member: `dedup` alone only drops neighbours.
            let mut seen: Vec<Target> = Vec::new();
            members.retain(|m| {
                let fresh = !seen.contains(m);
                if fresh {
                    seen.push(m.clone());
                }
                fresh
            });
            if members.len() > MAX_CHORD {
                w.push(format!(
                    "{prefix}{name}: a chord holds at most {MAX_CHORD} keys, the rest dropped"
                ));
                members.truncate(MAX_CHORD);
            }
            if members.len() == 1 {
                r.to = members.remove(0);
            }
        }
        match &r.to {
            Target::Pad(t) if combo.contains(t) => {
                w.push(format!(
                    "{prefix}{name}: cannot become {}, part of the overlay button combo",
                    t.label()
                ));
                continue;
            }
            Target::Pad(t) if *t == r.from => {
                // a remap onto itself resets the button: it replaces (removes) an earlier remap of that source
                kept.retain(|k| k.from != r.from);
                if keep_identity {
                    kept.push(r);
                }
                continue;
            }
            Target::Key(k) if !is_key(k) => {
                w.push(format!("{prefix}{name}: unknown key {k:?}"));
                continue;
            }
            _ => {}
        }
        kept.retain(|k| k.from != r.from);
        kept.push(r);
    }
    kept
}

/// Is `id` usable as a set, layer or menu id: `[a-z0-9_]{1,16}`?
pub fn valid_id(id: &str) -> bool {
    (1..=16).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// `s` cut to `max` characters; an empty result becomes `fallback`.
fn clip(s: &str, max: usize, fallback: &str) -> String {
    let t: String = s.trim().chars().take(max).collect();
    if t.is_empty() {
        fallback.to_string()
    } else {
        t
    }
}

/// The remaps of `over` laid over `base`: same source replaces, an identity remap removes the base remap.
fn overlay_buttons(base: &mut Vec<Remap>, over: &[Remap]) {
    for r in over {
        base.retain(|b| b.from != r.from);
        if r.to != Target::Pad(r.from) {
            base.push(r.clone());
        }
    }
}

/// Is this target one of the three that change the action set / layer / menu state?
fn is_activator(t: &Target) -> bool {
    matches!(t, Target::Set(_) | Target::Layer { .. } | Target::Menu(_))
}

impl PlayerLayout {
    /// Does any remap of the base layout, a set or a layer press a chord? Old builds cannot read that
    /// target, so the file needs version 3 (builds that know only version 2 keep it read only).
    pub fn uses_chords(&self) -> bool {
        let chord = |l: &[Remap]| l.iter().any(|r| matches!(r.to, Target::Chord(_)));
        chord(&self.buttons)
            || self.layers.iter().any(|l| chord(&l.buttons))
            || self
                .sets
                .iter()
                .any(|s| chord(&s.buttons) || s.layers.iter().any(|l| chord(&l.buttons)))
    }

    /// Does the layout use action sets, layers or menus (so the file needs version 2)?
    pub fn uses_sets(&self) -> bool {
        !(self.sets.is_empty() && self.layers.is_empty() && self.menus.is_empty())
    }

    /// Sets including the base: `1 + sets.len()`.
    pub fn set_count(&self) -> usize {
        1 + self.sets.len()
    }

    /// The id of set `i` (`"base"` for 0). Out of range gives `"base"`.
    pub fn set_id(&self, i: usize) -> &str {
        match i.checked_sub(1).and_then(|k| self.sets.get(k)) {
            Some(s) => &s.id,
            None => "base",
        }
    }

    /// The index of the set with this id (`"base"` is 0).
    pub fn set_index(&self, id: &str) -> Option<usize> {
        if id == "base" {
            return Some(0);
        }
        self.sets.iter().position(|s| s.id == id).map(|k| k + 1)
    }

    /// The layout as set `i` sees it: a clone of the base with set `i`'s buttons and sticks laid over it
    /// (an identity remap of the set removes the base remap of that source); `sets` and `menus` are kept,
    /// `layers` is replaced by the layers of set `i`. `i == 0` or out of range is the base itself.
    pub fn set_view(&self, i: usize) -> PlayerLayout {
        let mut v = self.clone();
        let Some(set) = i.checked_sub(1).and_then(|k| self.sets.get(k)) else {
            return v;
        };
        overlay_buttons(&mut v.buttons, &set.buttons);
        if let Some(l) = &set.left {
            v.left = l.clone();
        }
        if let Some(r) = &set.right {
            v.right = r.clone();
        }
        v.layers = set.layers.clone();
        // base layer activators point at layers this set does not have: those buttons are plain here
        let ids: Vec<&str> = set.layers.iter().map(|l| l.id.as_str()).collect();
        v.buttons
            .retain(|r| !matches!(&r.to, Target::Layer { id, .. } if !ids.contains(&id.as_str())));
        v
    }

    /// Info lines for the editor (not repairs, not logged as warnings): a set with no way back to another
    /// set, and menu buttons the radial reserves while it is open (East always, South for click menus).
    pub fn info(&self) -> Vec<String> {
        let mut out = Vec::new();
        for i in 0..self.set_count() {
            let view = self.set_view(i);
            let name = match i.checked_sub(1).and_then(|k| self.sets.get(k)) {
                Some(s) => s.name.as_str(),
                None => "Default",
            };
            if self.set_count() > 1 && !view.buttons.iter().any(|r| matches!(r.to, Target::Set(_)))
            {
                out.push(format!("{name}: no button here switches to another set"));
            }
            for r in &view.buttons {
                let Target::Menu(id) = &r.to else { continue };
                let Some(m) = self.menus.iter().find(|m| &m.id == id) else {
                    continue;
                };
                let reserved = |b: PadButton| view.buttons.iter().any(|x| x.from == b);
                if reserved(PadButton::B) {
                    out.push(format!("{name}: B closes menu {} while it is open", m.name));
                }
                if m.activation == Activation::Click && reserved(PadButton::A) {
                    out.push(format!(
                        "{name}: A picks in menu {} while it is open",
                        m.name
                    ));
                }
            }
        }
        out
    }

    /// Repairs sets, layers and menus (called by [`PlayerLayout::validate`] after the base is repaired):
    /// caps, ids, names, numbers, targets that point nowhere (-> [`Target::None`]), activators inside layers
    /// (dropped), a layer's own activator remapped inside that layer (dropped).
    fn validate_sets(&mut self, combo: &[PadButton], w: &mut Vec<String>) {
        // ids unique across sets, layers and menus of their kind
        let mut layer_ids: Vec<String> = Vec::new();
        let mut set_ids: Vec<String> = Vec::new();
        if self.sets.len() > MAX_SETS {
            w.push(format!("sets: more than {MAX_SETS}, the rest dropped"));
            self.sets.truncate(MAX_SETS);
        }
        self.sets.retain(|s| {
            if !valid_id(&s.id) || s.id == "base" || set_ids.contains(&s.id) {
                w.push(format!("set {:?}: bad or duplicate id, dropped", s.id));
                return false;
            }
            set_ids.push(s.id.clone());
            true
        });
        // menus first, so Target::Menu can be checked
        if self.menus.len() > MAX_MENUS {
            w.push(format!("menus: more than {MAX_MENUS}, the rest dropped"));
            self.menus.truncate(MAX_MENUS);
        }
        let mut menu_ids: Vec<String> = Vec::new();
        self.menus.retain_mut(|m| {
            if !valid_id(&m.id) || menu_ids.contains(&m.id) {
                w.push(format!("menu {:?}: bad or duplicate id, dropped", m.id));
                return false;
            }
            m.name = clip(&m.name, 24, &m.id);
            m.select_deflection = sane(m.select_deflection, 0.2, 0.9, 0.35);
            m.size = sane(m.size, 0.2, 0.7, 0.4);
            m.opacity = sane(m.opacity, 0.3, 1.0, 0.92);
            if m.entries.len() > MAX_ENTRIES {
                w.push(format!("menu {}: more than {MAX_ENTRIES} entries, the rest dropped", m.name));
                m.entries.truncate(MAX_ENTRIES);
            }
            let name = m.name.clone();
            m.entries.retain_mut(|e| {
                e.label = clip(&e.label, 16, "");
                if e.label.is_empty() {
                    w.push(format!("menu {name}: an entry without a label, dropped"));
                    return false;
                }
                let before = e.chord.len();
                e.chord.retain(|t| match t {
                    Target::Key(k) => is_key(k),
                    Target::Mouse(_) => true,
                    _ => false,
                });
                let valid = e.chord.len();
                // Keep the first of each key: `dedup` alone only drops neighbours.
                let mut seen: Vec<Target> = Vec::new();
                e.chord.retain(|t| {
                    let fresh = !seen.contains(t);
                    if fresh {
                        seen.push(t.clone());
                    }
                    fresh
                });
                let unique = e.chord.len();
                e.chord.truncate(MAX_CHORD);
                if unique != valid {
                    w.push(format!("menu {name}: entry {}: a key can only appear once in an entry", e.label));
                }
                if valid != before || e.chord.len() != unique {
                    w.push(format!("menu {name}: entry {}: only keys and mouse buttons (at most {MAX_CHORD}) can be pressed", e.label));
                }
                if e.chord.is_empty() {
                    w.push(format!("menu {name}: entry {} presses nothing, dropped", e.label));
                    return false;
                }
                true
            });
            if m.entries.len() < MIN_ENTRIES {
                w.push(format!("menu {}: needs at least {MIN_ENTRIES} entries, dropped", m.name));
                return false;
            }
            menu_ids.push(m.id.clone());
            true
        });
        // layers: cap, id, unique across the whole layout
        let mut clean_layers = |list: &mut Vec<ActionLayer>, what: &str, w: &mut Vec<String>| {
            if list.len() > MAX_LAYERS {
                w.push(format!(
                    "{what}: more than {MAX_LAYERS} layers, the rest dropped"
                ));
                list.truncate(MAX_LAYERS);
            }
            list.retain_mut(|l| {
                if !valid_id(&l.id) || layer_ids.contains(&l.id) {
                    w.push(format!(
                        "{what}: layer {:?}: bad or duplicate id, dropped",
                        l.id
                    ));
                    return false;
                }
                layer_ids.push(l.id.clone());
                l.name = clip(&l.name, 24, &l.id);
                true
            });
        };
        clean_layers(&mut self.layers, "base", w);
        for s in &mut self.sets {
            s.name = clip(&s.name, 24, &s.id);
            clean_layers(&mut s.layers, &format!("set {}", s.name), w);
        }
        // set and layer buttons and sticks
        let base_right = self.right.clone();
        let base_left = self.left.clone();
        let gyro_stick = self
            .gyro
            .as_ref()
            .is_some_and(|g| g.mode == GyroMode::Stick);
        let fix_sticks = |left: &mut Option<StickMode>,
                          right: &mut Option<StickMode>,
                          eff_left: &StickMode,
                          eff_right: &StickMode,
                          what: &str,
                          w: &mut Vec<String>| {
            if let Some(r) = right {
                fix_stick(r, &format!("{what} right stick"), w);
                if *r == StickMode::Swap {
                    w.push(format!(
                        "{what} right stick: swap is set on the left stick only"
                    ));
                    *r = StickMode::Stick;
                }
            }
            if let Some(l) = left {
                fix_stick(l, &format!("{what} left stick"), w);
                let r = right.as_ref().unwrap_or(eff_right);
                if *l == StickMode::Swap && *r != StickMode::Stick {
                    w.push(format!(
                        "{what} left stick: swap needs the right stick unchanged"
                    ));
                    *l = StickMode::Stick;
                }
            }
            // A swap taken over from the parent already drives the right stick.
            let l = left.as_ref().unwrap_or(eff_left);
            if *l == StickMode::Swap && right.as_ref().is_some_and(|r| *r != StickMode::Stick) {
                w.push(format!(
                    "{what} right stick: the left stick swaps, so the right stick cannot change, reset"
                ));
                *right = None;
            }
        };
        for l in &mut self.layers {
            let what = format!("layer {}", l.name);
            l.buttons = fix_remaps(
                std::mem::take(&mut l.buttons),
                combo,
                &format!("{what}: "),
                true,
                w,
            );
            fix_sticks(&mut l.left, &mut l.right, &base_left, &base_right, &what, w);
            if gyro_stick && l.right.as_ref().is_some_and(|r| *r != StickMode::Stick) {
                w.push(format!(
                    "{what}: right stick changed, gyro stick mode does not work there"
                ));
            }
        }
        for s in &mut self.sets {
            let what = format!("set {}", s.name);
            s.buttons = fix_remaps(
                std::mem::take(&mut s.buttons),
                combo,
                &format!("{what}: "),
                true,
                w,
            );
            fix_sticks(&mut s.left, &mut s.right, &base_left, &base_right, &what, w);
            // After the repair, so layers are judged against the real right stick.
            let eff = s.right.clone().unwrap_or_else(|| base_right.clone());
            let eff_left = s.left.clone().unwrap_or_else(|| base_left.clone());
            if gyro_stick && eff != StickMode::Stick {
                w.push(format!(
                    "{what}: right stick changed, gyro stick mode does not work there"
                ));
            }
            for l in &mut s.layers {
                let what = format!("{what} layer {}", l.name);
                l.buttons = fix_remaps(
                    std::mem::take(&mut l.buttons),
                    combo,
                    &format!("{what}: "),
                    true,
                    w,
                );
                fix_sticks(&mut l.left, &mut l.right, &eff_left, &eff, &what, w);
                if gyro_stick && l.right.as_ref().is_some_and(|r| *r != StickMode::Stick) {
                    w.push(format!(
                        "{what}: right stick changed, gyro stick mode does not work there"
                    ));
                }
            }
        }
        // activators: inside layers they are dropped; elsewhere they must point at something
        let drop_nested = |l: &mut ActionLayer, w: &mut Vec<String>| {
            let what = l.name.clone();
            l.buttons.retain(|r| {
                if is_activator(&r.to) {
                    w.push(format!(
                        "layer {what}: {}: a layer cannot switch sets, layers or menus",
                        r.from.label()
                    ));
                    false
                } else {
                    true
                }
            });
        };
        for l in &mut self.layers {
            drop_nested(l, w);
        }
        for s in &mut self.sets {
            for l in &mut s.layers {
                drop_nested(l, w);
            }
        }
        let fix_targets = |list: &mut [Remap],
                           layers: &[ActionLayer],
                           sets: &[String],
                           what: &str,
                           w: &mut Vec<String>| {
            for r in list.iter_mut() {
                let bad = match &r.to {
                    Target::Set(x) => !(x == "base" || sets.contains(x)),
                    Target::Layer { id, .. } => !layers.iter().any(|l| &l.id == id),
                    Target::Menu(id) => !menu_ids.contains(id),
                    _ => false,
                };
                if bad {
                    w.push(format!(
                        "{what}{}: points at nothing, set to do nothing",
                        r.from.label()
                    ));
                    r.to = Target::None;
                }
            }
        };
        fix_targets(&mut self.buttons, &self.layers, &set_ids, "", w);
        for s in &mut self.sets {
            let what = format!("set {}: ", s.name);
            fix_targets(&mut s.buttons, &s.layers, &set_ids, &what, w);
        }
        // a layer's own activator cannot be remapped inside that layer
        for i in 0..self.set_count() {
            let view = self.set_view(i);
            let acts: Vec<(String, PadButton)> = view
                .buttons
                .iter()
                .filter_map(|r| match &r.to {
                    Target::Layer { id, .. } => Some((id.clone(), r.from)),
                    _ => None,
                })
                .collect();
            let layers = match i.checked_sub(1) {
                Some(k) => &mut self.sets[k].layers,
                None => &mut self.layers,
            };
            for l in layers.iter_mut() {
                let own: Vec<PadButton> = acts
                    .iter()
                    .filter(|(id, _)| *id == l.id)
                    .map(|(_, b)| *b)
                    .collect();
                let name = l.name.clone();
                l.buttons.retain(|r| {
                    if own.contains(&r.from) {
                        w.push(format!(
                            "layer {name}: {} activates the layer and cannot be remapped in it",
                            r.from.label()
                        ));
                        false
                    } else {
                        true
                    }
                });
            }
        }
    }
}

/// The key the YouTube TV app plays and pauses with (X). Space, tested on the page 2026-12-15:
/// it pauses and resumes. K only pauses, and the media Play/Pause key is a KDE global shortcut
/// (it goes to MPRIS, so the window never sees it).
pub const YOUTUBE_PLAY_KEY: &str = "KeySpace";

/// The pointer speed of the web browser's left stick (pixels a second at full push).
pub const BROWSER_POINTER_PPS: u32 = 1000;

/// The layout an app of the Apps channel comes with (`game_key` `app:<id>`), else `None`. A web app is driven
/// by keys, not by a pad: the YouTube TV page reads no pad of its own. The web browser's pad is a mouse and
/// a few keys (its right stick scrolls through the helper, not through InputPlumber). [`Layouts::resolve`]
/// takes it after the app's own entries and before the global ones; the Controller layout page shows it as
/// what the app follows.
pub fn shipped(game_key: &str) -> Option<&'static PlayerLayout> {
    static BROWSER: std::sync::LazyLock<PlayerLayout> = std::sync::LazyLock::new(|| {
        let key = |k: &str| Target::Key(k.to_owned());
        let chord = |ks: &[&str]| Target::Chord(ks.iter().map(|k| key(k)).collect());
        let remap = |from, to| Remap { from, to };
        PlayerLayout {
            buttons: vec![
                remap(PadButton::A, Target::Mouse(MouseBtn::Left)),
                // the page's own menu (links, pictures, selected text)
                remap(PadButton::X, Target::Mouse(MouseBtn::Right)),
                // Alt+Left is the browser's back, also with a text field in focus
                remap(PadButton::B, chord(&["KeyLeftAlt", "KeyLeft"])),
                // LB / RB stay the pad's: the console turns the tabs through the helper, or with Y
                // held goes back and forward (a key here would also go on while Y is held)
                // the triggers click as a mouse does: LT the right button, RT the left one
                remap(PadButton::Lt, Target::Mouse(MouseBtn::Right)),
                remap(PadButton::Rt, Target::Mouse(MouseBtn::Left)),
                // lists, menus and the page itself, a line at a time
                remap(PadButton::Up, key("KeyUp")),
                remap(PadButton::Down, key("KeyDown")),
                remap(PadButton::Left, key("KeyLeft")),
                remap(PadButton::Right, key("KeyRight")),
            ],
            left: StickMode::Mouse {
                speed_pps: BROWSER_POINTER_PPS,
            },
            ..PlayerLayout::default()
        }
    });
    static YOUTUBE: std::sync::LazyLock<PlayerLayout> = std::sync::LazyLock::new(|| {
        let key = |from, k: &str| Remap {
            from,
            to: Target::Key(k.to_owned()),
        };
        PlayerLayout {
            buttons: vec![
                key(PadButton::Up, "KeyUp"),
                key(PadButton::Down, "KeyDown"),
                key(PadButton::Left, "KeyLeft"),
                key(PadButton::Right, "KeyRight"),
                key(PadButton::A, "KeyEnter"),
                // Escape is the TV app's back: it also closes menus and the player's bar
                key(PadButton::B, "KeyEsc"),
                key(PadButton::X, YOUTUBE_PLAY_KEY),
                // seek back and forward (held: faster)
                key(PadButton::Lb, "KeyLeft"),
                key(PadButton::Rb, "KeyRight"),
                key(PadButton::Lt, "KeyLeft"),
                key(PadButton::Rt, "KeyRight"),
            ],
            left: StickMode::Arrows(0.5),
            ..PlayerLayout::default()
        }
    });
    match lco_core::apps::by_key(game_key)?.id {
        "youtube" => Some(&YOUTUBE),
        "browser" => Some(&BROWSER),
        _ => None,
    }
}

/// The keyboard capability names InputPlumber 0.85 accepts (`Keyboard::from_str`, src/input/capability.rs:1134-1308), in its order.
pub static KEYS: &[&str] = &[
    "Key0",
    "Key1",
    "Key102nd",
    "Key2",
    "Key3",
    "Key4",
    "Key5",
    "Key6",
    "Key7",
    "Key8",
    "Key9",
    "KeyA",
    "KeyAgain",
    "KeyApostrophe",
    "KeyB",
    "KeyBack",
    "KeyBackslash",
    "KeyBackspace",
    "KeyBlue",
    "KeyBrightnessDown",
    "KeyBrightnessUp",
    "KeyC",
    "KeyCalc",
    "KeyCapslock",
    "KeyComma",
    "KeyCompose",
    "KeyCopy",
    "KeyCut",
    "KeyD",
    "KeyDelete",
    "KeyDot",
    "KeyDown",
    "KeyE",
    "KeyEdit",
    "KeyEjectCD",
    "KeyEnd",
    "KeyEnter",
    "KeyEqual",
    "KeyEsc",
    "KeyExit",
    "KeyF",
    "KeyF1",
    "KeyF10",
    "KeyF11",
    "KeyF12",
    "KeyF13",
    "KeyF14",
    "KeyF15",
    "KeyF16",
    "KeyF17",
    "KeyF18",
    "KeyF19",
    "KeyF2",
    "KeyF20",
    "KeyF21",
    "KeyF22",
    "KeyF23",
    "KeyF24",
    "KeyF3",
    "KeyF4",
    "KeyF5",
    "KeyF6",
    "KeyF7",
    "KeyF8",
    "KeyF9",
    "KeyFind",
    "KeyForward",
    "KeyFront",
    "KeyG",
    "KeyGrave",
    "KeyGreen",
    "KeyH",
    "KeyHanja",
    "KeyHelp",
    "KeyHenkan",
    "KeyHiragana",
    "KeyHome",
    "KeyI",
    "KeyInfo",
    "KeyInsert",
    "KeyJ",
    "KeyK",
    "KeyKatakana",
    "KeyKatakanaHiragana",
    "KeyKp0",
    "KeyKp1",
    "KeyKp2",
    "KeyKp3",
    "KeyKp4",
    "KeyKp5",
    "KeyKp6",
    "KeyKp7",
    "KeyKp8",
    "KeyKp9",
    "KeyKpAsterisk",
    "KeyKpComma",
    "KeyKpEnter",
    "KeyKpEqual",
    "KeyKpJpComma",
    "KeyKpLeftParen",
    "KeyKpMinus",
    "KeyKpPlus",
    "KeyKpRightParen",
    "KeyKpSlash",
    "KeyKpdot",
    "KeyL",
    "KeyLeft",
    "KeyLeftAlt",
    "KeyLeftBrace",
    "KeyLeftCtrl",
    "KeyLeftMeta",
    "KeyLeftShift",
    "KeyM",
    "KeyMinus",
    "KeyMuhenkan",
    "KeyMute",
    "KeyN",
    "KeyNextSong",
    "KeyNumlock",
    "KeyO",
    "KeyOk",
    "KeyOpen",
    "KeyP",
    "KeyPageDown",
    "KeyPageUp",
    "KeyPaste",
    "KeyPause",
    "KeyPlayPause",
    "KeyPower",
    "KeyPreviousSong",
    "KeyProg1",
    "KeyProg2",
    "KeyProg3",
    "KeyProg4",
    "KeyProps",
    "KeyQ",
    "KeyR",
    "KeyRecord",
    "KeyRed",
    "KeyRefresh",
    "KeyRight",
    "KeyRightAlt",
    "KeyRightBrace",
    "KeyRightCtrl",
    "KeyRightMeta",
    "KeyRightShift",
    "KeyRo",
    "KeyRootMenu",
    "KeyS",
    "KeyScrollDown",
    "KeyScrollLock",
    "KeyScrollUp",
    "KeySemicolon",
    "KeySlash",
    "KeySleep",
    "KeySpace",
    "KeyStop",
    "KeyStopCD",
    "KeySysrq",
    "KeyT",
    "KeyTab",
    "KeyU",
    "KeyUndo",
    "KeyUp",
    "KeyV",
    "KeyVolumeDown",
    "KeyVolumeUp",
    "KeyW",
    "KeyWww",
    "KeyX",
    "KeyY",
    "KeyYellow",
    "KeyYen",
    "KeyZ",
    "KeyZenkakuhankaku",
];

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
