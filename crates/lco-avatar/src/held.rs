//! Held in the air: what a figure does while a light lifts it, and how it comes down again. Worked
//! out bone by bone, so every figure can do it, whatever clips its file has. Sums of sines of the
//! time, like the other small layers: the same time gives the same pose.
use crate::model::{Model, NONE};
use crate::pose::{Pose, Rig};
use glam::{EulerRot, Quat, Vec3};
use std::f32::consts::TAU;

/// seconds it stays in the air after it was last asked to
pub const HOLD: f64 = 1.5;
/// seconds from "land" to the floor: what holds it lets go, it goes up once more and falls
pub const FALL: f32 = 0.47;
/// seconds its knees take to straighten again
pub const BEND: f32 = 0.75;
/// seconds it is glad to stand
const RELIEF: f32 = 1.9;
/// seconds a knock takes to die away
pub const KNOCK: f32 = 1.0;

/// One figure in the air.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Held {
    /// how much of it there is, 0 to 1
    pub k: f32,
    /// seconds since it was lifted
    pub t: f32,
    /// seconds since it was let go; under 0 = it is still held
    pub land: f32,
    /// what kind it is: one is frightened, one enjoys it ...
    pub kind: u8,
    /// how much of the knees' bend there is (none in a figure that comes to rest)
    pub bend: f32,
    /// the swing of a knock, signed (to the right is positive), gone within `KNOCK` seconds
    pub swing: f32,
}

/// The place's own side of it: what `react` begins and the clock goes on with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aloft {
    since: f64,
    until: f64,
    landed: Option<f64>,
    k: f32,
    kind: u8,
    /// since when, and to which side (1 or -1): a knock that sets it swinging
    knock: Option<(f64, f32)>,
}

impl Aloft {
    pub fn new(now: f64, seed: u64) -> Aloft {
        Aloft {
            since: now,
            until: now + HOLD,
            landed: None,
            k: 0.0,
            kind: (crate::plan::mix(seed) % 4) as u8,
            knock: None,
        }
    }
    /// something hit the end of its way: it swings like a toy on a hook, to `side` first
    pub fn knock(&mut self, now: f64, side: f32) {
        // a knock while it still swings is lost: begun anew, the swing would jump back to the middle in one picture
        if self.knock.is_some_and(|(t, _)| now >= t && now - t < KNOCK as f64) {
            return;
        }
        self.knock = Some((now, if side < 0.0 { -1.0 } else { 1.0 }));
    }
    /// asked again: it stays up; one that was let go begins anew
    pub fn again(&mut self, now: f64) {
        if self.landed.take().is_some() || now > self.until {
            self.since = now;
        }
        self.until = now + HOLD;
    }
    pub fn land(&mut self, now: f64) {
        if self.landed.is_none() && now <= self.until {
            self.landed = Some(now);
        }
    }
    /// something else was asked of it: it is let go at once
    pub fn stop(&mut self, now: f64) {
        self.landed = None;
        self.until = self.until.min(now);
    }
    /// is there nothing left of it
    pub fn over(&self, now: f64) -> bool {
        match self.landed {
            Some(t) => now - t > (FALL + RELIEF) as f64,
            None => now > self.until && self.k < 0.002,
        }
    }
    /// in the air, so it is drawn as often as the window is
    pub fn moves(&self, now: f64) -> bool {
        match self.landed {
            Some(t) => now - t < (FALL + BEND) as f64,
            None => !self.over(now),
        }
    }
    pub fn held(&mut self, now: f64, dt: f64) -> Held {
        let land = self.landed.map_or(-1.0, |t| (now - t) as f32);
        let up = if self.landed.is_some() {
            land < FALL - 0.06
        } else {
            now <= self.until
        };
        let s = if up { 0.14 } else { 0.06 };
        self.k += (up as u8 as f32 - self.k) * (1.0 - (-dt / s).exp()) as f32;
        Held {
            k: self.k,
            t: (now - self.since) as f32,
            land,
            kind: self.kind,
            bend: 1.0,
            swing: self.knock.map_or(0.0, |(t, side)| swing(now - t, side)),
        }
    }
    /// Faces to wear, the first one the figure has. Empty = its own.
    pub fn face(&self, now: f64) -> &'static [&'static str] {
        const WOW: &[&str] = &["surprised", "oh"];
        const GLAD: &[&str] = &["happy", "relaxed"];
        const GRIN: &[&str] = &["grin", "happy"];
        const LAUGH: &[&str] = &["laugh", "grin", "happy"];
        const AFRAID: &[&str] = &["sad", "oh"];
        const YELL: &[&str] = &["aa", "oh", "surprised"];
        const OWN: &[&str] = &[];
        if let Some(t) = self.landed {
            let t = (now - t) as f32;
            return match t {
                t if t < FALL => [YELL, GRIN, YELL, WOW][self.kind as usize & 3],
                t if t < FALL + 0.3 => WOW,
                t if t < FALL + RELIEF => GLAD,
                _ => OWN,
            };
        }
        if now > self.until {
            return OWN;
        }
        let t = (now - self.since) as f32;
        if t < 0.95 {
            return WOW;
        }
        let row: [&'static [&'static str]; 6] = match self.kind {
            0 => [YELL, AFRAID, WOW, OWN, AFRAID, GLAD],
            1 => [GLAD, GRIN, OWN, WOW, LAUGH, GLAD],
            2 => [GRIN, LAUGH, GLAD, OWN, WOW, GRIN],
            _ => [OWN, WOW, AFRAID, GLAD, OWN, GRIN],
        };
        row[((t - 0.95) / 1.15) as usize % row.len()]
    }
}

