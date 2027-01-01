//! The console's download queue, the part that needs no process (Theme API 1.30): the two settings and their
//! words, the record of one download and the words the host makes of it, the sections of the page, the totals
//! line, where the files go, and Varia's copy of the two settings. The engine (aria2) is driven by
//! `lco_services::downloads`; it fills [`Record`]s and reads nothing else from here.
//! SPDX-License-Identifier: GPL-3.0-only

use std::path::{Path, PathBuf};

/// Downloads at once a user may choose (the Settings row "Downloads at once").
pub const SIMULTANEOUS: [u32; 6] = [1, 2, 3, 4, 5, 8];
/// The default: three at once (Varia's own default is five; free Nexus accounts share one capped line).
pub const DEFAULT_SIMULTANEOUS: u32 = 3;
/// Speed limits a user may choose, in KB/s as aria2 counts them (1 K = 1024 bytes); 0 = no limit.
pub const SPEEDS_KBPS: [u32; 7] = [0, 1024, 2048, 5120, 10240, 20480, 51200];
/// The folder under the user's download folder.
pub const FOLDER_NAME: &str = "Foyer";
/// The port Varia's engine listens on: one that runs there is used instead of a second.
pub const PORT: u16 = 6801;

/// A chosen "downloads at once", kept within what the engine takes.
pub fn simultaneous(v: u32) -> u32 {
    v.clamp(1, 8)
}

/// "1 at a time", "3 at once".
pub fn simultaneous_text(v: u32) -> String {
    match simultaneous(v) {
        1 => "1 at a time".into(),
        n => format!("{n} at once"),
    }
}

/// A speed limit in words: "No limit", "512 KB/s", "5 MB/s", "1.5 MB/s".
pub fn speed_text(kbps: u32) -> String {
    if kbps == 0 {
        return "No limit".into();
    }
    if kbps < 1024 {
        return format!("{kbps} KB/s");
    }
    let mb = kbps as f64 / 1024.0;
    if (mb - mb.round()).abs() < 0.05 {
        format!("{} MB/s", mb.round() as u64)
    } else {
        format!("{mb:.1} MB/s")
    }
}

/// The value aria2's `max-overall-download-limit` takes: "0" for no limit, else "5120K".
pub fn aria2_limit(kbps: u32) -> String {
    if kbps == 0 {
        "0".into()
    } else {
        format!("{kbps}K")
    }
}

/// Varia's own form of the limit ("50M", "512K"; "0M" when there is none).
pub fn varia_limit(kbps: u32) -> String {
    if kbps == 0 {
        "0M".into()
    } else if kbps % 1024 == 0 {
        format!("{}M", kbps / 1024)
    } else {
        format!("{kbps}K")
    }
}

/// Bytes in words: "0 B", "512 KB", "312 MB", "1.2 GB".
pub fn size_text(bytes: u64) -> String {
    const K: f64 = 1024.0;
    let b = bytes as f64;
    if b < K {
        format!("{bytes} B")
    } else if b < K * K {
        format!("{} KB", (b / K).round() as u64)
    } else if b < K * K * K {
        format!("{} MB", (b / K / K).round() as u64)
    } else {
        format!("{} GB", one_decimal(b / K / K / K))
    }
}

/// A number with one decimal under ten ("1.2", "9.5"), whole otherwise ("5", "12").
fn one_decimal(x: f64) -> String {
    if x >= 10.0 || (x - x.round()).abs() < 0.05 {
        format!("{}", x.round() as u64)
    } else {
        format!("{x:.1}")
    }
}

/// "312 MB of 1.2 GB"; only the size when the total is unknown or reached.
pub fn size_of_text(done: u64, total: u64) -> String {
    if total == 0 {
        if done == 0 {
            String::new()
        } else {
            size_text(done)
        }
    } else if done >= total {
        size_text(total)
    } else {
        format!("{} of {}", size_text(done), size_text(total))
    }
}

