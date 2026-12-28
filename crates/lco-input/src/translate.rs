//! Pure translation from [`RawEvent`] to [`PadEvent`]: pad bookkeeping, filtering and
//! de-duplication, D-pad and stick merging, and the enumeration-only mode.
//!
//! Directions held from several sources (D-pad on two pads, D-pad plus stick) are
//! reference counted, so the UI sees exactly one `NavPress` when the first source goes
//! down and one `NavRelease` when the last one goes up. A removed pad releases whatever
//! it was holding, so a direction can never stay stuck.

use crate::deadzone::StickNav;
use crate::reader::{family_for, is_filtered};
use crate::source::{Ax, Btn, RawEvent};
use crate::{Dir, PadEvent};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Select and Start are sent as taps: on release, if the hold was shorter than this and no
/// Select+Start chord happened meanwhile.
pub const TAP_MAX: Duration = Duration::from_millis(600);
/// A trigger counts as pulled past this value, and as released again below [`TRIGGER_OFF`].
pub const TRIGGER_ON: f32 = 0.6;
/// See [`TRIGGER_ON`].
pub const TRIGGER_OFF: f32 = 0.4;
/// Right stick dead zone (radial).
pub const RIGHT_STICK_DEADZONE: f32 = 0.15;
/// The right stick is sent at most this often (about 60 a second); a return to the centre is
/// always sent at once (r21-CI-3).
pub const RIGHT_STICK_GAP: Duration = Duration::from_millis(16);

/// Per pad state of the three buttons the panic chords need, and of the tap rule.
#[derive(Debug, Default, Clone, Copy)]
struct Chordish {
    select: bool,
    start: bool,
    back: bool,
    select_at: Option<Duration>,
    start_at: Option<Duration>,
    /// Select and Start were both down at some point of this hold: no tap events.
    chord: bool,
}

#[derive(Debug)]
struct Pad {
    key: (u16, u16, Option<String>),
    dpad: BTreeSet<Dir>,
    stick: StickNav,
    stick_dir: Option<Dir>,
    x: f32,
    y: f32,
    keys: Chordish,
    lt_down: bool,
    rt_down: bool,
    /// Buttons down now (every button, for the `Buttons` event).
    down: BTreeSet<usize>,
    rx: f32,
    ry: f32,
    right: (f32, f32),
    /// When `right` was last sent.
    right_at: Option<Duration>,
}

/// Stateful translator. Feed it every [`RawEvent`] in order.
#[derive(Debug, Default)]
pub struct Translator {
    enumerate_only: bool,
    pads: HashMap<u32, Pad>,
    counts: HashMap<Dir, u32>,
    /// The last `Held` state that was sent (see `held_now`).
    held: (bool, bool, bool),
    /// The last `Buttons` state that was sent.
    buttons: (Vec<Btn>, bool, bool),
    /// Make `Buttons` events (off by default).
    buttons_on: bool,
    epoch: Option<Instant>,
    /// Set while something reads the right stick (a theme that uses `Input.right-stick`, and the
    /// console window is active). Off or absent: no `RightStick` event is made at all.
    right_stick_on: Option<Arc<AtomicBool>>,
}

impl Translator {
    /// Normal mode.
    pub fn new() -> Self {
        Self::default()
    }

    /// Enumeration-only mode: `PadAdded` / `PadRemoved` pass, button and axis events are
    /// dropped without being looked at.
    pub fn enumerate_only() -> Self {
        Translator {
            enumerate_only: true,
            ..Self::default()
        }
    }

    /// Make `RightStick` events while `flag` is true. Without it (the default) none are made: the
    /// event has no reader yet, and a stick that is held moves every few milliseconds.
    pub fn with_right_stick(mut self, flag: Arc<AtomicBool>) -> Self {
        self.right_stick_on = Some(flag);
        self
    }

    /// Also make `PadEvent::Buttons` events.
    pub fn with_buttons(mut self) -> Self {
        self.buttons_on = true;
        self
    }

    fn right_stick_wanted(&self) -> bool {
        self.right_stick_on
            .as_ref()
            .is_some_and(|f| f.load(Ordering::Relaxed))
    }

    /// Number of pads currently tracked (after filtering and de-duplication).
    pub fn pad_count(&self) -> usize {
        self.pads.len()
    }

