//! MangoHud in the game that runs: is it drawn there, is it shown, and showing or hiding it (Theme API 1.52, the row
//! "MangoHud" of the guide, `crate::hot`).
//!
//! MangoHud reads its settings file again whenever the file changes, in every game that uses it. So a switch is one line at
//! the end of that file, `no_display=0` or `no_display=1` (the last line of a setting wins). The line carries [`MARK`]: it is
//! Foyer's, it is there only while the game runs, and taking it out gives the file back byte for byte. (MangoHud's control
//! socket cannot do this: it exists only when the settings named it before the game started, it toggles without saying what
//! is shown, and together with a settings file it does not answer in 0.8.4.)
//!
//! Which file a game reads follows MangoHud's own search ([`settings_of`], from `src/config.cpp` of 0.8.4). A game whose
//! settings are all in `MANGOHUD_CONFIG`, or that has no file, cannot be switched: [`Hud::Fixed`] says why.
//!
//! A MangoHud may not be able to take that ([`SAFE`]): up to 0.8.4 a reload takes no lock at all. A program with several
//! Vulkan instances (each DirectX 12 game under Proton) has a watcher for each, and they reload at the same moment, always
//! when Foyer had paused the game while the guide was open: the readout is there twice, or the game crashes. 0.8.5-rc2
//! lets the reloads take turns, but not with the thread that draws. So the file is written only when every MangoHud in
//! the process says that it can take it; Foyer's build of it does (`packaging/arch/mangohud`).
//!
//! The process that has the line is written to a record in the console's state folder before the file is touched, so that
//! [`tidy`] takes the line out when the game has ended, also after a crash or a restart of the computer.
//! SPDX-License-Identifier: GPL-3.0-only

use crate::procinfo;
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The words in a MangoHud that can read its settings file again while a game draws.
pub const SAFE: &[u8] = b"mangohud-reload-safe=1";

/// The end of the line Foyer writes: whoever opens the file while a game runs reads whose it is. MangoHud drops
/// everything after the `#`.
pub const MARK: &str = "# Foyer: only while this game runs";

/// The record's name in the console's state folder.
pub const RECORD: &str = "mangohud-line";

/// What is known of an overlay in the game that runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hud {
    /// it is not in this game: there is no row
    #[default]
    Absent,
    /// it is there: shown, or hidden
    Shown(bool),
    /// it is there and cannot be switched from outside
    Fixed(Why),
}

/// Why an overlay cannot be switched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// all its settings came with the launch (`MANGOHUD_CONFIG`)
    AtLaunch,
    /// the game found no settings file, so MangoHud watches none
    NoFile,
    /// the settings file cannot be written
    Locked,
    /// this MangoHud can crash a game when its settings change ([`SAFE`])
    Unsafe,
}

/// Where a process has its MangoHud settings from.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Settings {
    Launch,
    None,
    File(PathBuf),
}

/// The settings of a file or of `MANGOHUD_CONFIG` that say whether the overlay is shown.
#[derive(Default)]
struct Says {
    no_display: Option<bool>,
    /// the first preset is 0, which is "no overlay"
    preset_none: Option<bool>,
    read_cfg: bool,
}

impl Says {
    fn read<'a>(items: impl Iterator<Item = &'a str>) -> Says {
        let mut s = Says::default();
        for item in items {
            let (k, v) = item.split_once('=').unwrap_or((item, "1"));
            match k.trim() {
                "no_display" => s.no_display = Some(number(v) != 0),
                "preset" => {
                    s.preset_none = Some(v.split([',', '+']).next().map(str::trim) == Some("0"))
                }
                "read_cfg" => s.read_cfg = v.trim() != "0",
                _ => {}
            }
        }
        s
    }

    /// A file's text, as MangoHud's `parseConfigLine` cuts it.
    fn of_file(text: &[u8]) -> Says {
        let t = String::from_utf8_lossy(text);
        Says::read(t.lines().map(|l| l.split('#').next().unwrap_or("")))
    }

    /// `MANGOHUD_CONFIG`
    fn of_env(v: &str) -> Says {
        Says::read(v.split(','))
    }

    fn hidden(&self) -> bool {
        self.no_display.or(self.preset_none).unwrap_or(false)
    }
}

/// The number at the start of a value, 0 when there is none (C's `strtol`: "true" is 0).
fn number(v: &str) -> i64 {
    let v = v.trim();
    let end = v
        .char_indices()
        .find(|(i, c)| !(c.is_ascii_digit() || (*i == 0 && matches!(c, '-' | '+'))))
        .map_or(v.len(), |(i, _)| i);
    v[..end].parse().unwrap_or(0)
}

