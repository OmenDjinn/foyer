//! What the window shows and what it says back. Plain data: [`crate::wizard::Wizard`] makes it, the window (`ui`) draws
//! it and sends [`Action`]s. The window decides nothing. SPDX-License-Identifier: GPL-3.0-only

/// The pages, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PageId {
    YourPc,
    Extras,
    Finish,
}

pub const PAGES: [PageId; 3] = [PageId::YourPc, PageId::Extras, PageId::Finish];

impl PageId {
    /// The name in the list at the left.
    pub fn name(self) -> &'static str {
        match self {
            PageId::YourPc => "Your PC",
            PageId::Extras => "Extras",
            PageId::Finish => "Finish",
        }
    }
    /// 1 to 3.
    pub fn number(self) -> usize {
        PAGES.iter().position(|p| *p == self).unwrap_or(0) + 1
    }
    /// Its name in the wizard's own notes, which outlive a change of the pages.
    pub fn key(self) -> &'static str {
        match self {
            PageId::YourPc => "your-pc",
            PageId::Extras => "extras",
            PageId::Finish => "finish",
        }
    }
    /// The page a note names. Until Foyer 0.3.0 there were ten pages, until 0.2.4 thirteen, noted by their number: what was on them
    /// is done on the first page now, but for the extensions and how Foyer behaves.
    pub fn noted(note: &str) -> Option<PageId> {
        match note {
            "extensions" | "extras" | "4" | "8" | "9" | "10" | "11" => Some(PageId::Extras),
            "behave" | "finish" | "12" | "13" => Some(PageId::Finish),
            "your-pc" | "lutris" | "steam" | "overlay" | "controllers" | "recording" => {
                Some(PageId::YourPc)
            }
            n => (1..=7)
                .contains(&n.parse::<usize>().ok()?)
                .then_some(PageId::YourPc),
        }
    }
}

/// How a requirement stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
    /// A real test passed.
    Ready,
    /// Needed and not there.
    Missing,
    /// Its command runs in the terminal now.
    Running,
    /// Something above it comes first (the row's word says what).
    Waiting,
    /// The user does it: a sign-in, a setting of the system.
    Hand,
    /// Not there, and Foyer works without it.
    Optional,
    /// Cannot be had here (not in this build, not on this system); the row says why.
    Unavailable,
}

/// One entry of the list of pages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpineEntry {
    pub page: PageId,
    /// Everything it needs is there, or it was passed with Continue.
    pub done: bool,
    pub current: bool,
}

/// Everything of one page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageView {
    /// The box above the page of a wizard that came back.
    pub welcome: Option<Welcome>,
    pub id: PageId,
    /// "Page 2 of 3, optional"
    pub kicker: String,
    pub title: String,
    pub lead: String,
    /// What to know before, each with a head.
    pub notes: Vec<(String, String)>,
    pub blocks: Vec<Block>,
    pub footer: Footer,
}

/// "Welcome back", with a way out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Welcome {
    pub hello: String,
    /// How many needed things are still to do; `None` when nothing needed is missing.
    pub more: Option<String>,
    /// Opens Foyer, and the wizard does not come back.
    pub out: ButtonView,
}

/// A heading with a rule under it, then items.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Block {
    pub heading: Option<String>,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Row(RowView),
    Switch(SwitchView),
    Pick(PickView),
    /// A box with a heading and names with a check mark.
    Card(String, Vec<String>),
}

/// One requirement. `id` is what [`Action::Run`] names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowView {
    pub id: String,
    pub state: State,
    /// "Ready", "14 waiting", "Waiting for Millennium"
    pub word: String,
    pub name: String,
    pub why: String,
    /// The exact command, where commands are shown. With it come Copy, and Run unless it runs.
    pub command: Option<String>,
    /// The command has no Run button.
    pub copy_only: bool,
    /// The command has no Copy button.
    pub no_copy: bool,
    /// Buttons at the right, e.g. "Open page".
    pub buttons: Vec<ButtonView>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonView {
    pub label: String,
    pub action: Action,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchView {
    pub id: String,
    pub name: String,
    pub why: String,
    pub on: bool,
}

/// One of several.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickView {
    pub id: String,
    pub name: String,
    pub why: String,
    /// (id, label)
    pub options: Vec<(String, String)>,
    pub picked: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Footer {
    pub back: bool,
    /// "Show the commands", "Hide the commands": the terminal, and the command of each row.
    pub commands: Option<ButtonView>,
    pub note: String,
    /// "Continue anyway", where the button beside it did not work.
    pub other: Option<ButtonView>,
    pub primary: ButtonView,
    pub primary_enabled: bool,
}

/// The column at the right: the terminal's head and foot. (What the terminal shows is the terminal's own.)
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TerminalView {
    /// It is folded away while there is nothing to see in it.
    pub shown: bool,
    /// "Idle", "Running", "Waiting for you"
    pub status: String,
    /// A dot before the status.
    pub live: bool,
    pub head: String,
    pub text: String,
    /// The user has to do something in the terminal: the foot stands out.
    pub ask: bool,
}

/// What the user did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Go(PageId),
    Back,
    Next,
    /// Runs the command of a row.
    Run(String),
    /// Runs everything that is missing on this page, one after another.
    RunAll,
    Copy(String),
    /// Looks at the PC again.
    Check,
    OpenUrl(String),
    OpenSteam,
    Switch(String, bool),
    Pick(String, usize),
    /// Shows the commands and the terminal, or hides them.
    Commands(bool),
    OpenFoyer,
    /// Drops the choices that could not be saved.
    LeaveOut,
    /// Asks the desktop to restart the PC (its own question comes first).
    Restart,
}

/// What the window has to do for the wizard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Look at the PC on a thread of its own ([`crate::facts::Facts::gather`]), then `Wizard::facts`.
    Look,
    /// Type this line into the terminal, with Enter. The shell is idle.
    Feed(String),
    /// Say this in the terminal without running anything (dim).
    Say(String),
    FocusTerminal,
    /// Keep sudo from asking again while several commands run one after another, or stop that.
    Hold(bool),
    Copy(String),
    OpenUrl(String),
    /// Start a program that goes on without the wizard, with the user's own environment.
    Start(Vec<String>),
    /// A short notice in the window.
    Toast(String),
    /// Close the window.
    Quit,
}