fn soft(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// A damped swing, `side` first: a pendulum of 0.7 s that goes out (to 0.68), back (to 0.31) and
/// out again a little before it is still.
pub fn swing(t: f64, side: f32) -> f32 {
    if t <= 0.0 || t >= KNOCK as f64 {
        return 0.0;
    }
    let t = t as f32;
    side * (-t / 0.45).exp() * (TAU * t / 0.7).sin() * (1.0 - soft((t - 0.6) / 0.4))
}

/// Up and down again within `len` seconds, quicker up than down.
fn jolt(t: f32, len: f32) -> f32 {
    if t <= 0.0 || t >= len {
        return 0.0;
    }
    let x = t / len;
    if x < 0.22 {
        soft(x / 0.22)
    } else {
        1.0 - soft((x - 0.22) / 0.78)
    }
}

/// The bones of it.
pub struct Bones {
    hips: usize,
    spine: usize,
    chest: usize,
    head: usize,
    /// left, right
    shoulder: [usize; 2],
    arm: [usize; 2],
    fore: [usize; 2],
    hand: [usize; 2],
    thigh: [usize; 2],
    shin: [usize; 2],
    foot: [usize; 2],
    /// hips to soles, in the file's own size
    leg: f32,
}

impl Bones {
    pub fn new(m: &Model) -> Bones {
        let h = |k: &str| m.human.get(k).copied().unwrap_or(NONE);
        let two = |k: &str| [h(&format!("left{k}")), h(&format!("right{k}"))];
        let reach = |i: usize| {
            if i == NONE {
                0.0
            } else {
                m.nodes[i].t.length()
            }
        };
        let (shin, foot) = (two("LowerLeg"), two("Foot"));
        Bones {
            hips: h("hips"),
            spine: h("spine"),
            chest: h("chest"),
            head: h("head"),
            shoulder: two("Shoulder"),
            arm: two("UpperArm"),
            fore: two("LowerArm"),
            hand: two("Hand"),
            thigh: two("UpperLeg"),
            leg: reach(shin[0]) + reach(foot[0]),
            shin,
            foot,
        }
    }

    /// Moves a pose into the air, or into the knees. Angles are degrees from the rest pose (arms to
    /// the sides, legs straight): x nods to the front, y turns to the left, z leans to the right.
    pub fn pose(&self, rig: &Rig, m: &Model, p: &mut Pose, h: Held) {
        if h.k > 0.001 {
            self.air(rig, m, p, h);
        }
        let on = h.land - FALL;
        if h.land >= 0.0 && on > -0.05 {
            let b = jolt(on + 0.05, BEND + 0.05) * h.bend;
            if b > 0.0 {
                self.knees(rig, p, b);
            }
        }
    }

    fn air(&self, rig: &Rig, m: &Model, p: &mut Pose, h: Held) {
        let t = h.t;
        let w = |seconds: f32, off: f32| (TAU * (t / seconds + off)).sin();
        // startled first: the arms fly up, the knees come up; then it finds its way of floating
        let shock = jolt(t - 0.05, 0.95);
        // let go: everything flies up once more while it falls
        let fall = if h.land >= 0.0 {
            soft(h.land / 0.18)
        } else {
            0.0
        };
        let k = h.k;
        let to = |p: &mut Pose, i: usize, x: f32, y: f32, z: f32| {
            if i != NONE {
                let q = turn(x, y, z);
                let w = rig.rest_of(i);
                let aim = m.nodes[i].r * (w.inverse() * q * w);
                let aim = if p.r[i].dot(aim) < 0.0 { -aim } else { aim };
                p.r[i] = (p.r[i] * (1.0 - k) + aim * k).normalize();
            }
        };
        // the same on the other side: what turns or leans goes the other way
        let both = |p: &mut Pose, i: [usize; 2], s: usize, x: f32, y: f32, z: f32| {
            let m = if s == 0 { 1.0 } else { -1.0 };
            to(p, i[s], x, y * m, z * m);
        };
        let lively = match h.kind {
            0 => 1.0,
            1 => 0.35,
            2 => 0.75,
            _ => 0.55,
        };
        // the whole body sways under what holds it, and turns a little from side to side
        to(
            p,
            self.hips,
            -5.0 + 4.0 * w(3.1, 0.2) - 6.0 * shock,
            9.0 * w(5.3, 0.0) + 4.0 * h.swing,
            3.0 * w(3.7, 0.4) + 12.0 * h.swing,
        );
        to(
            p,
            self.spine,
            3.0 * w(2.6, 0.1) - 4.0 * shock,
            4.0 * w(4.1, 0.3),
            3.0 * w(3.3, 0.6),
        );
        to(
            p,
            self.chest,
            -5.0 - 2.0 * w(2.6, 0.3) - 5.0 * shock,
            0.0,
            2.0 * w(3.9, 0.1),
        );
        to(
            p,
            self.head,
            4.0 * w(2.9, 0.5) - 6.0 * shock,
            8.0 * w(4.7, 0.2),
            4.0 * w(3.5, 0.7),
        );
        for s in 0..2 {
            let off = s as f32 * 0.5;
            // x: forward, z: up from straight out
            let (x, y, z, bend, knee, hip, toe) = match h.kind {
                // frightened: it rows with its arms and runs in the air
                0 => (
                    0.0,
                    -18.0 * w(0.75, off),
                    -8.0 + 26.0 * w(0.75, off + 0.2),
                    -28.0 - 14.0 * w(0.75, off + 0.4),
                    38.0 + 30.0 * w(0.8, off + 0.25),
                    -20.0 - 26.0 * w(0.8, off),
                    22.0,
                ),
                // it enjoys it: wide arms, legs that hang and drift
                1 => (
                    0.0,
                    -6.0 + 5.0 * w(3.4, off * 0.4),
                    2.0 + 11.0 * w(2.9, off * 0.3),
                    -14.0 - 6.0 * w(2.9, 0.25),
                    18.0 + 9.0 * w(2.7, off * 0.8),
                    -7.0 - 8.0 * w(2.7, off * 0.8 + 0.2),
                    34.0,
                ),
                // it tries to swim
                2 => (
                    0.0,
                    -38.0 - 34.0 * w(1.7, 0.0),
                    -14.0 + 14.0 * w(1.7, 0.3),
                    -22.0 - 18.0 * w(1.7, 0.1),
                    26.0 + 22.0 * w(0.95, off),
                    -14.0 - 18.0 * w(0.95, off + 0.25),
                    30.0,
                ),
                // it keeps its balance, knees up, arms out
                _ => (
                    0.0,
                    -16.0 + 9.0 * w(1.6, off),
                    -22.0 + 15.0 * w(1.35, off),
                    -30.0 - 10.0 * w(1.6, off + 0.2),
                    44.0 + 10.0 * w(1.9, off * 0.7),
                    -26.0 - 9.0 * w(1.9, off * 0.7 + 0.2),
                    18.0,
                ),
            };
            let flap = 16.0 * (TAU * (h.land.max(0.0) / 0.21 + off)).sin() * fall;
            let up = 30.0 * shock + 34.0 * fall + flap;
            both(p, self.shoulder, s, 0.0, 0.0, 6.0 * shock + 4.0 * fall);
            both(p, self.arm, s, x, y, z + up);
            both(p, self.fore, s, 0.0, bend, 10.0 + 16.0 * shock);
            both(
                p,
                self.hand,
                s,
                0.0,
                0.0,
                8.0 * w(1.3, off) * lively + 10.0 * shock,
            );
            both(
                p,
                self.thigh,
                s,
                hip - 22.0 * shock - 10.0 * fall,
                0.0,
                4.0 + 5.0 * fall,
            );
            both(
                p,
                self.shin,
                s,
                (knee + 26.0 * shock - 8.0 * fall).max(2.0),
                0.0,
                0.0,
            );
            both(
                p,
                self.foot,
                s,
                toe + 6.0 * w(1.8, off) - 14.0 * shock - 12.0 * fall,
                0.0,
                0.0,
            );
        }
    }

    /// It lands in its knees, leans forward and spreads its arms, and straightens up.
    fn knees(&self, rig: &Rig, p: &mut Pose, b: f32) {
        let a = 46.0 * b;
        for s in 0..2 {
            rig.turn(p, self.thigh[s], turn(-a, 0.0, 0.0));
            rig.turn(p, self.shin[s], turn(2.0 * a, 0.0, 0.0));
            rig.turn(p, self.foot[s], turn(-a, 0.0, 0.0));
            let m = if s == 0 { 1.0 } else { -1.0 };
            rig.turn(p, self.arm[s], turn(0.0, 0.0, 28.0 * b * m));
        }
        rig.turn(p, self.spine, turn(14.0 * b, 0.0, 0.0));
        rig.turn(p, self.chest, turn(8.0 * b, 0.0, 0.0));
        rig.turn(p, self.head, turn(-12.0 * b, 0.0, 0.0));
        if self.hips != NONE {
            let down = Vec3::NEG_Y * self.leg * (1.0 - a.to_radians().cos());
            p.t[self.hips] += rig.above(self.hips).inverse() * down;
        }
    }
}

fn turn(x: f32, y: f32, z: f32) -> Quat {
    Quat::from_euler(
        EulerRot::ZYX,
        z.to_radians(),
        y.to_radians(),
        x.to_radians(),
    )
}
