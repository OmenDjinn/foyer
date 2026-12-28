//! The host's rules as plain code: which places have a figure, which of them are live, when a
//! picture is due, when everything stops and is given back. No card, no window, no threads, no
//! clock of its own: the app calls in with the time in seconds (of any clock that only rises), a
//! `Renderer` draws, and what the worker has to do comes out as `Job`s. The tests drive it with a
//! clock and a renderer that are made up.
//!
//! It is a pull: there is no function that starts a figure and none that ends one. A theme reads
//! `Avatar.frame(...)` in an `image:`; Slint calls `frame-of` for every new `tick`, but only for
//! what it really draws. So whoever is drawn asks, and who stops asking has gone (measured, with
//! the five ways of hiding: covered, invisible, clipped, outside, opacity 0).
use crate::alive::{self, Alive};
use crate::cast::Cast;
use crate::held::{Aloft, Held};
use crate::look::{Effects, Fx, Stage, View};
use crate::plan::{self, ClipInfo, Going, Layer, Plan};
use crate::refused::Refused;
use crate::still::Spec;
use std::collections::{BTreeMap, HashMap};

/// places at once; whoever comes after that gets nothing
pub const PLACES: usize = 64;
/// characters of a place's name
pub const NAME: usize = 64;
/// characters of a figure's name
pub const FIGURE: usize = 160;
/// places that get a picture in every tick
pub const FAST: usize = 3;
/// places that are live at all
pub const LIVE: usize = 12;
/// the slower rate of the two the host may choose (Settings: "Avatar animation", 15 or 30). The Host starts at this one; the app says the setting (default 30) with `set_rate` at start
/// (`Host::set_rate`)
pub const SLOW: u32 = 15;
/// the other rate it may say: a smoother one for the places that are not fast
pub const SLOW_SMOOTH: u32 = 30;
/// and of those that walk (at 15 a walk stutters)
pub const WALK: u32 = 30;
/// and of those that run: their picture moves by ten pixels in a frame, at 30 the feet tremble
pub const RUN: u32 = 60;
/// ticks that were drawn without anybody asking, until a place has gone
pub const GONE: u8 = 3;
/// seconds in which a figure comes to rest before it stops
pub const REST: f64 = 1.0;
/// seconds after which nothing is kept once nobody needs it
pub const KEEP: f64 = 1.0;
/// seconds between two gestures of one name in one place, when a theme asks for them
pub const COOL: f64 = 20.0;
/// asked of a figure that a light lifts, and that it lets go
const LIFT: &str = "lift";
const LAND: &str = "land";
/// seconds a face stays on
pub const FACE: f64 = 2.0;
/// pictures in a row that cannot be drawn, until a place is a still
pub const MISSES: u8 = 3;
/// ticks without any drawn frame until a window counts as not shown
pub const UNSEEN: u32 = 30;
/// seconds between two looks for places that have gone, while nothing is live
pub const SWEEP: f64 = 1.0;
/// seconds a gesture waits for a figure that is not there yet
pub const EARLY: f64 = 3.0;
/// pixels of all live places together
pub const LIVE_PIXELS: u64 = 12_000_000;
/// stills that are kept
pub const STILLS: usize = 64;
/// seconds that one which nobody shows stays, once no figure is shown any more or a gate is shut
pub const SHELF: f64 = 60.0;
pub const STILL_BYTES: usize = 96 << 20;
/// heights of pictures
pub const LOWEST: u32 = 64;
pub const TALLEST: u32 = 2160;
pub const STEP: u32 = 16;

/// Which instance asks. Only a window's own theme gets live figures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Asker {
    Window(u8),
    Overlay,
    Preview,
    /// the app itself (portraits): a still that stays until the app lets go of it
    App,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlaceId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StillId(pub u32);

/// What to show in a place now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// see-through
    Nothing,
    Live(PlaceId),
    Still(StillId),
}

/// The reasons why figures may not move. `true` is always the state in which they may.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    /// figures are switched on in the settings
    Enabled,
    /// somebody is there (not `Motion.idle`: 60 s without input, window inactive, screen off)
    Awake,
    /// no game runs
    NoGame,
    /// motion is not reduced
    Motion,
    /// there is a card, and it is Slint's
    Card,
}

#[derive(Clone, Copy, Debug)]
struct Gates {
    enabled: bool,
    awake: bool,
    no_game: bool,
    motion: bool,
    card: bool,
}

impl Gates {
    fn open(&self) -> bool {
        self.enabled && self.awake && self.no_game && self.motion && self.card
    }
}

/// Is what a live place needs there?
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ready {
    Yes,
    /// the worker is at it
    Wait,
    /// it cannot be had (no room, the file is refused): the place stays a still
    No,
}

/// The half that draws. It is called on the thread that draws the window, so nothing in it may take
/// long; what does goes to the worker.
pub trait Renderer {
    /// Meshes, pipelines, textures of this place: asks the worker for what is missing. Called again
    /// until it says yes or no. While it waits, the place's last picture stays.
    fn prepare(&mut self, p: PlaceId, spec: &Spec, view: View, w: u32, h: u32) -> Ready;
    /// the clips of a place that is ready, and which one its figure stands in
    fn clips(&self, p: PlaceId) -> (Vec<ClipInfo>, Option<usize>);
    /// Draws one picture of a place that is ready. False: it could not (the pose is unfit, the card
    /// is gone); the last picture stays.
    fn draw(&mut self, p: PlaceId, play: &Play) -> bool;
    /// Asks for the place's last picture as a still; the answer is `Event::Still`. False: there is
    /// none.
    fn read_back(&mut self, p: PlaceId, as_still: StillId) -> bool;
    fn free(&mut self, p: PlaceId);
    /// everything: pipelines, meshes, textures, models
    fn clear(&mut self);
}

/// How a figure is posed in one picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Play {
    pub layers: Vec<Layer>,
    /// 0 to 1
    pub breath: f32,
    /// degrees: to the figure's left, upwards
    pub look: (f32, f32),
    /// where the eyes look, -1 to 1: to the figure's left, upwards. The irises of our own figures
    /// move by it, the eye bones or look expressions of a file.
    pub eyes: (f32, f32),
    pub blink: f32,
    /// faces to put on, the first one the figure has
    pub face: &'static [&'static str],
    /// degrees
    pub turn: f32,
    /// how much of the figure's own turn (`Spec::turn`) there is, 0 to 1: none while it goes
    pub own: f32,
    /// how much of the floor's shadow and mirror image there is, 0 to 1
    pub floor: f32,
    /// 0 = as the layers say, 1 = standing still
    pub rest: f32,
    /// seconds of the place's own clock: what the breath goes by
    pub time: f64,
    /// a light holds it, or has just let it go
    pub held: Option<Held>,
}

/// What the worker has to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    /// looks into the user's folder and reads look.toml
    Folder,
    Still {
        id: StillId,
        spec: Spec,
        view: View,
        height: u32,
        turn: i16,
        stage: Stage,
        /// the level of effects it is drawn in
        fx: Fx,
    },
    /// reads a file of the user and says whether it can be used
    Check(String),
    /// writes look.toml
    Save(String),
    /// drops the models it has kept
    Forget,
}

/// What comes back from it, through the app.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Still {
        id: StillId,
        bytes: usize,
        result: Result<(), Refused>,
    },
    Folder {
        files: Vec<crate::cast::OwnFile>,
        look: Option<crate::choices::Saved>,
    },
    Checked {
        id: String,
        result: Result<crate::cast::FileSays, Refused>,
    },
    Saved(bool),
    /// something the renderer was waiting for has come
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pace {
    /// no timer at all
    Off,
    /// a timer that repeats, seconds
    Every(f64),
    /// one call after so many seconds
    Once(f64),
}

/// Faces a theme may ask for, and what they are called in files.
pub const FACES: &[(&str, &[&str])] = &[
    ("smile", &["happy", "relaxed"]),
    ("grin", &["grin", "happy"]),
    ("frown", &["angry", "sad"]),
    ("sad", &["sad"]),
    ("wow", &["surprised", "oh"]),
    ("wink", &["wink", "blinkLeft"]),
    ("smirk", &["smirk", "relaxed"]),
    ("yawn", &["yawn", "oh"]),
    ("think", &["think"]),
    ("sleep", &["sleep", "blink"]),
    ("sleepy", &["sleepy", "sleep", "blink"]),
    ("dizzy", &["dizzy", "surprised"]),
    ("laugh", &["laugh", "happy"]),
    ("cool", &["cool", "relaxed"]),
    ("flat", &["flat", "relaxed"]),
    ("teeth", &["teeth", "grin", "happy"]),
    ("soft", &["soft", "relaxed"]),
];

