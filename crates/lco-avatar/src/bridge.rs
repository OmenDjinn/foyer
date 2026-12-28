//! What the app's `avatar_host.rs` holds: the rules, the worker and the card put together, so that
//! the app only wires them to Slint. It knows no Slint itself: pictures become images through a
//! `Canvas`, and everything the app has to do comes out of `todo`.
//!
//! Everything is called on the thread of the windows, with the time in seconds of one clock that
//! only rises. Nothing in here waits, reads a file, or draws on the CPU: that is the worker's,
//! which wakes the app when there is an answer.
use crate::cast::{Cast, Chose, Entry, FileSays, Message};
use crate::folder::Folder;
use crate::gpu::{Fault, Gpu};
use crate::host::{
    Asker, Event, Gate, Host, Job, Pace, PlaceId, Play, Ready, Renderer, Report, Say, Shown,
    StillId,
};
use crate::look::{Effects, Stage, View};
use crate::plan::ClipInfo;
use crate::refused::Refused;
use crate::still::{Spec, Still};
use crate::worker::{Answer, Made, Task, Wake, Watchdog, Worker};
use std::collections::{HashMap, HashSet};

/// seconds between two looks for a picture that is on its way back from the card
const SOON: f64 = 0.008;
/// seconds between two looks at a worker that is busy
const WATCH: f64 = 1.0;
/// Cards that may refuse a frame. After that every figure is a still until the program is started
/// again.
pub const REFUSED: u32 = 3;

/// The half that is the card's: `Gpu`, or one that is made up.
pub trait Card: Renderer {
    type Picture;
    /// a place's picture, and a number that is another one when the texture is
    fn picture(&self, p: PlaceId) -> Option<(u64, &Self::Picture)>;
    /// what was drawn goes to the card
    fn flush(&mut self);
    fn answer(
        &mut self,
        key: u64,
        result: Result<Made, Refused>,
    ) -> Option<(StillId, Result<Still, Refused>)>;
    /// are pictures on their way back, and which of them will not come
    fn poll(&mut self) -> (bool, Vec<StillId>);
    fn set_stage(&mut self, s: Stage);
    /// the level of effects changed: everything the card has made at the old level goes
    fn set_effects(&mut self, _e: Effects) {}
    /// what went wrong since the last question
    fn fault(&mut self) -> Option<Fault>;
}

impl Card for Gpu {
    type Picture = wgpu::Texture;
    fn picture(&self, p: PlaceId) -> Option<(u64, &wgpu::Texture)> {
        Gpu::picture(self, p)
    }
    fn flush(&mut self) {
        Gpu::flush(self)
    }
    fn answer(
        &mut self,
        key: u64,
        result: Result<Made, Refused>,
    ) -> Option<(StillId, Result<Still, Refused>)> {
        Gpu::answer(self, key, result)
    }
    fn poll(&mut self) -> (bool, Vec<StillId>) {
        Gpu::poll(self)
    }
    fn set_stage(&mut self, s: Stage) {
        Gpu::set_stage(self, s)
    }
    fn set_effects(&mut self, e: Effects) {
        Gpu::set_effects(self, e)
    }
    fn fault(&mut self) -> Option<Fault> {
        Gpu::fault(self)
    }
}

/// Pictures as the app shows them.
pub trait Canvas<P> {
    type Image: Clone;
    /// one see-through pixel, or no picture at all
    fn none(&self) -> Self::Image;
    /// from RGBA with straight alpha
    fn still(&self, s: &Still) -> Self::Image;
    /// from the card's own picture: it changes by itself when the figure moves
    fn live(&self, p: &P) -> Self::Image;
}

/// The card, if there is one.
struct Desk<K> {
    card: Option<K>,
    gone: Vec<PlaceId>,
    emptied: bool,
}

impl<K: Card> Renderer for Desk<K> {
    fn prepare(&mut self, p: PlaceId, spec: &Spec, view: View, w: u32, h: u32) -> Ready {
        self.card
            .as_mut()
            .map_or(Ready::No, |c| c.prepare(p, spec, view, w, h))
    }
    fn clips(&self, p: PlaceId) -> (Vec<ClipInfo>, Option<usize>) {
        self.card.as_ref().map(|c| c.clips(p)).unwrap_or_default()
    }
    fn draw(&mut self, p: PlaceId, play: &Play) -> bool {
        self.card.as_mut().is_some_and(|c| c.draw(p, play))
    }
    fn read_back(&mut self, p: PlaceId, as_still: StillId) -> bool {
        self.card.as_mut().is_some_and(|c| c.read_back(p, as_still))
    }
    fn free(&mut self, p: PlaceId) {
        self.gone.push(p);
        if let Some(c) = &mut self.card {
            c.free(p);
        }
    }
    fn clear(&mut self) {
        self.emptied = true;
        if let Some(c) = &mut self.card {
            c.clear();
        }
    }
}

