//! The library of Foyer's own Lutris, before it is used for the first time.
//!
//! Foyer brings a Lutris of its own (docs/components.md), which shares nothing with the Lutris of the system: not the library, not the
//! settings, not the sign-ins. Up to Foyer 0.3.0 both worked in `~/.local/share/lutris`. So that nobody loses a game, a category or a
//! setting, somebody who used Foyer before gets a copy of that library, once; the numbers of the games stay the same, because what
//! Foyer knows about them hangs on those. What was there is only read. Everybody else begins with an empty library.
//!
//! `lco_base::parts` takes our Lutris for the one in use when its `pga.db` is there, so that file comes last: after a crash in here the
//! next start begins again, and until it is done Foyer goes on as before. SPDX-License-Identifier: GPL-3.0-only

use crate::paths::LutrisPaths;
use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

/// What was done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ready {
    /// Nothing was to be done.
    Was,
    /// The library that Foyer used until now was copied: so many games.
    Copied(usize),
    /// A new, empty one.
    Fresh,
}

/// Keys of `lutris.conf` that are not copied. All but the last name folders: with them, the copy would go on working in those of the
/// other one. Without the last it is dark, as Foyer is, until the user picks something else in it.
const NOT_COPIED: [&str; 6] = [
    "pga_path",
    "cache_dir",
    "runner_dir",
    "runtime_dir",
    "cache_path",
    "preferred_theme",
];

/// Folders of the library that are copied whole.
const WHOLE: [&str; 4] = ["games", "coverart", "banners", "steamgrid"];

/// Make the library of our Lutris when it has none. `had`: Foyer ran here before. `tree`: the files of our Lutris.
pub fn make_ready(had: bool) -> Result<Ready, String> {
    let data = lco_base::parts::data_home().ok_or("there is no home folder")?;
    if !lco_base::parts::lutris_waits(&data) {
        return Ok(Ready::Was);
    }
    let own = data.join(lco_base::parts::OWN_LUTRIS);
    let tree = data.join("lutris-console/components/lutris/current/tree");
    let before = LutrisPaths::of_the_system(&|k| std::env::var_os(k));
    let prepare = |_: &Path| prepare(&tree);
    ready(&before, &own, had, &prepare)
}

fn ready(
    before: &LutrisPaths,
    own: &Path,
    had: bool,
    prepare: &dyn Fn(&Path) -> Result<(), String>,
) -> Result<Ready, String> {
    let at = |e: io::Error| format!("{}: {e}", own.display());
    std::fs::create_dir_all(own).map_err(at)?;
    let games = had.then(|| games_in(&before.pga_path)).flatten();
    let Some(games) = games else {
        prepare(own)?;
        return match own.join("pga.db").is_file() {
            true => Ok(Ready::Fresh),
            false => Err("Lutris made no library".into()),
        };
    };
    copy(before, own).map_err(at)?;
    let (new, db) = (own.join("pga.db.new"), own.join("pga.db"));
    let _ = std::fs::remove_file(&new);
    dump(&before.pga_path, &new).map_err(|e| format!("{}: {e}", before.pga_path.display()))?;
    std::fs::rename(&new, &db).map_err(at)?;
    // a library of an older Lutris gets what ours needs. Lutris does that at its start too, so this may fail
    if let Err(e) = prepare(own) {
        tracing::warn!("our Lutris: {e}");
    }
    Ok(Ready::Copied(games))
}

/// How many games the library at `pga` holds. `None`: there is none, or it cannot be read.
fn games_in(pga: &Path) -> Option<usize> {
    let c = read_only(pga).ok()?;
    let n: i64 = c
        .query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))
        .ok()?;
    Some(n as usize)
}

