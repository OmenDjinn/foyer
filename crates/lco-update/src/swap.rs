//! Exchanging the installed files for those of a set, so that it can stop at any moment (docs/updates.md, "Sets, and the
//! swap"). SPDX-License-Identifier: GPL-3.0-only

use crate::index::FORMAT;
use crate::place::{PROGRAM, Places};
use crate::set::{self, Set};
use crate::{flush, sums};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Result;
use std::path::{Path, PathBuf};

/// The files that wait beside their places.
const WAITS: &str = ".lco-swap-";

/// The install manifest of `scripts/install.sh`: `sha256  /path` lines. An AppImage has none: for it the text is what
/// [`looks`] says about the file.
#[derive(Debug, Clone, Default)]
pub struct Manifest {
    pub text: String,
    lines: BTreeMap<PathBuf, String>,
}

impl Manifest {
    pub fn read(p: &Places) -> Manifest {
        match &p.image {
            Some(i) => {
                let text = looks(&i.file).unwrap_or_default();
                Manifest {
                    lines: BTreeMap::from([(i.file.clone(), text.clone())]),
                    text,
                }
            }
            None => Manifest::new(std::fs::read_to_string(p.manifest()).unwrap_or_default()),
        }
    }

    pub fn new(text: String) -> Manifest {
        let lines = text
            .lines()
            .filter_map(|l| l.split_once("  "))
            .map(|(sum, path)| (PathBuf::from(path), sum.to_string()))
            .collect();
        Manifest { text, lines }
    }

    pub fn paths(&self) -> impl Iterator<Item = &Path> {
        self.lines.keys().map(PathBuf::as_path)
    }

    /// The checksum a file had when it was installed.
    pub fn sum(&self, file: &Path) -> Option<&str> {
        self.lines.get(file).map(String::as_str)
    }

    /// What tells this installation from another one.
    pub fn id(&self) -> String {
        sums::of(self.text.as_bytes())
    }
}

/// What tells an AppImage from another one, the same for a copy of it and wherever it is moved to: its size and time. That
/// takes no reading of 180 MB at every start. No finer than two seconds: that is how exact FAT is.
fn looks(file: &Path) -> Result<String> {
    let m = std::fs::metadata(file)?;
    let time = m.modified()?.duration_since(std::time::UNIX_EPOCH);
    let time = time.map_or(0, |t| t.as_secs() / 2);
    Ok(format!("{} bytes, {time}", m.len()))
}

/// `swap.json`: a swap that runs, or was stopped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journal {
    format: u32,
    /// the set that goes in
    pub to: String,
    /// the set of what was there before
    pub from: String,
    /// `to` is the version of before: a way back
    pub back: bool,
    /// the ids of the install manifest before and after: with any other one, somebody installed something since
    before: String,
    after: String,
    /// the copies are made and flushed, files are being exchanged
    moving: bool,
    /// it went wrong: `from` goes in again
    undo: bool,
    /// files that are the user's and were in the way, now in `updates/changed`
    #[serde(default)]
    pub changed: usize,
    /// starts that ended while they tried to finish it
    #[serde(default)]
    tries: u32,
}

/// A swap is left alone after so many starts that ended in the middle of it.
const TRIES: u32 = 5;

fn journal(p: &Places) -> PathBuf {
    p.updates().join("swap.json")
}

impl Journal {
    fn write(&self, p: &Places) -> Result<()> {
        step()?;
        let text = serde_json::to_vec(self).map_err(std::io::Error::other)?;
        flush::write(&journal(p), &text)
    }

    fn read(p: &Places) -> Option<Journal> {
        let text = std::fs::read(journal(p)).ok()?;
        match serde_json::from_slice::<Journal>(&text) {
            Ok(j) if j.format == FORMAT => Some(j),
            other => {
                // it is written whole or not at all; nobody can act on another one
                tracing::error!("updates: swap.json cannot be read: {other:?}");
                None
            }
        }
    }
}

/// How a swap ended that did not end well.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// nothing was changed
    Nothing(String),
    /// what was there before is there again
    PutBack(String),
    /// some files are of one version, some of the other; the next start tries again
    Stuck(String),
}

/// What a start found of a swap that was stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// nothing had been changed
    Nothing,
    /// it is finished: `to` is in. With the id of the install manifest
    Done(Journal, String),
    /// `from` is in again
    PutBack(Journal, String),
    Stuck(String),
}

