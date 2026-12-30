//! Made-up PCs, so the window can draw every page and the tests can walk the wizard without looking at this one.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use crate::host::Host;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A PC held in memory. Writes change it and are remembered.
#[derive(Debug, Default)]
pub struct Fake {
    pub env: BTreeMap<String, String>,
    pub image: Option<PathBuf>,
    pub appimage: Option<PathBuf>,
    pub globals: Option<Vec<String>>,
    state: Mutex<State>,
}

#[derive(Debug, Default)]
struct State {
    files: BTreeMap<PathBuf, Vec<u8>>,
    programs: BTreeSet<String>,
    answers: BTreeMap<String, (i32, String)>,
    locks: BTreeSet<PathBuf>,
    written: Vec<(PathBuf, u32)>,
    modes: BTreeMap<PathBuf, u32>,
    games: Option<usize>,
}

const HOME: &str = "/demo/home";
const IMAGE: &str = "/tmp/.mount_Foyer";
/// Where Millennium looks for Steam's add-ons.
pub const PLUGINS: &str = ".local/share/millennium/plugins";

/// Our packages as the image brings them.
const PACKAGES: [&str; 8] = [
    "foyer-lutris-0.5.23-3-any",
    "foyer-recorder-6.2.2-3-x86_64",
    "foyer-aria2-1.37.0-2-x86_64",
    "foyer-steamgrid-0.3.0-4-any",
    "foyer-inputplumber-0.85.0-3-x86_64",
    "foyer-presentmon-0.1.0-2-x86_64",
    "foyer-ludusavi-0.32.2-1-x86_64",
    "foyer-steaminput-0.1.0-1-x86_64",
];

