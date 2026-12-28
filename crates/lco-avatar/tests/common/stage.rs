//! A card and a clock that are made up, and windows that show places the way Slint does: a place is
//! asked for when it is drawn and `tick` has changed since, and for nothing else (measured).
use lco_avatar::cast::Cast;
use lco_avatar::host::*;
use lco_avatar::look::View;
use lco_avatar::model::{Link, Says};
use lco_avatar::plan::ClipInfo;
use lco_avatar::refused::Refused;
use lco_avatar::still::Spec;
use std::collections::{BTreeMap, HashMap, HashSet};

pub fn clips() -> Vec<ClipInfo> {
    [
        ("idle", 7.2),
        ("look", 6.0),
        ("shift", 6.4),
        ("wave", 2.9),
        ("stretch", 5.0),
        ("cheer", 2.8),
        ("thumb", 2.6),
        ("sit", 6.0),
        ("walk", 1.2),
        ("leave", 1.6),
        ("nod", 1.1),
        ("model", 0.1),
    ]
    .map(|(n, len)| ClipInfo {
        name: n.into(),
        len,
        says: Says {
            stand: n == "idle",
            ..Says::default()
        },
        off: false,
    })
    .to_vec()
}

/// Clips that say more of themselves: two sets of feet, ways in and out, ways to both sides.
pub fn sided() -> Vec<ClipInfo> {
    let of = |name: &str, len: f32, says: Says| ClipInfo {
        name: name.into(),
        len,
        says,
        off: false,
    };
    let link = |clip: &str, at: f32, turn: f32| {
        Some(Link {
            clip: clip.into(),
            at,
            turn,
        })
    };
    let plain = Says::default;
    let round = |goes: Option<i8>, hangs: bool| Says {
        loops: true,
        asked: true,
        goes,
        hangs,
        ..plain()
    };
    let mut v = vec![];
    for (end, feet) in [("", ""), ("-m", "m")] {
        let says = |stand: bool, asked: bool| Says {
            stand,
            loops: stand,
            asked,
            feet: feet.into(),
            ..plain()
        };
        v.push(of(&format!("idle{end}"), 7.2, says(true, false)));
        v.push(of(&format!("look{end}"), 5.4, says(false, false)));
        v.push(of(&format!("shift{end}"), 6.2, says(false, false)));
        v.push(of(&format!("nod{end}"), 1.1, says(false, false)));
        v.push(of(&format!("wave{end}"), 2.9, says(false, true)));
        v.push(of(&format!("jump{end}"), 1.2, says(false, true)));
        // its own side first, then "-2", the other one
        let own = if feet.is_empty() { 1 } else { -1 };
        for (more, side) in [("", own), ("-2", -own)] {
            let run = if side == 1 { 0.0667 } else { 0.3333 };
            let says = |goes: i8| Says {
                asked: true,
                feet: feet.into(),
                goes: Some(goes),
                fast: true,
                ..plain()
            };
            // it comes from that side, so it goes to the other
            v.push(of(
                &format!("arrive{more}{end}"),
                1.2,
                Says {
                    needs: link(
                        "run",
                        if side == 1 { 0.0 } else { 0.2667 },
                        side as f32 * -90.0,
                    ),
                    ..says(-side)
                },
            ));
            v.push(of(
                &format!("leave{more}{end}"),
                0.3667,
                Says {
                    then: link("run", run, side as f32 * 90.0),
                    ..says(side)
                },
            ));
        }
    }
    v.push(of("walk", 0.8, round(Some(0), false)));
    let fast = Says {
        fast: true,
        ..round(Some(0), false)
    };
    v.push(of("run", 0.5333, fast));
    v.push(of("sit", 6.4, round(None, true)));
    for (name, then, needs) in [
        ("sit-down", link("sit", 0.0, 0.0), None),
        ("get-up", None, link("sit", 0.0, 0.0)),
    ] {
        let says = Says {
            asked: true,
            then,
            needs,
            ..plain()
        };
        v.push(of(name, 0.8, says));
    }
    v.push(of("model", 0.1, plain()));
    v
}

pub struct Fake {
    /// what a place that is ready can play, and what it stands in
    pub clips: (Vec<ClipInfo>, Option<usize>),
    /// what `prepare` says
    pub says: Ready,
    /// `draw` fails
    pub blind: bool,
    /// `read_back` fails
    pub dumb: bool,
    /// read-backs never come
    pub lost: bool,
    pub held: HashMap<PlaceId, (Spec, View, u32, u32)>,
    pub prepared: usize,
    pub drawn: Vec<(f64, PlaceId, Play)>,
    pub backs: Vec<StillId>,
    pub backs_total: usize,
    pub freed: usize,
    pub cleared: usize,
    pub now: f64,
}

