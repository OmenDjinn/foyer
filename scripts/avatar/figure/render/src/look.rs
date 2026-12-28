//! Camera, light, floor shadow and materials as numbers. Everything here is data that a theme could set.
use crate::import::*;
use crate::pose::*;
use glam::{Mat4, Vec2, Vec3, Vec4};
use std::collections::HashMap;

pub fn dec(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}
pub fn enc(c: f32) -> f32 {
    if c <= 0.0031308 { c.max(0.0) * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}
pub fn enc8(c: f32) -> u8 {
    (enc(c.clamp(0.0, 1.0)) * 255.0 + 0.5) as u8
}

#[derive(Clone)]
pub struct Light {
    pub key_dir: Vec3,
    pub key: Vec3,
    pub fill_dir: Vec3,
    pub fill: Vec3,
    pub sky: Vec3,
    pub ground: Vec3,
    /// two lights from behind that make the bright edges: a broad one on the right and a narrower, weaker one on the left
    pub rim: Vec3,
    /// how soft their inner border is (the cosine at which a light has its full strength)
    pub rim_soft: f32,
    pub rim_dir: Vec3,
    pub rim_left: Vec3,
    /// strength of the left one against the right one
    pub rim_back: f32,
    pub shadow: f32,
}
impl Default for Light {
    fn default() -> Light {
        Light {
            key_dir: Vec3::new(0.40, 0.55, 0.70).normalize(),
            key: Vec3::new(1.00, 0.96, 0.90) * 0.38,
            fill_dir: Vec3::new(-0.85, 0.10, 0.50).normalize(),
            fill: Vec3::new(0.07, 0.08, 0.10),
            sky: Vec3::new(0.42, 0.44, 0.47) * 0.58,
            ground: Vec3::new(0.21, 0.205, 0.20) * 0.50,
            rim: Vec3::new(1.0, 1.0, 0.98) * 1.15,
            rim_soft: 0.9,
            rim_dir: Vec3::new(0.90, 0.22, -0.20).normalize(),
            rim_left: Vec3::new(-0.82, 0.16, -0.55).normalize(),
            rim_back: 0.55,
            shadow: 0.50,
        }
    }
}

/// Everything one picture needs.
pub struct Shot {
    pub vp: Mat4,
    pub light_vp: Mat4,
    pub eye: Vec3,
    pub light: Light,
    pub mirror: f32,
    pub mirror_len: f32,
    pub blobs: [[f32; 4]; 6],
    pub double: Vec<bool>,
}

/// Where the figure stands in the picture. The camera is level; the picture is a window cut out of its view (a shifted lens), so
/// `eye` (its height over the floor, as a share of the figure's height) can be the real horizon of the stage.
#[derive(Clone, Copy)]
pub struct Cam {
    pub fill: f32,
    pub feet: f32,
    pub eye: f32,
    pub dist: f32, // in figure heights
    pub cx: f32,
    pub zoom: Option<(Vec3, f32)>, // look at a point with this many metres from top to bottom
}
impl Default for Cam {
    fn default() -> Cam {
        // eye height and distance from the stage's own perspective: eye 1003 px in front of the screen, horizon in its middle,
        // the focused figure from y 213 to y 610 at 720p (look.md) -> eye at 63 % of its height, 2.53 heights away
        Cam { fill: 0.74, feet: 0.17, eye: 0.63, dist: 2.53, cx: 0.5, zoom: None }
    }
}
impl Cam {
    pub fn matrix(&self, h: f32, pw: u32, ph: u32) -> (Mat4, Vec3) {
        let asp = ph as f32 / pw as f32;
        let (eye, dist, k, oy, ox) = match self.zoom {
            None => {
                let k = self.fill / h; // picture heights per metre at the figure
                (self.eye * h, self.dist * h, k, 2.0 * (self.feet + k * self.eye * h) - 1.0, 2.0 * self.cx - 1.0)
            }
            Some((at, span)) => {
                let k = 1.0 / span;
                (at.y + 0.02, at.z + span.max(0.5) * 2.6, k, 2.0 * (0.5 + k * 0.02) - 1.0, -2.0 * at.x * k * asp)
            }
        };
        let (zn, zf) = (dist - 0.8 * dist.min(h), dist + 1.2 * h);
        let zn = zn.max(0.05);
        let (sx, sy) = (2.0 * k * dist * asp, 2.0 * k * dist);
        let p = Mat4::from_cols(Vec4::new(sx, 0.0, 0.0, 0.0), Vec4::new(0.0, sy, 0.0, 0.0), Vec4::new(-ox, -oy, zf / (zn - zf), -1.0), Vec4::new(0.0, 0.0, zn * zf / (zn - zf), 0.0));
        (p * Mat4::from_translation(Vec3::new(0.0, -eye, -dist)), Vec3::new(0.0, eye, dist))
    }
}

pub fn light_vp(l: &Light, h: f32) -> Mat4 {
    let c = Vec3::new(0.0, h * 0.5, 0.0);
    let r = h * 0.62;
    // by hand: glam 0.34 moved its camera helpers into modules of their own
    let (n, f) = (0.1, 4.0 * r);
    let z = l.key_dir;
    let x = Vec3::Y.cross(z).normalize();
    let y = z.cross(x);
    let e = c + z * 2.0 * r;
    let view = Mat4::from_cols(Vec4::new(x.x, y.x, z.x, 0.0), Vec4::new(x.y, y.y, z.y, 0.0), Vec4::new(x.z, y.z, z.z, 0.0), Vec4::new(-x.dot(e), -y.dot(e), -z.dot(e), 1.0));
    let ortho = Mat4::from_cols(Vec4::new(1.0 / r, 0.0, 0.0, 0.0), Vec4::new(0.0, 1.0 / r, 0.0, 0.0), Vec4::new(0.0, 0.0, 1.0 / (n - f), 0.0), Vec4::new(0.0, 0.0, n / (n - f), 1.0));
    ortho * view
}

/// The floor under the figure: one wide soft disc, the same depth all over its middle, and a small darker spot where each sole touches.
/// Triples of pairs: centre x z, half length, half width | direction x z, strength, how far out the middle goes (0 = a round hill).
/// The disc's numbers are those of the footage for a figure 597 px tall: half width 153 px (flat for 90), 34 px up and down, 20 px right of
/// the middle of the feet, 34 to 37 % darker.
pub fn blobs(m: &Model, rig: &Rig, h: f32, strength: f32) -> [[f32; 4]; 6] {
    let mut b = [[0.0, 0.0, 1.0, 1.0], [1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 1.0, 1.0], [1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 1.0, 1.0], [1.0, 0.0, 0.0, 0.0]];
    let pos = |k: &str| m.human.get(k).map(|&i| rig.world[i].w_axis.truncate());
    let s = h / 1.7;
    let (mut feet, mut up) = (Vec2::ZERO, 1.0f32);
    for (i, side) in ["left", "right"].iter().enumerate() {
        if let (Some(f), t) = (pos(&format!("{side}Foot")), pos(&format!("{side}Toes"))) {
            let t = t.unwrap_or(f + Vec3::new(0.0, 0.0, 0.1 * s));
            let d = Vec2::new(t.x - f.x, t.z - f.z);
            let d = if d.length() > 1e-4 { d.normalize() } else { Vec2::new(0.0, 1.0) };
            let lift = ((t.y.min(f.y) - 0.05 * s) / (0.12 * s)).clamp(0.0, 1.0);
            let c = Vec2::new(f.x, f.z) + d * 0.045 * s;
            b[i * 2] = [c.x, c.y, 0.165 * s * (1.0 + lift), 0.095 * s * (1.0 + lift)];
            b[i * 2 + 1] = [d.x, d.y, 0.20 * strength * (1.0 - 0.9 * lift), 0.0];
            feet += c * 0.5;
            up = up.min(lift);
        }
    }
    let c = pos("hips").unwrap_or(Vec3::ZERO);
    b[4] = [(c.x + feet.x) * 0.5 + 0.012 * s, (c.z + feet.y) * 0.5, 0.45 * s, 0.58 * s];
    b[5] = [1.0, 0.0, 0.36 * strength * (1.0 - 0.45 * up), 0.50];
    b
}

pub fn part_uniform(m: &Model, i: usize, face: &HashMap<usize, (Vec2, Vec2)>, colors: &HashMap<String, [f32; 3]>) -> [f32; 24] {
    let mt = &m.mats[i];
    let mut c = mt.color;
    if let Some(n) = colors.get(&mt.slot).filter(|_| !mt.slot.is_empty()) {
        c = Vec4::new(n[0], n[1], n[2], c.w);
    }
    // the outline: everything in one plain colour, what is only painted on the surface is left out
    let flat = colors.get("*");
    if let Some(n) = flat {
        c = Vec4::new(n[0], n[1], n[2], if mt.alpha == Alpha::Blend { 0.0 } else { 1.0 });
    }
    let (off, scale) = face.get(&i).copied().unwrap_or((mt.uv_off, mt.uv_scale));
    //              gloss  power skin rim   sheen glow
    let (g, p, s, r, sh, em) = match mt.kind.as_str() {
        "skin" => (0.05, 16.0, 1.0, 0.62, 0.08, 0.0),
        "hair" => (0.040, 13.0, 0.0, 0.62, 0.30, 0.0),
        "cloth" => (0.012, 10.0, 0.0, 0.60, 0.22, 0.0),
        "shoe" => (0.10, 26.0, 0.0, 0.55, 0.08, 0.0),
        "face" => (0.0, 8.0, 0.0, 0.0, 0.0, 0.10),
        _ => (0.05, 18.0, 0.0, 0.45, 0.0, 0.0),
    };
    let (shade, shift) = match mt.shade {
        Some((c, s, t)) => ([c.x, c.y, c.z, t.clamp(0.0, 1.0)], s),
        None => ([0.0, 0.0, 0.0, -1.0], 0.0),
    };
    [
        c.x, c.y, c.z, c.w, off.x, off.y, scale.x, scale.y,
        (mt.tex.is_some() && flat.is_none()) as u8 as f32, if mt.alpha == Alpha::Mask { mt.cutoff } else { -1.0 }, (mt.unlit || flat.is_some()) as u8 as f32, (mt.ao || flat.is_some()) as u8 as f32,
        g, p, s, r,
        shade[0], shade[1], shade[2], shade[3],
        sh, shift, em, flat.is_some() as u8 as f32,
    ]
}