impl Fake {
    /// A path under the made-up home.
    pub fn home_path(under: &str) -> PathBuf {
        Path::new(HOME).join(under)
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Puts a file there. A path that does not start with `/` is under home.
    pub fn file(&self, path: &str, text: &str) {
        let path = Path::new(HOME).join(path);
        self.state().files.insert(path, text.as_bytes().to_vec());
    }

    pub fn delete(&self, path: &str) {
        let path = Path::new(HOME).join(path);
        self.state().files.retain(|p, _| !p.starts_with(&path));
    }

    /// Programs found on the PATH.
    pub fn program(&self, names: &[&str]) {
        let mut s = self.state();
        s.programs.extend(names.iter().map(|n| (*n).to_owned()));
    }

    /// What a program prints and ends with. `line` is the program and its arguments, or its beginning.
    pub fn answer(&self, line: &str, code: i32, out: &str) {
        self.state().answers.insert(line.into(), (code, out.into()));
    }

    /// So many games stand in Lutris's library.
    pub fn games_in_lutris(&self, n: usize) {
        self.state().games = Some(n);
    }

    pub fn lock(&self, path: &str) {
        self.state().locks.insert(Path::new(HOME).join(path));
    }

    /// Marks packages installed, as `name version-release`.
    pub fn package(&self, list: &[&str]) {
        for p in list {
            let (name, version) = p.split_once(' ').unwrap_or((p, "1.0-1"));
            self.file(&format!("/var/lib/pacman/local/{name}-{version}/desc"), "");
        }
    }

    /// Puts an older version of a package in the place of the one that is installed.
    pub fn behind(&self, name: &str, now: &str, before: &str) {
        self.delete(&format!("/var/lib/pacman/local/{name}-{now}"));
        self.package(&[&format!("{name} {before}")]);
    }

    /// Puts Foyer's Steam add-on into this folder, in this version.
    pub fn addon(&self, folder: &str, version: &str) {
        for (file, text) in [
            ("plugin.json", format!("{{\"version\": \"{version}\"}}")),
            ("backend/main.lua", format!("local VERSION = {version:?}")),
            (
                ".millennium/Dist/index.js",
                format!("const V = {version:?}"),
            ),
        ] {
            self.file(&format!("{folder}/lutris-console/{file}"), &text);
        }
    }

    /// Sets the permissions of a file, as `chmod` would.
    pub fn chmod(&self, path: &str, mode: u32) {
        let path = Path::new(HOME).join(path);
        self.state().modes.insert(path, mode);
    }

    /// Every write so far: where and with what mode.
    pub fn written(&self) -> Vec<(PathBuf, u32)> {
        self.state().written.clone()
    }

    pub fn text(&self, path: &str) -> Option<String> {
        self.read(&Path::new(HOME).join(path))
    }

    /// Takes programs off the PATH.
    pub fn no_program(&self, names: &[&str]) {
        self.state()
            .programs
            .retain(|p| !names.contains(&p.as_str()));
    }

    /// The program is not there any more, or never answers.
    pub fn no_answer(&self, line: &str) {
        self.state().answers.remove(line);
    }

    /// Nothing waits for an update.
    pub fn up_to_date(&self) {
        self.answer("checkupdates", 2, "");
    }

    /// Without the packages that would come in the image.
    pub fn strip_image(&self) {
        self.delete(&format!("{IMAGE}/usr/share/foyer-setup"));
    }
}

impl Host for Fake {
    fn home(&self) -> PathBuf {
        HOME.into()
    }
    fn env(&self, key: &str) -> Option<String> {
        self.env.get(key).cloned()
    }
    fn read(&self, path: &Path) -> Option<String> {
        let s = self.state();
        s.files
            .get(path)
            .map(|b| String::from_utf8_lossy(b).into_owned())
    }
    fn exists(&self, path: &Path) -> bool {
        // a folder is there when something is in it
        self.state().files.keys().any(|p| p.starts_with(path))
    }
    fn list(&self, dir: &Path) -> Vec<String> {
        let names: BTreeSet<String> = self
            .state()
            .files
            .keys()
            .filter_map(|p| p.strip_prefix(dir).ok()?.iter().next())
            .map(|n| n.to_string_lossy().into_owned())
            .collect();
        names.into_iter().collect()
    }
    fn which(&self, program: &str) -> Option<PathBuf> {
        let there = self.state().programs.contains(program);
        there.then(|| Path::new("/usr/bin").join(program))
    }
    fn run(&self, program: &str, args: &[&str], _: Duration) -> Option<(i32, String)> {
        let line = std::iter::once(program)
            .chain(args.iter().copied())
            .collect::<Vec<_>>()
            .join(" ");
        self.state()
            .answers
            .iter()
            .filter(|(k, _)| line.starts_with(k.as_str()))
            .max_by_key(|(k, _)| k.len())
            .map(|(_, v)| v.clone())
    }
    fn can_read(&self, path: &Path) -> bool {
        self.exists(path)
    }
    fn size(&self, path: &Path) -> Option<u64> {
        self.state().files.get(path).map(|b| b.len() as u64)
    }
    fn same(&self, a: &Path, b: &Path) -> bool {
        let files = &self.state().files;
        files.get(a).is_some_and(|a| Some(a) == files.get(b))
    }
    fn locked(&self, path: &Path) -> bool {
        self.state().locks.contains(path)
    }
    fn mode(&self, path: &Path) -> Option<u32> {
        self.state().modes.get(path).copied()
    }
    fn wayland_globals(&self) -> Option<Vec<String>> {
        self.globals.clone()
    }
    fn image(&self) -> Option<PathBuf> {
        self.image.clone()
    }
    fn appimage(&self) -> Option<PathBuf> {
        self.appimage.clone()
    }
    fn write(&self, path: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
        let mut s = self.state();
        s.files.insert(path.into(), bytes.to_vec());
        s.modes.insert(path.into(), mode);
        s.written.push((path.into(), mode));
        Ok(())
    }
    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        let bytes = self.state().files.get(from).cloned();
        let bytes = bytes.ok_or(io::ErrorKind::NotFound)?;
        self.write(to, &bytes, 0o644)
    }
    fn games(&self) -> Option<usize> {
        self.state().games
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        self.state().files.remove(path);
        Ok(())
    }
}

