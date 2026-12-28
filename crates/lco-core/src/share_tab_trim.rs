//! Trimming a grown clip (Theme API 1.46): its first picture is chosen, then its last one, then whether the part becomes a
//! new clip or takes the place of the old one. All of it is here and in [`crate::trim`]; a theme draws [`TrimView`] and
//! goes on sending the words of the preview, which mean something else for as long as this lasts:
//!
//! * "toggle" (A) takes the picture that is shown, "close" (B) goes one step back, "rewind" and "forward" (Left and
//!   Right) move by a second, `nudge` (LB and RB) by one picture, "play" (Y) plays the part, "edge" (X) goes to the end.
//! * A picture is taken only when the player has arrived at it: what is kept is what was seen.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{Grown, Kind, MenuRow, Msg, Pixels, ShareTab, State, Tick};
use crate::captures::{self, Capture};
use crate::trim::{self, Cut, Fail, Save};
use crate::ui_words::tr;

/// The shortest part, in seconds.
pub const LEAST_S: f64 = 1.0;
/// Left and Right go this far, in seconds.
pub const MOVE_S: f64 = 1.0;
/// Presses this soon after one another are a direction that is held (a theme repeats every 0.2 s or faster).
const HELD: Duration = Duration::from_millis(300);
/// After this many of them the moves get longer: a thirtieth of the clip each, at most half a minute.
const HELD_FOR: u32 = 5;
/// Times nearer than this are the same place of the clip.
const NEAR_S: f64 = 0.05;
/// Times nearer than this are the same picture.
const SAME_S: f64 = 0.002;
/// How long a move waits for the player's word that it is there, at most.
const LANDING: Duration = Duration::from_millis(2500);

/// The rows of the menu a finished choice opens.
pub const SAVE_MENU: [MenuRow; 2] = [
    MenuRow {
        id: "trim-new",
        label: "Save as new clip",
        hint: "The old clip stays as it is.",
    },
    MenuRow {
        id: "trim-replace",
        label: "Replace the old clip",
        hint: "The old one goes to the trash.",
    },
];

/// The row of a clip's menu that begins it.
pub(super) const ROW: MenuRow = MenuRow {
    id: "trim",
    label: "Trim",
    hint: "",
};

/// `Captures.trim-*`: what a theme draws while a clip is trimmed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrimView {
    /// "" (nothing is trimmed), "start", "end", "save" or "saving"
    pub state: &'static str,
    /// where the part that is kept begins, 0 to 1
    pub from: f32,
    /// where it ends, 0 to 1
    pub to: f32,
    /// pictures from all over the clip, side by side; the same `Arc` as long as it is the same picture
    pub strip: Option<Arc<Pixels>>,
    /// the words over its left end
    pub start_text: String,
    /// the words over its middle
    pub title: String,
    /// the words over its right end
    pub end_text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Start,
    End,
    Save,
    Saving,
}

/// A move the player has not finished yet. The bar and the time stand where it goes from the press on.
struct Move {
    /// the first look at the player after it
    since: Option<Instant>,
    /// it goes to the end of the clip
    end: bool,
    /// it is a step on, from the picture of this time
    on: Option<f64>,
}

/// The trimming of a grown clip.
pub(super) struct Trim {
    step: Step,
    /// the time of the last picture of the clip, once it was shown
    last: Option<f64>,
    /// a step on from the picture of this time came back to it: none is after it
    stays: Option<f64>,
    /// the first and the last picture that are kept, by their times
    from: f64,
    to: f64,
    strip: Option<Arc<Pixels>>,
    /// the part plays
    plays: bool,
    /// and goes to the end of the clip
    to_end: bool,
    moving: Option<Move>,
    /// "take this picture" was said while the player was still on its way to it
    take: bool,
    /// the direction that is held, how often it came, and when last
    held: (i32, u32, Option<Instant>),
    /// the clip was paused before
    was_held: bool,
}

/// What does the work: [`trim::save`] and [`trim::strip`], or a test's own.
#[derive(Clone)]
pub(super) struct Tools {
    pub(super) save: SaveFn,
    pub(super) strip: StripFn,
}

