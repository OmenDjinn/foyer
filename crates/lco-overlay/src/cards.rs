//! The cards of the guide over a game (Theme API 1.49, `GuideMenu.cards`), for a theme that asks for them. The game that runs and
//! its newest capture are known here; the song, the downloads, the news and the games before it are what the console wrote
//! ([`guide_cards::CardsFile`]). The words and the order are [`lco_core::guide_cards`]'s. SPDX-License-Identifier: GPL-3.0-only
use crate::globals::{self, Pictures};
use lco_core::captures::{self, Capture};
use lco_core::guide::RunningFacts;
use lco_core::guide_cards::{self as gc, Card, CardsFile};
use lco_core::guide_pictures::{Shape, Store};
use slint::{Image, Model, Rgb8Pixel, SharedPixelBuffer, VecModel};
use slint_interpreter::{ComponentInstance, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant, SystemTime};

/// The console's file is looked at this often while the guide is up (a download moves in there).
const EVERY: Duration = Duration::from_secs(1);
/// And the threads (the newest capture, the pictures) this often while they work.
const SOON: Duration = Duration::from_millis(40);
/// So long after a press the console carries out its file is looked at as often as that: the card says at once what came of it.
const ANSWER: Duration = Duration::from_millis(1500);
/// The opening guide waits this long at most for the newest capture: its card would push the others aside a moment later.
const PATIENCE: Duration = Duration::from_millis(20);
/// The first so many cards have their picture from the first frame on when it was made before: more do not fit on a screen.
const AT_ONCE: usize = 5;

/// Where the captures of the game are.
#[derive(Clone, Debug)]
pub struct Shelf {
    pub pictures: PathBuf,
    pub videos: PathBuf,
    /// the name of the game's folder
    pub game: String,
    /// the folder of the thumbnails
    pub thumbs: PathBuf,
}

impl Shelf {
    pub fn new(dirs: (PathBuf, PathBuf), game: &str) -> Shelf {
        Shelf {
            pictures: dirs.0,
            videos: dirs.1,
            game: lco_core::share::sanitize(game),
            thumbs: captures::thumb_dir(),
        }
    }

    /// The newest capture. (Its thumbnail is made when there is none yet: the Share tab wants it, and it tells how long a clip is.)
    fn newest(&self) -> Option<Capture> {
        let mut l = captures::scan_with(
            &self.pictures,
            &self.videos,
            Some(&self.game),
            1,
            &self.thumbs,
        );
        let mut c = l.pop()?;
        let id = captures::id(&c);
        let file = self.thumbs.join(format!("{id}.jpg"));
        if !file.is_file()
            && let Err(e) = captures::make_thumb(&c, &file)
        {
            tracing::debug!("cards: no thumbnail: {e}");
        }
        c.len = c.len.or_else(|| captures::read_len(&self.thumbs, &id));
        Some(c)
    }
}

/// The pictures of a card: the card's own and the wide one, as far as they are there.
type Two = (Option<Image>, Option<Image>);

/// `GuideMenu.cards` as the theme has it. A card that changed is written where it stands, one that came or went is one insert or
/// remove: the others are not built again, and what moves in them goes on moving.
#[derive(Default)]
pub struct List {
    model: Option<Rc<VecModel<Value>>>,
    /// each with which of its pictures the theme has
    now: Vec<(Card, bool, bool)>,
}

impl List {
    /// The theme shows `cards` from now on; `art` finds the pictures of the one at this place. No two may have the same id
    /// ([`gc::arrange`]).
    pub fn show(
        &mut self,
        ui: &ComponentInstance,
        cards: Vec<Card>,
        mut art: impl FnMut(usize, &Card) -> Two,
    ) {
        let model = self.model.get_or_insert_with(|| {
            let m: Rc<VecModel<Value>> = Rc::default();
            globals::set(ui, "GuideMenu", "cards", Value::Model(m.clone().into()));
            m
        });
        for i in (0..self.now.len()).rev() {
            if !cards.iter().any(|c| c.id == self.now[i].0.id) {
                model.remove(i);
                self.now.remove(i);
            }
        }
        for (i, c) in cards.into_iter().enumerate() {
            let (art, wide) = art(i, &c);
            let new = (c, art.is_some(), wide.is_some());
            if let Some(old) = self.now.get(i)
                && old.0.id == new.0.id
            {
                if *old != new {
                    model.set_row_data(i, globals::card_value(&new.0, art, wide));
                    self.now[i] = new;
                }
                continue;
            }
            // it stood further back
            if let Some(j) = self.now.iter().position(|o| o.0.id == new.0.id) {
                model.remove(j);
                self.now.remove(j);
            }
            model.insert(i, globals::card_value(&new.0, art, wide));
            self.now.insert(i, new);
        }
    }
}

type Pixels = SharedPixelBuffer<Rgb8Pixel>;