    fn press(&mut self, dir: Dir, out: &mut Vec<PadEvent>) {
        let c = self.counts.entry(dir).or_insert(0);
        *c += 1;
        if *c == 1 {
            out.push(PadEvent::NavPress(dir));
        }
    }

    fn release(&mut self, dir: Dir, out: &mut Vec<PadEvent>) {
        if let Some(c) = self.counts.get_mut(&dir) {
            *c = c.saturating_sub(1);
            if *c == 0 {
                self.counts.remove(&dir);
                out.push(PadEvent::NavRelease(dir));
            }
        }
    }

    /// The Held state over every pad. Select and Start count together only when ONE pad holds
    /// both: Select on one pad and Start on another is not the chord (r21-CI-1). When no pad
    /// holds both, the Select/Start flags of the lowest pad id that holds either are reported
    /// (so at most one of them is set). B is the OR over the pads.
    fn held_now(&self) -> (bool, bool, bool) {
        let back = self.pads.values().any(|p| p.keys.back);
        if self.pads.values().any(|p| p.keys.select && p.keys.start) {
            return (true, true, back);
        }
        let first = self
            .pads
            .iter()
            .filter(|(_, p)| p.keys.select || p.keys.start)
            .min_by_key(|(id, _)| **id)
            .map(|(_, p)| (p.keys.select, p.keys.start))
            .unwrap_or((false, false));
        (first.0, first.1, back)
    }

    /// Push `Held` when the combined state changed.
    fn sync_held(&mut self, out: &mut Vec<PadEvent>) {
        let now = self.held_now();
        if now != self.held {
            self.held = now;
            out.push(PadEvent::Held {
                select: now.0,
                start: now.1,
                back: now.2,
            });
        }
    }

    /// Push `Buttons` when the set of held buttons (OR over the pads) changed.
    fn sync_buttons(&mut self, out: &mut Vec<PadEvent>) {
        if !self.buttons_on {
            return;
        }
        let down: Vec<Btn> = Btn::ALL
            .iter()
            .enumerate()
            .filter(|(i, _)| self.pads.values().any(|p| p.down.contains(i)))
            .map(|(_, b)| *b)
            .collect();
        let lt = self.pads.values().any(|p| p.lt_down);
        let rt = self.pads.values().any(|p| p.rt_down);
        if (&down, lt, rt) != (&self.buttons.0, self.buttons.1, self.buttons.2) {
            self.buttons = (down.clone(), lt, rt);
            out.push(PadEvent::Buttons { down, lt, rt });
        }
    }

    /// True while the right stick value last sent differs from where the stick is (a value held
    /// back by the gap, or a flag that went on or off while it is deflected). The reader then
    /// calls `flush` at the gap instead of waiting for the next event.
    pub fn has_pending(&self) -> bool {
        let on = self.right_stick_wanted();
        self.pads
            .values()
            .any(|p| p.right != Self::right_target(p, on))
    }

    fn right_target(p: &Pad, on: bool) -> (f32, f32) {
        if on {
            right_stick(p.rx, p.ry)
        } else {
            (0.0, 0.0)
        }
    }

    /// Send the right stick values that were held back, once the gap has passed (real clock).
    pub fn flush(&mut self) -> Vec<PadEvent> {
        let at = self.epoch.get_or_insert_with(Instant::now).elapsed();
        self.flush_at(at)
    }

    /// [`Translator::flush`] at a given time. A stick that stopped inside the gap is not left on
    /// an older value, and one that is deflected when the flag goes on is sent (r21-CI-3). When
    /// the flag has gone off, a stick last sent away from the centre is sent back to it at once.
    pub fn flush_at(&mut self, at: Duration) -> Vec<PadEvent> {
        let on = self.right_stick_wanted();
        let mut ids: Vec<u32> = self.pads.keys().copied().collect();
        ids.sort_unstable();
        let mut out = Vec::new();
        for id in ids {
            let Some(pad) = self.pads.get_mut(&id) else {
                continue;
            };
            let (x, y) = Self::right_target(pad, on);
            if (x, y) == pad.right {
                continue;
            }
            let due = pad
                .right_at
                .is_none_or(|t| at.saturating_sub(t) >= RIGHT_STICK_GAP);
            if (x == 0.0 && y == 0.0) || due {
                pad.right = (x, y);
                pad.right_at = Some(at);
                out.push(PadEvent::RightStick { x, y });
            }
        }
        out
    }

