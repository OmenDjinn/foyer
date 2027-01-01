//! The programs Foyer works with: Steam and its add-on, controllers, the browser and what the extensions need.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use crate::host::Host;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

type Installed = BTreeMap<String, String>;

#[derive(Debug, Clone, Default)]
pub struct Steam {
    pub installed: bool,
    pub flatpak: bool,
    pub ran: bool,
    pub signed_in: bool,
    pub running: bool,
    pub downloading: bool,
    /// The language of its windows; `None`: it has not said.
    pub language: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Addon {
    /// What loads add-ons into Steam.
    pub millennium: bool,
    /// Millennium has written its settings, which name the add-ons that are on.
    pub settings: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Pads {
    /// Other programs that remap controllers.
    pub remappers: Vec<String>,
    /// The timer of the Steam Input fix is on, which puts it into the games that need it.
    pub steam_only_on: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Programs {
    /// The recorder can read the screen: its helper has rights that only a system package can give.
    pub screen_helper: bool,
    pub spotify: bool,
    /// What starts an AppImage: SCSKiller is one.
    pub fuse3: bool,
    /// What Ludusavi reaches a cloud with.
    pub rclone: bool,
    /// Brave Origin, which Foyer's web browser and YouTube run in.
    pub brave: bool,
}

/// Command lines of the user's processes.
pub(crate) fn processes(host: &dyn Host) -> Vec<Vec<String>> {
    host.list(Path::new("/proc"))
        .iter()
        .filter(|n| n.bytes().all(|b| b.is_ascii_digit()))
        .filter_map(|n| host.read(&Path::new("/proc").join(n).join("cmdline")))
        .map(|c| {
            c.split('\0')
                .filter(|a| !a.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .filter(|c| !c.is_empty())
        .collect()
}

fn base(arg: &str) -> &str {
    arg.rsplit('/').next().unwrap_or(arg)
}

/// Is a program of this name among the processes, run directly or by an interpreter?
pub(super) fn runs(procs: &[Vec<String>], name: &str) -> bool {
    procs.iter().any(|c| {
        base(&c[0]) == name
            || (base(&c[0]).starts_with("python") && c.get(1).is_some_and(|a| base(a) == name))
    })
}

pub(crate) fn game_running(procs: &[Vec<String>]) -> bool {
    procs.iter().any(|c| {
        // Steam's reaper for its games, Lutris's wrapper for its own
        (base(&c[0]) == "reaper" && c.iter().any(|a| a == "SteamLaunch"))
            || c[0].starts_with("lutris-wrapper")
            || c.get(1).is_some_and(|a| base(a) == "lutris-wrapper")
    })
}

fn data_home(host: &dyn Host) -> PathBuf {
    crate::settings::Paths::of(host).data
}

/// Steam's own folder. Debian's package keeps it elsewhere, and points `~/.steam/steam` at it.
fn steam_folder(host: &dyn Host) -> PathBuf {
    let own = data_home(host).join("Steam");
    let links = [".steam/steam", ".steam/root"].map(|l| host.home().join(l));
    std::iter::once(own.clone())
        .chain(links)
        .find(|d| host.exists(&d.join("steamapps")))
        .unwrap_or(own)
}

/// The value of `"key"   "value"` in Steam's own files.
fn vdf<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let quoted = format!("\"{key}\"");
    text.lines()
        .filter_map(|l| l.trim().strip_prefix(&quoted))
        .find_map(|rest| rest.trim().strip_prefix('"')?.split('"').next())
}

/// Is one of Steam's games being downloaded or updated right now?
fn downloading(host: &dyn Host, root: &Path) -> bool {
    let apps = root.join("steamapps");
    let mut libraries = vec![apps.clone()];
    if let Some(text) = host.read(&apps.join("libraryfolders.vdf")) {
        libraries.extend(
            text.lines()
                .filter_map(|l| l.trim().strip_prefix("\"path\""))
                .filter_map(|r| r.trim().strip_prefix('"')?.split('"').next())
                .map(|p| Path::new(p).join("steamapps")),
        );
    }
    libraries.iter().any(|dir| {
        host.list(dir)
            .iter()
            .filter(|n| n.starts_with("appmanifest_"))
            .filter_map(|n| host.read(&dir.join(n)))
            .any(|m| {
                // StateFlags: update running, downloading
                vdf(&m, "StateFlags")
                    .and_then(|f| f.parse::<u64>().ok())
                    .is_some_and(|f| f & (0x100 | 0x10_0000) != 0)
            })
    })
}

pub(super) fn steam(host: &dyn Host, installed: &Installed, procs: &[Vec<String>]) -> Steam {
    let home = host.home();
    let root = steam_folder(host);
    let registry = host
        .read(&home.join(".steam/registry.vdf"))
        .unwrap_or_default();
    let logins = host
        .read(&root.join("config/loginusers.vdf"))
        .unwrap_or_default();
    let running = procs.iter().any(|c| base(&c[0]) == "steam");
    Steam {
        installed: installed.contains_key("steam") || host.which("steam").is_some(),
        flatpak: host.exists(&home.join(".var/app/com.valvesoftware.Steam")),
        ran: host.exists(&root.join("steamapps")),
        signed_in: logins.contains("\"AccountName\""),
        running,
        downloading: running && downloading(host, &root),
        language: vdf(&registry, "language").map(str::to_owned),
    }
}

pub(super) fn addon(host: &dyn Host, installed: &Installed) -> Addon {
    Addon {
        millennium: installed.keys().any(|k| k.starts_with("millennium"))
            || host
                .list(Path::new("/usr/lib/millennium"))
                .iter()
                .any(|f| f.starts_with("libmillennium")),
        settings: host.exists(&host.home().join(".config/millennium/config.json")),
    }
}

pub(super) fn pads(host: &dyn Host, installed: &Installed, procs: &[Vec<String>]) -> Pads {
    let remappers: Vec<String> = [
        "hhd",
        "xboxdrv",
        "antimicrox",
        "input-remapper",
        "sc-controller",
    ]
    .into_iter()
    .filter(|r| installed.contains_key(*r) || runs(procs, r))
    .map(str::to_owned)
    .collect();
    Pads {
        remappers,
        steam_only_on: host
            .run(
                "systemctl",
                &["--user", "is-enabled", "--quiet", "steaminput-shim.timer"],
                Duration::from_secs(4),
            )
            .is_some_and(|(code, _)| code == 0),
    }
}

fn flatpak_app(host: &dyn Host, id: &str) -> bool {
    host.exists(&data_home(host).join("flatpak/app").join(id))
        || host.exists(&Path::new("/var/lib/flatpak/app").join(id))
}

pub(super) fn others(host: &dyn Host) -> Programs {
    let has = |p: &str| host.which(p).is_some();
    let web = lco_web::Set::current();
    let brave = web.sheet.programs.iter().any(|p| has(p))
        || (web.sheet.places.iter()).any(|p| host.exists(Path::new(p)));
    Programs {
        spotify: has("spotify")
            || has("spotify-launcher")
            || flatpak_app(host, "com.spotify.Client"),
        fuse3: has("fusermount3"),
        rclone: has("rclone"),
        brave,
        ..Programs::default()
    }
}
