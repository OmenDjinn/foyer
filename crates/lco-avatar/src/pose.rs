//! From a clip and a time to a palette of joint matrices: sampling, cross-fade, and small
//! procedural layers on top.
use crate::held::{Bones, Held};
use crate::model::*;
use glam::{Mat4, Quat, Vec3};

#[derive(Clone)]
pub struct Pose {
    pub t: Vec<Vec3>,
    pub r: Vec<Quat>,
    pub s: Vec<Vec3>,
}

impl Pose {
    /// as the file has it, before any clip
    pub fn rest(m: &Model) -> Pose {
        Pose {
            t: m.nodes.iter().map(|n| n.t).collect(),
            r: m.nodes.iter().map(|n| n.r).collect(),
            s: m.nodes.iter().map(|n| n.s).collect(),
        }
    }
    pub fn copy_from(&mut self, o: &Pose) {
        self.t.copy_from_slice(&o.t);
        self.r.copy_from_slice(&o.r);
        self.s.copy_from_slice(&o.s);
    }
    /// moves this pose towards `o` by k, the short way round
    pub fn blend(&mut self, o: &Pose, k: f32) {
        for i in 0..self.t.len() {
            self.t[i] = self.t[i].lerp(o.t[i], k);
            self.s[i] = self.s[i].lerp(o.s[i], k);
            let b = if self.r[i].dot(o.r[i]) < 0.0 {
                -o.r[i]
            } else {
                o.r[i]
            };
            self.r[i] = (self.r[i] * (1.0 - k) + b * k).normalize();
        }
    }
}

/// the keys around a time and how far between them it lies
fn key(t: &[f32], x: f32) -> (usize, usize, f32) {
    let n = t.len();
    let hi = t.partition_point(|&k| k <= x);
    if hi == 0 {
        return (0, 0, 0.0);
    }
    if hi >= n {
        return (n - 1, n - 1, 0.0);
    }
    (hi - 1, hi, (x - t[hi - 1]) / (t[hi] - t[hi - 1]).max(1e-9))
}

pub fn sample(c: &Clip, time: f32, p: &mut Pose) {
    for ch in &c.channels {
        let (a, b, k) = key(&ch.times, time);
        let k = if ch.mode == Mode::Step { 0.0 } else { k };
        let cubic = ch.mode == Mode::Cubic;
        let (step, off) = if cubic { (3, 1) } else { (1, 0) };
        let dt = ch.times[b] - ch.times[a];
        let v3 = |v: &[Vec3]| {
            let (va, vb) = (v[a * step + off], v[b * step + off]);
            if cubic && a != b {
                let (k2, k3) = (k * k, k * k * k);
                va * (2.0 * k3 - 3.0 * k2 + 1.0)
                    + v[a * 3 + 2] * dt * (k3 - 2.0 * k2 + k)
                    + vb * (3.0 * k2 - 2.0 * k3)
                    + v[b * 3] * dt * (k3 - k2)
            } else {
                va.lerp(vb, k)
            }
        };
        match &ch.track {
            Track::T(v) => p.t[ch.node] = v3(v),
            Track::S(v) => p.s[ch.node] = v3(v),
            Track::R(v) => {
                let (qa, qb) = (v[a * step + off], v[b * step + off]);
                let q = if cubic && a != b {
                    let (k2, k3) = (k * k, k * k * k);
                    qa * (2.0 * k3 - 3.0 * k2 + 1.0)
                        + v[a * 3 + 2] * (dt * (k3 - 2.0 * k2 + k))
                        + qb * (3.0 * k2 - 2.0 * k3)
                        + v[b * 3] * (dt * (k3 - k2))
                } else {
                    let qb = if qa.dot(qb) < 0.0 { -qb } else { qb };
                    qa * (1.0 - k) + qb * k
                };
                // a file can place two opposite turns half a key apart: their middle is no turn at
                // all
                p.r[ch.node] = if q.is_finite() && q.length_squared() > 1e-12 {
                    q.normalize()
                } else {
                    qa
                };
            }
        }
    }
}

