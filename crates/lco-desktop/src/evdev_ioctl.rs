//! The request numbers of the evdev ioctls that the gyro worker and the overlay's pad reader use (`linux/input.h`).
//! SPDX-License-Identifier: GPL-3.0-only

/// `_IOC` for the evdev type `'E'`: direction (1 write, 2 read), request number, size of the argument.
const fn ioc(dir: u64, nr: u64, size: u64) -> u64 {
    (dir << 30) | (size << 16) | ((b'E' as u64) << 8) | nr
}

/// Grab (1) or release (0) the device for this reader: an int by value.
pub const EVIOCGRAB: u64 = ioc(1, 0x90, 4);
/// `struct input_id`: bustype, vendor, product, version (four u16).
pub const EVIOCGID: u64 = ioc(2, 0x02, 8);
/// The device's name, into a buffer of `len` bytes.
pub const fn eviocgname(len: u64) -> u64 {
    ioc(2, 0x06, len)
}
/// The device's physical path, into a buffer of `len` bytes.
pub const fn eviocgphys(len: u64) -> u64 {
    ioc(2, 0x07, len)
}
/// The device's unique name, into a buffer of `len` bytes.
pub const fn eviocguniq(len: u64) -> u64 {
    ioc(2, 0x08, len)
}
/// The device's properties (`INPUT_PROP_*`) as a bit field of `len` bytes.
pub const fn eviocgprop(len: u64) -> u64 {
    ioc(2, 0x09, len)
}
/// The keys that are held now, as a bit field of `len` bytes.
pub const fn eviocgkey(len: u64) -> u64 {
    ioc(2, 0x18, len)
}
/// The codes of the event type `ev` that the device has, as a bit field of `len` bytes.
pub const fn eviocgbit(ev: u64, len: u64) -> u64 {
    ioc(2, 0x20 + ev, len)
}
/// The `struct input_absinfo` (24 bytes) of the absolute axis `abs`.
pub const fn eviocgabs(abs: u64) -> u64 {
    ioc(2, 0x40 + abs, 24)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers the kernel headers give on 64 bit Linux (what `evtest` sends).
    #[test]
    fn the_requests_are_the_ones_of_the_kernel() {
        assert_eq!(EVIOCGID, 0x8008_4502);
        assert_eq!(EVIOCGRAB, 0x4004_4590);
        assert_eq!(eviocgname(256), 0x8100_4506);
        assert_eq!(eviocgprop(4), 0x8004_4509);
        assert_eq!(eviocgkey(96), 0x8060_4518);
        assert_eq!(eviocgbit(3, 8), 0x8008_4523);
        assert_eq!(eviocgabs(0), 0x8018_4540);
    }
}
