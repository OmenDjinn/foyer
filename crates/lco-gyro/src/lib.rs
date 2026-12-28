//! Pure gyro maths for lutris-console: no I/O, no threads.
//!
//! Input is one motion sample of a pad in the Linux hid-playstation frame (see `motion.rs`):
//! gyro in deg/s (ABS_RX pitch, ABS_RY yaw, ABS_RZ roll), accel in g (ABS_X/Y/Z), `dt` in seconds.
//! Output is a mouse delta in whole pixels (`sens * 10` px per degree, sub-pixels carried) or a stick
//! vector in -1..1 (x right, y down). The bias is always tracked; nothing is output until the first
//! still moment gave a bias (`calibrating()`), at most 3 s (then the quietest block is taken).
//!
//! Derived in part from GamepadMotionHelpers and JoyShockMapper (MIT), see NOTICE.md.

pub mod config;
pub mod motion;
pub mod mouse;
pub mod smooth;
pub mod stick;
pub mod vec;

pub use config::{Config, Mode, Space};

use motion::{BiasEstimator, Gravity};
use mouse::MouseAccum;
use smooth::Smoother;
use vec::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Sample {
    pub gyro_dps: [f32; 3],
    pub accel_g: [f32; 3],
    pub dt: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Out {
    /// The sample was unusable (NaN or infinite).
    None,
    Mouse {
        dx: i32,
        dy: i32,
    },
    Stick {
        x: f32,
        y: f32,
    },
}

/// Longest `dt` that counts as one continuous step.
pub const MAX_DT: f32 = 0.05;

#[derive(Clone, Debug)]
pub struct Engine {
    cfg: Config,
    bias: BiasEstimator,
    gravity: Gravity,
    smoother: Smoother,
    accum: MouseAccum,
}

impl Engine {
    pub fn new(cfg: Config) -> Engine {
        Engine {
            cfg,
            bias: BiasEstimator::default(),
            gravity: Gravity::default(),
            smoother: Smoother::new(),
            accum: MouseAccum::new(),
        }
    }

    pub fn set_config(&mut self, cfg: Config) {
        if cfg.mode != self.cfg.mode {
            self.accum.reset();
        }
        self.cfg = cfg;
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    /// True while no still moment has given a bias yet (output is zero then).
    pub fn calibrating(&self) -> bool {
        self.bias.calibrating()
    }

    pub fn bias(&self) -> [f32; 3] {
        self.bias.bias().to_array()
    }

    /// Forget everything (bias, gravity, smoothing, sub-pixel carry).
    pub fn reset(&mut self) {
        *self = Engine::new(self.cfg.clone());
    }

    fn zero(&self) -> Out {
        match self.cfg.mode {
            Mode::Mouse => Out::Mouse { dx: 0, dy: 0 },
            Mode::Stick => Out::Stick { x: 0.0, y: 0.0 },
        }
    }

    pub fn feed(&mut self, s: Sample) -> Out {
        let finite = s
            .gyro_dps
            .iter()
            .chain(s.accel_g.iter())
            .all(|v| v.is_finite())
            && s.dt.is_finite();
        if !finite {
            return Out::None;
        }
        if s.dt <= 0.0 || s.dt > MAX_DT {
            return self.zero();
        }
        let raw = Vec3::from_array(s.gyro_dps);
        let accel = Vec3::from_array(s.accel_g);
        self.bias.push(raw, accel, s.dt);
        let gyro = raw - self.bias.bias();
        self.gravity.update(gyro, accel, s.dt);
        if self.bias.calibrating() {
            return self.zero();
        }
        let (mut x, mut y) = match self.cfg.space {
            Space::Local => motion::local_rate(gyro),
            Space::Player => motion::player_rate(gyro, self.gravity.direction()),
        };
        if self.cfg.invert_x {
            x = -x;
        }
        if self.cfg.invert_y {
            y = -y;
        }
        let (x, y) = self.smoother.push(
            x,
            y,
            s.dt,
            self.cfg.smoothing_ms / 1000.0,
            self.cfg.smooth_cutoff_dps,
        );
        match self.cfg.mode {
            Mode::Mouse => {
                let (dx, dy) = self.accum.add(
                    x * s.dt * self.cfg.px_per_deg_x(),
                    y * s.dt * self.cfg.px_per_deg_y(),
                );
                Out::Mouse { dx, dy }
            }
            Mode::Stick => {
                let (x, y) =
                    stick::stick_vector(x, y, self.cfg.stick_max_dps, self.cfg.stick_deadzone);
                Out::Stick { x, y }
            }
        }
    }
}
