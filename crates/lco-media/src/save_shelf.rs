//! What lies in a folder of Ludusavi's backups, read from the list (`mapping.yaml`) it keeps with each game's. Nothing is
//! written here, and Ludusavi is not asked. SPDX-License-Identifier: GPL-3.0-only
use crate::saves::seconds;
use serde_yaml::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// A picture smaller than this is an icon, not a view of the game.
const PICTURE: std::ops::Range<u64> = 8 << 10..24 << 20;
/// so many files of a backup are looked through for a picture
const LOOK: usize = 20_000;

/// A game that has backups.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Kept {
    /// what Ludusavi calls it
    pub title: String,
    pub dir: PathBuf,
    /// the newest first
    pub copies: Vec<Copy>,
}

/// One backup of it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Copy {
    pub id: String,
    /// a small one: the whole one it was made on top of, without which it is worth nothing; "": it is a whole one
    pub on: String,
    /// seconds since 1970
    pub at: i64,
    pub os: String,
    pub locked: bool,
    pub comment: String,
    /// what it brings back: so many files, this big
    pub files: usize,
    pub bytes: u64,
    /// what it takes on the drive (a small one, or one in a zip file, takes less)
    pub disk: u64,
    /// against the one made before it; none: it is the first
    pub diff: Option<Diff>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Diff {
    pub new: usize,
    pub changed: usize,
    pub gone: usize,
}

impl Kept {
    /// What all of its backups take.
    pub fn disk(&self) -> u64 {
        self.copies.iter().map(|c| c.disk).sum()
    }
}

/// The files of a backup by their path: what is in each, and its size. The registry counts as one file without a size.
type Files = BTreeMap<String, (String, u64)>;
const REGISTRY: &str = "\0registry";

fn word(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").into()
}

/// The files of an entry laid over those of the whole backup it goes with (a file without anything is gone), and the size
/// of those it holds itself.
fn laid(v: &Value, over: Option<&Files>) -> (Files, u64) {
    let mut l = over.cloned().unwrap_or_default();
    let mut own = 0;
    for (k, x) in v
        .get("files")
        .and_then(Value::as_mapping)
        .into_iter()
        .flatten()
    {
        let Some(k) = k.as_str() else { continue };
        if x.is_null() {
            l.remove(k);
            continue;
        }
        let size = x.get("size").and_then(Value::as_u64).unwrap_or(0);
        own += size;
        l.insert(k.into(), (word(x, "hash"), size));
    }
    match v
        .get("registry")
        .and_then(|r| r.get("hash"))
        .and_then(Value::as_str)
    {
        Some(h) => {
            l.insert(REGISTRY.into(), (h.into(), 0));
        }
        None if over.is_none() || v.get("registry").is_some() => {
            l.remove(REGISTRY);
        }
        None => {}
    }
    (l, own)
}

fn between(old: &Files, new: &Files) -> Diff {
    let mut d = Diff::default();
    for (k, x) in new {
        match old.get(k) {
            None => d.new += 1,
            Some(o) if o.0 != x.0 => d.changed += 1,
            _ => {}
        }
    }
    d.gone = old.keys().filter(|k| !new.contains_key(*k)).count();
    d
}

/// One game's list; none when it cannot be read, or holds no backup.
fn read(dir: &Path) -> Option<Kept> {
    let t = std::fs::read_to_string(dir.join("mapping.yaml")).ok()?;
    let v: Value = serde_yaml::from_str(&t).ok()?;
    let title = v.get("name")?.as_str()?.to_string();
    let mut l: Vec<(Copy, Files)> = vec![];
    let mut add = |x: &Value, over: Option<&Files>, on: &str| -> Option<Files> {
        let (files, own) = laid(x, over);
        let id = word(x, "name");
        let at = seconds(x.get("when")?.as_str()?)?;
        let zip = id.ends_with(".zip");
        let packed = zip.then(|| std::fs::metadata(dir.join(&id)).map_or(0, |m| m.len()));
        let c = Copy {
            at,
            os: word(x, "os"),
            locked: x.get("locked").and_then(Value::as_bool).unwrap_or(false),
            comment: word(x, "comment"),
            files: files.keys().filter(|k| *k != REGISTRY).count(),
            bytes: files.values().map(|f| f.1).sum(),
            disk: packed.unwrap_or(own),
            diff: None,
            on: on.into(),
            id,
        };
        l.push((c, files.clone()));
        Some(files)
    };
    for b in v.get("backups")?.as_sequence()? {
        let whole = add(b, None, "");
        for c in b
            .get("children")
            .and_then(Value::as_sequence)
            .into_iter()
            .flatten()
        {
            add(c, whole.as_ref(), &word(b, "name"));
        }
    }
    l.sort_by_key(|x| x.0.at);
    for i in 1..l.len() {
        let d = between(&l[i - 1].1, &l[i].1);
        l[i].0.diff = Some(d);
    }
    let copies: Vec<Copy> = l.into_iter().rev().map(|x| x.0).collect();
    (!copies.is_empty()).then(|| Kept {
        title,
        dir: dir.into(),
        copies,
    })
}

