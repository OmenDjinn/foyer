//! One picture on the CPU: a figure that stands, in a look, in a view.
use crate::choices::Look;
use crate::face::{self, Face};
use crate::figure::Dress;
use crate::loaded::{FileKey, Loaded};
use crate::look::{self, Fx, Stage, View};
use crate::pose::{Rig, Skinned, skin_cpu};
use crate::refused::{Refused, Stop};
use crate::{builtin, soft};

/// What a figure is, whoever shows it: a model, the choices on it, or only its outline.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Spec {
    pub file: FileKey,
    pub look: Option<Look>,
    pub outline: bool,
    /// degrees it stands turned by, to its left
    pub turn: i16,
    /// hundredths of a second into the clip it stands in
    pub phase: u16,
}

impl Spec {
    pub fn look(look: Look) -> Spec {
        Spec {
            file: FileKey::Body(builtin::body(Some(&look))),
            look: Some(look),
            outline: false,
            turn: 0,
            phase: 0,
        }
    }
    pub fn file(id: &str, stamp: u64) -> Spec {
        Spec {
            file: FileKey::User(id.to_string(), stamp),
            look: None,
            outline: false,
            turn: 0,
            phase: 0,
        }
    }
    /// nobody has chosen a figure yet
    pub fn nobody() -> Spec {
        Spec {
            file: FileKey::Body(builtin::body(None)),
            look: None,
            outline: true,
            turn: 0,
            phase: 0,
        }
    }
    pub fn dress(&self, l: &Loaded) -> Dress {
        let mut d = match (&self.file, self.outline) {
            (FileKey::User(..), _) => Dress::plain(&l.model),
            (_, true) => Dress::outline(&l.model, builtin::rows()),
            (_, false) => Dress::new(&l.model, self.look.as_ref(), builtin::rows()),
        };
        d.turn = self.turn as f32;
        d.phase = self.phase as f32 / 100.0;
        d
    }
}

/// RGBA, straight alpha.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Still {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

/// How a still is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Want<'a> {
    pub view: View,
    pub height: u32,
    /// degrees, to the figure's left
    pub turn: f32,
    pub stage: Stage,
    /// on top of the face the figure wears
    pub face: &'a [(&'a str, f32)],
    pub threads: usize,
    /// the level of effects: a still of a level looks like a live figure of it
    pub fx: Fx,
    /// where the eyes look, -1 to 1: to the figure's left, upwards (what the live figure's gaze
    /// does)
    pub gaze: (f32, f32),
}

impl Default for Want<'_> {
    fn default() -> Self {
        Want {
            view: View::Body,
            height: 700,
            turn: 0.0,
            stage: Stage::default(),
            face: &[],
            threads: 1,
            fx: Fx::FULL,
            gaze: (0.0, 0.0),
        }
    }
}

/// turns the figure by the view: "back" shows it from behind
pub fn turned(view: View, turn: f32) -> f32 {
    turn + if view == View::Back { 180.0 } else { 0.0 }
}

pub fn draw(l: &Loaded, d: &Dress, w: &Want, stop: &Stop) -> Result<Still, Refused> {
    draw_pose(l, d, &l.stand_pose(d), w, stop)
}

/// The same in any pose (`Loaded::stand_pose` is the standing one).
pub fn draw_pose(
    l: &Loaded,
    d: &Dress,
    p: &crate::pose::Pose,
    w: &Want,
    stop: &Stop,
) -> Result<Still, Refused> {
    let m = &l.model;
    let (pw, ph) = w.stage.size(w.view, w.height);
    let mut rig = Rig::new(m);
    let mut p = p.clone();
    d.shape(&mut p);
    // a still shows the chains hung by themselves for a second (what a live figure begins with), so
    // that it and the figure that moves look the same at rest
    crate::spring::Springs::new(m, d.swings(w.fx.sway)).apply(
        m,
        &mut p,
        d.turn + turned(w.view, w.turn),
        (rig.head_node(), d.head),
        0.0,
    );
    rig.palette(m, &p, d.root(m, turned(w.view, w.turn)), d.head);
    let f: Face = if d.outline {
        Face::default()
    } else {
        let mut on: Vec<(&str, f32)> = d.face.iter().map(|f| (f.as_str(), 1.0)).collect();
        on.extend(w.face);
        let mut f = face::face(m, &on);
        f.gaze = w.gaze;
        f
    };
    let mut sk: Skinned = vec![];
    skin_cpu(m, &rig.pal, &face::shape(m, &f), &d.hidden, &mut sk);
    let shot = look::shot_in(w.fx, &w.stage, w.view, m, &rig, d, pw, ph);
    let px = soft::draw(
        &soft::Job {
            m,
            mips: l.mips(stop)?,
            dress: d,
            sk: &sk,
            shot: &shot,
            face: &f,
            w: pw,
            h: ph,
            threads: w.threads,
        },
        stop,
    )?;
    Ok(Still { w: pw, h: ph, px })
}
