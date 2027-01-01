//! What the window shows and what it says back. Plain data: [`crate::wizard::Wizard`] makes it, the window (`ui`) draws
//! it and sends [`Action`]s. The window decides nothing. SPDX-License-Identifier: GPL-3.0-only

/// The pages, in the order they must be done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PageId {
    YourPc,
    Lutris,
    Steam,
    Overlay,
    Controllers,
    Recording,
    Extensions,
    Extras,
    Behave,
    Finish,
}

pub const PAGES: [PageId; 10] = [
    PageId::YourPc,
    PageId::Lutris,
    PageId::Steam,
    PageId::Overlay,
    PageId::Controllers,
    PageId::Recording,
    PageId::Extensions,
    PageId::Extras,
    PageId::Behave,
    PageId::Finish,
];

impl PageId {
    /// The name in the list at the left.
    pub fn name(self) -> &'static str {
        match self {
            PageId::YourPc => "Your PC",
            PageId::Lutris => "Lutris",
            PageId::Steam => "Steam",
            PageId::Overlay => "In-game overlay",
            PageId::Controllers => "Controllers",
            PageId::Recording => "Recording",
            PageId::Extensions => "Extensions",
            PageId::Extras => "Extras",
            PageId::Behave => "How Foyer behaves",
            PageId::Finish => "Finish",
        }
    }
    /// 1 to 10.
    pub fn number(self) -> usize {
        PAGES.iter().position(|p| *p == self).unwrap_or(0) + 1
    }
    /// Its name in the wizard's own notes, which outlive a change of the pages.
    pub fn key(self) -> &'static str {
        match self {
            PageId::YourPc => "your-pc",
            PageId::Lutris => "lutris",
            PageId::Steam => "steam",
            PageId::Overlay => "overlay",
            PageId::Controllers => "controllers",
            PageId::Recording => "recording",
            PageId::Extensions => "extensions",
            PageId::Extras => "extras",
            PageId::Behave => "behave",
            PageId::Finish => "finish",
        }
    }
    /// The page a note names: by its key, or by its number among the thirteen pages there were until Foyer 0.2.4.
    pub fn noted(note: &str) -> Option<PageId> {
        const THEN: [PageId; 13] = [
            PageId::YourPc,
            PageId::Lutris,
            PageId::Steam,
            // the Steam add-on
            PageId::Extensions,
            PageId::Overlay,
            PageId::Controllers,
            PageId::Recording,
            // PresentMon, SCSKiller and the save backups
            PageId::Extensions,
            PageId::Extensions,
            PageId::Extensions,
            PageId::Extras,
            PageId::Behave,
            PageId::Finish,
        ];
        match note.parse::<usize>() {
            Ok(n) => THEN.get(n.checked_sub(1)?).copied(),
            Err(_) => PAGES.into_iter().find(|p| p.key() == note),
        }
    }
}

/// How a requirement stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
    /// A real test passed.
    Ready,
    /// Needed and not there: Run is offered.
    Missing,
    /// Its command runs in the terminal now.
    Running,
    /// Something above it comes first (the row's word says what).
    Waiting,
    /// The user does it: an account, a sign-in, a switch in another program.
    Hand,
    Skipped,
    /// Not there and not needed: Run is offered.
    Optional,
    /// Cannot be had here (not in this build, not on this system); the row says why.
    Unavailable,
}

/// One entry of the list of pages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpineEntry {
    pub page: PageId,
    pub mark: Mark,
    pub current: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// Its number.
    Number,
    /// Everything it needs is there, or it was passed with Continue.
    Done,
    Skipped,
}

/// Everything of one page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageView {
    /// The box above the page of a wizard that came back.
    pub welcome: Option<Welcome>,
    pub id: PageId,
    /// "Page 2 of 10, required"
    pub kicker: String,
    pub title: String,
    pub lead: String,
    /// "Why ours" and what follows it
    pub notes: Vec<(String, String)>,
    /// The page was skipped: what that means. The window shows it with "Undo skip" ([`Action::Unskip`]).
    pub skipped: Option<String>,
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

