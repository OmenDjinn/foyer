//! The intro: a video of the user's own before the console comes, and the store its intros come from. SPDX-License-Identifier: GPL-3.0-only
//!
//! The store is steamdeckrepo.com, the catalogue the Decky plugin SDH-AnimationChanger takes Steam's boot videos from. Only its list,
//! pictures and boot videos are used here; the playing is ours. Suspend videos have no place in the console.
use super::*;
use crate::film::Film;
use lco_ext::broker::UreqTransport;
use lco_media::{
    facts::{files, net::Net, sources::Asker},
    heroes,
    intros::{self, Intro, Post},
};
use std::collections::HashSet;
use std::sync::mpsc;

/// What plays at the start.
pub(super) const MODES: [(&str, &str, &str); 3] = [
    ("off", "Off", "The console starts at once."),
    ("one", "One I choose", "The intro you choose below."),
    (
        "shuffle",
        "Shuffle my intros",
        "Another of your intros each time, not the same twice in a row.",
    ),
];
/// The sections of the store page, as the catalogue is sorted for each.
const SECTIONS: [&str; 4] = ["popular", "new", "liked", "mine"];
/// The pictures of the tiles: the whole picture, never more than this, with its own proportions (the intros are mostly 8:5, the tiles too).
const WIDE: u32 = 320;
const HIGH: u32 = 200;
/// Without a first frame this long, it does not play.
const FIRST: Duration = Duration::from_secs(4);
/// Pictures are kept this many rows around the one in front; farther ones are let go.
const NEAR: usize = 24;

enum Job {
    List,
    Picture(String, String),
}

#[derive(Default)]
pub(super) struct Intros {
    film: RefCell<Option<Film>>,
    /// which playing it is: a frame or the end of one before is not heard
    time: Cell<u64>,
    /// its sound, waiting for the first frame
    wanted: RefCell<Option<PathBuf>>,
    /// its sound, heard now
    sound: RefCell<Option<PathBuf>>,
    /// the console's own start waits for its end
    then_start: Cell<bool>,
    /// it ends if it does not begin, or goes on too long
    timer: Timer,
    store: OnceCell<PathBuf>,
    pictures: OnceCell<PathBuf>,
    jobs: OnceCell<mpsc::Sender<Job>>,
    /// the catalogue; `None` until it came
    list: RefCell<Option<Vec<Post>>>,
    asked: Cell<bool>,
    failed: RefCell<String>,
    section: Cell<usize>,
    /// what the tiles show, in their order
    rows: RefCell<Vec<Tile>>,
    model: RefCell<Rc<VecModel<Value>>>,
    pics: RefCell<HashMap<String, Image>>,
    /// pictures that were asked for and have not come
    waiting: RefCell<HashSet<String>>,
    /// the one being taken in
    taking: RefCell<Option<String>>,
}

/// One tile of the store.
#[derive(Clone)]
struct Tile {
    id: String,
    /// where its picture is: an address, or a file of an intro that is here
    picture: String,
    post: Option<Post>,
}

/// "0:12"
fn clock(secs: f64) -> String {
    let t = secs.max(0.0).round() as u64;
    format!("{}:{:02}", t / 60, t % 60)
}
/// "1.2k"
fn many(k: u64) -> String {
    match k {
        0..1000 => k.to_string(),
        1000..10_000 => format!("{:.1}k", k as f64 / 1000.0),
        _ => format!("{}k", k / 1000),
    }
}
/// The tile's picture, small, kept on the disk as it came. Whole: nothing of its edges is cut away.
fn picture(dir: &Path, net: Option<&Net>, at: &str) -> Result<data::Pixels, String> {
    let file = match at.strip_prefix("file://") {
        Some(p) => PathBuf::from(p),
        None => files::get(dir, net, "screenshot", at)?,
    };
    let i = heroes::decode(&file)?
        .resize(WIDE, HIGH, image::imageops::FilterType::Triangle)
        .into_rgba8();
    Ok(data::Pixels {
        w: i.width(),
        h: i.height(),
        px: i.into_raw(),
    })
}