// ---- the line

/// `text` without Foyer's line, exactly as it was before [`with_line`].
fn without_line(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for line in text.split_inclusive(|b| *b == b'\n') {
        if !line.trim_ascii_end().ends_with(MARK.as_bytes()) {
            out.extend_from_slice(line);
        } else if !line.ends_with(b"\n") && out.last() == Some(&b'\n') {
            // the file did not end its last line: `with_line` did
            out.pop();
        }
    }
    out
}

/// `text` (which has no line of Foyer's) with one at its end.
fn with_line(text: &[u8], hidden: bool) -> Vec<u8> {
    let line = format!("no_display={} {MARK}", u8::from(hidden));
    let mut out = text.to_vec();
    if text.is_empty() || text.ends_with(b"\n") {
        out.extend_from_slice(line.as_bytes());
        out.push(b'\n');
    } else {
        out.push(b'\n');
        out.extend_from_slice(line.as_bytes());
    }
    out
}

/// What the file has to say so that the overlay is shown, or hidden: its own text when that says so already.
fn switched(text: &[u8], on: bool) -> Vec<u8> {
    let own = without_line(text);
    if Says::of_file(&own).hidden() != on {
        own
    } else {
        with_line(&own, !on)
    }
}

/// Write `next` over `now` in place: only what comes after their common start is touched, which is Foyer's line and
/// nothing of the user's as long as the line is the last one. The file stays the same file (a link, its rights), and the
/// text is never shorter than one of the two while it is written.
fn put(file: &Path, now: &[u8], next: &[u8]) -> std::io::Result<()> {
    if now == next {
        return Ok(());
    }
    let same = now.iter().zip(next).take_while(|(a, b)| a == b).count();
    let f = std::fs::OpenOptions::new().write(true).open(file)?;
    f.write_all_at(&next[same..], same as u64)?;
    if next.len() < now.len() {
        f.set_len(next.len() as u64)?;
    }
    Ok(())
}

// ---- the game's processes

/// The MangoHud that draws in this process: its loaded files, none when it is not there. What the process was started with
/// says whether it can be; its loaded files say whether it is (the shim of the `mangohud` command sits in every process it
/// starts and draws nothing).
fn loaded(proc_root: &Path, pid: u32, env: &BTreeMap<String, String>) -> Vec<String> {
    let asked = env.get("MANGOHUD").is_some_and(|v| v == "1")
        || env
            .get("LD_PRELOAD")
            .is_some_and(|v| v.to_ascii_lowercase().contains("mangohud"));
    if !asked {
        return Vec::new();
    }
    let Ok(maps) = std::fs::read(proc_root.join(pid.to_string()).join("maps")) else {
        return Vec::new();
    };
    let mut files: Vec<String> = String::from_utf8_lossy(&maps)
        .lines()
        .filter_map(|l| {
            let path = &l[l.find('/')?..];
            let name = path.rsplit('/').next()?;
            (name.starts_with("libMangoHud") && !name.contains("shim") && !name.contains("dlsym"))
                .then(|| path.to_owned())
        })
        .collect();
    files.sort_unstable();
    files.dedup();
    files
}

/// Can the MangoHud in this process take a change of its settings file ([`SAFE`])? Its files are read as the process sees
/// them (Proton's container has its own `/usr`). One that was replaced since the game started ("(deleted)") is not the
/// one that runs, and nothing is known of that.
fn takes_a_change(proc_root: &Path, pid: u32, files: &[String]) -> bool {
    let root = proc_root.join(pid.to_string()).join("root");
    !files.is_empty()
        && files
            .iter()
            .all(|f| !f.ends_with(" (deleted)") && says_safe(&root.join(f.trim_start_matches('/'))))
}

/// The files looked through so far, by what tells one version of a file from another: the guide asks every two seconds.
static SEEN: Mutex<BTreeMap<(u64, u64, i64, i64), bool>> = Mutex::new(BTreeMap::new());

fn says_safe(file: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(m) = std::fs::metadata(file) else {
        return false;
    };
    let key = (m.dev(), m.ino(), m.mtime(), m.mtime_nsec());
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(s) = seen.get(&key) {
        return *s;
    }
    let Ok(b) = std::fs::read(file) else {
        return false;
    };
    let safe = b.windows(SAFE.len()).any(|w| w == SAFE);
    seen.insert(key, safe);
    safe
}

