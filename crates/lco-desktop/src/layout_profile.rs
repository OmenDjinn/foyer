//! A [`PlayerLayout`] as an InputPlumber device profile (`DeviceProfile`, InputPlumber 0.85
//! `src/config/mod.rs:37`, `ProfileMapping` :73, `CapabilityConfig` `src/config/capability_map.rs`).
//! Pure: no D-Bus, no files. The console loads the result with `LoadProfileFromYaml`.
//!
//! Output format: JSON, not block YAML. `lco-desktop` has no YAML crate and the workspace pins every crate,
//! and JSON is YAML 1.2 flow style, which InputPlumber's `serde_yaml` reads (the field `Generated::yaml` holds it).
//!
//! Rules (design section 2):
//! * never `target_devices`; no identity entries (an unmapped event passes through, a mapped capability with no
//!   matching entry is swallowed, no chaining);
//! * a swap is two entries, a one-way remap leaves the destination button passing through;
//! * L2/R2 as a source give two entries, the analog `trigger` form and the `button` form; a destination L2/R2 is
//!   always the analog trigger;
//! * a stick as keys is four entries (up/down/left/right), as the mouse one entry (`speed_pps`), swapped two
//!   `Axis -> Axis` entries;
//! * what InputPlumber cannot convert ([`supported`]), what needs a mouse or keyboard target the pad's composite
//!   does not have, and what [`PlayerLayout::validate`] drops (combo buttons, Guide as a source, ...) goes into
//!   [`Generated::refused`]; the rest is still generated;
//! * the name is `lco-` + 8 hex of FNV-1a-64 over the sorted entries, so equal layouts have equal names (and the
//!   entries are sorted too, so the text is the same however the layout was built). A layout with no entries is
//!   [`neutral`].
//!
//! Action sets, layers and radial menus (design section 3): [`generate_set`] compiles set `n` of a layout. A set
//! switch is the D-Bus target `lco_set_<n>` (the console loads the profile of that set), a layer is a sparse
//! `layers:` item named `l_<id>` activated by a `layer` target, a radial menu is a hold layer `m_<id>` that routes
//! its stick to `lco_ms`, East to `lco_cancel` and (activation click) South to `lco_click`, opened by
//! `[layer m_<id>, dbus lco_open_<id>]`. What the running InputPlumber cannot do ([`LcoFeatures`]) is left out with a
//! line in [`Generated::refused`]; with no feature in use the text is byte-identical to the plain profile.

use lco_core::pad_combo::PadButton;
use serde::Serialize;

use crate::layout::{
    ActionLayer, Activation, Deadzone, LayerMode, MenuStick, MouseBtn, PlayerLayout, StickCal,
    StickCals, StickMode, Target, is_key,
};

/// Name of the profile that changes nothing.
pub const NEUTRAL_NAME: &str = "lco-neutral";

/// What the pad's composite device has as targets (the layout editor reads them from the saved target types).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caps {
    /// A mouse target exists: mouse buttons and pointer motion can be produced.
    pub has_mouse: bool,
    /// A keyboard target exists.
    pub has_keyboard: bool,
}

impl Caps {
    /// Both targets present (InputPlumber's default `[xb360, mouse, keyboard]`).
    pub const ALL: Caps = Caps {
        has_mouse: true,
        has_keyboard: true,
    };
}

/// What the running InputPlumber can do beyond stock 0.85 (the patched build reports it in its `LcoFeatures`
/// property; the console probes it). Anything not supported is left out of the profile with a warning.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LcoFeatures {
    /// `layers:` and `layer` targets work.
    pub layers: bool,
    /// The `dbus` target emits `lco_set_<n>` (a set switch the console answers).
    pub sets: bool,
    /// Radial menus: the `lco_open_<id>` / `lco_cancel` / `lco_click` signals.
    pub menus: bool,
    /// Press barrier: a release goes to the mapping that handled the press (informational for the compile).
    pub barrier: bool,
    /// A custom analog `dbus` target (`lco_ms` -> `lco_ms_x` / `lco_ms_y`) exists.
    pub analog: bool,
    /// `calibration:` works: a stick's centre and reach are corrected before any mapping sees it.
    pub stick_calibration: bool,
    /// The overlay is off (not a probe result): a menu button still opens its menu to the console, which
    /// does nothing with it, but holds no layer, so no other input of the pad is taken.
    pub quiet_menus: bool,
}

impl LcoFeatures {
    /// Stock InputPlumber: nothing of the above.
    pub const NONE: LcoFeatures = LcoFeatures {
        layers: false,
        sets: false,
        menus: false,
        barrier: false,
        analog: false,
        stick_calibration: false,
        quiet_menus: false,
    };
    /// The patched InputPlumber.
    pub const ALL: LcoFeatures = LcoFeatures {
        layers: true,
        sets: true,
        menus: true,
        barrier: true,
        analog: true,
        stick_calibration: true,
        quiet_menus: false,
    };
}

