//! What a figure does when nobody tells it anything: calm, then a move, then calm again. Everything
//! comes out of a seed (the name of the place) and the time, so it is the same on every machine, no
//! two places move in step, and a test can look at ten minutes of it.
use crate::model::Says;
use std::collections::VecDeque;

/// FNV-1a: the seed of a name
pub fn hash(s: &str) -> u64 {
    hash_bytes(s.as_bytes())
}

pub fn hash_bytes(s: &[u8]) -> u64 {
    s.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// splitmix64's last step: well-spread numbers out of neighbouring ones
pub fn mix(x: u64) -> u64 {
    let x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// A row of numbers out of a seed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(mix(seed))
    }
    pub fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        mix(self.0)
    }
    /// 0 to n - 1; 0 for n = 0
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.roll() % n as u64) as usize
        }
    }
    /// 0.0 to below 1.0
    pub fn part(&mut self) -> f64 {
        (self.roll() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// What the planner knows of a clip.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipInfo {
    pub name: String,
    pub len: f32,
    pub says: Says,
    /// it does not go with what the figure wears: nobody plays it
    pub off: bool,
}

/// seconds of a cross-fade
pub const FADE: f64 = 0.3;
/// of one between two clips that fit each other, when the first is not at its right place
pub const SNAP: f64 = 0.12;
/// how far from that place still counts as there
const NEAR: f64 = 0.05;
/// a loop that another clip leads into runs at least this long by itself
const STAY: f64 = 2.0;
/// a clip of at least this many seconds is a long one
pub const LONG: f32 = 4.0;
/// Calm is two to four of these (or of the standing clip's length, if that is shorter): 3 to 6 s.
/// The plan's "two to four loops" with a loop of 7 s would be up to half a minute; measured in the
/// original: 2 to 6 s.
const UNIT: f64 = 1.5;
/// nobody plays these by himself: they answer something, or belong to the line-up
const ASKED: &[&str] = &["wave", "cheer", "thumb", "sit", "walk", "leave"];
/// these come in by themselves, but only as rare moves (`RARES`): never in the ordinary round of idle
/// ones, and never to a figure that is held or dozes
const RARE_ONLY: &[&str] = &["sneeze", "stumble"];
/// what goes over the ground, in files that do not say so
const GOES: &[&str] = &["walk", "leave"];
/// a pose and not a clip
const NEVER: &[&str] = &["model"];
/// behind a clip's name: the same on the other feet, to the other side, both
const OTHERS: &[&str] = &["-m", "-2", "-2-m"];
/// most cross-fades that can overlap (a reaction in the middle of a fade)
const CHAIN: usize = 4;

/// What a figure does with the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Going {
    No,
    Walks,
    Runs,
}

/// One clip and how much of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    /// index of the clip
    pub clip: usize,
    /// seconds into it
    pub at: f32,
    /// 0 to 1: how far the pose so far is moved towards this one
    pub weight: f32,
}

#[derive(Clone, Copy, Debug)]
struct Segment {
    clip: usize,
    from: f64,
    to: f64,
    stand: bool,
    fade: f64,
    /// where in the clip it begins
    at: f64,
    /// degrees the whole figure is turned by meanwhile
    turn: f32,
}

/// The plan of one place.
#[derive(Clone, Debug)]
pub struct Plan {
    clips: Vec<ClipInfo>,
    stand: Option<usize>,
    /// the feet it stands on
    feet: String,
    /// clips it may choose by itself
    free: Vec<usize>,
    dice: Dice,
    done: VecDeque<Segment>,
    last: Option<usize>,
    /// moves since the last long one
    short: u32,
    zero: f64,
    /// what it is in the mood for, and until when
    mood: Mood,
    mood_to: f64,
    moods: Dice,
    /// not before this time may a rare move come in the middle of the idle ones
    rare_at: f64,
    /// asleep on its feet: nothing but standing, until it is woken
    dozing: bool,
    /// held up in the air: it stands and waits (the air has its own moves) until it is let down
    held: bool,
}

/// What a figure is in the mood for: it drifts, and picks its moves a little differently in each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    /// the long moves
    Calm,
    /// the middle ones
    Curious,
    /// the short ones, and the rare moves more often
    Playful,
}

