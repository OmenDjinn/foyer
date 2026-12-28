//! Reading the pads' virtual gamepads without taking them: a live view of buttons, sticks and
//! triggers per pad (the pad tester), and the idle clock that turns a Bluetooth pad off after a
//! while without input.
//!
//! The nodes come from [`crate::inputplumber::Pad::dev_nodes`] (the updated InputPlumber). They are
//! opened read-only and non-blocking and never grabbed, so a game and the guide see everything as
//! before. The decoding ([`Decoder`]) and the idle rules ([`IdleMonitor`]) are pure and tested with
//! synthetic events and an injected clock; only [`PadWatch`] touches `/dev/input`.

use crate::evdev_ioctl::{EVIOCGID, eviocgabs, eviocgbit, eviocgkey};
use crate::inputplumber::Pad;
use std::collections::{BTreeMap, HashSet};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::time::Duration;

/// Bit of button A in [`Sample::buttons`].
pub const BIT_A: u32 = 1 << 0;
/// Bit of button B.
pub const BIT_B: u32 = 1 << 1;
/// Bit of button X (the left face button).
pub const BIT_X: u32 = 1 << 2;
/// Bit of button Y (the top face button).
pub const BIT_Y: u32 = 1 << 3;
/// Bit of the left bumper.
pub const BIT_LB: u32 = 1 << 4;
/// Bit of the right bumper.
pub const BIT_RB: u32 = 1 << 5;
/// Bit of Start.
pub const BIT_START: u32 = 1 << 6;
/// Bit of Select (Back).
pub const BIT_SELECT: u32 = 1 << 7;
/// Bit of the d-pad up.
pub const BIT_UP: u32 = 1 << 8;
/// Bit of the d-pad down.
pub const BIT_DOWN: u32 = 1 << 9;
/// Bit of the d-pad left.
pub const BIT_LEFT: u32 = 1 << 10;
/// Bit of the d-pad right.
pub const BIT_RIGHT: u32 = 1 << 11;
/// Bit of the left stick click.
pub const BIT_L3: u32 = 1 << 12;
/// Bit of the right stick click.
pub const BIT_R3: u32 = 1 << 13;
/// Bit of the Guide button.
pub const BIT_GUIDE: u32 = 1 << 14;

/// The stick band and trigger level under which a pad counts as untouched.
pub const REST_BAND: f32 = 0.1;

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
const SYN_DROPPED: u16 = 3;
const BTN_SOUTH: u16 = 0x130;
const KEY_MAX: usize = 0x2ff;
const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;
const ABS_Z: u16 = 0x02;
const ABS_RX: u16 = 0x03;
const ABS_RY: u16 = 0x04;
const ABS_RZ: u16 = 0x05;
const ABS_GAS: u16 = 0x09;
const ABS_BRAKE: u16 = 0x0a;
const ABS_HAT0X: u16 = 0x10;
const ABS_HAT0Y: u16 = 0x11;
const SONY: u16 = 0x054c;

/// One look at a pad: what is held and where the sticks and triggers are.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sample {
    /// Held buttons, one bit each (`BIT_*`).
    pub buttons: u32,
    /// Left stick, -1 (left) to 1 (right).
    pub lx: f32,
    /// Left stick, -1 (up) to 1 (down), as evdev reports it.
    pub ly: f32,
    /// Right stick, -1 to 1.
    pub rx: f32,
    /// Right stick, -1 to 1.
    pub ry: f32,
    /// Left trigger, 0 (released) to 1.
    pub lt: f32,
    /// Right trigger, 0 (released) to 1.
    pub rt: f32,
}

impl Sample {
    /// The pad is being used: a button is down, a stick is out of the rest band or a trigger is
    /// pulled past it. A trigger held steady counts: it does not have to move.
    pub fn active(&self) -> bool {
        self.buttons != 0
            || [self.lx, self.ly, self.rx, self.ry]
                .iter()
                .any(|v| v.abs() > REST_BAND)
            || self.lt > REST_BAND
            || self.rt > REST_BAND
    }

    /// This sample is real input after `old`: it is active, a button changed, or the pad was active
    /// and let go (a release is input too). Noise that stays inside the rest band is not.
    pub fn is_input_after(&self, old: &Sample) -> bool {
        self.active() || self.buttons != old.buttons || old.active()
    }