/// The pictures of the cards, and those of the notices. What was made before is read at once when one on the screen needs it; a thread
/// makes and reads the rest, and the loop goes on meanwhile.
pub(crate) struct Art {
    pics: Pictures,
    store: Store,
    /// a picture; none: there is none to be had
    have: HashMap<(PathBuf, Shape), Option<Image>>,
    /// how many the thread has not answered yet
    waiting: HashMap<(PathBuf, Shape), ()>,
    ask: Option<Sender<(PathBuf, Shape)>>,
    answers: Option<Receiver<(PathBuf, Shape, Option<Pixels>)>>,
}

impl Art {
    pub(crate) fn new(pics: Pictures) -> Art {
        Art {
            store: pics.store.clone().unwrap_or_default(),
            pics,
            have: HashMap::new(),
            waiting: HashMap::new(),
            ask: None,
            answers: None,
        }
    }

    /// The pictures of a card. `now`: it is on the screen.
    fn of(&mut self, c: &Card, now: bool) -> Two {
        let (card, wide) = (self.pics.sizes.card, self.pics.sizes.wide);
        let art = c.picture.as_deref();
        let own = art.and_then(|p| self.one(p, c.shape(card), now));
        // only where a theme can show it, and only in a theme that says how large
        let wide = wide
            .filter(|_| c.has_wide())
            .and_then(|s| self.one(c.wide.as_deref().or(art)?, Shape::of(Some(s)), false));
        (own, wide)
    }

    /// The picture of the file `src` in this shape; `None` as long as there is none. `now`: one that was made before is read at once.
    pub(crate) fn one(&mut self, src: &Path, shape: Shape, now: bool) -> Option<Image> {
        let key = (src.to_path_buf(), shape);
        if let Some(i) = self.have.get(&key) {
            return i.clone();
        }
        if self.waiting.contains_key(&key) {
            return None;
        }
        if now && let Some(p) = self.store.there(src, shape).and_then(|f| pixels(&f)) {
            let i = Some(Image::from_rgb8(p));
            self.have.insert(key, i.clone());
            return i;
        }
        self.send(key);
        None
    }

    fn send(&mut self, key: (PathBuf, Shape)) {
        if self.ask.is_none() {
            let (ask, jobs) = channel::<(PathBuf, Shape)>();
            let (tx, rx) = channel();
            let store = self.store.clone();
            let started = std::thread::Builder::new()
                .name("lco-card-art".into())
                .spawn(move || {
                    // (it ends with the guide)
                    for (src, shape) in jobs {
                        let got = store.make(&src, shape).and_then(|f| pixels(&f));
                        if tx.send((src, shape, got)).is_err() {
                            return;
                        }
                    }
                });
            if started.is_err() {
                return; // another try at the next write
            }
            (self.ask, self.answers) = (Some(ask), Some(rx));
        }
        if self
            .ask
            .as_ref()
            .is_some_and(|a| a.send(key.clone()).is_ok())
        {
            self.waiting.insert(key, ());
        }
    }