/// What a theme may tell a figure has happened (`Host::notice`).
pub const NOTICES: &[&str] = &[
    "arrive",
    "focus",
    "select",
    "back",
    "edge",
    "saved",
    "discarded",
    "talk",
];

/// the prefix of a notice that waits for its figure, in `early` and `pending`
const NOTICE: &str = "notice:";

fn names(face: &str) -> &'static [&'static str] {
    FACES
        .iter()
        .find(|(n, _)| *n == face)
        .map_or(&[], |(_, v)| *v)
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Key(Asker, String);

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    /// shows a still
    Still,
    /// is to be live; the renderer gets it ready
    Waiting,
    Live,
}

struct Place {
    id: PlaceId,
    figure: String,
    view: View,
    w: u32,
    h: u32,
    spec: Spec,
    state: State,
    /// the renderer has a picture of it
    drawn: bool,
    due: bool,
    /// somebody asked since the last tick
    asked: bool,
    asked_at: f64,
    gone: u8,
    /// when it was last asked for, counted in asks: the newest still is made first
    stamp: u64,
    /// the still on the shelf that shows this figure, in this view and size
    still: Option<StillId>,
    /// its own last live picture, read back: the same figure, view and size
    own: Option<StillId>,
    /// what was shown before a change, until something of the new figure is there
    old: Option<StillId>,
    /// `No` from the renderer: not asked again for this figure and size
    cannot: bool,
    /// pictures in a row that could not be drawn
    misses: u8,
    plan: Option<Plan>,
    /// a gesture that waits for the figure
    pending: Option<String>,
    seed: u64,
    /// seconds on its own clock
    time: f64,
    moved: f64,
    /// now and goal
    turn: (f32, f32),
    look: ((f32, f32), (f32, f32)),
    /// how much of the floor there is, and of the figure's own turn
    floor: f32,
    stance: f32,
    /// how much of the still that was shown before is left in what moves now
    wake: f32,
    face: Option<(&'static [&'static str], f64)>,
    aloft: Option<Aloft>,
    cool: HashMap<String, f64>,
    /// where it looks, what it did a moment ago, how it speaks
    alive: Alive,
}

#[derive(Clone, Debug, PartialEq)]
struct StillKey {
    spec: Spec,
    view: View,
    h: u32,
    turn: i16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Made {
    Wanted,
    Asked,
    Ready,
    Failed,
}

struct StillSlot {
    id: StillId,
    /// none: the last picture of a place, read back
    key: Option<StillKey>,
    made: Made,
    bytes: usize,
    used: u64,
}

pub struct Host {
    pub cast: Cast,
    stage: Stage,
    effects: Effects,
    /// pictures a second of the live places that are not fast: `SLOW` or `SLOW_SMOOTH`
    slow: u32,
    gates: Gates,
    places: BTreeMap<Key, Place>,
    stills: Vec<StillSlot>,
    ids: u32,
    stamp: u64,
    tick: i32,
    /// windows that drew a frame since the last tick
    drawn: Vec<Asker>,
    /// ticks since a window's last frame
    unseen: BTreeMap<Asker, u32>,
    /// windows that are not shown at all
    hidden: Vec<Asker>,
    last_tick: f64,
    /// since when the figures come to rest
    closing: Option<f64>,
    final_due: bool,
    /// when everything is given back
    give_back: Option<f64>,
    /// when the stills that nobody shows go
    shelf: Option<f64>,
    /// there may be such stills
    loose: bool,
    /// the renderer may hold something
    holding: bool,
    /// the worker may hold models
    models: bool,
    last_sweep: f64,
    now: f64,
    /// gestures for places that nobody has asked for yet
    early: Vec<(Key, String, f64)>,
    /// the last target of `gaze` for each place that has one, so a place that is not there yet (or
    /// is dropped and built again) starts by looking at it
    gazes: Vec<(Key, (f32, f32))>,
    /// when the user last touched anything (a press, or what a notice stands for); none until a
    /// place has been asked for
    quiet_since: Option<f64>,
    jobs: Vec<Job>,
    dropped: Vec<StillId>,
    /// the still the worker is at
    busy: Option<StillId>,
    /// what "me" was when the cast was last looked at
    me: Option<Spec>,
    revision: i32,
}

/// the height a picture is made in
pub fn height(h: f32) -> u32 {
    if h.is_nan() {
        return LOWEST;
    }
    let h = h.clamp(LOWEST as f32, TALLEST as f32);
    ((h / STEP as f32).round() as u32 * STEP).clamp(LOWEST, TALLEST)
}

fn short(s: &str, most: usize) -> String {
    s.chars().take(most).collect()
}

/// towards a goal, the same way at any pace
fn ease(from: f32, to: f32, dt: f64, seconds: f64) -> f32 {
    let x = from + (to - from) * (1.0 - (-dt / seconds).exp()) as f32;
    if (to - x).abs() < 0.01 { to } else { x }
}

impl Host {
    pub fn new(cast: Cast) -> Host {
        Host {
            cast,
            stage: Stage::default(),
            effects: Effects::Full,
            slow: SLOW,
            gates: Gates {
                enabled: true,
                awake: true,
                no_game: true,
                motion: true,
                card: false,
            },
            places: BTreeMap::new(),
            stills: vec![],
            ids: 0,
            stamp: 0,
            tick: 0,
            drawn: vec![],
            unseen: BTreeMap::new(),
            hidden: vec![],
            last_tick: f64::NEG_INFINITY,
            closing: None,
            final_due: false,
            give_back: None,
            shelf: None,
            loose: false,
            holding: false,
            models: false,
            last_sweep: f64::NEG_INFINITY,
            now: 0.0,
            early: vec![],
            gazes: vec![],
            quiet_since: None,
            jobs: vec![],
            dropped: vec![],
            busy: None,
            me: None,
            revision: 0,
        }
    }

    // ---- what the app pushes to the themes, and what it has to do after every call

    /// `Avatar.tick`: every picture is asked for anew when it changes
    pub fn tick(&self) -> i32 {
        self.tick
    }
    /// `Avatar.available`
    pub fn available(&self) -> bool {
        self.gates.enabled
    }
    /// `Avatar.revision`: the user's figure or its look is another one
    pub fn revision(&self) -> i32 {
        self.revision
    }
    /// `Avatar.live`
    pub fn live(&self) -> bool {
        self.gates.open()
    }
    pub fn stage(&self) -> &Stage {
        &self.stage
    }
    /// the level of effects
    pub fn effects(&self) -> Effects {
        self.effects
    }
    /// its numbers
    pub fn fx(&self) -> Fx {
        self.effects.fx()
    }
    /// pictures a second of the live places that are not among the largest
    pub fn rate(&self) -> u32 {
        self.slow
    }
    /// What the worker has to do: what the cast wants to know of a file comes before its stills.
    pub fn jobs(&mut self) -> Vec<Job> {
        let mut v = std::mem::take(&mut self.cast.jobs);
        v.append(&mut self.jobs);
        v
    }
    /// stills whose pictures can go
    pub fn dropped(&mut self) -> Vec<StillId> {
        std::mem::take(&mut self.dropped)
    }
    /// the timer the app should have now
    pub fn pace(&self) -> Pace {
        if self.running() {
            return Pace::Every(self.period());
        }
        let next = self.give_back.into_iter().chain(self.shelf);
        match next.reduce(f64::min) {
            Some(t) => Pace::Once((t - self.now).max(0.001)),
            None => Pace::Off,
        }
    }

    fn period(&self) -> f64 {
        1.0 / self.stage.fps as f64
    }

    fn running(&self) -> bool {
        self.places.values().any(|p| p.state == State::Live)
    }

    fn at(&mut self, now: f64) {
        if now.is_finite() && now > self.now {
            self.now = now;
        }
    }

    fn raise(&mut self) {
        // it never becomes negative: `frame()` of the API text asks for nothing below zero
        self.tick = if self.tick == i32::MAX {
            0
        } else {
            self.tick + 1
        };
    }

