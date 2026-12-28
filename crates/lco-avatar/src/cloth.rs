//! Which cloth of our own clothes takes a pattern (pattern.rs), found out once when the built-in figure is read. A
//! garment's file says nothing about its hems, cuffs, waistbands and collars, but they are pieces of cloth of their own:
//! narrow rings. They stay plain. The answer is a byte of each vertex (COLOR_0.g, which means nothing else on our own
//! cloth: 255 = takes the pattern, 0 = stays as it is), and `Cut`, which says where the garment's pieces lie: a pattern's
//! rows begin at the hem and at the cuffs, and what is printed on the chest lies on a plain patch.
use crate::model::{Material, Model, Part};
use crate::refused::{Refused, Stop};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::HashMap;

/// Where the pieces of one part of the figure lie (rest pose, metres).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cut {
    /// does a pattern go on some of it
    pub on: bool,
    pub lo: Vec3,
    pub hi: Vec3,
    /// the corners of its narrow rings: hems, cuffs, waistbands
    pub rings: Vec<[Vec3; 2]>,
    /// the corners of what the pattern leaves out in front and behind: the cloth under the largest print there, and the strip
    /// with a shirt's buttons
    pub plain: [Option<[Vec3; 2]>; 2],
}

/// what a material is to a garment
#[derive(Clone, Copy, PartialEq)]
enum Role {
    /// the main cloth of a top or a bottom
    Main,
    /// the cloth in the second colour
    Second,
    Print,
    /// a hat whose second colour also goes on its peak or its turn-up
    Hat,
    None,
}

/// what is printed on a garment has a material of this name
pub const PRINT: &str = "print.";
/// The hats that show their second colour on a piece of the main cloth. (A bucket hat has a band of its own for it.)
const HATS: [&str; 2] = ["hat:cap", "hat:beanie"];

fn role(mt: &Material, part: &str) -> Role {
    if mt.kind != "cloth" {
        return Role::None;
    }
    match mt.slot.as_str() {
        "top2" | "bottom2" if mt.name.starts_with(PRINT) => Role::Print,
        _ if !mt.ao => Role::None,
        "top" | "bottom" => Role::Main,
        "top2" | "bottom2" => Role::Second,
        "hat" if HATS.contains(&part.split('/').next().unwrap_or(part)) => Role::Hat,
        _ => Role::None,
    }
}

/// Says for the clothes of the built-in figure which vertices take a pattern, and fills in `Model::cuts`. A user's file is
/// never looked at: nothing of it can carry a pattern.
pub fn mark(m: &mut Model, stop: &Stop) -> Result<(), Refused> {
    if m.sets.is_none() {
        return Ok(());
    }
    let shoulder = crate::pattern::shoulder(m);
    let mut cuts = Vec::with_capacity(m.parts.len());
    for p in &mut m.parts {
        stop.ok()?;
        let mt = &m.mats[p.mat];
        cuts.push(match role(mt, &p.name) {
            Role::None => Cut::default(),
            role => one(p, role, mt.slot.starts_with("top"), shoulder, stop)?,
        });
    }
    m.cuts = cuts;
    Ok(())
}

fn one(p: &mut Part, role: Role, top: bool, shoulder: Vec3, stop: &Stop) -> Result<Cut, Refused> {
    let (of, pieces) = pieces(p, if role == Role::Second { RIB } else { BAND }, stop)?;
    let mut cut = Cut::default();
    let mut all = p.verts.iter().map(|v| Vec3::from(v.pos));
    let Some(first) = all.next() else {
        return Ok(cut);
    };
    (cut.lo, cut.hi) = all.fold((first, first), |b, q| (b.0.min(q), b.1.max(q)));
    if role == Role::Print {
        for (k, side) in cut.plain.iter_mut().enumerate() {
            let here = |x: &&Piece| (x.lo.z + x.hi.z < 0.0) == (k == 1);
            *side = pieces
                .iter()
                .filter(here)
                .max_by_key(|x| x.tris)
                .map(|x| [x.lo - MARGIN, x.hi + MARGIN]);
        }
        return Ok(cut);
    }
    cut.rings = pieces
        .iter()
        .filter(|x| x.ring)
        .map(|x| [x.lo, x.hi])
        .collect();
    if role == Role::Main && top {
        let strip = pieces.iter().find(|x| x.placket());
        cut.plain[0] = strip.map(|x| [x.lo, x.hi]);
    }
    // (of the main cloth, on the second: the emblem on the fan T-shirt, and the panel jacket's stripe in front and behind)
    let badge = |x: &Piece| match p.name.as_str() {
        "top:fan" => x.hi.x - x.lo.x < 0.16,
        "top:paneljacket" => x.hi.y - x.lo.y < 0.12 && (x.lo.x + x.hi.x).abs() < 0.02,
        _ => false,
    };
    // of a hat, the piece on the head: the one that reaches the highest
    let crown = (0..pieces.len()).max_by(|a, b| pieces[*a].hi.y.total_cmp(&pieces[*b].hi.y));
    let takes = |i: usize, x: &Piece| match role {
        Role::Main => !(x.ring || top && (x.collar(shoulder) || x.placket() || badge(x))),
        // the long stripe down the side of a leg: the pattern goes on over it
        Role::Second => !top && !x.ring && x.hi.y - x.lo.y > 0.3,
        _ => Some(i) != crown,
    };
    let takes: Vec<bool> = pieces
        .iter()
        .enumerate()
        .map(|(i, x)| takes(i, x))
        .collect();
    let mut on: Vec<bool> = of.iter().map(|k| takes[*k]).collect();
    let mut across = vec![];
    if role == Role::Main {
        across = sewn(p, &of, &pieces, &mut on, stop)?;
    }
    cut.on = on.contains(&true);
    write(p, &on);
    for (i, far) in across {
        halve(p, i, far);
    }
    Ok(cut)
}

