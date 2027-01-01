//! Attract mode: after a while without a press the games show themselves. It lies over whatever is open and changes
//! nothing there, so that the first press finds everything as it was left. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::facts::{Said as Told, Want};
use cues::{Cue, How, Oled, Plan, Seen};
use lco_desktop::screens::ScreensOff;
use lco_media::film::{self, Film};
use std::collections::VecDeque;
use std::sync::Arc;

mod cues;

/// the next game's pictures are waited for; what has not come by then is left out
const PATIENCE: Duration = Duration::from_secs(3);
/// the game after the one that is seen is made ready once that one's trailer is settled, or after so long
const AHEAD: Duration = Duration::from_secs(5);
/// so long after it began the screen goes black
const BLACK: Duration = Duration::from_secs(30 * 60);
/// how often it looks what is to be done
const BEAT: Duration = Duration::from_millis(50);
/// a trailer's picture is no wider
const WIDE: u32 = 1920;
/// the mouse counts from here on (px)
const SHAKE: f64 = 24.0;
/// the right stick counts from here on
const PUSH: f32 = 0.5;
/// the two layers of the theme (1.61), the lower one first, and the pictures of the trailers in them
const LAYERS: [&str; 2] = ["lower", "upper"];
const FRAMES: [&str; 2] = ["lower-frame", "upper-frame"];

#[derive(Default)]
pub(super) struct Attract {
    on: Cell<bool>,
    /// lets go of the last pictures once the fade is over
    clear: Timer,
    /// since when nothing has stood in its way
    free: Cell<Option<Instant>>,
    /// since when it runs, or the user asked for another game
    began: Cell<Option<Instant>>,
    /// since when it runs
    start: Cell<Option<Instant>>,
    black: Cell<bool>,
    how: Cell<How>,
    oled: Cell<Oled>,
    /// the games in the order they come, where in it we are, and where the one is that comes
    order: RefCell<Vec<String>>,
    at: Cell<usize>,
    to: Cell<usize>,
    /// the game that is shown, and the one that comes: its pictures and its trailer are on their way
    now: RefCell<Option<Turn>>,
    coming: RefCell<Option<Turn>>,
    /// While a change has begun of which nothing is seen yet: the game that is seen, and where it is in the order.
    before: RefCell<Option<(usize, Turn)>>,
    /// so many games have had a turn
    turns: Cell<u64>,
    /// the user wants the one that comes at once, and went this way in the order (1 or -1)
    hurry: Cell<bool>,
    by: Cell<i64>,
    /// what is still to be done of the change, and when the last of it was done
    beat: Timer,
    cues: RefCell<VecDeque<(u64, Cue)>>,
    cued: Cell<Option<Instant>>,
    layers: RefCell<[Layer; 2]>,
    /// which of the two is seen, since when, and how long it takes to come (ms)
    front: Cell<usize>,
    flipped: Cell<Option<(Instant, u64)>>,
    /// The trailers are numbered as they begin: the last one, the last one whose first picture came (and when), and the last one
    /// that is over.
    films: Cell<u64>,
    came: Cell<u64>,
    plays: Cell<Option<Instant>>,
    over: Cell<u64>,
    /// the one a theme from before 1.61 has; 0: none
    old: Cell<u64>,
    /// the shown game's trailer has begun, or had its chance
    played: Cell<bool>,
    /// since when the shown game is in front
    shown: Cell<Option<Instant>>,
    /// the game the words are of, what is said of it, and since when
    key: RefCell<String>,
    item: RefCell<Option<Value>>,
    named: Cell<Option<Instant>>,
    words: Cell<cues::Words>,
    seen: Cell<Option<Seen>>,
    screens: OnceCell<Arc<dyn ScreensOff>>,
    mouse: Cell<Option<(f64, f64)>>,
}

/// What lies in a layer: a trailer, or else a picture.
#[derive(Default)]
struct Layer {
    key: String,
    film: Option<Film>,
    /// of its trailer; 0: it has none
    number: u64,
}

/// A game whose turn it is, or will be.
struct Turn {
    /// no two have the same: a game may be shown and come again at once
    number: u64,
    key: String,
    id: i64,
    since: Instant,
    /// there is none
    no_hero: bool,
    no_logo: bool,
    film: Trailer,
}

enum Trailer {
    /// what is known of the game has not come
    Unknown,
    /// this address was asked for, and those are left to try
    Asked {
        url: String,
        left: Vec<String>,
    },
    /// the file is there, and how long it is will be known in a moment
    Found(PathBuf),
    Ready(PathBuf, Option<Duration>),
    /// what is known so far has none
    None,
    /// it cannot be had, does not play, or is not wanted
    Bad,
}
impl Trailer {
    fn settled(&self) -> bool {
        matches!(self, Trailer::Ready(..) | Trailer::None | Trailer::Bad)
    }
}

