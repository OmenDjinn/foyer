//! Making a release: the package and its index, out of a tree `scripts/install.sh` made. Beside the reader, so that the
//! two are tested together. SPDX-License-Identifier: GPL-3.0-only

use crate::fetch::{INDEX, Net, Source, Trouble};
use crate::index::{FORMAT, HOME, IMAGE, INDEX_MOST, Index, Package};
use crate::place::{Image, Places, allowed, runs};
use crate::set::{Entry, HELPERS, LIST, List, PROGRAMS, Set, TREE};
use crate::{job, sums};
use semver::Version;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

/// What a release says about itself.
pub struct About<'a> {
    pub version: &'a Version,
    /// unix seconds
    pub time: u64,
    pub notes: &'a str,
    /// the schema of `state.db`
    pub db: i64,
    /// the address of the folder the package will lie in; "" for one beside the index
    pub url: &'a str,
    /// the AppImage of this version, which lies there too
    pub image: Option<&'a Path>,
    /// files and folders for whoever opens the package by hand, such as the licence; an update leaves them out
    pub papers: &'a [PathBuf],
}

/// Pack `tree` (which mirrors `~/.local`) into `out`: the package and `latest.json`. Gives their paths.
pub fn pack(tree: &Path, out: &Path, a: &About) -> Result<(PathBuf, PathBuf), String> {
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
            } else if !kind.is_file() || !allowed(name) {
                return Err(format!("{name} cannot be in a package"));
            } else {
                let (sha256, size) = sums::of_file(&e.path(), None).map_err(disk(&rel))?;
                files.insert(name.to_string(), Entry { sha256, size });
            }
        }
    }
    if let Some(p) = PROGRAMS.iter().find(|p| !files.contains_key(**p)) {
        return Err(format!("{p} is missing"));
    }
    let list = List {
        format: FORMAT,
        version: a.version.clone(),
        time: a.time,
        notes: a.notes.into(),
        db: a.db,
        files,
        by_hand: false,
        manifest: None,
    };
    let text = serde_json::to_vec_pretty(&list).map_err(|e| e.to_string())?;
    // what the reader would refuse is not packed
    let list = List::parse(&text)?;

    std::fs::create_dir_all(out).map_err(disk(out))?;
    let name = format!("Foyer-{}-x86_64.zip", a.version);
    let at = out.join(&name);
    let mut z = zip::ZipWriter::new(std::io::BufWriter::new(
        std::fs::File::create(&at).map_err(disk(&at))?,
    ));
    let options = |mode| {
        zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .unix_permissions(mode)
    };
    let packed = |e: &dyn std::fmt::Display| format!("{}: {e}", at.display());
    z.start_file(LIST, options(0o644)).map_err(|e| packed(&e))?;
    z.write_all(&text).map_err(|e| packed(&e))?;
    for (rel, e) in &list.files {
        z.start_file(
            format!("{TREE}/{rel}"),
            options(if runs(rel) { 0o755 } else { 0o644 }),
        )
        .map_err(|e| packed(&e))?;
        let from = tree.join(rel);
        let (sum, _) = sums::copy(
            &mut std::fs::File::open(&from).map_err(disk(&from))?,
            &mut z,
            e.size,
            None,
        )
        .map_err(disk(&from))?;
        if sum != e.sha256 {
            return Err(format!("{rel} changed while it was packed"));
        }
    }
    for p in a.papers {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or(LIST);
        if name == LIST || name == TREE {
            return Err(format!("{}: not beside the files", p.display()));
        }
        // a folder goes in with all that is in it, in the same order every time
        let mut todo = vec![(name.to_string(), p.clone())];
        while let Some((name, from)) = todo.pop() {
            if from.is_dir() {
                let mut inside = vec![];
                for e in std::fs::read_dir(&from).map_err(disk(&from))? {
                    let e = e.map_err(disk(&from))?;
                    let below = e
                        .file_name()
                        .into_string()
                        .map_err(|_| format!("{}: a name that is not text", e.path().display()))?;
                    inside.push((format!("{name}/{below}"), e.path()));
                }
                inside.sort_by(|a, b| b.0.cmp(&a.0));
                todo.extend(inside);
                continue;
            }
            z.start_file(name, options(0o644)).map_err(|e| packed(&e))?;
            z.write_all(&std::fs::read(&from).map_err(disk(&from))?)
                .map_err(|e| packed(&e))?;
        }
    }
    z.finish()
        .map_err(|e| packed(&e))?
        .flush()
        .map_err(|e| packed(&e))?;

    // the AppImage is taken as it is, there is nothing to unpack
    let files = [
        (HOME, Some(at.as_path()), Some(list.size())),
        (IMAGE, a.image, None),
    ];
    let files = files
        .into_iter()
        .filter_map(|(kind, file, unpacked)| Some((kind, file?, unpacked)))
        .map(|(kind, file, unpacked)| {
            let name = (file.file_name().and_then(|n| n.to_str()))
                .ok_or_else(|| format!("{}: a name that is not text", file.display()))?;
            let (sha256, size) = sums::of_file(file, None).map_err(disk(file))?;
            let p = Package {
                url: match a.url.trim_end_matches('/') {
                    "" => name.to_string(),
                    u => format!("{u}/{name}"),
                },
                size,
                unpacked: unpacked.unwrap_or(size),
                sha256,
            };
            Ok((kind.to_string(), p))
        })
        .collect::<Result<_, String>>()?;
    let index = Index {
        format: FORMAT,
        version: a.version.clone(),
        time: a.time,
        notes: list.notes.clone(),
        db: a.db,
        files,
    };
    let text = serde_json::to_vec_pretty(&index).map_err(|e| e.to_string())?;
    if text.len() as u64 > INDEX_MOST {
        return Err("the index is too large: shorten the notes".into());
    }
    if Index::parse(&text).as_ref() != Ok(&index) {
        return Err("the index does not come back as it was written".into());
    }
    let index = out.join(INDEX);
    std::fs::write(&index, text).map_err(disk(&index))?;
    Ok((at, index))
}