/// seconds a mood lasts: this much and up to as much again
const MOOD: f64 = 25.0;
/// seconds between two rare moves: this much and up to as much again
const RARE: f64 = 30.0;
/// the moves that are asked for, which now and then come in by themselves
const RARES: &[&str] = &["wave", "thumb", "sit", "hop", "sneeze", "stumble"];

/// is this clip name `base`, or its twin on the other feet (`base-m`, `base-2`...)
fn other_of(name: &str, base: &str) -> bool {
    name == base || name.strip_prefix(base).is_some_and(|r| OTHERS.contains(&r))
}

impl Plan {
    /// `stand` is the index of the standing clip, as `builtin::stand` gives it.
    pub fn new(seed: u64, clips: Vec<ClipInfo>, stand: Option<usize>, now: f64) -> Plan {
        let feet = stand.map(|s| clips[s].says.feet.clone());
        let feet = feet.unwrap_or_default();
        let free = (0..clips.len())
            .filter(|i| Some(*i) != stand)
            .filter(|&i| {
                let (s, name) = (&clips[i].says, clips[i].name.as_str());
                !(s.stand || s.asked || s.goes.is_some())
                    && s.feet == feet
                    && !ASKED.contains(&name)
                    && !NEVER.contains(&name)
                    && !RARE_ONLY.iter().any(|r| other_of(name, r))
                    && clips[i].len > 0.2
                    && !clips[i].off
            })
            .collect();
        let mut dice = Dice::new(seed);
        // two figures must not breathe in step either: each begins somewhere in its loop
        let zero = now - dice.part() * 20.0;
        Plan {
            clips,
            stand,
            feet,
            free,
            dice,
            done: VecDeque::new(),
            last: None,
            short: 0,
            zero,
            mood: Mood::Calm,
            mood_to: now + MOOD,
            moods: Dice::new(seed ^ 0x6d00d),
            rare_at: now + RARE,
            dozing: false,
            held: false,
        }
    }

    pub fn mood(&self) -> Mood {
        self.mood
    }

    /// Falls asleep on its feet: the doze clip, which goes on until `wake`; a figure without it
    /// yawns or stretches, then stands, slow and quiet. True: there was a clip for the way in.
    pub fn doze(&mut self, t: f64) -> bool {
        let said = self.play("doze", t) || self.play("yawn", t) || self.play("stretch", t);
        self.dozing = true;
        said
    }

    /// Does the clip that runs sink the head by itself: then nothing may sink it twice.
    pub fn sinks(&mut self, t: f64) -> bool {
        self.dozing && self.running(t).is_some_and(|n| other_of(n, "doze"))
    }

    /// Ends the doze clip where it is (a figure that is woken stands up from it).
    pub fn stop_doze(&mut self, t: f64) {
        let on = self
            .done
            .back()
            .is_some_and(|s| other_of(&self.clips[s.clip].name, "doze"));
        if on && let Some(s) = self.done.back_mut() {
            s.to = s.to.min(t).max(s.from);
        }
    }

    /// Ends the doze: the next moves are the idle ones again.
    pub fn wake(&mut self) {
        self.dozing = false;
    }

    pub fn dozing(&self) -> bool {
        self.dozing
    }

    /// Held up (or let down): while it is, the next move is standing; what runs ends as it would.
    pub fn hold(&mut self, on: bool) {
        self.held = on;
    }

    /// the mood drifts: every 25 to 50 s it is another one
    fn drift(&mut self, t: f64) {
        while t >= self.mood_to {
            let next = [Mood::Calm, Mood::Curious, Mood::Playful];
            let others: Vec<Mood> = next.into_iter().filter(|m| *m != self.mood).collect();
            self.mood = others[self.moods.below(others.len())];
            self.mood_to += MOOD * (1.0 + self.moods.part());
        }
    }

    /// how much a mood likes a clip: the long ones, the middle ones, the short ones
    fn weight(&self, c: usize) -> usize {
        let len = self.clips[c].len;
        let likes = match self.mood {
            Mood::Calm => len >= LONG,
            Mood::Curious => (2.0..LONG).contains(&len),
            Mood::Playful => len < 2.0,
        };
        if likes { 4 } else { 1 }
    }

