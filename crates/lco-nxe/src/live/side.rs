//! `Library.side` (Theme API 1.53): what stands beside a list about the game in front, for a theme whose theme.toml says
//! how large it draws the picture (`[pictures] side`).
//!
//! It follows the selection: at once when nothing stood there or a page opens, else when the selection has rested. While it
//! runs on quickly (a held key, a fast thumb) the column is about no game rather than about the wrong one: its key goes, the
//! rest stays, so that a theme can let it fade. Which picture and which facts is `lco_core::side_panel`; here are the files,
//! the two workers that cut pictures and look a game up, and what was made for the rows around the one in front.

use super::*;
use lco_core::guide_pictures::{Shape, Store, size_at, size_of};
use lco_core::side_panel::{Have, side_facts, side_kind};
use lco_media::facts::{Desk, disk};
use slint::{Rgb8Pixel, Rgba8Pixel, SharedPixelBuffer};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;

/// How long the selection rests before another game is shown.
const REST: Duration = Duration::from_millis(160);
/// Steps closer together than this are a run (the row of games counts the same way): there the rest is longer than a held
/// key's repeat, or every row would show its picture for a moment.
const RUN: Duration = Duration::from_millis(250);
const RUN_REST: Duration = Duration::from_millis(260);
/// When a game that is no longer in front is taken away: a frame after the rest, so that one step never blanks.
const STALE: Duration = Duration::from_millis(176);
/// How often, and how many times, the disk is looked at again for a picture that was asked for.
const LATE: Duration = Duration::from_millis(700);
const LATE_TIMES: u32 = 15;
/// Cut pictures and logos held for the rows around the one in front (about 0.4 MB a picture at 1080p).
const HELD: usize = 7;
/// The logo in the design's pixels.
const LOGO: (u32, u32) = (210, 96);

