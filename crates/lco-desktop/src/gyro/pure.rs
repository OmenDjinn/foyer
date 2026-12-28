//! The pure helpers: evdev classification, units, dt, event decoding, coalescing, pairing, what is wanted.

use std::collections::HashMap;

use lco_gyro::{Config as EngineCfg, Mode as EngineMode, Sample, Space as EngineSpace};

use crate::inputplumber::{Pad, device_sort_key, pad_key};
use crate::layout::{Gate, GyroCfg, GyroMode, Layouts, Space};
use crate::layout_apply::Active;
use crate::layout_profile::ip_button;

/// evdev codes.
pub(super) const EV_SYN: u16 = 0;
pub(super) const EV_MSC: u16 = 4;
pub(super) const EV_ABS: u16 = 3;
pub(super) const SYN_REPORT: u16 = 0;
pub(super) const SYN_DROPPED: u16 = 3;
pub(super) const MSC_TIMESTAMP: u16 = 5;
pub(super) const INPUT_PROP_ACCELEROMETER: usize = 6;
/// ABS_X, ABS_Y, ABS_Z (accel), ABS_RX, ABS_RY, ABS_RZ (gyro) are codes 0..=5.
pub(super) const AXES: usize = 6;

/// Gyro counts per degree/second and accel counts per g when the node reports no resolution
/// (hid-playstation's own values).
/// Counts per degree/second of the gyro.
pub const FALLBACK_GYRO_RES: f32 = 1024.0;
/// Counts per g of the accelerometer.
pub const FALLBACK_ACCEL_RES: f32 = 8192.0;

/// What `classify` needs to know of an evdev node.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SensorCaps {
    pub accel_prop: bool,
    /// Bit n set: ABS code n exists (n < 8).
    pub abs_mask: u8,
    pub msc_timestamp: bool,
    /// EVIOCGABS resolution of ABS_X..ABS_RZ.
    pub res: [i32; AXES],
}

/// A motion sensor: accelerometer property, all six axes, a microsecond timestamp.
pub(crate) fn is_motion(c: &SensorCaps) -> bool {
    c.accel_prop && c.abs_mask & 0b11_1111 == 0b11_1111 && c.msc_timestamp
}

/// Counts per unit of the six axes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Units {
    pub accel: [f32; 3],
    pub gyro: [f32; 3],
    /// A fallback constant was used for at least one axis (logged once).
    pub fallback: bool,
}

/// Counts per g / per deg/s from the EVIOCGABS resolutions (units per g and per deg/s, as the kernel
/// documents for accelerometer nodes); a resolution of 0 (or less) falls back to the hid-playstation values.
pub(crate) fn units(res: [i32; AXES]) -> Units {
    let mut fallback = false;
    let mut pick = |r: i32, fb: f32| {
        if r > 0 {
            r as f32
        } else {
            fallback = true;
            fb
        }
    };
    let accel = [
        pick(res[0], FALLBACK_ACCEL_RES),
        pick(res[1], FALLBACK_ACCEL_RES),
        pick(res[2], FALLBACK_ACCEL_RES),
    ];
    let gyro = [
        pick(res[3], FALLBACK_GYRO_RES),
        pick(res[4], FALLBACK_GYRO_RES),
        pick(res[5], FALLBACK_GYRO_RES),
    ];
    Units {
        accel,
        gyro,
        fallback,
    }
}

/// Seconds between two MSC_TIMESTAMP values (microseconds, a u32 that wraps).
pub(crate) fn dt_seconds(prev: u32, now: u32) -> f32 {
    now.wrapping_sub(prev) as f32 / 1_000_000.0
}

/// Turns the events of one motion node into [`Sample`]s.
#[derive(Debug, Clone)]
pub(crate) struct Decoder {
    abs: [i32; AXES],
    units: Units,
    /// MSC_TIMESTAMP seen in the report being built.
    cur_ts: Option<u32>,
    /// The timestamp of the last report.
    prev_ts: Option<u32>,
}

impl Decoder {
    pub fn new(units: Units, abs: [i32; AXES]) -> Decoder {
        Decoder {
            abs,
            units,
            cur_ts: None,
            prev_ts: None,
        }
    }

