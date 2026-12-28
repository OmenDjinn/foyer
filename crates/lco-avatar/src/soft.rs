//! The same picture without a card: four samples a pixel, one shade a pixel and triangle, all in
//! 32-bit floats. For stills, for tests and for machines without Vulkan. The mirror image is the
//! picture, flipped at the line of the feet.
use crate::face::Face;
use crate::figure::Dress;
use crate::look::*;
use crate::mips::{self, Level};
use crate::model::*;
use crate::pose::Skinned;
use crate::refused::{Refused, Stop};
use glam::{Mat4, Vec2, Vec3, Vec4};

/// how far inside its cell a picture is sampled at most: half a texel of the face picture
const CELL_EDGE: f32 = 0.0005;

const S: [(f32, f32); 4] = [
    (0.375, 0.125),
    (0.875, 0.375),
    (0.125, 0.625),
    (0.625, 0.875),
];
/// the one sample of the light level (no multisampling on the card): the middle of the pixel
const S2: [(f32, f32); 1] = [(0.5, 0.5)];
/// side of the shadow map
pub const SM: usize = 512;
/// how far apart the 5 x 5 tests of the cast shadow lie, in points of that map (the card's are as
/// far apart, as a share of its own map: gpu.rs reads these two)
pub const SOFT: f32 = 1.6;
/// pixels that may be looked at for one picture (the boxes around its triangles). A figure at 2160
/// pixels needs about 60 million; long thin triangles have almost no surface and a box as large as
/// the picture.
const WORK: f64 = 600e6;

/// the smaller copies of a model's pictures; the pictures themselves stay in the model
pub type Mips = Vec<Vec<Level>>;

pub fn mips_of(m: &Model, stop: &Stop) -> Result<Mips, Refused> {
    let mut out = vec![];
    for i in &m.images {
        stop.ok()?;
        out.push(mips::chain(i.w, i.h, &i.px));
    }
    Ok(out)
}

struct Tri<'a> {
    /// pixels, depth
    p: [Vec3; 3],
    iw: [f32; 3],
    wp: [Vec3; 3],
    n: [Vec3; 3],
    /// the triangle's own normal
    own: Vec3,
    uv: [Vec2; 3],
    col: [f32; 3],
    tone: [f32; 3],
    /// is it open to the side: not inside the face
    open: [f32; 3],
    /// for cloth with a pattern: its place in the rest pose, and how the weights of the corners change from one pixel
    /// to the next (right, down)
    rest: Option<([Vec3; 3], [[f32; 3]; 2])>,
    /// 1 where the pattern goes (COLOR_0.g)
    main: [f32; 3],
    u: &'a [f32; PART_FLOATS],
    tex: Option<usize>,
    lod: f32,
    blend: bool,
    y0: f32,
    y1: f32,
}

/// What our own files say beside the shade: 1 where the figure is open to the side, less inside the
/// face. It is kept as a share of the shade.
fn open(col: &[u8; 4], ao: bool) -> f32 {
    if ao {
        (col[2] as f32 / (col[0] as f32).max(10.0)).min(1.0)
    } else {
        1.0
    }
}

/// What one picture is drawn from.
pub struct Job<'a> {
    pub m: &'a Model,
    pub mips: &'a Mips,
    pub dress: &'a Dress,
    pub sk: &'a Skinned,
    pub shot: &'a Shot,
    pub face: &'a Face,
    pub w: u32,
    pub h: u32,
    pub threads: usize,
}

