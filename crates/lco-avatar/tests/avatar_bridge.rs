//! The bridge as the app uses it: a real worker and a real folder, a card and a canvas that are
//! made up, and a clock of the test's own.
mod common;
use common::glb;
use common::stage::Fake;
use lco_avatar::bridge::{Bridge, Canvas, Card, PORTRAIT, REFUSED, Todo};
use lco_avatar::cast::Chose;
use lco_avatar::folder::Folder;
use lco_avatar::gpu::Fault;
use lco_avatar::host::*;
use lco_avatar::look::{Effects, Stage, View};
use lco_avatar::plan::ClipInfo;
use lco_avatar::refused::Refused;
use lco_avatar::still::{Spec, Still};
use lco_avatar::worker::{Made, Task};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const MAIN: Asker = Asker::Window(0);

/// what the test sees of the card while the bridge owns it
#[derive(Default)]
struct Seen {
    flushed: Cell<usize>,
    polled: Cell<usize>,
    stage: Cell<Option<Stage>>,
    /// every level of effects the cards were told, in order
    effects: RefCell<Vec<Effects>>,
    cleared: Cell<usize>,
    drawn: Cell<usize>,
    /// read-backs that are under way, and those that are there now
    under_way: RefCell<Vec<StillId>>,
    arrive: Cell<bool>,
    lose: Cell<bool>,
    /// goes up with every texture
    textures: Cell<u64>,
    answered: RefCell<Vec<u64>>,
    fault: RefCell<Option<Fault>>,
}

struct Table {
    fake: Fake,
    seen: Rc<Seen>,
    pictures: HashMap<PlaceId, (u64, u64)>,
    sizes: HashMap<PlaceId, (u32, u32)>,
}

impl Table {
    fn new(seen: &Rc<Seen>) -> Table {
        Table {
            fake: Fake::default(),
            seen: seen.clone(),
            pictures: HashMap::new(),
            sizes: HashMap::new(),
        }
    }
}

impl Renderer for Table {
    fn prepare(&mut self, p: PlaceId, spec: &Spec, view: View, w: u32, h: u32) -> Ready {
        let r = self.fake.prepare(p, spec, view, w, h);
        if r == Ready::Yes && self.sizes.insert(p, (w, h)) != Some((w, h)) {
            self.seen.textures.set(self.seen.textures.get() + 1);
            self.pictures.remove(&p);
        }
        r
    }
    fn clips(&self, p: PlaceId) -> (Vec<ClipInfo>, Option<usize>) {
        self.fake.clips(p)
    }
    fn draw(&mut self, p: PlaceId, play: &Play) -> bool {
        let ok = self.fake.draw(p, play);
        if ok {
            self.seen.drawn.set(self.seen.drawn.get() + 1);
            let n = self.seen.textures.get();
            self.pictures.entry(p).or_insert((n, n));
        }
        ok
    }
    fn read_back(&mut self, p: PlaceId, as_still: StillId) -> bool {
        let ok = self.fake.read_back(p, as_still);
        if ok {
            self.seen.under_way.borrow_mut().push(as_still);
        }
        ok
    }
    fn free(&mut self, p: PlaceId) {
        self.pictures.remove(&p);
        self.sizes.remove(&p);
        self.fake.free(p);
    }
    fn clear(&mut self) {
        self.seen.cleared.set(self.seen.cleared.get() + 1);
        self.pictures.clear();
        self.sizes.clear();
        self.seen.under_way.borrow_mut().clear();
        self.fake.clear();
    }
}

impl Card for Table {
    type Picture = u64;
    fn picture(&self, p: PlaceId) -> Option<(u64, &u64)> {
        self.pictures.get(&p).map(|(n, x)| (*n, x))
    }
    fn flush(&mut self) {
        self.seen.flushed.set(self.seen.flushed.get() + 1);
    }
    fn answer(
        &mut self,
        key: u64,
        result: Result<Made, Refused>,
    ) -> Option<(StillId, Result<Still, Refused>)> {
        self.seen.answered.borrow_mut().push(key);
        // what a picture that was read back comes to
        let s = result.ok()?.downcast::<(StillId, Still)>().ok()?;
        Some((s.0, Ok(s.1)))
    }
    fn poll(&mut self) -> (bool, Vec<StillId>) {
        self.seen.polled.set(self.seen.polled.get() + 1);
        let mut list = self.seen.under_way.borrow_mut();
        if self.seen.lose.get() {
            return (false, std::mem::take(&mut *list));
        }
        (!list.is_empty(), vec![])
    }
    fn set_stage(&mut self, s: Stage) {
        self.seen.stage.set(Some(s));
    }
    fn set_effects(&mut self, e: Effects) {
        self.seen.effects.borrow_mut().push(e);
    }
    fn fault(&mut self) -> Option<Fault> {
        self.seen.fault.take()
    }
}

/// an image says what it is, and counts how many of it are alive
#[derive(Clone)]
struct Picture(Rc<String>);

