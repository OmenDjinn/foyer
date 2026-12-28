//! The pads, read straight from evdev while the overlay is open.
//!
//! Every readable joystick node is opened and grabbed (`EVIOCGRAB`) so the game does not see the
//! presses meant for the menu. A device is grabbed only while none of its buttons is held, and the
//! overlay leaves only once nothing is held, so the game never misses a release (a stuck button).
//! Readers of hidraw (Steam Input) are not stopped by the grab.

use lco_core::pad_combo::{HOLD, PadButton};
use lco_desktop::evdev_ioctl::{EVIOCGID, EVIOCGRAB, eviocgabs, eviocgbit, eviocgkey, eviocgname};
use std::collections::HashSet;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::time::Instant;

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
const SYN_DROPPED: u16 = 3;
const BTN_SOUTH: u16 = 0x130;
const KEY_MAX: usize = 0x2ff;
const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;
const ABS_Z: u16 = 0x02;
/// the right stick (1.39: it steps in a small menu of the guide)
const ABS_RX: u16 = 0x03;
const ABS_RY: u16 = 0x04;
const ABS_RZ: u16 = 0x05;
const ABS_GAS: u16 = 0x09;
const ABS_BRAKE: u16 = 0x0a;
const ABS_HAT0X: u16 = 0x10;
const ABS_HAT0Y: u16 = 0x11;

const SONY: u16 = 0x054c;

/// What a press means to the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
    /// LB, fresh press, not part of the combo.
    Lb,
    /// RB, fresh press, not part of the combo.
    Rb,
    /// X (the left face button: □ on a PlayStation pad), fresh press, not part of the combo.
    X,
    /// Y (the top face button: △), fresh press, not part of the combo.
    Y,
    /// LT, fresh press (its button or past half of its travel), not part of the combo.
    Lt,
    /// RT, fresh press (its button or past half of its travel), not part of the combo.
    Rt,
    /// The left stick pressed in (L3), fresh press, not part of the combo.
    Ls,
    /// The right stick pressed in (R3), fresh press, not part of the combo.
    Rs,
    /// Start (Options on a PlayStation pad), fresh press, not part of the combo.
    Start,
    /// Select (View on an Xbox pad, Create or Share on a PlayStation one), fresh press, not part of the combo.
    Select,
    /// The overlay combo pressed and released before [`HOLD`].
    ComboTap,
    /// The overlay combo held for [`HOLD`].
    ComboHold,
}

#[derive(Clone, Copy, Default)]
struct Range {
    min: i32,
    max: i32,
}

impl Range {
    /// Where `v` lies, -1.0 to 1.0 around the middle.
    fn unit(self, v: i32) -> f32 {
        let span = (self.max - self.min).max(1) as f32;
        (v - self.min) as f32 / span * 2.0 - 1.0
    }
}

struct Dev {
    fd: OwnedFd,
    /// The evdev node this was opened from (matched with `Pad::dev_nodes`).
    path: String,
    name: String,
    grabbed: bool,
    /// A Sony pad (hid-playstation, or InputPlumber's DualSense): its face buttons sit by
    /// position (BTN_NORTH is △ on top, BTN_WEST □ on the left), xpad's do not.
    sony: bool,
    keys: HashSet<u16>,
    /// buttons held through axes (triggers past half, the hat)
    axes: HashSet<PadButton>,
    stick_y: i8,
    stick_x: i8,
    right_y: i8,
    right_x: i8,
    ranges: [Range; 0x12],
    layout: Layout,
}

/// Where a pad has its right stick and its triggers. The kernel's own drivers, and its rules for a gamepad, have the stick on RX and RY and
/// the triggers on Z and RZ; a pad without a driver of its own has them where its maker put them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Layout {
    #[default]
    Driver,
    /// The right stick on Z and RZ, the triggers on BRAKE and GAS or only as buttons: an Xbox pad over Bluetooth, most others there.
    Plain,
    /// The right stick on Z and RZ, the triggers on RX and RY: a pad built like a PlayStation one, without that one's driver.
    Crossed,
}

impl Layout {
    /// By the axes a pad has and where they stand as it is opened, -1 to 1 ([`Range::unit`]); `at` is None for one it has not.
    fn of(at: impl Fn(u16) -> Option<f32>) -> Layout {
        let mid = |a| at(a).is_some_and(|u| u.abs() < 0.2);
        let has = |a| at(a).is_some();
        if has(ABS_GAS) || has(ABS_BRAKE) || !has(ABS_RX) || !has(ABS_RY) {
            Layout::Plain
        } else if mid(ABS_Z) && mid(ABS_RZ) && !(mid(ABS_RX) && mid(ABS_RY)) {
            // a stick rests in the middle of its way, a trigger at the end of it
            Layout::Crossed
        } else {
            Layout::Driver
        }
    }

    /// The axis a driver of the kernel would send this one as.
    fn axis(self, code: u16) -> u16 {
        match (self, code) {
            (Layout::Plain | Layout::Crossed, ABS_Z) => ABS_RX,
            (Layout::Plain | Layout::Crossed, ABS_RZ) => ABS_RY,
            (Layout::Crossed, ABS_RX) => ABS_Z,
            (Layout::Crossed, ABS_RY) => ABS_RZ,
            _ => code,
        }
    }
}

