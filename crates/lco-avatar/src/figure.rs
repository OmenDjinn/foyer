//! A model with somebody's choices on it: which parts are hidden, which colours they have, which
//! face, how tall and how broad.
use crate::choices::{CHEST, Look, Rows};
use crate::hold::Hold;
use crate::look::hex;
use crate::model::*;
use crate::pattern;
use crate::pose::Pose;
use glam::{Mat4, Vec2, Vec3};
use std::collections::HashMap;

/// What the choices come to for one model. Small: a few hundred bytes, made anew for every look.
#[derive(Clone, Debug, Default)]
pub struct Dress {
    /// one per part
    pub hidden: Vec<bool>,
    /// one per material, linear; none = the file's own
    pub colors: Vec<Option<[f32; 3]>>,
    /// material -> its place in the picture, when no face says another
    pub uv: HashMap<usize, Vec2>,
    /// material -> what is added to its place, whoever says it
    pub shift: HashMap<usize, Vec2>,
    /// one per material: the pattern on it (`pattern::of`), none when nothing has one
    pub patterns: Vec<pattern::Numbers>,
    /// width, height, depth against the file's
    pub size: Vec3,
    pub head: f32,
    /// node, times its size, metres from its place
    pub bones: Vec<(usize, Vec3, Vec3)>,
    /// the face it wears while nothing else is asked of it
    pub face: Option<String>,
    /// the clip it stands in
    pub stand: Option<String>,
    /// clips that do not go with what it wears
    pub not: Vec<String>,
    /// the whole figure in one dark colour
    pub outline: bool,
    /// degrees it stands turned by, to its left
    pub turn: f32,
    /// seconds into the clip it stands in, at which it stands still
    pub phase: f32,
    /// one per swinging chain of the file: whether it moves
    pub springs: Vec<bool>,
    /// the same where nothing sways (`Fx::sway`): only what hangs free of the body
    pub hangs: Vec<bool>,
    /// what it has in its hand
    pub hold: Option<Hold>,
}

impl Dress {
    /// a figure from outside: everything it has, as it is
    pub fn plain(m: &Model) -> Dress {
        Dress {
            hidden: vec![false; m.parts.len()],
            colors: vec![None; m.mats.len()],
            springs: vec![true; m.springs.springs.len()],
            size: Vec3::ONE,
            head: 1.0,
            ..Dress::default()
        }
    }

    /// Our own figure with a look. Without one it wears what the file says.
    pub fn new(m: &Model, look: Option<&Look>, rows: &Rows) -> Dress {
        let mut d = Dress::plain(m);
        let Some(sets) = &m.sets else { return d };
        let mut on = sets.default.clone();
        let mut worn = None;
        if let Some(l) = look {
            let w = rows.worn(l);
            if !w.parts.is_empty() {
                on = w.parts.clone();
            }
            d.size = Vec3::new(w.wide, w.tall, w.wide);
            d.head = w.head;
            d.face = w.face.clone();
            d.stand = w.stand.clone();
            for (i, mt) in m.mats.iter().enumerate() {
                if !mt.slot.is_empty() {
                    d.colors[i] = w.colors.get(&mt.slot).and_then(|c| hex(c));
                }
                if let Some(o) = w.uv.get(&mt.name) {
                    d.uv.insert(i, Vec2::new(o[0], o[1]));
                }
                if let Some(o) = w.shift.get(&mt.name) {
                    d.shift.insert(i, Vec2::new(o[0], o[1]));
                }
            }
            worn = Some(w);
        }
        d.hidden = hidden(m, sets, &on);
        if let Some(w) = &worn {
            let bones = w.bones(|p| seen(m, &d.hidden, p));
            for (i, n) in m.nodes.iter().enumerate() {
                if let Some(b) = bones.get(n.name.as_str()) {
                    d.bones.push((i, b.scale.into(), b.far.into()));
                }
            }
        }
        // a pattern, a second colour or a print that was chosen
        if let Some(w) = worn
            .filter(|w| !w.pattern.is_empty() || !w.trims.is_empty() || w.uv.contains_key(CHEST))
        {
            d.patterns = pattern::of(m, &d.hidden, &w);
            for (c, mt) in d.colors.iter_mut().zip(&m.mats) {
                if let Some(p) = pattern::print(m, mt, &w) {
                    *c = Some(p.into());
                }
            }
        }
        d.springs = crate::spring::runs(m, sets, &on, true);
        d.hangs = crate::spring::runs(m, sets, &on, false);
        d.not = on
            .iter()
            .filter(|o| seen(m, &d.hidden, o))
            .filter_map(|o| sets.not.get(o))
            .flatten()
            .cloned()
            .collect();
        d.hold = on.iter().find_map(|o| sets.holds.get(o)).cloned();
        d
    }

    /// the figure nobody has chosen yet
    pub fn outline(m: &Model, rows: &Rows) -> Dress {
        Dress {
            outline: true,
            ..Dress::new(m, None, rows)
        }
    }

    /// which chains move, with sway and without
    pub fn swings(&self, sway: bool) -> &[bool] {
        if sway { &self.springs } else { &self.hangs }
    }

    /// changes a pose's bones, after everything else
    pub fn shape(&self, p: &mut Pose) {
        for (i, scale, far) in &self.bones {
            p.s[*i] *= *scale;
            p.t[*i] += *far;
        }
    }

    pub fn root(&self, m: &Model, turn: f32) -> Mat4 {
        let turn = (self.turn + turn).to_radians();
        Mat4::from_rotation_y(turn) * Mat4::from_scale(self.size) * m.root
    }
}

/// Is anything of a worn item drawn? What a longer coat covers whole keeps the figure from nothing.
fn seen(m: &Model, hidden: &[bool], item: &str) -> bool {
    m.parts
        .iter()
        .zip(hidden)
        .any(|(p, off)| !off && p.name.split('/').next() == Some(item))
}

/// Which parts are off. A part "kind:item/piece" belongs to "kind:item"; what is worn hides parts
/// by their whole name or a piece of whatever is worn in a kind by "kind/piece" ("shoes/shaft").
fn hidden(m: &Model, sets: &Sets, on: &[String]) -> Vec<bool> {
    let hides: std::collections::HashSet<&str> = on
        .iter()
        .filter_map(|o| sets.parts.get(o))
        .flatten()
        .map(|s| s.as_str())
        .collect();
    m.parts
        .iter()
        .map(|p| {
            let (item, piece) = p.name.split_once('/').unwrap_or((&p.name, ""));
            let kind = item.split(':').next().unwrap_or("");
            if hides.contains(p.name.as_str())
                || !piece.is_empty() && hides.contains(format!("{kind}/{piece}").as_str())
            {
                return true;
            }
            !on.is_empty() && sets.parts.contains_key(item) && !on.iter().any(|o| o == item)
        })
        .collect()
}
