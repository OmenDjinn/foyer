//! From a clip and a time to a palette of joint matrices: sampling, cross-fade, small procedural layers on top, and playing the
//! clips of one figure on another one.
use crate::import::*;
use glam::{Mat4, Quat, Vec3};
use std::collections::HashMap;

#[derive(Clone)]
pub struct Pose {
    pub t: Vec<Vec3>,
    pub r: Vec<Quat>,
    pub s: Vec<Vec3>,
}

impl Pose {
    pub fn rest(m: &Model) -> Pose {
        Pose { t: m.nodes.iter().map(|n| n.t).collect(), r: m.nodes.iter().map(|n| n.r).collect(), s: m.nodes.iter().map(|n| n.s).collect() }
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
            let b = if self.r[i].dot(o.r[i]) < 0.0 { -o.r[i] } else { o.r[i] };
            self.r[i] = (self.r[i] * (1.0 - k) + b * k).normalize();
        }
    }
}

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
        let k = if ch.mode == 0 { 0.0 } else { k };
        let step = if ch.mode == 2 { 3 } else { 1 };
        let off = if ch.mode == 2 { 1 } else { 0 };
        let dt = ch.times[b] - ch.times[a];
        let v3 = |v: &Vec<Vec3>| {
            let (va, vb) = (v[a * step + off], v[b * step + off]);
            if ch.mode == 2 && a != b {
                let (k2, k3) = (k * k, k * k * k);
                va * (2.0 * k3 - 3.0 * k2 + 1.0) + v[a * 3 + 2] * dt * (k3 - 2.0 * k2 + k) + vb * (3.0 * k2 - 2.0 * k3) + v[b * 3] * dt * (k3 - k2)
            } else {
                va.lerp(vb, k)
            }
        };
        match &ch.track {
            Track::T(v) => p.t[ch.node] = v3(v),
            Track::S(v) => p.s[ch.node] = v3(v),
            Track::R(v) => {
                let (qa, qb) = (v[a * step + off], v[b * step + off]);
                p.r[ch.node] = if ch.mode == 2 && a != b {
                    let (k2, k3) = (k * k, k * k * k);
                    (qa * (2.0 * k3 - 3.0 * k2 + 1.0) + v[a * 3 + 2] * (dt * (k3 - 2.0 * k2 + k)) + qb * (3.0 * k2 - 2.0 * k3) + v[b * 3] * (dt * (k3 - k2))).normalize()
                } else {
                    let qb = if qa.dot(qb) < 0.0 { -qb } else { qb };
                    (qa * (1.0 - k) + qb * k).normalize()
                };
            }
        }
    }
}

/// Small movements that need no keys. They multiply the pose at the end, so they never fight a clip. All waves are sums of sines of
/// the time, so the same time gives the same pose (no random numbers, no state).
#[derive(Clone, Copy)]
pub struct Layers {
    pub breath: f32,
    pub look: (f32, f32), // degrees: yaw to the figure's left, pitch up
}

pub struct Rig {
    rest_world: Vec<Quat>,
    pub world: Vec<Mat4>,
    pub pal: Vec<[f32; 12]>,
    chest: usize,
    neck: usize,
    head: usize,
    shoulders: [usize; 2],
}