/// The result of [`generate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Generated {
    /// `lco-<8 hex>`; the profile's `name`.
    pub name: String,
    /// The profile text for `LoadProfileFromYaml` (JSON, which is YAML).
    pub yaml: String,
    /// Why entries were left out, one line each, for the editor to show.
    pub refused: Vec<String>,
}

/// Kind of an InputPlumber source capability, for [`supported`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum SrcKind {
    Button,
    Axis,
    Trigger,
    MouseButton,
    MouseMotion,
    Gyro,
}

/// Kind of an InputPlumber target capability, for [`supported`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum DstKind {
    Button,
    Axis,
    Trigger,
    MouseButton,
    Keyboard,
    MouseMotion,
}

/// Can InputPlumber 0.85 turn this source into this target (the matrix of `InputValue` conversions, `value.rs:207+`)?
/// Button -> button, axis (with a direction), trigger, mouse button, key. Axis -> button, key, mouse button,
/// mouse motion, axis. Trigger -> button, axis, trigger, key, mouse button. Mouse and gyro sources: nothing.
pub fn supported(src: SrcKind, dst: DstKind) -> bool {
    use DstKind as D;
    use SrcKind as S;
    match src {
        S::Button => matches!(
            dst,
            D::Button | D::Axis | D::Trigger | D::MouseButton | D::Keyboard
        ),
        S::Axis => matches!(
            dst,
            D::Button | D::Keyboard | D::MouseButton | D::MouseMotion | D::Axis
        ),
        S::Trigger => matches!(
            dst,
            D::Button | D::Axis | D::Trigger | D::Keyboard | D::MouseButton
        ),
        S::MouseButton | S::MouseMotion | S::Gyro => false,
    }
}

// ---- typed serde structs, mirroring InputPlumber's CapabilityConfig (only the parts we write)

#[derive(Serialize, Clone)]
struct Profile<'a> {
    version: u32,
    kind: &'a str,
    name: &'a str,
    description: &'a str,
    mapping: &'a [Entry],
    #[serde(skip_serializing_if = "<[LayerOut]>::is_empty")]
    layers: &'a [LayerOut],
    #[serde(skip_serializing_if = "Option::is_none")]
    calibration: Option<&'a CalibrationOut>,
}

/// The `calibration:` block of the patched InputPlumber: it corrects a stick before any mapping sees it.
#[derive(Serialize, Clone)]
struct CalibrationOut {
    #[serde(skip_serializing_if = "Option::is_none")]
    left_stick: Option<StickOut>,
    #[serde(skip_serializing_if = "Option::is_none")]
    right_stick: Option<StickOut>,
}

#[derive(Serialize, Clone)]
struct StickOut {
    center_x: f64,
    center_y: f64,
    left: f64,
    right: f64,
    up: f64,
    down: f64,
}

impl CalibrationOut {
    /// `None` when nothing is to be corrected.
    fn of(c: &StickCals) -> Option<CalibrationOut> {
        let c = c.clamped();
        let one = |s: StickCal| StickOut {
            center_x: round3(s.center_x),
            center_y: round3(s.center_y),
            left: round3(s.left),
            right: round3(s.right),
            up: round3(s.up),
            down: round3(s.down),
        };
        (!c.is_identity()).then(|| CalibrationOut {
            left_stick: c.left.map(one),
            right_stick: c.right.map(one),
        })
    }
}

/// One `layers:` item.
#[derive(Serialize, Clone)]
struct LayerOut {
    name: String,
    mapping: Vec<Entry>,
}

#[derive(Serialize, Clone)]
struct Entry {
    name: String,
    source_event: Cap,
    target_events: Vec<Cap>,
}

#[derive(Serialize, Clone, Default)]
struct Cap {
    #[serde(skip_serializing_if = "Option::is_none")]
    gamepad: Option<Gamepad>,
    #[serde(skip_serializing_if = "Option::is_none")]
    keyboard: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mouse: Option<Mouse>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dbus: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    layer: Option<LayerRef>,
}

/// A `layer` target: activates the layer `name` (`hold` or `toggle`).
#[derive(Serialize, Clone)]
struct LayerRef {
    name: String,
    mode: &'static str,
}

#[derive(Serialize, Clone, Default)]
struct Gamepad {
    #[serde(skip_serializing_if = "Option::is_none")]
    axis: Option<Axis>,
    #[serde(skip_serializing_if = "Option::is_none")]
    button: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trigger: Option<Trigger>,
}

#[derive(Serialize, Clone)]
struct Axis {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    direction: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    deadzone: Option<f64>,
    /// Radial inner dead zone (patched InputPlumber only).
    #[serde(skip_serializing_if = "Option::is_none")]
    inner_deadzone: Option<f64>,
    /// Outer limit (patched InputPlumber only).
    #[serde(skip_serializing_if = "Option::is_none")]
    outer_limit: Option<f64>,
}

