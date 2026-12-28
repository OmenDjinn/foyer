//! The evdev side of the worker: ioctls, probing a node, reading its events.

use std::os::fd::{FromRawFd, OwnedFd, RawFd};

use super::pure::{
    AXES, Decoder, EV_ABS, EV_MSC, INPUT_PROP_ACCELEROMETER, MSC_TIMESTAMP, SensorCaps, is_motion,
    node_key, units,
};
use crate::evdev_ioctl::{
    EVIOCGID, eviocgabs, eviocgbit, eviocgname, eviocgphys, eviocgprop, eviocguniq,
};

fn ioctl_string(fd: RawFd, req: u64) -> String {
    let mut buf = [0u8; 256];
    // SAFETY: the buffer is as long as the length in the request (256 for all three strings)
    let n = unsafe { libc::ioctl(fd, req as _, buf.as_mut_ptr()) };
    if n < 0 {
        return String::new();
    }
    String::from_utf8_lossy(buf.split(|b| *b == 0).next().unwrap_or(&[])).into_owned()
}

/// What an open node is: its motion capabilities and identity, `None` when it is not a motion sensor.
fn probe_fd(fd: RawFd) -> Option<(SensorCaps, [i32; AXES], String, String)> {
    let mut props = [0u8; 4];
    // SAFETY: 4 bytes as asked
    if unsafe { libc::ioctl(fd, eviocgprop(4) as _, props.as_mut_ptr()) } < 0 {
        return None;
    }
    let mut caps = SensorCaps {
        accel_prop: props[INPUT_PROP_ACCELEROMETER / 8] & (1 << (INPUT_PROP_ACCELEROMETER % 8))
            != 0,
        ..Default::default()
    };
    if !caps.accel_prop {
        return None;
    }
    let mut abs = [0u8; 8];
    // SAFETY: 8 bytes as asked
    if unsafe { libc::ioctl(fd, eviocgbit(EV_ABS as u64, 8) as _, abs.as_mut_ptr()) } < 0 {
        return None;
    }
    caps.abs_mask = abs[0] & 0b11_1111;
    let mut msc = [0u8; 1];
    // SAFETY: 1 byte as asked
    if unsafe { libc::ioctl(fd, eviocgbit(EV_MSC as u64, 1) as _, msc.as_mut_ptr()) } >= 0 {
        caps.msc_timestamp = msc[0] & (1 << MSC_TIMESTAMP) != 0;
    }
    if !is_motion(&caps) {
        return None;
    }
    let mut first = [0i32; AXES];
    for a in 0..AXES {
        let mut info = [0i32; 6];
        // SAFETY: struct input_absinfo is six i32
        if unsafe { libc::ioctl(fd, eviocgabs(a as u64) as _, info.as_mut_ptr()) } >= 0 {
            first[a] = info[0];
            caps.res[a] = info[5];
        }
    }
    let mut id = [0u16; 4];
    // SAFETY: struct input_id is four u16
    if unsafe { libc::ioctl(fd, EVIOCGID as _, id.as_mut_ptr()) } < 0 {
        return None;
    }
    let key = node_key(
        id[1],
        id[2],
        &ioctl_string(fd, eviocguniq(256)),
        &ioctl_string(fd, eviocgphys(256)),
    );
    Some((caps, first, key, ioctl_string(fd, eviocgname(256))))
}

pub(super) struct Node {
    pub(super) fd: OwnedFd,
    pub(super) dev: String,
    pub(super) name: String,
    pub(super) base_key: String,
    /// The pad it belongs to.
    pub(super) key: Option<String>,
    pub(super) decoder: Decoder,
    pub(super) registered: bool,
}

/// Tries to open and probe one `/dev/input/eventN`: `Ok(None)` not a motion node, `Err(EACCES)` retry.
pub(super) fn open_node(dev: &str) -> Result<Option<Node>, std::io::Error> {
    let c = std::ffi::CString::new(dev).map_err(|_| std::io::ErrorKind::InvalidInput)?;
    // SAFETY: a valid C path; the fd is owned from here on
    let raw = unsafe {
        libc::open(
            c.as_ptr(),
            libc::O_RDONLY | libc::O_NONBLOCK | libc::O_CLOEXEC,
        )
    };
    if raw < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: raw is a fresh fd we own
    let fd = unsafe { OwnedFd::from_raw_fd(raw) };
    Ok(probe_fd(raw).map(|(caps, first, key, name)| {
        let u = units(caps.res);
        if u.fallback {
            tracing::info!(
                "gyro: {dev} ({name}) reports no resolution, using the hid-playstation units"
            );
        }
        Node {
            fd,
            dev: dev.to_owned(),
            name,
            base_key: key,
            key: None,
            decoder: Decoder::new(u, first),
            registered: false,
        }
    }))
}

/// Reads and drops what is queued.
pub(super) fn drain(fd: RawFd) {
    let mut buf = [0u8; 24 * 64];
    // SAFETY: the buffer is valid for its length
    while unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) } > 0 {}
}