    /// Translate one raw event, timing taps with the real clock.
    pub fn feed(&mut self, ev: RawEvent) -> Vec<PadEvent> {
        let at = self.epoch.get_or_insert_with(Instant::now).elapsed();
        self.feed_at(ev, at)
    }

    /// Translate one raw event that happened `at` after some fixed start (tests drive time with it).
    pub fn feed_at(&mut self, ev: RawEvent, at: Duration) -> Vec<PadEvent> {
        let mut out = Vec::new();
        match ev {
            RawEvent::Added {
                id,
                name,
                vid,
                pid,
                path,
                type_name,
            } => {
                if is_filtered(vid, pid) || self.pads.contains_key(&id) {
                    return out;
                }
                let key = (vid, pid, path);
                // Same device node seen twice under different ids: keep the first.
                if key.2.is_some() && self.pads.values().any(|p| p.key == key) {
                    return out;
                }
                self.pads.insert(
                    id,
                    Pad {
                        key,
                        dpad: BTreeSet::new(),
                        stick: StickNav::new(),
                        stick_dir: None,
                        x: 0.0,
                        y: 0.0,
                        keys: Chordish::default(),
                        lt_down: false,
                        rt_down: false,
                        down: BTreeSet::new(),
                        rx: 0.0,
                        ry: 0.0,
                        right: (0.0, 0.0),
                        right_at: None,
                    },
                );
                out.push(PadEvent::PadAdded {
                    family: family_for(vid, &type_name),
                    name,
                    vid,
                    pid,
                });
            }
            RawEvent::Removed { id } => {
                if let Some(pad) = self.pads.remove(&id) {
                    for d in pad.dpad.into_iter().chain(pad.stick_dir) {
                        self.release(d, &mut out);
                    }
                    // what this pad held no longer counts; another pad may still hold it
                    self.sync_held(&mut out);
                    self.sync_buttons(&mut out);
                    out.push(PadEvent::PadRemoved);
                }
            }
            RawEvent::Button { id, button, down } => {
                if self.enumerate_only || !self.pads.contains_key(&id) {
                    return out;
                }
                let dir = match button {
                    Btn::DPadUp => Some(Dir::Up),
                    Btn::DPadDown => Some(Dir::Down),
                    Btn::DPadLeft => Some(Dir::Left),
                    Btn::DPadRight => Some(Dir::Right),
                    _ => None,
                };
                {
                    let pad = self.pads.get_mut(&id).expect("checked above");
                    let i = Btn::ALL.iter().position(|b| *b == button).expect("in ALL");
                    if down {
                        pad.down.insert(i);
                    } else {
                        pad.down.remove(&i);
                    }
                }
                if let Some(d) = dir {
                    let pad = self.pads.get_mut(&id).expect("checked above");
                    let changed = if down {
                        pad.dpad.insert(d)
                    } else {
                        pad.dpad.remove(&d)
                    };
                    if changed {
                        if down {
                            self.press(d, &mut out);
                        } else {
                            self.release(d, &mut out);
                        }
                    }
                    self.sync_buttons(&mut out);
                    return out;
                }
                let mut tap = None;
                if matches!(button, Btn::Select | Btn::Start | Btn::East) {
                    let k = &mut self.pads.get_mut(&id).expect("checked above").keys;
                    match button {
                        Btn::Select => {
                            k.select = down;
                            if down {
                                k.select_at = Some(at);
                            } else if let Some(t0) = k.select_at.take()
                                && !k.chord
                                && at.saturating_sub(t0) < TAP_MAX
                            {
                                tap = Some(PadEvent::Select);
                            }
                        }
                        Btn::Start => {
                            k.start = down;
                            if down {
                                k.start_at = Some(at);
                            } else if let Some(t0) = k.start_at.take()
                                && !k.chord
                                && at.saturating_sub(t0) < TAP_MAX
                            {
                                tap = Some(PadEvent::Start);
                            }
                        }
                        _ => k.back = down,
                    }
                    if k.select && k.start {
                        k.chord = true; // the panic chord: neither key may act as a tap
                    }
                    if !k.select && !k.start {
                        k.chord = false;
                    }
                }
                if down {
                    match button {
                        Btn::South => out.push(PadEvent::Accept),
                        Btn::East => out.push(PadEvent::Back),
                        Btn::LeftShoulder => out.push(PadEvent::PageUp),
                        Btn::RightShoulder => out.push(PadEvent::PageDown),
                        Btn::West => out.push(PadEvent::Secondary),
                        Btn::North => out.push(PadEvent::Search),
                        Btn::Guide => out.push(PadEvent::Guide),
                        Btn::LeftStick => out.push(PadEvent::LeftStickClick),
                        Btn::RightStick => out.push(PadEvent::RightStickClick),
                        _ => {}
                    }
                }
                out.extend(tap);
                self.sync_held(&mut out);
                self.sync_buttons(&mut out);
            }
            RawEvent::Axis { id, axis, value } => {
                if self.enumerate_only {
                    return out;
                }
                let right_on = self.right_stick_wanted();
                let Some(pad) = self.pads.get_mut(&id) else {
                    return out;
                };
                match axis {
                    Ax::LeftX => pad.x = value,
                    Ax::LeftY => pad.y = value,
                    Ax::RightX | Ax::RightY => {
                        if axis == Ax::RightX {
                            pad.rx = value;
                        } else {
                            pad.ry = value;
                        }
                        let (x, y) = right_stick(pad.rx, pad.ry);
                        let centre = x == 0.0 && y == 0.0;
                        if !right_on {
                            // switched off while deflected: tell the reader it is back at the
                            // centre, so it is not left on a stale value
                            if pad.right != (0.0, 0.0) && centre {
                                pad.right = (0.0, 0.0);
                                pad.right_at = Some(at);
                                out.push(PadEvent::RightStick { x: 0.0, y: 0.0 });
                            }
                            return out;
                        }
                        if (x, y) != pad.right {
                            // at most about 60 a second; the centre is never held back. A value
                            // skipped here is kept and goes out with the next event or
                            // `flush_at` once the gap has passed.
                            let due = pad
                                .right_at
                                .is_none_or(|t| at.saturating_sub(t) >= RIGHT_STICK_GAP);
                            if centre || due {
                                pad.right = (x, y);
                                pad.right_at = Some(at);
                                out.push(PadEvent::RightStick { x, y });
                            }
                        }
                        return out;
                    }
                    Ax::LeftTrigger | Ax::RightTrigger => {
                        let (flag, ev) = if axis == Ax::LeftTrigger {
                            (&mut pad.lt_down, PadEvent::TriggerLeft)
                        } else {
                            (&mut pad.rt_down, PadEvent::TriggerRight)
                        };
                        if !*flag && value >= TRIGGER_ON {
                            *flag = true;
                            out.push(ev);
                        } else if *flag && value <= TRIGGER_OFF {
                            *flag = false;
                        }
                        self.sync_buttons(&mut out);
                        return out;
                    }
                }
                let evs = pad.stick.update(pad.x, pad.y);
                for e in evs {
                    match e {
                        PadEvent::NavPress(d) => {
                            self.pads.get_mut(&id).expect("pad").stick_dir = Some(d);
                            self.press(d, &mut out);
                        }
                        PadEvent::NavRelease(d) => {
                            self.pads.get_mut(&id).expect("pad").stick_dir = None;
                            self.release(d, &mut out);
                        }
                        _ => {}
                    }
                }
            }
        }
        out
    }
}

/// Radial dead zone with the live range rescaled to 0..=1, so the value starts at 0.
fn right_stick(x: f32, y: f32) -> (f32, f32) {
    let m = (x * x + y * y).sqrt();
    if m <= RIGHT_STICK_DEADZONE {
        return (0.0, 0.0);
    }
    let k = ((m - RIGHT_STICK_DEADZONE) / (1.0 - RIGHT_STICK_DEADZONE)).min(1.0) / m;
    ((x * k).clamp(-1.0, 1.0), (y * k).clamp(-1.0, 1.0))
}

#[cfg(test)]
#[path = "translate_tests.rs"]
mod tests;