    fn id(&mut self) -> u32 {
        self.ids = self.ids.wrapping_add(1);
        self.ids
    }

    /// Nothing is kept once nobody needs it: not at once (a page may just be changing), but after a
    /// second.
    fn settle(&mut self) {
        let live = self.places.values().any(|p| p.state != State::Still);
        if !live {
            self.closing = None;
            self.final_due = false;
        }
        let wanted = self.busy.is_some()
            || self
                .stills
                .iter()
                .any(|s| s.made == Made::Wanted || s.made == Made::Asked);
        // the worker's models and the stills on the shelf may wait for the next question as long as
        // a theme shows figures and they may move at all
        let nobody = self.places.keys().all(|k| k.0 == Asker::App);
        let over = !live && (nobody || !self.gates.open());
        let models = self.models && !wanted && over;
        if !live && (self.holding || models) {
            self.give_back.get_or_insert(self.now + KEEP);
        } else {
            self.give_back = None;
        }
        if !(self.loose && !wanted && over) {
            self.shelf = None;
        } else if self.shelf.is_none() {
            let shown = self.shown();
            self.loose = self.stills.iter().any(|s| !shown.contains(&s.id));
            self.shelf = self.loose.then_some(self.now + SHELF);
        }
    }

    // ---- asking

    /// `Avatar.frame-of`. Cheap when nothing has changed: called for every place in every tick.
    #[allow(clippy::too_many_arguments)]
    pub fn ask(
        &mut self,
        r: &mut dyn Renderer,
        asker: Asker,
        place: &str,
        figure: &str,
        view: &str,
        h: f32,
        now: f64,
    ) -> Shown {
        self.at(now);
        if !self.gates.enabled {
            return Shown::Nothing;
        }
        let (view, h) = (View::parse(view), height(h));
        self.stamp += 1;
        let (stamp, now) = (self.stamp, self.now);
        let key = Key(asker, short(place, NAME));
        match self.places.get_mut(&key) {
            Some(p) => {
                p.asked = true;
                p.asked_at = now;
                p.gone = 0;
                p.stamp = stamp;
                let same = p.view == view && p.h == h && p.figure == figure;
                let still = p.state == State::Still;
                let bare = still && p.own.is_none() && p.still.is_none();
                if !same {
                    let figure = short(figure, FIGURE);
                    self.change(r, &key, figure, view, h);
                } else if still && !p.cannot && self.gates.open() {
                    self.rank(r);
                }
                if same && bare {
                    self.wish(&key);
                }
            }
            None => self.arrive(r, &key, short(figure, FIGURE), view, h),
        }
        self.settle();
        self.show(&key)
    }

    /// a place that nobody has asked for before
    fn arrive(&mut self, r: &mut dyn Renderer, key: &Key, figure: String, view: View, h: u32) {
        let Some(spec) = self.cast.spec(&figure) else {
            return;
        };
        if self.places.len() >= PLACES {
            // where no frames are reported (no card), nobody finds out who has gone: the one that
            // was asked for longest ago makes room
            let old = self
                .places
                .iter()
                .filter(|(k, p)| k.0 != Asker::App && self.now - p.asked_at > 5.0)
                .min_by_key(|(_, p)| p.stamp)
                .map(|(k, _)| k.clone());
            match old {
                Some(k) => self.drop_place(r, &k),
                None => return,
            }
        }
        let id = PlaceId(self.id());
        let (w, h2) = self.stage.size(view, h);
        let seed = plan::hash(&key.1) ^ plan::mix(asker_number(key.0));
        let now = self.now;
        self.quiet_since.get_or_insert(now);
        self.early.retain(|e| now - e.2 <= EARLY);
        let pending = self
            .early
            .iter()
            .position(|e| e.0 == *key)
            .map(|i| self.early.remove(i).1);
        let mut alive = Alive::new();
        if let Some(g) = self.gazes.iter().find(|g| g.0 == *key) {
            alive.gaze.set(g.1.0, g.1.1, true, now);
        }
        self.places.insert(
            key.clone(),
            Place {
                id,
                figure,
                view,
                w,
                h: h2,
                spec,
                state: State::Still,
                drawn: false,
                due: false,
                asked: true,
                asked_at: now,
                gone: 0,
                stamp: self.stamp,
                still: None,
                own: None,
                old: None,
                cannot: false,
                misses: 0,
                plan: None,
                pending,
                seed,
                time: plan::Dice::new(seed).part() * 1000.0,
                moved: now,
                turn: (0.0, 0.0),
                look: ((0.0, 0.0), (0.0, 0.0)),
                floor: 1.0,
                stance: 1.0,
                wake: 0.0,
                face: None,
                aloft: None,
                cool: HashMap::new(),
                alive,
            },
        );
        self.rank(r);
        self.wish(key);
    }

    /// the place shows another figure, view or size
    fn change(&mut self, r: &mut dyn Renderer, key: &Key, figure: String, view: View, h: u32) {
        let Some(spec) = self.cast.spec(&figure) else {
            self.drop_place(r, key);
            return;
        };
        let (w, h) = self.stage.size(view, h);
        let Some(p) = self.places.get_mut(key) else {
            return;
        };
        if p.spec != spec {
            p.cool.clear();
            p.plan = None;
            p.face = None;
            p.aloft = None;
        }
        p.figure = figure;
        p.view = view;
        (p.w, p.h) = (w, h);
        p.spec = spec;
        p.cannot = false;
        p.misses = 0;
        p.due = false;
        if p.state != State::Still {
            // while the figures come to rest nobody new begins
            p.state = if self.gates.open() {
                State::Waiting
            } else {
                State::Still
            };
        }
        // what was shown before is shown until something of the new one is there
        let ready = |id: &StillId| {
            self.stills
                .iter()
                .any(|s| s.id == *id && s.made == Made::Ready)
        };
        let before = p.own.filter(ready).or(p.still.filter(ready)).or(p.old);
        let gone = [p.own, p.old].map(|x| x.filter(|id| Some(*id) != before));
        p.old = before;
        p.own = None;
        p.still = None;
        self.drop_unused(&gone);
        self.rank(r);
        // it may already have been ready and stay so
        self.prepare(r, key);
        self.wish(key);
    }

    fn show(&mut self, key: &Key) -> Shown {
        let Some(p) = self.places.get(key) else {
            return Shown::Nothing;
        };
        if p.drawn && p.state != State::Still {
            return Shown::Live(p.id);
        }
        let ready = |id: &Option<StillId>| {
            id.filter(|id| {
                self.stills
                    .iter()
                    .any(|s| s.id == *id && s.made == Made::Ready)
            })
        };
        // its own last picture first: it stands as the figure stood. While that is under way, the
        // picture itself is still there.
        let best = ready(&p.own).or(ready(&p.still));
        let id = match (best, p.drawn) {
            (Some(id), _) => id,
            (None, true) => return Shown::Live(p.id),
            (None, false) => match ready(&p.old) {
                Some(id) => id,
                None => return Shown::Nothing,
            },
        };
        let stamp = self.stamp;
        if let Some(s) = self.stills.iter_mut().find(|s| s.id == id) {
            s.used = stamp;
        }
        Shown::Still(id)
    }

    // ---- stills

    /// the still of a place that is not live: from the shelf, or on the list of the worker
    fn wish(&mut self, key: &Key) {
        let Some(p) = self.places.get(key) else {
            return;
        };
        // a figure that came to rest keeps its last picture
        if p.state != State::Still || p.own.is_some() {
            return;
        }
        let turn = ((p.turn.1 / 15.0).round() * 15.0).rem_euclid(360.0) as i16;
        let want = StillKey {
            spec: p.spec.clone(),
            view: p.view,
            h: p.h,
            turn,
        };
        if let Some(s) = p
            .still
            .and_then(|id| self.stills.iter().find(|s| s.id == id))
            && s.key.as_ref() == Some(&want)
        {
            return;
        }
        let stamp = self.stamp;
        let found = match self
            .stills
            .iter_mut()
            .find(|s| s.key.as_ref() == Some(&want))
        {
            Some(s) => {
                s.used = stamp;
                s.id
            }
            None => {
                let id = StillId(self.id());
                self.stills.push(StillSlot {
                    id,
                    key: Some(want),
                    made: Made::Wanted,
                    bytes: 0,
                    used: stamp,
                });
                id
            }
        };
        let shown = |id: &StillId| {
            self.stills
                .iter()
                .any(|s| s.id == *id && s.made == Made::Ready)
        };
        if let Some(p) = self.places.get_mut(key) {
            if let Some(s) = p.still.filter(shown) {
                p.old = Some(s);
            }
            p.still = Some(found);
        }
        self.pump();
    }