impl Dev {
    fn open(path: &std::path::Path) -> Option<Dev> {
        let c = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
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
        let mut name = [0u8; 128];
        // SAFETY: as above
        unsafe { libc::ioctl(raw, eviocgname(name.len() as u64) as _, name.as_mut_ptr()) };
        let name =
            String::from_utf8_lossy(name.split(|b| *b == 0).next().unwrap_or(&[])).into_owned();
        let mut id = [0u16; 4];
        // SAFETY: struct input_id is four u16
        let sony =
            unsafe { libc::ioctl(raw, EVIOCGID as _, id.as_mut_ptr()) } >= 0 && id[1] == SONY;
        let mut d = Dev {
            fd,
            path: path.to_string_lossy().into_owned(),
            name,
            grabbed: false,
            sony,
            keys: HashSet::new(),
            axes: HashSet::new(),
            stick_y: 0,
            stick_x: 0,
            right_y: 0,
            right_x: 0,
            ranges: [Range::default(); 0x12],
            layout: Layout::default(),
        };
        let mut at = [None; 0x12];
        for a in [
            ABS_X, ABS_Y, ABS_Z, ABS_RX, ABS_RY, ABS_RZ, ABS_GAS, ABS_BRAKE, ABS_HAT0X, ABS_HAT0Y,
        ] {
            let mut info = [0i32; 6];
            // SAFETY: struct input_absinfo is six i32
            if unsafe { libc::ioctl(raw, eviocgabs(a as u64) as _, info.as_mut_ptr()) } >= 0 {
                let r = Range {
                    min: info[1],
                    max: info[2],
                };
                d.ranges[a as usize] = r;
                // (one the pad has not is all zeros)
                at[a as usize] = (r.max > r.min).then(|| r.unit(info[0]));
            }
        }
        (d.layout, d.axes) = opened(&at);
        d.sync_keys();
        Some(d)
    }

    /// Read the held keys again (start, and after the kernel dropped events).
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
            self.keys = (0..=KEY_MAX as u16).filter(|c| bit(&bits, *c)).collect();
        }
    }

    fn idle(&self) -> bool {
        self.keys.is_empty() && self.axes.is_empty() && self.stick_y == 0 && self.stick_x == 0
    }

    fn grab(&mut self, on: bool) {
        if self.grabbed == on {
            return;
        }
        // SAFETY: EVIOCGRAB takes an int by value
        let r = unsafe { libc::ioctl(self.fd.as_raw_fd(), EVIOCGRAB as _, on as libc::c_int) };
        if r >= 0 || !on {
            self.grabbed = on;
            tracing::info!(
                "overlay: {} {}",
                if on { "grabbed" } else { "released" },
                self.name
            );
        } else {
            tracing::warn!(
                "overlay: could not grab {}: {}",
                self.name,
                std::io::Error::last_os_error()
            );
        }
    }
}

/// A trigger is down past this point of its way, -1 to 1: a little over half. (In the middle itself a stick rests: one that was taken for a
/// trigger would never be let go.)
const DOWN: f32 = 0.1;

/// The trigger on the axis `code` ([`Layout::axis`]) when it is held down already as the pad is opened (somebody accelerates in a racing
/// game): it goes on being the game's until it is let go, and is no press here. `u` is how far it is, -1 to 1.
fn pulled(code: u16, u: f32) -> Option<PadButton> {
    match code {
        _ if u <= DOWN => None,
        ABS_Z | ABS_BRAKE => Some(PadButton::Lt),
        ABS_RZ | ABS_GAS => Some(PadButton::Rt),
        _ => None,
    }
}

/// What the axes of a pad say as it is opened: where it has its things, and which triggers are held. `at` is where each stands, -1 to 1, by its
/// code; None for one the pad has not.
fn opened(at: &[Option<f32>; 0x12]) -> (Layout, HashSet<PadButton>) {
    let layout = Layout::of(|a| at[a as usize]);
    let held = (0..)
        .zip(at)
        .filter_map(|(a, u)| pulled(layout.axis(a), (*u)?));
    (layout, held.collect())
}

/// Where a stick axis at `u` (-1..1) points: -1, 0 or 1, with a dead band between that keeps
/// `was` so a stick resting near the edge does not flicker.
fn stick(u: f32, was: i8) -> i8 {
    if u < -0.6 {
        -1
    } else if u > 0.6 {
        1
    } else if u.abs() < 0.3 {
        0
    } else {
        was
    }
}

/// What a stick axis that points to `s` ([`stick`]) says: `y` is its up and down axis.
fn stick_act(s: i8, y: bool) -> Option<Act> {
    match (s, y) {
        (-1, true) => Some(Act::Up),
        (1, true) => Some(Act::Down),
        (-1, false) => Some(Act::Left),
        (1, false) => Some(Act::Right),
        _ => None,
    }
}