/// What the theme was given.
#[derive(Default, Clone, PartialEq)]
pub(super) struct Shown {
    pub(super) key: String,
    pub(super) kind: String,
    name: String,
    pub(super) picture: Option<Image>,
    pub(super) logo: Option<Image>,
    /// (key, label, value)
    pub(super) facts: Vec<(&'static str, String, String)>,
    pub(super) about: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum How {
    Cut(u32, u32),
    Logo(u32, u32),
}

enum Made {
    Cut(SharedPixelBuffer<Rgb8Pixel>),
    Logo(SharedPixelBuffer<Rgba8Pixel>),
}

/// A game looked up on the worker: what it is about, then how large it is.
struct Look {
    key: String,
    game: lco_ext::registry::GameRef,
    place: disk::Place,
    all: Vec<disk::Place>,
    roots: disk::Roots,
    kept: Option<lco_media::facts::Kept>,
}

#[derive(Default)]
struct Known {
    size: String,
    about: String,
}

/// The newest last, at most `HELD`.
type Held = RefCell<Vec<(PathBuf, Image)>>;

pub(super) struct Side {
    wides: PathBuf,
    pub(super) shown: RefCell<Shown>,
    /// the selection stands on a group's name, not on a game
    pub(super) heading: Cell<bool>,
    /// the game that will be shown when the selection rests
    next: RefCell<String>,
    rest: Timer,
    stale: Timer,
    late: Timer,
    lates: Cell<u32>,
    /// when the selection last went to another game
    stepped: Cell<Option<Instant>>,
    cuts: Held,
    logos: Held,
    /// files no picture can be made of
    bad: RefCell<HashSet<PathBuf>>,
    /// files the worker has
    asked: RefCell<HashSet<PathBuf>>,
    known: RefCell<HashMap<String, Known>>,
    pictures: OnceCell<Desk<Vec<(PathBuf, How)>>>,
    looks: OnceCell<Desk<Look>>,
}

impl Side {
    pub(super) fn new(wides: PathBuf) -> Side {
        Side {
            wides,
            shown: Default::default(),
            heading: Default::default(),
            next: Default::default(),
            rest: Default::default(),
            stale: Default::default(),
            late: Default::default(),
            lates: Default::default(),
            stepped: Default::default(),
            cuts: Default::default(),
            logos: Default::default(),
            bad: Default::default(),
            asked: Default::default(),
            known: Default::default(),
            pictures: Default::default(),
            looks: Default::default(),
        }
    }
    fn stop(&self) {
        self.rest.stop();
        self.stale.stop();
    }
}

fn held(of: &Held, src: &Path) -> Option<Image> {
    (of.borrow().iter().find(|h| h.0 == src)).map(|h| h.1.clone())
}

fn hold(of: &Held, src: PathBuf, i: Image) {
    let mut l = of.borrow_mut();
    l.retain(|h| h.0 != src);
    l.push((src, i));
    if l.len() > HELD {
        l.remove(0);
    }
}

/// On the picture worker.
fn make(store: &Store, src: &Path, how: How) -> Option<Made> {
    match how {
        How::Cut(w, h) => {
            let made = store.make(src, Shape::Fill(w, h))?;
            let i = image::open(made).ok()?.into_rgb8();
            let (w, h) = i.dimensions();
            Some(Made::Cut(SharedPixelBuffer::clone_from_slice(
                i.as_raw(),
                w,
                h,
            )))
        }
        How::Logo(w, h) => {
            let made = store.make_logo(src, (w, h), || lco_media::heroes::logo_rgba(src))?;
            let i = image::open(made).ok()?.into_rgba8();
            let (w, h) = i.dimensions();
            Some(Made::Logo(SharedPixelBuffer::clone_from_slice(
                i.as_raw(),
                w,
                h,
            )))
        }
    }
}

impl Live {
    /// The size the theme draws the wide picture at, in pixels of this screen; `None`: it has no such column.
    fn side_size(&self) -> Option<(u32, u32)> {
        let size = self.table("pictures").get("side").and_then(size_of)?;
        Some(size_at(size, self.side_scale()))
    }

    fn side_scale(&self) -> f32 {
        let scale = self.c().map_or(1.0, |c| c.window().scale_factor());
        self.px() as f32 * scale
    }

    /// The route on top draws the column.
    fn side_page(&self) -> bool {
        let t = self.top();
        matches!(t.route.as_str(), "collection" | "hidden" | "search")
            || (t.route == "home" && t.page == "collections")
    }

    /// The game the column should be about; "" for a heading and an empty list.
    fn side_target(&self) -> String {
        if self.side.heading.get() {
            return String::new();
        }
        let list = match self.top().route.as_str() {
            "search" => Some("results"),
            "collection" | "hidden" => Some("games"),
            _ => None,
        };
        let empty = list.is_some_and(|l| {
            let (g, p) = if l == "results" {
                ("Search", l)
            } else {
                ("Library", l)
            };
            matches!(self.get(g, p), Value::Model(m) if m.row_count() == 0)
        });
        if empty {
            String::new()
        } else {
            self.selected.borrow().clone()
        }
    }

    /// A list is in front again, and the page before it was about a game that is not in it (opened from the guide): the
    /// game the list was left on is the chosen one again.
    pub(super) fn list_chooses(&self) {
        let chosen = self.selected.borrow().clone();
        if matches!(self.top().route.as_str(), "collection" | "hidden")
            && self.index_of(&chosen).is_none()
        {
            let left_on = num(&self.get("Library", "selected-index"));
            self.choose_at(left_on.max(0.0) as usize);
        }
    }

    /// The selection or the page may have changed. `opened`: a page came, nothing is waited for.
    pub(super) fn side_look(&self, opened: bool) {
        if self.side_size().is_none() {
            return;
        }
        if !self.side_page() {
            self.side.stop();
            return;
        }
        let key = self.side_target();
        let now = self.side.shown.borrow().key.clone();
        if key == now {
            self.side.stop();
            self.side_render();
        } else if opened || (now.is_empty() && !self.side.rest.running()) {
            self.side_take(key);
        } else {
            if *self.side.next.borrow() == key && self.side.rest.running() {
                return;
            }
            *self.side.next.borrow_mut() = key;
            let step = Instant::now();
            let run = self
                .side
                .stepped
                .replace(Some(step))
                .is_some_and(|before| step.duration_since(before) < RUN);
            let rest = if run { RUN_REST } else { REST };
            self.side.rest.start(TimerMode::SingleShot, rest, || {
                if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) {
                    h.side_rested();
                }
            });
            // not restarted by the next step: the game that is no longer in front goes all the same
            if !self.side.stale.running() {
                self.side.stale.start(TimerMode::SingleShot, STALE, || {
                    if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) {
                        h.side_stale();
                    }
                });
            }
        }
    }

