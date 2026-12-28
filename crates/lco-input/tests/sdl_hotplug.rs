//! A pad that SDL fails to open at its hotplug is picked up later (see `lco_input::rescan`).
//! Run with `cargo test -p lco-input --test sdl_hotplug -- --ignored`. Needs write access to
//! `/dev/uinput` (the `input` group or a uaccess ACL). Creates virtual pads named
//! "lco hotplug test A/B/C" (vendor 1209, test ids) for a few seconds and only ever moves C's
//! right stick (a console running on the same machine sees them too). The first test only
//! enumerates real pads; the second opens them read-only through SDL, as the console does.
//!
//! The kernel case it reproduces (measured on 2026-12-08 with a GameSir G7 Pro, which re-plugs
//! itself on the same `/dev/input/eventN` ~3 s after it is plugged in): while any process still
//! holds a file descriptor of the old device, opening the new device on the same node fails with
//! `ENODEV`. SDL tries once, 10 ms after udev's "add", and never again. Not every node does this:
//! on the test machine `event4` did and `event29` did not, so pad A is made first (it gets the
//! lowest free node) and each test checks the case was reproduced before it judges the reader.
use lco_input::PadEvent;
use lco_input::reader::{ReaderConfig, spawn_with};
use std::ffi::CString;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

const EV_KEY: u32 = 0x01;
const EV_ABS: u32 = 0x03;
const BUS_USB: u16 = 0x03;
const UI_SET_EVBIT: u64 = 0x4004_5564;
const UI_SET_KEYBIT: u64 = 0x4004_5565;
const UI_SET_ABSBIT: u64 = 0x4004_5567;
const UI_DEV_SETUP: u64 = 0x405c_5503;
const UI_ABS_SETUP: u64 = 0x401c_5504;
const UI_DEV_CREATE: u64 = 0x5501;
const UI_DEV_DESTROY: u64 = 0x5502;
const UI_GET_SYSNAME_64: u64 = (2 << 30) | (64 << 16) | (0x55 << 8) | 44;
/// South, east, north, west, TL, TR, select, start, mode, thumb L/R: SDL maps it on its own.
const KEYS: [u32; 11] = [
    0x130, 0x131, 0x133, 0x134, 0x136, 0x137, 0x13a, 0x13b, 0x13c, 0x13d, 0x13e,
];
/// X, Y, RX, RY (sticks), Z, RZ (triggers), HAT0X, HAT0Y (D-pad).
const AXES: [(u16, i32, i32); 8] = [
    (0x00, -32768, 32767),
    (0x01, -32768, 32767),
    (0x03, -32768, 32767),
    (0x04, -32768, 32767),
    (0x02, 0, 255),
    (0x05, 0, 255),
    (0x10, -1, 1),
    (0x11, -1, 1),
];

#[repr(C)]
struct UinputSetup {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
    name: [u8; 80],
    ff_effects_max: u32,
}

#[repr(C)]
struct AbsSetup {
    code: u16,
    value: i32,
    minimum: i32,
    maximum: i32,
    fuzz: i32,
    flat: i32,
    resolution: i32,
}

/// A virtual pad; destroyed on drop.
struct VPad {
    fd: i32,
    node: String,
}

fn ioctl(fd: i32, req: u64, arg: usize) {
    // SAFETY: plain uinput ioctls on a fd we own, with pointers to live, correctly sized structs
    let r = unsafe { libc::ioctl(fd, req as libc::Ioctl, arg) };
    assert!(
        r >= 0,
        "ioctl {req:#x}: {}",
        std::io::Error::last_os_error()
    );
}

