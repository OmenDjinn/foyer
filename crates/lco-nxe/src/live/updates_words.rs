//! The rows and the words of the Settings page "updates", of its questions and its notices, made from what the updater
//! knows (docs/updates.md). No window, no files and no clock here, so the tests can go through every case.
//! SPDX-License-Identifier: GPL-3.0-only

use lco_core::captures::{day_text, when_text};
use lco_core::downloads::size_text;
use lco_update::Version;
use lco_update::fetch::{Source, Trouble};
use lco_update::index::{Index, newer};
use lco_update::place::Kind;
use lco_update::state::{Say, State, Why};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The ids of the page's rows. A row is named after what a press of it does.
pub const LOOK: &str = "updates-look";
pub const GET: &str = "updates-get";
pub const STOP: &str = "updates-stop";
pub const RESTART: &str = "updates-restart";
pub const NEWS: &str = "updates-news";
pub const BACK: &str = "updates-back";
/// It only tells something: a press does nothing. Not a greyed row, whose text can hardly be read.
pub const NOW: &str = "updates-now";

const CLOSE_GAME: &str = "Close the game first.";

/// What runs beside the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Busy {
    No,
    Looking,
    /// so many bytes are there
    Fetching(u64),
    Checking,
}

/// What went wrong last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wrong {
    /// a download, not a look
    pub get: bool,
    pub why: Trouble,
    /// so many bytes were there
    pub there: u64,
}

/// What lies where the program that runs was started from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Itself,
    /// somebody installed another one
    Another,
    /// nothing: it was moved, and a restart finds it
    Moved,
    /// nothing that could be started, and it is nowhere else
    Gone,
}

/// What the page is made from.
pub struct View<'a> {
    pub kind: Kind,
    pub here: &'a Version,
    /// when the installed program was put there
    pub since: Option<SystemTime>,
    pub state: &'a State,
    pub busy: Busy,
    pub wrong: Option<&'a Wrong>,
    /// a game runs or starts
    pub game: bool,
    pub place: Place,
    /// an exchange of the files was stopped and waits to be finished
    pub half: bool,
    pub now: SystemTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: &'static str,
    pub label: String,
    pub help: String,
    /// it can be pressed
    pub on: bool,
}

fn row(id: &'static str, label: impl Into<String>, help: impl Into<String>) -> Row {
    Row {
        id,
        label: label.into(),
        help: help.into(),
        on: true,
    }
}

fn looking() -> Row {
    row(NOW, "Checking for updates...", "")
}

/// One that ends the console: not while a game runs.
fn leaves(game: bool, r: Row) -> Row {
    if game {
        Row {
            help: CLOSE_GAME.into(),
            on: false,
            ..r
        }
    } else {
        r
    }
}

fn time(secs: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(secs)
}

/// How far a download is, 0 to 100.
pub fn percent(there: u64, size: u64) -> u64 {
    there.saturating_mul(100) / size.max(1)
}

