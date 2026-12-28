//! Single keys of a Wine prefix's registry file (`user.reg`), read and written.
//!
//! The file is never written anew through a reader of all of it: the one section of the key is cut out, only its lines of
//! values are changed, and it is put back, so that every other byte stays as Wine wrote it. A value is kept as the text Wine
//! wrote, so no kind of value has to be understood.
//!
//! Wine holds the registry in memory and writes it back when its server ends: a change made under a running server is lost.
//! So nothing is written while a `wineserver` has the prefix. SPDX-License-Identifier: GPL-3.0-only
use std::io::Write;
use std::path::{Path, PathBuf};

/// A value: its name as written (`"Name"` with its quotes, or `@`) and its lines (long data goes on in further lines).
pub type Value = (String, Vec<String>);
/// Keys (single backslashes) with their values, in the file's order.
pub type Keys = Vec<(String, Vec<Value>)>;

const FIRST: &str = "; lutris-console registry preset 1";

/// The bytes as text, one char a byte, so that what is not ASCII comes back as it was.
pub fn text_of(bytes: &[u8]) -> String {
    bytes.iter().map(|b| *b as char).collect()
}
pub fn bytes_of(text: &str) -> Vec<u8> {
    text.chars().map(|c| c as u32 as u8).collect()
}
fn lines_of(text: &str) -> Vec<String> {
    text.split('\n').map(String::from).collect()
}

/// The key a section's first line names: `[A\\B] 1700000000`.
fn key_of(line: &str) -> Option<String> {
    let rest = line.strip_prefix('[')?;
    let end = rest.rfind(']')?;
    let after = &rest[end + 1..];
    let stamped = after
        .strip_prefix(' ')
        .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()));
    (after.is_empty() || stamped).then(|| rest[..end].replace("\\\\", "\\"))
}
fn written(key: &str) -> String {
    key.replace('\\', "\\\\")
}

/// The sections: key, first line, the line after the last.
fn sections(lines: &[String]) -> Vec<(String, usize, usize)> {
    let mut out: Vec<(String, usize, usize)> = vec![];
    for (i, l) in lines.iter().enumerate() {
        if let Some(k) = key_of(l) {
            if let Some(last) = out.last_mut() {
                last.2 = i;
            }
            out.push((k, i, lines.len()));
        }
    }
    out
}

/// The name a line of a value begins with.
fn name_of(line: &str) -> Option<&str> {
    if line.starts_with("@=") {
        return Some("@");
    }
    if !line.starts_with('"') {
        return None;
    }
    let b = line.as_bytes();
    let mut i = 1;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'"' => return (b.get(i + 1) == Some(&b'=')).then(|| &line[..=i]),
            _ => i += 1,
        }
    }
    None
}

/// A section's lines after the first: the marks (`#time=`), the values, and what ends it (the empty lines).
fn split(body: &[String]) -> (Vec<String>, Vec<Value>, Vec<String>) {
    let (mut marks, mut values, mut tail) = (vec![], vec![], vec![]);
    let mut i = 0;
    while i < body.len() {
        let line = &body[i];
        if let Some(n) = name_of(line) {
            let mut raw = vec![line.clone()];
            while raw.last().is_some_and(|l| l.ends_with('\\')) && i + 1 < body.len() {
                i += 1;
                raw.push(body[i].clone());
            }
            values.push((n.to_string(), raw));
        } else if line.starts_with('#') {
            marks.push(line.clone());
        } else {
            tail.push(line.clone());
        }
        i += 1;
    }
    (marks, values, tail)
}

/// The key's values in the file's text, with those of the keys under it when `deep`.
pub fn get(text: &str, key: &str, deep: bool) -> Keys {
    let lines = lines_of(text);
    let want = key.to_lowercase();
    let under = format!("{want}\\");
    sections(&lines)
        .into_iter()
        .filter(|(k, _, _)| {
            let low = k.to_lowercase();
            low == want || deep && low.starts_with(&under)
        })
        .map(|(k, a, b)| (k, split(&lines[a + 1..b]).1))
        .collect()
}

/// Wine's two marks of time: seconds since 1970, and the same in 100 ns since 1601 as hex.
fn stamp(now: u64) -> (u64, String) {
    (now, format!("{:x}", (now + 11_644_473_600) * 10_000_000))
}

/// The old values with the new ones put in; the order stays, new names come last.
fn merged(old: Vec<Value>, new: &[Value], replace: bool) -> Vec<Value> {
    let fresh = |n: &str| new.iter().find(|v| v.0.eq_ignore_ascii_case(n));
    let mut seen: Vec<String> = vec![];
    let mut out = vec![];
    for (n, raw) in old {
        if let Some(v) = fresh(&n) {
            seen.push(n.to_lowercase());
            out.push((n, v.1.clone()));
        } else if !replace {
            out.push((n, raw));
        }
    }
    let rest = new.iter().filter(|v| !seen.contains(&v.0.to_lowercase()));
    out.extend(rest.cloned());
    out
}