impl VPad {
    fn create(name: &str, product: u16) -> VPad {
        let path = CString::new("/dev/uinput").unwrap();
        // SAFETY: open with a valid C string
        let fd = unsafe { libc::open(path.as_ptr(), libc::O_WRONLY | libc::O_NONBLOCK) };
        assert!(fd >= 0, "/dev/uinput: {}", std::io::Error::last_os_error());
        ioctl(fd, UI_SET_EVBIT, EV_KEY as usize);
        for k in KEYS {
            ioctl(fd, UI_SET_KEYBIT, k as usize);
        }
        ioctl(fd, UI_SET_EVBIT, EV_ABS as usize);
        for (code, min, max) in AXES {
            ioctl(fd, UI_SET_ABSBIT, code as usize);
            let abs = AbsSetup {
                code,
                value: 0,
                minimum: min,
                maximum: max,
                fuzz: 0,
                flat: 0,
                resolution: 0,
            };
            ioctl(fd, UI_ABS_SETUP, &abs as *const AbsSetup as usize);
        }
        let mut setup = UinputSetup {
            bustype: BUS_USB,
            vendor: 0x1209,
            product,
            version: 1,
            name: [0; 80],
            ff_effects_max: 0,
        };
        setup.name[..name.len()].copy_from_slice(name.as_bytes());
        ioctl(fd, UI_DEV_SETUP, &setup as *const UinputSetup as usize);
        ioctl(fd, UI_DEV_CREATE, 0);
        let mut buf = [0u8; 64];
        ioctl(fd, UI_GET_SYSNAME_64, buf.as_mut_ptr() as usize);
        let sys = String::from_utf8_lossy(&buf[..buf.iter().position(|b| *b == 0).unwrap_or(64)])
            .into_owned();
        let dir = format!("/sys/devices/virtual/input/{sys}");
        let t = Instant::now();
        let node = loop {
            let found = std::fs::read_dir(&dir).ok().and_then(|rd| {
                rd.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .find(|n| n.starts_with("event"))
            });
            if let Some(ev) = found {
                break format!("/dev/input/{ev}");
            }
            assert!(
                t.elapsed() < Duration::from_secs(3),
                "no event node for {sys}"
            );
            std::thread::sleep(Duration::from_millis(20));
        };
        VPad { fd, node }
    }
}

impl Drop for VPad {
    fn drop(&mut self) {
        // SAFETY: our own fd
        unsafe {
            libc::ioctl(self.fd, UI_DEV_DESTROY as libc::Ioctl, 0);
            libc::close(self.fd);
        }
    }
}

/// Wait for the first event matching `f`, collecting every event seen meanwhile into `seen`.
fn wait_for(
    rx: &Receiver<PadEvent>,
    seen: &mut Vec<PadEvent>,
    within: Duration,
    f: impl Fn(&PadEvent) -> bool,
) -> Option<Duration> {
    let t = Instant::now();
    while t.elapsed() < within {
        if let Ok(ev) = rx.recv_timeout(Duration::from_millis(20)) {
            let hit = f(&ev);
            seen.push(ev);
            if hit {
                return Some(t.elapsed());
            }
        }
    }
    None
}

