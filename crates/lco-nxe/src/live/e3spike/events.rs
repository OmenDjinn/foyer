// SPDX-License-Identifier: GPL-3.0-only
//! E3-5c: the callbacks of the theme, typed. A callback Live answers is decoded with `ApiEvent::parse` (by the signature in
//! `api.slint`) and answered here by one dispatch, `answer`, inside the same Slint callback (same frame, no queue, no
//! timer). Each arm calls what the closure of `answers.rs` calls, with the same clamps, casts and constant arguments, in
//! the same order of side effects. Since E3-5d.2 this is the only path: `answers.rs` keeps just the pure closures (the ones
//! that return a value), and `Spike::install` sets the typed answer for every pair of `ANSWERED`.
//!
//! The match has no `_` arm: an event added to `lco_api::events` is a compile error here until someone decides who answers
//! it. The events Live does not answer are in the one `not yet` arm at the end, which is what E3-5e reads.
//!
use super::*;
use lco_api::events::ApiEvent as E;
use lco_core::notices::Ask;

/// Every callback of the theme that `answer` answers (the ones that return nothing; the 20 pure ones are Live's closures in
/// `answers.rs`). `tests::the_table_is_what_live_registers` keeps this and `answers.rs` apart.
pub(super) const ANSWERED: &[(&str, &str)] = &[
    ("Actions", "close"),
    ("Actions", "invoke"),
    ("Actions", "invoke-menu"),
    ("Actions", "invoke-on"),
    ("Artwork", "choose"),
    ("Artwork", "load-more"),
    ("Artwork", "reset"),
    ("Artwork", "set-kind"),
    ("Attract", "exit"),
    ("Attract", "launch"),
    ("Attract", "next"),
    ("Attract", "prev"),
    ("Avatar", "activate-card"),
    ("Avatar", "choose"),
    ("Avatar", "cycle-face"),
    ("Avatar", "gaze"),
    ("Avatar", "look"),
    ("Avatar", "more-presets"),
    ("Avatar", "notice"),
    ("Avatar", "react"),
    ("Avatar", "turn"),
    ("Calibration", "activate"),
    ("Calibration", "key"),
    ("Calibration", "pointed"),
    ("Captures", "act"),
    ("Captures", "nudge"),
    ("Gallery", "move-by"),
    ("Gallery", "turn"),
    ("Gallery", "select"),
    ("Gallery", "set-kind"),
    ("Gallery", "next-game"),
    ("Gallery", "nudge"),
    ("Gallery", "act"),
    ("Backups", "refresh"),
    ("Backups", "set-tab"),
    ("Backups", "select"),
    ("Backups", "act"),
    ("Friends", "key"),
    ("Friends", "select"),
    ("Friends", "set-tab"),
    ("Friends", "act"),
    ("Friends", "chat-room"),
    ("Updates", "key"),
    ("Updates", "select"),
    ("Updates", "press"),
    ("Channels", "activate"),
    ("Channels", "front"),
    ("Channels", "leave-out"),
    ("Channels", "options"),
    ("Channels", "place"),
    ("Channels", "put-back"),
    ("Channels", "select"),
    ("Creations", "forget"),
    ("Dialog", "cancel"),
    ("Dialog", "respond"),
    ("Dialog", "tick"),
    ("Downloads", "act"),
    ("Downloads", "refresh"),
    ("Downloads", "select"),
    ("Extensions", "activate"),
    ("Extensions", "open-settings"),
    ("Extensions", "reload"),
    ("Extensions", "remove"),
    ("Extensions", "respond-consent"),
    ("Extensions", "set-enabled"),
    ("Extensions", "set-tab"),
    ("Forms", "activate"),
    ("Forms", "back"),
    ("Forms", "choose"),
    ("Forms", "choose-id"),
    ("Forms", "look"),
    ("Forms", "nudge"),
    ("Forms", "press"),
    ("Forms", "reset-row"),
    ("Forms", "revert"),
    ("Forms", "save"),
    ("Forms", "set-flag"),
    ("Forms", "set-page"),
    ("Forms", "set-page-id"),
    ("Forms", "step"),
    ("Forms", "toggle-choice"),
    ("Forms", "toggle-id"),
    ("Frames", "clear-picks"),
    ("Frames", "cursor"),
    ("Frames", "enter"),
    ("Frames", "leave"),
    ("Frames", "pick"),
    ("Frames", "remove"),
    ("Frames", "select"),
    ("GamePage", "look"),
    ("GamePage", "open-mods"),
    ("GuideMenu", "nudge"),
    ("GuidePages", "activate"),
    ("GuidePages", "activate-cell"),
    ("GuidePages", "key"),
    ("GuidePages", "pointed"),
    ("GuideMenu", "share-drop"),
    ("GuideMenu", "menu-close"),
    ("Intros", "open-section"),
    ("Intros", "remove"),
    ("Intros", "seen"),
    ("Intros", "use"),
    ("Intros", "watch"),
    ("Lco", "log"),
    ("Lco", "sound"),
    ("Library", "activate-collection"),
    ("Library", "clear-facet"),
    ("Library", "clear-filters"),
    ("Library", "cycle-facet"),
    ("Library", "cycle-sort"),
    ("Library", "open-collection"),
    ("Library", "remove-filter"),
    ("Library", "search-facet"),
    ("Library", "select"),
    ("Library", "select-in"),
    ("Library", "select-key"),
    ("Library", "select-row"),
    ("Library", "select-tab"),
    ("Library", "select-tab-id"),
    ("Library", "set-facet-mode"),
    ("Library", "set-group"),
    ("Library", "set-range"),
    ("Library", "set-sort"),
    ("Library", "toggle-facet"),
    ("Library", "toggle-group"),
    ("Library", "toggle-sort-dir"),
    ("LogoEditor", "drag"),
    ("LogoEditor", "finish"),
    ("LogoEditor", "glide"),
    ("LogoEditor", "nudge"),
    ("LogoEditor", "reset-place"),
    ("LogoEditor", "save"),
    ("LogoEditor", "stick"),
    ("LogoEditor", "toggle-all"),
    ("LogoPlaces", "reset"),
    ("LogoPlaces", "set-at"),
    ("Nexus", "act"),
    ("Nexus", "refresh"),
    ("Nexus", "search"),
    ("Nexus", "select"),
    ("Nexus", "select-file"),
    ("Nexus", "set-tab"),
    ("Shaders", "act"),
    ("Shaders", "refresh"),
    ("Shaders", "select"),
    ("Shaders", "set-tab"),
    ("ModsMenu", "act"),
    ("ModsMenu", "refresh"),
    ("ModsMenu", "select"),
    ("ModsMenu", "set-sub"),
    ("ModsMenu", "set-tab"),
    ("ModsMenu", "step-sub"),
    ("ModsMenu", "step-tab"),
    ("ModList", "act"),
    ("ModList", "refresh"),
    ("ModList", "select"),
    ("Modes", "look"),
    ("Modes", "put-back"),
    ("Modes", "remove"),
    ("Modes", "save"),
    ("Modes", "use"),
    ("Manage", "add"),
    ("Manage", "edit"),
    ("Manage", "rename"),
    ("Music", "activate"),
    ("Music", "close"),
    ("Music", "next"),
    ("Music", "nudge-volume"),
    ("Music", "previous"),
    ("Music", "repeat"),
    ("Music", "seek"),
    ("Music", "set-volume"),
    ("Music", "shuffle"),
    ("Music", "toggle"),
    ("Music", "watch"),
    ("Nav", "back"),
    ("Nav", "close-layer"),
    ("Nav", "go"),
    ("Nav", "open-layer"),
    ("Nav", "open-page"),
    ("Nav", "remember"),
    ("Online", "look"),
    ("Online", "refresh"),
    ("Online", "request-consent"),
    ("Pads", "identify"),
    ("Pads", "move"),
    ("Panels", "activate"),
    ("Params", "preview"),
    ("Params", "set"),
    ("Picker", "cancel"),
    ("Picker", "done"),
    ("Picker", "pick"),
    ("Picker", "pick-id"),
    ("Picker", "toggle"),
    ("Picker", "toggle-id"),
    ("Presets", "apply"),
    ("Presets", "delete"),
    ("Presets", "overwrite"),
    ("Presets", "rename"),
    ("Presets", "save-as-playlist"),
    ("Presets", "save-new"),
    ("Profile", "activate"),
    ("Profile", "fact-next"),
    ("Saves", "back-up"),
    ("Saves", "back-up-all"),
    ("Saves", "look"),
    ("Saves", "restore"),
    ("Search", "begin"),
    ("Search", "cancel"),
    ("Search", "submit"),
    ("Session", "cancel-launch"),
    ("Session", "focus-running"),
    ("Session", "launch"),
    ("Session", "play"),
    ("Session", "stop"),
    ("TextEntry", "cancel"),
    ("TextEntry", "clear"),
    ("TextEntry", "commit"),
    ("TextEntry", "move-cursor"),
    ("TextEntry", "pick-suggestion"),
    ("TextEntry", "press"),
    ("TextEntry", "type"),
    ("ThemeStore", "set"),
    ("Themes", "apply"),
    ("Themes", "open-params"),
    ("Themes", "open-user-folder"),
    ("Themes", "set-font-scale"),
    ("Themes", "set-motion-scale"),
    ("Themes", "set-variant"),
    ("Themes", "step-font-scale"),
    ("Themes", "step-motion-scale"),
    ("Rules", "cancel"),
    ("Rules", "edit-limit"),
    ("Rules", "edit-sort"),
    ("Rules", "pick-field"),
    ("Rules", "save"),
    ("Rules", "set-mode"),
    ("Rules", "set-name"),
    ("Toasts", "activate"),
    ("Toasts", "dismiss"),
    ("Toasts", "forget"),
    ("Toasts", "press"),
    ("Toasts", "seen"),
    ("Toasts", "set-quiet"),
    ("Video", "release"),
    ("Video", "request"),
];

