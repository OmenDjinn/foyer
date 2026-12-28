//! Where a figure looks. The eyes and the head follow a point on the stage (where the user's
//! selection is), look away now and then, and stop staring after a while. Pure numbers: the host
//! keeps the state of a place and eases it, and everything comes out of the seed and the time.
use crate::plan::{Dice, mix};

/// seconds of looking at one thing, until the figure stops staring
pub const STARE: f64 = 6.0;
/// most degrees the head turns for a target, sideways and up
pub const HEAD_YAW: f32 = 14.0;
pub const HEAD_PITCH: f32 = 6.0;
/// what share of the way to the target the head goes
const HEAD_SHARE: f32 = 0.3;
/// degrees that the eyes need for all of their travel
pub const EYE_YAW: f32 = 28.0;
pub const EYE_PITCH: f32 = 14.0;
/// where the head is, from the soles, in figure heights
pub const HEAD_AT: f32 = 0.92;
/// seconds between two looks away while it looks at a target, and how long one lasts
const AWAY: f64 = 4.3;

/// What a place looks at.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gaze {
    pub on: bool,
    /// from the soles, in figure heights: x to the right of the picture, y up
    pub target: (f32, f32),
    /// since when it looks at this target
    pub since: f64,
}

impl Gaze {
    /// A new target, or the same one, or none (`on` false).
    pub fn set(&mut self, x: f32, y: f32, on: bool, now: f64) {
        if !(x.is_finite() && y.is_finite()) || !on {
            self.on = false;
            return;
        }
        let t = (x.clamp(-4.0, 4.0), y.clamp(-1.0, 3.0));
        let moved = (t.0 - self.target.0).hypot(t.1 - self.target.1) > 0.05;
        if !self.on || moved {
            self.since = now;
        }
        self.on = true;
        self.target = t;
    }

    /// Does it look at the target now: asked for, and not for longer than `STARE` seconds.
    pub fn staring(&self, now: f64) -> bool {
        self.on && now - self.since < STARE
    }

    /// degrees of the head, sideways and up
    pub fn head(&self) -> (f32, f32) {
        let (yaw, pitch) = angles(self.target);
        (
            (yaw * HEAD_SHARE).clamp(-HEAD_YAW, HEAD_YAW),
            (pitch * HEAD_SHARE).clamp(-HEAD_PITCH, HEAD_PITCH),
        )
    }

    /// the eyes, -1 to 1 each way: what the head does not do
    pub fn eyes(&self) -> (f32, f32) {
        let (yaw, pitch) = angles(self.target);
        let head = self.head();
        (
            ((yaw - head.0) / EYE_YAW).clamp(-1.0, 1.0),
            ((pitch - head.1) / EYE_PITCH).clamp(-1.0, 1.0),
        )
    }
}

/// degrees from the head to a point of the stage, seen from a metre in front of it
pub fn angles(t: (f32, f32)) -> (f32, f32) {
    (t.0.atan().to_degrees(), (t.1 - HEAD_AT).atan().to_degrees())
}

/// Is it looking away from the target just now: for half a second, every few seconds, at a time
/// that is each slot's own.
pub fn away(seed: u64, t: f64) -> bool {
    let k = (t / AWAY).floor();
    let mut d = Dice::new(seed ^ 0xa3 ^ mix(k as i64 as u64));
    let (from, long) = (1.2 + d.part() * 2.0, 0.45 + d.part() * 0.4);
    let x = t - k * AWAY;
    (from..from + long).contains(&x)
}

/// Where the eyes go by themselves, -1 to 1: every 1.9 s a new place, near the middle, often the
/// middle itself, with a quick move between two (0.08 s).
pub fn idle(seed: u64, t: f64) -> (f32, f32) {
    let p = 1.9;
    let target = |k: f64| {
        let mut d = Dice::new(seed ^ 0xe1 ^ mix(k as i64 as u64));
        let (a, b, c) = (d.part(), d.part(), d.part());
        if c < 0.45 {
            (0.0, 0.0)
        } else {
            ((a * 2.0 - 1.0) * 0.5, (b * 2.0 - 1.0) * 0.3)
        }
    };
    let k = (t / p).floor();
    let (a, b) = (target(k - 1.0), target(k));
    let s = ((t - k * p) / 0.08).clamp(0.0, 1.0);
    (
        (a.0 + (b.0 - a.0) * s) as f32,
        (a.1 + (b.1 - a.1) * s) as f32,
    )
}