type SaveFn = Arc<dyn Fn(&Capture, f64, f64, Save, &Path) -> Result<Cut, Fail> + Send + Sync>;
type StripFn = Arc<dyn Fn(&Path, f64) -> Result<Pixels, String> + Send + Sync>;

impl Default for Tools {
    fn default() -> Tools {
        Tools {
            save: Arc::new(trim::save_apart),
            strip: Arc::new(trim::strip),
        }
    }
}

/// A saved part as a card: its id, the capture, its thumbnail when that could be made.
pub(super) type Card = (String, Capture, Option<Arc<Pixels>>);

/// "0:12.35"
fn exact_clock(s: f64) -> String {
    let c = (s.max(0.0) * 100.0).round() as u64;
    format!("{}:{:02}.{:02}", c / 6000, c / 100 % 60, c % 100)
}

impl Trim {
    fn new(was_held: bool) -> Trim {
        Trim {
            step: Step::Start,
            last: None,
            stays: None,
            from: 0.0,
            to: 0.0,
            strip: None,
            plays: false,
            to_end: false,
            moving: None,
            take: false,
            held: (0, 0, None),
            was_held,
        }
    }

    /// The player was told to go somewhere, or to stand: the next time it tells is that of the picture it shows then.
    fn expect(&mut self, end: bool) {
        (self.plays, self.to_end) = (false, false);
        self.moving = Some(Move {
            since: None,
            end,
            on: None,
        });
    }

    /// How far a press goes: [`MOVE_S`], more when the direction is held in a long clip.
    pub(super) fn stride(&mut self, dir: i32, dur: f64, now: Instant) -> f64 {
        let (was, n, last) = self.held;
        let again = was == dir && last.is_some_and(|t| now.duration_since(t) < HELD);
        let n = if again { n + 1 } else { 1 };
        self.held = (dir, n, Some(now));
        if n > HELD_FOR {
            (dur / 30.0).clamp(MOVE_S, 30.0)
        } else {
            MOVE_S
        }
    }

    /// The player is needed again soon: something moves on the screen, or a move is not over.
    pub(super) fn busy(&self) -> bool {
        self.plays || self.moving.is_some()
    }

    /// A move is not over yet.
    #[cfg(test)]
    pub(super) fn moves(&self) -> bool {
        self.moving.is_some()
    }

    /// The direction is no longer held.
    #[cfg(test)]
    pub(super) fn let_go(&mut self) {
        self.held = (0, 0, None);
    }

    #[cfg(test)]
    pub(super) fn has_strip(&self) -> bool {
        self.strip.is_some()
    }

    /// The part plays.
    pub(super) fn plays(&self) -> bool {
        self.plays
    }

    /// The player told a time: it is there (what it tells of before a command is not passed on, [`crate::preview`]).
    pub(super) fn told(&mut self, pos: f64) {
        let Some(m) = self.moving.take() else { return };
        if m.end {
            // the sound can go on behind the last picture: the end is where that is
            self.last = Some(pos);
        }
        if m.on.is_some_and(|from| pos < from + SAME_S) {
            self.stays = Some(pos);
        }
    }

    /// The player stands (the part is over), or plays.
    pub(super) fn stands(&mut self, still: bool) {
        self.plays = !still;
        if still && std::mem::take(&mut self.to_end) {
            // it goes back to the last picture now, and tells where that is
            self.expect(true);
        }
    }

    /// Is a move over? `blind`: there is no picture yet, so there is nothing to wait for.
    pub(super) fn settle(&mut self, now: Instant, blind: bool) {
        let Some(m) = &mut self.moving else { return };
        let waited = now.duration_since(*m.since.get_or_insert(now));
        if blind || waited >= LANDING {
            self.moving = None;
        }
    }
}

impl Grown {
    /// The first picture may be the one that is shown.
    fn can_start(&self) -> bool {
        self.pos <= self.dur - LEAST_S
    }

    /// The last picture may be the one that is shown: the part is long enough, and less than the whole clip.
    fn can_end(&self, t: &Trim) -> bool {
        self.pos >= t.from + LEAST_S && !self.is_whole(t)
    }

