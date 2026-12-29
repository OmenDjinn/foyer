//! Attract mode: after a while without a press the games show themselves. It lies over whatever is open and changes
//! nothing there, so that the first press finds everything as it was left. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::facts::{self, Said as Told, Want};
use lco_desktop::screens::ScreensOff;
use lco_ext::metadata::GameMeta;
use std::sync::Arc;

/// a picture stands, and a trailer plays, for so long
const PICTURE: Duration = Duration::from_secs(14);
const TRAILER: Duration = Duration::from_secs(24);
/// the next game's pictures are waited for; what has not come by then is left out
const PATIENCE: Duration = Duration::from_secs(3);
/// the picture is seen first, then the trailer begins
const FIRST: Duration = Duration::from_millis(2500);
/// so long after it began the screen goes black
const BLACK: Duration = Duration::from_secs(30 * 60);
/// its pictures are no larger: the screen
pub(super) const SIZE: (u32, u32) = (2560, 1440);
/// the mouse counts from here on (px)
const SHAKE: f64 = 24.0;
/// the right stick counts from here on
const PUSH: f32 = 0.5;

#[derive(Default)]
pub(super) struct Attract {
    on: Cell<bool>,
    /// lets go of the last item (a screenshot, 15 MB) once its fade is over
    clear: Timer,
    /// since when nothing has stood in its way
    free: Cell<Option<Instant>>,
    /// since when it runs
    began: Cell<Option<Instant>>,
    black: Cell<bool>,
    /// the games in the order they come, and where in it we are
    order: RefCell<Vec<String>>,
    at: Cell<usize>,
    /// the game that comes next: its pictures are on their way
    coming: RefCell<Option<Coming>>,
    /// the game that is shown
    key: RefCell<String>,
    since: Cell<Option<Instant>>,
    /// its trailer's addresses that have not been tried
    films: RefCell<Vec<String>>,
    asked: RefCell<String>,
    file: RefCell<Option<PathBuf>>,
    /// the game after it, whose picture and trailer are fetched while this one is seen
    ahead: RefCell<String>,
    screens: OnceCell<Arc<dyn ScreensOff>>,
    mouse: Cell<Option<(f64, f64)>>,
}

struct Coming {
    key: String,
    id: i64,
    since: Instant,
    /// there is none
    no_hero: bool,
    no_logo: bool,
    /// the user's own trailer
    own: Option<PathBuf>,
    /// its trailers, once what is known of it has come
    films: Option<Vec<String>>,
    /// its first screenshot, at its largest; the addresses that are left to try, the one asked for first
    shot: Option<Image>,
    shots: Vec<String>,
    no_shot: bool,
}

