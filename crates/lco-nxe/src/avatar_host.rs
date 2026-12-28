//! The figures of the app: ties `lco_avatar::bridge::Bridge`, which knows no Slint, to Slint. Every
//! rule (what is drawn when, what is kept, whose figure it is) is in the crate; here are a clock, a
//! timer, the notifier and the names of `Avatar`'s properties and callbacks.
//!
//! Everything is called on the thread of the windows. Two rules keep it whole:
//! * the bridge is never borrowed while a property is set (Slint may call `frame_of` from there);
//! * `frame_of` and the notifier set no property: they are called while Slint draws.
use lco_avatar::bridge::{Bridge, Canvas, Said, Todo};
use lco_avatar::cast::{Chose, Entry};
use lco_avatar::folder::Folder;
use lco_avatar::gpu::Gpu;
use lco_avatar::host::{Asker, Gate, Pace, Say};
use lco_avatar::look::{Effects, Stage};
use lco_avatar::still::Still;
use slint::wgpu_30::wgpu;
use slint_interpreter::{Struct, Value};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Pictures as Slint has them.
pub struct SlintCanvas {
    none: slint::Image,
}

impl Default for SlintCanvas {
    fn default() -> Self {
        SlintCanvas {
            none: slint::Image::from_rgba8(slint::SharedPixelBuffer::new(1, 1)),
        }
    }
}

impl Canvas<wgpu::Texture> for SlintCanvas {
    type Image = slint::Image;
    fn none(&self) -> slint::Image {
        self.none.clone()
    }
    fn still(&self, s: &Still) -> slint::Image {
        slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(&s.px, s.w, s.h))
    }
    fn live(&self, p: &wgpu::Texture) -> slint::Image {
        slint::Image::try_from(p.clone()).unwrap_or_else(|_| self.none())
    }
}

thread_local! {
    /// The worker's thread wakes the window's: what it posts can carry nothing of this thread, so the
    /// host is found here.
    static HOST: RefCell<Weak<AvatarHost>> = const { RefCell::new(Weak::new()) };
}

pub struct AvatarHost {
    b: RefCell<Bridge<Gpu, SlintCanvas>>,
    timer: slint::Timer,
    /// is a `settle` on its way already (see `drawn`)
    later: Cell<bool>,
    t0: Instant,
    /// the instance that the window shows now
    shown: Cell<Asker>,
    /// properties, toasts, the portrait: the hub's
    out: Box<dyn Fn(Todo)>,
}

impl AvatarHost {
    /// `avatars` is the folder of the user's own files. `out` is called with what is new, never while
    /// anything is borrowed here.
    pub fn new(avatars: std::path::PathBuf, out: Box<dyn Fn(Todo)>) -> Rc<AvatarHost> {
        // (there may be no event loop yet, or none any more: the timer sees to the answer then)
        let wake = Arc::new(|| {
            let _ = slint::invoke_from_event_loop(|| {
                if let Some(h) = HOST.with_borrow(Weak::upgrade) {
                    h.with(|b, now| b.wake(now));
                }
            });
        });
        let h = Rc::new(AvatarHost {
            b: RefCell::new(Bridge::new(
                Folder::new(avatars),
                SlintCanvas::default(),
                wake,
            )),
            timer: slint::Timer::default(),
            later: Cell::new(false),
            t0: Instant::now(),
            shown: Cell::new(Asker::Window(0)),
            out,
        });
        HOST.set(Rc::downgrade(&h));
        h.settle();
        h
    }

    fn now(&self) -> f64 {
        self.t0.elapsed().as_secs_f64()
    }

    /// Any call into the bridge but `frame_of` and the notifier's, and what comes of it.
    pub fn with<T>(self: &Rc<Self>, f: impl FnOnce(&mut Bridge<Gpu, SlintCanvas>, f64) -> T) -> T {
        let t = f(&mut self.b.borrow_mut(), self.now());
        self.settle();
        t
    }

    fn settle(self: &Rc<Self>) {
        let t = self.b.borrow_mut().todo();
        match t.timer {
            Some(Pace::Off) => self.timer.stop(),
            Some(Pace::Every(s)) => self.start(slint::TimerMode::Repeated, s),
            Some(Pace::Once(s)) => self.start(slint::TimerMode::SingleShot, s),
            None => {}
        }
        if t != Todo::default() {
            (self.out)(t);
        }
    }

