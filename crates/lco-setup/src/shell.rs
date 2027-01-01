//! What the window's terminal needs to know and can be tried without a window: the shell's language, when a password
//! is asked for, and what a failed command's last lines mean.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use crate::facts::Tool;
use std::ffi::OsString;

pub(crate) const REFUSED: &str = "Your account may not use sudo";

/// The environment of the terminal's shell: English messages, so that pacman takes `y` for yes on every PC, with the
/// user's own letters and sorting. Nothing the wizard starts itself gets this.
pub fn environment(env: &[(OsString, OsString)]) -> Vec<(OsString, OsString)> {
    let all = env
        .iter()
        .find(|(k, v)| k == "LC_ALL" && !v.is_empty())
        .map(|(_, v)| v.clone());
    let dropped = |k: &OsString| {
        let k = k.to_string_lossy();
        k == "LC_ALL"
            || k == "LANGUAGE"
            || k == "LC_MESSAGES"
            // LC_ALL outranked these: left in place they would suddenly count
            || (all.is_some() && (k == "LANG" || k.starts_with("LC_")))
    };
    let mut out: Vec<(OsString, OsString)> =
        env.iter().filter(|(k, _)| !dropped(k)).cloned().collect();
    if let Some(all) = all {
        out.push(("LANG".into(), all.clone()));
        out.push(("LC_CTYPE".into(), all));
    }
    out.push(("LC_MESSAGES".into(), "C".into()));
    out
}

/// Does the terminal wait for a password? The three flags are the terminal's mode; `sudo_in_front` is only asked
/// where the mode alone cannot tell.
pub fn asks_password(
    icanon: bool,
    echo: bool,
    isig: bool,
    sudo_in_front: impl FnOnce() -> bool,
) -> bool {
    if echo {
        false
    } else if icanon {
        true
    } else {
        // sudo showing stars reads key by key and keeps Ctrl+C; passing keys to a command it turns that off too
        isig && sudo_in_front()
    }
}

/// The last few lines a program said, without its colours.
pub fn last_lines(said: &str) -> String {
    let mut plain = String::new();
    let mut chars = said.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            // "ESC [ ... letter"
            if chars.next() == Some('[') {
                chars.by_ref().find(|c| c.is_ascii_alphabetic());
            }
        } else if c == '\n' || !c.is_control() {
            plain.push(c);
        }
    }
    let lines: Vec<String> = plain
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.is_empty())
        .map(|l| l.chars().take(200).collect())
        .collect();
    lines[lines.len().saturating_sub(5)..].join("\n")
}

/// Who wants to use sudo, and what this PC has for it.
#[derive(Clone, Copy)]
pub(crate) struct Rights<'a> {
    pub user: &'a str,
    pub tool: Tool,
    /// The user is in the group whose members may use sudo.
    pub in_group: bool,
    /// The editor the list of rights is opened with: neither Arch nor sudo brings one.
    pub nano: bool,
}

/// The one line, typed by hand, that lets the user use sudo, and what to do with it. On Arch only the visudo step for somebody
/// who is in the group already; elsewhere the group is all it takes.
pub(crate) fn sudo_fix(who: Rights, installed: bool) -> (String, String) {
    let arch = who.tool == Tool::Pacman;
    let (mut steps, mut does): (Vec<String>, Vec<&str>) = (Vec::new(), Vec::new());
    let nano = who.nano || !arch;
    let install = match (installed, nano) {
        (true, true) => None,
        (true, false) => Some(("nano", "installs nano")),
        (false, true) => Some(("sudo", "installs sudo")),
        (false, false) => Some(("sudo nano", "installs sudo and nano")),
    };
    if let Some((packages, words)) = install {
        steps.push(match who.tool {
            Tool::Apt => format!("apt-get install -y {packages}"),
            Tool::Dnf => format!("dnf install -y {packages}"),
            _ => format!("pacman -S --needed {packages}"),
        });
        does.push(words);
    }
    if !who.in_group {
        steps.push(format!("usermod -aG {} {}", who.tool.group(), who.user));
        does.push(match who.tool {
            Tool::Apt => "adds you to the group sudo",
            _ => "adds you to the group wheel",
        });
    }
    if arch || steps.is_empty() {
        steps.push("EDITOR=nano visudo".to_owned());
        does.push("opens the list of rights");
    }
    let last = does.pop().unwrap_or_default();
    let does = match does.join(", ") {
        first if first.is_empty() => last.to_owned(),
        first => format!("{first} and {last}"),
    };
    let then = match arch {
        true => {
            " There, take away the # before %wheel ALL=(ALL:ALL) ALL, save, then sign out and in again."
        }
        false => " Then sign out and in again.",
    };
    (
        format!("su - -c \"{}\"", steps.join(" && ")),
        format!("It asks for the root password and {does}.{then}"),
    )
}

/// The download failed for good: pacman tries the next mirror after a 404, so one higher up may mean nothing, and a
/// transaction fails over other things too.
fn end_says_it_failed(lines: &[&str]) -> bool {
    let end = &lines[lines.len().saturating_sub(5)..];
    end.iter()
        .any(|l| l.contains("failed to retrieve some files"))
}

/// What a command that ended with `code` went wrong over, as a head and one line on what to do. `text` is the
/// terminal's; only fixed words come out of it, never a line of it.
pub(crate) fn diagnose(
    code: i32,
    text: &str,
    line: &str,
    who: Rights,
) -> Option<(&'static str, String)> {
    if code == 0 || code == 130 {
        return None;
    }
    // what this command printed, its end at most
    let own = text.rfind(line).map_or(text, |at| &text[at + line.len()..]);
    let lines: Vec<&str> = own.lines().collect();
    let tail = lines[lines.len().saturating_sub(40)..].join("\n");
    let has = |words: &[&str]| words.iter().any(|w| tail.contains(w));
    let as_root = |installed: bool| {
        let (line, words) = sudo_fix(who, installed);
        format!("Copy this line from page 1 into a terminal: {line}. {words}")
    };
    let (head, what): (&str, &str) = if has(&[
        "is not in the sudoers file",
        "may not run sudo",
        "is not allowed to execute",
    ]) {
        return Some((REFUSED, as_root(true)));
    } else if has(&["incorrect password attempt"]) {
        (
            "The password was not accepted",
            "Press Try again and type the password of your own account.",
        )
    } else if code == 127 && has(&["sudo: command not found"]) {
        return Some(("sudo is not installed", as_root(false)));
    } else if has(&["unable to lock database", "could not lock database"]) {
        (
            "Another package tool is in the way",
            "Close it, then press Try again. If none is open, page 1 shows what to do.",
        )
    } else if has(&["PGP signature", "is unknown trust", "marginal trust"]) {
        (
            "A package signature was not accepted",
            "Run sudo pacman -Sy archlinux-keyring in this terminal, then press Try again.",
        )
    } else if has(&["error: 404"]) && end_says_it_failed(&lines) {
        (
            "A file to download is no longer there",
            "The download server may be behind. Wait a while, then press Try again.",
        )
    } else {
        return None;
    };
    Some((head, what.to_owned()))
}
