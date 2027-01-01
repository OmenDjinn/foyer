//! Backups of the games' saves, made by Ludusavi: its program is asked, one thing after the other, on a thread of its own.
//! Ludusavi's own settings are changed only in ludusavi.rs, when asked to. SPDX-License-Identifier: GPL-3.0-only
use crate::data;
use crate::facts::disk::{Place, Roots, lutris_part, program, steam_number, steam_short};
use crate::facts::text::plain;
use crate::ludusavi::{Cloud, Config as Ludu, Making, More, Root};
pub use crate::save_delete::Which;
use crate::save_finds::{self as finds, Entry};
pub use crate::save_ours::{find_dir, find_program, go_back, go_over, window_open};
use crate::save_rule::{Rule, left_to_cloud, named, platform, word_there};
use crate::{save_delete, save_shelf};
use lco_core::steam_shortcuts;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

const SHORT: Duration = Duration::from_secs(60);
const ONE: Duration = Duration::from_secs(10 * 60);
const ALL: Duration = Duration::from_secs(30 * 60);
/// more than any answer of it
const ANSWER: u64 = 64 << 20;
/// so many of the safety copies of a game are kept
const SAFETY: u32 = 5;

// ---- the settings

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub on: bool,
    /// when a game closes its saves are backed up
    pub after: bool,
    /// "console": a folder of the console's; "ludusavi": where Ludusavi keeps its own; "own": `folder`
    pub place: String,
    pub folder: String,
    /// how many whole backups of a game are kept, and how many small ones after each of them
    pub full: u32,
    pub small: u32,
    pub zip: bool,
    /// how a zip file is packed: none | deflate | bzip2 | zstd, and how hard
    pub compression: String,
    pub level: i32,
    /// Do they go to Ludusavi's cloud too, when they are kept with Ludusavi's own? `None`: as it is set there.
    pub cloud: Option<bool>,
    /// the console went over to its own build of Ludusavi (`go_over`)
    pub ours: bool,
    /// what Ludusavi calls a game (by the game's slug), where the user said it
    pub titles: BTreeMap<String, String>,
    /// The platforms that are left out as a whole, and the games of them that are backed up all the same, as far as our build of
    /// Ludusavi does not have them in its own settings (`Cfg::rule`).
    pub out: BTreeSet<String>,
    pub but: BTreeSet<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            on: false,
            after: true,
            place: "console".into(),
            folder: String::new(),
            full: 5,
            small: 0,
            zip: false,
            compression: "deflate".into(),
            level: 6,
            cloud: None,
            ours: false,
            titles: BTreeMap::new(),
            out: BTreeSet::new(),
            but: BTreeSet::new(),
        }
    }
}

/// `~/` is the home folder; anything that is no whole path is none.
pub fn folder_of(t: &str, home: &Path) -> Option<PathBuf> {
    let p = match t.trim().strip_prefix("~/") {
        Some(r) => home.join(r),
        None => PathBuf::from(t.trim()),
    };
    let up = std::path::Component::ParentDir;
    (p.is_absolute() && p.components().count() > 2 && !p.components().any(|c| c == up)).then_some(p)
}

impl Settings {
    pub fn read(file: &Path) -> Settings {
        let t: toml::Table = std::fs::read_to_string(file)
            .ok()
            .and_then(|t| t.parse().ok())
            .unwrap_or_default();
        let d = Settings::default();
        let flag = |k: &str, e: bool| t.get(k).and_then(|v| v.as_bool()).unwrap_or(e);
        let num = |k: &str, e: u32, most: i64| {
            let v = t.get(k).and_then(|v| v.as_integer());
            v.map_or(e, |v| v.clamp((e > 0) as i64, most) as u32)
        };
        let word = |k: &str| t.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let words = |k: &str| -> BTreeSet<String> {
            let l = t.get(k).and_then(|v| v.as_array()).into_iter().flatten();
            l.filter_map(|v| v.as_str().map(String::from)).collect()
        };
        let place = word("place");
        Settings {
            on: flag("on", d.on),
            after: flag("after-game", d.after),
            place: match place.as_str() {
                "ludusavi" | "own" => place,
                _ => d.place,
            },
            folder: word("folder"),
            // (as many as Ludusavi's own settings can hold: they may have come from there)
            full: num("full", d.full, 255),
            small: num("differential", d.small, 255),
            zip: word("format") == "zip",
            compression: match word("compression").as_str() {
                c @ ("none" | "bzip2" | "zstd") => c.into(),
                _ => d.compression,
            },
            level: t
                .get("level")
                .and_then(|v| v.as_integer())
                .map_or(d.level, |v| v as i32),
            // (up to 0.2.2 it was always written, also where nobody had said it)
            cloud: t
                .get("cloud")
                .and_then(|v| v.as_bool())
                .filter(|_| t.contains_key("own-build") || word("place") == "ludusavi"),
            ours: flag("own-build", d.ours),
            titles: t
                .get("titles")
                .and_then(|v| v.as_table())
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.trim().to_string())))
                .filter(|(_, v)| !v.is_empty())
                .collect(),
            out: words("left-out"),
            but: words("backed-up-anyway"),
        }
    }

    pub fn keep(&self, file: &Path) -> std::io::Result<()> {
        let mut t = toml::Table::new();
        t.insert("on".into(), self.on.into());
        t.insert("after-game".into(), self.after.into());
        t.insert("place".into(), self.place.clone().into());
        t.insert("folder".into(), self.folder.clone().into());
        t.insert("full".into(), (self.full as i64).into());
        t.insert("differential".into(), (self.small as i64).into());
        let f = if self.zip { "zip" } else { "simple" };
        t.insert("format".into(), f.into());
        t.insert("compression".into(), self.compression.clone().into());
        t.insert("level".into(), (self.level as i64).into());
        if let Some(on) = self.cloud {
            t.insert("cloud".into(), on.into());
        }
        t.insert("own-build".into(), self.ours.into());
        for (k, l) in [("left-out", &self.out), ("backed-up-anyway", &self.but)] {
            if !l.is_empty() {
                t.insert(k.into(), l.iter().cloned().collect::<Vec<_>>().into());
            }
        }
        let l = self.titles.iter();
        let titles: toml::Table = l.map(|(k, v)| (k.clone(), v.clone().into())).collect();
        t.insert("titles".into(), titles.into());
        if let Some(d) = file.parent() {
            std::fs::create_dir_all(d)?;
        }
        let new = file.with_extension("toml.new");
        let _ = std::fs::remove_file(&new);
        let mut o = std::fs::File::create(&new)?;
        o.write_all(t.to_string().as_bytes())?;
        o.sync_all()?;
        std::fs::rename(&new, file)
    }

    /// How backups are made, as these settings say it.
    pub fn making(&self) -> Making {
        Making {
            full: self.full,
            small: self.small,
            zip: self.zip,
            compression: self.compression.clone(),
            level: self.level,
        }
    }
    /// These settings with that: in Ludusavi's own folder its own settings say it.
    pub fn made(mut self, m: Making) -> Settings {
        (self.full, self.small, self.zip) = (m.full, m.small, m.zip);
        (self.compression, self.level) = (m.compression, m.level);
        self
    }

    /// How hard the packing can be, for this kind of it: deflate and bzip2 1 to 9, zstd -7 to 22.
    pub fn levels(&self) -> Option<(i32, i32)> {
        match self.compression.as_str() {
            "deflate" | "bzip2" => Some((1, 9)),
            "zstd" => Some((-7, 22)),
            _ => None,
        }
    }
    pub fn level_now(&self) -> Option<i32> {
        self.levels().map(|(a, b)| self.level.clamp(a, b))
    }

    /// Do they go to this cloud, the one of the Ludusavi that is asked?
    pub fn sent(&self, c: &Cloud) -> bool {
        self.place == "ludusavi" && !c.remote.is_empty() && self.cloud.unwrap_or(c.synchronize)
    }

    /// Where the backups go; `None`: where Ludusavi keeps its own.
    pub fn path(&self, data: &Path, home: &Path) -> Option<PathBuf> {
        match self.place.as_str() {
            "ludusavi" => None,
            "own" => Some(folder_of(&self.folder, home).unwrap_or_else(|| data.join("saves"))),
            _ => Some(data.join("saves")),
        }
    }
}

// ---- the program

/// Ludusavi: a program and what comes before everything that is asked of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub path: PathBuf,
    pub first: Vec<OsString>,
}

/// What it wrote and whether it ended well; nothing it started outlives `wait`.
pub(crate) fn run(
    p: &Program,
    args: &[OsString],
    wait: Duration,
) -> Result<(String, String, bool), String> {
    told(p, args, None, wait)
}