/// The memory a process has, in pages.
fn resident(proc_root: &Path, pid: u32) -> u64 {
    std::fs::read_to_string(proc_root.join(pid.to_string()).join("statm"))
        .ok()
        .and_then(|t| t.split_whitespace().nth(1)?.parse().ok())
        .unwrap_or(0)
}

/// The process of the game that MangoHud is drawn in, with what it was started with: of several (a launcher beside the
/// game) the largest.
fn drawn_in(proc_root: &Path, pids: &[u32]) -> Option<(u32, BTreeMap<String, String>)> {
    pids.iter()
        .filter_map(|p| {
            let env = procinfo::read_environ(proc_root, *p)?;
            (!loaded(proc_root, *p, &env).is_empty()).then_some((*p, env))
        })
        .max_by_key(|(p, _)| resident(proc_root, *p))
}

/// The Windows program's name without its ending, as MangoHud's `get_wine_exe_name` finds it; `None` outside of Wine.
fn wine_name(proc_root: &Path, pid: u32, exe: &str) -> Option<String> {
    if !exe.ends_with("wine-preloader") && !exe.ends_with("wine64-preloader") {
        return None;
    }
    let stem = |n: &str| n.rsplit_once('.').map_or(n, |(s, _)| s).to_owned();
    let windows = |n: &str| n.to_ascii_lowercase().ends_with(".exe");
    let comm = std::fs::read_to_string(proc_root.join(pid.to_string()).join("comm")).ok()?;
    let comm = comm.lines().next().unwrap_or("");
    if windows(comm) {
        return Some(stem(comm));
    }
    procinfo::read_cmdline(proc_root, pid)
        .iter()
        .find_map(|a| match a.rsplit_once(['/', '\\']) {
            Some((_, n)) if !n.is_empty() => Some(stem(n)),
            Some(_) => None,
            None => windows(a).then(|| stem(a)),
        })
}

/// Where the process has its settings from: the search of MangoHud 0.8.4 (`parse_overlay_config`,
/// `enumerate_config_files`), the first file that is there.
fn settings_of(proc_root: &Path, pid: u32, env: &BTreeMap<String, String>) -> Settings {
    // set, even to nothing, it stands for the file; unless it says to read the file too
    if env
        .get("MANGOHUD_CONFIG")
        .is_some_and(|v| !Says::of_env(v).read_cfg)
    {
        return Settings::Launch;
    }
    let own = proc_root.join(pid.to_string());
    let files: Vec<PathBuf> = if let Some(f) = env.get("MANGOHUD_CONFIGFILE") {
        let cwd = std::fs::read_link(own.join("cwd")).unwrap_or_default();
        vec![cwd.join(f)]
    } else {
        let config = match env.get("XDG_CONFIG_HOME") {
            Some(x) => PathBuf::from(x),
            None => match env.get("HOME") {
                Some(h) if !h.is_empty() => Path::new(h).join(".config"),
                _ => PathBuf::new(),
            },
        };
        if config.as_os_str().is_empty() {
            return Settings::None;
        }
        let dir = config.join("MangoHud");
        let exe = std::fs::read_link(own.join("exe")).unwrap_or_default();
        let mut v = Vec::new();
        if let Some(n) = wine_name(proc_root, pid, &exe.to_string_lossy()) {
            v.push(dir.join(format!("wine-{n}.conf")));
        }
        if let (Some(d), Some(n)) = (exe.parent(), exe.file_name()) {
            v.push(d.join("MangoHud.conf"));
            v.push(dir.join(format!("{}.conf", n.to_string_lossy())));
        }
        v.push("/etc/MangoHud.conf".into());
        v.push(dir.join("MangoHud.conf"));
        v
    };
    files
        .into_iter()
        .find(|f| f.is_file())
        .map_or(Settings::None, Settings::File)
}

/// What the game of the processes `pids` has of MangoHud now.
pub fn look(proc_root: &Path, pids: &[u32]) -> Hud {
    let Some((pid, env)) = drawn_in(proc_root, pids) else {
        return Hud::Absent;
    };
    let file = match settings_of(proc_root, pid, &env) {
        Settings::Launch => return Hud::Fixed(Why::AtLaunch),
        Settings::None => return Hud::Fixed(Why::NoFile),
        Settings::File(f) => f,
    };
    // with `read_cfg` the variable is read once more after the file: what it says of the display stands
    if env
        .get("MANGOHUD_CONFIG")
        .is_some_and(|v| Says::of_env(v).no_display.is_some())
    {
        return Hud::Fixed(Why::AtLaunch);
    }
    let Ok(text) = std::fs::read(&file) else {
        return Hud::Fixed(Why::NoFile);
    };
    if std::fs::OpenOptions::new().write(true).open(&file).is_err() {
        return Hud::Fixed(Why::Locked);
    }
    if !takes_a_change(proc_root, pid, &loaded(proc_root, pid, &env)) {
        return Hud::Fixed(Why::Unsafe);
    }
    Hud::Shown(!Says::of_file(&text).hidden())
}