/// What a press does while it runs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Press {
    Next,
    Previous,
    Open,
    Leave,
}

impl Attract {
    /// A change of which nothing is seen yet has not begun: the game that comes is still to come. False: there was none.
    fn undo(&self) -> bool {
        let Some((at, turn)) = self.before.take() else {
            return false;
        };
        *self.coming.borrow_mut() = self.now.replace(Some(turn));
        self.to.set(self.at.replace(at));
        true
    }
}

/// No two runs alike; nothing hangs on it being good.
fn shuffle(l: &mut [String], seed: u64) {
    let mut x = seed | 1;
    for i in (1..l.len()).rev() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        l.swap(i, (x % (i as u64 + 1)) as usize);
    }
}
/// "5" is five minutes, "30s" thirty seconds
/// "s30" is seconds, "m5" minutes; a bare number (as saved before) is minutes too.
fn wait_of(v: &str) -> Option<Duration> {
    let secs: u64 = match (v.strip_prefix('s'), v.strip_prefix('m')) {
        (Some(n), _) => n.parse().ok()?,
        (_, Some(n)) => n.parse::<u64>().ok()? * 60,
        _ => v.parse::<u64>().ok()? * 60,
    };
    (secs > 0).then(|| Duration::from_secs(secs))
}

impl Live {
    pub(super) fn attract_on(&self) -> bool {
        self.attract.on.get()
    }
    fn attract_wait(&self) -> Option<Duration> {
        // tests do not sit through five minutes
        if self.trial
            && let Some(t) = std::env::var("NXE_ATTRACT_SECONDS")
                .ok()
                .and_then(|t| t.parse().ok())
        {
            return Some(Duration::from_secs(t));
        }
        wait_of(&self.value("attract-wait")?)
    }
    /// "video", "slideshow", "dim" or "black"
    fn attract_style(&self) -> String {
        let s = self.value("attract-style").unwrap_or_default();
        // nothing moves for those who want it so
        if s == "video" && self.motion() == 0.0 {
            return "slideshow".into();
        }
        s
    }
    /// Nobody plays, nobody is asked anything, and somebody could see it.
    /// The console is in front, with nothing open over it, and no game runs or starts.
    pub(super) fn attract_may(&self) -> bool {
        let top = self.top();
        self.focused.get()
            && self.launching.borrow().is_none()
            && self.running_keys().is_empty()
            && self.layers.borrow().is_empty()
            && self.entry.borrow().is_none()
            && top.route != "splash"
            && !(top.route == "home"
                && matches!(top.page.as_str(), "first" | "creations" | "editor"))
            && !self
                .attract
                .screens
                .get_or_init(|| {
                    let env = lco_desktop::env_for(self.trial);
                    lco_desktop::screens::start_with(&env, None, Arc::new(|_| ()))
                })
                .off()
    }
    /// once a second
    pub(super) fn attract_tick(self: &Rc<Live>) {
        let a = &self.attract;
        let wait = self.attract_wait();
        if wait.is_none() || !self.attract_may() {
            a.free.set(None);
            self.attract_end();
            return;
        }
        let free = a.free.get().unwrap_or_else(Instant::now);
        a.free.set(Some(free));
        if !a.on.get() {
            let quiet = self.last_input.get().elapsed().min(free.elapsed());
            if wait.is_some_and(|w| quiet >= w) {
                self.attract_begin();
            }
            return;
        }
        if !a.black.get() && a.began.get().is_some_and(|t| t.elapsed() > BLACK) {
            self.attract_black();
        }
        if a.black.get() || !self.attract_games() {
            return;
        }
        let t = text(&self.get("System", "time-text"));
        self.put("Attract", "clock-text", s(&t));
        let named = a.named.get().map(|t| t.elapsed()).unwrap_or_default();
        self.put("Attract", "elapsed-s", n(named.as_secs() as f64));
    }
    pub(super) fn attract_black_now(&self) -> bool {
        self.attract.on.get() && self.attract.black.get()
    }
    fn attract_games(&self) -> bool {
        matches!(
            text(&self.get("Attract", "mode")).as_str(),
            "video" | "slideshow"
        )
    }
    fn attract_begin(self: &Rc<Live>) {
        let a = &self.attract;
        a.clear.stop();
        let mut style = self.attract_style();
        let mut order: Vec<String> = {
            let values = self.values.borrow();
            let rows = self.rows.borrow();
            let l = rows.iter().filter(|r| !r.hidden);
            l.map(|r| r.key.clone())
                .filter(|k| values.contains_key(k))
                .collect()
        };
        if order.is_empty() && style != "black" {
            style = "dim".into();
        }
        let now = std::time::SystemTime::now();
        let seed = now
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(7, |d| d.as_nanos() as u64);
        shuffle(&mut order, seed);
        *a.order.borrow_mut() = order;
        a.at.set(0);
        a.to.set(0);
        a.on.set(true);
        a.black.set(style == "black");
        a.began.set(Some(Instant::now()));
        a.start.set(Some(Instant::now()));
        a.how
            .set(How::of(&self.value("attract-change").unwrap_or_default()));
        a.oled
            .set(Oled::of(&self.value("attract-oled").unwrap_or_default()));
        a.mouse.set(None);
        a.hurry.set(false);
        a.by.set(1);
        a.flipped.set(None);
        a.shown.set(None);
        a.named.set(None);
        a.words.set(cues::Words::default());
        a.seen.set(None);
        a.key.borrow_mut().clear();
        self.film_end();
        self.attract_bare();
        self.put("Attract", "mode", s(&style));
        self.put("Attract", "elapsed-s", n(0.0));
        if self.attract_games() {
            // it is seen as soon as the first game has its pictures
            a.beat.start(TimerMode::Repeated, BEAT, || {
                if let Some(l) = LIVE.with_borrow(std::rc::Weak::upgrade) {
                    l.attract_beat();
                }
            });
            self.attract_beat();
        } else {
            self.put("Attract", "active", b(true));
        }
    }
    /// Nothing is in the layers, and nothing is said.
    fn attract_bare(&self) {
        let a = &self.attract;
        a.front.set(0);
        self.put("Attract", "blend-ms", n(0.0));
        self.put("Attract", "upper-shown", b(false));
        self.put("Attract", "covered", b(false));
        for i in 0..2 {
            self.attract_layer(i, "", None);
            self.put("Attract", FRAMES[i], Value::Image(clear()));
        }
        self.put("Attract", "item", self.made("detail", &[]));
    }
    /// Nothing is on its way any more, and no trailer plays. What is seen stays.
    fn attract_halt(&self) {
        let a = &self.attract;
        a.beat.stop();
        a.cues.borrow_mut().clear();
        *a.now.borrow_mut() = None;
        *a.coming.borrow_mut() = None;
        *a.before.borrow_mut() = None;
        *a.item.borrow_mut() = None;
        *a.layers.borrow_mut() = Default::default();
        self.attract_old_film(false);
    }
    fn attract_black(&self) {
        let a = &self.attract;
        a.black.set(true);
        self.attract_halt();
        self.put("Attract", "mode", s("black"));
        self.attract_bare();
    }
    pub(super) fn attract_end(&self) {
        let a = &self.attract;
        if !a.on.replace(false) {
            return;
        }
        // the item fades for 220 ms (times Motion.scale): a while after that, nothing shows it any more
        a.clear
            .start(TimerMode::SingleShot, Duration::from_millis(1200), || {
                if let Some(l) = LIVE.with_borrow(std::rc::Weak::upgrade)
                    && !l.attract.on.get()
                {
                    l.attract_bare();
                }
            });
        a.free.set(None);
        a.black.set(false);
        a.key.borrow_mut().clear();
        self.attract_halt();
        self.put("Attract", "active", b(false));
        // what played on the page under it plays on
        self.film_look();
    }
    /// The user wants the next game, or the one before.
    fn attract_step(self: &Rc<Live>, by: i64) {
        let a = &self.attract;
        let len = a.order.borrow().len();
        if len == 0 {
            return;
        }
        // several presses in a row count, each of them
        let from = if a.hurry.get() {
            a.to.get()
        } else {
            self.attract_make_way();
            a.at.get()
        };
        a.by.set(by);
        let i = (from as i64 + by).rem_euclid(len as i64) as usize;
        if a.coming.borrow().is_none() || a.to.get() != i {
            self.attract_prepare(i);
        }
        a.hurry.set(true);
        self.attract_beat();
    }
    /// The user presses in the middle of a change. If nothing is seen of it yet, it has not been: the game that is seen is still the
    /// one to count from. If the pictures blend already, they are brought to an end quickly.
    fn attract_make_way(&self) {
        let a = &self.attract;
        let words = !a.undo() && a.cues.borrow().iter().any(|c| c.1 == Cue::Words);
        if a.cues.borrow().is_empty() {
            return;
        }
        let mut left = a.flipped.get().map_or(0, |(t, ms)| {
            ms.saturating_sub(t.elapsed().as_millis() as u64)
        });
        if left > cues::HASTE {
            left = cues::HASTE;
            // an animation takes its time from the moment its property was set: set again, it goes on from where it is
            let upper = a.front.get() == 1;
            self.put("Attract", "upper-shown", b(!upper));
            self.put("Attract", "blend-ms", n(left as f64));
            self.put("Attract", "upper-shown", b(upper));
            a.flipped.set(Some((Instant::now(), left)));
        }
        self.attract_plan(cues::make_way(left, words));
    }
    /// The game at this place is the next one: its pictures and its trailer are asked for.
    fn attract_prepare(self: &Rc<Live>, i: usize) {
        let a = &self.attract;
        let Some(key) = a.order.borrow().get(i).cloned() else {
            return;
        };
        a.to.set(i);
        // it has gone from the library meanwhile
        let id = self
            .rows
            .borrow()
            .iter()
            .find(|r| r.key == key)
            .map_or(0, |r| r.id);
        let films = id != 0 && text(&self.get("Attract", "mode")) == "video";
        let number = a.turns.get() + 1;
        a.turns.set(number);
        *a.coming.borrow_mut() = Some(Turn {
            number,
            key: key.clone(),
            id,
            since: Instant::now(),
            no_hero: id == 0,
            no_logo: id == 0,
            // "Pictures only": whatever is found out about it later, none plays
            film: if films {
                Trailer::Unknown
            } else {
                Trailer::Bad
            },
        });
        if id != 0 {
            self.hero_ask(id, true);
        }
        if films && let Some(own) = self.page_film_of(&key) {
            self.attract_found(number, own);
        }
        // else what is known of it is looked up: `attract_told` has it
    }
    /// A picture or a logo of a game has come, or there is none.
    pub(super) fn attract_art(self: &Rc<Live>, id: i64, what: &str, none: bool) {
        if !self.attract_on() {
            return;
        }
        match self.attract.coming.borrow_mut().as_mut() {
            Some(c) if c.id == id && id != 0 => {
                if what == "hero" {
                    c.no_hero |= none;
                } else {
                    c.no_logo |= none;
                }
            }
            _ => return,
        }
        self.attract_beat();
    }
    // ---- the change from one game to the next: `cues` has the plan, here it is done
    /// Twenty times a second: what is due?
    fn attract_beat(self: &Rc<Live>) {
        let a = &self.attract;
        if !a.on.get() || a.black.get() || !self.attract_games() {
            return;
        }
        loop {
            let Some((wait, cue)) = a.cues.borrow().front().copied() else {
                if self.attract_rest() {
                    continue;
                }
                break;
            };
            let since = a.cued.get().map(|t| t.elapsed()).unwrap_or_default();
            if since < Duration::from_millis(wait) {
                break;
            }
            let mut cue = cue;
            if let Cue::Wait(art) = cue
                && a.came.get() != a.films.get()
            {
                if a.over.get() != a.films.get() && since < PATIENCE {
                    break;
                }
                // it does not play, and is not tried again
                if let Some(t) = a.now.borrow_mut().as_mut() {
                    t.film = Trailer::Bad;
                }
                cue = if art {
                    Cue::Art
                } else {
                    a.cues.borrow_mut().clear();
                    Cue::Clear
                };
            }
            a.cues.borrow_mut().pop_front();
            a.cued.set(Some(Instant::now()));
            self.attract_do(cue);
        }
        self.attract_seen();
    }
    fn attract_plan(&self, l: Plan) {
        self.attract.cued.set(Some(Instant::now()));
        *self.attract.cues.borrow_mut() = l.into();
    }
    /// A game stands. Is there something to begin? Then it is in the plan.
    fn attract_rest(self: &Rc<Live>) -> bool {
        let a = &self.attract;
        let shown = a.shown.get().map(|t| t.elapsed()).unwrap_or_default();
        let how = a.how.get();
        let (ready, settled, length) = match a.now.borrow().as_ref().map(|t| &t.film) {
            Some(Trailer::Ready(_, l)) => (true, true, *l),
            Some(f) => (false, f.settled(), None),
            None => (false, true, None),
        };
        if ready && !a.played.get() && !a.hurry.get() && shown >= how.film_after() {
            a.played.set(true);
            self.attract_plan(cues::trailer());
            return true;
        }
        let first = a.now.borrow().is_none();
        if a.coming.borrow().is_none() && (settled || shown > AHEAD) {
            self.attract_prepare(if first {
                a.to.get()
            } else {
                self.attract_beside(a.at.get())
            });
        }
        let front = a.layers.borrow()[a.front.get()].number;
        let due = first
            || a.hurry.get()
            || if front == 0 {
                shown >= cues::PICTURE
            } else {
                let runs = |l: Duration| l * cues::runs(l);
                let whole = length.map_or(cues::LONGEST, runs);
                let plays = a.plays.get().map(|t| t.elapsed()).unwrap_or_default();
                a.over.get() >= front || plays >= how.turn_after(whole)
            };
        due && self.attract_change()
    }
    /// The place beside this one, the way the user goes, or else the next.
    fn attract_beside(&self, i: usize) -> usize {
        let a = &self.attract;
        let len = a.order.borrow().len().max(1) as i64;
        let by = if a.hurry.get() { a.by.get() } else { 1 };
        (i as i64 + by).rem_euclid(len) as usize
    }
    /// The next game's turn has come. Is all of it there? Then the change begins.
    fn attract_change(self: &Rc<Live>) -> bool {
        let a = &self.attract;
        let kept = |l: &RefCell<Vec<(i64, Image)>>, id: i64| {
            l.borrow().iter().find(|x| x.0 == id).map(|x| x.1.clone())
        };
        let (key, hero, logo, film) = {
            let c = a.coming.borrow();
            let Some(c) = c.as_ref() else { return false };
            let (hero, logo) = (kept(&self.hero_kept, c.id), kept(&self.logo_kept, c.id));
            let all = (hero.is_some() || c.no_hero) && (logo.is_some() || c.no_logo);
            if !all && c.since.elapsed() < PATIENCE {
                return false;
            }
            let film = matches!(c.film, Trailer::Ready(..));
            (c.key.clone(), hero, logo, film)
        };
        let first = a.now.borrow().is_none();
        let coming = a.coming.borrow_mut().take();
        let was = a.at.replace(a.to.get());
        let Some(item) = self.attract_item(&key, hero, logo) else {
            // it is no more: the one after it
            a.to.set(self.attract_beside(a.to.get()));
            return false;
        };
        let plan = if first {
            cues::first()
        } else if a.hurry.get() {
            cues::by_hand()
        } else {
            cues::change(a.how.get(), film)
        };
        a.hurry.set(false);
        a.played.set(plan.iter().any(|x| x.1 == Cue::Film));
        a.shown.set(None);
        *a.item.borrow_mut() = Some(item);
        let seen = a.now.replace(coming);
        *a.before.borrow_mut() = seen.map(|t| (was, t));
        self.attract_plan(plan);
        true
    }
    fn attract_do(self: &Rc<Live>, cue: Cue) {
        let a = &self.attract;
        let behind = 1 - a.front.get();
        let mut w = a.words.get();
        match cue {
            Cue::Art => {
                let (key, media) = {
                    let item = a.item.borrow();
                    let Some(i) = item.as_ref() else { return };
                    (text(&field(&field(i, "game"), "key")), field(i, "media"))
                };
                self.attract_empty(behind);
                a.layers.borrow_mut()[behind].key = key.clone();
                self.attract_layer(behind, &key, Some(media));
            }
            Cue::Film => self.attract_film(behind),
            Cue::Wait(_) => {}
            Cue::Flip(ms) => {
                a.front.set(behind);
                a.flipped.set(Some((Instant::now(), ms)));
                *a.before.borrow_mut() = None;
                self.put("Attract", "blend-ms", n(ms as f64));
                self.put("Attract", "upper-shown", b(behind == 1));
                if a.shown.get().is_none() {
                    a.shown.set(Some(Instant::now()));
                }
            }
            Cue::Name(on, ms) => (w.name, w.ms) = (on, ms),
            Cue::Black(on) => {
                w.black = on;
                self.put("Attract", "covered", b(on));
            }
            Cue::Clear => {
                self.attract_empty(behind);
                self.attract_layer(behind, "", None);
            }
            Cue::Words => {
                let Some(item) = a.item.borrow().clone() else {
                    return;
                };
                if a.named.replace(Some(Instant::now())).is_some() {
                    w.games += 1;
                }
                *a.key.borrow_mut() = text(&field(&field(&item, "game"), "key"));
                self.put("Attract", "item", item);
                self.put("Attract", "elapsed-s", n(0.0));
                if self.get("Attract", "active") != b(true) {
                    let t = text(&self.get("System", "time-text"));
                    self.put("Attract", "clock-text", s(&t));
                    self.put("Attract", "active", b(true));
                }
            }
        }
        a.words.set(w);
    }
    /// What is seen of the words, and where: only what has changed is said.
    fn attract_seen(&self) {
        let a = &self.attract;
        let of = |t: &Cell<Option<Instant>>| t.get().map(|t| t.elapsed()).unwrap_or_default();
        let w = cues::Words {
            since: of(&a.named),
            run: of(&a.began),
            whole: of(&a.start),
            ..a.words.get()
        };
        let x = a.oled.get().seen(&w);
        let was = a.seen.replace(Some(x));
        if was == Some(x) {
            return;
        }
        let say = |p: &str, f: &dyn Fn(&Seen) -> Value| {
            if was.as_ref().map(f) != Some(f(&x)) {
                self.put("Attract", p, f(&x));
            }
        };
        say("name-ms", &|x| n(x.ms as f64));
        say("drift-ms", &|x| n(x.drift_ms as f64));
        say("light", &|x| n(f64::from(x.light)));
        say("swapped", &|x| b(x.swapped));
        say("name-shown", &|x| b(x.name));
        say("clock-shown", &|x| b(x.clock));
        say("shade-shown", &|x| b(x.shade));
        say("keys-shown", &|x| b(x.keys));
        say("drift-x", &|x| n(f64::from(x.drift.0)));
        say("drift-y", &|x| n(f64::from(x.drift.1)));
    }