/// The same, with something for it to read.
fn told(
    p: &Program,
    args: &[OsString],
    input: Option<String>,
    wait: Duration,
) -> Result<(String, String, bool), String> {
    let mut child = Command::new(&p.path)
        .args(&p.first)
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .map_err(|e| format!("Ludusavi could not be started: {e}"))?;
    fn reader(r: Option<impl Read + Send + 'static>) -> std::thread::JoinHandle<String> {
        std::thread::spawn(move || {
            let mut v = vec![];
            if let Some(r) = r {
                let _ = r.take(ANSWER).read_to_end(&mut v);
            }
            String::from_utf8_lossy(&v).into_owned()
        })
    }
    let (out, err) = (reader(child.stdout.take()), reader(child.stderr.take()));
    if let (Some(t), Some(mut w)) = (input, child.stdin.take()) {
        // (beside the readers: a long text does not fit into the pipe, and one that ends early does not take it)
        std::thread::spawn(move || w.write_all(t.as_bytes()));
    }
    let from = Instant::now();
    let end = loop {
        match child.try_wait() {
            Ok(Some(end)) => break end,
            Ok(None) if from.elapsed() < wait => std::thread::sleep(Duration::from_millis(30)),
            e => {
                // SAFETY: a signal to the group the child was made the first of; it has not been waited for
                unsafe { libc::kill(-(child.id() as libc::pid_t), libc::SIGKILL) };
                let _ = child.wait();
                return Err(match e {
                    Err(e) => e.to_string(),
                    _ => "Ludusavi took too long.".into(),
                });
            }
        }
    };
    Ok((
        out.join().unwrap_or_default(),
        err.join().unwrap_or_default(),
        end.success(),
    ))
}

pub(crate) fn args(l: &[&str]) -> Vec<OsString> {
    l.iter().map(|t| t.into()).collect()
}

pub(crate) fn last_line(t: &str) -> String {
    let l = t.lines().rev().find(|l| !l.trim().is_empty());
    l.unwrap_or("Ludusavi gave no answer.")
        .trim()
        .chars()
        .take(200)
        .collect()
}

fn json(p: &Program, args: &[OsString], wait: Duration) -> Result<Value, String> {
    answer(run(p, args, wait)?)
}
fn answer((out, err, _): (String, String, bool)) -> Result<Value, String> {
    // it also answers in JSON when it ends badly, and says there what went wrong
    serde_json::from_str(out.trim())
        .map_err(|_| last_line(if out.trim().is_empty() { &err } else { &out }))
}

// ---- what is asked

/// A game of the console.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Game {
    pub key: String,
    pub slug: String,
    pub name: String,
    pub place: Place,
    /// the user hid it: what is said of its saves does not name it
    pub hidden: bool,
}

