//! What the machine says of itself for `System` (Theme API 1.57): its battery, if it has one, and how it is on the
//! network. From sysfs and procfs alone, but for the strength of a Wi-Fi signal, which NetworkManager is asked for where
//! the kernel does not list it. A read takes a moment, so [`Watch`] makes it on a thread of its own, at most every
//! [`EVERY`]. SPDX-License-Identifier: GPL-3.0-only

use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// How long a read is good for.
pub const EVERY: Duration = Duration::from_secs(10);

/// `System.battery-pct`, `charging`, `net-ok`, `net-kind` and `net-level`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Machine {
    /// -1: there is no battery
    pub battery_pct: i32,
    /// it is being charged
    pub charging: bool,
    /// "" unknown, "wifi", "cable" or "none"
    pub net_kind: &'static str,
    /// 0 to 3 while `net_kind` is "wifi", else 0
    pub net_level: i32,
}

impl Machine {
    /// False only when it is known that there is no network.
    pub fn net_ok(&self) -> bool {
        self.net_kind != "none"
    }
}

fn line(p: &Path) -> String {
    std::fs::read_to_string(p)
        .map(|s| s.trim().to_owned())
        .unwrap_or_default()
}

fn entries(p: &Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(p)
        .map(|d| d.filter_map(|e| Some(e.ok()?.path())).collect())
        .unwrap_or_default()
}

/// The computer's own batteries (a controller's has the scope "Device"): the mean of them, and whether one charges.
fn battery(root: &Path) -> (i32, bool) {
    let (mut sum, mut n, mut charging) = (0, 0, false);
    for p in entries(&root.join("sys/class/power_supply")) {
        if line(&p.join("type")) != "Battery" || line(&p.join("scope")) == "Device" {
            continue;
        }
        if let Ok(pct) = line(&p.join("capacity")).parse::<i32>() {
            sum += pct.clamp(0, 100);
            n += 1;
            charging |= line(&p.join("status")) == "Charging";
        }
    }
    (if n == 0 { -1 } else { sum / n }, charging)
}

/// 0 to 3 from a signal in percent.
fn bars(pct: u32) -> i32 {
    match pct {
        75.. => 3,
        50.. => 2,
        25.. => 1,
        _ => 0,
    }
}

/// The interface the computer is on, of those that are a real device: the one of the default route with the lowest
/// metric, else one with a link (a cable before Wi-Fi). Returns its name and whether it is Wi-Fi; `Err(true)`: there are
/// devices and none has a link; `Err(false)`: there is no device to say anything about.
fn interface(root: &Path) -> Result<(String, bool), bool> {
    let real: Vec<(String, bool, bool)> = entries(&root.join("sys/class/net"))
        .iter()
        .filter(|p| p.join("device").exists())
        .filter_map(|p| {
            let name = p.file_name()?.to_str()?.to_owned();
            let wifi = p.join("wireless").exists() || p.join("phy80211").exists();
            Some((name, wifi, line(&p.join("carrier")) == "1"))
        })
        .collect();
    if real.is_empty() {
        return Err(false);
    }
    let up = |name: &str| real.iter().find(|r| r.0 == name && r.2);
    let routed = line(&root.join("proc/net/route"))
        .lines()
        .skip(1)
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            let metric: u32 = f.get(6)?.parse().ok()?;
            (f.get(1) == Some(&"00000000") && up(f[0]).is_some()).then(|| (metric, f[0].to_owned()))
        })
        .min();
    let found = match &routed {
        Some((_, name)) => up(name),
        None => {
            let mut linked: Vec<_> = real.iter().filter(|r| r.2).collect();
            linked.sort_by_key(|r| (r.1, r.0.clone()));
            linked.first().copied()
        }
    };
    found.map(|r| (r.0.clone(), r.1)).ok_or(true)
}

/// The signal of `name` as the kernel lists it, in percent.
fn listed_signal(root: &Path, name: &str) -> Option<u32> {
    let all = line(&root.join("proc/net/wireless"));
    let l = all
        .lines()
        .find_map(|l| l.trim_start().strip_prefix(name)?.strip_prefix(':'))?;
    let quality: f32 = l
        .split_whitespace()
        .nth(1)?
        .trim_end_matches('.')
        .parse()
        .ok()?;
    Some((quality / 70.0 * 100.0).clamp(0.0, 100.0) as u32)
}

/// NetworkManager's own figure for the network in use, without a new scan.
fn asked_signal() -> Option<u32> {
    let out = std::process::Command::new("nmcli")
        .args([
            "-t",
            "-f",
            "IN-USE,SIGNAL",
            "device",
            "wifi",
            "list",
            "--rescan",
            "no",
        ])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|l| l.strip_prefix("*:")?.trim().parse().ok())
}

/// One read under `root` ("/"). `asked`: the signal when the kernel does not list it; a signal nobody knows counts as
/// full, since the computer is on the network.
pub fn read_at(root: &Path, asked: impl FnOnce() -> Option<u32>) -> Machine {
    let (battery_pct, charging) = battery(root);
    let (net_kind, net_level) = match interface(root) {
        Ok((name, true)) => (
            "wifi",
            listed_signal(root, &name).or_else(asked).map_or(3, bars),
        ),
        Ok((_, false)) => ("cable", 0),
        Err(true) => ("none", 0),
        Err(false) => ("", 0),
    };
    Machine {
        battery_pct,
        charging,
        net_kind,
        net_level,
    }
}

/// Reads now and then, off the caller's thread.
#[derive(Default)]
pub struct Watch {
    next: Option<Instant>,
    coming: Option<Receiver<Machine>>,
}

impl Watch {
    /// To be called now and then: starts a read when one is due, and gives the answer once it is there. Nothing happens
    /// in a test run ([`crate::fakes_required`]).
    pub fn tick(&mut self, now: Instant) -> Option<Machine> {
        if let Some(rx) = &self.coming {
            let got = rx.try_recv();
            if !matches!(got, Err(std::sync::mpsc::TryRecvError::Empty)) {
                self.coming = None;
            }
            return got.ok();
        }
        if self.next.is_some_and(|t| now < t) || crate::fakes_required() {
            return None;
        }
        self.next = Some(now + EVERY);
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(read_at(Path::new("/"), asked_signal));
        });
        self.coming = Some(rx);
        None
    }

    /// A read is on its way: look again soon.
    pub fn pending(&self) -> bool {
        self.coming.is_some()
    }
}

#[cfg(test)]
#[path = "machine_tests.rs"]
mod tests;