    /// a rare move: wave, thumb, sit or hop, when the time has come and the mood and the dice say so
    fn rare(&mut self, from: f64) -> Option<Segment> {
        // never two short ones and a third: a rare move waits for a long one
        if from < self.rare_at || self.short >= 2 {
            return None;
        }
        let chance = match self.mood {
            Mood::Calm => 0.15,
            Mood::Curious => 0.3,
            Mood::Playful => 0.5,
        };
        let roll = self.moods.part();
        let seconds = RARE * (1.0 + self.moods.part());
        self.rare_at = from + seconds;
        if roll >= chance {
            return None;
        }
        let names: Vec<&str> = RARES
            .iter()
            .copied()
            .filter(|n| {
                self.means(n).is_some_and(|(c, _)| {
                    let k = &self.clips[c];
                    !k.off && k.says.feet == self.feet && Some(c) != self.last
                })
            })
            .collect();
        if names.is_empty() {
            return None;
        }
        let name = names[self.moods.below(names.len())];
        let s = self.asked(name, from)?;
        self.last = Some(s.clip);
        self.short = if self.clips[s.clip].len >= LONG {
            0
        } else {
            self.short + 1
        };
        Some(s)
    }

    /// the segment that plays what a theme means, from a time on
    fn asked(&self, what: &str, from: f64) -> Option<Segment> {
        let (c, turn) = self.means(what)?;
        // a loop begins with the clip that leads into it ("sit" with "sit-down")
        let says = &self.clips[c].says;
        let into = |x: &Says| {
            let l = x.then.as_ref();
            l.is_some_and(|l| l.clip == self.clips[c].name)
        };
        let c = match says.loops && !says.stand && says.goes.is_none() {
            true => self.beside(into).unwrap_or(c),
            false => c,
        };
        let fade = match self.done.back() {
            Some(s) => self.seam(s, c, from),
            None => FADE,
        };
        Some(Segment {
            clip: c,
            from,
            to: from + self.clips[c].len.max(0.1) as f64,
            stand: Some(c) == self.stand,
            fade,
            at: 0.0,
            turn,
        })
    }

    pub fn clips(&self) -> &[ClipInfo] {
        &self.clips
    }

    fn unit(&self) -> f64 {
        let len = self.stand.map(|s| self.clips[s].len as f64).unwrap_or(UNIT);
        if len > 0.1 { len.min(UNIT) } else { UNIT }
    }

    /// A clip by its name, for the links between clips.
    fn named(&self, name: &str) -> Option<usize> {
        let is = |c: &ClipInfo| c.name == name && !c.off && !NEVER.contains(&name);
        self.clips.iter().position(is)
    }

    /// The clip a theme means, and how far the figure is turned in it: "wave" for the feet it
    /// stands on, "run:left" and "leave:right" with the way it goes on the screen.
    pub fn means(&self, what: &str) -> Option<(usize, f32)> {
        let (name, side) = match what.split_once(':') {
            None => (what, 0),
            Some((n, "left")) => (n, -1),
            Some((n, "right")) => (n, 1),
            Some(_) => return None,
        };
        if NEVER.contains(&name) {
            return None;
        }
        let goes = |i: usize| self.clips[i].says.goes;
        let fits = |i: &usize| {
            let c = &self.clips[*i];
            let other = c
                .name
                .strip_prefix(name)
                .is_some_and(|r| OTHERS.contains(&r));
            (c.name == name || other)
                && !c.off
                && match goes(*i) {
                    // it goes where it looks: turned, it goes anywhere
                    Some(0) => true,
                    Some(w) => side == 0 || side == w,
                    None => side == 0,
                }
        };
        // on its own feet before all, then to the right, then the shorter name
        let best = (0..self.clips.len()).filter(fits).min_by_key(|&i| {
            let c = &self.clips[i];
            (c.says.feet != self.feet, goes(i) == Some(-1), c.name.len())
        })?;
        let turn = match goes(best) {
            Some(0) => side as f32 * 90.0,
            _ => 0.0,
        };
        Some((best, turn))
    }

    /// Is there a clip of this name?
    pub fn has(&self, what: &str) -> bool {
        self.means(what).is_some()
    }

    /// The clips that lead into a loop or out of it, on the spot and on its own feet before all.
    fn beside(&self, links: impl Fn(&Says) -> bool) -> Option<usize> {
        let fits = |i: &usize| {
            let c = &self.clips[*i];
            links(&c.says) && c.says.goes.is_none() && !c.off
        };
        (0..self.clips.len())
            .filter(fits)
            .min_by_key(|&i| self.clips[i].says.feet != self.feet)
    }

