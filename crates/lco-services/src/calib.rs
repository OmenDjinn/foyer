//! The stick calibration of the controller settings (Theme API 1.26 `Calibration`), in the steps of the Xbox Accessories
//! app: a test of the stick against a chart, the rotations along the edge, the rest in the middle, the result against the
//! same chart, and a help page with the controller's own routine. Everything here is pure: [`Wizard`] takes keys and
//! samples of the stick (with the seconds since it opened) and answers with an [`Act`] for the host and a [`View`] for the
//! theme; `lco-nxe` keeps the glue (the feed, the saved dead zones, InputPlumber). SPDX-License-Identifier: GPL-3.0-only
use lco_desktop::layout::{Deadzone, StickCal, StickCals};

/// How many directions round the edge the rotations are counted in.
pub const BINS: usize = 32;
/// How many rotations the player is asked for.
pub const TURNS: i32 = 6;
/// A direction counts as reached this turn once the stick is this far out there.
pub const EDGE: f32 = 0.80;
/// The same when the result is a correction of the stick's centre and range: a stick that falls short on one side still
/// finishes its turns, once it has been past [`EDGE`] somewhere (a circle turned short of the edge all round does not).
pub const EDGE_SHORT: f32 = 0.60;
/// A side that reached this far reached the edge; the others get [`REACH_MARGIN`].
pub const REACHED: f32 = 0.99;
/// The part of a short side's farthest reach that becomes its full way: an ordinary push stops a little before it.
pub const REACH_MARGIN: f32 = 0.98;
/// A stick that rests nearer to the middle than this rests in the middle.
pub const RESTS_MID: f32 = 0.01;
/// The chart calls the centre good when the stick rests within this of the middle.
pub const CENTRE_GOOD: f32 = 0.05;
/// The chart calls the range good when a push reached this far.
pub const RANGE_GOOD: f32 = 0.95;
/// A push begins once the stick is this far out, and ends when it is back inside; nearer than this the stick rests.
pub const PUSHED: f32 = 0.5;
/// Seconds the stick must stay still for the rest to be measured (the "centre" step).
pub const STILL_FOR: f32 = 1.5;
/// Seconds the stick must stay still before the chart judges the centre.
pub const REST_FOR: f32 = 0.6;
/// A stick that stays within this of where it last was is still.
pub const WOBBLE: f32 = 0.03;
/// A stick that rests near the middle this long without ever being still (a noisy one) is measured anyway, over its last
/// [`STILL_FOR`] seconds.
pub const SETTLE_MAX: f32 = 6.0;
/// Seconds after the host says the pad follows the dropped zones before the raw stick is measured.
pub const ARM_FOR: f32 = 0.35;
/// The chart's legend: the centre's label and note, the range's label and note.
pub const LEGEND: [&str; 4] = ["Centre", "At rest", "Range", "When fully pressed"];
/// Seconds of samples the rest keeps (the settle rule needs [`SETTLE_MAX`] of them).
const KEEP: f32 = SETTLE_MAX + 1.0;
/// Directions one sample may pass since the last one and still be a turn (a quarter: faster is a jump, not a rotation).
const SWEEP_MAX: usize = BINS / 4;

/// The thumbstick a calibration is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stick {
    Left,
    Right,
}

impl Stick {
    /// `Calibration.stick`.
    pub fn id(self) -> &'static str {
        match self {
            Stick::Left => "left",
            Stick::Right => "right",
        }
    }
    /// The word of a heading.
    pub fn word(self) -> &'static str {
        match self {
            Stick::Left => "Left",
            Stick::Right => "Right",
        }
    }
    /// The stick a row of the Calibration page is about (`pads::calib_rows`).
    pub fn of_row(id: &str) -> Option<Stick> {
        match id {
            "calib-left" => Some(Stick::Left),
            "calib-right" => Some(Stick::Right),
            _ => None,
        }
    }
    /// This stick's correction out of a pad's.
    pub fn cal(self, c: &StickCals) -> StickCal {
        match self {
            Stick::Left => c.left,
            Stick::Right => c.right,
        }
        .unwrap_or_default()
    }
    /// This stick's axes out of a sample's four.
    pub fn axes(self, lx: f32, ly: f32, rx: f32, ry: f32) -> (f32, f32) {
        match self {
            Stick::Left => (lx, ly),
            Stick::Right => (rx, ry),
        }
    }
}

