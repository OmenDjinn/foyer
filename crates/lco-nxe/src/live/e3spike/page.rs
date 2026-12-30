// SPDX-License-Identifier: GPL-3.0-only
//! The page family of the typed layer (E3-5b.1): `Library` (what `front` does not carry), `Scenery`, `WideCovers`,
//! `LogoEditor`, `Artwork`, `Video`, `Picker`, `Search`, `GamePage`, `Decks` and `Params`.
//!
//! One put of Live is one `Part`: the member in its typed value. The part is applied to the held state (what `Services`
//! hands out) and sent alone (`lco_api::page_family::push_*_part`), so a video frame or a drag never carries the rest of
//! its global. The three lists Live edits in place (`WideCovers.items`, `Artwork.items`, `Decks.items`) are put again
//! by Live after an edit; `send` first makes the host forget what it last pushed, so the put compares with the model.

use super::*;
use lco_api::fill::GameList;
use lco_api::fill::{ArtworkState, DecksState, SceneryState, VideoState};
use lco_api::logo::LogoView;
use lco_api::mirror::{
    ArtItem, Collection, DeckCard, DeckItem, LibraryRow, LogoPlace, Param, Section, SideGame,
    WideCover,
};
use lco_api::page_family::*;

/// What the typed layer holds of the family.
#[derive(Default)]
pub(super) struct FamilyHeld {
    pub(super) library: LibraryPageState,
    pub(super) scenery: SceneryState,
    pub(super) wide: WideState,
    pub(super) logo: LogoView,
    pub(super) artwork: ArtworkState,
    pub(super) video: VideoState,
    pub(super) picker: PickerState,
    pub(super) search: SearchPageState,
    pub(super) page: GamePageWords,
    pub(super) decks: DecksState,
    pub(super) params: ParamsPageState,
    pub(super) presets: PresetsPageState,
}

/// One member of the family.
#[derive(Clone)]
pub(super) enum Part {
    Library(LibraryPart),
    Scenery(SceneryPart),
    Wide(WidePart),
    Logo(LogoEditorPart),
    Artwork(ArtworkPart),
    Video(VideoPart),
    Picker(PickerPart),
    Search(SearchPart),
    Page(GamePagePart),
    Decks(DecksPart),
    Params(ParamsPart),
    Presets(PresetsPart),
}

impl Part {
    /// The part into the held state.
    pub(super) fn apply(&self, h: &mut FamilyHeld) {
        match self {
            Part::Library(p) => p.apply(&mut h.library),
            Part::Scenery(p) => p.apply(&mut h.scenery),
            Part::Wide(p) => p.apply(&mut h.wide),
            Part::Logo(p) => p.apply(&mut h.logo),
            Part::Artwork(p) => p.apply(&mut h.artwork),
            Part::Video(p) => p.apply(&mut h.video),
            Part::Picker(p) => p.apply(&mut h.picker),
            Part::Search(p) => p.apply(&mut h.search),
            Part::Page(p) => p.apply(&mut h.page),
            Part::Decks(p) => p.apply(&mut h.decks),
            Part::Params(p) => p.apply(&mut h.params),
            Part::Presets(p) => p.apply(&mut h.presets),
        }
    }
    /// The global and member this part is.
    pub(super) fn name(&self) -> (&'static str, &'static str) {
        match self {
            Part::Library(p) => ("Library", p.member()),
            Part::Scenery(p) => ("Scenery", p.member()),
            Part::Wide(p) => ("WideCovers", p.member()),
            Part::Logo(p) => ("LogoEditor", p.member()),
            Part::Artwork(p) => ("Artwork", p.member()),
            Part::Video(p) => ("Video", p.member()),
            Part::Picker(p) => ("Picker", p.member()),
            Part::Search(p) => ("Search", p.member()),
            Part::Page(p) => ("GamePage", p.member()),
            Part::Decks(p) => ("Decks", p.member()),
            Part::Params(p) => ("Params", p.member()),
            Part::Presets(p) => ("Presets", p.member()),
        }
    }
}