impl Rig {
    pub fn new(m: &Model) -> Rig {
        let mut w = vec![Quat::IDENTITY; m.nodes.len()];
        for &i in &m.order {
            let p = m.nodes[i].parent;
            w[i] = if p == NONE { m.nodes[i].r } else { w[p] * m.nodes[i].r };
        }
        let h = |k: &str| m.human.get(k).copied().unwrap_or(NONE);
        let chest = if h("chest") != NONE { h("chest") } else { h("spine") };
        Rig { rest_world: w, world: vec![Mat4::IDENTITY; m.nodes.len()], pal: vec![[0.0; 12]; m.palette.len()], chest, neck: h("neck"), head: h("head"), shoulders: [h("leftShoulder"), h("rightShoulder")] }
    }
    /// turns a bone about an axis of the figure (x = its left, y = up, z = to the front), whatever its rest rotation is
    fn turn(&self, p: &mut Pose, i: usize, q: Quat) {
        if i != NONE {
            let w = self.rest_world[i];
            p.r[i] = p.r[i] * (w.inverse() * q * w);
        }
    }
    pub fn layers(&self, p: &mut Pose, l: Layers, t: f32) {
        if l.breath > 0.0 {
            let b = (t * std::f32::consts::TAU / 4.1).sin() * l.breath;
            let d = 0.5 + 0.5 * b;
            self.turn(p, self.chest, Quat::from_rotation_x((-0.8 * b).to_radians()));
            self.turn(p, self.neck, Quat::from_rotation_x((0.5 * b).to_radians()));
            for (i, s) in self.shoulders.iter().zip([1.0f32, -1.0]) {
                self.turn(p, *i, Quat::from_rotation_z((s * 1.4 * d).to_radians()));
            }
        }
        if l.look != (0.0, 0.0) {
            let q = |k: f32| Quat::from_rotation_y((l.look.0 * k).to_radians()) * Quat::from_rotation_x((-l.look.1 * k).to_radians());
            self.turn(p, self.neck, q(0.35));
            self.turn(p, self.head, q(0.65));
        }
    }
    /// `head`: the size of the head against the file's
    pub fn palette(&mut self, m: &Model, p: &Pose, root: Mat4, head: f32) {
        for &i in &m.order {
            let l = Mat4::from_scale_rotation_translation(if i == self.head { p.s[i] * head } else { p.s[i] }, p.r[i], p.t[i]);
            self.world[i] = if m.nodes[i].parent == NONE { root * l } else { self.world[m.nodes[i].parent] * l };
        }
        for (o, (n, ibm)) in self.pal.iter_mut().zip(&m.palette) {
            let x = (self.world[*n] * *ibm).transpose().to_cols_array();
            o.copy_from_slice(&x[..12]);
        }
    }
}

/// A CPU copy of the skinned figure: for the software path and for measuring the box a figure fills.
pub fn skin_cpu(m: &Model, pal: &[[f32; 12]], morphed: &[Option<Vec<[f32; 3]>>], out: &mut Vec<Vec<(Vec3, Vec3)>>) {
    out.resize_with(m.prims.len(), Vec::new);
    for ((p, o), mo) in m.prims.iter().zip(out.iter_mut()).zip(morphed) {
        o.clear();
        o.reserve(p.verts.len());
        for (i, v) in p.verts.iter().enumerate() {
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
            let s = mo.as_ref().map(|x| x[i]).unwrap_or(v.pos);
            let n = v.nrm;
            o.push((
                Vec3::new(a[0] * s[0] + a[1] * s[1] + a[2] * s[2] + a[3], a[4] * s[0] + a[5] * s[1] + a[6] * s[2] + a[7], a[8] * s[0] + a[9] * s[1] + a[10] * s[2] + a[11]),
                Vec3::new(a[0] * n[0] + a[1] * n[1] + a[2] * n[2], a[4] * n[0] + a[5] * n[1] + a[6] * n[2], a[8] * n[0] + a[9] * n[1] + a[10] * n[2]),
            ));
        }
    }
}