/// The steps, in the order the player meets them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Test,
    Rotate,
    Centre,
    Done,
    Help,
}

impl Step {
    /// `Calibration.step`.
    pub fn id(self) -> &'static str {
        match self {
            Step::Test => "test",
            Step::Rotate => "rotate",
            Step::Centre => "centre",
            Step::Done => "done",
            Step::Help => "help",
        }
    }
}

/// What a calibration of a pad is made of: its zones (dead zones, outer limits, trigger starts) and the corrections of its
/// sticks' centre and range.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadCal {
    pub zones: Deadzone,
    pub sticks: StickCals,
}

impl PadCal {
    /// This one with the zones and the correction of `stick` dropped: what the pad does while that stick is measured.
    pub fn dropped(mut self, stick: Stick) -> PadCal {
        self.set(stick, 0.0, 1.0, StickCal::default());
        self
    }

    fn set(&mut self, stick: Stick, inner: f32, outer: f32, cal: StickCal) {
        let z = &mut self.zones;
        let cal = (!cal.is_identity()).then_some(cal);
        match stick {
            Stick::Left => {
                (z.left_inner, z.left_outer) = (inner, outer);
                self.sticks.left = cal;
            }
            Stick::Right => {
                (z.right_inner, z.right_outer) = (inner, outer);
                self.sticks.right = cal;
            }
        }
        self.zones = self.zones.clamped();
        self.sticks = self.sticks.clamped();
    }
}

/// What a measuring wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Written {
    /// the stick's dead zone and outer limit (an InputPlumber that cannot correct a stick)
    Zones,
    /// the correction of its centre and range, and a dead zone if it trembles
    Correction,
    /// it can be corrected and needs none: a dead zone alone, for a stick that trembles
    DeadZone,
    /// it needs nothing
    Nothing,
    /// it is further off than can be corrected: what was there before stays
    Refused,
}

impl Written {
    /// `Calibration.written`.
    pub fn id(self) -> &'static str {
        match self {
            Written::Zones => "zones",
            Written::Correction => "correction",
            Written::DeadZone => "dead-zone",
            Written::Nothing => "nothing",
            Written::Refused => "refused",
        }
    }
    /// `Calibration.written-text`.
    pub fn text(self) -> &'static str {
        match self {
            Written::Zones => "Dead zone and outer limit set",
            Written::Correction => "Centre and range corrected",
            Written::DeadZone => "Dead zone set",
            Written::Nothing => "Nothing to correct",
            Written::Refused => "Nothing changed",
        }
    }
}

/// What the measuring found, and what is made from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    /// how far from the middle the stick rests, 0..1
    pub offset: f32,
    /// the least the stick reached in any direction, 0..1
    pub reach: f32,
    /// the dead zone to set, 0..`Deadzone::INNER_MAX`
    pub inner: f32,
    /// the outer limit to set, `Deadzone::OUTER_MIN`..1
    pub outer: f32,
    /// the correction to set (the identity for none)
    pub cal: StickCal,
    pub written: Written,
}

impl Found {
    /// From the rest (its offset and how much it wobbles) and the reach, for an InputPlumber that cannot correct a stick.
    /// A stick that truly rests in the middle gets no dead zone; one that drifts gets its offset, three wobbles and a
    /// hundredth, rounded up to a percent. A stick that reaches the edge keeps the full range; one that falls short gets
    /// its reach rounded down to a percent.
    pub fn from(offset: f32, wobble: f32, reach: f32) -> Found {
        let inner = if offset < RESTS_MID && wobble < 0.005 {
            0.0
        } else {
            (((offset + 3.0 * wobble + 0.01) * 100.0).ceil() / 100.0).min(Deadzone::INNER_MAX)
        };
        let outer = if reach >= REACHED {
            1.0
        } else {
            ((reach * 100.0).floor() / 100.0).max(Deadzone::OUTER_MIN)
        };
        Found {
            offset,
            reach,
            inner,
            outer,
            cal: StickCal::default(),
            written: Written::Zones,
        }
    }