    /// The part from the first to the last picture.
    fn is_whole(&self, t: &Trim) -> bool {
        t.from < 0.01 && self.on_last(t)
    }

    /// The last picture of the clip is the one that is shown.
    fn on_last(&self, t: &Trim) -> bool {
        // (it begins a picture's time before the end)
        self.pos >= t.last.map_or(self.dur - 0.03, |l| l - SAME_S)
    }

    /// While a clip is trimmed: whether a step back, and one on, has nowhere to go ([`Grown::trim_seek`]).
    pub(super) fn trim_ends(&self, t: &Trim) -> (bool, bool) {
        let first = match t.step {
            Step::Start => 0.0,
            Step::End => t.from,
            Step::Save | Step::Saving => return (true, true),
        };
        let stays = t.stays.is_some_and(|s| (self.pos - s).abs() < SAME_S);
        (self.pos < first + SAME_S, stays || self.on_last(t))
    }

    fn at_end(&self) -> bool {
        self.pos >= self.end_s() - NEAR_S
    }

    /// Where the pictures of the clip end.
    fn end_s(&self) -> f64 {
        let last = self.trim.as_ref().and_then(|t| t.last);
        last.map_or(self.dur, |l| l.min(self.dur))
    }

    /// Goes to this second, within what may be chosen now.
    fn trim_seek(&mut self, to: f64) {
        let Some(t) = &mut self.trim else { return };
        let (low, high) = match t.step {
            Step::Start => (0.0, self.dur),
            Step::End => (t.from, self.dur),
            _ => return,
        };
        let to = to.clamp(low, high.max(low));
        t.take = false;
        let played = t.plays;
        t.expect(to >= self.dur);
        self.pos = to;
        if let Some(p) = &mut self.player {
            if played {
                p.pause();
            }
            p.seek(to);
        }
    }

    /// The part from the start on plays; in the last step all of it.
    fn trim_play(&mut self) {
        let at_end = self.at_end();
        let Some(t) = &mut self.trim else { return };
        let (from, to) = match t.step {
            // from here on, to look for it
            Step::Start if !at_end => (self.pos, self.dur),
            Step::Start => (0.0, self.dur),
            // the end that is looked at is where it stops; none was looked for yet: on to the end of the clip
            Step::End if self.pos >= t.from + LEAST_S => (t.from, self.pos),
            Step::End => (t.from, self.dur),
            Step::Save => (t.from, t.to),
            Step::Saving => return,
        };
        t.take = false;
        t.expect(false);
        if let Some(p) = &mut self.player {
            t.plays = true;
            t.to_end = to >= self.dur;
            self.pos = from;
            p.play_part(from, to);
        }
    }

    fn trim_pause(&mut self) {
        let Some(t) = &mut self.trim else { return };
        t.expect(false);
        if let Some(p) = &mut self.player {
            p.pause();
        }
    }
}

impl ShareTab {
    /// Whether the theme draws the trimming (1.46). Without it no menu offers it.
    pub fn set_trims(&mut self, on: bool) {
        self.trims = on;
    }

    /// A part is being saved. (By a process of its own: this one may end.)
    #[cfg(test)]
    pub(super) fn saving(&self) -> bool {
        self.saving
    }

    /// The rows of the menu of `cap`.
    pub(super) fn menu_rows(&self, cap: &Capture) -> Vec<MenuRow> {
        if self
            .trimming()
            .is_some_and(|t| matches!(t.step, Step::Save | Step::Saving))
        {
            return SAVE_MENU.to_vec();
        }
        let mut rows = super::MENU.to_vec();
        if self.can_trim(cap) {
            rows.insert(0, ROW);
        }
        rows
    }

    /// The title of the menu of `cap`.
    pub(super) fn menu_title(&self, cap: &Capture) -> String {
        match self.trimming() {
            Some(_) => tr("Save trimmed clip"),
            None => cap.game.clone(),
        }
    }

