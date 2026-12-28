//! A record of the console's memory over hours of real use, for what no test of a minute shows: does it stay low, and do
//! the frames and the way back from a game stay quick?
//!
//! It is on while its file is there: `memory.log` in the console's state folder (`~/.local/state/lutris-console`). Only
//! the one who wants the record creates it (an empty one will do; the console sees it at its start or within a minute),
//! and deleting it ends the record. A line a minute, and one each time memory was given back, moved out or read in: the
//! time, the process, what it is, and numbers (`name=number`, memory in MB). No game is named and nothing leaves the PC.
//! `scripts/memory-log.py` sums it up.
//! SPDX-License-Identifier: GPL-3.0-only

use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Instant, SystemTime};

use crate::own_memory::value;
use crate::trash::deletion_date as local_time;

const NAME: &str = "memory.log";
/// A larger file loses its older half. It takes the console about twelve days of running to get there.
const LIMIT: u64 = 4 << 20;

#[derive(Debug)]
struct Log {
    file: OnceLock<Option<PathBuf>>,
    on: AtomicBool,
    /// held while a line is written
    turn: Mutex<()>,
}

impl Log {
    const fn new() -> Log {
        Log {
            file: OnceLock::new(),
            on: AtomicBool::new(false),
            turn: Mutex::new(()),
        }
    }

    fn on(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    /// Is the file there? It may have come or gone. `dir`: the folder, asked for once.
    fn look(&self, dir: impl FnOnce() -> Option<PathBuf>) -> bool {
        let file = self.file.get_or_init(|| dir().map(|d| d.join(NAME)));
        let on = file.as_ref().is_some_and(|f| f.is_file());
        self.on.store(on, Ordering::Relaxed);
        on
    }

    fn line(&self, text: &str) {
        let Some(Some(file)) = self.file.get().filter(|_| self.on()) else {
            return;
        };
        let (at, id) = (local_time(SystemTime::now()), std::process::id());
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        if let Err(e) = append(file, &format!("{at} {id} {text}\n"), LIMIT) {
            // off until the next look
            self.on.store(false, Ordering::Relaxed);
            if e.kind() != io::ErrorKind::NotFound {
                tracing::warn!("memory log: {}: {e}", file.display());
            }
        }
    }
}

/// Add `line` to `file`, which has to be there. When it is larger than `limit`, its older half goes first.
fn append(file: &Path, line: &str, limit: u64) -> io::Result<()> {
    let mut f = OpenOptions::new().read(true).append(true).open(file)?;
    if f.metadata()?.len() > limit {
        let mut old = Vec::new();
        f.read_to_end(&mut old)?;
        let half = old.len() / 2;
        let from = old[half..]
            .iter()
            .position(|b| *b == b'\n')
            .map_or(old.len(), |i| half + i + 1);
        f.set_len(0)?;
        f.write_all(&old[from..])?;
    }
    f.write_all(line.as_bytes())
}

/// The one of this process.
static OWN: Log = Log::new();

/// Is there a record to write? One look at a flag.
pub fn on() -> bool {
    OWN.on()
}

/// Look whether the file is there, now and then: it may have come or gone. `dir`: the console's state folder. Without
/// this call a process writes nothing (the overlay's does not).
pub fn look(dir: impl FnOnce() -> Option<PathBuf>) -> bool {
    OWN.look(dir)
}

/// Add a line; nothing happens when the record is off. For a thread that nobody waits for: the disk may be busy.
pub fn line(text: &str) {
    OWN.line(text);
}

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

/// What the kernel holds for the console and for what it started that is in its group of processes (the waiting overlay,
/// the Lutris helper; a game has a group of its own), in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Group {
    /// everything but the cache of files
    pub held: u64,
    /// of that, what is in no program's figures: given back, but a part of a huge page that is still used
    pub unused: u64,
    /// and what programs share (`shmem`)
    pub shared: u64,
}

impl Group {
    /// At this moment; `None` where the kernel does not say (no cgroup v2).
    pub fn now() -> Option<Group> {
        let dir = group_dir(&read("/proc/self/cgroup"))?;
        group(
            &read(dir.join("memory.current")),
            &read(dir.join("memory.stat")),
        )
    }
}

