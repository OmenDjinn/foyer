// Derived from GamepadMotionHelpers (MIT) and JoyShockMapper (MIT), see NOTICE.md
//! Bias by stillness, gravity tracking and the mapping of the three gyro axes to a 2D rate.
//!
//! Frame (the Linux hid-playstation / DualShock frame, which is also the frame of GamepadMotionHelpers):
//! gyro `[0]` = ABS_RX = pitch (about the left-right axis), `[1]` = ABS_RY = yaw (about the pad's vertical axis),
//! `[2]` = ABS_RZ = roll. Accel is ABS_X/Y/Z in g and reads the reaction to gravity: a pad lying flat reads
//! about `(0, +1, 0)`. The kernel passes the pad's own frame through unchanged (no sign flips in
//! hid-playstation), so no per-axis swap is needed for DualShock 4 / DualSense; other pad families
//! need a table that maps them into this frame before they reach the engine.
//!
//! Output rate: `x` positive = to the right, `y` positive = down (screen and evdev convention).
//! Local: `x = -yaw`, `y = -pitch`. Player: the yaw is the rotation about the real vertical, found with gravity.

use crate::vec::Vec3;

const BLOCK_S: f32 = 0.25;
const MIN_BLOCK_SAMPLES: u32 = 10;
/// A block is "still" when no gyro axis has a standard deviation above this (deg/s): real sensor noise
/// (0.1 to 0.5 deg/s) passes, a hand moving the pad does not ...
const STILL_GYRO_STD: f32 = 0.8;
/// ... and no gyro axis spans more than this peak to peak (a loose cap against slow steady turns; Gaussian
/// noise of 0.5 deg/s over 0.25 s spans about 2.5) ...
const STILL_GYRO_RANGE: f32 = 5.0;
/// ... and no accel axis by more than this (g).
const STILL_ACCEL_RANGE: f32 = 0.25;
/// A real bias is never larger than this (deg/s); a steady turn faster than that is not a bias.
const MAX_BIAS: f32 = 20.0;
/// After the first lock a still block must be this close to the bias (deg/s) to count.
const MAX_JUMP: f32 = 1.5;
const GIVE_UP_S: f32 = 3.0;
/// Later still blocks are averaged in with the weight of their samples, up to this many samples of history
/// (about 8 s at 250 Hz), so the bias keeps getting more precise while still staying able to follow thermal drift.
const MAX_WEIGHT: f32 = 2000.0;

/// Estimates the gyro zero offset from blocks of 0.25 s in which the pad did not move.
#[derive(Clone, Debug, Default)]
pub struct BiasEstimator {
    bias: Vec3,
    locked: bool,
    elapsed: f32,
    weight: f32,
    n: u32,
    t: f32,
    first: Vec3,
    sum: Vec3,
    sumsq: Vec3,
    gmin: Vec3,
    gmax: Vec3,
    amin: Vec3,
    amax: Vec3,
    /// The quietest block so far (score = largest axis std, mean, samples): the fallback when none passes.
    best: Option<(f32, Vec3, u32)>,
}

fn min3(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z))
}
fn max3(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z))
}
fn range_ok(lo: Vec3, hi: Vec3, limit: f32) -> bool {
    hi.x - lo.x <= limit && hi.y - lo.y <= limit && hi.z - lo.z <= limit
}

impl BiasEstimator {
    pub fn bias(&self) -> Vec3 {
        self.bias
    }
    /// True until the first still block was found (or 3 s passed: then the quietest block is taken).
    pub fn calibrating(&self) -> bool {
        !self.locked && self.elapsed < GIVE_UP_S
    }
    fn lock(&mut self, mean: Vec3, n: u32) {
        if self.locked {
            let w = n as f32;
            self.bias = self.bias + (mean - self.bias).scale(w / (self.weight + w));
            self.weight = (self.weight + w).min(MAX_WEIGHT);
        } else {
            self.bias = mean;
            self.weight = n as f32;
            self.locked = true;
        }
    }
    pub fn push(&mut self, gyro: Vec3, accel: Vec3, dt: f32) {
        self.elapsed += dt;
        if self.n == 0 {
            self.first = gyro;
            self.sum = Vec3::ZERO;
            self.sumsq = Vec3::ZERO;
            self.gmin = gyro;
            self.gmax = gyro;
            self.amin = accel;
            self.amax = accel;
            self.t = 0.0;
        }
        self.n += 1;
        self.t += dt;
        let d = gyro - self.first;
        self.sum = self.sum + d;
        self.sumsq = self.sumsq + Vec3::new(d.x * d.x, d.y * d.y, d.z * d.z);
        self.gmin = min3(self.gmin, gyro);
        self.gmax = max3(self.gmax, gyro);
        self.amin = min3(self.amin, accel);
        self.amax = max3(self.amax, accel);
        if self.t < BLOCK_S {
            return;
        }
        let n = self.n;
        self.n = 0;
        if n < MIN_BLOCK_SAMPLES {
            return;
        }
        let nf = n as f32;
        let dm = self.sum.scale(1.0 / nf);
        let mean = self.first + dm;
        let var = |sq: f32, m: f32| (sq / nf - m * m).max(0.0);
        let std = var(self.sumsq.x, dm.x)
            .max(var(self.sumsq.y, dm.y))
            .max(var(self.sumsq.z, dm.z))
            .sqrt();
        let usable = range_ok(self.amin, self.amax, STILL_ACCEL_RANGE)
            && mean.x.abs() <= MAX_BIAS
            && mean.y.abs() <= MAX_BIAS
            && mean.z.abs() <= MAX_BIAS
            // once a bias is known a still block may only nudge it: a steady slow turn is not a new bias
            && (!self.locked || (mean - self.bias).length() <= MAX_JUMP);
        let still =
            usable && std <= STILL_GYRO_STD && range_ok(self.gmin, self.gmax, STILL_GYRO_RANGE);
        if still {
            self.lock(mean, n);
        } else if usable && !self.locked && self.best.map_or(true, |b| std < b.0) {
            self.best = Some((std, mean, n));
        }
        if !self.locked && self.elapsed >= GIVE_UP_S {
            // nothing was quiet enough: the quietest block is still a better zero than none
            if let Some((_, mean, n)) = self.best {
                self.lock(mean, n);
            }
        }
    }
}

