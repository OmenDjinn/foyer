//! A part whose settings lie in a file of its own that Foyer did not make: another version may write it in another way. A copy is kept with
//! every version, and one that is taken back gets its own again when it cannot read what the newer one left.
//! SPDX-License-Identifier: GPL-3.0-only

use crate::parts::{Known, LUDUSAVI, LUTRIS};
use crate::store::Dirs;
use lco_base::parts::TREE;
use lco_update::job::answer;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// In the folder of the part.
const KEPT: &str = "settings";
/// So many copies stay.
const COPIES: usize = 4;

fn file(k: &Known, d: &Dirs) -> Option<PathBuf> {
    match k.id {
        LUDUSAVI => Some(d.config.join("ludusavi/config.yaml")),
        // the library. An older Lutris reads that of a newer one, so its copy is only for an accident and is never put back by itself
        LUTRIS => Some(d.data.join(lco_base::parts::OWN_LUTRIS).join("pga.db")),
        _ => None,
    }
}

fn reads(k: &Known, program: &Path) -> bool {
    match k.id {
        // (it answers at once, and reads nothing but its settings)
        LUDUSAVI => answer(
            Command::new(program).args(["config", "show"]),
            Duration::from_secs(10),
        )
        .is_ok(),
        _ => true,
    }
}

/// Before the version in use, `have`, gives way to another one.
pub fn keep(k: &Known, d: &Dirs, have: Option<&str>) {
    let (Some(at), Some(have)) = (file(k, d).filter(|p| p.is_file()), have) else {
        return;
    };
    let dir = d.part(k.id).join(KEPT);
    let done = std::fs::create_dir_all(&dir).and_then(|()| std::fs::copy(&at, dir.join(have)));
    if let Err(e) = done {
        tracing::warn!("parts: {}: its settings could not be copied: {e}", k.id);
    }
    let mut all: Vec<_> = (std::fs::read_dir(&dir).into_iter().flatten().flatten())
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    all.sort();
    for (_, old) in all.iter().rev().skip(COPIES) {
        let _ = std::fs::remove_file(old);
    }
}

/// After `now` came into use: can it read the settings? If not, it gets those it had, and the ones it cannot read stay beside them.
pub fn fit(k: &Known, d: &Dirs, now: Option<&str>) {
    let (Some(at), Some(now)) = (file(k, d).filter(|p| p.is_file()), now) else {
        return;
    };
    let kept = d.part(k.id).join(KEPT).join(now);
    let program = d.version(k.id, now).join(TREE).join(k.program);
    if !kept.is_file() || !program.is_file() || reads(k, &program) {
        return;
    }
    let aside = at.with_extension("yaml.of-a-newer-version");
    let done = std::fs::rename(&at, &aside).and_then(|()| std::fs::copy(&kept, &at));
    match done {
        Ok(_) => tracing::warn!(
            "parts: {} {now} cannot read the settings of the version after it: it has its own again",
            k.id
        ),
        Err(e) => tracing::error!("parts: {}: {}: {e}", k.id, at.display()),
    }
}
