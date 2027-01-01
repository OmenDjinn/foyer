//! The closed vocabulary of routes and layers (spec section 4) and the API version.

/// Theme API version implemented by this app (`Lco.api-major/api-minor`).
pub const API_MAJOR: u32 = 1;
/// 1.19 adds, never changes: TextEntry.done-label, Browser.zoom and Browser.zoom-step (the keyboard of a clicked field of a
/// web page and the page's zoom), Toasts drawn by the overlay.
/// 1.20 adds, never changes: Browser.strip and Browser.strip-held (the browser's tab strip over the page, Y shows and hides
/// it, Y held with LB or RB turns the tabs).
/// 1.21 adds, never changes: DialogSpec.confirm and Dialog.cancel, ToastItem.shown, serial and pinned, Toasts.press, Hint.face,
/// Choice.shown, Picker.empty-text, Actions.invoke-menu and Actions.menu-subtitle.
/// 1.22 adds, never changes: the leftover words the host makes (`Rules.match-text`, `RuleNode.line`, `Library.sort-index` ...).
/// 1.23 adds, never changes: the global Shaders (the shader pre-compiler), `Avatar.notice` and `Avatar.gaze` (what happened
/// beside a figure, where the user is looking), and the faces laugh, cool, flat, teeth and soft for `Avatar.react`.
/// 1.24 adds, never changes: words and no member: the react words clap, point, bow, nod, shake, laugh, dance, doze, startle,
/// sneeze, stumble and dizzy, and the faces sleepy and dizzy, for `Avatar.react`.
/// 1.25 adds, never changes: `GuideMenu.share`, `GuideMenu.share-name` and `GuideMenu.all-tabs` (the Share tab of the guide:
/// screenshots, clips and recording of the running game), the feature word "share" and the Settings page id "captures".
/// 1.26 adds, never changes: the global `Calibration` and `PadTest.highlight`.
/// 1.27 adds, never changes: `GuideMenu.tab-list`, `tab-kinds` and `tab-empty` (the guide's tabs in the host's order, each with
/// its kind), the Actions id `nav.controllers` and the `GuidePages.key` value "start".
/// 1.29 adds, never changes: `GuideRow.profile`, `GuideRow.checked` and `GuideMenu.tab-start`, and the vocabulary values
/// "profiles", "template" and "profile-name".
/// 1.30 adds, never changes: the struct `DownloadItem`, the global `Downloads` (the console's download queue, run by aria2) and
/// `Blanks.download-item`, the feature word "downloads" and the Settings page id "downloads".
/// 1.31 adds, never changes: the structs `NexusMod`, `NexusFile` and `NexusFact`, the global `Nexus` (Nexus Mods: the Browse,
/// Mod and Files pages of one game, the key, the hand-off to the queue or the browser), `Blanks.nexus-mod`, `nexus-file` and
/// `nexus-fact`, the feature word "nexus", the Settings page id "nexus" and the Actions id `game.mods`.
/// 1.32 adds, never changes: `Nexus.endorse-text` and the nxm link capture. 1.33 adds, never changes: `GamePage.mods-state`,
/// `mods-text`, `mods-detail`, `mods-id` and `open-mods()`, `Panels.page` for an extension's own page, the Actions id
/// `ext.mods`.
/// 1.34 adds, never changes: the struct `CaptureItem` and the global `Captures` (the newest captures of the Share tab and the
/// preview grown inside the guide), `GuideMenu.share-open`, `share-options` and `share-drop()` (the Save gameplay dropdown),
/// the Actions id `share.save` and `Blanks.capture-item`.
/// 1.35 adds, never changes: `ActionItem.level`, the `ActionItem.group` word "hot" and `GuideMenu.nudge` (the hot settings of the
/// guide: the volume and the brightness on the System tab, the running game's volume on the player's tab).
/// 1.37 adds, never changes: `Calibration.written` and `written-text` (what the stick calibration wrote: the stick's own centre
/// and range, or the zones).
/// 1.38 adds, never changes: the struct `ModItem`, the global `ModList` (the mods of one game as a list, page "mods" of the route
/// "home") and `Blanks.mod-item`.
/// 1.39 adds, never changes: `GuideMenu.menu-id`, `menu-items` and `menu-close()` (the small menu of a row of the guide), the
/// `ActionItem.group` word "menu" (the rows "hot.levels": volume and brightness, and "game.more": More options of a game's menu)
/// and `ActionItem.checked` on a hot row of it.
/// 1.40 adds, never changes: the struct `ModsRow` and the global `ModsMenu` (the Mods menu of a game: Browse and Manage with their
/// sub tabs), `GamePage.mods-button` and `Blanks.mods-row`.
/// 1.41 adds, never changes: `Profile.fact-line` and `Profile.card` (the profile in words: a line and a small card).
/// 1.42 adds, never changes: the global `Gallery` (the Captures page: page "gallery" of the route "home").
/// 1.43 adds, never changes: the batteries of the controllers (`Input.pad-battery-text`, `pad-battery-bars`, `pad-charging`, the
/// same on `PadItem` and `GuideRow`, `GuideRow.battery`) and the toast kind "pad".
/// 1.44 adds, never changes: the pictures of the controllers (`Input.pad-model`, `GuideRow.model` and `link`, `FormRow.pad-model`
/// and `pad-lit`, `Form.pad-model`).
/// 1.45 adds, never changes: the words "rewind" and "forward" of `Captures.act` and `Gallery.act` (no new member).
/// 1.46 adds, never changes: trimming a clip (`Captures.trim-*` and `Gallery.trim-*`, the words "play", "edge" and "away" of their
/// `act`, the menu row "trim").
/// 1.47 adds, never changes: the item `extensions` of a `[[channel]]` row and its ChannelItem id "page:extensions" (no new member).
/// 1.48 adds, never changes: the Settings page id "updates" (no new member).
/// 1.49 adds, never changes: `GamePage.look()` (a game's page data on Home), the items `latest[:n]` and `hidden` of a `[[channel]]`
/// row, and what was not answered before: `Video.request()` and `release()` on Home, the tabs of `Library` in the console, and
/// `GuideView.own-back`, `key-view()` and `key-trigger()` over a running game. For a guide of cards: the struct `GuideCard`, `GuideMenu.cards`,
/// `Blanks.guide-card`, the keys `dim`, `cards` and `pictures` of `[overlay]`, the action ids "nav.game", "nav.share" and
/// "nav.downloads", and `RunningInfo.uptime-text` and `tile` in every host. The manifest tables `[gallery]` and `[settings]`. The
/// sounds `capture` and `key` of a theme that has a `[[slot]]` for them, and `toast` and `favourite`, which nobody played before.
/// For what comes by itself: `Toasts.history`, `unseen`, `quiet`, `seen()`, `forget()` and `set-quiet()`, `ToastItem.head`, `picture`,
/// `has-picture`, `when-text`, `action`, `key`, `battery-bars` and `charging`, its kinds "download", "capture" and "award", and the
/// manifest table `[notices]`. Also `GamePage.play-label`, `TextEntry.type-grid`, `Gallery.latest` with `CaptureItem.key`, the
/// Settings page id "access" of a theme that has something to set there and "theme" where two themes are installed, the text size of a theme with `font_scales`, `[audio]
/// one_each` and `crossfade`, the size `cover` of `[overlay.pictures]`, and `Game.is-new`, which was always false before. And channels the user
/// arranges: `arrange` of a `[[channel]]`, `Channel.arrange` and `left-out`, `Channels.place()`, `leave-out()` and `put-back()`.
/// 1.50 adds, never changes: the manifest table `[covers]` and the `Artwork` kind "square" of a theme that asks for squares there (no
/// new member).
/// 1.51 adds, never changes: `Lco.arriving` and `[motion] arrive_ms` (the way from a running game to the app), and the sound `home` of a
/// theme that has a `[[slot]]` for it ("back" stands in).
/// 1.52 adds, never changes: the group "toggle" of a row of the guide, with the rows `hot.mangohud` and `hot.presentmon` of
/// `GuideMenu.player`; the `Artwork` kind "square" in every theme, whose `Game.tile` is the square cover; and that small picture for the
/// recorded sessions, `FrameSession.tile` and `FrameGame.tile`.
/// 1.53 adds, never changes: `ChannelItem.logo`, `has-logo`, `line` and `covers`, the struct `SideGame` and `Library.side`, `GuideMenu.foot`,
/// `ActionItem.sign`, and in a theme.toml the table `[pictures]` (`last`, `side`), the size `foot` of `[overlay.pictures]` and `motion` of an
/// option of a `[[param]]`: times that stand in for those of `[motion]` while it is chosen. Also the table `[guide]` with `[guide.names]`:
/// the row `power.menu`, always the last one, in place of the three of the computer, the menu `hot.card` of `GuideMenu.foot`, rows this
/// guide does not have and names of its own; and the actions `game.menu` with a game's key over a game and `power.sleep` there.
/// 1.54 adds, never changes: the global `Backups` with `BackupRow`, `BackupFact`, `BackupDay`, `BackupPart` and `BackupCopy` (the page "saves"
/// of the route "home"), the panel `page:saves` of a channel with the sign "saves", `ActionItem.sign` of the rows of `Actions.power`, and in a
/// theme.toml the table `[entrance]`: what the screen shows while the console changes to this theme, and `enabled = false` at a
/// `[[channel]]`, a `[[tip]]` or a `[[slot]]`: it stays in the file and is nowhere to be seen.
/// 1.56 adds, never changes: `Scenery.cover-key`, `cover` and `has-cover` (the upright cover of the game in front, for a theme that names a
/// size for it: `front` in the table `[pictures]` of its theme.toml), the `Artwork` kind "cover" in such a theme with square covers, and a
/// `[[param]]` that begins with what the theme kept in `ThemeStore` under the same key.
/// 1.57 adds, never changes: `System.net-kind` and `net-level`, `System.battery-pct`, `charging` and `net-ok` filled; a sound `[[slot]]` whose
/// id begins with "voice-" is the whole sound of its press, the app's own `accept` is silent after it; `[screens] pages` holds up to 32 names,
/// not 16; and in a theme.toml `[guide] levels`, `[overlay] close_ms`, `[notices] seconds` and `sound`, `entrance` at an option of a
/// select and at a toggle, and `first` at a `[[param]]`; `Params.set` of a toggle; and the word "show:<id>" of `Gallery.act`.
/// 1.58 adds, never changes: the word "delete" of `Backups.act`.
///
/// 1.59 adds, never changes: a question with several equal answers and a box to tick (`DialogSpec.choices`, `choices-short`, `tick-text`,
/// `tick-note` and `ticked`, `Dialog.tick`), for Steam's question which way to start a game.
///
/// 1.60 adds, never changes: the structs `Friend` and `ChatLine` and the global `Friends` (Steam's friends, chats and requests: page "friends"
/// of the route "home", and a page of the guide), `Blanks.friend` and `chat-line`, the item `friends` of a `[[channel]]` row with the
/// ChannelItem kind "friend", the Actions ids `nav.friends`, `nav.messages`, `friends.chat` and `friends.requests`, the toast kinds
/// "message", "friend" and "steam", the TextEntry owner "chat:<id>", and in a theme.toml the table `[friends]`.
///
/// 1.61 adds, never changes: attract mode in two layers, so that one game gives way to the next without a cut (`AttractLayer`,
/// `Attract.lower`, `upper`, their frames, `upper-shown`, `blend-ms` and `covered`), what is seen of the words and where (`name-shown`,
/// `name-ms`, `clock-shown`, `shade-shown`, `keys-shown`, `swapped`, `light` and the `drift-`s: OLED mode), `Blanks.attract-layer`, and
/// the console's own settings `attract-change` and `attract-oled`.
///
/// 1.62 adds, never changes: `ExtensionInfo.official`, `action` and `action-text`, `Extensions.tabs`, `tab`, `shown`, `set-tab()` and
/// `activate()`: the extensions Foyer makes itself and those of the community are two tabs. The ones Foyer updates on their own are always
/// in the list, also when they are not installed, and A opens their page (the route "properties", `ext:official:<id>`). The Settings page "updates" holds other pages now: "updates-foyer", which is what it was, and one
/// for each part that is updated on its own ("part-recorder", "part-downloads").
///
/// 1.63 adds, never changes: the card with which the user asks a friend into their game (`Friends.asking`, `ask-title`, `ask-text`,
/// `ask-rows` and `ask-cursor`, the word "way:<n>" of `Friends.act`) and `Friend.asked`; the Actions ids `friend.invite`, `friend.stream`
/// and `friend.unstream` in the menu of a friend.
///
/// 1.64 adds, never changes: the page "updates" of the route "home" with the structs `UpdateRow` and `UpdateNews` and the global `Updates`:
/// one update for Foyer and all its parts, and what is new in it. `Blanks.update-row` and `update-news`. The Settings page "launch" gave way
/// to "lutris", which leads to it.
pub const API_MINOR: u32 = 64;