/// Small movements that need no keys. They multiply the pose at the end, so they never fight a
/// clip. All waves are sums of sines of the time, so the same time gives the same pose (no random
/// numbers, no state).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Layers {
    pub breath: f32,
    /// degrees: to the figure's left, upwards
    pub look: (f32, f32),
    /// lifted by a light
    pub held: Option<Held>,
    /// -1 to 1: where the eyes look, to the figure's left and upwards; the eye bones turn by it
    /// where the file says its eyes are bones
    pub eyes: (f32, f32),
}

/// The bones the layers turn, and the figure's palette. One for each picture that is drawn.
pub struct Rig {
    rest_world: Vec<Quat>,
    pub world: Vec<Mat4>,
    pub pal: Vec<[f32; 12]>,
    chest: usize,
    neck: usize,
    head: usize,
    shoulders: [usize; 2],
    /// the eye bones, where the file looks with them
    eyes: [usize; 2],
    bones: Bones,
    /// the turn of what a bone hangs on, at rest
    above: Vec<Quat>,
}

impl Rig {
    pub fn new(m: &Model) -> Rig {
        let mut w = vec![Quat::IDENTITY; m.nodes.len()];
        for &i in &m.order {
            let p = m.nodes[i].parent;
            w[i] = if p == NONE {
                m.nodes[i].r
            } else {
                w[p] * m.nodes[i].r
            };
        }
        let above = m.nodes.iter().map(|n| match n.parent {
            NONE => Quat::IDENTITY,
            p => w[p],
        });
        let above = above.collect();
        let h = |k: &str| m.human.get(k).copied().unwrap_or(NONE);
        let chest = if h("chest") != NONE {
            h("chest")
        } else {
            h("spine")
        };
        Rig {
            rest_world: w,
            world: vec![Mat4::IDENTITY; m.nodes.len()],
            pal: vec![[0.0; 12]; m.palette.len()],
            chest,
            neck: h("neck"),
            head: h("head"),
            shoulders: [h("leftShoulder"), h("rightShoulder")],
            eyes: if m.look_at == LookAt::Bone {
                [h("leftEye"), h("rightEye")]
            } else {
                [NONE; 2]
            },
            bones: Bones::new(m),
            above,
        }
    }

    /// turns a bone about an axis of the figure (x = its left, y = up, z = to the front), whatever
    /// its rest rotation is
    pub(crate) fn turn(&self, p: &mut Pose, i: usize, q: Quat) {
        if i != NONE {
            let w = self.rest_world[i];
            p.r[i] *= w.inverse() * q * w;
        }
    }

    pub(crate) fn rest_of(&self, i: usize) -> Quat {
        self.rest_world[i]
    }
    pub(crate) fn above(&self, i: usize) -> Quat {
        self.above[i]
    }

    pub fn layers(&self, m: &Model, p: &mut Pose, l: Layers, t: f64) {
        if let Some(h) = l.held {
            self.bones.pose(self, m, p, h);
        }
        if l.breath > 0.0 {
            let b = (t * std::f64::consts::TAU / 4.1).sin() as f32 * l.breath;
            let d = 0.5 + 0.5 * b;
            self.turn(
                p,
                self.chest,
                Quat::from_rotation_x((-0.8 * b).to_radians()),
            );
            self.turn(p, self.neck, Quat::from_rotation_x((0.5 * b).to_radians()));
            for (i, s) in self.shoulders.iter().zip([1.0f32, -1.0]) {
                self.turn(p, *i, Quat::from_rotation_z((s * 1.4 * d).to_radians()));
            }
        }
        if l.look != (0.0, 0.0) {
            let q = |k: f32| {
                Quat::from_rotation_y((l.look.0 * k).to_radians())
                    * Quat::from_rotation_x((-l.look.1 * k).to_radians())
            };
            // without a neck the head does all of it
            let k = if self.neck == NONE { 0.0 } else { 0.35 };
            self.turn(p, self.neck, q(k));
            self.turn(p, self.head, q(1.0 - k));
        }
        if l.eyes != (0.0, 0.0) {
            let (x, y) = (l.eyes.0.clamp(-1.0, 1.0), l.eyes.1.clamp(-1.0, 1.0));
            let q = Quat::from_rotation_y((x * crate::gaze::EYE_YAW).to_radians())
                * Quat::from_rotation_x((-y * crate::gaze::EYE_PITCH).to_radians());
            for i in self.eyes {
                self.turn(p, i, q);
            }
        }
    }