/// The axis `was` moved to `u`: a press when it points somewhere new.
fn tilt(was: &mut i8, u: f32, y: bool) -> Option<Act> {
    let s = stick(u, *was);
    let new = s != *was;
    *was = s;
    stick_act(s, y).filter(|_| new)
}

fn bit(bits: &[u8], code: u16) -> bool {
    bits.get(code as usize / 8)
        .is_some_and(|b| b & (1 << (code % 8)) != 0)
}

/// The button of a key code, by where it sits on the pad (X left, Y top, as on an Xbox pad).
fn key_button(code: u16, sony: bool) -> Option<PadButton> {
    Some(match code {
        0x130 => PadButton::A,
        0x131 => PadButton::B,
        // BTN_X/BTN_NORTH and BTN_Y/BTN_WEST: xpad sends its left X as BTN_X and its top Y as
        // BTN_Y; a Sony pad sends △ (top) as BTN_NORTH and □ (left) as BTN_WEST
        0x133 if sony => PadButton::Y,
        0x134 if sony => PadButton::X,
        0x133 => PadButton::X,
        0x134 => PadButton::Y,
        0x136 => PadButton::Lb,
        0x137 => PadButton::Rb,
        0x138 => PadButton::Lt,
        0x139 => PadButton::Rt,
        0x13a => PadButton::Back,
        0x13b => PadButton::Start,
        0x13c => PadButton::Guide,
        0x13d => PadButton::Ls,
        0x13e => PadButton::Rs,
        0x220 => PadButton::Up,
        0x221 => PadButton::Down,
        0x222 => PadButton::Left,
        0x223 => PadButton::Right,
        _ => return None,
    })
}

/// What a fresh key press means to the menu: the face buttons, the shoulders, the triggers, L3,
/// Start, Select and the d-pad, not the combo's buttons.
pub(crate) fn key_act(code: u16, sony: bool, combo: &[PadButton]) -> Option<Act> {
    let b = key_button(code, sony)?;
    if combo.len() > 1 && combo.contains(&b) {
        return None;
    }
    match b {
        PadButton::A => Some(Act::Accept),
        PadButton::B => Some(Act::Back),
        PadButton::Lb => Some(Act::Lb),
        PadButton::Rb => Some(Act::Rb),
        PadButton::X => Some(Act::X),
        PadButton::Y => Some(Act::Y),
        PadButton::Lt => Some(Act::Lt),
        PadButton::Rt => Some(Act::Rt),
        PadButton::Ls => Some(Act::Ls),
        PadButton::Rs => Some(Act::Rs),
        PadButton::Start => Some(Act::Start),
        PadButton::Back => Some(Act::Select),
        PadButton::Up => Some(Act::Up),
        PadButton::Down => Some(Act::Down),
        PadButton::Left => Some(Act::Left),
        PadButton::Right => Some(Act::Right),
        _ => None,
    }
}

/// Every readable pad node in /dev/input.
fn scan() -> Vec<Dev> {
    let mut devs = Vec::new();
    if let Ok(rd) = std::fs::read_dir("/dev/input") {
        let mut paths: Vec<_> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("event"))
            })
            .collect();
        paths.sort();
        for p in paths {
            if let Some(d) = Dev::open(&p) {
                tracing::info!("overlay: pad {} ({})", d.name, p.display());
                devs.push(d);
            }
        }
    }
    devs
}

/// All pads, the held buttons and the combo's tap/hold.
pub struct Pads {
    devs: Vec<Dev>,
    combo: Vec<PadButton>,
    combo_since: Option<Instant>,
    combo_used: bool,
    /// a pad was dropped (it went away) since [`Pads::take_lost`]
    lost: bool,
    /// the last pad pressed was a Sony one (its glyphs are ✕ ○ □ △)
    last_sony: Option<bool>,
    /// the evdev node of the pad pressed last
    last_path: Option<String>,
    /// how many presses there were
    presses: u64,
    /// The chord partner buttons (empty: chords off). While Guide is held a partner is the console's
    /// chord (screenshot, volume, quit...) and not a press of the menu.
    chords: Vec<PadButton>,
    /// The right stick steps too ([`Pads::set_menu`]).
    menu: bool,
}

/// A press of `b` while Guide is held that is a chord of the console (`partners` are the buttons with an action).
fn chorded(partners: &[PadButton], guide: bool, b: PadButton) -> bool {
    guide && partners.contains(&b)
}

/// The buttons that do a chord, from the chord table.
pub fn chord_partners(table: &lco_core::guide_chord::ChordTable) -> Vec<PadButton> {
    use lco_core::guide_chord::{ChordAction, ChordButton as C};
    table
        .iter()
        .filter(|(_, a)| *a != ChordAction::None)
        .map(|(b, _)| match b {
            C::A => PadButton::A,
            C::B => PadButton::B,
            C::X => PadButton::X,
            C::Y => PadButton::Y,
            C::Lb => PadButton::Lb,
            C::Rb => PadButton::Rb,
            C::Up => PadButton::Up,
            C::Down => PadButton::Down,
            C::Left => PadButton::Left,
            C::Right => PadButton::Right,
            C::Start => PadButton::Start,
            C::Select => PadButton::Back,
        })
        .collect()
}