    /// Seconds of the fade from what runs to another clip: none at the seam of two that fit.
    fn seam(&self, s: &Segment, next: usize, t: f64) -> f64 {
        let runs = &self.clips[s.clip];
        match &self.clips[next].says.needs {
            Some(l) if l.clip == runs.name && l.turn == s.turn && runs.len > 0.1 => {
                let len = runs.len as f64;
                let off = (t - s.from + s.at - l.at as f64).rem_euclid(len);
                if off.min(len - off) <= NEAR {
                    0.0
                } else {
                    SNAP
                }
            }
            _ => FADE,
        }
    }

    /// What follows by itself: the loop a clip leads into, the way out of a loop.
    fn linked(&self, s: &Segment) -> Option<Segment> {
        let c = &self.clips[s.clip];
        let begin = |clip: usize, seconds: f64| Segment {
            clip,
            from: s.to,
            to: s.to + seconds,
            stand: false,
            fade: 0.0,
            at: 0.0,
            turn: 0.0,
        };
        if let Some(l) = &c.says.then {
            let k = self.named(&l.clip)?;
            let len = self.clips[k].len.max(0.1) as f64;
            return Some(Segment {
                at: if l.at.is_finite() { l.at as f64 } else { 0.0 },
                turn: l.turn,
                ..begin(k, (STAY / len).ceil() * len)
            });
        }
        if !c.says.loops || s.stand {
            return None;
        }
        let out = self.beside(|x| x.needs.as_ref().is_some_and(|l| l.clip == c.name))?;
        Some(Segment {
            fade: self.seam(s, out, s.to),
            ..begin(out, self.clips[out].len.max(0.1) as f64)
        })
    }

    /// Draws the next segment after `from`.
    fn next(&mut self, from: f64) -> Option<Segment> {
        let stand = self.stand?;
        if let Some(s) = self.done.back().and_then(|s| self.linked(s)) {
            return Some(s);
        }
        self.drift(from);
        // asleep: the doze clip goes round until it is woken (not while held up in the air)
        if self.dozing
            && !self.held
            && let Some((c, _)) = self.means("doze")
            && self.clips[c].len > 0.2
        {
            let fade = self.done.back().map_or(FADE, |s| self.seam(s, c, from));
            return Some(Segment {
                clip: c,
                from,
                to: from + self.clips[c].len as f64,
                stand: false,
                fade,
                at: 0.0,
                turn: 0.0,
            });
        }
        let calm = self.done.back().is_none_or(|s| !s.stand);
        if calm || self.free.is_empty() || self.dozing || self.held {
            let n = 2.0 + self.dice.part() * 2.0;
            return Some(Segment {
                clip: stand,
                from,
                to: from + n * self.unit(),
                stand: true,
                fade: FADE,
                at: 0.0,
                turn: 0.0,
            });
        }
        let long: Vec<usize> = self
            .free
            .iter()
            .copied()
            .filter(|&c| self.clips[c].len >= LONG)
            .collect();
        let mut list = if self.short >= 2 && !long.is_empty() {
            long
        } else {
            self.free.clone()
        };
        let others: Vec<usize> = list
            .iter()
            .copied()
            .filter(|&c| Some(c) != self.last)
            .collect();
        if !others.is_empty() {
            list = others;
        } else if let Some(o) = self.free.iter().copied().find(|&c| Some(c) != self.last) {
            // only one long clip, and it was the last one: never the same twice comes first
            list = vec![o];
        }
        if let Some(s) = self.rare(from) {
            return Some(s);
        }
        let total: usize = list.iter().map(|&c| self.weight(c)).sum();
        let mut at = self.dice.below(total);
        let mut c = list[0];
        for &k in &list {
            let w = self.weight(k);
            if at < w {
                c = k;
                break;
            }
            at -= w;
        }
        Some(self.took(c, from))
    }

    fn took(&mut self, c: usize, from: f64) -> Segment {
        self.last = Some(c);
        self.short = if self.clips[c].len >= LONG {
            0
        } else {
            self.short + 1
        };
        Segment {
            clip: c,
            from,
            to: from + self.clips[c].len.max(0.1) as f64,
            stand: false,
            fade: FADE,
            at: 0.0,
            turn: 0.0,
        }
    }

