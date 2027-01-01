//! Typed Rust mirrors of every struct exported by `themes/lco/api.slint`. A test
//! (`mirrors_match_api_slint`) parses the .slint file and checks that field names and coarse
//! types agree, so a contract change that is not mirrored fails the build.
//!
//! `Default` follows the contract: empty strings, 0, empty lists, and the sentinel (`-1`) for
//! every field whose api.slint comment says "-1 when unknown" (progress, danger-index, selected,
//! points, playtime-s ...). A struct built with `..Default::default()` therefore never shows a
//! made-up 0% bar or a red first button. `sentinel_defaults_match_api_slint` checks this.

use super::lazy::GameList;
#[cfg(any(test, feature = "test-support"))]
use super::value::Kind;
use super::value::{ToValue, make_struct};
use slint::{Color, Image};
use slint_interpreter::Value;

macro_rules! mirror {
    ($(#[$meta:meta])* $name:ident { $( $f:ident : $t:ty = $sl:literal ),* $(,)? }
        $(; sentinel { $( $sf:ident = $sv:expr ),+ $(,)? })?) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq)]
        pub struct $name { $( #[doc = $sl] pub $f: $t ),* }
        impl Default for $name {
            #[allow(unused_mut)]
            fn default() -> Self {
                let mut s = Self { $( $f: Default::default() ),* };
                $( $( s.$sf = $sv; )+ )?
                s
            }
        }
        // what the contract test (`ALL`) compares with `api.slint`
        #[cfg(any(test, feature = "test-support"))]
        impl $name {
            /// The Slint struct name.
            pub const SLINT: &'static str = stringify!($name);
            /// Slint field names with their types, in declaration order.
            pub const FIELDS: &'static [(&'static str, Kind)] = &[ $( ($sl, <$t as ToValue>::KIND) ),* ];
        }
        impl ToValue for $name {
            #[cfg(any(test, feature = "test-support"))]
            const KIND: Kind = Kind::Struct(stringify!($name));
            fn to_value(&self) -> Value {
                make_struct(vec![ $( ($sl, self.$f.to_value()) ),* ])
            }
        }
    };
}