    /// Forget the timestamp (after a pause or SYN_DROPPED): the next report only restarts the clock.
    pub fn restart(&mut self) {
        self.cur_ts = None;
        self.prev_ts = None;
    }

    /// One event; a sample at the end of a report that had a timestamp and a previous report.
    pub fn event(&mut self, ty: u16, code: u16, value: i32) -> Option<Sample> {
        match ty {
            EV_ABS if (code as usize) < AXES => self.abs[code as usize] = value,
            EV_MSC if code == MSC_TIMESTAMP => self.cur_ts = Some(value as u32),
            EV_SYN if code == SYN_DROPPED => self.restart(),
            EV_SYN if code == SYN_REPORT => {
                let ts = self.cur_ts.take()?;
                let prev = self.prev_ts.replace(ts)?;
                let a = &self.abs;
                let u = &self.units;
                return Some(Sample {
                    accel_g: [
                        a[0] as f32 / u.accel[0],
                        a[1] as f32 / u.accel[1],
                        a[2] as f32 / u.accel[2],
                    ],
                    gyro_dps: [
                        a[3] as f32 / u.gyro[0],
                        a[4] as f32 / u.gyro[1],
                        a[5] as f32 / u.gyro[2],
                    ],
                    dt: dt_seconds(prev, ts),
                });
            }
            _ => {}
        }
        None
    }
}

/// At most this often (125 Hz).
pub(crate) const MIN_GAP: f64 = 0.008;
/// InputPlumber zeroes a stick offset not refreshed for 250 ms; a steady one is resent this often.
pub(crate) const KEEPALIVE: f64 = 0.1;
/// A stick offset is sent when a component changed by more than this.
pub(crate) const STICK_EPS: f32 = 0.002;
/// IP's translated RightStick has the evdev sign (down positive), as the engine's `y`. Unverified live:
/// flip here if the pointer-free stick moves the wrong way.
pub(crate) const STICK_Y_SIGN: f64 = 1.0;

/// Decides what of the engine's output goes out and when.
#[derive(Debug, Clone)]
pub(crate) struct Coalescer {
    last_t: f64,
    sent: (f32, f32),
    mouse: (i64, i64),
}

impl Default for Coalescer {
    fn default() -> Self {
        Coalescer {
            last_t: f64::NEG_INFINITY,
            sent: (0.0, 0.0),
            mouse: (0, 0),
        }
    }
}

impl Coalescer {
    /// A stick offset at time `t`: sent when it went to zero (at once), changed by more than
    /// [`STICK_EPS`] (at most every [`MIN_GAP`]) or is the same but [`KEEPALIVE`] old.
    pub fn stick(&mut self, t: f64, x: f32, y: f32) -> Option<(f32, f32)> {
        let zero = x == 0.0 && y == 0.0;
        if zero {
            return (self.sent != (0.0, 0.0)).then(|| self.take_stick(t, 0.0, 0.0));
        }
        if t - self.last_t < MIN_GAP {
            return None;
        }
        let changed = (x - self.sent.0).abs() > STICK_EPS || (y - self.sent.1).abs() > STICK_EPS;
        (changed || t - self.last_t >= KEEPALIVE).then(|| self.take_stick(t, x, y))
    }

    fn take_stick(&mut self, t: f64, x: f32, y: f32) -> (f32, f32) {
        self.last_t = t;
        self.sent = (x, y);
        (x, y)
    }

    /// Whole mouse pixels at time `t`: collected, sent when [`MIN_GAP`] passed since the last send.
    pub fn mouse(&mut self, t: f64, dx: i64, dy: i64) -> Option<(i64, i64)> {
        self.mouse.0 += dx;
        self.mouse.1 += dy;
        if self.mouse == (0, 0) || t - self.last_t < MIN_GAP {
            return None;
        }
        self.last_t = t;
        Some(std::mem::take(&mut self.mouse))
    }

    /// The stick offset to zero when one is out (resets the mouse carry too).
    pub fn zero(&mut self) -> Option<(f32, f32)> {
        self.mouse = (0, 0);
        let had = self.sent != (0.0, 0.0);
        self.sent = (0.0, 0.0);
        had.then_some((0.0, 0.0))
    }

