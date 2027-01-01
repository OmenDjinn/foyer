//! The menu family of the typed host (End 3, E3-5b.2c part 1): `Actions`, `GuideMenu`, `TextEntry`, `Achievements` and
//! `Extensions`, the globals Live puts member by member (the leftovers of `Picker` and `GamePage` are in
//! [`crate::page_family`]).
//!
//! Same shape as [`crate::shell_family`] (the shared `family!` macro). Every list member (but `GuideMenu.cards`, which changes
//! while it is shown and which no theme had before 1.49) is sent `fresh`: the NXE theme copies
//! the rows when a layer is on top (`root.rows = Actions.pause`, the tall menus' `items`) and watches them with `changed`
//! (`player-rows`, `n-sug`, `rows-now`), which a model patched in place never fires.
//!
//! Members Live never puts keep their defaults and are not here: `Actions.menu-state`, `TextEntry.placeholder`, `secret`,
//! `caps`, `multiline`, and every member of `Achievements` and `Extensions` but the words. `Actions.pause` is
//! here (Live never puts it today, but the theme watches it, so a put of it must go out `fresh`).
//!
//! The Hub keeps its own `actions.rs`/`textentry.rs` pushes (unchanged).
//!
//! Pure logic, no Slint types.

use super::host::ApiHost;
use super::mirror::{ActionItem, Choice, GuideCard, OskKey, OskRow};

// ---- Actions

/// The members of `Actions` Live puts (`menu-state` is not Live's).
#[derive(Clone, PartialEq, Debug)]
pub struct ActionsWords {
    /// `Actions.game` (the play and options rows of the game in front: put on every pad step, the host skips equal rows)
    pub game: Vec<ActionItem>,
    /// `Actions.menu`
    pub menu: Vec<ActionItem>,
    /// `Actions.menu-title`
    pub menu_title: String,
    /// `Actions.menu-subtitle`
    pub menu_subtitle: String,
    /// `Actions.menu-depth`
    pub menu_depth: i32,
    /// `Actions.menu-target-kind`
    pub menu_target_kind: String,
    /// `Actions.menu-target-id`
    pub menu_target_id: String,
    /// `Actions.main`
    pub main: Vec<ActionItem>,
    /// `Actions.power`
    pub power: Vec<ActionItem>,
    /// `Actions.pause`
    pub pause: Vec<ActionItem>,
}

impl Default for ActionsWords {
    fn default() -> Self {
        ActionsWords {
            game: vec![],
            menu: vec![],
            menu_title: String::new(),
            menu_subtitle: String::new(),
            menu_depth: 0,
            menu_target_kind: "none".into(),
            menu_target_id: String::new(),
            main: vec![],
            power: vec![],
            pause: vec![],
        }
    }
}

family!(ActionsWords, ActionsPart, push_actions_part, push_actions_words, ACTIONS_MEMBERS, "Actions";
    Game(Vec<ActionItem>) fresh game "game",
    Menu(Vec<ActionItem>) fresh menu "menu",
    MenuTitle(String) set menu_title "menu-title",
    MenuSubtitle(String) set menu_subtitle "menu-subtitle",
    MenuDepth(i32) set menu_depth "menu-depth",
    MenuTargetKind(String) set menu_target_kind "menu-target-kind",
    MenuTargetId(String) set menu_target_id "menu-target-id",
    Main(Vec<ActionItem>) fresh main "main",
    Power(Vec<ActionItem>) fresh power "power",
    Pause(Vec<ActionItem>) fresh pause "pause",
);

// ---- GuideMenu