    fn fill(&mut self, t: f64) {
        // a figure that was not asked for an hour does not play the hour: it begins anew
        if self.done.back().is_some_and(|s| t - s.to > 60.0) {
            self.done.clear();
        }
        while self.done.back().is_none_or(|s| s.to <= t) {
            let from = match self.done.back() {
                Some(s) => s.to,
                None => t,
            };
            let Some(s) = self.next(from) else { return };
            self.done.push_back(s);
            while self.done.len() > CHAIN + 1 {
                self.done.pop_front();
            }
        }
    }

    /// Plays what a theme means now, whatever runs. False when the figure has no such clip.
    pub fn play(&mut self, what: &str, t: f64) -> bool {
        if self.means(what).is_none() {
            return false;
        }
        self.fill(t);
        let Some(seg) = self.asked(what, t) else {
            return false;
        };
        if let Some(s) = self.done.back_mut() {
            s.to = t;
        }
        self.done.push_back(seg);
        while self.done.len() > CHAIN + 1 {
            self.done.pop_front();
        }
        true
    }

    /// Plays a clip once more if it is the one that runs: one more cycle, without a seam (a way in
    /// or out is gone once). One that comes next by itself comes.
    pub fn again(&mut self, what: &str, t: f64) -> bool {
        let Some(want) = self.means(what) else {
            return false;
        };
        self.fill(t);
        let Some(s) = self.done.back().copied().filter(|s| s.to > t) else {
            return false;
        };
        if (s.clip, s.turn) != want {
            let next = self.clips[s.clip].says.then.as_ref();
            return next.is_some_and(|l| (self.named(&l.clip), l.turn) == (Some(want.0), want.1));
        }
        let c = &self.clips[s.clip];
        let (len, once) = (
            c.len.max(0.1) as f64,
            c.says.goes.is_some() && !c.says.loops,
        );
        if let Some(s) = self.done.back_mut() {
            // at most one cycle in store: asking sixty times a second must not make it walk for an
            // hour
            if s.to - t <= len && !once {
                s.to += len;
            }
        }
        true
    }

    /// the clip that runs
    pub fn running(&mut self, t: f64) -> Option<&str> {
        self.fill(t);
        self.done.back().map(|s| self.clips[s.clip].name.as_str())
    }

    /// does it go over the ground just now
    pub fn goes(&mut self, t: f64) -> Going {
        self.fill(t);
        let c = self.done.back().map(|s| &self.clips[s.clip]);
        match c {
            Some(c) if c.says.fast => Going::Runs,
            Some(c) if c.says.goes.is_some() || GOES.contains(&c.name.as_str()) => Going::Walks,
            _ => Going::No,
        }
    }

    /// Is it one that is played for as long as somebody asks for it, without a pause between two?
    pub fn lasts(&self, what: &str) -> bool {
        self.means(what).is_some_and(|(c, _)| {
            let c = &self.clips[c];
            c.says.goes.is_some()
                || c.says.loops && !c.says.stand
                || GOES.contains(&c.name.as_str())
        })
    }

    /// how much of a segment has come in
    fn part(&self, i: usize, t: f64) -> f64 {
        let s = &self.done[i];
        let k = if i == 0 || s.fade <= 0.0 {
            1.0
        } else {
            ((t - s.from) / s.fade).clamp(0.0, 1.0)
        };
        k * k * (3.0 - 2.0 * k)
    }

    /// The layers of the pose at a time, the oldest first. Times that only rise are cheap; going
    /// back is not possible.
    pub fn layers(&mut self, t: f64) -> Vec<Layer> {
        self.fill(t);
        let mut out: Vec<Layer> = vec![];
        for (i, s) in self.done.iter().enumerate() {
            if t < s.from {
                break;
            }
            let k = self.part(i, t);
            let (len, on) = (self.clips[s.clip].len as f64, t - s.from + s.at);
            let round = self.clips[s.clip].says.loops;
            let at = if s.stand && len > 0.05 {
                (t - self.zero).rem_euclid(len)
            } else if len > 0.05 && (round || t < s.to && s.to - s.from > len + 0.01) {
                // it goes round, or more than one cycle was asked for
                on.rem_euclid(len)
            } else {
                // over: its last pose, while the next one fades in
                on.clamp(0.0, len)
            };
            if k >= 1.0 {
                out.clear();
            }
            out.push(Layer {
                clip: s.clip,
                at: at as f32,
                weight: k as f32,
            });
        }
        if let Some(l) = out.first_mut() {
            l.weight = 1.0;
        }
        out
    }