impl Coming {
    /// the screenshot asked for
    fn asked_shot(&self) -> Option<&String> {
        self.shots.last()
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
        let shown = a.since.get().map(|t| t.elapsed()).unwrap_or_default();
        self.put("Attract", "elapsed-s", n(shown.as_secs() as f64));
        if a.coming.borrow().is_some() {
            return self.attract_look();
        }
        let film = a.file.borrow().is_some();
        if film && shown >= FIRST && !self.film_on() {
            let file = a.file.borrow().clone().unwrap_or_default();
            let key = a.key.borrow().clone();
            // one that does not play is not tried again
            if !self.film_play(&file, &key, "attract", "trailer") {
                *a.file.borrow_mut() = None;
            }
        }
        if shown >= if film { TRAILER } else { PICTURE } {
            self.attract_step(1);
        }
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
        a.on.set(true);
        a.black.set(style == "black");
        a.began.set(Some(Instant::now()));
        a.mouse.set(None);
        a.since.set(None);
        a.key.borrow_mut().clear();
        self.film_end();
        self.put("Attract", "mode", s(&style));
        self.put("Attract", "elapsed-s", n(0.0));
        self.put("Attract", "item", self.made("detail", &[]));
        if self.attract_games() {
            // it is seen as soon as the first game has its pictures
            self.attract_come();
        } else {
            self.put("Attract", "active", b(true));
        }
    }
    fn attract_black(&self) {
        let a = &self.attract;
        a.black.set(true);
        *a.coming.borrow_mut() = None;
        *a.file.borrow_mut() = None;
        a.films.borrow_mut().clear();
        a.ahead.borrow_mut().clear();
        self.film_end();
        self.put("Attract", "mode", s("black"));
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
                    l.put("Attract", "item", l.made("detail", &[]));
                }
            });
        a.free.set(None);
        a.black.set(false);
        a.key.borrow_mut().clear();
        *a.coming.borrow_mut() = None;
        *a.file.borrow_mut() = None;
        a.films.borrow_mut().clear();
        a.asked.borrow_mut().clear();
        a.ahead.borrow_mut().clear();
        self.film_end();
        self.put("Attract", "active", b(false));
        // what played on the page under it plays on
        self.film_look();
    }
    fn attract_step(self: &Rc<Live>, by: i64) {
        let a = &self.attract;
        let len = a.order.borrow().len();
        if len == 0 {
            return;
        }
        let i = (a.at.get() as i64 + by).rem_euclid(len as i64) as usize;
        a.at.set(i);
        self.attract_come();
    }
    /// The game whose turn it is: its pictures are asked for.
    fn attract_come(self: &Rc<Live>) {
        let a = &self.attract;
        let Some(key) = a.order.borrow().get(a.at.get()).cloned() else {
            return;
        };
        // it has gone from the library meanwhile
        let id = self
            .rows
            .borrow()
            .iter()
            .find(|r| r.key == key)
            .map_or(0, |r| r.id);
        *a.coming.borrow_mut() = Some(Coming {
            key: key.clone(),
            id,
            since: Instant::now(),
            no_hero: id == 0,
            no_logo: id == 0,
            own: None,
            films: None,
            shot: None,
            shots: vec![],
            no_shot: id == 0,
        });
        if id != 0 {
            self.hero_ask(id, true);
            // what is known of it is looked up: `attract_told` has it
            let own = self.page_film_of(&key);
            if let Some(c) = a.coming.borrow_mut().as_mut() {
                c.own = own;
            }
        }
        self.attract_look();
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
        self.attract_look();
    }
    /// Is all of it there?
    fn attract_look(self: &Rc<Live>) {
        let a = &self.attract;
        let kept = |l: &RefCell<Vec<(i64, Image)>>, id: i64| {
            l.borrow().iter().find(|x| x.0 == id).map(|x| x.1.clone())
        };
        let (key, hero, logo) = {
            let c = a.coming.borrow();
            let Some(c) = c.as_ref() else { return };
            let (hero, logo) = (kept(&self.hero_kept, c.id), kept(&self.logo_kept, c.id));
            let all = (hero.is_some() || c.no_hero)
                && (logo.is_some() || c.no_logo)
                && (c.shot.is_some() || c.no_shot);
            if !all && c.since.elapsed() < PATIENCE {
                return;
            }
            // a screenshot as large as the screen, in place of the wide banner
            (c.key.clone(), c.shot.clone().or(hero), logo)
        };
        let Some(c) = a.coming.borrow_mut().take() else {
            return;
        };
        a.since.set(Some(Instant::now()));
        let Some(item) = self.attract_item(&key, hero, logo) else {
            return;
        };
        self.film_end();
        *a.file.borrow_mut() = None;
        a.films.borrow_mut().clear();
        a.asked.borrow_mut().clear();
        *a.key.borrow_mut() = key.clone();
        self.put("Attract", "item", item);
        self.put("Attract", "elapsed-s", n(0.0));
        if self.get("Attract", "active") != b(true) {
            let t = text(&self.get("System", "time-text"));
            self.put("Attract", "clock-text", s(&t));
            self.put("Attract", "active", b(true));
        }
        if text(&self.get("Attract", "mode")) != "video" || c.own.is_some() {
            *a.file.borrow_mut() = c.own;
            self.attract_ahead();
        } else if let Some(mut l) = c.films {
            l.reverse();
            *a.films.borrow_mut() = l;
            self.attract_try(true);
        }
        // else it is tried when what is known of it comes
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
    // ---- its picture and trailer: what is on the disk; with online info on, the first trailer of the one that is
    // seen is fetched, and while it is seen the picture and trailer of the next one
    /// What is known of a game, a picture or a trailer has come.
    pub(super) fn attract_told(&self, t: &Told) {
        let a = &self.attract;
        if !a.on.get() {
            return;
        }
        if self.attract_coming(t) {
            return;
        }
        if let Told::Meta { key, meta, .. } = t {
            let ahead = *key == *a.ahead.borrow();
            if ahead {
                return self.attract_fetch_ahead(meta);
            }
        }
        if a.key.borrow().is_empty() || a.file.borrow().is_some() {
            return;
        }
        match t {
            Told::Meta { key, meta, .. } if *key == *a.key.borrow() => {
                // it came after it was shown
                if !a.films.borrow().is_empty() || !a.asked.borrow().is_empty() {
                    return;
                }
                let mut l = super::page::trailers(meta);
                l.reverse();
                *a.films.borrow_mut() = l;
                self.attract_try(true);
            }
            Told::Video { url, file } if !url.is_empty() => {
                let asked = *url == *a.asked.borrow();
                if !asked {
                    return;
                }
                if let Some(f) = file {
                    *a.file.borrow_mut() = Some(f.clone());
                    a.asked.borrow_mut().clear();
                    return self.attract_ahead();
                }
                self.attract_try(false);
            }
            _ => {}
        }
    }
    /// Of the game that comes next: was it for it?
    fn attract_coming(&self, t: &Told) -> bool {
        let a = &self.attract;
        let mut c = a.coming.borrow_mut();
        let Some(c) = c.as_mut() else { return false };
        match t {
            Told::Meta { key, meta, .. } if *key == c.key => {
                // the first answer is from the disk; a later one changes nothing that was asked for
                if c.films.is_some() {
                    return true;
                }
                c.films = Some(super::page::trailers(meta));
                let first = super::page::screenshots(meta).into_iter().next();
                match first {
                    Some(f) => {
                        let large = facts::large(&f);
                        c.shots = if large == f { vec![f] } else { vec![f, large] };
                        self.attract_shot(c);
                    }
                    None => c.no_shot = true,
                }
            }
            Told::Picture { url, size, picture }
                if *size == SIZE && c.asked_shot() == Some(url) =>
            {
                c.shots.pop();
                match picture {
                    Some(p) => c.shot = Some(Image::from_rgba8(p.clone())),
                    None if !c.shots.is_empty() => self.attract_shot(c),
                    None => c.no_shot = true,
                }
            }
            _ => return false,
        }
        true
    }
    fn attract_shot(&self, c: &Coming) {
        let (Some(url), Some(f)) = (c.asked_shot(), self.page.facts.get()) else {
            return;
        };
        let (w, h) = SIZE;
        f.fetch(
            vec![Want::Picture {
                url: url.clone(),
                w,
                h,
            }],
            self.page_online(),
        );
    }
    /// The next of the shown game's trailers is tried; `first`: it is the one that plays best, and may be fetched.
    fn attract_try(&self, first: bool) {
        let a = &self.attract;
        let next = a.films.borrow_mut().pop().unwrap_or_default();
        *a.asked.borrow_mut() = next.clone();
        if next.is_empty() {
            return self.attract_ahead();
        }
        if let Some(f) = self.page.facts.get() {
            f.fetch(vec![Want::Video { url: next }], first && self.page_online());
        }
    }
    /// The shown game's trailer is settled: the next game's are looked up.
    fn attract_ahead(&self) {
        let a = &self.attract;
        if !self.page_online() || a.black.get() || !self.attract_games() {
            return;
        }
        let order = a.order.borrow();
        let Some(key) = order.get((a.at.get() + 1) % order.len().max(1)).cloned() else {
            return;
        };
        if key == *a.key.borrow() || key == *a.ahead.borrow() {
            return;
        }
        let rows = self.rows.borrow();
        let (Some(r), Some(f)) = (rows.iter().find(|r| r.key == key), self.page.facts.get()) else {
            return;
        };
        *a.ahead.borrow_mut() = key;
        f.look(super::page::game_of(r));
    }
    fn attract_fetch_ahead(&self, meta: &GameMeta) {
        let a = &self.attract;
        let key = a.ahead.borrow().clone();
        // only once
        a.ahead.borrow_mut().push('\n');
        let Some(f) = self.page.facts.get() else {
            return;
        };
        let mut wants = vec![];
        if let Some(s) = super::page::screenshots(meta).into_iter().next() {
            wants.push(Want::Keep {
                urls: vec![facts::large(&s), s],
            });
        }
        let slug = self
            .rows
            .borrow()
            .iter()
            .find(|r| r.key == key)
            .map(|r| r.slug.clone());
        let own = slug.and_then(|s| self.user_trailer(&s));
        let film = super::page::trailers(meta).into_iter().next();
        if text(&self.get("Attract", "mode")) == "video"
            && own.is_none()
            && let Some(url) = film
        {
            wants.push(Want::Video { url });
        }
        if !wants.is_empty() {
            f.fetch(wants, true);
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
}