/// Show or hide MangoHud in the game of the processes `pids`. `state`: the console's state folder, for the record.
pub fn show(proc_root: &Path, pids: &[u32], on: bool, state: &Path) -> Result<(), String> {
    let (pid, env) = drawn_in(proc_root, pids).ok_or("MangoHud is not in this game")?;
    let Settings::File(file) = settings_of(proc_root, pid, &env) else {
        return Err("MangoHud has no settings file here".into());
    };
    if !takes_a_change(proc_root, pid, &loaded(proc_root, pid, &env)) {
        return Err("this MangoHud can crash the game when its settings change".into());
    }
    // the file itself, also when it is a link: that is what the line is taken out of later
    let file = file.canonicalize().map_err(|e| format!("{e}"))?;
    let start = procinfo::read_stat(proc_root, pid).map_or(0, |s| s.start);
    let mut record = Record::open(state).map_err(|e| format!("the record: {e}"))?;
    let now = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let next = switched(&now, on);
    if next != without_line(&next) {
        record
            .add(pid, start, &file)
            .map_err(|e| format!("the record: {e}"))?;
    }
    put(&file, &now, &next).map_err(|e| format!("{}: {e}", file.display()))
}

// ---- the record

/// Which process has a line in which file: `pid start file`, one per line. Locked while it is open (the guide over a
/// game and the console are two programs).
struct Record {
    file: std::fs::File,
    rows: Vec<(u32, u64, PathBuf)>,
}

impl Record {
    fn open(state: &Path) -> std::io::Result<Record> {
        std::fs::create_dir_all(state)?;
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(state.join(RECORD))?;
        file.lock()?;
        let mut text = String::new();
        file.read_to_string(&mut text)?;
        let rows = text
            .lines()
            .filter_map(|l| {
                let mut p = l.splitn(3, ' ');
                Some((
                    p.next()?.parse().ok()?,
                    p.next()?.parse().ok()?,
                    PathBuf::from(p.next()?),
                ))
            })
            .collect();
        Ok(Record { file, rows })
    }

    fn save(&mut self) -> std::io::Result<()> {
        let text: String = self
            .rows
            .iter()
            .map(|(p, s, f)| format!("{p} {s} {}\n", f.display()))
            .collect();
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(text.as_bytes())?;
        self.file.set_len(text.len() as u64)
    }

    fn add(&mut self, pid: u32, start: u64, file: &Path) -> std::io::Result<()> {
        let row = (pid, start, file.to_path_buf());
        if self.rows.contains(&row) {
            return Ok(());
        }
        self.rows.push(row);
        self.save()
    }
}

/// Take Foyer's line out of every settings file whose games have all ended. The number of files that still have to keep it
/// (their game runs, or the file could not be written now).
pub fn tidy(proc_root: &Path, state: &Path) -> usize {
    // nothing was ever switched: no file is made
    if std::fs::metadata(state.join(RECORD)).map_or(true, |m| m.len() == 0) {
        return 0;
    }
    let Ok(mut record) = Record::open(state) else {
        return 0;
    };
    let alive = |pid: u32, start: u64| {
        procinfo::read_stat(proc_root, pid).is_some_and(|s| s.start == start && !s.is_dead())
    };
    let mut files: BTreeMap<PathBuf, bool> = BTreeMap::new();
    for (pid, start, file) in &record.rows {
        *files.entry(file.clone()).or_default() |= alive(*pid, *start);
    }
    files.retain(|file, runs| {
        *runs
            || match std::fs::read(file).and_then(|now| put(file, &now, &without_line(&now))) {
                Ok(()) => false,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
                Err(e) => {
                    tracing::warn!("MangoHud's settings {}: {e}", file.display());
                    true
                }
            }
    });
    let before = record.rows.len();
    record.rows.retain(|r| files.contains_key(&r.2));
    if record.rows.len() != before
        && let Err(e) = record.save()
    {
        tracing::warn!("the record of MangoHud's line: {e}");
    }
    files.len()
}

#[cfg(test)]
#[path = "mangohud_tests.rs"]
mod tests;
