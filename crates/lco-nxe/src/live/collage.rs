//! The wall of a category behind the horizon and the deck of cards on its tile: which games they are made of, when they are made anew, and the thread that
//! makes them.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::collage::{self as raster, Deck, DeckArt, Game, Pic, Wall};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::time::SystemTime;

/// The decks that are made: this many tiles before the one in front and behind it, and from where on they are given back.
const NEAR: (usize, usize) = (2, 10);
const FAR: (usize, usize) = (6, 14);
/// While a wall is in front whose wide covers are still on their way, it is looked after so often, and not for ever.
const POLL: Duration = Duration::from_millis(2500);
const POLLS: usize = 24;
/// No more are asked for at once: there is one queue for them all.
const ASKS: usize = 8;

/// The pictures of one game, as a wall or a deck is made of them. It is another one when a picture has changed.
#[derive(Clone)]
struct Part {
    cover: Option<Pic>,
    wide: Option<(PathBuf, SystemTime, u64)>,
}

impl PartialEq for Part {
    fn eq(&self, o: &Part) -> bool {
        // the picture is kept, so another one cannot lie in its place
        let at = |p: &Part| p.cover.as_ref().map(|c| c.as_bytes().as_ptr());
        at(self) == at(o) && self.wide == o.wide
    }
}

fn file(p: PathBuf) -> Option<(PathBuf, SystemTime, u64)> {
    let m = std::fs::metadata(&p).ok().filter(|m| m.is_file())?;
    Some((p, m.modified().ok()?, m.len()))
}

#[derive(Clone, PartialEq)]
struct DeckKey {
    style: Deck,
    /// half pixels per unit
    k: u32,
    covers: Vec<Part>,
}

enum Job {
    Wall(i64, Wall, String, Vec<Part>),
    Deck(String, DeckKey),
}

impl Job {
    /// The same wall or deck, of whatever it is to be made?
    fn same(&self, o: &Job) -> bool {
        match (self, o) {
            (Job::Wall(a, ..), Job::Wall(b, ..)) => a == b,
            (Job::Deck(a, _), Job::Deck(b, _)) => a == b,
            _ => false,
        }
    }
    fn run(self) {
        match self {
            Job::Wall(id, style, name, parts) => {
                let games: Vec<Game> = parts
                    .iter()
                    .map(|p| Game {
                        cover: p.cover.clone(),
                        wide: p.wide.as_ref().map(|w| w.0.clone()),
                    })
                    .collect();
                let pic = raster::wall(style, &name, &games);
                post(move |h| h.wall_said(id, &parts, pic));
            }
            Job::Deck(id, key) => {
                let covers: Vec<Pic> = key.covers.iter().filter_map(|p| p.cover.clone()).collect();
                let art = raster::deck(key.style, key.k as f32 / 2.0, &covers);
                post(move |h| h.deck_said(&id, &key, art));
            }
        }
    }
}

type Queue = Arc<(Mutex<VecDeque<Job>>, Condvar)>;

/// One thread; the last wish is served first, and takes the place of an older one for the same thing.
fn worker() -> Queue {
    let q: Queue = Default::default();
    let mine = Arc::clone(&q);
    let run = move || {
        loop {
            let Ok(mut l) = mine.0.lock() else { return };
            let job = loop {
                if let Some(j) = l.pop_front() {
                    break j;
                }
                l = match mine.1.wait(l) {
                    Ok(l) => l,
                    Err(_) => return,
                };
            };
            drop(l);
            job.run();
        }
    };
    if let Err(e) = std::thread::Builder::new()
        .name("collage".into())
        .spawn(run)
    {
        tracing::warn!("no thread for decks and walls: {e}");
    }
    q
}

/// One place of `Decks.items`.
#[derive(Default)]
struct Slot {
    /// "" = free
    id: String,
    /// what it shows, and what it is being made of
    done: Option<DeckKey>,
    asked: Option<DeckKey>,
}

#[derive(Default)]
pub(super) struct Collage {
    wide_dir: PathBuf,
    queue: OnceCell<Queue>,
    /// the walls that were ever wanted; -1 - its place here is the number of a wall among those of the games
    walls: RefCell<Vec<(Wall, String)>>,
    walls_done: RefCell<BTreeMap<i64, Vec<Part>>>,
    walls_asked: RefCell<BTreeMap<i64, Vec<Part>>>,
    /// the games whose wide covers were asked for
    wides_asked: RefCell<BTreeSet<i64>>,
    poll: Timer,
    /// the wall that is looked after, how often it was, and what it would have been made of the last time
    polled: RefCell<(i64, usize, Vec<Part>)>,
    decks: RefCell<Vec<Slot>>,
    list: Rc<VecModel<Value>>,
    /// the categories of which none has a cover: they keep their small picture
    bare: RefCell<BTreeSet<String>>,
    style: Cell<Option<Deck>>,
    /// `list` was edited in place since the host last had it (E3-5b.1, only read with the `decks` switch on)
    dirty: Cell<bool>,
}