/// The file's text with the keys written in. A key that is not there gets a section of its own at the end; Wine makes
/// the keys above it when it reads the file. `replace`: values the keys do not name are dropped, else they stay.
pub fn put(text: &str, keys: &Keys, replace: bool, now: u64) -> String {
    let (secs, hex) = stamp(now);
    let mut lines = lines_of(text);
    for (key, values) in keys {
        let found = sections(&lines)
            .into_iter()
            .find(|s| s.0.eq_ignore_ascii_case(key));
        if let Some((_, a, b)) = found {
            let (marks, old, tail) = split(&lines[a + 1..b]);
            let head = &lines[a];
            let inner = &head[1..head.rfind(']').unwrap_or(head.len())];
            let mut block = vec![format!("[{inner}] {secs}")];
            block.extend(marks.into_iter().map(|m| {
                if m.starts_with("#time=") {
                    format!("#time={hex}")
                } else {
                    m
                }
            }));
            for (_, raw) in merged(old, values, replace) {
                block.extend(raw);
            }
            block.extend(tail);
            lines.splice(a..b, block);
        } else {
            // one empty line before each section, and the file ends with one line end
            let mut end = lines.len();
            while end > 0 && lines[end - 1].is_empty() {
                end -= 1;
            }
            lines.truncate(end);
            lines.push(String::new());
            lines.push(format!("[{}] {secs}", written(key)));
            lines.push(format!("#time={hex}"));
            for (_, raw) in values {
                lines.extend(raw.iter().cloned());
            }
            lines.push(String::new());
        }
    }
    lines.join("\n")
}

/// Every value the keys name stands in the file's text as it stands in them.
pub fn holds(text: &str, keys: &Keys) -> bool {
    keys.iter().all(|(key, values)| {
        let there = get(text, key, false);
        let Some((_, now)) = there.first() else {
            return values.is_empty();
        };
        values.iter().all(|(n, raw)| {
            now.iter()
                .any(|(m, r)| m.eq_ignore_ascii_case(n) && r == raw)
        })
    })
}

/// Keys as a text to keep, and back.
pub fn dump(keys: &Keys) -> String {
    let mut out = vec![FIRST.to_string()];
    for (key, values) in keys {
        out.push(String::new());
        out.push(format!("[{}]", written(key)));
        for (_, raw) in values {
            out.extend(raw.iter().cloned());
        }
    }
    out.join("\n") + "\n"
}
pub fn load(text: &str) -> Keys {
    let lines = lines_of(text);
    sections(&lines)
        .into_iter()
        .map(|(k, a, b)| (k, split(&lines[a + 1..b]).1))
        .collect()
}

/// The `wineserver`s that have this prefix, by what `proc` (/proc) says of them.
pub fn busy_in(proc: &Path, prefix: &Path) -> Vec<u32> {
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let want = real(prefix);
    let mut hits = vec![];
    let Ok(all) = std::fs::read_dir(proc) else {
        return hits;
    };
    for e in all.flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else {
            continue;
        };
        // only the server counts: it alone holds the registry and writes it
        let comm = std::fs::read_to_string(e.path().join("comm")).unwrap_or_default();
        if !comm.starts_with("wineserver") {
            continue;
        }
        let Ok(env) = std::fs::read(e.path().join("environ")) else {
            continue;
        };
        let theirs = env
            .split(|b| *b == 0)
            .find_map(|item| item.strip_prefix(b"WINEPREFIX="));
        if let Some(p) = theirs {
            use std::os::unix::ffi::OsStrExt;
            if real(Path::new(std::ffi::OsStr::from_bytes(p))) == want {
                hits.push(pid);
            }
        }
    }
    hits.sort_unstable();
    hits
}
pub fn busy(prefix: &Path) -> Vec<u32> {
    busy_in(Path::new("/proc"), prefix)
}

/// `bytes` become the file in one step; what it was before the first such write stays beside it as `<name>.lco-bak`.
pub fn replace_file(file: &Path, bytes: &[u8], keep_first: bool) -> std::io::Result<()> {
    let file = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    let beside = |end: &str| {
        let mut n = file.file_name().unwrap_or_default().to_os_string();
        n.push(end);
        file.with_file_name(n)
    };
    let mode = std::fs::metadata(&file).map(|m| m.permissions()).ok();
    if keep_first && mode.is_some() && !beside(".lco-bak").exists() {
        std::fs::copy(&file, beside(".lco-bak"))?;
    }
    let tmp: PathBuf = beside(".lco-tmp");
    let done = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        if let Some(m) = mode {
            std::fs::set_permissions(&tmp, m)?;
        }
        std::fs::rename(&tmp, &file)
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

/// The keys go into the registry file, unless a Wine server has its prefix.
pub fn write(file: &Path, keys: &Keys, replace: bool, now: u64) -> Result<(), String> {
    let prefix = file.parent().unwrap_or(Path::new("/"));
    if !busy(prefix).is_empty() {
        return Err("Wine is still running for this game. Try again in a moment.".into());
    }
    let was =
        std::fs::read(file).map_err(|e| format!("{} could not be read: {e}", file.display()))?;
    let new = bytes_of(&put(&text_of(&was), keys, replace, now));
    if new == was {
        return Ok(());
    }
    replace_file(file, &new, true)
        .map_err(|e| format!("{} could not be written: {e}", file.display()))
}

#[cfg(test)]
#[path = "reg_tests.rs"]
mod tests;
