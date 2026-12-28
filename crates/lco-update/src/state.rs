//! What is remembered from one start to the next: `state.json` in [`Places::updates`]. SPDX-License-Identifier: GPL-3.0-only

use crate::flush;
use crate::index::{FORMAT, Index, Package, as_text, as_text_or_none, newer};
use crate::place::{Image, Places};
use crate::set::Set;
use crate::swap::{Journal, Manifest};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The time between two looks, and after one that failed.
pub const DAY: u64 = 24 * 3600;
pub const AGAIN: u64 = 15 * 60;
/// A download that begins later than this after the look reads the index anew: it may name another package by now.
const FRESH: u64 = 3600;
/// So long what is kept for an AppImage waits when that is gone: it may lie on a stick, or was moved and not started since.
const LEFT: Duration = Duration::from_secs(30 * DAY);

const FILE: &str = "state.json";
/// Beside it, empty: since when its AppImage has been missed.
const MISSED: &str = "missed";

/// A version that is kept as a set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    pub id: String,
    #[serde(with = "as_text")]
    pub version: Version,
    /// the schema of `state.db` it writes
    pub db: i64,
    /// when it was made, or put in by hand
    pub time: u64,
}

impl Named {
    pub fn of(s: &Set) -> Named {
        Named {
            id: s.id.clone(),
            version: s.list.version.clone(),
            db: s.list.db,
            time: s.list.time,
        }
    }
}

/// What goes in at the next start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Next {
    pub set: Named,
    /// the version of before
    pub back: bool,
    /// a way back that nobody asked for: the trial failed
    #[serde(default)]
    pub failed: bool,
    /// starts that began to put it in
    #[serde(default)]
    pub tries: u32,
}

impl Next {
    pub fn update(set: Named) -> Next {
        Next {
            set,
            back: false,
            failed: false,
            tries: 0,
        }
    }

    pub fn back(set: Named) -> Next {
        Next {
            back: true,
            ..Next::update(set)
        }
    }
}

/// The installed version is new and has not proved itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trial {
    #[serde(with = "as_text")]
    pub version: Version,
    /// starts that began and have not ended well
    pub starts: u32,
    /// the kernel's id of the PC's start in which the last of them began
    pub boot: String,
    /// files the user had changed, now in `updates/changed`
    #[serde(default)]
    pub changed: usize,
}

/// About the installed version, when it came with an update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct About {
    #[serde(with = "as_text")]
    pub version: Version,
    pub time: u64,
    pub notes: String,
    /// the schema of `state.db` it writes
    pub db: i64,
}

/// A version that is not fetched or put in again by itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Failed {
    #[serde(with = "as_text")]
    pub version: Version,
    pub why: Why,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    /// its program does not run on this PC
    Unfit,
    /// it was in and did not start
    Start,
    /// the files could not be exchanged
    Files,
}

/// Something the console tells once, at the first good moment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Say {
    /// the update is in, and it runs
    Updated { version: String, changed: usize },
    /// the version of before is in again, as asked
    Back { version: String },
    /// `version` did not start: `back` is in again
    Undone { version: String, back: String },
    /// it could not be put in, nothing was changed
    NotIn { version: String },
    /// some files are of one version, some of another
    Stuck,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub format: u32,
    /// this copy is an AppImage, so that is what it takes of a release. [`Store::open`] knows it, it is not written down
    #[serde(skip)]
    pub image: bool,
    /// the path of that AppImage, for [`follow`]
    pub file: String,
    /// the install manifest that what waits, the version before, the trial and `about` belong to
    pub installed: String,
    pub about: Option<About>,
    pub next: Option<Next>,
    pub previous: Option<Named>,
    pub trial: Option<Trial>,
    /// the address the looks and what they found belong to, as the settings have it
    pub from: String,
    /// the last good look and the last one at all, unix seconds
    pub looked: u64,
    pub tried: u64,
    /// what the last good look saw (also when it is not newer)
    pub found: Option<Index>,
    /// `found` is to be fetched
    pub wanted: bool,
    /// this version and older ones are not asked about (again)
    #[serde(with = "as_text_or_none")]
    pub quiet: Option<Version>,
    pub failed: Option<Failed>,
    /// a way back has just been made: the database may be a newer one's
    pub stepped: bool,
    pub say: Option<Say>,
}

