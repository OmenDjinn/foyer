//! Listens to the controllers for the two tests: reads their events, never grabs them and never writes.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Listens until it is dropped.
pub struct Listening {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
/// The Guide, Home or PS button.
const BTN_MODE: u16 = 0x13c;
/// The d-pad of most controllers.
const HATS: [u16; 2] = [16, 17];
/// One `struct input_event` of a 64-bit system.
const EVENT: usize = 24;

/// Is this event a press, and of Home?
fn press(event: &[u8]) -> Option<bool> {
    let kind = u16::from_ne_bytes([event[16], event[17]]);
    let code = u16::from_ne_bytes([event[18], event[19]]);
    let value = i32::from_ne_bytes([event[20], event[21], event[22], event[23]]);
    match kind {
        EV_KEY if value == 1 && code >= 0x100 => Some(code == BTN_MODE),
        EV_ABS if value != 0 && HATS.contains(&code) => Some(false),
        _ => None,
    }
}

fn open(event: &str) -> Option<File> {
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(Path::new("/dev/input").join(event))
        .ok()
}

fn run(stop: &AtomicBool, heard: impl Fn(String, bool)) {
    let mut pads: HashMap<String, (String, File)> = HashMap::new();
    let mut looked: Option<Instant> = None;
    while !stop.load(Ordering::Relaxed) {
        // controllers come and go while the test runs
        if looked.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            looked = Some(Instant::now());
            let list = std::fs::read_to_string("/proc/bus/input/devices").unwrap_or_default();
            let found = crate::facts::controllers(&list);
            pads.retain(|event, (name, _)| found.iter().any(|(n, e)| e == event && n == name));
            for (name, event) in found {
                if !pads.contains_key(&event)
                    && let Some(file) = open(&event)
                {
                    pads.insert(event, (name, file));
                }
            }
        }
        let mut waits: Vec<libc::pollfd> = pads
            .values()
            .map(|(_, f)| libc::pollfd {
                fd: f.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            })
            .collect();
        if waits.is_empty() {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        // SAFETY: `waits` is a live array of exactly this many entries, and the files stay open in `pads`.
        let ready = unsafe { libc::poll(waits.as_mut_ptr(), waits.len() as libc::nfds_t, 100) };
        if ready <= 0 {
            continue;
        }
        let mut gone = Vec::new();
        for (event, (name, file)) in &mut pads {
            let fd = file.as_raw_fd();
            let Some(w) = waits.iter().find(|w| w.fd == fd && w.revents != 0) else {
                continue;
            };
            let mut bytes = [0; EVENT * 32];
            match file.read(&mut bytes) {
                Ok(n) if n > 0 => {
                    for home in bytes[..n]
                        .as_chunks::<EVENT>()
                        .0
                        .iter()
                        .filter_map(|e| press(e))
                    {
                        heard(name.clone(), home);
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                _ => gone.push(event.clone()),
            }
            if w.revents & (libc::POLLHUP | libc::POLLERR) != 0 {
                gone.push(event.clone());
            }
        }
        for event in gone {
            pads.remove(&event);
        }
    }
}

/// `heard` gets the controller's name and whether it was Home, on a thread of this module's own.
pub fn listen(heard: impl Fn(String, bool) + Send + 'static) -> Listening {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let thread = std::thread::Builder::new()
        .name("pads".into())
        .spawn(move || run(&flag, heard))
        .ok();
    Listening { stop, thread }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(kind: u16, code: u16, value: i32) -> [u8; EVENT] {
        let mut e = [0; EVENT];
        e[16..18].copy_from_slice(&kind.to_ne_bytes());
        e[18..20].copy_from_slice(&code.to_ne_bytes());
        e[20..24].copy_from_slice(&value.to_ne_bytes());
        e
    }

    #[test]
    fn only_presses_count() {
        assert_eq!(press(&event(EV_KEY, BTN_MODE, 1)), Some(true));
        assert_eq!(press(&event(EV_KEY, 0x130, 1)), Some(false));
        assert_eq!(press(&event(EV_KEY, 0x130, 0)), None);
        assert_eq!(press(&event(EV_ABS, 16, -1)), Some(false));
        // a resting stick is not a press
        assert_eq!(press(&event(EV_ABS, 0, 900)), None);
    }

    #[test]
    fn dropping_it_ends_the_thread() {
        let start = Instant::now();
        drop(listen(|_, _| {}));
        assert!(start.elapsed() < Duration::from_secs(3));
    }
}
