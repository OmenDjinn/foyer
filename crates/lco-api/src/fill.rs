//! The fillers: plain Rust data per global (`ApiState`) and the code that pushes it into the
//! API globals through [`ApiHost`]. The app builds an `ApiState` (or updates parts of one) from
//! its own state and calls `push`; nothing in here knows about Lutris, Hub or the router.
//!
//! Every property of every global of `api.slint` is set by `ApiState::push` (a test checks this
//! against the real contract), so a theme never sees a property that was left unset.

use super::hints;
use super::host::ApiHost;
pub use super::lazy::GameList;
use super::mirror::*;
use super::nav::NavState;
use super::textentry::TextEntry;
use lco_themes::params::{FONT_SCALE_MAX, FONT_SCALE_MIN};
use slint::Image;

/// `Lco`
#[derive(Clone)]
pub struct LcoState {
    /// a preview instance (theme builder): the theme must stay passive
    pub preview: bool,
    /// feature flags
    pub features: Vec<String>,
    /// app version text
    pub app_version: String,
    /// locale tag
    pub locale: String,
    /// right-to-left layout
    pub rtl: bool,
    /// window width (logical px)
    pub screen_w: f32,
    /// window height (logical px)
    pub screen_h: f32,
    /// `--theme-dev`
    pub dev_mode: bool,
    /// `Lco.revision`: bump it when something a pure callback reads has changed (a list was
    /// re-sorted, the pad family changed, ThemeStore was written)
    pub revision: i32,
    /// `Lco.design-height` (1.9): `[design] height` of the active theme
    pub design_height: i32,
    /// `Lco.design-width` (1.9): `[design] width`, 0 = any
    pub design_width: i32,
    /// `Lco.overlay` (1.9): the instance the overlay process draws over a game (never the console's own)
    pub overlay: bool,
    /// `Lco.starting` (1.9): the look's start moment (`[motion] start_ms`); the console has none
    pub starting: bool,
    /// `Lco.returning` (1.9): that moment comes after a game
    pub returning: bool,
    /// `Lco.arriving` (1.51): the console comes in over a running game (`"dark"`, `"in"`)
    pub arriving: String,
    /// `Lco.entering` (1.54): the entrance of this theme goes
    pub entering: bool,
}

impl Default for LcoState {
    fn default() -> LcoState {
        LcoState {
            preview: false,
            features: vec![],
            app_version: String::new(),
            locale: String::new(),
            rtl: false,
            screen_w: 0.0,
            screen_h: 0.0,
            dev_mode: false,
            revision: 0,
            design_height: 1080,
            design_width: 0,
            overlay: false,
            starting: false,
            returning: false,
            arriving: String::new(),
            entering: false,
        }
    }
}

/// `Params.aspect` (1.4): the declared ratio nearest to the window's, given as the declared value; the
/// window's own ratio when the theme declares none (`lco_themes::manifest::nearest_aspect`).
pub fn params_aspect(w: f32, h: f32, aspects: &[String]) -> f32 {
    lco_themes::manifest::nearest_aspect(w, h, aspects)
}

/// `Motion` and `Params`
#[derive(Clone)]
pub struct StyleState {
    /// 0 = reduced motion
    pub motion_scale: f32,
    /// resolved parameters
    pub params: Vec<Param>,
    /// the options of each select param (1.10), `checked` = the saved value
    pub param_options: Vec<(String, Vec<Choice>)>,
    /// bumps on change
    pub params_revision: i32,
    /// variant id
    pub variant: String,
    /// palette id
    pub palette: String,
    /// font scale 0.8..1.6
    pub font_scale: f32,
    /// `Motion.idle` (1.4): no input for a while, the window in the back, a game running or the
    /// screens off (`crate::idle`)
    pub idle: bool,
    /// `Params.preview-key` / `preview-id` (1.17): the choice being tried (`lco_core::params_preview`)
    pub preview_key: String,
    pub preview_id: String,
    /// the active theme's `design.aspects`, for `Params.aspect` (1.4)
    pub aspects: Vec<String>,
    /// `[motion]` of the active theme (1.9), as designed: focus, move, panel, page, leave, stagger, hero (ms)
    pub motion_ms: [i32; 7],
    /// 1.53: the `motion` of the select options that have one: the param's key, the option's id, its times
    pub motion_of: Vec<(String, String, std::collections::BTreeMap<String, i64>)>,
    /// `[motion]` curve names (1.9): focus, panel, page
    pub curves: [String; 3],
    /// `[tokens]` of the active theme (1.9), as written, with the variant's and the palette's already laid over them
    pub tokens: std::collections::BTreeMap<String, serde_json::Value>,
    /// the family behind each `[[slot]]` of kind `font` (1.9): the user's file, else the slot's fallback; for `Lco.font`
    pub slot_fonts: std::collections::BTreeMap<String, String>,
    /// `[screens] pages` of the active theme (E3-2b.1): the pages `Nav.open-page` may open
    pub pages: Vec<String>,
}

/// The `[motion]` times the console's themes get when theme.toml says nothing (the same as NXE's).
pub const MOTION_MS_DEFAULT: [i32; 7] = [150, 200, 200, 300, 0, 100, 500];
/// The `[motion]` names of those times, in order.
pub const MOTION_KEYS: [&str; 7] = [
    "focus_ms",
    "move_ms",
    "panel_ms",
    "page_ms",
    "leave_ms",
    "stagger_ms",
    "hero_ms",
];

impl Default for StyleState {
    fn default() -> StyleState {
        StyleState {
            motion_scale: 1.0,
            params: vec![],
            param_options: vec![],
            params_revision: 0,
            variant: String::new(),
            palette: String::new(),
            font_scale: 1.0,
            idle: false,
            preview_key: String::new(),
            preview_id: String::new(),
            aspects: vec![],
            motion_ms: MOTION_MS_DEFAULT,
            motion_of: vec![],
            curves: ["out-quad".into(), "out-quad".into(), "swift".into()],
            tokens: Default::default(),
            slot_fonts: Default::default(),
            pages: vec![],
        }
    }
}

impl StyleState {
    /// Take `[design]`-free parts of a theme manifest: the `[motion]` table, `[tokens]` and the slot fonts.
    pub fn from_manifest(&mut self, m: &lco_themes::manifest::Manifest) {
        self.pages = m.screens.pages.clone();
        let mo = m.raw.get("motion");
        for (i, k) in MOTION_KEYS.iter().enumerate() {
            self.motion_ms[i] = mo
                .and_then(|t| t.get(*k))
                .and_then(|v| v.as_i64())
                .map_or(MOTION_MS_DEFAULT[i], |v| v.clamp(0, 10_000) as i32);
        }
        for (i, k) in ["focus_curve", "panel_curve", "page_curve"]
            .iter()
            .enumerate()
        {
            if let Some(v) = mo.and_then(|t| t.get(*k)).and_then(|v| v.as_str()) {
                self.curves[i] = v.to_string();
            }
        }
        self.motion_of = m
            .param
            .iter()
            .filter(|p| p.kind == "select")
            .flat_map(|p| p.options.iter().map(move |o| (p, o)))
            .filter(|(_, o)| !o.motion.is_empty())
            .map(|(p, o)| (p.key.clone(), o.id.clone(), o.motion.clone()))
            .collect();
        self.tokens = m.tokens.clone();
        self.slot_fonts = m
            .slot
            .iter()
            .filter(|s| s.kind == "font")
            .map(|s| (s.id.clone(), s.fallback.clone().unwrap_or_default()))
            .collect();
    }

    /// The `[motion]` times with those of the chosen options in their place (1.53).
    pub fn paced_ms(&self) -> [i32; 7] {
        let mut ms = self.motion_ms;
        for (key, id, times) in &self.motion_of {
            if self.params.iter().any(|p| p.key == *key && p.text == *id) {
                for (i, k) in MOTION_KEYS.iter().enumerate() {
                    if let Some(v) = times.get(*k) {
                        ms[i] = (*v).clamp(0, 10_000) as i32;
                    }
                }
            }
        }
        ms
    }
}

/// `Library`
#[derive(Clone)]
pub struct LibraryState {
    /// grouping modes (1.1)
    pub group_modes: Vec<Choice>,
    /// active grouping, empty = none
    pub group_by: String,
    /// sort direction is descending
    pub sort_desc: bool,
    /// games of the current view (a view list from `lco-view` in the hub)
    pub games: GameList,
    /// total games in the library
    pub total: i32,
    /// hidden games
    pub hidden_count: i32,
    /// still loading
    pub loading: bool,
    /// view id
    pub view_id: String,
    /// view title
    pub view_title: String,
    /// view subtitle
    pub view_subtitle: String,
    /// view kind
    pub view_kind: String,
    /// tabs
    pub tabs: Vec<Collection>,
    /// active tab
    pub active_tab: i32,
    /// every collection
    pub collections: Vec<Collection>,
    /// Home shelves
    pub shelves: Vec<Section>,
    /// recently played
    pub recent: GameList,
    /// favourites
    pub favourites: GameList,
    /// grouped view
    pub groups: Vec<Section>,
    /// index into `games`
    pub selected_index: i32,
    /// the selected game
    pub selected: GameDetail,
    /// there is a selected game
    pub has_selected: bool,
    /// sort id
    pub sort: String,
    /// sort label
    pub sort_label: String,
    /// sort modes
    pub sorts: Vec<Choice>,
    /// facets
    pub facets: Vec<Facet>,
    /// active filters
    pub filters: Vec<FilterChip>,
    /// 1.2: why the list is empty ("" = not empty / none); the Hub fills it
    pub empty_reason: String,
    /// 1.2: the action the empty state offers
    pub empty_action: String,
    /// 1.2: second line of the empty state
    pub empty_note: String,
    /// 1.2: the section that holds the selected game
    pub selected_section: String,
    /// 1.3: the index in `groups` of the section that holds the selected game; -1 when not
    /// grouped or nothing is selected (the host pushes where the rows are shown when `groups` is
    /// made of view lists)
    pub selected_section_index: i32,
    /// 1.3: the index of the selected game in that section's `games`; -1 when none
    pub selected_in_section: i32,
}

