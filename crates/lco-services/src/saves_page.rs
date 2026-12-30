//! The page "Save backups": how the saves of every game stand beside their backups, what there is of them, and the words for
//! it. Nothing is read or asked here. SPDX-License-Identifier: GPL-3.0-only

use lco_core::captures;
use lco_core::downloads::size_text;
use lco_media::data::{day_number, local, played_text};
use lco_media::save_rule::{BY_HAND, Rule, games_of, platform_name};
use lco_media::save_shelf::{Copy, Diff, Kept};
use lco_media::saves::{Change, Check, Game, Settings, Which};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// A look at a game's saves counts so long, if it was not played since.
const FRESH: i64 = 24 * 3600;
/// so many days are in the strip of the overview
pub const DAYS: usize = 30;
/// so many games are named in the bar of what takes the space
const PARTS: usize = 4;
/// so many of the newest backups are listed on the overview
const LATEST: usize = 5;
/// so many backups of a game are told beside the list of games
const FEW: usize = 3;

// ---- what is known

/// A game of the library.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    pub game: Game,
    /// where it is from (`save_rule::platform`)
    pub from: String,
    /// when it was last played (seconds since 1970; 0: never) and how long in all
    pub last: i64,
    pub seconds: i64,
}

/// What the last look at a game's saves said, and when that was.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Seen {
    pub at: i64,
    /// how the game stood then: a play since makes the look an old one
    pub last: i64,
    pub seconds: i64,
    /// "new" | "other" | "same" | "" (no saves)
    pub change: String,
    pub files: usize,
    pub bytes: u64,
    pub other: usize,
    pub saved: i64,
    pub folder: PathBuf,
    /// it has saves, in this folder, and the user left that out; or unticked each of them in Ludusavi's own window
    pub left: PathBuf,
    pub unticked: bool,
}

impl Seen {
    pub fn new(c: &Check, e: &Entry, now: i64) -> Seen {
        Seen {
            at: now,
            last: e.last,
            seconds: e.seconds,
            change: match c.change {
                Change::Nothing => "",
                Change::New => "new",
                Change::Other => "other",
                Change::Same => "same",
            }
            .into(),
            files: c.files,
            bytes: c.bytes,
            other: c.other,
            saved: c.saved,
            folder: c.folder.clone(),
            left: c.left.clone(),
            unticked: c.unticked,
        }
    }
}

/// What is kept from one opening of the page to the next, so that it stands at once.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// the folder of the backups it was about
    pub folder: PathBuf,
    /// what Ludusavi calls the games, by their key; "": it does not know them
    pub titles: BTreeMap<String, String>,
    pub seen: BTreeMap<String, Seen>,
    /// the folders and files that were left out when they were looked at (`ludusavi::Config::places_out`)
    pub out: String,
}

impl Memory {
    pub fn read(file: &Path) -> Memory {
        std::fs::read_to_string(file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }
    pub fn keep(&self, file: &Path) -> std::io::Result<()> {
        let t = serde_json::to_string(self).map_err(std::io::Error::other)?;
        let new = file.with_extension("new");
        std::fs::write(&new, t)?;
        std::fs::rename(&new, file)
    }
}

/// All that the page is made from.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Known {
    pub games: Vec<Entry>,
    pub memory: Memory,
    /// the backups there are, and the copies that were made before one was restored
    pub shelf: Vec<Kept>,
    pub safe: Vec<Kept>,
    /// the titles the user left out of the backups
    pub out: BTreeSet<String>,
    /// the platforms that are left out as a whole, and what of them is not
    pub rule: Rule,
    /// The titles (or names, while those are not known) of all games that are not left out with their platform, the hidden ones too. A copy
    /// from one that is left out is backed up as well then.
    pub stays: BTreeSet<String>,
    /// the games, by their key, that have no backup and whose saves are left to the cloud of their store
    pub clouds: BTreeSet<String>,
    /// the games, by their key, whose Windows folder lies in one that is left out, and that one: then so are its saves, as
    /// far as can be said before the first look at them
    pub far: BTreeMap<String, PathBuf>,
    pub set: Settings,
    /// the bytes that are free where the backups lie
    pub free: Option<u64>,
    /// so many games have their saves on the drive of the backups, of so many that were looked at
    pub same_drive: (usize, usize),
    /// when Ludusavi's list of games was last fetched; 0: not known
    pub list: i64,
    /// so many hidden games are backed up with the others; they are not told of here
    pub hidden: usize,
    /// the groups of games that are left out (`group_rows`) whose games are shown
    pub open: BTreeSet<String>,
    pub now: i64,
}

/// How the saves of a game stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stand {
    /// it has saves and no backup
    Never,
    /// saved since its last backup
    Changed,
    /// as in its last backup
    Safe,
    /// no saves of it were found
    Nothing,
    /// Ludusavi does not know the game
    Unknown,
    /// the user left it out
    Out,
    /// what Ludusavi calls it was not asked yet
    Open,
}

impl Stand {
    /// The word of the theme API.
    pub fn word(self) -> &'static str {
        match self {
            Stand::Never => "never",
            Stand::Changed => "changed",
            Stand::Safe => "safe",
            Stand::Nothing => "none",
            Stand::Unknown => "unknown",
            Stand::Out => "out",
            Stand::Open => "",
        }
    }
    pub fn needs(self) -> bool {
        matches!(self, Stand::Never | Stand::Changed)
    }
}

