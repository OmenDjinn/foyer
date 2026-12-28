//! The controller order page: what its rows show and what a press does. Pure logic over
//! [`State`], shared by the in-game overlay and the console so both pages behave the same and are
//! tested without a screen, a pad or a bus.
//!
//! The rows are the player slots (at least [`SLOTS`], "None" where no pad sits), then the pads that
//! are ignored (not on: games do not get them). A row has three small buttons besides the row itself: move down, move up and identify
//! ([`CELL_DOWN`], [`CELL_UP`], [`CELL_IDENT`]). The host owns the cursor (row and cell) and calls
//! [`PadPage::press`] with it; the answer is a [`Do`] it carries out, a [`Job`] going to a thread
//! that owns the InputPlumber client ([`run`]).

use crate::inputplumber::{Pad, Plumber, State, is_sony_key};
use crate::pad_actions::{off_short, off_toast};
use crate::pad_battery::{Battery, PadSeen, battery_of};
use std::time::Duration;

/// What the page says when only one pad is on and it is asked to go off.
pub const LAST_ON: &str = "One controller has to stay on";
/// The status line when InputPlumber is not managing the controllers.
pub const NOT_RUNNING: &str = "InputPlumber is off: games see the controllers as they are";
/// The status line when there is no controller.
pub const NO_PADS: &str = "No controllers";
/// The status line before the first answer.
pub const LOOKING: &str = "Looking for controllers\u{2026}";
/// The one row of the page when InputPlumber does not answer.
pub const OFF_ROW: &str = lco_core::guide::IP_OFF;
/// What the page says when X is pressed on a pad that has no off command (the 2.4 GHz and USB
/// pads): says why and what to do. One short line: the guide's note and the overlay's footer are
/// about 25 to 45 characters wide and elide the rest (the toast has the full sentence).
pub const NO_OFF: &str = "No off command. Hold its Home button.";
/// How many reads in a row may fail before the page says InputPlumber does not answer.
pub const FAILS_UNREACHABLE: u8 = 2;
/// The player slots the page always shows, like Steam's four; more when more pads are on.
pub const SLOTS: usize = 4;

/// The row itself.
pub const CELL_ROW: usize = 0;
/// The "move down" button of a player row.
pub const CELL_DOWN: usize = 1;
/// The "move up" button of a player row.
pub const CELL_UP: usize = 2;
/// The "identify" button of a pad row.
pub const CELL_IDENT: usize = 3;

/// A change for the worker; each answers with the state read afterwards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// Read the state.
    State,
    /// A new player order (pad paths of the pads that are on).
    Order(Vec<String>),
    /// One pad used or ignored for games (nothing is sent to the pad itself).
    On(String, bool),
    /// Turn a Bluetooth pad off ([`Plumber::power_off`]).
    Off(String),
    /// Make the pad rumble so the player sees which one it is.
    Identify(String),
}

/// The buttons that mean something on the page (up/down/left/right move the cursor, see
/// [`PadPage::step_cell`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// A
    Accept,
    /// B
    Back,
    /// LB
    Lb,
    /// RB
    Rb,
    /// X
    X,
    /// Y: the layout profiles of the player slot under the cursor.
    Y,
    /// The identify button of a pad row (its cell, or the same press from a host that has a key for it).
    Identify,
}

/// What a press asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Do {
    /// Nothing.
    Nothing,
    /// Leave the page.
    Back,
    /// Run a job; the cursor stays on the row with this id.
    Run(Job, String),
    /// Say this in the status line.
    Refuse(&'static str),
    /// Open the layout profile menu of a player slot (0 is Player 1, the key of the layout tables). Asked for
    /// by Y on any slot row, an empty one too: a slot has a profile whether or not a pad sits in it.
    Profiles(u32),
}

