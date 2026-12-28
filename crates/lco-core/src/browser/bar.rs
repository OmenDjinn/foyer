//! The web browser's bar in the in-game overlay (phase 3 of the Apps channel's plan, choice F2).
//!
//! The console owns the helper's socket ([`super::link`]); the overlay is a process of its own. So the
//! console writes what the helper reports to [`state_path`] at each change ([`write_state`]), the overlay
//! reads it ([`read_state`]), and the overlay sends each command back as one datagram on the console's
//! sound socket ([`crate::guide_sound::sound_path`]): `web`, a tab, the command as JSON ([`datagram`]).
//! What is typed in the address field becomes a web address here ([`address`]).
//! SPDX-License-Identifier: GPL-3.0-only

use std::path::{Path, PathBuf};

use super::link::{Cmd, State};

/// The first word of a browser command's datagram.
const WEB: &str = "web";

/// The longest datagram taken: the longest text typed into a page is [`MAX_TYPED`] chars, which is
/// at most 4 bytes each, or 6 with JSON's escapes.
pub const MAX_DATAGRAM: usize = 16 * 1024;

/// The longest text the overlay's keyboard takes for the address or for a page's field.
pub const MAX_TYPED: usize = 2048;

/// What the pad's buttons do in the browser: the notice once a browser started.
pub const HINTS: &str = "LB/RB tabs · hold Y + LB/RB back/forward · Y tab row · Start menu · LT right click · L3/R3 zoom";

/// The largest state file read (200 tabs of 3 texts of 2048 chars stay well under it).
const MAX_STATE: u64 = 8 * 1024 * 1024;

/// The file the console keeps the helper's state in, for the overlay (in [`crate::guide::runtime_dir`]).
pub fn state_path() -> PathBuf {
    crate::guide::runtime_dir().join("browser.json")
}

/// Writes `st` to `path` through a private name, so a reader never sees half a file.
pub fn write_state(path: &Path, st: &State) -> std::io::Result<()> {
    let text = serde_json::to_vec(st).map_err(std::io::Error::other)?;
    let tmp = path.with_extension(format!("{}.new", std::process::id()));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// The state at `path`; `None` when there is none or it cannot be read.
pub fn read_state(path: &Path) -> Option<State> {
    use std::io::Read;
    let f = std::fs::File::open(path).ok()?;
    let mut text = vec![];
    f.take(MAX_STATE).read_to_end(&mut text).ok()?;
    serde_json::from_slice(&text).ok()
}

/// The datagram that carries `cmd` to the console (`None`: too long to send).
pub fn datagram(cmd: &Cmd) -> Option<Vec<u8>> {
    let json = serde_json::to_string(cmd).ok()?;
    let msg = format!("{WEB}\t{json}").into_bytes();
    (msg.len() <= MAX_DATAGRAM).then_some(msg)
}

/// The command a datagram carries; `None` for any other datagram (a sound, an action set).
pub fn parse_datagram(data: &[u8]) -> Option<Cmd> {
    if data.len() > MAX_DATAGRAM {
        return None;
    }
    let json = data.strip_prefix(WEB.as_bytes())?.strip_prefix(b"\t")?;
    serde_json::from_slice(json).ok()
}

/// What the address field's text opens: a web address as it is, a bare host (`example.com/page`) on
/// https (http for `localhost` and IPv4 addresses), and anything else as a search. `None` for an empty
/// field. The helper opens http and https only, so other schemes are searched too.
pub fn address(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    let spaced = t.contains(char::is_whitespace);
    let lower = t.to_ascii_lowercase();
    if !spaced {
        for scheme in ["https://", "http://"] {
            if lower.starts_with(scheme) && t.len() > scheme.len() {
                return Some(t.to_owned());
            }
        }
        match host_kind(t) {
            Some(Host::Local) => return Some(format!("http://{t}")),
            Some(Host::Named) => return Some(format!("https://{t}")),
            None => {}
        }
    }
    Some(search_url(t))
}

/// The search page for `q`, on the web browser's home ([`crate::apps::BROWSER_HOME`]).
pub fn search_url(q: &str) -> String {
    let mut out = format!("{}search?q=", crate::apps::BROWSER_HOME);
    for b in q.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            b => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

enum Host {
    /// `localhost` or an IPv4 address: http.
    Local,
    /// A name with a top-level domain: https.
    Named,
}

/// Whether `t` (no scheme, no spaces) starts with a host: what comes before the first `/`, `?` or `#`,
/// with an optional `:port`.
fn host_kind(t: &str) -> Option<Host> {
    let end = t.find(['/', '?', '#']).unwrap_or(t.len());
    let mut host = &t[..end];
    if let Some((h, port)) = host.rsplit_once(':') {
        if port.is_empty() || port.len() > 5 || !port.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        host = h;
    }
    if host.eq_ignore_ascii_case("localhost") {
        return Some(Host::Local);
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() == 4 && labels.iter().all(|l| l.parse::<u8>().is_ok()) {
        return Some(Host::Local);
    }
    let fine = |l: &&str| {
        !l.is_empty()
            && l.len() <= 63
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.chars().all(|c| c.is_alphanumeric() || c == '-')
    };
    let top = labels.last()?;
    let top_ok = top.chars().count() >= 2
        && (top.chars().all(char::is_alphabetic) || top.to_ascii_lowercase().starts_with("xn--"));
    (labels.len() >= 2 && labels.iter().all(fine) && top_ok).then_some(Host::Named)
}

#[cfg(test)]
#[path = "bar_tests.rs"]
mod tests;