/// What can begin beside the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    /// read the index
    Look,
    /// get the version it names ready
    Get,
}

/// Is `t` so long ago? A clock that went back must not stop anything.
fn past(t: u64, most: u64, now: u64) -> bool {
    t > now || now - t >= most
}

impl State {
    /// Is it time for a look?
    pub fn due(&self, now: u64) -> bool {
        past(self.looked, DAY, now) && past(self.tried, AGAIN, now)
    }

    /// What should begin now, when nothing runs. `looks`: the daily look is on. `rests`: the download has just failed.
    pub fn work(&self, here: &Version, looks: bool, rests: bool, now: u64) -> Option<Work> {
        if self.wanted && self.offer(here).is_some() {
            let stale = past(self.looked, FRESH, now);
            return (!rests).then_some(if stale { Work::Look } else { Work::Get });
        }
        (looks && self.due(now)).then_some(Work::Look)
    }

    /// The address of the settings. With another one than before nothing is known yet; then this gives `true`.
    pub fn looks_at(&mut self, from: &str) -> bool {
        let new = self.from != from;
        if new {
            self.from = from.into();
            (self.looked, self.tried) = (0, 0);
            self.found = None;
            self.wanted = false;
        }
        new
    }

    /// A look came back: with the newest version, or with the word that there is none.
    pub fn seen(&mut self, found: Option<Index>, here: &Version, now: u64) {
        self.looked = now;
        self.tried = now;
        self.found = found;
        self.wanted &= self.offer(here).is_some();
    }

    /// The version that can be had, for somebody who has `here`.
    pub fn offer(&self, here: &Version) -> Option<&Index> {
        self.found
            .as_ref()
            .filter(|i| newer(&i.version, here) && self.package(i).is_some())
    }

    /// What this copy takes of a release.
    pub fn package<'a>(&self, i: &'a Index) -> Option<&'a Package> {
        i.package(self.image)
    }

    /// The version to ask about: not one that was answered, is on its way, or did not work here. `by_hand`: when the
    /// installed copy was put in by hand; one from after the release may be the newer one, whatever its number says.
    pub fn ask(&self, here: &Version, by_hand: Option<u64>) -> Option<&Index> {
        self.offer(here).filter(|i| {
            (self.quiet.as_ref()).is_none_or(|q| i.version.cmp_precedence(q).is_gt())
                && !self.wanted
                && self.next.is_none()
                && self.failed.as_ref().is_none_or(|f| f.version != i.version)
                && by_hand.is_none_or(|t| t < i.time)
        })
    }

    /// The trial did not end, and nothing was shown to be wrong: the next start is the first one again.
    pub fn trial_open(&mut self) {
        if let Some(t) = &mut self.trial {
            t.starts = 0;
        }
    }

    /// The installed version runs. Gives what is to be said about it.
    pub fn trial_passed(&mut self) -> Option<Say> {
        let t = self.trial.take()?;
        self.failed = None;
        Some(Say::Updated {
            version: t.version.to_string(),
            changed: t.changed,
        })
    }

    /// Somebody else installed something: nothing that was planned or kept fits any more.
    pub(crate) fn others(&mut self, installed: String) {
        *self = State {
            image: self.image,
            file: std::mem::take(&mut self.file),
            installed,
            from: std::mem::take(&mut self.from),
            looked: self.looked,
            tried: self.tried,
            found: self.found.take(),
            quiet: self.quiet.take(),
            say: self.say.take().filter(|s| *s != Say::Stuck),
            ..State::default()
        };
    }

    /// A swap is done. `id`: the install manifest it left.
    pub(crate) fn swapped(&mut self, j: &Journal, id: String, p: &Places) {
        let to = Set::open(&p.sets(), &j.to).ok();
        let from = Set::open(&p.sets(), &j.from).ok();
        let version = |s: &Option<Set>| s.as_ref().map(|s| s.list.version.clone());
        let text = |v: Option<Version>| v.map(|v| v.to_string()).unwrap_or_default();
        self.installed = id;
        self.about = to.as_ref().filter(|s| !s.list.by_hand).map(|s| About {
            version: s.list.version.clone(),
            time: s.list.time,
            notes: s.list.notes.clone(),
            db: s.list.db,
        });
        self.previous = from.as_ref().map(Named::of);
        let n = self.next.take();
        self.wanted = false;
        self.trial = None;
        if j.back {
            self.stepped = true;
            // a newer one may have been asked about already
            self.quiet = self.quiet.take().max(version(&from));
            let failed = n.is_some_and(|n| n.failed);
            self.failed = version(&from).filter(|_| failed).map(|version| Failed {
                version,
                why: Why::Start,
            });
            self.say = Some(if failed {
                Say::Undone {
                    version: text(version(&from)),
                    back: text(version(&to)),
                }
            } else {
                Say::Back {
                    version: text(version(&to)),
                }
            });
        } else {
            self.stepped = false;
            self.say = None;
            self.trial = version(&to).map(|version| Trial {
                version,
                starts: 0,
                boot: String::new(),
                changed: j.changed,
            });
        }
    }

    /// Is the path of its AppImage kept exactly? One that is no text is not.
    fn names_its_file(&self) -> bool {
        !self.file.contains(char::REPLACEMENT_CHARACTER)
    }

    /// Nothing lies where its AppImage was.
    fn is_gone(&self) -> bool {
        self.names_its_file() && matches!(Path::new(&self.file).try_exists(), Ok(false))
    }

    /// What was to go in did not go in; what was there is there.
    pub(crate) fn not_in(&mut self) {
        let Some(n) = self.next.take() else { return };
        self.wanted = false;
        // a way back that cannot be made is not tried at every start
        self.trial = None;
        if !n.back {
            self.failed = Some(Failed {
                version: n.set.version.clone(),
                why: Why::Files,
            });
        }
        self.say = Some(Say::NotIn {
            version: n.set.version.to_string(),
        });
    }
}

