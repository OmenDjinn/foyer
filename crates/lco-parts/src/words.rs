//! What the pages, the setup and the command line say. SPDX-License-Identifier: GPL-3.0-only

use crate::check::{Report, Word};
use crate::fits::Unfit;
use crate::outside::Origin;
use crate::parts::known;
use lco_update::fetch::Trouble;
use lco_update::place::Kind;

/// One or two words for a row: `Ready`, `Damaged`.
pub fn state(w: &Word) -> &'static str {
    match w {
        Word::Ready => "Ready",
        Word::Missing => "Not installed",
        Word::Other => "A different one is here",
        Word::Older(_) => "Update available",
        Word::Damaged(_) => "Damaged",
        Word::Broken(_) => "Does not work here",
        Word::StillOld => "The old one still runs",
        Word::Later(_) => "Waits for Steam",
        Word::Own => "Your own build",
        Word::Spare => "The one of your system",
    }
}

/// A sentence for the side box. "" when the word says it all.
pub fn why(w: &Word) -> String {
    match w {
        Word::Ready | Word::Missing => String::new(),
        Word::Other => {
            "It is not the one Foyer needs. It stays as it is; Foyer's own goes beside it.".into()
        }
        Word::Older(v) => format!("Version {v} is available."),
        Word::Damaged(e) => format!("A file is not what it should be: {}.", plain(e)),
        Word::Broken(e) => format!("It did not start: {}.", plain(e)),
        Word::StillOld => "The new version is used the next time it starts.".into(),
        Word::Later(e) if e == crate::steam::RUNS => {
            "Steam reads it only when it starts. It is put in as soon as Steam is closed.".into()
        }
        Word::Later(e) => format!("It is not in Steam yet: {}.", plain(e)),
        Word::Own => "Foyer uses the one you installed yourself and does not change it.".into(),
        Word::Spare => {
            "Foyer uses the normal one of your system. Its own is changed to work better with Foyer."
                .into()
        }
    }
}

/// A reason without the full stop at its end.
fn plain(e: &str) -> &str {
    e.trim().trim_end_matches('.')
}

/// How this copy of Foyer got onto the PC.
pub fn kind(k: Kind) -> &'static str {
    match k {
        Kind::Home => "installed in the home folder",
        Kind::Image => "AppImage",
        Kind::Package => "system package",
        Kind::Other => "own build",
    }
}

pub fn origin(o: Option<Origin>) -> &'static str {
    match o {
        None => "Downloaded",
        Some(Origin::Foyer) => "Came with Foyer",
        Some(Origin::System) => "System package",
        Some(Origin::Own) => "Installed by you",
        Some(Origin::Spare) => "Your system",
    }
}

/// `6.2.2-4`, or what stands there when nobody knows.
pub fn version(r: &Report) -> String {
    r.version.clone().unwrap_or_else(|| "unknown".into())
}

/// Why a newer version is not for this PC.
pub fn unfit(version: &str, w: &Unfit) -> String {
    let what = match w {
        Unfit::Foyer(v) => format!("needs Foyer {v}"),
        Unfit::Api(_) | Unfit::Unknown(_) => "needs another version of Foyer".into(),
        Unfit::Part(id, v) => {
            let name = known(id).map_or(id.as_str(), |k| k.name);
            format!("needs {name} {v}")
        }
        Unfit::System(what) => format!("needs {what} on this PC"),
        Unfit::Blocked(why) if why.is_empty() => "was called back".into(),
        Unfit::Blocked(why) => format!("was called back: {}", plain(why)),
    };
    format!("Version {version} {what}.")
}

fn mb(b: u64) -> String {
    format!("{} MB", b.div_ceil(1_000_000))
}

/// Why something was not fetched.
/// The same for a part. `used`: another version of it is in use, and stays.
pub fn trouble_of(t: &Trouble, used: bool) -> String {
    match t {
        Trouble::Unfit(_) if used => {
            format!("{} The version before is still used.", trouble(t))
        }
        _ => trouble(t),
    }
}

pub fn trouble(t: &Trouble) -> String {
    match t {
        Trouble::Offline => {
            "There is no connection to the internet, or the server does not answer.".into()
        }
        Trouble::Unsafe => {
            "The server could not prove that it is the right one. Nothing was installed.".into()
        }
        Trouble::Nothing => "No versions were found there.".into(),
        Trouble::Gone => "This version is no longer there. Look again.".into(),
        Trouble::Status(n) => format!("The server answered with error {n}. Try again later."),
        Trouble::Cut => "The connection broke off. The next try goes on from there.".into(),
        Trouble::Broken(e) => format!(
            "What came is not what the project published ({}). Nothing was installed.",
            plain(e)
        ),
        Trouble::Newer(_) => "Update Foyer first: this list is for a later version.".into(),
        Trouble::Disk(e) => format!("It could not be written: {}.", plain(e)),
        Trouble::Room(n) => format!("There is not enough room on the disk. It needs {}.", mb(*n)),
        Trouble::Unfit(e) => format!("It does not work on this PC: {}.", plain(e)),
        Trouble::Stopped => "Stopped. The next try goes on from there.".into(),
        Trouble::Unused(e) => format!("Nothing was changed: {}.", plain(e)),
    }
}