fn read_only(pga: &Path) -> rusqlite::Result<rusqlite::Connection> {
    use rusqlite::OpenFlags;
    let c = rusqlite::Connection::open_with_flags(
        pga,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    c.busy_timeout(Duration::from_secs(5))?;
    Ok(c)
}

/// A whole copy of a database, also while another program has it open.
fn dump(pga: &Path, to: &Path) -> rusqlite::Result<()> {
    read_only(pga)?
        .execute("VACUUM INTO ?1", [to.to_string_lossy()])
        .map(|_| ())
}

/// Everything but the library itself.
fn copy(before: &LutrisPaths, own: &Path) -> io::Result<()> {
    let settings = before.settings_dir();
    if let Ok(conf) = std::fs::read_to_string(settings.join("lutris.conf")) {
        std::fs::write(own.join("lutris.conf"), without_some(&conf))?;
    }
    file(&settings.join("system.yml"), &own.join("system.yml"))?;
    for d in WHOLE {
        for from in [&before.data_dir, settings] {
            folder(&from.join(d), &own.join(d), &|_| true)?;
        }
    }
    folder(&before.icons_dir, &own.join("icons"), &|p| {
        let n = p.file_name().unwrap_or_default().to_string_lossy();
        n.starts_with("lutris_")
    })?;
    // the settings of the runners, and of the programs only those that a game names: Lutris fetches the others when it needs them
    let yml = |p: &Path| p.extension().is_some_and(|e| e == "yml");
    folder(&settings.join("runners"), &own.join("runners"), &yml)?;
    let runtime = before.data_dir.join("runtime");
    if room(own, size_of(&runtime)) {
        folder(&runtime, &own.join("runtime"), &|_| true)?;
    }
    let mut files = files_in(&own.join("games"));
    files.extend(files_in(&own.join("runners")));
    bring_programs(&before.data_dir, own, &words_of(&files))
}

/// (a copy takes no room on a file system that shares what is the same, but not every one does)
fn room(at: &Path, size: u64) -> bool {
    let fits = crate::trim::free(at).is_none_or(|free| free / 2 > size);
    if !fits {
        tracing::warn!("our Lutris: no room to copy its programs, it fetches them again");
    }
    fits
}

/// The programs of the runners that `names` has, out of the folder of another Lutris, when ours has them not yet: a version of Wine, or a
/// whole emulator.
pub(crate) fn bring_programs(from: &Path, own: &Path, names: &HashSet<String>) -> io::Result<()> {
    let (from, own) = (from.join("runners"), own.join("runners"));
    for runner in subfolders(&from) {
        let many = ["wine", "proton"].iter().any(|n| runner.ends_with(n));
        let all = match many {
            true => subfolders(&runner),
            false => vec![runner],
        };
        for p in all {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            let Ok(rel) = p.strip_prefix(&from) else {
                continue;
            };
            let to = own.join(rel);
            if !names.contains(name.as_ref()) || to.exists() || !room_for(&own, &p)? {
                continue;
            }
            // whole or not at all: half a Wine would be taken for one
            let new = to.with_extension("new");
            let _ = std::fs::remove_dir_all(&new);
            folder(&p, &new, &|_| true)?;
            std::fs::rename(&new, &to)?;
        }
    }
    Ok(())
}

fn room_for(own: &Path, p: &Path) -> io::Result<bool> {
    std::fs::create_dir_all(own)?;
    Ok(room(own, size_of(p)))
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    (std::fs::read_dir(dir).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect()
}

/// Every word of these files of settings: the names of the programs that are needed are among them, as `version: wine-ge-8-26-x86_64` or as
/// the section `libretro:` of a game that runs with it.
pub(crate) fn words_of(files: &[PathBuf]) -> HashSet<String> {
    let mut out = HashSet::new();
    for f in files {
        let text = std::fs::read_to_string(f).unwrap_or_default();
        for w in text.split(|c: char| c.is_whitespace() || "'\"/".contains(c)) {
            out.insert(w.trim_end_matches(':').to_string());
        }
    }
    out
}

fn without_some(conf: &str) -> String {
    let named = |l: &&str| {
        let key = l.split('=').next().unwrap_or_default().trim();
        !NOT_COPIED.contains(&key)
    };
    conf.lines()
        .filter(named)
        .flat_map(|l| [l, "\n"])
        .collect::<String>()
}

fn subfolders(dir: &Path) -> Vec<PathBuf> {
    (std::fs::read_dir(dir).into_iter().flatten().flatten())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect()
}

fn size_of(dir: &Path) -> u64 {
    (std::fs::read_dir(dir).into_iter().flatten().flatten())
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => size_of(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()),
            _ => 0,
        })
        .sum()
}

/// A file that is not there is none that is missing.
fn file(from: &Path, to: &Path) -> io::Result<()> {
    match std::fs::copy(from, to) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        r => r.map(|_| ()),
    }
}

/// The files of a folder that `take` wants, with everything in its subfolders. Links stay links.
fn folder(from: &Path, to: &Path, take: &dyn Fn(&Path) -> bool) -> io::Result<()> {
    let all = match std::fs::read_dir(from) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        r => r?,
    };
    std::fs::create_dir_all(to)?;
    for e in all {
        let e = e?;
        let (p, kind) = (e.path(), e.file_type()?);
        if !take(&p) {
            continue;
        }
        let at = to.join(e.file_name());
        if kind.is_dir() {
            folder(&p, &at, take)?;
        } else if kind.is_symlink() {
            let _ = std::fs::remove_file(&at);
            std::os::unix::fs::symlink(std::fs::read_link(&p)?, &at)?;
        } else if kind.is_file() {
            file(&p, &at)?;
        }
    }
    Ok(())
}

/// Lutris itself makes its folders and the tables of its library, or adds what an older one lacks. No window.
fn prepare(tree: &Path) -> Result<(), String> {
    const MAKE: &str = "import sys\n\
        sys.path.insert(0, sys.argv[1])\n\
        import gi\n\
        gi.require_version('Gtk', '3.0')\n\
        from lutris.startup import init_dirs\n\
        from lutris.database.schema import syncdb\n\
        init_dirs()\n\
        syncdb()\n";
    let out = Command::new(lco_base::parts::lutris_python_in(tree))
        .args(["-I", "-c", MAKE])
        .arg(tree.join("lib/lutris"))
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("python3: {e}"))?;
    match out.status.success() {
        true => Ok(()),
        false => {
            let said = String::from_utf8_lossy(&out.stderr);
            Err(said.trim().lines().last().unwrap_or_default().to_string())
        }
    }
}

#[cfg(test)]
#[path = "own_lutris_tests.rs"]
mod tests;