/// One row of the page (the fields of the theme API's `GuideRow`, 1.14; NXE calls it `PageRow`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Row {
    /// The pad's path, "slot-N" for an empty slot, "off" for the unreachable row.
    pub id: String,
    /// The pad's name ([`Pad::display_name`]), "None" for an empty slot.
    pub label: String,
    /// "Player N", "Ignored".
    pub detail: String,
    /// The row can be pressed.
    pub enabled: bool,
    /// Dull, as a pad that InputPlumber is told to ignore (games do not get it), or one that dropped out and whose
    /// place is kept ([`Pad::empty`]).
    pub off: bool,
    /// A pad sits here.
    pub pad: bool,
    /// Bluetooth: it can be turned off.
    pub wireless: bool,
    /// The player number, 0 for a pad that is ignored.
    pub slot: i32,
    /// "Move up" works.
    pub up: bool,
    /// "Move down" works.
    pub down: bool,
    /// "Identify" works (the pad can rumble).
    pub ident: bool,
    /// The look of the player light: "xbox" or "playstation".
    pub family: String,
    /// The layout profile of a player slot as the order page shows it ("Default", "Racing",
    /// "Story \u{b7} this game"); empty on rows that are not player slots (see [`PadPage::set_profiles`]).
    pub profile: String,
    /// The row is the one in use, on the profile pages (the profile of the slot, the template chosen).
    pub checked: bool,
    /// The battery of the pad, None when it is not known (see [`PadPage::set_batteries`]).
    pub battery: Option<Battery>,
    /// Which controller it is for a picture: "xbox", "ds4" or "dualsense"; empty on rows that are no pad, but for those
    /// [`of_player`] is about.
    pub model: String,
    /// How it is connected, in words ("USB", "Bluetooth", "Not connected"); empty on rows that are no pad.
    pub link: String,
}

/// The look of the player light of a pad key ("054c:..." is Sony).
pub fn light_family(key: &str) -> &'static str {
    if is_sony_key(key) {
        "playstation"
    } else {
        "xbox"
    }
}

fn pad_row(p: &Pad) -> Row {
    let link = match p {
        _ if p.empty => "Not connected",
        _ if p.wireless => "Bluetooth",
        _ => "USB",
    };
    Row {
        id: p.path.clone(),
        label: p.display_name(),
        enabled: true,
        off: p.empty,
        pad: true,
        wireless: p.wireless,
        ident: p.rumble,
        family: light_family(&p.key).into(),
        model: p.model().into(),
        link: link.into(),
        ..Row::default()
    }
}

/// The page: the state as last read and the rows made from it.
#[derive(Debug, Clone, Default)]
pub struct PadPage {
    /// The last good state; None before the first answer.
    pub state: Option<State>,
    /// InputPlumber does not answer: the first read failed, or two reads in a row did.
    pub unreachable: bool,
    /// Reads that failed one after the other.
    fails: u8,
    /// What each player slot's layout profile is called, in slot order (what the host read from the layout
    /// file; see [`PadPage::set_profiles`]).
    profiles: Vec<String>,
    /// The pads that are really there, with their batteries (see [`PadPage::set_batteries`]).
    batteries: Vec<PadSeen>,
    rows: Vec<Row>,
}

/// `rows` as the rows of a page about the player of `slot` (0 first): each names that player's controller for a picture.
/// `players` are the rows of [`PadPage::rows`]; a slot with no controller names none.
pub fn of_player(mut rows: Vec<Row>, players: &[Row], slot: u32) -> Vec<Row> {
    if let Some(p) = players.iter().find(|p| p.pad && p.slot == slot as i32 + 1) {
        for r in &mut rows {
            r.model.clone_from(&p.model);
        }
    }
    rows
}

impl PadPage {
    /// A page that has read nothing yet.
    pub fn new() -> PadPage {
        PadPage::default()
    }

    /// Takes the answer of a [`Job`]. An error keeps the last good state (a read that fails once
    /// must not empty the page); with none yet, or after [`FAILS_UNREACHABLE`] in a row, it makes
    /// the page "unreachable".
    pub fn apply(&mut self, answer: Result<State, String>) {
        match answer {
            Ok(s) => {
                self.state = Some(s);
                self.unreachable = false;
                self.fails = 0;
            }
            Err(_) => {
                self.fails = self.fails.saturating_add(1);
                if self.state.is_none() || self.fails >= FAILS_UNREACHABLE {
                    self.unreachable = true;
                }
            }
        }
        self.rows = self.build();
    }

    /// Sets the layout profile text of every player slot, in slot order (the first is Player 1), and
    /// rebuilds the rows. The hosts fill it from [`crate::layout::Layouts::slot_label`] (through
    /// [`crate::profile_rows::slot_text`]); a slot with no entry shows nothing. Kept apart from the pad
    /// state because the profiles come from a file, the pads from InputPlumber.
    pub fn set_profiles(&mut self, profiles: Vec<String>) {
        if self.profiles != profiles {
            self.profiles = profiles;
            self.rows = self.build();
        }
    }

