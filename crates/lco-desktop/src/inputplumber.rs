//! InputPlumber: the controllers it manages (player order, on/off for games, bluetooth power-off) over
//! the system bus, and the user's choices kept across restarts. Blocking API for worker threads.
//!
//! Nothing here touches the real bus in test mode ([`crate::fakes_required`]): [`select`] gives the
//! logging [`Fake`] and [`keep`] does nothing.

use crate::bus;
use futures_util::StreamExt;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use zbus::zvariant::OwnedValue;
use zbus::{Connection, Proxy};

use crate::activate::es;
use crate::layout::PadOpts;
use crate::layout_profile::LcoFeatures;
pub use crate::pad_power::OffHow;
use crate::playing::{CHANGES_TYPES, KEEPS_PLAYERS};

pub(crate) const DEST: &str = "org.shadowblip.InputPlumber";
const ROOT: &str = "/org/shadowblip/InputPlumber";
const MANAGER: &str = "/org/shadowblip/InputPlumber/Manager";
const MANAGER_IFACE: &str = "org.shadowblip.InputManager";
pub(crate) const COMPOSITE_IFACE: &str = "org.shadowblip.Input.CompositeDevice";
const TARGET_IFACE: &str = "org.shadowblip.Input.Target";
const EVENT_IFACE: &str = "org.shadowblip.Input.Source.EventDevice";
/// On a composite whose OutputCapabilities hold ForceFeedback: Rumble(d 0..1) and Stop().
const RUMBLE_IFACE: &str = "org.shadowblip.Output.ForceFeedback";
/// How hard and how long `identify` shakes a pad. Below 1.0: the DualSense driver of 0.85 wraps
/// full scale to almost nothing.
const RUMBLE_LEVEL: f64 = 0.7;
const RUMBLE_FOR: Duration = Duration::from_millis(450);
const SOURCE_PREFIX: &str = "/org/shadowblip/InputPlumber/devices/source/";
/// BTN_SOUTH: a source that has it is a gamepad.
const BTN_SOUTH: u16 = 304;
/// What a pad gets when it is turned on and nothing was remembered: InputPlumber's own default for
/// generic pads (`65-generic_gamepad.yaml`). Mouse and keyboard stay in it so layouts that press keys
/// or move the pointer keep working after the console turns a pad off and on.
pub const DEFAULT_TARGETS: [&str; 3] = ["xb360", "mouse", "keyboard"];

fn default_targets() -> Vec<String> {
    DEFAULT_TARGETS.iter().map(|t| (*t).to_owned()).collect()
}

/// The target types `set_on(true)` gives back: the remembered ones, else [`DEFAULT_TARGETS`].
fn types_to_restore(saved: &Saved, key: &str) -> Vec<String> {
    saved
        .types_of(key)
        .filter(|t| !t.is_empty())
        .cloned()
        .unwrap_or_else(|| base_targets(saved, key))
}

/// The "PlayStation Controller Support" values: Off keeps the Xbox pad (the default targets).
pub const PS_OFF: &str = "off";
/// DualSense target.
pub const PS_DS5: &str = "ds5";
/// DualSense Edge target.
pub const PS_DS5_EDGE: &str = "ds5-edge";

/// The target type a Sony pad gets under the global PlayStation setting `mode` (None or an unknown
/// value is Off).
pub fn ps_target(mode: Option<&str>) -> &'static str {
    match mode {
        Some(PS_DS5) => "ds5",
        Some(PS_DS5_EDGE) => "ds5-edge",
        _ => "xb360",
    }
}

/// The targets a pad gets when it is turned on with nothing remembered: the default set, with the
/// gamepad of a Sony pad as the global PlayStation setting says.
fn base_targets(saved: &Saved, key: &str) -> Vec<String> {
    let mut t = default_targets();
    if is_sony_key(key) {
        t[0] = ps_target(saved.ps_global.as_deref()).to_owned();
    }
    t
}

/// `types` with the gamepad target of a Sony pad as `mode` wants it: None when it already is.
fn ps_retarget(types: &[String], mode: Option<&str>) -> Option<Vec<String>> {
    let want = ps_target(mode);
    let has_gamepad = types.iter().any(|t| GAMEPAD_TYPES.contains(&t.as_str()));
    if !has_gamepad || types.iter().any(|t| t == want) {
        return None;
    }
    let mut out = vec![want.to_owned()];
    out.extend(
        types
            .iter()
            .filter(|t| !GAMEPAD_TYPES.contains(&t.as_str()))
            .cloned(),
    );
    Some(out)
}

fn key_vendor(key: &str) -> &str {
    key.get(..4).unwrap_or("")
}

/// A pad key of a Sony controller ("054c:...").
pub fn is_sony_key(key: &str) -> bool {
    key_vendor(key).eq_ignore_ascii_case(VENDOR_SONY)
}

/// A pad key of a Nintendo controller ("057e:...").
pub fn is_nintendo_key(key: &str) -> bool {
    key_vendor(key).eq_ignore_ascii_case(VENDOR_NINTENDO)
}

/// The product id of a pad key ("vvvv:pppp@..." gives "pppp").
fn key_product(key: &str) -> &str {
    key.get(5..9).unwrap_or("")
}
/// IdBustype of a bluetooth device.
const BUS_BLUETOOTH: &str = "5";
/// The interface of a gamepad target device: its `DevNodes` (the evdev nodes it made) come from the
/// patched InputPlumber only.
const GAMEPAD_IFACE: &str = "org.shadowblip.Input.Gamepad";
/// Target device types that are a gamepad: the one a PlayStation setting swaps for another.
const GAMEPAD_TYPES: [&str; 11] = [
    "xb360",
    "ds5",
    "ds5-edge",
    "xbox-elite",
    "xbox-series",
    "deck",
    "deck-uhid",
    "gamepad",
    "unified-gamepad",
    "hori-steam",
    "8bitdo-u2",
];
/// The vendor id of Sony in a pad key.
const VENDOR_SONY: &str = "054c";
/// The vendor id of Nintendo in a pad key.
const VENDOR_NINTENDO: &str = "057e";

/// One controller InputPlumber manages.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Pad {
    /// The CompositeDevice object path: the handle for the calls below.
    pub path: String,
    /// What to call it: the gamepad source's Name (trimmed), else the composite's Name.
    pub name: String,
    /// Stable across replug/restart: "vvvv:pppp@<UniqueId or PhysPath>" of the gamepad source.
    pub key: String,
    /// Games see it (it has target devices).
    pub on: bool,
    /// On the bluetooth bus (IdBustype 5) with a MAC: `power_off` can turn it off.
    pub wireless: bool,
    /// InputPlumber can rumble it: `identify` works.
    pub rumble: bool,
    /// The name the user gave it (`controllers.json`), filled by [`Plumber::state`] of the real client.
    pub custom_name: Option<String>,
    /// The evdev nodes of its virtual gamepad (`/dev/input/eventN`): InputPlumber's `DevNodes`
    /// property, which only the updated InputPlumber has. Empty when absent or unreadable.
    pub dev_nodes: Vec<String>,
    /// The controller dropped out, but InputPlumber keeps the player and the virtual gamepad for it, so that a
    /// running game loses nothing. Such a pad is on and has its place among the players.
    pub empty: bool,
}

impl Pad {
    /// What the UI calls it: the name the user gave it, else [`short_pad_name`] of the device name.
    pub fn display_name(&self) -> String {
        match self.custom_name.as_deref().map(str::trim) {
            Some(n) if !n.is_empty() => n.to_owned(),
            _ => short_pad_name(&self.name),
        }
    }

    /// The pad is a Sony one (by its key).
    pub fn is_sony(&self) -> bool {
        is_sony_key(&self.key)
    }

    /// Which controller the tester draws for it: see [`pad_model`].
    pub fn model(&self) -> &'static str {
        pad_model(&self.key, &self.name)
    }
}

/// Which controller a pad looks like, for the tester's drawing: "ds4" (DualShock 4), "dualsense"
/// (DualSense and DualSense Edge), else "xbox" (Xbox pads, GameSir and other Xbox-shaped pads, Nintendo
/// Pro, and anything unknown). By the Sony product ids of the kernel's hid-playstation (the same on
/// USB and Bluetooth), then by the name for a Sony pad whose id is not one of them.
pub fn pad_model(key: &str, name: &str) -> &'static str {
    if is_sony_key(key) {
        match key_product(key).to_ascii_lowercase().as_str() {
            // DualShock 4 v1, v2, the wireless adapter (the pad behind it), the Strikepad grip
            "05c4" | "09cc" | "0ba0" | "05c5" => return "ds4",
            // DualSense, DualSense Edge
            "0ce6" | "0df2" => return "dualsense",
            _ => {}
        }
    }
    let n = name.to_ascii_lowercase();
    if n.contains("dualsense") {
        "dualsense"
    } else if n.contains("dualshock 4") || n.contains("dualshock4") {
        "ds4"
    } else {
        "xbox"
    }
}

/// A pad's name as the lists show it: "DualSense Wireless Controller" is "DualSense" (the rows are
/// short). A name that is only "Wireless Controller" is Sony's own for the DualShock 4: kept.
pub fn short_pad_name(name: &str) -> String {
    let n = name.trim();
    let n = n
        .strip_prefix("Sony Interactive Entertainment ")
        .unwrap_or(n);
    match n.strip_suffix(" Wireless Controller") {
        Some(rest) if !rest.trim().is_empty() => rest.trim().to_string(),
        _ => n.to_string(),
    }
}

/// What InputPlumber looks like now.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct State {
    /// ManageAllDevices.
    pub managing: bool,
    /// Player order: the `on` pads in GamepadOrder order, then the off pads (by path).
    pub pads: Vec<Pad>,
}

/// A client of InputPlumber. Calls block; use them from worker threads.
pub trait Plumber: Send {
    /// Err(text) when InputPlumber is not running / not reachable (the overlay then hides the row).
    fn state(&self) -> Result<State, String>;
    /// The player asks for this order of the composite paths (the on pads). In a running game everybody gets the
    /// virtual pad that goes with the new place, of whatever type it is ([`TRADES_PLACES`]). Saves the keys' order.
    fn set_order(&self, paths: &[String]) -> Result<(), String>;
    /// Puts an order back that InputPlumber forgot. Nobody asked for it just now, so nobody in a running game gets
    /// another virtual pad because of it: the ones the game has keep their order until it ends. Saves the keys' order.
    fn restore_order(&self, paths: &[String]) -> Result<(), String> {
        self.set_order(paths)
    }
    /// One pad on/off for games. Off: remembers its target types then removes its targets. On: gives
    /// the remembered types back (else [`DEFAULT_TARGETS`]), then puts the saved order back. Saves.
    fn set_on(&self, path: &str, on: bool) -> Result<(), String>;
    /// ManageAllDevices. Saves.
    fn set_managing(&self, on: bool) -> Result<(), String>;
    /// Bluetooth pads: turn the pad off. Its own off command first when its kind has one (Nintendo,
    /// DualSense: [`crate::pad_power`]), then the BlueZ device with the pad's MAC is disconnected. Says
    /// whether the command went out, the kind has none, or it failed. Err for a wired pad.
    fn power_off(&self, path: &str) -> Result<OffHow, String>;
    /// [`Plumber::power_off`] waiting at most `within` for the pad to drop the link after its command
    /// (the console's exit has a budget of its own). A client without a wait ignores `within`.
    fn power_off_within(&self, path: &str, within: Duration) -> Result<OffHow, String> {
        let _ = within;
        self.power_off(path)
    }
    /// Shows which pad this is: a short rumble (on or off for games). Err when it cannot rumble.
    fn identify(&self, path: &str) -> Result<(), String>;
    /// LoadProfileFromYaml: makes `yaml` (a DeviceProfile; JSON is fine) the mapping of the composite.
    /// A profile survives target changes but not the composite being re-created.
    fn load_profile(&self, path: &str, yaml: &str) -> Result<(), String>;
    /// The composite's ProfileName: "Default" when fresh or after an InputPlumber restart.
    fn profile_name(&self, path: &str) -> Result<String, String>;
    /// The composites that still have a gamepad target although their device is gone ([`orphan_paths`]).
    /// They are in no pad list (a pad is known by its device). A client that cannot tell has none.
    fn orphans(&self) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    /// Removes the composite at `path` with its targets when it (still) has no device: Ok(true) when it
    /// was removed, Ok(false) when it has a device again and was left alone.
    fn stop_orphan(&self, path: &str) -> Result<bool, String> {
        let _ = path;
        Ok(false)
    }
    /// The target device types the composite is set up with (`xb360`, `mouse`, `keyboard`, ...; empty = the
    /// pad is off for games). The layout editor and [`crate::layout_apply`] read them for `Caps`. In a game it can
    /// play on a virtual pad of another type for a while ([`Plumber::set_order`]): that is not in here.
    fn target_types(&self, path: &str) -> Result<Vec<String>, String>;
    /// [`Plumber::target_types`] of every composite in one read: (path, types). The default asks pad by pad;
    /// the real client does one bus read for all pads.
    fn all_target_types(&self) -> Result<Vec<(String, Vec<String>)>, String> {
        let s = self.state()?;
        s.pads
            .iter()
            .map(|p| Ok((p.path.clone(), self.target_types(&p.path)?)))
            .collect()
    }
    /// Game rumble of one pad on or off (ForceFeedback `Enabled`, which InputPlumber forgets when the
    /// composite is re-created: [`apply_prefs`] puts it back). Does not save: the caller keeps
    /// [`PadPrefs::rumble_off`]. Err when the pad cannot rumble.
    fn set_rumble(&self, path: &str, on: bool) -> Result<(), String> {
        let _ = (path, on);
        Err("not supported".to_owned())
    }
    /// ForceFeedback `Enabled` of a pad; None when it has none (cannot rumble, or not readable).
    fn rumble_enabled(&self, path: &str) -> Option<bool> {
        let _ = path;
        None
    }
    /// ForceFeedback `Stop` on every composite that has it: a game that was just paused cannot end the vibration
    /// it started. One that refuses does not keep the others from being told. Each is told only while `wanted` says
    /// yes: the game may run again before InputPlumber got to it. A client that cannot does nothing.
    fn stop_rumble(&self, wanted: &dyn Fn() -> bool) -> Result<(), String> {
        let _ = wanted;
        Ok(())
    }
    /// Names the pad with this key (`name` trimmed; empty takes the name away). Saves.
    fn rename(&self, key: &str, name: &str) -> Result<(), String> {
        let _ = (key, name);
        Err("not supported".to_owned())
    }
    /// The global PlayStation setting ([`PS_OFF`], [`PS_DS5`], [`PS_DS5_EDGE`]): saves it and gives the
    /// pads that are on and Sony their new gamepad target (InputPlumber recreates them, 2-7 s). A pad
    /// that is off gets it when it is turned on. Err when InputPlumber lacks that target.
    fn set_ps_support(&self, mode: &str) -> Result<(), String> {
        let _ = mode;
        Err("not supported".to_owned())
    }
    /// Like [`Plumber::set_ps_support`] but does not save: only the support check and the live
    /// retarget. [`apply_prefs`] uses it to put a choice that is already saved back; saving from there
    /// would write a stale copy over a newer choice.
    fn apply_ps_support(&self, mode: &str) -> Result<(), String> {
        self.set_ps_support(mode)
    }
    /// The target device ids InputPlumber can create (Manager `SupportedTargetDeviceIds`); empty
    /// when unknown.
    fn supported_target_ids(&self) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    /// True when InputPlumber is the updated one: some gamepad target publishes `DevNodes`. The gate
    /// of the dead zones, the idle shutdown and the live input view.
    fn supports_devnodes(&self) -> bool {
        false
    }
    /// Like [`Plumber::supports_devnodes`] but None when it cannot be told now: the bus failed, or no
    /// pad has a gamepad target yet (just connected). The calibration must not be dropped on that.
    fn probe_devnodes(&self) -> Option<bool> {
        Some(self.supports_devnodes())
    }
    /// What the running InputPlumber can do beyond stock (the Manager's `LcoFeatures` property; a stock
    /// InputPlumber, or one that cannot be read now, has none).
    fn probe_features(&self) -> LcoFeatures {
        LcoFeatures::NONE
    }
    /// True when InputPlumber reorders by moving its virtual pads between controllers (`slot-swap` in
    /// `LcoFeatures`): nothing disconnects and the order is in place when [`Plumber::set_order`]
    /// returns, so nothing has to wait for the pads to come back. Stock InputPlumber recreates every
    /// virtual pad, which takes over a second.
    fn orders_in_place(&self) -> bool {
        false
    }
    /// Whether a game can have Xbox controllers only ([`crate::playing`]).
    fn changes_types(&self) -> bool {
        false
    }
    /// SendEvent: writes one event (`Keyboard:KeyW`, `Mouse:Button:Left`) straight to the composite's
    /// targets; `down` is a press (true) or a release (false). Err when not supported or not reachable.
    fn send_event(&self, path: &str, name: &str, down: bool) -> Result<(), String> {
        let _ = (path, name, down);
        Err("not supported".to_owned())
    }
    /// SendButtonChord: presses `keys` in order and releases them in reverse (keyboard events only).
    fn send_chord(&self, path: &str, keys: &[String]) -> Result<(), String> {
        let _ = (path, keys);
        Err("not supported".to_owned())
    }
    /// The D-Bus target devices of a composite (its `DbusDevices` property): the paths whose `InputEvent`
    /// signal carries the pad's `lco_*` events. Empty when none or not readable.
    fn dbus_target_paths(&self, path: &str) -> Vec<String> {
        let _ = path;
        Vec::new()
    }
}