    /// One still at a time goes to the worker, the one that was asked for last: what has been
    /// scrolled away is never made. One that has no room beside those that are shown waits until
    /// one of them has gone.
    fn pump(&mut self) {
        let wanted: Vec<(u64, StillId)> = self
            .places
            .values()
            .filter_map(|p| p.still.map(|s| (p.stamp, s)))
            .collect();
        self.stills
            .retain(|s| s.made != Made::Wanted || wanted.iter().any(|w| w.1 == s.id));
        if self.busy.is_some() {
            return;
        }
        let shown = self.shown();
        let used: usize = self
            .stills
            .iter()
            .filter(|s| shown.contains(&s.id))
            .map(|s| s.bytes)
            .sum();
        let need = |k: &StillKey| {
            let (w, h) = self.stage.size(k.view, k.h);
            w as usize * h as usize * 4
        };
        let fits = |id: StillId| {
            self.stills.iter().any(|s| {
                s.id == id
                    && s.made == Made::Wanted
                    && s.key
                        .as_ref()
                        .is_some_and(|k| used + need(k) <= STILL_BYTES)
            })
        };
        let best = wanted.into_iter().filter(|w| fits(w.1)).max_by_key(|w| w.0);
        let (Some((_, id)), stage) = (best, self.stage) else {
            return;
        };
        if let Some(s) = self.stills.iter_mut().find(|s| s.id == id)
            && let Some(k) = &s.key
        {
            s.made = Made::Asked;
            self.busy = Some(id);
            self.models = true;
            self.jobs.push(Job::Still {
                id,
                spec: k.spec.clone(),
                view: k.view,
                height: k.h,
                turn: k.turn,
                stage,
                fx: self.effects.fx(),
            });
        }
    }

    /// the stills that places have
    fn shown(&self) -> std::collections::HashSet<StillId> {
        self.places
            .values()
            .flat_map(|p| [p.still, p.own, p.old])
            .flatten()
            .collect()
    }

    /// Keeps the shelf of stills inside its limits: what nobody shows goes, the oldest first.
    fn tidy(&mut self) {
        loop {
            let n = self.stills.len();
            let bytes: usize = self.stills.iter().map(|s| s.bytes).sum();
            if n <= STILLS && bytes <= STILL_BYTES {
                break;
            }
            let shown = self.shown();
            let idle = (0..n).filter(|&i| {
                self.stills[i].made != Made::Asked && !shown.contains(&self.stills[i].id)
            });
            let Some(i) = idle.min_by_key(|&i| self.stills[i].used) else {
                break;
            };
            let id = self.stills[i].id;
            self.drop_still(id);
        }
    }

    fn drop_still(&mut self, id: StillId) {
        if let Some(i) = self.stills.iter().position(|s| s.id == id) {
            self.stills.remove(i);
            self.dropped.push(id);
        }
        for p in self.places.values_mut() {
            for x in [&mut p.still, &mut p.own, &mut p.old] {
                if *x == Some(id) {
                    *x = None;
                }
            }
        }
    }

    /// Pictures of places that have moved on. One that was drawn for a look may be wanted again and
    /// stays on the shelf until room is needed; the last picture of a place is nobody else's and
    /// goes at once.
    fn drop_unused(&mut self, ids: &[Option<StillId>]) {
        // (the minute on the shelf begins anew)
        self.loose = true;
        self.shelf = None;
        for id in ids.iter().flatten() {
            let own = self.stills.iter().any(|s| s.id == *id && s.key.is_none());
            let used = self
                .places
                .values()
                .any(|p| [p.still, p.own, p.old].contains(&Some(*id)));
            if own && !used {
                self.drop_still(*id);
            }
        }
        self.pump();
    }

    // ---- who is live

    fn may(&self, key: &Key, p: &Place) -> bool {
        matches!(key.0, Asker::Window(_))
            && !self.hidden.contains(&key.0)
            && !p.cannot
            && !p.spec.outline
            && !p.figure.starts_with("try:")
    }

    /// The places that are to be live: the largest first, then who was there first, as many as the
    /// limits allow.
    fn order(&self) -> Vec<Key> {
        let mut v: Vec<(&Key, &Place)> =
            self.places.iter().filter(|(k, p)| self.may(k, p)).collect();
        v.sort_by_key(|(_, p)| (std::cmp::Reverse(p.w as u64 * p.h as u64), p.id));
        let (mut out, mut left) = (vec![], LIVE_PIXELS);
        for (k, p) in v {
            let n = p.w as u64 * p.h as u64;
            if out.len() < self.effects.fx().live.min(LIVE) && n <= left {
                left -= n;
                out.push(k.clone());
            }
        }
        out
    }

    /// Makes live who is to be live, and the others stills. While the gates are shut nobody new
    /// becomes live.
    fn rank(&mut self, r: &mut dyn Renderer) {
        if !self.gates.open() {
            return;
        }
        // one round more for each that the renderer cannot have: somebody else moves up
        for _ in 0..LIVE {
            let on = self.order();
            let keys: Vec<Key> = self.places.keys().cloned().collect();
            let mut again = false;
            for k in &keys {
                let live = on.contains(k);
                let Some(p) = self.places.get_mut(k) else {
                    continue;
                };
                match (live, p.state) {
                    (true, State::Still | State::Waiting) => {
                        p.state = State::Waiting;
                        again |= !self.prepare(r, k);
                    }
                    (false, State::Waiting | State::Live) => self.demote(r, k),
                    _ => {}
                }
            }
            if !again {
                break;
            }
        }
    }

    /// Asks the renderer for what a waiting place needs. False: it cannot have it.
    fn prepare(&mut self, r: &mut dyn Renderer, key: &Key) -> bool {
        let now = self.now;
        let Some(p) = self
            .places
            .get_mut(key)
            .filter(|p| p.state == State::Waiting)
        else {
            return true;
        };
        match r.prepare(p.id, &p.spec, p.view, p.w, p.h) {
            Ready::Yes => {
                self.holding = true;
                p.state = State::Live;
                p.due = true;
                p.moved = now;
                if p.plan.is_none() {
                    let (clips, stand) = r.clips(p.id);
                    p.plan = Some(Plan::new(p.seed, clips, stand, now));
                }
                if let (Some(c), true) = (p.pending.take(), p.plan.is_some()) {
                    if let Some(w) = c.strip_prefix(NOTICE) {
                        happened(p, w, now);
                    } else if let Some(plan) = p.plan.as_mut() {
                        if c == LIFT && !plan.has(LIFT) {
                            p.aloft = Some(Aloft::new(now, p.seed));
                        } else {
                            plan.play(&c, now);
                        }
                    }
                }
                true
            }
            Ready::Wait => {
                self.holding = true;
                true
            }
            Ready::No => {
                p.cannot = true;
                p.state = State::Still;
                p.drawn = false;
                r.free(p.id);
                self.wish(key);
                false
            }
        }
    }

    /// A live place becomes a still: its last picture is read back once; until that has come, the
    /// picture itself stays.
    fn demote(&mut self, r: &mut dyn Renderer, key: &Key) {
        let id = StillId(self.id());
        let stamp = self.stamp;
        let Some(p) = self.places.get_mut(key) else {
            return;
        };
        let live = p.state == State::Live;
        p.state = State::Still;
        p.due = false;
        if live && p.drawn && r.read_back(p.id, id) {
            let before = p.own.replace(id);
            self.stills.push(StillSlot {
                id,
                key: None,
                made: Made::Asked,
                bytes: 0,
                used: stamp,
            });
            self.drop_unused(&[before]);
        } else {
            if !p.drawn {
                r.free(p.id);
            }
            self.wish(key);
        }
    }

    fn drop_place(&mut self, r: &mut dyn Renderer, key: &Key) {
        if let Some(p) = self.places.remove(key) {
            r.free(p.id);
            self.drop_unused(&[p.still, p.own, p.old]);
        }
    }

