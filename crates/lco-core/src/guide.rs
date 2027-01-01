//! The guide's rows that depend on where the guide is open, shared by both hosts.
//!
//! The guide (one Slint component) is shown by the console and by the in-game overlay
//! process. What differs between the two is decided here, once, as plain data:
//!
//! * [`GuideContext::Console`]: the console, no game runs. No session rows.
//! * [`GuideContext::ConsoleWithGame`]: the console, a game runs. The tab of the user starts with
//!   [`RESUME`] ("Return to game") and [`QUIT_GAME`] ("Quit game").
//! * [`GuideContext::InGame`]: the overlay over the game. It opens on "Return to game", has the same
//!   two session rows, and has its own Controllers row on the tab of the player (the console has the same row there,
//!   opening its own page; Theme API 1.27 dropped the Controllers tab and the three rows it held). Every
//!   other row raises the console on that page through a [`GuideRequest`]; it never starts a game.
//!
//! The overlay is another process, so the console writes a [`GuideSnapshot`] (what the guide shows)
//! to a file and the overlay writes a [`GuideRequest`] back (what the user chose). Both files are
//! versioned JSON, written atomically.
//!
//! # One confirm rule
//!
//! "Quit game" asks once before it stops anything, in both hosts: see [`quit_confirm`] (and
//! [`app_close_confirm`] when what runs is an app, see [`subject_kind`]). Cancel is the default answer. Nothing else in the guide asks (Return to game, pages and Power forwarded
//! to the console do not).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Id of "Return to game".
pub const RESUME: &str = "nav.resume";
/// Id of "Quit game".
pub const QUIT_GAME: &str = "nav.quit-game";
/// Id of the Controllers row (Theme API 1.27): one row on the tab of the player, after the profile, in the console and in game.
/// It opens the Controller order page, whose Start key opens Controller settings.
pub const CONTROLLERS: &str = "nav.controllers";
/// Id of the row "Friends" (Theme API 1.60): the user's friends on Steam, in the guide.
pub const FRIENDS: &str = "nav.friends";
/// Id of the row "Messages" (1.60): the same, on the conversations.
pub const MESSAGES: &str = "nav.messages";
/// Id of the Controller order row (the first row of the Controllers tab before 1.27; no longer offered, the id still works).
pub const CONTROLLER_ORDER: &str = "nav.controller-order";
/// Id of the Controller settings row (the second row of the Controllers tab before 1.27, no longer offered, the id still
/// works: a console settings page, in game the overlay asks the console to open it).
pub const CONTROLLER_SETTINGS: &str = "nav.controller-settings";
/// Id of the Controller layout row (the third row of the Controllers tab before 1.27; no longer offered, the id still works).
pub const LAYOUT: &str = "nav.layout";

/// Version of [`GuideSnapshot`] and [`GuideRequestFile`]; a reader refuses any other.
pub const FORMAT_VERSION: u32 = 1;

/// Where the guide is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GuideContext {
    /// The console, no game runs.
    Console,
    /// The console, a game runs.
    ConsoleWithGame,
    /// The overlay over the running game.
    InGame,
}

impl GuideContext {
    /// The context from what is known: whether a game runs and whether this is the overlay process.
    pub fn of(game_running: bool, overlay: bool) -> GuideContext {
        match (overlay, game_running) {
            (true, _) => GuideContext::InGame,
            (false, true) => GuideContext::ConsoleWithGame,
            (false, false) => GuideContext::Console,
        }
    }
}

/// The game that runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunningFacts {
    /// The tracker's uuid (`LUTRIS_GAME_UUID`): what the overlay's own scan shares with the console. Empty in an old file.
    #[serde(default)]
    pub uuid: String,
    /// Library id as the console keys games (decimal), or the Lutris uuid when it matches none.
    pub id: String,
    /// Display name.
    pub name: String,
    /// False when we may not stop it: [`crate::tracker::RunningGame::can_stop`] (true for every game, Steam ones included).
    pub can_stop: bool,
}