impl Default for Fake {
    fn default() -> Fake {
        Fake {
            clips: (clips(), Some(0)),
            says: Ready::Yes,
            blind: false,
            dumb: false,
            lost: false,
            held: HashMap::new(),
            prepared: 0,
            drawn: vec![],
            backs: vec![],
            backs_total: 0,
            freed: 0,
            cleared: 0,
            now: 0.0,
        }
    }
}

impl Renderer for Fake {
    fn prepare(&mut self, p: PlaceId, spec: &Spec, view: View, w: u32, h: u32) -> Ready {
        self.prepared += 1;
        if self.says == Ready::Yes {
            self.held.insert(p, (spec.clone(), view, w, h));
        }
        self.says
    }
    fn clips(&self, _: PlaceId) -> (Vec<ClipInfo>, Option<usize>) {
        self.clips.clone()
    }
    fn draw(&mut self, p: PlaceId, play: &Play) -> bool {
        if self.blind || !self.held.contains_key(&p) {
            return false;
        }
        self.drawn.push((self.now, p, play.clone()));
        true
    }
    fn read_back(&mut self, p: PlaceId, as_still: StillId) -> bool {
        if self.dumb || !self.held.contains_key(&p) {
            return false;
        }
        self.backs_total += 1;
        if !self.lost {
            self.backs.push(as_still);
        }
        true
    }
    fn free(&mut self, p: PlaceId) {
        self.freed += 1;
        self.held.remove(&p);
    }
    fn clear(&mut self) {
        self.cleared += 1;
        self.held.clear();
        self.backs.clear();
    }
}

#[derive(Clone)]
pub struct Element {
    pub place: String,
    pub figure: String,
    pub view: &'static str,
    pub h: f32,
    /// drawn by Slint; an element that is merely covered by another one counts as drawn
    pub visible: bool,
    asked: Option<i32>,
    pub image: Shown,
}

pub fn el(place: &str, figure: &str, h: f32) -> Element {
    Element {
        place: place.into(),
        figure: figure.into(),
        view: "body",
        h,
        visible: true,
        asked: None,
        image: Shown::Nothing,
    }
}

pub struct Window {
    /// the compositor shows it: it draws frames
    pub shown: bool,
    /// something else in it moves all the time
    pub busy: bool,
    pub fps: f64,
    pub elements: Vec<Element>,
    next: f64,
    pub frames: usize,
    pub asks: usize,
    /// reports frames to the host (a software window does not)
    pub reports: bool,
    dirty: bool,
}

impl Window {
    pub fn new(elements: Vec<Element>) -> Window {
        Window {
            shown: true,
            busy: false,
            fps: 240.0,
            elements,
            next: 0.0,
            frames: 0,
            asks: 0,
            reports: true,
            dirty: true,
        }
    }
}

pub struct World {
    pub host: Host,
    pub card: Fake,
    pub now: f64,
    pub windows: BTreeMap<Asker, Window>,
    pub timers: usize,
    pub last_pace: Pace,
    due: f64,
    /// the worker: jobs and when they are done
    pub jobs: Vec<(f64, Job)>,
    pub stills_made: Vec<(Spec, View, u32, i16)>,
    pub ready: HashSet<StillId>,
    /// a worker that answers with this instead of a picture
    pub refuse: Option<Refused>,
    /// and with this instead of what a file says
    pub unreadable: Option<Refused>,
    pub saved: Vec<String>,
    pub forgotten: usize,
    /// bytes of a still are said to be this many instead of w * h * 4
    pub still_seconds: f64,
}

pub const MAIN: Asker = Asker::Window(0);
pub const SECOND: Asker = Asker::Window(1);

impl World {
    /// a card, and a folder that was found empty
    pub fn new() -> World {
        let mut cast = Cast::new();
        cast.folder(vec![], None);
        let mut w = World {
            host: Host::new(cast),
            card: Fake::default(),
            now: 100.0,
            windows: BTreeMap::new(),
            timers: 0,
            last_pace: Pace::Off,
            due: f64::INFINITY,
            jobs: vec![],
            stills_made: vec![],
            ready: HashSet::new(),
            refuse: None,
            unreadable: None,
            saved: vec![],
            forgotten: 0,
            still_seconds: 0.03,
        };
        w.host.gate(&mut w.card, Gate::Card, true, w.now);
        w
    }