    // ---- time

    /// The app's timer, at the pace of `pace()`. Called more often it does nothing more.
    pub fn timer(&mut self, r: &mut dyn Renderer, now: f64) {
        self.at(now);
        if self.running() && self.now - self.last_tick >= self.period() * 0.5 {
            self.last_tick = self.now;
            self.step(r);
        }
        self.settle();
        if self.give_back.is_some_and(|t| self.now >= t) {
            self.give_back = None;
            if self.holding {
                self.holding = false;
                r.clear();
                // a place whose last picture has not come back yet loses it with the rest: the CPU
                // draws one
                let late: Vec<StillId> = self
                    .stills
                    .iter()
                    .filter(|s| s.key.is_none() && s.made == Made::Asked)
                    .map(|s| s.id)
                    .collect();
                for id in late {
                    self.drop_still(id);
                }
                for p in self.places.values_mut() {
                    p.drawn = false;
                }
                self.all_wish();
            }
            if self.models && self.busy.is_none() {
                self.models = false;
                self.jobs.push(Job::Forget);
            }
        }
        if self.shelf.is_some_and(|t| self.now >= t) {
            self.shelf = None;
            self.loose = false;
            let shown = self.shown();
            let (idle, n) = (self.stills.iter(), self.stills.len());
            let idle: Vec<StillId> = idle.map(|s| s.id).filter(|i| !shown.contains(i)).collect();
            idle.into_iter().for_each(|id| self.drop_still(id));
            if self.stills.len() < n {
                // (the app gives the memory back when it hears of this one)
                self.jobs.push(Job::Forget);
            }
        }
    }

    /// one tick
    fn step(&mut self, r: &mut dyn Renderer) {
        self.count(r);
        self.look_away(r);
        self.drawn.clear();
        match self.closing {
            Some(t) => self.rest(r, t),
            None => self.rank(r),
        }
        if self.running() {
            self.raise();
            self.due();
        }
    }

    /// Who was not asked for since the last tick, although its window drew a frame?
    fn count(&mut self, r: &mut dyn Renderer) {
        let mut gone = vec![];
        for (k, p) in self.places.iter_mut().filter(|(k, _)| k.0 != Asker::App) {
            let drawn = self.drawn.contains(&k.0);
            if p.asked {
                p.gone = 0;
            } else if drawn {
                p.gone += 1;
                if p.gone >= GONE {
                    gone.push(k.clone());
                }
            }
            p.asked &= !drawn;
        }
        for k in gone {
            self.drop_place(r, &k);
        }
    }

    /// A window that has not drawn a frame for half a second of ticks is not shown: its figures
    /// stop. It is back with its next frame.
    fn look_away(&mut self, r: &mut dyn Renderer) {
        let windows: std::collections::BTreeSet<Asker> = self
            .places
            .iter()
            .filter(|(_, p)| p.state == State::Live)
            .map(|(k, _)| k.0)
            .collect();
        self.unseen.retain(|a, _| windows.contains(a));
        for a in windows {
            let n = self.unseen.entry(a).or_insert(0);
            *n = if self.drawn.contains(&a) { 0 } else { *n + 1 };
            if *n >= UNSEEN {
                self.unseen.remove(&a);
                self.hidden.push(a);
                let keys: Vec<Key> = self
                    .places
                    .iter()
                    .filter(|(k, p)| k.0 == a && p.state != State::Still)
                    .map(|(k, _)| k.clone())
                    .collect();
                for k in keys {
                    self.demote(r, &k);
                }
            }
        }
    }

    fn shown_again(&mut self, a: Asker) {
        self.hidden.retain(|h| *h != a);
    }

    /// which live places get a picture in this tick
    fn due(&mut self) {
        let order = self.order();
        let (tick, now, fps) = (self.tick as u32, self.now, self.stage.fps);
        for (i, k) in order.iter().enumerate() {
            let Some(p) = self.places.get_mut(k).filter(|p| p.state == State::Live) else {
                continue;
            };
            let pace = match p.plan.as_mut().map(|x| x.goes(now)) {
                Some(Going::Runs) => RUN,
                Some(Going::Walks) => WALK.max(self.slow),
                _ => self.slow,
            };
            // what is in the air is what one looks at
            let aloft = p.aloft.is_some_and(|a| a.moves(now));
            let every = if i < FAST || aloft {
                1
            } else {
                (fps / pace).max(1)
            };
            p.due |= tick.wrapping_add(p.id.0).is_multiple_of(every) || !p.drawn || self.final_due;
        }
    }

    /// Before a window draws: the pictures that are due in it. Nothing is submitted when none is.
    pub fn before(&mut self, r: &mut dyn Renderer, asker: Asker, now: f64) {
        self.at(now);
        let now = self.now;
        let soft = |k: f32| k * k * (3.0 - 2.0 * k);
        let rest = match self.closing {
            Some(t) => soft(((now - t) / REST).clamp(0.0, 1.0) as f32),
            None => 0.0,
        };
        let (mut gone, mut failed) = (vec![], vec![]);
        let quiet_since = self.quiet_since.unwrap_or(now);
        for (k, p) in self
            .places
            .iter_mut()
            .filter(|(k, p)| k.0 == asker && p.due && p.state == State::Live)
        {
            p.due = false;
            let dt = (now - p.moved).clamp(0.0, 1.0);
            p.moved = now;
            // a figure that dozes breathes slower
            p.time += dt * p.alive.pace() as f64;
            p.turn.0 = ease(p.turn.0, p.turn.1, dt, 0.08);
            p.look.0.0 = ease(p.look.0.0, p.look.1.0, dt, 0.10);
            p.look.0.1 = ease(p.look.0.1, p.look.1.1, dt, 0.10);
            if p.face.is_some_and(|f| now >= f.1) {
                p.face = None;
            }
            if p.aloft.is_some_and(|a| a.over(now)) {
                p.aloft = None;
            }
            let aside = plan::aside(p.seed, p.time);
            let hangs = p.plan.as_mut().is_some_and(|x| x.hangs(now));
            let stays = p.plan.as_mut().is_none_or(|x| x.stays(now));
            let (floor, stance) = (!hangs as u8 as f32, stays as u8 as f32);
            // it begins as the figure in the still stands that was there until now, and wakes up;
            // one that comes into sight in the middle of something has not stood there before
            let calm = p.plan.as_mut().is_none_or(|x| x.calm(now));
            let over = if calm { REST } else { plan::FADE };
            p.wake = match p.drawn {
                true => (p.wake - (dt / over) as f32).max(0.0),
                false => calm as u8 as f32,
            };
            let rest = rest.max(soft(p.wake));
            let dt = if p.drawn { dt } else { 10.0 };
            // nobody has touched anything for a minute: it falls asleep, until the next press
            let quiet = now - quiet_since;
            if quiet >= alive::DOZE_AT
                && p.aloft.is_none()
                && let Some(x) = p.plan.as_mut().filter(|x| !x.dozing())
            {
                x.doze(now);
            }
            let dozes = p.plan.as_ref().is_some_and(|x| x.dozing());
            // the doze clip sinks the head itself: ours must not sink it twice
            p.alive.sunk = p.plan.as_mut().is_some_and(|x| x.sinks(now));
            let seen = p.alive.step(
                p.seed,
                p.time,
                now,
                dt,
                p.look.1,
                aside.glance,
                quiet,
                dozes,
            );
            let look = if p.look.0 != (0.0, 0.0) {
                p.look.0
            } else {
                seen.head
            };
            let look = (look.0, look.1 + seen.bow);
            p.floor = ease(p.floor, floor, dt, 0.15);
            p.stance = ease(p.stance, stance, dt, 0.15);
            // in the air it looks up into the light and does not begin a move of its own (a look round
            // there turned its head away in one jerk)
            if let Some(plan) = p.plan.as_mut() {
                plan.hold(p.aloft.is_some());
            }
            let turn = p.plan.as_mut().map_or(0.0, |x| x.turn(now));
            let held = p.aloft.as_mut().map(|a| {
                let mut h = a.held(now, dt);
                h.k *= 1.0 - rest;
                h.bend *= 1.0 - rest;
                h
            });
            let face = match (p.face, p.aloft) {
                (Some(f), _) => f.0,
                (None, Some(a)) if rest < 1.0 => a.face(now),
                _ => &[],
            };
            // what is not asked for: the mouth of speech, or the face of sleep
            let face = if !face.is_empty() {
                face
            } else if let Some(m) = p.alive.mouth(p.seed, now) {
                m
            } else if dozes && !p.alive.sunk {
                // the doze clip has a face of its own (sleepy lids, a start); only without it
                // does the plain sleep face stand in
                names("sleep")
            } else {
                face
            };
            let play = Play {
                layers: p.plan.as_mut().map(|x| x.layers(now)).unwrap_or_default(),
                breath: 1.0 - rest,
                look: (look.0 * (1.0 - rest), look.1 * (1.0 - rest)),
                eyes: (seen.eyes.0 * (1.0 - rest), seen.eyes.1 * (1.0 - rest)),
                // what the face leaves of the eyes is the figure's to say (`face::owns_eyes`)
                blink: if rest < 1.0 && (!dozes || p.alive.sunk) {
                    seen.blink
                } else {
                    0.0
                },
                face,
                turn: p.turn.0 + turn * (1.0 - rest),
                own: p.stance + (1.0 - p.stance) * rest,
                floor: p.floor + (1.0 - p.floor) * rest,
                rest,
                time: p.time,
                held,
            };
            if r.draw(p.id, &play) {
                p.drawn = true;
                p.misses = 0;
                // the stills of before are not needed any more
                gone.extend([p.own.take(), p.old.take()]);
                p.still = None;
            } else {
                p.misses += 1;
                if p.misses >= MISSES {
                    failed.push(k.clone());
                }
            }
        }
        if !gone.is_empty() {
            self.drop_unused(&gone);
        }
        for k in failed {
            if let Some(p) = self.places.get_mut(&k) {
                p.cannot = true;
            }
            self.demote(r, &k);
        }
        self.settle();
    }