mirror!(
    /// A generic list entry.
    Choice {
        id: String = "id",
        label: String = "label",
        detail: String = "detail",
        icon: String = "icon",
        checked: bool = "checked",
        enabled: bool = "enabled",
        mixed: bool = "mixed",
        color: Color = "color",
        has_color: bool = "has-color",
        count: i32 = "count",
        has_count: bool = "has-count",
        shown: String = "shown",
        group: String = "group",
        slot: i32 = "slot",
        figure: String = "figure"
    } ; sentinel { slot = -1 }
);
mirror!(
    /// A small status mark.
    Badge { key: String = "key", label: String = "label", icon: String = "icon", kind: String = "kind",
        tone: String = "tone", progress: f32 = "progress", value: String = "value",
        importance: i32 = "importance", scope: String = "scope", color_token: String = "color-token", source: String = "source", description: String = "description" } ; sentinel { progress = -1.0 }
);
mirror!(
    /// A button prompt.
    Hint {
        glyph: String = "glyph",
        label: String = "label",
        enabled: bool = "enabled",
        face: String = "face"
    }
);
mirror!(
    /// A loader message.
    Diagnostic {
        level: String = "level",
        code: String = "code",
        theme_id: String = "theme-id",
        file: String = "file",
        line: i32 = "line",
        column: i32 = "column",
        message: String = "message",
        line_text: String = "line-text"
    }
);
mirror!(
    /// One piece of game metadata.
    Field { key: String = "key", label: String = "label", kind: String = "kind", state: String = "state",
        text: String = "text", num: f32 = "num", progress: f32 = "progress", color: Color = "color",
        has_color: bool = "has-color", icon: String = "icon", group: String = "group", order: i32 = "order",
        source: String = "source", provenance: String = "provenance", stale: bool = "stale",
        overridden: bool = "overridden", url: String = "url", secondary: String = "secondary",
        items: Vec<String> = "items", raw: String = "raw", as_of_s: i32 = "as-of-s", rank: i32 = "rank",
        verdict: String = "verdict", live: bool = "live", badge: String = "badge" } ; sentinel { progress = -1.0, as_of_s = -1 }
);
mirror!(
    /// An image under an open role.
    MediaItem {
        role: String = "role",
        image: Image = "image",
        aspect: f32 = "aspect",
        credit: String = "credit",
        has: bool = "has"
    }
);
mirror!(
    /// Artwork and video of one game.
    MediaSet { tile: Image = "tile", cover: Image = "cover", logo: Image = "logo", hero: Image = "hero",
        hero_blur: Image = "hero-blur", banner: Image = "banner", icon: Image = "icon",
        has_cover: bool = "has-cover", has_logo: bool = "has-logo", has_hero: bool = "has-hero",
        has_banner: bool = "has-banner", has_icon: bool = "has-icon", cover_aspect: f32 = "cover-aspect",
        accent: Color = "accent", has_accent: bool = "has-accent", has_video: bool = "has-video",
        credit: String = "credit", extra: Vec<MediaItem> = "extra",
        has_hero_blur: bool = "has-hero-blur", tile_generated: bool = "tile-generated" }
);
mirror!(
    /// A game row.
    Game { key: String = "key", name: String = "name", sort_name: String = "sort-name", slug: String = "slug",
        runner: String = "runner", runner_label: String = "runner-label", platform: String = "platform",
        store: String = "store", state: String = "state", installed: bool = "installed",
        running: bool = "running", favourite: bool = "favourite", hidden: bool = "hidden",
        is_new: bool = "is-new", playtime_s: i32 = "playtime-s", last_played_s: i32 = "last-played-s",
        playtime_text: String = "playtime-text", last_played_text: String = "last-played-text",
        tile: Image = "tile", cover: Image = "cover", icon: Image = "icon", has_cover: bool = "has-cover",
        has_icon: bool = "has-icon", accent: Color = "accent", has_accent: bool = "has-accent",
        badges: Vec<Badge> = "badges", progress: f32 = "progress", subtitle: String = "subtitle",
        tile_generated: bool = "tile-generated", second_line: String = "second-line",
        hours_text: String = "hours-text", last_text: String = "last-text", played_line: String = "played-line",
        playtime_part: f32 = "playtime-part", playtime_share: f32 = "playtime-share",
        playtime_share_text: String = "playtime-share-text",
        side_lines: String = "side-lines" }
        ; sentinel { progress = -1.0, playtime_s = -1, last_played_s = -1, playtime_part = -1.0, playtime_share = -1.0,
            playtime_share_text = "\u{2014}".to_string() }
);
mirror!(
    /// The selected-game view data.
    GameDetail { game: Game = "game", media: MediaSet = "media", description: String = "description",
        fields: Vec<Field> = "fields", screenshots: Vec<Image> = "screenshots",
        versions: Vec<Choice> = "versions", loading: bool = "loading",
        shots: Vec<MediaItem> = "shots", about: String = "about", about_label: String = "about-label",
        size_text: String = "size-text", source_text: String = "source-text",
        side_lines: String = "side-lines" }
);
mirror!(
    /// One of the two layers of attract mode (1.61).
    AttractLayer {
        key: String = "key",
        film: bool = "film",
        media: MediaSet = "media"
    }
);
mirror!(
    /// A way to view the library.
    Collection { id: String = "id", name: String = "name", kind: String = "kind", count: i32 = "count",
        covers: Vec<Image> = "covers", icon: String = "icon", can_rename: bool = "can-rename",
        can_delete: bool = "can-delete", active: bool = "active",
        pinned: bool = "pinned", builtin: bool = "builtin", smart: bool = "smart", summary: String = "summary", color_token: String = "color-token", has_count: bool = "has-count",
        enabled: bool = "enabled", count_text: String = "count-text", kind_text: String = "kind-text",
        side_text: String = "side-text" } ; sentinel { enabled = true }
);
mirror!(
    /// A shelf of games.
    Section {
        id: String = "id",
        title: String = "title",
        subtitle: String = "subtitle",
        kind: String = "kind",
        games: GameList = "games",
        count: i32 = "count",
        more: bool = "more",
        collapsed: bool = "collapsed",
        color_token: String = "color-token",
        icon: String = "icon",
        field: String = "field",
        value: String = "value",
        count_text: String = "count-text"
    }
);
mirror!(
    /// One value of a facet.
    FacetValue {
        value: String = "value",
        label: String = "label",
        count: i32 = "count",
        active: bool = "active",
        state: String = "state",
        color: Color = "color",
        has_color: bool = "has-color",
        unknown: bool = "unknown",
        has_count: bool = "has-count",
        shown_label: String = "shown-label",
        count_text: String = "count-text"
    }
);
mirror!(
    /// A filterable property.
    Facet { field: String = "field", label: String = "label", kind: String = "kind",
        values: Vec<FacetValue> = "values", ranged: bool = "ranged", min: f32 = "min", max: f32 = "max",
        step: f32 = "step", cur_min: f32 = "cur-min", cur_max: f32 = "cur-max",
        mode: String = "mode", group: String = "group", searchable: bool = "searchable", icon: String = "icon",
        chosen_count: i32 = "chosen-count", chosen_text: String = "chosen-text", from_text: String = "from-text",
        to_text: String = "to-text", min_down: f32 = "min-down", min_up: f32 = "min-up", max_down: f32 = "max-down",
        max_up: f32 = "max-up" }
);
mirror!(
    /// One row of the games list (1.21).
    LibraryRow {
        heading: bool = "heading",
        group: i32 = "group",
        at: i32 = "at"
    }
);
mirror!(
    /// An active filter chip.
    FilterChip {
        id: String = "id",
        label: String = "label",
        removable: bool = "removable",
        field: String = "field",
        negated: bool = "negated"
    }
);
mirror!(
    /// A thing the user can do.
    ActionItem {
        id: String = "id",
        label: String = "label",
        icon: String = "icon",
        group: String = "group",
        enabled: bool = "enabled",
        danger: bool = "danger",
        checked: bool = "checked",
        has_submenu: bool = "has-submenu",
        hint: String = "hint",
        glyph: String = "glyph",
        quit: bool = "quit",
        level: f32 = "level",
        sign: String = "sign"
    }
);
mirror!(
    /// A modal question or message.
    DialogSpec { id: String = "id", kind: String = "kind", title: String = "title", body: String = "body",
        buttons: Vec<String> = "buttons", default_index: i32 = "default-index",
        danger_index: i32 = "danger-index", cancel_index: i32 = "cancel-index", progress: f32 = "progress",
        subject_name: String = "subject-name", subject_picture: Image = "subject-picture", subject_has_picture: bool = "subject-has-picture", subject_initial: String = "subject-initial", subject_kind: String = "subject-kind", confirm: bool = "confirm", progress_text: String = "progress-text",
        choices: Vec<Choice> = "choices", choices_short: bool = "choices-short",
        tick_text: String = "tick-text", tick_note: String = "tick-note", ticked: bool = "ticked" } ; sentinel { danger_index = -1, progress = -1.0 }
);
mirror!(
    /// A notification.
    ToastItem { id: String = "id", text: String = "text", icon: String = "icon", kind: String = "kind",
        ms: i32 = "ms", progress: f32 = "progress", action_label: String = "action-label",
        shown: String = "shown", serial: i32 = "serial", pinned: bool = "pinned", head: String = "head",
        picture: Image = "picture", has_picture: bool = "has-picture", when_text: String = "when-text",
        action: String = "action", key: String = "key", battery_bars: i32 = "battery-bars",
        charging: bool = "charging" } ; sentinel { progress = -1.0, battery_bars = -1 }
);
mirror!(
    /// One row of a form.
    FormRow { id: String = "id", kind: String = "kind", label: String = "label", help: String = "help",
        text: String = "text", num: f32 = "num", flag: bool = "flag", choices: Vec<Choice> = "choices",
        selected: i32 = "selected", placeholder: String = "placeholder", min: f32 = "min", max: f32 = "max",
        step: f32 = "step", unit: String = "unit", enabled: bool = "enabled", visible: bool = "visible",
        dirty: bool = "dirty", error: String = "error", secret_set: bool = "secret-set",
        route: String = "route", badge: String = "badge", danger: bool = "danger",
        inherited: bool = "inherited", inherited_from: String = "inherited-from", default_text: String = "default-text", pairs: Vec<Pair> = "pairs", unset: bool = "unset", glyph: String = "glyph",
        shown: String = "shown", note: String = "note", has_value: bool = "has-value", side_text: String = "side-text",
        can_reset: bool = "can-reset", opens: String = "opens",
        gear: bool = "gear", actions: Vec<Choice> = "actions", picker: bool = "picker", together: bool = "together", own: String = "own",
        plain_count: i32 = "plain-count", pad_mask: i32 = "pad-mask", plain_at: i32 = "plain-at",
        swatch: bool = "swatch", camera: String = "camera", head_text: String = "head-text",
        pad_model: String = "pad-model", pad_lit: i32 = "pad-lit" } ; sentinel { selected = -1, plain_at = -1 }
);
mirror!(
    /// A whole form.
    Form { id: String = "id", title: String = "title", subtitle: String = "subtitle",
        pages: Vec<String> = "pages", page: i32 = "page", rows: Vec<FormRow> = "rows", dirty: bool = "dirty",
        can_save: bool = "can-save", can_revert: bool = "can-revert", errors: i32 = "errors",
        footer: String = "footer",
        page_icons: Vec<String> = "page-icons", save_label: String = "save-label", page_ids: Vec<String> = "page-ids", brief: String = "brief", page_glyphs: Vec<String> = "page-glyphs", note: String = "note", ring: Vec<String> = "ring",
        style: String = "style", direct: bool = "direct", nested: bool = "nested", setting_count: i32 = "setting-count", button_count: i32 = "button-count", up: String = "up",
        level: String = "level", sub_row: i32 = "sub-row", own_back: bool = "own-back", pad_model: String = "pad-model" } ; sentinel { sub_row = -1 }
);
mirror!(
    /// A key of the on-screen keyboard.
    OskKey {
        label: String = "label",
        action: String = "action",
        wide: i32 = "wide",
        kind: String = "kind",
        enabled: bool = "enabled",
        active: bool = "active"
    }
);
mirror!(
    /// A row of keys.
    OskRow { keys: Vec<OskKey> = "keys" }
);
mirror!(
    /// A top-level destination.
    NavRoot {
        id: String = "id",
        label: String = "label",
        route: String = "route",
        params: String = "params",
        icon: String = "icon",
        badge: String = "badge",
        enabled: bool = "enabled",
        active: bool = "active",
        count: i32 = "count",
        has_count: bool = "has-count"
    }
);
mirror!(
    /// An installed theme.
    ThemeInfo { id: String = "id", name: String = "name", author: String = "author", version: String = "version",
        summary: String = "summary", license: String = "license", preview: Image = "preview",
        has_preview: bool = "has-preview", status: String = "status", problems: i32 = "problems",
        user: bool = "user", active: bool = "active", extends: String = "extends",
        variants: Vec<Choice> = "variants", palettes: Vec<Choice> = "palettes", has_params: bool = "has-params" }
);
mirror!(
    /// One permission of an extension.
    PermissionItem {
        id: String = "id",
        label: String = "label",
        detail: String = "detail",
        level: String = "level",
        granted: bool = "granted"
    }
);
mirror!(
    /// An installed extension.
    ExtensionInfo { id: String = "id", name: String = "name", version: String = "version",
        author: String = "author", summary: String = "summary", kinds: Vec<String> = "kinds",
        state: String = "state", enabled: bool = "enabled", bundled: bool = "bundled", error: String = "error",
        permissions: Vec<PermissionItem> = "permissions", has_settings: bool = "has-settings",
        attention: String = "attention", state_text: String = "state-text",
        second_line: String = "second-line", details: String = "details", removable: bool = "removable",
        title_text: String = "title-text", official: bool = "official",
        action: String = "action", action_text: String = "action-text" }
);
mirror!(
    /// The permission screen.
    ConsentSpec { open: bool = "open", extension_id: String = "extension-id", name: String = "name",
        summary: String = "summary", items: Vec<PermissionItem> = "items", warning: String = "warning" }
);
mirror!(
    /// A running game.
    RunningInfo {
        key: String = "key",
        name: String = "name",
        tile: Image = "tile",
        state: String = "state",
        uptime_text: String = "uptime-text",
        can_stop: bool = "can-stop",
        steam: bool = "steam",
        tile_generated: bool = "tile-generated"
    }
);
mirror!(
    /// The launch splash.
    SplashInfo {
        active: bool = "active",
        key: String = "key",
        name: String = "name",
        art: Image = "art",
        has_art: bool = "has-art",
        logo: Image = "logo",
        has_logo: bool = "has-logo",
        status: String = "status",
        elapsed_s: i32 = "elapsed-s",
        slow: bool = "slow",
        failed: bool = "failed",
        message: String = "message",
        can_cancel: bool = "can-cancel",
        line: String = "line"
    }
);
mirror!(
    /// A row of a generic panel.
    PanelRow {
        id: String = "id",
        kind: String = "kind",
        label: String = "label",
        text: String = "text",
        num: f32 = "num",
        max: f32 = "max",
        image: Image = "image",
        icon: String = "icon",
        color: Color = "color",
        has_color: bool = "has-color",
        enabled: bool = "enabled",
        shown: String = "shown",
        pressable: bool = "pressable"
    }
);
mirror!(
    /// A generic info panel.
    Panel { id: String = "id", title: String = "title", source: String = "source", rows: Vec<PanelRow> = "rows", byline: String = "byline" }
);
mirror!(
    /// An achievement.
    AchievementItem { id: String = "id", name: String = "name", description: String = "description",
        icon: Image = "icon", has_icon: bool = "has-icon", unlocked: bool = "unlocked",
        unlocked_text: String = "unlocked-text", rarity: f32 = "rarity", hidden: bool = "hidden",
        progress: f32 = "progress", points: i32 = "points", icon_locked: Image = "icon-locked",
        has_icon_locked: bool = "has-icon-locked", group: String = "group",
        shown_name: String = "shown-name", shown_description: String = "shown-description" } ; sentinel { rarity = -1.0, progress = -1.0, points = -1 }
);
mirror!(
    /// A chart series.
    StatSeries { id: String = "id", label: String = "label", color: Color = "color", values: Vec<f32> = "values" }
);
mirror!(
    /// A play session row.
    SessionRow {
        game_key: String = "game-key",
        game_name: String = "game-name",
        start_text: String = "start-text",
        duration_text: String = "duration-text",
        tile: Image = "tile"
    }
);
mirror!(
    /// One row of a ranking.
    StatRank {
        game: Game = "game",
        value: f32 = "value",
        text: String = "text"
    }
);
mirror!(
    /// A reader bookmark.
    ReaderMark {
        id: String = "id",
        label: String = "label",
        page: i32 = "page"
    }
);
mirror!(
    /// A resolved theme parameter.
    Param {
        key: String = "key",
        kind: String = "kind",
        text: String = "text",
        num: f32 = "num",
        flag: bool = "flag",
        color: Color = "color"
    }
);

