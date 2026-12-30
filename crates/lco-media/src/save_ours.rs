//! Which Ludusavi is asked, and what is done when the console goes over to its own build of it: "Ludusavi Smart Sync", which Foyer
//! Setup installs. SPDX-License-Identifier: GPL-3.0-only
use crate::ludusavi::{BEFORE, Config as Ludu};
use crate::save_rule::{hand_back, hand_over};
use crate::saves::{Cfg, Program, Settings, args, folder_of, last_line, run};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const FLATPAK: &str = "com.github.mtkennerly.ludusavi";
/// The console's own build goes before any other one, so that the console and the window on the desktop have the same settings, the
/// same backups and the same cloud.
const OURS: &str = "ludusavi-smartsync";
/// so long its first start may take
const FIRST: Duration = Duration::from_secs(8);
/// so many whole backups of a game are kept when nobody said it
const KEPT: u32 = 5;
/// what the settings are called that gave way to the Flatpak's
const ASIDE: &str = "config.yaml.before-take-over";
/// Settings that were used last so long before the other ones are left over from another time.
const OLD: Duration = Duration::from_secs(14 * 24 * 3600);

impl Program {
    pub fn is_ours(&self) -> bool {
        self.path.file_name().is_some_and(|n| n == OURS)
    }
    pub fn in_flatpak(&self) -> bool {
        self.first.iter().any(|a| a == "run")
    }
}

pub fn find_program(path: &str, home: &Path) -> Option<Program> {
    // (the folder of the user's own programs is not on the path of every desktop)
    let own = home.join(".local/bin").join(OURS);
    match on(path, OURS).or_else(|| runs(&own).then_some(own)) {
        Some(path) => Some(Program {
            path,
            first: vec![],
        }),
        None => find_other(path, home),
    }
}

/// The one that is asked where ours is not.
fn find_other(path: &str, home: &Path) -> Option<Program> {
    if let Some(path) = on(path, "ludusavi") {
        return Some(Program {
            path,
            first: vec![],
        });
    }
    let has = [
        home.join(".local/share/flatpak/app"),
        "/var/lib/flatpak/app".into(),
    ]
    .iter()
    .any(|d| d.join(FLATPAK).is_dir());
    Some(Program {
        path: on(path, "flatpak").filter(|_| has)?,
        first: vec!["run".into(), "--command=ludusavi".into(), FLATPAK.into()],
    })
}

fn on(path: &str, name: &str) -> Option<PathBuf> {
    let mut l = std::env::split_paths(path).map(|d| d.join(name));
    l.find(|p| runs(p))
}
fn runs(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

fn there(settings: &Path) -> bool {
    settings.join("config.yaml").is_file()
}
fn flatpak_dir(home: &Path) -> PathBuf {
    home.join(".var/app").join(FLATPAK).join("config/ludusavi")
}

/// Where our build keeps its settings, as any that is not in a Flatpak does. `config`: `$XDG_CONFIG_HOME`.
fn own_dir(home: &Path, config: Option<PathBuf>) -> PathBuf {
    config
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".config"))
        .join("ludusavi")
}
/// Where this Ludusavi keeps its settings.
pub fn find_dir(p: &Program, home: &Path, config: Option<PathBuf>) -> PathBuf {
    let own = own_dir(home, config);
    let boxed = flatpak_dir(home);
    // (one without settings goes by those of the Flatpak; ours takes them over by itself, `go_over`)
    match p.in_flatpak() || !p.is_ours() && there(&boxed) && !there(&own) {
        true => boxed,
        false => own,
    }
}

/// Is Ludusavi's own window open, or is it in the system tray? It listens in this folder (`$XDG_RUNTIME_DIR`) then, whoever started it;
/// one before 0.32 does not.
pub fn window_open(p: &Program, runtime: &Path) -> bool {
    let d = match p.in_flatpak() {
        true => runtime.join("app").join(FLATPAK),
        false => runtime.into(),
    };
    let l = std::fs::read_dir(d).into_iter().flatten().flatten();
    l.into_iter().any(|e| {
        let n = e.file_name();
        let n = n.to_string_lossy();
        // (nothing is said to it: it takes that for nothing. A file that was left behind answers nobody.)
        n.starts_with("ludusavi-gui-")
            && n.ends_with(".sock")
            && UnixStream::connect(e.path()).is_ok()
    })
}

