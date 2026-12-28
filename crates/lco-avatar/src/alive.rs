//! What a place keeps of a figure's attention: where the eyes are, the head that follows them, a
//! quick glance, a nod, the sinking of a head that dozes, and how it talks. The host calls `step`
//! once for each picture. Everything comes out of the seed, the clock of the place and what was
//! asked, so the same minutes give the same figure.
use crate::gaze::{self, Gaze};
use crate::plan;

/// seconds after which a figure that nobody has touched gets sleepy, and falls asleep
pub const SLEEPY_AT: f64 = 30.0;
pub const DOZE_AT: f64 = 60.0;
/// seconds between two notices that the user caused, for one place
pub const NOTICE_COOL: f64 = 1.5;
/// seconds that a notice of "talk" lasts
pub const TALK: f64 = 2.5;
/// seconds of the wow face when a figure is woken
pub const STARTLE: f64 = 0.8;
/// degrees that the head sinks when it dozes
const SINK: f32 = -10.0;
/// how far a jump of the eyes must go (of their whole travel) to bring a blink with it
const BIG_JUMP: f32 = 0.5;

fn ease(from: f32, to: f32, dt: f64, seconds: f64) -> f32 {
    from + (to - from) * (1.0 - (-dt.max(0.0) / seconds).exp()) as f32
}

/// What a picture needs of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    /// -1 to 1: to the figure's left, upwards
    pub eyes: (f32, f32),
    /// degrees of the head that it looks with by itself
    pub head: (f32, f32),
    /// degrees more upwards (nods and the sinking of the head)
    pub bow: f32,
    /// how shut the eyes are
    pub blink: f32,
    /// the speed of its own clock (breath): 1, less when it dozes
    pub pace: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Alive {
    pub gaze: Gaze,
    eyes: (f32, f32),
    head: (f32, f32),
    goal: (f32, f32),
    /// until when, and where the eyes go in a quick glance
    saccade: Option<(f64, (f32, f32))>,
    /// when the eyes made their last big jump
    jump: f64,
    /// since when, and how many degrees: a nod that goes down
    nod: Option<(f64, f32)>,
    sink: f32,
    /// the clip that runs sinks the head by itself (the doze clip): the sink of this file waits
    pub sunk: bool,
    pace: f32,
    /// the last notice that was taken
    pub notice_at: f64,
    /// notices taken so far: the seed of what each one does
    pub count: u64,
    /// since when, and how long the mouth speaks
    pub talk: Option<(f64, f64)>,
    /// when the figure last waved at an arrival
    pub waved: f64,
}

impl Alive {
    pub fn new() -> Alive {
        Alive {
            notice_at: f64::NEG_INFINITY,
            jump: f64::NEG_INFINITY,
            waved: f64::NEG_INFINITY,
            pace: 1.0,
            ..Alive::default()
        }
    }

    /// the speed of the place's own clock
    pub fn pace(&self) -> f32 {
        self.pace
    }

    /// A quick glance: the eyes go there at once and stay for `seconds`.
    pub fn glance(&mut self, now: f64, seconds: f64, eyes: (f32, f32)) {
        self.saccade = Some((now + seconds, eyes));
    }

    /// A nod of the head: `degrees` down and up again.
    pub fn bob(&mut self, now: f64, degrees: f32) {
        self.nod = Some((now, degrees));
    }

    /// The mouth for `seconds`, from now.
    pub fn speak(&mut self, now: f64, seconds: f64) {
        self.talk = Some((now, seconds.clamp(0.0, 60.0)));
    }

    /// Which mouth, if it speaks now.
    pub fn mouth(&self, seed: u64, now: f64) -> Option<&'static [&'static str]> {
        let (from, total) = self.talk?;
        plan::mouth(seed, now - from, total).map(|i| plan::VISEMES[i])
    }

    /// One picture on. `stick` is what the user's stick asks for (degrees, as `Host::look` has it),
    /// `glance` where the head looks by itself, `quiet` how long nobody has touched anything, `dozes`
    /// whether the figure sleeps, `dt` the seconds since the picture before, `time` the place's own
    /// clock and `now` the host's.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        seed: u64,
        time: f64,
        now: f64,
        dt: f64,
        stick: (f32, f32),
        glance: (f32, f32),
        quiet: f64,
        dozes: bool,
    ) -> Seen {
        if self.talk.is_some_and(|(from, total)| now - from >= total) {
            self.talk = None;
        }
        if self.nod.is_some_and(|(from, _)| now - from >= NOD) {
            self.nod = None;
        }
        let saccade = self.saccade.filter(|s| now < s.0);
        self.saccade = saccade;
        let staring = self.gaze.staring(now);
        // the eyes: the stick first, then a glance, then the target (with a look away now and
        // then), then what they do by themselves
        let goal = if stick != (0.0, 0.0) {
            (
                (stick.0 / 40.0).clamp(-1.0, 1.0),
                (stick.1 / 22.0).clamp(-1.0, 1.0),
            )
        } else if let Some((_, e)) = saccade {
            e
        } else if staring && !gaze::away(seed, time) {
            self.gaze.eyes()
        } else {
            gaze::idle(seed, time)
        };
        if (goal.0 - self.goal.0).hypot(goal.1 - self.goal.1) > BIG_JUMP {
            self.jump = time;
        }
        self.goal = goal;
        let quick = if saccade.is_some() { 0.03 } else { 0.06 };
        self.eyes = (
            ease(self.eyes.0, goal.0, dt, quick),
            ease(self.eyes.1, goal.1, dt, quick),
        );
        // the head goes a little way to the target, slower than the eyes
        let to = if staring && !gaze::away(seed, time) {
            self.gaze.head()
        } else {
            glance
        };
        self.head = (
            ease(self.head.0, to.0, dt, 0.2),
            ease(self.head.1, to.1, dt, 0.2),
        );
        self.sink = ease(
            self.sink,
            if dozes && !self.sunk { SINK } else { 0.0 },
            dt,
            2.0,
        );
        self.pace = ease(self.pace, if dozes { 0.6 } else { 1.0 }, dt, 3.0);
        let nod = self.nod.map_or(0.0, |(from, deg)| {
            -deg * ((now - from) / NOD * std::f64::consts::PI).sin() as f32
        });
        // a blink goes with a big jump of the eyes, a little after it
        let since = time - self.jump;
        let with = if (0.05..0.05 + BLINK_JUMP).contains(&since) {
            1.0
        } else {
            0.0
        };
        let sleepy = if dozes {
            1.0
        } else {
            ((quiet - SLEEPY_AT) / (DOZE_AT - SLEEPY_AT)).clamp(0.0, 1.0) as f32
        };
        Seen {
            eyes: self.eyes,
            head: self.head,
            bow: self.sink + nod,
            blink: plan::blinks(seed, time, sleepy).max(with),
            pace: self.pace,
        }
    }
}

/// seconds of one nod
/// seconds before a figure waves at an arrival again; in between it only looks up and smiles
pub const WAVE_EVERY: f64 = 120.0;
pub const NOD: f64 = 0.6;
/// seconds that the blink of a jump lasts
pub const BLINK_JUMP: f64 = 0.11;
