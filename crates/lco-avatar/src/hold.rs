//! What a figure has in its hand. The thing hangs on a bone of its own in the hand; the file says
//! how the arm and the fingers hold it, and how much of that each clip keeps. That is put over the
//! clip as it is played, so one set of clips serves an empty hand and a full one.
use crate::model::Clip;
use crate::pose::Pose;
use glam::{Quat, Vec3};
use std::collections::BTreeMap;

/// How much of a hold a clip keeps, 0 to 1: the arm that holds, the other arm (it helps with a thing
/// for two hands), the thing itself, and how far the arm is raised. A thing at 0 is put away and the
/// fingers are free.
pub type Share = [f32; 4];

/// a thing that is put away is this small: nothing of it is seen, and its normals stay numbers
const AWAY: f32 = 1e-3;

/// Seconds in which the arm goes up once a clip that raises it began, and comes down before it ends:
/// "sit-down", "sit" and "get-up" follow each other without a blend.
const LIFT: f32 = 0.25;

/// a bone's number and its turn against the bone it hangs on, as usual and with the arm raised
pub type Turn = (usize, Quat, Quat);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hold {
    /// the bone the thing hangs on
    pub bone: usize,
    pub arm: Vec<Turn>,
    pub other: Vec<Turn>,
    /// the fingers round the thing
    pub grip: Vec<Turn>,
    /// The feet the figure stands on with it (`Says::feet`): on them the other hand waves, points
    /// and scratches its head, and the holding one need not let go.
    pub feet: String,
    /// for every clip that `clips` does not name
    pub usual: Share,
    pub clips: BTreeMap<String, Share>,
}

impl Hold {
    pub fn of(&self, clip: &str) -> Share {
        self.clips.get(clip).copied().unwrap_or(self.usual)
    }

    /// what a clip keeps at one of its moments
    pub fn at(&self, c: &Clip, at: f32) -> Share {
        let mut s = self.of(&c.name);
        let k = (at.min(c.len - at) / LIFT).clamp(0.0, 1.0);
        s[3] *= k * k * (3.0 - 2.0 * k);
        s
    }

    /// closes the hand and brings the arm up, over whatever the clips did with them
    pub fn pose(&self, p: &mut Pose, s: Share) {
        let mut turn = |list: &[Turn], k: f32| {
            for (i, q, high) in list.iter().filter(|_| k > 0.0) {
                if let Some(r) = p.r.get_mut(*i) {
                    *r = part(*r, part(*q, *high, s[3]), k);
                }
            }
        };
        turn(&self.arm, s[0]);
        turn(&self.other, s[1]);
        turn(&self.grip, s[2]);
        if let Some(b) = p.s.get_mut(self.bone) {
            *b *= Vec3::splat(s[2].max(AWAY));
        }
    }

    /// A lift throws both arms about (`held`), and a thing would hang upside down from the hand: the
    /// arm that has it stays as it was in `before`, and so does the other one of a thing for two
    /// hands.
    pub fn keep(&self, p: &mut Pose, before: &Pose, s: Share) {
        let mut back = |list: &[Turn], k: f32| {
            for (i, ..) in list.iter().filter(|_| k > 0.0) {
                if let (Some(r), Some(was)) = (p.r.get_mut(*i), before.r.get(*i)) {
                    *r = part(*r, *was, k);
                }
            }
        };
        // a clip that swings the arm with the thing in it has the turns that go with the thing
        back(&self.arm, s[0].max(s[2]));
        back(&self.other, s[1]);
    }
}

/// from one turn to another, the short way
fn part(a: Quat, b: Quat, k: f32) -> Quat {
    let b = if a.dot(b) < 0.0 { -b } else { b };
    (a * (1.0 - k) + b * k).normalize()
}

/// `a` on its way to `b`, like the poses of the clips they belong to
pub fn mix(a: Share, b: Share, k: f32) -> Share {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}