    pub fn show(&mut self, a: Asker, e: Vec<Element>) {
        self.windows.insert(a, Window::new(e));
    }
    pub fn window(&mut self, a: Asker) -> &mut Window {
        let w = self.windows.get_mut(&a).expect("such a window");
        w.dirty = true;
        w
    }
    /// for changing it: what it shows is asked for anew, as Slint does when something in a binding
    /// changes
    pub fn element(&mut self, a: Asker, place: &str) -> &mut Element {
        let e = self
            .window(a)
            .elements
            .iter_mut()
            .find(|e| e.place == place)
            .expect("such an element");
        e.asked = None;
        e
    }
    pub fn gate(&mut self, g: Gate, open: bool) {
        self.host.gate(&mut self.card, g, open, self.now);
        self.settle();
    }
    /// what the app does after every call
    pub fn settle(&mut self) {
        for j in self.host.jobs() {
            match j {
                Job::Save(t) => self.saved.push(t),
                Job::Forget => self.forgotten += 1,
                j => self.jobs.push((self.now + self.still_seconds, j)),
            }
        }
        for id in self.host.dropped() {
            self.ready.remove(&id);
            self.jobs
                .retain(|j| !matches!(&j.1, Job::Still { id: i, .. } if *i == id));
        }
        let p = self.host.pace();
        match p {
            Pace::Off => self.due = f64::INFINITY,
            Pace::Every(s) => {
                if self.last_pace != p || !self.due.is_finite() {
                    self.due = self.now + s;
                }
            }
            Pace::Once(s) => self.due = self.now + s,
        }
        self.last_pace = p;
    }

    fn worker(&mut self) {
        let Some(i) = self.jobs.iter().position(|j| j.0 <= self.now) else {
            return;
        };
        let (_, j) = self.jobs.remove(i);
        let e = match j {
            Job::Still {
                id,
                spec,
                view,
                height,
                turn,
                stage,
                ..
            } => {
                let (w, h) = stage.size(view, height);
                let result = match self.refuse {
                    Some(e) => Err(e),
                    None => {
                        self.stills_made.push((spec, view, height, turn));
                        self.ready.insert(id);
                        Ok(())
                    }
                };
                Event::Still {
                    id,
                    bytes: (w * h * 4) as usize,
                    result,
                }
            }
            Job::Check(id) => Event::Checked {
                id,
                result: self.unreadable.map_or(Ok(Default::default()), Err),
            },
            _ => return,
        };
        self.host.event(&mut self.card, e, self.now);
        self.settle();
    }

    fn frame(&mut self, a: Asker) {
        let Some(w) = self.windows.get_mut(&a) else {
            return;
        };
        w.frames += 1;
        w.dirty = false;
        w.next = self.now + 1.0 / w.fps;
        if w.reports {
            self.host.before(&mut self.card, a, self.now);
        }
        let tick = self.host.tick();
        for e in w.elements.iter_mut().filter(|e| e.visible) {
            if e.asked != Some(tick) {
                w.asks += 1;
                e.asked = Some(tick);
                e.image = self.host.ask(
                    &mut self.card,
                    a,
                    &e.place,
                    &e.figure,
                    e.view,
                    e.h,
                    self.now,
                );
            }
        }
        if w.reports {
            self.host.after(&mut self.card, a, self.now);
        }
        self.settle();
    }

    /// lets time pass
    pub fn run(&mut self, seconds: f64) {
        let end = self.now + seconds;
        while self.now < end - 1e-9 {
            self.now += 1.0 / 480.0;
            self.card.now = self.now;
            if self.now >= self.due {
                self.timers += 1;
                match self.last_pace {
                    Pace::Every(s) => self.due += s,
                    _ => self.due = f64::INFINITY,
                }
                self.host.timer(&mut self.card, self.now);
                self.settle();
            }
            self.worker();
            for id in std::mem::take(&mut self.card.backs) {
                self.ready.insert(id);
                self.host.event(
                    &mut self.card,
                    Event::Still {
                        id,
                        bytes: 1_000_000,
                        result: Ok(()),
                    },
                    self.now,
                );
                self.settle();
            }
            let tick = self.host.tick();
            let due: Vec<Asker> = self
                .windows
                .iter()
                .filter(|(_, w)| {
                    w.shown
                        && self.now >= w.next
                        && (w.busy
                            || w.dirty
                            || w.elements
                                .iter()
                                .any(|e| e.visible && e.asked != Some(tick)))
                })
                .map(|(a, _)| *a)
                .collect();
            for a in due {
                self.frame(a);
            }
        }
    }

    /// pictures a place got since a moment
    pub fn pictures(&self, p: PlaceId, since: f64) -> usize {
        self.card
            .drawn
            .iter()
            .filter(|d| d.1 == p && d.0 >= since)
            .count()
    }
    /// which live place an element shows
    pub fn live(&self, a: Asker, place: &str) -> Option<PlaceId> {
        match self.image(a, place) {
            Shown::Live(p) => Some(p),
            _ => None,
        }
    }
    pub fn image(&self, a: Asker, place: &str) -> Shown {
        self.windows[&a]
            .elements
            .iter()
            .find(|e| e.place == place)
            .map(|e| e.image)
            .expect("such an element")
    }
    /// is a timer running that repeats
    pub fn ticking(&self) -> bool {
        matches!(self.last_pace, Pace::Every(_))
    }
}
