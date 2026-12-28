//! Finding pads SDL missed at a hotplug, and when to look.
//!
//! SDL (udev mode) opens a new pad node once, 10 ms after udev's "add", and never tries again if
//! that open fails. It fails with `ENODEV` while any process still holds a file descriptor of the
//! device that had the same node before (measured, see `tests/sdl_hotplug.rs`). Pads that switch
//! mode right after they are plugged in (GameSir: 3537:1004 for ~3 s, then 3537:100a on the same
//! `/dev/input/eventN`) hit this every time Steam, another reader or the console itself has not
//! closed the old one yet. The pad then stays dead until it is unplugged again.
//!
//! [`SdlSource`](crate::reader::SdlSource) uses this module to notice such a node: a joystick
//! node in `/dev/input` that SDL does not list and that opens fine now. It then restarts SDL's pad
//! detection. Pure parts ([`Clock`], [`decide`], [`parse_udev_joystick`], [`dev_major_minor`])
//! are unit-tested; the IO helpers are thin.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// How often the `/dev/input` folder time is read (one `stat`): what an idle console pays.
pub const STAT_EVERY: Duration = Duration::from_secs(1);

/// How often to try starting the gamepad subsystem again after it failed to start.
pub const RETRY_EVERY: Duration = Duration::from_secs(30);

/// When to look for missed nodes, counted from the moment a change of `/dev/input` was seen
/// (the start counts as one). Looking stops early once nothing is left waiting.
pub const CHECKS_AFTER_CHANGE: [Duration; 11] = [
    Duration::from_millis(500),
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
    Duration::from_secs(15),
    Duration::from_secs(30),
    Duration::from_secs(60),
    Duration::from_secs(120),
    Duration::from_secs(300),
    Duration::from_secs(600),
];

/// A node SDL still does not list after this many restarts is one SDL leaves out on purpose: stop
/// restarting for it. A safety net: a node that already opened when SDL enumerated is marked at
/// once (see [`openable_joysticks`]); this cap catches the rest.
pub const MAX_RESCANS_PER_NODE: u8 = 2;

/// The folder SDL's pad nodes live in.
pub const INPUT_DIR: &str = "/dev/input";

/// One `eventN` node. `rdev` + `ino` tell a node apart from a later one with the same name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Node {
    /// `/dev/input/eventN`.
    pub path: PathBuf,
    /// Device number.
    pub rdev: u64,
    /// Inode of the node file (new for every new device, even on the same name).
    pub ino: u64,
}

impl Node {
    /// Key for the restart counter.
    pub fn key(&self) -> (u64, u64) {
        (self.rdev, self.ino)
    }
}

/// What a node not listed by SDL is right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeState {
    /// udev has not written its data yet: look again later.
    NoUdevData,
    /// Not a joystick (keyboard, mouse, sensor...), or a pad the console filters anyway.
    NotAPad,
    /// A joystick whose open fails now (`ENODEV` while the old device is held): look again later.
    Blocked,
    /// A joystick we may not open (permissions): SDL cannot open it either, nothing to do.
    NoAccess,
    /// A joystick that opens fine: SDL missed it.
    Openable,
}

/// What one look found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Decision {
    /// Nodes that warrant restarting SDL's pad detection now.
    pub rescan: Vec<Node>,
    /// Nodes that reached [`MAX_RESCANS_PER_NODE`] just now (warn once).
    pub gave_up: Vec<Node>,
    /// Nothing is left waiting: the schedule may stop until the next change.
    pub settled: bool,
}