    /// Whether the buttons in `mask` are all held.
    pub fn held(&self, mask: u32) -> bool {
        self.buttons & mask == mask
    }
}

/// The bit of a key code, by where the button sits on the pad (X left, Y top, as on an Xbox pad).
/// A Sony pad sends its top button as BTN_NORTH (0x133) and its left one as BTN_WEST (0x134);
/// xpad sends the left one as BTN_X (0x133) and the top one as BTN_Y (0x134): swapped for `sony`.
/// The triggers (0x138, 0x139) have no bit: they are read from their axes.
pub fn key_bit(code: u16, sony: bool) -> Option<u32> {
    Some(match code {
        0x130 => BIT_A,
        0x131 => BIT_B,
        0x133 if sony => BIT_Y,
        0x134 if sony => BIT_X,
        0x133 => BIT_X,
        0x134 => BIT_Y,
        0x136 => BIT_LB,
        0x137 => BIT_RB,
        0x13a => BIT_SELECT,
        0x13b => BIT_START,
        0x13c => BIT_GUIDE,
        0x13d => BIT_L3,
        0x13e => BIT_R3,
        0x220 => BIT_UP,
        0x221 => BIT_DOWN,
        0x222 => BIT_LEFT,
        0x223 => BIT_RIGHT,
        _ => return None,
    })
}

/// The span of an axis.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Range {
    /// Lowest value.
    pub min: i32,
    /// Highest value.
    pub max: i32,
}

impl Range {
    /// `v` as -1..1 around the middle.
    pub fn unit(self, v: i32) -> f32 {
        let span = (self.max - self.min).max(1) as f32;
        ((v - self.min) as f32 / span * 2.0 - 1.0).clamp(-1.0, 1.0)
    }

    /// `v` as 0..1 from the bottom (a trigger).
    pub fn frac(self, v: i32) -> f32 {
        let span = (self.max - self.min).max(1) as f32;
        ((v - self.min) as f32 / span).clamp(0.0, 1.0)
    }
}

/// Turns the events of one node into a [`Sample`]. Pure: feed it `(type, code, value)`.
#[derive(Debug, Clone)]
pub struct Decoder {
    sony: bool,
    ranges: [Range; 0x12],
    keys: HashSet<u16>,
    sample: Sample,
}

impl Decoder {
    /// A decoder for a node of a Sony-style pad (`sony`) with the axis spans `ranges` (code and
    /// range); an axis without a span is read as the usual -32768..32767 sticks and 0..255 triggers.
    pub fn new(sony: bool, ranges: &[(u16, Range)]) -> Decoder {
        let mut r = [Range::default(); 0x12];
        for a in [ABS_X, ABS_Y, ABS_RX, ABS_RY] {
            r[a as usize] = Range {
                min: -32768,
                max: 32767,
            };
        }
        for a in [ABS_Z, ABS_RZ, ABS_GAS, ABS_BRAKE] {
            r[a as usize] = Range { min: 0, max: 255 };
        }
        for (code, range) in ranges {
            if let Some(slot) = r.get_mut(*code as usize) {
                *slot = *range;
            }
        }
        Decoder {
            sony,
            ranges: r,
            keys: HashSet::new(),
            sample: Sample::default(),
        }
    }

    /// The sample now.
    pub fn sample(&self) -> Sample {
        self.sample
    }

    /// Replaces the held keys (after the kernel dropped events, and at the start).
    pub fn set_keys(&mut self, held: impl IntoIterator<Item = u16>) {
        self.keys = held.into_iter().collect();
        let (hat, rest): (u32, u32) = (
            BIT_UP | BIT_DOWN | BIT_LEFT | BIT_RIGHT,
            self.sample.buttons,
        );
        // the hat comes from axes, keys never clear it
        let mut b = rest & hat;
        for k in &self.keys {
            if let Some(bit) = key_bit(*k, self.sony) {
                b |= bit;
            }
        }
        self.sample.buttons = b;
    }

    fn set(&mut self, bit: u32, on: bool) {
        if on {
            self.sample.buttons |= bit;
        } else {
            self.sample.buttons &= !bit;
        }
    }