/// An AppImage on a CachyOS with KDE and an NVIDIA card, and nothing of Foyer's yet.
pub fn fresh() -> Fake {
    let mut pc = Fake {
        image: Some(IMAGE.into()),
        appimage: Some(Fake::home_path("Downloads/Foyer.AppImage")),
        globals: Some(vec!["wl_compositor".into(), "zwlr_layer_shell_v1".into()]),
        ..Fake::default()
    };
    for (k, v) in [
        ("XDG_CURRENT_DESKTOP", "KDE"),
        ("XDG_SESSION_TYPE", "wayland"),
        ("WAYLAND_DISPLAY", "wayland-0"),
        ("XDG_RUNTIME_DIR", "/run/user/1000"),
    ] {
        pc.env.insert(k.into(), v.into());
    }
    pc.program(&["pacman", "paru", "sudo"]);
    pc.answer("checkupdates", 0, &"pkg 1 -> 2\n".repeat(14));
    pc.answer("locale -a", 0, "C\nPOSIX\nen_US.utf8\n");
    pc.file(
        "/etc/os-release",
        "NAME=\"CachyOS Linux\"\nPRETTY_NAME=\"CachyOS\"\nID=cachyos\nID_LIKE=arch\n",
    );
    pc.file(
        "/etc/pacman.conf",
        "[core]\n[extra]\n[multilib]\nInclude = /etc/pacman.d/mirrorlist\n",
    );
    pc.file("/sys/class/drm/card1/device/vendor", "0x10de\n");
    pc.file("/sys/class/drm/card1-DP-1/status", "connected\n");
    pc.file("/sys/class/drm/card1-DP-2/status", "connected\n");
    pc.file("/usr/lib/libGLX_nvidia.so.0", "");
    pc.file(
        "/proc/driver/nvidia/version",
        "NVRM version: NVIDIA UNIX x86_64 Kernel Module  595.80  Mon Jan  5 2026\n",
    );
    // our programs start, wherever a PC has them
    for tool in [
        "/usr/lib/lutris-console/gsr/gpu-screen-recorder",
        "aria2c",
        "/usr/lib/lutris-console/aria2c/aria2c",
        "presentmon",
        "ludusavi-smartsync",
    ] {
        pc.answer(&format!("{tool} --version"), 0, "1.0");
    }
    pc.file("/proc/swaps", "Filename\n/dev/zram0 partition\n");
    pc.file("/proc/sys/kernel/random/boot_id", "boot-one\n");
    pc.file("/proc/sys/kernel/osrelease", "6.0.0\n");
    pc.file("/usr/lib/modules/6.0.0/build/Makefile", "");
    pc.package(&["glibc 2.42-1", "systemd 258-1", "nano 8.7-1"]);
    for p in PACKAGES {
        pc.file(
            &format!("{IMAGE}/usr/share/foyer-setup/packages/{p}.pkg.tar.zst"),
            p,
        );
    }
    pc.file(
        &format!("{IMAGE}/usr/share/foyer-setup/SCSKiller-x86_64.AppImage"),
        "scskiller",
    );
    pc.addon(
        &format!("{IMAGE}/usr/share/lutris-console/steam-plugin"),
        "0.2.0",
    );
    pc.file("Downloads/Foyer.AppImage", "foyer image");
    pc
}

const PAD: &str = "I: Bus=0003\nN: Name=\"Test Pad\"\nH: Handlers=event7 js0\n\n";

/// Part of the way: Steam and a normal Lutris are there.
pub fn half() -> Fake {
    let pc = fresh();
    pc.program(&["steam", "lutris", "wine", "ffmpeg", "jq", "fusermount3"]);
    pc.package(&[
        "steam 1.0.0-1",
        "lutris 0.5.22-1",
        "lib32-nvidia-utils 595.80-1",
        "nvidia-utils 595.80-1",
        "ffmpeg 8.0-1",
        "jq 1.8-1",
        "fuse3 3.17-1",
    ]);
    pc.file("/usr/lib32/libGLX_nvidia.so.0", "");
    pc.file(
        ".local/share/Steam/steamapps/appmanifest_1.acf",
        "\"StateFlags\"  \"4\"\n",
    );
    pc.file(
        ".local/share/Steam/config/loginusers.vdf",
        "\"AccountName\"  \"player\"\n",
    );
    pc.file(".local/share/lutris/pga.db", "library");
    pc.games_in_lutris(3);
    pc.file("/proc/bus/input/devices", PAD);
    pc.file("/dev/input/event7", "");
    pc
}

/// Everything there, by someone who has used Foyer for a while.
pub fn done() -> Fake {
    let pc = half();
    pc.delete("/var/lib/pacman/local");
    let mut all: Vec<String> = crate::facts::USES.iter().map(|p| (*p).to_owned()).collect();
    all.extend(
        [
            "foyer-lutris 0.5.23-3",
            "foyer-recorder 6.2.2-3",
            "foyer-aria2 1.37.0-2",
            "foyer-steamgrid 0.3.0-4",
            "foyer-inputplumber 0.85.0-3",
            "foyer-presentmon 0.1.0-2",
            "foyer-ludusavi 0.32.2-1",
            "foyer-steaminput 0.1.0-1",
            "steam 1.0.0-1",
            "umu-launcher 1.2-1",
            "yt-dlp 2026.1-1",
            "nvidia-utils 595.80-1",
            "lib32-nvidia-utils 595.80-1",
            "millennium 2.0-1",
            "steam-devices 1.0-1",
            "wine 10.0-1",
            "winetricks 1-1",
            "proton-cachyos-slr 10.0-1",
            "wireplumber 0.5-1",
            "spectacle 6.5-1",
        ]
        .map(str::to_owned),
    );
    let list: Vec<&str> = all.iter().map(String::as_str).collect();
    pc.package(&list);
    pc.up_to_date();
    pc.answer("pacman -T", 0, "");
    pc.answer("systemctl", 0, "");
    pc.program(&[
        "yt-dlp",
        "wpctl",
        "spectacle",
        "umu-run",
        "mpv",
        "vkcube",
        "presentmon",
        "spotify",
        "ludusavi-smartsync",
        "steaminput-shim",
        "flatpak",
        "brave-origin",
        "aria2c",
    ]);
    pc.file("/usr/lib/lutris-console/gsr/gpu-screen-recorder", "");
    pc.file(
        "/usr/share/vulkan/implicit_layer.d/VkLayer_presentmon.json",
        "{}",
    );
    pc.file(".local/bin/SCSKiller-x86_64.AppImage", "scskiller");
    pc.file(".cache/foyer-setup/scskiller-version.txt", "1.0\n");
    pc.file(".cache/foyer-setup/presentmon.csv", "a,b\n1,2\n");
    pc.file(".cache/foyer-setup/test.mp4", &"x".repeat(20_000));
    pc.addon(PLUGINS, "0.2.0");
    pc.file(
        ".config/millennium/config.json",
        "{\"plugins\":{\"enabledPlugins\":[\"lutris-console\"]}}",
    );
    pc.file(
        ".config/lutris-console/config.toml",
        "# mine\noutput = \"DP-2\"   # the television\ngame_while_away = \"keep\"\nonline_details = true\n",
    );
    pc.file(
        ".local/share/lutris-console/nxe/settings.toml",
        "glyphs = \"ps\"\n",
    );
    pc.file(
        ".config/lutris-console/igdb.toml",
        "client_id = \"a\"\nclient_secret = \"b\"\n",
    );
    pc.file(
        ".local/share/lutris/steamgrid/config.json",
        "{\"api_key\":\"k\"}",
    );
    pc.file(
        ".local/bin/lutris",
        "#!/bin/sh\n# lutris-steamgrid wrapper (generated by /usr/lib/lutris-steamgrid/install.sh; remove with uninstall.sh)\n",
    );
    pc.file("Applications/Foyer.AppImage", "foyer image");
    pc
}

