//! Whole-garment patterns: stripes, hoops, checks, dots and camouflage on the main cloth of a top or a bottom, in the
//! garment's two colours. Nothing is painted and no vertex carries more than before: the pattern is worked out for each
//! pixel from where the cloth lies in the rest pose (the vertices' own places, before the bones), so it stays on the
//! cloth whatever the figure does and whatever its size is. `paint` here and `pattern` in shade.wgsl are the same sums
//! with the same numbers (tests/avatar_shader.rs, tests/avatar_gpu.rs). Which cloth takes it is found in cloth.rs.
//!
//! In the rest pose the arms point to the sides and the legs hang down. A garment is therefore taken as tubes: the
//! trunk, two sleeves and two legs (a skirt is a trunk). A tube has a way along it (`s`, metres from its hem or cuff:
//! hoops) and a way round it (`v`, counted in repeats: stripes). Where two tubes meet nothing is cut in half: a thin plain
//! line runs along the armhole, dots that do not fit are left out, and the legs' stripes meet in a gap on the seam.
use crate::choices::{CHEST, Worn};
use crate::cloth::{Cut, PRINT};
use crate::look::{PART_FLOATS, PATTERN, hex, item};
use crate::model::{Material, Model};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::{PI, TAU};

/// The patterns by the names that rows.json has for them; the shader counts them from 1.
pub const KINDS: [&str; 5] = ["stripes", "hoops", "checks", "dots", "camo"];
/// One more kind, which no row offers: all of the cloth that takes a pattern has the second colour (a cap's peak).
const PIECE: f32 = 6.0;

/// repeats round a trunk, round a sleeve and round a leg: of stripes and checks, and of dots
const ROUND: [[f32; 3]; 2] = [[12.0, 5.0, 6.0], [8.0, 4.0, 4.0]];
/// metres of a repeat along a tube: of hoops and checks, and of dots
const ALONG: [f32; 2] = [0.072, 0.112];
/// how far above the hem the middle of the first row of dots lies
const FIRST: f32 = 0.035;
/// half the width and half the depth of a trunk, and the radius of a leg
const TRUNK: [f32; 2] = [0.160, 0.125];
const LEG: f32 = 0.078;
/// half the thickness of a sleeve where it is sewn on; how softly the armhole bends there; half the width of its seam
const PIT: f32 = 0.075;
const BEND: f32 = 0.035;
const SEAM: f32 = 0.005;
/// A skirt: how deep it is for its width (at the waist, and how much more that gets with the square of the metres below
/// it), how far behind the middle it hangs, and its mean radius at the waist and for each metre below (as it is worn: it
/// swings out there, some 1.4 times as wide as the model is).
const FLARE: [f32; 2] = [0.72, 5.0];
const HANG: f32 = 0.017;
const GIRTH: [f32; 2] = [0.13, 0.42];
/// how much of the way from the chest to the ridge of the shoulders counts as way along the trunk
const RIDGE: f32 = 0.7;
/// A hood that is up is a tube again, over the shoulders: how far above their joints it turns back into one (from, to);
/// and from which height above them no cloth is a sleeve, however wide it is. Any other top has neither (`Print::high`).
const HOOD: [f32; 2] = [0.09, 0.20];
const NECK: f32 = 0.085;
/// a dot's radius, metres
const DOT: f32 = 0.0235;
/// how round the corners of the plain patch behind a print are
const CORNER: f32 = 0.014;
/// how many knots of the camouflage's noise there are in a metre: across, up, front to back
const BLOTCH: [f32; 3] = [19.5, 25.5, 19.5];
/// Where its patches of a middle tone, of a dark first colour and of the second one begin; and how much of the cloth is
/// then left in the first colour (the dark patches counted for what they hold of it), in the middle tone and in the second.
const PATCH: [f32; 3] = [0.60, 0.60, 0.56];
const MEAN: [f32; 3] = [0.424, 0.124, 0.352];

