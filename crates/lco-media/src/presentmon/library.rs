//! The capture folder: listing the recordings (as the desktop app's `capturelibrary.cpp` does), the
//! small index of what we know about our own sessions, and moving a capture to the trash.
//! SPDX-License-Identifier: GPL-3.0-only

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

/// One `*.csv` in the capture folder.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionFile {
    pub path: PathBuf,
    pub file_name: String,
    /// The game's process name when the file is called `pmcap-<process>-yyMMdd-HHmmss.csv`, else "".
    pub process: String,
    /// When it was recorded: the time in the name, else the file's modification time (unix seconds).
    pub stamp: i64,
    pub size: u64,
}

/// (process, date and time as local calendar fields) of `pmcap-<process>-yyMMdd-HHmmss.csv`.
fn parse_pmcap(name: &str) -> Option<(String, [i32; 6])> {
    let rest = name.strip_prefix("pmcap-")?.strip_suffix(".csv")?;
    // the regex `^pmcap-(.+)-(\d{6}-\d{6})\.csv$` is greedy on the process, so the stamp is the tail
    if rest.len() < 14 {
        return None;
    }
    if !rest.is_char_boundary(rest.len() - 13) {
        return None;
    }
    let (proc_part, stamp) = rest.split_at(rest.len() - 13);
    let proc_name = proc_part.strip_suffix('-')?;
    if proc_name.is_empty() {
        return None;
    }
    let b = stamp.as_bytes();
    if b[6] != b'-'
        || !b
            .iter()
            .enumerate()
            .all(|(i, c)| i == 6 || c.is_ascii_digit())
    {
        return None;
    }
    let n = |s: usize| -> i32 { stamp[s..s + 2].parse().unwrap_or(-1) };
    Some((
        proc_name.to_string(),
        [2000 + n(0), n(2), n(4), n(7), n(9), n(11)],
    ))
}

fn days_in_month(y: i32, m: i32) -> i32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
    }
}

/// Local calendar fields to unix time; None for an impossible date.
fn local_to_unix(f: [i32; 6]) -> Option<i64> {
    let [y, mo, d, h, mi, s] = f;
    if !(1..=12).contains(&mo)
        || d < 1
        || d > days_in_month(y, mo)
        || !(0..24).contains(&h)
        || !(0..60).contains(&mi)
        || !(0..60).contains(&s)
    {
        return None;
    }
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    tm.tm_year = y - 1900;
    tm.tm_mon = mo - 1;
    tm.tm_mday = d;
    tm.tm_hour = h;
    tm.tm_min = mi;
    tm.tm_sec = s;
    tm.tm_isdst = -1;
    let t = unsafe { libc::mktime(&mut tm) };
    if t == -1 { None } else { Some(i64::from(t)) }
}

/// The `*.csv` files of `dir`, newest first (ties: the later file name first). A missing folder is empty.
pub fn list_sessions(dir: &Path) -> Vec<SessionFile> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        let file_name = e.file_name().to_string_lossy().into_owned();
        if !file_name.ends_with(".csv") {
            continue;
        }
        let path = e.path();
        // metadata() follows symlinks: only files count (like QDir::Files)
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let mtime = meta
            .modified()
            .ok()
            .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs() as i64);
        let (process, stamp) =
            match parse_pmcap(&file_name).and_then(|(p, f)| local_to_unix(f).map(|t| (p, t))) {
                Some(x) => x,
                None => (String::new(), mtime),
            };
        out.push(SessionFile {
            path,
            file_name,
            process,
            stamp,
            size: meta.len(),
        });
    }
    out.sort_by(|a, b| {
        b.stamp
            .cmp(&a.stamp)
            .then_with(|| b.file_name.cmp(&a.file_name))
    });
    out
}

/// `pmcap-<game>-yyMMdd-HHmmss.csv` (local time) for a game's capture: the name keeps letters, digits and
/// most punctuation; '/' and control characters become '_', it is trimmed and cut at 80 characters.
pub fn session_file_name(game_name: &str, at_unix: i64) -> String {
    let cleaned: String = game_name
        .chars()
        .map(|c| if c == '/' || c.is_control() { '_' } else { c })
        .collect();
    let trimmed = cleaned.trim();
    let name: String = trimmed.chars().take(80).collect();
    let name = name.trim().to_string();
    let name = if name.is_empty() {
        "game".to_string()
    } else {
        name
    };
    let tm = super::texts::local_tm(at_unix);
    format!(
        "pmcap-{}-{:02}{:02}{:02}-{:02}{:02}{:02}.csv",
        name,
        (tm.tm_year + 1900) % 100,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec
    )
}

