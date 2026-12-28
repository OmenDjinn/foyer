//! "Controller order" in the guide: the shared page of `lco_desktop::pad_page` as a sub-page of the guide's
//! panel (`GuidePages`). The host owns the cursor (row and part); a worker thread owns the InputPlumber client
//! and runs the jobs. The model (`Order`) is pure and tested without a window.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_desktop::inputplumber::State;
use lco_desktop::layout::{Scope, SlotRef, Template};
use lco_desktop::pad_page::{self, Act, Do, Job, PadPage, Row};
use lco_desktop::profile_rows::{self, Action, Pick, ProfileOp};
use std::sync::mpsc;

/// How often the page looks at the pads again.
pub(super) const REFRESH: Duration = Duration::from_secs(3);
/// The heading of the page.
pub(super) const HEADING: &str = "Controller order";
/// The note when a move, use/ignore, turn-off or identify did not work.
pub(super) const JOB_FAILED: &str = "That did not work";
/// `GuidePages.sub` while the page is open.
pub(super) const SUB: &str = "order";

/// The level of the page: the players, one slot's layout profiles, or what a new profile starts from. Only
/// opening and closing the page reset it: the 3 s read of the pads and the answer of a job leave it alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Level {
    #[default]
    Order,
    /// the profiles of table slot `.0` (0 = Player 1)
    Profiles(u32),
    /// what a new profile for table slot `.0` starts from
    Template(u32),
}

/// What the text entry of "profile-name" is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Named {
    /// a new profile, from this template (none = stock)
    New(Option<Template>),
    /// a new name for this global profile
    Rename(String),
}

/// What a key asks the host to do.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// Nothing.
    Nothing,
    /// The cursor moved (a sound, a redraw).
    Moved,
    /// The page is left.
    Close,
    /// Start: the page is left for Controller settings.
    Settings,
    /// A job for the worker.
    Run(Job),
    /// A refusal to say.
    Refuse(&'static str),
    /// The level changed: the host fills the rows of the sub level and draws.
    Level,
    /// A change of the profiles for the writer.
    Op(ProfileOp),
    /// A name is asked for.
    Name(Named),
    /// The question whether to delete this global profile.
    Delete(String),
    /// The layout editor opens on the profile in use of this slot.
    Edit(u32),
}

/// The page and its cursor.
#[derive(Default)]
pub(super) struct Order {
    pub page: PadPage,
    pub current: usize,
    pub cell: usize,
    /// the row id the cursor goes to when the next answer comes (the pad that was moved)
    focus: Option<String>,
    /// the level shown, the rows of a sub level (the host fills them) and the cursor in them
    pub level: Level,
    pub sub: Vec<Row>,
    pub sub_cur: usize,
}

impl Order {
    /// The key a press of the guide's panel sends: "up", "down", "left", "right", "activate", "back",
    /// "secondary" (X), "start" (Controller settings). LB, RB and Y (`lb`, `rb`, `tertiary`) are understood too when a style sends them.
    pub(super) fn key(&mut self, key: &str) -> Step {
        if self.level != Level::Order {
            return self.sub_key(key);
        }
        let rows = self.page.rows().len();
        match key {
            "up" | "down" => {
                let to = if key == "down" {
                    (self.current + 1).min(rows.saturating_sub(1))
                } else {
                    self.current.saturating_sub(1)
                };
                if rows == 0 || to == self.current {
                    return Step::Nothing;
                }
                self.current = to;
                self.cell = self.page.cell_at(to, self.cell);
                Step::Moved
            }
            "left" | "right" => {
                let to = self.page.step_cell(self.current, self.cell, key == "right");
                if to == self.cell {
                    return Step::Nothing;
                }
                self.cell = to;
                Step::Moved
            }
            "activate" => self.press(Act::Accept),
            "back" => self.press(Act::Back),
            "secondary" => self.press(Act::X),
            "tertiary" => self.press(Act::Y),
            "lb" => self.press(Act::Lb),
            "rb" => self.press(Act::Rb),
            "start" => Step::Settings,
            _ => Step::Nothing,
        }
    }

