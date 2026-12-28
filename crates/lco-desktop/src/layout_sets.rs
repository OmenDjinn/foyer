//! Action sets and radial menus while a game runs: what the console does with the `lco_*` events the patched
//! InputPlumber's D-Bus target emits for a layout that uses them ([`crate::layout_profile::generate_set`]).
//! SPDX-License-Identifier: GPL-3.0-only
//!
//! * `lco_set_<n>` (1.0 on press): the pad switches to action set `n`: the new set is stored
//!   ([`current_set`]) and [`crate::layout_apply::reconcile_now`] loads the cached profile of that set (it waits
//!   while a combo button is held, like every load). A menu that is open closes without firing.
//! * `lco_open_<id>` (1.0 on press, 0.0 on release), `lco_ms_x` / `lco_ms_y` (the menu's stick),
//!   `lco_click`, `lco_cancel`: the radial menu. [`step`] is the whole state machine and has no side
//!   effects; [`Engine`] does what its [`Act`]s say (the overlay messages of [`crate::radial_client`], the
//!   key and mouse events sent to the pad's composite).
//!
//! One thread (`lco-sets`) owns all state; the signal listener (an async task on the bus runtime) and the
//! hooks of the console only send it messages. [`start`] runs from [`crate::inputplumber::keep`].

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::f64::consts::{PI, TAU};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::inputplumber::Plumber;
use crate::layout::{MenuEntry, Target, VirtualMenu};
use crate::radial_client::{self, EntrySpec, MenuSpec};

/// The overlay is told to open a menu this long after the opener went down: a quick tap shows and fires
/// nothing.
pub const PEEK: Duration = Duration::from_millis(100);
/// A menu that is still open after this long is closed without firing.
pub const MAX_OPEN: Duration = Duration::from_secs(30);
/// The overlay socket may be dead this long before a menu with nothing selected is given up.
pub const OVERLAY_DEAD: Duration = Duration::from_secs(2);
/// A slice keeps the selection until the stick is this many degrees past its edge.
pub const HYSTERESIS_DEG: f64 = 8.0;
/// How long a key or mouse button of a menu entry is held down.
pub const HOLD: Duration = Duration::from_millis(40);
/// A stick that jumps straight to (0,0) this long before the opener's release is the layer pop's neutral,
/// not the person: the pick from before it stands.
pub const NEUTRAL_GRACE: Duration = Duration::from_millis(60);
/// The worker waits this long for the other axis of the menu stick (IP sends x and y as two signals).
const PAIR_WAIT: Duration = Duration::from_millis(3);

// ---------------------------------------------------------------------------------------------
// The set of each pad

/// Pad key -> the action set it is on; a pad with no entry is on the base (0).
static SETS: Mutex<BTreeMap<String, usize>> = Mutex::new(BTreeMap::new());

/// The action set the pad is on (0 is the base). [`crate::layout_apply`] clamps it to the sets the pad's
/// layout has.
pub fn current_set(pad_key: &str) -> usize {
    SETS.lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(pad_key)
        .copied()
        .unwrap_or(0)
}

/// Every pad that is not on the base set, with its set (what the overlay is told).
pub fn all() -> Vec<(String, usize)> {
    SETS.lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|(k, n)| (k.clone(), *n))
        .collect()
}

/// Puts a pad on a set (the caller reconciles).
pub fn set_current(pad_key: &str, n: usize) {
    let mut g = SETS.lock().unwrap_or_else(|e| e.into_inner());
    if n == 0 {
        g.remove(pad_key);
    } else {
        g.insert(pad_key.to_owned(), n);
    }
}

/// A pad goes back to the base set (its layout changed, or it was switched on) and its menu closes.
pub fn reset_pad(pad_key: &str) {
    SETS.lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(pad_key);
    send(In::Loaded(pad_key.to_owned()));
}

/// Every pad goes back to the base set (a game started or ended, the console ends) and a menu closes.
pub fn reset_all() {
    SETS.lock().unwrap_or_else(|e| e.into_inner()).clear();
    send(In::Abort);
}

/// A pad got another profile: a menu that pad had open closes without firing.
pub fn note_loaded(pad_key: &str) {
    send(In::Loaded(pad_key.to_owned()));
}

/// Closes an open menu without firing (the guide overlay opened).
pub fn close_menus() {
    send(In::Abort);
}

/// The overlay is on (the setting, and a desktop that can draw it). On until the console says otherwise.
static OVERLAY_ON: AtomicBool = AtomicBool::new(true);

/// The console's word on the overlay. Off: no radial menu opens, an open one is closed and the radial
/// overlay process is stopped. The profiles follow at the next apply pass.
pub fn set_overlay_on(on: bool) {
    OVERLAY_ON.store(on, Ordering::SeqCst);
    if !on {
        send(In::OverlayOff);
    }
}

/// See [`set_overlay_on`].
pub fn overlay_on() -> bool {
    OVERLAY_ON.load(Ordering::SeqCst)
}

