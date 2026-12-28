//! One whole version of the installed files: `release.json` and `tree/`. A package is one, packed; what is installed is
//! copied into one before it is replaced. A set is named after what is in it and never changes once it has its name.
//! SPDX-License-Identifier: GPL-3.0-only

use crate::index::{FORMAT, Index, Package, UNPACKED_MOST, as_text, clean_notes, is_sha256};
use crate::place::{PROGRAM, Places, allowed, runs};
use crate::{flush, sums, swap::Manifest};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{BufReader, Read};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

/// What a set and a package say about themselves.
pub const LIST: &str = "release.json";
/// The files, by their paths of a package.
pub const TREE: &str = "tree";
/// Every release brings these.
pub const PROGRAMS: [&str; 3] = [PROGRAM, "bin/lco-theme", "bin/lco-steam-env"];
/// Programs of others that a version brings. They need libraries of the PC (the recorder its FFmpeg), so one may not start
/// where Foyer itself does.
pub const HELPERS: [&str; 2] = [
    "lib/lutris-console/gsr/gpu-screen-recorder",
    "lib/lutris-console/aria2c/aria2c",
];
/// Asks a program whether it starts on this PC.
pub type Starts<'a> = &'a dyn Fn(&Path) -> Result<(), String>;
/// A set in the making.
const NEW: &str = ".new";
const LIST_MOST: u64 = 8 << 20;
const FILES_MOST: usize = 20_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct List {
    pub format: u32,
    #[serde(with = "as_text")]
    pub version: Version,
    /// when the release was made, or when a copy that was put in by hand was installed; unix seconds
    #[serde(default)]
    pub time: u64,
    #[serde(default)]
    pub notes: String,
    /// the schema of `state.db` this version writes
    #[serde(default)]
    pub db: i64,
    pub files: BTreeMap<String, Entry>,
    /// a copy of what was installed: not from a release
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_hand: bool,
    /// a copy of what was installed: the install manifest as it was
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest: Option<String>,
}

impl List {
    /// Read a list and check everything in it that can be checked without the files.
    pub fn parse(bytes: &[u8]) -> Result<List, String> {
        let mut l: List = serde_json::from_slice(bytes).map_err(|e| format!("{LIST}: {e}"))?;
        if l.format != FORMAT {
            return Err(format!("{LIST} has format {}", l.format));
        }
        if l.files.len() > FILES_MOST {
            return Err("it has too many files".into());
        }
        let mut all = 0u64;
        for (rel, e) in &l.files {
            if !allowed(rel) {
                return Err(format!("it has a file that is not Foyer's: {rel:?}"));
            }
            if !is_sha256(&e.sha256) {
                return Err(format!("{rel}: no SHA-256"));
            }
            all = all.saturating_add(e.size);
        }
        if all > UNPACKED_MOST {
            return Err("it is too large".into());
        }
        if !l.files.contains_key(PROGRAM) {
            return Err("it has no program".into());
        }
        l.notes = clean_notes(&l.notes);
        Ok(l)
    }

    /// The name of the set with these files.
    pub fn id(&self) -> String {
        let mut h = Sha256::new();
        for (rel, e) in &self.files {
            h.update(format!("{}  {rel}\n", e.sha256));
        }
        h.finalize()[..ID / 2]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    pub fn size(&self) -> u64 {
        self.files.values().map(|e| e.size).sum()
    }
}

/// So many digits of a SHA-256 name a set, and the folder of an AppImage.
pub(crate) const ID: usize = 16;

/// Is this such a name? Names come out of files and end up in paths.
pub(crate) fn is_id(id: &str) -> bool {
    id.len() == ID
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[derive(Debug, Clone)]
pub struct Set {
    pub id: String,
    dir: PathBuf,
    pub list: List,
}

impl Set {
    /// The set of this name, its list checked. The files are not read: [`Set::check`].
    pub fn open(sets: &Path, id: &str) -> Result<Set, String> {
        if !is_id(id) {
            return Err(format!("{id:?} is no set"));
        }
        let dir = sets.join(id);
        let mut text = Vec::new();
        File::open(dir.join(LIST))
            .and_then(|f| f.take(LIST_MOST).read_to_end(&mut text))
            .map_err(|e| format!("{}: {e}", dir.join(LIST).display()))?;
        let list = List::parse(&text)?;
        if list.id() != id {
            return Err(format!("{} was changed", dir.display()));
        }
        Ok(Set {
            id: id.into(),
            dir,
            list,
        })
    }

    pub fn file(&self, rel: &str) -> PathBuf {
        self.dir.join(TREE).join(rel)
    }

    pub fn program(&self) -> PathBuf {
        self.file(PROGRAM)
    }

    /// Is every file there, and what the list says?
    pub fn check(&self) -> Result<(), String> {
        for (rel, e) in &self.list.files {
            if !is(&self.file(rel), e) {
                return Err(format!("{rel} of {} is damaged", self.list.version));
            }
        }
        Ok(())
    }
}

/// Is there a plain file with this content?
pub fn is(p: &Path, e: &Entry) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && m.len() == e.size)
        && sums::of_file(p, None).is_ok_and(|(sum, _)| sum == e.sha256)
}

