//! The page "Save backups" (`page:saves`, 1.54): how the saves of every game stand beside their backups, and what can be done
//! about it. Its words are `lco_services::saves_page`. Here are what is read (in a thread), the looks at the games' saves (one
//! after the other, only while the page is open), the pictures, and what the buttons do. SPDX-License-Identifier: GPL-3.0-only

use super::mods_menu::word_prompts;
use super::*;
use lco_api::mirror::{BackupCopy, BackupDay, BackupFact, BackupPart, BackupRow};
use lco_api::services::BackupsState;
use lco_core::ui_words::tr;
use lco_media::facts::Desk;
use lco_media::facts::disk::{Place as Where, Roots};
use lco_media::facts::text::plain;
use lco_media::ludusavi::Config as Ludu;
use lco_media::save_rule::Rule;
use lco_media::save_shelf::{self, Kept};
use lco_media::saves::{Cfg, Game, Job, Said, Settings, Which, out_with, safety, to_the_stores};
use lco_services::saves_page::{
    self as words, CopyLine, Entry as Played, Fact, Going, Known, Left, Line, Memory, Seen, Stand,
    Work, key_of,
};
use slint::{Rgb8Pixel, SharedPixelBuffer};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// The id of the question before a backup is put back.
pub(super) const ASK: &str = "saves-page";
/// The question before backups are deleted.
pub(super) const DELETE: &str = "saves-delete";
/// Who asked for the text of a note.
pub(super) const NOTE: &str = "saves-note";
const TABS: [&str; 2] = ["Overview", "Games"];
/// A picture is looked for when the cursor has rested.
const REST: Duration = Duration::from_millis(180);
/// It is held no larger than this.
const SHOT: (u32, u32) = (1280, 720);
/// The name of a hidden game is not for this page.
const HIDDEN: &str = "a hidden game";

/// Which backup a picture is of: the game, the kind and the id.
type Of = (String, String, String);

struct ShotJob {
    of: Of,
    kept: Option<(Kept, String)>,
    /// what is shown when the backup has no picture
    wide: Vec<PathBuf>,
}

#[derive(Default)]
struct Shot {
    of: Of,
    image: Option<Image>,
    text: String,
}

#[derive(Default)]
pub(super) struct SavesPage {
    /// the page is on the stack of places (also under another one), and in front
    entered: Cell<bool>,
    front: Cell<bool>,
    known: RefCell<Known>,
    /// all backups as they were read, and the copies made before a restore, those of hidden games among them, and what these go by
    shelf: RefCell<Vec<Kept>>,
    safe: RefCell<Vec<Kept>>,
    hidden: RefCell<BTreeSet<String>>,
    /// the folders were read since the console started; a read is under way; and one more is wanted after it
    read: Cell<bool>,
    reading: Cell<bool>,
    again: Cell<bool>,
    /// Ludusavi is being asked what it calls the games, and the games it was asked about since the console started
    naming: Cell<bool>,
    named: RefCell<HashSet<String>>,
    /// the game that is looked at now ("": none), those whose look failed, and how many were looked at in a row
    looking: RefCell<String>,
    failed: RefCell<HashSet<String>>,
    looked: Cell<usize>,
    /// what is copied now, and the games whose turn is still to come
    work: RefCell<Work>,
    waiting: RefCell<HashSet<String>>,
    /// why nothing could be asked
    trouble: RefCell<String>,
    tab: Cell<usize>,
    /// the row in front of each tab, by its id and by its place (for when the id is gone)
    at: RefCell<[(String, usize); 2]>,
    /// the game that has its page open ("": none), and the backup in front there: its kind and id, and its place
    open: RefCell<String>,
    copy: RefCell<(String, String, usize)>,
    /// what was asked about: the game, the kind and the id
    asked: RefCell<Option<(Game, String, String)>>,
    /// what may be deleted: the game, what Ludusavi calls it, whether it is one of the copies made before a restore, and which
    going: RefCell<Option<(Game, String, bool, Going)>>,
    /// the backup a note is typed for: the title of its game, and its id
    noted: RefCell<(String, String)>,
    shot: RefCell<Shot>,
    shots: OnceCell<Desk<ShotJob>>,
    rest: Timer,
    prompts: RefCell<Vec<(String, String)>>,
    /// the line of the tile as Home has it
    tile: RefCell<String>,
}

/// What one read of the folders brings.
struct Read {
    memory: Option<Memory>,
    dir: PathBuf,
    shelf: Vec<Kept>,
    safe: Vec<Kept>,
    out: BTreeSet<String>,
    /// the platforms that are left out as a whole, and the games that are left to the cloud of their store
    rule: Rule,
    clouds: BTreeSet<String>,
    /// all that is left out by its place, and the games whose Windows folder lies there
    places_out: String,
    far: BTreeMap<String, PathBuf>,
    free: Option<u64>,
    same_drive: (usize, usize),
    list: i64,
}

/// What it needs for that.
struct Ask {
    cfg: Cfg,
    dir: Option<PathBuf>,
    /// the file of the memory, the first time
    memory: Option<PathBuf>,
    folders: Vec<PathBuf>,
    /// where the games of the library are, and what Ludusavi calls them, by their keys
    games: Vec<Where>,
    titles: BTreeMap<String, String>,
    set: Settings,
    /// a trial shows nothing that is another thing on every computer
    trial: bool,
}

/// The games whose Windows folder lies in a folder that is left out, each with that one.
fn far(out: &[String], games: &[Where], roots: &Roots) -> BTreeMap<String, PathBuf> {
    let one = |g: &Where| Some((g.key.clone(), out_with(out, g, roots)?));
    games.iter().filter_map(one).collect()
}

