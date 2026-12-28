//! What the menu shows and what a press does: pure logic over the controllers' state, so it is
//! tested without a screen, a pad or a bus (the window and the worker are in lib.rs).

use crate::pad::Act;
use crate::style::Item;
use lco_core::apps;
use lco_core::pad_combo::PadButton;
use lco_desktop::inputplumber::State;
use lco_desktop::layout::{Layouts, SlotRef, Template};
use lco_desktop::pad_page::{self, PadPage};
use lco_desktop::profile_rows::{self, Action, Pick, ProfileOp};

pub use lco_desktop::pad_page::{CELL_DOWN, CELL_IDENT, CELL_ROW, CELL_UP, NOT_RUNNING, SLOTS};
#[cfg(test)]
pub use lco_desktop::pad_page::{LAST_ON, LOOKING, NO_OFF, NO_PADS};
// the same change jobs as the console's page: one shared enum, one worker
pub use lco_desktop::pad_page::Job;

/// The pages. The slot of the profile pages is the table key (0 = Player 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Main,
    Controllers,
    /// The layout profiles of one slot: pick, make, edit, rename, delete.
    Profiles(u32),
    /// What a new profile for that slot starts from.
    Template(u32),
}

/// The note under the key legend of the profile pages.
pub const APPLIES: &str = "Applies when you close this menu";
/// The note of the profile pages when the layouts file cannot be written.
pub const READ_ONLY: &str = "The layouts file is from a newer version: not saved";

/// The status line once a game has other controllers than before: some games look for them only when they start.
pub const TYPE_CHANGED: &str = "If it doesn't work, restart the game.";

/// What a name is asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Named {
    /// A new profile from this template (none = the Default profile).
    New(Option<Template>),
    /// The profile with this id gets another name.
    Rename(SlotRef),
}

/// What a press asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Do {
    Nothing,
    /// Close the overlay (back to the game).
    Leave,
    Show(Page),
    Quit,
    /// Run a job; the focus stays on the row with this id.
    Run(Job, String),
    Refuse(&'static str),
    /// A change of the profiles or of the slot tables; then go to the page, if any.
    Op(ProfileOp, Option<Page>, String),
    /// A first press on Delete: say what goes, and delete on the next press.
    Arm(String, String),
    /// Ask for a name (the keyboard), then do it for the slot of the page.
    Name(Named),
    /// Open the layout editor, in the console, on this profile of the slot.
    EditProfile {
        /// "global" or "game"
        scope: &'static str,
        /// the profile's id; empty = the Default profile
        id: String,
        /// the table key of the slot
        slot: u32,
    },
}

pub struct Menu {
    pub page: Page,
    pub state: Option<State>,
    /// The first read of the state failed: InputPlumber does not answer.
    pub unreachable: bool,
    pub can_stop: bool,
    pub items: Vec<Item>,
    /// The game being played (key, name); None edits the global setting.
    pub game: Option<(String, String)>,
    /// The overlay button combo: these buttons cannot be remapped.
    pub combo: Vec<PadButton>,
    /// The layouts as the menu sees them (its own edits applied).
    pub layouts: Layouts,
    /// The profile a first press on Delete asked about (a second press deletes it).
    armed: Option<String>,
    /// The controllers' batteries (see [`Menu::set_batteries`]).
    batteries: Vec<lco_desktop::pad_battery::PadSeen>,
    /// The running InputPlumber can give a game Xbox controllers only.
    pub changes_types: bool,
    /// Every game sees the PlayStation controllers as Xbox ones already.
    pub is_playstation_off: bool,
    /// The switch of the game's controllers was pressed on this page.
    is_type_changed: bool,
}

impl Menu {
    pub fn new(can_stop: bool) -> Menu {
        let mut m = Menu {
            page: Page::Main,
            state: None,
            unreachable: false,
            can_stop,
            items: Vec::new(),
            game: None,
            combo: vec![PadButton::Guide],
            layouts: Layouts::default(),
            armed: None,
            batteries: Vec::new(),
            changes_types: false,
            is_playstation_off: false,
            is_type_changed: false,
        };
        m.rebuild(None, 0);
        m
    }

