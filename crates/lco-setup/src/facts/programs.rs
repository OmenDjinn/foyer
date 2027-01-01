//! The programs Foyer works with: Lutris, Steam and its add-on, controllers and the extras.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use super::parts::Parts;
use crate::host::Host;
use lco_core::apps::swap;
use lco_parts::parts::{LUTRIS, RECORDER};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

type Installed = BTreeMap<String, String>;

/// What reads the screen for the recorder.
const HELPER: &str = "gsr-kms-server";

#[derive(Debug, Clone, Default)]
pub struct Lutris {
    /// What `lutris` starts.
    pub program: Option<PathBuf>,
    /// What `lutris --version` says. Only asked where there is no package database.
    pub version: Option<String>,
    /// An own copy in ~/.local/bin that hides the packaged one.
    pub hiding: Option<PathBuf>,
    pub flatpak: bool,
    /// The library file is there, so it has been opened.
    pub library: bool,
    /// How many games stand in it; `None`: it could not be read.
    pub games: Option<usize>,
    pub running: bool,
    /// The copy of the library the wizard makes is there.
    pub backup: bool,
    /// The artwork mod's own start file is in place.
    pub steamgrid_on: bool,
}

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
    /// Names of the game controllers plugged in.
    pub names: Vec<String>,
    /// Every one of them can be read.
    pub readable: bool,
    pub bluetooth: bool,
    pub bluetooth_on: bool,
    /// Other programs that remap controllers.
    pub remappers: Vec<String>,
    pub ip_running: bool,
    pub ip_enabled: bool,
    /// The timer of the Steam Input fix is on, which puts it into the games that need it.
    pub steam_only_on: bool,
    /// The headers package the running kernel still needs for drivers built on this PC.
    pub headers_missing: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Programs {
    pub wine: bool,
    pub ffmpeg: bool,
    pub mpv: bool,
    /// The recorder can read the screen: its helper has rights that only a system package can give.
    pub screen_helper: bool,
    pub spotify: bool,
    /// What starts an AppImage: SCSKiller is one.
    pub fuse3: bool,
    /// What Ludusavi reaches a cloud with.
    pub rclone: bool,
    /// Brave Origin, which Foyer's web browser and YouTube run in.
    pub brave: bool,
    /// The regular Brave is there, which they ran in until 0.2.2.
    pub old_brave: bool,
    /// The user has a profile of their own in the regular Brave.
    pub own_brave: bool,
    /// The file of the last test recording, when it holds something.
    pub recorded: bool,
    /// Intel's video driver for VA-API, either of the two.
    pub intel_video: bool,
    /// Seen as programs, so that it counts where there is no package database. Filled in by `Facts::gather`.
    pub yt_dlp: bool,
    pub wpctl: bool,
    pub spectacle: bool,
    pub bwrap: bool,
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

pub(super) fn lutris(
    host: &dyn Host,
    installed: &Installed,
    procs: &[Vec<String>],
    parts: &Parts,
) -> Lutris {
    let home = host.home();
    let own = home.join(".local/bin/lutris");
    let data = data_home(host);
    let packaged = ["lutris", "lutris-git", "foyer-lutris"]
        .iter()
        .any(|p| installed.contains_key(*p));
    // The artwork add-on's own starter (WRAPPER_TAG in its integration.py): it hides nothing. What its uninstaller leaves
    // there for Steam shortcuts only passes on to the installed Lutris.
    let starter = host.read(&own).unwrap_or_default();
    let steamgrid = starter.contains("# lutris-steamgrid wrapper");
    // the one that Foyer fetched, when that is in use
    let part = (parts.fetched(LUTRIS)).and_then(|_| parts.program(LUTRIS));
    Lutris {
        program: part.map(PathBuf::from).or_else(|| host.which("lutris")),
        version: None,
        hiding: (packaged && !steamgrid && host.exists(&own)).then_some(own),
        steamgrid_on: steamgrid && !starter.contains("(pass-through"),
        backup: host.exists(&data.join("lutris-console/backups/pga.db.before-setup")),
        flatpak: host.exists(&home.join(".var/app/net.lutris.Lutris")),
        library: host.exists(&data.join("lutris/pga.db")),
        games: host.games(),
        running: runs(procs, "lutris"),
    }
}

pub(super) fn lutris_version(host: &dyn Host) -> Option<String> {
    host.which("lutris")?;
    let (code, out) = host.run("lutris", &["--version"], Duration::from_secs(8))?;
    // it may print warnings around the line
    (code == 0).then(|| {
        out.lines()
            .find_map(|l| l.trim().strip_prefix("lutris-"))
            .map(str::to_owned)
    })?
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

/// Whether a key bitmap (64-bit words, highest first) holds a code from 0x120 to 0x13f.
fn has_pad_buttons(bits: &str) -> bool {
    let word = bits.split_whitespace().rev().nth(4);
    word.and_then(|w| u64::from_str_radix(w, 16).ok())
        .is_some_and(|w| w >> 32 != 0)
}

/// (name, event file) of every controller the kernel lists.
pub(crate) fn controllers(list: &str) -> Vec<(String, String)> {
    list.split("\n\n")
        .filter_map(|block| {
            let name = block
                .lines()
                .find_map(|l| l.strip_prefix("N: Name="))?
                .trim_matches('"');
            let handlers = block.lines().find_map(|l| l.strip_prefix("H: Handlers="))?;
            let mut words = handlers.split_whitespace();
            words
                .clone()
                .any(|w| w.starts_with("js") && w[2..].bytes().all(|b| b.is_ascii_digit()))
                .then_some(())?;
            // a controller's motion sensors are a second "joystick" of their own
            if name.ends_with("Motion Sensors") || name.ends_with("IMU") {
                return None;
            }
            // some virtual mice claim a joystick number too: a pad has pad buttons
            if block
                .lines()
                .find_map(|l| l.strip_prefix("B: KEY="))
                .is_some_and(|bits| !has_pad_buttons(bits))
            {
                return None;
            }
            let event = words.find(|w| w.starts_with("event"))?;
            Some((name.to_owned(), event.to_owned()))
        })
        .collect()
}

fn service(host: &dyn Host, verb: &str, name: &str) -> bool {
    host.run(
        "systemctl",
        &[verb, "--quiet", name],
        Duration::from_secs(4),
    )
    .is_some_and(|(code, _)| code == 0)
}

pub(super) fn pads(host: &dyn Host, installed: &Installed, procs: &[Vec<String>]) -> Pads {
    let list = host
        .read(Path::new("/proc/bus/input/devices"))
        .unwrap_or_default();
    let found = controllers(&list);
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
    let ip_running = service(host, "is-active", "inputplumber");
    // a remapper hides the pad it takes over, on purpose: then one that can be read is enough
    let hides = ip_running || !remappers.is_empty();
    let can_read = |(_, e): &(String, String)| host.can_read(&Path::new("/dev/input").join(e));
    let readable = if hides {
        found.iter().any(can_read)
    } else {
        found.iter().all(can_read)
    };
    let bluetooth = !host.list(Path::new("/sys/class/bluetooth")).is_empty();
    let release = host
        .read(Path::new("/proc/sys/kernel/osrelease"))
        .unwrap_or_default();
    Pads {
        names: found.into_iter().map(|(n, _)| n).collect(),
        readable,
        bluetooth,
        bluetooth_on: bluetooth && service(host, "is-active", "bluetooth"),
        remappers,
        ip_running,
        ip_enabled: service(host, "is-enabled", "inputplumber"),
        steam_only_on: host
            .run(
                "systemctl",
                &["--user", "is-enabled", "--quiet", "steaminput-shim.timer"],
                Duration::from_secs(4),
            )
            .is_some_and(|(code, _)| code == 0),
        headers_missing: {
            let dir = Path::new("/usr/lib/modules").join(release.trim());
            (!host.exists(&dir.join("build")))
                .then(|| host.read(&dir.join("pkgbase")))
                .flatten()
                .map(|b| format!("{}-headers", b.trim()))
                .filter(|p| super::bundle::plain(p))
        },
    }
}

fn flatpak_app(host: &dyn Host, id: &str) -> bool {
    host.exists(&data_home(host).join("flatpak/app").join(id))
        || host.exists(&Path::new("/var/lib/flatpak/app").join(id))
}

pub(super) fn others(host: &dyn Host, parts: &Parts) -> Programs {
    let home = host.home();
    let has = |p: &str| host.which(p).is_some();
    // beside the recorder, where our package puts it, or anywhere a program is looked for
    let beside = (parts.program(RECORDER)).and_then(|p| Some(p.parent()?.join(HELPER)));
    let packaged = Path::new("/usr/lib/lutris-console/gsr").join(HELPER);
    let screen_helper =
        beside.is_some_and(|p| host.exists(&p)) || host.exists(&packaged) || has(HELPER);
    let dri = |name: &str| {
        [
            "/usr/lib/dri",
            "/usr/lib64/dri",
            "/usr/lib/x86_64-linux-gnu/dri",
        ]
        .iter()
        .any(|d| host.exists(&Path::new(d).join(name)))
    };
    let old_brave = swap::OLD_NAMES.iter().any(|p| has(p))
        || (swap::OLD_FALLBACKS.iter()).any(|p| host.exists(Path::new(p)));
    let web = lco_web::Set::current();
    let brave = web.sheet.programs.iter().any(|p| has(p))
        || (web.sheet.places.iter()).any(|p| host.exists(Path::new(p)));
    Programs {
        wine: has("wine"),
        intel_video: dri("iHD_drv_video.so") || dri("i965_drv_video.so"),
        ffmpeg: has("ffmpeg"),
        mpv: has("mpv"),
        screen_helper,
        spotify: has("spotify")
            || has("spotify-launcher")
            || flatpak_app(host, "com.spotify.Client"),
        fuse3: has("fusermount3"),
        rclone: has("rclone"),
        brave,
        old_brave,
        own_brave: host.exists(&home.join(".config").join(swap::OWN_PROFILE)),
        recorded: host
            .size(&home.join(".cache/foyer-setup/test.mp4"))
            .is_some_and(|s| s > 10_000),
        ..Programs::default()
    }
}

#[cfg(test)]
mod tests {
    use super::controllers;

    #[test]
    fn a_mouse_with_a_joystick_number_is_no_controller() {
        let list = "N: Name=\"Virtual mouse\"\nH: Handlers=event28 js0 mouse3\nB: KEY=1f0000 0 0 0 0\n\n\
                    N: Name=\"A pad\"\nH: Handlers=event2 js1\nB: KEY=7cdb000000000000 0 0 0 0\n";
        assert_eq!(controllers(list), [("A pad".into(), "event2".into())]);
    }
}