/// The settings of the console itself that stand on the settings pages in every theme, by key: a theme may declare a `[[param]]` of
/// that key (its own value then), or leave one out with `[settings] without` (1.49).
pub const CONSOLE_SETTINGS: [&str; 14] = [
    "motto",
    "fact",
    "figure",
    "welcome",
    "game-art",
    "category-deck",
    "category-wall",
    "online-info",
    "trailer",
    "xbox-trailers",
    "attract-wait",
    "attract-style",
    "attract-change",
    "attract-oled",
];

/// Pages (the route stack).
pub const ROUTES: &[&str] = &[
    "home",
    "library",
    "collection",
    "hidden",
    "game",
    "details",
    "search",
    "settings",
    "properties",
    "extensions",
    "theme-picker",
    "categories",
    "discovery",
    "stats",
    "achievements",
    "reader",
    "attract",
    "splash",
    "theme-builder",
    "credits",
    "panel",
    "pictures",
];

/// Layers (the stack above the page). `toast` is always on and is listed with the layers because
/// it has a screen file too.
pub const LAYERS: &[&str] = &[
    "main-menu",
    "context-menu",
    "submenu",
    "add-to-category",
    "power",
    "dialog",
    "picker",
    "osk",
    "text-entry",
    "filter",
    "pause",
    "logo",
    "toast",
];