/// The numbers of a pattern in a material's uniform:
///  0  the second colour (linear), the kind (0 = plain)
///  4  where the limb begins (the left arm's or leg's joint in the rest pose), what the garment is made of (0 a trunk with
///     sleeves, 0.25 one with its hood up, 0.5 a long coat, 1 legs, 2 a skirt, -1 a poncho: one flat cloth over trunk and arms)
///  8  the first colour, how high the hem ends (the rows begin there)
/// 12  the plain patch behind the print on the chest (or the strip with the buttons): its middle and half its size (x, y;
///     no size = none)
/// 16  the one on the back: the height of its middle, half its size; then where a sleeve's cuff begins (|x|), or how high
///     the waistband does
pub type Numbers = [f32; 20];

/// what a step of hue or saturation counts for beside one of lightness
const HUE: f32 = 1.4;
/// how far apart (OKLab, `far`) the two colours of a pattern are at least: when the second one was chosen, and when it is only
/// the usual one of the first (most trousers have a tone of the same colour there)
const CHOSEN: f32 = 0.22;
const USUAL: f32 = 0.28;
/// and what is printed on plain cloth
const PRINTED: f32 = 0.16;

/// The numbers of every material of a model for a look; empty when nothing of it has a pattern.
pub fn of(m: &Model, hidden: &[bool], w: &Worn) -> Vec<Numbers> {
    // (only our own figure knows its cloth)
    if m.cuts.len() != m.parts.len() {
        return vec![];
    }
    let shown = |i: usize| {
        m.parts
            .iter()
            .zip(&m.cuts)
            .enumerate()
            .filter(move |(k, (p, _))| p.mat == i && !hidden.get(*k).copied().unwrap_or(false))
            .map(|(_, (_, c))| c)
    };
    let one = |(i, mt): (usize, &Material)| {
        if !shown(i).any(|c| c.on) {
            return None;
        }
        let slot = mt.slot.strip_suffix('2').unwrap_or(&mt.slot);
        if slot == "hat" {
            let b = Vec3::from(w.trims.contains("hat2").then(|| hex(&w.colors["hat2"]))??);
            let mut u = [0.0; 20];
            u[..4].copy_from_slice(&b.extend(PIECE).to_array());
            return Some(u);
        }
        let kind = w.pattern.get(slot)?;
        let kind = KINDS.iter().position(|k| k == kind)?;
        let (a, b) = colors(m, slot, w);
        let need = if w.trims.contains(&format!("{slot}2")) {
            CHOSEN
        } else {
            USUAL
        };
        let b = apart(a, b, need);
        let (at, form) = if slot == "top" {
            let form = match item(m, hidden, i).trim_start_matches("top:") {
                "poncho" => -1.0,
                "hood" => 0.25,
                "trench" => COAT,
                _ => 0.0,
            };
            (shoulder(m), form)
        } else if item(m, hidden, i).ends_with("skirt") {
            (shoulder(m), 2.0)
        } else {
            (hip(m), 1.0)
        };
        let of = |i: &usize| {
            m.mats[*i]
                .slot
                .strip_suffix('2')
                .unwrap_or(&m.mats[*i].slot)
                == slot
        };
        let e = ends((0..m.mats.len()).filter(of).flat_map(shown), slot == "top");
        let [front, rear] = e.plain;
        Some([
            b.x,
            b.y,
            b.z,
            (kind + 1) as f32,
            at.x.abs(),
            at.y,
            at.z,
            form,
            a.x,
            a.y,
            a.z,
            e.hem,
            front[0],
            front[1],
            front[2],
            front[3],
            rear[1],
            rear[2],
            rear[3],
            e.end,
        ])
    };
    let all: Vec<_> = m.mats.iter().enumerate().map(one).collect();
    if all.iter().all(Option::is_none) {
        return vec![];
    }
    all.into_iter().map(Option::unwrap_or_default).collect()
}