impl Pads {
    /// Open every pad that can be read. Empty when there is none.
    pub fn open(combo: Vec<PadButton>) -> Pads {
        let mut p = Pads::none(combo);
        p.reopen();
        p
    }

    /// No pad is open yet.
    pub fn none(combo: Vec<PadButton>) -> Pads {
        Pads {
            devs: Vec::new(),
            combo,
            combo_since: None,
            combo_used: false,
            lost: false,
            last_sony: None,
            last_path: None,
            presses: 0,
            chords: Vec::new(),
            menu: false,
        }
    }

    /// The chord partners ([`chord_partners`]); empty turns the chords off.
    pub fn set_chords(&mut self, partners: Vec<PadButton>) {
        self.chords = partners;
    }

    /// Scan /dev/input again (after [`Pads::close`]). The combo held now is not a tap.
    pub fn reopen(&mut self) {
        self.devs = scan();
        self.lost = false;
        self.combo_since = None;
        self.combo_used = false;
        // still held from the press that opened us: its release is not a tap
        if self.combo_held() {
            self.combo_since = Some(Instant::now());
            self.combo_used = true;
        }
        self.grab_idle();
    }

    /// Release the grabs and drop every fd: InputPlumber is about to destroy and recreate the
    /// virtual pads, and a grab on a raw pad would stop it from grabbing that pad.
    pub fn close(&mut self) {
        self.release();
        self.devs.clear();
        self.combo_since = None;
        self.combo_used = false;
    }