    /// The thread is at work.
    pub(crate) fn busy(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// Takes in what the thread has made; true: there is something new.
    pub(crate) fn tick(&mut self) -> bool {
        let Some(rx) = &self.answers else {
            return false;
        };
        let mut new = false;
        while let Ok((src, shape, got)) = rx.try_recv() {
            let key = (src, shape);
            self.waiting.remove(&key);
            new |= got.is_some();
            self.have.insert(key, got.map(Image::from_rgb8));
        }
        new
    }
}

fn pixels(file: &Path) -> Option<Pixels> {
    let i = image::open(file).ok()?.into_rgb8();
    let (w, h) = i.dimensions();
    Some(Pixels::clone_from_slice(i.as_raw(), w, h))
}

/// The cards of one guide.
pub struct Cards {
    playing: Option<RunningFacts>,
    /// how long the game had been running, and when that was
    since: Option<(Duration, Instant)>,
    file: PathBuf,
    told: CardsFile,
    /// when the console wrote what is held
    stamp: Option<SystemTime>,
    looked: Instant,
    /// the console answers a press: until then its file may change at any moment
    answer: Option<Instant>,
    shelf: Option<Shelf>,
    job: Option<Receiver<Option<Capture>>>,
    /// a capture was made while the thread looked: it looks again
    again: bool,
    newest: Option<Capture>,
    shown: List,
    /// something may have changed since the last write
    stale: bool,
    art: Art,
    /// the console's socket ([`Cards::heard_by`]); none: nobody asks whether a console runs
    console: Option<PathBuf>,
}

fn stamp(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

impl Cards {
    /// For the guide that opens now over `playing`, which has been running for `running_for`. `file` is the console's.
    pub fn new(
        playing: Option<RunningFacts>,
        running_for: Option<Duration>,
        shelf: Option<Shelf>,
        file: PathBuf,
        pics: Pictures,
        now: Instant,
    ) -> Cards {
        let mut c = Cards {
            playing,
            since: running_for.map(|d| (d, now)),
            file,
            told: CardsFile::default(),
            stamp: None,
            looked: now,
            answer: None,
            shelf,
            job: None,
            again: false,
            newest: None,
            shown: List::default(),
            stale: true,
            art: Art::new(pics),
            console: None,
        };
        c.read();
        c.look();
        c
    }

    /// `socket` is the console's. While nobody listens there its file is what was left of it: the song and the downloads
    /// in it have long gone on or ended, and no press would reach anybody. They are not shown.
    pub fn heard_by(mut self, socket: PathBuf) -> Cards {
        self.console = Some(socket);
        self.gone();
        self
    }

    fn gone(&mut self) {
        if let Some(s) = &self.console
            && !lco_core::guide_sound::is_live(s)
        {
            self.told
                .cards
                .retain(|c| c.kind != gc::MUSIC && c.kind != gc::DOWNLOAD);
            self.stale = true;
        }
    }

    /// The console's file, when it was written since the last look.
    fn read(&mut self) {
        let at = stamp(&self.file);
        if at.is_none() || at == self.stamp {
            return;
        }
        match CardsFile::read(&self.file) {
            Ok(f) => {
                let key = self.playing.as_ref().map_or("", |r| r.id.as_str());
                self.told = f.of(key);
                self.stamp = at;
                self.stale = true;
                self.gone();
            }
            Err(e) => tracing::debug!("cards: {e}"),
        }
    }

    /// A thread looks for the newest capture.
    fn look(&mut self) {
        let Some(shelf) = self.shelf.clone() else {
            return;
        };
        if self.job.is_some() {
            self.again = true;
            return;
        }
        let (tx, rx) = channel();
        let started = std::thread::Builder::new()
            .name("lco-cards".into())
            .spawn(move || {
                let _ = tx.send(shelf.newest());
            });
        if started.is_ok() {
            self.job = Some(rx);
        }
    }

    /// A capture was made, or put away.
    pub fn refresh(&mut self) {
        self.look();
    }

    /// The console was handed a press on a card: what comes of it is in its file in a moment.
    pub fn pressed(&mut self, now: Instant) {
        self.answer = Some(now + ANSWER);
    }

    /// The first thing the opening guide does with them: the newest capture is mostly found by now, or in a moment.
    pub fn settle(&mut self) {
        if let Some(rx) = &self.job
            && let Ok(found) = rx.recv_timeout(PATIENCE)
        {
            self.newest = found;
            self.job = None;
        }
    }

    /// Takes in what the threads found and made, and what the console wrote.
    pub fn tick(&mut self, now: Instant) {
        if let Some(rx) = &self.job {
            match rx.try_recv() {
                Ok(found) => {
                    self.newest = found;
                    self.job = None;
                }
                Err(TryRecvError::Disconnected) => self.job = None,
                Err(TryRecvError::Empty) => {}
            }
            if self.job.is_none() {
                self.stale = true;
                if std::mem::take(&mut self.again) {
                    self.look();
                }
            }
        }
        self.stale |= self.art.tick();
        let asked = self.answer.is_some();
        self.answer = self.answer.filter(|end| now < *end);
        if now.saturating_duration_since(self.looked) >= EVERY {
            self.looked = now;
            // (the words of the game that runs, and the song, move with the clock)
            self.stale = true;
            self.read();
        } else if asked {
            self.read();
        }
    }

    /// When the loop has to come back for them.
    pub fn wake(&self, now: Instant) -> Instant {
        let next = self.looked + EVERY;
        if self.job.is_some() || self.art.busy() || self.answer.is_some() {
            next.min(now + SOON)
        } else {
            next
        }
    }

    /// The cards as they are now. `running`: a picture of the game that runs, for when the console told no better one.
    fn cards(&self, running: Option<&Path>, now: Instant) -> Vec<Card> {
        let picture = self
            .told
            .picture
            .clone()
            .filter(|p| p.is_file())
            // (the icon of an app is no picture for a card)
            .or_else(|| {
                let game = self.playing.as_ref().is_some_and(|g| !globals::is_app(g));
                running.filter(|_| game).map(Path::to_path_buf)
            });
        let wide = self.told.wide.clone().filter(|p| p.is_file());
        let since = self
            .since
            .map(|(d, at)| (d + now.saturating_duration_since(at)).as_secs() as i64);
        let playing = self
            .playing
            .as_ref()
            .map(|g| gc::playing(g, since, self.told.played_s))
            .map(|c| Card { picture, wide, ..c });
        let capture = self
            .newest
            .as_ref()
            .map(|c| gc::capture(c, captures::clock()));
        let told = self.told.at(gc::clock_ms());
        gc::arrange(playing.into_iter().chain(capture), &told)
    }

    /// Writes what changed of `GuideMenu.cards`. `running`: the file of a picture of the game that runs.
    pub fn write(&mut self, ui: &ComponentInstance, running: Option<&Path>, now: Instant) {
        if !std::mem::take(&mut self.stale) {
            return;
        }
        let cards = self.cards(running, now);
        let art = &mut self.art;
        self.shown.show(ui, cards, |i, c| art.of(c, i < AT_ONCE));
    }
}

#[cfg(test)]
#[path = "cards_tests.rs"]
mod tests;