fn read(a: Ask) -> Read {
    let memory = a.memory.map(|f| Memory::read(&f));
    let mut folders: BTreeSet<PathBuf> = a.folders.into_iter().collect();
    if let Some(m) = &memory {
        folders.extend(m.seen.values().map(|s| s.folder.clone()));
    }
    let dir = a.dir.unwrap_or_default();
    let ludu = a.cfg.ludu.as_ref();
    let mut same_drive = (0, 0);
    if let Some(own) = save_shelf::drive_of(&dir).filter(|_| !a.trial) {
        let l = folders.iter().filter(|f| f.is_absolute());
        for d in l.filter_map(|f| save_shelf::drive_of(f)) {
            same_drive.1 += 1;
            same_drive.0 += usize::from(d == own);
        }
    }
    let list = ludu
        .and_then(|d| std::fs::metadata(d.join("manifest.yaml")).ok())
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64);
    let own = ludu.and_then(|d| Ludu::read(d).ok());
    let out = own.as_ref().map(Ludu::ignored_paths).unwrap_or_default();
    let shelf = save_shelf::shelf(&dir);
    let titles = memory.as_ref().map_or(&a.titles, |m| &m.titles);
    Read {
        rule: a.cfg.rule(&a.set, own.as_ref()),
        clouds: (own.as_ref())
            .map(|c| to_the_stores(&a.cfg, c, &a.games, titles, &shelf))
            .unwrap_or_default(),
        shelf,
        safe: save_shelf::shelf(&safety(&a.cfg.data)),
        out: (own.iter().flat_map(Ludu::ignored_games)).collect(),
        places_out: own.as_ref().map(Ludu::places_out).unwrap_or_default(),
        far: far(&out, &a.games, &a.cfg.roots),
        free: (!a.trial)
            .then(|| dir.ancestors().find_map(lco_core::trim::free))
            .flatten(),
        same_drive,
        list,
        memory,
        dir,
    }
}

/// On the worker: the picture that lies in the backup, or else the game's wide one. `true`: it is out of the backup.
fn shot(j: &ShotJob) -> Option<(SharedPixelBuffer<Rgb8Pixel>, bool)> {
    let own = j
        .kept
        .as_ref()
        .and_then(|(k, id)| save_shelf::picture(k, id))
        .map(|p| (p.0, true));
    let wide = j.wide.iter().map(|p| (p.clone(), false));
    own.into_iter().chain(wide).find_map(|(file, own)| {
        let r = image::ImageReader::open(&file).ok()?;
        let i = r.with_guessed_format().ok()?.decode().ok()?;
        let i = match i.width() > SHOT.0 || i.height() > SHOT.1 {
            true => i.thumbnail(SHOT.0, SHOT.1),
            false => i,
        };
        let i = i.into_rgb8();
        let (w, h) = i.dimensions();
        Some((SharedPixelBuffer::clone_from_slice(i.as_raw(), w, h), own))
    })
}

fn is_page(p: &Place) -> bool {
    p.route == "home" && p.page == "saves"
}

/// The place of the row in front: that of its id, or else what took its place.
fn place_of(ids: &[Option<&str>], at: &(String, usize)) -> Option<usize> {
    let same = |i: &Option<&str>| i.is_some_and(|i| i == at.0);
    let free = |i: &usize| ids[*i].is_some();
    ids.iter()
        .position(same)
        .or_else(|| (at.1.min(ids.len())..ids.len()).find(free))
        .or_else(|| (0..at.1.min(ids.len())).rev().find(free))
}
/// The place a step to `to` leads to: a heading is stepped over in the direction of the step, and nothing lies beyond the ends.
fn step_to(ids: &[Option<&str>], from: usize, to: i64) -> Option<usize> {
    let free = |i: &usize| ids[*i].is_some();
    let to = to.clamp(0, ids.len() as i64 - 1) as usize;
    match to >= from {
        true => (to..ids.len()).find(free),
        false => (0..=to).rev().find(free),
    }
}

fn fact_of(f: Fact) -> BackupFact {
    BackupFact {
        label: f.label,
        value: f.value,
        note: f.note,
        tone: f.tone.into(),
    }
}
fn copy_of(c: CopyLine) -> BackupCopy {
    BackupCopy {
        kind: c.kind.into(),
        id: c.id,
        when_text: c.when,
        size_text: c.size,
        change_text: c.change,
        comment: c.comment,
        locked: c.locked,
        newest: c.newest,
    }
}