impl View<'_> {
    /// What stands behind "Foyer" in the list of all that has updates of its own.
    pub fn summary(&self) -> String {
        match self.busy {
            Busy::Looking => return "Checking...".into(),
            Busy::Fetching(_) => return "Downloading".into(),
            Busy::Checking => return "Checking the download".into(),
            Busy::No => {}
        }
        if self.state.next.is_some() {
            return "Restart to update".into();
        }
        match self.state.offer(self.here).filter(|_| self.kind.updates()) {
            Some(i) => format!("{} is available", i.version),
            None => self.here.to_string(),
        }
    }

    /// The page's buttons, from the top.
    pub fn rows(&self) -> Vec<Row> {
        let mut l = vec![self.main()];
        if self.kind.updates() {
            l.extend(self.second());
        }
        let kept = l[0].id == BACK;
        if kept {
            l.push(self.look_past());
        }
        if let Some((v, _)) = self.news() {
            l.push(row(NEWS, "What is new", format!("In version {v}.")));
        }
        if !kept {
            l.extend(self.back());
        }
        l
    }

    /// What there is to do now, or how far it is.
    pub fn main(&self) -> Row {
        let s = self.state;
        if self.busy == Busy::Looking && !s.wanted {
            return self.kept().unwrap_or_else(looking);
        }
        if !self.kind.updates() {
            return self.look();
        }
        if self.half {
            return leaves(
                self.game,
                row(
                    RESTART,
                    "Restart now",
                    "Some files could not be exchanged. Foyer tries again when it starts.",
                ),
            );
        }
        let other = match self.place {
            Place::Itself => None,
            Place::Another => {
                Some("Another copy of Foyer was installed while this one runs. It starts then.")
            }
            Place::Moved => {
                Some("The Foyer file was moved. Updates go on where it is now after a restart.")
            }
            Place::Gone => {
                return row(
                    NOW,
                    "No updates now",
                    "The Foyer file was deleted, moved to another disk, or cannot be started. Start Foyer from its file to get updates again.",
                );
            }
        };
        if let Some(why) = other {
            return leaves(self.game, row(RESTART, "Restart now", why));
        }
        let offer = s.offer(self.here);
        let size = offer.and_then(|i| s.package(i)).map_or(0, |p| p.size);
        match self.busy {
            Busy::Fetching(n) => {
                return row(
                    NOW,
                    format!("Downloading {} %", percent(n, size).min(100)),
                    format!(
                        "{} of {}. You can leave this page, Foyer says when it is ready.",
                        size_text(n.min(size)),
                        size_text(size)
                    ),
                );
            }
            Busy::Checking => {
                return row(
                    NOW,
                    "Checking the download...",
                    "Is it whole, and does it run on this PC?",
                );
            }
            Busy::Looking | Busy::No => {}
        }
        if let Some(n) = &s.next {
            return leaves(
                self.game,
                row(
                    RESTART,
                    "Restart now",
                    format!(
                        "{} is ready. It goes in when Foyer starts again, which takes a few seconds.",
                        n.set.version
                    ),
                ),
            );
        }
        let Some(i) = offer else { return self.look() };
        if let Some(w) = self.wrong.filter(|w| w.get || s.wanted) {
            return row(GET, "Try again", self.get_trouble(w, size));
        }
        if s.wanted {
            return if self.game {
                row(
                    NOW,
                    "Waiting for the game to close",
                    "The download goes on after that.",
                )
            } else {
                row(NOW, "Starting the download...", "")
            };
        }
        if let Some(kept) = self.kept() {
            return kept;
        }
        if let Some(f) = s.failed.as_ref().filter(|f| f.version == i.version) {
            let here = self.here;
            return row(
                GET,
                "Try again",
                match f.why {
                    Why::Unfit => {
                        format!("{} does not run on this PC. You keep {here}.", i.version)
                    }
                    Why::Start => self.did_not_start(&i.version),
                    Why::Files => "Foyer could not replace its files. Nothing was changed.".into(),
                },
            );
        }
        row(
            GET,
            format!("Update to {}", i.version),
            format!(
                "Downloads {}. It goes in when Foyer restarts.",
                size_text(size)
            ),
        )
    }

    /// The version that is out is the one from before: it is still here whole, so the first row leads back to it.
    fn kept(&self) -> Option<Row> {
        let s = self.state;
        let i = s.offer(self.here).filter(|_| s.next.is_none())?;
        s.previous.as_ref().filter(|p| p.version == i.version)?;
        let back = self.back()?;
        let failed = s.failed.as_ref().is_some_and(|f| f.version == i.version);
        Some(if failed && back.on {
            Row {
                label: "Try again".into(),
                help: self.did_not_start(&i.version),
                ..back
            }
        } else {
            back
        })
    }

    /// The row below that one: a newer version than the kept one may be out by now.
    fn look_past(&self) -> Row {
        if self.busy == Busy::Looking {
            return looking();
        }
        let help = match (self.wrong.filter(|w| !w.get), &self.state.found) {
            (Some(w), _) => look_trouble(&w.why),
            (None, Some(i)) => format!("{} is the newest version so far.", i.version),
            (None, None) => String::new(),
        };
        row(LOOK, "Check for updates", help)
    }

    fn did_not_start(&self, v: &Version) -> String {
        format!(
            "{v} did not start properly, so Foyer went back to {}.",
            self.here
        )
    }

    fn look(&self) -> Row {
        let help = match (self.wrong.filter(|w| !w.get), &self.state.found) {
            (Some(w), _) => look_trouble(&w.why),
            (None, None) if self.state.looked > 0 => "No version has been published yet.".into(),
            (None, None) => "See if there is a new version of Foyer.".into(),
            (None, Some(i)) if newer(&i.version, self.here) => match self.kind {
                Kind::Home | Kind::Image => {
                    format!("{} is out, but not for this kind of PC.", i.version)
                }
                Kind::Package => format!(
                    "{} is out. Update Foyer with your system's package manager.",
                    i.version
                ),
                Kind::Other => format!(
                    "{} is out. Download it from github.com/OmenDjinn/foyer/releases.",
                    i.version
                ),
            },
            (None, Some(i)) if self.here.cmp_precedence(&i.version).is_gt() => {
                format!("Your copy is newer than the published one, {}.", i.version)
            }
            _ => "Foyer is up to date.".into(),
        };
        row(LOOK, "Check for updates", help)
    }

    /// What else can be done about the version of the first row.
    fn second(&self) -> Option<Row> {
        let s = self.state;
        if self.half || self.place != Place::Itself {
            return None;
        }
        if s.wanted {
            return Some(row(
                STOP,
                "Stop the download",
                "This also deletes the part that is here already.",
            ));
        }
        let (n, i) = (s.next.as_ref()?, s.offer(self.here)?);
        let size = s.package(i)?.size;
        newer(&i.version, &n.set.version).then(|| {
            let help = match self.wrong.filter(|w| w.get) {
                Some(w) => self.get_trouble(w, size),
                None => format!(
                    "It came out in the meantime. The download is {}.",
                    size_text(size)
                ),
            };
            row(GET, format!("Download {} instead", i.version), help)
        })
    }

    /// The version whose notes there are, and these: the one that can be had, else the installed one.
    pub fn news(&self) -> Option<(&Version, &str)> {
        let s = self.state;
        let found = s
            .found
            .as_ref()
            .filter(|i| newer(&i.version, self.here))
            .map(|i| (&i.version, i.notes.as_str()));
        // of the installed one: as they came with it, else as the last look saw them
        let own = (s.about.as_ref())
            .filter(|a| a.version == *self.here)
            .map(|a| (&a.version, a.notes.as_str()));
        let seen = (s.found.as_ref())
            .filter(|i| i.version == *self.here)
            .map(|i| (&i.version, i.notes.as_str()));
        (found.or(own).into_iter().chain(seen)).find(|(_, t)| !t.is_empty())
    }

    /// The way back to the version that is kept.
    fn back(&self) -> Option<Row> {
        let p = (self.state.previous.as_ref())
            .filter(|_| self.kind.updates() && !self.half && self.place == Place::Itself)?;
        Some(leaves(
            self.game,
            row(
                BACK,
                format!("{} {}", self.back_verb(&p.version), p.version),
                "Foyer restarts with the version you had before.",
            ),
        ))
    }

    fn back_verb(&self, v: &Version) -> &'static str {
        if v.cmp_precedence(self.here).is_gt() {
            "Return to"
        } else {
            "Go back to"
        }
    }

    /// The question before the way back: title, text, and the word on the button. `missing`: since when that version would
    /// miss what was changed.
    pub fn back_question(
        &self,
        missing: Option<SystemTime>,
    ) -> Option<(String, String, &'static str)> {
        let p = self.state.previous.as_ref()?;
        // the one that failed here is no version anybody "had"
        let failed = (self.state.failed.as_ref()).is_some_and(|f| f.version == p.version);
        let (title, mut body, button) = if failed {
            (
                format!("Try {} again?", p.version),
                format!(
                    "Foyer restarts with {}. If it does not start properly again, Foyer goes back to {} by itself.",
                    p.version, self.here
                ),
                "Try again",
            )
        } else {
            let verb = self.back_verb(&p.version);
            (
                format!("{verb} {}?", p.version),
                "Foyer restarts with the version you had before.".to_string(),
                verb.trim_end_matches(" to"),
            )
        };
        if let Some(t) = missing {
            body.push_str(&format!(
                "\n\nExtensions, tags and saved filters go back to how they were on {}, because that version cannot read the newer ones.",
                day_text(t, self.now)
            ));
        }
        Some((title, body, button))
    }

    /// What the page tells beside its rows.
    pub fn facts(&self) -> Vec<(&'static str, String)> {
        let s = self.state;
        let with_day = |v: &Version, t: Option<SystemTime>| match t {
            Some(t) => format!("{v}, {}", day_text(t, self.now)),
            None => v.to_string(),
        };
        let own = (s.about.as_ref())
            .filter(|a| a.version == *self.here && a.time > 0)
            .map(|a| time(a.time));
        let mut l = vec![("This version", with_day(self.here, own.or(self.since)))];
        if let Some(i) = &s.found {
            let t = (i.time > 0).then(|| time(i.time));
            l.push(("Newest", with_day(&i.version, t)));
        }
        let looked = match s.looked {
            0 => "not yet".into(),
            t => when_text(time(t), self.now),
        };
        l.push(("Last check", looked));
        l
    }

    pub fn foot(&self) -> &'static str {
        match self.kind {
            Kind::Home | Kind::Image => "Your games, saves and settings are never touched.",
            Kind::Package => "This copy belongs to your system's package manager.",
            Kind::Other => "This copy cannot update itself, it only looks for new versions.",
        }
    }

    fn get_trouble(&self, w: &Wrong, size: u64) -> String {
        match &w.why {
            Trouble::Broken(_) | Trouble::Disk(_) if !w.get => look_trouble(&w.why),
            Trouble::Offline | Trouble::Cut if w.there > 0 => format!(
                "The connection was lost at {} %. The download goes on by itself.",
                percent(w.there, size).min(100)
            ),
            Trouble::Offline | Trouble::Cut => "No connection. Foyer tries again by itself.".into(),
            Trouble::Status(n) => {
                format!("The server answered with error {n}. Foyer tries again by itself.")
            }
            Trouble::Unsafe => "The connection is not safe, so nothing was downloaded.".into(),
            Trouble::Nothing | Trouble::Gone => "This download is not there any more.".into(),
            Trouble::Broken(_) => "The download was damaged and was thrown away.".into(),
            Trouble::Newer(_) => TOO_OLD.into(),
            Trouble::Disk(_) => "The download could not be written to the disk.".into(),
            Trouble::Room(n) => {
                format!("Not enough room on the disk. {} are needed.", size_text(*n))
            }
            Trouble::Unfit(_) => format!("It does not run on this PC. You keep {}.", self.here),
            Trouble::Unused(e) => format!("Nothing was changed: {e}."),
            Trouble::Stopped => String::new(),
        }
    }
}

