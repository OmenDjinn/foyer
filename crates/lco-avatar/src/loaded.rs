//! A figure that is ready to be played: the model, and the clips that fit it.
use crate::builtin;
use crate::cover;
use crate::face;
use crate::figure::Dress;
use crate::import;
use crate::model::*;
use crate::plan::ClipInfo;
use crate::pose::{Pose, sample};
use crate::refused::{Refused, Stop};
use crate::retarget::retarget;
use crate::soft::{self, Mips};
use std::sync::{Arc, OnceLock};

/// Where a figure's model comes from.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FileKey {
    /// a body of the built-in figure: "a" or "b"
    Body(&'static str),
    /// a file of the user's folder: its id, and the stamp of what it was when the folder was looked
    /// at (a file that is replaced is another)
    User(String, u64),
}

pub struct Loaded {
    pub key: FileKey,
    pub model: Model,
    pub clips: Vec<Clip>,
    /// the clip a figure stands in whose look names none
    pub stand: Option<usize>,
    pub info: Vec<ClipInfo>,
    /// places that its heaviest face moves
    pub moves: usize,
    mips: OnceLock<Mips>,
    bytes: usize,
}

impl Loaded {
    /// a body of the built-in figure
    pub fn body(which: &'static str, stop: &Stop) -> Result<Loaded, Refused> {
        Loaded::built(which, builtin::file(which), stop)
    }

    /// The same body from other bytes: a build of the scripts that is not taken over yet.
    pub fn built(which: &'static str, data: &[u8], stop: &Stop) -> Result<Loaded, Refused> {
        let m = import::read_builtin(data, stop)?;
        Ok(Loaded::new(FileKey::Body(which), m, vec![]))
    }

    /// A file from outside. `ours` is the built-in figure: a person gets its clips, anything else
    /// plays what it brought along.
    pub fn user(key: FileKey, data: &[u8], ours: &Loaded, stop: &Stop) -> Result<Loaded, Refused> {
        let m = import::read(data, stop)?;
        let mut fitted = vec![];
        if m.humanoid() {
            fitted = retarget(&ours.model, &ours.clips, &m, stop)?;
            cover::check_clips(&m, &fitted, stop)?;
        }
        Ok(Loaded::new(key, m, fitted))
    }

    fn new(key: FileKey, mut m: Model, fitted: Vec<Clip>) -> Loaded {
        let bytes = m.bytes();
        let mut clips = std::mem::take(&mut m.clips);
        if !fitted.is_empty() {
            // a file that brings a clip of one of our names means it; its others are nothing we
            // would know when to play
            let brought = std::mem::take(&mut clips);
            clips = fitted;
            for mut c in brought {
                c.name = c.name.to_lowercase();
                if let Some(k) = clips.iter().position(|x| x.name == c.name) {
                    // when it is played is ours to say, what the face does in it is its own
                    c.says = clips[k].says.clone();
                    clips[k] = c;
                }
            }
        }
        let info = clips
            .iter()
            .map(|c| ClipInfo {
                name: c.name.clone(),
                len: c.len,
                says: c.says.clone(),
                off: false,
            })
            .collect();
        Loaded {
            key,
            stand: builtin::stand(&clips),
            info,
            moves: face::heaviest(&m),
            model: m,
            clips,
            mips: OnceLock::new(),
            bytes,
        }
    }

    /// the pictures' smaller copies, made when somebody needs them
    pub fn mips(&self, stop: &Stop) -> Result<&Mips, Refused> {
        if let Some(m) = self.mips.get() {
            return Ok(m);
        }
        let m = soft::mips_of(&self.model, stop)?;
        Ok(self.mips.get_or_init(|| m))
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// The clip a figure stands in: the one its look names, or the file's. With something in its hand
    /// it is that clip on the feet that leave the hand alone.
    pub fn stand_of(&self, d: &Dress) -> Option<usize> {
        let named = |n: &str| self.clips.iter().position(|c| c.says.stand && c.name == n);
        let stand = d.stand.as_deref().and_then(named).or(self.stand)?;
        let twin = |feet: &str| {
            let base = |i: usize| self.clips[i].name.trim_end_matches("-m");
            (0..self.clips.len()).find(|&i| {
                let says = &self.clips[i].says;
                says.stand && says.feet == feet && base(i) == base(stand)
            })
        };
        let other = d.hold.as_ref().and_then(|h| twin(&h.feet));
        Some(other.unwrap_or(stand))
    }

    /// What a planner has to know of a figure that is dressed like this, and the clip it stands in.
    pub fn clips_of(&self, d: &Dress) -> (Vec<ClipInfo>, Option<usize>) {
        let mut v = self.info.clone();
        for c in &mut v {
            c.off = d.not.contains(&c.name);
        }
        (v, self.stand_of(d))
    }

    /// The pose of a figure that stands still: one moment of its standing clip.
    pub fn stand_pose(&self, d: &Dress) -> Pose {
        let (c, at) = self.stand_at(d);
        self.moment(d, c, at)
    }

    /// The same before it takes in its hand what it holds: the clip alone.
    pub fn stand_clip(&self, d: &Dress) -> Pose {
        let (c, at) = self.stand_at(d);
        self.sampled(c, at)
    }

    /// the clip it stands in, and the moment of it that is its own
    pub(crate) fn stand_at(&self, d: &Dress) -> (Option<usize>, f32) {
        let c = self.stand_of(d);
        let len = c.map_or(0.0, |c| self.clips[c].len);
        (c, d.phase.rem_euclid(len.max(0.01)))
    }

    /// One moment of a clip as this figure does it: with what it has in its hand.
    pub fn moment(&self, d: &Dress, clip: Option<usize>, at: f32) -> Pose {
        let mut p = self.sampled(clip, at);
        self.hold(d, clip, at, &mut p);
        p
    }

    fn sampled(&self, clip: Option<usize>, at: f32) -> Pose {
        let mut p = Pose::rest(&self.model);
        if let Some(c) = clip.and_then(|c| self.clips.get(c)) {
            sample(c, at, &mut p);
        }
        p
    }

    fn hold(&self, d: &Dress, clip: Option<usize>, at: f32, p: &mut Pose) {
        if let Some(h) = &d.hold {
            let c = clip.and_then(|c| self.clips.get(c));
            h.pose(p, c.map_or(h.usual, |c| h.at(c, at)));
        }
    }
}

/// Figures somebody used lately, newest first, up to a number of bytes. One is always kept.
#[derive(Default)]
pub struct Shelf {
    list: Vec<Arc<Loaded>>,
}

impl Shelf {
    pub fn get(&mut self, key: &FileKey) -> Option<Arc<Loaded>> {
        let i = self.list.iter().position(|l| l.key == *key)?;
        let l = self.list.remove(i);
        self.list.insert(0, l.clone());
        Some(l)
    }
    pub fn put(&mut self, l: Arc<Loaded>, most: usize) {
        self.list.retain(|x| x.key != l.key);
        self.list.insert(0, l);
        let mut sum = 0;
        let mut n = 0;
        self.list.retain(|x| {
            sum += x.bytes();
            n += 1;
            n == 1 || sum <= most
        });
    }
    pub fn remove(&mut self, key: &FileKey) {
        self.list.retain(|x| x.key != *key);
    }
    pub fn clear(&mut self) {
        self.list.clear();
    }
    pub fn bytes(&self) -> usize {
        self.list.iter().map(|l| l.bytes()).sum()
    }
    pub fn len(&self) -> usize {
        self.list.len()
    }
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}