mirror!(
    /// One key and value of a pairs row (1.2).
    Pair {
        id: String = "id",
        key: String = "key",
        value: String = "value",
        secret: bool = "secret",
        secret_set: bool = "secret-set",
        error: String = "error",
        inherited: bool = "inherited",
        source: String = "source",
        shown: String = "shown",
        note: String = "note",
        line: String = "line"
    }
);
mirror!(
    /// A saved filter (1.2).
    Preset {
        id: String = "id",
        name: String = "name",
        summary: String = "summary",
        count: i32 = "count",
        has_count: bool = "has-count",
        builtin: bool = "builtin",
        active: bool = "active",
        count_text: String = "count-text"
    }
);
mirror!(
    /// A row of the tag, status or field manager (1.2).
    ManagedItem {
        id: String = "id",
        label: String = "label",
        detail: String = "detail",
        count: i32 = "count",
        has_count: bool = "has-count",
        color_token: String = "color-token",
        builtin: bool = "builtin",
        can_rename: bool = "can-rename",
        can_delete: bool = "can-delete",
        can_move: bool = "can-move",
        flag: bool = "flag",
        flag_label: String = "flag-label",
        summary: String = "summary",
        error: String = "error",
        count_text: String = "count-text",
        flag_text: String = "flag-text",
        side_text: String = "side-text"
    }
);
mirror!(
    /// A node of the rule editor tree (1.2).
    RuleNode {
        id: String = "id",
        depth: i32 = "depth",
        kind: String = "kind",
        mode: String = "mode",
        field: String = "field",
        field_label: String = "field-label",
        op: String = "op",
        op_label: String = "op-label",
        value_kind: String = "value-kind",
        value_text: String = "value-text",
        value_num: f32 = "value-num",
        error: String = "error",
        missing: bool = "missing",
        warning: String = "warning",
        hint: String = "hint",
        mode_text: String = "mode-text",
        next_mode: String = "next-mode",
        line: String = "line"
    }
);
mirror!(
    /// One piece of news (1.6).
    NewsItem {
        key: String = "key",
        title: String = "title",
        text: String = "text",
        date_text: String = "date-text",
        source: String = "source",
        image: Image = "image",
        has_image: bool = "has-image",
        is_new: bool = "is-new",
        hot: bool = "hot",
        byline: String = "byline",
        second: String = "second",
        flag_text: String = "flag-text"
    }
);
mirror!(
    /// One picture to choose from (1.6).
    ArtItem {
        id: String = "id",
        image: Image = "image",
        has_image: bool = "has-image",
        by: String = "by",
        width: i32 = "width",
        height: i32 = "height",
        style: String = "style",
        current: bool = "current",
        byline: String = "byline"
    }
);
mirror!(
    /// Where a logo is drawn (1.6).
    LogoPlace {
        x: f32 = "x",
        y: f32 = "y",
        size: f32 = "size",
        set: bool = "set",
        own: bool = "own",
        pin: i32 = "pin",
        ax: f32 = "ax",
        ay: f32 = "ay"
    } ; sentinel { pin = 1, ax = 0.5, ay = 0.5 }
);
mirror!(
    /// One backup of a game's saves (1.6).
    SaveBackup {
        id: String = "id",
        when_text: String = "when-text",
        comment: String = "comment",
        os: String = "os",
        locked: bool = "locked"
    }
);
mirror!(
    /// One row of the music player's lists (1.7).
    MusicItem {
        label: String = "label",
        detail: String = "detail",
        image: Image = "image",
        has_image: bool = "has-image"
    }
);
mirror!(
    /// One panel of a channel (1.8).
    ChannelItem {
        id: String = "id",
        kind: String = "kind",
        label: String = "label",
        detail: String = "detail",
        icon: String = "icon",
        game: Game = "game",
        has_game: bool = "has-game",
        art: Image = "art",
        has_art: bool = "has-art",
        count: i32 = "count",
        has_count: bool = "has-count",
        enabled: bool = "enabled",
        state: String = "state",
        badge: String = "badge",
        title: String = "title",
        art_full: bool = "art-full",
        face: String = "face",
        figure_id: String = "figure-id",
        sign: String = "sign",
        actions: Vec<ActionItem> = "actions",
        logo: Image = "logo",
        has_logo: bool = "has-logo",
        line: String = "line",
        covers: Vec<Image> = "covers"
    }
);
mirror!(
    /// One channel: a named row of panels (1.8).
    Channel {
        id: String = "id",
        label: String = "label",
        kind: String = "kind",
        items: Vec<ChannelItem> = "items",
        count: i32 = "count",
        at: i32 = "at",
        loading: bool = "loading",
        empty_reason: String = "empty-reason",
        count_text: String = "count-text",
        empty_label: String = "empty-label",
        empty_detail: String = "empty-detail",
        arrange: bool = "arrange",
        left_out: Vec<ChannelItem> = "left-out"
    }
);
mirror!(
    /// One card of the figures page (1.21).
    AvatarCard {
        id: String = "id",
        kind: String = "kind",
        label: String = "label",
        line: String = "line",
        number: String = "number",
        number_key: String = "number-key",
        figure: String = "figure",
        action: String = "action"
    }
);
mirror!(
    /// One card of the avatar editor (1.21).
    AvatarEditCard {
        id: String = "id",
        label: String = "label",
        sign: String = "sign",
        enabled: bool = "enabled",
        action: String = "action",
        parts: Vec<i32> = "parts",
        mirrored: bool = "mirrored"
    }
);
mirror!(
    /// A figure one can have (1.8).
    AvatarPreset {
        id: String = "id",
        label: String = "label",
        tone: String = "tone"
    }
);

