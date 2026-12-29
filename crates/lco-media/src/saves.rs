//! Backups of the games' saves, made by Ludusavi: its program is asked, one thing after the other, on a thread of its own.
//! Ludusavi's own settings are changed only in ludusavi.rs, when asked to. SPDX-License-Identifier: GPL-3.0-only
use crate::data;
use crate::facts::disk::{Place, Roots, game_part};
use crate::facts::sources::appid;
use crate::ludusavi::{Config as Ludu, Root};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

const FLATPAK: &str = "com.github.mtkennerly.ludusavi";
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
    /// Ludusavi's cloud, only with Ludusavi's own folder
    pub cloud: bool,
    /// what Ludusavi calls a game (by the game's slug), where the user said it
    pub titles: BTreeMap<String, String>,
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
            cloud: false,
            titles: BTreeMap::new(),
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
        let place = word("place");
        Settings {
            on: flag("on", d.on),
            after: flag("after-game", d.after),
            place: match place.as_str() {
                "ludusavi" | "own" => place,
                _ => d.place,
            },
            folder: word("folder"),
            full: num("full", d.full, 50),
            small: num("differential", d.small, 50),
            zip: word("format") == "zip",
            compression: match word("compression").as_str() {
                c @ ("none" | "bzip2" | "zstd") => c.into(),
                _ => d.compression,
            },
            level: t
                .get("level")
                .and_then(|v| v.as_integer())
                .map_or(d.level, |v| v as i32),
            cloud: flag("cloud", d.cloud),
            titles: t
                .get("titles")
                .and_then(|v| v.as_table())
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.trim().to_string())))
                .filter(|(_, v)| !v.is_empty())
                .collect(),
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
        t.insert("cloud".into(), self.cloud.into());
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

