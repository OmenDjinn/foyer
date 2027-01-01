//! The system itself: which one, the desktop, updates, graphics, memory.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use super::distro::{self, Distro};
use super::programs::runs;
use crate::host::Host;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Updates {
    #[default]
    NotChecked,
    None,
    Waiting(usize),
}

/// pacman's lock file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Lock {
    #[default]
    Free,
    /// A package program is at work.
    Busy,
    /// The file is there and no package program runs: an earlier one was cut off.
    Left,
}

/// May this user install packages?
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Sudo {
    #[default]
    Ready,
    /// There is no sudo on the PC.
    Missing,
    /// The user is in none of the groups that usually may use it. sudo itself is not asked: it would report a refusal
    /// to the administrator.
    Unsure,
}

/// What installs packages here.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tool {
    /// pacman, on a system that Foyer Setup knows (`distro`).
    Pacman,
    Apt,
    Dnf,
    /// Something else, or a system whose files cannot be changed.
    #[default]
    Unknown,
}

impl Tool {
    fn of(host: &dyn Host, arch: bool, like: &str) -> Tool {
        let is = |names: [&str; 2]| like.split_whitespace().any(|l| names.contains(&l));
        let has = |p: &str| host.which(p).is_some();
        // such a system is put together elsewhere, and dnf only says so
        let fixed = host.exists(Path::new("/run/ostree-booted"));
        match () {
            () if arch => Tool::Pacman,
            () if is(["debian", "ubuntu"]) && has("apt-get") => Tool::Apt,
            () if is(["fedora", "rhel"]) && has("dnf") && !fixed => Tool::Dnf,
            () => Tool::Unknown,
        }
    }

    /// The group whose members may use sudo.
    pub(crate) fn group(self) -> &'static str {
        match self {
            Tool::Apt => "sudo",
            _ => "wheel",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct System {
    pub tool: Tool,
    /// One of the systems Foyer Setup installs on (`distro`), with pacman. Other relatives (SteamOS, BlackArch and the
    /// rest) do not count: nothing was looked at there.
    pub arch: bool,
    /// What differs from Arch there. Means nothing when `arch` is off.
    pub distro: &'static Distro,
    /// The system's own name for itself.
    pub name: String,
    /// `XDG_CURRENT_DESKTOP`
    pub desktop: String,
    pub kde: bool,
    pub gnome: bool,
    /// KDE Plasma 5, whose windows cannot be told what Foyer tells those of Plasma 6.
    pub old_plasma: bool,
    pub wayland: bool,
    /// Can a program draw over a game? `None`: the desktop could not be asked.
    pub layer_shell: Option<bool>,
    pub updates: Updates,
    pub lock: Lock,
    pub sudo: Sudo,
    /// The login name; `$USER` for the shell to fill in where it cannot be told.
    pub user: String,
    /// The user is in the group that may use sudo.
    pub in_group: bool,
    /// The newer kernel or graphics driver is installed and not running yet.
    pub restart: bool,
    pub multilib: bool,
    /// The multilib list is there, commented out.
    pub multilib_commented: bool,
    pub aur: Option<&'static str>,
    pub locale_utf8: bool,
    pub locale_commented: bool,
}

impl System {
    /// The AUR helper that is here, else the one to get.
    pub(crate) fn helper(&self) -> &'static str {
        self.aur.or(self.distro.helper).unwrap_or("paru")
    }

    /// Was Foyer tried on a desktop like this one? Elsewhere nothing says "Ready to play".
    pub fn tested_desktop(&self) -> bool {
        self.kde && self.wayland && !self.old_plasma
    }

    /// The desktop, as it is called on screen.
    pub(crate) fn desktop_name(&self) -> String {
        match (self.kde, self.gnome) {
            (true, _) => "KDE Plasma".to_owned(),
            (_, true) => "GNOME".to_owned(),
            _ if self.desktop.is_empty() => "Unknown desktop".to_owned(),
            _ => self.desktop.clone(),
        }
    }
}

fn os_value(text: &str, key: &str) -> String {
    text.lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v.trim_matches(['"', '\'']).to_owned())
        .unwrap_or_default()
}

fn section_on(conf: &str, name: &str) -> bool {
    let head = format!("[{name}]");
    conf.lines().any(|l| l.trim() == head)
}