/// Decide from the state of every node SDL does not list. `tries` counts the restarts already done
/// per node key; a node at the limit counts as settled.
pub fn decide(nodes: &[(Node, NodeState)], tries: &HashMap<(u64, u64), u8>) -> Decision {
    let mut d = Decision {
        settled: true,
        ..Decision::default()
    };
    for (node, state) in nodes {
        match state {
            NodeState::NotAPad | NodeState::NoAccess => {}
            NodeState::NoUdevData | NodeState::Blocked => d.settled = false,
            NodeState::Openable => {
                let done = tries.get(&node.key()).copied().unwrap_or(0);
                if done < MAX_RESCANS_PER_NODE {
                    d.rescan.push(node.clone());
                    // after the restart, look again to see SDL took it
                    d.settled = false;
                } else if done == MAX_RESCANS_PER_NODE {
                    d.gave_up.push(node.clone());
                }
            }
        }
    }
    d
}

/// When to stat `/dev/input` and when to look for missed nodes. Pure: the caller passes the time.
#[derive(Debug, Clone)]
pub struct Clock {
    next_stat: Instant,
    mtime: Option<SystemTime>,
    /// Set while a schedule runs: the moment the change was seen.
    changed_at: Option<Instant>,
    /// Index into [`CHECKS_AFTER_CHANGE`] of the next look.
    step: usize,
}

impl Clock {
    /// A clock started at `now`; the start counts as a change.
    pub fn new(now: Instant) -> Self {
        Clock {
            next_stat: now,
            mtime: None,
            changed_at: Some(now),
            step: 0,
        }
    }

    /// Whether the folder time should be read now.
    pub fn stat_due(&self, now: Instant) -> bool {
        now >= self.next_stat
    }

    /// The folder time read at `now` (`None` if it could not be read). A different time starts
    /// the schedule again.
    pub fn saw_mtime(&mut self, now: Instant, mtime: Option<SystemTime>) {
        self.next_stat = now + STAT_EVERY;
        if mtime.is_some() && mtime != self.mtime {
            if self.mtime.is_some() {
                self.changed_at = Some(now);
                self.step = 0;
            }
            self.mtime = mtime;
        }
    }

    /// Whether a look is due now.
    pub fn check_due(&self, now: Instant) -> bool {
        match (self.changed_at, CHECKS_AFTER_CHANGE.get(self.step)) {
            (Some(at), Some(after)) => now >= at + *after,
            _ => false,
        }
    }

    /// A look happened at `now`. `settled`: nothing was left waiting, so the schedule stops
    /// until the next change. Otherwise it moves on to the next point still ahead.
    pub fn checked(&mut self, now: Instant, settled: bool) {
        let Some(at) = self.changed_at else { return };
        if settled {
            self.changed_at = None;
            return;
        }
        while CHECKS_AFTER_CHANGE
            .get(self.step)
            .is_some_and(|after| now >= at + *after)
        {
            self.step += 1;
        }
        if self.step >= CHECKS_AFTER_CHANGE.len() {
            self.changed_at = None;
        }
    }

    /// The gamepad subsystem could not be started again at `now`: try again [`RETRY_EVERY`]
    /// later, and keep doing so after the schedule would have run out (otherwise every pad stays
    /// dead until some other device changes).
    pub fn retry_later(&mut self, now: Instant) {
        self.changed_at = Some(now);
        self.step = CHECKS_AFTER_CHANGE
            .iter()
            .position(|after| *after >= RETRY_EVERY)
            .unwrap_or(CHECKS_AFTER_CHANGE.len() - 1);
    }

    /// Whether a schedule is running (for tests and logs).
    pub fn active(&self) -> bool {
        self.changed_at.is_some()
    }
}

/// Major and minor numbers of a Linux device number (glibc's split).
pub fn dev_major_minor(rdev: u64) -> (u64, u64) {
    let major = ((rdev >> 32) & 0xffff_f000) | ((rdev >> 8) & 0x0fff);
    let minor = ((rdev >> 12) & 0xffff_ff00) | (rdev & 0x00ff);
    (major, minor)
}

/// udev's data file for a character device.
pub fn udev_data_path(rdev: u64) -> PathBuf {
    let (major, minor) = dev_major_minor(rdev);
    PathBuf::from(format!("/run/udev/data/c{major}:{minor}"))
}