    /// The same for an InputPlumber that corrects a stick before anything else sees it: where it rests becomes its centre,
    /// and the farthest it went on each of its four `sides` (from the raw middle, positive) becomes the full way there. The
    /// dead zone is left with the trembling alone, as it is after the correction (a short side is stretched, and its
    /// trembling with it).
    pub fn corrected(rest: (f32, f32), wobble: f32, reach: f32, sides: Sides) -> Found {
        let offset = rest.0.hypot(rest.1);
        let (cx, cy) = if offset < RESTS_MID { (0.0, 0.0) } else { rest };
        let milli = |v: f32| (v * 1000.0).round() / 1000.0;
        let way = |edge: f32, centre: f32| {
            let edge = if edge >= REACHED {
                edge
            } else {
                edge * REACH_MARGIN
            };
            let half = milli(edge - centre);
            if (half - 1.0).abs() <= 0.01 {
                1.0
            } else {
                half
            }
        };
        let cal = StickCal {
            center_x: milli(cx),
            center_y: milli(cy),
            left: way(sides.left, -cx),
            right: way(sides.right, cx),
            up: way(sides.up, -cy),
            down: way(sides.down, cy),
        };
        let halves = [cal.left, cal.right, cal.up, cal.down];
        let least = halves.into_iter().fold(f32::MAX, f32::min);
        // what the layouts file would have to clamp is not a correction of this stick
        if cal != cal.clamped() {
            return Found {
                offset,
                reach,
                inner: 0.0,
                outer: 1.0,
                cal: StickCal::default(),
                written: Written::Refused,
            };
        }
        let inner = if wobble < 0.005 {
            0.0
        } else {
            (((3.0 * wobble / least + 0.01) * 100.0).ceil() / 100.0).min(Deadzone::INNER_MAX)
        };
        Found {
            offset,
            reach,
            inner,
            outer: 1.0,
            cal,
            written: match (cal.is_identity(), inner > 0.0) {
                (false, _) => Written::Correction,
                (true, true) => Written::DeadZone,
                (true, false) => Written::Nothing,
            },
        }
    }

    /// The pad's calibration `was` with this stick's part replaced (the other stick and the triggers stay), kept within
    /// the rules. The two ways never add up: zones made from a stick that was not corrected take its correction away, and a
    /// correction takes the outer limit away. A refused measuring changes nothing.
    pub fn apply(&self, was: PadCal, stick: Stick) -> PadCal {
        let mut c = was;
        if self.written != Written::Refused {
            c.set(stick, self.inner, self.outer, self.cal);
        }
        c
    }

    /// The facts of the result, one line each.
    pub fn lines(&self) -> Vec<String> {
        let pct = |v: f32| (v * 100.0).round() as i32;
        let mut l = vec![];
        l.push(if pct(self.offset) == 0 {
            "At rest the stick sat in the middle".to_owned()
        } else {
            format!(
                "At rest the stick sat {} % from the middle",
                pct(self.offset)
            )
        });
        l.push(format!(
            "Fully pressed it reached {} % of the way",
            pct(self.reach)
        ));
        let dead = if self.inner <= 0.0 {
            "Dead zone: none needed".to_owned()
        } else {
            format!("Dead zone set to {} %", pct(self.inner))
        };
        match self.written {
            Written::Zones => {
                l.push(dead);
                l.push(if self.outer >= 1.0 {
                    "Outer limit: the full range".to_owned()
                } else {
                    format!("Outer limit set to {} %", pct(self.outer))
                });
            }
            Written::Correction => {
                let c = &self.cal;
                let moved = c.center_x != 0.0 || c.center_y != 0.0;
                let full = [c.left, c.right, c.up, c.down].iter().all(|v| *v == 1.0);
                l.push(
                    match (moved, full) {
                        (true, true) => "The place it rests is the middle now",
                        (false, _) => "Every side reaches the full way now",
                        (true, false) => "It is centred with the full reach now",
                    }
                    .to_owned(),
                );
                l.push(dead);
            }
            Written::DeadZone | Written::Nothing => l.push(dead),
            Written::Refused => {
                l.push(format!(
                    "The middle can be moved by at most {} %",
                    pct(StickCal::CENTER_MAX)
                ));
                l.push(format!(
                    "Each side must reach at least {} %",
                    pct(StickCal::REACH_MIN)
                ));
            }
        }
        l
    }
}

