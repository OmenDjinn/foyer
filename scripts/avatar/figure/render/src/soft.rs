//! The same picture without a GPU: four samples per pixel, one shade per pixel and triangle, all in 32-bit floats. Made for stills,
//! tests and machines without Vulkan. No mirror pass of its own: the picture is flipped at the line of the feet.
use crate::import::*;
use crate::look::*;
use glam::{Mat4, Vec2, Vec3, Vec4};
use std::collections::HashMap;

const S: [(f32, f32); 4] = [(0.375, 0.125), (0.875, 0.375), (0.125, 0.625), (0.625, 0.875)];

pub struct Soft {
    mips: Vec<Vec<(u32, u32, Vec<u8>)>>,
    lin: Vec<f32>,
    shadow: Vec<f32>,
    pub threads: usize,
}
const SM: usize = 512;
/// how far apart the 5 x 5 tests of the cast shadow lie, in points of the 512 map (one point = 4 mm)
const SOFT: f32 = 1.6;

struct Tri<'a> {
    p: [Vec3; 3], // pixels, depth
    iw: [f32; 3],
    wp: [Vec3; 3],
    n: [Vec3; 3],
    gn: Vec3,
    uv: [Vec2; 3],
    col: [f32; 3],
    tone: [f32; 3],
    open: [f32; 3],
    u: &'a [f32; 24],
    tex: Option<usize>,
    lod: f32,
    blend: bool,
    y0: f32,
    y1: f32,
}