    /// Sets the batteries (what [`crate::pad_battery`] last saw) and rebuilds the rows. Apart from the pad state
    /// because they come from the kernel, the pads from InputPlumber; a pad is matched by its key.
    pub fn set_batteries(&mut self, seen: &[PadSeen]) {
        if self.batteries != seen {
            self.batteries = seen.to_vec();
            self.rows = self.build();
        }
    }

    /// The rows now.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The rows from the state: the player slots (at least four), then the pads that are ignored.
    fn build(&self) -> Vec<Row> {
        if self.unreachable {
            return vec![Row {
                id: "off".into(),
                label: OFF_ROW.into(),
                ..Row::default()
            }];
        }
        let Some(s) = &self.state else {
            return Vec::new();
        };
        let pad_row = |p: &Pad| Row {
            battery: battery_of(&self.batteries, &p.key).filter(|_| !p.empty),
            ..pad_row(p)
        };
        let on: Vec<&Pad> = s.pads.iter().filter(|p| p.on).collect();
        let mut v = Vec::new();
        if !s.pads.is_empty() {
            for n in 1..=on.len().max(SLOTS) {
                let mut it = match on.get(n - 1) {
                    Some(p) => {
                        let mut it = pad_row(p);
                        it.up = n > 1;
                        it.down = n < on.len();
                        it
                    }
                    None => Row {
                        id: format!("slot-{n}"),
                        label: "None".into(),
                        ..Row::default()
                    },
                };
                it.slot = n as i32;
                it.detail = format!("Player {n}");
                it.profile = self.profiles.get(n - 1).cloned().unwrap_or_default();
                v.push(it);
            }
            for p in s.pads.iter().filter(|p| !p.on) {
                let mut it = pad_row(p);
                it.detail = "Ignored".into();
                it.off = true;
                v.push(it);
            }
        }
        v
    }

    /// The status line: why the page may be empty, else nothing.
    pub fn status(&self) -> String {
        match &self.state {
            _ if self.unreachable => OFF_ROW.into(),
            Some(s) if !s.managing => NOT_RUNNING.into(),
            Some(s) if s.pads.is_empty() => NO_PADS.into(),
            Some(_) => String::new(),
            None => LOOKING.into(),
        }
    }

    /// The pad at `path`.
    pub fn pad(&self, path: &str) -> Option<&Pad> {
        self.state.as_ref()?.pads.iter().find(|p| p.path == path)
    }

    /// Paths of the pads that are on, in player order.
    fn on_paths(&self) -> Vec<String> {
        self.state
            .iter()
            .flat_map(|s| s.pads.iter())
            .filter(|p| p.on)
            .map(|p| p.path.clone())
            .collect()
    }

    /// Whether `pad` is the only controller there is for games.
    fn is_last(&self, pad: &Pad) -> bool {
        let mut pads = self.state.iter().flat_map(|s| &s.pads);
        pad.on && !pads.any(|p| p.on && !p.empty && p.path != pad.path)
    }

    /// The order with the pad `path` one place `down` or up among the on pads; None at the end.
    pub fn moved(&self, path: &str, down: bool) -> Option<Vec<String>> {
        let mut v = self.on_paths();
        let i = v.iter().position(|p| p == path)?;
        let j = if down { i + 1 } else { i.checked_sub(1)? };
        if j >= v.len() {
            return None;
        }
        v.swap(i, j);
        Some(v)
    }

    /// Whether the row `row` has the part `cell` at all (greyed or live).
    pub fn has_cell(&self, row: usize, cell: usize) -> bool {
        let Some(it) = self.rows.get(row) else {
            return false;
        };
        match cell {
            CELL_ROW => true,
            CELL_DOWN | CELL_UP => it.pad && it.slot > 0,
            CELL_IDENT => it.pad,
            _ => false,
        }
    }

    /// Whether `cell` of `row` does something now.
    pub fn live_cell(&self, row: usize, cell: usize) -> bool {
        let Some(it) = self.rows.get(row) else {
            return false;
        };
        self.has_cell(row, cell)
            && match cell {
                CELL_ROW => it.enabled,
                CELL_DOWN => it.down,
                CELL_UP => it.up,
                _ => it.ident,
            }
    }

    /// The part the cursor shows on `row` when the player last chose `want`: the same column if the
    /// row has it (a greyed one too, so the cursor keeps its column), else the row itself.
    pub fn cell_at(&self, row: usize, want: usize) -> usize {
        if self.has_cell(row, want) {
            want
        } else {
            CELL_ROW
        }
    }