mirror!(
    /// One intro of the store of boot intros (1.10).
    IntroItem {
        title: String = "title",
        by: String = "by",
        detail: String = "detail",
        image: Image = "image",
        has_image: bool = "has-image",
        on: bool = "on",
        have: bool = "have",
        line: String = "line"
    }
);

mirror!(
    /// One game pad the host knows (1.10).
    PadItem {
        id: String = "id",
        name: String = "name",
        kind: String = "kind",
        connected: bool = "connected",
        battery: i32 = "battery",
        battery_bars: i32 = "battery-bars",
        battery_text: String = "battery-text",
        charging: bool = "charging"
    } ; sentinel { battery = -1, battery_bars = -1 }
);

mirror!(
    /// One recorded play session of the Frames page (1.12).
    FrameSession {
        title: String = "title",
        when: String = "when",
        length: String = "length",
        fps: String = "fps",
        limit: String = "limit",
        size: String = "size",
        picked: bool = "picked",
        live: bool = "live",
        art: Image = "art",
        has_art: bool = "has-art",
        initial: String = "initial",
        level: i32 = "level",
        key: String = "key",
        game: i32 = "game",
        second: String = "second",
        fps_text: String = "fps-text",
        tile: Image = "tile"
    } ; sentinel { level = -1 }
);

mirror!(
    /// One game of the Frames page's sessions (1.12).
    FrameGame {
        title: String = "title",
        key: String = "key",
        art: Image = "art",
        has_art: bool = "has-art",
        initial: String = "initial",
        count: i32 = "count",
        first: i32 = "first",
        front: i32 = "front",
        when: String = "when",
        fps: String = "fps",
        level: i32 = "level",
        live: bool = "live",
        picked: i32 = "picked",
        second: String = "second",
        fps_text: String = "fps-text",
        header: String = "header",
        tile: Image = "tile"
    } ; sentinel { level = -1, front = -1 }
);

mirror!(
    /// A friend on Steam (1.60).
    Friend {
        id: String = "id",
        name: String = "name",
        state: String = "state",
        line: String = "line",
        detail: String = "detail",
        picture: Image = "picture",
        has_picture: bool = "has-picture",
        initial: String = "initial",
        figure_id: String = "figure-id",
        unread: i32 = "unread",
        typing: bool = "typing",
        joins: bool = "joins",
        invites: bool = "invites",
        favourite: bool = "favourite",
        when_text: String = "when-text",
        section: String = "section",
        heading: String = "heading",
        asked: String = "asked"
    }
);