const TOO_OLD: &str =
    "This Foyer is too old to read the list of versions. Install the new one by hand.";

fn look_trouble(t: &Trouble) -> String {
    match t {
        Trouble::Status(n) => {
            format!("Could not check for a new version. The server answered with error {n}.")
        }
        Trouble::Unsafe => "Could not check for a new version. The connection is not safe.".into(),
        Trouble::Newer(_) => TOO_OLD.into(),
        Trouble::Broken(_) | Trouble::Disk(_) => "The list of versions could not be read.".into(),
        _ => "Could not check for a new version. Check the connection.".into(),
    }
}

/// Where the versions come from: the server, or the end of the folder's path (the page has one line for it).
pub fn comes_from(s: &Source) -> String {
    let Source::Folder(p) = s else {
        return s.label();
    };
    match p.ancestors().nth(2).filter(|top| top.parent().is_some()) {
        Some(top) => format!("…/{}", p.strip_prefix(top).unwrap_or(p).display()),
        None => s.label(),
    }
}

/// The question once a new version is out: title and text. `size`: that of the download.
pub fn question(i: &Index, size: u64, here: &Version) -> (String, String) {
    let mut body = format!(
        "Version {} is out. You have {here}. The download is {}, and it goes in when Foyer restarts.",
        i.version,
        size_text(size)
    );
    if !i.notes.is_empty() {
        body.push_str("\n\nWhat is new:\n");
        body.push_str(&i.notes);
    }
    ("Update Foyer?".into(), body)
}