/// InputPlumber (re)started or a composite appeared: the pad-to-target map is read again and a menu closes.
pub fn ip_changed() {
    send(In::IpChanged);
}

/// A player that waited has a controller again: the map is read again. Only a menu whose player is gone closes,
/// so somebody else who holds one open just then keeps it.
pub fn controller_back() {
    send(In::ControllerBack);
}

/// The connector the radial overlay opens on (the one of the game's window); None (the default): the
/// overlay decides. Nothing in the console knows the game window's connector yet, so nothing calls this; the
/// value is read at every open, so a caller may set it at any time.
pub fn set_output(connector: Option<String>) {
    *OUTPUT.lock().unwrap_or_else(|e| e.into_inner()) = connector;
}

static OUTPUT: Mutex<Option<String>> = Mutex::new(None);

// ---------------------------------------------------------------------------------------------
// Events

/// One `InputEvent` of the pad's D-Bus target as the state machine takes it.
#[derive(Debug, Clone, PartialEq)]
pub enum Ev {
    /// The opener of menu `id` went down or up.
    Open {
        /// The menu's id.
        id: String,
        /// Pressed (true) or released.
        down: bool,
    },
    /// The menu stick moved: one axis at a time (IP sends x and y apart; y is negative up).
    Stick {
        /// New x, if this event is the x axis.
        x: Option<f64>,
        /// New y, if this event is the y axis.
        y: Option<f64>,
    },
    /// South, on a menu that fires on click.
    Click,
    /// East.
    Cancel,
    /// Time passed (the peek and the 30 s limit are looked at).
    Tick,
    /// Close without firing (set change, profile load, pad gone, game stop, guide open, IP restart, timeout).
    Abort,
    /// The overlay socket has been dead for more than [`OVERLAY_DEAD`].
    OverlayDead,
}

/// What an event name means.
#[derive(Debug, Clone, PartialEq)]
pub enum Signal {
    /// Switch to action set `n`.
    Set(usize),
    /// A menu event.
    Menu(Ev),
}

/// Reads one `InputEvent` (`name`, `value`): None for names that are not ours and for the release of
/// `lco_set_<n>`, `lco_click` and `lco_cancel` (only the press counts).
pub fn parse_signal(name: &str, value: f64) -> Option<Signal> {
    let down = value >= 0.5;
    if let Some(n) = name.strip_prefix("lco_set_") {
        let n: usize = n.parse().ok()?;
        return down.then_some(Signal::Set(n));
    }
    if let Some(id) = name.strip_prefix("lco_open_") {
        if id.is_empty() {
            return None;
        }
        return Some(Signal::Menu(Ev::Open {
            id: id.to_owned(),
            down,
        }));
    }
    match name {
        "lco_ms_x" if value.is_finite() => Some(Signal::Menu(Ev::Stick {
            x: Some(value),
            y: None,
        })),
        "lco_ms_y" if value.is_finite() => Some(Signal::Menu(Ev::Stick {
            x: None,
            y: Some(value),
        })),
        "lco_click" => down.then_some(Signal::Menu(Ev::Click)),
        "lco_cancel" => down.then_some(Signal::Menu(Ev::Cancel)),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// The state machine

/// A menu that is open.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenMenu {
    /// The menu.
    pub menu: VirtualMenu,
    /// The selected slice.
    pub sel: Option<usize>,
    /// The stick as last seen (x, y; y negative up).
    pub stick: (f64, f64),
    /// When the opener went down.
    pub opened: Instant,
    /// The overlay has been told to open it.
    pub shown: bool,
    /// The slice that was selected when the stick jumped to exactly (0,0), and when.
    pub neutral: Option<(usize, Instant)>,
}

/// No menu, or one.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum MState {
    /// No menu is open.
    #[default]
    Closed,
    /// A menu is open.
    Open(OpenMenu),
}

/// What the machine wants done.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// Show the menu.
    OverlayOpen(MenuSpec),
    /// The selection changed.
    OverlaySel(Option<u8>),
    /// Slice `i` was chosen.
    OverlayFire(u8),
    /// Close without choosing.
    OverlayClose,
    /// Press this entry's keys and buttons.
    Output(MenuEntry),
}

/// The overlay's description of a menu.
pub fn spec_of(m: &VirtualMenu) -> MenuSpec {
    MenuSpec {
        name: m.name.clone(),
        entries: m
            .entries
            .iter()
            .map(|e| EntrySpec {
                label: e.label.clone(),
            })
            .collect(),
        center_cancel: m.center_cancel,
        size: m.size,
        opacity: m.opacity,
    }
}