mirror!(
    /// One message of a chat (1.60).
    ChatLine {
        id: String = "id",
        mine: bool = "mine",
        text: String = "text",
        clock: String = "clock",
        when_text: String = "when-text",
        first: bool = "first",
        state: String = "state"
    }
);

mirror!(
    /// One thing on the page "updates" that can be pressed (1.64).
    UpdateRow {
        id: String = "id",
        kind: String = "kind",
        text: String = "text",
        help: String = "help",
        flag: bool = "flag",
        enabled: bool = "enabled"
    }
);

mirror!(
    /// One piece of what is new (1.64).
    UpdateNews {
        kind: String = "kind",
        lead: String = "lead",
        text: String = "text"
    }
);

mirror!(
    /// One row of the page "saves" (1.54).
    BackupRow {
        kind: String = "kind",
        id: String = "id",
        name: String = "name",
        side_text: String = "side-text",
        note: String = "note",
        state: String = "state",
        sign: String = "sign",
        art: Image = "art",
        has_art: bool = "has-art",
        initial: String = "initial",
        tile_generated: bool = "tile-generated",
        dim: bool = "dim"
    }
);

mirror!(
    /// A figure of the page "saves" (1.54).
    BackupFact {
        label: String = "label",
        value: String = "value",
        note: String = "note",
        tone: String = "tone"
    }
);

mirror!(
    /// One day of its strip (1.54).
    BackupDay {
        share: f32 = "share",
        count: i32 = "count",
        label: String = "label",
        top: String = "top"
    }
);

mirror!(
    /// One part of the bar of what takes the space (1.54).
    BackupPart {
        share: f32 = "share",
        label: String = "label",
        value: String = "value",
        rest: bool = "rest"
    }
);

mirror!(
    /// One backup of a game (1.54).
    BackupCopy {
        kind: String = "kind",
        id: String = "id",
        when_text: String = "when-text",
        size_text: String = "size-text",
        change_text: String = "change-text",
        comment: String = "comment",
        locked: bool = "locked",
        newest: bool = "newest"
    }
);

mirror!(
    /// One row of the Shaders games list (1.23).
    ShaderRow {
        kind: String = "kind",
        id: String = "id",
        name: String = "name",
        side_text: String = "side-text",
        state: String = "state",
        art: Image = "art",
        has_art: bool = "has-art",
        initial: String = "initial",
        tile_generated: bool = "tile-generated",
        dim: bool = "dim"
    }
);

mirror!(
    /// One figure card of the Shaders page (1.23).
    ShaderCard {
        label: String = "label",
        value: String = "value",
        note: String = "note"
    }
);

mirror!(
    /// A small tag under a game of the Shaders page (1.23).
    ShaderChip {
        text: String = "text",
        warn: bool = "warn"
    }
);

mirror!(
    /// A row of the Shaders page that A changes (1.23).
    ShaderSwitch {
        id: String = "id",
        label: String = "label",
        value: String = "value",
        detail: String = "detail",
        enabled: bool = "enabled"
    }
);

mirror!(
    /// One game of the Shaders queue (1.23).
    ShaderJob {
        id: String = "id",
        name: String = "name",
        art: Image = "art",
        has_art: bool = "has-art",
        initial: String = "initial",
        tile_generated: bool = "tile-generated",
        number_text: String = "number-text",
        side_text: String = "side-text",
        state: String = "state"
    }
);

mirror!(
    /// One part of a bar of the Shaders page, or one entry of its chart's key (1.28).
    ShaderSegment {
        share: f32 = "share",
        tone: String = "tone",
        label: String = "label"
    }
);

mirror!(
    /// A mark on the frame-time chart of the Shaders page (1.28).
    ShaderMark {
        at: f32 = "at",
        y: f32 = "y",
        kind: String = "kind",
        width: f32 = "width"
    }
);

mirror!(
    /// One download of the console's queue, or a section head (1.30).
    DownloadItem {
        id: String = "id",
        state: String = "state",
        name: String = "name",
        detail: String = "detail",
        progress: f32 = "progress",
        percent_text: String = "percent-text",
        size_text: String = "size-text",
        speed_text: String = "speed-text",
        left_text: String = "left-text",
        side_text: String = "side-text",
        error: String = "error",
        number_text: String = "number-text",
        art: Image = "art",
        has_art: bool = "has-art",
        initial: String = "initial",
        tile_generated: bool = "tile-generated"
    } ; sentinel { progress = -1.0 }
);

mirror!(
    /// One mod in the folder of a game (1.38).
    ModItem {
        id: String = "id",
        name: String = "name",
        version: String = "version",
        detail: String = "detail",
        on: bool = "on",
        movable: bool = "movable",
        order_text: String = "order-text",
        note: String = "note"
    }
);

mirror!(
    /// One row of the Mods menu: a mod or a file on its way (1.40).
    ModsRow {
        id: String = "id",
        name: String = "name",
        value: String = "value",
        number: String = "number",
        switched: i32 = "switched",
        progress: f32 = "progress"
    } ; sentinel { progress = -1.0 }
);

mirror!(
    /// One capture of the Share tab: a clip or a screenshot (1.34).
    CaptureItem {
        id: String = "id",
        kind: String = "kind",
        title: String = "title",
        line: String = "line",
        thumb: Image = "thumb",
        has_thumb: bool = "has-thumb",
        length_text: String = "length-text",
        when_text: String = "when-text",
        key: String = "key"
    }
);

mirror!(
    /// One card of the guide (1.49).
    GuideCard {
        id: String = "id",
        kind: String = "kind",
        head: String = "head",
        title: String = "title",
        line: String = "line",
        text: String = "text",
        icon: String = "icon",
        picture: Image = "picture",
        has_picture: bool = "has-picture",
        progress: f32 = "progress",
        action: String = "action",
        key: String = "key",
        rows: Vec<ActionItem> = "rows",
        wide: Image = "wide",
        has_wide: bool = "has-wide",
        capture: String = "capture"
    } ; sentinel { progress = -1.0 }
);

mirror!(
    /// One mod of Nexus Mods as a list shows it, and as the Mod page heads it (1.31).
    NexusMod {
        id: String = "id",
        game_id: String = "game-id",
        name: String = "name",
        by: String = "by",
        summary: String = "summary",
        category: String = "category",
        version: String = "version",
        stats_text: String = "stats-text",
        size_text: String = "size-text",
        when_text: String = "when-text",
        side_text: String = "side-text",
        adult: bool = "adult",
        art: Image = "art",
        has_art: bool = "has-art",
        initial: String = "initial",
        tile_generated: bool = "tile-generated"
    }
);

mirror!(
    /// One row of a mod's Files page: a file version, or a section head (1.31).
    NexusFile {
        kind: String = "kind",
        id: String = "id",
        name: String = "name",
        version: String = "version",
        category: String = "category",
        size_text: String = "size-text",
        when_text: String = "when-text",
        detail: String = "detail",
        side_text: String = "side-text",
        number_text: String = "number-text",
        primary: bool = "primary",
        state: String = "state"
    }
);