/// Every game that has backups in this folder, by its title. A folder that is not there holds none.
pub fn shelf(dir: &Path) -> Vec<Kept> {
    let l = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut l: Vec<Kept> = l.filter_map(|e| read(&e.path())).collect();
    l.sort_by_key(|k| k.title.to_lowercase());
    l
}

/// Some games put a picture beside each save. The one that was made last in this backup, and when that was; none in a zip
/// file, and none when the game makes no pictures.
pub fn picture(k: &Kept, id: &str) -> Option<(PathBuf, i64)> {
    if id.is_empty() || id.contains(['/', '\\']) || id == ".." {
        return None;
    }
    let mut found: Option<(SystemTime, PathBuf)> = None;
    let mut todo = vec![k.dir.join(id)];
    let mut left = LOOK;
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            left = left.checked_sub(1)?;
            let Ok(kind) = e.file_type() else { continue };
            let p = e.path();
            if kind.is_dir() {
                todo.push(p);
                continue;
            }
            let end = p.extension().and_then(|x| x.to_str()).unwrap_or("");
            if !kind.is_file()
                || !["png", "jpg", "jpeg"]
                    .iter()
                    .any(|x| end.eq_ignore_ascii_case(x))
            {
                continue;
            }
            let Ok(m) = e.metadata() else { continue };
            let Ok(at) = m.modified() else { continue };
            // (two of one moment: the later name, so that it is always the same one)
            let last = found.as_ref().is_none_or(|f| (f.0, &f.1) < (at, &p));
            if PICTURE.contains(&m.len()) && last {
                found = Some((at, p));
            }
        }
    }
    let (at, p) = found?;
    let at = at.duration_since(SystemTime::UNIX_EPOCH).ok()?;
    Some((p, at.as_secs() as i64))
}

/// The drive a folder lies on, as the system names it ("nvme0n1"): two partitions of one drive are one drive, and so are two
/// parts of one file system. None where it is no drive of this computer (a network folder, a memory disk).
pub fn drive_of(dir: &Path) -> Option<String> {
    let dir = dir.ancestors().find_map(|d| d.canonicalize().ok())?;
    let mounts = std::fs::read_to_string("/proc/self/mountinfo").ok()?;
    drive_in(&mounts, Path::new("/sys/class/block"), &dir)
}

fn drive_in(mounts: &str, blocks: &Path, dir: &Path) -> Option<String> {
    let plain = |t: &str| {
        t.replace("\\040", " ")
            .replace("\\011", "\t")
            .replace("\\134", "\\")
    };
    // the innermost of the mounts around it, and of two at one place the later one
    let l = mounts.lines().filter_map(|l| {
        let at = PathBuf::from(plain(l.split(' ').nth(4)?));
        let from = l.split_once(" - ")?.1.split(' ').nth(1)?;
        dir.starts_with(&at)
            .then(|| (at.components().count(), plain(from)))
    });
    let (_, from) = l.fold(None, |best: Option<(usize, String)>, x| match best {
        Some(b) if b.0 > x.0 => Some(b),
        _ => Some(x),
    })?;
    let dev = PathBuf::from(from.strip_prefix("/dev/").map(|_| from.as_str())?);
    let name = dev.canonicalize().unwrap_or(dev);
    let mut name = name.file_name()?.to_str()?.to_string();
    // an encrypted or joined one: what is under it
    for _ in 0..4 {
        let under = std::fs::read_dir(blocks.join(&name).join("slaves")).ok();
        let mut l: Vec<_> = under.into_iter().flatten().flatten().collect();
        l.sort_by_key(|e| e.file_name());
        match l.first() {
            Some(e) => name = e.file_name().to_str()?.to_string(),
            None => break,
        }
    }
    let real = blocks.join(&name).canonicalize().ok()?;
    if !real.join("partition").is_file() {
        return Some(name);
    }
    Some(real.parent()?.file_name()?.to_str()?.to_string())
}

#[cfg(test)]
#[path = "save_shelf_tests.rs"]
mod tests;
