//! End 3 typed layer (E3-3 spike; since E3-5d.2 the only path: no switch, no string writes). The game in front, on the
//! typed layer: `Channels.front`, `Library.select-key` and `Library.select-row` are decoded with `ApiEvent::parse` and
//! answered at once by a typed handler, and `Library.selected`/`has-selected` and the `GamePage` words and lists are
//! written through `lco_api::ApiHost` into Live's own instance (a sink that never takes a callback over).
//!
//! Stays on Live's path (needs a larger port, see research/end3-dispatch.md): Live's channel model and `at`, the key
//! lookup, `choose`'s other puts, the late `page_selected` patch (the typed `Library.selected` carries the page's pictures,
//! see `dress`), `WideCovers` (Live's slot and picture
//! state), `Scenery` (the 140 ms `hero_rest` timer). Not in the API yet: nothing is added to it.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_api::events::ApiEvent;
use lco_api::fill::{AttractState, MusicState, OnlineState, SavesState};
use lco_api::host::{ApiHost, Callback, Sink};
use lco_api::mirror::{
    ActionItem, AttractLayer, AvatarCard, AvatarEditCard, AvatarPreset, Badge, CaptureItem,
    Channel, ChannelItem, Choice, DownloadItem, Field, FormFact, FrameCompareRow, FrameGame,
    FrameSession, FrameTick, FrameTile, Game, GameDetail, GraphicsMode, GuideRow, IntroItem,
    MediaItem, MediaSet, ModItem, ModsRow, MusicItem, NewsItem, NexusFact, NexusFile, NexusMod,
    PadItem, SaveBackup, ShaderCard, ShaderChip, ShaderJob, ShaderMark, ShaderRow, ShaderSegment,
    ShaderSwitch,
};
use lco_api::services::{
    AttractPart, AvatarPagesState, BackupsState, CalibrationState, CapturesState,
    ChannelGroupState, CreationsState, DownloadsState, FRAMES_MEMBERS, FormsFactsState, FramesPart,
    FramesState, FriendsState, GalleryState, GuidePagesState, IntroState, IntrosState,
    MUSIC_MEMBERS, ModListState, ModesState, ModsMenuState, MusicPart, NexusState, PADTEST_MEMBERS,
    PadTestPart, PadTestState, PadsState, ProfileState, Services, ShadersState, UpdatesState,
};
use lco_media::page::PageView;
use slint::{Brush, Color, Image};

mod events;
mod menu;
mod page;
mod shell;

/// The typed state of the NXE-only groups as Live last put it: the one copy the host's `Services` hands over (Live's
/// own stores stay where they are; this holds only what they hold as plain values: words, flags and the rows last put).
#[derive(Default)]
struct Held {
    pads: PadsState,
    modes: ModesState,
    shaders: ShadersState,
    /// 1.30: the download queue
    downloads: DownloadsState,
    /// 1.38: the mods of a game
    mod_list: ModListState,
    /// 1.40: the Mods menu of a game
    mods_menu: ModsMenuState,
    /// 1.31: Nexus Mods
    nexus: NexusState,
    /// 1.34: the captures strip of the guide's Share tab and its preview
    captures: CapturesState,
    gallery: GalleryState,
    /// 1.54: the page of the save backups
    backups: BackupsState,
    /// 1.60: Steam's friends
    friends: FriendsState,
    /// 1.64: one update for everything
    updates: UpdatesState,
    /// 1.49: `Gallery.latest`, which stays when the page is left
    gallery_latest: Vec<CaptureItem>,
    intros: IntrosState,
    intro: IntroState,
    avatar: AvatarPagesState,
    frames: FramesState,
    padtest: PadTestState,
    /// 1.26: the stick calibration wizard
    calib: CalibrationState,
    guide: GuidePagesState,
    channel_group: ChannelGroupState,
    forms: FormsFactsState,
    /// `forms.current` as a Value, built when it is put (`None`: none put yet, or the last put was refused)
    forms_current: Option<Value>,
    attract: AttractState,
    music: MusicState,
    online: OnlineState,
    saves: SavesState,
    profile: ProfileState,
    creations: CreationsState,
    family: page::FamilyHeld,
    /// E3-5b.2b: the shell family
    shell: shell::ShellHeld,
    /// E3-5b.2c part 1: the menu family
    menu: menu::MenuHeld,
    /// E3-5b.2c.2b: the game in front as Live last chose or dressed it (`Library.selected`, `front`); `None`: none chosen
    selected: Option<GameDetail>,
}

/// A sink onto Live's component. It takes no callback: Live's own stay.
///
/// 9b.1: a theme of the API need not have every member NXE has (an older `_golden-api1` has none of the later globals). A write
/// to a member the theme lacks is skipped, said once, and remembered, so it costs nothing afterwards. A theme that has the member
/// (every NXE write) never takes this path: `missing` stays empty and is only looked at when it is not.
struct LiveSink {
    c: Weak<ComponentInstance>,
    /// global, then the members of it the theme lacks (looked up by `&str`: no allocation per write)
    missing: RefCell<std::collections::HashMap<String, std::collections::HashSet<String>>>,
}

impl LiveSink {
    fn new(c: Weak<ComponentInstance>) -> LiveSink {
        LiveSink {
            c,
            missing: Default::default(),
        }
    }
}

impl Sink for LiveSink {
    fn set_property(&self, global: &str, prop: &str, value: Value) -> Result<(), String> {
        let c = self.c.upgrade().ok_or("no instance")?;
        {
            let m = self.missing.borrow();
            if !m.is_empty() && m.get(global).is_some_and(|p| p.contains(prop)) {
                return Ok(());
            }
        }
        match c.set_global_property(global, prop, value) {
            Ok(()) => Ok(()),
            Err(e) => {
                // a member the theme does not have is skipped; any other refusal (a wrong type) stays an error
                if c.get_global_property(global, prop).is_err() {
                    if self
                        .missing
                        .borrow_mut()
                        .entry(global.to_string())
                        .or_default()
                        .insert(prop.to_string())
                    {
                        tracing::warn!(
                            "{global}.{prop}: the theme has no such member, writes are skipped"
                        );
                    }
                    return Ok(());
                }
                Err(format!("{global}.{prop}: {e}"))
            }
        }
    }
    fn get_property(&self, global: &str, prop: &str) -> Option<Value> {
        self.c.upgrade()?.get_global_property(global, prop).ok()
    }
    fn set_callback(&self, _: &str, _: &str, _: Callback) -> Result<(), String> {
        Ok(())
    }
}

pub(super) struct Spike {
    held: RefCell<Held>,
    host: RefCell<ApiHost>,
    /// Typed work that came in while the host was busy (a `changed` handler fired by one of its own sets called back in):
    /// the call that holds the host does it, after the set that fired the handler, in the order it came.
    pending: RefCell<std::collections::VecDeque<Work>>,
    /// The theme has the `PadTest` global (asked once, at the start). A theme without it is not written to: a refused write
    /// is warned by `submit`, and the tester writes ~13 members 30 times a second.
    has_padtest: Cell<bool>,
    /// E3-5b.2c: the members whose dropped put (no typed route) was already reported (once per member)
    warned: RefCell<std::collections::BTreeSet<String>>,
}

/// One piece of typed work for the host.
enum Work {
    Selected(Box<GameDetail>),
    Page(String, Box<PageView>),
    Pads(Box<PadsState>),
    Modes(Box<ModesState>),
    Shaders(Box<ShadersState>),
    /// 1.30: the whole state of `Downloads` (a poll a second while something moves; an unchanged member costs a compare)
    Downloads(Box<DownloadsState>),
    /// 1.38: the whole state of `ModList`
    ModList(Box<ModListState>),
    /// 1.40: the whole state of `ModsMenu`
    ModsMenu(Box<ModsMenuState>),
    /// 1.31: the whole state of `Nexus`
    Nexus(Box<NexusState>),
    /// 1.34: the whole state of `Captures` (30 times a second while a clip plays; an unchanged member costs a compare)
    Captures(Box<CapturesState>),
    /// only `Captures.preview-image`: a new video frame
    CapturesFrame(Image),
    Gallery(Box<GalleryState>),
    Backups(Box<BackupsState>),
    Friends(Box<FriendsState>),
    Updates(Box<UpdatesState>),
    GalleryFrame(Image),
    /// 1.49: `Gallery.latest`
    GalleryLatest(Vec<CaptureItem>),
    /// 1.33: `Panels.page`, the page of a mod manager (one panel)
    PanelsPage(Vec<lco_api::mirror::Panel>),
    Intros(Box<IntrosState>),
    Intro(Box<IntroState>),
    AvatarCards(Vec<AvatarCard>),
    AvatarEdit(Vec<AvatarEditCard>, i32),
    /// One `Frames` member (E3-4b): sent alone, never the whole state.
    Frames(FramesPart),
    /// One `PadTest` member (E3-4c): sent alone, never the whole state.
    PadTest(PadTestPart),
    /// The whole state of `Calibration` (1.26): a step measures many times a second, an unchanged member costs a compare.
    Calibration(Box<CalibrationState>),
    GuidePages(Box<GuidePagesState>),
    /// The group state, and whether this put was `sub` itself.
    ChannelGroup(Box<ChannelGroupState>, bool),
    FormsFacts(Box<FormsFactsState>),
    /// One `Attract` member (E3-5a): the clock and the seconds change every tick.
    Attract(AttractPart),
    /// One `Music` member (E3-5a): the position moves every second.
    Music(MusicPart),
    Online(Box<OnlineState>),
    Saves(Box<SavesState>),
    Profile(Box<ProfileState>),
    /// One of the three lines of `Profile` that Live says itself (`games-line`, `last-line`, `first-fact-line`).
    ProfileWord(&'static str, String),
    Creations(Box<CreationsState>),
    /// One member of the page family (E3-5b.1): sent alone, never the whole state.
    Family(page::Part),
    /// One member of the shell family (E3-5b.2b): sent alone, never the whole state.
    Shell(shell::Part),
    /// One member of the menu family (E3-5b.2c part 1): sent alone.
    Menu(menu::Part),
    /// The host forgets what it last sent of a member (Live edited its rows on screen in place), E3-5b.2c.2c.
    Forget(&'static str, &'static str),
}

/// What Live last put, as the `Services` of the host (E3-4a/b): Pads, Modes, Intros, Intro, the avatar pages and Frames.
impl Services for Spike {
    fn pad_test(&self) -> PadTestState {
        self.held.borrow().padtest.clone()
    }
    fn calibration(&self) -> CalibrationState {
        self.held.borrow().calib.clone()
    }
    fn guide_pages(&self) -> GuidePagesState {
        self.held.borrow().guide.clone()
    }
    fn channel_group(&self) -> ChannelGroupState {
        self.held.borrow().channel_group.clone()
    }
    fn forms_facts(&self) -> FormsFactsState {
        self.held.borrow().forms.clone()
    }
    fn frames(&self) -> FramesState {
        self.held.borrow().frames.clone()
    }
    fn pads(&self) -> PadsState {
        self.held.borrow().pads.clone()
    }
    fn shaders(&self) -> ShadersState {
        self.held.borrow().shaders.clone()
    }
    fn downloads(&self) -> DownloadsState {
        self.held.borrow().downloads.clone()
    }
    fn mods_menu(&self) -> ModsMenuState {
        self.held.borrow().mods_menu.clone()
    }
    fn mod_list(&self) -> ModListState {
        self.held.borrow().mod_list.clone()
    }
    fn nexus(&self) -> NexusState {
        self.held.borrow().nexus.clone()
    }
    fn captures(&self) -> CapturesState {
        self.held.borrow().captures.clone()
    }
    fn friends(&self) -> FriendsState {
        self.held.borrow().friends.clone()
    }
    fn updates(&self) -> UpdatesState {
        self.held.borrow().updates.clone()
    }