/// The members of `GuideMenu`, all put through one helper of Live.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct GuideMenuWords {
    /// `GuideMenu.player`
    pub player: Vec<ActionItem>,
    /// `GuideMenu.controllers`
    pub controllers: Vec<ActionItem>,
    /// `GuideMenu.system`
    pub system: Vec<ActionItem>,
    /// `GuideMenu.tabs`
    pub tabs: Vec<String>,
    /// `GuideMenu.empty`
    pub empty: Vec<String>,
    /// `GuideMenu.quick-head`
    pub quick_head: String,
    /// `GuideMenu.shelves`
    pub shelves: Vec<ActionItem>,
    /// `GuideMenu.shelf-empty`
    pub shelf_empty: Vec<String>,
    /// `GuideMenu.share` (1.25)
    pub share: Vec<ActionItem>,
    /// `GuideMenu.share-name` (1.25)
    pub share_name: String,
    /// `GuideMenu.all-tabs` (1.25)
    pub all_tabs: Vec<String>,
    /// `GuideMenu.tab-list` (1.27)
    pub tab_list: Vec<String>,
    /// `GuideMenu.tab-kinds` (1.27)
    pub tab_kinds: Vec<String>,
    /// `GuideMenu.tab-empty` (1.27)
    pub tab_empty: Vec<String>,
    /// `GuideMenu.tab-start` (1.29)
    pub tab_start: i32,
    /// `GuideMenu.share-open` (1.34)
    pub share_open: bool,
    /// `GuideMenu.share-options` (1.34)
    pub share_options: Vec<ActionItem>,
    /// `GuideMenu.menu-id` (1.39)
    pub menu_id: String,
    /// `GuideMenu.menu-items` (1.39)
    pub menu_items: Vec<ActionItem>,
    /// `GuideMenu.cards` (1.49)
    pub cards: Vec<GuideCard>,
    /// `GuideMenu.foot` (1.53)
    pub foot: GuideCard,
}

family!(GuideMenuWords, GuideMenuPart, push_guide_menu_part, push_guide_menu_words, GUIDE_MENU_MEMBERS, "GuideMenu";
    Player(Vec<ActionItem>) fresh player "player",
    Controllers(Vec<ActionItem>) fresh controllers "controllers",
    System(Vec<ActionItem>) fresh system "system",
    Tabs(Vec<String>) fresh tabs "tabs",
    Empty(Vec<String>) fresh empty "empty",
    QuickHead(String) set quick_head "quick-head",
    Shelves(Vec<ActionItem>) fresh shelves "shelves",
    ShelfEmpty(Vec<String>) fresh shelf_empty "shelf-empty",
    Share(Vec<ActionItem>) fresh share "share",
    ShareName(String) set share_name "share-name",
    AllTabs(Vec<String>) fresh all_tabs "all-tabs",
    TabList(Vec<String>) fresh tab_list "tab-list",
    TabKinds(Vec<String>) fresh tab_kinds "tab-kinds",
    TabEmpty(Vec<String>) fresh tab_empty "tab-empty",
    TabStart(i32) set tab_start "tab-start",
    ShareOpen(bool) set share_open "share-open",
    ShareOptions(Vec<ActionItem>) fresh share_options "share-options",
    MenuId(String) set menu_id "menu-id",
    MenuItems(Vec<ActionItem>) fresh menu_items "menu-items",
    Cards(Vec<GuideCard>) keyed cards "cards",
    Foot(GuideCard) set foot "foot",
);

// ---- TextEntry

/// The members of `TextEntry` Live puts (`placeholder`, `secret`, `caps` and `multiline` stay at their defaults).
#[derive(Clone, PartialEq, Debug)]
pub struct TextEntryWords {
    /// `TextEntry.active`
    pub active: bool,
    /// `TextEntry.owner`
    pub owner: String,
    /// `TextEntry.title`
    pub title: String,
    /// `TextEntry.value`
    pub value: String,
    /// `TextEntry.layout`
    pub layout: String,
    /// `TextEntry.cursor`
    pub cursor: i32,
    /// `TextEntry.before-cursor`
    pub before_cursor: String,
    /// `TextEntry.max-length`
    pub max_length: i32,
    /// `TextEntry.shift`
    pub shift: bool,
    /// `TextEntry.page`
    pub page: String,
    /// `TextEntry.keys`
    pub keys: Vec<OskRow>,
    /// `TextEntry.error`
    pub error: String,
    /// `TextEntry.suggestions`
    pub suggestions: Vec<Choice>,
    /// `TextEntry.hint`
    pub hint: String,
    /// `TextEntry.pad-grid`
    pub pad_grid: Vec<OskRow>,
    /// `TextEntry.side-keys`
    pub side_keys: Vec<OskKey>,
    /// `TextEntry.type-grid` (1.49)
    pub type_grid: Vec<OskRow>,
    /// `TextEntry.done-label` (1.19): "Send" for a message to a friend
    pub done_label: String,
}