/// What the user left out, so that a game is not backed up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Left<'a> {
    /// all games from there
    From(&'a str),
    Game,
    /// its store keeps its saves
    Cloud,
    /// the folder its saves are in
    Folder(&'a Path),
    /// each of its files, in Ludusavi's own window
    Files,
}

impl Known {
    /// What Ludusavi calls a game; "": it does not know it. While it was not asked, a backup that goes by the very name of
    /// the game is taken for its own.
    pub fn title(&self, key: &str) -> Option<&str> {
        if let Some(t) = self.memory.titles.get(key) {
            return Some(t);
        }
        let name = &self.entry(key)?.game.name;
        let mut l = self.shelf.iter().map(|k| k.title.as_str());
        l.find(|t| t == name)
    }
    /// The backups of a game, if it has any.
    pub fn kept(&self, key: &str) -> Option<&Kept> {
        let t = self.title(key).filter(|t| !t.is_empty())?;
        self.shelf.iter().find(|k| k.title == t)
    }
    pub fn entry(&self, key: &str) -> Option<&Entry> {
        self.games.iter().find(|e| e.game.key == key)
    }
    /// The last look at its saves, while it still holds: the game was not played since, and no backup came or went.
    pub fn seen(&self, e: &Entry) -> Option<&Seen> {
        let s = self.memory.seen.get(&e.game.key)?;
        let newest = self.kept(&e.game.key).map_or(0, |k| k.copies[0].at);
        let fits = match s.change.as_str() {
            "same" | "other" => newest > 0,
            "new" => newest == 0,
            _ => true,
        };
        (s.last == e.last
            && s.seconds == e.seconds
            && (0..FRESH).contains(&(self.now - s.at))
            && newest <= s.at
            && fits)
            .then_some(s)
    }
    /// The user left all of the game out: with its platform, by itself, or to its store. (An older Foyer did the second by the name it has
    /// in the library.)
    pub fn whole_out<'a>(&self, g: &Game, from: &'a str) -> Option<Left<'a>> {
        let title = self.title(&g.key).unwrap_or("");
        let called = if title.is_empty() { &g.name } else { title };
        if self.rule.takes(from, g, title, &self.set) && !self.stays.contains(called) {
            return Some(Left::From(from));
        }
        let named = !self.set.titles.contains_key(&g.slug) && self.out.contains(&g.name);
        if named || self.out.contains(title) {
            return Some(Left::Game);
        }
        self.clouds.contains(&g.key).then_some(Left::Cloud)
    }
    /// What the user left out of a game that is not backed up for that. A look that found it counts however old it is, until
    /// the next one says otherwise: it is another thing only when the settings are, and then all looks are made anew, or when
    /// the game saved something elsewhere (`to_look`).
    pub fn left<'a>(&'a self, e: &'a Entry) -> Option<Left<'a>> {
        let g = &e.game;
        if let Some(l) = self.whole_out(g, &e.from) {
            return Some(l);
        }
        match self.memory.seen.get(&g.key) {
            Some(s) if s.unticked => Some(Left::Files),
            Some(s) if !s.left.as_os_str().is_empty() => Some(Left::Folder(&s.left)),
            // some of them lie elsewhere
            Some(s) if s.files > 0 => None,
            _ => self.far.get(&g.key).map(|p| Left::Folder(p)),
        }
    }
    /// How it stands: by the last look at its saves, or, until there is one, by when it was played and backed up.
    pub fn stand(&self, e: &Entry) -> Stand {
        let Some(title) = self.title(&e.game.key) else {
            return Stand::Open;
        };
        // (this comes first: nothing of such a game would be backed up if Ludusavi knew it)
        if self.left(e).is_some() {
            return Stand::Out;
        }
        if title.is_empty() {
            return Stand::Unknown;
        }
        if let Some(s) = self.seen(e) {
            return match s.change.as_str() {
                "same" => Stand::Safe,
                "other" => Stand::Changed,
                "new" => Stand::Never,
                _ => Stand::Nothing,
            };
        }
        match self.kept(&e.game.key) {
            Some(k) if k.copies[0].at >= e.last => Stand::Safe,
            Some(_) => Stand::Changed,
            None if e.last > 0 => Stand::Never,
            None => Stand::Nothing,
        }
    }
    /// The games a look is still owed, the likeliest to need a backup first.
    pub fn to_look(&self) -> Vec<&Entry> {
        // whether a game has saves besides those that are left out is looked for once, and again when it was played: that look
        // is a slow one
        let once = |e: &Entry| {
            let had = self.memory.seen.get(&e.game.key);
            self.whole_out(&e.game, &e.from).is_none()
                && had.is_none_or(|s| (s.last, s.seconds) != (e.last, e.seconds))
                && self.title(&e.game.key) != Some("")
        };
        let mut l: Vec<(Stand, i64, &Entry)> = self
            .games
            .iter()
            .filter(|e| self.seen(e).is_none())
            .map(|e| (self.stand(e), -e.last, e))
            .filter(|x| match x.0 {
                Stand::Open | Stand::Unknown => false,
                Stand::Out => once(x.2),
                _ => true,
            })
            .collect();
        l.sort_by_key(|x| (x.0, x.1));
        l.into_iter().map(|x| x.2).collect()
    }
    /// The games "Back up all games" goes through: those that need it first, so that stopping early does the most.
    pub fn to_back_up(&self) -> Vec<&Entry> {
        let mut l: Vec<(Stand, i64, &Entry)> = self
            .games
            .iter()
            .map(|e| (self.stand(e), -e.last, e))
            .filter(|x| !matches!(x.0, Stand::Open | Stand::Unknown | Stand::Out))
            .collect();
        l.sort_by_key(|x| (x.0, x.1));
        // two games of the library may be one for Ludusavi
        let mut had = BTreeSet::new();
        l.retain(|x| had.insert(self.title(&x.2.game.key).unwrap_or("").to_string()));
        l.into_iter().map(|x| x.2).collect()
    }
    fn all_on(&self) -> bool {
        self.set.on && !self.nowhere()
    }
    /// It has a backup, and no saves of it were found: a new PC, or they are lost. What the backups are for.
    fn lost(&self, e: &Entry) -> bool {
        self.stand(e) == Stand::Nothing && self.kept(&e.game.key).is_some()
    }
    /// A folder of one's own was chosen, and none was typed in yet.
    pub fn nowhere(&self) -> bool {
        self.set.place == "own" && self.set.folder.is_empty()
    }
    /// The backups of games that are not in the library any more; and where only copies are left that were made before one of them
    /// was restored, those.
    fn gone(&self) -> Vec<&Kept> {
        // (the title of a game that has left the library a moment ago is still there)
        let l = self.games.iter();
        let mut known: BTreeSet<&str> = l.filter_map(|e| self.title(&e.game.key)).collect();
        let l = self.shelf.iter().chain(&self.safe);
        l.filter(|k| known.insert(&k.title)).collect()
    }
    /// What was seen of the saves of this game counts no more, by whatever names the library has it: the backups are of its title.
    pub fn forget(&mut self, key: &str, title: &str) {
        let Memory { titles, seen, .. } = &mut self.memory;
        seen.retain(|k, _| k != key && titles.get(k).is_none_or(|t| t.is_empty() || t != title));
    }
    /// Every title was asked for: before that a backup may be of a game whose title is not known yet.
    fn asked(&self) -> bool {
        self.games.iter().all(|e| self.title(&e.game.key).is_some())
    }
    fn newest(&self) -> Option<(&Kept, &Copy)> {
        let l = self.shelf.iter().map(|k| (k, &k.copies[0]));
        l.max_by_key(|x| x.1.at)
    }
    fn disk(&self) -> u64 {
        self.shelf.iter().map(Kept::disk).sum()
    }
}

