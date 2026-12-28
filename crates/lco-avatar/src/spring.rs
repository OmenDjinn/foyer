//! Hair, skirts, scarves and strings that swing: the step of VRM 1.0's SpringBone (as UniVRM does
//! it) on the bones of a pose. A chain is a list of bones that hang from each other. The end of each
//! piece (the next bone's place) is pushed on by its own speed (less its drag), by the pull back to
//! where the pose has it (stiffness), by gravity, and out of the balls and capsules of the
//! colliders; its length is kept, and the bone is turned from where the pose has the piece to
//! where the end now is.
//!
//! It works on the pose after the clip and every layer, and before the palette, so the card and
//! the CPU draw the same. It has a clock of its own that goes in steps of 1/60 s (a frame of 1/144
//! s often makes none), so the same times give the same bones, whatever the frame rate. It works in
//! the figure's own space turned the way the figure stands: a figure that turns on the spot leaves
//! its hair behind for a moment, a figure that is made smaller or broader does not change the
//! chains. The bones of a running chain belong to the chains: a clip that keys one of them is
//! overwritten (the shipped clips never do). No allocation after `new`.
use crate::model::*;
use crate::pose::Pose;
use glam::{Mat4, Quat, Vec3};

/// seconds of one step
pub const STEP: f64 = 1.0 / 60.0;
/// steps one picture makes at most; a longer wait is let go (the hair does not hurry to catch up)
pub const MOST_STEPS: usize = 4;
/// seconds without a picture after which the chains begin again: they do not know what happened
pub const GAP: f64 = 0.5;
/// seconds that the clock may step back without the chains beginning again
pub const BACK: f64 = 0.05;
/// metres that the place a chain hangs from may move between two pictures: more is a jump (the
/// figure was put somewhere else), and the chains begin again
pub const JUMP: f32 = 0.6;
/// steps that a chain that begins again hangs by itself (a second): what it comes to is the picture
/// of a still, and of the first picture of a figure that moves
pub const SETTLE: usize = 60;

/// Chains that stay still under a hat: the bun and the puffs are not drawn then (a hat hides the
/// hair above its line), so there is nothing to swing.
const UNDER_HAT: [&str; 2] = ["hair:bun", "hair:puffs"];

/// Garments that hang free of the body. Without their chains they stand out like a board in a bow
/// and go through the floor when the figure sits, so theirs move even where nothing else sways.
const HANGS: [&str; 4] = ["scarf:cape", "top:poncho", "top:trench", "bottom:longskirt"];

/// Which chains of a figure's file move for what it wears: those that belong to a worn part (the
/// file's `LCO_avatar.springs`), but not those under a hat. `sway`: hair and close cloth too, and
/// not only what hangs free.
pub fn runs(m: &Model, sets: &Sets, on: &[String], sway: bool) -> Vec<bool> {
    let mut run = vec![false; m.springs.springs.len()];
    let hat = on.iter().any(|o| o.starts_with("hat:"));
    for o in on {
        if hat && UNDER_HAT.contains(&o.as_str()) || !sway && !HANGS.contains(&o.as_str()) {
            continue;
        }
        for &i in sets.springs.get(o).into_iter().flatten() {
            if let Some(r) = run.get_mut(i) {
                *r = true;
            }
        }
    }
    run
}

/// one piece of a chain: a bone, and the bone it hangs from the end of
struct Seg {
    node: usize,
    child: usize,
    radius: f32,
    /// pull back to the pose in one step
    stiff: f32,
    /// gravity in one step
    pull: Vec3,
    drag: f32,
    /// where the end is, and was a step ago
    cur: Vec3,
    prev: Vec3,
    /// the bone's own turn as the last step left it
    r: Quat,
}

struct Chain {
    first: usize,
    end: usize,
    /// what the first bone hangs from
    parent: usize,
    /// numbers in `Springs::hits`
    cols: Vec<usize>,
    /// where the first bone was in the last picture
    anchor: Vec3,
}

/// a ball (both ends alike) or a capsule, on a bone
struct Ball {
    node: usize,
    off: Vec3,
    tail: Vec3,
    radius: f32,
}

#[derive(Clone, Copy, Default)]
struct Hit {
    a: Vec3,
    b: Vec3,
    r: f32,
}