pub fn ready(v: &Version) -> String {
    format!("Foyer {v} is ready. It goes in at the next start.")
}

pub fn not_fetched(v: &Version) -> String {
    format!("Foyer {v} was not downloaded. See Settings, Updates.")
}

/// How something is said: in passing, or so that it stays until it is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    Notice(String),
    Dialog { title: String, body: String },
}

/// `kept`: the folder of the files somebody had changed, as the pages write it.
pub fn said(s: &Say, kept: &str) -> Said {
    match s {
        Say::Updated {
            version,
            changed: 0,
        } => Said::Notice(format!("Foyer is now {version}.")),
        // these are files of Foyer's own that somebody edited: whoever did that has to know where they went
        Say::Updated { version, changed } => Said::Dialog {
            title: format!("Foyer is now {version}"),
            body: format!(
                "Files of Foyer that were changed by hand: {changed}. The changed ones are kept in {kept}."
            ),
        },
        Say::Back { version } => Said::Notice(format!("Foyer is back on {version}.")),
        Say::Undone { version, back } => Said::Dialog {
            title: "Update undone".into(),
            body: format!(
                "Foyer {version} did not start properly, so Foyer went back to {back}.\n\nYou can try it again in Settings, Updates."
            ),
        },
        Say::NotIn { version } => Said::Dialog {
            title: "Not updated".into(),
            body: format!("Foyer {version} could not be put in place. Nothing was changed."),
        },
        Say::Stuck => Said::Dialog {
            title: "The update is not finished".into(),
            body: "Some of Foyer's files could not be exchanged. Foyer tries again when it starts.\n\nIf this stays, install Foyer again by hand.".into(),
        },
    }
}

/// The news of a large version, for the test pictures.
pub const SAMPLE_PAGE: &str = include_str!("updates_sample.md");

/// The made-up version of the test pictures.
pub fn sample() -> Index {
    Index {
        format: lco_update::index::FORMAT,
        version: Version::new(0, 2, 0),
        time: 1_795_100_000,
        notes: "- Foyer updates itself.\n- Steam takes less memory while no game runs.\n- The captures page shows clips of all games.".into(),
        db: lco_state::db::LATEST,
        files: std::iter::once((
            lco_update::index::HOME.to_string(),
            lco_update::index::Package {
                url: "Foyer-0.2.0-x86_64.zip".into(),
                size: 97 << 20,
                unpacked: 210 << 20,
                sha256: "0".repeat(64),
            },
        ))
        .collect(),
    }
}

#[cfg(test)]
#[path = "updates_words_tests.rs"]
mod tests;