    /// A key on a sub level: up and down move, A picks or acts, X renames and Y deletes the profile under the
    /// cursor, B goes up one level.
    fn sub_key(&mut self, key: &str) -> Step {
        let at = self.sub.get(self.sub_cur).map(|r| r.id.clone());
        match key {
            "up" | "down" => {
                let to = if key == "down" {
                    (self.sub_cur + 1).min(self.sub.len().saturating_sub(1))
                } else {
                    self.sub_cur.saturating_sub(1)
                };
                if self.sub.is_empty() || to == self.sub_cur {
                    return Step::Nothing;
                }
                self.sub_cur = to;
                Step::Moved
            }
            "activate" => at.map_or(Step::Nothing, |id| self.sub_press(&id)),
            "back" => self.up_a_level(),
            "start" => Step::Settings,
            "secondary" => match at.as_deref().and_then(profile_rows::row_profile) {
                Some(SlotRef::Global(id)) => Step::Name(Named::Rename(id)),
                _ => Step::Nothing,
            },
            "tertiary" => match at.as_deref().and_then(profile_rows::row_profile) {
                Some(SlotRef::Global(id)) => Step::Delete(id),
                _ => Step::Nothing,
            },
            _ => Step::Nothing,
        }
    }

    /// B on a sub level.
    fn up_a_level(&mut self) -> Step {
        self.level = match self.level {
            Level::Template(slot) => Level::Profiles(slot),
            _ => Level::Order,
        };
        self.sub_cur = 0;
        Step::Level
    }

    /// A on the row `id` of a sub level.
    fn sub_press(&mut self, id: &str) -> Step {
        let slot = match self.level {
            Level::Profiles(s) | Level::Template(s) => s,
            Level::Order => return Step::Nothing,
        };
        if let Level::Template(_) = self.level {
            return match profile_rows::parse_template(id) {
                Some(t) => Step::Name(Named::New(Some(t))),
                None => Step::Nothing,
            };
        }
        if let Some(Pick::Slot(to)) = profile_rows::parse_pick(id) {
            return Step::Op(ProfileOp::SlotSet {
                scope: Scope::Global,
                slot,
                to,
            });
        }
        match Action::from_id(id) {
            Some(Action::New) => {
                self.level = Level::Template(slot);
                self.sub_cur = 0;
                Step::Level
            }
            Some(Action::Edit) => Step::Edit(slot),
            Some(Action::Rename) => match self.in_use() {
                Some(id) => Step::Name(Named::Rename(id)),
                None => Step::Nothing,
            },
            Some(Action::Delete) => match self.in_use() {
                Some(id) => Step::Delete(id),
                None => Step::Nothing,
            },
            Some(Action::ResetDefault) => Step::Op(ProfileOp::DefaultReset),
            None => Step::Nothing,
        }
    }

    /// The global profile the open slot uses now (the checked pick row of its page), if it is a named one.
    fn in_use(&self) -> Option<String> {
        self.sub
            .iter()
            .filter(|r| r.checked)
            .find_map(|r| match profile_rows::row_profile(&r.id) {
                Some(SlotRef::Global(id)) => Some(id),
                _ => None,
            })
    }

    /// The slot a Y on the players level opened (0-based).
    pub(super) fn slot_profiles(&mut self, slot: u32) {
        self.level = Level::Profiles(slot);
        self.sub_cur = 0;
    }

    fn press(&mut self, act: Act) -> Step {
        match self.page.press(act, self.current, self.cell) {
            Do::Profiles(slot) => {
                self.slot_profiles(slot);
                Step::Level
            }
            Do::Nothing => Step::Nothing,
            Do::Back => Step::Close,
            Do::Refuse(why) => Step::Refuse(why),
            Do::Run(job, focus) => {
                self.focus = Some(focus);
                Step::Run(job)
            }
        }
    }

    /// The display name of the pad on the row under the cursor.
    fn focused_name(&self) -> Option<String> {
        let id = &self.page.rows().get(self.current)?.id;
        Some(self.page.pad(id)?.display_name())
    }

    /// A press of the pointer on part `cell` of `row`.
    pub(super) fn activate(&mut self, row: usize, cell: usize) -> Step {
        if self.level != Level::Order {
            let Some(id) = self.sub.get(row).map(|r| r.id.clone()) else {
                return Step::Nothing;
            };
            self.sub_cur = row;
            return self.sub_press(&id);
        }
        if row >= self.page.rows().len() {
            return Step::Nothing;
        }
        self.current = row;
        self.cell = self.page.cell_at(row, cell);
        self.press(Act::Accept)
    }

    /// The pointer is over part `cell` of `row`.
    pub(super) fn pointed(&mut self, row: usize, cell: usize) -> bool {
        if self.level != Level::Order {
            let moved = row < self.sub.len() && row != self.sub_cur;
            if moved {
                self.sub_cur = row;
            }
            return moved;
        }
        if row >= self.page.rows().len() {
            return false;
        }
        let at = (row, self.page.cell_at(row, cell));
        let moved = at != (self.current, self.cell);
        (self.current, self.cell) = at;
        moved
    }

