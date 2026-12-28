//! The pictures and videos of the pages, kept on this computer. SPDX-License-Identifier: GPL-3.0-only
use super::net::Net;
use lco_ext::media;
use std::path::{Path, PathBuf};

/// all of them together
const ALL: u64 = 600 << 20;
const VIDEO: usize = 40 << 20;

fn name(url: &str) -> String {
    lco_ext::cache::hash(&[url]).chars().take(40).collect()
}

const ENDS: [&str; 7] = ["jpg", "png", "webp", "gif", "webm", "mp4", "ogg"];

/// It is not among the oldest.
pub fn used(p: &Path) {
    if let Ok(f) = std::fs::File::options().append(true).open(p) {
        let _ = f.set_modified(std::time::SystemTime::now());
    }
}

pub fn have(dir: &Path, url: &str) -> Option<PathBuf> {
    let n = name(url);
    ENDS.iter()
        .map(|e| dir.join(format!("{n}.{e}")))
        .find(|p| p.is_file())
}

/// The file of an address, fetched when it is not there yet and `net` is given.
pub fn get(dir: &Path, net: Option<&Net>, role: &str, url: &str) -> Result<PathBuf, String> {
    if let Some(p) = have(dir, url) {
        used(&p);
        return Ok(p);
    }
    let net = net.ok_or("not here")?;
    let max = media::max_bytes(role).min(VIDEO);
    let b = net.bytes(url, max).map_err(|e| format!("{e:?}"))?;
    let c = media::validate(role, &b)?;
    if !ENDS.contains(&c.1) {
        return Err(format!("a {} file", c.1));
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let to = dir.join(format!("{}.{}", name(url), c.1));
    let part = dir.join(format!("{}.part", name(url)));
    std::fs::write(&part, &b)
        .and_then(|()| std::fs::rename(&part, &to))
        .map_err(|e| e.to_string())?;
    Ok(to)
}

/// A file that was made of what is at an address, as that address' own.
pub fn take(dir: &Path, url: &str, from: &Path) -> Result<PathBuf, String> {
    let end = from.extension().and_then(|e| e.to_str()).unwrap_or("");
    let end = ENDS
        .iter()
        .find(|e| **e == end)
        .ok_or("not a kind that is kept")?;
    let to = dir.join(format!("{}.{end}", name(url)));
    std::fs::rename(from, &to).map_err(|e| e.to_string())?;
    Ok(to)
}

/// The oldest go when there is too much.
pub fn prune(dir: &Path) {
    prune_to(dir, ALL);
}

/// The oldest go when there is more than `most` bytes (a cache with its own cap).
pub fn prune_to(dir: &Path, most: u64) {
    let mut l: Vec<(std::time::SystemTime, u64, PathBuf)> = vec![];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        let Ok(m) = e.metadata() else { continue };
        if !m.is_file() {
            continue;
        }
        if p.extension().is_some_and(|x| x == "part") {
            let _ = std::fs::remove_file(&p);
            continue;
        }
        l.push((m.modified().unwrap_or(std::time::UNIX_EPOCH), m.len(), p));
    }
    l.sort();
    let mut sum: u64 = l.iter().map(|x| x.1).sum();
    for (_, n, p) in l {
        if sum <= most {
            break;
        }
        if std::fs::remove_file(p).is_ok() {
            sum -= n;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_go_first() {
        let d = std::env::temp_dir().join(format!("lco-nxe-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("a folder");
        for (i, n) in ["a", "b", "c"].iter().enumerate() {
            let p = d.join(n);
            std::fs::write(&p, [0; 100]).expect("a file");
            let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1000 + i as u64);
            let f = std::fs::File::options().append(true).open(&p).expect("it");
            f.set_modified(t).expect("a time");
        }
        std::fs::write(d.join("x.part"), [0; 9]).expect("a file");
        prune_to(&d, 200);
        let left = |n: &str| d.join(n).exists();
        assert_eq!(
            (left("a"), left("b"), left("c"), left("x.part")),
            (false, true, true, false)
        );
        let _ = std::fs::remove_dir_all(&d);
    }
}
