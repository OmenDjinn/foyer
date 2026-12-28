//! The SDL3 reader thread: gamepad subsystem only, no video, never writes to a device.
//!
//! Layering: [`SdlSource`] (the only code that touches SDL) implements
//! [`PadSource`](crate::source::PadSource); [`run`] pumps any source through the pure
//! [`Translator`] into the channel. Tests use [`FakePadSource`](crate::source::FakePadSource).

use crate::PadEvent;
use crate::rescan;
use crate::source::{Ax, Btn, PadSource, RawEvent};
use crate::translate::Translator;
use sdl3::event::Event;
use sdl3::gamepad::{Axis, Button, Gamepad};
use sdl3::joystick::JoystickId;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

/// How long one `next_event` call may last without an event before it returns `None` so the loop
/// can look at its stop flag. NOT how often the thread wakes up: SDL's own timed wait polls
/// about every millisecond when no video driver is running (measured: ~950 wake-ups a second),
/// so [`SdlSource`] polls with its own sleeps instead, see [`POLL_ACTIVE`] and [`POLL_IDLE`].
pub const IDLE_WAIT: Duration = Duration::from_secs(5);

/// Poll step while a pad was active in the last [`ACTIVE_WINDOW`] (input latency at most this).
pub const POLL_ACTIVE: Duration = Duration::from_millis(4);
/// Poll step when nothing happened for a while: about 20 wake-ups a second. The first button press
/// after a long idle may arrive up to this late (SDL offers no file descriptor to block on).
pub const POLL_IDLE: Duration = Duration::from_millis(50);
/// How long after the last event the fast poll step stays.
pub const ACTIVE_WINDOW: Duration = Duration::from_secs(10);

/// When the source polls fast and when slowly (r21-CI-6). Pure: the SDL source feeds it every raw
/// event and asks for the step to sleep. The fast step stays while anything is down (a button, a
/// deflected stick or a pulled trigger: a held direction sends no new events, but its release
/// must be seen within [`POLL_ACTIVE`]) and for [`ACTIVE_WINDOW`] after the last event.
#[derive(Debug, Default)]
pub struct PollGovernor {
    last_event: Option<std::time::Instant>,
    /// Buttons down, per pad.
    buttons: std::collections::HashSet<(u32, Btn)>,
    /// Axes away from rest, per pad.
    axes: std::collections::HashSet<(u32, Ax)>,
}

impl PollGovernor {
    /// The axis counts as away from rest above this (the stick's leave threshold: below it a
    /// held direction is released anyway, and a pad that drifts that little is resting).
    pub const AXIS_ACTIVE: f32 = 0.35;

    /// New governor: no activity yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Note one event, at `now`.
    pub fn note(&mut self, ev: &RawEvent, now: std::time::Instant) {
        self.last_event = Some(now);
        match ev {
            RawEvent::Button { id, button, down } => {
                if *down {
                    self.buttons.insert((*id, *button));
                } else {
                    self.buttons.remove(&(*id, *button));
                }
            }
            RawEvent::Axis { id, axis, value } => {
                if value.abs() >= Self::AXIS_ACTIVE {
                    self.axes.insert((*id, *axis));
                } else {
                    self.axes.remove(&(*id, *axis));
                }
            }
            RawEvent::Removed { id } => {
                self.buttons.retain(|(i, _)| i != id);
                self.axes.retain(|(i, _)| i != id);
            }
            RawEvent::Added { .. } => {}
        }
    }

    /// Is anything held down right now?
    pub fn holding(&self) -> bool {
        !self.buttons.is_empty() || !self.axes.is_empty()
    }

    /// How long to sleep before polling again, at `now`.
    pub fn step(&self, now: std::time::Instant) -> Duration {
        let recent = self
            .last_event
            .is_some_and(|t| now.saturating_duration_since(t) < ACTIVE_WINDOW);
        if self.holding() || recent {
            POLL_ACTIVE
        } else {
            POLL_IDLE
        }
    }
}

