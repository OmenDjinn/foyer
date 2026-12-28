//! What the terminal says after the first look at the PC.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use crate::facts::{Facts, Gpu, Updates};
use crate::settings::Notes;

/// A heading, an empty line, and a few lines of two columns.
pub(super) fn of(facts: &Facts, notes: &Notes) -> String {
    let s = &facts.system;
    let session = if s.wayland { "Wayland" } else { "not Wayland" };
    let mut rows = vec![(
        "desktop".to_owned(),
        format!("{}, {session}", s.desktop_name()),
    )];
    // elsewhere than Arch the driver's files are in other places, so nothing is claimed about them
    if s.arch {
        for gpu in &s.gpus {
            let (name, part) = match gpu {
                Gpu::Nvidia => ("NVIDIA driver", "nvidia"),
                Gpu::Amd => ("AMD graphics", "radeon"),
                Gpu::Intel => ("Intel graphics", "intel"),
            };
            let missing: Vec<&str> = s
                .graphics_missing
                .iter()
                .map(String::as_str)
                .filter(|p| p.contains(part))
                .collect();
            let words = if *gpu == Gpu::Nvidia && s.no_driver {
                "not installed"
            } else if missing.is_empty() {
                "64 and 32-bit"
            } else if missing.iter().all(|p| p.starts_with("lib32-")) {
                "32-bit part missing"
            } else {
                "not complete"
            };
            rows.push((name.to_owned(), words.to_owned()));
        }
        let on = if s.multilib { "on" } else { "off" };
        rows.push(("multilib".to_owned(), on.to_owned()));
        let updates = match s.updates {
            Updates::Waiting(n) if n > 0 => format!("{n} waiting"),
            Updates::NotChecked if !notes.updated => "not checked".to_owned(),
            _ => "none waiting".to_owned(),
        };
        rows.push(("updates".to_owned(), updates));
        let (helper, there) = match s.aur {
            Some(helper) => (helper, "found"),
            None => ("paru", "not found"),
        };
        rows.push((helper.to_owned(), there.to_owned()));
    } else {
        rows.push(("system".to_owned(), s.name.clone()));
        rows.push((String::new(), "not supported yet".to_owned()));
    }
    let mut out = "Checked your PC\n".to_owned();
    for (name, words) in rows {
        out.push_str(&format!("\n{name:<16}{words}"));
    }
    out
}