    /// The glyphs to show: those of the pad pressed last, else of the first pad.
    pub fn family(&self) -> &'static str {
        let sony = self
            .last_sony
            .or_else(|| self.devs.first().map(|d| d.sony))
            .unwrap_or(false);
        lco_core::pad_combo::glyph_set(sony)
    }

    /// The evdev node of the pad that produced the last press, if any.
    pub fn last_path(&self) -> Option<&str> {
        self.last_path.as_deref()
    }

    /// The pad that produced the last press has this evdev node now.
    pub fn set_last_path(&mut self, node: String) {
        self.last_path = Some(node);
    }

    /// How many presses there were: tells whether there was one since something else happened.
    pub fn presses(&self) -> u64 {
        self.presses
    }

    /// As if the pad with this evdev node was pressed.
    #[cfg(test)]
    pub fn press(&mut self, node: &str) {
        self.presses += 1;
        self.last_path = Some(node.into());
    }

    pub fn count(&self) -> usize {
        self.devs.len()
    }

    /// Some(pads left) once, after a pad went away; None otherwise.
    pub fn take_lost(&mut self) -> Option<usize> {
        std::mem::take(&mut self.lost).then_some(self.devs.len())
    }

    pub fn is_empty(&self) -> bool {
        self.devs.is_empty()
    }

    pub fn fds(&self) -> Vec<RawFd> {
        self.devs.iter().map(|d| d.fd.as_raw_fd()).collect()
    }

    /// True while any button of any pad is held.
    pub fn any_held(&self) -> bool {
        self.devs.iter().any(|d| !d.idle())
    }

    /// Let the game have the pads again.
    pub fn release(&mut self) {
        for d in &mut self.devs {
            d.grab(false);
        }
    }

    fn grab_idle(&mut self) {
        for d in &mut self.devs {
            if !d.grabbed && d.idle() {
                d.grab(true);
            }
        }
    }

    fn held(&self) -> HashSet<PadButton> {
        let mut h = HashSet::new();
        for d in &self.devs {
            h.extend(d.keys.iter().filter_map(|c| key_button(*c, d.sony)));
            h.extend(d.axes.iter().copied());
        }
        h
    }

    /// A small menu of the guide is open (API 1.39): the right stick steps in it like the left one. Anywhere else it does
    /// nothing. (Where it stands is followed all the time, so a stick that is pushed already when the menu opens has to
    /// come back first.)
    pub fn set_menu(&mut self, open: bool) {
        self.menu = open;
    }

    /// The direction held down now (D-pad or stick), for key repeat; None when none or several.
    pub fn held_dir(&self) -> Option<Act> {
        let h = self.held();
        let mut v = Vec::new();
        for (b, a) in [
            (PadButton::Up, Act::Up),
            (PadButton::Down, Act::Down),
            (PadButton::Left, Act::Left),
            (PadButton::Right, Act::Right),
        ] {
            if h.contains(&b) && !(self.combo.len() > 1 && self.combo.contains(&b)) {
                v.push(a);
            }
        }
        for d in &self.devs {
            v.extend(stick_act(d.stick_y, true));
            v.extend(stick_act(d.stick_x, false));
            if self.menu {
                v.extend(stick_act(d.right_y, true));
                v.extend(stick_act(d.right_x, false));
            }
        }
        v.dedup();
        (v.len() == 1).then(|| v[0])
    }

    fn combo_held(&self) -> bool {
        let h = self.held();
        self.combo.iter().all(|b| h.contains(b))
    }

    /// When [`Pads::tick`] has something to say next (the combo's hold).
    pub fn deadline(&self) -> Option<Instant> {
        match self.combo_since {
            Some(t) if !self.combo_used => Some(t + HOLD),
            _ => None,
        }
    }

    /// The hold of the combo, once its time came.
    pub fn tick(&mut self, now: Instant, out: &mut Vec<Act>) {
        if let Some(t) = self.combo_since
            && !self.combo_used
            && now >= t + HOLD
        {
            self.combo_used = true;
            out.push(Act::ComboHold);
        }
    }

    /// Read what the pads sent and turn it into menu actions.
    pub fn read(&mut self, out: &mut Vec<Act>) {
        let in_combo = |b: PadButton, combo: &[PadButton]| combo.len() > 1 && combo.contains(&b);
        let mut gone = Vec::new();
        // a partner pressed with Guide held is the console's chord: no menu action, no tap on the release
        let mut chord_done = false;
        let guide_before = self.held().contains(&PadButton::Guide);
        for (i, d) in self.devs.iter_mut().enumerate() {
            let before = out.len();
            let partners = &self.chords;
            let menu = self.menu;
            let mut buf = [0u8; 24 * 64];
            loop {
                // SAFETY: reading into our own buffer
                let n = unsafe { libc::read(d.fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
                if n < 0 {
                    let e = std::io::Error::last_os_error();
                    if e.raw_os_error() == Some(libc::ENODEV) {
                        gone.push(i);
                    }
                    break;
                }
                if n == 0 {
                    break;
                }
                for ev in buf[..n as usize].as_chunks::<24>().0 {
                    let ty = u16::from_ne_bytes([ev[16], ev[17]]);
                    let code = u16::from_ne_bytes([ev[18], ev[19]]);
                    let value = i32::from_ne_bytes([ev[20], ev[21], ev[22], ev[23]]);
                    match ty {
                        EV_SYN if code == SYN_DROPPED => d.sync_keys(),
                        EV_KEY => {
                            if value == 0 {
                                d.keys.remove(&code);
                            } else {
                                let fresh = d.keys.insert(code);
                                if fresh && value == 1 {
                                    let guide = guide_before
                                        || d.keys.iter().any(|c| {
                                            key_button(*c, d.sony) == Some(PadButton::Guide)
                                        });
                                    let b = key_button(code, d.sony);
                                    if b.is_some_and(|b| chorded(partners, guide, b)) {
                                        chord_done = true;
                                    } else if !b.is_some_and(|b| d.axes.contains(&b)) {
                                        // a trigger whose travel already pressed it is not pressed again
                                        out.extend(key_act(code, d.sony, &self.combo));
                                    }
                                }
                            }
                        }
                        EV_ABS => {
                            let r = d.ranges.get(code as usize).copied().unwrap_or_default();
                            let code = d.layout.axis(code);
                            match code {
                                ABS_Z | ABS_BRAKE | ABS_RZ | ABS_GAS => {
                                    let b = if code == ABS_Z || code == ABS_BRAKE {
                                        PadButton::Lt
                                    } else {
                                        PadButton::Rt
                                    };
                                    // a trigger rests at min: past half of its travel is a press
                                    if r.unit(value) > DOWN {
                                        // a pad that has a button for it too (a Sony pad) pressed it
                                        // already with that button
                                        let key = if b == PadButton::Lt { 0x138 } else { 0x139 };
                                        if d.axes.insert(b)
                                            && !d.keys.contains(&key)
                                            && !in_combo(b, &self.combo)
                                        {
                                            let guide = guide_before
                                                || d.keys.iter().any(|c| {
                                                    key_button(*c, d.sony) == Some(PadButton::Guide)
                                                });
                                            if chorded(partners, guide, b) {
                                                chord_done = true;
                                            } else {
                                                out.push(if b == PadButton::Lt {
                                                    Act::Lt
                                                } else {
                                                    Act::Rt
                                                });
                                            }
                                        }
                                    } else {
                                        d.axes.remove(&b);
                                    }
                                }
                                ABS_HAT0X => {
                                    let was_left = d.axes.remove(&PadButton::Left);
                                    let was_right = d.axes.remove(&PadButton::Right);
                                    match value.signum() {
                                        -1 => {
                                            d.axes.insert(PadButton::Left);
                                            if !was_left && !in_combo(PadButton::Left, &self.combo)
                                            {
                                                let guide = guide_before
                                                    || d.keys.iter().any(|c| {
                                                        key_button(*c, d.sony)
                                                            == Some(PadButton::Guide)
                                                    });

                                                if chorded(partners, guide, PadButton::Left) {
                                                    chord_done = true;
                                                } else {
                                                    out.push(Act::Left);
                                                }
                                            }
                                        }
                                        1 => {
                                            d.axes.insert(PadButton::Right);
                                            if !was_right
                                                && !in_combo(PadButton::Right, &self.combo)
                                            {
                                                let guide = guide_before
                                                    || d.keys.iter().any(|c| {
                                                        key_button(*c, d.sony)
                                                            == Some(PadButton::Guide)
                                                    });

                                                if chorded(partners, guide, PadButton::Right) {
                                                    chord_done = true;
                                                } else {
                                                    out.push(Act::Right);
                                                }
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                                ABS_HAT0Y => {
                                    let was_up = d.axes.remove(&PadButton::Up);
                                    let was_down = d.axes.remove(&PadButton::Down);
                                    match value.signum() {
                                        -1 => {
                                            d.axes.insert(PadButton::Up);
                                            if !was_up && !in_combo(PadButton::Up, &self.combo) {
                                                let guide = guide_before
                                                    || d.keys.iter().any(|c| {
                                                        key_button(*c, d.sony)
                                                            == Some(PadButton::Guide)
                                                    });

                                                if chorded(partners, guide, PadButton::Up) {
                                                    chord_done = true;
                                                } else {
                                                    out.push(Act::Up);
                                                }
                                            }
                                        }
                                        1 => {
                                            d.axes.insert(PadButton::Down);
                                            if !was_down && !in_combo(PadButton::Down, &self.combo)
                                            {
                                                let guide = guide_before
                                                    || d.keys.iter().any(|c| {
                                                        key_button(*c, d.sony)
                                                            == Some(PadButton::Guide)
                                                    });

                                                if chorded(partners, guide, PadButton::Down) {
                                                    chord_done = true;
                                                } else {
                                                    out.push(Act::Down);
                                                }
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                                ABS_Y => {
                                    out.extend(tilt(&mut d.stick_y, r.unit(value), true));
                                }
                                ABS_X => {
                                    out.extend(tilt(&mut d.stick_x, r.unit(value), false));
                                }
                                ABS_RY => {
                                    let a = tilt(&mut d.right_y, r.unit(value), true);
                                    out.extend(a.filter(|_| menu));
                                }
                                ABS_RX => {
                                    let a = tilt(&mut d.right_x, r.unit(value), false);
                                    out.extend(a.filter(|_| menu));
                                }
                                _ => {}
                            }
                        }
                        _ => {}
                    }
                }
            }
            if out.len() > before {
                self.last_sony = Some(d.sony);
                self.last_path = Some(d.path.clone());
                self.presses += 1;
            }
        }
        for i in gone.into_iter().rev() {
            let d = self.devs.remove(i);
            tracing::info!("overlay: {} went away", d.name);
            self.lost = true;
        }
        // the combo: a tap on release, a hold by time (tick)
        if chord_done && self.combo_since.is_some() {
            self.combo_used = true;
        }
        let all = self.combo_held();
        match (all, self.combo_since) {
            (true, None) => {
                self.combo_since = Some(Instant::now());
                self.combo_used = false;
            }
            (false, Some(_)) => {
                self.combo_since = None;
                if !self.combo_used {
                    out.push(Act::ComboTap);
                }
            }
            _ => {}
        }
        if chord_done && self.combo_since.is_some() {
            self.combo_used = true;
        }
        self.grab_idle();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lb_rb_x_a_b_and_the_dpad_translate() {
        let none: &[PadButton] = &[];
        let k = |c| key_act(c, false, none);
        assert_eq!(k(0x136), Some(Act::Lb));
        assert_eq!(k(0x137), Some(Act::Rb));
        assert_eq!(k(0x133), Some(Act::X));
        assert_eq!(k(0x134), Some(Act::Y));
        assert_eq!(k(0x130), Some(Act::Accept));
        assert_eq!(k(0x131), Some(Act::Back));
        assert_eq!(k(0x220), Some(Act::Up));
        assert_eq!(k(0x221), Some(Act::Down));
        assert_eq!(k(0x222), Some(Act::Left));
        assert_eq!(k(0x223), Some(Act::Right));
        // the triggers' buttons, L3, R3 and Start (the web browser's keyboard and bar have them), and
        // Select (the guide's); unknown codes mean nothing
        assert_eq!(k(0x138), Some(Act::Lt));
        assert_eq!(k(0x139), Some(Act::Rt));
        assert_eq!(k(0x13d), Some(Act::Ls));
        assert_eq!(k(0x13b), Some(Act::Start));
        assert_eq!(k(0x13a), Some(Act::Select));
        assert_eq!(k(0x13e), Some(Act::Rs));
        assert_eq!(k(0x2ff), None);
        // a combo's own buttons stay the combo's
        let combo = [PadButton::Back, PadButton::Start];
        assert_eq!(key_act(0x13b, false, &combo), None);
        assert_eq!(key_act(0x13a, false, &combo), None);
    }

    #[test]
    fn a_sony_pad_has_its_face_buttons_by_position() {
        let none: &[PadButton] = &[];
        // △ (BTN_NORTH) is on top like Y, □ (BTN_WEST) on the left like X
        assert_eq!(key_act(0x133, true, none), Some(Act::Y));
        assert_eq!(key_act(0x134, true, none), Some(Act::X));
        // ✕ and ○ are the same codes as A and B
        assert_eq!(key_act(0x130, true, none), Some(Act::Accept));
        assert_eq!(key_act(0x131, true, none), Some(Act::Back));
    }

    #[test]
    fn a_partner_with_guide_held_is_a_chord_not_a_press() {
        let table = lco_core::guide_chord::default_table();
        let p = chord_partners(&table);
        assert!(p.contains(&PadButton::Rb) && p.contains(&PadButton::B));
        assert!(p.contains(&PadButton::Up) && p.contains(&PadButton::Down));
        assert!(!p.contains(&PadButton::A), "A has no action by default");
        assert!(chorded(&p, true, PadButton::Rb));
        assert!(
            !chorded(&p, false, PadButton::Rb),
            "no Guide: a normal press"
        );
        assert!(!chorded(&p, true, PadButton::A), "no action: still a press");
        assert!(!chorded(&[], true, PadButton::Rb), "chords off");
    }

    /// A trigger that is down as the guide opens is held, not pressed; at rest it is not held, on a pad that has a stick there neither.
    #[test]
    fn a_trigger_that_is_down_already_is_held() {
        let (trigger, stick) = (Range { min: 0, max: 1023 }, Range { min: 0, max: 255 });
        assert_eq!(pulled(ABS_RZ, trigger.unit(1023)), Some(PadButton::Rt));
        assert_eq!(pulled(ABS_GAS, trigger.unit(700)), Some(PadButton::Rt));
        assert_eq!(pulled(ABS_Z, trigger.unit(900)), Some(PadButton::Lt));
        assert_eq!(pulled(ABS_BRAKE, trigger.unit(1023)), Some(PadButton::Lt));
        assert_eq!(pulled(ABS_RZ, trigger.unit(0)), None);
        assert_eq!(pulled(ABS_Z, stick.unit(128)), None);
        assert_eq!(pulled(ABS_RX, 1.0), None);
    }

    /// A pad without a driver of its own has its right stick where the others have their triggers.
    #[test]
    fn the_right_stick_is_never_a_trigger() {
        // the axes besides the left stick, and where they stand as the pad is opened
        let of = |axes: &[(u16, f32)]| Layout::of(|a| axes.iter().find(|x| x.0 == a).map(|x| x.1));
        let (rest, up) = (0.004, -1.0);
        let six = |rx, ry, z, rz| of(&[(ABS_RX, rx), (ABS_RY, ry), (ABS_Z, z), (ABS_RZ, rz)]);
        // xpad and hid-playstation, also with a trigger held or the stick pushed
        assert_eq!(six(rest, rest, up, up), Layout::Driver);
        assert_eq!(six(rest, rest, 1.0, up), Layout::Driver);
        assert_eq!(six(rest, rest, 0.0, 0.0), Layout::Driver);
        assert_eq!(six(-1.0, -1.0, up, up), Layout::Driver);
        // hid-nintendo: the triggers are buttons
        assert_eq!(of(&[(ABS_RX, rest), (ABS_RY, rest)]), Layout::Driver);
        assert_eq!(Layout::Driver.axis(ABS_Z), ABS_Z);
        assert_eq!(Layout::Driver.axis(ABS_RX), ABS_RX);
        // over Bluetooth, and one whose triggers are only buttons
        let plain = [
            (ABS_Z, rest),
            (ABS_RZ, rest),
            (ABS_GAS, up),
            (ABS_BRAKE, up),
        ];
        assert_eq!(of(&plain), Layout::Plain);
        assert_eq!(of(&plain[..2]), Layout::Plain);
        assert_eq!(Layout::Plain.axis(ABS_Z), ABS_RX);
        assert_eq!(Layout::Plain.axis(ABS_RZ), ABS_RY);
        assert_eq!(Layout::Plain.axis(ABS_GAS), ABS_GAS);
        // built like a PlayStation pad: the two pairs are the other way round
        assert_eq!(six(up, up, rest, rest), Layout::Crossed);
        assert_eq!(six(1.0, up, rest, rest), Layout::Crossed);
        assert_eq!(Layout::Crossed.axis(ABS_RZ), ABS_RY);
        assert_eq!(Layout::Crossed.axis(ABS_RY), ABS_RZ);
    }

    /// As a pad is opened it is known what it has where, and a stick that is pushed is not among the held triggers.
    #[test]
    fn a_pad_is_opened_with_what_is_held_on_it() {
        let of = |axes: [f32; 4], more: &[(u16, f32)]| {
            let mut at = [None; 0x12];
            for (a, u) in [ABS_RX, ABS_RY, ABS_Z, ABS_RZ].into_iter().zip(axes) {
                at[a as usize] = u.is_finite().then_some(u);
            }
            more.iter().for_each(|(a, u)| at[*a as usize] = Some(*u));
            let (layout, held) = opened(&at);
            (layout, held.into_iter().collect::<Vec<_>>())
        };
        let (rest, not) = (0.004, f32::NAN);
        // without a driver: the right stick on Z and RZ, pushed as far as it goes; then a trigger is held
        let up = [(ABS_GAS, -1.0), (ABS_BRAKE, -1.0)];
        assert_eq!(of([not, not, 1.0, rest], &up), (Layout::Plain, vec![]));
        let lt = vec![PadButton::Lt];
        let held = [(ABS_GAS, -1.0), (ABS_BRAKE, 0.8)];
        assert_eq!(
            of([not, not, 1.0, rest], &held),
            (Layout::Plain, lt.clone())
        );
        // the two pairs the other way round, and with a driver
        assert_eq!(
            of([1.0, -1.0, rest, rest], &[]),
            (Layout::Crossed, lt.clone())
        );
        assert_eq!(of([1.0, rest, 1.0, -1.0], &[]), (Layout::Driver, lt));
        assert_eq!(of([not; 4], &[]).1, vec![]);
    }

    /// What a pad of this kind sends, all at once; `menu`: a small menu is open.
    fn sent(layout: Layout, menu: bool, events: &[(u16, i32)]) -> (Vec<Act>, bool) {
        use std::io::Write;
        let (r, mut w) = std::io::pipe().unwrap();
        for (code, value) in events {
            let mut e = [0u8; 24];
            e[16..18].copy_from_slice(&EV_ABS.to_ne_bytes());
            e[18..20].copy_from_slice(&code.to_ne_bytes());
            e[20..].copy_from_slice(&value.to_ne_bytes());
            w.write_all(&e).unwrap();
        }
        drop(w);
        let mut p = Pads::none(vec![]);
        p.devs.push(Dev {
            fd: r.into(),
            path: "/dev/input/event0".into(),
            name: "a pad".into(),
            grabbed: false,
            sony: false,
            keys: HashSet::new(),
            axes: HashSet::new(),
            stick_y: 0,
            stick_x: 0,
            right_y: 0,
            right_x: 0,
            ranges: [Range { min: 0, max: 255 }; 0x12],
            layout,
        });
        p.set_menu(menu);
        let mut out = Vec::new();
        p.read(&mut out);
        (out, p.any_held())
    }

    /// The right stick of such a pad steps in a small menu and does nothing elsewhere; its triggers are the ones it has.
    #[test]
    fn a_plain_pad_says_what_it_does() {
        let stick = [(ABS_Z, 255), (ABS_Z, 128), (ABS_RZ, 0), (ABS_RZ, 128)];
        assert_eq!(sent(Layout::Plain, false, &stick), (vec![], false));
        let steps = vec![Act::Right, Act::Up];
        assert_eq!(sent(Layout::Plain, true, &stick), (steps, false));
        let pull = [(ABS_GAS, 255), (ABS_GAS, 0), (ABS_BRAKE, 200)];
        let pulls = vec![Act::Rt, Act::Lt];
        assert_eq!(sent(Layout::Plain, false, &pull), (pulls, true));
        // the same two axes on a pad with a driver
        let pull = [(ABS_Z, 255), (ABS_Z, 0), (ABS_RZ, 128)];
        assert_eq!(sent(Layout::Driver, false, &pull), (vec![Act::Lt], false));
        let pull = [(ABS_RX, 255), (ABS_RX, 0), (ABS_Z, 255)];
        assert_eq!(sent(Layout::Crossed, false, &pull), (vec![Act::Lt], false));
    }

    #[test]
    fn the_stick_has_a_dead_band() {
        assert_eq!(stick(-0.9, 0), -1);
        assert_eq!(stick(0.9, 0), 1);
        assert_eq!(stick(0.45, 1), 1);
        assert_eq!(stick(0.45, 0), 0);
        assert_eq!(stick(0.1, 1), 0);
    }

    #[test]
    fn a_stick_axis_is_one_press_until_it_points_elsewhere() {
        let mut was = 0;
        assert_eq!(tilt(&mut was, 0.4, true), None, "not far enough");
        assert_eq!(tilt(&mut was, 0.8, true), Some(Act::Down));
        assert_eq!(tilt(&mut was, 1.0, true), None, "the same way still");
        assert_eq!(tilt(&mut was, 0.5, true), None, "in the dead band");
        assert_eq!(tilt(&mut was, 0.0, true), None, "back in the middle");
        assert_eq!(tilt(&mut was, -0.9, true), Some(Act::Up));
        // from one end to the other at once: a press of the other way
        assert_eq!(tilt(&mut was, 0.9, true), Some(Act::Down));
        let mut was = 0;
        assert_eq!(tilt(&mut was, -0.9, false), Some(Act::Left));
        assert_eq!(tilt(&mut was, 0.9, false), Some(Act::Right));
        assert_eq!(stick_act(0, true), None);
        assert_eq!(stick_act(0, false), None);
    }

    #[test]
    fn the_combo_buttons_are_not_presses() {
        let combo = [PadButton::Lb, PadButton::Rb];
        assert_eq!(key_act(0x136, false, &combo), None);
        assert_eq!(key_act(0x137, false, &combo), None);
        assert_eq!(key_act(0x133, false, &combo), Some(Act::X));
        // a one-button combo does not swallow the button
        assert_eq!(key_act(0x130, false, &[PadButton::A]), Some(Act::Accept));
    }
}