// ---- words

pub fn count(n: usize, one: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n if one == "copy" => format!("{n} copies"),
        n => format!("{n} {one}s"),
    }
}
fn time(t: i64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(t.max(0) as u64)
}
/// "Today 19:28", "21 Dec 23:57"
pub fn when(t: i64, now: i64) -> String {
    captures::when_text(time(t), time(now))
}
/// The same in the middle of a sentence.
fn when_in(t: i64, now: i64) -> String {
    let t = when(t, now);
    match t.strip_prefix("Today ") {
        Some(c) => format!("today at {c}"),
        None => match t.strip_prefix("Yesterday ") {
            Some(c) => format!("yesterday at {c}"),
            None => format!("on {t}"),
        },
    }
}
/// How long ago: "just now", "5 min ago", "3 h ago", "yesterday", "12 days ago", "21 Aug"
pub fn ago(t: i64, now: i64) -> String {
    let day = |t: i64| {
        let x = local(t);
        day_number(x.0, x.1, x.2)
    };
    let s = now - t;
    match (s, day(now) - day(t)) {
        (i64::MIN..60, _) => "just now".into(),
        (60..3600, _) => format!("{} min ago", s / 60),
        (_, 0) => format!("{} h ago", s / 3600),
        // a night is not a day: what was made at eleven is no "yesterday" at two
        _ if s < 6 * 3600 => format!("{} h ago", s / 3600),
        (_, ..=1) => "yesterday".into(),
        (_, n @ 2..=60) => format!("{n} days ago"),
        _ => captures::day_text(time(t), time(now)),
    }
}
/// What is other than in the backup before: "3 new, 12 changed, 1 gone"
pub fn diff_text(d: Option<Diff>) -> String {
    let Some(d) = d else {
        return "The first one".into();
    };
    let l = [(d.new, "new"), (d.changed, "changed"), (d.gone, "gone")];
    let l: Vec<String> = l
        .iter()
        .filter(|x| x.0 > 0)
        .map(|x| format!("{} {}", x.0, x.1))
        .collect();
    match l.is_empty() {
        true => "Nothing changed".into(),
        false => l.join(", "),
    }
}
/// The system a backup was made on, only when it is not this one.
fn made_on(os: &str) -> &str {
    match os {
        "" | "linux" => "",
        "windows" => "Windows",
        "mac" => "Mac",
        o => o,
    }
}
/// Two or three names in a sentence, or how many there are.
fn names(l: &[&str]) -> String {
    match l {
        [] => String::new(),
        [a] => a.to_string(),
        [a, b] => format!("{a} and {b}"),
        [a, b, c] => format!("{a}, {b} and {c}"),
        [a, rest @ ..] => format!("{a} and {} others", rest.len()),
    }
}
/// A folder as it is told: the home folder short, and of a Windows game only what is in its own computer.
pub fn folder_text(p: &Path, home: &Path) -> String {
    let t = p.to_string_lossy();
    if let Some((_, r)) = t.split_once("/drive_c/") {
        let r = match r.strip_prefix("users/").and_then(|r| r.split_once('/')) {
            Some((_, r)) => r,
            None => r,
        };
        return r.to_string();
    }
    match p.strip_prefix(home) {
        Ok(r) if !home.as_os_str().is_empty() => format!("~/{}", r.display()),
        _ => t.into(),
    }
}

// ---- the page