    // ---- the two layers
    /// What the theme has in a layer: the artwork `media`, or else the trailer whose first picture has come.
    fn attract_layer(&self, i: usize, key: &str, media: Option<Value>) {
        let film = b(!key.is_empty() && media.is_none());
        let media = media.unwrap_or_else(|| self.made("media", &[]));
        let l = self.made(
            "attract-layer",
            &[("key", s(key)), ("film", film), ("media", media)],
        );
        self.put("Attract", LAYERS[i], l);
    }
    /// The trailer in this layer stops, and its last picture is let go.
    fn attract_empty(&self, i: usize) {
        let was = std::mem::take(&mut self.attract.layers.borrow_mut()[i]);
        if was.film.is_none() {
            return;
        }
        self.put("Attract", FRAMES[i], Value::Image(clear()));
        if self.attract.layers.borrow().iter().all(|l| l.number == 0) {
            self.attract_old_film(false);
        }
    }
    /// The shown game's trailer begins in this layer.
    fn attract_film(self: &Rc<Live>, i: usize) {
        let a = &self.attract;
        self.attract_empty(i);
        let number = a.films.get() + 1;
        a.films.set(number);
        let (key, film) = {
            let t = a.now.borrow();
            let Some(t) = t.as_ref() else { return };
            let Trailer::Ready(file, length) = &t.film else {
                return a.over.set(number);
            };
            let film = Film::times(
                file,
                WIDE,
                length.map_or(1, cues::runs),
                move |p, free| {
                    post(move |h| {
                        h.attract_frame(number, p);
                        free();
                    });
                },
                move || post(move |h| h.attract_over(number)),
            );
            (t.key.clone(), film)
        };
        match film {
            Ok(f) => {
                a.layers.borrow_mut()[i] = Layer {
                    key,
                    film: Some(f),
                    number,
                }
            }
            Err(e) => {
                tracing::info!("no trailers: ffmpeg: {e}");
                a.over.set(number);
            }
        }
    }
    /// A picture of a trailer.
    fn attract_frame(self: &Rc<Live>, number: u64, p: SharedPixelBuffer<slint::Rgb8Pixel>) {
        let a = &self.attract;
        let Some((i, key)) = ({
            let l = a.layers.borrow();
            let i = l.iter().position(|l| l.number == number);
            i.map(|i| (i, l[i].key.clone()))
        }) else {
            return;
        };
        let aspect = f64::from(p.width()) / f64::from(p.height().max(1));
        let img = Image::from_rgb8(p);
        self.put("Attract", FRAMES[i], Value::Image(img.clone()));
        let first = number > a.came.get();
        if first {
            a.came.set(number);
            a.plays.set(Some(Instant::now()));
            self.attract_layer(i, &key, None);
        }
        // a theme from before 1.61 has one picture for all trailers: that of the game it names
        if number >= a.old.get() && *a.key.borrow() == key {
            self.put("Video", "frame", Value::Image(img));
            if a.old.replace(number) != number {
                self.put("Video", "game-key", s(&key));
                self.put("Video", "slot", s("attract"));
                self.put("Video", "kind", s("trailer"));
                self.put("Video", "aspect", n(aspect));
                self.attract_old_film(true);
            }
        }
        if first {
            self.attract_beat();
        }
    }
    /// `Video`, where a theme from before 1.61 has the trailer from.
    fn attract_old_film(&self, on: bool) {
        if !on {
            self.attract.old.set(0);
        }
        self.put("Video", "active", b(on));
        self.put("Video", "ready", b(on));
        self.put("Video", "fade", n(if on { 1.0 } else { 0.0 }));
    }
    /// A trailer has reached its end, or could not be played.
    fn attract_over(self: &Rc<Live>, number: u64) {
        let a = &self.attract;
        if a.on.get() && number > a.over.get() {
            a.over.set(number);
            self.attract_beat();
        }
    }
    fn attract_item(&self, key: &str, hero: Option<Image>, logo: Option<Image>) -> Option<Value> {
        let g = self.values.borrow().get(key).cloned()?;
        let rows_ = self.rows.borrow();
        let r = rows_.iter().find(|r| r.key == key)?;
        let f = |k: &str, label: &str, t: String| {
            self.made(
                "field",
                &[
                    ("key", s(k)),
                    ("label", s(label)),
                    ("kind", s("text")),
                    ("state", s("value")),
                    ("text", s(&t)),
                    ("progress", n(-1.0)),
                ],
            )
        };
        let mut l = vec![];
        let mut add = |k, label, t: String| {
            if !t.is_empty() {
                l.push(f(k, label, t));
            }
        };
        add("playtime", "Playtime", data::hours_text(r.seconds));
        let last = data::played_text(r.last);
        let last = last.strip_prefix("Played ").unwrap_or(&last);
        let mut c = last.chars();
        let first = c.next().map(|c| c.to_uppercase().to_string());
        add(
            "last_played",
            "Last played",
            first.unwrap_or_default() + c.as_str(),
        );
        if r.platform != r.source_label {
            add("platform", "Platform", r.platform.clone());
        }
        add("store", "Source", r.source_label.clone());
        let media = self.made(
            "media",
            &[
                ("tile", field(&g, "tile")),
                ("cover", field(&g, "cover")),
                ("has-cover", field(&g, "has-cover")),
                (
                    "cover-aspect",
                    n(if self.square_covers() { 1.0 } else { 0.667 }),
                ),
                ("has-hero", b(hero.is_some())),
                ("hero", Value::Image(hero.unwrap_or_else(clear))),
                ("has-logo", b(logo.is_some())),
                ("logo", Value::Image(logo.unwrap_or_else(clear))),
            ],
        );
        Some(self.made(
            "detail",
            &[("game", g), ("media", media), ("fields", rows(l))],
        ))
    }
    // ---- the trailers: what is on the disk; with online info on, the first one of a game is fetched, while the game before it is seen
    /// The game that is shown and the one that comes, where `mine` has something to say of them. It may be the same game twice.
    fn attract_turns<T>(&self, mine: impl Fn(&mut Turn) -> Option<T>) -> Vec<T> {
        let a = &self.attract;
        let all = [&a.now, &a.coming];
        all.iter()
            .filter_map(|t| t.borrow_mut().as_mut().and_then(&mine))
            .collect()
    }
    /// What is known of a game, or a trailer, has come.
    pub(super) fn attract_told(self: &Rc<Live>, t: &Told) {
        if !self.attract.on.get() {
            return;
        }
        match t {
            Told::Meta { key, meta, .. } => {
                let mut l = super::page::trailers(meta);
                l.reverse();
                // the first answer is from the disk; a later one may know of a trailer
                let ask = self.attract_turns(|t| {
                    let open = matches!(t.film, Trailer::Unknown | Trailer::None);
                    (t.key == *key && open).then(|| {
                        t.film = Trailer::None;
                        t.number
                    })
                });
                for number in ask {
                    if !l.is_empty() {
                        self.attract_try(number, l.clone(), true);
                    }
                }
            }
            Told::Video { url, file } if !url.is_empty() => {
                let asked = self.attract_turns(|t| match &mut t.film {
                    Trailer::Asked { url: u, left } if u == url => {
                        Some((t.number, std::mem::take(left)))
                    }
                    _ => None,
                });
                for (number, left) in asked {
                    match file {
                        Some(f) => self.attract_found(number, f.clone()),
                        None => self.attract_try(number, left, false),
                    }
                }
            }
            _ => {}
        }
    }
    /// The next of a game's trailers is tried; `first`: it is the one that plays best, and may be fetched.
    fn attract_try(&self, number: u64, mut left: Vec<String>, first: bool) {
        let url = left.pop();
        self.attract_turns(|t| {
            (t.number == number).then(|| {
                t.film = match &url {
                    Some(u) => Trailer::Asked {
                        url: u.clone(),
                        left: left.clone(),
                    },
                    None => Trailer::Bad,
                };
            })
        });
        if let (Some(url), Some(f)) = (url, self.page.facts.get()) {
            f.fetch(vec![Want::Video { url }], first && self.page_online());
        }
    }
    /// The file is there. How long is it? The change begins before it is over.
    fn attract_found(self: &Rc<Live>, number: u64, file: PathBuf) {
        self.attract_turns(|t| (t.number == number).then(|| t.film = Trailer::Found(file.clone())));
        let read = move || {
            let length = film::length(&file);
            post(move |l| {
                l.attract_turns(|t| {
                    let waits = matches!(&t.film, Trailer::Found(f) if *f == file);
                    (t.number == number && waits)
                        .then(|| t.film = Trailer::Ready(file.clone(), length))
                });
            });
        };
        let named = std::thread::Builder::new().name("nxe-film-length".into());
        if let Err(e) = named.spawn(read) {
            tracing::warn!("no thread: {e}");
        }
    }