/// Every id that can have a `screens/<id>.slint` file.
pub fn screen_ids() -> impl Iterator<Item = &'static str> {
    ROUTES.iter().chain(LAYERS.iter()).copied()
}

/// Capabilities that `requires.features` can name; the app passes its own list in `CheckOptions`.
/// The first five are 1.0's. API 1.9 names the rest, so a theme can require or ask for them: `overlay`
/// (the in-game overlay process, `Lco.overlay`), `music` (the desktop's music player, `Music`),
/// `channels` (`Channels`, `[[channel]]`), `avatar` (`Avatar`, `Profile`, `Creations`, `Figure`),
/// `saves` (`Saves`), `online` (`Online`: facts and news of a game) and `artwork` (`Artwork`), 1.12 `presentmon` (`Frames`: PresentMon for Linux; NXE lists it when its Vulkan layer is installed), 1.13 `modes` (`Modes`: the graphics modes of a game; NXE lists it), 1.25 `share` (`GuideMenu.share`: the Share tab; NXE lists it when the recorder is installed).
/// `lco-theme check` and the mock describe a full app, so they list all of them; a host lists the ones
/// it really has (the console adds `artwork`, `online-details` and `saves` by its own conditions).
pub const DEFAULT_FEATURES: &[&str] = &[
    "themes",
    "extensions",
    "forms",
    "osk",
    "audio",
    "overlay",
    "music",
    "channels",
    "avatar",
    "saves",
    "online",
    "artwork",
    "presentmon",
    "modes",
    "share",
];