/// Reader options.
#[derive(Debug, Clone, Default)]
pub struct ReaderConfig {
    /// Optional SDL controller mapping file (in the config dir), loaded at start.
    pub mapping_file: Option<PathBuf>,
    /// Enumerate pads and send `PadAdded` / `PadRemoved`, but never report button or axis
    /// state. The pads are not even opened. Used by real-pad tests ("enumeration only").
    pub enumerate_only: bool,
    /// Right stick events are made only while this is true (r21-CI-3). The app sets it while the
    /// console window is focused (it does not look at whether a theme reads `Input.right-stick`).
    /// `None`: never (a held stick would wake the UI thread every few milliseconds).
    pub right_stick: Option<Arc<AtomicBool>>,
    /// Also send `PadEvent::Buttons` (the held set of every button, for button combinations).
    /// Off by default: the event is new and most readers do not use it.
    pub buttons: bool,
}

/// Handle of the reader thread. Dropping it asks the thread to stop and joins it.
pub struct ReaderHandle {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
    waker: Option<sdl3::event::EventSender>,
    idle_wakeups: Arc<AtomicU64>,
}

impl std::fmt::Debug for ReaderHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReaderHandle")
            .field("idle_wakeups", &self.idle_wakeups())
            .finish()
    }
}

impl ReaderHandle {
    /// Stop the thread and wait for it.
    pub fn stop(self) {
        drop(self);
    }

    /// How many times the stop-flag wait of the source ran out (one per [`IDLE_WAIT`], 5 s, with
    /// nothing to do). It counts only those timeouts, NOT the OS wake-ups of the thread: the
    /// source sleeps in steps of [`POLL_ACTIVE`] or [`POLL_IDLE`] inside that wait, and those
    /// wake-ups are measured at the OS level (`tests/sdl_smoke.rs`).
    pub fn idle_wakeups(&self) -> u64 {
        self.idle_wakeups.load(Ordering::Relaxed)
    }
}