pub fn find_program(path: &str, home: &Path) -> Option<Program> {
    use std::os::unix::fs::PermissionsExt;
    let on = |n: &str| {
        std::env::split_paths(path).map(|d| d.join(n)).find(|p| {
            std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
    };
    if let Some(path) = on("ludusavi") {
        return Some(Program {
            path,
            first: vec![],
        });
    }
    let has = [
        home.join(".local/share/flatpak/app"),
        "/var/lib/flatpak/app".into(),
    ]
    .iter()
    .any(|d| d.join(FLATPAK).is_dir());
    let path = on("flatpak").filter(|_| has)?;
    Some(Program {
        path,
        first: vec!["run".into(), "--command=ludusavi".into(), FLATPAK.into()],
    })
}

/// What it wrote and whether it ended well; nothing it started outlives `wait`.
fn run(p: &Program, args: &[OsString], wait: Duration) -> Result<(String, String, bool), String> {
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

fn args(l: &[&str]) -> Vec<OsString> {
    l.iter().map(|t| t.into()).collect()
}

fn last_line(t: &str) -> String {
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
    /// `true`: nobody asked for it, the game ended
    BackUp(Game, bool),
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
    All,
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
            Job::BackUp(..) => "back-up",
            Job::Several(_) => "several",
            Job::Restore(..) => "restore",
            Job::Undo(..) => "undo",
            Job::Mark { .. } => "mark",
            Job::All => "all",
            Job::Update => "update",
        }
    }
    pub fn key(&self) -> &str {
        match self {
            Job::Look(g)
            | Job::Check(g)
            | Job::BackUp(g, _)
            | Job::Restore(g, _)
            | Job::Undo(g, _) => &g.key,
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
    /// a job ended: what is said of it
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
    for (p, f) in g["files"].as_object().into_iter().flatten() {
        let other = !matches!(f["change"].as_str(), Some("Same") | None);
        c.other += other as usize;
        if f["change"].as_str() == Some("Removed") {
            continue;
        }
        c.files += 1;
        c.bytes += f["bytes"].as_u64().unwrap_or(0);
        let at = std::fs::metadata(p).and_then(|m| m.modified()).ok();
        newest = newest.max(at);
        all.push(p.as_str());
    }
    let keys = g["registry"].as_object();
    c.other += keys
        .into_iter()
        .flatten()
        .filter(|(_, k)| !matches!(k["change"].as_str(), Some("Same") | None))
        .count();
    if c.files == 0 && keys.is_none_or(|k| k.is_empty()) {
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

/// The innermost folder that holds more than half of these files: a game keeps each save in a folder of its own, and a few
/// settings somewhere else.
fn most_in(mut all: Vec<&str>) -> PathBuf {
    all.sort_unstable();
    // what holds more than half of them has the one in the middle
    let Some(one) = all.get(all.len() / 2) else {
        return PathBuf::new();
    };
    let holds =
        |d: &&Path| 2 * all.iter().filter(|p| Path::new(p).starts_with(d)).count() > all.len();
    let mut l = Path::new(one).ancestors().skip(1);
    l.find(holds).map(Path::to_path_buf).unwrap_or_default()
}

/// What Ludusavi's cloud did not do.
fn cloud_word(v: &Value) -> &'static str {
    let e = &v["errors"];
    if !e["cloudConflict"].is_null() {
        " Its cloud copy was left alone: it differs from the one here."
    } else if !e["cloudSyncFailed"].is_null() {
        " Its cloud copy could not be brought up to date."
    } else {
        ""
    }
}

/// The folder a Windows game believes to be its computer.
pub fn prefix(p: &Place, r: &Roots) -> Option<PathBuf> {
    if p.runner == "steam" || p.service == "steam" && p.runner != "wine" {
        let id = appid(&p.appid)?;
        return steam_libs(&r.home)
            .into_iter()
            .map(|l| l.join(format!("steamapps/compatdata/{id}/pfx")))
            .find(|d| d.is_dir());
    }
    if p.runner != "wine" || p.config.is_empty() || p.config.contains(['/', '\\']) {
        return None;
    }
    let t = std::fs::read_to_string(r.configs.join(format!("{}.yml", p.config))).ok()?;
    let part = game_part(&t);
    let v = &part.iter().find(|x| x.0 == "prefix")?.1;
    folder_of(v, &r.home).filter(|d| d.is_dir())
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
}

struct Asker {
    cfg: Cfg,
    /// what Ludusavi calls the games that were asked about; "": it does not know it
    names: BTreeMap<String, String>,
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

impl Asker {
    fn json(&self, a: &[OsString], wait: Duration) -> Result<Value, String> {
        json(&self.cfg.program, a, wait)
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
        let id = appid(&g.place.appid).filter(|_| g.place.service == "steam");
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
            let v = self.json(&a, SHORT)?;
            let best = v["games"].as_object().and_then(|o| {
                o.iter()
                    .max_by(|a, b| score(a.1).total_cmp(&score(b.1)))
                    .map(|x| x.0.clone())
            });
            if let Some(b) = best {
                t = b;
                break;
            }
        }
        self.names.insert(mark, t.clone());
        Ok(t)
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
                let id = appid(&g.place.appid).filter(|_| g.place.service == "steam");
                let id = id.and_then(|i| i.parse::<u64>().ok());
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
            for (g, r) in new.iter().zip(l.into_iter().flatten()) {
                let Some(t) = r["findTitle"]["titles"].as_array() else {
                    continue;
                };
                if t.len() < 2 {
                    let t = t.first().and_then(Value::as_str).unwrap_or("");
                    self.names.insert(mark_of(g), t.into());
                }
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
        a.push(cloud(s).into());
        a
    }
    /// After a game nothing is backed up that Ludusavi was told to leave out: asked for one game, it would do it. An older
    /// Foyer left games out under the name they have in the library; that counts until the title is known (`titles`).
    fn after(&mut self, g: &Game, said: &dyn Fn(Said)) -> Result<String, String> {
        let s = Settings::read(&self.cfg.settings);
        let t = self.title(g, &s)?;
        let own = self.cfg.ludu.as_ref().and_then(|d| Ludu::read(d).ok());
        let left = own.map(|c| c.ignored_games()).unwrap_or_default();
        if left.contains(&t) || !s.titles.contains_key(&g.slug) && left.contains(&g.name) {
            return Err(format!("{} is left out of the backups.", g.called_first()));
        }
        self.back_up(g, said)
    }
    /// The game whose saves are looked for, at the end of what is asked.
    fn of(&self, a: &mut Vec<OsString>, g: &Game, title: &str) {
        if let Some(p) = prefix(&g.place, &self.cfg.roots) {
            a.push("--wine-prefix".into());
            a.push(p.into());
        }
        a.extend(args(&["--", title]));
    }
    /// Ludusavi finds what a game keeps in Steam's own folders only where its settings name them, and it writes them there
    /// just once, when its window is first opened. For a Steam game, and for all games, it is therefore started with a copy
    /// of its settings that has those that are missing. The settings themselves stay as they are.
    fn looking(&self, g: Option<&Game>) -> Program {
        let mut p = self.cfg.program.clone();
        let steam = g.is_none_or(|g| is_steam(&g.place));
        if let Some(d) = steam.then(|| self.with_steam()).flatten() {
            if let Some(i) = p.first.iter().position(|a| a == "--config") {
                p.first.drain(i..(i + 2).min(p.first.len()));
            }
            p.first.extend(["--config".into(), d.into()]);
        }
        p
    }
    /// The folder of that copy; none when nothing is missing.
    fn with_steam(&self) -> Option<PathBuf> {
        let c = Ludu::read(self.cfg.ludu.as_ref()?).ok()?;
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
        if more.is_empty() {
            return None;
        }
        let d = self.cfg.data.join("ludusavi");
        match c.lend(&d, &more) {
            Ok(()) => Some(d),
            Err(e) => {
                tracing::warn!("saves in Steam's folders are not looked for: {e}");
                None
            }
        }
    }
    fn back_up(&mut self, g: &Game, said: &dyn Fn(Said)) -> Result<String, String> {
        let (done, new, c) = self.one(g, said)?;
        let name = g.called();
        Ok(match (done, new) {
            (0, _) => format!("No saves of {name} were found."),
            (_, 0) => format!("The saves of {name} have not changed.{c}"),
            _ => format!("The saves of {name} are backed up.{c}"),
        })
    }
    /// Backs up one game: whether it has saves, whether they were not the same, and what the cloud did not do. How they stand
    /// now is told as after a look at them.
    fn one(&mut self, g: &Game, said: &dyn Fn(Said)) -> Result<(u64, u64, &'static str), String> {
        let s = Settings::read(&self.cfg.settings);
        let t = self.known(g, &s)?;
        let mut a = self.making(&s);
        self.with_path(&mut a, &s)?;
        self.of(&mut a, g, &t);
        let v = json(&self.looking(Some(g)), &a, ONE)?;
        let (done, new) = came_to(&v)?;
        let mut c = checked(&v, &t)?;
        if c.change != Change::Nothing {
            (c.change, c.other) = (Change::Same, 0);
        }
        said(Said::Checked(g.key.clone(), Ok(c)));
        Ok((done, new, cloud_word(&v)))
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
        checked(&json(&self.looking(Some(g)), &a, ONE)?, &t)
    }
    /// One game after the other, with a word before each; what one of them fails at does not keep the others.
    fn several(&mut self, l: &[Game], said: &dyn Fn(Said)) -> Result<String, String> {
        let (mut new, mut same, mut bad) = (0, 0, vec![]);
        let mut cloud = "";
        let mut stopped = false;
        for (i, g) in l.iter().enumerate() {
            stopped = self.stopped.load(Ordering::Relaxed) >= self.at;
            if stopped {
                break;
            }
            said(Said::Step(i, l.len(), g.called().into()));
            match self.one(g, said) {
                Ok((0, ..)) => {}
                Ok((_, n, c)) => {
                    *(if n == 0 { &mut same } else { &mut new }) += 1;
                    cloud = if c.is_empty() { cloud } else { c };
                }
                Err(e) => {
                    tracing::warn!("saves of {}: {e}", g.called());
                    bad.push((g, e));
                }
            }
        }
        let games = |n: usize| match n {
            1 => "1 game".to_string(),
            n => format!("{n} games"),
        };
        let mut t = match (new, same) {
            (0, 0) if stopped => "Nothing was backed up.".to_string(),
            (0, 0) => "No saves were found.".to_string(),
            (0, _) => "Every save is as in its last backup.".to_string(),
            (n, _) => format!("{} backed up.", games(n)),
        };
        if stopped {
            t.insert_str(0, "Stopped. ");
        }
        match bad.as_slice() {
            [] => Ok(t + cloud),
            [(g, e)] => Err(format!("{t} {} was not: {e}", g.called_first())),
            l => Err(format!(
                "{t} {} were not, {} among them.",
                games(l.len()),
                l[0].0.called()
            )),
        }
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
        json(&self.looking(Some(g)), &a, ONE)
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
    fn all(&mut self) -> Result<String, String> {
        self.need_list()?;
        let s = Settings::read(&self.cfg.settings);
        let mut a = self.making(&s);
        self.with_path(&mut a, &s)?;
        let v = json(&self.looking(None), &a, ALL)?;
        let c = cloud_word(&v);
        Ok(match came_to(&v)? {
            (0, _) => "No saves were found.".into(),
            (n, 0) => format!("The saves of {n} games have not changed.{c}"),
            (n, 1) => {
                format!("The saves of {n} games are backed up, one of them new or changed.{c}")
            }
            (n, m) => {
                format!("The saves of {n} games are backed up, {m} of them new or changed.{c}")
            }
        })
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
fn cloud(s: &Settings) -> &'static str {
    match s.place == "ludusavi" && s.cloud {
        true => "--cloud-sync",
        false => "--no-cloud-sync",
    }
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
                    Job::BackUp(g, true) => a.after(g, &said),
                    Job::BackUp(g, false) => a.back_up(g, &said),
                    Job::Several(l) => a.several(l, &said),
                    Job::Restore(g, id) => a.restore(g, id, false),
                    Job::Undo(g, id) => a.restore(g, id, true),
                    Job::Mark {
                        title,
                        id,
                        lock,
                        comment,
                    } => a.mark(title, id, *lock, comment.as_deref()),
                    Job::All => a.all(),
                    Job::Update => a.update(),
                };
                match &out {
                    Ok(t) => tracing::info!("saves, {}: {t}", j.kind()),
                    Err(e) => tracing::warn!("saves, {}: {e}", j.kind()),
                }
                // what there is of it is another thing now
                let again = match &j {
                    Job::BackUp(g, _) | Job::Restore(g, _) | Job::Undo(g, _) => Some(g.clone()),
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