fn updates(host: &dyn Host) -> Updates {
    // checkupdates reads a copy of the lists in /tmp, so the system's own are not moved
    match host.run("checkupdates", &[], Duration::from_secs(25)) {
        // the packages pacman is told to leave alone stay in the list for ever
        Some((0, out)) => match out
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.ends_with("[ignored]"))
            .count()
        {
            0 => Updates::None,
            n => Updates::Waiting(n),
        },
        Some((2, _)) => Updates::None,
        _ if host.which("checkupdates").is_none() && upgraded_lately(host) => Updates::None,
        _ => Updates::NotChecked,
    }
}

/// Without `checkupdates`, pacman's own log still tells of a full upgrade done anywhere in the last day.
fn upgraded_lately(host: &dyn Host) -> bool {
    let Some(log) = host.read_end(Path::new("/var/log/pacman.log")) else {
        return false;
    };
    let Some(at) = log.rfind("starting full system upgrade") else {
        return false;
    };
    let line = log[..at].rfind('\n').map_or(0, |i| i + 1);
    // each run of pacman starts with this line: what a later one installed says nothing about the upgrade
    let own = log[at..].split("[PACMAN] Running ").next();
    own.is_some_and(|o| o.contains("transaction completed"))
        && log_time(&log[line..at]).is_some_and(|t| host.now().saturating_sub(t) < 24 * 3600)
}

/// Seconds since 1970 of a log line's `[2026-12-29T10:00:00+0100]`.
fn log_time(line: &str) -> Option<u64> {
    let stamp = line.strip_prefix('[')?.get(..24)?;
    let part = |at: std::ops::Range<usize>| stamp.get(at)?.parse::<i64>().ok();
    let (year, month, day) = (part(0..4)?, part(5..7)?, part(8..10)?);
    // days from the civil date, with the year starting in March
    let year = year - i64::from(month <= 2);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = year.div_euclid(400) * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year
        - 719_468;
    let sign = if stamp.get(19..20)? == "-" { -1 } else { 1 };
    let zone = sign * (part(20..22)? * 3600 + part(22..24)? * 60);
    u64::try_from(days * 86_400 + part(11..13)? * 3600 + part(14..16)? * 60 + part(17..19)? - zone)
        .ok()
}

/// Programs that hold pacman's lock while they work.
const PACKAGE_TOOLS: [&str; 8] = [
    "pacman",
    "paru",
    "yay",
    "pamac",
    "pamac-daemon",
    "pamac-manager",
    "packagekitd",
    "octopi",
];

fn lock(host: &dyn Host, procs: &[Vec<String>]) -> Lock {
    if !host.exists(Path::new("/var/lib/pacman/db.lck")) {
        return Lock::Free;
    }
    // where a user may not see the system's processes, nobody can say that none runs
    let sees_all = host.read(Path::new("/proc/1/cmdline")).is_some();
    if !sees_all || PACKAGE_TOOLS.iter().any(|t| runs(procs, t)) {
        Lock::Busy
    } else {
        Lock::Left
    }
}

fn sudo(host: &dyn Host) -> Sudo {
    if host.which("sudo").is_none() {
        return Sudo::Missing;
    }
    match host.run("id", &["-nG"], Duration::from_secs(4)) {
        Some((0, out))
            if !out
                .split_whitespace()
                .any(|g| matches!(g, "wheel" | "sudo" | "admin" | "root")) =>
        {
            Sudo::Unsure
        }
        _ => Sudo::Ready,
    }
}

fn user(host: &dyn Host) -> String {
    host.run("id", &["-un"], Duration::from_secs(4))
        .filter(|(code, _)| *code == 0)
        .map(|(_, out)| out.trim().to_owned())
        // it goes on a command line that runs as root
        .filter(|n| {
            !n.is_empty()
                && n.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
        })
        .unwrap_or_else(|| "$USER".into())
}

fn in_group(host: &dyn Host, group: &str) -> bool {
    host.run("id", &["-nG"], Duration::from_secs(4))
        .is_some_and(|(_, out)| out.split_whitespace().any(|g| g == group))
}