impl Drop for ReaderHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // wake the thread out of its long wait (the user event is ignored by the source, which
        // then returns to the loop that looks at the stop flag)
        if let Some(w) = &self.waker {
            let _ = w.push_event(Event::User {
                timestamp: 0,
                window_id: 0,
                type_: sdl3::sys::events::SDL_EVENT_USER.into(),
                code: 0,
                data1: std::ptr::null_mut(),
                data2: std::ptr::null_mut(),
            });
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

/// Errors starting the reader.
#[derive(Debug, thiserror::Error)]
pub enum ReaderError {
    /// SDL could not be initialised.
    #[error("SDL init failed: {0}")]
    Init(String),
}

/// Start the reader with default options. Sets `JOYSTICK_HIDAPI=0` and
/// `JOYSTICK_ALLOW_BACKGROUND_EVENTS=1` as SDL hints in code before `SDL_Init`
/// (never through the environment), then initialises the gamepad subsystem only.
///
/// Events: PadAdded/PadRemoved, D-pad and left stick (through [`crate::deadzone::StickNav`])
/// as NavPress/NavRelease, South = Accept, East = Back, shoulders = PageUp/PageDown,
/// West = Secondary, North = Search, Start and Select = taps on release, Guide = Guide, triggers =
/// TriggerLeft/Right, stick clicks = L3/R3, right stick = analog. The Steam virtual pad (28de:11ff) is filtered out and pads are
/// de-duplicated by VID/PID plus path.
pub fn spawn(tx: Sender<PadEvent>) -> Result<ReaderHandle, ReaderError> {
    spawn_with(ReaderConfig::default(), tx)
}

/// Like [`spawn`] with options. SDL is initialised on the new thread; an init failure is
/// returned here. The thread also ends when the receiver of `tx` is dropped.
pub fn spawn_with(cfg: ReaderConfig, tx: Sender<PadEvent>) -> Result<ReaderHandle, ReaderError> {
    let stop = Arc::new(AtomicBool::new(false));
    let (ready_tx, ready_rx) = mpsc::channel::<Result<sdl3::event::EventSender, String>>();
    let thread_stop = stop.clone();
    let idle_wakeups = Arc::new(AtomicU64::new(0));
    let thread_idle = idle_wakeups.clone();
    let enumerate_only = cfg.enumerate_only;
    let right_stick = cfg.right_stick.clone();
    let buttons = cfg.buttons;
    let join = std::thread::Builder::new()
        .name("lco-input".into())
        .spawn(move || match SdlSource::new(&cfg) {
            Ok(mut source) => {
                source.idle_counter = Some(thread_idle);
                let _ = ready_tx.send(source.waker());
                let mut tr = if enumerate_only {
                    Translator::enumerate_only()
                } else {
                    Translator::new()
                };
                if let Some(f) = right_stick {
                    tr = tr.with_right_stick(f);
                }
                if buttons {
                    tr = tr.with_buttons();
                }
                run(&mut source, &mut tr, &tx, &thread_stop);
            }
            Err(e) => {
                let _ = ready_tx.send(Err(e));
            }
        })
        .map_err(|e| ReaderError::Init(format!("cannot start thread: {e}")))?;
    match ready_rx.recv() {
        Ok(Ok(waker)) => Ok(ReaderHandle {
            stop,
            join: Some(join),
            waker: Some(waker),
            idle_wakeups,
        }),
        Ok(Err(e)) => {
            let _ = join.join();
            Err(ReaderError::Init(e))
        }
        Err(_) => Err(ReaderError::Init("reader thread died during start".into())),
    }
}

/// Pump `source` through `translator` into `tx` until `stop` is set or the receiver is gone.
pub fn run<S: PadSource>(
    source: &mut S,
    translator: &mut Translator,
    tx: &Sender<PadEvent>,
    stop: &AtomicBool,
) {
    while !stop.load(Ordering::SeqCst) {
        // a right stick value held back by the gap is flushed at the gap, not at the next event
        let wait = if translator.has_pending() {
            crate::translate::RIGHT_STICK_GAP
        } else {
            IDLE_WAIT
        };
        let raw = source.next_event(wait);
        let mut evs = match raw {
            Some(raw) => translator.feed(raw),
            None => Vec::new(),
        };
        evs.extend(translator.flush());
        for ev in evs {
            if tx.send(ev).is_err() {
                return;
            }
        }
    }
}

/// Pump until the source reports nothing for one poll (for tests with a finite fake source).
pub fn drain<S: PadSource>(source: &mut S, translator: &mut Translator) -> Vec<PadEvent> {
    let mut out = Vec::new();
    while let Some(raw) = source.next_event(Duration::ZERO) {
        out.extend(translator.feed(raw));
    }
    out
}

/// Pure helper: should this device be ignored? (`28de:11ff`, Steam's virtual pad.)
pub fn is_filtered(vid: u16, pid: u16) -> bool {
    vid == 0x28de && pid == 0x11ff
}

/// Pure helper: glyph family from the SDL gamepad type name (`Debug` name of
/// `GamepadType`, case-insensitive) or, for `Standard` / unknown types, the USB vendor.
pub fn family_for(vid: u16, type_name: &str) -> crate::GlyphFamily {
    use crate::GlyphFamily::*;
    let t = type_name.to_ascii_lowercase();
    if t.starts_with("ps") || t.contains("playstation") {
        PlayStation
    } else if t.contains("nintendo") || t.contains("joycon") || t.contains("gamecube") {
        Nintendo
    } else if t.starts_with("xbox") {
        Xbox
    } else {
        match vid {
            0x054c => PlayStation,
            0x057e => Nintendo,
            _ => Xbox,
        }
    }
}

// ---------------------------------------------------------------------------------------
// SDL implementation

/// SDL3-backed [`PadSource`]. Must be created and used on one thread.
///
/// Pads are reported under a logical id: the SDL instance id they were first announced with. When
/// the gamepad subsystem is restarted to pick up a node SDL missed (see [`crate::rescan`]), pads
/// that were already there get new SDL ids but keep their logical id, so nothing above this
/// sees them leave and come back.
pub struct SdlSource {
    sdl: sdl3::Sdl,
    /// `None` only between a restart that failed and the next try.
    subsystem: Option<sdl3::GamepadSubsystem>,
    pump: sdl3::EventPump,
    /// Open pads by logical id.
    open: HashMap<u32, Gamepad>,
    /// Announced pads by logical id (what a restart has to carry over).
    known: HashMap<u32, Known>,
    /// SDL instance id -> logical id, for pads carried over a restart.
    alias: HashMap<u32, u32>,
    queue: VecDeque<RawEvent>,
    enumerate_only: bool,
    mapping_file: Option<PathBuf>,
    /// Counts timeouts with nothing to report ([`ReaderHandle::idle_wakeups`]).
    idle_counter: Option<Arc<AtomicU64>>,
    /// Sets the poll step from what the pads are doing.
    governor: PollGovernor,
    /// When to look for pad nodes SDL missed.
    clock: rescan::Clock,
    /// Restarts done per missed node ([`rescan::Node::key`]).
    tries: HashMap<(u64, u64), u8>,
}

/// What identifies an announced pad across a restart of SDL's pad detection.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Known {
    path: Option<String>,
    vid: u16,
    pid: u16,
}

