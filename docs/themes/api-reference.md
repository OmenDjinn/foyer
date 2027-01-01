# Theme API 1.64: reference

Generated from `themes/lco/api.slint` by `scripts/gen-theme-api-doc.py`. Do not edit by hand; run the script. The prose rules (routes, layers, focus, fallback) are in `docs/themes/guide.md` and `docs/phase3-spec.md` section 5.

## The contract in short

```text
Foyer THEME API, version 1.64 (1.1 adds, never changes: Field items/raw/as-of-s, MediaSet has-hero-blur and tile-generated, Game tile-generated, Lco.min-text() and Lco.revision, TextEntry.before-cursor, MediaItem, Facet ranges, Library grouping, Actions.invoke-on, Achievements points and sources, StatRank, Lco.preview, route "panel"). 1.2 adds, never changes: Pair, Preset, ManagedItem and RuleNode, the globals Presets, Manage and Rules, counts with has-count, grouped sections and facet states (cycle-facet, select-in, toggle-group), empty-state text, Forms pairs and page ids, TextEntry suggestions, Picker and tab ids by id, Extensions host-state, Lco.token-color; see the "1.2" comments. 1.3 adds, never changes: Library.selected-section-index and selected-in-section; see the "1.3" comments. 1.4 adds, never changes: Motion.idle and Params.aspect; see the "1.4" comments. 1.6 adds, never changes: NewsItem, ArtItem, LogoPlace, SaveBackup, DeckCard and DeckItem, the globals Online, Artwork, LogoPlaces, Decks and Saves; see the "1.6" comments. 1.7 adds, never changes: MusicItem, the global Music (the desktop's music player and the music of the game in front), source emblems for any runner, the Properties page "dlss" and the form of the launch options of every game; see the "1.7" comments. 1.8 adds, never changes: ChannelItem, Channel and AvatarPreset, the globals Channels, Profile, Avatar and Creations, and the component Figure in @lco/figure.slint; see the "1.8" comments. 1.9 adds, never changes: what the NXE theme's own copy of this library had and this file lacked (that copy was numbered 1.5 and was never published as such): DropSlot, the global Tokens, Lco.design-height, design-width, px, overlay, has, asset-source, font, starting and returning, the times, ready durations and curve names of Motion, Params.color, num, flag and text, Nav.focus-gen, root-index, step-root, leaving, leaving-params, page, leaving-page and open-page, Themes.slots and open-user-folder, Input.down and pad-battery, Channels.options, sub, sub-current, group, group-label and group-detail, and the files motion.slint, page.slint, shelf.slint, style.slint and text.slint of @lco. What does not change: the widgets' `st` still defaults to `WDefaults.dracula` (a theme that wants its tokens passes `Style.st`), and `Figure.body` still defaults to 424px (not scaled by `Lco.px`); see the "1.9" comments. 1.10 adds, never changes: DialogSpec subject-name, subject-picture, subject-has-picture and subject-initial, RunningInfo tile-generated, LogoPlace pin, ax and ay, IntroItem and PadItem, the globals Intro, Intros and Pads, Decks.revision and find, Params.options-of, options and preview, LogoPlaces.set-at; the ids "figure:past:<n>" for Avatar.choose and Creations.forget; see the "1.10" comments. 1.11 adds, never changes: Forms.choose-id and toggle-id (a choice by its id; a key or mouse button added to or taken out of what a pad button presses together); see the "1.11" comments. 1.12 adds, never changes: FrameSession, FrameTile, FrameTick and FrameCompareRow, the global Frames (also FrameGame and Frames.games, chart-area, art, has-art, initial, level, key and game of FrameSession, meter of FrameTile, bars of FrameCompareRow, Frames.hero, has-hero, verdict, verdict-level and meta) (PresentMon for Linux: the recorded play sessions and their frame-time figures), the feature word "presentmon" and the launch-options page id "presentmon"; see the "1.12" comments. 1.13 adds, never changes: GraphicsMode and the global Modes (the graphics modes of a game, as a console has its Performance and Fidelity: the game's own settings kept under a name and put back), and the feature word "modes"; see the "1.13" comments. 1.14 adds, never changes: GuideRow and FormFact, the globals PadTest (the live state of a controller under test) and GuidePages (a page of rows the guide opens, such as Controller order), Forms facts-title, facts, facts-foot, cursor-page and cursor-row (the facts panel of a form and where its cursor starts), FormRow.glyph (the button or stick a row is about) and Field.rank (which fields matter most); see the "1.14" comments. 1.15 adds, never changes: DialogSpec.subject-kind (whether the one thing a question is about is a game or an app, so a theme can word a title of its own); see the "1.15" comments. 1.16 adds nothing to this file (it was kept for the API of the web browser, which came in 1.18). 1.17 adds, never changes: GamePage (what a game's page shows beyond `Library.selected`, its facts as `Field`s), Field verdict and live, Scenery (the art behind the screen, its logo and where that goes), WideCover and WideCovers (the wide covers of the row in front), LogoEditor (the page that moves a game's logo), Blanks (an empty value of every struct, for hosts), Params preview-key and preview-id; see the "1.17" comments. 1.18 adds, never changes: BrowserTab and the global Browser (the web browser of the Apps channel and its bar over the browser), ChannelItem.state, the ChannelItem kind "app" and its ids "app:<id>", the icon names "source-web" and "tv", the layer "browser", the zones of the bar for Nav.zone, the TextEntry owners "web-address" and "web-page", Blanks.browser-tab; see the "1.18" comments. 1.19 adds, never changes: TextEntry.done-label (the word on the key that accepts, "Enter" while each key goes into a field of a web page), Browser.zoom and zoom-step (how big the page in front is drawn, and the keys L3 and R3), the keyboard of a field the player clicked on a web page (TextEntry over the browser, opened by the host without the bar), and Toasts over the app in front, drawn by the overlay (the browser's downloads and zoom); see the "1.19" comments. 1.20 adds, never changes: Browser.strip and strip-held (the browser's tab strip, a row of its tabs over the page that Y shows and hides, drawn by the overlay; LB and RB bring the tab before or after to the front, and with Y held go back and forward); see the "1.20" comments. 1.21 adds, never changes: DialogSpec.confirm and Dialog.cancel, ToastItem.shown, serial and pinned and Toasts.press, Hint.face, Choice.shown and Picker.empty-text, Actions.invoke-menu and menu-subtitle (the theme's small decisions about questions, notices, prompts, pickers and menus, made by the host), Library.view-count-text, filter-summary, empty-text and empty-action-label, Search.count-text and empty-text, GamePage.played-text, beat-main-text, beat-extras-text, beat-all-text and empty-note (the words of the library's lists and of search, made by the host), Game.second-line, hours-text and last-text, GameDetail.about, about-label and size-text, Collection.enabled, Channel.count-text, GamePage.sub-lines, and Channels.group-detail filled by NXE (the words of a game row, the facts of the selected game and a group's count), Pair.shown and note, FormRow.shown, note, has-value, side-text, can-reset and opens, Form.brief, Params.shown and set, Themes.step-font-scale, step-motion-scale, font-scale-text and motion-scale-text, PadTest.l-mag and r-mag, Music.nudge-volume (the words and small decisions of the settings forms, the look page, the pad tester and the music volume), ChannelItem.badge, title, art-full, face and figure-id, Channel.empty-label and empty-detail, Channels.sub-empty, AvatarPreset.tone, Profile.games-line and last-line (the words and faces of the panels, the empty rows, the figure ids and the profile lines), Browser.zoom-text, Frames.empty-text, FrameGame.second, fps-text and header, FrameSession.second and fps-text, AchievementItem.shown-name and shown-description, Achievements.summary and empty-text, PanelRow.shown and pressable and Panel.byline, ExtensionInfo.state-text, second-line, details and removable, Extensions.empty-text, SplashInfo.line (and Session.cancel-launch also leaving the splash in NXE) (the words of the zoom chip, the sessions page, the achievements, the panels, the extensions and the launch splash), Game.played-line, Collection.count-text and kind-text, Section.count-text, ManagedItem.count-text and flag-text, DialogSpec.progress-text, IntroItem.line, Music.volume-text and empty-text, GamePage.start-line and start-second (the words of the collections and categories pages, the percent of a job, the music volume, the intro line and the dashboard's game tile), ChannelItem.sign and Form.page-glyphs (the sign of a panel and of a page of Settings, chosen by the host), GuideMenu (the guide's tab lists, sorted by the host: player, controllers, system, tabs, empty, quick-head, shelves), TextEntry.pad-grid and side-keys (the typing keys of the pad keyboard and the six keys at its sides, made by the host), Profile.fact, fact-several, fact-next, says, bars, rows and activate and Game.playtime-part, playtime-share and playtime-share-text (the profile page: the fact in turn, the speech bubble, the two bars and the rows, and a game's bars), Themes.active-index and active-messages (the theme picker's cursor and messages), Session.play (start a game or go back to it when it runs), FormRow.gear, actions, picker, together, own, plain-count, pad-mask and plain-at, Choice.group and slot, Form.note and ring (the controller layout page: the gear menu, the pad and keyboard picker, the shared-layout note, the menu ring), Form.style, direct, nested, setting-count, button-count and up, FormRow.opens "rows" and "preview" and the page ids ">" and "<" of Forms.set-page-id on every form (what the settings form asks of the host: how the form is drawn, whether B leaves the route, the groups, the row counts and the rows that open another list), Field.badge and GameDetail.source-text (the words of a badge and of the runner-and-size line), and Actions.game with exactly one "primary" action, first, which Actions.invoke refuses when it is disabled, Facet.chosen-count and Presets.active-name (the filter's counts), and Library.collection-list, activate-collection, rows (LibraryRow), selected-row and select-row (the list of collections and the rows of a grouped games list), and Avatar.cards (AvatarCard), activate-card, edit-cards (AvatarEditCard), edit-start, cycle-face, FormRow.swatch and camera, Choice.figure (the figures page and the avatar editor), and Frames.open-game, cursor-row, enter, leave and cursor (the sessions page's drill-down: which game is open and where the cursor stands, kept by the host), and Form.level, sub-row and own-back with Forms.press, back, nudge and look (the settings form's drill-down: the level a form stands at, and what A, B, Left, Right and the cursor mean there, kept by the host), LogoEditor.draft, own, all, gliding, line-x, line-y, heading, note and size-text with frame, nudge, glide, stick, drag, grow, reset-place, toggle-all and save, and the struct LogoFrame (the logo editor's draft, its moves and its words, kept by the host); see the "1.21" comments. 1.22 adds, never changes: the leftover words the host now makes, as `in` properties at the end of their struct or global: Rules.match-text, title-text, sort-text and limit-text, RuleNode.mode-text, next-mode and line, ManagedItem.side-text, Collection.side-text, GamePage.fresh-text, NewsItem.byline, second and flag-text, Library.sort-dir-text, sort-index and group-index, Facet.chosen-text, from-text, to-text, min-down, min-up, max-down and max-up, FacetValue.shown-label and count-text, Preset.count-text, Presets.overwrite-text, ExtensionInfo.title-text, Music.byline, FormRow.head-text, Pair.line, Profile.first-fact-line, Diagnostic.line-text, Game.side-lines, GameDetail.side-lines and ArtItem.byline (joins, counts with their noun, an em dash for an unknown count, on and off words, which mode is next, which row is chosen); see the "1.22" comments. 1.23 adds, never changes: the global Shaders (the shader pre-compiler SCSKiller: games to compile, the queue, its settings and the System blade) with the structs ShaderRow, ShaderCard, ShaderChip, ShaderSwitch and ShaderJob, the feature word "shaders"; see the "1.23" comments. 1.23 also adds Avatar.notice and Avatar.gaze (what happened beside a figure, where the user is looking) and the faces laugh, cool, flat, teeth and soft for `Avatar.react`. 1.24 adds, never changes: words and no member: the react words clap, point, bow, nod, shake, laugh, dance, doze, startle, sneeze, stumble and dizzy, and the faces sleepy and dizzy, for `Avatar.react` (the figure's new moves, which the host also uses by itself for notices, a wake, an edge and a rare idle); see the "1.24" comments. 1.25 adds, never changes: `GuideMenu.share`, `GuideMenu.share-name` and `GuideMenu.all-tabs` (the Share tab of the guide: screenshots, clips of the last minutes and recording of the running game), the feature word "share" and the Settings page id "captures"; see the "1.25" comments. 1.26 adds, never changes: the global `Calibration` (the stick calibration in the steps of the Xbox Accessories app: a test against a chart, the rotations along the edge, the rest in the middle, the result and a help page) and `PadTest.highlight` (a ring round the stick a page is about); see the "1.26" comments. 1.27 adds, never changes: `GuideMenu.tab-list`, `tab-kinds` and `tab-empty` (the guide's tabs in the order the host chose, each with its kind, so a theme never counts tab numbers: the Controllers tab is gone, Share stands before System), the Actions id `nav.controllers` (one row on the player's tab that opens the Controller order page) and the `GuidePages.key` value "start" (on Controller order, Start opens Controller settings); see the "1.27" comments. 1.28 adds, never changes: the game page of `Shaders` (`game-open` and the `game-*` members: a game's own page over the games list with three tabs, Overview, Last play and Settings, its verdict, ring, figures, the bar of the last play, the rows of what can be done, the facts, the frame-time chart and its sessions, and the game's settings, all worded by the host), the structs `ShaderSegment` (a part of a bar) and `ShaderMark` (a hitch on the chart), `Blanks.shader-segment` and `shader-mark`, and the `Shaders.act` ids "open", "close", "game-tab:<n>", "row:<id>", "step:<id>:<n>" and "session:<n>"; see the "1.28" comments. 1.29 adds, never changes: `GuideRow.profile` and `GuideRow.checked` (the layout profile a controller slot of the Controller order page has, and a mark on a row of the profile pages the guide opens over it), `GuideMenu.tab-start` (the tab the guide opens on, chosen by the host), the `GuidePages.sub` values "profiles" and "template" and the TextEntry owner "profile-name" (the name of a controller layout profile); see the "1.29" comments. 1.30 adds, never changes: the struct `DownloadItem` and the global `Downloads` (the console's download queue: the files it fetches for mods, the browser and extensions, run by aria2, the console's own or Varia's, with the two settings downloads at once and speed limit), the feature word "downloads", the Settings page id "downloads" and `Blanks.download-item`; see the "1.30" comments. 1.31 adds, never changes: the structs `NexusMod`, `NexusFile` and `NexusFact` and the global `Nexus` (Nexus Mods as pages a controller drives: Browse, Mod and Files for one game, the key and whose it is, who may download what, the hand-off to the Downloads queue or to the browser), the feature word "nexus", the Settings page id "nexus", the Actions id `game.mods` ("Find mods on Nexus" in a game's Options) and `Blanks.nexus-mod`, `nexus-file` and `nexus-fact`; see the "1.31" comments. 1.32 adds, never changes: `Nexus.endorse-text` (the words of the Endorse row of the Options menu for the mod in front: "Endorse" | "Endorsed" | "Endorse in N min", the site allows an endorsement 15 minutes after a download, | ""), the `Nexus.act` ids "endorse" and "reload", Start on the Mod page (`start-text` says "Options" there too, once the page has loaded), and a free member's download taken from the site's own button in the console's browser (the host catches the `nxm://` link, asks the API with the site's key and queues the file in `Downloads`); see the "1.32" comments. 1.33 adds, never changes: `GamePage.mods-state`, `mods-text`, `mods-detail`, `mods-id` and `open-mods()` (the Mods slot of a game's page, filled by an extension of kind "mods" of extension protocol 1.2, which also brings `host.downloads.*`, `host.nexus.*` and `host.mods.update` to extensions), the Actions id `ext.mods` ("Mods..." in a game's Options), and `Panels.page` filled for the route "panel" (params "<extension id>/<panel id>": the mod manager's own page); see the "1.33" comments. 1.34 adds, never changes: the struct `CaptureItem` and the global `Captures` (the newest captures of the Share tab, clips and screenshots together, newest first, a strip of thumbnails under the rows; one grows into a picture-in-picture preview inside the guide, played by the host), `GuideMenu.share-open`, `GuideMenu.share-options` and `GuideMenu.share-drop()` (the Save gameplay dropdown: the lengths and the recording row under one row, open or closed by the host), the Actions id `share.save` (the row that opens it) and `Blanks.capture-item`; see the "1.34" comments. 1.35 adds, never changes: `ActionItem.level`, the `ActionItem.group` word "hot" and `GuideMenu.nudge` (the hot settings of the guide: rows whose value is changed where they stand, the PC's sound volume and the screens' brightness on the System tab and the running game's own volume on the player's tab); see the "1.35" comments. 1.36 adds nothing to this file (it was kept for the mod page of a game, which came in 1.38). 1.37 adds, never changes: `Calibration.written` and `Calibration.written-text` (what the stick calibration wrote on its result: the stick's own centre and the reach of its sides, or the zones); see the "1.37" comments. 1.38 adds, never changes: the struct `ModItem` and the global `ModList` (the mods of one game as one list: a switch per mod, the order of the ones it matters for, what is being done now, delete and more; an extension of kind "mods" that says `list` does the work, extension protocol 1.3, and Foyer draws the page: page "mods" of the route "home") and `Blanks.mod-item`; see the "1.38" comments. 1.39 adds, never changes: `GuideMenu.menu-id`, `menu-items` and `menu-close()` (the small menu of a row of the guide: the volume and the brightness in one row of the System tab, the lengths of Save gameplay in the Share tab), the `ActionItem.group` word "menu" and `checked` on a hot row of such a menu (it is switched off); see the "1.39" comments. 1.40 adds, never changes: the struct `ModsRow` and the global `ModsMenu` (the Mods menu of a game: the page "nexus" of the route "home" with two tabs, Browse, which draws `Nexus`, and Manage with the sub tabs Installed, Load order and Downloads; the host keeps the tabs, the rows and the mod in the hand), `GamePage.mods-button` (show a Mods button on the page of every game) and `Blanks.mods-row`; see the "1.40" comments. 1.41 adds, never changes: `Profile.fact-line` (the fact in turn as words that stand alone, "16 games") and `Profile.card` (the lines of a small card about the user: a value and the word after it); see the "1.41" comments. 1.42 adds, never changes: the global `Gallery` (the Captures page of the console: every clip and screenshot of every game as a wall, with tabs, a game filter and the grown preview), the ChannelItem id "page:gallery" and the page "gallery" of the route "home"; see the "1.42" comments. 1.43 adds, never changes: `Input.pad-battery-text`, `pad-battery-bars` and `pad-charging`, the same three on `PadItem` and `GuideRow` and `GuideRow.battery` (the batteries of the controllers: of the one in use, and of each one in the lists, worded by the host; `Input.pad-battery` and `PadItem.battery` are filled now), and the toast kind "pad" (a controller came or went; its low battery is a "warn"); see the "1.43" comments. 1.44 adds, never changes: `Input.pad-model`, `GuideRow.model` and `link`, `FormRow.pad-model` and `pad-lit` and `Form.pad-model` (which controller a theme draws: beside the clock, in the rows of the controllers, on the pages of a controller layout with the part a row is about lit); see the "1.44" comments. 1.45 adds, never changes: the words "rewind" and "forward" of `Captures.act` and `Gallery.act` (back and on in the clip that is grown); see the "1.45" comments. 1.47 adds, never changes: words and no member: the item `extensions` of a `[[channel]]` row and its ChannelItem id "page:extensions" (the panel that opens the Extensions page, its second line says how many are installed); see the "1.47" comments. 1.48 adds, never changes: a word and no member: the Settings page id "updates" (the console's own versions: look for a newer one, download it, restart into it, go back to the one before); see the "1.48" comments. 1.49 adds, never changes: `GamePage.look()` (what is known of a game on Home, without opening its page), the items `latest[:n]` and `hidden` of a `[[channel]]` row, and what the console and the overlay did not answer before: `Video.request()` and `release()` on Home, the tabs of `Library` (`tabs`, `active-tab`, `select-tab()`, `select-tab-id()`) and `GuideView.own-back` and `key-view()` (Select) over a running game (docs/themes/guide.md); the struct `GuideCard` and `GuideMenu.cards` (what the guide has to tell, as cards), `RunningInfo.uptime-text` and, over a game, `RunningInfo.tile`; what came by itself, kept as a list: `Toasts.history`, `unseen`, `quiet`, `seen()`, `forget()` and `set-quiet()`, with `ToastItem.head`, `picture`, `has-picture`, `when-text`, `action`, `key`, `battery-bars` and `charging` and the kinds "download", "capture" and "award"; `GamePage.play-label` ("Continue"), `TextEntry.type-grid` (the pad's keyboard as a typewriter has it), `Gallery.latest` (the newest captures anywhere) with `CaptureItem.key`, `preview-at-start` and `preview-at-end` of `Captures` and `Gallery` (a clip has no further to go), channels the user arranges (`Channel.arrange` and `left-out`, `Channels.place()`, `leave-out()` and `put-back()`), and the text size of a theme with `font_scales`, which was refused before (`Themes.set-font-scale()`, `step-font-scale()`, `Params.font-scale`), `ChannelItem.actions` (what an app or Spotify can do besides A) and the `face` word "icon" (a program's own icon); see the "1.49" comments. 1.50 adds, never changes: words and no member: the table `[covers]` of a theme.toml (`shape = "square"`: the covers of the games come as squares in `Game.cover`, `Game.tile` and `MediaSet.cover`, which none of them is cut for) and the kind "square" of `Artwork` in such a theme; see the "1.50" comments. 1.51 adds `Lco.arriving` (the way from a running game to the app) and the keys of a theme that go with it; see the "1.51" comments. 1.52 adds, never changes: `FrameSession.tile` and `FrameGame.tile` (the small square picture of a recorded game, for a row of a list), the square cover of a game in `Game.tile` and `MediaSet.tile` of every theme, the kind "square" of `Artwork` beside the four of a theme with upright covers, and the group "toggle" of a row of the guide (MangoHud and PresentMon in the running game, shown or hidden); see the "1.52" comments. 1.53 adds, never changes: `ChannelItem.logo`, `has-logo`, `line` and `covers` (the panel of the game played last shows its picture, the one of the library three covers), the struct `SideGame` and `Library.side` (what stands beside a list about the game in front: its best picture and its facts), `GuideMenu.foot` (a card at the foot of a tab of the guide), `ActionItem.sign` (a sign for every row of the guide), and in a theme.toml the table `[pictures]`, `[overlay.pictures] foot`, `motion` of an option of a `[[param]]` and the table `[guide]` (which rows the guide has and what they are called, one row "Power", a menu on the card at its foot); see the "1.53" comments. 1.54 adds the global `Backups` with its structs (the page "saves": the backups of all games' saves), a sign for every row of `Actions.power`, and in a theme.toml the table `[entrance]` (what the screen shows while the console changes to this theme) and `enabled = false` at a `[[channel]]`, a `[[tip]]` or a `[[slot]]` (it stays in the file and is nowhere to be seen); see the "1.54" comments. 1.55 adds nothing to this file (it was never published). 1.56 adds, never changes: `Scenery.cover-key`, `cover` and `has-cover` (the upright cover of the game in front, for a theme that names a size for it: `front` in the table `[pictures]` of its theme.toml), the kind "cover" of `Artwork` in such a theme with square covers (its own upright cover, chosen for it alone), and a `[[param]]` that begins with what the theme kept in `ThemeStore` under the same key; see the "1.56" comments. 1.57 adds, never changes: `System.net-kind` and `net-level` (and the console and the overlay fill `System.battery-pct`, `charging` and `net-ok`), a sound `[[slot]]` whose id begins with "voice-" is the whole sound of its press, the app's own `accept` is silent after it, `[screens] pages` holds up to 32 names, and in a theme.toml `[guide] levels`, `[overlay] close_ms`, `[notices] seconds` and `sound`, `entrance` at an option of a select and at a toggle, and `first` at a `[[param]]`; `Params.set` of a toggle; and `Gallery.act("show:<id>")`; see the "1.57" comments. 1.58 adds, never changes: `Backups.act("delete")` and, among all games of `Backups.rows`, a row for the games of a store that is left out; see the "1.58" comments. 1.59 adds, never changes: a question with several equal answers and a box to tick (`DialogSpec.choices`, `choices-short`, `tick-text`, `tick-note` and `ticked`, and `Dialog.tick`), the sign "vr" for `Lco.icon`; see the "1.59" comments. 1.60 adds, never changes: Friend, ChatLine and the global Friends (Steam's friends list, chats and requests), the ChannelItem kind "friend", the toast kinds "message", "friend" and "steam" and the TextEntry owner "chat:<id>"; see the "1.60" comments. 1.61 adds, never changes: the struct AttractLayer and 17 members of `Attract` (two layers of pictures, so that one game gives way to the next without a cut, and what OLED mode leaves on the screen); see the "1.61" comments. 1.62 adds, never changes: ExtensionInfo official, action and action-text, `Extensions.tabs`, `tab`, `shown`, `set-tab` and `activate` (the official extensions and those of the community, each in its tab); see the "1.62" comments. 1.63 adds, never changes: `Friend.asked` and five members of `Friends` (`asking`, `ask-title`, `ask-text`, `ask-rows` and `ask-cursor`: the card with which the user asks a friend into their game), and the word "way:<n>" of `Friends.act`; see the "1.63" comments. 1.64 adds, never changes: the page "updates" (the global `Updates`, the structs `UpdateRow` and `UpdateNews`, `Blanks.update-row` and `update-news`): one update for Foyer and all its parts, and what is new in it; see the "1.64" comments. Versions in this file: 1.0, 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 1.9, 1.10, 1.11, 1.12, 1.13, 1.14, 1.15, 1.16, 1.17, 1.18, 1.19, 1.20, 1.21, 1.22, 1.23, 1.24, 1.25, 1.26, 1.27, 1.28, 1.29, 1.30, 1.31, 1.32, 1.33, 1.34, 1.35, 1.36, 1.37, 1.38, 1.39, 1.40, 1.41, 1.42, 1.43, 1.44, 1.45, 1.46, 1.47, 1.48, 1.49, 1.50, 1.51, 1.52, 1.53, 1.54, 1.55, 1.56, 1.57, 1.58, 1.59, 1.60, 1.61, 1.62, 1.63, 1.64.

This file is the contract between the app (Rust) and every theme (Slint): the Theme API contract.
Later changes are additive only (new struct fields at the END, new globals,
new callbacks, new string values in the documented open vocabularies). Nothing is renamed or
removed inside major version 1. The full rules are in docs/phase3-spec.md, section 5.

HOW A THEME USES IT
  import { Lco, Nav, Library } from "@lco/api.slint";
  export * from "@lco/api.slint";          // every global must be exported from theme.slint
  export component Theme inherits Window { ... public function lco-focus() {} ... }

WHO OWNS WHAT
  Rust owns all state: the route stack, the layer stack, every model, the selected game, what
  is running, sort and filters, settings values, launch and stop. It fills every `in`
  property and handles every `callback`.
  A theme owns presentation: layouts, focus zones and how focus moves between them,
  scrolling, animation, how Nav.roots are shown (applet row, tabs, blades) and every pixel.
  A theme NEVER keeps state that must survive a theme switch: Rust restores route, layer and
  selection after a swap. Theme-private state (scroll offsets) may reset on a swap.

KEYS
  The host turns pad and keyboard input into Slint key events (see "Key map" in the spec,
  section 5.4). The theme receives them in its FocusScopes. Rules a theme must follow:
    * Escape (B) in any layer calls Nav.close-layer(); on a page it calls Nav.back().
    * While TextEntry.active, all printable text goes to TextEntry.type() and no letter is a
      shortcut.
    * The root must provide `public function lco-focus()` and `public function lco-clear-focus()`.
      The host calls lco-focus() after every theme creation, swap, reload and layer change.

DATA RULES
  * Unknown or loading values are never shown as 0, "None" or a default. A Field with
    state "unknown" is hidden or shown as an em dash; "loading" may show a skeleton.
  * Every Game has a non-empty `tile` image (generated by Rust if there is no art).
  * Open vocabularies are `string`s so new values never break old themes. A theme must treat
    an unknown value as the generic case (generic pill, generic row, details list).
  * Model rows are replaced in place when late data arrives; a theme must not cache a row.

PURE CALLBACKS ARE STATIC
  `Library.find-index`, `Nav.recall`, `ThemeStore.get`, `Lco.icon`, `Lco.asset` and `Lco.tr` are
  `pure`: Slint calls them once for a binding and cannot know what they read, so the binding is
  NOT re-evaluated by themselves when the list is re-sorted or a row is inserted above, when
  ThemeStore.set changes a value, or when the pad family (and so the glyph icon) changes. The
  host bumps `Lco.revision` in each of those cases, so a binding that mixes it in runs again:
    property <int> idx: Lco.revision >= 0 ? Library.find-index(key) : -1;
  Or call the function from a `changed` handler instead of from a binding.

ROWS ARE PATCHED BY KEY
  When late data arrives (art, metadata) Rust patches the one game's row in every list that
  holds it, found by `Game.key`, and leaves the model in place. A theme must not cache a row or
  an index across a model change; compare keys.

SELECTION AND ZONES
  `Library.selected-index` and `Nav.zone` are `in-out`: a theme writes them, but Rust cannot
  observe a write. Say the selection to Rust with `Library.select(i)` or `select-key(k)` (writing
  the property alone leaves `Library.selected` on the previous game) and keep `Nav.zone` for
  the theme's own use. The hint bar (`Input.hints`) is built by Rust from the layer, the route and
  the game's state, and from `Nav.zone` only at the moment Rust pushes the hints, so a zone write can
  lag behind. The zone "tabs" on a settings-like route changes the A hint; other zones are free.
  The theme's own key bindings never reach the hint bar.

All globals are per theme instance; Rust re-wires every property and callback after each
create. Anything that looks like a constant here is only the default before the first wire.
```

## Navigation vocabulary

```text
Routes (pages, in the route stack):
  home library collection hidden game details search settings properties extensions
  theme-picker categories discovery stats achievements reader attract splash theme-builder
  credits panel pictures   (1.1: "panel" shows an extension page, params "<extension-id>/<panel-id>"; 1.10: "pictures" is the page of the pictures of one game, only NXE opens it, the console refuses it)
Layers (above the page, in the layer stack; the top layer gets the keys):
  main-menu context-menu submenu add-to-category power dialog picker osk text-entry filter
  pause   (legacy: no host opens it. The in-game screen is the overlay process's, which draws a guide with
          `Lco.overlay`: since 1.49 that of the theme that is shown, when it names an `[overlay]` file, else the NXE theme's; `Actions.pause` and the `pause.*` actions stay so that an old theme keeps working)
  logo    (1.10: the place of a game's logo being set; only NXE and the overlay host open it, the console refuses it)
  browser (1.18: the bar of the web browser, over the browser; only the overlay host opens it. See the global Browser)
`toast` is not a layer: toasts are always drawn and never take keys.
```

## Globals

### `Lco`

App facts, services and asset lookup.

| Member | Note |
|---|---|
| `in property <int> api-major: 1;` | the major version of this file; it never changes within 1 |
| `in property <int> api-minor: 64;` | the minor version of this file: a minor only adds. A theme declares (`api = "1.N"` in theme.toml) the highest minor of what it uses |
| `in property <[string]> features;` | feature flags the app supports: "trailer", "achievements", "extensions", "overlay", "audio", "reader", "stats", "properties", "discovery" ... A theme lists the ones it needs in theme.toml `requires`; the loader refuses it if one is missing. 1.9: what a host lists is what it really has, so the lists differ. The console: themes, forms, osk, audio, organizing, artwork, and online-details (when it can look things up) and saves (when it can find the saves tool). NXE: space, audio, avatar and overlay (its music, channels, saves and online pages are its own and are not announced here). The in-game overlay process: overlay only. `lco-theme` and its mock list the full set (themes, extensions, forms, osk, audio, overlay, music, channels, avatar, saves, online, artwork and organizing) so that a theme can be checked. "overlay" says that the host can run the guide over a game: only NXE (and the mock) says it, and only while the overlay is on, the console does not, and it says nothing about whether this instance is that guide (that is `Lco.overlay`). Ask `Lco.has("x")` only for what a host that lists it really has; to know that a global is filled, check its data (an empty list, "" or -1 is "not known"), not this list. 1.10: NXE adds online, artwork and music to what it announces, as each of those pages moved onto the global of the same name. Not saves: its Save backups pages are still its own and its `Saves` global stays empty (`Saves.available` false). Intros and pads have no feature name: read `Intros.available` and `Pads.managed`. 1.14: NXE fills `Saves` too and lists "saves" when it finds Ludusavi; the sentence of 1.10 about saves no longer holds. 1.12: "presentmon": PresentMon for Linux is installed (its Vulkan layer is) and the host records and shows frame-time sessions: read the global `Frames` (`Frames.available`). NXE lists it; the console and the in-game overlay process do not. 1.25: "share": the host can keep the last minutes of the running game and take screenshots (the guide's Share tab: read `GuideMenu.share`). NXE lists it when the recorder program is installed; Settings then has a "captures" page. Nothing changes for a host that does not list it. |
| `in property <string> app-version;` |  |
| `in property <string> locale: "en";` |  |
| `in property <bool> rtl: false;` | right-to-left layout requested |
| `in property <length> screen-w;` | window size in logical pixels |
| `in property <length> screen-h;` |  |
| `in property <float> scale: 1.0;` | screen-h / 1080px: multiply design-time pixel values by this |
| `public pure function min-text() -> length;` | 1.1: the smallest text size a theme should draw: window height / 50 (21.6 px at 1080p). The widget library clamps every derived size to `WStyle.min-text`; pass `Lco.min-text()`. |
| `in property <bool> dev-mode: false;` | dev mode: lutris-console was started with --theme-dev (mock data may be on; a theme may draw its own debug outlines) |
| `in property <int> revision: 0;` | 1.1: changes whenever something a `pure` callback reads has changed (the game list was re-sorted or grew above, the pad family changed, ThemeStore was written), so a theme can mix it into a call to make the binding evaluate again (see the header). It only goes up and its value means nothing else. |
| `in property <bool> preview: false;` | 1.1: true on a preview instance (the theme builder): draw, but do not start timers or video; the host drops sound, Video, ThemeStore.set and focus calls from it |
| `pure callback asset(string) -> image;` | theme art by slot name. Order: user-assets, the theme's assets/, the extends chain, a placeholder. Pure: the result must not depend on anything but the slot. |
| `pure callback icon(string) -> image;` | icon by name from the built-in icon set or the theme's own icons/ 1.7: "source-<runner>" (`Game.runner`, "wine", "steam" ...) that no icon folder has is the runner's one-colour emblem from the user's Lutris, for the theme to `colorize`; when Lutris has none it is an empty image (width 0): draw the runner's name instead. |
| `pure callback tr(string) -> string;` | translated string (the key is the English text); identity when no translation exists |
| `callback sound(string);` | play a theme sound slot: move scroll accept back open close error toast launch favourite (silent if the theme has none). The app plays open, close, accept, back, launch, favourite, error and toast itself; a theme calls move and scroll, and only when its focused index really changed. One slot plays at most once per 50 ms. 1.9: or the id of a `[[slot]]` of the kind sound. Some of these the app plays by itself, so do not play them a second time: `accept-layer` and `back-layer` (accept and back in a layer; else accept and back), `list-click` (a value or a row the app changes; else move) and `page-in` (a page the app opens on top; else silent). 1.49: `tab` (a tab the app changes; else list-click), `key` (a key of the on-screen keyboard; else list-click), `capture` (a picture or a clip was saved) and `award` (something was earned; else toast). 1.57: a slot whose id begins with `voice-` is the voice of one thing, and the whole sound of its press: when what was pressed is asked for within 600 ms after it, the app's own accept is not heard on top |
| `pure callback token-color(string) -> color;` | 1.2: a neutral colour for a colour token the theme did not map (tokens are an open vocabulary: neutral red orange yellow green teal blue purple pink grey are the ones Rust uses) |
| `callback log(string);` | write a line to the app log with the theme id attached |
| `in property <int> design-height: 1080;` | 1.9: the height theme.toml was designed for ([design] height, 1080 unless it says otherwise) |
| `in property <int> design-width: 0;` | 1.9: the width that must fit ([design] width); 0 = any. With it a window that is narrower than the design (4:3, 5:4) makes everything smaller instead of cutting it off. |
| `out property <length> px: design-width > 0 && screen-w > 100px ? Math.min((screen-h > 100px ? screen-h : 1080px) / design-height, screen-w / design-width) : (screen-h > 100px ? screen-h : 1080px) / design-height;` | 1.9: one pixel of that design: `420 * Lco.px` is right at every window size |
| `in property <bool> overlay: false;` | 1.9: true in the overlay, a separate process that draws a theme's guide over a running game (its `guide/guide-view.slint`, else the `[overlay]` style of theme.toml). Since 1.49 the app starts it with the files of the theme that is shown, when its theme.toml names an `[overlay]` file, else with the NXE theme's. Then: `Nav.route` is "" (there is no page): draw only the layer that is open (`Nav.layer`, "main-menu" at the start), and paint no background (the window is transparent and the game shows through), no window dim, no rotated text and no animation that is not short. What is seeded: `Lco`, `Motion`, `Nav` (`route`, `layer`), `Library` (`recent` and `games` hold the last played, `favourites`), `Profile` (`name`, `initial`, `has-picture`, `picture`), `Session` (`has-running`, `running`, `primary`), `Input` (`hints`, `pad-family`, `glyph-set`, `pad-connected`, `down`, `pad-battery`, `last-device`), `System` (`time-text`, `clock-24h`, `date-text`, `user-name`, `user-initial`), `Tokens` and `Actions.main` and `Actions.power`; 1.18: `Browser`, while the bar of the web browser is up, and `TextEntry`, while something is typed; 1.19: `Toasts.items`, while the overlay shows a notice over the app in front; 1.21: `GuideMenu`; 1.34: `Captures`. What is not seeded and stays at its default: `Dialog`, `Music`, `Channels`, `Avatar`, `Creations`, `Online`, `Artwork`, `Saves`, `Decks`, `Forms`, `Intro`, `Intros`, `Pads` and the rest of `Library`, `Profile` and `Actions`. Nothing in the overlay answers `Lco.asset` or `Params.*-of`: they return an empty picture, and a grey, 0, false, "" or (`Params.options-of`) an empty list. `Lco.sound` is played by the app. A theme guards on `Lco.overlay` whatever it reads from the globals that are not seeded, and leaves out the row of the console's own exit (`ActionItem.quit`). It is not `Lco.has("overlay")`, which says that the host can run the overlay. |
| `pure callback has(string) -> bool;` | 1.9: is `name` one of `features`? Pure. |
| `pure callback asset-source(string) -> string;` | 1.9: whose file stands behind a slot: "user", "theme", or "" when there is none (`asset` then draws a grey checker: ask first and draw your own stand-in). For every kind of slot. Pure: mix `revision` in. |
| `pure callback font(string) -> string;` | 1.9: the font family behind a [[slot]] of kind "font": the user's file, else the slot's fallback. Pure: mix `revision` in. |
| `in property <bool> starting: false;` | 1.9: true for [motion] start_ms after the app itself started, and again after a game has ended, until the first key: the look's start moment. Never after a theme switch or a reload, never under reduced motion, and it holds no key back. 1.53: after a game it is said when the game's window closes, which is seconds before the game is gone from `Session.running`. It is not said when Home stood in front already. 1.54: when the app starts again with another theme it is said as the entrance of that one goes (`entering`). |
| `in property <bool> returning: false;` | 1.9: that moment comes after a game has ended (false: the app has just started). 1.53: true without `starting` when Home stood in front as the game ended: there is nothing to play, but this is the time to go back to where the game stands |
| `in property <string> arriving: "";` | 1.51: the user goes from a running game to the app, and this is how the app comes in: "dark" while the game's picture goes dark and the window comes to the front (draw black: the app lifts its own black from it when this ends), then "in" for `[motion] arrive_ms`: come out of the black. "" at any other time. Only for a theme that has `arrive_ms` in theme.toml; over any other one the app's black fades away by itself. Never under reduced motion, and it holds no key back. |
| `in property <bool> entering: false;` | 1.54: the entrance of this theme (`[entrance]` in theme.toml: what the screen showed while the app started again with it) goes now, over `out_ms`, and `starting` has begun with it. A picture of it with a `to` is on its way to the place where the theme has the same one: leave that away until this is false, the picture lies on it then. Never under reduced motion. |

### `Motion`

Master motion setting. All durations in a theme go through Motion.dur().

| Member | Note |
|---|---|
| `in property <float> scale: 1.0;` | 0 = reduced motion (no animation), 1 = as designed, up to 2 = slower |
| `in property <bool> reduced: false;` |  |
| `in property <bool> idle: false;` | 1.4: true while nobody is using the console: no input for `idle_after_s` seconds (60 by default), the console window is not the active one, a game is running, or the screen that shows the window is off or locked. An ambient animation (a pulse, a wave, a repeating marquee) must be finite or stop while this is true. |
| `public pure function dur(ms: int) -> duration;` | base duration in ms scaled by the user's motion setting |
| `in property <int> focus-ms: 150;` | 1.9: the times of [motion] in theme.toml, as designed (ms) |
| `in property <int> move-ms: 200;` |  |
| `in property <int> panel-ms: 200;` |  |
| `in property <int> page-ms: 300;` |  |
| `in property <int> leave-ms: 0;` |  |
| `in property <int> stagger-ms: 100;` |  |
| `in property <int> hero-ms: 500;` |  |
| `out property <duration> focus: scale * focus-ms * 1ms;` | 1.9: the same, ready to use: scaled by the user's motion setting, 0 when motion is reduced |
| `out property <duration> move: scale * move-ms * 1ms;` |  |
| `out property <duration> panel: scale * panel-ms * 1ms;` |  |
| `out property <duration> page: scale * page-ms * 1ms;` |  |
| `out property <duration> leave: scale * leave-ms * 1ms;` |  |
| `out property <duration> stagger: scale * stagger-ms * 1ms;` |  |
| `out property <duration> hero: scale * hero-ms * 1ms;` |  |
| `in property <string> focus-curve: "out-quad";` | 1.9: curve names of [motion], for Curves.by-name() of @lco/motion.slint |
| `in property <string> panel-curve: "out-quad";` |  |
| `in property <string> page-curve: "swift";` |  |

### `Params`

Theme parameters resolved from theme.toml (defaults, variant, palette, user overrides). Values also arrive as root properties named by each param's `target` (spec section 3.6).

| Member | Note |
|---|---|
| `in property <[Param]> items;` |  |
| `in property <int> revision;` | bumps whenever any value changed; bind to it to refresh derived values |
| `in property <string> variant;` |  |
| `in property <string> palette;` |  |
| `in property <float> font-scale: 1.0;` | 0.8 .. 1.6 |
| `in property <float> aspect: 1.7778;` | 1.4: width / height of the `design.aspects` entry of theme.toml nearest to the window's ratio (exact when within 0.01); the window's own ratio when the theme declares none |
| `public pure function color(key: string) -> color;` | 1.9: one parameter by its key, following its changes. An unknown key is transparent, 0, false or "" and `lco-theme check` reports it. A parameter read this way needs no property on the root. |
| `public pure function num(key: string) -> float;` |  |
| `public pure function flag(key: string) -> bool;` |  |
| `public pure function text(key: string) -> string;` |  |
| `pure callback color-of(string) -> color;` | 1.9: what the four functions above ask; use those |
| `pure callback num-of(string) -> float;` |  |
| `pure callback flag-of(string) -> bool;` |  |
| `pure callback text-of(string) -> string;` |  |
| `pure callback options-of(string) -> [Choice];` | 1.10: the choices of a select parameter (`[[param]]` with kind "select") by its key: `id` and `label`, and `checked` on the one in use. A key the theme does not declare gives an empty list and `lco-theme check` reports it (param-of-undeclared); a declared key of another kind gives an empty list and is not reported. The console and NXE answer from the active theme's `[[param]]`; the overlay answers an empty list |
| `public pure function options(key: string) -> [Choice];` | 1.10: `options-of` of a key, following the changes of the parameters; use this one |
| `callback preview(string, string);` | 1.10: show the choice `id` of the select parameter `key` for a moment without saving it; "" as `id` ends the preview. Only a host with a live preview does anything (NXE shows a backdrop that way; the console and the overlay do nothing), and it does not change `Params.text` or `revision`. 1.17: a host that previews says what it shows in `preview-key` and `preview-id` |
| `public pure function shown(key: string) -> string;` | 1.21: the choice of the select parameter `key` to draw now: the one a `preview` shows when it is for `key`, else the saved one (`text(key)`) |
| `callback set(string, string);` | 1.21: keep the choice `id` of the select parameter `key` (the host ignores an id the parameter does not offer, and one that is saved already). 1.57: a parameter of the kind toggle takes "true" and "false", for a switch on a page of the theme's own, such as its dark mode |
| `in property <string> preview-key;` | 1.17: the select parameter a `preview` is showing now; "" = none. A theme draws `preview-id` where it would draw `Params.text(preview-key)` while this is not "" |
| `in property <string> preview-id;` | 1.17: the choice it shows ("" with `preview-key` "") |

### `ThemeStore`

Key/value store for a theme (scroll memory, last tab). Values are strings. Since 1.4 the host keeps one store per theme id and saves it in the `theme_store` table of state.db: read when the theme is picked or becomes active, written 2 s after a set and on a switch or exit (a write that fails is tried again); at most 256 keys per theme, 256 bytes per key and 4096 bytes per value (more is refused). As a rule the saved keys are there before the theme's first screen is built. Where they come later (a state.db that opens late), `get` answers "" until then, `Lco.revision` changes when they come, and a saved value replaces what the theme set before it: a default that `init` sets because `get` answered "" is kept only where nothing was saved. A preview instance's writes are dropped, and a first start has an empty store, so a theme must still work with one. 1.56: what a theme kept here can become a setting of it without being lost: a `[[param]]` of the kind select that the user has not set has the value kept here under the same key, if that is one of its choices.

| Member | Note |
|---|---|
| `pure callback get(string) -> string;` |  |
| `callback set(string, string);` |  |

### `Nav`

Route stack, layer stack and focus zone reporting.

| Member | Note |
|---|---|
| `in property <string> route: "home";` | current page id (see the vocabulary above) |
| `in property <string> params;` | route parameter: a game key, a collection id, a query... |
| `in property <string> previous-route;` |  |
| `in property <string> action: "none";` | how we got here: "push" / "pop" / "replace" / "root" / "none" (for transition animation). "replace": the same route shows another form (the settings swap their page for the controller layout and back): a page that comes that way should stand at once, nothing left. |
| `in property <int> stack-depth: 1;` |  |
| `in property <bool> can-back: false;` |  |
| `in property <string> layer: "none";` | top layer id or "none" |
| `in property <string> layer-params;` |  |
| `in property <[NavRoot]> roots;` | destinations to present as roots: the manifest roots the app can reach (extension roots are not built yet; a theme must not expect them) |
| `in-out property <string> zone;` | the theme reports its active focus zone ("shelf", "tabs", "grid", "buttons"...) so the hint bar can follow it. Rust reads it after every key or pointer press it sees and, after a route or layer change, up to five times 100 ms apart until the new page's zone lands. Rust writes it itself only for D82 (phase 4 spec 6.0): "empty" when a Library view empties, and "grid" when games come back while the zone is still "empty"; it never keeps or replays these writes |
| `callback go(string, string);` | go to a page: Nav.go("game", key), Nav.go("library", ""), Nav.go("collection", id) |
| `callback back();` | pop the top layer if any, else the page. Rust decides; the theme just asks. |
| `callback open-layer(string, string);` |  |
| `callback close-layer();` | close the top layer |
| `callback remember(string, int);` | remember a selection index for a screen id so returning restores it (the app files the game a theme selects on a list page itself, so `library`, `collection` and `hidden` need no call) |
| `pure callback recall(string) -> int;` |  |
| `in property <int> focus-gen: 0;` | 1.9: goes up each time the host calls lco-focus(): a screen that is not the root can watch it |
| `in property <int> root-index: -1;` | 1.9: the place of the current page in `roots`; -1 when the page is none of them |
| `callback step-root(int, bool);` | 1.9: one root to the left (-1) or to the right (1); at an end nothing happens unless the flag is true |
| `in property <string> leaving;` | 1.9: the page that plays its exit, "" = none. Draw it too: if Nav.route == "home" // Nav.leaving == "home" : Home { } Set for [motion] leave_ms after a page change (never under reduced motion); a new change ends it at once. The page has no keys any more, and what it shows is live: where both pages read `Library.games`, it sees the new list. |
| `in property <string> leaving-params;` |  |
| `in property <string> page;` | 1.9: a page of the theme's own ([screens] pages), drawn while `route` is "home": its name, "" = Home itself. It is a page like any other: B goes back, `recall` and `leaving` work. The app opens one by itself in two cases only: "group" for Channels.sub, and "first" when the look is used for the first time (each only if the theme declares it). |
| `in property <string> leaving-page;` |  |
| `callback open-page(string);` |  |

### `Library`

The game library: lists, shelves, selection, sorting, filters.

| Member | Note |
|---|---|
| `in property <[Game]> games;` | games of the current view (library page, a collection, hidden games) |
| `in property <int> total;` |  |
| `in property <int> hidden-count;` |  |
| `in property <bool> loading;` |  |
| `in property <string> view-id;` | "all" / "recent" / a collection id |
| `in property <string> view-title;` |  |
| `in property <string> view-subtitle;` |  |
| `in property <string> view-kind;` |  |
| `in property <string> empty-reason;` | 1.2: why the list is empty: "" / none / no-games / filtered-out / empty-category / no-hidden / playlist-empty / offline |
| `in property <string> empty-action;` | 1.2: an action id offered in the empty state; the `empty` zone's A runs it with Actions.invoke(id, ""); `library.clear-filters` when filtered-out |
| `in property <string> empty-note;` | 1.2: a second line under the empty-state text; "" = none |
| `in property <string> view-count-text;` | 1.21: the title of the view and its game count, worded by the host: "Favourites:  3 games" (a colon and two spaces after a title; the count alone when there is no title) |
| `in property <string> filter-summary;` | 1.21: what follows `view-subtitle` when the view is filtered: "   /   " and the label of the first chip, " +N" for the others; "" when no filter is on |
| `in property <string> empty-text;` | 1.21: what the list says when it has no game, by `empty-reason`, then a blank line and `empty-note` when there is one (a theme draws it only while the list has no game) |
| `in property <string> empty-action-label;` | 1.21: the word on the button of the empty state, by `empty-action` ("Clear filters" for `library.clear-filters`, else "Continue"); "" when there is no action |
| `in property <string> selected-section;` | 1.2: the id of the section that holds the selected game; "" when group-by is none |
| `in property <int> selected-section-index: -1;` | 1.3: the index in `groups` of the section that holds the selected game; -1 when group-by is none or nothing is selected (a grouped view puts its focus there without searching) |
| `in property <int> selected-in-section: -1;` | 1.3: the index of the selected game in that section's `games`; -1 when none |
| `in property <[Collection]> tabs;` | tab strip of the library page: All, Favourites, Recent, then the user's categories that are on the strip ("Show on tab strip", `collection.pin`). Ids are `all`, `favourites`, `recent` and `cat:<console_category id>` (never the Lutris id); `Collection.kind` is `category` for a category tab; a category whose fold equals a built-in title is titled "<name> (category)". Never the runner, which is only the badge on a card (Rust builds it; a theme draws what it gets and wraps LB and RB at the ends) |
| `in property <int> active-tab;` |  |
| `in property <[Collection]> collections;` | every collection, for the categories page and pickers |
| `in property <[Section]> shelves;` | shelves for Home, in display order (recent, favourites, running, playlists...) |
| `in property <[Game]> recent;` |  |
| `in property <[Game]> favourites;` |  |
| `in property <[Section]> groups;` | grouped view: sections instead of one list when grouping is on |
| `in-out property <int> selected-index: 0;` | the theme sets this to the index it focused in `games`; Rust updates `selected` |
| `in property <GameDetail> selected;` | details of the selected game (also valid, all empty, when the list is empty) |
| `in property <SideGame> side;` | 1.53: the game in front as a panel beside the list shows it, once the selection rests; while it runs on quickly (a held key) `key` is "". Only for a theme that names a size for it (`side` in the table `[pictures]` of its theme.toml); empty otherwise |
| `in property <bool> has-selected: false;` |  |
| `in property <string> sort: "name";` |  |
| `in property <string> sort-label;` |  |
| `in property <[Choice]> sorts;` |  |
| `in property <[Facet]> facets;` |  |
| `in property <[FilterChip]> filters;` |  |
| `in property <[Choice]> group-modes;` | 1.1: grouping ("none", "runner", "genre", "year", ...) and sort direction (`sort-desc` is read-only: call `toggle-sort-dir()` to change it) |
| `in property <string> group-by: "none";` |  |
| `in property <bool> sort-desc: false;` |  |
| `callback set-group(string);` |  |
| `callback toggle-sort-dir();` |  |
| `callback set-range(string, float, float);` | 1.1: set a range filter on a ranged facet (field, min, max) |
| `callback select(int);` |  |
| `callback select-key(string);` | select by key (used on Home shelves, the game page, search results) |
| `callback open-collection(string);` |  |
| `callback select-tab(int);` |  |
| `callback set-sort(string);` |  |
| `callback cycle-sort();` |  |
| `callback toggle-favourite(string);` |  |
| `callback toggle-hidden(string);` |  |
| `callback select-in(string, string);` | 1.2: select a game in a grouped view: (section id, game key); the same key can be in several sections |
| `callback select-tab-id(string);` | 1.2: select a tab by Collection.id (the index version select-tab stays for 1.1 themes) |
| `callback toggle-group(string);` | 1.2: collapse or expand a grouped section by id |
| `callback cycle-facet(string, string);` | 1.2: off, include, exclude, off for a facet value: (field, value); value "" is the Unknown row |
| `callback set-facet-mode(string, string);` | 1.2: (field, "any" / "all") for a set facet |
| `callback search-facet(string);` | 1.2: opens the text entry that filters a facet's values |
| `callback clear-facet(string);` | 1.2: removes that facet's own filter |
| `callback toggle-facet(string, string);` | Kept for 1.1 themes with a two-state meaning (off or include); it had no handler in phase 3. New themes call cycle-facet. |
| `callback remove-filter(string);` |  |
| `callback clear-filters();` |  |
| `callback reroll(string);` | pick new random games for a discovery shelf |
| `callback create-collection(string);` |  |
| `callback rename-collection(string);` | Rust opens the text entry for it (owner `rename:<collection id>`, for example `rename:cat:3`); the call itself renames nothing. Ignored for All, Favourites, Recent and Hidden. |
| `callback delete-collection(string);` | Rust opens the app's own confirmation window (D34), which no theme can answer; the games stay in the library, and the delete has a 10 s Undo. Ignored for the built-in tabs. |
| `callback move-collection(string, int);` |  |
| `pure callback find-index(string) -> int;` |  |
| `in property <[Collection]> collection-list;` | 1.21: what a list of collections shows: `collections`, or `tabs` while there are none |
| `callback activate-collection(string);` | 1.21: A on a collection: the host opens it; for the hidden games it goes to route hidden, and does nothing when there are none |
| `in property <[LibraryRow]> rows;` | 1.21: the rows of the games list, in order: a name row for each group, then its games |
| `in property <int> selected-row: -1;` | 1.21: where the selection stands in `rows`; -1 = none |
| `callback select-row(int);` | 1.21: the host selects the game of row `i` (a name row selects nothing) and answers with `selected-row` |
| `in property <string> sort-dir-text;` | 1.22: "Descending" or "Ascending", by `sort-desc` |
| `in property <int> sort-index: -1;` | 1.22: the place of `sort` in `sorts`; -1 when it is not there |
| `in property <int> group-index: -1;` | 1.22: the place of `group-by` in `group-modes` ("" and "none" are the same mode); -1 when it is not there |

### `Presets`

1.2: the Presets section of the filter panel (saved filters). Not tabs in phase 4.

| Member | Note |
|---|---|
| `in property <[Preset]> items;` |  |
| `in property <string> active-id;` |  |
| `in property <bool> dirty;` | the current filter differs from the active preset |
| `in property <string> active-name;` | 1.21: the name of the active preset, "" when none |
| `callback apply(string);` |  |
| `callback save-new();` |  |
| `callback save-as-playlist();` | Rust opens text-entry (owner create:playlist), then the rule editor with the current rule |
| `callback overwrite(string);` | one write, same id and name, while `dirty` |
| `callback rename(string);` |  |
| `callback delete(string);` | asks in the app's own confirmation window |
| `in property <string> overwrite-text;` | 1.22: "Save the changes to" and `active-name` |

### `Manage`

1.2: one editor for tags, statuses and custom fields.

| Member | Note |
|---|---|
| `in property <string> kind;` | "tags" / "statuses" / "fields" |
| `in property <string> title;` |  |
| `in property <[ManagedItem]> items;` |  |
| `in property <int> selected: 0;` | the selected row, an index of items (a New row is not counted; -1 is the New row, named while a new item's name is asked); a theme moves its focus there when the value changes |
| `in property <bool> can-add;` |  |
| `in property <string> add-label;` |  |
| `callback add();` |  |
| `callback rename(string);` |  |
| `callback delete(string);` | asks in the app's own confirmation window |
| `callback move(string, int);` | statuses and custom fields (ManagedItem.can-move): (id, step) |
| `callback set-flag(string, bool);` | the pointer's way to a row's own flag control (ManagedItem.flag, "Counts as finished" or "Show in filters"): (id, value); the same write as the menu row managed.toggle-flag |
| `callback edit(string);` | A on a row: Rust opens that row's menu (kind "managed"); a theme never decides what A means |
| `callback done();` | a theme's own Done or close control; does what B does (pops the page) |

### `Rules`

1.2: the rule editor (route "categories", params "rules:<playlist id or new>"). Arguments: a parent is a group node id ("" = the root group); a node is a RuleNode.id. The field, operator and value pickers are one edit: nothing is applied until the last accept, and B in any of them closes the whole chain.

| Member | Note |
|---|---|
| `in property <string> name;` |  |
| `in property <[RuleNode]> nodes;` | nodes[0] is always the root group (kind "group", depth 0, id "root"); every other node is below it |
| `in property <int> match-count: -1;` | -1 while computing (draw an em dash) |
| `in property <string> sentence;` | "All of: Runner is Wine or Linux; ..." |
| `in property <[Choice]> fields;` | Choice.detail = namespace, for grouping |
| `in property <string> sort;` | current sort key ("" = the playlist default) |
| `in property <[Choice]> sorts;` | the editor lists every sortable field (Library.sorts lists only those with a known value) |
| `in property <int> limit;` | 0 = no limit |
| `in property <bool> dirty;` |  |
| `in property <bool> can-save;` |  |
| `in property <string> error;` |  |
| `callback add-rule(string);` |  |
| `callback add-group(string, string);` | (parent, mode: all/any/none) |
| `callback remove(string);` |  |
| `callback pick-field(string);` | opens the field Picker for that leaf (owner "rules-field") |
| `callback pick-op(string);` | owner "rules-op" |
| `callback edit-value(string);` | owner "rules-value": a picker, text entry or number, by value-kind |
| `callback set-mode(string, string);` | (node, all/any/none) |
| `callback edit-sort();` | A on the Sort row: Rust opens a Picker (owner "rules-sort") over `sorts` |
| `callback edit-limit();` | A on the Limit row: Rust opens the TextEntry (layout "number", owner "rules-limit", 0 to 5000) |
| `callback set-name();` |  |
| `callback save();` |  |
| `callback cancel();` |  |
| `in property <string> match-text;` | 1.22: the number of games it matches as words: an em dash while it is being worked out, else "1 game" or "N games" |
| `in property <string> title-text;` | 1.22: `name`, or "New smart playlist" while it has none |
| `in property <string> sort-text;` | 1.22: the sort as words: "Playlist default" for no key, else the label of the sort that has the id `sort` |
| `in property <string> limit-text;` | 1.22: `limit` as words: "None" for no limit, else the number |

### `Session`

Launch, stop and running games.

| Member | Note |
|---|---|
| `in property <[RunningInfo]> running;` |  |
| `in property <bool> has-running: false;` |  |
| `in property <RunningInfo> primary;` | the one to show in the Playing Now card |
| `in property <SplashInfo> splash;` |  |
| `callback launch(string, string);` | launch a game; the second argument is a launch action id, empty for the default |
| `callback stop(string);` | ask to stop: Rust opens the confirmation (Cancel is the default). 1.9: when the user confirms, the game is killed (SIGKILL; there is no soft stop and no wait for it to save): its processes, and for a Steam game only the subtree of the reaper that Steam started for it, never Steam itself. |
| `callback focus-running(string);` | bring a running game's window forward / open its game page |
| `callback cancel-launch();` | 1.9: the user does not want the game after all: the splash goes (`Session.splash.active` is false), the game does not come (what is started of it by then is ended, never a game that has the screen), and Play works again at once. It does not leave the page: a theme that shows the splash page does `Session.cancel-launch()` and then `Nav.back()` (B on the splash). In the console it is also the action "game.cancel-launch"; NXE has no such action. 1.21: the NXE console also leaves the splash page when it is on top (the same step as `Nav.back()`), so B on the splash is just this callback; the Hub does not, a theme there still does `Nav.back()` itself |
| `callback play(string);` | 1.21: start the game, or go back to it when it runs (as `focus-running` does); the launch action is the default |

### `Search`

Search results. Typing happens in TextEntry (owner "search").

| Member | Note |
|---|---|
| `in property <string> query;` |  |
| `in property <[Game]> results;` |  |
| `in property <int> result-count;` |  |
| `in property <string> count-text;` | 1.21: the count above the results, worded by the host ("3 games", "1 game"); "" while nothing is typed |
| `in property <string> empty-text;` | 1.21: what the page says when there is no result: "Search your games by name." before anything is typed, else "No games match." |
| `in property <[string]> recent-queries;` |  |
| `in property <[Choice]> scopes;` |  |
| `in property <string> scope;` |  |
| `callback begin(string);` | start a search with optional first text (a typed character); Rust opens the page |
| `callback submit();` |  |
| `callback cancel();` |  |
| `callback pick-recent(string);` |  |
| `callback clear-recent();` |  |
| `callback set-scope(string);` |  |

### `TextEntry`

The text entry model behind the on-screen keyboard and the physical keyboard. One instance serves search, form rows, renaming and extension prompts; `owner` says which.

| Member | Note |
|---|---|
| `in property <bool> active: false;` |  |
| `in property <string> owner;` | "search" / "form:<row-id>" / "rename:<id>" / "prompt:<id>" (open; phase 4 adds the `create:<kind>`, `rename:cat:<id>`, `rename:pl:<id>` and other owners of spec 7.1). 1.29: "profile-name" (the name of a controller layout profile, typed on the pad keyboard). 1.18: "web-address" (the web browser's address, layout "url") and "web-page" (the field of the page that has the focus), over `Browser`. 1.60: "chat:<id>" (a message to this friend, `Friends`; accepting sends it) |
| `in property <string> title;` |  |
| `in property <string> value;` |  |
| `in property <string> placeholder;` |  |
| `in property <string> layout: "text";` | "text" / "email" / "number" / "url" / "path" / "hex" / "password" (open); picks the key set. 1.2 adds "date" (digits and "-": YYYY-MM-DD, YYYY-MM or YYYY; the digit page, with backspace and "Today") |
| `in property <bool> secret: false;` | show dots instead of the value |
| `in property <int> cursor;` | the caret position, counted in characters of `value` (Unicode characters: not bytes, and not grapheme clusters, so an emoji with a joiner counts as several) |
| `in property <string> before-cursor;` | 1.1: the first `cursor` characters of `value` (bullets for a secret). Slint cannot cut a string, so a theme measures this text to place the caret. |
| `in property <int> max-length;` |  |
| `in property <bool> shift: false;` |  |
| `in property <bool> caps: false;` |  |
| `in property <string> page: "alpha";` | "alpha" / "symbols" / "numeric" |
| `in property <[OskRow]> keys;` |  |
| `in property <string> error;` |  |
| `in property <[Choice]> suggestions;` | 1.2: suggestions under the field (tag names, field values); Up from the top key row enters zone osk-suggestions |
| `in property <bool> multiline: false;` | 1.2: Return inserts a newline and Menu commits |
| `in property <string> hint;` | 1.2: one line of help under the field |
| `in property <string> done-label;` | 1.19: the word on the key that accepts the value, "" for the theme's own (such as "Done"). "Enter" while each key goes straight into a one-line field of a web page (owner "web-page"): accepting presses Enter there, as a search or a sign-in wants |
| `callback press(string);` | press a key by its action string |
| `callback pick-suggestion(string);` | 1.2: take a suggestion by Choice.id |
| `callback type(string);` | text typed on a physical keyboard (may be several characters on paste) |
| `callback move-cursor(int);` |  |
| `callback clear();` |  |
| `callback commit();` | accept the value |
| `callback cancel();` |  |
| `in property <[OskRow]> pad-grid;` | 1.21: the typing keys alone, row by row, for a theme that draws the page's other keys (shift, space, move, clear, done...) as keys of its own around them. On the letters page of the host's own QWERTY rows the grid is the pad grid: a to z in order, the digits at the right, then `- @ _ 0 .`, where `@` is `/` for the url and path layouts; it is cased by shift or caps. On other pages it is the rows of `keys` without their edge keys |
| `in property <[OskKey]> side-keys;` | 1.21: six keys in a fixed order: 0 cursor left, 1 symbols or letters, 2 capitals, 3 cursor right, 4 clear or new line, 5 done. The labels are the host's words, ready to draw; `enabled` is false where the key does nothing on this page or layout; `active` is true on key 2 while capitals are on. Press one with TextEntry.press(action), or clear() for "clear" and commit() for "done" |
| `in property <[OskRow]> type-grid;` | 1.49: `pad-grid` in the order of a typewriter, for a theme that draws such a keyboard: the digits on top, then the letters of q to m, ten keys in every row (the last ones of a row are punctuation: `'` or `/` or `@`, and `, . -`); cased by shift or caps. On every other page it is `pad-grid` |

### `Actions`

Context menu, submenu, main menu, power menu and game buttons. Rust merges core and extension actions into these lists.

| Member | Note |
|---|---|
| `in property <[ActionItem]> game;` | buttons and quick actions for the selected game, in order (Play/Stop first) |
| `in property <[ActionItem]> menu;` | the open context menu or submenu |
| `in property <string> menu-title;` |  |
| `in property <string> menu-subtitle;` | 1.21: a line under the title of the open menu (the game's subtitle when the menu is about the game in front), else "" |
| `in property <int> menu-depth;` |  |
| `in property <string> menu-state;` | 1.2: "" / "normal" / "running" / "hidden" ('' = normal): the state of the target game |
| `in property <string> menu-target-kind: "none";` | 1.1: what the open menu is about: "game" / "collection" / "section" / "none" and its id. 1.2 adds the open values "managed" / "rule-node" / "pair" / "preset" / "undo" (`undo` is the menu of the `empty` zone: Undo rows only, newest first, at most three). A menu that can follow a delete ends with Undo rows after a divider (ActionItem.group = "undo", id "undo:<token>"; a bare "undo" means the newest). The target is pinned when the menu opens. |
| `in property <string> menu-target-id;` |  |
| `in property <[ActionItem]> main;` | entries of the main menu: nav.* destinations, Playing Now, extension "main" actions |
| `in property <[ActionItem]> power;` |  |
| `in property <[ActionItem]> pause;` | legacy (see "pause" above): the console still fills it, no host opens the layer; kept so that an old theme works |
| `callback invoke(string, string);` | run an action. The second argument is the game key, empty for global actions. |
| `callback invoke-on(string, string, string);` | 1.1: run an action on a target: (action id, "game"/"collection"/"section"/"none", target id) |
| `callback invoke-menu(string);` | 1.21: run a row of the open menu by its id; the host knows the menu's target (`menu-target-kind` and `menu-target-id`) and picks `invoke` or `invoke-on` itself, the game in front being the target of a menu with none |
| `callback open-sub(string, string);` |  |
| `callback close();` |  |

### `GuideMenu`

1.21: the guide's rows after the host has sorted them into tabs. The host decides which tab a row belongs to, how many rows each tab shows, which icon is blanked and where the Quick launch row stands; the theme draws the rows in this order and keeps the cursor. Rows are `ActionItem`s as in `Actions.main`; read the `group`, never an id: "main", "power", or "quick" (the Quick launch row, which opens the shelf of all games instead of invoking an action: only the console has it).

| Member | Note |
|---|---|
| `in property <[ActionItem]> player;` | 1.21: the player's tab (Home, Quick launch, the profile, the running game's rows ...), at most 23 rows of `Actions.main`, the Quick launch row counted in (the console only). The `icon` is already blank for a place of the app. 1.35: while a game runs a hot row (`group` "hot", see `ActionItem.level`) stands after the game's own rows: the volume of that game alone ("Game volume"; dim with the hint "No sound" while the game plays nothing). It is not one of the 23. 1.52: after it a row of the group "toggle" for each frame rate overlay that is in that game now: "MangoHud" (`hot.mangohud`) and "PresentMon" (`hot.presentmon`). `Actions.invoke(id, "")` shows or hides it. Not among the 23 either. 1.53: what a theme says in the table `[guide]` of its theme.toml counts in all these lists: `leave_out` (ids of rows it does not have), `[guide.names]` (what it calls one), and with `card = "menu"` these hot rows stand in the menu of `foot` and not here. |
| `in property <[ActionItem]> controllers;` | 1.21: the Controllers tab (at most 8 rows of `Actions.main`). 1.27: always empty, the tab is gone (one row "Controllers" with the id `nav.controllers` stands on the player's tab); a theme that draws tabs reads `tab-list` and `tab-kinds`. |
| `in property <[ActionItem]> system;` | 1.21: the System tab: at most 8 rows of `Actions.main` (Settings, Extensions), then every row of `Actions.power`; over a running game (`Lco.overlay`) the row flagged `quit` is left out. 1.35: the hot rows stand first, above Settings (`group` "hot", see `ActionItem.level`): "Volume" (the PC's sound; A mutes it) and "Brightness" (the screens), each only where the host can read and set it. They are not among the 8. 1.53: to a theme with `[guide] power = "menu"` one row "Power" (`power.menu`, group "menu") comes instead of every row of `Actions.power`. It is always the last one, whatever other rows there are. |
| `in property <[string]> tabs;` | 1.21: the five tab names in order: favourites, games, the player's own (the profile name, "Home" without one), controllers, system. 1.27: still the five names of 1.21 (a theme that draws tabs reads `tab-list`). |
| `in property <[string]> empty;` | 1.21: per tab, the text of its empty state ("" for a tab that is never empty). 1.27: superseded by `tab-empty` (the old five-tab order: its fourth entry is the Controllers text, which is no longer a tab). |
| `in property <string> quick-head;` | 1.21: the heading of the Quick launch shelf. |
| `in property <[ActionItem]> shelves;` | 1.21: the pages of the Quick launch shelf, in order (the last played, the favourites, what the library shows now): `label` and `icon` only. |
| `in property <[string]> shelf-empty;` | 1.21: per shelf, the text of its empty state. |
| `in property <[ActionItem]> share;` | 1.25: the Share tab, the sixth and last: "Take screenshot", "Save the last ..." rows, "Start recording" / "Stop recording" and "Capture settings", worded by the host; empty while no game runs (no tab). `id` is `share.shot`, `share.save.<seconds>`, `share.record` or `nav.captures`; `hint` carries why a row is off ("Recording is off") or the running time of a recording; `enabled` false: draw it dim, it does nothing. A theme runs a row through `Actions.invoke(id, "")` like any other; the host does the work (over a game the overlay process does it and the guide stays open) and shows the result as a notice. 1.34: `share` is exactly three rows, in this order: `share.shot` "Take screenshot", `share.save` "Save gameplay" (`has-submenu` true; its `hint` is the recorder's state, "Recording · 12:40" or ""; enabled when any row of `share-options` is) and `nav.captures` "Capture settings". The lengths moved to `share-options`; the host no longer sends `share.record`. A `fresh` list: a model a theme copies or watches sees a new list at each change. |
| `in property <string> share-name;` | 1.25: the name of the Share tab ("Share"), "" when there is no such tab (no game runs, or the host has no Share). |
| `in property <[string]> all-tabs;` | 1.25: every tab name in order: the five of `tabs`, then `share-name` when it is not "". A theme that draws a tab line draws these; `tabs` keeps its five names. |
| `in property <[string]> tab-list;` | 1.27: the tab names in the order the host chose, the Share tab included while a game runs: Favourites, Games, the player's own, Share (only over a running game), System. The Controllers tab is gone. A theme that draws a tab line draws these and counts nothing itself; `tabs` and `all-tabs` keep their 1.21 and 1.25 meaning. A `fresh` list: a model a theme copies or watches sees a new list at each change. |
| `in property <[string]> tab-kinds;` | 1.27: what each tab of `tab-list` is, same length and order: "favourites" / "games" / "player" / "share" / "system". Read the kind, never the index: "favourites" and "games" are lists of the library (`Library`), the others are the lists of this global (`player`, `share`, `system`). A `fresh` list. |
| `in property <[string]> tab-empty;` | 1.27: per tab of `tab-list`, the text of its empty state ("" for a tab that is never empty). A `fresh` list. |
| `in property <int> tab-start;` | 1.29: the index in `tab-list` of the tab the guide opens on: the one whose kind is "player". A theme that opens the guide jumps to it instead of counting tabs. 0 when the list has no such tab. Changes with `tab-list`. |
| `in property <bool> share-open;` | 1.34: the Save gameplay dropdown of the Share tab is open: the rows of `share-options` stand under the row `share.save`. The host opens and closes it (`share-drop`); a theme draws it and moves its bar into it. |
| `in property <[ActionItem]> share-options;` | 1.34: the dropdown's rows: every `share.save.<seconds>` length the host offers ("Save the last 30 s", ...), worded by the host with `hint` and `enabled` as in `share`. `share.save.900` is always among them: `enabled` false with a `hint` that says what to change while less than 15 minutes is kept. A theme runs one through `Actions.invoke(id, "")`. Empty while the dropdown is closed or the host has nothing to offer. A `fresh` list. |
| `callback share-drop(string);` | 1.34: the dropdown: "open" / "close" / "toggle". A on the row `share.save` is `Actions.invoke("share.save", "")` like any row (the host toggles the dropdown); B or Left inside the dropdown sends "close" |
| `callback nudge(string, int);` | 1.35: one step of a hot row (a row of `player` or `system` whose `group` is "hot"): its `id` and the direction, -1 (left, less) or 1 (right, more). The host changes the setting by its own step (5 %) and writes the row again with the new `level` and `hint`; a row that is not `enabled`, or is at its end, stays as it is. A theme sends the step and draws what comes back: it keeps no value of its own. |
| `in property <string> menu-id;` | 1.39: the small menu of a row of this guide: the `id` of the row it belongs to, "" = none is open. A row with `has-submenu` opens its menu with A (`Actions.invoke(id, "")`, like any row; the host decides, and a second A on the row closes it). At most one is open. A theme draws `menu-items` in a small box at that row and moves its bar in there; the host closes the menu when the guide closes or when nothing is left to show. Two rows have one: "hot.levels" of `system` (group "menu", "Volume and brightness": to a theme that says `api` 1.39 or later this one row comes instead of the two hot rows) and "share.save" of `share` (then `share-open` is true too, and `menu-items` are the `share-options`: a theme draws either, not both). The third is no row of the guide: "game.more" of `Actions.menu` (group "menu", "More options" of a game's menu, the layer `context-menu`). It opens with `Actions.invoke-menu(id)`, like any row there, and so do the rows of its menu (one may open the layer `submenu`: the menu is open again when that one closes). Back closes the menu first, then the layer. The layer in front draws the open menu, so a guide under a game's menu draws none. 1.53: two more, each for a theme that asks for it in `[guide]`: "power.menu" of `system` (Sleep, Restart, Shut down, and at the very end Quit, which is not there over a game) and "hot.card", which is no row but the `action` of `foot`: what can be changed in the game that runs, or what can be done with the one played last. |
| `in property <[ActionItem]> menu-items;` | 1.39: the rows of the open menu. A row of the group "hot" is changed where it stands, as in 1.35: left and right call `nudge(id, dir)`, A does something only when `glyph` is "a". Every other row runs through `Actions.invoke(id, "")` when it is `enabled`, and the host closes the menu. While a menu is open the host also turns the right stick into the direction keys, so both sticks and the D-pad work in it: a theme handles the keys only. Empty while no menu is open. A `fresh` list. |
| `callback menu-close();` | 1.39: close the small menu (B in it, or the tab was left). Nothing happens when none is open. |
| `in property <[GuideCard]> cards;` | 1.49: what there is to tell now, as cards (see `GuideCard`), in the order to draw them: the game that runs, the downloads that move, its newest capture, its news, the games played before. Only for a theme that asks for them with `cards = true` in the `[overlay]` table of its theme.toml, in the console's own guide and over a game; empty otherwise, and when there is nothing to tell. A card with a `text` or `rows` is opened by the theme itself (the host is not told); any other one runs its `action`. The words and the progress change while the guide is open, and a card may come or go: each is written where it stands, so the others are not built again (a copy of the list changes with it, and `changed cards` does not run) |
| `in property <GuideCard> foot;` | 1.53: one card for the foot of a tab whose rows leave room there: the game that runs (`id` "playing", `head` "Playing now", for an app "Open now" and no picture, `line` how long), else the one played last ("game", "Last played"). `id` is "" when there is neither. Its picture is `wide` when `has-wide`, exactly as large as `foot` in `[overlay.pictures]` of the theme.toml says, else `picture`: a square as high as that. Only for a theme that names that size, in the console's own guide and over a game. `text` and `rows` are empty, and so is `action`: it takes no key. To a theme with `[guide] card = "menu"` its `action` is "hot.card" while there is something to do with that game: `Actions.invoke(action, "")` opens the small menu of that `menu-id`, with the game's volume and overlays, its page and its options (Play first for a game that does not run) |

### `Dialog`

| Member | Note |
|---|---|
| `in property <bool> open: false;` |  |
| `in property <DialogSpec> spec;` |  |
| `callback respond(int);` | The theme's answer: the index of the pressed button in `spec.buttons`, nothing else. The host decides what the index means. In the console, whose order is Cancel first, any answer other than 1 (Cancel, B, Escape) closes the question at once; the one exception is the unsaved-changes guard (buttons Cancel, Save, Discard), where index 2 (Discard) is gated like index 1 (Save). `respond(1)` there counts only for the top dialog layer, after an accept press the host saw since the dialog opened (Enter, Space, pad A, a click or a touch; arrow keys and D-pad moves do not count) and after 300 ms on screen. A theme that answers on a timer is ignored. 1.9: NXE sends the action first (Yes is index 0) and does not gate the answer. A theme that hard-codes "1 is Yes" would cancel every NXE question: report the index of the button the user pressed, and for B the `cancel-index`. It never answers the app's own confirmation window (phase 4 spec 4.4, D67), which no theme callback reaches. |
| `callback cancel();` | 1.21: the player backed out (B, Escape, a press outside): the host answers with `spec.cancel-index`, or with the one button of a dialog that is not "progress", or with nothing. A theme calls it instead of working that out. |
| `callback tick(bool);` | 1.59: the user ticks (true) or unticks the box `spec.tick-text`. Nothing is answered by it |

### `Picker`

A generic list chooser: Add to category (multi), pick a runner, extension prompts.

| Member | Note |
|---|---|
| `in property <bool> open: false;` |  |
| `in property <string> owner;` |  |
| `in property <string> title;` |  |
| `in property <[Choice]> items;` |  |
| `in property <bool> multi: false;` |  |
| `in property <int> selected: 0;` | the row the list opens on and follows while open; a new owner while the layer is open (the next picker of a chain) is a new list that starts on it too |
| `in property <string> empty-text: "Nothing here yet";` | 1.21: the words for a list with no rows, worded by the host ("Nothing here yet") |
| `callback pick(int);` |  |
| `callback toggle(int);` |  |
| `callback pick-id(string);` | 1.2: by Choice.id. Rust rewrites a list after every write, so a theme uses these; the index versions stay for 1.1 themes |
| `callback toggle-id(string);` |  |
| `callback done();` |  |
| `callback cancel();` |  |

### `Toasts`

1.19: the overlay draws them too, with no game page or guide up: a notice over the app in front (the web browser's downloads and zoom) is one item, id "browser", in the theme's toast view; nothing in it can be pressed (`activate` and `dismiss` are not answered there) and clicks go through it to the app.

| Member | Note |
|---|---|
| `in property <[ToastItem]> items;` |  |
| `callback dismiss(string);` |  |
| `callback activate(string);` |  |
| `callback press(string);` | 1.21: a press on a toast, by id: the host runs `activate` when the toast has an `action-label`, else `dismiss` |
| `in property <[ToastItem]> history;` | 1.49: what came by itself since the console started (a download that ended, a mod that is in its game, a capture, a thing earned), the newest first, 30 at most. The answers to a press of the user ("Added to favourites") are not kept, nor is what is over in a moment (a controller that connects). The guide over a game has the same list. For a theme with `[notices]` in its theme.toml; empty for every other |
| `in property <int> unseen: 0;` | 1.49: how many of `history` the user has not seen yet (a dot with a number); `seen()` makes it 0 |
| `in property <bool> quiet: false;` | 1.49: Do not disturb: news no longer pops up, neither in the console nor over a game, but is still kept in `history`. The answers to a press of the user and a battery that is nearly empty are still told |
| `callback seen();` | 1.49: the list is in front of the user: `unseen` goes to 0 |
| `callback forget();` | 1.49: empty the list |
| `callback set-quiet(bool);` | 1.49: switch Do not disturb; the host remembers it |

### `Forms`

Declarative forms: Settings, Properties, extension settings, theme parameters. 1.9: the params of the route `properties` depend on the host. The console opens it with a game key, `host:launch-global` (Lutris's global options of Wine games) or `host:ludusavi` (Ludusavi's own settings); NXE opens it with `layout:<key>` (a game's controller layout) and shows the launch options inside its own pages. A theme draws whatever `current` holds and never builds these params itself: the host opens them from its own buttons.

| Member | Note |
|---|---|
| `in property <Form> current;` |  |
| `callback activate(string);` |  |
| `callback set-flag(string, bool);` |  |
| `callback set-num(string, float);` |  |
| `callback set-text(string, string);` |  |
| `callback choose(string, int);` |  |
| `callback toggle-choice(string, int);` |  |
| `callback choose-id(string, string);` | 1.11: a choice named by its Choice.id instead of its index (a picker that draws the choices its own way, such as an on-screen keyboard, need not know their order) |
| `callback toggle-id(string, string);` | 1.11: a choice toggled by its Choice.id: on a controller-layout target row it adds the key or mouse button to the ones the pad button presses together (a chord), or takes it out again; the host refuses more than it can hold |
| `callback step(string, int);` | -1 or +1 on a number, slider or choice row |
| `callback set-page(int);` |  |
| `callback set-page-id(string);` | 1.2: select a page by Form.page-ids entry (next to the 1.1 set-page(int)) 1.21: the ids ">" and "<" work on every form: one page on or back, in Settings past the pages that hold others, in any other form clamped, no wrap |
| `callback add-pair(string);` | 1.2: pair rows (FormRow.pairs): (row id, ...) with a Pair.id; edit-pair's last argument is "key" or "value" |
| `callback remove-pair(string, string);` |  |
| `callback edit-pair(string, string, string);` |  |
| `callback override-pair(string, string);` | copy an inherited pair into this game's file |
| `callback disable-pair(string, string);` | write '' for an inherited pair to switch it off |
| `callback reset-row(string);` | a pointer control on the focused or hovered row (spec 6.0): Reset on a Lutris row the game file holds, Clear on an Organize row that is not unset; X does the same on a key |
| `callback save();` | Saves every changed row. With a row in error nothing is saved and the host shows a toast that says why. A typed secret reaches its owner once, in the saved change; a theme never sees it. A changed row that names a program or a launch command (phase 4 spec 4.4, D68) opens the app's confirmation window first; nothing is written until the user answers it there. |
| `callback revert();` |  |
| `in property <string> facts-title;` | 1.14: the heading of the facts panel of the current form; "" with no facts |
| `in property <[FormFact]> facts;` | 1.14: the facts panel: read-only lines about what the form is for (the controller a controller page is about). Empty for most forms; a theme with no place for it may leave it out, since every fact that matters is also in a row's help |
| `in property <string> facts-foot;` | 1.14: small text under the facts |
| `in property <string> cursor-page;` | 1.14: where the cursor should stand when a page opens. The host sets `cursor-page` to a new key each time a page is opened that wants its cursor on `cursor-row` (an index into `Form.rows`), for example B back to the row a page was opened from. "" and -1: the theme places the cursor as it always does. React when `cursor-page` changes. |
| `in property <int> cursor-row: -1;` |  |
| `callback press(int) -> int;` | 1.21: A on list index `i` of what the form shows at its level (`Form.level`). The host does what A means there (goes into a group, a page or a row's choices, chooses, toggles, steps, edits a pair, saves ...) and answers the list index the cursor goes to, or -1 when it stays (the theme then plays no sound). The Hub answers -1 |
| `callback back() -> int;` | 1.21: B while `Form.own-back`: the host goes up one level inside the form. It answers the list index the cursor goes to (the page or the row it came from), or -1 when it stays. The Hub answers -1 |
| `callback nudge(int, int);` | 1.21: Left (-1) or Right (+1) on list index `i`: turns a toggle, steps a choice, number, slider or rating; nothing on another level or another kind of row. The Hub does nothing |
| `callback look(int);` | 1.21: the cursor moved to list index `i`: on the level "pages" the host shows the page under it. The Hub does nothing |

### `Themes`

Installed themes and the active one.

| Member | Note |
|---|---|
| `in property <[ThemeInfo]> installed;` |  |
| `in property <string> active-id;` |  |
| `in property <string> variant-id;` |  |
| `in property <string> palette-id;` |  |
| `in property <[Choice]> variants;` | Any number of entries. The base theme finds the active one itself, so its Y key and palette keys step through the whole list; the library helper `NavMath.index-of-choice` looks at the first 16 only. |
| `in property <[Choice]> palettes;` |  |
| `in property <float> font-scale: 1.0;` |  |
| `in property <float> motion-scale: 1.0;` |  |
| `in property <[Diagnostic]> diagnostics;` | messages from the last load of the active theme, and from validate-all() |
| `in property <string> last-error;` |  |
| `in property <bool> safe-mode: false;` |  |
| `in property <bool> dev-mode: false;` |  |
| `in property <bool> busy: false;` | a swap or reload is in progress |
| `callback apply(string);` | switch to a theme; Rust offers "Keep this theme?" for 15 s and reverts otherwise |
| `callback set-variant(string);` |  |
| `callback set-palette(string);` |  |
| `callback set-font-scale(float);` |  |
| `callback set-motion-scale(float);` |  |
| `callback step-font-scale(int, bool);` | 1.21: one step of the text size (`dir` +1 or -1, 0.1 each, 0.8 to 1.6); at an end `wrap` goes round (from 1.6 up to 0.8) and otherwise stays |
| `callback step-motion-scale(int, bool);` | 1.21: one step of the movement (`dir` +1 or -1, 0.25 each, 0 to 2); at the top `wrap` goes round to 0 (off) and otherwise stays |
| `in property <string> font-scale-text: "100 %";` | 1.21: `font-scale` as a percent, "100 %" |
| `in property <string> motion-scale-text: "100 %";` | 1.21: `motion-scale` as a percent, "100 %", or "Off" at 0 |
| `callback reload();` |  |
| `callback validate-all();` |  |
| `callback open-params(string);` | 1.49: opens the settings page that lists the parameters of the theme in front (its id; ask only while its `has-params` is true). With NXE in front it opens the settings, as before. |
| `callback remove(string);` |  |
| `in property <[DropSlot]> slots;` | 1.9: the drop-in slots of the active theme ([[slot]] of theme.toml) |
| `callback open-user-folder();` | 1.9: open the folder of the user's own files for this theme. Counts only after a press the host saw, once a second at most. |
| `in property <int> active-index: 0;` | 1.21: the place of the active theme in `installed`, 0 when none is active |
| `in property <[Diagnostic]> active-messages;` | 1.21: the messages of `diagnostics` about the active theme that are not "info" (what the theme picker says of the one in use) |

### `Extensions`

Installed extensions and the consent screen.

| Member | Note |
|---|---|
| `in property <[ExtensionInfo]> installed;` |  |
| `in property <ConsentSpec> consent;` | not filled today: the console asks consent in its own window, not in a theme |
| `in property <string> host-state: "on";` | 1.2: "on" / "off" / "recovered" / "read-only"; "" counts as "on". That there are none may be said only when it is "on" |
| `in property <string> host-note;` | 1.2: one durable line (why the host is off, where the recovered copy is); draw it as a banner when not empty |
| `in property <string> last-error;` |  |
| `callback set-enabled(string, bool);` |  |
| `callback open-settings(string);` |  |
| `callback reload();` |  |
| `callback remove(string);` | 1.21: a no-op for an extension whose `removable` is false (the bundled ones) |
| `callback respond-consent(bool);` | does nothing today (the consent question is the console's own box; a theme cannot answer it) |
| `in property <string> empty-text;` | 1.21: what the page says when `installed` is empty: `host-note` when it has one, else "No extensions are installed." (`host-state` "on" or "") or "Extensions are switched off." |
| `callback activate(string);` | 1.62: A on an entry: what `ExtensionInfo.action` says. Instead of `set-enabled`, which opens the page of an official one, too |
| `in property <[string]> tabs;` | 1.62: the tabs of the page: "Official" (made by Foyer) and "Community". Empty on a host before 1.62: draw `installed` then |
| `in property <int> tab: 0;` | 1.62: the tab in front. The page opens with the first one, and comes back to the one it was left on |
| `in property <[ExtensionInfo]> shown;` | 1.62: the extensions of the tab in front, in the order of `installed`, which holds those of both (the official ones first) |
| `callback set-tab(int);` |  |

### `Input`

Button prompts, device kind and analog stick values.

| Member | Note |
|---|---|
| `in property <string> last-device: "keyboard";` | the device last used: "pad" / "keyboard" / "mouse" |
| `in property <string> pad-family: "xbox";` | "xbox" / "playstation" / "playstation-swapped" / "nintendo" / "universal" / "generic". The host sets it from the pad that last produced input; "playstation-swapped" = a Sony pad with the Nintendo button layout (A shows the circle, B the cross, X the triangle, Y the square), "universal" = four-dot face glyphs. A theme with no art for a value draws the "xbox" one. |
| `in property <string> glyph-set: "xbox";` | glyph set id used by the Glyph widget |
| `in property <[Hint]> hints;` | prompts for the current zone and layer, from Rust (labels follow the layer on top) |
| `in property <float> right-stick-x;` | analog right stick, -1..1, with a dead zone; fed only while the console window is the active one (zero otherwise, and when the pad goes away) |
| `in property <float> right-stick-y;` |  |
| `in property <bool> pad-connected: false;` |  |
| `callback rumble(int);` | short rumble pulse; no-op without a pad |
| `in property <string> down;` | 1.9: the button that is held down now: "a" "b" "x" "y" "lb" "rb" "lt" "rt" "start" "select", "" = none (open). Only for drawing a pressed prompt or row: what a button does happens when it goes down, as always. |
| `in property <int> pad-battery: -1;` | 1.9: the pad's own battery in percent; -1 = no pad, a cable, or not known. Never invented. (The console and the overlay fill it since 1.43: the battery of the controller that last had input.) |
| `in property <int> pad-battery-bars: -1;` | 1.43: the bars of a battery sign for it, 0 (nearly empty) to 3 (full); -1 = draw no charge |
| `in property <string> pad-battery-text;` | 1.43: the charge in words, short, for the place beside the controller's sign: "95 %", "Low" (a pad that gives no number), "Charging" (one that only says that); "" = not known: draw nothing about a battery |
| `in property <bool> pad-charging: false;` | 1.43: it is being charged |
| `in property <string> pad-model;` | 1.44: which controller a picture of the one that last had input shows: "xbox" (also every pad shaped like one, and any unknown one), "ds4" (DualShock 4) or "dualsense"; "" = none, or not known: draw the "xbox" one while `pad-connected` |

### `System`

Clock, battery, network and user, for status bars. 1.9: every field is host-optional; a host writes what it knows. The console fills `time-text` ("9:41pm", 12-hour) and `clock-24h` (false). NXE fills `time-text` ("3:05 PM", 12-hour), `clock-24h` (false), `date-text` ("Monday, December 8"), `user-name` and `user-initial`. The in-game overlay fills `time-text` ("3:05 PM", 12-hour), `clock-24h` (false), `date-text`, `user-name` and `user-initial`. Since 1.57 both fill `battery-pct`, `charging`, `net-ok`, `net-kind` and `net-level`. No host writes `volume`: draw a part only when its value says it is known.

| Member | Note |
|---|---|
| `in property <string> time-text;` |  |
| `in property <string> date-text;` |  |
| `in property <bool> clock-24h: true;` |  |
| `in property <int> battery-pct: -1;` | -1 when there is no battery |
| `in property <bool> charging: false;` |  |
| `in property <bool> net-ok: true;` |  |
| `in property <int> volume: -1;` | -1 when unknown |
| `in property <string> user-name;` |  |
| `in property <string> user-initial;` |  |
| `in property <string> net-kind;` | how the computer is on the network: "" unknown, "wifi", "cable", "none" |
| `in property <int> net-level;` | 0 to 3, the strength of the signal while net-kind is "wifi" |

### `Video`

The one host-wide video decoder (trailer, micro-trailer or video snap) as an image. A theme draws `frame` inside its own slot rectangle, behind or in front of other items, and fades it by `fade`. Slot behaviour (sources, dwell delay, fade, loop, audio) is declared in theme.toml [media.slots.<name>]; Rust enforces dwell, one decoder, pause on game start, and reduced motion (a still instead of video).

| Member | Note |
|---|---|
| `in property <bool> active: false;` |  |
| `in property <image> frame;` |  |
| `in property <float> aspect: 1.7778;` | width / height of the frame |
| `in property <float> fade: 0.0;` | 0..1, already follows the slot's delay and fade settings |
| `in property <string> slot;` | the slot currently playing and which game |
| `in property <string> game-key;` |  |
| `in property <string> kind;` | "trailer" / "micro-trailer" / "snap" |
| `in property <bool> ready: false;` |  |
| `in property <float> position: 0.0;` | playback position 0..1 |
| `callback request(string, string);` | ask for video in a slot for a game; Rust starts decoding after the slot's delay 1.49: on Home the console plays the trailer of the game of `GamePage.look()` for the slot that asks; the page of a game has its own (slot "game") without a call |
| `callback release(string);` | release the slot (focus left); Rust stops decoding |

### `Panels`

Extension-contributed and core info panels (saves, notes, extension widgets).

| Member | Note |
|---|---|
| `in property <[Panel]> game;` | panels for the selected game |
| `in property <[Panel]> page;` | panels for the current page (extension pages). 1.33: filled by the host for the route "panel" (params "<extension id>/<panel id>"): the page of a mod manager opened from a game's Mods slot or its Options; a link or button row goes back through `activate`, after which the host fetches the page again |
| `callback activate(string, string);` | press a link or button row |

### `Achievements`

| Member | Note |
|---|---|
| `in property <string> state: "unknown";` | "value" / "loading" / "unknown" / "signin" / "none" |
| `in property <int> unlocked;` |  |
| `in property <int> total;` |  |
| `in property <float> percent;` |  |
| `in property <[AchievementItem]> items;` |  |
| `in property <string> sources;` | the services that contributed ("Steam", "RetroAchievements") |
| `in property <bool> stale: false;` |  |
| `in property <[Choice]> source-list;` | 1.1: the services that can be signed in to (id, label, detail = signed in or not) |
| `callback refresh();` |  |
| `callback sign-in();` |  |
| `callback sign-in-source(string);` |  |
| `in property <string> summary;` | 1.21: how many are unlocked, worded by the host ("3 of 12 unlocked") |
| `in property <string> empty-text;` | 1.21: what the page says when no achievement is known ("No achievements are known.") |

### `Stats`

| Member | Note |
|---|---|
| `in property <string> range: "30d";` |  |
| `in property <[Choice]> ranges;` |  |
| `in property <string> metric: "playtime";` |  |
| `in property <[Choice]> metrics;` |  |
| `in property <string> total-text;` |  |
| `in property <[string]> labels;` | x-axis labels shared by all series |
| `in property <[StatSeries]> series;` |  |
| `in property <[float]> heat;` | calendar heat map, one value 0..1 per day, oldest first |
| `in property <[SessionRow]> sessions;` |  |
| `in property <[StatRank]> ranking;` | 1.1: ranking of games for the metric and range, best first |
| `in property <[Field]> summary;` | 1.1: totals, streaks and averages as fields |
| `callback set-range(string);` |  |
| `callback set-metric(string);` |  |

### `Reader`

| Member | Note |
|---|---|
| `in property <bool> open: false;` |  |
| `in property <string> title;` |  |
| `in property <image> page-image;` |  |
| `in property <int> page;` |  |
| `in property <int> page-count;` |  |
| `in property <float> zoom: 1.0;` | 1.0 = fit |
| `in property <string> fit: "page";` |  |
| `in property <bool> grid: false;` |  |
| `in property <[image]> thumbnails;` |  |
| `in property <[ReaderMark]> marks;` |  |
| `in property <[Choice]> sources;` |  |
| `callback next-page();` |  |
| `callback prev-page();` |  |
| `callback go-to(int);` |  |
| `callback set-zoom(float);` |  |
| `callback pan(float, float);` |  |
| `callback toggle-grid();` |  |
| `callback add-mark();` |  |
| `callback pick-source(string);` |  |
| `callback close();` |  |

### `Attract`

Attract mode and the screensaver: the host picks the item and timing; the theme draws.

| Member | Note |
|---|---|
| `in property <bool> active: false;` |  |
| `in property <string> mode: "video";` | "dim" / "black" / "slideshow" / "video" |
| `in property <GameDetail> item;` |  |
| `in property <string> clock-text;` |  |
| `in property <int> elapsed-s;` | seconds the current item has been shown |
| `callback next();` |  |
| `callback prev();` |  |
| `callback launch();` |  |
| `callback exit();` |  |
| `in property <AttractLayer> lower;` |  |
| `in property <AttractLayer> upper;` |  |
| `in property <image> lower-frame;` | the picture of the trailer that plays in the layer (`AttractLayer.film`), without sound |
| `in property <image> upper-frame;` |  |
| `in property <bool> upper-shown: false;` | `upper` is in front; false: `lower` |
| `in property <int> blend-ms: 1200;` | how long the way from one layer to the other takes; 0 = at once |
| `in property <bool> covered: false;` | black lies over the pictures between two games: let it come in 600 ms at most, and go in about 800 |
| `in property <bool> name-shown: true;` | the name of the game and what is known of it are to be seen, and how long they take to come or go |
| `in property <int> name-ms: 700;` |  |
| `in property <bool> clock-shown: true;` | so is the clock |
| `in property <bool> shade-shown: true;` | ... and the dark behind them |
| `in property <bool> keys-shown: true;` | ... and the two keys (`launch`, `next` and `prev`) |
| `in property <bool> swapped: false;` | the name and the clock change places: each stands at the other side of the screen |
| `in property <float> light: 1.0;` | how bright the words and the clock are, 0 to 1 |
| `in property <float> drift-x: 0.0;` | how far they stand from their places, in parts of the screen's width and height, towards its middle, and how long the way there takes |
| `in property <float> drift-y: 0.0;` |  |
| `in property <int> drift-ms: 2000;` |  |

### `Online`

1.6: news, player counts and whole screenshots of the selected game, and whether the console may look anything up. Facts (release date, genres, scores ...) are `GameDetail.fields`, the small screenshots `GameDetail.screenshots`, the trailer is Video's. The console asks the internet only after the user allowed it; a theme can only ask for the question to be shown. Off, what was fetched earlier is still here.  1.10: there is no counter of what arrived. To know that something came in, watch `busy` go false while `game-key` is the same, and count the `NewsItem`s with `is-new` yourself.  1.17: `GamePage.fresh` is that count. NXE answers `look` and fills `shot`, `has-shot` and `shot-index` as the console does.

| Member | Note |
|---|---|
| `in property <bool> available: false;` | 1.6: this build can look things up at all (false: draw no button for it) |
| `in property <bool> allowed: false;` | 1.6: the user switched "Online details" on |
| `in property <bool> trailers: true;` | 1.6: the user wants trailers to play |
| `in property <bool> busy: false;` | 1.6: something is being looked up for `game-key` |
| `in property <string> game-key;` | 1.6: the game all of this is about (`Library.selected.key`, a moment later) |
| `in property <int> players: -1;` | 1.6: playing it now on Steam; -1 unknown |
| `in property <string> players-text;` | 1.6: the same, written out ("12,345"); empty when unknown |
| `in property <[NewsItem]> news;` | 1.6: the newest first; filled while the game page is open |
| `in property <image> shot;` | 1.6: the screenshot `look` asked for, in full; drawn only when `has-shot` |
| `in property <bool> has-shot: false;` | 1.6: |
| `in property <int> shot-index: -1;` | 1.6: its place in `GameDetail.screenshots`; -1 none |
| `callback look(int);` | 1.6: fetch a screenshot in full; -1 lets it go |
| `callback request-consent();` | 1.6: the console asks the user, in its own window, whether it may look things up |
| `callback refresh();` | 1.6: look the selected game up again |

### `Artwork`

1.6: choosing a game's pictures (hero, wide cover, logo, cover, 1.52: square cover) from SteamGridDB. The console searches, downloads and saves; the theme draws a page of `items`.

| Member | Note |
|---|---|
| `in property <bool> available: false;` | 1.6: the SteamGrid helper is there (false: draw no button for it) |
| `in property <string> game-key;` | 1.6: the game `open` was called with; empty when closed |
| `in property <string> title;` | 1.6: its name |
| `in property <string> kind;` | 1.6: which of `kinds` is shown: "hero" / "wide" / "logo" / "cover". 1.50: "hero" / "logo" / "square" for a theme with `[covers] shape = "square"`. 1.52: any other theme has "square" beside its four: the picture of `Game.tile`. What is chosen is chosen for this theme; "wide" and "cover" are Lutris' own, the same in all. 1.56: a theme with square covers that also shows the upright one of the game in front (`Scenery.cover`) has "cover" after "square": there it is that one, chosen for this theme like the others |
| `in property <[Choice]> kinds;` | 1.6: `checked` marks `kind` |
| `in property <string> state;` | 1.6: "" closed / "off" (online details are off) / "loading" / "ready" / "saving" / "no-key" / "no-game" / "error" (open) |
| `in property <string> message;` | 1.6: what to tell the user; may be empty |
| `in property <[ArtItem]> items;` | 1.6: the pictures of `kind` |
| `in property <bool> more: false;` | 1.6: `load-more` would bring more |
| `in property <bool> chosen: false;` | 1.6: whether the user chose the picture of `kind` (then `reset` makes sense) |
| `callback open(string, string);` | 1.6: start with the pictures of `kind` (empty: the first) for the game `key` |
| `callback set-kind(string);` | 1.6: show another kind |
| `callback load-more();` | 1.6: |
| `callback choose(string);` | 1.6: use this picture (`ArtItem.id`) from now on |
| `callback reset(string);` | 1.6: back to the default picture of this kind; "" = of every kind |
| `callback auto();` | 1.6: search the best picture of every kind by itself |
| `callback close();` | 1.6: the page is closed; a change being made is finished |

### `LogoPlaces`

1.6: where the user wants a game's logo, kept by the console for this theme: one place for all games and, for some, one of their own.

| Member | Note |
|---|---|
| `pure callback place-of(string) -> LogoPlace;` | 1.6: the place of this game's logo: its own, else the one of all games ("" = that one). Mix `Lco.revision` into the call. 1.17: NXE answers it too |
| `callback set(string, float, float, float);` | 1.6: key ("" = all games), x, y, size |
| `callback reset(string);` | 1.6: forget the place of this game ("" = the one of all games). 1.17: NXE answers it too |
| `callback set-at(string, int, float, float, float, float, float);` | 1.10: like `set` and says how the logo is held: key ("" = all games), pin, x, y, ax, ay, size (see `LogoPlace`). Hosts that place nothing keep the usual place; the console stores x, y and size, takes pin 1 as `reset` (the usual place again) and does not keep ax and ay (`place-of` answers 0.5); NXE keeps pin, ax and ay for the place of all games (key "") and holds a game's own place by its middle |

### `Decks`

1.6: pictures for collections made of their games: a deck of covers for a tile and a wall for the background. They are made on request and kept while the theme shows them.

| Member | Note |
|---|---|
| `in property <[Choice]> decks;` | 1.6: the styles of decks, "hand", "shelf", "ribbon" ... (open); `checked` is in use |
| `in property <[Choice]> walls;` | 1.6: the styles of walls, "posters", "gallery" ... (open); `checked` is in use |
| `in property <string> deck;` | 1.6: the style in use; empty = none made |
| `in property <string> wall;` | 1.6: |
| `in property <[DeckItem]> items;` | 1.6: the decks `look` asked for that are ready |
| `in property <image> wall-image;` | 1.6: the wall `look-wall` asked for; drawn only when `has-wall` |
| `in property <bool> has-wall: false;` | 1.6: |
| `in property <string> wall-id;` | 1.6: the collection it is made of |
| `in property <int> revision;` | 1.10: goes up whenever the answer of `find` for some id may have changed (a deck was made, one was asked for, the style changed, the library changed); goes nowhere else. Mix it into `find` so the binding runs again |
| `pure callback find(string, int) -> int;` | 1.10: where the deck of `id` stands in `items`: 1 and up (the row `items[n - 1]`), 0 = no deck of it here (never asked for, nothing came of it, or it fell out of what the host keeps: the console keeps the newest 24), below 0 = it is being made, not there yet. `id` is what the host put in `DeckItem.id` (the console: `Collection.id`; NXE: the id of a category panel): compare it to what you passed, do not take it apart. A row of `items` with id "" is a free place. The second argument is `revision` (or `Lco.revision`) and only makes the call run again |
| `callback use(string, string);` | 1.6: deck, wall: which styles this theme wants ("" = none). Asked again after a theme switch: call it when the theme starts. |
| `callback look(string);` | 1.6: make the deck of a collection (`Collection.id`) |
| `callback look-wall(string);` | 1.6: make the wall of a collection; "" lets it go |

### `Saves`

1.6: backups of the games' saves, made by Ludusavi when the user has it. The console asks the user before anything is put back, and copies what is there first. 1.7: the host can change a few of Ludusavi's own settings (places, redirects, own games, cloud) in its Save backups pages (the console: the form at `properties` with the params `host:ludusavi`). Nothing in this global does that: a theme only draws the pages the host gives it.

| Member | Note |
|---|---|
| `in property <bool> available: false;` | 1.6: Ludusavi is there (false: draw nothing for it) |
| `in property <bool> enabled: false;` | 1.6: the user switched "Save backups" on; off, `back-up`, `restore` and `back-up-all` do nothing |
| `in property <bool> after-play: false;` | 1.6: a game's saves are backed up when it closes |
| `in property <string> game-key;` | 1.6: the game `look` asked for |
| `in property <string> title;` | 1.6: what Ludusavi calls it |
| `in property <string> state;` | 1.6: "" / "loading" / "ready" / "none" (no backups yet) / "unknown" (Ludusavi does not know the game) / "error" (open) |
| `in property <string> message;` | 1.6: for the user: the last outcome, or why there is nothing |
| `in property <bool> busy: false;` | 1.6: something is being backed up or put back |
| `in property <[SaveBackup]> backups;` | 1.6: of `game-key`, the newest first |
| `callback look(string);` | 1.6: key: what backups there are of this game ("" lets it go) |
| `callback back-up(string);` | 1.6: key: back this game's saves up now |
| `callback restore(string, string);` | 1.6: key, `SaveBackup.id`: the console asks, then puts it back |
| `callback back-up-all();` | 1.6: back up the saves of every game Ludusavi finds |

### `Backups`

1.54: the page "saves" (page "saves" of the route "home", the panel `page:saves` of a channel): the backups of all games' saves at a glance, every game with its backups, and one game's backups one by one. Ludusavi finds and copies the saves; the host asks it, compares, counts and says how things stand, a theme draws it. The global `Saves` (1.6) is what the page of a single game uses. `available` false (Ludusavi is not installed: the feature word "saves" is off): draw no panel and no page. Every word comes from the host. The lists are `fresh` lists: a model a theme copies or watches sees a new list at each change. The hints of each state are in `Input.hints`.

| Member | Note |
|---|---|
| `in property <bool> available: false;` | 1.54: Ludusavi was found |
| `in property <string> state;` | 1.54: "" (not read yet) / "ok" / "off" (the user has save backups switched off) / "nowhere" (no folder is chosen for them) (open) |
| `in property <string> line;` | 1.54: "10 games · 1.3 GB", for the head of the page |
| `in property <int> tab;` | 1.54: 0 overview / 1 games. The host keeps it; `set-tab` changes it |
| `in property <[string]> tabs;` | 1.54: the words of the tabs |
| `in property <float> ring: -1;` | 1.54: the overview: the part of the games with saves whose saves are as in their last backup, 0..1; -1: no game has saves (draw no ring) |
| `in property <string> ring-text;` | 1.54: the words in the ring: "10/13" and "backed up" |
| `in property <string> ring-note;` |  |
| `in property <string> verdict;` | 1.54: how things stand, in a few large words: "Your saves are safe", "2 games need a backup" |
| `in property <string> verdict-tone;` | 1.54: "good" / "warn" / "" (open) |
| `in property <[string]> verdict-lines;` | 1.54: one or two lines under it |
| `in property <[BackupFact]> facts;` | 1.54: four figures: the games, the backups, their size, the last one |
| `in property <[BackupDay]> days;` | 1.54: the last 30 days, today last, and the words over them ("Backups by day", "42 in 30 days") |
| `in property <string> days-head;` |  |
| `in property <string> days-side;` |  |
| `in property <[BackupPart]> parts;` | 1.54: what takes the space, and the words over it ("What takes the space", "1.3 GB"); empty while there are no backups |
| `in property <string> parts-head;` |  |
| `in property <string> parts-side;` |  |
| `in property <string> note;` | 1.54: a paragraph under all that: what would happen if the drive broke; may be empty |
| `in property <[BackupRow]> rows;` | 1.54: the list of the tab in front: what can be done, what needs a backup and the newest backups; or all games by how they stand. 1.58: games that are left out together (all of a store) are one "action" row there, "Steam games" with "16 games" at its end and `dim`; `act("open")` on it shows them below it, and takes them away again |
| `in property <int> cursor: -1;` | 1.54: the place in `rows` of the row in front, never a "head"; -1: there is none. The host keeps it, `select` moves it |
| `in property <string> position-text;` | 1.54: "6 of 13" |
| `in property <string> empty-text;` | 1.54: why `rows` is empty; "" when it is not |
| `in property <float> progress: -1;` | 1.54: something is being copied or looked at: how far it is, 0..1, or -1 (nothing, or not known), and its words ("Backing up Cyberpunk 2077 · 3 of 13"); "" when nothing is |
| `in property <string> progress-text;` |  |
| `in property <bool> has-detail: false;` | 1.54: a game is in front, or has its page open: the `detail-` members are real (1.58: or a row that stands for the games of a store; they speak of all of them) |
| `in property <string> detail-name;` | 1.54: its name and its square picture (real only when `detail-has-art`) |
| `in property <image> detail-art;` |  |
| `in property <bool> detail-has-art: false;` |  |
| `in property <string> detail-initial;` | 1.54: the letter to draw when there is no art, and whether `detail-art` is a generated tile (draw the letter over it) |
| `in property <bool> detail-tile-generated: false;` |  |
| `in property <[string]> detail-lines;` | 1.54: the lines under the name ("Ludusavi calls it ...", "Played yesterday") |
| `in property <string> detail-verdict;` | 1.54: how its saves stand, in a sentence, and "good" / "warn" / "" (open) |
| `in property <string> detail-tone;` |  |
| `in property <[BackupFact]> detail-facts;` | 1.54: up to four figures |
| `in property <[BackupCopy]> detail-copies;` | 1.54: the newest of its backups, for beside the list |
| `in property <string> detail-text;` | 1.54: where its saves are; may be empty |
| `in property <bool> game-open: false;` | 1.54: the game has its page open |
| `in property <[BackupCopy]> copies;` | 1.54: its backups, the newest first, and the copies that were made before one of them was restored |
| `in property <int> copy-cursor: -1;` | 1.54: the place in `copies` of the one in front, never a "head"; -1: there is none. The host keeps it, `select` moves it |
| `in property <string> copies-empty-text;` | 1.54: why `copies` is empty; "" when it is not |
| `in property <[BackupFact]> copy-facts;` | 1.54: what is known of the backup in front |
| `in property <image> shot;` | 1.54: a picture for the page: the newest one the game keeps among its saves, or else its wide picture; and the words for it ("The picture in this save") |
| `in property <bool> has-shot: false;` |  |
| `in property <string> shot-text;` |  |
| `callback refresh();` | 1.54: the page opened: the host reads the backups again and looks after the saves |
| `callback set-tab(int);` | 1.54: show a tab (see `tab`) |
| `callback select(int);` | 1.54: move the cursor: of `rows`, or while `game-open` of `copies` |
| `callback act(string);` | 1.54: "open" (the row in front: a game gets its page, an action is done; while `game-open`: the backup in front is restored, the console asks first) / "close" (back to the list) / "back-up" (the game in front, now) / "lock" (the backup in front is kept for good, or let go) / "note" (type a note for it) / "row:<id>" (as "open", of that row) / "all" (back up all games) / "stop" (after the game that is copied now) / "on" (switch save backups on) / "list" (fetch Ludusavi's list of games again) / "settings" (open) / "delete" (1.58; while `game-open`: the backup in front, or all of the game that are not kept for good; the console asks first) |

### `Music`

1.7: what the desktop's music player plays, and a remote for it. Themes may leave it out: the console still plays a game's music and tells the user when a new song begins.

| Member | Note |
|---|---|
| `in property <bool> there: false;` | 1.7: a music player is heard (false: draw nothing for it) |
| `in property <bool> playing: false;` | 1.7 |
| `in property <bool> song: false;` | 1.7: a song is loaded (title and the rest mean something) |
| `in property <string> title;` | 1.7 |
| `in property <string> artist;` | 1.7 |
| `in property <string> album;` | 1.7 |
| `in property <bool> has-cover: false;` | 1.7: the song's cover, square, about 420 px |
| `in property <image> cover;` | 1.7 |
| `in property <string> at;` | 1.7: "1:05" (moves while `watch` is on) |
| `in property <string> full;` | 1.7: the song's length, "3:07" |
| `in property <float> part: 0;` | 1.7: 0 to 1, how far into the song |
| `in property <bool> shuffled: false;` | 1.7: songs come in any order (`shuffle()` turns it) |
| `in property <int> again: 0;` | 1.7: 0 plays on, 1 repeats the list, 2 repeats the song |
| `in property <bool> has-volume: false;` | 1.7: the player lets its volume be set |
| `in property <float> volume: 0;` | 1.7: 0 to 1 |
| `callback nudge-volume(int);` | 1.21: one step of the volume (`dir` +1 or -1, 0.05 each, kept between 0 and 1) |
| `in property <bool> lists-available: false;` | 1.7: playlists can be listed and played (false: only the remote) |
| `in property <bool> busy: false;` | 1.7: the lists or songs are being fetched |
| `in property <string> opened;` | 1.7: the name of the playlist that is open ("": `items` are the playlists) |
| `in property <[MusicItem]> items;` | 1.7: the playlists, or "Play all" then the songs of the open one |
| `in property <bool> game-music: false;` | 1.7: the music of a game plays now (the theme's own is quiet) |
| `in property <string> game-key;` | 1.7: whose music it is |
| `callback watch(bool);` | 1.7: true while the theme shows the player: the time moves, the lists are fetched and no notice is shown for a new song. False when the theme stops showing it. |
| `callback toggle();` | 1.7: play or pause |
| `callback next();` | 1.7 |
| `callback previous();` | 1.7 |
| `callback shuffle();` | 1.7: shuffle on or off |
| `callback repeat();` | 1.7: plays on, then the list, then the song, then plays on again |
| `callback seek(int);` | 1.7: seconds back (negative) or forward |
| `callback set-volume(float);` | 1.7: 0 to 1 |
| `callback activate(int);` | 1.7: index in `items`: opens a playlist, or plays a song ("Play all" plays the list) |
| `callback close();` | 1.7: back from the songs to the playlists |
| `in property <string> volume-text;` | 1.21: `volume` as a percent with a space before the sign ("65 %") |
| `in property <string> empty-text;` | 1.21: what stands where the playlists would be when there are none: "No playlists." or, when `lists-available` is false, a note that the player gives none out |
| `in property <string> byline;` | 1.22: the artist and the album in one line, a middle dot between them when both are known |

### `Tokens`

1.9: the look as data: [tokens] of theme.toml, then those of the variant and the palette, then the user's own. Every value is usable: what nobody set is worked out from `background`, `text` and `accent`, and those are plain greys when nobody set them either. The base screens and `Style.st` of @lco/style.slint (a widget style made of these, that a theme may pass as `st`; the widgets' own default is `WDefaults.dracula`) read these and nothing else. A change arrives while the theme runs, without a recompile.

| Member | Note |
|---|---|
| `in property <color> background: #202224;` |  |
| `in property <color> surface: #2a2c2f;` |  |
| `in property <color> surface-sunken: #1a1b1d;` |  |
| `in property <color> surface-raised: #3a3d41;` |  |
| `in property <color> surface-pill: #4a4e53;` |  |
| `in property <color> line: #565a60;` |  |
| `in property <color> text: #f0f0f0;` |  |
| `in property <color> text-dim: #a8abb0;` |  |
| `in property <color> accent: #d0d3d8;` |  |
| `in property <color> accent-2: #b4b8be;` |  |
| `in property <color> text-on-accent: #1c1d1f;` |  |
| `in property <color> ring-from: #e8eaed;` |  |
| `in property <color> ring-to: #e8eaed;` |  |
| `in property <color> text-on-ring: #1c1d1f;` |  |
| `in property <color> glow: #e8eaed38;` |  |
| `in property <color> danger: #d08a84;` |  |
| `in property <color> success: #c9ccd1;` |  |
| `in property <color> warning: #c9ccd1;` |  |
| `in property <color> scrim: #1a1b1db3;` |  |
| `in property <color> shadow: #00000066;` |  |
| `in property <color> title-strip: #1a1b1dcc;` | the strip behind a name on a tile and the name on it |
| `in property <color> title-text: #f0f0f0;` |  |
| `in property <color> face-a: #c9ccd1;` | button prompts: the four face buttons and the letter on them, the plates of LB, RB, Start... and their letter |
| `in property <color> face-b: #c9ccd1;` |  |
| `in property <color> face-x: #c9ccd1;` |  |
| `in property <color> face-y: #c9ccd1;` |  |
| `in property <color> face-ink: #1c1d1f;` |  |
| `in property <color> plate: #d3d5d9;` |  |
| `in property <color> plate-ink: #3a3d41;` |  |
| `in property <color> runner-face: #4a4e53;` |  |
| `in property <color> runner-ink: #f0f0f0;` |  |
| `in property <color> star: #d0d3d8;` |  |
| `in property <color> cover-from: transparent;` | the ends of the picture the app makes for a game without art; transparent = a colour from its name, as in 1.4 |
| `in property <color> cover-to: transparent;` |  |
| `in property <length> radius: 8px;` | sizes are window pixels (the host multiplies theme.toml's numbers by Lco.px) |
| `in property <length> radius-panel: 8px;` |  |
| `in property <length> radius-button: 8px;` |  |
| `in property <length> radius-pill: -1px;` | chips, tabs, keys and switches; negative = half their height (capsules) |
| `in property <length> ring-width: 3px;` |  |
| `in property <length> line-width: 1px;` |  |
| `in property <length> shadow-blur: 12px;` |  |
| `in property <length> shadow-y: 4px;` |  |
| `in property <float> lift: 1.0;` | how much a focused tile grows |
| `in property <length> font-size: 21.6px;` |  |
| `in property <int> weight: 400;` |  |
| `in property <int> weight-strong: 600;` |  |
| `in property <int> weight-title: 700;` |  |
| `in property <string> font: "";` | family names; a [[slot]] of kind "font" may stand behind them |
| `in property <string> font-title: "";` |  |

### `Channels`

1.8: rows of panels with any content, declared by the theme ([[channel]] in theme.toml; 1.9: and changed by the user in Settings: show, hide, rename, order). The theme draws them as it likes: a row in depth, shelves, blades, a wheel. A theme that declares none gets four: recently played, all games, favourites, categories. The lists are filled only for a theme that uses this global.

| Member | Note |
|---|---|
| `in property <[Channel]> list;` | 1.8 |
| `in property <int> current: 0;` | 1.8: the chosen channel; call select() to change it |
| `in property <int> start: 0;` | 1.8: the channel the console starts in ([[channel]] start = true; 1.9: the user may choose another one in Settings): a look may mark it |
| `callback select(int, int);` | 1.8: choose a channel and the panel that stands in front of it; -1 = the one the user left it at (Channel.at). It is also front() of that panel. |
| `callback front(int);` | 1.8: the panel in front of the current channel: the app loads the art around it, makes its game `Library.selected` and the channel remembers it. Call it when that panel changes, and once when your page comes. |
| `callback activate(string);` | 1.8: A: play the last game, open the game's page, the category in the library, the page, take the figure, or run the action. "" does nothing. |
| `callback options(string);` | 1.9: Start: the menu of that panel |
| `in property <[Channel]> sub;` | 1.9: a second level of channels: after activate() of a "group", a category or a source, if the theme declares a page named "group" ([screens] pages; else the app's own list page opens). `sub` has one channel for each category, or for each source, and `sub-current` is the chosen one. While Nav.page is "group", select, front, activate and options mean these; B goes back. |
| `in property <int> sub-current: 0;` | 1.9: the chosen entry of `sub` (it follows front() while Nav.page is "group") |
| `in property <string> group;` | 1.9: "categories" / "sources" (open), "" = none is open, and its title and one or two lines about it |
| `in property <string> group-label;` | 1.9: the title of the open group, ready to draw (NXE: "Sources" or "Collections"); "" when none is open |
| `in property <string> group-detail;` | 1.9: one or two lines under the title; "" when the host has none (draw nothing then). 1.21: NXE fills it with the count line of the chosen channel ("1 game", "N games") |
| `in property <Channel> sub-empty;` | 1.21: the channel to read the empty words of when `sub` has no entry (a group with nothing in it): only `empty-reason`, `empty-label` and `empty-detail` are real; "" everywhere while `sub` has an entry |
| `callback place(string, string, int);` | 1.49: the user arranges a channel (`Channel.arrange`): (channel id, item id, place): that item stands at this place among `items` now (0 = first; further than the end = last); one of `left-out` comes back there. The app keeps it for this theme and sends `list` anew at once. It plays nothing: a page on which cards are carried has sounds of its own. |
| `callback leave-out(string, string);` | 1.49: (channel id, item id): that item is taken out (it goes to `left-out`). The last one stays: an empty channel could not be arranged any more. |
| `callback put-back(string);` | 1.49: (channel id): all of it as the theme has it |

### `Profile`

1.8: who uses the console, and only what the app really knows. No score, no level, no friends: nothing is invented.

| Member | Note |
|---|---|
| `in property <string> name;` | 1.8: the account's name on this computer (1.9: the name chosen in Settings, if there is one, comes first) |
| `in property <string> initial;` | 1.8: its first letter, upper case |
| `in property <image> picture;` | 1.8: the avatar's portrait (1.9: the user's own file comes first; the account's picture when there is no portrait); real only when `has-picture` |
| `in property <bool> has-picture: false;` | 1.8 |
| `in property <[Field]> facts;` | 1.8: games, installed, playtime, last-played, favourites, longest (1.9: also week): each a Field with its state, in display order (open). longest = the longest playtime of one game (num in seconds, its name in `secondary`): what a value bar is measured against |
| `in property <Game> last;` | 1.8: the game played last, or the one that runs; real only when `has-last` |
| `in property <bool> has-last: false;` | 1.8 |
| `in property <string> games-line;` | 1.21: the count line of the profile panel ("12 games"); "" while the number is not known |
| `in property <string> last-line;` | 1.21: the last-played line of the profile panel ("Played yesterday"); "" while it is not known |
| `in property <Field> fact;` | 1.21: the fact to show now, one of `facts`: the next one is taken by `fact-next`, and the `fact` parameter of the theme ("" and "all": every fact but "longest"; a key: that one; "none": none) says which are shown. An empty Field (`text` "") when there is none. The host keeps the place in the list. |
| `in property <bool> fact-several: false;` | 1.21: more than one fact can be shown, so there is something to turn to |
| `callback fact-next();` | 1.21: go on to the next fact that is shown (the theme calls it half way through its turn) |
| `in property <string> says;` | 1.21: what the figure's speech bubble says: "Playing: <the game that runs>", else the `motto` parameter of the theme |
| `in property <[Field]> bars;` | 1.21: the two value bars of the profile page, always in this order: [0] "installed" (installed games against all games) and [1] "week" (this week's time against all time). `kind` "progress", `progress` the share 0..1 or -1 while a number is not known, `text` the pair as words ("23/128", or a dash), `state` "value" |
| `in property <[ActionItem]> rows;` | 1.21: the rows of the first slate of the profile page, always three: "continue" (back to the game that runs, else play the one played last: `hint` the game's name, `enabled` false when there is none), "profile" and "avatar". `label` is the row's words |
| `callback activate(string);` | 1.21: a row of `rows` was chosen; "continue" goes back to the game that runs, or else plays the one played last (the other ids do nothing here: which page they open is the theme's) |
| `in property <string> first-fact-line;` | 1.22: the first of `facts` as one line: its label and its text, two spaces apart; "" with no fact |
| `in property <string> fact-line;` | 1.41: `fact` as words that stand alone, for a line without a sign ("16 games", "402 h played", "Played today"); it turns with `fact`, "" when there is none |
| `in property <[Field]> card;` | 1.41: what a small card about the user lists, all at once: games, playtime, favourites, always in this order, and only what is known. `key` the fact's key (for its sign), `text` the value ("402 h"), `secondary` the word after it ("played") |

### `Avatar`

1.8: figures (avatars). The host draws them, the theme says where they stand: the Figure of @lco/figure.slint does all of it. A figure is drawn for as long as somebody shows it, and for nobody else: there is nothing to start and nothing to give back. The user's figures are the same in every theme.

| Member | Note |
|---|---|
| `in property <bool> available: false;` | 1.8: false: figures are switched off, or nothing can be drawn here: draw a stand-in (Figure does). While no figure is chosen yet, or its file is broken, this is true and the picture is the built-in figure as one dark outline. |
| `in property <bool> live: false;` | 1.8: false: pictures are stills (no GPU, motion reduced, idle, a game runs): reactions and turning do nothing |
| `in property <int> tick: 0;` | 1.8: goes up with every new picture; frame() mixes it in |
| `in property <int> revision: 0;` | 1.8: goes up when the user's own figure or its look has changed |
| `in property <float> aspect: 0.44;` | 1.8: width / height of a "body" or "back" picture ("head" is square) |
| `in property <float> feet: 0.79;` | 1.8: where the soles are in such a picture: 0 top, 1 bottom |
| `in property <float> fill: 0.68;` | 1.8: the figure's height as a share of the picture |
| `in property <string> source: "none";` | 1.8: "builtin" / "file" / "none": no figure chosen yet, the picture is an outline (open) |
| `in property <string> name;` | 1.8: the name and the credit line the user's file asks for; may be empty |
| `in property <string> credit;` | 1.8 |
| `public pure function frame(place: string, figure: string, view: string, height: length) -> image;` | 1.8: the picture of a figure, see-through around it, with its floor shadow and its mirror image. place: a name of your own ("dashboard", "card 3"): one picture each, so use a name for one element only. figure: an AvatarPreset's id ("me" / "preset:<id>" / "past:<n>" / "file:<id>"), or (1.9) "try:<row>=<choice>" (the user's figure with one choice of the editor changed) (open). view: "body" / "head" (head and shoulders, square) / "back" (open). height: of the picture, 64 to 2160 px. Read it in the `source` of an Image and nowhere else. The three largest places are drawn up to 60 times a second, the others 15 times; more than twelve places, and every place while `live` is false, get a still. |
| `pure callback frame-of(string, string, string, float) -> image;` | 1.8: what frame() asks; use that |
| `callback react(string, string);` | 1.8: a place shows "wave" / "cheer" / "thumb" / "stretch" / "look" / "sit" / "walk" / "leave" / "shift" once, or an expression for two seconds: "face:smile" / "face:frown" / "face:wow" / "face:wink" (open; an unknown name, or a place nobody draws, does nothing). 1.9: also "lift" (it hangs in the air and looks about, for as long as it is asked again at least every 1.5 s) and "land" (ends it); a figure from the user's own file keeps to its clips, only its face reacts. The app itself plays three for the figure "me": one was chosen, a game starts, a long game has ended. 1.23: also the expressions "face:laugh" / "face:cool" / "face:flat" / "face:teeth" / "face:soft" (open; same rule: an unknown name does nothing). 1.24: also the moves "clap" / "point" / "bow" / "nod" / "shake" / "laugh" / "dance" / "doze" / "startle" / "sneeze" / "stumble" / "dizzy" (once each; "dance" and "doze" go round until another move is asked; a figure without the clip does nothing, and one from the user's own file has them as it has all our clips) and the expressions "face:sleepy" and "face:dizzy". The host plays some of them by itself: dizzy at an "edge", clap or cheer at "saved", shake at "discarded", a nod at "select" now and then, startle when a dozing figure is woken, doze while it dozes, and sneeze and stumble as rare idles. |
| `callback turn(string, float);` | 1.8: turn a place by degrees |
| `callback look(string, float, float);` | 1.8: move a place's head and eyes (-1 to 1 each, as Input.right-stick-x and -y) |
| `callback notice(string, string);` | 1.23: something happened beside a place's figure and the host decides how it reacts (a look, a face, a small move): "arrive" (its page or row came), "focus" (the selection moved to or onto it), "select" (A on something), "back" (B), "edge" (a move that hit the end of a list), "saved", "discarded" (the editor kept or threw away a change), "talk" (a speech bubble appeared beside it: the mouth moves for a moment) (open; an unknown word, or a place nobody draws, does nothing). The host keeps a short rest between two of them for one place, so call it as often as things happen. A figure that has not been asked about for a minute dozes; any call here, or a press, wakes it |
| `callback gaze(string, float, float, bool);` | 1.23: where the thing the user is on lies, as seen from the soles of the place's figure: x in figure heights to the right (-4 to 4), y up (-1 to 3), and whether to look at it (`false` gives the eyes back to the idle glance). The host turns head and eyes toward it within limits, glances away now and then and stops staring after a few seconds on one spot until the spot changes. Say it again when the spot moves; saying the same one again changes nothing |
| `in property <[AvatarPreset]> presets;` | 1.8: the ready-made figures |
| `callback more-presets();` | 1.8: other ready-made figures in place of them |
| `in property <[AvatarPreset]> own;` | 1.8: the figures the user has: "me" (the one in use) first, then the looks they made and saved ("past:<n>", newest first, at most 10), then the files in their folder, at most 12 |
| `callback choose(string);` | 1.8: take a figure ("preset:<id>", "past:<n>" or "file:<id>"). Counts only after a press the host saw; the figure before it is kept for one step back, and a figure that the user made themselves is asked about first. 1.10: the id of a shelf item ("figure:<id>") is taken as the id after "figure:". |
| `in property <[AvatarCard]> cards;` | 1.21: the row of the figures page, in order |
| `callback activate-card(string);` | 1.21: A on a card (`AvatarCard.id`): the host opens the editor, the first page or past creations, opens the own-file form, or takes that figure |
| `in property <[AvatarEditCard]> edit-cards;` | 1.21: the cards of the avatar editor, in order |
| `in property <int> edit-start;` | 1.21: the card the editor's cursor starts on |
| `callback cycle-face(string, int);` | 1.21: LB/RB in the editor: the host steps the figure at that place to the next (1) or previous (-1) expression |

### `Creations`

1.8: the avatars the user made and saved, the one in use too ("past:<n>", newest first, at most ten): past creations.

| Member | Note |
|---|---|
| `in property <[AvatarPreset]> list;` | 1.8 |
| `in property <int> in-own: 0;` | 1.8: how many of them `Avatar.own` has (right after "me"), for a look that shows them apart |
| `in property <Channel> shelf;` | 1.8: the same ones as one channel of figures (kind "figures", the items' ids are "figure:past:<n>") |
| `callback forget(string);` | 1.8: drop one from the list (the host asks first; the avatar in use stays). 1.10: takes the id of the item (`AvatarPreset.id`, "past:<n>") or the one of the shelf item ("figure:past:<n>"); `Avatar.choose` too |

### `Intro`

1.10: the film that plays before the console comes up; the host plays it (NXE) and fills this. The console has none: everything here stays at its default.

| Member | Note |
|---|---|
| `in property <bool> active;` | 1.10: it plays: the screen is its |
| `in property <bool> ready;` | 1.10: its first frame is there |
| `in property <image> frame;` | 1.10: the frame to draw |
| `in property <float> aspect: 16 / 9;` | 1.10: width / height of its frames |

### `Intros`

1.10: the store of boot intros and the user's own. `available` false: the host has none, draw no tile or page for it. Since 1.64 Foyer has none: `available` stays false and the callbacks do nothing. Who wants an intro puts a video into the folder that the settings page "intro" opens (`Forms`), and it plays through `Intro`. Indexes are those of `items`.

| Member | Note |
|---|---|
| `in property <bool> available: false;` | 1.10: this host has intros at all |
| `in property <int> section;` | 1.10: 0 popular, 1 newest, 2 most liked, 3 mine |
| `in property <[IntroItem]> items;` | 1.10: |
| `in property <string> note;` | 1.10: why there are none |
| `in property <bool> loading;` | 1.10: the list is on its way |
| `in property <bool> busy;` | 1.10: one is being downloaded |
| `callback open-section(int);` | 1.10: show a section (see `section`) |
| `callback use(int);` | 1.10: take (or, for the one in use, leave) the intro at this index |
| `callback remove(int);` | 1.10: delete a downloaded one |
| `callback watch(int);` | 1.10: play it once |
| `callback seen(int);` | 1.10: the tile in front changed to this index |

### `Pads`

1.10: the game pads and their order. The console shows none (`items` empty, `managed` false); NXE fills it when it manages the pads.

| Member | Note |
|---|---|
| `in property <[PadItem]> items;` | 1.10: in the order the host gives them to games |
| `in property <bool> managed: false;` | 1.10: the host decides which pad is which; false: there is nothing to show or move |
| `in property <bool> busy: false;` | 1.10: a change is under way |
| `callback identify(string);` | 1.10: make the pad of this id buzz or light up |
| `callback move(string, int);` | 1.10: put the pad of this id at the place `to` of `items` (an absolute index, 0 first) |

### `Frames`

1.12: PresentMon for Linux: the recorded play sessions and their frame-time figures, like the Captures page of the PresentMon desktop app. The host fills it (NXE); `available` false: draw nothing for it. Shown on route "home", page "presentmon" (NXE; params: the game key, "" = every game). Indexes are those of `sessions`.

| Member | Note |
|---|---|
| `in property <bool> available: false;` | 1.12: PresentMon is installed and the host records sessions |
| `in property <string> title;` | 1.12: the page's top line: "3 games · 12 sessions" (empty when there are no sessions) |
| `in property <string> subtitle;` | 1.12: where the files are and how many ("12 sessions in ~/Documents/PresentMon") |
| `in property <[FrameSession]> sessions;` | 1.12: grouped by game, in the order of `games` (a game's sessions together, newest first): the sessions of `games[g]` are `games[g].first` to `games[g].first + games[g].count - 1`. `select`, `pick` and `remove` take indexes of this list, so sessions of different games can be compared |
| `in property <[FrameGame]> games;` | 1.12: the games of `sessions`, the most recently played first |
| `in property <int> selected: -1;` | 1.12: the index of the session whose figures are shown, -1 none |
| `in property <bool> loading;` | 1.12: the figures of the selected session (or the comparison) are being read |
| `in property <string> note;` | 1.12: why there is nothing to show ("No sessions yet: ..."), or why a file could not be read; "" when fine |
| `in property <string> heading;` | 1.12: the selected session's heading (the game, else the file's name) |
| `in property <string> detail;` | 1.12: the line under it: file · runtime · present mode · "41230 frames in 4:51" |
| `in property <[FrameTile]> tiles;` | 1.12: five figures, in the desktop app's order |
| `in property <bool> vrr-shown;` | 1.12: what the recording says about the refresh rate (the desktop app's VRR panel) |
| `in property <string> vrr-label;` | 1.12: "VRR REFRESH RATE (MEDIAN)" |
| `in property <string> vrr-rate;` | 1.12: "141", "–" or "Off" |
| `in property <string> vrr-unit;` | 1.12: "Hz" or "" |
| `in property <string> vrr-swing;` | 1.12: "±4", "fixed" or "" |
| `in property <string> vrr-verdict;` | 1.12: "stable", "varying", "jittery" ... (open), "" when fixed |
| `in property <int> vrr-level: -1;` | 1.12: 0 fine, 1 worth a look, 2 bad, -1 none |
| `in property <bool> vrr-scale-shown;` | 1.12: draw the scale (band from `vrr-low` to `vrr-high`, a mark at `vrr-at`, all 0 to 1) |
| `in property <float> vrr-low;` | 1.12: where the lowest refresh rate seen starts the band on the scale, 0 to 1 (0 = `vrr-scale-low`) |
| `in property <float> vrr-high;` | 1.12: where the highest refresh rate seen ends the band on the scale, 0 to 1 (1 = `vrr-scale-high`) |
| `in property <float> vrr-at;` | 1.12: where the typical refresh rate (the rate shown in `vrr-rate`) sits on the scale, 0 to 1 |
| `in property <string> vrr-scale-low;` | 1.12: the scale's ends ("48 (floor)", "144 (max)") |
| `in property <string> vrr-scale-high;` | 1.12: the top end of the scale as text ("144 (max)", with "(max)" when the panel's maximum is known) |
| `in property <string> vrr-headline;` | 1.12: the verdict as one short sentence ("The refresh rate follows the game") |
| `in property <string> vrr-explanation;` | 1.12: one or two sentences saying why the verdict is what it is, in plain words; "" when there is nothing to add |
| `in property <string> vrr-detail;` | 1.12: "" when none |
| `in property <string> vrr-source;` | 1.12: where the figures come from (a recording does not say whether VRR was on) |
| `in property <string> chart-title;` | 1.12: "Frame times (ms)" |
| `in property <string> chart-frames;` | 1.12: the time between presents as Path commands in a 1000 x 1000 box (y 0 at the top): `Path { commands: ...; viewbox-width: 1000; viewbox-height: 1000; }` |
| `in property <string> chart-area;` | 1.12: `chart-frames` closed down to the bottom edge, for a filled area under the line (a gradient fill): `Path { commands: ...; fill: ...; }`. "" when there is no line |
| `in property <string> chart-display;` | 1.12: the time between display changes, the same way; "" when the recording has none |
| `in property <[string]> chart-legend;` | 1.12: the names of the two lines ("Between presents", "Between display changes") |
| `in property <[FrameTick]> chart-y;` | 1.12: the ms axis |
| `in property <[FrameTick]> chart-x;` | 1.12: the time axis |
| `in property <string> histogram-title;` | 1.12: "Distribution" |
| `in property <[float]> histogram;` | 1.12: bar heights, 0 to 1 of the tallest |
| `in property <[FrameTick]> histogram-x;` | 1.12: the ms axis under the bars |
| `in property <[string]> warnings;` | 1.12: what to be careful about in this recording |
| `in property <bool> comparing;` | 1.12: two or more sessions are picked: show the comparison instead of one session |
| `in property <string> compare-title;` | 1.12: "Comparing 3 captures" |
| `in property <[string]> compare-heads;` | 1.12: the compared sessions' names, first is the base |
| `in property <[FrameCompareRow]> compare;` | 1.12: the rows of the comparison table, one per figure; each row has one value per compared session (`compare-heads` order) and its change against the base |
| `in property <[string]> compare-paths;` | 1.12: one frame-time line per compared session, as `chart-frames`, on one scale (`chart-y`, `chart-x`) |
| `in property <image> hero;` | 1.12: the wide picture of the selected session's game; used when `has-hero` |
| `in property <bool> has-hero: false;` |  |
| `in property <string> verdict;` | 1.12: how the selected session ran in one word ("Smooth", "Some stutter", "Rough"), "" when it cannot be said. The host's rule: the 1% low as a share of the average, the 1% low itself and the share of dropped frames |
| `in property <int> verdict-level: -1;` | 1.12: 0 smooth, 1 some stutter, 2 rough, -1 none |
| `in property <[string]> meta;` | 1.12: short facts of the selected session for chips, in this order and only those known: when, how long, the frame limit, the present mode |
| `callback select(int);` | 1.12: show the figures of this session; -1 shows none (what a game with no session to show gets) |
| `callback pick(int);` | 1.12: add this session to the comparison, or take it out (at most 6) |
| `callback remove(int);` | 1.12: move this session's file to the trash |
| `callback clear-picks();` | 1.12: empty the comparison |
| `in property <string> empty-text;` | 1.21: what the page says when there is no session: `note` when it has a text, else how to record one ("Turn on PresentMon and "Record play sessions" in a game's launch options, then play. The recording shows up here.") |
| `in property <int> open-game: -1;` | 1.21: the game whose sessions the list shows (its index in `Frames.games`), -1 = the list of games. The host keeps it on the same game when the games change (by key, else by name) and goes back to the list of games, at the nearest game, when that game has no sessions left. |
| `in property <int> cursor-row: 0;` | 1.21: the row of the list the cursor stands on, as the host sees it: the theme reports moves with `cursor(row)` and jumps when the host moves it (a game opened or left, the session in front changed, the list rebuilt). |
| `callback enter(int);` | 1.21: A on row i: on the list of games, the host opens that game (`open-game`, `cursor-row` on its front session) and shows its front session; on a game's sessions, it shows that session. |
| `callback leave();` | 1.21: B while a game is open: the host goes back to the list of games, `cursor-row` on that game, and shows its front session. |
| `callback cursor(int);` | 1.21: the theme's cursor moved to row i: the host shows that row's session (a game's front session on the list of games, -1 when it has none to show). |

### `Modes`

1.13: the graphics modes of a game, as a console game has its Performance and Fidelity. A mode is the game's own graphics settings (its settings files, its registry values) as they stood when the user kept them under a name; putting a mode on writes them back. The host knows where each game keeps its settings (NXE); `available` false: draw nothing for it. Nothing is written while the game runs: the console refuses and tells the user. A theme that draws no page of its own still has the host's: the action `game.modes` of a game the host knows opens it.

| Member | Note |
|---|---|
| `in property <bool> available: false;` | 1.13: the host keeps graphics modes (false: draw nothing for it) |
| `in property <string> game-key;` | 1.13: the game `look` asked for |
| `in property <string> state;` | 1.13: "" (nothing asked) / "ready" (there are modes) / "none" (no mode kept yet) / "unwritten" (the game has not written its settings yet: it must be started once, nothing can be kept) / "unknown" (the host does not know where this game keeps its settings) (open) |
| `in property <string> message;` | 1.13: for the user: the last outcome ("Performance is on"), or why nothing can be done; "" when there is nothing to say |
| `in property <[GraphicsMode]> modes;` | 1.13: of `game-key`, in the order the host lists them |
| `in property <string> suggested-name;` | 1.13: a name to offer for the next one kept: the first of Performance, Fidelity and Balanced that no mode has, "" when all are taken |
| `in property <bool> can-put-back: false;` | 1.13: a mode was put on and the settings from before it are kept: `put-back` can bring them back |
| `callback look(string);` | 1.13: key: the modes of this game ("" lets it go). Ask again to read the game's settings anew (it may have run since) |
| `callback use(string, string);` | 1.13: key, `GraphicsMode.id`: write this mode's settings into the game. What was there before is kept for `put-back` |
| `callback save(string, string);` | 1.13: key, name: keep the game's settings as they are now under this name (at most 24 characters). The console asks before a mode of the same name is replaced |
| `callback remove(string, string);` | 1.13: key, `GraphicsMode.id`: the console asks, then lets the kept mode go. The game's settings stay as they are |
| `callback put-back(string);` | 1.13: key: write back the settings the game had before the last mode was put on |

### `PadTest`

1.14: the live state of a controller while the user tests it (Settings → a controller → Test Device Inputs, Form page id "pad-test"). The host reads the pad and writes this many times a second; a theme draws a pad, its buttons lit, its sticks and triggers where they are. How the pad looks is the theme's own (NXE draws an Xbox pad, a DualShock 4 and a DualSense).

| Member | Note |
|---|---|
| `in property <bool> active: false;` | 1.14: a test is on: draw the tester (NXE draws it in place of the help column) |
| `in property <string> title;` | 1.14: the controller's name |
| `in property <string> family: "xbox";` | 1.14: "xbox" / "playstation" / "playstation-swapped" / "nintendo" / "universal" (as `Input.pad-family`); a theme with no art for a value draws "xbox" |
| `in property <string> model: "xbox";` | 1.14: which pad it is, for a drawing: "ds4" (DualShock 4), "dualsense" (DualSense and its Edge), "xbox" (open); anything a theme does not know it draws as "xbox" |
| `in property <int> buttons: 0;` | 1.14: the buttons held, one bit each: a=0 b=1 x=2 y=3 lb=4 rb=5 start=6 select=7 up=8 down=9 left=10 right=11 l3=12 r3=13 guide=14. Later minors may add bits from 15; a theme ignores bits it does not know |
| `in property <float> lx: 0;` | 1.14: the sticks, -1..1; y grows downwards (+1 = pushed down, as on the screen) |
| `in property <float> ly: 0;` |  |
| `in property <float> rx: 0;` |  |
| `in property <float> ry: 0;` |  |
| `in property <float> l-mag: 0;` | 1.21: how far the left stick is pushed, 0..1 (the length of lx and ly), and the right stick (rx and ry) |
| `in property <float> r-mag: 0;` |  |
| `in property <float> lt: 0;` | 1.14: the triggers, 0..1 |
| `in property <float> rt: 0;` |  |
| `in property <bool> show-zones: false;` | 1.14: draw the dead zones: the inner and outer rings of the sticks and the minimum of the triggers (the calibration page shows them while they are changed) |
| `in property <float> dz-l-inner: 0;` | 1.14: fractions of a stick's radius: inner 0..0.4 (moves below it count as none), outer 0.6..1 (full at it); the triggers' minimum 0..0.3 |
| `in property <float> dz-l-outer: 1;` |  |
| `in property <float> dz-r-inner: 0;` |  |
| `in property <float> dz-r-outer: 1;` |  |
| `in property <float> dz-lt: 0;` |  |
| `in property <float> dz-rt: 0;` |  |
| `in property <float> leave: 0;` | 1.14: how far B has been held to leave the test, 0..1. A press of B is a button to try there, so the page goes only when this reaches 1 (the host leaves it); a theme draws a ring or bar filling |
| `in property <string> highlight: "";` | 1.26: the stick a page is about, marked with a ring on the drawing: "" (none) / "left" / "right" (the calibration's choice of a thumbstick follows the cursor over its rows) |

### `Calibration`

1.26: the stick calibration (Settings → a controller → Calibration → Left or Right thumbstick), in the steps of the Xbox Accessories app: a test of the stick against a chart, the rotations along the edge, the rest in the middle, the result against the same chart, and a help page (the controller's own calibration routine, when its maker publishes one). The host owns every step, measure and word: it reads the stick, counts the turns, works out the correction from what it saw (1.37: the stick's centre and the reach of each side, or the dead zone and the outer limit where that is all the controller service can do, see `written`) and saves it (per controller, in the layouts file); a theme draws the step named by `step` from these members and sends what the player does to `key`, `activate` and `pointed`. The form behind it stays in `Forms.current` (page id "pad-calib"): a theme shows the step in place of the form's rows while `step` is not "".

| Member | Note |
|---|---|
| `in property <string> step: "";` | 1.26: the step that is shown: "" (none: the form) / "test" (the stick against the chart, one button) / "rotate" (the player turns the stick along the edge; no buttons) / "centre" (the player lets go; no buttons) / "done" (the result against the chart, three buttons) / "help" (the controller's own routine, one button) (open) |
| `in property <string> stick: "left";` | 1.26: "left" / "right": the thumbstick the step is about |
| `in property <string> heading;` | 1.26: the heading of the step ("Left stick test", "Left rotation", "Calibration complete!") |
| `in property <string> body;` | 1.26: what the step asks or tells, a sentence or two |
| `in property <[string]> lines;` | 1.26: lines under the body: the result's facts on "done", the controller's routine on "help"; empty for none |
| `in property <[string]> buttons;` | 1.26: the buttons of the step, in order ("Recalibrate"; "Exit", "Try again", "Get help"; "Back"); empty while a step measures |
| `in property <int> current: 0;` | 1.26: the button with the cursor |
| `in property <string> hint;` | 1.26: a line under the buttons ("Move with the D-pad: the stick is under test", "Press B to cancel"); "" for none |
| `in property <[string]> legend;` | 1.26: the chart's legend, four words: the centre's label and note ("Centre", "At rest"), then the range's label and note ("Range", "When fully pressed") |
| `in property <int> turns: 0;` | 1.26: the rotations done, and how many the step asks for (drawn "4/6") |
| `in property <int> turns-total: 6;` |  |
| `in property <float> progress: 0;` | 1.26: how far the step is, 0..1: on "rotate" the part of the edge the stick has reached this turn, on "centre" the part of the still time that has passed |
| `in property <[float]> rim;` | 1.26: the farthest the stick reached in each of 32 directions round the edge, 0..1 (0: not yet), the first at the right (3 o'clock), then clockwise as drawn; empty when the step keeps none |
| `in property <float> x: 0;` | 1.26: the stick, -1..1, as the step reads it: raw while it measures ("rotate", "centre"), as games see it otherwise; y grows downwards |
| `in property <float> y: 0;` |  |
| `in property <string> centre-verdict;` | 1.26: what the chart says, "" (not seen yet) / "good" / "bad": of the centre while the stick rests, and of the range once the stick was pushed to the edge and let go |
| `in property <string> range-verdict;` |  |
| `in property <[bool]> rim-reached;` | 1.26: per direction of `rim`, whether the stick went far enough that way to count towards a turn (the host's threshold) |
| `in property <string> written;` | 1.37: what the result ("done") wrote, "" on any other step: "correction" (the stick's own centre and the reach of its four sides, corrected at the source: every game sees a centred stick with the full range) / "dead-zone" (a dead zone alone: the stick is centred and reaches all the way, but trembles at rest) / "zones" (a dead zone and an outer limit, where the controller service of this PC cannot correct a stick) / "nothing" (it needs nothing) / "refused" (it is further off than can be corrected: what was set before stays) (open) |
| `in property <string> written-text;` | 1.37: the same in a few words ("Centre and range corrected"), for a line over `lines`; "" with `written` |
| `callback activate(int);` | 1.26: button: a press of it (the mouse, or a touch) |
| `callback pointed(int);` | 1.26: button: the pointer is over it (the cursor follows it) |
| `callback key(string);` | 1.26: a key while a step is open: "up" / "down" / "left" / "right" / "activate" / "back" (open). The host moves the cursor, goes to the next step or leaves. The pad's keys reach the host directly while a step is open (the stick under test must not move the page); a theme sends the keyboard's |

### `GuidePages`

1.14: a page of rows that the guide opens in its own panel (NXE: Guide → Controller order). The host owns the rows and the cursor: a theme draws `items`, puts its highlight on `current` (and `cell` within it), and sends the keys it gets to `key` while the page is open. Close the page's panel when `sub` goes back to "".

| Member | Note |
|---|---|
| `in property <string> sub: "";` | 1.14: the page that is open: "" (none) / "order" (Controller order) / 1.29: "profiles" (the layout profiles one slot can use, opened over the order page) / "template" (the stock layouts a new profile starts from) (open; draw an unknown page as plain rows) |
| `in property <[GuideRow]> items;` | 1.14: its rows |
| `in property <int> current: 0;` | 1.14: the row with the cursor |
| `in property <int> cell: 0;` | 1.14: the part of that row with the cursor: 0 the row itself, 1 move down, 2 move up, 3 identify |
| `in property <bool> pressed: false;` | 1.14: the row was just pressed (true for a moment): draw it pressed |
| `in property <string> heading;` | 1.14: the page's heading ("Controller order") |
| `in property <string> note;` | 1.14: a line under the rows: what happened, or why a press was refused; "" for none |
| `in property <string> family: "xbox";` | 1.14: the family of the pad in use, for the glyphs of the page's prompts (as `Input.pad-family`) |
| `callback activate(int);` | 1.14: row: a press of the row (the mouse, or a touch) |
| `callback activate-cell(int, int);` | 1.14: row, cell: a press of one part of the row |
| `callback pointed(int, int);` | 1.14: row, cell: the pointer is over that part (the cursor follows it) |
| `callback key(string);` | 1.14: a key while the page is open: "up" / "down" / "left" / "right" / "lb" / "rb" / "activate" / "secondary" / "tertiary" / "back" / "start" (open). The host moves the cursor, runs the job or closes the page. 1.27: "start" (the pad's Start button): on the Controller order page it opens Controller settings; on other pages it does nothing. |

### `GamePage`

1.17: what a game's page shows beyond `Library.selected` (its hero, logo, shots and fields are there), worked out by the host: lines of words, the hours to beat it, and the game's facts as `Field`s, picked and ordered for a page. All of it is about `game-key`; until the host has it, the lists are empty and the words "". NXE fills it; the console leaves it empty until the one-host step.  In these lists a Field's `text` is the value alone ("Gold", "12,345") and `secondary` the small words beside it ("on Steam", "last played 2 days ago"); `label` is the page's own name of the fact ("ProtonDB", "Playing now"). Keys are the ids of `Field` (protondb_tier, players, reviews, playtime, disk_size, deck, anticheat, controller_support, developer, publisher, release_date, genre, runner, store, categories ...), `kind` is the same as in `Library.selected.fields`, and `verdict` and `live` say how to colour it.

| Member | Note |
|---|---|
| `in property <string> game-key;` | 1.17: the game all of this is about (`Library.selected.game.key`, a moment later) |
| `in property <string> line;` | 1.17: one line of what it is: its developer, release date and genre joined by "  ·  "; the runner ("Steam") when none of those is known |
| `in property <string> about;` | 1.17: the short description; "" = none |
| `in property <string> tier;` | 1.17: its ProtonDB tier as the source says it ("platinum", "gold", "silver", "bronze", "borked", "native" ... open, lower case); "" = none |
| `in property <float> played-hours;` | 1.17: the hours played (for a bar against the hours to beat it) |
| `in property <float> beat-main;` | 1.17: the hours to beat it, to the half hour (HowLongToBeat): the main story; 0 = unknown |
| `in property <float> beat-extras;` | 1.17: the main story and its extras; 0 = unknown, and 0 unless it is more than `beat-main` |
| `in property <float> beat-all;` | 1.17: everything; 0 = unknown, and 0 unless it is more than both others |
| `in property <string> beat-words;` | 1.17: the words over a bar of those hours ("Time to beat", "Your 12 h against time to beat") |
| `in property <string> played-text;` | 1.21: the hours played as the host words them ("45 min", "9.5 h", "150 h"); "" under a minute |
| `in property <string> beat-main-text;` | 1.21: `beat-main` as whole hours, "1 h" at the least ("15 h"); "" when `beat-main` is 0. Likewise `beat-extras-text` and `beat-all-text` |
| `in property <string> beat-extras-text;` |  |
| `in property <string> beat-all-text;` |  |
| `in property <string> empty-note;` | 1.21: what the page says where nothing is known about the game: "Looking it up…" while `Online.busy`, "Nobody has described this game yet." when `Online.allowed`, else a note on the internet details and "Get details online" in Options |
| `in property <[Field]> sub-lines;` | 1.21: three slots under the film, in order: developer, release date, genre (Fields with those keys); a fact nobody knows is an empty Field (key "") |
| `in property <int> fresh;` | 1.17: how many of `Online.news` are newer than a week (those with `is-new`) |
| `in property <[Field]> tiles;` | 1.17: the four facts that matter most, most first (of the ProtonDB tier, players, reviews, time played, size, runner, publisher, release date, categories and store, the first four known) |
| `in property <[Field]> more;` | 1.17: every other fact of the game but the hours to beat it (those are `beat-main` ...) |
| `in property <[Field]> glance;` | 1.17: a short pick for a glance: four when the hours to beat it are known (their bar takes the rest of the room), else seven |
| `in property <[Field]> strip;` | 1.17: up to four small facts for a strip (of players, time played, size, achievements, publisher and runner) |
| `in property <[Field]> details;` | 1.17: every fact, and "You also have" (games of its franchise in the library) when there are some |
| `in property <string> start-line;` | 1.21: the line of the dashboard's game tile: the label of the first action and the game's name ("Play Hades") |
| `in property <string> start-second;` | 1.21: its second line: the hours played and when the game was played last, or only the last play when nothing was played |
| `in property <string> fresh-text;` | 1.22: `fresh` as words: "N NEW"; "" when no news is new |
| `in property <string> mods-state: "none";` | 1.33: the Mods slot: "none" (no mod manager has anything for this game: a theme hides the slot) / "ready" (a mod manager extension can manage the game's mods) / "count" (`mods-text` says how many are installed); filled by an extension of kind "mods" (extension protocol 1.2 `mods.summary`), asked when the page opens |
| `in property <string> mods-text;` | 1.33: the slot's words ("3 mods installed"), the extension's, cleaned by the host (40 characters at most) |
| `in property <string> mods-detail;` | 1.33: a second line ("2 updates on Nexus Mods"), 120 characters at most |
| `in property <string> mods-id;` | 1.33: the extension that fills the slot (its id); "" when none |
| `callback open-mods();` | 1.33: open the mod manager for the game: what the extension asks (its own page on the route "panel" as `Panels.page`, a notice or a web page); the host also offers it as the Actions id `ext.mods` ("Mods") in the game's Options |
| `in property <bool> mods-button: false;` | 1.40: show a Mods button on the page: a mod manager extension that is switched on is made for this game, and `open-mods()` opens the game's Mods menu (`ModsMenu`). It can be true while `mods-state` is still "none" (the extension has not answered yet, or has nothing to say; `mods-text` and `mods-detail` then say "Browse mods"). False = none for this game, or it is switched off: no button, and no "Mods" in its Options |
| `callback look(string);` | 1.49: show on Home what is known of a game, as its page shows it, without opening the page: `GamePage`, `Library.selected` (with its wide picture, logo and screenshots), `Online` and the Mods slot then follow this game while the route is "home" (page ""). No place is opened and no sound is played. Call it when the cursor has rested on the game for a moment (half a second), and with "" when another kind of tile is in front. It is looked up as for a page: on the disk, and online only where the user allows it. Test `game-key` before you show anything: the words of the game before stay until the new ones come |
| `in property <string> play-label;` | 1.49: the word for the button that starts the selected game: "Play", "Continue" for one that has been played before, "Back to the game" while it runs. The first of `Actions.game` keeps its own label ("Play") |

### `Scenery`

1.17: the art behind the screen: the hero picture of the game in front (or a wall of covers for a category) and its logo, with the place of the logo. The host picks and loads; a theme draws and fades. A new picture comes with its revision counted up, so a theme starts its fade on `changed art-revision` (or `logo-revision`). `logo-place` is written before `logo-revision` is counted up, so the new logo can be put in its place before it shows.

| Member | Note |
|---|---|
| `in property <string> key;` | 1.17: what the art is of: "game:<Game.key>" / "wall:<ChannelItem.id>" (a wall of the covers of a category) / "" (open) |
| `in property <image> art;` | 1.17: the wide picture behind everything |
| `in property <int> art-revision;` | 1.17: counted up each time `art` is a new picture |
| `in property <bool> has-art;` | 1.17: there is art to draw; false: fade it out (`art` may still hold the last one) |
| `in property <image> logo;` | 1.17: the logo to draw over the art |
| `in property <int> logo-revision;` | 1.17: counted up each time `logo` is a new picture |
| `in property <bool> has-logo;` | 1.17: there is a logo to draw; false: fade it out |
| `in property <LogoPlace> logo-place;` | 1.17: where the logo goes (see `LogoPlace`: `pin` 1 = where the theme always draws it) |
| `in property <string> cover-key;` | 1.56: the game that `cover` and `has-cover` are about: "game:<Game.key>" of the game in front, or of the one whose page is open. It is written last, once the host has looked: until it names your game, what is there belongs to another one. A better cover may come later under the same key. Always "" for a theme that names no size for it (`front` in the table `[pictures]` of its theme.toml) |
| `in property <image> cover;` | 1.56: its upright cover, as a shop has it: exactly as high as `front` says in this window, and as wide as that makes it (most are two to three). Nothing is cut off. It is SteamGridDB's, the one chosen in this theme or the best one, else the cover Lutris has. `Game.cover` stays what `[covers]` says |
| `in property <bool> has-cover;` | 1.56: there is one; false: draw what you have (`Game.cover`) |

### `WideCovers`

1.17: the wide covers of the row in front. The host keeps three slots: the game in front gets one once its picture is unpacked (after a short wait, so a fast run along the row unpacks nothing), and a slot keeps its picture until it is needed for another game. A theme opens the panel of the item whose game and place match a slot's `key` and `at`.

| Member | Note |
|---|---|
| `in property <[WideCover]> items;` | 1.17: the slots (three in NXE; none on a host that draws no wide covers) |

### `LogoEditor`

1.17: the page where the user moves a game's logo over its art. The host opens and closes it; the theme keeps the draft while the user moves it, draws it over `Scenery`, saves it through `LogoPlaces` (`set-at` the game's own place or `reset` it, and `set-at` the place of all games, key "") and then calls `finish("save")`. Reset the draft on `changed open`.

| Member | Note |
|---|---|
| `in property <bool> open;` | 1.17: the page is open |
| `in property <string> key;` | 1.17: the game, as `LogoPlaces` takes it (`Game.key`) |
| `in property <string> name;` | 1.17: its name, for the page's heading and words |
| `in property <bool> alone;` | 1.17: the page opened where no art of the game is drawn behind it (its pictures page): draw `Scenery` on the page |
| `callback finish(string);` | 1.17: the page is done: "save" (the places are written; the host says so, plays the sound and closes the page) (open). Any other word closes the page and writes nothing (NXE: no sound) |
| `in property <LogoPlace> draft;` | 1.21: the place the page shows now, as the host works it out (`pin`, `x`, `y`, `ax`, `ay`, `size` as `LogoPlaces` says; `set` true when `pin` is 0, as `LogoPlaces` answers it; `own` as `LogoEditor.own`): the place of all games while `all` is on or the game has none of its own, else the game's. Put before the page opens, and again by every change below |
| `in property <bool> own;` | 1.21: the game has a place of its own in the draft (a move or a size makes one; `reset-place` forgets it) |
| `in property <bool> all;` | 1.21: the page edits the place of all games (`toggle-all`), not the game's |
| `in property <bool> gliding;` | 1.21: a held D-pad still has distance to go: call `glide` once each frame while it is true |
| `in property <float> line-x;` | 1.21: the point all logos line up by when the page edits all games, across (0 the left, 0.5 the middle, 1 the right) |
| `in property <float> line-y;` | 1.21: the same, down (0 the top, 0.5 the middle, 1 the bottom) |
| `in property <string> heading;` | 1.21: the heading of the page: "All games", or the game's name |
| `in property <string> note;` | 1.21: the line under the heading: what the place is ("Games with a place of their own keep it" for all games, "A place of its own", "As in all games") |
| `in property <string> size-text;` | 1.21: the size of the logo as it is drawn, as words ("108 %"; a logo that does not fit is drawn smaller than asked for) |
| `callback frame(LogoFrame);` | 1.21: the theme's layout (see `LogoFrame`): call it as the page comes up and whenever a number in it changes; the other callbacks do nothing before it |
| `callback nudge(int, int, bool);` | 1.21: the D-pad: `dx` and `dy` are -1, 0 or 1; `repeating` is a held key's repeat (the host moves it further each time and lets the rest glide over the next frames: see `gliding`) |
| `callback glide();` | 1.21: one frame of the glide of a held D-pad (call it once each frame while `gliding` is true) |
| `callback stick(float, float);` | 1.21: the right stick, -1 to 1 each way (call it once each frame while it is off the middle) |
| `callback drag(float, float);` | 1.21: a mouse drag: how far the pointer is from where it was pressed (logical pixels), called with each move |
| `callback grow(float) -> bool;` | 1.21: bigger or smaller by this much (0.1 is 10 %); true when the size changed (the theme plays its click then, unless the key repeats). The Hub answers false |
| `callback reset-place();` | 1.21: X: the usual place and size again (of all games while `all` is on, else the game's own place is forgotten) |
| `callback toggle-all();` | 1.21: Y: edit the other place (`all`) |
| `callback save();` | 1.21: A: write the places (the game's own, then the place of all games) and finish the page as `finish("save")` does |

### `Browser`

1.18: the web browser of the Apps channel (a browser in a window of its own, run and stopped by the host like a game) and its bar. Y over the browser opens the overlay (`Lco.overlay`) with `Nav.layer` "browser" and `open` true: the theme's guide draws the bar in place of its own panel (the browser stays seen behind it), keeps its own cursor on it, and calls the callbacks below; the host reads the browser's state, sends what was asked for, and decides: a callback that cannot be done now (`back` with `can-back` false, anything while `connected` is false) is refused with the sound "error". What has the cursor goes in `Nav.zone`, and the host words the hints from it: "browser-buttons" (Back, Forward, Reload or Stop, Home), "browser-address", "browser-tab" (a tab: X closes it) or "browser-new-tab". The keys: the host gives the guide Up, Down, Left, Right, A, B and X (B calls `close`, X on a tab `tab-close`); it keeps Y and a tap of Home (the bar closes), Home held (back to the console), LB and RB, which are `back` and `forward`, and LT and RT, which bring the tab before or after the one in front to the front (the bar stays; `active` follows). The keyboard: `edit-url`, `tab-new` and a field of the page that has the focus open `TextEntry` over the bar (`Nav.layer` "text-entry", `open` stays true); every key is then the keyboard's, and when it is done or cancelled the bar is back, or the overlay closes. Outside the overlay `open` is false and the rest is empty. 1.19: the host also keeps L3 and R3 (`zoom-step` -1 and 1) and Start, which calls `type-in-page` while `field` is true; Y over a field that has the focus opens the bar, not the keyboard. A click on a field of the page (the pointer and A, or the mouse) opens the overlay on the keyboard alone: `open` true, `Nav.layer` "text-entry", `TextEntry.owner` "web-page"; each key acts on the page at once (`TextEntry.value` follows, dots for a password, which starts empty: its text is never sent), `TextEntry.done-label` is "Enter" for a field of one line (Start presses Enter there), and when it is done or cancelled the overlay closes, not back to the bar. While no overlay is up, the overlay draws `Toasts` over the browser (the theme's toast view, nothing to press: clicks go through to the page) for a download and for the zoom. 1.20: the tab strip. Over the browser Y shows and hides a row of its tabs (`strip`), drawn by the overlay while no overlay is up (`open` false), with nothing to press: clicks go through to the page. Over the page LB and RB now bring the tab before or after to the front (`tabs`, `active` and `active-index` follow); while Y is held the strip shows too (`strip-held`), and LB and RB go back and forward instead. LT and RT click as the mouse's right and left buttons. Start, not Y, now opens the bar (Start on the bar closes it again unless a field has the focus); on the bar LB and RB turn the tabs and LT and RT do nothing.

| Member | Note |
|---|---|
| `in property <bool> open;` | 1.18: the bar is up (`Nav.layer` is "browser", or "text-entry" while the keyboard is over it) |
| `in property <bool> connected;` | 1.18: the browser answers; false: the rest is empty, show `note` |
| `in property <string> url;` | 1.18: the web address of the tab in front |
| `in property <string> title;` | 1.18: its page's title, or its address while it has none |
| `in property <bool> loading;` | 1.18: it is loading (the Reload button is Stop) |
| `in property <float> progress;` | 1.18: 0 to 1, how far its load has come |
| `in property <string> secure;` | 1.18: "https" (a padlock) / "http" / "error" (the page failed to load) / "" (no page) (open) |
| `in property <bool> can-back;` | 1.18: the tab in front has a page to go back to (`back` works) |
| `in property <bool> can-forward;` | 1.18: the tab in front has a page to go forward to (`forward` works) |
| `in property <[BrowserTab]> tabs;` | 1.18: the tabs, in the browser's order |
| `in property <string> active;` | 1.18: the id of the tab in front ("" when none) |
| `in property <int> active-index: -1;` | 1.18: where the tab in front is in `tabs` (-1 when none), to keep it in view |
| `in property <bool> field;` | 1.18: a text field of the page has the focus (the host opens the keyboard on it when the bar opens) |
| `in property <string> note;` | 1.18: one line to show in place of the tabs ("The browser is not answering ..."); "" for none |
| `callback go(string);` | 1.18: open a web address, or search for the words |
| `callback back();` | 1.18: the page before, in the tab in front (LB) |
| `callback forward();` | 1.18: the page after, in the tab in front (RB) |
| `callback reload();` | 1.18: load the page in front again |
| `callback stop();` | 1.18: stop loading |
| `callback home();` | 1.18: the home page in the tab in front |
| `callback tab-new();` | 1.18: a new tab, in front; the host opens the keyboard for its address at once |
| `callback tab-select(string);` | 1.18: bring a tab to the front, by `BrowserTab.id`; the overlay closes on it |
| `callback tab-close(string);` | 1.18: close a tab, by `BrowserTab.id` (the last one is not closed: it goes to the home page) |
| `callback edit-url();` | 1.18: type a web address: the host opens `TextEntry` (owner "web-address", layout "url") on the address |
| `callback type-in-page();` | 1.18: type into the field of the page that has the focus: the host opens `TextEntry` (owner "web-page") |
| `callback close();` | 1.18: close the bar and the overlay, back to the browser (B, or a click outside the bar) |
| `in property <float> zoom;` | 1.19: how big the page in front is drawn: 1 is 100 %, 0 while it is not known |
| `callback zoom-step(int);` | 1.19: the page in front bigger (1), smaller (-1) or back to 100 % (0); the browser keeps it for the site, and `zoom` follows. The host calls it for L3 and R3; a theme may offer buttons |
| `in property <bool> strip;` | 1.20: the tab strip stands over the browser (Y shows and hides it): draw the tabs in a row at the top while `open` is false; nothing in it is pressed (the pointer goes through to the page). False on the bar and in the console |
| `in property <bool> strip-held;` | 1.20: Y is held while the strip shows: LB and RB go back and forward in the tab in front (`can-back`, `can-forward`), not to the tab before or after as they do otherwise (show them by the strip). Never true without `strip` |
| `in property <string> zoom-text;` | 1.21: the zoom as the chip at the right of the address says it, worded by the host: "" while `zoom` is not known or is 100 % (within 0.004), else the rounded percent and "%" ("125%"); draw the chip only when it is not empty |

### `Blanks`

| Member | Note |
|---|---|
| `out property <Choice> choice: { slot: -1 };` | 1.21: its `slot` is -1 (no place), as `Choice.slot` says for a choice the host gives none |
| `out property <Badge> badge;` |  |
| `out property <Hint> hint;` |  |
| `out property <Diagnostic> diagnostic;` |  |
| `out property <Field> field;` |  |
| `out property <MediaItem> media-item;` |  |
| `out property <MediaSet> media-set;` |  |
| `out property <Game> game;` |  |
| `out property <GameDetail> game-detail;` |  |
| `out property <Collection> collection;` |  |
| `out property <Section> section;` |  |
| `out property <FacetValue> facet-value;` |  |
| `out property <Facet> facet;` |  |
| `out property <FilterChip> filter-chip;` |  |
| `out property <ActionItem> action-item;` |  |
| `out property <DialogSpec> dialog-spec;` |  |
| `out property <ToastItem> toast-item;` |  |
| `out property <Pair> pair;` |  |
| `out property <FormRow> form-row;` |  |
| `out property <Form> form;` |  |
| `out property <Preset> preset;` |  |
| `out property <ManagedItem> managed-item;` |  |
| `out property <RuleNode> rule-node;` |  |
| `out property <OskKey> osk-key;` |  |
| `out property <OskRow> osk-row;` |  |
| `out property <NavRoot> nav-root;` |  |
| `out property <ThemeInfo> theme-info;` |  |
| `out property <PermissionItem> permission-item;` |  |
| `out property <ExtensionInfo> extension-info;` |  |
| `out property <ConsentSpec> consent-spec;` |  |
| `out property <RunningInfo> running-info;` |  |
| `out property <SplashInfo> splash-info;` |  |
| `out property <PanelRow> panel-row;` |  |
| `out property <Panel> panel;` |  |
| `out property <AchievementItem> achievement-item;` |  |
| `out property <StatSeries> stat-series;` |  |
| `out property <SessionRow> session-row;` |  |
| `out property <StatRank> stat-rank;` |  |
| `out property <ReaderMark> reader-mark;` |  |
| `out property <Param> param;` |  |
| `out property <NewsItem> news-item;` |  |
| `out property <ArtItem> art-item;` |  |
| `out property <LogoPlace> logo-place;` |  |
| `out property <SaveBackup> save-backup;` |  |
| `out property <LibraryRow> library-row;` | 1.21: an empty row of the games list (`Library.rows`) |
| `out property <AvatarCard> avatar-card;` | 1.21: an empty card of the figures page |
| `out property <AvatarEditCard> avatar-edit-card;` | 1.21: an empty card of the avatar editor |
| `out property <MusicItem> music-item;` |  |
| `out property <DeckCard> deck-card;` |  |
| `out property <DeckItem> deck-item;` |  |
| `out property <ChannelItem> channel-item;` |  |
| `out property <Channel> channel;` |  |
| `out property <DropSlot> drop-slot;` |  |
| `out property <AvatarPreset> avatar-preset;` |  |
| `out property <IntroItem> intro-item;` |  |
| `out property <PadItem> pad-item;` |  |
| `out property <FrameSession> frame-session;` |  |
| `out property <FrameGame> frame-game;` |  |
| `out property <FrameTile> frame-tile;` |  |
| `out property <FrameTick> frame-tick;` |  |
| `out property <FrameCompareRow> frame-compare-row;` |  |
| `out property <GraphicsMode> graphics-mode;` |  |
| `out property <FormFact> form-fact;` |  |
| `out property <GuideRow> guide-row;` |  |
| `out property <WideCover> wide-cover;` |  |
| `out property <BrowserTab> browser-tab;` | 1.18: an empty `BrowserTab` |
| `out property <LogoFrame> logo-frame;` | 1.21: an empty `LogoFrame` |
| `out property <ShaderRow> shader-row;` | 1.23: an empty row of the Shaders page's games list |
| `out property <ShaderCard> shader-card;` | 1.23: an empty card of the Shaders page |
| `out property <ShaderChip> shader-chip;` | 1.23: an empty chip of the Shaders page |
| `out property <ShaderSwitch> shader-switch;` | 1.23: an empty switch row of the Shaders page |
| `out property <ShaderJob> shader-job;` | 1.23: an empty row of the Shaders page's queue |
| `out property <ShaderSegment> shader-segment;` | 1.28: an empty part of a bar of the Shaders page |
| `out property <ShaderMark> shader-mark;` | 1.28: an empty mark of the frame-time chart of the Shaders page |
| `out property <DownloadItem> download-item: { progress: -1 };` | 1.30: its `progress` is -1 (not known) |
| `out property <NexusMod> nexus-mod;` | 1.31: an empty mod of Nexus Mods |
| `out property <NexusFile> nexus-file;` | 1.31: an empty row of a mod's Files page |
| `out property <NexusFact> nexus-fact;` | 1.31: an empty fact of a Mod page |
| `out property <ModItem> mod-item;` | 1.38: an empty row of a game's mods |
| `out property <ModsRow> mods-row;` |  |
| `out property <CaptureItem> capture-item;` | 1.34: an empty capture of the Share tab |
| `out property <GuideCard> guide-card;` | 1.49: an empty `GuideCard` |
| `out property <SideGame> side-game;` | 1.53: an empty `SideGame` |
| `out property <BackupRow> backup-row;` | 1.54: an empty row, figure, day, part and backup of the page "saves" |
| `out property <BackupFact> backup-fact;` |  |
| `out property <BackupDay> backup-day;` |  |
| `out property <BackupPart> backup-part;` |  |
| `out property <BackupCopy> backup-copy;` |  |
| `out property <Friend> friend;` | 1.60: an empty friend and an empty message |
| `out property <ChatLine> chat-line;` |  |
| `out property <AttractLayer> attract-layer;` | 1.61: an empty layer of attract mode |
| `out property <UpdateRow> update-row;` | 1.64: an empty row and an empty piece of news of the page "updates" |
| `out property <UpdateNews> update-news;` |  |

### `Shaders`

1.23: the shader pre-compiler SCSKiller. The host runs it, reads what it says and keeps the state; a theme draws it. `available` false (SCSKiller is not installed: the feature word "shaders" is off): draw no blade and no page. Every word comes from the host. `rows` and the lists of this global are `fresh` lists: a model a theme copies or watches sees a new list at each change.

| Member | Note |
|---|---|
| `in property <bool> available: false;` | 1.23: SCSKiller was found |
| `in property <string> state;` | 1.23: "" (not read yet) / "ok" / "old" (SCSKiller is too old to be read: `state-text` says so) / "failed" (it did not answer) (open) |
| `in property <string> state-text;` | 1.23: the words for a `state` that is not "ok" ("SCSKiller needs updating ..."); "" for "ok" |
| `in property <string> gpu-line;` | 1.23: "RTX 5070 Ti · driver 620.85.02 · 8.5 GB compiled"; "" when unknown |
| `in property <int> tab;` | 1.23: 0 games / 1 queue / 2 settings. The host keeps it; `set-tab` changes it |
| `in property <[string]> tabs;` | 1.23: the words of the three tabs |
| `in property <[ShaderRow]> rows;` | 1.23: the games list: sections and games in one flat list, in the order to draw |
| `in property <int> cursor: -1;` | 1.23: index into `rows` of the row in front (always a "game"; -1 when there is none). On the queue tab: index into `waiting`; on settings: index into `settings`. The host keeps it, `select` moves it |
| `in property <string> position-text;` | 1.23: "6 of 12": the place of the game in front |
| `in property <string> empty-text;` | 1.23: why `rows` is empty ("No games to compile yet"); "" when it is not |
| `in property <bool> has-detail: false;` | 1.23: a game is in front (the `detail-` members are real) |
| `in property <string> detail-name;` | 1.23: its name |
| `in property <image> detail-art;` | 1.23: its square cover (real only when `detail-has-art`) |
| `in property <bool> detail-has-art: false;` | 1.23: there is a picture in `detail-art` |
| `in property <string> detail-initial;` | 1.23: the letter to draw when there is no art |
| `in property <bool> detail-tile-generated: false;` | 1.23: `detail-art` is a generated tile (draw the initial over it) |
| `in property <[string]> detail-lines;` | 1.23: the lines under the name ("Steam · Unreal Engine 5", "Vulkan", "Last compiled 3 days ago") |
| `in property <[ShaderChip]> detail-chips;` | 1.23: the tags under them |
| `in property <[ShaderCard]> detail-cards;` | 1.23: four figures |
| `in property <string> detail-text;` | 1.23: a paragraph (the last play, or why the game cannot be compiled); may be empty |
| `in property <string> detail-note;` | 1.23: a small note (the line SCSKiller refused with); may be empty |
| `in property <[ShaderSwitch]> detail-switches;` | 1.23: the rows A changes ("Record while I play", "Shared shader hashes") |
| `in property <bool> can-play: false;` | 1.23: A plays the game (the host can launch it) |
| `in property <string> play-text;` | 1.23: the words of A on the list: "Play"; "" when it does nothing |
| `in property <string> compile-text;` | 1.23: the words of Y on the games tab ("Compile", "Compile again", "Compile the new ones"); "" = Y does nothing |
| `in property <bool> has-now: false;` | 1.23: queue tab: something is being compiled (the `now-` members are real) |
| `in property <string> now-head;` | 1.23: "NOW COMPILING" |
| `in property <string> now-count;` | 1.23: the count at the right of that head ("1 of 5") |
| `in property <string> now-name;` | 1.23: its name |
| `in property <image> now-art;` | 1.23: its square cover (real only when `now-has-art`) |
| `in property <bool> now-has-art: false;` | 1.23: there is a picture in `now-art` |
| `in property <string> now-initial;` | 1.23: the letter to draw when there is no art |
| `in property <bool> now-tile-generated: false;` | 1.23: `now-art` is a generated tile (draw the initial over it) |
| `in property <float> now-progress: -1;` | 1.23: how far it is, 0..1; -1 when not known |
| `in property <string> now-percent-text;` | 1.23: "41%" |
| `in property <string> now-left-text;` | 1.23: "about 2 min left" |
| `in property <[ShaderCard]> now-cards;` | 1.23: four figures (2x2) |
| `in property <string> now-note;` | 1.23: a paragraph under them; may be empty |
| `in property <bool> paused: false;` | 1.23: the queue is paused (draw the progress still) |
| `in property <string> waiting-head;` | 1.23: "WAITING"; "" when none wait |
| `in property <string> waiting-count;` | 1.23: the count at the right of that head ("4") |
| `in property <[ShaderJob]> waiting;` | 1.23: the games that wait, in order |
| `in property <string> done-head;` | 1.23: "DONE TODAY"; "" when none |
| `in property <string> done-count;` | 1.23: the count at the right of that head ("1") |
| `in property <[ShaderJob]> done;` | 1.23: finished since this morning |
| `in property <string> queue-note;` | 1.23: a small paragraph under the lists ("Planned first ..."); may be empty |
| `in property <string> queue-empty-text;` | 1.23: why the queue is empty ("Nothing is being compiled"); "" when it is not |
| `in property <string> move-text;` | 1.23: the words of A on the queue tab ("Move in the queue"); "" = none |
| `in property <string> pause-text;` | 1.23: the words of Y on the queue tab ("Pause" / "Resume"); "" = none |
| `in property <string> remove-text;` | 1.23: the words of X on the queue tab ("Stop" or "Remove"); "" = none |
| `in property <[ShaderSwitch]> settings;` | 1.23: settings tab: the rows ("After a graphics driver update": "Ask me") |
| `in property <string> version-line;` | 1.23: SCSKiller's version and where it is |
| `in property <string> blade-line;` | 1.23: the System blade's line ("7 games can compile", "Compiling Resident Evil Requiem") |
| `in property <float> blade-progress: -1;` | 1.23: the ring of the blade, 0..1; -1: draw no ring |
| `in property <bool> blade-alert: false;` | 1.23: draw the blade as an alert (orange) |
| `in property <int> blade-count: 0;` | 1.23: the number on an alert blade (0: none) |
| `in property <string> blade-detail;` | 1.23: the small line under the blade's name while it works ("41% · about 2 min left · then 4 more"); "" otherwise |
| `callback refresh();` | 1.23: the host reads SCSKiller again (the page opened) |
| `callback set-tab(int);` | 1.23: show a tab (see `tab`) |
| `callback select(int);` | 1.23: move the cursor (see `cursor`) |
| `callback act(string);` | 1.23: an action: "compile" (the game in front) / "play" / "toggle:<id>" (a `ShaderSwitch.id`) / "pause" / "resume" / "next" (the waiting game in front goes first) / "remove" (the waiting game in front) / "stop" / "setting:<id>" (open). 1.28 adds: "open" (the game in front gets its page: `game-open`) / "close" (back to the list) / "game-tab:<n>" (a tab of the page by number; "game-tab:next" and "game-tab:back" go round, for LB and RB) / "row:<id>" (the row in front of the page: an action is done, a setting takes its next value) / "step:<id>:<n>" (a setting takes the value n steps on, -1 or 1) / "session:<n>" (the Last play tab shows the session n steps on, -1 or 1) |
| `in property <bool> game-open;` | 1.28: a game's own page stands over the games list (A on a row: `act("open")`; `act("close")` or B closes it). The list keeps its row under it. The host keeps the page, its tab and its cursor, so a theme swap keeps them. The page's name, cover, lines and chips are the detail of the list (`detail-name`, `detail-art`, `detail-has-art`, `detail-initial`, `detail-tile-generated`, `detail-lines`, `detail-chips`); `can-play`, `play-text` and `compile-text` still say what X and Y do |
| `in property <[string]> game-tabs;` | 1.28: the page's tabs ("Overview", "Last play", "Settings") and which one shows; `act("game-tab:<n>")` turns them (LB and RB) |
| `in property <int> game-tab;` |  |
| `in property <int> game-cursor;` | 1.28: the row in front on the page: an action row on Overview, a setting on Settings; -1 for none (Last play has rows of its own: `game-session`). `select(i)` moves it while `game-open` |
| `in property <string> game-verdict;` | 1.28: Overview: the strip under the name ("Ready to play · compiled for your driver. Nothing stuttered last time you played.") |
| `in property <string> game-verdict-tone;` | 1.28: its tone: "good" (green) / "warn" (orange) / "bad" (red) / "busy" (grey, `game-progress` fills it) (open) |
| `in property <float> game-progress: -1;` | 1.28: 0 to 1 while this game compiles (fill the strip that far); -1 otherwise |
| `in property <float> game-ring: -1;` | 1.28: the ring: how much of the game's pipelines SCSKiller has covered, 0 to 1; -1: draw no ring (the figure is unknown) |
| `in property <string> game-ring-text;` | 1.28: the big words in the ring ("96%") and the small ones under them ("covered") |
| `in property <string> game-ring-note;` |  |
| `in property <[ShaderCard]> game-cards;` | 1.28: the figures beside the ring (compile time, on disk, shaders), three or fewer |
| `in property <string> game-play-head;` | 1.28: the bar of the last play: its head ("LAST TIME YOU PLAYED"), the small words at its right ("31 min"), its parts (each with the words of its key, "4,234 from the cache"; a part with nothing in it is left out), and one sentence in the bar's place when there is no bar (`game-play-segments` empty) |
| `in property <string> game-play-side;` |  |
| `in property <[ShaderSegment]> game-play-segments;` |  |
| `in property <string> game-play-text;` |  |
| `in property <string> game-note;` | 1.28: a note under the bar, a line or two ("Keep playing with recording on: what it sees goes into the next compile."); may be empty |
| `in property <string> game-actions-head;` | 1.28: the rows of what can be done ("WHAT YOU CAN DO": compile, compile ray tracing only, clear the cache, clear the recording). `act("row:<id>")` does the one in front; one with `enabled` false is drawn dim and does nothing. The ids are open |
| `in property <[ShaderSwitch]> game-actions;` |  |
| `in property <string> game-help;` | 1.28: a sentence about the row in front (an action on Overview, a setting on Settings), made by the host; may be empty |
| `in property <string> game-facts-head;` | 1.28: the facts under the rows ("WHERE THE SHADERS COME FROM": label, value and a note), nothing to press |
| `in property <[ShaderCard]> game-facts;` |  |
| `in property <string> game-last-head;` | 1.28: Last play: the head ("LAST TIME YOU PLAYED"), the small words at its right ("31 min") and the sentence under them, a line or two ("31 min: 176 pipelines had to compile while you played, the slowest took 48 ms; 4,234 came from the driver cache.") |
| `in property <string> game-last-side;` |  |
| `in property <string> game-last-text;` |  |
| `in property <string> game-chart;` | 1.28: the frame-time line as Path commands in a 1000 x 240 box (as `Frames.chart`; "" for no chart), the area under it, the marks of the two axes, the hitches as marks, the key under the chart (`ShaderSegment`s with `share` 0), and a sentence drawn in the chart's place while there is none ("Update SCSKiller to see frame times") |
| `in property <string> game-chart-area;` |  |
| `in property <[FrameTick]> game-chart-x;` |  |
| `in property <[FrameTick]> game-chart-y;` |  |
| `in property <[ShaderMark]> game-chart-marks;` |  |
| `in property <[ShaderSegment]> game-chart-keys;` |  |
| `in property <string> game-chart-note;` |  |
| `in property <[ShaderCard]> game-last-cards;` | 1.28: the figures under the chart (from the cache, compiled while playing, while loading, 1% low), four or fewer |
| `in property <string> game-sessions-head;` | 1.28: the sessions: the head ("EARLIER SESSIONS"), the small words at its right ("3 kept"), one line a session, newest first ("Dec 18, 2:00 AM · 4 min · no stutter"), and which one the tab shows (-1: none); `act("session:<n>")` steps (Left and Right) |
| `in property <string> game-sessions-side;` |  |
| `in property <[string]> game-sessions;` |  |
| `in property <int> game-session: -1;` |  |
| `in property <string> game-settings-head;` | 1.28: Settings: the head ("SETTINGS FOR THIS GAME"), the rows (A gives the one in front its next value: `act("row:<id>")`; Left and Right step it: `act("step:<id>:<n>")`; a `value` of "Follows Settings" is taken from SCSKiller's own settings) and the note under them |
| `in property <[ShaderSwitch]> game-settings;` |  |
| `in property <string> game-settings-note;` |  |
| `in property <string> game-settings-title;` | 1.28: the panel beside the settings: the head of the row in front (its label in capitals) and its explanation, the facts of the recording under their head, and the words of the last compile under theirs; a head is "" when its part has nothing to say |
| `in property <string> game-settings-text;` |  |
| `in property <string> game-record-head;` |  |
| `in property <[ShaderCard]> game-record-facts;` |  |
| `in property <string> game-last-compile-head;` |  |
| `in property <string> game-last-compile-text;` |  |

### `Downloads`

1.30: the console's download queue. The host owns the engine (aria2), the files, the order, the words and the two settings; a theme draws the list and sends the cursor and the actions back. Reached from the tile `page:downloads` of a channel, and the Settings page "downloads" holds the two settings as a form.

| Member | Note |
|---|---|
| `in property <bool> available: false;` | 1.30: a download engine is there (aria2 was found, or one already runs) |
| `in property <string> state;` | 1.30: "" (not looked at yet) / "starting" / "ok" / "failed" (open) |
| `in property <string> state-text;` | 1.30: the words for a `state` that is not "ok" ("The download engine was not found ..."); "" for "ok" |
| `in property <string> engine-line;` | 1.30: the engine's line ("aria2 1.37 · shared with Varia", "aria2 1.37"); "" when unknown |
| `in property <[DownloadItem]> items;` | 1.30: the one list in the order to draw: heads and their rows, active first, then waiting, then done and failed |
| `in property <int> cursor: -1;` | 1.30: index into `items` of the row in front (never a head); -1 when there is none. The host keeps it, `select` moves it |
| `in property <string> position-text;` | 1.30: "2 of 7": the place of the row in front among the downloads; "" when none |
| `in property <string> empty-text;` | 1.30: why `items` is empty ("Nothing is downloading"); "" when it is not |
| `in property <string> summary-line;` | 1.30: the totals, for the top of the page and the System blade ("2 downloading · 3.4 MB/s · 1 waiting", "3 done") |
| `in property <float> total-progress: -1;` | 1.30: every active download together, 0..1; -1 when none is active |
| `in property <string> act-text;` | 1.30: the words of A for the row in front ("Retry" for a failed one); "" = A does nothing |
| `in property <string> pause-text;` | 1.30: the words of Y for the row in front ("Pause" / "Resume"); "" = Y does nothing |
| `in property <string> remove-text;` | 1.30: the words of X for the row in front ("Cancel" while it runs, "Remove" once done or failed); "" = none |
| `in property <bool> paused-all: false;` | 1.30: every download is paused (`act("resume-all")` resumes them) |
| `in property <string> all-text;` | 1.30: the words of Start ("Pause all" / "Resume all" / "Clear the done ones"); "" = Start does nothing |
| `in property <int> simultaneous: 3;` | 1.30: downloads at once, 1 to 8 (the Settings row "Downloads at once") |
| `in property <string> simultaneous-text;` | 1.30: its words ("3 at once") |
| `in property <int> speed-limit: 0;` | 1.30: the speed limit in KB/s; 0 = none |
| `in property <string> speed-limit-text;` | 1.30: its words ("5 MB/s", "No limit") |
| `in property <string> folder-text;` | 1.30: where the files go ("~/Downloads/Foyer") |
| `callback refresh();` | 1.30: the host looks at the engine again (the page opened) |
| `callback select(int);` | 1.30: move the cursor (see `cursor`); a head is stepped over |
| `callback act(string);` | 1.30: an action on the row in front, or on all: "pause" / "resume" / "cancel" / "remove" / "retry" / "pause-all" / "resume-all" / "clear-done" / "all" (what `all-text` says) (open) |

### `Nexus`

1.31: Nexus Mods (nexusmods.com), as pages a controller drives: Browse (a grid of mods for one game, with tabs), Mod (one mod's page) and Files (its files, and from there the Downloads queue). The host does everything: the requests, the key, who may download what (Premium members get a direct link; others are taken to the site's page for the file), the words, the cursor, the pictures (they arrive while the list is looked at), paging (more mods come as the cursor nears the end). A theme draws `page` and sends the keys. The key map it should give: LB/RB tabs (`act("tab:back")`, `act("tab:next")`), d-pad the cursor (`select(int)` / `select-file(int)`), A `act("act")` (the host's `act-text` says what: open the mod, its files, a download), X `act("x")` (`x-text`: Search), Y `act("y")` (`y-text`: Sort), Start `act("start")` (`start-text`: Options), B `act("back")` (the host goes up a page: Files to Mod, Mod to Browse; on Browse it does nothing and the theme leaves the route itself). Nothing here is a theme's decision: a theme that wants a different look reads the same members.

| Member | Note |
|---|---|
| `in property <bool> available: false;` | 1.31: the feature is on (the feature word "nexus"); false: draw no tile and no page |
| `in property <string> state;` | 1.31: "" (nothing asked yet) / "loading" / "ok" / "empty" (the list has nothing) / "failed" (`state-text` says why) |
| `in property <string> state-text;` | 1.31: why `state` is "failed", in the host's words ("Nexus Mods did not answer", "The key was refused") |
| `in property <string> page;` | 1.31: "browse" / "mod" / "files": the page the theme shows (the host moves between them; B goes back up) |
| `in property <string> title;` | 1.31: the title of the page ("Mods for Cyberpunk 2077", the mod's name, "Files of Cyber Engine Tweaks") |
| `in property <string> subtitle;` | 1.31: under the title ("Nexus Mods · cyberpunk2077", "by yamashi · Gameplay") |
| `in property <string> account-line;` | 1.31: the account, in one line ("Signed in as Alex · Premium", "No API key: browsing only", "The key was refused") |
| `in property <bool> signed-in;` | 1.31: a key is kept and Nexus accepted it |
| `in property <bool> premium;` | 1.31: the member is Premium (downloads go straight to the queue) |
| `in property <string> game-domain;` | 1.31: the game these pages are about: Nexus' domain name ("cyberpunk2077") and its name |
| `in property <string> game-name;` |  |
| `in property <[string]> tabs;` | 1.31: the Browse tabs ("Trending", "Latest", "Updated", "Endorsed", "Search") and the one shown |
| `in property <int> tab;` |  |
| `in property <string> query;` | 1.31: the words of the Search tab's search ("" = none yet); shown in the tab's heading |
| `in property <string> sort-text;` | 1.31: how the list is ordered, in words ("Most downloaded first"); "" on tabs with one order |
| `in property <[NexusMod]> mods;` | 1.31: the mods of the Browse page, in the order to draw (a fresh list at each change) |
| `in property <int> cursor: -1;` | 1.31: the mod in front of `mods`; -1 none. Send `select(int)` when the cursor moves |
| `in property <string> position-text;` | 1.31: "12 of 240" |
| `in property <string> count-text;` | 1.31: "240 mods" / "7 found" / "" (the count of the whole list, not only what is loaded) |
| `in property <bool> loading-more;` | 1.31: more mods are being fetched for the end of the list (draw a small working sign there) |
| `in property <string> empty-text;` | 1.31: what to say when `state` is "empty" ("Nothing found for 'xyz'", "No mods on Nexus for this game yet") |
| `in property <NexusMod> mod;` | 1.31: the mod of the Mod page (and of the Files page); its `art` is the big picture when `mod-has-art` |
| `in property <image> mod-art;` | 1.31: the big picture of the Mod page (real only when `mod-has-art`) |
| `in property <bool> mod-has-art;` |  |
| `in property <string> mod-text;` | 1.31: the mod's description as plain words (the site's markup removed), paragraphs apart by a blank line; may be long |
| `in property <[NexusFact]> mod-facts;` | 1.31: the facts beside it ("Category" "Gameplay", "Version", "By", "Uploaded", "Updated", "Endorsements", "Downloads", "Size") |
| `in property <string> mod-tags;` | 1.31: the mod's tags, in words ("Quality of Life · User Interface"); may be empty |
| `in property <string> mod-note;` | 1.31: a note on the Mod page ("Adult content", "Files need an API key: Settings → Nexus Mods"); "" for none |
| `in property <[NexusFile]> files;` | 1.31: the rows of the Files page (heads and files, in the order to draw) |
| `in property <int> file-cursor: -1;` | 1.31: the file in front (never a head); -1 none. Send `select-file(int)` when the cursor moves |
| `in property <string> file-position-text;` | 1.31: "2 of 9" |
| `in property <string> files-note;` | 1.31: the note under the Files page, why A does what it does ("Premium: downloads start here and show on the Downloads page.", "Free member: A opens the file's page in the browser, where its button starts the download.", "Files need an API key: Settings → Nexus Mods.") |
| `in property <string> act-text;` | 1.31: the words of A for the row or page in front ("Open" on Browse, "Files" on the Mod page, "Download" / "Download again" / "Open on the site" on Files); "" when A does nothing. A theme shows a key's hint only while its words are non-empty. |
| `in property <string> x-text;` | 1.31: the words of X ("Search" on Browse, "Open on the site" on Mod and Files); "" when X does nothing |
| `in property <string> y-text;` | 1.31: the words of Y ("Sort" on the Browse page's Search tab while it has results; "" elsewhere) |
| `in property <string> start-text;` | 1.31: the words of Start ("Options": another game, adult mods, the key); "" when Start does nothing |
| `in property <string> adult-text;` | 1.31: the setting words, for a theme that shows them: "Adult mods hidden" / "Adult mods shown", "Key entered" / "No key" |
| `in property <string> key-text;` |  |
| `in property <string> endorse-text;` | 1.32: the words of the Endorse row of the Options menu for the mod in front: "Endorse" / "Endorsed" / "Endorse in N min" (the site allows an endorsement 15 minutes after a download of the mod) / "" (no key, or no mod in front) |
| `callback refresh();` | 1.31: ask the host to look again (the page gained focus; the key changed) |
| `callback set-tab(int);` | 1.31: a Browse tab by number |
| `callback select(int);` | 1.31: the cursor moved on the Browse grid / on the Files page |
| `callback select-file(int);` |  |
| `callback act(string);` | 1.31: a key or a verb: "act" (A) / "x" / "y" / "start" / "back" (B) / "tab:next" / "tab:back" / "open" (the mod in front) / "files" / "download" / "site" / "search" / "sort" / "more" (fetch the next page now) / 1.32: "endorse" (the mod in front; the host checks the site's rule, a download then 15 minutes, before it asks) / "reload" (the Mod page afresh) (open: a theme may send a word the host does not know; it is ignored) |
| `callback search(string);` | 1.31: words to search for (a theme with its own keyboard; the host's X opens the console's) |

### `Captures`

1.34: the newest captures of the Share tab (clips and screenshots together, newest first) as a strip of thumbnails under the rows, and the preview: one of them grows into a picture-in-picture inside the guide and the host plays it (the sound too). The host scans, makes the thumbnails, decodes, keeps the cursor, runs the player and the delete, and words everything; a theme draws the cards of `items` around `cursor`, the grown picture, its bar and its legend, and sends the keys back: Left and Right `nudge(-1)` / `nudge(1)` (on the strip, and while grown), A `act("open")` on the strip and `act("toggle")` while grown, B `act("close")` while grown, Start `act("menu")` while grown, and inside the menu A `act("menu:<id>")` and B `act("menu-close")`. Since 1.45 the host's legend gives a grown clip Left and Right for `act("rewind")` / `act("forward")` and LB and RB for `nudge(-1)` / `nudge(1)`: a theme that draws `preview-hints` sends those. Since 1.46 a clip can be trimmed where it is grown (`trim-state`): the theme draws the strip, the part and the words, and sends X as `act("edge")` and Y as `act("play")` too. The lists are `fresh` lists: a model a theme copies or watches sees a new list at each change.

| Member | Note |
|---|---|
| `in property <[CaptureItem]> items;` | 1.34: newest first, at most 30. Over a running game they are that game's captures only (all of them are on the page "gallery" of the console, `Gallery`) |
| `in property <int> count;` |  |
| `in property <string> empty-text;` | 1.34: what shows up here (a sentence) while `items` is empty, "" when it is not (over a running game: while that game has none) |
| `in property <int> cursor;` | 1.34: the item the strip's bar is on; the host keeps it (`nudge` moves it, clamped to 0..count-1) |
| `in property <string> preview-id;` | 1.34: the id of the capture that is grown; "" = none |
| `in property <string> preview-state;` | 1.34: "" (none) / "poster" (grown, the first frame is not there yet; also a screenshot) / "playing" / "paused" / "ended" / "failed" (open; draw a word you do not know as "poster") |
| `in property <image> preview-image;` | 1.34: the frame now, or the poster |
| `in property <bool> preview-has-image;` |  |
| `in property <float> preview-progress;` | 1.34: how far the clip is, 0..1 (0 for a screenshot) |
| `in property <string> preview-time-text;` | 1.34: "0:12 / 0:30"; "" for a screenshot |
| `in property <string> preview-note;` | 1.34: the host's words about the preview ("Could not play this clip"); "" when there is none |
| `in property <[Hint]> preview-hints;` | 1.34: the legend while grown (A Pause, Left and Right, LB and RB over a clip, Start Options, B Back), worded by the host |
| `in property <bool> menu-open;` | 1.34: the Start menu over the preview is open |
| `in property <string> menu-title;` |  |
| `in property <[ActionItem]> menu;` | 1.34: its rows: "folder" and "delete"; `Captures.act("menu:<id>")` runs one. 1.46: a clip has "trim" first (for a theme with `api` 1.46 or newer), and a row may have a `hint`: a line of words to draw under its label |
| `in property <string> trim-state;` | 1.46: the clip is being trimmed: "" (it is not) / "start" (its first picture is looked for) / "end" (its last one) / "save" (what to do with the part: `menu` is open with "trim-new" and "trim-replace", the part plays behind it) / "saving" (open; draw a word you do not know as "saving"). `preview-progress` is where the clip is now |
| `in property <image> trim-strip;` | 1.46: pictures from all over the clip side by side, one wide strip, the length of the clip from end to end |
| `in property <bool> trim-has-strip;` |  |
| `in property <float> trim-from;` | 1.46: the part that is kept, 0..1 of the clip: what lies before `trim-from` and after `trim-to` is dark. While the start is looked for it is all of it, while the end is looked for it goes on to the end of the clip |
| `in property <float> trim-to;` |  |
| `in property <string> trim-start-text;` | 1.46: the words over the left end of the strip, its middle and its right end ("Start 0:12.35", "Find the end", "0:28.80") |
| `in property <string> trim-title;` |  |
| `in property <string> trim-end-text;` |  |
| `in property <bool> preview-at-start;` | 1.49: the clip stands at its first (its last) picture, or while its end is looked for at the first one that may be the last: a step back (on) in it changes nothing, and a theme can say so. Both false over a screenshot |
| `in property <bool> preview-at-end;` |  |
| `callback nudge(int);` | 1.34: Left and Right on the strip, LB and RB while a clip is grown: -1 newer, +1 older (the host clamps) |
| `callback act(string);` | 1.34: "open" (A on the strip: grow the item at `cursor` and play it) / "close" (B) / "toggle" (A while grown: pause or resume) / "menu" (Start) / "menu-close" / "menu:<id>" (a row of `menu`) / "confirm" / "cancel" (the host's delete question; a theme that draws the question itself sends these) / 1.45: "rewind" / "forward" (Left and Right while grown: 5 seconds back or on in the clip, playing or paused, and it stays within the clip; over a screenshot, or a clip that cannot be played, the same as `nudge`) / 1.46: "menu:trim" (the row "Trim" of a clip) begins to trim it. For as long as `trim-state` is not "" the words mean what `preview-hints` says: "toggle" (A) takes the picture that is shown as the first or last one, "rewind" and "forward" go 1 second (further when held), `nudge` 1 picture, "close" and "menu-close" (B) one step back; new are "play" (Y: play the part, or stand), "edge" (X: to the end of the clip) and, at any time, "away" (the theme shows something else now: the preview closes with all that is open in it; a part that is being saved is saved all the same) (open) |

### `Gallery`

1.42: the Captures page (page "gallery" of the route "home", the ChannelItem "page:gallery" of a channel): every clip and screenshot of every game as a wall of `columns` x `rows` cards, newest first. The host scans, filters, turns the pages, makes the thumbnails, keeps the cursor, plays the preview, deletes and words everything; a theme draws the tabs, the header, the cards of `items` (the page in front only) and the grown picture, and sends the keys back. The key map it should give: d-pad `move-by(x, y)` (left and right past an edge turn the page), Up from the top row to the tabs and there Left and Right `set-kind`, LB and RB `turn(-1)` / `turn(1)`, X `next-game()`, A `act("open")`, Start `act("menu")`, B leaves the page. While `preview-id` is set: Left and Right `act("rewind")` / `act("forward")` (1.45; before it `nudge`), LB and RB `nudge(-1)` / `nudge(1)`, A `act("toggle")`, B `act("close")`, Start `act("menu")`. While `menu-open`: A `act("menu:<id>")`, B `act("menu-close")`. The hints of each state are in `Input.hints` (and in `preview-hints`). The lists are `fresh` lists: a model a theme copies or watches sees a new list at each change.

| Member | Note |
|---|---|
| `in property <[CaptureItem]> items;` | 1.42: the cards of the page in front, at most `columns * rows`, row by row |
| `in property <int> count;` | 1.42: how many captures the tab and the game filter leave, on all pages |
| `in property <string> count-text;` | 1.42: "8 videos · 412 MB" (their number and their size on disk); "" when `count` is 0 |
| `in property <string> empty-text;` | 1.42: "No captures yet", "No videos yet", "No screenshots of <game>" while the wall is empty, "" when it is not |
| `in property <int> columns;` | 1.42: the size of one page of the wall: 4 and 2, since 1.49 what the theme says in `[gallery]` of its theme.toml |
| `in property <int> rows;` |  |
| `in property <int> cursor;` | 1.42: the place in `items` of the card the cursor is on |
| `in property <int> page;` | 1.42: the page in front, 0-based, and how many there are (at least 1) |
| `in property <int> pages;` |  |
| `in property <string> page-text;` | 1.42: "1 of 3"; "" while there is one page |
| `in property <[string]> kinds;` | 1.42: the tabs, in order ("Videos", "Screenshots", "All"), and the one in front; the page opens on the first |
| `in property <int> kind;` |  |
| `in property <string> game-text;` | 1.42: the game filter: "All games" or a game's name |
| `in property <string> preview-id;` | 1.42: the id of the capture that is grown; "" = none |
| `in property <string> preview-state;` | 1.42: as `Captures.preview-state`: "" / "poster" / "playing" / "paused" / "ended" / "failed" (open; draw a word you do not know as "poster"); a screenshot grows as "poster" and nothing plays |
| `in property <image> preview-image;` |  |
| `in property <bool> preview-has-image;` |  |
| `in property <float> preview-progress;` | 1.42: how far the clip is, 0..1 (0 for a screenshot) |
| `in property <string> preview-time-text;` | 1.42: "0:12 / 0:30"; "" for a screenshot |
| `in property <string> preview-note;` |  |
| `in property <[Hint]> preview-hints;` | 1.42: the legend while grown, worded by the host |
| `in property <bool> menu-open;` | 1.42: the menu of a card (Start), over the wall or over the grown preview |
| `in property <string> menu-title;` |  |
| `in property <[ActionItem]> menu;` | 1.42: its rows: "folder" and "delete"; `Gallery.act("menu:<id>")` runs one. 1.46: a clip has "trim" first (for a theme with `api` 1.46 or newer), and a row may have a `hint`: a line of words to draw under its label |
| `in property <string> trim-state;` | 1.46: the clip is being trimmed: "" (it is not) / "start" (its first picture is looked for) / "end" (its last one) / "save" (what to do with the part: `menu` is open with "trim-new" and "trim-replace", the part plays behind it) / "saving" (open; draw a word you do not know as "saving"). `preview-progress` is where the clip is now |
| `in property <image> trim-strip;` | 1.46: pictures from all over the clip side by side, one wide strip, the length of the clip from end to end |
| `in property <bool> trim-has-strip;` |  |
| `in property <float> trim-from;` | 1.46: the part that is kept, 0..1 of the clip: what lies before `trim-from` and after `trim-to` is dark. While the start is looked for it is all of it, while the end is looked for it goes on to the end of the clip |
| `in property <float> trim-to;` |  |
| `in property <string> trim-start-text;` | 1.46: the words over the left end of the strip, its middle and its right end ("Start 0:12.35", "Find the end", "0:28.80") |
| `in property <string> trim-title;` |  |
| `in property <string> trim-end-text;` |  |
| `in property <bool> preview-at-start;` | 1.49: the clip stands at its first (its last) picture, or while its end is looked for at the first one that may be the last: a step back (on) in it changes nothing, and a theme can say so. Both false over a screenshot |
| `in property <bool> preview-at-end;` |  |
| `callback move-by(int, int);` | 1.42: the d-pad on the wall: `x` -1 left, 1 right; `y` -1 up, 1 down (the host clamps and turns the pages) |
| `callback turn(int);` | 1.42: LB and RB: -1 the page before, 1 the page after |
| `callback select(int);` | 1.42: the cursor to this place of `items` (a pointer) |
| `callback set-kind(int);` | 1.42: the tab at this place of `kinds` |
| `callback next-game();` | 1.42: X: the next game that has captures, and after the last "All games" again |
| `callback nudge(int);` | 1.42: while grown (LB and RB since 1.45, before it Left and Right): -1 the card before, 1 the one after |
| `callback act(string);` | 1.42: "open" (A: grow the card at `cursor`) / "close" (B) / "toggle" (A while grown) / "menu" (Start) / "menu-close" / "menu:<id>" / "confirm" / "cancel" (the host's delete question; a theme that draws the question itself sends these) / 1.45: "rewind" / "forward" (Left and Right while grown, as `Captures.act`) / 1.46: "menu:trim" (also from the menu of a card of the wall), and while `trim-state` is not "" the words mean what `Captures.act` says of them; "play" (Y), "edge" (X), "away" (open) / 1.57: "show:<id>" (from any page): the page of the captures opens on this one of `latest`, grown, with the others of its game around it (LB and RB); "close" leads back to the page it was shown on. The theme sounds, as with "open" |
| `in property <[CaptureItem]> latest;` | 1.49: the newest captures of all, six at most, the newest first, whatever page is in front: for a card on Home or in a panel. `[gallery] latest = true` in theme.toml asks for them; empty without it. Their `id`s are those of `items` |

### `ModList`

1.38: the mods of one game as one list (page "mods" of the route "home", params = the game's key). `GamePage.open-mods()` and "Mods" in a game's Options open it when the extension that looks after the game's mods says `list`; other extensions keep their own page in `Panels.page`. The host does everything: it asks the extension, keeps the cursor and the mod in the hand, lines the changes up, words every key and puts the mod files that come from Nexus Mods into the game. A theme draws the list and sends the keys. The key map it should give: d-pad the cursor (`select(int)`), A `act("toggle")`, X `act("move")`, then Up and Down `act("up")` and `act("down")` and A or X `act("drop")` while `moving`, Y `act("add")`, Start `act("more")`, B `act("cancel")` while `moving`, else the theme leaves the page.

| Member | Note |
|---|---|
| `in property <string> state;` | 1.38: "" (not asked yet) / "starting" / "ok" / "empty" (no mod yet) / "failed" (open; draw a word you do not know as "ok") |
| `in property <string> state-text;` | 1.38: the words for a `state` that is not "ok"; "" for "ok" |
| `in property <string> title;` | 1.38: the page's name ("Cyberpunk 2077 mods") |
| `in property <string> summary-line;` | 1.38: "3 mods, 2 on" |
| `in property <string> notice;` | 1.38: something the player should know about all of them ("Quit the game to change its mods."); "" = nothing |
| `in property <[ModItem]> items;` | 1.38: the mods in the order to draw: the ones the order matters for first, in that order, then the others by name |
| `in property <int> cursor: -1;` | 1.38: index into `items` of the row in front; -1 when there is none. The host keeps it, `select` moves it |
| `in property <string> position-text;` | 1.38: "2 of 7": the place of the row in front; "" when none |
| `in property <bool> moving: false;` | 1.38: the row in front is in the hand: Up and Down move it among the movable ones |
| `in property <bool> busy: false;` | 1.38: a change is being made (the list stays usable, more changes line up) |
| `in property <string> busy-text;` | 1.38: its words ("Putting Equipment-EX into the game"); "" when not `busy` |
| `in property <float> progress: -1;` | 1.38: how far it is, 0..1; -1 = not known |
| `in property <string> act-text;` | 1.38: the words of A ("Turn on" / "Turn off" / "Put it here"); "" = A does nothing |
| `in property <string> move-text;` | 1.38: the words of X ("Change the order"); "" = X does nothing |
| `in property <string> more-text;` | 1.38: the words of Start ("Delete and more"); "" = Start does nothing |
| `in property <string> add-text;` | 1.38: the words of Y ("Find mods"); "" = Y does nothing |
| `callback refresh();` | 1.38: the host asks the extension again (the page opened) |
| `callback select(int);` | 1.38: move the cursor (see `cursor`) |
| `callback act(string);` | 1.38: "toggle" / "move" / "up" / "down" / "drop" / "cancel" / "remove" (asks first) / "apply" (puts the mods that are on into the game again) / "add" (the game's page on Nexus Mods) / "more" (the menu of the mod in front) / "stop" (open) |

### `ModsMenu`

1.40: the Mods menu of a game: one page with two tabs, Browse and Manage, each with sub tabs of its own. It is the page "nexus" of the route "home" (params = the game's key) while `tabbed` is true; `GamePage.open-mods()`, "Mods" and "Find mods on Nexus" open it. On Browse the page draws `Nexus` as before, its sub tabs are `Nexus.tabs`; on Manage it draws `items` and the row in front from here. The mod and its files (`Nexus.page` "mod" and "files") open over Browse without the tabs. The host keeps the tab, the sub tab, the row of each list and the mod in the hand, and words everything. The key map a theme should give: LB and RB `step-tab`, Left and Right `step-sub`, Up and Down `select` (`act("up")` and `act("down")` while `locked`), A `act("act")`, X `act("x")`, Y `act("y")`, Start `act("start")`, B `act("cancel")` while `locked`, else the theme leaves the page.

| Member | Note |
|---|---|
| `in property <bool> tabbed: false;` | 1.40: the page is a game's Mods menu; false when Nexus Mods is open without a game (draw `Nexus` alone then) |
| `in property <[string]> tabs;` | 1.40: the words of the tabs ("Browse", "Manage") |
| `in property <int> tab;` | 1.40: the tab in front: 0 = Browse, 1 = Manage |
| `in property <[string]> sub-tabs;` | 1.40: the words of the sub tabs of the tab in front (Browse: those of `Nexus.tabs`; Manage: "Installed", "Load order", "Downloads") |
| `in property <int> sub-tab;` |  |
| `in property <string> title;` | 1.40: whose mods these are ("Cyberpunk 2077 mods") |
| `in property <bool> locked: false;` | 1.40: a mod is in the hand: the tabs do nothing until it is put down, draw them quieter |
| `in property <string> state;` | 1.40: Manage: "" (not asked yet) / "starting" / "ok" / "empty" (nothing in this list) / "failed" / "none" (no mod manager looks after this game) (open; draw a word you do not know as "ok") |
| `in property <string> state-text;` | 1.40: the words for a `state` that is not "ok"; "" for "ok" |
| `in property <string> count-text;` | 1.40: one line over the list ("9 mods, 7 on", "Number 1 loads first", "2 on the way, 2 done") |
| `in property <[ModsRow]> items;` | 1.40: the rows of the sub tab in front |
| `in property <int> cursor: -1;` | 1.40: index into `items` of the row in front; -1 when there is none. The host keeps it, `select` moves it |
| `in property <string> position-text;` | 1.40: "2 of 9"; "" when no row is in front |
| `in property <string> head;` | 1.40: the row in front: its name, its facts, a sentence about it, and a line for the foot of its side of the page |
| `in property <[NexusFact]> facts;` |  |
| `in property <string> note;` |  |
| `in property <string> foot;` |  |
| `in property <float> progress: -1;` | 1.40: the bar of the download in front, 0..1; -1 = no bar. `percent-text` ("62%"), `left-text` ("41 MB of 66 MB") and `right-text` ("8.3 MB/s", "paused") are its words |
| `in property <string> percent-text;` |  |
| `in property <string> left-text;` |  |
| `in property <string> right-text;` |  |
| `in property <string> notice;` | 1.40: something the player should know about all mods of the game ("Quit the game to change its mods."); "" = nothing |
| `in property <bool> busy: false;` | 1.40: a change is being made (the list stays usable), its words and how far it is, 0..1 (-1 = not known) |
| `in property <string> busy-text;` |  |
| `in property <float> busy-progress: -1;` |  |
| `in property <string> act-text;` | 1.40: the words of A, X, Y and Start on Manage ("Turn off", "Cancel", "", "Delete and more"); "" = the key does nothing |
| `in property <string> x-text;` |  |
| `in property <string> y-text;` |  |
| `in property <string> start-text;` |  |
| `callback refresh();` | 1.40: the host asks for the mods again |
| `callback step-tab(int);` | 1.40: the tab before (-1) or after (1) the one in front; the tabs end, they do not go round |
| `callback step-sub(int);` | 1.40: the same for the sub tabs of the tab in front, Browse or Manage |
| `callback set-tab(int);` | 1.40: a tab or a sub tab by its index (the mouse) |
| `callback set-sub(int);` |  |
| `callback select(int);` | 1.40: move the cursor of `items` |
| `callback act(string);` | 1.40: "act" / "x" / "y" / "start" (what the keys of the row in front do, see the words) / "up" / "down" (move the mod in the hand) / "cancel" (put it back) (open) |

### `Friends`

1.60: the user's friends on Steam: who is there, the conversations, who asks to be a friend, and one open chat. It is a page of its own (page "friends" of the route "home", the ChannelItem "page:friends") and a page of the guide, also over a running game; `place` says which. It is there for a theme with the table `[friends]` in its theme.toml. The host does everything: it talks to Steam (through Foyer's add-on there), sorts, words, keeps the tab, the cursor and what was typed, and knows what each key does. A theme draws, and hands every key to `key()` while `place` is set. Lists are `fresh` lists, as in `Backups`.

| Member | Note |
|---|---|
| `in property <bool> available: false;` | 1.60: the user wants it and this theme has it: draw the way to it |
| `in property <string> place;` | 1.60: where it is shown now: "" / "page" / "guide" (open) |
| `in property <string> state;` | 1.60: "ready" / "loading" / "off" / "closed" (Steam does not run) / "starting" / "missing" / "old" (Foyer's add-on in Steam) / "offline" / "signed-out" / "blocked" (open). Anything but "ready": there is no list, `state-text` says why and `state-action` what A does about it ("Start Steam"; "" = nothing) |
| `in property <string> state-text;` |  |
| `in property <string> state-action;` |  |
| `in property <Friend> me;` | 1.60: the user themself: `line` is how others see them |
| `in property <int> online;` | 1.60: so many friends are there now, and in words ("Online: 4"; "" while it is not known) |
| `in property <string> online-text;` |  |
| `in property <int> unread;` | 1.60: so many messages were not read, and so many people wait for an answer |
| `in property <int> requests;` |  |
| `in property <[string]> tabs;` | 1.60: the tabs: their words, a small number beside each ("" = none), and what they are: "friends" / "messages" / "requests" (open) |
| `in property <[string]> tab-notes;` |  |
| `in property <[string]> tab-kinds;` |  |
| `in property <int> tab;` |  |
| `in property <[Friend]> items;` | 1.60: the list of the tab in front, and the place in it of the one in front; -1 = none. The host keeps it |
| `in property <int> cursor: -1;` |  |
| `in property <int> columns: 1;` | 1.60: so many beside each other on the page (`[friends] columns`); in the guide it is always one |
| `in property <string> position-text;` | 1.60: "3 of 25" |
| `in property <string> empty-text;` | 1.60: why `items` is empty; "" when it is not |
| `in property <bool> chat-open: false;` | 1.60: a chat is open: draw it in place of the list, or beside it |
| `in property <Friend> chat;` |  |
| `in property <[ChatLine]> lines;` | 1.60: its messages, the oldest first; draw the newest at the bottom |
| `in property <string> chat-state;` | 1.60: "loading" / "ready" (open), what to write while there are none, and whether older ones can be had |
| `in property <string> chat-empty;` |  |
| `in property <bool> chat-more: false;` |  |
| `in property <string> chat-note;` | 1.60: a line at the foot of it: "Ann is typing", "Ann invites you to Portal 2"; may be empty |
| `in property <int> chat-scroll;` | 1.60: so many steps up from the newest message. The theme says with `chat-room` how many it has room for |
| `in property <string> draft;` | 1.60: what was typed and not sent; it stands in the field at the foot. With an empty one draw `write-text` there |
| `in property <string> write-text;` |  |
| `in property <[Hint]> hints;` | 1.60: what the keys do now |
| `callback key(string);` | 1.60: "up" / "down" / "left" / "right" / "lb" / "rb" / "activate" / "secondary" / "tertiary" / "start" / "back" (open) |
| `callback select(int);` | 1.60: the pointer: the cursor goes to this one of `items`; `act("open")` does what A does with it |
| `callback set-tab(int);` |  |
| `callback act(string);` | 1.60: "open" (what A does) / "back" / "refresh" (open) 1.63: "way:<n>": the pointer chose this one of `ask-rows` |
| `callback chat-room(int);` | 1.60: the chat can go up so many steps: how much of it does not fit, in steps of the theme's own choice |
| `in property <bool> asking: false;` | 1.63: the card about playing with a friend is open (X on a friend, or in their chat): draw it over the list or the chat, and go on handing every key to `key()`. What it held stays while it goes |
| `in property <string> ask-title;` | 1.63: "Play with Ann", and the game the user is in |
| `in property <string> ask-text;` |  |
| `in property <[Choice]> ask-rows;` | 1.63: one to three ways, each with what comes of it in `detail`. `id`: "invite" (they join from their own PC) / "stream" (they play along in the user's game, over the internet) / "unstream" (that ends) (open) |
| `in property <int> ask-cursor;` |  |

### `Updates`

1.64: the page "updates" of the route "home": one update for Foyer and all its parts, and what is new in it. It is there for a theme that lists "updates" in the `pages` of its theme.toml: "Updates" in the Settings leads to it then, and the single parts stand behind its row "Versions and repair". A theme without it keeps the Settings page "updates" (1.48, 1.62). The host looks, fetches, checks, puts in and words; it keeps the cursor and knows what each key does. A theme draws, scrolls the news, and hands every other key to `key()`.

| Member | Note |
|---|---|
| `in property <string> state;` | 1.64: "" (not looked at yet) / "looking" / "current" (nothing is newer) / "ready" (something is) / "working" (it is fetched or put in) / "restart" (it goes in when Foyer starts again) / "trouble" (open) |
| `in property <string> title;` | 1.64: how things stand, in a few large words: "Foyer 0.3.1 is ready", "Foyer is up to date" |
| `in property <[string]> lines;` | 1.64: one to three lines under it: "62 MB. Foyer restarts once at the end." |
| `in property <string> tone;` | 1.64: "good" / "warn" / "" (open) |
| `in property <float> progress: -1;` | 1.64: how far it is, 0..1; -1: nothing is fetched, or nobody knows |
| `in property <[UpdateRow]> rows;` | 1.64: what can be pressed: the buttons first, then the rest from the top |
| `in property <int> buttons;` | 1.64: so many of `rows` are buttons |
| `in property <int> cursor;` | 1.64: the place in `rows` of the one in front. The host keeps it, `select` moves it |
| `in property <string> news-title;` | 1.64: the heading of the news and a few words beside it: "What is new", "Foyer 0.3.1" |
| `in property <string> news-side;` |  |
| `in property <[UpdateNews]> news;` |  |
| `in property <string> news-empty;` | 1.64: what stands there while `news` is empty |
| `in property <bool> reading: false;` | 1.64: the user reads: up and down scroll the news (the theme does that, `key` is not asked), and no row is in front |
| `callback key(string);` | 1.64: "up" / "down" / "left" / "right" / "lb" / "rb" / "activate" / "back" (open) |
| `callback select(int);` | 1.64: the pointer stands on this one of `rows` |
| `callback press(int);` | 1.64: the pointer pressed this one of `rows` |

## Structs

### `Choice`

A generic list entry: picker rows, select options, variants, palettes, sort modes.

| Member | Note |
|---|---|
| `id: string` |  |
| `label: string` |  |
| `detail: string` |  |
| `icon: string` |  |
| `checked: bool` |  |
| `enabled: bool` | false = it cannot be chosen now, and the host refuses it. In the avatar editor such a choice says why in `detail`; `icon` is "lock" when it has yet to be earned. It can still be looked at (`figure`). There a true one with a `detail` can be chosen and would not show now (headphones under a hat): draw it as faint as the others, and take it when it is pressed |
| `mixed: bool` | 1.2: some but not all of a multi-pick's games have this value (a tri-state row) |
| `color: color` | 1.2: the colour of a user's tag, status or category; used when `has-color` |
| `has-color: bool` |  |
| `count: int` | 1.2: how many games; real only when `has-count` (false = not computed yet: draw an em dash) |
| `has-count: bool` |  |
| `shown: string` | 1.21: the text for the value column of a list row, worded by the host: the count when `has-count`, else `detail`, else an em dash when the list is a games list and the row is a real one (the "new" row has none), else "". A theme draws it as it is. |
| `group: string` | 1.21: what kind of target a choice of the controller layout picker is: "plain" (default, does nothing, a set, a layer, a menu, the button's own press) / "pad" (a place on the pad) / "mouse" / "key" / "chord"; "" in every other list |
| `slot: int` | 1.21: for "pad" the place on the pad 0..15 (a b x y lb rb lt rt up down left right ls rs back start), for "plain" the position among the plain choices; else -1 (-1 also where the host has none) |
| `figure: string` | 1.21: the id of the picture of the own figure with this choice tried ("try:<row-id>=<choice-id>"), for `Avatar.frame`; "" in every other list |

### `Badge`

A small status mark on a game: installed, favourite, running, new, completed, ProtonDB tier... `kind` and `key` are open: draw a known one your way, anything else as a generic pill. Core keys: not-installed, favourite, hidden, running, new, completed, achievements, update.

| Member | Note |
|---|---|
| `key: string` |  |
| `label: string` |  |
| `icon: string` |  |
| `kind: string` | "status" / "tier" / "count" / "flag" / "source" (open) |
| `tone: string` | "neutral" / "good" / "warn" / "bad" / "accent" (open) |
| `progress: float` | 0..1, or -1 when there is no progress |
| `value: string` | short display value, may be empty |
| `importance: int` | 1.2: sort order on a tile, higher first |
| `scope: string` | 1.2: "tile" / "page" / "both" ('' = both) |
| `color-token: string` | 1.2: the user-chosen colour token; wins over `tone` when set |
| `source: string` | 1.2: who made the badge: "app" / "user" / "extension" (open) |
| `description: string` | 1.2: a longer text for the game page |

### `Hint`

A button prompt shown in the context bar. `glyph` is one of: a b x y lb rb lt rt start select guide dpad dpad-v dpad-h stick l3 r3 key-<name>, or `lb+rb` (new in 1.1: one prompt for the shoulder pair, for example "Tab": draw the `lb` and the `rb` glyph side by side; a theme that declares 1.0 gets two hints, `lb` and `rb`, instead). The host follows the active input device. The list is ordered by importance (A and B first): a bar with too little room drops prompts from the end, whole.

| Member | Note |
|---|---|
| `glyph: string` |  |
| `label: string` |  |
| `enabled: bool` |  |
| `face: string` | 1.21: the letter to draw on an empty disc for a face button (a b x y) on the pad the player holds: the cross, circle, square or triangle of a Sony pad (also swapped), the letters of a Nintendo pad in its own places; "" for any other glyph. Worded by the host from `Input.pad-family`; a theme only draws it. |

### `Diagnostic`

One loader or validator message (also printed by `lco-theme check`).

| Member | Note |
|---|---|
| `level: string` | "error" / "warning" / "info" |
| `code: string` | stable code, for example "api-major-mismatch" (spec section 3.7) |
| `theme-id: string` |  |
| `file: string` | path inside the theme folder, may be empty |
| `line: int` |  |
| `column: int` |  |
| `message: string` |  |
| `line-text: string` | 1.22: the message as one line: the file, `:line` when it has one and a colon before the message; just the message with no file |

### `Field`

One piece of game metadata. Rust pre-formats everything; a theme only places it. Core field ids: playtime, last_played, disk_size, protondb_tier, hltb_main, hltb_plus, hltb_complete, achievements, controller_support, edition, genre, maturity_rating, developer, publisher, franchise, release_date, short_description, game_modes, features. Extension fields are "x.<extension-id>.<name>". Unknown ids go in a generic details list. 1.14: NXE fills a game's fields with real kinds too, and adds its own ids: players (number, live count on Steam), reviews (rating, percent in `num`), deck and anticheat (chip, the word in `raw`), metacritic (rating), runner, platform, store, categories, folder, modes, from (text). Its durations carry hours in `num`, disk_size bytes, last_played unix seconds.

| Member | Note |
|---|---|
| `key: string` |  |
| `label: string` |  |
| `kind: string` | "text" / "number" / "duration" / "size" / "date" / "tier" / "controller" / "edition" / "modes" / "list" / "rating" / "url" / "progress" / "chip" / "bool" (open) |
| `state: string` | "value" / "loading" / "unknown". Only "value" has real text. "unknown" is never a zero. |
| `text: string` | display text, already formatted for the locale ("38 h", "Gold", "12 Mar 2021") |
| `num: float` | numeric value for bars and sorting; meaningful only when state is "value" |
| `progress: float` | 0..1 for kind "progress", else -1 |
| `color: color` | accent for tiers and chips; has-color says whether the source gave one |
| `has-color: bool` |  |
| `icon: string` | icon name for Lco.icon() |
| `group: string` | "badges" / "stats" / "details" / "about" / "system" / "achievements" / "links" (open) |
| `order: int` |  |
| `source: string` | source id (an extension id or "lutris", "steam-local", "user") |
| `provenance: string` | "Steam, 2 days ago": where it came from and how fresh |
| `stale: bool` | true when the value comes from the cache while the source is unreachable or expired |
| `overridden: bool` | true when the user set this value in Properties |
| `url: string` | optional link target (opened through Actions, never by the theme) |
| `secondary: string` | small extra text next to the value ("12,400 reports") |
| `items: [string]` | 1.1: the elements of a "list" or "chip" field, for chips (text is the joined form) |
| `raw: string` | 1.1: the unformatted value ("gold", "2021-03-12", "38.5"), for choosing colours or icons. Empty when the state is not "value", and empty for the core fields that the host formats itself (duration, size, date, number). The ProtonDB tier ("gold") and the controller support ("full") carry it, and so does every extension field. |
| `as-of-s: int` | 1.1: unix seconds the value was read from its source, -1 when unknown. The host has already put the age ("2 days ago") into `provenance` when it pushed; a theme that wants its own wording can use this. |
| `rank: int` | 1.14: how much the field matters to a player, higher first; 0 = no rank (every field of a 1.13 host). A theme with room for only a few fields shows the highest; `order` still places a field within its group. NXE ranks the ones its own game page puts first (ProtonDB tier, players, reviews, time played, size) above the rest. |
| `verdict: string` | 1.17: how the value reads, for its colour: "" (plain) / "good" / "ok" / "bad" (open). The host judges it: a ProtonDB "Platinum" or a Deck "Verified" reads "good", "Gold" or "Playable" "ok", "Borked", "Unsupported" or an anti-cheat "Denied" "bad"; a theme only picks the colour. NXE fills it in every Field it gives; the console leaves it "" for now |
| `live: bool` | 1.17: the value is counted right now and changes while it is shown (the players on Steam): a theme may draw a live dot |
| `badge: string` | 1.21: the fact as the words of a small badge ("Gold", "Reviews Very positive"), or "" when the fact is not one a page shows as a badge (the ProtonDB tier, the reviews, the Deck verdict and the runner are). Upper case is the theme's look. |

### `MediaItem`

1.1: one more image of a game under an open role: box-back, disc, marquee, bezel, 3d-box, screenshot, ... Unknown roles are passed through as they are; draw what you know.

| Member | Note |
|---|---|
| `role: string` |  |
| `image: image` |  |
| `aspect: float` | width / height, 0 when unknown |
| `credit: string` |  |
| `has: bool` |  |

### `MediaSet`

Artwork and video for one game. A role the game does not have is an empty image with its has-* flag false; the theme chooses the fallback (the manifest media table lists a default order). `tile` is always set.

| Member | Note |
|---|---|
| `tile: image` | guaranteed non-empty: best available art, else a generated tile. 1.52: as `Game.tile` |
| `cover: image` | box art. 1.50: a square for a theme with `[covers] shape = "square"` |
| `logo: image` | transparent clear logo |
| `hero: image` | 16:9 background / fanart |
| `hero-blur: image` | small pre-blurred copy of the hero or cover made by Rust (Slint 1.19 has `backdrop-blur`, drawn by Skia and femtovg and not by the software renderer, and costly; the console prepares the blur in Rust) |
| `banner: image` |  |
| `icon: image` | square icon |
| `has-cover: bool` |  |
| `has-logo: bool` |  |
| `has-hero: bool` |  |
| `has-banner: bool` |  |
| `has-icon: bool` |  |
| `cover-aspect: float` | width / height of the cover as it really is (0.667 box, 1.0 square, 0 unknown) |
| `accent: color` | dominant colour of the art, for accent glow |
| `has-accent: bool` |  |
| `has-video: bool` | true when a trailer, micro-trailer or video snap exists for this game (see Video) |
| `credit: string` | "Art: SteamGridDB" and similar attribution line, may be empty |
| `extra: [MediaItem]` | 1.1: images under open roles (box-back, disc, marquee, bezel, ...) |
| `has-hero-blur: bool` | 1.1: hero-blur holds a real image (Rust made it from the hero, else the cover) |
| `tile-generated: bool` | 1.1: tile is the generated gradient, not the game's art |

### `Game`

A game as a row in a list. Small on purpose: details live in GameDetail.

| Member | Note |
|---|---|
| `key: string` | the stable console identity (spec section 7.2). Every callback takes this, never an index. |
| `name: string` |  |
| `sort-name: string` |  |
| `slug: string` |  |
| `runner: string` | runner id: wine, linux, steam, libretro, dolphin... (open) |
| `runner-label: string` |  |
| `platform: string` |  |
| `store: string` | where the game came from: lutris, steam, an extension id (open) |
| `state: string` | "ready" / "launching" / "running" / "stopping" / "installing" / "not-installed" / "unavailable" (open) |
| `installed: bool` |  |
| `running: bool` |  |
| `favourite: bool` |  |
| `hidden: bool` |  |
| `is-new: bool` |  |
| `playtime-s: int` | seconds played, -1 when the source does not know (a Steam game with no imported time); 0 is a real "never played" |
| `last-played-s: int` | unix seconds of the last start, -1 when never or unknown |
| `playtime-text: string` |  |
| `last-played-text: string` |  |
| `tile: image` | guaranteed non-empty. 1.52: the square cover of the game, in every theme; without one a square cut out of its cover or its icon |
| `cover: image` | 1.50: a square for a theme with `[covers] shape = "square"`, else upright |
| `icon: image` |  |
| `has-cover: bool` |  |
| `has-icon: bool` |  |
| `accent: color` |  |
| `has-accent: bool` |  |
| `badges: [Badge]` |  |
| `progress: float` | 0..1 while installing or for an achievement bar on a tile, else -1 |
| `subtitle: string` | one short line under the name ("Wine, 12 h played") |
| `tile-generated: bool` | 1.1: tile is the generated gradient, not the game's art (a theme may draw the name on it) |
| `second-line: string` | 1.21: the second line of a row: what starts the game ("Steam"); `subtitle` has the hours in it, or a word about a game that cannot be started |
| `hours-text: string` | 1.21: hours played for the end of a row ("9.5 h", "12 min", "0 h"); "" when `playtime-s` is below 0 |
| `last-text: string` | 1.21: when the game was played last ("Played yesterday"); "Last played —" where nobody knows |
| `played-line: string` | 1.21: the time played as a line of the collections page: `playtime-text`, else `hours-text` and " played", else "" |
| `playtime-part: float` | 1.21: this game's time against the longest time of one game, 0..1, for the bar of the profile page; -1 where either is not known |
| `playtime-share: float` | 1.21: this game's time against all time together, 0..1; -1 where either is not known |
| `playtime-share-text: string` | 1.21: `playtime-share` as words: "43 %", "< 1 %", and a dash while it is not known |
| `side-lines: string` | 1.22: the lines under its cover, each ended by a line break: how it is started (when it is known), the play time (when it has one) and when it was last played |

### `GameDetail`

Everything the selected-game view and Details need. 1.17: NXE fills `media` (hero and logo too, once they are unpacked) and `shots` of `Library.selected` as the console does; what a game's page shows beyond this is `GamePage`.

| Member | Note |
|---|---|
| `game: Game` |  |
| `media: MediaSet` |  |
| `description: string` | RESERVED and always empty: the short description is the field `short_description` in `fields`, which carries its state and provenance. Draw that field; do not read this. |
| `fields: [Field]` | every field, in display order; filter by group/kind |
| `screenshots: [image]` |  |
| `versions: [Choice]` | copies of this game from several stores (phase 8); empty for a single copy |
| `loading: bool` | true while the first metadata for this game is still being fetched |
| `shots: [MediaItem]` | 1.1: screenshots with aspect and credit (same images as `screenshots`) |
| `about: string` | 1.21: what the game is about: the text of the field "short_description" when it has a value, else "" |
| `about-label: string` | 1.21: the label of that field ("About" when it has none) |
| `size-text: string` | 1.21: the size on disk, the text of the field "disk_size" when it has a value, else "" |
| `source-text: string` | 1.21: the runner and the size worded as one line ("Wine, 12.4 GB"; either alone; "" with neither) |
| `side-lines: string` | 1.22: the lines under its cover as `Game.side-lines`, with `source-text` in place of how it is started |

### `Collection`

A way to view the library: a tab, a category, a playlist, favourites, hidden.

| Member | Note |
|---|---|
| `id: string` |  |
| `name: string` |  |
| `kind: string` | "all" / "recent" / "favourites" / "category" / "playlist" / "runner" / "hidden" / "search" / "running" / "group" (open). "runner" is only for grouping and pickers, never a tab. |
| `count: int` |  |
| `covers: [image]` | up to 4 covers for a stacked cover |
| `icon: string` |  |
| `can-rename: bool` |  |
| `can-delete: bool` |  |
| `active: bool` |  |
| `pinned: bool` | 1.2: shown on the tab strip |
| `builtin: bool` | 1.2: shipped by the app: All, Favourites, Recent, Hidden |
| `smart: bool` | 1.2: a smart playlist (rules) |
| `summary: string` | 1.2: one line about a playlist's rule |
| `color-token: string` | 1.2: the user-chosen colour token |
| `has-count: bool` | 1.2: false = `count` is not computed yet |
| `enabled: bool` | 1.21: false = the list is not to be opened (a list of hidden games with none in it); a Hub row is true |
| `count-text: string` | 1.21: how many games, as words: "—" while `has-count` is false, "1 game", "N games" |
| `kind-text: string` | 1.21: what kind of list it is, as words: "Smart playlist", "Built in" or "Collection" |
| `side-text: string` | 1.22: the text beside the list of collections: `kind-text`, `count-text` on the next line and `summary` after an empty line when it has one |

### `Section`

A shelf of games: Home rows, grouped views, Discovery shelves, playlists on Home.

| Member | Note |
|---|---|
| `id: string` |  |
| `title: string` |  |
| `subtitle: string` |  |
| `kind: string` | "recent" / "favourites" / "running" / "new" / "playlist" / "group" / "discovery" (open) |
| `games: [Game]` |  |
| `count: int` |  |
| `more: bool` | true when the shelf holds more games than it lists |
| `collapsed: bool` | 1.2: a grouped view's section is collapsed: `count` stays, `games` is empty |
| `color-token: string` |  |
| `icon: string` |  |
| `field: string` | 1.2: the registry field and value this section groups by |
| `value: string` |  |
| `count-text: string` | 1.21: `count` as words: "1 game", "N games" |

### `FacetValue`

| Member | Note |
|---|---|
| `value: string` |  |
| `label: string` |  |
| `count: int` |  |
| `active: bool` |  |
| `state: string` | 1.2: "" (follows `active`) / "off" / "include" / "exclude". Rust sets both `state` and `active`; "exclude" has active = false |
| `color: color` |  |
| `has-color: bool` |  |
| `unknown: bool` | 1.2: the Unknown row (last row of a facet, value ""); Library.cycle-facet(field, "") toggles it |
| `has-count: bool` | 1.2: false = the count is not computed yet: draw an em dash, never "no games" |
| `shown-label: string` | 1.22: its label, or "Unknown" for the games that have no value |
| `count-text: string` | 1.22: its count as a bare number, or an em dash while it is not known |

### `Facet`

One filterable property for a filter panel: runner, genre, tag, completion status...

| Member | Note |
|---|---|
| `field: string` |  |
| `label: string` |  |
| `kind: string` |  |
| `values: [FacetValue]` |  |
| `ranged: bool` | 1.1: true for number, duration, date and rating facets: edit a range with Library.set-range instead of toggling values |
| `min: float` |  |
| `max: float` |  |
| `step: float` |  |
| `cur-min: float` |  |
| `cur-max: float` |  |
| `mode: string` | 1.2: "" / "any" / "all" for a set facet (Library.set-facet-mode) |
| `group: string` |  |
| `searchable: bool` |  |
| `icon: string` |  |
| `chosen-count: int` | 1.21: how many of its values are chosen (include or exclude); 0 for a ranged facet |
| `chosen-text: string` | 1.22: what is chosen as a word: "from to to" with an en dash for a range that is narrowed, "N chosen" for a list, "" for neither |
| `from-text: string` | 1.22: `cur-min` and `cur-max` rounded, as words |
| `to-text: string` |  |
| `min-down: float` | 1.22: where the lower end of a range goes after one step down and up, and the upper end likewise (a step is `step`, or 1 with none; kept inside the range) |
| `min-up: float` |  |
| `max-down: float` |  |
| `max-up: float` |  |

### `LibraryRow`

1.21: one row of the games list: heading = the name row of group `group`; otherwise the game `at` of `Library.groups[group].games`, or of `Library.games` when group is -1

| Member | Note |
|---|---|
| `heading: bool` |  |
| `group: int` |  |
| `at: int` |  |

### `FilterChip`

An active filter shown as a removable chip.

| Member | Note |
|---|---|
| `id: string` |  |
| `label: string` |  |
| `removable: bool` |  |
| `field: string` | 1.2: the registry field this chip filters |
| `negated: bool` |  |

### `ActionItem`

A thing the user can do. Core and extension actions arrive in the same list, ordered. Core ids (not every host offers every one): game.play game.stop game.cancel-launch game.favourite game.hide game.unhide game.categories game.remove-from-category game.tags game.status game.properties game.details nav.home nav.library nav.categories nav.hidden nav.settings nav.power nav.playing nav.search nav.themes nav.extensions app.exit power.sleep power.restart power.shutdown power.logout. Extension ids: "<extension-id>/<action-id>". 1.9: the guide over a running game adds nav.resume (Return to game) and nav.quit-game (Quit game), which come first on the user's tab while a game runs (in the console too), and nav.controller-order (Controller order), nav.controller-settings (Controller settings) and nav.layout (Controller layout), the rows of the Controllers tab (in game in the overlay, always in the console; nav.controllers is gone). 1.27: the Controllers tab is gone and so are those three rows in the guide (their ids still work with `Actions.invoke`): one row nav.controllers ("Controllers") stands on the player's tab after the profile and opens the Controller order page. The NXE host also has game.more, game.menu, game.steamgrid, game.saves, game.modes (Graphics modes, the host's own page of the 1.13 `Modes`; only for a game whose settings it knows), game.controllers, game.start-with (1.59: which way a Steam game starts that has more than one; its rows come as the menu of `Actions.menu`), game.online, nav.profile, nav.figures and power.quit (the console's own exit, flagged `quit`). `pause.resume` and `pause.quit` are legacy: no host offers them since the guide went over the game. The ids are opaque to a theme. Draw every action the host lists, in the host's order, and call `Actions.invoke` with its id: never match an id to decide what a row is, where it goes or whether to leave it out (an older theme cannot know an id a newer host adds). Read the flags and the `group` instead: `danger`, `checked`, `enabled`, `quit`. The host answers `Actions.invoke` itself, also for the ids a theme does not know.

| Member | Note |
|---|---|
| `id: string` |  |
| `label: string` |  |
| `icon: string` |  |
| `group: string` | "primary" / "game" / "library" / "category" / "main" / "power" / "extension" (open); 1.2 adds "organize" and "undo". 1.21: `Actions.game` has exactly one "primary" action (Play, or Back to the game), and it is the first; no other action of that list has the group. A theme that sets it apart (an Options plate, a Play button) reads the group, not the index. 1.35 adds "hot": a hot setting of the guide (see `level` and `GuideMenu`). 1.39 adds "menu": a row of the guide, or of a game's menu, that only opens a small menu (`has-submenu` is true; see `GuideMenu.menu-id`). 1.52 adds "toggle": a setting that A switches on and off where the row stands. `checked` says that it is on and `hint` says it in words ("Shown", "Hidden"), so draw the words in the row; it has no steps. `enabled` false: it cannot be switched, and `hint` says why. |
| `enabled: bool` | 1.21: `Actions.invoke` of a disabled action does nothing (in `Actions.game`, in every host): a theme need not test this |
| `danger: bool` |  |
| `checked: bool` | shown as a check mark (Favourite is on). 1.39: on a "hot" row of `GuideMenu.menu-items` it says that the setting is switched off now (the volume is muted): no check mark, but the prompt of A says "Unmute" instead of "Mute" |
| `has-submenu: bool` |  |
| `hint: string` | secondary text ("Gold", "3 categories") |
| `glyph: string` | the glyph of a button that triggers it directly (a b x y start select), may be empty |
| `quit: bool` | 1.9: true for the one action that ends the console itself ("Quit": `power.quit` in NXE, `app.exit` in the console). A theme over a running game (`Lco.overlay`) leaves such a row out: the game is quit there, not the console. Read this flag, never the id: the id differs from host to host. |
| `level: float` | 1.35: for a row of the group "hot" only (a hot setting: a value that is changed where the row stands): how far it is, 0..1, for a meter in the row. `hint` says the same in words ("65 %", "Muted": then `level` is 0). Left and right on the row call `GuideMenu.nudge` (one step down or up). A does something only when `glyph` is "a" (`Actions.invoke(id, "")` switches the setting off and on: the volume is muted); `enabled` false: it cannot be changed now, draw it dim. 0 for every other row. |
| `sign: string` | 1.53: of a row of the guide (`GuideMenu.player`, `system`, `controllers` and `share`): the sign that stands before it, one word the theme draws as its own picture; also for the places of the app, whose `icon` is blank there. The words of `ChannelItem.sign` where both have one: home, library, profile, settings, extensions, pad, themes, search, music, sound (a volume), sleep, restart, exit (leave the console), and here also: play (back to the game that runs, or play it), stop (quit that game), info (its page), quick (Quick launch), off (shut the computer down), logout, download, screenshot, clip, overlay (a frame rate overlay), brightness (open: draw nothing for a word you do not know). "" for a row that has none, and for an action outside the guide. 1.54: the rows of `Actions.power` say theirs too |

### `DialogSpec`

A modal question or message. Rust owns the flow (Stop asks first, Cancel is the default). The host owns the buttons and their order: the theme draws them in the order given and reports only the index of the pressed one (`Dialog.respond`). It never decides which index means Yes. The order differs between hosts: the console puts Cancel first (`["Cancel", "Stop"]`, default 0, danger 1); NXE puts the action first (`["Stop", "Cancel"]`, default 1, danger 0). Take the bar from `default-index`, the red button from `danger-index` and B from `cancel-index`.

| Member | Note |
|---|---|
| `id: string` | opaque: it tells the host which question this is and is not for a theme to branch on. A theme may compare it to "" or to the id it saw before, to know that the spec was replaced in place (see `progress`), and for nothing else. 1.9: the ids in use today are the console's exit, stop, power, keep-theme, unsaved and NXE's stop, power, saves, coll-delete, launch-save, launch-leave, layout-reset, avatar, avatar-forget, steam-eula and steam-shaders. 1.59 adds steam-start. 1.10: a question about one thing (the console's and NXE's stop) fills `subject-name` and the fields after it; a theme never branches on `id` for that. |
| `kind: string` | "confirm" / "info" / "error" / "progress" (open) |
| `title: string` |  |
| `body: string` | may be long (1.9: a Steam licence text comes to 30000 characters): a theme scrolls or cuts it, and the buttons stay in view |
| `buttons: [string]` | two or three buttons, as the host ordered them (1.9: "progress" may have buttons too) |
| `default-index: int` | the button the bar starts on |
| `danger-index: int` | index of the destructive button, -1 for none |
| `cancel-index: int` | index that B selects. An index outside the buttons means B does nothing; the base theme still lets B close a one-button dialog that is not a progress dialog. 1.9: a progress dialog may have buttons (the Steam shader dialog has Skip and Cancel launch; its cancel-index is outside them, so B does nothing) |
| `progress: float` | 0..1 for kind "progress", else -1. 1.9: -1 on a progress dialog means the amount is not known: draw a busy bar. The host may replace the spec in place about every 300 ms with the same `id`, `kind`, `title` and number of buttons and a new `body` or `progress`: keep the cursor on its button then, and do not play the open animation again. |
| `subject-name: string` | 1.10: what the question is about when it is about one thing (the game to stop): its name, "" when it is about none. Self-contained: it is not a key and names nothing in Library |
| `subject-picture: image` | 1.10: its picture when the host has one at hand (the console: the game's cover once decoded; NXE: its own tile when that is not a generated one, else Steam's cached cover); draw it only when `subject-has-picture`, else `subject-initial`. Since 1.49 a theme with files of its own gets the icon of the program when the question is about an app (`subject-kind` "app"). |
| `subject-has-picture: bool` | 1.10: true when `subject-picture` holds a picture to draw |
| `subject-initial: string` | 1.10: the capital letter to draw in place of a picture: set when there is a name and no picture, else "" |
| `subject-kind: string` | 1.15: what the subject is: "game" (a game of the library, or one Steam runs) / "app" (an app of the Apps channel, such as YouTube) / "" when the question is about no one thing (open: treat an unknown word as "game"). The host words `title`, `body` and `buttons` for it already ("Close YouTube?", "Close"); read it only to word a title of the theme's own, as NXE does for its short "Stop the game?" / "Close the app?" over the panel. |
| `confirm: bool` | 1.21: true for a short two-button yes/no question about one thing (the stop question, the power question): a theme may draw it as a compact panel. The answers stay as they are: `Dialog.respond` and `Dialog.cancel`. |
| `progress-text: string` | 1.21: `progress` as a percent ("42%"); "" while `progress` is below 0 |
| `choices: [Choice]` | 1.59: the answers of a question that is not about yes or no but about which of several things it shall be: Steam asks which way to start a game that has more than one, a regular and a VR start for instance. Empty for every other question. A choice is the button with the same index in `buttons`; the button after the last choice cancels. A theme that draws the choices, as tiles or as rows, leaves out the `buttons` and the `body` and answers with `Dialog.respond(index)`, or with `Dialog.cancel()`; one that does not know them has the buttons. Of a choice it reads `label` ("Play in VR"), `detail` (a short note that sets it apart, "OpenXR"; "" for none) and `icon`, its sign for `Lco.icon`: "gamepad" (play it), "vr", "shield" (a safe mode), "users" (with others), "sliders" (a tool that sets something up), "edit" (an editor), "globe" (a server), "speed" (a benchmark), "book" (something to read). `default-index` is where the bar starts |
| `choices-short: bool` | 1.59: the choices are few (four at most) and their words short (two short lines at most): they fit on large tiles side by side. When it is false a list has the room they need |
| `tick-text: string` | 1.59: the words of a box to tick that goes with the answer ("Always use this option"); "" when the question has none |
| `tick-note: string` | 1.59: a line under those words ("You can change it later in the game's options"); may be "" |
| `ticked: bool` | 1.59: the box is ticked. The host keeps it: `Dialog.tick(true)` ticks it and the spec comes back with the new state. It counts for the choice that is made with it, never by itself |

### `ToastItem`

| Member | Note |
|---|---|
| `id: string` |  |
| `text: string` |  |
| `icon: string` |  |
| `kind: string` | "info" / "ok" / "warn" / "error" / "busy" / "music" (the song of the music player) / 1.43: "pad" (a controller connected or disconnected; a theme may show a controller's sign) / 1.49, only for a theme with `[notices]` in its theme.toml: "download" (one that ended well), "capture" (a screenshot or a clip was saved), "award" (something the user earned) / 1.60: "message" (somebody wrote, calls or invites), "friend" (a friend is there or plays, or somebody asks to be one), "steam" (what else Steam has to say). Open: draw one it does not know as "info" |
| `ms: int` | remaining display time in ms; 0 = until dismissed |
| `progress: float` | 0..1 progress of a background job, else -1 |
| `action-label: string` | label of an inline action ("Undo", "Open"), empty for none. A theme that draws the label also puts a pointer area on the pill that calls `Toasts.activate(id)` (spec 6.6); a toast takes no key, so the pad's way to the same Undo is the last row of the context menu |
| `shown: string` | 1.21: the text to draw: `text`, and for a job with `progress` >= 0 two spaces and the percent ("Copying  42%"), worded by the host |
| `serial: int` | 1.21: rises with every toast the host shows (also a repeat of the same text), so that a theme may start its come-in again when it changes; 0 before the first one |
| `pinned: bool` | 1.21: true for a toast that stands in the place of a notice at the top of the screen; a theme that stacks toasts lifts the others clear of it |
| `head: string` | 1.49: a short line over the text: what it is about ("Download", "Blue Harbor"); "" = none |
| `picture: image` | 1.49: a picture of what it is about (the game, the capture, the thing earned); real only when `has-picture` |
| `has-picture: bool` |  |
| `when-text: string` | 1.49: when it came, in the host's words ("Just now", "5 min ago", "Yesterday 21:04"); only in `Toasts.history`, "" in `Toasts.items` |
| `action: string` | 1.49: what a press on it opens, for `Actions.invoke(action, key)`; "" = nothing. Only in `Toasts.history` |
| `key: string` |  |
| `battery-bars: int` | 1.49: a notice about a controller whose battery is known: the bars of a battery sign, 0 (nearly empty) to 3 (full); -1 = draw no charge. The words stand in `text`; only for a theme with `[notices]` |
| `charging: bool` | 1.49: and it is being charged |

### `Pair`

1.2: one key and value of a "pairs" form row (an environment variable). Rust replaces a row's pairs in place, so address a pair by `id`.

| Member | Note |
|---|---|
| `id: string` |  |
| `key: string` |  |
| `value: string` |  |
| `secret: bool` |  |
| `secret-set: bool` |  |
| `error: string` |  |
| `inherited: bool` |  |
| `source: string` | "system" / "runner" / "default" / "" |
| `shown: string` | 1.21: what to draw for the value: the value, or four bullets for a secret pair |
| `note: string` | 1.21: where an inherited pair comes from ("From the runner's settings", "From the global launch options", else `source`); "" for the game's own |
| `line: string` | 1.22: the pair as lines: `key`, `shown` on the next line and, for an inherited pair, `note` on a third |

### `FormRow`

One row of a form. `kind` decides the editor; the theme draws all kinds, unknown kinds as "readonly". Kinds: section (heading) | info (text) | readonly | toggle | choice (one of `choices`) | multichoice | number (stepper) | slider | text | secret | path | color | button | link (opens route `route`). Editing flows: toggle, choice and number rows change directly through the Forms callbacks; text, secret, path and color rows call Forms.activate(), and Rust opens the TextEntry layer.

| Member | Note |
|---|---|
| `id: string` |  |
| `kind: string` | "section" / "info" / "readonly" / "toggle" / "choice" / "number" / "slider" / "text" / "secret" / "path" / "color" / "link" / "button" / "multichoice" (open). The kinds Lutris options need (mapping, lists, searchable choice, hooks, extra apps) arrive with Properties in phase 4; until then a theme draws an unknown kind as a read-only row. |
| `label: string` |  |
| `help: string` |  |
| `text: string` | display value of text, choice, number, path, color rows ("DP-2", "1.5x") |
| `num: float` |  |
| `flag: bool` |  |
| `choices: [Choice]` |  |
| `selected: int` | index into `choices` for kind "choice", else -1 |
| `placeholder: string` |  |
| `min: float` |  |
| `max: float` |  |
| `step: float` |  |
| `unit: string` |  |
| `enabled: bool` | false = greyed out |
| `visible: bool` | false = hidden by a visible_if rule (Rust already removes these; kept for live preview) |
| `dirty: bool` | the value differs from the saved one |
| `error: string` | validation message, empty when fine |
| `secret-set: bool` | for kind "secret": whether a value is stored. The value itself is never sent to a theme. |
| `route: string` | for kind "link": the route to open |
| `badge: string` | short tag next to the label ("restart needed", "experimental") |
| `danger: bool` |  |
| `inherited: bool` | 1.2: the value comes from the runner, system or default level and is not set for this game |
| `inherited-from: string` | 1.2: "runner" / "system" / "default" / "" |
| `default-text: string` |  |
| `pairs: [Pair]` | 1.2: rows of kind "pairs" (environment variables, overrides). Replaced in place by Rust, so a Pair has an id |
| `unset: bool` | 1.2: true = the value is unknown (an Organize row nobody has set). Draw an em dash and no control position: never a toggle off, a rating of 0 or a slider at its minimum, which are real values the user chose. The default false means "known", so a 1.1 theme is not affected. X clears a set value back to unset. |
| `glyph: string` | 1.14: the pad button or stick the row is about, for a glyph before the label; "" for none. A button: "a" / "b" / "x" / "y" / "lb" / "rb" / "lt" / "rt" / "start" / "back" / "ls" / "rs" / "dpad" (the four directions share it). "pad": a stick or the whole pad; "motion": the gyro (open). NXE fills it on the pages of a controller layout (page ids layout, buttons, dpad, triggers, sticks, gyro) so that a theme never reads a meaning out of `id`. |
| `shown: string` | 1.21: the value as a line of text, worded by the host: a dash when `unset`, On or Off, bullets or "Not set" for a secret, the label of the chosen choice, "None" or the count for pairs, the number rounded to two places with `unit` after it (when `text` is empty), else `text` (1.49, for a theme of its own: of a path of more than 44 letters its end, "…/Blue Harbor/game.exe") |
| `note: string` | 1.21: the badge, else where an inherited value comes from ("From the runner's settings", "From the global launch options", "Default"); "" for the row's own value |
| `has-value: bool` | 1.21: the row has a value to show (false for section, button, link, info) |
| `side-text: string` | 1.21: the words for the help column: for an info row its label, text and help, else `help` |
| `can-reset: bool` | 1.21: X may put the row back to what it inherits (enabled, not inherited, not unset, a kind with a value, not readonly or pairs; never a setting of an extension, which inherits nothing) |
| `opens: string` | 1.21: what A does: "choices" = open the row's own list (pairs, or a choice with choices) / "picker" = call `Forms.activate` (the same rows on the organize page) / "" = by kind / "rows" = call `Forms.activate` and another list of rows takes this one's place (a virtual menu of the controller layout opened or left: the cursor starts on its first row) / "preview" = show the row's `choices` as a ring (`Form.ring`), no host call / "page" (1.62) = the row stands for a page of the settings (an "info" row whose value sums that page up): call `Forms.press`, and the page opens on top; B comes back to the row |
| `gear: bool` | 1.21: the row has a gear menu (a controller layout row whose value can be taken back): X and a right click open it, and `actions` lists it |
| `actions: [Choice]` | 1.21: the entries of the gear menu in order, worded by the host: `id` is what to pass to `Forms.activate`, `label` is what to draw. Empty when `gear` is false |
| `picker: bool` | 1.21: A opens the pad and keyboard picker (a controller layout row for what a button or a menu slice presses): the `choices` carry `group` and `slot` |
| `together: bool` | 1.21: the picker's row can hold several keys at once (a pad button's row; a menu slice's key row is one key) |
| `own: string` | 1.21: the row's own button as a choice id ("pad:a"; it stands among the plain choices and is not a place on the pad); "" for none |
| `plain-count: int` | 1.21: how many of the `choices` are plain (group "plain"); they stand first |
| `pad-mask: int` | 1.21: one bit for each pad place that can be picked: bit `slot` of the choices of group "pad" |
| `plain-at: int` | 1.21: the position among the plain choices of the one that is the row's value (`selected`), -1 when the value is not a plain choice |
| `swatch: bool` | 1.21: its choices are colours: a tile of it shows a brush (a row of the avatar form) |
| `camera: string` | 1.21: "near" when the figure is shown close while its choices are shown (a row of the avatar form that is a part of the face); "" for none |
| `head-text: string` | 1.22: the head of the row's panel: `label` alone for an "info" row, else `label`, a colon and `shown` (when it shows something) |
| `pad-model: string` | 1.44: the controller the row is about, for a picture of it (the words of `GuideRow.model`): a player's row of the controller layouts names the one that player has; "" = none |
| `pad-lit: int` | 1.44: the parts of the controller the row is about, for a theme that lights them in its picture: a bit each, as `PadTest.buttons` (a=0 b=1 x=2 y=3 lb=4 rb=5 start=6 select=7 up=8 down=9 left=10 right=11, left stick=12, right stick=13, guide=14), and left trigger=15, right trigger=16; 0 = none |

### `Form`

A whole form: one page of settings, one game's properties, one extension's settings.

| Member | Note |
|---|---|
| `id: string` | "settings" / "properties:<game-key>" / "ext:<extension-id>" / "theme:<theme-id>" (open). 1.9: also "properties:layout:<key>" (NXE: a game's controller layout, route `properties` with the params `layout:<key>`). Match the start of the id, never the whole of it. |
| `title: string` |  |
| `subtitle: string` |  |
| `pages: [string]` | page names, shown as tabs or a side list; `rows` holds only the current page |
| `page: int` |  |
| `rows: [FormRow]` |  |
| `dirty: bool` |  |
| `can-save: bool` |  |
| `can-revert: bool` |  |
| `errors: int` | number of rows with an error |
| `footer: string` | footnote text, for example the path of the config file |
| `page-icons: [string]` | one icon name per page ('' for none). 1.2, the Properties form: Rust sets the entry of a page that holds dirty rows to "dirty", and a theme draws a dot on that page's tab (spec 6.2) |
| `save-label: string` |  |
| `page-ids: [string]` | 1.2: parallel to `pages`: launch/runner/system/advanced/organize. 1.7: "dlss" (a Wine game's DLSS, before organize). Rust owns the current page id and recomputes `page`. An open vocabulary: use the id for the page's icon or heading if the theme knows it, and draw an id it does not know like any other page. Which ids come depends on the host. 1.9, NXE: a game's launch options use launch, wine (Wine games) or runner (other runners), env, `sys:<Group>` (one page for each larger group of system options), dlss and misc (one page of section rows for the smaller groups); a controller layout uses layout, buttons, dpad, triggers, sticks and gyro; Settings uses the ids of its own pages (profile, sound, saves ...). The console uses launch, runner, system, advanced, dlss and organize. 1.12: "presentmon" (PresentMon: frame limit, sync, overlay, recording; after "dlss", before "misc"). NXE only, listed for every game that has the Environment page; when PresentMon for Linux is not installed the page shows a "not installed" row, and the feature word "presentmon" (`Lco.has`) tells whether it is installed. 1.14, NXE: the controller settings are pages of Settings that no list names (a button opens each, B goes back): pads (the connected controllers), pads-adv (advanced), pads-chords (button chords), pad-detail (one controller), pad-test (Test Device Inputs: draw `PadTest` while `PadTest.active`) and pad-calib (calibration). `Forms.facts` holds their facts. 1.25, NXE: Settings has a "captures" page (background recording, how long to keep, quality, sound) with the sign "screenshot". 1.48, NXE: Settings has an "updates" page (the console's own versions) with the sign "restart". Its rows and their labels follow what happens while the page is open: look for a newer version, download it, stop, restart, go back, and a switch for the daily look. `Forms.facts` holds the version that runs, the newest one and the last look. |
| `brief: string` | 1.21: the words that stand beside the page list: the default text of the first row, "" when there is none |
| `page-glyphs: [string]` | 1.21: parallel to `page-ids`: the sign before each page of Settings, one word of an open vocabulary (profile, themes, sound, tip-files, launch, overlay, info, home, game-page, play-last, motion, startup, music, game-music, stream, restart, category, sources, hidden, add, cloud, pad); "" for a page with none. Empty (no entries) in every other form and in the Hub: a theme that draws signs before pages draws them only when an entry is not "" |
| `note: string` | 1.21: the note of a controller layout page that shows a layout that is not the person's own, worded by the host: the badge of the first row that is not a heading, and on a game's layout ("properties:layout:...") ". Turn on Own layout to change it."; "" when that row is the person's own (and in every other form). A theme says it once instead of on every row |
| `ring: [string]` | 1.21: the labels of the choices of the row "vm:preview" (the preview of a virtual menu, a ring of 2 to 12 slices), for a ring view; empty when the page has none |
| `style: string` | 1.21: how the form is drawn: "layout" = the controller layout (Settings when its first page is `controllers-layout`, and every "properties:layout:<key>" form), "properties" = like a game's launch options ("properties:global", the global launch options shown by Settings), "" = the generic form. A field of the form so that it changes in the same frame as `Forms.current` |
| `direct: bool` | 1.21: the form was opened on a page of its own (the guide's Controller layout, Gyro settings of the calibration, any page of Settings the console opens with route params, but not a form of the route `properties`): B on its top level leaves the route with `Nav.back()` instead of going up a page |
| `nested: bool` | 1.21: the page list is a list of groups whose pages open as children (Settings: the first entry of `page-icons` is "child") |
| `setting-count: int` | 1.21: how many rows of the current page are not info, readonly or section rows |
| `button-count: int` | 1.21: how many rows of the current page are button rows |
| `up: string` | 1.21: the id of the row that B activates to go up one level inside the form ("vm:back" while a virtual menu of the controller layout is open); "" when there is none |
| `level: string` | 1.21: how deep into the form the person is, kept by the host: "pages" (the list of pages), "rows" (the rows of the open page), "choices" (the choices of the row `sub-row`) or "pairs" (the pairs of the row `sub-row`). A form drawn as a controller layout, and a form with one page, is never "pages"; a layout form says "" |
| `sub-row: int` | 1.21: the index into `rows` of the row whose choices or pairs are shown (`level` "choices" or "pairs"); -1 on the other levels |
| `own-back: bool` | 1.21: B goes up one level inside the form (`Forms.back()`) instead of leaving the route |
| `pad-model: string` | 1.44: the controller to draw beside a form that is a controller layout (the words of `GuideRow.model`): the one the layout is for, else the one in use, "xbox" when none is connected; "" for every other form |

### `Preset`

1.2: a saved filter in the Presets section of the filter panel.

| Member | Note |
|---|---|
| `id: string` |  |
| `name: string` |  |
| `summary: string` |  |
| `count: int` |  |
| `has-count: bool` |  |
| `builtin: bool` | always false in phase 4 (no preset ships with the app); a theme may ignore it |
| `active: bool` |  |
| `count-text: string` | 1.22: `count` as a bare number, or an em dash while it is not known |

### `ManagedItem`

1.2: one row of the tag, status or custom-field manager (Manage).

| Member | Note |
|---|---|
| `id: string` |  |
| `label: string` |  |
| `detail: string` |  |
| `count: int` |  |
| `has-count: bool` |  |
| `color-token: string` |  |
| `builtin: bool` |  |
| `can-rename: bool` |  |
| `can-delete: bool` |  |
| `can-move: bool` |  |
| `flag: bool` |  |
| `flag-label: string` |  |
| `summary: string` |  |
| `error: string` |  |
| `count-text: string` | 1.21: `count` as words: "—" while `has-count` is false, "1 game", "N games" |
| `flag-text: string` | 1.21: the flag as a line: `flag-label`, a colon and "On" or "Off"; "" when there is no `flag-label` |
| `side-text: string` | 1.22: the text beside the list: `count-text`, then `detail`, `flag-text` and (after an empty line) `summary`, each on its own line when it is there; "" for a row with no id |

### `RuleNode`

1.2: one node of the rule editor's tree (Rules.nodes, in tree order).

| Member | Note |
|---|---|
| `id: string` |  |
| `depth: int` |  |
| `kind: string` | "group" / "leaf" |
| `mode: string` | "all" / "any" / "none" |
| `field: string` |  |
| `field-label: string` |  |
| `op: string` |  |
| `op-label: string` |  |
| `value-kind: string` | "text" / "number" / "date" / "bool" / "enum" / "tag" / "status" / "category" / "range" / "duration" / "list" / "days" / "none" |
| `value-text: string` | DISPLAY ONLY, formatted by Rust in the app's display locale (phase 4: English, `.` as the decimal mark); a theme never parses it or sends it back |
| `value-num: float` | the single number, if any. List, range and age values are shown as text; a value is edited only through Rules.edit-value |
| `error: string` | blocks Save |
| `missing: bool` | the field, tag, status or category no longer exists: greyed, does not block |
| `warning: string` | wrong operator or value shape for the type: the node never matches |
| `hint: string` | the text on a `none` group and the "unknown values" hint |
| `mode-text: string` | 1.22: the mode as words: "All of these", "Any of these" or "None of these" |
| `next-mode: string` | 1.22: the mode A on a group sets: "all", then "any", then "none", then "all" again |
| `line: string` | 1.22: the row's words: `mode-text` for a group, else `field-label`, a space and `op-label` |

### `OskKey`

| Member | Note |
|---|---|
| `label: string` |  |
| `action: string` | what to pass to TextEntry.press(): "char:a", "shift", "backspace", "space", "clear", "done", "symbols", "alpha", "left", "right", "enter", "lang" |
| `wide: int` | width in key units (1 = normal) |
| `kind: string` | "char" / "shift" / "backspace" / "space" / "clear" / "done" / "symbols" / "move" / "other" |
| `enabled: bool` |  |
| `active: bool` | true for the shift key while shift is on, or caps |

### `OskRow`

| Member | Note |
|---|---|
| `keys: [OskKey]` |  |

### `NavRoot`

A top-level destination the theme may present as an applet row, tabs or blades.

| Member | Note |
|---|---|
| `id: string` |  |
| `label: string` |  |
| `route: string` |  |
| `params: string` |  |
| `icon: string` |  |
| `badge: string` | small count or text ("3"), may be empty |
| `enabled: bool` |  |
| `active: bool` |  |
| `count: int` | 1.2: a count next to the root (the Hidden games), real only when `has-count` |
| `has-count: bool` |  |

### `ThemeInfo`

| Member | Note |
|---|---|
| `id: string` |  |
| `name: string` |  |
| `author: string` |  |
| `version: string` |  |
| `summary: string` |  |
| `license: string` |  |
| `preview: image` | preview.png of the theme, may be empty |
| `has-preview: bool` |  |
| `status: string` | "ok" / "warnings" / "error" (the console sends these three; "incompatible" and "disabled" are reserved) |
| `problems: int` | the number printed after the status: errors when status is "error", warnings when it is "warnings", else 0 |
| `user: bool` | installed by the user (not shipped with the app) |
| `active: bool` |  |
| `extends: string` | parent theme id, empty for none |
| `variants: [Choice]` |  |
| `palettes: [Choice]` |  |
| `has-params: bool` | 1.49: this is the theme in front and it declares parameters of its own: `Themes.open-params` opens them. (Before 1.49 false for every theme but NXE.) |

### `PermissionItem`

| Member | Note |
|---|---|
| `id: string` |  |
| `label: string` |  |
| `detail: string` |  |
| `level: string` | "low" / "medium" / "high" |
| `granted: bool` |  |

### `ExtensionInfo`

| Member | Note |
|---|---|
| `id: string` |  |
| `name: string` |  |
| `version: string` |  |
| `author: string` |  |
| `summary: string` |  |
| `kinds: [string]` | "library" / "metadata" / "actions" / "achievements" / "panels" / "events" (open) |
| `state: string` | "running" / "idle" / "disabled" / "crashed" / "needs-consent" / "error" / "incompatible" |
| `enabled: bool` |  |
| `bundled: bool` |  |
| `error: string` | the last error, empty when none |
| `permissions: [PermissionItem]` |  |
| `has-settings: bool` |  |
| `attention: string` | "needs keys" and similar summary of missing settings, may be empty |
| `state-text: string` | 1.21: what `state` is called ("Running", "On", "Off", "Needs your permission", ...), worded by the host |
| `second-line: string` | 1.21: the second line of its row: `state-text`, a comma and `attention` when there is one |
| `details: string` | 1.21: the text of its side box: `state-text`, then `summary`, then "It may:" and the first six `permissions`, one under the other |
| `removable: bool` | 1.21: the host removes it when asked: false for the bundled ones (it refuses `Extensions.remove` for them) |
| `title-text: string` | 1.22: its name, and two spaces and its version when it has one |
| `official: bool` | 1.62: made by Foyer itself. Most of these are always in the list, also when they are not installed, and A opens their page, where they are installed, updated and removed (`action`) |
| `action: string` | 1.62: what `Extensions.activate` does with it: "open" (its page) / "toggle" (on or off) |
| `action-text: string` | 1.62: the same in a word for a button or a prompt: "Open", "Turn on", "Turn off" |

### `ConsentSpec`

The permission screen shown the first time an extension is enabled and whenever an update changes its permissions.

| Member | Note |
|---|---|
| `open: bool` |  |
| `extension-id: string` |  |
| `name: string` |  |
| `summary: string` |  |
| `items: [PermissionItem]` |  |
| `warning: string` | plain-language honesty line, for example "This extension can run any program as you." |

### `RunningInfo`

| Member | Note |
|---|---|
| `key: string` |  |
| `name: string` |  |
| `tile: image` | the game's cover. 1.49: of an app (`key` begins with "app:") the icon of the program, for a theme with files of its own; an app without one has `tile-generated` true and no picture |
| `state: string` | "launching" / "running" / "stopping". 1.9: NXE writes only "running" (a game is in the list once it has a window) |
| `uptime-text: string` | 1.9: host-optional: NXE leaves it ""; draw nothing for an empty text. 1.49: how long the game has been running, as it was when the guide opened ("12 min", "1 h 12 min"); "" under a minute |
| `can-stop: bool` |  |
| `steam: bool` | kept for old themes; Steam games can be stopped, so this is false |
| `tile-generated: bool` | 1.10: `tile` is the picture made for the key, not a cover (as `Game.tile-generated`) |

### `SplashInfo`

What the launch splash shows (phase 7 fills it fully; phase 3 fills name, status, elapsed). 1.9: NXE fills `active`, `key`, `name`, `status` ("starting") and `can-cancel` when a launch starts, then `slow` and, when Lutris cannot start the game, `failed` with a `message`; `art`, `logo` and `elapsed-s` it leaves empty. While Steam prepares a Steam game (Steam starts, updates the game, syncs its saves) NXE puts what Steam does in `message` with `failed` false and leaves `slow` off: show `message` whenever it is not empty. B on the splash is `Session.cancel-launch()` and then `Nav.back()`. 1.49: a theme of its own gets `art`, the game's wide picture, and `logo`, as far as there are any; either may come a moment after the page. Not for an app.

| Member | Note |
|---|---|
| `active: bool` |  |
| `key: string` |  |
| `name: string` |  |
| `art: image` |  |
| `has-art: bool` |  |
| `logo: image` |  |
| `has-logo: bool` |  |
| `status: string` |  |
| `elapsed-s: int` |  |
| `slow: bool` | soft timeout passed: show the "still starting" message |
| `failed: bool` |  |
| `message: string` |  |
| `can-cancel: bool` |  |
| `line: string` | 1.21: the sentence under the name, worded by the host: `message` when it is not empty, else "Still starting..." while `slow`, else "" |

### `PanelRow`

| Member | Note |
|---|---|
| `id: string` |  |
| `kind: string` | "text" / "kv" / "bar" / "image" / "chip" / "heading" / "divider" / "link" / "button" (open) |
| `label: string` |  |
| `text: string` |  |
| `num: float` |  |
| `max: float` |  |
| `image: image` |  |
| `icon: string` |  |
| `color: color` |  |
| `has-color: bool` |  |
| `enabled: bool` |  |
| `shown: string` | 1.21: what the row says as its text or value, worded by the host: a "bar" reads "50 %" (an em dash when `max` is not above 0), every other kind its `text` |
| `pressable: bool` | 1.21: the row can be pressed: an `enabled` "link" or "button" (what `Panels.activate` takes) |

### `Panel`

| Member | Note |
|---|---|
| `id: string` |  |
| `title: string` |  |
| `source: string` | the contributing extension, or "core" for the host's own panels |
| `rows: [PanelRow]` |  |
| `byline: string` | 1.21: what a theme prints under the title: `source`, or "" for the host's own ("core") panels |

### `AchievementItem`

| Member | Note |
|---|---|
| `id: string` |  |
| `name: string` |  |
| `description: string` |  |
| `icon: image` |  |
| `has-icon: bool` |  |
| `unlocked: bool` |  |
| `unlocked-text: string` |  |
| `rarity: float` | share of players who have it, -1 when unknown |
| `hidden: bool` |  |
| `progress: float` | 0..1 progress towards it, -1 for none |
| `points: int` | 1.1: points or score, -1 when unknown |
| `icon-locked: image` | 1.1: icon shown while locked |
| `has-icon-locked: bool` |  |
| `group: string` | 1.1: set or DLC the item belongs to, may be empty |
| `shown-name: string` | 1.21: its name as the page shows it: "Hidden" while a `hidden` one is locked, else `name` |
| `shown-description: string` | 1.21: its description as the page shows it: "" while a `hidden` one is locked, else `description` |

### `StatSeries`

| Member | Note |
|---|---|
| `id: string` |  |
| `label: string` |  |
| `color: color` |  |
| `values: [float]` |  |

### `SessionRow`

| Member | Note |
|---|---|
| `game-key: string` |  |
| `game-name: string` |  |
| `start-text: string` |  |
| `duration-text: string` |  |
| `tile: image` | 1.1: small art of the game |

### `StatRank`

1.1: one row of a ranking ("most played").

| Member | Note |
|---|---|
| `game: Game` |  |
| `value: float` |  |
| `text: string` |  |

### `ReaderMark`

| Member | Note |
|---|---|
| `id: string` |  |
| `label: string` |  |
| `page: int` |  |

### `Param`

| Member | Note |
|---|---|
| `key: string` |  |
| `kind: string` | "toggle" / "slider" / "select" / "color" / "text" / "font" / "image" |
| `text: string` |  |
| `num: float` |  |
| `flag: bool` |  |
| `color: color` |  |

### `NewsItem`

1.6: one piece of news about the selected game.

| Member | Note |
|---|---|
| `key: string` | 1.6: opaque, stable while the game stays selected |
| `title: string` | 1.6: |
| `text: string` | 1.6: the whole text, without markup |
| `date-text: string` | 1.6: "Today", "Yesterday", "12 Nov 2026" |
| `source: string` | 1.6: who wrote it |
| `image: image` | 1.6: drawn only when `has-image` |
| `has-image: bool` | 1.6: |
| `is-new: bool` | 1.6: less than a week old |
| `hot: bool` | 1.6: an update or an event the publisher marked as big |
| `byline: string` | 1.22: `date-text`, and after a middle dot `source` when it has one |
| `second: string` | 1.22: `date-text`, and "Hot" after a middle dot for an item that is hot and not new |
| `flag-text: string` | 1.22: "HOT" for a hot item, else "NEW" for a new one, else "" |

### `ArtItem`

1.6: one picture of `Artwork.items`.

| Member | Note |
|---|---|
| `id: string` | 1.6: what `Artwork.choose` takes |
| `image: image` | 1.6: the small picture, drawn only when `has-image` (it arrives later) |
| `has-image: bool` | 1.6: |
| `by: string` | 1.6: who made it; show it |
| `width: int` | 1.6: the size of the whole picture, in pixels (0 = unknown) |
| `height: int` | 1.6: |
| `style: string` | 1.6: "alternate", "blurred", "material" ... (open, may be empty) |
| `current: bool` | 1.6: this one is in use |
| `byline: string` | 1.22: "by <author>", "<width> x <height>", the style and "in use" in one line, parted by middle dots |

### `LogoPlace`

1.6: where a theme draws a game's logo.

| Member | Note |
|---|---|
| `x: float` | 1.6: the middle of the logo, 0 to 1 of the area the theme draws it in |
| `y: float` | 1.6: |
| `size: float` | 1.6: times the theme's usual size, 0.3 to 2 |
| `set: bool` | 1.6: the user placed it. False: draw it where the theme always does |
| `own: bool` | 1.6: this game's own place; false: the one of all games |
| `pin: int` | 1.10: 1 = draw the logo where the theme always does (a host that places nothing always answers 1; x, y, ax and ay then mean nothing); 0 = the logo is at x, y, held by the point ax, ay of its own. Read `set` first: a host that does not answer `place-of` at all leaves the whole struct at its default, `set` false and `pin` 0, and the logo goes where the theme always draws it. NXE answers `place-of` since 1.17 (and `Scenery.logo-place` is one), so there `set` and `pin` are real |
| `ax: float` | 1.10: the point of the logo that lies on x, y: 0 is its left edge, 1 its right edge, 0.5 the middle (the way every host before 1.10 meant it). A host may answer 0.5 whatever `set-at` was given (the console does) |
| `ay: float` | 1.10: the same from the top (0) to the bottom (1) of the logo |

### `SaveBackup`

1.6: one backup of a game's saves

| Member | Note |
|---|---|
| `id: string` | 1.6: for `Saves.restore` |
| `when-text: string` | 1.6: when it was made, "2 December 2026, 01:22" |
| `comment: string` | 1.6: the user's note |
| `os: string` | 1.6: the system it was made on, when that is another one |
| `locked: bool` | 1.6: kept when old ones are let go |

### `BackupRow`

1.54: a row of the page "saves" (`Backups.rows`).

| Member | Note |
|---|---|
| `kind: string` | 1.54: "head" (a heading: `name` is its words, `side-text` how many follow; the cursor never stands on it) / "game" / "action" (open) |
| `id: string` | 1.54: what `Backups.act("row:<id>")` takes; "" for a head. Compare ids, never indexes |
| `name: string` | 1.54: the game's name, or the words of the head or the action |
| `side-text: string` | 1.54: at the right end: "2 days ago", "never", "13 games" |
| `note: string` | 1.54: of a game with backups: "4 backups · 611 MB"; may be empty |
| `state: string` | 1.54: how the saves of a game stand: "safe" (as in the last backup) / "changed" (saved since) / "never" (saves and no backup) / "none" (no saves were found) / "unknown" (Ludusavi does not know the game) / "out" (the user left it out) / "" (not looked at yet) (open) |
| `sign: string` | 1.54: of an action: its sign, a word as in `ActionItem.sign` |
| `art: image` | 1.54: the square picture of the game; real only when `has-art` |
| `has-art: bool` | 1.54: there is a picture in `art` |
| `initial: string` | 1.54: the letter to draw when there is no art |
| `tile-generated: bool` | 1.54: `art` is a generated tile (draw the initial over it as Game.tile-generated does) |
| `dim: bool` | 1.54: draw it dimmed: there is nothing to back up |

### `BackupFact`

1.54: a figure of the page "saves".

| Member | Note |
|---|---|
| `label: string` | 1.54: "Last backup" |
| `value: string` | 1.54: "5 h ago" |
| `note: string` | 1.54: a small line under it: "Batman: Arkham Knight"; may be empty |
| `tone: string` | 1.54: "warn" (this one asks for a look) / "" (open) |

### `BackupDay`

1.54: one day of the strip of the page "saves" (`Backups.days`).

| Member | Note |
|---|---|
| `share: float` | 1.54: 0..1 of the day with the most backups |
| `count: int` | 1.54: how many were made on it |
| `label: string` | 1.54: the words under some of the days ("22 Dec", "Today"); "" under the others |
| `top: string` | 1.54: the words over the day with the most backups ("13"), so that the bars have a measure; "" over the others |

### `BackupPart`

1.54: one part of the bar of what takes the space (`Backups.parts`), the largest first.

| Member | Note |
|---|---|
| `share: float` | 1.54: 0..1 of all; the parts add up to 1 |
| `label: string` | 1.54: the game, or "5 others" |
| `value: string` | 1.54: "611 MB" |
| `rest: bool` | 1.54: not one game but all the others together (draw it in a colour of no game) |

### `BackupCopy`

1.54: one backup of the game (`Backups.copies`).

| Member | Note |
|---|---|
| `kind: string` | 1.54: "head" (a heading: `when-text` is its words, `size-text` how many follow) / "backup" / "safety" (a copy that was made before a backup was restored: restoring it is the way back) (open) |
| `id: string` | 1.54: its id; of its game and kind only |
| `when-text: string` | 1.54: "Today 19:28", "21 Dec 23:57" |
| `size-text: string` | 1.54: "152 MB" |
| `change-text: string` | 1.54: what is other than in the backup before: "3 new, 12 changed", "Nothing changed", "The first one" |
| `comment: string` | 1.54: the user's note; may be empty |
| `locked: bool` | 1.54: it is kept for good |
| `newest: bool` | 1.54: the newest one |

### `MusicItem`

1.7: one row of the music player's lists: a playlist, "Play all" or a song

| Member | Note |
|---|---|
| `label: string` | 1.7: its name |
| `detail: string` | 1.7: "24 songs · owner" or "artist · 3:07" |
| `image: image` | 1.7: its cover, square (only when `has-image`) |
| `has-image: bool` | 1.7 |

### `DeckCard`

1.6: one card of a deck, in a box of 420 by 320 (scale it with the tile).

| Member | Note |
|---|---|
| `image: image` | 1.6: the game's cover with the card's edges |
| `x: float` | 1.6: where it lies in the open deck; the turn is in degrees around `px`, `py`, which are in the units of `x`, `y`, `w`, `h` and counted from the card's own corner |
| `y: float` | 1.6: |
| `w: float` | 1.6: |
| `h: float` | 1.6: |
| `turn: float` | 1.6: |
| `px: float` | 1.6: |
| `py: float` | 1.6: |
| `dx: float` | 1.6: in the closed deck it stands `dx`, `dy` away from there and turned `dturn` less |
| `dy: float` | 1.6: |
| `dturn: float` | 1.6: |

### `DeckItem`

1.6: the deck of one collection.

| Member | Note |
|---|---|
| `id: string` | 1.6: `Collection.id` |
| `cards: [DeckCard]` | 1.6: the one behind first |
| `lip: image` | 1.6: drawn over the cards (the pocket's front), when `has-lip` |
| `has-lip: bool` | 1.6: |
| `over: bool` | 1.6: the cards reach over the tile's lower edge: draw them above its label's plate |

### `ChannelItem`

1.8: one panel of a channel. Draw an unknown `kind` as a plain panel with its label.

| Member | Note |
|---|---|
| `id: string` | 1.8: stable: "game:<key>", "last:<key>", "category:<id>", "page:<route>", "action:<id>", "figure:<id>", "tip:<id>", "profile", "more". 1.9: also "source:<id>" and "group:<id>". 1.18: also "app:<id>" ("app:browser", "app:youtube"). 1.47: "page:extensions" (the item `extensions` of a row) opens the Extensions page; `detail` says how many are installed. 1.60: "friend:<Steam id>" (the item `friends` of a row) and "page:friends", the page of all friends. Compare ids, never indexes. "" in a row that does not exist. |
| `kind: string` | 1.8: "game" / "last" / "category" / "page" / "action" / "profile" / "figure" / "tip" / "more" (open). 1.9: also "source" (a games source: Steam, Epic Games ...) and "group" (leads to rows of its own: Channels.sub). "last" = the game played last, or the one that runs: A plays it (or goes back to it), "game" opens its page; "tip" = a text card: label, detail (its text). 1.18: also "app": an app of the Apps channel (the web browser, YouTube), run and stopped like a game: A opens it (or goes back to it); `state` says whether it runs. 1.60: "friend": a friend on Steam: `label` is their name, `detail` what they do, `figure-id` an avatar for them, `art` their picture, `state` as `Friend.state`, `count` the messages that were not read; A opens the chat |
| `label: string` | 1.8 |
| `detail: string` | 1.8: a second line ("12 games", "Played yesterday"); may be empty |
| `icon: string` | 1.8: an icon name for Lco.icon(); may be empty. 1.9: a source has "source-<id>": its one-colour emblem from the user's own Lutris (draw it tinted; an empty image when Lutris has none, e.g. for Epic Games). 1.18: an app has "source-web" (the web browser) or "tv" (an app made for a television, such as YouTube) |
| `game: Game` | 1.8: real only when `has-game` |
| `has-game: bool` | 1.8 |
| `art: image` | 1.8: a picture for a category (the tile of its first game); 1.9: or for a source; real only when `has-art` |
| `has-art: bool` | 1.8 |
| `count: int` | 1.8 |
| `has-count: bool` | 1.8: false: not counted (1.9: yet); draw no number (or an em dash) |
| `enabled: bool` | 1.8 |
| `state: string` | 1.18: of an "app": "ready" / "running" / "missing" (the browser it needs is not installed; `detail` says so) (open); "" for the other kinds |
| `badge: string` | 1.21: the small line above a game panel ("Playing now" while the game runs, else the name of its runner); "" for a panel with no game. NXE fills it; the Hub leaves it empty |
| `title: string` | 1.21: the big line of the panel as it is to be read: for "last" "Play <label>" (or the label, or "Nothing played yet"), for every other kind the label. NXE fills it; the Hub leaves it empty (draw `label` then) |
| `art-full: bool` | 1.21: true: `art` is the picture of the whole panel (the panel of Spotify), not only a tile; draw it only with `has-art` |
| `face: string` | 1.21: how the panel is drawn: "cover" (the game's cover) / "art" (`art` fills the panel) / "tile" (`art` is one tile of a category or a source) / "text" (a profile or a tip: words only) / "sign" (an icon) (open). "" = the host says nothing. 1.49: "icon" (`art` is a program's own icon from the desktop's icon theme, transparent around it: draw it whole on a plate, never cropped and never tinted; an app and Spotify, only in a theme of its own and only when there is one) |
| `figure-id: string` | 1.21: of a "figure": its id as Avatar.choose and Avatar.frame take it ("preset:<id>", "past:<n>" ...); "" for the other kinds |
| `sign: string` | 1.21: the sign of the panel, one word the theme draws as its own picture (an open vocabulary; draw nothing, or the label alone, for a word it does not know; "" = no sign). A games source, a runner, or a game without a cover that has one: its neutral class, never a store's or maker's mark: store, wine, native, pc, emulator, pointer, arcade, web, disc, portable (a handheld console), floppy or generic (an unknown runner is "generic"). Any other panel: the host's word for what it is: play-last, profile, more, figure, library, sources, categories, favourites, hidden, installed, recent, all-games, category, music, search, themes, settings, power, extensions, presentmon, figure-face, figure-random, stats, achievements, discovery, reader, calendar, screenshot, sound, home, exit, sleep, restart, lock, info, add, tip-keys, tip-figure, tip-files, tip-names, cloud, runner, pad, saves and download (1.54). An app (1.18): web (the browser) or tv. A page or an action the host has no word for is "more"; an unknown kind has "". The Hub leaves it empty |
| `actions: [ActionItem]` | 1.49: what can be done with it besides A (the first one first), each through `Actions.invoke(action.id, id)`: an app's controller layout or "Quit" while it runs, pause and next song for Spotify. Empty for every kind that has none, and in NXE |
| `logo: image` | 1.53: of the panel "last", in a theme that names a size for it (`last` in the table `[pictures]` of its theme.toml): `art` is then the wide picture of the game, exactly so large, `art-full` is true and `face` is "art"; this is the game's logo to lie on it (transparent around it, at most half as large again as it needs to be), real only when `has-logo`: without one write the name of the game |
| `has-logo: bool` | 1.53: there is a logo in `logo` |
| `line: string` | 1.53: of a panel with a game: one line about it, to stand under its name: "Playing now", "Played yesterday, 12 h played"; "" for a panel without a game |
| `covers: [image]` | 1.53: of the panel of the library ("page:library"): the covers of the three games played last, the newest first; empty when fewer than three have one, and for every other panel. Pictures the host holds anyway (`Library.recent`) |

### `Channel`

1.8: one channel: a named row of panels, from [[channel]] of theme.toml (1.9: and the user's own changes to it).

| Member | Note |
|---|---|
| `id: string` | 1.8 |
| `label: string` | 1.8 |
| `kind: string` | 1.8: what is in it: "games" (only games and "more") / "groups" (only categories; 1.9: or sources, or groups) / "figures" / "tips" / "mixed" (open). Worked out by the host from `items`. |
| `items: [ChannelItem]` | 1.8: rows are built when they are read, so a channel may have thousands of panels: read only those you draw |
| `count: int` | 1.8 |
| `at: int` | 1.8: the panel that was in front when the user left this channel (a look may go there again, or to 0) |
| `loading: bool` | 1.8 |
| `empty-reason: string` | 1.8: why `items` is empty: "" / "no-games" / "no-favourites" / "no-categories" (open). 1.9: also "nothing-running" |
| `count-text: string` | 1.21: the count line of the channel in a list of collections ("No games yet", "1 game", "N games") |
| `empty-label: string` | 1.21: the title to draw when the channel has nothing to show: it says what is wrong (one of the `empty-reason` codes; a host may also say the loading words); "" when the channel is not empty |
| `empty-detail: string` | 1.21: the sentence under `empty-label` |
| `arrange: bool` | 1.49: the user may arrange this channel (`[[channel]] arrange = true`): Channels.place, leave-out and put-back work on it, and `items` come in the user's own order |
| `left-out: [ChannelItem]` | 1.49: what the user took out of it, for a page on which it can be brought back (`Channels.place`); empty in any other channel |

### `DropSlot`

1.9: a drop-in slot of the active theme: a file the user may put in place of the theme's own.

| Member | Note |
|---|---|
| `id: string` |  |
| `kind: string` | "picture" / "font" / "sound" / "music" (open) |
| `label: string` |  |
| `help: string` |  |
| `size: string` | "1920x1080" for a picture; may be empty |
| `state: string` | "user" / "theme" / "none": whose file is used now |
| `file: string` | the name to give the file ("background.png") |

### `AvatarCard`

1.21: one card of a row of the user's figures (the figures page).

| Member | Note |
|---|---|
| `id: string` | 1.21: what to pass to `Avatar.activate-card`: "me", a figure's id ("file:<id>"), "new", "past" or "own" |
| `kind: string` | 1.21: what it is: "me" / "file" / "new" / "past" / "own" (open) |
| `label: string` | 1.21: its name |
| `line: string` | 1.21: the words at the bottom of the card, worded by the host |
| `number: string` | 1.21: the words under its name ("" for none), with `number-key` the key of the fact whose sign stands after them |
| `number-key: string` |  |
| `figure: string` | 1.21: the id of the figure drawn in front of the card ("" for none; the card of the figure in use has the portrait instead) |
| `action: string` | 1.21: what A does: "editor" / "choose" (the host takes that figure) / "first" / "creations" (open that page) / "own-file" (the form of the own files opens) |

### `AvatarEditCard`

1.21: one card of the avatar editor.

| Member | Note |
|---|---|
| `id: string` | 1.21: what to pass to `Forms.activate` ("random", "reset", "own-file") or `Nav.open-page` ("first") |
| `label: string` |  |
| `sign: string` | 1.21: the sign before its name: "restart" / "add" / "" for none |
| `enabled: bool` | 1.21: false while it can do nothing (a grid with no parts) |
| `action: string` | 1.21: "parts" (open the grid of `parts`) / "save" (save and leave) / "page" (open the page `id`) / "" (call `Forms.activate(id)`) |
| `parts: [int]` | 1.21: for "parts", the indices into `Forms.current.rows` of the rows that the grid shows |
| `mirrored: bool` | 1.21: its grids show the figure mirrored |

### `AvatarPreset`

1.8: a figure one can have. Its picture: Avatar.frame(place, id, "body", height) (or the Figure of @lco/figure.slint); to take it: Avatar.choose(id).

| Member | Note |
|---|---|
| `id: string` | 1.8: "me" / "preset:<id>" (ready-made) / "past:<n>" (a look the user made and saved) / "file:<id>" (a file of the user's own) (open) |
| `label: string` | 1.8 |
| `tone: string` | 1.21: which tone of the pair its tile is drawn in, "blue" / "pink" (open): the host alternates them down the list |

### `IntroItem`

1.10: one intro of the store of boot intros (Foyer has none since 1.64, see `Intros`).

| Member | Note |
|---|---|
| `title: string` | 1.10: its name |
| `by: string` | 1.10: who made it |
| `detail: string` | 1.10: how long it is and how many liked it, as the host writes it ("0:12, 340 likes"; NXE adds ", yours" to one that is installed), "" when nothing is known |
| `image: image` | 1.10: a frame of it; draw it only when `has-image` |
| `has-image: bool` | 1.10: |
| `on: bool` | 1.10: it plays at the start of the console |
| `have: bool` | 1.10: it is on this machine (`Intros.remove` is for those) |
| `line: string` | 1.21: one line about it: the title, then "by" and the maker, the detail and "in use", each after a dot (those that are known) |

### `PadItem`

1.10: one game pad the host knows.

| Member | Note |
|---|---|
| `id: string` | 1.10: opaque; for `Pads.identify` and `Pads.move` |
| `name: string` | 1.10: the name the pad gives itself |
| `kind: string` | 1.10: the words of `Input.pad-family` ("xbox", "ps", ...), open |
| `connected: bool` | 1.10: it is plugged in or paired now |
| `battery: int` | 1.10: charge in percent, 0 to 100; -1 = no battery, or not known. (The console fills it since 1.43) |
| `battery-bars: int` | 1.43: the bars of a battery sign, 0 (nearly empty) to 3 (full); -1 = draw no charge |
| `battery-text: string` | 1.43: the charge in words ("95 %"; "Low" for a pad that gives no number; "Charging" when it only says that); "" = not known: draw nothing about a battery |
| `charging: bool` | 1.43: it is being charged |

### `FrameSession`

1.12: one recorded play session: a PresentMon recording of a game (the files of the PresentMon desktop app too).

| Member | Note |
|---|---|
| `title: string` | 1.12: the game's name, else the name in the file |
| `when: string` | 1.12: when it was recorded, as the host writes it ("Today 21:14", "3 Dec 21:14") |
| `length: string` | 1.12: how long it ran ("12:04"), "" until it is read |
| `fps: string` | 1.12: average frame rate as text ("141"), "" until it is read |
| `limit: string` | 1.12: the frame limit it ran with ("141 fps, front edge"), "" for none or unknown |
| `size: string` | 1.12: the size of the file ("4.2 MB") |
| `picked: bool` | 1.12: it is in the comparison (`Frames.pick`) |
| `live: bool` | 1.12: it is being recorded now |
| `art: image` | 1.12: the game's picture (its cover, else its tile); a theme draws a fallback of its own when `has-art` is false |
| `has-art: bool` |  |
| `initial: string` | 1.12: the first letter of the title in capitals, for the fallback picture ("" for no title) |
| `level: int` | 1.12: how it ran, by the same rule as `Frames.verdict-level`: 0 smooth, 1 some stutter, 2 rough, -1 not read yet |
| `key: string` | 1.12: the game's library key, "" when the session is not of a game of the library |
| `game: int` | 1.12: the index in `Frames.games` of the game this session belongs to |
| `second: string` | 1.21: the second line of its row, worded by the host: "Recording" while `live`, else `when`, then a thin dot and `length` when that is known ("Today 21:14 · 12:04") |
| `fps-text: string` | 1.21: what the frame-rate pill says: `fps`, or an en dash while it is not read (`fps` is "" then: no level dot) |
| `tile: image` | 1.52: the small square picture of the game for a row of a list, the same as `Game.tile`. There is one when `has-art` is true |

### `FrameGame`

1.12: one game of the recorded sessions: its sessions sit together in `Frames.sessions`, newest first

| Member | Note |
|---|---|
| `title: string` | 1.12: the game's name, else the name in the files |
| `key: string` | 1.12: the game's library key, "" when it is not a game of the library |
| `art: image` | 1.12: the game's picture (its cover, else its tile); a theme draws a fallback of its own when `has-art` is false |
| `has-art: bool` |  |
| `initial: string` | 1.12: the first letter of the title in capitals, for the fallback picture ("" for no title) |
| `count: int` | 1.12: how many sessions it has |
| `first: int` | 1.12: the index in `Frames.sessions` of its first (newest) session; its sessions are `first` to `first + count - 1` |
| `front: int` | 1.12: the index in `Frames.sessions` of the session to show while the game is in front: its newest one that is not being recorded; -1 when it has none |
| `when: string` | 1.12: when its newest session was recorded, as `FrameSession.when` |
| `fps: string` | 1.12: the average frame rate of the `front` session as text, "" until it is read |
| `level: int` | 1.12: how the `front` session ran (`FrameSession.level`), -1 not read yet |
| `live: bool` | 1.12: one of its sessions is being recorded now |
| `picked: int` | 1.12: how many of its sessions are in the comparison |
| `second: string` | 1.21: the second line of its row, worded by the host: "Recording" while `live`, else "3 sessions" ("1 session"), a thin dot and `when` |
| `fps-text: string` | 1.21: what the frame-rate pill says: `fps`, or an en dash while it is not read (`fps` is "" then: no level dot) |
| `header: string` | 1.21: the page's header while this game is open: its title, a dot and "3 sessions" ("1 session") |
| `tile: image` | 1.52: the small square picture of the game for a row of a list, the same as `Game.tile`. There is one when `has-art` is true |

### `FrameTile`

1.12: one figure of a session, as the tiles of the PresentMon desktop app

| Member | Note |
|---|---|
| `id: string` | 1.12: "average" / "low" / "p99" / "slowest" / "displayed" (open) |
| `label: string` | 1.12: its name as the desktop app writes it ("AVERAGE", "1% LOW") |
| `value: string` | 1.12: the number ("141", "6.95"), "–" or "n/a" when unknown |
| `unit: string` | 1.12: "fps" / "ms" / "" |
| `sub: string` | 1.12: the line under it ("7.09 ms per frame") |
| `level: int` | 1.12: 0 plain, 1 worth a look, 2 bad |
| `meter: float` | 1.12: how full a thin meter under the figure is, 0 to 1 (1% low as a share of the average, and so on); -1 for none |

### `FrameTick`

1.12: a mark on an axis of a Frames chart

| Member | Note |
|---|---|
| `at: float` | 1.12: where, 0 to 1 (0 = bottom of a y axis, left of an x axis) |
| `text: string` | 1.12: the text of the mark ("8.3", "30 s"), already in the unit of the axis |

### `FrameCompareRow`

1.12: one figure in the comparison of sessions

| Member | Note |
|---|---|
| `id: string` | 1.12: "avg-fps", "low1", ... (open) |
| `label: string` | 1.12: "Average frame rate" |
| `values: [string]` | 1.12: one per compared session, in the order of `Frames.compare-heads` |
| `deltas: [string]` | 1.12: the change against the first session ("+4 %"); the first's is "" |
| `better: [int]` | 1.12: per session: 1 better than the first, -1 worse, 0 the same or not comparable |
| `bars: [float]` | 1.12: per session, the figure as a share of the largest one in the row, 0 to 1, for a bar; 0 when it is not known |

### `GraphicsMode`

1.13: one graphics mode of a game: the game's own graphics settings as they stood when the user kept them under a name

| Member | Note |
|---|---|
| `id: string` | 1.13: for `Modes.use` and `Modes.remove` |
| `name: string` | 1.13: what the user called it ("Performance") |
| `on-now: bool` | 1.13: the game has exactly these settings now (two modes kept from the same settings are both on) |
| `last-used: bool` | 1.13: it was the last one put on; the game's settings may have changed since (then `on-now` is false) |
| `when-text: string` | 1.13: when it was kept, "12 December 2026, 17:40" |

### `FormFact`

1.14: one line of the facts panel of a form (`Forms.facts`): something to read about what the form is for, which no row edits ("Connection: Bluetooth", "Battery: 60 %")

| Member | Note |
|---|---|
| `key: string` | stable id of the line ("" when the host gives none) |
| `label: string` |  |
| `value: string` |  |
| `note: string` | small text after the value ("since 14:02") |
| `kind: string` | "" / "good" / "ok" / "bad" (open): how the value reads; a theme may colour "bad" as a warning |

### `GuideRow`

1.14: one row of a page the guide opens (`GuidePages.items`). Today the one page is Controller order: a row per controller, in the order games number them

| Member | Note |
|---|---|
| `id: string` | stable id of the row |
| `label: string` |  |
| `detail: string` | second line ("Player 1, Bluetooth, 60 %") |
| `enabled: bool` | false = drawn greyed; activating it is refused with a `GuidePages.note` |
| `off: bool` | draw it dull: a controller that is ignored (games do not get it), or one that dropped out and whose place is kept |
| `pad: bool` | the row is a controller: it has a player light, and its buttons when it has a slot (false: a row of text) |
| `wireless: bool` | the controller is wireless |
| `slot: int` | > 0: the row is player slot `slot` (a controller, or "None"); 0: not a slot |
| `up: bool` | which of the three buttons of a controller row work: move up (cell 2 of `GuidePages.cell`), move down (cell 1), identify (cell 3) |
| `down: bool` |  |
| `ident: bool` |  |
| `family: string` | the look of the player light: "xbox" / "playstation"; "" = that of `GuidePages.family` |
| `profile: string` | 1.29: the name of the layout profile this slot uses ("Default", "Racing"); "" = none to show (a row that is not a slot, or a page that does not list profiles). Draw it small beside the row's words; the host keeps it short and the row's label wins the rest of the width |
| `checked: bool` | 1.29: a mark on the row: on the profile pages it is the profile in use (the slot's own, or the one being chosen) so a theme draws a tick or a lit dot before the label; false everywhere else |
| `battery: int` | 1.43: the controller's charge in percent, 0 to 100; -1 = no number is known |
| `battery-bars: int` | 1.43: the bars of a battery sign, 0 to 3; -1 = draw no charge |
| `battery-text: string` | 1.43: the charge in words, as `PadItem.battery-text`; "" = not known, or the row is no controller: draw nothing about a battery |
| `charging: bool` | 1.43: it is being charged |
| `model: string` | 1.44: which controller a picture of it shows: "xbox" (also every pad shaped like one, and any unknown one), "ds4" (DualShock 4) or "dualsense", the words of `PadTest.model`; "" = none. A row that is no controller has it on the pages of one player's layouts: the controller of that player, the same on every row. The names may grow: draw the "xbox" one for a name you do not know |
| `link: string` | 1.44: how it is connected, in words ("USB", "Bluetooth", "Not connected"); "" = the row is no controller |

### `WideCover`

1.17: one wide cover of a game in the row in front (`WideCovers.items`): the game in front opens a panel with its wide picture. A slot keeps its picture after its game went, so the one going and the one coming can both be drawn.

| Member | Note |
|---|---|
| `key: string` | 1.17: the game (`Game.key`); "" = the slot is empty |
| `at: int` | 1.17: its place in the row in front (the index in that row's items); -1 none. Draw the panel only where the item at `at` is that game |
| `image: image` | 1.17: the wide picture (about 920 x 430) |
| `has-image: bool` | 1.17: the picture is there (a host sets `key` only with it, so this is true wherever `key` is not "") |

### `SideGame`

1.53: what stands beside a list of games about the one in front (`Library.side`): its best picture, chosen by the host, and what is known of it, in words. A theme draws it as it is and decides nothing.

| Member | Note |
|---|---|
| `key: string` | 1.53: the game (`Game.key`); "" = nothing to show: a heading is in front, the list is empty, or the selection runs on quickly. The other fields may still say the last game then, so that a theme can let it fade: draw nothing else of it |
| `name: string` | 1.53: its name |
| `kind: string` | 1.53: what `picture` is: "wide" (a wide picture with the game's name on it) / "hero" (a wide picture without it: lay `logo` on it, low at the left) / "cover" (the upright cover, 2 to 3: show all of it) / "tile" (a square) / "name" (a made picture that shows nothing of the game: write `name` on it) (open; draw a word you do not know as "tile") / "" (its picture is still on its way) |
| `picture: image` | 1.53: the picture; a "wide" or a "hero" one is exactly as large as `side` in the table `[pictures]` of the theme.toml says |
| `logo: image` | 1.53: the game's logo, real only when `has-logo` (a "hero" picture always has one) |
| `has-logo: bool` | 1.53: there is a logo in `logo` |
| `facts: [FormFact]` | 1.53: what is known, in the order to draw ("Last played", "Yesterday"); a fact that is not known is not in it. `key` says which it is: last-played, playtime, runner, platform, size (open) |
| `about: string` | 1.53: what the game is about, as `GameDetail.about`; may be "" |

### `GuideCard`

1.49: one card of the guide (`GuideMenu.cards`): one thing there is to tell now, in the host's words.

| Member | Note |
|---|---|
| `id: string` | 1.49: opaque; compare ids, never indexes (a card comes and goes while the guide is open) |
| `kind: string` | 1.49: "playing" (the game that runs) / "download" (a file on its way) / "captures" (the newest capture of the game that runs) / "news" (a news item of that game) / "game" (a game played before) / "music" (the song another player on this computer has loaded: `head` the player, `title` the song, `line` who plays it, `text` the album, `picture` its cover, always square) (open; draw a word you do not know as "news") |
| `head: string` | 1.49: the small line over the title ("Playing now", "Downloading", "Captures", "News") |
| `title: string` | 1.49: the game, the file or the headline |
| `line: string` | 1.49: one line under it ("Playing for 1 h 12 min", "3.4 MB/s · about 2 min left", "2 December · Steam"); may be "" |
| `text: string` | 1.49: what there is to read once the card is opened (the words of a news item, "63 h played in all"); may be "" |
| `icon: string` | 1.49: the name of a sign for it ("download", "news", "clip") |
| `picture: image` | 1.49: a picture of it; real only when `has-picture` |
| `has-picture: bool` | 1.49: there is a picture in `picture` |
| `progress: float` | 1.49: how far it is, 0..1; -1 for a card without progress. That of a song goes on by itself, once a second |
| `action: string` | 1.49: what A does on a card with nothing to open (`text` is "" and `rows` is empty): `Actions.invoke(action, key)`; "" = nothing |
| `key: string` | 1.49: the key of the game it is about, "" for none: the second argument for `action` and for every row |
| `rows: [ActionItem]` | 1.49: what can be done with it once it is opened, the first one first. Each runs through `Actions.invoke(row.id, key)`. Those of a song ("music.toggle", "music.next", "music.previous") leave the guide open; the card then says what came of it |
| `wide: image` | 1.49: a wide picture for the opened card; real only when `has-wide`. How large both are: `[overlay.pictures]` in theme.toml |
| `has-wide: bool` | 1.49: there is a picture in `wide`. Only a card that opens and the newest capture have one, and only in a theme that names a size for it |
| `capture: string` | 1.49: which capture a card of the kind "captures" shows, as `CaptureItem.id`: `wide` may stand for that one in a list of captures. "" for every other card |

### `AttractLayer`

1.61: one of the two layers of pictures of attract mode (`Attract.lower`, `Attract.upper`)

| Member | Note |
|---|---|
| `key: string` | 1.61: `Game.key` of the game it shows; "" = there is nothing in it |
| `film: bool` | 1.61: its trailer plays: draw `Attract.lower-frame` or `Attract.upper-frame` as large as the screen. false: draw its artwork |
| `media: MediaSet` | 1.61: its artwork: `hero`, or the `cover` of a game without a wide picture |

### `LogoFrame`

1.21: the sizes of the theme's layout that the logo editor's host needs to work out where a logo lies (all in logical pixels, the theme's own): the host keeps no layout of its own. A theme gives it through `LogoEditor.frame` when the page comes up and again each time one of them changes.

| Member | Note |
|---|---|
| `w: float` | 1.21: the width of the screen the logo is placed on |
| `h: float` | 1.21: its height |
| `room: float` | 1.21: how far down a logo may reach (the top of the theme's panel, or lower) |
| `left: float` | 1.21: where a logo in the usual place (`pin` 1) starts: its left edge |
| `low: float` | 1.21: where a logo in the usual place ends: its lower edge |
| `unit: float` | 1.21: one pixel of the logo's picture at size 1, not counting the 60-pixel edge the picture has all round |
| `px: float` | 1.21: one pixel of the theme's design (a press of the D-pad moves a logo by two of them) |

### `BrowserTab`

1.18: one tab of the web browser (the Apps channel's "app:browser"), as `Browser.tabs` lists them.

| Member | Note |
|---|---|
| `id: string` | 1.18: the browser's id of the tab, for `Browser.tab-select` and `tab-close`; compare ids, never indexes |
| `title: string` | 1.18: the page's title ("" while it has none: draw the address) |
| `url: string` | 1.18: the page's web address |
| `loading: bool` | 1.18: the page is loading |
| `audible: bool` | 1.18: the page plays sound |
| `active: bool` | 1.18: the tab in front (its id is `Browser.active`) |

### `ShaderRow`

1.23: one row of the Shaders games list: a game, or a section head ("TO COMPILE 7").

| Member | Note |
|---|---|
| `kind: string` | 1.23: "head" (a section head: `name` is its words, `side-text` its count) / "game" (open) |
| `id: string` | 1.23: of a game: SCSKiller's id ("steam:1234"); "" for a head. Compare ids, never indexes |
| `name: string` | 1.23: the game's name, or the words of the head |
| `side-text: string` | 1.23: the small right-hand words ("ready", "100%", "play 5 min", "anti-cheat") |
| `state: string` | 1.23: the dot in front of the name: "stale" / "ready" / "warm" / "record" / "blocked" / "" (open; draw nothing for a word you do not know) |
| `art: image` | 1.23: the square tile of the game; real only when `has-art` |
| `has-art: bool` | 1.23: there is a picture in `art` |
| `initial: string` | 1.23: the letter to draw when there is no art |
| `tile-generated: bool` | 1.23: `art` is a generated tile (draw the initial over it as Game.tile-generated does) |
| `dim: bool` | 1.23: draw it dimmed (a game that cannot be compiled) |

### `ShaderCard`

1.23: one figure card of the Shaders page ("Shaders" "405,884").

| Member | Note |
|---|---|
| `label: string` | 1.23: the words |
| `value: string` | 1.23: "" when unknown (draw an em dash) |
| `note: string` | 1.23: a small line under the value; may be empty |

### `ShaderChip`

1.23: a small tag under a game's name ("Known to stutter: severe").

| Member | Note |
|---|---|
| `text: string` | 1.23: the words |
| `warn: bool` | 1.23: draw it as a warning |

### `ShaderSwitch`

1.23: a row with a value that A changes ("Record while I play").

| Member | Note |
|---|---|
| `id: string` | 1.23: what `Shaders.act("toggle:<id>")` takes |
| `label: string` | 1.23: the words |
| `value: string` | 1.23: the value in words ("On", "Off", "Follows Settings", "Ask me") |
| `detail: string` | 1.23: a small line beside the value ("28,837 pipelines recorded"); may be empty |
| `enabled: bool` | 1.23: A can change it |

### `ShaderJob`

1.23: one game of the Shaders queue.

| Member | Note |
|---|---|
| `id: string` | 1.23: SCSKiller's game id |
| `name: string` | 1.23: the words |
| `art: image` | 1.23: the square tile; real only when `has-art` |
| `has-art: bool` | 1.23: there is a picture in `art` |
| `initial: string` | 1.23: the letter to draw when there is no art |
| `tile-generated: bool` | 1.23: `art` is a generated tile (draw the initial over it) |
| `number-text: string` | 1.23: the place in the queue ("2"); a finished one: "" (draw a check mark) |
| `side-text: string` | 1.23: the right-hand words ("under a minute", "planned first", "49 s · 212 MB") |
| `state: string` | 1.23: "waiting" / "first" (planned first) / "done" / "failed" (open) |

### `ShaderSegment`

1.28: one part of a bar whose parts share a whole (the pipelines of the last play, by where they came from), or one entry of a chart's key.

| Member | Note |
|---|---|
| `share: float` | 1.28: 0 to 1, this part of the whole; the parts of one bar add up to 1 or less. 0 in a key (`Shaders.game-chart-keys`) |
| `tone: string` | 1.28: the colour of the part: "good" (green) / "warn" (orange) / "info" (blue) / "plain" (grey) / "hitch" (white) (open) |
| `label: string` | 1.28: the words of its key ("491 ready in the driver cache") |

### `ShaderMark`

1.28: a mark on the frame-time chart of a game's Last play tab: a slow frame, or a stretch of loading.

| Member | Note |
|---|---|
| `at: float` | 1.28: where along the x axis, 0 to 1 |
| `y: float` | 1.28: how high up the y axis the frame reaches, 0 to 1 |
| `kind: string` | 1.28: "compile" (a shader compiled in that frame: orange) / "hitch" (another slow frame: white) / "loading" (a stretch of loading: a grey band `width` wide from `at`) (open) |
| `width: float` | 1.28: for "loading": how wide the band is, 0 to 1; 0 for a dot |

### `DownloadItem`

1.30: one download of the console's queue: a file it fetches for a mod, for the browser or for an extension (the Downloads page and the System blade). The engine is aria2, the console's own or the one Varia runs; the host keeps the queue.

| Member | Note |
|---|---|
| `id: string` | 1.30: the id of the download (aria2's gid); compare ids, never indexes. "" for a head row |
| `state: string` | 1.30: "head" (a section head: `name` is its words, `number-text` its count) / "active" / "waiting" / "paused" / "done" / "failed" (open; draw a word you do not know as "waiting") |
| `name: string` | 1.30: the file's name as its source gave it (else the file name), or the words of a head |
| `detail: string` | 1.30: one line about where it comes from or belongs ("Cyberpunk 2077 · Nexus Mods", "Browser"); may be empty |
| `progress: float` | 1.30: how far it is, 0..1; -1 when not known (a head, a waiting one before its size is known) |
| `percent-text: string` | 1.30: "41%"; "" when not known |
| `size-text: string` | 1.30: "312 MB of 1.2 GB" while it runs, "1.2 GB" when done; "" when nothing is known |
| `speed-text: string` | 1.30: "3.4 MB/s"; "" unless it is active |
| `left-text: string` | 1.30: "about 2 min left"; "" when not known |
| `side-text: string` | 1.30: the right-hand words, joined by the host ("3.4 MB/s · about 2 min left", "waiting", "paused", "done", the error) |
| `error: string` | 1.30: why it failed, in the host's words; "" otherwise |
| `number-text: string` | 1.30: the place in the queue of a waiting one ("2"), the count of a head ("3"); "" otherwise |
| `art: image` | 1.30: a square picture (the mod's or the game's); real only when `has-art` |
| `has-art: bool` | 1.30: there is a picture in `art` |
| `initial: string` | 1.30: the letter to draw when there is no art |
| `tile-generated: bool` | 1.30: `art` is a generated tile (draw the initial over it) |

### `NexusMod`

1.31: one mod of Nexus Mods as a list shows it (the Browse grid, a search's results) and as the Mod page heads it. Rust fetched and worded it; a theme draws it. `id` is Nexus' own, global id: compare ids, never indexes.

| Member | Note |
|---|---|
| `id: string` | 1.31: Nexus' global mod id ("14315125997675"); "" for an empty slot |
| `game-id: string` | 1.31: the mod's number on its game's pages ("107": nexusmods.com/<domain>/mods/107) |
| `name: string` | 1.31: the mod's name |
| `by: string` | 1.31: "by yamashi" |
| `summary: string` | 1.31: the mod's one-paragraph summary, plain words |
| `category: string` | 1.31: "Gameplay", "User Interface" ...; may be empty |
| `version: string` | 1.31: "1.39.2"; may be empty |
| `stats-text: string` | 1.31: the figures in words ("254k endorsements · 21M downloads") |
| `size-text: string` | 1.31: "33 MB"; "" when not known |
| `when-text: string` | 1.31: "updated 5 days ago" / "new 2 hours ago" |
| `side-text: string` | 1.31: the right-hand words of a row ("21M downloads", or the date: the host picks what the tab sorts by) |
| `adult: bool` | 1.31: an adult mod (shown only when Settings allows; a theme may mark it) |
| `art: image` | 1.31: the thumbnail; real only when `has-art` (it arrives while the list is looked at) |
| `has-art: bool` | 1.31: there is a picture in `art` |
| `initial: string` | 1.31: the letter to draw while there is no picture |
| `tile-generated: bool` | 1.31: `art` is a generated tile (draw the initial over it) |

### `NexusFile`

1.31: one row of a mod's Files page: a file, or a section head over the files of one kind.

| Member | Note |
|---|---|
| `kind: string` | 1.31: "head" (a section: `name` is its words, `number-text` its count) / "file" |
| `id: string` | 1.31: the file version's id on its game ("192275"): what a download needs; "" for a head |
| `name: string` | 1.31: the file's name as uploaded, or the head's words |
| `version: string` | 1.31: "1.39.2"; may be empty |
| `category: string` | 1.31: "Main" / "Update" / "Optional" / "Old version" / "Miscellaneous" / "" (the host's words for the kind) |
| `size-text: string` | 1.31: "33 MB" |
| `when-text: string` | 1.31: "uploaded 3 days ago" |
| `detail: string` | 1.31: what the uploader wrote about the file, plain words, cut short; may be empty |
| `side-text: string` | 1.31: the right-hand words of the row ("33 MB · 3 days ago", or the queue's word for it: "queued", "done") |
| `number-text: string` | 1.31: the count of a head ("3"); "" for a file |
| `primary: bool` | 1.31: the mod's main file |
| `state: string` | 1.31: "" / "queued" / "downloading" / "done" / "failed": where this file is in the console's Downloads queue |

### `NexusFact`

1.31: a label and its words on the Mod page ("Category", "Gameplay").

| Member | Note |
|---|---|
| `label: string` | 1.31: the label |
| `value: string` | 1.31: the words |

### `CaptureItem`

1.34: a capture of the Share tab, a clip or a screenshot of a game, as the strip under the Share rows shows it; newest first in `Captures.items`.

| Member | Note |
|---|---|
| `id: string` | 1.34: opaque, for `Captures.act`; compare ids, never indexes |
| `kind: string` | 1.34: "clip" / "shot" (open; draw a word you do not know as "shot") |
| `title: string` | 1.34: the game's name, in the host's words |
| `line: string` | 1.34: one line ("Today 23:57 · 0:30", "21 Dec 23:57"), in the host's words |
| `thumb: image` | 1.34: the thumbnail; a blank image when `has-thumb` is false |
| `has-thumb: bool` |  |
| `length-text: string` | 1.34: "0:30" for a clip, "" for a screenshot |
| `when-text: string` | 1.34: "Today 23:57" |
| `key: string` | 1.49: the key of its game, as `Game.key`; only in `Gallery.latest`, "" when the library has no game of that name |

### `ModsRow`

1.40: one row of `ModsMenu.items`: a mod of the game (the sub tabs Installed and Load order) or a file on its way (Downloads)

| Member | Note |
|---|---|
| `id: string` | 1.40: whose it is; opaque, never compare it with a mod of `Nexus` |
| `name: string` |  |
| `value: string` | 1.40: the word at the row's right end ("done", "62%", "off"); "" = none |
| `number: string` | 1.40: its number in the load order ("1"); "" outside that list |
| `switched: int` | 1.40: 0 = the row has no switch, 1 = its switch is off, 2 = its switch is on |
| `progress: float` | 1.40: how much of the file is here, 0..1; -1 = the row has no bar |

### `ModItem`

1.17: an empty value of every struct of this file, for a host that builds values of them (an interpreted host fills a copy of one, so that every member is there). A theme has no use for it. The names are the structs' names in kebab case. 1.38: one row of `ModList.items`: a mod that is in the game's mod folder

| Member | Note |
|---|---|
| `id: string` | 1.38: whose it is for the extension; opaque |
| `name: string` |  |
| `version: string` | 1.38: "1.39.2"; "" when unknown |
| `detail: string` | 1.38: a short line about it ("Archive mod", "Cyber Engine Tweaks script"); "" = none |
| `on: bool` | 1.38: it is switched on |
| `movable: bool` | 1.38: its place in the order matters, so it can be moved |
| `order-text: string` | 1.38: the words of that place ("1st of 3, loads first"), or that it does not matter; "" = nothing to say |
| `note: string` | 1.38: what the player should know about this mod ("Needs RED4ext"); "" = nothing |

### `Friend`

1.60: a friend of the user on Steam (or the user themself, in `Friends.me`)

| Member | Note |
|---|---|
| `id: string` | 1.60: stable; the Steam id. "" in an empty one |
| `name: string` | 1.60: what the user calls them |
| `state: string` | 1.60: "playing" / "online" / "busy" / "away" / "offline" (open; draw one you do not know as "online") |
| `line: string` | 1.60: what they do ("Portal 2", "Online"), or when they were here ("Last online 9 hours ago"); in the list of conversations what was said last ("You: see you") |
| `detail: string` | 1.60: what their game says of what they do in it ("Chapter 3"); may be empty |
| `picture: image` | 1.60: their square picture, real only when `has-picture`: draw `initial` without one |
| `has-picture: bool` |  |
| `initial: string` |  |
| `figure-id: string` | 1.60: an avatar for them, as `ChannelItem.figure-id` (the component Figure); always the same one for the same friend |
| `unread: int` | 1.60: so many of their messages were not read (a dot with a number) |
| `typing: bool` | 1.60: they are typing now |
| `joins: bool` | 1.60: they are in a game the user can join, or asked the user into it (Y does it) |
| `invites: bool` |  |
| `favourite: bool` | 1.60: one of the user's favourites on Steam (a star) |
| `when-text: string` | 1.60: in the list of conversations: when the last message came ("5 min ago") |
| `section: string` | 1.60: the part of the list: "online" / "offline" / "" (open), and on the first one of a part its heading ("Online: 4"), else "" |
| `heading: string` |  |
| `asked: string` | 1.63: the user asked them into the game that runs: "Invited", "Asked to play along", "Plays along"; "" = not (a small sign beside the name) |

### `ChatLine`

1.60: one message of a chat (`Friends.lines`)

| Member | Note |
|---|---|
| `id: string` | 1.60: stable |
| `mine: bool` | 1.60: the user wrote it |
| `text: string` | 1.60: plain words (Steam's codes are taken out) |
| `clock: string` | 1.60: "21:04" |
| `when-text: string` | 1.60: over the first message after a pause: "Today 21:04"; "" = draw nothing |
| `first: bool` | 1.60: the first of several by the same writer |
| `state: string` | 1.60: "sent" / "sending" (draw it paler) / "failed" (open) |

### `UpdateRow`

1.64: one thing on the page "updates" that can be pressed (`Updates.rows`)

| Member | Note |
|---|---|
| `id: string` | 1.64: stable while it is there |
| `kind: string` | 1.64: "button" (they come first and stand beside each other) / "toggle" / "page" (leads to another page) (open) |
| `text: string` |  |
| `help: string` | 1.64: what it does, in a sentence; may be empty |
| `flag: bool` | 1.64: a toggle that is on |
| `enabled: bool` | 1.64: it can be pressed now |

### `UpdateNews`

1.64: one piece of what is new (`Updates.news`), in the order it is read

| Member | Note |
|---|---|
| `kind: string` | 1.64: "title" (a part with its version) / "head" ("New", "Repaired") / "item" (one thing) / "text" (a paragraph) (open) |
| `lead: string` | 1.64: of an item: the few words it begins with, to be drawn stronger, on a line of their own or before `text`; may be empty |
| `text: string` |  |

## Widget library

Import from `@lco/widgets.slint`. Style comes in through `in property <WStyle> st`; data and intent go through the properties and callbacks below. Widgets that take keys are focus scopes with `public function take-focus()`.

### `RingFrame`

A ring that frames its children: a gradient border (optionally doubled with a dark inner line), used for the focus ring of tiles and cards.

| Member | Note |
|---|---|
| `in property <bool> active: false;` |  |
| `in property <length> thickness: 3px;` |  |
| `in property <length> radius: 12px;` |  |
| `in property <color> from: #bd93f9;` |  |
| `in property <color> to: #ff79c6;` |  |
| `in property <bool> double: true;` | draw a dark line between the ring and the content (reads on any art) |
| `in property <color> inner-color: #15161b;` |  |
| `in property <bool> pulse: false;` |  |
| `in property <float> motion: 1.0;` |  |
| `in property <color> face-color: #000000;` |  |
| `out property <bool> pulsing: root.active && root.pulse && root.motion > 0 && root.ph < 18.9;` | true while the pulse timer runs: three pulses (about 10 s), then the ring rests at full strength |

### `Focusable`

A focus scope that maps the console key map to callbacks. Use it as the root of a zone.

| Member | Note |
|---|---|
| `callback activated();` |  |
| `callback cancelled();` |  |
| `callback moved(string);` | "up" / "down" / "left" / "right" / "page-up" / "page-down" / "home" / "end" |
| `callback menu();` | Menu: the context menu of the item |
| `callback option();` | F2: secondary (sort, favourite, backspace) |
| `callback search();` | F3: search |
| `callback view();` | F4: view options (filter, details) |
| `callback guide();` | F1: the guide (main menu) |
| `callback typed(string);` | a printable key (not Return, Escape, space or a shortcut): the text of the key. A '/' is `search()` instead, Ctrl+F too. |
| `out property <bool> repeating: false;` | the key being handled is an auto-repeat of a held key (true while `moved` and the other callbacks run for it; a list uses it to stop at its edge instead of leaving it) |
| `public function take-focus();` |  |

### `CoverArt`

Image fitting: "cover" crops from the centre (or the top with `anchor`), "contain" letterboxes, "fill" stretches. Without pixels it draws a generated gradient so a frame is never empty.

| Member | Note |
|---|---|
| `in property <image> source;` |  |
| `in property <string> fit: "cover";` |  |
| `in property <string> anchor: "center";` | "center" / "top" |
| `in property <length> radius: 0px;` |  |
| `in property <brush> letterbox: transparent;` |  |
| `in property <color> fallback-from: #343646;` |  |
| `in property <color> fallback-to: #15161b;` |  |

### `Pill`

A small label capsule. `tone`: neutral good warn bad accent (any other word is neutral).

| Member | Note |
|---|---|
| `in property <string> label;` |  |
| `in property <string> tone: "neutral";` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `in property <bool> outline: false;` |  |
| `in property <length> max-w: 100000px;` | the widest the capsule may be: a longer label is elided inside it |

### `Chip`

| Member | Note |
|---|---|
| `in property <string> label;` |  |
| `in property <bool> selected: false;` |  |
| `in property <bool> focused: false;` |  |
| `in property <bool> removable: false;` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |

### `Button`

A button. `kind`: "primary" (filled accent) | "secondary" | "danger" | "ghost".

| Member | Note |
|---|---|
| `in property <string> label;` |  |
| `in property <string> kind: "secondary";` |  |
| `in property <bool> focused: false;` |  |
| `in property <bool> enabled: true;` |  |
| `in property <image> icon;` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |

### `Toggle`

An on/off switch.

| Member | Note |
|---|---|
| `in property <bool> on: false;` |  |
| `in property <bool> focused: false;` |  |
| `in property <bool> enabled: true;` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |

### `ProgressBar`

A bar for 0..1 values.

| Member | Note |
|---|---|
| `in property <float> value: 0.0;` |  |
| `in property <color> fill: #bd93f9;` |  |
| `in property <color> track: #343646;` |  |
| `in property <float> motion: 1.0;` | the style's motion: 0 = the bar jumps |
| `out property <length> fill-w: fillr.width;` | the width of the filled part now (it glides unless motion is 0) |

### `ProgressRing`

A circular progress indicator, 0..1. A value of -1 shows a spinning arc (busy).

| Member | Note |
|---|---|
| `in property <float> value: 0.0;` |  |
| `in property <length> size: 40px;` |  |
| `in property <length> thickness: 4px;` |  |
| `in property <color> fill: #bd93f9;` |  |
| `in property <color> track: #343646;` |  |
| `in property <float> motion: 1.0;` |  |

### `Skeleton`

A placeholder block for a value that is still loading.

| Member | Note |
|---|---|
| `in property <color> base: #343646;` |  |
| `in property <bool> active: true;` |  |
| `in property <float> motion: 1.0;` |  |
| `out property <bool> shimmering: root.active && root.motion > 0 && root.ph < 18.9;` | true while the shimmer timer runs: three cycles (about 13 s), then it rests, so a field that stays offline does not keep the app awake |

### `Marquee`

Text that scrolls back and forth when it is wider than its box and `active`: three slow cycles, then it rests at the start. Inactive text is elided ("...") instead. With `motion` 0 it never moves. A 60 ms timer runs only while it scrolls, so a resting row schedules no frames.

| Member | Note |
|---|---|
| `in property <string> text;` |  |
| `in property <bool> active: false;` |  |
| `in property <color> text-color: #f8f8f2;` |  |
| `in property <length> font-size: 16px;` |  |
| `in property <int> font-weight: 600;` |  |
| `in property <float> motion: 1.0;` |  |
| `out property <length> shift: root.moving ? root.over * (0.5 - 0.5 * Math.cos((root.tick * 60ms / 7000ms) * 360deg)) : 0px;` | how far the text is shifted left now |
| `out property <bool> moving: root.active && root.over > 0px && root.motion > 0 && root.tick < 350;` | true while the timer runs |
| `out property <length> text-w: t.width;` | how wide the text is laid out: the box while inactive (the rest is elided), the whole text while active |

### `ScrimGradient`

A gradient from clear to `color`. `to`: "bottom" | "top" | "left" | "right".

| Member | Note |
|---|---|
| `in property <string> to: "bottom";` |  |
| `in property <color> tint: #15161b;` |  |
| `in property <float> strength: 1.0;` |  |

### `PageTransition`

Fades and slides its children in whenever `page-key` changes. `direction` is Nav.action: "push" slides in from the right, "pop" from the left, anything else fades only.

| Member | Note |
|---|---|
| `in property <string> page-key;` |  |
| `in property <string> direction: "none";` |  |
| `in property <length> distance: 40px;` |  |
| `in property <float> motion: 1.0;` |  |

### `FieldRow`

One metadata field. Rules (spec 5.2): `value` shows the text, `loading` a skeleton, `unknown` an em dash (never a zero or a default); `stale` and `overridden` get a small mark.

| Member | Note |
|---|---|
| `in property <Field> field;` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `in property <length> label-w: 150px;` |  |
| `in property <bool> show-provenance: false;` |  |
| `in property <bool> one-line: false;` | keep every value on one line, elided (a summary such as the game page's; Details wraps) |
| `out property <length> label-col: root.lw;` | the width of the label column, for tests and for themes that line other things up with it |
| `out property <bool> label-repeated: root.field.state == "value" && root.field.label != "" && root.field.text.starts-with(root.field.label);` | the value already starts with the label ("Last played today"): the label column stays empty instead of saying it twice |
| `out property <length> label-font: Math.max(root.st.min-text, root.st.font * 0.9);` | the sizes of the row's texts, each at least the text floor (the tests read them) |
| `out property <length> value-font: root.st.font;` |  |
| `out property <length> chip-font: Math.max(root.st.min-text, root.st.font * 0.85);` |  |
| `out property <length> note-font: Math.max(root.st.min-text, root.st.font * 0.8);` |  |
| `out property <length> natural-h: root.multi ? Math.max(root.st.font * 2.0, root.text-h + root.st.font * 0.7) + root.prov-h : root.st.font * (root.show-provenance && root.field.provenance != "" ? 2.9 : 2.0);` |  |

### `FieldList`

A list of fields. `group`: "" shows every field, "generic" shows the fields of groups no theme is guaranteed to know (extension groups) so a new field never disappears, any other value shows that group only.

| Member | Note |
|---|---|
| `in property <[Field]> fields;` |  |
| `in property <string> group: "";` |  |
| `in property <bool> hide-unknown: false;` |  |
| `in property <string> hide-unknown-group: "";` | 1.2: hide the unknown fields of this group only ("organize" on a read-only page, spec 6.2) |
| `in property <bool> show-provenance: false;` |  |
| `in property <length> label-w: 150px;` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |

### `PanelView`

One generic panel (extension or core info block). Display rows draw as they are; enabled buttons and links take focus with Up and Down and report `activated(row-id)`.

| Member | Note |
|---|---|
| `in property <Panel> panel;` |  |
| `in-out property <int> current: -1;` |  |
| `in property <bool> show-title: true;` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `out property <bool> has-focus: fs.has-focus;` |  |
| `callback activated(string);` |  |
| `callback cancelled();` |  |
| `callback edge(string);` | Up or Down with nothing left to focus ("up" / "down") |
| `out property <length> cur-top: 0px;` | the row really focused: `current` when it is a focusable row, else the first one (rows replaced under the focus), -1 when no row can take focus where the focused row is inside the panel (top and height), for a parent that scrolls |
| `out property <length> cur-h: 0px;` |  |
| `out property <int> cur: root.current >= 0 && root.current < root.panel.rows.length && NavMath.panel-row-focusable(root.panel.rows[root.current]) ? root.current : NavMath.next-panel-row(root.panel.rows, -1, 1);` |  |
| `public function take-focus();` |  |

### `FormList`

Renders a `Form`: page tabs, rows, and Save / Revert when something changed. Up/Down move between editable rows, Left/Right step choices, numbers and toggles, Return flips toggles and opens the keyboard for text rows (through `activated`), PageUp/PageDown change page, Home and End jump to the first and last row.

| Member | Note |
|---|---|
| `in property <Form> form;` |  |
| `in-out property <int> current: 0;` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `out property <bool> has-focus: fs.has-focus;` |  |
| `callback activated(string);` |  |
| `callback flag-set(string, bool);` |  |
| `callback stepped(string, int);` |  |
| `callback page-changed(int);` |  |
| `callback save();` |  |
| `callback revert();` |  |
| `callback cancelled();` |  |
| `callback moved(int);` | the focused row really changed by a key (Up, Down, Home, End; Save and Revert count as rows): a theme plays `Lco.sound("move")` from it. Not when the form opens, its page changes or the app moves the focus, not for Left and Right (they change a value), not at an end (6a gate, record M5-o3) |
| `public function take-focus();` |  |
| `out property <int> cur: root.cur0 < root.n && !NavMath.row-focusable(root.form.rows[root.cur0]) ? NavMath.first-row(root.form.rows) : root.cur0;` |  |
| `function step(d: int);` |  |

### `ListRow`

One row of a list: a title, optional subtitle and trailing text, a check mark, a chevron for submenus and a button glyph. Drawn only; the list around it owns focus.

| Member | Note |
|---|---|
| `in property <string> title;` |  |
| `in property <string> subtitle;` |  |
| `in property <string> trailing;` |  |
| `in property <string> glyph;` |  |
| `in property <string> glyph-set: "xbox";` |  |
| `in property <string> device: "pad";` |  |
| `in property <bool> focused: false;` |  |
| `in property <bool> checked: false;` |  |
| `in property <bool> chevron: false;` |  |
| `in property <bool> disabled: false;` |  |
| `in property <bool> danger: false;` |  |
| `in property <bool> pill: false;` | capsule rows (a pad is in use: big, round, easy to read from the sofa) |
| `in property <bool> uppercase: false;` | draw the title in capitals |
| `in property <bool> mixed: false;` | 1.2: some but not all of the games have this value (Choice.mixed): a dash instead of a check |
| `in property <bool> divider: false;` | 1.2: a thin line above the row (the first Undo row of a menu, spec 6.0 rule 5) |
| `in property <string> a11y;` | 1.2: the name tests and screen readers find the row by ("Menu: Play", "Row: <id>"); the title when empty |
| `in property <WStyle> st: WDefaults.dracula;` |  |

### `HRow`

A row of game tiles with pinned or centred scrolling and the console keys. It builds a slot window (guide "Long lists"): tiles for the games that can be in view plus two on each side, whatever the length of the list.

| Member | Note |
|---|---|
| `in property <[Game]> games;` |  |
| `in-out property <int> current: 0;` |  |
| `in property <length> tile-w: 200px;` |  |
| `in property <length> tile-h: 300px;` |  |
| `in property <length> gap: 20px;` |  |
| `in property <int> pinned-slot: 0;` | where the focused tile rests (0 = first slot); -1 centres it |
| `in property <bool> wrap: false;` |  |
| `in property <string> title-mode: "focus";` | "always" / "focus" / "never": when to draw the game title on a tile |
| `in property <length> pad-x: 0px;` |  |
| `in property <length> pad-y: 14px;` | room above and below the tiles for the lift and the shadow |
| `in property <bool> highlight: true;` | draw the focus ring (false while another zone has the focus) |
| `out property <bool> ring-on: root.highlight;` | whether the focused tile draws its ring (`highlight`); tests read it |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `out property <bool> has-focus: fs.has-focus;` |  |
| `callback activated(int);` |  |
| `callback moved(int);` |  |
| `callback menu(int);` |  |
| `callback option(int);` |  |
| `callback search();` |  |
| `callback view();` |  |
| `callback cancelled();` |  |
| `callback edge(string);` | Up or Down pressed: the parent zone decides ("up" / "down") |
| `callback guide();` |  |
| `callback typed(string);` |  |
| `out property <int> cur: NavMath.clamp-index(root.current, root.games.length);` | the tile really focused: `current` kept inside the list (a shorter list never leaves the focus past its end) |
| `out property <bool> snapping: false;` | true while the last move was more than three tiles, so the strip jumps instead of gliding over the tiles between |
| `public function take-focus();` |  |
| `function step(d: int);` |  |
| `function goto(i: int);` |  |

### `VGrid`

A vertically scrolling grid of game tiles. The focused row stays centred. A slot window like HRow.

| Member | Note |
|---|---|
| `in property <[Game]> games;` |  |
| `in-out property <int> current: 0;` |  |
| `in property <int> columns: 6;` |  |
| `in property <float> tile-aspect: 1.5;` | tile height divided by tile width (1.5 for box art) |
| `in property <length> gap: 22px;` |  |
| `in property <length> pad-x: 18px;` |  |
| `in property <length> pad-y: 18px;` |  |
| `in property <string> title-mode: "focus";` |  |
| `in property <bool> highlight: true;` |  |
| `out property <bool> ring-on: root.highlight;` | whether the focused tile draws its ring (`highlight`); tests read it |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `out property <bool> has-focus: fs.has-focus;` |  |
| `out property <length> tile-w: (root.width - 2 * root.pad-x - (root.columns - 1) * root.gap) / Math.max(1, root.columns);` |  |
| `out property <length> tile-h: root.tile-w * root.tile-aspect;` |  |
| `callback activated(int);` |  |
| `callback moved(int);` |  |
| `callback menu(int);` |  |
| `callback option(int);` |  |
| `callback search();` |  |
| `callback view();` |  |
| `callback cancelled();` |  |
| `callback edge(string);` | Up from the first row or Down from the last: the parent zone decides ("up" / "down") |
| `callback page(string);` |  |
| `callback guide();` |  |
| `callback typed(string);` |  |
| `callback hovered(int);` | 1.2: the pointer is over tile i (it is focused already): the screen selects it (Library.select-key), so the focus, the runner mark and the menu target follow the mouse |
| `in property <bool> tile-badges: true;` | whether a tile draws its own badges (a look with its own badge slot turns it off) |
| `out property <int> cur: NavMath.clamp-index(root.current, root.games.length);` | the tile really focused: `current` kept inside the list |
| `out property <length> cur-x: root.pad-x + NavMath.col-of(root.cur, root.columns) * (root.tile-w + root.gap);` | 1.2: where the focused tile is drawn, inside the grid, for a mark a look puts on it |
| `out property <length> cur-y: root.pad-y - root.target + NavMath.row-of(root.cur, root.columns) * (root.tile-h + root.gap);` |  |
| `out property <bool> snapping: false;` | true while the last move was more than one row, so the grid jumps instead of gliding |
| `out property <length> strip-y: strip.y;` | where the strip of rows is now (it glides one row and jumps more): read by the tests |
| `public function take-focus();` |  |
| `function goto(i: int);` |  |
| `function point(i: int);` |  |

### `ActionList`

The list of actions of a menu: Up and Down skip disabled entries, Return runs the focused one. A list taller than `max-list-h` scrolls: the focused entry stays centred and the rest is clipped. A stale `current` (the list got shorter or the entry got disabled) is corrected.

| Member | Note |
|---|---|
| `in property <[ActionItem]> items;` |  |
| `in-out property <int> current: 0;` |  |
| `in property <string> glyph-set: "xbox";` |  |
| `in property <string> device: "pad";` |  |
| `in property <bool> show-glyphs: true;` |  |
| `in property <length> max-list-h: root.st.font * 30;` |  |
| `in property <bool> pill: false;` | capsule rows, 3.2 fonts tall (set it while a pad is the last device) |
| `in property <bool> uppercase: false;` | draw the labels in capitals |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `out property <bool> has-focus: fs.has-focus;` |  |
| `out property <int> cur: NavMath.action-cur(root.items, root.current);` | the entry really focused |
| `callback invoked(string);` | the id of the chosen action |
| `callback cancelled();` |  |
| `callback moved(int);` |  |
| `callback option();` |  |
| `public function take-focus();` |  |
| `out property <length> row-h: root.pill ? root.st.font * 3.2 : root.st.font * 2.7;` |  |
| `function go(i: int);` |  |

### `ContextMenu`

A menu panel: a title and an ActionList on a raised surface. The theme positions it. More entries than fit in `max-h` scroll inside the panel.

| Member | Note |
|---|---|
| `in property <string> title;` |  |
| `in property <[ActionItem]> items;` |  |
| `in-out property <int> current: 0;` |  |
| `in property <string> glyph-set: "xbox";` |  |
| `in property <string> device: "pad";` |  |
| `in property <bool> pill: false;` | capsule rows with pad glyphs (the theme sets it while a pad is the last device) |
| `in property <bool> uppercase: false;` | draw the labels in capitals |
| `in property <length> max-h: root.st.font * 30;` | the tallest the panel may be before the entries scroll |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `out property <bool> has-focus: list.has-focus;` |  |
| `out property <length> rows-right: list.x + list.width;` | where the entry rows end (never past the panel's right edge) |
| `out property <length> rows-bottom: list.y + list.height;` | where the entry rows end vertically (never past the panel's bottom edge) |
| `callback invoked(string);` |  |
| `callback cancelled();` |  |
| `callback moved(int);` | the focused entry really changed (a theme plays `Lco.sound("move")` from it) |
| `public function take-focus();` |  |

### `PickerList`

A chooser list of `Choice`s (Picker): single choice or multi with check marks. A list taller than `max-list-h` scrolls with the focused row centred.

| Member | Note |
|---|---|
| `in property <[Choice]> items;` |  |
| `in-out property <int> current: 0;` |  |
| `in property <bool> multi: false;` |  |
| `in property <length> max-list-h: root.st.font * 30;` |  |
| `in property <bool> counts: false;` | 1.2: draw each row's game count (`Choice.count`, an em dash while `has-count` is false); for lists that count games (Add to category, the tag and status pickers) |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `out property <bool> has-focus: fs.has-focus;` |  |
| `out property <int> cur: NavMath.choice-cur(root.items, root.current);` | the row really focused (a stale `current` is corrected) |
| `callback picked(int);` | single choice: Return; multi: Return toggles |
| `callback toggled(int);` |  |
| `callback done();` |  |
| `callback cancelled();` |  |
| `callback moved(int);` | the focused row really changed by a key (Up, Down, Home, End): a theme plays `Lco.sound("move")` from it. Not when the list opens or the app moves the focus, not for the pointer, not at an end (6a gate, record M5-o3) |
| `public function take-focus();` |  |
| `function go(i: int);` |  |

### `RunnerBadge`

A small capsule naming the runner ("Wine", "RetroArch"), tinted per runner id.

| Member | Note |
|---|---|
| `in property <string> runner;` |  |
| `in property <string> label;` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `in property <color> tint: transparent;` | overrides the table (leave transparent to use it) |
| `in property <length> max-w: 0px;` | the widest the capsule may be (the label is elided); 0 for no limit |
| `out property <color> face: root.tint.alpha > 0 ? root.tint : RunnerTints.of(root.runner, root.st.surface-pill);` | the colour of the capsule and of its text (tests check their contrast) |
| `out property <color> ink: root.tinted ? #1b1d2a : root.st.text;` |  |

### `Tile`

A game tile: art with the focus ring, state marks (running dot, favourite star, badges, progress), a dimmed look for hidden games and an optional title strip. The size comes from the parent (`width` and `height`); the art is centre-cropped (`fit: "cover"`) or boxed (`"contain"`). It is labelled "Tile: <game name>" (spec 7.3, 10.2: the tests' pointer finds a tile by it).

| Member | Note |
|---|---|
| `in property <Game> game;` |  |
| `in property <bool> focused: false;` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `in property <string> title: "always";` | "always" / "focus" / "never" |
| `in property <string> fit: "cover";` |  |
| `in property <bool> show-badges: true;` |  |
| `in property <bool> lift: true;` | raise and grow the tile when focused |
| `in property <length> radius: root.st.radius;` |  |
| `out property <bool> dot-pulsing: root.game.running && root.st.motion > 0 && root.ph < 18.9;` | true while the dot timer runs: three pulses (about 8.5 s), then the dot rests |
| `out property <length> ring-w: Math.max(2px, root.st.font * 0.15);` | widths of the ring, the progress bar and the running dot's border, from the text size (`st.u` is a different unit in every theme) |
| `out property <length> bar-h: Math.max(3px, root.st.font * 0.25);` |  |
| `out property <length> dot-border: Math.max(1px, root.st.font * 0.1);` |  |

### `HeroBackdrop`

The big background of a selected-game view: the hero (or the pre-blurred copy), crossfading when the game changes, with a scrim so text on top stays readable. Slint 1.19 has `backdrop-blur` (Skia and femtovg draw it, the software renderer does not; costly), but `blur` is the image Rust prepared (`MediaSet.hero-blur`).

| Member | Note |
|---|---|
| `in property <image> hero;` |  |
| `in property <image> blur;` |  |
| `in property <bool> use-blur: false;` |  |
| `in property <color> base: #15161b;` |  |
| `in property <color> scrim: #15161b;` | colour of the left and bottom scrims |
| `in property <float> scrim-strength: 0.9;` |  |
| `in property <float> motion: 1.0;` |  |
| `in property <length> parallax-x: 0px;` |  |
| `in property <length> parallax-y: 0px;` |  |

### `VideoSurface`

Draws the host's video frame in the slot's rectangle, fading in over the still image (`fallback`) as `fade` goes 0 to 1. Without a video it is just the still.

| Member | Note |
|---|---|
| `in property <image> frame;` |  |
| `in property <image> fallback;` |  |
| `in property <float> fade: 0.0;` |  |
| `in property <bool> active: false;` |  |
| `in property <string> fit: "cover";` | "cover" / "contain" |
| `in property <length> radius: 0px;` |  |

### `RowControl`

A small pointer control drawn on a focused or hovered row: Reset, Clear, Rename, Delete (spec 6, review 3 ux-5). The keys X and Y do the same on the pad; this is the mouse's way.

| Member | Note |
|---|---|
| `in property <string> label;` |  |
| `in property <string> a11y;` | what tests and screen readers find it by ("Reset: env/WINEDEBUG") |
| `in property <bool> danger: false;` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `callback clicked();` |  |

### `TabStrip`

The tab strip of the Library (`Library.tabs`): every tab has the same width, so with 40 or more categories the strip slides and the active tab is always whole in view (ledger r12-BT-15). `pill` draws capsules (Handheld look), else an underline. A click calls `picked(index)`.

| Member | Note |
|---|---|
| `in property <[Collection]> tabs;` |  |
| `in property <int> active: 0;` | the active tab (Library.active-tab) |
| `in property <bool> focused: false;` | the strip has the focus (zone `top`): the active tab draws the focus colour |
| `in property <bool> pill: false;` |  |
| `in property <bool> uppercase: false;` |  |
| `in property <length> tab-w: root.st.font * 9;` |  |
| `in property <length> gap: root.st.font * 0.4;` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `callback picked(int);` |  |
| `out property <int> cur: NavMath.clamp-index(root.active, root.tabs.length);` | the active tab really drawn (`active` kept inside the list) |
| `out property <length> offset: Math.max(0px, Math.min(root.cur * root.pitch + root.tab-w / 2 - root.width / 2, root.tabs.length * root.pitch - root.gap - root.width));` | how far the row is slid left: the active tab is centred where it can be, and the row never slides past its first or last tab |

### `RunnerMark`

The runner mark of a focused or hovered tile and of the game page (spec 6.5): the theme's glyph for the runner when it has one, next to the text chip; the chip alone when it has none, never a blank. The glyph is labelled "Runner: <id>".

| Member | Note |
|---|---|
| `in property <string> runner;` |  |
| `in property <string> label;` |  |
| `in property <image> glyph;` |  |
| `in property <bool> has-glyph: false;` |  |
| `in property <length> glyph-size: root.st.font * 1.6;` |  |
| `in property <length> max-w: 0px;` | the widest the mark may be (the chip's label is elided); 0 for no limit |
| `in property <WStyle> st: WDefaults.dracula;` |  |

### `BadgeSlot`

A row of badges for one slot (spec 6.11, 7.5): the badges whose `scope` matches (`tile` or `page`; '' and `both` match either), in the order Rust sends them (by importance), at most `slots`, then a "+n" pill for the rest. `round` draws small circles with the first letter of the label, or a short `value` (two characters at most) as it is (icon-style looks). The colour is `color-token` when set (through `token-color`, which the screen binds to `Lco.token-color`), else the semantic `tone`; the text is the style's text or text-on-accent, whichever reads on that colour (`ink-on`). A badge with `progress >= 0` has a thin bar under its pill (labelled "Badge progress: <key>"). An unknown key is a plain pill. `vertical` stacks the pills (a narrow tile) and `max-w` elides a pill's label at that width.

| Member | Note |
|---|---|
| `in property <[Badge]> badges;` |  |
| `in property <int> slots: 2;` |  |
| `in property <string> scope: "tile";` | "tile" / "page" |
| `in property <bool> round: false;` |  |
| `in property <bool> vertical: false;` | stack the pills top to bottom instead of left to right |
| `in property <length> max-w: 0px;` | the widest a pill may be (its label is elided); 0 for no limit |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `pure callback token-color(string) -> color;` |  |
| `out property <int> in-scope-count: Math.round(rk.preferred-height / 1px);` | badges in scope (counted over the whole list, TB-27: `rk` has one row per badge, 1 px high when the badge is in scope, so its height is the count), and how many the "+n" pill stands for |
| `out property <int> more: Math.max(0, root.in-scope-count - root.slots);` |  |
| `out property <int> shown: Math.min(root.slots, root.in-scope-count);` | the badges drawn (at most `slots`) |
| `pure function in-scope(b: Badge) -> bool;` |  |
| `pure function tone-color(t: string) -> color;` |  |
| `pure function face-of(b: Badge) -> color;` |  |
| `pure function initial(s: string) -> string;` | the first letter of `s` (upper case) for a round badge: Latin letters and digits; '' for any other first character (Slint has no substring), which the pill then shows clipped |
| `pure function short-of(b: Badge) -> string;` | the round text of a badge: a short value as it is, else the first letter of its name |

### `ManageList`

The rows of an organizer page (`Manage`: tags, statuses or custom fields, spec 6.9 and 6.12): the "New ..." row first (when `can-add`), then one row per item with its detail, game count (an em dash while not counted), error, and its flag control ("Counts as finished", "Show in filters"), which the pointer toggles. Keys: A on New calls `added`, A on a row `edited(id)` (Rust opens the row menu, the same as Menu), X `renamed(id)`, Menu `edited(id)`, B `cancelled`. Menu on the New row calls `undo-menu` (after the last row was deleted the New row is all that is left, and the zone's Undo must stay reachable, spec 6.0 rule 3).

| Member | Note |
|---|---|
| `in property <[ManagedItem]> items;` |  |
| `in property <string> add-label;` |  |
| `in property <bool> can-add: true;` |  |
| `in-out property <int> current: 0;` |  |
| `in property <int> selected: 0;` | the app's selected row, an index of `items` (Manage.selected): when the app changes it the focus moves to that row (the New row comes first, so the row is `selected + 1` with it) |
| `in property <length> row-h: root.st.font * 3.4;` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `out property <bool> has-focus: fs.has-focus;` |  |
| `out property <int> cur: NavMath.clamp-index(root.current, root.n);` | the row really focused (a shorter list after a delete keeps the index, clamped; spec 6.0) |
| `out property <string> cur-id: root.cur < root.head ? "new" : root.items[root.cur - root.head].id;` | the id of the focused row ("new" for the New row) |
| `callback added();` |  |
| `callback edited(string);` |  |
| `callback renamed(string);` |  |
| `callback undo-menu();` |  |
| `callback flag-set(string, bool);` |  |
| `callback cancelled();` |  |
| `callback view();` |  |
| `callback guide();` |  |
| `callback moved(int);` | the focused row really changed by a key (Up, Down, Home, End): a theme plays `Lco.sound("move")` from it. Not when the list opens or the app moves the focus, not for the pointer, not at an end (6a gate, record M5-o3) |
| `public function take-focus();` |  |
| `function act();` |  |

### `CollectionList`

The rows of the Categories page (spec 6.3): the fixed rows first (`head`: New category, New smart playlist, Tags, Statuses, Custom fields, as `Choice`s the screen makes), then every collection (`Library.collections`) with a section caption where the section changes (Built-in, Categories, Smart playlists; Rust sends them in that order). Keys: A runs a head row (`head-activated(id)`) or opens a collection (`opened(id)`), X renames a collection that can be renamed, Menu opens a category's or playlist's menu (`menu(id)`); on a built-in or a head row Menu calls `undo-menu` (Rust opens it only while an undo is pending, spec 6.0 rule 3). With no category or playlist of the user's (every item is built in) the list ends with `empty-text` (6.3).

| Member | Note |
|---|---|
| `in property <[Choice]> head;` |  |
| `in property <[Collection]> items;` |  |
| `in-out property <int> current: 0;` |  |
| `in property <length> row-h: root.st.font * 3.6;` |  |
| `in property <string> builtin-title: "Built-in";` |  |
| `in property <string> categories-title: "Categories";` |  |
| `in property <string> playlists-title: "Smart playlists";` |  |
| `in property <string> empty-text: "No categories yet. Create one to group your games.";` | the line under the list while the user has no category or playlist (6.3 "Empty states") |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `out property <bool> has-focus: fs.has-focus;` |  |
| `out property <bool> none-own: root.items.length == 0 \|\| root.items[root.items.length - 1].builtin;` | no category or playlist of the user's: Rust sends the built-in rows first, so the last row tells (6.3) |
| `out property <int> cur: NavMath.clamp-index(root.current, root.n);` |  |
| `out property <string> cur-id: root.cur < root.head.length ? root.head[root.cur].id : root.items[root.cur - root.head.length].id;` | the id of the focused row (a head row's Choice.id or a collection id) |
| `callback head-activated(string);` |  |
| `callback opened(string);` |  |
| `callback renamed(string);` |  |
| `callback menu(string);` |  |
| `callback undo-menu();` |  |
| `callback cancelled();` |  |
| `callback view();` |  |
| `callback guide();` |  |
| `callback moved(int);` | the focused row really changed by a key (Up, Down, Home, End): a theme plays `Lco.sound("move")` from it. Not when the list opens or the app moves the focus, not for the pointer, not at an end (6a gate, record M5-o3) |
| `public function take-focus();` |  |
| `pure function section(c: Collection) -> string;` |  |
| `function act();` |  |
| `function open-menu();` |  |

### `ChoiceIndex`

The index of the choice whose id is `id` in `items`, or -1, over the whole list (no loop in Slint; `NavMath.index-of-choice` looks at the first 16 only): each choice is a zero-high row `index + 1` px wide when it matches, and a vertical layout is as wide as its widest row. Place it anywhere (it has no size and draws nothing) and read `index`.

| Member | Note |
|---|---|
| `in property <[Choice]> items;` |  |
| `in property <string> id;` |  |
| `out property <int> index: Math.round(vl.preferred-width / 1px) - 1;` |  |

### `RuleList`

The rule editor (spec 6.10): the rows Name, Sort and Limit, then the rule tree (`Rules.nodes`, flat, pre-order, indented by `depth`; nodes[0] is the root group), then Save. A on Name, Sort and Limit asks Rust for the entry (`set-name`, `edit-sort`, `edit-limit`); A on a group steps its mode (all, any, none, all), A on a leaf starts the field, operator, value chain (`pick-field`); A on Save saves when it can. Menu opens the row menu of a group or a leaf only (`menu(id)`). The rows are labelled "Row: name", "Row: sort", "Row: limit", "Row: <node id>" and "Row: save". LB and RB (PageUp, PageDown) call `page(-1)` and `page(1)`: 6.0 gives them no use here, and a look whose top level is `Nav.roots` changes the root with them (6.10 item 6). A deleted node leaves the focus on its parent group row (spec 6.0): the list remembers the node whose menu the user opened (Menu or a right-click); when the node count then drops by exactly that node's subtree (the node and everything under it) while the focus is still on its row, the focus goes to the last earlier node one level up. (Node ids are tree paths: the next sibling takes a deleted node's id, so the id cannot tell a deleted node.)

| Member | Note |
|---|---|
| `in property <string> name;` |  |
| `in property <string> sort-text;` |  |
| `in property <int> limit;` |  |
| `in property <[RuleNode]> nodes;` |  |
| `in property <bool> can-save;` |  |
| `in property <string> error;` |  |
| `in-out property <int> current: 0;` |  |
| `in property <length> row-h: root.st.font * 3.2;` |  |
| `in property <length> indent: root.st.font * 1.6;` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `out property <bool> has-focus: fs.has-focus;` |  |
| `out property <int> cur: NavMath.clamp-index(root.current, root.n);` |  |
| `out property <string> cur-id: root.cur == 0 ? "name" : root.cur == 1 ? "sort" : root.cur == 2 ? "limit" : root.cur == root.n - 1 ? "save" : root.nodes[root.cur - 3].id;` | "name" / "sort" / "limit" / "save" / the focused node's id |
| `callback set-name();` |  |
| `callback edit-sort();` |  |
| `callback edit-limit();` |  |
| `callback set-mode(string, string);` |  |
| `callback pick-field(string);` |  |
| `callback save();` |  |
| `callback menu(string);` |  |
| `callback cancelled();` |  |
| `callback guide();` |  |
| `callback page(int);` | LB (-1) or RB (+1) |
| `callback moved(int);` | the focused row really changed by a key (Up, Down, Home, End): a theme plays `Lco.sound("move")` from it. Not when the list opens or the app moves the focus, not for the pointer, not at an end (6a gate, record M5-o3) |
| `public function take-focus();` |  |
| `function note();` |  |
| `pure function next-mode(m: string) -> string;` |  |
| `pure function mode-text(m: string) -> string;` |  |
| `function act-at(i: int);` |  |
| `function menu-at(i: int);` |  |

### `PropsList`

The rows of a Properties page (spec 6.2, 7.1): every `FormRow` kind of 1.1 and 1.2. A value comes from `text` (Rust formats it); a toggle draws a switch; an `unset` row draws an em dash and no control position; an `inherited` row is dimmed with where it comes from; a dirty row has a dot (a `pairs` row too, before its label; labelled "Dirty: <row id>"); an error is a red line; an `info` row is one dimmed text over the row's whole width, wrapped (the row grows to fit it). A `pairs` row lists its pairs (one focus stop each) and ends with "Add variable". The last row is Save (`save-label`, "Save (2 changes)") when the form has one; a disabled Save takes the focus only when no row can, and a Save that turns disabled under the focus (a save went through) passes it to the last enabled row above (spec 6.0). Keys: Up and Down move (through the pairs of a pairs row too), Up on the first row is `up-edge` (the page strip), Left and Right step toggles (Left off, Right on), choices of up to 8 entries, numbers, sliders and ratings and do nothing on any other row (text, path, secret, button, link, a pair, Save), A edits or steps, X resets the row (`reset(id)`, Reset on a Lutris row, Clear on an Organize row), Y on a pair opens its menu (`pair-menu(pair id)`), Menu saves (`saved`), LB and RB change the page. The pointer: a click acts like A; on the focused or hovered row a Reset or Clear control calls `reset(id)`; a right-click on a pair opens its menu and does nothing else anywhere (never Save).

| Member | Note |
|---|---|
| `in property <[FormRow]> rows;` |  |
| `in property <string> save-label;` |  |
| `in property <bool> can-save;` |  |
| `in property <bool> organize: false;` | the page is the Organize page: the row control says "Clear" (else "Reset") |
| `in property <string> add-pair-label: "Add variable";` |  |
| `in-out property <int> current: 0;` |  |
| `in-out property <int> pc: 0;` | the pair focused inside a pairs row (pairs.length = the "Add variable" line) |
| `in property <length> row-h: root.st.font * 3.0;` |  |
| `in property <length> label-w: root.st.font * 16;` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `out property <bool> has-focus: fs.has-focus;` |  |
| `out property <int> cur: root.current == root.rows.length && root.has-save ? root.current : (NavMath.row-focusable(root.rows[root.current]) ? root.current : (root.rows.length > 0 && NavMath.row-focusable(root.rows[NavMath.first-row(root.rows)]) ? NavMath.first-row(root.rows) : (root.has-save ? root.rows.length : 0)));` | the row really focused: `current` when it can take the focus, else the first row that can (rows arrive late), else the Save row |
| `function leave-disabled-save();` |  |
| `out property <bool> on-save: root.has-save && root.cur == root.rows.length;` |  |
| `out property <string> cur-id: root.on-save ? "save" : root.r.id;` | the focused row's id, and the focused pair's id ("" when not on a pair) |
| `out property <string> cur-pair: root.on-pairs && root.pcur < root.r.pairs.length ? root.r.pairs[root.pcur].id : "";` |  |
| `callback activate(string);` |  |
| `callback set-flag(string, bool);` |  |
| `callback step(string, int);` |  |
| `callback reset(string);` |  |
| `callback add-pair(string);` |  |
| `callback edit-pair(string, string);` |  |
| `callback pair-menu(string);` |  |
| `callback saved();` |  |
| `callback page(int);` |  |
| `callback up-edge();` |  |
| `callback cancelled();` |  |
| `callback guide();` |  |
| `public function take-focus();` |  |
| `pure function resettable(x: FormRow) -> bool;` | can the row be reset or cleared: a value the game file (or the Organize store) holds |
| `pure function row-height(x: FormRow) -> length;` |  |
| `function act();` | A (and a click): edit the row, flip a toggle (an unset one turns on), step a short choice; on the Organize page a choice (status, enum) opens the form's picker (6.2) |
| `function lr(d: int);` | Left (-1) and Right (+1): step the rows that have steps; nothing anywhere else (6.2) |
| `function move(d: int);` |  |
| `function go(i: int, from-below: bool);` |  |

### `FilterPanes`

The filter panel (layer `filter`, spec 6.7): four panes, Sort, Group, Filter, Presets, one shown at a time; LB and RB (and a click on a pane title) change the pane, never past the ends. Sort and Group are one-of lists (zone `filter-oneof`), Filter lists the facets and the row "Save as playlist" (zone `filter-sections`), A on a facet goes one level down to its values (zone `filter-values`, A cycles off, include, exclude) or, for a ranged facet, to the stepper (zone `filter-range`, Left and Right move the active end, A switches ends); B goes back up, B on the top level and Select anywhere close the panel. Presets (zone `presets`): "Save changes to <name>" first while the filter has drifted (`dirty`), "Save current as preset", then the presets (name, summary, count); A applies, X renames, Y deletes, Menu asks for the Undo menu; each preset row has Rename and Delete controls for the pointer. While the filter differs from the applied preset a "Modified" marker sits beside the pane titles (6.7). Chips of the active filters sit on top; a click on one removes it.

| Member | Note |
|---|---|
| `in-out property <int> pane: 2;` |  |
| `in property <[Choice]> sorts;` |  |
| `in property <string> sort;` |  |
| `in property <bool> sort-desc;` |  |
| `in property <[Choice]> group-modes;` |  |
| `in property <string> group-by;` |  |
| `in property <[Facet]> facets;` |  |
| `in property <[FilterChip]> chips;` |  |
| `in property <[Preset]> presets;` |  |
| `in property <string> active-id;` |  |
| `in property <bool> dirty;` |  |
| `in property <length> row-h: root.st.font * 2.8;` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `out property <bool> has-focus: fs.has-focus;` |  |
| `out property <string> level: "list";` | "list" / "values" / "range" |
| `out property <string> zone: root.level == "values" ? "filter-values" : root.level == "range" ? "filter-range" : root.p == 3 ? "presets" : root.p == 2 ? "filter-sections" : "filter-oneof";` | the zone of the focus, for Nav.zone |
| `in-out property <int> current: 0;` |  |
| `in-out property <int> vcur: 0;` |  |
| `in-out property <int> end: 0;` | the active end of a range: 0 from, 1 to |
| `callback set-sort(string);` |  |
| `callback toggle-sort-dir();` |  |
| `callback set-group(string);` |  |
| `callback cycle-facet(string, string);` |  |
| `callback clear-facet(string);` |  |
| `callback search-facet(string);` |  |
| `callback set-range(string, float, float);` |  |
| `callback save-as-playlist();` |  |
| `callback remove-filter(string);` |  |
| `callback apply-preset(string);` |  |
| `callback save-new();` |  |
| `callback overwrite(string);` |  |
| `callback rename-preset(string);` |  |
| `callback delete-preset(string);` |  |
| `callback undo-menu();` |  |
| `callback closed();` |  |
| `callback moved(int);` | the focused row really changed by a key: a row of a pane (Up, Down, Home, End), another pane (LB, RB) or a value of a facet. A theme plays `Lco.sound("move")` from it. Not when the panel opens or a level opens or closes, not for the pointer, not at an end (6a gate, record M5-o3) |
| `public function take-focus();` |  |
| `public function open-pane(p: int);` | open on a pane: resets the level and the cursor |
| `out property <int> cur: NavMath.clamp-index(root.current, root.n);` |  |
| `out property <int> vc: NavMath.clamp-index(root.vcur, root.f.values.length);` |  |
| `pure function on-value(v: FacetValue) -> bool;` | a value that is included or excluded |
| `pure function state-of(v: FacetValue) -> string;` |  |
| `pure function sort-index() -> int;` |  |
| `pure function group-index() -> int;` |  |
| `pure function first-row() -> int;` |  |
| `function switch(d: int);` |  |
| `function act();` |  |
| `function clear();` |  |
| `function lr(d: int);` |  |
| `function back();` |  |

### `GroupedRows`

A grouped library view (spec 6.8): one header per section (`Library.groups`), then that section's games in a row. The focus is a header (zone `group-header`: A collapses or expands it, `toggled(id)`) or a game (zone `grid`: Left and Right move, A opens it, Menu opens its menu, the pointer's hover selects it through `selected(section id, key)`). Down goes from a header to its games and from the games to the next section's games (its header when it is collapsed); Up goes from the games to their header and from a header to the previous section's games; Up on the first header is `up-edge`. LT and RT (Home, End) jump to the previous or next group header. A collapsed section shows its header with its count and no games. The focused game's name is drawn elided under its tile (never a scrolling marquee: a long name stays inside the tile's room). Badges are the look's slot (7.5), not the tile's own stack: a `BadgeSlot` of scope tile with `badge-slots` slots and a "+n" pill, on every tile or on the focused one (`badge-every-tile`). The runner mark of the focused game sits under the tile next to its name (`mark-at: "under"`) or inset on the tile ("top-right", "bottom-right", "bottom-left"), as the look draws it (7.4). The focus comes back to (`want-section`, `want-key`) whenever the theme binds them to `Library.selected-section` and `Library.selected.game.key` (6.8): after a return from the game page or a reload, and when the app moves the selection; with no section id the first game of that key is taken. perf (guide "Long lists"): a section far from the view keeps only an empty rectangle of its height in the layout; its header and tiles are built while it is within one viewport of the visible area, and its tiles are a slot window over the games that can be in view plus two on each side. Bound to `Library.selected-section-index` and `selected-in-section` (API 1.3), `want-section-index` and `want-in-section` find the selected game wherever it is; without them the view finds the section, and the game only when its tile is built.

| Member | Note |
|---|---|
| `in property <[Section]> sections;` |  |
| `in property <length> tile-w: root.st.font * 9;` |  |
| `in property <length> tile-h: root.st.font * 12;` |  |
| `in property <length> header-h: root.st.font * 2.4;` |  |
| `in property <bool> caps: false;` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `in-out property <int> sec: 0;` |  |
| `in-out property <int> idx: 0;` |  |
| `in-out property <bool> on-header: false;` |  |
| `out property <bool> has-focus: fs.has-focus;` |  |
| `out property <string> zone: root.on-header ? "group-header" : "grid";` |  |
| `out property <int> ci: NavMath.clamp-index(root.idx, root.s.games.length);` |  |
| `out property <string> cur-key: root.on-header \|\| !root.games-open ? "" : root.s.games[root.ci].key;` | the selected game's key ("" on a header) |
| `in property <bool> runner-mark: true;` | draw the runner mark of the focused game (6.5): under the tile, or inset on it |
| `in property <string> mark-at: "under";` | "under" / "top-right" / "bottom-right" / "bottom-left" |
| `in property <int> badge-slots: 2;` | the badge slot of each tile (7.5): how many badges, round icons or pills, on every tile or only on the focused one; 0 slots draws no badges |
| `in property <bool> badge-round: false;` |  |
| `in property <bool> badge-every-tile: false;` |  |
| `in property <bool> badges-need-source: false;` | draw only the badges that carry the 1.2 `source` (a 1.1 app's badges have none; base's decision TB-14) |
| `pure callback token-color(string) -> color;` |  |
| `in property <string> want-section;` | where the app's selection is (Library.selected-section, Library.selected.game.key) |
| `in property <string> want-key;` |  |
| `in property <int> want-section-index: -1;` | perf: where the app's selection is, as indices into `sections` and into that section's `games` (Library.selected-section-index and Library.selected-in-section); -1 = not known. The focus moves there when the game at those indices has `want-key` (stale indices are ignored); with -1 it goes to the section named `want-section`, onto `want-key` when that tile is built, else onto the section's first game |
| `in property <int> want-in-section: -1;` |  |
| `pure callback runner-glyph(string) -> image;` | the runner glyph of a runner id, from the theme's icon table; an empty image (the default) draws the text chip alone |
| `callback toggled(string);` |  |
| `callback selected(string, string);` |  |
| `callback activated(string, string);` |  |
| `callback menu(string);` |  |
| `callback option();` |  |
| `callback search();` |  |
| `callback view();` |  |
| `callback tab(int);` |  |
| `callback cancelled();` |  |
| `callback guide();` |  |
| `callback up-edge();` |  |
| `callback stepped(string);` | the focus really moved by a key (a theme plays `Lco.sound` from it): "move" for a step, "scroll" for a jump to the previous or next section (Home, End); nothing when it stayed |
| `public function take-focus();` |  |
| `public function restore(section-index: int, game-index: int);` | put the focus on game `game-index` of section `section-index` (the app's selection) |
| `function report();` |  |
| `function go-sec(i: int, header: bool);` |  |
| `pure function in-reach(y: length, h: length) -> bool;` | perf: a section at [y, y + h) of the content is built while it is within one viewport of the visible area, where the view is now (in its glide); a far restore lands at once (`snapping`) |
| `function restore-wanted();` |  |
| `function to-named(i: int);` | with -1 indices: the section named `want-section` takes the focus on its first game (a built tile with `want-key` then takes it, below); a section with no game shown is left alone |
| `function step(dir: string);` |  |

### `HintBar`

The button prompts of the current zone: `Input.hints` drawn with glyphs of the active pad. A hint that does not fit whole in the bar's width is not drawn, nor the ones after it (base's rule), so a bar that ends where the theme's next element starts never runs under it.

| Member | Note |
|---|---|
| `in property <[Hint]> hints;` |  |
| `in property <string> glyph-set: "xbox";` |  |
| `in property <string> device: "pad";` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `in property <bool> without-guide: false;` | the guide button's hint ("Main menu") takes no room and is not drawn: for a theme whose bar has its own "Main menu" group that a click opens (phase 4 spec 6.6), as base's has, so the label is not shown twice |

### `ToastStack`

Notifications, newest at the bottom. They never take keys. The stack is 24 text heights wide; with `max-w` set it is as wide as its widest toast (text and action) up to `max-w`, so a long text such as the hide toast of spec 6.6 ("<name> hidden. Find it in Main menu > Hidden games") is shown whole where the window has room.

| Member | Note |
|---|---|
| `in property <[ToastItem]> items;` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `in property <length> max-w: 0px;` | 1.2: the widest the stack may grow to fit its toasts; 0 keeps the fixed width |
| `callback activated(string);` | 1.2: a click on a toast that has an action (`action-label`, "Undo"): the theme calls `Toasts.activate(id)`. A toast takes no key (spec 6.6); a toast with no action is not clickable |
| `out property <length> text-font: Math.max(root.st.min-text, root.st.font * 0.92);` | the sizes of the toast's text and action label, each at least the text floor (the tests read them) |
| `out property <length> action-font: Math.max(root.st.min-text, root.st.font * 0.9);` |  |

### `DialogShell`

A modal question or message. Left/Right (or Up/Down) pick a button, Return answers, Escape answers with the cancel button. `spec.default-index` starts selected (Cancel for dangerous questions, chosen by Rust), the danger button is drawn red.

| Member | Note |
|---|---|
| `in property <DialogSpec> spec;` |  |
| `in property <string> glyph-set: "xbox";` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `in-out property <int> selected: 0;` |  |
| `out property <bool> has-focus: fs.has-focus;` |  |
| `out property <int> sel: NavMath.clamp-index(root.selected, root.spec.buttons.length);` | the button really selected (`selected` kept inside the buttons) |
| `callback responded(int);` |  |
| `public function take-focus();` |  |

### `TextEntryBox`

The text field of the keyboard layer: title, the text (already masked by Rust for secrets), a blinking caret, the placeholder when empty, and the validation message. The caret sits after the first `cursor` characters: Slint cannot cut a string, so the host passes those characters as `before-cursor` (the text is measured up to there). With `cursor` -1 (the default) the caret is at the end of `value`. Text wider than the box slides left so the caret stays visible; the start fades out. The blink timer runs only while `shown`, so a layer that is always instantiated but hidden does not wake the app, and it stops about 10 s after the box opened or its text or cursor last changed, with the caret on (GTK's cursor-blink-timeout, 10 s by default; design only), so an open box that nobody types in does not keep the app awake (phase 6a: ambient motion is finite).

| Member | Note |
|---|---|
| `in property <string> title;` |  |
| `in property <string> value;` |  |
| `in property <string> placeholder;` |  |
| `in property <string> error;` |  |
| `in property <int> cursor: -1;` | 1.1: TextEntry.cursor (characters before the caret); -1 = at the end of `value` |
| `in property <string> before-cursor;` | 1.1: TextEntry.before-cursor (the text before the caret, masked like `value`) |
| `in property <bool> shown: true;` | the box is on screen; the caret timer stops while it is not |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `out property <bool> caret-on: root.blink \|\| !root.blinking;` | the caret is on (blinks with a slow timer while motion is on, steady with motion 0 and once the blink has stopped) |
| `out property <length> caret-right: root.caret-x - root.shift + 2px + root.caret-w;` | where the caret's right edge is, measured from the left edge of the clipped text area (tests compare it with the clip width, `width - 2 * pad`) |
| `out property <length> clip-w: root.width - 2 * root.pad;` |  |
| `out property <length> caret-x: root.value == "" ? 0px : max(0px, mark.preferred-width - bar.preferred-width);` |  |
| `out property <length> shift: Math.max(0px, root.caret-x - root.inner-w);` |  |

### `OskGrid`

The on-screen keyboard: rows of keys from `TextEntry.keys`. Arrows move across keys of different widths, Return presses, and the console keys do the common things: F2 backspace, F3 space, Menu done, PageUp/PageDown cursor left/right, Home shift, End symbols page. Printable physical keys are reported as `typed(text)`. Press and typing go out as callbacks the theme forwards to `TextEntry.press` and `TextEntry.type`.

| Member | Note |
|---|---|
| `in property <[OskRow]> rows;` |  |
| `in property <string> page: "alpha";` | TextEntry.page: "alpha" / "symbols" / "numeric" |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `in property <string> device: "pad";` | Input.last-device: with a keyboard, Return means done and Home and End are not shift and symbols; with a pad, Return presses the focused key |
| `in-out property <int> key-row: 0;` |  |
| `in-out property <int> key-col: 0;` |  |
| `in property <bool> multiline: false;` | 1.2: TextEntry.multiline: a keyboard Return types a newline ("enter"); Menu commits |
| `out property <bool> has-focus: fs.has-focus;` |  |
| `callback pressed(string);` |  |
| `callback typed(string);` |  |
| `callback cancelled();` |  |
| `callback up-edge();` | 1.2: Up on the top key row (a fresh press): the theme moves to the suggestions above the keys |
| `callback moved(int, int);` | the focused key really changed by an arrow key (its row and column): a theme plays `Lco.sound("move")` from it. Not when the keyboard opens or the app moves the focus, not at an edge, not for a keyboard's Left and Right (they move the text cursor) (6a gate, record M5-o3) |
| `public function take-focus();` |  |
| `function press-current();` |  |
| `function vmove(d: int);` |  |

### `Figure`

A figure on the floor: `center-x` and `feet-y` are where it stands in the parent, `body` is its height from the soles to the top of the head. It carries its floor shadow and its mirror image with it. Where figures are switched off or cannot be drawn it shows a plain outline of a person. It costs nothing while it cannot be seen (its picture is asked for only when it is drawn).

| Member | Note |
|---|---|
| `in property <string> place: "main";` | a name of your own; two figures on the screen need two names |
| `in property <string> figure: "me";` | an AvatarPreset's id ("me" / "preset:<id>" / "past:<n>" / "file:<id>") / "try:<row>=<choice>" (1.9) |
| `in property <string> view: "body";` | "body" / "back"; for "head" (a square picture) set the width and height yourself |
| `in property <length> center-x: 0px;` |  |
| `in property <length> feet-y: 0px;` |  |
| `in property <length> body: 424px;` | 1.9: the default is 424 logical pixels, whatever `Lco.px` says: a look that scales its design passes `424 * Lco.px` itself |
| `in property <color> outline: #1c1f19;` | the stand-in's colour; transparent = none |
| `out property <bool> real: root.figure != "me" \|\| Avatar.available;` | 1 = the picture, 0 = the stand-in |

### `Keycap`

| Member | Note |
|---|---|
| `in property <string> label;` |  |
| `in property <length> size: 28px;` |  |
| `in property <int> wide: 1;` | width in key units (1 = square) |
| `in property <bool> focused: false;` |  |
| `in property <bool> active: false;` |  |
| `in property <bool> enabled: true;` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `in property <color> face: root.st.surface-raised;` |  |
| `in property <color> face-active: root.st.accent-2;` |  |
| `in property <color> text-color: root.st.text;` |  |
| `in property <color> ring: root.st.accent;` |  |
| `in property <float> motion: root.st.motion;` |  |

### `Glyph`

| Member | Note |
|---|---|
| `in property <string> glyph;` |  |
| `in property <string> set: "xbox";` |  |
| `in property <string> device: "pad";` |  |
| `in property <length> size: 28px;` |  |
| `in property <WStyle> st: WDefaults.dracula;` |  |
| `in property <color> text-color: #1b1d2a;` | the ink of the letters and shapes on the face buttons: the faces are fixed pastel colours, so the ink is fixed dark (the style's text-on-accent is white in the light style) |
| `out property <length> view-mark-w: root.size * 0.42;` | the colour of the face button's disc (fixed per pad family; tests check the ink against it) size of each of the two rectangles of the Select (View) symbol |
| `out property <length> view-mark-h: root.size * 0.34;` |  |
| `out property <length> view-mark-x1: root.width / 2 - root.size * 0.34;` | where the two rectangles start, inside the plate (the second is drawn over the first) |
| `out property <length> view-mark-y1: root.size * 0.5 - root.size * 0.26;` |  |
| `out property <length> view-mark-x2: root.width / 2 - root.size * 0.08;` |  |
| `out property <length> view-mark-y2: root.size * 0.5 - root.size * 0.08;` |  |
| `out property <color> face-color: root.ns ? #cfd2e0 : root.ps ? (g == "a" ? #8fb4ff : g == "b" ? #ff8f9a : g == "x" ? #f2a0d0 : #86e0b0) : (g == "a" ? #50fa7b : g == "b" ? #ff5555 : g == "x" ? #8be9fd : #f1fa8c);` |  |
| `pure function shoulder-text(k: string) -> string;` |  |

### `Spring`

A number that follows `target`, two ways. Both keep their speed when the target changes in flight, end exactly on it and then ask for no frame. `settle` 0 ms or `scale` 0 (reduced motion) jumps in both. - accel 0 (default): a critically damped spring, 95 % there after `settle`. - accel above 0: full acceleration, then full braking, in units per second squared (`Drive`): how the old consoles move. Times, two ways: give the ready times of `Motion` (Motion.move ...) and leave `scale` alone, or give your own numbers and `scale: Motion.scale`, the user's motion setting: the whole move then takes `scale` times as long.

| Member | Note |
|---|---|
| `in property <float> target;` |  |
| `in property <duration> settle: 200ms;` |  |
| `in property <float> accel: 0;` |  |
| `in property <float> brake: root.accel;` |  |
| `in property <float> end-speed: 0;` |  |
| `in property <duration> lead: 0ms;` |  |
| `in property <float> scale: 1;` |  |
| `out property <float> value: !root.moving ? root.goal : root.drive ? Drive.at(root.leg, root.t) : root.goal + (root.a + root.b * root.t) * Math.exp(-root.w * root.t);` |  |
| `out property <bool> moving;` |  |
| `out property <float> speed: !root.moving ? 0 : root.drive ? Drive.speed(root.leg, root.t) : (root.b - root.w * (root.a + root.b * root.t)) * Math.exp(-root.w * root.t);` |  |
| `public function jump(to: float);` | be there at once |
| `function retarget();` |  |

### `Stagger`

A staged entrance or exit. Coming: item 0 starts first, item n starts n * gap later, each takes `each`, or with `rate` above 0 each closes in as 1 - exp(-rate * seconds). Leaving: the last item goes first, `leave-speed` items a second. `at(n)` is 0..1. restart(), leave() and finish() may come at any moment; nothing waits. `each` 0 ms or `scale` 0 (reduced motion) = at once. Times: as in Spring.

| Member | Note |
|---|---|
| `in property <duration> each: 225ms;` |  |
| `in property <duration> gap: 100ms;` |  |
| `in property <float> rate: 0;` |  |
| `in property <float> leave-speed: 33;` |  |
| `in property <int> count: 6;` |  |
| `in property <float> scale: 1;` |  |
| `out property <bool> running;` |  |
| `out property <bool> gone;` | after leave(): nothing is there until restart() or finish() |
| `public function restart();` |  |
| `public function leave();` |  |
| `public function finish();` |  |
| `public function reset();` | put everything back, at rest |

### `Timeline`

A clock for a move made of several parts ("the names leave from 233 to 583 ms"). `at(from, to)` is 0 before, 1 after, and a straight line between; bend it with Ease. `scale` is the user's motion setting (Motion.scale): 0 = everything is there at once.

| Member | Note |
|---|---|
| `in property <duration> length: 1000ms;` |  |
| `in property <float> scale: 1;` |  |
| `out property <bool> running;` |  |
| `out property <duration> t: root.running ? Math.min(root.length / 1ms, (animation-tick() - root.t0) / 1ms / Math.max(0.01, root.scale)) * 1ms : root.played ? root.length : 0ms;` | time since play(), as designed; stands at `length` when it is over, at 0 ms before the first play() |
| `callback done();` |  |
| `public function play();` |  |
| `public function finish();` |  |
| `public function rewind();` |  |

### `Page`

The root of every screen of a theme. It takes the keys when its page or layer is on top and gives them back, does what B must do, and turns the key map into names: connect only those you use. Keys that a widget inside does not use arrive here.

| Member | Note |
|---|---|
| `in property <string> route;` | the route this screen draws; "" for a layer |
| `in property <string> page;` | a page of the theme's own ([screens] pages): its name; "" = the route itself |
| `in property <string> layer;` | the layer this screen draws; "" for a route |
| `in property <string> zone;` | what Nav.zone says while the keys are here; bind it when your page has several zones |
| `in property <bool> own-back: false;` | true: B calls back() instead of leaving |
| `in property <bool> own-shoulder: false;` | true: LB and RB call shoulder() instead of stepping through Nav.roots |
| `in property <bool> own-search: false;` | true: Y calls tertiary() instead of beginning the search; in a layer it always does. "/" and Ctrl+F stay the search on a page |
| `out property <bool> on-top: root.layer != "" ? Nav.layer == root.layer : root.here && Nav.layer == "none";` | the keys belong to this screen now |
| `out property <bool> leaving: root.layer == "" && Nav.leaving == root.route && Nav.leaving-page == root.page && !root.here;` | drawn while it plays its exit ([motion] leave_ms): no keys, no clicks |
| `out property <bool> repeating: false;` | the key that is being handled repeats because it is held: stop at an end instead of going round |
| `out property <int> age: 0;` | how many steps of about 10 ms since this screen was built, up to 20: `if page.age > 3 : MyBigGrid { }` spreads the building of a heavy page, so that the first picture of a move does not wait for it |
| `out property <float> shown: root.age > 0 && (root.layer != "" ? root.on-top : !root.leaving) ? 1 : 0;` | 0 to 1 while the page or the layer comes ([motion] page_ms, panel_ms), back to 0 while it leaves (leave_ms) |
| `callback left(); callback right(); callback up(); callback down();` |  |
| `callback activate();               // A;` |  |
| `callback secondary();              // X;` |  |
| `callback tertiary();               // Y, with own-search or in a layer;` |  |
| `callback options();                // Start: the context menu of the selected item;` |  |
| `callback view();                   // Select;` |  |
| `callback shoulder(int);            // LB -1, RB 1;` |  |
| `callback trigger(int);             // LT -1, RT 1;` |  |
| `callback back();                   // B, with own-back;` |  |
| `callback wheel(int);               // the pointer's wheel over this screen: up -1, down 1 (not where a list inside takes it);` |  |
| `callback focused();                // the keys came here;` |  |
| `public function lco-focus();` |  |

### `Ambient`

A clock for things that move for ever: ripples, a glint, a breathing light. `t` counts seconds, `fps` times a second, and stands still while nobody is there (Motion.idle) and under reduced motion: then it asks for no frame. `strength` goes from 1 to 0 within a second when it stops, and back: multiply the movement with it, and it comes to rest instead of freezing. One per look.

| Member | Note |
|---|---|
| `in property <bool> on: true;` |  |
| `in property <int> fps: 30;` |  |
| `out property <float> t: 0;` |  |
| `out property <float> strength: 0;` |  |

### `RowSlot`

One place in a `for r in row.slots` of DepthRow or Ladder. `i` is the item it shows now. It is the same item for as long as that can be seen, so what you draw from `i` is drawn once: put it into a child with `cache-rendering-hint: true`, and what moves or fades (place, opacity, a shade over the picture) on this element, outside that child.

| Member | Note |
|---|---|
| `in property <int> r;` | `r` of the `for`, and `first` and `slots` of the row |
| `in property <int> first;` |  |
| `in property <int> slots: 1;` |  |
| `out property <int> i: 0;` |  |
| `in property <string> label;` | for screen readers: the item's name, how many there are, and whether it is the chosen one |
| `in property <int> count;` |  |
| `in property <bool> chosen;` |  |
| `callback clicked();` | the pointer pressed this item (the row does nothing by itself: call row.go(slot.i), or activate) |

### `DepthRow`

A row going back into the room: every panel faces the viewer, the panels stand on one line to a vanishing point and the neighbours touch. Give it the front panel's rectangle and the vanishing point (right or left of it); it says where panel n is: n = 0 in front, 1 behind it, between 0 and -1 = leaving towards the viewer. It keeps only the panels alive that can be seen, at any length. Draw them so (in a Rectangle of their own, because z counts among the children of one element): Rectangle { width: 100%;  height: 100%; for r in row.slots : s := RowSlot { r: r;  first: row.first;  slots: row.slots;  property <float> n: row.n-of(s.i); z: -s.i;  visible: row.shown(s.i);  opacity: row.strength-of(s.i); x: row.x-of(n);  y: row.front-y;  width: row.panel-w;  height: row.panel-h; transform-origin: { x: 0px, y: 0px };  transform-translate-z: row.z-of(n);  transform-perspective: row.eye; transform-perspective-origin: { x: row.eye-x - self.x, y: row.vanish-y - self.y }; reflection-height: 57 * Lco.px;  reflection-opacity: 0.19;                   // a mirror image on the floor Rectangle { cache-rendering-hint: true;  MyFace { item: root.items[s.i]; } }  // drawn once, however the row moves if n < 0 : Rectangle { background: black.with-alpha(1 - row.dim-of(n)); } } } (Without perspective: x: row.left-of(n); y: row.top-of(n); width: row.panel-w * row.scale-of(n); ... then nothing can be cached.)

| Member | Note |
|---|---|
| `in property <int> count;` |  |
| `in-out property <int> current: 0;` | the chosen panel. It keeps its value while `count` is 0 (a list that is handed over empty and grows), and is put inside the list when the list is shorter |
| `in property <length> front-x: 96px;` |  |
| `in property <length> front-y: 248.1px;` |  |
| `in property <length> panel-w: 420px;` |  |
| `in property <length> panel-h: 320px;` |  |
| `in property <length> vanish-x: 1728.5px;` |  |
| `in property <length> vanish-y: 380.7px;` |  |
| `in property <length> pitch: root.panel-w;` | from one panel to the next on the front plane: smaller than panel-w = they overlap, larger = a gap |
| `in property <float> depth: 0;` | how much deeper each panel stands, as a part of the eye's distance. 0: worked out, so that the neighbours touch (that needs a vanishing point beside the panel; straight behind it give a number: 0.2) |
| `in property <length> view-w: 1280px;` | the width of the window: panels that start behind its edge are not built |
| `in property <int> max-ahead: 14;` | the most panels behind the front one (an ultrawide window could see many tiny ones), at most 16 |
| `in property <length> eye: 1003px;` | the viewer's eye, for x-of and z-of |
| `in property <length> eye-x: 640px;` |  |
| `in property <duration> settle: 200ms;` | how it moves: see Spring (`scale` too) |
| `in property <float> accel: 0;` |  |
| `in property <float> brake: root.accel;` |  |
| `in property <float> end-speed: 0;` |  |
| `in property <duration> lead: 0ms;` |  |
| `in property <float> scale: 1;` |  |
| `in property <float> fade-rate: 1;` | a panel that leaves towards the viewer has the strength (1 + fade-rate * n) ^ fade-power, and its picture is darker by 1 + dim-rate * n (0 = not darker): lay black over it at the opacity 1 - dim-of(n) |
| `in property <float> fade-power: 1;` |  |
| `in property <float> dim-rate: 0;` |  |
| `in property <duration> deal-each: 0ms;` | how the panels behind the front one come and go: see Stagger. deal-each 0 ms: they are just there |
| `in property <duration> deal-gap: 100ms;` |  |
| `in property <float> deal-rate: 0;` |  |
| `in property <float> fold-speed: 33;` |  |
| `callback moved(int);` | the current panel changed (play the sound here) |
| `out property <float> position: sp.value;` |  |
| `out property <bool> moving: sp.moving;` |  |
| `out property <bool> dealing: deal.running;` |  |
| `out property <float> k: root.depth > 0 ? root.depth : root.pitch / Math.max(root.panel-w / 8, root.left ? root.front-x - root.vanish-x : root.vanish-x - root.front-x - root.panel-w);` |  |
| `out property <int> ahead: Math.max(1, Math.min(Math.min(16, root.max-ahead), root.left ? (root.vanish-x >= -1px ? 16 : Math.ceil(((root.front-x + root.panel-w - root.vanish-x) / (-root.vanish-x) - 1) / root.k)) : (root.vanish-x <= root.view-w + 1px ? 16 : Math.ceil(((root.vanish-x - root.front-x) / (root.vanish-x - root.view-w) - 1) / root.k))));` | how many panels behind the front one can be seen |
| `out property <int> slots: root.ahead + 2;` |  |
| `out property <int> first: Math.max(0, Math.min(Math.floor(root.position) - 1, Math.max(0, root.count - root.slots)));` |  |
| `public function deal-out();` | the panels behind the front one come out one after another |
| `public function fold();` | they go back behind the front one, the farthest first |
| `public function folded();` | only the front one is there, at once (then deal-out() when the page has come) |
| `pure function missing(k: int) -> float;` | while they come or go, each panel stands behind the one in front of it, so the gaps add up (panels 1 to k of the deal) |
| `public function go(i: int) -> bool;` | go to panel i; true when the current panel really changed |
| `public function step(d: int) -> bool;` |  |
| `public function jump(i: int);` | be there at once, without a move and without moved() |

### `Ladder`

Names (or anything) on a line whose places, sizes and strengths come from a table by distance: NXE's channel names, a cross of icons, a wheel of letters. `entry(table, d)` reads a table between its entries. An item that has just been left has a d between 0 and -1: to give it a place of its own, begin the tables one earlier and ask with `d + 1`. Only `behind + 1 + ahead` items exist, at any length: for r in names.slots : s := RowSlot { r: r;  first: names.first;  slots: names.slots;  property <int> item: names.index-of(s.i);  property <float> d: names.d-of(s.i); ...one text at its largest size in a child with cache-rendering-hint, `transform-scale: names.entry(sizes, d)` on this element... }

| Member | Note |
|---|---|
| `in property <int> count;` |  |
| `in-out property <int> current: 0;` | the chosen item; it keeps its value while `count` is 0 and is put inside the list when the list is shorter |
| `in property <bool> wrap: false;` | true: after the last comes the first again |
| `in property <int> ahead: 5;` | how many items after the chosen one are drawn, and how many before it |
| `in property <int> behind: 0;` |  |
| `in property <duration> settle: 200ms;` |  |
| `in property <float> accel: 0;` |  |
| `in property <float> brake: root.accel;` |  |
| `in property <float> end-speed: 0;` |  |
| `in property <duration> lead: 0ms;` |  |
| `in property <float> scale: 1;` |  |
| `callback moved(int);` |  |
| `out property <float> position: sp.value;` |  |
| `out property <bool> moving: sp.moving;` |  |
| `out property <float> speed: sp.speed;` |  |
| `out property <int> slots: Math.max(0, Math.min(root.count, root.ahead + root.behind + 1));` |  |
| `out property <int> first: root.wrap ? Math.floor(root.position) - root.behind : Math.max(0, Math.min(Math.floor(root.position) - root.behind, root.count - root.slots));` | the place of the first slot; with `wrap` places go on below 0 and above count - 1 |
| `public function go(place: int) -> bool;` | go to the item at a place (a pressed RowSlot's `i`) |
| `public function step(d: int) -> bool;` | true when the chosen item really changed |
| `public function jump(i: int);` | be there at once, without a move and without moved() |

### `CapText`

Text that stands where you measured it in a picture: `cap` is the height of a capital letter and `baseline` the line the letters stand on, in the parent's coordinates. Both come out right with every font, the user's own too (a font-size does not). Several lines: `pitch` from one baseline to the next, and `width` with `wrap`.

| Member | Note |
|---|---|
| `in property <string> text;` |  |
| `in property <length> cap: 16px;` |  |
| `in property <length> baseline: 0px;` |  |
| `in property <length> pitch: 0px;` |  |
| `in property <brush> color: white;` |  |
| `in property <string> font-family;` |  |
| `in property <int> font-weight: 400;` |  |
| `in property <float> tracking: 0;` | space between letters as a part of the font size: 0.02 = 2 % |
| `in property <float> embolden: 0;` | a little heavier than the file's own weight, as a part of the font size: 0.008 makes Titillium Web Regular about a 480 to 500. Use opaque colours with it (fade with `opacity`), and 0 for a font that the user dropped in |
| `in property <length> fatten: 0px;` | for a renderer that cannot stroke text (the software one): a second copy of the text this far to the right, which makes the stems about this much heavier; 0 = none |
| `in property <color> shadow: transparent;` | a second copy under the text, moved by shadow-x and shadow-y; transparent = none |
| `in property <length> shadow-x: 1px;` |  |
| `in property <length> shadow-y: 1px;` |  |
| `in property <TextHorizontalAlignment> horizontal-alignment: start;` |  |
| `in property <TextOverflow> overflow: clip;` |  |
| `in property <TextWrap> wrap: no-wrap;` |  |
| `out property <length> font-size: Math.max(1px, root.cap / (probe.font-metrics.cap-height > 1px ? probe.font-metrics.cap-height / 100px : 0.715));` |  |
| `out property <length> text-width: t.preferred-width;` | how wide the text is when nothing cuts it (also when `width` is smaller): `width: Math.min(self.text-width, 300px)` leaves no empty box behind it, and a name can be put left of something |

