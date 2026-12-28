//! The worker thread: epoll over the motion nodes, the inotify watch, the wake eventfd.

use std::collections::{HashMap, HashSet};
use std::os::fd::{AsRawFd, RawFd};
use std::sync::Once;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::Instant;

use super::bus::{Core, RealBus};
use super::evdev::{Node, drain, open_node};
use super::pure::{pair, wanted};
use super::{STATUS, Status};
use crate::inputplumber::{Pad, Plumber, player_changes};
use crate::layout::Layouts;

static WAKE_FD: AtomicI32 = AtomicI32::new(-1);

/// Tells the worker that ACTIVE or the layouts changed (it looks every 100 ms anyway).
pub fn wake() {
    let fd = WAKE_FD.load(Ordering::Relaxed);
    if fd >= 0 {
        let one: u64 = 1;
        // SAFETY: writes 8 bytes from a valid u64 to an eventfd
        unsafe { libc::write(fd, (&one as *const u64).cast(), 8) };
    }
}

/// Starts the worker thread, once per process. Does nothing under the fakes.
pub fn start() {
    static ONCE: Once = Once::new();
    if crate::fakes_required() {
        return;
    }
    ONCE.call_once(|| {
        let r = std::thread::Builder::new()
            .name("lco-gyro".into())
            .spawn(|| {
                if let Err(e) = std::panic::catch_unwind(worker) {
                    tracing::error!("gyro: the worker panicked: {e:?}");
                }
            });
        if let Err(e) = r {
            tracing::warn!("gyro: worker not started: {e}");
        }
    });
}

const TOKEN_INOTIFY: u64 = u64::MAX;
const TOKEN_WAKE: u64 = u64::MAX - 1;
const INPUT_DIR: &str = "/dev/input";

fn epoll_ctl(ep: RawFd, op: i32, fd: RawFd, token: u64) {
    let mut ev = libc::epoll_event {
        events: libc::EPOLLIN as u32,
        u64: token,
    };
    // SAFETY: a valid epoll fd and event
    unsafe { libc::epoll_ctl(ep, op, fd, &mut ev) };
}

struct Scanner {
    nodes: HashMap<String, Node>,
    /// Paths that are not motion nodes (or not openable): not probed again until inotify says they changed.
    ignored: HashSet<String>,
    /// path -> (tries, next try time): EACCES while udev applies the ACL.
    retry: HashMap<String, (u8, f64)>,
}

impl Scanner {
    /// Probes the nodes not known yet. True when the set of motion nodes changed.
    fn scan(&mut self, now: f64) -> bool {
        let mut changed = false;
        let Ok(rd) = std::fs::read_dir(INPUT_DIR) else {
            return false;
        };
        let mut present: HashSet<String> = HashSet::new();
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.starts_with("event") {
                continue;
            }
            let dev = format!("{INPUT_DIR}/{name}");
            present.insert(dev.clone());
            if self.nodes.contains_key(&dev) || self.ignored.contains(&dev) {
                continue;
            }
            if self.retry.get(&dev).is_some_and(|(_, at)| *at > now) {
                continue;
            }
            match open_node(&dev) {
                Ok(Some(n)) => {
                    tracing::info!("gyro: motion sensor {} ({})", n.dev, n.name);
                    self.retry.remove(&dev);
                    self.nodes.insert(dev, n);
                    changed = true;
                }
                Ok(None) => {
                    self.ignored.insert(dev);
                }
                Err(e) if e.raw_os_error() == Some(libc::EACCES) => {
                    let tries = self.retry.get(&dev).map_or(0, |(n, _)| *n) + 1;
                    if tries >= 3 {
                        self.retry.remove(&dev);
                        self.ignored.insert(dev);
                    } else {
                        self.retry.insert(dev, (tries, now + 0.2));
                    }
                }
                Err(_) => {
                    self.ignored.insert(dev);
                }
            }
        }
        let gone: Vec<String> = self
            .nodes
            .keys()
            .filter(|d| !present.contains(*d))
            .cloned()
            .collect();
        for d in gone {
            self.nodes.remove(&d);
            changed = true;
        }
        self.ignored.retain(|d| present.contains(d));
        self.retry.retain(|d, _| present.contains(d));
        changed
    }

    fn retry_due(&self, now: f64) -> bool {
        self.retry.values().any(|(_, at)| *at <= now)
    }
}