// ---------------------------------------------------------------- the index

/// What we know about a session we recorded ourselves.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct IndexEntry {
    /// The library key of the game.
    #[serde(default)]
    pub key: String,
    /// The game's name as shown.
    #[serde(default)]
    pub name: String,
    /// The frame limit in force, as text ("60", "" for none).
    #[serde(default)]
    pub limit: String,
    /// Unix seconds.
    #[serde(default)]
    pub started: i64,
    #[serde(default)]
    pub ended: i64,
    /// The pids of the game's processes seen while it ran (empty: unknown). A recording holds every
    /// layered process of the machine; only these rows are the game's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pids: Vec<u32>,
}

#[derive(Serialize, Deserialize)]
struct IndexFile {
    #[serde(default)]
    v: u32,
    #[serde(default)]
    sessions: BTreeMap<String, IndexEntry>,
}

/// `~/.local/share/lutris-console/presentmon/sessions.json`: capture file name -> entry.
#[derive(Debug, Clone, Default)]
pub struct Index {
    path: PathBuf,
    sessions: BTreeMap<String, IndexEntry>,
}

impl Index {
    pub fn default_path() -> PathBuf {
        super::data_home().join("lutris-console/presentmon/sessions.json")
    }

    pub fn load() -> Index {
        Index::load_from(&Index::default_path())
    }

    /// A missing or damaged file is an empty index (it is rewritten on the next save).
    pub fn load_from(path: &Path) -> Index {
        let sessions = std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice::<IndexFile>(&b).ok())
            .map(|f| f.sessions)
            .unwrap_or_default();
        Index {
            path: path.to_path_buf(),
            sessions,
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_vec_pretty(&IndexFile {
            v: 1,
            sessions: self.sessions.clone(),
        })
        .map_err(std::io::Error::other)?;
        let tmp = self
            .path
            .with_extension(format!("json.{}.tmp", std::process::id()));
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, &self.path).inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })
    }

    pub fn get(&self, file_name: &str) -> Option<&IndexEntry> {
        self.sessions.get(file_name)
    }

    pub fn put(&mut self, file_name: &str, entry: IndexEntry) {
        self.sessions.insert(file_name.to_string(), entry);
    }

    pub fn remove(&mut self, file_name: &str) -> Option<IndexEntry> {
        self.sessions.remove(file_name)
    }

    /// Drops the entries whose capture file is not in `dir` (presentmon makes the file at the first
    /// frame, so a game that closed before presenting leaves none), except the ones `keep` names (a
    /// recorder still runs for them). Returns how many went.
    pub fn prune_missing(&mut self, dir: &Path, keep: impl Fn(&str) -> bool) -> usize {
        let before = self.sessions.len();
        self.sessions
            .retain(|name, _| keep(name) || dir.join(name).is_file());
        before - self.sessions.len()
    }
}

/// Does the capture file exist and hold at least one data row under its header?
pub fn capture_has_rows(path: &Path) -> bool {
    use std::io::BufRead;
    let Ok(f) = std::fs::File::open(path) else {
        return false;
    };
    std::io::BufReader::new(f)
        .split(b'\n')
        .map_while(Result::ok)
        .filter(|l| !l.iter().all(u8::is_ascii_whitespace))
        .nth(1)
        .is_some()
}

// ---------------------------------------------------------------- the trash

/// Moves a capture (a regular `.csv` file) into the freedesktop trash of the user
/// (`$XDG_DATA_HOME/Trash`), so it can be restored from the file manager; nothing is ever unlinked.
pub fn trash(path: &Path) -> std::io::Result<()> {
    trash_in(&super::data_home().join("Trash"), path)
}

/// The `.csv` rule (only a capture, only a regular file) and then `lco_core::trash::trash_in` does the move.
pub fn trash_in(trash_dir: &Path, path: &Path) -> std::io::Result<()> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let meta = std::fs::symlink_metadata(path)?;
    if !meta.is_file() || !name.to_lowercase().ends_with(".csv") {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "only a capture (.csv file) can be trashed",
        ));
    }
    lco_core::trash::trash_in(trash_dir, path)
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod tests;