/// Root component name and the functions the contract requires on it.
pub const ROOT_COMPONENT: &str = "Theme";
pub const REQUIRED_FUNCTIONS: &[&str] = &["lco-focus", "lco-clear-focus"];

/// The theme's own guide, the view the in-game overlay draws (`docs/overlay-api.md`).
pub const GUIDE_VIEW: &str = "guide/guide-view.slint";

/// What the overlay compiles beside `GUIDE_VIEW`, all from the theme's own folder: the window it generates
/// (`wrapper` in `crates/lco-overlay/src/style.rs`) imports each of these files, and draws no guide when one, or a
/// file one of them imports, is missing. A test there fails when the two lists differ.
pub const OVERLAY_GUIDE_FILES: &[&str] = &[
    "components/calm.slint",
    "components/keyboard.slint",
    "components/look.slint",
    "components/overlay.slint",
    "components/quit-ask.slint",
    "components/text.slint",
    "screens/toast.slint",
];

/// PascalCase of a screen id, for import aliases (`main-menu` -> `MainMenu`).
pub fn pascal(id: &str) -> String {
    id.split('-')
        .map(|p| {
            let mut c = p.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect()
}

/// Compare `a.b.c` version strings numerically; unparsable parts count as 0.
pub fn version_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let p = |s: &str| -> Vec<u64> {
        s.split(['.', '-', '+'])
            .take(3)
            .map(|x| x.parse().unwrap_or(0))
            .collect()
    };
    let (mut x, mut y) = (p(a), p(b));
    x.resize(3, 0);
    y.resize(3, 0);
    x.cmp(&y)
}