/// The state and its file.
#[derive(Debug, Clone)]
pub struct Store {
    pub places: Places,
    pub state: State,
    /// a run that must not write anything of the user's
    dry: bool,
}

/// The state in this folder; `None`: there is none that can be read.
fn read(dir: &Path) -> Option<State> {
    let f = dir.join(FILE);
    match serde_json::from_slice::<State>(&std::fs::read(&f).ok()?) {
        Ok(s) if s.format == FORMAT => Some(s),
        Ok(s) => {
            tracing::warn!("updates: {} has format {}", f.display(), s.format);
            None
        }
        Err(e) => {
            tracing::warn!("updates: {}: {e}", f.display());
            None
        }
    }
}

/// Before anything is read: what is remembered about an AppImage lies under its path.
pub(crate) fn follow(p: &Places) {
    let Some(i) = &p.image else { return };
    // an exchange that was stopped is about what lies here, whatever that is by now
    if !crate::swap::waits(p) {
        take_along(p, i);
    }
    // it runs, so it is not missed any more
    let _ = std::fs::remove_file(p.updates().join(MISSED));
}

/// An AppImage that was moved or got another name keeps its folder, also when it was put in the place of another one; a copy
/// of one that is still there begins with nothing.
fn take_along(p: &Places, i: &Image) {
    let id = |file: &Path| {
        let image = Image {
            file: file.into(),
            ..i.clone()
        };
        let there = Places {
            image: Some(image),
            ..p.clone()
        };
        Manifest::read(&there).id()
    };
    let (ours, here) = (id(&i.file), p.updates());
    // without that file it is what is left of one that was being removed
    if here.join(FILE).exists() && read(&here).is_none_or(|s| s.installed == ours) {
        return;
    }
    let left = |dir: &PathBuf| {
        let s = read(dir).filter(|s| s.installed == ours && s.names_its_file());
        s.is_some_and(|s| id(Path::new(&s.file)) != ours)
    };
    let Some(was) = p.others().into_iter().find(left) else {
        return;
    };
    // what lay here before is gone, and what was kept for it goes with it
    let room = std::fs::remove_dir_all(&here).or_else(not_there);
    match room.and_then(|()| std::fs::rename(&was, &here)) {
        // with the new path
        Ok(()) => drop(Store::open(p).save_now()),
        Err(e) => tracing::warn!("updates: {}: {e}", was.display()),
    }
}