impl Default for LibraryState {
    fn default() -> LibraryState {
        LibraryState {
            group_modes: Default::default(),
            group_by: Default::default(),
            sort_desc: Default::default(),
            games: Default::default(),
            total: Default::default(),
            hidden_count: Default::default(),
            loading: Default::default(),
            view_id: Default::default(),
            view_title: Default::default(),
            view_subtitle: Default::default(),
            view_kind: Default::default(),
            tabs: Default::default(),
            active_tab: Default::default(),
            collections: Default::default(),
            shelves: Default::default(),
            recent: Default::default(),
            favourites: Default::default(),
            groups: Default::default(),
            selected_index: Default::default(),
            selected: Default::default(),
            has_selected: Default::default(),
            sort: Default::default(),
            sort_label: Default::default(),
            sorts: Default::default(),
            facets: Default::default(),
            filters: Default::default(),
            empty_reason: Default::default(),
            empty_action: Default::default(),
            empty_note: Default::default(),
            selected_section: Default::default(),
            selected_section_index: -1,
            selected_in_section: -1,
        }
    }
}

/// `Session`
#[derive(Clone, Default)]
pub struct SessionState {
    /// running games
    pub running: Vec<RunningInfo>,
    /// the Playing Now card
    pub primary: RunningInfo,
    /// launch splash
    pub splash: SplashInfo,
}

/// `Search`
#[derive(Clone, Default)]
pub struct SearchState {
    /// query text
    pub query: String,
    /// result rows
    pub results: GameList,
    /// total results
    pub result_count: i32,
    /// recent queries
    pub recent_queries: Vec<String>,
    /// scopes
    pub scopes: Vec<Choice>,
    /// active scope
    pub scope: String,
}

/// `Actions`
#[derive(Clone, Default)]
pub struct ActionsState {
    /// what the open menu is about: game | collection | section | none (empty = none)
    pub menu_target_kind: String,
    /// id of that target
    pub menu_target_id: String,
    /// buttons of the selected game
    pub game: Vec<ActionItem>,
    /// open menu
    pub menu: Vec<ActionItem>,
    /// menu title
    pub menu_title: String,
    /// menu depth
    pub menu_depth: i32,
    /// main menu
    pub main: Vec<ActionItem>,
    /// power menu
    pub power: Vec<ActionItem>,
    /// pause menu
    pub pause: Vec<ActionItem>,
    /// 1.2: "" | normal | running | hidden ("" = normal)
    pub menu_state: String,
}

/// `Dialog` and `Picker`
#[derive(Clone, Default)]
pub struct ModalState {
    /// dialog open
    pub dialog_open: bool,
    /// dialog content
    pub dialog: DialogSpec,
    /// picker open
    pub picker_open: bool,
    /// picker owner
    pub picker_owner: String,
    /// picker title
    pub picker_title: String,
    /// picker rows
    pub picker_items: Vec<Choice>,
    /// multi select
    pub picker_multi: bool,
    /// highlighted row
    pub picker_selected: i32,
}

/// `Themes`
#[derive(Clone, Default)]
pub struct ThemesState {
    /// installed themes
    pub installed: Vec<ThemeInfo>,
    /// active id
    pub active_id: String,
    /// variants of the active theme
    pub variants: Vec<Choice>,
    /// palettes of the active theme
    pub palettes: Vec<Choice>,
    /// font scale
    pub font_scale: f32,
    /// motion scale
    pub motion_scale: f32,
    /// diagnostics
    pub diagnostics: Vec<Diagnostic>,
    /// last error
    pub last_error: String,
    /// safe mode
    pub safe_mode: bool,
    /// dev mode
    pub dev_mode: bool,
    /// busy
    pub busy: bool,
    /// chosen variant
    pub variant_id: String,
    /// chosen palette
    pub palette_id: String,
    /// `Themes.slots` (1.9): the drop-in slots of the active theme
    pub slots: Vec<DropSlot>,
    /// the `api` the active theme declares ("1.0"); empty when unknown. Not pushed: it decides
    /// which hint glyph values the host may send (`lb+rb` is 1.1)
    pub active_api: String,
}

/// `Extensions`
#[derive(Clone, Default)]
pub struct ExtensionsState {
    /// installed
    pub installed: Vec<ExtensionInfo>,
    /// consent screen
    pub consent: ConsentSpec,
    /// last error
    pub last_error: String,
    /// 1.2: "on" | "off" | "recovered" | "read-only" ("" counts as "on"; the Hub fills it)
    pub host_state: String,
    /// 1.2: one durable line for the banner
    pub host_note: String,
}

/// `Presets` (1.2)
#[derive(Clone, Default)]
pub struct PresetsState {
    /// saved filters
    pub items: Vec<Preset>,
    /// active preset id
    pub active_id: String,
    /// the filter differs from the active preset
    pub dirty: bool,
    /// 1.21: the name of the active preset
    pub active_name: String,
}

/// `Manage` (1.2)
#[derive(Clone, Default)]
pub struct ManageState {
    /// tags | statuses | fields
    pub kind: String,
    /// page title
    pub title: String,
    /// rows
    pub items: Vec<ManagedItem>,
    /// selected row
    pub selected: i32,
    /// the Add row is offered
    pub can_add: bool,
    /// label of the Add row
    pub add_label: String,
}

/// `Rules` (1.2)
#[derive(Clone)]
pub struct RulesState {
    /// playlist name
    pub name: String,
    /// tree rows
    pub nodes: Vec<RuleNode>,
    /// -1 while computing
    pub match_count: i32,
    /// the rule as a sentence
    pub sentence: String,
    /// fields to pick
    pub fields: Vec<Choice>,
    /// sort key ("" = playlist default)
    pub sort: String,
    /// sortable fields
    pub sorts: Vec<Choice>,
    /// 0 = no limit
    pub limit: i32,
    /// unsaved changes
    pub dirty: bool,
    /// Save is possible
    pub can_save: bool,
    /// the error that blocks Save
    pub error: String,
    /// 1.22: the match count with its noun
    pub match_text: String,
    /// 1.22: the page title
    pub title_text: String,
    /// 1.22: the sort row value
    pub sort_text: String,
    /// 1.22: the limit row value
    pub limit_text: String,
}

impl Default for RulesState {
    fn default() -> RulesState {
        RulesState {
            name: String::new(),
            nodes: vec![],
            match_count: -1,
            sentence: String::new(),
            fields: vec![],
            sort: String::new(),
            sorts: vec![],
            limit: 0,
            dirty: false,
            can_save: false,
            error: String::new(),
            match_text: String::new(),
            title_text: String::new(),
            sort_text: String::new(),
            limit_text: String::new(),
        }
    }
}

/// `Input`
#[derive(Clone)]
pub struct InputState {
    /// `pad` | `keyboard` | `mouse`
    pub last_device: String,
    /// pad family
    pub pad_family: String,
    /// glyph set
    pub glyph_set: String,
    /// stick x
    pub right_stick_x: f32,
    /// stick y
    pub right_stick_y: f32,
    /// pad connected
    pub pad_connected: bool,
    /// `Input.down` (1.9): the button held down now ("" = none)
    pub down: String,
    /// `Input.pad-battery` (1.9): percent, -1 = none or not known
    pub pad_battery: i32,
    /// `Input.pad-battery-bars` (1.43): 0 to 3, -1 = no charge to draw
    pub pad_battery_bars: i32,
    /// `Input.pad-battery-text` (1.43): the charge in words, "" = not known
    pub pad_battery_text: String,
    /// `Input.pad-charging` (1.43)
    pub pad_charging: bool,
    /// `Input.pad-model` (1.44): which controller a picture shows, "" = not known
    pub pad_model: String,
}

impl Default for InputState {
    fn default() -> InputState {
        InputState {
            last_device: "keyboard".into(),
            pad_family: "xbox".into(),
            glyph_set: "xbox".into(),
            right_stick_x: 0.0,
            right_stick_y: 0.0,
            pad_connected: false,
            down: String::new(),
            pad_battery: -1,
            pad_battery_bars: -1,
            pad_battery_text: String::new(),
            pad_charging: false,
            pad_model: String::new(),
        }
    }
}

/// `System`
#[derive(Clone)]
pub struct SystemState {
    /// clock
    pub time_text: String,
    /// date
    pub date_text: String,
    /// 24 hour clock
    pub clock_24h: bool,
    /// -1 none
    pub battery_pct: i32,
    /// charging
    pub charging: bool,
    /// online
    pub net_ok: bool,
    /// -1 unknown
    pub volume: i32,
    /// user name
    pub user_name: String,
    /// initial
    pub user_initial: String,
    /// "" unknown, "wifi", "cable", "none" (1.57)
    pub net_kind: String,
    /// 0 to 3 on Wi-Fi (1.57)
    pub net_level: i32,
}

impl Default for SystemState {
    fn default() -> SystemState {
        SystemState {
            time_text: String::new(),
            date_text: String::new(),
            clock_24h: true,
            battery_pct: -1,
            charging: false,
            net_ok: true,
            volume: -1,
            user_name: String::new(),
            user_initial: String::new(),
            net_kind: String::new(),
            net_level: 0,
        }
    }
}

/// `Video`
#[derive(Clone)]
pub struct VideoState {
    /// playing
    pub active: bool,
    /// current frame
    pub frame: Image,
    /// width / height
    pub aspect: f32,
    /// 0..1
    pub fade: f32,
    /// slot
    pub slot: String,
    /// game
    pub game_key: String,
    /// kind
    pub kind: String,
    /// ready
    pub ready: bool,
    /// position
    pub position: f32,
}

impl Default for VideoState {
    fn default() -> VideoState {
        VideoState {
            active: false,
            frame: Image::default(),
            aspect: 1.7778,
            fade: 0.0,
            slot: String::new(),
            game_key: String::new(),
            kind: String::new(),
            ready: false,
            position: 0.0,
        }
    }
}

/// `Achievements`
#[derive(Clone)]
pub struct AchievementsState {
    /// services that can be signed in to (1.1)
    pub source_list: Vec<Choice>,
    /// `value` | `loading` | `unknown` | `signin` | `none`
    pub state: String,
    /// unlocked count
    pub unlocked: i32,
    /// total
    pub total: i32,
    /// percent
    pub percent: f32,
    /// items
    pub items: Vec<AchievementItem>,
    /// sources
    pub sources: String,
    /// from cache
    pub stale: bool,
}