/// Take the release in `dir` the way a PC does that updates to it: read the index, check and unpack the package, ask the
/// programs; the same with the AppImage when there is one. The packages are those in the folder, wherever the index says
/// they will lie. Gives the index and the number of files of the package. A PC does without a helper that does not start on
/// it; a release that is made has them all, and they start.
pub fn check(dir: &Path) -> Result<(Index, usize), String> {
    let said = |e: Trouble| format!("{e:?}");
    let (net, from) = (Net::default(), Source::Folder(dir.to_path_buf()));
    let index = net.index(&from).map_err(said)?;
    let mut beside = index.clone();
    beside.files.get(HOME).ok_or("it has no package")?;
    for p in beside.files.values_mut() {
        if let Some((_, name)) = p.url.rsplit_once('/') {
            p.url = name.to_string();
        }
    }
    // the program that is tried in there only takes whole paths
    let dir = std::path::absolute(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let tried = dir.join(format!(".check-{}", std::process::id()));
    std::fs::create_dir(&tried).map_err(|e| format!("{}: {e}", tried.display()))?;
    let home = Places::new(&tried.join("home"), &tried.join("data"));
    let get = |places: &Places| {
        let stop = AtomicBool::new(false);
        let set = job::get(&net, &from, &beside, places, &stop, &mut |_| ())
            .map_err(said)
            .and_then(|n| Set::open(&places.sets(), &n.id))?;
        set.check().map(|()| set)
    };
    let files = get(&home).and_then(|s| {
        if let Some(h) = HELPERS.iter().find(|h| !s.list.files.contains_key(**h)) {
            return Err(format!("{h} is missing, or does not start here"));
        }
        if index.package(true).is_some() {
            // unpacked: a PC that makes releases need not have FUSE
            let image = Some(Image {
                file: tried.join("Foyer.AppImage"),
                unpacked: true,
            });
            get(&Places { image, ..home }).map_err(|e| format!("the AppImage: {e}"))?;
        }
        Ok(s.list.files.len())
    });
    let _ = std::fs::remove_dir_all(&tried);
    Ok((index, files?))
}

#[cfg(test)]
#[path = "release_tests.rs"]
mod tests;