/// The error opening `node` gives, once udev has set its permissions (`None`: it opens).
fn open_errno(node: &str) -> Option<i32> {
    let path = CString::new(node).unwrap();
    let t = Instant::now();
    loop {
        // SAFETY: open with a valid C string; closed right away
        let fd = unsafe { libc::open(path.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK) };
        if fd >= 0 {
            // SAFETY: our own fd
            unsafe { libc::close(fd) };
            return None;
        }
        let errno = std::io::Error::last_os_error().raw_os_error();
        if errno != Some(libc::EACCES) || t.elapsed() > Duration::from_secs(1) {
            return errno;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// SDL is one per process and the virtual pads share names: one test at a time.
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn added(name: &'static str) -> impl Fn(&PadEvent) -> bool {
    move |e| matches!(e, PadEvent::PadAdded { name: n, .. } if n == name)
}

#[test]
#[ignore = "creates virtual pads through /dev/uinput and runs the real SDL reader"]
fn a_pad_sdl_could_not_open_at_its_hotplug_is_picked_up_once_it_opens() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let (tx, rx) = mpsc::channel();
    let cfg = ReaderConfig {
        enumerate_only: true,
        ..ReaderConfig::default()
    };
    let h = spawn_with(cfg, tx).expect("SDL init");
    let mut seen = Vec::new();
    // the real pads attached now, then quiet
    wait_for(&rx, &mut seen, Duration::from_millis(800), |_| false);
    let before = seen.len();

    let a = VPad::create("lco hotplug test A", 0x7a01);
    assert!(
        wait_for(
            &rx,
            &mut seen,
            Duration::from_secs(5),
            added("lco hotplug test A")
        )
        .is_some(),
        "pad A was never announced: {seen:?}"
    );
    // let udev finish with A: a node held before that does not block its successor
    wait_for(&rx, &mut seen, Duration::from_millis(500), |_| false);
    // someone (Steam, another reader) still holds the old device when it goes away
    let node_a = CString::new(a.node.clone()).unwrap();
    // SAFETY: open with a valid C string; closed below
    let holder = unsafe { libc::open(node_a.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK) };
    assert!(
        holder >= 0,
        "{}: {}",
        a.node,
        std::io::Error::last_os_error()
    );
    let node = a.node.clone();
    drop(a);
    let b = VPad::create("lco hotplug test B", 0x7a02);
    assert_eq!(
        b.node, node,
        "pad B did not get pad A's node; the case is not reproduced"
    );
    assert_eq!(
        open_errno(&b.node),
        Some(libc::ENODEV),
        "pad B opens while pad A is held; the case is not reproduced"
    );
    // the new device does not open while the old one is held: SDL misses it
    let early = wait_for(
        &rx,
        &mut seen,
        Duration::from_millis(1500),
        added("lco hotplug test B"),
    );
    assert!(
        early.is_none(),
        "SDL opened pad B while the old device was still held"
    );
    // SAFETY: our own fd
    unsafe { libc::close(holder) };
    let late = wait_for(
        &rx,
        &mut seen,
        Duration::from_secs(8),
        added("lco hotplug test B"),
    );
    let got = late.is_some();
    drop(b);
    wait_for(&rx, &mut seen, Duration::from_millis(500), |_| false);
    h.stop();
    eprintln!("events since the start: {:?}", &seen[before..]);
    assert!(
        got,
        "pad B was never announced after the old device was released: {:?}",
        &seen[before..]
    );
    eprintln!("pad B announced {:?} after the release", late.unwrap());
    let removed = seen[before..]
        .iter()
        .filter(|e| matches!(e, PadEvent::PadRemoved))
        .count();
    let added_count = seen[before..]
        .iter()
        .filter(|e| matches!(e, PadEvent::PadAdded { .. }))
        .count();
    // A and B came and went; the real pads were carried over the restart without a word
    assert_eq!(added_count, 2, "{:?}", &seen[before..]);
    assert_eq!(removed, 2, "{:?}", &seen[before..]);
}

impl VPad {
    /// Move the right stick (ABS_RX) to `value`. Only the stick: a button press would also reach
    /// a console that runs on this machine, while a right stick at most moves a parallax.
    fn right_stick_x(&self, value: i32) {
        #[repr(C)]
        struct InputEvent {
            sec: i64,
            usec: i64,
            type_: u16,
            code: u16,
            value: i32,
        }
        for (type_, code, value) in [(EV_ABS as u16, 0x03u16, value), (0, 0, 0)] {
            let ev = InputEvent {
                sec: 0,
                usec: 0,
                type_,
                code,
                value,
            };
            // SAFETY: writes one live, correctly sized input_event to our own uinput fd
            let n = unsafe {
                libc::write(
                    self.fd,
                    &ev as *const InputEvent as *const libc::c_void,
                    std::mem::size_of::<InputEvent>(),
                )
            };
            assert_eq!(n as usize, std::mem::size_of::<InputEvent>());
        }
    }
}

#[test]
#[ignore = "creates virtual pads through /dev/uinput and runs the real SDL reader"]
fn a_pad_already_open_keeps_working_through_the_restart_without_leaving() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let (tx, rx) = mpsc::channel();
    let cfg = ReaderConfig {
        enumerate_only: false,
        right_stick: Some(std::sync::Arc::new(std::sync::atomic::AtomicBool::new(
            true,
        ))),
        ..ReaderConfig::default()
    };
    let h = spawn_with(cfg, tx).expect("SDL init");
    let mut seen = Vec::new();
    wait_for(&rx, &mut seen, Duration::from_millis(800), |_| false);
    let a = VPad::create("lco hotplug test A", 0x7a01);
    assert!(
        wait_for(
            &rx,
            &mut seen,
            Duration::from_secs(5),
            added("lco hotplug test A")
        )
        .is_some(),
        "pad A was never announced: {seen:?}"
    );
    let c = VPad::create("lco hotplug test C", 0x7a03);
    assert!(
        wait_for(
            &rx,
            &mut seen,
            Duration::from_secs(5),
            added("lco hotplug test C")
        )
        .is_some(),
        "pad C was never announced: {seen:?}"
    );
    // let udev finish with A: a node held before that does not block its successor
    wait_for(&rx, &mut seen, Duration::from_millis(500), |_| false);
    let before = seen.len();
    let node_a = CString::new(a.node.clone()).unwrap();
    // SAFETY: open with a valid C string; closed below
    let holder = unsafe { libc::open(node_a.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK) };
    assert!(holder >= 0);
    drop(a);
    let b = VPad::create("lco hotplug test B", 0x7a02);
    assert_eq!(
        b.node,
        node_a.to_string_lossy(),
        "pad B did not get pad A's node; the case is not reproduced"
    );
    assert_eq!(
        open_errno(&b.node),
        Some(libc::ENODEV),
        "pad B opens while pad A is held; the case is not reproduced"
    );
    // the new device does not open while the old one is held: SDL misses it
    let early = wait_for(
        &rx,
        &mut seen,
        Duration::from_millis(1500),
        added("lco hotplug test B"),
    );
    assert!(
        early.is_none(),
        "SDL opened pad B while the old device was still held"
    );
    // SAFETY: our own fd
    unsafe { libc::close(holder) };
    let late = wait_for(
        &rx,
        &mut seen,
        Duration::from_secs(8),
        added("lco hotplug test B"),
    );
    // the restart happened: pad C must still send under its first id
    c.right_stick_x(30000);
    let moved = wait_for(
        &rx,
        &mut seen,
        Duration::from_secs(2),
        |e| matches!(e, PadEvent::RightStick { x, .. } if *x > 0.5),
    );
    c.right_stick_x(0);
    wait_for(&rx, &mut seen, Duration::from_millis(300), |_| false);
    drop(b);
    drop(c);
    wait_for(&rx, &mut seen, Duration::from_millis(500), |_| false);
    h.stop();
    let after = &seen[before..];
    eprintln!("events after pad A: {after:?}");
    assert!(late.is_some(), "pad B was never announced: {after:?}");
    assert!(
        moved.is_some(),
        "pad C's stick did not come through after the restart: {after:?}"
    );
    let removed = after
        .iter()
        .filter(|e| matches!(e, PadEvent::PadRemoved))
        .count();
    let added_count = after
        .iter()
        .filter(|e| matches!(e, PadEvent::PadAdded { .. }))
        .count();
    // only B arrives; A, B and C leave once each, C never left during the restart
    assert_eq!(added_count, 1, "{after:?}");
    assert_eq!(removed, 3, "{after:?}");
    let c_left_early = after
        .iter()
        .position(|e| matches!(e, PadEvent::PadRemoved))
        .zip(
            after
                .iter()
                .position(|e| matches!(e, PadEvent::RightStick { .. })),
        )
        .is_some_and(|(r, m)| {
            r < m
                && after[..m]
                    .iter()
                    .filter(|e| matches!(e, PadEvent::PadRemoved))
                    .count()
                    > 1
        });
    assert!(
        !c_left_early,
        "a pad left before C moved, besides A: {after:?}"
    );
}