impl Default for AchievementsState {
    fn default() -> AchievementsState {
        AchievementsState {
            source_list: vec![],
            state: "unknown".into(),
            unlocked: 0,
            total: 0,
            percent: 0.0,
            items: vec![],
            sources: String::new(),
            stale: false,
        }
    }
}

/// `Stats`
#[derive(Clone)]
pub struct StatsState {
    /// ranking of games (1.1)
    pub ranking: Vec<StatRank>,
    /// totals as fields (1.1)
    pub summary: Vec<Field>,
    /// range id
    pub range: String,
    /// ranges
    pub ranges: Vec<Choice>,
    /// metric id
    pub metric: String,
    /// metrics
    pub metrics: Vec<Choice>,
    /// total text
    pub total_text: String,
    /// x labels
    pub labels: Vec<String>,
    /// series
    pub series: Vec<StatSeries>,
    /// heat map
    pub heat: Vec<f32>,
    /// sessions
    pub sessions: Vec<SessionRow>,
}

impl Default for StatsState {
    fn default() -> StatsState {
        StatsState {
            ranking: vec![],
            summary: vec![],
            range: "30d".into(),
            ranges: vec![],
            metric: "playtime".into(),
            metrics: vec![],
            total_text: String::new(),
            labels: vec![],
            series: vec![],
            heat: vec![],
            sessions: vec![],
        }
    }
}

/// `Reader`
#[derive(Clone)]
pub struct ReaderState {
    /// open
    pub open: bool,
    /// title
    pub title: String,
    /// current page
    pub page_image: Image,
    /// page index
    pub page: i32,
    /// page count
    pub page_count: i32,
    /// zoom
    pub zoom: f32,
    /// fit mode
    pub fit: String,
    /// grid view
    pub grid: bool,
    /// thumbnails
    pub thumbnails: Vec<Image>,
    /// bookmarks
    pub marks: Vec<ReaderMark>,
    /// sources
    pub sources: Vec<Choice>,
}

impl Default for ReaderState {
    fn default() -> ReaderState {
        ReaderState {
            open: false,
            title: String::new(),
            page_image: Image::default(),
            page: 0,
            page_count: 0,
            zoom: 1.0,
            fit: "page".into(),
            grid: false,
            thumbnails: vec![],
            marks: vec![],
            sources: vec![],
        }
    }
}

/// `Attract`
#[derive(Clone)]
pub struct AttractState {
    /// active
    pub active: bool,
    /// mode
    pub mode: String,
    /// current item
    pub item: GameDetail,
    /// clock
    pub clock_text: String,
    /// seconds shown
    pub elapsed_s: i32,
    /// 1.61: the two layers of pictures, and the trailers' pictures in them
    pub lower: AttractLayer,
    pub upper: AttractLayer,
    pub lower_frame: Image,
    pub upper_frame: Image,
    /// 1.61: which of them is in front, and how long it takes until it is
    pub upper_shown: bool,
    pub blend_ms: i32,
    /// 1.61: black between two games
    pub covered: bool,
    /// 1.61: what is seen of the words
    pub name_shown: bool,
    pub name_ms: i32,
    pub clock_shown: bool,
    pub shade_shown: bool,
    pub keys_shown: bool,
    /// 1.61: where they stand, and how bright they are
    pub swapped: bool,
    pub light: f32,
    pub drift_x: f32,
    pub drift_y: f32,
    pub drift_ms: i32,
}

impl Default for AttractState {
    fn default() -> AttractState {
        AttractState {
            active: false,
            mode: "video".into(),
            item: GameDetail::default(),
            clock_text: String::new(),
            elapsed_s: 0,
            lower: AttractLayer::default(),
            upper: AttractLayer::default(),
            lower_frame: Image::default(),
            upper_frame: Image::default(),
            upper_shown: false,
            blend_ms: 1200,
            covered: false,
            name_shown: true,
            name_ms: 700,
            clock_shown: true,
            shade_shown: true,
            keys_shown: true,
            swapped: false,
            light: 1.0,
            drift_x: 0.0,
            drift_y: 0.0,
            drift_ms: 2000,
        }
    }
}

/// `Online` (1.6)
#[derive(Clone)]
pub struct OnlineState {
    /// lookups are possible
    pub available: bool,
    /// the user allowed them
    pub allowed: bool,
    /// trailers are wanted
    pub trailers: bool,
    /// being looked up
    pub busy: bool,
    /// the game
    pub game_key: String,
    /// -1 unknown
    pub players: i32,
    /// the same as text
    pub players_text: String,
    /// news
    pub news: Vec<NewsItem>,
    /// the whole screenshot
    pub shot: Image,
    /// there is one
    pub has_shot: bool,
    /// which
    pub shot_index: i32,
}

impl Default for OnlineState {
    fn default() -> OnlineState {
        OnlineState {
            available: false,
            allowed: false,
            trailers: true,
            busy: false,
            game_key: String::new(),
            players: -1,
            players_text: String::new(),
            news: vec![],
            shot: Image::default(),
            has_shot: false,
            shot_index: -1,
        }
    }
}

/// `Artwork` (1.6)
#[derive(Clone, Default)]
pub struct ArtworkState {
    /// the helper is there
    pub available: bool,
    /// the game
    pub game_key: String,
    /// its name
    pub title: String,
    /// kind shown
    pub kind: String,
    /// kinds
    pub kinds: Vec<Choice>,
    /// open vocabulary
    pub state: String,
    /// for the user
    pub message: String,
    /// pictures
    pub items: Vec<ArtItem>,
    /// there are more
    pub more: bool,
    /// the user chose this kind's picture
    pub chosen: bool,
}

/// `Decks` (1.6)
#[derive(Clone, Default)]
pub struct DecksState {
    /// `Decks.revision` (1.10): bumped by the hub when the ids made or wanted change
    pub revision: i32,
    /// ids made, ids wanted and not made yet (for `Decks.find`)
    pub known: (Vec<String>, Vec<String>),
    /// styles of decks
    pub decks: Vec<Choice>,
    /// styles of walls
    pub walls: Vec<Choice>,
    /// deck style
    pub deck: String,
    /// wall style
    pub wall: String,
    /// decks made
    pub items: Vec<DeckItem>,
    /// the wall
    pub wall_image: Image,
    /// there is one
    pub has_wall: bool,
    /// of this collection
    pub wall_id: String,
}

/// `Saves` (1.6)
#[derive(Clone, Default)]
pub struct SavesState {
    /// Ludusavi is there
    pub available: bool,
    /// the user wants backups
    pub enabled: bool,
    /// one is made when a game closes
    pub after_play: bool,
    /// the game
    pub game_key: String,
    /// its name there
    pub title: String,
    /// open vocabulary
    pub state: String,
    /// for the user
    pub message: String,
    /// something is being done
    pub busy: bool,
    /// the newest first
    pub backups: Vec<SaveBackup>,
}

/// `Music` (1.7)
#[derive(Clone, Default)]
pub struct MusicState {
    /// a music player is heard
    pub there: bool,
    pub playing: bool,
    /// a song is loaded
    pub song: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub has_cover: bool,
    pub cover: Image,
    /// "1:05", "3:07"
    pub at: String,
    pub full: String,
    /// 0 to 1
    pub part: f32,
    pub shuffle: bool,
    /// 0 none, 1 the list, 2 the song
    pub again: i32,
    pub has_volume: bool,
    pub volume: f32,
    /// playlists can be listed and played
    pub lists_available: bool,
    pub busy: bool,
    /// the playlist that is open ("": the playlists are listed)
    pub opened: String,
    pub items: Vec<MusicItem>,
    /// the music of a game plays now, and whose
    pub game_music: bool,
    pub game_key: String,
}

/// `Channels`, `Profile`, `Avatar` and `Creations` (1.8)
#[derive(Clone)]
pub struct FiguresState {
    pub channels: Vec<Channel>,
    pub current: i32,
    pub start: i32,
    pub name: String,
    pub initial: String,
    pub picture: Image,
    pub has_picture: bool,
    pub facts: Vec<Field>,
    pub last: Game,
    pub has_last: bool,
    pub available: bool,
    pub live: bool,
    pub tick: i32,
    pub revision: i32,
    pub aspect: f32,
    pub feet: f32,
    pub fill: f32,
    pub source: String,
    pub figure_name: String,
    pub credit: String,
    pub presets: Vec<AvatarPreset>,
    pub own: Vec<AvatarPreset>,
    pub past: Vec<AvatarPreset>,
    pub in_own: i32,
    pub shelf: Channel,
    /// 1.21: the fact in turn (empty text = none), whether there is a second one, the bubble, the two bars and the three rows
    pub fact: Field,
    pub fact_several: bool,
    /// 1.41: the fact in turn in words, and the lines of a small card about the user
    pub fact_line: String,
    pub card: Vec<Field>,
    pub says: String,
    pub bars: Vec<Field>,
    pub rows: Vec<ActionItem>,
    /// where the profile block's turn stands in `facts` (the host's, not pushed)
    pub fact_at: usize,
}

impl Default for FiguresState {
    fn default() -> Self {
        Self {
            channels: Vec::new(),
            current: 0,
            start: 0,
            name: String::new(),
            initial: String::new(),
            picture: Image::default(),
            has_picture: false,
            facts: Vec::new(),
            last: Game::default(),
            has_last: false,
            available: false,
            live: false,
            tick: 0,
            revision: 0,
            aspect: 0.44,
            feet: 0.79,
            fill: 0.68,
            source: "none".into(),
            figure_name: String::new(),
            credit: String::new(),
            presets: Vec::new(),
            own: Vec::new(),
            past: Vec::new(),
            in_own: 0,
            shelf: Channel::default(),
            fact: Field::default(),
            fact_several: false,
            fact_line: String::new(),
            card: Vec::new(),
            says: String::new(),
            bars: Vec::new(),
            rows: Vec::new(),
            fact_at: 0,
        }
    }
}