/// The same PC after an update of Foyer: two of its packages and the add-on in Steam are still the ones from before.
pub fn updated() -> Fake {
    let pc = done();
    pc.behind("foyer-presentmon", "0.1.0-2", "0.1.0-1");
    pc.behind("foyer-steamgrid", "0.3.0-4", "0.3.0-3");
    pc.addon(PLUGINS, "0.1.0");
    pc
}

/// Everything there but in the versions of the system: the normal Lutris and InputPlumber (a newer one than ours), the regular Brave, and
/// the Ludusavi from Flathub. The controller fix has no version of the system.
pub fn normal() -> Fake {
    let pc = done();
    pc.delete("/var/lib/pacman/local/foyer-lutris-0.5.23-3");
    pc.delete("/var/lib/pacman/local/foyer-inputplumber-0.85.0-3");
    pc.delete("/var/lib/pacman/local/foyer-steaminput-0.1.0-1");
    pc.no_program(&["steaminput-shim"]);
    pc.delete("/var/lib/pacman/local/foyer-ludusavi-0.32.2-1");
    pc.no_program(&["ludusavi-smartsync"]);
    pc.file(
        ".local/share/flatpak/app/com.github.mtkennerly.ludusavi/current",
        "",
    );
    pc.package(&[
        "lutris 0.5.23-2",
        "inputplumber 0.86.0-1.1",
        "brave-bin 1:1.101.63-1",
    ]);
    pc.no_program(&["brave-origin"]);
    pc.program(&["brave"]);
    pc
}

/// GNOME on Arch.
pub fn gnome() -> Fake {
    let mut pc = fresh();
    pc.env.insert("XDG_CURRENT_DESKTOP".into(), "GNOME".into());
    pc.globals = Some(vec!["wl_compositor".into()]);
    pc.file("/etc/os-release", "PRETTY_NAME=\"Arch Linux\"\nID=arch\n");
    pc.file(
        "/etc/pacman.conf",
        "[core]\n[extra]\n#[multilib]\n#Include = /etc/pacman.d/mirrorlist\n",
    );
    pc
}

/// Not an Arch system at all.
pub fn ubuntu() -> Fake {
    let mut pc = gnome();
    pc.env
        .insert("XDG_CURRENT_DESKTOP".into(), "ubuntu:GNOME".into());
    pc.file(
        "/etc/os-release",
        "PRETTY_NAME=\"Ubuntu 26.04 LTS\"\nID=ubuntu\nID_LIKE=debian\n",
    );
    pc.delete("/etc/pacman.conf");
    pc.delete("/var/lib/pacman");
    pc.no_program(&["pacman", "paru"]);
    pc.no_answer("checkupdates");
    pc
}

pub const NAMES: [&str; 7] = [
    "fresh", "half", "done", "updated", "normal", "gnome", "ubuntu",
];

/// One of [`NAMES`]; anything else is "fresh".
pub fn named(name: &str) -> Arc<dyn Host> {
    Arc::new(match name {
        "half" => half(),
        "done" => done(),
        "updated" => updated(),
        "normal" => normal(),
        "gnome" => gnome(),
        "ubuntu" => ubuntu(),
        _ => fresh(),
    })
}