/// the two colours of a garment: the look's, or the file's
fn colors(m: &Model, slot: &str, w: &Worn) -> (Vec3, Vec3) {
    let of = |slot: &str| match w.colors.get(slot).and_then(|c| hex(c)) {
        Some(c) => Some(c.into()),
        None => m
            .mats
            .iter()
            .find(|x| x.slot == slot && !x.name.starts_with(PRINT))
            .map(|x| x.color.truncate()),
    };
    (
        of(slot).unwrap_or(Vec3::splat(0.8)),
        of(&format!("{slot}2")).unwrap_or(Vec3::splat(0.8)),
    )
}

/// The colour of what is printed on a top (or a bottom), when it is not simply the second one. On cloth with a pattern
/// the print has the pattern's second colour and lies on a plain patch of the first; on plain cloth a second colour
/// that somebody chose is moved just far enough from the first one to be read, and so is the usual one when somebody
/// chose the print.
pub fn print(m: &Model, mt: &Material, w: &Worn) -> Option<Vec3> {
    let slot = mt
        .slot
        .strip_suffix('2')
        .filter(|_| mt.name.starts_with(PRINT))?;
    let chosen = w.trims.contains(&mt.slot);
    let need = match (w.pattern.contains_key(slot), chosen) {
        (true, true) => CHOSEN,
        (true, false) => USUAL,
        (false, true) => PRINTED,
        (false, false) if mt.name == CHEST => PRINTED,
        (false, false) => return None,
    };
    let (a, b) = colors(m, slot, w);
    Some(apart(a, b, need)).filter(|c| *c != b)
}

/// where the rows of a garment's pattern begin and end
struct Ends {
    hem: f32,
    end: f32,
    /// middle and half size (x, y) of the plain patches
    plain: [[f32; 4]; 2],
}