/// The slice a stick points at. IP's y is negative up, so the clockwise angle from up is
/// `atan2(x, -y)`; slice `k` is centred on `k * 2pi/N` and a slice keeps the selection until the stick is
/// [`HYSTERESIS_DEG`] past its edge. Below `select_deflection` the stick selects nothing when the menu has
/// a cancel zone (`center_cancel`); a menu without one keeps what was selected.
pub fn pick(m: &VirtualMenu, (x, y): (f64, f64), prev: Option<usize>) -> Option<usize> {
    let n = m.entries.len();
    if n == 0 {
        return None;
    }
    if x.hypot(y) < f64::from(m.select_deflection) {
        return if m.center_cancel { None } else { prev };
    }
    let angle = x.atan2(-y).rem_euclid(TAU);
    let width = TAU / n as f64;
    let cand = (angle / width).round() as usize % n;
    if let Some(c) = prev.filter(|c| *c < n && *c != cand) {
        let mut d = (angle - c as f64 * width).abs();
        if d > PI {
            d = TAU - d;
        }
        if d <= width / 2.0 + HYSTERESIS_DEG.to_radians() {
            return Some(c);
        }
    }
    Some(cand)
}

fn close(o: &OpenMenu, acts: &mut Vec<Act>) {
    if o.shown {
        acts.push(Act::OverlayClose);
    }
}

fn fire(o: &OpenMenu, now: Instant, acts: &mut Vec<Act>) {
    // IP pops the menu's layer before it reports the release, and the pop sends the stick home: a (0,0)
    // that came just before the release is not "let go in the middle"
    let sel = o.sel.or_else(|| {
        o.neutral
            .filter(|(_, at)| now.saturating_duration_since(*at) <= NEUTRAL_GRACE)
            .map(|(i, _)| i)
    });
    match sel.and_then(|i| Some((i, o.menu.entries.get(i)?))) {
        Some((i, e)) => {
            acts.push(Act::OverlayFire(i as u8));
            acts.push(Act::Output(e.clone()));
        }
        None => acts.push(Act::OverlayClose),
    }
}

/// One step of the menu: the new state and what to do. No clock, no bus, no sockets: `now` is given and
/// `menus` are the menus of the layout the pad has.
pub fn step(state: MState, ev: Ev, now: Instant, menus: &[VirtualMenu]) -> (MState, Vec<Act>) {
    let mut acts = Vec::new();
    let mut o = match state {
        MState::Closed => {
            if let Ev::Open { id, down: true } = ev
                && let Some(m) = menus.iter().find(|m| m.id == id)
                && !m.entries.is_empty()
            {
                let o = OpenMenu {
                    menu: m.clone(),
                    sel: None,
                    stick: (0.0, 0.0),
                    opened: now,
                    shown: false,
                    neutral: None,
                };
                return (MState::Open(o), acts);
            }
            return (MState::Closed, acts);
        }
        MState::Open(o) => o,
    };
    if now.saturating_duration_since(o.opened) >= MAX_OPEN {
        close(&o, &mut acts);
        return (MState::Closed, acts);
    }
    // a late event of a menu that is due to be shown shows it first
    if !o.shown && now.saturating_duration_since(o.opened) >= PEEK {
        o.shown = true;
        acts.push(Act::OverlayOpen(spec_of(&o.menu)));
        if let Some(i) = o.sel {
            acts.push(Act::OverlaySel(Some(i as u8)));
        }
    }
    match ev {
        // a press again: nothing changes
        Ev::Open { down: true, .. } | Ev::Tick => {}
        Ev::Open { id, down: false } => {
            if id == o.menu.id {
                if o.shown {
                    match o.menu.activation {
                        crate::layout::Activation::Release => fire(&o, now, &mut acts),
                        crate::layout::Activation::Click => acts.push(Act::OverlayClose),
                    }
                }
                return (MState::Closed, acts);
            }
        }
        Ev::Stick { x, y } => {
            if let Some(x) = x {
                o.stick.0 = x;
            }
            if let Some(y) = y {
                o.stick.1 = y;
            }
            let sel = pick(&o.menu, o.stick, o.sel);
            o.neutral = match (o.stick.0.hypot(o.stick.1) < 1e-9, o.sel, sel) {
                (true, Some(i), None) => Some((i, now)),
                (true, ..) => o.neutral,
                _ => None,
            };
            if sel != o.sel {
                o.sel = sel;
                if o.shown {
                    acts.push(Act::OverlaySel(sel.map(|i| i as u8)));
                }
            }
        }
        Ev::Click => {
            if o.shown && o.menu.activation == crate::layout::Activation::Click && o.sel.is_some() {
                fire(&o, now, &mut acts);
                return (MState::Closed, acts);
            }
        }
        Ev::Cancel | Ev::Abort => {
            close(&o, &mut acts);
            return (MState::Closed, acts);
        }
        // the overlay cannot be reached and the person cannot see a selection: nothing to fire blind
        Ev::OverlayDead => {
            if o.sel.is_none() {
                close(&o, &mut acts);
                return (MState::Closed, acts);
            }
        }
    }
    (MState::Open(o), acts)
}

// ---------------------------------------------------------------------------------------------
// Output