/// When was the Ludusavi with these settings last run? It writes its log beside them.
fn last_run(settings: &Path) -> Option<SystemTime> {
    let l = std::fs::read_dir(settings).ok()?.flatten();
    l.filter_map(|e| e.metadata().ok()?.modified().ok()).max()
}
/// The Flatpak's settings count while it is what the console asked until now. Where it is not installed any more, it may have gone a
/// moment ago, or its settings are what was left behind of it long ago.
fn counts(boxed: &Path, own: &Path, path: &str, home: &Path) -> bool {
    match find_other(path, home) {
        Some(p) => p.in_flatpak(),
        None => match (last_run(own), last_run(boxed)) {
            (Some(own), Some(boxed)) => own.duration_since(boxed).map_or(true, |d| d < OLD),
            _ => true,
        },
    }
}

/// The console asks its own build for the first time: this is done once, before anything is read or written in its settings. What was
/// set stays, and so do the backups, wherever they are. `runtime`: `$XDG_RUNTIME_DIR` (`window_open`).
/// - It has no settings yet: it takes over those of the Flatpak by itself, when it is started. Where there are none either, these are the
///   first ones.
/// - It has some, and until now the Flatpak was asked: `gives_way` says which of the two go on. If its own do, what the console's pages
///   wrote in the Flatpak's is added. Where the console asked for nothing yet, that is only what is looked at more: games that were added
///   there, and folders.
/// - Only where there never was a backup are they kept with Ludusavi's own: its window shows them then, and its cloud and its smart
///   sync take them along.
pub fn go_over(cfg: &Cfg, path: &str, runtime: Option<&Path>) -> Result<(), String> {
    if !cfg.program.is_ours() {
        return Ok(());
    }
    readable(&cfg.settings)?;
    let mut set = Settings::read(&cfg.settings);
    // A window that is open writes its settings as a whole, without what others wrote there. The stores that are left out count just as
    // well while they stand here, so they go over another time.
    let open = runtime.is_some_and(|d| window_open(&cfg.program, d));
    if set.ours {
        return if open { Ok(()) } else { come_back(cfg, set) };
    }
    let used = cfg.settings.exists();
    let home = &cfg.roots.home;
    let dir = cfg.ludu.as_deref().ok_or("Its settings are not known.")?;
    let boxed = flatpak_dir(home);
    let aside = dir.join(ASIDE);
    if aside.is_file() && !there(dir) {
        // it was cut off the last time, before the others were there: from the beginning again
        std::fs::rename(&aside, dir.join("config.yaml")).map_err(|e| e.to_string())?;
    }
    // (or a little later: the others go on already)
    let gave = aside.is_file();
    let both = !gave && there(dir) && there(&boxed) && counts(&boxed, dir, path, home);
    // (settings that cannot be read are none)
    let old = both.then(|| Ludu::read(&boxed).ok()).flatten();
    let mine = match (gave, &old) {
        (true, _) => Some(Ludu::read_file(dir, ASIDE)?),
        (_, Some(_)) => Some(Ludu::read(dir)?),
        _ => None,
    };
    let two = mine.as_ref().zip(old.as_ref());
    let way = gave || two.is_some_and(|(mine, old)| gives_way(mine, old, &set, home));
    first_start(cfg, dir, way && !gave)?;

    let mut c = Ludu::read(dir)?;
    let mut changed = false;
    match (&mine, &old) {
        (Some(mine), _) if way => changed = c.add_from(mine, home, false),
        (_, Some(old)) if used || boxed.join(BEFORE).is_file() => {
            changed = c.add_from(old, home, true);
            let apart = folder(old, home) != folder(&c, home) && holds(old, home);
            if set.place == "ludusavi" && apart && !set.sent(&old.cloud()) {
                // the backups were kept with the Flatpak's own until now: they go on there, and as many of them
                set = set.made(old.making());
                set.place = "own".into();
                set.folder = old.backup_path();
                set.cloud = None;
            } else if set.place == "ludusavi" {
                let m = old.making();
                changed |= c.keep_at_least(m.full, m.small);
            }
        }
        // the console never asked for a backup, so it cannot say which of the two were lived with: nothing goes missing of either
        (_, Some(old)) => changed = c.add_from(old, home, false),
        _ => {}
    }
    if !used && !any(&cfg.data.join("saves")) {
        set.place = "ludusavi".into();
        changed |= c.making().is_usual() && c.keep_at_least(KEPT, 0);
    }
    changed |= !open && hand_over(&mut set, &mut c);
    if changed {
        c.write()?;
    }
    set.ours = true;
    set.keep(&cfg.settings).map_err(|e| e.to_string())
}