/// Exchange the installed files for those of `to`. `from` is the set of what is installed now, `changed` the number of
/// files in it that are the user's. Gives the id of the new install manifest. The journal stays until [`forget`]: first the
/// caller writes down what is installed.
pub fn run(
    p: &Places,
    to: &Set,
    from: &Set,
    back: bool,
    changed: usize,
) -> std::result::Result<(Journal, String), Fault> {
    let mut j = Journal {
        format: FORMAT,
        to: to.id.clone(),
        from: from.id.clone(),
        back,
        before: Manifest::read(p).id(),
        after: String::new(),
        moving: false,
        undo: false,
        changed,
        tries: 0,
    };
    let ready = j.write(p).and_then(|()| stage(p, to, from)).and_then(|s| {
        j.moving = true;
        j.after = sums::of(s.manifest.as_bytes());
        j.write(p).map(|()| s)
    });
    let staged = match ready {
        Ok(s) => s,
        Err(e) => {
            clean(p, [to, from]);
            forget(p);
            return Err(Fault::Nothing(e.to_string()));
        }
    };
    let why = match exchange(p, staged, back) {
        Ok(id) => {
            clean(p, [to, from]);
            return Ok((j, id));
        }
        Err(e) => e.to_string(),
    };
    tracing::error!("updates: the swap failed, putting everything back: {why}");
    j.undo = true;
    // when this cannot be written and the program is stopped now, the next start goes forward instead: whole as well
    let _ = j.write(p);
    match put(p, &mut j, from, to) {
        Ok(_) => {
            clean(p, [to, from]);
            Err(Fault::PutBack(why))
        }
        Err(e) => Err(Fault::Stuck(format!("{why}; {e}"))),
    }
}

/// Does a swap that was stopped still wait to be finished?
pub fn waits(p: &Places) -> bool {
    journal(p).exists()
}

/// Finish a swap that was stopped. `None`: there is none. `asked`: somebody wants it, however often it went wrong.
pub fn recover(p: &Places, asked: bool) -> Option<Found> {
    if !journal(p).exists() {
        return None;
    }
    let Some(mut j) = Journal::read(p) else {
        forget(p);
        return None;
    };
    let (to, from) = (Set::open(&p.sets(), &j.to), Set::open(&p.sets(), &j.from));
    let now = Manifest::read(p).id();
    let others = now != j.before && now != j.after;
    if !j.moving || others {
        if others {
            tracing::warn!("updates: another build was installed over a swap that was stopped");
            if let (Ok(to), Ok(from)) = (&to, &from) {
                drop_unlisted(p, to, from);
            }
        }
        clean(p, to.iter().chain(&from));
        forget(p);
        return Some(Found::Nothing);
    }
    if j.tries >= TRIES && !asked {
        return Some(Found::Stuck("it was tried too often".into()));
    }
    j.tries += 1;
    let _ = j.write(p);
    tracing::warn!("updates: finishing a swap that was stopped");
    let whole = |s: &std::result::Result<Set, String>| match s {
        Ok(s) => s.check(),
        Err(e) => Err(e.clone()),
    };
    if !j.undo
        && let Err(e) = whole(&to)
    {
        tracing::error!("updates: {e}: putting everything back");
        j.undo = true;
    }
    let (goal, other) = if j.undo { (&from, &to) } else { (&to, &from) };
    let done = whole(goal).and_then(|()| {
        let goal = goal.as_ref().map_err(Clone::clone)?;
        put(p, &mut j, goal, other.as_ref().unwrap_or(goal)).map_err(|e| e.to_string())
    });
    match done {
        Ok(id) => {
            clean(p, to.iter().chain(&from));
            Some(if j.undo {
                Found::PutBack(j, id)
            } else {
                Found::Done(j, id)
            })
        }
        Err(e) => {
            // it can go better next time: a folder can be written again, there is room again
            j.tries -= 1;
            let _ = j.write(p);
            Some(Found::Stuck(e))
        }
    }
}

/// Put `goal` in, however much of it is in already. Gives the id of the install manifest it leaves.
fn put(p: &Places, j: &mut Journal, goal: &Set, other: &Set) -> Result<String> {
    let s = stage(p, goal, other)?;
    let id = sums::of(s.manifest.as_bytes());
    // one the journal does not know would be taken for somebody else's: a file that is not ours is gone since, or a
    // program of the other version stays
    if id != j.before && id != j.after {
        j.after = id;
        j.write(p)?;
    }
    exchange(p, s, j.back || j.undo)
}