impl RunningFacts {
    /// The facts of a tracked game; `id` is its library id, else its uuid.
    pub fn of(g: &crate::tracker::RunningGame) -> RunningFacts {
        RunningFacts {
            uuid: g.uuid.clone(),
            id: g.game_id.map_or_else(|| g.uuid.clone(), |i| i.to_string()),
            name: g.name.clone(),
            can_stop: g.can_stop,
        }
    }

    /// [`subject_kind`] of this running thing: [`SUBJECT_APP`] when its uuid or id is an `app:<id>` key.
    pub fn kind(&self) -> &'static str {
        if subject_kind(&self.uuid) == SUBJECT_APP {
            SUBJECT_APP
        } else {
            subject_kind(&self.id)
        }
    }
}

/// How InputPlumber looks from the in-game guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ControllerFact {
    /// Not read yet: the rows stay enabled and the page fills in when the answer comes.
    #[default]
    Unknown,
    /// The bus does not answer (InputPlumber is stopped).
    Unreachable,
    /// It runs but does not manage the pads.
    NotManaging,
    /// It runs and manages the pads.
    Managing,
}

/// InputPlumber is unreachable: the words of the controllers page.
pub const IP_OFF: &str = "InputPlumber is off";
/// Why Controllers and Controller layout are greyed when InputPlumber is unreachable. Short: the
/// hint column of the guide's rows holds about 15 characters.
pub const IP_OFF_HINT: &str = "IP is off";
/// Why Controller layout is greyed when InputPlumber runs but does not manage the pads.
pub const IP_NOT_MANAGING: &str = "IP not managing";

/// What the host knows when it asks for the rows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuideFacts {
    /// The newest running game, if any. Return to game and Quit game act on this one.
    pub running: Option<RunningFacts>,
    /// How many games run (0 is read as 1 when `running` is set). With more than one, the two
    /// session rows carry the name of the newest game as their hint, so it is clear which one they
    /// act on.
    pub running_count: usize,
    /// In-game: the console process answers (a request would be read). Without it the rows that
    /// need the console come out disabled.
    pub console_reachable: bool,
    /// In-game: the game's controller layout can be managed (Controller layout is enabled).
    pub layout_managed: bool,
    /// In-game: what the controllers' service answered; Controllers and Controller layout follow it.
    pub controllers: ControllerFact,
    /// The theme's guide has cards (1.49): an app that runs is called one in the session rows. The other guides call it a game.
    pub cards: bool,
    /// The user's friends on Steam, where the guide has them (1.60).
    pub friends: Option<FriendsBrief>,
}

/// What the guide's rows say of the user's friends.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FriendsBrief {
    /// So many are there; `None` while that is not known.
    pub online: Option<usize>,
    /// So many messages were not read, or people ask to be friends.
    pub waiting: usize,
    /// The theme's guide has no row for the messages (1.63, `[friends] messages = false`): that of the friends says what waits.
    pub alone: bool,
}

impl FriendsBrief {
    /// What [`FriendsBrief::rows`] says, read from the hints of the rows (the overlay has only those). `messages`: `None` without that row.
    pub fn read(friends: &str, messages: Option<&str>) -> FriendsBrief {
        let of = |hint: &str| hint.split(' ').next().and_then(|n| n.parse().ok());
        let alone = messages.is_none();
        // (alone it says one of the two: what waits comes first)
        let waits = alone && friends.ends_with(&format!(" {}", crate::ui_words::tr("new")));
        FriendsBrief {
            online: of(friends).filter(|_| !waits),
            waiting: messages
                .or(waits.then_some(friends))
                .and_then(of)
                .unwrap_or(0),
            alone,
        }
    }