    /// Take an answer of the worker: a state replaces the old one, an error leaves it. An error
    /// before any state was read is the bus not answering (a failed job needs a state to start).
    pub fn take(&mut self, a: &Result<State, String>) {
        match a {
            Ok(s) => {
                self.state = Some(s.clone());
                self.unreachable = false;
            }
            Err(_) if self.state.is_none() => self.unreachable = true,
            Err(_) => {}
        }
    }

    /// The batteries as the console last left them; the rows show them after the next [`Menu::rebuild`].
    pub fn set_batteries(&mut self, seen: &[lco_desktop::pad_battery::PadSeen]) {
        self.batteries = seen.to_vec();
    }

    /// What the guide's Controllers and Controller layout rows go by.
    pub fn controllers(&self) -> lco_core::guide::ControllerFact {
        use lco_core::guide::ControllerFact as C;
        match &self.state {
            _ if self.unreachable => C::Unreachable,
            None => C::Unknown,
            Some(s) if s.managing => C::Managing,
            Some(_) => C::NotManaging,
        }
    }

    /// The rows of the page now. The focus goes to the row with id `focus` if there is one, else
    /// stays at `fallback` (kept inside the rows). Returns the focused row.
    pub fn rebuild(&mut self, focus: Option<&str>, fallback: usize) -> usize {
        let all = match self.page {
            Page::Main => {
                let mut v = vec![Item::plain("return", "Return to game", true)];
                if self.state.is_some() {
                    v.push(Item::plain("controllers", "Controllers", true));
                }
                v.push(Item::plain("quit", "Quit game", self.can_stop));
                v
            }
            Page::Controllers => self.pad_rows(),
            Page::Profiles(s) => self.profile_items(s),
            Page::Template(s) => self
                .of_player(profile_rows::template_rows(&self.layouts), s)
                .iter()
                .map(row_item)
                .collect(),
        };
        self.items = all;
        let at = focus
            .and_then(|f| self.items.iter().position(|i| i.id == f))
            .unwrap_or(fallback)
            .min(self.items.len().saturating_sub(1));
        // never a greyed row (an empty "None" slot): the nearest live one, below on a tie
        if self.items.get(at).is_none_or(|i| i.enabled) {
            return at;
        }
        (1..self.items.len())
            .flat_map(|d| [at.checked_add(d), at.checked_sub(d)])
            .flatten()
            .find(|&n| self.items.get(n).is_some_and(|i| i.enabled))
            .unwrap_or(at)
    }

    /// Up (-1) or down (1) from row `current`: the next live row. Returns the focused row and
    /// whether the rows changed (show them again; never, there are no windows now).
    pub fn nav(&mut self, current: usize, step: i32) -> (usize, bool) {
        let n = self.items.len() as i32;
        let mut i = current as i32;
        loop {
            i += step;
            if i < 0 || i >= n {
                break;
            }
            if self.items[i as usize].enabled {
                return (i as usize, false);
            }
        }
        (current, false)
    }

    /// The key of the game being played, if any: the scope of the profile pages.
    fn game_key(&self) -> Option<&str> {
        self.game.as_ref().map(|(k, _)| k.as_str())
    }

    /// The scope of a profile made or changed here: the game while one runs, else the global setting.
    pub fn scope(&self) -> lco_desktop::layout::Scope {
        profile_rows::scope_of(self.game.as_ref().map(|(k, n)| (k.as_str(), n.as_str())))
    }

    /// Rows about the player of `slot`, with that player's controller for a picture.
    fn of_player(
        &self,
        rows: Vec<lco_desktop::pad_page::Row>,
        slot: u32,
    ) -> Vec<lco_desktop::pad_page::Row> {
        lco_desktop::pad_page::of_player(rows, self.pads().rows(), slot)
    }

    /// The rows of the profile page of `slot`; the delete row asks twice.
    fn profile_items(&self, slot: u32) -> Vec<Item> {
        let rows = profile_rows::profile_rows(&self.layouts, self.game_key(), slot);
        self.of_player(rows, slot)
            .iter()
            .map(|r| {
                let mut it = row_item(r);
                if r.id == Action::Delete.id() && self.armed.is_some() {
                    it.label = "Delete: press again".into();
                }
                it
            })
            .collect()
    }