    fn modes(&self) -> ModesState {
        self.held.borrow().modes.clone()
    }
    fn intros(&self) -> IntrosState {
        self.held.borrow().intros.clone()
    }
    fn intro(&self) -> IntroState {
        self.held.borrow().intro.clone()
    }
    fn avatar_pages(&self) -> AvatarPagesState {
        self.held.borrow().avatar.clone()
    }
    fn attract(&self) -> AttractState {
        self.held.borrow().attract.clone()
    }
    fn music(&self) -> MusicState {
        self.held.borrow().music.clone()
    }
    fn online(&self) -> OnlineState {
        self.held.borrow().online.clone()
    }
    fn saves(&self) -> SavesState {
        self.held.borrow().saves.clone()
    }
    fn profile(&self) -> ProfileState {
        self.held.borrow().profile.clone()
    }
    fn creations(&self) -> CreationsState {
        self.held.borrow().creations.clone()
    }
    fn library_page(&self) -> lco_api::services::LibraryPageState {
        self.held.borrow().family.library.clone()
    }
    fn scenery(&self) -> lco_api::fill::SceneryState {
        self.held.borrow().family.scenery.clone()
    }
    fn wide(&self) -> lco_api::services::WideState {
        self.held.borrow().family.wide.clone()
    }
    fn logo_editor(&self) -> lco_api::logo::LogoView {
        self.held.borrow().family.logo.clone()
    }
    fn artwork(&self) -> lco_api::fill::ArtworkState {
        self.held.borrow().family.artwork.clone()
    }
    fn video(&self) -> lco_api::fill::VideoState {
        self.held.borrow().family.video.clone()
    }
    fn picker(&self) -> lco_api::services::PickerState {
        self.held.borrow().family.picker.clone()
    }
    fn search_page(&self) -> lco_api::services::SearchPageState {
        self.held.borrow().family.search.clone()
    }
    fn game_page_words(&self) -> lco_api::services::GamePageWords {
        self.held.borrow().family.page.clone()
    }
    fn decks(&self) -> lco_api::fill::DecksState {
        self.held.borrow().family.decks.clone()
    }
    fn params_page(&self) -> lco_api::services::ParamsPageState {
        self.held.borrow().family.params.clone()
    }
    fn nav_words(&self) -> lco_api::services::NavWords {
        self.held.borrow().shell.nav.clone()
    }
    fn lco_words(&self) -> lco_api::services::LcoWords {
        self.held.borrow().shell.lco.clone()
    }
    fn motion_words(&self) -> lco_api::services::MotionWords {
        self.held.borrow().shell.motion.clone()
    }
    fn system_words(&self) -> lco_api::services::SystemWords {
        self.held.borrow().shell.system.clone()
    }
    fn session_words(&self) -> lco_api::services::SessionWords {
        self.held.borrow().shell.session.clone()
    }
    fn dialog_words(&self) -> lco_api::services::DialogWords {
        self.held.borrow().shell.dialog.clone()
    }
    fn toasts_words(&self) -> lco_api::services::ToastsWords {
        self.held.borrow().shell.toasts.clone()
    }
    fn input_words(&self) -> lco_api::services::InputWords {
        self.held.borrow().shell.input.clone()
    }
    fn themes_words(&self) -> lco_api::services::ThemesWords {
        self.held.borrow().shell.themes.clone()
    }
    fn tokens_state(&self) -> lco_api::services::TokensState {
        self.held.borrow().shell.tokens.clone()
    }
    fn actions_words(&self) -> lco_api::services::ActionsWords {
        self.held.borrow().menu.actions.clone()
    }
    fn guide_menu_words(&self) -> lco_api::services::GuideMenuWords {
        self.held.borrow().menu.guide_menu.clone()
    }
    fn text_entry_words(&self) -> lco_api::services::TextEntryWords {
        self.held.borrow().menu.text_entry.clone()
    }
    fn achievements_words(&self) -> lco_api::services::AchievementsWords {
        self.held.borrow().menu.achievements.clone()
    }
    fn extensions_words(&self) -> lco_api::services::ExtensionsWords {
        self.held.borrow().menu.extensions.clone()
    }
    fn avatar_words(&self) -> lco_api::services::AvatarWords {
        self.held.borrow().menu.avatar.clone()
    }
    fn channels_words(&self) -> lco_api::services::ChannelsWords {
        self.held.borrow().menu.channels.clone()
    }
}

fn tx(v: &Value, k: &str) -> String {
    text(&field(v, k))
}
fn fl(v: &Value, k: &str) -> bool {
    flag(field(v, k))
}
fn pad_items(v: &Value) -> Vec<PadItem> {
    super::forms::items_of(v)
        .iter()
        .map(|r| PadItem {
            id: tx(r, "id"),
            name: tx(r, "name"),
            kind: tx(r, "kind"),
            connected: fl(r, "connected"),
            battery: num(&field(r, "battery")) as i32,
            battery_bars: num(&field(r, "battery-bars")) as i32,
            battery_text: tx(r, "battery-text"),
            charging: fl(r, "charging"),
        })
        .collect()
}
fn graphics_modes(v: &Value) -> Vec<GraphicsMode> {
    super::forms::items_of(v)
        .iter()
        .map(|r| GraphicsMode {
            id: tx(r, "id"),
            name: tx(r, "name"),
            on_now: fl(r, "on-now"),
            last_used: fl(r, "last-used"),
            when_text: tx(r, "when-text"),
        })
        .collect()
}
fn shader_rows(v: &Value) -> Vec<ShaderRow> {
    super::forms::items_of(v)
        .iter()
        .map(|r| ShaderRow {
            kind: tx(r, "kind"),
            id: tx(r, "id"),
            name: tx(r, "name"),
            side_text: tx(r, "side-text"),
            state: tx(r, "state"),
            art: img(field(r, "art")),
            has_art: fl(r, "has-art"),
            initial: tx(r, "initial"),
            tile_generated: fl(r, "tile-generated"),
            dim: fl(r, "dim"),
        })
        .collect()
}
fn shader_cards(v: &Value) -> Vec<ShaderCard> {
    super::forms::items_of(v)
        .iter()
        .map(|r| ShaderCard {
            label: tx(r, "label"),
            value: tx(r, "value"),
            note: tx(r, "note"),
        })
        .collect()
}
fn shader_chips(v: &Value) -> Vec<ShaderChip> {
    super::forms::items_of(v)
        .iter()
        .map(|r| ShaderChip {
            text: tx(r, "text"),
            warn: fl(r, "warn"),
        })
        .collect()
}
fn shader_switches(v: &Value) -> Vec<ShaderSwitch> {
    super::forms::items_of(v)
        .iter()
        .map(|r| ShaderSwitch {
            id: tx(r, "id"),
            label: tx(r, "label"),
            value: tx(r, "value"),
            detail: tx(r, "detail"),
            enabled: fl(r, "enabled"),
        })
        .collect()
}
fn shader_jobs(v: &Value) -> Vec<ShaderJob> {
    super::forms::items_of(v)
        .iter()
        .map(|r| ShaderJob {
            id: tx(r, "id"),
            name: tx(r, "name"),
            art: img(field(r, "art")),
            has_art: fl(r, "has-art"),
            initial: tx(r, "initial"),
            tile_generated: fl(r, "tile-generated"),
            number_text: tx(r, "number-text"),
            side_text: tx(r, "side-text"),
            state: tx(r, "state"),
        })
        .collect()
}
fn shader_segments(v: &Value) -> Vec<ShaderSegment> {
    super::forms::items_of(v)
        .iter()
        .map(|r| ShaderSegment {
            share: num(&field(r, "share")) as f32,
            tone: tx(r, "tone"),
            label: tx(r, "label"),
        })
        .collect()
}
fn shader_marks(v: &Value) -> Vec<ShaderMark> {
    super::forms::items_of(v)
        .iter()
        .map(|r| ShaderMark {
            at: num(&field(r, "at")) as f32,
            y: num(&field(r, "y")) as f32,
            kind: tx(r, "kind"),
            width: num(&field(r, "width")) as f32,
        })
        .collect()
}
fn download_items(v: &Value) -> Vec<DownloadItem> {
    super::forms::items_of(v)
        .iter()
        .map(|r| DownloadItem {
            id: tx(r, "id"),
            state: tx(r, "state"),
            name: tx(r, "name"),
            detail: tx(r, "detail"),
            progress: num(&field(r, "progress")) as f32,
            percent_text: tx(r, "percent-text"),
            size_text: tx(r, "size-text"),
            speed_text: tx(r, "speed-text"),
            left_text: tx(r, "left-text"),
            side_text: tx(r, "side-text"),
            error: tx(r, "error"),
            number_text: tx(r, "number-text"),
            art: img(field(r, "art")),
            has_art: fl(r, "has-art"),
            initial: tx(r, "initial"),
            tile_generated: fl(r, "tile-generated"),
        })
        .collect()
}
fn mods_rows(v: &Value) -> Vec<ModsRow> {
    super::forms::items_of(v)
        .iter()
        .map(|r| ModsRow {
            id: tx(r, "id"),
            name: tx(r, "name"),
            value: tx(r, "value"),
            number: tx(r, "number"),
            switched: int_of(r, "switched"),
            progress: num(&field(r, "progress")) as f32,
        })
        .collect()
}
fn mod_items(v: &Value) -> Vec<ModItem> {
    super::forms::items_of(v)
        .iter()
        .map(|r| ModItem {
            id: tx(r, "id"),
            name: tx(r, "name"),
            version: tx(r, "version"),
            detail: tx(r, "detail"),
            on: fl(r, "on"),
            movable: fl(r, "movable"),
            order_text: tx(r, "order-text"),
            note: tx(r, "note"),
        })
        .collect()
}
fn nexus_mod_of(r: &Value) -> NexusMod {
    NexusMod {
        id: tx(r, "id"),
        game_id: tx(r, "game-id"),
        name: tx(r, "name"),
        by: tx(r, "by"),
        summary: tx(r, "summary"),
        category: tx(r, "category"),
        version: tx(r, "version"),
        stats_text: tx(r, "stats-text"),
        size_text: tx(r, "size-text"),
        when_text: tx(r, "when-text"),
        side_text: tx(r, "side-text"),
        adult: fl(r, "adult"),
        art: img(field(r, "art")),
        has_art: fl(r, "has-art"),
        initial: tx(r, "initial"),
        tile_generated: fl(r, "tile-generated"),
    }
}
/// A member `trim-*` of `Captures` or `Gallery` (1.46); false: it is none.
fn trim_member(t: &mut lco_api::services::TrimState, p: &str, v: &Value) -> bool {
    match p {
        "trim-state" => t.state = text(v),
        "trim-strip" => t.strip = img(v.clone()),
        "trim-has-strip" => t.has_strip = flag(v.clone()),
        "trim-from" => t.from = num(v) as f32,
        "trim-to" => t.to = num(v) as f32,
        "trim-start-text" => t.start_text = text(v),
        "trim-title" => t.title = text(v),
        "trim-end-text" => t.end_text = text(v),
        _ => return false,
    }
    true
}

fn capture_items(v: &Value) -> Vec<CaptureItem> {
    super::forms::items_of(v)
        .iter()
        .map(|r| CaptureItem {
            id: tx(r, "id"),
            kind: tx(r, "kind"),
            title: tx(r, "title"),
            line: tx(r, "line"),
            thumb: img(field(r, "thumb")),
            has_thumb: fl(r, "has-thumb"),
            length_text: tx(r, "length-text"),
            when_text: tx(r, "when-text"),
            key: tx(r, "key"),
        })
        .collect()
}
fn nexus_mods(v: &Value) -> Vec<NexusMod> {
    super::forms::items_of(v).iter().map(nexus_mod_of).collect()
}
fn nexus_files(v: &Value) -> Vec<NexusFile> {
    super::forms::items_of(v)
        .iter()
        .map(|r| NexusFile {
            kind: tx(r, "kind"),
            id: tx(r, "id"),
            name: tx(r, "name"),
            version: tx(r, "version"),
            category: tx(r, "category"),
            size_text: tx(r, "size-text"),
            when_text: tx(r, "when-text"),
            detail: tx(r, "detail"),
            side_text: tx(r, "side-text"),
            number_text: tx(r, "number-text"),
            primary: fl(r, "primary"),
            state: tx(r, "state"),
        })
        .collect()
}
fn nexus_facts(v: &Value) -> Vec<NexusFact> {
    super::forms::items_of(v)
        .iter()
        .map(|r| NexusFact {
            label: tx(r, "label"),
            value: tx(r, "value"),
        })
        .collect()
}
fn intro_items(v: &Value) -> Vec<IntroItem> {
    super::forms::items_of(v)
        .iter()
        .map(|r| IntroItem {
            title: tx(r, "title"),
            by: tx(r, "by"),
            detail: tx(r, "detail"),
            image: img(field(r, "image")),
            has_image: fl(r, "has-image"),
            on: fl(r, "on"),
            have: fl(r, "have"),
            line: tx(r, "line"),
        })
        .collect()
}
fn avatar_cards(v: &Value) -> Vec<AvatarCard> {
    super::forms::items_of(v)
        .iter()
        .map(|r| AvatarCard {
            id: tx(r, "id"),
            kind: tx(r, "kind"),
            label: tx(r, "label"),
            line: tx(r, "line"),
            number: tx(r, "number"),
            number_key: tx(r, "number-key"),
            figure: tx(r, "figure"),
            action: tx(r, "action"),
        })
        .collect()
}
fn avatar_edit_cards(v: &Value) -> Vec<AvatarEditCard> {
    super::forms::items_of(v)
        .iter()
        .map(|r| AvatarEditCard {
            id: tx(r, "id"),
            label: tx(r, "label"),
            sign: tx(r, "sign"),
            enabled: fl(r, "enabled"),
            action: tx(r, "action"),
            parts: super::forms::items_of(&field(r, "parts"))
                .iter()
                .map(|p| num(p) as i32)
                .collect(),
            mirrored: fl(r, "mirrored"),
        })
        .collect()
}

fn int_of(r: &Value, k: &str) -> i32 {
    num(&field(r, k)) as i32
}
fn words_of(v: &Value) -> Vec<String> {
    super::forms::items_of(v).iter().map(text).collect()
}
fn flags_of(v: &Value) -> Vec<bool> {
    super::forms::items_of(v)
        .iter()
        .map(|x| flag(x.clone()))
        .collect()
}
fn floats_of(v: &Value) -> Vec<f32> {
    super::forms::items_of(v)
        .iter()
        .map(|x| num(x) as f32)
        .collect()
}
fn ticks_of(v: &Value) -> Vec<FrameTick> {
    super::forms::items_of(v)
        .iter()
        .map(|r| FrameTick {
            at: num(&field(r, "at")) as f32,
            text: tx(r, "text"),
        })
        .collect()
}
fn frame_sessions(v: &Value) -> Vec<FrameSession> {
    super::forms::items_of(v)
        .iter()
        .map(|r| FrameSession {
            title: tx(r, "title"),
            when: tx(r, "when"),
            length: tx(r, "length"),
            fps: tx(r, "fps"),
            limit: tx(r, "limit"),
            size: tx(r, "size"),
            picked: fl(r, "picked"),
            live: fl(r, "live"),
            art: img(field(r, "art")),
            has_art: fl(r, "has-art"),
            initial: tx(r, "initial"),
            level: int_of(r, "level"),
            key: tx(r, "key"),
            game: int_of(r, "game"),
            second: tx(r, "second"),
            fps_text: tx(r, "fps-text"),
            tile: img(field(r, "tile")),
        })
        .collect()
}
fn frame_games(v: &Value) -> Vec<FrameGame> {
    super::forms::items_of(v)
        .iter()
        .map(|r| FrameGame {
            title: tx(r, "title"),
            key: tx(r, "key"),
            art: img(field(r, "art")),
            has_art: fl(r, "has-art"),
            initial: tx(r, "initial"),
            count: int_of(r, "count"),
            first: int_of(r, "first"),
            front: int_of(r, "front"),
            when: tx(r, "when"),
            fps: tx(r, "fps"),
            level: int_of(r, "level"),
            live: fl(r, "live"),
            picked: int_of(r, "picked"),
            second: tx(r, "second"),
            fps_text: tx(r, "fps-text"),
            header: tx(r, "header"),
            tile: img(field(r, "tile")),
        })
        .collect()
}
fn frame_tiles(v: &Value) -> Vec<FrameTile> {
    super::forms::items_of(v)
        .iter()
        .map(|r| FrameTile {
            id: tx(r, "id"),
            label: tx(r, "label"),
            value: tx(r, "value"),
            unit: tx(r, "unit"),
            sub: tx(r, "sub"),
            level: int_of(r, "level"),
            meter: num(&field(r, "meter")) as f32,
        })
        .collect()
}
fn compare_rows(v: &Value) -> Vec<FrameCompareRow> {
    super::forms::items_of(v)
        .iter()
        .map(|r| FrameCompareRow {
            id: tx(r, "id"),
            label: tx(r, "label"),
            values: words_of(&field(r, "values")),
            deltas: words_of(&field(r, "deltas")),
            better: super::forms::items_of(&field(r, "better"))
                .iter()
                .map(|x| num(x) as i32)
                .collect(),
            bars: super::forms::items_of(&field(r, "bars"))
                .iter()
                .map(|x| num(x) as f32)
                .collect(),
        })
        .collect()
}
fn guide_rows(v: &Value) -> Vec<GuideRow> {
    super::forms::items_of(v)
        .iter()
        .map(|r| GuideRow {
            id: tx(r, "id"),
            label: tx(r, "label"),
            detail: tx(r, "detail"),
            enabled: fl(r, "enabled"),
            off: fl(r, "off"),
            pad: fl(r, "pad"),
            wireless: fl(r, "wireless"),
            slot: int_of(r, "slot"),
            up: fl(r, "up"),
            down: fl(r, "down"),
            ident: fl(r, "ident"),
            family: tx(r, "family"),
            profile: tx(r, "profile"),
            checked: fl(r, "checked"),
            battery: int_of(r, "battery"),
            battery_bars: int_of(r, "battery-bars"),
            battery_text: tx(r, "battery-text"),
            charging: fl(r, "charging"),
            model: tx(r, "model"),
            link: tx(r, "link"),
        })
        .collect()
}
fn form_facts(v: &Value) -> Vec<FormFact> {
    super::forms::items_of(v)
        .iter()
        .map(|r| FormFact {
            key: tx(r, "key"),
            label: tx(r, "label"),
            value: tx(r, "value"),
            note: tx(r, "note"),
            kind: tx(r, "kind"),
        })
        .collect()
}
fn pair_of(r: &Value) -> lco_api::mirror::Pair {
    lco_api::mirror::Pair {
        id: tx(r, "id"),
        key: tx(r, "key"),
        value: tx(r, "value"),
        secret: fl(r, "secret"),
        secret_set: fl(r, "secret-set"),
        error: tx(r, "error"),
        inherited: fl(r, "inherited"),
        source: tx(r, "source"),
        shown: tx(r, "shown"),
        note: tx(r, "note"),
        line: tx(r, "line"),
    }
}
fn choices_of(v: &Value) -> Vec<Choice> {
    super::forms::items_of(v).iter().map(choice_of).collect()
}
/// A `FormRow` as Live holds it (47 fields).
fn form_row_of(r: &Value) -> lco_api::mirror::FormRow {
    lco_api::mirror::FormRow {
        id: tx(r, "id"),
        kind: tx(r, "kind"),
        label: tx(r, "label"),
        help: tx(r, "help"),
        text: tx(r, "text"),
        num: num(&field(r, "num")) as f32,
        flag: fl(r, "flag"),
        choices: choices_of(&field(r, "choices")),
        selected: int_of(r, "selected"),
        placeholder: tx(r, "placeholder"),
        min: num(&field(r, "min")) as f32,
        max: num(&field(r, "max")) as f32,
        step: num(&field(r, "step")) as f32,
        unit: tx(r, "unit"),
        enabled: fl(r, "enabled"),
        visible: fl(r, "visible"),
        dirty: fl(r, "dirty"),
        error: tx(r, "error"),
        secret_set: fl(r, "secret-set"),
        route: tx(r, "route"),
        badge: tx(r, "badge"),
        danger: fl(r, "danger"),
        inherited: fl(r, "inherited"),
        inherited_from: tx(r, "inherited-from"),
        default_text: tx(r, "default-text"),
        pairs: super::forms::items_of(&field(r, "pairs"))
            .iter()
            .map(pair_of)
            .collect(),
        unset: fl(r, "unset"),
        glyph: tx(r, "glyph"),
        shown: tx(r, "shown"),
        note: tx(r, "note"),
        has_value: fl(r, "has-value"),
        side_text: tx(r, "side-text"),
        can_reset: fl(r, "can-reset"),
        opens: tx(r, "opens"),
        gear: fl(r, "gear"),
        actions: choices_of(&field(r, "actions")),
        picker: fl(r, "picker"),
        together: fl(r, "together"),
        own: tx(r, "own"),
        plain_count: int_of(r, "plain-count"),
        pad_mask: int_of(r, "pad-mask"),
        plain_at: int_of(r, "plain-at"),
        swatch: fl(r, "swatch"),
        camera: tx(r, "camera"),
        head_text: tx(r, "head-text"),
        pad_model: tx(r, "pad-model"),
        pad_lit: int_of(r, "pad-lit"),
    }
}
/// `Forms.current` as Live puts it (28 fields). A value that is no struct is not a form: `None` (the string path).
fn form_of(v: &Value) -> Option<lco_api::mirror::Form> {
    if !matches!(v, Value::Struct(_)) {
        return None;
    }
    Some(lco_api::mirror::Form {
        id: tx(v, "id"),
        title: tx(v, "title"),
        subtitle: tx(v, "subtitle"),
        pages: words_of(&field(v, "pages")),
        page: int_of(v, "page"),
        rows: super::forms::items_of(&field(v, "rows"))
            .iter()
            .map(form_row_of)
            .collect(),
        dirty: fl(v, "dirty"),
        can_save: fl(v, "can-save"),
        can_revert: fl(v, "can-revert"),
        errors: int_of(v, "errors"),
        footer: tx(v, "footer"),
        page_icons: words_of(&field(v, "page-icons")),
        save_label: tx(v, "save-label"),
        page_ids: words_of(&field(v, "page-ids")),
        brief: tx(v, "brief"),
        page_glyphs: words_of(&field(v, "page-glyphs")),
        note: tx(v, "note"),
        ring: words_of(&field(v, "ring")),
        style: tx(v, "style"),
        direct: fl(v, "direct"),
        nested: fl(v, "nested"),
        setting_count: int_of(v, "setting-count"),
        button_count: int_of(v, "button-count"),
        up: tx(v, "up"),
        level: tx(v, "level"),
        sub_row: int_of(v, "sub-row"),
        own_back: fl(v, "own-back"),
        pad_model: tx(v, "pad-model"),
    })
}
fn channel_item(r: &Value) -> ChannelItem {
    ChannelItem {
        id: tx(r, "id"),
        kind: tx(r, "kind"),
        label: tx(r, "label"),
        detail: tx(r, "detail"),
        icon: tx(r, "icon"),
        game: game_of(&field(r, "game")),
        has_game: fl(r, "has-game"),
        art: img(field(r, "art")),
        has_art: fl(r, "has-art"),
        count: int_of(r, "count"),
        has_count: fl(r, "has-count"),
        enabled: fl(r, "enabled"),
        state: tx(r, "state"),
        badge: tx(r, "badge"),
        title: tx(r, "title"),
        art_full: fl(r, "art-full"),
        face: tx(r, "face"),
        figure_id: tx(r, "figure-id"),
        sign: tx(r, "sign"),
        actions: action_items(&field(r, "actions")),
        logo: img(field(r, "logo")),
        has_logo: fl(r, "has-logo"),
        line: tx(r, "line"),
        covers: super::forms::items_of(&field(r, "covers"))
            .into_iter()
            .map(img)
            .collect(),
    }
}
fn channel_of(r: &Value) -> Channel {
    Channel {
        id: tx(r, "id"),
        label: tx(r, "label"),
        kind: tx(r, "kind"),
        items: super::forms::items_of(&field(r, "items"))
            .iter()
            .map(channel_item)
            .collect(),
        count: int_of(r, "count"),
        at: int_of(r, "at"),
        loading: fl(r, "loading"),
        empty_reason: tx(r, "empty-reason"),
        count_text: tx(r, "count-text"),
        empty_label: tx(r, "empty-label"),
        empty_detail: tx(r, "empty-detail"),
        arrange: fl(r, "arrange"),
        left_out: super::forms::items_of(&field(r, "left-out"))
            .iter()
            .map(channel_item)
            .collect(),
    }
}
fn channels(v: &Value) -> Vec<Channel> {
    super::forms::items_of(v).iter().map(channel_of).collect()
}
fn field_val(r: &Value) -> Field {
    Field {
        key: tx(r, "key"),
        label: tx(r, "label"),
        kind: tx(r, "kind"),
        state: tx(r, "state"),
        text: tx(r, "text"),
        num: num(&field(r, "num")) as f32,
        progress: num(&field(r, "progress")) as f32,
        color: colour(field(r, "color")),
        has_color: fl(r, "has-color"),
        icon: tx(r, "icon"),
        group: tx(r, "group"),
        order: int_of(r, "order"),
        source: tx(r, "source"),
        provenance: tx(r, "provenance"),
        stale: fl(r, "stale"),
        overridden: fl(r, "overridden"),
        url: tx(r, "url"),
        secondary: tx(r, "secondary"),
        items: words_of(&field(r, "items")),
        raw: tx(r, "raw"),
        as_of_s: int_of(r, "as-of-s"),
        rank: int_of(r, "rank"),
        verdict: tx(r, "verdict"),
        live: fl(r, "live"),
        badge: tx(r, "badge"),
    }
}
fn fields_val(v: &Value) -> Vec<Field> {
    super::forms::items_of(v).iter().map(field_val).collect()
}
fn media_item(r: &Value) -> MediaItem {
    MediaItem {
        role: tx(r, "role"),
        image: img(field(r, "image")),
        aspect: num(&field(r, "aspect")) as f32,
        credit: tx(r, "credit"),
        has: fl(r, "has"),
    }
}
fn media_set(r: &Value) -> MediaSet {
    MediaSet {
        tile: img(field(r, "tile")),
        cover: img(field(r, "cover")),
        logo: img(field(r, "logo")),
        hero: img(field(r, "hero")),
        hero_blur: img(field(r, "hero-blur")),
        banner: img(field(r, "banner")),
        icon: img(field(r, "icon")),
        has_cover: fl(r, "has-cover"),
        has_logo: fl(r, "has-logo"),
        has_hero: fl(r, "has-hero"),
        has_banner: fl(r, "has-banner"),
        has_icon: fl(r, "has-icon"),
        cover_aspect: num(&field(r, "cover-aspect")) as f32,
        accent: colour(field(r, "accent")),
        has_accent: fl(r, "has-accent"),
        has_video: fl(r, "has-video"),
        credit: tx(r, "credit"),
        extra: super::forms::items_of(&field(r, "extra"))
            .iter()
            .map(media_item)
            .collect(),
        has_hero_blur: fl(r, "has-hero-blur"),
        tile_generated: fl(r, "tile-generated"),
    }
}
fn choice_of(r: &Value) -> Choice {
    Choice {
        id: tx(r, "id"),
        label: tx(r, "label"),
        detail: tx(r, "detail"),
        icon: tx(r, "icon"),
        checked: fl(r, "checked"),
        enabled: fl(r, "enabled"),
        mixed: fl(r, "mixed"),
        color: colour(field(r, "color")),
        has_color: fl(r, "has-color"),
        count: int_of(r, "count"),
        has_count: fl(r, "has-count"),
        shown: tx(r, "shown"),
        group: tx(r, "group"),
        slot: int_of(r, "slot"),
        figure: tx(r, "figure"),
    }
}
/// A `GameDetail` as Live holds it (`Attract.item`).
fn detail_val(r: &Value) -> GameDetail {
    GameDetail {
        game: game_of(&field(r, "game")),
        media: media_set(&field(r, "media")),
        description: tx(r, "description"),
        fields: fields_val(&field(r, "fields")),
        screenshots: super::forms::items_of(&field(r, "screenshots"))
            .into_iter()
            .map(img)
            .collect(),
        versions: super::forms::items_of(&field(r, "versions"))
            .iter()
            .map(choice_of)
            .collect(),
        loading: fl(r, "loading"),
        shots: super::forms::items_of(&field(r, "shots"))
            .iter()
            .map(media_item)
            .collect(),
        about: tx(r, "about"),
        about_label: tx(r, "about-label"),
        size_text: tx(r, "size-text"),
        source_text: tx(r, "source-text"),
        side_lines: tx(r, "side-lines"),
    }
}
fn news_items(v: &Value) -> Vec<NewsItem> {
    super::forms::items_of(v)
        .iter()
        .map(|r| NewsItem {
            key: tx(r, "key"),
            title: tx(r, "title"),
            text: tx(r, "text"),
            date_text: tx(r, "date-text"),
            source: tx(r, "source"),
            image: img(field(r, "image")),
            has_image: fl(r, "has-image"),
            is_new: fl(r, "is-new"),
            hot: fl(r, "hot"),
            byline: tx(r, "byline"),
            second: tx(r, "second"),
            flag_text: tx(r, "flag-text"),
        })
        .collect()
}
fn save_backups(v: &Value) -> Vec<SaveBackup> {
    super::forms::items_of(v)
        .iter()
        .map(|r| SaveBackup {
            id: tx(r, "id"),
            when_text: tx(r, "when-text"),
            comment: tx(r, "comment"),
            os: tx(r, "os"),
            locked: fl(r, "locked"),
        })
        .collect()
}
fn music_items(v: &Value) -> Vec<MusicItem> {
    super::forms::items_of(v)
        .iter()
        .map(|r| MusicItem {
            label: tx(r, "label"),
            detail: tx(r, "detail"),
            image: img(field(r, "image")),
            has_image: fl(r, "has-image"),
        })
        .collect()
}
fn action_items(v: &Value) -> Vec<ActionItem> {
    super::forms::items_of(v)
        .iter()
        .map(|r| ActionItem {
            id: tx(r, "id"),
            label: tx(r, "label"),
            icon: tx(r, "icon"),
            group: tx(r, "group"),
            enabled: fl(r, "enabled"),
            danger: fl(r, "danger"),
            checked: fl(r, "checked"),
            has_submenu: fl(r, "has-submenu"),
            hint: tx(r, "hint"),
            glyph: tx(r, "glyph"),
            quit: fl(r, "quit"),
            // 1.35: the meter of a hot row of the guide
            level: num(&field(r, "level")) as f32,
            sign: tx(r, "sign"),
        })
        .collect()
}
fn avatar_presets(v: &Value) -> Vec<AvatarPreset> {
    super::forms::items_of(v)
        .iter()
        .map(|r| AvatarPreset {
            id: tx(r, "id"),
            label: tx(r, "label"),
            tone: tx(r, "tone"),
        })
        .collect()
}
/// A layer of attract mode as Live holds it (1.61).
fn attract_layer(r: &Value) -> AttractLayer {
    AttractLayer {
        key: tx(r, "key"),
        film: fl(r, "film"),
        media: media_set(&field(r, "media")),
    }
}
/// Live's put of `Attract.<p>` as the one typed member it is. `None`: no such member.
fn attract_part(p: &str, v: &Value) -> Option<AttractPart> {
    Some(match p {
        "active" => AttractPart::Active(flag(v.clone())),
        "mode" => AttractPart::Mode(text(v)),
        "item" => AttractPart::Item(Box::new(detail_val(v))),
        "clock-text" => AttractPart::ClockText(text(v)),
        "elapsed-s" => AttractPart::ElapsedS(num(v) as i32),
        "lower" => AttractPart::Lower(Box::new(attract_layer(v))),
        "upper" => AttractPart::Upper(Box::new(attract_layer(v))),
        "lower-frame" => AttractPart::LowerFrame(img(v.clone())),
        "upper-frame" => AttractPart::UpperFrame(img(v.clone())),
        "upper-shown" => AttractPart::UpperShown(flag(v.clone())),
        "blend-ms" => AttractPart::BlendMs(num(v) as i32),
        "covered" => AttractPart::Covered(flag(v.clone())),
        "name-shown" => AttractPart::NameShown(flag(v.clone())),
        "name-ms" => AttractPart::NameMs(num(v) as i32),
        "clock-shown" => AttractPart::ClockShown(flag(v.clone())),
        "shade-shown" => AttractPart::ShadeShown(flag(v.clone())),
        "keys-shown" => AttractPart::KeysShown(flag(v.clone())),
        "swapped" => AttractPart::Swapped(flag(v.clone())),
        "light" => AttractPart::Light(num(v) as f32),
        "drift-x" => AttractPart::DriftX(num(v) as f32),
        "drift-y" => AttractPart::DriftY(num(v) as f32),
        "drift-ms" => AttractPart::DriftMs(num(v) as i32),
        _ => return None,
    })
}
/// Live's put of `Music.<p>` as the one typed member it is, by the member's name. `None`: no such member.
fn music_part(p: &str, v: &Value) -> Option<MusicPart> {
    let m: &'static str = MUSIC_MEMBERS.iter().copied().find(|m| *m == p)?;
    Some(match m {
        "there" | "playing" | "song" | "has-cover" | "shuffled" | "has-volume"
        | "lists-available" | "busy" | "game-music" => MusicPart::Flag(m, flag(v.clone())),
        "again" => MusicPart::Int(m, num(v) as i32),
        "part" | "volume" => MusicPart::Float(m, num(v) as f32),
        "cover" => MusicPart::Cover(img(v.clone())),
        "items" => MusicPart::Items(music_items(v)),
        _ => MusicPart::Text(m, text(v)),
    })
}
/// Live's put of `PadTest.<p>` as the one typed member it is, by the member's name (the type of a number is the member's:
/// `buttons` is an int, the rest are floats). `None`: no such member.
fn padtest_part(p: &str, v: &Value) -> Option<PadTestPart> {
    let m: &'static str = PADTEST_MEMBERS.iter().copied().find(|m| *m == p)?;
    Some(match m {
        "active" | "show-zones" => PadTestPart::Flag(m, flag(v.clone())),
        "title" | "family" | "model" | "highlight" => PadTestPart::Text(m, text(v)),
        "buttons" => PadTestPart::Int(m, num(v) as i32),
        _ => PadTestPart::Float(m, num(v) as f32),
    })
}
/// Live's put of `Frames.<p>` as the one typed member it is, by the member's name and the shape of the value. `None`:
/// no such member (the put stays Live's).
fn frames_part(p: &str, v: &Value) -> Option<FramesPart> {
    let m: &'static str = FRAMES_MEMBERS.iter().copied().find(|m| *m == p)?;
    Some(match (m, v) {
        ("vrr-low" | "vrr-high" | "vrr-at", _) => FramesPart::Float(m, num(v) as f32),
        ("sessions", _) => FramesPart::Sessions(frame_sessions(v)),
        ("games", _) => FramesPart::Games(frame_games(v)),
        ("tiles", _) => FramesPart::Tiles(frame_tiles(v)),
        ("chart-y" | "chart-x" | "histogram-x", _) => FramesPart::Ticks(m, ticks_of(v)),
        ("chart-legend" | "warnings" | "compare-heads" | "compare-paths" | "meta", _) => {
            FramesPart::Words(m, words_of(v))
        }
        ("histogram", _) => FramesPart::Bars(
            super::forms::items_of(v)
                .iter()
                .map(|x| num(x) as f32)
                .collect(),
        ),
        ("compare", _) => FramesPart::Compare(compare_rows(v)),
        ("hero", _) => FramesPart::Picture(img(v.clone())),
        (_, Value::Bool(b)) => FramesPart::Flag(m, *b),
        (_, Value::String(_)) => FramesPart::Text(m, text(v)),
        (_, Value::Number(_)) => FramesPart::Int(m, num(v) as i32),
        _ => return None,
    })
}

fn flag(v: Value) -> bool {
    matches!(v, Value::Bool(true))
}
fn img(v: Value) -> Image {
    match v {
        Value::Image(i) => i,
        _ => Image::default(),
    }
}
fn colour(v: Value) -> Color {
    match v {
        Value::Brush(Brush::SolidColor(c)) => c,
        _ => Color::default(),
    }
}
fn badge_of(b: &Value) -> Badge {
    let t = |k: &str| text(&field(b, k));
    Badge {
        key: t("key"),
        label: t("label"),
        icon: t("icon"),
        kind: t("kind"),
        tone: t("tone"),
        progress: num(&field(b, "progress")) as f32,
        value: t("value"),
        importance: num(&field(b, "importance")) as i32,
        scope: t("scope"),
        color_token: t("color-token"),
        source: t("source"),
        description: t("description"),
    }
}
/// The typed `Game` of one of Live's per-game values.
pub(super) fn game_of(g: &Value) -> Game {
    let t = |k: &str| text(&field(g, k));
    let x = |k: &str| num(&field(g, k)) as f32;
    let i = |k: &str| num(&field(g, k)) as i32;
    let f = |k: &str| flag(field(g, k));
    Game {
        key: t("key"),
        name: t("name"),
        sort_name: t("sort-name"),
        slug: t("slug"),
        runner: t("runner"),
        runner_label: t("runner-label"),
        platform: t("platform"),
        store: t("store"),
        state: t("state"),
        installed: f("installed"),
        running: f("running"),
        favourite: f("favourite"),
        hidden: f("hidden"),
        is_new: f("is-new"),
        playtime_s: i("playtime-s"),
        last_played_s: i("last-played-s"),
        playtime_text: t("playtime-text"),
        last_played_text: t("last-played-text"),
        tile: img(field(g, "tile")),
        cover: img(field(g, "cover")),
        icon: img(field(g, "icon")),
        has_cover: f("has-cover"),
        has_icon: f("has-icon"),
        accent: colour(field(g, "accent")),
        has_accent: f("has-accent"),
        badges: match field(g, "badges") {
            Value::Model(m) => m.iter().map(|b| badge_of(&b)).collect(),
            _ => vec![],
        },
        progress: x("progress"),
        subtitle: t("subtitle"),
        tile_generated: f("tile-generated"),
        second_line: t("second-line"),
        hours_text: t("hours-text"),
        last_text: t("last-text"),
        played_line: t("played-line"),
        playtime_part: x("playtime-part"),
        playtime_share: x("playtime-share"),
        playtime_share_text: t("playtime-share-text"),
        side_lines: t("side-lines"),
    }
}
/// A fact of the library as `choose` makes it.
fn fact(key: &str, label: &str, text: String) -> Field {
    Field {
        key: key.into(),
        label: label.into(),
        kind: "text".into(),
        state: if text.is_empty() { "unknown" } else { "value" }.into(),
        text,
        ..Field::default()
    }
}
fn typed(mut f: Field, kind: &str, num: f32, rank: i32) -> Field {
    f.kind = kind.into();
    f.num = num;
    f.group = "stats".into();
    f.rank = rank;
    f
}
/// A fact of the game page, as the Hub writes it.
fn field_of(d: &lco_media::page::FieldData) -> Field {
    Field {
        key: d.key.into(),
        label: d.label.into(),
        kind: d.kind.into(),
        state: "value".into(),
        text: d.text.clone(),
        num: d.num as f32,
        progress: -1.0,
        group: d.group.into(),
        secondary: d.secondary.clone(),
        raw: d.raw.clone(),
        as_of_s: -1,
        rank: d.rank,
        verdict: d.verdict.into(),
        live: d.live,
        badge: d.badge.clone(),
        items: d.items.clone(),
        ..Field::default()
    }
}

impl Spike {
    /// The typed layer, always built (E3-5d.2: the string path is gone, there is no switch).
    pub(super) fn new(c: &ComponentInstance) -> Spike {
        let mut host = ApiHost::new();
        host.attach(Rc::new(LiveSink::new(c.as_weak())));
        let sp = Spike::with_host(host);
        sp.has_padtest
            .set(c.get_global_property("PadTest", "active").is_ok());
        sp
    }

    fn with_host(host: ApiHost) -> Spike {
        Spike {
            held: Default::default(),
            host: RefCell::new(host),
            pending: Default::default(),
            has_padtest: Cell::new(true),
            warned: Default::default(),
        }
    }

    /// A put with no typed route is dropped, not written as a string: said once per member (the nets fail on it).
    pub(super) fn dropped(&self, g: &str, p: &str) {
        if self.warned.borrow_mut().insert(format!("{g}.{p}")) {
            tracing::error!("{g}.{p}: no typed route, the put is dropped");
        }
    }

    /// The numbers Live counts up, as the typed layer holds them (`None`: not typed, ask the instance).
    pub(super) fn held_count(&self, g: &str, p: &str) -> Option<i32> {
        let held = self.held.borrow();
        let (f, sh) = (&held.family, &held.shell);
        match (g, p) {
            // E3-5b.2b: Live counts `Nav.focus-gen` up from what it read; a send held in `pending` is not on the instance yet
            ("Nav", "focus-gen") => Some(sh.nav.focus_gen),
            ("Scenery", "art-revision") => Some(f.scenery.art_rev),
            ("Scenery", "logo-revision") => Some(f.scenery.logo_rev),
            ("Decks", "revision") => Some(f.decks.revision),
            ("Params", "revision") => Some(f.params.revision),
            _ => None,
        }
    }

    /// The words of `Nav` Live reads back (`route`, `page`, `layer`) as the typed layer holds them (`None`: not typed, ask
    /// the instance).
    pub(super) fn held_nav_word(&self, p: &str) -> Option<String> {
        let h = self.held.borrow();
        let n = &h.shell.nav;
        match p {
            "route" => Some(n.route.clone()),
            "page" => Some(n.page.clone()),
            "layer" => Some(n.layer.clone()),
            _ => None,
        }
    }

    /// E3-5b.2b part 2: what Live reads back of `Motion`, `System`, `Session`, `Dialog` and `Toasts` (`None`: not typed, ask
    /// the instance).
    pub(super) fn held_shell_value(&self, g: &str, p: &str) -> Option<Value> {
        use lco_api::value::ToValue;
        let h = self.held.borrow();
        shell::readback(&h.shell, g, p)
            .or_else(|| menu::readback(&h.menu, g, p))
            .or_else(|| match (g, p) {
                // E3-5b.2c: the guide's tabs and shelves follow the profile's name and the library's title
                ("Profile", "name") => Some(h.profile.name.to_value()),
                ("Library", "view-title") => Some(h.family.library.view_title.to_value()),
                // E3-5b.2c.2b: Live reads the form back to change `direct`/`level`, to find a row, to compare layouts. The
                // typed state is the latest put, also while it waits in `pending`
                ("Forms", "current") => h.forms_current.clone(),
                ("Forms", "cursor-page") => Some(h.forms.cursor_page.to_value()),
                // E3-5b.2c.2b: the game in front (`menu_subtitle`, the menu's `invoke-menu`)
                ("Library", "selected") => h.selected.as_ref().map(|d| d.to_value()),
                ("Library", "has-selected") => h.selected.as_ref().map(|_| Value::Bool(true)),
                _ => None,
            })
    }