impl Soft {
    pub fn new(m: &Model) -> Soft {
        Soft { mips: m.images.iter().map(|(w, h, p)| crate::gpu::mips(*w, *h, p)).collect(), lin: (0..256).map(|i| dec(i as f32 / 255.0)).collect(), shadow: vec![1.0; SM * SM], threads: 1 }
    }
    /// The picture at uv, between the two levels that fit (a level that jumps from triangle to triangle makes one eye sharp and the other grey).
    fn tex(&self, t: usize, uv: Vec2, lod: f32) -> Vec4 {
        let (l, f) = (lod.max(0.0) as usize, lod.max(0.0).fract());
        let a = self.level(t, uv, l);
        if f < 0.02 { a } else { a.lerp(self.level(t, uv, l + 1), f) }
    }
    fn level(&self, t: usize, uv: Vec2, l: usize) -> Vec4 {
        let lv = &self.mips[t];
        let (w, h, px) = &lv[l.min(lv.len() - 1)];
        let (x, y) = (uv.x * *w as f32 - 0.5, uv.y * *h as f32 - 0.5);
        let (fx, fy) = (x - x.floor(), y - y.floor());
        let get = |dx: i32, dy: i32| {
            let i = ((x.floor() as i32 + dx).rem_euclid(*w as i32) + (y.floor() as i32 + dy).rem_euclid(*h as i32) * *w as i32) as usize * 4;
            Vec4::new(self.lin[px[i] as usize], self.lin[px[i + 1] as usize], self.lin[px[i + 2] as usize], px[i + 3] as f32 / 255.0)
        };
        get(0, 0).lerp(get(1, 0), fx).lerp(get(0, 1).lerp(get(1, 1), fx), fy)
    }
    fn lit(&self, l: &Light, lvp: &Mat4, wp: Vec3, n: Vec3) -> f32 {
        if l.shadow <= 0.0 {
            return 1.0;
        }
        let q = *lvp * (wp + n * 0.012).extend(1.0);
        let (x, y) = ((q.x * 0.5 + 0.5) * SM as f32 - 0.5, (0.5 - q.y * 0.5) * SM as f32 - 0.5);
        // five by five soft comparisons, so that the shade of a hand has no edge
        let at = |a: i32, b: i32| if a < 0 || b < 0 || a >= SM as i32 || b >= SM as i32 || q.z - 0.0035 <= self.shadow[b as usize * SM + a as usize] { 1.0 } else { 0.0f32 };
        let mut s = 0.0;
        for dy in -2..=2 {
            for dx in -2..=2 {
                let (tx, ty) = (x + dx as f32 * SOFT, y + dy as f32 * SOFT);
                let (i, j, fx, fy) = (tx.floor() as i32, ty.floor() as i32, tx - tx.floor(), ty - ty.floor());
                s += (at(i, j) * (1.0 - fx) + at(i + 1, j) * fx) * (1.0 - fy) + (at(i, j + 1) * (1.0 - fx) + at(i + 1, j + 1) * fx) * fy;
            }
        }
        1.0 + (s / 25.0 - 1.0) * l.shadow
    }
    fn shade(&self, f: &Shot, t: &Tri, w: [f32; 3]) -> Vec4 {
        let uv = t.uv[0] * w[0] + t.uv[1] * w[1] + t.uv[2] * w[2];
        let u = t.u;
        let tx = match t.tex {
            Some(i) if u[8] > 0.5 => self.tex(i, uv * Vec2::new(u[6], u[7]) + Vec2::new(u[4], u[5]), t.lod),
            _ => Vec4::ONE,
        };
        let a = u[3] * tx.w;
        if u[9] >= 0.0 && a < u[9] || a <= 0.0 {
            return Vec4::ZERO;
        }
        let a = if u[9] >= 0.0 { 1.0 } else { a };
        let mut base = Vec3::new(u[0], u[1], u[2]) * tx.truncate();
        let c = t.col[0] * w[0] + t.col[1] * w[1] + t.col[2] * w[2];
        let ao = if u[23] > 0.5 { 1.0 } else if u[11] > 0.5 { base *= t.tone[0] * w[0] + t.tone[1] * w[1] + t.tone[2] * w[2]; c } else { base *= c; 1.0 };
        let wp = t.wp[0] * w[0] + t.wp[1] * w[1] + t.wp[2] * w[2];
        let mut n = (t.n[0] * w[0] + t.n[1] * w[1] + t.n[2] * w[2]).normalize_or_zero();
        let v = (f.eye - wp).normalize();
        if n.dot(v) < -0.2 {
            n = -n;
        }
        let l = &f.light;
        let ndl = n.dot(l.key_dir);
        let ss = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
        let out = if u[19] >= 0.0 {
            let k = ss(-1.0 + u[19], 1.0 - u[19] + 0.001, ndl + u[21]);
            (Vec3::new(u[16], u[17], u[18]) * tx.truncate()).lerp(base, k)
        } else if u[10] > 0.5 {
            base
        } else {
            let sk = u[14];
            let ndv = n.dot(v).abs().min(1.0);
            let wr = Vec3::splat(0.26).lerp(Vec3::new(0.44, 0.31, 0.26), sk);
            let d = ((Vec3::splat(ndl) + wr) / (Vec3::ONE + wr)).clamp(Vec3::ZERO, Vec3::ONE);
            let sh = self.lit(l, &f.light_vp, wp, n);
            let dk = d * Vec3::ONE.lerp(Vec3::splat(sh).lerp(Vec3::new((sh + 0.10).min(1.0), sh, sh), sk), ss(-0.5, 0.15, ndl));
            let df = ((n.dot(l.fill_dir) + 0.4) / 1.4).clamp(0.0, 1.0);
            let hemi = l.ground.lerp(l.sky, n.y * 0.5 + 0.5);
            // the bright edges: two lights from behind, for what is open to the side (COLOR_0.b against COLOR_0.r: not inside the face) and not in a fold, and for
            // triangles whose stretched normals do not lie about the way they face (armpits, crotch)
            let edge = |d: Vec3| ss(0.0, l.rim_soft, n.dot(d));
            let open = (t.open[0] * w[0] + t.open[1] * w[1] + t.open[2] * w[2]) * ss(0.40, 0.85, ao) * (1.0 - ss(0.30, 0.60, t.gn.dot(v).abs() - ndv));
            let rim = open * (edge(l.rim_dir) + l.rim_back * edge(l.rim_left));
            let aoc = if sk > 0.0 { Vec3::splat(ao).lerp(Vec3::new(ao.powf(0.62), ao.powf(1.05), ao.powf(1.2)), sk) } else { Vec3::splat(ao) };
            let mut c = base * (hemi * aoc + l.key * dk * Vec3::ONE.lerp(aoc, 0.45) + l.fill * df * aoc);
            c += l.rim * rim * u[15] * (base * 0.72 + 0.28) + base * (1.0 - ndv).powf(2.5) * u[20] * ao;
            if u[12] > 0.0 {
                let h = (l.key_dir + v).normalize();
                let up = (Vec3::new(0.25, 0.9, 0.45) + v * 0.6).normalize();
                c += l.key * (n.dot(h).clamp(0.0, 1.0).powf(u[13]) * u[12] * (0.25 + 0.75 * sh) * ao);
                c += l.sky * (n.dot(up).clamp(0.0, 1.0).powf(u[13] * 0.5) * u[12] * 0.5 * ao);
            }
            c += base * u[22];
            let x = (c - 0.75).max(Vec3::ZERO) / 0.25;
            c.min(Vec3::splat(0.75)) + 0.25 * (x / (Vec3::ONE + x * 0.62))
        };
        (out * a).extend(a)
    }

