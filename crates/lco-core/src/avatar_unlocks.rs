//! What of the avatar editor has to be earned: the rules, their words, and the file that remembers what was earned.
//!
//! Pure but for [`load`] and [`keep`]: facts in, locked or not and the words out. A rule names a row and a choice of
//! the avatar pack by their ids; the caller says which of them the pack has, so a rule for an item that is not in the
//! pack does nothing (nothing is locked and nothing is recorded as earned).
//! SPDX-License-Identifier: GPL-3.0-only

use std::collections::BTreeSet;
use std::io::{ErrorKind, Read, Write};
use std::path::Path;
use std::sync::Mutex;

/// What has to be so for an item to be earned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// hours played, all games together
    Total(i64),
    /// hours played in one game
    Longest(i64),
    /// games marked as favourites
    Favourites(usize),
    /// Foyer opened on a day of the year from the first to the second (month, day), both included. The window may go
    /// over New Year.
    Between((u32, u32), (u32, u32)),
}

/// One item and what it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    /// the row's id in the avatar pack
    pub row: &'static str,
    /// the choice's id in that row
    pub choice: &'static str,
    /// what it needs
    pub need: Need,
}

/// Every item that has to be earned.
///
/// A colour row belongs to whatever is worn in its slot, and the choice is kept when another item is put on. So the
/// gold cape is the colour gold of every scarf: locked for the cape alone it could be chosen on another scarf and
/// taken along.
pub const RULES: [Rule; 5] = [
    Rule {
        row: "hat",
        choice: "crown",
        need: Need::Total(500),
    },
    Rule {
        row: "scarf-color",
        choice: "gold",
        need: Need::Longest(100),
    },
    Rule {
        row: "prop-color",
        choice: "gold",
        need: Need::Favourites(10),
    },
    Rule {
        row: "hat",
        choice: "party",
        need: Need::Between((12, 20), (1, 5)),
    },
    Rule {
        row: "top",
        choice: "fan",
        need: Need::Longest(2),
    },
];

/// What the library says, as the profile page counts it (hidden games left out).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Played {
    /// seconds played, all games together
    pub total: i64,
    /// seconds played in the most played game
    pub longest: i64,
    /// how many games are favourites
    pub favourites: usize,
}

/// What the rules are held against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facts {
    /// `None` while the library is not known: nothing is earned from it and no word is said about how far one is
    pub played: Option<Played>,
    /// the day of today, local time: month 1..12, day 1..31
    pub today: (u32, u32),
}

/// An item that cannot be kept yet, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lock {
    /// the row's id
    pub row: String,
    /// the choice's id
    pub choice: String,
    /// how to get it and how far one is, in plain words
    pub words: String,
}

const HOUR: i64 = 3600;

impl Rule {
    /// The item's name in the file: `<row>=<choice>`.
    pub fn key(&self) -> String {
        format!("{}={}", self.row, self.choice)
    }
}

impl Need {
    /// Does it hold?
    pub fn holds(self, f: &Facts) -> bool {
        match self {
            Need::Total(h) => f.played.is_some_and(|p| p.total >= h * HOUR),
            Need::Longest(h) => f.played.is_some_and(|p| p.longest >= h * HOUR),
            Need::Favourites(n) => f.played.is_some_and(|p| p.favourites >= n),
            Need::Between(from, to) if from <= to => (from..=to).contains(&f.today),
            Need::Between(from, to) => f.today >= from || f.today <= to,
        }
    }

    /// How to get it, and how far one is when that is known.
    pub fn words(self, f: &Facts) -> String {
        let (how, far) = match self {
            Need::Total(h) => (
                format!("Play for {} in total.", hours(h)),
                f.played.map(|p| format!("So far: {}.", long(p.total))),
            ),
            Need::Longest(h) => (
                // a small number is met by any game one likes, a large one by the one game one keeps to
                if h < 10 {
                    format!("Play any game for {}.", hours(h))
                } else {
                    format!("Play one game for {}.", hours(h))
                },
                f.played
                    .map(|p| format!("Longest so far: {}.", long(p.longest))),
            ),
            Need::Favourites(n) => (
                format!("Mark {n} games as favourites."),
                f.played.map(|p| format!("So far: {}.", p.favourites)),
            ),
            Need::Between(from, to) => (
                format!("Open Foyer between {} and {}.", day(from), day(to)),
                None,
            ),
        };
        match far {
            Some(far) => format!("{how} {far}"),
            None => how,
        }
    }
}

impl Need {
    /// What was done for it, once it holds.
    pub fn met(self) -> String {
        match self {
            Need::Total(h) => format!("{} played in total", hours(h)),
            Need::Longest(h) => format!("{} played in one game", hours(h)),
            Need::Favourites(n) => format!("{n} favourites"),
            Need::Between(from, to) => format!("Here between {} and {}", day(from), day(to)),
        }
    }
}