/// What a key, a sample or a tick asks the host to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Nothing,
    /// The cursor moved, or the step changed by a key: a click, a redraw.
    Moved,
    /// A step back (the help page closed): the back sound, a redraw.
    Back,
    /// The measuring begins: the host drops this stick's calibration from the pad (remembering it), then arms the wizard
    /// once the pad follows.
    Measure,
    /// The measuring ended: the host saves what is made from this and makes the pad follow now.
    Finish(Found),
    /// The wizard is left: what it saved stays (`keep`), or what was there before is put back.
    Close {
        keep: bool,
    },
}

/// One sample: seconds, x, y.
type At = (f32, f32, f32);

/// The last seconds of samples while the stick rests near the middle (nearer than [`PUSHED`]): where it is still, and
/// where it settles when it never is.
#[derive(Clone, Debug, Default)]
struct Rest {
    window: Vec<At>,
}

impl Rest {
    fn clear(&mut self) {
        self.window.clear();
    }

    fn feed(&mut self, t: f32, x: f32, y: f32) {
        if x.hypot(y) >= PUSHED {
            self.window.clear();
            return;
        }
        self.window.push((t, x, y));
        self.trim(t);
    }

    /// Time passed with no new sample: the stick is where it was.
    fn tick(&mut self, t: f32) {
        if let Some(&(_, x, y)) = self.window.last() {
            self.window.push((t, x, y));
            self.trim(t);
        }
    }

    /// Only the last [`KEEP`] seconds are kept: the cost of a long rest stays flat.
    fn trim(&mut self, t: f32) {
        let old = t - KEEP;
        let n = self.window.iter().take_while(|s| s.0 < old).count();
        self.window.drain(..n);
    }

    fn span(w: &[At]) -> f32 {
        match (w.first(), w.last()) {
            (Some(a), Some(b)) => b.0 - a.0,
            _ => 0.0,
        }
    }

    /// The still run: the longest tail whose every sample is within [`WOBBLE`] of the last.
    fn still(&self) -> &[At] {
        let Some(last) = self.window.last() else {
            return &[];
        };
        let start = self
            .window
            .iter()
            .rposition(|s| (s.1 - last.1).hypot(s.2 - last.2) > WOBBLE)
            .map_or(0, |i| i + 1);
        &self.window[start..]
    }

    /// The stick stayed near the middle [`SETTLE_MAX`] seconds: still or not, it is measured.
    fn settled(&self) -> bool {
        Self::span(&self.window) >= SETTLE_MAX
    }

    /// How long the stick has been still, 0..1 of `need` seconds (1 once it has settled).
    fn part(&self, need: f32) -> f32 {
        if self.settled() {
            return 1.0;
        }
        (Self::span(self.still()) / need).clamp(0.0, 1.0)
    }

    /// The samples the rest is measured over: the still run, or the last `need` seconds of a stick that settled.
    fn measured(&self, need: f32) -> &[At] {
        if !self.settled() {
            return self.still();
        }
        let from = self.window.last().map_or(0.0, |l| l.0 - need);
        let i = self.window.iter().position(|s| s.0 >= from).unwrap_or(0);
        &self.window[i..]
    }

    /// Where the stick rests: the median x and y, and the median distance of the samples from that point.
    fn centre(&self, need: f32) -> Option<(f32, f32, f32)> {
        let w = self.measured(need);
        if w.is_empty() {
            return None;
        }
        let mut xs: Vec<f32> = w.iter().map(|s| s.1).collect();
        let mut ys: Vec<f32> = w.iter().map(|s| s.2).collect();
        let (mx, my) = (median(&mut xs), median(&mut ys));
        let mut ds: Vec<f32> = w.iter().map(|s| (s.1 - mx).hypot(s.2 - my)).collect();
        Some((mx, my, median(&mut ds)))
    }
}

fn median(v: &mut [f32]) -> f32 {
    v.sort_by(f32::total_cmp);
    let n = v.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// The farthest the stick went on each side, 0..1 from the raw middle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sides {
    pub left: f32,
    pub right: f32,
    pub up: f32,
    pub down: f32,
}

/// The edge: how far the stick reached in each direction, and the turns along it.
#[derive(Clone, Debug)]
pub struct Rim {
    /// a direction counts as reached this far out
    edge: f32,
    /// the farthest the stick went anywhere: nothing counts before that is [`EDGE`]
    best: f32,
    far: Sides,
    max: [f32; BINS],
    hit: [bool; BINS],
    pub turns: i32,
    /// the last sample at the edge: its direction and how far out it was
    prev: Option<(usize, f32)>,
}

