//! One figure that moves: what a `Play` of the host comes to as joints and a face. No card in it,
//! so the tests and the CPU path can ask for the same picture that the card draws.
use crate::cover;
use crate::face::{self, Face};
use crate::figure::Dress;
use crate::hold::mix;
use crate::host::{FACES, Play};
use crate::loaded::{FileKey, Loaded};
use crate::look::{self, Shot, Stage, View};
use crate::model::{Act, Clip, LookAt, Model};
use crate::plan::{self, Lid};
use crate::pose::{Layers, Pose, Rig, sample};
use crate::spring::Springs;
use crate::still::turned;

/// Places a face may move while the figure is live (the CPU moves them, on the thread that draws,
/// in every picture of a blink). A file of a person has 5,000 to 20,000; one with more keeps its
/// own face while it moves.
pub const SHAPED: usize = 120_000;

/// steps that the travel of the eyes is cut into: the face is made again only when one is crossed
pub const GAZE_STEPS: f32 = 24.0;

pub struct Live {
    rest: Pose,
    stand: Pose,
    pose: Pose,
    other: Pose,
    pub rig: Rig,
    /// hair, skirt and scarf that swing
    springs: Springs,
    pub face: Face,
    /// the one it wears while nothing else is asked of it
    usual: Option<String>,
    worn: Worn,
    fresh: bool,
    shapes: bool,
    foreign: bool,
    count: usize,
    /// the eyes move with a look: our own irises, or look-left and the like in a file
    eyes: bool,
}

/// What the face is made of in one picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Worn {
    /// the one that was asked for; without it: the usual one, and on it
    asked: Option<&'static str>,
    /// what the clip does, as bits: which of the things its file lists
    acts: (usize, u64),
    blink: f32,
    /// where the eyes look, in 24ths of their travel
    gaze: (i8, i8),
}

/// what is another one than in the picture before
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Changed {
    Pose,
    /// the face too: materials, and shapes if the figure has any
    Face,
    /// nothing that may be drawn
    Unfit,
}

impl Live {
    pub fn new(l: &Loaded, d: &Dress) -> Live {
        Live::new_in(l, d, true)
    }

    /// `sway`: do hair, skirts and scarves swing (`Fx::sway`); if not they stay as the pose has
    /// them, but for what hangs free of the body
    pub fn new_in(l: &Loaded, d: &Dress, sway: bool) -> Live {
        let rest = Pose::rest(&l.model);
        Live {
            stand: l.stand_clip(d), // what it holds is put on at the end, over the mix
            pose: rest.clone(),
            other: rest.clone(),
            rest,
            rig: Rig::new(&l.model),
            springs: Springs::new(&l.model, d.swings(sway)),
            face: Face::default(),
            usual: d.face.clone().filter(|f| l.model.exprs.contains_key(f)),
            worn: Worn::default(),
            fresh: true,
            shapes: l.moves <= SHAPED,
            foreign: matches!(l.key, FileKey::User(..)),
            count: 0,
            eyes: l.model.look_at == LookAt::Expression
                || l.model.mats.iter().any(|x| crate::face::iris(&x.name)),
        }
    }