/// The part into the host: one send. The lists Live edits in place are forgotten first.
pub(super) fn send(h: &mut ApiHost, p: &Part) {
    match p {
        Part::Wide(_) | Part::Artwork(ArtworkPart::Items(_)) | Part::Decks(DecksPart::Items(_)) => {
            let (g, m) = p.name();
            h.forget(g, m);
        }
        _ => {}
    }
    match p {
        Part::Library(p) => push_library_part(h, p),
        Part::Scenery(p) => push_scenery_part(h, p),
        Part::Wide(p) => push_wide_part(h, p),
        Part::Logo(p) => push_logo_editor_part(h, p),
        Part::Artwork(p) => push_artwork_part(h, p),
        Part::Video(p) => push_video_part(h, p),
        Part::Picker(p) => push_picker_part(h, p),
        Part::Search(p) => push_search_part(h, p),
        Part::Page(p) => push_game_page_part(h, p),
        Part::Decks(p) => push_decks_part(h, p),
        Part::Params(p) => push_params_part(h, p),
        Part::Presets(p) => push_presets_part(h, p),
    }
}

/// The globals of the family.
pub(super) fn is_family(g: &str) -> bool {
    matches!(
        g,
        "Library"
            | "Scenery"
            | "WideCovers"
            | "LogoEditor"
            | "Artwork"
            | "Video"
            | "Picker"
            | "Search"
            | "GamePage"
            | "Decks"
            | "Params"
            | "Presets"
    )
}

