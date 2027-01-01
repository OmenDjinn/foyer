//! A package: `component.json` and `tree/`, zipped. Unpacked it is one version of a part and never changes again.
//! SPDX-License-Identifier: GPL-3.0-only

use crate::list::{Needs, plain};
use lco_update::index::{UNPACKED_MOST, is_sha256};
use lco_update::set::Refused;
use lco_update::{flush, sums};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub const FORMAT: u32 = 1;
pub const CARD: &str = "component.json";
pub use lco_base::parts::TREE;
const CARD_MOST: u64 = 4 << 20;
const FILES_MOST: usize = 20_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct File_ {
    pub sha256: String,
    pub size: u64,
    /// it is a program
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub run: bool,
}

/// What a package says about itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub format: u32,
    pub id: String,
    pub version: String,
    #[serde(default)]
    pub needs: Needs,
    pub files: BTreeMap<String, File_>,
}

/// A path inside of a version: no way out of its folder.
fn inside(rel: &str) -> bool {
    !rel.is_empty()
        && rel.len() <= 400
        && !rel.contains('\\')
        && !rel.chars().any(char::is_control)
        && !rel
            .split('/')
            .any(|c| c.is_empty() || c == "." || c == "..")
        && Path::new(rel)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

impl Card {
    pub fn parse(bytes: &[u8]) -> Result<Card, String> {
        let c: Card = serde_json::from_slice(bytes).map_err(|e| format!("{CARD}: {e}"))?;
        if c.format != FORMAT {
            return Err(format!("{CARD} has format {}", c.format));
        }
        if !plain(&c.id) || !plain(&c.version) {
            return Err(format!("{CARD} has no name or no version"));
        }
        if c.files.is_empty() || c.files.len() > FILES_MOST {
            return Err(format!("it has {} files", c.files.len()));
        }
        for (rel, f) in &c.files {
            if !inside(rel) {
                return Err(format!("it has a file with a bad path: {rel:?}"));
            }
            if !is_sha256(&f.sha256) {
                return Err(format!("{rel}: no SHA-256"));
            }
        }
        if c.size() > UNPACKED_MOST {
            return Err("it is too large".into());
        }
        Ok(c)
    }

    pub fn size(&self) -> u64 {
        self.files.values().fold(0, |n, f| n.saturating_add(f.size))
    }

    /// The card of an unpacked version, and its SHA-256.
    pub fn of(dir: &Path) -> Result<(Card, String), String> {
        let at = dir.join(CARD);
        let mut t = Vec::new();
        File::open(&at)
            .and_then(|f| f.take(CARD_MOST).read_to_end(&mut t))
            .map_err(|e| format!("{}: {e}", at.display()))?;
        Ok((Card::parse(&t)?, sums::of(&t)))
    }

    /// Is every file of the version in `dir` there, and what the card says? The first that is not, in words.
    pub fn check(&self, dir: &Path) -> Result<(), String> {
        for (rel, f) in &self.files {
            let at = dir.join(TREE).join(rel);
            match std::fs::symlink_metadata(&at) {
                Err(_) => return Err(format!("{rel} is missing")),
                Ok(m) if !m.is_file() || m.len() != f.size => {
                    return Err(format!("{rel} was changed"));
                }
                Ok(m) if f.run && m.permissions().mode() & 0o100 == 0 => {
                    return Err(format!("{rel} cannot be run"));
                }
                Ok(_) => {}
            }
            if !sums::of_file(&at, None).is_ok_and(|(sum, _)| sum == f.sha256) {
                return Err(format!("{rel} was changed"));
            }
        }
        Ok(())
    }
}

/// Unpack a package whose checksum was the right one into the empty folder `to`. Every file is held against the card; what is
/// not in the card, a link or another version is refused. `card`: the SHA-256 the list has of it.
pub fn unpack(
    package: &Path,
    to: &Path,
    (id, version): (&str, &str),
    card: Option<&str>,
    stop: &AtomicBool,
) -> Result<Card, Refused> {
    let disk = |e: std::io::Error| Refused::Disk(e.to_string());
    let f = File::open(package).map_err(disk)?;
    let mut z = zip::ZipArchive::new(BufReader::new(f)).map_err(|e| e.to_string())?;
    let mut text = Vec::new();
    z.by_name(CARD)
        .map_err(|e| format!("{CARD}: {e}"))?
        .take(CARD_MOST)
        .read_to_end(&mut text)
        .map_err(|e| format!("{CARD}: {e}"))?;
    if card.is_some_and(|c| c != sums::of(&text)) {
        return Err(format!("{CARD} is not the one of the list").into());
    }
    let c = Card::parse(&text)?;
    if c.id != id || c.version != version {
        return Err(format!("it holds {} {} instead of {id} {version}", c.id, c.version).into());
    }
    let of_tree = |n: &&str| n.split('/').next() == Some(TREE) && !n.ends_with('/');
    if z.file_names().filter(of_tree).count() != c.files.len() {
        return Err("it has files that are not in its card".into());
    }
    let tree = to.join(TREE);
    for (rel, e) in &c.files {
        let mut from = z
            .by_name(&format!("{TREE}/{rel}"))
            .map_err(|e| format!("{rel}: {e}"))?;
        if !from.is_file() {
            return Err(format!("{rel} is not a file").into());
        }
        let at = tree.join(rel);
        std::fs::create_dir_all(at.parent().unwrap_or(&tree)).map_err(disk)?;
        let mut out = File::options()
            .write(true)
            .create_new(true)
            .mode(if e.run { 0o755 } else { 0o644 })
            .open(&at)
            .map_err(disk)?;
        let (sum, size) =
            sums::copy(&mut from, &mut out, e.size, Some(stop)).map_err(|e| {
                match e.raw_os_error() {
                    Some(_) => disk(e),
                    None => Refused::Package(format!("{rel}: {e}")),
                }
            })?;
        if sum != e.sha256 || size != e.size {
            return Err(format!("{rel} is not what the card says").into());
        }
    }
    std::fs::write(to.join(CARD), &text).map_err(disk)?;
    flush::filesystem(to).map_err(disk)?;
    Ok(c)
}

/// Pack the folder `tree`. Gives the card's bytes. `out`: the zip.
pub fn pack(
    tree: &Path,
    out: &Path,
    id: &str,
    version: &str,
    needs: &Needs,
) -> Result<Vec<u8>, String> {
    let disk = |p: &Path| {
        let p = p.display().to_string();
        move |e: std::io::Error| format!("{p}: {e}")
    };
    let mut files = BTreeMap::new();
    let mut dirs = vec![PathBuf::new()];
    while let Some(dir) = dirs.pop() {
        let at = tree.join(&dir);
        for e in std::fs::read_dir(&at).map_err(disk(&at))? {
            let e = e.map_err(disk(&at))?;
            let rel = dir.join(e.file_name());
            let kind = e.file_type().map_err(disk(&rel))?;
            let name = rel
                .to_str()
                .ok_or_else(|| format!("{}: a name that is not text", rel.display()))?;
            if kind.is_dir() {
                dirs.push(rel);
            } else if !kind.is_file() {
                return Err(format!("{name} is not a plain file"));
            } else {
                let (sha256, size) = sums::of_file(&e.path(), None).map_err(disk(&rel))?;
                let mode = e.metadata().map_err(disk(&rel))?.permissions().mode();
                let run = mode & 0o100 != 0;
                files.insert(name.to_string(), File_ { sha256, size, run });
            }
        }
    }
    let c = Card {
        format: FORMAT,
        id: id.into(),
        version: version.into(),
        needs: needs.clone(),
        files,
    };
    let text = serde_json::to_vec_pretty(&c).map_err(|e| e.to_string())?;
    // what the reader would refuse is not packed
    let c = Card::parse(&text)?;
    let mut z = zip::ZipWriter::new(std::io::BufWriter::new(
        File::create(out).map_err(disk(out))?,
    ));
    let options = |mode| {
        zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .unix_permissions(mode)
    };
    let packed = |e: &dyn std::fmt::Display| format!("{}: {e}", out.display());
    z.start_file(CARD, options(0o644)).map_err(|e| packed(&e))?;
    z.write_all(&text).map_err(|e| packed(&e))?;
    for (rel, f) in &c.files {
        let mode = if f.run { 0o755 } else { 0o644 };
        z.start_file(format!("{TREE}/{rel}"), options(mode))
            .map_err(|e| packed(&e))?;
        let from = tree.join(rel);
        let mut at = File::open(&from).map_err(disk(&from))?;
        let (sum, _) = sums::copy(&mut at, &mut z, f.size, None).map_err(disk(&from))?;
        if sum != f.sha256 {
            return Err(format!("{rel} changed while it was packed"));
        }
    }
    z.finish().map_err(|e| packed(&e))?;
    Ok(text)
}