/// Copy a file with the time it was changed; whether it runs is said by its path.
pub fn copy(from: &Path, to: &Path, rel: &str) -> std::io::Result<()> {
    // shares the blocks where the filesystem can (btrfs, xfs)
    std::fs::copy(from, to)?;
    let mode = if runs(rel) { 0o755 } else { 0o644 };
    std::fs::set_permissions(to, std::fs::Permissions::from_mode(mode))?;
    let time = std::fs::metadata(from)?.modified()?;
    File::options().write(true).open(to)?.set_modified(time)
}

/// Remove a set, or one in the making.
fn remove(sets: &Path, name: &str) -> std::io::Result<()> {
    debug_assert!(name == NEW || is_id(name));
    match std::fs::remove_dir_all(sets.join(name)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Remove every set but these.
pub fn prune(sets: &Path, keep: &[&str]) {
    for e in std::fs::read_dir(sets).into_iter().flatten().flatten() {
        let Ok(name) = e.file_name().into_string() else {
            continue;
        };
        if (name == NEW || is_id(&name))
            && !keep.contains(&name.as_str())
            && let Err(e) = remove(sets, &name)
        {
            tracing::warn!("updates: {name} cannot be removed: {e}");
        }
    }
}

/// An empty folder for a set in the making.
fn begin(sets: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(sets)?;
    remove(sets, NEW)?;
    let dir = sets.join(NEW);
    std::fs::create_dir(&dir)?;
    Ok(dir)
}

/// The set in the making is whole: its list is written, everything flushed, and it gets its name.
fn complete(sets: &Path, list: List) -> std::io::Result<Set> {
    let id = list.id();
    let (new, dir) = (sets.join(NEW), sets.join(&id));
    let text = serde_json::to_vec_pretty(&list).map_err(std::io::Error::other)?;
    std::fs::write(new.join(LIST), text)?;
    flush::filesystem(sets)?;
    // the same files as a set that is there: the list may say more now (its notes)
    remove(sets, &id)?;
    std::fs::rename(&new, &dir)?;
    flush::folder(sets)?;
    Ok(Set { id, dir, list })
}

/// Why a package was not unpacked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// the package is not good
    Package(String),
    /// this PC: no room, a folder that cannot be written
    Disk(String),
}

impl From<String> for Refused {
    fn from(e: String) -> Refused {
        Refused::Package(e)
    }
}

impl From<&str> for Refused {
    fn from(e: &str) -> Refused {
        Refused::Package(e.into())
    }
}

/// Unpack a package whose checksum was the right one. Every file is held against the package's own list; what is not
/// in the list, a link or another version is refused. A helper that does not start here is left out: the installed one
/// stays then, as every program a version does not have.
pub fn unpack(
    package: &Path,
    sets: &Path,
    version: &Version,
    most: u64,
    stop: &AtomicBool,
    starts: Starts,
) -> Result<Set, Refused> {
    let made = unpack_new(package, sets, version, most, stop, starts);
    if made.is_err() {
        let _ = remove(sets, NEW);
    }
    made
}

fn unpack_new(
    package: &Path,
    sets: &Path,
    version: &Version,
    most: u64,
    stop: &AtomicBool,
    starts: Starts,
) -> Result<Set, Refused> {
    let disk = |e: std::io::Error| Refused::Disk(e.to_string());
    let f = File::open(package).map_err(disk)?;
    let mut z = zip::ZipArchive::new(BufReader::new(f)).map_err(|e| e.to_string())?;
    let mut text = Vec::new();
    z.by_name(LIST)
        .map_err(|e| format!("{LIST}: {e}"))?
        .take(LIST_MOST)
        .read_to_end(&mut text)
        .map_err(|e| format!("{LIST}: {e}"))?;
    let mut list = List::parse(&text)?;
    if list.version != *version {
        return Err(format!("it holds {} instead of {version}", list.version).into());
    }
    if let Some(p) = PROGRAMS.iter().find(|p| !list.files.contains_key(**p)) {
        return Err(format!("{p} is missing").into());
    }
    if list.manifest.is_some() || list.by_hand {
        return Err("it is a copy of an installed version".into());
    }
    if list.size() > most {
        return Err("it is larger than the index says".into());
    }
    // beside the tree there may be papers for whoever opens it by hand
    let of_tree = |n: &&str| n.split('/').next() == Some(TREE);
    if z.file_names().filter(of_tree).count() != list.files.len() {
        return Err("it has files that are not in its list".into());
    }
    let tree = begin(sets).map_err(disk)?.join(TREE);
    for (rel, e) in &list.files {
        let mut from = z
            .by_name(&format!("{TREE}/{rel}"))
            .map_err(|e| format!("{rel}: {e}"))?;
        if !from.is_file() {
            return Err(format!("{rel} is not a file").into());
        }
        let at = tree.join(rel);
        std::fs::create_dir_all(at.parent().unwrap_or(&tree)).map_err(disk)?;
        let mut to = File::options()
            .write(true)
            .create_new(true)
            .mode(if runs(rel) { 0o755 } else { 0o644 })
            .open(&at)
            .map_err(disk)?;
        let (sum, size) = sums::copy(&mut from, &mut to, e.size, Some(stop)).map_err(|e| {
            // the kernel's own errors are the disk's, all others come out of the package
            match e.raw_os_error() {
                Some(_) => disk(e),
                None => Refused::Package(format!("{rel}: {e}")),
            }
        })?;
        if sum != e.sha256 || size != e.size {
            return Err(format!("{rel} is not what the list says").into());
        }
    }
    for rel in HELPERS {
        if list.files.contains_key(rel)
            && let Err(e) = starts(&tree.join(rel))
        {
            tracing::warn!("updates: {version} goes without its {rel}: {e}");
            std::fs::remove_file(tree.join(rel)).map_err(disk)?;
            list.files.remove(rel);
        }
    }
    complete(sets, list).map_err(disk)
}

/// A set of the AppImage at `file`, which was fetched as `package` and checked: it is moved in there.
pub fn adopt(file: &Path, sets: &Path, index: &Index, package: &Package) -> Result<Set, Refused> {
    let list = List {
        format: FORMAT,
        version: index.version.clone(),
        time: index.time,
        notes: index.notes.clone(),
        db: index.db,
        files: BTreeMap::from([(
            PROGRAM.to_string(),
            Entry {
                sha256: package.sha256.clone(),
                size: package.size,
            },
        )]),
        by_hand: false,
        manifest: None,
    };
    let made = begin(sets).and_then(|new| {
        let at = new.join(TREE).join(PROGRAM);
        std::fs::create_dir_all(at.parent().unwrap_or(&new))?;
        std::fs::rename(file, &at)?;
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755))?;
        complete(sets, list)
    });
    made.map_err(|e| {
        let _ = remove(sets, NEW);
        Refused::Disk(e.to_string())
    })
}