#[derive(Clone, Default)]
struct Easel {
    alive: Rc<RefCell<Vec<std::rc::Weak<String>>>>,
    made: Rc<Cell<(usize, usize, usize)>>,
}

impl Easel {
    fn make(&self, s: String) -> Picture {
        let r = Rc::new(s);
        self.alive.borrow_mut().push(Rc::downgrade(&r));
        Picture(r)
    }
    fn alive(&self) -> Vec<String> {
        self.alive
            .borrow()
            .iter()
            .filter_map(|w| w.upgrade().map(|s| s.to_string()))
            .collect()
    }
}

impl Canvas<u64> for Easel {
    type Image = Picture;
    fn none(&self) -> Picture {
        let m = self.made.get();
        self.made.set((m.0 + 1, m.1, m.2));
        self.make("none".into())
    }
    fn still(&self, s: &Still) -> Picture {
        let m = self.made.get();
        self.made.set((m.0, m.1 + 1, m.2));
        self.make(format!("still {}x{}", s.w, s.h))
    }
    fn live(&self, p: &u64) -> Picture {
        let m = self.made.get();
        self.made.set((m.0, m.1, m.2 + 1));
        self.make(format!("live {p}"))
    }
}

struct App {
    b: Bridge<Table, Easel>,
    easel: Easel,
    seen: Rc<Seen>,
    woken: Arc<AtomicBool>,
    now: f64,
    /// what Slint would hold
    tick: i32,
    timer: Pace,
    due: f64,
    all: Vec<Todo>,
    /// something else in the window moves: it draws every frame. Otherwise it draws when a property
    /// it shows has changed.
    busy: bool,
    /// nobody is told that the worker has an answer
    deaf: bool,
    shown: (i32, Vec<(String, String, f32)>, Vec<String>),
}

impl App {
    fn new(dir: &Path) -> App {
        let woken = Arc::new(AtomicBool::new(false));
        let w = woken.clone();
        let easel = Easel::default();
        let b = Bridge::new(
            Folder::new(dir),
            easel.clone(),
            Arc::new(move || w.store(true, Ordering::SeqCst)),
        );
        let mut a = App {
            b,
            easel,
            seen: Rc::default(),
            woken,
            now: 10.0,
            tick: 0,
            timer: Pace::Off,
            due: f64::INFINITY,
            all: vec![],
            busy: true,
            deaf: false,
            shown: (-1, vec![], vec![]),
        };
        a.settle();
        a
    }

    fn card(&mut self) {
        let t = Table::new(&self.seen);
        self.b.set_card(Some(t), self.now);
        self.settle();
    }

    fn settle(&mut self) -> Todo {
        let t = self.b.todo();
        if let Some(k) = t.tick {
            assert_ne!(k, self.tick, "a tick that is told is another one");
            self.tick = k;
        }
        if let Some(p) = t.timer {
            self.timer = p;
            self.due = match p {
                Pace::Off => f64::INFINITY,
                Pace::Every(s) | Pace::Once(s) => self.now + s,
            };
        }
        self.all.push(t.clone());
        t
    }

    /// the worker's answers so far
    fn answers(&mut self) {
        if self.woken.swap(false, Ordering::SeqCst) && !self.deaf {
            self.b.wake(self.now);
            self.settle();
        }
    }