fn ends<'a>(cuts: impl Iterator<Item = &'a Cut>, top: bool) -> Ends {
    let cuts: Vec<&Cut> = cuts.collect();
    let main = || cuts.iter().filter(|c| c.on);
    let low = main().fold(f32::MAX, |x, c| x.min(c.lo.y));
    let high = main().fold(f32::MIN, |x, c| x.max(c.hi.y));
    let wide = main().fold(0.0f32, |x, c| x.max(c.hi.x));
    let rings = || cuts.iter().flat_map(|c| &c.rings);
    let mid = |r: &[Vec3; 2]| (r[0] + r[1]) * 0.5;
    let hem = rings()
        .filter(|r| mid(r).y < low + 0.14)
        .fold(low, |x, r| x.max(r[1].y));
    let end = if top {
        rings()
            .filter(|r| r[0].x > 0.2)
            .fold(wide, |x, r| x.min(r[0].x))
    } else {
        rings()
            .filter(|r| mid(r).y > high - 0.1)
            .fold(high, |x, r| x.min(r[0].y))
    };
    let plain = [0, 1].map(|k| {
        let of = cuts.iter().find_map(|c| c.plain[k]);
        of.map_or([0.0; 4], |[lo, hi]| {
            let (mid, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
            // (the back's has no place for a middle beside x = 0: it is made to reach as far to both sides)
            match k {
                0 => [mid.x, mid.y, half.x, half.y],
                _ => [0.0, mid.y, half.x + mid.x.abs(), half.y],
            }
        })
    });
    Ends { hem, end, plain }
}

// ---- colours

/// OKLab: lightness (0 to 1), and the two numbers that hold hue and saturation
fn lab(c: Vec3) -> Vec3 {
    let c = c.max(Vec3::ZERO);
    let v = Vec3::new(
        c.dot(Vec3::new(0.412_221_46, 0.536_332_55, 0.051_445_995)),
        c.dot(Vec3::new(0.211_903_5, 0.680_699_5, 0.107_396_96)),
        c.dot(Vec3::new(0.088_302_46, 0.281_718_85, 0.629_978_7)),
    );
    let v = Vec3::new(v.x.cbrt(), v.y.cbrt(), v.z.cbrt());
    Vec3::new(
        v.dot(Vec3::new(0.210_454_26, 0.793_617_8, -0.004_072_047)),
        v.dot(Vec3::new(1.977_998_5, -2.428_592_2, 0.450_593_7)),
        v.dot(Vec3::new(0.025_904_037, 0.782_771_77, -0.808_675_77)),
    )
}

fn unlab(l: Vec3) -> Vec3 {
    let v = Vec3::new(
        l.dot(Vec3::new(1.0, 0.396_337_78, 0.215_803_76)),
        l.dot(Vec3::new(1.0, -0.105_561_346, -0.063_854_17)),
        l.dot(Vec3::new(1.0, -0.089_484_18, -1.291_485_5)),
    );
    let v = v * v * v;
    Vec3::new(
        v.dot(Vec3::new(4.076_741_7, -3.307_711_6, 0.230_969_94)),
        v.dot(Vec3::new(-1.268_438, 2.609_757_4, -0.341_319_38)),
        v.dot(Vec3::new(-0.004_196_086_3, -0.703_418_6, 1.707_614_7)),
    )
}

/// how far apart two colours look; another hue is seen more easily than another lightness
fn far(a: Vec3, b: Vec3) -> f32 {
    ((b - a) * Vec3::new(1.0, HUE, HUE)).length()
}

/// The second colour `b` beside the first one `a`, at least `need` from it (`far`). One that is nearer keeps its hue and
/// its saturation and gets lighter or darker: the way it already lies from the first, or the other way when there is no
/// room. (Only where the screen has no such colour it gets paler.)
pub fn apart(a: Vec3, b: Vec3, need: f32) -> Vec3 {
    let (x, y) = (lab(a), lab(b));
    if far(x, y) >= need {
        return b;
    }
    let d = y - x;
    let go = (need * need - HUE * HUE * d.yz().length_squared())
        .max(0.0)
        .sqrt();
    let to = |by: f32| {
        let at = |k: f32| Vec3::new((x.x + by).clamp(0.14, 0.97), y.y * k, y.z * k);
        let shown = |k: f32| {
            let c = unlab(at(k));
            c.min_element() > -1e-3 && c.max_element() < 1.001
        };
        let (mut lo, mut hi) = (0.0, 1.0);
        if shown(1.0) {
            lo = 1.0;
        }
        while lo < 1.0 && hi - lo > 1e-3 {
            let k = (lo + hi) * 0.5;
            if shown(k) { lo = k } else { hi = k }
        }
        at(lo)
    };
    let up = if d.x.abs() > 0.02 {
        d.x > 0.0
    } else {
        x.x < 0.5
    };
    let (on, back) = if up {
        (to(go), to(-go))
    } else {
        (to(-go), to(go))
    };
    // a light red is pink, which is another colour to the eye
    let pink = |c: Vec3| c.x > 0.62 && c.y > 0.08 && c.y > c.z;
    let c = if far(x, on) < far(x, back) - 0.04 || pink(on) && far(x, back) > need - 0.04 {
        back
    } else {
        on
    };
    unlab(c).clamp(Vec3::ZERO, Vec3::ONE)
}

/// a tone that looks as far from the one as from the other
fn half(a: Vec3, b: Vec3) -> Vec3 {
    let eye = |c: Vec3| c.max(Vec3::ZERO).powf(0.5);
    let c = (eye(a) + eye(b)) * 0.5;
    c * c
}

// ---- places

/// where a bone lies in the rest pose, in the space of the vertices
fn joint(m: &Model, bone: &str) -> Option<Vec3> {
    let n = *m.human.get(bone)?;
    let (_, back) = m.palette.iter().find(|p| p.0 == n)?;
    Some(back.inverse().w_axis.truncate()).filter(|p| p.is_finite())
}

pub(crate) fn shoulder(m: &Model) -> Vec3 {
    joint(m, "leftUpperArm").unwrap_or(Vec3::new(0.134, 1.083, -0.014))
}

fn hip(m: &Model) -> Vec3 {
    joint(m, "leftUpperLeg").unwrap_or(Vec3::new(0.078, 0.705, 0.0))
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// how fast `smooth` rises there
fn slope(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    6.0 * t * (1.0 - t) / (b - a)
}

/// How much of the second colour a row of equal stripes has at `x` (1 = a repeat, the first colour in the middle of it)
/// when a pixel covers `f` of a repeat: sharp edges as wide as the pixel, and the mean of both colours where a
/// stripe is smaller than two pixels.
fn wave(x: f32, f: f32) -> f32 {
    let d = 0.25 - ((x - x.floor()) - 0.5).abs();
    let c = (d / f.max(1e-4) + 0.5).clamp(0.0, 1.0);
    c + (0.5 - c) * smooth(0.25, 0.5, f)
}

/// a place on a tube: along (metres from the hem or the cuff), round (repeats), how fast both change over the cloth, and
/// how many metres a repeat round it is
struct Tube {
    s: f32,
    v: f32,
    gs: Vec3,
    gv: Vec3,
    wide: f32,
}

/// What a long coat is made of (`Print::form`). It is worn with the legs apart, and the front between them is folded up in the
/// rest pose: no sum over the rest pose finds a stripe's width there. So its file says how far each point is worn from its
/// place in the rest pose (post.py, WORN: x and z in place of the picture coordinates, which it has no use for), and the
/// pattern counts from there (`place`).
pub(crate) const COAT: f32 = 0.5;

/// where the pattern of a material with these numbers looks for a point of the cloth
pub(crate) fn place(form: f32, pos: [f32; 3], uv: [f32; 2]) -> Vec3 {
    let out = if form == COAT { uv } else { [0.0; 2] };
    Vec3::from(pos) + Vec3::new(out[0], 0.0, out[1])
}

/// what `paint` reads out of the uniform
struct Print<'a> {
    kind: f32,
    form: f32,
    at: Vec3,
    n: &'a [f32],
}

impl Print<'_> {
    fn round(&self, tube: usize) -> f32 {
        ROUND[(self.kind > 3.5) as usize][tube]
    }

    /// what `HOOD` and `NECK` are counted from: the shoulder's joint, out of reach for a top with nothing round the head
    fn high(&self) -> f32 {
        let none = self.form == 0.0 || self.form == COAT;
        self.at.y + if none { 10.0 } else { 0.0 }
    }

    fn trunk(&self, q: Vec3) -> Tube {
        let at = self.at;
        let to = self.round(0) / TAU;
        let side = if q.x < 0.0 { -1.0 } else { 1.0 };
        let back = if q.z < 0.0 { -1.0 } else { 1.0 };
        let (x, y) = (q.x.abs() / TRUNK[0], q.z / TRUNK[1]);
        // round the tube by its angle, and by plain width where it opens to the shoulders
        let r = (x * x + y * y).max(1e-4);
        let flat = if q.z < 0.0 { PI - x } else { x };
        let turned = x.atan2(y);
        let (lo, hi) = (at.y - 0.09, at.y + 0.02);
        // (a hood that is up goes round the head by its angle again; a poncho is flat cloth from hem to hem)
        let (from, to_) = (self.high() + HOOD[0], self.high() + HOOD[1]);
        let open = 1.0 - smooth(from, to_, q.y);
        let shut = -slope(from, to_, q.y);
        let (k, dk) = if self.form < 0.0 {
            (1.0, 0.0)
        } else {
            let k = smooth(lo, hi, q.y);
            (k * open, slope(lo, hi, q.y) * open + k * shut)
        };
        let gx = y / r + (back - y / r) * k;
        let gy = (flat - turned) * dk;
        let gz = -x / r * (1.0 - k);
        // over the shoulders the cloth lies flat: there the way along it goes on to the ridge
        let up = ((q.y - (at.y - 0.05)) / 0.11).clamp(0.0, 1.0);
        let ridge = RIDGE * up * up * (3.0 - 2.0 * up);
        let h = ridge * open;
        let dh = RIDGE * up * (1.0 - up) * 6.0 / 0.11 * open + ridge * shut;
        let deep = TRUNK[1] - 0.01 - q.z.abs();
        let gv = Vec3::new(gx * side / TRUNK[0], gy, gz / TRUNK[1]) * to;
        Tube {
            s: q.y + deep * h - self.n[11],
            v: (turned + (flat - turned) * k) * to,
            gs: Vec3::new(0.0, 1.0 + deep * dh, -back * h),
            gv,
            wide: 1.0 / gv.length().max(1e-3),
        }
    }

    fn leg(&self, q: Vec3) -> Tube {
        let at = self.at;
        let to = self.round(2) / TAU;
        let side = if q.x < 0.0 { -1.0 } else { 1.0 };
        let off = q.x.abs() - at.x;
        let turn = if off < 0.0 { -side } else { side };
        let back = if q.z < at.z { -1.0 } else { 1.0 };
        let (x, y) = (off.abs() / LEG, (q.z - at.z).abs() / LEG);
        let r = (x * x + y * y).max(1e-4);
        let a = x.atan2(y);
        let (mut turned, mut gx, mut gy, mut gz) = (a, y / r, 0.0, -x / r);
        if off < 0.0 {
            // Above the crotch the two legs are sewn to one another in front and behind, where only a part of each is
            // left. What is left takes up a whole number of stripes less: they meet in a gap on the seam (of dots: in
            // the middle of one).
            let (lo, hi) = (at.y - 0.16, at.y - 0.06);
            let k = smooth(lo, hi, q.y);
            let c = at.x / LEG;
            let f = c.atan2(y).max(1e-3);
            let t = if self.kind > 3.5 { 0.25 } else { 1.0 / 3.0 } * PI / f;
            turned += (a * t - a) * k;
            gx += (gx * t - gx) * k;
            gy = (a * t - a) * back * slope(lo, hi, q.y);
            let gf = c / (c * c + y * y).max(1e-4);
            gz += (gz * t + a * t * gf / f - gz) * k;
        }
        let gv = Vec3::new(back * gx * turn / LEG, gy, gz / LEG) * to;
        Tube {
            s: q.y - self.n[11],
            v: if back < 0.0 { PI - turned } else { turned } * to,
            gs: Vec3::Y,
            gv,
            wide: 1.0 / gv.length().max(1e-3),
        }
    }

    /// (its waist is at the waistband's lower edge)
    fn skirt(&self, q: Vec3) -> Tube {
        let to = self.round(0) / TAU;
        let side = if q.x < 0.0 { -1.0 } else { 1.0 };
        let down = (self.n[19] - q.y).clamp(0.0, 1.0);
        let deep = FLARE[0] + FLARE[1] * down * down;
        let (x, y) = (q.x.abs(), (q.z + HANG) / deep);
        let r = (x * x + y * y).max(1e-5);
        // (it is no circle: the second term makes the repeats equally wide in front and at the sides)
        let e = (1.0 - deep) / (1.0 + deep);
        let g = Vec3::new(y * side, -2.0 * x * y * FLARE[1] * down / deep, -x / deep);
        Tube {
            s: q.y - self.n[11],
            v: (x.atan2(y) + e * x * y / r) * to,
            gs: Vec3::Y,
            gv: g * ((1.0 + e * (y * y - x * x) / r) * to / r),
            wide: (GIRTH[0] + GIRTH[1] * down) / to,
        }
    }

    /// a sleeve: along the arm, and round it from its upper side
    fn sleeve(&self, q: Vec3) -> Tube {
        let to = self.round(1) / TAU;
        let (y, z) = (q.y - self.at.y, q.z - self.at.z);
        let back = if z < 0.0 { -1.0 } else { 1.0 };
        let r = (y * y + z * z).max(1e-5);
        Tube {
            s: self.n[19] - q.x.abs(),
            // (a stripe of the second colour runs down the outside)
            v: z.abs().atan2(y) * to + 0.5,
            gs: Vec3::new(if q.x < 0.0 { 1.0 } else { -1.0 }, 0.0, 0.0),
            gv: Vec3::new(0.0, -z.abs(), y * back) * (to / r),
            wide: r.sqrt() / to,
        }
    }

    /// How far a place is beyond the armhole (metres, below 0 on the trunk), and which way it gets farther: the sleeve
    /// begins behind the shoulder's joint, and under the arm the farther out the lower; beside the neck it ends, so a hood
    /// is no sleeve. A poncho has none.
    fn hole(&self, q: Vec3) -> (f32, Vec3) {
        if self.form < 0.0 {
            return (-1.0, Vec3::X);
        }
        let l = self.at.y - PIT + 0.5 * BEND - q.y;
        let d = (l / BEND).clamp(0.0, 1.0);
        let low = 0.5 * BEND * d * d + (l - BEND).max(0.0);
        let over = (q.y - self.high() - NECK).max(0.0);
        let d = if over > 0.0 { -1.0 } else { d };
        let n = 1.0 / (1.0 + 4.0 * d * d).sqrt();
        let side = if q.x < 0.0 { -1.0 } else { 1.0 };
        (
            (q.x.abs() - self.at.x - 2.0 * (low + over)) * n,
            Vec3::new(side, 2.0 * d, 0.0) * n,
        )
    }

    /// how far a place is from the plain patch behind a print (metres, below 0 on it)
    fn patch(&self, q: Vec3) -> f32 {
        let n = self.n;
        let (mid, size) = if q.z < 0.0 {
            (Vec2::new(0.0, n[16]), Vec2::new(n[17], n[18]))
        } else {
            (Vec2::new(n[12], n[13]), Vec2::new(n[14], n[15]))
        };
        if size.x <= 0.0 {
            return 1.0;
        }
        let d = (q.truncate() - mid).abs() - size + CORNER;
        d.max(Vec2::ZERO).length() + d.max_element().min(0.0) - CORNER
    }

    /// How much of the middle tone and how much of the second colour there is at a place of a tube; `arm` is 1 on a
    /// sleeve, -1 on the trunk of a top and 0 elsewhere.
    fn share(&self, q: Vec3, t: &Tube, arm: f32, dx: Vec3, dy: Vec3) -> Vec2 {
        let fs = Vec2::new(dx.dot(t.gs), dy.dot(t.gs)).length();
        let fv = Vec2::new(dx.dot(t.gv), dy.dot(t.gv)).length();
        if self.kind < 3.5 {
            let v = wave(t.v, fv);
            let s = wave(t.s / ALONG[0] - 0.25, fs / ALONG[0]);
            return match self.kind {
                k if k < 1.5 => Vec2::new(0.0, v),
                k if k < 2.5 => Vec2::new(0.0, s),
                _ => Vec2::new(v + s - 2.0 * v * s, v * s),
            };
        }
        // dots: two grids, one in the gaps of the other, round whatever the width of the tube is
        let one = Vec2::new(t.wide, ALONG[1]);
        let p = Vec2::new(t.v, (t.s - FIRST) / ALONG[1]);
        let of = |o: f32| {
            let c = p + o;
            (c - (c + 0.5).floor()) * one
        };
        let (e, g) = (of(0.0), of(0.5));
        let near = if e.length_squared() < g.length_squared() {
            e
        } else {
            g
        };
        // where its middle lies: one that has no room up to the armhole, the waistband or a print is left out
        let mid = q
            - t.gv * (near.x / t.wide / t.gv.length_squared().max(1e-6))
            - t.gs * (near.y / t.gs.length_squared().max(1e-6));
        let room = if arm == 0.0 {
            self.n[19] - mid.y
        } else {
            (arm * self.hole(mid).0).min(self.patch(mid))
        };
        let dot = DOT * (5.0 * room / DOT - 4.0).clamp(0.0, 1.0);
        let far = near.length();
        let f = (near * Vec2::new(fv * t.wide, fs)).length() / far.max(1e-5);
        let c = ((dot - far) / f.max(1e-5) + 0.5).clamp(0.0, 1.0) * (dot / f.max(1e-5)).min(1.0);
        let mean = (TAU * dot * dot / (t.wide * ALONG[1])).min(1.0);
        Vec2::new(
            0.0,
            c + (mean - c) * smooth(0.25, 0.5, fv.max(fs / ALONG[1])),
        )
    }
}