/// `Avatar`'s plain properties.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    pub available: bool,
    pub live: bool,
    pub revision: i32,
    pub source: &'static str,
    pub name: String,
    pub credit: String,
}

/// What the app has to do now. Everything in it is only there when it is another than the last
/// time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Todo {
    /// set `Avatar.tick`: every picture that is shown is asked for anew
    pub tick: Option<i32>,
    /// start the one timer anew (or stop it); it calls `Bridge::timer`
    pub timer: Option<Pace>,
    pub said: Option<Said>,
    /// `Avatar.presets` and `Avatar.own`
    pub lists: Option<(Vec<Entry>, Vec<Entry>)>,
    /// `Cast::past`, when it is another
    pub past: Option<Vec<Entry>>,
    /// ask `Bridge::portrait` again: there is another one, or none any more
    pub portrait: bool,
    /// sentences for the user
    pub messages: Vec<Message>,
    /// for the app's log: what the card has refused, in wgpu's own words
    pub wrong: Option<String>,
    /// much memory was given back to the allocator: a good moment for `malloc_trim`
    pub freed: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Timer {
    #[default]
    Off,
    Every(f64),
    At(f64),
}

/// What the app was last told, so that `todo` sends only what changed.
#[derive(Default)]
struct Told {
    tick: i32,
    timer: Timer,
    said: Said,
    presets: Vec<Entry>,
    own: Vec<Entry>,
    portrait: Option<StillId>,
    past: Vec<Entry>,
}

pub struct Bridge<K: Card, C: Canvas<K::Picture>> {
    host: Host,
    desk: Desk<K>,
    canvas: C,
    worker: Worker,
    dog: Watchdog,
    stills: HashMap<StillId, C::Image>,
    live: HashMap<PlaceId, (u64, C::Image)>,
    waiting: bool,
    /// the plain properties or the lists may be others
    dirty: bool,
    told: Told,
    /// the app shows a portrait
    portrayed: bool,
    freed: bool,
    /// this card has refused a frame; cards that have
    refuses: bool,
    refused: u32,
    wrong: Option<String>,
    now: f64,
}

impl<K: Card, C: Canvas<K::Picture>> Bridge<K, C> {
    /// `wake` is called when the worker has an answer (see `Wake`): let it post an event that calls
    /// `Bridge::wake` on the thread of the windows. The folder is looked into right away (on the
    /// worker).
    pub fn new(folder: Folder, canvas: C, wake: Wake) -> Bridge<K, C> {
        let worker = Worker::new(folder, wake);
        let b = Bridge {
            host: Host::new(Cast::new()),
            desk: Desk {
                card: None,
                gone: vec![],
                emptied: false,
            },
            canvas,
            worker,
            dog: Watchdog::default(),
            stills: HashMap::new(),
            live: HashMap::new(),
            waiting: false,
            dirty: true,
            told: Told::default(),
            portrayed: false,
            freed: false,
            refuses: false,
            refused: 0,
            wrong: None,
            now: 0.0,
        };
        b.look_into_folder();
        b
    }

    /// The card's half needs the worker too.
    pub fn worker(&self) -> &Worker {
        &self.worker
    }
    pub fn stage(&self) -> Stage {
        *self.host.stage()
    }
    /// the level of effects that was said last (`set_effects`)
    pub fn effects(&self) -> Effects {
        self.host.effects()
    }
    /// pictures a second of the live places that are not among the largest (`set_rate`)
    pub fn rate(&self) -> u32 {
        self.host.rate()
    }
    pub fn report(&self) -> Report {
        self.host.report()
    }
    pub fn cast(&self) -> &Cast {
        &self.host.cast
    }
    pub fn card(&self) -> Option<&K> {
        self.desk.card.as_ref()
    }

    /// A list of what lies in the folder now: at the start, and when a page that shows files is
    /// opened.
    pub fn look_into_folder(&self) {
        self.worker.push(Task::Job(Job::Folder));
    }

    // ---- pictures