/// Whether udev's data marks the device as a joystick (the property SDL's udev mode reads).
pub fn parse_udev_joystick(text: &str) -> bool {
    text.lines()
        .any(|l| l.trim_end() == "E:ID_INPUT_JOYSTICK=1")
}

/// The `/dev/input/eventN` nodes in `dir`, sorted by path.
pub fn event_nodes(dir: &Path) -> Vec<Node> {
    use std::os::unix::fs::MetadataExt;
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<Node> = rd
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("event"))
        .filter_map(|e| {
            let path = e.path();
            let md = std::fs::metadata(&path).ok()?;
            Some(Node {
                path,
                rdev: md.rdev(),
                ino: md.ino(),
            })
        })
        .collect();
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

/// The folder's modification time (changes when a node is added or removed).
pub fn dir_mtime(dir: &Path) -> Option<SystemTime> {
    std::fs::metadata(dir).and_then(|m| m.modified()).ok()
}

/// USB vendor and product of an input node from sysfs (`None` if unknown).
pub fn sysfs_ids(node: &Path) -> Option<(u16, u16)> {
    let name = node.file_name()?.to_str()?;
    let base = Path::new("/sys/class/input").join(name).join("device/id");
    let read = |f: &str| -> Option<u16> {
        let s = std::fs::read_to_string(base.join(f)).ok()?;
        u16::from_str_radix(s.trim(), 16).ok()
    };
    Some((read("vendor")?, read("product")?))
}

/// The state of a node SDL does not list. Opens the node read-only for a moment (no reads, no
/// writes) only when udev says it is a joystick.
pub fn node_state(node: &Node) -> NodeState {
    let Ok(text) = std::fs::read_to_string(udev_data_path(node.rdev)) else {
        return NodeState::NoUdevData;
    };
    if !parse_udev_joystick(&text) {
        return NodeState::NotAPad;
    }
    if let Some((vid, pid)) = sysfs_ids(&node.path)
        && crate::reader::is_filtered(vid, pid)
    {
        return NodeState::NotAPad;
    }
    match std::fs::File::open(&node.path) {
        Ok(_) => NodeState::Openable,
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => NodeState::NoAccess,
        // gone since the listing: the next change starts a new schedule
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => NodeState::NotAPad,
        Err(_) => NodeState::Blocked,
    }
}