    pub(super) fn side_rested(&self) {
        let key = self.side.next.borrow().clone();
        if self.side_page() {
            self.side_take(key);
        }
    }

    /// Only the key goes: what the column says of the last game is there for a theme to fade away.
    pub(super) fn side_stale(&self) {
        if self.side.shown.borrow().key != *self.side.next.borrow() {
            let gone = Shown {
                key: String::new(),
                ..self.side.shown.borrow().clone()
            };
            self.side_put(gone);
        }
    }

    /// `key` is the game of the column from now on.
    fn side_take(&self, key: String) {
        self.side.stop();
        self.side.late.stop();
        self.side.lates.set(0);
        if key.is_empty() {
            self.side_put(Shown::default());
            return;
        }
        if self.side.shown.borrow().key != key {
            // another game: nothing of the last one stays
            *self.side.shown.borrow_mut() = Shown {
                key: key.clone(),
                ..Default::default()
            };
        }
        self.side_render();
        self.side_look_up(&key);
        self.side_fetch();
    }

    /// The page is gone: what was made for it goes, the store on the disk keeps the cuts.
    pub(super) fn side_left(&self) {
        if self.side_page() {
            return;
        }
        self.side.stop();
        self.side.late.stop();
        if *self.side.shown.borrow() == Shown::default() && self.side.cuts.borrow().is_empty() {
            return;
        }
        if let Some(d) = self.side.pictures.get() {
            d.clear();
        }
        self.side.asked.borrow_mut().clear();
        self.side.cuts.borrow_mut().clear();
        self.side.logos.borrow_mut().clear();
        self.side_put(Shown::default());
    }

    /// The files a game's column can be made of: its wide cover, its wide background, its logo.
    pub(super) fn side_files(&self, key: &str) -> Option<[Option<PathBuf>; 3]> {
        let l = self.rows.borrow();
        let r = l.iter().find(|r| r.key == key)?;
        let wide = lco_media::heroes::cover_file(&self.side.wides, r.id, &r.slug, &r.banner.mark);
        let of = |h: &OnceCell<Heroes>| h.get().and_then(|h| h.kept(r.id, &r.slug));
        Some([wide, of(&self.heroes), of(&self.logos)])
    }

    fn side_have(&self, of: &Held, src: &Option<PathBuf>) -> (Have, Option<Image>) {
        match src {
            Some(p) if !self.side.bad.borrow().contains(p) => match held(of, p) {
                Some(i) => (Have::Ready, Some(i)),
                None => (Have::Coming, None),
            },
            _ => (Have::No, None),
        }
    }

    /// Puts together what is known of the column's game, and has the worker make what is not made yet.
    fn side_render(&self) {
        let key = self.side.shown.borrow().key.clone();
        if key.is_empty() {
            return;
        }
        let Some(g) = self.values.borrow().get(&key).cloned() else {
            return;
        };
        let Some([wide_file, hero_file, logo_file]) = self.side_files(&key) else {
            return;
        };
        let wide = self.side_have(&self.side.cuts, &wide_file);
        let hero = self.side_have(&self.side.cuts, &hero_file);
        let logo = self.side_have(&self.side.logos, &logo_file);
        let upright = field(&g, "has-cover") == b(true) && !self.square_covers();
        let generated = field(&g, "tile-generated") == b(true);
        let kind = side_kind(wide.0, hero.0, logo.0, upright, generated);
        let was = self.side.shown.borrow().clone();
        let image = |p: &str| match field(&g, p) {
            Value::Image(i) => Some(i),
            _ => None,
        };
        let (kind, picture, logo) = match kind {
            // a better one is being made: what stands there stays until then
            "" => (was.kind.clone(), was.picture.clone(), was.logo.clone()),
            "wide" => (kind.into(), wide.1, None),
            "hero" => (kind.into(), hero.1, logo.1),
            "cover" => (kind.into(), image("cover"), None),
            _ => (kind.into(), image("tile"), None),
        };
        let (facts, about) = {
            let known = self.side.known.borrow();
            let k = known.get(&key);
            let l = self.rows.borrow();
            let facts = l.iter().find(|r| r.key == key).map(|r| {
                side_facts(
                    &crate::data::played_text(r.last),
                    r.seconds,
                    &r.runner_label,
                    &r.platform,
                    k.map_or("", |k| &k.size),
                )
            });
            (
                facts.unwrap_or_default(),
                k.map(|k| k.about.clone()).unwrap_or_default(),
            )
        };
        self.side_put(Shown {
            key: key.clone(),
            kind,
            name: text(&field(&g, "name")),
            picture,
            logo,
            facts,
            about,
        });
        self.side_cut(&key);
    }