    /// The rows of the player's tab, after Home: id, label, icon and hint.
    pub fn rows(&self) -> Vec<(&'static str, String, &'static str, String)> {
        use crate::ui_words::tr;
        let of = |n: usize, word: &str| match n {
            0 => String::new(),
            n => format!("{n} {}", tr(word)),
        };
        let there = of(self.online.unwrap_or(0), "online");
        let waits = of(self.waiting, "new");
        if self.alone {
            let says = if self.waiting > 0 { waits } else { there };
            return vec![(FRIENDS, tr("Friends"), "friends", says)];
        }
        vec![
            (FRIENDS, tr("Friends"), "friends", there),
            (MESSAGES, tr("Messages"), "message", waits),
        ]
    }
}

/// A row of the user tab that belongs to the running game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRow {
    /// [`RESUME`] or [`QUIT_GAME`].
    pub id: String,
    /// What the row says.
    pub label: String,
    /// False: shown greyed.
    pub enabled: bool,
    /// Why it is greyed; `None` when enabled.
    pub reason: Option<String>,
    /// The row's hint text (the secondary text at its right): the reason when greyed, else the name
    /// of the game when several run, else `None`.
    pub hint: Option<String>,
    /// The row has no icon of its own when greyed (a greyed row with a stop sign would look live).
    pub icon: String,
}

/// The tab of the guide a row sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GuideTab {
    /// The Player tab (labelled with Profile.name): the session rows, Home, Quick launch, the profile, Controllers.
    User,
    /// The Controllers tab: gone from the guide since Theme API 1.27 (the variant stays for an old snapshot file).
    Controllers,
    /// The System tab: Settings first, then the power rows.
    System,
}

/// A row that exists only in some contexts, with its place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtraRow {
    /// Row id.
    pub id: String,
    /// What the row says.
    pub label: String,
    /// The tab it sits on.
    pub tab: GuideTab,
    /// Enabled flag.
    pub enabled: bool,
    /// Why it is greyed.
    pub reason: Option<String>,
}

/// The rows of one context.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuideRows {
    /// The context they were made for.
    pub context: GuideContext,
    /// Session rows, first on the user tab, in order. Empty when no game runs.
    pub session: Vec<SessionRow>,
    /// Rows put first on their tab, in order (in-game: the one Controllers row on the player tab, since 1.27; Controller order, settings and layout are no longer offered).
    pub extra: Vec<ExtraRow>,
    /// The row the guide opens on; `None` = the host's own default.
    pub open_on: Option<String>,
    /// The rows that are not session rows work (other pages, games, Power). In-game they raise or
    /// ask the console, so they are greyed when it cannot be reached; always true in the console.
    pub pages_enabled: bool,
}

/// Rows of the guide in `ctx`. Session rows need a running game in `facts`; the in-game rows
/// exist only in [`GuideContext::InGame`].
pub fn guide_rows(ctx: GuideContext, facts: &GuideFacts) -> GuideRows {
    let in_game = ctx == GuideContext::InGame;
    let mut session = Vec::new();
    if let (true, Some(g)) = (ctx != GuideContext::Console, facts.running.as_ref()) {
        let app = facts.cards && g.kind() == SUBJECT_APP;
        let several = facts.running_count > 1;
        let named = || several.then(|| g.name.clone()).filter(|n| !n.is_empty());
        session.push(SessionRow {
            id: RESUME.into(),
            label: if app {
                "Return to app"
            } else {
                "Return to game"
            }
            .into(),
            enabled: true,
            reason: None,
            hint: named(),
            icon: "play-last".into(),
        });
        session.push(SessionRow {
            id: QUIT_GAME.into(),
            label: if app { "Close app" } else { "Quit game" }.into(),
            enabled: true,
            hint: named(),
            icon: "stop".into(),
            reason: None,
        });
    }
    let mut extra = Vec::new();
    if in_game {
        // The Controllers row stays offered when InputPlumber runs unmanaging (the order page turns it on); it is off only
        // while InputPlumber cannot be reached at all
        let off = facts.controllers == ControllerFact::Unreachable;
        extra.push(ExtraRow {
            id: CONTROLLERS.into(),
            label: "Controllers".into(),
            tab: GuideTab::User,
            enabled: !off,
            reason: off.then(|| IP_OFF_HINT.to_string()),
        });
    }
    GuideRows {
        context: ctx,
        open_on: (in_game && !session.is_empty()).then(|| RESUME.to_string()),
        pages_enabled: !in_game || facts.console_reachable,
        session,
        extra,
    }
}