#[derive(Serialize, Clone)]
struct Trigger {
    name: String,
    /// Lowest value that counts (patched InputPlumber only).
    #[serde(skip_serializing_if = "Option::is_none")]
    range_min: Option<f64>,
}

#[derive(Serialize, Clone, Default)]
struct Mouse {
    #[serde(skip_serializing_if = "Option::is_none")]
    button: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    motion: Option<Motion>,
}

#[derive(Serialize, Clone)]
struct Motion {
    speed_pps: u64,
}

fn pad_button(name: &str) -> Cap {
    Cap {
        gamepad: Some(Gamepad {
            button: Some(name.into()),
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn pad_trigger(name: &str) -> Cap {
    Cap {
        gamepad: Some(Gamepad {
            trigger: Some(Trigger {
                name: name.into(),
                range_min: None,
            }),
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn pad_axis(name: &str, direction: Option<&str>, deadzone: Option<f32>) -> Cap {
    let deadzone = deadzone.map(|d| (f64::from(d) * 1000.0).round() / 1000.0);
    Cap {
        gamepad: Some(Gamepad {
            axis: Some(Axis {
                name: name.into(),
                direction: direction.map(str::to_owned),
                deadzone,
                inner_deadzone: None,
                outer_limit: None,
            }),
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn key(name: &str) -> Cap {
    Cap {
        keyboard: Some(name.into()),
        ..Default::default()
    }
}

fn dbus(name: &str) -> Cap {
    Cap {
        dbus: Some(name.into()),
        ..Default::default()
    }
}

fn layer_ref(name: &str, mode: &'static str) -> Cap {
    Cap {
        layer: Some(LayerRef {
            name: name.into(),
            mode,
        }),
        ..Default::default()
    }
}

fn mouse_button(b: MouseBtn) -> Cap {
    Cap {
        mouse: Some(Mouse {
            button: Some(b.ip_name().into()),
            motion: None,
        }),
        ..Default::default()
    }
}

fn mouse_motion(speed_pps: u32) -> Cap {
    Cap {
        mouse: Some(Mouse {
            button: None,
            motion: Some(Motion {
                speed_pps: u64::from(speed_pps),
            }),
        }),
        ..Default::default()
    }
}

/// InputPlumber's `GamepadButton` name of a pad button (xbox positional: A is South ... `capability.rs:621`).
pub(crate) fn ip_button(b: PadButton) -> &'static str {
    match b {
        PadButton::A => "South",
        PadButton::B => "East",
        PadButton::X => "West",
        PadButton::Y => "North",
        PadButton::Back => "Select",
        PadButton::Start => "Start",
        PadButton::Guide => "Guide",
        PadButton::Lb => "LeftBumper",
        PadButton::Rb => "RightBumper",
        PadButton::Lt => "LeftTrigger",
        PadButton::Rt => "RightTrigger",
        PadButton::Ls => "LeftStick",
        PadButton::Rs => "RightStick",
        PadButton::Up => "DPadUp",
        PadButton::Down => "DPadDown",
        PadButton::Left => "DPadLeft",
        PadButton::Right => "DPadRight",
    }
}

/// The source capabilities one pad button arrives as: one, or two for LT/RT (analog trigger and button).
fn sources(b: PadButton) -> Vec<(SrcKind, Cap, String)> {
    let n = ip_button(b);
    match b {
        PadButton::Lt | PadButton::Rt => {
            vec![
                (SrcKind::Trigger, pad_trigger(n), format!("{n} trigger")),
                (SrcKind::Button, pad_button(n), n.to_owned()),
            ]
        }
        _ => vec![(SrcKind::Button, pad_button(n), n.to_owned())],
    }
}

/// The target of "becomes this pad button": LT/RT are analog triggers, the rest buttons.
fn pad_target(b: PadButton) -> (DstKind, Cap, String) {
    let n = ip_button(b);
    match b {
        PadButton::Lt | PadButton::Rt => (DstKind::Trigger, pad_trigger(n), format!("{n} trigger")),
        _ => (DstKind::Button, pad_button(n), n.to_owned()),
    }
}

fn canonical(e: &Entry) -> String {
    serde_json::to_string(&(&e.source_event, &e.target_events)).unwrap_or_default()
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// One remap as entries, or why it cannot be.
fn remap_entries(from: PadButton, to: &Target, caps: Caps) -> Result<Vec<Entry>, String> {
    let label = from.label();
    let mut out = Vec::new();
    for (sk, scap, sname) in sources(from) {
        let (dk, tcaps, tname): (Option<DstKind>, Vec<Cap>, String) = match to {
            Target::None => (None, vec![], "nothing".into()),
            // sets, layers and menus are compiled by `activator_entries`
            Target::Set(_) | Target::Layer { .. } | Target::Menu(_) => {
                return Err(format!(
                    "{label}: a set, layer or menu button is not a plain remap"
                ));
            }
            Target::Pad(t) => {
                let (dk, c, n) = pad_target(*t);
                (Some(dk), vec![c], n)
            }
            Target::Key(k) => {
                if !caps.has_keyboard {
                    return Err(format!("{label} -> key {k}: needs a keyboard target"));
                }
                if !is_key(k) {
                    return Err(format!("{label}: unknown key {k:?}"));
                }
                (Some(DstKind::Keyboard), vec![key(k)], k.clone())
            }
            Target::Mouse(m) => {
                if !caps.has_mouse {
                    return Err(format!(
                        "{label} -> mouse {}: needs a mouse target",
                        m.ip_name()
                    ));
                }
                (
                    Some(DstKind::MouseButton),
                    vec![mouse_button(*m)],
                    format!("Mouse {}", m.ip_name()),
                )
            }
            Target::Chord(members) => {
                // one entry that presses every member together; each kind must be convertible from this source
                let (mut tcaps, mut names) = (Vec::new(), Vec::new());
                for m in members {
                    let (kind, cap, name) = match m {
                        Target::Key(k) => {
                            if !caps.has_keyboard {
                                return Err(format!("{label} -> key {k}: needs a keyboard target"));
                            }
                            if !is_key(k) {
                                return Err(format!("{label}: unknown key {k:?}"));
                            }
                            (DstKind::Keyboard, key(k), k.clone())
                        }
                        Target::Mouse(b) => {
                            if !caps.has_mouse {
                                return Err(format!(
                                    "{label} -> mouse {}: needs a mouse target",
                                    b.ip_name()
                                ));
                            }
                            (
                                DstKind::MouseButton,
                                mouse_button(*b),
                                format!("Mouse {}", b.ip_name()),
                            )
                        }
                        _ => {
                            return Err(format!(
                                "{label}: a chord holds only keys and mouse buttons"
                            ));
                        }
                    };
                    if !supported(sk, kind) {
                        return Err(format!(
                            "{label} -> {name}: InputPlumber cannot convert that"
                        ));
                    }
                    tcaps.push(cap);
                    names.push(name);
                }
                if tcaps.is_empty() {
                    return Err(format!("{label}: a chord presses nothing"));
                }
                (None, tcaps, names.join(" + "))
            }
        };
        if dk.is_some_and(|dk| !supported(sk, dk)) {
            return Err(format!(
                "{label} -> {tname}: InputPlumber cannot convert that"
            ));
        }
        out.push(Entry {
            name: format!("{sname} -> {tname}"),
            source_event: scap,
            target_events: tcaps,
        });
    }
    Ok(out)
}

/// One stick as entries, or why it cannot be.
fn stick_entries(right: bool, mode: &StickMode, caps: Caps) -> Result<Vec<Entry>, String> {
    let (axis, label) = if right {
        ("RightStick", "right stick")
    } else {
        ("LeftStick", "left stick")
    };
    let dirs = |keys: [&str; 4], dz: f32| -> Result<Vec<Entry>, String> {
        if !caps.has_keyboard {
            return Err(format!("{label} as keys: needs a keyboard target"));
        }
        if !supported(SrcKind::Axis, DstKind::Keyboard) {
            return Err(format!("{label} as keys: InputPlumber cannot convert that"));
        }
        Ok(["up", "down", "left", "right"]
            .iter()
            .zip(keys)
            .map(|(d, k)| Entry {
                name: format!("{axis} {d} -> {k}"),
                source_event: pad_axis(axis, Some(d), Some(dz)),
                target_events: vec![key(k)],
            })
            .collect())
    };
    match mode {
        StickMode::Stick => Ok(vec![]),
        StickMode::Wasd(dz) => dirs(["KeyW", "KeyS", "KeyA", "KeyD"], *dz),
        StickMode::Arrows(dz) => dirs(["KeyUp", "KeyDown", "KeyLeft", "KeyRight"], *dz),
        StickMode::Keys {
            up,
            down,
            left,
            right,
            deadzone,
        } => dirs([up, down, left, right], *deadzone),
        StickMode::Mouse { speed_pps } => {
            if !caps.has_mouse {
                return Err(format!("{label} as mouse: needs a mouse target"));
            }
            if !supported(SrcKind::Axis, DstKind::MouseMotion) {
                return Err(format!(
                    "{label} as mouse: InputPlumber cannot convert that"
                ));
            }
            Ok(vec![Entry {
                name: format!("{axis} -> mouse motion"),
                source_event: pad_axis(axis, None, None),
                target_events: vec![mouse_motion(*speed_pps)],
            }])
        }
        StickMode::Swap => {
            if right {
                return Err("right stick: swap is set on the left stick only".into());
            }
            if !supported(SrcKind::Axis, DstKind::Axis) {
                return Err("sticks swap: InputPlumber cannot convert that".into());
            }
            Ok(vec![
                Entry {
                    name: "LeftStick -> RightStick".into(),
                    source_event: pad_axis("LeftStick", None, None),
                    target_events: vec![pad_axis("RightStick", None, None)],
                },
                Entry {
                    name: "RightStick -> LeftStick".into(),
                    source_event: pad_axis("RightStick", None, None),
                    target_events: vec![pad_axis("LeftStick", None, None)],
                },
            ])
        }
    }
}

fn render(
    name: &str,
    entries: &[Entry],
    layers: &[LayerOut],
    calibration: Option<&CalibrationOut>,
) -> String {
    let p = Profile {
        version: 1,
        kind: "DeviceProfile",
        name,
        description: "Foyer layout",
        mapping: entries,
        layers,
        calibration,
    };
    serde_json::to_string_pretty(&p).unwrap_or_default()
}

/// The profile that changes nothing: name [`NEUTRAL_NAME`], `mapping: []`.
pub fn neutral() -> Generated {
    Generated {
        name: NEUTRAL_NAME.into(),
        yaml: render(NEUTRAL_NAME, &[], &[], None),
        refused: Vec::new(),
    }
}

/// The InputPlumber profile of a layout. The layout is validated first against `combo` (the overlay's button
/// combo): what that drops is reported in `refused`, as is whatever the pad's targets (`caps`) or InputPlumber's
/// conversions cannot do. The gyro part of the layout is not in the profile (the console's gyro worker handles it).
pub fn generate(l: &PlayerLayout, combo: &[PadButton], caps: Caps) -> Generated {
    generate_with(l, combo, caps, None)
}

fn round3(v: f32) -> f64 {
    (f64::from(v) * 1000.0).round() / 1000.0
}

/// Puts the calibration of one stick on `entries`: an entry that already maps that stick's axis to an axis (the
/// stick swap) carries it on its target; a stick with no entry gets an identity entry; a stick that became keys
/// or a mouse is left alone: keys carry their own dead zone, and InputPlumber's axis-to-mouse conversion has a
/// fixed one (0.2) and no inner/outer setting, so the sliders do nothing there (see
/// [`StickMode::calibration_applies`]).
fn calibrate_stick(entries: &mut Vec<Entry>, axis: &str, inner: f32, outer: f32) {
    if inner <= 0.0 && outer >= 1.0 {
        return;
    }
    let inner_v = (inner > 0.0).then(|| round3(inner));
    let outer_v = (outer < 1.0).then(|| round3(outer));
    let src_is = |e: &Entry| {
        e.source_event
            .gamepad
            .as_ref()
            .and_then(|g| g.axis.as_ref())
            .is_some_and(|a| a.name == axis)
    };
    let mut seen = false;
    for e in entries.iter_mut().filter(|e| src_is(e)) {
        seen = true;
        for t in e.target_events.iter_mut() {
            if let Some(a) = t.gamepad.as_mut().and_then(|g| g.axis.as_mut()) {
                a.inner_deadzone = inner_v;
                a.outer_limit = outer_v;
            }
        }
    }
    if seen {
        return;
    }
    let mut cap = pad_axis(axis, None, None);
    if let Some(a) = cap.gamepad.as_mut().and_then(|g| g.axis.as_mut()) {
        a.inner_deadzone = inner_v;
        a.outer_limit = outer_v;
    }
    entries.push(Entry {
        name: format!("{axis} calibration"),
        source_event: pad_axis(axis, None, None),
        target_events: vec![cap],
    });
}

/// The same for a trigger's lowest value. An entry that turns the analog trigger into something else (a key,
/// a button) is left alone.
fn calibrate_trigger(entries: &mut Vec<Entry>, trigger: &str, min: f32) {
    if min <= 0.0 {
        return;
    }
    let v = Some(round3(min));
    let src_is = |e: &Entry| {
        e.source_event
            .gamepad
            .as_ref()
            .and_then(|g| g.trigger.as_ref())
            .is_some_and(|t| t.name == trigger)
    };
    let mut seen = false;
    for e in entries.iter_mut().filter(|e| src_is(e)) {
        seen = true;
        for t in e.target_events.iter_mut() {
            if let Some(tr) = t.gamepad.as_mut().and_then(|g| g.trigger.as_mut()) {
                tr.range_min = v;
            }
        }
    }
    if seen {
        return;
    }
    let mut cap = pad_trigger(trigger);
    if let Some(tr) = cap.gamepad.as_mut().and_then(|g| g.trigger.as_mut()) {
        tr.range_min = v;
    }
    entries.push(Entry {
        name: format!("{trigger} trigger calibration"),
        source_event: pad_trigger(trigger),
        target_events: vec![cap],
    });
}

/// [`generate`] with the pad's stick and trigger calibration. `dz` is `None` or the identity for a pad that has
/// none; only InputPlumber with the `inner_deadzone` / `outer_limit` / `range_min` fields (the patched one,
/// `Plumber::supports_devnodes`) accepts the result, so the caller passes `None` otherwise. A stick or trigger
/// with default values gets no entry (an unmapped event passes through); the profile of a pad with no
/// calibration is byte-identical to [`generate`].
pub fn generate_with(
    l: &PlayerLayout,
    combo: &[PadButton],
    caps: Caps,
    dz: Option<&Deadzone>,
) -> Generated {
    generate_set(l, 0, combo, caps, dz, &LcoFeatures::NONE)
}

/// The profile of action set `set` of a layout (0 is the base; out of range is the base too). Like
/// [`generate_with`], plus: the buttons of the set's view that switch sets, hold or toggle layers and open
/// radial menus (as far as `feat` allows; the rest is refused with a line each), one sparse `layers:` item per
/// layer or menu the set uses. With `feat` = [`LcoFeatures::NONE`] and no such button the text is exactly
/// [`generate_with`]'s.
pub fn generate_set(
    l: &PlayerLayout,
    set: usize,
    combo: &[PadButton],
    caps: Caps,
    dz: Option<&Deadzone>,
    feat: &LcoFeatures,
) -> Generated {
    let mut l = l.clone();
    let refused = l.validate(combo);
    compile(&l, refused, set, caps, dz, None, feat)
}

/// [`generate_set`] for every set, base first. The layout is validated once: its warnings are on the base's
/// `refused` only.
pub fn generate_all(
    l: &PlayerLayout,
    combo: &[PadButton],
    caps: Caps,
    dz: Option<&Deadzone>,
    feat: &LcoFeatures,
) -> Vec<Generated> {
    generate_calibrated(l, combo, caps, dz, None, feat)
}

/// [`generate_all`] with the corrections of the pad's sticks: a `calibration:` block in every set's profile when
/// `feat` has it and something is to be corrected; the text is exactly [`generate_all`]'s otherwise.
pub fn generate_calibrated(
    l: &PlayerLayout,
    combo: &[PadButton],
    caps: Caps,
    dz: Option<&Deadzone>,
    cal: Option<&StickCals>,
    feat: &LcoFeatures,
) -> Vec<Generated> {
    let mut l = l.clone();
    let warnings = l.validate(combo);
    (0..l.set_count())
        .map(|i| {
            let w = if i == 0 { warnings.clone() } else { Vec::new() };
            compile(&l, w, i, caps, dz, cal, feat)
        })
        .collect()
}

/// What the compile of one set needs to know about the layout and the pad.
struct Ctx<'a> {
    /// The validated whole layout.
    l: &'a PlayerLayout,
    /// The set as it sees itself ([`PlayerLayout::set_view`]).
    view: &'a PlayerLayout,
    caps: Caps,
    feat: &'a LcoFeatures,
}

/// Most `layers:` items one profile may declare (the patched InputPlumber's `MAX_LAYERS`).
const MAX_PROFILE_LAYERS: usize = 8;

/// A button that switches sets, activates a layer or opens a menu, as entries (one per source form), or why it
/// cannot be. Records the layer / menu it needs in `layers` / `menus`.
fn activator_entries(
    from: PadButton,
    to: &Target,
    cx: &Ctx,
    layers: &mut Vec<String>,
    menus: &mut Vec<String>,
) -> Result<Vec<Entry>, String> {
    let label = from.label();
    let (tname, targets, layer, menu): (String, Vec<Cap>, Option<&str>, Option<&str>) = match to {
        Target::Set(id) => {
            if !cx.feat.sets {
                return Err(format!(
                    "{label} -> set {id}: needs the patched InputPlumber (sets)"
                ));
            }
            let Some(idx) = cx.l.set_index(id) else {
                return Err(format!("{label} -> set {id}: no such set"));
            };
            (
                format!("set {id}"),
                vec![dbus(&format!("lco_set_{idx}"))],
                None,
                None,
            )
        }
        Target::Layer { id, mode } => {
            if !cx.feat.layers {
                return Err(format!(
                    "{label} -> layer {id}: needs the patched InputPlumber (layers)"
                ));
            }
            if !cx.view.layers.iter().any(|x| &x.id == id) {
                return Err(format!("{label} -> layer {id}: no such layer in this set"));
            }
            let mode = match mode {
                LayerMode::Hold => "hold",
                LayerMode::Toggle => "toggle",
            };
            (
                format!("layer {id}"),
                vec![layer_ref(&format!("l_{id}"), mode)],
                Some(id.as_str()),
                None,
            )
        }
        Target::Menu(id) => {
            if !(cx.feat.menus && cx.feat.analog && cx.feat.layers) {
                return Err(format!(
                    "{label} -> menu {id}: needs the patched InputPlumber (menus)"
                ));
            }
            if !cx.l.menus.iter().any(|m| &m.id == id) {
                return Err(format!("{label} -> menu {id}: no such menu"));
            }
            let open = dbus(&format!("lco_open_{id}"));
            if cx.feat.quiet_menus {
                (format!("menu {id}"), vec![open], None, None)
            } else {
                (
                    format!("menu {id}"),
                    vec![layer_ref(&format!("m_{id}"), "hold"), open],
                    None,
                    Some(id.as_str()),
                )
            }
        }
        _ => return Err(format!("{label}: not a set, layer or menu button")),
    };
    // the patched InputPlumber rejects a profile with more than MAX_PROFILE_LAYERS `layers:` items
    let is_new = layer.is_some_and(|id| !layers.iter().any(|x| x == id))
        || menu.is_some_and(|id| !menus.iter().any(|x| x == id));
    if is_new && layers.len() + menus.len() >= MAX_PROFILE_LAYERS {
        return Err(format!(
            "{label} -> {tname}: more than {MAX_PROFILE_LAYERS} layers and menus in one set, left out"
        ));
    }
    if let Some(id) = layer.filter(|id| !layers.iter().any(|x| x == id)) {
        layers.push(id.to_owned());
    }
    if let Some(id) = menu.filter(|id| !menus.iter().any(|x| x == id)) {
        menus.push(id.to_owned());
    }
    // A toggle on LT/RT listens to the analog trigger only: pads that report both the trigger and the button
    // would flip the layer on and straight off again with one press.
    let toggle = matches!(
        to,
        Target::Layer {
            mode: LayerMode::Toggle,
            ..
        }
    );
    Ok(sources(from)
        .into_iter()
        .filter(|(kind, ..)| !(toggle && *kind == SrcKind::Button && sources(from).len() > 1))
        .map(|(_, scap, sname)| Entry {
            name: format!("{sname} -> {tname}"),
            source_event: scap,
            target_events: targets.clone(),
        })
        .collect())
}

/// A button that stays itself inside a layer: its source mapped to the same capability (a layer wins per
/// source, so without it the base's remap of that button would show through).
fn plain_entries(from: PadButton) -> Vec<Entry> {
    sources(from)
        .into_iter()
        .map(|(_, scap, sname)| Entry {
            name: format!("{sname} plain"),
            source_event: scap.clone(),
            target_events: vec![scap],
        })
        .collect()
}

/// A stick that stays itself inside a layer.
fn plain_stick(axis: &str) -> Entry {
    Entry {
        name: format!("{axis} plain"),
        source_event: pad_axis(axis, None, None),
        target_events: vec![pad_axis(axis, None, None)],
    }
}

/// The sparse entries of one layer over the set `view`. A button the layer does not list, a stick it leaves as
/// `None`, falls through to the set. Refusals are pushed on `refused` with the layer's name.
fn layer_entries(
    layer: &ActionLayer,
    view: &PlayerLayout,
    caps: Caps,
    dz: Option<&Deadzone>,
    refused: &mut Vec<String>,
) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let mut refuse = |why: String| refused.push(format!("layer {}: {why}", layer.name));
    for r in &layer.buttons {
        if matches!(&r.to, Target::Pad(t) if *t == r.from) {
            // "plain here": only needed when the set maps that button
            if view.buttons.iter().any(|b| b.from == r.from) {
                out.extend(plain_entries(r.from));
            }
            continue;
        }
        match remap_entries(r.from, &r.to, caps) {
            Ok(mut e) => out.append(&mut e),
            Err(why) => refuse(why),
        }
    }
    // sticks: the effective mode is the layer's or the set's; a set swap involves both sticks
    let eff = |right: bool| match (right, &layer.left, &layer.right) {
        (false, Some(m), _) | (true, _, Some(m)) => m.clone(),
        (false, ..) => view.left.clone(),
        (true, ..) => view.right.clone(),
    };
    let swap_in_set = view.left == StickMode::Swap;
    let left_mode = eff(false);
    for right in [false, true] {
        if right && left_mode == StickMode::Swap {
            if layer.right.as_ref().is_some_and(|m| *m != StickMode::Stick) {
                refuse("right stick: a swapped left stick covers it, the layer's own right stick is left out".into());
            }
            break; // the swap entries cover the right stick
        }
        let own = if right { &layer.right } else { &layer.left };
        if own.is_none() && !swap_in_set {
            continue;
        }
        let mode = eff(right);
        let set_mode = if right { &view.right } else { &view.left };
        if mode == StickMode::Stick && *set_mode == StickMode::Stick && !swap_in_set {
            continue;
        }
        let axis = if right { "RightStick" } else { "LeftStick" };
        let mut e = if mode == StickMode::Stick {
            vec![plain_stick(axis)]
        } else {
            match stick_entries(right, &mode, caps) {
                Ok(e) => e,
                Err(why) => {
                    refuse(why);
                    continue;
                }
            }
        };
        if let Some(dz) = dz.map(|d| d.clamped()) {
            if right {
                calibrate_stick(&mut e, axis, dz.right_inner, dz.right_outer);
            } else {
                calibrate_stick(&mut e, axis, dz.left_inner, dz.left_outer);
            }
        }
        out.append(&mut e);
    }
    // a layer entry hides the base's entry of its source, so a trigger it lists keeps the pad's calibration
    if let Some(dz) = dz.map(|d| d.clamped()) {
        for (name, min) in [("LeftTrigger", dz.lt_min), ("RightTrigger", dz.rt_min)] {
            let listed = out.iter().any(|e| {
                e.source_event
                    .gamepad
                    .as_ref()
                    .and_then(|g| g.trigger.as_ref())
                    .is_some_and(|t| t.name == name)
            });
            if listed {
                calibrate_trigger(&mut out, name, min);
            }
        }
    }
    out
}

/// The hold layer of a radial menu: its stick goes to `lco_ms`, East cancels, South clicks (click menus only).
fn menu_layer(id: &str, stick: MenuStick, activation: Activation) -> LayerOut {
    let (axis, label) = match stick {
        MenuStick::Left => ("LeftStick", "left stick"),
        MenuStick::Right => ("RightStick", "right stick"),
    };
    let mut mapping = vec![
        Entry {
            name: format!("{label} -> menu"),
            source_event: pad_axis(axis, None, None),
            target_events: vec![dbus("lco_ms")],
        },
        Entry {
            name: "East -> menu cancel".into(),
            source_event: pad_button("East"),
            target_events: vec![dbus("lco_cancel")],
        },
    ];
    if activation == Activation::Click {
        mapping.push(Entry {
            name: "South -> menu click".into(),
            source_event: pad_button("South"),
            target_events: vec![dbus("lco_click")],
        });
    }
    mapping.sort_by_cached_key(canonical);
    LayerOut {
        name: format!("m_{id}"),
        mapping,
    }
}

/// The compile of set `set` of the validated layout `l`; `refused` already holds its validation warnings.
fn compile(
    l: &PlayerLayout,
    mut refused: Vec<String>,
    set: usize,
    caps: Caps,
    dz: Option<&Deadzone>,
    cal: Option<&StickCals>,
    feat: &LcoFeatures,
) -> Generated {
    let set = if set < l.set_count() { set } else { 0 };
    let view = l.set_view(set);
    let cx = Ctx {
        l,
        view: &view,
        caps,
        feat,
    };
    let mut entries: Vec<Entry> = Vec::new();
    let (mut used_layers, mut used_menus): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    for r in &view.buttons {
        let res = match &r.to {
            Target::Set(_) | Target::Layer { .. } | Target::Menu(_) => {
                activator_entries(r.from, &r.to, &cx, &mut used_layers, &mut used_menus)
            }
            to => remap_entries(r.from, to, cx.caps),
        };
        match res {
            Ok(mut e) => entries.append(&mut e),
            Err(why) => refused.push(why),
        }
    }
    for (right, mode) in [(false, &view.left), (true, &view.right)] {
        if right && view.left == StickMode::Swap {
            continue; // the swap entries cover the right stick
        }
        match stick_entries(right, mode, caps) {
            Ok(mut e) => entries.append(&mut e),
            Err(why) => refused.push(why),
        }
    }
    if let Some(dz) = dz.map(|d| d.clamped()) {
        calibrate_stick(&mut entries, "LeftStick", dz.left_inner, dz.left_outer);
        calibrate_stick(&mut entries, "RightStick", dz.right_inner, dz.right_outer);
        calibrate_trigger(&mut entries, "LeftTrigger", dz.lt_min);
        calibrate_trigger(&mut entries, "RightTrigger", dz.rt_min);
    }
    // the layers this set uses: its own (only those some button activates) and one per menu
    let mut layers: Vec<LayerOut> = Vec::new();
    for lay in view.layers.iter().filter(|x| used_layers.contains(&x.id)) {
        let mut mapping = layer_entries(lay, &view, caps, dz, &mut refused);
        mapping.sort_by_cached_key(canonical);
        layers.push(LayerOut {
            name: format!("l_{}", lay.id),
            mapping,
        });
    }
    for m in l.menus.iter().filter(|m| used_menus.contains(&m.id)) {
        layers.push(menu_layer(&m.id, m.stick, m.activation));
    }
    layers.sort_by(|a, b| a.name.cmp(&b.name));
    let calibration = cal
        .filter(|_| feat.stick_calibration)
        .and_then(CalibrationOut::of);
    if entries.is_empty() && layers.is_empty() && calibration.is_none() {
        return Generated {
            refused,
            ..neutral()
        };
    }
    entries.sort_by_cached_key(canonical);
    let mut canon: Vec<String> = entries.iter().map(canonical).collect();
    // layers go into the hash only when present, so a plain profile keeps its name (sets with equal text are equal profiles)
    for lay in &layers {
        canon.push(format!("layer:{}", lay.name));
        canon.extend(lay.mapping.iter().map(canonical));
    }
    // like the layers: only when present, so every other profile keeps its name
    if let Some(c) = &calibration {
        canon.push(format!(
            "calibration:{}",
            serde_json::to_string(c).unwrap_or_default()
        ));
    }
    let h = fnv1a64(canon.join("\n").as_bytes());
    let name = format!("lco-{:08x}", (h >> 32) as u32);
    let yaml = render(&name, &entries, &layers, calibration.as_ref());
    Generated {
        name,
        yaml,
        refused,
    }
}

#[cfg(test)]
#[path = "layout_profile_tests.rs"]
mod tests;