/// Settings that are there but cannot be read (somebody made a slip in them) count as none everywhere: they must not be written over by
/// something nobody asked for.
fn readable(file: &Path) -> Result<(), String> {
    let r = match std::fs::read_to_string(file) {
        Ok(t) => t
            .parse::<toml::Table>()
            .map(drop)
            .map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    };
    r.map_err(|e| format!("{} cannot be read: {e}", file.display()))
}

/// Our build was asked before, and is again: the stores that were left out while another one was stand in its settings from now on.
fn come_back(cfg: &Cfg, mut set: Settings) -> Result<(), String> {
    let Some(dir) = cfg.ludu.as_deref().filter(|d| there(d)) else {
        return Ok(());
    };
    if !set.out.iter().any(|p| cfg.ruled_there(p)) {
        return Ok(());
    }
    let mut c = Ludu::read(dir)?;
    hand_over(&mut set, &mut c);
    c.write()?;
    set.keep(&cfg.settings).map_err(|e| e.to_string())
}
/// Another Ludusavi is asked again after ours was: it was taken off, say. The stores that are left out stood in the settings of ours, where
/// the other one does not look, or which it does not understand: the console goes by them itself from now on.
pub fn go_back(cfg: &Cfg, config: Option<PathBuf>) -> Result<(), String> {
    let mut set = Settings::read(&cfg.settings);
    let dir = own_dir(&cfg.roots.home, config);
    if cfg.program.is_ours() || !set.ours || !there(&dir) {
        return Ok(());
    }
    let mut c = Ludu::read(&dir)?;
    if hand_back(&mut set, &mut c) {
        set.keep(&cfg.settings).map_err(|e| e.to_string())?;
        c.write()?;
    }
    Ok(())
}

/// Its first start, which writes its settings when there are none. `way`: there are some, and they are put aside for it.
fn first_start(cfg: &Cfg, dir: &Path, way: bool) -> Result<(), String> {
    let (file, aside) = (dir.join("config.yaml"), dir.join(ASIDE));
    if way {
        std::fs::rename(&file, &aside).map_err(|e| e.to_string())?;
    }
    if there(dir) {
        return Ok(());
    }
    let said = run(&cfg.program, &args(&["config", "show"]), FIRST);
    if there(dir) {
        return Ok(());
    }
    if way {
        let _ = std::fs::rename(&aside, &file);
    }
    Err(said.map_or_else(|e| e, |x| last_line(&x.1)))
}

/// Do the settings our build has (`mine`) give way to those of the Flatpak (`old`)? They are left over from another time then: no cloud is
/// set up in them, the Flatpak's have one or backups of their own, and there are none that only these know of. Backups that only these
/// know of count for nothing where the console kept its own with the Flatpak's: those are the settings that are lived with.
fn gives_way(mine: &Ludu, old: &Ludu, set: &Settings, home: &Path) -> bool {
    let cloud = |c: &Ludu| !c.cloud().remote.is_empty();
    let apart = folder(mine, home) != folder(old, home);
    let more = cloud(old) || apart && holds(old, home);
    !cloud(mine) && more && (set.place == "ludusavi" || !(apart && holds(mine, home)))
}
/// Where its backups are: the folder itself, whatever name it goes by there.
fn folder(c: &Ludu, home: &Path) -> Option<PathBuf> {
    folder_of(&c.backup_path(), home).map(real)
}
fn real(p: PathBuf) -> PathBuf {
    std::fs::canonicalize(&p).unwrap_or(p)
}
/// Are there backups in its folder? One that is not there may be on a drive that is not here now, unless it is the one Ludusavi begins
/// with.
fn holds(c: &Ludu, home: &Path) -> bool {
    let first = home.join("ludusavi-backup");
    folder(c, home).is_some_and(|d| any(&d) || !d.is_dir() && d != first)
}

/// Is there a backup of any game in this folder?
fn any(d: &Path) -> bool {
    let l = std::fs::read_dir(d).into_iter().flatten().flatten();
    l.into_iter()
        .any(|e| e.path().join("mapping.yaml").exists())
}

#[cfg(test)]
#[path = "save_ours_tests.rs"]
mod tests;