    fn side_put(&self, new: Shown) {
        if *self.side.shown.borrow() == new && !new.key.is_empty() {
            return;
        }
        *self.side.shown.borrow_mut() = new.clone();
        let fact = |f: &(&str, String, String)| {
            Value::Struct(Struct::from_iter(
                [
                    ("key", s(f.0)),
                    ("label", s(&f.1)),
                    ("value", s(&f.2)),
                    ("note", s("")),
                    ("kind", s("")),
                ]
                .map(|(k, v)| (k.to_string(), v)),
            ))
        };
        let game = Value::Struct(Struct::from_iter(
            [
                ("key", s(&new.key)),
                ("name", s(&new.name)),
                ("kind", s(&new.kind)),
                (
                    "picture",
                    Value::Image(new.picture.clone().unwrap_or_else(clear)),
                ),
                ("has-logo", b(new.logo.is_some())),
                ("logo", Value::Image(new.logo.clone().unwrap_or_else(clear))),
                ("facts", rows(new.facts.iter().map(fact).collect())),
                ("about", s(&new.about)),
            ]
            .map(|(k, v)| (k.to_string(), v)),
        ));
        self.put("Library", "side", game);
    }

    /// The games a step from this one: the list it stands in.
    fn side_beside(&self, key: &str) -> Vec<String> {
        let of = |m: Value, game: &str| -> Option<Vec<String>> {
            let Value::Model(m) = m else { return None };
            let k = |v: Value| {
                let v = if game.is_empty() { v } else { field(&v, game) };
                text(&field(&v, "key"))
            };
            let at = m.iter().position(|v| k(v) == key)?;
            Some(
                [at.checked_add(1), at.checked_sub(1)]
                    .into_iter()
                    .flatten()
                    .filter_map(|i| m.row_data(i))
                    .map(k)
                    .collect(),
            )
        };
        let t = self.top();
        let inside = |g: &str, p: &str, list: &str, game: &str| match self.get(g, p) {
            Value::Model(m) => m.iter().find_map(|s| of(field(&s, list), game)),
            _ => None,
        };
        let found = match t.route.as_str() {
            "search" => of(self.get("Search", "results"), ""),
            "home" => inside("Channels", "sub", "items", "game"),
            _ => inside("Library", "groups", "games", "")
                .or_else(|| of(self.get("Library", "games"), "")),
        };
        found.unwrap_or_default()
    }

    /// Has the worker make what the game in front and those beside it still lack.
    fn side_cut(&self, front: &str) {
        let Some((w, h)) = self.side_size() else {
            return;
        };
        let by = self.side_scale();
        let small = size_at(LOGO, by);
        let mut wanted = vec![];
        for key in std::iter::once(front.to_string()).chain(self.side_beside(front)) {
            let Some([wide, hero, logo]) = self.side_files(&key) else {
                continue;
            };
            let good = |p: &PathBuf| !self.side.bad.borrow().contains(p);
            let lacks = |of: &Held, p: &PathBuf| good(p) && held(of, p).is_none();
            match (wide.filter(good), hero, logo) {
                (Some(wide), ..) => {
                    if lacks(&self.side.cuts, &wide) {
                        wanted.push((wide, How::Cut(w, h)));
                    }
                }
                (None, Some(hero), Some(logo)) => {
                    if lacks(&self.side.cuts, &hero) {
                        wanted.push((hero, How::Cut(w, h)));
                    }
                    if lacks(&self.side.logos, &logo) {
                        wanted.push((logo, How::Logo(small.0, small.1)));
                    }
                }
                _ => {}
            }
        }
        let mut asked = self.side.asked.borrow_mut();
        if wanted.iter().all(|(p, _)| asked.contains(p)) {
            return;
        }
        *asked = wanted.iter().map(|(p, _)| p.clone()).collect();
        let store = Store::new(self.side.wides.join("side"));
        let desk = self.side.pictures.get_or_init(move || {
            Desk::new("nxe-side", move |job: Vec<(PathBuf, How)>, stop| {
                for (src, how) in job {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    let made = make(&store, &src, how);
                    post(move |h| h.side_made(src, how, made));
                }
                store.tidy();
            })
        });
        desk.put(wanted);
    }