/// What is held down right now, as (composite path, event name): the guards register here so the console's
/// exit can let go of whatever is left.
static HELD: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

/// Where what is held is written, so a console that dies between a press and its release (a kill, an
/// out-of-memory) lets go of it when the next one starts. None in tests and without a runtime directory.
fn held_file() -> Option<std::path::PathBuf> {
    if crate::fakes_required() {
        return None;
    }
    let rt = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())?;
    Some(rt.join("lutris-console").join("held-keys.txt"))
}

fn save_held(h: &[(String, String)]) {
    if let Some(f) = held_file() {
        write_held(&f, h);
    }
}

/// Writes the held list to `file` (one "path TAB name" per line); an empty list removes the file.
fn write_held(file: &std::path::Path, h: &[(String, String)]) {
    if h.is_empty() {
        let _ = std::fs::remove_file(file);
        return;
    }
    if let Some(d) = file.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let text: String = h.iter().map(|(p, n)| format!("{p}\t{n}\n")).collect();
    let _ = std::fs::write(file, text);
}

/// Lets go of what a console that did not end properly left held (its file), then forgets it.
fn recover_held(p: &dyn Plumber) {
    if let Some(f) = held_file() {
        recover_held_from(p, &f);
    }
}

fn recover_held_from(p: &dyn Plumber, file: &std::path::Path) {
    let Ok(text) = std::fs::read_to_string(file) else {
        return;
    };
    for line in text.lines().rev() {
        if let Some((path, name)) = line.split_once('\t') {
            let _ = p.send_event(path, name, false);
        }
    }
    let _ = std::fs::remove_file(file);
}

/// The IP event name of a menu entry's key or mouse button; None for anything else.
pub fn event_name(t: &Target) -> Option<String> {
    match t {
        Target::Key(k) => Some(format!("Keyboard:{k}")),
        Target::Mouse(b) => Some(format!("Mouse:Button:{}", b.ip_name())),
        _ => None,
    }
}

/// Presses; releases in reverse when dropped, also on an error half way or a panic.
struct Pressed<'a> {
    p: &'a dyn Plumber,
    path: &'a str,
    down: Vec<String>,
}

impl Pressed<'_> {
    fn press(&mut self, name: String) -> Result<(), String> {
        // registered first: a press that errors may still have reached InputPlumber
        {
            let mut h = HELD.lock().unwrap_or_else(|e| e.into_inner());
            h.push((self.path.to_owned(), name.clone()));
            save_held(&h);
        }
        self.down.push(name.clone());
        self.p.send_event(self.path, &name, true)
    }
}

impl Drop for Pressed<'_> {
    fn drop(&mut self) {
        for name in self.down.drain(..).rev() {
            let _ = self.p.send_event(self.path, &name, false);
            let mut h = HELD.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(i) = h.iter().position(|(p, n)| p == self.path && *n == name) {
                h.remove(i);
            }
            save_held(&h);
        }
    }
}

/// Sends an entry's chord to the composite: a press of each, `hold`, a release of each in reverse. The
/// releases always go out (the guard), also when a press failed.
pub fn output_chord(
    p: &dyn Plumber,
    path: &str,
    chord: &[Target],
    hold: Duration,
) -> Result<(), String> {
    let names: Vec<String> = chord.iter().filter_map(event_name).collect();
    if names.is_empty() {
        return Ok(());
    }
    let mut g = Pressed {
        p,
        path,
        down: Vec::new(),
    };
    for n in names {
        g.press(n)?;
    }
    if !hold.is_zero() {
        std::thread::sleep(hold);
    }
    Ok(())
}

/// Lets go of everything the guards still hold (the console exits while an entry is being pressed).
pub fn release_held(p: &dyn Plumber) {
    let left: Vec<(String, String)> =
        std::mem::take(&mut *HELD.lock().unwrap_or_else(|e| e.into_inner()));
    for (path, name) in left.into_iter().rev() {
        let _ = p.send_event(&path, &name, false);
    }
}

// ---------------------------------------------------------------------------------------------
// The engine

/// A pad as the engine knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PadRef {
    /// The pad's key (layouts are by it).
    pub key: String,
    /// The composite device's path.
    pub path: String,
}

/// What the engine needs from the console; tests give it fakes.
pub trait Env {
    /// The InputPlumber client.
    fn plumber(&self) -> &dyn Plumber;
    /// Sends the overlay a message; false when it cannot be reached.
    fn overlay(&self, m: &radial_client::Msg) -> bool;
    /// A menu is about to be wanted: start the overlay process if it is not there.
    fn arm(&self);
    /// The connector the menu opens on, if known.
    fn output(&self) -> Option<String>;
    /// The overlay is on: a radial menu is drawn by it, so with it off none opens.
    fn overlay_on(&self) -> bool {
        true
    }
    /// The menus of the layout the pad has in the game in front (empty: none wanted).
    fn menus(&self, pad_key: &str) -> Vec<VirtualMenu>;
    /// How many sets that layout has (0: no layout wanted for the pad now).
    fn set_count(&self, pad_key: &str) -> usize;
    /// The set the pad is on.
    fn current_set(&self, pad_key: &str) -> usize;
    /// Stores the set and reconciles the pad's profile.
    fn apply_set(&self, pad_key: &str, n: usize) -> crate::layout_apply::Report;
    /// The pad is still there and on.
    fn pad_alive(&self, pad_key: &str) -> bool;
    /// The targets the pad's composite has now (all of them when they cannot be read).
    fn caps(&self, path: &str) -> crate::layout_profile::Caps {
        self.plumber()
            .target_types(path)
            .map_or(crate::layout_profile::Caps::ALL, |t| {
                crate::layout_apply::caps_of(&t)
            })
    }
}

