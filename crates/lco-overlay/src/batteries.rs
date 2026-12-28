//! The controllers' batteries over a game: the console's watcher leaves them in a file ([`pad_battery::shared_path`]),
//! this reads it now and then and finds the pad in use.
//! SPDX-License-Identifier: GPL-3.0-only
use lco_desktop::inputplumber::Pad;
use lco_desktop::pad_battery::{self, PadSeen, pad_in_use};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How often the file is read while the overlay is open.
const EVERY: Duration = Duration::from_secs(2);

pub struct Batteries {
    path: PathBuf,
    seen: Vec<PadSeen>,
    read: Option<Instant>,
}

impl Batteries {
    pub fn new() -> Batteries {
        Batteries::at(pad_battery::shared_path())
    }

    fn at(path: PathBuf) -> Batteries {
        Batteries {
            path,
            seen: Vec::new(),
            read: None,
        }
    }

    /// Reads the file when it is time. True: something changed.
    pub fn tick(&mut self, now: Instant) -> bool {
        if self
            .read
            .is_some_and(|t| now.saturating_duration_since(t) < EVERY)
        {
            return false;
        }
        self.read = Some(now);
        let seen = pad_battery::read_shared(&self.path);
        let changed = seen != self.seen;
        self.seen = seen;
        changed
    }

    pub fn seen(&self) -> &[PadSeen] {
        &self.seen
    }

    /// The pad behind the event node that last had input: the node of a virtual pad belongs to one of
    /// `pads`, which has the key of the real one; without InputPlumber it is the real pad's own.
    pub fn in_use(&self, node: Option<&str>, pads: &[Pad]) -> Option<&PadSeen> {
        let key = node.and_then(|n| {
            pads.iter()
                .find(|p| p.dev_nodes.iter().any(|d| d == n))
                .map(|p| p.key.as_str())
                .or_else(|| {
                    self.seen
                        .iter()
                        .find(|p| p.node == n)
                        .map(|p| p.key.as_str())
                })
        });
        pad_in_use(&self.seen, key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lco_desktop::pad_battery::Battery;

    fn seen(key: &str, node: &str, percent: Option<u8>) -> PadSeen {
        PadSeen {
            key: key.into(),
            node: node.into(),
            name: key.into(),
            battery: percent.map(Battery::at),
            model: String::new(),
            last: false,
        }
    }

    #[test]
    fn the_pad_in_use_is_found_through_its_virtual_pad_or_its_own_node() {
        let mut b = Batteries::at(PathBuf::from("/nowhere"));
        b.seen = vec![
            seen("a", "/dev/input/event25", Some(95)),
            seen("b", "/dev/input/event24", None),
            seen("c", "/dev/input/event26", Some(40)),
        ];
        let pads = [Pad {
            key: "c".into(),
            dev_nodes: vec!["/dev/input/event30".into()],
            ..Pad::default()
        }];
        let at = |n: Option<&str>| {
            b.in_use(n, &pads)
                .and_then(|p| p.battery)
                .map(|b| b.number())
        };
        assert_eq!(at(Some("/dev/input/event30")), Some(40));
        assert_eq!(at(Some("/dev/input/event24")), None);
        assert_eq!(at(None), Some(95));
        assert_eq!(at(Some("/dev/input/event99")), Some(95));
    }

    #[test]
    fn the_file_is_read_now_and_then() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("pads.json");
        let mut b = Batteries::at(f.clone());
        let t = Instant::now();
        assert!(!b.tick(t), "no file: no pads");
        std::fs::write(&f, serde_json::to_vec(&[seen("a", "n", Some(5))]).unwrap()).unwrap();
        assert!(!b.tick(t + Duration::from_secs(1)));
        assert!(b.tick(t + Duration::from_secs(2)));
        assert_eq!(b.seen().len(), 1);
        assert!(!b.tick(t + Duration::from_secs(4)), "the same again");
    }
}