/// The one confirm dialog of "Quit game", for both hosts: (title, body, buttons). The title is
/// fixed and short: the game is shown by its name and picture inside the panel, so a long name can
/// never push the title out of its place. The first button stops the game and is the dangerous
/// one; the last is Cancel, the default and the answer of B.
pub fn quit_confirm() -> (&'static str, &'static str, [&'static str; 2]) {
    (
        "Stop the game?",
        "What you have not saved in the game is lost.",
        ["Stop", "Cancel"],
    )
}

/// `DialogSpec.subject-kind` (theme API 1.15) of a stop question about a game.
pub const SUBJECT_GAME: &str = "game";
/// `DialogSpec.subject-kind` of a stop question about an app of the Apps channel (YouTube).
pub const SUBJECT_APP: &str = "app";

/// What the thing a stop question is about is, by its key or uuid: [`SUBJECT_APP`] for an `app:<id>` one, else
/// [`SUBJECT_GAME`].
pub fn subject_kind(key: &str) -> &'static str {
    if crate::apps::is_key(key) {
        SUBJECT_APP
    } else {
        SUBJECT_GAME
    }
}

/// The twin of [`quit_confirm`] for an app (Quit over YouTube): (title, body, buttons). An app keeps no
/// progress to lose, so the text says what does end; the first button closes it and is the dangerous one,
/// Cancel is last.
pub fn app_close_confirm() -> (&'static str, &'static str, [&'static str; 2]) {
    (
        "Close the app?",
        "Anything playing in it stops.",
        ["Close", "Cancel"],
    )
}

/// [`quit_confirm`], or [`app_close_confirm`] when `kind` is [`SUBJECT_APP`].
pub fn stop_confirm(kind: &str) -> (&'static str, &'static str, [&'static str; 2]) {
    if kind == SUBJECT_APP {
        app_close_confirm()
    } else {
        quit_confirm()
    }
}

/// The title of the stop question that names what it stops ("Stop Halo?", "Close YouTube?"), for a dialog
/// that draws no name of its own; with no name, the fixed title of [`stop_confirm`].
pub fn stop_title(kind: &str, name: &str) -> String {
    if name.is_empty() {
        stop_confirm(kind).0.to_string()
    } else if kind == SUBJECT_APP {
        format!("Close {name}?")
    } else {
        format!("Stop {name}?")
    }
}

/// The letter that stands for a game with no picture: the first letter or digit of its name, in
/// capitals (the first character of anything else, a sign or a CJK character, as it is), "?" for no
/// name.
pub fn initial(name: &str) -> String {
    let c = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .or_else(|| name.chars().find(|c| !c.is_whitespace()));
    c.map_or_else(|| "?".to_string(), |c| c.to_uppercase().collect())
}

/// The question before a Restart or Shut down from the guide: title, what happens, the buttons
/// (Cancel last, the default). `None` for the actions that do not ask.
pub fn power_confirm(
    action: PowerAction,
) -> Option<(&'static str, &'static str, [&'static str; 2])> {
    let body = "Games that are open are closed, and what is not saved in them is lost.";
    match action {
        PowerAction::Restart => Some(("Restart the computer?", body, ["Restart", "Cancel"])),
        PowerAction::Shutdown => Some(("Shut down the computer?", body, ["Shut down", "Cancel"])),
        _ => None,
    }
}

// ---- where the files live

/// The folder both processes use: `$XDG_RUNTIME_DIR/lutris-console/guide`, else
/// `<temp dir>/lutris-console-<uid>/guide`. Created (mode 0700) on the way, so the caller may write
/// into it at once. The path is returned even when it could not be created (the write then fails
/// with the real error).
pub fn runtime_dir() -> PathBuf {
    let xdg = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    let d = runtime_dir_in(xdg.as_deref(), &std::env::temp_dir());
    if let Err(e) = make_private(&d) {
        tracing::warn!("{}: {e}", d.display());
    }
    d
}

/// The path of [`runtime_dir`] for these inputs; nothing is created. An empty or relative
/// `xdg` counts as unset, as the XDG rules say.
fn runtime_dir_in(xdg: Option<&Path>, tmp: &Path) -> PathBuf {
    match xdg.filter(|p| p.is_absolute()) {
        Some(x) => x.join("lutris-console").join("guide"),
        None => tmp
            .join(format!("lutris-console-{}", current_uid()))
            .join("guide"),
    }
}

fn current_uid() -> u32 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self")
        .map(|m| m.uid())
        .unwrap_or(0)
}

/// Create `dir` and its missing parents with mode 0700, and make the last two folders 0700 even if
/// they existed with wider rights (the fallback lies in a shared temp dir).
fn make_private(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    for d in [Some(dir), dir.parent()].into_iter().flatten() {
        let m = std::fs::metadata(d)?;
        if m.permissions().mode() & 0o777 != 0o700 {
            std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700))?;
        }
    }
    Ok(())
}