    /// One event. Returns true when the sample changed.
    pub fn feed(&mut self, ty: u16, code: u16, value: i32) -> bool {
        let before = self.sample;
        match ty {
            EV_KEY => {
                match code {
                    // triggers as buttons: the axes say the same thing, ignore
                    0x138 | 0x139 => {}
                    _ => {
                        if let Some(bit) = key_bit(code, self.sony) {
                            if value == 0 {
                                self.keys.remove(&code);
                            } else {
                                self.keys.insert(code);
                            }
                            self.set(bit, value != 0);
                        }
                    }
                }
            }
            EV_ABS => {
                let r = self.ranges.get(code as usize).copied().unwrap_or_default();
                match code {
                    ABS_X => self.sample.lx = r.unit(value),
                    ABS_Y => self.sample.ly = r.unit(value),
                    ABS_RX => self.sample.rx = r.unit(value),
                    ABS_RY => self.sample.ry = r.unit(value),
                    ABS_Z | ABS_BRAKE => self.sample.lt = r.frac(value),
                    ABS_RZ | ABS_GAS => self.sample.rt = r.frac(value),
                    ABS_HAT0X => {
                        self.set(BIT_LEFT, value < 0);
                        self.set(BIT_RIGHT, value > 0);
                    }
                    ABS_HAT0Y => {
                        self.set(BIT_UP, value < 0);
                        self.set(BIT_DOWN, value > 0);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        self.sample != before
    }
}

/// What the idle clock needs to know about the world, once per look.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct World {
    /// A game is running (the timeout is not applied at all: gyro-only aiming and steady input
    /// are not observable).
    pub game_running: bool,
    /// The guide or the overlay is open (the player is at the pad).
    pub guide_open: bool,
}

/// Decides when a pad has been idle long enough. Pure: the caller passes the time as a [`Duration`]
/// since any fixed start (tests pass numbers, the host `Instant::elapsed`).
#[derive(Debug, Clone)]
pub struct IdleMonitor {
    timeout: Option<Duration>,
    last: BTreeMap<String, (Sample, Duration)>,
}

impl IdleMonitor {
    /// A monitor with the timeout (`None` or zero: never idle).
    pub fn new(timeout: Option<Duration>) -> IdleMonitor {
        IdleMonitor {
            timeout: timeout.filter(|t| !t.is_zero()),
            last: BTreeMap::new(),
        }
    }

    /// Changes the timeout (`None` or zero: never).
    pub fn set_timeout(&mut self, timeout: Option<Duration>) {
        self.timeout = timeout.filter(|t| !t.is_zero());
    }

    /// The pad `key` looked like `s` at `now`. A pad is active while [`Sample::active`] holds and
    /// when a button changes (jitter inside the rest band is not input); the first look counts as active (a pad that just appeared gets a full
    /// timeout).
    pub fn observe(&mut self, key: &str, s: Sample, now: Duration) {
        match self.last.get_mut(key) {
            Some((old, at)) => {
                if s.is_input_after(old) {
                    *at = now;
                }
                *old = s;
            }
            None => {
                self.last.insert(key.to_owned(), (s, now));
            }
        }
    }

    /// Something happened to the pad that is not in its sample (rumble sent to it, the guide
    /// opened from it): it is active now.
    pub fn touch(&mut self, key: &str, now: Duration) {
        match self.last.get_mut(key) {
            Some((_, at)) => *at = now,
            None => {
                self.last.insert(key.to_owned(), (Sample::default(), now));
            }
        }
    }

    /// Forgets the pads not in `keep` (they left).
    pub fn retain(&mut self, keep: &[&str]) {
        self.last.retain(|k, _| keep.contains(&k.as_str()));
    }

    /// The pads (keys) idle for the timeout. While a game runs or the guide is open nothing is
    /// idle and every clock restarts, so the full timeout runs after that.
    pub fn idle(&mut self, now: Duration, world: World) -> Vec<String> {
        if world.game_running || world.guide_open {
            for (_, at) in self.last.values_mut() {
                *at = now;
            }
            return Vec::new();
        }
        let Some(t) = self.timeout else {
            return Vec::new();
        };
        self.last
            .iter()
            .filter(|(_, (_, at))| now.saturating_sub(*at) >= t)
            .map(|(k, _)| k.clone())
            .collect()
    }
}

/// What one pad did in a [`PadWatch::poll`].
#[derive(Debug, Clone, PartialEq)]
pub struct Update {
    /// The pad's key.
    pub key: String,
    /// The pad's path.
    pub path: String,
    /// The pad now.
    pub sample: Sample,
    /// It changed since the last poll.
    pub changed: bool,
}

struct Node {
    fd: OwnedFd,
    dec: Decoder,
    node: String,
}

fn bit(bits: &[u8], code: u16) -> bool {
    bits.get(code as usize / 8)
        .is_some_and(|b| b & (1 << (code % 8)) != 0)
}

impl Node {
    fn open(path: &str) -> Option<Node> {
        let c = std::ffi::CString::new(path).ok()?;
        // SAFETY: a valid C path; the fd is owned from here on
        let raw = unsafe {
            libc::open(
                c.as_ptr(),
                libc::O_RDONLY | libc::O_NONBLOCK | libc::O_CLOEXEC,
            )
        };
        if raw < 0 {
            return None;
        }
        // SAFETY: raw is a fresh fd we own
        let fd = unsafe { OwnedFd::from_raw_fd(raw) };
        let mut bits = [0u8; KEY_MAX / 8 + 1];
        // SAFETY: the buffer is as long as the length in the request
        let n = unsafe {
            libc::ioctl(
                raw,
                eviocgbit(EV_KEY as u64, bits.len() as u64) as _,
                bits.as_mut_ptr(),
            )
        };
        if n < 0 || !bit(&bits, BTN_SOUTH) {
            return None;
        }
        let mut id = [0u16; 4];
        // SAFETY: struct input_id is four u16
        let sony =
            unsafe { libc::ioctl(raw, EVIOCGID as _, id.as_mut_ptr()) } >= 0 && id[1] == SONY;
        let mut ranges = Vec::new();
        for a in [
            ABS_X, ABS_Y, ABS_Z, ABS_RX, ABS_RY, ABS_RZ, ABS_GAS, ABS_BRAKE,
        ] {
            let mut info = [0i32; 6];
            // SAFETY: struct input_absinfo is six i32
            if unsafe { libc::ioctl(raw, eviocgabs(a as u64) as _, info.as_mut_ptr()) } >= 0
                && info[2] > info[1]
            {
                ranges.push((
                    a,
                    Range {
                        min: info[1],
                        max: info[2],
                    },
                ));
            }
        }
        let mut n = Node {
            fd,
            dec: Decoder::new(sony, &ranges),
            node: path.to_owned(),
        };
        n.sync_keys();
        Some(n)
    }

    fn sync_keys(&mut self) {
        let mut bits = [0u8; KEY_MAX / 8 + 1];
        // SAFETY: the buffer is as long as the length in the request
        if unsafe {
            libc::ioctl(
                self.fd.as_raw_fd(),
                eviocgkey(bits.len() as u64) as _,
                bits.as_mut_ptr(),
            )
        } >= 0
        {
            self.dec
                .set_keys((0..=KEY_MAX as u16).filter(|c| bit(&bits, *c)));
        }
    }
}

/// Reads every event waiting on a non-blocking `fd` into `dec`. Returns (changed, gone): the
/// device went away (ENODEV) when `gone`. `dropped` is called on SYN_DROPPED.
fn drain_fd(fd: RawFd, dec: &mut Decoder, mut dropped: impl FnMut()) -> (bool, bool) {
    let mut changed = false;
    let mut buf = [0u8; 24 * 64];
    loop {
        // SAFETY: reading into our own buffer
        let n = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
        if n < 0 {
            let gone = std::io::Error::last_os_error().raw_os_error() == Some(libc::ENODEV);
            return (changed, gone);
        }
        if n == 0 {
            return (changed, false);
        }
        for ev in buf[..n as usize].as_chunks::<24>().0 {
            let ty = u16::from_ne_bytes([ev[16], ev[17]]);
            let code = u16::from_ne_bytes([ev[18], ev[19]]);
            let value = i32::from_ne_bytes([ev[20], ev[21], ev[22], ev[23]]);
            if ty == EV_SYN && code == SYN_DROPPED {
                dropped();
            } else {
                changed |= dec.feed(ty, code, value);
            }
        }
    }
}

/// The open virtual gamepads of the pads, read-only.
#[derive(Default)]
pub struct PadWatch {
    nodes: BTreeMap<String, Vec<Node>>,
    meta: BTreeMap<String, (String, String)>,
    last: Option<String>,
    /// The last sample of each pad, to tell input from jitter.
    seen: BTreeMap<String, Sample>,
}

impl PadWatch {
    /// A watch with nothing open.
    pub fn new() -> PadWatch {
        PadWatch::default()
    }

    /// Opens the nodes of new pads and drops the ones of pads that left. Nodes that cannot be
    /// opened (no permission, not a gamepad) are skipped. Cheap to call on every state change.
    pub fn sync(&mut self, pads: &[Pad]) {
        let keys: Vec<&str> = pads.iter().map(|p| p.key.as_str()).collect();
        self.nodes.retain(|k, _| keys.contains(&k.as_str()));
        self.meta.retain(|k, _| keys.contains(&k.as_str()));
        self.seen.retain(|k, _| keys.contains(&k.as_str()));
        for p in pads {
            let want: Vec<&String> = p.dev_nodes.iter().collect();
            let have: Vec<&str> = self
                .nodes
                .get(&p.key)
                .map(|v| v.iter().map(|n| n.node.as_str()).collect())
                .unwrap_or_default();
            if want.iter().map(|s| s.as_str()).eq(have.iter().copied()) {
                continue;
            }
            let opened: Vec<Node> = want.iter().filter_map(|n| Node::open(n)).collect();
            if opened.is_empty() {
                self.nodes.remove(&p.key);
            } else {
                self.nodes.insert(p.key.clone(), opened);
            }
            self.meta
                .insert(p.key.clone(), (p.path.clone(), p.display_name()));
        }
    }

    /// Whether the pad `key` has a node open (nodes that could not be opened, or that died, count
    /// as not open).
    pub fn has_open(&self, key: &str) -> bool {
        self.nodes.contains_key(key)
    }

    /// Whether any pad has a node open.
    pub fn is_open(&self) -> bool {
        !self.nodes.is_empty()
    }

    /// Reads what is waiting on every node. One [`Update`] per pad, changed or not, so the idle
    /// clock sees steady pads too.
    pub fn poll(&mut self) -> Vec<Update> {
        let mut out = Vec::new();
        let mut gone: Vec<String> = Vec::new();
        for (key, nodes) in &mut self.nodes {
            let mut changed = false;
            let mut buttons = 0u32;
            let mut merged = Sample::default();
            for n in nodes.iter_mut() {
                let mut resync = false;
                let (c, g) = drain_fd(n.fd.as_raw_fd(), &mut n.dec, || resync = true);
                if resync {
                    n.sync_keys();
                    changed = true;
                }
                changed |= c;
                if g {
                    gone.push(key.clone());
                }
                let s = n.dec.sample();
                buttons |= s.buttons;
                merged.lx = pick(merged.lx, s.lx);
                merged.ly = pick(merged.ly, s.ly);
                merged.rx = pick(merged.rx, s.rx);
                merged.ry = pick(merged.ry, s.ry);
                merged.lt = merged.lt.max(s.lt);
                merged.rt = merged.rt.max(s.rt);
            }
            merged.buttons = buttons;
            let path = self.meta.get(key).map(|m| m.0.clone()).unwrap_or_default();
            let old = self.seen.insert(key.clone(), merged).unwrap_or_default();
            if changed && merged.is_input_after(&old) {
                self.last = Some(key.clone());
            }
            out.push(Update {
                key: key.clone(),
                path,
                sample: merged,
                changed,
            });
        }
        for k in gone {
            self.nodes.remove(&k);
        }
        out
    }

    /// The key of the pad that last had a change (the one the player is using).
    pub fn last_input(&self) -> Option<&str> {
        self.last.as_deref()
    }
}

/// Of two axis values, the one further from rest.
fn pick(a: f32, b: f32) -> f32 {
    if b.abs() > a.abs() { b } else { a }
}

#[cfg(test)]
#[path = "pad_watch_tests.rs"]
mod tests;