    /// The rows show this order at once; the answer of the job confirms it.
    pub(super) fn reorder(&mut self, order: &[String]) {
        if let Some(state) = &self.page.state {
            let state = pad_page::with_order(state, order);
            self.apply(Ok(state));
        }
    }

    /// The answer of a job: the rows are made again and the cursor stays on the row it was on.
    pub(super) fn apply(&mut self, answer: Result<State, String>) {
        self.page.apply(answer);
        let rows = self.page.rows();
        if let Some(id) = self.focus.take()
            && let Some(i) = rows.iter().position(|r| r.id == id)
        {
            self.current = i;
        }
        self.current = self.current.min(rows.len().saturating_sub(1));
        self.cell = self.page.cell_at(self.current, self.cell);
    }
}

/// The prompts of a sub level for the row under the cursor: A, then X and Y on a profile that can be renamed
/// or deleted, then B.
pub(super) fn sub_prompts(rows: &[Row], current: usize) -> Vec<(String, String)> {
    let mut v = vec![("a".to_string(), "Choose".to_string())];
    if rows
        .get(current)
        .is_some_and(|r| matches!(profile_rows::row_profile(&r.id), Some(SlotRef::Global(_))))
    {
        v.push(("x".into(), "Rename".into()));
        v.push(("y".into(), "Delete".into()));
    }
    v.push(("b".into(), "Back".into()));
    v
}

/// The prompts of the console while the page is open: the keys of the focused row
/// ([`PadPage::legend`]) as (glyph, label); "pages" is the LB/RB pair.
pub(super) fn prompts(page: &PadPage, current: usize) -> Vec<(String, String)> {
    page.legend(current)
        .into_iter()
        .map(|(k, t)| {
            let glyph = if k == "pages" { "lb+rb" } else { k };
            (glyph.to_string(), t)
        })
        .collect()
}

/// A row as the theme's `PageRow`.
fn page_row(r: &Row) -> Value {
    Value::Struct(
        [
            ("id", s(&r.id)),
            ("label", s(&r.label)),
            ("detail", s(&r.detail)),
            ("enabled", b(r.enabled)),
            ("off", b(r.off)),
            ("pad", b(r.pad)),
            ("wireless", b(r.wireless)),
            ("slot", n(f64::from(r.slot))),
            ("up", b(r.up)),
            ("down", b(r.down)),
            ("ident", b(r.ident)),
            ("family", s(&r.family)),
            ("profile", s(&r.profile)),
            ("checked", b(r.checked)),
            ("model", s(&r.model)),
            ("link", s(&r.link)),
        ]
        .into_iter()
        .chain(batteries::fields(r.battery))
        .map(|(k, v)| (k.to_string(), v))
        .collect(),
    )
}

/// What the host keeps for the page.
#[derive(Default)]
pub(super) struct Host {
    /// the page is open (`GuidePages.sub` is "order")
    pub open: Cell<bool>,
    st: RefCell<Order>,
    tx: RefCell<Option<mpsc::Sender<Job>>>,
    timer: slint::Timer,
    /// jobs sent and not answered yet
    busy: Cell<u32>,
}

/// The thread that owns the client: one job at a time, the answer to the UI thread. It ends when the page
/// closes (the sender is dropped), after the job it is in (an identify ends its rumble itself).
fn spawn_worker(demo: bool) -> Option<mpsc::Sender<Job>> {
    let (tx, rx) = mpsc::channel::<Job>();
    std::thread::Builder::new()
        .name("lco-order".into())
        .spawn(move || {
            let p = pads::plumber(demo);
            while let Ok(job) = rx.recv() {
                let n = pad_page::run_noted(&*p, &job, &std::thread::sleep);
                // the profiles follow the player slot: a new order puts them on other pads (in-place
                // InputPlumber only; a no-op elsewhere)
                if matches!(job, Job::Order(_)) && n.failed.is_none() {
                    let _ = lco_desktop::layout_apply::after_order(&*p);
                }
                post(move |h| h.order_answer(n.state, n.failed, n.said));
            }
        })
        .ok()
        .map(|_| tx)
}