    /// Live's put of a member goes here: the value becomes the typed state (`Held`, which
    /// the host's `Services` hands over) and the group is sent through `submit`. `true`: taken, Live puts nothing. The
    /// caller holds no borrow of Live's state (the send can call back into Live).
    /// E3-5e.3: a member of the page family the host made typed already (the filter layer's rows, the presets): held, then
    /// sent alone, as `take` does for a put of Live's.
    pub(super) fn take_lib(&self, part: lco_api::page_family::LibraryPart) {
        self.take_part(page::Part::Library(part));
    }
    pub(super) fn take_presets(&self, part: lco_api::page_family::PresetsPart) {
        self.take_part(page::Part::Presets(part));
    }
    fn take_part(&self, part: page::Part) {
        part.apply(&mut self.held.borrow_mut().family);
        self.submit(Work::Family(part));
    }
    pub(super) fn take(&self, g: &str, p: &str, v: &Value) -> bool {
        if page::is_family(g) {
            // E3-5b.1: one member of the page family: the part is held, then sent alone
            if let Some(part) = page::part_of(g, p, v) {
                part.apply(&mut self.held.borrow_mut().family);
                self.submit(Work::Family(part));
                return true;
            }
        }
        if shell::is_shell(g) {
            // E3-5b.2b: one member of the shell family: the part is held, then sent alone
            if let Some(part) = shell::part_of(g, p, v) {
                part.apply(&mut self.held.borrow_mut().shell);
                self.submit(Work::Shell(part));
                return true;
            }
            // a member not taken is a value of the wrong shape: `Live::put` drops it (the typed copy that is read back
            // stays the last good one)
            return false;
        }
        if menu::is_menu(g) {
            // E3-5b.2c part 1: one member of the menu family: the part is held, then sent alone
            if let Some(part) = menu::part_of(g, p, v) {
                part.apply(&mut self.held.borrow_mut().menu);
                self.submit(Work::Menu(part));
                return true;
            }
        }
        match g {
            "Pads" => {
                let s = {
                    let mut h = self.held.borrow_mut();
                    match p {
                        "managed" => h.pads.managed = flag(v.clone()),
                        "busy" => h.pads.busy = flag(v.clone()),
                        "items" => h.pads.items = pad_items(v),
                        _ => return false,
                    }
                    h.pads.clone()
                };
                self.submit(Work::Pads(Box::new(s)));
            }
            "Shaders" => {
                let s = {
                    let mut h = self.held.borrow_mut();
                    let m = &mut h.shaders;
                    match p {
                        "state" => m.state = text(v),
                        "state-text" => m.state_text = text(v),
                        "gpu-line" => m.gpu_line = text(v),
                        "position-text" => m.position_text = text(v),
                        "empty-text" => m.empty_text = text(v),
                        "detail-name" => m.detail_name = text(v),
                        "detail-initial" => m.detail_initial = text(v),
                        "detail-text" => m.detail_text = text(v),
                        "detail-note" => m.detail_note = text(v),
                        "play-text" => m.play_text = text(v),
                        "compile-text" => m.compile_text = text(v),
                        "now-head" => m.now_head = text(v),
                        "now-count" => m.now_count = text(v),
                        "now-name" => m.now_name = text(v),
                        "now-initial" => m.now_initial = text(v),
                        "now-percent-text" => m.now_percent_text = text(v),
                        "now-left-text" => m.now_left_text = text(v),
                        "now-note" => m.now_note = text(v),
                        "waiting-head" => m.waiting_head = text(v),
                        "waiting-count" => m.waiting_count = text(v),
                        "done-head" => m.done_head = text(v),
                        "done-count" => m.done_count = text(v),
                        "queue-note" => m.queue_note = text(v),
                        "queue-empty-text" => m.queue_empty_text = text(v),
                        "move-text" => m.move_text = text(v),
                        "pause-text" => m.pause_text = text(v),
                        "remove-text" => m.remove_text = text(v),
                        "version-line" => m.version_line = text(v),
                        "blade-line" => m.blade_line = text(v),
                        "blade-detail" => m.blade_detail = text(v),
                        "available" => m.available = flag(v.clone()),
                        "has-detail" => m.has_detail = flag(v.clone()),
                        "detail-has-art" => m.detail_has_art = flag(v.clone()),
                        "detail-tile-generated" => m.detail_tile_generated = flag(v.clone()),
                        "can-play" => m.can_play = flag(v.clone()),
                        "has-now" => m.has_now = flag(v.clone()),
                        "now-has-art" => m.now_has_art = flag(v.clone()),
                        "now-tile-generated" => m.now_tile_generated = flag(v.clone()),
                        "paused" => m.paused = flag(v.clone()),
                        "blade-alert" => m.blade_alert = flag(v.clone()),
                        "tab" => m.tab = num(v) as i32,
                        "cursor" => m.cursor = num(v) as i32,
                        "blade-count" => m.blade_count = num(v) as i32,
                        "now-progress" => m.now_progress = num(v) as f32,
                        "blade-progress" => m.blade_progress = num(v) as f32,
                        "detail-art" => m.detail_art = img(v.clone()),
                        "now-art" => m.now_art = img(v.clone()),
                        "tabs" => m.tabs = words_of(v),
                        "rows" => m.rows = shader_rows(v),
                        "detail-lines" => m.detail_lines = words_of(v),
                        "detail-chips" => m.detail_chips = shader_chips(v),
                        "detail-cards" => m.detail_cards = shader_cards(v),
                        "detail-switches" => m.detail_switches = shader_switches(v),
                        "now-cards" => m.now_cards = shader_cards(v),
                        "waiting" => m.waiting = shader_jobs(v),
                        "done" => m.done = shader_jobs(v),
                        "settings" => m.settings = shader_switches(v),
                        // 1.28: the game page
                        "game-open" => m.game_open = flag(v.clone()),
                        "game-tabs" => m.game_tabs = words_of(v),
                        "game-tab" => m.game_tab = num(v) as i32,
                        "game-cursor" => m.game_cursor = num(v) as i32,
                        "game-verdict" => m.game_verdict = text(v),
                        "game-verdict-tone" => m.game_verdict_tone = text(v),
                        "game-progress" => m.game_progress = num(v) as f32,
                        "game-ring" => m.game_ring = num(v) as f32,
                        "game-ring-text" => m.game_ring_text = text(v),
                        "game-ring-note" => m.game_ring_note = text(v),
                        "game-cards" => m.game_cards = shader_cards(v),
                        "game-play-head" => m.game_play_head = text(v),
                        "game-play-side" => m.game_play_side = text(v),
                        "game-play-segments" => m.game_play_segments = shader_segments(v),
                        "game-play-text" => m.game_play_text = text(v),
                        "game-note" => m.game_note = text(v),
                        "game-actions-head" => m.game_actions_head = text(v),
                        "game-actions" => m.game_actions = shader_switches(v),
                        "game-help" => m.game_help = text(v),
                        "game-facts-head" => m.game_facts_head = text(v),
                        "game-facts" => m.game_facts = shader_cards(v),
                        "game-last-head" => m.game_last_head = text(v),
                        "game-last-side" => m.game_last_side = text(v),
                        "game-last-text" => m.game_last_text = text(v),
                        "game-chart" => m.game_chart = text(v),
                        "game-chart-area" => m.game_chart_area = text(v),
                        "game-chart-x" => m.game_chart_x = ticks_of(v),
                        "game-chart-y" => m.game_chart_y = ticks_of(v),
                        "game-chart-marks" => m.game_chart_marks = shader_marks(v),
                        "game-chart-keys" => m.game_chart_keys = shader_segments(v),
                        "game-chart-note" => m.game_chart_note = text(v),
                        "game-last-cards" => m.game_last_cards = shader_cards(v),
                        "game-sessions-head" => m.game_sessions_head = text(v),
                        "game-sessions-side" => m.game_sessions_side = text(v),
                        "game-sessions" => m.game_sessions = words_of(v),
                        "game-session" => m.game_session = num(v) as i32,
                        "game-settings-head" => m.game_settings_head = text(v),
                        "game-settings" => m.game_settings = shader_switches(v),
                        "game-settings-note" => m.game_settings_note = text(v),
                        "game-settings-title" => m.game_settings_title = text(v),
                        "game-settings-text" => m.game_settings_text = text(v),
                        "game-record-head" => m.game_record_head = text(v),
                        "game-record-facts" => m.game_record_facts = shader_cards(v),
                        "game-last-compile-head" => m.game_last_compile_head = text(v),
                        "game-last-compile-text" => m.game_last_compile_text = text(v),
                        _ => return false,
                    }
                    m.clone()
                };
                self.submit(Work::Shaders(Box::new(s)));
            }
            "Downloads" => {
                let s = {
                    let mut h = self.held.borrow_mut();
                    let m = &mut h.downloads;
                    match p {
                        "state" => m.state = text(v),
                        "state-text" => m.state_text = text(v),
                        "engine-line" => m.engine_line = text(v),
                        "position-text" => m.position_text = text(v),
                        "empty-text" => m.empty_text = text(v),
                        "summary-line" => m.summary_line = text(v),
                        "act-text" => m.act_text = text(v),
                        "pause-text" => m.pause_text = text(v),
                        "remove-text" => m.remove_text = text(v),
                        "all-text" => m.all_text = text(v),
                        "simultaneous-text" => m.simultaneous_text = text(v),
                        "speed-limit-text" => m.speed_limit_text = text(v),
                        "folder-text" => m.folder_text = text(v),
                        "available" => m.available = flag(v.clone()),
                        "paused-all" => m.paused_all = flag(v.clone()),
                        "cursor" => m.cursor = num(v) as i32,
                        "simultaneous" => m.simultaneous = num(v) as i32,
                        "speed-limit" => m.speed_limit = num(v) as i32,
                        "total-progress" => m.total_progress = num(v) as f32,
                        "items" => m.items = download_items(v),
                        _ => return false,
                    }
                    m.clone()
                };
                self.submit(Work::Downloads(Box::new(s)));
            }
            "ModsMenu" => {
                let s = {
                    let mut h = self.held.borrow_mut();
                    let m = &mut h.mods_menu;
                    match p {
                        "tabbed" => m.tabbed = flag(v.clone()),
                        "tabs" => m.tabs = words_of(v),
                        "tab" => m.tab = num(v) as i32,
                        "sub-tabs" => m.sub_tabs = words_of(v),
                        "sub-tab" => m.sub_tab = num(v) as i32,
                        "title" => m.title = text(v),
                        "locked" => m.locked = flag(v.clone()),
                        "state" => m.state = text(v),
                        "state-text" => m.state_text = text(v),
                        "count-text" => m.count_text = text(v),
                        "items" => m.items = mods_rows(v),
                        "cursor" => m.cursor = num(v) as i32,
                        "position-text" => m.position_text = text(v),
                        "head" => m.head = text(v),
                        "facts" => m.facts = nexus_facts(v),
                        "note" => m.note = text(v),
                        "foot" => m.foot = text(v),
                        "progress" => m.progress = num(v) as f32,
                        "percent-text" => m.percent_text = text(v),
                        "left-text" => m.left_text = text(v),
                        "right-text" => m.right_text = text(v),
                        "notice" => m.notice = text(v),
                        "busy" => m.busy = flag(v.clone()),
                        "busy-text" => m.busy_text = text(v),
                        "busy-progress" => m.busy_progress = num(v) as f32,
                        "act-text" => m.act_text = text(v),
                        "x-text" => m.x_text = text(v),
                        "y-text" => m.y_text = text(v),
                        "start-text" => m.start_text = text(v),
                        _ => return false,
                    }
                    m.clone()
                };
                self.submit(Work::ModsMenu(Box::new(s)));
            }
            "ModList" => {
                let s = {
                    let mut h = self.held.borrow_mut();
                    let m = &mut h.mod_list;
                    match p {
                        "state" => m.state = text(v),
                        "state-text" => m.state_text = text(v),
                        "title" => m.title = text(v),
                        "summary-line" => m.summary_line = text(v),
                        "notice" => m.notice = text(v),
                        "items" => m.items = mod_items(v),
                        "cursor" => m.cursor = num(v) as i32,
                        "position-text" => m.position_text = text(v),
                        "moving" => m.moving = flag(v.clone()),
                        "busy" => m.busy = flag(v.clone()),
                        "busy-text" => m.busy_text = text(v),
                        "progress" => m.progress = num(v) as f32,
                        "act-text" => m.act_text = text(v),
                        "move-text" => m.move_text = text(v),
                        "more-text" => m.more_text = text(v),
                        "add-text" => m.add_text = text(v),
                        _ => return false,
                    }
                    m.clone()
                };
                self.submit(Work::ModList(Box::new(s)));
            }
            "Nexus" => {
                let s = {
                    let mut h = self.held.borrow_mut();
                    let m = &mut h.nexus;
                    match p {
                        "state" => m.state = text(v),
                        "state-text" => m.state_text = text(v),
                        "page" => m.page = text(v),
                        "title" => m.title = text(v),
                        "subtitle" => m.subtitle = text(v),
                        "account-line" => m.account_line = text(v),
                        "game-domain" => m.game_domain = text(v),
                        "game-name" => m.game_name = text(v),
                        "query" => m.query = text(v),
                        "sort-text" => m.sort_text = text(v),
                        "position-text" => m.position_text = text(v),
                        "count-text" => m.count_text = text(v),
                        "empty-text" => m.empty_text = text(v),
                        "mod-text" => m.mod_text = text(v),
                        "mod-tags" => m.mod_tags = text(v),
                        "mod-note" => m.mod_note = text(v),
                        "file-position-text" => m.file_position_text = text(v),
                        "files-note" => m.files_note = text(v),
                        "act-text" => m.act_text = text(v),
                        "x-text" => m.x_text = text(v),
                        "y-text" => m.y_text = text(v),
                        "start-text" => m.start_text = text(v),
                        "adult-text" => m.adult_text = text(v),
                        "key-text" => m.key_text = text(v),
                        "endorse-text" => m.endorse_text = text(v),
                        "available" => m.available = flag(v.clone()),
                        "signed-in" => m.signed_in = flag(v.clone()),
                        "premium" => m.premium = flag(v.clone()),
                        "loading-more" => m.loading_more = flag(v.clone()),
                        "mod-has-art" => m.mod_has_art = flag(v.clone()),
                        "tab" => m.tab = num(v) as i32,
                        "cursor" => m.cursor = num(v) as i32,
                        "file-cursor" => m.file_cursor = num(v) as i32,
                        "tabs" => m.tabs = words_of(v),
                        "mods" => m.mods = nexus_mods(v),
                        "mod" => m.mod_item = nexus_mod_of(v),
                        "mod-art" => m.mod_art = img(v.clone()),
                        "mod-facts" => m.mod_facts = nexus_facts(v),
                        "files" => m.files = nexus_files(v),
                        _ => return false,
                    }
                    m.clone()
                };
                self.submit(Work::Nexus(Box::new(s)));
            }
            "Captures" => {
                let s = {
                    let mut h = self.held.borrow_mut();
                    let m = &mut h.captures;
                    match p {
                        "items" => m.items = capture_items(v),
                        "count" => m.count = num(v) as i32,
                        "empty-text" => m.empty_text = text(v),
                        "cursor" => m.cursor = num(v) as i32,
                        "preview-id" => m.preview_id = text(v),
                        "preview-state" => m.preview_state = text(v),
                        "preview-image" => m.preview_image = img(v.clone()),
                        "preview-has-image" => m.preview_has_image = flag(v.clone()),
                        "preview-progress" => m.preview_progress = num(v) as f32,
                        "preview-time-text" => m.preview_time_text = text(v),
                        "preview-note" => m.preview_note = text(v),
                        "preview-at-start" => m.preview_at_start = flag(v.clone()),
                        "preview-at-end" => m.preview_at_end = flag(v.clone()),
                        "preview-hints" => {
                            m.preview_hints = super::forms::items_of(v)
                                .iter()
                                .map(shell::hint_of)
                                .collect()
                        }
                        "menu-open" => m.menu_open = flag(v.clone()),
                        "menu-title" => m.menu_title = text(v),
                        "menu" => m.menu = action_items(v),
                        _ if trim_member(&mut m.trim, p, v) => {}
                        _ => return false,
                    }
                    m.clone()
                };
                self.submit(Work::Captures(Box::new(s)));
            }
            "Gallery" if p == "latest" => self.gallery_latest(capture_items(v)),
            "Gallery" => {
                let s = {
                    let mut h = self.held.borrow_mut();
                    let m = &mut h.gallery;
                    match p {
                        "items" => m.items = capture_items(v),
                        "count" => m.count = num(v) as i32,
                        "count-text" => m.count_text = text(v),
                        "empty-text" => m.empty_text = text(v),
                        "columns" => m.columns = num(v) as i32,
                        "rows" => m.rows = num(v) as i32,
                        "cursor" => m.cursor = num(v) as i32,
                        "page" => m.page = num(v) as i32,
                        "pages" => m.pages = num(v) as i32,
                        "page-text" => m.page_text = text(v),
                        "kinds" => m.kinds = super::forms::items_of(v).iter().map(text).collect(),
                        "kind" => m.kind = num(v) as i32,
                        "game-text" => m.game_text = text(v),
                        "preview-id" => m.preview_id = text(v),
                        "preview-state" => m.preview_state = text(v),
                        "preview-image" => m.preview_image = img(v.clone()),
                        "preview-has-image" => m.preview_has_image = flag(v.clone()),
                        "preview-progress" => m.preview_progress = num(v) as f32,
                        "preview-time-text" => m.preview_time_text = text(v),
                        "preview-note" => m.preview_note = text(v),
                        "preview-at-start" => m.preview_at_start = flag(v.clone()),
                        "preview-at-end" => m.preview_at_end = flag(v.clone()),
                        "preview-hints" => {
                            m.preview_hints = super::forms::items_of(v)
                                .iter()
                                .map(shell::hint_of)
                                .collect()
                        }
                        "menu-open" => m.menu_open = flag(v.clone()),
                        "menu-title" => m.menu_title = text(v),
                        "menu" => m.menu = action_items(v),
                        _ if trim_member(&mut m.trim, p, v) => {}
                        _ => return false,
                    }
                    m.clone()
                };
                self.submit(Work::Gallery(Box::new(s)));
            }
            "Modes" => {
                let s = {
                    let mut h = self.held.borrow_mut();
                    let m = &mut h.modes;
                    match p {
                        "available" => m.available = flag(v.clone()),
                        "game-key" => m.game_key = text(v),
                        "state" => m.state = text(v),
                        "message" => m.message = text(v),
                        "modes" => m.modes = graphics_modes(v),
                        "suggested-name" => m.suggested_name = text(v),
                        "can-put-back" => m.can_put_back = flag(v.clone()),
                        _ => return false,
                    }
                    m.clone()
                };
                self.submit(Work::Modes(Box::new(s)));
            }
            "Intros" => {
                let s = {
                    let mut h = self.held.borrow_mut();
                    let i = &mut h.intros;
                    match p {
                        "available" => i.available = flag(v.clone()),
                        "section" => i.section = num(v) as i32,
                        "items" => i.items = intro_items(v),
                        "note" => i.note = text(v),
                        "loading" => i.loading = flag(v.clone()),
                        "busy" => i.busy = flag(v.clone()),
                        _ => return false,
                    }
                    i.clone()
                };
                self.submit(Work::Intros(Box::new(s)));
            }
            "Intro" => {
                let s = {
                    let mut h = self.held.borrow_mut();
                    let i = &mut h.intro;
                    match p {
                        "active" => i.active = flag(v.clone()),
                        "ready" => i.ready = flag(v.clone()),
                        "frame" => i.frame = img(v.clone()),
                        "aspect" => i.aspect = num(v) as f32,
                        _ => return false,
                    }
                    i.clone()
                };
                self.submit(Work::Intro(Box::new(s)));
            }
            "Frames" => {
                let Some(part) = frames_part(p, v) else {
                    return false;
                };
                // the borrow ends here: the send can call back into Live
                self.held.borrow_mut().frames.apply(&part);
                self.submit(Work::Frames(part));
            }
            "PadTest" => {
                let Some(part) = padtest_part(p, v) else {
                    return false;
                };
                self.held.borrow_mut().padtest.apply(&part);
                // a theme without the global is not written to (it would warn at every frame)
                if self.has_padtest.get() {
                    self.submit(Work::PadTest(part));
                }
            }
            "Calibration" => {
                let st = {
                    let mut h = self.held.borrow_mut();
                    let c = &mut h.calib;
                    match p {
                        "step" => c.step = text(v),
                        "stick" => c.stick = text(v),
                        "heading" => c.heading = text(v),
                        "body" => c.body = text(v),
                        "lines" => c.lines = words_of(v),
                        "buttons" => c.buttons = words_of(v),
                        "current" => c.current = num(v) as i32,
                        "hint" => c.hint = text(v),
                        "legend" => c.legend = words_of(v),
                        "turns" => c.turns = num(v) as i32,
                        "turns-total" => c.turns_total = num(v) as i32,
                        "progress" => c.progress = num(v) as f32,
                        "rim" => c.rim = floats_of(v),
                        "x" => c.x = num(v) as f32,
                        "y" => c.y = num(v) as f32,
                        "centre-verdict" => c.centre_verdict = text(v),
                        "range-verdict" => c.range_verdict = text(v),
                        "rim-reached" => c.rim_reached = flags_of(v),
                        "written" => c.written = text(v),
                        "written-text" => c.written_text = text(v),
                        _ => return false,
                    }
                    c.clone()
                };
                self.submit(Work::Calibration(Box::new(st)));
            }
            "GuidePages" => {
                let s = {
                    let mut h = self.held.borrow_mut();
                    let g = &mut h.guide;
                    match p {
                        "sub" => g.sub = text(v),
                        "items" => g.items = guide_rows(v),
                        "current" => g.current = num(v) as i32,
                        "cell" => g.cell = num(v) as i32,
                        "pressed" => g.pressed = flag(v.clone()),
                        "heading" => g.heading = text(v),
                        "note" => g.note = text(v),
                        "family" => g.family = text(v),
                        _ => return false,
                    }
                    g.clone()
                };
                self.submit(Work::GuidePages(Box::new(s)));
            }
            "Channels" => {
                let s = {
                    let mut h = self.held.borrow_mut();
                    let c = &mut h.channel_group;
                    match p {
                        "group" => c.group = text(v),
                        "group-label" => c.group_label = text(v),
                        "group-detail" => c.group_detail = text(v),
                        "sub" => c.sub = channels(v),
                        "sub-current" => c.sub_current = num(v) as i32,
                        "sub-empty" => c.sub_empty = channel_of(v),
                        _ => return false,
                    }
                    c.clone()
                };
                self.submit(Work::ChannelGroup(Box::new(s), p == "sub"));
            }
            "Forms" => {
                let s = {
                    let mut h = self.held.borrow_mut();
                    let mut cache = None;
                    let f = &mut h.forms;
                    match p {
                        "facts-title" => f.facts_title = text(v),
                        "facts" => f.facts = form_facts(v),
                        "facts-foot" => f.facts_foot = text(v),
                        "cursor-page" => f.cursor_page = text(v),
                        "cursor-row" => f.cursor_row = num(v) as i32,
                        "current" => match form_of(v) {
                            Some(c) => {
                                // built once per put; the readbacks (3-5 per pad press) clone it
                                cache = Some(lco_api::value::ToValue::to_value(&c));
                                f.current = c;
                            }
                            None => {
                                // the put is not taken: the instance has the latest form, not ours
                                h.forms_current = None;
                                return false;
                            }
                        },
                        _ => return false,
                    }
                    let s = f.clone();
                    if cache.is_some() {
                        h.forms_current = cache;
                    }
                    s
                };
                self.submit(Work::FormsFacts(Box::new(s)));
            }
            "Attract" => {
                let Some(part) = attract_part(p, v) else {
                    return false;
                };
                self.held.borrow_mut().attract.apply(&part);
                self.submit(Work::Attract(part));
            }
            "Music" => {
                let Some(part) = music_part(p, v) else {
                    return false;
                };
                self.held.borrow_mut().music.apply(&part);
                self.submit(Work::Music(part));
            }
            "Online" => {
                let s = {
                    let mut h = self.held.borrow_mut();
                    let o = &mut h.online;
                    match p {
                        "available" => o.available = flag(v.clone()),
                        "allowed" => o.allowed = flag(v.clone()),
                        "trailers" => o.trailers = flag(v.clone()),
                        "busy" => o.busy = flag(v.clone()),
                        "game-key" => o.game_key = text(v),
                        "players" => o.players = num(v) as i32,
                        "players-text" => o.players_text = text(v),
                        "news" => o.news = news_items(v),
                        "shot" => o.shot = img(v.clone()),
                        "has-shot" => o.has_shot = flag(v.clone()),
                        "shot-index" => o.shot_index = num(v) as i32,
                        _ => return false,
                    }
                    o.clone()
                };
                self.submit(Work::Online(Box::new(s)));
            }
            "Saves" => {
                let s = {
                    let mut h = self.held.borrow_mut();
                    let o = &mut h.saves;
                    match p {
                        "available" => o.available = flag(v.clone()),
                        "enabled" => o.enabled = flag(v.clone()),
                        "after-play" => o.after_play = flag(v.clone()),
                        "game-key" => o.game_key = text(v),
                        "title" => o.title = text(v),
                        "state" => o.state = text(v),
                        "message" => o.message = text(v),
                        "busy" => o.busy = flag(v.clone()),
                        "backups" => o.backups = save_backups(v),
                        _ => return false,
                    }
                    o.clone()
                };
                self.submit(Work::Saves(Box::new(s)));
            }
            "Profile" => {
                // the three lines are Live's own words (as it puts them): sent as they are, not worked out again
                if let Some(m) = ["games-line", "last-line", "first-fact-line"]
                    .into_iter()
                    .find(|m| *m == p)
                {
                    self.submit(Work::ProfileWord(m, text(v)));
                    return true;
                }
                let s = {
                    let mut h = self.held.borrow_mut();
                    let o = &mut h.profile;
                    match p {
                        "name" => o.name = text(v),
                        "initial" => o.initial = text(v),
                        "picture" => o.picture = img(v.clone()),
                        "has-picture" => o.has_picture = flag(v.clone()),
                        "facts" => o.facts = fields_val(v),
                        "last" => o.last = game_of(v),
                        "has-last" => o.has_last = flag(v.clone()),
                        "fact" => o.fact = field_val(v),
                        "fact-several" => o.fact_several = flag(v.clone()),
                        "fact-line" => o.fact_line = text(v),
                        "card" => o.card = fields_val(v),
                        "says" => o.says = text(v),
                        "bars" => o.bars = fields_val(v),
                        "rows" => o.rows = action_items(v),
                        _ => return false,
                    }
                    o.clone()
                };
                self.submit(Work::Profile(Box::new(s)));
            }
            "Creations" => {
                let s = {
                    let mut h = self.held.borrow_mut();
                    let o = &mut h.creations;
                    match p {
                        "list" => o.list = avatar_presets(v),
                        "in-own" => o.in_own = num(v) as i32,
                        "shelf" => o.shelf = channel_of(v),
                        _ => return false,
                    }
                    o.clone()
                };
                self.submit(Work::Creations(Box::new(s)));
            }
            "Avatar" => match p {
                "cards" => {
                    let c = avatar_cards(v);
                    self.held.borrow_mut().avatar.cards = c.clone();
                    self.submit(Work::AvatarCards(c));
                }
                "edit-cards" => {
                    let (c, start) = {
                        let mut h = self.held.borrow_mut();
                        h.avatar.edit_cards = avatar_edit_cards(v);
                        (h.avatar.edit_cards.clone(), h.avatar.edit_start)
                    };
                    self.submit(Work::AvatarEdit(c, start));
                }
                "edit-start" => {
                    let (c, start) = {
                        let mut h = self.held.borrow_mut();
                        h.avatar.edit_start = num(v) as i32;
                        (h.avatar.edit_cards.clone(), h.avatar.edit_start)
                    };
                    self.submit(Work::AvatarEdit(c, start));
                }
                _ => return false,
            },
            _ => return false,
        }
        true
    }

    /// All of `Captures` as the Share tab has it now.
    pub(super) fn captures_state(&self, s: CapturesState) {
        self.held.borrow_mut().captures = s.clone();
        self.submit(Work::Captures(Box::new(s)));
    }

    /// A new video frame: the preview's picture alone.
    pub(super) fn captures_frame(&self, picture: Image) {
        self.held.borrow_mut().captures.preview_image = picture.clone();
        self.submit(Work::CapturesFrame(picture));
    }

    /// All of `Gallery` (1.42) as the Captures page has it now.
    pub(super) fn gallery_state(&self, s: GalleryState) {
        self.held.borrow_mut().gallery = s.clone();
        self.submit(Work::Gallery(Box::new(s)));
    }

    /// All of `Backups` (1.54) as the page of the save backups has it now.
    pub(super) fn backups_state(&self, s: BackupsState) {
        self.held.borrow_mut().backups = s.clone();
        self.submit(Work::Backups(Box::new(s)));
    }

    /// All of `Friends` (1.60) as `live/friends.rs` has it now.
    pub(super) fn friends_state(&self, s: FriendsState) {
        self.held.borrow_mut().friends = s.clone();
        self.submit(Work::Friends(Box::new(s)));
    }

    /// All of `Updates` (1.64) as `live/update_page.rs` has it now.
    pub(super) fn updates_state(&self, s: UpdatesState) {
        self.held.borrow_mut().updates = s.clone();
        self.submit(Work::Updates(Box::new(s)));
    }

    /// 1.49: `Gallery.latest`, the newest captures of all.
    pub(super) fn gallery_latest(&self, l: Vec<CaptureItem>) {
        self.held.borrow_mut().gallery_latest = l.clone();
        self.submit(Work::GalleryLatest(l));
    }

    /// A new video frame of the page's preview.
    pub(super) fn gallery_frame(&self, picture: Image) {
        self.held.borrow_mut().gallery.preview_image = picture.clone();
        self.submit(Work::GalleryFrame(picture));
    }