impl Collage {
    pub(super) fn new(wide_dir: PathBuf) -> Collage {
        Collage {
            wide_dir,
            ..Default::default()
        }
    }
    fn ask(&self, job: Job) {
        let q = self.queue.get_or_init(worker);
        if let Ok(mut l) = q.0.lock() {
            l.retain(|j| !j.same(&job));
            l.push_front(job);
        }
        q.1.notify_one();
    }
    fn number(&self, style: Wall, name: &str) -> i64 {
        let mut l = self.walls.borrow_mut();
        let at = l.iter().position(|w| w.0 == style && w.1 == name);
        let at = at.unwrap_or_else(|| {
            l.push((style, name.into()));
            l.len() - 1
        });
        -1 - at as i64
    }
    pub(super) fn wall(&self, id: i64) -> Option<(Wall, String)> {
        let at = usize::try_from(-1 - id).ok()?;
        self.walls.borrow().get(at).cloned()
    }
    /// 0: none; -1: it is being made, or is far away; else the place in `Decks.items`, from 1 on.
    fn find(&self, id: &str) -> i64 {
        if self.style.get().is_none() || self.bare.borrow().contains(id) {
            return 0;
        }
        let l = self.decks.borrow();
        let at = l.iter().position(|s| s.id == id && s.done.is_some());
        at.map_or(-1, |i| i as i64 + 1)
    }
    /// The place of a deck, a new one if it has none.
    fn slot(&self, id: &str, blank: &Value) -> usize {
        let mut l = self.decks.borrow_mut();
        let at = l
            .iter()
            .position(|s| s.id == id)
            .or_else(|| l.iter().position(|s| s.id.is_empty()));
        let i = at.unwrap_or_else(|| {
            l.push(Slot::default());
            self.list.push(blank.clone());
            self.dirty.set(true);
            l.len() - 1
        });
        l[i].id = id.into();
        i
    }
    /// Gives back the places of all decks but those of `keep`. Was one of them shown?
    fn free(&self, keep: &dyn Fn(&str) -> bool, blank: &Value) -> bool {
        let mut shown = false;
        let mut gone = vec![];
        for (i, s) in self.decks.borrow_mut().iter_mut().enumerate() {
            if !s.id.is_empty() && !keep(&s.id) {
                shown |= s.done.is_some();
                *s = Slot::default();
                gone.push(i);
            }
        }
        for i in gone {
            self.list.set_row_data(i, blank.clone());
            self.dirty.set(true);
        }
        shown
    }
}

/// The tiles whose decks are made when `at` is in front, of `n`.
fn window(at: usize, n: usize, reach: (usize, usize)) -> std::ops::Range<usize> {
    at.saturating_sub(reach.0).min(n)..(at + reach.1 + 1).min(n)
}

fn half(px: f64) -> u32 {
    (px.clamp(1.0, 4.0) * 2.0).round() as u32
}