/// Writes the answer into the vertices. One that belongs to triangles of both kinds becomes two: the border between
/// them runs along the edges of the mesh and never through a triangle.
fn write(p: &mut Part, on: &[bool]) {
    let mut seen = vec![[false; 2]; p.verts.len()];
    for (t, on) in p.idx.as_chunks::<3>().0.iter().zip(on) {
        for v in t {
            seen[*v as usize][*on as usize] = true;
        }
    }
    for (v, seen) in p.verts.iter_mut().zip(&seen) {
        v.col[1] = if seen[0] { 0 } else { 255 };
    }
    // (none of our clothes has shapes, whose lists would have to grow as well)
    if !p.shapes.is_empty() {
        return;
    }
    let mut twin: HashMap<u32, u32> = HashMap::new();
    for (t, on) in p.idx.as_chunks_mut::<3>().0.iter_mut().zip(on) {
        for v in t.iter_mut().filter(|v| *on && seen[**v as usize][0]) {
            let verts = &mut p.verts;
            *v = *twin.entry(*v).or_insert_with(|| {
                let mut w = verts[*v as usize];
                w.col[1] = 255;
                verts.push(w);
                verts.len() as u32 - 1
            });
        }
    }
}

/// A triangle that lies half on a hem and half on the cloth above it: it gets corners of its own whose bytes pass the
/// middle (where a pixel takes the pattern) at the border, which its three corners are so `far` above.
fn halve(p: &mut Part, i: usize, far: [f32; 3]) {
    let t = [0, 1, 2].map(|k| p.idx[i * 3 + k]);
    let most = far.iter().fold(1e-6f32, |x, d| x.max(d.abs()));
    for (k, v) in t.into_iter().enumerate() {
        let mut w = p.verts[v as usize];
        w.col[1] = (127.5 + 127.5 * far[k] / most).round() as u8;
        p.idx[i * 3 + k] = p.verts.len() as u32;
        p.verts.push(w);
    }
}

/// a piece of cloth: triangles that hang together by whole edges
struct Piece {
    lo: Vec3,
    hi: Vec3,
    tris: usize,
    ring: bool,
}

/// a ring of cloth is at most this wide, metres: of the main cloth, and a rib knitted on
const BAND: f32 = 0.066;
const RIB: f32 = 0.09;
/// a ring goes all the way round: something of it is in every one of so many equal angles about its middle (but one, where
/// a jacket is open)
const ROUND: u32 = 16;
/// how far the plain cloth behind a print reaches beyond it
const MARGIN: f32 = 0.012;
/// how much of a ring's area a lid may be
const LID: f32 = 0.78;
/// how often `Stop` is asked, in triangles
const ASK: usize = 512;

impl Piece {
    fn collar(&self, shoulder: Vec3) -> bool {
        self.lo.y > shoulder.y
            && self.hi.y - self.lo.y < 0.14
            && (self.lo.x + self.hi.x).abs() < 0.02
    }
    /// the strip down the front that has the buttons
    fn placket(&self) -> bool {
        self.lo.x > -0.02 && self.hi.x < 0.02 && self.hi.y - self.lo.y > 0.2
    }
}

/// the place of every vertex, with those of one place under one number (their normals differ)
fn places(p: &Part) -> Vec<u32> {
    let mut places: HashMap<[u32; 3], u32> = HashMap::new();
    p.verts
        .iter()
        .enumerate()
        .map(|(i, v)| *places.entry(v.pos.map(f32::to_bits)).or_insert(i as u32))
        .collect()
}