    /// Go to a page; the id of the row to focus there, if it should not be the first. `from_id` is
    /// the row that was focused.
    pub fn go(&mut self, to: Page, from_id: &str) -> Option<String> {
        let from = self.page;
        self.page = to;
        self.armed = None;
        self.is_type_changed = false;
        let _ = from_id;
        match (from, to) {
            (Page::Controllers, Page::Main) => Some("controllers".into()),
            (Page::Profiles(s), Page::Controllers) => self
                .pads()
                .rows()
                .iter()
                .find(|r| r.slot == s as i32 + 1)
                .map(|r| r.id.clone()),
            (Page::Template(_), Page::Profiles(_)) => Some(Action::New.id().into()),
            _ => None,
        }
    }

    /// Apply a change to the menu's own copy of the layouts; what the person is told when it was refused.
    pub fn apply(&mut self, op: &ProfileOp) -> Result<profile_rows::Done, String> {
        op.apply(&mut self.layouts)
    }

    /// Give the menu the game and the layouts file as read.
    pub fn set_layouts(
        &mut self,
        game: Option<(String, String)>,
        combo: Vec<PadButton>,
        l: Layouts,
    ) {
        self.game = game;
        self.combo = combo;
        self.layouts = l;
    }

    /// The page logic shared with the console: built from the state as the menu knows it.
    fn pads(&self) -> PadPage {
        let mut p = PadPage::new();
        match &self.state {
            Some(s) => p.apply(Ok(s.clone())),
            None if self.unreachable => p.apply(Err(String::new())),
            None => {}
        }
        // each slot row says which profile the slot uses (the game's pin, else the global setting)
        let n = p.rows().len().max(SLOTS);
        p.set_profiles(profile_rows::slot_texts(&self.layouts, self.game_key(), n));
        p.set_batteries(&self.batteries);
        p
    }

    /// The controllers page: the player slots (at least four, "None" where no pad sits), then
    /// the pads that are ignored (rows from [`PadPage`]), then the switch of the game's controllers.
    fn pad_rows(&self) -> Vec<Item> {
        let pads = self.pads();
        let rows = pads.rows().iter().map(row_item);
        rows.chain(self.as_xbox_row()).collect()
    }

    /// The switch of a game that only knows Xbox controllers, where it changes something.
    fn as_xbox_row(&self) -> Option<Item> {
        let is_on = self.is_as_xbox()?;
        let state = self.state.as_ref().filter(|s| s.managing)?;
        let is_useful = self.changes_types && state.pads.iter().any(|p| p.on && p.is_sony());
        if self.is_playstation_off || !(is_on || is_useful) {
            return None;
        }
        let mut row = Item::plain(profile_rows::AS_XBOX, profile_rows::AS_XBOX_LABEL, true);
        row.detail = if is_on { "On" } else { "Off" }.into();
        Some(row)
    }

    /// Whether the game being played sees PlayStation controllers as Xbox ones; None without a game (an app is none).
    fn is_as_xbox(&self) -> Option<bool> {
        let game = self.game_key().filter(|key| !apps::is_key(key))?;
        Some(self.layouts.is_playstation_as_xbox(game))
    }

    fn is_as_xbox_row(&self, row: usize) -> bool {
        let id = self.items.get(row).map(|i| i.id.as_str());
        self.page == Page::Controllers && id == Some(profile_rows::AS_XBOX)
    }