impl Default for TextEntryWords {
    fn default() -> Self {
        TextEntryWords {
            active: false,
            owner: String::new(),
            title: String::new(),
            value: String::new(),
            layout: "text".into(),
            cursor: 0,
            before_cursor: String::new(),
            max_length: 0,
            shift: false,
            page: "alpha".into(),
            keys: vec![],
            error: String::new(),
            suggestions: vec![],
            hint: String::new(),
            pad_grid: vec![],
            side_keys: vec![],
            type_grid: vec![],
            done_label: String::new(),
        }
    }
}

family!(TextEntryWords, TextEntryPart, push_text_entry_part, push_text_entry_words, TEXT_ENTRY_MEMBERS, "TextEntry";
    Active(bool) set active "active",
    Owner(String) set owner "owner",
    Title(String) set title "title",
    Value(String) set value "value",
    Layout(String) set layout "layout",
    Cursor(i32) set cursor "cursor",
    BeforeCursor(String) set before_cursor "before-cursor",
    MaxLength(i32) set max_length "max-length",
    Shift(bool) set shift "shift",
    Page(String) set page "page",
    Keys(Vec<OskRow>) fresh keys "keys",
    Error(String) set error "error",
    Suggestions(Vec<Choice>) fresh suggestions "suggestions",
    Hint(String) set hint "hint",
    PadGrid(Vec<OskRow>) fresh pad_grid "pad-grid",
    SideKeys(Vec<OskKey>) fresh side_keys "side-keys",
    TypeGrid(Vec<OskRow>) fresh type_grid "type-grid",
    DoneLabel(String) set done_label "done-label",
);

// ---- Achievements, Extensions

/// The two members of `Achievements` Live puts (the rest is the Hub's or not put at all).
#[derive(Clone, PartialEq, Debug, Default)]
pub struct AchievementsWords {
    /// `Achievements.empty-text`
    pub empty_text: String,
    /// `Achievements.summary`
    pub summary: String,
}

family!(AchievementsWords, AchievementsPart, push_achievements_part, push_achievements_words, ACHIEVEMENTS_MEMBERS, "Achievements";
    EmptyText(String) set empty_text "empty-text",
    Summary(String) set summary "summary",
);

/// The members of `Extensions` Live puts (`consent` is the console's own dialog, not a theme's).
#[derive(Clone, PartialEq, Debug)]
pub struct ExtensionsWords {
    /// `Extensions.empty-text`
    pub empty_text: String,
    /// `Extensions.installed` (with the words of the rows worked out: [`crate::fill::worded_extension`])
    pub installed: Vec<crate::mirror::ExtensionInfo>,
    /// `Extensions.last-error`
    pub last_error: String,
    /// `Extensions.host-state`
    pub host_state: String,
    /// `Extensions.host-note`
    pub host_note: String,
    /// `Extensions.tabs` (1.62)
    pub tabs: Vec<String>,
    /// `Extensions.tab` (1.62)
    pub tab: i32,
    /// `Extensions.shown` (1.62; worded like `installed`)
    pub shown: Vec<crate::mirror::ExtensionInfo>,
}

impl Default for ExtensionsWords {
    fn default() -> Self {
        ExtensionsWords {
            empty_text: String::new(),
            installed: vec![],
            last_error: String::new(),
            host_state: "on".into(),
            host_note: String::new(),
            tabs: vec![],
            tab: 0,
            shown: vec![],
        }
    }
}

family!(ExtensionsWords, ExtensionsPart, push_extensions_part, push_extensions_words, EXTENSIONS_MEMBERS, "Extensions";
    EmptyText(String) set empty_text "empty-text",
    Installed(Vec<crate::mirror::ExtensionInfo>) fresh installed "installed",
    LastError(String) set last_error "last-error",
    HostState(String) set host_state "host-state",
    HostNote(String) set host_note "host-note",
    Tabs(Vec<String>) fresh tabs "tabs",
    Tab(i32) set tab "tab",
    Shown(Vec<crate::mirror::ExtensionInfo>) fresh shown "shown",
);