    /// Queue `w` and, unless a call further up the stack holds the host, do all that is queued. A nested call (from a
    /// `changed` handler) only queues: the outer call drains it when its own set has returned, so the newer work lands last.
    fn submit(&self, w: Work) {
        self.pending.borrow_mut().push_back(w);
        let Ok(mut h) = self.host.try_borrow_mut() else {
            return;
        };
        loop {
            // the queue is not borrowed while the work runs: a nested call can push
            let next = self.pending.borrow_mut().pop_front();
            let Some(w) = next else { break };
            match w {
                Work::Selected(d) => {
                    // every writer of `Library.selected` is typed now (`choose`, `page_selected`): what the host last sent is
                    // what stands there, the host skips an equal one as Live's `d != was` did
                    h.set_selected(&d, true);
                }
                Work::Page(key, v) => Spike::send_page(&mut h, &key, &v),
                Work::Pads(s) => lco_api::services::push_pads(&mut h, &s),
                Work::Modes(s) => lco_api::services::push_modes(&mut h, &s),
                Work::Shaders(s) => lco_api::services::push_shaders(&mut h, &s),
                Work::Downloads(s) => lco_api::services::push_downloads(&mut h, &s),
                Work::ModList(s) => lco_api::services::push_mod_list(&mut h, &s),
                Work::ModsMenu(s) => lco_api::services::push_mods_menu(&mut h, &s),
                Work::Nexus(s) => lco_api::services::push_nexus(&mut h, &s),
                Work::Captures(s) => lco_api::services::push_captures(&mut h, &s),
                Work::CapturesFrame(i) => h.set("Captures", "preview-image", &i),
                Work::Gallery(s) => lco_api::services::push_gallery(&mut h, &s),
                Work::Backups(s) => lco_api::services::push_backups(&mut h, &s),
                Work::Friends(s) => lco_api::services::push_friends(&mut h, &s),
                Work::Updates(s) => lco_api::services::push_updates(&mut h, &s),
                Work::GalleryFrame(i) => h.set("Gallery", "preview-image", &i),
                Work::GalleryLatest(l) => lco_api::services::push_gallery_latest(&mut h, &l),
                Work::PanelsPage(p) => {
                    // the same panel fetched again may differ in rows only: a fresh set every time
                    h.forget("Panels", "page");
                    h.set_list("Panels", "page", &p)
                }
                Work::Intros(s) => lco_api::services::push_intros(&mut h, &s),
                Work::Intro(s) => lco_api::services::push_intro(&mut h, &s),
                Work::Frames(p) => lco_api::services::push_frames_part(&mut h, &p),
                Work::PadTest(p) => lco_api::services::push_pad_test_part(&mut h, &p),
                Work::Calibration(s) => lco_api::services::push_calibration(&mut h, &s),
                Work::GuidePages(s) => lco_api::services::push_guide_pages(&mut h, &s),
                Work::ChannelGroup(s, sub) => {
                    if sub {
                        // Live's `at` moves a channel's front item in the rows of `sub` in place: a fresh put of the
                        // same rows must still reach the model (reopening a group starts each channel at its first item)
                        h.forget("Channels", "sub");
                    }
                    lco_api::services::push_channel_group(&mut h, &s)
                }
                Work::FormsFacts(s) => lco_api::services::push_forms_facts(&mut h, &s),
                Work::Attract(p) => lco_api::services::push_attract_part(&mut h, &p),
                Work::Music(p) => lco_api::services::push_music_part(&mut h, &p),
                Work::Online(s) => lco_api::services::push_online(&mut h, &s),
                Work::Saves(s) => lco_api::services::push_saves(&mut h, &s),
                Work::Profile(s) => lco_api::services::push_profile(&mut h, &s),
                Work::ProfileWord(m, t) => lco_api::services::push_profile_word(&mut h, m, &t),
                Work::Creations(s) => lco_api::services::push_creations(&mut h, &s),
                Work::Family(p) => page::send(&mut h, &p),
                Work::Shell(p) => shell::send(&mut h, &p),
                Work::Menu(p) => menu::send(&mut h, &p),
                Work::Forget(g, p) => h.forget(g, p),
                Work::AvatarCards(c) => lco_api::services::push_avatar_cards(&mut h, &c),
                Work::AvatarEdit(c, start) => {
                    lco_api::services::push_avatar_edit(&mut h, &c, start)
                }
            }
        }
        // a write the instance refused is told as Live's own `put` tells it (the list would grow without end otherwise)
        for e in h.take_errors() {
            tracing::warn!("{e}");
        }
    }

    /// Live edited a row of `Channels.list` on screen in place (a channel's `at`, the Spotify tile): the host's copy of the
    /// rows no longer equals the screen, so the next put of the list must go out even if it equals the last one sent. Does
    /// nothing with the `channels` word off. Queued like any work when the host is busy, so it lands in order.
    pub(super) fn channels_edited(&self) {
        self.submit(Work::Forget("Channels", "list"));
    }

    /// The artist and the album of the song as Live last put them (for the byline: the typed write may still be queued).
    pub(super) fn music_pair(&self) -> (String, String) {
        let h = self.held.borrow();
        (h.music.artist.clone(), h.music.album.clone())
    }

    /// Put `Music.items` again after Live edited a row of its own kept model in place (a cover that arrived): the host
    /// holds a copy of the rows, so the edit reaches it only as a put. `true`: the list went to the host.
    pub(super) fn music_items_again(&self, rows: &Value) -> bool {
        self.take("Music", "items", rows)
    }

    /// E3-5c/5d.2: every callback Live answers that returns nothing (`events::ANSWERED`), decoded with `ApiEvent::parse`
    /// and answered by `events::answer`, inside the Slint callback (no queue, no timer). A call the signature does not
    /// decode is warned about once per callback and answers nothing. The pure ones stay Live's closures (`answers.rs`).
    pub(super) fn install(h: &Rc<Live>, c: &ComponentInstance) {
        for &(g, n) in events::ANSWERED {
            let h = Rc::downgrade(h);
            let warned = std::cell::Cell::new(false);
            let set = c.set_global_callback(g, n, move |a| {
                let Some(h) = h.upgrade() else {
                    return Value::Void;
                };
                match ApiEvent::parse(g, n, a) {
                    Some(ev) => events::answer(&h, ev),
                    None => {
                        if !warned.replace(true) {
                            tracing::warn!("{g}.{n}: the arguments do not decode ({a:?})");
                        }
                        events::undecoded(g, n)
                    }
                }
            });
            if let Err(e) = set {
                tracing::warn!("{g}.{n}: the typed answer was not set ({e})");
            }
        }
    }

    /// `Library.selected` and `has-selected` of the game in front: the facts of the library, typed.
    /// Worked out here, sent by `selected` once the caller holds no borrow. `extra`: the page's facts after the library's
    /// (`Live::page_field_data`, none where the page is of another game), as `choose` lists them; the size and the
    /// description lines are read out of all of them.
    pub(super) fn detail_of(
        r: &Row,
        g: &Value,
        extra: &[lco_media::page::FieldData],
    ) -> GameDetail {
        let game = game_of(g);
        let mut fields = vec![
            typed(
                fact("playtime", "Playtime", data::hours_text(r.seconds)),
                "duration",
                (r.seconds as f64 / 3600.0) as f32,
                2,
            ),
            typed(
                fact("last_played", "Last played", data::played_text(r.last)),
                "date",
                r.last.map_or(-1.0, |t| t as f32),
                0,
            ),
            fact("runner", "Runner", r.runner_label.clone()),
            fact("platform", "Platform", r.platform.clone()),
        ];
        if r.source != r.runner {
            fields.push(fact("store", "Source", r.source_label.clone()));
        }
        if !r.categories.is_empty() {
            fields.push(fact("categories", "Collections", r.categories.join(", ")));
        }
        if !r.dir.is_empty() {
            fields.push(fact("folder", "Folder", r.dir.clone()));
        }
        fields.extend(extra.iter().map(field_of));
        let view: Vec<lco_core::ui_words::DetailField> = fields
            .iter()
            .map(|f| (&*f.key, &*f.label, &*f.state, &*f.text))
            .collect();
        let (about, about_label, size) = lco_core::ui_words::detail_words(&view);
        let source_text = lco_core::ui_words::source_line(&game.runner_label, &size);
        let side_lines =
            lco_core::ui_words::game_side_lines(&source_text, &game.playtime_text, &game.last_text);
        GameDetail {
            media: MediaSet {
                tile: game.tile.clone(),
                cover: game.cover.clone(),
                has_cover: game.has_cover,
                cover_aspect: 0.667,
                ..MediaSet::default()
            },
            game,
            fields,
            about,
            about_label,
            size_text: size,
            source_text,
            side_lines,
            ..GameDetail::default()
        }
    }

    /// `Library.selected` and `has-selected`: the caller holds no borrow of Live's state.
    /// (Its pictures are put on by `dress` first.)
    pub(super) fn selected(&self, d: GameDetail) {
        self.held.borrow_mut().selected = Some(d.clone());
        self.submit(Work::Selected(Box::new(d)));
    }

    /// The game in front as last put (E3-5b.2c.2b: what `page_selected` dresses again when a picture arrives, and what
    /// Live reads back of `Library.selected`, also while the put waits in `pending`).
    pub(super) fn selected_held(&self) -> Option<GameDetail> {
        self.held.borrow().selected.clone()
    }

    /// The words and lists of the game page, typed (what `page_fill` writes); the caller holds no borrow of Live's state.
    pub(super) fn page(&self, key: &str, v: PageView) {
        self.submit(Work::Page(key.to_string(), Box::new(v)));
    }

    /// 1.33: the page of a mod manager as `Panels.page`.
    pub(super) fn panels_page(&self, p: Vec<lco_api::mirror::Panel>) {
        self.submit(Work::PanelsPage(p));
    }