    /// Whether the row `row` has the part `cell` at all (greyed or live).
    pub fn has_cell(&self, row: usize, cell: usize) -> bool {
        let Some(it) = self.items.get(row) else {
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
        let Some(it) = self.items.get(row) else {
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

    /// The part the focus shows on `row` when the player last chose `want`: the same column if
    /// the row has it (a greyed ▼ too, so the focus keeps its column), else the row itself.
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

    pub fn heading(&self) -> String {
        match self.page {
            Page::Main => String::new(),
            Page::Controllers => "Controllers".into(),
            Page::Profiles(s) => profile_rows::profiles_heading(s),
            Page::Template(_) => profile_rows::TEMPLATE_HEADING.into(),
        }
    }

    pub fn page_name(&self) -> &'static str {
        match self.page {
            Page::Main => "main",
            Page::Controllers => "controllers",
            Page::Profiles(_) => "profiles",
            Page::Template(_) => "profile-template",
        }
    }

    /// The plain-text legend of the page with the cursor on its first row ([`Menu::hint_at`]).
    pub fn hint(&self) -> String {
        self.hint_at(0)
    }

    /// The plain-text legend of the page for the focused row `current`: on the controllers page it
    /// is the keys of that row (a wireless pad has "X Turn off", a USB pad does not).
    pub fn hint_at(&self, current: usize) -> String {
        match self.page {
            Page::Controllers if !self.is_as_xbox_row(current) => self.pads().hint(current),
            Page::Main => String::new(),
            _ => self
                .legend(current)
                .iter()
                .map(|(k, t)| format!("{} {t}", k.to_uppercase()))
                .collect::<Vec<_>>()
                .join(" \u{b7} "),
        }
    }

    /// The note a style shows beside the legend: changes apply when the menu closes.
    pub fn note(&self) -> &'static str {
        match self.page {
            Page::Main | Page::Controllers => "",
            _ if self.layouts.read_only => READ_ONLY,
            _ => APPLIES,
        }
    }

    /// The keys of the focused row, for a style that draws its own legend:
    /// `("a" | "b" | "x" | "y" | "pages" | "start", what it does)` in the order A, X, Y, pages, B. The
    /// main page has A and B only (the guide draws its own prompts there and never asks).
    pub fn legend(&self, current: usize) -> Vec<(&'static str, String)> {
        let say = |k: &'static str, t: &str| (k, t.to_string());
        match self.page {
            Page::Main => return vec![say("a", "Select"), say("b", "Back")],
            Page::Controllers if self.is_as_xbox_row(current) => {
                let is_on = self.is_as_xbox() == Some(true);
                let a = if is_on { "Turn off" } else { "Turn on" };
                return vec![say("a", a), say("start", "Settings"), say("b", "Back")];
            }
            Page::Controllers => return self.pads().legend(current),
            _ => {}
        }
        let Some(it) = self.items.get(current) else {
            // a page with no rows still says how to leave it
            return vec![say("b", "Back")];
        };
        let a = match self.page {
            Page::Template(_) => "Start from this",
            _ => match Action::from_id(&it.id) {
                Some(Action::New) => "Make one",
                Some(Action::Edit) => "Edit",
                Some(Action::Rename) => "Rename",
                Some(Action::Delete) if self.armed.is_some() => "Delete it",
                Some(Action::Delete) => "Delete",
                Some(Action::ResetDefault) => "Reset",
                None => "Use",
            },
        };
        vec![say("a", a), say("b", "Back")]
    }

    /// The status line of the page (a note from a press replaces it until the page changes).
    pub fn status(&self) -> String {
        match self.page {
            Page::Main => match &self.state {
                Some(s) if !s.managing => NOT_RUNNING.into(),
                _ => String::new(),
            },
            Page::Controllers if self.is_type_changed => TYPE_CHANGED.into(),
            Page::Controllers => self.pads().status(),
            // a read-only file is the `note()`: a status here would hide the key legend
            Page::Profiles(_) | Page::Template(_) => String::new(),
        }
    }

    /// A press on the controllers page: the shared page logic decides, this maps the answer.
    fn pad_press(&self, act: Act, current: usize, cell: usize) -> Do {
        let act = match act {
            Act::Accept => pad_page::Act::Accept,
            Act::Back => pad_page::Act::Back,
            Act::Lb => pad_page::Act::Lb,
            Act::Rb => pad_page::Act::Rb,
            Act::X => pad_page::Act::X,
            Act::Y => pad_page::Act::Y,
            _ => return Do::Nothing,
        };
        match self.pads().press(act, current, cell) {
            pad_page::Do::Nothing => Do::Nothing,
            pad_page::Do::Back => Do::Show(Page::Main),
            pad_page::Do::Profiles(slot) => Do::Show(Page::Profiles(slot)),
            pad_page::Do::Run(job, focus) => Do::Run(job, focus),
            pad_page::Do::Refuse(why) => Do::Refuse(why),
        }
    }

    /// A press on the switch of a game that only knows Xbox controllers.
    fn as_xbox_press(&self, act: Act) -> Do {
        match (act, &self.game) {
            (Act::Back, _) => Do::Show(Page::Main),
            (Act::Accept, Some(_)) if self.layouts.read_only => Do::Refuse(READ_ONLY),
            (Act::Accept, Some((game, name))) => {
                let op = ProfileOp::PlaystationAsXbox {
                    game: game.clone(),
                    name: name.clone(),
                    on: !self.layouts.is_playstation_as_xbox(game),
                };
                Do::Op(op, None, TYPE_CHANGED.into())
            }
            _ => Do::Nothing,
        }
    }

    /// What `act` asks for with the part `cell` of the row `current` focused. Up/down/left/right
    /// are not here (they move the focus).
    pub fn press(&self, act: Act, current: usize, cell: usize) -> Do {
        let Some(it) = self.items.get(current) else {
            // no rows (nothing read yet): B still leaves
            return match (self.page, act) {
                (Page::Controllers, Act::Back) => Do::Show(Page::Main),
                (Page::Profiles(_), Act::Back) => Do::Show(Page::Controllers),
                (Page::Template(s), Act::Back) => Do::Show(Page::Profiles(s)),
                _ => Do::Nothing,
            };
        };
        match self.page {
            Page::Controllers if self.is_as_xbox_row(current) => self.as_xbox_press(act),
            Page::Controllers => self.pad_press(act, current, cell),
            Page::Profiles(s) => self.profile_press(act, &it.id, s),
            Page::Template(s) => match act {
                Act::Back => Do::Show(Page::Profiles(s)),
                Act::Accept => match profile_rows::parse_template(&it.id) {
                    Some(t) => Do::Name(Named::New(Some(t))),
                    None => Do::Nothing,
                },
                _ => Do::Nothing,
            },
            Page::Main => match (act, it.id.as_str()) {
                (Act::Accept, "controllers") => Do::Show(Page::Controllers),
                (Act::Accept, "quit") if it.enabled => Do::Quit,
                (Act::Accept, "return") => Do::Leave,
                (Act::Back, _) => Do::Leave,
                _ => Do::Nothing,
            },
        }
    }

    /// A press on the profile page of `slot` with the row `id` focused.
    fn profile_press(&self, act: Act, id: &str, slot: u32) -> Do {
        if act == Act::Back {
            return Do::Show(Page::Controllers);
        }
        if act != Act::Accept {
            return Do::Nothing;
        }
        let game = self.game_key();
        if self.layouts.read_only {
            return Do::Refuse(READ_ONLY);
        }
        if let Some(pick) = profile_rows::parse_pick(id) {
            let op = match (pick, game) {
                (Pick::Inherit, Some(g)) => ProfileOp::SlotClear {
                    game: g.to_string(),
                    slot,
                },
                (Pick::Inherit, None) => return Do::Nothing,
                (Pick::Slot(to), _) => ProfileOp::SlotSet {
                    scope: self.scope(),
                    slot,
                    to,
                },
            };
            return Do::Op(op, None, String::new());
        }
        let used = profile_rows::in_use(&self.layouts, game, slot);
        match Action::from_id(id) {
            Some(Action::New) => Do::Show(Page::Template(slot)),
            Some(Action::Edit) => {
                let (scope, id) = match used {
                    SlotRef::Default => ("global", String::new()),
                    SlotRef::Global(id) => ("global", id),
                    SlotRef::Game(id) => ("game", id),
                };
                Do::EditProfile { scope, id, slot }
            }
            Some(Action::Rename) => Do::Name(Named::Rename(used)),
            Some(Action::Delete) => {
                let (scope, pid) = match &used {
                    SlotRef::Global(i) => (lco_desktop::layout::Scope::Global, i.clone()),
                    SlotRef::Game(i) => (self.scope(), i.clone()),
                    SlotRef::Default => return Do::Nothing,
                };
                let note = profile_rows::delete_note(&self.layouts, &scope, &pid);
                let name = profile_rows::name_of(&self.layouts, game, &used);
                if self.armed.as_deref() == Some(pid.as_str()) {
                    Do::Op(
                        ProfileOp::Delete { scope, id: pid },
                        None,
                        format!("Deleted {name}. {note}"),
                    )
                } else {
                    Do::Arm(pid, format!("Delete {name}? {note} Press A again."))
                }
            }
            Some(Action::ResetDefault) => Do::Op(
                ProfileOp::DefaultReset,
                None,
                "The Default profile is the stock layout again.".into(),
            ),
            None => Do::Nothing,
        }
    }

    /// A first press on Delete: the next one on the same profile does it.
    pub fn arm(&mut self, id: String) {
        self.armed = Some(id);
    }

    /// Do a change of the profiles on the menu's copy. The ops to write to the file (the same, when it
    /// was done) and the line to tell: `ok` when it worked, else what was refused.
    pub fn run(&mut self, op: ProfileOp, ok: &str) -> (Vec<ProfileOp>, String) {
        self.armed = None;
        let is_type = matches!(op, ProfileOp::PlaystationAsXbox { .. });
        match self.apply(&op) {
            Ok(_) => {
                self.is_type_changed |= is_type;
                (vec![op], ok.to_string())
            }
            Err(e) => (Vec::new(), e),
        }
    }

    /// A name was typed on the profile page (or the template page) of `slot`: make the profile and
    /// give the slot to it, or rename the profile the slot uses. The ops to write, and the line to tell.
    pub fn name_done(&mut self, what: Named, slot: u32, name: &str) -> (Vec<ProfileOp>, String) {
        match what {
            Named::Rename(used) => {
                let (scope, id) = match used {
                    SlotRef::Global(i) => (lco_desktop::layout::Scope::Global, i),
                    SlotRef::Game(i) => (self.scope(), i),
                    SlotRef::Default => {
                        return (Vec::new(), "The Default profile keeps its name.".into());
                    }
                };
                self.run(
                    ProfileOp::Rename {
                        scope,
                        id,
                        name: name.to_string(),
                    },
                    &format!("Renamed to {name}."),
                )
            }
            Named::New(template) => {
                let scope = self.scope();
                let make = ProfileOp::new_now(scope.clone(), name, template);
                let done = match self.apply(&make) {
                    Ok(d) => d,
                    Err(e) => return (Vec::new(), e),
                };
                let mut ops = vec![make];
                let to = match (done.id, &scope) {
                    (Some(id), lco_desktop::layout::Scope::Global) => SlotRef::Global(id),
                    (Some(id), _) => SlotRef::Game(id),
                    (None, _) => return (ops, String::new()),
                };
                let set = ProfileOp::SlotSet { scope, slot, to };
                let (more, _) = self.run(set, "");
                ops.extend(more);
                (ops, format!("Made {name} for Player {}.", slot + 1))
            }
        }
    }
}

/// What a pad looks like, from the vendor in its key ("054c:..." is Sony).
pub fn family(key: &str) -> &'static str {
    pad_page::light_family(key)
}

/// A row of the shared controllers page as the style's item.
fn row_item(r: &pad_page::Row) -> Item {
    let mut it = Item::plain(&r.id, &r.label, r.enabled);
    it.detail = r.detail.clone();
    it.off = r.off;
    it.pad = r.pad;
    it.wireless = r.wireless;
    it.slot = r.slot;
    it.up = r.up;
    it.down = r.down;
    it.ident = r.ident;
    it.family = r.family.clone();
    it.profile = r.profile.clone();
    it.checked = r.checked;
    it.battery = r.battery;
    it.model = r.model.clone();
    it.link = r.link.clone();
    it
}

#[cfg(test)]
#[path = "menu_tests.rs"]
mod tests;