// ---- Avatar (part 2)

/// The twelve members of `Avatar` Live puts through the avatar host's closure (the cards and the editor's cards are the
/// avatar pages' own state, [`crate::services::AvatarPagesState`]). `tick` is put last on purpose and may change every frame.
#[derive(Clone, PartialEq, Debug)]
pub struct AvatarWords {
    /// `Avatar.available`
    pub available: bool,
    /// `Avatar.live`
    pub live: bool,
    /// `Avatar.tick`
    pub tick: i32,
    /// `Avatar.revision`
    pub revision: i32,
    /// `Avatar.aspect`
    pub aspect: f32,
    /// `Avatar.feet`
    pub feet: f32,
    /// `Avatar.fill`
    pub fill: f32,
    /// `Avatar.source`
    pub source: String,
    /// `Avatar.name`
    pub name: String,
    /// `Avatar.credit`
    pub credit: String,
    /// `Avatar.presets`
    pub presets: Vec<crate::mirror::AvatarPreset>,
    /// `Avatar.own`
    pub own: Vec<crate::mirror::AvatarPreset>,
}

impl Default for AvatarWords {
    fn default() -> Self {
        AvatarWords {
            available: false,
            live: false,
            tick: 0,
            revision: 0,
            aspect: 0.44,
            feet: 0.79,
            fill: 0.68,
            source: "none".into(),
            name: String::new(),
            credit: String::new(),
            presets: vec![],
            own: vec![],
        }
    }
}

// The theme only counts `presets` (`presets.length`) and reads its rows: neither list is copied or watched, so `list` (in place).
family!(AvatarWords, AvatarPart, push_avatar_part, push_avatar_words, AVATAR_MEMBERS, "Avatar";
    Available(bool) set available "available",
    Live(bool) set live "live",
    Tick(i32) set tick "tick",
    Revision(i32) set revision "revision",
    Aspect(f32) set aspect "aspect",
    Feet(f32) set feet "feet",
    Fill(f32) set fill "fill",
    Source(String) set source "source",
    Name(String) set name "name",
    Credit(String) set credit "credit",
    Presets(Vec<crate::mirror::AvatarPreset>) list presets "presets",
    Own(Vec<crate::mirror::AvatarPreset>) list own "own",
);

// ---- Channels (part 2c)

/// The three members of `Channels` Live puts when the channels are built: the rows, the one in front and the start one (the
/// six group members are [`crate::services::ChannelGroupState`]; `sub-current` is one of those, the variable member Live puts
/// as `current` or `sub-current` is told apart by its name).
#[derive(Clone, PartialEq, Debug, Default)]
pub struct ChannelsWords {
    /// `Channels.list`
    pub list: Vec<crate::mirror::Channel>,
    /// `Channels.current`
    pub current: i32,
    /// `Channels.start`
    pub start: i32,
}

// The theme copies `list` into its two row halves and watches `items`/`count` of the row in front (`changed items`), so `fresh`.
// Live edits the rows on screen in place (`at` of a channel, the Spotify tile): the caller then `forget`s `Channels.list`
// (`ApiHost::forget`), so the next put is compared with nothing and goes out.
family!(ChannelsWords, ChannelsPart, push_channels_part, push_channels_words, CHANNELS_MEMBERS, "Channels";
    List(Vec<crate::mirror::Channel>) fresh list "list",
    Current(i32) set current "current",
    Start(i32) set start "start",
);

/// How the host takes `global.member` of the menu family (`set`, `fresh`, ...), `None` for one it does not send (a test checks
/// that every list the theme copies or watches is `fresh`).
#[cfg(test)]
pub(crate) fn member_kind(global: &str, member: &str) -> Option<&'static str> {
    match global {
        "Actions" => ActionsPart::kind_of(member),
        "GuideMenu" => GuideMenuPart::kind_of(member),
        "TextEntry" => TextEntryPart::kind_of(member),
        "Achievements" => AchievementsPart::kind_of(member),
        "Extensions" => ExtensionsPart::kind_of(member),
        "Avatar" => AvatarPart::kind_of(member),
        "Channels" => ChannelsPart::kind_of(member),
        _ => None,
    }
}
