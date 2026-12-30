//! Every theme has its own pictures of the games: what is chosen in one of them is not chosen in another.
//!
//! NXE's are the ones there have always been: its covers are Lutris' own, and what else is chosen the SteamGrid mod keeps without
//! a name. Another theme has folders of its own, and the mod keeps what is chosen in it under the theme's id ([`Program::look`]).
//! The first time a theme is shown it has the wide pictures, logos and square covers that NXE has at that moment. After that neither
//! follows the other. A theme that draws Lutris' covers (`[covers] shape` is not "square") shares these with NXE and with Lutris. One that
//! draws squares has upright ones of its own: for the guide's cards, for the games without a square, and since 1.56 for the game in front.
//! SPDX-License-Identifier: GPL-3.0-only
use super::Start;
use crate::heroes::Program;
use std::path::{Path, PathBuf};

pub(super) struct Folders {
    pub heroes: PathBuf,
    pub logos: PathBuf,
    /// the large upright covers
    pub covers: PathBuf,
    /// the square ones: every theme has its small pictures of them, some have no other covers
    pub squares: PathBuf,
    /// under which name the mod keeps what is chosen
    pub look: Option<String>,
    /// they were made just now
    new: bool,
}

impl Folders {
    /// `square`: the theme shows the games as squares. `front`: it shows the upright cover of the game in front, too.
    pub fn of(at: &Start, square: bool, front: bool) -> Folders {
        let beside = |n: &str| at.heroes.with_file_name(n);
        let Some(id) = at.theme_id.clone() else {
            return Folders {
                heroes: at.heroes.clone(),
                logos: at.logos.clone(),
                covers: at.covers.clone(),
                squares: beside("squares"),
                look: None,
                new: false,
            };
        };
        let own = |n: &str| beside("themes").join(&id).join(n);
        let new = [
            (&at.heroes, "heroes"),
            (&at.logos, "logos"),
            (&beside("squares"), "squares"),
        ]
        .map(|(from, n)| begin(from, &own(n)))
        .contains(&true);
        if square && front {
            ask_again(&own("covers"));
        }
        Folders {
            heroes: own("heroes"),
            logos: own("logos"),
            covers: if square {
                own("covers")
            } else {
                at.covers.clone()
            },
            squares: own("squares"),
            look: Some(id),
            new,
        }
    }

    /// The program as it is to be started for this theme. When the folders are new it runs once and does nothing but note which
    /// pictures the theme begins with: all of them may be there already, and nobody would ask it before NXE has other ones.
    pub fn program(&self, p: Program) -> Program {
        let p = Program {
            look: self.look.clone(),
            ..p
        };
        if self.new {
            let (p, out) = (p.clone(), self.heroes.clone());
            std::thread::spawn(move || p.begin(&out));
        }
        p
    }
}

/// `to` begins with the pictures of `from`. True: it was not there yet. The files are links: whoever changes a picture puts another
/// file in its place.
fn begin(from: &Path, to: &Path) -> bool {
    if to.is_dir() {
        return false;
    }
    let part = to.with_extension("part");
    let made = (|| {
        let _ = std::fs::remove_dir_all(&part);
        std::fs::create_dir_all(&part)?;
        for f in std::fs::read_dir(from).into_iter().flatten().flatten() {
            let name = f.file_name();
            if f.file_type().is_ok_and(|t| t.is_file())
                && !name.as_encoded_bytes().starts_with(b".")
            {
                let new = part.join(&name);
                std::fs::hard_link(f.path(), &new)
                    .or_else(|_| std::fs::copy(f.path(), &new).map(drop))?;
            }
        }
        std::fs::rename(&part, to)
    })();
    if let Err(e) = &made {
        tracing::warn!("{}: {e}", to.display());
    }
    made.is_ok()
}

/// Where the mod had no upright cover that is like the chosen square one it has left a note, and for two weeks nobody asks again. A
/// theme that shows the upright one of the game in front takes any good one: when it does so for the first time, these notes go.
fn ask_again(covers: &Path) {
    let done = covers.join(".front");
    if done.exists() {
        return;
    }
    for f in std::fs::read_dir(covers).into_iter().flatten().flatten() {
        if f.path().extension().is_some_and(|e| e == "none") {
            let _ = std::fs::remove_file(f.path());
        }
    }
    let made = std::fs::create_dir_all(covers).and_then(|()| std::fs::write(&done, ""));
    if let Err(e) = made {
        tracing::warn!("{}: {e}", done.display());
    }
}

/// What there is of a game in a folder of upright covers goes: they are to go with another square now.
pub(super) fn forget(dir: &Path, id: i64) {
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if f.file_name()
            .to_string_lossy()
            .starts_with(&format!("{id}-"))
        {
            let _ = std::fs::remove_file(f.path());
        }
    }
}