/// The swap is over and written down.
pub fn forget(p: &Places) {
    let f = journal(p);
    if let Err(e) = std::fs::remove_file(&f)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        tracing::error!("updates: {}: {e}", f.display());
    }
}

/// What is ready to be exchanged.
struct Staged {
    /// the copy beside its place, and the place
    moves: Vec<(PathBuf, PathBuf)>,
    program: Option<(PathBuf, PathBuf)>,
    gone: Vec<PathBuf>,
    manifest: String,
    /// one folder of each filesystem that is written to
    disks: Vec<PathBuf>,
}

/// Put a copy of every file of `set` that differs beside its place. `other` is the set that goes out: what only it has
/// goes too.
fn stage(p: &Places, set: &Set, other: &Set) -> Result<Staged> {
    let refused = |rel: &str| std::io::Error::other(format!("{rel} is not Foyer's"));
    let (mut moves, mut program) = (vec![], None);
    let mut places = BTreeSet::new();
    let mut disks: BTreeMap<u64, PathBuf> = BTreeMap::new();
    let mut disk = |dir: &Path| -> Result<()> {
        use std::os::unix::fs::MetadataExt;
        let dev = std::fs::metadata(dir)?.dev();
        disks.entry(dev).or_insert_with(|| dir.to_path_buf());
        Ok(())
    };
    for (n, (rel, e)) in set.list.files.iter().enumerate() {
        let at = p.target(rel).ok_or_else(|| refused(rel))?;
        places.insert(at.clone());
        if set::is(&at, e) {
            continue;
        }
        step()?;
        if let Some(l) = p.link_on_the_way(&at) {
            return Err(std::io::Error::other(format!("{} is a link", l.display())));
        }
        let dir = at.parent().ok_or_else(|| refused(rel))?;
        std::fs::create_dir_all(dir)?;
        disk(dir)?;
        let waits = dir.join(format!("{WAITS}{n}"));
        set::copy(&set.file(rel), &waits, rel)?;
        if rel == PROGRAM {
            program = Some((waits, at));
        } else {
            moves.push((waits, at));
        }
    }
    // what is no longer shipped. Never a program: Steam's launch options go on naming it
    let old = Manifest::read(p);
    let theirs = old
        .lines
        .iter()
        .filter_map(|(f, sum)| Some((p.rel_of(f)?, sum.as_str())))
        .chain(
            other
                .list
                .files
                .iter()
                .map(|(rel, e)| (rel.clone(), e.sha256.as_str())),
        );
    // an extension that a new version no longer brings stays as it is: somebody may use it
    let brings: BTreeSet<&str> = set.list.files.keys().filter_map(|r| extension(r)).collect();
    let left_alone = |rel: &str| {
        set.list.manifest.is_none() && extension(rel).is_some_and(|e| !brings.contains(e))
    };
    let mut gone = BTreeSet::new();
    for (rel, sum) in theirs {
        let at = p.target(&rel).ok_or_else(|| refused(&rel))?;
        if rel.starts_with("share/")
            && !left_alone(&rel)
            && !places.contains(&at)
            && p.link_on_the_way(&at).is_none()
            && std::fs::symlink_metadata(&at).is_ok_and(|m| m.is_file())
            && sums::of_file(&at, None).is_ok_and(|(s, _)| s == sum)
        {
            gone.insert(at);
        }
    }
    let manifest = match &p.image {
        Some(_) => looks(&set.program())?,
        None => manifest_after(p, set, other, &old, &gone),
    };
    disk(&p.updates())?;
    let disks: Vec<PathBuf> = disks.into_values().collect();
    for d in &disks {
        step()?;
        flush::filesystem(d)?;
    }
    Ok(Staged {
        moves,
        program,
        gone: gone.into_iter().collect(),
        manifest,
        disks,
    })
}

/// The folder of the shipped extension this file belongs to.
fn extension(rel: &str) -> Option<&str> {
    let (id, _) = rel
        .strip_prefix("share/lutris-console/shipped-extensions/")?
        .split_once('/')?;
    Some(id)
}

