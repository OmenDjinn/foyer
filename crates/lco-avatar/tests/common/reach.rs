//! How far a figure reaches in its picture, worked out from its corners: exact, and quicker than
//! drawing it. The test of the frame and the example `fits` use it.
use lco_avatar::choices::Look;
use lco_avatar::figure::Dress;
use lco_avatar::loaded::Loaded;
use lco_avatar::look::{self, Stage, View};
use lco_avatar::pose::{Pose, Rig, sample, skin_one};

/// the widest and the tallest the form can make
pub const LARGEST: [(&str, &str); 3] = [("height", "tall"), ("width", "broad"), ("head", "large")];

#[derive(Clone, Debug, Default)]
pub struct Reach {
    pub clip: String,
    /// from the middle to the farther side, in heights of the picture, and when
    pub side: (f32, f32),
    /// from the lower border to the highest point
    pub top: (f32, f32),
}

/// One pose in pictures of several stages: from the middle to the farther side and from the lower
/// border to the highest point, in heights of the picture. `all`: with everything on that the form
/// can give.
pub fn one(l: &Loaded, d: &Dress, p: &Pose, stages: &[Stage], all: bool) -> Vec<(f32, f32)> {
    let m = &l.model;
    let vps: Vec<_> = stages
        .iter()
        .map(|s| look::camera(s, View::Body, m.height, 440, 1000).vp)
        .collect();
    let mut rig = Rig::new(m);
    let mut p = p.clone();
    d.shape(&mut p);
    rig.palette(m, &p, d.root(m, 0.0), d.head);
    let mut far = vec![(0.0f32, 0.0f32); stages.len()];
    for (k, part) in m.parts.iter().enumerate() {
        if !all && d.hidden[k] {
            continue;
        }
        for v in &part.verts {
            let at = skin_one(&rig.pal, v, v.pos).0.extend(1.0);
            for (far, vp) in far.iter_mut().zip(&vps) {
                let q = *vp * at;
                far.0 = far.0.max((q.x / q.w * 0.22).abs());
                far.1 = far.1.max(q.y / q.w * 0.5 + 0.5);
            }
        }
    }
    far
}

/// Of every clip, for each of the stages, with a look's sizes and everything on.
pub fn reach(l: &Loaded, look: &Look, stages: &[Stage], steps: f32) -> Vec<Vec<Reach>> {
    let d = Dress::new(&l.model, Some(look), lco_avatar::builtin::rows());
    let mut out = vec![vec![]; stages.len()];
    for c in &l.clips {
        let mut r = vec![Reach::default(); stages.len()];
        let n = (c.len * steps).ceil() as usize;
        for i in 0..=n {
            let t = c.len * i as f32 / n.max(1) as f32;
            let mut p = Pose::rest(&l.model);
            sample(c, t, &mut p);
            for (r, (x, y)) in r.iter_mut().zip(one(l, &d, &p, stages, true)) {
                if x > r.side.0 {
                    r.side = (x, t);
                }
                if y > r.top.0 {
                    r.top = (y, t);
                }
            }
        }
        for (out, mut r) in out.iter_mut().zip(r) {
            r.clip = c.name.clone();
            out.push(r);
        }
    }
    out
}