impl Live {
    fn backups_memory(&self) -> Option<PathBuf> {
        let c = self.saves_cfg()?;
        Some(c.data.join("saves-page.json"))
    }
    /// What Ludusavi calls the games, as this page kept it.
    pub(super) fn backups_titles(&self) -> BTreeMap<String, String> {
        let m = self.backups_memory().map(|f| words::Memory::read(&f));
        m.unwrap_or_default().titles
    }
    /// The games as the library has them now. The hidden ones are left out, and so are their backups.
    fn backups_games(&self) {
        let p = &self.backups;
        let mut k = p.known.borrow_mut();
        k.now = lco_base::clock::now();
        k.set = (self.saves_counted()).unwrap_or_else(|_| self.saves_settings());
        k.games.clear();
        // What a game goes by: its title, or, while that is not known, its name. A backup of a game that Ludusavi does not know
        // now, but knew when it was made, goes by that too.
        let by = |k: &Known, key: &str, name: &str| -> String {
            let t = k.memory.titles.get(key).filter(|t| !t.is_empty());
            t.map_or(name, String::as_str).to_string()
        };
        // the hidden ones by that, and whether they are backed up with the others
        let mut hidden: BTreeMap<String, bool> = BTreeMap::new();
        let l: Vec<(Game, String)> = (self.rows.borrow().iter().map(super::saves::game_of))
            .map(|g| (self.saves_from(&g), g))
            .map(|(from, g)| (g, from))
            .collect();
        k.stays = l
            .iter()
            .filter(|(g, from)| {
                let t = k.memory.titles.get(&g.key).map_or("", String::as_str);
                !k.rule.takes(from, g, t, &k.set)
            })
            .map(|(g, _)| by(&k, &g.key, &g.name))
            .collect();
        for (r, (game, from)) in self.rows.borrow().iter().zip(l) {
            if !r.hidden {
                k.games.push(Played {
                    game,
                    from,
                    last: r.last.unwrap_or(0),
                    seconds: r.seconds,
                });
            } else {
                let t = by(&k, &r.key, &r.name);
                let unknown = k.memory.titles.get(&r.key).is_some_and(String::is_empty);
                let with = !unknown && k.whole_out(&game, &from).is_none();
                *hidden.entry(plain(&t)).or_default() |= with;
            }
        }
        // (a game that is there twice and hidden once is not hidden)
        for e in &k.games {
            hidden.remove(&plain(&by(&k, &e.game.key, &e.game.name)));
        }
        k.hidden = hidden.values().filter(|with| **with).count();
        let hidden: BTreeSet<String> = hidden.into_keys().collect();
        if *p.hidden.borrow() != hidden {
            let shown = |l: &[Kept]| -> Vec<Kept> {
                let l = l.iter().filter(|x| !hidden.contains(&plain(&x.title)));
                l.cloned().collect()
            };
            k.shelf = shown(&p.shelf.borrow());
            k.safe = shown(&p.safe.borrow());
            *p.hidden.borrow_mut() = hidden;
        }
    }
    /// Where the games of the library are.
    fn backups_places(&self) -> Vec<Where> {
        let l = self.rows.borrow();
        l.iter().map(|r| super::saves::game_of(r).place).collect()
    }
    /// The folders are read in a thread of their own; what was asked for meanwhile is one more read after it.
    fn backups_read(&self) {
        let p = &self.backups;
        let Some(cfg) = self.saves_cfg().cloned() else {
            return;
        };
        if p.reading.replace(true) {
            p.again.set(true);
            return;
        }
        let set = self.saves_settings();
        let first = !p.read.get();
        let folders = {
            let k = p.known.borrow();
            let l = k.memory.seen.values();
            l.filter(|s| s.files > 0)
                .map(|s| s.folder.clone())
                .collect()
        };
        let a = Ask {
            dir: self.saves_dir(&set),
            memory: self.backups_memory().filter(|_| first),
            folders,
            games: self.backups_places(),
            titles: p.known.borrow().memory.titles.clone(),
            set,
            trial: self.trial,
            cfg,
        };
        std::thread::spawn(move || {
            let r = read(a);
            post(move |h| h.backups_were_read(r));
        });
    }
    fn backups_were_read(self: &Rc<Live>, r: Read) {
        let p = &self.backups;
        p.reading.set(false);
        p.read.set(true);
        {
            let mut k = p.known.borrow_mut();
            if let Some(m) = r.memory {
                k.memory = m;
            }
            if k.memory.folder != r.dir || k.memory.out != r.places_out {
                // the looks were beside the backups of another folder, or passed other saves over
                k.memory.folder = r.dir;
                k.memory.out = r.places_out;
                k.memory.seen.clear();
            }
            k.shelf = r.shelf.clone();
            k.safe = r.safe.clone();
            k.out = r.out;
            k.rule = r.rule;
            k.clouds = r.clouds;
            k.far = r.far;
            k.free = r.free;
            k.same_drive = r.same_drive;
            k.list = r.list;
        }
        *p.shelf.borrow_mut() = r.shelf;
        *p.safe.borrow_mut() = r.safe;
        p.hidden.borrow_mut().clear();
        // a game that is not in the library any more goes from the page with its last backup
        let nothing = {
            let open = p.open.borrow();
            open.starts_with("gone:") && words::copies(&p.known.borrow(), &open).is_empty()
        };
        if nothing {
            p.open.borrow_mut().clear();
        }
        if p.again.take() {
            self.backups_read();
        }
        self.backups_show();
        self.backups_go_on();
    }
    /// What is kept for the next opening of the page.
    fn backups_keep(&self) {
        let Some(f) = self.backups_memory() else {
            return;
        };
        if let Err(e) = self.backups.known.borrow().memory.keep(&f) {
            tracing::warn!("what is known of the saves is not kept: {e}");
        }
    }
    /// Asks for what is not known yet, one thing at a time and only while the page is open: what Ludusavi calls the games, then
    /// how the saves of each stand.
    fn backups_go_on(&self) {
        let p = &self.backups;
        if !p.front.get() || !p.read.get() || !self.saves_on() {
            return;
        }
        if p.naming.get() {
            return;
        }
        let new = {
            let (l, had) = (self.rows.borrow(), p.named.borrow());
            l.iter().any(|r| !had.contains(&r.key))
        };
        if new {
            let l = self.rows.borrow();
            let all: Vec<Game> = l.iter().map(super::saves::game_of).collect();
            *p.named.borrow_mut() = all.iter().map(|g| g.key.clone()).collect();
            p.naming.set(true);
            self.saves_ask(Job::Names(all));
            return;
        }
        if !p.looking.borrow().is_empty() || !p.work.borrow().kind.is_empty() {
            return;
        }
        self.backups_games();
        let next = {
            let (k, bad) = (p.known.borrow(), p.failed.borrow());
            let l = k.to_look();
            let mut l = l.into_iter().filter(|e| !bad.contains(&e.game.key));
            l.next().map(|e| e.game.clone())
        };
        match next {
            Some(g) => {
                *p.looking.borrow_mut() = g.key.clone();
                self.saves_ask(Job::Check(g));
            }
            None if p.looked.take() > 0 => {
                self.backups_keep();
                // which drives the saves are on is known only now
                self.backups_read();
            }
            None => {}
        }
        self.backups_show();
    }
    /// What the saves worker says, before the pages of the settings hear of it.
    pub(super) fn backups_said(self: &Rc<Live>, x: &Said) {
        let p = &self.backups;
        let named = |name: &str| -> String {
            let l = self.rows.borrow();
            match l.iter().any(|r| r.hidden && r.name == name) {
                true => HIDDEN.into(),
                false => name.into(),
            }
        };
        let one = |t: String| Work {
            kind: "one",
            name: t,
            ..Default::default()
        };
        match x {
            // The settings asked. What is kept of the last time was not read yet, and would be written over: this page asks itself.
            Said::Names(_) if !p.read.get() => return,
            Said::Names(r) => {
                p.naming.set(false);
                *p.trouble.borrow_mut() = match r {
                    Ok(l) => {
                        let was =
                            std::mem::replace(&mut p.known.borrow_mut().memory.titles, l.clone());
                        self.backups_keep();
                        if was != *l {
                            // what its list says of a game goes by the title
                            self.backups_read();
                        }
                        String::new()
                    }
                    Err(e) => e.clone(),
                };
            }
            Said::Checked(key, r) => {
                let ours = *p.looking.borrow() == *key;
                if ours {
                    p.looking.borrow_mut().clear();
                    p.looked.set(p.looked.get() + 1);
                }
                self.backups_games();
                let mut k = p.known.borrow_mut();
                match r {
                    Ok(c) => {
                        let now = k.now;
                        if let Some(s) = k.entry(key).map(|e| Seen::new(c, e, now)) {
                            k.memory.seen.insert(key.clone(), s);
                        }
                        // An answer that does not go with the backups that are read here (it knows one that is not
                        // there, say) counts for nothing, and asking again would bring the same one: once is enough.
                        if k.entry(key).is_none_or(|e| k.seen(e).is_none()) {
                            p.failed.borrow_mut().insert(key.clone());
                        }
                    }
                    Err(e) => {
                        tracing::warn!("a look at the saves of {key}: {e}");
                        p.failed.borrow_mut().insert(key.clone());
                    }
                }
            }
            Said::Began(j) => {
                *p.work.borrow_mut() = match j {
                    Job::BackUp(g) | Job::After(g, _) => {
                        one(format!("Backing up {}", named(&g.name)))
                    }
                    Job::Restore(g, _) | Job::Undo(g, _) => {
                        one(format!("Restoring the saves of {}", named(&g.name)))
                    }
                    Job::Delete { game, ids, .. } => one(match ids.len() {
                        1 => format!("Deleting a backup of {}", named(&game.name)),
                        n => format!("Deleting {n} backups of {}", named(&game.name)),
                    }),
                    Job::All(_) => one("Backing up every game Ludusavi finds".into()),
                    Job::Update => one("Fetching Ludusavi's list of games".into()),
                    _ => return,
                };
            }
            Said::Step(at, of, name) => {
                *p.work.borrow_mut() = Work {
                    kind: "all",
                    at: *at,
                    of: *of,
                    name: named(name),
                };
            }
            Said::Done(j, out) => {
                *p.work.borrow_mut() = Work::default();
                p.waiting.borrow_mut().remove(j.key());
                p.failed.borrow_mut().remove(j.key());
                match j {
                    // what was seen of its saves before is not so any more
                    Job::Restore(g, _) | Job::Undo(g, _) => {
                        let mut k = p.known.borrow_mut();
                        let t = k.title(&g.key).unwrap_or("").to_string();
                        k.forget(&g.key, &t);
                    }
                    Job::Delete {
                        game: g,
                        title,
                        safe,
                        ..
                    } => {
                        if !safe {
                            p.known.borrow_mut().forget(&g.key, title);
                        }
                    }
                    Job::Update if out.is_ok() => {
                        // it may know games now that it did not
                        p.named.borrow_mut().clear();
                        p.failed.borrow_mut().clear();
                    }
                    Job::Several(_) | Job::All(_) => p.failed.borrow_mut().clear(),
                    _ => {}
                }
                self.backups_keep();
                self.backups_read();
            }
            Said::Found(..) | Said::Titles(..) => return,
        }
        self.backups_show();
        self.backups_go_on();
    }
    /// The settings of the backups are others now.
    pub(super) fn backups_changed(&self) {
        if self.backups.read.get() {
            self.backups_read();
        }
    }