    #[cfg(test)]
    pub fn offset_out(&self) -> bool {
        self.sent != (0.0, 0.0)
    }
}

/// The key a motion node would have as a pad: the same function as `Pad::key`.
pub(crate) fn node_key(vendor: u16, product: u16, uniq: &str, phys: &str) -> String {
    pad_key(
        &format!("{vendor:04x}"),
        &format!("{product:04x}"),
        uniq,
        phys,
    )
}

/// "vvvv:pppp@id" with a trailing "/inputN" of the id cut off (the fallback match).
pub(super) fn without_input_suffix(key: &str) -> &str {
    if let Some(i) = key.rfind("/input")
        && key[i + 6..].chars().all(|c| c.is_ascii_digit())
    {
        return &key[..i];
    }
    key
}

/// Which pad each motion node belongs to: (device path, base key) of the nodes against the pads.
/// Nodes with equal keys are numbered in the natural order of their device paths and get "#2", "#3" like
/// `assemble` numbers the pads. A node whose exact key matches nothing is tried again with the trailing
/// "/inputN" of the phys cut off on both sides, when that gives exactly one pad. Returns device -> pad key.
pub(crate) fn pair(nodes: &[(String, String)], pads: &[Pad]) -> HashMap<String, String> {
    let mut by_key: HashMap<&str, Vec<&str>> = HashMap::new();
    for (dev, key) in nodes {
        by_key.entry(key.as_str()).or_default().push(dev.as_str());
    }
    let mut out = HashMap::new();
    for (base, mut devs) in by_key {
        devs.sort_by_key(|d| device_sort_key(d));
        for (n, dev) in devs.into_iter().enumerate() {
            let key = if n == 0 {
                base.to_owned()
            } else {
                format!("{base}#{}", n + 1)
            };
            if pads.iter().any(|p| p.key == key) {
                out.insert(dev.to_owned(), key);
                continue;
            }
            // fallback: the phys differs only in its /inputN
            let stem = without_input_suffix(&key);
            let hits: Vec<&Pad> = pads
                .iter()
                .filter(|p| without_input_suffix(&p.key) == stem)
                .collect();
            if let [only] = hits[..] {
                out.insert(dev.to_owned(), only.key.clone());
            }
        }
    }
    out
}

/// The gyro settings wanted on a pad now, or `None`: a game owns the pads (in front, overlay closed), the
/// pad's resolved layout has a gyro whose mode is not Off.
pub(crate) fn wanted(
    active: &Active,
    lay: &Layouts,
    pad_key: &str,
    slot: usize,
) -> Option<GyroCfg> {
    let game = active.wanted_game()?;
    let g = lay
        .resolve_slot(Some(game), slot as u32, pad_key)?
        .gyro
        .as_ref()?;
    (g.mode != GyroMode::Off).then(|| g.clone())
}

/// The engine's settings of a layout's gyro. `stick_max_dps` is the rotation for full deflection at
/// sensitivity 1, so a higher `sens` reaches it sooner.
pub(crate) fn engine_config(g: &GyroCfg) -> EngineCfg {
    let sens = if g.sens.is_finite() && g.sens > 0.0 {
        g.sens
    } else {
        1.0
    };
    EngineCfg {
        mode: match g.mode {
            GyroMode::Stick => EngineMode::Stick,
            _ => EngineMode::Mouse,
        },
        space: match g.space {
            Space::Local => EngineSpace::Local,
            Space::Player => EngineSpace::Player,
        },
        sens,
        sens_y: g.sens_y,
        smoothing_ms: g.smoothing_ms as f32,
        invert_x: g.invert_x,
        invert_y: g.invert_y,
        stick_max_dps: g.stick_max_dps / sens,
        stick_deadzone: g.stick_deadzone,
        ..EngineCfg::default()
    }
}

/// `SetGyroGate` arguments of a layout's gate: (mode, IP button name).
pub(crate) fn gate_args(g: &Gate) -> (u8, String) {
    match g {
        Gate::Always => (1, String::new()),
        Gate::Hold(b) => (2, ip_button(*b).to_owned()),
        Gate::Toggle(b) => (3, ip_button(*b).to_owned()),
    }
}

/// The gate that switches the gyro off.
pub(super) const GATE_OFF: (u8, &str) = (0, "");