struct Scene<'a> {
    j: &'a Job<'a>,
    lin: &'static [f32; 256],
    shadow: Vec<f32>,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Scene<'_> {
    /// The picture at a place, between the two levels that fit (a level that jumps from triangle to
    /// triangle makes one eye sharp and the other one grey).
    fn tex(&self, t: usize, uv: Vec2, lod: f32) -> Vec4 {
        let lod = lod.clamp(0.0, 32.0);
        let (k, part) = (lod as usize, lod.fract());
        let a = self.level(t, uv, k);
        // the last level has none behind it; a number that is none is the first
        if part >= 0.02 && k < self.j.mips[t].len() {
            a.lerp(self.level(t, uv, k + 1), part)
        } else {
            a
        }
    }

    fn level(&self, t: usize, uv: Vec2, k: usize) -> Vec4 {
        let im = &self.j.m.images[t];
        let lv = &self.j.mips[t];
        let k = k.min(lv.len());
        let (w, h, px) = if k == 0 {
            (im.w, im.h, &im.px)
        } else {
            (lv[k - 1].0, lv[k - 1].1, &lv[k - 1].2)
        };
        // a place in the picture may be any number: only its part after the point counts
        let (x, y) = (
            uv.x.rem_euclid(1.0) * w as f32 - 0.5,
            uv.y.rem_euclid(1.0) * h as f32 - 0.5,
        );
        let (fx, fy) = (x - x.floor(), y - y.floor());
        let get = |dx: i32, dy: i32| {
            let i = ((x.floor() as i32 + dx).rem_euclid(w as i32)
                + (y.floor() as i32 + dy).rem_euclid(h as i32) * w as i32)
                as usize
                * 4;
            Vec4::new(
                self.lin[px[i] as usize],
                self.lin[px[i + 1] as usize],
                self.lin[px[i + 2] as usize],
                px[i + 3] as f32 / 255.0,
            )
        };
        get(0, 0)
            .lerp(get(1, 0), fx)
            .lerp(get(0, 1).lerp(get(1, 1), fx), fy)
    }

    fn lit(&self, l: &Light, lvp: &Mat4, wp: Vec3, n: Vec3) -> f32 {
        if l.shadow <= 0.0 {
            return 1.0;
        }
        let q = *lvp * (wp + n * 0.012).extend(1.0);
        let (x, y) = (
            (q.x * 0.5 + 0.5) * SM as f32 - 0.5,
            (0.5 - q.y * 0.5) * SM as f32 - 0.5,
        );
        let free = |a: i32, b: i32| {
            let out = a < 0 || b < 0 || a >= SM as i32 || b >= SM as i32;
            if out || q.z - 0.0035 <= self.shadow[b as usize * SM + a as usize] {
                1.0
            } else {
                0.0
            }
        };
        // five by five soft comparisons, so that the shade of a hand has no edge
        let mut s = 0.0f32;
        // (the light level has three by three, twice as far apart: the same width of the edge)
        let taps = self.j.shot.fx.taps as i32;
        let step = SOFT * 2.0 / taps as f32;
        for dy in -taps..=taps {
            for dx in -taps..=taps {
                let (u, v) = (x + dx as f32 * step, y + dy as f32 * step);
                let (i, j) = (u.floor() as i32, v.floor() as i32);
                let (i1, j1) = (i.saturating_add(1), j.saturating_add(1));
                let (fu, fv) = (u - u.floor(), v - v.floor());
                s += (free(i, j) * (1.0 - fu) + free(i1, j) * fu) * (1.0 - fv)
                    + (free(i, j1) * (1.0 - fu) + free(i1, j1) * fu) * fv;
            }
        }
        1.0 + (s / ((2 * taps + 1) * (2 * taps + 1)) as f32 - 1.0) * l.shadow
    }

    /// The colour of a patterned triangle: `q` are the weights of its corners, not yet divided by their sum `s`.
    fn pattern(&self, t: &Tri, w: [f32; 3], s: f32) -> Option<Vec3> {
        let (r, d) = t.rest.as_ref()?;
        if t.main[0] * w[0] + t.main[1] * w[1] + t.main[2] * w[2] <= 0.5 {
            return None;
        }
        let q = r[0] * w[0] + r[1] * w[1] + r[2] * w[2];
        let far = d.map(|d| (r[0] - q) * d[0] + (r[1] - q) * d[1] + (r[2] - q) * d[2]);
        Some(crate::pattern::paint(t.u, q, far[0] / s, far[1] / s))
    }

    fn shade(&self, t: &Tri, w: [f32; 3], s: f32) -> Vec4 {
        let f = self.j.shot;
        let uv = t.uv[0] * w[0] + t.uv[1] * w[1] + t.uv[2] * w[2];
        let u = t.u;
        let mut at = uv * Vec2::new(u[6], u[7]) + Vec2::new(u[4], u[5]);
        // an iris that has moved shows nothing of the cells beside its own
        if let Some((lo, hi)) = cell(u) {
            // a negative scale turns the cell round: the corners are put in order first
            let (lo, hi) = (Vec2::from(lo), Vec2::from(hi));
            at = at.clamp(lo.min(hi) + CELL_EDGE, lo.max(hi) - CELL_EDGE);
        }
        let mut tx = match t.tex {
            Some(i) => self.tex(i, at, t.lod),
            None => Vec4::ONE,
        };
        if u[23] > 0.5 {
            tx = Vec4::new(1.0, 1.0, 1.0, tx.w);
        }
        // where in its own cell (shares, picture orientation) the texel lies
        let cs = Vec2::new(u[6].abs(), u[7].abs());
        let cl = if u[26] > 0.5 {
            Vec2::new(u[4] - u[24], u[5] - u[25])
        } else {
            Vec2::new(u[4], u[5])
        };
        let tf = (at - cl.min(cl + Vec2::new(u[6], u[7]))) / cs;
        if u[27] < -0.5 {
            // a lid picture's own light dot is taken out (as in shade.wgsl): what is lighter than its lines
            tx.w *= lid_kept(tx.truncate());
        }
        let mut a = u[3] * tx.w;
        if u[9] >= 0.0 {
            if a < u[9] {
                return Vec4::ZERO;
            }
            a = 1.0;
        } else if a <= 0.0 {
            return Vec4::ZERO;
        }
        let ink = self.pattern(t, w, s).unwrap_or(Vec3::new(u[0], u[1], u[2]));
        let mut base = ink * tx.truncate();
        let mix = |v: &[f32; 3]| v[0] * w[0] + v[1] * w[1] + v[2] * w[2];
        let c = mix(&t.col);
        let ao = if u[11] > 0.5 {
            if u[23] < 0.5 {
                base *= mix(&t.tone);
            }
            c
        } else {
            base *= c;
            1.0
        };
        let wp = t.wp[0] * w[0] + t.wp[1] * w[1] + t.wp[2] * w[2];
        let mut n = (t.n[0] * w[0] + t.n[1] * w[1] + t.n[2] * w[2]).normalize_or_zero();
        let v = (f.eye - wp).normalize_or_zero();
        if n.dot(v) < -0.2 {
            n = -n;
        }
        let l = &f.light;
        let ndl = n.dot(l.key_dir);
        let out = if u[19] >= 0.0 {
            let k = smooth(-1.0 + u[19], 1.0 - u[19] + 0.001, ndl + u[21]);
            (Vec3::new(u[16], u[17], u[18]) * tx.truncate()).lerp(base, k)
        } else if u[10] > 0.5 {
            base
        } else {
            let sk = u[14];
            let ndv = n.dot(v).abs().min(1.0);
            let wr = Vec3::splat(0.26).lerp(Vec3::new(0.44, 0.31, 0.26), sk);
            let d = ((Vec3::splat(ndl) + wr) / (Vec3::ONE + wr)).clamp(Vec3::ZERO, Vec3::ONE);
            let sh = self.lit(l, &f.light_vp, wp, n);
            let dk = d * Vec3::ONE.lerp(
                Vec3::splat(sh).lerp(Vec3::new((sh + 0.10).min(1.0), sh, sh), sk),
                smooth(-0.5, 0.15, ndl),
            );
            let df = ((n.dot(l.fill_dir) + 0.4) / 1.4).clamp(0.0, 1.0);
            let hemi = l.ground.lerp(l.sky, n.y * 0.5 + 0.5);
            // the bright edges: two lights from behind, for what is open to the side and not in a
            // fold, and not for triangles whose stretched normals do not lie about the way they face
            // (armpits, crotch)
            let edge = |d: Vec3| smooth(0.0, l.rim_soft, n.dot(d));
            let open = mix(&t.open)
                * smooth(0.40, 0.85, ao)
                * (1.0 - smooth(0.30, 0.60, t.own.dot(v).abs() - ndv));
            let rim = open * (edge(l.rim_dir) + l.rim_back * edge(l.rim_left));
            let aoc = if sk > 0.0 {
                Vec3::splat(ao).lerp(Vec3::new(ao.powf(0.62), ao.powf(1.05), ao.powf(1.2)), sk)
            } else {
                Vec3::splat(ao)
            };
            let mut c =
                base * (hemi * aoc + l.key * dk * Vec3::ONE.lerp(aoc, 0.45) + l.fill * df * aoc);
            c += l.rim * rim * u[15] * (base * 0.72 + 0.28)
                + base * (1.0 - ndv).powf(2.5) * u[20] * ao;
            if u[12] > 0.0 {
                let h = (l.key_dir + v).normalize_or_zero();
                let up = (Vec3::new(0.25, 0.9, 0.45) + v * 0.6).normalize_or_zero();
                c += l.key
                    * (n.dot(h).clamp(0.0, 1.0).powf(u[13]) * u[12] * (0.25 + 0.75 * sh) * ao);
                c += l.sky * (n.dot(up).clamp(0.0, 1.0).powf(u[13] * 0.5) * u[12] * 0.5 * ao);
            }
            c += base * u[22];
            // straight up to 0.75, then bends softly so that bright clothes keep their colour
            let x = (c - 0.75).max(Vec3::ZERO) / 0.25;
            c.min(Vec3::splat(0.75)) + 0.25 * (x / (Vec3::ONE + x * 0.62))
        };
        let out = if u[27] > 0.0 {
            // the catch-light (as in shade.wgsl): fixed in the iris's own picture; the material says
            // where, so that it is on the key light's side in both eyes
            let dd = (tf - Vec2::new(u[27], CATCH[1])) * Vec2::from(CELL);
            out.lerp(
                Vec3::ONE,
                (1.0 - smooth(CATCH[2], CATCH[3], dd.length())) * CATCH[4] * tx.w,
            )
        } else {
            out
        };
        (out * a).extend(a)
    }

    /// depth as the key light sees it
    fn shadow_map(&mut self, work: &mut f64, stop: &Stop) -> Result<(), Refused> {
        let j = self.j;
        if j.shot.light.shadow <= 0.0 || j.shot.flat.is_some() {
            return Ok(());
        }
        for (k, (p, v)) in j.m.parts.iter().zip(j.sk).enumerate() {
            if j.dress.hidden[k] || j.m.mats[p.mat].alpha == Alpha::Blend {
                continue;
            }
            stop.ok()?;
            let q: Vec<Vec3> = v
                .iter()
                .map(|(a, _)| {
                    let q = j.shot.light_vp * a.extend(1.0);
                    Vec3::new(
                        (q.x * 0.5 + 0.5) * SM as f32,
                        (0.5 - q.y * 0.5) * SM as f32,
                        q.z,
                    )
                })
                .collect();
            for t in p.idx.as_chunks::<3>().0 {
                let (a, b, c) = (q[t[0] as usize], q[t[1] as usize], q[t[2] as usize]);
                let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
                if !(area.abs() >= 1e-9 && area.is_finite()) {
                    continue;
                }
                let (x0, x1) = (
                    a.x.min(b.x).min(c.x).max(0.0) as usize,
                    ((a.x.max(b.x).max(c.x).max(0.0) as usize).saturating_add(1)).min(SM),
                );
                let (y0, y1) = (
                    a.y.min(b.y).min(c.y).max(0.0) as usize,
                    ((a.y.max(b.y).max(c.y).max(0.0) as usize).saturating_add(1)).min(SM),
                );
                *work -= x1.saturating_sub(x0) as f64 * y1.saturating_sub(y0) as f64;
                if *work < 0.0 {
                    return Err(Refused::Cover);
                }
                for y in y0..y1 {
                    for x in x0..x1 {
                        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                        let wa = ((b.x - px) * (c.y - py) - (b.y - py) * (c.x - px)) / area;
                        let wb = ((c.x - px) * (a.y - py) - (c.y - py) * (a.x - px)) / area;
                        let wc = 1.0 - wa - wb;
                        if wa >= 0.0 && wb >= 0.0 && wc >= 0.0 {
                            let z = wa * a.z + wb * b.z + wc * c.z;
                            let d = &mut self.shadow[y * SM + x];
                            if z < *d {
                                *d = z;
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// triangles in the picture's pixels, without those nobody can see
    fn triangles<'b>(
        &self,
        us: &'b [[f32; PART_FLOATS]],
        work: &mut f64,
        stop: &Stop,
    ) -> Result<Vec<Tri<'b>>, Refused> {
        let (j, f) = (self.j, self.j.shot);
        let (w, h) = (j.w as f32, j.h as f32);
        let mut tris = vec![];
        for (k, (p, v)) in j.m.parts.iter().zip(j.sk).enumerate() {
            if j.dress.hidden[k] || us[p.mat][3] <= 0.0 {
                continue;
            }
            stop.ok()?;
            let mt = &j.m.mats[p.mat];
            let sp: Vec<(Vec3, f32)> = v
                .iter()
                .map(|(a, _)| {
                    let q = f.vp * a.extend(1.0);
                    (
                        Vec3::new(
                            (q.x / q.w * 0.5 + 0.5) * w,
                            (0.5 - q.y / q.w * 0.5) * h,
                            q.z / q.w,
                        ),
                        1.0 / q.w,
                    )
                })
                .collect();
            // of the whole cell: cells need not be square
            let (sx, sy) = (us[p.mat][6].abs().max(1e-3), us[p.mat][7].abs().max(1e-3));
            let points = mt.tex.map_or(1.0, |t| {
                j.m.images[t].w as f32 * sx * j.m.images[t].h as f32 * sy
            });
            for t in p.idx.as_chunks::<3>().0 {
                let i = [t[0] as usize, t[1] as usize, t[2] as usize];
                let q = [sp[i[0]].0, sp[i[1]].0, sp[i[2]].0];
                let iw = [sp[i[0]].1, sp[i[1]].1, sp[i[2]].1];
                let area =
                    (q[1].x - q[0].x) * (q[2].y - q[0].y) - (q[1].y - q[0].y) * (q[2].x - q[0].x);
                // behind the camera, not a number, turned away, without a surface
                if !(area.is_finite() && iw.iter().all(|w| *w > 0.0 && w.is_finite()))
                    || area >= 0.0 && !mt.double
                    || area == 0.0
                {
                    continue;
                }
                let (x0, x1) = (
                    q[0].x.min(q[1].x).min(q[2].x),
                    q[0].x.max(q[1].x).max(q[2].x),
                );
                let (y0, y1) = (
                    q[0].y.min(q[1].y).min(q[2].y),
                    q[0].y.max(q[1].y).max(q[2].y),
                );
                if x1 < 0.0 || y1 < 0.0 || x0 > w || y0 > h {
                    continue;
                }
                *work -=
                    (x1.min(w) - x0.max(0.0) + 1.0) as f64 * (y1.min(h) - y0.max(0.0) + 1.0) as f64;
                if *work < 0.0 {
                    return Err(Refused::Cover);
                }
                let uv = i.map(|k| Vec2::from(p.verts[k].uv));
                let ua = ((uv[1].x - uv[0].x) * (uv[2].y - uv[0].y)
                    - (uv[1].y - uv[0].y) * (uv[2].x - uv[0].x))
                    .abs()
                    * points;
                let rest = (us[p.mat][PATTERN + 3] > 0.5).then(|| {
                    let k = 1.0 / area;
                    let x = [
                        (q[1].y - q[2].y) * k,
                        (q[2].y - q[0].y) * k,
                        (q[0].y - q[1].y) * k,
                    ];
                    let y = [
                        (q[2].x - q[1].x) * k,
                        (q[0].x - q[2].x) * k,
                        (q[1].x - q[0].x) * k,
                    ];
                    let by = |d: [f32; 3]| [d[0] * iw[0], d[1] * iw[1], d[2] * iw[2]];
                    let form = us[p.mat][PATTERN + 7];
                    let at = i.map(|k| crate::pattern::place(form, p.verts[k].pos, p.verts[k].uv));
                    (at, [by(x), by(y)])
                });
                tris.push(Tri {
                    p: q,
                    iw,
                    wp: i.map(|k| v[k].0),
                    n: i.map(|k| v[k].1),
                    own: (v[i[1]].0 - v[i[0]].0)
                        .cross(v[i[2]].0 - v[i[0]].0)
                        .normalize_or_zero(),
                    uv,
                    col: i.map(|k| p.verts[k].col[0] as f32 / 255.0),
                    tone: i.map(|k| p.verts[k].col[3] as f32 / 255.0),
                    open: i.map(|k| open(&p.verts[k].col, mt.ao)),
                    rest,
                    main: i.map(|k| p.verts[k].col[1] as f32 / 255.0),
                    u: &us[p.mat],
                    tex: mt.tex,
                    lod: 0.5 * (ua / area.abs().max(1e-6)).max(1e-6).log2() - 0.9,
                    blend: mt.alpha == Alpha::Blend,
                    y0,
                    y1,
                });
            }
        }
        Ok(tris)
    }

    /// one band of rows
    fn band(&self, tris: &[Tri], top: usize, out: &mut [Vec4], stop: &Stop) {
        let wu = self.j.w as usize;
        let rows = out.len() / wu;
        let samples: &[(f32, f32)] = if self.j.shot.fx.msaa <= 2 { &S2 } else { &S };
        let mut z = vec![1.0f32; out.len() * 4];
        let mut c = vec![Vec4::ZERO; out.len() * 4];
        for (k, t) in tris.iter().enumerate() {
            if k % 1024 == 0 && stop.stopped() {
                return;
            }
            if t.y1 < top as f32 || t.y0 > (top + rows) as f32 {
                continue;
            }
            let [a, b, d] = t.p;
            let area = (b.x - a.x) * (d.y - a.y) - (b.y - a.y) * (d.x - a.x);
            let x0 = a.x.min(b.x).min(d.x).floor().max(0.0) as usize;
            let x1 = (a.x.max(b.x).max(d.x).ceil().max(0.0) as usize).min(wu);
            let y0 = t.y0.floor().max(top as f32) as usize;
            let y1 = (t.y1.ceil().max(0.0) as usize).min(top + rows);
            let inv = 1.0 / area;
            for y in y0..y1 {
                for x in x0..x1 {
                    let mut mask = 0u8;
                    let (mut sw, mut n) = ([0.0f32; 3], 0.0);
                    for (k, (sx, sy)) in samples.iter().enumerate() {
                        let (px, py) = (x as f32 + sx, y as f32 + sy);
                        let wa = ((b.x - px) * (d.y - py) - (b.y - py) * (d.x - px)) * inv;
                        let wb = ((d.x - px) * (a.y - py) - (d.y - py) * (a.x - px)) * inv;
                        let wc = 1.0 - wa - wb;
                        if wa >= 0.0 && wb >= 0.0 && wc >= 0.0 {
                            let zz = wa * a.z + wb * b.z + wc * d.z;
                            let i = ((y - top) * wu + x) * 4 + k;
                            if zz <= z[i] && zz >= 0.0 {
                                if !t.blend {
                                    z[i] = zz;
                                }
                                mask |= 1 << k;
                                sw[0] += wa;
                                sw[1] += wb;
                                sw[2] += wc;
                                n += 1.0;
                            }
                        }
                    }
                    if mask == 0 {
                        continue;
                    }
                    let q = [
                        sw[0] / n * t.iw[0],
                        sw[1] / n * t.iw[1],
                        sw[2] / n * t.iw[2],
                    ];
                    let s = q[0] + q[1] + q[2];
                    let col = self.shade(t, [q[0] / s, q[1] / s, q[2] / s], s);
                    for k in 0..samples.len() {
                        if mask & 1 << k != 0 {
                            let o = &mut c[((y - top) * wu + x) * 4 + k];
                            *o = if t.blend {
                                col + *o * (1.0 - col.w)
                            } else {
                                col
                            };
                        }
                    }
                }
            }
        }
        for (o, s) in out.iter_mut().zip(c.as_chunks::<4>().0) {
            *o = (s[0] + s[1] + s[2] + s[3]) * (1.0 / samples.len() as f32);
        }
    }

    /// floor shadow, mirror image, and straight alpha with the colours encoded
    fn finish(&self, img: &[Vec4]) -> Vec<u8> {
        let f = self.j.shot;
        let (w, h) = (self.j.w, self.j.h);
        let (wu, hu) = (w as usize, h as usize);
        let inv = f.vp.inverse();
        let foot = f.vp * Vec4::new(0.0, 0.0, 0.0, 1.0);
        let fy = (0.5 - foot.y / foot.w * 0.5) * h as f32;
        let top = f.vp * Vec4::new(0.0, f.mirror_len, 0.0, 1.0);
        let len = fy - (0.5 - top.y / top.w * 0.5) * h as f32;
        let edge = |a: f32, x: f32| {
            let t = (x / a).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let mut out = vec![0u8; wu * hu * 4];
        for y in 0..hu {
            for x in 0..wu {
                let mut under = Vec4::ZERO;
                let far = inv
                    * Vec4::new(
                        (x as f32 + 0.5) / w as f32 * 2.0 - 1.0,
                        1.0 - (y as f32 + 0.5) / h as f32 * 2.0,
                        1.0,
                        1.0,
                    );
                let dir = far.truncate() / far.w - f.eye;
                if dir.y < -1e-5 {
                    let p = f.eye + dir * (f.eye.y / -dir.y);
                    let mut light = 1.0;
                    // the soft spots under the feet and body, then the contact rings
                    for (b, e) in f
                        .blobs
                        .chunks(2)
                        .chain(f.cores.chunks(2))
                        .map(|a| (a[0], a[1]))
                    {
                        let r = Vec2::new(p.x - b[0], p.z - b[1]);
                        let q = Vec2::new(
                            (r.x * e[0] + r.y * e[1]) / b[2],
                            (-r.x * e[1] + r.y * e[0]) / b[3],
                        );
                        let s = (1.0 - q.length_squared()).clamp(0.0, 1.0);
                        // a round hill, or (the disc) a flat middle with a soft border
                        let d = ((1.0 - q.length()) / (1.0 - e[3])).clamp(0.0, 1.0);
                        let k = if e[3] > 0.0 {
                            d * d * (3.0 - 2.0 * d)
                        } else {
                            s * s
                        };
                        light *= 1.0 - e[2] * k;
                    }
                    under = Vec4::new(0.0, 0.0, 0.0, (1.0 - light).clamp(0.0, 1.0));
                }
                let yy = 2.0 * fy - y as f32 - 1.0;
                if f.mirror > 0.0 && y as f32 > fy && yy >= 0.0 {
                    let k = (1.0 - (y as f32 + 0.5 - fy) / len).clamp(0.0, 1.0);
                    let r = img[yy as usize * wu + x] * (f.mirror * k * k * (3.0 - 2.0 * k));
                    under = r + under * (1.0 - r.w);
                }
                let (ux, uy) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
                under *= edge(0.10, ux) * edge(0.10, 1.0 - ux) * edge(0.06, 1.0 - uy);
                let mut fig = img[y * wu + x];
                if f.soft {
                    fig *= edge(0.03, ux) * edge(0.03, 1.0 - ux) * edge(0.015, uy);
                }
                let c = fig + under * (1.0 - fig.w);
                if c.w >= 0.003 {
                    let o = &mut out[(y * wu + x) * 4..][..4];
                    for k in 0..3 {
                        o[k] = enc8(c[k] / c.w);
                    }
                    o[3] = (c.w.min(1.0) * 255.0 + 0.5) as u8;
                }
            }
        }
        out
    }
}

/// One picture: RGBA, straight alpha, colours encoded.
pub fn draw(j: &Job, stop: &Stop) -> Result<Vec<u8>, Refused> {
    let (wu, hu) = (j.w as usize, j.h as usize);
    if wu == 0
        || hu == 0
        || j.dress.hidden.len() != j.m.parts.len()
        || j.sk.len() != j.m.parts.len()
        || j.mips.len() != j.m.images.len()
    {
        return Err(Refused::Failed);
    }
    let mut work = WORK;
    let us: Vec<[f32; PART_FLOATS]> = (0..j.m.mats.len())
        .map(|i| material(j.m, i, j.face, j.dress, j.shot.flat))
        .collect();
    let mut s = Scene {
        j,
        lin: mips::linear(),
        shadow: vec![1.0; SM * SM],
    };
    s.shadow_map(&mut work, stop)?;
    let tris = s.triangles(&us, &mut work, stop)?;
    let mut img = vec![Vec4::ZERO; wu * hu];
    let step = hu.div_ceil(j.threads.max(1) * 4).max(1);
    if j.threads <= 1 {
        for (k, out) in img.chunks_mut(step * wu).enumerate() {
            s.band(&tris, k * step, out, stop);
        }
    } else {
        let jobs = std::sync::Mutex::new(img.chunks_mut(step * wu).enumerate().collect::<Vec<_>>());
        std::thread::scope(|sc| {
            for _ in 0..j.threads {
                sc.spawn(|| {
                    loop {
                        let next = match jobs.lock() {
                            Ok(mut j) => j.pop(),
                            Err(_) => None,
                        };
                        let Some((k, out)) = next else { break };
                        s.band(&tris, k * step, out, stop);
                    }
                });
            }
        });
    }
    stop.ok()?;
    Ok(s.finish(&img))
}