    /// waits (by the wall's clock) until the worker is at a job
    fn runs(&self) {
        let t = Instant::now();
        while self.b.worker().running().is_none() {
            assert!(t.elapsed() < Duration::from_secs(30), "no job");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// waits (by the wall's clock) until the worker has nothing to do
    fn quiet(&mut self) {
        let t = Instant::now();
        loop {
            self.answers();
            if !self.b.worker().busy() && !self.woken.load(Ordering::SeqCst) {
                break;
            }
            assert!(t.elapsed() < Duration::from_secs(30), "the worker is busy");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn ask(&mut self, place: &str, figure: &str, view: &str, h: f32) -> String {
        self.b
            .frame_of(MAIN, place, figure, view, h, self.now)
            .0
            .to_string()
    }

    /// a frame of the window that shows one place
    fn frame(&mut self, show: &[(&str, &str, f32)]) -> Vec<String> {
        self.b.before(MAIN, self.now);
        self.settle();
        let out = show
            .iter()
            .map(|(p, f, h)| self.ask(p, f, "body", *h))
            .collect();
        self.b.after(MAIN, self.now);
        self.settle();
        out
    }

    /// time passes, at 60 frames a second
    fn run(&mut self, seconds: f64, show: &[(&str, &str, f32)]) -> Vec<String> {
        let end = self.now + seconds;
        let mut last = vec![];
        while self.now < end - 1e-9 {
            self.now += 1.0 / 60.0;
            if self.now >= self.due - 1e-9 {
                match self.timer {
                    Pace::Every(s) => self.due += s,
                    _ => {
                        self.due = f64::INFINITY;
                        self.timer = Pace::Off;
                    }
                }
                self.b.timer(self.now);
                self.settle();
            }
            // pictures that were read back arrive as work of the card's half
            if self.seen.arrive.get() {
                for id in std::mem::take(&mut *self.seen.under_way.borrow_mut()) {
                    let s = Still {
                        w: 8,
                        h: 8,
                        px: vec![0; 256],
                    };
                    self.b.worker().push(Task::Work(
                        1000 + id.0 as u64,
                        false,
                        Box::new(move |_| Ok(Box::new((id, s)) as Made)),
                    ));
                }
            }
            self.answers();
            let what = (
                self.tick,
                show.iter()
                    .map(|s| (s.0.to_string(), s.1.to_string(), s.2))
                    .collect::<Vec<_>>(),
            );
            if self.busy || (what.0, &what.1) != (self.shown.0, &self.shown.1) {
                last = self.frame(show);
                self.shown = (what.0, what.1, last.clone());
            } else {
                last = self.shown.2.clone();
            }
        }
        last
    }

    /// lets what is under way come to its end: the worker by the wall's clock, the rest by the
    /// test's
    fn calm(&mut self, show: &[(&str, &str, f32)]) -> Vec<String> {
        for _ in 0..3 {
            self.run(1.2, show);
            self.quiet();
        }
        self.run(1.2, show)
    }
    /// until the shelf of stills is empty too: what comes then is the last that is woken for
    fn empties(&mut self, show: &[(&str, &str, f32)]) {
        assert!(
            matches!(self.timer, Pace::Once(s) if s > 1.0),
            "{:?}",
            self.timer
        );
        self.run(SHELF + 1.0, show);
        // the worker goes by the wall's clock: while it is at what was let go it is watched
        self.quiet();
        self.run(1.2, show);
        assert_eq!(self.timer, Pace::Off);
    }
}

fn empty() -> tempfile::TempDir {
    tempfile::tempdir().expect("a folder")
}

#[test]
fn avatar_bridge_begins_with_the_outline() {
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    assert_eq!(
        a.ask("stage", "me", "body", 400.0),
        "none",
        "nothing is there yet, and nobody waits for it"
    );
    assert_eq!(a.b.todo().said, None);
    a.quiet();
    assert_eq!(
        a.ask("stage", "me", "body", 400.0),
        "still 176x400",
        "a picture of the worker's"
    );
    let said: Vec<_> = a.all.iter().filter_map(|t| t.said.clone()).collect();
    let last = said.last().expect("the plain properties were said");
    assert!(last.available && !last.live && last.source == "none" && last.name.is_empty());
    let lists: Vec<_> = a.all.iter().filter_map(|t| t.lists.clone()).collect();
    assert_eq!(lists.len(), 1, "said once");
    assert_eq!((lists[0].0.len(), lists[0].1.len()), (10, 1));
    assert!(
        std::fs::read_dir(d.path())
            .expect("the folder")
            .next()
            .is_none(),
        "nothing was written"
    );
}

/// `frame-of` is called while Slint works out a binding: nothing that a binding reads may change
/// because of it.
#[test]
fn avatar_bridge_asking_changes_no_property() {
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    a.card();
    for k in 0..200 {
        a.now += 0.01;
        if a.now >= a.due {
            a.b.timer(a.now);
            a.settle();
        }
        a.answers();
        a.b.before(MAIN, a.now);
        a.settle();
        for p in 0..8 {
            a.ask(
                &format!("p{}", (p + k / 20) % 12),
                if k % 40 < 20 { "preset:1" } else { "me" },
                "body",
                64.0 + (k % 7) as f32 * 16.0,
            );
            let t = a.settle();
            assert_eq!(
                (t.tick, t.said, t.lists, t.portrait),
                (None, None, None, false),
                "frame {k}"
            );
        }
        a.b.after(MAIN, a.now);
        a.settle();
    }
}

#[test]
fn avatar_bridge_tick_and_timer() {
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    a.run(0.5, &[]);
    assert_eq!(a.timer, Pace::Off, "nobody asks: there is no timer");
    a.card();
    a.run(0.5, &[]);
    assert_eq!(a.timer, Pace::Off, "a card alone needs none either");
    a.run(0.2, &[("stage", "me", 400.0)]);
    a.quiet();
    let shown = a.run(0.5, &[("stage", "me", 400.0)]);
    // the outline does not move
    assert_eq!(shown, ["still 176x400"]);
    let shown = a.run(1.0, &[("stage", "preset:1", 400.0)]);
    a.quiet();
    assert!(shown[0].starts_with("live"), "{shown:?}");
    assert!(
        matches!(a.timer, Pace::Every(s) if (s - 1.0 / 60.0).abs() < 1e-9),
        "{:?}",
        a.timer
    );
    let (t0, d0, f0) = (a.tick, a.seen.drawn.get(), a.seen.flushed.get());
    a.run(1.0, &[("stage", "preset:1", 400.0)]);
    let (t, p, f) = (
        a.tick - t0,
        a.seen.drawn.get() - d0,
        a.seen.flushed.get() - f0,
    );
    assert!(
        (58..=61).contains(&t) && (57..=61).contains(&p) && (58..=61).contains(&f),
        "sixty ticks, pictures and submits a second: {t} {p} {f}"
    );
    // the element goes away
    a.calm(&[]);
    let n = a.all.len();
    a.empties(&[]);
    assert!(a.all[n..].iter().any(|t| t.freed), "once more");
    assert!(a.easel.alive().is_empty(), "{:?}", a.easel.alive());
    assert!(a.seen.cleared.get() > 0);
    assert!(
        a.all.iter().any(|t| t.freed),
        "the app is told that memory was given back"
    );
}

#[test]
fn avatar_bridge_makes_an_image_once_for_a_texture() {
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    a.card();
    let one = [("stage", "preset:1", 400.0)];
    a.run(1.0, &one);
    a.quiet();
    a.run(2.0, &one);
    assert_eq!(
        a.easel.made.get().2,
        1,
        "one image for sixty pictures a second"
    );
    // it grows: another texture, another image, and the first one is let go
    a.run(1.0, &[("stage", "preset:1", 600.0)]);
    assert_eq!(a.easel.made.get().2, 2);
    assert_eq!(
        a.easel
            .alive()
            .iter()
            .filter(|s| s.starts_with("live"))
            .count(),
        1
    );
}

#[test]
fn avatar_bridge_comes_to_rest_and_keeps_its_last_picture() {
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    a.card();
    a.seen.arrive.set(true);
    let one = [("stage", "preset:1", 400.0)];
    a.run(1.0, &one);
    a.quiet();
    assert!(a.run(0.5, &one)[0].starts_with("live"));
    a.b.gate(Gate::Awake, false, a.now);
    a.settle();
    a.run(1.2, &one);
    a.quiet();
    let shown = a.run(0.2, &one);
    assert_eq!(
        shown,
        ["still 8x8"],
        "the picture that came back from the card"
    );
    a.calm(&one);
    assert_eq!(a.timer, Pace::Off, "and then nothing runs any more");
    assert_eq!(
        a.easel
            .alive()
            .iter()
            .filter(|s| s.starts_with("live"))
            .count(),
        0,
        "no image of a texture is held"
    );
    // a window that draws anyway is told once a second to ask again, so that places that have gone
    // are found
    let ticks = a.tick;
    a.run(5.0, &one);
    assert!((3..=6).contains(&(a.tick - ticks)), "{}", a.tick - ticks);
    // one that does not draw is left alone
    a.busy = false;
    a.run(2.0, &one);
    let (ticks, drawn) = (a.tick, a.seen.flushed.get());
    a.run(60.0, &one);
    assert_eq!((a.tick, a.seen.flushed.get()), (ticks, drawn));
    a.b.gate(Gate::Awake, true, a.now);
    a.settle();
    a.run(0.5, &one);
    assert!(a.run(0.5, &one)[0].starts_with("live"), "he is back");
}

#[test]
fn avatar_bridge_a_read_back_that_is_lost() {
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    a.card();
    let one = [("stage", "preset:1", 400.0)];
    a.run(1.0, &one);
    a.quiet();
    a.run(0.5, &one);
    a.b.gate(Gate::Awake, false, a.now);
    a.settle();
    // while it is under way the bridge looks often, and no longer than that
    a.run(1.05, &one);
    assert!(!a.seen.under_way.borrow().is_empty());
    assert!(
        matches!(a.timer, Pace::Once(s) if s < 0.02) || matches!(a.timer, Pace::Every(_)),
        "{:?}",
        a.timer
    );
    a.seen.lose.set(true);
    a.run(0.1, &one);
    a.quiet();
    assert_eq!(
        a.run(0.1, &one),
        ["still 176x400"],
        "the worker's still is there instead, at once"
    );
    a.calm(&one);
    assert_eq!(a.timer, Pace::Off);
}

/// what the app's log has been told since the last question
fn wrong(a: &mut App) -> Vec<String> {
    a.all.drain(..).filter_map(|t| t.wrong).collect()
}

#[test]
fn avatar_bridge_a_place_that_cannot_be_made() {
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    a.card();
    let show = [("stage", "preset:1", 400.0)];
    assert_eq!(a.calm(&show), ["live 1"]);
    assert_eq!(wrong(&mut a), Vec::<String>::new());
    a.seen.fault.replace(Some(Fault::Place("too large".into())));
    assert_eq!(a.run(0.5, &show), ["live 1"], "the others go on");
    assert_eq!(wrong(&mut a), ["too large"], "told once");
    assert!(a.b.card().is_some());
}

#[test]
fn avatar_bridge_a_card_that_refuses_a_frame() {
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    let show = [("stage", "preset:1", 400.0)];
    // who notices it: a frame, the timer (a picture that is read back), the worker's answer
    for k in 0..REFUSED {
        assert!(a.b.wants_card());
        a.card();
        assert!(a.b.card().is_some() && !a.b.wants_card());
        assert!(a.calm(&show)[0].starts_with("live"));
        wrong(&mut a);
        let cleared = a.seen.cleared.get();
        a.seen
            .fault
            .replace(Some(Fault::Card(format!("mistake {k}"))));
        match k {
            0 => a.b.before(MAIN, a.now),
            1 => a.b.timer(a.now),
            _ => a.b.wake(a.now),
        }
        let t = a.settle();
        assert!(a.b.card().is_none());
        assert_eq!(a.seen.cleared.get(), cleared + 1, "what it had is let go");
        assert!(t.said.is_some_and(|s| s.available && !s.live));
        assert_eq!(wrong(&mut a), [format!("mistake {k}")]);
        // not the same one again, whoever offers it
        assert!(!a.b.wants_card());
        a.card();
        assert!(a.b.card().is_none());
        assert_eq!(a.calm(&show), ["still 176x400"], "a still in its place");
        // Slint makes another device
        a.b.set_card(None, a.now);
        a.settle();
    }
    assert!(!a.b.wants_card(), "three are enough");
    a.card();
    assert!(a.b.card().is_none());
    assert_eq!(a.calm(&show), ["still 176x400"]);
    assert_eq!(wrong(&mut a), Vec::<String>::new());
}

#[test]
fn avatar_bridge_without_a_card() {
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    let one = [("stage", "preset:1", 400.0)];
    a.run(0.2, &one);
    a.quiet();
    assert_eq!(a.calm(&one), ["still 176x400"]);
    assert_eq!(a.timer, Pace::Off);
    a.card();
    a.run(0.5, &one);
    assert!(a.run(0.5, &one)[0].starts_with("live"));
    // the window's surface is taken down
    a.b.set_card(None, a.now);
    a.settle();
    assert_eq!(
        a.seen.cleared.get(),
        1,
        "everything was given back while the card was still there"
    );
    assert_eq!(a.run(0.5, &one), ["still 176x400"]);
    a.calm(&one);
    assert_eq!(a.timer, Pace::Off);
    assert_eq!(
        a.easel
            .alive()
            .iter()
            .filter(|s| s.starts_with("live"))
            .count(),
        0
    );
    let said = a
        .all
        .iter()
        .filter_map(|t| t.said.clone())
        .next_back()
        .expect("said");
    assert!(
        said.available && !said.live,
        "figures can be shown, but nothing moves"
    );
    // a gate of the app cannot stand in for the card
    a.b.gate(Gate::Card, true, a.now);
    let t = a.settle();
    assert_eq!(t.said, None, "it is still not said that anything moves");
    assert_eq!(a.run(0.5, &one), ["still 176x400"]);
    // nor can it take it away
    a.card();
    a.run(0.5, &one);
    assert!(a.run(0.5, &one)[0].starts_with("live"));
    a.b.gate(Gate::Card, false, a.now);
    assert_eq!(a.settle().said, None);
    assert!(a.run(0.5, &one)[0].starts_with("live"));
}

#[test]
fn avatar_bridge_says_a_thing_once() {
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    a.card();
    for g in [Gate::Awake, Gate::Enabled, Gate::NoGame, Gate::Motion] {
        a.b.gate(g, true, a.now);
        let t = a.settle();
        assert_eq!((t.said, t.lists, t.portrait), (None, None, false), "{g:?}");
    }
    // what is another thing is said, once
    for open in [false, true] {
        a.b.gate(Gate::NoGame, open, a.now);
        assert!(
            a.settle()
                .said
                .is_some_and(|s| s.live == open && s.available)
        );
        a.b.gate(Gate::NoGame, open, a.now);
        assert_eq!(a.settle().said, None);
    }
    a.b.gate(Gate::Enabled, false, a.now);
    assert!(a.settle().said.is_some_and(|s| !s.live && !s.available));
    assert_eq!(a.settle().said, None);
    a.b.press(a.now);
    a.b.more(a.now);
    let t = a.settle();
    assert!(t.said.is_none() && t.lists.is_some());
    assert_eq!(a.settle().lists, None);
}

#[test]
fn avatar_bridge_a_timer_that_fires_early() {
    // a timer of Slint's may fire a little before its time: it has fired all the same
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    a.b.worker().push(Task::Work(
        77,
        false,
        Box::new(move |_| {
            let _ = rx.recv();
            Ok(Box::new(()) as Made)
        }),
    ));
    a.settle();
    for k in 0..5 {
        let Pace::Once(s) = a.timer else {
            panic!("{k}: {:?}", a.timer)
        };
        a.timer = Pace::Off;
        a.now += s - 0.002;
        a.b.timer(a.now);
        a.settle();
    }
    assert!(matches!(a.timer, Pace::Once(_)), "{:?}", a.timer);
    drop(tx);
    a.quiet();
}

#[test]
fn avatar_bridge_lets_the_image_of_a_place_go() {
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    a.card();
    let two = [("stage", "preset:1", 400.0), ("other", "preset:2", 400.0)];
    a.run(1.0, &two);
    a.quiet();
    a.run(1.0, &two);
    let live = |a: &App| {
        let all = a.easel.alive();
        all.iter().filter(|s| s.starts_with("live")).count()
    };
    assert_eq!(live(&a), 2);
    // one goes, the other one goes on
    a.run(5.0, &two[..1]);
    a.shown.2.clear();
    assert_eq!(live(&a), 1, "{:?}", a.easel.alive());
    assert_eq!(a.b.report().places, 1);
}

#[test]
fn avatar_bridge_does_not_make_what_nobody_wants_any_more() {
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    a.b.worker().push(Task::Work(
        77,
        false,
        Box::new(move |_| {
            let _ = rx.recv();
            Ok(Box::new(()) as Made)
        }),
    ));
    a.settle();
    let before = a.easel.made.get().1;
    // the worker is busy, and a still waits behind that
    let one = [("stage", "preset:1", 400.0)];
    a.run(0.2, &one);
    // another theme, whose pictures are other ones: the one that waits is taken back
    let s = Stage {
        fill: 0.5,
        ..Stage::default()
    };
    a.b.set_stage(s, a.now);
    a.settle();
    a.run(0.2, &one);
    drop(tx);
    a.quiet();
    assert_eq!(a.run(0.2, &one), ["still 176x400"]);
    a.quiet();
    assert_eq!(a.easel.made.get().1, before + 1, "one, and for somebody");
}

#[test]
fn avatar_bridge_never_keeps_the_window_waiting() {
    // Each of these calls hands work to the worker. The quickest of them says what they cost: the
    // machine may be busy with other things.
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    let mut quickest = Duration::from_secs(9);
    for k in 0..10 {
        a.now += 0.1;
        let t = Instant::now();
        a.b.frame_of(
            MAIN,
            "stage",
            &format!("preset:{}", k + 1),
            "body",
            300.0,
            a.now,
        );
        quickest = quickest.min(t.elapsed());
        a.settle();
        a.quiet();
    }
    assert_eq!(a.easel.made.get().1, 10);
    assert!(quickest < Duration::from_millis(8), "{quickest:?}");
}

#[test]
fn avatar_bridge_stills_that_go_are_let_go() {
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    // a hundred figures one after the other, more than the shelf takes
    let presets: Vec<String> = a
        .all
        .iter()
        .filter_map(|t| t.lists.clone())
        .next_back()
        .expect("lists")
        .0
        .into_iter()
        .map(|e| e.id)
        .collect();
    for k in 0..100 {
        a.run(
            0.05,
            &[("stage", &presets[k % 10], 64.0 + (k / 10) as f32 * 16.0)],
        );
        a.quiet();
    }
    let stills = a
        .easel
        .alive()
        .iter()
        .filter(|s| s.starts_with("still"))
        .count();
    assert!(
        (1..=STILLS).contains(&stills) && a.easel.made.get().1 == 100,
        "{stills} of {:?}",
        a.easel.made.get()
    );
    a.b.leave(MAIN, a.now);
    a.settle();
    a.calm(&[]);
    assert_eq!(a.b.report().places, 0);
    a.empties(&[]);
    assert!(a.easel.alive().is_empty(), "{:?}", a.easel.alive());
}

#[test]
fn avatar_bridge_the_users_file() {
    let d = empty();
    let (mut g, bones) = glb::person(1.0, true);
    glb::vrm(&mut g, &bones, serde_json::json!({}));
    std::fs::write(d.path().join("My figure.vrm"), g.bytes()).expect("a file");
    let mut a = App::new(d.path());
    a.quiet();
    let said = a
        .all
        .iter()
        .filter_map(|t| t.said.clone())
        .next_back()
        .expect("said");
    assert_eq!(
        (said.source, said.name.as_str(), said.credit.as_str()),
        ("file", "Test person", "Test person by Somebody")
    );
    let own = a
        .all
        .iter()
        .filter_map(|t| t.lists.clone())
        .next_back()
        .expect("lists")
        .1;
    assert_eq!(
        own.iter().map(|e| e.label.as_str()).collect::<Vec<_>>(),
        ["My figure"]
    );
    a.run(0.1, &[("stage", "me", 256.0)]);
    a.quiet();
    assert_eq!(a.run(0.1, &[("stage", "me", 256.0)]), ["still 113x256"]);
    // a broken one is put beside it later: newer, so it would be the one
    std::fs::write(d.path().join("Newer.glb"), b"nothing").expect("a file");
    a.b.look_into_folder();
    a.quiet();
    let m: Vec<_> = a.all.iter().flat_map(|t| t.messages.clone()).collect();
    assert_eq!(m.len(), 1, "{m:?}");
    assert_eq!(
        (m[0].label.as_str(), m[0].text),
        ("Newer", Refused::NotGltf.sentence())
    );
    let said = a
        .all
        .iter()
        .filter_map(|t| t.said.clone())
        .next_back()
        .expect("said");
    assert_eq!(
        (said.source, said.name.as_str()),
        ("file", "Test person"),
        "the next newest stays"
    );
}

#[test]
fn avatar_bridge_choosing_writes_look_toml() {
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    assert_eq!(
        a.b.choose("preset:3", a.now),
        Chose::Nothing,
        "nobody pressed anything"
    );
    a.settle();
    a.b.press(a.now);
    assert_eq!(a.b.choose("preset:3", a.now), Chose::Done);
    let t = a.settle();
    assert_eq!(t.said.map(|s| s.source), Some("builtin"));
    a.quiet();
    let files: Vec<String> = std::fs::read_dir(d.path())
        .expect("the folder")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(files, ["look.toml"]);
    let text = std::fs::read_to_string(d.path().join("look.toml")).expect("look.toml");
    // another start reads it
    let mut b = App::new(d.path());
    b.quiet();
    assert_eq!(b.b.cast().look(), a.b.cast().look());
    assert_eq!(
        std::fs::read_to_string(d.path().join("look.toml")).expect("look.toml"),
        text,
        "reading writes nothing"
    );
    // what cannot be written is said
    std::fs::remove_file(d.path().join("look.toml")).expect("gone");
    std::fs::create_dir(d.path().join("look.toml")).expect("a folder in its place");
    a.now += 2.0;
    a.b.with_cast(a.now, |c| c.take("preset:4"));
    a.settle();
    a.quiet();
    assert!(
        a.all
            .iter()
            .flat_map(|t| &t.messages)
            .any(|m| m.text == "The figure could not be saved.")
    );
}

#[test]
fn avatar_bridge_nothing_is_written_before_look_toml_was_read() {
    let d = empty();
    std::fs::write(d.path().join("look.toml"), "this is = not [ toml").expect("a file");
    let mut a = App::new(d.path());
    // nobody has told the bridge yet what is in the folder: the app must not be able to write over
    // what it has not read
    a.b.press(a.now);
    assert_eq!(a.b.choose("preset:3", a.now), Chose::Nothing);
    a.settle();
    a.quiet();
    assert_eq!(
        std::fs::read_to_string(d.path().join("look.toml")).expect("the file"),
        "this is = not [ toml"
    );
    assert!(
        a.b.cast().spec("me").is_some(),
        "a broken look.toml is nobody's figure, not an error"
    );
}

#[test]
fn avatar_bridge_portrait() {
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    assert!(a.b.portrait(64.0, a.now).is_none());
    a.settle();
    a.quiet();
    assert!(
        a.all.iter().any(|t| t.portrait),
        "the app is told when there is one"
    );
    let p = a.b.portrait(64.0, a.now).expect("a head");
    assert!(p.0.starts_with("still "), "{}", p.0);
    let n = a.all.len();
    a.run(30.0, &[]);
    assert!(
        a.b.portrait(64.0, a.now).is_some(),
        "it stays, though nobody asks for it all the time"
    );
    assert!(a.all[n..].iter().all(|t| !t.portrait));
    // another figure, another portrait
    a.b.with_cast(a.now, |c| c.take("preset:2"));
    a.settle();
    a.b.portrait(64.0, a.now);
    a.settle();
    a.quiet();
    assert!(a.all[n..].iter().any(|t| t.portrait));
    a.b.portrait(64.0, a.now).expect("the new one");
    // switched off and on again: it goes with everything else, and the app is told to ask anew
    for (on, there) in [(false, false), (true, true)] {
        let n = a.all.len();
        a.b.gate(Gate::Enabled, on, a.now);
        a.settle();
        assert!(a.all[n..].iter().any(|t| t.portrait), "{on}");
        assert!(a.b.portrait(64.0, a.now).is_none());
        a.settle();
        a.quiet();
        assert_eq!(a.b.portrait(64.0, a.now).is_some(), there);
    }
    // what else changes does not concern it
    let n = a.all.len();
    a.card();
    for open in [false, true] {
        a.b.gate(Gate::Motion, open, a.now);
        a.settle();
        a.quiet();
    }
    let said = |t: &&Todo| t.said.is_some();
    assert_eq!(a.all[n..].iter().filter(said).count(), 3);
    assert!(a.all[n..].iter().all(|t| !t.portrait));
    a.b.release_portrait(a.now);
    a.settle();
    assert_eq!(a.b.report().places, 0);
    // nobody shows one: nobody has to ask
    let n = a.all.len();
    for on in [false, true] {
        a.b.gate(Gate::Enabled, on, a.now);
        a.settle();
        a.quiet();
    }
    assert!(a.all[n..].iter().all(|t| !t.portrait));
    assert_eq!(PORTRAIT, "portrait");
}

#[test]
fn avatar_bridge_watches_the_worker() {
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    a.b.worker().push(Task::Work(
        77,
        true,
        Box::new(move |_| {
            let _ = rx.recv();
            Ok(Box::new(()) as Made)
        }),
    ));
    // the clock below is made up: without this, hours of it pass before the thread begins
    a.runs();
    a.settle();
    assert!(
        matches!(a.timer, Pace::Once(s) if (0.5..=1.0).contains(&s)),
        "a look a second while it is busy: {:?}",
        a.timer
    );
    let before = a.seen.polled.get();
    a.run(19.0, &[]);
    assert_eq!(a.b.worker().given_up(), 0);
    a.run(3.0, &[]);
    assert_eq!(a.b.worker().given_up(), 1);
    a.calm(&[]);
    assert_eq!(a.timer, Pace::Off);
    assert_eq!(a.seen.polled.get(), before, "there is no card to ask");
    drop(tx);
    a.run(0.1, &[("stage", "me", 64.0)]);
    a.quiet();
    assert!(
        a.run(0.1, &[("stage", "me", 64.0)])[0].starts_with("still"),
        "it goes on"
    );
}

/// The event loop may not be there yet when the worker says its first word, so that the word is
/// lost: that costs a second, and nothing is waited for for ever.
#[test]
fn avatar_bridge_a_wake_that_is_lost() {
    let d = empty();
    let mut a = App::new(d.path());
    a.deaf = true;
    let show = [("stage", "preset:1", 64.0)];
    let t = Instant::now();
    // the worker goes by the clock on the wall: slowly, or its job is given up by the one made up
    while !a.run(1.1, &show)[0].starts_with("still") {
        assert!(t.elapsed() < Duration::from_secs(5), "never");
        std::thread::sleep(Duration::from_millis(60));
    }
    assert!(a.all.iter().any(|t| t.lists.is_some()));
    // and once everything has been taken nobody looks any more
    a.deaf = false;
    a.calm(&[]);
    a.empties(&[]);
}

#[test]
fn avatar_bridge_passes_on_the_stage() {
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    let s = Stage {
        fill: 0.5,
        ..Stage::default()
    };
    a.b.set_stage(s, a.now);
    a.card();
    // the app makes the card with `Bridge::stage`
    assert_eq!(a.b.stage().fill, 0.5);
    let s = Stage { fill: 0.6, ..s };
    a.b.set_stage(s, a.now);
    assert_eq!(a.seen.stage.get().map(|s| s.fill), Some(0.6));
}

/// Settings' "Avatar effects" and "Avatar animation" through the bridge: the level reaches a card
/// that is there, and one that comes later (at the start the app says the level before the window
/// has a card), and the rate reaches the host.
#[test]
fn avatar_bridge_passes_on_the_effects_and_the_rate() {
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    assert_eq!((a.b.effects(), a.b.rate()), (Effects::Full, SLOW));
    // before there is a card
    a.b.set_effects(Effects::Light, a.now);
    a.b.set_rate(30, a.now);
    assert_eq!((a.b.effects(), a.b.rate()), (Effects::Light, SLOW_SMOOTH));
    assert!(a.seen.effects.borrow().is_empty());
    a.card();
    assert_eq!(*a.seen.effects.borrow(), [Effects::Light]);
    // with one
    a.b.set_effects(Effects::Full, a.now);
    assert_eq!(a.seen.effects.borrow().last(), Some(&Effects::Full));
    a.b.set_rate(15, a.now);
    assert_eq!((a.b.effects(), a.b.rate()), (Effects::Full, SLOW));
    // the card goes (the window's surface was lost) and another one comes: it hears the level too
    a.b.set_effects(Effects::Light, a.now);
    a.b.set_card(None, a.now);
    let told = a.seen.effects.borrow().len();
    a.card();
    assert_eq!(a.seen.effects.borrow()[told..], [Effects::Light]);
    assert_eq!(a.b.effects(), Effects::Light);
}

/// What a frame costs the thread that draws the windows, without a card: 64 places asked for sixty
/// times a second, for ten seconds.
#[test]
fn avatar_bridge_costs_the_window_little() {
    let d = empty();
    let mut a = App::new(d.path());
    a.quiet();
    a.card();
    let names: Vec<String> = (0..64).map(|k| format!("p{k}")).collect();
    let show: Vec<(&str, &str, f32)> = names
        .iter()
        .map(|n| (n.as_str(), "preset:1", 96.0))
        .collect();
    a.run(1.0, &show);
    a.quiet();
    a.run(0.5, &show);
    let (t, n) = (common::cpu(), a.all.len());
    a.run(10.0, &show);
    let ms = (common::cpu() - t) * 1000.0 / 600.0;
    println!("64 places: {ms:.3} ms a frame, {} calls", a.all.len() - n);
    assert!(ms < 1.0, "{ms}");
}
