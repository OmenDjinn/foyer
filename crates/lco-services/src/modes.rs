//! Graphics modes of a game, as a console has its Performance and Fidelity: the game's own settings as they stand are kept
//! under a name, and a kept one is put back with A. The work is done by `lco_media::modes`, which knows where each game
//! keeps its settings. SPDX-License-Identifier: GPL-3.0-only

use lco_media::facts::disk;
use lco_media::modes::{self as engine, Entry as Known, Preset};
use std::cell::{Cell, OnceCell, RefCell};
use std::path::PathBuf;

/// what opens the menu of a game's modes: this, then its key. A name typed for a mode has the same owner.
pub const MENU: &str = "modes:";
/// the names offered first, in this order
pub const NAMES: [&str; 3] = ["Performance", "Fidelity", "Balanced"];
pub const RUNS: &str = "Close the game first.";

#[derive(Default)]
pub struct Modes {
    /// the console's own folder, which the modes are kept in, and where the games are; none: no modes here (a test without a world of its own)
    pub at: OnceCell<(PathBuf, disk::Roots)>,
    /// the games whose settings are known; read when first asked for
    pub book: OnceCell<Vec<Known>>,
    /// what was asked about: the game, and the mode's name (to replace) or id (to remove)
    pub asked: RefCell<(String, String)>,
    /// the menu shows the modes to remove one of
    pub removing: Cell<bool>,
    /// the game a theme looks at through the public `Modes` (1.13), and what was last said of it
    pub looked: RefCell<(String, String)>,
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// The first of the usual names that no mode has yet.
pub fn free_name(all: &[Preset]) -> &'static str {
    let taken = |n: &str| all.iter().any(|p| p.id == engine::id_of(n));
    NAMES.into_iter().find(|n| !taken(n)).unwrap_or("")
}

/// What stands at the right of a mode: the game has its settings now, or it was the last one put on.
pub fn mark(id: &str, on: &[String], last: Option<&str>) -> &'static str {
    if on.iter().any(|x| x == id) {
        "On now"
    } else if last == Some(id) {
        "Last used"
    } else {
        ""
    }
}

#[cfg(test)]
#[path = "modes_tests.rs"]
mod tests;