impl Live {
    /// "Controller order" of the guide's Controllers row (player tab): the sub-page opens and the pads are read.
    pub(super) fn order_open(self: &Rc<Live>) {
        let o = &self.order;
        if o.open.get() {
            return;
        }
        let demo = self.trial || lco_desktop::fakes_required();
        let Some(tx) = spawn_worker(demo) else {
            self.refuse("Controller order could not start.");
            return;
        };
        self.accept();
        *o.st.borrow_mut() = Order::default();
        self.order_fill();
        *o.tx.borrow_mut() = Some(tx);
        o.busy.set(0);
        o.open.set(true);
        self.put("GuidePages", "heading", s(HEADING));
        self.put("GuidePages", "sub", s(SUB));
        self.order_show();
        self.order_send(Job::State);
        let me = Rc::downgrade(self);
        o.timer.start(slint::TimerMode::Repeated, REFRESH, move || {
            if let Some(h) = me.upgrade()
                && h.order.busy.get() == 0
            {
                h.order_send(Job::State);
            }
        });
    }

    /// The prompts of the open page for the cursor where it is; None while the page is closed.
    pub(super) fn order_prompts(&self) -> Option<Vec<(String, String)>> {
        let o = &self.order;
        if !o.open.get() {
            return None;
        }
        let st = o.st.borrow();
        Some(match st.level {
            Level::Order => prompts(&st.page, st.current),
            _ => sub_prompts(&st.sub, st.sub_cur),
        })
    }

    /// The page is left (B, or the guide closed): the worker is let go.
    pub(super) fn order_close(&self) {
        let o = &self.order;
        if !o.open.replace(false) {
            return;
        }
        o.timer.stop();
        *o.tx.borrow_mut() = None;
        self.put("GuidePages", "sub", s(""));
        self.put("GuidePages", "items", rows(Vec::new()));
        self.put("GuidePages", "note", s(""));
        self.put("GuidePages", "pressed", b(false));
    }

    /// The guide's layer changed: the page does not outlive the guide.
    pub(super) fn order_sync(&self, layer: &str) {
        // a name or a delete question on a profile page lies over the guide and gives it back
        let modal = matches!(layer, "text-entry" | "dialog")
            && self.order.st.borrow().level != Level::Order;
        if self.order.open.get() && layer != "main-menu" && !modal {
            self.order_close();
        }
    }

    fn order_send(&self, job: Job) {
        let o = &self.order;
        let sent =
            o.tx.borrow()
                .as_ref()
                .is_some_and(|tx| tx.send(job).is_ok());
        if sent {
            o.busy.set(o.busy.get() + 1);
        }
    }

    /// An answer of the worker; `failed` is the error of a job (not of a plain read), `said` what a turned-off
    /// pad (or the error of turning it off) tells the player: the chord's toast.
    fn order_answer(
        self: &Rc<Live>,
        answer: Result<State, String>,
        failed: Option<String>,
        said: Option<String>,
    ) {
        let o = &self.order;
        // the toast is the only place the player learns whether the pad went off (or stayed on): it is
        // shown even when the page was left while the pad was being turned off
        if let Some(t) = said {
            self.toast(&t);
        }
        if !o.open.get() {
            return;
        }
        o.busy.set(o.busy.get().saturating_sub(1));
        if o.busy.get() > 0 && failed.is_none() {
            // the rows show what a later job asks for already, and its answer is on the way
            return;
        }
        o.st.borrow_mut().apply(answer);
        self.order_fill();
        self.order_show();
        if failed.is_some() {
            self.sound("error");
            self.put("GuidePages", "note", s(JOB_FAILED));
        }
    }

    /// The rows of the sub level and the profile names of the slots, read from the layouts the console keeps.
    fn order_fill(&self) {
        let mut st = self.order.st.borrow_mut();
        let texts = self.layout_slot_texts(st.page.rows().len().max(pad_page::SLOTS));
        st.page.set_profiles(texts);
        st.page.set_batteries(&lco_desktop::pad_battery::now());
        let rows = match st.level {
            Level::Order => return,
            Level::Profiles(slot) => {
                pad_page::of_player(self.layout_profile_rows(slot), st.page.rows(), slot)
            }
            Level::Template(slot) => {
                pad_page::of_player(self.layout_template_rows(), st.page.rows(), slot)
            }
        };
        st.sub_cur = st.sub_cur.min(rows.len().saturating_sub(1));
        st.sub = rows;
    }

    /// Puts the rows, the cursor and the status line on `GuidePages`.
    fn order_show(&self) {
        let (items, cur, cell, note, heading) = {
            let st = self.order.st.borrow();
            match st.level {
                Level::Order => (
                    st.page.rows().iter().map(page_row).collect::<Vec<_>>(),
                    st.current,
                    st.cell,
                    st.page.status(),
                    HEADING.to_string(),
                ),
                level => (
                    st.sub.iter().map(page_row).collect::<Vec<_>>(),
                    st.sub_cur,
                    0,
                    String::new(),
                    match level {
                        Level::Profiles(slot) => profile_rows::profiles_heading(slot),
                        _ => profile_rows::TEMPLATE_HEADING.to_string(),
                    },
                ),
            }
        };
        self.put("GuidePages", "heading", s(&heading));
        let ps = self.pads.family("xbox") == "playstation";
        self.put(
            "GuidePages",
            "family",
            s(if ps { "playstation" } else { "xbox" }),
        );
        self.put("GuidePages", "items", rows(items));
        self.put("GuidePages", "current", n(cur as f64));
        self.put("GuidePages", "cell", n(cell as f64));
        self.put("GuidePages", "note", s(&note));
    }