    /// Left/right from `cell` of `row`: the next live part that way, else where it is.
    pub fn step_cell(&self, row: usize, cell: usize, right: bool) -> usize {
        let mut c = cell as i32;
        loop {
            c += if right { 1 } else { -1 };
            if !(0..=CELL_IDENT as i32).contains(&c) {
                return cell;
            }
            if self.live_cell(row, c as usize) {
                return c as usize;
            }
        }
    }

    /// The keys of the focused row as (key, what it does): "a", "pages" (LB/RB), "y" (the slot's profile menu,
    /// player rows only; Identify is the cell on the row), "x", "start" (Controller settings, 1.27: the
    /// console and the overlay both open that page), "b".
    pub fn legend(&self, current: usize) -> Vec<(&'static str, String)> {
        let mut v = Vec::new();
        if let Some(it) = self.rows.get(current)
            && self.state.is_some()
        {
            let p = self.pad(&it.id);
            if let Some(p) = p.filter(|p| !p.empty) {
                v.push(("a", if p.on { "Ignore" } else { "Use" }.to_string()));
            }
            if p.is_some_and(|p| p.on) {
                v.push(("pages", "Move".to_string()));
            }
            // Y is the slot's profile menu on every player row, an empty slot too
            if it.slot > 0 {
                v.push(("y", "Profile".to_string()));
            }
            if p.is_some_and(|p| p.wireless) {
                v.push(("x", "Turn off".to_string()));
            }
        }
        v.push(("start", "Settings".to_string()));
        v.push(("b", "Back".to_string()));
        v
    }

    /// The key legend of the focused row as one line: "A Ignore \u{b7} LB/RB Move \u{b7} ... \u{b7} B Back".
    pub fn hint(&self, current: usize) -> String {
        self.legend(current)
            .iter()
            .map(|(k, t)| {
                let key = match *k {
                    "pages" => "LB/RB".to_string(),
                    k => k.to_uppercase(),
                };
                format!("{key} {t}")
            })
            .collect::<Vec<_>>()
            .join(" \u{b7} ")
    }

    /// What `act` asks for with the part `cell` of the row `current` focused.
    pub fn press(&self, act: Act, current: usize, cell: usize) -> Do {
        let Some(it) = self.rows.get(current) else {
            // no rows (nothing read yet): B still leaves
            return if act == Act::Back {
                Do::Back
            } else {
                Do::Nothing
            };
        };
        let cell = self.cell_at(current, cell);
        if act == Act::Accept && cell != CELL_ROW {
            if !self.live_cell(current, cell) {
                return Do::Nothing;
            }
            return match cell {
                CELL_DOWN => self.press(Act::Rb, current, CELL_ROW),
                CELL_UP => self.press(Act::Lb, current, CELL_ROW),
                _ => self.press(Act::Identify, current, CELL_ROW),
            };
        }
        match act {
            Act::Back => Do::Back,
            Act::Accept => match self.pad(&it.id) {
                Some(p) if p.empty => Do::Nothing,
                Some(p) if self.is_last(p) => Do::Refuse(LAST_ON),
                Some(p) => Do::Run(Job::On(p.path.clone(), !p.on), p.path.clone()),
                None => Do::Nothing,
            },
            Act::Lb | Act::Rb => match self
                .pad(&it.id)
                .filter(|p| p.on)
                .and_then(|p| self.moved(&p.path, act == Act::Rb))
            {
                Some(order) => Do::Run(Job::Order(order), it.id.clone()),
                None => Do::Nothing,
            },
            Act::Y if it.slot > 0 => Do::Profiles(it.slot as u32 - 1),
            Act::Y => Do::Nothing,
            Act::Identify => match self.pad(&it.id) {
                Some(p) if it.ident => Do::Run(Job::Identify(p.path.clone()), p.path.clone()),
                _ => Do::Nothing,
            },
            Act::X => match self.pad(&it.id) {
                Some(p) if p.empty => Do::Nothing,
                Some(p) if !p.wireless => Do::Refuse(NO_OFF),
                Some(p) if self.is_last(p) => Do::Refuse(LAST_ON),
                Some(p) => Do::Run(Job::Off(p.path.clone()), p.path.clone()),
                None => Do::Nothing,
            },
        }
    }
}

