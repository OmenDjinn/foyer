//! Made-up PCs, so the window can draw every page and the tests can walk the wizard without looking at this one.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use crate::host::Host;
use lco_base::version::vercmp;
use lco_parts::check::{Report, Word};
use lco_parts::fits::Unfit;
use lco_parts::list::Release;
use lco_parts::outside::Origin;
use lco_parts::page::View;
use lco_parts::parts::*;
use lco_parts::store::Offer;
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
    /// Parts that Foyer fetched, in this version.
    parts: BTreeMap<String, (Word, String)>,
    /// Parts that do not start, and why.
    broken: BTreeMap<String, String>,
    /// Parts that cannot run here, and why.
    unfit: BTreeMap<String, Unfit>,
    files: BTreeMap<PathBuf, Vec<u8>>,
    programs: BTreeSet<String>,
    answers: BTreeMap<String, (i32, String)>,
    locks: BTreeSet<PathBuf>,
    written: Vec<(PathBuf, u32)>,
    modes: BTreeMap<PathBuf, u32>,
    their_games: Option<usize>,
    /// Parts that lie packed in the image.
    packed: BTreeSet<String>,
}

const HOME: &str = "/demo/user";
const IMAGE: &str = "/tmp/.mount_Foyer";
/// What the image brings as files of its own. The rest of what belongs to Foyer is in its program.
const PACKED: [&str; 9] = [
    RECORDER,
    DOWNLOADS,
    LUTRIS_BASE,
    LUTRIS,
    PICTURES,
    CONTROLLERS,
    STEAMINPUT,
    MPV,
    YT_DLP,
];

/// The newest version of each part that Foyer brings or fetches.
pub const NEWEST: [(&str, &str); 19] = [
    (RECORDER, "6.2.2-6"),
    (DOWNLOADS, "3.1.5-1"),
    (LUTRIS_BASE, "1.0.0-1"),
    (LUTRIS, "0.5.23-4"),
    (PICTURES, "0.3.0-5"),
    (CONTROLLERS, "0.85.0-6"),
    (STEAMINPUT, "0.1.1-1"),
    (MPV, "0.42.0-1"),
    (YT_DLP, "2026.12.12-1"),
    (BROWSER, "1.0.0"),
    (DETAILS, "1.1.0"),
    (NXE, "1.1.0"),
    (LUMEN, "1.1.0"),
    (IRIS, "1.1.0"),
    (PRESENTMON, "0.3.0-1"),
    (SCSKILLER, "1.2.0-1"),
    (LUDUSAVI, "0.32.2-2"),
    (SPOTIFY, "1.0.0"),
    (STEAM_ADDON, "0.3.0-1"),
];

fn newest(id: &str) -> &'static str {
    let found = NEWEST.iter().find(|n| n.0 == id);
    found.map_or("1.0.0", |n| n.1)
}