/// The snapshot file the console writes.
pub fn snapshot_path() -> PathBuf {
    runtime_dir().join("snapshot.json")
}

/// The request file the overlay writes.
pub fn request_path() -> PathBuf {
    runtime_dir().join("request.json")
}

/// The notice file the console writes before it sends SIGUSR2 to the waiting overlay.
pub fn notice_path() -> PathBuf {
    runtime_dir().join("notice.json")
}

/// The web browser's tab strip file ([`Strip`]) the console writes before it sends SIGUSR2 to the
/// waiting overlay. It stays: an overlay that starts again reads it.
pub fn strip_path() -> PathBuf {
    runtime_dir().join("strip.json")
}

/// Small PNG covers (`<uuid>.png`, about 256 px wide) the console writes for the overlay.
pub fn thumbs_dir() -> PathBuf {
    let d = runtime_dir().join("thumbs");
    if let Err(e) = make_private(&d) {
        tracing::warn!("{}: {e}", d.display());
    }
    d
}

/// The row a cursor should sit on after the rows changed (a game started or stopped while the
/// guide is open): the same row id when it is still there, else the old index, kept in range.
/// `old_at` is the cursor's index in `old`. Pure, for both hosts.
///
/// This is the reference for the rule. The guide itself (`keep()` in
/// `nxe/nxe/guide/guide-view.slint`, shared by the console and the overlay) mirrors it in Slint,
/// because the rows live in the theme; change the two together.
pub fn cursor_after(old: &[String], new: &[String], old_at: usize) -> usize {
    if new.is_empty() {
        return 0;
    }
    old.get(old_at)
        .and_then(|id| new.iter().position(|n| n == id))
        .unwrap_or_else(|| old_at.min(new.len() - 1))
}

// ---- what the console writes and the overlay reads

/// A row of a tab's main rows in a snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapRow {
    /// Row id (`nav.home`, ...).
    pub id: String,
    /// Label.
    pub label: String,
    /// Enabled flag.
    pub enabled: bool,
    /// A word at its end (1.60): how many friends are there, how many messages wait.
    #[serde(default)]
    pub hint: String,
}

/// A game of the Favourites or Games tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapGame {
    /// Library id, decimal (the console's key for the game).
    pub id: String,
    /// Lutris uuid, what [`GuideRequest::OpenGame`] carries.
    pub uuid: String,
    /// Name.
    pub name: String,
    /// Its small square picture on disk, if there is one.
    pub thumbnail: Option<PathBuf>,
    /// Its upright cover, for a theme that draws that one, too (`guide_pictures::Sizes::upright`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<PathBuf>,
}

/// The user's motion setting, as the console has it: the overlay's guide moves the same way.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GuideMotion {
    /// How fast things move (1.0 as designed, 0 = no motion).
    pub scale: f32,
    /// Motion is off.
    pub reduced: bool,
}