/// A rate in words: "3.4 MB/s", "840 KB/s"; "" for none.
pub fn rate_text(bps: u64) -> String {
    if bps == 0 {
        return String::new();
    }
    const K: f64 = 1024.0;
    let b = bps as f64;
    if b < K {
        format!("{bps} B/s")
    } else if b < K * K {
        format!("{} KB/s", (b / K).round() as u64)
    } else {
        format!("{} MB/s", one_decimal(b / K / K))
    }
}

/// "41%".
pub fn percent_text(frac: f32) -> String {
    if frac < 0.0 {
        String::new()
    } else {
        format!("{}%", (frac.clamp(0.0, 1.0) * 100.0).floor() as u32)
    }
}

/// Seconds left, from what is done and the speed; `None` when it cannot be told.
pub fn eta(done: u64, total: u64, bps: u64) -> Option<u64> {
    if total == 0 || bps == 0 || done >= total {
        return None;
    }
    Some((total - done).div_ceil(bps))
}

/// Time left in words: "under a minute left", "about 2 min left", "about 1 h 20 min left".
pub fn left_text(secs: u64) -> String {
    if secs < 60 {
        "under a minute left".into()
    } else if secs < 3600 {
        format!("about {} min left", secs.div_ceil(60))
    } else {
        let h = secs / 3600;
        let m = (secs % 3600) / 60;
        if m == 0 {
            format!("about {h} h left")
        } else {
            format!("about {h} h {m} min left")
        }
    }
}

/// Where a download stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// in the queue, not started (or started and not yet moving)
    #[default]
    Waiting,
    /// bytes are coming
    Active,
    /// stopped by the user; `resume` goes on
    Paused,
    /// every byte is there
    Done,
    /// over, with `error` saying why
    Failed,
}

impl State {
    /// The open word the API carries ("active", "waiting", ...).
    pub fn word(self) -> &'static str {
        match self {
            State::Waiting => "waiting",
            State::Active => "active",
            State::Paused => "paused",
            State::Done => "done",
            State::Failed => "failed",
        }
    }
    /// Over: nothing more will happen to it.
    pub fn finished(self) -> bool {
        matches!(self, State::Done | State::Failed)
    }
}

/// The host's record of one download, filled from the engine. It is kept in a file between runs (`serde`), so a
/// restart still knows which of the engine's downloads are the console's and what they were called.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Record {
    /// aria2's gid
    pub id: String,
    /// the name its source gave it (shown); the file name when the source gave none
    pub name: String,
    /// one line about where it comes from or belongs ("Cyberpunk 2077 · Nexus Mods"); may be empty
    pub detail: String,
    /// where it is fetched from
    pub url: String,
    /// the folder it goes to
    pub dir: String,
    /// the file's path once the engine knows it; "" before
    pub path: String,
    /// the key of a picture for it (a game key, a mod picture url); "" for none
    pub art: String,
    /// where it stands
    pub state: State,
    /// the file's size in bytes; 0 while unknown
    pub total: u64,
    /// bytes there so far
    pub done: u64,
    /// bytes a second, while active
    pub speed: u64,
    /// why it failed, in words; "" otherwise
    pub error: String,
    /// unix seconds
    pub added_at: u64,
    /// unix seconds; 0 while not finished
    pub finished_at: u64,
    /// Theme API 1.33 / extension protocol 1.2: the extension the file was added for (its id); "" for the console's own
    pub owner: String,
    /// why it waits, in words ("waiting for the internet"); "" when it only waits for its turn
    pub hold: String,
    /// a file of Nexus Mods: what a new address is asked with
    pub nexus: Option<NexusFile>,
    /// its address is no good any more: the host is to get a new one
    pub wants_link: bool,
}

/// A file on Nexus Mods. Its addresses work for some hours only, so it has to be known whose address it is.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct NexusFile {
    /// the game, as the site names it
    pub domain: String,
    /// the mod's number in its game
    pub mod_id: String,
    /// the file's number in its game
    pub file_id: String,
    /// unix seconds the address works until; 0 = it does not (the server refused it)
    pub expires: i64,
}

