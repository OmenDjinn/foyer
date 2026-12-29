//! The volume of a game that stands still. A game that has its sound stream itself (a native client of PipeWire, as with
//! Proton's `winepipewire`) also sets its volume itself, and it is stopped while the guide is up. What is set then arrives
//! when the game goes on: until then the sound server says the old volume, and now and then it does not answer, so that
//! `pactl` waits for half a minute and everything after it with it. So nothing is set there: what was chosen is kept
//! (`game-volume` in the runtime directory, as the guide and the console are two processes), the rows show it, and whoever
//! lets the game go on sets it ([`crate::game_halt`]). SPDX-License-Identifier: GPL-3.0-only

use crate::{limited, procinfo};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// A change of the volume takes a few milliseconds; more than this is no answer.
const LIMIT: Duration = Duration::from_secs(3);
/// So long before the game goes on its new volume is asked for.
const AHEAD: Duration = Duration::from_millis(30);

/// The volume that was chosen for a stream (its sink input) while the process it belongs to stands still
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chosen {
    /// The number the sound server knows the stream by.
    pub stream: u32,
    /// The process that plays it.
    pub pid: u32,
    /// The start time of that process: a later one with its pid is another one.
    pub start: u64,
    /// The volume chosen, in percent.
    pub pct: u32,
}

fn file(dir: &Path) -> PathBuf {
    dir.join("game-volume")
}

fn read(dir: &Path) -> Vec<Chosen> {
    parse(&std::fs::read_to_string(file(dir)).unwrap_or_default())
}

/// A line for each: "stream pid start pct"
fn parse(text: &str) -> Vec<Chosen> {
    let line = |l: &str| {
        let mut w = l.split_whitespace();
        Some(Chosen {
            stream: w.next()?.parse().ok()?,
            pid: w.next()?.parse().ok()?,
            start: w.next()?.parse().ok()?,
            pct: w.next()?.parse().ok()?,
        })
    };
    text.lines().filter_map(line).collect()
}

fn write(dir: &Path, all: &[Chosen]) -> std::io::Result<()> {
    let to = file(dir);
    if all.is_empty() {
        let gone = std::fs::remove_file(to);
        return gone.or_else(|e| match e.kind() {
            std::io::ErrorKind::NotFound => Ok(()),
            _ => Err(e),
        });
    }
    let line = |c: &Chosen| format!("{} {} {} {}\n", c.stream, c.pid, c.start, c.pct);
    let new = to.with_extension(std::process::id().to_string());
    std::fs::write(&new, all.iter().map(line).collect::<String>())?;
    std::fs::rename(new, to)
}

/// The start time of a process that stands still (SIGSTOP); `None`: it runs, or there is none.
fn stands_still(proc_root: &Path, pid: u32) -> Option<u64> {
    let is = procinfo::read_stat(proc_root, pid)?;
    (is.state == 'T').then_some(is.start)
}

/// Keeps `pct` for a stream of the process `pid`. False when that does not stand still: its volume can be set.
pub fn keep(dir: &Path, proc_root: &Path, stream: u32, pid: u32, pct: u32) -> bool {
    let mut all = read(dir);
    let had = all.len();
    all.retain(|c| c.stream != stream);
    let Some(start) = stands_still(proc_root, pid) else {
        if all.len() != had {
            let _ = write(dir, &all);
        }
        return false;
    };
    all.push(Chosen {
        stream,
        pid,
        start,
        pct,
    });
    if let Err(e) = write(dir, &all) {
        tracing::warn!("the volume of the paused game is not kept: {e}");
        return false;
    }
    // let go just now: whoever did that may have looked before this was written
    if stands_still(proc_root, pid) == Some(start) {
        return true;
    }
    all.pop();
    let _ = write(dir, &all);
    false
}

/// The volume chosen for this stream of the process `pid` since that stands still.
pub fn chosen(dir: &Path, proc_root: &Path, stream: u32, pid: u32) -> Option<u32> {
    let all = read(dir);
    let c = all.iter().find(|c| c.stream == stream && c.pid == pid)?;
    (stands_still(proc_root, pid) == Some(c.start)).then_some(c.pct)
}

/// What was chosen for processes that are still there, for whoever lets the game go on. It is kept no longer.
pub fn take(dir: &Path, proc_root: &Path) -> Vec<Chosen> {
    // first out of the way: what is written while this reads is found by the next one
    let mine = file(dir).with_extension("taken");
    if std::fs::rename(file(dir), &mine).is_err() {
        return vec![];
    }
    let mut all = parse(&std::fs::read_to_string(&mine).unwrap_or_default());
    let _ = std::fs::remove_file(&mine);
    all.retain(|c| procinfo::read_stat(proc_root, c.pid).is_some_and(|s| s.start == c.start));
    all
}

/// The volume of a stream whose process runs
pub fn set(stream: u32, pct: u32) -> Result<(), String> {
    let o = limited::output(&mut asks(stream, pct), LIMIT)?;
    if o.status.success() {
        return Ok(());
    }
    let says = String::from_utf8_lossy(&o.stderr);
    let says = says.lines().next().unwrap_or("failed").trim();
    Err(format!("pactl: {says}"))
}

fn asks(stream: u32, pct: u32) -> Command {
    let mut c = Command::new("pactl");
    c.args(crate::hot::pactl_set(stream, pct));
    c
}

/// Volumes that are on their way while the game is let go
#[derive(Default)]
pub struct OnTheirWay {
    all: Vec<(Chosen, Option<Child>)>,
    since: Option<Instant>,
}

impl OnTheirWay {
    /// Asks for these. As long as the game stands still nobody waits for an answer.
    pub fn ask(&mut self, l: Vec<Chosen>) {
        for c in l {
            tracing::info!("the paused game goes on at {} %", c.pct);
            let mut p = asks(c.stream, c.pct);
            p.stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            self.all.push((c, p.spawn().ok()));
            self.since.get_or_insert_with(Instant::now);
        }
    }

    /// The game is about to go on: they are to be there first, so that it is not heard at the old volume.
    pub fn go_ahead(&self) {
        if let Some(t) = self.since {
            std::thread::sleep(AHEAD.saturating_sub(t.elapsed()));
        }
    }

    /// The game goes on: did it take them? What did not work is done once more. On a thread of its own
    pub fn see_to_it(self) {
        if self.all.is_empty() {
            return;
        }
        std::thread::spawn(move || {
            for (c, p) in self.all {
                if !p.is_some_and(worked)
                    && let Err(e) = set(c.stream, c.pct)
                {
                    tracing::warn!("the volume {} % of the game was not set: {e}", c.pct);
                }
            }
        });
    }
}

fn worked(mut p: Child) -> bool {
    let end = Instant::now() + LIMIT;
    loop {
        match p.try_wait() {
            Ok(Some(s)) => return s.success(),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = p.kill();
                let _ = p.wait();
                return false;
            }
        }
    }
}

#[cfg(test)]
#[path = "game_volume_tests.rs"]
mod tests;