impl FiguresState {
    fn pp_facts(&self) -> Vec<lco_core::profile_page::Fact<'_>> {
        self.facts
            .iter()
            .map(|f| lco_core::profile_page::Fact {
                key: &f.key,
                text: &f.text,
                state: &f.state,
                num: f64::from(f.num),
            })
            .collect()
    }

    /// 1.21: the fact in turn, the two bars, the bubble and the rows, from the facts and the game that runs or was played last.
    /// The Hub has no `fact` or `motto` parameter: every fact turns, and the bubble only names the game that runs.
    pub fn derive(&mut self, running: Option<&str>, last: Option<&str>) {
        use lco_core::profile_page as pp;
        let (fact, several, bars, line, card) = {
            let f = self.pp_facts();
            let now = pp::fact_now(&f, "", self.fact_at);
            (
                now.and_then(|i| self.facts.get(i))
                    .cloned()
                    .unwrap_or_default(),
                pp::fact_several(&f, "", self.fact_at),
                pp::bars(&f),
                now.and_then(|i| f.get(i))
                    .map(pp::fact_line)
                    .unwrap_or_default(),
                pp::card(&f),
            )
        };
        self.fact = fact;
        self.fact_several = several;
        self.fact_line = line;
        self.card = card
            .into_iter()
            .map(|l| Field {
                key: l.key.into(),
                kind: "text".into(),
                state: "value".into(),
                text: l.value,
                secondary: l.word,
                progress: -1.0,
                ..Default::default()
            })
            .collect();
        self.bars = bars
            .iter()
            .map(|b| Field {
                key: b.key.into(),
                label: b.label.clone(),
                kind: "progress".into(),
                state: "value".into(),
                text: b.text.clone(),
                progress: b.progress,
                ..Default::default()
            })
            .collect();
        self.says = pp::says(running, "");
        self.rows = pp::profile_rows(running, last)
            .iter()
            .map(|r| ActionItem {
                id: r.id.into(),
                label: r.label.clone(),
                hint: r.value.clone(),
                enabled: r.enabled,
                ..Default::default()
            })
            .collect();
    }

    /// The profile block turned half way: on to the next fact.
    pub fn fact_next(&mut self) {
        let at = {
            let f = self.pp_facts();
            lco_core::profile_page::fact_after(&f, "", self.fact_at)
        };
        self.fact_at = at;
    }
}

/// 1.21 `GuideMenu`: the guide's lists, sorted from the rows (the Hub draws no guide; the lists are filled for a theme that does).
fn push_guide_menu(h: &mut ApiHost, main: &[ActionItem], power: &[ActionItem]) {
    use lco_core::guide_menu::{self as menu, Fact, HotRows, Slot, Wishes};
    fn fact(a: &ActionItem) -> Fact<'_> {
        Fact {
            id: &a.id,
            group: &a.group,
            hint: &a.hint,
            quit: a.quit,
        }
    }
    let mf: Vec<Fact> = main.iter().map(fact).collect();
    let pf: Vec<Fact> = power.iter().map(fact).collect();
    let l = menu::arrange(&mf, &pf, false, &HotRows::default(), &Wishes::default());
    let row = |sl: &Slot| -> Option<ActionItem> {
        let mut a = match sl {
            Slot::Main(i) => main[*i].clone(),
            Slot::Power(i) => power[*i].clone(),
            Slot::Quick => {
                return Some(ActionItem {
                    id: "quick".into(),
                    label: menu::quick_label(),
                    group: "quick".into(),
                    enabled: true,
                    sign: menu::sign("quick").into(),
                    ..Default::default()
                });
            }
            // 1.35, 1.53: the Hub has no hot settings and wishes for no menu, so the lists have no such place
            Slot::HotPlayer(_) | Slot::HotSystem(_) | Slot::PowerMenu => return None,
        };
        a.sign = menu::sign(&a.id).into();
        if menu::blank_icon(&a.group, &a.id, &a.hint) {
            a.icon.clear();
        }
        Some(a)
    };
    for (prop, list) in [
        ("player", &l.player),
        ("controllers", &l.controllers),
        ("system", &l.system),
    ] {
        let v: Vec<ActionItem> = list.iter().filter_map(row).collect();
        h.set_list("GuideMenu", prop, &v);
    }
    h.set("GuideMenu", "empty", &menu::empty_texts());
    h.set("GuideMenu", "quick-head", &menu::quick_label());
    h.set("GuideMenu", "shelf-empty", &menu::shelf_empty_texts());
    // 1.25: the Hub has no game that runs, so no Share tab: the tab line is the five names
    h.set_list("GuideMenu", "share", &Vec::<ActionItem>::new());
    h.set("GuideMenu", "share-name", &String::new());
}

/// 1.22: a collection with the text of its side panel.
fn collection_words(c: &Collection) -> Collection {
    Collection {
        side_text: lco_core::ui_words::collection_side_text(
            &c.kind_text,
            &c.count_text,
            &c.summary,
        ),
        ..c.clone()
    }
}

/// 1.22: a facet with the words of its row and the ends of its range after one step.
pub fn facet_words(f: &Facet) -> Facet {
    let [min_down, min_up, max_down, max_up] =
        lco_core::ui_words::range_ends(f.min, f.max, f.step, f.cur_min, f.cur_max);
    Facet {
        values: f
            .values
            .iter()
            .map(|v| FacetValue {
                shown_label: lco_core::ui_words::facet_value_label(v.unknown, &v.label),
                count_text: lco_core::ui_words::plain_count_or_dash(
                    i64::from(v.count),
                    v.has_count,
                ),
                ..v.clone()
            })
            .collect(),
        chosen_text: lco_core::ui_words::facet_chosen_text(
            f.ranged,
            f.min,
            f.max,
            f.cur_min,
            f.cur_max,
            f.step,
            i64::from(f.chosen_count),
        ),
        from_text: lco_core::ui_words::range_end_text(f.cur_min, f.step),
        to_text: lco_core::ui_words::range_end_text(f.cur_max, f.step),
        min_down,
        min_up,
        max_down,
        max_up,
        ..f.clone()
    }
}

/// `ChannelItem.sign` of every panel of the channels, from the same helper as the live host.
fn signed(channels: &[Channel]) -> Vec<Channel> {
    channels
        .iter()
        .map(|c| Channel {
            items: c
                .items
                .iter()
                .map(|i| ChannelItem {
                    sign: lco_core::sign::panel_sign(
                        &i.kind,
                        &i.id,
                        i.has_game,
                        &i.game.store,
                        &i.game.runner,
                    ),
                    ..i.clone()
                })
                .collect(),
            ..c.clone()
        })
        .collect()
}

/// Push the 1.8 globals (also from the figure host's news, outside a full refresh).
pub fn push_figures(h: &mut ApiHost, f: &FiguresState) {
    h.set_list("Channels", "list", &signed(&f.channels));
    h.set("Channels", "current", &f.current);
    h.set("Channels", "start", &f.start);
    // 1.9: no second level in the console (a "group" page is a NXE page): `services::push_channel_group` sets the six
    // group members (E3-4c). 1.21: no profile panel lines (the console draws its own words)
    // E3-5a: the Profile members (the lines, the name and the guide's tabs among them) are `services::push_profile`
    crate::services::push_profile(
        h,
        &crate::services::ProfileState {
            name: f.name.clone(),
            initial: f.initial.clone(),
            picture: f.picture.clone(),
            has_picture: f.has_picture,
            facts: f.facts.clone(),
            last: f.last.clone(),
            has_last: f.has_last,
            fact: f.fact.clone(),
            fact_several: f.fact_several,
            fact_line: f.fact_line.clone(),
            card: f.card.clone(),
            says: f.says.clone(),
            bars: f.bars.clone(),
            rows: f.rows.clone(),
        },
    );
    // E3-5f.1: the guide's tab names are the Hub's own line (Live's `guide_menu()` sends them under Live)
    h.set("GuideMenu", "tabs", &lco_core::guide_menu::tabs(&f.name));
    h.set(
        "GuideMenu",
        "all-tabs",
        &lco_core::share::all_tabs(&lco_core::guide_menu::tabs(&f.name), false),
    );
    // 1.27: the tabs by kind (the Hub has no running game, so no Share tab)
    h.set(
        "GuideMenu",
        "tab-list",
        &lco_core::guide_menu::tab_list(&f.name, false),
    );
    h.set(
        "GuideMenu",
        "tab-kinds",
        &lco_core::guide_menu::tab_kinds(false)
            .into_iter()
            .map(String::from)
            .collect::<Vec<String>>(),
    );
    h.set(
        "GuideMenu",
        "tab-empty",
        &lco_core::guide_menu::tab_empty(false),
    );
    // 1.29: the tab the guide opens on (the player's)
    let start = lco_core::guide_menu::tab_kinds(false)
        .iter()
        .position(|k| *k == "player")
        .unwrap_or(0) as i32;
    h.set("GuideMenu", "tab-start", &start);
    // 1.34: the Save gameplay dropdown of the Share tab (closed, no rows until the host fills them)
    h.set("GuideMenu", "share-open", &false);
    h.set_list("GuideMenu", "share-options", &Vec::<ActionItem>::new());
    // 1.39: the small menu of a row (none is open until the host opens one)
    h.set("GuideMenu", "menu-id", &String::new());
    h.set_list("GuideMenu", "menu-items", &Vec::<ActionItem>::new());
    // 1.49: the cards of the guide (a host that has something to tell fills them)
    h.set_list(
        "GuideMenu",
        "cards",
        &Vec::<super::mirror::GuideCard>::new(),
    );
    // 1.53: the card at the foot of a tab, and what stands beside a list (a host that has one fills it)
    h.set("GuideMenu", "foot", &super::mirror::GuideCard::default());
    h.set("Library", "side", &super::mirror::SideGame::default());
    h.set("Avatar", "available", &f.available);
    h.set("Avatar", "live", &f.live);
    h.set("Avatar", "tick", &f.tick);
    h.set("Avatar", "revision", &f.revision);
    h.set("Avatar", "aspect", &f.aspect);
    h.set("Avatar", "feet", &f.feet);
    h.set("Avatar", "fill", &f.fill);
    h.set("Avatar", "source", &f.source);
    h.set("Avatar", "name", &f.figure_name);
    h.set("Avatar", "credit", &f.credit);
    h.set_list("Avatar", "presets", &f.presets);
    h.set_list("Avatar", "own", &f.own);
    crate::services::push_creations(
        h,
        &crate::services::CreationsState {
            list: f.past.clone(),
            in_own: f.in_own,
            shelf: f.shelf.clone(),
        },
    );
}