/// A heading with a rule under it (none for the first items of some pages), then items.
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
    /// The two big cards of the overlay page.
    Cards(PickView),
    /// The drawing of a game with the menu at its side (overlay page).
    OverlayPicture,
    /// "Test my controllers", "Test the Home button".
    PadTest(PadTestView),
    Fold(FoldView),
    /// Plain text.
    Text(String),
    /// Names with a check mark, in three columns (last page).
    Names(Vec<String>),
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
    /// The exact command, shown while it is of use. With it come Copy, and Run and Check again unless it runs.
    pub command: Option<String>,
    /// Drawn on one line: name, then `why` behind it. Never together with a command.
    pub one_line: bool,
    /// The command has no Run button.
    pub copy_only: bool,
    /// The command has no Copy button.
    pub no_copy: bool,
    /// Buttons at the right, e.g. "Open page".
    pub buttons: Vec<ButtonView>,
    /// Fields under the row (keys). What is typed is never shown again, logged or put on a command line.
    pub fields: Vec<FieldView>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonView {
    pub label: String,
    pub action: Action,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldView {
    /// What [`Action::Typed`] names.
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchView {
    pub id: String,
    pub name: String,
    pub why: String,
    pub on: bool,
    /// False: greyed (something it needs is missing; `why` says it).
    pub enabled: bool,
}

/// One of several.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickView {
    pub id: String,
    pub name: String,
    pub why: String,
    /// (id, label, text under it: cards only)
    pub options: Vec<(String, String, String)>,
    pub picked: usize,
    /// A drop-down list instead of buttons side by side (the screens).
    pub list: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PadTestView {
    /// Only the Home button counts.
    pub home: bool,
    pub running: bool,
    /// Beside the button: what to do, or what was heard.
    pub text: String,
}

/// An entry that opens (Extras). One is open at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoldView {
    pub id: String,
    pub state: State,
    pub word: String,
    pub name: String,
    pub why: String,
    pub open: bool,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Footer {
    pub back: bool,
    /// "Skip this" is offered.
    pub skip: bool,
    pub note: String,
    pub primary: ButtonView,
    pub primary_enabled: bool,
}

/// The column at the right: the terminal's head and foot. (What the terminal shows is the terminal's own.)
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TerminalView {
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
    Skip,
    Unskip,
    /// Runs the command of a row.
    Run(String),
    /// Runs everything that is missing on this page, one after another.
    RunAll,
    /// Ctrl+C in the terminal: only offered between steps and for commands that may be stopped.
    Stop,
    Copy(String),
    /// Looks at the PC again.
    Check,
    OpenUrl(String),
    /// A button that starts a program (`steam`, `lutris`), by the row's id.
    Start(String),
    Switch(String, bool),
    Pick(String, usize),
    /// A field was confirmed. The text goes nowhere but into its file.
    Typed(String, Secret),
    Fold(String),
    PadTest {
        home: bool,
        on: bool,
    },
    FocusTerminal,
    OpenFoyer,
    /// Drops the choices that could not be saved.
    LeaveOut,
    /// Asks the desktop to restart the PC (its own question comes first).
    Restart,
}

/// Something typed that must not show up in a log.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(pub String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(..)")
    }
}

/// What the window has to do for the wizard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Look at the PC on a thread of its own ([`crate::facts::Facts::gather`]), then `Wizard::facts`.
    Look,
    /// Type this line into the terminal, with Enter. The shell is idle.
    Feed(String),
    /// Send Ctrl+C to the terminal.
    Interrupt,
    /// Say this in the terminal without running anything (dim).
    Say(String),
    FocusTerminal,
    Copy(String),
    OpenUrl(String),
    /// Start a program that goes on without the wizard, with the user's own environment.
    Start(Vec<String>),
    /// A short notice in the window.
    Toast(String),
    /// Begin or end listening to the controllers ([`crate::pads`]); presses go to `Wizard::pad`.
    Listen(bool),
    /// Close the window.
    Quit,
}