/// A label, a value and a small word under it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fact {
    pub label: String,
    pub value: String,
    pub note: String,
    pub tone: &'static str,
}
fn fact(label: &str, value: String, note: String) -> Fact {
    Fact {
        label: label.into(),
        value,
        note,
        tone: "",
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Line {
    /// "head" | "game" | "action"
    pub kind: &'static str,
    /// a game's key, `gone:<title>`, or the word of an action
    pub id: String,
    pub name: String,
    pub side: String,
    pub note: String,
    pub state: &'static str,
    pub sign: &'static str,
    pub dim: bool,
}
fn head(name: &str, n: usize) -> Line {
    Line {
        kind: "head",
        name: name.into(),
        side: if n > 0 { n.to_string() } else { String::new() },
        ..Default::default()
    }
}
fn action(id: &str, name: &str, side: String, sign: &'static str) -> Line {
    Line {
        kind: "action",
        id: id.into(),
        name: name.into(),
        side,
        sign,
        ..Default::default()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Day {
    pub share: f32,
    pub count: usize,
    pub label: String,
    /// the number over the day with the most: the measure of all others
    pub top: String,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Part {
    pub share: f32,
    pub label: String,
    pub value: String,
    /// all games that are not named, together
    pub rest: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Overview {
    /// how many of the games with saves are backed up, of 1; below 0: there are none
    pub ring: f32,
    pub ring_text: String,
    pub ring_note: String,
    pub verdict: String,
    pub tone: &'static str,
    pub lines: Vec<String>,
    pub facts: Vec<Fact>,
    pub days: Vec<Day>,
    pub days_side: String,
    pub parts: Vec<Part>,
    pub parts_side: String,
    pub note: String,
}

/// What is under way.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Work {
    /// something is being copied: "all" (several games), "one" or ""
    pub kind: &'static str,
    /// so many games are dealt with, of so many; the one that is next
    pub at: usize,
    pub of: usize,
    pub name: String,
}
impl Work {
    pub fn text(&self) -> String {
        match self.kind {
            "all" => format!("Backing up {} · {} of {}", self.name, self.at + 1, self.of),
            "one" => self.name.clone(),
            _ => String::new(),
        }
    }
    /// of 1; below 0: not known
    pub fn share(&self) -> f32 {
        match self.kind {
            "all" if self.of > 0 => self.at as f32 / self.of as f32,
            _ => -1.0,
        }
    }
}

fn mode(s: &Settings) -> &'static str {
    match (s.on, s.after) {
        (false, _) => "Off",
        (_, true) => "After each game",
        _ => "When I ask",
    }
}

/// The line of the page's tile, and at the right of its title.
pub fn line(k: &Known) -> String {
    if !k.set.on {
        return "Off".into();
    }
    match k.shelf.len() {
        0 => "No backups yet".into(),
        n => format!("{} · {}", count(n, "game"), size_text(k.disk())),
    }
}
/// The tile's: what needs a look comes first.
pub fn tile_line(k: &Known) -> String {
    let n = k.games.iter().filter(|e| k.stand(e).needs()).count();
    match k.all_on() {
        true if n == 1 => "1 game needs a backup".into(),
        true if n > 1 => format!("{n} games need a backup"),
        _ => line(k),
    }
}

pub fn overview(k: &Known) -> Overview {
    let all: Vec<(Stand, &Entry)> = k.games.iter().map(|e| (k.stand(e), e)).collect();
    let of = |s: Stand| -> Vec<&str> {
        let l = all.iter().filter(|x| x.0 == s);
        l.map(|x| x.1.game.name.as_str()).collect()
    };
    let (never, changed, safe) = (of(Stand::Never), of(Stand::Changed), of(Stand::Safe));
    let lost = k.games.iter().filter(|e| k.lost(e));
    let lost: Vec<&str> = lost.map(|e| e.game.name.as_str()).collect();
    let need = never.len() + changed.len();
    let with = need + safe.len();
    let mut o = Overview {
        ring: -1.0,
        ..Default::default()
    };
    if with > 0 {
        o.ring = safe.len() as f32 / with as f32;
        o.ring_text = format!("{}/{with}", safe.len());
        o.ring_note = "safe".into();
    }
    let made = match (k.set.on, k.set.after) {
        (true, true) => "Foyer backs up a game when you close it.",
        (true, false) => "Foyer only backs up when you ask for it.",
        _ => "",
    };
    // (a hidden game that is backed up is not told of, but nobody says then that none is)
    let none = !k.games.is_empty() && k.hidden == 0;
    let none = none && k.games.iter().all(|e| k.stand(e) == Stand::Out);
    let mut lines = vec![];
    (o.verdict, o.tone) = if !k.set.on {
        lines.push("Nothing is backed up until you turn them on.".to_string());
        ("Save backups are off".into(), "warn")
    } else if k.nowhere() {
        lines.push("Choose the folder they go to in the settings.".into());
        ("No folder is chosen".into(), "warn")
    } else if need > 0 {
        if !never.is_empty() {
            let was = if never.len() == 1 { "was" } else { "were" };
            lines.push(format!("{} {was} never backed up.", names(&never)));
        }
        if !changed.is_empty() {
            let has = if changed.len() == 1 { "has" } else { "have" };
            lines.push(format!("{} {has} newer saves.", names(&changed)));
        }
        let t = match need {
            1 => "1 game needs a backup".to_string(),
            n => format!("{n} games need a backup"),
        };
        (t, "warn")
    } else if !safe.is_empty() {
        lines.push("Every save is as in its last backup.".into());
        ("Your saves are safe".into(), "good")
    } else if !k.shelf.is_empty() {
        // (before Ludusavi was asked what it calls the games, nothing is said of their saves)
        if k.asked() {
            let left = k.games.iter().filter(|e| k.kept(&e.game.key).is_some());
            let left = left.filter(|e| k.stand(e) == Stand::Out);
            let left: Vec<&str> = left.map(|e| e.game.name.as_str()).collect();
            lines.push(match (lost.len(), left.len()) {
                (0, 0) => "None of them belongs to a game in your library.".into(),
                (0, n) => {
                    let is = if n == 1 { "is" } else { "are" };
                    format!("{} {is} left out of the backups.", names(&left))
                }
                (_, 0) => "No saves of them were found here.".into(),
                (1, _) => format!("{} has a backup, but no saves here.", names(&lost)),
                _ => format!("{} have a backup, but no saves here.", names(&lost)),
            });
        }
        if !lost.is_empty() {
            lines.push("Open a game to put its backup back.".into());
        }
        (format!("Backups of {}", count(k.shelf.len(), "game")), "")
    } else if none {
        lines.push("Nothing is backed up.".into());
        lines.push("What is left out is chosen in the settings.".into());
        ("Every game is left out".into(), "warn")
    } else {
        lines.push("Play a game and save: its backup shows up here.".into());
        ("No saves yet".into(), "")
    };
    if with > 0 && lines.len() < 2 && !lost.is_empty() && k.all_on() {
        let has = if lost.len() == 1 { "has" } else { "have" };
        lines.push(format!(
            "{} {has} a backup, but no saves here.",
            names(&lost)
        ));
    }
    if lines.len() < 2 && !made.is_empty() {
        lines.push(made.into());
    }
    o.lines = lines;

    let copies: usize = k.shelf.iter().map(|x| x.copies.len()).sum();
    let most = k.set.full as usize * (1 + k.set.small as usize);
    let each = format!("up to {most} each");
    let free = k.free.map(|b| format!("{} free", size_text(b)));
    let last = k.newest();
    o.facts = vec![
        fact("Games", k.shelf.len().to_string(), "with a backup".into()),
        fact("Backups", copies.to_string(), each),
        fact("Size", size_text(k.disk()), free.unwrap_or_default()),
        fact(
            "Last backup",
            last.map(|x| ago(x.1.at, k.now)).unwrap_or("None".into()),
            last.map(|x| k.called(x.0).to_string()).unwrap_or_default(),
        ),
    ];
    o.days = days(k);
    let n: usize = o.days.iter().map(|d| d.count).sum();
    o.days_side = format!("{} in {DAYS} days", count(n, "backup"));
    o.parts = parts(k);
    o.parts_side = size_text(k.disk());
    let (same, looked) = k.same_drive;
    o.note = match (same, looked) {
        (0, 0) => String::new(),
        (0, _) => "They are on another drive than your saves, so they outlast it.".into(),
        (n, m) if n == m => {
            "They are on the same drive as your saves: if it breaks, both are gone. A folder on another drive is safer.".into()
        }
        (n, _) => format!(
            "For {} they are on the same drive as the saves: if it breaks, both are gone. A folder on another drive is safer.",
            count(n, "game")
        ),
    };
    o
}

impl Known {
    /// What the backups' game is called here.
    fn called<'a>(&'a self, k: &'a Kept) -> &'a str {
        let l = self.memory.titles.iter().filter(|t| *t.1 == k.title);
        let mut l = l.filter_map(|t| self.entry(t.0));
        l.next().map_or(&k.title, |e| &e.game.name)
    }
}

/// The backups there are by the day they were made, the oldest day first.
fn days(k: &Known) -> Vec<Day> {
    let day = |t: i64| local(t);
    let same = |a: (i32, u32, u32, u32, u32), b: (i32, u32, u32, u32, u32)| {
        (a.0, a.1, a.2) == (b.0, b.1, b.2)
    };
    // the middle of today, and back by whole days: a change of the clock is an hour, not a day
    let n = day(k.now);
    let noon = k.now - (n.3 as i64 * 3600 + n.4 as i64 * 60) + 12 * 3600;
    let all: Vec<_> = k
        .shelf
        .iter()
        .flat_map(|x| x.copies.iter().map(|c| day(c.at)))
        .collect();
    let mut l: Vec<Day> = (0..DAYS)
        .rev()
        .map(|back| {
            let t = noon - back as i64 * 86_400;
            Day {
                count: all.iter().filter(|a| same(**a, day(t))).count(),
                label: match back {
                    0 => "Today".into(),
                    n if n % 7 == 0 => captures::day_text(time(t), time(k.now)),
                    _ => String::new(),
                },
                ..Default::default()
            }
        })
        .collect();
    let most = l.iter().map(|d| d.count).max().unwrap_or(0).max(1);
    for d in &mut l {
        d.share = d.count as f32 / most as f32;
    }
    // (the last of them, where several days have as many)
    if let Some(d) = l.iter_mut().rev().find(|d| d.count == most) {
        d.top = most.to_string();
    }
    l
}

/// The games whose backups take the most, and all others as one.
fn parts(k: &Known) -> Vec<Part> {
    let all = k.disk();
    if all == 0 {
        return vec![];
    }
    let mut l: Vec<(u64, &str)> = k.shelf.iter().map(|x| (x.disk(), k.called(x))).collect();
    l.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
    let part = |b: u64, t: &str| Part {
        share: (b as f64 / all as f64) as f32,
        label: t.into(),
        value: size_text(b),
        rest: false,
    };
    // one more is named rather than called "others"
    let named = if l.len() <= PARTS + 1 { l.len() } else { PARTS };
    let mut o: Vec<Part> = l[..named].iter().map(|x| part(x.0, x.1)).collect();
    if l.len() > named {
        let rest = l[named..].iter().map(|x| x.0).sum();
        o.push(Part {
            rest: true,
            ..part(rest, &format!("{} others", l.len() - named))
        });
    }
    o
}

fn game_line(k: &Known, e: &Entry) -> Line {
    let s = k.stand(e);
    let kept = k.kept(&e.game.key);
    let last = kept.map(|x| ago(x.copies[0].at, k.now));
    Line {
        kind: "game",
        id: e.game.key.clone(),
        name: e.game.name.clone(),
        side: match s {
            Stand::Never => "never".into(),
            Stand::Changed => "newer saves".into(),
            _ => last.unwrap_or_default(),
        },
        note: kept.map(kept_text).unwrap_or_default(),
        state: s.word(),
        dim: matches!(
            s,
            Stand::Unknown | Stand::Out | Stand::Nothing | Stand::Open
        ) && !k.lost(e),
        ..Default::default()
    }
}
/// "4 backups · 611 MB"
fn kept_text(k: &Kept) -> String {
    let n = count(k.copies.len(), "backup");
    format!("{n} · {}", size_text(k.disk()))
}
fn gone_line(k: &Known, x: &Kept) -> Line {
    let safety = k.safe.iter().any(|s| std::ptr::eq(s, x));
    Line {
        kind: "game",
        id: format!("gone:{}", x.title),
        name: x.title.clone(),
        side: ago(x.copies[0].at, k.now),
        note: match safety {
            true => format!(
                "{} · {}",
                count(x.copies.len(), "copy"),
                size_text(x.disk())
            ),
            false => kept_text(x),
        },
        state: "safe",
        dim: true,
        ..Default::default()
    }
}

/// The list beside the overview: what can be done, what needs a backup, and the newest backups.
pub fn overview_rows(k: &Known, w: &Work) -> Vec<Line> {
    let mut l = vec![head("What you can do", 0)];
    let set = |t: &str| action("settings", "Settings", t.into(), "settings");
    if !k.set.on {
        l.push(action("on", "Turn save backups on", String::new(), "saves"));
        l.push(set(mode(&k.set)));
    } else if k.nowhere() {
        l.push(set("Choose a folder"));
    } else {
        let (shown, hidden) = (k.to_back_up().len(), k.hidden);
        if w.kind == "all" {
            let side = format!("{} of {}", w.at + 1, w.of);
            l.push(action("stop", "Stop after this game", side, "stop"));
        } else if shown + hidden > 0 {
            let side = match (shown, hidden) {
                (n, 0) => count(n, "game"),
                (0, h) => format!("{h} hidden"),
                (n, h) => format!("{n} + {h} hidden"),
            };
            l.push(action("all", "Back up all games", side, "saves"));
        }
        l.push(set(mode(&k.set)));
    }
    let list = match k.list {
        0 => String::new(),
        t => format!("from {}", captures::day_text(time(t), time(k.now))),
    };
    l.push(action("list", "Update the game list", list, "restart"));
    if k.all_on() {
        let mut need: Vec<&Entry> = k.games.iter().filter(|e| k.stand(e).needs()).collect();
        need.sort_by_key(|e| (k.stand(e), -e.last));
        if !need.is_empty() {
            l.push(head("Needs a backup", need.len()));
            l.extend(need.iter().map(|e| game_line(k, e)));
        }
    }
    let mut new: Vec<&Kept> = k.shelf.iter().collect();
    new.sort_by_key(|x| -x.copies[0].at);
    new.truncate(LATEST);
    if !new.is_empty() {
        l.push(head("Latest backups", 0));
        l.extend(new.iter().map(|x| {
            let key = k.memory.titles.iter().filter(|t| *t.1 == x.title);
            let e = key.filter_map(|t| k.entry(t.0)).next();
            let mut g = e.map_or_else(|| gone_line(k, x), |e| game_line(k, e));
            g.side = ago(x.copies[0].at, k.now);
            // it is the same game as above where it needs one: two rows, each with an id of its own
            g.id = format!("last:{}", g.id);
            g.dim = false;
            g
        }));
    }
    l
}

/// The list of all games, by how their saves stand.
pub fn game_rows(k: &Known) -> Vec<Line> {
    let mut all: Vec<(Stand, &Entry)> = k.games.iter().map(|e| (k.stand(e), e)).collect();
    all.sort_by_key(|x| x.1.game.name.to_lowercase());
    let mut l = vec![];
    let mut part = |t: &str, of: &[Stand], lost: bool| {
        let m = all.iter().filter(|x| of.contains(&x.0));
        let mut m: Vec<_> = m.filter(|x| k.lost(x.1) == lost).collect();
        if of[0].needs() {
            m.sort_by_key(|x| (x.0, -x.1.last));
        }
        if !m.is_empty() {
            l.push(head(t, m.len()));
            l.extend(m.iter().map(|x| game_line(k, x.1)));
        }
    };
    part("Needs a backup", &[Stand::Never, Stand::Changed], false);
    part("Backed up, no saves here", &[Stand::Nothing], true);
    part("Backed up", &[Stand::Safe], false);
    part("Not looked at yet", &[Stand::Open], false);
    part("No saves found", &[Stand::Nothing], false);
    part("Not known to Ludusavi", &[Stand::Unknown], false);
    l.extend(left_rows(k, all.iter().map(|x| x.1)));
    let gone = if k.asked() { k.gone() } else { vec![] };
    if !gone.is_empty() {
        l.push(head("Not in the library any more", gone.len()));
        l.extend(gone.iter().map(|x| gone_line(k, x)));
    }
    l
}

/// The group a game is left out with: its platform, or those whose saves are left to their stores; none: it is left out by itself.
fn group(l: Option<Left>) -> Option<String> {
    match l? {
        Left::From(p) => Some(format!("from:{p}")),
        Left::Cloud => Some("from:cloud".into()),
        _ => None,
    }
}
fn group_name(id: &str) -> String {
    match id.strip_prefix("from:").unwrap_or(id) {
        "cloud" => "Saves in a store's cloud".into(),
        // (the lists are narrow, and beside it stands how many)
        BY_HAND => platform_name(BY_HAND),
        p => games_of(p),
    }
}
/// What is left out: the games that are by themselves, then one row for all that are with their platform. Its games come after it once it was
/// opened.
fn left_rows<'a>(k: &Known, all: impl Iterator<Item = &'a Entry>) -> Vec<Line> {
    let out: Vec<(Option<String>, &Entry)> = all
        .filter(|e| k.stand(e) == Stand::Out)
        .map(|e| (group(k.left(e)), e))
        .collect();
    if out.is_empty() {
        return vec![];
    }
    let mut l = vec![head("Left out", out.len())];
    let mut groups: BTreeMap<&str, Vec<&Entry>> = BTreeMap::new();
    for (g, e) in &out {
        match g {
            Some(g) => groups.entry(g).or_default().push(e),
            None => l.push(game_line(k, e)),
        }
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by_key(|x| (std::cmp::Reverse(x.1.len()), x.0));
    for (id, games) in groups {
        let side = count(games.len(), "game");
        l.push(Line {
            dim: true,
            ..action(id, &group_name(id), side, "library")
        });
        if k.open.contains(id) {
            l.extend(games.iter().map(|e| game_line(k, e)));
        }
    }
    l
}

/// The key of a row of either list: what it is about.
pub fn key_of(id: &str) -> &str {
    id.strip_prefix("last:").unwrap_or(id)
}

/// A game's own words: for the pane beside the list, and at the head of its page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Detail {
    pub name: String,
    pub lines: Vec<String>,
    pub verdict: String,
    pub tone: &'static str,
    pub facts: Vec<Fact>,
    /// the newest of its backups
    pub few: Vec<CopyLine>,
    pub text: String,
}

/// One backup in a list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CopyLine {
    /// "head" | "backup" | "safety" (made before a backup was restored)
    pub kind: &'static str,
    pub id: String,
    pub when: String,
    pub size: String,
    pub change: String,
    pub comment: String,
    pub locked: bool,
    pub newest: bool,
}

pub fn detail(k: &Known, id: &str, home: &Path) -> Option<Detail> {
    let id = key_of(id);
    if id.starts_with("gone:") {
        let (x, kind, what, rest) = match both(k, id) {
            (Some(x), _) => (
                x,
                "backup",
                "Backups",
                "Its backups stay until you delete them.",
            ),
            (_, Some(x)) => (
                x,
                "safety",
                "Copies",
                "Copies of its saves from before a restore are left.",
            ),
            _ => return None,
        };
        return Some(Detail {
            name: x.title.clone(),
            verdict: format!("This game is not in your library any more. {rest}"),
            tone: "",
            facts: kept_facts(k, x, what),
            few: copy_lines(x, k.now, kind, FEW),
            ..Default::default()
        });
    }
    if id.starts_with("from:") {
        return group_detail(k, id);
    }
    let e = k.entry(id)?;
    let s = k.stand(e);
    let kept = k.kept(id);
    let seen = k.seen(e);
    let out = k.left(e);
    let mut lines = vec![];
    if let Some(t) = k.title(id).filter(|t| !t.is_empty() && *t != e.game.name) {
        lines.push(format!("Ludusavi calls it {t}"));
    }
    lines.push(match e.last {
        0 => "Not played yet".into(),
        t => played_text(Some(t)),
    });
    let n = seen.map_or(0, |s| s.other);
    let (verdict, tone) = match s {
        Stand::Safe => (
            "Backed up: its saves are as in the last backup.".to_string(),
            "good",
        ),
        Stand::Changed if n > 0 => {
            let are = if n == 1 { "is" } else { "are" };
            (
                format!(
                    "Saved since the last backup: {} {are} new or changed.",
                    count(n, "file")
                ),
                "warn",
            )
        }
        Stand::Changed => ("Played since its last backup.".into(), "warn"),
        Stand::Never => ("It was never backed up.".into(), "warn"),
        Stand::Nothing if kept.is_some() => (
            "No saves of it were found here. A backup can put them back.".into(),
            "",
        ),
        Stand::Nothing => (
            "No saves of it were found. It may keep them online, or nothing was saved yet.".into(),
            "",
        ),
        Stand::Unknown => (
            "Ludusavi does not know this game. Say where its saves are in Settings, Games Ludusavi does not know.".into(),
            "",
        ),
        Stand::Out => (
            match out {
                Some(Left::From(p)) => {
                    format!("{} are left out, in Settings, Left out of backups.", games_of(p))
                }
                Some(Left::Cloud) => {
                    "Its saves are left to the cloud of its store, in Settings, Left out of backups.".into()
                }
                Some(Left::Folder(_)) => {
                    "You left the folder of its saves out, in Settings, Left out of backups.".into()
                }
                Some(Left::Files) => {
                    "You unticked its saves in Ludusavi, so they are left out.".into()
                }
                _ => "You left this game out, in Settings, Left out of backups.".into(),
            },
            "",
        ),
        Stand::Open => ("Not looked at yet.".into(), ""),
    };
    let mut facts = kept
        .map(|x| kept_facts(k, x, "Backups"))
        .unwrap_or_default();
    if facts.is_empty() && s.needs() {
        facts.push(fact("Backups", "0".into(), "none yet".into()));
    }
    if let Some(s) = seen.filter(|s| s.files > 0) {
        facts.push(fact(
            "Saves now",
            size_text(s.bytes),
            count(s.files, "file"),
        ));
        if s.saved > 0 {
            facts.push(fact(
                "Last saved",
                ago(s.saved, k.now),
                when(s.saved, k.now),
            ));
        }
    }
    let at = seen
        .map(|s| &s.folder)
        .filter(|f| f.components().count() > 1);
    let text = match (out, at) {
        (Some(Left::Folder(f)), _) => format!("Left out: {}", folder_text(f, home)),
        (_, Some(f)) => format!("Its saves are in {}", folder_text(f, home)),
        _ => String::new(),
    };
    Some(Detail {
        name: e.game.name.clone(),
        lines,
        verdict,
        tone,
        facts,
        few: kept
            .map(|x| copy_lines(x, k.now, "backup", FEW))
            .unwrap_or_default(),
        text,
    })
}

/// The words for all games of a platform that is left out.
fn group_detail(k: &Known, id: &str) -> Option<Detail> {
    let l = k.games.iter().filter(|e| k.stand(e) == Stand::Out);
    let l: Vec<&Entry> = l
        .filter(|e| group(k.left(e)).as_deref() == Some(id))
        .collect();
    if l.is_empty() {
        return None;
    }
    let mut had = BTreeSet::new();
    let kept = l.iter().filter_map(|e| k.kept(&e.game.key));
    let kept: Vec<&Kept> = kept.filter(|x| had.insert(&x.title)).collect();
    let mut d = Detail {
        name: group_name(id),
        lines: vec![format!("{} in your library", count(l.len(), "game"))],
        verdict: match (id, l.len()) {
            ("from:cloud", 1) => "Its store keeps its saves, so it is not backed up here.",
            ("from:cloud", _) => "Their stores keep these saves, so they are not backed up here.",
            (_, 1) => "It is not backed up. That is set in Settings, Left out of backups.",
            _ => "They are not backed up. That is set in Settings, Left out of backups.",
        }
        .into(),
        ..Default::default()
    };
    if !kept.is_empty() {
        let bytes = kept.iter().map(|x| x.disk()).sum();
        let of = format!("of {}", count(l.len(), "game"));
        d.facts = vec![
            fact("With a backup", kept.len().to_string(), of),
            fact("Size", size_text(bytes), "all of them".into()),
        ];
        d.text = "Backups that were made before stay until you delete them.".into();
    }
    Some(d)
}

fn kept_facts(k: &Known, x: &Kept, what: &str) -> Vec<Fact> {
    let first = x.copies.last().map_or(0, |c| c.at);
    let since = captures::day_text(time(first), time(k.now));
    vec![
        fact(what, x.copies.len().to_string(), format!("since {since}")),
        fact("Size", size_text(x.disk()), "all of them".into()),
    ]
}

fn copy_lines(x: &Kept, now: i64, kind: &'static str, most: usize) -> Vec<CopyLine> {
    let l = x.copies.iter().take(most).enumerate();
    l.map(|(i, c)| CopyLine {
        kind,
        id: c.id.clone(),
        when: when(c.at, now),
        size: size_text(c.bytes),
        change: diff_text(c.diff),
        comment: c.comment.clone(),
        locked: c.locked,
        newest: i == 0 && kind == "backup",
    })
    .collect()
}

/// The list of a game's own page: its backups, and the copies that were made before one of them was restored.
pub fn copies(k: &Known, id: &str) -> Vec<CopyLine> {
    let (kept, safe) = both(k, id);
    let part = |t: &str, x: Option<&Kept>, kind| {
        let mut l = vec![];
        if let Some(x) = x {
            l.push(CopyLine {
                kind: "head",
                when: t.into(),
                size: x.copies.len().to_string(),
                ..Default::default()
            });
            l.extend(copy_lines(x, k.now, kind, usize::MAX));
        }
        l
    };
    let mut l = part("Backups", kept, "backup");
    l.extend(part("Made before a restore", safe, "safety"));
    l
}
/// The backups of a game, and its copies of before a restore.
fn both<'a>(k: &'a Known, id: &str) -> (Option<&'a Kept>, Option<&'a Kept>) {
    let id = key_of(id);
    let t = match id.strip_prefix("gone:") {
        Some(t) => Some(t),
        None => k.title(id).filter(|t| !t.is_empty()),
    };
    let of = |l: &'a [Kept]| l.iter().find(|x| Some(x.title.as_str()) == t);
    (of(&k.shelf), of(&k.safe))
}
/// One backup of the list above, with the game's folder it lies in.
pub fn copy_of<'a>(k: &'a Known, id: &str, kind: &str, copy: &str) -> Option<(&'a Kept, &'a Copy)> {
    let (kept, safe) = both(k, id);
    let x = if kind == "safety" { safe } else { kept }?;
    Some((x, x.copies.iter().find(|c| c.id == copy)?))
}

