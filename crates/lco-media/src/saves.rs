//! Backups of the games' saves, made by Ludusavi: its program is asked, one thing after the other, on a thread of its own.
//! Ludusavi's own settings are changed only in ludusavi.rs, when asked to. SPDX-License-Identifier: GPL-3.0-only
use crate::data;
use crate::facts::disk::{Place, Roots, game_part};
use crate::facts::sources::appid;
use crate::ludusavi::Config as Ludu;
use serde_json::Value;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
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
    let mut child = Command::new(&p.path)
        .args(&p.first)
        .args(args)
        .stdin(Stdio::null())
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
    // it also answers in JSON when it ends badly, and says there what went wrong
    let (out, err, _) = run(p, args, wait)?;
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

#[derive(Debug, Clone, PartialEq)]
pub enum Job {
    /// what backups there are of a game
    Look(Game),
    /// what Ludusavi calls the games of one name; `true`: and whether that name is a title of Ludusavi's too, of another game
    Titles(Vec<Game>, bool),
    /// `true`: nobody asked for it, the game ended
    BackUp(Game, bool),
    Restore(Game, String),
    All,
    /// Ludusavi's list of what saves which game has
    Update,
}

impl Job {
    pub fn kind(&self) -> &'static str {
        match self {
            Job::Look(_) => "look",
            Job::Titles(..) => "titles",
            Job::BackUp(..) => "back-up",
            Job::Restore(..) => "restore",
            Job::All => "all",
            Job::Update => "update",
        }
    }
    pub fn key(&self) -> &str {
        match self {
            Job::Look(g) | Job::BackUp(g, _) | Job::Restore(g, _) => &g.key,
            _ => "",
        }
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
    /// a job ended: what is said of it
    Done(Job, Result<String, String>),
}

/// When a backup was made, as it is told: 2 December 2026, 01:22
pub fn when_text(t: i64) -> String {
    let (y, m, d, h, min) = data::local(t);
    format!("{d} {} {y}, {h:02}:{min:02}", data::month_name(m))
}

/// 2026-12-01T22:18:15.123Z
fn seconds(t: &str) -> Option<i64> {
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

struct Asker {
    cfg: Cfg,
    /// what Ludusavi calls the games that were asked about; "": it does not know it
    names: BTreeMap<String, String>,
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
        let mark = format!("{}\n{}", g.slug, g.name);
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
        match self.path(&s) {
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
            return Err(format!("Ludusavi does not know {}.", g.name));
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
    fn after(&mut self, g: &Game) -> Result<String, String> {
        let s = Settings::read(&self.cfg.settings);
        let t = self.title(g, &s)?;
        let own = self.cfg.ludu.as_ref().and_then(|d| Ludu::read(d).ok());
        let left = own.map(|c| c.ignored_games()).unwrap_or_default();
        if left.contains(&t) || !s.titles.contains_key(&g.slug) && left.contains(&g.name) {
            return Err(format!("{} is left out of the backups.", g.name));
        }
        self.back_up(g)
    }
    fn back_up(&mut self, g: &Game) -> Result<String, String> {
        let s = Settings::read(&self.cfg.settings);
        let t = self.known(g, &s)?;
        let mut a = self.making(&s);
        self.with_path(&mut a, &s)?;
        if let Some(p) = prefix(&g.place, &self.cfg.roots) {
            a.push("--wine-prefix".into());
            a.push(p.into());
        }
        a.extend(args(&["--", &t]));
        let v = self.json(&a, ONE)?;
        let (done, new) = came_to(&v)?;
        let c = cloud_word(&v);
        Ok(match (done, new) {
            (0, _) => format!("No saves of {} were found.", g.name),
            (_, 0) => format!("The saves of {} have not changed.{c}", g.name),
            _ => format!("The saves of {} are backed up.{c}", g.name),
        })
    }
    /// What is there now is copied first; when that fails nothing is touched.
    fn restore(&mut self, g: &Game, id: &str) -> Result<String, String> {
        let s = Settings::read(&self.cfg.settings);
        let t = self.known(g, &s)?;
        let f = self.found(g)?;
        if !f.backups.iter().any(|b| b.id == id) {
            return Err("That backup is not there any more.".into());
        }
        let safe = self.cfg.data.join("saves-before-restore");
        std::fs::create_dir_all(&safe).map_err(|e| e.to_string())?;
        let mut a = args(&["--no-manifest-update", "backup", "--api", "--force"]);
        a.extend(args(&["--format", "simple", "--differential-limit", "0"]));
        a.extend(args(&["--full-limit", &SAFETY.to_string()]));
        a.extend(args(&["--no-cloud-sync", "--path"]));
        a.push(safe.into());
        if let Some(p) = prefix(&g.place, &self.cfg.roots) {
            a.push("--wine-prefix".into());
            a.push(p.into());
        }
        a.extend(args(&["--", &t]));
        self.json(&a, ONE).and_then(|v| came_to(&v)).map_err(|e| {
            format!("Nothing was restored: the saves of now could not be copied first. {e}")
        })?;
        let mut a = args(&["--no-manifest-update", "restore", "--api", "--force"]);
        a.extend(args(&["--no-cloud-sync", "--backup", id]));
        if let Some(p) = self.path(&s) {
            a.push("--path".into());
            a.push(p.into());
        }
        a.extend(args(&["--", &t]));
        match came_to(&self.json(&a, ONE)?)? {
            (0, _) => Err("Nothing was restored.".into()),
            _ => Ok(format!("The saves of {} are restored.", g.name)),
        }
    }
    fn all(&mut self) -> Result<String, String> {
        self.need_list()?;
        let s = Settings::read(&self.cfg.settings);
        let mut a = self.making(&s);
        self.with_path(&mut a, &s)?;
        let v = self.json(&a, ALL)?;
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
    tx: Sender<Job>,
}

impl Saves {
    pub fn new(cfg: Cfg, said: impl Fn(Said) + Send + 'static) -> Saves {
        let (tx, rx): (_, Receiver<Job>) = channel();
        let work = move || {
            let mut a = Asker {
                cfg,
                names: BTreeMap::new(),
            };
            while let Ok(j) = rx.recv() {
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
                    Job::BackUp(g, true) => a.after(g),
                    Job::BackUp(g, false) => a.back_up(g),
                    Job::Restore(g, id) => a.restore(g, id),
                    Job::All => a.all(),
                    Job::Update => a.update(),
                };
                match &out {
                    Ok(t) => tracing::info!("saves, {}: {t}", j.kind()),
                    Err(e) => tracing::warn!("saves, {}: {e}", j.kind()),
                }
                // what there is of it is another thing now
                let again = match &j {
                    Job::BackUp(g, _) | Job::Restore(g, _) => Some(g.clone()),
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
        Saves { tx }
    }
    pub fn ask(&self, j: Job) {
        let _ = self.tx.send(j);
    }
}

#[cfg(test)]
#[path = "saves_tests.rs"]
mod tests;
