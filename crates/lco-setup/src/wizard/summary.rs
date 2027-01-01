//! What the terminal says after the first look at the PC.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use crate::facts::{Facts, Updates};
use crate::settings::Notes;

/// A heading, an empty line, and a few lines of two columns.
pub(super) fn of(facts: &Facts, notes: &Notes, now: u64) -> String {
    let s = &facts.system;
    let lately = notes.updated_lately(now);
    let session = if s.wayland { "Wayland" } else { "not Wayland" };
    let mut rows = vec![(
        "desktop".to_owned(),
        format!("{}, {session}", s.desktop_name()),
    )];
    rows.push(("system".to_owned(), s.name.clone()));
    if s.arch {
        let on = if s.multilib { "on" } else { "off" };
        rows.push(("multilib".to_owned(), on.to_owned()));
        let updates = match s.updates {
            Updates::Waiting(n) if n > 0 && !lately => format!("{n} waiting"),
            Updates::NotChecked if !lately => "not checked".to_owned(),
            _ => "none waiting".to_owned(),
        };
        rows.push(("updates".to_owned(), updates));
    }
    let mut out = "Checked your PC\n".to_owned();
    for (name, words) in rows {
        out.push_str(&format!("\n{name:<15}{words}"));
    }
    out
}