impl Game {
    /// Its name in what is said, inside a sentence.
    fn called(&self) -> &str {
        match self.hidden {
            true => "a hidden game",
            false => &self.name,
        }
    }
    /// The same where the sentence begins with it.
    fn called_first(&self) -> &str {
        match self.hidden {
            true => "A hidden game",
            false => &self.name,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Backup {
    pub id: String,
    /// seconds since 1970
    pub at: i64,
    pub when: String,
    /// made elsewhere, as Ludusavi calls it ("windows")
    pub os: String,
    pub locked: bool,
    pub comment: String,
}

/// How the saves of a game stand beside its last backup.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Check {
    /// what Ludusavi calls it; empty: it does not know it
    pub title: String,
    pub change: Change,
    /// so many files, this big
    pub files: usize,
    pub bytes: u64,
    /// so many of them are not as in the last backup
    pub other: usize,
    /// when the newest of them was written; 0: not known
    pub saved: i64,
    /// where most of them lie
    pub folder: PathBuf,
    /// It has saves, and none of them is taken (then all the above says nothing): they lie in this folder, which the user left
    /// out of the backups; empty: they do not
    pub left: PathBuf,
    /// or each of them was unticked in Ludusavi's own window
    pub unticked: bool,
}

impl Check {
    /// The user wants none of its saves backed up.
    pub fn left_out(&self) -> bool {
        self.unticked || !self.left.as_os_str().is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Change {
    /// it has no saves here, or none that Ludusavi knows of
    #[default]
    Nothing,
    /// never backed up
    New,
    /// not as in the last backup
    Other,
    Same,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Job {
    /// what backups there are of a game
    Look(Game),
    /// what Ludusavi calls these games, all of them at once
    Names(Vec<Game>),
    /// how the saves of a game stand beside its last backup; nothing is copied
    Check(Game),
    /// what Ludusavi calls the games of one name; `true`: and whether that name is a title of Ludusavi's too, of another game
    Titles(Vec<Game>, bool),
    BackUp(Game),
    /// The same when nobody asked for it: the game ended. With all games of the library, for it may be there from more than one platform.
    After(Game, Vec<Game>),
    /// the saves of these games, one after the other
    Several(Vec<Game>),
    Restore(Game, String),
    /// the same with one of the copies that were made before a backup was restored
    Undo(Game, String),
    /// a backup of the game with this title: whether it is kept for good, and what is written on it
    Mark {
        title: String,
        id: String,
        lock: Option<bool>,
        comment: Option<String>,
    },
    /// these backups of a game are deleted, and no others; `safe`: of the copies that were made before one of them was put back
    Delete {
        game: Game,
        title: String,
        ids: Vec<Which>,
        safe: bool,
    },
    /// every game Ludusavi finds, and those of the library (all of them are given) that it does not find by itself
    All(Vec<Game>),
    /// Ludusavi's list of what saves which game has
    Update,
}

impl Job {
    pub fn kind(&self) -> &'static str {
        match self {
            Job::Look(_) => "look",
            Job::Names(_) => "names",
            Job::Check(_) => "check",
            Job::Titles(..) => "titles",
            Job::BackUp(_) | Job::After(..) => "back-up",
            Job::Several(_) => "several",
            Job::Restore(..) => "restore",
            Job::Undo(..) => "undo",
            Job::Mark { .. } => "mark",
            Job::Delete { .. } => "delete",
            Job::All(_) => "all",
            Job::Update => "update",
        }
    }
    pub fn key(&self) -> &str {
        match self {
            Job::Look(g)
            | Job::Check(g)
            | Job::BackUp(g)
            | Job::After(g, _)
            | Job::Restore(g, _)
            | Job::Undo(g, _)
            | Job::Delete { game: g, .. } => &g.key,
            _ => "",
        }
    }
    /// It only asks: no backup and no save is another one after it.
    pub fn asks(&self) -> bool {
        matches!(
            self,
            Job::Look(_) | Job::Names(_) | Job::Check(_) | Job::Titles(..)
        )
    }
}

/// What there is of a game: `title` is empty when Ludusavi does not know it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found {
    pub title: String,
    pub backups: Vec<Backup>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Said {
    Began(Job),
    Found(String, Result<Found, String>),
    /// the games, their titles in the same order ("": Ludusavi does not know it), and whether another game is called so
    Titles(Vec<Game>, Result<(Vec<String>, bool), String>),
    /// the games by their key, each with its title ("": Ludusavi does not know it)
    Names(Result<BTreeMap<String, String>, String>),
    Checked(String, Result<Check, String>),
    /// of several games: so many are dealt with, of so many, and the one that is next
    Step(usize, usize, String),
    /// A job ended: what is said of it. A backup that found no saves did not go well.
    Done(Job, Result<String, String>),
}

/// When a backup was made, as it is told: 2 December 2026, 01:22
pub fn when_text(t: i64) -> String {
    let (y, m, d, h, min) = data::local(t);
    format!("{d} {} {y}, {h:02}:{min:02}", data::month_name(m))
}

/// 2026-12-01T22:18:15.123Z
pub(crate) fn seconds(t: &str) -> Option<i64> {
    let n = |a: usize, b: usize| t.get(a..b)?.parse::<i64>().ok();
    let day = data::day_number(n(0, 4)? as i32, n(5, 7)? as u32, n(8, 10)? as u32);
    Some(day * 86_400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?)
}

fn backups_of(v: &Value, title: &str) -> Vec<Backup> {
    let l = v["games"][title]["backups"].as_array();
    let mut l: Vec<Backup> = l
        .into_iter()
        .flatten()
        .filter_map(|b| {
            let at = seconds(b["when"].as_str()?)?;
            Some(Backup {
                id: b["name"].as_str()?.into(),
                at,
                when: when_text(at),
                os: b["os"].as_str().unwrap_or("").into(),
                locked: b["locked"].as_bool().unwrap_or(false),
                comment: b["comment"].as_str().unwrap_or("").into(),
            })
        })
        .collect();
    l.sort_by_key(|b| std::cmp::Reverse(b.at));
    l
}

/// What a backup or a restore of one game came to: how many of its games it dealt with, and how many of them were not the same.
fn came_to(v: &Value) -> Result<(u64, u64), String> {
    let e = &v["errors"];
    if e["someGamesFailed"].as_bool() == Some(true) {
        return Err("Some of the files could not be copied.".into());
    }
    if e["unknownGames"].as_array().is_some_and(|l| !l.is_empty()) {
        return Err("Ludusavi does not know this game.".into());
    }
    let o = &v["overall"];
    let done = o["processedGames"].as_u64();
    let done = done.ok_or("Ludusavi's answer was not understood.")?;
    let c = &o["changedGames"];
    let n = |k: &str| c[k].as_u64().unwrap_or(0);
    Ok((done, n("new") + n("different")))
}

/// What a look at the saves of one game says.
fn checked(v: &Value, title: &str) -> Result<Check, String> {
    came_to(v)?;
    let mut c = Check {
        title: title.into(),
        ..Default::default()
    };
    let Some(g) = v["games"].get(title) else {
        return Ok(c);
    };
    let mut newest = None;
    let mut all = vec![];
    // (Ludusavi names a file that the user unticked, and passes it over)
    let off = |v: &Value| v["ignored"].as_bool() == Some(true);
    let mut unticked = false;
    for (p, f) in g["files"].as_object().into_iter().flatten() {
        let gone = f["change"].as_str() == Some("Removed");
        if off(f) {
            // (of one that is in the last backup it says that it is gone, whether it is or not: gone from the next one)
            unticked |= !gone || std::fs::symlink_metadata(p).is_ok();
            continue;
        }
        let other = !matches!(f["change"].as_str(), Some("Same") | None);
        c.other += other as usize;
        if gone {
            continue;
        }
        c.files += 1;
        let bytes = f["bytes"].as_u64().unwrap_or(0);
        c.bytes += bytes;
        let at = std::fs::metadata(p).and_then(|m| m.modified()).ok();
        newest = newest.max(at);
        all.push((p.as_str(), bytes));
    }
    let keys = g["registry"].as_object().into_iter().flatten();
    let keys: Vec<&Value> = keys.map(|k| k.1).filter(|k| !off(k)).collect();
    c.other += keys
        .iter()
        .filter(|k| !matches!(k["change"].as_str(), Some("Same") | None))
        .count();
    if c.files == 0 && keys.is_empty() {
        c.unticked = unticked;
        return Ok(c);
    }
    c.saved = newest
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64);
    c.folder = most_in(all);
    c.change = match g["change"].as_str() {
        Some("New") => Change::New,
        Some("Same") => Change::Same,
        _ => Change::Other,
    };
    Ok(c)
}

/// The innermost folder that holds more than half of these files (each with its size): a game keeps each save in a folder of its
/// own, and a few settings somewhere else. Half here, half on another drive: then it is the one with more than half of the data.
fn most_in(mut all: Vec<(&str, u64)>) -> PathBuf {
    all.sort_unstable();
    let most = |of: fn(u64) -> u64| -> Option<PathBuf> {
        let whole: u64 = all.iter().map(|x| of(x.1)).sum();
        // what holds more than half of it has the one in the middle
        let mut n = 0;
        let one = all.iter().find(|x| {
            n += of(x.1);
            2 * n > whole
        })?;
        let holds = |d: &&Path| {
            let l = all.iter().filter(|x| Path::new(x.0).starts_with(d));
            2 * l.map(|x| of(x.1)).sum::<u64>() > whole
        };
        let mut l = Path::new(one.0).ancestors().skip(1);
        l.find(holds).map(Path::to_path_buf)
    };
    let d = most(|_| 1).unwrap_or_default();
    match d.components().count() {
        1 | 2 => most(|n| n).unwrap_or(d),
        _ => d,
    }
}

/// What a folder is called, as Ludusavi reads it when it looks for that of a game: these characters are a space there. With any
/// other that the game's name does not have it is not the game's for it, and one beside it may be.
fn as_a_name(folder: &str) -> String {
    let t = folder.replace(
        ['_', '-', '\\', '/', ':', '*', '?', '"', '<', '>', '|'],
        " ",
    );
    let t = t.replace("    ", " ").replace("   ", " ");
    t.replace("  ", " ")
}

/// What Ludusavi's cloud did not do.
const OTHER: &str =
    " The cloud was left as it is: it does not have the same backups as this computer.";
const FAILED: &str = " Its cloud copy could not be brought up to date.";
fn cloud_word(v: &Value) -> &'static str {
    let e = &v["errors"];
    if !e["cloudConflict"].is_null() {
        OTHER
    } else if !e["cloudSyncFailed"].is_null() {
        FAILED
    } else {
        ""
    }
}

/// The folder a Windows game believes to be its computer; also that of a game that was added to Steam by hand.
pub fn prefix(p: &Place, r: &Roots) -> Option<PathBuf> {
    let wine = || {
        let part = lutris_part(p, r);
        let v = &part.iter().find(|x| x.0 == "prefix")?.1;
        folder_of(v, &r.home).filter(|d| d.is_dir())
    };
    let steam = || {
        let id = steam_short(p, r)?;
        let l = steam_libs(&r.home).into_iter();
        l.map(|l| l.join(format!("steamapps/compatdata/{id}/pfx")))
            .find(|d| d.is_dir())
    };
    (p.runner == "wine").then(wine).flatten().or_else(steam)
}

/// The one of these folders, left out of the backups, that the game's whole Windows folder lies in. (A pattern is not looked into
/// here: then only a look at the saves tells.)
pub fn out_with(out: &[String], p: &Place, r: &Roots) -> Option<PathBuf> {
    let mut out = out.iter().filter_map(|o| folder_of(o, &r.home)).peekable();
    out.peek()?;
    let d = prefix(p, r)?;
    // (Ludusavi goes by where a file really is)
    let d = std::fs::canonicalize(&d).unwrap_or(d);
    out.find(|o| d.starts_with(o))
}

/// A game that was added to Steam by hand: Steam's number of it.
pub(crate) fn by_hand(p: &Place, r: &Roots) -> Option<u32> {
    steam_short(p, r).filter(|n| *n >= steam_shortcuts::FIRST)
}
/// The number of a game of Steam's shop.
fn shop_id(p: &Place, r: &Roots) -> Option<u64> {
    steam_number(p, r).filter(|n| *n < u64::from(steam_shortcuts::FIRST))
}

pub(crate) fn steam_libs(home: &Path) -> Vec<PathBuf> {
    let mut libs = vec![];
    for base in [
        ".steam/steam",
        ".local/share/Steam",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
    ] {
        let base = home.join(base);
        let t = std::fs::read_to_string(base.join("steamapps/libraryfolders.vdf"));
        let t = t.unwrap_or_default();
        let l = crate::facts::disk::quoted(&t, "path");
        libs.extend(l.map(|p| PathBuf::from(p.replace("\\\\", "\\"))));
        libs.push(base);
    }
    libs
}

/// Steam's numbers of the games from its store that left something in these folders of it. (The upper half of the numbers is for games
/// that were added by hand.)
fn steam_there(libs: &[PathBuf]) -> BTreeSet<u32> {
    let names = |d: PathBuf| -> Vec<PathBuf> {
        let l = std::fs::read_dir(d).into_iter().flatten().flatten();
        l.map(|e| e.path()).collect()
    };
    let mut dirs = vec![];
    for l in libs {
        dirs.extend(names(l.join("steamapps")));
        dirs.extend(names(l.join("steamapps/compatdata")));
        dirs.extend(names(l.join("userdata")).into_iter().flat_map(names));
    }
    let l = dirs.iter().filter_map(|p| p.file_name()?.to_str());
    l.filter_map(|n| {
        let n = n
            .strip_prefix("appmanifest_")
            .map_or(n, |n| n.trim_end_matches(".acf"));
        n.parse().ok()
    })
    .filter(|n| *n < steam_shortcuts::FIRST)
    .collect()
}

/// What one needs to ask it.
#[derive(Debug, Clone)]
pub struct Cfg {
    pub program: Program,
    /// the settings' file
    pub settings: PathBuf,
    /// the console's own folder of data
    pub data: PathBuf,
    pub roots: Roots,
    /// the folder of Ludusavi's own settings, when it is known
    pub ludu: Option<PathBuf>,
}

impl Cfg {
    /// The folder the backups are in, wherever that is; `None`: it is not known. Backups are looked for, put back and marked
    /// there: left to itself, Ludusavi does that in the folder it restores from, and that may be another one than the one it
    /// backs up to.
    pub fn shelf(&self, s: &Settings) -> Option<PathBuf> {
        let home = &self.roots.home;
        s.path(&self.data, home).or_else(|| {
            let own = Ludu::read(self.ludu.as_ref()?).ok()?;
            folder_of(&own.backup_path(), home)
        })
    }
    /// The backups go to the cloud that is set up in Ludusavi too.
    pub fn in_cloud(&self, s: &Settings) -> bool {
        let own = || Some(Ludu::read(self.ludu.as_ref()?).ok()?.cloud());
        s.place == "ludusavi" && own().is_some_and(|c| s.sent(&c))
    }
}

struct Asker {
    cfg: Cfg,
    /// what Ludusavi calls the games that were asked about; "": it does not know it
    names: BTreeMap<String, String>,
    /// those of them it did not find by their name, though its list has them
    alike: BTreeSet<String>,
    /// what is worked on: the how manieth thing that was asked for
    at: u64,
    /// of several games that were asked for up to this one no other game is begun
    stopped: Arc<AtomicU64>,
}

fn mark_of(g: &Game) -> String {
    format!("{}\n{}", g.slug, g.name)
}
fn is_steam(p: &Place) -> bool {
    p.runner == "steam" || p.service == "steam"
}

/// What came of the backup of one game.
struct Copied {
    /// it has saves, and they were not the same as before
    found: bool,
    new: bool,
    /// the user left them out
    left: bool,
    /// what the cloud did not do
    cloud: &'static str,
}

/// What came of the backups of several games: so many had other saves than before, so many the same ones, and those that failed.
#[derive(Default)]
struct Sum<'a> {
    new: usize,
    same: usize,
    bad: Vec<(&'a Game, String)>,
    cloud: &'static str,
    stopped: bool,
}
impl Sum<'_> {
    /// What is said of them, after `t`; `cloud`: only when none failed. `n`: of so many there is a backup of the saves as they are now.
    /// It went well when there is one at all.
    fn told(&self, n: usize, t: String, cloud: &str) -> Result<String, String> {
        match self.bad.as_slice() {
            [] if n == 0 => Err(t),
            [] => Ok(t + cloud),
            [(g, e)] => Err(format!("{t} {} was not: {e}", g.called_first())),
            l => Err(format!(
                "{t} {} were not, {} among them.",
                games(l.len()),
                l[0].0.called()
            )),
        }
    }
}
fn games(n: usize) -> String {
    match n {
        1 => "1 game".into(),
        n => format!("{n} games"),
    }
}

/// The games of these whose saves are left to the cloud of their store, by their keys. (As Ludusavi has it, that counts for a game
/// that has no backup yet.)
pub fn to_the_stores(
    cfg: &Cfg,
    own: &Ludu,
    games: &[Place],
    titles: &BTreeMap<String, String>,
    shelf: &[save_shelf::Kept],
) -> BTreeSet<String> {
    let Some(d) = cfg.ludu.as_ref().filter(|_| own.cloud_left().0) else {
        return BTreeSet::new();
    };
    let new = |t: &String| !t.is_empty() && !shelf.iter().any(|k| k.title == *t);
    let about = finds::entries(d, &titles.values().filter(|t| new(t)).cloned().collect());
    let left = |p: &&Place| {
        let e = titles.get(&p.key).and_then(|t| about.get(t));
        e.is_some_and(|e| left_to_cloud(own, &platform(p, &cfg.roots), e))
    };
    games.iter().filter(left).map(|p| p.key.clone()).collect()
}

/// The user left this game out of the backups. (An older Foyer did that by the name it has in the library: that counts until
/// its title is known.)
pub fn left_by_name(c: &Ludu, g: &Game, title: &str, s: &Settings) -> bool {
    let l = c.ignored_games();
    named(|n| l.iter().any(|x| x == n), g, title, s)
}

/// What Ludusavi calls some games.
type Titles = BTreeSet<String>;

impl Asker {
    fn json(&self, a: &[OsString], wait: Duration) -> Result<Value, String> {
        json(&self.cfg.program, a, wait)
    }
    /// Ludusavi's own settings.
    fn own(&self) -> Option<Ludu> {
        Ludu::read(self.cfg.ludu.as_ref()?).ok()
    }
    /// Its list of games comes with its own window, which may never have been opened: without the list it knows no game.
    fn need_list(&mut self) -> Result<(), String> {
        let d = self.cfg.ludu.as_ref();
        if d.is_some_and(|d| !d.join("manifest.yaml").exists()) {
            self.update()?;
        }
        Ok(())
    }
    fn title(&mut self, g: &Game, s: &Settings) -> Result<String, String> {
        self.need_list()?;
        if let Some(t) = s.titles.get(&g.slug) {
            return Ok(t.clone());
        }
        let mark = mark_of(g);
        if let Some(t) = self.names.get(&mark) {
            return Ok(t.clone());
        }
        let mut ways: Vec<Vec<&str>> = vec![];
        let id = shop_id(&g.place, &self.cfg.roots).map(|n| n.to_string());
        if let Some(i) = &id {
            ways.push(vec!["--steam-id", i]);
        }
        if !g.slug.is_empty() && !g.slug.starts_with('-') {
            ways.push(vec!["--lutris-id", &g.slug]);
        }
        if !g.name.is_empty() {
            ways.push(vec!["--normalized", "--", &g.name]);
        }
        let mut t = String::new();
        for w in ways {
            let mut a = args(&["--no-manifest-update", "find", "--api"]);
            a.extend(args(&w));
            if let Some(b) = best_of(&self.json(&a, SHORT)?) {
                t = b;
                break;
            }
        }
        if t.is_empty() {
            t = self.alike(&[g])?.swap_remove(0);
        }
        self.names.insert(mark, t.clone());
        Ok(t)
    }
    /// What Ludusavi calls these games, each found by a name that is the same but for its marks and spaces: "Moon Riders ZERO"
    /// is its "Moon Riders: Zero!". Asked for the first it says that it knows no such game. "": there is none like it, or
    /// more than one.
    fn alike(&mut self, l: &[&Game]) -> Result<Vec<String>, String> {
        let names = |g: &Game| [plain(&g.name), plain(&g.slug)];
        let want: BTreeSet<String> = l.iter().flat_map(|g| names(g)).collect();
        let own = self.cfg.ludu.as_deref();
        let list = own.map(|d| finds::alike(d, &want)).unwrap_or_default();
        let mut out = vec![];
        for g in l {
            let mut t = String::new();
            if let Some([one]) = (names(g).iter().find_map(|n| list.get(n))).map(Vec::as_slice) {
                // (it may be another name of a game there: Ludusavi says what that goes by)
                let a = args(&["--no-manifest-update", "find", "--api", "--", one]);
                t = best_of(&self.json(&a, SHORT)?).unwrap_or_default();
            }
            if !t.is_empty() {
                self.alike.insert(mark_of(g));
            }
            out.push(t);
        }
        Ok(out)
    }
    /// The titles of many games: one question for all of them, and one more for each that has several answers.
    fn names(&mut self, l: &[Game]) -> Result<BTreeMap<String, String>, String> {
        self.need_list()?;
        let s = Settings::read(&self.cfg.settings);
        let new: Vec<&Game> = l
            .iter()
            .filter(|g| !s.titles.contains_key(&g.slug) && !self.names.contains_key(&mark_of(g)))
            .collect();
        if new.len() > 1 {
            let ask = |g: &&Game| {
                let id = shop_id(&g.place, &self.cfg.roots);
                let slug = Some(&g.slug).filter(|t| !t.is_empty());
                let name = Some(&g.name).filter(|t| !t.is_empty());
                json!({"findTitle": {
                    "steamId": id, "lutrisId": slug, "names": name.as_slice(), "normalized": true,
                }})
            };
            let q = json!({"requests": new.iter().map(ask).collect::<Vec<_>>()});
            let a = args(&["--no-manifest-update", "api"]);
            let v = told(&self.cfg.program, &a, Some(q.to_string()), SHORT).and_then(answer);
            let v = v.unwrap_or_default();
            // (an older Ludusavi has no such question: then each game is asked about by itself)
            let l = v["responses"].as_array().filter(|l| l.len() == new.len());
            let mut none = vec![];
            for (g, r) in new.iter().zip(l.into_iter().flatten()) {
                let Some(t) = r["findTitle"]["titles"].as_array() else {
                    continue;
                };
                match &t[..] {
                    [] => none.push(*g),
                    [t] => {
                        let t = t.as_str().unwrap_or("");
                        self.names.insert(mark_of(g), t.into());
                    }
                    _ => {}
                }
            }
            if !none.is_empty() {
                let t = self.alike(&none)?;
                let l = none.iter().map(|g| mark_of(g));
                self.names.extend(l.zip(t));
            }
        }
        l.iter()
            .map(|g| Ok((g.key.clone(), self.title(g, &s)?)))
            .collect()
    }
    /// The titles of games that have one name here, and (`other`) whether that name is the title of another game
    fn titles(&mut self, l: &[Game], other: bool) -> Result<(Vec<String>, bool), String> {
        let s = Settings::read(&self.cfg.settings);
        let t: Vec<String> = l
            .iter()
            .map(|g| self.title(g, &s))
            .collect::<Result<_, _>>()?;
        let Some(name) = l.first().map(|g| g.name.clone()).filter(|_| other) else {
            return Ok((t, false));
        };
        if t.iter().any(|t| t.is_empty() || *t == name) {
            return Ok((t, true));
        }
        let a = args(&["--no-manifest-update", "find", "--api", "--", &name]);
        let v = self.json(&a, SHORT)?;
        Ok((t, v["games"].get(&name).is_some()))
    }
    fn path(&self, s: &Settings) -> Option<PathBuf> {
        s.path(&self.cfg.data, &self.cfg.roots.home)
    }
    /// the folder is there, so that Ludusavi finds it even from inside its Flatpak
    fn with_path(&self, a: &mut Vec<OsString>, s: &Settings) -> Result<(), String> {
        if let Some(p) = self.path(s) {
            std::fs::create_dir_all(&p)
                .map_err(|e| format!("{} could not be made: {e}", p.display()))?;
            a.push("--path".into());
            a.push(p.into());
        }
        Ok(())
    }
    fn found(&mut self, g: &Game) -> Result<Found, String> {
        let s = Settings::read(&self.cfg.settings);
        let title = self.title(g, &s)?;
        if title.is_empty() {
            return Ok(Found::default());
        }
        let mut a = args(&["--no-manifest-update", "backups", "--api"]);
        match self.cfg.shelf(&s) {
            // nothing was ever backed up
            Some(p) if !p.is_dir() => {
                return Ok(Found {
                    title,
                    backups: vec![],
                });
            }
            Some(p) => {
                a.push("--path".into());
                a.push(p.into());
            }
            None => {}
        }
        a.extend(args(&["--", &title]));
        let v = self.json(&a, SHORT)?;
        let backups = backups_of(&v, &title);
        Ok(Found { title, backups })
    }
    fn known(&mut self, g: &Game, s: &Settings) -> Result<String, String> {
        let t = self.title(g, s)?;
        if t.is_empty() {
            return Err(format!("Ludusavi does not know {}.", g.called()));
        }
        Ok(t)
    }
    /// how backups are made, as the settings say; those of Ludusavi's own folder are as its own settings say
    fn making(&self, s: &Settings) -> Vec<OsString> {
        let mut a = args(&["--no-manifest-update", "backup", "--api", "--force"]);
        if s.place != "ludusavi" {
            a.extend(args(&[
                "--full-limit",
                &s.full.to_string(),
                "--differential-limit",
                &s.small.to_string(),
                "--format",
                if s.zip { "zip" } else { "simple" },
            ]));
            if s.zip {
                a.extend(args(&["--compression", &s.compression]));
                if let Some(l) = s.level_now() {
                    a.extend(args(&["--compression-level", &l.to_string()]));
                }
            }
        }
        a.push(match self.cfg.in_cloud(s) {
            true => "--cloud-sync".into(),
            // (said even so: its own settings may say otherwise, and without a cloud it would call it a failure)
            false => "--no-cloud-sync".into(),
        });
        a
    }
    /// After a game nothing is backed up that Ludusavi was told to leave out: asked for one game, it would do it. An older
    /// Foyer left games out under the name they have in the library; that counts until the title is known (`titles`). `l`: the library.
    fn after(&mut self, g: &Game, l: &[Game], said: &dyn Fn(Said)) -> Result<String, String> {
        let s = Settings::read(&self.cfg.settings);
        let own = self.own();
        let from = platform(&g.place, &self.cfg.roots);
        let rule = self.cfg.rule(&s, own.as_ref());
        let out = |why: &str| {
            Err(format!(
                "{} is left out of the backups{why}.",
                g.called_first()
            ))
        };
        let t = self.title(g, &s)?;
        if rule.takes(&from, g, &t, &s) && !self.stays(&t, l, &rule, &s) {
            return out(" with its platform");
        }
        let Some(c) = own else {
            return self.back_up(g, said);
        };
        if left_by_name(&c, g, &t, &s) {
            return out("");
        }
        if c.cloud_left().0 {
            // (as Ludusavi has it: that counts for a game that has no backup yet)
            let about = self.about(&[t.clone()].into());
            let left = about.get(&t).is_some_and(|e| left_to_cloud(&c, &from, e));
            if left && !self.kept(&s).contains(&t) {
                return out(": its store keeps its saves");
            }
        }
        self.back_up(g, said)
    }
    /// Is the game with this title there from a platform that is not left out, too? Its saves are backed up then, also those of the other
    /// copy.
    fn stays(&mut self, title: &str, l: &[Game], rule: &Rule, s: &Settings) -> bool {
        let roots = self.cfg.roots.clone();
        let from = |g: &Game| platform(&g.place, &roots);
        let may = |g: &&Game| !rule.out.contains(&from(g)) || rule.but.contains(&g.name);
        let l: Vec<Game> = l.iter().filter(may).cloned().collect();
        if title.is_empty() || l.is_empty() {
            return false;
        }
        let titles = self.names(&l).unwrap_or_default();
        l.iter().any(|g| {
            titles.get(&g.key).is_some_and(|t| t == title) && !rule.takes(&from(g), g, title, s)
        })
    }
    /// The titles of the games there are backups of.
    fn kept(&self, s: &Settings) -> BTreeSet<String> {
        let l = self.cfg.shelf(s).map(|d| save_shelf::shelf(&d));
        l.into_iter().flatten().map(|k| k.title).collect()
    }
    /// The game whose saves are looked for, at the end of what is asked.
    fn of(&self, a: &mut Vec<OsString>, g: &Game, title: &str) {
        if let Some(p) = prefix(&g.place, &self.cfg.roots) {
            a.push("--wine-prefix".into());
            a.push(p.into());
        }
        a.extend(args(&["--", title]));
    }
    /// Ludusavi, asked for this game by its title. It finds what a game keeps in Steam's own folders only where its settings name
    /// them, and it writes them there just once, when its window is first opened; and a folder a game is installed in only
    /// where Lutris starts its program from. Where something is missing it is therefore started with a copy of its settings
    /// that has that, too. The settings themselves stay as they are.
    fn looking(&self, g: &Game, title: &str) -> Program {
        match self.lent(g, title, false) {
            Some(d) => self.with(d),
            None => self.cfg.program.clone(),
        }
    }
    /// Ludusavi, started with the settings of this folder.
    fn with(&self, settings: PathBuf) -> Program {
        let mut p = self.cfg.program.clone();
        if let Some(i) = p.first.iter().position(|a| a == "--config") {
            p.first.drain(i..(i + 2).min(p.first.len()));
        }
        p.first.extend(["--config".into(), settings.into()]);
        p
    }
    /// The same for all the saves of a game, also those that are left out of the backups.
    fn looking_at_all(&self, g: &Game, title: &str) -> Program {
        let some = self.own().is_some_and(|c| !c.places_out().is_empty());
        match some.then(|| self.lent(g, title, true)).flatten() {
            Some(d) => self.with(d),
            None => self.looking(g, title),
        }
    }
    /// The folder of that copy; none when nothing is missing. `whole`: a copy that leaves no folder and no file out.
    fn lent(&self, g: &Game, title: &str, whole: bool) -> Option<PathBuf> {
        let c = self.own()?;
        let mut more = More::default();
        if let Some(exe) = self.exe(g) {
            let about = self.about(&[title.into()].into());
            if let Some(e) = about.get(title) {
                more = self.above(&c, g, title, &exe, e);
            }
        }
        more.roots.splice(
            ..0,
            match is_steam(&g.place) {
                true => self.steam(&c),
                false => self.our_library(&c),
            },
        );
        let some = whole || more != More::default();
        some.then(|| self.lend(&c, &more, whole)).flatten()
    }
    /// The same for all games but these. `stays`: those that are backed up whichever stores are left out. Our own build says by itself where
    /// a game is from, and may see no more of it than what an old copy left behind. `s`: a store may still stand in the console's settings
    /// only, because Ludusavi's window was open when it should have gone over (`go_over`).
    fn lent_for_all(&self, s: &Settings, but: &Titles, stays: &Titles) -> Option<PathBuf> {
        let mut c = self.own()?;
        let more = More {
            roots: [self.our_library(&c), self.steam(&c)].concat(),
            ..Default::default()
        };
        let (mut stores, mut also) = c.stores_out();
        let had = stores.len() + also.len();
        if self.cfg.program.is_ours() {
            let here = s.out.iter().filter_map(|p| word_there(p));
            let new: Vec<String> = here
                .map(String::from)
                .filter(|w| !stores.contains(w))
                .collect();
            stores.extend(new);
        }
        if self.cfg.program.is_ours() && !stores.is_empty() {
            also.extend(
                stays
                    .iter()
                    .filter(|t| !also.contains(t))
                    .cloned()
                    .collect::<Vec<_>>(),
            );
        }
        let told = stores.len() + also.len() > had;
        if more.roots.is_empty() && but.is_empty() && !told {
            return None;
        }
        if told {
            c.set_stores_out(stores, also);
        }
        let mut out = c.ignored_games();
        out.extend(but.iter().cloned());
        c.set_ignored_games(&out);
        self.lend(&c, &more, false)
    }
    fn lend(&self, c: &Ludu, more: &More, whole: bool) -> Option<PathBuf> {
        let d = if whole { "ludusavi-whole" } else { "ludusavi" };
        let d = self.cfg.data.join(d);
        match c.lend(&d, more, whole) {
            Ok(()) => Some(d),
            Err(e) => {
                tracing::warn!("Ludusavi's settings could not be lent: {e}");
                None
            }
        }
    }
    /// What Ludusavi's list says of these games.
    fn about(&self, titles: &BTreeSet<String>) -> BTreeMap<String, Entry> {
        let own = self.cfg.ludu.as_deref();
        own.map(|d| finds::entries(d, titles)).unwrap_or_default()
    }
    /// The library of Foyer's own Lutris, when it has one and these settings do not name it: they know that of the system at most, and a
    /// game that only ours has would have no saves for Ludusavi.
    fn our_library(&self, c: &Ludu) -> Vec<Root> {
        let r = &self.cfg.roots;
        let real = |p: &Path| std::fs::canonicalize(p).unwrap_or(p.to_path_buf());
        let own = r.configs.parent().filter(|d| {
            d.ends_with(lco_base::parts::OWN_LUTRIS) && d.join("pga.db").is_file()
        });
        let named = |d: &Path| {
            (c.roots().iter().filter(|x| x.store == "lutris"))
                .filter_map(|x| folder_of(&x.path, &r.home))
                .any(|x| real(&x) == real(d))
        };
        own.filter(|d| !named(d))
            .map(|d| Root {
                store: "lutris".into(),
                path: d.to_string_lossy().into(),
            })
            .into_iter()
            .collect()
    }
    /// The folders of Steam that these settings do not name.
    fn steam(&self, c: &Ludu) -> Vec<Root> {
        let home = &self.cfg.roots.home;
        let real = |p: PathBuf| std::fs::canonicalize(&p).unwrap_or(p);
        let mut has: Vec<PathBuf> = c
            .roots()
            .iter()
            .filter(|r| r.store == "steam")
            .filter_map(|r| folder_of(&r.path, home).map(real))
            .collect();
        let mut more = vec![];
        for l in steam_libs(home).into_iter().map(real) {
            if l.join("steamapps").is_dir() && !has.contains(&l) {
                more.push(Root {
                    store: "steam".into(),
                    path: l.to_string_lossy().into(),
                });
                has.push(l);
            }
        }
        more
    }
    /// The program of a game that lies in a folder of its own.
    fn exe(&self, g: &Game) -> Option<PathBuf> {
        let (p, r) = (&g.place, &self.cfg.roots);
        if !matches!(p.runner.as_str(), "wine" | "linux" | "steam") {
            return None;
        }
        program(p, r).or_else(|| steam_shortcuts::program(&steam_libs(&r.home), by_hand(p, r)?))
    }
    /// The folder that holds the game's own one, for a game that keeps saves in there. Ludusavi takes the folder of the program for
    /// it, which may lie deep inside, and it knows nothing of the program of a game that Steam starts for Lutris. Below a
    /// folder that its settings name it looks for the game's by its name: by those its list has, and it takes one that is
    /// called a little like them. So it is told what the folder is really called, or it could take that of another game.
    fn above(&self, c: &Ludu, g: &Game, title: &str, exe: &Path, about: &Entry) -> More {
        let mut more = More::default();
        if !about.inside {
            return more;
        }
        let home = &self.cfg.roots.home;
        // the names it goes by, and those of the library
        let mut names = about.folders.clone();
        names.push(title.into());
        let known = names.len();
        names.extend([g.name.clone(), g.slug.clone()]);
        let has = c.roots();
        // the one it takes by itself
        let part = lutris_part(&g.place, &self.cfg.roots);
        let start = match part.iter().find(|x| x.0 == "working_dir") {
            Some(x) => folder_of(&x.1, home),
            None => exe.parent().map(PathBuf::from),
        };
        let start = start.filter(|_| has.iter().any(|r| r.store == "lutris"));
        let real = |p: PathBuf| std::fs::canonicalize(&p).unwrap_or(p);
        let has = has.iter().filter(|r| r.store == "other");
        let mut has: Vec<PathBuf> = has
            .filter_map(|r| folder_of(&r.path, home).map(real))
            .collect();
        for own in finds::folders(exe, &names) {
            let Some(d) = own.parent().filter(|_| start.as_ref() != Some(&own)) else {
                continue;
            };
            let d = real(d.into());
            if !d.is_dir() || d.components().count() < 2 {
                continue;
            }
            let called = own.file_name().unwrap_or_default().to_string_lossy();
            let new = !has.contains(&d);
            if new {
                more.roots.push(Root {
                    store: "other".into(),
                    path: d.to_string_lossy().into(),
                });
                has.push(d);
            }
            // (where it looks by itself it finds one that is called nearly so)
            let (its, nearly) = (&names[..known], as_a_name(&called));
            if !its.iter().any(|n| *n == called)
                && (new || !its.iter().any(|n| n.eq_ignore_ascii_case(&nearly)))
            {
                more.folders.push((title.into(), called.into()));
            }
        }
        more
    }
    /// It went well when there is a backup of the saves as they are now, and only then: "Last backup" goes by that.
    fn back_up(&mut self, g: &Game, said: &dyn Fn(Said)) -> Result<String, String> {
        let r = self.one(g, said)?;
        let (name, c) = (g.called(), r.cloud);
        match r {
            Copied { left: true, .. } => {
                Err(format!("The saves of {name} are left out of the backups."))
            }
            Copied { found: false, .. } => Err(format!("No saves of {name} were found.")),
            Copied { new: false, .. } => Ok(format!("The saves of {name} have not changed.{c}")),
            _ => Ok(format!("The saves of {name} are backed up.{c}")),
        }
    }
    /// Backs up one game. How its saves stand now is told as after a look at them.
    fn one(&mut self, g: &Game, said: &dyn Fn(Said)) -> Result<Copied, String> {
        let s = Settings::read(&self.cfg.settings);
        let t = self.known(g, &s)?;
        let mut a = self.making(&s);
        self.with_path(&mut a, &s)?;
        self.of(&mut a, g, &t);
        let v = json(&self.looking(g, &t), &a, ONE)?;
        let (done, new) = came_to(&v)?;
        let mut c = self.left(g, &t, checked(&v, &t)?);
        if c.change != Change::Nothing {
            (c.change, c.other) = (Change::Same, 0);
        }
        let r = Copied {
            found: done > 0,
            new: new > 0,
            left: c.left_out(),
            cloud: cloud_word(&v),
        };
        said(Said::Checked(g.key.clone(), Ok(c)));
        Ok(r)
    }
    /// A game whose saves lie in a folder that is left out looks as if it had none. When none were found it is therefore
    /// looked once more, with settings that leave no folder out: what turns up then was left out by the user.
    fn left(&self, g: &Game, title: &str, mut c: Check) -> Check {
        if c.change != Change::Nothing || c.unticked {
            return c;
        }
        let out = self.own().map(|c| c.ignored_paths()).unwrap_or_default();
        if out.is_empty() {
            return c;
        }
        // (it reads every save it finds, and that can take a minute)
        if let Some(d) = out_with(&out, &g.place, &self.cfg.roots) {
            c.left = d;
            return c;
        }
        let Some(d) = self.lent(g, title, true) else {
            return c;
        };
        let mut a = args(&["--no-manifest-update", "backup", "--preview", "--api"]);
        a.push("--no-cloud-sync".into());
        self.of(&mut a, g, title);
        match json(&self.with(d), &a, ONE).and_then(|v| checked(&v, title)) {
            Ok(all) if all.change != Change::Nothing => {
                // the one the user named; a pattern is not read here: then it is told where the saves are
                let home = &self.cfg.roots.home;
                let mut l = out.iter().filter_map(|p| folder_of(p, home));
                let one = l.find(|p| all.folder.starts_with(p));
                c.left = one.unwrap_or(all.folder);
            }
            Ok(_) => {}
            Err(e) => tracing::warn!("whether the saves of {} are left out: {e}", g.called()),
        }
        c
    }
    /// How the saves of a game stand beside its last backup.
    fn check(&mut self, g: &Game) -> Result<Check, String> {
        let s = Settings::read(&self.cfg.settings);
        let t = self.title(g, &s)?;
        if t.is_empty() {
            return Ok(Check::default());
        }
        let mut a = args(&["--no-manifest-update", "backup", "--preview", "--api"]);
        a.push("--no-cloud-sync".into());
        if let Some(p) = self.path(&s) {
            a.push("--path".into());
            a.push(p.into());
        }
        self.of(&mut a, g, &t);
        let c = checked(&json(&self.looking(g, &t), &a, ONE)?, &t)?;
        Ok(self.left(g, &t, c))
    }
    /// One game after the other, with a word before each; what one of them fails at does not keep the others.
    fn each<'a>(&mut self, l: &'a [Game], said: &dyn Fn(Said)) -> Sum<'a> {
        let mut sum = Sum::default();
        for (i, g) in l.iter().enumerate() {
            sum.stopped = self.stopped.load(Ordering::Relaxed) >= self.at;
            if sum.stopped {
                break;
            }
            said(Said::Step(i, l.len(), g.called().into()));
            match self.one(g, said) {
                Ok(r) if !r.found || r.left => {}
                Ok(r) => {
                    *(if r.new { &mut sum.new } else { &mut sum.same }) += 1;
                    if !r.cloud.is_empty() {
                        sum.cloud = r.cloud;
                    }
                }
                Err(e) => {
                    tracing::warn!("saves of {}: {e}", g.called());
                    sum.bad.push((g, e));
                }
            }
        }
        sum
    }
    fn several(&mut self, l: &[Game], said: &dyn Fn(Said)) -> Result<String, String> {
        let sum = self.each(l, said);
        let stopped = sum.stopped;
        let mut t = match (sum.new, sum.same) {
            (0, 0) if stopped => "Nothing was backed up.".to_string(),
            (0, 0) => "No saves were found.".to_string(),
            (0, _) => "Every save is as in its last backup.".to_string(),
            (n, _) => format!("{} backed up.", games(n)),
        };
        if stopped {
            t.insert_str(0, "Stopped. ");
        }
        sum.told(sum.new + sum.same, t, sum.cloud)
    }
    fn mark(
        &mut self,
        title: &str,
        id: &str,
        lock: Option<bool>,
        comment: Option<&str>,
    ) -> Result<String, String> {
        let s = Settings::read(&self.cfg.settings);
        let mut a = args(&["--no-manifest-update", "backups", "edit", "--backup", id]);
        if let Some(on) = lock {
            a.push(if on { "--lock" } else { "--unlock" }.into());
        }
        if let Some(t) = comment {
            // (in one word: a text may begin with a dash)
            a.push(format!("--comment={t}").into());
        }
        if let Some(p) = self.cfg.shelf(&s) {
            a.push("--path".into());
            a.push(p.into());
        }
        a.extend(args(&["--", title]));
        let (out, err, ok) = run(&self.cfg.program, &a, SHORT)?;
        if !ok {
            return Err(last_line(if err.trim().is_empty() { &out } else { &err }));
        }
        Ok(match (lock, comment) {
            (Some(true), _) => "This backup is kept for good.",
            (Some(false), _) => "This backup may go when there are newer ones.",
            (_, Some("")) => "The note is gone.",
            _ => "The note is kept.",
        }
        .into())
    }
    /// Where Ludusavi's cloud has the very same backups of the game, they are deleted there too. One that has others is left alone:
    /// another computer may have put them there.
    fn delete(&self, g: &Game, title: &str, ids: &[Which], safe: bool) -> Result<String, String> {
        let s = Settings::read(&self.cfg.settings);
        let dir = match safe {
            true => Some(safety(&self.cfg.data)),
            false => self.cfg.shelf(&s),
        };
        let dir = dir.ok_or("The folder of the backups is not known.")?;
        let l = save_shelf::shelf(&dir);
        let k = l.iter().find(|k| k.title == title);
        let k = k.ok_or("That backup is not there any more.")?;
        // What is not the same there; or why that cannot be said.
        let differs = || match save_delete::no_cloud(&k.dir, title) {
            None => self.cloud(&dir, title, false),
            Some(why) => Err(why.into()),
        };
        let before = (!safe && self.cfg.in_cloud(&s)).then(differs);
        let n = save_delete::delete(&k.dir, ids)?;
        // Only what lies in the folder of the same name there goes.
        let same = |p: &String| p.split('/').next().map(AsRef::as_ref) == k.dir.file_name();
        let up = || match differs()?.iter().all(same) {
            true => self.cloud(&dir, title, true),
            false => Err("its folder there has another name".into()),
        };
        let c = match before {
            None => "",
            Some(Ok(l)) if !l.is_empty() => OTHER,
            Some(x) => match x.and_then(|_| up()) {
                Ok(_) => " In the cloud too.",
                Err(e) => {
                    tracing::warn!("the cloud copy of {}: {e}", g.called());
                    FAILED
                }
            },
        };
        Ok(match n {
            1 => format!("The backup of {} is deleted.{c}", g.called()),
            n => format!("{n} backups of {} are deleted.{c}", g.called()),
        })
    }
    /// What is not the same in Ludusavi's cloud as in this folder, of the backups of this game; `up`: it is made the same.
    fn cloud(&self, dir: &Path, title: &str, up: bool) -> Result<Vec<String>, String> {
        let mut a = args(&["--no-manifest-update", "cloud", "upload", "--api"]);
        a.push(if up { "--force" } else { "--preview" }.into());
        a.extend(["--local".into(), dir.into()]);
        a.extend(args(&["--", title]));
        let (out, err, ok) = run(&self.cfg.program, &a, ONE)?;
        // (this answer comes where errors are told, among what others say there)
        let of = |t: &str| -> Option<Value> {
            serde_json::from_str(t.get(t.find('{')?..=t.rfind('}')?)?).ok()
        };
        match [&out, &err].into_iter().find_map(|t| of(t)) {
            Some(v) if ok => {
                let l = v["cloud"].as_object();
                Ok(l.map_or_else(Vec::new, |l| l.keys().cloned().collect()))
            }
            _ => Err(last_line(if err.trim().is_empty() { &out } else { &err })),
        }
    }
    /// What is there now is copied first; when that fails nothing is touched. `undo`: the backup is itself one of those copies.
    fn restore(&mut self, g: &Game, id: &str, undo: bool) -> Result<String, String> {
        let s = Settings::read(&self.cfg.settings);
        let t = self.known(g, &s)?;
        let safe = safety(&self.cfg.data);
        let there = match undo {
            true => crate::save_shelf::shelf(&safe)
                .iter()
                .any(|k| k.title == t && k.copies.iter().any(|c| c.id == id)),
            false => self.found(g)?.backups.iter().any(|b| b.id == id),
        };
        if !there {
            return Err("That backup is not there any more.".into());
        }
        std::fs::create_dir_all(&safe).map_err(|e| e.to_string())?;
        // (the new copy must not push out the one that is asked for)
        let keep = SAFETY + undo as u32;
        let mut a = args(&["--no-manifest-update", "backup", "--api", "--force"]);
        a.extend(args(&["--format", "simple", "--differential-limit", "0"]));
        a.extend(args(&["--full-limit", &keep.to_string()]));
        a.extend(args(&["--no-cloud-sync", "--path"]));
        a.push(safe.clone().into());
        self.of(&mut a, g, &t);
        // (a backup is put back over what is left out of the backups too)
        json(&self.looking_at_all(g, &t), &a, ONE)
            .and_then(|v| came_to(&v))
            .map_err(|e| {
                format!("Nothing was restored: the saves of now could not be copied first. {e}")
            })?;
        let mut a = args(&["--no-manifest-update", "restore", "--api", "--force"]);
        a.extend(args(&["--no-cloud-sync", "--backup", id]));
        let from = match undo {
            true => Some(safe),
            false => self.cfg.shelf(&s),
        };
        if let Some(p) = from {
            a.push("--path".into());
            a.push(p.into());
        }
        a.extend(args(&["--", &t]));
        match came_to(&self.json(&a, ONE)?)? {
            (0, _) => Err("Nothing was restored.".into()),
            _ => Ok(format!("The saves of {} are restored.", g.called())),
        }
    }
    /// Every game Ludusavi finds by itself, and then, by their names, those of the library (`l`) that it does not find so.
    fn all(&mut self, l: &[Game], said: &dyn Fn(Said)) -> Result<String, String> {
        self.need_list()?;
        let s = Settings::read(&self.cfg.settings);
        let (mut more, but, stays) = self.passed_over(l, &s);
        let mut a = self.making(&s);
        self.with_path(&mut a, &s)?;
        // It is told to leave those out: where it sees a part of their saves, that would be one more backup every time.
        let p = match self.lent_for_all(&s, &but, &stays) {
            Some(d) => self.with(d),
            None => {
                more.clear();
                self.cfg.program.clone()
            }
        };
        let v = json(&p, &a, ALL)?;
        let (n, m) = came_to(&v)?;
        let sum = self.each(&more, said);
        let (n, m) = (n as usize + sum.new + sum.same, m as usize + sum.new);
        let c = match cloud_word(&v) {
            "" => sum.cloud,
            c => c,
        };
        let mut t = match (n, m) {
            (0, _) => "No saves were found.".to_string(),
            (n, 0) => format!("The saves of {} have not changed.", games(n)),
            (1, _) => "The saves of 1 game are backed up.".into(),
            (n, 1) => format!("The saves of {n} games are backed up, one of them new or changed."),
            (n, m) => format!("The saves of {n} games are backed up, {m} of them new or changed."),
        };
        if sum.stopped {
            t.insert_str(0, "Stopped. ");
        }
        sum.told(n, t, c)
    }
    /// The games of the library that Ludusavi passes over when it looks for all of them, or of whose saves it sees only a part:
    /// it goes by another name here, or it lies where only the console knows. Those that the user left out, or left to the cloud
    /// of a store, are not among them. And the titles it is told to leave out: of these, and of all games that are left out with
    /// their platform. And the titles that are not, whichever platforms are.
    fn passed_over(&mut self, l: &[Game], s: &Settings) -> (Vec<Game>, Titles, Titles) {
        let (mut more, mut but) = (vec![], BTreeSet::new());
        let titles = self.names(l).unwrap_or_else(|e| {
            tracing::warn!("only what Ludusavi finds by itself is backed up: {e}");
            BTreeMap::new()
        });
        let Some(c) = self.own() else {
            return (more, but, BTreeSet::new());
        };
        let known = titles.values().filter(|t| !t.is_empty()).cloned().collect();
        let about = self.about(&known);
        let (on, stores) = c.cloud_left();
        let kept = if on { self.kept(s) } else { BTreeSet::new() };
        let rule = self.cfg.rule(s, Some(&c));
        let title = |g: &Game| titles.get(&g.key).filter(|t| known.contains(*t));
        let from = |g: &Game| platform(&g.place, &self.cfg.roots);
        // (the same game may be there from two platforms: it is backed up when one of them is)
        let l = l.iter().filter_map(|g| Some((g, title(g)?, from(g))));
        let (gone, l): (Vec<_>, Vec<_>) = l.partition(|x| rule.takes(&x.2, x.0, x.1, s));
        let mut stays: Titles = l.iter().map(|x| x.1.clone()).collect();
        let mut out = self.of_steam(&rule);
        out.extend(gone.iter().map(|x| x.1.clone()));
        out.retain(|t| !stays.contains(t));
        for (g, t, from) in l {
            let e = about.get(t);
            let named = self.alike.contains(&mark_of(g)) || s.titles.contains_key(&g.slug);
            let there = || {
                let (Some(e), Some(exe)) = (e, self.exe(g)) else {
                    return false;
                };
                self.above(&c, g, t, &exe, e) != More::default()
            };
            // (as Ludusavi has it: a store's cloud counts for a game that has no backup yet)
            let new = on && !kept.contains(t);
            // it leaves any game out that this cloud knows, also one that is not from there
            let cloud = new && e.is_some_and(|e| e.clouds.iter().any(|x| stores.contains(x)));
            let left = new && e.is_some_and(|e| left_to_cloud(&c, &from, e));
            let passed = named || cloud || by_hand(&g.place, &self.cfg.roots).is_some() || there();
            if passed && !left && !left_by_name(&c, g, t, s) && !but.contains(t) {
                but.insert(t.clone());
                more.push(g.clone());
            }
        }
        but.extend(out);
        stays.extend(rule.but);
        (more, but, stays)
    }
    /// The titles of the games that Steam has or had, when all its games are left out: Ludusavi looks into Steam's folders by itself,
    /// and finds there what is not in the library, too. (Our own build knows by itself where a game is from.)
    fn of_steam(&self, rule: &Rule) -> BTreeSet<String> {
        if self.cfg.program.is_ours() || !rule.out.contains("steam") {
            return BTreeSet::new();
        }
        let ids = steam_there(&steam_libs(&self.cfg.roots.home));
        let d = self.cfg.ludu.as_deref();
        let mut l = d.map(|d| finds::of_steam(d, &ids)).unwrap_or_default();
        l.retain(|t| !rule.but.contains(t));
        l
    }
    fn update(&mut self) -> Result<String, String> {
        self.names.clear();
        let mut a = args(&["manifest", "update"]);
        a.push("--force".into());
        match run(&self.cfg.program, &a, ONE)? {
            (_, _, true) => Ok("Ludusavi's list of games is up to date.".into()),
            (out, err, _) => Err(last_line(if err.trim().is_empty() { &out } else { &err })),
        }
    }
}

