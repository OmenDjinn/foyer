//! The page family of the typed host (End 3, E3-5b.1): `Library`, `Scenery`, `WideCovers`, `LogoEditor`, `Artwork`,
//! `Video`, `Picker`, `Search`, `GamePage`, `Decks` and `Params`, member by member.
//!
//! Every global has one state struct (the Hub's own where it has one that fits), one `*Part` enum with one variant per
//! member Live puts, `apply` (the part into the state), `push_*_part` (the part into the host: ONE send, never the whole
//! state) and `push_*` (every member of the state: `push_all`, and the Hub for the globals it shares). The sends are plain
//! `set` / `set_list` / `set_games`; the Hub's lazy view lists, `set_rows` and `set_selection_index` stay the Hub's.
//!
//! Pure logic, no Slint types beyond the mirrors.

use super::fill::{ArtworkState, DecksState, SceneryState, VideoState};
use super::host::ApiHost;
use super::logo::LogoView;
use super::mirror::*;

// (the `family!` macro lives in `family_macro.rs`, shared with `shell_family`)

// ---- Library

/// The members of `Library` Live puts and `front` (E3-3) does not: the rest of the page's list, selection and view words.
#[derive(Clone)]
pub struct LibraryPageState {
    /// `Library.games`
    pub games: Vec<Game>,
    /// `Library.groups`
    pub groups: Vec<Section>,
    /// `Library.recent`
    pub recent: Vec<Game>,
    /// `Library.favourites`
    pub favourites: Vec<Game>,
    /// `Library.group-modes`
    pub group_modes: Vec<Choice>,
    /// `Library.sorts`
    pub sorts: Vec<Choice>,
    /// `Library.sort-dir-text`
    pub sort_dir_text: String,
    /// `Library.view-count-text`
    pub view_count_text: String,
    /// `Library.empty-reason`
    pub empty_reason: String,
    /// `Library.empty-note`
    pub empty_note: String,
    /// `Library.empty-action`
    pub empty_action: String,
    /// `Library.empty-text`
    pub empty_text: String,
    /// `Library.empty-action-label`
    pub empty_action_label: String,
    /// `Library.hidden-count`
    pub hidden_count: i32,
    /// `Library.sort-index`
    pub sort_index: i32,
    /// `Library.group-index`
    pub group_index: i32,
    /// `Library.collection-list`
    pub collection_list: Vec<Collection>,
    /// `Library.collections`
    pub collections: Vec<Collection>,
    /// `Library.tabs`
    pub tabs: Vec<Collection>,
    /// `Library.active-tab`; -1 = the list in front is no tab
    pub active_tab: i32,
    /// `Library.filter-summary`
    pub filter_summary: String,
    /// `Library.group-by`
    pub group_by: String,
    /// `Library.rows`
    pub rows: Vec<LibraryRow>,
    /// `Library.selected-index` (`in-out`)
    pub selected_index: i32,
    /// `Library.selected-in-section`
    pub selected_in_section: i32,
    /// `Library.selected-row`
    pub selected_row: i32,
    /// `Library.selected-section`
    pub selected_section: String,
    /// `Library.selected-section-index`
    pub selected_section_index: i32,
    /// `Library.sort`
    pub sort: String,
    /// `Library.sort-desc`
    pub sort_desc: bool,
    /// `Library.total`
    pub total: i32,
    /// `Library.view-id`
    pub view_id: String,
    /// `Library.view-kind`
    pub view_kind: String,
    /// `Library.view-subtitle`
    pub view_subtitle: String,
    /// `Library.view-title`
    pub view_title: String,
    /// `Library.sort-label` (E3-5e.3)
    pub sort_label: String,
    /// `Library.facets` (E3-5e.3: the filter layer's rows, with their words)
    pub facets: Vec<Facet>,
    /// `Library.filters` (E3-5e.3: the chips of the active filter)
    pub filters: Vec<FilterChip>,
    /// `Library.side` (1.53)
    pub side: SideGame,
}

