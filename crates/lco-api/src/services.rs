//! The services behind the NXE-only globals (End 3, E3-4a). A host that has them (NXE: pads, graphics modes, boot intros,
//! the avatar pages) hands over the typed state of each global; the fill (`push_*`) is this crate's and is the same for
//! every host, so a theme sees the same members whichever host runs it. The Hub has none of them and uses
//! [`NoServices`]: the members are set, to their empty defaults.
//!
//! Plain data only: this crate depends on lco-base, lco-core, lco-state and lco-themes, never on lco-media, lco-ext or
//! lco-nxe. The callbacks stay with the host until E3-5; the [`ApiEvent`](crate::events::ApiEvent)s each group will need
//! are:
//! * Pads: `PadsIdentify`, `PadsMove`
//! * Modes: `ModesLook`, `ModesUse`, `ModesSave`, `ModesRemove`, `ModesPutBack`
//! * Intros / Intro: `IntrosOpenSection`, `IntrosUse`, `IntrosRemove`, `IntrosWatch`, `IntrosSeen` (Intro has none)
//! * Avatar pages: `AvatarActivateCard`, `AvatarCycleFace` (and `AvatarChoose`, which the Hub already answers)
//! * Frames (E3-4b): `FramesSelect`, `FramesPick`, `FramesRemove`, `FramesClearPicks`, `FramesEnter`, `FramesLeave`,
//!   `FramesCursor` (all seven are in `events.rs`; no other Frames callback exists)
//! * PadTest (E3-4c): none (it has no callback)
//! * GuidePages (E3-4c): `GuidePagesActivate`, `GuidePagesActivateCell`, `GuidePagesPointed`, `GuidePagesKey`
//! * Channels group/sub (E3-4c): `ChannelsSelect`, `ChannelsFront`, `ChannelsActivate`, `ChannelsOptions`
//! * Forms facts/cursor (E3-4c): the Forms events (`FormsActivate`, `FormsSetPageId`, `FormsPress`, `FormsBack`,
//!   `FormsNudge`, `FormsLook` ...); all of the above are already in `events.rs`, no new event is needed
//! * Attract, Music, Online, Saves, Profile, Creations (E3-5a): their puts are typed (`attract`, `music`, `online`, `saves`,
//!   `profile`, `creations`: Live's typed layer, always on); the Hub does not hand these over (its `ApiState` push calls the same
//!   `push_*` with its own values, and `push_all` leaves the six alone). Which source wins is decided in E3-5f. The
//!   events E3-5c will need:
//!   * Attract: `AttractNext`, `AttractPrev`, `AttractLaunch`, `AttractExit`
//!   * Music: `MusicWatch`, `MusicToggle`, `MusicNext`, `MusicPrevious`, `MusicShuffle`, `MusicRepeat`, `MusicSeek`,
//!     `MusicSetVolume`, `MusicActivate`, `MusicClose`, `MusicNudgeVolume`
//!   * Online: `OnlineLook`, `OnlineRequestConsent`, `OnlineRefresh`
//!   * Saves: `SavesLook`, `SavesBackUp`, `SavesRestore`, `SavesBackUpAll`
//!   * Profile: `ProfileFactNext`, `ProfileActivate`
//!   * Creations: `CreationsForget`
//! * The page family (E3-5b.1: `library`, `scenery`, `wide`, `logo`, `artwork`, `video`, `picker`, `search`, `page`,
//!   `decks`, `params`: Live's typed layer, always on, in [`crate::page_family`]): the Hub keeps its own sources (it calls the same
//!   `push_*` only for Scenery, Video, Artwork and LogoEditor). The events E3-5c will need:
//!   * Library: `LibrarySelect`, `LibrarySelectIn`, `LibrarySelectTab`, `LibrarySelectTabId`, `LibraryOpenCollection`,
//!     `LibraryActivateCollection`, `LibrarySetSort`, `LibraryCycleSort`, `LibrarySetGroup`, `LibraryToggleSortDir`,
//!     `LibraryToggleGroup`, `LibraryToggleFavourite`, `LibraryToggleHidden` and the filter, facet and collection
//!     events of `events.rs` (`LibrarySelectKey` and `LibrarySelectRow` are answered since E3-3)
//!   * Scenery, WideCovers, Decks, Params, GamePage: none (no callbacks of their own)
//!   * Video: `VideoRequest`, `VideoRelease`
//!   * LogoEditor: `LogoEditorNudge`, `LogoEditorGlide`, `LogoEditorStick`, `LogoEditorDrag`, `LogoEditorResetPlace`,
//!     `LogoEditorToggleAll`, `LogoEditorSave`, `LogoEditorFinish`, and the pure `frame` and `grow`
//!   * Artwork: `ArtworkOpen`, `ArtworkSetKind`, `ArtworkLoadMore`, `ArtworkChoose`, `ArtworkReset`, `ArtworkAuto`,
//!     `ArtworkClose`
//!   * Picker: `PickerPick`, `PickerToggle`, `PickerPickId`, `PickerToggleId`, `PickerDone`, `PickerCancel`
//!   * Search: `SearchBegin`, `SearchSubmit`, `SearchCancel`, `SearchPickRecent`, `SearchClearRecent`, `SearchSetScope`
//! * The shell family (E3-5b.2b, in [`crate::shell_family`]; part 1: `nav`, `lco`): the Hub keeps its own `push_nav` and
//!   `push_lco`. The events E3-5c will need:
//!   * Nav: `NavGo`, `NavBack`, `NavOpenLayer`, `NavCloseLayer`, `NavRemember`, `NavStepRoot` and the pure `recall`
//!     (`Nav.zone` is the theme's: Live only reads it)
//!   * Lco: its callbacks (`sound`, `tr`, the pure helpers) are Live's own; none is typed with the members
//!   * Part 2 (`motion`, `system`, `session`, `dialog`, `toasts`):
//!     * Motion: none (its `dur` is pure and the theme's)
//!     * System: none
//!     * Session: `SessionLaunch`, `SessionStop`, `SessionFocusRunning`, `SessionCancelLaunch`, `SessionPlay`
//!     * Dialog: `DialogRespond`, `DialogCancel`
//!     * Toasts: `ToastsDismiss`, `ToastsActivate`, `ToastsPress`
//!   * Part 3 (`input`, `themes`, `tokens`):
//!     * Input: `InputRumble` (the only callback; the rest is put by the pad's own events)
//!     * Themes: `ThemesApply`, `ThemesSetVariant`, `ThemesSetPalette`, `ThemesSetFontScale`, `ThemesSetMotionScale`,
//!       `ThemesStepFontScale`, `ThemesStepMotionScale`, `ThemesReload`, `ThemesValidateAll`, `ThemesOpenParams`,
//!       `ThemesRemove`, `ThemesOpenUserFolder`
//!     * Tokens: none (read only; the theme's keys are the theme's)
//! * The menu family (E3-5b.2c part 1, in [`crate::menu_family`]; `actions`, `guide-menu`, `text-entry`, `achievements`,
//!   `extensions`, and the leftover words of `Picker` and `GamePage`). The events E3-5c will need:
//!   * Actions: `ActionsInvoke`, `ActionsInvokeOn`, `ActionsInvokeMenu`, `ActionsOpenSub`, `ActionsClose`
//!     (`menu-state` and `pause` are never put by Live)
//!   * GuideMenu: none (no callbacks; its rows follow `Actions.main`, `Actions.power`, `Profile.name` and `Library.view-title`)
//!   * TextEntry: `TextEntryPress`, `TextEntryPickSuggestion`, `TextEntryType`, `TextEntryMoveCursor`, `TextEntryClear`,
//!     `TextEntryCommit`, `TextEntryCancel`
//!   * Achievements: `AchievementsRefresh`, `AchievementsSignIn`, `AchievementsSignInSource`
//!   * Extensions: `ExtensionsSetEnabled`, `ExtensionsOpenSettings`, `ExtensionsReload`, `ExtensionsRemove`,
//!     `ExtensionsRespondConsent`
//!   * The theme's `changed` handlers that watch these members (so every list is sent `fresh`): `new-items`/`new-title`
//!     (tall.slint), `new-rows` (pause.slint), `player-rows`/`controller-rows`/`system-rows` (guide-view.slint),
//!     `text`/`cursor`/`rows-now`/`n-sug`/`owner` (keyboard.slint), and the Picker's `items` (tall.slint)
//!
//! SPDX-License-Identifier: GPL-3.0-only

pub use crate::menu_family::*;
pub use crate::page_family::*;
pub use crate::shell_family::*;

use crate::fill::{
    ArtworkState, AttractState, DecksState, MusicState, OnlineState, SavesState, SceneryState,
    VideoState,
};
use crate::host::ApiHost;
use crate::logo::LogoView;
use crate::mirror::{
    ActionItem, AttractLayer, AvatarCard, AvatarEditCard, AvatarPreset, BackupCopy, BackupDay,
    BackupFact, BackupPart, BackupRow, CaptureItem, Channel, ChatLine, Choice, DownloadItem, Field,
    FormFact, FrameCompareRow, FrameGame, FrameSession, FrameTick, FrameTile, Friend, Game,
    GameDetail, GraphicsMode, GuideRow, Hint, IntroItem, ModItem, ModsRow, MusicItem, NexusFact,
    NexusFile, NexusMod, PadItem, ShaderCard, ShaderChip, ShaderJob, ShaderMark, ShaderRow,
    ShaderSegment, ShaderSwitch, UpdateNews, UpdateRow,
};
use slint::Image;

/// `Pads` (1.10).
#[derive(Clone, Default, PartialEq)]
pub struct PadsState {
    /// the host decides which pad is which
    pub managed: bool,
    /// a change is under way
    pub busy: bool,
    /// in the order the host gives them to games
    pub items: Vec<PadItem>,
}

/// `ModsMenu` (1.40): the Mods menu of a game, its tabs and the lists of Manage.
#[derive(Clone, PartialEq)]
pub struct ModsMenuState {
    pub tabbed: bool,
    pub tabs: Vec<String>,
    pub tab: i32,
    pub sub_tabs: Vec<String>,
    pub sub_tab: i32,
    pub title: String,
    pub locked: bool,
    pub state: String,
    pub state_text: String,
    pub count_text: String,
    pub items: Vec<ModsRow>,
    pub cursor: i32,
    pub position_text: String,
    pub head: String,
    pub facts: Vec<NexusFact>,
    pub note: String,
    pub foot: String,
    pub progress: f32,
    pub percent_text: String,
    pub left_text: String,
    pub right_text: String,
    pub notice: String,
    pub busy: bool,
    pub busy_text: String,
    pub busy_progress: f32,
    pub act_text: String,
    pub x_text: String,
    pub y_text: String,
    pub start_text: String,
}

impl Default for ModsMenuState {
    fn default() -> Self {
        ModsMenuState {
            tabbed: false,
            tabs: Vec::new(),
            tab: 0,
            sub_tabs: Vec::new(),
            sub_tab: 0,
            title: String::new(),
            locked: false,
            state: String::new(),
            state_text: String::new(),
            count_text: String::new(),
            items: Vec::new(),
            cursor: -1,
            position_text: String::new(),
            head: String::new(),
            facts: Vec::new(),
            note: String::new(),
            foot: String::new(),
            progress: -1.0,
            percent_text: String::new(),
            left_text: String::new(),
            right_text: String::new(),
            notice: String::new(),
            busy: false,
            busy_text: String::new(),
            busy_progress: -1.0,
            act_text: String::new(),
            x_text: String::new(),
            y_text: String::new(),
            start_text: String::new(),
        }
    }
}

/// `ModList` (1.38): the mods of one game (an extension of kind "mods" does the work).
#[derive(Clone, PartialEq)]
pub struct ModListState {
    pub state: String,
    pub state_text: String,
    pub title: String,
    pub summary_line: String,
    pub notice: String,
    pub items: Vec<ModItem>,
    pub cursor: i32,
    pub position_text: String,
    pub moving: bool,
    pub busy: bool,
    pub busy_text: String,
    pub progress: f32,
    pub act_text: String,
    pub move_text: String,
    pub more_text: String,
    pub add_text: String,
}

impl Default for ModListState {
    fn default() -> Self {
        ModListState {
            state: String::new(),
            state_text: String::new(),
            title: String::new(),
            summary_line: String::new(),
            notice: String::new(),
            items: Vec::new(),
            cursor: -1,
            position_text: String::new(),
            moving: false,
            busy: false,
            busy_text: String::new(),
            progress: -1.0,
            act_text: String::new(),
            move_text: String::new(),
            more_text: String::new(),
            add_text: String::new(),
        }
    }
}

/// `Downloads` (1.30): the console's download queue (aria2 behind it).
#[derive(Clone, PartialEq)]
pub struct DownloadsState {
    pub available: bool,
    pub state: String,
    pub state_text: String,
    pub engine_line: String,
    pub items: Vec<DownloadItem>,
    pub cursor: i32,
    pub position_text: String,
    pub empty_text: String,
    pub summary_line: String,
    pub total_progress: f32,
    pub act_text: String,
    pub pause_text: String,
    pub remove_text: String,
    pub paused_all: bool,
    pub all_text: String,
    pub simultaneous: i32,
    pub simultaneous_text: String,
    pub speed_limit: i32,
    pub speed_limit_text: String,
    pub folder_text: String,
}

impl Default for DownloadsState {
    fn default() -> Self {
        DownloadsState {
            available: false,
            state: String::new(),
            state_text: String::new(),
            engine_line: String::new(),
            items: vec![],
            cursor: -1,
            position_text: String::new(),
            empty_text: String::new(),
            summary_line: String::new(),
            total_progress: -1.0,
            act_text: String::new(),
            pause_text: String::new(),
            remove_text: String::new(),
            paused_all: false,
            all_text: String::new(),
            simultaneous: 3,
            simultaneous_text: String::new(),
            speed_limit: 0,
            speed_limit_text: String::new(),
            folder_text: String::new(),
        }
    }
}

/// The members `trim-*` of `Captures` and `Gallery` (1.46): the grown clip is being trimmed.
#[derive(Clone, Default, PartialEq)]
pub struct TrimState {
    pub state: String,
    pub strip: Image,
    pub has_strip: bool,
    pub from: f32,
    pub to: f32,
    pub start_text: String,
    pub title: String,
    pub end_text: String,
}

