//! Every callback a theme can call, as a typed event. The wiring (`ApiHost::attach`) turns each
//! Slint callback into one of these and queues it; the app (Hub) drains the queue and acts. The
//! exhaustive `match` in the app is the compile-time guarantee that every callback of the
//! contract has an owner; `tests::every_callback_of_api_slint_is_covered` checks the other
//! direction (no callback exists in `api.slint` that is not here).
//!
//! Pure callbacks (`Lco.asset`, `Lco.icon`, `Lco.tr`, `Lco.token-color`, `Nav.recall`, `Library.find-index`,
//! `ThemeStore.get`) return values and are answered inside the wiring from shared state, so they
//! never need the app.

use super::value::FromArg;
use slint_interpreter::Value;

macro_rules! events {
    ($( $g:literal . $c:literal => $v:ident { $($a:ident : $t:ty),* } ),* $(,)?) => {
        /// A callback invocation from the theme.
        #[derive(Debug, Clone, PartialEq)]
        pub enum ApiEvent {
            $( #[doc = concat!("`", $g, ".", $c, "`")] $v { $( #[doc = "argument"] $a : $t ),* } ),*
        }
        /// Every non-pure callback: `(global, callback)`.
        pub const CALLBACKS: &[(&str, &str)] = &[ $( ($g, $c) ),* ];
        /// Every non-pure callback with the Slint type names of its arguments, in order.
        /// `contract_tests` compares this with the signatures in `api.slint`.
        #[cfg(any(test, feature = "test-support"))]
        pub const SIGNATURES: &[(&str, &str, &[&str])] =
            &[ $( ($g, $c, &[ $( <$t as FromArg>::SLINT ),* ]) ),* ];
        impl ApiEvent {
            /// Decode a callback call. `None` for an unknown callback or arguments of the wrong type.
            pub fn parse(global: &str, callback: &str, args: &[Value]) -> Option<ApiEvent> {
                match (global, callback) {
                    $( ($g, $c) => {
                        #[allow(unused_mut, unused_variables)]
                        let mut it = args.iter();
                        Some(ApiEvent::$v { $( $a: <$t as FromArg>::from_arg(it.next()?)? ),* })
                    } ),*
                    _ => None,
                }
            }
            /// `(global, callback)` of this event.
            #[cfg(any(test, feature = "test-support"))]
            pub fn source(&self) -> (&'static str, &'static str) {
                match self { $( ApiEvent::$v { .. } => ($g, $c) ),* }
            }
        }
    };
}

events! {
    "Lco"."sound" => LcoSound { slot: String },
    "Lco"."log" => LcoLog { line: String },
    "ThemeStore"."set" => ThemeStoreSet { key: String, value: String },
    "Nav"."go" => NavGo { route: String, params: String },
    "Nav"."back" => NavBack {},
    "Nav"."open-layer" => NavOpenLayer { layer: String, params: String },
    "Nav"."close-layer" => NavCloseLayer {},
    "Nav"."remember" => NavRemember { screen: String, index: i32 },
    "Nav"."step-root" => NavStepRoot { by: i32, wrap: bool },
    "Nav"."open-page" => NavOpenPage { page: String },
    "Library"."select" => LibrarySelect { index: i32 },
    "Library"."select-key" => LibrarySelectKey { key: String },
    "Library"."open-collection" => LibraryOpenCollection { id: String },
    "Library"."activate-collection" => LibraryActivateCollection { id: String },
    "Library"."select-row" => LibrarySelectRow { row: i32 },
    "Library"."select-tab" => LibrarySelectTab { index: i32 },
    "Library"."set-sort" => LibrarySetSort { sort: String },
    "Library"."cycle-sort" => LibraryCycleSort {},
    "Library"."toggle-favourite" => LibraryToggleFavourite { key: String },
    "Library"."toggle-hidden" => LibraryToggleHidden { key: String },
    "Library"."set-group" => LibrarySetGroup { group: String },
    "Library"."toggle-sort-dir" => LibraryToggleSortDir {},
    "Library"."set-range" => LibrarySetRange { field: String, min: f32, max: f32 },
    "Library"."toggle-facet" => LibraryToggleFacet { field: String, value: String },
    "Library"."remove-filter" => LibraryRemoveFilter { id: String },
    "Library"."clear-filters" => LibraryClearFilters {},
    "Library"."reroll" => LibraryReroll { section: String },
    "Library"."create-collection" => LibraryCreateCollection { name: String },
    "Library"."rename-collection" => LibraryRenameCollection { id: String },
    "Library"."delete-collection" => LibraryDeleteCollection { id: String },
    "Library"."move-collection" => LibraryMoveCollection { id: String, delta: i32 },
    "Session"."launch" => SessionLaunch { key: String, action: String },
    "Session"."stop" => SessionStop { key: String },
    "Session"."focus-running" => SessionFocusRunning { key: String },
    "Session"."cancel-launch" => SessionCancelLaunch {},
    "Session"."play" => SessionPlay { key: String },
    "Profile"."fact-next" => ProfileFactNext {},
    "Profile"."activate" => ProfileActivate { id: String },
    "Search"."begin" => SearchBegin { text: String },
    "Search"."submit" => SearchSubmit {},
    "Search"."cancel" => SearchCancel {},
    "Search"."pick-recent" => SearchPickRecent { query: String },
    "Search"."clear-recent" => SearchClearRecent {},
    "Search"."set-scope" => SearchSetScope { scope: String },
    "TextEntry"."press" => TextEntryPress { action: String },
    "TextEntry"."type" => TextEntryType { text: String },
    "TextEntry"."move-cursor" => TextEntryMoveCursor { delta: i32 },
    "TextEntry"."clear" => TextEntryClear {},
    "TextEntry"."commit" => TextEntryCommit {},
    "TextEntry"."cancel" => TextEntryCancel {},
    "Actions"."invoke" => ActionsInvoke { id: String, key: String },
    "Actions"."invoke-on" => ActionsInvokeOn { id: String, kind: String, target: String },
    "Actions"."invoke-menu" => ActionsInvokeMenu { id: String },
    "Actions"."open-sub" => ActionsOpenSub { id: String, key: String },
    "Actions"."close" => ActionsClose {},
    "Dialog"."respond" => DialogRespond { index: i32 },
    "Dialog"."cancel" => DialogCancel {},
    "Dialog"."tick" => DialogTick { on: bool },
    "Picker"."pick" => PickerPick { index: i32 },
    "Picker"."toggle" => PickerToggle { index: i32 },
    "Picker"."done" => PickerDone {},
    "Picker"."cancel" => PickerCancel {},
    "Toasts"."dismiss" => ToastsDismiss { id: String },
    "Toasts"."activate" => ToastsActivate { id: String },
    "Toasts"."press" => ToastsPress { id: String },
    "Toasts"."seen" => ToastsSeen {},
    "Toasts"."forget" => ToastsForget {},
    "Toasts"."set-quiet" => ToastsSetQuiet { on: bool },
    "Forms"."activate" => FormsActivate { row: String },
    "Forms"."set-flag" => FormsSetFlag { row: String, on: bool },
    "Forms"."set-num" => FormsSetNum { row: String, value: f32 },
    "Forms"."set-text" => FormsSetText { row: String, text: String },
    "Forms"."choose" => FormsChoose { row: String, index: i32 },
    "Forms"."toggle-choice" => FormsToggleChoice { row: String, index: i32 },
    "Forms"."choose-id" => FormsChooseId { row: String, id: String },
    "Forms"."toggle-id" => FormsToggleId { row: String, id: String },
    "Forms"."step" => FormsStep { row: String, dir: i32 },
    "Forms"."set-page" => FormsSetPage { page: i32 },
    "Forms"."reset-row" => FormsResetRow { row: String },
    "Forms"."save" => FormsSave {},
    "Forms"."revert" => FormsRevert {},
    "Themes"."apply" => ThemesApply { id: String },
    "Themes"."set-variant" => ThemesSetVariant { id: String },
    "Themes"."set-palette" => ThemesSetPalette { id: String },
    "Themes"."set-font-scale" => ThemesSetFontScale { scale: f32 },
    "Themes"."set-motion-scale" => ThemesSetMotionScale { scale: f32 },
    "Themes"."reload" => ThemesReload {},
    "Themes"."validate-all" => ThemesValidateAll {},
    "Themes"."open-params" => ThemesOpenParams { id: String },
    "Themes"."remove" => ThemesRemove { id: String },
    "Themes"."open-user-folder" => ThemesOpenUserFolder {},
    "Extensions"."set-enabled" => ExtensionsSetEnabled { id: String, enabled: bool },
    "Extensions"."activate" => ExtensionsActivate { id: String },
    "Extensions"."set-tab" => ExtensionsSetTab { index: i32 },
    "Extensions"."open-settings" => ExtensionsOpenSettings { id: String },
    "Extensions"."reload" => ExtensionsReload {},
    "Extensions"."remove" => ExtensionsRemove { id: String },
    "Extensions"."respond-consent" => ExtensionsRespondConsent { accept: bool },
    "Input"."rumble" => InputRumble { ms: i32 },
    "Video"."request" => VideoRequest { slot: String, key: String },
    "Video"."release" => VideoRelease { slot: String },
    "Panels"."activate" => PanelsActivate { panel: String, row: String },
    "Achievements"."refresh" => AchievementsRefresh {},
    "Achievements"."sign-in" => AchievementsSignIn {},
    "Achievements"."sign-in-source" => AchievementsSignInSource { id: String },
    "Stats"."set-range" => StatsSetRange { range: String },
    "Stats"."set-metric" => StatsSetMetric { metric: String },
    "Reader"."next-page" => ReaderNextPage {},
    "Reader"."prev-page" => ReaderPrevPage {},
    "Reader"."go-to" => ReaderGoTo { page: i32 },
    "Reader"."set-zoom" => ReaderSetZoom { zoom: f32 },
    "Reader"."pan" => ReaderPan { dx: f32, dy: f32 },
    "Reader"."toggle-grid" => ReaderToggleGrid {},
    "Reader"."add-mark" => ReaderAddMark {},
    "Reader"."pick-source" => ReaderPickSource { id: String },
    "Reader"."close" => ReaderClose {},
    "Attract"."next" => AttractNext {},
    "Attract"."prev" => AttractPrev {},
    "Attract"."launch" => AttractLaunch {},
    "Attract"."exit" => AttractExit {},
    // ---- theme API 1.2: the handlers are in hub_input.rs (Library, Picker, TextEntry), hub_organize.rs
    // (Presets, Manage, Rules) and hub_properties.rs (Forms). `Hub::react` ignores an event with no
    // handler (its `_` arm); `ui_api12_callbacks_have_handlers` fails on a line below with none.
    "Library"."select-in" => LibrarySelectIn { section: String, key: String },
    "Library"."select-tab-id" => LibrarySelectTabId { id: String },
    "Library"."toggle-group" => LibraryToggleGroup { section: String },
    "Library"."cycle-facet" => LibraryCycleFacet { field: String, value: String },
    "Library"."set-facet-mode" => LibrarySetFacetMode { field: String, mode: String },
    "Library"."search-facet" => LibrarySearchFacet { field: String },
    "Library"."clear-facet" => LibraryClearFacet { field: String },
    "Presets"."apply" => PresetsApply { id: String },
    "Presets"."save-new" => PresetsSaveNew {},
    "Presets"."save-as-playlist" => PresetsSaveAsPlaylist {},
    "Presets"."overwrite" => PresetsOverwrite { id: String },
    "Presets"."rename" => PresetsRename { id: String },
    "Presets"."delete" => PresetsDelete { id: String },
    "Manage"."add" => ManageAdd {},
    "Manage"."rename" => ManageRename { id: String },
    "Manage"."delete" => ManageDelete { id: String },
    "Manage"."move" => ManageMove { id: String, delta: i32 },
    "Manage"."set-flag" => ManageSetFlag { id: String, on: bool },
    "Manage"."edit" => ManageEdit { id: String },
    "Manage"."done" => ManageDone {},
    "Rules"."add-rule" => RulesAddRule { parent: String },
    "Rules"."add-group" => RulesAddGroup { parent: String, mode: String },
    "Rules"."remove" => RulesRemove { node: String },
    "Rules"."pick-field" => RulesPickField { node: String },
    "Rules"."pick-op" => RulesPickOp { node: String },
    "Rules"."edit-value" => RulesEditValue { node: String },
    "Rules"."set-mode" => RulesSetMode { node: String, mode: String },
    "Rules"."edit-sort" => RulesEditSort {},
    "Rules"."edit-limit" => RulesEditLimit {},
    "Rules"."set-name" => RulesSetName {},
    "Rules"."save" => RulesSave {},
    "Rules"."cancel" => RulesCancel {},
    "TextEntry"."pick-suggestion" => TextEntryPickSuggestion { id: String },
    "Picker"."pick-id" => PickerPickId { id: String },
    "Picker"."toggle-id" => PickerToggleId { id: String },
    "Forms"."set-page-id" => FormsSetPageId { page: String },
    "Forms"."add-pair" => FormsAddPair { row: String },
    "Forms"."remove-pair" => FormsRemovePair { row: String, pair: String },
    "Forms"."edit-pair" => FormsEditPair { row: String, pair: String, field: String },
    "Forms"."override-pair" => FormsOverridePair { row: String, pair: String },
    "Forms"."disable-pair" => FormsDisablePair { row: String, pair: String },
    // ---- theme API 1.6: handled by `Hub::art_event`
    "Online"."look" => OnlineLook { index: i32 },
    "Online"."request-consent" => OnlineRequestConsent {},
    "Online"."refresh" => OnlineRefresh {},
    "Artwork"."open" => ArtworkOpen { key: String, kind: String },
    "Artwork"."set-kind" => ArtworkSetKind { kind: String },
    "Artwork"."load-more" => ArtworkLoadMore {},
    "Artwork"."choose" => ArtworkChoose { id: String },
    "Artwork"."reset" => ArtworkReset { kind: String },
    "Artwork"."auto" => ArtworkAuto {},
    "Artwork"."close" => ArtworkClose {},
    "LogoPlaces"."set" => LogoPlacesSet { key: String, x: f32, y: f32, size: f32 },
    "LogoPlaces"."reset" => LogoPlacesReset { key: String },
    "Decks"."use" => DecksUse { deck: String, wall: String },
    "Decks"."look" => DecksLook { id: String },
    "Decks"."look-wall" => DecksLookWall { id: String },
    "Saves"."look" => SavesLook { key: String },
    "Saves"."back-up" => SavesBackUp { key: String },
    "Saves"."restore" => SavesRestore { key: String, id: String },
    "Saves"."back-up-all" => SavesBackUpAll {},
    "Music"."watch" => MusicWatch { on: bool },
    "Music"."toggle" => MusicToggle {},
    "Music"."next" => MusicNext {},
    "Music"."previous" => MusicPrevious {},
    "Music"."shuffle" => MusicShuffle {},
    "Music"."repeat" => MusicRepeat {},
    "Music"."seek" => MusicSeek { seconds: i32 },
    "Music"."set-volume" => MusicSetVolume { volume: f32 },
    "Music"."activate" => MusicActivate { index: i32 },
    "Music"."close" => MusicClose {},
    "Channels"."select" => ChannelsSelect { channel: i32, at: i32 },
    "Channels"."front" => ChannelsFront { at: i32 },
    "Channels"."activate" => ChannelsActivate { id: String },
    "Channels"."options" => ChannelsOptions { id: String },
    "Channels"."place" => ChannelsPlace { channel: String, id: String, to: i32 },
    "Channels"."leave-out" => ChannelsLeaveOut { channel: String, id: String },
    "Channels"."put-back" => ChannelsPutBack { channel: String },
    "Avatar"."react" => AvatarReact { place: String, what: String },
    "Avatar"."turn" => AvatarTurn { place: String, by: f32 },
    "Avatar"."look" => AvatarLook { place: String, x: f32, y: f32 },
    "Avatar"."notice" => AvatarNotice { place: String, what: String },
    "Avatar"."gaze" => AvatarGaze { place: String, x: f32, y: f32, on: bool },
    "Avatar"."more-presets" => AvatarMorePresets {},
    "Avatar"."choose" => AvatarChoose { id: String },
    "Avatar"."activate-card" => AvatarActivateCard { id: String },
    "Avatar"."cycle-face" => AvatarCycleFace { place: String, by: i32 },
    "Creations"."forget" => CreationsForget { id: String },
    // ---- theme API 1.10
    "Params"."preview" => ParamsPreview { key: String, value: String },
    "LogoPlaces"."set-at" => LogoPlacesSetAt { key: String, pin: i32, x: f32, y: f32, ax: f32, ay: f32, size: f32 },
    "Intros"."open-section" => IntrosOpenSection { index: i32 },
    "Intros"."use" => IntrosUse { index: i32 },
    "Intros"."remove" => IntrosRemove { index: i32 },
    "Intros"."watch" => IntrosWatch { index: i32 },
    "Intros"."seen" => IntrosSeen { index: i32 },
    "Pads"."identify" => PadsIdentify { id: String },
    "Pads"."move" => PadsMove { id: String, to: i32 },
    // ---- theme API 1.12
    "Frames"."select" => FramesSelect { index: i32 },
    "Frames"."pick" => FramesPick { index: i32 },
    "Frames"."remove" => FramesRemove { index: i32 },
    "Frames"."clear-picks" => FramesClearPicks {},
    // ---- theme API 1.21 (the sessions page's drill-down)
    "Frames"."enter" => FramesEnter { index: i32 },
    "Frames"."leave" => FramesLeave {},
    "Frames"."cursor" => FramesCursor { index: i32 },
    // ---- theme API 1.23 (the shader pre-compiler)
    "Shaders"."refresh" => ShadersRefresh {},
    "Shaders"."set-tab" => ShadersSetTab { index: i32 },
    "Shaders"."select" => ShadersSelect { index: i32 },
    "Shaders"."act" => ShadersAct { what: String },
    // ---- theme API 1.54 (the page "saves")
    "Backups"."refresh" => BackupsRefresh {},
    "Backups"."set-tab" => BackupsSetTab { index: i32 },
    "Backups"."select" => BackupsSelect { index: i32 },
    "Backups"."act" => BackupsAct { what: String },
    // ---- theme API 1.60 (Steam's friends)
    "Friends"."key" => FriendsKey { key: String },
    "Friends"."select" => FriendsSelect { index: i32 },
    "Friends"."set-tab" => FriendsSetTab { index: i32 },
    "Friends"."act" => FriendsAct { what: String },
    "Friends"."chat-room" => FriendsChatRoom { steps: i32 },
    "Updates"."key" => UpdatesKey { key: String },
    "Updates"."select" => UpdatesSelect { index: i32 },
    "Updates"."press" => UpdatesPress { index: i32 },
    // ---- theme API 1.30 (the download queue)
    "Downloads"."refresh" => DownloadsRefresh {},
    "Downloads"."select" => DownloadsSelect { index: i32 },
    "Downloads"."act" => DownloadsAct { what: String },
    // ---- theme API 1.38 (the mods of a game as a list)
    "ModList"."refresh" => ModListRefresh {},
    "ModList"."select" => ModListSelect { index: i32 },
    "ModList"."act" => ModListAct { what: String },
    // ---- theme API 1.40 (the Mods menu of a game)
    "ModsMenu"."refresh" => ModsMenuRefresh {},
    "ModsMenu"."step-tab" => ModsMenuStepTab { by: i32 },
    "ModsMenu"."step-sub" => ModsMenuStepSub { by: i32 },
    "ModsMenu"."set-tab" => ModsMenuSetTab { index: i32 },
    "ModsMenu"."set-sub" => ModsMenuSetSub { index: i32 },
    "ModsMenu"."select" => ModsMenuSelect { index: i32 },
    "ModsMenu"."act" => ModsMenuAct { what: String },
    // ---- theme API 1.39 (the small menu of a row of the guide)
    "GuideMenu"."menu-close" => GuideMenuMenuClose {},
    // ---- theme API 1.35 (the hot settings of the guide)
    "GuideMenu"."nudge" => GuideMenuNudge { id: String, dir: i32 },
    // ---- theme API 1.42 (the Captures page)
    "Gallery"."move-by" => GalleryMoveBy { x: i32, y: i32 },
    "Gallery"."turn" => GalleryTurn { by: i32 },
    "Gallery"."select" => GallerySelect { index: i32 },
    "Gallery"."set-kind" => GallerySetKind { index: i32 },
    "Gallery"."next-game" => GalleryNextGame {},
    "Gallery"."nudge" => GalleryNudge { by: i32 },
    "Gallery"."act" => GalleryAct { what: String },
    // ---- theme API 1.34 (the Share tab: captures and the Save gameplay dropdown)
    "Captures"."nudge" => CapturesNudge { by: i32 },
    "Captures"."act" => CapturesAct { what: String },
    "GuideMenu"."share-drop" => GuideMenuShareDrop { what: String },
    "Nexus"."refresh" => NexusRefresh {},
    "Nexus"."set-tab" => NexusSetTab { index: i32 },
    "Nexus"."select" => NexusSelect { index: i32 },
    "Nexus"."select-file" => NexusSelectFile { index: i32 },
    "Nexus"."act" => NexusAct { what: String },
    "Nexus"."search" => NexusSearch { words: String },
    // ---- theme API 1.33 (the Mods slot)
    "GamePage"."open-mods" => GamePageOpenMods {},
    // ---- theme API 1.49 (a game's page on Home)
    "GamePage"."look" => GamePageLook { key: String },
    // ---- theme API 1.13
    "Modes"."look" => ModesLook { key: String },
    "Modes"."use" => ModesUse { key: String, id: String },
    "Modes"."save" => ModesSave { key: String, name: String },
    "Modes"."remove" => ModesRemove { key: String, id: String },
    "Modes"."put-back" => ModesPutBack { key: String },
    // ---- theme API 1.14
    "GuidePages"."activate" => GuidePagesActivate { row: i32 },
    "GuidePages"."activate-cell" => GuidePagesActivateCell { row: i32, cell: i32 },
    "GuidePages"."pointed" => GuidePagesPointed { row: i32, cell: i32 },
    "GuidePages"."key" => GuidePagesKey { key: String },
    // ---- theme API 1.26 (the stick calibration wizard)
    "Calibration"."activate" => CalibrationActivate { index: i32 },
    "Calibration"."pointed" => CalibrationPointed { index: i32 },
    "Calibration"."key" => CalibrationKey { key: String },
    // ---- theme API 1.17
    "LogoEditor"."finish" => LogoEditorFinish { what: String },
    // ---- theme API 1.18 (the console has no browser bar: the overlay host answers these)
    "Browser"."go" => BrowserGo { url: String },
    "Browser"."back" => BrowserBack {},
    "Browser"."forward" => BrowserForward {},
    "Browser"."reload" => BrowserReload {},
    "Browser"."stop" => BrowserStop {},
    "Browser"."home" => BrowserHome {},
    "Browser"."tab-new" => BrowserTabNew {},
    "Browser"."tab-select" => BrowserTabSelect { id: String },
    "Browser"."tab-close" => BrowserTabClose { id: String },
    "Browser"."edit-url" => BrowserEditUrl {},
    "Browser"."type-in-page" => BrowserTypeInPage {},
    "Browser"."close" => BrowserClose {},
    // 1.19
    "Browser"."zoom-step" => BrowserZoomStep { step: i32 },
    // 1.21 (the Hub answers these with nothing: only NXE calls them)
    "Params"."set" => ParamsSet { key: String, id: String },
    "Themes"."step-font-scale" => ThemesStepFontScale { dir: i32, wrap: bool },
    "Themes"."step-motion-scale" => ThemesStepMotionScale { dir: i32, wrap: bool },
    "Music"."nudge-volume" => MusicNudgeVolume { dir: i32 },
    // 1.21 (the settings form's drill-down; the Hub answers press and back with -1 and the others with nothing)
    "Forms"."press" => FormsPress { index: i32 },
    "Forms"."back" => FormsBack {},
    "Forms"."nudge" => FormsNudge { index: i32, dir: i32 },
    "Forms"."look" => FormsLook { index: i32 },
    // 1.21 (the logo editor's moves; only NXE calls them: the Hub does nothing)
    "LogoEditor"."nudge" => LogoEditorNudge { dx: i32, dy: i32, repeating: bool },
    "LogoEditor"."glide" => LogoEditorGlide {},
    "LogoEditor"."stick" => LogoEditorStick { x: f32, y: f32 },
    "LogoEditor"."drag" => LogoEditorDrag { dx: f32, dy: f32 },
    "LogoEditor"."reset-place" => LogoEditorResetPlace {},
    "LogoEditor"."toggle-all" => LogoEditorToggleAll {},
    "LogoEditor"."save" => LogoEditorSave {},
}

/// Callbacks that return a value and are answered by the wiring itself.
#[cfg(any(test, feature = "test-support"))]
pub const PURE_CALLBACKS: &[(&str, &str)] = &[
    ("Lco", "asset"),
    ("Lco", "icon"),
    ("Lco", "tr"),
    ("Nav", "recall"),
    ("Library", "find-index"),
    ("ThemeStore", "get"),
    ("Lco", "token-color"),
    ("LogoPlaces", "place-of"),
    ("Avatar", "frame-of"),
    ("Lco", "has"),
    ("Lco", "asset-source"),
    ("Lco", "font"),
    ("Params", "color-of"),
    ("Params", "num-of"),
    ("Params", "flag-of"),
    ("Params", "text-of"),
    ("Decks", "find"),
    ("Params", "options-of"),
    // 1.21: a struct argument and a bool answer: the Hub does nothing and answers false
    ("LogoEditor", "frame"),
    ("LogoEditor", "grow"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_decodes_arguments_by_position() {
        let ev = ApiEvent::parse(
            "Library",
            "move-collection",
            &[Value::String("c1".into()), Value::Number(-1.0)],
        );
        assert_eq!(
            ev,
            Some(ApiEvent::LibraryMoveCollection {
                id: "c1".into(),
                delta: -1
            })
        );
        let ev = ApiEvent::parse(
            "Forms",
            "set-flag",
            &[Value::String("r".into()), Value::Bool(true)],
        );
        assert_eq!(
            ev,
            Some(ApiEvent::FormsSetFlag {
                row: "r".into(),
                on: true
            })
        );
        assert_eq!(
            ApiEvent::parse("Nav", "back", &[]),
            Some(ApiEvent::NavBack {})
        );
    }

    #[test]
    fn wrong_arity_or_type_is_none_not_a_panic() {
        assert_eq!(
            ApiEvent::parse("Nav", "go", &[Value::String("home".into())]),
            None
        );
        assert_eq!(
            ApiEvent::parse("Nav", "go", &[Value::Number(1.0), Value::Number(2.0)]),
            None
        );
        assert_eq!(ApiEvent::parse("Nav", "nope", &[]), None);
        assert_eq!(ApiEvent::parse("Nope", "go", &[]), None);
    }

    #[test]
    fn source_round_trips_for_every_callback() {
        // every (global, callback) pair is unique, and the pure ones are not in the list
        let mut seen = std::collections::HashSet::new();
        for p in CALLBACKS {
            assert!(seen.insert(*p), "duplicate {p:?}");
            assert!(!PURE_CALLBACKS.contains(p));
        }
        assert_eq!(ApiEvent::NavBack {}.source(), ("Nav", "back"));
        assert_eq!(
            ApiEvent::ThemeStoreSet {
                key: String::new(),
                value: String::new()
            }
            .source(),
            ("ThemeStore", "set")
        );
    }
}