/// What is known about the installed version, for the set it is copied into.
pub struct Installed<'a> {
    pub version: &'a Version,
    pub db: i64,
    /// from a release: its time and notes
    pub release: Option<(u64, &'a str)>,
}

/// Copy what is installed into a set: what the install manifest lists, and what lies where `new` puts something. Also
/// tells which of these files are the user's: changed since the install, or never installed and in the way of `new`.
pub fn keep(
    p: &Places,
    sets: &Path,
    new: &List,
    now: &Installed,
) -> Result<(Set, Vec<String>), String> {
    let manifest = Manifest::read(p);
    let rels: BTreeSet<String> = manifest
        .paths()
        .filter_map(|f| p.rel_of(f))
        .chain(new.files.keys().cloned())
        .collect();
    let disk = |e: std::io::Error| e.to_string();
    let tree = begin(sets).map_err(disk)?.join(TREE);
    let (mut files, mut changed) = (BTreeMap::new(), vec![]);
    for rel in rels {
        let at = p.target(&rel).ok_or("a path that is not Foyer's")?;
        if let Some(l) = p.link_on_the_way(&at) {
            return Err(format!("{} is a link", l.display()));
        }
        match std::fs::symlink_metadata(&at) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("{}: {e}", at.display())),
            Ok(m) if !m.is_file() => return Err(format!("{} is not a plain file", at.display())),
            Ok(_) => {}
        }
        let to = tree.join(&rel);
        std::fs::create_dir_all(to.parent().unwrap_or(&tree)).map_err(disk)?;
        copy(&at, &to, &rel).map_err(|e| format!("{}: {e}", at.display()))?;
        let (sha256, size) = sums::of_file(&to, None).map_err(disk)?;
        let known = manifest.sum(&at);
        // nobody edits an AppImage: another one there is another version, and its list knows no checksum
        if p.image.is_none()
            && known.or(new.files.get(&rel).map(|e| e.sha256.as_str())) != Some(&sha256)
        {
            changed.push(rel.clone());
        }
        files.insert(rel, Entry { sha256, size });
    }
    let time = std::fs::metadata(p.program())
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    let (time, notes) = now.release.unwrap_or((time, ""));
    let list = List {
        format: FORMAT,
        version: now.version.clone(),
        time,
        notes: notes.into(),
        db: now.db,
        files,
        by_hand: now.release.is_none(),
        manifest: Some(manifest.text),
    };
    // the same rules as for one that comes in: what goes back in has to pass them
    let text = serde_json::to_vec(&list).map_err(|e| e.to_string())?;
    let list = List::parse(&text)?;
    Ok((complete(sets, list).map_err(disk)?, changed))
}

#[cfg(test)]
#[path = "set_tests.rs"]
mod tests;
