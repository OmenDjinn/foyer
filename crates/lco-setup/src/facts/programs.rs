//! The programs Foyer works with: Lutris, Steam and its add-on, controllers and the extras.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use super::bundle::vercmp;
use crate::host::Host;
use lco_core::apps::{self, swap};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

type Installed = BTreeMap<String, String>;

const LUDUSAVI_FLATHUB: &str = "com.github.mtkennerly.ludusavi";
/// What our build of it is called (`lco_media::saves::find_program`).
const LUDUSAVI_OURS: &str = "ludusavi-smartsync";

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
    pub millennium: bool,
    pub jq: bool,
    /// Millennium has written its settings, which the installer needs.
    pub settings: bool,
    pub files: bool,
    pub enabled: bool,
    /// It is in use, but not in the version that came with this Foyer, nor in a newer one.
    pub older: bool,
    /// The add-on wrote its heartbeat in the last seconds.
    pub answers: bool,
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
    /// steaminput-shim, however it came here: controllers in games that only listen to Steam Input.
    pub steam_only: bool,
    /// Its timer is on, which puts it into those games.
    pub steam_only_on: bool,
    /// The headers package the running kernel still needs for drivers built on this PC.
    pub headers_missing: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Programs {
    pub wine: bool,
    pub recorder: bool,
    /// The recorder is only in the home folder.
    pub recorder_local: bool,
    pub ffmpeg: bool,
    pub mpv: bool,
    pub presentmon: bool,
    pub presentmon_layer: bool,
    pub vkcube: bool,
    pub spotify: bool,
    /// A Ludusavi from anywhere else, and whether it is the one from Flathub.
    pub ludusavi: bool,
    pub ludusavi_flathub: bool,
    /// the distribution's
    pub ludusavi_plain: bool,
    /// Our own build of it, the one with smart sync, which Foyer asks before any other.
    pub ludusavi_ours: bool,
    /// Save backups are switched on in Foyer.
    pub saves_on: bool,
    /// Foyer keeps them elsewhere than Ludusavi keeps its own: no cloud and no smart sync takes them along.
    pub saves_apart: bool,
    /// Foyer was started since our Ludusavi is here, and took over what was set in the one before it.
    pub saves_over: bool,
    pub flatpak: bool,
    /// Where flathub is set up: `user` or `system`.
    pub flathub: Option<&'static str>,
    /// Brave Origin, which Foyer's web browser and YouTube run in.
    pub brave: bool,
    /// The regular Brave is there, which they ran in until 0.2.2.
    pub old_brave: bool,
    /// The user has a profile of their own in the regular Brave.
    pub own_brave: bool,
    pub aria2: bool,
    pub steamgrid: bool,
    /// Files of the last tests, when they hold something.
    pub recorded: bool,
    pub measured: bool,
    /// There, but does not start.
    pub recorder_broken: bool,
    pub aria2_broken: bool,
    pub presentmon_broken: bool,
    pub ludusavi_broken: bool,
    /// Intel's video driver for VA-API, either of the two.
    pub intel_video: bool,
    /// Seen as programs, so that it counts where there is no package database. Filled in by `Facts::gather`.
    pub yt_dlp: bool,
    pub wpctl: bool,
    pub spectacle: bool,
    pub bwrap: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Scsk {
    /// The copy Foyer would find.
    pub found: Option<PathBuf>,
    pub size: Option<u64>,
    pub fuse3: bool,
    /// The size of the copy that came with the wizard.
    pub image_size: Option<u64>,
    /// The check wrote its answer.
    pub answered: bool,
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

pub(super) fn lutris(host: &dyn Host, installed: &Installed, procs: &[Vec<String>]) -> Lutris {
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
    Lutris {
        program: host.which("lutris"),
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

/// Every file below a folder, as paths from there.
fn files_below(host: &dyn Host, dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut open = vec![PathBuf::new()];
    while let Some(at) = open.pop() {
        let names = host.list(&dir.join(&at));
        if names.is_empty() {
            found.push(at);
        } else {
            open.extend(names.iter().map(|n| at.join(n)));
        }
    }
    found
}

/// Is the add-on in `there` another one than ours, and not a newer version? The files decide, for the version was not raised with
/// every change.
fn addon_older(host: &dyn Host, there: &Path, ours: &Path) -> bool {
    let version = |dir: &Path| {
        let text = host.read(&dir.join("plugin.json"))?;
        let v = serde_json::from_str::<serde_json::Value>(&text).ok()?;
        Some(v.get("version")?.as_str()?.to_owned())
    };
    // nothing came with this Foyer
    let Some(new) = version(ours) else {
        return false;
    };
    let newer = version(there).is_some_and(|v| vercmp(&v, &new) == Ordering::Greater);
    !newer
        && files_below(host, ours).iter().any(|f| {
            let (new, old) = (ours.join(f), there.join(f));
            // an empty folder is no file
            host.read(&new).is_some() && !host.same(&new, &old)
        })
}

/// `share`: where this Foyer keeps its files, in the image or below /usr.
pub(super) fn addon(host: &dyn Host, installed: &Installed, share: &Path) -> Addon {
    let home = host.home();
    let there = data_home(host).join("millennium/plugins/lutris-console");
    let config = home.join(".config/millennium/config.json");
    let enabled = host
        .read(&config)
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| {
            Some(
                v.get("plugins")?
                    .get("enabledPlugins")?
                    .as_array()?
                    .iter()
                    .any(|p| p.as_str() == Some("lutris-console")),
            )
        })
        .unwrap_or(false);
    let dir = lco_core::steam_bridge::dir_from(
        host.env("XDG_RUNTIME_DIR").map(Into::into),
        nix::unistd::getuid().as_raw(),
    );
    let answers = host
        .read(&dir.join(lco_core::steam_bridge::STATE_FILE))
        .and_then(|t| serde_json::from_str::<lco_core::steam_bridge::BridgeState>(&t).ok())
        .is_some_and(|s| lco_core::steam_bridge::alive(&s, lco_core::steam_bridge::now_ms()));
    let files = host.exists(&there.join("plugin.json"));
    let ours = share.join("lutris-console/steam-plugin/lutris-console");
    Addon {
        millennium: installed.keys().any(|k| k.starts_with("millennium"))
            || host
                .list(Path::new("/usr/lib/millennium"))
                .iter()
                .any(|f| f.starts_with("libmillennium")),
        jq: host.which("jq").is_some(),
        settings: host.exists(&config),
        files,
        enabled,
        older: files && enabled && addon_older(host, &there, &ours),
        answers,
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
        steam_only: host.which("steaminput-shim").is_some(),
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

fn flathub(host: &dyn Host) -> Option<&'static str> {
    let has = |p: PathBuf| {
        host.read(&p)
            .is_some_and(|t| t.contains("[remote \"flathub\"]"))
    };
    if has(data_home(host).join("flatpak/repo/config")) {
        Some("user")
    } else if has("/var/lib/flatpak/repo/config".into()) {
        Some("system")
    } else {
        None
    }
}

fn flatpak_app(host: &dyn Host, id: &str) -> bool {
    host.exists(&data_home(host).join("flatpak/app").join(id))
        || host.exists(&Path::new("/var/lib/flatpak/app").join(id))
}

/// Where Foyer looks for a tool of ours, before the PATH.
fn foyer_tool(host: &dyn Host, under: &str) -> Option<String> {
    [
        Path::new("/usr/lib/lutris-console").join(under),
        host.home().join(".local/lib/lutris-console").join(under),
    ]
    .iter()
    .find(|p| host.exists(p))
    .map(|p| p.display().to_string())
}

/// Whether the program that is there really starts: a file built for another system's libraries does not.
/// `None`: it is not there.
fn starts(host: &dyn Host, program: Option<&str>) -> Option<bool> {
    let answer = host.run(program?, &["--version"], Duration::from_secs(3));
    Some(answer.is_some_and(|(code, _)| code == 0))
}

pub(super) fn others(host: &dyn Host, installed: &Installed) -> Programs {
    let home = host.home();
    let has = |p: &str| host.which(p).is_some();
    let cache = home.join(".cache/foyer-setup");
    let data = data_home(host);
    let layer = [
        data.join("vulkan/implicit_layer.d"),
        PathBuf::from("/usr/share/vulkan/implicit_layer.d"),
        PathBuf::from("/etc/vulkan/implicit_layer.d"),
    ]
    .iter()
    .any(|d| host.exists(&d.join("VkLayer_presentmon.json")));
    let recorder = foyer_tool(host, "gsr/gpu-screen-recorder");
    let aria2 = foyer_tool(host, "aria2c/aria2c").or(has("aria2c").then(|| "aria2c".into()));
    let ours = home.join(".local/bin/presentmon");
    let presentmon = if has("presentmon") {
        Some("presentmon".into())
    } else {
        host.exists(&ours).then(|| ours.display().to_string())
    };
    // (Foyer finds one that the user built there too)
    let ludusavi = has(LUDUSAVI_OURS)
        .then(|| LUDUSAVI_OURS.into())
        .or_else(|| {
            let own = home.join(".local/bin").join(LUDUSAVI_OURS);
            host.exists(&own).then(|| own.display().to_string())
        });
    let saves = crate::settings::Paths::of(host)
        .config
        .join("lutris-console/saves.toml");
    let saves = (host.read(&saves)).and_then(|t| t.parse::<toml_edit::DocumentMut>().ok());
    let said = |k: &str| {
        let v = saves.as_ref().and_then(|t| t.get(k));
        v.and_then(toml_edit::Item::as_bool) == Some(true)
    };
    // side by side, so that the look at the PC is no slower for it
    let [recorder, aria2, presentmon, ludusavi] = std::thread::scope(|s| {
        [recorder, aria2, presentmon, ludusavi]
            .map(|p| s.spawn(move || starts(host, p.as_deref())))
            .map(|t| t.join().unwrap_or(None))
    });
    let dri = |name: &str| {
        [
            "/usr/lib/dri",
            "/usr/lib64/dri",
            "/usr/lib/x86_64-linux-gnu/dri",
        ]
        .iter()
        .any(|d| host.exists(&Path::new(d).join(name)))
    };
    let browser = |names: &[&str], places: &[&str]| {
        names.iter().any(|p| has(p)) || places.iter().any(|p| host.exists(Path::new(p)))
    };
    Programs {
        wine: has("wine"),
        recorder: recorder == Some(true),
        recorder_broken: recorder == Some(false),
        intel_video: dri("iHD_drv_video.so") || dri("i965_drv_video.so"),
        recorder_local: !host.exists(Path::new("/usr/lib/lutris-console/gsr/gpu-screen-recorder")),
        ffmpeg: has("ffmpeg"),
        mpv: has("mpv"),
        presentmon: presentmon == Some(true),
        presentmon_broken: presentmon == Some(false),
        presentmon_layer: layer,
        vkcube: has("vkcube"),
        spotify: has("spotify")
            || has("spotify-launcher")
            || flatpak_app(host, "com.spotify.Client"),
        ludusavi: has("ludusavi") || flatpak_app(host, LUDUSAVI_FLATHUB),
        ludusavi_flathub: flatpak_app(host, LUDUSAVI_FLATHUB),
        ludusavi_plain: has("ludusavi"),
        ludusavi_ours: ludusavi == Some(true),
        ludusavi_broken: ludusavi == Some(false),
        saves_on: said("on"),
        saves_over: said("own-build"),
        // (without the file Foyer has never been asked to, and begins with Ludusavi's own place)
        saves_apart: (saves.as_ref())
            .is_some_and(|t| t.get("place").and_then(toml_edit::Item::as_str) != Some("ludusavi")),
        flatpak: has("flatpak"),
        flathub: flathub(host),
        brave: browser(apps::BROWSER_NAMES, apps::BROWSER_FALLBACKS),
        old_brave: browser(swap::OLD_NAMES, swap::OLD_FALLBACKS),
        own_brave: host.exists(&home.join(".config").join(swap::OWN_PROFILE)),
        aria2: aria2 == Some(true),
        aria2_broken: aria2 == Some(false),
        steamgrid: installed.contains_key("foyer-steamgrid") || has("lutris-steamgrid-heroes"),
        recorded: host
            .size(&cache.join("test.mp4"))
            .is_some_and(|s| s > 10_000),
        measured: host
            .read(&cache.join("presentmon.csv"))
            .is_some_and(|t| t.lines().count() > 1),
        ..Programs::default()
    }
}

/// The numbers of a version in a file name, to find the newest.
fn numbers(name: &str) -> Vec<u64> {
    name.split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse().ok())
        .collect()
}

pub(super) fn scsk(host: &dyn Host, image: Option<&Path>) -> Scsk {
    let home = host.home();
    let ours = home.join(".local/bin/SCSKiller-x86_64.AppImage");
    let apps = home.join("Applications");
    let found = host
        .which("scskiller")
        .or_else(|| host.exists(&ours).then_some(ours))
        .or_else(|| {
            host.list(&apps)
                .into_iter()
                .filter(|n| {
                    let n = n.to_ascii_lowercase();
                    n.contains("scskiller") && n.ends_with(".appimage")
                })
                .max_by_key(|n| numbers(n))
                .map(|n| apps.join(n))
        });
    Scsk {
        size: found.as_deref().and_then(|f| host.size(f)),
        found,
        image_size: image.and_then(|i| host.size(i)),
        fuse3: host.which("fusermount3").is_some(),
        answered: host
            .size(&home.join(".cache/foyer-setup/scskiller-version.txt"))
            .is_some_and(|s| s > 0),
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