impl NexusFile {
    /// The address is good for a while longer.
    pub fn link_works(&self, now: i64) -> bool {
        self.expires > now + 30
    }
    /// Is it this file?
    pub fn same_file(&self, domain: &str, file_id: &str) -> bool {
        self.domain == domain && self.file_id == file_id
    }
}

impl Record {
    /// How far it is, 0..1; -1 while the size is unknown.
    pub fn progress(&self) -> f32 {
        if self.state == State::Done {
            1.0
        } else if self.total == 0 {
            -1.0
        } else {
            (self.done as f32 / self.total as f32).clamp(0.0, 1.0)
        }
    }
    /// Seconds left while it is active and the size and speed are known.
    pub fn left(&self) -> Option<u64> {
        if self.state == State::Active {
            eta(self.done, self.total, self.speed)
        } else {
            None
        }
    }
}

/// The right-hand words of a row: what it does now, in one line.
pub fn side_text(r: &Record) -> String {
    match r.state {
        State::Active => {
            let mut parts = vec![];
            let rate = rate_text(r.speed);
            if !rate.is_empty() {
                parts.push(rate);
            }
            if let Some(s) = r.left() {
                parts.push(left_text(s));
            }
            if parts.is_empty() {
                let p = percent_text(r.progress());
                if p.is_empty() { "starting".into() } else { p }
            } else {
                parts.join(" · ")
            }
        }
        State::Waiting if !r.hold.is_empty() => r.hold.clone(),
        State::Waiting => "waiting".into(),
        State::Paused => "paused".into(),
        State::Done => "done".into(),
        State::Failed => {
            if r.error.is_empty() {
                "failed".into()
            } else {
                r.error.clone()
            }
        }
    }
}

/// aria2's exit codes (its man page) in the user's words.
pub fn error_words(code: &str, message: &str) -> String {
    let w = match code {
        "1" => "an unknown error",
        "2" => "it timed out",
        "3" | "4" => "the file was not found on the server",
        "5" => "it stopped: too slow for too long",
        "6" => "the connection broke",
        "7" => "it was stopped",
        "8" => "the server does not resume downloads",
        "9" => "not enough room on the disk",
        "10" => "the size changed on the server",
        "11" | "12" => "the same file was already being downloaded",
        "13" => "the file is already there",
        "14" => "the file could not be renamed",
        "15" | "16" => "the file could not be opened or made",
        "17" => "the file could not be written",
        "18" => "the folder could not be made",
        "19" => "the server's name was not found",
        "20" => "the server's answer could not be read",
        "22" => "the server's answer was wrong",
        "23" => "it was sent somewhere else too many times",
        "24" => "the server asked for a login",
        "29" => "the server is too busy",
        _ => "",
    };
    let w = match http_status(message) {
        Some(401 | 403) => "the server refused the download",
        Some(404 | 410) => "the file was not found on the server",
        Some(429 | 503) => "the server is too busy",
        _ => w,
    };
    let w = match ["establish connection", "connect to "]
        .iter()
        .any(|w| message.contains(w))
    {
        true => "the server could not be reached",
        false => w,
    };
    if !w.is_empty() {
        return w.into();
    }
    let m = without_keys(message);
    if m.is_empty() { "failed".into() } else { m }
}

/// The HTTP status aria2 names in its message ("... status=403"; aria2-next: "HTTP 403").
fn http_status(message: &str) -> Option<u16> {
    let digits = (message.split("status=").nth(1)).or_else(|| message.strip_prefix("HTTP "))?;
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    digits[..end].parse().ok()
}

/// What can be done about a download the engine gave up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// the line or the server had a bad moment: the same again later
    Passing,
    /// the server does not give the file out under this address (any more)
    Refused,
    /// what is on the disk does not go with what the server has: from the beginning
    Misfit,
    /// trying again helps nothing
    Final,
}