/// `Scenery`: the picture behind the page and the logo over it, taken from the selected game.
#[derive(Clone, Default)]
pub struct SceneryState {
    /// `Scenery.key`
    pub key: String,
    /// `Scenery.art`
    pub art: Image,
    /// `Scenery.has-art`
    pub has_art: bool,
    /// `Scenery.art-revision`
    pub art_rev: i32,
    /// `Scenery.logo`
    pub logo: Image,
    /// `Scenery.has-logo`
    pub has_logo: bool,
    /// `Scenery.logo-revision`
    pub logo_rev: i32,
    /// `Scenery.logo-place`
    pub place: LogoPlace,
    /// `Scenery.cover-key` (1.56), written after the two below: it says whose they are
    pub cover_key: String,
    /// `Scenery.cover` (1.56)
    pub cover: Image,
    /// `Scenery.has-cover` (1.56)
    pub has_cover: bool,
}

/// Everything a theme can read.
#[derive(Clone, Default)]
pub struct ApiState {
    /// `Online`
    pub online: OnlineState,
    /// `Artwork`
    pub artwork: ArtworkState,
    /// `Decks`
    pub decks: DecksState,
    /// `Saves`
    pub saves: SavesState,
    /// `Music` (1.7)
    pub music: MusicState,
    /// `Channels`, `Profile`, `Avatar`, `Creations` (1.8)
    pub figures: FiguresState,
    /// `Lco`
    pub lco: LcoState,
    /// `Motion`, `Params`
    pub style: StyleState,
    /// `Scenery` (what the page behind shows; E3-2b.1)
    pub scenery: SceneryState,
    /// `GamePage` (1.17; E3-2b.2)
    pub game_page: crate::page::GamePageState,
    /// `WideCovers` (1.17; E3-2b.2)
    pub wide: crate::page::WideState,
    /// `Nav` roots (the stack itself is a [`NavState`])
    pub nav_roots: Vec<NavRoot>,
    /// `Library`
    pub library: LibraryState,
    /// `Session`
    pub session: SessionState,
    /// `Search`
    pub search: SearchState,
    /// `Actions`
    pub actions: ActionsState,
    /// `Dialog`, `Picker`
    pub modal: ModalState,
    /// `Toasts`
    pub toasts: Vec<ToastItem>,
    /// `Forms`
    pub form: Form,
    /// `Themes`
    pub themes: ThemesState,
    /// `Extensions`
    pub extensions: ExtensionsState,
    /// `Presets` (1.2)
    pub presets: PresetsState,
    /// `Manage` (1.2)
    pub manage: ManageState,
    /// `Rules` (1.2)
    pub rules: RulesState,
    /// `Input` (hints are computed)
    pub input: InputState,
    /// `System`
    pub system: SystemState,
    /// `Video`
    pub video: VideoState,
    /// `Panels.game`
    pub panels_game: Vec<Panel>,
    /// `Panels.page`
    pub panels_page: Vec<Panel>,
    /// `Achievements`
    pub achievements: AchievementsState,
    /// `Stats`
    pub stats: StatsState,
    /// `Reader`
    pub reader: ReaderState,
    /// `Attract`
    pub attract: AttractState,
    /// what the hint bar needs from the hub (not pushed to the theme)
    pub hint_facts: hints::HubFacts,
}

/// Push the `Nav` globals.
pub fn push_nav(h: &mut ApiHost, nav: &NavState, roots: &[NavRoot]) {
    let v = nav.view();
    h.set("Nav", "route", &v.route);
    h.set("Nav", "params", &v.params);
    h.set("Nav", "previous-route", &v.previous_route);
    h.set("Nav", "action", &v.action.to_string());
    h.set("Nav", "stack-depth", &v.stack_depth);
    h.set("Nav", "can-back", &v.can_back);
    h.set("Nav", "layer", &v.layer);
    h.set("Nav", "layer-params", &v.layer_params);
    h.set_list("Nav", "roots", roots);
    // 1.9: the console has no pages of its own, no exit animation and no lco-focus(): the members stay at their start
    h.set(
        "Nav",
        "root-index",
        &roots.iter().position(|r| r.active).map_or(-1, |i| i as i32),
    );
    // P7 (E3-2b.1): the page, the focus count and the place an exit plays over
    h.set("Nav", "page", &v.page);
    h.set("Nav", "focus-gen", &v.focus_gen);
    h.set("Nav", "leaving", &v.leaving.route);
    h.set("Nav", "leaving-params", &v.leaving.params);
    h.set("Nav", "leaving-page", &v.leaving.page);
}

/// Push `TextEntry` from the model (the keyboard rows are rebuilt from the model).
pub fn push_text_entry(h: &mut ApiHost, t: &TextEntry) {
    h.set("TextEntry", "active", &t.active());
    h.set("TextEntry", "owner", &t.owner().to_string());
    h.set("TextEntry", "title", &t.title().to_string());
    h.set("TextEntry", "value", &t.display_value());
    h.set("TextEntry", "placeholder", &t.placeholder().to_string());
    h.set("TextEntry", "layout", &t.layout().as_str().to_string());
    h.set("TextEntry", "secret", &t.secret());
    h.set("TextEntry", "cursor", &(t.cursor() as i32));
    h.set("TextEntry", "before-cursor", &t.display_before_cursor());
    h.set("TextEntry", "max-length", &(t.max_length() as i32));
    h.set("TextEntry", "shift", &t.shift());
    h.set("TextEntry", "caps", &t.caps());
    h.set("TextEntry", "page", &t.page().as_str().to_string());
    h.set_list("TextEntry", "keys", &t.keys());
    // 1.21: the typing keys alone and the six keys at the sides, from the host's rule
    h.set_list("TextEntry", "pad-grid", &t.pad_grid());
    h.set_list("TextEntry", "side-keys", &t.side_keys());
    // 1.49: the same in the order of a typewriter
    h.set_list("TextEntry", "type-grid", &t.type_grid());
    h.set("TextEntry", "error", &t.error().to_string());
    // 1.2: suggestions, the multiline flag and the hint of the owner
    h.set_list("TextEntry", "suggestions", t.suggestions());
    h.set("TextEntry", "multiline", &t.multiline());
    h.set("TextEntry", "hint", &t.hint().to_string());
    // 1.19: the console's keyboard never types into a web page, so its accept key keeps the theme's own word
    h.set("TextEntry", "done-label", &String::new());
}

impl ApiState {
    /// The game lists' copies for whole-list reads go (a cover or a patched row changed what a
    /// read shows); nothing is rebuilt until one is read.
    pub fn invalidate_lists(&mut self) {
        let l = &mut self.library;
        for g in [&mut l.games, &mut l.recent, &mut l.favourites] {
            g.invalidate();
        }
        for s in l.shelves.iter_mut().chain(l.groups.iter_mut()) {
            s.games.invalidate();
        }
        self.search.results.invalidate();
    }

    /// Take `Scenery` from the selected game (and tell the logo editor how big its picture is). Called before `push`.
    /// The game's picture shows where `lco_core::logo_places::hero_shows` says (by the theme's `game-art` setting, the page
    /// and the row in front), as the NXE host decides it. A category's wall and the wide pictures are the NXE host's
    /// (E3-4 picture service): the Hub leaves them blank.
    pub fn sync_scenery(&mut self, h: &ApiHost, nav: &NavState) {
        let sel = &self.library.selected;
        let m = &sel.media;
        let art_setting = self
            .style
            .params
            .iter()
            .find(|p| p.key == "game-art")
            .map(|p| p.text.as_str())
            .unwrap_or_default();
        let channel = usize::try_from(self.figures.current)
            .ok()
            .and_then(|i| self.figures.channels.get(i))
            .map(|c| c.id.as_str())
            .unwrap_or_default();
        let front = nav.route() == "home"
            && matches!(nav.page(), "" | "group")
            && lco_core::logo_places::hero_shows(art_setting, nav.page(), "", channel);
        let own = front && self.library.has_selected && !sel.game.key.is_empty();
        let key = if own {
            format!("game:{}", sel.game.key)
        } else {
            String::new()
        };
        let (art, has_art) = if own && m.has_hero {
            (m.hero.clone(), true)
        } else {
            (Image::default(), false)
        };
        let (logo, has_logo) = if own && m.has_logo {
            (m.logo.clone(), true)
        } else {
            (Image::default(), false)
        };
        // the wide picture of the game in front goes into one of the three slots (`lco_core::wide_slots`). The place is the
        // front row's `at`: on the home page that is `Channels.list[current]`, as in the NXE host. A group page's row is
        // `Channels.sub`, which this host does not fill, so there is no place to name.
        if own && m.has_banner && nav.page().is_empty() {
            let at = usize::try_from(self.figures.current)
                .ok()
                .and_then(|i| self.figures.channels.get(i))
                .map_or(0, |c| usize::try_from(c.at).unwrap_or(0));
            self.wide.front(&sel.game.key, &m.banner, at);
        }
        let sc = &mut self.scenery;
        if sc.key != key || sc.art != art || sc.has_art != has_art {
            sc.art_rev = sc.art_rev.wrapping_add(1).max(0);
        }
        if sc.key != key || sc.logo != logo || sc.has_logo != has_logo {
            sc.logo_rev = sc.logo_rev.wrapping_add(1).max(0);
        }
        let place = h.logo_place_of(if own { &sel.game.key } else { "" });
        let size = logo.size();
        let picture =
            (has_logo && size.width > 0).then_some((size.width as i64, size.height as i64));
        h.logo_with(|w| w.set_picture(picture));
        *sc = SceneryState {
            key,
            art,
            has_art,
            art_rev: sc.art_rev,
            logo,
            has_logo,
            logo_rev: sc.logo_rev,
            place,
            // (made by the host itself: nothing here says otherwise)
            cover_key: std::mem::take(&mut sc.cover_key),
            cover: std::mem::take(&mut sc.cover),
            has_cover: sc.has_cover,
        };
    }

    fn push_scenery(&self, h: &mut ApiHost) {
        // E3-5b.1: the same push any host with this global makes (`page_family`)
        crate::page_family::push_scenery_state(h, &self.scenery);
    }