/// The pieces of a part, and which one each triangle belongs to. (Two pieces may touch in a point.)
fn pieces(p: &Part, band: f32, stop: &Stop) -> Result<(Vec<usize>, Vec<Piece>), Refused> {
    fn root(up: &mut [usize], mut i: usize) -> usize {
        while up[i] != i {
            up[i] = up[up[i]];
            i = up[i];
        }
        i
    }
    let one = places(p);
    let tris = p.idx.as_chunks::<3>().0;
    let mut up: Vec<usize> = (0..tris.len()).collect();
    let mut edges: HashMap<[u32; 2], (usize, usize, usize)> = HashMap::new();
    for (i, t) in tris.iter().enumerate() {
        if i % ASK == 0 {
            stop.ok()?;
        }
        for k in 0..3 {
            let (a, b) = (one[t[k] as usize], one[t[(k + 1) % 3] as usize]);
            let e = edges.entry([a.min(b), a.max(b)]).or_insert((i, i, 0));
            (e.1, e.2) = (i, e.2 + 1);
        }
    }
    // (an edge of more than two triangles is where two pieces happen to touch)
    for (i, j, _) in edges.into_values().filter(|e| e.2 == 2) {
        let (i, j) = (root(&mut up, i), root(&mut up, j));
        up[i] = j;
    }
    // the pieces in the order of their first triangles
    let mut number: HashMap<usize, usize> = HashMap::new();
    let mut of = Vec::with_capacity(tris.len());
    let mut all: Vec<Piece> = vec![];
    for (i, t) in tris.iter().enumerate() {
        if i % ASK == 0 {
            stop.ok()?;
        }
        let k = *number.entry(root(&mut up, i)).or_insert(all.len());
        let [a, b, c] = corners(p, t);
        let (lo, hi) = (a.min(b).min(c), a.max(b).max(c));
        match all.get_mut(k) {
            Some(x) => (x.lo, x.hi, x.tris) = (x.lo.min(lo), x.hi.max(hi), x.tris + 1),
            None => all.push(Piece {
                lo,
                hi,
                tris: 1,
                ring: false,
            }),
        }
        of.push(k);
    }
    rings(p, &of, &mut all, band, stop)?;
    Ok((of, all))
}

fn corners(p: &Part, t: &[u32; 3]) -> [Vec3; 3] {
    t.map(|v| p.verts[v as usize].pos.into())
}

/// Finds the rings: narrow one way, wide the two others, all the way round, and nothing over the middle but a lid (which
/// keeps one from looking into the clothes). What lies flat, like a pocket, is no ring.
fn rings(p: &Part, of: &[usize], all: &mut [Piece], band: f32, stop: &Stop) -> Result<(), Refused> {
    /// of a piece: the angles it has something in, whether its middle is covered, its area, and that seen from its narrow side
    #[derive(Clone, Default)]
    struct Seen {
        round: u32,
        over: bool,
        area: f32,
        flat: f32,
    }
    let mut seen = vec![Seen::default(); all.len()];
    for x in all.iter_mut() {
        let e = x.hi - x.lo;
        let mid = e.element_sum() - e.min_element() - e.max_element();
        // (nothing goes round from left to right and up and down: that is a pocket)
        x.ring = e.min_element() < band && e.min_element() * 1.15 < mid && thin(e) < 2;
    }
    for (i, (t, k)) in p.idx.as_chunks::<3>().0.iter().zip(of).enumerate() {
        if i % ASK == 0 {
            stop.ok()?;
        }
        let (x, s) = (&all[*k], &mut seen[*k]);
        if !x.ring {
            continue;
        }
        let n = thin(x.hi - x.lo);
        let (mid, half) = ((x.lo + x.hi) * 0.5, (x.hi - x.lo) * 0.5);
        let at = corners(p, t);
        let face = (at[1] - at[0]).cross(at[2] - at[0]);
        s.area += face.length();
        s.flat += face[n].abs();
        let [a, b, c] = at.map(|q| {
            let q = (q - mid) / half.max(Vec3::splat(1e-6));
            Vec2::new(q[(n + 1) % 3], q[(n + 2) % 3])
        });
        for q in [a, b, c, (a + b) * 0.5, (b + c) * 0.5, (c + a) * 0.5] {
            let turn = q.y.atan2(q.x) / std::f32::consts::TAU + 0.5;
            s.round |= 1 << ((turn * ROUND as f32) as u32).min(ROUND - 1);
        }
        // (a triangle that stands upright has no area here and covers nothing)
        let (d, e, f) = (a.perp_dot(b), b.perp_dot(c), c.perp_dot(a));
        let over = d.min(e).min(f) >= 0.0 || d.max(e).max(f) <= 0.0;
        s.over |= over && (d + e + f).abs() > 1e-3;
    }
    for (x, s) in all.iter_mut().zip(seen) {
        x.ring &= s.round.count_ones() + 1 >= ROUND && (!s.over || s.flat < LID * s.area);
    }
    Ok(())
}