impl Default for LibraryPageState {
    fn default() -> Self {
        LibraryPageState {
            games: vec![],
            groups: vec![],
            recent: vec![],
            favourites: vec![],
            group_modes: vec![],
            sorts: vec![],
            sort_dir_text: String::new(),
            view_count_text: String::new(),
            empty_reason: String::new(),
            empty_note: String::new(),
            empty_action: String::new(),
            empty_text: String::new(),
            empty_action_label: String::new(),
            hidden_count: 0,
            sort_index: 0,
            group_index: 0,
            collection_list: vec![],
            collections: vec![],
            tabs: vec![],
            active_tab: 0,
            filter_summary: String::new(),
            group_by: String::new(),
            rows: vec![],
            selected_index: 0,
            selected_in_section: -1,
            selected_row: -1,
            selected_section: String::new(),
            selected_section_index: -1,
            sort: String::new(),
            sort_desc: false,
            total: 0,
            view_id: String::new(),
            view_kind: String::new(),
            view_subtitle: String::new(),
            view_title: String::new(),
            sort_label: String::new(),
            facets: vec![],
            filters: vec![],
            side: SideGame::default(),
        }
    }
}

family!(LibraryPageState, LibraryPart, push_library_part, push_library_page, LIBRARY_MEMBERS, "Library";
    Games(Vec<Game>) games games "games",
    Groups(Vec<Section>) sections groups "groups",
    Recent(Vec<Game>) fresh recent "recent",
    Favourites(Vec<Game>) fresh favourites "favourites",
    GroupModes(Vec<Choice>) list group_modes "group-modes",
    Sorts(Vec<Choice>) list sorts "sorts",
    SortDirText(String) set sort_dir_text "sort-dir-text",
    ViewCountText(String) set view_count_text "view-count-text",
    EmptyReason(String) set empty_reason "empty-reason",
    EmptyNote(String) set empty_note "empty-note",
    EmptyAction(String) set empty_action "empty-action",
    EmptyText(String) set empty_text "empty-text",
    EmptyActionLabel(String) set empty_action_label "empty-action-label",
    HiddenCount(i32) set hidden_count "hidden-count",
    SortIndex(i32) set sort_index "sort-index",
    GroupIndex(i32) set group_index "group-index",
    CollectionList(Vec<Collection>) list collection_list "collection-list",
    Collections(Vec<Collection>) list collections "collections",
    Tabs(Vec<Collection>) list tabs "tabs",
    ActiveTab(i32) set active_tab "active-tab",
    FilterSummary(String) set filter_summary "filter-summary",
    GroupBy(String) set group_by "group-by",
    Rows(Vec<LibraryRow>) list rows "rows",
    SelectedIndex(i32) owned selected_index "selected-index",
    SelectedInSection(i32) set selected_in_section "selected-in-section",
    SelectedRow(i32) set selected_row "selected-row",
    SelectedSection(String) set selected_section "selected-section",
    SelectedSectionIndex(i32) set selected_section_index "selected-section-index",
    Sort(String) set sort "sort",
    SortDesc(bool) set sort_desc "sort-desc",
    Total(i32) set total "total",
    ViewId(String) set view_id "view-id",
    ViewKind(String) set view_kind "view-kind",
    ViewSubtitle(String) set view_subtitle "view-subtitle",
    ViewTitle(String) set view_title "view-title",
    SortLabel(String) set sort_label "sort-label",
    Facets(Vec<Facet>) list facets "facets",
    Filters(Vec<FilterChip>) list filters "filters",
    Side(SideGame) set side "side",
);

// ---- Presets (E3-5e.3: the saved filters, for a host that does not run the Hub's fill)

/// The members of `Presets` a host puts (the words are made by the host: `overwrite-text` and each `count-text`).
#[derive(Clone, Default)]
pub struct PresetsPageState {
    /// `Presets.items`
    pub items: Vec<Preset>,
    /// `Presets.active-id`
    pub active_id: String,
    /// `Presets.dirty`
    pub dirty: bool,
    /// `Presets.active-name`
    pub active_name: String,
    /// `Presets.overwrite-text`
    pub overwrite_text: String,
}

family!(PresetsPageState, PresetsPart, push_presets_part, push_presets_page, PRESETS_MEMBERS, "Presets";
    Items(Vec<Preset>) list items "items",
    ActiveId(String) set active_id "active-id",
    Dirty(bool) set dirty "dirty",
    ActiveName(String) set active_name "active-name",
    OverwriteText(String) set overwrite_text "overwrite-text",
);

// ---- Scenery (the Hub's own state; its fields are public now)