    /// After a window has drawn a frame. With nothing live it also looks, at most once a second,
    /// whether the stills are still shown.
    pub fn after(&mut self, r: &mut dyn Renderer, asker: Asker, now: f64) {
        self.at(now);
        if !self.drawn.contains(&asker) {
            self.drawn.push(asker);
        }
        if self.hidden.contains(&asker) {
            self.shown_again(asker);
            self.rank(r);
        }
        if !self.running()
            && self.now - self.last_sweep >= SWEEP
            && self.places.keys().any(|k| k.0 != Asker::App)
        {
            self.last_sweep = self.now;
            self.count(r);
            self.drawn.clear();
            self.rank(r);
            if !self.places.is_empty() {
                // whoever is shown asks again in the next frame; this makes one frame, not a row of
                // them
                self.raise();
            }
        }
        self.settle();
    }

    // ---- stopping

    pub fn gate(&mut self, r: &mut dyn Renderer, g: Gate, open: bool, now: f64) {
        self.at(now);
        let was = self.gates.open();
        let x = match g {
            Gate::Enabled => &mut self.gates.enabled,
            Gate::Awake => &mut self.gates.awake,
            Gate::NoGame => &mut self.gates.no_game,
            Gate::Motion => &mut self.gates.motion,
            Gate::Card => &mut self.gates.card,
        };
        if *x == open {
            return;
        }
        *x = open;
        if !self.gates.enabled {
            self.empty(r);
        } else if g == Gate::Enabled && !self.gates.open() {
            self.raise();
        } else if self.gates.open() {
            // whoever is shown asks again and becomes live
            self.closing = None;
            self.final_due = false;
            self.rank(r);
            self.raise();
        } else if !open && g == Gate::Card {
            // the card has gone with everything on it
            r.clear();
            self.holding = false;
            self.stop(false);
        } else if !open && g == Gate::Motion {
            // no motion, not even that to a rest: a still takes the place of the picture as soon as
            // it is there
            self.stop(true);
        } else if was {
            for p in self
                .places
                .values_mut()
                .filter(|p| p.state == State::Waiting)
            {
                p.state = State::Still;
            }
            self.all_wish();
            self.closing = Some(self.now);
            self.final_due = false;
        }
        self.settle();
    }

    /// every place is a still from now on; its last picture stays until that still has come, if
    /// there is one
    fn stop(&mut self, keep: bool) {
        self.closing = None;
        self.final_due = false;
        for p in self.places.values_mut() {
            p.state = State::Still;
            p.due = false;
            p.drawn &= keep;
        }
        self.all_wish();
        self.raise();
    }

    /// figures are switched off: nothing stays
    fn empty(&mut self, r: &mut dyn Renderer) {
        let keys: Vec<Key> = self.places.keys().cloned().collect();
        for k in keys {
            self.drop_place(r, &k);
        }
        for s in std::mem::take(&mut self.stills) {
            self.dropped.push(s.id);
        }
        self.early.clear();
        self.gazes.clear();
        self.busy = None;
        self.holding = false;
        self.models = false;
        r.clear();
        self.jobs.retain(|j| !matches!(j, Job::Still { .. }));
        self.jobs.push(Job::Forget);
        self.raise();
    }

    fn all_wish(&mut self) {
        let keys: Vec<Key> = self.places.keys().cloned().collect();
        for k in keys {
            self.wish(&k);
        }
    }

    fn rest(&mut self, r: &mut dyn Renderer, since: f64) {
        let t = self.now - since;
        if t < REST {
            return;
        }
        // one more picture, at rest, then the end; a window that does not draw it is not waited for
        let drawn = self.final_due
            && !self
                .places
                .values()
                .any(|p| p.state == State::Live && p.due);
        self.final_due = true;
        if drawn || t > REST + 0.25 {
            self.closing = None;
            self.final_due = false;
            let keys: Vec<Key> = self
                .places
                .iter()
                .filter(|(_, p)| p.state == State::Live)
                .map(|(k, _)| k.clone())
                .collect();
            for k in keys {
                self.demote(r, &k);
            }
            self.raise();
        }
    }

    // ---- answers of the worker

    pub fn event(&mut self, r: &mut dyn Renderer, e: Event, now: f64) {
        self.at(now);
        match e {
            Event::Still { id, bytes, result } => self.still(r, id, bytes, result),
            Event::Ready => {
                let live = |h: &Host| h.places.values().filter(|p| p.state == State::Live).count();
                let before = live(self);
                self.rank(r);
                if live(self) > before {
                    self.raise();
                }
            }
            Event::Folder { files, look } => {
                self.cast.folder(files, look);
                self.recast(r);
            }
            Event::Checked { id, result } => {
                self.models = true;
                self.cast.checked(&id, result);
                self.recast(r);
            }
            Event::Saved(ok) => self.cast.saved(ok),
        }
        self.settle();
    }

    fn still(
        &mut self,
        r: &mut dyn Renderer,
        id: StillId,
        bytes: usize,
        result: Result<(), Refused>,
    ) {
        if self.busy == Some(id) {
            self.busy = None;
        }
        let Some(i) = self.stills.iter().position(|s| s.id == id) else {
            // nobody waits for it any more
            self.dropped.push(id);
            self.pump();
            return;
        };
        let key = self.stills[i].key.clone();
        self.stills[i].made = if result.is_ok() {
            Made::Ready
        } else {
            Made::Failed
        };
        self.stills[i].bytes = if result.is_ok() { bytes } else { 0 };
        let keys: Vec<Key> = self
            .places
            .iter()
            .filter(|(_, p)| p.still == Some(id) || p.own == Some(id))
            .map(|(k, _)| k.clone())
            .collect();
        if result.is_err() && key.is_none() {
            // the read-back failed: the CPU draws it
            self.drop_still(id);
            self.all_wish();
        }
        for k in &keys {
            let Some(p) = self
                .places
                .get_mut(k)
                .filter(|p| p.state == State::Still && result.is_ok())
            else {
                continue;
            };
            let old = p.old.take();
            if p.drawn {
                p.drawn = false;
                r.free(p.id);
            }
            self.drop_unused(&[old]);
        }
        if let (Err(e), Some(StillKey { spec, .. })) = (result, key) {
            self.cast.failed(&spec, e);
            self.recast(r);
        }
        self.tidy();
        self.pump();
        if !keys.is_empty() {
            self.raise();
        }
    }