/// The install manifest once `set` is in: `old` is the one that is there, `other` the set that goes out, `gone` what goes
/// with it.
fn manifest_after(
    p: &Places,
    set: &Set,
    other: &Set,
    old: &Manifest,
    gone: &BTreeSet<PathBuf>,
) -> String {
    let line = |sum: &str, f: &Path| format!("{sum}  {}\n", f.display());
    if let Some(was) = &set.list.manifest {
        // as it was, and the programs that only the other version has: they stay, and what is there has to be listed, else
        // the next `scripts/install.sh` takes it for somebody else's
        let listed = Manifest::new(was.clone());
        let stay = other.list.files.iter().filter_map(|(rel, e)| {
            let at = p.target(rel).filter(|at| {
                !rel.starts_with("share/")
                    && !set.list.files.contains_key(rel)
                    && listed.sum(at).is_none()
                    && set::is(at, e)
            })?;
            Some(line(&e.sha256, &at))
        });
        return std::iter::once(was.clone()).chain(stay).collect();
    }
    let own: Vec<_> = (set.list.files.iter())
        .filter_map(|(rel, e)| Some((p.target(rel)?, e.sha256.as_str())))
        .collect();
    let mut l: BTreeMap<&Path, &str> = (old.lines.iter())
        .filter(|(f, _)| f.exists() && !gone.contains(*f))
        .map(|(f, sum)| (f.as_path(), sum.as_str()))
        .collect();
    l.extend(own.iter().map(|(f, sum)| (f.as_path(), *sum)));
    l.iter().map(|(f, sum)| line(sum, f)).collect()
}

/// Rename every copy over its file. The program goes last, or first on a way back: whatever stops this, the program that
/// is there then is one that is known to run.
fn exchange(p: &Places, s: Staged, back: bool) -> Result<String> {
    let program = || match &s.program {
        Some((waits, at)) => step().and_then(|()| std::fs::rename(waits, at)),
        None => Ok(()),
    };
    if back {
        program()?;
    }
    for (waits, at) in &s.moves {
        step()?;
        std::fs::rename(waits, at)?;
    }
    for f in &s.gone {
        step()?;
        std::fs::remove_file(f)?;
        drop_empty(p, f.parent());
    }
    step()?;
    if p.image.is_none() {
        flush::write(&p.manifest(), s.manifest.as_bytes())?;
    }
    if !back {
        program()?;
    }
    for d in &s.disks {
        step()?;
        flush::filesystem(d)?;
    }
    Ok(match p.image {
        // whatever the filesystem made of its time
        Some(_) => Manifest::read(p).id(),
        None => sums::of(s.manifest.as_bytes()),
    })
}

/// Remove this folder of ours and those above it, as long as they are empty.
fn drop_empty(p: &Places, mut dir: Option<&Path>) {
    let ours = [p.data.join("lutris-console"), p.lib.clone()];
    let inside = |d: &Path| ours.iter().any(|o| d.starts_with(o) && d != o);
    while let Some(d) = dir.filter(|d| inside(d)) {
        // not empty: refused by the kernel
        if std::fs::remove_dir(d).is_err() {
            break;
        }
        dir = d.parent();
    }
}

/// Another build was put in over a swap that was stopped: what that swap had put in already and this build does not have.
fn drop_unlisted(p: &Places, to: &Set, from: &Set) {
    let now = Manifest::read(p);
    // a manifest nobody can read lists nothing, and then all of Foyer would look unlisted
    if now.sum(&p.program()).is_none() {
        return;
    }
    for (rel, e) in &to.list.files {
        if let Some(at) = p.target(rel)
            // what lay there before the swap is not from it
            && from.list.files.get(rel) != Some(e)
            && now.sum(&at).is_none()
            && p.link_on_the_way(&at).is_none()
            && set::is(&at, e)
        {
            let _ = std::fs::remove_file(&at);
        }
    }
}

/// Remove the copies that still wait in the folders of these sets, and folders that were made only for them.
fn clean<'a>(p: &Places, sets: impl IntoIterator<Item = &'a Set>) {
    let dirs: BTreeSet<PathBuf> = sets
        .into_iter()
        .flat_map(|s| s.list.files.keys())
        .filter_map(|rel| Some(p.target(rel)?.parent()?.to_path_buf()))
        .collect();
    for d in dirs {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            if e.file_name()
                .as_encoded_bytes()
                .starts_with(WAITS.as_bytes())
            {
                let _ = std::fs::remove_file(e.path());
            }
        }
        drop_empty(p, Some(&d));
    }
}

/// Before everything that changes something: the tests stop a swap here, or make it fail.
#[cfg(not(test))]
fn step() -> Result<()> {
    Ok(())
}

#[cfg(test)]
use tests::step;

#[cfg(test)]
#[path = "swap_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "fuzz_tests.rs"]
mod fuzz;

#[cfg(test)]
#[path = "image_tests.rs"]
mod image;