    /// Poses the figure: clips and their cross-fades, coming to rest, breath, the look, the turn,
    /// the face.
    pub fn play(&mut self, l: &Loaded, d: &Dress, view: View, play: &Play) -> Changed {
        let m = &l.model;
        self.pose.copy_from(&self.rest);
        // how much of the hold there is, mixed like the clips
        let of = |c: &Clip, at: f32| d.hold.as_ref().map_or([0.0; 4], |h| h.at(c, at));
        let mut hold = d.hold.as_ref().map_or([0.0; 4], |h| h.usual);
        for (i, y) in play.layers.iter().enumerate() {
            let Some(c) = l.clips.get(y.clip) else {
                continue;
            };
            if i == 0 || y.weight >= 1.0 {
                self.pose.copy_from(&self.rest);
                sample(c, y.at, &mut self.pose);
                hold = of(c, y.at);
            } else if y.weight > 0.0 {
                self.other.copy_from(&self.rest);
                sample(c, y.at, &mut self.other);
                self.pose.blend(&self.other, y.weight);
                hold = mix(hold, of(c, y.at), y.weight);
            }
        }
        if play.rest > 0.0 {
            self.pose.blend(&self.stand, play.rest.min(1.0));
            if let (Some(c), at) = l.stand_at(d) {
                hold = mix(hold, of(&l.clips[c], at), play.rest.min(1.0));
            }
        }
        if let Some(h) = &d.hold {
            h.pose(&mut self.pose, hold);
        }
        // a figure of the user's own keeps to clips: wide poses may show what is under its clothes
        let held = play.held.filter(|_| !self.foreign);
        let mut small = Layers {
            breath: play.breath,
            look: play.look,
            held,
            eyes: play.eyes,
        };
        if let (Some(h), Some(_)) = (&d.hold, held) {
            // the lift by itself: breath still moves the arm that keeps its hold
            let lift = Layers {
                held: small.held.take(),
                ..Layers::default()
            };
            self.other.copy_from(&self.pose);
            self.rig.layers(m, &mut self.pose, lift, play.time);
            h.keep(&mut self.pose, &self.other, hold);
        }
        self.rig.layers(m, &mut self.pose, small, play.time);
        d.shape(&mut self.pose);
        let turn = play.turn - d.turn * (1.0 - play.own);
        // last, so that the card and the CPU get the same bones
        let head = (self.rig.head_node(), d.head);
        self.springs.apply(
            m,
            &mut self.pose,
            d.turn + turned(view, turn),
            head,
            play.time,
        );
        self.rig
            .palette(m, &self.pose, d.root(m, turned(view, turn)), d.head);
        self.count += 1;
        if self.foreign && !cover::fits(m, &self.rig.pal, &d.hidden, self.count.wrapping_mul(7919))
        {
            return Changed::Unfit;
        }
        let mut want = Worn::default();
        if !d.outline {
            want.asked = play.face.iter().copied().find(|f| m.exprs.contains_key(*f));
            if want.asked.is_none() {
                want.acts = acts(l, play);
            }
            // a blink goes on under a face that leaves the eyes alone (a mouth, a brow); one that
            // has them (sleep, wink, wow) keeps them
            if m.exprs.contains_key("blink")
                && want.asked.is_none_or(|f| !crate::face::owns_eyes(m, f))
            {
                want.blink = play.blink;
            }
            if self.eyes {
                let q = |v: f32| (v.clamp(-1.0, 1.0) * GAZE_STEPS).round() as i8;
                want.gaze = (q(play.eyes.0), q(play.eyes.1));
            }
        }
        if want == self.worn && !self.fresh {
            return Changed::Pose;
        }
        let mut on: Vec<(&str, f32)> = vec![];
        match want.asked {
            Some(f) => on.push((f, 1.0)),
            // where several want the eyes, the later one has them: a blink shuts them
            None if !d.outline => {
                on.extend(self.usual.as_deref().map(|f| (f, 1.0)));
                let list = l.clips.get(want.acts.0).map_or(&[][..], |c| &c.acts);
                let now = list.iter().enumerate();
                on.extend(
                    now.filter(|(i, _)| want.acts.1 >> i & 1 == 1)
                        .filter_map(|(_, a)| Some((known(m, &a.face)?, 1.0))),
                );
            }
            None => {}
        }
        if !d.outline {
            on.extend(self.looks(m, want.gaze));
            on.extend(lids(m, want.blink));
        }
        self.face = face::face(m, &on);
        self.face.gaze = (
            want.gaze.0 as f32 / GAZE_STEPS,
            want.gaze.1 as f32 / GAZE_STEPS,
        );
        if !self.shapes {
            self.face.shapes.clear();
        }
        self.worn = want;
        self.fresh = false;
        Changed::Face
    }

    /// the look-left, right, up and down expressions of a file whose eyes are expressions
    fn looks(&self, m: &Model, g: (i8, i8)) -> Vec<(&'static str, f32)> {
        if m.look_at != LookAt::Expression {
            return vec![];
        }
        let w = |v: i8| (v as f32 / GAZE_STEPS).abs();
        vec![
            (if g.0 >= 0 { "lookLeft" } else { "lookRight" }, w(g.0)),
            (if g.1 >= 0 { "lookUp" } else { "lookDown" }, w(g.1)),
        ]
    }

    /// The numbers of a picture of what was played last.
    pub fn shot(
        &self,
        l: &Loaded,
        d: &Dress,
        view: View,
        stage: &Stage,
        play: &Play,
        size: (u32, u32),
    ) -> Shot {
        self.shot_in(look::Fx::FULL, l, d, view, stage, play, size)
    }

    /// The same at a level of effects.
    #[allow(clippy::too_many_arguments)]
    pub fn shot_in(
        &self,
        fx: look::Fx,
        l: &Loaded,
        d: &Dress,
        view: View,
        stage: &Stage,
        play: &Play,
        size: (u32, u32),
    ) -> Shot {
        let stage = stage.floor(play.floor);
        look::shot_in(fx, &stage, view, &l.model, &self.rig, d, size.0, size.1)
    }
}

/// Which of the things its clip lists the face does now: the clip that has come in last, and not
/// any more when the figure comes to rest.
fn acts(l: &Loaded, play: &Play) -> (usize, u64) {
    let Some(y) = play.layers.last().filter(|_| play.rest < 0.5) else {
        return (0, 0);
    };
    let list = l.clips.get(y.clip).map_or(&[][..], |c| &c.acts);
    let on = |a: &Act| a.from <= y.at && y.at < a.to;
    let bits = list.iter().take(64).enumerate();
    let bits = bits.fold(0, |b, (i, a)| b | (on(a) as u64) << i);
    (if bits == 0 { 0 } else { y.clip }, bits)
}

/// The expression of the lids: a blink steps through half, low and shut where the file has them,
/// and it shuts at once where it does not; a sleepy rest is left out there.
fn lids(m: &Model, v: f32) -> Vec<(&'static str, f32)> {
    let (lid, rest) = plan::lid(v);
    let has = |n: &str| m.exprs.contains_key(n);
    let name = match lid {
        Lid::Open => return vec![("blink", 0.0)],
        Lid::Shut => "blink",
        Lid::Low if has("low") => "low",
        Lid::Low | Lid::Half if has("half") => "half",
        _ if rest => return vec![("blink", 0.0)],
        _ => "blink",
    };
    vec![(name, 1.0)]
}

/// A face by the name that clips have for it: the file's own, or what other files call it.
fn known<'a>(m: &Model, face: &'a str) -> Option<&'a str> {
    if m.exprs.contains_key(face) {
        return Some(face);
    }
    let (_, names) = FACES.iter().find(|f| f.0 == face)?;
    names.iter().copied().find(|n| m.exprs.contains_key(*n))
}