/// The state the worker owns.
pub struct Engine {
    state: MState,
    owner: Option<PadRef>,
    dead_since: Option<Instant>,
    hold: Duration,
    retry: Option<(String, u32, Instant)>,
    checked: Instant,
    /// The menu stick of each pad as last reported, whether or not a menu was open: IP replays it when the
    /// menu's layer comes on, before it reports the opener, and does not repeat an unchanged value.
    sticks: HashMap<String, (f64, f64)>,
}

/// Passes tried again for a set switch that waited for the combo to be let go.
const SET_RETRIES: u32 = 5;
const SET_RETRY_EVERY: Duration = Duration::from_millis(300);
const ALIVE_EVERY: Duration = Duration::from_secs(1);

impl Engine {
    /// A fresh engine; `hold` is how long output keys stay down ([`HOLD`]).
    pub fn new(hold: Duration, now: Instant) -> Engine {
        Engine {
            state: MState::Closed,
            owner: None,
            dead_since: None,
            hold,
            retry: None,
            checked: now,
            sticks: HashMap::new(),
        }
    }

    /// The stick values are not known any more (IP restarted, a profile was loaded).
    pub fn forget_sticks(&mut self) {
        self.sticks.clear();
    }

    /// A menu is open.
    pub fn is_open(&self) -> bool {
        matches!(self.state, MState::Open(_))
    }

    /// The state (tests).
    pub fn state(&self) -> &MState {
        &self.state
    }

    /// When the worker must look again with nothing new having come: None = no need.
    pub fn next_wake(&self, now: Instant) -> Option<Duration> {
        let mut w: Option<Duration> = None;
        let mut take = |d: Duration| w = Some(w.map_or(d, |x| x.min(d)));
        if self.is_open() {
            take(Duration::from_millis(25));
        }
        if let Some((_, _, at)) = &self.retry {
            take(at.saturating_duration_since(now));
        }
        w
    }

    /// One event of a pad.
    pub fn signal(&mut self, env: &dyn Env, pad: &PadRef, sig: Signal, now: Instant) {
        match sig {
            Signal::Set(n) => self.switch_set(env, pad, n),
            Signal::Menu(ev) => {
                if let Ev::Stick { x, y } = &ev {
                    let s = self.sticks.entry(pad.key.clone()).or_default();
                    s.0 = x.unwrap_or(s.0);
                    s.1 = y.unwrap_or(s.1);
                }
                if let Some(o) = &self.owner
                    && self.is_open()
                    && o.key != pad.key
                {
                    // one menu at a time: the other pad's events are not for it
                    return;
                }
                let opening = matches!(ev, Ev::Open { down: true, .. }) && !self.is_open();
                let menus = if opening && env.overlay_on() {
                    env.menus(&pad.key)
                } else {
                    Vec::new()
                };
                // arm only for a menu this layout has: no overlay process for a stale id
                let known = match &ev {
                    Ev::Open { id, .. } => menus.iter().any(|m| &m.id == id),
                    _ => false,
                };
                if opening && known {
                    env.arm();
                }
                self.run(env, ev, now, &menus, Some(pad));
            }
        }
    }

    fn switch_set(&mut self, env: &dyn Env, pad: &PadRef, n: usize) {
        if n == env.current_set(&pad.key) || n >= env.set_count(&pad.key) {
            return;
        }
        // any open menu closes without firing
        if self.is_open() {
            self.run(env, Ev::Abort, Instant::now(), &[], None);
        }
        let rep = env.apply_set(&pad.key, n);
        self.retry = rep
            .retry()
            .then(|| (pad.key.clone(), 0, Instant::now() + SET_RETRY_EVERY));
    }