impl Default for Rim {
    fn default() -> Self {
        Rim::new(EDGE)
    }
}

impl Rim {
    /// With its own threshold of a reached direction ([`EDGE`] or [`EDGE_SHORT`]).
    pub fn new(edge: f32) -> Rim {
        Rim {
            edge,
            best: 0.0,
            far: Sides::default(),
            max: [0.0; BINS],
            hit: [false; BINS],
            turns: 0,
            prev: None,
        }
    }

    /// The direction of (x, y): 0 at the right (3 o'clock), then clockwise as drawn (y grows downwards).
    pub fn bin(x: f32, y: f32) -> usize {
        let a = y.atan2(x).rem_euclid(std::f32::consts::TAU);
        ((a / std::f32::consts::TAU * BINS as f32).round() as usize) % BINS
    }

    /// A sample; true when it completed a turn. The directions passed since the last sample at the edge count too (a
    /// turn in a second, looked at 30 times, skips some of the 32), at the lesser of the two reaches.
    fn feed(&mut self, x: f32, y: f32) -> bool {
        let mag = x.hypot(y).min(1.0);
        if mag < PUSHED {
            self.prev = None;
            return false;
        }
        let b = Self::bin(x, y);
        self.max[b] = self.max[b].max(mag);
        self.best = self.best.max(mag);
        let f = &mut self.far;
        (f.left, f.right) = (f.left.max(-x), f.right.max(x));
        (f.up, f.down) = (f.up.max(-y), f.down.max(y));
        if mag < self.edge || self.best < EDGE {
            self.prev = None;
            return false;
        }
        let prev = self.prev.replace((b, mag));
        self.hit[b] = true;
        if let Some((from, fmag)) = prev {
            let cw = (b + BINS - from) % BINS;
            let (start, steps) = if cw <= BINS / 2 {
                (from, cw)
            } else {
                (b, BINS - cw)
            };
            if steps <= SWEEP_MAX {
                let passed = fmag.min(mag);
                for k in 1..steps {
                    let i = (start + k) % BINS;
                    self.hit[i] = true;
                    self.max[i] = self.max[i].max(passed);
                }
            }
        }
        if self.hit.iter().all(|h| *h) {
            self.turns += 1;
            self.hit = [false; BINS];
            return true;
        }
        false
    }

    /// The part of the edge reached this turn.
    fn progress(&self) -> f32 {
        self.hit.iter().filter(|h| **h).count() as f32 / BINS as f32
    }

    /// The least the stick reached in any direction (0 while one was never reached).
    pub fn reach(&self) -> f32 {
        self.max.iter().copied().fold(1.0, f32::min)
    }

    /// The farthest on each side. A look every 33 ms seldom falls right on an axis: the direction of the side (5.6 degrees
    /// to either hand) counts as the side.
    pub fn sides(&self) -> Sides {
        let side = |far: f32, bin: usize| far.max(self.max[bin]).min(1.0);
        Sides {
            right: side(self.far.right, 0),
            down: side(self.far.down, BINS / 4),
            left: side(self.far.left, BINS / 2),
            up: side(self.far.up, 3 * BINS / 4),
        }
    }

    pub fn max(&self) -> Vec<f32> {
        self.max.to_vec()
    }

    /// Per direction: did the stick ever go far enough there to count?
    pub fn reached(&self) -> Vec<bool> {
        self.max.iter().map(|m| *m >= self.edge).collect()
    }
}

/// The wizard: its step, its cursor, and what it measured.
#[derive(Clone, Debug)]
pub struct Wizard {
    pub stick: Stick,
    pub step: Step,
    /// the button with the cursor
    pub current: usize,
    /// the stick as last read
    pub x: f32,
    pub y: f32,
    rest: Rest,
    rim: Rim,
    /// the running InputPlumber can correct a stick's centre and range (else the result is zones)
    corrects: bool,
    /// seconds from which the raw stick is measured; None: the host has not armed the step yet
    armed: Option<f32>,
    /// the farthest the current push went (the chart's range)
    peak: f32,
    /// the chart's verdict of the range: None not seen yet, Some(good)
    range: Option<bool>,
    pub found: Option<Found>,
    /// the lines of the help page
    help: Vec<String>,
}

