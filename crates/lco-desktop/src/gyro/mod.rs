//! The gyro worker: reads a pad's motion sensor straight from evdev, runs `lco_gyro::Engine` on it and
//! sends the result to the patched InputPlumber (`SetGyroGate`, `SetRightStickOffset`, `AddMouseMotion`
//! on the pad's CompositeDevice object).
//!
//! One OS thread (`lco-gyro`), started by [`start`] from the console. It sleeps on epoll over
//! * the motion nodes it listens to (only while a pad's gyro is wanted: a game in front, the overlay
//!   closed, the pad's resolved layout has `gyro.mode != Off`),
//! * an inotify watch on `/dev/input` (nodes come and go, ACLs change),
//! * an eventfd ([`wake`]) for config / ACTIVE changes (a 100 ms tick catches them anyway).
//!
//! Nodes are opened `O_RDONLY | O_NONBLOCK | O_CLOEXEC` and never grabbed. A motion node is the one with
//! `INPUT_PROP_ACCELEROMETER`, the six axes ABS_X..ABS_RZ and `MSC_TIMESTAMP` (hid-playstation, which
//! reports the timestamp in microseconds: `sensor_timestamp_us`). It belongs to the pad whose key
//! ([`crate::inputplumber::Pad::key`]) it has: vendor, product and unique id (else phys) are the same on
//! all nodes of one HID device.
//!
//! The pure parts (classification, units, dt, coalescing, pairing, activation, the state machine over a
//! [`GyroBus`]) are unit tested; the evdev and D-Bus ends are thin.
//!
//! Layout: `pure` (classification, units, decoding, coalescing, pairing), `bus` (the D-Bus side and the
//! per-pad state machine over it), `evdev` (ioctls and node reading), `worker` (the thread).
//!
//! The mouse pixels of the engine are whole numbers (it carries the sub-pixel fraction); they go to
//! InputPlumber as f64 and InputPlumber's own remainder stays zero. Nothing is carried twice.

mod bus;
mod evdev;
mod pure;
#[cfg(test)]
mod tests;
mod worker;

pub use bus::{Call, GyroBus};
pub use pure::{FALLBACK_ACCEL_RES, FALLBACK_GYRO_RES};
pub use worker::{start, wake};

use std::sync::Mutex;

/// What the worker found out; the Gyro page greys itself with it (no error is shown).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Status {
    /// The installed InputPlumber has the gyro methods: `Some(false)` = needs the patched one,
    /// `None` = not known yet (no pad with a motion sensor, or InputPlumber is not running).
    pub patched_ip: Option<bool>,
    /// Keys of the pads that have a motion sensor node we can read.
    pub motion_pads: Vec<String>,
    /// The last refusal of InputPlumber (polkit denied, ...), logged once as well.
    pub error: Option<String>,
}

static STATUS: Mutex<Status> = Mutex::new(Status {
    patched_ip: None,
    motion_pads: Vec::new(),
    error: None,
});

/// A copy of the worker's status.
pub fn status() -> Status {
    STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