impl Live {
    fn part(&self, r: &Row, wide: bool) -> Part {
        let art = self.art.borrow();
        let cover = art.get(&r.id).and_then(|a| a.0.as_ref());
        let dir = &self.collage.wide_dir;
        let one = || crate::heroes::cover_file(dir, r.id, &r.slug, &r.banner.mark);
        Part {
            cover: cover.and_then(Image::to_rgba8),
            wide: wide
                .then(|| one().or_else(|| r.banner.file.clone()))
                .flatten()
                .and_then(file),
        }
    }
    // ---- walls
    /// The number of the wall behind a category, if there is to be one and there are pictures for it.
    pub(super) fn wall_of(&self, name: &str, games: &[usize]) -> Option<i64> {
        let style = Wall::of(&self.value("category-wall")?)?;
        let l = self.rows.borrow();
        let art = self.art.borrow();
        games
            .iter()
            .any(|i| {
                let r = &l[*i];
                r.banner.file.is_some() || art.get(&r.id).is_some_and(|a| a.0.is_some())
            })
            .then(|| self.collage.number(style, name))
    }
    /// The games a wall is made of, in an order that does not change with what was played last.
    fn wall_games(&self, name: &str) -> Vec<usize> {
        let groups = self.groups("categories");
        let Some((_, _, mut v)) = groups.into_iter().find(|g| g.0 == name) else {
            return vec![];
        };
        let l = self.rows.borrow();
        v.sort_by(|a, b| (&l[*a].sort_name, l[*a].id).cmp(&(&l[*b].sort_name, l[*b].id)));
        raster::pick(name, v.len())
            .into_iter()
            .map(|i| v[i])
            .collect()
    }
    fn wall_parts(&self, name: &str) -> Vec<Part> {
        let l = self.rows.borrow();
        self.wall_games(name)
            .iter()
            .map(|i| self.part(&l[*i], true))
            .filter(|p| p.cover.is_some() || p.wide.is_some())
            .collect()
    }
    /// It is made, unless it is there or on its way as it would be made now.
    pub(super) fn wall_ask(&self, id: i64) {
        let Some((style, name)) = self.collage.wall(id) else {
            return;
        };
        let parts = self.wall_parts(&name);
        let kept = self.hero_kept.borrow().iter().any(|k| k.0 == id);
        if kept && self.collage.walls_done.borrow().get(&id) == Some(&parts) {
            return;
        }
        let mut asked = self.collage.walls_asked.borrow_mut();
        if asked.get(&id) == Some(&parts) {
            return;
        }
        asked.insert(id, parts.clone());
        self.collage.ask(Job::Wall(id, style, name, parts));
    }
    fn wall_said(self: &Rc<Live>, id: i64, parts: &[Part], pic: Option<Pic>) {
        {
            // the wish that came after it stays
            let mut asked = self.collage.walls_asked.borrow_mut();
            if asked.get(&id).is_some_and(|p| p.as_slice() == parts) {
                asked.remove(&id);
            }
        }
        let Some(pic) = pic else {
            if id == self.hero.get() {
                self.hero_late.stop();
                self.put("Scenery", "has-art", b(false));
            }
            return;
        };
        let done = &self.collage.walls_done;
        done.borrow_mut().insert(id, parts.to_vec());
        let img = Image::from_rgba8(pic);
        self.hero_keep(id, &img);
        if id == self.hero.get() && !self.hero_timer.running() {
            // the same wall with another picture
            if self.hero_shown.get() == id {
                self.hero_shown.set(0);
            }
            self.hero_show(id, img);
        }
    }
    /// The wall in front stands: its wide covers are asked for, and it is looked after while some are missing.
    pub(super) fn wall_rest(&self, id: i64) {
        *self.collage.polled.borrow_mut() = (id, 0, vec![]);
        if self.wall_wides(id) {
            self.collage.poll.start(TimerMode::Repeated, POLL, || {
                if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) {
                    h.wall_poll();
                }
            });
        } else {
            self.collage.poll.stop();
        }
    }
    /// Asks for some of the wide covers that are missing. Are any?
    fn wall_wides(&self, id: i64) -> bool {
        let Some((_, name)) = self.collage.wall(id) else {
            return false;
        };
        let l = self.rows.borrow();
        let dir = &self.collage.wide_dir;
        let missing: Vec<&Row> = self
            .wall_games(&name)
            .iter()
            .map(|i| &l[*i])
            .filter(|r| crate::heroes::cover_file(dir, r.id, &r.slug, &r.banner.mark).is_none())
            .collect();
        let Some(h) = self.wides.get() else {
            return false;
        };
        let mut asked = self.collage.wides_asked.borrow_mut();
        let mut new = 0;
        for r in &missing {
            if new < ASKS && asked.insert(r.id) {
                new += 1;
                let cover = Some(r.banner.clone());
                h.ask(Ask { cover, ..ask_of(r) }, false);
            }
        }
        !missing.is_empty()
    }
    fn wall_poll(&self) {
        let id = self.hero.get();
        let (of, times, before) = self.collage.polled.borrow().clone();
        if id != of || times >= POLLS {
            self.collage.poll.stop();
            return;
        }
        let Some((_, name)) = self.collage.wall(id) else {
            return;
        };
        let parts = self.wall_parts(&name);
        // they come one after the other: not for each one
        let rests = parts == before;
        *self.collage.polled.borrow_mut() = (id, times + 1, parts);
        if rests {
            self.wall_ask(id);
        }
        if !self.wall_wides(id) && rests {
            self.collage.poll.stop();
        }
    }
    // ---- decks
    pub(super) fn decks_start(self: &Rc<Live>) {
        let list: Rc<VecModel<Value>> = Rc::clone(&self.collage.list);
        self.put("Decks", "items", Value::Model(ModelRc::from(list)));
    }
    pub(super) fn deck_find(&self, id: &str) -> Value {
        n(self.collage.find(id) as f64)
    }
    fn decks_turn(&self) {
        // E3-5b.1: the rows went in as a copy: a change of Live's list goes in again before the revision
        self.decks_sync();
        let r = self.count_of("Decks", "revision") + 1.0;
        self.put("Decks", "revision", n(r));
    }
    /// Live's deck rows (edited in place) go to the host again if they changed since.
    fn decks_sync(&self) {
        if self.collage.dirty.take() {
            let list: Rc<VecModel<Value>> = Rc::clone(&self.collage.list);
            self.put("Decks", "items", Value::Model(ModelRc::from(list)));
        }
    }
    /// The rows or the one in front have changed: which decks are there to be?
    pub(super) fn decks_look(&self) {
        let style = self.value("category-deck").and_then(|v| Deck::of(&v));
        let mut turn = self.collage.style.replace(style).is_some() != style.is_some();
        let blank = self.made("deck", &[]);
        let Some(style) = style else {
            turn |= self.collage.free(&|_| false, &blank);
            if turn {
                self.decks_turn();
            } else {
                self.decks_sync();
            }
            return;
        };
        let Value::Model(m) = self.get("Channels", "list") else {
            return;
        };
        let k = half(self.px());
        let groups = self.groups("categories");
        let l = self.rows.borrow();
        let art = self.art.borrow();
        let covered = |r: &&Row| art.get(&r.id).is_some_and(|a| a.0.is_some());
        let mut bare = BTreeSet::new();
        let mut keep = BTreeSet::new();
        let mut want = vec![];
        for ch in m.iter() {
            let Value::Model(it) = field(&ch, "items") else {
                continue;
            };
            let at = num(&field(&ch, "at")).max(0.0) as usize;
            let (near, far) = (
                window(at, it.row_count(), NEAR),
                window(at, it.row_count(), FAR),
            );
            for (i, x) in it.iter().enumerate() {
                if text(&field(&x, "kind")) != "category" {
                    continue;
                }
                let id = text(&field(&x, "id"));
                let name = id.strip_prefix("category:").unwrap_or_default();
                let v = groups.iter().find(|g| g.0 == name).map(|g| &g.2);
                let has = v.is_some_and(|v| v.iter().any(|i| covered(&&l[*i])));
                if !has {
                    bare.insert(id);
                    continue;
                }
                if far.contains(&i) {
                    keep.insert(id.clone());
                }
                if let Some(v) = v.filter(|_| near.contains(&i)) {
                    want.push((i.abs_diff(at), id, v));
                }
            }
        }
        turn |= *self.collage.bare.borrow() != bare;
        self.collage.bare.replace(bare);
        turn |= self.collage.free(&|id| keep.contains(id), &blank);
        // the nearest one last, so it is made first
        want.sort_by_key(|w| std::cmp::Reverse(w.0));
        for (_, id, v) in want {
            let covers = self
                .sorted(v.iter().map(|i| &l[*i]).collect())
                .into_iter()
                .filter(|r| covered(r))
                .take(raster::DECK_GAMES)
                .map(|r| self.part(r, false))
                .collect();
            let key = DeckKey { style, k, covers };
            let i = self.collage.slot(&id, &blank);
            let mut decks = self.collage.decks.borrow_mut();
            if decks[i].asked.as_ref().or(decks[i].done.as_ref()) == Some(&key) {
                continue;
            }
            decks[i].asked = Some(key.clone());
            self.collage.ask(Job::Deck(id, key));
        }
        if turn {
            self.decks_turn();
        } else {
            self.decks_sync();
        }
    }
    fn deck_said(&self, id: &str, key: &DeckKey, art: Option<DeckArt>) {
        let Some(art) = art else { return };
        let at = {
            let mut l = self.collage.decks.borrow_mut();
            let of = |s: &Slot| s.id == id && s.asked.as_ref() == Some(key);
            let Some(i) = l.iter().position(of) else {
                return;
            };
            l[i].asked = None;
            l[i].done = Some(key.clone());
            i
        };
        let v = self.deck_value(id, key.style, art);
        self.collage.list.set_row_data(at, v);
        self.collage.dirty.set(true);
        self.decks_turn();
    }
    fn deck_value(&self, id: &str, style: Deck, art: DeckArt) -> Value {
        let img = |p: Pic| Value::Image(Image::from_rgba8_premultiplied(p));
        let cards = art
            .cards
            .into_iter()
            .map(|c| {
                self.made(
                    "card",
                    &[
                        ("image", img(c.pic)),
                        ("x", n(c.x as f64)),
                        ("y", n(c.y as f64)),
                        ("w", n(c.w as f64)),
                        ("h", n(c.h as f64)),
                        ("turn", n(c.turn as f64)),
                        ("px", n(c.px as f64)),
                        ("py", n(c.py as f64)),
                        ("dx", n(c.dx as f64)),
                        ("dy", n(c.dy as f64)),
                        ("dturn", n(c.dturn as f64)),
                    ],
                )
            })
            .collect();
        let lip = art.lip;
        self.made(
            "deck",
            &[
                ("id", s(id)),
                ("cards", rows(cards)),
                ("has-lip", b(lip.is_some())),
                ("lip", lip.map_or_else(|| Value::Image(clear()), img)),
                ("over", b(style == Deck::Pocket)),
            ],
        )
    }
}

#[cfg(test)]
mod tests;