impl Wizard {
    /// Opens on the test step of `stick`; `help` is the controller's own routine ([`help_lines`]), `corrects` whether the
    /// running InputPlumber can correct a stick's centre and range.
    pub fn open(stick: Stick, help: Vec<String>, corrects: bool) -> Wizard {
        Wizard {
            stick,
            step: Step::Test,
            current: 0,
            x: 0.0,
            y: 0.0,
            rest: Rest::default(),
            rim: Rim::default(),
            corrects,
            armed: None,
            peak: 0.0,
            range: None,
            found: None,
            help,
        }
    }

    fn measure(&mut self) -> Act {
        self.step = Step::Rotate;
        self.rim = Rim::new(if self.corrects { EDGE_SHORT } else { EDGE });
        self.rest.clear();
        self.armed = None;
        self.peak = 0.0;
        self.range = None;
        Act::Measure
    }

    /// The pad follows the dropped zones from `t`: the measuring begins [`ARM_FOR`] seconds later.
    pub fn arm(&mut self, t: f32) {
        if self.step == Step::Rotate {
            self.armed = Some(t + ARM_FOR);
        }
    }

    /// A key: "up" | "down" | "left" | "right" | "activate" | "back".
    pub fn key(&mut self, k: &str) -> Act {
        let buttons = buttons(self.step).len();
        match (self.step, k) {
            (Step::Test, "activate") => self.measure(),
            (Step::Test, "back") => Act::Close { keep: true },
            (Step::Rotate | Step::Centre, "back") => Act::Close { keep: false },
            (Step::Done, "activate") => match self.current {
                0 => Act::Close { keep: true },
                1 => self.measure(),
                _ => {
                    self.step = Step::Help;
                    self.current = 0;
                    Act::Moved
                }
            },
            (Step::Done, "back") => Act::Close { keep: true },
            (Step::Help, "activate" | "back") => {
                self.step = Step::Done;
                self.current = 2;
                Act::Back
            }
            (_, "up" | "left") if buttons > 1 && self.current > 0 => {
                self.current -= 1;
                Act::Moved
            }
            (_, "down" | "right") if buttons > 1 && self.current + 1 < buttons => {
                self.current += 1;
                Act::Moved
            }
            _ => Act::Nothing,
        }
    }

    /// A sample of the stick at `t` seconds: `x` and `y` -1..1, y downwards.
    pub fn feed(&mut self, t: f32, x: f32, y: f32) -> Act {
        self.x = x;
        self.y = y;
        match self.step {
            Step::Test | Step::Done => {
                self.rest.feed(t, x, y);
                self.chart_push(x.hypot(y));
                Act::Nothing
            }
            Step::Help => Act::Nothing,
            Step::Rotate => {
                if self.armed.is_none_or(|a| t < a) {
                    return Act::Nothing;
                }
                self.rim.feed(x, y);
                if self.rim.turns >= TURNS {
                    self.step = Step::Centre;
                    self.rest.clear();
                }
                Act::Nothing
            }
            Step::Centre => {
                self.rest.feed(t, x, y);
                self.centre_check()
            }
        }
    }

    /// Time passed with no new sample (the feed sends only changes): the stick is where it was.
    pub fn tick(&mut self, t: f32) -> Act {
        match self.step {
            Step::Centre => {
                self.rest.tick(t);
                self.centre_check()
            }
            Step::Test | Step::Done => {
                self.rest.tick(t);
                Act::Nothing
            }
            _ => Act::Nothing,
        }
    }

    fn centre_check(&mut self) -> Act {
        if self.rest.part(STILL_FOR) < 1.0 {
            return Act::Nothing;
        }
        let (mx, my, wobble) = self.rest.centre(STILL_FOR).unwrap_or_default();
        let found = if self.corrects {
            Found::corrected((mx, my), wobble, self.rim.reach(), self.rim.sides())
        } else {
            Found::from(mx.hypot(my), wobble, self.rim.reach())
        };
        self.found = Some(found);
        self.step = Step::Done;
        self.current = 0;
        self.rest.clear();
        self.peak = 0.0;
        self.range = None;
        Act::Finish(found)
    }

