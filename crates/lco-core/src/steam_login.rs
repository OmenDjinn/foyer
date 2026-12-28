//! What Steam's own login log says about a start the console made. SPDX-License-Identifier: GPL-3.0-only
//!
//! Steam appends to `<Steam>/logs/steamui_login.txt` across starts, with lines such as
//! `[...] [ WaitingForLibraryReady ] SetLoginState: Success - OK`, and `WaitingForCredentials` when
//! the user has to sign in. Only what was written after our start counts: the console notes where the
//! log ended just before it spawned Steam ([`LogMark`]) and reads from there. No clock times are
//! compared. A log that says nothing (or a changed format) is [`Login::Nothing`].

use std::ffi::OsString;
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// The most of the new part of the log that is read (its end).
const READ_CAP: u64 = 256 * 1024;

/// The line ends that count.
const SIGNED_IN: &str = "SetLoginState: Success - OK";
const NEEDS_SIGN_IN: &str = "SetLoginState: WaitingForCredentials - OK";

/// What the new part of the log says. A later line wins over an earlier one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Login {
    /// nothing yet
    #[default]
    Nothing,
    /// Steam waits for the user to sign in
    NeedsSignIn,
    /// signed in
    SignedIn,
}

/// The places the log may be (most systems: all the same file).
pub type LogFiles = [Option<PathBuf>; 3];

/// [`LogFiles`] from `$XDG_DATA_HOME` and `$HOME`.
pub fn log_files(xdg_data: Option<OsString>, home: Option<OsString>) -> LogFiles {
    let dir = |v: Option<OsString>| v.filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = dir(home);
    let log = |root: PathBuf| root.join("logs").join("steamui_login.txt");
    [
        dir(xdg_data).map(|d| log(d.join("Steam"))),
        home.as_ref().map(|h| log(h.join(".local/share/Steam"))),
        home.as_ref().map(|h| log(h.join(".steam/steam"))),
    ]
}

/// Where one log file ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct End {
    dev: u64,
    ino: u64,
    len: u64,
}

/// Where each of the [`LogFiles`] ended before a start. The default (no file was there) reads a log
/// from its beginning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LogMark([Option<End>; 3]);

impl LogMark {
    /// Where the logs end now.
    pub fn take(files: &LogFiles) -> LogMark {
        LogMark(std::array::from_fn(|i| {
            let m = std::fs::metadata(files[i].as_ref()?).ok()?;
            Some(End {
                dev: m.dev(),
                ino: m.ino(),
                len: m.len(),
            })
        }))
    }

    /// What was written after the mark, in whichever of the files says the most (an old file that
    /// nothing writes to says nothing).
    pub fn read(&self, files: &LogFiles) -> Login {
        files
            .iter()
            .zip(self.0)
            .filter_map(|(f, end)| read_from(f.as_ref()?, end))
            .max()
            .unwrap_or_default()
    }
}

/// The new part of one log. A replaced file (another inode) or a shorter one is read from its
/// beginning.
fn read_from(path: &Path, end: Option<End>) -> Option<Login> {
    let mut file = std::fs::File::open(path).ok()?;
    let m = file.metadata().ok()?;
    let from = end
        .filter(|e| e.dev == m.dev() && e.ino == m.ino() && e.len <= m.len())
        .map_or(0, |e| e.len)
        .max(m.len().saturating_sub(READ_CAP));
    file.seek(SeekFrom::Start(from)).ok()?;
    let mut new = Vec::new();
    file.take(READ_CAP).read_to_end(&mut new).ok()?;
    Some(parse(&new))
}

/// The last state the text says. The last line counts only once it is complete.
fn parse(text: &[u8]) -> Login {
    let whole = text.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
    String::from_utf8_lossy(&text[..whole])
        .lines()
        .rev()
        .find_map(|l| {
            let l = l.trim_end();
            if l.ends_with(SIGNED_IN) {
                Some(Login::SignedIn)
            } else if l.ends_with(NEEDS_SIGN_IN) {
                Some(Login::NeedsSignIn)
            } else {
                None
            }
        })
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "steam_login_tests.rs"]
mod tests;