    /// The profiles or the slot table changed (a write reached the file): the sub level and the slot names are
    /// read again.
    pub(super) fn order_profiles_changed(&self) {
        if self.order.open.get() {
            self.order_fill();
            self.order_show();
        }
    }

    /// A profile was made from the Template level: back to the slot's profile page, where it is picked.
    pub(super) fn order_profile_made(self: &Rc<Live>, id: Option<String>) {
        let o = &self.order;
        if !o.open.get() {
            return;
        }
        let slot = match o.st.borrow().level {
            Level::Template(slot) | Level::Profiles(slot) => slot,
            Level::Order => return,
        };
        if let Some(id) = id {
            let op = ProfileOp::SlotSet {
                scope: Scope::Global,
                slot,
                to: SlotRef::Global(id),
            };
            self.layout_profile_op(op);
        }
        o.st.borrow_mut().level = Level::Profiles(slot);
        self.order_fill();
        self.order_show();
    }

    fn order_step(self: &Rc<Live>, step: Step) {
        match step {
            Step::Nothing => {}
            Step::Moved => {
                self.sound("list-click");
                self.order_show();
            }
            Step::Close => {
                self.sound("back");
                self.order_close();
            }
            Step::Settings => {
                self.order_close();
                self.accept();
                self.close_layers();
                self.go("settings", "pads", "");
            }
            Step::Run(job) => {
                self.sound("accept-layer");
                self.order_flash();
                if let Job::Order(order) = &job {
                    self.order.st.borrow_mut().reorder(order);
                }
                self.order_send(job);
                self.order_show();
            }
            Step::Level => {
                self.sound("list-click");
                self.order_fill();
                self.order_show();
            }
            Step::Op(op) => {
                self.sound("accept-layer");
                self.order_flash();
                self.layout_profile_op(op);
                self.order_fill();
                self.order_show();
            }
            Step::Name(named) => {
                self.sound("accept-layer");
                self.layout_profile_name(named);
            }
            Step::Delete(id) => {
                self.sound("accept-layer");
                self.layout_profile_delete_ask(&id);
            }
            Step::Edit(slot) => {
                self.sound("accept-layer");
                let in_use = self.layout_slot_profile(slot);
                self.order_close();
                self.close_layers();
                self.layout_profile_open(in_use);
            }
            Step::Refuse(why) => {
                self.sound("error");
                self.put("GuidePages", "note", s(why));
                // the note is narrow and the next move or poll wipes it: the full sentence goes to the
                // toast (drawn over the guide), as for the Guide+Y chord
                if why == pad_page::NO_OFF
                    && let Some(name) = self.order.st.borrow().focused_name()
                {
                    self.toast(&lco_desktop::pad_actions::no_off_toast(&name));
                }
            }
        }
    }

    /// The row looks pressed for a moment.
    fn order_flash(self: &Rc<Live>) {
        self.put("GuidePages", "pressed", b(true));
        let me = Rc::downgrade(self);
        slint::Timer::single_shot(Duration::from_millis(140), move || {
            if let Some(h) = me.upgrade() {
                h.put("GuidePages", "pressed", b(false));
            }
        });
    }

    /// `GuidePages.key(...)`.
    pub(super) fn order_key(self: &Rc<Live>, key: &str) {
        if !self.order.open.get() {
            return;
        }
        let step = self.order.st.borrow_mut().key(key);
        self.order_step(step);
    }

    /// `GuidePages.activate(row)` and `activate-cell(row, cell)`.
    pub(super) fn order_activate(self: &Rc<Live>, row: usize, cell: usize) {
        if !self.order.open.get() {
            return;
        }
        let step = self.order.st.borrow_mut().activate(row, cell);
        self.order_step(step);
    }

    /// `GuidePages.pointed(row, cell)`.
    pub(super) fn order_pointed(&self, row: usize, cell: usize) {
        if self.order.open.get() && self.order.st.borrow_mut().pointed(row, cell) {
            self.order_show();
        }
    }
}

#[cfg(test)]
#[path = "order_tests.rs"]
mod tests;