    fn can_trim(&self, cap: &Capture) -> bool {
        let (failed, len) = match &self.grown {
            Some(g) => (g.failed, (g.dur > 0.0).then_some(g.dur)),
            None => (false, cap.len.map(|l| l.as_secs_f64())),
        };
        // (a length nobody has measured yet is not in the way)
        self.trims
            && !self.saving
            && !failed
            && cap.kind == Kind::Clip
            && len.is_none_or(|l| l >= 2.0 * LEAST_S)
    }

    pub(super) fn trimming(&self) -> Option<&Trim> {
        self.grown.as_ref()?.trim.as_ref()
    }

    /// The row "Trim": the clip stands, and its first picture is looked for from where it is.
    pub(super) fn trim_begin(&mut self) {
        let Some((_, cap)) = self.target() else {
            return;
        };
        if !self.can_trim(cap) {
            return;
        }
        // from a card of the wall
        if self.grown.is_none() {
            self.grow();
        }
        self.menu = false;
        let tools = self.tools.clone();
        let Some(g) = &mut self.grown else { return };
        g.skip = None;
        g.ended = false;
        let mut t = Trim::new(g.hold);
        t.expect(false);
        g.trim = Some(t);
        if let Some(p) = &mut g.player {
            p.trim(true);
        }
        let (seq, path, len) = (g.seq, g.cap.path.clone(), g.dur);
        self.work(Msg::Strip(seq, Err("panic".into())), move || {
            let len = if len > 0.0 {
                len
            } else {
                captures::duration(&path).map_or(0.0, |d| d.as_secs_f64())
            };
            Msg::Strip(seq, (tools.strip)(&path, len).map(Arc::new))
        });
    }

    /// The filmstrip is there.
    pub(super) fn trim_strip(&mut self, seq: u64, got: Result<Arc<Pixels>, String>) {
        let t = self
            .grown
            .as_mut()
            .filter(|g| g.seq == seq)
            .and_then(|g| g.trim.as_mut());
        match (t, got) {
            (Some(t), Ok(p)) => t.strip = Some(p),
            // the bar stays plain
            (_, Err(e)) => tracing::warn!("no filmstrip: {e}"),
            _ => {}
        }
    }

    /// The words of the preview while a clip is trimmed.
    pub(super) fn trim_act(&mut self, what: &str, now: Instant) {
        let Some(g) = &mut self.grown else { return };
        let Some(t) = &mut g.trim else { return };
        let looking = matches!(t.step, Step::Start | Step::End);
        match what {
            "toggle" if looking => {
                if t.plays {
                    g.trim_pause();
                }
                if let Some(t) = &mut g.trim {
                    t.take = true;
                }
                self.trim_take();
            }
            "rewind" | "forward" if looking => {
                let dir = if what == "rewind" { -1 } else { 1 };
                let by = t.stride(dir, g.dur, now) * f64::from(dir);
                g.trim_seek(g.pos + by);
            }
            "edge" if t.step == Step::End => g.trim_seek(g.dur),
            "play" if t.plays => g.trim_pause(),
            "play" => g.trim_play(),
            "menu:trim-new" if t.step == Step::Save => self.trim_save(Save::New),
            "menu:trim-replace" if t.step == Step::Save => self.trim_save(Save::Replace),
            "close" | "menu-close" => self.trim_back(),
            _ => {}
        }
    }

    /// One picture on (1) or back (-1).
    pub(super) fn trim_step(&mut self, by: i32) -> bool {
        let Some(g) = &mut self.grown else {
            return false;
        };
        let Some(t) = &mut g.trim else { return false };
        let stuck = by == 0
            || match t.step {
                Step::Start => by < 0 && g.pos <= 0.0,
                Step::End => by < 0 && g.pos <= t.from,
                _ => true,
            };
        if stuck {
            return false;
        }
        t.take = false;
        let played = t.plays;
        t.expect(false);
        if let Some(m) = &mut t.moving {
            m.on = (by > 0).then_some(g.pos);
        }
        if let Some(p) = &mut g.player {
            if played {
                p.pause();
            }
            p.step(by.signum());
        }
        true
    }