    /// the head bone: what the figure's head size scales
    pub fn head_node(&self) -> usize {
        self.head
    }

    /// `head`: the size of the head against the file's
    pub fn palette(&mut self, m: &Model, p: &Pose, root: Mat4, head: f32) {
        for &i in &m.order {
            let s = if i == self.head {
                p.s[i] * head
            } else {
                p.s[i]
            };
            let l = Mat4::from_scale_rotation_translation(s, p.r[i], p.t[i]);
            self.world[i] = if m.nodes[i].parent == NONE {
                root * l
            } else {
                self.world[m.nodes[i].parent] * l
            };
        }
        for (o, (n, ibm)) in self.pal.iter_mut().zip(&m.palette) {
            let x = (self.world[*n] * *ibm).transpose().to_cols_array();
            o.copy_from_slice(&x[..12]);
        }
    }

    /// where a bone is, in the picture's space
    pub fn at(&self, m: &Model, bone: &str) -> Option<Vec3> {
        m.human.get(bone).map(|&i| self.world[i].w_axis.truncate())
    }
}

#[inline(always)]
pub fn skin_one(pal: &[[f32; 12]], v: &Vert, pos: [f32; 3]) -> (Vec3, Vec3) {
    let mut a = [0.0f32; 12];
    for k in 0..4 {
        if v.weight[k] > 0 {
            let w = v.weight[k] as f32 / 65535.0;
            let j = &pal[v.joint[k] as usize];
            for c in 0..12 {
                a[c] += j[c] * w;
            }
        }
    }
    let (s, n) = (pos, v.nrm);
    (
        Vec3::new(
            a[0] * s[0] + a[1] * s[1] + a[2] * s[2] + a[3],
            a[4] * s[0] + a[5] * s[1] + a[6] * s[2] + a[7],
            a[8] * s[0] + a[9] * s[1] + a[10] * s[2] + a[11],
        ),
        Vec3::new(
            a[0] * n[0] + a[1] * n[1] + a[2] * n[2],
            a[4] * n[0] + a[5] * n[1] + a[6] * n[2],
            a[8] * n[0] + a[9] * n[1] + a[10] * n[2],
        ),
    )
}

/// Places and normals of every part, skinned on the CPU: for the stills and for measuring.
pub type Skinned = Vec<Vec<(Vec3, Vec3)>>;

/// `shaped`: places of a part with a face on it (see `face::shape`); `hidden` parts stay empty
pub fn skin_cpu(
    m: &Model,
    pal: &[[f32; 12]],
    shaped: &[Option<Vec<[f32; 3]>>],
    hidden: &[bool],
    out: &mut Skinned,
) {
    out.resize_with(m.parts.len(), Vec::new);
    for (k, (p, o)) in m.parts.iter().zip(out.iter_mut()).enumerate() {
        o.clear();
        if hidden.get(k).copied().unwrap_or(false) {
            continue;
        }
        let mo = shaped.get(k).and_then(|s| s.as_ref());
        o.extend(
            p.verts
                .iter()
                .enumerate()
                .map(|(i, v)| skin_one(pal, v, mo.map(|x| x[i]).unwrap_or(v.pos))),
        );
    }
}