/// How long InputPlumber needs after a job before the state read shows the result. An order change and
/// a switch on need none when the client [`Plumber::orders_in_place`] (see [`settle_for`]).
pub fn settle_ms(job: &Job) -> u64 {
    match job {
        Job::State | Job::Identify(_) => 0,
        Job::Order(_) | Job::On(..) => 1200,
        Job::Off(_) => 600,
    }
}

/// `s` with its pads in the player order `order` (the on pads' paths, as [`PadPage::moved`] gives
/// them); pads not in `order` follow in their places. It is what an InputPlumber that swaps player
/// slots in place ([`Plumber::orders_in_place`]) answers, so a page can show it before the answer comes.
pub fn with_order(s: &State, order: &[String]) -> State {
    let mut pads: Vec<Pad> = order
        .iter()
        .filter_map(|path| s.pads.iter().find(|p| &p.path == path).cloned())
        .collect();
    pads.extend(s.pads.iter().filter(|p| !order.contains(&p.path)).cloned());
    State {
        managing: s.managing,
        pads,
    }
}

/// [`settle_ms`] for this client: an InputPlumber that swaps player slots in place has the new order
/// when `set_order` returns. A switch on has nothing left to wait for there either: `set_on` returns
/// once the pad has its targets again and the order is put back.
pub fn settle_for(p: &dyn Plumber, job: &Job) -> u64 {
    match job {
        Job::Order(_) | Job::On(_, true) if p.orders_in_place() => 0,
        _ => settle_ms(job),
    }
}

/// Runs a job on a client and reads the state afterwards, after `settle` was asked to wait
/// [`settle_ms`] (the host passes a sleep; tests pass a no-op). Blocking: call it from the thread
/// that owns the client.
pub fn run(p: &dyn Plumber, job: &Job, settle: &dyn Fn(Duration)) -> Result<State, String> {
    run_noted(p, job, settle).into_answer().0
}

/// What [`run_noted`] came to.
#[derive(Debug, PartialEq)]
pub struct Noted {
    /// The state read after the job (read even when the job failed).
    pub state: Result<State, String>,
    /// The job's error (None when it worked, and always None for [`Job::State`], whose error is the
    /// state's).
    pub failed: Option<String>,
    /// What to tell the player of a [`Job::Off`], worked or not: the chord's text ([`off_toast`]) with
    /// the pad's own name, or "Could not turn it off: ...". None for every other job.
    pub said: Option<String>,
    /// [`Noted::said`] short enough for a one-line footer ([`off_short`]).
    pub said_short: Option<String>,
}

impl Noted {
    /// As [`run`] answers: the job's error in place of the state when it failed, and what to say in one
    /// short line ([`Noted::said_short`]).
    pub fn into_answer(self) -> (Result<State, String>, Option<String>) {
        match self.failed {
            Some(e) => (Err(e), self.said_short),
            None => (self.state, self.said_short),
        }
    }
}

/// Like [`run`], but a failed job does not hide the state: the state is read anyway and the job's
/// error comes back beside it, and so does the text for a turned-off pad.
pub fn run_noted(p: &dyn Plumber, job: &Job, settle: &dyn Fn(Duration)) -> Noted {
    // the name the player knows the pad by, read before it is gone
    let (name, key) = match job {
        Job::Off(path) => p
            .state()
            .ok()
            .and_then(|s| s.pads.into_iter().find(|x| &x.path == path))
            .map_or_else(
                || ("The controller".to_owned(), String::new()),
                |x| (x.display_name(), x.key),
            ),
        _ => (String::new(), String::new()),
    };
    let mut said = None;
    let mut said_short = None;
    let done = match job {
        Job::State => Ok(()),
        Job::Order(v) => p.set_order(v),
        Job::On(path, on) => p.set_on(path, *on),
        Job::Off(path) => match p.power_off(path) {
            Ok(how) => {
                // it is told here: its going is no news
                crate::pad_battery::turned_off(&key);
                said = Some(off_toast(&name, how));
                said_short = Some(off_short(&name, how));
                Ok(())
            }
            Err(e) => {
                said = Some(format!("Could not turn it off: {e}"));
                said_short = said.clone();
                Err(e)
            }
        },
        Job::Identify(path) => p.identify(path),
    };
    let ms = settle_for(p, job);
    if done.is_ok() && ms > 0 {
        settle(Duration::from_millis(ms));
    }
    Noted {
        state: p.state(),
        failed: done.err(),
        said,
        said_short,
    }
}

#[cfg(test)]
#[path = "pad_page_tests.rs"]
mod tests;