    /// Takes the picture that is shown, once the player has arrived at it.
    pub(super) fn trim_take(&mut self) {
        let Some(g) = &mut self.grown else { return };
        let (start, end) = (g.can_start(), g.trim.as_ref().is_some_and(|t| g.can_end(t)));
        let Some(t) = &mut g.trim else { return };
        if !t.take || t.moving.is_some() {
            return;
        }
        t.take = false;
        t.held = (0, 0, None);
        match t.step {
            Step::Start if start => {
                t.from = g.pos;
                t.step = Step::End;
            }
            Step::End if end => {
                t.to = g.pos;
                t.step = Step::Save;
                // what will be saved is seen before it is
                g.trim_play();
                self.menu = true;
            }
            _ => {}
        }
    }

    /// B: one step back.
    fn trim_back(&mut self) {
        let Some(g) = &mut self.grown else { return };
        let Some(t) = &mut g.trim else { return };
        match t.step {
            Step::Start => {
                g.hold = t.was_held;
                g.trim = None;
                if let Some(p) = &mut g.player {
                    p.trim(false);
                }
                self.sync();
            }
            // back on the picture that was taken
            Step::End => {
                let from = t.from;
                t.step = Step::Start;
                g.trim_seek(from);
            }
            Step::Save => {
                let to = t.to;
                t.step = Step::End;
                self.menu = false;
                g.trim_seek(to);
            }
            // it is saved all the same, and says so
            Step::Saving => self.close_preview(),
        }
    }

    fn trim_save(&mut self, how: Save) {
        let Some(g) = &mut self.grown else { return };
        let Some(t) = &mut g.trim else { return };
        if self.saving {
            return;
        }
        t.step = Step::Saving;
        t.plays = false;
        t.moving = None;
        let (from, to, seq, cap, id) = (t.from, t.to, g.seq, g.cap.clone(), g.id.clone());
        if let Some(p) = &mut g.player {
            p.pause();
        }
        self.menu = false;
        self.saving = true;
        let ours = self.is_ours(&cap.path);
        let (trash, cache, save) = (
            self.trash.clone(),
            self.cache.clone(),
            self.tools.save.clone(),
        );
        let size = self.thumb_size;
        let lost = Msg::Trimmed(seq, how, Err(Fail::Other("panic".into())));
        let jobs = self.jobs;
        self.work(lost, move || {
            if !ours {
                let why = Fail::Other("not a clip of Foyer".into());
                return Msg::Trimmed(seq, how, Err(why));
            }
            let got = save(&cap, from, to, how, &trash).and_then(|cut| {
                let new = trim::capture_of(&cut, &cap).ok_or(Fail::Changed)?;
                if how == Save::Replace {
                    super::forget_thumb(&cache, &id);
                }
                // its thumbnail now: the card and the preview have a picture from the start
                let id = captures::id(&new);
                let (thumb, len) = match super::thumb_of(&cache, &id, &new, size) {
                    super::Thumb::Got(p, len) => (Some(p), len),
                    _ => (None, None),
                };
                let new = Capture { len, ..new };
                Ok((cut, (id, new, thumb)))
            });
            Msg::Trimmed(seq, how, got)
        });
        if self.jobs == jobs {
            // no thread
            let mut t = Tick::default();
            self.trimmed(seq, how, Err(Fail::Other("no thread".into())), &mut t);
        }
    }

    /// The part was saved, or not.
    pub(super) fn trimmed(
        &mut self,
        seq: u64,
        how: Save,
        got: Result<(Cut, Card), Fail>,
        t: &mut Tick,
    ) {
        self.saving = false;
        t.changed = true;
        // the preview it came from is still there
        let here = self.grown.as_ref().filter(|g| g.seq == seq);
        let here = here.map(|g| g.id.clone());
        let text = trim::words(&got.as_ref().map(|g| g.0.clone()).map_err(Fail::clone), how);
        match got {
            Ok((_, (id, cap, thumb))) => {
                t.said = Some((text, true));
                if here.is_some() {
                    self.close_preview();
                }
                self.put_card(&id, cap);
                let at = self.list.iter().position(|(i, _)| *i == id);
                if let Some(at) = at.filter(|_| here.is_some()) {
                    self.cursor = at;
                    self.trim_thumbs();
                    if let Some(p) = thumb {
                        self.thumbs.insert(id, p);
                    }
                    self.grow();
                }
                // what a scan under way read is older than this
                self.scan();
            }
            Err(e) => {
                tracing::warn!("not trimmed: {e:?}");
                t.said = Some((text, false));
                if let Some(g) = &mut self.grown
                    && here.is_some()
                    && let Some(t) = &mut g.trim
                {
                    let to = t.to;
                    t.step = Step::End;
                    g.trim_seek(to);
                }
            }
        }
    }

