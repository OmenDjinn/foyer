//! The controllers that are really there, and their batteries.
//!
//! Read from the kernel only (`/sys/class/input`), never from the pads the console plays with: InputPlumber's
//! virtual pads come and go with every change of a layout, and its virtual DualSense says 100 % whatever the real
//! one has. A pad has the same key as in [`crate::inputplumber`], so a battery finds its row by key.
//!
//! The battery is the kernel's (`power_supply` of the pad's own device). The pads of GameSir's 2.4 GHz dongle have
//! none there and are asked over the dongle's vendor channel instead, with one read-only question. That protocol was
//! worked out by Deadband (<https://github.com/broroeror/deadband>, MIT, © 2026 broroeror); only its facts are used here.
//! SPDX-License-Identifier: GPL-3.0-only

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::inputplumber::{Saved, device_sort_key, pad_key, pad_model, short_pad_name};

/// At this charge and below a pad that does not charge is low.
pub const LOW: u8 = 15;

/// How full a battery is when its pad gives only a word (`capacity_level`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Level {
    /// nearly empty
    Critical,
    /// low
    Low,
    /// between low and high
    Normal,
    /// high
    High,
    /// full
    Full,
}

/// What is known of a pad's battery. A pad with nothing known has no `Battery`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Battery {
    /// 0 to 100, `None` when the pad does not say.
    pub percent: Option<u8>,
    /// The word of a pad that gives no number.
    pub level: Option<Level>,
    /// It is being charged.
    pub charging: bool,
}

impl Battery {
    /// A battery at `percent` that does not charge.
    pub fn at(percent: u8) -> Battery {
        Battery {
            percent: Some(percent.min(100)),
            level: None,
            charging: false,
        }
    }

    /// `Input.pad-battery`: the percent, -1 when there is no number.
    pub fn number(&self) -> i32 {
        self.percent.map_or(-1, i32::from)
    }

    /// The bars of the battery sign, 0 to 3; -1 when the charge is not known (it charges).
    pub fn bars(&self) -> i32 {
        match (self.percent, self.level) {
            (Some(p), _) if p < 10 => 0,
            (Some(p), _) if p < 40 => 1,
            (Some(p), _) if p < 75 => 2,
            (Some(_), _) => 3,
            (None, Some(Level::Critical)) => 0,
            (None, Some(Level::Low)) => 1,
            (None, Some(Level::Normal)) => 2,
            (None, Some(Level::High | Level::Full)) => 3,
            (None, None) => -1,
        }
    }

    /// The charge alone, for the narrow place beside the pad sign: "95 %", "Low", "Charging".
    pub fn short(&self) -> String {
        match (self.percent, self.level) {
            (Some(p), _) => format!("{p} %"),
            (None, Some(Level::Critical)) => "Very low".into(),
            (None, Some(Level::Low)) => "Low".into(),
            (None, Some(Level::Normal)) => "Medium".into(),
            (None, Some(Level::High)) => "High".into(),
            (None, Some(Level::Full)) => "Full".into(),
            (None, None) => "Charging".into(),
        }
    }

    /// The charge in a list: "95 %", "Charging, 40 %", "Charging".
    pub fn text(&self) -> String {
        if self.charging && self.bars() >= 0 {
            return format!("Charging, {}", self.short());
        }
        self.short()
    }

    /// It is nearly empty and does not charge.
    pub fn low(&self) -> bool {
        !self.charging
            && match (self.percent, self.level) {
                (Some(p), _) => p <= LOW,
                (None, Some(l)) => l <= Level::Low,
                (None, None) => false,
            }
    }

    /// Far enough from low that the next fall is worth a new warning.
    fn recovered(&self) -> bool {
        self.charging
            || match (self.percent, self.level) {
                (Some(p), _) => p >= LOW + 10,
                (None, Some(l)) => l >= Level::Normal,
                (None, None) => false,
            }
    }
}