/// Rewrites the clips of `src` for `dst` (the rule of VRM Animation): the turn of every bone is taken out of the source's rest pose
/// and put into the target's. Bones the target does not have hand their turn to their children.
pub fn retarget(src: &Model, dst: &Model) -> Vec<Clip> {
    let world = |m: &Model| {
        let mut w = vec![Quat::IDENTITY; m.nodes.len()];
        for &i in &m.order {
            w[i] = if m.nodes[i].parent == NONE { m.nodes[i].r } else { w[m.nodes[i].parent] * m.nodes[i].r };
        }
        w
    };
    let height = |m: &Model| -> f32 {
        let mut p = vec![Mat4::IDENTITY; m.nodes.len()];
        for &i in &m.order {
            let l = Mat4::from_scale_rotation_translation(m.nodes[i].s, m.nodes[i].r, m.nodes[i].t);
            p[i] = if m.nodes[i].parent == NONE { l } else { p[m.nodes[i].parent] * l };
        }
        m.human.get("hips").map(|&h| p[h].w_axis.y).unwrap_or(1.0).max(0.05)
    };
    let (ws, wd) = (world(src), world(dst));
    let scale = height(dst) / height(src);
    let back: HashMap<usize, &String> = src.human.iter().map(|(k, v)| (*v, k)).collect();
    let flip = if dst.faces_back != src.faces_back { Quat::from_rotation_y(std::f32::consts::PI) } else { Quat::IDENTITY };
    let mut out = vec![];
    for c in &src.clips {
        let mut k = Clip { name: c.name.clone(), len: c.len, channels: vec![], faces: c.faces.clone(), floor: c.floor };
        for ch in &c.channels {
            let Some(name) = back.get(&ch.node) else { continue };
            match &ch.track {
                Track::R(v) => {
                    let Some(&d) = dst.human.get(*name) else { continue };
                    let (l, w) = (src.nodes[ch.node].r, ws[ch.node]);
                    let (ld, wdd) = (dst.nodes[d].r, wd[d]);
                    let q = v.iter().map(|a| ld * wdd.inverse() * (flip * (w * l.inverse() * *a * w.inverse()) * flip.inverse()) * wdd).collect();
                    k.channels.push(Channel { node: d, times: ch.times.clone(), track: Track::R(q), mode: ch.mode });
                }
                Track::T(v) if name.as_str() == "hips" => {
                    let d = dst.human["hips"];
                    let base = dst.nodes[d].t;
                    let pw = |m: &Model, i: usize, w: &Vec<Quat>| if m.nodes[i].parent == NONE { Quat::IDENTITY } else { w[m.nodes[i].parent] };
                    let (sp, dp) = (pw(src, ch.node, &ws), pw(dst, d, &wd));
                    let t = v.iter().map(|a| base + dp.inverse() * (flip * (sp * (*a - src.nodes[ch.node].t))) * scale).collect();
                    k.channels.push(Channel { node: d, times: ch.times.clone(), track: Track::T(t), mode: ch.mode });
                }
                _ => {}
            }
        }
        out.push(k);
    }
    out
}

/// Which faces are on: named expressions with weights 0..1. Gives the changed picture offsets per material and the morph weights.
pub fn face(m: &Model, want: &[(String, f32)]) -> (HashMap<usize, (glam::Vec2, glam::Vec2)>, HashMap<(usize, usize), f32>) {
    let (mut uv, mut mo) = (HashMap::new(), HashMap::new());
    for (n, w) in want {
        let Some(e) = m.exprs.get(n) else { continue };
        let w = if e.binary { if *w > 0.5 { 1.0 } else { 0.0 } } else { *w };
        if w <= 0.0 {
            continue;
        }
        for &(mesh, i, k) in &e.morphs {
            *mo.entry((mesh, i)).or_insert(0.0) += k * w;
        }
        for &(mat, o, s) in &e.uv {
            uv.insert(mat, (o * w, glam::Vec2::ONE.lerp(s, w)));
        }
    }
    (uv, mo)
}

pub fn morph(m: &Model, w: &HashMap<(usize, usize), f32>) -> Vec<Option<Vec<[f32; 3]>>> {
    m.prims
        .iter()
        .map(|p| {
            let on: Vec<(usize, f32)> = (0..p.morphs.len()).filter_map(|i| w.get(&(p.mesh, i)).filter(|x| **x != 0.0).map(|x| (i, *x))).collect();
            if on.is_empty() {
                return None;
            }
            let mut v: Vec<[f32; 3]> = p.verts.iter().map(|v| v.pos).collect();
            for (i, k) in on {
                for (a, d) in v.iter_mut().zip(&p.morphs[i]) {
                    for c in 0..3 {
                        a[c] += d[c] * k;
                    }
                }
            }
            Some(v)
        })
        .collect()
}