/// How aria2's exit code and message are to be taken.
pub fn ending(code: &str, message: &str) -> Ending {
    match (code, http_status(message)) {
        (_, Some(408 | 425 | 429 | 500 | 502..=504 | 520..=524)) => Ending::Passing,
        (_, Some(_)) => Ending::Refused,
        // aria2 says no more than that when the unfinished file it found is one of another size
        ("1", _) if message.trim() == "Download aborted." => Ending::Misfit,
        ("8" | "10", _) => Ending::Misfit,
        ("1" | "2" | "5" | "6" | "19" | "29", _) => Ending::Passing,
        ("3" | "4" | "22" | "24", _) => Ending::Refused,
        _ => Ending::Final,
    }
}

/// The engine's own message may quote an address, and a signed address carries a key: an address ends before its "?".
pub fn without_keys(message: &str) -> String {
    let words: Vec<&str> = message
        .split_whitespace()
        .map(|w| match w.contains("://") {
            true => w.split(['?', '#']).next().unwrap_or_default(),
            false => w,
        })
        .collect();
    words.join(" ")
}

/// A section of the page: its head and the records in it, in the order to draw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    /// its words ("Downloading", "Waiting", "Done")
    pub head: &'static str,
    /// indexes into the records given
    pub rows: Vec<usize>,
}

/// The sections, in order: the ones under way (active, then paused), the ones waiting, the finished ones (the newest
/// first). An empty section is left out.
pub fn sections(rs: &[Record]) -> Vec<Section> {
    let mut under: Vec<usize> = (0..rs.len())
        .filter(|&i| matches!(rs[i].state, State::Active | State::Paused))
        .collect();
    under.sort_by_key(|&i| (rs[i].state == State::Paused, rs[i].added_at, i));
    let mut waiting: Vec<usize> = (0..rs.len())
        .filter(|&i| rs[i].state == State::Waiting)
        .collect();
    waiting.sort_by_key(|&i| (rs[i].added_at, i));
    let mut finished: Vec<usize> = (0..rs.len()).filter(|&i| rs[i].state.finished()).collect();
    finished.sort_by_key(|&i| (std::cmp::Reverse(rs[i].finished_at), i));
    let mut out = vec![];
    for (head, rows) in [
        ("Downloading", under),
        ("Waiting", waiting),
        ("Done", finished),
    ] {
        if !rows.is_empty() {
            out.push(Section { head, rows });
        }
    }
    out
}