    /// `Avatar.frame-of`. Sets no property and asks for no redraw, so it may be called while Slint
    /// works out a binding.
    #[allow(clippy::too_many_arguments)]
    pub fn frame_of(
        &mut self,
        asker: Asker,
        place: &str,
        figure: &str,
        view: &str,
        h: f32,
        now: f64,
    ) -> C::Image {
        self.now = now;
        let shown = self
            .host
            .ask(&mut self.desk, asker, place, figure, view, h, now);
        self.run();
        self.image(shown)
    }

    fn image(&mut self, s: Shown) -> C::Image {
        match s {
            Shown::Nothing => self.canvas.none(),
            Shown::Still(id) => self
                .stills
                .get(&id)
                .cloned()
                .unwrap_or_else(|| self.canvas.none()),
            Shown::Live(p) => {
                let Some((which, pic)) = self.desk.card.as_ref().and_then(|c| c.picture(p)) else {
                    return self.canvas.none();
                };
                match self.live.get(&p) {
                    Some((n, i)) if *n == which => i.clone(),
                    _ => {
                        let i = self.canvas.live(pic);
                        self.live.insert(p, (which, i.clone()));
                        i
                    }
                }
            }
        }
    }

    /// The head of the user's figure as a still of the app's own (`Profile.picture`); none until it
    /// is there. `todo` says when to ask again.
    pub fn portrait(&mut self, h: f32, now: f64) -> Option<C::Image> {
        self.now = now;
        self.portrayed = true;
        let shown = self
            .host
            .ask(&mut self.desk, Asker::App, PORTRAIT, "me", "head", h, now);
        self.run();
        match shown {
            Shown::Still(id) => self.stills.get(&id).cloned(),
            _ => None,
        }
    }

    /// nobody shows the portrait any more
    /// Test and bench support.
    pub fn release_portrait(&mut self, now: f64) {
        self.now = now;
        self.portrayed = false;
        self.host.release(&mut self.desk, PORTRAIT);
        self.run();
    }

    // ---- the rendering notifier

    /// Is there no card, and may there be one? Not after it has refused a frame, until the app has
    /// said that this one is gone.
    pub fn wants_card(&self) -> bool {
        self.desk.card.is_none() && !self.refuses && self.refused < REFUSED
    }

    /// `RenderingSetup` with a card that is Slint's own, `RenderingTeardown` (and a renderer
    /// without wgpu) with none.
    pub fn set_card(&mut self, card: Option<K>, now: f64) {
        self.now = now;
        self.drop_card();
        self.refuses &= card.is_some();
        if let Some(mut c) = card
            && self.wants_card()
        {
            // the app makes a card with the stage (`Bridge::stage`); the level of effects it hears
            // here: one that was said before there was a card, or to a card that is gone
            c.set_effects(self.host.effects());
            self.desk.card = Some(c);
            self.host.gate(&mut self.desk, Gate::Card, true, now);
        }
        self.run();
    }

    fn drop_card(&mut self) {
        self.dirty = true;
        if self.desk.card.is_some() {
            self.host.gate(&mut self.desk, Gate::Card, false, self.now);
            self.desk.card = None;
        }
    }

    /// What went wrong on the card ends no program: a place that could not be made has its still,
    /// and a card that has refused a frame is not used any more.
    fn faults(&mut self) {
        match self.desk.card.as_mut().and_then(|c| c.fault()) {
            None => {}
            Some(Fault::Place(why)) => self.wrong = Some(why),
            Some(Fault::Card(why)) => {
                self.wrong = Some(why);
                self.refuses = true;
                self.refused += 1;
                self.drop_card();
            }
        }
    }

    /// `BeforeRendering` of a window
    pub fn before(&mut self, asker: Asker, now: f64) {
        self.now = now;
        self.host.before(&mut self.desk, asker, now);
        if let Some(c) = &mut self.desk.card {
            c.flush();
        }
        self.faults();
        self.run();
    }

    /// `AfterRendering` of a window
    pub fn after(&mut self, asker: Asker, now: f64) {
        self.now = now;
        self.host.after(&mut self.desk, asker, now);
        self.run();
    }

    // ---- time

    /// the timer that `todo` asked for
    pub fn timer(&mut self, now: f64) {
        self.now = now;
        if matches!(self.told.timer, Timer::At(_)) {
            // it has fired and is off
            self.told.timer = Timer::Off;
        }
        self.host.timer(&mut self.desk, now);
        self.look_back();
        self.dog.look(&self.worker, now);
        // the watchdog's, and those whose wake was lost (there was no event loop yet)
        self.answers();
        self.faults();
        self.run();
    }