/// What is told of the backup in front.
pub fn copy_facts(k: &Known, x: &Kept, c: &Copy, kind: &str) -> Vec<Fact> {
    let mut l = vec![
        fact("Made", when(c.at, k.now), ago(c.at, k.now)),
        fact("Size", size_text(c.bytes), count(c.files, "file")),
        match c.diff {
            Some(_) => fact("Files", diff_text(c.diff), "since the one before".into()),
            None => fact("Files", "All new".into(), "the first backup".into()),
        },
    ];
    // the oldest goes when there are as many as may be kept; one that is kept for good does not count among them
    let free: Vec<&Copy> = x.copies.iter().filter(|c| !c.locked).collect();
    let full = k.set.small == 0 && free.len() >= k.set.full as usize;
    let goes = full && free.last().is_some_and(|o| o.id == c.id);
    let (value, note) = match kind {
        "safety" => ("For a while", "the last 5 are kept"),
        _ if c.locked => ("For good", "until you let it go"),
        _ if goes => ("Until the next one", "it is the oldest"),
        _ => ("For now", "newer ones take its place"),
    };
    let mut kept = fact("Kept", value.into(), note.into());
    kept.tone = if goes && kind != "safety" { "warn" } else { "" };
    l.push(kept);
    let os = made_on(&c.os);
    if !os.is_empty() {
        l.push(fact("Made on", os.into(), String::new()));
    }
    l
}