/// What the running InputPlumber was last found to be able to do ([`Plumber::probe_features`]); set by
/// [`keep`] after the settle of every InputPlumber (re)start, read by [`crate::layout_apply`] (the
/// features are part of the wanted profile, so an upgrade reloads the pads' profiles).
static FEATURES: Mutex<LcoFeatures> = Mutex::new(LcoFeatures::NONE);

/// [`set_features`] ran: [`features`] is an answer, not a guess.
static FEATURES_KNOWN: AtomicBool = AtomicBool::new(false);

/// The cached [`LcoFeatures`] (none until the first probe).
pub fn features() -> LcoFeatures {
    *FEATURES.lock().unwrap_or_else(|e| e.into_inner())
}

/// Stores a probe result; true when it differs from what was cached.
pub fn set_features(f: LcoFeatures) -> bool {
    let mut g = FEATURES.lock().unwrap_or_else(|e| e.into_inner());
    let changed = *g != f;
    *g = f;
    FEATURES_KNOWN.store(true, Ordering::SeqCst);
    changed
}

/// Asks InputPlumber what it can do when nobody did yet. A pass that runs before [`keep`]'s first settle must not
/// take a corrected pad for one whose InputPlumber cannot correct it, and load the plain profile for a moment.
pub fn probe_features_once(p: &dyn Plumber) {
    if !FEATURES_KNOWN.load(Ordering::SeqCst) {
        set_features(p.probe_features());
    }
}

/// The features a Manager `LcoFeatures` list stands for: `layers` brings the set switch, the menus need the
/// analog target as well (the profile compile gates the same way).
pub fn features_from_names(names: &[String]) -> LcoFeatures {
    let has = |n: &str| names.iter().any(|x| x == n);
    let layers = has("layers");
    let analog = has("analog");
    LcoFeatures {
        layers,
        sets: layers,
        menus: layers && analog,
        barrier: has("barrier"),
        analog,
        stick_calibration: has("stick-calibration"),
        quiet_menus: false,
    }
}

/// Presses and lets go of one key (`KeyEnter`) through the keyboard target of the first pad that games
/// see, as a real keyboard would: the window in front gets it. Blocks for some milliseconds. Err
/// when InputPlumber is not there, no pad is on, or it cannot send events (stock InputPlumber).
pub fn tap_key(key: &str) -> Result<(), String> {
    tap_key_with(&*select(), key, Duration::from_millis(TAP_HOLD_MS))
}

/// How long [`tap_key`] holds the key down.
const TAP_HOLD_MS: u64 = 20;

/// [`tap_key`] on a given client. A release that fails is tried again: a key left down repeats.
pub fn tap_key_with(p: &dyn Plumber, key: &str, hold: Duration) -> Result<(), String> {
    let st = p.state()?;
    let pad = st
        .pads
        .iter()
        .find(|p| p.on)
        .ok_or_else(|| "no pad is on".to_owned())?;
    let name = format!("Keyboard:{key}");
    p.send_event(&pad.path, &name, true)?;
    std::thread::sleep(hold);
    let mut up = p.send_event(&pad.path, &name, false);
    for _ in 0..3 {
        if up.is_ok() {
            break;
        }
        std::thread::sleep(hold);
        up = p.send_event(&pad.path, &name, false);
    }
    up
}

/// The real client, or the fake when `crate::fakes_required()`.
pub fn select() -> Box<dyn Plumber> {
    select_with(crate::fakes_required())
}

fn select_with(fakes: bool) -> Box<dyn Plumber> {
    if fakes {
        Box::new(Fake::new(Fake::demo()))
    } else {
        Box::new(Real::default())
    }
}

// ---------------------------------------------------------------------------------------------
// What the user chose

/// What the user chose about one pad (by pad key).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PadPrefs {
    /// The name the user gave it.
    pub name: Option<String>,
    /// Game rumble is off.
    pub rumble_off: bool,
    /// Prompts show the universal four-dot glyphs.
    pub universal_glyphs: bool,
}

impl PadPrefs {
    /// Nothing chosen: not written to the file.
    pub fn is_default(&self) -> bool {
        self.name.as_deref().is_none_or(|n| n.trim().is_empty())
            && !self.rumble_off
            && !self.universal_glyphs
    }
}

/// What the user chose, kept across restarts: `$XDG_CONFIG_HOME/lutris-console/controllers.json`.
///
/// Only values that are not the default are written; a file written by an older build reads with the
/// defaults, and keys this build does not know are kept when the file is written again.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Saved {
    /// Keys in player order.
    pub order: Vec<String>,
    /// Pads turned off: key -> the target types to give back.
    pub off: Vec<(String, Vec<String>)>,
    /// ManageAllDevices as the user last set it here; None = never touched (leave InputPlumber alone).
    pub managing: Option<bool>,
    /// Per pad (by pad key).
    pub pads: BTreeMap<String, PadPrefs>,
    /// Minutes of no input after which a Bluetooth pad is turned off; None = the default (15), 0 = never.
    pub idle_minutes: Option<u32>,
    /// Turn the Bluetooth pads off when the console exits.
    pub off_on_exit: bool,
    /// The PlayStation setting the user chose: "off", "ds5", "ds5-edge". None = never chosen, and then
    /// the stock targets of Sony pads are left alone ("off" is a choice and forces the Xbox pad).
    pub ps_global: Option<String>,
    /// Guide button chords: None = the default (on).
    pub chords_enabled: Option<bool>,
    /// Chord partner button token -> action token; empty = the defaults.
    pub chords: Vec<(String, String)>,
    /// Combine Joy-Con pairs (experimental).
    pub joycon_combine: bool,
    /// Keys of the file this build does not know, written back as they were.
    extra: serde_json::Map<String, serde_json::Value>,
}

/// The keys of the file this build knows.
const KNOWN_KEYS: [&str; 10] = [
    "order",
    "off",
    "managing",
    "pads",
    "idle_minutes",
    "off_on_exit",
    "ps_global",
    "chords_enabled",
    "chords",
    "joycon_combine",
];