    fn side_made(&self, src: PathBuf, how: How, made: Option<Made>) {
        self.side.asked.borrow_mut().remove(&src);
        if !self.side_page() {
            return;
        }
        match made {
            Some(Made::Cut(p)) => hold(&self.side.cuts, src, Image::from_rgb8(p)),
            Some(Made::Logo(p)) => hold(&self.side.logos, src, Image::from_rgba8(p)),
            None => {
                tracing::debug!("side: no {how:?} of {}", src.display());
                self.side.bad.borrow_mut().insert(src);
            }
        }
        // only for the game still in front: one that is waited for gets it when the selection rests
        if !self.side.rest.running() {
            self.side_render();
        }
    }

    /// Asks for the pictures of the game in front that are not on the disk, and looks for them for a while.
    fn side_fetch(&self) {
        let key = self.side.shown.borrow().key.clone();
        let Some(id) = (self.rows.borrow().iter().find(|r| r.key == key)).map(|r| r.id) else {
            return;
        };
        let Some([wide, hero, logo]) = self.side_files(&key) else {
            return;
        };
        if wide.is_some() {
            return;
        }
        // fetched only: they are cut here, so nothing large is unpacked
        self.wide_ask(id, false);
        if hero.is_none() || logo.is_none() {
            self.hero_ask(id, false);
        }
        self.side.late.start(TimerMode::Repeated, LATE, || {
            if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) {
                h.side_late();
            }
        });
    }

    fn side_late(&self) {
        let n = self.side.lates.get() + 1;
        self.side.lates.set(n);
        if n >= LATE_TIMES || self.side.shown.borrow().kind == "wide" || !self.side_page() {
            self.side.late.stop();
        }
        if self.side_page() && !self.side.rest.running() {
            self.side_render();
        }
    }

    /// What it is about and how large it is, from the disk, on a worker; once for each game.
    fn side_look_up(&self, key: &str) {
        if self.side.known.borrow().contains_key(key) {
            return;
        }
        let look = {
            let l = self.rows.borrow();
            let Some(r) = l.iter().find(|r| r.key == key) else {
                return;
            };
            Look {
                key: key.into(),
                game: page::game_of(r),
                place: page::place(r),
                all: l.iter().map(page::place).collect(),
                roots: self.disk_roots(),
                kept: self.page.facts.get().map(|f| f.kept()),
            }
        };
        let desk = self.side.looks.get_or_init(|| {
            Desk::new("nxe-side-look", |j: Look, _| {
                let about = j.kept.map(|k| k.about(&j.game)).unwrap_or_default();
                let key = j.key.clone();
                post(move |h| h.side_known(key, Some(about), None));
                let size = disk::size(&j.place, &j.all, &j.roots).map(disk::spoken);
                let key = j.key;
                post(move |h| h.side_known(key, None, Some(size.unwrap_or_default())));
            })
        });
        desk.put(look);
    }

    pub(super) fn side_known(&self, key: String, about: Option<String>, size: Option<String>) {
        {
            let mut known = self.side.known.borrow_mut();
            let k = known.entry(key.clone()).or_default();
            if let Some(a) = about {
                k.about = a;
            }
            if let Some(s) = size {
                k.size = s;
            }
        }
        if self.side.shown.borrow().key == key && !self.side.rest.running() && self.side_page() {
            self.side_render();
        }
    }
}

#[cfg(test)]
#[path = "side_tests.rs"]
mod tests;