    /// The chart's range: a push is judged at its farthest once it reaches the edge, else when it is let go.
    fn chart_push(&mut self, mag: f32) {
        if mag >= PUSHED {
            self.peak = self.peak.max(mag);
            if self.peak >= RANGE_GOOD {
                self.range = Some(true);
            }
        } else if self.peak > 0.0 {
            if self.range != Some(true) {
                self.range = Some(false);
            }
            self.peak = 0.0;
        }
    }

    /// What the theme draws.
    pub fn view(&self) -> View {
        let chart = matches!(self.step, Step::Test | Step::Done);
        let centre_verdict = if chart && self.rest.part(REST_FOR) >= 1.0 {
            match self.rest.centre(REST_FOR) {
                Some((mx, my, _)) if mx.hypot(my) <= CENTRE_GOOD => "good",
                Some(_) => "bad",
                None => "",
            }
        } else {
            ""
        };
        let range_verdict = match (chart, self.range) {
            (true, Some(true)) => "good",
            (true, Some(false)) => "bad",
            _ => "",
        };
        let lines = match self.step {
            Step::Done => self.found.map(|f| f.lines()).unwrap_or_default(),
            Step::Help => self.help.clone(),
            _ => vec![],
        };
        // what the last measuring wrote is the result's to say
        let written = self
            .found
            .map(|f| f.written)
            .filter(|_| self.step == Step::Done);
        // the dot stays on the ring: a square stick's corner reads past 1
        let mag = self.x.hypot(self.y);
        let k = if mag > 1.0 { 1.0 / mag } else { 1.0 };
        View {
            step: self.step.id(),
            stick: self.stick.id(),
            heading: heading(self.step, self.stick, written),
            body: body(self.step, written),
            lines,
            buttons: buttons(self.step).iter().map(|b| b.to_string()).collect(),
            current: self.current as i32,
            hint: hint(self.step).to_owned(),
            legend: LEGEND.iter().map(|w| w.to_string()).collect(),
            turns: self.rim.turns.min(TURNS),
            turns_total: TURNS,
            progress: match self.step {
                Step::Rotate => self.rim.progress(),
                Step::Centre => self.rest.part(STILL_FOR),
                _ => 0.0,
            },
            rim: if self.step == Step::Rotate {
                self.rim.max()
            } else {
                vec![]
            },
            rim_reached: if self.step == Step::Rotate {
                self.rim.reached()
            } else {
                vec![]
            },
            x: self.x * k,
            y: self.y * k,
            centre_verdict,
            range_verdict,
            written: written.map_or("", Written::id),
            written_text: written.map_or("", Written::text),
        }
    }
}

/// `Calibration`, member by member.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub step: &'static str,
    pub stick: &'static str,
    pub heading: String,
    pub body: String,
    pub lines: Vec<String>,
    pub buttons: Vec<String>,
    pub current: i32,
    pub hint: String,
    pub legend: Vec<String>,
    pub turns: i32,
    pub turns_total: i32,
    pub progress: f32,
    pub rim: Vec<f32>,
    pub rim_reached: Vec<bool>,
    pub x: f32,
    pub y: f32,
    pub centre_verdict: &'static str,
    pub range_verdict: &'static str,
    pub written: &'static str,
    pub written_text: &'static str,
}

impl View {
    /// No wizard: the form shows.
    pub fn closed() -> View {
        View {
            step: "",
            stick: "left",
            heading: String::new(),
            body: String::new(),
            lines: vec![],
            buttons: vec![],
            current: 0,
            hint: String::new(),
            legend: LEGEND.iter().map(|w| w.to_string()).collect(),
            turns: 0,
            turns_total: TURNS,
            progress: 0.0,
            rim: vec![],
            rim_reached: vec![],
            x: 0.0,
            y: 0.0,
            centre_verdict: "",
            range_verdict: "",
            written: "",
            written_text: "",
        }
    }
}

/// The heading of a step (`written`: what the measuring wrote, on the result).
pub fn heading(step: Step, stick: Stick, written: Option<Written>) -> String {
    match step {
        Step::Test => format!("{} stick test", stick.word()),
        Step::Rotate => format!("{} rotation", stick.word()),
        Step::Centre => format!("{} stick at rest", stick.word()),
        Step::Done if written == Some(Written::Refused) => "Not calibrated".to_owned(),
        Step::Done => "Calibration complete!".to_owned(),
        Step::Help => "Calibrate the controller itself".to_owned(),
    }
}