    /// the worker has an answer
    pub fn wake(&mut self, now: f64) {
        self.now = now;
        self.look_back();
        self.answers();
        self.faults();
        self.run();
    }

    fn look_back(&mut self) {
        let Some(c) = &mut self.desk.card else {
            self.waiting = false;
            return;
        };
        let (more, lost) = c.poll();
        self.waiting = more;
        for id in lost {
            self.still(id, Err(Refused::Failed));
        }
    }

    fn answers(&mut self) {
        for a in self.worker.answers() {
            let e = match a {
                Answer::Still { id, result } => {
                    self.still(id, result);
                    continue;
                }
                Answer::Work { key, result } => {
                    match self.desk.card.as_mut().and_then(|c| c.answer(key, result)) {
                        Some((id, s)) => {
                            self.still(id, s);
                            continue;
                        }
                        None => Event::Ready,
                    }
                }
                Answer::Folder { files, look } => Event::Folder { files, look },
                Answer::Checked { id, result } => Event::Checked { id, result },
                Answer::Saved(ok) => Event::Saved(ok),
            };
            self.dirty |= e != Event::Ready;
            self.host.event(&mut self.desk, e, self.now);
        }
    }

    fn still(&mut self, id: StillId, s: Result<Still, Refused>) {
        let (bytes, result) = match s {
            Ok(s) => {
                self.stills.insert(id, self.canvas.still(&s));
                (s.px.len(), Ok(()))
            }
            Err(e) => (0, Err(e)),
        };
        self.dirty |= result.is_err();
        self.host
            .event(&mut self.desk, Event::Still { id, bytes, result }, self.now);
    }

    /// what the host wants done
    fn run(&mut self) {
        for j in self.host.jobs() {
            self.freed |= j == Job::Forget;
            self.worker.push(Task::Job(j));
        }
        let dropped: HashSet<StillId> = self.host.dropped().into_iter().collect();
        if !dropped.is_empty() {
            self.worker
                .cancel(|j| matches!(j, Job::Still { id, .. } if dropped.contains(id)));
            self.stills.retain(|id, _| !dropped.contains(id));
        }
        for p in self.desk.gone.drain(..) {
            self.live.remove(&p);
        }
        if std::mem::take(&mut self.desk.emptied) {
            self.live.clear();
        }
    }

    // ---- what the app pushes in

    pub fn gate(&mut self, g: Gate, open: bool, now: f64) {
        self.now = now;
        self.dirty = true;
        if g != Gate::Card {
            self.host.gate(&mut self.desk, g, open, now);
        }
        self.run();
    }

    /// `[avatar]` of the theme
    pub fn set_stage(&mut self, s: Stage, now: f64) {
        self.now = now;
        self.host.set_stage(&mut self.desk, s, now);
        let s = *self.host.stage();
        if let Some(c) = &mut self.desk.card {
            c.set_stage(s);
        }
        self.run();
    }

    /// Settings' "Avatar effects" (`avatar-effects`, "full" or "light"; `Effects::parse`): call it
    /// next to `gate`, at start and when the setting changes.
    pub fn set_effects(&mut self, e: Effects, now: f64) {
        self.now = now;
        self.host.set_effects(&mut self.desk, e, now);
        let e = self.host.effects();
        if let Some(c) = &mut self.desk.card {
            c.set_effects(e);
        }
        self.run();
    }

    /// Settings' "Avatar animation" (`avatar-rate`, 30 or 15): pictures a second of the live
    /// places that are not among the three largest. Nothing is made anew.
    pub fn set_rate(&mut self, rate: u32, now: f64) {
        self.now = now;
        self.dirty = true;
        self.host.set_rate(rate, now);
        self.run();
    }

    pub fn react(&mut self, asker: Asker, place: &str, what: &str, now: f64) {
        self.now = now;
        self.host.react(asker, place, what, now);
    }
    pub fn turn(&mut self, asker: Asker, place: &str, degrees: f32, now: f64) {
        self.now = now;
        self.host.turn(asker, place, degrees, now);
        self.run();
    }
    pub fn look(&mut self, asker: Asker, place: &str, x: f32, y: f32, now: f64) {
        self.now = now;
        self.host.look(asker, place, x, y, now);
    }
    /// `Avatar.notice`
    pub fn notice(&mut self, asker: Asker, place: &str, what: &str, now: f64) -> bool {
        self.now = now;
        self.host.notice(asker, place, what, now)
    }
    /// `Avatar.gaze`
    pub fn gaze(&mut self, asker: Asker, place: &str, x: f32, y: f32, on: bool, now: f64) {
        self.now = now;
        self.host.gaze(asker, place, x, y, on, now);
    }
    /// `Avatar.talk`
    pub fn talk(&mut self, asker: Asker, place: &str, seconds: f64, now: f64) -> bool {
        self.now = now;
        self.host.talk(asker, place, seconds, now)
    }
    /// a game starts, or the user is back from a long one
    pub fn say(&mut self, what: Say, now: f64) {
        self.now = now;
        self.host.say(what, now);
    }
    /// a theme is unloaded, the preview is closed
    pub fn leave(&mut self, asker: Asker, now: f64) {
        self.now = now;
        self.host.leave(&mut self.desk, asker, now);
        self.run();
    }