fn release(version: &str) -> Release {
    Release {
        version: version.into(),
        based_on: String::new(),
        time: 0,
        notes: String::new(),
        source: String::new(),
        needs: Default::default(),
        marks: BTreeMap::new(),
        blocked: None,
        builds: Vec::new(),
    }
}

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

    /// So many games stand in the library of the system's Lutris.
    pub fn games_in_lutris(&self, n: usize) {
        self.state().their_games = Some(n);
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

    /// Foyer fetched this part, and the shared check says this of it.
    pub fn part(&self, id: &str, version: &str, word: Word) {
        let mut s = self.state();
        s.parts.insert(id.into(), (word, version.into()));
    }

    /// The newest version of a part is installed.
    pub fn fetched(&self, id: &str) {
        self.part(id, newest(id), Word::Ready);
    }

    /// What is here of this part does not start, wherever it came from, and there is no newer one.
    pub fn broken(&self, id: &str, why: &str) {
        self.state().broken.insert(id.into(), why.into());
    }

    /// No version of this part runs on this PC.
    pub fn unfit(&self, id: &str, why: &str) {
        let why = Unfit::System(why.into());
        self.state().unfit.insert(id.into(), why);
    }

    /// The package of ours that is installed, and its version.
    fn packaged(&self, package: &str) -> Option<String> {
        let names = self.list(Path::new("/var/lib/pacman/local"));
        let version = |n: &String| {
            let v = n.strip_prefix(package)?.strip_prefix('-')?;
            v.starts_with(|c: char| c.is_ascii_digit())
                .then(|| v.to_owned())
        };
        names.iter().find_map(version)
    }

    /// What the shared check says of this part, made up from what lies on this PC.
    fn report(&self, k: &Known) -> Report {
        let last = k.program.rsplit('/').next().unwrap_or_default();
        let made = |word, version: Option<String>, path: Option<PathBuf>, origin| Report {
            word,
            version,
            based_on: String::new(),
            path,
            origin,
        };
        if let Some((word, version)) = self.state().parts.get(k.id).cloned() {
            let at = ".local/share/lutris-console/components";
            let at = Fake::home_path(at).join(k.id).join("current/tree");
            return made(word, Some(version), Some(at.join(k.program)), None);
        }
        if let Some(v) = self.packaged(k.package) {
            let word = match vercmp(&v, newest(k.id)) {
                std::cmp::Ordering::Less => Word::Older(newest(k.id).into()),
                _ => Word::Ready,
            };
            let at = match k.id {
                RECORDER => "/usr/lib/lutris-console/gsr",
                _ => "/usr/bin",
            };
            let path = Path::new(at).join(last);
            return made(word, Some(v), Some(path), Some(Origin::System));
        }
        if [BROWSER, DETAILS, NXE, LUMEN, IRIS].contains(&k.id) {
            let v = Some(newest(k.id).into());
            return made(Word::Ready, v, None, Some(Origin::Foyer));
        }
        let normal = match k.id {
            LUTRIS => self.which("lutris"),
            DOWNLOADS => self.which("aria2c"),
            CONTROLLERS => self.which("inputplumber"),
            MPV => self.which("mpv"),
            YT_DLP => self.which("yt-dlp"),
            _ => None,
        };
        match normal {
            Some(p) => made(Word::Spare, None, Some(p), Some(Origin::Spare)),
            None => made(Word::Missing, None, None, None),
        }
    }

    fn view(&self, k: &Known) -> View {
        let mut report = self.report(k);
        if let Some(why) = self.state().broken.get(k.id) {
            report.word = Word::Broken(why.clone());
        }
        let new = release(newest(k.id));
        let unfit = self.state().unfit.get(k.id).cloned();
        let have = report.version.as_deref() == Some(new.version.as_str());
        let millennium = self.packaged("millennium").is_some();
        let offer = match unfit {
            _ if have => Offer::default(),
            Some(why) => Offer {
                not: Some((new, why)),
                ..Offer::default()
            },
            None if k.id == STEAM_ADDON && !millennium => Offer {
                not: Some((new, Unfit::System("Millennium".into()))),
                ..Offer::default()
            },
            None => Offer {
                fits: Some(new),
                ..Offer::default()
            },
        };
        View {
            report,
            offer,
            before: None,
            now: None,
            own: false,
            ours: false,
            goes: false,
            // it comes along with Foyer, and is used where somebody wants it
            aside: (k.id == SPOTIFY && !have).then(|| newest(k.id).into()),
            failed: None,
            service: k.id == CONTROLLERS,
            packed: self.state().packed.contains(k.id),
        }
    }

    /// Without the parts that would come in the image.
    pub fn strip_image(&self) {
        self.state().packed.clear();
    }
}

/// What may read the screen for the recorder: of our package, and where Foyer puts it.
pub const HELPERS: [&str; 2] = [
    "/usr/lib/lutris-console/gsr/gsr-kms-server",
    "/usr/local/lib/foyer-parts/recorder/bin/gsr-kms-server",
];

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
        let answer = self
            .state()
            .answers
            .iter()
            .filter(|(k, _)| line.starts_with(k.as_str()))
            .max_by_key(|(k, _)| k.len())
            .map(|(_, v)| v.clone());
        if line.starts_with("pacman -T") {
            // what was installed since is not missing any more
            return answer.map(|(_, said)| {
                let left = said.lines().filter(|p| self.packaged(p).is_none());
                let left: String = left.map(|p| format!("{p}\n")).collect();
                (if left.is_empty() { 0 } else { 127 }, left)
            });
        }
        answer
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
    fn parts(&self) -> BTreeMap<&'static str, View> {
        KNOWN.iter().map(|k| (k.id, self.view(k))).collect()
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
    fn their_games(&self) -> Option<usize> {
        self.state().their_games
    }
    fn screen_helper(&self, _: Option<&Path>) -> bool {
        HELPERS.iter().any(|h| self.exists(Path::new(h)))
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        self.state().files.remove(path);
        Ok(())
    }
}

/// An AppImage on a CachyOS with KDE, and nothing of Foyer's yet.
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
    pc.program(&["pacman", "paru", "sudo", "spectacle"]);
    pc.answer("checkupdates", 0, &"pkg 1 -> 2\n".repeat(14));
    pc.answer("pacman -T", 127, "bubblewrap\n");
    pc.answer("locale -a", 0, "C\nPOSIX\nen_US.utf8\n");
    pc.file(
        "/etc/os-release",
        "NAME=\"CachyOS Linux\"\nPRETTY_NAME=\"CachyOS\"\nID=cachyos\nID_LIKE=arch\n",
    );
    pc.file(
        "/etc/pacman.conf",
        "[core]\n[extra]\n[multilib]\nInclude = /etc/pacman.d/mirrorlist\n",
    );
    pc.file("/proc/sys/kernel/osrelease", "6.0.0\n");
    pc.file("/usr/lib/modules/6.0.0/build/Makefile", "");
    pc.package(&["glibc 2.42-1", "systemd 258-1", "nano 8.7-1"]);
    pc.state().packed = PACKED.iter().map(|p| (*p).to_owned()).collect();
    pc.file("Downloads/Foyer.AppImage", "foyer image");
    pc
}