fn read_inotify(fd: RawFd, s: &mut Scanner) {
    let mut buf = [0u8; 4096];
    loop {
        // SAFETY: the buffer is valid for its length
        let n = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
        if n <= 0 {
            return;
        }
        let mut at = 0usize;
        let n = n as usize;
        while at + 16 <= n {
            let len =
                u32::from_ne_bytes(buf[at + 12..at + 16].try_into().unwrap_or([0; 4])) as usize;
            let name_end = (at + 16 + len).min(n);
            let name = String::from_utf8_lossy(&buf[at + 16..name_end]);
            let name = name.trim_end_matches('\0');
            if name.starts_with("event") {
                let dev = format!("{INPUT_DIR}/{name}");
                // a new node, or its ACL changed: look again
                s.ignored.remove(&dev);
                s.retry.remove(&dev);
            }
            at = name_end;
        }
    }
}

fn worker() {
    let plumber: Box<dyn Plumber> = crate::inputplumber::select();
    let mut core = Core::new(RealBus::new());
    let t0 = Instant::now();
    let secs = || t0.elapsed().as_secs_f64();

    // SAFETY: plain syscalls; every fd is checked
    let ep = unsafe { libc::epoll_create1(libc::EPOLL_CLOEXEC) };
    let wake_fd = unsafe { libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC) };
    let ino = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
    if ep < 0 || wake_fd < 0 {
        tracing::warn!("gyro: no epoll/eventfd, worker not started");
        return;
    }
    WAKE_FD.store(wake_fd, Ordering::Relaxed);
    epoll_ctl(ep, libc::EPOLL_CTL_ADD, wake_fd, TOKEN_WAKE);
    if ino >= 0 {
        if let Ok(p) = std::ffi::CString::new(INPUT_DIR) {
            let mask = libc::IN_CREATE | libc::IN_DELETE | libc::IN_ATTRIB | libc::IN_MOVED_TO;
            // SAFETY: valid fd and path
            unsafe { libc::inotify_add_watch(ino, p.as_ptr(), mask) };
        }
        epoll_ctl(ep, libc::EPOLL_CTL_ADD, ino, TOKEN_INOTIFY);
    }

    let mut sc = Scanner {
        nodes: HashMap::new(),
        ignored: HashSet::new(),
        retry: HashMap::new(),
    };
    let mut pads: Vec<Pad> = Vec::new();
    let mut motion: HashSet<String> = HashSet::new();
    let mut dirty = true;
    let mut changes = player_changes();
    let mut rescan_at = 0.0f64;
    let mut last_scan = f64::NEG_INFINITY;
    let mut last_state = f64::NEG_INFINITY;
    let mut last_wish = f64::NEG_INFINITY;
    let mut published = Status::default();
    let mut events = [libc::epoll_event { events: 0, u64: 0 }; 16];
    let mut raw = [libc::input_event {
        time: libc::timeval {
            tv_sec: 0,
            tv_usec: 0,
        },
        type_: 0,
        code: 0,
        value: 0,
    }; 64];

    loop {
        let timeout = if sc.nodes.is_empty() { 1000 } else { 100 };
        // SAFETY: the buffer holds 16 events
        let n = unsafe { libc::epoll_wait(ep, events.as_mut_ptr(), events.len() as i32, timeout) };
        let now = secs();
        let mut readable: Vec<u64> = Vec::new();
        let mut woken = false;
        let mut refreshed = false;
        for ev in events.iter().take(n.max(0) as usize) {
            match ev.u64 {
                TOKEN_INOTIFY => {
                    read_inotify(ino, &mut sc);
                    rescan_at = now + 0.1;
                }
                TOKEN_WAKE => {
                    let mut v = 0u64;
                    // SAFETY: reads 8 bytes into a valid u64
                    unsafe { libc::read(wake_fd, (&mut v as *mut u64).cast(), 8) };
                    dirty = true;
                    woken = true;
                }
                fd => readable.push(fd),
            }
        }

        // Nodes: on inotify (after 100 ms), retries, and a safety pass every 2 s.
        if (rescan_at > 0.0 && now >= rescan_at) || sc.retry_due(now) || now - last_scan >= 2.0 {
            rescan_at = 0.0;
            last_scan = now;
            if sc.scan(now) {
                dirty = true;
            }
        }

        // Another order of the players brings no new node, but another place for a pad and its settings.
        let latest = player_changes();
        dirty |= std::mem::replace(&mut changes, latest) != latest;

        // Which pad each node belongs to: when the nodes or a wish changed, and now and then (IP restart).
        let interval = if core.any_active() {
            5.0
        } else if pads.is_empty() {
            3.0
        } else {
            20.0
        };
        if !sc.nodes.is_empty() && (dirty || now - last_state >= interval) {
            dirty = false;
            refreshed = true;
            last_state = now;
            match plumber.state() {
                Ok(s) => {
                    pads = s.pads;
                    core.check_owner();
                }
                // A failed read keeps the pads we had (and the engines running on them).
                Err(_) => core.check_owner(),
            }
            let list: Vec<(String, String)> = sc
                .nodes
                .values()
                .map(|n| (n.dev.clone(), n.base_key.clone()))
                .collect();
            let paired = pair(&list, &pads);
            motion.clear();
            for n in sc.nodes.values_mut() {
                n.key = paired.get(&n.dev).cloned();
                if let Some(k) = &n.key {
                    motion.insert(k.clone());
                }
            }
            if let Some(p) = pads.iter().find(|p| motion.contains(&p.key)) {
                core.probe(&p.path);
            }
        } else if sc.nodes.is_empty() && !motion.is_empty() {
            motion.clear();
            refreshed = true;
        }

        // What is wanted now: when something changed, and at most every 100 ms otherwise.
        if woken || refreshed || now - last_wish >= 0.1 {
            last_wish = now;
            if !pads.is_empty() && !motion.is_empty() {
                let a = crate::layout_apply::active();
                let lay = if a.wanted_game().is_some() || core.any_active() {
                    crate::layout_apply::current_layouts()
                } else {
                    Layouts::default()
                };
                core.apply(&pads, &motion, &|pad, slot| {
                    wanted(&a, &lay, &pad.key, slot)
                });
            } else {
                // also brings the status (pads with a sensor) up to date when they are gone
                core.apply(&pads, &motion, &|_, _| None);
            }
        }
        if published != core.status {
            published = core.status.clone();
            *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = published.clone();
        }

        // Listen to the nodes that are wanted, and only those.
        let mut dead: Vec<String> = Vec::new();
        for node in sc.nodes.values_mut() {
            let want = node.key.as_deref().is_some_and(|k| core.listening(k));
            let fd = node.fd.as_raw_fd();
            if want && !node.registered {
                drain(fd);
                node.decoder.restart();
                epoll_ctl(ep, libc::EPOLL_CTL_ADD, fd, fd as u64);
                node.registered = true;
            } else if !want && node.registered {
                epoll_ctl(ep, libc::EPOLL_CTL_DEL, fd, fd as u64);
                node.registered = false;
            }
        }

        // Samples.
        for token in readable {
            let Some(node) = sc
                .nodes
                .values_mut()
                .find(|n| n.fd.as_raw_fd() as u64 == token)
            else {
                continue;
            };
            loop {
                let size = std::mem::size_of_val(&raw);
                // SAFETY: the buffer is valid for `size` bytes
                let r = unsafe { libc::read(node.fd.as_raw_fd(), raw.as_mut_ptr().cast(), size) };
                if r < 0 {
                    if std::io::Error::last_os_error().raw_os_error() == Some(libc::ENODEV) {
                        dead.push(node.dev.clone());
                    }
                    break;
                }
                if r == 0 {
                    break;
                }
                let count = r as usize / std::mem::size_of::<libc::input_event>();
                for e in &raw[..count] {
                    if let Some(s) = node.decoder.event(e.type_, e.code, e.value)
                        && let Some(k) = node.key.as_deref()
                    {
                        core.feed(k, s, secs());
                    }
                }
                if (r as usize) < size {
                    break;
                }
            }
        }
        for d in dead {
            sc.nodes.remove(&d);
            dirty = true;
        }
    }
}
