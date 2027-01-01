//! Is Steam there? What Foyer, its setup and its parts agree on. SPDX-License-Identifier: GPL-3.0-only

use std::path::Path;

/// The process name of Steam's client, and of `/usr/bin/steam` (a `#!/bin/sh` script, so its name is the
/// script's).
const STEAM_COMM: &str = "steam";

/// The names a script's process has when its first line is `#!/usr/bin/env bash` (or `sh`): the
/// interpreter's, not the script's. Steam's own scripts (`steam`, `steam.sh`, `bin_steam.sh`) are
/// those while Steam starts or updates itself, before its first window.
const SCRIPT_COMMS: [&str; 3] = ["bash", "sh", "dash"];

/// The script names that make an interpreter process a Steam start (the base name of its `argv[1]`).
const STEAM_SCRIPTS: [&str; 3] = ["steam", "steam.sh", "bin_steam.sh"];

/// Does a Steam client of this user run, or start? A live (no zombie) process of the real uid `uid` whose
/// `comm` is `steam`, or whose `comm` is an interpreter ([`SCRIPT_COMMS`]) and whose `argv[1]` has the
/// base name `steam`, `steam.sh` or `bin_steam.sh` (Steam's scripts while it starts or updates).
pub fn running_in(proc_dir: &Path, uid: u32) -> bool {
    let Ok(dir) = std::fs::read_dir(proc_dir) else {
        return false;
    };
    dir.flatten().any(|e| {
        let name = e.file_name();
        if !name
            .to_str()
            .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
        {
            return false;
        }
        let p = e.path();
        let comm = std::fs::read_to_string(p.join("comm")).unwrap_or_default();
        let comm = comm.trim_end_matches('\n');
        if comm != STEAM_COMM && !(SCRIPT_COMMS.contains(&comm) && runs_steam_script(&p)) {
            return false;
        }
        let status = std::fs::read_to_string(p.join("status")).unwrap_or_default();
        let real_uid = status
            .lines()
            .find_map(|l| l.strip_prefix("Uid:"))
            .and_then(|r| r.split_whitespace().next())
            .and_then(|u| u.parse::<u32>().ok());
        let zombie = status
            .lines()
            .find_map(|l| l.strip_prefix("State:"))
            .is_some_and(|s| s.trim_start().starts_with('Z'));
        real_uid == Some(uid) && !zombie
    })
}

/// Whether `argv[1]` in the process folder's `cmdline` (NUL separated) is one of Steam's scripts.
fn runs_steam_script(proc_pid_dir: &Path) -> bool {
    let Ok(raw) = std::fs::read(proc_pid_dir.join("cmdline")) else {
        return false;
    };
    raw.split(|b| *b == 0)
        .nth(1)
        .and_then(|a| std::str::from_utf8(a).ok())
        .and_then(|a| Path::new(a).file_name())
        .and_then(std::ffi::OsStr::to_str)
        .is_some_and(|n| STEAM_SCRIPTS.contains(&n))
}