fn count_words(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

/// The totals line: "2 downloading · 3.4 MB/s · 1 waiting", "1 paused · 3 done", "3 done"; "" with nothing.
pub fn summary_line(rs: &[Record]) -> String {
    let active = rs.iter().filter(|r| r.state == State::Active).count();
    let paused = rs.iter().filter(|r| r.state == State::Paused).count();
    let waiting = rs.iter().filter(|r| r.state == State::Waiting).count();
    let done = rs.iter().filter(|r| r.state == State::Done).count();
    let failed = rs.iter().filter(|r| r.state == State::Failed).count();
    let speed: u64 = rs
        .iter()
        .filter(|r| r.state == State::Active)
        .map(|r| r.speed)
        .sum();
    let mut parts = vec![];
    if active > 0 {
        parts.push(format!("{active} downloading"));
        let rate = rate_text(speed);
        if !rate.is_empty() {
            parts.push(rate);
        }
    }
    if paused > 0 {
        parts.push(format!("{paused} paused"));
    }
    if waiting > 0 {
        parts.push(format!("{waiting} waiting"));
    }
    if active == 0 && paused == 0 && waiting == 0 {
        if done > 0 {
            parts.push(format!("{done} done"));
        }
        if failed > 0 {
            parts.push(count_words(failed, "failed", "failed"));
        }
    }
    parts.join(" · ")
}

/// Every active download together, by bytes; -1 when none is active (or no size is known).
pub fn total_progress(rs: &[Record]) -> f32 {
    let (mut done, mut total) = (0u64, 0u64);
    for r in rs
        .iter()
        .filter(|r| r.state == State::Active && r.total > 0)
    {
        done += r.done.min(r.total);
        total += r.total;
    }
    if total == 0 {
        -1.0
    } else {
        (done as f32 / total as f32).clamp(0.0, 1.0)
    }
}

/// The file an address names, for a toast or a record without a name of its own: the last part of the path, read
/// plainly (no query, no fragment, no percent escapes), or "the file" when the address has none. The query of a signed
/// link (a CDN's key and expiry) never shows this way.
pub fn file_of_url(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or("");
    // past the host: the path alone names a file
    let past_host = match path.find("://") {
        Some(i) => match path[i + 3..].find('/') {
            Some(j) => &path[i + 3 + j..],
            None => "",
        },
        None => path,
    };
    let tail = past_host
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("");
    let plain = unpercent(tail);
    if plain.trim().is_empty() {
        "the file".to_string()
    } else {
        plain
    }
}

/// `%20` and friends read as the bytes they stand for (a bad escape is kept as it is).
fn unpercent(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = |c: u8| (c as char).to_digit(16);
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A file name the disk takes: no path parts, no control characters, not empty.
pub fn safe_name(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | '\0' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    s = s.trim().trim_matches('.').to_string();
    if s.is_empty() { "download".into() } else { s }
}

/// The folder the files go to: `<downloads>/Foyer`, where `<downloads>` is the user's download folder
/// (`~/Downloads` when there is one, else `~/Downloads` made).
pub fn folder(home: &Path, downloads: Option<&Path>) -> PathBuf {
    downloads
        .map(Path::to_path_buf)
        .unwrap_or_else(|| home.join("Downloads"))
        .join(FOLDER_NAME)
}

/// A path shown with `~` for the home folder.
pub fn folder_text(p: &Path, home: &Path) -> String {
    match p.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => p.display().to_string(),
    }
}

// ---- Varia, the user's download manager: the same two settings, kept in its file

/// Varia's settings file (the flatpak's data folder).
pub fn varia_conf_path(home: &Path) -> PathBuf {
    home.join(".var/app/io.github.giantpinkrobots.varia/data/varia.conf")
}

/// The two settings written into Varia's settings file (flat JSON, every other key kept): `None` when the file holds
/// them already. Varia reads the file once at its start, so this is only for a Varia that is not running.
pub fn varia_conf_patch(
    text: &str,
    simultaneous: u32,
    kbps: u32,
) -> Result<Option<String>, String> {
    let mut v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let o = v
        .as_object_mut()
        .ok_or_else(|| "not a JSON object".to_string())?;
    let want = [
        (
            "download_simultaneous_amount",
            serde_json::Value::String(simultaneous.to_string()),
        ),
        (
            "download_speed_limit",
            serde_json::Value::String(varia_limit(kbps)),
        ),
        (
            "download_speed_limit_enabled",
            serde_json::Value::String(if kbps == 0 { "0" } else { "1" }.into()),
        ),
    ];
    let mut changed = false;
    for (k, val) in want {
        if o.get(k) != Some(&val) {
            o.insert(k.into(), val);
            changed = true;
        }
    }
    if !changed {
        return Ok(None);
    }
    serde_json::to_string(&v)
        .map(Some)
        .map_err(|e| e.to_string())
}

/// Is Varia running? Its process is a Python that runs `varia-py.py` (our patched copy) or `variamain` (stock).
pub fn varia_running_in(proc_dir: &Path) -> bool {
    let Ok(rd) = std::fs::read_dir(proc_dir) else {
        return false;
    };
    for e in rd.flatten() {
        let name = e.file_name();
        if !name.to_string_lossy().bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let Ok(cmd) = std::fs::read(e.path().join("cmdline")) else {
            continue;
        };
        let text = String::from_utf8_lossy(&cmd);
        if text.contains("varia-py.py") || text.contains("variamain") {
            return true;
        }
    }
    false
}

/// Is Varia running on this machine? (`/proc`)
pub fn varia_running() -> bool {
    varia_running_in(Path::new("/proc"))
}

#[cfg(test)]
#[path = "downloads_tests.rs"]
mod tests;