    /// `Captures.trim-*`.
    pub(super) fn trim_view(&self) -> TrimView {
        let Some(g) = &self.grown else {
            return TrimView::default();
        };
        let Some(t) = &g.trim else {
            return TrimView::default();
        };
        let part = |s: f64| {
            if g.dur > 0.0 {
                (s / g.dur).clamp(0.0, 1.0) as f32
            } else {
                0.0
            }
        };
        let start = format!("{} {}", tr("Start"), exact_clock(t.from));
        let at = exact_clock(g.pos);
        let (state, from, to, left, title, right) = match t.step {
            Step::Start => (
                "start",
                0.0,
                1.0,
                at,
                tr("Find the start"),
                exact_clock(g.dur),
            ),
            Step::End => {
                let title = if g.is_whole(t) {
                    "This is the whole clip"
                } else {
                    "Find the end"
                };
                ("end", part(t.from), 1.0, start, tr(title), at)
            }
            Step::Save | Step::Saving => {
                let (state, title) = if t.step == Step::Save {
                    (
                        "save",
                        format!("{} {}", exact_clock(t.to - t.from), tr("kept")),
                    )
                } else {
                    ("saving", tr("Saving\u{2026}"))
                };
                let end = format!("{} {}", tr("End"), exact_clock(t.to));
                (state, part(t.from), part(t.to), start, title, end)
            }
        };
        TrimView {
            state,
            from,
            to,
            strip: t.strip.clone(),
            start_text: left,
            title,
            end_text: right,
        }
    }

    /// The legend while a clip is trimmed, as [`captures::hints`].
    pub(super) fn trim_hints(&self) -> Option<Vec<(&'static str, &'static str)>> {
        let g = self.grown.as_ref()?;
        let t = g.trim.as_ref()?;
        let mut v = Vec::new();
        match t.step {
            Step::Start if g.can_start() => v.push(("a", "Start here")),
            Step::End if g.can_end(t) => v.push(("a", "End here")),
            Step::Save => return Some(vec![("a", "Select"), ("b", "Change the end")]),
            Step::Saving => return Some(vec![("b", "Back")]),
            _ => {}
        }
        v.push(("dpad-h", "1 s"));
        v.push(("lb+rb", "1 picture"));
        if t.step == Step::End && !g.at_end() {
            v.push(("x", "To the end"));
        }
        v.push((
            "y",
            match t.step {
                _ if t.plays => "Pause",
                Step::Start => "Play",
                _ => "Play from the start",
            },
        ));
        v.push(("b", "Back"));
        Some(v)
    }

    /// Nothing of this clip can be shown: there is nothing to choose either.
    pub(super) fn trim_failed(&mut self) {
        if let Some(g) = &mut self.grown
            && g.failed
            && g.trim.as_ref().is_some_and(|t| t.step != Step::Saving)
        {
            g.trim = None;
            self.menu = false;
        }
    }

    /// A player came for a clip that is trimmed already.
    pub(super) fn trim_docked(&mut self) {
        if let Some(g) = &mut self.grown
            && g.trim.is_some()
            && let Some(p) = &mut g.player
        {
            p.trim(true);
        }
    }

    /// After a look at the player: is a move over, and was its picture waited for?
    pub(super) fn trim_look(&mut self, now: Instant) -> bool {
        let Some(g) = &mut self.grown else {
            return false;
        };
        // (a player without pictures never answers)
        let blind =
            g.slot.is_none() && g.player.as_ref().is_none_or(|p| p.state() == State::Poster);
        let Some(t) = &mut g.trim else { return false };
        t.settle(now, blind);
        if t.take && t.moving.is_none() {
            self.trim_take();
            return true;
        }
        false
    }
}