/// `Captures` (1.34): the newest captures of the Share tab and the preview grown inside the guide.
#[derive(Clone, PartialEq)]
pub struct CapturesState {
    pub items: Vec<CaptureItem>,
    pub count: i32,
    pub empty_text: String,
    pub cursor: i32,
    pub preview_id: String,
    pub preview_state: String,
    pub preview_image: Image,
    pub preview_has_image: bool,
    pub preview_progress: f32,
    pub preview_time_text: String,
    pub preview_note: String,
    pub preview_hints: Vec<Hint>,
    pub menu_open: bool,
    pub menu_title: String,
    pub menu: Vec<ActionItem>,
    /// 1.46
    pub trim: TrimState,
    /// 1.49
    pub preview_at_start: bool,
    /// 1.49
    pub preview_at_end: bool,
}

impl Default for CapturesState {
    fn default() -> Self {
        CapturesState {
            items: vec![],
            count: 0,
            empty_text: String::new(),
            cursor: 0,
            preview_id: String::new(),
            preview_state: String::new(),
            preview_image: Image::default(),
            preview_has_image: false,
            preview_progress: 0.0,
            preview_time_text: String::new(),
            preview_note: String::new(),
            preview_hints: vec![],
            menu_open: false,
            menu_title: String::new(),
            menu: vec![],
            trim: TrimState::default(),
            preview_at_start: false,
            preview_at_end: false,
        }
    }
}

/// `Updates` (1.64): one update for Foyer and its parts, and what is new.
#[derive(Debug, Clone, PartialEq)]
pub struct UpdatesState {
    pub state: String,
    pub title: String,
    pub lines: Vec<String>,
    pub tone: String,
    pub progress: f32,
    pub rows: Vec<UpdateRow>,
    pub buttons: i32,
    pub cursor: i32,
    pub news_title: String,
    pub news_side: String,
    pub news: Vec<UpdateNews>,
    pub news_empty: String,
    pub reading: bool,
}

impl Default for UpdatesState {
    fn default() -> Self {
        UpdatesState {
            state: String::new(),
            title: String::new(),
            lines: vec![],
            tone: String::new(),
            progress: -1.0,
            rows: vec![],
            buttons: 0,
            cursor: 0,
            news_title: String::new(),
            news_side: String::new(),
            news: vec![],
            news_empty: String::new(),
            reading: false,
        }
    }
}

/// `Friends` (1.60): Steam's friends, chats and requests.
#[derive(Clone, PartialEq)]
pub struct FriendsState {
    pub available: bool,
    pub place: String,
    pub state: String,
    pub state_text: String,
    pub state_action: String,
    pub me: Friend,
    pub online: i32,
    pub online_text: String,
    pub unread: i32,
    pub requests: i32,
    pub tabs: Vec<String>,
    pub tab_notes: Vec<String>,
    pub tab_kinds: Vec<String>,
    pub tab: i32,
    pub items: Vec<Friend>,
    pub cursor: i32,
    pub columns: i32,
    pub position_text: String,
    pub empty_text: String,
    pub chat_open: bool,
    pub chat: Friend,
    pub lines: Vec<ChatLine>,
    pub chat_state: String,
    pub chat_empty: String,
    pub chat_more: bool,
    pub chat_note: String,
    pub chat_scroll: i32,
    pub draft: String,
    pub write_text: String,
    pub hints: Vec<Hint>,
    /// 1.63: the card about playing with a friend.
    pub asking: bool,
    pub ask_title: String,
    pub ask_text: String,
    pub ask_rows: Vec<Choice>,
    pub ask_cursor: i32,
}

impl Default for FriendsState {
    fn default() -> Self {
        FriendsState {
            available: false,
            place: String::new(),
            state: String::new(),
            state_text: String::new(),
            state_action: String::new(),
            me: Friend::default(),
            online: 0,
            online_text: String::new(),
            unread: 0,
            requests: 0,
            tabs: vec![],
            tab_notes: vec![],
            tab_kinds: vec![],
            tab: 0,
            items: vec![],
            cursor: -1,
            columns: 1,
            position_text: String::new(),
            empty_text: String::new(),
            chat_open: false,
            chat: Friend::default(),
            lines: vec![],
            chat_state: String::new(),
            chat_empty: String::new(),
            chat_more: false,
            chat_note: String::new(),
            chat_scroll: 0,
            draft: String::new(),
            write_text: String::new(),
            hints: vec![],
            asking: false,
            ask_title: String::new(),
            ask_text: String::new(),
            ask_rows: vec![],
            ask_cursor: 0,
        }
    }
}

/// `Backups` (1.54): the page "saves", the backups of all games.
#[derive(Clone, PartialEq)]
pub struct BackupsState {
    pub available: bool,
    pub state: String,
    pub line: String,
    pub tab: i32,
    pub tabs: Vec<String>,
    pub ring: f32,
    pub ring_text: String,
    pub ring_note: String,
    pub verdict: String,
    pub verdict_tone: String,
    pub verdict_lines: Vec<String>,
    pub facts: Vec<BackupFact>,
    pub days: Vec<BackupDay>,
    pub days_head: String,
    pub days_side: String,
    pub parts: Vec<BackupPart>,
    pub parts_head: String,
    pub parts_side: String,
    pub note: String,
    pub rows: Vec<BackupRow>,
    pub cursor: i32,
    pub position_text: String,
    pub empty_text: String,
    pub progress: f32,
    pub progress_text: String,
    pub has_detail: bool,
    pub detail_name: String,
    pub detail_art: Image,
    pub detail_has_art: bool,
    pub detail_initial: String,
    pub detail_tile_generated: bool,
    pub detail_lines: Vec<String>,
    pub detail_verdict: String,
    pub detail_tone: String,
    pub detail_facts: Vec<BackupFact>,
    pub detail_copies: Vec<BackupCopy>,
    pub detail_text: String,
    pub game_open: bool,
    pub copies: Vec<BackupCopy>,
    pub copy_cursor: i32,
    pub copies_empty_text: String,
    pub copy_facts: Vec<BackupFact>,
    pub shot: Image,
    pub has_shot: bool,
    pub shot_text: String,
}

impl Default for BackupsState {
    fn default() -> Self {
        BackupsState {
            available: false,
            state: String::new(),
            line: String::new(),
            tab: 0,
            tabs: vec![],
            ring: -1.0,
            ring_text: String::new(),
            ring_note: String::new(),
            verdict: String::new(),
            verdict_tone: String::new(),
            verdict_lines: vec![],
            facts: vec![],
            days: vec![],
            days_head: String::new(),
            days_side: String::new(),
            parts: vec![],
            parts_head: String::new(),
            parts_side: String::new(),
            note: String::new(),
            rows: vec![],
            cursor: -1,
            position_text: String::new(),
            empty_text: String::new(),
            progress: -1.0,
            progress_text: String::new(),
            has_detail: false,
            detail_name: String::new(),
            detail_art: Image::default(),
            detail_has_art: false,
            detail_initial: String::new(),
            detail_tile_generated: false,
            detail_lines: vec![],
            detail_verdict: String::new(),
            detail_tone: String::new(),
            detail_facts: vec![],
            detail_copies: vec![],
            detail_text: String::new(),
            game_open: false,
            copies: vec![],
            copy_cursor: -1,
            copies_empty_text: String::new(),
            copy_facts: vec![],
            shot: Image::default(),
            has_shot: false,
            shot_text: String::new(),
        }
    }
}

/// `Gallery` (1.42): the Captures page of the console, its wall, preview and menu.
#[derive(Clone, PartialEq)]
pub struct GalleryState {
    pub items: Vec<CaptureItem>,
    pub count: i32,
    pub count_text: String,
    pub empty_text: String,
    pub columns: i32,
    pub rows: i32,
    pub cursor: i32,
    pub page: i32,
    pub pages: i32,
    pub page_text: String,
    pub kinds: Vec<String>,
    pub kind: i32,
    pub game_text: String,
    pub preview_id: String,
    pub preview_state: String,
    pub preview_image: Image,
    pub preview_has_image: bool,
    pub preview_progress: f32,
    pub preview_time_text: String,
    pub preview_note: String,
    pub preview_hints: Vec<Hint>,
    pub menu_open: bool,
    pub menu_title: String,
    pub menu: Vec<ActionItem>,
    /// 1.46
    pub trim: TrimState,
    /// 1.49
    pub preview_at_start: bool,
    /// 1.49
    pub preview_at_end: bool,
}

impl Default for GalleryState {
    fn default() -> Self {
        GalleryState {
            items: vec![],
            count: 0,
            count_text: String::new(),
            empty_text: String::new(),
            columns: 4,
            rows: 2,
            cursor: 0,
            page: 0,
            pages: 1,
            page_text: String::new(),
            kinds: vec![],
            kind: 0,
            game_text: String::new(),
            preview_id: String::new(),
            preview_state: String::new(),
            preview_image: Image::default(),
            preview_has_image: false,
            preview_progress: 0.0,
            preview_time_text: String::new(),
            preview_note: String::new(),
            preview_hints: vec![],
            menu_open: false,
            menu_title: String::new(),
            menu: vec![],
            trim: TrimState::default(),
            preview_at_start: false,
            preview_at_end: false,
        }
    }
}

/// `Nexus` (1.31): Nexus Mods as pages a controller drives.
#[derive(Clone, PartialEq)]
pub struct NexusState {
    pub available: bool,
    pub state: String,
    pub state_text: String,
    pub page: String,
    pub title: String,
    pub subtitle: String,
    pub account_line: String,
    pub signed_in: bool,
    pub premium: bool,
    pub game_domain: String,
    pub game_name: String,
    pub tabs: Vec<String>,
    pub tab: i32,
    pub query: String,
    pub sort_text: String,
    pub mods: Vec<NexusMod>,
    pub cursor: i32,
    pub position_text: String,
    pub count_text: String,
    pub loading_more: bool,
    pub empty_text: String,
    pub mod_item: NexusMod,
    pub mod_art: Image,
    pub mod_has_art: bool,
    pub mod_text: String,
    pub mod_facts: Vec<NexusFact>,
    pub mod_tags: String,
    pub mod_note: String,
    pub files: Vec<NexusFile>,
    pub file_cursor: i32,
    pub file_position_text: String,
    pub files_note: String,
    pub act_text: String,
    pub x_text: String,
    pub y_text: String,
    pub start_text: String,
    pub adult_text: String,
    pub key_text: String,
    /// 1.32
    pub endorse_text: String,
}

impl Default for NexusState {
    fn default() -> Self {
        NexusState {
            available: false,
            state: String::new(),
            state_text: String::new(),
            page: String::new(),
            title: String::new(),
            subtitle: String::new(),
            account_line: String::new(),
            signed_in: false,
            premium: false,
            game_domain: String::new(),
            game_name: String::new(),
            tabs: vec![],
            tab: 0,
            query: String::new(),
            sort_text: String::new(),
            mods: vec![],
            cursor: -1,
            position_text: String::new(),
            count_text: String::new(),
            loading_more: false,
            empty_text: String::new(),
            mod_item: NexusMod::default(),
            mod_art: Image::default(),
            mod_has_art: false,
            mod_text: String::new(),
            mod_facts: vec![],
            mod_tags: String::new(),
            mod_note: String::new(),
            files: vec![],
            file_cursor: -1,
            file_position_text: String::new(),
            files_note: String::new(),
            act_text: String::new(),
            x_text: String::new(),
            y_text: String::new(),
            start_text: String::new(),
            adult_text: String::new(),
            key_text: String::new(),
            endorse_text: String::new(),
        }
    }
}

/// `Shaders` (1.23): the shader pre-compiler SCSKiller.
#[derive(Clone, PartialEq)]
pub struct ShadersState {
    pub available: bool,
    pub state: String,
    pub state_text: String,
    pub gpu_line: String,
    pub tab: i32,
    pub tabs: Vec<String>,
    pub rows: Vec<ShaderRow>,
    pub cursor: i32,
    pub position_text: String,
    pub empty_text: String,
    pub has_detail: bool,
    pub detail_name: String,
    pub detail_art: Image,
    pub detail_has_art: bool,
    pub detail_initial: String,
    pub detail_tile_generated: bool,
    pub detail_lines: Vec<String>,
    pub detail_chips: Vec<ShaderChip>,
    pub detail_cards: Vec<ShaderCard>,
    pub detail_text: String,
    pub detail_note: String,
    pub detail_switches: Vec<ShaderSwitch>,
    pub can_play: bool,
    pub play_text: String,
    pub compile_text: String,
    pub has_now: bool,
    pub now_head: String,
    pub now_count: String,
    pub now_name: String,
    pub now_art: Image,
    pub now_has_art: bool,
    pub now_initial: String,
    pub now_tile_generated: bool,
    pub now_progress: f32,
    pub now_percent_text: String,
    pub now_left_text: String,
    pub now_cards: Vec<ShaderCard>,
    pub now_note: String,
    pub paused: bool,
    pub waiting_head: String,
    pub waiting_count: String,
    pub waiting: Vec<ShaderJob>,
    pub done_head: String,
    pub done_count: String,
    pub done: Vec<ShaderJob>,
    pub queue_note: String,
    pub queue_empty_text: String,
    pub move_text: String,
    pub pause_text: String,
    pub remove_text: String,
    pub settings: Vec<ShaderSwitch>,
    pub version_line: String,
    pub blade_line: String,
    pub blade_progress: f32,
    pub blade_alert: bool,
    pub blade_count: i32,
    pub blade_detail: String,
    // 1.28: the game page
    pub game_open: bool,
    pub game_tabs: Vec<String>,
    pub game_tab: i32,
    pub game_cursor: i32,
    pub game_verdict: String,
    pub game_verdict_tone: String,
    pub game_progress: f32,
    pub game_ring: f32,
    pub game_ring_text: String,
    pub game_ring_note: String,
    pub game_cards: Vec<ShaderCard>,
    pub game_play_head: String,
    pub game_play_side: String,
    pub game_play_segments: Vec<ShaderSegment>,
    pub game_play_text: String,
    pub game_note: String,
    pub game_actions_head: String,
    pub game_actions: Vec<ShaderSwitch>,
    pub game_help: String,
    pub game_facts_head: String,
    pub game_facts: Vec<ShaderCard>,
    pub game_last_head: String,
    pub game_last_side: String,
    pub game_last_text: String,
    pub game_chart: String,
    pub game_chart_area: String,
    pub game_chart_x: Vec<FrameTick>,
    pub game_chart_y: Vec<FrameTick>,
    pub game_chart_marks: Vec<ShaderMark>,
    pub game_chart_keys: Vec<ShaderSegment>,
    pub game_chart_note: String,
    pub game_last_cards: Vec<ShaderCard>,
    pub game_sessions_head: String,
    pub game_sessions_side: String,
    pub game_sessions: Vec<String>,
    pub game_session: i32,
    pub game_settings_head: String,
    pub game_settings: Vec<ShaderSwitch>,
    pub game_settings_note: String,
    pub game_settings_title: String,
    pub game_settings_text: String,
    pub game_record_head: String,
    pub game_record_facts: Vec<ShaderCard>,
    pub game_last_compile_head: String,
    pub game_last_compile_text: String,
}