    pub fn draw(&mut self, m: &Model, hidden: &[bool], sk: &[Vec<(Vec3, Vec3)>], f: &Shot, w: u32, h: u32, face: &HashMap<usize, (Vec2, Vec2)>, colors: &HashMap<String, [f32; 3]>) -> Vec<u8> {
        let us: Vec<[f32; 24]> = (0..m.mats.len()).map(|i| part_uniform(m, i, face, colors)).collect();
        // shadow map
        if f.light.shadow > 0.0 {
            self.shadow.fill(1.0);
            for ((p, v), hide) in m.prims.iter().zip(sk).zip(hidden) {
                if *hide || m.mats[p.mat].alpha == Alpha::Blend { continue; }
                let q: Vec<Vec3> = v.iter().map(|(a, _)| { let q = f.light_vp * a.extend(1.0); Vec3::new((q.x * 0.5 + 0.5) * SM as f32, (0.5 - q.y * 0.5) * SM as f32, q.z) }).collect();
                for t in p.idx.chunks_exact(3) {
                    let (a, b, c) = (q[t[0] as usize], q[t[1] as usize], q[t[2] as usize]);
                    let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
                    if area.abs() < 1e-9 { continue; }
                    let (x0, x1) = (a.x.min(b.x).min(c.x).max(0.0) as usize, (a.x.max(b.x).max(c.x) as usize + 1).min(SM));
                    let (y0, y1) = (a.y.min(b.y).min(c.y).max(0.0) as usize, (a.y.max(b.y).max(c.y) as usize + 1).min(SM));
                    for y in y0..y1 { for x in x0..x1 {
                        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                        let wa = ((b.x - px) * (c.y - py) - (b.y - py) * (c.x - px)) / area;
                        let wb = ((c.x - px) * (a.y - py) - (c.y - py) * (a.x - px)) / area;
                        let wc = 1.0 - wa - wb;
                        if wa >= 0.0 && wb >= 0.0 && wc >= 0.0 { let z = wa * a.z + wb * b.z + wc * c.z; let d = &mut self.shadow[y * SM + x]; if z < *d { *d = z; } }
                    } }
                }
            }
        }
        // triangles in screen space
        let mut tris = vec![];
        for ((p, v), hide) in m.prims.iter().zip(sk).zip(hidden) {
            if *hide { continue; }
            let mt = &m.mats[p.mat];
            let sp: Vec<(Vec3, f32)> = v.iter().map(|(a, _)| { let q = f.vp * a.extend(1.0); (Vec3::new((q.x / q.w * 0.5 + 0.5) * w as f32, (0.5 - q.y / q.w * 0.5) * h as f32, q.z / q.w), 1.0 / q.w) }).collect();
            let texels = mt.tex.map(|t| self.mips[t][0].0 as f32 * us[p.mat][6].max(1e-3) * self.mips[t][0].1 as f32 * us[p.mat][7].max(1e-3)).unwrap_or(1.0); // of the whole cell: cells need not be square
            for t in p.idx.chunks_exact(3) {
                let i = [t[0] as usize, t[1] as usize, t[2] as usize];
                let q = [sp[i[0]].0, sp[i[1]].0, sp[i[2]].0];
                let area = (q[1].x - q[0].x) * (q[2].y - q[0].y) - (q[1].y - q[0].y) * (q[2].x - q[0].x);
                if area >= 0.0 && !mt.double || area == 0.0 { continue; }
                let uv = [Vec2::from(p.verts[i[0]].uv), Vec2::from(p.verts[i[1]].uv), Vec2::from(p.verts[i[2]].uv)];
                let ua = ((uv[1].x - uv[0].x) * (uv[2].y - uv[0].y) - (uv[1].y - uv[0].y) * (uv[2].x - uv[0].x)).abs() * texels;
                tris.push(Tri {
                    p: q, iw: [sp[i[0]].1, sp[i[1]].1, sp[i[2]].1], wp: i.map(|k| v[k].0), n: i.map(|k| v[k].1), gn: (v[i[1]].0 - v[i[0]].0).cross(v[i[2]].0 - v[i[0]].0).normalize_or_zero(), uv, col: i.map(|k| p.verts[k].col[0] as f32 / 255.0), tone: i.map(|k| p.verts[k].col[3] as f32 / 255.0), open: i.map(|k| if mt.ao { (p.verts[k].col[2] as f32 / (p.verts[k].col[0] as f32).max(10.0)).min(1.0) } else { 1.0 }),
                    u: &us[p.mat], tex: mt.tex, lod: 0.5 * (ua / area.abs().max(1e-6)).max(1e-6).log2() - 0.9, blend: mt.alpha == Alpha::Blend,
                    y0: q[0].y.min(q[1].y).min(q[2].y), y1: q[0].y.max(q[1].y).max(q[2].y),
                });
            }
        }
        let (wu, hu) = (w as usize, h as usize);
        let mut img = vec![Vec4::ZERO; wu * hu];
        let bands = self.threads.max(1);
        let this = &*self;
        let tris = &tris;
        let step = hu.div_ceil(bands * 4).max(1);
        let jobs: std::sync::Mutex<Vec<(usize, &mut [Vec4])>> = std::sync::Mutex::new(img.chunks_mut(step * wu).enumerate().collect());
        std::thread::scope(|sc| {
            for _ in 0..bands {
                sc.spawn(|| loop {
                    let Some((k, out)) = jobs.lock().unwrap().pop() else { break };
                    let top = k * step;
                    let rows = out.len() / wu;
                    let mut z = vec![1.0f32; out.len() * 4];
                    let mut c = vec![Vec4::ZERO; out.len() * 4];
                    for t in tris.iter() {
                        if t.y1 < top as f32 || t.y0 > (top + rows) as f32 { continue; }
                        let [a, b, d] = t.p;
                        let area = (b.x - a.x) * (d.y - a.y) - (b.y - a.y) * (d.x - a.x);
                        let x0 = a.x.min(b.x).min(d.x).floor().max(0.0) as usize;
                        let x1 = (a.x.max(b.x).max(d.x).ceil().max(0.0) as usize).min(wu);
                        let y0 = (t.y0.floor().max(top as f32)) as usize;
                        let y1 = (t.y1.ceil().max(0.0) as usize).min(top + rows);
                        let inv = 1.0 / area;
                        for y in y0..y1 {
                            for x in x0..x1 {
                                let mut mask = 0u8;
                                let (mut sw, mut n) = ([0.0f32; 3], 0.0);
                                for (k, (sx, sy)) in S.iter().enumerate() {
                                    let (px, py) = (x as f32 + sx, y as f32 + sy);
                                    let wa = ((b.x - px) * (d.y - py) - (b.y - py) * (d.x - px)) * inv;
                                    let wb = ((d.x - px) * (a.y - py) - (d.y - py) * (a.x - px)) * inv;
                                    let wc = 1.0 - wa - wb;
                                    if wa >= 0.0 && wb >= 0.0 && wc >= 0.0 {
                                        let zz = wa * a.z + wb * b.z + wc * d.z;
                                        let i = ((y - top) * wu + x) * 4 + k;
                                        if zz <= z[i] {
                                            if !t.blend { z[i] = zz; }
                                            mask |= 1 << k;
                                            sw[0] += wa; sw[1] += wb; sw[2] += wc; n += 1.0;
                                        }
                                    }
                                }
                                if mask == 0 { continue; }
                                let q = [sw[0] / n * t.iw[0], sw[1] / n * t.iw[1], sw[2] / n * t.iw[2]];
                                let s = q[0] + q[1] + q[2];
                                let col = this.shade(f, t, [q[0] / s, q[1] / s, q[2] / s]);
                                for k in 0..4 {
                                    if mask & 1 << k != 0 {
                                        let o = &mut c[((y - top) * wu + x) * 4 + k];
                                        *o = if t.blend { col + *o * (1.0 - col.w) } else { col };
                                    }
                                }
                            }
                        }
                    }
                    for (o, s) in out.iter_mut().zip(c.chunks_exact(4)) {
                        *o = (s[0] + s[1] + s[2] + s[3]) * 0.25;
                    }
                });
            }
        });
        // floor and last step
        let inv = f.vp.inverse();
        let foot = f.vp * Vec4::new(0.0, 0.0, 0.0, 1.0);
        let fy = (0.5 - foot.y / foot.w * 0.5) * h as f32;
        let top = f.vp * Vec4::new(0.0, f.mirror_len, 0.0, 1.0);
        let len = fy - (0.5 - top.y / top.w * 0.5) * h as f32;
        let mut out = vec![0u8; wu * hu * 4];
        for y in 0..hu {
            for x in 0..wu {
                let mut under = Vec4::ZERO;
                let far = inv * Vec4::new((x as f32 + 0.5) / w as f32 * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / h as f32 * 2.0, 1.0, 1.0);
                let dir = far.truncate() / far.w - f.eye;
                if dir.y < -1e-5 {
                    let p = f.eye + dir * (f.eye.y / -dir.y);
                    let mut light = 1.0;
                    for k in 0..3 {
                        let (b, e) = (f.blobs[k * 2], f.blobs[k * 2 + 1]);
                        let r = Vec2::new(p.x - b[0], p.z - b[1]);
                        let q = Vec2::new((r.x * e[0] + r.y * e[1]) / b[2], (-r.x * e[1] + r.y * e[0]) / b[3]);
                        // a round hill, or (the disc) a flat middle with a soft border
                        let s = (1.0 - q.length_squared()).clamp(0.0, 1.0);
                        let t = ((1.0 - q.length()) / (1.0 - e[3])).clamp(0.0, 1.0);
                        light *= 1.0 - e[2] * if e[3] > 0.0 { t * t * (3.0 - 2.0 * t) } else { s * s };
                    }
                    under = Vec4::new(0.0, 0.0, 0.0, 1.0 - light);
                }
                let yy = 2.0 * fy - y as f32 - 1.0;
                if f.mirror > 0.0 && y as f32 > fy && yy >= 0.0 {
                    let k = (1.0 - (y as f32 + 0.5 - fy) / len).clamp(0.0, 1.0);
                    let r = img[yy as usize * wu + x] * (f.mirror * k * k * (3.0 - 2.0 * k));
                    under = r + under * (1.0 - r.w);
                }
                let st = |a: f32, x: f32| { let t = (x / a).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
                let (ux, uy) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
                under *= st(0.10, ux) * st(0.10, 1.0 - ux) * st(0.06, 1.0 - uy);
                let c = img[y * wu + x] + under * (1.0 - img[y * wu + x].w);
                if c.w >= 0.003 {
                    let o = &mut out[(y * wu + x) * 4..][..4];
                    for k in 0..3 { o[k] = enc8(c[k] / c.w); }
                    o[3] = (c.w * 255.0 + 0.5) as u8;
                }
            }
        }
        out
    }
}
