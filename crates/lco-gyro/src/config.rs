//! Settings of the engine. Mirrors the gyro fields of the lco-desktop layout `GyroCfg`.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Mouse,
    Stick,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Space {
    /// Yaw about the pad's own vertical axis; right for a pad held flat or in handhelds.
    Local,
    /// Yaw about the real vertical (found with gravity); right for a pad held at any tilt.
    #[default]
    Player,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub mode: Mode,
    pub space: Space,
    /// Mouse pixels per degree = `sens * 10`.
    pub sens: f32,
    /// Vertical sensitivity; `None` uses `sens`.
    pub sens_y: Option<f32>,
    /// Smoothing window in milliseconds, 0 = off.
    pub smoothing_ms: f32,
    /// Rates above this (deg/s) are not smoothed, those below half of it are fully smoothed.
    pub smooth_cutoff_dps: f32,
    pub invert_x: bool,
    pub invert_y: bool,
    /// Stick mode: the angular rate (deg/s) that gives full deflection.
    pub stick_max_dps: f32,
    /// Stick mode: the game's inner deadzone (0..1); any output above the noise floor starts at it.
    pub stick_deadzone: f32,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            mode: Mode::Mouse,
            space: Space::Player,
            sens: 1.0,
            sens_y: None,
            smoothing_ms: 0.0,
            smooth_cutoff_dps: 5.0,
            invert_x: false,
            invert_y: false,
            stick_max_dps: 180.0,
            stick_deadzone: 0.0,
        }
    }
}

impl Config {
    pub fn px_per_deg_x(&self) -> f32 {
        self.sens * 10.0
    }
    pub fn px_per_deg_y(&self) -> f32 {
        self.sens_y.unwrap_or(self.sens) * 10.0
    }
}
