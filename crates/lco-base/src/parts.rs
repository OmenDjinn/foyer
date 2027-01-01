//! Where the parts of Foyer lie that are updated on their own (docs/components.md). Only the look at what is chosen: every
//! program of Foyer does that, and it reads no list and no state. `lco-parts` chooses. SPDX-License-Identifier: GPL-3.0-only

use std::path::{Path, PathBuf};

/// The link in the folder of a part that names the version in use.
pub const CURRENT: &str = "current";
/// The files of a version.
pub const TREE: &str = "tree";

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
pub fn file(id: &str, rel: &str) -> Option<PathBuf> {
    let p = root()?.join(id).join(CURRENT).join(TREE).join(rel);
    p.exists().then_some(p)
}

/// The folder `rel` of a part, at its real place and not through the link: a program that reads from it all the time goes on with the
/// files it began with, whatever is installed meanwhile.
pub fn folder(id: &str, rel: &str) -> Option<PathBuf> {
    file(id, rel)?.canonicalize().ok().filter(|p| p.is_dir())
}

/// The folder with the modules of our Lutris, when that part is in use: for Python programs that import it (`PYTHONPATH`).
pub fn lutris_modules() -> Option<PathBuf> {
    file("lutris", "lib/lutris")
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