impl Live {
    fn intro_root(&self) -> PathBuf {
        self.home.join("intros")
    }
    fn intro_word(&self, k: &str) -> Option<String> {
        self.set
            .borrow()
            .get(k)
            .and_then(|v| v.as_str())
            .map(str::to_string)
    }
    pub(super) fn intro_mode(&self) -> &'static str {
        let w = self.intro_word("intro-mode");
        MODES
            .iter()
            .find(|m| Some(m.0) == w.as_deref())
            .map_or("off", |m| m.0)
    }
    fn intro_sound_on(&self) -> bool {
        self.set
            .borrow()
            .get("intro-sound")
            .and_then(|v| v.as_bool())
            != Some(false)
    }
    /// Where the catalogue and the tiles' pictures are kept: two folders, as they are pruned apart.
    pub(super) fn intro_set(&self, facts: &Path) {
        let _ = self.intros.store.set(facts.with_file_name("intro-store"));
        let _ = self
            .intros
            .pictures
            .set(facts.with_file_name("intro-pictures"));
        intros::tidy(&self.intro_root());
    }

    // ---- the playing
    /// At the start: an intro plays, and the console's own start waits for it. False: none plays.
    pub fn intro_start(self: &Rc<Live>) -> bool {
        let mode = self.intro_mode();
        if mode == "off" {
            return false;
        }
        let l = intros::installed(&self.intro_root());
        let chosen = self.intro_word("intro-pick").unwrap_or_default();
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        let Some(i) = intros::pick(&l, mode, &chosen, seed).cloned() else {
            return false;
        };
        if mode == "shuffle" {
            // not the same twice in a row
            self.keep("intro-pick", toml::Value::String(i.id.clone()));
        }
        self.intro_play(&i, true)
    }
    pub(super) fn intro_on(&self) -> bool {
        self.intros.film.borrow().is_some()
    }
    /// The sound of the intro, while it is heard.
    pub(super) fn intro_sound(&self) -> Option<PathBuf> {
        self.intros.sound.borrow().clone()
    }
    fn intro_play(self: &Rc<Live>, i: &Intro, start: bool) -> bool {
        let time = self.intros.time.get() + 1;
        self.intros.time.set(time);
        let film = Film::once(
            &i.video(),
            1920,
            move |p, free| {
                post(move |h| {
                    h.intro_frame(time, p);
                    free();
                })
            },
            move || post(move |h| h.intro_ended(time)),
        );
        let f = match film {
            Ok(f) => f,
            Err(e) => {
                tracing::warn!("intro {}: {e}", i.id);
                return false;
            }
        };
        tracing::info!("intro {} plays", i.id);
        *self.intros.film.borrow_mut() = Some(f);
        *self.intros.wanted.borrow_mut() = i.sound_file().filter(|_| self.intro_sound_on());
        self.intros.then_start.set(start);
        self.put("Intro", "ready", b(false));
        self.put("Intro", "active", b(true));
        // the music stops at once: the intro's sound comes with its first frame
        self.music_play();
        let longest = Duration::from_secs_f64(i.secs.clamp(1.0, intros::LONGEST) + 5.0);
        let me = Rc::downgrade(self);
        self.intros
            .timer
            .start(TimerMode::SingleShot, FIRST, move || {
                let Some(h) = me.upgrade() else { return };
                if h.intros.time.get() != time {
                    return;
                }
                if h.get("Intro", "ready") != b(true) {
                    tracing::warn!("the intro shows nothing: it ends");
                    h.intro_finish();
                    return;
                }
                // it has begun: only the whole of it is waited for now
                let me = Rc::downgrade(&h);
                h.intros
                    .timer
                    .start(TimerMode::SingleShot, longest, move || {
                        if let Some(h) = me.upgrade()
                            && h.intros.time.get() == time
                        {
                            h.intro_finish();
                        }
                    });
            });
        true
    }
    fn intro_frame(&self, time: u64, p: SharedPixelBuffer<slint::Rgb8Pixel>) {
        if self.intros.time.get() != time || !self.intro_on() {
            return;
        }
        let aspect = f64::from(p.width()) / f64::from(p.height().max(1));
        self.put("Intro", "frame", Value::Image(Image::from_rgb8(p)));
        if self.get("Intro", "ready") != b(true) {
            self.put("Intro", "aspect", n(aspect));
            self.put("Intro", "ready", b(true));
            let w = self.intros.wanted.borrow_mut().take();
            *self.intros.sound.borrow_mut() = w;
            self.music_play();
        }
    }
    fn intro_ended(self: &Rc<Live>, time: u64) {
        if self.intros.time.get() == time {
            self.intro_finish();
        }
    }
    /// Any key ends it.
    pub(super) fn intro_skip(self: &Rc<Live>) {
        if self.intro_on() {
            self.intro_finish();
        }
    }
    fn intro_finish(self: &Rc<Live>) {
        self.intros.time.set(self.intros.time.get() + 1);
        self.intros.timer.stop();
        let film = self.intros.film.borrow_mut().take();
        drop(film);
        self.intros.wanted.borrow_mut().take();
        self.intros.sound.borrow_mut().take();
        self.put("Intro", "active", b(false));
        self.put("Intro", "ready", b(false));
        self.music_play();
        if self.intros.then_start.replace(false) {
            self.start_clock(true);
            self.focus();
        }
    }

    // ---- the store
    fn intro_jobs(&self) -> mpsc::Sender<Job> {
        self.intros
            .jobs
            .get_or_init(|| {
                let (tx, rx) = mpsc::channel::<Job>();
                let store = self.intros.store.get().cloned().unwrap_or_default();
                let pics = self.intros.pictures.get().cloned().unwrap_or_default();
                let net = self.intro_net().map(std::sync::Arc::new);
                let asker = net.clone().map(|n| Asker::new(n, None, None));
                let _ = std::thread::Builder::new()
                    .name("nxe-intros".into())
                    .spawn(move || {
                        let mut pictures = 0;
                        for j in rx {
                            match j {
                                Job::List => {
                                    let r = intros::catalogue(&store, asker.as_ref());
                                    post(move |h| h.intro_listed(r));
                                }
                                Job::Picture(id, at) => {
                                    let r = picture(&pics, net.as_deref(), &at);
                                    post(move |h| h.intro_picture(id, r));
                                    pictures += 1;
                                    if pictures % 50 == 0 {
                                        files::prune(&pics);
                                    }
                                }
                            }
                        }
                    });
                tx
            })
            .clone()
    }
    /// A trial run reaches the network only when it is told where.
    fn intro_net(&self) -> Option<Net> {
        let over = lco_ext::host::net_override_from(&|k| std::env::var(k).ok());
        (!self.trial || !over.is_empty())
            .then(|| Net::new(std::sync::Arc::new(UreqTransport::new(over))))
    }
    pub(super) fn intro_open(self: &Rc<Live>) {
        self.go("home", "", "intros");
    }
    /// What the page shows: asked for by `go`, so that every way onto it fills it.
    pub(super) fn intro_enter(self: &Rc<Live>) {
        if !self.intros.asked.replace(true) || self.intros.list.borrow().is_none() {
            self.intros.failed.borrow_mut().clear();
            let _ = self.intro_jobs().send(Job::List);
            self.put("Intros", "loading", b(true));
        }
        let at = if self.intros.list.borrow().is_none()
            && intros::installed(&self.intro_root()).is_empty()
        {
            0
        } else {
            self.intros.section.get()
        };
        self.intro_section(at);
    }
    fn intro_listed(self: &Rc<Live>, r: Result<Vec<Post>, String>) {
        self.put("Intros", "loading", b(false));
        match r {
            Ok(l) => {
                tracing::info!("{} intros in the store", l.len());
                *self.intros.list.borrow_mut() = Some(
                    l.into_iter()
                        .filter(|p| f64::from(p.secs) <= intros::LONGEST)
                        .collect(),
                );
            }
            Err(e) => {
                tracing::warn!("the intro store: {e}");
                self.intros.asked.set(false);
                *self.intros.failed.borrow_mut() = if self.trial && self.intro_net().is_none() {
                    "A trial run does not go online.".into()
                } else {
                    "The store could not be reached. Try again later.".into()
                };
            }
        }
        if self.top().page == "intros" {
            self.intro_section(self.intros.section.get());
        }
    }
    /// The tiles of a section, from the top.
    fn intro_section(self: &Rc<Live>, i: usize) {
        let i = i.min(SECTIONS.len() - 1);
        self.intros.section.set(i);
        let mine = intros::installed(&self.intro_root());
        let here: HashSet<&str> = mine.iter().map(|m| m.id.as_str()).collect();
        let chosen = self.intro_word("intro-pick").unwrap_or_default();
        let mode = self.intro_mode();
        let mut tiles = vec![];
        let mut values = vec![];
        if SECTIONS[i] == "mine" {
            for m in &mine {
                let picture = m
                    .picture()
                    .map(|p| format!("file://{}", p.display()))
                    .unwrap_or_default();
                let on = mode == "shuffle" || (mode == "one" && m.id == chosen);
                values.push(self.intro_value(&m.id, &m.title, &m.by, m.secs, None, on, true));
                tiles.push(Tile {
                    id: m.id.clone(),
                    picture,
                    post: None,
                });
            }
        } else if let Some(l) = self.intros.list.borrow().as_ref() {
            let mut l = l.clone();
            intros::sort(&mut l, SECTIONS[i]);
            for p in l {
                let have = here.contains(p.id.as_str());
                let on = have && (mode == "shuffle" || (mode == "one" && p.id == chosen));
                values.push(self.intro_value(
                    &p.id,
                    &p.title,
                    &p.by,
                    f64::from(p.secs),
                    Some(p.likes),
                    on,
                    have,
                ));
                tiles.push(Tile {
                    id: p.id.clone(),
                    picture: p.picture.clone(),
                    post: Some(p),
                });
            }
        }
        // pictures of another section are let go
        let keep: HashSet<&str> = tiles.iter().map(|t| t.id.as_str()).collect();
        self.intros
            .pics
            .borrow_mut()
            .retain(|k, _| keep.contains(k.as_str()));
        let model = Rc::new(VecModel::from(values));
        *self.intros.model.borrow_mut() = model.clone();
        // it says why there are none, so it says nothing where there are some (Lumen drew it under the films, as a warning)
        let some = !tiles.is_empty();
        *self.intros.rows.borrow_mut() = tiles;
        self.put("Intros", "items", Value::Model(ModelRc::from(model)));
        self.put("Intros", "section", n(i as f64));
        let note = if some {
            String::new()
        } else if SECTIONS[i] == "mine" {
            "You have no intros yet. Choose one in the other sections and press A.".to_string()
        } else if self.intros.list.borrow().is_none() {
            self.intros.failed.borrow().clone()
        } else {
            "The store has none.".to_string()
        };
        self.put("Intros", "note", s(&note));
        self.put("Intros", "busy", b(self.intros.taking.borrow().is_some()));
        self.intro_seen(0);
    }
    #[allow(clippy::too_many_arguments)]
    fn intro_value(
        &self,
        id: &str,
        title: &str,
        by: &str,
        secs: f64,
        likes: Option<u64>,
        on: bool,
        have: bool,
    ) -> Value {
        let mut about = vec![];
        if secs > 0.0 {
            about.push(clock(secs));
        }
        if let Some(k) = likes.filter(|k| *k > 0) {
            about.push(format!("{} likes", many(k)));
        }
        if have {
            about.push("yours".into());
        }
        let image = self.intros.pics.borrow().get(id).cloned();
        self.made(
            "intro-item",
            &[
                ("title", s(title)),
                ("by", s(by)),
                ("detail", s(&about.join(", "))),
                ("image", Value::Image(image.clone().unwrap_or_else(clear))),
                ("has-image", b(image.is_some())),
                ("on", b(on)),
                ("have", b(have)),
                (
                    "line",
                    s(&lco_core::ui_words::intro_line(
                        title,
                        by,
                        &about.join(", "),
                        on,
                    )),
                ),
            ],
        )
    }
    /// The tile in front: the pictures near it are asked for, those far from it let go.
    fn intro_seen(&self, at: usize) {
        self.intro_seen_rows(at);
        self.intros_resend();
    }
    /// Live changes the rows of its model in place, which the typed layer cannot see; it gets them again (the caller
    /// holds no borrow).
    fn intros_resend(&self) {
        let v = Value::Model(ModelRc::from(self.intros.model.borrow().clone()));
        self.spike.take("Intros", "items", &v);
    }
    fn intro_seen_rows(&self, at: usize) {
        let rows = self.intros.rows.borrow();
        let model = self.intros.model.borrow().clone();
        let near = at.saturating_sub(NEAR / 2)..(at + NEAR).min(rows.len());
        let jobs = self.intro_jobs();
        let mut pics = self.intros.pics.borrow_mut();
        let mut waiting = self.intros.waiting.borrow_mut();
        for (k, t) in rows.iter().enumerate() {
            if near.contains(&k) {
                if !pics.contains_key(&t.id)
                    && !t.picture.is_empty()
                    && waiting.insert(t.id.clone())
                {
                    let _ = jobs.send(Job::Picture(t.id.clone(), t.picture.clone()));
                }
            } else if (k + 2 * NEAR < at || k > at + 2 * NEAR)
                && pics.remove(&t.id).is_some()
                && let Some(v) = model.row_data(k)
            {
                model.set_row_data(
                    k,
                    with(
                        &v,
                        &[("image", Value::Image(clear())), ("has-image", b(false))],
                    ),
                );
            }
        }
    }
    fn intro_picture(&self, id: String, r: Result<data::Pixels, String>) {
        self.intros.waiting.borrow_mut().remove(&id);
        let p = match r {
            Ok(p) => p,
            Err(e) => {
                tracing::debug!("intro picture {id}: {e}");
                return;
            }
        };
        let k = self.intros.rows.borrow().iter().position(|t| t.id == id);
        let Some(k) = k else { return };
        let i = image_of(&p);
        self.intros.pics.borrow_mut().insert(id, i.clone());
        let model = self.intros.model.borrow().clone();
        if let Some(v) = model.row_data(k) {
            model.set_row_data(
                k,
                with(&v, &[("image", Value::Image(i)), ("has-image", b(true))]),
            );
        }
        self.intros_resend();
    }
    fn intro_tile(&self, k: usize) -> Option<Tile> {
        self.intros.rows.borrow().get(k).cloned()
    }
    fn intro_here(&self, id: &str) -> Option<Intro> {
        intros::installed(&self.intro_root())
            .into_iter()
            .find(|i| i.id == id)
    }
    /// A: it is taken in, and it is the one that plays.
    fn intro_use(self: &Rc<Live>, k: usize) {
        let Some(t) = self.intro_tile(k) else { return };
        if self.intro_here(&t.id).is_some() {
            self.accept();
            self.intro_choose(&t.id);
            return;
        }
        let Some(p) = t.post else { return };
        if self.intros.taking.borrow().is_some() {
            self.toast("Another intro is on its way.");
            return;
        }
        let Some(net) = self.intro_net() else {
            self.refuse("A trial run does not go online.");
            return;
        };
        self.accept();
        *self.intros.taking.borrow_mut() = Some(p.id.clone());
        self.put("Intros", "busy", b(true));
        self.toast(&format!("{} is being downloaded.", p.title));
        let root = self.intro_root();
        let _ = std::thread::Builder::new()
            .name("nxe-intro-take".into())
            .spawn(move || {
                let _ = std::fs::create_dir_all(&root);
                let r = intros::take(&root, &net, &p);
                post(move |h| h.intro_taken(&p.title, r));
            });
    }
    fn intro_taken(self: &Rc<Live>, title: &str, r: Result<Intro, String>) {
        self.intros.taking.borrow_mut().take();
        self.put("Intros", "busy", b(false));
        match r {
            Ok(i) => {
                tracing::info!("intro {} taken in", i.id);
                self.intro_choose(&i.id);
            }
            Err(e) => {
                tracing::warn!("intro {title}: {e}");
                self.refuse(&format!("{title} could not be downloaded.\n{e}"));
            }
        }
        if self.top().page == "intros" {
            self.intro_refresh();
        }
    }
    /// It plays at the start from now on.
    fn intro_choose(self: &Rc<Live>, id: &str) {
        self.keep("intro-pick", toml::Value::String(id.into()));
        let t = match self.intro_mode() {
            "shuffle" => "It is one of the intros that are shuffled at the start.",
            _ => {
                self.keep("intro-mode", toml::Value::String("one".into()));
                "It plays when the console starts."
            }
        };
        self.toast(t);
        if self.top().page == "intros" {
            self.intro_refresh();
        }
    }
    /// The same section again, the marks and the tiles of "Mine" as they are now.
    fn intro_refresh(self: &Rc<Live>) {
        let ids: Vec<String> = self
            .intros
            .rows
            .borrow()
            .iter()
            .map(|t| t.id.clone())
            .collect();
        let mine = SECTIONS[self.intros.section.get()] == "mine";
        let now: Vec<String> = intros::installed(&self.intro_root())
            .into_iter()
            .map(|i| i.id)
            .collect();
        if mine && ids != now {
            self.intro_section(self.intros.section.get());
            return;
        }
        let chosen = self.intro_word("intro-pick").unwrap_or_default();
        let mode = self.intro_mode();
        let model = self.intros.model.borrow().clone();
        let rows = self.intros.rows.borrow().clone();
        for (k, t) in rows.iter().enumerate() {
            let have = now.contains(&t.id);
            let on = have && (mode == "shuffle" || (mode == "one" && t.id == chosen));
            let (title, by, secs, likes) = match (&t.post, self.intro_here(&t.id)) {
                (Some(p), _) => (
                    p.title.clone(),
                    p.by.clone(),
                    f64::from(p.secs),
                    Some(p.likes),
                ),
                (None, Some(i)) => (i.title, i.by, i.secs, None),
                (None, None) => continue,
            };
            let v = self.intro_value(&t.id, &title, &by, secs, likes, on, have);
            if model.row_data(k).as_ref() != Some(&v) {
                model.set_row_data(k, v);
            }
        }
        self.intros_resend();
        self.put("Intros", "busy", b(self.intros.taking.borrow().is_some()));
    }
    /// X: an intro that is here goes.
    fn intro_remove(self: &Rc<Live>, k: usize) {
        let Some(t) = self.intro_tile(k) else { return };
        let Some(i) = self.intro_here(&t.id) else {
            self.toast("It is not on this computer.");
            return;
        };
        match intros::remove(&self.intro_root(), &i.id) {
            Ok(()) => {
                self.accept();
                self.toast(&format!("{} was removed.", i.title));
                if self.intro_word("intro-pick").as_deref() == Some(i.id.as_str()) {
                    self.keep("intro-pick", toml::Value::String(String::new()));
                }
                // no intro is left to play
                if intros::installed(&self.intro_root()).is_empty() && self.intro_mode() != "off" {
                    self.keep("intro-mode", toml::Value::String("off".into()));
                }
                self.intro_refresh();
            }
            Err(e) => self.refuse(&format!("It could not be removed.\n{e}")),
        }
    }
    /// Y: one that is here plays now, as it would at the start.
    fn intro_watch(self: &Rc<Live>, k: usize) {
        let Some(t) = self.intro_tile(k) else { return };
        match self.intro_here(&t.id) {
            Some(i) => {
                self.accept();
                if !self.intro_play(&i, false) {
                    self.refuse("It cannot be played.");
                }
            }
            None => self.toast("Download it first: press A."),
        }
    }
    /// What the page's keys ask for.
    pub(super) fn intros_do(self: &Rc<Live>, what: &str, v: f64) {
        let k = v.max(0.0) as usize;
        match what {
            "section" => self.intro_section(k),
            "use" => self.intro_use(k),
            "remove" => self.intro_remove(k),
            "watch" => self.intro_watch(k),
            "seen" => self.intro_seen(k),
            _ => {}
        }
    }

    // ---- its page of the settings
    pub(super) fn intro_summary(&self) -> String {
        let k = intros::installed(&self.intro_root()).len();
        let mine = match k {
            0 => "no intros yet".to_string(),
            1 => "1 intro".to_string(),
            k => format!("{k} intros"),
        };
        let m = MODES
            .iter()
            .find(|m| m.0 == self.intro_mode())
            .map_or("Off", |m| m.1);
        format!("{m}, {mine}")
    }
    pub(super) fn intro_page(&self) -> Vec<Value> {
        let mine = intros::installed(&self.intro_root());
        let at = MODES
            .iter()
            .position(|m| m.0 == self.intro_mode())
            .unwrap_or(0);
        let mut l = vec![self.pick(
            "intro-mode",
            "Startup intro",
            &MODES,
            at,
            "A video before the console comes. Any key ends it.",
        )];
        if !mine.is_empty() {
            let chosen = self.intro_word("intro-pick").unwrap_or_default();
            let at = mine.iter().position(|i| i.id == chosen).unwrap_or(0);
            let names: Vec<(String, String)> = mine
                .iter()
                .map(|i| (i.id.clone(), i.title.clone()))
                .collect();
            l.push(self.row(
                "intro-pick",
                "choice",
                "Intro",
                &[
                    ("choices", self.choices(&names)),
                    ("selected", n(at as f64)),
                    ("text", s(&names[at].1)),
                    ("help", s("The one that plays when One I choose is on.")),
                ],
            ));
            l.push(self.row(
                "intro-sound",
                "toggle",
                "Intro sound",
                &[
                    ("flag", b(self.intro_sound_on())),
                    ("help", s("At the loudness of the background music.")),
                ],
            ));
            l.push(self.row(
                "intro-watch",
                "button",
                "Watch it now",
                &[("help", s("The one chosen above, as it plays at the start."))],
            ));
        }
        l.push(self.row(
            "intro-store",
            "button",
            "Find intros",
            &[(
                "help",
                s("The intros of steamdeckrepo.com, made by Steam Deck players."),
            )],
        ));
        l.push(self.row(
            "intro-from",
            "info",
            "Where they come from",
            &[(
                "text",
                s("steamdeckrepo.com: the store of the Decky plugin Animation Changer. Each intro is downloaded only when you choose it, into the console's own folder."),
            )],
        ));
        l
    }
    pub(super) fn intro_choose_row(self: &Rc<Live>, id: &str, i: usize) {
        match id {
            "intro-mode" => {
                let m = MODES[i.min(MODES.len() - 1)].0;
                if m != "off" && intros::installed(&self.intro_root()).is_empty() {
                    self.toast("Find an intro first.");
                    return;
                }
                self.keep("intro-mode", toml::Value::String(m.into()));
            }
            "intro-pick" => {
                if let Some(x) = intros::installed(&self.intro_root()).get(i) {
                    self.keep("intro-pick", toml::Value::String(x.id.clone()));
                }
            }
            _ => {}
        }
    }
    pub(super) fn intro_flag(&self, id: &str, on: bool) -> bool {
        if id != "intro-sound" {
            return false;
        }
        self.keep(id, toml::Value::Boolean(on));
        true
    }
    /// A button of its page. False: it is none of them.
    pub(super) fn intro_press(self: &Rc<Live>, id: &str) -> bool {
        match id {
            "intro-store" => self.intro_open(),
            "intro-watch" => {
                let l = intros::installed(&self.intro_root());
                let chosen = self.intro_word("intro-pick").unwrap_or_default();
                match intros::pick(&l, "one", &chosen, 0).cloned() {
                    Some(i) if self.intro_play(&i, false) => self.accept(),
                    _ => self.refuse("It cannot be played."),
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn said_shortly() {
        assert_eq!(clock(12.4), "0:12");
        assert_eq!(clock(71.0), "1:11");
        assert_eq!(many(999), "999");
        assert_eq!(many(1234), "1.2k");
        assert_eq!(many(23_456), "23k");
    }
}

#[cfg(test)]
mod enter_tests {
    use super::*;
    use crate::live::own_theme_tests::rig;

    /// The Welcome tip goes by `page:intros`, not by the store's own route.
    #[test]
    fn every_way_to_the_intros_page_fills_it() {
        let r = rig(false);
        let l = &r.live;
        // a list is there already: nothing is asked of the net
        l.intros.asked.set(true);
        *l.intros.list.borrow_mut() = Some(Vec::new());
        l.go("home", "", "intros");
        let Value::String(note) = r.get("Intros", "note") else {
            panic!("no note");
        };
        assert_eq!(note.as_str(), "The store has none.");
    }

    /// `Intros.note` says why there are none: beside a list it is empty.
    #[test]
    fn the_note_goes_as_soon_as_there_is_a_film() {
        let r = rig(false);
        let l = &r.live;
        let note = || match r.get("Intros", "note") {
            Value::String(s) => s.to_string(),
            v => panic!("{v:?}"),
        };
        l.intros.asked.set(true);
        *l.intros.list.borrow_mut() = Some(Vec::new());
        l.go("home", "", "intros");
        assert_eq!(note(), "The store has none.");
        *l.intros.list.borrow_mut() = Some(vec![Post {
            id: "a1".into(),
            title: "Waves".into(),
            by: "somebody".into(),
            video: "https://example.invalid/a1.webm".into(),
            picture: String::new(),
            page: String::new(),
            secs: 9,
            likes: 3,
            downloads: 5,
            made: "2022-10-08".into(),
        }]);
        l.intro_section(l.intros.section.get());
        assert_eq!(note(), "");
        // the films of this computer: none, and it says so
        let mine = SECTIONS.iter().position(|s| *s == "mine").unwrap();
        l.intro_section(mine);
        assert!(note().starts_with("You have no intros yet."), "{}", note());
    }
}