    /// Push every property of every global. Cheap when nothing changed (scalars are compared,
    /// lists are updated in place).
    pub fn push(&self, h: &mut ApiHost, nav: &NavState, text: &TextEntry) {
        self.push_scenery(h);
        self.push_page(h);
        crate::logo::push_logo_editor(h);
        self.push_lco(h);
        self.push_style(h);
        push_nav(h, nav, &self.nav_roots);
        self.push_library(h);
        self.push_session(h);
        self.push_search(h);
        push_text_entry(h, text);
        self.push_actions(h);
        self.push_modal(h);
        // the words and the pin the themes used to work out (1.21)
        let toasts: Vec<ToastItem> = self
            .toasts
            .iter()
            .map(|t| ToastItem {
                shown: lco_core::ui_words::toast_shown(&t.text, t.progress),
                pinned: lco_core::ui_words::toast_pinned(&t.id),
                ..t.clone()
            })
            .collect();
        h.set_list("Toasts", "items", &toasts);
        // 1.49: this filler keeps no list of what came by itself
        h.set_list_fresh("Toasts", "history", &Vec::<ToastItem>::new());
        h.set("Toasts", "unseen", &0i32);
        h.set("Toasts", "quiet", &false);
        h.set("Forms", "current", &self.form);
        self.push_themes(h);
        // 1.21: the words of the page, from the host
        let installed: Vec<ExtensionInfo> = self
            .extensions
            .installed
            .iter()
            .map(worded_extension)
            .collect();
        h.set_list("Extensions", "installed", &installed);
        // (the tab that has any)
        let community = !installed.iter().any(|x| x.official);
        let shown: Vec<_> = installed.iter().filter(|x| x.official != community).cloned().collect();
        h.set_list("Extensions", "tabs", &["Official".to_string(), "Community".to_string()]);
        h.set("Extensions", "tab", &i32::from(community));
        h.set_list("Extensions", "shown", &shown);
        h.set(
            "Extensions",
            "empty-text",
            &lco_core::ui_words::extensions_empty_text(
                &self.extensions.host_note,
                &self.extensions.host_state,
            ),
        );
        h.set("Extensions", "consent", &self.extensions.consent);
        h.set("Extensions", "last-error", &self.extensions.last_error);
        h.set(
            "Extensions",
            "host-state",
            &if self.extensions.host_state.is_empty() {
                "on".to_string()
            } else {
                self.extensions.host_state.clone()
            },
        );
        h.set("Extensions", "host-note", &self.extensions.host_note);
        self.push_organize(h);
        let zr = h_zone_and_running(h, self);
        self.push_input(h, nav, &zr);
        self.push_system(h);
        self.push_video(h);
        h.set_list("Panels", "game", &worded_panels(&self.panels_game));
        h.set_list("Panels", "page", &worded_panels(&self.panels_page));
        self.push_rest(h);
    }

    fn push_lco(&self, h: &mut ApiHost) {
        let l = &self.lco;
        h.set("Lco", "api-major", &1i32);
        h.set("Lco", "api-minor", &(lco_themes::vocab::API_MINOR as i32));
        h.set_list("Lco", "features", &l.features);
        h.set("Lco", "app-version", &l.app_version);
        h.set(
            "Lco",
            "locale",
            &if l.locale.is_empty() {
                "en".to_string()
            } else {
                l.locale.clone()
            },
        );
        h.set("Lco", "rtl", &l.rtl);
        h.set("Lco", "screen-w", &l.screen_w);
        h.set("Lco", "screen-h", &l.screen_h);
        let scale = if l.screen_h > 0.0 {
            l.screen_h / 1080.0
        } else {
            1.0
        };
        h.set("Lco", "scale", &scale);
        h.set("Lco", "dev-mode", &l.dev_mode);
        h.set("Lco", "preview", &l.preview);
        h.set("Lco", "revision", &l.revision);
        h.set("Lco", "design-height", &l.design_height);
        h.set("Lco", "design-width", &l.design_width);
        h.set("Lco", "overlay", &l.overlay);
        h.set("Lco", "starting", &l.starting);
        h.set("Lco", "returning", &l.returning);
        h.set("Lco", "arriving", &l.arriving);
        h.set("Lco", "entering", &l.entering);
        h.know_features(&l.features);
    }

    fn push_style(&self, h: &mut ApiHost) {
        let s = &self.style;
        h.set("Motion", "scale", &s.motion_scale);
        h.set("Motion", "reduced", &(s.motion_scale <= 0.0));
        h.set("Motion", "idle", &s.idle);
        h.set(
            "Params",
            "aspect",
            &params_aspect(self.lco.screen_w, self.lco.screen_h, &s.aspects),
        );
        h.set_list("Params", "items", &s.params);
        h.know_params(&s.params);
        h.know_param_options(&s.param_options);
        h.set("Params", "revision", &s.params_revision);
        h.set("Params", "variant", &s.variant);
        h.set("Params", "palette", &s.palette);
        h.set(
            "Params",
            "font-scale",
            &s.font_scale
                .clamp(FONT_SCALE_MIN as f32, FONT_SCALE_MAX as f32),
        );
        let ms = s.paced_ms();
        for (i, k) in [
            "focus-ms",
            "move-ms",
            "panel-ms",
            "page-ms",
            "leave-ms",
            "stagger-ms",
            "hero-ms",
        ]
        .iter()
        .enumerate()
        {
            h.set("Motion", k, &ms[i]);
        }
        for (i, k) in ["focus-curve", "panel-curve", "page-curve"]
            .iter()
            .enumerate()
        {
            h.set("Motion", k, &s.curves[i]);
        }
        h.know_slot_fonts(s.slot_fonts.clone());
        self.push_tokens(h);
    }

    /// `Tokens` (1.9): what theme.toml's `[tokens]` says; the rest keeps the contract's defaults. Colours are `#rrggbb[aa]`, sizes
    /// are the design's pixels (times `Lco.px`), weights and `lift` plain numbers, a family a name or `slot:<id>`.
    fn push_tokens(&self, h: &mut ApiHost) {
        let l = &self.lco;
        let (sw, sh) = (
            if l.screen_w > 100.0 {
                l.screen_w
            } else {
                1920.0
            },
            if l.screen_h > 100.0 {
                l.screen_h
            } else {
                1080.0
            },
        );
        let dh = l.design_height.max(1) as f32;
        let px = if l.design_width > 0 {
            (sh / dh).min(sw / l.design_width as f32)
        } else {
            sh / dh
        };
        for (k, v) in &self.style.tokens {
            let k = k.replace('_', "-");
            if let Some(t) = v.as_str() {
                if t.starts_with('#') {
                    if let Some(c) = super::value::parse_hex_color(t) {
                        h.set("Tokens", &k, &c);
                    }
                } else {
                    let fam = match t.strip_prefix("slot:") {
                        Some(id) => self.style.slot_fonts.get(id).cloned().unwrap_or_default(),
                        None => t.to_string(),
                    };
                    h.set("Tokens", &k, &fam);
                }
            } else if let Some(n) = v.as_f64() {
                let n = n as f32;
                match k.as_str() {
                    "weight" | "weight-strong" | "weight-title" => h.set("Tokens", &k, &(n as i32)),
                    "lift" => h.set("Tokens", &k, &n),
                    _ => h.set("Tokens", &k, &(n * px)),
                }
            }
        }
    }

    fn push_library(&self, h: &mut ApiHost) {
        let l = &self.library;
        h.set_game_list("Library", "games", &l.games);
        h.set("Library", "total", &l.total);
        h.set("Library", "hidden-count", &l.hidden_count);
        h.set("Library", "loading", &l.loading);
        h.set("Library", "view-id", &l.view_id);
        h.set("Library", "view-title", &l.view_title);
        // 1.21: the pages of the guide's Quick launch shelf are named for the view
        let shelves: Vec<ActionItem> = lco_core::guide_menu::shelves(&l.view_title)
            .into_iter()
            .map(|(label, icon)| ActionItem {
                label,
                icon: icon.into(),
                ..Default::default()
            })
            .collect();
        h.set_list("GuideMenu", "shelves", &shelves);
        h.set("Library", "view-subtitle", &l.view_subtitle);
        h.set("Library", "view-kind", &l.view_kind);
        // keyed by id (spec 9): a category added or removed is one insert or removal
        let tabs: Vec<Collection> = l.tabs.iter().map(collection_words).collect();
        h.set_keyed_list("Library", "tabs", &tabs, |c| c.id.clone());
        h.set("Library", "active-tab", &l.active_tab);
        let collections: Vec<Collection> = l.collections.iter().map(collection_words).collect();
        h.set_keyed_list("Library", "collections", &collections, |c| c.id.clone());
        h.set_sections("Library", "shelves", &l.shelves);
        h.set_game_list("Library", "recent", &l.recent);
        h.set_game_list("Library", "favourites", &l.favourites);
        h.set_sections("Library", "groups", &l.groups);
        h.set_selected(&l.selected, l.has_selected);
        h.set_selection_index(l.selected_index);
        h.set("Library", "sort", &l.sort);
        h.set("Library", "sort-label", &l.sort_label);
        h.set_list("Library", "sorts", &l.sorts);
        let facets: Vec<Facet> = l.facets.iter().map(facet_words).collect();
        h.set_list("Library", "facets", &facets);
        h.set_list("Library", "filters", &l.filters);
        h.set_list("Library", "group-modes", &l.group_modes);
        h.set(
            "Library",
            "group-by",
            &if l.group_by.is_empty() {
                "none".to_string()
            } else {
                l.group_by.clone()
            },
        );
        h.set("Library", "sort-desc", &l.sort_desc);
        // 1.22: the direction word and the rows the pickers stand on
        h.set(
            "Library",
            "sort-dir-text",
            &lco_core::ui_words::sort_dir_text(l.sort_desc),
        );
        let sort_ids: Vec<&str> = l.sorts.iter().map(|c| c.id.as_str()).collect();
        h.set(
            "Library",
            "sort-index",
            &lco_core::ui_words::index_of_id(&sort_ids, &l.sort),
        );
        let group_ids: Vec<&str> = l.group_modes.iter().map(|c| c.id.as_str()).collect();
        h.set(
            "Library",
            "group-index",
            &lco_core::ui_words::group_index(&group_ids, &l.group_by),
        );
        h.set("Library", "empty-reason", &l.empty_reason);
        h.set("Library", "empty-action", &l.empty_action);
        h.set("Library", "empty-note", &l.empty_note);
        // 1.21: the words the theme used to work out
        let w = lco_core::ui_words::view_count_text(&l.view_title, l.total as i64);
        h.set("Library", "view-count-text", &w);
        let labels: Vec<String> = l.filters.iter().map(|f| f.label.clone()).collect();
        h.set(
            "Library",
            "filter-summary",
            &lco_core::ui_words::filter_summary(&labels),
        );
        let w = lco_core::ui_words::library_empty_text(&l.empty_reason, &l.empty_note);
        h.set("Library", "empty-text", &w);
        let w = lco_core::ui_words::empty_action_label(&l.empty_action);
        h.set("Library", "empty-action-label", &w);
        h.set("Library", "selected-section", &l.selected_section);
        // 1.3, in the same step as `groups` and `selected-section` (spec 3.3)
        h.set_section_selection(l.selected_section_index, l.selected_in_section);
        // 1.21: the rows of the games list, and the collections a list of them shows
        h.set_rows(
            l.groups.iter().map(|s| s.games.len()).collect(),
            l.games.len(),
        );
        let list = if l.collections.is_empty() {
            &tabs
        } else {
            &collections
        };
        h.set_keyed_list("Library", "collection-list", list, |c| c.id.clone());
    }