    /// Everything that concerns the figures themselves: `press`, `may`, `choose`, `answer`, `more`,
    /// `undo`, the form.
    pub fn with_cast<T>(&mut self, now: f64, f: impl FnOnce(&mut Cast) -> T) -> T {
        self.now = now;
        self.dirty = true;
        let t = f(&mut self.host.cast);
        self.host.recast(&mut self.desk);
        self.run();
        t
    }
    pub fn press(&mut self, now: f64) {
        self.host.press(now);
    }
    /// may a theme act now (also for `Themes.open-user-folder`)? Uses the press up.
    pub fn may(&mut self, now: f64) -> bool {
        self.host.cast.may(now)
    }
    /// `Avatar.choose`
    pub fn choose(&mut self, id: &str, now: f64) -> Chose {
        self.with_cast(now, |c| c.choose(id, now))
    }
    /// a past creation is dropped from the list
    pub fn forget(&mut self, id: &str, now: f64) -> bool {
        self.with_cast(now, |c| c.forget(id))
    }
    /// `Avatar.more-presets`
    pub fn more(&mut self, now: f64) -> bool {
        self.with_cast(now, |c| c.more(now))
    }

    // ---- what the app takes out

    /// Call it after every other call but `frame_of` and `portrait`, and do what it says.
    pub fn todo(&mut self) -> Todo {
        let mut t = Todo {
            messages: self.host.cast.messages(),
            freed: std::mem::take(&mut self.freed),
            wrong: self.wrong.take(),
            ..Todo::default()
        };
        if self.told.tick != self.host.tick() {
            self.told.tick = self.host.tick();
            t.tick = Some(self.told.tick);
        }
        let mut soon = match self.host.pace() {
            Pace::Off => f64::INFINITY,
            Pace::Once(s) => s,
            Pace::Every(_) => 0.0,
        };
        if self.waiting {
            soon = soon.min(SOON);
        }
        if self.worker.busy() {
            soon = soon.min(WATCH);
        }
        let next = match self.host.pace() {
            Pace::Every(s) => Timer::Every(s),
            _ if soon.is_finite() => Timer::At(self.now + soon),
            _ => Timer::Off,
        };
        let same = match (next, self.told.timer) {
            // a look that is under way already and comes soon enough
            (Timer::At(a), Timer::At(b)) => b <= a + 0.001 && b > self.now,
            (a, b) => a == b,
        };
        if !same {
            self.told.timer = next;
            t.timer = Some(match next {
                Timer::Off => Pace::Off,
                Timer::Every(s) => Pace::Every(s),
                Timer::At(_) => Pace::Once(soon.max(0.001)),
            });
        }
        if std::mem::take(&mut self.dirty) {
            let FileSays { name, credit } = self.host.cast.says();
            let said = Said {
                available: self.host.available(),
                live: self.host.live(),
                revision: self.host.revision(),
                source: self.host.cast.source(),
                name,
                credit,
            };
            if said != self.told.said {
                // figures were switched off and are on again: the app's own place went with the rest
                t.portrait = self.portrayed && said.available && !self.told.said.available;
                self.told.said = said.clone();
                t.said = Some(said);
            }
            let (presets, own) = (self.host.cast.presets(), self.host.cast.own());
            if presets != self.told.presets || own != self.told.own {
                (self.told.presets, self.told.own) = (presets.clone(), own.clone());
                t.lists = Some((presets, own));
            }
            let past = self.host.cast.past();
            if past != self.told.past {
                self.told.past = past.clone();
                t.past = Some(past);
            }
        }
        let portrait = self.host.portrait();
        if portrait != self.told.portrait {
            self.told.portrait = portrait;
            t.portrait = true;
        }
        t
    }
}

/// the name of the app's own place
pub const PORTRAIT: &str = "portrait";