/// The folder of the group in the text of `/proc/self/cgroup`.
fn group_dir(text: &str) -> Option<PathBuf> {
    let path = text.lines().find_map(|l| l.strip_prefix("0::"))?;
    Some(Path::new("/sys/fs/cgroup").join(path.trim_start_matches('/')))
}

/// `current` and `stat`: the texts of the group's `memory.current` and `memory.stat`.
fn group(current: &str, stat: &str) -> Option<Group> {
    let of = |name| -> Option<u64> {
        let (_, v) = stat
            .lines()
            .filter_map(|l| l.split_once(' '))
            .find(|l| l.0 == name)?;
        v.trim().parse().ok()
    };
    let (now, shared) = (current.trim().parse::<u64>().ok()?, of("shmem")?);
    // the kernel counts as files what programs share, and what has come back from the swap but keeps its place there
    let files = of("file")?.saturating_sub(shared + of("swapcached").unwrap_or(0));
    let held = now.saturating_sub(files);
    Some(Group {
        held,
        unused: held.saturating_sub(of("anon")? + of("kernel")? + shared),
        shared,
    })
}

/// The other programs of the group: how many, and their private memory in RAM and in swap.
fn others() -> Option<(usize, u64)> {
    let dir = group_dir(&read("/proc/self/cgroup"))?;
    let me = std::process::id().to_string();
    let l: Vec<u64> = read(dir.join("cgroup.procs"))
        .lines()
        .filter(|p| *p != me)
        .map(|p| {
            let t = read(Path::new("/proc").join(p).join("status"));
            value(&t, "RssAnon:").unwrap_or(0) + value(&t, "VmSwap:").unwrap_or(0)
        })
        .collect();
    Some((l.len(), l.iter().sum()))
}

/// The memory at this moment, for a line: this process's private memory in RAM (`own`) and in swap, its whole as KDE
/// shows it (`pss`), what of it lies in huge pages, the group's ([`Group`]), its other programs', what is free on the PC,
/// how many huge pages the kernel has made of small ones since the PC's start (`merged`), and how many milliseconds it
/// took to look. What the kernel does not say is left out.
pub fn figures() -> String {
    let t = Instant::now();
    let (own, all) = (read("/proc/self/status"), read("/proc/self/smaps_rollup"));
    let (group, others) = (Group::now(), others());
    let mut s = String::new();
    for (name, bytes) in [
        ("own", value(&own, "RssAnon:")),
        ("swap", value(&own, "VmSwap:")),
        ("pss", value(&all, "Pss:")),
        ("huge", value(&all, "AnonHugePages:")),
        ("held", group.map(|g| g.held)),
        ("unused", group.map(|g| g.unused)),
        ("shared", group.map(|g| g.shared)),
        ("others", others.map(|o| o.1)),
        ("free", value(&read("/proc/meminfo"), "MemAvailable:")),
    ] {
        if let Some(b) = bytes {
            let _ = write!(s, "{name}={} ", b >> 20);
        }
    }
    if let Some((n, _)) = others {
        let _ = write!(s, "programs={n} ");
    }
    let merged = read("/sys/kernel/mm/transparent_hugepage/khugepaged/pages_collapsed");
    if let Ok(n) = merged.trim().parse::<u64>() {
        let _ = write!(s, "merged={n} ");
    }
    let _ = write!(s, "took={:.1}", t.elapsed().as_secs_f64() * 1000.0);
    s
}

/// Which program this is (its size and its date in seconds) and what it runs on, for the first line of a run.
pub fn program() -> String {
    let exe = fs::metadata("/proc/self/exe").map_or((0, 0), |m| (m.len(), m.mtime()));
    let huge = read("/sys/kernel/mm/transparent_hugepage/enabled");
    let huge = huge
        .split_once('[')
        .and_then(|h| h.1.split_once(']'))
        .map_or("?", |h| h.0);
    format!(
        "exe={} built={} kernel={} huge={huge}",
        exe.0,
        exe.1,
        read("/proc/sys/kernel/osrelease").trim()
    )
}

#[cfg(test)]
#[path = "memory_log_tests.rs"]
mod tests;