    /// Time passed: the peek, the 30 s limit, the dead overlay, a vanished pad, a set switch that waits.
    pub fn tick(&mut self, env: &dyn Env, now: Instant) {
        if self.is_open() {
            if let Some(o) = &self.owner
                && now.saturating_duration_since(self.checked) >= ALIVE_EVERY
            {
                self.checked = now;
                if !env.pad_alive(&o.key) {
                    self.run(env, Ev::Abort, now, &[], None);
                }
            }
            if self.is_open() {
                self.run(env, Ev::Tick, now, &[], None);
            }
            if self.is_open()
                && let Some(since) = self.dead_since
                && now.saturating_duration_since(since) > OVERLAY_DEAD
            {
                self.run(env, Ev::OverlayDead, now, &[], None);
            }
        }
        if let Some((key, tries, at)) = self.retry.clone()
            && now >= at
        {
            let rep = env.apply_set(&key, env.current_set(&key));
            self.retry = (rep.retry() && tries + 1 < SET_RETRIES)
                .then(|| (key, tries + 1, now + SET_RETRY_EVERY));
        }
    }

    /// Closes an open menu without firing (a safety close).
    pub fn abort(&mut self, env: &dyn Env) {
        if self.is_open() {
            self.run(env, Ev::Abort, Instant::now(), &[], None);
        }
    }

    /// The pad got another profile: its menu closes.
    pub fn loaded(&mut self, env: &dyn Env, pad_key: &str) {
        self.sticks.remove(pad_key);
        if self.owner.as_ref().is_some_and(|o| o.key == pad_key) {
            self.abort(env);
        }
    }

    fn run(
        &mut self,
        env: &dyn Env,
        ev: Ev,
        now: Instant,
        menus: &[VirtualMenu],
        pad: Option<&PadRef>,
    ) {
        let was_open = self.is_open();
        let (state, acts) = step(std::mem::take(&mut self.state), ev, now, menus);
        self.state = state;
        let mut acts = acts;
        if !was_open && self.is_open() {
            self.owner = pad.cloned();
            self.dead_since = None;
            self.checked = now;
            // the stick was already pushed when the opener came: take it as the first position
            if let Some(&(x, y)) = pad.and_then(|p| self.sticks.get(&p.key))
                && x.hypot(y) >= 1e-9
            {
                let ev = Ev::Stick {
                    x: Some(x),
                    y: Some(y),
                };
                let (st, more) = step(std::mem::take(&mut self.state), ev, now, &[]);
                self.state = st;
                acts.extend(more);
            }
        }
        for a in acts {
            self.apply(env, a);
        }
        if !self.is_open() {
            self.owner = None;
            self.dead_since = None;
        }
    }

    fn apply(&mut self, env: &dyn Env, act: Act) {
        use radial_client::Msg;
        let sent = match act {
            Act::OverlayOpen(menu) => Some(env.overlay(&Msg::Open {
                menu,
                output: env.output(),
            })),
            Act::OverlaySel(i) => Some(env.overlay(&Msg::Sel(i))),
            Act::OverlayFire(i) => Some(env.overlay(&Msg::Fire(i))),
            Act::OverlayClose => Some(env.overlay(&Msg::Close)),
            Act::Output(entry) => {
                if let Some(o) = &self.owner {
                    // a key or button the pad has no target for would be sent into the void
                    let caps = env.caps(&o.path);
                    let chord: Vec<Target> = entry
                        .chord
                        .iter()
                        .filter(|t| match t {
                            Target::Key(_) => caps.has_keyboard,
                            Target::Mouse(_) => caps.has_mouse,
                            _ => true,
                        })
                        .cloned()
                        .collect();
                    if chord.len() != entry.chord.len() {
                        tracing::warn!(
                            "radial menu: {:?} needs a keyboard or mouse target the pad does not have",
                            entry.label
                        );
                    } else if let Err(e) = output_chord(env.plumber(), &o.path, &chord, self.hold) {
                        tracing::warn!("radial menu: {:?} not sent: {e}", entry.label);
                    }
                }
                None
            }
        };
        match sent {
            Some(true) => self.dead_since = None,
            Some(false) if self.dead_since.is_none() => self.dead_since = Some(Instant::now()),
            Some(false) | None => {}
        }
    }

    /// The console ends: a menu closes, and what is held is let go.
    pub fn shutdown(&mut self, env: &dyn Env) {
        self.abort(env);
        release_held(env.plumber());
    }
}

// ---------------------------------------------------------------------------------------------
// The thread

/// Messages of the worker.
enum In {
    /// An `InputEvent` of a D-Bus target (its path, the event name, the value).
    Signal {
        path: String,
        name: String,
        value: f64,
    },
    /// The two axes of a target's menu stick, as one update (each None if it did not come).
    Stick {
        path: String,
        x: Option<f64>,
        y: Option<f64>,
    },
    IpChanged,
    /// See [`controller_back`].
    ControllerBack,
    /// A pad got a profile (or its layout changed).
    Loaded(String),
    Abort,
    /// The overlay was switched off.
    OverlayOff,
    Stop(Sender<()>),
}

fn tx() -> &'static Mutex<Option<Sender<In>>> {
    static TX: OnceLock<Mutex<Option<Sender<In>>>> = OnceLock::new();
    TX.get_or_init(|| Mutex::new(None))
}

fn send(m: In) {
    if let Some(t) = tx().lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        let _ = t.send(m);
    }
}