/// three numbers of 0 to 1 for a knot of the camouflage's noise
fn knot(x: i32, y: i32, z: i32) -> Vec3 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ (z as u32).wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    Vec3::new(
        (h & 1023) as f32,
        (h >> 10 & 1023) as f32,
        (h >> 20 & 1023) as f32,
    ) / 1023.0
}

fn noise(p: Vec3) -> Vec3 {
    let c = p.floor();
    let f = p - c;
    let f = f * f * (3.0 - 2.0 * f);
    let (x, y, z) = (c.x as i32, c.y as i32, c.z as i32);
    let line = |y: i32, z: i32| knot(x, y, z).lerp(knot(x.wrapping_add(1), y, z), f.x);
    let face = |z: i32| line(y, z).lerp(line(y.wrapping_add(1), z), f.y);
    face(z).lerp(face(z.wrapping_add(1)), f.z)
}

/// camouflage: patches of the second colour, of a dark first one and of one between the two on the first
fn camo(a: Vec3, b: Vec3, q: Vec3, dx: Vec3, dy: Vec3) -> Vec3 {
    let p = q * Vec3::from(BLOTCH);
    let n = noise(p) * 0.8 + noise(p * 2.3 + 17.0) * 0.2;
    let f = (dx * Vec3::from(BLOTCH))
        .length()
        .max((dy * Vec3::from(BLOTCH)).length());
    let e = (f * 0.6).clamp(0.004, 0.5);
    let edge = |x: f32, at: f32| ((x - at) / e + 0.5).clamp(0.0, 1.0);
    let mid = half(a, b);
    let c = a
        .lerp(mid, edge(n.x, PATCH[0]))
        .lerp(a * 0.42, edge(n.y, PATCH[1]))
        .lerp(b, edge(n.z, PATCH[2]));
    let mean = a * MEAN[0] + mid * MEAN[1] + b * MEAN[2];
    c.lerp(mean, smooth(0.5, 1.0, f))
}