impl SdlSource {
    /// A sender other threads use to wake this source out of a long wait.
    pub fn waker(&self) -> Result<sdl3::event::EventSender, String> {
        Ok(self.sdl.event().map_err(|e| e.to_string())?.event_sender())
    }

    /// Set the hints, initialise SDL (gamepad subsystem only) and enumerate attached pads.
    pub fn new(cfg: &ReaderConfig) -> Result<SdlSource, String> {
        // Hints in code, before init, so they never reach games through the environment.
        sdl3::hint::set("SDL_JOYSTICK_HIDAPI", "0");
        sdl3::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
        sdl3::hint::set("SDL_NO_SIGNAL_HANDLERS", "1");
        let sdl = sdl3::init().map_err(|e| e.to_string())?;
        let openable = rescan::openable_joysticks(std::path::Path::new(rescan::INPUT_DIR));
        let subsystem = sdl.gamepad().map_err(|e| e.to_string())?;
        let pump = sdl.event_pump().map_err(|e| e.to_string())?;
        load_mappings(&subsystem, cfg.mapping_file.as_deref());
        let now = std::time::Instant::now();
        let mut src = SdlSource {
            sdl,
            subsystem: Some(subsystem),
            pump,
            open: HashMap::new(),
            known: HashMap::new(),
            alias: HashMap::new(),
            queue: VecDeque::new(),
            enumerate_only: cfg.enumerate_only,
            mapping_file: cfg.mapping_file.clone(),
            idle_counter: None,
            // a start counts as activity: the first seconds poll fast, as before
            governor: {
                let mut g = PollGovernor::new();
                g.last_event = Some(now);
                g
            },
            clock: rescan::Clock::new(now),
            tries: HashMap::new(),
        };
        let ids = src
            .subsystem
            .as_ref()
            .and_then(|s| s.gamepads().ok())
            .unwrap_or_default();
        for id in ids {
            src.on_added(id);
        }
        src.mark_rejected(openable);
        Ok(src)
    }

    /// The logical id of an SDL instance id.
    fn logical(&self, sid: u32) -> u32 {
        self.alias.get(&sid).copied().unwrap_or(sid)
    }

    fn on_added(&mut self, jid: JoystickId) {
        let id = self.logical(jid.into());
        if self.known.contains_key(&id)
            || self.open.contains_key(&id)
            || self
                .queue
                .iter()
                .any(|e| matches!(e, RawEvent::Added { id: i, .. } if *i == id))
        {
            return;
        }
        let Some(sub) = self.subsystem.as_ref() else {
            return;
        };
        let vid = sub.vendor_for_id(jid).unwrap_or(0);
        let pid = sub.product_for_id(jid).unwrap_or(0);
        if is_filtered(vid, pid) {
            tracing::debug!("ignoring Steam virtual pad");
            return;
        }
        let name = sub.name_for_id(jid).unwrap_or_default();
        let path = sub.path_for_id(jid).ok();
        let type_name = format!("{:?}", sub.real_type_for_id(jid));
        if !self.enumerate_only {
            match sub.open(jid) {
                Ok(g) => {
                    self.open.insert(id, g);
                }
                Err(e) => {
                    tracing::warn!(error = %e, "cannot open pad {name}");
                    return;
                }
            }
        }
        tracing::info!(%name, vid = format_args!("{vid:04x}"), pid = format_args!("{pid:04x}"), %type_name, "pad added");
        self.known.insert(
            id,
            Known {
                path: path.clone(),
                vid,
                pid,
            },
        );
        self.queue.push_back(RawEvent::Added {
            id,
            name,
            vid,
            pid,
            path,
            type_name,
        });
    }