    /// The cast has changed: every place looks up its figure again. The app calls it after
    /// everything it did to `cast`.
    pub fn recast(&mut self, r: &mut dyn Renderer) {
        let keys: Vec<Key> = self.places.keys().cloned().collect();
        let mut any = false;
        for k in keys {
            let Some(p) = self.places.get(&k) else {
                continue;
            };
            if self.cast.spec(&p.figure).as_ref() != Some(&p.spec) {
                let (f, v, h) = (p.figure.clone(), p.view, p.h);
                self.change(r, &k, f, v, h);
                any = true;
            }
        }
        self.pump();
        let me = self.cast.spec("me");
        if me != self.me {
            self.me = me;
            self.revision = self.revision.wrapping_add(1) & i32::MAX;
        }
        if self.cast.chosen() {
            self.say(Say::Chosen, self.now);
        }
        if any {
            self.raise();
        }
        self.settle();
    }

    /// the theme's `[avatar]`; every picture is made anew when it changes
    pub fn set_stage(&mut self, r: &mut dyn Renderer, s: Stage, now: f64) {
        self.at(now);
        let s = s.sane();
        if s == self.stage {
            return;
        }
        self.stage = s;
        let keys: Vec<Key> = self.places.keys().cloned().collect();
        for k in keys {
            self.drop_place(r, &k);
        }
        for x in std::mem::take(&mut self.stills) {
            self.dropped.push(x.id);
        }
        self.busy = None;
        self.raise();
        self.settle();
    }

    /// The level of effects (Settings' "Avatar effects"): every picture is made anew when it
    /// changes, as with the stage. `Fx` says what each level is.
    pub fn set_effects(&mut self, r: &mut dyn Renderer, e: Effects, now: f64) {
        self.at(now);
        if e == self.effects {
            return;
        }
        self.effects = e;
        let keys: Vec<Key> = self.places.keys().cloned().collect();
        for k in keys {
            self.drop_place(r, &k);
        }
        for x in std::mem::take(&mut self.stills) {
            self.dropped.push(x.id);
        }
        self.busy = None;
        self.raise();
        self.settle();
    }

    /// Pictures a second of the live places that are not among the `FAST` largest (Settings'
    /// "Avatar animation"): 15 or 30; another number is the nearer of the two. Nothing is made
    /// anew: the next tick has the new pace. Walking places never go below 30, running ones 60.
    pub fn set_rate(&mut self, rate: u32, now: f64) {
        self.at(now);
        self.slow = if rate >= (SLOW + SLOW_SMOOTH).div_ceil(2) {
            SLOW_SMOOTH
        } else {
            SLOW
        };
        self.raise();
    }

    // ---- what a theme may do with a figure: change pictures, nothing else

    /// `Avatar.react`. The clip's name, with ":left" or ":right" for one that goes over the ground,
    /// or "face:<name>"; "lift" holds it in the air, "land" lets it go.
    pub fn react(&mut self, asker: Asker, place: &str, what: &str, now: f64) -> bool {
        self.at(now);
        let now = self.now;
        let key = Key(asker, short(place, NAME));
        if what.len() > NAME {
            return false;
        }
        let Some(p) = self.places.get_mut(&key) else {
            // said before the first picture was asked for: it waits for a moment
            if matches!(asker, Asker::Window(_)) && !what.starts_with("face:") {
                self.early.retain(|e| now - e.2 <= EARLY && e.0 != key);
                if self.early.len() < PLACES {
                    self.early.push((key, what.to_string(), now));
                }
            }
            return false;
        };
        if let Some(f) = what.strip_prefix("face:") {
            let Some((_, names)) = FACES.iter().find(|(n, _)| *n == f) else {
                return false;
            };
            p.face = Some((names, now + FACE));
            return p.state == State::Live;
        }
        if p.state == State::Waiting {
            p.pending = Some(what.to_string());
            return false;
        }
        let Some(plan) = p.plan.as_mut().filter(|_| p.state == State::Live) else {
            return false;
        };
        // lifted by a light: a figure whose file has no clip for it moves by itself
        if (what == LIFT || what == LAND) && !plan.has(what) {
            match (&mut p.aloft, what == LIFT) {
                (Some(a), true) => a.again(now),
                (Some(a), false) => a.land(now),
                (none, true) => *none = Some(Aloft::new(now, p.seed)),
                (None, false) => return false,
            }
            return true;
        }
        if plan.means(what).is_some()
            && let Some(a) = p.aloft.as_mut()
        {
            a.stop(now);
        }
        if plan.lasts(what) {
            // a walk lasts as long as the theme asks for it, and nobody is kept from leaving
            return plan.again(what, now) || plan.play(what, now);
        }
        if p.cool.get(what).is_some_and(|t| now - t < COOL) || plan.means(what).is_none() {
            return false;
        }
        p.cool.insert(what.to_string(), now);
        plan.play(what, now)
    }

    /// `Avatar.turn`: degrees more, to the figure's left.
    pub fn turn(&mut self, asker: Asker, place: &str, degrees: f32, now: f64) {
        self.at(now);
        let key = Key(asker, short(place, NAME));
        if !self.gates.open() || !degrees.is_finite() {
            return;
        }
        let Some(p) = self.places.get_mut(&key) else {
            return;
        };
        p.turn.1 += degrees.clamp(-360.0, 360.0);
        // full turns are taken off both ends at once, so that it never runs away and never spins
        // back
        let full = (p.turn.0 / 360.0).trunc() * 360.0;
        p.turn = (p.turn.0 - full, (p.turn.1 - full).clamp(-720.0, 720.0));
        if p.state == State::Still {
            p.turn = (p.turn.1, p.turn.1);
            let own = p.own.take();
            p.old = own.or(p.old);
            self.wish(&key);
            self.settle();
        }
    }

    /// `Avatar.look`: -1 to 1 to its left and upwards; 0, 0 lets it look around by itself again.
    pub fn look(&mut self, asker: Asker, place: &str, x: f32, y: f32, now: f64) {
        self.at(now);
        let Some(p) = self.places.get_mut(&Key(asker, short(place, NAME))) else {
            return;
        };
        let k = |v: f32, most: f32| {
            if v.is_finite() {
                v.clamp(-1.0, 1.0) * most
            } else {
                0.0
            }
        };
        p.look.1 = (k(x, 40.0), k(y, 22.0));
    }

    /// `Avatar.notice`: something happened that a figure may react to. What it does is the host's
    /// choice (a glance, a nod, a cheer, a shrug, a wobble, the mouth); the words are `NOTICES`.
    /// What the user caused has a short rest of its own (`alive::NOTICE_COOL`) and goes before the
    /// idle moves, and it wakes a figure that dozes: it is startled, and does nothing else. True:
    /// the figure reacted. One that is not there yet waits for a moment, like `react`.
    pub fn notice(&mut self, asker: Asker, place: &str, what: &str, now: f64) -> bool {
        self.at(now);
        let now = self.now;
        if !NOTICES.contains(&what) {
            return false;
        }
        let key = Key(asker, short(place, NAME));
        let Some(p) = self.places.get(&key) else {
            if matches!(asker, Asker::Window(_)) {
                self.early.retain(|e| now - e.2 <= EARLY && e.0 != key);
                if self.early.len() < PLACES {
                    self.early.push((key, format!("{NOTICE}{what}"), now));
                }
            }
            return false;
        };
        let woken = p.plan.as_ref().is_some_and(|x| x.dozing());
        if what != "talk" {
            self.rouse(now);
        }
        let Some(p) = self.places.get_mut(&key) else {
            return false;
        };
        if woken {
            return p.state == State::Live;
        }
        if now - p.alive.notice_at < alive::NOTICE_COOL {
            return false;
        }
        match p.state {
            State::Live if p.plan.is_some() => {
                p.alive.notice_at = now;
                happened(p, what, now)
            }
            State::Waiting => {
                p.alive.notice_at = now;
                p.pending = Some(format!("{NOTICE}{what}"));
                false
            }
            _ => false,
        }
    }