mirror!(
    /// A label and its words on the Mod page (1.31).
    NexusFact {
        label: String = "label",
        value: String = "value"
    }
);

mirror!(
    /// One figure of a recorded session (1.12).
    FrameTile {
        id: String = "id",
        label: String = "label",
        value: String = "value",
        unit: String = "unit",
        sub: String = "sub",
        level: i32 = "level",
        meter: f32 = "meter"
    } ; sentinel { meter = -1.0 }
);

mirror!(
    /// A mark on an axis of a Frames chart (1.12).
    /// Only the contract test and the NXE host (its own crate) build these.
    #[allow(dead_code)]
    FrameTick {
        at: f32 = "at",
        text: String = "text"
    }
);

mirror!(
    /// One figure in the comparison of sessions (1.12).
    FrameCompareRow {
        id: String = "id",
        label: String = "label",
        values: Vec<String> = "values",
        deltas: Vec<String> = "deltas",
        better: Vec<i32> = "better",
        bars: Vec<f32> = "bars"
    }
);

mirror!(
    /// One graphics mode of a game (1.13).
    /// Only the contract test and the NXE host (its own crate) build these.
    #[allow(dead_code)]
    GraphicsMode {
        id: String = "id",
        name: String = "name",
        on_now: bool = "on-now",
        last_used: bool = "last-used",
        when_text: String = "when-text"
    }
);

mirror!(
    /// One line of the facts panel of a form (1.14).
    /// Only the contract test and the NXE host (its own crate) build these.
    #[allow(dead_code)]
    FormFact {
        key: String = "key",
        label: String = "label",
        value: String = "value",
        note: String = "note",
        kind: String = "kind"
    }
);
mirror!(
    /// What stands beside a list about the game in front (1.53).
    SideGame {
        key: String = "key",
        name: String = "name",
        kind: String = "kind",
        picture: Image = "picture",
        logo: Image = "logo",
        has_logo: bool = "has-logo",
        facts: Vec<FormFact> = "facts",
        about: String = "about"
    }
);

mirror!(
    /// One row of a page the guide opens (1.14).
    /// Only the contract test and the NXE host (its own crate) build these.
    #[allow(dead_code)]
    GuideRow {
        id: String = "id",
        label: String = "label",
        detail: String = "detail",
        enabled: bool = "enabled",
        off: bool = "off",
        pad: bool = "pad",
        wireless: bool = "wireless",
        slot: i32 = "slot",
        up: bool = "up",
        down: bool = "down",
        ident: bool = "ident",
        family: String = "family",
        profile: String = "profile",
        checked: bool = "checked",
        battery: i32 = "battery",
        battery_bars: i32 = "battery-bars",
        battery_text: String = "battery-text",
        charging: bool = "charging",
        model: String = "model",
        link: String = "link"
    } ; sentinel { battery = -1, battery_bars = -1 }
);

mirror!(
    /// One wide cover of the row in front (1.17).
    /// Only the contract test and the NXE host (its own crate) build these.
    #[allow(dead_code)]
    WideCover {
        key: String = "key",
        at: i32 = "at",
        image: Image = "image",
        has_image: bool = "has-image" } ; sentinel { at = -1 }
);
mirror!(
    /// The sizes of the theme's layout the logo editor's host needs (1.21).
    /// Only the contract test and the NXE host (its own crate) use these.
    #[allow(dead_code)]
    LogoFrame {
        w: f32 = "w",
        h: f32 = "h",
        room: f32 = "room",
        left: f32 = "left",
        low: f32 = "low",
        unit: f32 = "unit",
        px: f32 = "px"
    }
);
mirror!(
    /// One tab of the web browser (1.18).
    /// Only the contract test and the overlay host (its own crate) build these.
    #[allow(dead_code)]
    BrowserTab {
        id: String = "id",
        title: String = "title",
        url: String = "url",
        loading: bool = "loading",
        audible: bool = "audible",
        active: bool = "active"
    }
);
mirror!(
    /// One card of a deck (1.6).
    DeckCard {
        image: Image = "image",
        x: f32 = "x",
        y: f32 = "y",
        w: f32 = "w",
        h: f32 = "h",
        turn: f32 = "turn",
        px: f32 = "px",
        py: f32 = "py",
        dx: f32 = "dx",
        dy: f32 = "dy",
        dturn: f32 = "dturn"
    }
);
mirror!(
    /// A drop-in slot of the active theme (1.9).
    DropSlot {
        id: String = "id",
        kind: String = "kind",
        label: String = "label",
        help: String = "help",
        size: String = "size",
        state: String = "state",
        file: String = "file"
    }
);
mirror!(
    /// The deck of a collection (1.6).
    DeckItem { id: String = "id", cards: Vec<DeckCard> = "cards", lip: Image = "lip",
        has_lip: bool = "has-lip", over: bool = "over" }
);