    /// Degrees the whole figure is turned by: faded as the pose is.
    pub fn turn(&mut self, t: f64) -> f32 {
        self.fill(t);
        let mut x = 0.0;
        for (i, s) in self.done.iter().enumerate().filter(|(_, s)| t >= s.from) {
            x += (s.turn - x) * self.part(i, t) as f32;
        }
        x
    }

    /// Does it look where it stands, and not where it goes (or will go when the clip that runs is
    /// over)?
    pub fn stays(&mut self, t: f64) -> bool {
        self.fill(t);
        let Some(s) = self.done.back() else {
            return true;
        };
        let goes =
            |c: &ClipInfo| c.says.loops && c.says.goes.is_some() || GOES.contains(&c.name.as_str());
        let c = &self.clips[s.clip];
        let next = c.says.then.as_ref().and_then(|l| self.named(&l.clip));
        !goes(c) && !next.is_some_and(|k| goes(&self.clips[k]))
    }

    /// Does it stand and wait, and is in the middle of nothing?
    pub fn calm(&mut self, t: f64) -> bool {
        self.fill(t);
        self.done.back().is_none_or(|s| s.stand)
    }

    /// Is there no floor under it, now or at the end of the clip that runs?
    pub fn hangs(&mut self, t: f64) -> bool {
        self.fill(t);
        let Some(s) = self.done.back() else {
            return false;
        };
        let c = &self.clips[s.clip].says;
        let next = c.then.as_ref().and_then(|l| self.named(&l.clip));
        c.hangs || next.is_some_and(|k| self.clips[k].says.hangs)
    }

    /// The moves of the next seconds as names, for tests and notes: (begin, clip).
    pub fn sequence(&mut self, from: f64, seconds: f64) -> Vec<(f64, String)> {
        let mut out: Vec<(f64, String)> = vec![];
        let mut t = from;
        while t < from + seconds {
            self.fill(t);
            let Some(s) = self.done.back().copied() else {
                break;
            };
            if out.last().is_none_or(|l| l.0 != s.from) {
                out.push((s.from, self.clips[s.clip].name.clone()));
            }
            t = s.to.max(t + 1e-3);
        }
        out
    }
}

/// Small things beside the clips, out of the seed and the time alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aside {
    pub blink: f32,
    /// degrees: to the figure's left, upwards
    pub glance: (f32, f32),
}

/// When it blinks (0.11 s, every 2.5 to 5.5 s) and where it looks (a few degrees, held for some
/// seconds).
pub fn aside(seed: u64, t: f64) -> Aside {
    let slot = |period: f64, salt: u64| {
        let k = (t / period).floor();
        let mut d = Dice::new(seed ^ salt ^ mix(k as i64 as u64));
        (t - k * period, d.part(), d.part(), d.part())
    };
    // one blink in every slot of 4 s, at a place of its own in it
    let (x, at, _, _) = slot(4.0, 0xb1);
    let from = 0.4 + at * 3.0;
    let blink = if (from..from + 0.11).contains(&x) {
        1.0
    } else {
        0.0
    };
    let target = |k: f64| {
        let mut d = Dice::new(seed ^ 0x9a ^ mix(k as i64 as u64));
        let (a, b, c) = (d.part(), d.part(), d.part());
        // half of the time it looks straight ahead
        if c < 0.5 {
            (0.0, 0.0)
        } else {
            ((a * 2.0 - 1.0) * 9.0, (b * 2.0 - 1.0) * 3.5)
        }
    };
    let p = 2.7;
    let k = (t / p).floor();
    let (a, b) = (target(k - 1.0), target(k));
    let s = ((t - k * p) / 0.45).clamp(0.0, 1.0);
    let s = s * s * (3.0 - 2.0 * s);
    Aside {
        blink,
        glance: (
            (a.0 + (b.0 - a.0) * s) as f32,
            (a.1 + (b.1 - a.1) * s) as f32,
        ),
    }
}

/// How shut the lids are, as `blinks` says it. A blink steps open, half, low, shut, low, half,
/// open; a sleepy figure rests with its lids at a little of half or low. The rest is a number of
/// its own, so a file without `half` and `low` can leave it out and blink as before.
pub const HALF: f32 = 0.25;
pub const LOW: f32 = 0.5;
pub const SHUT: f32 = 1.0;
pub const REST_HALF: f32 = 0.1;
pub const REST_LOW: f32 = 0.15;

