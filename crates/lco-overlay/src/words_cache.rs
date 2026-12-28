//! The turned tab names, kept between shows. They are made from a snapshot of the whole window
//! (see `Style::prerender_words`), which is a full-frame render at the moment the game is halted;
//! the names, the fonts and the size do not change from one show to the next, so the pictures are
//! kept in the runtime folder (RAM) and read back.
//! SPDX-License-Identifier: GPL-3.0-only
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// One turned word: width, height and RGBA bytes (empty when the name has no picture).
pub type Raw = (u32, u32, Vec<u8>);

const MAGIC: &[u8; 4] = b"LCW1";

/// The newest change time and the count of the `.slint`, `.toml` and font files below `dir`
/// (three levels), so that an edited theme makes a new key.
fn theme_stamp(dir: &Path, depth: u32, acc: &mut (u128, u64)) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(m) = e.metadata() else { continue };
        if m.is_dir() {
            if depth > 0 {
                theme_stamp(&p, depth - 1, acc);
            }
        } else if matches!(
            p.extension().and_then(|x| x.to_str()),
            Some("slint" | "toml" | "ttf" | "otf")
        ) {
            let t = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos());
            acc.0 = acc.0.max(t);
            acc.1 += 1 + m.len();
        }
    }
}

/// The key of a set of words: what they are drawn from. `parts` are the names, the fonts and
/// the like; `px` the scale; `theme` the folder of the theme; the running program counts too.
pub fn key(px: f32, parts: &[String], theme: &Path, lib: &Path) -> u64 {
    let mut h = DefaultHasher::new();
    px.to_bits().hash(&mut h);
    parts.hash(&mut h);
    let mut acc = (0u128, 0u64);
    theme_stamp(theme, 3, &mut acc);
    theme_stamp(lib, 3, &mut acc);
    acc.hash(&mut h);
    // the file this process runs, which an install may have replaced under its path
    if let Ok(m) = std::fs::metadata("/proc/self/exe") {
        m.len().hash(&mut h);
        m.modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .hash(&mut h);
    }
    h.finish()
}

fn file(dir: &Path, key: u64) -> PathBuf {
    dir.join(format!("words-{key:016x}.bin"))
}

fn put(out: &mut Vec<u8>, n: u32) {
    out.extend_from_slice(&n.to_le_bytes());
}

fn encode(lists: &[&[Raw]]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    put(&mut out, lists.len() as u32);
    for l in lists {
        put(&mut out, l.len() as u32);
        for (w, h, px) in *l {
            put(&mut out, *w);
            put(&mut out, *h);
            out.extend_from_slice(px);
        }
    }
    out
}

fn decode(data: &[u8]) -> Option<Vec<Vec<Raw>>> {
    let mut at = 0usize;
    let mut take = |n: usize| -> Option<&[u8]> {
        let s = data.get(at..at.checked_add(n)?)?;
        at += n;
        Some(s)
    };
    let num = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    if take(4)? != MAGIC {
        return None;
    }
    let lists = num(take(4)?);
    let mut all = Vec::new();
    for _ in 0..lists {
        let n = num(take(4)?);
        let mut one = Vec::new();
        for _ in 0..n {
            let w = num(take(4)?);
            let h = num(take(4)?);
            let len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
            one.push((w, h, take(len)?.to_vec()));
        }
        all.push(one);
    }
    (at == data.len()).then_some(all)
}

/// The words kept for `key` (None when there are none or the file is damaged).
pub fn load(dir: &Path, key: u64) -> Option<Vec<Vec<Raw>>> {
    decode(&std::fs::read(file(dir, key)).ok()?)
}

/// Keep the words for `key` (private file); older ones are removed. Errors are ignored: the
/// cache only saves time.
pub fn store(dir: &Path, key: u64, lists: &[&[Raw]]) {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let keep = file(dir, key);
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let n = e.file_name();
            let n = n.to_string_lossy();
            if n.starts_with("words-") && e.path() != keep {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let tmp = keep.with_extension(format!("{}.tmp", std::process::id()));
    let ok = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)
        .and_then(|mut f| f.write_all(&encode(lists)))
        .is_ok()
        && std::fs::rename(&tmp, &keep).is_ok();
    if !ok {
        let _ = std::fs::remove_file(&tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_come_back_as_they_went() {
        let d = tempfile::tempdir().unwrap();
        let a: Vec<Raw> = vec![(2, 1, vec![1, 2, 3, 4, 5, 6, 7, 8]), (0, 0, vec![])];
        let b: Vec<Raw> = vec![(1, 1, vec![9, 9, 9, 9])];
        assert!(load(d.path(), 7).is_none());
        store(d.path(), 7, &[&a, &b]);
        assert_eq!(load(d.path(), 7).unwrap(), vec![a.clone(), b.clone()]);
        // a new key removes the old file
        store(d.path(), 8, &[&a, &b]);
        assert!(load(d.path(), 7).is_none());
        assert!(load(d.path(), 8).is_some());
        // damage is a miss, not a crash
        let f = file(d.path(), 8);
        let mut bytes = std::fs::read(&f).unwrap();
        bytes.truncate(bytes.len() - 3);
        std::fs::write(&f, bytes).unwrap();
        assert!(load(d.path(), 8).is_none());
        std::fs::write(&f, b"junk").unwrap();
        assert!(load(d.path(), 8).is_none());
    }

    #[test]
    fn the_key_follows_what_the_words_are_made_from() {
        let d = tempfile::tempdir().unwrap();
        let p = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let k = |px: f32, n: &[&str]| key(px, &p(n), d.path(), d.path());
        assert_eq!(k(1.0, &["a"]), k(1.0, &["a"]));
        assert_ne!(k(1.0, &["a"]), k(2.0, &["a"]));
        assert_ne!(k(1.0, &["a"]), k(1.0, &["b"]));
        let before = k(1.0, &["a"]);
        std::fs::write(d.path().join("x.slint"), "a").unwrap();
        assert_ne!(before, k(1.0, &["a"]));
    }
}