thread_local! {
    /// Set by a shape check of a converter below when the value is not the member's shape (E3-5b.2c part 1, review note b):
    /// `part_of` then answers `None`, the put goes the string way and is counted, as in `shell.rs`.
    static WRONG_SHAPE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
fn wrong_shape() {
    WRONG_SHAPE.with(|f| f.set(true));
}
/// The rows of a list inside a row: a field the row lacks (`Void`) is an empty list; any other non-list is a wrong shape.
pub(super) fn nested<T>(v: &Value, f: impl Fn(&Value) -> T) -> Vec<T> {
    if !matches!(v, Value::Model(_) | Value::Void) {
        wrong_shape();
    }
    super::super::forms::items_of(v).iter().map(f).collect()
}
fn rows<T>(v: &Value, f: impl Fn(&Value) -> T) -> Vec<T> {
    if !matches!(v, Value::Model(_)) {
        wrong_shape();
    }
    super::super::forms::items_of(v).iter().map(f).collect()
}
fn s(v: &Value) -> String {
    if !matches!(v, Value::String(_)) {
        wrong_shape();
    }
    text(v)
}
fn i(v: &Value) -> i32 {
    if !matches!(v, Value::Number(_)) {
        wrong_shape();
    }
    num(v) as i32
}
fn x(v: &Value) -> f32 {
    if !matches!(v, Value::Number(_)) {
        wrong_shape();
    }
    num(v) as f32
}
fn b(v: &Value) -> bool {
    if !matches!(v, Value::Bool(_)) {
        wrong_shape();
    }
    flag(v.clone())
}

/// 1.53: `Library.side`.
fn side_of(r: &Value) -> SideGame {
    SideGame {
        key: tx(r, "key"),
        name: tx(r, "name"),
        kind: tx(r, "kind"),
        picture: img(field(r, "picture")),
        logo: img(field(r, "logo")),
        has_logo: fl(r, "has-logo"),
        facts: form_facts(&field(r, "facts")),
        about: tx(r, "about"),
    }
}
fn collection_of(r: &Value) -> Collection {
    Collection {
        id: tx(r, "id"),
        name: tx(r, "name"),
        kind: tx(r, "kind"),
        count: int_of(r, "count"),
        covers: nested(&field(r, "covers"), |c| img(c.clone())),
        icon: tx(r, "icon"),
        can_rename: fl(r, "can-rename"),
        can_delete: fl(r, "can-delete"),
        active: fl(r, "active"),
        pinned: fl(r, "pinned"),
        builtin: fl(r, "builtin"),
        smart: fl(r, "smart"),
        summary: tx(r, "summary"),
        color_token: tx(r, "color-token"),
        has_count: fl(r, "has-count"),
        enabled: fl(r, "enabled"),
        count_text: tx(r, "count-text"),
        kind_text: tx(r, "kind-text"),
        side_text: tx(r, "side-text"),
    }
}
fn section_of(r: &Value) -> Section {
    Section {
        id: tx(r, "id"),
        title: tx(r, "title"),
        subtitle: tx(r, "subtitle"),
        kind: tx(r, "kind"),
        games: GameList::from(nested(&field(r, "games"), game_of)),
        count: int_of(r, "count"),
        more: fl(r, "more"),
        collapsed: fl(r, "collapsed"),
        color_token: tx(r, "color-token"),
        icon: tx(r, "icon"),
        field: tx(r, "field"),
        value: tx(r, "value"),
        count_text: tx(r, "count-text"),
    }
}
fn library_row_of(r: &Value) -> LibraryRow {
    LibraryRow {
        heading: fl(r, "heading"),
        group: int_of(r, "group"),
        at: int_of(r, "at"),
    }
}
fn art_item_of(r: &Value) -> ArtItem {
    ArtItem {
        id: tx(r, "id"),
        image: img(field(r, "image")),
        has_image: fl(r, "has-image"),
        by: tx(r, "by"),
        width: int_of(r, "width"),
        height: int_of(r, "height"),
        style: tx(r, "style"),
        current: fl(r, "current"),
        byline: tx(r, "byline"),
    }
}
fn logo_place_of(r: &Value) -> LogoPlace {
    let f = |k: &str| num(&field(r, k)) as f32;
    LogoPlace {
        x: f("x"),
        y: f("y"),
        size: f("size"),
        set: fl(r, "set"),
        own: fl(r, "own"),
        pin: int_of(r, "pin"),
        ax: f("ax"),
        ay: f("ay"),
    }
}
fn wide_cover_of(r: &Value) -> WideCover {
    WideCover {
        key: tx(r, "key"),
        at: int_of(r, "at"),
        image: img(field(r, "image")),
        has_image: fl(r, "has-image"),
    }
}
fn deck_card_of(r: &Value) -> DeckCard {
    let f = |k: &str| num(&field(r, k)) as f32;
    DeckCard {
        image: img(field(r, "image")),
        x: f("x"),
        y: f("y"),
        w: f("w"),
        h: f("h"),
        turn: f("turn"),
        px: f("px"),
        py: f("py"),
        dx: f("dx"),
        dy: f("dy"),
        dturn: f("dturn"),
    }
}
fn deck_item_of(r: &Value) -> DeckItem {
    DeckItem {
        id: tx(r, "id"),
        cards: nested(&field(r, "cards"), deck_card_of),
        lip: img(field(r, "lip")),
        has_lip: fl(r, "has-lip"),
        over: fl(r, "over"),
    }
}
fn param_of(r: &Value) -> Param {
    Param {
        key: tx(r, "key"),
        kind: tx(r, "kind"),
        text: tx(r, "text"),
        num: num(&field(r, "num")) as f32,
        flag: fl(r, "flag"),
        color: colour(field(r, "color")),
    }
}

/// Live's put of `g.p` as a part of the family, if the member is one of the family's.
pub(super) fn part_of(g: &str, p: &str, v: &Value) -> Option<Part> {
    WRONG_SHAPE.with(|f| f.set(false));
    let part = build(g, p, v);
    // a value that is not the member's shape is not taken (`Live::put` drops it with an error)
    if WRONG_SHAPE.with(|f| f.replace(false)) {
        return None;
    }
    part
}

fn build(g: &str, p: &str, v: &Value) -> Option<Part> {
    Some(match g {
        "Library" => Part::Library(match p {
            "games" => LibraryPart::Games(rows(v, game_of)),
            "groups" => LibraryPart::Groups(rows(v, section_of)),
            "recent" => LibraryPart::Recent(rows(v, game_of)),
            "favourites" => LibraryPart::Favourites(rows(v, game_of)),
            "group-modes" => LibraryPart::GroupModes(rows(v, choice_of)),
            "sorts" => LibraryPart::Sorts(rows(v, choice_of)),
            "sort-dir-text" => LibraryPart::SortDirText(s(v)),
            "view-count-text" => LibraryPart::ViewCountText(s(v)),
            "empty-reason" => LibraryPart::EmptyReason(s(v)),
            "empty-note" => LibraryPart::EmptyNote(s(v)),
            "empty-action" => LibraryPart::EmptyAction(s(v)),
            "empty-text" => LibraryPart::EmptyText(s(v)),
            "empty-action-label" => LibraryPart::EmptyActionLabel(s(v)),
            "hidden-count" => LibraryPart::HiddenCount(i(v)),
            "sort-index" => LibraryPart::SortIndex(i(v)),
            "group-index" => LibraryPart::GroupIndex(i(v)),
            "collection-list" => LibraryPart::CollectionList(rows(v, collection_of)),
            "collections" => LibraryPart::Collections(rows(v, collection_of)),
            "tabs" => LibraryPart::Tabs(rows(v, collection_of)),
            "active-tab" => LibraryPart::ActiveTab(i(v)),
            "filter-summary" => LibraryPart::FilterSummary(s(v)),
            "group-by" => LibraryPart::GroupBy(s(v)),
            "rows" => LibraryPart::Rows(rows(v, library_row_of)),
            "selected-index" => LibraryPart::SelectedIndex(i(v)),
            "selected-in-section" => LibraryPart::SelectedInSection(i(v)),
            "selected-row" => LibraryPart::SelectedRow(i(v)),
            "selected-section" => LibraryPart::SelectedSection(s(v)),
            "selected-section-index" => LibraryPart::SelectedSectionIndex(i(v)),
            "sort" => LibraryPart::Sort(s(v)),
            "sort-desc" => LibraryPart::SortDesc(b(v)),
            "total" => LibraryPart::Total(i(v)),
            "view-id" => LibraryPart::ViewId(s(v)),
            "view-kind" => LibraryPart::ViewKind(s(v)),
            "view-subtitle" => LibraryPart::ViewSubtitle(s(v)),
            "view-title" => LibraryPart::ViewTitle(s(v)),
            "side" => LibraryPart::Side(side_of(v)),
            _ => return None,
        }),
        "Scenery" => Part::Scenery(match p {
            "key" => SceneryPart::Key(s(v)),
            "art" => SceneryPart::Art(img(v.clone())),
            "art-revision" => SceneryPart::ArtRevision(i(v)),
            "has-art" => SceneryPart::HasArt(b(v)),
            "logo" => SceneryPart::Logo(img(v.clone())),
            "logo-revision" => SceneryPart::LogoRevision(i(v)),
            "has-logo" => SceneryPart::HasLogo(b(v)),
            "logo-place" => SceneryPart::LogoPlace(logo_place_of(v)),
            "cover" => SceneryPart::Cover(img(v.clone())),
            "has-cover" => SceneryPart::HasCover(b(v)),
            "cover-key" => SceneryPart::CoverKey(s(v)),
            _ => return None,
        }),
        "WideCovers" => Part::Wide(match p {
            "items" => WidePart::Items(rows(v, wide_cover_of)),
            _ => return None,
        }),
        "LogoEditor" => Part::Logo(match p {
            "open" => LogoEditorPart::Open(b(v)),
            "key" => LogoEditorPart::Key(s(v)),
            "name" => LogoEditorPart::Name(s(v)),
            "alone" => LogoEditorPart::Alone(b(v)),
            "draft" => LogoEditorPart::Draft(logo_place_of(v)),
            "own" => LogoEditorPart::Own(b(v)),
            "all" => LogoEditorPart::All(b(v)),
            "gliding" => LogoEditorPart::Gliding(b(v)),
            "line-x" => LogoEditorPart::LineX(x(v)),
            "line-y" => LogoEditorPart::LineY(x(v)),
            "heading" => LogoEditorPart::Heading(s(v)),
            "note" => LogoEditorPart::Note(s(v)),
            "size-text" => LogoEditorPart::SizeText(s(v)),
            _ => return None,
        }),
        "Artwork" => Part::Artwork(match p {
            "available" => ArtworkPart::Available(b(v)),
            "game-key" => ArtworkPart::GameKey(s(v)),
            "title" => ArtworkPart::Title(s(v)),
            "kind" => ArtworkPart::Kind(s(v)),
            "kinds" => ArtworkPart::Kinds(rows(v, choice_of)),
            "state" => ArtworkPart::State(s(v)),
            "message" => ArtworkPart::Message(s(v)),
            "items" => ArtworkPart::Items(rows(v, art_item_of)),
            "more" => ArtworkPart::More(b(v)),
            "chosen" => ArtworkPart::Chosen(b(v)),
            _ => return None,
        }),
        "Video" => Part::Video(match p {
            "active" => VideoPart::Active(b(v)),
            "frame" => VideoPart::Frame(img(v.clone())),
            "aspect" => VideoPart::Aspect(x(v)),
            "fade" => VideoPart::Fade(x(v)),
            "slot" => VideoPart::Slot(s(v)),
            "game-key" => VideoPart::GameKey(s(v)),
            "kind" => VideoPart::Kind(s(v)),
            "ready" => VideoPart::Ready(b(v)),
            _ => return None,
        }),
        "Picker" => Part::Picker(match p {
            "items" => PickerPart::Items(rows(v, choice_of)),
            "multi" => PickerPart::Multi(b(v)),
            "open" => PickerPart::Open(b(v)),
            "owner" => PickerPart::Owner(s(v)),
            "selected" => PickerPart::Selected(i(v)),
            "title" => PickerPart::Title(s(v)),
            "empty-text" => PickerPart::EmptyText(s(v)),
            _ => return None,
        }),
        "Search" => Part::Search(match p {
            "query" => SearchPart::Query(s(v)),
            "count-text" => SearchPart::CountText(s(v)),
            "empty-text" => SearchPart::EmptyText(s(v)),
            "result-count" => SearchPart::ResultCount(i(v)),
            "results" => SearchPart::Results(rows(v, game_of)),
            _ => return None,
        }),
        "GamePage" => Part::Page(match p {
            "empty-note" => GamePagePart::EmptyNote(s(v)),
            "fresh" => GamePagePart::Fresh(i(v)),
            "start-line" => GamePagePart::StartLine(s(v)),
            "start-second" => GamePagePart::StartSecond(s(v)),
            "fresh-text" => GamePagePart::FreshText(s(v)),
            "mods-state" => GamePagePart::ModsState(s(v)),
            "mods-text" => GamePagePart::ModsText(s(v)),
            "mods-detail" => GamePagePart::ModsDetail(s(v)),
            "mods-id" => GamePagePart::ModsId(s(v)),
            "mods-button" => GamePagePart::ModsButton(flag(v.clone())),
            "play-label" => GamePagePart::PlayLabel(s(v)),
            _ => return None,
        }),
        "Decks" => Part::Decks(match p {
            "items" => DecksPart::Items(rows(v, deck_item_of)),
            "revision" => DecksPart::Revision(i(v)),
            _ => return None,
        }),
        "Params" => Part::Params(match p {
            "aspect" => ParamsPart::Aspect(x(v)),
            "items" => ParamsPart::Items(rows(v, param_of)),
            "revision" => ParamsPart::Revision(i(v)),
            "preview-id" => ParamsPart::PreviewId(s(v)),
            "preview-key" => ParamsPart::PreviewKey(s(v)),
            "font-scale" => ParamsPart::FontScale(x(v)),
            _ => return None,
        }),
        _ => return None,
    })
}