    fn convert(&mut self, ev: Event) {
        match ev {
            Event::GamepadAdded { which, .. } => self.on_added(which),
            Event::GamepadRemoved { which, .. } => {
                let sid: u32 = which.into();
                let id = self.logical(sid);
                self.alias.remove(&sid);
                self.open.remove(&id);
                if let Some(k) = self.known.remove(&id) {
                    tracing::info!(
                        vid = format_args!("{:04x}", k.vid),
                        pid = format_args!("{:04x}", k.pid),
                        "pad removed"
                    );
                    self.queue.push_back(RawEvent::Removed { id });
                }
            }
            _ if self.enumerate_only => {}
            Event::GamepadButtonDown { which, button, .. } => {
                let which = self.logical(which.into());
                if let Some(button) = map_button(button) {
                    self.queue.push_back(RawEvent::Button {
                        id: which,
                        button,
                        down: true,
                    });
                }
            }
            Event::GamepadButtonUp { which, button, .. } => {
                let which = self.logical(which.into());
                if let Some(button) = map_button(button) {
                    self.queue.push_back(RawEvent::Button {
                        id: which,
                        button,
                        down: false,
                    });
                }
            }
            Event::GamepadAxisMotion {
                which, axis, value, ..
            } => {
                let which = self.logical(which.into());
                let axis = match axis {
                    Axis::LeftX => Ax::LeftX,
                    Axis::LeftY => Ax::LeftY,
                    Axis::RightX => Ax::RightX,
                    Axis::RightY => Ax::RightY,
                    Axis::TriggerLeft => Ax::LeftTrigger,
                    Axis::TriggerRight => Ax::RightTrigger,
                };
                let value = (value as f32 / 32767.0).clamp(-1.0, 1.0);
                self.queue.push_back(RawEvent::Axis {
                    id: which,
                    axis,
                    value,
                });
            }
            _ => {}
        }
    }
}

impl SdlSource {
    /// Look for pad nodes SDL missed when it is time to (see [`crate::rescan`]); restart SDL's
    /// pad detection when one opens fine now. Cheap when nothing is due: one clock compare, and
    /// one `stat` of `/dev/input` a second.
    fn look_for_missed(&mut self, now: std::time::Instant) {
        if self.clock.stat_due(now) {
            self.clock.saw_mtime(
                now,
                rescan::dir_mtime(std::path::Path::new(rescan::INPUT_DIR)),
            );
        }
        if !self.clock.check_due(now) {
            return;
        }
        // a restart in the middle of a press could lose its release: wait for the hands to rest
        if self.governor.holding() {
            return;
        }
        if self.subsystem.is_none() {
            tracing::info!("trying the gamepad subsystem again");
            self.restart();
            if self.subsystem.is_some() {
                self.clock.checked(now, true);
            } else {
                self.clock.retry_later(now);
            }
            return;
        }
        let listed = self.sdl_paths();
        let nodes = rescan::event_nodes(std::path::Path::new(rescan::INPUT_DIR));
        self.tries
            .retain(|k, _| nodes.iter().any(|n| n.key() == *k));
        let states: Vec<(rescan::Node, rescan::NodeState)> = nodes
            .into_iter()
            .filter(|n| !listed.contains(n.path.to_string_lossy().as_ref()))
            .map(|n| {
                let st = rescan::node_state(&n);
                (n, st)
            })
            .collect();
        let d = rescan::decide(&states, &self.tries);
        for n in &d.gave_up {
            tracing::warn!(node = %n.path.display(), "SDL still leaves this pad node out after restarts; giving up on it");
            self.tries.insert(n.key(), rescan::MAX_RESCANS_PER_NODE + 1);
        }
        if !d.rescan.is_empty() {
            for n in &d.rescan {
                *self.tries.entry(n.key()).or_default() += 1;
            }
            let paths: Vec<String> = d
                .rescan
                .iter()
                .map(|n| n.path.display().to_string())
                .collect();
            tracing::info!(nodes = ?paths, "SDL missed a pad node, re-initialising the gamepad subsystem");
            self.restart();
        }
        if self.subsystem.is_some() {
            self.clock.checked(now, d.settled);
        } else {
            self.clock.retry_later(now);
        }
    }