/// Every mirror: Slint name and fields. Used by the contract test.
#[cfg(any(test, feature = "test-support"))]
pub const ALL: &[(&str, &[(&str, Kind)])] = &[
    (Choice::SLINT, Choice::FIELDS),
    (Badge::SLINT, Badge::FIELDS),
    (Hint::SLINT, Hint::FIELDS),
    (Diagnostic::SLINT, Diagnostic::FIELDS),
    (Field::SLINT, Field::FIELDS),
    (MediaItem::SLINT, MediaItem::FIELDS),
    (StatRank::SLINT, StatRank::FIELDS),
    (MediaSet::SLINT, MediaSet::FIELDS),
    (Game::SLINT, Game::FIELDS),
    (GameDetail::SLINT, GameDetail::FIELDS),
    (Collection::SLINT, Collection::FIELDS),
    (Section::SLINT, Section::FIELDS),
    (FacetValue::SLINT, FacetValue::FIELDS),
    (Facet::SLINT, Facet::FIELDS),
    (LibraryRow::SLINT, LibraryRow::FIELDS),
    (FilterChip::SLINT, FilterChip::FIELDS),
    (ActionItem::SLINT, ActionItem::FIELDS),
    (DialogSpec::SLINT, DialogSpec::FIELDS),
    (ToastItem::SLINT, ToastItem::FIELDS),
    (FormRow::SLINT, FormRow::FIELDS),
    (Form::SLINT, Form::FIELDS),
    (OskKey::SLINT, OskKey::FIELDS),
    (OskRow::SLINT, OskRow::FIELDS),
    (NavRoot::SLINT, NavRoot::FIELDS),
    (ThemeInfo::SLINT, ThemeInfo::FIELDS),
    (PermissionItem::SLINT, PermissionItem::FIELDS),
    (ExtensionInfo::SLINT, ExtensionInfo::FIELDS),
    (ConsentSpec::SLINT, ConsentSpec::FIELDS),
    (RunningInfo::SLINT, RunningInfo::FIELDS),
    (SplashInfo::SLINT, SplashInfo::FIELDS),
    (PanelRow::SLINT, PanelRow::FIELDS),
    (Panel::SLINT, Panel::FIELDS),
    (AchievementItem::SLINT, AchievementItem::FIELDS),
    (StatSeries::SLINT, StatSeries::FIELDS),
    (SessionRow::SLINT, SessionRow::FIELDS),
    (ReaderMark::SLINT, ReaderMark::FIELDS),
    (Param::SLINT, Param::FIELDS),
    (Pair::SLINT, Pair::FIELDS),
    (Preset::SLINT, Preset::FIELDS),
    (ManagedItem::SLINT, ManagedItem::FIELDS),
    (RuleNode::SLINT, RuleNode::FIELDS),
    (NewsItem::SLINT, NewsItem::FIELDS),
    (ArtItem::SLINT, ArtItem::FIELDS),
    (LogoPlace::SLINT, LogoPlace::FIELDS),
    (DeckCard::SLINT, DeckCard::FIELDS),
    (DeckItem::SLINT, DeckItem::FIELDS),
    (DropSlot::SLINT, DropSlot::FIELDS),
    (SaveBackup::SLINT, SaveBackup::FIELDS),
    (MusicItem::SLINT, MusicItem::FIELDS),
    (ChannelItem::SLINT, ChannelItem::FIELDS),
    (Channel::SLINT, Channel::FIELDS),
    (AvatarPreset::SLINT, AvatarPreset::FIELDS),
    (AvatarCard::SLINT, AvatarCard::FIELDS),
    (AvatarEditCard::SLINT, AvatarEditCard::FIELDS),
    (IntroItem::SLINT, IntroItem::FIELDS),
    (PadItem::SLINT, PadItem::FIELDS),
    (FrameSession::SLINT, FrameSession::FIELDS),
    (FrameGame::SLINT, FrameGame::FIELDS),
    (FrameTile::SLINT, FrameTile::FIELDS),
    (FrameTick::SLINT, FrameTick::FIELDS),
    (FrameCompareRow::SLINT, FrameCompareRow::FIELDS),
    (ShaderRow::SLINT, ShaderRow::FIELDS),
    (ShaderCard::SLINT, ShaderCard::FIELDS),
    (ShaderChip::SLINT, ShaderChip::FIELDS),
    (ShaderSwitch::SLINT, ShaderSwitch::FIELDS),
    (ShaderJob::SLINT, ShaderJob::FIELDS),
    (ShaderSegment::SLINT, ShaderSegment::FIELDS),
    (ShaderMark::SLINT, ShaderMark::FIELDS),
    (DownloadItem::SLINT, DownloadItem::FIELDS),
    (CaptureItem::SLINT, CaptureItem::FIELDS),
    (GuideCard::SLINT, GuideCard::FIELDS),
    (BackupRow::SLINT, BackupRow::FIELDS),
    (BackupFact::SLINT, BackupFact::FIELDS),
    (BackupDay::SLINT, BackupDay::FIELDS),
    (BackupPart::SLINT, BackupPart::FIELDS),
    (BackupCopy::SLINT, BackupCopy::FIELDS),
    (Friend::SLINT, Friend::FIELDS),
    (ChatLine::SLINT, ChatLine::FIELDS),
    (AttractLayer::SLINT, AttractLayer::FIELDS),
    (UpdateRow::SLINT, UpdateRow::FIELDS),
    (UpdateNews::SLINT, UpdateNews::FIELDS),
    (ModItem::SLINT, ModItem::FIELDS),
    (ModsRow::SLINT, ModsRow::FIELDS),
    (NexusMod::SLINT, NexusMod::FIELDS),
    (NexusFile::SLINT, NexusFile::FIELDS),
    (NexusFact::SLINT, NexusFact::FIELDS),
    (GraphicsMode::SLINT, GraphicsMode::FIELDS),
    (FormFact::SLINT, FormFact::FIELDS),
    (SideGame::SLINT, SideGame::FIELDS),
    (GuideRow::SLINT, GuideRow::FIELDS),
    (WideCover::SLINT, WideCover::FIELDS),
    (BrowserTab::SLINT, BrowserTab::FIELDS),
    (LogoFrame::SLINT, LogoFrame::FIELDS),
];

// ---- constructors that honour the "no value" conventions ---------------------------------

impl Badge {
    /// A badge with no progress.
    pub fn new(key: &str, label: &str, kind: &str, tone: &str) -> Badge {
        Badge {
            key: key.into(),
            label: label.into(),
            kind: kind.into(),
            tone: tone.into(),
            ..Default::default()
        }
    }
}

impl Choice {
    /// An enabled, unchecked choice.
    pub fn new(id: &str, label: &str) -> Choice {
        Choice {
            id: id.into(),
            label: label.into(),
            enabled: true,
            ..Default::default()
        }
    }
}

impl Game {
    /// A game with the conventions of the contract (no progress). The tile is the generated one
    /// for `key` (`tile_generated` true), so a row is never empty; `apply_media` replaces it
    /// when the game has art.
    pub fn new(key: &str, name: &str) -> Game {
        Game {
            key: key.into(),
            name: name.into(),
            sort_name: name.to_lowercase(),
            state: "ready".into(),
            installed: true,
            tile: super::media::generated_tile(key),
            tile_generated: true,
            ..Default::default()
        }
    }

    /// Take the row's art fields from a built media set, so the row flags never disagree with
    /// the detail view's media.
    pub fn apply_media(&mut self, m: &MediaSet) {
        self.tile = m.tile.clone();
        self.tile_generated = m.tile_generated;
        self.cover = m.cover.clone();
        self.has_cover = m.has_cover;
        self.icon = m.icon.clone();
        self.has_icon = m.has_icon;
        if m.has_accent {
            self.accent = m.accent;
            self.has_accent = true;
        }
    }
}

impl DialogSpec {
    /// A message with one button (`ok`), which is also the default and the cancel button.
    pub fn info(id: &str, title: &str, body: &str, ok: &str) -> DialogSpec {
        DialogSpec {
            id: id.into(),
            kind: "info".into(),
            title: title.into(),
            body: body.into(),
            buttons: vec![ok.into()],
            default_index: 0,
            danger_index: -1,
            cancel_index: 0,
            progress: -1.0,
            ..Default::default()
        }
    }

    /// A confirm dialog with Cancel as default, as the contract wants for destructive questions.
    pub fn confirm(
        id: &str,
        title: &str,
        body: &str,
        ok: &str,
        cancel: &str,
        danger: bool,
    ) -> DialogSpec {
        DialogSpec {
            id: id.into(),
            kind: "confirm".into(),
            title: title.into(),
            body: body.into(),
            buttons: vec![cancel.into(), ok.into()],
            default_index: 0,
            danger_index: if danger { 1 } else { -1 },
            cancel_index: 0,
            progress: -1.0,
            ..Default::default()
        }
    }
}