    fn start(self: &Rc<Self>, mode: slint::TimerMode, s: f64) {
        let me = Rc::downgrade(self);
        self.timer.start(mode, Duration::from_secs_f64(s), move || {
            if let Some(h) = me.upgrade() {
                h.with(|b, now| b.timer(now));
            }
        });
    }

    /// `settle`, but not now: Slint is drawing, or works out a binding.
    fn settle_later(self: &Rc<Self>) {
        if !self.later.replace(true) {
            let me = Rc::downgrade(self);
            slint::Timer::single_shot(Duration::ZERO, move || {
                if let Some(h) = me.upgrade() {
                    h.later.set(false);
                    h.settle();
                }
            });
        }
    }

    /// The rendering notifier of the window (`ThemeHost::set_draw_hook`).
    pub fn drawn(self: &Rc<Self>, state: &slint::RenderingState, api: &slint::GraphicsAPI<'_>) {
        match state {
            slint::RenderingState::RenderingSetup | slint::RenderingState::BeforeRendering => {
                let wanted = self.b.borrow().wants_card();
                if wanted
                    && let slint::GraphicsAPI::WGPU30 { device, queue, .. } = api
                    && Gpu::fits(device)
                {
                    self.b_mut(|b, now| {
                        let card =
                            Gpu::new(device.clone(), queue.clone(), b.worker().clone(), b.stage());
                        b.set_card(Some(card), now);
                    });
                }
                if matches!(state, slint::RenderingState::BeforeRendering) {
                    self.before();
                }
            }
            slint::RenderingState::AfterRendering => self.after(),
            slint::RenderingState::RenderingTeardown => self.b_mut(|b, now| b.set_card(None, now)),
            _ => {}
        }
        self.settle_later();
    }

    fn b_mut(&self, f: impl FnOnce(&mut Bridge<Gpu, SlintCanvas>, f64)) {
        f(&mut self.b.borrow_mut(), self.now());
    }
    /// the two halves of a frame, without a card (the tests have no notifier)
    pub fn before(&self) {
        let who = self.shown.get();
        self.b_mut(|b, now| b.before(who, now));
    }
    pub fn after(&self) {
        let who = self.shown.get();
        self.b_mut(|b, now| b.after(who, now));
    }

    /// the instance that the window shows from now on
    pub fn show(&self, who: Asker) {
        self.shown.set(who);
    }

    /// `Avatar.frame-of(place, figure, view, height)`: Slint calls it while it works out a binding.
    pub fn frame_of(&self, who: Asker, a: &[Value]) -> Value {
        let text = |k: usize| match a.get(k) {
            Some(Value::String(s)) => s.as_str(),
            _ => "",
        };
        let h = match a.get(3) {
            Some(Value::Number(n)) => *n as f32,
            _ => f32::NAN,
        };
        // (one see-through frame is better than a panic)
        Value::Image(match self.b.try_borrow_mut() {
            Ok(mut b) => b.frame_of(who, text(0), text(1), text(2), h, self.now()),
            Err(_) => slint::Image::default(),
        })
    }

    /// The other callbacks of `Avatar`, as a theme's instance calls them. What a theme sends is
    /// looked at here for its kinds only: a wrong one does nothing.
    pub fn called(self: &Rc<Self>, who: Asker, name: &str, a: &[Value]) -> Asked {
        match (name, a) {
            ("react", [Value::String(place), Value::String(what)]) => {
                self.with(|b, now| b.react(who, place, what, now))
            }
            ("turn", [Value::String(place), Value::Number(by)]) => {
                self.with(|b, now| b.turn(who, place, *by as f32, now))
            }
            ("look", [Value::String(place), Value::Number(x), Value::Number(y)]) => {
                self.with(|b, now| b.look(who, place, *x as f32, *y as f32, now))
            }
            ("notice", [Value::String(place), Value::String(what)]) => {
                self.with(|b, now| {
                    let took = b.notice(who, place, what, now);
                    tracing::debug!("Avatar.notice {place} {what}: {took}");
                });
            }
            (
                "gaze",
                [
                    Value::String(place),
                    Value::Number(x),
                    Value::Number(y),
                    Value::Bool(on),
                ],
            ) => self.with(|b, now| b.gaze(who, place, *x as f32, *y as f32, *on, now)),
            ("choose", [Value::String(id)]) => match self.with(|b, now| b.choose(id, now)) {
                Chose::Ask => return Asked::MayReplace,
                _ => return Asked::Nothing,
            },
            ("more-presets", _) => {
                self.with(|b, now| b.more(now));
            }
            _ => {}
        }
        Asked::Nothing
    }