/// Starts the worker and the signal listener (once). Not in test mode: no bus then.
pub fn start() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    if crate::fakes_required() {
        return;
    }
    ONCE.call_once(|| {
        let (t, rx) = mpsc::channel::<In>();
        *tx().lock().unwrap_or_else(|e| e.into_inner()) = Some(t.clone());
        let spawned = std::thread::Builder::new()
            .name("lco-sets".into())
            .spawn(move || run(rx));
        if let Err(e) = spawned {
            tracing::warn!("action sets: the worker did not start: {e}");
            return;
        }
        crate::bus::spawn(async move { listen(t).await });
    });
}

/// The console ends: a menu closes, held keys are let go, the radial overlay ends. Waits a little.
pub fn stop() {
    let (d, r) = mpsc::channel();
    let started = tx()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .is_some_and(|t| t.send(In::Stop(d)).is_ok());
    if started {
        let _ = r.recv_timeout(Duration::from_millis(800));
    }
}

const TARGET_NS: &str = "/org/shadowblip/InputPlumber/devices/target";
const TARGET_IFACE: &str = "org.shadowblip.Input.DBusDevice";

/// Forwards every `InputEvent` of every D-Bus target to the worker. One match rule on the path namespace of
/// the targets, so a target made after a composite was re-created is heard without subscribing again; the
/// bus keeps the rule across InputPlumber restarts (the sender is its well-known name).
async fn listen(t: Sender<In>) {
    use futures_util::StreamExt;
    loop {
        let r: Result<(), String> = async {
            let c = zbus::Connection::system()
                .await
                .map_err(crate::activate::es)?;
            let rule = zbus::MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .sender("org.shadowblip.InputPlumber")
                .map_err(crate::activate::es)?
                .interface(TARGET_IFACE)
                .map_err(crate::activate::es)?
                .member("InputEvent")
                .map_err(crate::activate::es)?
                .path_namespace(TARGET_NS)
                .map_err(crate::activate::es)?
                .build();
            let mut s = zbus::MessageStream::for_match_rule(rule, &c, Some(512))
                .await
                .map_err(crate::activate::es)?;
            while let Some(m) = s.next().await {
                let Ok(m) = m else { continue };
                let Some(path) = m.header().path().map(|p| p.to_string()) else {
                    continue;
                };
                let Ok((name, value)) = m.body().deserialize::<(String, f64)>() else {
                    continue;
                };
                if !name.starts_with("lco_") {
                    continue;
                }
                if t.send(In::Signal { path, name, value }).is_err() {
                    return Ok(());
                }
            }
            Err("the signal stream ended".to_owned())
        }
        .await;
        match r {
            Ok(()) => return,
            Err(e) => tracing::debug!("action sets: not listening: {e}"),
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
}

/// D-Bus target path -> pad.
#[derive(Default)]
struct Mapper {
    by_path: HashMap<String, PadRef>,
    read_at: Option<Instant>,
}

impl Mapper {
    fn refresh(&mut self, env: &dyn Env, now: Instant) -> Vec<PadRef> {
        self.read_at = Some(now);
        self.by_path.clear();
        let mut pads = Vec::new();
        let Ok(s) = env.plumber().state() else {
            return pads;
        };
        for pad in s.pads.iter().filter(|p| p.on && !p.empty) {
            let r = PadRef {
                key: pad.key.clone(),
                path: pad.path.clone(),
            };
            for t in env.plumber().dbus_target_paths(&pad.path) {
                self.by_path.insert(t, r.clone());
            }
            pads.push(r);
        }
        pads
    }

    fn pad_of(&mut self, env: &dyn Env, path: &str, now: Instant) -> Option<PadRef> {
        if let Some(p) = self.by_path.get(path) {
            return Some(p.clone());
        }
        // a target made since the last read: read again, at most once a second
        if self
            .read_at
            .is_none_or(|t| now.saturating_duration_since(t) >= Duration::from_secs(1))
        {
            self.refresh(env, now);
        }
        self.by_path.get(path).cloned()
    }
}

/// The real thing the worker runs on.
struct RealEnv {
    p: Box<dyn Plumber>,
    client: radial_client::Client,
}

impl RealEnv {
    fn resolved(&self, key: &str) -> Option<crate::layout::PlayerLayout> {
        let act = crate::layout_apply::active();
        let game = act.wanted_game()?.to_owned();
        let slot = self
            .p
            .state()
            .ok()?
            .pads
            .iter()
            .position(|p| p.key == key)?;
        crate::layout_apply::current_layouts()
            .resolve_slot(Some(&game), slot as u32, key)
            .cloned()
    }
}

impl Env for RealEnv {
    fn plumber(&self) -> &dyn Plumber {
        &*self.p
    }
    fn overlay(&self, m: &radial_client::Msg) -> bool {
        self.client.send(m)
    }
    fn arm(&self) {
        self.client.ensure_started();
    }
    fn overlay_on(&self) -> bool {
        overlay_on()
    }
    fn output(&self) -> Option<String> {
        OUTPUT.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    fn menus(&self, pad_key: &str) -> Vec<VirtualMenu> {
        self.resolved(pad_key).map(|l| l.menus).unwrap_or_default()
    }
    fn set_count(&self, pad_key: &str) -> usize {
        self.resolved(pad_key).map_or(0, |l| l.set_count())
    }
    fn current_set(&self, pad_key: &str) -> usize {
        current_set(pad_key)
    }
    fn apply_set(&self, pad_key: &str, n: usize) -> crate::layout_apply::Report {
        set_current(pad_key, n);
        crate::layout_apply::reconcile_now(&*self.p)
    }
    fn pad_alive(&self, pad_key: &str) -> bool {
        let is_it = |p: &crate::inputplumber::Pad| p.on && !p.empty && p.key == pad_key;
        let state = self.p.state();
        state.map(|s| s.pads.iter().any(is_it)).unwrap_or(true)
    }
}

fn run(rx: Receiver<In>) {
    let env = RealEnv {
        p: crate::inputplumber::select(),
        client: radial_client::Client::new(),
    };
    recover_held(&*env.p);
    let mut eng = Engine::new(HOLD, Instant::now());
    let mut map = Mapper::default();
    // what came while the worker waited for the other axis of the stick
    let mut later: VecDeque<In> = VecDeque::new();
    loop {
        let got = if let Some(m) = later.pop_front() {
            Some(m)
        } else {
            match eng.next_wake(Instant::now()) {
                Some(d) => match rx.recv_timeout(d) {
                    Ok(m) => Some(m),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => break,
                },
                None => match rx.recv() {
                    Ok(m) => Some(m),
                    Err(_) => break,
                },
            }
        };
        let Some(m) = got else {
            eng.tick(&env, Instant::now());
            continue;
        };
        // The stream is in order and stays so. IP sends the two axes of the stick as two signals, so the
        // second one of a pair is waited for a moment and the two go on as one position. IP pops the
        // menu's layer (which sends the stick home) before it reports the release; [`step`] knows.
        let m = pair_stick(m, &rx, &mut later);
        let batch = vec![m];
        for m in batch {
            let now = Instant::now();
            match m {
                In::Signal { path, name, value } => {
                    let Some(sig) = parse_signal(&name, value) else {
                        continue;
                    };
                    if let Some(pad) = map.pad_of(&env, &path, now) {
                        eng.signal(&env, &pad, sig, now);
                    }
                }
                In::Stick { path, x, y } => {
                    if let Some(pad) = map.pad_of(&env, &path, now) {
                        eng.signal(&env, &pad, Signal::Menu(Ev::Stick { x, y }), now);
                    }
                }
                In::IpChanged => {
                    eng.abort(&env);
                    eng.forget_sticks();
                    map.refresh(&env, now);
                }
                In::ControllerBack => {
                    let pads = map.refresh(&env, now);
                    eng.controller_back(&env, &pads);
                }
                In::Loaded(key) => eng.loaded(&env, &key),
                In::Abort => eng.abort(&env),
                In::OverlayOff => {
                    eng.abort(&env);
                    env.client.stop();
                }
                In::Stop(done) => {
                    eng.shutdown(&env);
                    env.client.stop();
                    let _ = done.send(());
                    return;
                }
            }
        }
        eng.tick(&env, Instant::now());
    }
    eng.shutdown(&env);
    env.client.stop();
}

/// A stick axis signal of a target waits briefly for the other axis of the same target: the two come as
/// one position (so the angle is never taken from half an update). A message that is not that other axis
/// is put in `later` and the wait ends.
fn pair_stick(first: In, rx: &Receiver<In>, later: &mut VecDeque<In>) -> In {
    let stick_of = |m: &In| match m {
        In::Signal { path, name, value } => match parse_signal(name, *value) {
            Some(Signal::Menu(Ev::Stick { x, y })) => Some((path.clone(), x, y)),
            _ => None,
        },
        _ => None,
    };
    let Some((path, mut x, mut y)) = stick_of(&first) else {
        return first;
    };
    let deadline = Instant::now() + PAIR_WAIT;
    if let Ok(m) = rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        match stick_of(&m) {
            Some((p, bx, by))
                if p == path && (bx.is_some() && x.is_none() || by.is_some() && y.is_none()) =>
            {
                x = bx.or(x);
                y = by.or(y);
            }
            _ => later.push_back(m),
        }
    }
    In::Stick { path, x, y }
}

impl Engine {
    /// Somebody has a controller again. `pads` are all that have one: a menu of another one closes.
    fn controller_back(&mut self, env: &dyn Env, pads: &[PadRef]) {
        if self.owner.as_ref().is_some_and(|o| !pads.contains(o)) {
            self.abort(env);
        }
    }
}

#[cfg(test)]
#[path = "layout_sets_tests.rs"]
mod tests;