/// The colour of patterned cloth at `q` (its place in the rest pose); `dx` and `dy` are how far a pixel to the right
/// and one down lie from there.
pub fn paint(u: &[f32; PART_FLOATS], q: Vec3, dx: Vec3, dy: Vec3) -> Vec3 {
    let n = &u[PATTERN..];
    let (a, b) = (Vec3::from_slice(&n[8..]), Vec3::from_slice(n));
    let p = Print {
        kind: n[3],
        form: n[7],
        at: Vec3::from_slice(&n[4..]),
        n,
    };
    if p.kind > 5.5 {
        return b;
    }
    let c = if p.kind > 4.5 {
        camo(a, b, q, dx, dy)
    } else {
        let mut t = Vec2::ZERO;
        if p.form > 1.5 {
            t = p.share(q, &p.skirt(q), 0.0, dx, dy);
        } else if p.form > 0.5 {
            t = p.share(q, &p.leg(q), 0.0, dx, dy);
        } else {
            let (far, g) = p.hole(q);
            let f = Vec2::new(dx.dot(g), dy.dot(g)).length().max(1e-6);
            let on = (far / f + 0.5).clamp(0.0, 1.0);
            if on < 1.0 {
                t = p.share(q, &p.trunk(q), -1.0, dx, dy);
            }
            if on > 0.0 {
                t = t.lerp(p.share(q, &p.sleeve(q), 1.0, dx, dy), on);
            }
            // the plain line along the armhole
            let line = (far + 0.5 * f).min(SEAM) - (far - 0.5 * f).max(-SEAM);
            t *= 1.0 - (line / f).clamp(0.0, 1.0);
        }
        a * (1.0 - t.x - t.y) + half(a, b) * t.x + b * t.y
    };
    let f = dx.truncate().length().max(dy.truncate().length());
    let plain = (0.5 - p.patch(q) / f.max(1e-6)).clamp(0.0, 1.0);
    c.lerp(a, plain)
}