/// A controller that is connected to the PC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PadSeen {
    /// The key [`crate::inputplumber::Pad::key`] has.
    pub key: String,
    /// Its evdev node, "/dev/input/event25".
    pub node: String,
    /// What the lists call it.
    pub name: String,
    /// Its battery, `None` when nothing is known.
    pub battery: Option<Battery>,
    /// Which controller it is for a picture ([`crate::inputplumber::pad_model`]), from the name it gives itself.
    #[serde(default)]
    pub model: String,
    /// It last had input, as the console knows it ([`set_last`]): only in the file for the overlay, which has seen no
    /// press yet when it opens.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub last: bool,
}

/// The battery of the pad `key`.
pub fn battery_of(seen: &[PadSeen], key: &str) -> Option<Battery> {
    seen.iter().find(|p| p.key == key).and_then(|p| p.battery)
}

/// The pad in use: the one that last had input (by key, or marked so). Before any has, the first one whose battery is
/// known, else the first one.
pub fn pad_in_use<'a>(seen: &'a [PadSeen], last: Option<&str>) -> Option<&'a PadSeen> {
    last.and_then(|k| seen.iter().find(|p| p.key == k))
        .or_else(|| seen.iter().find(|p| p.last))
        .or_else(|| seen.iter().find(|p| p.battery.is_some()))
        .or_else(|| seen.first())
}

// ---- the kernel

/// `BTN_SOUTH`: what makes an event node a game pad (the rule of [`crate::inputplumber`] too).
const BTN_SOUTH: usize = 0x130;
const BUS_BLUETOOTH: &str = "0005";

fn text(p: &Path) -> Option<String> {
    let t = std::fs::read_to_string(p).ok()?;
    Some(t.trim().to_owned())
}

/// Whether bit `n` is set in a sysfs capability line (64 bit hex words, the highest first).
fn has_bit(words: &str, n: usize) -> bool {
    words
        .split_whitespace()
        .rev()
        .nth(n / 64)
        .and_then(|w| u64::from_str_radix(w, 16).ok())
        .is_some_and(|w| w >> (n % 64) & 1 == 1)
}

/// A device a program made: InputPlumber's and Steam's pads. BlueZ makes the nodes of a real Bluetooth pad the same
/// way (uhid), told apart by the bus. A pad on the kernel's virtual USB port (vhci) is made too: a DualSense with a
/// sound card, for the haptics of a Bluetooth one, which says 5 % whatever the real one has.
fn made_by_a_program(real: &Path, bus: &str) -> bool {
    let p = real.to_string_lossy();
    p.contains("/vhci_hcd")
        || p.contains("/devices/virtual/") && !(p.contains("/uhid/") && bus == BUS_BLUETOOTH)
}

fn parse_level(t: &str) -> Option<Level> {
    Some(match t {
        "Critical" => Level::Critical,
        "Low" => Level::Low,
        "Normal" => Level::Normal,
        "High" => Level::High,
        "Full" => Level::Full,
        _ => return None,
    })
}

/// A `power_supply` folder's battery. The status "Unknown" means no report of the pad came yet: hid-playstation says
/// 100 % until then, so nothing is known.
fn read_supply(dir: &Path) -> Option<Battery> {
    let status = text(&dir.join("status")).unwrap_or_default();
    if status == "Unknown" {
        return None;
    }
    let b = Battery {
        percent: text(&dir.join("capacity"))
            .and_then(|t| t.parse::<u8>().ok())
            .map(|p| p.min(100)),
        level: text(&dir.join("capacity_level")).and_then(|t| parse_level(&t)),
        charging: status == "Charging",
    };
    (b.bars() >= 0 || b.charging).then_some(b)
}

/// The kernel's battery of the input device at `real`: the `power_supply` of the device it belongs to, which is a
/// parent of it at most three folders up and never above the pad's own USB device.
fn kernel_battery(real: &Path) -> Option<Battery> {
    let mut at = real;
    for _ in 0..3 {
        at = at.parent()?;
        if let Ok(all) = std::fs::read_dir(at.join("power_supply")) {
            let mut dirs: Vec<PathBuf> = all.flatten().map(|e| e.path()).collect();
            dirs.sort();
            if let Some(b) = dirs.iter().find_map(|d| read_supply(d)) {
                return Some(b);
            }
        }
        if at.join("idVendor").exists() {
            return None;
        }
    }
    None
}