impl Default for GuideMotion {
    fn default() -> Self {
        Self {
            scale: 1.0,
            reduced: false,
        }
    }
}

impl GuideMotion {
    /// The scale the guide's timelines run at: none when motion is off.
    pub fn effective(self) -> f32 {
        if self.reduced || self.scale <= 0.0 {
            0.0
        } else {
            self.scale
        }
    }
}

/// What the guide shows, written by the console for the overlay.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuideSnapshot {
    /// [`FORMAT_VERSION`].
    pub version: u32,
    /// The user's name (the label of the user tab).
    pub profile_name: String,
    /// Rows of the user tab (without the session rows: [`guide_rows`] makes those).
    pub user_rows: Vec<SnapRow>,
    /// The rows of the System tab that come from the console (Settings; the power rows are the guide's own). The field keeps the name of
    /// the version-1 file.
    pub settings_rows: Vec<SnapRow>,
    /// Favourites tab.
    pub favourites: Vec<SnapGame>,
    /// Games tab (last played).
    pub recent: Vec<SnapGame>,
    /// The running game.
    pub running: Option<RunningFacts>,
    /// The picture of the running game (a PNG the console made), for the confirm before stopping
    /// it: the game may be in neither list above. An older snapshot has none; the version stays
    /// the same because a file without the field reads as none and an older overlay skips it.
    #[serde(default)]
    pub running_thumbnail: Option<PathBuf>,
    /// The context the console wrote it for (the overlay uses [`GuideContext::InGame`] itself).
    pub context: GuideContext,
    /// The picture beside the user's name (the head of the avatar), a PNG the console wrote; none without one.
    #[serde(default)]
    pub portrait: Option<PathBuf>,
    /// The user's motion setting (an older snapshot has none: as designed).
    #[serde(default)]
    pub motion: GuideMotion,
    /// The page the overlay opens on: [`PAGE_BROWSER`] (the web browser's bar, Y in the web browser app),
    /// [`PAGE_BROWSER_KEYS`] (the bar on the keyboard of a clicked page field), else `""` (the guide). An older snapshot has none: the guide.
    #[serde(default)]
    pub page: String,
    /// Share (Theme API 1.25): the recorder and the folders, for the Share tab of the overlay. None: no Share tab.
    #[serde(default)]
    pub share: Option<crate::share::Facts>,
    /// The wide picture of the game that runs, for `GuideMenu.foot` (1.53): told only for a theme that names its size.
    #[serde(default)]
    pub running_wide: Option<PathBuf>,
    /// What can be done to the computer, for the menu of the row "Power" (1.53); empty where the computer allows none of it. Not
    /// told, and in a guide without that menu: the two of the overlay's own (restart, shut down).
    #[serde(default)]
    pub power_rows: Option<Vec<SnapRow>>,
}

/// [`GuideSnapshot::page`] of the web browser's bar.
pub const PAGE_BROWSER: &str = "browser";

/// [`GuideSnapshot::page`] of the web browser's bar open on the keyboard of the page field the user
/// just clicked (each key goes into the page at once).
pub const PAGE_BROWSER_KEYS: &str = "browser-keys";

/// The power actions the overlay forwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PowerAction {
    /// Restart the machine.
    Restart,
    /// Shut it down.
    Shutdown,
    /// Quit the console.
    Quit,
}