/// What a step asks or tells (`written`: what the measuring wrote, on the result).
pub fn body(step: Step, written: Option<Written>) -> String {
    match step {
        Step::Test => "Before recalibrating, move the thumbstick all the way round and then let it rest: the chart below shows how it does against what is expected.".to_owned(),
        Step::Rotate => format!(
            "Move the thumbstick in a circle, keeping it all the way to the outside edge, for {TURNS} rotations."
        ),
        Step::Centre => "Let go of the thumbstick and keep your hands off the controller for a moment.".to_owned(),
        Step::Done => match written {
            Some(Written::Correction) => "Check and see if you're happy with the result. The centre and the range of this stick are corrected before any game sees them.",
            Some(Written::DeadZone) => "Check and see if you're happy with the result. This stick is centred and reaches all the way, so only a dead zone was set, for the way it trembles at rest.",
            Some(Written::Nothing) => "Check and see if you're happy with the result. This stick is centred and reaches all the way by itself, so it needs no correction.",
            Some(Written::Refused) => "This stick is further off than can be corrected here, so nothing was changed. Try again, or see Get help for the controller's own calibration.",
            Some(Written::Zones) | None => "Check and see if you're happy with the result. The dead zone and the outer limit of this stick were set from what was measured.",
        }.to_owned(),
        Step::Help => "Beyond what was measured here, the controller may have a calibration routine of its own:".to_owned(),
    }
}

/// The buttons of a step, in order.
pub fn buttons(step: Step) -> &'static [&'static str] {
    match step {
        Step::Test => &["Recalibrate"],
        Step::Rotate | Step::Centre => &[],
        Step::Done => &["Exit", "Try again", "Get help"],
        Step::Help => &["Back"],
    }
}

/// The line under the buttons.
pub fn hint(step: Step) -> &'static str {
    match step {
        Step::Test | Step::Done => "Move with the D-pad: the stick is under test",
        Step::Rotate | Step::Centre => "Press B to cancel",
        Step::Help => "",
    }
}

/// The controller's own calibration routine, one line each, by its USB ids (`key` is "vid:pid@..."), as far as its
/// maker published one; the last line says what Foyer's own calibration does when none is known.
pub fn help_lines(key: &str, _name: &str) -> Vec<String> {
    let lower = key.to_ascii_lowercase();
    let (vid, pid) = match lower.split_once(':') {
        Some((v, rest)) => (v, rest.split('@').next().unwrap_or("")),
        None => ("", ""),
    };
    let l: &[&str] = match (vid, pid) {
        ("3537", "100a") => &[
            "GameSir G7 Pro: set the trigger switch to analog (the long travel).",
            "Hold View + Xbox + Menu until the Xbox light flashes slowly.",
            "With everything untouched, press A.",
            "Pull both triggers fully three times, and turn both sticks round the edge three times.",
            "Press A: a solid light means it is done.",
        ],
        ("3537", "1098") => &[
            "GameSir Nova 2 Lite: hold View + Home + Menu until the Home light flashes slowly.",
            "Pull LT and RT fully three times.",
            "Turn both sticks round the edge three times.",
            "Press A: a solid white Home light means it is done.",
        ],
        ("3537", _) => &[
            "Most GameSir pads: hold View + Home + Menu until the Home light flashes slowly.",
            "Pull both triggers fully three times, turn both sticks round the edge three times.",
            "Press A: a solid light means it is done.",
        ],
        ("045e", _) => &[
            "Xbox controllers calibrate their sticks in firmware: the Xbox Accessories app runs it.",
            "The calibration here evens out what the controller sends, enough for most drift.",
        ],
        ("054c", _) => &[
            "DualShock 4 and DualSense: dualshock-tools.github.io calibrates the sticks in a browser.",
        ],
        ("057e", _) => &[
            "Switch Pro: on the Switch, System Settings → Controllers and Sensors → Calibrate Sticks.",
        ],
        _ => &[
            "This controller's maker publishes no calibration routine Foyer knows.",
            "What is set here evens out the drift and the reach that were measured.",
            "Advanced settings go further.",
        ],
    };
    l.iter().map(|s| s.to_string()).collect()
}

#[cfg(test)]
#[path = "calib_tests.rs"]
mod tests;