/// A pad as found, with what is needed to ask it for its battery.
struct Found {
    seen: PadSeen,
    real: PathBuf,
    vendor: String,
    product: String,
}

/// Every real pad under `sys` (`/sys`), in the order of their nodes, with the kernel's batteries.
fn find(sys: &Path) -> Vec<Found> {
    let Ok(all) = std::fs::read_dir(sys.join("class/input")) else {
        return Vec::new();
    };
    let mut nodes: Vec<String> = all
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.starts_with("event"))
        .collect();
    nodes.sort_by_key(|n| device_sort_key(n));
    let mut count: HashMap<String, usize> = HashMap::new();
    let mut out = Vec::new();
    for n in nodes {
        let dev = sys.join("class/input").join(&n).join("device");
        let get = |f: &str| text(&dev.join(f)).unwrap_or_default();
        if !has_bit(&get("capabilities/key"), BTN_SOUTH) {
            continue;
        }
        let Ok(real) = std::fs::canonicalize(&dev) else {
            continue;
        };
        if made_by_a_program(&real, &get("id/bustype")) {
            continue;
        }
        let (vendor, product) = (get("id/vendor"), get("id/product"));
        // two pads with one key: the second is "#2", as in the state of InputPlumber
        let mut key = pad_key(&vendor, &product, &get("uniq"), &get("phys"));
        let k = count.entry(key.clone()).or_insert(0);
        *k += 1;
        if *k > 1 {
            key = format!("{key}#{k}");
        }
        let own_name = get("name");
        let name = short_pad_name(&own_name);
        out.push(Found {
            seen: PadSeen {
                model: pad_model(&key, &own_name).to_owned(),
                last: false,
                key,
                node: format!("/dev/input/{n}"),
                name: if name.is_empty() {
                    "Controller".into()
                } else {
                    name
                },
                battery: kernel_battery(&real),
            },
            real,
            vendor,
            product,
        });
    }
    out
}

// ---- GameSir's dongle

const GAMESIR: &str = "3537";
/// The products that answer: the 2.4 GHz dongle and the wired Nova 2 Lite. (The G7 Pro is not one of them: its way
/// takes the pad away from the game.)
const GAMESIR_ASK: [&str; 2] = ["1098", "100f"];
/// The start of the report descriptor of the channel that answers (the vendor usage page 0xFF7A).
const VENDOR_PAGE: [u8; 3] = [0x06, 0x7a, 0xff];
const REPLY: usize = 64;
/// How long the pad has to answer.
const ASK_WAIT: Duration = Duration::from_millis(300);

/// The vendor channel of the USB device the input device at `real` belongs to, as "hidraw13".
fn vendor_channel(real: &Path) -> Option<String> {
    let usb = real.ancestors().find(|a| a.join("idVendor").exists())?;
    let dirs = |p: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(p)
            .map(|d| d.flatten().map(|e| e.path()).collect())
            .unwrap_or_default()
    };
    // <usb>/<interface>/<hid device>/hidraw/hidrawN
    dirs(usb)
        .iter()
        .flat_map(|i| dirs(i))
        .filter(|hid| {
            std::fs::read(hid.join("report_descriptor"))
                .is_ok_and(|d| d.windows(VENDOR_PAGE.len()).any(|w| w == VENDOR_PAGE))
        })
        .flat_map(|hid| dirs(&hid.join("hidraw")))
        .find_map(|h| h.file_name()?.to_str().map(str::to_owned))
}

/// The battery in an answer to the device question; `None` for any other report.
fn parse_gamesir(r: &[u8]) -> Option<Battery> {
    if r.len() < 19 || r[0] != 0x01 || r[1] == 0 || r[16..18] != [0x04, 0x02] {
        return None;
    }
    match r[18] {
        0xff => Some(Battery {
            percent: None,
            level: None,
            charging: true,
        }),
        p if p <= 100 => Some(Battery::at(p)),
        _ => None,
    }
}