/// the axis along which something reaches the least
fn thin(e: Vec3) -> usize {
    match (e.x <= e.y && e.x <= e.z, e.y <= e.z) {
        (true, _) => 0,
        (_, true) => 1,
        _ => 2,
    }
}

const FLIP: Vec3 = Vec3::new(-1.0, 1.0, 1.0);

/// Where the thinning of the mesh has sewn a cuff or a hem to the cloth beside it, it is no piece of its own. The ring of
/// the other arm or leg says which triangles it has: each is what the nearest one there is (the nearest that faces the
/// same way: a hem lies on the cloth under it). Gives back the triangles that reach from the hem far up the leg, and how far
/// each of their corners is above the hem's edge.
fn sewn(
    p: &Part,
    of: &[usize],
    all: &[Piece],
    on: &mut [bool],
    stop: &Stop,
) -> Result<Vec<(usize, [f32; 3])>, Refused> {
    // the rings by the place of their middle, to find the one of the other side
    const CELL: f32 = 0.02;
    let mid = |x: &Piece| (x.lo + x.hi) * 0.5;
    let cell = |q: Vec3| (q / CELL).floor().to_array().map(|x| x as i32);
    let mut at: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
    for (k, x) in all.iter().enumerate().filter(|(_, x)| x.ring) {
        at.entry(cell(mid(x))).or_default().push(k);
    }
    let other = |x: &Piece| {
        let (a, b) = (x.lo * FLIP, x.hi * FLIP);
        let (lo, hi) = (a.min(b), a.max(b));
        let c = cell((lo + hi) * 0.5);
        let near = (0..27).filter_map(|i| {
            let by = [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1];
            at.get(&std::array::from_fn(|k| c[k].saturating_add(by[k])))
        });
        // (one that has too many beside it is not of ours)
        near.flatten()
            .take(64)
            .any(|k| all[*k].lo.distance(lo) + all[*k].hi.distance(hi) < CELL)
    };
    let tris = p.idx.as_chunks::<3>().0;
    let mut across = vec![];
    let alone = all
        .iter()
        .enumerate()
        .filter(|(_, x)| x.ring && (x.lo.x > -0.02 || x.hi.x < 0.02));
    for (k, x) in alone {
        stop.ok()?;
        if other(x) {
            continue;
        }
        let (a, b) = (x.lo * FLIP, x.hi * FLIP);
        let (lo, hi) = (a.min(b), a.max(b));
        let within =
            |q: Vec3, lo: Vec3, hi: Vec3, by: f32| q.cmpge(lo - by).all() && q.cmple(hi + by).all();
        let middle = |t: &[u32; 3]| corners(p, t).iter().sum::<Vec3>() / 3.0;
        let face = |t: &[u32; 3]| {
            let [a, b, c] = corners(p, t);
            (b - a).cross(c - a).normalize_or_zero()
        };
        let twins: Vec<(Vec3, Vec3, bool)> = tris
            .iter()
            .zip(of)
            .map(|(t, k)| (middle(t), face(t), all[*k].ring))
            .filter(|t| within(t.0, x.lo, x.hi, 0.02))
            // (where the legs touch, what is asked about lies here as well and is no answer)
            .filter(|t| t.2 || !within(t.0, lo, hi, 0.002))
            .collect();
        // the upper edge of the hem near a place: it is lower at the outside of the leg than between the legs
        let hem = tris.iter().zip(of).filter(|(_, of)| **of == k);
        let hem: Vec<Vec3> = hem.flat_map(|(t, _)| corners(p, t)).collect();
        let edge = |q: Vec3| {
            let slope = |a: &Vec3| a.y - 0.3 * (a.xz() - (q * FLIP).xz()).length();
            hem.iter().map(slope).fold(lo.y, f32::max)
        };
        for (i, t) in tris.iter().enumerate() {
            let q = middle(t);
            if all[of[i]].ring || !within(q, lo, hi.with_y(hi.y + 0.1), 0.002) {
                continue;
            }
            stop.ok()?;
            if thin(hi - lo) == 1 && face(t).y.abs() < 0.5 {
                let far = corners(p, t).map(|q| q.y - edge(q));
                if far.iter().any(|d| *d < -0.003) && far.iter().any(|d| *d > 0.03) {
                    across.push((i, far));
                    continue;
                }
            }
            if !within(q, lo, hi, 0.002) {
                continue;
            }
            let (q, n) = (q * FLIP, face(t) * FLIP);
            let far =
                |t: &(Vec3, Vec3, bool)| t.0.distance_squared(q) + t.1.distance_squared(n) * 2e-5;
            let near = twins.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
            if near.is_some_and(|t| t.2) {
                on[i] = false;
            }
        }
    }
    Ok(across)
}