    // ---- the presses: all of them are its own while it runs
    /// Was it there to take the press?
    fn attract_press(self: &Rc<Live>, p: Press, pad: bool) -> bool {
        let a = &self.attract;
        if !a.on.get() {
            return false;
        }
        // not seen yet: the press is for what is seen
        if self.get("Attract", "active") != b(true) {
            self.attract_end();
            return false;
        }
        let games = !a.black.get() && self.attract_games();
        match p {
            Press::Next | Press::Previous if games => {
                a.began.set(Some(Instant::now()));
                self.attract_step(if p == Press::Next { 1 } else { -1 });
                return true;
            }
            _ => {}
        }
        let key = a.key.borrow().clone();
        self.repeat.borrow_mut().clear();
        self.attract_end();
        self.used(pad);
        if games && p == Press::Open && !key.is_empty() {
            let top = self.top();
            if top.route != "game" || top.params != key {
                self.sound("accept");
                self.go("game", &key, "");
            }
        }
        true
    }
    pub(super) fn attract_pad(self: &Rc<Live>, e: &PadEvent) -> bool {
        // the intro: a button ends it, and does nothing else
        if self.intro_on() {
            match e {
                PadEvent::NavRelease(_) => return false,
                PadEvent::RightStick { .. } => {}
                _ => self.intro_skip(),
            }
            return true;
        }
        if !self.attract_on() {
            return false;
        }
        let p = match e {
            // a key that was held before it began
            PadEvent::NavRelease(_) => return true,
            PadEvent::RightStick { x, y } if x.abs().max(y.abs()) < PUSH => return false,
            PadEvent::NavPress(Dir::Left) => Press::Previous,
            PadEvent::NavPress(Dir::Right) => Press::Next,
            PadEvent::Accept => Press::Open,
            _ => Press::Leave,
        };
        self.attract_press(p, true)
    }
    /// a key of the keyboard
    pub fn attract_key(
        self: &Rc<Live>,
        k: &slint::winit_030::winit::keyboard::Key,
        again: bool,
    ) -> bool {
        use slint::winit_030::winit::keyboard::{Key as K, NamedKey as N};
        if self.intro_on() {
            if !again {
                self.intro_skip();
            }
            return true;
        }
        if !self.attract_on() {
            return false;
        }
        // the key is still down that ended or turned it
        if again {
            return true;
        }
        self.attract_press(
            match k {
                K::Named(N::ArrowLeft) => Press::Previous,
                K::Named(N::ArrowRight) => Press::Next,
                K::Named(N::Enter) => Press::Open,
                _ => Press::Leave,
            },
            false,
        )
    }
    /// a button or the wheel of the mouse
    pub fn attract_mouse(self: &Rc<Live>) -> bool {
        if self.intro_on() {
            self.intro_skip();
            return true;
        }
        self.attract_press(Press::Leave, false)
    }
    /// The mouse moved: a nudge of the table does not end it.
    pub fn mouse_moved(self: &Rc<Live>, x: f64, y: f64) {
        let from = self.attract.mouse.get().unwrap_or((x, y));
        let far = (x - from.0).hypot(y - from.1) > SHAKE;
        if far || self.attract.mouse.get().is_none() {
            self.attract.mouse.set(Some((x, y)));
        }
        if !far {
            return;
        }
        if self.attract_on() {
            self.attract_mouse();
        }
        self.last_input.set(Instant::now());
    }
    /// what the theme may ask of it
    pub(super) fn attract_called(self: &Rc<Live>, what: &str) {
        let p = match what {
            "next" => Press::Next,
            "prev" => Press::Previous,
            "launch" => Press::Open,
            _ => Press::Leave,
        };
        self.attract_press(p, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_is_off() {
        assert_eq!(wait_of("off"), None);
        assert_eq!(wait_of("0"), None);
        assert_eq!(wait_of("5"), Some(Duration::from_secs(300)));
        assert_eq!(wait_of("m5"), Some(Duration::from_secs(300)));
        assert_eq!(wait_of("s30"), Some(Duration::from_secs(30)));
        assert_eq!(wait_of("s"), None);
        assert_eq!(wait_of("m0"), None);
    }
    #[test]
    fn every_game_has_its_turn() {
        let l: Vec<String> = (0..50).map(|i| i.to_string()).collect();
        let (mut x, mut y) = (l.clone(), l.clone());
        shuffle(&mut x, 1_764_633_600_000_000_000);
        shuffle(&mut y, 1_764_633_601_234_567_890);
        assert_ne!(x, l);
        assert_ne!(x, y);
        x.sort_by_key(|k| k.parse::<u32>().unwrap_or(0));
        assert_eq!(x, l);
        shuffle(&mut [], 3);
    }
    fn turn(number: u64, key: &str) -> Turn {
        Turn {
            number,
            key: key.into(),
            id: 1,
            since: Instant::now(),
            no_hero: false,
            no_logo: false,
            film: Trailer::Unknown,
        }
    }
    fn number(t: &RefCell<Option<Turn>>) -> u64 {
        t.borrow().as_ref().map_or(0, |t| t.number)
    }
    #[test]
    fn a_change_nobody_has_seen_has_not_begun() {
        // game 1 is seen, the change to game 2 waits for its trailer
        let a = Attract::default();
        a.at.set(2);
        a.to.set(2);
        *a.now.borrow_mut() = Some(turn(8, "b"));
        *a.before.borrow_mut() = Some((1, turn(7, "a")));
        assert!(a.undo());
        assert_eq!((a.at.get(), a.to.get()), (1, 2));
        assert_eq!((number(&a.now), number(&a.coming)), (7, 8));
        // so the next one is game 2, which is on its way already, and the one before is game 0
        assert!(!a.undo());
        assert_eq!((a.at.get(), number(&a.coming)), (1, 8));
    }
}