/// Ask the pad behind the vendor channel `dev` ("/dev/hidraw13") for its battery: one question that changes nothing.
fn ask_gamesir(dev: &Path) -> Option<Battery> {
    use std::io::{Read, Write};
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
        .open(dev)
        .map_err(|e| tracing::debug!("pads: {}: {e}", dev.display()))
        .ok()?;
    // report number 0, then the question 01 01 00 and zeros
    let mut q = [0u8; REPLY + 1];
    q[1] = 0x01;
    q[2] = 0x01;
    f.write_all(&q).ok()?;
    let end = Instant::now() + ASK_WAIT;
    let mut buf = [0u8; REPLY];
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        let mut p = libc::pollfd {
            fd: f.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one valid pollfd, for the length of the call
        let n = unsafe { libc::poll(&mut p, 1, left.as_millis().max(1) as libc::c_int) };
        if n <= 0 || p.revents & libc::POLLIN == 0 {
            return None;
        }
        match f.read(&mut buf) {
            Ok(n) => {
                if let Some(b) = parse_gamesir(&buf[..n]) {
                    return Some(b);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => return None,
        }
    }
}

// ---- the look

/// How often the kernel's batteries are read while no pad comes or goes.
const EVERY: Duration = Duration::from_secs(10);
/// How often a GameSir pad is asked.
const ASK_EVERY: Duration = Duration::from_secs(60);
/// A pad whose battery is not known yet is looked at at every call for this long.
const YOUNG: Duration = Duration::from_secs(6);
/// Questions in a row without an answer after which the last charge is forgotten.
const ASK_FAILS: u8 = 3;

/// What was last heard from a pad that is asked.
#[derive(Default)]
struct Asked {
    at: Option<Duration>,
    battery: Option<Battery>,
    fails: u8,
}

/// Looks for the pads. Meant to be called about once a second: it reads the names of the input nodes each time and
/// everything else only when they changed or it is time.
pub struct Scanner {
    sys: PathBuf,
    dev: PathBuf,
    names: Vec<String>,
    looked: Option<Duration>,
    changed: Duration,
    /// a pad without a known battery is there
    unknown: bool,
    asked: BTreeMap<String, Asked>,
}

impl Default for Scanner {
    fn default() -> Self {
        Scanner::at("/sys", "/dev")
    }
}

impl Scanner {
    fn at(sys: impl Into<PathBuf>, dev: impl Into<PathBuf>) -> Scanner {
        Scanner {
            sys: sys.into(),
            dev: dev.into(),
            names: Vec::new(),
            looked: None,
            changed: Duration::ZERO,
            unknown: false,
            asked: BTreeMap::new(),
        }
    }

    /// The pads now, `None` when it was not time to look. `now` counts from any fixed start.
    pub fn look(&mut self, now: Duration) -> Option<Vec<PadSeen>> {
        let mut names: Vec<String> = std::fs::read_dir(self.sys.join("class/input"))
            .map(|d| {
                d.flatten()
                    .filter_map(|e| e.file_name().into_string().ok())
                    .filter(|n| n.starts_with("event"))
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        if names != self.names {
            self.names = names;
            self.changed = now;
        } else if let Some(t) = self.looked
            && now.saturating_sub(t) < EVERY
            && !(self.unknown && now.saturating_sub(self.changed) < YOUNG)
        {
            return None;
        }
        self.looked = Some(now);
        let found = find(&self.sys);
        self.asked
            .retain(|k, _| found.iter().any(|f| f.seen.key == *k));
        let out: Vec<PadSeen> = found
            .into_iter()
            .map(|mut f| {
                if f.seen.battery.is_none()
                    && f.vendor == GAMESIR
                    && GAMESIR_ASK.contains(&f.product.as_str())
                {
                    f.seen.battery = self.ask(&f, now);
                }
                f.seen
            })
            .collect();
        self.unknown = out.iter().any(|p| p.battery.is_none());
        Some(out)
    }

    fn ask(&mut self, f: &Found, now: Duration) -> Option<Battery> {
        let a = self.asked.entry(f.seen.key.clone()).or_default();
        // one that has not answered yet is asked again soon, but not for ever
        let wait = if a.battery.is_none() && a.fails < ASK_FAILS {
            Duration::from_secs(1)
        } else {
            ASK_EVERY
        };
        if a.at.is_some_and(|t| now.saturating_sub(t) < wait) {
            return a.battery;
        }
        a.at = Some(now);
        match vendor_channel(&f.real).and_then(|h| ask_gamesir(&self.dev.join(h))) {
            Some(b) => {
                a.battery = Some(b);
                a.fails = 0;
            }
            None => {
                a.fails = a.fails.saturating_add(1);
                if a.fails >= ASK_FAILS {
                    a.battery = None;
                }
            }
        }
        a.battery
    }
}

/// The names the player gave the pads, in place of the devices' own.
pub fn use_given_names(seen: &mut [PadSeen], saved: &Saved) {
    for p in seen {
        if let Some(n) = saved
            .pad(&p.key)
            .and_then(|x| x.name.as_deref())
            .map(str::trim)
            .filter(|n| !n.is_empty())
        {
            p.name = n.to_owned();
        }
    }
}

// ---- what is worth a notice

/// Something the player is told of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A pad came, with its battery if it is known.
    Connected(String, Option<Battery>),
    /// A pad went.
    Disconnected(String),
    /// The battery of a pad is nearly empty.
    Low(String, Battery),
}

/// Pads that are there when the console starts, and those of the first moments, are not news.
const QUIET: Duration = Duration::from_secs(4);
/// The same after the computer slept: a Bluetooth pad is gone by then, and a receiver takes its time to come back.
const QUIET_AWAKE: Duration = Duration::from_secs(10);
/// A pad that is gone for less was not gone (a node that is made again, a link that dropped for a moment).
const GONE: Duration = Duration::from_millis(2500);
/// How long a new pad's battery is waited for before the pad is announced without it.
const SETTLE: Duration = Duration::from_millis(2500);

struct Known {
    name: String,
    since: Duration,
    gone: Option<Duration>,
    /// its coming was told, or needed no telling
    told: bool,
    /// the low battery was told
    warned: bool,
}

/// Turns looks into [`Event`]s.
#[derive(Default)]
pub struct Tracker {
    /// until then a pad that comes or goes is no news
    quiet: Option<Duration>,
    known: BTreeMap<String, Known>,
}

impl Tracker {
    /// The computer slept and is awake since `now`.
    pub fn woke(&mut self, now: Duration) {
        self.quiet = Some(now + QUIET_AWAKE);
    }

    /// The pads at `now`. Called again and again, with the same pads when nothing was looked at in between: the
    /// waiting times pass here. `off` says whether the pad (its key) was turned off by the player just now.
    pub fn observe(
        &mut self,
        seen: &[PadSeen],
        now: Duration,
        off: &dyn Fn(&str) -> bool,
    ) -> Vec<Event> {
        let quiet = now < *self.quiet.get_or_insert(now + QUIET);
        let mut out = Vec::new();
        for p in seen {
            let k = self.known.entry(p.key.clone()).or_insert_with(|| Known {
                name: String::new(),
                since: now,
                gone: None,
                told: quiet,
                warned: false,
            });
            k.gone = None;
            k.name.clone_from(&p.name);
            if !k.told && (p.battery.is_some() || now.saturating_sub(k.since) >= SETTLE) {
                k.told = true;
                k.warned = p.battery.is_some_and(|b| b.low());
                out.push(Event::Connected(p.name.clone(), p.battery));
            }
            if let Some(b) = p.battery {
                if b.recovered() {
                    k.warned = false;
                } else if b.low() && k.told && !k.warned && !quiet {
                    k.warned = true;
                    out.push(Event::Low(p.name.clone(), b));
                }
            }
        }
        self.known.retain(|key, k| {
            if seen.iter().any(|p| p.key == *key) {
                return true;
            }
            if now.saturating_sub(*k.gone.get_or_insert(now)) < GONE {
                return true;
            }
            if k.told && !quiet && !off(key) {
                out.push(Event::Disconnected(k.name.clone()));
            }
            false
        });
        out
    }
}

/// How long the computer has slept since it started. More than at the look before: it slept in between.
pub fn slept() -> Duration {
    let at = |clock| {
        let mut t = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: `t` is a valid timespec for the call to fill.
        unsafe { libc::clock_gettime(clock, &mut t) };
        Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
    };
    let awake = at(libc::CLOCK_MONOTONIC);
    at(libc::CLOCK_BOOTTIME).saturating_sub(awake)
}

/// A notice: its text, and whether it is a warning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// The words.
    pub text: String,
    /// A low battery.
    pub warn: bool,
    /// The battery the words tell of; none: they tell of none, or of several.
    pub battery: Option<Battery>,
}

impl Said {
    /// A pad came or went.
    fn news(text: String) -> Said {
        Said {
            text,
            warn: false,
            battery: None,
        }
    }
}

/// The notices for what happened at one look: pads that came or went together share one.
pub fn say(events: &[Event]) -> Vec<Said> {
    let mut out = Vec::new();
    let mut together = |names: Vec<&str>, did: &str| match names[..] {
        [] => {}
        [a] => out.push(Said::news(format!("{a} {did}"))),
        [a, b] => out.push(Said::news(format!("{a} and {b} {did}"))),
        _ => out.push(Said::news(format!("{} controllers {did}", names.len()))),
    };
    let gone = events.iter().filter_map(|e| match e {
        Event::Disconnected(n) => Some(n.as_str()),
        _ => None,
    });
    together(gone.collect(), "disconnected");
    let came: Vec<(&str, Option<Battery>)> = events
        .iter()
        .filter_map(|e| match e {
            Event::Connected(n, b) => Some((n.as_str(), *b)),
            _ => None,
        })
        .collect();
    if came.len() > 1 {
        together(came.iter().map(|c| c.0).collect(), "connected");
    }
    let alone = came.len() == 1;
    for (n, b) in came {
        match b {
            Some(b) if b.low() && alone => out.push(Said {
                text: format!("{n} connected \u{b7} battery low, {}", b.short()),
                warn: true,
                battery: Some(b),
            }),
            Some(b) if b.low() => out.push(low_said(n, b)),
            Some(b) if alone => out.push(Said {
                text: format!("{n} connected \u{b7} {}", b.text()),
                warn: false,
                battery: Some(b),
            }),
            None if alone => out.push(Said::news(format!("{n} connected"))),
            _ => {}
        }
    }
    for e in events {
        if let Event::Low(n, b) = e {
            out.push(low_said(n, *b));
        }
    }
    out
}

fn low_said(name: &str, b: Battery) -> Said {
    Said {
        text: match b.percent {
            Some(p) => format!("{name} battery low \u{b7} {p} %"),
            None => format!("{name} battery low"),
        },
        warn: true,
        battery: Some(b),
    }
}

// ---- pads the player turned off

/// A pad that was told to turn off and is still there after this was not turned off.
const OFF_WITHIN_MS: u64 = 15_000;

/// The pads turned off a moment ago, in a file: the overlay turns pads off too, and the watcher is in the console.
struct TurnedOff(PathBuf);

impl TurnedOff {
    fn here() -> TurnedOff {
        TurnedOff(lco_core::guide::runtime_dir().join("pads-off.json"))
    }

    /// Those of the last moments at `now` (ms since 1970).
    fn list(&self, now: u64) -> Vec<(String, u64)> {
        let l: Vec<(String, u64)> = std::fs::read(&self.0)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        l.into_iter()
            .filter(|(_, at)| now.abs_diff(*at) < OFF_WITHIN_MS)
            .collect()
    }

    fn add(&self, key: &str, now: u64) {
        let mut l = self.list(now);
        l.retain(|(k, _)| k != key);
        l.push((key.to_owned(), now));
        let put = serde_json::to_vec(&l)
            .map_err(std::io::Error::other)
            .and_then(|b| crate::atomic::atomic_write(&self.0, &b));
        if let Err(e) = put {
            tracing::warn!("pads: a pad turned off was not noted: {e}");
        }
    }

    fn has(&self, key: &str, now: u64) -> bool {
        self.list(now).iter().any(|(k, _)| k == key)
    }
}

/// The player turned the pad `key` off here and is told so already: its going is no news.
pub fn turned_off(key: &str) {
    TurnedOff::here().add(key, lco_core::guide::unix_ms());
}

/// Whether [`turned_off`] was said of the pad a moment ago, by this process or the overlay.
pub fn was_turned_off(key: &str) -> bool {
    TurnedOff::here().has(key, lco_core::guide::unix_ms())
}

// ---- for the rest of the console, and for the overlay

static NOW: Mutex<Vec<PadSeen>> = Mutex::new(Vec::new());

/// Test runs: the pads and batteries to show, "key=95" or "key=40+" (it charges) with commas between them.
pub const ENV_FAKE: &str = "LCO_FAKE_PAD_BATTERY";

/// The list of [`ENV_FAKE`].
fn parse_fake(v: &str) -> Vec<PadSeen> {
    v.split(',')
        .filter_map(|p| {
            let (key, val) = p.trim().split_once('=')?;
            let mut b = Battery::at(val.trim_end_matches('+').parse().ok()?);
            b.charging = val.ends_with('+');
            Some(PadSeen {
                key: key.to_owned(),
                node: String::new(),
                name: key.to_owned(),
                battery: Some(b),
                model: pad_model(key, "").to_owned(),
                last: false,
            })
        })
        .collect()
}

/// What a walk of the console put in the place of [`ENV_FAKE`].
static FAKE: Mutex<Option<String>> = Mutex::new(None);

/// Test runs: another list than the one of [`ENV_FAKE`], in the same form. Without fakes it does nothing.
pub fn set_fake(list: &str) {
    *FAKE.lock().unwrap_or_else(|e| e.into_inner()) = Some(list.to_owned());
}

/// The pads as last seen by the watcher of this process (test runs: [`ENV_FAKE`]).
pub fn now() -> Vec<PadSeen> {
    if crate::fakes_required() {
        let put = FAKE.lock().unwrap_or_else(|e| e.into_inner()).clone();
        return put
            .or_else(|| std::env::var(ENV_FAKE).ok())
            .map(|v| parse_fake(&v))
            .unwrap_or_default();
    }
    NOW.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Where the console leaves the pads for the overlay.
pub fn shared_path() -> PathBuf {
    lco_core::guide::runtime_dir().join("pads.json")
}

/// The watcher saw `seen`: keep it for [`now`], and leave it for the overlay.
pub fn publish(seen: &[PadSeen]) {
    *NOW.lock().unwrap_or_else(|e| e.into_inner()) = seen.to_vec();
    share();
}

/// The key of the pad that last had input ([`PadSeen::last`]).
static LAST: Mutex<Option<String>> = Mutex::new(None);

/// Another pad had input: the overlay is told, so it opens with the right one.
pub fn set_last(key: Option<String>) {
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if *last == key {
        return;
    }
    *last = key;
    drop(last);
    share();
}

/// `seen` with the pad `last` marked.
fn marked(mut seen: Vec<PadSeen>, last: Option<&str>) -> Vec<PadSeen> {
    for p in &mut seen {
        p.last = Some(p.key.as_str()) == last;
    }
    seen
}

/// Writes the file for the overlay. One at a time, so the newer state is the one that stays.
fn share() {
    static WRITE: Mutex<()> = Mutex::new(());
    let _one = WRITE.lock().unwrap_or_else(|e| e.into_inner());
    let seen = NOW.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let last = LAST.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let put = serde_json::to_vec(&marked(seen, last.as_deref()))
        .map_err(std::io::Error::other)
        .and_then(|b| crate::atomic::atomic_write(&shared_path(), &b));
    if let Err(e) = put {
        tracing::warn!("pads: batteries not written: {e}");
    }
}

/// What the console left at `path` (the overlay reads it; test runs: [`ENV_FAKE`]).
pub fn read_shared(path: &Path) -> Vec<PadSeen> {
    if crate::fakes_required() {
        return now();
    }
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "pad_battery_tests.rs"]
mod tests;
