//! The system itself: which one, the desktop, updates, graphics, memory.
//!
//! SPDX-License-Identifier: GPL-3.0-only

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gpu {
    Nvidia,
    Amd,
    Intel,
}

#[derive(Debug, Clone, Default)]
pub struct System {
    /// Arch or CachyOS, with pacman. Systems built on them (SteamOS and others) do not count: nothing was tried there.
    pub arch: bool,
    pub cachyos: bool,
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
    pub pacman_busy: bool,
    /// The newer kernel or graphics driver is installed and not running yet.
    pub restart: bool,
    pub multilib: bool,
    /// The multilib list is there, commented out.
    pub multilib_commented: bool,
    pub gpus: Vec<Gpu>,
    /// Which graphics packages are missing.
    pub graphics_missing: Vec<String>,
    /// The NVIDIA driver itself is not installed.
    pub no_driver: bool,
    pub aur: Option<&'static str>,
    pub swap: bool,
    /// `595-80`: the flatpak driver to match, when flatpak lacks it.
    pub flatpak_nvidia: Option<String>,
    pub locale_utf8: bool,
    pub locale_commented: bool,
    pub boot_id: String,
}

impl System {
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
        Some((0, out)) => Updates::Waiting(out.lines().filter(|l| !l.trim().is_empty()).count()),
        Some((2, _)) => Updates::None,
        _ => Updates::NotChecked,
    }
}

fn gpus(host: &dyn Host) -> Vec<Gpu> {
    let drm = Path::new("/sys/class/drm");
    let mut found = Vec::new();
    for card in host.list(drm) {
        if !card.starts_with("card") || card.contains('-') {
            continue;
        }
        let gpu = match host
            .read(&drm.join(&card).join("device/vendor"))
            .as_deref()
            .map(str::trim)
        {
            Some("0x10de") => Gpu::Nvidia,
            Some("0x1002") => Gpu::Amd,
            Some("0x8086") => Gpu::Intel,
            _ => continue,
        };
        if !found.contains(&gpu) {
            found.push(gpu);
        }
    }
    found
}

/// The package of the NVIDIA driver. An older branch has one of its own (`nvidia-470xx-utils`), and a 32-bit part that
/// is called after it: the usual one would want to take the driver away.
fn nvidia_package(installed: &BTreeMap<String, String>) -> &str {
    installed
        .keys()
        .find(|n| n.starts_with("nvidia-") && n.split('-').any(|p| p == "utils"))
        .map_or("nvidia-utils", String::as_str)
}

/// The files that must be there for each maker, and the package that brings them.
fn graphics(
    host: &dyn Host,
    gpus: &[Gpu],
    installed: &BTreeMap<String, String>,
) -> (Vec<String>, bool) {
    let mut missing = Vec::new();
    let mut no_driver = false;
    let there = |p: &str| host.exists(Path::new(p));
    for gpu in gpus {
        let (lib, pkg) = match gpu {
            Gpu::Nvidia => ("libGLX_nvidia.so.0", nvidia_package(installed)),
            Gpu::Amd => ("libvulkan_radeon.so", "vulkan-radeon"),
            Gpu::Intel => ("libvulkan_intel.so", "vulkan-intel"),
        };
        if !there(&format!("/usr/lib/{lib}")) {
            if *gpu == Gpu::Nvidia {
                // which NVIDIA driver is the system's choice
                no_driver = true;
            } else {
                missing.push(pkg.to_owned());
            }
        }
        if !there(&format!("/usr/lib32/{lib}")) {
            missing.push(format!("lib32-{pkg}"));
        }
    }
    (missing, no_driver)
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

pub(super) fn gather(host: &dyn Host, installed: &BTreeMap<String, String>) -> System {
    let os = host.read(Path::new("/etc/os-release")).unwrap_or_default();
    let id = os_value(&os, "ID");
    let arch = host.which("pacman").is_some() && matches!(id.as_str(), "arch" | "cachyos");
    let desktop = host.env("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let is = |name: &str| desktop.split(':').any(|d| d.eq_ignore_ascii_case(name));
    let conf = host.read(Path::new("/etc/pacman.conf")).unwrap_or_default();
    let gpus = gpus(host);
    let (graphics_missing, no_driver) = graphics(host, &gpus, installed);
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
    let flatpak_nvidia = (host.which("flatpak").is_some() && gpus.contains(&Gpu::Nvidia))
        .then(|| loaded_nvidia(host))
        .flatten()
        .map(|v| v.replace('.', "-"))
        .filter(|v| {
            let name = format!("org.freedesktop.Platform.GL.nvidia-{v}");
            ![Path::new("/var/lib"), &host.home().join(".local/share")]
                .iter()
                .any(|root| host.exists(&root.join("flatpak/runtime").join(&name)))
        });
    System {
        arch,
        cachyos: id == "cachyos",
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
        pacman_busy: host.exists(Path::new("/var/lib/pacman/db.lck")),
        restart: restart_needed(host, installed),
        multilib: section_on(&conf, "multilib"),
        multilib_commented: conf.lines().any(|l| l.trim_end() == "#[multilib]"),
        gpus,
        graphics_missing,
        no_driver,
        aur: ["paru", "yay"]
            .into_iter()
            .find(|p| host.which(p).is_some()),
        swap: host
            .read(Path::new("/proc/swaps"))
            .is_some_and(|s| s.lines().count() > 1),
        flatpak_nvidia,
        locale_utf8: locales.is_none_or(|(_, out)| {
            out.lines()
                .any(|l| l.to_ascii_lowercase().replace('-', "") == "en_us.utf8")
        }),
        locale_commented: host
            .read(Path::new("/etc/locale.gen"))
            .is_some_and(|t| t.lines().any(|l| l.starts_with("#en_US.UTF-8 UTF-8"))),
        boot_id: host
            .read(Path::new("/proc/sys/kernel/random/boot_id"))
            .unwrap_or_default()
            .trim()
            .to_owned(),
        desktop,
    }
}

/// `DP-1` and so on.
pub(super) fn screens(host: &dyn Host) -> Vec<String> {
    let drm = Path::new("/sys/class/drm");
    let mut found: Vec<String> = host
        .list(drm)
        .iter()
        .filter(|n| {
            host.read(&drm.join(n).join("status"))
                .is_some_and(|s| s.trim() == "connected")
        })
        .filter_map(|n| Some(n.split_once('-')?.1.to_owned()))
        .collect();
    found.sort();
    found.dedup();
    found
}