    /// The device paths of every joystick SDL lists now.
    fn sdl_paths(&self) -> HashSet<String> {
        use sdl3::sys::joystick::{SDL_GetJoystickPathForID, SDL_GetJoysticks};
        let mut out = HashSet::new();
        if self.subsystem.is_none() {
            return out;
        }
        // SAFETY: the joystick subsystem is initialised (held by `self.subsystem`) and this runs
        // on the thread that owns it. SDL returns an array of `count` ids that we free with
        // SDL_free; the path strings belong to SDL and are copied before the next call.
        unsafe {
            let mut count: std::ffi::c_int = 0;
            let ids = SDL_GetJoysticks(&mut count);
            if ids.is_null() {
                return out;
            }
            for i in 0..usize::try_from(count).unwrap_or(0) {
                let p = SDL_GetJoystickPathForID(*ids.add(i));
                if !p.is_null() {
                    out.insert(std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned());
                }
            }
            sdl3::sys::stdinc::SDL_free(ids.cast());
        }
        out
    }

    /// Quit and start SDL's gamepad subsystem again, so it enumerates every node anew. Pads that
    /// are found again (same path, vendor and product) keep their logical id and send nothing;
    /// new ones are announced; ones gone are reported removed. Called only with an empty queue.
    fn restart(&mut self) {
        let mut left: Vec<(u32, Known)> = self.known.drain().collect();
        // every Gamepad holds a subsystem handle: all must go for SDL_QuitSubSystem to run
        self.open.clear();
        self.alias.clear();
        self.subsystem = None;
        // SAFETY: SDL_WasInit only reads SDL's init counters.
        let joystick_up =
            unsafe { sdl3::sys::init::SDL_WasInit(sdl3::sys::init::SDL_INIT_JOYSTICK).0 != 0 };
        if joystick_up {
            tracing::warn!("the joystick subsystem is still up; the restart may not see new nodes");
        }
        // pad events of the old instance ids (SDL may send removals while it quits)
        // SAFETY: plain call on the thread that owns SDL's event queue.
        unsafe {
            sdl3::sys::events::SDL_FlushEvents(
                sdl3::sys::events::SDL_EVENT_JOYSTICK_AXIS_MOTION.into(),
                u32::from(sdl3::sys::events::SDL_EVENT_FINGER_DOWN) - 1,
            );
        }
        let openable = rescan::openable_joysticks(std::path::Path::new(rescan::INPUT_DIR));
        let sub = match self.sdl.gamepad() {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!(error = %e, "cannot start the gamepad subsystem again; will retry");
                for (id, _) in left {
                    self.queue.push_back(RawEvent::Removed { id });
                }
                return;
            }
        };
        load_mappings(&sub, self.mapping_file.as_deref());
        let ids = sub.gamepads().unwrap_or_default();
        self.subsystem = Some(sub);
        let (mut kept, mut added) = (0, 0);
        // pads not found again are announced only after every removal is queued: consumers keep
        // no pad count, so an Added followed by a Removed would leave them thinking no pad is
        // there (the GameSir case: same node, new product id)
        let mut fresh = Vec::new();
        for jid in ids {
            let Some(sub) = self.subsystem.as_ref() else {
                break;
            };
            let k = Known {
                path: sub.path_for_id(jid).ok(),
                vid: sub.vendor_for_id(jid).unwrap_or(0),
                pid: sub.product_for_id(jid).unwrap_or(0),
            };
            let Some(pos) = left.iter().position(|(_, o)| o.path.is_some() && *o == k) else {
                fresh.push(jid);
                continue;
            };
            let (old, _) = left.swap_remove(pos);
            if !self.enumerate_only {
                match sub.open(jid) {
                    Ok(g) => {
                        self.open.insert(old, g);
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "cannot open a pad again after the restart");
                        self.queue.push_back(RawEvent::Removed { id: old });
                        continue;
                    }
                }
            }
            self.alias.insert(jid.into(), old);
            self.known.insert(old, k);
            kept += 1;
        }
        let removed = left.len();
        for (id, k) in left {
            tracing::info!(
                vid = format_args!("{:04x}", k.vid),
                pid = format_args!("{:04x}", k.pid),
                "pad removed"
            );
            self.queue.push_back(RawEvent::Removed { id });
        }
        for jid in fresh {
            let before = self.queue.len();
            self.on_added(jid);
            added += usize::from(self.queue.len() > before);
        }
        tracing::info!(kept, added, removed, "gamepad subsystem re-initialised");
        self.mark_rejected(openable);
    }

    /// Mark the nodes that opened fine just before SDL enumerated (`openable`) and that SDL still
    /// does not list: SDL turns them down on its own (a wireless keyboard's "System Control" node
    /// that udev tags as a joystick, a motion sensor), so they must never cause a restart.
    fn mark_rejected(&mut self, openable: Vec<rescan::Node>) {
        let listed = self.sdl_paths();
        let rejected = rescan::MAX_RESCANS_PER_NODE + 1;
        for n in openable {
            if !listed.contains(n.path.to_string_lossy().as_ref())
                && self.tries.insert(n.key(), rejected) != Some(rejected)
            {
                tracing::debug!(node = %n.path.display(), "SDL does not take this joystick node");
            }
        }
    }
}