/// Part of the way: Steam and a normal Lutris are there.
pub fn half() -> Fake {
    let pc = fresh();
    pc.program(&["steam", "lutris", "fusermount3"]);
    pc.package(&[
        "steam 1.0.0-1",
        "lutris 0.5.22-1",
        "lib32-nvidia-utils 595.80-1",
        "nvidia-utils 595.80-1",
        "fuse3 3.17-1",
    ]);
    pc.file(
        "/proc/driver/nvidia/version",
        "NVRM version: NVIDIA UNIX x86_64 Kernel Module  595.80  Mon Jan  5 2026\n",
    );
    pc.file(
        ".local/share/Steam/steamapps/appmanifest_1.acf",
        "\"StateFlags\"  \"4\"\n",
    );
    pc.file(
        ".local/share/Steam/config/loginusers.vdf",
        "\"AccountName\"  \"player\"\n",
    );
    pc.games_in_lutris(3);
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
            "foyer-lutris 0.5.23-4",
            "foyer-recorder 6.2.2-6",
            "foyer-aria2 3.1.5-1",
            "foyer-steamgrid 0.3.0-5",
            "foyer-inputplumber 0.85.0-6",
            "foyer-presentmon 0.3.0-1",
            "foyer-ludusavi 0.32.2-2",
            "foyer-steaminput 0.1.1-1",
            "steam 1.0.0-1",
            "nvidia-utils 595.80-1",
            "lib32-nvidia-utils 595.80-1",
            "millennium 2.0-1",
            "steam-devices 1.0-1",
        ]
        .map(str::to_owned),
    );
    let list: Vec<&str> = all.iter().map(String::as_str).collect();
    pc.package(&list);
    pc.up_to_date();
    pc.answer("pacman -T", 0, "");
    pc.answer("systemctl", 0, "");
    pc.program(&["spotify", "flatpak", "rclone", "brave-origin"]);
    pc.file(HELPERS[0], "");
    for id in [MPV, YT_DLP, SCSKILLER, SPOTIFY, STEAM_ADDON] {
        pc.fetched(id);
    }
    pc.file(
        ".config/millennium/config.json",
        "{\"plugins\":{\"enabledPlugins\":[\"lutris-console\"]}}",
    );
    pc.file(
        ".config/lutris-console/config.toml",
        "# mine\noutput = \"DP-2\"   # the television\ngame_while_away = \"keep\"\nlutris_sync = true\nonline_details = true\n",
    );
    pc.file(".local/share/lutris-console/state.db", "");
    pc.file("Applications/Foyer.AppImage", "foyer image");
    pc
}

/// Everything there but in the versions of the system: the normal Lutris and InputPlumber.
pub fn normal() -> Fake {
    let pc = done();
    for gone in [
        "foyer-lutris-0.5.23-4",
        "foyer-inputplumber-0.85.0-6",
        "foyer-steaminput-0.1.1-1",
        "foyer-ludusavi-0.32.2-2",
    ] {
        pc.delete(&format!("/var/lib/pacman/local/{gone}"));
    }
    pc.package(&["lutris 0.5.23-2", "inputplumber 0.86.0-1.1"]);
    pc.program(&["inputplumber"]);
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

/// Kubuntu: another way to install, other folders.
pub fn ubuntu() -> Fake {
    let pc = fresh();
    pc.file(
        "/etc/os-release",
        "PRETTY_NAME=\"Ubuntu 26.04 LTS\"\nID=ubuntu\nID_LIKE=debian\n",
    );
    pc.program(&["apt-get", "wpctl"]);
    pc.delete("/etc/pacman.conf");
    pc.delete("/var/lib/pacman");
    pc.no_program(&["pacman", "paru"]);
    pc.no_answer("checkupdates");
    pc.no_answer("pacman -T");
    pc
}

pub const NAMES: [&str; 6] = ["fresh", "half", "done", "normal", "gnome", "ubuntu"];

/// One of [`NAMES`]; anything else is "fresh".
pub fn named(name: &str) -> Arc<dyn Host> {
    Arc::new(match name {
        "half" => half(),
        "done" => done(),
        "normal" => normal(),
        "gnome" => gnome(),
        "ubuntu" => ubuntu(),
        _ => fresh(),
    })
}