/// Remove what is kept for AppImages that have been gone for long: the drive one lies on may only be unplugged. When it was
/// first missed is the time of a file in its folder. What cannot be read may be a newer version's, and stays.
fn drop_left(p: &Places) {
    for dir in p.others() {
        let Some(s) = read(&dir) else { continue };
        let missed = dir.join(MISSED);
        let since = std::fs::metadata(&missed).and_then(|m| m.modified());
        let done = match since {
            _ if !s.is_gone() => std::fs::remove_file(&missed).or_else(not_there),
            Err(_) => std::fs::write(&missed, ""),
            Ok(t) if t.elapsed().is_ok_and(|e| e > LEFT) => std::fs::remove_dir_all(&dir),
            Ok(_) => Ok(()),
        };
        if let Err(e) = done {
            tracing::warn!("updates: {}: {e}", dir.display());
        }
    }
}

fn not_there(e: std::io::Error) -> std::io::Result<()> {
    if e.kind() == std::io::ErrorKind::NotFound {
        Ok(())
    } else {
        Err(e)
    }
}

impl Store {
    pub fn open(p: &Places) -> Store {
        Store {
            dry: false,
            ..Store::dry(p, read(&p.updates()).unwrap_or_default())
        }
    }

    /// One that is never written (a test run).
    pub fn dry(p: &Places, state: State) -> Store {
        Store {
            places: p.clone(),
            state: State {
                image: p.image.is_some(),
                ..state
            },
            dry: true,
        }
    }

    fn file(&self) -> PathBuf {
        self.places.updates().join(FILE)
    }

    fn text(&mut self) -> std::io::Result<Vec<u8>> {
        self.state.format = FORMAT;
        if let Some(i) = &self.places.image {
            self.state.file = i.file.to_string_lossy().into_owned();
        }
        std::fs::create_dir_all(self.places.updates())?;
        serde_json::to_vec_pretty(&self.state).map_err(std::io::Error::other)
    }

    /// Write it, soon on the disk: for the window, which must not wait for a disk.
    pub fn save(&mut self) {
        if self.dry {
            return;
        }
        let f = self.file();
        let tmp = f.with_extension("json.new");
        let done = self
            .text()
            .and_then(|t| std::fs::write(&tmp, t))
            .and_then(|()| std::fs::rename(&tmp, &f))
            .and_then(|()| std::fs::File::open(&f));
        match done {
            Ok(f) => {
                std::thread::spawn(move || f.sync_all());
            }
            Err(e) => tracing::warn!("updates: {}: {e}", f.display()),
        }
    }

    /// Write it, on the disk when this returns `true`.
    pub fn save_now(&mut self) -> bool {
        if self.dry {
            return true;
        }
        let done = self.text().and_then(|t| flush::write(&self.file(), &t));
        if let Err(e) = &done {
            tracing::error!("updates: {}: {e}", self.file().display());
        }
        done.is_ok()
    }

    /// Before something is planned for the installed version: the plan belongs to this installation. `false`: it is another
    /// one than before, and what was planned for that one is forgotten.
    pub fn bind(&mut self) -> bool {
        if (self.places.image.as_ref()).is_some_and(|i| !i.file.exists()) {
            // it was moved while it runs: what is remembered goes with it at its next start (`follow`)
            return true;
        }
        let id = Manifest::read(&self.places).id();
        let same = self.state.installed == id;
        if !same {
            self.state.others(id);
        }
        same
    }

    /// Remove what nothing names any more: sets and downloads. Not while a swap that was stopped may still need them.
    pub fn prune(&self) {
        if self.dry || crate::swap::waits(&self.places) {
            return;
        }
        let s = &self.state;
        let keep: Vec<&str> = s
            .next
            .iter()
            .map(|n| n.set.id.as_str())
            .chain(s.previous.iter().map(|n| n.id.as_str()))
            .collect();
        crate::set::prune(&self.places.sets(), &keep);
        let part = s
            .found
            .as_ref()
            .filter(|_| s.wanted)
            .and_then(|i| s.package(i))
            .map(|p| format!("{}.part", p.sha256));
        crate::job::drop_parts(&self.places, part.as_deref());
        if self.places.image.is_some() {
            drop_left(&self.places);
        }
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