/// The swinging of one figure that is drawn.
pub struct Springs {
    /// the turn that puts the file's figure on its feet, facing the viewer
    base: Quat,
    /// `JUMP` in the file's own units
    jump: f32,
    chains: Vec<Chain>,
    segs: Vec<Seg>,
    balls: Vec<Ball>,
    hits: Vec<Hit>,
    /// the bones that the chains and balls hang from, parents first
    need: Vec<usize>,
    /// their places and turns in the space of the step
    world: Vec<(Mat4, Quat)>,
    last: Option<f64>,
    acc: f64,
}

fn local(p: &Pose, i: usize, head: (usize, f32)) -> Mat4 {
    local_with(p, i, p.r[i], head)
}

impl Springs {
    /// `run`: which of the file's chains move (`runs`). Nothing is allocated for none. Of two chains
    /// on the same bones (`vrm::springs`) the first one moves them.
    pub fn new(m: &Model, run: &[bool]) -> Springs {
        let mut me = Springs {
            base: Quat::IDENTITY,
            jump: JUMP,
            chains: vec![],
            segs: vec![],
            balls: vec![],
            hits: vec![],
            need: vec![],
            world: vec![],
            last: None,
            acc: 0.0,
        };
        let mut ball_at: Vec<Option<usize>> = vec![None; m.springs.colliders.len()];
        let mut marked = vec![false; m.nodes.len()];
        let mut held = std::collections::HashSet::new();
        let mark = |mut i: usize, marked: &mut Vec<bool>| {
            while i != NONE && !marked[i] {
                marked[i] = true;
                i = m.nodes[i].parent;
            }
        };
        for (n, sp) in m.springs.springs.iter().enumerate() {
            if !run.get(n).copied().unwrap_or(false) || sp.joints.len() < 2 {
                continue;
            }
            if !held.insert(sp.joints[0].node) {
                continue;
            }
            let first = me.segs.len();
            for w in sp.joints.windows(2) {
                let j = &w[0];
                me.segs.push(Seg {
                    node: j.node,
                    child: w[1].node,
                    radius: j.radius,
                    stiff: j.stiffness * STEP as f32,
                    pull: j.dir * (j.gravity * STEP as f32),
                    drag: j.drag,
                    cur: Vec3::ZERO,
                    prev: Vec3::ZERO,
                    r: Quat::IDENTITY,
                });
            }
            let parent = m.nodes[sp.joints[0].node].parent;
            mark(parent, &mut marked);
            let mut cols = vec![];
            for &c in &sp.colliders {
                let Some(b) = m.springs.colliders.get(c) else {
                    continue;
                };
                let k = *ball_at[c].get_or_insert_with(|| {
                    mark(b.node, &mut marked);
                    me.balls.push(Ball {
                        node: b.node,
                        off: b.offset,
                        tail: b.tail,
                        radius: b.radius,
                    });
                    me.balls.len() - 1
                });
                cols.push(k);
            }
            me.chains.push(Chain {
                first,
                end: me.segs.len(),
                parent,
                cols,
                anchor: Vec3::splat(f32::NAN),
            });
        }
        if me.chains.is_empty() {
            return me;
        }
        me.need = m.order.iter().copied().filter(|&i| marked[i]).collect();
        me.world = vec![(Mat4::IDENTITY, Quat::IDENTITY); m.nodes.len()];
        me.hits = vec![Hit::default(); me.balls.len()];
        let (k, q, _) = m.root.to_scale_rotation_translation();
        if q.is_finite() && q.length_squared() > 1e-6 {
            me.base = q.normalize();
        }
        // gravity points down in the figure's upright frame, the file's lengths are in file units
        for s in &mut me.segs {
            s.pull = me.base * s.pull;
        }
        if k.x.is_finite() && k.x > 1e-6 {
            me.jump = JUMP / k.x;
        }
        me
    }