    fn send_page(h: &mut ApiHost, key: &str, v: &PageView) {
        let fl = |l: &[lco_media::page::FieldData]| l.iter().map(field_of).collect::<Vec<_>>();
        h.set("GamePage", "game-key", &key.to_string());
        h.set("GamePage", "tier", &v.tier);
        h.set("GamePage", "line", &v.line);
        h.set("GamePage", "about", &v.about);
        h.set("GamePage", "played-hours", &(v.played_hours as f32));
        h.set("GamePage", "beat-main", &(v.beat_main as f32));
        h.set("GamePage", "beat-extras", &(v.beat_extras as f32));
        h.set("GamePage", "beat-all", &(v.beat_all as f32));
        h.set("GamePage", "beat-words", &v.beat_words);
        h.set("GamePage", "played-text", &v.played_text);
        h.set("GamePage", "beat-main-text", &v.beat_main_text);
        h.set("GamePage", "beat-extras-text", &v.beat_extras_text);
        h.set("GamePage", "beat-all-text", &v.beat_all_text);
        h.set_list("GamePage", "tiles", &fl(&v.tiles));
        h.set_list("GamePage", "more", &fl(&v.more));
        h.set_list("GamePage", "glance", &fl(&v.glance));
        h.set_list("GamePage", "strip", &fl(&v.strip));
        let subs: Vec<Field> = v
            .sub_lines
            .iter()
            .map(|d| d.as_ref().map(field_of).unwrap_or_default())
            .collect();
        h.set_list("GamePage", "sub-lines", &subs);
        h.set_list("GamePage", "details", &fl(&v.details));
    }
}

/// What `dress` puts on `Library.selected`: the page's wide picture, logo and small screenshots (`Live::page_media`,
/// none where the page is of another game). Without them a game whose pictures are already here (a page opened again)
/// would show none: only a picture that arrives (`page_art`) puts them back.
pub(super) fn dress(
    d: &mut GameDetail,
    hero: Option<Image>,
    logo: Option<Image>,
    shots: Vec<Option<Image>>,
) {
    d.media.has_hero = hero.is_some();
    d.media.hero = hero.unwrap_or_default();
    d.media.has_logo = logo.is_some();
    d.media.logo = logo.unwrap_or_default();
    d.shots = shots
        .iter()
        .map(|img| MediaItem {
            role: "screenshot".into(),
            has: img.is_some(),
            image: img.clone().unwrap_or_default(),
            ..MediaItem::default()
        })
        .collect();
    d.screenshots = shots.into_iter().map(Option::unwrap_or_default).collect();
}

/// The page of a game in the library, from what the library knows only (the Hub's first page before facts arrive).
pub(super) fn library_page(rows: &[Row], r: &Row) -> PageView {
    let none = (lco_ext::metadata::GameMeta::default(), Default::default());
    let known = lco_media::page::Known {
        meta: &none.0,
        players: None,
        size: None,
        failed: &none.1,
    };
    lco_media::page::view(
        &known,
        &lco_media::page::Mine::of_row(r),
        &r.key,
        rows.iter().map(|o| (o.key.as_str(), o.name.as_str())),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_write_to_a_member_the_theme_lacks_is_skipped_once_and_is_not_an_error() {
        let (_def, c) = crate::apitheme::golden("_golden-api1");
        let sink = LiveSink::new(c.as_weak());
        // `Behind` and `Test` are NXE's own globals: a theme of the API has none
        assert!(sink.set_property("Behind", "x", Value::Bool(true)).is_ok());
        assert!(sink.set_property("Behind", "x", Value::Bool(false)).is_ok());
        assert!(sink.set_property("Test", "y", Value::Number(1.0)).is_ok());
        assert_eq!(sink.missing.borrow().len(), 2);
        // a member it has still takes a write, and a wrong type is still an error
        assert!(
            sink.set_property("Nav", "route", Value::String("home".into()))
                .is_ok()
        );
        assert!(
            sink.set_property("Nav", "route", Value::Bool(true))
                .is_err()
        );
    }

    /// Records every set; the first `GamePage.tier` set calls back into the spike, as a `changed` handler could.
    struct Echo {
        sets: RefCell<Vec<(String, String)>>,
        spike: RefCell<Option<Rc<Spike>>>,
        fired: Cell<bool>,
    }
    struct Tap(Rc<Echo>);
    impl Sink for Tap {
        fn set_property(&self, g: &str, p: &str, v: Value) -> Result<(), String> {
            let t = match v {
                Value::String(s) => s.to_string(),
                _ => String::new(),
            };
            self.0.sets.borrow_mut().push((format!("{g}.{p}"), t));
            if g == "GamePage" && p == "tier" && !self.0.fired.replace(true) {
                let sp = self.0.spike.borrow().clone().unwrap();
                sp.page(
                    "k2",
                    PageView {
                        tier: "newer".into(),
                        ..PageView::default()
                    },
                );
            }
            Ok(())
        }
        fn get_property(&self, _: &str, _: &str) -> Option<Value> {
            None
        }
        fn set_callback(&self, _: &str, _: &str, _: Callback) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn a_nested_set_lands_last() {
        let echo = Rc::new(Echo {
            sets: Default::default(),
            spike: Default::default(),
            fired: Cell::new(false),
        });
        let mut host = ApiHost::new();
        host.attach(Rc::new(Tap(echo.clone())));
        let sp = Rc::new(Spike::with_host(host));
        *echo.spike.borrow_mut() = Some(sp.clone());
        sp.page(
            "k1",
            PageView {
                tier: "older".into(),
                ..PageView::default()
            },
        );
        let tiers: Vec<String> = echo
            .sets
            .borrow()
            .iter()
            .filter(|(k, _)| k == "GamePage.tier")
            .map(|(_, t)| t.clone())
            .collect();
        assert_eq!(
            tiers,
            ["older", "newer"],
            "the nested call is done after, in order"
        );
        let keys: Vec<String> = echo
            .sets
            .borrow()
            .iter()
            .filter(|(k, _)| k == "GamePage.game-key")
            .map(|(_, t)| t.clone())
            .collect();
        assert_eq!(keys.last().map(String::as_str), Some("k2"));
        assert!(sp.pending.borrow().is_empty());
        *echo.spike.borrow_mut() = None; // the cycle
    }

    /// Keeps the last value set per `Global.member` and hands it back (the host may read a list back).
    #[derive(Default)]
    struct Rec(RefCell<std::collections::HashMap<String, Value>>);
    impl Sink for Rec {
        fn set_property(&self, g: &str, p: &str, v: Value) -> Result<(), String> {
            self.0.borrow_mut().insert(format!("{g}.{p}"), v);
            Ok(())
        }
        fn get_property(&self, g: &str, p: &str) -> Option<Value> {
            self.0.borrow().get(&format!("{g}.{p}")).cloned()
        }
        fn set_callback(&self, _: &str, _: &str, _: Callback) -> Result<(), String> {
            Ok(())
        }
    }

    fn spike_on() -> (Rc<Rec>, Spike) {
        let rec = Rc::new(Rec::default());
        let mut host = ApiHost::new();
        host.attach(rec.clone());
        (rec, Spike::with_host(host))
    }

    /// A struct as Live builds one (`made` fills these fields into the type's blank).
    fn st(f: &[(&str, Value)]) -> Value {
        Value::Struct(
            f.iter()
                .map(|(k, v)| ((*k).to_string(), v.clone()))
                .collect(),
        )
    }

    /// `b` carries every field `a` has with the same value; lists row by row; numbers to f32 precision.
    fn same(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Struct(x), Value::Struct(_)) => x.iter().all(|(k, v)| same(v, &field(b, k))),
            (Value::Model(x), Value::Model(y)) => {
                x.row_count() == y.row_count()
                    && (0..x.row_count())
                        .all(|i| same(&x.row_data(i).unwrap(), &y.row_data(i).unwrap()))
            }
            (Value::Number(x), Value::Number(y)) => (x - y).abs() < 1e-6,
            _ => a == b,
        }
    }

    /// All 52 `Frames` members with Live-shaped values: words, flags, numbers, pictures and the rows `made` builds.
    fn frames_puts() -> Vec<(&'static str, &'static str, Value)> {
        let pic = Image::from_rgb8(slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(4, 3));
        let tick = |at: f64, t: &str| st(&[("at", n(at)), ("text", s(t))]);
        let ticks = || rows(vec![tick(0.0, "0"), tick(0.5, "8")]);
        let words = |a: &[&str]| rows(a.iter().map(|t| s(t)).collect());
        let mut v: Vec<(&'static str, &'static str, Value)> = Vec::new();
        for m in [
            "available",
            "loading",
            "vrr-shown",
            "vrr-scale-shown",
            "comparing",
            "has-hero",
        ] {
            v.push(("Frames", m, b(true)));
        }
        for m in [
            "title",
            "subtitle",
            "note",
            "heading",
            "detail",
            "vrr-label",
            "vrr-rate",
            "vrr-unit",
            "vrr-swing",
            "vrr-verdict",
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
            "histogram-title",
            "compare-title",
            "verdict",
            "empty-text",
        ] {
            v.push(("Frames", m, s(&format!("text of {m}"))));
        }
        for (m, x) in [
            ("selected", 1.0),
            ("vrr-level", 2.0),
            ("verdict-level", 1.0),
            ("open-game", 0.0),
            ("cursor-row", 3.0),
            ("vrr-low", 0.25),
            ("vrr-high", 0.75),
            ("vrr-at", 0.5),
        ] {
            v.push(("Frames", m, n(x)));
        }
        v.push(("Frames", "hero", Value::Image(pic.clone())));
        v.push((
            "Frames",
            "sessions",
            rows(vec![st(&[
                ("title", s("Game")),
                ("when", s("Today")),
                ("length", s("4:51")),
                ("fps", s("141")),
                ("limit", s("144")),
                ("size", s("1 MB")),
                ("picked", b(true)),
                ("live", b(false)),
                ("art", Value::Image(pic.clone())),
                ("has-art", b(true)),
                ("initial", s("G")),
                ("level", n(2.0)),
                ("key", s("g1")),
                ("game", n(0.0)),
                ("second", s("Today, 4:51")),
                ("fps-text", s("141 fps")),
                ("tile", Value::Image(pic.clone())),
            ])]),
        ));
        v.push((
            "Frames",
            "games",
            rows(vec![st(&[
                ("title", s("Game")),
                ("key", s("g1")),
                ("tile", Value::Image(pic.clone())),
                ("art", Value::Image(pic)),
                ("has-art", b(true)),
                ("initial", s("G")),
                ("count", n(2.0)),
                ("first", n(0.0)),
                ("front", n(-1.0)),
                ("when", s("Today")),
                ("fps", s("141")),
                ("level", n(1.0)),
                ("live", b(true)),
                ("picked", n(1.0)),
                ("second", s("2 sessions")),
                ("fps-text", s("141 fps")),
                ("header", s("Game · 2")),
            ])]),
        ));
        v.push((
            "Frames",
            "tiles",
            rows(vec![st(&[
                ("id", s("avg")),
                ("label", s("Average")),
                ("value", s("141")),
                ("unit", s("fps")),
                ("sub", s("7 ms")),
                ("level", n(1.0)),
                ("meter", n(0.5)),
            ])]),
        ));
        for m in ["chart-y", "chart-x", "histogram-x"] {
            v.push(("Frames", m, ticks()));
        }
        for m in [
            "chart-legend",
            "warnings",
            "compare-heads",
            "compare-paths",
            "meta",
        ] {
            v.push(("Frames", m, words(&["one", "two"])));
        }
        v.push(("Frames", "histogram", rows(vec![n(0.25), n(1.0)])));
        v.push((
            "Frames",
            "compare",
            rows(vec![st(&[
                ("id", s("avg")),
                ("label", s("Average")),
                ("values", words(&["141", "88"])),
                ("deltas", words(&["", "-38%"])),
                ("better", rows(vec![n(1.0), n(-1.0)])),
                ("bars", rows(vec![n(1.0), n(0.5)])),
            ])]),
        ));
        v
    }

    /// E3-5b.2b: the 13 members of `Nav` and the 10 of `Lco` with the shapes of Live's put sites (`push_place`, `change`,
    /// `size`): words, a number for counts, a bool, `scale` as a float and `features` as a list of words.
    fn shell_puts() -> Vec<(&'static str, &'static str, Value)> {
        vec![
            ("Nav", "action", s("push")),
            ("Nav", "stack-depth", n(3.0)),
            ("Nav", "can-back", b(true)),
            ("Nav", "params", s("g1")),
            ("Nav", "page", s("details")),
            ("Nav", "route", s("game")),
            ("Nav", "leaving", s("library")),
            ("Nav", "leaving-params", s("all")),
            ("Nav", "leaving-page", s("grid")),
            ("Nav", "previous-route", s("library")),
            ("Nav", "focus-gen", n(41.0)),
            ("Nav", "layer-params", s("lp")),
            ("Nav", "layer", s("main-menu")),
            ("Lco", "screen-w", n(2560.0)),
            ("Lco", "screen-h", n(1440.0)),
            ("Lco", "scale", n(1440.0 / 1080.0)),
            ("Lco", "design-height", n(1080.0)),
            ("Lco", "design-width", n(1920.0)),
            ("Lco", "api-minor", n(23.0)),
            ("Lco", "app-version", s("0.9.1")),
            ("Lco", "features", rows(vec![s("saves"), s("modes")])),
            ("Lco", "returning", b(true)),
            ("Lco", "starting", b(true)),
            ("Lco", "arriving", s("in")),
            ("Lco", "entering", b(true)),
        ]
    }

    /// A dialog spec as `Live::made` gives one: every field set, the buttons a list of words.
    fn full_dialog_spec() -> Value {
        use lco_api::value::ToValue;
        let mut d = made_full(lco_api::mirror::DialogSpec::default().to_value());
        if let Value::Struct(f) = &mut d {
            f.set_field("buttons".into(), rows(vec![s("Stop"), s("Keep playing")]));
            f.set_field("progress".into(), n(0.5));
            let choice = made_full(lco_api::mirror::Choice::default().to_value());
            f.set_field("choices".into(), rows(vec![choice]));
        }
        d
    }

    /// E3-5b.2b part 2: the 25 members of `Motion` (13), `System` (5), `Session` (4), `Dialog` (2) and `Toasts` (1) with the
    /// shapes of Live's put sites (`tokens()`, `clock()`, `splash`, `running`, `ask_stop`, `toast`): numbers for the times (the
    /// members are ints), words for the curves, whole structs for the splash, the dialog and the rows.
    fn shell_puts2() -> Vec<(&'static str, &'static str, Value)> {
        use lco_api::value::ToValue;
        let running = || made_full(lco_api::mirror::RunningInfo::default().to_value());
        vec![
            ("Motion", "focus-ms", n(120.0)),
            ("Motion", "move-ms", n(180.0)),
            ("Motion", "panel-ms", n(220.0)),
            ("Motion", "page-ms", n(320.0)),
            ("Motion", "leave-ms", n(60.0)),
            ("Motion", "stagger-ms", n(90.0)),
            ("Motion", "hero-ms", n(480.0)),
            ("Motion", "focus-curve", s("linear")),
            ("Motion", "panel-curve", s("swift")),
            ("Motion", "page-curve", s("out-quad")),
            ("Motion", "scale", n(0.5)),
            ("Motion", "reduced", b(false)),
            ("Motion", "idle", b(true)),
            ("System", "user-name", s("Ada")),
            ("System", "user-initial", s("A")),
            ("System", "time-text", s("9:41 PM")),
            ("System", "date-text", s("Monday, December 8")),
            ("System", "clock-24h", b(false)),
            ("System", "battery-pct", n(62.0)),
            ("System", "charging", b(true)),
            ("System", "net-ok", b(false)),
            ("System", "net-kind", s("wifi")),
            ("System", "net-level", n(2.0)),
            (
                "Session",
                "splash",
                made_full(lco_api::mirror::SplashInfo::default().to_value()),
            ),
            ("Session", "primary", running()),
            ("Session", "running", rows(vec![running(), running()])),
            ("Session", "has-running", b(true)),
            ("Dialog", "open", b(true)),
            ("Dialog", "spec", full_dialog_spec()),
            (
                "Toasts",
                "items",
                rows(vec![made_full(
                    lco_api::mirror::ToastItem::default().to_value(),
                )]),
            ),
            // 1.49
            (
                "Toasts",
                "history",
                rows(vec![made_full(
                    lco_api::mirror::ToastItem::default().to_value(),
                )]),
            ),
            ("Toasts", "unseen", n(2.0)),
            ("Toasts", "quiet", b(true)),
            (
                "GuideMenu",
                "cards",
                rows(vec![made_full(
                    lco_api::mirror::GuideCard::default().to_value(),
                )]),
            ),
            // 1.53
            (
                "GuideMenu",
                "foot",
                made_full(lco_api::mirror::GuideCard::default().to_value()),
            ),
            (
                "Library",
                "side",
                made_full(lco_api::mirror::SideGame::default().to_value()),
            ),
            ("Themes", "font-scale", n(1.1)),
            ("Params", "font-scale", n(1.25)),
            ("GamePage", "play-label", s("Continue")),
            // part 3: Input (9), Themes (8) and five tokens, in the shapes Live puts them
            ("Input", "last-device", s("pad")),
            (
                "Input",
                "hints",
                rows(vec![made_full(lco_api::mirror::Hint::default().to_value())]),
            ),
            ("Input", "pad-family", s("playstation")),
            ("Input", "glyph-set", s("ps")),
            ("Input", "pad-connected", b(true)),
            ("Input", "right-stick-x", n(0.25)),
            ("Input", "right-stick-y", n(-0.5)),
            ("Input", "down", s("a")),
            ("Input", "pad-battery", n(60.0)),
            ("Input", "pad-battery-bars", n(2.0)),
            ("Input", "pad-battery-text", s("60 %")),
            ("Input", "pad-charging", b(true)),
            ("Input", "pad-model", s("ds4")),
            ("Themes", "active-id", s("nxe")),
            ("Themes", "active-index", n(2.0)),
            (
                "Themes",
                "active-messages",
                rows(vec![made_full(
                    lco_api::mirror::Diagnostic::default().to_value(),
                )]),
            ),
            (
                "Themes",
                "installed",
                rows(vec![made_full(
                    lco_api::mirror::ThemeInfo::default().to_value(),
                )]),
            ),
            ("Themes", "motion-scale", n(0.7)),
            ("Themes", "motion-scale-text", s("70 %")),
            ("Themes", "font-scale-text", s("110 %")),
            (
                "Themes",
                "slots",
                rows(vec![made_full(
                    lco_api::mirror::DropSlot::default().to_value(),
                )]),
            ),
            (
                "Tokens",
                "background",
                Value::Brush(Brush::SolidColor(slint::Color::from_rgb_u8(1, 2, 3))),
            ),
            ("Tokens", "font", s("Sans")),
            ("Tokens", "weight", n(400.0)),
            ("Tokens", "radius", n(12.5)),
            ("Tokens", "lift", n(1.25)),
        ]
    }

    /// The 77 members of the page family (E3-5b.1) with Live-shaped values.
    fn family_puts() -> Vec<(&'static str, &'static str, Value)> {
        let pic = Image::from_rgb8(slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(3, 2));
        let im = || Value::Image(pic.clone());
        let place = || {
            st(&[
                ("x", n(0.25)),
                ("y", n(0.5)),
                ("size", n(0.75)),
                ("set", b(true)),
                ("own", b(true)),
                ("pin", n(2.0)),
                ("ax", n(0.125)),
                ("ay", n(0.375)),
            ])
        };
        let coll = || {
            st(&[
                ("id", s("c1")),
                ("name", s("Favourites")),
                ("kind", s("user")),
                ("count", n(3.0)),
                ("covers", rows(vec![im(), im()])),
                ("icon", s("star")),
                ("can-rename", b(true)),
                ("active", b(true)),
                ("enabled", b(true)),
                ("count-text", s("3 games")),
            ])
        };
        let choice = |id: &str| {
            st(&[
                ("id", s(id)),
                ("label", s("Label")),
                ("detail", s("detail")),
                ("checked", b(true)),
                ("enabled", b(true)),
                ("count", n(2.0)),
                ("slot", n(1.0)),
            ])
        };
        let game = || {
            st(&[
                ("key", s("g1")),
                ("name", s("Game One")),
                ("installed", b(true)),
                ("playtime-s", n(90.0)),
                ("tile", im()),
            ])
        };
        let card = || {
            st(&[
                ("image", im()),
                ("x", n(1.5)),
                ("y", n(2.5)),
                ("w", n(3.0)),
                ("h", n(4.0)),
                ("turn", n(0.5)),
                ("dturn", n(0.25)),
            ])
        };
        let mut v: Vec<(&'static str, &'static str, Value)> = vec![
            ("Library", "games", rows(vec![game(), game()])),
            (
                "Library",
                "groups",
                rows(vec![st(&[
                    ("id", s("steam")),
                    ("title", s("Steam")),
                    ("count", n(2.0)),
                    ("count-text", s("2")),
                    ("games", rows(vec![game(), game()])),
                ])]),
            ),
            ("Library", "recent", rows(vec![game()])),
            ("Library", "favourites", rows(vec![game()])),
            ("Library", "group-modes", rows(vec![choice("runner")])),
            ("Library", "sorts", rows(vec![choice("name")])),
            ("Library", "sort-dir-text", s("A to Z")),
            ("Library", "view-count-text", s("120 games")),
            ("Library", "empty-reason", s("filters")),
            ("Library", "empty-note", s("a note")),
            ("Library", "empty-action", s("clear")),
            ("Library", "empty-text", s("Nothing")),
            ("Library", "empty-action-label", s("Clear")),
            ("Library", "hidden-count", n(4.0)),
            ("Library", "sort-index", n(2.0)),
            ("Library", "group-index", n(1.0)),
            ("Library", "collection-list", rows(vec![coll()])),
            ("Library", "collections", rows(vec![coll(), coll()])),
            ("Library", "tabs", rows(vec![coll(), coll()])),
            ("Library", "active-tab", n(1.0)),
            ("Library", "filter-summary", s("2 filters")),
            ("Library", "group-by", s("runner")),
            (
                "Library",
                "rows",
                rows(vec![
                    st(&[("heading", b(true)), ("group", n(0.0)), ("at", n(-1.0))]),
                    st(&[("heading", b(false)), ("group", n(0.0)), ("at", n(4.0))]),
                ]),
            ),
            ("Library", "selected-index", n(5.0)),
            ("Library", "selected-in-section", n(2.0)),
            ("Library", "selected-row", n(3.0)),
            ("Library", "selected-section", s("steam")),
            ("Library", "selected-section-index", n(1.0)),
            ("Library", "sort", s("name")),
            ("Library", "sort-desc", b(true)),
            ("Library", "total", n(120.0)),
            ("Library", "view-id", s("all")),
            ("Library", "view-kind", s("all")),
            ("Library", "view-subtitle", s("120 games")),
            ("Library", "view-title", s("All games")),
            ("Scenery", "key", s("g1")),
            ("Scenery", "art", im()),
            ("Scenery", "art-revision", n(4.0)),
            ("Scenery", "has-art", b(true)),
            ("Scenery", "logo", im()),
            ("Scenery", "logo-revision", n(6.0)),
            ("Scenery", "has-logo", b(true)),
            ("Scenery", "logo-place", place()),
            ("Scenery", "cover", im()),
            ("Scenery", "has-cover", b(true)),
            ("Scenery", "cover-key", s("game:g1")),
            (
                "WideCovers",
                "items",
                rows(vec![
                    st(&[
                        ("key", s("g1")),
                        ("at", n(0.0)),
                        ("image", im()),
                        ("has-image", b(true)),
                    ]),
                    st(&[("key", s("")), ("at", n(-1.0))]),
                ]),
            ),
            ("LogoEditor", "open", b(true)),
            ("LogoEditor", "key", s("g1")),
            ("LogoEditor", "name", s("Game One")),
            ("LogoEditor", "alone", b(true)),
            ("LogoEditor", "draft", place()),
            ("LogoEditor", "own", b(true)),
            ("LogoEditor", "all", b(true)),
            ("LogoEditor", "gliding", b(true)),
            ("LogoEditor", "line-x", n(0.5)),
            ("LogoEditor", "line-y", n(0.25)),
            ("LogoEditor", "heading", s("Logo")),
            ("LogoEditor", "note", s("a note")),
            ("LogoEditor", "size-text", s("75%")),
            ("Artwork", "available", b(true)),
            ("Artwork", "game-key", s("g1")),
            ("Artwork", "title", s("Game One")),
            ("Artwork", "kind", s("cover")),
            (
                "Artwork",
                "kinds",
                rows(vec![choice("cover"), choice("hero")]),
            ),
            ("Artwork", "state", s("ready")),
            ("Artwork", "message", s("a message")),
            (
                "Artwork",
                "items",
                rows(vec![st(&[
                    ("id", s("a1")),
                    ("image", im()),
                    ("has-image", b(true)),
                    ("by", s("someone")),
                    ("width", n(600.0)),
                    ("height", n(900.0)),
                    ("style", s("alternate")),
                    ("current", b(true)),
                    ("byline", s("by someone")),
                ])]),
            ),
            ("Artwork", "more", b(true)),
            ("Artwork", "chosen", b(true)),
            ("Video", "active", b(true)),
            ("Video", "frame", im()),
            ("Video", "aspect", n(1.75)),
            ("Video", "fade", n(0.5)),
            ("Video", "slot", s("hero")),
            ("Video", "game-key", s("g1")),
            ("Video", "kind", s("trailer")),
            ("Video", "ready", b(true)),
            ("Picker", "items", rows(vec![choice("p1"), choice("p2")])),
            ("Picker", "multi", b(true)),
            ("Picker", "open", b(true)),
            ("Picker", "owner", s("collections")),
            ("Picker", "selected", n(1.0)),
            ("Picker", "title", s("Pick")),
            ("Search", "query", s("zel")),
            ("Search", "count-text", s("1 game")),
            ("Search", "empty-text", s("nothing")),
            ("Search", "result-count", n(1.0)),
            ("Search", "results", rows(vec![game()])),
            ("GamePage", "empty-note", s("none")),
            ("GamePage", "fresh", n(3.0)),
            ("GamePage", "mods-state", s("count")),
            ("GamePage", "mods-text", s("3 mods")),
            ("GamePage", "mods-detail", s("2 updates")),
            ("GamePage", "mods-id", s("dev.example.mods")),
            ("GamePage", "mods-button", b(true)),
            (
                "Decks",
                "items",
                rows(vec![st(&[
                    ("id", s("c1")),
                    ("cards", rows(vec![card(), card()])),
                    ("lip", im()),
                    ("has-lip", b(true)),
                    ("over", b(true)),
                ])]),
            ),
            ("Decks", "revision", n(7.0)),
            ("Params", "aspect", n(1.5)),
            (
                "Params",
                "items",
                rows(vec![st(&[
                    ("key", s("k")),
                    ("kind", s("num")),
                    ("text", s("t")),
                    ("num", n(2.5)),
                    ("flag", b(true)),
                ])]),
            ),
            ("Params", "revision", n(9.0)),
            ("Params", "preview-id", s("p")),
            ("Params", "preview-key", s("pk")),
            // E3-5b.2c part 1
            ("Picker", "empty-text", s("none here")),
            ("GamePage", "start-line", s("Starts soon")),
            ("GamePage", "start-second", s("Then later")),
            ("GamePage", "fresh-text", s("New")),
            ("Achievements", "empty-text", s("no trophies")),
            ("Achievements", "summary", s("3 of 9")),
            ("Extensions", "empty-text", s("no add-ons")),
            ("Extensions", "host-state", s("on")),
            ("Extensions", "host-note", s("")),
            ("Extensions", "last-error", s("")),
            (
                "Extensions",
                "tabs",
                rows(vec![s("Official"), s("Community")]),
            ),
            ("Extensions", "tab", n(1.0)),
            (
                "Extensions",
                "shown",
                rows(vec![st(&[("id", s("a.b")), ("name", s("A"))])]),
            ),
            (
                "Extensions",
                "installed",
                rows(vec![st(&[("id", s("a.b")), ("name", s("A"))])]),
            ),
            (
                "Actions",
                "game",
                rows(vec![st(&[("id", s("a")), ("label", s("A"))])]),
            ),
            (
                "Actions",
                "menu",
                rows(vec![st(&[("id", s("m")), ("enabled", b(true))])]),
            ),
            ("Actions", "menu-title", s("Menu")),
            ("Actions", "menu-subtitle", s("sub")),
            ("Actions", "menu-depth", n(1.0)),
            ("Actions", "menu-target-kind", s("game")),
            ("Actions", "menu-target-id", s("g1")),
            ("Actions", "main", rows(vec![st(&[("id", s("main"))])])),
            ("Actions", "power", rows(vec![st(&[("id", s("off"))])])),
            ("GuideMenu", "player", rows(vec![st(&[("id", s("p"))])])),
            (
                "GuideMenu",
                "controllers",
                rows(vec![st(&[("id", s("c"))])]),
            ),
            ("GuideMenu", "system", rows(vec![st(&[("id", s("s"))])])),
            ("GuideMenu", "tabs", rows(vec![s("Home"), s("Games")])),
            ("GuideMenu", "empty", rows(vec![s("none")])),
            ("GuideMenu", "quick-head", s("Quick")),
            ("GuideMenu", "shelves", rows(vec![st(&[("id", s("sh"))])])),
            ("GuideMenu", "shelf-empty", rows(vec![s("empty")])),
            (
                "GuideMenu",
                "share",
                rows(vec![st(&[("id", s("share.shot"))])]),
            ),
            ("GuideMenu", "share-name", s("Share")),
            ("GuideMenu", "all-tabs", rows(vec![s("Home"), s("Share")])),
            ("GuideMenu", "tab-list", rows(vec![s("Home"), s("Share")])),
            (
                "GuideMenu",
                "tab-kinds",
                rows(vec![s("player"), s("share")]),
            ),
            ("GuideMenu", "tab-empty", rows(vec![s("None"), s("None")])),
            ("GuideMenu", "tab-start", n(1.0)),
            ("TextEntry", "owner", s("search")),
            ("TextEntry", "layout", s("text")),
            ("TextEntry", "max-length", n(40.0)),
            ("TextEntry", "error", s("")),
            ("TextEntry", "cursor", n(2.0)),
            ("TextEntry", "before-cursor", s("ab")),
            ("TextEntry", "value", s("abc")),
            ("TextEntry", "shift", b(false)),
            (
                "TextEntry",
                "keys",
                rows(vec![st(&[("keys", rows(vec![st(&[("label", s("q"))])]))])]),
            ),
            (
                "TextEntry",
                "pad-grid",
                rows(vec![st(&[("keys", rows(vec![st(&[("label", s("a"))])]))])]),
            ),
            (
                "TextEntry",
                "type-grid",
                rows(vec![st(&[("keys", rows(vec![st(&[("label", s("q"))])]))])]),
            ),
            (
                "TextEntry",
                "side-keys",
                rows(vec![st(&[("label", s("OK"))])]),
            ),
            ("TextEntry", "page", s("alpha")),
            (
                "TextEntry",
                "suggestions",
                rows(vec![st(&[("id", s("x")), ("label", s("X"))])]),
            ),
            ("TextEntry", "title", s("Search")),
            ("TextEntry", "hint", s("type")),
            ("TextEntry", "done-label", s("Send")),
            ("TextEntry", "active", b(true)),
        ];
        v.shrink_to_fit();
        v
    }

    /// Every member `take` claims, with a Live-shaped value (the fields Live's put sites fill).
    fn live_puts() -> Vec<(&'static str, &'static str, Value)> {
        let frame = Image::from_rgb8(slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(2, 2));
        let mut all = vec![
            ("Pads", "managed", b(true)),
            (
                "Pads",
                "items",
                rows(vec![
                    st(&[
                        ("id", s("pad-1")),
                        ("name", s("Pad One")),
                        ("kind", s("xbox")),
                        ("connected", b(true)),
                        ("battery", n(-1.0)),
                    ]),
                    st(&[
                        ("id", s("pad-2")),
                        ("name", s("Pad Two")),
                        ("kind", s("ps")),
                        ("connected", b(false)),
                        ("battery", n(40.0)),
                    ]),
                ]),
            ),
            ("Pads", "busy", b(true)),
            ("Modes", "available", b(true)),
            ("Modes", "game-key", s("g1")),
            ("Modes", "state", s("ready")),
            ("Modes", "message", s("a message")),
            (
                "Modes",
                "modes",
                rows(vec![st(&[
                    ("id", s("perf")),
                    ("name", s("Performance")),
                    ("on-now", b(true)),
                    ("last-used", b(false)),
                    ("when-text", s("today")),
                ])]),
            ),
            ("Modes", "suggested-name", s("Mode 2")),
            ("Modes", "can-put-back", b(true)),
            ("Intros", "available", b(true)),
            ("Intros", "section", n(2.0)),
            (
                "Intros",
                "items",
                rows(vec![st(&[
                    ("title", s("Boot")),
                    ("by", s("someone")),
                    ("detail", s("12 s")),
                    ("image", Value::Image(frame.clone())),
                    ("has-image", b(true)),
                    ("on", b(true)),
                    ("have", b(false)),
                    ("line", s("a line")),
                ])]),
            ),
            ("Intros", "note", s("a note")),
            ("Intros", "loading", b(true)),
            ("Intros", "busy", b(true)),
            ("Intro", "active", b(true)),
            ("Intro", "ready", b(true)),
            ("Intro", "frame", Value::Image(frame)),
            ("Intro", "aspect", n(1.6)),
            (
                "Avatar",
                "cards",
                rows(vec![st(&[
                    ("id", s("c1")),
                    ("kind", s("figure")),
                    ("label", s("Me")),
                    ("line", s("a line")),
                    ("number", s("3")),
                    ("number-key", s("k")),
                    ("figure", s("f1")),
                    ("action", s("open")),
                ])]),
            ),
            ("Avatar", "source", s("catalog")),
            ("Avatar", "name", s("Aria")),
            ("Avatar", "credit", s("by someone")),
            ("Avatar", "aspect", n(0.5)),
            ("Avatar", "feet", n(0.75)),
            ("Avatar", "fill", n(0.6)),
            ("Avatar", "available", b(true)),
            ("Avatar", "live", b(true)),
            ("Avatar", "revision", n(4.0)),
            (
                "Avatar",
                "presets",
                rows(vec![st(&[
                    ("id", s("p1")),
                    ("label", s("One")),
                    ("tone", s("pink")),
                ])]),
            ),
            (
                "Avatar",
                "own",
                rows(vec![st(&[
                    ("id", s("o1")),
                    ("label", s("Mine")),
                    ("tone", s("blue")),
                ])]),
            ),
            ("Avatar", "tick", n(9.0)),
            ("Avatar", "edit-start", n(1.0)),
            (
                "Avatar",
                "edit-cards",
                rows(vec![st(&[
                    ("id", s("e1")),
                    ("label", s("Hair")),
                    ("sign", s("H")),
                    ("enabled", b(true)),
                    ("action", s("pick")),
                    ("parts", rows(vec![n(4.0), n(7.0)])),
                    ("mirrored", b(true)),
                ])]),
            ),
            // E3-5b.2c.2c: the channels
            ("Channels", "list", channels_value(2, 3)),
            ("Channels", "current", n(1.0)),
            ("Channels", "start", n(1.0)),
        ];
        all.extend(frames_puts());
        all.extend(e3_4c_puts());
        all.extend(calib_puts());
        all.extend(e3_5a_puts());
        all.extend(family_puts());
        all.extend(shell_puts());
        all.extend(shell_puts2());
        all
    }

    /// E3-5a: the 67 members of Attract, Music, Online, Saves, Profile and Creations, in Live's value shapes (the words
    /// Live works out itself, `volume-text`, `empty-text`, `byline` and the three profile lines, come last in their group).
    fn e3_5a_puts() -> Vec<(&'static str, &'static str, Value)> {
        let pic = || Image::from_rgb8(slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(3, 2));
        let fieldv = |k: &str, t: &str| {
            st(&[
                ("key", s(k)),
                ("label", s(&format!("label {k}"))),
                ("kind", s("text")),
                ("state", s("value")),
                ("text", s(t)),
                ("num", n(2.5)),
                ("progress", n(0.5)),
                ("has-color", b(true)),
                ("icon", s("i")),
                ("group", s("g")),
                ("order", n(3.0)),
                ("source", s("src")),
                ("stale", b(true)),
                ("url", s("u")),
                ("items", rows(vec![s("a"), s("b")])),
                ("as-of-s", n(9.0)),
                ("rank", n(4.0)),
                ("verdict", s("good")),
                ("live", b(true)),
                ("badge", s("bd")),
            ])
        };
        let game = || {
            st(&[
                ("key", s("g1")),
                ("name", s("Game One")),
                ("runner", s("wine")),
                ("installed", b(true)),
                ("playtime-s", n(3600.0)),
                ("tile", Value::Image(pic())),
                ("has-cover", b(true)),
                ("progress", n(-1.0)),
            ])
        };
        let detail = st(&[
            ("game", game()),
            (
                "media",
                st(&[
                    ("cover", Value::Image(pic())),
                    ("has-cover", b(true)),
                    ("cover-aspect", n(0.667)),
                    ("credit", s("by")),
                    (
                        "extra",
                        rows(vec![st(&[
                            ("role", s("logo")),
                            ("image", Value::Image(pic())),
                            ("aspect", n(2.0)),
                            ("has", b(true)),
                        ])]),
                    ),
                ]),
            ),
            ("description", s("desc")),
            ("fields", rows(vec![fieldv("runner", "Wine")])),
            ("screenshots", rows(vec![Value::Image(pic())])),
            (
                "versions",
                rows(vec![st(&[
                    ("id", s("v1")),
                    ("label", s("One")),
                    ("checked", b(true)),
                    ("count", n(2.0)),
                    ("slot", n(1.0)),
                ])]),
            ),
            ("loading", b(true)),
            (
                "shots",
                rows(vec![st(&[("role", s("screenshot")), ("has", b(true))])]),
            ),
            ("about", s("about")),
            ("about-label", s("About")),
            ("size-text", s("4 GB")),
            ("source-text", s("Wine - 4 GB")),
            ("side-lines", s("lines")),
        ]);
        let mut v: Vec<(&'static str, &'static str, Value)> = vec![
            ("Attract", "active", b(true)),
            ("Attract", "mode", s("slideshow")),
            ("Attract", "item", detail),
            ("Attract", "clock-text", s("21:05")),
            ("Attract", "elapsed-s", n(7.0)),
        ];
        let layer = |k: &str, film: bool| {
            st(&[
                ("key", s(k)),
                ("film", b(film)),
                (
                    "media",
                    st(&[("hero", Value::Image(pic())), ("has-hero", b(true))]),
                ),
            ])
        };
        v.extend([
            ("Attract", "lower", layer("g1", false)),
            ("Attract", "upper", layer("g2", true)),
            ("Attract", "lower-frame", Value::Image(pic())),
            ("Attract", "upper-frame", Value::Image(pic())),
            ("Attract", "upper-shown", b(true)),
            ("Attract", "blend-ms", n(400.0)),
            ("Attract", "covered", b(true)),
            ("Attract", "name-shown", b(false)),
            ("Attract", "name-ms", n(450.0)),
            ("Attract", "clock-shown", b(false)),
            ("Attract", "shade-shown", b(false)),
            ("Attract", "keys-shown", b(false)),
            ("Attract", "swapped", b(true)),
            ("Attract", "light", n(0.5)),
            ("Attract", "drift-x", n(0.125)),
            ("Attract", "drift-y", n(0.25)),
            ("Attract", "drift-ms", n(1000.0)),
        ]);
        for m in [
            "there",
            "playing",
            "song",
            "has-cover",
            "shuffled",
            "has-volume",
            "lists-available",
            "busy",
            "game-music",
        ] {
            v.push(("Music", m, b(true)));
        }
        for m in [
            "title", "artist", "album", "at", "full", "opened", "game-key",
        ] {
            v.push(("Music", m, s(&format!("text of {m}"))));
        }
        v.push(("Music", "again", n(2.0)));
        v.push(("Music", "part", n(0.5)));
        v.push(("Music", "volume", n(0.25)));
        v.push(("Music", "cover", Value::Image(pic())));
        v.push((
            "Music",
            "items",
            rows(vec![st(&[
                ("label", s("Track")),
                ("detail", s("3:30")),
                ("image", Value::Image(pic())),
                ("has-image", b(true)),
            ])]),
        ));
        for m in ["volume-text", "empty-text", "byline"] {
            v.push(("Music", m, s(&format!("word {m}"))));
        }
        for m in ["available", "allowed", "trailers", "busy", "has-shot"] {
            v.push(("Online", m, b(true)));
        }
        v.push(("Online", "game-key", s("g1")));
        v.push(("Online", "players", n(1234.0)));
        v.push(("Online", "players-text", s("1,234")));
        v.push((
            "Online",
            "news",
            rows(vec![st(&[
                ("key", s("n1")),
                ("title", s("Patch")),
                ("text", s("t")),
                ("date-text", s("today")),
                ("source", s("src")),
                ("image", Value::Image(pic())),
                ("has-image", b(true)),
                ("is-new", b(true)),
                ("hot", b(true)),
                ("byline", s("by")),
                ("second", s("2")),
                ("flag-text", s("NEW")),
            ])]),
        ));
        v.push(("Online", "shot", Value::Image(pic())));
        v.push(("Online", "shot-index", n(2.0)));
        for m in ["available", "enabled", "after-play", "busy"] {
            v.push(("Saves", m, b(true)));
        }
        for m in ["game-key", "title", "state", "message"] {
            v.push(("Saves", m, s(&format!("text of {m}"))));
        }
        v.push((
            "Saves",
            "backups",
            rows(vec![st(&[
                ("id", s("b1")),
                ("when-text", s("today")),
                ("comment", s("c")),
                ("os", s("linux")),
                ("locked", b(true)),
            ])]),
        ));
        v.push(("Profile", "name", s("Sam")));
        v.push(("Profile", "initial", s("T")));
        v.push(("Profile", "picture", Value::Image(pic())));
        v.push(("Profile", "has-picture", b(true)));
        v.push((
            "Profile",
            "facts",
            rows(vec![fieldv("games", "12"), fieldv("played", "34 h")]),
        ));
        v.push(("Profile", "last", game()));
        v.push(("Profile", "has-last", b(true)));
        v.push(("Profile", "fact", fieldv("games", "12")));
        v.push(("Profile", "fact-several", b(true)));
        v.push(("Profile", "fact-line", s("12 games")));
        v.push(("Profile", "card", rows(vec![fieldv("games", "12")])));
        v.push(("Profile", "says", s("hello")));
        v.push(("Profile", "bars", rows(vec![fieldv("bar", "half")])));
        v.push((
            "Profile",
            "rows",
            rows(vec![st(&[
                ("id", s("r1")),
                ("label", s("Row")),
                ("enabled", b(true)),
                ("danger", b(true)),
                ("glyph", s("A")),
                ("quit", b(true)),
            ])]),
        ));
        for m in ["games-line", "last-line", "first-fact-line"] {
            v.push(("Profile", m, s(&format!("word {m}"))));
        }
        v.push((
            "Creations",
            "list",
            rows(vec![st(&[
                ("id", s("p1")),
                ("label", s("Past")),
                ("tone", s("warm")),
            ])]),
        ));
        v.push(("Creations", "in-own", n(3.0)));
        v.push((
            "Creations",
            "shelf",
            st(&[
                ("id", s("creations")),
                ("label", s("Creations")),
                ("kind", s("avatar")),
                ("count", n(1.0)),
                ("at", n(0.0)),
                ("count-text", s("1")),
            ]),
        ));
        v
    }

    /// 1.26, 1.37: every member of Calibration, in Live's value shapes (`calib_show`).
    fn calib_puts() -> Vec<(&'static str, &'static str, Value)> {
        let mut v: Vec<(&'static str, &'static str, Value)> = Vec::new();
        for m in [
            "step",
            "stick",
            "heading",
            "body",
            "hint",
            "centre-verdict",
            "range-verdict",
            "written",
            "written-text",
        ] {
            v.push(("Calibration", m, s(&format!("text of {m}"))));
        }
        for m in ["lines", "buttons", "legend"] {
            v.push(("Calibration", m, rows(vec![s("one"), s("two")])));
        }
        for m in ["current", "turns", "turns-total"] {
            v.push(("Calibration", m, n(2.0)));
        }
        for m in ["progress", "x", "y"] {
            v.push(("Calibration", m, n(0.25)));
        }
        v.push(("Calibration", "rim", rows(vec![n(0.5), n(0.75)])));
        v.push(("Calibration", "rim-reached", rows(vec![b(false), b(true)])));
        v
    }

    /// 1.40: every member of `ModsMenu` (live/mods_menu.rs puts them through a variable)
    fn mods_menu_puts() -> Vec<(&'static str, &'static str, Value)> {
        let mut v: Vec<(&'static str, &'static str, Value)> = Vec::new();
        for m in [
            "title",
            "state",
            "state-text",
            "count-text",
            "position-text",
            "head",
            "note",
            "foot",
            "percent-text",
            "left-text",
            "right-text",
            "notice",
            "busy-text",
            "act-text",
            "x-text",
            "y-text",
            "start-text",
        ] {
            v.push(("ModsMenu", m, s(&format!("text of {m}"))));
        }
        for m in ["tabbed", "locked", "busy"] {
            v.push(("ModsMenu", m, b(true)));
        }
        for m in ["tab", "sub-tab", "cursor"] {
            v.push(("ModsMenu", m, n(1.0)));
        }
        for m in ["progress", "busy-progress"] {
            v.push(("ModsMenu", m, n(0.25)));
        }
        for m in ["tabs", "sub-tabs"] {
            v.push(("ModsMenu", m, rows(vec![s("one"), s("two")])));
        }
        v.push((
            "ModsMenu",
            "items",
            rows(vec![st(&[
                ("id", s("cet")),
                ("name", s("Cyber Engine Tweaks")),
                ("value", s("off")),
                ("number", s("1")),
                ("switched", n(2.0)),
                ("progress", n(0.5)),
            ])]),
        ));
        v.push((
            "ModsMenu",
            "facts",
            rows(vec![st(&[("label", s("State")), ("value", s("On"))])]),
        ));
        v
    }

    /// 1.38: every member of `ModList` (live/modman.rs puts them through a variable)
    fn mod_list_puts() -> Vec<(&'static str, &'static str, Value)> {
        let mut v: Vec<(&'static str, &'static str, Value)> = Vec::new();
        for m in [
            "state",
            "state-text",
            "title",
            "summary-line",
            "notice",
            "position-text",
            "busy-text",
            "act-text",
            "move-text",
            "more-text",
            "add-text",
        ] {
            v.push(("ModList", m, s(&format!("text of {m}"))));
        }
        for m in ["moving", "busy"] {
            v.push(("ModList", m, b(true)));
        }
        v.push(("ModList", "cursor", n(1.0)));
        v.push(("ModList", "progress", n(0.25)));
        v.push((
            "ModList",
            "items",
            rows(vec![st(&[
                ("id", s("cet")),
                ("name", s("Cyber Engine Tweaks")),
                ("version", s("1.39.2")),
                ("detail", s("Mod loader")),
                ("on", b(true)),
                ("movable", b(true)),
                ("order-text", s("1st of 2")),
                ("note", s("A note")),
            ])]),
        ));
        v
    }

    /// E3-4c: the 40 members of PadTest, GuidePages, the Channels group and the Forms facts, in Live's value shapes.
    /// 1.30: every member of `Downloads` (live/downloads.rs puts them through a variable)
    fn downloads_puts() -> Vec<(&'static str, &'static str, Value)> {
        let mut v: Vec<(&'static str, &'static str, Value)> = Vec::new();
        for m in [
            "state",
            "state-text",
            "engine-line",
            "position-text",
            "empty-text",
            "summary-line",
            "act-text",
            "pause-text",
            "remove-text",
            "all-text",
            "simultaneous-text",
            "speed-limit-text",
            "folder-text",
        ] {
            v.push(("Downloads", m, s(&format!("text of {m}"))));
        }
        for m in ["available", "paused-all"] {
            v.push(("Downloads", m, b(true)));
        }
        for m in ["cursor", "simultaneous", "speed-limit"] {
            v.push(("Downloads", m, n(2.0)));
        }
        v.push(("Downloads", "total-progress", n(0.25)));
        v.push((
            "Downloads",
            "items",
            rows(vec![st(&[
                ("id", s("g1")),
                ("state", s("active")),
                ("name", s("Big Mod")),
                ("detail", s("Game · Nexus Mods")),
                ("progress", n(0.5)),
                ("percent-text", s("50%")),
                ("size-text", s("1 MB of 2 MB")),
                ("speed-text", s("1 MB/s")),
                ("left-text", s("under a minute left")),
                ("side-text", s("1 MB/s · under a minute left")),
                ("error", s("")),
                ("number-text", s("")),
                ("art", Value::Image(Image::default())),
                ("has-art", b(false)),
                ("initial", s("B")),
                ("tile-generated", b(false)),
            ])]),
        ));
        v
    }
    fn nexus_puts() -> Vec<(&'static str, &'static str, Value)> {
        let mut v: Vec<(&'static str, &'static str, Value)> = Vec::new();
        for m in [
            "state",
            "state-text",
            "page",
            "title",
            "subtitle",
            "account-line",
            "game-domain",
            "game-name",
            "query",
            "sort-text",
            "position-text",
            "count-text",
            "empty-text",
            "mod-text",
            "mod-tags",
            "mod-note",
            "file-position-text",
            "files-note",
            "act-text",
            "x-text",
            "y-text",
            "start-text",
            "adult-text",
            "key-text",
            "endorse-text",
        ] {
            v.push(("Nexus", m, s(&format!("text of {m}"))));
        }
        for m in [
            "available",
            "signed-in",
            "premium",
            "loading-more",
            "mod-has-art",
        ] {
            v.push(("Nexus", m, b(true)));
        }
        for m in ["tab", "cursor", "file-cursor"] {
            v.push(("Nexus", m, n(1.0)));
        }
        v.push(("Nexus", "tabs", rows(vec![s("Trending"), s("Search")])));
        v.push(("Nexus", "mod-art", Value::Image(Image::default())));
        let a_mod = st(&[
            ("id", s("14315125997675")),
            ("game-id", s("107")),
            ("name", s("Cyber Engine Tweaks")),
            ("by", s("by yamashi")),
            ("summary", s("Scripting framework.")),
            ("category", s("Modders Resources")),
            ("version", s("1.39.2")),
            ("stats-text", s("254k endorsements · 21M downloads")),
            ("size-text", s("33 MB")),
            ("when-text", s("updated 5 days ago")),
            ("side-text", s("254k")),
            ("adult", b(false)),
            ("art", Value::Image(Image::default())),
            ("has-art", b(false)),
            ("initial", s("C")),
            ("tile-generated", b(false)),
        ]);
        v.push(("Nexus", "mods", rows(vec![a_mod.clone()])));
        v.push(("Nexus", "mod", a_mod));
        v.push((
            "Nexus",
            "mod-facts",
            rows(vec![st(&[("label", s("Version")), ("value", s("1.39.2"))])]),
        ));
        v.push((
            "Nexus",
            "files",
            rows(vec![st(&[
                ("kind", s("file")),
                ("id", s("192275")),
                ("name", s("Cyber Engine Tweaks")),
                ("version", s("1.39.2")),
                ("category", s("Main files")),
                ("size-text", s("33 MB")),
                ("when-text", s("uploaded 5 days ago")),
                ("detail", s("")),
                ("side-text", s("33 MB · 5 days ago")),
                ("number-text", s("")),
                ("primary", b(true)),
                ("state", s("")),
            ])]),
        ));
        v
    }
    /// 1.34: every member of `Captures`, the two of the Save gameplay dropdown and the two of the small menu (the hosts put them through variables)
    fn captures_puts() -> Vec<(&'static str, &'static str, Value)> {
        let mut v: Vec<(&'static str, &'static str, Value)> = Vec::new();
        for m in [
            "empty-text",
            "preview-id",
            "preview-state",
            "preview-time-text",
            "preview-note",
            "menu-title",
            "trim-state",
            "trim-start-text",
            "trim-title",
            "trim-end-text",
        ] {
            v.push(("Captures", m, s(&format!("text of {m}"))));
        }
        for m in [
            "preview-has-image",
            "menu-open",
            "trim-has-strip",
            "preview-at-start",
            "preview-at-end",
        ] {
            v.push(("Captures", m, b(true)));
        }
        for m in ["count", "cursor"] {
            v.push(("Captures", m, n(1.0)));
        }
        for m in ["preview-progress", "trim-from", "trim-to"] {
            v.push(("Captures", m, n(0.5)));
        }
        for m in ["preview-image", "trim-strip"] {
            v.push(("Captures", m, Value::Image(Image::default())));
        }
        v.push((
            "Captures",
            "items",
            rows(vec![st(&[
                ("id", s("9f3c")),
                ("kind", s("clip")),
                ("title", s("Cyberpunk 2077")),
                ("line", s("Clip, 0:30")),
                ("thumb", Value::Image(Image::default())),
                ("has-thumb", b(false)),
                ("length-text", s("0:30")),
                ("when-text", s("12 minutes ago")),
            ])]),
        ));
        v.push((
            "Captures",
            "preview-hints",
            rows(vec![st(&[("glyph", s("a")), ("label", s("Pause"))])]),
        ));
        let action = rows(vec![st(&[("id", s("delete")), ("label", s("Delete"))])]);
        v.push(("Captures", "menu", action.clone()));
        // 1.42: `Gallery` has Captures' members and the wall's own
        let gallery: Vec<_> = v
            .iter()
            .filter(|(g, m, _)| *g == "Captures" && *m != "cursor")
            .map(|(_, m, x)| ("Gallery", *m, x.clone()))
            .collect();
        v.extend(gallery);
        for m in ["count-text", "page-text", "game-text"] {
            v.push(("Gallery", m, s(&format!("text of {m}"))));
        }
        for m in ["columns", "rows", "cursor", "page", "pages", "kind"] {
            v.push(("Gallery", m, n(1.0)));
        }
        v.push(("Gallery", "kinds", rows(vec![s("Videos")])));
        v.push((
            "Gallery",
            "latest",
            rows(vec![st(&[("id", s("shot:a.png")), ("title", s("A game"))])]),
        ));
        v.push(("GuideMenu", "share-open", b(true)));
        v.push(("GuideMenu", "share-options", action.clone()));
        // 1.39: the small menu of a row, put through a variable as well
        v.push(("GuideMenu", "menu-id", s("share.save")));
        v.push(("GuideMenu", "menu-items", action));
        v
    }
    fn e3_4c_puts() -> Vec<(&'static str, &'static str, Value)> {
        let mut v: Vec<(&'static str, &'static str, Value)> = Vec::new();
        for m in ["active", "show-zones"] {
            v.push(("PadTest", m, b(true)));
        }
        for m in ["title", "family", "model", "highlight"] {
            v.push(("PadTest", m, s(&format!("text of {m}"))));
        }
        v.push(("PadTest", "buttons", n(7.0)));
        for (i, m) in [
            "lx",
            "ly",
            "rx",
            "ry",
            "l-mag",
            "r-mag",
            "lt",
            "rt",
            "dz-l-inner",
            "dz-l-outer",
            "dz-r-inner",
            "dz-r-outer",
            "dz-lt",
            "dz-rt",
            "leave",
        ]
        .iter()
        .enumerate()
        {
            v.push(("PadTest", m, n(0.125 * (i as f64 + 1.0))));
        }
        v.push(("GuidePages", "sub", s("order")));
        v.push((
            "GuidePages",
            "items",
            rows(vec![st(&[
                ("id", s("pad-1")),
                ("label", s("Pad One")),
                ("detail", s("Player 1")),
                ("enabled", b(true)),
                ("off", b(false)),
                ("pad", b(true)),
                ("wireless", b(true)),
                ("slot", n(2.0)),
                ("up", b(false)),
                ("down", b(true)),
                ("ident", b(true)),
                ("family", s("playstation")),
                ("profile", s("Racing")),
                ("checked", b(true)),
            ])]),
        ));
        v.push(("GuidePages", "current", n(1.0)));
        v.push(("GuidePages", "cell", n(2.0)));
        v.push(("GuidePages", "pressed", b(true)));
        v.push(("GuidePages", "heading", s("a heading")));
        v.push(("GuidePages", "note", s("a note")));
        v.push(("GuidePages", "family", s("playstation")));
        let ch = || {
            st(&[
                ("id", s("sub-1")),
                ("label", s("Recent")),
                ("kind", s("games")),
                (
                    "items",
                    rows(vec![st(&[
                        ("id", s("a")),
                        ("kind", s("game")),
                        ("label", s("Game A")),
                        ("detail", s("detail")),
                        ("icon", s("i")),
                        ("game", st(&[("key", s("g1")), ("name", s("Game A"))])),
                        ("has-game", b(true)),
                        ("has-art", b(false)),
                        ("count", n(3.0)),
                        ("has-count", b(true)),
                        ("enabled", b(true)),
                        ("state", s("ready")),
                        ("badge", s("new")),
                        ("title", s("T")),
                        ("art-full", b(true)),
                        ("face", s("f")),
                        ("figure-id", s("fig")),
                        ("sign", s("S")),
                    ])]),
                ),
                ("count", n(1.0)),
                ("at", n(0.0)),
                ("loading", b(false)),
                ("empty-reason", s("none")),
                ("count-text", s("1 game")),
                ("empty-label", s("Nothing")),
                ("empty-detail", s("Play")),
                ("arrange", b(true)),
                (
                    "left-out",
                    rows(vec![st(&[("id", s("b")), ("kind", s("tip"))])]),
                ),
            ])
        };
        v.push(("Channels", "group", s("recent")));
        v.push(("Channels", "group-label", s("Recent")));
        v.push(("Channels", "group-detail", s("what you played")));
        v.push(("Channels", "sub", rows(vec![ch()])));
        v.push(("Channels", "sub-current", n(1.0)));
        v.push(("Channels", "sub-empty", ch()));
        v.push(("Forms", "facts-title", s("Facts")));
        v.push((
            "Forms",
            "facts",
            rows(vec![st(&[
                ("key", s("name")),
                ("label", s("Name")),
                ("value", s("Pad")),
                ("note", s("n")),
                ("kind", s("text")),
            ])]),
        ));
        v.push(("Forms", "facts-foot", s("foot")));
        v.push(("Forms", "cursor-page", s("pad-test")));
        v.push(("Forms", "cursor-row", n(2.0)));
        v.push(("Forms", "current", full_form()));
        v
    }

    /// A `Forms.current` as Live puts it, every field of the form, of a row, a choice and a pair set to something that is not
    /// the default (E3-5b.2c.2b).
    fn full_form() -> Value {
        use lco_api::mirror::{Choice as C, Form, FormRow, Pair};
        use lco_api::value::ToValue;
        let choice = made_full(C::default().to_value());
        let pair = made_full(Pair::default().to_value());
        let mut row = made_full(FormRow::default().to_value());
        if let Value::Struct(r) = &mut row {
            r.set_field("choices".into(), rows(vec![choice.clone(), choice.clone()]));
            r.set_field("actions".into(), rows(vec![choice]));
            r.set_field("pairs".into(), rows(vec![pair]));
        }
        let mut form = made_full(Form::default().to_value());
        if let Value::Struct(f) = &mut form {
            f.set_field("rows".into(), rows(vec![row.clone(), row]));
            for k in ["pages", "page-icons", "page-ids", "page-glyphs", "ring"] {
                f.set_field(k.into(), rows(vec![s("a"), s("b")]));
            }
        }
        form
    }

    #[test]
    fn the_typed_path_puts_what_live_put() {
        let (rec, sp) = spike_on();
        let puts = live_puts();
        for (g, p, v) in &puts {
            assert!(sp.take(g, p, v), "{g}.{p} is taken");
        }
        let got = rec.0.borrow();
        for (g, p, v) in &puts {
            let k = format!("{g}.{p}");
            let had = got.get(&k).unwrap_or_else(|| panic!("{k} was never set"));
            assert!(
                same(v, had),
                "{k}: Live put {v:?}, the typed path set {had:?}"
            );
        }
        assert_eq!(
            got.len(),
            487,
            "the groups have 23 members, Frames 52, E3-4c 40, E3-5a 67, E3-5b.1 77 more, E3-5b.2 16 Library leftovers, E3-5b.2b part 1 23 (Nav 13, Lco 10), part 2 30 (Motion 13, System 10, Session 4, Dialog 2, Toasts 1), part 3 22 (Input 9, Themes 8, five tokens) and the guide's tabs from `push_profile`, E3-5b.2c part 1 39 more (Actions 9, GuideMenu 7, TextEntry 16, seven leftovers), part 2 Avatar 12 more, 1.25 Share 3 more (GuideMenu share, share-name, all-tabs), 2c.2b Forms.current 1 more, 2c.2c Channels list, current and start 3 more, E3-5f.5 Extensions installed, host-state and host-note 3 more, E3-5f.6 last-error 1 more, 1.26 PadTest.highlight 1 and Calibration 18 more, 1.27 GuideMenu tab-list, tab-kinds and tab-empty 3 more, 1.29 GuideMenu tab-start 1 more, 1.33 GamePage mods-state, mods-text, mods-detail and mods-id 4 more, 1.37 Calibration.written and written-text 2 more, 1.40 GamePage.mods-button 1 more, 1.41 Profile fact-line and card 2 more, 1.43 Input pad-battery-bars, pad-battery-text and pad-charging 3 more, 1.49 Library tabs and active-tab, GuideMenu.cards, Toasts history, unseen and quiet, Themes and Params font-scale, GamePage.play-label and TextEntry.type-grid 10 more, 1.51 Lco.arriving 1 more, 1.53 GuideMenu.foot and Library.side 2 more, 1.54 Lco.entering 1 more, 1.56 Scenery cover, has-cover and cover-key 3 more, 1.60 TextEntry.done-label 1 more, 1.61 Attract the two layers and their frames, how they change, and the words, 17 more, 1.62 Extensions tabs, tab and shown 3 more"
        );
        assert_eq!(puts.len(), 487);
        assert!(sp.pending.borrow().is_empty());
        // what `Services` hands over is what Live put
        assert_eq!(sp.pads().items[1].battery, 40);
        assert_eq!(sp.modes().modes[0].when_text, "today");
        assert_eq!(sp.intros().items[0].line, "a line");
        assert_eq!(sp.avatar_pages().edit_cards[0].parts, [4, 7]);
        assert_eq!(sp.avatar_pages().edit_start, 1);
        let f = sp.frames();
        assert!(f.available && f.has_hero && f.comparing);
        assert_eq!(f.title, "text of title");
        assert_eq!(f.sessions[0].fps_text, "141 fps");
        assert_eq!(f.games[0].front, -1);
        assert_eq!(f.selected, 1);
        assert_eq!(f.cursor_row, 3);
        assert_eq!(f.vrr_at, 0.5);
        assert_eq!(f.chart_y[1].text, "8");
        assert_eq!(f.histogram, [0.25, 1.0]);
        assert_eq!(f.compare[0].better, [1, -1]);
        assert_eq!(f.compare[0].deltas[1], "-38%");
        assert_eq!(f.meta, ["one", "two"]);
        // E3-5a
        let a = sp.attract();
        assert!(a.active);
        assert_eq!(a.mode, "slideshow");
        assert_eq!(a.item.game.key, "g1");
        assert_eq!(a.item.media.extra[0].role, "logo");
        assert_eq!(a.item.fields[0].items, ["a", "b"]);
        assert_eq!(a.item.versions[0].slot, 1);
        assert_eq!((a.clock_text.as_str(), a.elapsed_s), ("21:05", 7));
        let m = sp.music();
        assert!(m.shuffle && m.game_music && m.has_cover);
        assert_eq!((m.again, m.part, m.volume), (2, 0.5, 0.25));
        assert_eq!(m.items[0].detail, "3:30");
        assert_eq!(m.opened, "text of opened");
        assert_eq!(sp.online().players, 1234);
        assert_eq!(sp.online().news[0].flag_text, "NEW");
        assert_eq!(sp.saves().backups[0].os, "linux");
        let p = sp.profile();
        assert_eq!(p.facts.len(), 2);
        assert_eq!(p.facts[1].rank, 4);
        assert_eq!(p.last.name, "Game One");
        assert!(p.rows[0].quit && p.rows[0].danger);
        assert_eq!(sp.creations().list[0].tone, "warm");
        assert_eq!(sp.creations().shelf.count_text, "1");
        // the guide's tabs follow the name, as the Hub's push does
        assert!(rec.get_property("GuideMenu", "tabs").is_some());
    }

    /// A burst of N Frames puts sends N members (one each), never N whole states, and a put of the same value sends none.
    #[test]
    fn a_burst_of_puts_sends_members_not_states() {
        struct Count(RefCell<usize>);
        impl Sink for Count {
            fn set_property(&self, _: &str, _: &str, _: Value) -> Result<(), String> {
                *self.0.borrow_mut() += 1;
                Ok(())
            }
            fn get_property(&self, _: &str, _: &str) -> Option<Value> {
                None
            }
            fn set_callback(&self, _: &str, _: &str, _: Callback) -> Result<(), String> {
                Ok(())
            }
        }
        let c = Rc::new(Count(RefCell::new(0)));
        let mut host = ApiHost::new();
        host.attach(c.clone());
        let sp = Spike::with_host(host);
        // a long session list that must not be sent again with every note
        let sessions = frames_puts()
            .into_iter()
            .find(|p| p.1 == "sessions")
            .unwrap()
            .2;
        assert!(sp.take("Frames", "sessions", &sessions));
        let base = *c.0.borrow();
        for i in 0..200 {
            assert!(sp.take("Frames", "note", &s(&format!("note {i}"))));
        }
        assert_eq!(*c.0.borrow() - base, 200, "one member per put");
        assert_eq!(sp.frames().note, "note 199");
        assert_eq!(sp.frames().sessions.len(), 1, "the state keeps the rest");
        assert!(sp.pending.borrow().is_empty());
    }

    /// Part 2: 600 `Avatar.tick` puts (10 s at 60 fps) are 600 sends (each tick differs), the held copy and the readbacks follow
    /// the latest, and an equal re-put sends nothing. Release timing: `cargo test --release -- --ignored avatar_tick_cost`.
    #[test]
    fn six_hundred_avatar_ticks_are_six_hundred_sends() {
        let (c, sp) = tallied();
        assert!(sp.take("Avatar", "tick", &n(0.0)));
        let base = *c.0.borrow();
        let t0 = std::time::Instant::now();
        for i in 1..=600 {
            assert!(sp.take("Avatar", "tick", &n(i as f64)));
        }
        let took = t0.elapsed();
        assert_eq!(*c.0.borrow() - base, 600);
        assert!(sp.take("Avatar", "tick", &n(600.0)));
        assert_eq!(*c.0.borrow() - base, 600, "an equal tick is skipped");
        assert_eq!(sp.avatar_words().tick, 600);
        eprintln!("600 avatar ticks: {took:?}");
    }

    /// Counts every set that reaches the instance.
    struct Tally(RefCell<usize>);
    impl Sink for Tally {
        fn set_property(&self, _: &str, _: &str, _: Value) -> Result<(), String> {
            *self.0.borrow_mut() += 1;
            Ok(())
        }
        fn get_property(&self, _: &str, _: &str) -> Option<Value> {
            None
        }
        fn set_callback(&self, _: &str, _: &str, _: Callback) -> Result<(), String> {
            Ok(())
        }
    }
    fn tallied() -> (Rc<Tally>, Spike) {
        let c = Rc::new(Tally(RefCell::new(0)));
        let mut host = ApiHost::new();
        host.attach(c.clone());
        (c, Spike::with_host(host))
    }
    fn live_put(g: &str, p: &str) -> Value {
        live_puts()
            .into_iter()
            .find(|x| x.0 == g && x.1 == p)
            .unwrap()
            .2
    }

    /// The clock and the seconds of Attract (every tick) are sent one member each, never with the item.
    #[test]
    fn a_burst_of_attract_ticks_sends_members_not_states() {
        let (c, sp) = tallied();
        assert!(sp.take("Attract", "item", &live_put("Attract", "item")));
        let base = *c.0.borrow();
        for i in 0..200 {
            assert!(sp.take("Attract", "clock-text", &s(&format!("21:{i}"))));
            assert!(sp.take("Attract", "elapsed-s", &n(f64::from(i))));
        }
        assert_eq!(*c.0.borrow() - base, 400, "one member per put");
        assert_eq!(sp.attract().elapsed_s, 199);
        assert_eq!(sp.attract().item.game.key, "g1", "the state keeps the item");
        assert!(sp.pending.borrow().is_empty());
    }

    /// The position of the song (every second) goes alone; a song's change is its own members.
    #[test]
    fn a_burst_of_music_ticks_sends_members_not_states() {
        let (c, sp) = tallied();
        assert!(sp.take("Music", "items", &live_put("Music", "items")));
        assert!(sp.take("Music", "cover", &live_put("Music", "cover")));
        let base = *c.0.borrow();
        for i in 0..200 {
            assert!(sp.take("Music", "at", &s(&format!("0:{i}"))));
            assert!(sp.take("Music", "part", &n(f64::from(i) / 200.0)));
        }
        assert_eq!(*c.0.borrow() - base, 400);
        assert_eq!(sp.music().items.len(), 1);
        assert_eq!(sp.music().at, "0:199");
        // the same value again writes nothing
        let base = *c.0.borrow();
        assert!(sp.take("Music", "at", &s("0:199")));
        assert_eq!(*c.0.borrow(), base);
    }

    /// `spotify_cover` edits a row of Live's own kept model in place: the host holds a copy, so the rows are put again.
    #[test]
    fn a_cover_that_arrives_in_a_music_row_reaches_the_host_model() {
        let (rec, sp) = spike_on();
        let model = Rc::new(slint::VecModel::from(vec![st(&[
            ("label", s("Track")),
            ("has-image", b(false)),
        ])]));
        let rows_v = || Value::Model(model.clone().into());
        assert!(sp.take("Music", "items", &rows_v()));
        let has = || {
            let Some(Value::Model(m)) = rec.get_property("Music", "items") else {
                panic!("Music.items was never set")
            };
            field(&m.row_data(0).unwrap(), "has-image")
        };
        assert_eq!(has(), b(false));
        // what `spotify_cover` does
        let img = Value::Image(Image::from_rgb8(
            slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(2, 2),
        ));
        model.set_row_data(
            0,
            with(
                &model.row_data(0).unwrap(),
                &[("image", img), ("has-image", b(true))],
            ),
        );
        assert_eq!(
            has(),
            b(false),
            "the edit alone does not reach the host's copy"
        );
        assert!(sp.music_items_again(&rows_v()));
        assert_eq!(has(), b(true));
        assert!(sp.music().items[0].has_image);
    }

    /// The byline `Live::put` says after a taken `artist` or `album` put is made from the pair the typed layer holds, even
    /// while the send itself waits behind a nested call (the host borrowed): it is not read back from the instance.
    #[test]
    fn the_music_byline_is_said_from_the_held_pair_even_while_the_send_waits() {
        let (rec, sp) = spike_on();
        assert!(sp.take("Music", "artist", &s("Alpha")));
        assert!(sp.take("Music", "album", &s("Beta")));
        assert_eq!(sp.music_pair(), ("Alpha".to_string(), "Beta".to_string()));
        // a nested call: the host is borrowed, so the next put is queued, not sent
        let held = sp.host.borrow_mut();
        assert!(sp.take("Music", "album", &s("Gamma")));
        assert_eq!(
            sp.music_pair(),
            ("Alpha".to_string(), "Gamma".to_string()),
            "the pair is the one Live put, not the one the instance still shows"
        );
        assert_eq!(text(&rec.get_property("Music", "album").unwrap()), "Beta");
        drop(held);
        // what `Live::put` does next: the byline of the pair, put through the typed layer as well
        let (artist, album) = sp.music_pair();
        let by = lco_core::ui_words::music_byline(&artist, &album);
        assert!(sp.take("Music", "byline", &s(&by)));
        assert_eq!(text(&rec.get_property("Music", "album").unwrap()), "Gamma");
        assert_eq!(text(&rec.get_property("Music", "byline").unwrap()), by);
        assert!(sp.pending.borrow().is_empty());
    }

    /// Live's three profile lines are sent as it says them, and a later put of another member does not undo them.
    #[test]
    fn the_profile_lines_stay_as_live_said_them() {
        let (rec, sp) = spike_on();
        for (g, p, v) in live_puts().into_iter().filter(|x| x.0 == "Profile") {
            assert!(sp.take(g, p, &v));
        }
        let line = |m: &str| text(&rec.get_property("Profile", m).unwrap());
        assert_eq!(line("games-line"), "word games-line");
        assert_eq!(line("first-fact-line"), "word first-fact-line");
        // a later whole-state send (the name changed) works the lines out again from the facts, as the Hub does: Live's
        // words are made by the same functions from the same facts, so it is the same text
        assert!(sp.take("Profile", "name", &s("Other")));
        assert_eq!(text(&rec.get_property("Profile", "name").unwrap()), "Other");
        assert!(sp.pending.borrow().is_empty());
    }

    /// A write the instance refuses is told (warned) and not kept: the host's error list does not grow with every put.
    #[test]
    fn refused_writes_do_not_pile_up() {
        struct No;
        impl Sink for No {
            fn set_property(&self, g: &str, p: &str, _: Value) -> Result<(), String> {
                Err(format!("{g}.{p}: no such property"))
            }
            fn get_property(&self, _: &str, _: &str) -> Option<Value> {
                None
            }
            fn set_callback(&self, _: &str, _: &str, _: Callback) -> Result<(), String> {
                Ok(())
            }
        }
        let mut host = ApiHost::new();
        host.attach(Rc::new(No));
        host.take_errors();
        let sp = Spike::with_host(host);
        for i in 0..50 {
            assert!(sp.take("Frames", "note", &s(&format!("note {i}"))));
        }
        assert!(sp.host.borrow_mut().take_errors().is_empty());
    }

    /// Live's `at` moves a channel's front item in the rows of `Channels.sub` in place: another member of the group
    /// leaves that edit alone, and a fresh put of the same rows (a group opened again) still reaches the model.
    #[test]
    fn a_fresh_sub_put_undoes_an_in_place_at() {
        let (rec, sp) = spike_on();
        let sub = live_puts()
            .into_iter()
            .find(|(g, p, _)| *g == "Channels" && *p == "sub")
            .map(|(_, _, v)| v)
            .unwrap();
        let at = || {
            let Some(Value::Model(m)) = rec.get_property("Channels", "sub") else {
                panic!("Channels.sub was never set")
            };
            num(&field(&m.row_data(0).unwrap(), "at"))
        };
        assert!(sp.take("Channels", "sub", &sub));
        assert_eq!(at(), 0.0);
        // what `Live::at` does
        if let Some(Value::Model(m)) = rec.get_property("Channels", "sub") {
            m.set_row_data(0, with(&m.row_data(0).unwrap(), &[("at", n(2.0))]));
        }
        assert_eq!(at(), 2.0);
        assert!(sp.take("Channels", "sub-current", &n(0.0)));
        assert_eq!(at(), 2.0, "another member keeps the moved item");
        assert!(sp.take("Channels", "sub", &sub));
        assert_eq!(
            at(),
            0.0,
            "the same rows put again start at their first item"
        );
    }

    /// Live's source for the scans below: no comment lines, no inline `mod tests`, no test kits.
    fn live_code() -> Vec<String> {
        fn files(dir: &std::path::Path, into: &mut Vec<std::path::PathBuf>) {
            let mut l: Vec<_> = std::fs::read_dir(dir)
                .unwrap()
                .map(|e| e.unwrap().path())
                .collect();
            l.sort();
            for p in l {
                if p.is_dir() {
                    if p.file_name().is_some_and(|n| n != "tests") {
                        files(&p, into);
                    }
                } else if p.extension().is_some_and(|x| x == "rs") {
                    into.push(p);
                }
            }
        }
        let mut all = vec![];
        files(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut all,
        );
        let mut codes = vec![];
        for f in all {
            let name = f.file_name().unwrap().to_str().unwrap();
            if name.ends_with("_tests.rs")
                || name.ends_with("_tests_props.rs")
                || matches!(
                    name,
                    "tests.rs" | "scene_names.rs" | "testkit.rs" | "bench.rs" | "demo.rs"
                )
            {
                continue;
            }
            let text = std::fs::read_to_string(&f).unwrap();
            let lines: Vec<&str> = text.lines().collect();
            let mut code = String::new();
            for (i, l) in lines.iter().enumerate() {
                let t = l.trim_start();
                if t.starts_with("#[cfg(test)]")
                    && lines.get(i + 1..i + 3).is_some_and(|n| {
                        n.iter().any(|x| {
                            x.trim_start().starts_with("mod ") && x.trim_end().ends_with('{')
                        })
                    })
                {
                    break;
                }
                if !t.starts_with("//") {
                    code.push_str(l);
                    code.push('\n');
                }
            }
            codes.push(code);
        }
        codes
    }

    /// The literal `put("Global", "member", ..)` calls of Live's source (the scan of `lco-api`'s `parity_tests`, the part of
    /// it that reads literals).
    fn live_literal_keys() -> std::collections::BTreeSet<String> {
        let re = regex::Regex::new(r#"\bput\(\s*"([A-Z][A-Za-z0-9]*)"\s*,\s*"([a-z][a-z0-9-]*)""#)
            .unwrap();
        let mut keys = std::collections::BTreeSet::new();
        for code in live_code() {
            for c in re.captures_iter(&code) {
                keys.insert(format!("{}.{}", &c[1], &c[2]));
            }
        }
        keys
    }

    /// The globals Live puts members of through a variable (`put("Frames", k, ..)`).
    fn live_variable_globals() -> std::collections::BTreeSet<String> {
        let re = regex::Regex::new(r#"\bput\(\s*"([A-Z][A-Za-z0-9]*)"\s*,\s*[a-z]"#).unwrap();
        let mut globals = std::collections::BTreeSet::new();
        for code in live_code() {
            globals.extend(re.captures_iter(&code).map(|c| c[1].to_string()));
        }
        globals
    }

    /// E3-5d.2: the string path is gone, so a put with no typed route is dropped. Every member that Live puts by a literal
    /// call (`put("Global", "member", ..)`) has a sample value in the lists of this file, and `take` accepts it.
    #[test]
    fn every_member_live_puts_has_a_typed_route() {
        // members the samples do not cover, each with its reason (the `Live::put` call is real, the sample is not here)
        // `page_fill`'s members of `GamePage` (the DYNAMIC list): Live does not put them any more, `Spike::page` sends the
        // whole `PageView` (the typed route is `page(key, view)`, tested by the page tests, not a `take` of one member)
        let except: &[(&str, &str)] = &[
            ("GamePage", "about"),
            ("GamePage", "beat-all"),
            ("GamePage", "beat-all-text"),
            ("GamePage", "beat-extras"),
            ("GamePage", "beat-extras-text"),
            ("GamePage", "beat-main"),
            ("GamePage", "beat-main-text"),
            ("GamePage", "beat-words"),
            ("GamePage", "details"),
            ("GamePage", "game-key"),
            ("GamePage", "glance"),
            ("GamePage", "line"),
            ("GamePage", "more"),
            ("GamePage", "played-hours"),
            ("GamePage", "played-text"),
            ("GamePage", "strip"),
            ("GamePage", "sub-lines"),
            ("GamePage", "tier"),
            ("GamePage", "tiles"),
        ];
        let mut samples = vec![];
        samples.extend(live_puts());
        samples.extend(family_puts());
        samples.extend(shell_puts());
        samples.extend(shell_puts2());
        samples.extend(frames_puts());
        samples.extend(e3_5a_puts());
        samples.extend(e3_4c_puts());
        samples.extend(calib_puts());
        samples.extend(downloads_puts());
        samples.extend(mod_list_puts());
        samples.extend(mods_menu_puts());
        samples.extend(nexus_puts());
        samples.extend(captures_puts());
        // 1.23: the other members of Shaders are put through a variable (`shaders_push`); `take` has them all
        samples.push(("Shaders", "available", b(true)));
        let keys: std::collections::BTreeSet<String> =
            samples.iter().map(|(g, p, _)| format!("{g}.{p}")).collect();
        let mut scanned = live_literal_keys();
        // the members Live puts through a variable (`put("Frames", k, ..)`): lco-api's `DYNAMIC` list, in the same checks
        // (all of `Backups`, 1.54, is given over at once, typed: `backups_state`. No put by name is left there to have a route)
        let by_name = lco_api::dynamic_members::DYNAMIC.iter();
        // (`Friends`, 1.60, and `Updates`, 1.64, too)
        for (g, ms) in by_name.filter(|(g, _)| !matches!(*g, "Backups" | "Friends" | "Updates")) {
            scanned.extend(ms.iter().map(|m| format!("{g}.{m}")));
        }
        assert!(scanned.len() > 200, "the scan found {}", scanned.len());
        // what is put through a variable is only seen here when its global stands in that list (`Shaders`: `shaders_push`,
        // whose members are taken together)
        let by_variable = live_variable_globals();
        assert!(by_variable.len() > 5, "the scan found {by_variable:?}");
        let unseen: Vec<&String> = by_variable
            .iter()
            .filter(|g| {
                *g != "Shaders" && !lco_api::dynamic_members::DYNAMIC.iter().any(|d| d.0 == *g)
            })
            .collect();
        assert!(
            unseen.is_empty(),
            "Live puts members of these globals through a variable: name them by a literal or add them to DYNAMIC: {unseen:?}"
        );
        let missing: Vec<&String> = scanned
            .iter()
            .filter(|k| {
                !keys.contains(*k) && !except.iter().any(|e| format!("{}.{}", e.0, e.1) == **k)
            })
            .collect();
        assert!(missing.is_empty(), "no sample value for: {missing:?}");
        for e in except {
            let k = format!("{}.{}", e.0, e.1);
            assert!(
                scanned.contains(&k) && !keys.contains(&k),
                "{k}: the exception is stale"
            );
        }
        let mut dropped = vec![];
        for (g, p, v) in &samples {
            // a fresh typed layer for each: the samples of one global must not depend on those of another
            let (_, sp) = spike_on();
            if scanned.contains(&format!("{g}.{p}")) && !sp.take(g, p, v) {
                dropped.push(format!("{g}.{p}"));
            }
        }
        assert!(dropped.is_empty(), "no typed route for: {dropped:?}");
    }

    /// A name that is no member of its global is not taken (`Live::put` drops it with an error).
    #[test]
    fn a_name_that_is_no_member_is_not_taken() {
        let (rec, six) = spike_on();
        for (g, p) in [("Pads", "nothing"), ("Intro", "nothing"), ("Frames", "fps")] {
            assert!(!six.take(g, p, &b(true)), "{g}.{p} has no typed route");
        }
        assert!(rec.0.borrow().is_empty());
        for (g, p) in [
            ("Attract", "nothing"),
            ("Music", "nudge-volume"),
            ("Online", "nothing"),
            ("Saves", "nothing"),
            ("Profile", "nothing"),
            ("Creations", "nothing"),
            ("Motion", "dur"),
            ("System", "volume"),
            ("Session", "nothing"),
            ("Dialog", "nothing"),
            ("Toasts", "nothing"),
        ] {
            assert!(!six.take(g, p, &b(true)), "{g}.{p} stays Live's");
        }
    }

    /// A theme without the `PadTest` global: the tester's ~30 writes a second are not sent, warned or kept as errors; the
    /// state is still held for `Services`.
    #[test]
    fn a_theme_without_padtest_stays_silent() {
        struct NoPad(RefCell<usize>);
        impl Sink for NoPad {
            fn set_property(&self, g: &str, p: &str, _: Value) -> Result<(), String> {
                *self.0.borrow_mut() += 1;
                Err(format!("{g}.{p}: no such property"))
            }
            fn get_property(&self, _: &str, _: &str) -> Option<Value> {
                None
            }
            fn set_callback(&self, _: &str, _: &str, _: Callback) -> Result<(), String> {
                Ok(())
            }
        }
        let c = Rc::new(NoPad(RefCell::new(0)));
        let mut host = ApiHost::new();
        host.attach(c.clone());
        host.take_errors();
        let sp = Spike::with_host(host);
        sp.has_padtest.set(false);
        for i in 0..100 {
            assert!(sp.take("PadTest", "lx", &n(i as f64 / 100.0)));
        }
        assert_eq!(*c.0.borrow(), 0, "nothing is sent");
        assert!(sp.host.borrow_mut().take_errors().is_empty());
        assert_eq!(sp.pad_test().lx, 0.99);
        // a nothing-member is Live's
        assert!(!sp.take("PadTest", "nothing", &n(1.0)));
    }

    /// A struct as `Live::made` gives one: the contract's own blank (the mirror's default, every field there) with every
    /// field set to something that is not the default. A field the typed path drops then shows as a default on arrival.
    fn made_full(blank: Value) -> Value {
        let Value::Struct(f) = blank else {
            panic!("a blank is a struct")
        };
        let pic = Image::from_rgb8(slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(3, 2));
        Value::Struct(
            f.iter()
                .map(|(k, v)| {
                    let v = match v {
                        Value::String(_) => s(&format!("v-{k}")),
                        Value::Number(_) => n(3.0),
                        Value::Bool(_) => b(true),
                        Value::Image(_) => Value::Image(pic.clone()),
                        Value::Brush(_) => {
                            Value::Brush(Brush::SolidColor(Color::from_rgb_u8(200, 100, 50)))
                        }
                        other => other.clone(),
                    };
                    (k.to_string(), v)
                })
                .collect(),
        )
    }

    /// E3-5b.2: rows built from the contract's blanks (every field present, none left at its default) reach the host with
    /// every field. `family_puts` is built by hand (its Params rows had no `color`), this one cannot leave a field out.
    #[test]
    fn rows_built_from_the_real_blanks_arrive_whole() {
        use lco_api::value::ToValue;
        let (rec, sp) = spike_on();
        let card = made_full(lco_api::mirror::DeckCard::default().to_value());
        let mut deck = made_full(lco_api::mirror::DeckItem::default().to_value());
        if let Value::Struct(d) = &mut deck {
            d.set_field("cards".into(), rows(vec![card.clone(), card]));
        }
        // E3-5b.2b: Game (with its Badge rows), Section (with nested games) and Choice, through the Library members
        let badge = made_full(lco_api::mirror::Badge::default().to_value());
        let mut game = made_full(lco_api::mirror::Game::default().to_value());
        if let Value::Struct(g) = &mut game {
            g.set_field("badges".into(), rows(vec![badge.clone(), badge]));
        }
        let mut section = made_full(lco_api::mirror::Section::default().to_value());
        if let Value::Struct(sc) = &mut section {
            sc.set_field("games".into(), rows(vec![game.clone(), game.clone()]));
        }
        let choice = made_full(lco_api::mirror::Choice::default().to_value());
        let toast = made_full(lco_api::mirror::ToastItem::default().to_value());
        // E3-5b.2b part 3: an installed theme (with its variant and palette choices), a slot, a loader message, a hint
        let mut theme = made_full(lco_api::mirror::ThemeInfo::default().to_value());
        if let Value::Struct(t) = &mut theme {
            let c = made_full(lco_api::mirror::Choice::default().to_value());
            t.set_field("variants".into(), rows(vec![c.clone(), c.clone()]));
            t.set_field("palettes".into(), rows(vec![c]));
        }
        // E3-5b.2c part 1: an action row, an on-screen key and a row of keys (a list of keys inside the row)
        let action = made_full(lco_api::mirror::ActionItem::default().to_value());
        let key = made_full(lco_api::mirror::OskKey::default().to_value());
        let mut osk_row = made_full(lco_api::mirror::OskRow::default().to_value());
        if let Value::Struct(r) = &mut osk_row {
            r.set_field("keys".into(), rows(vec![key.clone(), key.clone()]));
        }
        let cases = [
            ("Actions", "menu", action.clone()),
            ("Actions", "pause", action.clone()),
            ("GuideMenu", "player", action.clone()),
            ("GuideMenu", "shelves", action),
            ("TextEntry", "keys", osk_row.clone()),
            ("TextEntry", "pad-grid", osk_row.clone()),
            ("TextEntry", "type-grid", osk_row),
            ("TextEntry", "side-keys", key),
            (
                "TextEntry",
                "suggestions",
                made_full(lco_api::mirror::Choice::default().to_value()),
            ),
            ("Themes", "installed", theme),
            (
                "Themes",
                "slots",
                made_full(lco_api::mirror::DropSlot::default().to_value()),
            ),
            (
                "Themes",
                "active-messages",
                made_full(lco_api::mirror::Diagnostic::default().to_value()),
            ),
            (
                "Input",
                "hints",
                made_full(lco_api::mirror::Hint::default().to_value()),
            ),
            ("Toasts", "items", toast.clone()),
            ("Toasts", "history", toast),
            ("Library", "games", game),
            ("Library", "groups", section),
            ("Library", "sorts", choice),
            (
                "Params",
                "items",
                made_full(lco_api::mirror::Param::default().to_value()),
            ),
            (
                "Artwork",
                "items",
                made_full(lco_api::mirror::ArtItem::default().to_value()),
            ),
            ("Decks", "items", deck),
        ];
        for (g, p, row) in cases {
            let v = rows(vec![row.clone()]);
            assert!(sp.take(g, p, &v), "{g}.{p} is taken");
            let had = rec.0.borrow().get(&format!("{g}.{p}")).cloned().unwrap();
            let Value::Model(m) = &had else {
                panic!("{g}.{p} is a list")
            };
            let got = m.row_data(0).unwrap();
            let (Value::Struct(a), Value::Struct(c)) = (&row, &got) else {
                panic!()
            };
            assert_eq!(a.iter().count(), c.iter().count(), "{g}.{p}: fields");
            assert!(same(&row, &got), "{g}.{p}: {row:?} became {got:?}");
        }
        // E3-5b.2b part 2: the whole structs (not lists): the splash and the dialog spec (buttons a list of words)
        let splash = made_full(lco_api::mirror::SplashInfo::default().to_value());
        let spec = full_dialog_spec();
        for (g, p, v) in [
            ("Session", "splash", splash),
            (
                "Session",
                "primary",
                made_full(lco_api::mirror::RunningInfo::default().to_value()),
            ),
            ("Dialog", "spec", spec),
        ] {
            assert!(sp.take(g, p, &v), "{g}.{p} is taken");
            let got = rec.0.borrow().get(&format!("{g}.{p}")).cloned().unwrap();
            let (Value::Struct(a), Value::Struct(c)) = (&v, &got) else {
                panic!("{g}.{p} is a struct")
            };
            assert_eq!(a.iter().count(), c.iter().count(), "{g}.{p}: fields");
            assert!(same(&v, &got), "{g}.{p}: {v:?} became {got:?}");
        }
    }

    /// E3-5b.2b: a page move puts Live's own members (`push_place` + `change`): each is one send, none is the whole state.
    #[test]
    fn a_page_move_sends_one_member_per_put() {
        let (c, sp) = tallied();
        // the first move settles the held state; every value then changes in the second
        let mv = |k: &str| {
            [
                ("action", s("push")),
                ("stack-depth", n(2.0)),
                ("can-back", b(true)),
                ("params", s(&format!("p{k}"))),
                ("page", s(&format!("pg{k}"))),
                ("route", s(&format!("r{k}"))),
                ("leaving", s(&format!("l{k}"))),
                ("previous-route", s(&format!("r{k}"))),
            ]
        };
        for (p, v) in mv("a") {
            assert!(sp.take("Nav", p, &v));
        }
        assert_eq!(
            *c.0.borrow(),
            8,
            "the first move: eight members, eight sends"
        );
        let base = *c.0.borrow();
        let second = [
            ("params", s("pb")),
            ("page", s("pgb")),
            ("route", s("rb")),
            ("leaving", s("lb")),
            ("previous-route", s("rb")),
        ];
        for (p, v) in second {
            assert!(sp.take("Nav", p, &v));
        }
        assert_eq!(*c.0.borrow() - base, 5, "five changed members, five sends");
        // a member that did not change sends nothing (the host skips an equal value)
        let base = *c.0.borrow();
        assert!(sp.take("Nav", "route", &s("rb")));
        assert_eq!(*c.0.borrow() - base, 0);
        assert!(sp.take("Lco", "scale", &n(1.5)));
        assert_eq!(*c.0.borrow() - base, 1);
        assert!(!sp.take("Nav", "zone", &s("x")), "zone is the theme's");
        assert!(!sp.take("Nav", "nothing", &s("x")));
    }

    /// Sets `Nav.action`, then from inside that set (the host is borrowed) puts a newer route and reads back.
    struct NavEcho {
        sets: RefCell<Vec<String>>,
        spike: RefCell<Option<Rc<Spike>>>,
        seen: RefCell<Vec<(Option<String>, Option<i32>)>>,
    }
    struct NavTap(Rc<NavEcho>);
    impl Sink for NavTap {
        fn set_property(&self, g: &str, p: &str, v: Value) -> Result<(), String> {
            let t = match v {
                Value::String(s) => s.to_string(),
                _ => String::new(),
            };
            self.0.sets.borrow_mut().push(format!("{g}.{p}={t}"));
            if g == "Nav" && p == "action" {
                let sp = self.0.spike.borrow().clone().unwrap();
                assert!(sp.take("Nav", "route", &s("nested")));
                assert!(sp.take("Nav", "focus-gen", &n(9.0)));
                // the host is borrowed: the instance has none of it yet, the typed layer does
                self.0
                    .seen
                    .borrow_mut()
                    .push((sp.held_nav_word("route"), sp.held_count("Nav", "focus-gen")));
            }
            Ok(())
        }
        fn get_property(&self, _: &str, _: &str) -> Option<Value> {
            None
        }
        fn set_callback(&self, _: &str, _: &str, _: Callback) -> Result<(), String> {
            Ok(())
        }
    }

    /// E3-5b.2b: Live's readbacks (`focus()` counting `focus-gen` up, `poll()` reading route, page and layer) must see a
    /// value put from inside a `changed` handler although the host is borrowed and the send is still queued.
    #[test]
    fn a_readback_sees_a_nested_put() {
        let echo = Rc::new(NavEcho {
            sets: Default::default(),
            spike: Default::default(),
            seen: Default::default(),
        });
        let mut host = ApiHost::new();
        host.attach(Rc::new(NavTap(echo.clone())));
        let sp = Rc::new(Spike::with_host(host));
        *echo.spike.borrow_mut() = Some(sp.clone());
        assert!(sp.take("Nav", "route", &s("first")));
        assert!(sp.take("Nav", "focus-gen", &n(4.0)));
        assert!(sp.take("Nav", "action", &s("push")));
        assert_eq!(
            echo.seen.borrow().as_slice(),
            [(Some("nested".to_string()), Some(9))],
            "the readback has the newer value at once"
        );
        let sets = echo.sets.borrow().clone();
        let last = |k: &str| sets.iter().rev().find(|x| x.starts_with(k)).cloned();
        assert_eq!(last("Nav.route").as_deref(), Some("Nav.route=nested"));
        assert!(sp.pending.borrow().is_empty());
        *echo.spike.borrow_mut() = None; // the cycle
    }

    /// Sets `Motion.focus-ms`, then from inside that set (the host is borrowed) puts newer values of part 2 members and reads
    /// them back the way Live does (`Live::get`).
    struct ShellTap {
        spike: RefCell<Option<Rc<Spike>>>,
        seen: RefCell<Vec<Value>>,
    }
    struct ShellSink(Rc<ShellTap>);
    impl Sink for ShellSink {
        fn set_property(&self, g: &str, p: &str, _: Value) -> Result<(), String> {
            if g == "Motion" && p == "focus-ms" {
                let sp = self.0.spike.borrow().clone().unwrap();
                assert!(sp.take("Motion", "idle", &b(true)));
                assert!(sp.take("Session", "has-running", &b(true)));
                assert!(sp.take("System", "time-text", &s("10:00")));
                assert!(sp.take("Toasts", "items", &live_put("Toasts", "items")));
                let mut seen = self.0.seen.borrow_mut();
                for (g, p) in [
                    ("Motion", "idle"),
                    ("Session", "has-running"),
                    ("System", "time-text"),
                    ("Toasts", "items"),
                ] {
                    seen.push(sp.held_shell_value(g, p).unwrap());
                }
            }
            Ok(())
        }
        fn get_property(&self, _: &str, _: &str) -> Option<Value> {
            None
        }
        fn set_callback(&self, _: &str, _: &str, _: Callback) -> Result<(), String> {
            Ok(())
        }
    }

    /// E3-5b.2b part 2: the readbacks of Motion (`idle`), Session (`has-running`), System (`time-text`) and Toasts (`items`)
    /// see a value put from inside a send while the send waits in `pending`.
    #[test]
    fn a_shell_readback_sees_a_nested_put() {
        let tap = Rc::new(ShellTap {
            spike: Default::default(),
            seen: Default::default(),
        });
        let mut host = ApiHost::new();
        host.attach(Rc::new(ShellSink(tap.clone())));
        let sp = Rc::new(Spike::with_host(host));
        *tap.spike.borrow_mut() = Some(sp.clone());
        assert!(sp.take("Motion", "focus-ms", &n(77.0)));
        let seen = tap.seen.borrow().clone();
        assert_eq!(seen.len(), 4);
        assert_eq!(seen[0], b(true));
        assert_eq!(seen[1], b(true));
        assert_eq!(seen[2], s("10:00"));
        // (two pictures that were made apart are never equal: the words are what is compared)
        let words = |v: &Value| -> Vec<(String, i32)> {
            super::forms::items_of(v)
                .iter()
                .map(|r| (text(&field(r, "text")), num(&field(r, "serial")) as i32))
                .collect()
        };
        assert_eq!(words(&live_put("Toasts", "items")), words(&seen[3]));
        assert_eq!(words(&seen[3]).len(), 1);
        assert!(sp.pending.borrow().is_empty());
        // a member nobody reads back stays the instance's
        assert!(sp.held_shell_value("Motion", "focus-ms").is_none());
        *tap.spike.borrow_mut() = None; // the cycle
    }

    /// The clock tick (`time-text` changes) sends one member; `date-text` and `clock-24h` put again unchanged send nothing.
    #[test]
    fn a_clock_tick_sends_only_the_time() {
        let (c, sp) = tallied();
        for (p, v) in [
            ("time-text", s("9:41")),
            ("date-text", s("Mon")),
            ("clock-24h", b(true)),
        ] {
            assert!(sp.take("System", p, &v));
        }
        let base = *c.0.borrow();
        for i in 0..100 {
            assert!(sp.take("System", "time-text", &s(&format!("9:{i}"))));
            assert!(sp.take("System", "date-text", &s("Mon")));
            assert!(sp.take("System", "clock-24h", &b(true)));
        }
        assert_eq!(*c.0.borrow() - base, 100, "only the time changes");
        assert_eq!(sp.system_words().time_text, "9:99");
        // clock-24h put again unchanged sends nothing
        let base = *c.0.borrow();
        assert!(sp.take("System", "clock-24h", &b(true)));
        assert_eq!(*c.0.borrow() - base, 0);
        assert!(sp.take("System", "clock-24h", &b(false)));
        assert_eq!(*c.0.borrow() - base, 1);
    }

    /// E3-5b.2b part 3: a stick moving 60 times (and the pad's `down` word) sends one member per change, never the state.
    #[test]
    fn a_stick_burst_sends_members_not_the_state() {
        let (c, sp) = tallied();
        assert!(sp.take("Input", "hints", &live_put("Input", "hints")));
        assert!(sp.take("Input", "right-stick-y", &n(0.0)));
        let base = *c.0.borrow();
        for k in 1..=60 {
            assert!(sp.take("Input", "right-stick-x", &n(k as f64 / 100.0)));
            assert!(sp.take("Input", "right-stick-y", &n(0.0)));
        }
        assert_eq!(*c.0.borrow() - base, 60, "only the moving axis is sent");
        assert!((sp.input_words().right_stick_x - 0.6).abs() < 1e-6);
        let base = *c.0.borrow();
        for k in 0..30 {
            let d = if k % 2 == 0 { "a" } else { "" };
            assert!(sp.take("Input", "down", &s(d)));
        }
        assert_eq!(
            *c.0.borrow() - base,
            30,
            "each change of `down` is one send"
        );
        assert!(sp.take("Input", "pad-battery", &n(50.0)));
        let base = *c.0.borrow();
        assert!(sp.take("Input", "pad-battery", &n(50.0)));
        assert_eq!(*c.0.borrow() - base, 0);
        assert_eq!(sp.input_words().hints.len(), 1, "the hints were kept");
    }

    /// Review fix F1: a value that is not the member's shape is not taken (Live then writes the string way, and counts it).
    #[test]
    fn a_value_of_the_wrong_shape_is_not_taken() {
        let (rec, sp) = spike_on();
        assert!(!sp.take("Nav", "stack-depth", &b(true)));
        assert!(!sp.take("Nav", "route", &n(1.0)));
        assert!(!sp.take("Nav", "can-back", &s("yes")));
        assert!(!sp.take("Lco", "features", &s("x")));
        assert!(!sp.take("Session", "splash", &s("x")));
        assert!(!sp.take("Dialog", "spec", &b(false)));
        assert!(!sp.take("Toasts", "items", &n(0.0)));
        assert!(!sp.take("Input", "down", &n(1.0)));
        assert!(!sp.take("Themes", "installed", &s("x")));
        assert!(!sp.take("Tokens", "background", &b(true)));
        assert!(rec.0.borrow().is_empty(), "nothing was sent");
        assert!(sp.take("Nav", "stack-depth", &n(2.0)));
        assert_eq!(sp.nav_words().stack_depth, 2);
    }

    /// Review fix F2 and part 3: the reads `Live::px()`, `hint_faces` and the motion step make (`Lco.screen-w`/`-h`,
    /// `design-width`/`-height`, `Input.pad-family`, `Input.hints`, `Themes.motion-scale`) see a put that waits in `pending`.
    #[test]
    fn the_px_and_hint_readbacks_see_a_nested_put() {
        struct Tap {
            spike: RefCell<Option<Rc<Spike>>>,
            seen: RefCell<Vec<Value>>,
        }
        struct Snk(Rc<Tap>);
        impl Sink for Snk {
            fn set_property(&self, g: &str, p: &str, _: Value) -> Result<(), String> {
                if g == "Lco" && p == "scale" {
                    let sp = self.0.spike.borrow().clone().unwrap();
                    assert!(sp.take("Lco", "screen-w", &n(1920.0)));
                    assert!(sp.take("Lco", "screen-h", &n(1080.0)));
                    assert!(sp.take("Lco", "design-width", &n(1280.0)));
                    assert!(sp.take("Lco", "design-height", &n(720.0)));
                    assert!(sp.take("Input", "pad-family", &s("playstation")));
                    assert!(sp.take("Input", "hints", &live_put("Input", "hints")));
                    assert!(sp.take("Themes", "motion-scale", &n(0.7)));
                    let mut seen = self.0.seen.borrow_mut();
                    for (g, p) in [
                        ("Lco", "screen-w"),
                        ("Lco", "screen-h"),
                        ("Lco", "design-width"),
                        ("Lco", "design-height"),
                        ("Input", "pad-family"),
                        ("Input", "hints"),
                        ("Themes", "motion-scale"),
                    ] {
                        seen.push(sp.held_shell_value(g, p).unwrap());
                    }
                }
                Ok(())
            }
            fn get_property(&self, _: &str, _: &str) -> Option<Value> {
                None
            }
            fn set_callback(&self, _: &str, _: &str, _: Callback) -> Result<(), String> {
                Ok(())
            }
        }
        let tap = Rc::new(Tap {
            spike: Default::default(),
            seen: Default::default(),
        });
        let mut host = ApiHost::new();
        host.attach(Rc::new(Snk(tap.clone())));
        let sp = Rc::new(Spike::with_host(host));
        *tap.spike.borrow_mut() = Some(sp.clone());
        assert!(sp.take("Lco", "scale", &n(1.5)));
        let seen = tap.seen.borrow().clone();
        assert_eq!(seen.len(), 7);
        assert_eq!(seen[0], n(1920.0));
        assert_eq!(seen[1], n(1080.0));
        assert_eq!(seen[2], n(1280.0));
        assert_eq!(seen[3], n(720.0));
        assert_eq!(seen[4], s("playstation"));
        assert!(same(&live_put("Input", "hints"), &seen[5]));
        assert_eq!(seen[6], n(0.7));
        assert!(sp.pending.borrow().is_empty());
        *tap.spike.borrow_mut() = None; // the cycle
    }

    /// The tokens keep the order Live put them in and a token put again keeps its place. (A name the theme does not have
    /// is sent all the same; the real instance refuses it and the host logs one warning. That path is not tested here:
    /// the recording sink takes any name.)
    #[test]
    fn the_tokens_are_an_ordered_name_to_value_state() {
        let (rec, sp) = spike_on();
        for (p, v) in [
            ("a", n(1.0)),
            ("b", s("Sans")),
            ("a", n(3.0)),
            (
                "c",
                Value::Brush(Brush::SolidColor(slint::Color::from_rgb_u8(9, 8, 7))),
            ),
        ] {
            assert!(sp.take("Tokens", p, &v), "{p}");
        }
        let t = sp.tokens_state();
        let names: Vec<_> = t.items.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(names, ["a", "b", "c"]);
        assert_eq!(rec.0.borrow().get("Tokens.a"), Some(&n(3.0)));
        // a value that is no token (a list) falls back to the string way
        assert!(!sp.take("Tokens", "a", &rows(vec![])));
    }

    /// One put for every member of the ten shell globals all are taken (a put that is not taken is dropped).
    #[test]
    fn at_all_none_of_the_ten_shell_globals_is_written_by_string() {
        let ten = [
            "Nav", "Lco", "Motion", "System", "Session", "Dialog", "Toasts", "Input", "Themes",
            "Tokens",
        ];
        let (_, sp) = spike_on();
        let mut put = 0;
        for (g, p, v) in live_puts().into_iter().filter(|(g, _, _)| ten.contains(g)) {
            assert!(sp.take(g, p, &v), "{g}.{p}: no typed route");
            put += 1;
        }
        assert_eq!(
            put, 85,
            "48 members of part 1-2, 22 of part 3, 3 of Input in 1.43, 1 in 1.44, 3 of Toasts and 1 of Themes in 1.49, 1 of Lco in 1.51, 1 in 1.54, 5 of System in 1.57"
        );
    }

    /// E3-5b.2c part 1: with `all` every member of the five menu globals (and the page leftovers) is taken.
    #[test]
    fn at_all_none_of_the_menu_globals_is_written_by_string() {
        let own = [
            "Actions",
            "GuideMenu",
            "TextEntry",
            "Achievements",
            "Extensions",
            "Picker",
            "GamePage",
        ];
        let new = [
            "empty-text",
            "start-line",
            "start-second",
            "fresh-text",
            "summary",
        ];
        let (_, sp) = spike_on();
        let mut put = 0;
        for (g, p, v) in live_puts().into_iter().filter(|(g, p, _)| {
            matches!(
                *g,
                "Actions" | "GuideMenu" | "TextEntry" | "Achievements" | "Extensions" | "Avatar"
            ) || (own.contains(g) && new.contains(p))
        }) {
            assert!(sp.take(g, p, &v), "{g}.{p}: no typed route");
            put += 1;
        }
        // part 2: Avatar's 12 (the three page members of 1.21 were typed before)
        // 1.25 added GuideMenu.share, share-name and all-tabs
        // 1.29 added GuideMenu.tab-start (1)
        // 1.49 added GuideMenu.cards and TextEntry.type-grid (2)
        // 1.53 added GuideMenu.foot (1)
        // 1.60 types TextEntry.done-label (1)
        // 1.62 types Extensions.tabs, tab and shown (3)
        assert_eq!(
            put,
            9 + 8 + 16 + 2 + 1 + 4 + 15 + 4 + 3 + 3 + 1 + 2 + 1 + 1 + 3
        );
    }

    /// E3-5b.2c.2b: with `all` every member of `Forms` and `Library` that Live puts is taken.
    /// (`Library.selected` and `has-selected` are not `put`s any more with `front` on: `choose` and `page_selected` send
    /// them typed. Channels came with 2c.2c: see `at_all_none_of_channels_is_written_by_string`.)
    #[test]
    fn at_all_none_of_forms_and_library_is_written_by_string() {
        let (_, sp) = spike_on();
        let mut put = 0;
        for (g, p, v) in live_puts()
            .into_iter()
            .filter(|(g, _, _)| matches!(*g, "Forms" | "Library"))
        {
            assert!(sp.take(g, p, &v), "{g}.{p}: no typed route");
            put += 1;
        }
        assert!(put >= 6, "Forms has six members");
    }

    /// E3-5b.2c.2b: a form put again with only its level changed keeps the rows model the theme holds (no `changed rows`), a
    /// form with other rows is a new model; the scalars arrive both times, and what Live reads back is the latest put.
    #[test]
    fn forms_current_keeps_its_rows_model_on_a_level_re_put() {
        let (rec, sp) = spike_on();
        let form = full_form();
        assert!(sp.take("Forms", "current", &form));
        let first = rec.0.borrow().get("Forms.current").cloned().unwrap();
        let with_field = |f: &Value, k: &str, v: Value| {
            let mut f = f.clone();
            if let Value::Struct(s) = &mut f {
                s.set_field(k.into(), v);
            }
            f
        };
        // Live's level re-put: it read the form back (the latest put), changed scalars, put it again
        let back = sp.held_shell_value("Forms", "current").unwrap();
        assert_eq!(text(&field(&back, "id")), "v-id");
        assert_eq!(items_len(&field(&back, "rows")), 2);
        let again = with_field(&with_field(&back, "level", s("sub")), "sub-row", n(5.0));
        assert!(sp.take("Forms", "current", &again));
        let second = rec.0.borrow().get("Forms.current").cloned().unwrap();
        assert!(
            field(&second, "rows") == field(&first, "rows"),
            "the rows were a new model: `changed rows` would fire"
        );
        assert_eq!(text(&field(&second, "level")), "sub");
        assert_eq!(num(&field(&second, "sub-row")), 5.0);
        // the readback sees the put at once, also while it waits
        assert_eq!(
            text(&field(
                &sp.held_shell_value("Forms", "current").unwrap(),
                "level"
            )),
            "sub"
        );
        // another form: new rows, new model
        let other = with_field(&second, "rows", rows(vec![]));
        assert!(sp.take("Forms", "current", &other));
        let third = rec.0.borrow().get("Forms.current").cloned().unwrap();
        assert!(field(&third, "rows") != field(&first, "rows"));
        assert_eq!(items_len(&field(&third, "rows")), 0);
        // a value that is no form stays Live's
        assert!(!sp.take("Forms", "current", &s("x")));
        // F5: and its readback is the instance's, not the old typed form
        assert!(sp.held_shell_value("Forms", "current").is_none());
    }
    fn items_len(v: &Value) -> usize {
        super::super::forms::items_of(v).len()
    }

    /// The readbacks of the menu family read the typed copy: the lists Live asks for, and the profile name and view title.
    #[test]
    fn a_menu_readback_sees_the_typed_copy() {
        let (_, sp) = spike_on();
        for (g, p) in [
            ("Actions", "main"),
            ("Actions", "menu-target-kind"),
            ("Actions", "menu-target-id"),
            ("TextEntry", "value"),
            ("Profile", "name"),
            ("Library", "view-title"),
        ] {
            assert!(sp.take(g, p, &live_put_or(g, p)));
            let got = sp.held_shell_value(g, p);
            assert!(got.is_some_and(|x| same(&x, &live_put_or(g, p))), "{g}.{p}");
        }
    }
    fn live_put_or(g: &str, p: &str) -> Value {
        use lco_api::value::ToValue;
        match (g, p) {
            ("Profile", "name") => s("Ada"),
            ("Library", "view-title") => s("All games"),
            ("Actions", "main") => rows(vec![made_full(
                lco_api::mirror::ActionItem::default().to_value(),
            )]),
            _ => live_put(g, p),
        }
    }

    /// `Actions.game` is put every pad step: 60 puts of the same rows after the first send nothing more; a changed list is one send.
    #[test]
    fn a_burst_of_actions_game_puts_sends_only_what_changed() {
        let (c, sp) = tallied();
        let rows_a = live_put("Actions", "game");
        assert!(sp.take("Actions", "game", &rows_a));
        let base = *c.0.borrow();
        for _ in 0..60 {
            assert!(sp.take("Actions", "game", &live_put("Actions", "game")));
        }
        assert_eq!(*c.0.borrow() - base, 0, "60 unchanged puts, 0 sends");
        let other = rows(vec![st(&[("id", s("z")), ("label", s("Z"))])]);
        assert!(sp.take("Actions", "game", &other));
        assert_eq!(*c.0.borrow() - base, 1);
    }

    /// Review note (b): a page-family put of the wrong shape is not taken (Live then writes the string and counts it).
    #[test]
    fn a_wrong_shape_page_put_is_not_taken() {
        let (rec, sp) = spike_on();
        assert!(!sp.take("Picker", "empty-text", &n(3.0)));
        assert!(!sp.take("GamePage", "start-line", &b(true)));
        assert!(!sp.take("Picker", "items", &s("not a list")));
        assert!(rec.0.borrow().is_empty());
        assert!(sp.take("Picker", "empty-text", &s("fine")));
    }

    /// Part 2, review note (a): a String where a nested list belongs, or a non-string word in a list of words, is not taken;
    /// a missing nested field (`Void`) is an empty list.
    #[test]
    fn a_wrong_nested_shape_is_not_taken() {
        let (rec, sp) = spike_on();
        let model = |v: Vec<Value>| Value::Model(slint::ModelRc::new(slint::VecModel::from(v)));
        // an OskRow whose keys is a String
        let bad_row = model(vec![st(&[("keys", s("nope"))])]);
        assert!(!sp.take("TextEntry", "pad-grid", &bad_row));
        // a list of words holding a number
        assert!(!sp.take("GuideMenu", "tabs", &model(vec![n(1.0)])));
        // an OskRow without keys is an empty row, and a good list is taken
        assert!(sp.take("TextEntry", "keys", &model(vec![st(&[])])));
        assert!(sp.take("GuideMenu", "tabs", &model(vec![s("a")])));
        // a page row whose nested list is a String
        let bad_coll = model(vec![st(&[("covers", s("x"))])]);
        assert!(!sp.take("Library", "collections", &bad_coll));
        assert!(rec.0.borrow().get("TextEntry.pad-grid").is_none());
    }

    /// A taken splash carries `line`, a taken dialog spec `progress-text` (Live derives both before `take`); the idle flag of
    /// every pad event is one send.
    #[test]
    fn a_taken_splash_and_dialog_spec_keep_their_derived_fields() {
        let (rec, sp) = spike_on();
        for (g, p, f) in [
            ("Session", "splash", "line"),
            ("Dialog", "spec", "progress-text"),
        ] {
            assert!(sp.take(g, p, &live_put(g, p)));
            let had = rec.0.borrow().get(&format!("{g}.{p}")).cloned().unwrap();
            assert_eq!(field(&had, f), s(&format!("v-{f}")), "{g}.{p}.{f}");
        }
        assert_eq!(sp.dialog_words().spec.progress_text, "v-progress-text");
        assert_eq!(sp.session_words().splash.line, "v-line");
        let (c, sp) = tallied();
        assert!(sp.take("Motion", "idle", &b(true)));
        let base = *c.0.borrow();
        for i in 0..50 {
            assert!(sp.take("Motion", "idle", &b(i % 2 == 1)));
        }
        assert_eq!(*c.0.borrow() - base, 50, "one member per pad event");
    }

    /// A burst of video frames, logo-editor drags and search keys sends one member per put (never the global's whole state),
    /// and the state keeps the rest.
    #[test]
    fn a_burst_of_family_puts_sends_members_not_states() {
        let c = Rc::new(Tally(RefCell::new(0)));
        let mut host = ApiHost::new();
        host.attach(c.clone());
        let sp = Spike::with_host(host);
        let puts = family_puts();
        let v = |g: &str, p: &str| {
            puts.iter()
                .find(|x| x.0 == g && x.1 == p)
                .unwrap()
                .2
                .clone()
        };
        // the big members first, so a burst after them would show a state send
        for (g, p) in [
            ("Search", "results"),
            ("Library", "rows"),
            ("Artwork", "items"),
            ("Decks", "items"),
        ] {
            assert!(sp.take(g, p, &v(g, p)));
        }
        let base = *c.0.borrow();
        for i in 0..1000 {
            let frame = Value::Image(Image::from_rgb8(
                slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(1 + i % 3, 2),
            ));
            assert!(sp.take("Video", "frame", &frame));
        }
        assert_eq!(*c.0.borrow() - base, 1000, "Video.frame: one send per put");
        let base = *c.0.borrow();
        for i in 0..200 {
            assert!(sp.take("LogoEditor", "line-x", &n(f64::from(i))));
            assert!(sp.take("LogoEditor", "line-y", &n(f64::from(i) + 0.5)));
            assert!(sp.take("Search", "query", &s(&format!("q{i}"))));
            assert!(sp.take("Library", "selected-row", &n(f64::from(i))));
        }
        assert_eq!(*c.0.borrow() - base, 800, "one member per put");
        assert_eq!(
            sp.search_page().results.len(),
            1,
            "the state keeps the list"
        );
        assert_eq!(sp.search_page().query, "q199");
        assert_eq!(sp.logo_editor().line_x, 199.0);
        assert_eq!(sp.library_page().selected_row, 199);
        assert!(sp.pending.borrow().is_empty());
    }

    /// `Library.selected-index` is in-out: a put always lands, also after the theme moved the instance to another value
    /// (5 put, the theme says 7, 5 put again: the instance reads 5).
    #[test]
    fn library_selected_index_lands_after_the_theme_moved_it() {
        let (rec, sp) = spike_on();
        let at = || rec.get_property("Library", "selected-index");
        assert!(sp.take("Library", "selected-index", &n(5.0)));
        assert_eq!(at(), Some(n(5.0)));
        rec.set_property("Library", "selected-index", n(7.0))
            .unwrap(); // the theme's own write
        assert!(sp.take("Library", "selected-index", &n(5.0)));
        assert_eq!(at(), Some(n(5.0)), "the same value lands again");
        assert_eq!(sp.library_page().selected_index, 5);
        // `front`'s `selected` / `has-selected` are not this word's
        assert!(!sp.take("Library", "selected", &st(&[("key", s("g"))])));
        assert!(!sp.take("Library", "has-selected", &b(true)));
    }

    /// E3-5b.2c.2b, map Surprise 12: `dress` COPIES the page's pictures into new lists, it does not pass Live's own
    /// `Page.shots` / `Page.screenshots` models through. So an edit of those models by `keep_rows` never reaches the typed
    /// `Library.selected`; with `front` on `page_selected` dresses the held detail again instead (a typed put per arrival),
    /// and the host patches its ONE `shots` and ONE `screenshots` model in place (F1), never a new list.
    #[test]
    fn dress_copies_the_page_lists_and_the_host_patches_one_shots_model_in_place() {
        use lco_api::value::ToValue;
        let pic = |w| Image::from_rgb8(slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(w, 2));
        // Live's own models, as the page hands them over
        let live_shots = Rc::new(slint::VecModel::from(vec![Value::Void]));
        let mut d = GameDetail::default();
        d.game.key = "g1".into();
        dress(&mut d, None, None, vec![None]);
        let v = d.to_value();
        let ours = field(&v, "shots");
        live_shots.push(Value::Void); // `keep_rows` edits Live's model in place
        let Value::Model(m) = &ours else { panic!() };
        assert_eq!(
            m.row_count(),
            1,
            "the typed list is a copy: Live's edit did not reach it"
        );
        assert!(
            ours != Value::Model(slint::ModelRc::from(live_shots)),
            "not Live's model"
        );
        // the sequence of `choose` then `page_art`: a hero and a shot arrive, each a typed put the theme sees
        let (rec, sp) = spike_on();
        sp.selected(d.clone());
        let first = rec.0.borrow().get("Library.selected").cloned().unwrap();
        assert_eq!(rec.0.borrow().get("Library.has-selected"), Some(&b(true)));
        // the same detail again sends nothing (Live's `d != was`)
        sp.selected(d.clone());
        let again = rec.0.borrow().get("Library.selected").cloned().unwrap();
        assert!(
            field(&again, "shots") == field(&first, "shots"),
            "an equal put made a new list"
        );
        // the art arrives: dressed again from the held detail
        let mut art = sp.selected_held().unwrap();
        dress(
            &mut art,
            Some(pic(3)),
            Some(pic(4)),
            vec![Some(pic(5)), Some(pic(6))],
        );
        assert!(sp.selected_held().as_ref() != Some(&art));
        sp.selected(art);
        let second = rec.0.borrow().get("Library.selected").cloned().unwrap();
        assert!(
            field(&second, "shots") == field(&first, "shots"),
            "the host keeps ONE shots model: the arrival patches it, the repeaters draw only the changed rows"
        );
        assert_eq!(
            items_len(&field(&first, "shots")),
            2,
            "the first value's model grew"
        );
        assert_eq!(
            items_len(&field(&first, "screenshots")),
            2,
            "same for screenshots"
        );
        assert_eq!(
            items_len(&field(&second, "shots")),
            2,
            "shots.length 1 -> 2"
        );
        assert_eq!(items_len(&field(&second, "screenshots")), 2);
        assert_eq!(b_of(&field(&field(&second, "media"), "has-hero")), true);
        assert_eq!(b_of(&field(&field(&first, "media"), "has-hero")), false);
        // what Live reads back is the latest put
        let back = sp.held_shell_value("Library", "selected").unwrap();
        assert_eq!(text(&field(&field(&back, "game"), "key")), "g1");
        assert_eq!(items_len(&field(&back, "shots")), 2);
        assert_eq!(
            sp.held_shell_value("Library", "has-selected"),
            Some(b(true))
        );
    }
    fn b_of(v: &Value) -> bool {
        flag(v.clone())
    }

    /// Live edits three lists in place (the wide slots, the pictures of a section, the decks) and puts them again: the
    /// edited rows reach the host's model, though the same model is put (its kept copy was forgotten).
    #[test]
    fn a_list_edited_in_place_reaches_the_host_when_put_again() {
        for (g, p, key, mk) in [
            ("WideCovers", "items", "has-image", false),
            ("Artwork", "items", "has-image", false),
            ("Decks", "items", "has-lip", false),
        ] {
            let (rec, sp) = spike_on();
            let model = Rc::new(slint::VecModel::from(vec![st(&[
                ("id", s("x")),
                (key, b(mk)),
            ])]));
            let list = || Value::Model(model.clone().into());
            assert!(sp.take(g, p, &list()));
            let has = || {
                let Some(Value::Model(m)) = rec.get_property(g, p) else {
                    panic!("{g}.{p} was never set")
                };
                field(&m.row_data(0).unwrap(), key)
            };
            assert_eq!(has(), b(false), "{g}");
            model.set_row_data(0, st(&[("id", s("x")), (key, b(true))]));
            assert_eq!(
                has(),
                b(false),
                "{g}: the edit alone does not reach the host"
            );
            assert!(sp.take(g, p, &list()));
            assert_eq!(has(), b(true), "{g}: put again it does");
            assert!(sp.pending.borrow().is_empty());
        }
    }

    /// The counters Live reads back and counts up come from the typed layer, even while the send
    /// waits behind a nested call.
    #[test]
    fn the_revision_counters_are_read_from_the_held_state() {
        let (_, sp) = spike_on();
        for (g, p) in [
            ("Scenery", "art-revision"),
            ("Scenery", "logo-revision"),
            ("Decks", "revision"),
            ("Params", "revision"),
        ] {
            assert_eq!(sp.held_count(g, p), Some(0), "{g}.{p}");
        }
        let held = sp.host.borrow_mut(); // a nested call: the host is borrowed, so puts queue
        assert!(sp.take("Scenery", "art-revision", &n(3.0)));
        assert!(sp.take("Params", "revision", &n(8.0)));
        assert_eq!(sp.held_count("Scenery", "art-revision"), Some(3));
        assert_eq!(sp.held_count("Params", "revision"), Some(8));
        drop(held);
    }

    /// A `changed` handler on a member of the family (`Library.selected-index`, `Picker.open` ...) may call back into the
    /// host while a put is being sent: that nested put waits and is sent after, in order.
    #[test]
    fn a_nested_family_put_waits_and_lands_in_order() {
        struct Echo {
            spike: RefCell<Option<Rc<Spike>>>,
            sets: RefCell<Vec<(String, Value)>>,
        }
        impl Sink for Echo {
            fn set_property(&self, g: &str, p: &str, v: Value) -> Result<(), String> {
                self.sets.borrow_mut().push((format!("{g}.{p}"), v.clone()));
                // the theme's `changed` handler for Picker.open puts Picker.title in answer
                if (g, p) == ("Picker", "open")
                    && let Some(sp) = self.spike.borrow().as_ref()
                {
                    assert!(sp.take("Picker", "title", &s("nested")));
                }
                Ok(())
            }
            fn get_property(&self, _: &str, _: &str) -> Option<Value> {
                None
            }
            fn set_callback(&self, _: &str, _: &str, _: Callback) -> Result<(), String> {
                Ok(())
            }
        }
        let echo = Rc::new(Echo {
            spike: RefCell::new(None),
            sets: RefCell::new(vec![]),
        });
        let mut host = ApiHost::new();
        host.attach(echo.clone());
        let sp = Rc::new(Spike::with_host(host));
        *echo.spike.borrow_mut() = Some(sp.clone());
        assert!(sp.take("Picker", "title", &s("first")));
        assert!(sp.take("Picker", "open", &b(true)));
        let order: Vec<String> = echo.sets.borrow().iter().map(|x| x.0.clone()).collect();
        assert_eq!(order, ["Picker.title", "Picker.open", "Picker.title"]);
        assert_eq!(sp.picker().title, "nested");
        assert!(sp.pending.borrow().is_empty());
        *echo.spike.borrow_mut() = None; // the cycle
    }

    /// `Channels.list` as Live builds it: `nch` channels of `nitems` items each (a game item has the 37-field game).
    fn channels_value(nch: usize, nitems: usize) -> Value {
        let game = |k: &str| {
            st(&[
                ("key", s(k)),
                ("name", s(&format!("Game {k}"))),
                ("runner-label", s("Wine")),
                ("badges", rows(vec![])),
            ])
        };
        rows(
            (0..nch)
                .map(|c| {
                    st(&[
                        ("id", s(&format!("ch{c}"))),
                        ("label", s(&format!("Channel {c}"))),
                        ("kind", s("games")),
                        ("count", n(nitems as f64)),
                        ("at", n(0.0)),
                        (
                            "items",
                            rows(
                                (0..nitems)
                                    .map(|i| {
                                        st(&[
                                            ("id", s(&format!("game:{c}-{i}"))),
                                            ("kind", s("game")),
                                            ("label", s(&format!("Item {c}-{i}"))),
                                            ("detail", s("Wine")),
                                            ("game", game(&format!("{c}-{i}"))),
                                            ("has-game", b(true)),
                                            ("enabled", b(true)),
                                        ])
                                    })
                                    .collect(),
                            ),
                        ),
                    ])
                })
                .collect(),
        )
    }
    fn with_field(v: &Value, k: &str, x: Value) -> Value {
        let mut v = v.clone();
        if let Value::Struct(st) = &mut v {
            st.set_field(k.into(), x);
        }
        v
    }
    fn on_screen(rec: &Rec) -> slint::ModelRc<Value> {
        match rec.0.borrow().get("Channels.list").cloned() {
            Some(Value::Model(m)) => m,
            _ => panic!("no Channels.list on screen"),
        }
    }

    /// E3-5b.2c.2c: Live edits a channel's `at` in place on the screen's model (`Live::at`) and then tells the spike; a put
    /// equal to the one before shows the put, not the edit. Without the tell the equal put would be skipped (the control).
    #[test]
    fn a_channel_edited_in_place_is_put_back_by_an_equal_put() {
        let (rec, sp) = spike_on();
        let put = channels_value(2, 3);
        assert!(sp.take("Channels", "list", &put));
        let m = on_screen(&rec);
        let r = m.row_data(1).unwrap();
        m.set_row_data(1, with_field(&r, "at", n(2.0)));
        assert_eq!(num(&field(&m.row_data(1).unwrap(), "at")), 2.0);
        // control: no tell, the host thinks the screen holds the put
        assert!(sp.take("Channels", "list", &put));
        assert_eq!(
            num(&field(&on_screen(&rec).row_data(1).unwrap(), "at")),
            2.0
        );
        // the tell
        sp.channels_edited();
        assert!(sp.pending.borrow().is_empty());
        assert!(sp.take("Channels", "list", &put));
        let shown = on_screen(&rec);
        assert_eq!(num(&field(&shown.row_data(1).unwrap(), "at")), 0.0);
        assert!(same(&put, &Value::Model(shown)));
    }

    /// The same for the Spotify tile: `spotify_show` replaces an item inside a channel's own items model.
    #[test]
    fn a_spotify_tile_edited_in_place_is_put_back_by_an_equal_put() {
        let (rec, sp) = spike_on();
        let put = channels_value(2, 3);
        assert!(sp.take("Channels", "list", &put));
        let m = on_screen(&rec);
        let Value::Model(items) = field(&m.row_data(0).unwrap(), "items") else {
            panic!("items")
        };
        let it = items.row_data(2).unwrap();
        items.set_row_data(2, with_field(&it, "label", s("Now playing")));
        sp.channels_edited();
        assert!(sp.take("Channels", "list", &put));
        let shown = on_screen(&rec);
        let Value::Model(items) = field(&shown.row_data(0).unwrap(), "items") else {
            panic!("items")
        };
        assert_eq!(
            text(&field(&items.row_data(2).unwrap(), "label")),
            "Item 0-2"
        );
        assert!(same(&put, &Value::Model(shown)));
    }

    /// An equal list, current and start put again with no edit in between send nothing.
    #[test]
    fn an_unchanged_channels_put_sends_nothing() {
        let (c, sp) = tallied();
        let put = channels_value(8, 30);
        assert!(sp.take("Channels", "list", &put));
        assert!(sp.take("Channels", "current", &n(3.0)));
        assert!(sp.take("Channels", "start", &n(1.0)));
        let base = *c.0.borrow();
        for _ in 0..20 {
            assert!(sp.take("Channels", "list", &channels_value(8, 30)));
            assert!(sp.take("Channels", "current", &n(3.0)));
            assert!(sp.take("Channels", "start", &n(1.0)));
        }
        assert_eq!(*c.0.borrow(), base);
        assert_eq!(sp.channels_words().current, 3);
        assert_eq!(sp.channels_words().list.len(), 8);
    }

    /// `current` goes to the member `current`, the group's `sub-current` to its own.
    #[test]
    fn channels_current_goes_through_both_member_names() {
        let (rec, sp) = spike_on();
        assert!(sp.take("Channels", "current", &n(2.0)));
        assert!(sp.take("Channels", "sub-current", &n(3.0)));
        {
            let g = rec.0.borrow();
            assert_eq!(num(g.get("Channels.current").unwrap()), 2.0);
            assert_eq!(num(g.get("Channels.sub-current").unwrap()), 3.0);
        }
        assert_eq!(sp.channels_words().current, 2);
        // a value that is not a number is not taken
        assert!(!sp.take("Channels", "current", &s("x")));
    }

    /// With `all` every member of `Channels` that Live puts is taken: the string-write line is `none`.
    #[test]
    fn at_all_none_of_channels_is_written_by_string() {
        let (_, sp) = spike_on();
        let mut put = 0;
        for (g, p, v) in live_puts().into_iter().filter(|(g, _, _)| *g == "Channels") {
            assert!(sp.take(g, p, &v), "{g}.{p}: no typed route");
            put += 1;
        }
        assert_eq!(put, 9, "the six group members and list, current, start");
    }

    /// One `Channels.list` put (8 channels x 30 items), typed (the part built from the value, then one send) (the string write it replaced is gone). By hand, release profile:
    /// `cargo test --release -p lco-nxe --lib --target-dir target/bench -- --ignored channels_list_cost --nocapture`
    #[test]
    #[ignore = "by hand, release profile"]
    fn channels_list_cost() {
        let v = channels_value(8, 30);
        let t = std::time::Instant::now();
        for _ in 0..50 {
            std::hint::black_box(menu::part_of("Channels", "list", &v));
        }
        println!("convert 8x30: {:?}", t.elapsed() / 50);
        // typed: a changed list every time (the first row's label differs), so every put is sent
        let (_, sp) = spike_on();
        let t = std::time::Instant::now();
        for i in 0..50 {
            let mut x = v.clone();
            if let Value::Model(m) = &x {
                let r = m.row_data(0).unwrap();
                m.set_row_data(0, with_field(&r, "label", s(&format!("c{i}"))));
            }
            x = v.clone();
            assert!(sp.take("Channels", "list", &x));
        }
        println!("typed put 8x30 (with the set): {:?}", t.elapsed() / 50);
        // string: what Live's own put does, a set on the instance (the recording sink here)
        let rec = Rec::default();
        let t = std::time::Instant::now();
        for _ in 0..50 {
            rec.set_property("Channels", "list", v.clone()).unwrap();
        }
        println!(
            "string put 8x30 (a set on a recorder): {:?}",
            t.elapsed() / 50
        );
    }

    /// What the conversion of a Live value into the family's typed part costs for 2000 rows (the push is measured in
    /// `lco-api`'s `e3_5b1_bench`). By hand, release profile.
    #[test]
    #[ignore = "by hand, release profile"]
    fn family_conversion_cost() {
        let pic = Image::from_rgb8(slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(2, 2));
        let row = |g: &str| -> Value {
            match g {
                "Library" => st(&[("heading", b(false)), ("group", n(0.0)), ("at", n(1.0))]),
                "Search" => st(&[
                    ("key", s("g1")),
                    ("name", s("Game One")),
                    ("tile", Value::Image(pic.clone())),
                    ("badges", rows(vec![])),
                ]),
                _ => st(&[
                    ("id", s("x")),
                    ("label", s("l")),
                    ("image", Value::Image(pic.clone())),
                ]),
            }
        };
        for (g, p) in [
            ("Library", "rows"),
            ("Search", "results"),
            ("Picker", "items"),
            ("Artwork", "items"),
            ("Decks", "items"),
        ] {
            let v = rows((0..2000).map(|_| row(g)).collect());
            let t = std::time::Instant::now();
            for _ in 0..20 {
                std::hint::black_box(page::part_of(g, p, &v));
            }
            println!("{g}.{p}: {:?} per 2000-row conversion", t.elapsed() / 20);
        }
    }

    /// The typed handlers of `front`, `select-key` and `select-row` make the one call the host has for each
    /// (`front` also does `hero_look`, inside `Live::front`: the wide picture and the backdrop follow the item).
    #[test]
    fn the_typed_handlers_make_the_calls_of_the_host() {
        let me = include_str!("e3spike/events.rs");
        for (name, call) in [
            ("front", "h.front("),
            ("select-key", "h.choose("),
            ("select-row", "h.select_row("),
        ] {
            assert!(
                me.contains(&format!("=> {call}")),
                "{name}: the typed handler calls `{call}`"
            );
        }
    }
}