    /// `Avatar.gaze`: where the user's selection is, from the figure's soles, in figure heights (x
    /// to the right of the picture, y upwards). The head turns a little towards it and the eyes
    /// more; every few seconds it looks away and back, and after `gaze::STARE` seconds at one
    /// target it stops staring until the target changes. `on` false gives the eyes back. The last
    /// target is kept, so a place that is built later (or again) starts by looking at it.
    pub fn gaze(&mut self, asker: Asker, place: &str, x: f32, y: f32, on: bool, now: f64) {
        self.at(now);
        let now = self.now;
        let key = Key(asker, short(place, NAME));
        // kept for a place that is not there yet, or that is built again
        self.gazes.retain(|g| g.0 != key);
        if on && x.is_finite() && y.is_finite() && self.gazes.len() < PLACES {
            self.gazes.push((key.clone(), (x, y)));
        }
        if let Some(p) = self.places.get_mut(&key) {
            p.alive.gaze.set(x, y, on, now);
        }
    }

    /// `Avatar.talk`: the mouth of a live place goes through the five mouths of speech for
    /// `seconds` (at most a minute), with pauses between words, then rests.
    pub fn talk(&mut self, asker: Asker, place: &str, seconds: f64, now: f64) -> bool {
        self.at(now);
        let now = self.now;
        if !(seconds.is_finite() && seconds > 0.0) {
            return false;
        }
        match self.places.get_mut(&Key(asker, short(place, NAME))) {
            Some(p) if p.state == State::Live => {
                p.alive.speak(now, seconds);
                true
            }
            _ => false,
        }
    }

    /// The user pressed something (the app calls it for every press, through the bridge). A figure
    /// that dozes is startled.
    pub fn press(&mut self, now: f64) {
        self.at(now);
        let now = self.now;
        self.rouse(now);
        self.cast.press(now);
    }

    /// The user is there: the quiet starts anew, and what dozes wakes with a start.
    fn rouse(&mut self, now: f64) {
        self.quiet_since = Some(now);
        for p in self.places.values_mut() {
            if p.plan.as_ref().is_some_and(|x| x.dozing()) {
                startle(p, now);
            }
        }
    }

    /// The app's own words to the user's figure, wherever a window shows it: a new figure cheers, a
    /// game starts, back from a long game.
    pub fn say(&mut self, what: Say, now: f64) {
        self.at(now);
        let now = self.now;
        let clip = match what {
            Say::Chosen => "cheer",
            Say::GameStarts => "thumb",
            Say::BackFromLongGame => "stretch",
        };
        for (_, p) in self
            .places
            .iter_mut()
            .filter(|(k, p)| matches!(k.0, Asker::Window(_)) && p.figure == "me")
        {
            match (p.state, p.plan.as_mut()) {
                (State::Live, Some(plan)) => {
                    plan.play(clip, now);
                }
                (State::Waiting, _) => p.pending = Some(clip.to_string()),
                _ => {}
            }
        }
    }

    /// the app lets go of a still it asked for itself
    pub fn release(&mut self, r: &mut dyn Renderer, place: &str) {
        self.drop_place(r, &Key(Asker::App, short(place, NAME)));
        self.settle();
    }

    /// everything an instance asked for goes with it (a theme is unloaded, the preview is closed)
    pub fn leave(&mut self, r: &mut dyn Renderer, asker: Asker, now: f64) {
        self.at(now);
        let keys: Vec<Key> = self
            .places
            .keys()
            .filter(|k| k.0 == asker)
            .cloned()
            .collect();
        for k in keys {
            self.drop_place(r, &k);
        }
        self.early.retain(|e| e.0.0 != asker);
        self.gazes.retain(|g| g.0.0 != asker);
        self.drawn.retain(|a| *a != asker);
        self.shown_again(asker);
        self.settle();
    }

    /// the still of the app's own place, once it is there
    pub fn portrait(&self) -> Option<StillId> {
        let p = self
            .places
            .get(&Key(Asker::App, crate::bridge::PORTRAIT.to_string()))?;
        p.still.filter(|id| {
            self.stills
                .iter()
                .any(|s| s.id == *id && s.made == Made::Ready)
        })
    }

    /// what the host has at the moment: for the tests and for the app's own notes
    pub fn report(&self) -> Report {
        let of = |s: State| self.places.values().filter(|p| p.state == s).count();
        Report {
            places: self.places.len(),
            live: of(State::Live),
            waiting: of(State::Waiting),
            stills: self.stills.len(),
            still_bytes: self.stills.iter().map(|s| s.bytes).sum(),
            holding: self.holding || self.models,
            closing: self.closing.is_some(),
            gestures: self.early.len() + self.places.values().map(|p| p.cool.len()).sum::<usize>(),
        }
    }
}

/// A figure that dozes wakes with a start: a quick glance to the front and the wow face, then it is
/// calm again.
fn startle(p: &mut Place, now: f64) {
    if let Some(x) = p.plan.as_mut() {
        x.wake();
        // the clip of a start where the figure has one; else it just stands up from its doze
        if !x.play("startle", now) {
            x.stop_doze(now);
        }
    }
    p.face = Some((names("wow"), now + alive::STARTLE));
    p.alive.glance(now, 0.5, (0.0, 0.0));
}

/// What a figure does when something has happened (`Host::notice`). The same place at the same
/// time does the same. True: it did something.
fn happened(p: &mut Place, what: &str, now: f64) -> bool {
    let mut d = plan::Dice::new(p.seed ^ plan::hash(what) ^ plan::mix(p.alive.count));
    p.alive.count += 1;
    let roll = d.part();
    let Some(plan) = p.plan.as_mut() else {
        return false;
    };
    match what {
        "arrive" => {
            p.alive.glance(now, 0.6, (0.0, 0.0));
            // a wave once in a while per place: it comes into view over and over
            let rested = now - p.alive.waved >= alive::WAVE_EVERY;
            if rested && roll < 0.35 && plan.play("wave", now) {
                p.alive.waved = now;
            } else {
                p.face = Some((names("smile"), now + 1.0));
            }
        }
        "focus" => {
            let to = if p.alive.gaze.on {
                p.alive.gaze.eyes()
            } else {
                (((d.part() * 2.0 - 1.0) * 0.5) as f32, 0.0)
            };
            p.alive.glance(now, 0.5, to);
            if roll < 0.3 {
                p.alive.bob(now, 4.0);
            }
        }
        "select" => {
            p.alive.bob(now, 6.0);
            if roll < 0.1 {
                let clip = if d.part() < 0.5 { "thumb" } else { "cheer" };
                plan.play(clip, now);
            } else if roll < 0.2 {
                // a nod of the whole body now and then
                plan.play("nod", now);
            }
        }
        "back" => {
            let side = if d.part() < 0.5 { -0.6 } else { 0.6 };
            p.alive.glance(now, 0.5, (side, 0.0));
        }
        "edge" => {
            // held in the air: it swings on its hook, to one side or the other; a standing one has
            // a clip for it
            if let Some(a) = p.aloft.as_mut() {
                a.knock(now, if d.part() < 0.5 { -1.0 } else { 1.0 });
            } else {
                // dizzy first; the old moves are for a figure that has no such clip
                ["dizzy", "wobble", "bounce", "hop"]
                    .iter()
                    .any(|c| plan.play(c, now));
            }
            p.alive.bob(now, 5.0);
            p.alive.glance(now, 0.4, (0.0, 0.3));
            p.face = Some((names("wow"), now + 1.0));
        }
        "saved" => {
            // clap or cheer, one of them if the file has it
            let first = if d.part() < 0.5 { "clap" } else { "cheer" };
            let _ = plan.play(first, now) || plan.play("cheer", now) || plan.play("clap", now);
            p.face = Some((names("laugh"), now + 1.5));
        }
        "discarded" => {
            let _ = plan.play("shake", now) || plan.play("shrug", now);
            p.face = Some((names("flat"), now + 1.5));
        }
        "talk" => p.alive.speak(now, alive::TALK),
        _ => return false,
    }
    true
}

fn asker_number(a: Asker) -> u64 {
    match a {
        Asker::Window(n) => n as u64,
        Asker::Overlay => 1000,
        Asker::Preview => 1001,
        Asker::App => 1002,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Say {
    Chosen,
    GameStarts,
    BackFromLongGame,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    pub places: usize,
    pub live: usize,
    pub waiting: usize,
    pub stills: usize,
    pub still_bytes: usize,
    /// the renderer or the worker may hold something
    pub holding: bool,
    pub closing: bool,
    /// names of gestures that are remembered: their cooldowns, and those that came early
    pub gestures: usize,
}