impl Default for ShadersState {
    fn default() -> Self {
        ShadersState {
            available: false,
            state: String::new(),
            state_text: String::new(),
            gpu_line: String::new(),
            tab: 0,
            tabs: Vec::new(),
            rows: Vec::new(),
            cursor: -1,
            position_text: String::new(),
            empty_text: String::new(),
            has_detail: false,
            detail_name: String::new(),
            detail_art: Image::default(),
            detail_has_art: false,
            detail_initial: String::new(),
            detail_tile_generated: false,
            detail_lines: Vec::new(),
            detail_chips: Vec::new(),
            detail_cards: Vec::new(),
            detail_text: String::new(),
            detail_note: String::new(),
            detail_switches: Vec::new(),
            can_play: false,
            play_text: String::new(),
            compile_text: String::new(),
            has_now: false,
            now_head: String::new(),
            now_count: String::new(),
            now_name: String::new(),
            now_art: Image::default(),
            now_has_art: false,
            now_initial: String::new(),
            now_tile_generated: false,
            now_progress: -1.0,
            now_percent_text: String::new(),
            now_left_text: String::new(),
            now_cards: Vec::new(),
            now_note: String::new(),
            paused: false,
            waiting_head: String::new(),
            waiting_count: String::new(),
            waiting: Vec::new(),
            done_head: String::new(),
            done_count: String::new(),
            done: Vec::new(),
            queue_note: String::new(),
            queue_empty_text: String::new(),
            move_text: String::new(),
            pause_text: String::new(),
            remove_text: String::new(),
            settings: Vec::new(),
            version_line: String::new(),
            blade_line: String::new(),
            blade_progress: -1.0,
            blade_alert: false,
            blade_count: 0,
            blade_detail: String::new(),
            game_open: false,
            game_tabs: Vec::new(),
            game_tab: 0,
            game_cursor: -1,
            game_verdict: String::new(),
            game_verdict_tone: String::new(),
            game_progress: -1.0,
            game_ring: -1.0,
            game_ring_text: String::new(),
            game_ring_note: String::new(),
            game_cards: Vec::new(),
            game_play_head: String::new(),
            game_play_side: String::new(),
            game_play_segments: Vec::new(),
            game_play_text: String::new(),
            game_note: String::new(),
            game_actions_head: String::new(),
            game_actions: Vec::new(),
            game_help: String::new(),
            game_facts_head: String::new(),
            game_facts: Vec::new(),
            game_last_head: String::new(),
            game_last_side: String::new(),
            game_last_text: String::new(),
            game_chart: String::new(),
            game_chart_area: String::new(),
            game_chart_x: Vec::new(),
            game_chart_y: Vec::new(),
            game_chart_marks: Vec::new(),
            game_chart_keys: Vec::new(),
            game_chart_note: String::new(),
            game_last_cards: Vec::new(),
            game_sessions_head: String::new(),
            game_sessions_side: String::new(),
            game_sessions: Vec::new(),
            game_session: -1,
            game_settings_head: String::new(),
            game_settings: Vec::new(),
            game_settings_note: String::new(),
            game_settings_title: String::new(),
            game_settings_text: String::new(),
            game_record_head: String::new(),
            game_record_facts: Vec::new(),
            game_last_compile_head: String::new(),
            game_last_compile_text: String::new(),
        }
    }
}

/// `Modes` (1.13).
#[derive(Clone, Default, PartialEq)]
pub struct ModesState {
    pub available: bool,
    pub game_key: String,
    /// "" | "ready" | "none" | "unwritten" | "unknown"
    pub state: String,
    pub message: String,
    pub modes: Vec<GraphicsMode>,
    pub suggested_name: String,
    pub can_put_back: bool,
}

/// `Intros` (1.10).
#[derive(Clone, Default, PartialEq)]
pub struct IntrosState {
    pub available: bool,
    /// 0 popular, 1 newest, 2 most liked, 3 mine
    pub section: i32,
    pub items: Vec<IntroItem>,
    pub note: String,
    pub loading: bool,
    pub busy: bool,
}

/// `Intro` (1.10): the film that plays before the console comes up.
#[derive(Clone, PartialEq)]
pub struct IntroState {
    pub active: bool,
    pub ready: bool,
    pub frame: Image,
    pub aspect: f32,
}

impl Default for IntroState {
    fn default() -> Self {
        IntroState {
            active: false,
            ready: false,
            frame: Image::default(),
            aspect: 16.0 / 9.0,
        }
    }
}

/// The 1.21 members of `Avatar` that the figures page and the avatar editor read.
#[derive(Clone, Default, PartialEq)]
pub struct AvatarPagesState {
    pub cards: Vec<AvatarCard>,
    pub edit_cards: Vec<AvatarEditCard>,
    pub edit_start: i32,
}

/// `Frames` (1.12, 1.21): the PresentMon page. One field per member, in the order of `api.slint`.
#[derive(Clone, PartialEq)]
pub struct FramesState {
    pub available: bool,
    pub title: String,
    pub subtitle: String,
    pub sessions: Vec<FrameSession>,
    pub games: Vec<FrameGame>,
    pub selected: i32,
    pub loading: bool,
    pub note: String,
    pub heading: String,
    pub detail: String,
    pub tiles: Vec<FrameTile>,
    pub vrr_shown: bool,
    pub vrr_label: String,
    pub vrr_rate: String,
    pub vrr_unit: String,
    pub vrr_swing: String,
    pub vrr_verdict: String,
    pub vrr_level: i32,
    pub vrr_scale_shown: bool,
    pub vrr_low: f32,
    pub vrr_high: f32,
    pub vrr_at: f32,
    pub vrr_scale_low: String,
    pub vrr_scale_high: String,
    pub vrr_headline: String,
    pub vrr_explanation: String,
    pub vrr_detail: String,
    pub vrr_source: String,
    pub chart_title: String,
    pub chart_frames: String,
    pub chart_area: String,
    pub chart_display: String,
    pub chart_legend: Vec<String>,
    pub chart_y: Vec<FrameTick>,
    pub chart_x: Vec<FrameTick>,
    pub histogram_title: String,
    pub histogram: Vec<f32>,
    pub histogram_x: Vec<FrameTick>,
    pub warnings: Vec<String>,
    pub comparing: bool,
    pub compare_title: String,
    pub compare_heads: Vec<String>,
    pub compare: Vec<FrameCompareRow>,
    pub compare_paths: Vec<String>,
    pub hero: Image,
    pub has_hero: bool,
    pub verdict: String,
    pub verdict_level: i32,
    pub meta: Vec<String>,
    pub empty_text: String,
    pub open_game: i32,
    pub cursor_row: i32,
}

impl Default for FramesState {
    /// The defaults of `api.slint`.
    fn default() -> Self {
        FramesState {
            available: false,
            title: String::new(),
            subtitle: String::new(),
            sessions: vec![],
            games: vec![],
            selected: -1,
            loading: false,
            note: String::new(),
            heading: String::new(),
            detail: String::new(),
            tiles: vec![],
            vrr_shown: false,
            vrr_label: String::new(),
            vrr_rate: String::new(),
            vrr_unit: String::new(),
            vrr_swing: String::new(),
            vrr_verdict: String::new(),
            vrr_level: -1,
            vrr_scale_shown: false,
            vrr_low: 0.0,
            vrr_high: 0.0,
            vrr_at: 0.0,
            vrr_scale_low: String::new(),
            vrr_scale_high: String::new(),
            vrr_headline: String::new(),
            vrr_explanation: String::new(),
            vrr_detail: String::new(),
            vrr_source: String::new(),
            chart_title: String::new(),
            chart_frames: String::new(),
            chart_area: String::new(),
            chart_display: String::new(),
            chart_legend: vec![],
            chart_y: vec![],
            chart_x: vec![],
            histogram_title: String::new(),
            histogram: vec![],
            histogram_x: vec![],
            warnings: vec![],
            comparing: false,
            compare_title: String::new(),
            compare_heads: vec![],
            compare: vec![],
            compare_paths: vec![],
            hero: Image::default(),
            has_hero: false,
            verdict: String::new(),
            verdict_level: -1,
            meta: vec![],
            empty_text: String::new(),
            open_game: -1,
            cursor_row: 0,
        }
    }
}

/// Every member of `Frames` (52), in the order of `api.slint`.
pub const FRAMES_MEMBERS: [&str; 52] = [
    "available",
    "title",
    "subtitle",
    "sessions",
    "games",
    "selected",
    "loading",
    "note",
    "heading",
    "detail",
    "tiles",
    "vrr-shown",
    "vrr-label",
    "vrr-rate",
    "vrr-unit",
    "vrr-swing",
    "vrr-verdict",
    "vrr-level",
    "vrr-scale-shown",
    "vrr-low",
    "vrr-high",
    "vrr-at",
    "vrr-scale-low",
    "vrr-scale-high",
    "vrr-headline",
    "vrr-explanation",
    "vrr-detail",
    "vrr-source",
    "chart-title",
    "chart-frames",
    "chart-area",
    "chart-display",
    "chart-legend",
    "chart-y",
    "chart-x",
    "histogram-title",
    "histogram",
    "histogram-x",
    "warnings",
    "comparing",
    "compare-title",
    "compare-heads",
    "compare",
    "compare-paths",
    "hero",
    "has-hero",
    "verdict",
    "verdict-level",
    "meta",
    "empty-text",
    "open-game",
    "cursor-row",
];