impl ToastItem {
    /// A toast with no progress.
    pub fn new(id: &str, kind: &str, text: &str, ms: i32) -> ToastItem {
        ToastItem {
            id: id.into(),
            kind: kind.into(),
            text: text.into(),
            ms,
            ..Default::default()
        }
    }
}

impl AchievementItem {
    /// A locked achievement with unknown rarity and no progress.
    pub fn new(id: &str, name: &str) -> AchievementItem {
        AchievementItem {
            id: id.into(),
            name: name.into(),
            rarity: -1.0,
            ..Default::default()
        }
    }
}

impl PanelRow {
    /// A row of the given kind, enabled.
    pub fn new(id: &str, kind: &str, label: &str, text: &str) -> PanelRow {
        PanelRow {
            id: id.into(),
            kind: kind.into(),
            label: label.into(),
            text: text.into(),
            enabled: true,
            ..Default::default()
        }
    }
}

/// Every mirror built with `Default`, as a Slint value, for the sentinel test.
#[cfg(any(test, feature = "test-support"))]
pub fn all_defaults() -> Vec<(&'static str, Value)> {
    vec![
        (Badge::SLINT, Badge::default().to_value()),
        (Field::SLINT, Field::default().to_value()),
        (Game::SLINT, Game::default().to_value()),
        (DialogSpec::SLINT, DialogSpec::default().to_value()),
        (ToastItem::SLINT, ToastItem::default().to_value()),
        (FormRow::SLINT, FormRow::default().to_value()),
        (
            AchievementItem::SLINT,
            AchievementItem::default().to_value(),
        ),
        (StatSeries::SLINT, StatSeries::default().to_value()),
        (Choice::SLINT, Choice::default().to_value()),
        (Collection::SLINT, Collection::default().to_value()),
        (Section::SLINT, Section::default().to_value()),
        (GameDetail::SLINT, GameDetail::default().to_value()),
        (MediaSet::SLINT, MediaSet::default().to_value()),
        (MediaItem::SLINT, MediaItem::default().to_value()),
        (StatRank::SLINT, StatRank::default().to_value()),
        (SessionRow::SLINT, SessionRow::default().to_value()),
        (Hint::SLINT, Hint::default().to_value()),
        (Diagnostic::SLINT, Diagnostic::default().to_value()),
        (FacetValue::SLINT, FacetValue::default().to_value()),
        (Facet::SLINT, Facet::default().to_value()),
        (LibraryRow::SLINT, LibraryRow::default().to_value()),
        (AvatarCard::SLINT, AvatarCard::default().to_value()),
        (AvatarEditCard::SLINT, AvatarEditCard::default().to_value()),
        (FilterChip::SLINT, FilterChip::default().to_value()),
        (ActionItem::SLINT, ActionItem::default().to_value()),
        (Form::SLINT, Form::default().to_value()),
        (OskKey::SLINT, OskKey::default().to_value()),
        (OskRow::SLINT, OskRow::default().to_value()),
        (NavRoot::SLINT, NavRoot::default().to_value()),
        (ThemeInfo::SLINT, ThemeInfo::default().to_value()),
        (PermissionItem::SLINT, PermissionItem::default().to_value()),
        (ExtensionInfo::SLINT, ExtensionInfo::default().to_value()),
        (ConsentSpec::SLINT, ConsentSpec::default().to_value()),
        (RunningInfo::SLINT, RunningInfo::default().to_value()),
        (SplashInfo::SLINT, SplashInfo::default().to_value()),
        (PanelRow::SLINT, PanelRow::default().to_value()),
        (Panel::SLINT, Panel::default().to_value()),
        (ReaderMark::SLINT, ReaderMark::default().to_value()),
        (Param::SLINT, Param::default().to_value()),
        (Pair::SLINT, Pair::default().to_value()),
        (Preset::SLINT, Preset::default().to_value()),
        (ManagedItem::SLINT, ManagedItem::default().to_value()),
        (RuleNode::SLINT, RuleNode::default().to_value()),
        (IntroItem::SLINT, IntroItem::default().to_value()),
        (PadItem::SLINT, PadItem::default().to_value()),
        (FrameSession::SLINT, FrameSession::default().to_value()),
        (FrameGame::SLINT, FrameGame::default().to_value()),
        (FrameTile::SLINT, FrameTile::default().to_value()),
        (FrameTick::SLINT, FrameTick::default().to_value()),
        (ShaderRow::SLINT, ShaderRow::default().to_value()),
        (ShaderCard::SLINT, ShaderCard::default().to_value()),
        (ShaderChip::SLINT, ShaderChip::default().to_value()),
        (ShaderSwitch::SLINT, ShaderSwitch::default().to_value()),
        (ShaderJob::SLINT, ShaderJob::default().to_value()),
        (ShaderSegment::SLINT, ShaderSegment::default().to_value()),
        (ShaderMark::SLINT, ShaderMark::default().to_value()),
        (DownloadItem::SLINT, DownloadItem::default().to_value()),
        (CaptureItem::SLINT, CaptureItem::default().to_value()),
        (GuideCard::SLINT, GuideCard::default().to_value()),
        (BackupRow::SLINT, BackupRow::default().to_value()),
        (BackupFact::SLINT, BackupFact::default().to_value()),
        (BackupDay::SLINT, BackupDay::default().to_value()),
        (BackupPart::SLINT, BackupPart::default().to_value()),
        (BackupCopy::SLINT, BackupCopy::default().to_value()),
        (Friend::SLINT, Friend::default().to_value()),
        (ChatLine::SLINT, ChatLine::default().to_value()),
        (AttractLayer::SLINT, AttractLayer::default().to_value()),
        (UpdateRow::SLINT, UpdateRow::default().to_value()),
        (UpdateNews::SLINT, UpdateNews::default().to_value()),
        (ModItem::SLINT, ModItem::default().to_value()),
        (ModsRow::SLINT, ModsRow::default().to_value()),
        (NexusMod::SLINT, NexusMod::default().to_value()),
        (NexusFile::SLINT, NexusFile::default().to_value()),
        (NexusFact::SLINT, NexusFact::default().to_value()),
        (
            FrameCompareRow::SLINT,
            FrameCompareRow::default().to_value(),
        ),
        (GraphicsMode::SLINT, GraphicsMode::default().to_value()),
        (FormFact::SLINT, FormFact::default().to_value()),
        (SideGame::SLINT, SideGame::default().to_value()),
        (GuideRow::SLINT, GuideRow::default().to_value()),
        (WideCover::SLINT, WideCover::default().to_value()),
        (BrowserTab::SLINT, BrowserTab::default().to_value()),
        (LogoFrame::SLINT, LogoFrame::default().to_value()),
    ]
}