/// Load the SDL mapping file, if any (again after a restart: SDL drops mappings when it quits).
fn load_mappings(subsystem: &sdl3::GamepadSubsystem, file: Option<&std::path::Path>) {
    let Some(path) = file else { return };
    match subsystem.load_mappings(path) {
        Ok(n) => tracing::info!(count = n, file = %path.display(), "loaded SDL mappings"),
        Err(e) => {
            tracing::warn!(file = %path.display(), error = %e, "cannot load SDL mapping file")
        }
    }
}

impl std::fmt::Debug for SdlSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SdlSource")
            .field("open", &self.open.len())
            .field("enumerate_only", &self.enumerate_only)
            .finish()
    }
}

impl PadSource for SdlSource {
    fn next_event(&mut self, timeout: Duration) -> Option<RawEvent> {
        let _ = &self.sdl; // keeps SDL alive for the lifetime of the source
        let start = std::time::Instant::now();
        loop {
            if let Some(e) = self.queue.pop_front() {
                return Some(e);
            }
            if let Some(ev) = self.pump.poll_event() {
                if ev.is_user_event() {
                    return None; // the stop wake-up: let the caller look at its flag
                }
                let before = self.queue.len();
                self.convert(ev);
                let now = std::time::Instant::now();
                for e in self.queue.iter().skip(before) {
                    self.governor.note(e, now);
                }
                continue;
            }
            self.look_for_missed(std::time::Instant::now());
            if !self.queue.is_empty() {
                continue;
            }
            let waited = start.elapsed();
            if waited >= timeout {
                if let Some(c) = &self.idle_counter {
                    c.fetch_add(1, Ordering::Relaxed);
                }
                return None;
            }
            let step = self.governor.step(std::time::Instant::now());
            std::thread::sleep(step.min(timeout - waited));
        }
    }
}

fn map_button(b: Button) -> Option<Btn> {
    Some(match b {
        Button::DPadUp => Btn::DPadUp,
        Button::DPadDown => Btn::DPadDown,
        Button::DPadLeft => Btn::DPadLeft,
        Button::DPadRight => Btn::DPadRight,
        Button::South => Btn::South,
        Button::East => Btn::East,
        Button::LeftShoulder => Btn::LeftShoulder,
        Button::RightShoulder => Btn::RightShoulder,
        Button::West => Btn::West,
        Button::North => Btn::North,
        Button::Start => Btn::Start,
        Button::Guide => Btn::Guide,
        Button::Back => Btn::Select,
        Button::LeftStick => Btn::LeftStick,
        Button::RightStick => Btn::RightStick,
        _ => return None,
    })
}

#[cfg(test)]
#[path = "reader_tests.rs"]
mod tests;