/// The name of an item by the labels the pack has for its row and its choice: "Crown"; of a colour row the thing that has the colour
/// ("Gold scarf").
pub fn item(row: &str, choice: &str) -> String {
    match row.strip_suffix(" colour") {
        Some(thing) => format!("{choice} {}", thing.to_lowercase()),
        None => choice.to_owned(),
    }
}

fn hours(h: i64) -> String {
    format!("{h} hour{}", if h == 1 { "" } else { "s" })
}

/// A playtime in whole hours, under an hour in whole minutes. Rounded down: 99.9 hours are not "100 hours" while the
/// item is still locked.
fn long(seconds: i64) -> String {
    let s = seconds.max(0);
    match s / 60 {
        m @ 1..=59 => format!("{m} minute{}", if m == 1 { "" } else { "s" }),
        m => hours(m / 60),
    }
}

fn day((month, day): (u32, u32)) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let m = MONTHS[(month.clamp(1, 12) - 1) as usize];
    format!("{day} {m}")
}

/// The items whose rule holds now and that are not in `earned` yet, by [`Rule::key`]. `there(row, choice)` says
/// whether the pack has the item (and whether it can be locked at all: a row's usual choice cannot). `rules` is
/// [`RULES`]; the host's tests give their own, about items that are in the pack today.
pub fn newly(
    rules: &[Rule],
    f: &Facts,
    earned: &BTreeSet<String>,
    there: impl Fn(&str, &str) -> bool,
) -> Vec<String> {
    rules
        .iter()
        .filter(|r| there(r.row, r.choice) && r.need.holds(f))
        .map(Rule::key)
        .filter(|k| !earned.contains(k))
        .collect()
}

/// The items that are locked now, in the order of the rules. What is in `earned` never is, whatever the facts say.
pub fn locks(
    rules: &[Rule],
    f: &Facts,
    earned: &BTreeSet<String>,
    there: impl Fn(&str, &str) -> bool,
) -> Vec<Lock> {
    rules
        .iter()
        .filter(|r| there(r.row, r.choice) && !earned.contains(&r.key()) && !r.need.holds(f))
        .map(|r| Lock {
            row: r.row.into(),
            choice: r.choice.into(),
            words: r.need.words(f),
        })
        .collect()
}

// ---- the file

/// The file's name, beside `look.toml`.
pub const FILE: &str = "earned.toml";
/// more than this of the file is not read
const LARGEST: u64 = 64 * 1024;

/// The names in the file's text. No TOML is needed for that, so what is left of a damaged file still counts: every
/// `word=word` in it is a name. Names no rule knows are kept (a newer Foyer may have written them).
pub fn parse(t: &str) -> BTreeSet<String> {
    t.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '=' | '_' | '-')))
        .filter(|w| {
            w.len() <= 80
                && w.split_once('=')
                    .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && !b.contains('='))
        })
        .map(str::to_owned)
        .collect()
}

fn text(earned: &BTreeSet<String>) -> String {
    let mut t = String::from(
        "# What was earned for the avatar: it stays earned. Foyer adds to this file and takes nothing out.\nearned = [\n",
    );
    for k in earned {
        t.push_str(&format!("  \"{k}\",\n"));
    }
    t.push_str("]\n");
    t
}

/// What was earned so far. No file is nothing earned; a damaged one is what can still be read of it.
///
/// # Errors
/// The file is there and cannot be read.
pub fn load(dir: &Path) -> std::io::Result<BTreeSet<String>> {
    let f = match std::fs::File::open(dir.join(FILE)) {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(e) => return Err(e),
    };
    let mut raw = vec![];
    f.take(LARGEST).read_to_end(&mut raw)?;
    Ok(parse(&String::from_utf8_lossy(&raw)))
}

/// Adds names to the file and says whether it had to be written. The file is read again first, so two that are kept
/// at the same time do not lose each other, and it is replaced in one step.
///
/// # Errors
/// The file is there and cannot be read (then it is left as it is), or it cannot be written.
pub fn keep(dir: &Path, new: &[String]) -> std::io::Result<bool> {
    write(dir, new, false)
}

/// [`keep`], and the file is there afterwards though nothing was earned yet: from then on what is earned is news.
///
/// # Errors
/// As [`keep`].
pub fn begin(dir: &Path, new: &[String]) -> std::io::Result<bool> {
    write(dir, new, true)
}

fn write(dir: &Path, new: &[String], begin: bool) -> std::io::Result<bool> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut all = load(dir)?;
    let had = all.len();
    all.extend(new.iter().cloned());
    if all.len() == had && !(begin && !dir.join(FILE).exists()) {
        return Ok(false);
    }
    std::fs::create_dir_all(dir)?;
    let part = dir.join(".earned.toml.new");
    let done = (|| {
        // a leftover of a crash, or a link that somebody has laid there: taken away, never written through
        let _ = std::fs::remove_file(&part);
        let mut f = std::fs::File::create_new(&part)?;
        f.write_all(text(&all).as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&part, dir.join(FILE))
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    done.map(|()| true)
}

#[cfg(test)]
#[path = "avatar_unlocks_tests.rs"]
mod tests;