    /// The 1.2 globals `Presets`, `Manage` and `Rules` (inert until the ui agent fills them, M2).
    fn push_organize(&self, h: &mut ApiHost) {
        let p = &self.presets;
        let presets: Vec<Preset> = p
            .items
            .iter()
            .map(|x| Preset {
                count_text: lco_core::ui_words::plain_count_or_dash(
                    i64::from(x.count),
                    x.has_count,
                ),
                ..x.clone()
            })
            .collect();
        h.set_list("Presets", "items", &presets);
        h.set("Presets", "active-id", &p.active_id);
        h.set("Presets", "dirty", &p.dirty);
        h.set("Presets", "active-name", &p.active_name);
        h.set(
            "Presets",
            "overwrite-text",
            &lco_core::ui_words::presets_overwrite_text(&p.active_name),
        );
        let m = &self.manage;
        h.set("Manage", "kind", &m.kind);
        h.set("Manage", "title", &m.title);
        let managed: Vec<ManagedItem> = m
            .items
            .iter()
            .map(|x| ManagedItem {
                side_text: lco_core::ui_words::managed_side_text(
                    &x.id,
                    &x.count_text,
                    &x.detail,
                    &x.flag_text,
                    &x.summary,
                ),
                ..x.clone()
            })
            .collect();
        h.set_list("Manage", "items", &managed);
        h.set("Manage", "selected", &m.selected);
        h.set("Manage", "can-add", &m.can_add);
        h.set("Manage", "add-label", &m.add_label);
        let r = &self.rules;
        h.set("Rules", "name", &r.name);
        h.set_list("Rules", "nodes", &r.nodes);
        h.set("Rules", "match-count", &r.match_count);
        h.set("Rules", "sentence", &r.sentence);
        h.set_list("Rules", "fields", &r.fields);
        h.set("Rules", "sort", &r.sort);
        h.set_list("Rules", "sorts", &r.sorts);
        h.set("Rules", "limit", &r.limit);
        h.set("Rules", "dirty", &r.dirty);
        h.set("Rules", "can-save", &r.can_save);
        h.set("Rules", "error", &r.error);
        h.set("Rules", "match-text", &r.match_text);
        h.set("Rules", "title-text", &r.title_text);
        h.set("Rules", "sort-text", &r.sort_text);
        h.set("Rules", "limit-text", &r.limit_text);
    }

    fn push_session(&self, h: &mut ApiHost) {
        let s = &self.session;
        h.set_list("Session", "running", &s.running);
        h.set("Session", "has-running", &!s.running.is_empty());
        h.set("Session", "primary", &s.primary);
        h.set(
            "Session",
            "splash",
            &SplashInfo {
                line: lco_core::ui_words::splash_line(
                    &s.splash.message,
                    s.splash.slow,
                    s.splash.active,
                ),
                ..s.splash.clone()
            },
        );
    }

    fn push_search(&self, h: &mut ApiHost) {
        let s = &self.search;
        h.set("Search", "query", &s.query);
        h.set_game_list("Search", "results", &s.results);
        h.set("Search", "result-count", &s.result_count);
        // 1.21
        let w = lco_core::ui_words::search_count_text(&s.query, s.result_count as i64);
        h.set("Search", "count-text", &w);
        h.set(
            "Search",
            "empty-text",
            &lco_core::ui_words::search_empty_text(&s.query),
        );
        h.set_list("Search", "recent-queries", &s.recent_queries);
        h.set_list("Search", "scopes", &s.scopes);
        h.set("Search", "scope", &s.scope);
    }

    fn push_actions(&self, h: &mut ApiHost) {
        let a = &self.actions;
        h.set_list("Actions", "game", &a.game);
        h.set_list("Actions", "menu", &a.menu);
        h.set("Actions", "menu-title", &a.menu_title);
        let g = &self.library.selected.game;
        h.set(
            "Actions",
            "menu-subtitle",
            &lco_core::ui_words::menu_subtitle(
                &a.menu_target_kind,
                &a.menu_target_id,
                &g.key,
                &g.subtitle,
            ),
        );
        h.set("Actions", "menu-depth", &a.menu_depth);
        h.set(
            "Actions",
            "menu-target-kind",
            &if a.menu_target_kind.is_empty() {
                "none".to_string()
            } else {
                a.menu_target_kind.clone()
            },
        );
        h.set("Actions", "menu-target-id", &a.menu_target_id);
        h.set_list("Actions", "main", &a.main);
        h.set_list("Actions", "power", &a.power);
        h.set_list("Actions", "pause", &a.pause);
        h.set("Actions", "menu-state", &a.menu_state);
        // 1.21: the lines of the dashboard's game tile and the note of an empty news list, from the helpers of the live host
        let empty = lco_core::ui_words::game_empty_note(self.online.busy, self.online.allowed);
        h.set("GamePage", "empty-note", &empty);
        if self.library.has_selected {
            h.set(
                "GamePage",
                "start-line",
                &lco_core::ui_words::start_line(lco_core::ui_words::play_label(g.running), &g.name),
            );
            let word = lco_core::ui_words::play_word(g.running, !g.last_played_text.is_empty());
            h.set("GamePage", "play-label", &word.to_string());
            h.set(
                "GamePage",
                "start-second",
                &lco_core::ui_words::start_second(
                    i64::from(g.playtime_s),
                    &g.playtime_text,
                    &lco_core::ui_words::game_last_text(&g.last_played_text),
                ),
            );
        } else {
            h.set("GamePage", "start-line", &String::new());
            h.set("GamePage", "play-label", &String::new());
            h.set("GamePage", "start-second", &String::new());
        }
        // 1.33: the Mods slot is an extension's to fill (the live host asks the mod managers); this filler has none
        h.set("GamePage", "mods-state", &"none".to_string());
        h.set("GamePage", "mods-text", &String::new());
        h.set("GamePage", "mods-detail", &String::new());
        h.set("GamePage", "mods-id", &String::new());
        h.set("GamePage", "mods-button", &false);
        push_guide_menu(h, &a.main, &a.power);
    }

    fn push_modal(&self, h: &mut ApiHost) {
        let m = &self.modal;
        h.set("Dialog", "open", &m.dialog_open);
        h.set("Dialog", "spec", &m.dialog);
        h.set("Picker", "open", &m.picker_open);
        h.set("Picker", "owner", &m.picker_owner);
        h.set("Picker", "title", &m.picker_title);
        h.set(
            "Picker",
            "empty-text",
            &lco_core::ui_words::tr(lco_core::ui_words::EMPTY_TEXT),
        );
        h.set_list("Picker", "items", &m.picker_items);
        h.set("Picker", "multi", &m.picker_multi);
        h.set("Picker", "selected", &m.picker_selected);
    }

    fn push_themes(&self, h: &mut ApiHost) {
        let t = &self.themes;
        h.set_list("Themes", "installed", &t.installed);
        h.set("Themes", "active-id", &t.active_id);
        h.set("Themes", "variant-id", &t.variant_id);
        h.set("Themes", "palette-id", &t.palette_id);
        h.set_list("Themes", "variants", &t.variants);
        h.set_list("Themes", "palettes", &t.palettes);
        h.set(
            "Themes",
            "font-scale",
            &t.font_scale
                .clamp(FONT_SCALE_MIN as f32, FONT_SCALE_MAX as f32),
        );
        h.set("Themes", "motion-scale", &t.motion_scale);
        h.set(
            "Themes",
            "font-scale-text",
            &lco_core::ui_words::font_scale_text(f64::from(
                t.font_scale
                    .clamp(FONT_SCALE_MIN as f32, FONT_SCALE_MAX as f32),
            )),
        );
        h.set(
            "Themes",
            "motion-scale-text",
            &lco_core::ui_words::motion_scale_text(f64::from(t.motion_scale)),
        );
        let diagnostics: Vec<Diagnostic> = t
            .diagnostics
            .iter()
            .map(|d| Diagnostic {
                line_text: lco_core::ui_words::diagnostic_line(
                    &d.file,
                    i64::from(d.line),
                    &d.message,
                ),
                ..d.clone()
            })
            .collect();
        h.set_list("Themes", "diagnostics", &diagnostics);
        // 1.21: the picker's cursor (the first active theme) and the messages about that theme
        let active: Vec<bool> = t.installed.iter().map(|i| i.active).collect();
        let at = lco_core::profile_page::active_theme_index(&active);
        let id = t.installed.get(at).map(|i| i.id.as_str()).unwrap_or("");
        h.set("Themes", "active-index", &(at as i32));
        let said: Vec<Diagnostic> = t
            .diagnostics
            .iter()
            .filter(|d| lco_core::profile_page::is_active_message(id, &d.theme_id, &d.level))
            .map(|d| Diagnostic {
                line_text: lco_core::ui_words::diagnostic_line(
                    &d.file,
                    i64::from(d.line),
                    &d.message,
                ),
                ..d.clone()
            })
            .collect();
        h.set_list("Themes", "active-messages", &said);
        h.set("Themes", "last-error", &t.last_error);
        h.set("Themes", "safe-mode", &t.safe_mode);
        h.set("Themes", "dev-mode", &t.dev_mode);
        h.set("Themes", "busy", &t.busy);
        h.set_list("Themes", "slots", &t.slots);
    }

