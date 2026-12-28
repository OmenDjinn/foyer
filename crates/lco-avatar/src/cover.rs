//! How much surface a figure has. A file may hold two hundred thousand triangles, each as large as
//! the whole figure: it is inside every other limit and would keep a card busy for seconds and the
//! CPU path for hours. So the surface is measured at rest and all through its clips, and a figure
//! from outside is watched while it is live (a clip can blow up between two looks).
use crate::limits;
use crate::model::*;
use crate::pose::{Pose, Rig, sample, skin_one};
use crate::refused::{Refused, Stop};
use glam::{Mat4, Vec3};

/// triangles looked at in one pose of a clip
const PROBES: usize = 1024;
/// poses looked at in a whole file
const POSES: usize = 4000;
/// looks a second into a clip
pub const RATE: f32 = 4.0;
/// what a clip or a live pose may have more than the figure at rest
const SLACK: f32 = 1.5;

/// Surface in square units: every `stride`-th triangle, beginning at `from`, times the stride. Not
/// finite if a place is not.
fn area(m: &Model, pal: &[[f32; 12]], hidden: Option<&[bool]>, stride: usize, from: usize) -> f32 {
    let mut sum = 0.0f64;
    let mut next = from % stride;
    for (k, p) in m.parts.iter().enumerate() {
        let n = p.idx.len() / 3;
        if hidden.is_some_and(|h| h.get(k).copied().unwrap_or(false)) {
            continue;
        }
        while next < n {
            let t = &p.idx[next * 3..next * 3 + 3];
            let q = [0, 1, 2].map(|i| {
                let v = &p.verts[t[i] as usize];
                skin_one(pal, v, v.pos).0
            });
            sum += (q[1] - q[0]).cross(q[2] - q[0]).length() as f64 * 0.5;
            next += stride;
        }
        next -= n;
    }
    (sum * stride as f64) as f32
}

/// The same in figure heights squared, from at most `most` triangles.
pub fn estimate(
    m: &Model,
    pal: &[[f32; 12]],
    hidden: Option<&[bool]>,
    most: usize,
    from: usize,
) -> f32 {
    let drawn: usize = m
        .parts
        .iter()
        .enumerate()
        .filter(|(k, _)| !hidden.is_some_and(|h| h.get(*k).copied().unwrap_or(false)))
        .map(|(_, p)| p.idx.len() / 3)
        .sum();
    area(m, pal, hidden, drawn.div_ceil(most.max(1)).max(1), from) / (m.height * m.height)
}

/// Is a live pose fit to be drawn? 128 triangles a picture, others in each (about 10 us). `from`
/// counts the pictures.
pub fn fits(m: &Model, pal: &[[f32; 12]], hidden: &[bool], from: usize) -> bool {
    let a = estimate(m, pal, Some(hidden), 128, from);
    // few probes: one large triangle of a small part may be counted often, so only what is far over
    // the limit counts
    a.is_finite() && a <= limits::COVER * 3.0
}

pub fn check(m: &Model, stop: &Stop) -> Result<(), Refused> {
    let mut rig = Rig::new(m);
    let rest = Pose::rest(m);
    rig.palette(m, &rest, m.root, 1.0);
    let a = estimate(m, &rig.pal, None, usize::MAX, 0);
    if !a.is_finite() {
        return Err(Refused::Numbers);
    }
    if a > limits::COVER {
        return Err(Refused::Cover);
    }
    let total: f32 = m.clips.iter().map(|c| (c.len * RATE).ceil() + 1.0).sum();
    let thin = (total / POSES as f32).max(1.0);
    let mut p = rest.clone();
    let mut k = 0;
    for c in &m.clips {
        let n = (((c.len * RATE).ceil() + 1.0) / thin).ceil().max(1.0) as usize;
        for i in 0..n {
            stop.ok()?;
            p.copy_from(&rest);
            sample(
                c,
                if n > 1 {
                    c.len * i as f32 / (n - 1) as f32
                } else {
                    0.0
                },
                &mut p,
            );
            rig.palette(m, &p, m.root, 1.0);
            let a = estimate(m, &rig.pal, None, PROBES, k);
            if !a.is_finite() {
                return Err(Refused::ClipKeys);
            }
            if a > limits::COVER * SLACK {
                return Err(Refused::Cover);
            }
            k += 1;
        }
    }
    Ok(())
}

/// the same for clips that were made for another figure and are played on this one
pub fn check_clips(m: &Model, clips: &[Clip], stop: &Stop) -> Result<(), Refused> {
    let mut rig = Rig::new(m);
    let rest = Pose::rest(m);
    let mut p = rest.clone();
    for (k, c) in clips.iter().enumerate() {
        for i in 0..=(c.len * RATE).ceil() as usize {
            stop.ok()?;
            p.copy_from(&rest);
            sample(c, i as f32 / RATE, &mut p);
            rig.palette(m, &p, m.root, 1.0);
            let a = estimate(m, &rig.pal, None, PROBES, k + i);
            if !(a.is_finite() && a <= limits::COVER * SLACK) {
                return Err(Refused::Cover);
            }
        }
    }
    Ok(())
}

/// for the tests and the notes: what a figure really has at rest
pub fn at_rest(m: &Model) -> f32 {
    let mut rig = Rig::new(m);
    rig.palette(m, &Pose::rest(m), m.root, 1.0);
    estimate(m, &rig.pal, None, usize::MAX, 0)
}

/// box of all vertices that a triangle uses, in the space of `root`
pub fn bounds(m: &Model, pal: &[[f32; 12]], keep: impl Fn(&Part) -> bool) -> Option<(Vec3, Vec3)> {
    let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for p in m.parts.iter().filter(|p| keep(p)) {
        let mut on = vec![false; p.verts.len()];
        p.idx.iter().for_each(|&i| on[i as usize] = true);
        for v in p.verts.iter().zip(on).filter(|(_, on)| *on).map(|(v, _)| v) {
            let q = skin_one(pal, v, v.pos).0;
            if !q.is_finite() {
                return None;
            }
            lo = lo.min(q);
            hi = hi.max(q);
        }
    }
    (lo.is_finite() && hi.is_finite()).then_some((lo, hi))
}

/// a rig in the file's own rest pose, before the figure is put on its feet
pub fn rest_palette(m: &Model) -> Vec<[f32; 12]> {
    let mut rig = Rig::new(m);
    rig.palette(m, &Pose::rest(m), Mat4::IDENTITY, 1.0);
    rig.pal
}