impl Saved {
    /// The file's place: `XDG_CONFIG_HOME` if it is absolute, else `~/.config`.
    pub fn default_path() -> Option<PathBuf> {
        let base = match std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from) {
            Some(p) if p.is_absolute() => p,
            _ => PathBuf::from(std::env::var_os("HOME").filter(|h| !h.is_empty())?).join(".config"),
        };
        Some(base.join("lutris-console").join("controllers.json"))
    }

    /// Reads the file; nothing (or a broken file) gives the empty choice.
    pub fn load() -> Saved {
        Self::default_path()
            .map(|p| Self::load_from(&p))
            .unwrap_or_default()
    }

    /// Writes the file. Does not lock: to change what is on disk use [`Saved::update`].
    pub fn save(&self) -> std::io::Result<()> {
        let p = Self::default_path()
            .ok_or_else(|| std::io::Error::other("no home or config directory"))?;
        self.save_to(&p)
    }

    /// Reads the file under an exclusive `flock` on `controllers.json.lock`, lets `f` change it and
    /// writes it atomically: two writers (the console, the overlay, a worker) never lose each
    /// other's change.
    pub fn update<R>(f: impl FnOnce(&mut Saved) -> R) -> std::io::Result<R> {
        let p = Self::default_path()
            .ok_or_else(|| std::io::Error::other("no home or config directory"))?;
        Self::update_at(&p, f)
    }

    /// [`Saved::update`] on a given file.
    pub fn update_at<R>(path: &Path, f: impl FnOnce(&mut Saved) -> R) -> std::io::Result<R> {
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
            let e = std::io::Error::last_os_error();
            if e.kind() != std::io::ErrorKind::Interrupted {
                return Err(e);
            }
        }
        // an unreadable file stops here: it is never replaced by a default
        let mut s = Self::read_at(path, true)?;
        let r = f(&mut s);
        s.save_to(path)?;
        Ok(r)
        // `lock` closes here and releases the flock
    }

    /// [`Saved::load`] from a given file. Never fails and never touches the file: a file that cannot be
    /// read or is broken reads as empty and stays where it is (only [`Saved::update_at`], under the
    /// lock, moves a broken file aside).
    pub fn load_from(path: &Path) -> Saved {
        Self::try_load_from(path).unwrap_or_else(|e| {
            warn_once(path, format!("cannot be read ({e}): starting empty"));
            Saved::default()
        })
    }

    /// Reads the file without moving anything. A missing file, and one that is not valid JSON or not
    /// UTF-8, read as empty; `Err` only when the file exists and cannot be read (permissions, I/O, a
    /// folder): a caller that writes must not go on, or it would replace a file it never saw.
    pub fn try_load_from(path: &Path) -> std::io::Result<Saved> {
        Self::read_at(path, false)
    }

    /// [`Saved::try_load_from`]; with `move_aside` a broken file is renamed to `.broken`, then
    /// `.broken.1`, `.broken.2`, ... (never over an earlier copy). Only for a caller that holds the lock.
    fn read_at(path: &Path, move_aside: bool) -> std::io::Result<Saved> {
        let parsed = match std::fs::read(path) {
            Ok(bytes) => String::from_utf8(bytes)
                .map_err(|e| e.to_string())
                .and_then(|t| {
                    serde_json::from_str::<serde_json::Value>(&t).map_err(|e| e.to_string())
                }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Saved::default()),
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => Err(e.to_string()),
            Err(e) => return Err(e),
        };
        let v = match parsed {
            Ok(v) => v,
            Err(why) => {
                if !move_aside {
                    warn_once(path, format!("is broken ({why}): starting empty"));
                    return Ok(Saved::default());
                }
                let mut broken = path.with_extension("json.broken");
                let mut n = 0u32;
                while broken.exists() {
                    n += 1;
                    broken = path.with_extension(format!("json.broken.{n}"));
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
                return Ok(Saved::default());
            }
        };
        let strings = |v: &serde_json::Value| -> Vec<String> {
            v.as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|s| s.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default()
        };
        let off = v["off"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|o| Some((o["key"].as_str()?.to_owned(), strings(&o["types"]))))
                    .collect()
            })
            .unwrap_or_default();
        let pads = v["pads"]
            .as_object()
            .map(|m| {
                m.iter()
                    .map(|(k, p)| {
                        let prefs = PadPrefs {
                            name: p["name"]
                                .as_str()
                                .map(str::trim)
                                .filter(|n| !n.is_empty())
                                .map(str::to_owned),
                            rumble_off: p["rumble_off"].as_bool().unwrap_or(false),
                            universal_glyphs: p["universal_glyphs"].as_bool().unwrap_or(false),
                        };
                        (k.clone(), prefs)
                    })
                    .filter(|(_, p)| !p.is_default())
                    .collect()
            })
            .unwrap_or_default();
        let chords = v["chords"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|c| {
                        let c = c.as_array()?;
                        Some((
                            c.first()?.as_str()?.to_owned(),
                            c.get(1)?.as_str()?.to_owned(),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let extra = v
            .as_object()
            .map(|m| {
                m.iter()
                    .filter(|(k, _)| !KNOWN_KEYS.contains(&k.as_str()))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect()
            })
            .unwrap_or_default();
        Ok(Saved {
            order: strings(&v["order"]),
            off,
            managing: v["managing"].as_bool(),
            pads,
            idle_minutes: v["idle_minutes"]
                .as_u64()
                .and_then(|m| u32::try_from(m).ok()),
            off_on_exit: v["off_on_exit"].as_bool().unwrap_or(false),
            ps_global: v["ps_global"].as_str().map(str::to_owned),
            chords_enabled: v["chords_enabled"].as_bool(),
            chords,
            joycon_combine: v["joycon_combine"].as_bool().unwrap_or(false),
            extra,
        })
    }

    /// [`Saved::save`] to a given file: a temp file next to it (synced), then a rename.
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        use serde_json::{Map, Value, json};
        let off: Vec<Value> = self
            .off
            .iter()
            .map(|(k, t)| json!({"key": k, "types": t}))
            .collect();
        let mut v: Map<String, Value> = self.extra.clone();
        v.insert("order".into(), json!(self.order));
        v.insert("off".into(), Value::Array(off));
        if let Some(m) = self.managing {
            v.insert("managing".into(), Value::Bool(m));
        }
        let pads: Map<String, Value> = self
            .pads
            .iter()
            .filter(|(_, p)| !p.is_default())
            .map(|(k, p)| {
                let mut o = Map::new();
                if let Some(n) = p.name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
                    o.insert("name".into(), json!(n));
                }
                if p.rumble_off {
                    o.insert("rumble_off".into(), Value::Bool(true));
                }
                if p.universal_glyphs {
                    o.insert("universal_glyphs".into(), Value::Bool(true));
                }
                (k.clone(), Value::Object(o))
            })
            .collect();
        if !pads.is_empty() {
            v.insert("pads".into(), Value::Object(pads));
        }
        if let Some(m) = self.idle_minutes {
            v.insert("idle_minutes".into(), json!(m));
        }
        if self.off_on_exit {
            v.insert("off_on_exit".into(), Value::Bool(true));
        }
        if let Some(p) = &self.ps_global {
            v.insert("ps_global".into(), json!(p));
        }
        if let Some(c) = self.chords_enabled {
            v.insert("chords_enabled".into(), Value::Bool(c));
        }
        if !self.chords.is_empty() {
            let pairs: Vec<Value> = self.chords.iter().map(|(b, a)| json!([b, a])).collect();
            v.insert("chords".into(), Value::Array(pairs));
        }
        if self.joycon_combine {
            v.insert("joycon_combine".into(), Value::Bool(true));
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(&Value::Object(v))?;
        crate::atomic::atomic_write(path, text.as_bytes())
    }

    /// The prefs of one pad (None = nothing chosen).
    pub fn pad(&self, key: &str) -> Option<&PadPrefs> {
        self.pads.get(key)
    }

    /// The prefs of one pad, made when there are none; remove an empty one with [`Saved::tidy`].
    pub fn pad_mut(&mut self, key: &str) -> &mut PadPrefs {
        self.pads.entry(key.to_owned()).or_default()
    }

    /// Drops prefs that are all default.
    pub fn tidy(&mut self) {
        self.pads.retain(|_, p| !p.is_default());
    }

    fn types_of(&self, key: &str) -> Option<&Vec<String>> {
        self.off.iter().find(|(k, _)| k == key).map(|(_, t)| t)
    }

    fn forget_off(&mut self, key: &str) {
        self.off.retain(|(k, _)| k != key);
    }

    fn remember_off(&mut self, key: &str, types: Vec<String>) {
        self.forget_off(key);
        self.off.push((key.to_owned(), types));
    }

    /// The given keys first, then the keys that were saved and are not among them (off pads keep a place).
    fn with_order(&mut self, keys: Vec<String>) {
        let old = std::mem::take(&mut self.order);
        self.order = keys;
        for k in old {
            if !self.order.contains(&k) {
                self.order.push(k);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Pure logic

/// The paths of `pads` (`(path, key)`, in their current order) in the saved order: known keys first, in
/// the saved order, then the others in their current order.
fn merge_order(saved: &[String], pads: &[(String, String)]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(pads.len());
    let mut used = vec![false; pads.len()];
    for k in saved {
        if let Some(i) = (0..pads.len()).find(|&i| !used[i] && pads[i].1 == *k) {
            used[i] = true;
            out.push(pads[i].0.clone());
        }
    }
    for (i, p) in pads.iter().enumerate() {
        if !used[i] {
            out.push(p.0.clone());
        }
    }
    out
}

/// The on pads first (in their order), then the off pads by path.
fn normalize(pads: &mut Vec<Pad>) {
    let (mut on, mut off): (Vec<Pad>, Vec<Pad>) =
        std::mem::take(pads).into_iter().partition(|p| p.on);
    off.sort_by(|a, b| a.path.cmp(&b.path));
    on.append(&mut off);
    *pads = on;
}

/// Polls `p.state()` every `step` (up to `max`) until the set of pads (path and on/off) is the same
/// for two reads in a row, and returns that state. Each ManageAllDevices or order change makes
/// InputPlumber destroy and recreate pads, so changes are only safe on a still set. Returns the last
/// state read when it never settles; Err only when no read worked.
pub fn settle(p: &dyn Plumber, step: Duration, max: Duration) -> Result<State, String> {
    let shape = |s: &State| -> Vec<(String, bool)> {
        let mut v: Vec<_> = s.pads.iter().map(|x| (x.path.clone(), x.on)).collect();
        v.sort();
        v
    };
    let started = std::time::Instant::now();
    let mut last: Result<State, String> = p.state();
    let mut prev = last.as_ref().ok().map(shape);
    while started.elapsed() < max {
        std::thread::sleep(step);
        let now = p.state();
        let cur = now.as_ref().ok().map(shape);
        // Right after ManageAllDevices=true InputPlumber can answer "no pads" twice before it has
        // adopted any: with no pad seen, keep waiting for half the time before calling that still.
        let empty = cur.as_ref().is_some_and(|v| v.is_empty());
        let early = !step.is_zero() && empty && started.elapsed() < max / 2;
        let stable = cur.is_some() && cur == prev && !early;
        if now.is_ok() || last.is_err() {
            last = now;
        }
        if stable {
            break;
        }
        prev = cur;
    }
    last
}

/// The poll step of [`settle`]: none in test mode (the fake is always still).
fn settle_step() -> Duration {
    if crate::fakes_required() {
        Duration::ZERO
    } else {
        Duration::from_millis(200)
    }
}

const SETTLE_MAX: Duration = Duration::from_secs(3);

/// Put the saved choices back on `p`'s current state: managing (if Some and different), off pads
/// that came back on, then the saved order (only if it differs). Pads with keys not in `order` keep
/// their place after the known ones. Never turns the last pad that is on off. Idempotent: a second
/// call finds nothing to do. Returns what it did, for the log.
pub fn apply_saved(p: &dyn Plumber, saved: &Saved) -> Result<Vec<String>, String> {
    let mut did = Vec::new();
    let mut s = p.state()?;
    if let Some(m) = saved.managing
        && m != s.managing
    {
        p.set_managing(m)?;
        did.push(format!("managing {m}"));
        s = if m {
            // The pads come back one by one: wait for them before touching off/order.
            settle(p, settle_step(), SETTLE_MAX)?
        } else {
            p.state()?
        };
    }
    if !s.managing {
        return Ok(did);
    }
    let mut changed = false;
    let mut on_count = s.pads.iter().filter(|x| x.on && !x.empty).count();
    for pad in s.pads.iter().filter(|x| x.on && !x.empty) {
        if saved.types_of(&pad.key).is_some() && on_count > 1 {
            p.set_on(&pad.path, false)?;
            on_count -= 1;
            did.push(format!("{} off", pad.name));
            changed = true;
        }
    }
    if changed {
        s = p.state()?;
    }
    let now: Vec<(String, String)> = s
        .pads
        .iter()
        .filter(|x| x.on)
        .map(|x| (x.path.clone(), x.key.clone()))
        .collect();
    let want = merge_order(&saved.order, &now);
    let have: Vec<String> = now.into_iter().map(|(p, _)| p).collect();
    if want != have {
        p.restore_order(&want)?;
        let s = p.state()?;
        let pads_on = s.pads.iter().filter(|x| x.on).map(|x| &x.path);
        // It has to wait while a game is running
        if !pads_on.eq(&have) {
            did.push("order".to_owned());
        }
    }
    Ok(did)
}

/// Puts the per-pad choices that InputPlumber forgets when a composite is re-created back: game
/// rumble off ([`PadPrefs::rumble_off`]) and the PlayStation target of Sony pads
/// ([`Saved::ps_global`]). Idempotent: reads first and changes only what differs, so a second call
/// does nothing. Returns what it did, for the log. [`keep`] calls it after [`apply_saved`] and before
/// the layouts are applied.
pub fn apply_prefs(p: &dyn Plumber, saved: &Saved) -> Result<Vec<String>, String> {
    let mut did = Vec::new();
    let s = p.state()?;
    if !s.managing {
        return Ok(did);
    }
    for pad in s.pads.iter().filter(|x| x.rumble) {
        let off = saved.pad(&pad.key).is_some_and(|x| x.rumble_off);
        if off && p.rumble_enabled(&pad.path) == Some(true) {
            p.set_rumble(&pad.path, false)?;
            did.push(format!("{} rumble off", pad.name));
        }
    }
    // Never chosen: leave InputPlumber's own targets (a Sony pad's stock ds5) alone. Off is a choice
    // the user made (kept as Some("off")) and then keeps the Xbox pad.
    let Some(chosen) = saved.ps_global.as_deref() else {
        return Ok(did);
    };
    let ps = Some(chosen).filter(|m| *m != PS_OFF);
    let is_there = |x: &&Pad| x.on && !x.empty && x.is_sony();
    let wrong = s.pads.iter().filter(is_there).any(|x| {
        p.target_types(&x.path)
            .is_ok_and(|t| ps_retarget(&t, ps).is_some())
    });
    if wrong {
        p.apply_ps_support(ps.unwrap_or(PS_OFF))?;
        did.push(format!("playstation {}", ps.unwrap_or(PS_OFF)));
    }
    Ok(did)
}

// ---------------------------------------------------------------------------------------------
// What a pad looks like to the player

/// The look of the prompts for a pad: "xbox", "playstation", "playstation-swapped" (circle where the
/// Xbox A is: A shows circle, B cross, X triangle, Y square), "nintendo" or "universal" (four dots).
/// These are the host-set values of `Input.pad-family`.
///
/// `opts` are the pad's layout options (the Nintendo layout swaps A/B and X/Y), `prefs` its saved
/// choices (universal glyphs). Universal wins; the swap makes an Xbox or generic pad "nintendo", a
/// Sony pad "playstation-swapped" and a Nintendo-vendor pad (whose own labels already are that way)
/// "xbox"; everything else is what the vendor says: Sony "playstation", the rest "xbox".
pub fn prompt_family(pad: &Pad, opts: Option<&PadOpts>, prefs: Option<&PadPrefs>) -> &'static str {
    if prefs.is_some_and(|p| p.universal_glyphs) {
        return "universal";
    }
    let swap = opts.is_some_and(|o| o.nintendo);
    match (pad.is_sony(), is_nintendo_key(&pad.key), swap) {
        (true, _, true) => "playstation-swapped",
        (true, _, false) => "playstation",
        (false, true, true) => "xbox",
        (false, _, true) => "nintendo",
        (false, _, false) => "xbox",
    }
}

/// The pad whose look the prompts take: the one that last produced input (`last` is its path or its
/// key), else the first pad that has a choice of its own (`has_choice`), else None (the global look).
pub fn family_pad<'a>(
    pads: &'a [Pad],
    last: Option<&str>,
    has_choice: impl Fn(&Pad) -> bool,
) -> Option<&'a Pad> {
    let there = || pads.iter().filter(|p| !p.empty);
    last.and_then(|l| there().find(|p| p.path == l || p.key == l))
        .or_else(|| there().find(|p| has_choice(p)))
}

/// Where the pad that had the event node `node` in `before` is in `now`, if it has another one: with a new
/// player order pads trade their virtual gamepads. A pad whose controller is gone is not followed: somebody else plays
/// on its virtual gamepad now.
pub fn moved_node(node: &str, before: &[Pad], now: &[Pad]) -> Option<String> {
    let has_node = |p: &&Pad| p.dev_nodes.iter().any(|n| n == node);
    let path = &before.iter().find(has_node)?.path;
    let pad = now.iter().find(|p| p.path == *path && !p.empty)?;
    pad.dev_nodes.first().filter(|_| !has_node(&pad)).cloned()
}

// ---------------------------------------------------------------------------------------------
// Reading InputPlumber's objects

#[derive(Clone)]
struct RawSource {
    /// The evdev node, e.g. "/dev/input/event29": what duplicate keys are told apart by.
    device: String,
    name: String,
    vendor: String,
    product: String,
    bus: String,
    phys: String,
    unique: String,
    keys: Vec<u16>,
}

#[derive(Clone, Default)]
struct RawPad {
    path: String,
    name: String,
    sources: Vec<RawSource>,
    /// (object path, DeviceType)
    targets: Vec<(String, String)>,
    /// `TargetDeviceTypes`; None: this InputPlumber does not have it.
    set_up_types: Option<Vec<String>>,
    /// The composite has the ForceFeedback interface.
    rumble: bool,
    /// The `DevNodes` of its gamepad targets.
    dev_nodes: Vec<String>,
    /// A gamepad target of it has the `DevNodes` property at all (the updated InputPlumber).
    has_dev_nodes: bool,
    /// `SourceDevicePaths` is empty: the device it was made for is gone.
    sourceless: bool,
    /// The `Controller` it had last, also when that is gone. Only the updated InputPlumber says so.
    controller: Option<RawSource>,
}

/// Whether the updated InputPlumber is there: true when a gamepad target has `DevNodes`, false when pads
/// have gamepad targets and none has it, None while no pad has a gamepad target (nothing to judge by).
fn devnodes_verdict(raw: &[RawPad]) -> Option<bool> {
    if raw.iter().any(|r| r.has_dev_nodes) {
        return Some(true);
    }
    raw.iter()
        .any(|r| {
            r.targets
                .iter()
                .any(|t| GAMEPAD_TYPES.contains(&t.1.as_str()))
        })
        .then_some(false)
}

/// True when the composite at `path` has a target of every type in `want` (the targets InputPlumber creates
/// one after the other: `on` pads can still lack their mouse and keyboard for a moment). Any gamepad will do: a
/// game may only know another type than the pad is set up with.
fn targets_ready(raw: &[RawPad], path: &str, want: &[String]) -> bool {
    let is_gamepad = |t: &str| GAMEPAD_TYPES.contains(&t);
    let fits = |t: &str, want: &str| t == want || (is_gamepad(t) && is_gamepad(want));
    raw.iter()
        .find(|r| r.path == path)
        .is_some_and(|r| want.iter().all(|w| r.targets.iter().any(|t| fits(&t.1, w))))
}

impl RawPad {
    /// [`Plumber::target_types`]
    fn types(&self) -> Vec<String> {
        self.set_up_types.clone().unwrap_or_else(|| {
            let types = self.targets.iter().map(|t| t.1.clone());
            types.filter(|t| !t.is_empty()).collect()
        })
    }

    fn gamepad(&self) -> Option<&RawSource> {
        self.sources.iter().find(|s| s.keys.contains(&BTN_SOUTH))
    }

    fn mac(&self) -> Option<String> {
        let g = self.gamepad()?;
        (g.bus == BUS_BLUETOOTH && looks_like_mac(&g.unique)).then(|| g.unique.clone())
    }

    /// None: not a controller (no source has BTN_SOUTH).
    fn pad(&self) -> Option<Pad> {
        let g = self.gamepad()?;
        let key = pad_key(&g.vendor, &g.product, &g.unique, &g.phys);
        // the kernel has two names for it, both of other controllers
        let known = key.starts_with(G7_PRO).then_some(G7_PRO_NAME);
        let name = [known.unwrap_or(&g.name).trim(), self.name.trim()]
            .into_iter()
            .find(|n| !n.is_empty())
            .unwrap_or("Controller");
        Some(Pad {
            path: self.path.clone(),
            name: name.to_owned(),
            key,
            on: !self.targets.is_empty(),
            wireless: self.mac().is_some(),
            rumble: self.rumble,
            custom_name: None,
            dev_nodes: self.dev_nodes.clone(),
            empty: false,
        })
    }

    /// The player whose controller is gone ([`Pad::empty`]).
    fn empty_pad(&self) -> Option<Pad> {
        let is_gamepad = |t: &(String, String)| GAMEPAD_TYPES.contains(&t.1.as_str());
        if !self.sourceless || !self.targets.iter().any(is_gamepad) {
            return None;
        }
        let gone = RawPad {
            sources: vec![self.controller.clone()?],
            ..self.clone()
        };
        Some(Pad {
            wireless: false,
            rumble: false,
            empty: true,
            ..gone.pad()?
        })
    }
}

/// The GameSir G7 Pro counts as another USB device while it lies in its dock. It is the same controller, with the same
/// settings.
const G7_PRO: &str = "3537:100a";
const G7_PRO_NAME: &str = "GameSir G7 Pro";
const G7_PRO_IN_ITS_DOCK: &str = "3537:1004";

/// The pad key "vvvv:pppp@<unique, else phys>" (vendor and product as lowercase hex, 4 digits). The gyro
/// worker builds the same key from a pad's motion-sensor evdev node to find the pad it belongs to.
pub(crate) fn pad_key(vendor: &str, product: &str, unique: &str, phys: &str) -> String {
    let id = if unique.trim().is_empty() {
        phys.trim()
    } else {
        unique.trim()
    };
    let mut ids = format!("{}:{}", vendor.trim(), product.trim()).to_lowercase();
    if ids == G7_PRO_IN_ITS_DOCK {
        ids = G7_PRO.to_owned();
    }
    format!("{ids}@{id}")
}

fn looks_like_mac(s: &str) -> bool {
    let parts: Vec<&str> = s.split(':').collect();
    parts.len() == 6
        && parts
            .iter()
            .all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Sorts "/dev/input/event9" before "/dev/input/event10": the name without its trailing digits, then
/// the number.
pub(crate) fn device_sort_key(dev: &str) -> (String, u64) {
    let stem = dev.trim_end_matches(|c: char| c.is_ascii_digit());
    let n = dev[stem.len()..].parse().unwrap_or(0);
    (stem.to_owned(), n)
}

/// Build the state: the on pads in `order` (paths) order, the on pads it does not list after them, then the off pads.
/// Two pads with the same key (same vid:pid and id) get distinct ones: in order of their gamepad
/// source's DevicePath (numbers in their natural order) the first keeps the plain key, the others get "#2", "#3".
/// `keeps_players`: a pad without its device waits for it ([`KEEPS_PLAYERS`]), so it is there, but [`Pad::empty`].
fn assemble(raw: &[RawPad], order: &[String], managing: bool, keeps_players: bool) -> State {
    let mut found: Vec<(String, Pad)> = raw
        .iter()
        .filter_map(|r| match r.pad() {
            Some(pad) => Some((r.gamepad()?.device.clone(), pad)),
            None => Some((String::new(), r.empty_pad().filter(|_| keeps_players)?)),
        })
        .collect();
    found.sort_by(|a, b| {
        (a.1.empty.cmp(&b.1.empty))
            .then_with(|| device_sort_key(&a.0).cmp(&device_sort_key(&b.0)))
            .then_with(|| a.1.path.cmp(&b.1.path))
    });
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut pads: Vec<Pad> = Vec::with_capacity(found.len());
    for (_, mut p) in found {
        let n = seen.entry(p.key.clone()).or_insert(0);
        *n += 1;
        if *n > 1 {
            p.key = format!("{}#{n}", p.key);
        }
        pads.push(p);
    }
    let rank = |p: &Pad| {
        order
            .iter()
            .position(|o| *o == p.path)
            .unwrap_or(usize::MAX)
    };
    pads.sort_by(|a, b| a.path.cmp(&b.path));
    pads.sort_by_key(|p| if p.on { rank(p) } else { usize::MAX });
    normalize(&mut pads);
    State { managing, pads }
}

type Objects = HashMap<String, HashMap<String, HashMap<String, OwnedValue>>>;

fn prop<T>(o: &Objects, path: &str, iface: &str, name: &str) -> Option<T>
where
    T: TryFrom<OwnedValue>,
{
    let v = o.get(path)?.get(iface)?.get(name)?;
    v.try_clone().ok().and_then(|v| T::try_from(v).ok())
}

fn read_objects(o: &Objects) -> Vec<RawPad> {
    let mut out = Vec::new();
    for (path, ifaces) in o {
        if !ifaces.contains_key(COMPOSITE_IFACE) {
            continue;
        }
        let strs = |n: &str| prop::<Vec<String>>(o, path, COMPOSITE_IFACE, n).unwrap_or_default();
        let source_paths = strs("SourceDevicePaths");
        let controller: Option<HashMap<String, String>> =
            prop(o, path, COMPOSITE_IFACE, "Controller");
        let controller = controller.filter(|c| !c.is_empty()).map(|mut c| {
            let mut s = |n: &str| c.remove(n).unwrap_or_default();
            RawSource {
                device: String::new(),
                name: s("Name"),
                vendor: s("IdVendor"),
                product: s("IdProduct"),
                bus: s("IdBustype"),
                phys: s("PhysPath"),
                unique: s("UniqueId"),
                keys: vec![BTN_SOUTH],
            }
        });
        let sources = source_paths
            .iter()
            .filter_map(|dev| {
                let sp = format!("{SOURCE_PREFIX}{}", dev.rsplit('/').next()?);
                o.get(&sp)?.get(EVENT_IFACE)?;
                let s = |n: &str| prop::<String>(o, &sp, EVENT_IFACE, n).unwrap_or_default();
                Some(RawSource {
                    device: Some(s("DevicePath"))
                        .filter(|d| !d.is_empty())
                        .unwrap_or_else(|| dev.clone()),
                    name: s("Name"),
                    vendor: s("IdVendor"),
                    product: s("IdProduct"),
                    bus: s("IdBustype"),
                    phys: s("PhysPath"),
                    unique: s("UniqueId"),
                    keys: prop::<Vec<u16>>(o, &sp, EVENT_IFACE, "SupportedKeys")
                        .unwrap_or_default(),
                })
            })
            .collect();
        let targets: Vec<(String, String)> = strs("TargetDevices")
            .into_iter()
            .map(|t| {
                let ty = prop::<String>(o, &t, TARGET_IFACE, "DeviceType").unwrap_or_default();
                (t, ty)
            })
            .collect();
        let mut dev_nodes = Vec::new();
        let mut has_dev_nodes = false;
        for (t, _) in &targets {
            if let Some(n) = prop::<Vec<String>>(o, t, GAMEPAD_IFACE, "DevNodes") {
                has_dev_nodes = true;
                dev_nodes.extend(n);
            }
        }
        out.push(RawPad {
            path: path.clone(),
            name: prop::<String>(o, path, COMPOSITE_IFACE, "Name").unwrap_or_default(),
            sources,
            targets,
            set_up_types: prop(o, path, COMPOSITE_IFACE, "TargetDeviceTypes"),
            rumble: ifaces.contains_key(RUMBLE_IFACE),
            dev_nodes,
            has_dev_nodes,
            sourceless: source_paths.is_empty(),
            controller,
        });
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Pads whose device is gone

/// The composites that still give games a gamepad although their device is gone (no source devices). An InputPlumber
/// that looks after them itself ([`KEEPS_PLAYERS`]) is left alone.
///
/// InputPlumber keeps such a composite when the pad's device died under it before udev said so (a 2.4 GHz
/// pad switched off: the read fails first, and the removal that follows no longer finds the composite).
/// Its virtual pad stays: an Xbox pad nobody holds. A game started after that takes it for a player, and
/// as it was made first it has the lower event number, so it is player 1 and the pad in the user's hands
/// is player 2 (seen with PES 2021: no input at all). `GamepadOrder` cannot help: the kernel gives the
/// low numbers out again.
fn orphan_paths(raw: &[RawPad]) -> Vec<String> {
    raw.iter()
        .filter(|r| {
            r.sourceless
                && r.targets
                    .iter()
                    .any(|t| GAMEPAD_TYPES.contains(&t.1.as_str()))
        })
        .map(|r| r.path.clone())
        .collect()
}

/// How long a pad without its device is left alone: a dongle that re-enumerates, or a pad that drops the
/// link for a moment, gets its device back in that time and the game never sees the pad leave.
const ORPHAN_GRACE: Duration = Duration::from_secs(4);

/// Since when each composite has been without its device.
#[derive(Debug, Default)]
pub struct Orphans {
    seen: Vec<(String, std::time::Instant)>,
}

impl Orphans {
    /// `orphans`: the paths without a device at `now`. Gives the ones that have been so for `grace` (they are
    /// forgotten: the caller removes them) and, when others are still waiting, how long until the first is due.
    fn update(
        &mut self,
        orphans: &[String],
        now: std::time::Instant,
        grace: Duration,
    ) -> (Vec<String>, Option<Duration>) {
        // a pad that has its device again, or is gone altogether, starts over the next time
        self.seen.retain(|(p, _)| orphans.contains(p));
        for p in orphans {
            if !self.seen.iter().any(|(q, _)| q == p) {
                self.seen.push((p.clone(), now));
            }
        }
        let (due, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.seen)
            .into_iter()
            .partition(|(_, since)| now.saturating_duration_since(*since) >= grace);
        self.seen = wait;
        let again = self
            .seen
            .iter()
            .map(|(_, since)| grace.saturating_sub(now.saturating_duration_since(*since)))
            .min();
        (due.into_iter().map(|(p, _)| p).collect(), again)
    }
}

/// Removes the composites that have been without their device for `grace` ([`orphan_paths`]): their virtual
/// pads go, and when the pad comes back InputPlumber makes a new composite ([`keep`] then puts the order and
/// the choices back as for any new pad). Returns what it did, for the log, and when to look again (a pad
/// still inside its grace time). Never an error: with InputPlumber down there is nothing to remove.
pub fn drop_orphans(
    p: &dyn Plumber,
    seen: &mut Orphans,
    now: std::time::Instant,
    grace: Duration,
) -> (Vec<String>, Option<Duration>) {
    let orphans = p.orphans().unwrap_or_default();
    let (due, again) = seen.update(&orphans, now, grace);
    let mut did = Vec::new();
    for path in due {
        match p.stop_orphan(&path) {
            Ok(true) => did.push(format!("{path} removed (its pad is gone)")),
            // it got its device back between the read and the call
            Ok(false) => {}
            Err(e) => tracing::warn!("inputplumber: {path} has no pad and was not removed: {e}"),
        }
    }
    (did, again)
}

/// A game is about to start: the pads without a device go now, without the grace time, so that the game
/// finds only pads somebody can hold. Does not wait (a thread does it); nothing in test mode.
pub fn drop_orphans_now() {
    if crate::fakes_required() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("lco-pad-orphans".into())
        .spawn(|| {
            let p = Real::default();
            let (did, _) = drop_orphans(
                &p,
                &mut Orphans::default(),
                std::time::Instant::now(),
                Duration::ZERO,
            );
            if !did.is_empty() {
                tracing::info!("inputplumber: before the game: {did:?}");
            }
        });
}

// ---------------------------------------------------------------------------------------------
// The real client

type Cell = Arc<tokio::sync::OnceCell<Connection>>;

#[derive(Default)]
struct Real {
    conn: Cell,
    /// `(path, key)` of the pads at the last look
    known: Mutex<Vec<(String, String)>>,
}

impl Real {
    fn order(&self, paths: &[String], is_asked_for: bool) -> Result<(), String> {
        bus::block(async {
            let c = system(&self.conn).await?;
            write_order(&c, paths, is_asked_for).await
        })?;
        // saved at once, by the pads of the last look: another one takes InputPlumber a tenth of a second
        let mut keys = keys_of(paths, &self.known());
        if keys.len() < paths.len() {
            self.look()?;
            keys = keys_of(paths, &self.known());
        }
        save_note(Saved::update(|saved| saved.with_order(keys)));
        Ok(())
    }

    /// The state now, without the names the user gave. Remembers which pad is which.
    fn look(&self) -> Result<State, String> {
        let s = bus::block(async {
            let c = system(&self.conn).await?;
            read(&c).await.map(|(_, s)| s)
        })?;
        let pads = s.pads.iter().map(|p| (p.path.clone(), p.key.clone()));
        *self.known() = pads.collect();
        Ok(s)
    }

    fn known(&self) -> std::sync::MutexGuard<'_, Vec<(String, String)>> {
        self.known.lock().unwrap_or_else(|e| e.into_inner())
    }
}

async fn system(c: &Cell) -> Result<Connection, String> {
    c.get_or_try_init(|| async { Connection::system().await })
        .await
        .cloned()
        .map_err(|e| format!("no system bus: {e}"))
}

async fn objects(c: &Connection) -> Result<Objects, String> {
    let p = zbus::fdo::ObjectManagerProxy::builder(c)
        .destination(DEST)
        .map_err(es)?
        .path(ROOT)
        .map_err(es)?
        .build()
        .await
        .map_err(es)?;
    let m = p
        .get_managed_objects()
        .await
        .map_err(|e| format!("InputPlumber is not running: {e}"))?;
    Ok(m.into_iter()
        .map(|(path, ifaces)| {
            (
                path.to_string(),
                ifaces
                    .into_iter()
                    .map(|(i, props)| (i.to_string(), props))
                    .collect(),
            )
        })
        .collect())
}

/// Puts the names the user gave onto the pads.
fn fill_names(s: &mut State, saved: &Saved) {
    for p in &mut s.pads {
        p.custom_name = saved.pad(&p.key).and_then(|x| x.name.clone());
    }
}

pub(crate) async fn manager(c: &Connection) -> Result<Proxy<'static>, String> {
    Proxy::new(c, DEST, MANAGER, MANAGER_IFACE)
        .await
        .map_err(es)
}

/// Whether the Manager's `LcoFeatures` has this name. False with a stock InputPlumber, or with none.
async fn has_feature(c: &Connection, name: &str) -> bool {
    let Ok(m) = manager(c).await else {
        return false;
    };
    m.get_property::<Vec<String>>("LcoFeatures")
        .await
        .is_ok_and(|names| names.iter().any(|n| n == name))
}

async fn read(c: &Connection) -> Result<(Vec<RawPad>, State), String> {
    let o = objects(c).await?;
    let m = manager(c).await?;
    let order: Vec<String> = m.get_property("GamepadOrder").await.map_err(es)?;
    let managing: bool = m.get_property("ManageAllDevices").await.map_err(es)?;
    let raw = read_objects(&o);
    let is_one_gone = raw.iter().any(|r| r.sourceless);
    let keeps_players = is_one_gone && has_feature(c, KEEPS_PLAYERS).await;
    let s = assemble(&raw, &order, managing, keeps_players);
    Ok((raw, s))
}

/// The keys of the pads at `paths`, in that order, without the ones that are not in `known` (`(path, key)`).
fn keys_of(paths: &[String], known: &[(String, String)]) -> Vec<String> {
    let key = |path: &String| {
        known
            .iter()
            .find(|(p, _)| p == path)
            .map(|(_, k)| k.clone())
    };
    paths.iter().filter_map(key).collect()
}

/// `paths` first, then whatever else InputPlumber had in its order (composites that are not pads
/// to us, such as a keyboard's "System Control" it took for a gamepad), so we never drop one.
fn merged_order(paths: &[String], current: &[String]) -> Vec<String> {
    let mut v = paths.to_vec();
    v.extend(current.iter().filter(|p| !paths.contains(p)).cloned());
    v
}

/// A name in `LcoFeatures`: this InputPlumber tells an order the player asks for (`ChangePlayerOrder`) from one that
/// is put back (the property `GamepadOrder`). In a running game, only the first lets players of different types trade
/// places.
const TRADES_PLACES: &str = "player-order";

async fn write_order(c: &Connection, paths: &[String], is_asked_for: bool) -> Result<(), String> {
    let m = manager(c).await?;
    let current: Vec<String> = m.get_property("GamepadOrder").await.unwrap_or_default();
    let order = merged_order(paths, &current);
    if is_asked_for && has_feature(c, TRADES_PLACES).await {
        let answer = m.call_method("ChangePlayerOrder", &(order,)).await;
        return answer.map(drop).map_err(es);
    }
    m.set_property("GamepadOrder", order).await.map_err(es)
}

async fn set_targets(c: &Connection, path: &str, types: Vec<String>) -> Result<(), String> {
    let p = Proxy::new(c, DEST, path.to_owned(), COMPOSITE_IFACE)
        .await
        .map_err(es)?;
    p.call_method("SetTargetDevices", &(types,))
        .await
        .map(drop)
        .map_err(es)
}

/// What turning one pad on or off does to the saved off list: on forgets its entry; off remembers the
/// targets it had (or, when it had none and nothing is stored, the default ones).
fn remember_pad_off(s: &mut Saved, key: &str, on: bool, types: Vec<String>) {
    if on {
        s.forget_off(key);
    } else if !types.is_empty() {
        s.remember_off(key, types);
    } else if s.types_of(key).is_none() {
        s.remember_off(key, default_targets());
    }
}

/// Logs a problem with a file once per file and text: `Saved::load` runs every few seconds, and a
/// file nobody has moved aside yet would fill the log.
fn warn_once(path: &Path, what: String) {
    use std::sync::{Mutex, OnceLock};
    static SEEN: OnceLock<Mutex<std::collections::HashSet<(std::path::PathBuf, String)>>> =
        OnceLock::new();
    let seen = SEEN.get_or_init(Default::default);
    let fresh = seen
        .lock()
        .map(|mut s| s.insert((path.to_owned(), what.clone())))
        .unwrap_or(true);
    if fresh {
        tracing::warn!("{} {what}", path.display());
    }
}

fn save_note(r: std::io::Result<()>) {
    if let Err(e) = r {
        tracing::warn!("controllers.json not saved: {e}");
    }
}

impl Real {
    /// Drops the Bluetooth link of the pad with this MAC through BlueZ (`Device1.Disconnect`).
    fn bluez_disconnect(&self, mac: &str) -> Result<(), String> {
        bus::block(async {
            let c = system(&self.conn).await?;
            let om = zbus::fdo::ObjectManagerProxy::builder(&c)
                .destination("org.bluez")
                .map_err(es)?
                .path("/")
                .map_err(es)?
                .build()
                .await
                .map_err(es)?;
            let all = om.get_managed_objects().await.map_err(es)?;
            let dev = all
                .iter()
                .find(|(_, ifaces)| {
                    ifaces.iter().any(|(i, props)| {
                        i.as_str() == "org.bluez.Device1"
                            && props
                                .get("Address")
                                .and_then(|a| a.try_clone().ok())
                                .and_then(|a| String::try_from(a).ok())
                                .is_some_and(|a| a.eq_ignore_ascii_case(mac))
                    })
                })
                .map(|(p, _)| p.to_string())
                .ok_or("BlueZ does not know that controller")?;
            let p = Proxy::new(&c, "org.bluez", dev, "org.bluez.Device1")
                .await
                .map_err(es)?;
            p.call_method("Disconnect", &()).await.map(drop).map_err(es)
        })
    }

    /// Whether InputPlumber can make the target of `mode`; Err when it cannot be asked.
    fn ps_supported(&self, mode: &str) -> Result<bool, String> {
        let want = ps_target(Some(mode));
        if want == "xb360" {
            return Ok(true);
        }
        let ids = self.supported_target_ids()?;
        Ok(ids.is_empty() || ids.iter().any(|i| i == want))
    }

    /// Gives the Sony pads that are on the target of `mode` (no saving).
    fn retarget_ps(&self, mode: &str) -> Result<(), String> {
        let m = Some(mode).filter(|m| *m != PS_OFF);
        bus::block(async {
            let c = system(&self.conn).await?;
            let (raw, s) = read(&c).await?;
            for pad in s.pads.iter().filter(|p| p.on && !p.empty && p.is_sony()) {
                let Some(rp) = raw.iter().find(|r| r.path == pad.path) else {
                    continue;
                };
                if let Some(new) = ps_retarget(&rp.types(), m) {
                    set_targets(&c, &pad.path, new).await?;
                }
            }
            Ok(())
        })
    }
}

fn ps_refusal(mode: &str) -> String {
    format!(
        "InputPlumber cannot make a {} controller",
        ps_target(Some(mode))
    )
}

/// What [`Plumber::set_ps_support`] does, with the file given: refuses a mode InputPlumber cannot make,
/// saves the choice (and the off pads' targets), then gives the pads that are on the new target. The
/// live part is best effort only when InputPlumber's bus is unreachable (logged, the call is Ok);
/// a save that fails, or a retarget that fails while the bus is up, is an Err;
/// the saved choice is put back by [`apply_prefs`] when InputPlumber returns.
fn set_ps_at(p: &dyn Plumber, file: &Path, mode: &str) -> Result<(), String> {
    let want = ps_target(Some(mode));
    let mut reachable = true;
    if want != "xb360" {
        match p.supported_target_ids() {
            Ok(ids) if !ids.is_empty() && !ids.iter().any(|i| i == want) => {
                return Err(ps_refusal(mode));
            }
            Ok(_) => {}
            Err(e) => {
                tracing::warn!("PlayStation mode saved, not applied now: {e}");
                reachable = false;
            }
        }
    }
    let m = mode.to_owned();
    Saved::update_at(file, |s| {
        s.ps_global = Some(m.clone());
        // pads that are off come back with the new one
        for (k, t) in s.off.iter_mut() {
            if is_sony_key(k)
                && let Some(n) = ps_retarget(t, Some(&m))
            {
                *t = n;
            }
        }
    })
    .map_err(|e| format!("Not saved: {e}"))?;
    if reachable && let Err(e) = p.apply_ps_support(mode) {
        return Err(format!("Saved, but not applied to the pads now: {e}"));
    }
    Ok(())
}

impl Plumber for Real {
    fn state(&self) -> Result<State, String> {
        let mut s = self.look()?;
        fill_names(&mut s, &Saved::load());
        Ok(s)
    }

    fn orphans(&self) -> Result<Vec<String>, String> {
        bus::block(async {
            let c = system(&self.conn).await?;
            if has_feature(&c, KEEPS_PLAYERS).await {
                return Ok(Vec::new());
            }
            Ok(orphan_paths(&read_objects(&objects(&c).await?)))
        })
    }

    fn stop_orphan(&self, path: &str) -> Result<bool, String> {
        bus::block(async {
            let c = system(&self.conn).await?;
            let p = Proxy::new(&c, DEST, path.to_owned(), COMPOSITE_IFACE)
                .await
                .map_err(es)?;
            // read it again right before: a pad that has just come back keeps its composite
            let sources: Vec<String> = p.get_property("SourceDevicePaths").await.map_err(es)?;
            if !sources.is_empty() {
                return Ok(false);
            }
            p.call_method("Stop", &()).await.map(drop).map_err(es)?;
            Ok(true)
        })
    }

    fn set_order(&self, paths: &[String]) -> Result<(), String> {
        self.order(paths, true)
    }

    fn restore_order(&self, paths: &[String]) -> Result<(), String> {
        self.order(paths, false)
    }

    fn set_on(&self, path: &str, on: bool) -> Result<(), String> {
        let saved = Saved::load();
        let (key, wanted_types, off_types) = bus::block(async {
            let c = system(&self.conn).await?;
            let (raw, s) = read(&c).await?;
            let pad = s
                .pads
                .iter()
                .find(|p| p.path == path)
                .ok_or("that controller is gone")?;
            let rp = raw
                .iter()
                .find(|r| r.path == path)
                .ok_or("that controller is gone")?;
            let mut wanted_types = Vec::new();
            let mut off_types = Vec::new();
            if on {
                let types = types_to_restore(&saved, &pad.key);
                wanted_types = types.clone();
                set_targets(&c, path, types).await?;
            } else {
                off_types = rp.types();
                set_targets(&c, path, Vec::new()).await?;
            }
            Ok((pad.key.clone(), wanted_types, off_types))
        })?;
        let mut targets_back = false;
        if on {
            // It lands at the end of GamepadOrder, a moment after: wait for it, then put the order back.
            let want = bus::block(async {
                let c = system(&self.conn).await?;
                // InputPlumber takes up to ~3.5 s to create the targets again; the call limit is 10 s
                for _ in 0..70 {
                    let (raw, s) = read(&c).await?;
                    // `on` is true as soon as the first target exists: wait for all of them too, or the layout
                    // reconcile below sees no mouse/keyboard and loads a profile with the remaps refused
                    if s.pads.iter().any(|p| p.path == path && p.on)
                        && targets_ready(&raw, path, &wanted_types)
                    {
                        let now: Vec<(String, String)> = s
                            .pads
                            .iter()
                            .filter(|p| p.on)
                            .map(|p| (p.path.clone(), p.key.clone()))
                            .collect();
                        let want = merge_order(&saved.order, &now);
                        // compare with InputPlumber's whole order: the pad must come back ahead of
                        // composites that are not pads, not only in the saved place among the pads
                        let have: Vec<String> = manager(&c)
                            .await?
                            .get_property("GamepadOrder")
                            .await
                            .map_err(es)?;
                        if merged_order(&want, &have) != have {
                            write_order(&c, &want, false).await?;
                        }
                        return Ok(true);
                    }
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                Ok(false)
            });
            targets_back = match want {
                Ok(ready) => ready,
                Err(e) => {
                    tracing::warn!("order not put back: {e}");
                    false
                }
            };
            if targets_back && !self.orders_in_place() {
                // Writing the order can make InputPlumber build the targets once more (seen live: the targets
                // are gone again a moment after the order write), so wait for them a second time. One that
                // swaps slots in place keeps them.
                let again = bus::block(async {
                    let c = system(&self.conn).await?;
                    for _ in 0..50 {
                        let (raw, _) = read(&c).await?;
                        if targets_ready(&raw, path, &wanted_types) {
                            // still there? one more look, so a rebuild that has only just begun is seen
                            tokio::time::sleep(Duration::from_millis(300)).await;
                            let (raw, _) = read(&c).await?;
                            if targets_ready(&raw, path, &wanted_types) {
                                return Ok(true);
                            }
                        }
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                    Ok(false)
                });
                targets_back = again.unwrap_or(false);
            }
        }
        // only this pad's entry of the off list is ours: change just that under the lock, so a name, a
        // switch or another pad's entry saved meanwhile is not written over
        save_note(Saved::update(|s| remember_pad_off(s, &key, on, off_types)));
        if on {
            // switched on again: back on the base set
            crate::layout_sets::reset_pad(&key);
        }
        if on && targets_back {
            // The pad has its mouse and keyboard targets again, so what a layout may map changed; no new
            // composite appears, so no signal would make `keep` look. (Not before they all exist: a pass
            // that sees no mouse/keyboard target refuses the remaps and loads a profile without them.)
            crate::layout_apply::reconcile_now(self).log();
        }
        Ok(())
    }

    fn set_managing(&self, on: bool) -> Result<(), String> {
        bus::block(async {
            let c = system(&self.conn).await?;
            manager(&c)
                .await?
                .set_property("ManageAllDevices", on)
                .await
                .map_err(es)
        })?;
        save_note(Saved::update(|s| s.managing = Some(on)));
        let saved = Saved::load();
        if on {
            // Do the whole put-back here, once the pads have settled, so the console's keep() finds
            // nothing left to change: each order change destroys and recreates the virtual pads,
            // which kills the fds the overlay has just reopened.
            match settle(self, settle_step(), SETTLE_MAX).and_then(|_| apply_saved(self, &saved)) {
                Ok(did) if !did.is_empty() => {
                    tracing::info!("inputplumber: put back {did:?}");
                }
                Ok(_) => {}
                Err(e) => tracing::info!("inputplumber: nothing put back: {e}"),
            }
        }
        Ok(())
    }

    fn power_off(&self, path: &str) -> Result<OffHow, String> {
        self.power_off_within(path, crate::pad_power::GONE_WITHIN)
    }

    fn power_off_within(&self, path: &str, within: Duration) -> Result<OffHow, String> {
        use crate::pad_power::{self as pp, Attempt, Outcome};
        // who the pad is
        let who = bus::block(async {
            let c = system(&self.conn).await?;
            let (raw, _) = read(&c).await?;
            let pad = raw
                .iter()
                .find(|r| r.path == path)
                .ok_or("that controller is gone")?;
            let g = pad.gamepad();
            let (v, p) = g.map_or_else(Default::default, |g| (g.vendor.clone(), g.product.clone()));
            // the name the pad shows under (the source's, as the pad list has it)
            let name = pad.pad().map_or_else(|| pad.name.clone(), |p| p.name);
            Ok((name, pad.mac(), v, p))
        });
        let early = |name: String, ids: String, mac: Option<String>, e: String| {
            // a refused attempt leaves its line too (the first thing to look at when "nothing happened")
            pp::record(&Attempt {
                name,
                ids,
                mac: mac.unwrap_or_else(|| "no MAC".to_owned()),
                node: None,
                kind: pp::Kind::LinkOnly,
                sent: 0,
                outcome: Outcome::Failed(e.clone(), Err("not tried".to_owned())),
            });
            e
        };
        let (name, mac, vendor, product) = match who {
            Ok(w) => w,
            Err(e) => return Err(early(path.to_owned(), "?:?".to_owned(), None, e)),
        };
        let ids = format!("{vendor}:{product}");
        let Some(mac) = mac else {
            return Err(early(
                name,
                ids,
                None,
                "not a bluetooth controller".to_owned(),
            ));
        };
        // the pad's own off command (the link drop alone leaves a Joy-Con or a DualSense on), then the
        // wait for the pad to drop the link itself; BlueZ's Disconnect only when that did not happen
        let mut attempt = Attempt {
            name,
            ids,
            mac: mac.clone(),
            node: None,
            kind: pp::Kind::LinkOnly,
            sent: 0,
            outcome: Outcome::LinkOnly(Ok(())),
        };
        let (how, answer) = match pp::command_off(&vendor, &product, &mac) {
            Ok(Some(sent)) => {
                attempt.node = Some(sent.node.clone());
                attempt.kind = sent.kind;
                attempt.sent = sent.bytes;
                if let Some(after) = pp::wait_gone_real(&vendor, &product, &mac, within) {
                    let ms = after.as_millis() as u64;
                    tracing::info!(
                        "pads: {} went away {ms} ms after its off command: it is off",
                        attempt.name
                    );
                    attempt.outcome = Outcome::Went(ms);
                    pp::record(&attempt);
                    return Ok(OffHow::Command);
                }
                let ms = within.as_millis() as u64;
                tracing::warn!(
                    "pads: {} was still there {ms} ms after its off command went out: it ignored it; dropping the link through BlueZ",
                    attempt.name
                );
                // the command went out: BlueZ not knowing the pad or not having it connected is no
                // error; any other BlueZ answer means the pad may still be connected: the player is told
                let bz = self.bluez_disconnect(&mac);
                attempt.outcome = Outcome::Stayed(ms, bz.clone());
                match bz {
                    Err(e) if !pp::bluez_benign(&e) => (OffHow::CommandFailed, Err(e)),
                    _ => (OffHow::CommandFailed, Ok(())),
                }
            }
            Ok(None) => {
                let bz = self.bluez_disconnect(&mac);
                attempt.outcome = Outcome::LinkOnly(bz.clone());
                (OffHow::LinkOnly, bz)
            }
            Err(e) => {
                tracing::warn!(
                    "pads: the off command of {} was not sent: {e}",
                    attempt.name
                );
                let bz = self.bluez_disconnect(&mac);
                attempt.outcome = Outcome::Failed(e, bz.clone());
                (OffHow::CommandFailed, bz)
            }
        };
        pp::record(&attempt);
        answer.map(|()| how)
    }

    fn identify(&self, path: &str) -> Result<(), String> {
        bus::block(async {
            let c = system(&self.conn).await?;
            let p = Proxy::new(&c, DEST, path.to_owned(), RUMBLE_IFACE)
                .await
                .map_err(es)?;
            // with game rumble off Enabled is false and Rumble/Stop do nothing: switch it on for
            // the ping, then put it back
            let was: Option<bool> = p.get_property("Enabled").await.ok();
            if was == Some(false) {
                p.set_property("Enabled", true).await.map_err(es)?;
            }
            let ping = async {
                p.call_method("Rumble", &(RUMBLE_LEVEL,))
                    .await
                    .map_err(|e| format!("that controller cannot rumble: {e}"))?;
                tokio::time::sleep(RUMBLE_FOR).await;
                // a Rumble runs 60 s unless stopped
                p.call_method("Stop", &()).await.map(drop).map_err(es)
            }
            .await;
            if was == Some(false) {
                let _ = p.set_property("Enabled", false).await;
            }
            ping
        })
    }

    fn set_rumble(&self, path: &str, on: bool) -> Result<(), String> {
        bus::block(async {
            let c = system(&self.conn).await?;
            let p = Proxy::new(&c, DEST, path.to_owned(), RUMBLE_IFACE)
                .await
                .map_err(es)?;
            p.set_property("Enabled", on)
                .await
                .map_err(|e| format!("that controller cannot rumble: {e}"))
        })
    }

    fn rumble_enabled(&self, path: &str) -> Option<bool> {
        bus::block(async {
            let c = system(&self.conn).await?;
            let p = Proxy::new(&c, DEST, path.to_owned(), RUMBLE_IFACE)
                .await
                .map_err(es)?;
            p.get_property::<bool>("Enabled").await.map_err(es)
        })
        .ok()
    }

    fn stop_rumble(&self, wanted: &dyn Fn() -> bool) -> Result<(), String> {
        bus::block(async {
            let c = system(&self.conn).await?;
            // every composite, also one that is in no pad list
            let raw = read_objects(&objects(&c).await?);
            let mut result = Ok(());
            for r in raw.iter().filter(|r| r.rumble) {
                if !wanted() {
                    break;
                }
                let stopped = async {
                    let p = Proxy::new(&c, DEST, r.path.clone(), RUMBLE_IFACE)
                        .await
                        .map_err(es)?;
                    p.call_method("Stop", &()).await.map(drop).map_err(es)
                }
                .await;
                result = result.and(stopped);
            }
            result
        })
    }

    fn rename(&self, key: &str, name: &str) -> Result<(), String> {
        let name = name.trim().to_owned();
        Saved::update(|s| {
            let p = s.pad_mut(key);
            p.name = Some(name).filter(|n| !n.is_empty());
            s.tidy();
        })
        .map_err(|e| format!("name not saved: {e}"))
    }

    fn set_ps_support(&self, mode: &str) -> Result<(), String> {
        match Saved::default_path() {
            Some(file) => set_ps_at(self, &file, mode),
            None => Err("no home or config directory".to_owned()),
        }
    }

    fn apply_ps_support(&self, mode: &str) -> Result<(), String> {
        if !self.ps_supported(mode)? {
            return Err(ps_refusal(mode));
        }
        self.retarget_ps(mode)
    }

    fn supported_target_ids(&self) -> Result<Vec<String>, String> {
        bus::block(async {
            let c = system(&self.conn).await?;
            manager(&c)
                .await?
                .get_property::<Vec<String>>("SupportedTargetDeviceIds")
                .await
                .map_err(es)
        })
    }

    fn supports_devnodes(&self) -> bool {
        bus::block(async {
            let c = system(&self.conn).await?;
            let (raw, _) = read(&c).await?;
            Ok(raw.iter().any(|r| r.has_dev_nodes))
        })
        .unwrap_or(false)
    }

    fn probe_devnodes(&self) -> Option<bool> {
        bus::block(async {
            let c = system(&self.conn).await?;
            let (raw, _) = read(&c).await?;
            Ok(devnodes_verdict(&raw))
        })
        .ok()
        .flatten()
    }

    fn probe_features(&self) -> LcoFeatures {
        bus::block(async {
            let c = system(&self.conn).await?;
            let m = manager(&c).await?;
            m.get_property::<Vec<String>>("LcoFeatures")
                .await
                .map_err(es)
        })
        .map(|v| features_from_names(&v))
        .unwrap_or(LcoFeatures::NONE)
    }

    fn orders_in_place(&self) -> bool {
        bus::block(async {
            let c = system(&self.conn).await?;
            Ok::<_, String>(has_feature(&c, "slot-swap").await)
        })
        .unwrap_or(false)
    }

    fn changes_types(&self) -> bool {
        bus::block(async {
            let c = system(&self.conn).await?;
            Ok::<_, String>(has_feature(&c, CHANGES_TYPES).await)
        })
        .unwrap_or(false)
    }

    fn send_event(&self, path: &str, name: &str, down: bool) -> Result<(), String> {
        bus::block(async {
            let c = system(&self.conn).await?;
            let p = Proxy::new(&c, DEST, path.to_owned(), COMPOSITE_IFACE)
                .await
                .map_err(es)?;
            p.call_method("SendEvent", &(name, zbus::zvariant::Value::Bool(down)))
                .await
                .map(drop)
                .map_err(es)
        })
    }

    fn send_chord(&self, path: &str, keys: &[String]) -> Result<(), String> {
        bus::block(async {
            let c = system(&self.conn).await?;
            let p = Proxy::new(&c, DEST, path.to_owned(), COMPOSITE_IFACE)
                .await
                .map_err(es)?;
            p.call_method("SendButtonChord", &(keys.to_vec(),))
                .await
                .map(drop)
                .map_err(es)
        })
    }

    fn dbus_target_paths(&self, path: &str) -> Vec<String> {
        bus::block(async {
            let c = system(&self.conn).await?;
            let p = Proxy::new(&c, DEST, path.to_owned(), COMPOSITE_IFACE)
                .await
                .map_err(es)?;
            p.get_property::<Vec<String>>("DbusDevices")
                .await
                .map_err(es)
        })
        .unwrap_or_default()
    }

    fn load_profile(&self, path: &str, yaml: &str) -> Result<(), String> {
        bus::block(async {
            let c = system(&self.conn).await?;
            let p = Proxy::new(&c, DEST, path.to_owned(), COMPOSITE_IFACE)
                .await
                .map_err(es)?;
            p.call_method("LoadProfileFromYaml", &(yaml,))
                .await
                .map(drop)
                .map_err(es)
        })
    }

    fn profile_name(&self, path: &str) -> Result<String, String> {
        bus::block(async {
            let c = system(&self.conn).await?;
            let p = Proxy::new(&c, DEST, path.to_owned(), COMPOSITE_IFACE)
                .await
                .map_err(es)?;
            p.get_property::<String>("ProfileName").await.map_err(es)
        })
    }

    fn all_target_types(&self) -> Result<Vec<(String, Vec<String>)>, String> {
        bus::block(async {
            let c = system(&self.conn).await?;
            let (raw, _) = read(&c).await?;
            Ok(raw.iter().map(|r| (r.path.clone(), r.types())).collect())
        })
    }

    fn target_types(&self, path: &str) -> Result<Vec<String>, String> {
        bus::block(async {
            let c = system(&self.conn).await?;
            let (raw, _) = read(&c).await?;
            raw.iter()
                .find(|r| r.path == path)
                .map(RawPad::types)
                .ok_or_else(|| "that controller is gone".to_owned())
        })
    }
}

// ---------------------------------------------------------------------------------------------
// The fake

/// An in-memory InputPlumber: every call is logged and changes the state.
pub struct Fake {
    state: Mutex<State>,
    extra: Mutex<FakeExtra>,
}

/// What the fake keeps besides the pads: profiles, target types and the log.
#[derive(Default)]
struct FakeExtra {
    /// path -> ProfileName; a path with no entry has the stock "Default".
    profiles: HashMap<String, String>,
    /// path -> the YAML of the last load.
    yamls: HashMap<String, String>,
    /// path -> target types; a path with no entry has [`DEFAULT_TARGETS`] while on, none while off.
    targets: HashMap<String, Vec<String>>,
    /// The `load_profile` calls (failed ones too), in order, as "load <path> <profile name>".
    calls: Vec<String>,
    /// [`Plumber::orders_in_place`].
    orders_in_place: bool,
    /// [`Plumber::changes_types`].
    changes_types: bool,
    /// See [`Fake::set_in_game`].
    is_in_game: bool,
    fail_next_load: bool,
    /// Paths whose `profile_name` read fails (the composite is half gone).
    fail_name: Vec<String>,
    /// Paths whose `target_types` read fails.
    fail_targets: Vec<String>,
    /// InputPlumber is "not running": `state()` and the rest answer Err.
    down: bool,
    /// path -> ForceFeedback Enabled; a path with no entry is enabled while the pad can rumble.
    rumble: HashMap<String, bool>,
    /// What happened besides loads, as "identify <path> <enabled before>", "rumble <path> <on>",
    /// "stop-rumble <path>", "ps <mode>", "rename <key> <name>".
    events: Vec<String>,
    /// The PlayStation mode last set.
    ps: Option<String>,
    /// How many times `set_ps_support` was called (the real one saves each time; `apply_ps_support` never does).
    ps_saves: usize,
    /// The fake has the updated InputPlumber ([`Plumber::supports_devnodes`]).
    devnodes: bool,
    /// The probe cannot tell ([`Plumber::probe_devnodes`] gives None).
    devnodes_unknown: bool,
    /// The target ids the fake says it can make.
    supported: Vec<String>,
    /// What [`Plumber::probe_features`] answers.
    features: LcoFeatures,
    /// The `send_event` / `send_chord` calls in order: "<path> <name> down|up", "<path> chord <keys...>".
    sent: Vec<String>,
    /// `send_event` fails from now on.
    fail_send: bool,
    /// path -> the D-Bus target paths of that composite.
    dbus_paths: HashMap<String, Vec<String>>,
    /// Composites without a device that still have a gamepad target ([`Plumber::orphans`]).
    orphans: Vec<String>,
    /// Paths among them that get their device back before the next `stop_orphan`.
    orphans_back: Vec<String>,
}

/// The ProfileName of a composite that has not had a profile loaded.
pub const STOCK_PROFILE: &str = "Default";

fn yaml_name(yaml: &str) -> String {
    serde_json::from_str::<serde_json::Value>(yaml)
        .ok()
        .and_then(|v| v.get("name")?.as_str().map(str::to_owned))
        .unwrap_or_else(|| "unnamed".to_owned())
}

impl Fake {
    /// A fake that starts as `s`.
    pub fn new(s: State) -> Fake {
        Fake {
            state: Mutex::new(s),
            extra: Mutex::new(FakeExtra {
                supported: ["xb360", "ds5", "ds5-edge", "deck"]
                    .iter()
                    .map(|t| (*t).to_owned())
                    .collect(),
                ..FakeExtra::default()
            }),
        }
    }

    fn ex(&self) -> std::sync::MutexGuard<'_, FakeExtra> {
        self.extra.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Acts as an InputPlumber that swaps player slots in place ([`Plumber::orders_in_place`]).
    pub fn set_orders_in_place(&self, on: bool) {
        self.ex().orders_in_place = on;
    }

    /// Acts as an InputPlumber that can give a game Xbox controllers only ([`Plumber::changes_types`]).
    pub fn set_changes_types(&self, on: bool) {
        self.ex().changes_types = on;
    }

    /// A running game keeps its players in order, whatever is restored.
    pub fn set_in_game(&self, on: bool) {
        self.ex().is_in_game = on;
    }

    /// The next `load_profile` fails once (Err), changing nothing.
    pub fn fail_next_load(&self) {
        self.ex().fail_next_load = true;
    }

    /// A composite whose device is gone and that still has its gamepad target.
    pub fn add_orphan(&self, path: &str) {
        self.ex().orphans.push(path.to_owned());
    }

    /// The orphan at `path` gets its device back: it is no orphan any more.
    pub fn orphan_back(&self, path: &str) {
        self.ex().orphans.retain(|p| p != path);
    }

    /// The orphan at `path` gets its device back between the next read and the `stop_orphan` call.
    pub fn orphan_back_late(&self, path: &str) {
        self.ex().orphans_back.push(path.to_owned());
    }

    /// `profile_name` of this path fails from now on (the composite vanished between two reads).
    pub fn fail_profile_name(&self, path: &str) {
        self.ex().fail_name.push(path.to_owned());
    }

    /// `target_types` of this path fails from now on.
    pub fn fail_target_types(&self, path: &str) {
        self.ex().fail_targets.push(path.to_owned());
    }

    /// Every composite is back to the stock "Default" profile: what an InputPlumber restart or a
    /// re-created composite does.
    pub fn clear_profiles(&self) {
        let mut e = self.ex();
        e.profiles.clear();
        e.yamls.clear();
    }

    /// InputPlumber is not running (true) or running again (false).
    pub fn set_down(&self, down: bool) {
        self.ex().down = down;
    }

    /// Sets the live target types of a pad (empty: no targets).
    pub fn set_target_types(&self, path: &str, types: &[&str]) {
        self.ex().targets.insert(
            path.to_owned(),
            types.iter().map(|t| (*t).to_owned()).collect(),
        );
    }

    /// The probe of [`Plumber::probe_devnodes`] fails or has no pad to judge by.
    pub fn set_devnodes_unknown(&self, on: bool) {
        self.ex().devnodes_unknown = on;
    }

    /// The fake is (true) or is not the updated InputPlumber that publishes `DevNodes`.
    pub fn set_devnodes(&self, on: bool) {
        self.ex().devnodes = on;
    }

    /// What the fake's InputPlumber reports as its [`LcoFeatures`] (default: none, like a stock one).
    pub fn set_features(&self, f: LcoFeatures) {
        self.ex().features = f;
    }

    /// The events sent through `send_event` / `send_chord`, in order: "<path> <name> down|up" and
    /// "<path> chord <keys joined by space>".
    pub fn sent(&self) -> Vec<String> {
        self.ex().sent.clone()
    }

    /// `send_event` answers Err from now on (true) or works again (false).
    pub fn set_fail_send(&self, on: bool) {
        self.ex().fail_send = on;
    }

    /// The D-Bus target paths `dbus_target_paths` gives for a composite.
    pub fn set_dbus_paths(&self, path: &str, paths: &[&str]) {
        self.ex().dbus_paths.insert(
            path.to_owned(),
            paths.iter().map(|p| (*p).to_owned()).collect(),
        );
    }

    /// The target ids the fake says it can make (default: xb360, ds5, ds5-edge, deck).
    pub fn set_supported_ids(&self, ids: &[&str]) {
        self.ex().supported = ids.iter().map(|i| (*i).to_owned()).collect();
    }

    /// What happened besides loads: "identify <path> <Enabled before>", "rumble <path> <on>", "stop-rumble <path>", "ps <mode>",
    /// "rename <key> <name>", in order.
    pub fn events(&self) -> Vec<String> {
        self.ex().events.clone()
    }

    /// How many times `set_ps_support` (the saving call) ran.
    pub fn ps_saves(&self) -> usize {
        self.ex().ps_saves
    }

    /// The PlayStation mode last set.
    pub fn ps_mode(&self) -> Option<String> {
        self.ex().ps.clone()
    }

    /// Adds a pad (a hotplug).
    pub fn add_pad(&self, p: Pad) {
        let mut s = self.lock();
        s.pads.push(p);
        normalize(&mut s.pads);
    }

    /// The ProfileName of a pad as the fake holds it.
    pub fn profile_of(&self, path: &str) -> String {
        self.ex()
            .profiles
            .get(path)
            .cloned()
            .unwrap_or_else(|| STOCK_PROFILE.to_owned())
    }

    /// The YAML last loaded on a pad.
    pub fn yaml_of(&self, path: &str) -> Option<String> {
        self.ex().yamls.get(path).cloned()
    }

    /// The load log: "load <path> <profile name>", failed loads included.
    pub fn calls(&self) -> Vec<String> {
        self.ex().calls.clone()
    }

    /// How many `load_profile` calls succeeded or failed so far.
    pub fn load_count(&self) -> usize {
        self.ex()
            .calls
            .iter()
            .filter(|c| c.starts_with("load "))
            .count()
    }

    /// The default: "Pad A" and "Pad B", both on, managing.
    pub fn demo() -> State {
        let pad = |n: u32, name: &str| Pad {
            path: format!("{ROOT}/CompositeDevice{n}"),
            name: name.to_owned(),
            key: format!("1209:0001@fake{n}"),
            on: true,
            wireless: false,
            rumble: true,
            ..Pad::default()
        };
        State {
            managing: true,
            pads: vec![pad(0, "Pad A"), pad(1, "Pad B")],
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Plumber for Fake {
    fn state(&self) -> Result<State, String> {
        if self.ex().down {
            return Err("InputPlumber is not running".to_owned());
        }
        Ok(self.lock().clone())
    }

    fn orders_in_place(&self) -> bool {
        self.ex().orders_in_place
    }

    fn changes_types(&self) -> bool {
        self.ex().changes_types
    }

    fn orphans(&self) -> Result<Vec<String>, String> {
        let ex = self.ex();
        if ex.down {
            return Err("InputPlumber is not running".to_owned());
        }
        Ok(ex.orphans.clone())
    }

    fn stop_orphan(&self, path: &str) -> Result<bool, String> {
        let mut ex = self.ex();
        if ex.down {
            return Err("InputPlumber is not running".to_owned());
        }
        let was = ex.orphans.iter().any(|p| p == path);
        ex.orphans.retain(|p| p != path);
        if ex.orphans_back.iter().any(|p| p == path) {
            ex.orphans_back.retain(|p| p != path);
            return Ok(false);
        }
        if was {
            ex.events.push(format!("stop {path}"));
        }
        Ok(was)
    }

    fn set_order(&self, paths: &[String]) -> Result<(), String> {
        tracing::info!("inputplumber fake: set_order {paths:?}");
        let mut s = self.lock();
        let rank = |p: &Pad| {
            paths
                .iter()
                .position(|x| *x == p.path)
                .unwrap_or(usize::MAX)
        };
        s.pads
            .sort_by_key(|p| if p.on { rank(p) } else { usize::MAX });
        normalize(&mut s.pads);
        Ok(())
    }

    fn restore_order(&self, paths: &[String]) -> Result<(), String> {
        self.ex().events.push("restore the order".to_owned());
        if self.ex().is_in_game {
            return Ok(());
        }
        self.set_order(paths)
    }

    fn set_on(&self, path: &str, on: bool) -> Result<(), String> {
        tracing::info!("inputplumber fake: set_on {path} {on}");
        let mut s = self.lock();
        let i = s
            .pads
            .iter()
            .position(|p| p.path == path)
            .ok_or("that controller is gone")?;
        s.pads[i].on = on;
        self.ex().targets.insert(
            path.to_owned(),
            if on { default_targets() } else { Vec::new() },
        );
        if on {
            let p = s.pads.remove(i);
            let end = s.pads.iter().filter(|p| p.on).count();
            s.pads.insert(end, p);
        }
        normalize(&mut s.pads);
        Ok(())
    }

    fn set_managing(&self, on: bool) -> Result<(), String> {
        tracing::info!("inputplumber fake: set_managing {on}");
        self.lock().managing = on;
        Ok(())
    }

    fn power_off(&self, path: &str) -> Result<OffHow, String> {
        tracing::info!("inputplumber fake: power off {path}");
        let mut s = self.lock();
        match s.pads.iter().position(|p| p.path == path) {
            Some(i) if s.pads[i].wireless => {
                let k = &s.pads[i].key;
                let how = match crate::pad_power::kind(key_vendor(k), key_product(k)) {
                    crate::pad_power::Kind::LinkOnly => OffHow::LinkOnly,
                    _ => OffHow::Command,
                };
                s.pads.remove(i);
                Ok(how)
            }
            Some(_) => Err("not a bluetooth controller".to_owned()),
            None => Err("that controller is gone".to_owned()),
        }
    }

    fn identify(&self, path: &str) -> Result<(), String> {
        tracing::info!("inputplumber fake: identify {path}");
        let rumble = match self.lock().pads.iter().find(|p| p.path == path) {
            Some(p) if p.rumble => true,
            Some(_) => return Err("that controller cannot rumble".to_owned()),
            None => return Err("that controller is gone".to_owned()),
        };
        // works with game rumble off, and leaves it as it was
        let enabled = self.rumble_enabled(path).unwrap_or(rumble);
        self.ex().events.push(format!("identify {path} {enabled}"));
        Ok(())
    }

    fn set_rumble(&self, path: &str, on: bool) -> Result<(), String> {
        tracing::info!("inputplumber fake: set_rumble {path} {on}");
        match self.lock().pads.iter().find(|p| p.path == path) {
            Some(p) if p.rumble => {}
            Some(_) => return Err("that controller cannot rumble".to_owned()),
            None => return Err("that controller is gone".to_owned()),
        }
        let mut e = self.ex();
        e.rumble.insert(path.to_owned(), on);
        e.events.push(format!("rumble {path} {on}"));
        Ok(())
    }

    fn rumble_enabled(&self, path: &str) -> Option<bool> {
        let can = self.lock().pads.iter().find(|p| p.path == path)?.rumble;
        can.then(|| self.ex().rumble.get(path).copied().unwrap_or(true))
    }

    fn stop_rumble(&self, wanted: &dyn Fn() -> bool) -> Result<(), String> {
        if self.ex().down {
            return Err("InputPlumber is not running".to_owned());
        }
        for p in self.lock().pads.iter().filter(|p| p.rumble) {
            if !wanted() {
                break;
            }
            self.ex().events.push(format!("stop-rumble {}", p.path));
        }
        Ok(())
    }

    fn rename(&self, key: &str, name: &str) -> Result<(), String> {
        let name = name.trim();
        let mut s = self.lock();
        let mut found = false;
        for p in s.pads.iter_mut().filter(|p| p.key == key) {
            p.custom_name = Some(name.to_owned()).filter(|n| !n.is_empty());
            found = true;
        }
        self.ex().events.push(format!("rename {key} {name}"));
        if found {
            Ok(())
        } else {
            Err("that controller is gone".to_owned())
        }
    }

    fn set_ps_support(&self, mode: &str) -> Result<(), String> {
        self.ex().ps_saves += 1;
        self.apply_ps_support(mode)
    }

    fn apply_ps_support(&self, mode: &str) -> Result<(), String> {
        tracing::info!("inputplumber fake: apply_ps_support {mode}");
        let want = ps_target(Some(mode));
        if want != "xb360" && !self.ex().supported.iter().any(|i| i == want) {
            return Err(format!("InputPlumber cannot make a {want} controller"));
        }
        let m = Some(mode).filter(|m| *m != PS_OFF);
        let pads: Vec<Pad> = self.lock().pads.clone();
        for p in pads.iter().filter(|p| p.on && p.is_sony()) {
            let cur = self.target_types(&p.path)?;
            if let Some(n) = ps_retarget(&cur, m) {
                self.ex().targets.insert(p.path.clone(), n);
            }
        }
        let mut e = self.ex();
        e.ps = Some(mode.to_owned());
        e.events.push(format!("ps {mode}"));
        Ok(())
    }

    fn supported_target_ids(&self) -> Result<Vec<String>, String> {
        if self.ex().down {
            return Err("InputPlumber is not running".to_owned());
        }
        Ok(self.ex().supported.clone())
    }

    fn supports_devnodes(&self) -> bool {
        self.ex().devnodes
    }

    fn probe_devnodes(&self) -> Option<bool> {
        if self.ex().devnodes_unknown {
            None
        } else {
            Some(self.ex().devnodes)
        }
    }

    fn probe_features(&self) -> LcoFeatures {
        self.ex().features
    }

    fn send_event(&self, path: &str, name: &str, down: bool) -> Result<(), String> {
        let mut e = self.ex();
        if e.down || e.fail_send {
            return Err("send failed".to_owned());
        }
        e.sent.push(format!(
            "{path} {name} {}",
            if down { "down" } else { "up" }
        ));
        Ok(())
    }

    fn send_chord(&self, path: &str, keys: &[String]) -> Result<(), String> {
        let mut e = self.ex();
        if e.down || e.fail_send {
            return Err("send failed".to_owned());
        }
        e.sent.push(format!("{path} chord {}", keys.join(" ")));
        Ok(())
    }

    fn dbus_target_paths(&self, path: &str) -> Vec<String> {
        self.ex().dbus_paths.get(path).cloned().unwrap_or_default()
    }

    fn load_profile(&self, path: &str, yaml: &str) -> Result<(), String> {
        let name = yaml_name(yaml);
        tracing::info!("inputplumber fake: load_profile {path} {name}");
        if self.ex().down {
            return Err("InputPlumber is not running".to_owned());
        }
        if !self.lock().pads.iter().any(|p| p.path == path) {
            return Err("that controller is gone".to_owned());
        }
        let mut e = self.ex();
        e.calls.push(format!("load {path} {name}"));
        if std::mem::take(&mut e.fail_next_load) {
            return Err("Unable to deserialize: fake failure".to_owned());
        }
        e.profiles.insert(path.to_owned(), name);
        e.yamls.insert(path.to_owned(), yaml.to_owned());
        Ok(())
    }

    fn profile_name(&self, path: &str) -> Result<String, String> {
        if self.ex().down {
            return Err("InputPlumber is not running".to_owned());
        }
        if !self.lock().pads.iter().any(|p| p.path == path) {
            return Err("that controller is gone".to_owned());
        }
        if self.ex().fail_name.iter().any(|p| p == path) {
            return Err("that controller is gone".to_owned());
        }
        Ok(self.profile_of(path))
    }

    fn target_types(&self, path: &str) -> Result<Vec<String>, String> {
        let on = match self.lock().pads.iter().find(|p| p.path == path) {
            Some(p) => p.on,
            None => return Err("that controller is gone".to_owned()),
        };
        if self.ex().fail_targets.iter().any(|p| p == path) {
            return Err("that controller is gone".to_owned());
        }
        Ok(self
            .ex()
            .targets
            .get(path)
            .cloned()
            .unwrap_or_else(|| if on { default_targets() } else { Vec::new() }))
    }
}

// ---------------------------------------------------------------------------------------------
// Keeping the choices

/// True for `/org/shadowblip/InputPlumber/CompositeDevice<digits>`.
fn is_composite_path(p: &str) -> bool {
    p.strip_prefix(ROOT)
        .and_then(|r| r.strip_prefix("/CompositeDevice"))
        .is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()))
}

/// True for a source device object (`/org/shadowblip/InputPlumber/devices/source/event5`).
fn is_source_path(p: &str) -> bool {
    p.strip_prefix(SOURCE_PREFIX).is_some_and(|n| !n.is_empty())
}

/// What woke [`keep`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wake {
    /// InputPlumber appeared or made a composite: the saved choices are put back.
    New,
    /// A controller is back at a composite that waited for it (or has another device): the saved choices are put
    /// back as well, but nobody else notices ([`crate::layout_sets::controller_back`]).
    Back,
    /// A device left (or the time to look at a pad without its device again came): only
    /// [`drop_orphans`] runs.
    Gone,
    /// The Manager's `GamepadOrder` changed (the overlay reordered, or another program did): only the layout
    /// pass runs ([`crate::layout_apply::reconcile_now`]), because a layout profile follows the player slot. The
    /// saved choices are not put back, they do not depend on the order.
    Order,
}

/// What a `PropertiesChanged` signal says: the interface, its properties with a new value, and those that only lost
/// theirs.
type Changed<'a> = (
    &'a str,
    HashMap<&'a str, zbus::zvariant::Value<'a>>,
    Vec<&'a str>,
);

/// What [`keep`] does when such a signal comes.
fn wake_of((interface, changed, invalidated): Changed) -> Option<Wake> {
    match interface {
        MANAGER_IFACE => {
            let mut names = changed.into_keys().chain(invalidated);
            names.any(|n| n == "GamepadOrder").then_some(Wake::Order)
        }
        COMPOSITE_IFACE => match changed.get("SourceDevicePaths")? {
            zbus::zvariant::Value::Array(sources) if !sources.is_empty() => Some(Wake::Back),
            _ => None,
        },
        _ => None,
    }
}

/// The `PropertiesChanged` signals of everything InputPlumber has.
async fn property_signals(c: &Connection) -> Result<zbus::MessageStream, String> {
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(DEST)
        .map_err(es)?
        .interface("org.freedesktop.DBus.Properties")
        .map_err(es)?
        .member("PropertiesChanged")
        .map_err(es)?
        .path_namespace(ROOT)
        .map_err(es)?
        .build();
    zbus::MessageStream::for_match_rule(rule, c, Some(64))
        .await
        .map_err(es)
}

/// Counts what [`player_changes`] says.
static PLAYER_CHANGES: AtomicU32 = AtomicU32::new(0);

/// A number that changes whenever the player order did, a controller plays on another virtual pad than before, or
/// one lost or got back its device while its player waited. Nothing is plugged in or pulled out then, so whoever keeps
/// [`State::pads`] or a [`Pad::dev_nodes`] looks here and reads them again. Only in a process that counts them
/// ([`keep`], [`watch_players`]).
pub fn player_changes() -> u32 {
    PLAYER_CHANGES.load(Ordering::SeqCst)
}

/// Whether the change of these properties is one for [`player_changes`].
fn is_player_change(interface: &str, properties: &[&str]) -> bool {
    match interface {
        MANAGER_IFACE => properties.contains(&"GamepadOrder"),
        // the sources: a player who waits keeps the number and the pads while the controller is gone and back
        COMPOSITE_IFACE => properties
            .iter()
            .any(|p| matches!(*p, "TargetDevices" | "SourceDevicePaths")),
        _ => false,
    }
}

/// What the signals said about the players since somebody asked ([`is_outdated`]).
#[derive(Default, PartialEq)]
struct News {
    /// The composites, the first player first, when that changed.
    order: Option<Vec<String>>,
    /// The composites that got a virtual gamepad.
    players: BTreeSet<String>,
    /// A controller is gone, back or another one.
    devices: bool,
}

static NEWS: Mutex<News> = Mutex::new(News {
    order: None,
    players: BTreeSet::new(),
    devices: false,
});

impl News {
    /// `changed` are the properties with a new value of what is at `path`.
    fn add(
        &mut self,
        path: &str,
        interface: &str,
        changed: &HashMap<&str, zbus::zvariant::Value<'_>>,
    ) {
        match interface {
            MANAGER_IFACE => {
                let order = changed.get("GamepadOrder");
                let order = order.and_then(|v| v.try_clone().ok()?.try_into().ok());
                self.order = order.or(self.order.take());
            }
            COMPOSITE_IFACE => {
                self.devices |= changed.contains_key("SourceDevicePaths");
                if changed.contains_key("TargetDevices") {
                    self.players.insert(path.to_owned());
                }
            }
            _ => {}
        }
    }

    /// Whether it is not in `s` yet.
    fn is_new_to(&self, s: &State) -> bool {
        let shown: Vec<&String> = s.pads.iter().filter(|p| p.on).map(|p| &p.path).collect();
        let is_in_order = self.order.as_ref().is_none_or(|order| {
            let place = |path: &&String| order.iter().position(|o| o == *path);
            shown.iter().all(|p| place(p).is_some()) && shown.is_sorted_by_key(place)
        });
        self.devices || !is_in_order || !self.players.iter().all(|p| shown.contains(&p))
    }
}

fn news() -> std::sync::MutexGuard<'static, News> {
    NEWS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether InputPlumber said something since the last call that is not in `s`: another order, another player, or a
/// controller that is gone or back. An order that this process asked for and shows is no reason to read everything
/// again. Only in a process that called [`watch_players`] before it read `s`.
pub fn is_outdated(s: Option<&State>) -> bool {
    let news = std::mem::take(&mut *news());
    s.map_or(news != News::default(), |s| news.is_new_to(s))
}

/// Makes [`player_changes`] and [`is_outdated`] work in this process. They listen when this returns, so what is read
/// after it cannot get old unseen. Blocking. Does nothing in test mode.
pub fn watch_players() {
    if crate::fakes_required() {
        return;
    }
    bus::block(listen_to_players()).unwrap_or_else(players_unseen);
}

fn players_unseen(e: String) {
    tracing::info!("inputplumber: changes of the players are not seen: {e}");
}

async fn listen_to_players() -> Result<(), String> {
    let c = Connection::system().await.map_err(es)?;
    let signals = property_signals(&c).await?;
    bus::spawn(count_player_changes(c, signals));
    Ok(())
}

async fn count_player_changes(_c: Connection, mut signals: zbus::MessageStream) {
    // what somebody read before this can be old
    PLAYER_CHANGES.fetch_add(1, Ordering::SeqCst);
    while let Some(signal) = signals.next().await {
        let Ok(signal) = signal else { continue };
        let body = signal.body();
        let Ok((interface, changed, invalidated)) = body.deserialize::<Changed>() else {
            continue;
        };
        let properties: Vec<&str> = changed.keys().copied().chain(invalidated).collect();
        if is_player_change(interface, &properties) {
            if let Some(path) = signal.header().path() {
                news().add(path, interface, &changed);
            }
            PLAYER_CHANGES.fetch_add(1, Ordering::SeqCst);
        }
    }
    players_unseen("signals ended".to_owned());
}

/// The console calls this once at start: watches the system bus for InputPlumber appearing, for new CompositeDevice
/// objects and for controllers that are back, waits about a second for things to settle, then puts the saved choices back
/// ([`apply_saved`]). Also once at start if InputPlumber is already there. A device that leaves makes it
/// look for pads left without one ([`drop_orphans`]). Does nothing in test mode.
pub fn keep() {
    if crate::fakes_required() {
        return;
    }
    crate::layout_sets::start();
    bus::spawn(async { listen_to_players().await.unwrap_or_else(players_unseen) });
    bus::spawn(async {
        if let Err(e) = watch().await {
            tracing::info!("inputplumber: not watched: {e}");
        }
    });
}

async fn watch() -> Result<(), String> {
    let c = Connection::system().await.map_err(es)?;
    let dbus = zbus::fdo::DBusProxy::new(&c).await.map_err(es)?;
    let owner = dbus
        .receive_name_owner_changed_with_args(&[(0, DEST)])
        .await
        .map_err(es)?
        .filter_map(|s| async move {
            let a = s.args().ok()?;
            a.new_owner().is_some().then_some(Wake::New)
        });
    let om = zbus::fdo::ObjectManagerProxy::builder(&c)
        .destination(DEST)
        .map_err(es)?
        .path(ROOT)
        .map_err(es)?
        .build()
        .await
        .map_err(es)?;
    let added = om
        .receive_interfaces_added()
        .await
        .map_err(es)?
        .filter_map(|s| async move {
            let a = s.args().ok()?;
            is_composite_path(a.object_path().as_str()).then_some(Wake::New)
        });
    let removed = om
        .receive_interfaces_removed()
        .await
        .map_err(es)?
        .filter_map(|s| async move {
            let a = s.args().ok()?;
            is_source_path(a.object_path().as_str()).then_some(Wake::Gone)
        });
    let changed = property_signals(&c).await?.filter_map(|signal| async move {
        let signal = signal.ok()?;
        wake_of(signal.body().deserialize().ok()?)
    });
    let mut events = Box::pin(futures_util::stream::select(
        futures_util::stream::select(futures_util::stream::select(owner, added), removed),
        changed,
    ));
    let orphans = Arc::new(Mutex::new(Orphans::default()));
    // when a pad without its device is looked at again
    let mut look_again: Option<tokio::time::Instant> = None;
    let mut pending = dbus
        .name_has_owner(DEST.try_into().map_err(es)?)
        .await
        .unwrap_or(false);
    let mut pace = Pace::default();
    let mut ended = false;
    loop {
        let mut is_new = pending;
        let mut full = pending;
        let mut order_only = false;
        if !pending {
            pace.fresh();
            let woke = match look_again {
                Some(at) => match tokio::time::timeout_at(at, events.next()).await {
                    Err(_) => Some(Wake::Gone),
                    Ok(w) => w,
                },
                None => events.next().await,
            };
            let woke = woke.ok_or("signals ended")?;
            is_new = woke == Wake::New;
            full = is_new || woke == Wake::Back;
            order_only = woke == Wake::Order;
        }
        // Settle: go on when nothing new came for a second.
        loop {
            match tokio::time::timeout(Duration::from_secs(1), events.next()).await {
                Err(_) => break,
                Ok(Some(w)) => {
                    is_new |= w == Wake::New;
                    full |= is_new || w == Wake::Back;
                    order_only |= w == Wake::Order;
                }
                Ok(None) => {
                    ended = true;
                    break;
                }
            }
        }
        // Pads left without their device first: what follows then sees only pads somebody can hold.
        let seen = orphans.clone();
        let dropped = tokio::task::spawn_blocking(move || {
            let mut seen = seen.lock().unwrap_or_else(|e| e.into_inner());
            drop_orphans(
                &Real::default(),
                &mut seen,
                std::time::Instant::now(),
                ORPHAN_GRACE,
            )
        })
        .await;
        look_again = None;
        match dropped {
            Ok((did, again)) => {
                if !did.is_empty() {
                    tracing::info!("inputplumber: {did:?}");
                }
                look_again = again.map(|d| tokio::time::Instant::now() + d);
            }
            Err(e) => tracing::warn!("inputplumber: {e}"),
        }
        if !full && order_only {
            // Only the order changed: the profiles may belong to other pads now, nothing else is wrong.
            let rep =
                tokio::task::spawn_blocking(
                    || crate::layout_apply::reconcile_now(&Real::default()),
                )
                .await;
            let mut wants_retry = false;
            match rep {
                Ok(rep) => {
                    wants_retry = rep.retry();
                    rep.log();
                }
                Err(e) => tracing::warn!("inputplumber: {e}"),
            }
            if ended {
                return Err("signals ended".to_owned());
            }
            pending = pace.after(false, wants_retry).run_again;
            continue;
        }
        if !full {
            if ended {
                return Err("signals ended".to_owned());
            }
            continue;
        }
        let r = tokio::task::spawn_blocking(move || {
            let p = Real::default();
            let saved = Saved::load();
            let mut did = apply_saved(&p, &saved);
            // Rumble and PlayStation targets next: InputPlumber forgets them with the composite.
            match apply_prefs(&p, &Saved::load()) {
                Ok(more) if !more.is_empty() => {
                    tracing::info!("inputplumber: put back {more:?}");
                    if let Ok(d) = &mut did {
                        d.extend(more);
                    }
                }
                Ok(_) => {}
                Err(e) => tracing::info!("inputplumber: prefs not put back: {e}"),
            }
            // What this InputPlumber can do is part of the wanted profile: a changed feature set makes the
            // reconcile below load again. Open menus and the pad-to-target map are dropped first.
            set_features(p.probe_features());
            if is_new {
                crate::layout_sets::ip_changed();
            } else {
                crate::layout_sets::controller_back();
            }
            // Profiles last: apply_saved's order and target changes come first (sequence rule).
            let rep = crate::layout_apply::reconcile_now(&p);
            (did, rep)
        })
        .await;
        let mut did_something = false;
        let mut wants_retry = false;
        match r {
            Ok((did, rep)) => {
                match did {
                    Ok(did) if !did.is_empty() => {
                        did_something = true;
                        tracing::info!("inputplumber: put back {did:?}");
                    }
                    Ok(_) => {}
                    Err(e) => tracing::info!("inputplumber: nothing put back: {e}"),
                }
                wants_retry = rep.retry();
                rep.log();
            }
            Err(e) => tracing::warn!("inputplumber: {e}"),
        }
        if ended {
            return Err("signals ended".to_owned());
        }
        let next = pace.after(did_something, wants_retry);
        pending = next.run_again;
        if next.drop_signals {
            while futures_util::FutureExt::now_or_never(events.next())
                .flatten()
                .is_some()
            {}
        }
    }
}

/// What `keep` does after a pass.
#[derive(Debug, PartialEq, Eq)]
struct Next {
    /// Run once more right away (after the one-second settle) instead of waiting for a signal.
    run_again: bool,
    /// Throw away the signals our own changes caused.
    drop_signals: bool,
}

/// The pacing of `keep`'s passes.
///
/// Passes in a row that changed something (`streak`): each change makes InputPlumber send new signals,
/// so after one that did something we run once more (apply_saved is idempotent); after MAX_STREAK we
/// drop the signals our own changes caused and wait for a fresh outside one. Passes in a row whose
/// layout could not be applied yet (`retries`: a combo button held, a failed load, a vanished pad) are
/// repeated up to MAX_RETRIES times.
#[derive(Debug, Default)]
struct Pace {
    streak: u32,
    retries: u32,
}

const MAX_STREAK: u32 = 3;
const MAX_RETRIES: u32 = 5;

impl Pace {
    /// A fresh outside signal is being waited for / arrived: the counts start over.
    fn fresh(&mut self) {
        self.streak = 0;
        self.retries = 0;
    }

    fn after(&mut self, did_something: bool, wants_retry: bool) -> Next {
        let mut next = Next {
            run_again: false,
            drop_signals: false,
        };
        if did_something {
            self.streak += 1;
            if self.streak < MAX_STREAK {
                next.run_again = true;
            } else {
                next.drop_signals = true;
            }
        }
        if wants_retry {
            if self.retries < MAX_RETRIES {
                self.retries += 1;
                next.run_again = true;
            }
        } else {
            self.retries = 0;
        }
        next
    }
}

#[cfg(test)]
#[path = "inputplumber_tests.rs"]
mod tests;