/// What the user chose in the overlay; the console acts on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum GuideRequest {
    /// Raise the console on the page of this row id (`nav.library`, `nav.settings`, ...).
    OpenPage {
        /// The row's id.
        page: String,
    },
    /// Raise the console on the page of this game (never starts it).
    OpenGame {
        /// Lutris uuid.
        uuid: String,
        /// With the menu of the game open on it (1.53).
        #[serde(default)]
        menu: bool,
    },
    /// Do this to the machine; the console is not raised.
    Power {
        /// What to do.
        action: PowerAction,
    },
    /// The console's Home page (Y).
    Home,
    /// Quit the game the overlay is over. The overlay has asked, the console does not ask again: it comes to the front and
    /// ends the game behind it.
    QuitGame {
        /// Its uuid; empty: the newest game.
        #[serde(default)]
        uuid: String,
    },
    /// Raise the console on the layout editor, bound to one layout profile (written by the overlay's profile
    /// page after it saved the layouts file; the console never creates the profile). Picking, switching,
    /// creating, naming and deleting profiles stay in the overlay: only the button-by-button editing needs the
    /// console.
    EditProfile {
        /// The game the overlay was opened for (`GameKey::stable_id()`), none when it knows none. A `game`
        /// scope needs it.
        game: Option<String>,
        /// Where the profile lives: `"global"` or `"game"` (a game's own profile).
        scope: String,
        /// The profile's id; empty for the Default profile (global scope only).
        id: String,
        /// The player slot the page was opened for (0 is Player 1), so the editor can say whose it is.
        slot: u32,
    },
    /// Into the game of this friend (1.63). The console does it: it starts the game like any other, or Steam joins with the one that runs.
    JoinFriend {
        /// The friend's Steam id.
        who: String,
    },
    /// Raise the console and open the folder of a capture in the file manager ("Open folder" of the Share tab).
    /// The console opens nothing but a folder of the captures ([`crate::captures::folder`]).
    OpenFolder {
        /// The folder.
        path: String,
    },
}

/// The file the overlay writes: a request and a counter so a repeated request is seen again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuideRequestFile {
    /// [`FORMAT_VERSION`].
    pub version: u32,
    /// Grows with every request the overlay writes.
    pub seq: u64,
    /// The request.
    pub request: GuideRequest,
}

/// Write `value` as JSON to `path` atomically: a temporary name of its own (pid and a counter, so
/// two writers never share one), fsync, rename, then fsync of the folder so the rename is kept.
pub(crate) fn write_json<T: Serialize>(path: &Path, value: &T) -> crate::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let io = |p: &Path, source| crate::Error::Io {
        path: p.to_owned(),
        source,
    };
    let text = serde_json::to_vec(value).map_err(|e| crate::Error::Other(e.to_string()))?;
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(format!(
        ".{}.{}.tmp",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let tmp = path.with_file_name(name);
    let done = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&text)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)?;
        // the rename is only kept after a crash once the folder's entry is on disk
        let dir = match path.parent() {
            Some(d) if !d.as_os_str().is_empty() => d,
            _ => Path::new("."),
        };
        std::fs::File::open(dir)?.sync_all()
    })();
    done.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        io(path, e)
    })
}

/// Read a JSON file. The `version` field is checked first, on the loose value, so a file from a
/// newer writer (which may hold variants this build does not know) says "format version N" and not
/// a serde error about an unknown variant.
pub(crate) fn read_json<T: for<'a> Deserialize<'a>>(path: &Path) -> crate::Result<T> {
    let text = std::fs::read(path).map_err(|source| crate::Error::Io {
        path: path.to_owned(),
        source,
    })?;
    let bad = |e: serde_json::Error| crate::Error::Other(format!("{}: {e}", path.display()));
    let loose: serde_json::Value = serde_json::from_slice(&text).map_err(bad)?;
    match loose.get("version").and_then(|v| v.as_u64()) {
        Some(v) if v == u64::from(FORMAT_VERSION) => {}
        Some(other) => {
            return Err(crate::Error::Other(format!(
                "{}: format version {other}, expected {FORMAT_VERSION}",
                path.display()
            )));
        }
        None => {
            return Err(crate::Error::Other(format!(
                "{}: no format version",
                path.display()
            )));
        }
    }
    serde_json::from_value(loose).map_err(bad)
}

impl GuideSnapshot {
    /// Write atomically.
    pub fn write(&self, path: &Path) -> crate::Result<()> {
        write_json(path, self)
    }
    /// Read; a file of another version is an error.
    pub fn read(path: &Path) -> crate::Result<GuideSnapshot> {
        read_json(path)
    }
}

