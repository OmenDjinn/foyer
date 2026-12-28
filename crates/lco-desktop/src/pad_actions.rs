//! What a Guide chord does ("Guide + RB takes a screenshot"): the backends behind the
//! [`ChordAction`] names. The matcher and the table live in `lco_core::guide_chord`; the host calls
//! [`execute`] with the action the matcher fired.
//!
//! Every outside program goes through a [`Runner`], so the tests run no program. A program that is
//! not installed is not an error: the action answers with a toast that says what is missing.
//! `QuitGame` is not run here: it opens the "Stop the game?" question, which only the host can do
//! ([`Outcome::Host`]).

use crate::inputplumber::{OffHow, Pad, Plumber};
use lco_core::guide_chord::ChordAction;
use std::path::{Path, PathBuf};

/// Runs outside programs.
pub trait Runner {
    /// The program is installed (found on `PATH`).
    fn which(&self, prog: &str) -> bool;
    /// Runs `prog` with `args` and waits for it; Err with the reason when it did not succeed.
    fn run(&self, prog: &str, args: &[String]) -> Result<(), String>;
}

/// The real programs.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemRunner;

impl Runner for SystemRunner {
    fn which(&self, prog: &str) -> bool {
        which_in(prog, std::env::var_os("PATH").as_deref())
    }

    fn run(&self, prog: &str, args: &[String]) -> Result<(), String> {
        let out = std::process::Command::new(prog)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            let err = String::from_utf8_lossy(&out.stderr);
            Err(err.lines().next().unwrap_or("failed").trim().to_owned())
        }
    }
}

/// Whether `prog` is an executable file in one of the folders of `path` (a `PATH` value).
pub fn which_in(prog: &str, path: Option<&std::ffi::OsStr>) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let Some(path) = path else {
        return false;
    };
    std::env::split_paths(path).any(|d| {
        std::fs::metadata(d.join(prog))
            .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    })
}

/// What the host should do after [`execute`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing to show (the action is "nothing").
    Silent,
    /// Done or tried: show this toast.
    Toast(String),
    /// The host does it: the quit question for the running game.
    Host,
}

/// What an action needs to know.
pub struct Ctx<'a> {
    /// Runs programs.
    pub runner: &'a dyn Runner,
    /// The InputPlumber client, for "turn off this controller".
    pub plumber: &'a dyn Plumber,
    /// The pad the player is using (the one that last gave input), if known.
    pub pad: Option<&'a Pad>,
    /// The user's home (screenshots go to `Pictures/Screenshots`).
    pub home: &'a Path,
    /// The time as [`stamp`] writes it: part of the screenshot's file name.
    pub stamp: &'a str,
}

/// The toast after a pad was turned off: "turned off" when its own off command went out, else what
/// really happened (the link was dropped; an Xbox pad or a DualShock 4 turns itself off, or not).
pub fn off_toast(name: &str, how: OffHow) -> String {
    match how {
        OffHow::Command => format!("{name} turned off"),
        OffHow::LinkOnly => format!("{name} disconnected (it has no off command)"),
        OffHow::CommandFailed => {
            format!("{name} disconnected, but its off command failed (it may stay on)")
        }
    }
}

/// The toast for a pad that has no off command (a 2.4 GHz or USB pad): its own Home button does it.
pub fn no_off_toast(name: &str) -> String {
    format!("{name}: no off command. Hold its Home button to turn it off.")
}

/// [`off_toast`] for a host with one short line (the overlay's footer shows about 40 characters and
/// elides the rest): the pad's name and what happened, the part that matters kept.
pub fn off_short(name: &str, how: OffHow) -> String {
    match how {
        OffHow::Command => format!("{name} turned off"),
        OffHow::LinkOnly => format!("{name}: disconnected only"),
        OffHow::CommandFailed => format!("{name}: off failed, may stay on"),
    }
}

/// Where screenshots go.
pub fn screenshot_dir(home: &Path) -> PathBuf {
    home.join("Pictures").join("Screenshots")
}

/// The program and arguments of a screenshot of the current monitor, saved to `file`, without
/// the Spectacle window or a notification.
pub fn screenshot_args(file: &Path) -> Vec<String> {
    ["-b", "-n", "-m", "-o"]
        .iter()
        .map(|s| s.to_string())
        .chain([file.display().to_string()])
        .collect()
}

/// The `wpctl` arguments of a volume step of five percent.
pub fn volume_args(up: bool) -> Vec<String> {
    vec![
        "set-volume".into(),
        "@DEFAULT_AUDIO_SINK@".into(),
        if up { "5%+" } else { "5%-" }.into(),
    ]
}

/// The `wpctl` arguments that toggle the mute.
pub fn mute_args() -> Vec<String> {
    vec![
        "set-mute".into(),
        "@DEFAULT_AUDIO_SINK@".into(),
        "toggle".into(),
    ]
}

/// `secs` (Unix time) as local "YYYYMMDD-HHMMSS".
pub fn stamp(secs: i64) -> String {
    // SAFETY: localtime_r into a zeroed tm we own
    let tm = unsafe {
        let t: libc::time_t = secs as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return format!("{secs}");
        }
        tm
    };
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec
    )
}

/// [`stamp`] of now.
pub fn stamp_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    stamp(secs)
}

fn wpctl(c: &Ctx, args: Vec<String>, done: &str) -> Outcome {
    if !c.runner.which("wpctl") {
        return Outcome::Toast("Volume needs wpctl (PipeWire)".into());
    }
    match c.runner.run("wpctl", &args) {
        Ok(()) => Outcome::Toast(done.into()),
        Err(e) => Outcome::Toast(format!("Volume did not change: {e}")),
    }
}

/// Does `action`. Blocking (a program runs, InputPlumber answers): call it off the UI thread.
pub fn execute(action: ChordAction, c: &Ctx) -> Outcome {
    match action {
        ChordAction::None => Outcome::Silent,
        ChordAction::QuitGame | ChordAction::SaveClip => Outcome::Host,
        ChordAction::Screenshot => {
            if !c.runner.which("spectacle") {
                return Outcome::Toast("Screenshots need spectacle".into());
            }
            let dir = screenshot_dir(c.home);
            if let Err(e) = std::fs::create_dir_all(&dir) {
                return Outcome::Toast(format!("Screenshot folder: {e}"));
            }
            let file = dir.join(format!("foyer-{}.png", c.stamp));
            match c.runner.run("spectacle", &screenshot_args(&file)) {
                Ok(()) => Outcome::Toast("Screenshot saved".into()),
                Err(e) => Outcome::Toast(format!("Screenshot failed: {e}")),
            }
        }
        ChordAction::VolumeUp => wpctl(c, volume_args(true), "Volume up"),
        ChordAction::VolumeDown => wpctl(c, volume_args(false), "Volume down"),
        ChordAction::Mute => wpctl(c, mute_args(), "Mute toggled"),
        ChordAction::ControllerOff => match c.pad {
            None => Outcome::Toast("No controller to turn off".into()),
            Some(p) if !p.wireless => Outcome::Toast(no_off_toast(&p.display_name())),
            Some(p) => match c.plumber.power_off(&p.path) {
                Ok(how) => {
                    crate::pad_battery::turned_off(&p.key);
                    Outcome::Toast(off_toast(&p.display_name(), how))
                }
                Err(e) => Outcome::Toast(format!("Could not turn it off: {e}")),
            },
        },
    }
}

#[cfg(test)]
#[path = "pad_actions_tests.rs"]
mod tests;