/// The joystick nodes that open fine right now. Taken just before SDL enumerates: any of them SDL
/// then leaves out is one SDL turns down on its own, not one it missed.
pub fn openable_joysticks(dir: &Path) -> Vec<Node> {
    event_nodes(dir)
        .into_iter()
        .filter(|n| node_state(n) == NodeState::Openable)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(n: u64) -> Node {
        Node {
            path: PathBuf::from(format!("/dev/input/event{n}")),
            rdev: 0xd40 + n,
            ino: 100 + n,
        }
    }

    #[test]
    fn major_minor_of_event3() {
        // /dev/input/event3 is 13:67
        assert_eq!(dev_major_minor(0xd43), (13, 67));
        assert_eq!(
            udev_data_path(0xd43),
            PathBuf::from("/run/udev/data/c13:67")
        );
        // a big minor uses the high bits (event300 is 13:364)
        let rdev = (13u64 << 8) | (364 & 0xff) | ((364 & !0xff) << 12);
        assert_eq!(dev_major_minor(rdev), (13, 364));
    }

    #[test]
    fn udev_joystick_line() {
        assert!(parse_udev_joystick(
            "I:123\nE:ID_INPUT=1\nE:ID_INPUT_JOYSTICK=1\nG:seat\n"
        ));
        assert!(!parse_udev_joystick("E:ID_INPUT=1\nE:ID_INPUT_KEY=1\n"));
        assert!(!parse_udev_joystick("E:ID_INPUT_JOYSTICK=0\n"));
    }

    #[test]
    fn the_schedule_runs_after_a_change_and_stops_when_settled() {
        let t0 = Instant::now();
        let at = |s: f64| t0 + Duration::from_secs_f64(s);
        let mut c = Clock::new(t0);
        assert!(c.stat_due(t0));
        c.saw_mtime(t0, Some(SystemTime::UNIX_EPOCH));
        assert!(!c.stat_due(at(0.9)));
        assert!(c.stat_due(at(1.0)));
        // the start counts as a change: first look after 0.5 s
        assert!(!c.check_due(at(0.4)));
        assert!(c.check_due(at(0.5)));
        c.checked(at(0.5), false);
        assert!(!c.check_due(at(0.9)));
        assert!(c.check_due(at(1.0)));
        // a late look skips the points already behind it
        c.checked(at(5.0), false);
        assert!(!c.check_due(at(7.9)));
        assert!(c.check_due(at(8.0)));
        c.checked(at(8.0), true);
        assert!(!c.active());
        assert!(!c.check_due(at(1000.0)));
        // the same time again is no change
        c.saw_mtime(at(9.0), Some(SystemTime::UNIX_EPOCH));
        assert!(!c.active());
        // a new time starts the schedule again from then
        let later = SystemTime::UNIX_EPOCH + Duration::from_secs(1);
        c.saw_mtime(at(10.0), Some(later));
        assert!(c.active());
        assert!(!c.check_due(at(10.4)));
        assert!(c.check_due(at(10.5)));
        // an unreadable folder changes nothing
        c.checked(at(10.5), true);
        c.saw_mtime(at(11.0), None);
        assert!(!c.active());
    }

    #[test]
    fn the_schedule_ends_after_its_last_point() {
        let t0 = Instant::now();
        let mut c = Clock::new(t0);
        c.checked(t0 + Duration::from_secs(601), false);
        assert!(!c.active());
    }

    #[test]
    fn a_failed_restart_is_tried_again_every_30_s_forever() {
        let t0 = Instant::now();
        let mut c = Clock::new(t0);
        c.checked(t0 + Duration::from_secs(601), false);
        assert!(!c.active());
        let mut now = t0 + Duration::from_secs(601);
        for _ in 0..3 {
            c.retry_later(now);
            assert!(c.active());
            assert!(!c.check_due(now + RETRY_EVERY - Duration::from_millis(1)));
            now += RETRY_EVERY;
            assert!(c.check_due(now));
        }
        c.checked(now, true);
        assert!(!c.active(), "a restart that worked ends the retries");
    }

    #[test]
    fn only_an_openable_pad_asks_for_a_restart_and_only_twice() {
        let mut tries = HashMap::new();
        let d = decide(
            &[
                (node(1), NodeState::NotAPad),
                (node(2), NodeState::NoAccess),
            ],
            &tries,
        );
        assert_eq!(
            d,
            Decision {
                settled: true,
                ..Decision::default()
            }
        );
        for waiting in [NodeState::Blocked, NodeState::NoUdevData] {
            let d = decide(&[(node(3), waiting)], &tries);
            assert!(d.rescan.is_empty() && !d.settled, "{waiting:?}");
        }
        let d = decide(&[(node(3), NodeState::Openable)], &tries);
        assert_eq!(d.rescan, vec![node(3)]);
        assert!(!d.settled, "look again after the restart");
        tries.insert(node(3).key(), MAX_RESCANS_PER_NODE);
        let d = decide(&[(node(3), NodeState::Openable)], &tries);
        assert!(d.rescan.is_empty() && d.settled);
        assert_eq!(d.gave_up, vec![node(3)]);
        tries.insert(node(3).key(), MAX_RESCANS_PER_NODE + 1);
        let d = decide(&[(node(3), NodeState::Openable)], &tries);
        assert!(d.gave_up.is_empty(), "warned once");
        // a new device on the same name is a new node
        let mut fresh = node(3);
        fresh.ino += 1;
        let d = decide(&[(fresh.clone(), NodeState::Openable)], &tries);
        assert_eq!(d.rescan, vec![fresh]);
    }
}
