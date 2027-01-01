//! The games that are installed in Steam are in the library by themselves. Lutris finds them only when somebody opens its window, goes to
//! Steam there and asks for it, and only when the Steam profile is public. Here Steam's own folders say what is installed.
//!
//! - A game that is in the library in any way (as Steam's, or added by hand with Steam's number) is not added again.
//! - One that came in from Steam's list, here or in Lutris, goes out when Steam has it no more. Its settings stay, and are its own again when
//!   it comes back. One that somebody added by hand is never touched.
//! - One that somebody took out of the library stays out, until it is installed anew.
//! - Proton, Steam's runtimes and its shared files are no games. Those that are hidden in Steam are [`crate::steam_hidden`]'s.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use crate::categories::Writer;
use crate::steam_hidden::{Installed, installed, manifests, of_the_library};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// What was done so far, in a file beside the library it belongs to: a new library begins anew.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Kept {
    /// came in from Steam's list
    ours: BTreeSet<u32>,
    /// added here, and taken out of the library by the user
    left: BTreeSet<u32>,
}

/// What a look found and did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Report {
    /// Steam's folders were there
    pub found: bool,
    /// games that are installed in Steam
    pub installed: usize,
    /// games that came into the library by this look
    pub added: usize,
    /// games that went out of it
    pub gone: usize,
}

/// What has to change.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Plan {
    add: Vec<Installed>,
    out: Vec<i64>,
}

fn plan(
    there: &[Installed],
    files: &BTreeSet<u32>,
    whole: bool,
    library: &[(i64, u32, bool)],
    hidden: &BTreeSet<u32>,
    kept: &mut Kept,
) -> Plan {
    let mut p = Plan::default();
    let has = |app: u32| library.iter().any(|g| g.1 == app);
    if whole {
        kept.left.retain(|a| files.contains(a));
    }
    // (being updated is not being gone: the manifest counts, not whether the game is whole)
    for app in kept.ours.clone() {
        if !files.contains(&app) {
            if whole {
                p.out
                    .extend(library.iter().filter(|g| g.1 == app && g.2).map(|g| g.0));
                kept.ours.remove(&app);
            }
        } else if !has(app) {
            kept.ours.remove(&app);
            kept.left.insert(app);
        }
    }
    for i in there.iter().filter(|i| !hidden.contains(&i.app)) {
        if library.iter().any(|g| g.1 == i.app && g.2) {
            kept.ours.insert(i.app);
        } else if !has(i.app) && !kept.left.contains(&i.app) {
            kept.ours.insert(i.app);
            p.add.push(i.clone());
        }
    }
    p
}

/// The state of Steam's folders, for a question that costs next to nothing.
pub fn stamp(roots: &[PathBuf]) -> Vec<(PathBuf, SystemTime)> {
    let mut l: Vec<_> = crate::steam_names::libraries(roots)
        .into_iter()
        .map(|l| l.join("steamapps"))
        .filter_map(|d| {
            let at = std::fs::metadata(&d).ok()?.modified().ok()?;
            Some((d, at))
        })
        .collect();
    l.sort();
    l.dedup();
    l
}

/// Make the library hold what is installed in Steam, but for those of `hidden`. Blocking: not for the thread of the window.
pub fn follow(
    w: &Writer,
    roots: &[PathBuf],
    file: &Path,
    hidden: &BTreeSet<u32>,
) -> crate::Result<Report> {
    let was: Kept = (std::fs::read(file).ok())
        .and_then(|t| serde_json::from_slice(&t).ok())
        .unwrap_or_default();
    let Some((files, whole)) = manifests(roots) else {
        return Ok(Report::default());
    };
    // (a Steam that was just set up anew has no game at all: that takes nothing out)
    let whole = whole && !files.is_empty();
    let mut kept = was.clone();
    let there = installed(roots, &files);
    let p = plan(&there, &files, whole, &of_the_library(w)?, hidden, &mut kept);
    let mut r = Report {
        found: true,
        installed: there.len(),
        ..Report::default()
    };
    let mut failed = None;
    for i in &p.add {
        match failed.is_none().then(|| w.add_steam_game(i.app, &i.name)) {
            Some(Ok(_)) => r.added += 1,
            e => {
                failed = failed.or(e.and_then(Result::err));
                // the next look tries it again
                kept.ours.remove(&i.app);
            }
        }
    }
    if failed.is_none() {
        r.gone = w.take_out(&p.out)?;
        if kept != was {
            crate::guide::write_json(file, &kept)?;
        }
        return Ok(r);
    }
    kept.ours.extend(was.ours.iter());
    crate::guide::write_json(file, &kept)?;
    failed.map_or(Ok(r), Err)
}

#[cfg(test)]
#[path = "steam_library_tests.rs"]
mod tests;