/// The answer to a call whose arguments do not decode: void, but -1 ("nothing pressed") for the two that return an
/// index, so a theme never reads 0 and jumps to the first row (`settings.slint` jumps to the index it gets).
pub(super) fn undecoded(g: &str, n: &str) -> Value {
    match (g, n) {
        ("Forms", "press") | ("Forms", "back") => Value::Number(-1.0),
        _ => Value::Void,
    }
}

/// A count or an index the way the closures clamp it: `num(..).max(0.0) as usize`.
fn ix(i: i32) -> usize {
    i.max(0) as usize
}

/// An event nobody answers yet (the stub of `live.rs` says the same).
fn not_yet(ev: &E) {
    tracing::debug!("{ev:?}: not in NXE yet");
}

/// The answer to one callback of the theme, at once. A callback that returns a value (`Forms.press`, `Forms.back`) gives it;
/// the others give `Value::Void`. Holds no borrow of Live's state across a Live method.
pub(super) fn answer(h: &Rc<Live>, ev: E) -> Value {
    match ev {
        // ---- Attract
        E::AttractNext {} => h.attract_called("next"),
        E::AttractPrev {} => h.attract_called("prev"),
        E::AttractLaunch {} => h.attract_called("launch"),
        E::AttractExit {} => h.attract_called("exit"),
        // ---- the guide's Controller order page
        E::GuidePagesKey { key } => h.guide_page_key(&key),
        E::GuidePagesActivate { row } => h.order_activate(ix(row), 0),
        E::GuidePagesActivateCell { row, cell } => h.order_activate(ix(row), ix(cell)),
        E::GuidePagesPointed { row, cell } => h.order_pointed(ix(row), ix(cell)),
        // ---- the stick calibration wizard (1.26)
        E::CalibrationKey { key } => h.calib_key(&key),
        E::CalibrationActivate { index } => h.calib_activate(ix(index)),
        E::CalibrationPointed { index } => h.calib_pointed(ix(index)),
        // ---- Music
        E::MusicToggle {} => h.spotify_do("toggle", 0.0),
        E::MusicNext {} => h.spotify_do("next", 0.0),
        E::MusicPrevious {} => h.spotify_do("previous", 0.0),
        E::MusicShuffle {} => h.spotify_do("shuffle", 0.0),
        E::MusicRepeat {} => h.spotify_do("repeat", 0.0),
        E::MusicSeek { seconds } => h.spotify_do("seek", f64::from(seconds)),
        E::MusicActivate { index } => h.spotify_do("play", f64::from(index)),
        E::MusicSetVolume { volume } => h.spotify_do("volume", f64::from(volume)),
        E::MusicClose {} => h.spotify_do("close", 0.0),
        E::MusicNudgeVolume { dir } => {
            let to = lco_core::ui_words::nudged_volume(num(&h.get("Music", "volume")), dir);
            h.spotify_do("volume", to);
        }
        // the host reads the player whether or not a theme shows it, so watching changes nothing
        E::MusicWatch { .. } => {}
        // ---- the store of intros is gone (`Intros.available` is false): the user's own are on their page of the settings
        E::IntrosOpenSection { .. }
        | E::IntrosUse { .. }
        | E::IntrosRemove { .. }
        | E::IntrosWatch { .. }
        | E::IntrosSeen { .. } => {}
        // ---- the sessions of PresentMon
        E::FramesSelect { index } => h.frames_select(i64::from(index)),
        E::FramesPick { index } => h.frames_pick(i64::from(index)),
        E::FramesRemove { index } => h.frames_remove(i64::from(index)),
        E::FramesEnter { index } => h.frames_enter(i64::from(index)),
        E::FramesLeave {} => h.frames_leave(),
        E::FramesCursor { index } => h.frames_cursor(i64::from(index)),
        E::FramesClearPicks {} => h.frames_clear_picks(),
        // ---- the save backups of a game
        E::SavesLook { key } => {
            h.saves_look(&key);
        }
        E::SavesBackUp { key } => h.saves_back_up(&key),
        E::SavesRestore { key, id } => h.saves_put_back(&key, &id),
        E::SavesBackUpAll {} => h.saves_back_up_all(),
        // ---- the shader pre-compiler
        E::ShadersRefresh {} => h.shaders_refresh(),
        E::ShadersSetTab { index } => h.shaders_set_tab(i64::from(index)),
        E::ShadersSelect { index } => h.shaders_select(i64::from(index)),
        E::ShadersAct { what } => h.shaders_act(&what),
        // ---- the download queue (1.30)
        E::DownloadsRefresh {} => h.downloads_refresh(),
        E::DownloadsSelect { index } => h.downloads_select(i64::from(index)),
        E::DownloadsAct { what } => h.downloads_act(&what),
        // ---- the Mods menu of a game (1.40)
        E::ModsMenuRefresh {} => h.mods_menu_refresh(),
        E::ModsMenuStepTab { by } => h.mods_menu_step_tab(i64::from(by)),
        E::ModsMenuStepSub { by } => h.mods_menu_step_sub(i64::from(by)),
        E::ModsMenuSetTab { index } => h.mods_menu_set_tab(i64::from(index)),
        E::ModsMenuSetSub { index } => h.mods_menu_set_sub(i64::from(index)),
        E::ModsMenuSelect { index } => h.mods_menu_select(i64::from(index)),
        E::ModsMenuAct { what } => h.mods_menu_act(&what),
        // ---- the mods of a game (1.38)
        E::ModListRefresh {} => h.modman_refresh(),
        E::ModListSelect { index } => h.modman_select(i64::from(index)),
        E::ModListAct { what } => h.modman_act(&what),
        // ---- Nexus Mods (1.31)
        E::NexusRefresh {} => h.nexus_refresh(),
        E::NexusSetTab { index } => h.nexus_set_tab(i64::from(index)),
        E::NexusSelect { index } => h.nexus_select(i64::from(index)),
        E::NexusSelectFile { index } => h.nexus_select_file(i64::from(index)),
        E::NexusAct { what } => h.nexus_act(&what),
        E::NexusSearch { words } => h.nexus_search(&words),
        // ---- the graphics modes of a game
        E::ModesLook { key } => h.modes_look(&key),
        E::ModesUse { key, id } => {
            h.modes_invoke(&format!("modes.use:{id}"), &key);
        }
        E::ModesRemove { key, id } => {
            h.modes_invoke(&format!("modes.rm:{id}"), &key);
        }
        E::ModesSave { key, name } => h.modes_save(&key, &name),
        E::ModesPutBack { key } => {
            h.modes_invoke("modes.undo", &key);
        }
        // ---- sounds and the log
        E::LcoSound { slot } => h.sound(&slot),
        E::LcoLog { line } => tracing::info!("theme: {line}"),
        // ---- the hot settings of the guide (1.35)
        E::GuideMenuNudge { id, dir } => h.hot_nudge(&id, dir),
        // ---- the small menu of a row of the guide (1.39)
        E::GuideMenuMenuClose {} => h.guide_menu_close(),
        // ---- parameters
        // a live preview of a choice: only the backdrop has one; "" puts the saved one back
        E::ParamsPreview { key, value } => {
            if let Some((key, id)) = lco_core::params_preview::rule(&key, &value) {
                h.put("Params", "preview-key", s(&key));
                h.put("Params", "preview-id", s(&id));
            }
        }
        // keep one choice of a select parameter, or "true" or "false" of a toggle (1.57); what it does not offer, or what is saved, is ignored
        E::ParamsSet { key, id } => {
            if h.offers(&key, &id) && h.value(&key).as_deref() != Some(id.as_str()) {
                h.accept();
                h.set_param(&key, &id);
            }
        }
        E::ThemeStoreSet { key, value } => h.keep_word("store", &key, &value),
        // ---- ways
        E::NavRemember { screen, index } => {
            h.memory.borrow_mut().insert(screen, index);
        }
        E::NavGo { route, params } => {
            h.accept();
            h.go(&route, &params, "");
        }
        E::NavOpenPage { page } => {
            if h.pages().contains(&page) {
                h.accept();
                h.go("home", "", &page);
            }
        }
        E::NavBack {} => h.back_pressed(),
        E::NavOpenLayer { layer, params } => h.open_layer(&layer, &params),
        E::NavCloseLayer {} => {
            if !h.more_back() {
                h.sound("close");
                h.close_layer();
            }
        }
        // ---- channels
        E::ChannelsSelect { channel, at } => {
            h.select(i64::from(channel), i64::from(at));
            h.hero_look();
        }
        E::ChannelsFront { at } => h.front(i64::from(at)),
        E::ChannelsActivate { id } => h.activate(&id),
        // 1.60: a friend has a menu, too
        E::ChannelsOptions { id } if id.starts_with(super::super::friends::MENU) => {
            h.open_layer("context-menu", &id);
        }
        E::ChannelsOptions { id } => {
            if let Some(i) = h.item(&id)
                && field(&i, "has-game") == b(true)
            {
                h.open_layer("context-menu", &text(&field(&field(&i, "game"), "key")));
            }
        }
        E::ChannelsPlace { channel, id, to } => h.channel_place(&channel, &id, to),
        E::ChannelsLeaveOut { channel, id } => h.channel_leave_out(&channel, &id),
        E::ChannelsPutBack { channel } => h.channel_put_back(&channel),
        // ---- games
        E::SessionLaunch { key, .. } => h.launch(&key),
        E::SessionStop { key } => h.ask_stop(&key),
        E::SessionFocusRunning { key } => h.return_to_game(Some(&key)),
        // A on a game of Home or Collections: go back to it when it runs, else start it
        E::SessionPlay { key } => h.launch(&key),
        E::SessionCancelLaunch {} => h.call_off(),
        // ---- the profile
        E::ProfileFactNext {} => h.fact_turn(),
        E::ProfileActivate { id } => {
            if id == "continue" {
                h.profile_continue();
            }
        }
        // ---- menus
        E::ActionsInvoke { id, key } => {
            if !h.game_action_greyed(&id) {
                h.invoke(&id, &key);
            }
        }
        // a row of the open menu: the host knows what the menu is about (`lco_core::ui_words::menu_call`)
        E::ActionsInvokeMenu { id } => {
            let kind = text(&h.get("Actions", "menu-target-kind"));
            let target = text(&h.get("Actions", "menu-target-id"));
            let sel = text(&field(&field(&h.get("Library", "selected"), "game"), "key"));
            match lco_core::ui_words::menu_call(&id, &kind, &target, &sel) {
                lco_core::ui_words::MenuCall::Invoke { id, key } => h.invoke(&id, &key),
                lco_core::ui_words::MenuCall::InvokeOn { id, target, .. } => h.invoke(&id, &target),
            }
        }
        E::ActionsInvokeOn { id, target, .. } => h.invoke(&id, &target),
        E::ActionsClose {} => h.close_layer(),
        // ---- artwork, online, the logo
        E::ArtworkSetKind { kind } => h.art_section_of(&kind),
        E::ArtworkChoose { id } => h.art_choose(&id),
        E::ArtworkReset { kind } => h.art_reset(&kind),
        E::ArtworkLoadMore {} => h.art_more(),
        E::OnlineRefresh {} => h.page_refresh(),
        // the online switch is NXE's own setting (Customization, Game page): nothing to ask in a window
        E::OnlineRequestConsent {} => {}
        E::OnlineLook { index } => h.page_look(index),
        E::LogoEditorFinish { what } => h.logo_finish(&what),
        E::LogoEditorNudge { dx, dy, repeating } => h.logo_nudge(dx, dy, repeating),
        E::LogoEditorGlide {} => h.logo_glide(),
        E::LogoEditorStick { x, y } => h.logo_stick(f64::from(x), f64::from(y)),
        E::LogoEditorDrag { dx, dy } => h.logo_drag(f64::from(dx), f64::from(dy)),
        E::LogoEditorResetPlace {} => h.logo_reset_place(),
        E::LogoEditorToggleAll {} => h.logo_toggle_all(),
        E::LogoEditorSave {} => h.logo_save(),
        E::LogoPlacesReset { key } => h.logo_reset(&key),
        E::LogoPlacesSetAt {
            key,
            pin,
            x,
            y,
            ax,
            ay,
            size,
        } => h.logo_set_at(
            &key,
            i64::from(pin),
            f64::from(x),
            f64::from(y),
            f64::from(ax),
            f64::from(ay),
            f64::from(size),
        ),
        // ---- controllers
        E::PadsIdentify { id } => h.pads_identify(&id),
        E::PadsMove { id, to } => h.pads_move(&id, i64::from(to)),
        // ---- the library
        E::LibrarySelect { index } => h.choose_at(ix(index)),
        E::LibrarySelectKey { key } => h.choose(&key),
        E::LibrarySelectIn { key, .. } => h.choose(&key),
        E::LibraryOpenCollection { id } => {
            h.accept();
            h.open_collection(&id);
        }
        E::LibraryActivateCollection { id } => h.activate_collection(&id),
        E::LibrarySelectTabId { id } => h.show_tab(&id),
        E::LibrarySelectTab { index } => {
            let id = usize::try_from(index).ok();
            let id = id.and_then(|i| h.tabs.borrow().get(i).cloned());
            if let Some(id) = id {
                h.show_tab(&id);
            }
        }
        E::LibrarySelectRow { row } => h.select_row(i64::from(row)),
        E::LibrarySetSort { sort } => {
            if h.org_on() {
                h.org_do(|o| lco_org::set_sort(o, &sort));
            } else {
                h.sort.borrow_mut().0 = sort;
                h.show_view();
            }
        }
        E::LibraryCycleSort {} => {
            h.sound("accept");
            if h.org_on() {
                h.org_do(lco_org::cycle_sort);
                return Value::Void;
            }
            let next = match h.sort.borrow().0.as_str() {
                "name" => "last_played",
                "last_played" => "playtime",
                _ => "name",
            };
            h.sort.borrow_mut().0 = next.into();
            h.show_view();
        }
        E::LibraryToggleSortDir {} => {
            if h.org_on() {
                h.org_do(lco_org::toggle_sort_dir);
            } else {
                let d = h.sort.borrow().1;
                h.sort.borrow_mut().1 = !d;
                h.show_view();
            }
        }
        E::LibrarySetGroup { group } => {
            // the brain's own list of groups when it is there (it refuses without an engine: then the view's own)
            let done = h.org_on() && h.org_do(|o| lco_org::set_group(o, &group)).unwrap_or(false);
            if !done {
                *h.group.borrow_mut() = group;
                h.show_view();
            }
        }
        E::LibraryToggleGroup { section } => {
            if h.org_on() {
                h.org_do(|o| lco_org::toggle_group(o, &section));
            } else {
                h.refuse("Closing a group does not work in NXE yet.");
            }
        }
        // ---- the filter layer (E3-5e.3): the brain of lco-org, made when the first of these arrives
        E::LibrarySetRange { field, min, max } => {
            h.org_do(|o| lco_org::set_range(o, &field, f64::from(min), f64::from(max)));
        }
        E::LibraryToggleFacet { field, value } => {
            h.org_do(|o| lco_org::cycle_facet(o, &field, &value, true));
        }
        E::LibraryCycleFacet { field, value } => {
            h.org_do(|o| lco_org::cycle_facet(o, &field, &value, false));
        }
        E::LibrarySetFacetMode { field, mode } => {
            h.org_do(|o| lco_org::set_facet_mode(o, &field, &mode));
        }
        E::LibrarySearchFacet { field } => {
            h.org_do(|o| lco_org::search_facet(o, &field));
        }
        E::LibraryClearFacet { field } => {
            h.org_do(|o| lco_org::clear_facet(o, &field));
        }
        E::LibraryRemoveFilter { id } => {
            h.org_do(|o| lco_org::remove_chip(o, &id));
        }
        E::LibraryClearFilters {} => {
            h.org_do(lco_org::clear_filters);
        }
        E::PresetsApply { id } => {
            h.org_do(|o| lco_org::apply_preset(o, &id));
        }
        E::PresetsSaveNew {} => {
            h.org_do(lco_org::ask_new_preset);
        }
        // E3-5e.4: a console playlist of the filter, as on the Hub (pinned, with an Undo)
        E::PresetsSaveAsPlaylist {} => {
            h.org_do(|o| lco_org::playlist_ask_new(o, true));
        }
        E::ManageAdd {} => {
            h.org_do(lco_org::manage_add);
        }
        E::ManageRename { id } => {
            h.org_do(|o| lco_org::manage_rename(o, &id));
        }
        E::ManageEdit { id } => {
            h.org_do(|o| lco_org::manage_edit(o, &id));
        }
        E::RulesPickField { node } => {
            h.org_do(|o| lco_org::rules_pick_field(o, &node));
        }
        E::RulesSetMode { node, mode } => {
            h.org_do(|o| lco_org::rules_set_mode(o, &node, &mode));
        }
        E::RulesEditSort {} => {
            h.org_do(lco_org::rules_edit_sort);
        }
        E::RulesEditLimit {} => {
            h.org_do(lco_org::rules_edit_limit);
        }
        E::RulesSetName {} => {
            h.org_do(lco_org::rules_set_name);
        }
        E::RulesSave {} => {
            h.org_do(lco_org::rules_save);
        }
        E::RulesCancel {} => {
            h.org_do(lco_org::rules_cancel);
        }
        E::ToastsActivate { .. } => h.org_undo_run(),
        E::PresetsOverwrite { id } => {
            h.org_do(|o| lco_org::overwrite_preset(o, &id));
        }
        E::PresetsRename { id } => {
            h.org_do(|o| lco_org::ask_rename_preset(o, &id));
        }
        E::PresetsDelete { id } => {
            h.org_do(|o| lco_org::ask_delete_preset(o, &id));
        }
        // ---- search and typing
        E::SearchBegin { text: t } => h.search(&t),
        E::SearchCancel {} => {
            h.sound("back");
            h.put("Search", "query", s(""));
            h.find("");
            h.search_words();
            h.back();
        }
        E::SearchSubmit {} => h.commit(),
        E::TextEntryPress { action } => h.press(&action),
        E::TextEntryType { text: t } => h.typed(&t),
        E::TextEntryMoveCursor { delta } => {
            let d = i64::from(delta);
            if let Some(e) = h.entry.borrow_mut().as_mut() {
                e.move_by(d);
            }
            h.show_entry();
        }
        E::TextEntryClear {} => {
            if let Some(e) = h.entry.borrow_mut().as_mut() {
                e.value.clear();
                e.cursor = 0;
            }
            h.sound("back-layer");
            h.show_entry();
        }
        E::TextEntryPickSuggestion { id } => h.pick_suggestion(&id),
        E::TextEntryCommit {} => h.commit(),
        E::TextEntryCancel {} => h.cancel_entry(),
        // ---- questions, notices, pickers
        // the captures strip and the Save gameplay dropdown (1.34)
        E::CapturesNudge { by } => h.captures_nudge(by),
        // the Captures page (1.42)
        E::GalleryMoveBy { x, y } => h.gallery_move(x, y),
        E::GalleryTurn { by } => h.gallery_turn(by),
        E::GallerySelect { index } => h.gallery_select(index),
        E::GallerySetKind { index } => h.gallery_set_kind(index),
        E::GalleryNextGame {} => h.gallery_next_game(),
        E::GalleryNudge { by } => h.gallery_nudge(by),
        E::GalleryAct { what } => h.gallery_act(&what),
        // the page of the save backups (1.54)
        E::BackupsRefresh {} => h.backups_refresh(),
        E::BackupsSetTab { index } => h.backups_tab(index),
        E::BackupsSelect { index } => h.backups_select(index),
        E::BackupsAct { what } => h.backups_act(&what),
        // Steam's friends (1.60)
        E::FriendsKey { key } => h.friends_key(&key),
        E::FriendsSelect { index } => h.friends_select(index),
        E::FriendsSetTab { index } => h.friends_tab(index),
        E::FriendsAct { what } => h.friends_act(&what),
        E::FriendsChatRoom { steps } => h.friends_room(steps),
        E::UpdatesKey { key } => h.update_page_key(&key),
        E::UpdatesSelect { index } => h.update_page_select(index),
        E::UpdatesPress { index } => h.update_page_press(index, true),
        E::CapturesAct { what } => h.captures_act(&what),
        E::GuideMenuShareDrop { what } => h.captures_drop(&what),
        E::DialogRespond { index } => h.answered(i64::from(index)),
        E::DialogTick { on } => h.dialog_ticked(on),
        // B and Escape on a question: the one decision of which button answers (`lco_core::ui_words::dialog_cancel`)
        E::DialogCancel {} => {
            let spec = h.get("Dialog", "spec");
            let n = match field(&spec, "buttons") {
                Value::Model(m) => m.row_count(),
                _ => 0,
            };
            let kind = text(&field(&spec, "kind"));
            let cancel = num(&field(&spec, "cancel-index")) as i64;
            if let Some(i) = lco_core::ui_words::dialog_cancel(cancel, n, &kind) {
                h.answered(i as i64);
            }
        }
        // a press on a toast: its own action when it has a label for one, else it goes
        E::ToastsPress { id } => {
            let label = match h.get("Toasts", "items") {
                Value::Model(m) => (0..m.row_count())
                    .filter_map(|i| m.row_data(i))
                    .find(|t| text(&field(t, "id")) == id)
                    .map(|t| text(&field(&t, "action-label")))
                    .unwrap_or_default(),
                _ => String::new(),
            };
            match lco_core::ui_words::toast_press(&label) {
                lco_core::ui_words::Press::Dismiss => {
                    h.put("Toasts", "items", rows(vec![]));
                }
                lco_core::ui_words::Press::Activate => {
                    if let Some(c) = h.c()
                        && let Err(e) =
                            c.invoke_global("Toasts", "activate", &[Value::String(id.into())])
                    {
                        tracing::warn!("Toasts.activate: {e}");
                    }
                }
            }
        }
        E::ToastsDismiss { .. } => {
            h.org_undo.borrow_mut().take();
            h.put("Toasts", "items", rows(vec![]));
        }
        // 1.49: the list of what came by itself (a theme without `[notices]` has none)
        E::ToastsSeen {} => h.notices_ask(Ask::Seen),
        E::ToastsForget {} => {
            h.accept();
            h.notices_ask(Ask::Forget);
        }
        E::ToastsSetQuiet { on } => {
            h.accept();
            h.notices_ask(Ask::Quiet(on));
        }
        // E3-5e.4: a list of the filter layer's editors (a rule's field, operator or value, a sort, a field's type)
        E::PickerPick { index } if h.org_owns_picker() => {
            let i = ix(index);
            if let Value::Model(m) = h.get("Picker", "items")
                && let Some(c) = m.row_data(i)
            {
                h.org_picked(&text(&field(&c, "id")));
            }
        }
        E::PickerPickId { id } if h.org_owns_picker() => {
            h.org_picked(&id);
        }
        E::PickerCancel {} if h.org_owns_picker() => {
            h.org_pick_cancelled();
        }
        E::PickerPick { .. } | E::PickerPickId { .. } | E::PickerDone {} | E::PickerCancel {} => {
            h.chosen.borrow_mut().take();
            h.sound("close");
            h.close_layer();
        }
        E::PickerToggle { index } => {
            let i = ix(index);
            if let Value::Model(m) = h.get("Picker", "items")
                && let Some(c) = m.row_data(i)
            {
                h.toggled(&text(&field(&c, "id")));
            }
        }
        E::PickerToggleId { id } => h.toggled(&id),
        // ---- forms
        E::FormsSetPage { page } => h.form_set_page(ix(page)),
        E::FormsSetPageId { page } => h.form_set_page_id(&page),
        E::FormsSetFlag { row, on } => {
            h.accept();
            h.form_set(&row, if on { "true" } else { "false" });
        }
        E::FormsChoose { row, index } => h.form_take(&row, ix(index)),
        E::FormsChooseId { row, id } => {
            h.accept();
            if h.on_layout() {
                h.layout_choose_id(&row, &id);
            }
        }
        E::FormsToggleId { row, id } => {
            if h.on_layout() {
                h.layout_toggle_id(&row, &id);
            }
        }
        E::FormsToggleChoice { row, index } => {
            h.sound("list-click");
            h.saves_check(&row, ix(index));
            h.show_form();
        }
        E::FormsStep { row, dir } => h.form_step(&row, f64::from(dir)),
        E::FormsActivate { row } => h.form_pressed(&row),
        E::FormsSave {} => h.form_save(),
        // the drill-down of a form: these two give the row or level the theme stands at
        E::FormsPress { index } => return n(h.form_press(index) as f64),
        E::FormsBack {} => return n(h.form_back() as f64),
        E::FormsNudge { index, dir } => h.form_nudge(index, dir),
        E::FormsLook { index } => h.form_look(index),
        E::FormsResetRow { row } => {
            if h.on_layout() {
                h.layout_reset_row(&row);
            } else if h.on_launch() {
                h.launch_reset(&row);
            }
        }
        E::FormsRevert {} => {
            if h.on_layout() {
                h.layout_redraw();
            } else {
                h.form_close();
                h.show_form();
            }
        }
        // ---- the look
        E::ThemesApply { id } => h.take_theme(&id),
        E::ThemesSetVariant { id } => {
            if h.backdrop_ids().contains(&id) {
                h.accept();
                h.set_param("backdrop", &id);
            }
        }
        E::ThemesOpenParams { .. } => {
            h.accept();
            h.go("settings", h.own_params_page().unwrap_or(""), "");
        }
        E::ThemesOpenUserFolder {} => {
            h.accept();
            h.open_folder();
        }
        // (NXE has one text size and says so)
        E::ThemesSetFontScale { scale } => h.text_size_set(f64::from(scale)),
        E::ThemesStepFontScale { dir, wrap } => h.text_size_step(dir, wrap),
        E::ThemesStepMotionScale { dir, wrap } => {
            let was = num(&h.get("Themes", "motion-scale"));
            let to = lco_core::ui_words::step_motion_scale(was, dir, wrap);
            h.accept();
            h.keep("motion", toml::Value::Float(to));
            h.tokens();
            h.gates();
        }
        E::ThemesSetMotionScale { scale } => {
            h.accept();
            h.keep("motion", toml::Value::Float(f64::from(scale)));
            h.tokens();
            h.gates();
        }
        // ---- avatars
        E::AvatarReact { place, what } => {
            if let Some(v) = h.avatar.get() {
                v.called(ME, "react", &[s(&place), s(&what)]);
            }
        }
        E::AvatarTurn { place, by } => {
            if let Some(v) = h.avatar.get() {
                v.called(ME, "turn", &[s(&place), n(f64::from(by))]);
            }
        }
        E::AvatarLook { place, x, y } => {
            if let Some(v) = h.avatar.get() {
                v.called(ME, "look", &[s(&place), n(f64::from(x)), n(f64::from(y))]);
            }
        }
        E::AvatarNotice { place, what } => {
            if let Some(v) = h.avatar.get() {
                v.called(ME, "notice", &[s(&place), s(&what)]);
            }
        }
        E::AvatarGaze { place, x, y, on } => {
            if let Some(v) = h.avatar.get() {
                v.called(
                    ME,
                    "gaze",
                    &[s(&place), n(f64::from(x)), n(f64::from(y)), Value::Bool(on)],
                );
            }
        }
        E::AvatarMorePresets {} => {
            h.accept();
            if let Some(v) = h.avatar.get() {
                v.called(ME, "more-presets", &[]);
            }
        }
        E::AvatarActivateCard { id } => h.avatar_card_activate(&id),
        E::AvatarCycleFace { place, by } => h.avatar_cycle_face(&place, by),
        E::CreationsForget { id } => {
            h.accept();
            h.forget_avatar(&[s(&id)]);
        }
        E::AvatarChoose { id } => {
            h.accept();
            h.take_avatar(&[s(&id)]);
        }
        // E3-5f.5: the extension host (started when the page opens); the Hub answers the consent reply and the panel
        // activation with nothing too: the question is the console's own box
        E::ExtensionsSetEnabled { id, enabled } => h.ext_set_enabled(&id, enabled),
        E::ExtensionsActivate { id } => h.ext_activate(&id),
        E::ExtensionsOpenSettings { id } => h.ext_open_settings(&id),
        E::ExtensionsReload {} => h.ext_reload(),
        E::ExtensionsSetTab { index } => h.ext_set_tab(index),
        E::ExtensionsRemove { id } => h.ext_remove(&id),
        E::ExtensionsRespondConsent { .. } => {}
        // ---- 1.33: the Mods slot and a mod manager's page
        E::PanelsActivate { panel, row } => h.panels_activate(&panel, &row),
        E::GamePageOpenMods {} => h.mods_open_front(),
        // ---- 1.49: a game's page on Home, and a trailer there
        E::GamePageLook { key } => h.page_rest(&key),
        E::VideoRequest { slot, key } => h.film_ask(&slot, &key),
        E::VideoRelease { slot } => h.film_let(&slot),
        // not yet: begin
        // the events no closure of `answers.rs` answers: the stub of `live.rs` says "not in NXE yet" for them
        ev @ (E::NavStepRoot { .. }
        | E::LibraryToggleFavourite { .. }
        | E::LibraryToggleHidden { .. }
        | E::LibraryReroll { .. }
        | E::LibraryCreateCollection { .. }
        | E::LibraryRenameCollection { .. }
        | E::LibraryDeleteCollection { .. }
        | E::LibraryMoveCollection { .. }
        | E::SearchPickRecent { .. }
        | E::SearchClearRecent {}
        | E::SearchSetScope { .. }
        | E::ActionsOpenSub { .. }
        | E::FormsSetNum { .. }
        | E::FormsSetText { .. }
        | E::FormsAddPair { .. }
        | E::FormsRemovePair { .. }
        | E::FormsEditPair { .. }
        | E::FormsOverridePair { .. }
        | E::FormsDisablePair { .. }
        | E::ThemesSetPalette { .. }
        | E::ThemesReload {}
        | E::ThemesValidateAll {}
        | E::ThemesRemove { .. }
        | E::InputRumble { .. }
        | E::AchievementsRefresh {}
        | E::AchievementsSignIn {}
        | E::AchievementsSignInSource { .. }
        | E::StatsSetRange { .. }
        | E::StatsSetMetric { .. }
        | E::ReaderNextPage {}
        | E::ReaderPrevPage {}
        | E::ReaderGoTo { .. }
        | E::ReaderSetZoom { .. }
        | E::ReaderPan { .. }
        | E::ReaderToggleGrid {}
        | E::ReaderAddMark {}
        | E::ReaderPickSource { .. }
        | E::ReaderClose {}
        | E::ManageDelete { .. }
        | E::ManageMove { .. }
        | E::ManageSetFlag { .. }
        | E::ManageDone {}
        | E::RulesAddRule { .. }
        | E::RulesAddGroup { .. }
        | E::RulesRemove { .. }
        | E::RulesPickOp { .. }
        | E::RulesEditValue { .. }
        | E::ArtworkOpen { .. }
        | E::ArtworkAuto {}
        | E::ArtworkClose {}
        | E::LogoPlacesSet { .. }
        | E::DecksUse { .. }
        | E::DecksLook { .. }
        | E::DecksLookWall { .. }
        | E::BrowserGo { .. }
        | E::BrowserBack {}
        | E::BrowserForward {}
        | E::BrowserReload {}
        | E::BrowserStop {}
        | E::BrowserHome {}
        | E::BrowserTabNew {}
        | E::BrowserTabSelect { .. }
        | E::BrowserTabClose { .. }
        | E::BrowserEditUrl {}
        | E::BrowserTypeInPage {}
        | E::BrowserClose {}
        | E::BrowserZoomStep { .. }) => not_yet(&ev),
        // not yet: end
    }
    Value::Void
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    type Pair = (String, String);

    fn pair(g: &str, n: &str) -> Pair {
        (g.to_string(), n.to_string())
    }

    /// The string literals of `src` in order (no escapes in the registrations).
    fn lits(src: &str) -> Vec<String> {
        src.split('"')
            .skip(1)
            .step_by(2)
            .map(String::from)
            .collect()
    }

    /// Every callback `answers.rs` registers with `on("Global", "name", ..)` or `on("Global", q, ..)` in a `for` loop
    /// (the names of the loop header), read from its text.
    fn registered() -> BTreeSet<Pair> {
        let src = include_str!("../answers.rs");
        let mut out = BTreeSet::new();
        let mut at = 0;
        while let Some(i) = src[at..].find("on(").map(|i| i + at) {
            at = i + 3;
            if src[..i]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_')
            {
                continue;
            }
            let rest = src[at..].trim_start();
            let Some(rest) = rest.strip_prefix('"') else {
                continue;
            };
            let Some((g, rest)) = rest.split_once('"') else {
                continue;
            };
            let rest = rest.trim_start().strip_prefix(',').unwrap().trim_start();
            if let Some(rest) = rest.strip_prefix('"') {
                let (n, _) = rest.split_once('"').unwrap();
                out.insert(pair(g, n));
            } else {
                // `on("G", q, ..)` inside the nearest `for .. in [ .. ] {` before it
                let head = src[..i].rfind("for ").unwrap();
                let header = &src[head..i];
                let list = &header[header.find(" in ").unwrap()..header.rfind(']').unwrap()];
                let tuples = header[..header.find(" in ").unwrap()].contains('(');
                if tuples {
                    for part in list.split('(').skip(1) {
                        out.insert(pair(g, &lits(part)[0]));
                    }
                } else {
                    for n in lits(list) {
                        out.insert(pair(g, &n));
                    }
                }
            }
        }
        out
    }

    fn answered() -> BTreeSet<Pair> {
        ANSWERED.iter().map(|(g, n)| pair(g, n)).collect()
    }

    fn all_callbacks() -> BTreeSet<Pair> {
        lco_api::events::CALLBACKS
            .iter()
            .map(|(g, n)| pair(g, n))
            .collect()
    }

    /// The `ApiEvent` variant `ApiEvent::parse` makes of a pair, by trying Slint-shaped arguments (a string, a number or a
    /// bool each) from the fewest up: the signature decides, so the shortest list that decodes is the signature's.
    fn variant(g: &str, n: &str) -> Option<String> {
        for len in 0..=7u32 {
            for code in 0..3u32.pow(len) {
                let args: Vec<Value> = (0..len)
                    .map(|k| match code / 3u32.pow(k) % 3 {
                        0 => s("x"),
                        1 => Value::Number(1.0),
                        _ => Value::Bool(true),
                    })
                    .collect();
                if let Some(ev) = ApiEvent::parse(g, n, &args) {
                    let d = format!("{ev:?}");
                    return Some(d.split([' ', '{']).next().unwrap().to_string());
                }
            }
        }
        None
    }

    /// The variants of the `not yet` arm, read from this file's text.
    fn not_yet_variants() -> BTreeSet<String> {
        let src = include_str!("events.rs");
        let begin = src.find(concat!("// not yet", ": begin")).unwrap();
        let end = src.find(concat!("// not yet", ": end")).unwrap();
        src[begin..end]
            .split("E::")
            .skip(1)
            .map(|t| {
                t.chars()
                    .take_while(|c| c.is_alphanumeric())
                    .collect::<String>()
            })
            .collect()
    }

    /// What `answers.rs` registers now is only the pure closures (they return a value): none is answered by the typed
    /// layer, none is a callback of `CALLBACKS`; every callback of `CALLBACKS` is answered (`ANSWERED`) or in the not-yet arm.
    #[test]
    fn the_table_is_what_live_registers() {
        let reg = registered();
        let table = answered();
        assert_eq!(table.len(), ANSWERED.len(), "no pair twice");
        assert!(reg.is_disjoint(&table), "{:?}", reg.intersection(&table));
        let cb = all_callbacks();
        assert!(reg.is_disjoint(&cb), "{:?}", reg.intersection(&cb));
        assert!(table.is_subset(&cb));
        assert_eq!((table.len(), reg.len()), (246, 20));
        let not_yet = not_yet_variants();
        for (g, n) in cb.difference(&table) {
            let v = variant(g, n).unwrap_or_else(|| panic!("{g}.{n} does not decode"));
            assert!(
                not_yet.contains(&v),
                "{g}.{n} = {v} is neither answered nor in the not-yet arm"
            );
        }
    }

    /// For each answered pair, `ApiEvent::parse` of Slint-shaped arguments is `Some` and its arm is not the `not yet` one;
    /// each other callback is the `not yet` arm (so adding a variant is a compile error until it is placed).
    #[test]
    fn answered_pairs_decode_and_the_rest_are_not_yet() {
        let not_yet = not_yet_variants();
        for (g, n) in ANSWERED {
            let v = variant(g, n).unwrap_or_else(|| panic!("{g}.{n} does not decode"));
            assert!(!not_yet.contains(&v), "{g}.{n} = {v} is in the not-yet arm");
        }
        let table = answered();
        let rest: BTreeSet<_> = all_callbacks().difference(&table).cloned().collect();
        assert_eq!(rest.len(), 67);
        let variants: BTreeSet<_> = rest.iter().map(|(g, n)| variant(g, n).unwrap()).collect();
        assert_eq!(variants, not_yet);
        // 246 answered events (the three of Updates, 1.64, Extensions.activate, 1.62, the five of Friends, 1.60, Dialog.tick, 1.59, the four of Backups, 1.54, GamePage.look and the two of Video, 1.49, with the two of the library's tabs, the three of the list of notices and the three that arrange a channel; the three of the captures, 1.34, GuideMenu.nudge, 1.35, the three of ModList, 1.38, and
        // GuideMenu.menu-close, 1.39, the seven of ModsMenu, 1.40, the seven of Gallery, 1.42, and Extensions.set-tab, 1.62, are the last), one arm each (more than one pair is never the same variant)
        let ans: BTreeSet<_> = ANSWERED
            .iter()
            .map(|(g, n)| variant(g, n).unwrap())
            .collect();
        assert_eq!(ans.len(), 246);
    }

    /// The decoded numbers are what the closures made of the same Slint numbers: the clamps and casts (`ix`, `i64::from`,
    /// `f64::from`, `i.max(0)`) give the same value for every whole number a theme can send.
    #[test]
    fn the_decoded_numbers_equal_the_closures() {
        let ev = |g: &str, n: &str, a: &[Value]| ApiEvent::parse(g, n, a);
        for i in [-1000, -3, -1, 0, 1, 2, 7, 99, 1000, i32::MAX, i32::MIN] {
            let a = Value::Number(f64::from(i));
            assert_eq!(ix(i), num(&a).max(0.0) as usize, "{i}");
            assert_eq!(i64::from(i), num(&a) as i64, "{i}");
            assert_eq!(f64::from(i), num(&a));
            // through `parse`: the index of `Library.select`, the row of `Library.select-row`
            assert_eq!(
                ev("Library", "select", &[a.clone()]),
                Some(E::LibrarySelect { index: i })
            );
            assert_eq!(
                ev("Library", "select-row", &[a]),
                Some(E::LibrarySelectRow { row: i })
            );
        }
        // a float a theme sends as a Slint `float` is widened exactly
        for f in [0.0f32, 0.25, -0.5, 1.0, 0.123_456_7, 44.0] {
            let a = Value::Number(f64::from(f));
            assert_eq!(f64::from(f), num(&a));
            assert_eq!(
                ev("Music", "set-volume", &[a.clone()]),
                Some(E::MusicSetVolume { volume: f })
            );
        }
        // the bool of a flag and the text of a key
        assert_eq!(
            ev("Forms", "set-flag", &[s("r"), Value::Bool(true)]),
            Some(E::FormsSetFlag {
                row: "r".into(),
                on: true
            })
        );
        assert_eq!(
            ev("Library", "select-key", &[s("k")]),
            Some(E::LibrarySelectKey { key: "k".into() })
        );
        // too few arguments, or the wrong kind, are not an event (the install warns once)
        assert_eq!(ev("Library", "select-key", &[]), None);
        assert_eq!(ev("Library", "select-key", &[Value::Bool(true)]), None);
    }

    #[test]
    fn an_undecoded_index_call_answers_nothing_pressed() {
        assert!(matches!(undecoded("Forms", "press"), Value::Number(x) if x == -1.0));
        assert!(matches!(undecoded("Forms", "back"), Value::Number(x) if x == -1.0));
        assert!(matches!(undecoded("Actions", "invoke"), Value::Void));
    }
}