/// Backups that may be deleted, and the question before that.
#[derive(Debug, Clone, PartialEq)]
pub struct Going {
    pub title: String,
    pub text: String,
    /// the one in front, and the small ones that were made on top of it
    pub one: Vec<Which>,
    /// all of the game that are not kept for good; empty: there are no others
    pub all: Vec<Which>,
}
/// What would go with this backup; or else why it stays. `cloud`: the backups are in Ludusavi's cloud too.
pub fn going(
    name: &str,
    x: &Kept,
    c: &Copy,
    kind: &str,
    cloud: bool,
    now: i64,
) -> Result<Going, &'static str> {
    let on = |c: &Copy| -> Vec<&Copy> { x.copies.iter().filter(|o| o.on == c.id).collect() };
    let small = on(c);
    if c.locked {
        return Err("It is kept for good. Let it go first.");
    }
    if small.iter().any(|o| o.locked) {
        return Err("One that was made on top of it is kept for good. Let that one go first.");
    }
    let ids = |l: &[&Copy]| -> Vec<Which> { l.iter().map(|c| (c.id.clone(), c.at)).collect() };
    let one = [vec![c], small.clone()].concat();
    let free = |c: &&Copy| !c.locked && !on(c).iter().any(|o| o.locked);
    let all: Vec<&Copy> = x.copies.iter().filter(free).collect();
    let more = all.len() > one.len();

    let mut t = format!("It was made {}.", when_in(c.at, now));
    match small.len() {
        0 => {}
        1 => t += " A smaller one was made on top of it and goes with it.",
        n => t += &format!(" {n} smaller ones were made on top of it and go with it."),
    }
    if kind != "safety" {
        if one.len() == x.copies.len() {
            t += " There is no other backup of this game.";
        }
        if cloud {
            // (whether it has is asked only after the answer: that takes a while)
            t += " Ludusavi's cloud loses it too, if it has the same backups as this computer.";
        }
    }
    if more && all.len() < x.copies.len() {
        t += " What is kept for good stays in any case.";
    }
    t += " The saves in the game stay as they are. This cannot be undone.";
    Ok(Going {
        title: format!("Delete a backup of {name}?"),
        text: t,
        one: ids(&one),
        all: if more { ids(&all) } else { vec![] },
    })
}

/// The question before a backup is put back.
pub fn restore_text(name: &str, c: &Copy, now: i64) -> (String, String) {
    (
        format!("Restore the saves of {name}?"),
        format!(
            "They go back to how they were {}. The saves of now are copied first, so this can be undone here.",
            when_in(c.at, now)
        ),
    )
}

#[cfg(test)]
#[path = "saves_page_tests.rs"]
mod tests;