    /// The button prompts of `Input.hints`, worked out from the state (the A prompt follows
    /// `Actions.game[0]`: its label and whether it is enabled).
    pub fn input_hints(&self, nav: &NavState, zone: &str, running: bool) -> Vec<Hint> {
        let v = nav.view();
        let sel = &self.library.selected.game;
        let hf = &self.hint_facts;
        let owner = self.modal.picker_owner.as_str();
        let mut hs = hints::hints_for(
            &v.route,
            &v.layer,
            zone,
            hints::GameFacts {
                // the search page's grid holds its results, not the library's selection
                has_game: if v.route == "search" {
                    !self.search.results.is_empty()
                } else {
                    self.library.has_selected
                },
                menu_tab: hf.menu_tab,
                undo_pending: hf.undo_pending,
                lb_rb_roots: hf.lb_rb_roots,
                empty_action: self.library.empty_action.clone(),
                manage_open: !v.params.starts_with("organizer:"),
                picker_multi: self.modal.picker_multi || zone == "picker-multi",
                picker_returns: owner.starts_with("form:organize:") || owner.starts_with("rules-"),
                can_save: self.form.can_save,
                running,
                favourite: self.library.has_selected && sel.favourite,
                installed: !self.library.has_selected || sel.installed,
                a_label: self
                    .actions
                    .game
                    .first()
                    .map_or(String::new(), |a| a.label.clone()),
                a_enabled: self.actions.game.first().is_some_and(|a| a.enabled),
                variants: self.themes.variants.len() > 1,
            },
        );
        if matches!(v.route.as_str(), "library" | "collection" | "hidden")
            && v.layer == "none"
            && !self.library.sort_label.is_empty()
            && let Some(x) = hs.iter_mut().find(|x| x.glyph == "x")
        {
            // the active sort stays visible: "Sort: Name"
            x.label = format!("Sort: {}", self.library.sort_label);
        }
        hints::for_api(hs, &self.themes.active_api)
    }

    fn push_input(&self, h: &mut ApiHost, nav: &NavState, (zone, running): &(String, bool)) {
        let i = &self.input;
        h.set("Input", "last-device", &i.last_device);
        h.set("Input", "pad-family", &i.pad_family);
        h.set("Input", "glyph-set", &i.glyph_set);
        let hs = self.input_hints(nav, zone, *running);
        h.set_list("Input", "hints", &hs);
        h.set("Input", "right-stick-x", &i.right_stick_x.clamp(-1.0, 1.0));
        h.set("Input", "right-stick-y", &i.right_stick_y.clamp(-1.0, 1.0));
        h.set("Input", "pad-connected", &i.pad_connected);
        h.set("Input", "down", &i.down);
        h.set("Input", "pad-battery", &i.pad_battery);
        h.set("Input", "pad-battery-bars", &i.pad_battery_bars);
        h.set("Input", "pad-battery-text", &i.pad_battery_text);
        h.set("Input", "pad-charging", &i.pad_charging);
        h.set("Input", "pad-model", &i.pad_model);
    }

    fn push_system(&self, h: &mut ApiHost) {
        let s = &self.system;
        h.set("System", "time-text", &s.time_text);
        h.set("System", "date-text", &s.date_text);
        h.set("System", "clock-24h", &s.clock_24h);
        h.set("System", "battery-pct", &s.battery_pct);
        h.set("System", "charging", &s.charging);
        h.set("System", "net-ok", &s.net_ok);
        h.set("System", "volume", &s.volume);
        h.set("System", "user-name", &s.user_name);
        h.set("System", "user-initial", &s.user_initial);
        h.set("System", "net-kind", &s.net_kind);
        h.set("System", "net-level", &s.net_level);
    }

    fn push_video(&self, h: &mut ApiHost) {
        let v = &self.video;
        // E3-5b.1: the eight members Live puts go through `page_family`; `position` is the Hub's alone
        let mut shown = v.clone();
        shown.fade = v.fade.clamp(0.0, 1.0);
        crate::page_family::push_video_state(h, &shown);
        h.set("Video", "position", &v.position);
    }

    fn push_rest(&self, h: &mut ApiHost) {
        let a = &self.achievements;
        h.set("Achievements", "state", &a.state);
        h.set("Achievements", "unlocked", &a.unlocked);
        h.set("Achievements", "total", &a.total);
        h.set("Achievements", "percent", &a.percent);
        // 1.21: the words of the page, from the host
        let items: Vec<AchievementItem> = a
            .items
            .iter()
            .map(|i| AchievementItem {
                shown_name: lco_core::ui_words::achievement_shown_name(
                    i.hidden, i.unlocked, &i.name,
                ),
                shown_description: lco_core::ui_words::achievement_shown_description(
                    i.hidden,
                    i.unlocked,
                    &i.description,
                ),
                ..i.clone()
            })
            .collect();
        h.set_list("Achievements", "items", &items);
        h.set(
            "Achievements",
            "summary",
            &lco_core::ui_words::achievements_summary(a.unlocked as i64, a.total as i64),
        );
        h.set(
            "Achievements",
            "empty-text",
            &lco_core::ui_words::achievements_empty_text(),
        );
        h.set("Achievements", "sources", &a.sources);
        h.set("Achievements", "stale", &a.stale);
        h.set_list("Achievements", "source-list", &a.source_list);
        let s = &self.stats;
        h.set("Stats", "range", &s.range);
        h.set_list("Stats", "ranges", &s.ranges);
        h.set("Stats", "metric", &s.metric);
        h.set_list("Stats", "metrics", &s.metrics);
        h.set("Stats", "total-text", &s.total_text);
        h.set_list("Stats", "labels", &s.labels);
        h.set_list("Stats", "series", &s.series);
        h.set_list("Stats", "heat", &s.heat);
        h.set_list("Stats", "sessions", &s.sessions);
        h.set_list("Stats", "ranking", &s.ranking);
        h.set_list("Stats", "summary", &s.summary);
        let r = &self.reader;
        h.set("Reader", "open", &r.open);
        h.set("Reader", "title", &r.title);
        h.set("Reader", "page-image", &r.page_image);
        h.set("Reader", "page", &r.page);
        h.set("Reader", "page-count", &r.page_count);
        h.set("Reader", "zoom", &r.zoom);
        h.set("Reader", "fit", &r.fit);
        h.set("Reader", "grid", &r.grid);
        h.set_list("Reader", "thumbnails", &r.thumbnails);
        h.set_list("Reader", "marks", &r.marks);
        h.set_list("Reader", "sources", &r.sources);
        // E3-5a: the same pushes any host with these globals makes (`services::push_*`)
        crate::services::push_attract(h, &self.attract);
        crate::services::push_online(h, &self.online);
        crate::page_family::push_artwork_state(h, &self.artwork);
        let d = &self.decks;
        h.set_list("Decks", "decks", &d.decks);
        h.set_list("Decks", "walls", &d.walls);
        h.set("Decks", "deck", &d.deck);
        h.set("Decks", "wall", &d.wall);
        h.set_list("Decks", "items", &d.items);
        h.set("Decks", "wall-image", &d.wall_image);
        h.set("Decks", "has-wall", &d.has_wall);
        h.set("Decks", "wall-id", &d.wall_id);
        h.set("Decks", "revision", &d.revision);
        h.know_decks(&d.known.0, &d.known.1);
        crate::services::push_saves(h, &self.saves);
        crate::services::push_music(h, &self.music);
        push_figures(h, &self.figures);
        // E3-4a: the console has no intro film, intro store, pad list, graphics modes, figures page, avatar editor or
        // PresentMon sessions (E3-4b): the services of the NXE-only globals, none, so their defaults
        crate::services::push_all(h, &crate::services::NoServices);
        // E3-4c: the console tests no controller, opens no guide page, has no second level of channels and gives its
        // forms no facts: `push_all` above sets PadTest, GuidePages, the channel group and the forms facts, to their defaults
        // parity: blanks
        // 1.18: the console draws no browser bar (the overlay host fills `Browser` over the browser app): the defaults,
        // written out
        h.set("Browser", "open", &false);
        h.set("Browser", "connected", &false);
        for p in ["url", "title", "secure", "active", "note"] {
            h.set("Browser", p, &String::new());
        }
        h.set("Browser", "loading", &false);
        h.set("Browser", "progress", &0.0f32);
        h.set("Browser", "can-back", &false);
        h.set("Browser", "can-forward", &false);
        h.set_list("Browser", "tabs", &Vec::<BrowserTab>::new());
        h.set("Browser", "active-index", &-1i32);
        h.set("Browser", "field", &false);
        // 1.19
        h.set("Browser", "zoom", &0.0f32);
        // 1.21
        h.set("Browser", "zoom-text", &String::new());
        // 1.20: the strip is the overlay's, over the browser
        h.set("Browser", "strip", &false);
        h.set("Browser", "strip-held", &false);
        // parity: end
    }
}

fn h_zone_and_running(h: &ApiHost, s: &ApiState) -> (String, bool) {
    let running = s.library.has_selected && s.library.selected.game.running;
    (h.zone(), running)
}

/// 1.21: the panels with the words the host owns: each row's `shown` and `pressable`, and the `byline` ("" for the
/// host's own panels).
fn worded_panels(panels: &[Panel]) -> Vec<Panel> {
    use lco_core::ui_words as w;
    panels
        .iter()
        .map(|p| Panel {
            byline: w::panel_byline(&p.source),
            rows: p
                .rows
                .iter()
                .map(|r| PanelRow {
                    shown: w::panel_row_shown(&r.kind, &r.text, r.num, r.max),
                    pressable: w::panel_row_pressable(&r.kind, r.enabled),
                    ..r.clone()
                })
                .collect(),
            ..p.clone()
        })
        .collect()
}

/// An extension of the page with the words of its row worked out (1.21); the console hosts share it.
pub fn worded_extension(x: &ExtensionInfo) -> ExtensionInfo {
    let may: Vec<String> = x.permissions.iter().map(|p| p.label.clone()).collect();
    ExtensionInfo {
        state_text: lco_core::ui_words::extension_state_text(&x.state),
        second_line: lco_core::ui_words::extension_second_line(&x.state, &x.attention),
        details: lco_core::ui_words::extension_details(&x.state, &x.summary, &may),
        removable: !x.bundled,
        title_text: lco_core::ui_words::extension_title_text(&x.name, &x.version),
        action: "toggle".into(),
        action_text: lco_core::ui_words::extension_action_text(x.enabled),
        ..x.clone()
    }
}