    // ---- the tile
    /// The line of the tile `page:saves`; `None`: Ludusavi is not here, and there is no tile.
    pub(super) fn backups_tile(&self) -> Option<String> {
        if !self.saves_there() {
            return None;
        }
        let p = &self.backups;
        let line = match p.read.get() {
            true => {
                self.backups_games();
                words::tile_line(&p.known.borrow())
            }
            false => {
                self.backups_read();
                String::new()
            }
        };
        *p.tile.borrow_mut() = line.clone();
        Some(line)
    }

    // ---- the page
    /// The places or the layers changed.
    pub(super) fn backups_gate(&self) {
        let p = &self.backups;
        let entered = self.stack.borrow().iter().any(is_page);
        let was = p.entered.replace(entered);
        let front = is_page(&self.top());
        let came = !p.front.replace(front) && front;
        if entered && !was {
            p.tab.set(0);
            *p.at.borrow_mut() = Default::default();
            p.open.borrow_mut().clear();
            p.failed.borrow_mut().clear();
            p.looked.set(0);
        }
        if came {
            // also back from the settings: they may be others now
            self.backups_refresh();
        }
    }
    /// The page is gone from the screen: its pictures are given back.
    pub(super) fn backups_left(&self) {
        let p = &self.backups;
        if p.entered.get() {
            return;
        }
        p.rest.stop();
        if let Some(d) = p.shots.get() {
            d.clear();
        }
        *p.shot.borrow_mut() = Shot::default();
        p.prompts.borrow_mut().clear();
        self.spike.backups_state(BackupsState {
            available: self.saves_there(),
            ..Default::default()
        });
    }
    /// `Backups.refresh`
    pub(super) fn backups_refresh(&self) {
        if !self.saves_there() {
            return;
        }
        if !self.backups.reading.get() {
            self.backups_read();
        }
        self.backups_show();
        self.backups_go_on();
    }
    /// `Backups`, the prompts and the tile follow what is known.
    fn backups_show(&self) {
        let p = &self.backups;
        if p.entered.get() {
            let s = self.backups_now();
            self.spike.backups_state(s);
            self.backups_shot();
            self.poll();
        }
        if p.read.get() {
            self.backups_games();
            let line = words::tile_line(&p.known.borrow());
            if line != *p.tile.borrow() {
                self.channels();
            }
        }
    }
    /// The picture of a game's row: that of the library, or the letter alone.
    fn backups_art(&self, key: &str, name: &str) -> (Image, bool, bool, String) {
        let initial = lco_core::guide::initial(name);
        let l = self.values.borrow();
        match l.get(key).map(|v| (field(v, "tile"), v)) {
            Some((Value::Image(i), v)) => (i, true, field(v, "tile-generated") == b(true), initial),
            _ => (Image::default(), false, false, initial),
        }
    }
    fn backups_now(&self) -> BackupsState {
        self.backups_games();
        let p = &self.backups;
        let k = p.known.borrow();
        let work = p.work.borrow().clone();
        let read = p.read.get();
        let tab = p.tab.get();
        let open = p.open.borrow().clone();
        let state = match () {
            _ if !read => "",
            _ if !k.set.on => "off",
            _ if k.nowhere() => "nowhere",
            _ => "ok",
        };
        let mut o = BackupsState {
            available: self.saves_there(),
            state: state.into(),
            tab: tab as i32,
            tabs: TABS.iter().map(|t| tr(t)).collect(),
            ..Default::default()
        };
        if !read {
            o.empty_text = tr("Looking at your backups...");
            return o;
        }
        o.line = words::line(&k);
        let v = words::overview(&k);
        o.ring = v.ring;
        o.ring_text = v.ring_text;
        o.ring_note = v.ring_note;
        o.verdict = v.verdict;
        o.verdict_tone = v.tone.into();
        o.verdict_lines = v.lines;
        o.facts = v.facts.into_iter().map(fact_of).collect();
        o.days_head = tr("Backups by day");
        o.days_side = v.days_side;
        o.days = (v.days.into_iter())
            .map(|d| BackupDay {
                share: d.share,
                count: d.count as i32,
                label: d.label,
                top: d.top,
            })
            .collect();
        o.parts_head = tr("What takes the space");
        o.parts_side = v.parts_side;
        o.parts = (v.parts.into_iter())
            .map(|x| BackupPart {
                share: x.share,
                label: x.label,
                value: x.value,
                rest: x.rest,
            })
            .collect();
        o.note = v.note;

        let l = match tab {
            0 => words::overview_rows(&k, &work),
            _ => words::game_rows(&k),
        };
        let ids: Vec<Option<&str>> = l.iter().map(id_of).collect();
        let at = place_of(&ids, &p.at.borrow()[tab]);
        if let Some(i) = at {
            p.at.borrow_mut()[tab] = (l[i].id.clone(), i);
            let before = ids[..=i].iter().flatten().count();
            let all = ids.iter().flatten().count();
            o.position_text = format!("{before} of {all}");
        }
        o.cursor = at.map_or(-1, |i| i as i32);
        if l.is_empty() {
            o.empty_text = tr("There are no games yet.");
        }

        // what is copied, or else looked at
        let trouble = p.trouble.borrow();
        if !work.kind.is_empty() {
            o.progress = work.share();
            o.progress_text = work.text();
        } else if p.naming.get() {
            o.progress_text = tr("Asking Ludusavi about your games");
        } else if !p.looking.borrow().is_empty() {
            let left = k.to_look();
            let bad = p.failed.borrow();
            let left = left.iter().filter(|e| !bad.contains(&e.game.key)).count();
            let done = p.looked.get();
            let all = done + left.max(1);
            o.progress = done as f32 / all as f32;
            o.progress_text = format!("Looking at your saves · {} of {all}", done + 1);
        } else if !trouble.is_empty() {
            o.progress_text = trouble.clone();
        }

        // the game in front, or all of a platform that is left out, or the one that has its page open
        let group = |l: &Line| l.id.starts_with("from:");
        let front = at.map(|i| &l[i]).filter(|l| l.kind == "game" || group(l));
        let about = match open.is_empty() {
            true => front.map(|l| l.id.clone()),
            false => Some(open.clone()),
        };
        let home = self.saves_cfg().map(|c| c.roots.home.clone());
        let home = home.unwrap_or_default();
        if let Some((id, d)) = about.and_then(|i| words::detail(&k, &i, &home).map(|d| (i, d))) {
            let (art, has, generated, initial) = self.backups_art(key_of(&id), &d.name);
            o.has_detail = true;
            o.detail_name = d.name;
            o.detail_art = art;
            o.detail_has_art = has;
            o.detail_initial = initial;
            o.detail_tile_generated = generated;
            o.detail_lines = d.lines;
            o.detail_verdict = d.verdict;
            o.detail_tone = d.tone.into();
            o.detail_facts = d.facts.into_iter().map(fact_of).collect();
            o.detail_copies = d.few.into_iter().map(copy_of).collect();
            o.detail_text = d.text;
        }
        let mut prompts = match front {
            _ if !open.is_empty() => vec![],
            Some(l) if group(l) => {
                let shown = k.open.contains(&l.id);
                vec![
                    (
                        "a",
                        if shown {
                            "Hide the games"
                        } else {
                            "Show the games"
                        },
                    ),
                    ("b", "Back"),
                ]
            }
            Some(l) => vec![
                ("a", "Open"),
                ("y", back_up_word(&k, key_of(&l.id))),
                ("b", "Back"),
            ],
            None if at.is_some() => vec![("a", "Select"), ("b", "Back")],
            None => vec![("b", "Back")],
        };
        if !open.is_empty() {
            let c = words::copies(&k, &open);
            let ids: Vec<Option<&str>> = c
                .iter()
                .map(|c| (c.kind != "head").then_some(c.id.as_str()))
                .collect();
            let was = p.copy.borrow().clone();
            let same = |c: &CopyLine| c.kind == was.0 && c.id == was.1;
            let i = c.iter().position(same);
            let i = i.or_else(|| place_of(&ids, &(String::new(), was.2)));
            o.game_open = true;
            if let Some(i) = i {
                let x = &c[i];
                *p.copy.borrow_mut() = (x.kind.into(), x.id.clone(), i);
                o.copy_cursor = i as i32;
                if let Some((g, f)) = words::copy_of(&k, &open, x.kind, &x.id) {
                    let l = words::copy_facts(&k, g, f, x.kind);
                    o.copy_facts = l.into_iter().map(fact_of).collect();
                }
                prompts.push(("a", "Restore"));
                if x.kind == "backup" {
                    prompts.push((
                        "x",
                        if x.locked {
                            "Let it go"
                        } else {
                            "Keep for good"
                        },
                    ));
                }
            }
            prompts.push(("y", back_up_word(&k, key_of(&open))));
            if i.is_some_and(|i| c[i].kind == "backup") {
                prompts.push(("start", "Note"));
            }
            if i.is_some() {
                prompts.push(("select", "Delete"));
            }
            prompts.push(("b", "Back"));
            if c.is_empty() {
                o.copies_empty_text = tr("There is no backup of this game yet.");
            }
            o.copies = c.into_iter().map(copy_of).collect();
            let s = p.shot.borrow();
            if s.of.0 == open {
                o.shot = s.image.clone().unwrap_or_default();
                o.has_shot = s.image.is_some();
                o.shot_text = s.text.clone();
            }
        }
        *p.prompts.borrow_mut() = word_prompts(&prompts);

        o.rows = l
            .into_iter()
            .map(|l| {
                let (art, has_art, tile_generated, initial) = match l.kind {
                    "game" => self.backups_art(key_of(&l.id), &l.name),
                    _ => Default::default(),
                };
                BackupRow {
                    kind: l.kind.into(),
                    id: l.id,
                    name: l.name,
                    side_text: l.side,
                    note: l.note,
                    state: l.state.into(),
                    sign: l.sign.into(),
                    art,
                    has_art,
                    initial,
                    tile_generated,
                    dim: l.dim,
                }
            })
            .collect();
        o
    }
    /// The legend of the page while it is in front (`Live::poll` puts it in `Input.hints`).
    pub(super) fn backups_prompts(&self) -> Option<Vec<(String, String)>> {
        let l = self.backups.prompts.borrow();
        match l.is_empty() {
            true => Some(word_prompts(&[("b", "Back")])),
            false => Some(l.clone()),
        }
    }

