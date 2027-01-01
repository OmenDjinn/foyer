//! The copies of a part that are not in its own folder: what came with Foyer or one of its packages, and what the user put there.
//! Which version it is says its checksum: the lists have those of every version. SPDX-License-Identifier: GPL-3.0-only

use crate::list::Release;
use crate::parts::{
    BROWSER, CONTROLLERS, DETAILS, DOWNLOADS, Known, LUDUSAVI, LUTRIS, MPV, PICTURES, PRESENTMON,
    RECORDER, SCSKILLER, SPOTIFY, STEAM_ADDON, STEAMINPUT, YT_DLP, is_script, is_theme,
};
use crate::store::Dirs;
use lco_update::sums;
use std::collections::HashMap;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Where Foyer Setup put SCSKiller, up to Foyer 0.2.4: in the home folder.
pub const SETUP: &str = ".local/bin/SCSKiller-x86_64.AppImage";
/// The one that Foyer 0.2.0 to 0.2.4 put there. It is known without the list, so also where there is no network.
const BY_OLDER: (&str, &str) = (
    "a3366b9aee810cd558829e94b41b56ff4ca343a44a8d01d8c378d7536449bf7a",
    "1.4.10-1",
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// it is one of ours, and came with Foyer
    Foyer,
    /// it is one of ours, from a system package
    System,
    /// no list knows it: the user made it, or it is the normal one of the distribution
    Own,
    /// the normal one of the distribution, which serves until ours is there
    Spare,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outside {
    pub path: PathBuf,
    /// `None`: no list knows it
    pub version: Option<String>,
    pub origin: Origin,
}

pub fn is_program(p: &Path) -> bool {
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Where a copy of the part is looked for, in this order: as Foyer did before there were parts.
pub(crate) fn places(k: &Known, d: &Dirs) -> Vec<PathBuf> {
    match k.id {
        RECORDER => {
            let env = std::env::var_os("LCO_GSR").map(PathBuf::from);
            let lib = d.libs.iter().map(|l| l.join("gsr/gpu-screen-recorder"));
            env.into_iter().chain(lib).collect()
        }
        DOWNLOADS => {
            let env = std::env::var_os("LCO_ARIA2C").map(PathBuf::from);
            let lib = d.libs.iter().map(|l| l.join("aria2c/aria2c"));
            env.into_iter().chain(lib).chain(spares(k, d)).collect()
        }
        PRESENTMON => [d.home.join(".local/bin")]
            .iter()
            .chain(&d.path)
            .map(|p| p.join("presentmon"))
            .collect(),
        SCSKILLER => {
            let path = d.path.iter().map(|p| p.join("scskiller"));
            // our setup put it into the first of these two
            let ours = d.home.join(SETUP);
            path.chain([ours])
                .chain(images(&d.home.join("Applications")))
                .collect()
        }
        LUDUSAVI => (d.path.iter().cloned())
            .chain([d.home.join(".local/bin")])
            .map(|p| p.join("ludusavi-smartsync"))
            .chain(spares(k, d))
            .collect(),
        // as `lco_core::launch` looks for it
        LUTRIS => (d.path.iter().cloned())
            .chain([d.home.join(".local/bin"), d.system.join("usr/bin")])
            .map(|p| p.join("lutris"))
            // the starter that our picture program puts there only passes on to the installed one
            .filter(|p| !passes_on(p, d))
            .collect(),
        PICTURES => {
            let path = d.path.iter().map(|p| p.join("lutris-steamgrid-heroes"));
            let starter = d.path.iter().cloned().chain([d.home.join(".local/bin")]);
            let beside = starter.filter_map(|p| lco_base::parts::pictures_of(&p.join("lutris")));
            path.chain(beside).collect()
        }
        SPOTIFY => {
            let env = std::env::var_os("LCO_SPOTIFY").map(PathBuf::from);
            let lib = d.libs.iter().map(|l| l.join(lco_spotify::BESIDE));
            env.into_iter().chain(lib).collect()
        }
        // the one systemd starts, whatever lies elsewhere
        CONTROLLERS => crate::root::installed(d).into_iter().collect(),
        STEAMINPUT => (d.path.iter().cloned())
            .chain([d.home.join(".local/bin"), d.system.join("usr/bin")])
            .map(|p| p.join("steaminput-shim"))
            .collect(),
        // (none of ours lies outside)
        MPV | YT_DLP => spares(k, d),
        _ => vec![],
    }
}

/// Is this `lutris` the small starter of our package `foyer-steamgrid`? One that names another folder is of somebody who builds.
fn passes_on(p: &Path, d: &Dirs) -> bool {
    let ours = d.system.join("usr/lib/lutris-steamgrid");
    p.starts_with(&d.home) && lco_base::parts::pictures_of(p).is_some_and(|m| m.starts_with(&ours))
}

/// The images of SCSKiller in a folder, the newest first.
fn images(dir: &Path) -> Vec<PathBuf> {
    let numbers = |p: &PathBuf| -> Vec<u64> {
        let n = p.file_name().unwrap_or_default().to_string_lossy();
        n.split(|c: char| !c.is_ascii_digit())
            .filter_map(|t| t.parse().ok())
            .collect()
    };
    let mut l: Vec<PathBuf> = (std::fs::read_dir(dir).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().unwrap_or_default().to_string_lossy();
            let n = n.to_lowercase();
            n.contains("scskiller") && n.ends_with(".appimage")
        })
        .collect();
    l.sort_by_key(|p| std::cmp::Reverse(numbers(p)));
    l
}

/// Did our setup put this copy there? It lies in the home folder and is one of ours, so it may go with the extension.
pub fn by_setup(k: &Known, d: &Dirs, o: &Outside) -> bool {
    let at = match k.id {
        SCSKILLER => d.home.join(SETUP),
        STEAM_ADDON => crate::steam::place(d).join(program_in_place(k)),
        _ => return false,
    };
    o.origin == Origin::Foyer && o.path == at
}

/// The main file of the add-on, from its own folder.
fn program_in_place(k: &Known) -> &Path {
    Path::new(k.program)
        .strip_prefix(crate::steam::PLUGIN)
        .unwrap_or(Path::new(k.program))
}

/// The add-on for Steam that Foyer Setup, or the user, put there.
fn addon(k: &Known, d: &Dirs, releases: &[&Release]) -> Option<Outside> {
    let dir = crate::steam::outside(d)?;
    let path = dir.join(program_in_place(k));
    let says = crate::steam::version(&dir)?;
    let sum = sum(&path);
    let same = |r: &&&Release| crate::upstream(&r.version) == says;
    let mark = |r: &&&Release| sum.is_some() && r.marks.get(k.program) == sum.as_ref();
    let listed = releases.iter().filter(same).find(mark);
    // it is not the one that was published under this number: somebody builds it
    let own = listed.is_none()
        && releases
            .iter()
            .any(|r| same(&&r) && r.marks.contains_key(k.program));
    Some(Outside {
        path,
        version: (!own).then(|| listed.map_or(says, |r| r.version.clone())),
        origin: if own { Origin::Own } else { Origin::Foyer },
    })
}

/// A theme as it came with Foyer. It says its version itself.
fn theme(k: &Known, d: &Dirs) -> Option<Outside> {
    let path = d.themes.iter().map(|t| t.join(k.program));
    let path = path.into_iter().find(|p| p.is_file())?;
    Some(Outside {
        version: crate::theme::read(&path).ok().map(|t| t.version),
        path,
        origin: Origin::Foyer,
    })
}

/// Where one lies that others brought and that does until ours is there.
fn spares(k: &Known, d: &Dirs) -> Vec<PathBuf> {
    match k.id {
        DOWNLOADS => d.path.iter().map(|p| p.join("aria2c")).collect(),
        LUDUSAVI => d.path.iter().map(|p| p.join("ludusavi")).collect(),
        MPV => d.path.iter().map(|p| p.join("mpv")).collect(),
        YT_DLP => d.path.iter().map(|p| p.join("yt-dlp")).collect(),
        // (our own package has the same name for its program)
        LUTRIS if packaged(k, d).is_none() => (d.path.iter().cloned())
            .chain([d.system.join("usr/bin")])
            .filter(|p| p.starts_with(d.system.join("usr")))
            .map(|p| p.join("lutris"))
            .collect(),
        CONTROLLERS if packaged(k, d).is_none() => vec![d.system.join("usr/bin/inputplumber")],
        _ => vec![],
    }
}

/// `releases`: of all lists. The same version may be in two of them with another checksum: a copy that was built on this PC.
pub fn find(k: &Known, d: &Dirs, releases: &[&Release]) -> Option<Outside> {
    // another person of this PC installed a version of ours, or the home folder is a new one: it runs all the same
    let theirs = || crate::root::named(d).filter(|_| k.id == CONTROLLERS);
    if let Some(v) = theirs().filter(|_| !d.part(k.id).join(lco_base::parts::CURRENT).exists()) {
        return Some(Outside {
            path: crate::root::path(d, &v),
            version: Some(v),
            origin: Origin::Foyer,
        });
    }
    if k.id == STEAM_ADDON {
        return addon(k, d, releases);
    }
    if is_theme(k) {
        return theme(k, d);
    }
    let built_in = match k.id {
        BROWSER => Some(lco_web::Set::built_in().sheet.version.clone()),
        DETAILS => Some(lco_details::Set::built_in().version.clone()),
        _ => None,
    };
    if built_in.is_some() {
        // it is in the program, so it is never missing
        return Some(Outside {
            path: std::env::current_exe().unwrap_or_default(),
            version: built_in,
            origin: Origin::Foyer,
        });
    }
    let path = places(k, d).into_iter().find(|p| is_program(p))?;
    if k.id == SPOTIFY {
        // built together with this program, so of the same version
        return Some(Outside {
            path,
            version: Some(lco_spotify::VERSION.into()),
            origin: Origin::Foyer,
        });
    }
    let sum = sum(&path);
    // (`bin/aria2c`, and `bin/aria2c 2` of the build for other systems)
    let is = |(file, mark): (&String, &String)| {
        file.split(' ').next() == Some(k.program) && Some(mark) == sum.as_ref()
    };
    let version = releases
        .iter()
        .find(|r| !is_script(k) && r.marks.iter().any(is))
        .map(|r| r.version.clone());
    let older = || k.id == SCSKILLER && sum.as_deref() == Some(BY_OLDER.0);
    let version = version.or_else(|| older().then(|| BY_OLDER.1.into()));
    // (no package puts anything there)
    let local = path.starts_with(d.system.join("usr/local"));
    let system = path.starts_with(d.system.join("usr")) && !local;
    let spare = spares(k, d).contains(&path);
    // one that no list knows yet, from a package of ours: the package says it
    let version = version.or_else(|| packaged(k, d).filter(|_| system && !spare));
    let origin = match &version {
        None if spare => Origin::Spare,
        None => Origin::Own,
        Some(_) if system => Origin::System,
        Some(_) => Origin::Foyer,
    };
    Some(Outside {
        path,
        version,
        origin,
    })
}

/// The version of our Arch package of the part, by the name of its folder at pacman: `foyer-recorder-6.2.2-5`. Nothing is run.
fn packaged(k: &Known, d: &Dirs) -> Option<String> {
    package(&d.system, k.package)
}

pub(crate) fn package(system: &Path, name: &str) -> Option<String> {
    let all = std::fs::read_dir(system.join("var/lib/pacman/local")).ok()?;
    let of = name;
    all.flatten().find_map(|e| {
        let name = e.file_name().into_string().ok()?;
        let v = name.strip_prefix(of)?.strip_prefix('-')?;
        // `foyer-recorder-extra-1-1` is another one
        (v.starts_with(|c: char| c.is_ascii_digit()) && v.split('-').count() == 2).then(|| v.into())
    })
}

/// The file it was: its number, size and time.
type Mark = (PathBuf, u64, u64, i64, i64);

/// The SHA-256 of a file. It is read once, and again only when it was changed.
pub fn sum(p: &Path) -> Option<String> {
    static KNOWN: Mutex<Option<HashMap<Mark, String>>> = Mutex::new(None);
    let m = std::fs::metadata(p).ok()?;
    let mark = (
        p.to_path_buf(),
        m.ino(),
        m.size(),
        m.mtime(),
        m.mtime_nsec(),
    );
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let known = known.get_or_insert_default();
    if let Some(s) = known.get(&mark) {
        return Some(s.clone());
    }
    let (s, _) = sums::of_file(p, None).ok()?;
    known.retain(|k, _| k.0 != p);
    known.insert(mark, s.clone());
    Some(s)
}