/// ONE member of `Frames` with its value: what a host that keeps the state sends when a single member changed. (The page
/// changes ~50 members in a burst on every select and `sessions` can be long: re-sending the whole state per member
/// would be quadratic.) The name is one of [`FRAMES_MEMBERS`] and the variant is the member's type.
#[derive(Clone, Debug, PartialEq)]
pub enum FramesPart {
    Flag(&'static str, bool),
    Text(&'static str, String),
    Int(&'static str, i32),
    Float(&'static str, f32),
    Picture(Image),
    Sessions(Vec<FrameSession>),
    Games(Vec<FrameGame>),
    Tiles(Vec<FrameTile>),
    Ticks(&'static str, Vec<FrameTick>),
    Words(&'static str, Vec<String>),
    Bars(Vec<f32>),
    Compare(Vec<FrameCompareRow>),
}

impl FramesState {
    /// Put one member into the state; `false` when the part names no member of its type.
    pub fn apply(&mut self, p: &FramesPart) -> bool {
        match p {
            FramesPart::Flag(m, v) => match *m {
                "available" => self.available = *v,
                "loading" => self.loading = *v,
                "vrr-shown" => self.vrr_shown = *v,
                "vrr-scale-shown" => self.vrr_scale_shown = *v,
                "comparing" => self.comparing = *v,
                "has-hero" => self.has_hero = *v,
                _ => return false,
            },
            FramesPart::Text(m, v) => {
                let v = v.clone();
                match *m {
                    "title" => self.title = v,
                    "subtitle" => self.subtitle = v,
                    "note" => self.note = v,
                    "heading" => self.heading = v,
                    "detail" => self.detail = v,
                    "vrr-label" => self.vrr_label = v,
                    "vrr-rate" => self.vrr_rate = v,
                    "vrr-unit" => self.vrr_unit = v,
                    "vrr-swing" => self.vrr_swing = v,
                    "vrr-verdict" => self.vrr_verdict = v,
                    "vrr-scale-low" => self.vrr_scale_low = v,
                    "vrr-scale-high" => self.vrr_scale_high = v,
                    "vrr-headline" => self.vrr_headline = v,
                    "vrr-explanation" => self.vrr_explanation = v,
                    "vrr-detail" => self.vrr_detail = v,
                    "vrr-source" => self.vrr_source = v,
                    "chart-title" => self.chart_title = v,
                    "chart-frames" => self.chart_frames = v,
                    "chart-area" => self.chart_area = v,
                    "chart-display" => self.chart_display = v,
                    "histogram-title" => self.histogram_title = v,
                    "compare-title" => self.compare_title = v,
                    "verdict" => self.verdict = v,
                    "empty-text" => self.empty_text = v,
                    _ => return false,
                }
            }
            FramesPart::Int(m, v) => match *m {
                "selected" => self.selected = *v,
                "vrr-level" => self.vrr_level = *v,
                "verdict-level" => self.verdict_level = *v,
                "open-game" => self.open_game = *v,
                "cursor-row" => self.cursor_row = *v,
                _ => return false,
            },
            FramesPart::Float(m, v) => match *m {
                "vrr-low" => self.vrr_low = *v,
                "vrr-high" => self.vrr_high = *v,
                "vrr-at" => self.vrr_at = *v,
                _ => return false,
            },
            FramesPart::Picture(v) => self.hero = v.clone(),
            FramesPart::Sessions(v) => self.sessions = v.clone(),
            FramesPart::Games(v) => self.games = v.clone(),
            FramesPart::Tiles(v) => self.tiles = v.clone(),
            FramesPart::Ticks(m, v) => match *m {
                "chart-y" => self.chart_y = v.clone(),
                "chart-x" => self.chart_x = v.clone(),
                "histogram-x" => self.histogram_x = v.clone(),
                _ => return false,
            },
            FramesPart::Words(m, v) => match *m {
                "chart-legend" => self.chart_legend = v.clone(),
                "warnings" => self.warnings = v.clone(),
                "compare-heads" => self.compare_heads = v.clone(),
                "compare-paths" => self.compare_paths = v.clone(),
                "meta" => self.meta = v.clone(),
                _ => return false,
            },
            FramesPart::Bars(v) => self.histogram = v.clone(),
            FramesPart::Compare(v) => self.compare = v.clone(),
        }
        true
    }
}

/// `PadTest` (1.14, 1.21): the live state of the controller under test. One field per member, in the order of `api.slint`.
#[derive(Clone, PartialEq, Debug)]
pub struct PadTestState {
    pub active: bool,
    pub title: String,
    /// "xbox" | "playstation" | ...
    pub family: String,
    /// "ds4" | "dualsense" | "xbox"
    pub model: String,
    /// the buttons held, one bit each
    pub buttons: i32,
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
    pub l_mag: f32,
    pub r_mag: f32,
    pub lt: f32,
    pub rt: f32,
    pub show_zones: bool,
    pub dz_l_inner: f32,
    pub dz_l_outer: f32,
    pub dz_r_inner: f32,
    pub dz_r_outer: f32,
    pub dz_lt: f32,
    pub dz_rt: f32,
    pub leave: f32,
    /// 1.26: "" | "left" | "right": the stick a ring marks
    pub highlight: String,
}

impl Default for PadTestState {
    /// The defaults of `api.slint`.
    fn default() -> Self {
        PadTestState {
            active: false,
            title: String::new(),
            family: "xbox".into(),
            model: "xbox".into(),
            buttons: 0,
            lx: 0.0,
            ly: 0.0,
            rx: 0.0,
            ry: 0.0,
            l_mag: 0.0,
            r_mag: 0.0,
            lt: 0.0,
            rt: 0.0,
            show_zones: false,
            dz_l_inner: 0.0,
            dz_l_outer: 1.0,
            dz_r_inner: 0.0,
            dz_r_outer: 1.0,
            dz_lt: 0.0,
            dz_rt: 0.0,
            leave: 0.0,
            highlight: String::new(),
        }
    }
}

/// Every member of `PadTest` (22), in the order of `api.slint`.
pub const PADTEST_MEMBERS: [&str; 22] = [
    "active",
    "title",
    "family",
    "model",
    "buttons",
    "lx",
    "ly",
    "rx",
    "ry",
    "l-mag",
    "r-mag",
    "lt",
    "rt",
    "show-zones",
    "dz-l-inner",
    "dz-l-outer",
    "dz-r-inner",
    "dz-r-outer",
    "dz-lt",
    "dz-rt",
    "leave",
    "highlight",
];

/// ONE member of `PadTest` with its value (the tester writes ~13 of them 30 times a second: one member per send, never
/// the whole state).
#[derive(Clone, Debug, PartialEq)]
pub enum PadTestPart {
    Flag(&'static str, bool),
    Text(&'static str, String),
    Int(&'static str, i32),
    Float(&'static str, f32),
}

impl PadTestState {
    /// Put one member into the state; `false` when the part names no member of its type.
    pub fn apply(&mut self, p: &PadTestPart) -> bool {
        match p {
            PadTestPart::Flag(m, v) => match *m {
                "active" => self.active = *v,
                "show-zones" => self.show_zones = *v,
                _ => return false,
            },
            PadTestPart::Text(m, v) => {
                let v = v.clone();
                match *m {
                    "title" => self.title = v,
                    "family" => self.family = v,
                    "model" => self.model = v,
                    "highlight" => self.highlight = v,
                    _ => return false,
                }
            }
            PadTestPart::Int(m, v) => match *m {
                "buttons" => self.buttons = *v,
                _ => return false,
            },
            PadTestPart::Float(m, v) => match *m {
                "lx" => self.lx = *v,
                "ly" => self.ly = *v,
                "rx" => self.rx = *v,
                "ry" => self.ry = *v,
                "l-mag" => self.l_mag = *v,
                "r-mag" => self.r_mag = *v,
                "lt" => self.lt = *v,
                "rt" => self.rt = *v,
                "dz-l-inner" => self.dz_l_inner = *v,
                "dz-l-outer" => self.dz_l_outer = *v,
                "dz-r-inner" => self.dz_r_inner = *v,
                "dz-r-outer" => self.dz_r_outer = *v,
                "dz-lt" => self.dz_lt = *v,
                "dz-rt" => self.dz_rt = *v,
                "leave" => self.leave = *v,
                _ => return false,
            },
        }
        true
    }
}

/// `Calibration` (1.26): the stick calibration wizard, one field per member, in the order of `api.slint`. The host (NXE)
/// works every value out from the stick it reads; a theme draws the step named by `step`.
#[derive(Clone, PartialEq, Debug)]
pub struct CalibrationState {
    /// "" | "test" | "rotate" | "centre" | "done" | "help"
    pub step: String,
    /// "left" | "right"
    pub stick: String,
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
    pub x: f32,
    pub y: f32,
    /// "" | "good" | "bad"
    pub centre_verdict: String,
    pub range_verdict: String,
    /// per direction of `rim`: reached far enough to count
    pub rim_reached: Vec<bool>,
    /// 1.37: "" | "correction" | "dead-zone" | "zones" | "nothing" | "refused"
    pub written: String,
    pub written_text: String,
}

impl Default for CalibrationState {
    /// The defaults of `api.slint`.
    fn default() -> Self {
        CalibrationState {
            step: String::new(),
            stick: "left".into(),
            heading: String::new(),
            body: String::new(),
            lines: vec![],
            buttons: vec![],
            current: 0,
            hint: String::new(),
            legend: vec![],
            turns: 0,
            turns_total: 6,
            progress: 0.0,
            rim: vec![],
            x: 0.0,
            y: 0.0,
            centre_verdict: String::new(),
            range_verdict: String::new(),
            rim_reached: vec![],
            written: String::new(),
            written_text: String::new(),
        }
    }
}

/// Every member of `Calibration` (20), in the order of `api.slint`.
pub const CALIBRATION_MEMBERS: [&str; 20] = [
    "step",
    "stick",
    "heading",
    "body",
    "lines",
    "buttons",
    "current",
    "hint",
    "legend",
    "turns",
    "turns-total",
    "progress",
    "rim",
    "x",
    "y",
    "centre-verdict",
    "range-verdict",
    "rim-reached",
    "written",
    "written-text",
];

/// `GuidePages` (1.14): a page of rows the guide opens in its own panel.
#[derive(Clone, PartialEq)]
pub struct GuidePagesState {
    /// "" (none) | "order"
    pub sub: String,
    pub items: Vec<GuideRow>,
    pub current: i32,
    pub cell: i32,
    pub pressed: bool,
    pub heading: String,
    pub note: String,
    pub family: String,
}

impl Default for GuidePagesState {
    /// The defaults of `api.slint`.
    fn default() -> Self {
        GuidePagesState {
            sub: String::new(),
            items: vec![],
            current: 0,
            cell: 0,
            pressed: false,
            heading: String::new(),
            note: String::new(),
            family: "xbox".into(),
        }
    }
}

/// The six members of `Channels` that say which group is open (1.8): the channel list, `current` and `front` are not here.
#[derive(Clone, PartialEq, Default)]
pub struct ChannelGroupState {
    /// the open group: "" (none) or its id
    pub group: String,
    pub group_label: String,
    pub group_detail: String,
    /// the entries of the open group, as channels
    pub sub: Vec<Channel>,
    pub sub_current: i32,
    /// the words of a group with nothing in it
    pub sub_empty: Channel,
}

/// The members of `Forms` that carry the facts panel and the cursor (1.14).
#[derive(Clone, PartialEq)]
pub struct FormsFactsState {
    pub facts_title: String,
    pub facts: Vec<FormFact>,
    pub facts_foot: String,
    /// the page the cursor is on ("" none)
    pub cursor_page: String,
    /// -1: none
    pub cursor_row: i32,
    /// `Forms.current` (E3-5b.2c.2b): the form that is shown, put last
    pub current: crate::mirror::Form,
}

impl Default for FormsFactsState {
    /// The defaults of `api.slint`.
    fn default() -> Self {
        FormsFactsState {
            current: crate::mirror::Form::default(),
            facts_title: String::new(),
            facts: vec![],
            facts_foot: String::new(),
            cursor_page: String::new(),
            cursor_row: -1,
        }
    }
}

/// `Profile` (1.8, 1.21, 1.22, 1.41): the members a host writes. The three lines (`games-line`, `last-line`,
/// `first-fact-line`) are not here: [`push_profile`] says them from `facts`, as the Hub does.
#[derive(Clone, Default, PartialEq)]
pub struct ProfileState {
    pub name: String,
    pub initial: String,
    pub picture: Image,
    pub has_picture: bool,
    pub facts: Vec<Field>,
    pub last: Game,
    pub has_last: bool,
    /// the fact in turn (empty text = none)
    pub fact: Field,
    pub fact_several: bool,
    /// 1.41: `fact` as words that stand alone
    pub fact_line: String,
    /// 1.41: the lines of a small card about the user
    pub card: Vec<Field>,
    pub says: String,
    pub bars: Vec<Field>,
    pub rows: Vec<ActionItem>,
}

/// `Creations` (1.8).
#[derive(Clone, Default, PartialEq)]
pub struct CreationsState {
    pub list: Vec<AvatarPreset>,
    pub in_own: i32,
    pub shelf: Channel,
}

/// One member of `Attract` (E3-5a): the clock and the seconds change every tick, so a host sends them alone.
#[derive(Clone)]
pub enum AttractPart {
    Active(bool),
    Mode(String),
    Item(Box<GameDetail>),
    ClockText(String),
    ElapsedS(i32),
    // 1.61
    Lower(Box<AttractLayer>),
    Upper(Box<AttractLayer>),
    LowerFrame(Image),
    UpperFrame(Image),
    UpperShown(bool),
    BlendMs(i32),
    Covered(bool),
    NameShown(bool),
    NameMs(i32),
    ClockShown(bool),
    ShadeShown(bool),
    KeysShown(bool),
    Swapped(bool),
    Light(f32),
    DriftX(f32),
    DriftY(f32),
    DriftMs(i32),
}

impl AttractState {
    /// Take one member into the state.
    pub fn apply(&mut self, p: &AttractPart) {
        match p {
            AttractPart::Active(v) => self.active = *v,
            AttractPart::Mode(v) => self.mode = v.clone(),
            AttractPart::Item(v) => self.item = (**v).clone(),
            AttractPart::ClockText(v) => self.clock_text = v.clone(),
            AttractPart::ElapsedS(v) => self.elapsed_s = *v,
            AttractPart::Lower(v) => self.lower = (**v).clone(),
            AttractPart::Upper(v) => self.upper = (**v).clone(),
            AttractPart::LowerFrame(v) => self.lower_frame = v.clone(),
            AttractPart::UpperFrame(v) => self.upper_frame = v.clone(),
            AttractPart::UpperShown(v) => self.upper_shown = *v,
            AttractPart::BlendMs(v) => self.blend_ms = *v,
            AttractPart::Covered(v) => self.covered = *v,
            AttractPart::NameShown(v) => self.name_shown = *v,
            AttractPart::NameMs(v) => self.name_ms = *v,
            AttractPart::ClockShown(v) => self.clock_shown = *v,
            AttractPart::ShadeShown(v) => self.shade_shown = *v,
            AttractPart::KeysShown(v) => self.keys_shown = *v,
            AttractPart::Swapped(v) => self.swapped = *v,
            AttractPart::Light(v) => self.light = *v,
            AttractPart::DriftX(v) => self.drift_x = *v,
            AttractPart::DriftY(v) => self.drift_y = *v,
            AttractPart::DriftMs(v) => self.drift_ms = *v,
        }
    }
}

/// Every member of `Music` a host writes (callbacks left out): the 24 the Hub pushes (the state's 21 and the three words
/// `volume-text`, `empty-text` and `byline`).
pub const MUSIC_MEMBERS: &[&str] = &[
    "there",
    "playing",
    "volume-text",
    "empty-text",
    "song",
    "title",
    "artist",
    "album",
    "byline",
    "has-cover",
    "cover",
    "at",
    "full",
    "part",
    "shuffled",
    "again",
    "has-volume",
    "volume",
    "lists-available",
    "busy",
    "opened",
    "items",
    "game-music",
    "game-key",
];

/// One member of `Music` (E3-5a): the position (`at`, `part`) moves every second and a song change writes sixteen
/// members, so a host sends them one at a time.
#[derive(Clone)]
pub enum MusicPart {
    Flag(&'static str, bool),
    Text(&'static str, String),
    Int(&'static str, i32),
    Float(&'static str, f32),
    Cover(Image),
    Items(Vec<MusicItem>),
}

impl MusicState {
    /// Take one member into the state. The three words (`volume-text`, `empty-text`, `byline`) are not state: the Hub says
    /// them from the members they are made of, a host that says them itself sends them as they are. `false`: no such member
    /// in the state.
    pub fn apply(&mut self, p: &MusicPart) -> bool {
        match p {
            MusicPart::Flag(m, v) => match *m {
                "there" => self.there = *v,
                "playing" => self.playing = *v,
                "song" => self.song = *v,
                "has-cover" => self.has_cover = *v,
                "shuffled" => self.shuffle = *v,
                "has-volume" => self.has_volume = *v,
                "lists-available" => self.lists_available = *v,
                "busy" => self.busy = *v,
                "game-music" => self.game_music = *v,
                _ => return false,
            },
            MusicPart::Text(m, v) => match *m {
                "title" => self.title = v.clone(),
                "artist" => self.artist = v.clone(),
                "album" => self.album = v.clone(),
                "at" => self.at = v.clone(),
                "full" => self.full = v.clone(),
                "opened" => self.opened = v.clone(),
                "game-key" => self.game_key = v.clone(),
                // the words made from the members above
                "volume-text" | "empty-text" | "byline" => {}
                _ => return false,
            },
            MusicPart::Int(m, v) => match *m {
                "again" => self.again = *v,
                _ => return false,
            },
            MusicPart::Float(m, v) => match *m {
                "part" => self.part = *v,
                "volume" => self.volume = *v,
                _ => return false,
            },
            MusicPart::Cover(v) => self.cover = v.clone(),
            MusicPart::Items(v) => self.items = v.clone(),
        }
        true
    }
}

/// What a host that has the NXE-only services hands over. Each call is the whole state of one global (group).
pub trait Services {
    fn pads(&self) -> PadsState;
    fn modes(&self) -> ModesState;
    fn intros(&self) -> IntrosState;
    fn intro(&self) -> IntroState;
    fn avatar_pages(&self) -> AvatarPagesState;
    fn frames(&self) -> FramesState;
    /// 1.23
    fn shaders(&self) -> ShadersState;
    /// 1.30: the download queue
    fn downloads(&self) -> DownloadsState;
    /// 1.40: the Mods menu of a game (a default body, as `mod_list`)
    fn mods_menu(&self) -> ModsMenuState {
        ModsMenuState::default()
    }
    /// 1.38: the mods of a game (a default body: a host that has none keeps the empty state)
    fn mod_list(&self) -> ModListState {
        ModListState::default()
    }
    /// 1.34: the captures of the Share tab (a default body: a host that has none keeps the empty state)
    fn captures(&self) -> CapturesState {
        CapturesState::default()
    }
    /// 1.49: `Gallery.latest`, the newest captures (a default body: a host that has none keeps the empty list)
    fn gallery_latest(&self) -> Vec<CaptureItem> {
        vec![]
    }
    /// 1.42: the Captures page (a default body: a host that has none keeps the empty state)
    fn gallery(&self) -> GalleryState {
        GalleryState::default()
    }
    /// 1.60: Steam's friends (a default body: a host that has none keeps the empty state)
    fn friends(&self) -> FriendsState {
        FriendsState::default()
    }
    /// 1.64: the page "updates" (a default body: a host that has none keeps the empty state)
    fn updates(&self) -> UpdatesState {
        UpdatesState::default()
    }
    /// 1.54: the page "saves" (a default body: a host that has none keeps the empty state)
    fn backups(&self) -> BackupsState {
        BackupsState::default()
    }
    /// 1.31: Nexus Mods
    fn nexus(&self) -> NexusState;
    fn pad_test(&self) -> PadTestState;
    /// 1.26
    fn calibration(&self) -> CalibrationState;
    fn guide_pages(&self) -> GuidePagesState;
    fn channel_group(&self) -> ChannelGroupState;
    fn forms_facts(&self) -> FormsFactsState;
    /// E3-5a: `Attract`, `Music`, `Online`, `Saves`, `Profile` and `Creations`. The Hub does not hand these over: it
    /// pushes its own `ApiState` values (which call the same `push_*` below). Which source wins is decided in E3-5f.
    fn attract(&self) -> AttractState;
    fn music(&self) -> MusicState;
    fn online(&self) -> OnlineState;
    fn saves(&self) -> SavesState;
    fn profile(&self) -> ProfileState;
    fn creations(&self) -> CreationsState;
    /// E3-5b.1: the members of `Library` that `front` does not carry
    fn library_page(&self) -> LibraryPageState;
    /// E3-5b.1: `Scenery`
    fn scenery(&self) -> SceneryState;
    /// E3-5b.1: `WideCovers`
    fn wide(&self) -> WideState;
    /// E3-5b.1: `LogoEditor`
    fn logo_editor(&self) -> LogoView;
    /// E3-5b.1: `Artwork`
    fn artwork(&self) -> ArtworkState;
    /// E3-5b.1: `Video`
    fn video(&self) -> VideoState;
    /// E3-5b.1: `Picker`
    fn picker(&self) -> PickerState;
    /// E3-5b.1: the members of `Search` Live puts
    fn search_page(&self) -> SearchPageState;
    /// E3-5b.1: `GamePage.empty-note` and `fresh`
    fn game_page_words(&self) -> GamePageWords;
    /// E3-5b.1: `Decks.items` and `revision`
    fn decks(&self) -> DecksState;
    /// E3-5b.1: the members of `Params` Live puts
    fn params_page(&self) -> ParamsPageState;
    /// E3-5b.2b: the members of `Nav` Live puts (the Hub works from `NavState::view()` and does not hand these over)
    fn nav_words(&self) -> NavWords;
    /// E3-5b.2b: the members of `Lco` Live puts (the Hub works out `scale` itself)
    fn lco_words(&self) -> LcoWords;
    /// E3-5b.2b part 2: the members of `Motion` Live puts (the Hub works from its own tokens)
    fn motion_words(&self) -> MotionWords;
    /// E3-5b.2b part 2: the members of `System` Live puts
    fn system_words(&self) -> SystemWords;
    /// E3-5b.2b part 2: `Session.splash`, `primary`, `running` and `has-running`
    fn session_words(&self) -> SessionWords;
    /// E3-5b.2b part 2: `Dialog.open` and `spec`
    fn dialog_words(&self) -> DialogWords;
    /// E3-5b.2b part 2: `Toasts.items`
    fn toasts_words(&self) -> ToastsWords;
    /// E3-5b.2b part 3: the members of `Input` Live puts
    fn input_words(&self) -> InputWords;
    /// E3-5b.2b part 3: the members of `Themes` Live puts
    fn themes_words(&self) -> ThemesWords;
    /// E3-5b.2b part 3: `Tokens` as the active theme's toml keys, in the order Live put them
    fn tokens_state(&self) -> TokensState;
    /// E3-5b.2c part 1: the members of `Actions` Live puts (the Hub's `actions.rs` sends its own)
    fn actions_words(&self) -> ActionsWords;
    /// E3-5b.2c part 1: the eight members of `GuideMenu`
    fn guide_menu_words(&self) -> GuideMenuWords;
    /// E3-5b.2c part 1: the members of `TextEntry` Live puts
    fn text_entry_words(&self) -> TextEntryWords;
    /// E3-5b.2c part 1: `Achievements.empty-text` and `summary`
    fn achievements_words(&self) -> AchievementsWords;
    /// E3-5b.2c part 1: `Extensions.empty-text`
    fn extensions_words(&self) -> ExtensionsWords;
    /// E3-5b.2c part 2: the twelve members of `Avatar` Live puts through the avatar host (not the pages' `cards`)
    fn avatar_words(&self) -> AvatarWords;
    /// E3-5b.2c part 2c: `Channels.list`, `current` and `start` (the Hub's `fill.rs` sends its own; the group members are
    /// [`Services::channel_group`])
    fn channels_words(&self) -> ChannelsWords;
}

/// The Hub's services: none. Every member is set, to its default.
pub struct NoServices;

impl Services for NoServices {
    fn pads(&self) -> PadsState {
        PadsState::default()
    }
    fn modes(&self) -> ModesState {
        ModesState::default()
    }
    fn intros(&self) -> IntrosState {
        IntrosState::default()
    }
    fn intro(&self) -> IntroState {
        IntroState::default()
    }
    fn avatar_pages(&self) -> AvatarPagesState {
        AvatarPagesState::default()
    }
    fn shaders(&self) -> ShadersState {
        ShadersState::default()
    }
    fn downloads(&self) -> DownloadsState {
        DownloadsState::default()
    }
    fn nexus(&self) -> NexusState {
        NexusState::default()
    }
    fn frames(&self) -> FramesState {
        FramesState::default()
    }
    fn pad_test(&self) -> PadTestState {
        PadTestState::default()
    }
    fn calibration(&self) -> CalibrationState {
        CalibrationState::default()
    }
    fn guide_pages(&self) -> GuidePagesState {
        GuidePagesState::default()
    }
    fn channel_group(&self) -> ChannelGroupState {
        ChannelGroupState::default()
    }
    fn forms_facts(&self) -> FormsFactsState {
        FormsFactsState::default()
    }
    fn attract(&self) -> AttractState {
        AttractState::default()
    }
    fn music(&self) -> MusicState {
        MusicState::default()
    }
    fn online(&self) -> OnlineState {
        OnlineState::default()
    }
    fn saves(&self) -> SavesState {
        SavesState::default()
    }
    fn profile(&self) -> ProfileState {
        ProfileState::default()
    }
    fn creations(&self) -> CreationsState {
        CreationsState::default()
    }
    fn library_page(&self) -> LibraryPageState {
        LibraryPageState::default()
    }
    fn scenery(&self) -> SceneryState {
        SceneryState::default()
    }
    fn wide(&self) -> WideState {
        WideState::default()
    }
    fn logo_editor(&self) -> LogoView {
        LogoView::default()
    }
    fn artwork(&self) -> ArtworkState {
        ArtworkState::default()
    }
    fn video(&self) -> VideoState {
        VideoState::default()
    }
    fn picker(&self) -> PickerState {
        PickerState::default()
    }
    fn search_page(&self) -> SearchPageState {
        SearchPageState::default()
    }
    fn game_page_words(&self) -> GamePageWords {
        GamePageWords::default()
    }
    fn decks(&self) -> DecksState {
        DecksState::default()
    }
    fn params_page(&self) -> ParamsPageState {
        ParamsPageState::default()
    }
    fn nav_words(&self) -> NavWords {
        NavWords::default()
    }
    fn lco_words(&self) -> LcoWords {
        LcoWords::default()
    }
    fn motion_words(&self) -> MotionWords {
        MotionWords::default()
    }
    fn system_words(&self) -> SystemWords {
        SystemWords::default()
    }
    fn session_words(&self) -> SessionWords {
        SessionWords::default()
    }
    fn dialog_words(&self) -> DialogWords {
        DialogWords::default()
    }
    fn toasts_words(&self) -> ToastsWords {
        ToastsWords::default()
    }
    fn input_words(&self) -> InputWords {
        InputWords::default()
    }
    fn themes_words(&self) -> ThemesWords {
        ThemesWords::default()
    }
    fn tokens_state(&self) -> TokensState {
        TokensState::default()
    }
    fn actions_words(&self) -> ActionsWords {
        ActionsWords::default()
    }
    fn guide_menu_words(&self) -> GuideMenuWords {
        GuideMenuWords::default()
    }
    fn text_entry_words(&self) -> TextEntryWords {
        TextEntryWords::default()
    }
    fn achievements_words(&self) -> AchievementsWords {
        AchievementsWords::default()
    }
    fn extensions_words(&self) -> ExtensionsWords {
        ExtensionsWords::default()
    }
    fn avatar_words(&self) -> AvatarWords {
        AvatarWords::default()
    }
    fn channels_words(&self) -> ChannelsWords {
        ChannelsWords::default()
    }
}

/// All 21 members of `PadTest`.
pub fn push_pad_test(h: &mut ApiHost, p: &PadTestState) {
    h.set("PadTest", "active", &p.active);
    h.set("PadTest", "title", &p.title);
    h.set("PadTest", "family", &p.family);
    h.set("PadTest", "model", &p.model);
    h.set("PadTest", "buttons", &p.buttons);
    h.set("PadTest", "lx", &p.lx);
    h.set("PadTest", "ly", &p.ly);
    h.set("PadTest", "rx", &p.rx);
    h.set("PadTest", "ry", &p.ry);
    h.set("PadTest", "l-mag", &p.l_mag);
    h.set("PadTest", "r-mag", &p.r_mag);
    h.set("PadTest", "lt", &p.lt);
    h.set("PadTest", "rt", &p.rt);
    h.set("PadTest", "show-zones", &p.show_zones);
    h.set("PadTest", "dz-l-inner", &p.dz_l_inner);
    h.set("PadTest", "dz-l-outer", &p.dz_l_outer);
    h.set("PadTest", "dz-r-inner", &p.dz_r_inner);
    h.set("PadTest", "dz-r-outer", &p.dz_r_outer);
    h.set("PadTest", "dz-lt", &p.dz_lt);
    h.set("PadTest", "dz-rt", &p.dz_rt);
    h.set("PadTest", "leave", &p.leave);
    h.set("PadTest", "highlight", &p.highlight);
}

/// ONE member of `PadTest` (the hot path).
pub fn push_pad_test_part(h: &mut ApiHost, p: &PadTestPart) {
    match p {
        PadTestPart::Flag(m, v) => h.set("PadTest", m, v),
        PadTestPart::Text(m, v) => h.set("PadTest", m, v),
        PadTestPart::Int(m, v) => h.set("PadTest", m, v),
        PadTestPart::Float(m, v) => h.set("PadTest", m, v),
    }
}

/// All 20 members of `Calibration` (1.26, 1.37). The host sends the whole state many times a second while a step measures: the
/// set of an unchanged member costs a compare and nothing else.
pub fn push_calibration(h: &mut ApiHost, c: &CalibrationState) {
    h.set("Calibration", "step", &c.step);
    h.set("Calibration", "stick", &c.stick);
    h.set("Calibration", "heading", &c.heading);
    h.set("Calibration", "body", &c.body);
    h.set_list("Calibration", "lines", &c.lines);
    h.set_list("Calibration", "buttons", &c.buttons);
    h.set("Calibration", "current", &c.current);
    h.set("Calibration", "hint", &c.hint);
    h.set_list("Calibration", "legend", &c.legend);
    h.set("Calibration", "turns", &c.turns);
    h.set("Calibration", "turns-total", &c.turns_total);
    h.set("Calibration", "progress", &c.progress);
    h.set_list("Calibration", "rim", &c.rim);
    h.set("Calibration", "x", &c.x);
    h.set("Calibration", "y", &c.y);
    h.set("Calibration", "centre-verdict", &c.centre_verdict);
    h.set("Calibration", "range-verdict", &c.range_verdict);
    h.set_list("Calibration", "rim-reached", &c.rim_reached);
    h.set("Calibration", "written", &c.written);
    h.set("Calibration", "written-text", &c.written_text);
}

/// All 38 members of `Nexus` (1.31).
pub fn push_nexus(h: &mut ApiHost, d: &NexusState) {
    h.set("Nexus", "available", &d.available);
    h.set("Nexus", "state", &d.state);
    h.set("Nexus", "state-text", &d.state_text);
    h.set("Nexus", "page", &d.page);
    h.set("Nexus", "title", &d.title);
    h.set("Nexus", "subtitle", &d.subtitle);
    h.set("Nexus", "account-line", &d.account_line);
    h.set("Nexus", "signed-in", &d.signed_in);
    h.set("Nexus", "premium", &d.premium);
    h.set("Nexus", "game-domain", &d.game_domain);
    h.set("Nexus", "game-name", &d.game_name);
    h.set_list("Nexus", "tabs", &d.tabs);
    h.set("Nexus", "tab", &d.tab);
    h.set("Nexus", "query", &d.query);
    h.set("Nexus", "sort-text", &d.sort_text);
    h.set_list("Nexus", "mods", &d.mods);
    h.set("Nexus", "cursor", &d.cursor);
    h.set("Nexus", "position-text", &d.position_text);
    h.set("Nexus", "count-text", &d.count_text);
    h.set("Nexus", "loading-more", &d.loading_more);
    h.set("Nexus", "empty-text", &d.empty_text);
    h.set("Nexus", "mod", &d.mod_item);
    h.set("Nexus", "mod-art", &d.mod_art);
    h.set("Nexus", "mod-has-art", &d.mod_has_art);
    h.set("Nexus", "mod-text", &d.mod_text);
    h.set_list("Nexus", "mod-facts", &d.mod_facts);
    h.set("Nexus", "mod-tags", &d.mod_tags);
    h.set("Nexus", "mod-note", &d.mod_note);
    h.set_list("Nexus", "files", &d.files);
    h.set("Nexus", "file-cursor", &d.file_cursor);
    h.set("Nexus", "file-position-text", &d.file_position_text);
    h.set("Nexus", "files-note", &d.files_note);
    h.set("Nexus", "act-text", &d.act_text);
    h.set("Nexus", "x-text", &d.x_text);
    h.set("Nexus", "y-text", &d.y_text);
    h.set("Nexus", "start-text", &d.start_text);
    h.set("Nexus", "adult-text", &d.adult_text);
    h.set("Nexus", "key-text", &d.key_text);
    h.set("Nexus", "endorse-text", &d.endorse_text);
}

/// `Gallery.latest` (1.49): alone, because it stays when the page and all its own members are gone.
pub fn push_gallery_latest(h: &mut ApiHost, l: &[CaptureItem]) {
    h.set_list_fresh("Gallery", "latest", l);
}

/// The 34 members of `Gallery` that are the page's (1.42, 1.46, 1.49).
pub fn push_gallery(h: &mut ApiHost, g: &GalleryState) {
    h.set_list_fresh("Gallery", "items", &g.items);
    h.set("Gallery", "count", &g.count);
    h.set("Gallery", "count-text", &g.count_text);
    h.set("Gallery", "empty-text", &g.empty_text);
    h.set("Gallery", "columns", &g.columns);
    h.set("Gallery", "rows", &g.rows);
    h.set("Gallery", "cursor", &g.cursor);
    h.set("Gallery", "page", &g.page);
    h.set("Gallery", "pages", &g.pages);
    h.set("Gallery", "page-text", &g.page_text);
    h.set_list("Gallery", "kinds", &g.kinds);
    h.set("Gallery", "kind", &g.kind);
    h.set("Gallery", "game-text", &g.game_text);
    h.set("Gallery", "preview-id", &g.preview_id);
    h.set("Gallery", "preview-state", &g.preview_state);
    h.set("Gallery", "preview-image", &g.preview_image);
    h.set("Gallery", "preview-has-image", &g.preview_has_image);
    h.set("Gallery", "preview-progress", &g.preview_progress);
    h.set("Gallery", "preview-time-text", &g.preview_time_text);
    h.set("Gallery", "preview-note", &g.preview_note);
    h.set("Gallery", "preview-at-start", &g.preview_at_start);
    h.set("Gallery", "preview-at-end", &g.preview_at_end);
    h.set_list_fresh("Gallery", "preview-hints", &g.preview_hints);
    h.set("Gallery", "menu-open", &g.menu_open);
    h.set("Gallery", "menu-title", &g.menu_title);
    h.set_list_fresh("Gallery", "menu", &g.menu);
    // 1.46; the state last: a theme that watches it finds the others there
    h.set("Gallery", "trim-strip", &g.trim.strip);
    h.set("Gallery", "trim-has-strip", &g.trim.has_strip);
    h.set("Gallery", "trim-from", &g.trim.from);
    h.set("Gallery", "trim-to", &g.trim.to);
    h.set("Gallery", "trim-start-text", &g.trim.start_text);
    h.set("Gallery", "trim-title", &g.trim.title);
    h.set("Gallery", "trim-end-text", &g.trim.end_text);
    h.set("Gallery", "trim-state", &g.trim.state);
}

/// All 13 members of `Updates` (1.64).
pub fn push_updates(h: &mut ApiHost, u: &UpdatesState) {
    h.set("Updates", "state", &u.state);
    h.set("Updates", "title", &u.title);
    h.set_list("Updates", "lines", &u.lines);
    h.set("Updates", "tone", &u.tone);
    h.set("Updates", "progress", &u.progress);
    h.set_list("Updates", "rows", &u.rows);
    h.set("Updates", "buttons", &u.buttons);
    h.set("Updates", "news-title", &u.news_title);
    h.set("Updates", "news-side", &u.news_side);
    h.set_list("Updates", "news", &u.news);
    h.set("Updates", "news-empty", &u.news_empty);
    // last: a theme that watches them finds the rows and the news there
    h.set("Updates", "reading", &u.reading);
    h.set("Updates", "cursor", &u.cursor);
}

/// All 35 members of `Friends` (1.60, the last five 1.63).
pub fn push_friends(h: &mut ApiHost, f: &FriendsState) {
    h.set("Friends", "available", &f.available);
    h.set("Friends", "state", &f.state);
    h.set("Friends", "state-text", &f.state_text);
    h.set("Friends", "state-action", &f.state_action);
    h.set("Friends", "me", &f.me);
    h.set("Friends", "online", &f.online);
    h.set("Friends", "online-text", &f.online_text);
    h.set("Friends", "unread", &f.unread);
    h.set("Friends", "requests", &f.requests);
    h.set_list("Friends", "tabs", &f.tabs);
    h.set_list("Friends", "tab-notes", &f.tab_notes);
    h.set_list("Friends", "tab-kinds", &f.tab_kinds);
    h.set("Friends", "tab", &f.tab);
    h.set_list_fresh("Friends", "items", &f.items);
    h.set("Friends", "cursor", &f.cursor);
    h.set("Friends", "columns", &f.columns);
    h.set("Friends", "position-text", &f.position_text);
    h.set("Friends", "empty-text", &f.empty_text);
    h.set("Friends", "chat", &f.chat);
    h.set_list_fresh("Friends", "lines", &f.lines);
    h.set("Friends", "chat-state", &f.chat_state);
    h.set("Friends", "chat-empty", &f.chat_empty);
    h.set("Friends", "chat-more", &f.chat_more);
    h.set("Friends", "chat-note", &f.chat_note);
    h.set("Friends", "chat-scroll", &f.chat_scroll);
    h.set("Friends", "draft", &f.draft);
    h.set("Friends", "write-text", &f.write_text);
    h.set_list_fresh("Friends", "hints", &f.hints);
    h.set("Friends", "ask-title", &f.ask_title);
    h.set("Friends", "ask-text", &f.ask_text);
    h.set_list_fresh("Friends", "ask-rows", &f.ask_rows);
    h.set("Friends", "ask-cursor", &f.ask_cursor);
    // last: a theme that watches them finds all of the page there
    h.set("Friends", "asking", &f.asking);
    h.set("Friends", "chat-open", &f.chat_open);
    h.set("Friends", "place", &f.place);
}

/// All 45 members of `Backups` (1.54).
pub fn push_backups(h: &mut ApiHost, b: &BackupsState) {
    h.set("Backups", "available", &b.available);
    h.set("Backups", "state", &b.state);
    h.set("Backups", "line", &b.line);
    h.set("Backups", "tab", &b.tab);
    h.set_list("Backups", "tabs", &b.tabs);
    h.set("Backups", "ring", &b.ring);
    h.set("Backups", "ring-text", &b.ring_text);
    h.set("Backups", "ring-note", &b.ring_note);
    h.set("Backups", "verdict", &b.verdict);
    h.set("Backups", "verdict-tone", &b.verdict_tone);
    h.set_list_fresh("Backups", "verdict-lines", &b.verdict_lines);
    h.set_list_fresh("Backups", "facts", &b.facts);
    h.set_list_fresh("Backups", "days", &b.days);
    h.set("Backups", "days-head", &b.days_head);
    h.set("Backups", "days-side", &b.days_side);
    h.set_list_fresh("Backups", "parts", &b.parts);
    h.set("Backups", "parts-head", &b.parts_head);
    h.set("Backups", "parts-side", &b.parts_side);
    h.set("Backups", "note", &b.note);
    h.set_list_fresh("Backups", "rows", &b.rows);
    h.set("Backups", "cursor", &b.cursor);
    h.set("Backups", "position-text", &b.position_text);
    h.set("Backups", "empty-text", &b.empty_text);
    h.set("Backups", "progress", &b.progress);
    h.set("Backups", "progress-text", &b.progress_text);
    h.set("Backups", "has-detail", &b.has_detail);
    h.set("Backups", "detail-name", &b.detail_name);
    h.set("Backups", "detail-art", &b.detail_art);
    h.set("Backups", "detail-has-art", &b.detail_has_art);
    h.set("Backups", "detail-initial", &b.detail_initial);
    h.set("Backups", "detail-tile-generated", &b.detail_tile_generated);
    h.set_list_fresh("Backups", "detail-lines", &b.detail_lines);
    h.set("Backups", "detail-verdict", &b.detail_verdict);
    h.set("Backups", "detail-tone", &b.detail_tone);
    h.set_list_fresh("Backups", "detail-facts", &b.detail_facts);
    h.set_list_fresh("Backups", "detail-copies", &b.detail_copies);
    h.set("Backups", "detail-text", &b.detail_text);
    h.set_list_fresh("Backups", "copies", &b.copies);
    h.set("Backups", "copy-cursor", &b.copy_cursor);
    h.set("Backups", "copies-empty-text", &b.copies_empty_text);
    h.set_list_fresh("Backups", "copy-facts", &b.copy_facts);
    h.set("Backups", "shot", &b.shot);
    h.set("Backups", "has-shot", &b.has_shot);
    h.set("Backups", "shot-text", &b.shot_text);
    // last: a theme that watches it finds all of the page there
    h.set("Backups", "game-open", &b.game_open);
}

/// All 25 members of `Captures` (1.34, 1.46, 1.49).
pub fn push_captures(h: &mut ApiHost, c: &CapturesState) {
    h.set_list_fresh("Captures", "items", &c.items);
    h.set("Captures", "count", &c.count);
    h.set("Captures", "empty-text", &c.empty_text);
    h.set("Captures", "cursor", &c.cursor);
    h.set("Captures", "preview-id", &c.preview_id);
    h.set("Captures", "preview-state", &c.preview_state);
    h.set("Captures", "preview-image", &c.preview_image);
    h.set("Captures", "preview-has-image", &c.preview_has_image);
    h.set("Captures", "preview-progress", &c.preview_progress);
    h.set("Captures", "preview-time-text", &c.preview_time_text);
    h.set("Captures", "preview-note", &c.preview_note);
    h.set("Captures", "preview-at-start", &c.preview_at_start);
    h.set("Captures", "preview-at-end", &c.preview_at_end);
    h.set_list_fresh("Captures", "preview-hints", &c.preview_hints);
    h.set("Captures", "menu-open", &c.menu_open);
    h.set("Captures", "menu-title", &c.menu_title);
    h.set_list_fresh("Captures", "menu", &c.menu);
    // 1.46; the state last: a theme that watches it finds the others there
    h.set("Captures", "trim-strip", &c.trim.strip);
    h.set("Captures", "trim-has-strip", &c.trim.has_strip);
    h.set("Captures", "trim-from", &c.trim.from);
    h.set("Captures", "trim-to", &c.trim.to);
    h.set("Captures", "trim-start-text", &c.trim.start_text);
    h.set("Captures", "trim-title", &c.trim.title);
    h.set("Captures", "trim-end-text", &c.trim.end_text);
    h.set("Captures", "trim-state", &c.trim.state);
}

/// All 20 members of `Downloads` (1.30).
pub fn push_downloads(h: &mut ApiHost, d: &DownloadsState) {
    h.set("Downloads", "available", &d.available);
    h.set("Downloads", "state", &d.state);
    h.set("Downloads", "state-text", &d.state_text);
    h.set("Downloads", "engine-line", &d.engine_line);
    h.set_list("Downloads", "items", &d.items);
    h.set("Downloads", "cursor", &d.cursor);
    h.set("Downloads", "position-text", &d.position_text);
    h.set("Downloads", "empty-text", &d.empty_text);
    h.set("Downloads", "summary-line", &d.summary_line);
    h.set("Downloads", "total-progress", &d.total_progress);
    h.set("Downloads", "act-text", &d.act_text);
    h.set("Downloads", "pause-text", &d.pause_text);
    h.set("Downloads", "remove-text", &d.remove_text);
    h.set("Downloads", "paused-all", &d.paused_all);
    h.set("Downloads", "all-text", &d.all_text);
    h.set("Downloads", "simultaneous", &d.simultaneous);
    h.set("Downloads", "simultaneous-text", &d.simultaneous_text);
    h.set("Downloads", "speed-limit", &d.speed_limit);
    h.set("Downloads", "speed-limit-text", &d.speed_limit_text);
    h.set("Downloads", "folder-text", &d.folder_text);
}

/// All 29 members of `ModsMenu`.
pub fn push_mods_menu(h: &mut ApiHost, d: &ModsMenuState) {
    h.set("ModsMenu", "tabbed", &d.tabbed);
    h.set_list("ModsMenu", "tabs", &d.tabs);
    h.set("ModsMenu", "tab", &d.tab);
    h.set_list("ModsMenu", "sub-tabs", &d.sub_tabs);
    h.set("ModsMenu", "sub-tab", &d.sub_tab);
    h.set("ModsMenu", "title", &d.title);
    h.set("ModsMenu", "locked", &d.locked);
    h.set("ModsMenu", "state", &d.state);
    h.set("ModsMenu", "state-text", &d.state_text);
    h.set("ModsMenu", "count-text", &d.count_text);
    h.set_list("ModsMenu", "items", &d.items);
    h.set("ModsMenu", "cursor", &d.cursor);
    h.set("ModsMenu", "position-text", &d.position_text);
    h.set("ModsMenu", "head", &d.head);
    h.set_list("ModsMenu", "facts", &d.facts);
    h.set("ModsMenu", "note", &d.note);
    h.set("ModsMenu", "foot", &d.foot);
    h.set("ModsMenu", "progress", &d.progress);
    h.set("ModsMenu", "percent-text", &d.percent_text);
    h.set("ModsMenu", "left-text", &d.left_text);
    h.set("ModsMenu", "right-text", &d.right_text);
    h.set("ModsMenu", "notice", &d.notice);
    h.set("ModsMenu", "busy", &d.busy);
    h.set("ModsMenu", "busy-text", &d.busy_text);
    h.set("ModsMenu", "busy-progress", &d.busy_progress);
    h.set("ModsMenu", "act-text", &d.act_text);
    h.set("ModsMenu", "x-text", &d.x_text);
    h.set("ModsMenu", "y-text", &d.y_text);
    h.set("ModsMenu", "start-text", &d.start_text);
}

/// All 16 members of `ModList`.
pub fn push_mod_list(h: &mut ApiHost, d: &ModListState) {
    h.set("ModList", "state", &d.state);
    h.set("ModList", "state-text", &d.state_text);
    h.set("ModList", "title", &d.title);
    h.set("ModList", "summary-line", &d.summary_line);
    h.set("ModList", "notice", &d.notice);
    h.set_list("ModList", "items", &d.items);
    h.set("ModList", "cursor", &d.cursor);
    h.set("ModList", "position-text", &d.position_text);
    h.set("ModList", "moving", &d.moving);
    h.set("ModList", "busy", &d.busy);
    h.set("ModList", "busy-text", &d.busy_text);
    h.set("ModList", "progress", &d.progress);
    h.set("ModList", "act-text", &d.act_text);
    h.set("ModList", "move-text", &d.move_text);
    h.set("ModList", "more-text", &d.more_text);
    h.set("ModList", "add-text", &d.add_text);
}

/// All 8 members of `GuidePages`.
pub fn push_guide_pages(h: &mut ApiHost, g: &GuidePagesState) {
    h.set("GuidePages", "sub", &g.sub);
    h.set_list("GuidePages", "items", &g.items);
    h.set("GuidePages", "current", &g.current);
    h.set("GuidePages", "cell", &g.cell);
    h.set("GuidePages", "pressed", &g.pressed);
    h.set("GuidePages", "heading", &g.heading);
    h.set("GuidePages", "note", &g.note);
    h.set("GuidePages", "family", &g.family);
}

/// The six group members of `Channels`.
pub fn push_channel_group(h: &mut ApiHost, c: &ChannelGroupState) {
    h.set("Channels", "group", &c.group);
    h.set("Channels", "group-label", &c.group_label);
    h.set("Channels", "group-detail", &c.group_detail);
    h.set_list("Channels", "sub", &c.sub);
    h.set("Channels", "sub-current", &c.sub_current);
    h.set("Channels", "sub-empty", &c.sub_empty);
}

/// The five facts and cursor members of `Forms` (the row first: the page key is what the theme watches).
pub fn push_forms_facts(h: &mut ApiHost, f: &FormsFactsState) {
    push_forms_facts_only(h, f);
    // after the page key, as `form_current` of Live puts them
    h.set_form(&f.current);
}

/// The facts and cursor members without `Forms.current` (the console fills `current` itself, `push_all` must not
/// put the default form over it).
fn push_forms_facts_only(h: &mut ApiHost, f: &FormsFactsState) {
    h.set("Forms", "facts-title", &f.facts_title);
    h.set_list("Forms", "facts", &f.facts);
    h.set("Forms", "facts-foot", &f.facts_foot);
    h.set("Forms", "cursor-row", &f.cursor_row);
    // the page key first: the theme watches it
    h.set("Forms", "cursor-page", &f.cursor_page);
}

/// Write every group of `s` into the host.
pub fn push_all(h: &mut ApiHost, s: &dyn Services) {
    push_pad_test(h, &s.pad_test());
    push_calibration(h, &s.calibration());
    push_guide_pages(h, &s.guide_pages());
    push_channel_group(h, &s.channel_group());
    // not `Forms.current`: the Hub fills it from its own form before this runs
    push_forms_facts_only(h, &s.forms_facts());
    push_pads(h, &s.pads());
    push_modes(h, &s.modes());
    push_intros(h, &s.intros());
    push_intro(h, &s.intro());
    push_avatar_pages(h, &s.avatar_pages());
    push_frames(h, &s.frames());
    push_shaders(h, &s.shaders());
    push_downloads(h, &s.downloads());
    push_mod_list(h, &s.mod_list());
    push_mods_menu(h, &s.mods_menu());
    push_captures(h, &s.captures());
    push_gallery(h, &s.gallery());
    push_gallery_latest(h, &s.gallery_latest());
    push_nexus(h, &s.nexus());
    push_backups(h, &s.backups());
    push_friends(h, &s.friends());
    push_updates(h, &s.updates());
}

/// All 52 members of `Frames`.
pub fn push_frames(h: &mut ApiHost, f: &FramesState) {
    h.set("Frames", "available", &f.available);
    h.set("Frames", "title", &f.title);
    h.set("Frames", "subtitle", &f.subtitle);
    h.set_list("Frames", "sessions", &f.sessions);
    h.set_list("Frames", "games", &f.games);
    h.set("Frames", "selected", &f.selected);
    h.set("Frames", "loading", &f.loading);
    h.set("Frames", "note", &f.note);
    h.set("Frames", "heading", &f.heading);
    h.set("Frames", "detail", &f.detail);
    h.set_list("Frames", "tiles", &f.tiles);
    h.set("Frames", "vrr-shown", &f.vrr_shown);
    h.set("Frames", "vrr-label", &f.vrr_label);
    h.set("Frames", "vrr-rate", &f.vrr_rate);
    h.set("Frames", "vrr-unit", &f.vrr_unit);
    h.set("Frames", "vrr-swing", &f.vrr_swing);
    h.set("Frames", "vrr-verdict", &f.vrr_verdict);
    h.set("Frames", "vrr-level", &f.vrr_level);
    h.set("Frames", "vrr-scale-shown", &f.vrr_scale_shown);
    h.set("Frames", "vrr-low", &f.vrr_low);
    h.set("Frames", "vrr-high", &f.vrr_high);
    h.set("Frames", "vrr-at", &f.vrr_at);
    h.set("Frames", "vrr-scale-low", &f.vrr_scale_low);
    h.set("Frames", "vrr-scale-high", &f.vrr_scale_high);
    h.set("Frames", "vrr-headline", &f.vrr_headline);
    h.set("Frames", "vrr-explanation", &f.vrr_explanation);
    h.set("Frames", "vrr-detail", &f.vrr_detail);
    h.set("Frames", "vrr-source", &f.vrr_source);
    h.set("Frames", "chart-title", &f.chart_title);
    h.set("Frames", "chart-frames", &f.chart_frames);
    h.set("Frames", "chart-area", &f.chart_area);
    h.set("Frames", "chart-display", &f.chart_display);
    h.set_list("Frames", "chart-legend", &f.chart_legend);
    h.set_list("Frames", "chart-y", &f.chart_y);
    h.set_list("Frames", "chart-x", &f.chart_x);
    h.set("Frames", "histogram-title", &f.histogram_title);
    h.set_list("Frames", "histogram", &f.histogram);
    h.set_list("Frames", "histogram-x", &f.histogram_x);
    h.set_list("Frames", "warnings", &f.warnings);
    h.set("Frames", "comparing", &f.comparing);
    h.set("Frames", "compare-title", &f.compare_title);
    h.set_list("Frames", "compare-heads", &f.compare_heads);
    h.set_list("Frames", "compare", &f.compare);
    h.set_list("Frames", "compare-paths", &f.compare_paths);
    h.set("Frames", "hero", &f.hero);
    h.set("Frames", "has-hero", &f.has_hero);
    h.set("Frames", "verdict", &f.verdict);
    h.set("Frames", "verdict-level", &f.verdict_level);
    h.set_list("Frames", "meta", &f.meta);
    h.set("Frames", "empty-text", &f.empty_text);
    h.set("Frames", "open-game", &f.open_game);
    h.set("Frames", "cursor-row", &f.cursor_row);
}

/// All 54 members of `Shaders` (1.23) and the 45 of its game page (1.28).
pub fn push_shaders(h: &mut ApiHost, m: &ShadersState) {
    h.set("Shaders", "available", &m.available);
    h.set("Shaders", "state", &m.state);
    h.set("Shaders", "state-text", &m.state_text);
    h.set("Shaders", "gpu-line", &m.gpu_line);
    h.set("Shaders", "tab", &m.tab);
    h.set("Shaders", "cursor", &m.cursor);
    h.set("Shaders", "position-text", &m.position_text);
    h.set("Shaders", "empty-text", &m.empty_text);
    h.set("Shaders", "has-detail", &m.has_detail);
    h.set("Shaders", "detail-name", &m.detail_name);
    h.set("Shaders", "detail-art", &m.detail_art);
    h.set("Shaders", "detail-has-art", &m.detail_has_art);
    h.set("Shaders", "detail-initial", &m.detail_initial);
    h.set("Shaders", "detail-tile-generated", &m.detail_tile_generated);
    h.set("Shaders", "detail-text", &m.detail_text);
    h.set("Shaders", "detail-note", &m.detail_note);
    h.set("Shaders", "can-play", &m.can_play);
    h.set("Shaders", "play-text", &m.play_text);
    h.set("Shaders", "compile-text", &m.compile_text);
    h.set("Shaders", "has-now", &m.has_now);
    h.set("Shaders", "now-head", &m.now_head);
    h.set("Shaders", "now-count", &m.now_count);
    h.set("Shaders", "now-name", &m.now_name);
    h.set("Shaders", "now-art", &m.now_art);
    h.set("Shaders", "now-has-art", &m.now_has_art);
    h.set("Shaders", "now-initial", &m.now_initial);
    h.set("Shaders", "now-tile-generated", &m.now_tile_generated);
    h.set("Shaders", "now-progress", &m.now_progress);
    h.set("Shaders", "now-percent-text", &m.now_percent_text);
    h.set("Shaders", "now-left-text", &m.now_left_text);
    h.set("Shaders", "now-note", &m.now_note);
    h.set("Shaders", "paused", &m.paused);
    h.set("Shaders", "waiting-head", &m.waiting_head);
    h.set("Shaders", "waiting-count", &m.waiting_count);
    h.set("Shaders", "done-head", &m.done_head);
    h.set("Shaders", "done-count", &m.done_count);
    h.set("Shaders", "queue-note", &m.queue_note);
    h.set("Shaders", "queue-empty-text", &m.queue_empty_text);
    h.set("Shaders", "move-text", &m.move_text);
    h.set("Shaders", "pause-text", &m.pause_text);
    h.set("Shaders", "remove-text", &m.remove_text);
    h.set("Shaders", "version-line", &m.version_line);
    h.set("Shaders", "blade-line", &m.blade_line);
    h.set("Shaders", "blade-progress", &m.blade_progress);
    h.set("Shaders", "blade-alert", &m.blade_alert);
    h.set("Shaders", "blade-count", &m.blade_count);
    h.set("Shaders", "blade-detail", &m.blade_detail);
    h.set_list_fresh("Shaders", "tabs", &m.tabs);
    h.set_list_fresh("Shaders", "rows", &m.rows);
    h.set_list_fresh("Shaders", "detail-lines", &m.detail_lines);
    h.set_list_fresh("Shaders", "detail-chips", &m.detail_chips);
    h.set_list_fresh("Shaders", "detail-cards", &m.detail_cards);
    h.set_list_fresh("Shaders", "detail-switches", &m.detail_switches);
    h.set_list_fresh("Shaders", "now-cards", &m.now_cards);
    h.set_list_fresh("Shaders", "waiting", &m.waiting);
    h.set_list_fresh("Shaders", "done", &m.done);
    h.set_list_fresh("Shaders", "settings", &m.settings);
    // 1.28: the game page
    h.set("Shaders", "game-open", &m.game_open);
    h.set("Shaders", "game-tab", &m.game_tab);
    h.set("Shaders", "game-cursor", &m.game_cursor);
    h.set("Shaders", "game-verdict", &m.game_verdict);
    h.set("Shaders", "game-verdict-tone", &m.game_verdict_tone);
    h.set("Shaders", "game-progress", &m.game_progress);
    h.set("Shaders", "game-ring", &m.game_ring);
    h.set("Shaders", "game-ring-text", &m.game_ring_text);
    h.set("Shaders", "game-ring-note", &m.game_ring_note);
    h.set("Shaders", "game-play-head", &m.game_play_head);
    h.set("Shaders", "game-play-side", &m.game_play_side);
    h.set("Shaders", "game-play-text", &m.game_play_text);
    h.set("Shaders", "game-note", &m.game_note);
    h.set("Shaders", "game-actions-head", &m.game_actions_head);
    h.set("Shaders", "game-help", &m.game_help);
    h.set("Shaders", "game-facts-head", &m.game_facts_head);
    h.set("Shaders", "game-last-head", &m.game_last_head);
    h.set("Shaders", "game-last-side", &m.game_last_side);
    h.set("Shaders", "game-last-text", &m.game_last_text);
    h.set("Shaders", "game-chart", &m.game_chart);
    h.set("Shaders", "game-chart-area", &m.game_chart_area);
    h.set("Shaders", "game-chart-note", &m.game_chart_note);
    h.set("Shaders", "game-sessions-head", &m.game_sessions_head);
    h.set("Shaders", "game-sessions-side", &m.game_sessions_side);
    h.set("Shaders", "game-session", &m.game_session);
    h.set("Shaders", "game-settings-head", &m.game_settings_head);
    h.set("Shaders", "game-settings-note", &m.game_settings_note);
    h.set("Shaders", "game-settings-title", &m.game_settings_title);
    h.set("Shaders", "game-settings-text", &m.game_settings_text);
    h.set("Shaders", "game-record-head", &m.game_record_head);
    h.set(
        "Shaders",
        "game-last-compile-head",
        &m.game_last_compile_head,
    );
    h.set(
        "Shaders",
        "game-last-compile-text",
        &m.game_last_compile_text,
    );
    h.set_list_fresh("Shaders", "game-tabs", &m.game_tabs);
    h.set_list_fresh("Shaders", "game-cards", &m.game_cards);
    h.set_list_fresh("Shaders", "game-play-segments", &m.game_play_segments);
    h.set_list_fresh("Shaders", "game-actions", &m.game_actions);
    h.set_list_fresh("Shaders", "game-facts", &m.game_facts);
    h.set_list_fresh("Shaders", "game-chart-x", &m.game_chart_x);
    h.set_list_fresh("Shaders", "game-chart-y", &m.game_chart_y);
    h.set_list_fresh("Shaders", "game-chart-marks", &m.game_chart_marks);
    h.set_list_fresh("Shaders", "game-chart-keys", &m.game_chart_keys);
    h.set_list_fresh("Shaders", "game-last-cards", &m.game_last_cards);
    h.set_list_fresh("Shaders", "game-sessions", &m.game_sessions);
    h.set_list_fresh("Shaders", "game-settings", &m.game_settings);
    h.set_list_fresh("Shaders", "game-record-facts", &m.game_record_facts);
}

/// ONE member of `Frames` (the hot path: a burst of N members is N sends, not N whole states).
pub fn push_frames_part(h: &mut ApiHost, p: &FramesPart) {
    match p {
        FramesPart::Flag(m, v) => h.set("Frames", m, v),
        FramesPart::Text(m, v) => h.set("Frames", m, v),
        FramesPart::Int(m, v) => h.set("Frames", m, v),
        FramesPart::Float(m, v) => h.set("Frames", m, v),
        FramesPart::Picture(v) => h.set("Frames", "hero", v),
        FramesPart::Sessions(v) => h.set_list("Frames", "sessions", v),
        FramesPart::Games(v) => h.set_list("Frames", "games", v),
        FramesPart::Tiles(v) => h.set_list("Frames", "tiles", v),
        FramesPart::Ticks(m, v) => h.set_list("Frames", m, v),
        FramesPart::Words(m, v) => h.set_list("Frames", m, v),
        FramesPart::Bars(v) => h.set_list("Frames", "histogram", v),
        FramesPart::Compare(v) => h.set_list("Frames", "compare", v),
    }
}

pub fn push_pads(h: &mut ApiHost, p: &PadsState) {
    h.set("Pads", "managed", &p.managed);
    h.set("Pads", "busy", &p.busy);
    h.set_list("Pads", "items", &p.items);
}

pub fn push_modes(h: &mut ApiHost, m: &ModesState) {
    h.set("Modes", "available", &m.available);
    h.set("Modes", "game-key", &m.game_key);
    h.set("Modes", "state", &m.state);
    h.set("Modes", "message", &m.message);
    h.set_list("Modes", "modes", &m.modes);
    h.set("Modes", "suggested-name", &m.suggested_name);
    h.set("Modes", "can-put-back", &m.can_put_back);
}

pub fn push_intros(h: &mut ApiHost, i: &IntrosState) {
    h.set("Intros", "available", &i.available);
    h.set("Intros", "section", &i.section);
    h.set_list("Intros", "items", &i.items);
    h.set("Intros", "note", &i.note);
    h.set("Intros", "loading", &i.loading);
    h.set("Intros", "busy", &i.busy);
}

pub fn push_intro(h: &mut ApiHost, i: &IntroState) {
    h.set("Intro", "active", &i.active);
    h.set("Intro", "ready", &i.ready);
    h.set("Intro", "frame", &i.frame);
    h.set("Intro", "aspect", &i.aspect);
}

pub fn push_avatar_pages(h: &mut ApiHost, a: &AvatarPagesState) {
    push_avatar_cards(h, &a.cards);
    push_avatar_edit(h, &a.edit_cards, a.edit_start);
}

/// `Avatar.cards`: the row of the figures page.
pub fn push_avatar_cards(h: &mut ApiHost, cards: &[AvatarCard]) {
    h.set_list("Avatar", "cards", cards);
}

/// `Avatar.edit-cards` and `edit-start`: the cards of the avatar editor.
pub fn push_avatar_edit(h: &mut ApiHost, cards: &[AvatarEditCard], start: i32) {
    h.set_list("Avatar", "edit-cards", cards);
    h.set("Avatar", "edit-start", &start);
}

/// All 22 members of `Attract` (E3-5a: the first five; 1.61: the two layers and what is seen of the words).
pub fn push_attract(h: &mut ApiHost, t: &AttractState) {
    h.set("Attract", "active", &t.active);
    h.set("Attract", "mode", &t.mode);
    h.set("Attract", "item", &t.item);
    h.set("Attract", "clock-text", &t.clock_text);
    h.set("Attract", "elapsed-s", &t.elapsed_s);
    h.set("Attract", "lower", &t.lower);
    h.set("Attract", "upper", &t.upper);
    h.set("Attract", "lower-frame", &t.lower_frame);
    h.set("Attract", "upper-frame", &t.upper_frame);
    h.set("Attract", "upper-shown", &t.upper_shown);
    h.set("Attract", "blend-ms", &t.blend_ms);
    h.set("Attract", "covered", &t.covered);
    h.set("Attract", "name-shown", &t.name_shown);
    h.set("Attract", "name-ms", &t.name_ms);
    h.set("Attract", "clock-shown", &t.clock_shown);
    h.set("Attract", "shade-shown", &t.shade_shown);
    h.set("Attract", "keys-shown", &t.keys_shown);
    h.set("Attract", "swapped", &t.swapped);
    h.set("Attract", "light", &t.light);
    h.set("Attract", "drift-x", &t.drift_x);
    h.set("Attract", "drift-y", &t.drift_y);
    h.set("Attract", "drift-ms", &t.drift_ms);
}

/// One member of `Attract`.
pub fn push_attract_part(h: &mut ApiHost, p: &AttractPart) {
    match p {
        AttractPart::Active(v) => h.set("Attract", "active", v),
        AttractPart::Mode(v) => h.set("Attract", "mode", v),
        AttractPart::Item(v) => h.set("Attract", "item", &**v),
        AttractPart::ClockText(v) => h.set("Attract", "clock-text", v),
        AttractPart::ElapsedS(v) => h.set("Attract", "elapsed-s", v),
        AttractPart::Lower(v) => h.set("Attract", "lower", &**v),
        AttractPart::Upper(v) => h.set("Attract", "upper", &**v),
        AttractPart::LowerFrame(v) => h.set("Attract", "lower-frame", v),
        AttractPart::UpperFrame(v) => h.set("Attract", "upper-frame", v),
        AttractPart::UpperShown(v) => h.set("Attract", "upper-shown", v),
        AttractPart::BlendMs(v) => h.set("Attract", "blend-ms", v),
        AttractPart::Covered(v) => h.set("Attract", "covered", v),
        AttractPart::NameShown(v) => h.set("Attract", "name-shown", v),
        AttractPart::NameMs(v) => h.set("Attract", "name-ms", v),
        AttractPart::ClockShown(v) => h.set("Attract", "clock-shown", v),
        AttractPart::ShadeShown(v) => h.set("Attract", "shade-shown", v),
        AttractPart::KeysShown(v) => h.set("Attract", "keys-shown", v),
        AttractPart::Swapped(v) => h.set("Attract", "swapped", v),
        AttractPart::Light(v) => h.set("Attract", "light", v),
        AttractPart::DriftX(v) => h.set("Attract", "drift-x", v),
        AttractPart::DriftY(v) => h.set("Attract", "drift-y", v),
        AttractPart::DriftMs(v) => h.set("Attract", "drift-ms", v),
    }
}

/// All 11 members of `Online` (E3-5a; the Hub's push, in its order).
pub fn push_online(h: &mut ApiHost, o: &OnlineState) {
    h.set("Online", "available", &o.available);
    h.set("Online", "allowed", &o.allowed);
    h.set("Online", "trailers", &o.trailers);
    h.set("Online", "busy", &o.busy);
    h.set("Online", "game-key", &o.game_key);
    h.set("Online", "players", &o.players);
    h.set("Online", "players-text", &o.players_text);
    h.set_list("Online", "news", &o.news);
    h.set("Online", "shot", &o.shot);
    h.set("Online", "has-shot", &o.has_shot);
    h.set("Online", "shot-index", &o.shot_index);
}

/// All 9 members of `Saves` (E3-5a; the Hub's push, in its order).
pub fn push_saves(h: &mut ApiHost, s: &SavesState) {
    h.set("Saves", "available", &s.available);
    h.set("Saves", "enabled", &s.enabled);
    h.set("Saves", "after-play", &s.after_play);
    h.set("Saves", "game-key", &s.game_key);
    h.set("Saves", "title", &s.title);
    h.set("Saves", "state", &s.state);
    h.set("Saves", "message", &s.message);
    h.set("Saves", "busy", &s.busy);
    h.set_list("Saves", "backups", &s.backups);
}

/// All 24 members of `Music` the Hub pushes (E3-5a; in its order), the words `volume-text`, `empty-text` and `byline`
/// said from the members they are made of.
pub fn push_music(h: &mut ApiHost, m: &MusicState) {
    h.set("Music", "there", &m.there);
    h.set("Music", "playing", &m.playing);
    // 1.21: the words that go with the volume and with the lists (the same helpers as the live host)
    h.set(
        "Music",
        "volume-text",
        &lco_core::ui_words::music_volume_text(m.volume),
    );
    h.set(
        "Music",
        "empty-text",
        &lco_core::ui_words::music_empty_text(m.lists_available),
    );
    h.set("Music", "song", &m.song);
    h.set("Music", "title", &m.title);
    h.set("Music", "artist", &m.artist);
    h.set("Music", "album", &m.album);
    h.set(
        "Music",
        "byline",
        &lco_core::ui_words::music_byline(&m.artist, &m.album),
    );
    h.set("Music", "has-cover", &m.has_cover);
    h.set("Music", "cover", &m.cover);
    h.set("Music", "at", &m.at);
    h.set("Music", "full", &m.full);
    h.set("Music", "part", &m.part);
    h.set("Music", "shuffled", &m.shuffle);
    h.set("Music", "again", &m.again);
    h.set("Music", "has-volume", &m.has_volume);
    h.set("Music", "volume", &m.volume);
    h.set("Music", "lists-available", &m.lists_available);
    h.set("Music", "busy", &m.busy);
    h.set("Music", "opened", &m.opened);
    h.set_list("Music", "items", &m.items);
    h.set("Music", "game-music", &m.game_music);
    h.set("Music", "game-key", &m.game_key);
}

/// One member of `Music`, as it is (the words are the sender's, see [`MusicState::apply`]).
pub fn push_music_part(h: &mut ApiHost, p: &MusicPart) {
    match p {
        MusicPart::Flag(m, v) => h.set("Music", m, v),
        MusicPart::Text(m, v) => h.set("Music", m, v),
        MusicPart::Int(m, v) => h.set("Music", m, v),
        MusicPart::Float(m, v) => h.set("Music", m, v),
        MusicPart::Cover(v) => h.set("Music", "cover", v),
        MusicPart::Items(v) => h.set_list("Music", "items", v),
    }
}

/// All 17 members of `Profile` (E3-5a; the Hub's push, in its order), the three lines said from `facts`. The guide's
/// tab names (`GuideMenu.tabs`) are not set here (E3-5f.1): Live's `guide_menu()` owns them under Live, and the Hub's
/// `push_figures` sets them after this call.
pub fn push_profile(h: &mut ApiHost, p: &ProfileState) {
    // the two lines of the profile panel, said from the same facts as the live host
    let said: Vec<(&str, &str, &str)> = p
        .facts
        .iter()
        .map(|x| (x.key.as_str(), x.text.as_str(), x.state.as_str()))
        .collect();
    let (games_line, last_line) = lco_core::ui_words::profile_lines(&said);
    h.set("Profile", "games-line", &games_line);
    h.set("Profile", "last-line", &last_line);
    // 1.22: the first fact as one line (the profile facts of hub_figures)
    h.set(
        "Profile",
        "first-fact-line",
        &lco_core::ui_words::profile_fact_line(
            p.facts.first().map(|x| (x.label.as_str(), x.text.as_str())),
        ),
    );
    h.set("Profile", "name", &p.name);
    h.set("Profile", "initial", &p.initial);
    h.set("Profile", "picture", &p.picture);
    h.set("Profile", "has-picture", &p.has_picture);
    h.set_list("Profile", "facts", &p.facts);
    h.set("Profile", "last", &p.last);
    h.set("Profile", "has-last", &p.has_last);
    h.set("Profile", "fact", &p.fact);
    h.set("Profile", "fact-several", &p.fact_several);
    h.set("Profile", "fact-line", &p.fact_line);
    h.set_list("Profile", "card", &p.card);
    h.set("Profile", "says", &p.says);
    h.set_list("Profile", "bars", &p.bars);
    h.set_list("Profile", "rows", &p.rows);
}

/// One word of `Profile` that a host says itself (`games-line`, `last-line`, `first-fact-line`), as it is.
pub fn push_profile_word(h: &mut ApiHost, member: &str, text: &str) {
    h.set("Profile", member, &text.to_string());
}

/// All 3 members of `Creations` (E3-5a; the Hub's push, in its order).
pub fn push_creations(h: &mut ApiHost, c: &CreationsState) {
    h.set_list("Creations", "list", &c.list);
    h.set("Creations", "in-own", &c.in_own);
    h.set("Creations", "shelf", &c.shelf);
}

#[cfg(test)]
#[path = "services_tests.rs"]
mod tests;
