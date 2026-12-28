//! The card's half on a real device. All of it is ignored: a device may only be made where a card
//! may be used (check-slow, in the hidden session). Run `avatar_gpu_noop` first: wgpu's backend
//! that does nothing checks every call and touches no card.
//!
//!     cargo test -p lco-avatar --test avatar_gpu -- --ignored --test-threads 1
mod common;
use lco_avatar::bridge::{Bridge, Canvas, Todo};
use lco_avatar::builtin;
use lco_avatar::choices::PRINT;
use lco_avatar::folder::Folder;
use lco_avatar::gpu::{Gpu, Holds, Targets};
use lco_avatar::host::*;
use lco_avatar::loaded::{FileKey, Loaded};
use lco_avatar::look::{Effects, Fx, Stage, View};
use lco_avatar::plan::Layer;
use lco_avatar::refused::Stop;
use lco_avatar::still::{self, Spec, Still, Want};
use lco_avatar::worker::{Answer, Worker};
use std::future::Future;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

const MAIN: Asker = Asker::Window(0);

/// wgpu's futures on a real device are there at once
fn now<T>(f: impl Future<Output = T>) -> T {
    let mut f = pin!(f);
    let t = Instant::now();
    loop {
        if let Poll::Ready(x) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            return x;
        }
        assert!(
            t.elapsed() < Duration::from_secs(30),
            "wgpu does not answer"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

struct Device {
    d: wgpu::Device,
    q: wgpu::Queue,
    errors: Arc<Mutex<Vec<String>>>,
}

fn device(noop: bool) -> Device {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = if noop {
        wgpu::Backends::NOOP
    } else {
        wgpu::Backends::VULKAN
    };
    desc.backend_options.noop.enable = noop;
    let instance = wgpu::Instance::new(desc);
    let adapter =
        now(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("a card");
    println!("{:?}", adapter.get_info().name);
    // as little as Slint asks for when the app says nothing else
    let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
    let (d, q) = now(adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits: limits,
        ..Default::default()
    }))
    .expect("a device");
    let errors = Arc::new(Mutex::new(vec![]));
    let e = errors.clone();
    d.on_uncaptured_error(Arc::new(move |x: wgpu::Error| {
        e.lock().expect("a list").push(x.to_string())
    }));
    assert!(Gpu::fits(&d));
    Device { d, q, errors }
}

impl Device {
    fn fine(&self) {
        assert_eq!(*self.errors.lock().expect("a list"), Vec::<String>::new());
    }
}

/// a figure that stands
fn standing(l: &Loaded, spec: &Spec, turn: f32) -> Play {
    let layers = l
        .stand_of(&spec.dress(l))
        .map(|clip| Layer {
            clip,
            at: 0.0,
            weight: 1.0,
        })
        .into_iter()
        .collect();
    Play {
        layers,
        breath: 0.0,
        look: (0.0, 0.0),
        blink: 0.0,
        face: &[],
        turn,
        own: 1.0,
        floor: 1.0,
        rest: 0.0,
        time: 0.0,
        eyes: (0.0, 0.0),
        held: None,
    }
}

struct Bench {
    dev: Device,
    gpu: Gpu,
    worker: Worker,
}

impl Bench {
    fn new(noop: bool) -> Bench {
        let dev = device(noop);
        let dir = std::env::temp_dir().join("lco-avatar-none");
        let worker = Worker::new(Folder::new(dir), Arc::new(|| {}));
        let gpu = Gpu::new(
            dev.d.clone(),
            dev.q.clone(),
            worker.clone(),
            Stage::default(),
        );
        Bench { dev, gpu, worker }
    }

    /// answers of the worker, until `f` says it is enough
    fn until(&mut self, what: &str, mut f: impl FnMut(&mut Gpu) -> bool) -> Vec<(StillId, Still)> {
        let t = Instant::now();
        let mut out = vec![];
        while !f(&mut self.gpu) {
            assert!(t.elapsed() < Duration::from_secs(60), "{what}");
            let (_, lost) = self.gpu.poll();
            assert!(lost.is_empty(), "a picture was lost");
            for a in self.worker.answers() {
                if let Answer::Work { key, result } = a
                    && let Some((id, s)) = self.gpu.answer(key, result)
                {
                    out.push((id, s.expect("a picture")));
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        out
    }

    /// one picture from the card, read back
    fn shot(&mut self, spec: &Spec, view: View, h: u32, play: &Play) -> Still {
        let (p, w) = (PlaceId(1), Stage::default().size(view, h).0);
        let spec = spec.clone();
        self.until("the place is ready", |g| {
            match g.prepare(p, &spec, view, w, h) {
                Ready::Yes => true,
                Ready::Wait => false,
                Ready::No => panic!("it cannot be had: {:?}", g.fault()),
            }
        });
        assert!(self.gpu.draw(p, play));
        assert!(self.gpu.picture(p).is_some());
        assert!(self.gpu.read_back(p, StillId(7)));
        assert_eq!(self.gpu.fault(), None);
        let mut got = vec![];
        let t = Instant::now();
        while got.is_empty() {
            assert!(
                t.elapsed() < Duration::from_secs(60),
                "the picture does not come back"
            );
            let mut n = 0;
            got = self.until("a picture", |_| {
                n += 1;
                n > 3
            });
        }
        got.remove(0).1
    }
}

/// what a person sees: both pictures on the same ground, mean and largest difference of a channel
fn differ(a: &Still, b: &Still) -> (f64, u8) {
    assert_eq!((a.w, a.h), (b.w, b.h));
    let on =
        |p: &[u8], k: usize| (p[k] as f64 * p[3] as f64 + 120.0 * (255.0 - p[3] as f64)) / 255.0;
    let (mut sum, mut most) = (0.0, 0.0f64);
    for (x, y) in a.px.as_chunks::<4>().0.iter().zip(b.px.as_chunks::<4>().0) {
        for k in 0..3 {
            let d = (on(x, k) - on(y, k)).abs();
            sum += d;
            most = most.max(d);
        }
    }
    (sum / (a.w as f64 * a.h as f64 * 3.0), most as u8)
}

/// The same in a part of the picture (shares of its width and height: from, to), and in how many
/// of its pixels a channel differs by more than 90: something that is there in one picture and not
/// in the other (a highlight, a piece of a line), which the mean of the part does not show.
fn differ_in(a: &Still, b: &Still, x: (f32, f32), y: (f32, f32)) -> (f64, u8, usize) {
    assert_eq!((a.w, a.h), (b.w, b.h));
    let (x0, x1) = ((x.0 * a.w as f32) as u32, (x.1 * a.w as f32) as u32);
    let (y0, y1) = ((y.0 * a.h as f32) as u32, (y.1 * a.h as f32) as u32);
    let cut = |s: &Still| Still {
        w: x1 - x0,
        h: y1 - y0,
        px: (y0..y1)
            .flat_map(|r| {
                s.px[((r * s.w + x0) * 4) as usize..((r * s.w + x1) * 4) as usize].to_vec()
            })
            .collect(),
    };
    let (a, b) = (cut(a), cut(b));
    let on =
        |p: &[u8], k: usize| (p[k] as f64 * p[3] as f64 + 120.0 * (255.0 - p[3] as f64)) / 255.0;
    let strong =
        a.px.as_chunks::<4>()
            .0
            .iter()
            .zip(b.px.as_chunks::<4>().0)
            .filter(|(p, q)| (0..3).any(|k| (on(*p, k) - on(*q, k)).abs() > 90.0))
            .count();
    let (mean, most) = differ(&a, &b);
    (mean, most, strong)
}

/// how much there is in the rows below the soles of a picture of the whole figure, a little under
/// them (the sum of the alpha): the floor's shadow and the mirror image
fn below(s: &Still, stage: &Stage) -> u64 {
    let from = ((1.0 - stage.feet) * s.h as f32) as u32 + s.h / 50;
    (from..s.h)
        .flat_map(|y| (0..s.w).map(move |x| (x, y)))
        .map(|(x, y)| s.px[((y * s.w + x) * 4 + 3) as usize] as u64)
        .sum()
}

/// where the eyes are in a picture of the head: shares of its width and height
const EYES: ((f32, f32), (f32, f32)) = ((0.34, 0.78), (0.49, 0.60));
/// pixels of the eyes that may be far off between the card and the CPU in a head of 400 (measured:
/// none or one, at the edge of a lash line; a highlight on the other side of the pupil is 12 to 30)
const EYES_OFF: usize = 6;

#[test]
#[ignore = "makes a wgpu device (of the backend that does nothing: no card is touched); the head start makes none at all. Run it before the others"]
fn avatar_gpu_noop() {
    let mut b = Bench::new(true);
    let l = Loaded::body("a", &Stop::new()).expect("the figure");
    let play = standing(&l, &Spec::nobody(), 20.0);
    for (k, p) in builtin::presets().iter().cloned().enumerate() {
        let view = [View::Body, View::Head, View::Back][k % 3];
        let s = b.shot(&Spec::look(p.look), view, 256, &play);
        assert_eq!(s.px.len(), (s.w * s.h * 4) as usize);
        b.dev.fine();
    }
    b.shot(&Spec::nobody(), View::Body, 256, &play);
    // a face, the mirror off, the shadow off
    b.gpu.set_stage(Stage {
        mirror: 0.0,
        shadow: 0.0,
        ..Stage::default()
    });
    b.shot(
        &Spec::nobody(),
        View::Body,
        320,
        &Play {
            face: FACES[0].1,
            ..play.clone()
        },
    );
    b.dev.fine();
    let h = b.gpu.holds();
    println!("{h:?}");
    assert!(h.kits == 1 && h.pipes && h.submits > 0);
    // the light level: one sample a pixel, drawn straight into the picture that is read, with and
    // without a floor; its targets are smaller by the multisampled colour that is not made
    b.gpu.set_effects(Effects::Light);
    b.gpu.set_stage(Stage::default());
    b.shot(&Spec::nobody(), View::Body, 320, &play);
    b.shot(&Spec::nobody(), View::Head, 256, &play);
    b.dev.fine();
    let light = b.gpu.holds();
    println!("{light:?}");
    assert!(light.kits == 1 && light.pipes && light.bytes < h.bytes);
    // per pixel: 4 samples of colour and of depth and the resolved colour, against depth and colour
    assert_eq!(
        (Targets::pixel(Fx::FULL), Targets::pixel(Fx::LIGHT)),
        (36, 8)
    );
    b.gpu.set_effects(Effects::Full);
    b.shot(&Spec::nobody(), View::Body, 320, &play);
    b.dev.fine();
    b.gpu.free(PlaceId(1));
    b.gpu.clear();
    assert_eq!(
        Holds {
            submits: 0,
            pictures: 0,
            ..b.gpu.holds()
        },
        Holds::default()
    );
    b.dev.fine();
}

#[test]
#[ignore = "needs a card: check-slow, in the hidden session"]
fn avatar_still_matches() {
    let mut b = Bench::new(false);
    let mut wrong = vec![];
    for (k, p) in builtin::presets().iter().cloned().enumerate() {
        let spec = Spec::look(p.look);
        let FileKey::Body(which) = spec.file else {
            panic!("a figure of ours")
        };
        let l = Loaded::body(which, &Stop::new()).expect("the figure");
        for (view, h, turn) in [
            (View::Body, 700, 0.0),
            (View::Head, 256, 0.0),
            (View::Back, 430, 0.0),
            (View::Body, 1400, 40.0),
        ] {
            let card = b.shot(&spec, view, h, &standing(&l, &spec, turn));
            let cpu = still::draw(
                &l,
                &spec.dress(&l),
                &Want {
                    view,
                    height: h,
                    turn,
                    threads: 2,
                    ..Want::default()
                },
                &Stop::new(),
            )
            .expect("a still");
            let (mean, most) = differ(&card, &cpu);
            println!(
                "{} {view:?} {h} turned {turn}: mean {mean:.2}, at most {most}",
                k + 1
            );
            if mean >= 3.0 {
                wrong.push(format!("{} {view:?} {h}: {mean:.2}", k + 1));
            }
        }
    }
    b.dev.fine();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

struct Plain(Arc<AtomicUsize>);
impl Canvas<wgpu::Texture> for Plain {
    type Image = char;
    fn none(&self) -> char {
        ' '
    }
    fn still(&self, _: &Still) -> char {
        's'
    }
    fn live(&self, _: &wgpu::Texture) -> char {
        self.0.fetch_add(1, Ordering::SeqCst);
        'l'
    }
}

/// a window that shows three places, in real time
struct App {
    dev: Device,
    b: Bridge<Gpu, Plain>,
    woken: Arc<AtomicBool>,
    begin: Instant,
    pace: Pace,
    due: f64,
    tick: i32,
    asked: i32,
    show: bool,
    last: Vec<char>,
}

impl App {
    fn now(&self) -> f64 {
        self.begin.elapsed().as_secs_f64()
    }
    fn does(&mut self, t: Todo) {
        assert_eq!(t.wrong, None);
        self.tick = t.tick.unwrap_or(self.tick);
        if let Some(p) = t.timer {
            self.pace = p;
            self.due = match p {
                Pace::Off => f64::INFINITY,
                Pace::Every(s) | Pace::Once(s) => self.now() + s,
            };
        }
    }
    fn run(&mut self, seconds: f64) {
        let end = self.now() + seconds;
        while self.now() < end {
            let now = self.now();
            if now >= self.due {
                match self.pace {
                    Pace::Every(s) => self.due += s,
                    _ => {
                        self.due = f64::INFINITY;
                        self.pace = Pace::Off;
                    }
                }
                self.b.timer(now);
                let t = self.b.todo();
                self.does(t);
            }
            if self.woken.swap(false, Ordering::SeqCst) {
                self.b.wake(now);
                let t = self.b.todo();
                self.does(t);
            }
            if self.asked != self.tick && self.show {
                self.asked = self.tick;
                self.b.before(MAIN, now);
                let t = self.b.todo();
                self.does(t);
                self.last = ["a", "b", "c"]
                    .map(|p| self.b.frame_of(MAIN, p, "preset:1", "body", 400.0, now))
                    .to_vec();
                self.b.after(MAIN, now);
                let t = self.b.todo();
                self.does(t);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    fn holds(&self) -> Holds {
        self.b.card().map(|c| c.holds()).unwrap_or_default()
    }
    fn card_bytes(&self) -> u64 {
        self.dev
            .d
            .generate_allocator_report()
            .map_or(0, |r| r.total_allocated_bytes)
    }
}

/// Nothing is submitted and nothing is held when no place asks, the user is away, a game runs, or
/// the window is hidden; what the card had is given back a second after.
#[test]
#[ignore = "needs a card: check-slow, in the hidden session"]
fn avatar_gate_stops() {
    let dev = device(false);
    let woken = Arc::new(AtomicBool::new(false));
    let w = woken.clone();
    let lives = Arc::new(AtomicUsize::new(0));
    let dir = std::env::temp_dir().join("lco-avatar-none");
    let b = Bridge::new(
        Folder::new(dir),
        Plain(lives.clone()),
        Arc::new(move || w.store(true, Ordering::SeqCst)),
    );
    let mut a = App {
        dev,
        b,
        woken,
        begin: Instant::now(),
        pace: Pace::Off,
        due: f64::INFINITY,
        tick: 0,
        asked: -1,
        show: true,
        last: vec![],
    };
    let t = a.b.todo();
    a.does(t);
    let card = Gpu::new(
        a.dev.d.clone(),
        a.dev.q.clone(),
        a.b.worker().clone(),
        a.b.stage(),
    );
    let none = a.card_bytes();
    a.b.set_card(Some(card), 0.0);
    let t = a.b.todo();
    a.does(t);
    let lively = |a: &mut App, what: &str| {
        a.run(3.0);
        assert_eq!(a.last, ['l'; 3], "{what}");
        let before = a.holds().submits;
        a.run(2.0);
        let n = a.holds().submits - before;
        assert!(
            (100..=125).contains(&n),
            "{what}: {n} submits in two seconds"
        );
        a.dev.fine();
        println!(
            "{what}: {:?}, {:.1} MB on the card",
            a.holds(),
            (a.card_bytes() - none) as f64 / 1e6
        );
    };
    let still = |a: &mut App, what: &str| {
        a.run(3.5);
        let h = a.holds();
        assert_eq!(
            Holds {
                submits: 0,
                pictures: 0,
                ..h
            },
            Holds::default(),
            "{what}"
        );
        let left = a.card_bytes().saturating_sub(none);
        assert!(left < 1 << 20, "{what}: {left} bytes are left on the card");
        a.run(2.0);
        assert_eq!(a.holds().submits, h.submits, "{what}");
        assert_eq!(a.pace, Pace::Off, "{what}");
        a.dev.fine();
    };
    let gate = |a: &mut App, g: Gate, open: bool| {
        let now = a.now();
        a.b.gate(g, open, now);
        let t = a.b.todo();
        a.does(t);
    };
    lively(&mut a, "at the start");
    for g in [Gate::Awake, Gate::NoGame, Gate::Motion, Gate::Enabled] {
        gate(&mut a, g, false);
        still(&mut a, &format!("{g:?} shut"));
        gate(&mut a, g, true);
        lively(&mut a, &format!("{g:?} open"));
    }
    a.show = false;
    still(&mut a, "the window is hidden");
    a.show = true;
    // a window that is shown again draws itself
    a.asked = -1;
    lively(&mut a, "shown again");
    let now = a.now();
    a.b.leave(MAIN, now);
    a.show = false;
    let t = a.b.todo();
    a.does(t);
    still(&mut a, "the theme has gone");
    assert!(
        lives.load(Ordering::SeqCst) < 40,
        "an image is made once for a texture"
    );
}

/// the card and the processor draw the same in both levels of effects (the contact shadow and the
/// catch-light included)
#[test]
#[ignore = "needs a card: check-slow, in the hidden session"]
fn avatar_effects_match() {
    let mut b = Bench::new(false);
    let mut wrong = vec![];
    for e in [Effects::Full, Effects::Light] {
        b.gpu.set_effects(e);
        for (k, p) in lco_avatar::presets::set(builtin::rows(), 0)
            .into_iter()
            .take(6)
            .enumerate()
        {
            let spec = Spec::look(p.look);
            let FileKey::Body(which) = spec.file else {
                panic!("a figure of ours")
            };
            let l = Loaded::body(which, &Stop::new()).expect("the figure");
            for (view, h) in [(View::Body, 700), (View::Head, 400)] {
                let card = b.shot(&spec, view, h, &standing(&l, &spec, 0.0));
                let cpu = still::draw(
                    &l,
                    &spec.dress(&l),
                    &Want {
                        view,
                        height: h,
                        threads: 2,
                        fx: e.fx(),
                        ..Want::default()
                    },
                    &Stop::new(),
                )
                .expect("a still");
                let (mean, most) = differ(&card, &cpu);
                // the whole picture hides what a level changes in a small part of it: the floor
                // under the soles (the mirror image) and the eyes (their highlight) by themselves
                let (part, strong) = if view == View::Body {
                    let floor = (1.0 - Stage::default().feet + 0.02, 1.0);
                    (differ_in(&card, &cpu, (0.0, 1.0), floor).0, 0)
                } else {
                    let (mean, _, strong) = differ_in(&card, &cpu, EYES.0, EYES.1);
                    (mean, strong)
                };
                let what = format!(
                    "{e:?} {} {view:?} {h}: mean {mean:.2}, at most {most}; floor or eyes {part:.2}, {strong} pixels far off",
                    k + 1
                );
                println!("{what}");
                // (under the soles: where both paths have a mirror image theirs differ a little, and
                // where neither has one there is only the floor's shadow, which is the same numbers)
                let floor = if e.fx().mirror { 1.2 } else { 0.1 };
                let part_off = part >= if view == View::Body { floor } else { 2.0 };
                if mean >= 3.0 || part_off || strong > EYES_OFF {
                    wrong.push(what);
                }
            }
        }
    }
    b.dev.fine();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The light level has no mirror image on the card either, and the full one has it on both paths:
/// with the floor's shadow off, whatever lies below the soles is the mirror image.
#[test]
#[ignore = "needs a card: check-slow, in the hidden session"]
fn avatar_light_has_no_mirror_image_on_the_card() {
    let mut b = Bench::new(false);
    let stage = Stage {
        shadow: 0.0,
        ..Stage::default()
    };
    assert!(stage.mirror > 0.0);
    b.gpu.set_stage(stage);
    let p = lco_avatar::presets::set(builtin::rows(), 0)
        .into_iter()
        .next()
        .expect("a ready-made look");
    let spec = Spec::look(p.look);
    let FileKey::Body(which) = spec.file else {
        panic!("a figure of ours")
    };
    let l = Loaded::body(which, &Stop::new()).expect("the figure");
    for e in [Effects::Full, Effects::Light, Effects::Full, Effects::Light] {
        b.gpu.set_effects(e);
        let card = b.shot(&spec, View::Body, 700, &standing(&l, &spec, 0.0));
        let cpu = still::draw(
            &l,
            &spec.dress(&l),
            &Want {
                height: 700,
                threads: 2,
                fx: e.fx(),
                stage,
                ..Want::default()
            },
            &Stop::new(),
        )
        .expect("a still");
        let (on_card, on_cpu) = (below(&card, &stage), below(&cpu, &stage));
        println!("{e:?}: below the soles: card {on_card}, CPU {on_cpu}");
        if e.fx().mirror {
            assert!(on_card > 20_000 && on_cpu > 20_000, "{e:?}: a mirror image");
        } else {
            assert_eq!((on_card, on_cpu), (0, 0), "{e:?}: no mirror image");
        }
    }
    b.dev.fine();
}

/// The eyes are the same on the card and on the CPU in every kind of face: open, lids half down,
/// the arc of a happy face, a sad one, the glances; in both levels.
#[test]
#[ignore = "needs a card: check-slow, in the hidden session"]
fn avatar_eyes_match_on_the_card() {
    let mut b = Bench::new(false);
    let rows = builtin::rows();
    let faces: [&'static [&'static str]; 7] = [
        &[],
        &["half"],
        &["happy"],
        &["sad"],
        &["surprised"],
        &["lookLeft"],
        &["lookRight"],
    ];
    let mut wrong = vec![];
    for e in [Effects::Full, Effects::Light] {
        b.gpu.set_effects(e);
        for (body, eyes) in [
            ("a", "calm"),
            ("b", "bright"),
            ("a", "narrow"),
            ("b", "soft"),
        ] {
            let l = Loaded::body(body, &Stop::new()).expect("the figure");
            let look = rows
                .with(
                    &rows.with(&rows.usual(), "body", body).unwrap(),
                    "eyes",
                    eyes,
                )
                .unwrap();
            let spec = Spec::look(look);
            for face in faces {
                let play = Play {
                    face,
                    ..standing(&l, &spec, 0.0)
                };
                let card = b.shot(&spec, View::Head, 400, &play);
                let on: Vec<(&str, f32)> = face.iter().map(|f| (*f, 1.0)).collect();
                let cpu = still::draw(
                    &l,
                    &spec.dress(&l),
                    &Want {
                        view: View::Head,
                        height: 400,
                        threads: 2,
                        face: &on,
                        fx: e.fx(),
                        ..Want::default()
                    },
                    &Stop::new(),
                )
                .expect("a still");
                let (mean, most, strong) = differ_in(&card, &cpu, EYES.0, EYES.1);
                let what = format!(
                    "{e:?} {body} {eyes} {face:?}: the eyes differ by {mean:.2}, at most {most}, {strong} pixels far off"
                );
                println!("{what}");
                if mean >= 2.0 || strong > EYES_OFF {
                    wrong.push(what);
                }
                if let Ok(dir) = std::env::var("AVATAR_EYES_OUT") {
                    for (name, s) in [("card", &card), ("cpu", &cpu)] {
                        let file = format!(
                            "{dir}/{}_{body}_{eyes}_{}_{name}.png",
                            e.word(),
                            face.first().unwrap_or(&"open")
                        );
                        image::save_buffer(file, &s.px, s.w, s.h, image::ExtendedColorType::Rgba8)
                            .expect("a file");
                    }
                }
            }
        }
    }
    b.dev.fine();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// what each knob costs on the card: milliseconds of one picture of the whole figure at 1000 high,
/// the average of many, with the card waited for (run with --nocapture)
#[test]
#[ignore = "measures: needs a card and a quiet machine"]
fn avatar_fx_cost() {
    let mut b = Bench::new(false);
    let spec = Spec::nobody();
    let FileKey::Body(which) = spec.file else {
        panic!("a figure of ours")
    };
    let l = Loaded::body(which, &Stop::new()).expect("the figure");
    let play = standing(&l, &spec, 20.0);
    let full = Fx::FULL;
    let knobs: [(&str, Fx); 9] = [
        ("full (4x, 1024, 5x5, mirror)", full),
        (
            "map 512 + taps 1",
            Fx {
                map: 512,
                taps: 1,
                ..full
            },
        ),
        ("msaa 1", Fx { msaa: 1, ..full }),
        ("map 512", Fx { map: 512, ..full }),
        ("taps 1 (3x3)", Fx { taps: 1, ..full }),
        (
            "no mirror",
            Fx {
                mirror: false,
                ..full
            },
        ),
        ("light", Fx::LIGHT),
        ("full again", full),
        ("light again", Fx::LIGHT),
    ];
    for h in [400u32, 1000] {
        for (name, fx) in knobs {
            b.gpu.set_fx(fx);
            let (p, w) = (PlaceId(1), Stage::default().size(View::Body, h).0);
            b.until("ready", |g| match g.prepare(p, &spec, View::Body, w, h) {
                Ready::Yes => true,
                Ready::Wait => false,
                Ready::No => panic!("no"),
            });
            for _ in 0..5 {
                assert!(b.gpu.draw(p, &play));
            }
            b.gpu.flush();
            let _ = b.dev.d.poll(wgpu::PollType::wait_indefinitely());
            let n = 40;
            let t = Instant::now();
            for _ in 0..n {
                assert!(b.gpu.draw(p, &play));
            }
            b.gpu.flush();
            let _ = b.dev.d.poll(wgpu::PollType::wait_indefinitely());
            let ms = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
            assert_eq!(b.gpu.fault(), None, "{name}");
            println!("COST h={h} {name}: {ms:.3} ms per picture");
            b.until("free", |g| {
                g.free(p);
                true
            });
        }
    }
    b.dev.fine();
}

/// a figure with a pattern on both garments ("plain": without)
fn patterned(body: &str, top: &str, bottom: &str, kind: &str) -> Spec {
    let rows = builtin::rows();
    let set = [
        ("body", body),
        ("top", top),
        ("top-color", "navy"),
        ("top-pattern", kind),
        ("bottom", bottom),
        ("bottom-color", "sand"),
        ("bottom-pattern", kind),
    ];
    let l = set.iter().fold(rows.usual(), |l, (row, id)| {
        rows.with(&l, row, id).unwrap_or_else(|| panic!("{row}"))
    });
    Spec::look(l)
}

/// The card and the processor work a pattern out for themselves, with the same sums: on every garment, near and far
/// (where it fades to its mean), from all sides and in both levels of effects.
#[test]
#[ignore = "needs a card: check-slow, in the hidden session"]
fn avatar_patterns_match() {
    let mut b = Bench::new(false);
    let mut wrong = vec![];
    let tops = [
        "tee",
        "team",
        "longsleeve",
        "hoodie",
        "shirt",
        "jacket",
        "puffer",
        "vest",
        "varsity",
        "cardigan",
        "tank",
        "hood",
        "poncho",
        "trench",
        "fan",
        "blockhoodie",
        "paneljacket",
    ];
    let bottoms = ["jeans", "joggers", "shorts", "skirt"];
    let shots = [
        (900, 0.0),
        (900, 90.0),
        (700, 200.0),
        (160, 30.0),
        (60, 0.0),
    ];
    for (e, all) in [(Effects::Full, true), (Effects::Light, false)] {
        b.gpu.set_effects(e);
        for (k, kind) in lco_avatar::pattern::KINDS.iter().enumerate() {
            for (n, top) in tops.iter().enumerate().filter(|x| all || x.0 % 3 == k % 3) {
                let spec = patterned(["a", "b"][(n + k) % 2], top, bottoms[(n + k) % 4], kind);
                let FileKey::Body(which) = spec.file else {
                    panic!("a figure of ours")
                };
                let l = Loaded::body(which, &Stop::new()).expect("the figure");
                // the same without the pattern: how far both are apart anyway
                let none = patterned(["a", "b"][(n + k) % 2], top, bottoms[(n + k) % 4], "plain");
                for (h, turn) in shots {
                    let mut both = |spec: &Spec| {
                        let card = b.shot(spec, View::Body, h, &standing(&l, spec, turn));
                        let want = Want {
                            height: h,
                            turn,
                            threads: 2,
                            fx: e.fx(),
                            ..Want::default()
                        };
                        let cpu = still::draw(&l, &spec.dress(&l), &want, &Stop::new());
                        let cpu = cpu.expect("a still");
                        // the garments: from the chin to the shoes
                        differ_in(&card, &cpu, (0.0, 1.0), (0.36, 0.86))
                    };
                    let (mean, most, strong) = both(&spec);
                    let (usual, _, few) = both(&none);
                    let what = format!(
                        "{e:?} {kind} {top} {h} turned {turn}: mean {mean:.2} (plain {usual:.2}), at most {most}, {strong} pixels far off (plain {few})"
                    );
                    println!("{what}");
                    // (measured: at most 0.44 more, and no pixel more. The poncho and the long coat are most of the
                    // picture; at 160 high, where a dot is two or three pixels, they come to 0.60 and 0.66 more, and
                    // to 0.15 more in the large pictures)
                    let more = if h == 160 { 0.8 } else { 0.6 };
                    if mean > usual + more || strong > few + 2 {
                        wrong.push(what);
                    }
                }
            }
        }
    }
    b.dev.fine();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The card draws a print as the processor does: on every top that takes one, on plain cloth and over a pattern, near and
/// far, from the front and from the side.
#[test]
#[ignore = "needs a card: check-slow, in the hidden session"]
fn avatar_prints_match() {
    let mut b = Bench::new(false);
    let mut wrong = vec![];
    let rows = builtin::rows();
    let row = rows.row(PRINT).expect("the row");
    let mut next = row.choices[2..].iter().map(|c| c.id.as_str()).cycle();
    let shots = [(900, 0.0), (700, 35.0), (160, 0.0), (60, 20.0)];
    // the chest on the card and on the processor: how far they are apart, and what the card drew
    let mut both = |spec: &Spec, e: Effects, h: u32, turn: f32| {
        b.gpu.set_effects(e);
        let FileKey::Body(which) = spec.file else {
            panic!("a figure of ours")
        };
        let l = Loaded::body(which, &Stop::new()).expect("the figure");
        let card = b.shot(spec, View::Body, h, &standing(&l, spec, turn));
        let want = Want {
            height: h,
            turn,
            threads: 2,
            fx: e.fx(),
            ..Want::default()
        };
        let cpu = still::draw(&l, &spec.dress(&l), &want, &Stop::new()).expect("a still");
        let (mean, most, strong) = differ_in(&card, &cpu, (0.25, 0.75), (0.36, 0.56));
        (mean, most, strong, card)
    };
    let with = |s: &Spec, p: &str| {
        let l = s.look.as_ref().expect("a look");
        Spec::look(rows.with(l, PRINT, p).expect("a print"))
    };
    let kinds = [
        ("plain", Effects::Full),
        ("stripes", Effects::Full),
        ("dots", Effects::Light),
    ];
    // Small pictures show a print from smaller and smaller copies of it, and the two choose those a little differently. How
    // much that comes to is measured on the prints that the T-shirt and the long sleeves have always had
    let old: Vec<f64> = kinds
        .iter()
        .flat_map(|k| shots.map(|s| (*k, s)))
        .map(|((kind, e), (h, turn))| {
            let own = ["tee", "longsleeve"].map(|top| {
                let s = patterned("a", top, "jeans", kind);
                both(&with(&s, "usual"), e, h, turn).0 - both(&with(&s, "none"), e, h, turn).0
            });
            own[0].max(own[1]).max(0.0)
        })
        .collect();
    println!("the prints of old: {old:.2?}");
    for (n, top) in row.on.iter().enumerate() {
        let top = top.strip_prefix("top:").expect("a top");
        for (k, (kind, e)) in kinds.into_iter().enumerate() {
            let id = next.next().expect("a print");
            let bare = patterned(["a", "b"][(n + k) % 2], top, "jeans", kind);
            for (i, (h, turn)) in shots.into_iter().enumerate() {
                let (mean, most, strong, card) = both(&with(&bare, id), e, h, turn);
                let (usual, _, few, none) = both(&with(&bare, "none"), e, h, turn);
                let what = format!(
                    "{e:?} {id} on {kind} {top} {h} turned {turn}: mean {mean:.2} (without {usual:.2}), at most {most}, {strong} pixels far off (without {few})"
                );
                println!("{what}");
                assert_ne!(card.px, none.px, "{what}: no print to be seen");
                if mean > usual + old[k * shots.len() + i] + 0.8 || strong > few + 2 {
                    wrong.push(what);
                }
            }
        }
    }
    b.dev.fine();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What a pattern costs on the card: ten figures 400 high in both levels of effects, plain and with each pattern,
/// the card waited for (run with --nocapture).
#[test]
#[ignore = "measures: needs a card and a quiet machine"]
fn avatar_pattern_cost() {
    let mut b = Bench::new(false);
    let spec = patterned("a", "hoodie", "jeans", "plain");
    let FileKey::Body(which) = spec.file else {
        panic!("a figure of ours")
    };
    let l = Loaded::body(which, &Stop::new()).expect("the figure");
    for (e, h) in [
        (Effects::Full, 400u32),
        (Effects::Light, 400),
        (Effects::Full, 1000),
    ] {
        b.gpu.set_effects(e);
        for kind in [
            "plain", "stripes", "hoops", "checks", "dots", "camo", "plain",
        ] {
            let spec = patterned("a", "hoodie", "jeans", kind);
            let play = standing(&l, &spec, 20.0);
            let w = Stage::default().size(View::Body, h).0;
            let ten: Vec<PlaceId> = (1..=10).map(PlaceId).collect();
            for p in &ten {
                b.until("ready", |g| match g.prepare(*p, &spec, View::Body, w, h) {
                    Ready::Yes => true,
                    Ready::Wait => false,
                    Ready::No => panic!("no"),
                });
            }
            let mut times: Vec<f64> = vec![];
            for _ in 0..45 {
                let t = Instant::now();
                for p in &ten {
                    assert!(b.gpu.draw(*p, &play));
                }
                b.gpu.flush();
                let _ = b.dev.d.poll(wgpu::PollType::wait_indefinitely());
                times.push(t.elapsed().as_secs_f64() * 1000.0);
            }
            times.drain(..5);
            times.sort_by(f64::total_cmp);
            assert_eq!(b.gpu.fault(), None, "{kind}");
            println!(
                "COST {e:?} h={h} {kind}: {:.3} ms for ten (median), {:.3} at best",
                times[times.len() / 2],
                times[0]
            );
            b.until("free", |g| {
                ten.iter().for_each(|p| g.free(*p));
                true
            });
        }
    }
    b.dev.fine();
}

/// What a figure has in its hand, on the card and on the CPU: every thing on both bodies, standing,
/// turned, close, and in clips that raise the arm or put the thing away; at both levels of effects.
#[test]
#[ignore = "needs a card"]
fn avatar_prop_on_the_card() {
    let mut b = Bench::new(false);
    let mut wrong = vec![];
    for (which, prop) in [
        ("a", "controller"),
        ("b", "controller"),
        ("a", "mug"),
        ("b", "mug"),
        ("a", "plush"),
        ("b", "plush"),
    ] {
        let mut look = lco_avatar::choices::Look(Default::default());
        for (k, v) in [("body", which), ("prop", prop), ("prop-color", "gold")] {
            look.0.insert(k.into(), v.into());
        }
        let spec = Spec::look(builtin::rows().clean(&look));
        let FileKey::Body(w) = spec.file else {
            panic!("one of ours")
        };
        let l = Loaded::body(w, &Stop::new()).expect("the figure");
        let d = spec.dress(&l);
        assert!(d.hold.is_some());
        for (effects, clip, at, view, h, turn) in [
            (Effects::Full, "", 0.0, View::Body, 700, 0.0),
            (Effects::Full, "", 0.0, View::Head, 256, 0.0),
            (Effects::Full, "", 0.0, View::Wide, 430, 60.0),
            (Effects::Full, "sit-down", 0.9, View::Body, 700, 0.0),
            (Effects::Full, "clap-m", 1.0, View::Body, 700, 0.0),
            (Effects::Light, "", 0.0, View::Body, 700, 0.0),
            (Effects::Light, "wave-m", 1.0, View::Body, 200, 20.0),
        ] {
            b.gpu.set_effects(effects);
            let fx = match effects {
                Effects::Full => Fx::FULL,
                Effects::Light => Fx::LIGHT,
            };
            let mut p = standing(&l, &spec, turn);
            let mut pose = l.stand_pose(&d);
            if !clip.is_empty() {
                let c = l.clips.iter().position(|c| c.name == clip);
                let c = c.expect("a clip");
                p.layers = vec![Layer {
                    clip: c,
                    at,
                    weight: 1.0,
                }];
                pose = l.moment(&d, Some(c), at);
            }
            let card = b.shot(&spec, view, h, &p);
            let want = Want {
                view,
                height: h,
                turn,
                threads: 2,
                fx,
                ..Want::default()
            };
            let cpu = still::draw_pose(&l, &d, &pose, &want, &Stop::new()).expect("a still");
            let (mean, ..) = differ_in(&card, &cpu, (0.0, 1.0), (0.0, 1.0));
            let is = format!("{which} {prop} {effects:?} {clip} {view:?} {h}: {mean:.2}");
            println!("{is}");
            if mean >= 3.0 {
                wrong.push(is);
            }
        }
    }
    b.dev.fine();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What the triangles of a dressed figure cost on the card, at Full: one figure at 1000 high and the
/// line-up of ten at the size it has on a screen of 1440, a light outfit against the heaviest one
/// that the form offers (run with --nocapture; the numbers stand at `LIMIT` in the pipeline's
/// check.py)
#[test]
#[ignore = "measures: needs a card and a quiet machine"]
fn avatar_dressed_cost() {
    let mut b = Bench::new(false);
    b.gpu.set_fx(Fx::FULL);
    let rows = builtin::rows();
    let dressed = |body: &str, on: &[(&str, &str)]| {
        let l = rows.with(&rows.usual(), "body", body).expect("a body");
        Spec::look(on.iter().fold(l, |l, (row, choice)| {
            rows.with(&l, row, choice).expect("a choice")
        }))
    };
    let light = [("hair", "buzz"), ("top", "tee"), ("shoes", "loafers")];
    let heavy = [
        ("hair", "braid"),
        ("top", "paneljacket"),
        ("bottom", "skirt"),
        ("shoes", "sandals"),
        ("scarf", "cape"),
        ("bag", "satchel"),
        ("glasses", "both"),
        ("prop", "plush"),
        ("marks", "beard-lines"),
        ("eyes", "bright"),
        ("brows", "arched"),
        ("mouth", "full"),
    ];
    // the bodies' heights of the line-up on a screen of 720, twice that on one of 1440, and the air
    // round a figure in its picture
    let ten = [372, 358, 326, 346, 326, 257, 236, 255, 257, 264]
        .map(|h| (h as f32 * 2.0 / Stage::default().fill) as u32);
    let time = |b: &mut Bench, on: &[(&str, &str)], sizes: &[u32], n: usize| {
        let all: Vec<_> = (sizes.iter().enumerate())
            .map(|(i, h)| {
                let spec = dressed(["a", "b"][i % 2], on);
                let FileKey::Body(which) = spec.file else {
                    panic!("a figure of ours")
                };
                let l = Loaded::body(which, &Stop::new()).expect("the figure");
                (PlaceId(i as u32 + 1), standing(&l, &spec, 20.0), spec, *h)
            })
            .collect();
        for (p, _, spec, h) in &all {
            let w = Stage::default().size(View::Body, *h).0;
            b.until("ready", |g| match g.prepare(*p, spec, View::Body, w, *h) {
                Ready::Yes => true,
                Ready::Wait => false,
                Ready::No => panic!("no"),
            });
        }
        let frames = |b: &mut Bench, n: usize| {
            let t = Instant::now();
            for _ in 0..n {
                for (p, play, ..) in &all {
                    assert!(b.gpu.draw(*p, play));
                }
                b.gpu.flush();
            }
            let _ = b.dev.d.poll(wgpu::PollType::wait_indefinitely());
            t.elapsed().as_secs_f64() * 1000.0 / n as f64
        };
        // the card wakes up first
        frames(b, n);
        let ms = frames(b, n);
        assert_eq!(b.gpu.fault(), None);
        for (p, ..) in &all {
            b.gpu.free(*p);
        }
        ms
    };
    for round in 0..4 {
        let one = [&light[..], &heavy].map(|on| time(&mut b, on, &[1000], 600));
        let all = [&light[..], &heavy].map(|on| time(&mut b, on, &ten, 200));
        println!(
            "COST {round}: one figure {:.3} -> {:.3} ms, the line-up {:.3} -> {:.3} ms",
            one[0], one[1], all[0], all[1]
        );
    }
    b.dev.fine();
}