/// A short notice the waiting overlay shows over the app in front without taking its input (a
/// download of the web browser, its zoom): one `Toasts` item. The console writes it to
/// [`notice_path`], then sends SIGUSR2.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Notice {
    /// [`FORMAT_VERSION`] of the writer.
    pub version: u32,
    /// What it says, already in the user's words.
    pub text: String,
    /// `ToastItem.icon`.
    pub icon: String,
    /// `ToastItem.kind`: "info", "ok", "warn", "error", "busy".
    pub kind: String,
    /// How long it stands, in ms (without its fade).
    pub ms: u32,
    /// When it was made, in ms since 1970: the waiting overlay shows each notice once, and not
    /// after its time (a SIGUSR2 for the tab strip does not bring it back). 0 = unknown (an older
    /// writer): shown on every signal, for `ms`.
    #[serde(default)]
    pub at_ms: u64,
    /// `ToastItem.head` (1.49): a short line over the text, "" for none.
    #[serde(default)]
    pub head: String,
    /// The file `ToastItem.picture` is made of (1.49).
    #[serde(default)]
    pub picture: Option<PathBuf>,
    /// `ToastItem.battery-bars` and `charging` (1.49).
    #[serde(default)]
    pub charge: Option<crate::notices::Charge>,
    /// What it is about (1.60): the guide button opens this (`Actions.invoke(action, key)`) while it stands, "" for nothing.
    #[serde(default)]
    pub action: String,
    /// See [`Notice::action`].
    #[serde(default)]
    pub key: String,
}

/// Now in ms since 1970 (0 if the clock is before it).
pub fn unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl Notice {
    /// A notice of this version, made now.
    pub fn new(text: impl Into<String>, icon: &str, kind: &str, ms: u32) -> Notice {
        Notice {
            version: FORMAT_VERSION,
            text: text.into(),
            icon: icon.to_owned(),
            kind: kind.to_owned(),
            ms,
            at_ms: unix_ms(),
            head: String::new(),
            picture: None,
            charge: None,
            action: String::new(),
            key: String::new(),
        }
    }
    /// It still stands at `now` (ms since 1970): made `ms` or less ago. A notice without a time
    /// always stands (the reader keeps it `ms` from when it saw it).
    pub fn stands(&self, now: u64) -> bool {
        self.at_ms == 0 || now < self.at_ms.saturating_add(u64::from(self.ms))
    }
    /// Write atomically.
    pub fn write(&self, path: &Path) -> crate::Result<()> {
        write_json(path, self)
    }
    /// Read; a file of another version is an error.
    pub fn read(path: &Path) -> crate::Result<Notice> {
        read_json(path)
    }
}

/// The web browser's tab strip over the page, as the console wants it: the waiting overlay draws
/// it (API 1.20 `Browser.strip`) without taking the pad. Y shows or hides it, Y held with LB or RB
/// turns the tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Strip {
    /// [`FORMAT_VERSION`] of the writer.
    pub version: u32,
    /// It stands: the browser is in front and the user showed it, or holds Y.
    pub on: bool,
    /// Y is held: LB and RB turn the tabs (the theme may show them).
    pub held: bool,
}

impl Strip {
    /// A strip of this version.
    pub fn new(on: bool, held: bool) -> Strip {
        Strip {
            version: FORMAT_VERSION,
            on,
            held,
        }
    }
    /// None.
    pub fn off() -> Strip {
        Strip::new(false, false)
    }
    /// Write atomically.
    pub fn write(&self, path: &Path) -> crate::Result<()> {
        write_json(path, self)
    }
    /// Read; a file of another version is an error.
    pub fn read(path: &Path) -> crate::Result<Strip> {
        read_json(path)
    }
}

impl GuideRequestFile {
    /// Write atomically.
    pub fn write(&self, path: &Path) -> crate::Result<()> {
        write_json(path, self)
    }
    /// Read; a file of another version is an error.
    pub fn read(path: &Path) -> crate::Result<GuideRequestFile> {
        read_json(path)
    }
}

#[cfg(test)]
#[path = "guide_tests.rs"]
mod tests;
