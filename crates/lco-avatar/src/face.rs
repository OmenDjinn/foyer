//! Faces: named expressions with weights become changed picture offsets of materials and weights of
//! shapes.
use crate::model::*;
use glam::Vec2;
use std::collections::HashMap;

/// what a face changes; empty = the file's own
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Face {
    /// material -> offset, scale
    pub uv: HashMap<usize, (Vec2, Vec2)>,
    /// (mesh, shape) -> weight
    pub shapes: HashMap<(usize, usize), f32>,
    /// where the irises are, -1 to 1: to the figure's left, upwards. Only our own figures' eyes
    /// move this way (their irises are layers of their own); a user's file gets look-left and the
    /// like, or turned eye bones.
    pub gaze: (f32, f32),
}

/// How far the iris of our own figures may go in its cell of the face picture, as shares of the
/// cell (measured from the picture: the iris of the look-left cell is 0.080 to the viewer's right
/// of the open one, that of the look-right cell 0.057 to the left; the white of the eye leaves 0.125
/// and 0.101 on those sides). Up there is 0.016 of white above the iris, and nothing below it.
pub const IRIS_LEFT: f32 = 0.080;
pub const IRIS_RIGHT: f32 = 0.057;
pub const IRIS_UP: f32 = 0.016;
pub const IRIS_DOWN: f32 = 0.008;

/// Is this material the iris of one of our own figures' eyes.
pub fn iris(name: &str) -> bool {
    name.starts_with("face.eyeI")
}

/// Where the picture of an iris moves for a gaze, in shares of its cell: the shift of the offset,
/// for the left eye's picture. Looking to the figure's left moves the iris to the right in the
/// picture (the offset goes down), looking up moves it up (the offset goes up: pictures run
/// downwards). `iris_offset` makes it the shift of one eye in the whole face picture.
pub fn iris_shift(gaze: (f32, f32)) -> Vec2 {
    let (x, y) = (gaze.0.clamp(-1.0, 1.0), gaze.1.clamp(-1.0, 1.0));
    let x = if x >= 0.0 { -x * IRIS_LEFT } else { -x * IRIS_RIGHT };
    let y = if y >= 0.0 { y * IRIS_UP } else { y * IRIS_DOWN };
    Vec2::new(x, y)
}

/// Is this the iris of the right eye: one picture serves both eyes, and the right one has it
/// mirrored (its u runs against x), so the same shift of the offset moved it the other way.
pub fn iris_mirrored(name: &str) -> bool {
    name.starts_with("face.eyeIR")
}

/// The shift of the offset of one iris material in the face picture: `iris_shift` times the size of
/// its cell (`cell` is the material's scale, the size of the cell it shows). The mirrored right eye
/// takes the gaze the other way round, so both eyes look the same way, and each goes further
/// towards its own outer corner than towards the nose (there is more white there).
pub fn iris_offset(name: &str, gaze: (f32, f32), cell: Vec2) -> Vec2 {
    let g = if iris_mirrored(name) {
        (-gaze.0, gaze.1)
    } else {
        gaze
    };
    iris_shift(g) * cell
}

/// Does this expression have the eyes: does it bind something that a blink binds too (the
/// materials of the picture, or the shapes of a file), or one of the eye layers of our own
/// figures. A mouth or a brow does not, so a blink goes on under it.
pub fn owns_eyes(m: &Model, name: &str) -> bool {
    let Some(e) = m.exprs.get(name) else {
        return false;
    };
    let eye = |mat: usize| {
        m.mats.get(mat).is_some_and(|x| {
            ["face.eyeW", "face.eyeI", "face.eyeL"]
                .iter()
                .any(|p| x.name.starts_with(p))
        })
    };
    if e.uv.iter().any(|u| eye(u.0)) {
        return true;
    }
    let Some(b) = m.exprs.get("blink") else {
        return false;
    };
    e.uv.iter().any(|u| b.uv.iter().any(|v| v.0 == u.0))
        || e.shapes
            .iter()
            .any(|s| b.shapes.iter().any(|v| (v.0, v.1) == (s.0, s.1)))
}

/// Several expressions at once; the later one wins a material that both want.
pub fn face(m: &Model, want: &[(&str, f32)]) -> Face {
    let mut f = Face::default();
    for (n, w) in want {
        let Some(e) = m.exprs.get(*n) else { continue };
        let w = if e.binary {
            if *w > 0.5 { 1.0 } else { 0.0 }
        } else {
            w.clamp(0.0, 1.0)
        };
        if w.is_nan() || w <= 0.0 {
            continue;
        }
        for &(mesh, i, k) in &e.shapes {
            *f.shapes.entry((mesh, i)).or_insert(0.0) += k * w;
        }
        for &(mat, o, s) in &e.uv {
            f.uv.insert(mat, (o * w, Vec2::ONE.lerp(s, w)));
        }
    }
    f
}

/// How many places the heaviest face of a model moves.
pub fn heaviest(m: &Model) -> usize {
    let mut of: HashMap<(usize, usize), usize> = HashMap::new();
    for p in &m.parts {
        for (i, d) in &p.shapes {
            *of.entry((p.mesh, *i)).or_insert(0) += d.len();
        }
    }
    m.exprs
        .values()
        .map(|e| {
            e.shapes
                .iter()
                .map(|s| of.get(&(s.0, s.1)).copied().unwrap_or(0))
                .sum()
        })
        .max()
        .unwrap_or(0)
}

/// the places of every part that a face moves
pub fn shape(m: &Model, f: &Face) -> Vec<Option<Vec<[f32; 3]>>> {
    m.parts
        .iter()
        .map(|p| {
            let on: Vec<(&Vec<[f32; 3]>, f32)> = p
                .shapes
                .iter()
                .filter_map(|(i, d)| {
                    Some((
                        d,
                        f.shapes
                            .get(&(p.mesh, *i))
                            .filter(|x| **x != 0.0)?
                            .clamp(-1.0, 1.0),
                    ))
                })
                .collect();
            if on.is_empty() {
                return None;
            }
            let mut v: Vec<[f32; 3]> = p.verts.iter().map(|v| v.pos).collect();
            for (d, k) in on {
                for (a, d) in v.iter_mut().zip(d) {
                    for c in 0..3 {
                        a[c] += d[c] * k;
                    }
                }
            }
            Some(v)
        })
        .collect()
}