/// the cells of one blink: half, low, shut, low, half, and how many parts of it each takes
const CELLS: [(f32, f64); 5] = [
    (HALF, 1.0),
    (LOW, 1.0),
    (SHUT, 2.0),
    (LOW, 1.0),
    (HALF, 1.0),
];

/// Blinks with some variety: now and then a double one, and slower and longer ones when the figure
/// is sleepy (0 to 1). It is one blink in every slot of 4 s, as `aside` has it (the slots do not
/// depend on `sleepy`), and now and then a second one right after it. The lids step through
/// `CELLS` and do not slide, so each step is one expression that is on or off. A figure that is
/// sleepy rests its lids at `REST_HALF` and then `REST_LOW` between two blinks.
pub fn blinks(seed: u64, t: f64, sleepy: f32) -> f32 {
    let sleepy = (sleepy.clamp(0.0, 1.0) as f64).max(0.0);
    // the slots stay on the fixed 4 s grid, so a `sleepy` that changes every frame does not move
    // the dice; only the length of a blink changes inside its slot
    let (period, long) = (4.0, 0.11 + 0.34 * sleepy);
    let k = (t / period).floor();
    let mut d = Dice::new(seed ^ 0xb2 ^ mix(k as i64 as u64));
    let (x, at, twice) = (t - k * period, d.part(), d.part());
    // the place of the first one leaves room for the second at the end of the slot
    let from = 0.4 + at * (period - 1.2 - 2.0 * long);
    // a sleepy figure does not blink twice: it takes its time
    let second = twice < 0.18 * (1.0 - sleepy);
    let cell = |a: f64| -> Option<f32> {
        if !(a..a + long).contains(&x) {
            return None;
        }
        let whole: f64 = CELLS.iter().map(|c| c.1).sum();
        let mut at = (x - a) / long * whole;
        for (level, w) in CELLS {
            if at < w {
                return Some(level);
            }
            at -= w;
        }
        Some(SHUT)
    };
    let lids = cell(from).or_else(|| {
        if second {
            cell(from + long + 0.12)
        } else {
            None
        }
    });
    let rest = if sleepy >= 0.8 {
        REST_LOW
    } else if sleepy >= 0.4 {
        REST_HALF
    } else {
        0.0
    };
    lids.unwrap_or(0.0).max(rest)
}

/// What a lid value of `blinks` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lid {
    Open,
    Half,
    Low,
    Shut,
}

/// The lid of a value: which of the four it is, and whether it is a rest (it is no blink).
pub fn lid(v: f32) -> (Lid, bool) {
    if v >= SHUT - 0.01 {
        (Lid::Shut, false)
    } else if v >= LOW - 0.01 {
        (Lid::Low, false)
    } else if v >= HALF - 0.01 {
        (Lid::Half, false)
    } else if v >= REST_LOW - 0.01 {
        (Lid::Low, true)
    } else if v >= REST_HALF - 0.01 {
        (Lid::Half, true)
    } else {
        (Lid::Open, false)
    }
}

/// The five mouths of speech, as the names that files have for them.
pub const VISEMES: [&[&str]; 5] = [&["aa"], &["ih"], &["ou"], &["ee"], &["oh"]];
/// seconds of one syllable
pub const SYLLABLE: f64 = 0.13;
/// seconds of the pause between two words
pub const BREATH: f64 = 0.22;

/// Which of the five mouths (`VISEMES`) speaks `since` seconds after the beginning of a speech of
/// `total` seconds; none in a pause between two words and after the end. A word is three to six
/// syllables, and no two in a row are the same.
pub fn mouth(seed: u64, since: f64, total: f64) -> Option<usize> {
    if !(0.0..total.min(60.0)).contains(&since) || !since.is_finite() {
        return None;
    }
    // the last moments are a rest: it ends with a closed mouth
    if since >= total.min(60.0) - 0.15 {
        return None;
    }
    let (mut at, mut word) = (0.0, 0u64);
    loop {
        let mut d = Dice::new(seed ^ 0x7a1c ^ mix(word));
        let n = 3 + d.below(4);
        let len = n as f64 * SYLLABLE;
        if since < at + len {
            let k = ((since - at) / SYLLABLE) as usize;
            let mut v = d.below(5);
            for _ in 0..k {
                v = (v + 1 + d.below(4)) % 5;
            }
            return Some(v);
        }
        at += len + BREATH;
        if since < at {
            return None;
        }
        word += 1;
    }
}