    /// Moves the chains for the time `time` (seconds, from any start: the place's clock) and puts
    /// their bones into the pose. `turn`: degrees that the picture turns the figure by, `head`: its
    /// bone and size. A first call, a wait of more than `GAP` and a time that goes back or is not
    /// a number make the chains begin again.
    pub fn apply(&mut self, m: &Model, p: &mut Pose, turn: f32, head: (usize, f32), time: f64) {
        if self.chains.is_empty() {
            return;
        }
        let steps = match self.last {
            // a small step back (a second Play on the same clock) is no time at all
            Some(t) if (-BACK..=GAP).contains(&(time - t)) => {
                self.acc += (time - t).max(0.0);
                let n = (self.acc / STEP) as usize;
                self.acc -= n as f64 * STEP;
                Some(n.min(MOST_STEPS))
            }
            _ => None,
        };
        self.last = time.is_finite().then_some(time);
        if steps != Some(0) {
            let space = Quat::from_rotation_y(turn.to_radians()) * self.base;
            let room = (Mat4::from_quat(space), space);
            self.look(m, p, head, room);
            let jumped = self.jumped(p, head, room);
            match steps {
                Some(n) if !jumped => {
                    for _ in 0..n {
                        self.pass(p, head, room, true);
                    }
                }
                _ => {
                    self.acc = 0.0;
                    self.pass(p, head, room, false);
                    for _ in 0..SETTLE {
                        self.pass(p, head, room, true);
                    }
                }
            }
        }
        for s in &self.segs {
            p.r[s.node] = s.r;
        }
    }

    /// places of what the chains hang from and of the colliders, as the pose has them
    fn look(&mut self, m: &Model, p: &Pose, head: (usize, f32), room: (Mat4, Quat)) {
        for &i in &self.need {
            let l = local(p, i, head);
            self.world[i] = match m.nodes[i].parent {
                NONE => (room.0 * l, room.1 * p.r[i]),
                q => (self.world[q].0 * l, self.world[q].1 * p.r[i]),
            };
        }
        for (b, h) in self.balls.iter().zip(self.hits.iter_mut()) {
            let w = self.world[b.node].0;
            *h = Hit {
                a: w.transform_point3(b.off),
                b: w.transform_point3(b.tail),
                r: b.radius * w.x_axis.length(),
            };
        }
    }

    /// whether a chain hangs from a place that is far from where it was
    fn jumped(&mut self, p: &Pose, head: (usize, f32), room: (Mat4, Quat)) -> bool {
        let mut far = false;
        for c in &mut self.chains {
            let up = match c.parent {
                NONE => room.0,
                q => self.world[q].0,
            };
            let at = (up * local(p, self.segs[c.first].node, head))
                .w_axis
                .truncate();
            far |= (at - c.anchor).length() > self.jump;
            c.anchor = at;
        }
        far
    }

    /// One step of every chain. `sim` false only puts the chains where the pose has them.
    fn pass(&mut self, p: &Pose, head: (usize, f32), room: (Mat4, Quat), sim: bool) {
        for c in &self.chains {
            let (mut pw, mut qp) = match c.parent {
                NONE => room,
                q => self.world[q],
            };
            for s in &mut self.segs[c.first..c.end] {
                let r_in = p.r[s.node];
                let w_in = pw * local(p, s.node, head);
                let pos = w_in.w_axis.truncate();
                let rest = w_in.transform_point3(p.t[s.child]);
                let along = rest - pos;
                let len = along.length();
                if !sim || len < 1e-6 || !len.is_finite() {
                    s.cur = rest;
                    s.prev = rest;
                    s.r = r_in;
                    pw = w_in;
                    qp *= r_in;
                    continue;
                }
                let d0 = along / len;
                let toward = |v: Vec3| pos + v.try_normalize().unwrap_or(d0) * len;
                let mut next = s.cur + (s.cur - s.prev) * (1.0 - s.drag) + d0 * s.stiff + s.pull;
                next = toward(next - pos);
                for &k in &c.cols {
                    let h = self.hits[k];
                    let ab = h.b - h.a;
                    let l2 = ab.length_squared();
                    let t = if l2 > 1e-12 {
                        ((next - h.a).dot(ab) / l2).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let (mid, reach) = (h.a + ab * t, h.r + s.radius);
                    let v = next - mid;
                    if v.length_squared() < reach * reach {
                        next = toward(mid + v.try_normalize().unwrap_or(d0) * reach - pos);
                    }
                }
                if !next.is_finite() {
                    next = rest;
                    s.cur = rest;
                }
                s.prev = s.cur;
                s.cur = next;
                let now = (next - pos) / len;
                let turned = Quat::from_rotation_arc(d0, now) * (qp * r_in);
                let r = (qp.inverse() * turned).normalize();
                s.r = if r.is_finite() { r } else { r_in };
                pw *= local_with(p, s.node, s.r, head);
                qp *= s.r;
            }
        }
    }
}

fn local_with(p: &Pose, i: usize, r: Quat, head: (usize, f32)) -> Mat4 {
    let s = if i == head.0 { p.s[i] * head.1 } else { p.s[i] };
    Mat4::from_scale_rotation_translation(s, r, p.t[i])
}