/// Gravity direction in the pad's frame, kept by turning it with the gyro and pulling it to the accel.
#[derive(Clone, Debug, Default)]
pub struct Gravity {
    grav: Vec3,
    smooth_accel: Vec3,
    shakiness: f32,
    init: bool,
}

const SHAKY_HALF_TIME: f32 = 0.25;
const SHAKY_MIN: f32 = 0.01;
const SHAKY_MAX: f32 = 0.4;
const STILL_SPEED: f32 = 1.0;
const SHAKY_SPEED: f32 = 0.1;
const GYRO_FACTOR: f32 = 0.1;
const GYRO_MIN_THR: f32 = 0.05;
const GYRO_MAX_THR: f32 = 0.25;
const MIN_SPEED: f32 = 0.01;

impl Gravity {
    /// Unit vector pointing down in the pad's frame, or zero before the first accel sample.
    pub fn direction(&self) -> Vec3 {
        self.grav.normalized()
    }
    /// `gyro` calibrated deg/s, `accel` in g.
    pub fn update(&mut self, gyro: Vec3, accel: Vec3, dt: f32) {
        let angle = gyro.length().to_radians() * dt;
        // the pad turns by `angle`, so a world-fixed vector turns the other way in the pad's frame
        let inv = |v: Vec3| v.rotated(gyro, -angle);
        let mag = accel.length();
        if mag <= 0.0 || !mag.is_finite() {
            self.grav = inv(self.grav);
            return;
        }
        let accel_norm = accel.scale(1.0 / mag);
        if !self.init {
            // deviation from GamepadMotionHelpers (which starts at zero and walks): start at the first reading
            self.init = true;
            self.grav = accel_norm.scale(-1.0);
            self.smooth_accel = accel;
            self.shakiness = 0.0;
            return;
        }
        self.smooth_accel = inv(self.smooth_accel);
        let smooth = (-dt / SHAKY_HALF_TIME).exp2();
        self.shakiness = (self.shakiness * smooth).max((accel - self.smooth_accel).length());
        self.smooth_accel = accel + (self.smooth_accel - accel).scale(smooth);

        self.grav = inv(self.grav);
        let to_accel = accel_norm.scale(-1.0) - self.grav;
        let dir = to_accel.normalized();
        let mut speed = STILL_SPEED
            + (SHAKY_SPEED - STILL_SPEED)
                * ((self.shakiness - SHAKY_MIN) / (SHAKY_MAX - SHAKY_MIN)).clamp(0.0, 1.0);
        let limit = (gyro.length().to_radians() * GYRO_FACTOR).max(MIN_SPEED);
        if speed > limit {
            let close = ((to_accel.length() - GYRO_MIN_THR) / (GYRO_MAX_THR - GYRO_MIN_THR))
                .clamp(0.0, 1.0);
            speed = limit + (speed - limit) * close;
        }
        let step = dir.scale(speed * dt);
        if step.length_squared() < to_accel.length_squared() {
            self.grav = self.grav + step;
        } else {
            self.grav = accel_norm.scale(-1.0);
        }
    }
}

/// Player space yaw (deg/s about the real vertical, positive = counter-clockwise seen from above),
/// from the calibrated gyro and the unit gravity vector. `relax` as in GamepadMotionHelpers (1.41 = 45 deg buffer).
pub fn player_yaw(gyro: Vec3, grav: Vec3, relax: f32) -> f32 {
    let world = -(grav.y * gyro.y + grav.z * gyro.z);
    let sign = if world < 0.0 { -1.0 } else { 1.0 };
    sign * (world.abs() * relax).min((gyro.y * gyro.y + gyro.z * gyro.z).sqrt())
}

pub const PLAYER_RELAX: f32 = 1.41;

/// Local space: the pad's own yaw and pitch axes (JoyShockMapper's default mapping). Result x right, y down.
pub fn local_rate(gyro: Vec3) -> (f32, f32) {
    (-gyro.y, -gyro.x)
}

/// Player space. Falls back to local space while gravity is unknown.
pub fn player_rate(gyro: Vec3, grav: Vec3) -> (f32, f32) {
    if grav.length_squared() <= 0.0 {
        return local_rate(gyro);
    }
    (-player_yaw(gyro, grav, PLAYER_RELAX), -gyro.x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gravity_turns_against_the_pad() {
        let mut g = Gravity::default();
        g.update(Vec3::ZERO, Vec3::new(0.0, 1.0, 0.0), 0.004);
        // zero accel afterwards: only the gyro moves it. 90 deg about +X in 1 s, in 250 steps
        for _ in 0..250 {
            g.update(Vec3::new(90.0, 0.0, 0.0), Vec3::ZERO, 0.004);
        }
        let d = g.direction();
        assert!(d.y.abs() < 1e-3 && (d.z - 1.0).abs() < 1e-3, "{d:?}");
    }
}