    // ---- the picture of the backup in front
    fn backups_shot(&self) {
        let p = &self.backups;
        let of = {
            let c = p.copy.borrow();
            (p.open.borrow().clone(), c.0.clone(), c.1.clone())
        };
        if of.0.is_empty() || p.shot.borrow().of == of {
            return;
        }
        let other = p.shot.borrow().of.0 != of.0;
        if other {
            // nothing of the last game stands there
            *p.shot.borrow_mut() = Shot::default();
        }
        p.shot.borrow_mut().of = of;
        p.rest.start(
            TimerMode::SingleShot,
            if other { Duration::ZERO } else { REST },
            || {
                if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) {
                    h.backups_shoot();
                }
            },
        );
    }
    fn backups_shoot(&self) {
        let p = &self.backups;
        let of = p.shot.borrow().of.clone();
        let kept = {
            let k = p.known.borrow();
            words::copy_of(&k, &of.0, &of.1, &of.2).map(|x| (x.0.clone(), x.1.id.clone()))
        };
        let wide = match self.side_files(key_of(&of.0)) {
            Some([wide, hero, _]) => wide.into_iter().chain(hero).collect(),
            None => vec![],
        };
        let desk = p.shots.get_or_init(|| {
            Desk::new("saves-shot", |j: ShotJob, stop| {
                let r = shot(&j);
                if !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    post(move |h| h.backups_shot_came(&j.of, r));
                }
            })
        });
        desk.put(ShotJob { of, kept, wide });
    }
    fn backups_shot_came(&self, of: &Of, r: Option<(SharedPixelBuffer<Rgb8Pixel>, bool)>) {
        let p = &self.backups;
        if p.shot.borrow().of != *of {
            return;
        }
        {
            let mut s = p.shot.borrow_mut();
            s.text = match r {
                Some((_, true)) => tr("The picture in this save"),
                _ => String::new(),
            };
            s.image = r.map(|x| Image::from_rgb8(x.0));
        }
        self.backups_show();
    }

    // ---- what the theme asks
    /// `Backups.set-tab`
    pub(super) fn backups_tab(&self, i: i32) {
        let i = (i.max(0) as usize).min(TABS.len() - 1);
        self.backups.tab.set(i);
        self.backups_show();
    }
    /// `Backups.select`: of the list, or, while a game has its page open, of its backups
    pub(super) fn backups_select(&self, to: i32) {
        let p = &self.backups;
        self.backups_games();
        {
            let k = p.known.borrow();
            let open = p.open.borrow().clone();
            if open.is_empty() {
                let tab = p.tab.get();
                let l = match tab {
                    0 => words::overview_rows(&k, &p.work.borrow()),
                    _ => words::game_rows(&k),
                };
                let ids: Vec<Option<&str>> = l.iter().map(id_of).collect();
                let from = place_of(&ids, &p.at.borrow()[tab]).unwrap_or(0);
                if let Some(i) = step_to(&ids, from, to.into()) {
                    p.at.borrow_mut()[tab] = (l[i].id.clone(), i);
                }
            } else {
                let l = words::copies(&k, &open);
                let ids: Vec<Option<&str>> = l
                    .iter()
                    .map(|c| (c.kind != "head").then_some(c.id.as_str()))
                    .collect();
                let from = p.copy.borrow().2;
                if let Some(i) = step_to(&ids, from, to.into()) {
                    *p.copy.borrow_mut() = (l[i].kind.into(), l[i].id.clone(), i);
                }
            }
        }
        self.backups_show();
    }
    /// The game that is meant: the one that has its page open, or the one in front.
    fn backups_game(&self) -> Option<String> {
        let p = &self.backups;
        let open = p.open.borrow().clone();
        if !open.is_empty() {
            return Some(open);
        }
        let id = p.at.borrow()[p.tab.get()].0.clone();
        let k = p.known.borrow();
        let key = key_of(&id);
        (key.starts_with("gone:") || k.entry(key).is_some()).then(|| key.to_string())
    }
    /// The game as the worker takes it; one that is not in the library any more goes by its title.
    fn backups_asked(&self, id: &str) -> Option<Game> {
        match key_of(id).strip_prefix("gone:") {
            Some(t) => Some(Game {
                key: format!("gone:{t}"),
                name: t.into(),
                ..Default::default()
            }),
            None => self.saves_game(key_of(id)),
        }
    }
    /// `Backups.act`
    pub(super) fn backups_act(self: &Rc<Live>, what: &str) {
        let p = &self.backups;
        // a late press does nothing to a page nobody sees
        if !p.front.get() {
            return;
        }
        let open = p.open.borrow().clone();
        match what {
            "open" if open.is_empty() => {
                let id = p.at.borrow()[p.tab.get()].0.clone();
                self.backups_row(&id);
            }
            "open" => self.backups_ask(),
            "delete" => self.backups_drop(),
            "close" => {
                p.open.borrow_mut().clear();
                self.backups_show();
            }
            "back-up" => self.backups_one(),
            "lock" => {
                if let Some((t, id, locked, _)) = self.backups_copy() {
                    self.accept();
                    self.saves_ask(Job::Mark {
                        title: t,
                        id,
                        lock: Some(!locked),
                        comment: None,
                    });
                }
            }
            "note" => {
                if let Some((t, id, _, was)) = self.backups_copy() {
                    self.accept();
                    *p.noted.borrow_mut() = (t, id);
                    self.put("TextEntry", "title", s(&tr("A note for this backup")));
                    self.put("TextEntry", "hint", s(&tr("Before the last boss")));
                    let v: Vec<char> = was.chars().collect();
                    self.type_in(
                        "text-entry",
                        Entry {
                            owner: NOTE.into(),
                            cursor: v.len(),
                            value: v,
                            shift: false,
                            page: "alpha",
                        },
                    );
                }
            }
            w => match w.strip_prefix("row:") {
                Some(id) => self.backups_row(id),
                None => self.backups_do(w),
            },
        }
    }
    /// The backup in front of a game's page, when it is one that can be kept or noted: the title of its game, its id, whether it
    /// is kept, and its note.
    fn backups_copy(&self) -> Option<(String, String, bool, String)> {
        let p = &self.backups;
        let (k, open, c) = (p.known.borrow(), p.open.borrow(), p.copy.borrow());
        if open.is_empty() || c.0 != "backup" {
            return None;
        }
        let (x, c) = words::copy_of(&k, &open, &c.0, &c.1)?;
        Some((x.title.clone(), c.id.clone(), c.locked, c.comment.clone()))
    }
    /// A row was chosen: a game gets its page, an action is done.
    fn backups_row(self: &Rc<Live>, id: &str) {
        let p = &self.backups;
        let key = key_of(id);
        let game = key.starts_with("gone:") || p.known.borrow().entry(key).is_some();
        if !game {
            self.backups_do(id);
            return;
        }
        self.accept();
        *p.open.borrow_mut() = key.into();
        *p.copy.borrow_mut() = Default::default();
        self.backups_show();
    }
    /// One of the actions.
    fn backups_do(self: &Rc<Live>, what: &str) {
        let p = &self.backups;
        match what {
            "all" => {
                if !self.saves_on() || p.work.borrow().kind == "all" {
                    return;
                }
                self.backups_games();
                let l: Vec<Game> = {
                    let k = p.known.borrow();
                    let mut had: BTreeSet<&str> = BTreeSet::new();
                    let mut l: Vec<Game> = k
                        .to_back_up()
                        .into_iter()
                        .map(|e| {
                            had.insert(k.title(&e.game.key).unwrap_or(""));
                            e.game.clone()
                        })
                        .collect();
                    // the hidden ones too: they are hidden, not left out. (Nobody looks at their saves before: that one of
                    // them is left out by its folder turns out when its turn comes.)
                    for r in self.rows.borrow().iter().filter(|r| r.hidden) {
                        let g = super::saves::game_of(r);
                        let t = k.title(&r.key).filter(|t| !t.is_empty());
                        let out = k.whole_out(&g, &self.saves_from(&g)).is_some();
                        if t.is_some_and(|t| !out && had.insert(t)) {
                            l.push(g);
                        }
                    }
                    l
                };
                if !l.is_empty() {
                    self.accept();
                    *p.work.borrow_mut() = Work {
                        kind: "all",
                        at: 0,
                        of: l.len(),
                        name: if l[0].hidden {
                            HIDDEN.into()
                        } else {
                            l[0].name.clone()
                        },
                    };
                    self.saves_ask(Job::Several(l));
                    self.backups_show();
                }
            }
            "stop" => {
                self.accept();
                self.saves_stop();
            }
            "on" => {
                self.accept();
                self.saves_flag("saves-on", true);
                self.backups_refresh();
            }
            "list" => {
                if p.waiting.borrow_mut().insert(String::new()) {
                    self.accept();
                    self.saves_ask(Job::Update);
                }
            }
            "settings" => {
                self.accept();
                self.go("settings", "saves-home", "");
            }
            // the games of a platform that is left out are shown, or not any more
            w if w.starts_with("from:") => {
                self.accept();
                {
                    let open = &mut p.known.borrow_mut().open;
                    if !open.remove(w) {
                        open.insert(w.into());
                    }
                }
                self.backups_show();
            }
            _ => {}
        }
    }
    /// The game in front is backed up now.
    fn backups_one(self: &Rc<Live>) {
        let p = &self.backups;
        let Some(id) = self.backups_game() else {
            return;
        };
        let word = back_up_word(&p.known.borrow(), &id);
        if word.is_empty() {
            return;
        }
        if !self.saves_on() {
            self.refuse("Turn save backups on first.");
            return;
        }
        let Some(g) = self.saves_game(&id) else {
            return;
        };
        if p.waiting.borrow_mut().insert(g.key.clone()) {
            self.accept();
            self.saves_ask(Job::BackUp(g));
        }
    }
    /// The question before the backup in front is put back.
    fn backups_ask(self: &Rc<Live>) {
        let p = &self.backups;
        let (open, copy) = (p.open.borrow().clone(), p.copy.borrow().clone());
        let words = {
            let k = p.known.borrow();
            let Some((x, c)) = words::copy_of(&k, &open, &copy.0, &copy.1) else {
                return;
            };
            let name = k.entry(key_of(&open)).map(|e| &e.game.name);
            words::restore_text(name.unwrap_or(&x.title), c, k.now)
        };
        if let Some(why) = self.saves_hold(&open) {
            self.refuse(why);
            return;
        }
        if !self.saves_on() {
            self.refuse("Turn save backups on first.");
            return;
        }
        let Some(g) = self.backups_asked(&open) else {
            return;
        };
        self.accept();
        *p.asked.borrow_mut() = Some((g, copy.0, copy.1));
        self.ask(ASK, &words.0, &words.1, &[&tr("Restore"), &tr("Cancel")]);
    }
    /// It was answered with yes.
    pub(super) fn backups_restore(self: &Rc<Live>) {
        let Some((g, kind, id)) = self.backups.asked.take() else {
            return;
        };
        // (either may be so only since the question was asked)
        if let Some(why) = self.saves_hold(&g.key) {
            self.refuse(why);
            return;
        }
        self.saves_ask(match kind.as_str() {
            "safety" => Job::Undo(g, id),
            _ => Job::Restore(g, id),
        });
    }
    /// The question before the backup in front is deleted, or all of its game. Unlike a restore it does not mind that the game runs.
    fn backups_drop(self: &Rc<Live>) {
        let p = &self.backups;
        let (open, copy) = (p.open.borrow().clone(), p.copy.borrow().clone());
        let set = self.saves_settings();
        let cloud = self.saves_cfg().is_some_and(|c| c.in_cloud(&set));
        let (title, going) = {
            let k = p.known.borrow();
            let Some((x, c)) = words::copy_of(&k, &open, &copy.0, &copy.1) else {
                return;
            };
            let name = k.entry(key_of(&open)).map(|e| &e.game.name);
            let name = name.unwrap_or(&x.title);
            let g = words::going(name, x, c, &copy.0, cloud, k.now);
            (x.title.clone(), g)
        };
        let going = match (self.saves_busy(), going) {
            (None, Ok(g)) => g,
            (Some(why), _) | (_, Err(why)) => {
                self.refuse(why);
                return;
            }
        };
        let Some(g) = self.backups_asked(&open) else {
            return;
        };
        self.accept();
        let mut l = match going.all.len() {
            0 => vec![tr("Delete")],
            n => vec![tr("Delete this one"), format!("Delete all {n}")],
        };
        l.push(tr("Cancel"));
        let last = n(l.len() as f64 - 1.0);
        self.dialog_shows(
            DELETE,
            &[
                ("kind", s("confirm")),
                ("title", s(&going.title)),
                ("body", s(&going.text)),
                ("buttons", rows(l.iter().map(|t| s(t)).collect())),
                ("default-index", last.clone()),
                ("danger-index", n(CONFIRM_YES as f64)),
                ("cancel-index", last),
                ("progress", n(-1.0)),
            ],
        );
        *p.going.borrow_mut() = Some((g, title, copy.0 == "safety", going));
    }
    /// What the button `i` of that question deletes.
    fn backups_going(&self, i: i64) -> Vec<Which> {
        let g = self.backups.going.borrow();
        match (g.as_ref(), i) {
            (Some(g), CONFIRM_YES) => g.3.one.clone(),
            (Some(g), 1) => g.3.all.clone(),
            _ => vec![],
        }
    }
    pub(super) fn backups_goes(&self, i: i64) -> bool {
        !self.backups_going(i).is_empty()
    }
    /// It was answered.
    pub(super) fn backups_dropped(self: &Rc<Live>, i: i64) {
        let ids = self.backups_going(i);
        let Some((game, title, safe, _)) = self.backups.going.take() else {
            return;
        };
        if ids.is_empty() {
            return;
        }
        if let Some(why) = self.saves_busy() {
            self.refuse(why);
            return;
        }
        self.saves_ask(Job::Delete {
            game,
            title,
            ids,
            safe,
        });
    }
    /// The note was typed.
    pub(super) fn backups_noted(&self, text: &str) {
        let (title, id) = self.backups.noted.take();
        if !id.is_empty() {
            self.saves_ask(Job::Mark {
                title,
                id,
                lock: None,
                comment: Some(text.trim().into()),
            });
        }
    }
}

fn id_of(l: &Line) -> Option<&str> {
    (l.kind != "head").then_some(l.id.as_str())
}

/// The word of the button that backs a game up; "": there is nothing to back up.
fn back_up_word(k: &Known, id: &str) -> &'static str {
    let Some(e) = k.entry(id) else { return "" };
    match k.stand(e) {
        _ if k.title(id).is_none_or(str::is_empty) => "",
        _ if !k.set.on || k.nowhere() => "",
        // (a game that is left out is backed up when it is asked for by name; what is left out by its place never is)
        Stand::Out if matches!(k.left(e), Some(Left::Folder(_) | Left::Files)) => "",
        _ => "Back up now",
    }
}

#[cfg(test)]
#[path = "saves_page_tests.rs"]
mod tests;
