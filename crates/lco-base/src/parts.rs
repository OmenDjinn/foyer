//! Where the parts of Foyer lie that are updated on their own (docs/components.md). Only the look at what is chosen: every
//! program of Foyer does that, and it reads no list and no state. `lco-parts` chooses. SPDX-License-Identifier: GPL-3.0-only

use std::path::{Path, PathBuf};

/// The link in the folder of a part that names the version in use.
pub const CURRENT: &str = "current";
/// The files of a version.
pub const TREE: &str = "tree";

/// Foyer's own Lutris keeps its library, its settings, its pictures and its sign-ins in this folder of the data home, and what can be
/// made again in the one of the same name of the cache home. The Lutris of the system keeps its own, and neither reads the other's.
pub const OWN_LUTRIS: &str = "lutris-console/lutris";
/// The name of its window on the session bus. With the one of the system's Lutris (`net.lutris.Lutris`), a game that Foyer starts would
/// be handed to that one's window while it is open, which would start the game with this number in its own library.
pub const OWN_LUTRIS_NAME: &str = "org.lutrisconsole.Lutris";

/// `$XDG_DATA_HOME`, else `~/.local/share`.
pub fn data_home() -> Option<PathBuf> {
    let abs = |k: &str| {
        std::env::var_os(k)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    abs("XDG_DATA_HOME").or_else(|| Some(abs("HOME")?.join(".local/share")))
}

/// The folder of all parts.
pub fn root() -> Option<PathBuf> {
    Some(data_home()?.join("lutris-console/components"))
}

/// The file `rel` of the part `id` in the version that is in use. `None`: none of ours is in use, so the caller looks where
/// such a program lay before there were parts. The path goes through the link: it stays right after an update.
///
/// Our Lutris counts from the moment its library is there: until then everything goes on with the one outside and its library.
pub fn file(id: &str, rel: &str) -> Option<PathBuf> {
    let data = data_home()?;
    if id == "lutris" && lutris_waits(&data) {
        return None;
    }
    let p = tree_in(&data, id).join(rel);
    p.exists().then_some(p)
}

fn tree_in(data_home: &Path, id: &str) -> PathBuf {
    let parts = data_home.join("lutris-console/components");
    parts.join(id).join(CURRENT).join(TREE)
}

/// Does the Lutris in this folder keep its things apart from those of the system's? Up to 0.5.23-3 it did not.
pub fn lutris_keeps_apart(tree: &Path) -> bool {
    tree.join("lib/lutris/lutris/build_profile.py").is_file()
}

/// Is our Lutris chosen, and has no library yet? The console makes one at its start, before it reads any.
pub fn lutris_waits(data_home: &Path) -> bool {
    lutris_keeps_apart(&tree_in(data_home, "lutris"))
        && !data_home.join(OWN_LUTRIS).join("pga.db").is_file()
}

/// The folder of our own Lutris, when that is the one in use. `None`: the one outside is, or an older one of ours, and both work in the
/// folder of the system's.
pub fn own_lutris_in(data_home: &Path) -> Option<PathBuf> {
    (lutris_keeps_apart(&tree_in(data_home, "lutris")) && !lutris_waits(data_home))
        .then(|| data_home.join(OWN_LUTRIS))
}

/// [`own_lutris_in`] of this process' data home.
pub fn own_lutris() -> Option<PathBuf> {
    own_lutris_in(&data_home()?)
}

/// The folder `rel` of a part, at its real place and not through the link: a program that reads from it all the time goes on with the
/// files it began with, whatever is installed meanwhile.
pub fn folder(id: &str, rel: &str) -> Option<PathBuf> {
    file(id, rel)?.canonicalize().ok().filter(|p| p.is_dir())
}

/// `ffmpeg` or `ffprobe`: the one of the part "mpv", else that of the system.
pub fn video(program: &str) -> std::process::Command {
    let ours = file("mpv", &format!("bin/{program}"));
    std::process::Command::new(ours.unwrap_or_else(|| program.into()))
}

/// The folder with the modules of our Lutris, when that part is in use: for Python programs that import it (`PYTHONPATH`).
pub fn lutris_modules() -> Option<PathBuf> {
    file("lutris", "lib/lutris")
}

/// The Python of the system.
pub const SYSTEM_PYTHON: &str = "/usr/bin/python3";

/// The Python that the Lutris in this folder runs on: our own one brings a starter along, which takes the Python, GTK and WebKit of the
/// part "lutris-base" and only without that one the system's. Any other Lutris runs on the system's.
pub fn lutris_python_in(tree: &Path) -> PathBuf {
    let p = tree.join("bin/python3");
    match p.is_file() {
        true => p,
        false => SYSTEM_PYTHON.into(),
    }
}

/// A Python program that imports Lutris, with the modules and the Python of ours when that part is in use.
pub fn with_lutris(program: &Path) -> std::process::Command {
    with_lutris_in(file("lutris", "").as_deref(), program)
}

/// [`with_lutris`], with ours also while it has no library yet: for a look whether the program works with the Lutris that is about to be
/// used. On a new PC there is no other one.
pub fn with_chosen_lutris(program: &Path) -> std::process::Command {
    let tree = data_home().map(|d| tree_in(&d, "lutris"));
    with_lutris_in(tree.as_deref(), program)
}

fn with_lutris_in(tree: Option<&Path>, program: &Path) -> std::process::Command {
    let modules = tree.map(|t| t.join("lib/lutris")).filter(|m| m.exists());
    let (Some(tree), Some(modules)) = (tree, modules) else {
        return std::process::Command::new(program);
    };
    let python = tree.join("bin/python3");
    let mut c = match python.exists() {
        true => {
            let mut c = std::process::Command::new(python);
            c.arg(program);
            c
        }
        false => std::process::Command::new(program),
    };
    c.env("PYTHONPATH", modules);
    c
}

/// The picture program of games (lutris-steamgrid) that the starter `lutris`, a small script it makes, says it lies beside. `None`: this
/// is no such starter.
pub fn pictures_of(lutris: &Path) -> Option<PathBuf> {
    use std::io::Read;
    let mut head = vec![];
    let f = std::fs::File::open(lutris).ok()?;
    f.take(4096).read_to_end(&mut head).ok()?;
    let head = String::from_utf8_lossy(&head);
    let at = head
        .lines()
        .find_map(|l| l.strip_prefix("MOD_LAUNCHER='")?.strip_suffix('\''))?;
    let p = Path::new(at).parent()?.join("lutris-steamgrid-heroes");
    p.is_absolute().then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_of_lutris_runs_on_the_python_that_came_with_it() {
        let t = tempfile::tempdir().unwrap();
        let (tree, program) = (t.path(), Path::new("/x/pictures"));
        let said = |tree| {
            let c = with_lutris_in(tree, program);
            let path = c.get_envs().find(|(k, _)| *k == "PYTHONPATH");
            let path = path.and_then(|(_, v)| Some(PathBuf::from(v?)));
            (PathBuf::from(c.get_program()), c.get_args().count(), path)
        };
        // none of ours: its own first line says what it runs on
        assert_eq!(said(None), (program.into(), 0, None));
        assert_eq!(said(Some(tree)), (program.into(), 0, None));
        // one that brings no Python, and one that does
        let modules = tree.join("lib/lutris");
        std::fs::create_dir_all(&modules).unwrap();
        assert_eq!(said(Some(tree)), (program.into(), 0, Some(modules.clone())));
        std::fs::create_dir_all(tree.join("bin")).unwrap();
        std::fs::write(tree.join("bin/python3"), "").unwrap();
        let python = tree.join("bin/python3");
        assert_eq!(said(Some(tree)), (python, 1, Some(modules)));
    }

    #[test]
    fn our_lutris_counts_once_its_library_is_there() {
        let t = tempfile::tempdir().unwrap();
        let data = t.path();
        assert!(!lutris_waits(data) && own_lutris_in(data).is_none());
        // one of the versions that worked in the folder of the system's
        let py = tree_in(data, "lutris").join("lib/lutris/lutris");
        std::fs::create_dir_all(&py).unwrap();
        assert!(!lutris_waits(data) && own_lutris_in(data).is_none());
        std::fs::write(py.join("build_profile.py"), "").unwrap();
        assert!(lutris_waits(data) && own_lutris_in(data).is_none());
        let own = data.join(OWN_LUTRIS);
        std::fs::create_dir_all(&own).unwrap();
        assert!(lutris_waits(data) && own_lutris_in(data).is_none());
        std::fs::write(own.join("pga.db"), "").unwrap();
        assert!(!lutris_waits(data));
        assert_eq!(own_lutris_in(data), Some(own));
    }
}