    /// the answer to `Asked::MayReplace`
    pub fn answer(self: &Rc<Self>, yes: bool) {
        self.with(|b, now| b.with_cast(now, |c| c.answer(yes)));
    }

    /// `Hub::note_accept`: the user has pressed something
    pub fn press(&self) {
        self.b_mut(|b, now| b.press(now));
    }

    /// `Themes.open-user-folder`: the folder, made if it is not there, and only after a press.
    pub fn may_open_folder(&self) -> Option<std::path::PathBuf> {
        let now = self.now();
        let mut b = self.b.borrow_mut();
        if !b.may(now) {
            return None;
        }
        let f = b.worker().folder();
        f.make().then(|| f.dir().to_path_buf())
    }

    /// The setting "Figure", `Motion.reduced`, and the causes of the idle clock.
    pub fn gates(self: &Rc<Self>, on: bool, reduced: bool, awake: bool, game: bool) {
        self.with(|b, now| {
            b.gate(Gate::Enabled, on, now);
            b.gate(Gate::Motion, !reduced, now);
            b.gate(Gate::Awake, awake, now);
            b.gate(Gate::NoGame, !game, now);
        });
    }
    /// Settings' "Avatar effects" and "Avatar animation" (`avatar-effects`, `avatar-rate`): the level the
    /// figures are drawn at, and how many pictures a second the smaller ones get (15 or 30). Told at the
    /// start, before a figure is drawn, and whenever one of the two rows changes. A card that comes later
    /// hears the level from the bridge.
    pub fn tune(self: &Rc<Self>, effects: Effects, rate: u32) {
        self.with(|b, now| {
            b.set_effects(effects, now);
            b.set_rate(rate, now);
        });
    }
    /// what the figures go by now
    pub fn tuned(&self) -> (Effects, u32) {
        let b = self.b.borrow();
        (b.effects(), b.rate())
    }
    /// before the gates are told
    pub fn game_starts(self: &Rc<Self>) {
        self.with(|b, now| b.say(Say::GameStarts, now));
    }
    pub fn back_from_a_long_game(self: &Rc<Self>) {
        self.with(|b, now| b.say(Say::BackFromLongGame, now));
    }

    /// `[avatar]` of the theme's manifest; gives what there is of it after clamping.
    pub fn set_stage(self: &Rc<Self>, s: Stage) -> Stage {
        self.with(|b, now| {
            b.set_stage(s, now);
            b.stage()
        })
    }

    /// `Profile.picture`, when `Todo::portrait` said that there is another one
    pub fn portrait(&self) -> Option<slint::Image> {
        self.b.borrow_mut().portrait(256.0, self.now())
    }
}

/// What the app has to do after a call of a theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Asked {
    Nothing,
    /// the box "Replace your figure?", then `AvatarHost::answer`
    MayReplace,
}

/// What `Todo` means for the properties of `Avatar`: `set` is `ApiHost`'s.
pub fn push(t: &Todo, stage: &Stage, set: &mut dyn FnMut(&str, Value)) {
    if let Some(Said {
        available,
        live,
        revision,
        source,
        name,
        credit,
    }) = &t.said
    {
        set("source", Value::String((*source).into()));
        set("name", Value::String(name.into()));
        set("credit", Value::String(credit.into()));
        set("aspect", Value::Number(stage.aspect as f64));
        set("feet", Value::Number((1.0 - stage.feet) as f64));
        set("fill", Value::Number(stage.fill as f64));
        set("available", Value::Bool(*available));
        set("live", Value::Bool(*live));
        set("revision", Value::Number(*revision as f64));
    }
    if let Some((presets, own)) = &t.lists {
        set("presets", list(presets));
        set("own", list(own));
    }
    // last: every picture that is shown is asked for anew
    if let Some(n) = t.tick {
        set("tick", Value::Number(n as f64));
    }
}

/// `[AvatarPreset]`
pub fn list(v: &[Entry]) -> Value {
    let rows: Vec<Value> = v
        .iter()
        .enumerate()
        .map(|(i, e)| {
            Value::Struct(Struct::from_iter([
                ("id".to_string(), Value::String((&e.id).into())),
                ("label".to_string(), Value::String((&e.label).into())),
                (
                    "tone".to_string(),
                    Value::String(lco_core::ui_words::preset_tone(i).into()),
                ),
            ]))
        })
        .collect();
    Value::Model(slint::ModelRc::new(slint::VecModel::from(rows)))
}
