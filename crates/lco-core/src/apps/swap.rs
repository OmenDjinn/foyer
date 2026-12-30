//! From the regular Brave to Brave Origin. Until 0.2.2 apps ran in the regular Brave; an update of Foyer changes no
//! package, so a PC that had it needs Brave Origin put in its place. `replace-brave.sh` does that, in a terminal window
//! because it needs the user's password; Foyer asks first (`lco-nxe/src/live/brave_swap.rs`).
//!
//! The apps' own profiles stay as they are: both browsers read them, sign-ins included.
//! SPDX-License-Identifier: GPL-3.0-only

use super::program;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};

/// Program names of the regular Brave on `PATH` (Arch's `brave-bin`, Debian/Fedora's `brave-browser`).
pub const OLD_NAMES: &[&str] = &["brave", "brave-browser", "brave-browser-stable"];

/// Where the regular Brave sits when none of [`OLD_NAMES`] is on `PATH`.
pub const OLD_FALLBACKS: &[&str] = &["/opt/brave-bin/brave", "/opt/brave.com/brave/brave"];

const SCRIPT: &str = include_str!("replace-brave.sh");

/// What of the two browsers is on this PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct State {
    /// Brave Origin is there.
    pub origin: bool,
    /// The regular Brave is there.
    pub old: bool,
    /// The user has a profile of their own in the regular Brave. Foyer never made one: its apps have theirs elsewhere.
    pub own: bool,
    /// One of Foyer's apps was used on this PC.
    pub used: bool,
}

impl State {
    /// Is this something to ask about without being asked? Only somebody who used the apps, and never about a Brave that is
    /// the user's own and in nobody's way.
    pub fn asks(self) -> bool {
        self.used && self.old && !(self.origin && self.own)
    }
    /// An app cannot start, and this can be helped.
    pub fn blocks(self) -> bool {
        self.old && !self.origin
    }
}

/// The state of this PC.
pub fn state() -> State {
    let path = std::env::var_os("PATH").unwrap_or_default();
    State {
        origin: super::browser().is_some(),
        old: program(OLD_NAMES, OLD_FALLBACKS, &path).is_some(),
        own: crate::browser::config_home().is_some_and(|c| own_profile(&c)),
        used: super::apps_dir().is_some_and(|d| used(&d)),
    }
}

/// In the folder for settings: comes with the first start of the regular Brave on a profile of the user's own. The folder it
/// is in is no sign: Brave makes that one also when it runs on another profile.
pub const OWN_PROFILE: &str = "BraveSoftware/Brave-Browser/Local State";

fn own_profile(config: &Path) -> bool {
    config.join(OWN_PROFILE).is_file()
}

fn used(apps_dir: &Path) -> bool {
    super::APPS
        .iter()
        .any(|a| super::profile_dir(apps_dir, a.id).is_dir())
}

/// The file that says the question was shown by itself: it is not a second time.
fn asked_file(apps_dir: &Path) -> PathBuf {
    apps_dir.join("brave-origin-asked")
}

/// Was the question shown by itself before?
pub fn was_asked() -> bool {
    super::apps_dir().is_none_or(|d| asked_file(&d).exists())
}

/// Keeps that it was shown.
pub fn note_asked() -> io::Result<()> {
    match super::apps_dir() {
        Some(d) => {
            std::fs::create_dir_all(&d)?;
            std::fs::write(asked_file(&d), "")
        }
        None => Ok(()),
    }
}

/// Terminals, and what goes before the command in each. The first one is the user's choice, where the system has it.
const TERMINALS: &[(&str, &[&str])] = &[
    ("xdg-terminal-exec", &[]),
    ("konsole", &["-e"]),
    ("ptyxis", &["--"]),
    ("gnome-terminal", &["--"]),
    ("kgx", &["--"]),
    ("ghostty", &["-e"]),
    ("kitty", &[]),
    ("alacritty", &["-e"]),
    ("foot", &[]),
    ("wezterm", &["start", "--"]),
    ("xfce4-terminal", &["-x"]),
    ("xterm", &["-e"]),
];

fn terminal(path: &OsStr) -> Option<(PathBuf, &'static [&'static str])> {
    TERMINALS
        .iter()
        .find_map(|(n, before)| Some((crate::launch::search_path(n, path)?, *before)))
}

/// Opens the terminal window that does it. `keep`: the regular Brave stays. An error is a sentence for the user.
pub fn start(keep: bool) -> Result<(), String> {
    const BY_HAND: &str = "Install the package brave-origin-bin, then remove brave-bin.";
    let dir = super::apps_dir().ok_or("There is no folder for the apps' data.")?;
    let script = write_script(&dir).map_err(|e| e.to_string())?;
    let path = std::env::var_os("PATH").unwrap_or_default();
    let (program, args) = command(&path, &script, keep)
        .ok_or_else(|| format!("No terminal program was found. {BY_HAND}"))?;
    crate::launch::launch_app(&program, &args, |_| {})
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn write_script(apps_dir: &Path) -> io::Result<PathBuf> {
    std::fs::create_dir_all(apps_dir)?;
    let file = apps_dir.join("replace-brave.sh");
    std::fs::write(&file, SCRIPT)?;
    Ok(file)
}

fn command(path: &OsStr, script: &Path, keep: bool) -> Option<(PathBuf, Vec<OsString>)> {
    let (program, before) = terminal(path)?;
    let mut args: Vec<OsString> = before.iter().map(Into::into).collect();
    args.push("sh".into());
    args.push(script.into());
    if keep {
        args.push("--keep".into());
    }
    Some((program, args))
}

#[cfg(test)]
#[path = "swap_tests.rs"]
mod tests;