family!(SceneryState, SceneryPart, push_scenery_part, push_scenery_state, SCENERY_MEMBERS, "Scenery";
    Key(String) set key "key",
    Art(slint::Image) set art "art",
    ArtRevision(i32) set art_rev "art-revision",
    HasArt(bool) set has_art "has-art",
    Logo(slint::Image) set logo "logo",
    LogoRevision(i32) set logo_rev "logo-revision",
    HasLogo(bool) set has_logo "has-logo",
    LogoPlace(LogoPlace) set place "logo-place",
    Cover(slint::Image) set cover "cover",
    HasCover(bool) set has_cover "has-cover",
    CoverKey(String) set cover_key "cover-key",
);

// ---- WideCovers

/// `WideCovers`: the three slots of the row in front.
#[derive(Clone, Default)]
pub struct WideState {
    /// `WideCovers.items`
    pub items: Vec<WideCover>,
}

family!(WideState, WidePart, push_wide_part, push_wide, WIDE_MEMBERS, "WideCovers";
    Items(Vec<WideCover>) list items "items",
);

// ---- LogoEditor (the state is the editor's view, `LogoView`)

family!(LogoView, LogoEditorPart, push_logo_editor_part, push_logo_view, LOGO_EDITOR_MEMBERS, "LogoEditor";
    Open(bool) set open "open",
    Key(String) set key "key",
    Name(String) set name "name",
    Alone(bool) set alone "alone",
    Draft(LogoPlace) set draft "draft",
    Own(bool) set own "own",
    All(bool) set all "all",
    Gliding(bool) set gliding "gliding",
    LineX(f32) set line_x "line-x",
    LineY(f32) set line_y "line-y",
    Heading(String) set heading "heading",
    Note(String) set note "note",
    SizeText(String) set size_text "size-text",
);

// ---- Artwork (the Hub's state)

family!(ArtworkState, ArtworkPart, push_artwork_part, push_artwork_state, ARTWORK_MEMBERS, "Artwork";
    Available(bool) set available "available",
    GameKey(String) set game_key "game-key",
    Title(String) set title "title",
    Kind(String) set kind "kind",
    Kinds(Vec<Choice>) list kinds "kinds",
    State(String) set state "state",
    Message(String) set message "message",
    Items(Vec<ArtItem>) list items "items",
    More(bool) set more "more",
    Chosen(bool) set chosen "chosen",
);

// ---- Video (the Hub's state)

family!(VideoState, VideoPart, push_video_part, push_video_state, VIDEO_MEMBERS, "Video";
    Active(bool) set active "active",
    Frame(slint::Image) set frame "frame",
    Aspect(f32) set aspect "aspect",
    Fade(f32) set fade "fade",
    Slot(String) set slot "slot",
    GameKey(String) set game_key "game-key",
    Kind(String) set kind "kind",
    Ready(bool) set ready "ready",
);

// ---- Picker

/// `Picker` (the Hub's `ModalState` holds the same six).
#[derive(Clone, Default)]
pub struct PickerState {
    /// `Picker.items`
    pub items: Vec<Choice>,
    /// `Picker.multi`
    pub multi: bool,
    /// `Picker.open`
    pub open: bool,
    /// `Picker.owner`
    pub owner: String,
    /// `Picker.selected`
    pub selected: i32,
    /// `Picker.title`
    pub title: String,
    /// `Picker.empty-text` (E3-5b.2c part 1)
    pub empty_text: String,
}

family!(PickerState, PickerPart, push_picker_part, push_picker, PICKER_MEMBERS, "Picker";
    Items(Vec<Choice>) fresh items "items",
    Multi(bool) set multi "multi",
    Open(bool) set open "open",
    Owner(String) set owner "owner",
    Selected(i32) set selected "selected",
    Title(String) set title "title",
    EmptyText(String) set empty_text "empty-text",
);

// ---- Search

/// The members of `Search` Live puts.
#[derive(Clone, Default)]
pub struct SearchPageState {
    /// `Search.query`
    pub query: String,
    /// `Search.count-text`
    pub count_text: String,
    /// `Search.empty-text`
    pub empty_text: String,
    /// `Search.result-count`
    pub result_count: i32,
    /// `Search.results`
    pub results: Vec<Game>,
}

family!(SearchPageState, SearchPart, push_search_part, push_search_page, SEARCH_MEMBERS, "Search";
    Query(String) set query "query",
    CountText(String) set count_text "count-text",
    EmptyText(String) set empty_text "empty-text",
    ResultCount(i32) set result_count "result-count",
    Results(Vec<Game>) games results "results",
);