/// The package of the NVIDIA driver. An older branch has one of its own (`nvidia-470xx-utils`).
fn nvidia_package(installed: &BTreeMap<String, String>) -> &str {
    installed
        .keys()
        .find(|n| n.starts_with("nvidia-") && n.split('-').any(|p| p == "utils"))
        .map_or("nvidia-utils", String::as_str)
}

/// `595.80.01` from the loaded NVIDIA module.
fn loaded_nvidia(host: &dyn Host) -> Option<String> {
    let text = host.read(Path::new("/proc/driver/nvidia/version"))?;
    text.lines()
        .next()?
        .split_whitespace()
        .find(|w| w.starts_with(|c: char| c.is_ascii_digit()) && w.matches('.').count() >= 1)
        .map(str::to_owned)
}

/// Did an update bring a kernel or a graphics driver that only runs after a restart?
fn restart_needed(host: &dyn Host, installed: &BTreeMap<String, String>) -> bool {
    // an updated kernel takes away the running one's modules (a system without that folder says nothing)
    let kernel = host
        .read(Path::new("/proc/sys/kernel/osrelease"))
        .is_some_and(|r| {
            let all = Path::new("/usr/lib/modules");
            !r.trim().is_empty() && host.exists(all) && !host.exists(&all.join(r.trim()))
        });
    let driver = loaded_nvidia(host).is_some_and(|running| {
        installed
            .get(nvidia_package(installed))
            .and_then(|v| v.rsplit(':').next()?.split('-').next())
            .is_some_and(|v| v != running)
    });
    kernel || driver
}

pub(super) fn gather(
    host: &dyn Host,
    installed: &BTreeMap<String, String>,
    procs: &[Vec<String>],
) -> System {
    let os = host.read(Path::new("/etc/os-release")).unwrap_or_default();
    let id = os_value(&os, "ID");
    let distro = distro::of(&id).filter(|_| host.which("pacman").is_some());
    let arch = distro.is_some();
    let tool = Tool::of(host, arch, &format!("{id} {}", os_value(&os, "ID_LIKE")));
    let desktop = host.env("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let is = |name: &str| desktop.split(':').any(|d| d.eq_ignore_ascii_case(name));
    let conf = host.read(Path::new("/etc/pacman.conf")).unwrap_or_default();
    let (updates, globals, locales) = std::thread::scope(|s| {
        let updates = s.spawn(|| {
            if arch {
                updates(host)
            } else {
                Updates::NotChecked
            }
        });
        let globals = s.spawn(|| host.wayland_globals());
        let locales = s.spawn(|| host.run("locale", &["-a"], Duration::from_secs(4)));
        (
            updates.join().unwrap_or_default(),
            globals.join().ok().flatten(),
            locales.join().ok().flatten(),
        )
    });
    System {
        tool,
        arch,
        distro: distro.unwrap_or_default(),
        name: Some(os_value(&os, "PRETTY_NAME"))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "Linux".into()),
        kde: is("KDE"),
        gnome: is("GNOME"),
        old_plasma: is("KDE")
            && host
                .env("KDE_SESSION_VERSION")
                .and_then(|v| v.parse::<u32>().ok())
                .is_some_and(|v| v < 6),
        wayland: host.env("WAYLAND_DISPLAY").is_some()
            || host.env("XDG_SESSION_TYPE").as_deref() == Some("wayland"),
        layer_shell: globals.map(|g| g.iter().any(|i| i == "zwlr_layer_shell_v1")),
        updates,
        lock: lock(host, procs),
        sudo: sudo(host),
        user: user(host),
        in_group: in_group(host, tool.group()),
        restart: restart_needed(host, installed),
        multilib: section_on(&conf, "multilib"),
        multilib_commented: conf.lines().any(|l| l.trim_end() == "#[multilib]"),
        aur: ["paru", "yay"]
            .into_iter()
            .find(|p| host.which(p).is_some()),
        locale_utf8: locales.is_none_or(|(_, out)| {
            out.lines()
                .any(|l| l.to_ascii_lowercase().replace('-', "") == "en_us.utf8")
        }),
        locale_commented: host
            .read(Path::new("/etc/locale.gen"))
            .is_some_and(|t| t.lines().any(|l| l.starts_with("#en_US.UTF-8 UTF-8"))),
        desktop,
    }
}