/// Where the copies go that are made before a backup is restored.
pub fn safety(data: &Path) -> PathBuf {
    data.join("saves-before-restore")
}

fn score(v: &Value) -> f64 {
    v["score"].as_f64().unwrap_or(0.0)
}
/// Of the titles Ludusavi found the one that fits best.
fn best_of(v: &Value) -> Option<String> {
    let l = v["games"].as_object()?.iter();
    let best = l.max_by(|a, b| score(a.1).total_cmp(&score(b.1)));
    best.map(|x| x.0.clone())
}

// ---- the thread

/// What is asked waits its turn; `said` is called on the thread.
pub struct Saves {
    tx: Sender<(u64, Job)>,
    /// how much was asked for so far
    asked: AtomicU64,
    /// (see `Asker`)
    stopped: Arc<AtomicU64>,
}

impl Saves {
    pub fn new(cfg: Cfg, said: impl Fn(Said) + Send + 'static) -> Saves {
        let (tx, rx): (_, Receiver<(u64, Job)>) = channel();
        let stopped = Arc::new(AtomicU64::new(0));
        let mut a = Asker {
            cfg,
            names: BTreeMap::new(),
            alike: BTreeSet::new(),
            at: 0,
            stopped: stopped.clone(),
        };
        let work = move || {
            while let Ok((at, j)) = rx.recv() {
                a.at = at;
                said(Said::Began(j.clone()));
                let out = match &j {
                    Job::Look(g) => {
                        said(Said::Found(g.key.clone(), a.found(g)));
                        continue;
                    }
                    Job::Titles(l, other) => {
                        said(Said::Titles(l.clone(), a.titles(l, *other)));
                        continue;
                    }
                    Job::Names(l) => {
                        said(Said::Names(a.names(l)));
                        continue;
                    }
                    Job::Check(g) => {
                        said(Said::Checked(g.key.clone(), a.check(g)));
                        continue;
                    }
                    Job::BackUp(g) => a.back_up(g, &said),
                    Job::After(g, l) => a.after(g, l, &said),
                    Job::Several(l) => a.several(l, &said),
                    Job::Restore(g, id) => a.restore(g, id, false),
                    Job::Undo(g, id) => a.restore(g, id, true),
                    Job::Mark {
                        title,
                        id,
                        lock,
                        comment,
                    } => a.mark(title, id, *lock, comment.as_deref()),
                    Job::Delete {
                        game,
                        title,
                        ids,
                        safe,
                    } => a.delete(game, title, ids, *safe),
                    Job::All(l) => a.all(l, &said),
                    Job::Update => a.update(),
                };
                match &out {
                    Ok(t) => tracing::info!("saves, {}: {t}", j.kind()),
                    Err(e) => tracing::warn!("saves, {}: {e}", j.kind()),
                }
                // what there is of it is another thing now
                let again = match &j {
                    Job::BackUp(g) | Job::After(g, _) => Some(g.clone()),
                    Job::Restore(g, _) | Job::Undo(g, _) => Some(g.clone()),
                    _ => None,
                };
                said(Said::Done(j, out));
                if let Some(g) = again {
                    let f = a.found(&g);
                    said(Said::Found(g.key, f));
                }
            }
        };
        let _ = std::thread::Builder::new().name("saves".into()).spawn(work);
        Saves {
            tx,
            asked: AtomicU64::new(0),
            stopped,
        }
    }
    pub fn ask(&self, j: Job) {
        let at = self.asked.fetch_add(1, Ordering::Relaxed) + 1;
        let _ = self.tx.send((at, j));
    }
    /// Of the several games that were asked for no other one is begun, whether their turn has come yet or not.
    pub fn stop(&self) {
        let all = self.asked.load(Ordering::Relaxed);
        self.stopped.store(all, Ordering::Relaxed);
    }
}

#[cfg(test)]
#[path = "saves_tests.rs"]
mod tests;