// ---- GamePage

/// The two members of `GamePage` Live puts apart from `front`'s.
#[derive(Clone, Default)]
pub struct GamePageWords {
    /// `GamePage.empty-note`
    pub empty_note: String,
    /// `GamePage.fresh`
    pub fresh: i32,
    /// `GamePage.start-line` (E3-5b.2c part 1)
    pub start_line: String,
    /// `GamePage.start-second`
    pub start_second: String,
    /// `GamePage.fresh-text`
    pub fresh_text: String,
    /// 1.33: the Mods slot (`GamePage.mods-state`, `mods-text`, `mods-detail`, `mods-id`)
    pub mods_state: String,
    pub mods_text: String,
    pub mods_detail: String,
    pub mods_id: String,
    /// 1.40: `GamePage.mods-button`
    pub mods_button: bool,
    /// `GamePage.play-label` (1.49)
    pub play_label: String,
}

family!(GamePageWords, GamePagePart, push_game_page_part, push_game_page_words, GAME_PAGE_MEMBERS, "GamePage";
    EmptyNote(String) set empty_note "empty-note",
    Fresh(i32) set fresh "fresh",
    StartLine(String) set start_line "start-line",
    StartSecond(String) set start_second "start-second",
    FreshText(String) set fresh_text "fresh-text",
    ModsState(String) set mods_state "mods-state",
    ModsText(String) set mods_text "mods-text",
    ModsDetail(String) set mods_detail "mods-detail",
    ModsId(String) set mods_id "mods-id",
    ModsButton(bool) set mods_button "mods-button",
    PlayLabel(String) set play_label "play-label",
);

// ---- Decks (the Hub's state; `known` and the styles stay the Hub's)

family!(DecksState, DecksPart, push_decks_part, push_decks_state, DECKS_MEMBERS, "Decks";
    Items(Vec<DeckItem>) list items "items",
    Revision(i32) set revision "revision",
);

// ---- Params

/// The members of `Params` Live puts.
#[derive(Clone)]
pub struct ParamsPageState {
    /// `Params.aspect`
    pub aspect: f32,
    /// `Params.items`
    pub items: Vec<Param>,
    /// `Params.revision` (read back by Live to count up)
    pub revision: i32,
    /// `Params.preview-id`
    pub preview_id: String,
    /// `Params.preview-key`
    pub preview_key: String,
    /// `Params.font-scale` (put since 1.49, for a theme with `font_scales`)
    pub font_scale: f32,
}

impl Default for ParamsPageState {
    fn default() -> Self {
        ParamsPageState {
            aspect: 1.7778,
            items: vec![],
            revision: 0,
            preview_id: String::new(),
            preview_key: String::new(),
            font_scale: 1.0,
        }
    }
}

family!(ParamsPageState, ParamsPart, push_params_part, push_params_page, PARAMS_MEMBERS, "Params";
    Aspect(f32) set aspect "aspect",
    Items(Vec<Param>) list items "items",
    Revision(i32) set revision "revision",
    PreviewId(String) set preview_id "preview-id",
    PreviewKey(String) set preview_key "preview-key",
    FontScale(f32) set font_scale "font-scale",
);

/// How the host takes `global.member` of the page family (`set`, `list`, `fresh`, ...), `None` for one it does not send
/// (E3-5b.2b: a test checks that every list the theme copies or watches is `fresh`).
#[cfg(test)]
pub(crate) fn member_kind(global: &str, member: &str) -> Option<&'static str> {
    match global {
        "Library" => LibraryPart::kind_of(member),
        "Scenery" => SceneryPart::kind_of(member),
        "WideCovers" => WidePart::kind_of(member),
        "LogoEditor" => LogoEditorPart::kind_of(member),
        "Artwork" => ArtworkPart::kind_of(member),
        "Video" => VideoPart::kind_of(member),
        "Picker" => PickerPart::kind_of(member),
        "Search" => SearchPart::kind_of(member),
        "GamePage" => GamePagePart::kind_of(member),
        "Decks" => DecksPart::kind_of(member),
        "Params" => ParamsPart::kind_of(member),
        "Presets" => PresetsPart::kind_of(member),
        _ => None,
    }
}
