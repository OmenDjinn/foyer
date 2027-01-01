//! Filling the globals of a wired instance: the data that is set once per instance (`populate*`), the
//! parts that change with state (`dynamic`), and the rule editor and menu layers.

use super::*;

type ActionPart<'a> = (&'a str, &'a str, &'a str);

impl MockApp {
    /// Set every property of every global to mock data (once per instance, before the callbacks).
    pub(super) fn populate(&self, inst: &ComponentInstance) {
        let sg = |g: &str, p: &str, v: Value| self.set(inst, g, p, v);
        let rows = |from: usize, to: usize| -> Vec<Value> {
            (from..to.min(self.len()))
                .filter_map(|i| self.game_at(i))
                .collect()
        };
        let dev = match self.case {
            MockCase::DevMode(d) => d,
            _ => true,
        };
        // Lco, Motion, Params
        sg("Lco", "api-major", n(vocab::API_MAJOR as f64));
        sg("Lco", "api-minor", n(vocab::API_MINOR as f64));
        sg(
            "Lco",
            "features",
            vocab::DEFAULT_FEATURES.to_vec().into_value(),
        );
        sg("Lco", "app-version", s(crate::APP_VERSION));
        let (sw, sh) = self.screen.get();
        sg("Lco", "screen-w", n(sw as f64));
        sg("Lco", "screen-h", n(sh as f64));
        sg("Lco", "dev-mode", b(dev));
        sg("Lco", "rtl", b(self.case == MockCase::Rtl));
        // 1.9: the design size of the mock window, the overlay switch, and the start/return
        // moments (a golden is never decided by them: both stay off)
        sg("Lco", "design-width", n(1920.0));
        sg("Lco", "design-height", n(1080.0));
        sg("Lco", "overlay", b(self.flags.get().overlay));
        sg("Lco", "starting", b(false));
        sg("Lco", "returning", b(false));
        sg("Lco", "arriving", s(""));
        sg("Lco", "entering", b(false));
        // 1.9 Motion times and curves: the contract's own defaults (a theme's [motion] table is the
        // host's to read; the mock has no manifest). Under reduced motion `scale` is 0 (dynamic).
        for (k, v) in [
            ("focus-ms", 150.0),
            ("move-ms", 200.0),
            ("panel-ms", 200.0),
            ("page-ms", 300.0),
            ("leave-ms", 0.0),
            ("stagger-ms", 100.0),
            ("hero-ms", 500.0),
        ] {
            sg("Motion", k, n(v));
        }
        for (k, v) in [
            ("focus-curve", "out-quad"),
            ("panel-curve", "out-quad"),
            ("page-curve", "swift"),
        ] {
            sg("Motion", k, s(v));
        }
        // 1.9 Tokens: a host sets only what the theme's [tokens] names; the mock has no manifest, so
        // every token keeps (and is given back) the contract's default
        if let Some(g) = self.schema.globals.iter().find(|g| g.name == "Tokens") {
            for p in g.props.iter().filter(|p| p.dir.starts_with("in")) {
                if let Ok(v) = inst.get_global_property("Tokens", &p.name) {
                    sg("Tokens", &p.name, v);
                }
            }
        }
        // Library
        sg("Library", "total", n(self.len() as f64));
        sg("Library", "hidden-count", n(self.hidden_idx.len() as f64));
        sg(
            "Library",
            "tabs",
            Value::Model(ModelRc::from(self.tabs.clone())),
        );
        sg(
            "Library",
            "collections",
            Value::Model(ModelRc::from(self.collections.clone())),
        );
        let shelf = |id: &str, title: &str, kind: &str, g: Vec<Value>| {
            self.sc("Section")
                .set("id", id)
                .set("title", title)
                .set("kind", kind)
                .set("count", g.len() as i32)
                .set("count-text", self.count_words(g.len() as i32, true))
                .set("games", g)
                .build()
        };
        sg(
            "Library",
            "shelves",
            ApiSchema::model(if self.is_empty() {
                vec![]
            } else {
                vec![
                    shelf("recent", "Recently played", "recent", rows(0, 10)),
                    shelf("fav", "Favourites", "favourites", rows(0, 6)),
                ]
            }),
        );
        sg("Library", "recent", ApiSchema::model(rows(0, 10)));
        sg("Library", "favourites", ApiSchema::model(rows(0, 6)));
        sg("Library", "sort", s("name"));
        sg("Library", "sort-label", s("Name"));
        sg(
            "Library",
            "sorts",
            ApiSchema::model(vec![
                self.choice("name", "Name", true),
                self.choice("last-played", "Last played", false),
            ]),
        );
        // Session
        let running: Vec<Value> = if self.case == MockCase::Running && !self.is_empty() {
            vec![
                self.sc("RunningInfo")
                    .set("key", "g1-0000000000000000")
                    .set("name", self.names[0].clone())
                    .set("tile", px(0, 64, 36))
                    .set("state", "running")
                    .set("uptime-text", "12 min")
                    .set("can-stop", true)
                    .set("tile-generated", false)
                    .build(),
            ]
        } else {
            vec![]
        };
        sg("Session", "has-running", b(!running.is_empty()));
        if let Some(p) = running.first() {
            sg("Session", "primary", p.clone());
        }
        sg("Session", "running", ApiSchema::model(running));
        sg(
            "Search",
            "scopes",
            ApiSchema::model(vec![self.choice("all", "All", true)]),
        );
        sg("Search", "scope", s("all"));
        sg(
            "Search",
            "recent-queries",
            vec!["doom", "zelda"].into_value(),
        );
        // GuideMenu (1.21): the guide's tabs, sorted by the host
        let rows = |v: Vec<ActionPart>| {
            ApiSchema::model(v.iter().map(|(i, l, g)| self.action(i, l, g)).collect())
        };
        sg(
            "GuideMenu",
            "player",
            rows(vec![
                ("nav.home", "Home", "main"),
                ("quick", "Quick launch", "quick"),
            ]),
        );
        sg(
            "GuideMenu",
            "controllers",
            rows(vec![("nav.layout", "Controller layout", "main")]),
        );
        // 1.35: the hot settings stand first on the System tab (a value with a meter; A mutes the volume)
        let hot = |id: &str, label: &str, hint: &str, level: f32, glyph: &str| {
            self.action_row(id, label, "hot")
                .set("hint", hint)
                .set("level", level)
                .set("glyph", glyph)
                // 1.53: the sign before the row
                .set(
                    "sign",
                    id.trim_start_matches("hot.")
                        .replace("volume", "sound")
                        .as_str(),
                )
                .build()
        };
        sg(
            "GuideMenu",
            "system",
            ApiSchema::model(vec![
                hot("hot.volume", "Volume", "65 %", 0.65, "a"),
                hot("hot.brightness", "Brightness", "80 %", 0.8, ""),
                self.action("nav.settings", "Settings", "main"),
                self.action("power.sleep", "Sleep", "power"),
            ]),
        );
        sg(
            "GuideMenu",
            "tabs",
            vec!["Favourites", "Games", "Mock", "Controllers", "System"].into_value(),
        );
        sg(
            "GuideMenu",
            "empty",
            vec![
                "No favourites yet",
                "Nothing played yet",
                "",
                "No controller pages",
                "",
            ]
            .into_value(),
        );
        sg("GuideMenu", "quick-head", s("Quick launch"));
        sg(
            "GuideMenu",
            "shelves",
            rows(vec![
                ("", "Games", "main"),
                ("", "Favourites", "main"),
                ("", "All", "main"),
            ]),
        );
        sg(
            "GuideMenu",
            "shelf-empty",
            vec!["Nothing played yet", "No favourites yet", "No games yet"].into_value(),
        );
        sg("GuideMenu", "share-name", s("Share"));
        sg(
            "GuideMenu",
            "share",
            rows(vec![
                ("share.shot", "Take screenshot", "share"),
                ("share.save", "Save gameplay", "share"),
                ("nav.captures", "Capture settings", "share"),
            ]),
        );
        sg(
            "GuideMenu",
            "all-tabs",
            vec![
                "Favourites",
                "Games",
                "Player",
                "Controllers",
                "System",
                "Share",
            ]
            .into_value(),
        );
        // 1.27: the tabs by kind, the order the host chose
        sg(
            "GuideMenu",
            "tab-list",
            vec!["Favourites", "Games", "Mock", "Share", "System"].into_value(),
        );
        sg(
            "GuideMenu",
            "tab-kinds",
            vec!["favourites", "games", "player", "share", "system"].into_value(),
        );
        sg(
            "GuideMenu",
            "tab-empty",
            vec!["No favourites yet", "Nothing played yet", "", "", ""].into_value(),
        );
        // 1.29: the tab the guide opens on (the player's)
        sg("GuideMenu", "tab-start", n(2.0));
        // 1.34: the Save gameplay dropdown of the Share tab
        sg("GuideMenu", "share-open", b(false));
        sg(
            "GuideMenu",
            "share-options",
            rows(vec![
                ("share.save.15", "Save the last 15 s", "share"),
                ("share.save.30", "Save the last 30 s", "share"),
                ("share.save.60", "Save the last 1 min", "share"),
                ("share.save.300", "Save the last 5 min", "share"),
            ]),
        );
        // 1.39: the small menu of a row (closed)
        sg("GuideMenu", "menu-id", s(""));
        sg("GuideMenu", "menu-items", ApiSchema::model(vec![]));
        // 1.49: the cards, one that opens on what can be done, one on what there is to read, and one that is a way to a page
        let card = |id: &str, head: &str, title: &str, line: &str| {
            self.sc("GuideCard")
                .set("id", id)
                .set("kind", id.split(':').next().unwrap_or(id))
                .set("head", head)
                .set("title", title)
                .set("line", line)
                .set("progress", -1.0)
                .set("key", "g1-0000000000000000")
        };
        // (a library with nothing in it has nothing to tell)
        let cards = if let [first, second, ..] = self.names.as_slice() {
            vec![
                card("playing", "Playing now", first, "Playing for 12 min")
                    .set("picture", px(0, 54, 65))
                    .set("has-picture", true)
                    .set("wide", px(0, 65, 36))
                    .set("has-wide", true)
                    .set("icon", "play")
                    .set(
                        "rows",
                        ApiSchema::model(vec![
                            self.action("nav.resume", "Return to game", "main"),
                            self.action("nav.quit-game", "Quit game", "main"),
                        ]),
                    )
                    .build(),
                card("download:1", "Downloading", "Patch 1.2", "About 2 min left")
                    .set("progress", 0.4)
                    .set("icon", "download")
                    .set(
                        "rows",
                        ApiSchema::model(vec![self.action(
                            "nav.downloads",
                            "Open Downloads",
                            "main",
                        )]),
                    )
                    .build(),
                // the first of `Captures.items`, large
                card("captures", "Captures", "Latest clip", first)
                    .set("picture", px(5, 54, 65))
                    .set("has-picture", true)
                    .set("wide", px(5, 65, 36))
                    .set("has-wide", true)
                    .set("icon", "clip")
                    .set("action", "nav.share")
                    .set("capture", "c1")
                    .build(),
                card("news:1", "News", "What is new", "2 December \u{b7} Update")
                    .set("picture", px(1, 54, 65))
                    .set("has-picture", true)
                    .set("wide", px(1, 65, 36))
                    .set("has-wide", true)
                    .set("icon", "news")
                    .set("text", "The words of a news item, as many as there are.")
                    .build(),
                card("game:2", "Continue playing", second, "Last played today")
                    .set("picture", px(2, 54, 65))
                    .set("has-picture", true)
                    .set("action", "nav.game")
                    .build(),
            ]
        } else {
            vec![]
        };
        sg("GuideMenu", "cards", ApiSchema::model(cards));
        // 1.53: the card at the foot of a tab with room under its rows
        sg(
            "GuideMenu",
            "foot",
            self.sc("GuideCard")
                .set("id", "game:mock-0")
                .set("kind", "game")
                .set("head", "Last played")
                .set("title", "Mock Quest")
                .set("line", "Played yesterday, 12 h played")
                .set("picture", px(4, 96, 96))
                .set("has-picture", true)
                .set("wide", px(4, 205, 96))
                .set("has-wide", true)
                .set("progress", -1.0)
                .build(),
        );
        // TextEntry
        sg("TextEntry", "keys", ApiSchema::model(self.osk()));
        sg("TextEntry", "page", s("alpha"));
        sg("TextEntry", "pad-grid", ApiSchema::model(self.pad_grid()));
        sg("TextEntry", "type-grid", ApiSchema::model(self.type_grid()));
        sg("TextEntry", "side-keys", ApiSchema::model(self.side_keys()));
        // Actions
        let act = ApiSchema::model(vec![
            self.action("game.play", "Play", "primary"),
            self.action("game.favourite", "Favourite", "game"),
            self.action("game.properties", "Properties", "game"),
        ]);
        sg("Actions", "game", act);
        let hidden = self.hidden_idx.len();
        sg(
            "Actions",
            "main",
            ApiSchema::model(vec![
                self.action("nav.home", "Home", "main"),
                self.action("nav.library", "Library", "main"),
                self.action("nav.categories", "Categories", "main"),
                // greyed with its hint at 0 (6.6)
                self.action_row("nav.hidden", &format!("Hidden games ({hidden})"), "main")
                    .set("enabled", hidden > 0)
                    .set(
                        "hint",
                        if hidden == 0 {
                            "No games are hidden"
                        } else {
                            ""
                        },
                    )
                    .build(),
                self.action("nav.settings", "Settings", "main"),
                self.action("nav.power", "Power", "main"),
            ]),
        );
        sg(
            "Actions",
            "power",
            ApiSchema::model(vec![
                self.action("power.sleep", "Sleep", "power"),
                self.action("power.shutdown", "Shut down", "power"),
                // the row that ends the console comes last, as the hosts put it (a theme reads the flag, not the place)
                self.action("app.exit", "Exit", "power"),
            ]),
        );
        // Dialog, Picker, Toasts
        sg("Picker", "title", s("Choose"));
        sg("Picker", "empty-text", s("Nothing here yet"));
        sg("Actions", "menu-subtitle", s("Game 00"));
        // Toasts.items: in `dynamic`, so a flag set after the wiring still shows (`toasts`)
        // 1.49: what came by itself: a download that ended (not seen yet), a thing earned, a capture
        let told = |id: &str, kind: &str, head: &str, text: &str, when: &str, action: &str| {
            // the capture has a picture and the game it is of, the others only the sign of their kind
            let pic = kind == "capture";
            self.sc("ToastItem")
                .set("id", id)
                .set("kind", kind)
                .set("head", head)
                .set("text", text)
                .set("shown", text)
                .set("progress", -1.0f32)
                .set("battery-bars", -1)
                .set("when-text", when)
                .set("action", action)
                .set("key", if pic { "g1-0000000000000000" } else { "" })
                .set(
                    "picture",
                    if pic { px(9, 64, 64) } else { Image::default() },
                )
                .set("has-picture", pic)
                .build()
        };
        sg(
            "Toasts",
            "history",
            ApiSchema::model(vec![
                told(
                    "n3",
                    "download",
                    "Download",
                    "Mock file.zip finished downloading",
                    "5 min ago",
                    "nav.downloads",
                ),
                told(
                    "n2",
                    "award",
                    "Mock Game",
                    "Mock award earned",
                    "20 min ago",
                    "",
                ),
                told(
                    "n1",
                    "capture",
                    "Mock Game",
                    "Screenshot saved",
                    "Yesterday 23:57",
                    "nav.captures",
                ),
            ]),
        );
        sg("Toasts", "unseen", n(1.0));
        sg("Toasts", "quiet", b(false));
        // Themes, Extensions
        let ti = self
            .sc("ThemeInfo")
            .set("id", "base")
            .set("name", "Base")
            .set("author", "Mock")
            .set("version", "1.0.0")
            .set("summary", "mock")
            .set("status", "ok")
            .set("active", true)
            .set("variants", vec![self.choice("list", "List", true)])
            .build();
        sg("Themes", "installed", ApiSchema::model(vec![ti]));
        sg("Themes", "active-id", s("base"));
        sg("Themes", "font-scale-text", s("100 %"));
        sg("Themes", "motion-scale-text", s("100 %"));
        sg(
            "Themes",
            "variants",
            ApiSchema::model(vec![self.choice("list", "List", true)]),
        );
        sg("Themes", "dev-mode", b(dev));
        // 1.9: one picture slot with the user's file, one font slot with the theme's own
        sg(
            "Themes",
            "slots",
            ApiSchema::model(vec![
                self.sc("DropSlot")
                    .set("id", "background")
                    .set("kind", "picture")
                    .set("label", "Background")
                    .set("help", "Shown behind every page")
                    .set("size", "1920x1080")
                    .set("state", "user")
                    .set("file", "background.png")
                    .build(),
                self.sc("DropSlot")
                    .set("id", "title-font")
                    .set("kind", "font")
                    .set("label", "Title font")
                    .set("help", "")
                    .set("size", "")
                    .set("state", "theme")
                    .set("file", "title.ttf")
                    .build(),
            ]),
        );
        let official = self
            .sc("ExtensionInfo")
            .set("id", "official:mock")
            .set("name", "Mock monitor")
            .set("state", "disabled")
            .set("state-text", "Not installed")
            .set("second-line", "Not installed")
            .set("details", "Shows the frame rate over a game.")
            .set("title-text", "Mock monitor")
            .set("has-settings", true)
            .set("official", true)
            .set("action", "open")
            .set("action-text", "Open")
            .build();
        // 1.62: the tabs of the page, and the extensions of the one in front
        sg(
            "Extensions",
            "tabs",
            ApiSchema::model(vec![s("Official"), s("Community")]),
        );
        sg("Extensions", "tab", n(0.0));
        sg(
            "Extensions",
            "shown",
            ApiSchema::model(vec![official.clone()]),
        );
        sg(
            "Extensions",
            "installed",
            ApiSchema::model(vec![
                official,
                self.sc("ExtensionInfo")
                    .set("id", "mock-ext")
                    .set("name", "Mock extension")
                    .set("version", "0.1.0")
                    .set("state", "running")
                    .set("enabled", true)
                    .set("kinds", vec!["metadata"])
                    .set("state-text", "Running")
                    .set("second-line", "Running")
                    .set("details", "Running")
                    .set("title-text", "Mock extension  0.1.0")
                    .set("removable", true)
                    .set("action", "toggle")
                    .set("action-text", "Turn off")
                    .build(),
            ]),
        );
        sg(
            "Extensions",
            "empty-text",
            s("Put an extension in ~/.local/share/lutris-console/extensions and it shows up here."),
        );
        // the extension host's banner (3.7, r13-XW-3, r21-HB-2)
        let (host_state, host_note) = match self.case {
            MockCase::ErrorText => (
                "off",
                "The extension host is off: another console holds its lock.",
            ),
            MockCase::Busy => (
                "recovered",
                "state.db was damaged; the copy is in ~/.local/share/lutris-console/state.db.bad",
            ),
            _ => ("on", ""),
        };
        sg("Extensions", "host-state", s(host_state));
        sg("Extensions", "host-note", s(host_note));
        // Input, System
        sg("Input", "pad-connected", b(true));
        // 1.9: no button held, no pad battery known (the idle values; never invented)
        sg("Input", "down", s(""));
        sg("Input", "pad-battery", n(-1.0));
        // 1.43: the same battery in words and bars
        sg("Input", "pad-battery-bars", n(-1.0));
        sg("Input", "pad-battery-text", s(""));
        sg("Input", "pad-charging", b(false));
        // 1.44: which controller it is, for a picture
        sg("Input", "pad-model", s("xbox"));
        sg("System", "time-text", s("12:34"));
        sg("System", "date-text", s("Sat 21 Nov"));
        sg("System", "user-name", s("Player"));
        sg("System", "user-initial", s("P"));
        sg("System", "battery-pct", n(-1.0));
        // Video
        sg("Video", "aspect", n(1.7778));
        if self.case != MockCase::NoTrailer {
            sg("Video", "frame", Value::Image(px(5, 64, 36)));
        }
        // Panels, Achievements, Stats, Reader, Attract
        let panel = |id: &str, title: &str| {
            self.sc("Panel")
                .set("id", id)
                .set("title", title)
                .set("byline", "")
                .set(
                    "rows",
                    vec![
                        self.sc("PanelRow")
                            .set("id", "r1")
                            .set("kind", "text")
                            .set("label", "Row")
                            .set("text", "value")
                            .set("enabled", true)
                            .set("shown", "value")
                            .set("pressable", true)
                            .build(),
                    ],
                )
                .build()
        };
        sg(
            "Panels",
            "game",
            ApiSchema::model(vec![panel("p1", "Mock panel")]),
        );
        sg(
            "Panels",
            "page",
            ApiSchema::model(vec![panel("p2", "Credits")]),
        );
        sg(
            "Achievements",
            "state",
            s(if self.case == MockCase::Loading {
                "loading"
            } else {
                "ready"
            }),
        );
        sg("Achievements", "total", n(2.0));
        sg("Achievements", "unlocked", n(1.0));
        sg("Achievements", "percent", n(0.5));
        sg(
            "Achievements",
            "items",
            ApiSchema::model(vec![
                self.sc("AchievementItem")
                    .set("id", "a1")
                    .set("name", "First steps")
                    .set("description", "Start the game")
                    .set("unlocked", true)
                    .set("unlocked-text", "today")
                    .set("rarity", 0.9f32)
                    .set("progress", -1.0f32)
                    .set("shown-name", "First steps")
                    .set("shown-description", "Start the game")
                    .build(),
            ]),
        );
        sg("Achievements", "summary", s("1 of 2 unlocked"));
        sg(
            "Achievements",
            "empty-text",
            s("No achievements are known."),
        );
        sg("Stats", "labels", vec!["Mon", "Tue", "Wed"].into_value());
        sg(
            "Stats",
            "series",
            ApiSchema::model(vec![
                self.sc("StatSeries")
                    .set("id", "s1")
                    .set("label", "Playtime")
                    .set("values", vec![1.0f32, 3.0, 2.0])
                    .build(),
            ]),
        );
        sg(
            "Stats",
            "ranges",
            ApiSchema::model(vec![self.choice("30d", "30 days", true)]),
        );
        sg("Reader", "page-count", n(10.0));
        // API 1.6
        sg("Online", "available", b(true));
        sg("Online", "allowed", b(true));
        sg("Online", "game-key", s("g1-0000000000000001"));
        sg("Online", "players", n(12345.0));
        sg("Online", "players-text", s("12,345"));
        sg(
            "Online",
            "news",
            ApiSchema::model(
                [("n1", "Patch notes", true), ("n2", "A sale", false)]
                    .map(|(key, title, new)| {
                        self.sc("NewsItem")
                            .set("key", key)
                            .set("title", title)
                            .set("text", "What is new in this version of the game.")
                            .set("date-text", "Today")
                            .set("source", "Mock news")
                            .set("image", px(3, 320, 180))
                            .set("has-image", true)
                            .set("is-new", new)
                            .set("hot", new)
                            // 1.22: the words of a news row
                            .set("byline", "Today   \u{b7}   Mock news")
                            .set("second", if new { "NEW" } else { "Today" })
                            .set("flag-text", if new { "NEW" } else { "" })
                            .build()
                    })
                    .into(),
            ),
        );
        sg("Online", "trailers", b(true));
        sg("Online", "busy", b(false));
        sg("Online", "shot", Value::Image(px(4, 1280, 720)));
        sg("Online", "has-shot", b(true));
        sg("Online", "shot-index", n(0.0));
        sg("Artwork", "available", b(true));
        sg("Artwork", "message", s("From SteamGridDB"));
        sg("Artwork", "chosen", b(true));
        sg("Artwork", "game-key", s("g1-0000000000000001"));
        sg("Artwork", "title", s("Mock Game"));
        sg("Artwork", "kind", s("hero"));
        sg("Artwork", "state", s("ready"));
        sg("Artwork", "more", b(true));
        sg(
            "Artwork",
            "kinds",
            ApiSchema::model(vec![
                self.choice("hero", "Hero", true),
                self.choice("wide", "Wide cover", false),
                self.choice("logo", "Icon", false),
                self.choice("cover", "Cover", false),
            ]),
        );
        sg(
            "Artwork",
            "items",
            ApiSchema::model(
                (0..6)
                    .map(|i| {
                        self.sc("ArtItem")
                            .set("id", format!("{}", 100 + i).as_str())
                            .set("image", px(i, 480, 155))
                            .set("has-image", true)
                            .set("by", "Someone")
                            .set("width", 1920i32)
                            .set("height", 620i32)
                            .set("style", "alternate")
                            .set("current", i == 0)
                            // 1.22: "by", the size and the style in one line
                            .set(
                                "byline",
                                "by Someone   \u{b7}   1920 x 620   \u{b7}   alternate",
                            )
                            .build()
                    })
                    .collect::<Vec<_>>(),
            ),
        );
        sg(
            "Decks",
            "decks",
            ApiSchema::model(vec![
                self.choice("hand", "Hand of cards", true),
                self.choice("shelf", "Curved shelf", false),
            ]),
        );
        sg(
            "Decks",
            "walls",
            ApiSchema::model(vec![self.choice("posters", "Tilted posters", true)]),
        );
        sg("Decks", "deck", s("hand"));
        sg("Decks", "wall", s("posters"));
        sg("Decks", "wall-id", s("favorites"));
        sg("Decks", "wall-image", Value::Image(px(5, 640, 360)));
        sg("Decks", "has-wall", b(true));
        sg("Decks", "revision", n(0.0));
        let card = |i: i32| {
            self.sc("DeckCard")
                .set("image", px(i as u32, 150, 225))
                .set("x", 60.0 + 60.0 * f64::from(i))
                .set("y", 40.0)
                .set("w", 150.0)
                .set("h", 225.0)
                .set("turn", 8.0 * f64::from(i - 1))
                .set("px", 75.0)
                .set("py", 225.0)
                .set("dx", 10.0)
                .set("dy", -12.0)
                .set("dturn", 2.0)
                .build()
        };
        sg(
            "Decks",
            "items",
            ApiSchema::model(vec![
                self.sc("DeckItem")
                    .set("id", "favorites")
                    .set(
                        "cards",
                        ApiSchema::model((0..3).map(card).collect::<Vec<_>>()),
                    )
                    .set("lip", px(6, 420, 120))
                    .set("has-lip", true)
                    .set("over", true)
                    .build(),
            ]),
        );
        // 1.10: the intro film, the intro store and the pads (right after Decks, same closures)
        sg("Intro", "active", b(false));
        sg("Intro", "ready", b(true));
        sg("Intro", "frame", Value::Image(px(9, 320, 180)));
        sg("Intro", "aspect", n(16.0 / 9.0));
        sg("Intros", "available", b(true));
        sg("Intros", "section", n(0.0));
        sg(
            "Intros",
            "items",
            ApiSchema::model(vec![
                self.sc("IntroItem")
                    .set("title", "Neon Rain")
                    .set("by", "someone")
                    .set("detail", "12 s, 340 likes")
                    .set("image", px(10, 160, 90))
                    .set("has-image", true)
                    .set("on", true)
                    .set("have", true)
                    .set("line", "Neon Rain   \u{00b7}   by someone   \u{00b7}   12 s, 340 likes   \u{00b7}   in use")
                    .build(),
            ]),
        );
        sg("Intros", "note", s(""));
        sg("Intros", "loading", b(false));
        sg("Intros", "busy", b(false));
        sg(
            "Pads",
            "items",
            ApiSchema::model(vec![
                self.sc("PadItem")
                    .set("id", "pad0")
                    .set("name", "Pad 1")
                    .set("kind", "xbox")
                    .set("connected", true)
                    .set("battery", 80)
                    .set("battery-bars", 3)
                    .set("battery-text", "80 %")
                    .set("charging", true)
                    .build(),
            ]),
        );
        sg("Pads", "managed", b(true));
        sg("Pads", "busy", b(false));
        // 1.12: PresentMon sessions (frames.rs)
        self.populate_frames(inst);
        // 1.23: SCSKiller's shaders page (shaders.rs)
        self.populate_shaders(inst);
        self.populate_downloads(inst);
        self.populate_backups(inst);
        self.populate_friends(inst);
        self.populate_updates(inst);
        self.populate_captures(inst);
        self.populate_nexus(inst);
        self.populate_mod_list(inst);
        self.populate_mods_menu(inst);
        // 1.13: the graphics modes of a game
        sg("Modes", "available", b(true));
        sg("Modes", "game-key", s("g1-0000000000000001"));
        sg("Modes", "state", s("ready"));
        sg("Modes", "message", s("Performance is on"));
        sg("Modes", "suggested-name", s("Balanced"));
        sg("Modes", "can-put-back", b(true));
        sg(
            "Modes",
            "modes",
            ApiSchema::model(vec![
                self.sc("GraphicsMode")
                    .set("id", "performance")
                    .set("name", "Performance")
                    .set("on-now", true)
                    .set("last-used", true)
                    .set("when-text", "12 December 2026, 17:40")
                    .build(),
                self.sc("GraphicsMode")
                    .set("id", "fidelity")
                    .set("name", "Fidelity")
                    .set("when-text", "12 December 2026, 17:44")
                    .build(),
            ]),
        );
        // 1.14: the Details panel beside a form, the pad tester and the guide's own pages
        sg("Forms", "facts-title", s("Details"));
        sg(
            "Forms",
            "facts",
            ApiSchema::model(vec![
                self.sc("FormFact")
                    .set("key", "where")
                    .set("label", "Backups folder")
                    .set("value", "~/.local/share/lutris-console/saves")
                    .set("note", "")
                    .set("kind", "")
                    .build(),
                self.sc("FormFact")
                    .set("key", "count")
                    .set("label", "Games backed up")
                    .set("value", "12")
                    .set("note", "1.4 GB")
                    .set("kind", "good")
                    .build(),
            ]),
        );
        sg("Forms", "facts-foot", s("Ludusavi 0.29"));
        sg("Forms", "cursor-page", s(""));
        sg("Forms", "cursor-row", n(-1.0));
        sg("PadTest", "active", b(false));
        sg("PadTest", "highlight", s(""));
        // 1.26: the calibration wizard, closed (its words set, so a theme's step component is laid out by the mock)
        sg("Calibration", "step", s(""));
        sg("Calibration", "stick", s("left"));
        sg("Calibration", "heading", s("Left stick test"));
        sg(
            "Calibration",
            "body",
            s("Before recalibrating, move the thumbstick all the way round, then let it rest."),
        );
        sg("Calibration", "lines", ApiSchema::model(vec![]));
        sg(
            "Calibration",
            "buttons",
            ApiSchema::model(vec![s("Recalibrate")]),
        );
        sg("Calibration", "current", n(0.0));
        sg(
            "Calibration",
            "hint",
            s("Move with the D-pad: the stick is under test"),
        );
        sg(
            "Calibration",
            "legend",
            ApiSchema::model(vec![
                s("Centre"),
                s("At rest"),
                s("Range"),
                s("When fully pressed"),
            ]),
        );
        sg("Calibration", "turns", n(0.0));
        sg("Calibration", "turns-total", n(6.0));
        sg("Calibration", "progress", n(0.0));
        sg("Calibration", "rim", ApiSchema::model(vec![]));
        sg("Calibration", "x", n(0.0));
        sg("Calibration", "y", n(0.0));
        sg("Calibration", "centre-verdict", s(""));
        sg("Calibration", "range-verdict", s(""));
        sg("Calibration", "rim-reached", ApiSchema::model(vec![]));
        sg("Calibration", "written", s(""));
        sg("Calibration", "written-text", s(""));
        sg("PadTest", "title", s("Xbox Wireless Controller"));
        sg("PadTest", "family", s("xbox"));
        sg("PadTest", "model", s("xbox"));
        // A held, left stick up and right, a little right trigger, zones shown
        sg("PadTest", "buttons", n(1.0));
        sg("PadTest", "show-zones", b(true));
        for (p, v) in [
            ("lx", 0.4),
            ("ly", -0.6),
            ("rx", 0.0),
            ("ry", 0.0),
            ("l-mag", 0.72),
            ("r-mag", 0.0),
            ("lt", 0.0),
            ("rt", 0.3),
            ("dz-l-inner", 0.08),
            ("dz-l-outer", 0.95),
            ("dz-r-inner", 0.08),
            ("dz-r-outer", 0.95),
            ("dz-lt", 0.05),
            ("dz-rt", 0.05),
            ("leave", 0.0),
        ] {
            sg("PadTest", p, n(v));
        }
        sg("GuidePages", "sub", s(""));
        sg("GuidePages", "current", n(0.0));
        sg("GuidePages", "cell", n(0.0));
        sg("GuidePages", "pressed", b(false));
        sg("GuidePages", "family", s("xbox"));
        sg("GuidePages", "heading", s("Controller order"));
        sg(
            "GuidePages",
            "note",
            s("Press a pad's Home button to find it."),
        );
        sg(
            "GuidePages",
            "items",
            ApiSchema::model(vec![
                self.sc("GuideRow")
                    .set("id", "pad-1")
                    .set("label", "Xbox Wireless Controller")
                    .set("detail", "Player 1")
                    .set("enabled", true)
                    .set("pad", true)
                    .set("wireless", true)
                    .set("slot", 1)
                    .set("down", true)
                    .set("ident", true)
                    .set("family", "xbox")
                    .set("profile", "Default")
                    .set("battery", 60)
                    .set("battery-bars", 2)
                    .set("battery-text", "60 %")
                    .set("charging", true)
                    .set("model", "xbox")
                    .set("link", "Bluetooth")
                    .build(),
                self.sc("GuideRow")
                    .set("id", "slot-2")
                    .set("label", "Empty")
                    .set("detail", "Player 2")
                    .set("off", true)
                    .set("up", true)
                    .set("slot", 2)
                    .set("checked", true)
                    .set("battery", -1)
                    .set("battery-bars", -1)
                    .build(),
            ]),
        );
        // API 1.17: the facts of a game's page, the art behind the screen, the wide covers and the logo editor
        self.populate_117(inst);
        // API 1.18: the web browser's bar (closed: only the overlay host opens it over the browser app)
        self.populate_118(inst);
        sg("Saves", "available", b(true));
        sg("Saves", "enabled", b(true));
        sg("Saves", "after-play", b(true));
        sg("Saves", "game-key", s("g1-0000000000000001"));
        sg("Saves", "title", s("Mock Game"));
        sg("Saves", "state", s("ready"));
        sg("Saves", "message", s("Backed up."));
        sg("Saves", "busy", b(false));
        sg(
            "Saves",
            "backups",
            ApiSchema::model(
                [
                    ("b2", "2 December 2026, 01:22"),
                    ("b1", "30 November 2026, 22:05"),
                ]
                .map(|(id, when)| {
                    self.sc("SaveBackup")
                        .set("id", id)
                        .set("when-text", when)
                        .set("comment", "")
                        .set("os", "")
                        .set("locked", id == "b1")
                        .build()
                })
                .into(),
            ),
        );
        sg("Music", "there", b(true));
        sg("Music", "playing", b(true));
        sg("Music", "song", b(true));
        sg("Music", "title", s("Mock Song"));
        sg("Music", "artist", s("Mock Band"));
        sg("Music", "album", s("Mock Album"));
        sg("Music", "cover", Value::Image(px(7, 420, 420)));
        sg("Music", "has-cover", b(true));
        sg("Music", "at", s("1:02"));
        sg("Music", "full", s("3:30"));
        sg("Music", "part", n(0.3));
        sg("Music", "has-volume", b(true));
        sg("Music", "volume", n(0.65));
        sg("Music", "volume-text", s("65 %"));
        sg("Music", "byline", s("Mock artist   \u{b7}   Mock album"));
        sg("Music", "empty-text", s("No playlists."));
        sg("Music", "lists-available", b(true));
        sg("Music", "shuffled", b(false));
        sg("Music", "again", n(0.0));
        sg("Music", "busy", b(false));
        sg("Music", "opened", s(""));
        sg(
            "Music",
            "items",
            ApiSchema::model(
                [
                    ("Liked Songs", "120 songs"),
                    ("Mock Mix", "24 songs \u{b7} Mock"),
                ]
                .into_iter()
                .enumerate()
                .map(|(i, (label, detail))| {
                    self.sc("MusicItem")
                        .set("label", label)
                        .set("detail", detail)
                        .set("image", px(8 + i as u32, 96, 96))
                        .set("has-image", true)
                        .build()
                })
                .collect::<Vec<_>>(),
            ),
        );
        sg("Music", "game-music", b(true));
        sg("Music", "game-key", s("g1-0000000000000001"));
        self.populate_avatars(inst);
        sg("Attract", "item", self.detail(0));
        if !self.is_empty() {
            sg("Attract", "mode", s("video"));
        }
        self.populate_attract(inst);
        self.populate_more(inst);
        self.populate_organize(inst);
    }

    /// API 1.61: attract mode in the middle of a trailer of the first game, with the artwork of the second waiting unseen over it,
    /// and OLED mode at "dim and moving"
    fn populate_attract(&self, inst: &ComponentInstance) {
        let sg = |p: &str, v: Value| self.set(inst, "Attract", p, v);
        let films = !self.is_empty() && self.case != MockCase::NoTrailer;
        let layer = |i: usize, film: bool| {
            let l = self.sc("AttractLayer").set("film", film);
            if self.is_empty() {
                return l.build();
            }
            l.set("key", format!("g{}-0000000000000001", i + 1).as_str())
                .set("media", self.media(i))
                .build()
        };
        sg("lower", layer(0, films));
        sg("upper", layer(1, false));
        let frame = if films {
            px(3, 320, 180)
        } else {
            Image::default()
        };
        sg("lower-frame", Value::Image(frame));
        sg("upper-frame", Value::Image(Image::default()));
        for (p, on) in [
            ("upper-shown", false),
            ("covered", false),
            ("name-shown", true),
            ("clock-shown", true),
            ("shade-shown", true),
            ("keys-shown", true),
            ("swapped", false),
        ] {
            sg(p, b(on));
        }
        for (p, v) in [
            ("blend-ms", 1200.0),
            ("name-ms", 500.0),
            ("light", 0.45),
            ("drift-x", 0.3),
            ("drift-y", -0.2),
            ("drift-ms", 20_000.0),
        ] {
            sg(p, n(v));
        }
    }

    /// The 1.8 globals: channels (a row of recent games, one of categories, a mixed one with the
    /// last game, the profile, pages and a tip), the profile, the figures and past creations.
    /// API 1.17: `GamePage`, `Scenery`, `WideCovers`, `LogoEditor` and `Params.preview-key`/`preview-id`, as NXE fills
    /// them for the first game
    fn populate_117(&self, inst: &ComponentInstance) {
        let sg = |g: &str, p: &str, v: Value| self.set(inst, g, p, v);
        let key = "g1-0000000000000001";
        let field = |key: &str,
                     label: &str,
                     kind: &str,
                     text: &str,
                     num: f64,
                     rank: i32,
                     verdict: &str,
                     live: bool| {
            self.sc("Field")
                .set("key", key)
                .set("label", label)
                .set("kind", kind)
                .set("state", "value")
                .set("text", text)
                .set("num", num as f32)
                .set("progress", -1.0f32)
                .set("rank", rank)
                .set("verdict", verdict)
                .set("live", live)
                .set(
                    "badge",
                    match key {
                        "protondb_tier" | "runner" => text.to_string(),
                        "reviews" | "deck" => format!("{label} {text}"),
                        _ => String::new(),
                    },
                )
                .build()
        };
        let tier = || {
            field(
                "protondb_tier",
                "ProtonDB",
                "text",
                "Platinum",
                0.0,
                5,
                "good",
                false,
            )
        };
        let players = || {
            field(
                "players",
                "Playing now",
                "count",
                "12,345",
                12345.0,
                4,
                "",
                true,
            )
        };
        let reviews = || {
            field(
                "reviews",
                "Reviews",
                "percent",
                "92% positive",
                92.0,
                3,
                "good",
                false,
            )
        };
        let played = || {
            field(
                "playtime", "Played", "duration", "12 hours", 12.0, 2, "", false,
            )
        };
        let size = || field("disk_size", "Size", "bytes", "48 GB", 48e9, 1, "", false);
        let dev = || {
            field(
                "developer",
                "Developer",
                "text",
                "Mock Studio",
                0.0,
                0,
                "",
                false,
            )
        };
        sg("GamePage", "game-key", s(key));
        sg("GamePage", "line", s("Mock Studio  ·  2021  ·  Action"));
        sg("GamePage", "start-line", s("Play Game 00"));
        sg("GamePage", "start-second", s("12 h  \u{b7}  2 days ago"));
        sg("GamePage", "play-label", s("Continue"));
        // 1.33: the Mods slot, as a mod manager extension would fill it
        sg("GamePage", "mods-state", s("count"));
        sg("GamePage", "mods-text", s("3 mods installed"));
        sg("GamePage", "mods-detail", s("2 updates on Nexus Mods"));
        sg("GamePage", "mods-id", s("dev.example.mods"));
        sg("GamePage", "mods-button", b(true));
        sg(
            "GamePage",
            "about",
            s("A mock game used to preview a theme."),
        );
        sg("GamePage", "tier", s("platinum"));
        sg("GamePage", "played-hours", n(12.0));
        sg("GamePage", "beat-main", n(14.5));
        sg("GamePage", "beat-extras", n(22.0));
        sg("GamePage", "beat-all", n(40.0));
        sg("GamePage", "played-text", s("12 h"));
        sg("GamePage", "beat-main-text", s("15 h"));
        sg("GamePage", "beat-extras-text", s("22 h"));
        sg("GamePage", "beat-all-text", s("40 h"));
        sg(
            "GamePage",
            "empty-note",
            s("Nobody has described this game yet."),
        );
        sg(
            "GamePage",
            "beat-words",
            s("Your 12 h against time to beat"),
        );
        sg("GamePage", "fresh", n(1.0));
        sg("GamePage", "fresh-text", s("1 NEW"));
        sg(
            "GamePage",
            "tiles",
            ApiSchema::model(vec![tier(), players(), reviews(), played()]),
        );
        sg("GamePage", "more", ApiSchema::model(vec![size(), dev()]));
        // 1.21: developer, release date, genre
        sg(
            "GamePage",
            "sub-lines",
            ApiSchema::model(vec![
                dev(),
                field(
                    "release_date",
                    "Release date",
                    "date",
                    "2021",
                    0.0,
                    0,
                    "",
                    false,
                ),
                field("genre", "Genre", "text", "Action", 0.0, 0, "", false),
            ]),
        );
        sg(
            "GamePage",
            "glance",
            ApiSchema::model(vec![tier(), players(), reviews(), played()]),
        );
        sg(
            "GamePage",
            "strip",
            ApiSchema::model(vec![players(), played(), size()]),
        );
        sg(
            "GamePage",
            "details",
            ApiSchema::model(vec![tier(), players(), reviews(), played(), size(), dev()]),
        );
        sg("Scenery", "key", s(&format!("game:{key}")));
        sg("Scenery", "art", Value::Image(px(41, 640, 360)));
        sg("Scenery", "art-revision", n(1.0));
        sg("Scenery", "has-art", b(true));
        sg("Scenery", "logo", Value::Image(px(42, 320, 120)));
        sg("Scenery", "logo-revision", n(1.0));
        sg("Scenery", "has-logo", b(true));
        // (1.56)
        sg("Scenery", "cover", Value::Image(px(44, 242, 363)));
        sg("Scenery", "has-cover", b(true));
        sg("Scenery", "cover-key", s(&format!("game:{key}")));
        sg(
            "Scenery",
            "logo-place",
            self.sc("LogoPlace")
                .set("x", 0.25)
                .set("y", 0.7)
                .set("size", 1.0)
                .set("set", true)
                .set("own", true)
                .set("pin", 0)
                .set("ax", 0.5)
                .set("ay", 0.5)
                .build(),
        );
        sg(
            "WideCovers",
            "items",
            ApiSchema::model(vec![
                self.sc("WideCover")
                    .set("key", key)
                    .set("at", 0)
                    .set("image", px(43, 640, 300))
                    .set("has-image", true)
                    .build(),
                self.sc("WideCover").build(),
                self.sc("WideCover").build(),
            ]),
        );
        sg("LogoEditor", "open", b(false));
        sg("LogoEditor", "key", s(key));
        sg("LogoEditor", "name", s("Mock Game"));
        sg("LogoEditor", "alone", b(false));
        // 1.21: a game with a place of its own, a size of 108 % (`gliding` stays off: the theme's glide timer would log
        // every frame)
        sg(
            "LogoEditor",
            "draft",
            self.sc("LogoPlace")
                .set("x", 0.25)
                .set("y", 0.7)
                .set("size", 1.08)
                .set("set", true)
                .set("own", true)
                .set("pin", 0)
                .set("ax", 0.5)
                .set("ay", 0.5)
                .build(),
        );
        // `LogoFrame` is only ever sent by a theme (`frame` is a callback, so no global holds one): it is built here so the
        // mock panics on an api.slint mismatch of its fields or types, as for every other struct it fills
        drop(
            self.sc("LogoFrame")
                .set("w", 1280.0)
                .set("h", 720.0)
                .set("room", 421.0)
                .set("left", 406.0)
                .set("low", 180.0)
                .set("unit", 0.33)
                .set("px", 1.0)
                .build(),
        );
        sg("LogoEditor", "own", b(true));
        sg("LogoEditor", "all", b(false));
        sg("LogoEditor", "gliding", b(false));
        sg("LogoEditor", "line-x", n(0.5));
        sg("LogoEditor", "line-y", n(1.0));
        sg("LogoEditor", "heading", s("Mock Game"));
        sg("LogoEditor", "note", s("A place of its own"));
        sg("LogoEditor", "size-text", s("108 %"));
        sg("Params", "preview-key", s(""));
        sg("Params", "preview-id", s(""));
    }

    /// API 1.18: `Browser` as the overlay host fills it over the browser app with two tabs, the second loading; the bar
    /// stays closed (`open` false), as the console never opens it
    fn populate_118(&self, inst: &ComponentInstance) {
        let sg = |g: &str, p: &str, v: Value| self.set(inst, g, p, v);
        let tab = |id: &str, title: &str, url: &str, loading: bool, audible: bool, active: bool| {
            self.sc("BrowserTab")
                .set("id", id)
                .set("title", title)
                .set("url", url)
                .set("loading", loading)
                .set("audible", audible)
                .set("active", active)
                .build()
        };
        sg("Browser", "open", b(false));
        sg("Browser", "connected", b(true));
        sg("Browser", "url", s("https://example.org/news"));
        sg("Browser", "title", s("Example News"));
        sg("Browser", "loading", b(true));
        sg("Browser", "progress", n(0.4));
        sg("Browser", "secure", s("https"));
        sg("Browser", "can-back", b(true));
        sg("Browser", "can-forward", b(false));
        sg(
            "Browser",
            "tabs",
            ApiSchema::model(vec![
                tab("1", "Example", "https://example.org/", false, true, false),
                tab(
                    "2",
                    "Example News",
                    "https://example.org/news",
                    true,
                    false,
                    true,
                ),
            ]),
        );
        sg("Browser", "active", s("2"));
        sg("Browser", "active-index", n(1.0));
        sg("Browser", "field", b(false));
        sg("Browser", "note", s(""));
        // 1.19: the page in front is drawn at 125 %, so a theme shows its zoom
        sg("Browser", "zoom", n(1.25));
        // 1.20: the tab strip stands (a theme draws it only while the bar is closed) and Y is held
        sg("Browser", "strip", b(true));
        sg("Browser", "strip-held", b(true));
        sg("Browser", "zoom-text", s("125%"));
    }

    fn populate_avatars(&self, inst: &ComponentInstance) {
        let sg = |g: &str, p: &str, v: Value| self.set(inst, g, p, v);
        let item = |id: &str, kind: &str, label: &str, detail: &str| {
            self.sc("ChannelItem")
                .set("id", id)
                .set("kind", kind)
                .set("label", label)
                .set("title", label)
                .set("detail", detail)
                .set("enabled", true)
                .set(
                    "face",
                    match kind {
                        "profile" | "tip" => "text",
                        "game" => "cover",
                        _ => "sign",
                    },
                )
                .set(
                    "figure-id",
                    if kind == "figure" {
                        id.strip_prefix("figure:").unwrap_or_default()
                    } else {
                        ""
                    },
                )
                .set("sign", if kind == "figure" { "figure" } else { "more" })
        };
        let game_row = |i: usize, kind: &str| {
            let g = self.game_at(i)?;
            let key = match &g {
                Value::Struct(st) => match st.get_field("key") {
                    Some(Value::String(k)) => k.to_string(),
                    _ => String::new(),
                },
                _ => String::new(),
            };
            let name = self.names.get(i).cloned().unwrap_or_default();
            Some(
                item(&format!("{kind}:{key}"), kind, &name, "")
                    .set("game", g)
                    .set("has-game", true),
            )
        };
        let game = |i: usize, kind: &str| game_row(i, kind).map(|r| r.build());
        let channel = |id: &str, label: &str, kind: &str, items: Vec<Value>, why: &str| {
            let count = items.len() as i32;
            // 1.49: Home is one the user may arrange, with one item taken off
            let arrange = id == "home";
            let away: Vec<Value> = [("tip:friends", "Together", "More pads, one screen.")]
                .into_iter()
                .filter(|_| arrange)
                .map(|(id, label, detail)| item(id, "tip", label, detail).build())
                .collect();
            self.sc("Channel")
                .set("id", id)
                .set("label", label)
                .set("kind", kind)
                .set("items", ApiSchema::model(items))
                .set("count", count)
                .set("at", 0)
                .set("loading", false)
                .set("empty-reason", if count == 0 { why } else { "" })
                .set(
                    "empty-label",
                    if count == 0 { "Nothing here yet" } else { "" },
                )
                .set(
                    "empty-detail",
                    if count == 0 {
                        "This row is empty for now."
                    } else {
                        ""
                    },
                )
                .set(
                    "count-text",
                    match count {
                        0 => "No games yet".to_string(),
                        1 => "1 game".to_string(),
                        n => format!("{n} games"),
                    },
                )
                .set("arrange", arrange)
                .set("left-out", ApiSchema::model(away))
                .build()
        };
        let recent: Vec<Value> = (0..self.len().min(8))
            .filter_map(|i| game(i, "game"))
            .collect();
        let cats: Vec<Value> = [("1", "Shooters", 4), ("2", "Puzzle", 7), ("3", "Racing", 2)]
            .into_iter()
            .map(|(id, label, n)| {
                item(
                    &format!("category:{id}"),
                    "category",
                    label,
                    &format!("{n} games"),
                )
                .set("count", n)
                .set("has-count", true)
                .set("art", px(20 + n as u32, 300, 400))
                .set("has-art", true)
                .set("face", "tile")
                .set("badge", "Open")
                .set("art-full", true)
                .build()
            })
            .collect();
        // 1.53: the first panel shows the game played last, with its logo and one line
        let last = game_row(0, "last").map(|r| {
            r.set("face", "art")
                .set("art", px(3, 420, 320))
                .set("has-art", true)
                .set("art-full", true)
                .set("logo", px(8, 260, 106))
                .set("has-logo", true)
                .set("line", "Played yesterday, 12 h played")
                .build()
        });
        let mut home: Vec<Value> = last.into_iter().collect();
        home.push(item("profile", "profile", "Mock User", "12 games").build());
        home.push(
            item("page:library", "page", "Library", "All your games")
                .set("icon", "library")
                // 1.53: the covers of the three games played last
                .set(
                    "covers",
                    Value::Model(ModelRc::from(Rc::new(VecModel::from(
                        (0..3)
                            .map(|i| Value::Image(px(30 + i, 138, 207)))
                            .collect::<Vec<_>>(),
                    )))),
                )
                .build(),
        );
        home.push(
            item("action:settings", "action", "Settings", "")
                .set("icon", "settings")
                .build(),
        );
        home.push(
            item(
                "tip:welcome",
                "tip",
                "Welcome",
                "Press A to open what is in front.",
            )
            .build(),
        );
        let figures: Vec<Value> = ["past:1", "past:2"]
            .iter()
            .enumerate()
            .map(|(i, id)| {
                item(
                    &format!("figure:{id}"),
                    "figure",
                    &format!("Look {}", i + 1),
                    "",
                )
                .build()
            })
            .collect();
        let apps = vec![
            item("app:browser", "app", "Web browser", "Brave Origin")
                .set("icon", "source-web")
                .set("state", "ready")
                .build(),
            item("app:youtube", "app", "YouTube", "Running")
                .set("icon", "tv")
                .set("state", "running")
                // 1.49: what it can do besides A
                .set(
                    "actions",
                    ApiSchema::model(vec![
                        self.sc("ActionItem")
                            .set("id", "game.stop")
                            .set("label", "Close")
                            .set("enabled", true)
                            .build(),
                    ]),
                )
                .build(),
        ];
        sg(
            "Channels",
            "list",
            ApiSchema::model(vec![
                channel("home", "Home", "mixed", home, ""),
                channel("recent", "Recently played", "games", recent, "no-games"),
                channel(
                    "categories",
                    "Categories",
                    "groups",
                    cats.clone(),
                    "no-categories",
                ),
                // 1.18: the Apps channel: the browser ready, YouTube running
                channel("apps", "Apps", "mixed", apps, ""),
            ]),
        );
        sg("Channels", "current", n(0.0));
        sg("Channels", "start", n(0.0));
        // 1.9: the second level behind a group: the categories, the first one chosen
        sg(
            "Channels",
            "sub",
            ApiSchema::model(vec![channel(
                "categories",
                "Categories",
                "groups",
                cats,
                "no-categories",
            )]),
        );
        sg("Channels", "sub-current", n(0.0));
        sg("Channels", "group", s("group:categories"));
        sg("Channels", "group-label", s("Categories"));
        sg("Channels", "group-detail", s("3 categories"));
        sg("Channels", "sub-empty", self.sc("Channel").build());
        sg("Profile", "name", s("Mock User"));
        sg("Profile", "initial", s("M"));
        sg("Profile", "picture", Value::Image(px(30, 256, 256)));
        sg("Profile", "has-picture", b(true));
        sg("Profile", "games-line", s("12 games"));
        sg("Profile", "last-line", s("Played yesterday"));
        sg("Profile", "first-fact-line", s("Games  12"));
        let fact = |key: &str, label: &str, text: &str, num: f64, sec: &str| {
            self.sc("Field")
                .set("key", key)
                .set("label", label)
                .set("kind", "text")
                .set("state", "value")
                .set("text", text)
                .set("num", num as f32)
                .set("secondary", sec)
                .set("progress", -1.0f32)
                .build()
        };
        sg(
            "Profile",
            "facts",
            ApiSchema::model(vec![
                fact("games", "Games", "12", 12.0, ""),
                fact("installed", "Installed", "9", 9.0, ""),
                fact("playtime", "Playtime", "143 hours", 514_800.0, ""),
                fact("last-played", "Last played", "Yesterday", 0.0, "Mock Game"),
                fact("favourites", "Favourites", "3", 3.0, ""),
                fact("longest", "Longest", "61 hours", 219_600.0, "Mock Game"),
            ]),
        );
        if let Some(g) = self.game_at(0) {
            sg("Profile", "last", g);
            sg("Profile", "has-last", b(true));
        }
        // 1.21: the fact in turn, the bubble, the two bars and the three rows
        sg(
            "Profile",
            "fact",
            fact("favourites", "Favourites", "3", 3.0, ""),
        );
        sg("Profile", "fact-several", b(true));
        // 1.41: the profile in words
        sg("Profile", "fact-line", s("3 favourites"));
        sg(
            "Profile",
            "card",
            ApiSchema::model(vec![
                fact("games", "", "12", 12.0, "games"),
                fact("playtime", "", "143 h", 514_800.0, "played"),
                fact("favourites", "", "3", 3.0, "favourites"),
            ]),
        );
        sg("Profile", "says", s("Playing: Mock Game"));
        let bar = |key: &str, label: &str, text: &str, progress: f32| {
            self.sc("Field")
                .set("key", key)
                .set("label", label)
                .set("kind", "progress")
                .set("state", "value")
                .set("text", text)
                .set("progress", progress)
                .build()
        };
        sg(
            "Profile",
            "bars",
            ApiSchema::model(vec![
                bar("installed", "Installed", "9/12", 0.75),
                bar("week", "This week", "5 hours/143 hours", 0.035),
            ]),
        );
        let row = |id: &str, label: &str, hint: &str| {
            self.sc("ActionItem")
                .set("id", id)
                .set("label", label)
                .set("hint", hint)
                .set("enabled", true)
                .build()
        };
        sg(
            "Profile",
            "rows",
            ApiSchema::model(vec![
                row("continue", "Continue", "Mock Game"),
                row("profile", "Profile", ""),
                row("avatar", "My avatar", ""),
            ]),
        );
        sg("Avatar", "available", b(true));
        sg("Avatar", "live", b(false));
        sg("Avatar", "source", s("builtin"));
        sg("Avatar", "name", s("Mock"));
        sg("Avatar", "credit", s("Mock studio"));
        sg("Avatar", "tick", n(1.0));
        sg("Avatar", "revision", n(1.0));
        sg("Avatar", "aspect", n(0.44));
        sg("Avatar", "feet", n(0.79));
        sg("Avatar", "fill", n(0.68));
        let preset = |id: &str, label: &str| {
            self.sc("AvatarPreset")
                .set("id", id)
                .set("label", label)
                // the mock's two ready-made figures: the first is blue, the second pink
                .set("tone", if id == "preset:b" { "pink" } else { "blue" })
                .build()
        };
        sg(
            "Avatar",
            "presets",
            ApiSchema::model(vec![
                preset("preset:a", "Runner"),
                preset("preset:b", "Pilot"),
            ]),
        );
        sg(
            "Avatar",
            "own",
            ApiSchema::model(vec![
                preset("me", "You"),
                preset("past:1", "Look 1"),
                preset("past:2", "Look 2"),
            ]),
        );
        sg(
            "Creations",
            "list",
            ApiSchema::model(vec![preset("past:1", "Look 1"), preset("past:2", "Look 2")]),
        );
        sg("Creations", "in-own", n(2.0));
        // 1.21: the row of the figures page (the figure in use, a file, the three fixed cards) and the cards of the editor
        let card = |id: &str, kind: &str, label: &str, number: &str, figure: &str, action: &str| {
            self.sc("AvatarCard")
                .set("id", id)
                .set("kind", kind)
                .set("label", label)
                .set("line", if kind == "me" { "In use" } else { "Your file" })
                .set("number", number)
                .set("number-key", if kind == "me" { "games" } else { "" })
                .set("figure", figure)
                .set("action", action)
                .build()
        };
        sg(
            "Avatar",
            "cards",
            ApiSchema::model(vec![
                card("me", "me", "You", "12 games", "me", "editor"),
                card("file:a", "file", "Runner", "", "file:a", "choose"),
                card("new", "new", "New avatar", "", "", "first"),
                card(
                    "past",
                    "past",
                    "Past creations",
                    "2 avatars",
                    "past:1",
                    "creations",
                ),
                card("own", "own", "Use your own file", "", "", "own-file"),
            ]),
        );
        let edit_card =
            |id: &str, label: &str, sign: &str, action: &str, parts: Vec<f32>, mirrored: bool| {
                self.sc("AvatarEditCard")
                    .set("id", id)
                    .set("label", label)
                    .set("sign", sign)
                    .set("enabled", true)
                    .set("action", action)
                    .set("parts", parts)
                    .set("mirrored", mirrored)
                    .build()
            };
        sg(
            "Avatar",
            "edit-cards",
            ApiSchema::model(vec![
                edit_card("face", "Face and body", "", "parts", vec![0.0, 1.0], false),
                edit_card("clothes", "Clothes", "", "parts", vec![2.0], true),
                edit_card("random", "Surprise me", "", "", vec![], false),
                edit_card("reset", "Start again", "restart", "", vec![], false),
                edit_card("own-file", "Your own file", "add", "", vec![], false),
                edit_card("first", "Another avatar", "", "page", vec![], false),
                edit_card("save", "Save and leave", "", "save", vec![], false),
            ]),
        );
        sg("Avatar", "edit-start", n(0.0));
        sg(
            "Creations",
            "shelf",
            channel("creations", "Past creations", "figures", figures, ""),
        );
    }

    /// The properties a screen reads when there is something to filter, search, count, read or
    /// rank (r9-TH-8). They used to stay at their zero value, so no test or validator step ever
    /// drew a search result, a filter chip, a group, a ranking or a Reader page.
    /// `Library.groups` of the grouped library (group-by runner: wine 0..8, linux 8..14, steam
    /// 14..40 collapsed).
    /// The group headers of the Library grouped by runner (6.8): of every game, or of the games
    /// of a collection view (`idx`), where a group with no game is left out.
    fn library_groups(&self, idx: Option<&[usize]>) -> Value {
        let some = idx.map_or(self.len(), <[usize]>::len) > 0;
        let games = |from: usize, to: usize| -> Vec<Value> {
            (from..to.min(self.len()))
                .filter(|i| idx.is_none_or(|v| v.contains(i)))
                .filter_map(|i| self.game_at(i))
                .collect()
        };
        let group =
            |id: &str, title: &str, from: usize, to: usize, token: &str, collapsed: bool| {
                let g = games(from, to);
                self.sc("Section")
                    .set("id", id)
                    .set("title", title)
                    .set("kind", "group")
                    .set("count", g.len() as i32)
                    .set("count-text", self.count_words(g.len() as i32, true))
                    // a collapsed section keeps its count and has no games (7.1)
                    .set("games", if collapsed { vec![] } else { g })
                    .set("collapsed", collapsed)
                    .set("color-token", token)
                    .set("icon", format!("runner-{id}"))
                    .set("field", "core.runner")
                    .set("value", id)
                    .build()
            };
        let groups = if some {
            [
                ("wine", "Wine", 0, 8, "red", false),
                ("linux", "Linux", 8, 14, "yellow", false),
                ("steam", "Steam", 14, 40, "blue", true),
            ]
            .into_iter()
            .filter(|(_, _, from, to, _, _)| idx.is_none() || !games(*from, *to).is_empty())
            .map(|(id, title, from, to, token, collapsed)| {
                group(id, title, from, to, token, collapsed)
            })
            .collect()
        } else {
            vec![]
        };
        groups.into_value()
    }

    /// `(section index, index in its games)` of library game `g` in `library_groups(idx)`.
    fn section_position(&self, idx: Option<&[usize]>, g: usize) -> (i32, i32) {
        let listed = |i: &usize| idx.is_none_or(|v| v.contains(i)) && self.game_at(*i).is_some();
        let mut si = 0;
        for (from, to, collapsed) in [(0, 8, false), (8, 14, false), (14, 40, true)] {
            let games: Vec<usize> = (from..to.min(self.len())).filter(listed).collect();
            if idx.is_some() && games.is_empty() {
                continue;
            }
            if (from..to).contains(&g) {
                let ii = if collapsed {
                    -1
                } else {
                    games.iter().position(|i| *i == g).map_or(-1, |p| p as i32)
                };
                return (si, ii);
            }
            si += 1;
        }
        (-1, -1)
    }

    fn populate_more(&self, inst: &ComponentInstance) {
        let sg = |g: &str, p: &str, v: Value| self.set(inst, g, p, v);
        let some = !self.is_empty();
        let games = |from: usize, to: usize| -> Vec<Value> {
            (from..to.min(self.len()))
                .filter_map(|i| self.game_at(i))
                .collect()
        };
        let long = self.case == MockCase::LongNames;
        sg("Library", "loading", b(self.case == MockCase::Loading));
        sg(
            "Library",
            "view-subtitle",
            s(if long {
                "A very long subtitle that a theme has to elide or wrap instead of overflowing its box"
            } else {
                "Everything you can play"
            }),
        );
        // `group-by` and `groups` follow the route (`dynamic`: the Hidden view is flat)
        sg("Library", "sort-desc", b(false));
        // 1.22: the direction word, and the rows the sort and group pickers stand on
        sg("Library", "sort-dir-text", s("Ascending"));
        sg("Library", "sort-index", n(0.0));
        sg("Library", "group-index", n(0.0));
        let mode = |id: &str, label: &str, checked: bool, detail: &str| {
            self.sc("Choice")
                .set("id", id)
                .set("label", label)
                .set("checked", checked)
                .set("enabled", true)
                .set("detail", detail)
                .build()
        };
        sg(
            "Library",
            "group-modes",
            vec![
                mode("none", "No grouping", false, ""),
                mode("runner", "Runner", true, ""),
                mode("genre", "Genre", false, ""),
                // number, duration and rating fields group in ranges (5.7)
                mode("play.total_seconds", "Play time", false, "ranges"),
            ]
            .into_value(),
        );
        let fv = |v: &str, l: &str, c: i32, state: &str| {
            self.sc("FacetValue")
                .set("value", v)
                .set("label", l)
                .set("count", c)
                // Rust sets both: an exclude is drawn as active = false for a 1.1 theme (7.1)
                .set("active", state == "include")
                .set("state", state)
                .set("color", Color::from_rgb_u8(80, 160, 120))
                .set("has-color", v == "co-op")
                .set("unknown", false)
                .set("has-count", self.counted())
                // 1.22: the words of a value row
                .set("shown-label", l)
                .set(
                    "count-text",
                    if self.counted() {
                        c.to_string()
                    } else {
                        "\u{2014}".to_string()
                    },
                )
                .build()
        };
        let unknown_row = |c: i32| {
            self.sc("FacetValue")
                .set("value", "")
                .set("label", "Unknown")
                .set("count", c)
                .set("active", false)
                .set("state", "")
                .set("unknown", true)
                .set("has-count", self.counted())
                .set("shown-label", "Unknown")
                .set(
                    "count-text",
                    if self.counted() {
                        c.to_string()
                    } else {
                        "\u{2014}".to_string()
                    },
                )
                .build()
        };
        sg(
            "Library",
            "facets",
            vec![
                self.sc("Facet")
                    .set("field", "core.runner")
                    .set("label", "Runner")
                    .set("kind", "choice")
                    .set("mode", "any")
                    .set("group", "Lutris")
                    .set("searchable", false)
                    .set("icon", "runner")
                    .set("chosen-count", 2i32)
                    .set("chosen-text", "2 chosen")
                    .set(
                        "values",
                        vec![
                            fv("wine", "Wine", 12, "include"),
                            fv("linux", "Linux", 5, ""),
                            fv("steam", "Steam", 9, "exclude"),
                            unknown_row(0),
                        ],
                    )
                    .build(),
                self.sc("Facet")
                    .set("field", "state.tag")
                    .set("label", "Tags")
                    .set("kind", "choice")
                    .set("mode", "all")
                    .set("group", "Organize")
                    .set("searchable", true)
                    .set("icon", "tag")
                    .set("chosen-count", 1i32)
                    .set("chosen-text", "1 chosen")
                    .set(
                        "values",
                        vec![
                            fv("co-op", "Co-op", 12, "include"),
                            fv("backlog", "Backlog", 30, "off"),
                            unknown_row(3),
                        ],
                    )
                    .build(),
                self.sc("Facet")
                    .set("field", "lutris.year")
                    .set("label", "Year")
                    .set("kind", "number")
                    .set("ranged", true)
                    .set("min", 1995.0)
                    .set("max", 2025.0)
                    .set("step", 1.0)
                    .set("cur-min", 2000.0)
                    .set("cur-max", 2020.0)
                    // 1.22: the words of the range and where each end goes after a step
                    .set("chosen-text", "2000 \u{2013} 2020")
                    .set("from-text", "2000")
                    .set("to-text", "2020")
                    .set("min-down", 1999.0)
                    .set("min-up", 2001.0)
                    .set("max-down", 2019.0)
                    .set("max-up", 2021.0)
                    .set("mode", "")
                    .set("group", "Lutris")
                    // a ranged facet's values hold exactly the Unknown row (7.1)
                    .set("values", vec![unknown_row(4)])
                    .build(),
            ]
            .into_value(),
        );
        sg(
            "Library",
            "filters",
            vec![
                self.sc("FilterChip")
                    .set("id", "runner:wine")
                    .set("label", "Runner: Wine")
                    .set("removable", true)
                    .set("field", "core.runner")
                    .set("negated", false)
                    .build(),
                self.sc("FilterChip")
                    .set("id", "tag:-backlog")
                    .set("label", "Tag: not Backlog")
                    .set("removable", true)
                    .set("field", "state.tag")
                    .set("negated", true)
                    .build(),
            ]
            .into_value(),
        );
        // Search
        sg("Search", "query", s(if some { "ga" } else { "" }));
        let found = games(0, 12);
        sg("Search", "result-count", n(found.len() as f64));
        sg("Search", "results", found.into_value());
        sg(
            "Search",
            "count-text",
            s(if some { "12 games" } else { "" }),
        );
        sg(
            "Search",
            "empty-text",
            s(if some {
                "No games match."
            } else {
                "Search your games by name."
            }),
        );
        // Stats
        sg("Stats", "range", s("30d"));
        sg("Stats", "metric", s("playtime"));
        sg(
            "Stats",
            "metrics",
            vec![
                self.choice("playtime", "Play time", true),
                self.choice("sessions", "Sessions", false),
            ]
            .into_value(),
        );
        sg("Stats", "total-text", s("128 h in 30 days"));
        sg(
            "Stats",
            "heat",
            (0..30)
                .map(|i| ((i * 7) % 10) as f32 / 10.0)
                .collect::<Vec<f32>>()
                .into_value(),
        );
        let rows: Vec<Value> = (0..4)
            .map(|i| {
                self.sc("SessionRow")
                    .set("game-key", format!("g1-{i}"))
                    .set("game-name", format!("Game {i}"))
                    .set("start-text", "Yesterday 21:40")
                    .set("duration-text", "1 h 20 min")
                    .set("tile", px(i as u32, 64, 36))
                    .build()
            })
            .collect();
        sg("Stats", "sessions", rows.into_value());
        let ranking: Vec<Value> = games(0, 5)
            .into_iter()
            .enumerate()
            .map(|(i, g)| {
                self.sc("StatRank")
                    .set("game", g)
                    .set("value", (50 - i * 8) as f64)
                    .set("text", format!("{} h", 50 - i * 8))
                    .build()
            })
            .collect();
        sg("Stats", "ranking", ranking.into_value());
        sg(
            "Stats",
            "summary",
            vec![
                self.sc("Field")
                    .set("key", "streak")
                    .set("label", "Longest streak")
                    .set("kind", "text")
                    .set("state", "value")
                    .set("text", "9 days")
                    .build(),
            ]
            .into_value(),
        );
        // Achievements
        sg("Achievements", "sources", s("Steam, RetroAchievements"));
        sg("Achievements", "stale", b(false));
        sg(
            "Achievements",
            "source-list",
            vec![
                self.sc("Choice")
                    .set("id", "steam")
                    .set("label", "Steam")
                    .set("detail", "signed in")
                    .set("checked", true)
                    .set("enabled", true)
                    .build(),
                self.sc("Choice")
                    .set("id", "ra")
                    .set("label", "RetroAchievements")
                    .set("detail", "not signed in")
                    .set("checked", false)
                    .set("enabled", true)
                    .build(),
            ]
            .into_value(),
        );
        // Reader
        sg("Reader", "title", s("Manual"));
        sg("Reader", "page-image", Value::Image(px(3, 120, 160)));
        sg("Reader", "page", n(2.0));
        sg("Reader", "zoom", n(1.0));
        sg("Reader", "fit", s("page"));
        sg("Reader", "grid", b(false));
        sg(
            "Reader",
            "thumbnails",
            (0..8)
                .map(|i| px(i, 48, 64))
                .collect::<Vec<Image>>()
                .into_value(),
        );
        sg(
            "Reader",
            "marks",
            vec![
                self.sc("ReaderMark")
                    .set("id", "m1")
                    .set("label", "Controls")
                    .set("page", 3)
                    .build(),
            ]
            .into_value(),
        );
        sg(
            "Reader",
            "sources",
            vec![self.choice("manual", "Manual.pdf", true)].into_value(),
        );
        // input, system, text entry and the rest: the real idle values, set on purpose
        sg("Input", "last-device", s("pad"));
        sg("Input", "pad-family", s("xbox"));
        sg("Input", "glyph-set", s("xbox"));
        sg("Input", "right-stick-x", n(0.0));
        sg("Input", "right-stick-y", n(0.0));
        sg("System", "clock-24h", b(true));
        sg("System", "charging", b(false));
        sg("System", "net-ok", b(true));
        sg("System", "net-kind", s("wifi"));
        sg("System", "net-level", n(3.0));
        sg("System", "volume", n(0.6));
        sg("Attract", "clock-text", s("21:40"));
        sg("Attract", "elapsed-s", n(12.0));
        sg("Lco", "locale", s("en"));
        sg("Lco", "scale", n(1.0));
        sg("Lco", "preview", b(false));
        sg("Lco", "revision", n(0.0));
        sg("Nav", "action", s(""));
        sg("Nav", "zone", s("content"));
        sg("TextEntry", "secret", b(false));
        sg("TextEntry", "max-length", n(200.0));
        sg("TextEntry", "shift", b(false));
        sg("TextEntry", "caps", b(false));
        // 1.19: the label of the Done key, as the browser's live keyboard names it for a one-line field
        sg("TextEntry", "done-label", s("Enter"));
        sg("Actions", "pause", Vec::<Value>::new().into_value());
        sg(
            "Extensions",
            "last-error",
            s(if self.case == MockCase::ErrorText {
                "dev.example.hello: the extension exited (status 1)"
            } else {
                ""
            }),
        );
        sg("Video", "slot", s("preview"));
        sg("Video", "game-key", s(""));
        sg("Video", "kind", s("none"));
        sg("Video", "ready", b(false));
        sg("Video", "position", n(0.0));
        sg(
            "Session",
            "primary",
            self.sc("RunningInfo")
                .set("key", "g1-0")
                .set("name", "Game 00")
                .set("tile", px(1, 64, 36))
                .set("state", "running")
                .set("uptime-text", "12 min")
                .set("can-stop", true)
                .set("steam", false)
                .set("tile-generated", false)
                .build(),
        );
        let perm = |id: &str, label: &str, level: &str| {
            self.sc("PermissionItem")
                .set("id", id)
                .set("label", label)
                .set("detail", "")
                .set("level", level)
                .set("granted", false)
                .build()
        };
        sg(
            "Extensions",
            "consent",
            self.sc("ConsentSpec")
                .set("open", false)
                .set("extension-id", "dev.example.hello")
                .set("name", "Hello")
                .set("summary", "Adds a field")
                .set(
                    "items",
                    vec![perm("net", "Can contact store.example.com", "low")],
                )
                .set(
                    "warning",
                    "This extension runs as a normal program with your rights.",
                )
                .build(),
        );
        sg(
            "Themes",
            "last-error",
            s(if self.case == MockCase::ErrorText {
                "Theme 'broken' failed to compile: screens/library.slint:12: unknown property"
            } else {
                ""
            }),
        );
        sg("Themes", "busy", b(self.case == MockCase::Busy));
        sg("Themes", "safe-mode", b(false));
        sg("Themes", "diagnostics", Vec::<Value>::new().into_value());
        // 1.21: the picker's cursor on the active theme (the first), and the messages about it
        sg("Themes", "active-index", n(0.0));
        sg(
            "Themes",
            "active-messages",
            ApiSchema::model(vec![
                self.sc("Diagnostic")
                    .set("level", "warning")
                    .set("code", "mock-warning")
                    .set("theme-id", "base")
                    .set("file", "theme.slint")
                    .set("line", 3i32)
                    .set("column", 7i32)
                    .set("message", "A mock message about the active theme")
                    .set(
                        "line-text",
                        "theme.slint:3: A mock message about the active theme",
                    )
                    .build(),
            ]),
        );
    }

    /// The API 1.2 globals that do not change with the page: presets and the empty states
    /// (spec 7.1; the organizer and the rule editor follow the params, in `dynamic`).
    fn populate_organize(&self, inst: &ComponentInstance) {
        let sg = |g: &str, p: &str, v: Value| self.set(inst, g, p, v);
        let editing = self.case == MockCase::FormDirty;
        sg("Presets", "items", self.presets().into_value());
        sg("Presets", "active-id", s("p1"));
        sg("Presets", "dirty", b(editing));
        // 1.21: the name of the active preset (p1 above)
        sg("Presets", "active-name", s("Wine only"));
        // 1.22: the question over the Save row
        sg(
            "Presets",
            "overwrite-text",
            s("Save the changes to Wine only"),
        );
        // an empty list says why (6.5; the reason and its action follow the view, in `dynamic`)
        let empty = self.is_empty() && self.case != MockCase::Loading;
        sg(
            "Library",
            "empty-note",
            s(if empty {
                "3 Steam games have no playtime yet."
            } else {
                ""
            }),
        );
    }

    /// The parts that change with state: route, layer, selection, overlay flags.
    pub(super) fn dynamic(&self, inst: &ComponentInstance) {
        // a copy without the log: no borrow is held while the theme sees the new values
        let st = {
            let x = self.state.borrow();
            MockState {
                log: vec![],
                toggled_favourites: vec![],
                route: x.route.clone(),
                route_params: x.route_params.clone(),
                stack: x.stack.clone(),
                layer: x.layer.clone(),
                layer_params: x.layer_params.clone(),
                menu_target: x.menu_target.clone(),
                ..*x
            }
        };
        let flags = self.flags.get();
        let sg = |g: &str, p: &str, v: Value| self.set(inst, g, p, v);
        sg("Nav", "route", s(&st.route));
        sg("Nav", "params", s(&st.route_params));
        sg("Nav", "layer", s(&st.layer));
        sg("Nav", "layer-params", s(&st.layer_params));
        sg("Nav", "stack-depth", n(st.stack.len() as f64));
        sg("Nav", "can-back", b(st.stack.len() > 1));
        sg(
            "Nav",
            "previous-route",
            s(st.stack
                .iter()
                .rev()
                .nth(1)
                .map(|x| x.0.as_str())
                .unwrap_or("")),
        );
        let hidden = self.hidden_idx.len();
        let root = |id: &str, label: &str, route: &str| {
            self.sc("NavRoot")
                .set("id", id)
                .set("label", label)
                .set("route", route)
                .set("enabled", true)
                .set("active", st.route == route)
                .set("count", if route == "hidden" { hidden as i32 } else { 0 })
                .set("has-count", route == "hidden")
                .build()
        };
        // the Hidden games root is left out while the count is 0 (6.6)
        let mut roots = vec![
            root("home", "Home", "home"),
            root("library", "Library", "library"),
            root("categories", "Categories", "categories"),
        ];
        if hidden > 0 {
            roots.push(root("hidden", "Hidden games", "hidden"));
        }
        roots.push(root("settings", "Settings", "settings"));
        // 1.9: the place of the current page among the roots; the NXE-only page machinery
        // (leaving, pages of the theme's own) stays idle: the mock never plays an exit
        let root_index = roots
            .iter()
            .position(|r| matches!(r, Value::Struct(x) if matches!(x.get_field("active"), Some(Value::Bool(true)))))
            .map_or(-1.0, |i| i as f64);
        sg("Nav", "roots", ApiSchema::model(roots));
        sg("Nav", "root-index", n(root_index));
        sg("Nav", "focus-gen", n(0.0));
        sg("Nav", "leaving", s(""));
        sg("Nav", "leaving-params", s(""));
        sg("Nav", "page", s(""));
        sg("Nav", "leaving-page", s(""));
        // Motion (reduced motion: no animation decides a pixel of a golden)
        let reduced = flags.reduced_motion || self.case == MockCase::ReducedMotion;
        sg("Motion", "scale", n(if reduced { 0.0 } else { 1.0 }));
        sg("Motion", "reduced", b(reduced));
        // 1.4: the host's idle flag and the declared aspect nearest to the window
        sg("Motion", "idle", b(flags.idle));
        {
            let (w, h) = self.screen.get();
            let a = crate::manifest::nearest_aspect(w as f32, h as f32, &self.aspects.borrow());
            sg("Params", "aspect", n(f64::from(a)));
        }
        // Library: the view of the route
        let view = self.view(&st.route, &st.route_params);
        let on_hidden = view.kind == "hidden";
        let view_len = view.len(self.len());
        // a collection's own list is a copy: build it again when a favourite changes
        let games_key = match &view.idx {
            Some(_) if !on_hidden => format!("{}|{}", view.id, st.toggled_favourites_len),
            _ => view.id.clone(),
        };
        self.push_part("games", games_key, || {
            let m = match &view.idx {
                None => self.games_model(),
                Some(_) if on_hidden => ModelRc::from(self.hidden_games.clone()),
                // a collection's games, in library order
                Some(v) => ModelRc::new(VecModel::from(
                    v.iter()
                        .filter_map(|i| self.game_at(*i))
                        .collect::<Vec<_>>(),
                )),
            };
            sg("Library", "games", Value::Model(m))
        });
        // the Hidden view is always a flat list (6.6, D77): no grouping there
        self.push_part("groups", view.id.clone(), || {
            sg(
                "Library",
                "group-by",
                s(if on_hidden { "none" } else { "runner" }),
            );
            sg(
                "Library",
                "groups",
                if on_hidden {
                    ApiSchema::model(vec![])
                } else {
                    self.library_groups(view.idx.as_deref())
                },
            );
        });
        self.push_part(
            "toasts",
            format!("{}|{}", flags.no_toast, flags.hide_toast),
            || sg("Toasts", "items", self.toasts()),
        );
        sg("Library", "view-id", s(&view.id));
        sg("Library", "view-title", s(&view.title));
        sg("Library", "view-kind", s(view.kind));
        // why the list is empty (6.5, 6.6): the Empty case has a filter on (its chip), an empty
        // category or playlist says so, the Hidden view has its own reason
        let reason = if self.case == MockCase::Loading {
            ""
        } else if view_len > 0 {
            "none"
        } else if on_hidden {
            "no-hidden"
        } else if self.case == MockCase::Empty {
            "filtered-out"
        } else if view.kind == "category" {
            "empty-category"
        } else if view.kind == "playlist" {
            "playlist-empty"
        } else {
            "filtered-out"
        };
        sg("Library", "empty-reason", s(reason));
        // 1.21: the words the host makes (the mock keeps them short and fixed)
        sg(
            "Library",
            "view-count-text",
            s(&format!("{}:  {} games", view.title, self.len())),
        );
        sg("Library", "filter-summary", s(""));
        sg(
            "Library",
            "empty-text",
            s(if reason == "no-hidden" {
                "No hidden games."
            } else if reason == "filtered-out" {
                "No games match these filters."
            } else {
                "Nothing here yet."
            }),
        );
        sg(
            "Library",
            "empty-action-label",
            s(if reason == "filtered-out" {
                "Clear filters"
            } else {
                ""
            }),
        );
        // filtered-out's Clear filters is the `empty` zone's A; no other reason offers it (6.5)
        sg(
            "Library",
            "empty-action",
            s(if reason == "filtered-out" {
                "library.clear-filters"
            } else {
                ""
            }),
        );
        sg("Library", "active-tab", n(st.active_tab as f64));
        let has = view_len > 0;
        let sel = st.selected.min(view_len.saturating_sub(1));
        sg("Library", "selected-index", n(sel as f64));
        sg("Library", "has-selected", b(has));
        let global = self.view_global(sel);
        if let Some(g) = global {
            let key = format!("{g}|{}", st.toggled_favourites_len);
            self.push_part("detail", key, || sg("Library", "selected", self.detail(g)));
        }
        // the section that holds the selected game (group-by runner: 0..8 wine, 8..14 linux, 14..40 steam)
        let section = match global {
            Some(g) if !on_hidden && g < 8 => "wine",
            Some(g) if !on_hidden && g < 14 => "linux",
            Some(g) if !on_hidden && g < 40 => "steam",
            _ => "",
        };
        sg("Library", "selected-section", s(section));
        // 1.3: where that section is in `groups` and where the game is in its `games`, the same
        // way `library_groups` builds them (a collapsed section lists no game: -1)
        let (si, ii) = match global {
            Some(g) if !section.is_empty() => {
                self.section_position(self.current_view().idx.as_deref(), g)
            }
            _ => (-1, -1),
        };
        sg("Library", "selected-section-index", n(si as f64));
        sg("Library", "selected-in-section", n(ii as f64));
        // 1.21: the rows of a grouped list (a name row and two games, a second group), the selection on
        // the first game; the collections a list shows, and nothing to activate in the mock
        let lrow = |heading: bool, group: i32, at: i32| {
            self.sc("LibraryRow")
                .set("heading", heading)
                .set("group", group)
                .set("at", at)
                .build()
        };
        sg(
            "Library",
            "rows",
            Value::Model(ModelRc::from(Rc::new(VecModel::from(vec![
                lrow(true, 0, -1),
                lrow(false, 0, 0),
                lrow(false, 0, 1),
                lrow(true, 1, -1),
            ])))),
        );
        sg("Library", "selected-row", n(1.0));
        // 1.53: what stands beside a list about the game in front
        let fact = |key: &str, label: &str, value: &str| {
            self.sc("FormFact")
                .set("key", key)
                .set("label", label)
                .set("value", value)
                .build()
        };
        sg(
            "Library",
            "side",
            self.sc("SideGame")
                .set("key", "mock-0")
                .set("name", "Mock Quest")
                .set("kind", "hero")
                .set("picture", px(11, 366, 171))
                .set("logo", px(12, 210, 96))
                .set("has-logo", true)
                .set(
                    "facts",
                    ApiSchema::model(vec![
                        fact("last-played", "Last played", "Yesterday"),
                        fact("playtime", "Time played", "12 h"),
                        fact("runner", "Runs with", "Wine"),
                    ]),
                )
                .set("about", "A quest for a mock.")
                .build(),
        );
        sg(
            "Library",
            "collection-list",
            Value::Model(ModelRc::from(self.collections.clone())),
        );
        // dialog, picker, text entry
        sg("Dialog", "spec", self.dialog_spec(st.dialog_default));
        sg("Dialog", "open", b(st.layer == "dialog"));
        let picking = matches!(st.layer.as_str(), "picker" | "add-to-category");
        sg("Picker", "open", b(picking));
        let restore = st.layer == "picker" && st.layer_params == "props-restore";
        let n_rows = if st.layer == "add-to-category" {
            self.category_rows().len() + 1
        } else if restore {
            self.restore_rows().len()
        } else {
            2
        };
        sg(
            "Picker",
            "selected",
            n(st.picker_selected.min(n_rows - 1) as f64),
        );
        self.push_part(
            "picker",
            format!("{}|{restore}", st.layer == "add-to-category"),
            || {
                sg(
                    "Picker",
                    "items",
                    self.picker_rows(&st.layer, &st.layer_params).into_value(),
                )
            },
        );
        if st.layer == "add-to-category" {
            sg("Picker", "owner", s("add-to-category"));
            sg("Picker", "multi", b(true));
            sg("Picker", "title", s("Add to category"));
        } else {
            sg(
                "Picker",
                "owner",
                s(if st.layer_params.is_empty() {
                    "choose"
                } else {
                    &st.layer_params
                }),
            );
            sg("Picker", "multi", b(false));
            sg(
                "Picker",
                "title",
                s(if restore {
                    "Restore previous"
                } else {
                    "Choose"
                }),
            );
        }
        let entry = matches!(st.layer.as_str(), "osk" | "text-entry");
        sg("TextEntry", "active", b(entry));
        let owner = if entry { st.layer_params.as_str() } else { "" };
        self.push_part(
            "entry",
            format!("{owner}|{}", flags.no_before_cursor),
            || self.text_entry(inst, owner),
        );
        // Forms: Properties of the route's game on its route, Settings elsewhere
        let form_game = self.form_game();
        let form_key = if st.route == "properties" {
            format!("properties:{form_game}:{}", st.form_page)
        } else {
            "settings".into()
        };
        self.push_part("form", form_key, || {
            sg(
                "Forms",
                "current",
                if st.route == "properties" {
                    self.properties_form(form_game, st.form_page)
                } else {
                    self.settings_form()
                },
            )
        });
        // Manage (organizer pages) and Rules (the rule editor), by the params of `categories`
        let mp = if st.route == "categories" {
            st.route_params.as_str()
        } else {
            ""
        };
        let (kind, title, add) = Self::manage_meta(mp);
        let n_managed = self.managed_rows(mp).len();
        sg(
            "Manage",
            "selected",
            n(st.manage_selected.min(n_managed.saturating_sub(1)) as f64),
        );
        self.push_part("manage", mp.to_string(), || {
            sg("Manage", "kind", s(kind));
            sg("Manage", "title", s(title));
            sg("Manage", "items", self.managed_rows(mp).into_value());
            sg("Manage", "can-add", b(true));
            sg("Manage", "add-label", s(add));
        });
        self.push_part("rules", mp.to_string(), || self.rules(inst, mp));
        // the open menu (context menu of the selected game)
        let game = global.and_then(|g| self.game_at(g));
        let menu_key = format!(
            "{global:?}|{}|{}|{}|{:?}|{}",
            flags.undo, st.toggled_favourites_len, st.layer, st.menu_target, view.kind
        );
        let target = st
            .menu_target
            .clone()
            .filter(|_| st.layer == "context-menu");
        self.push_part("menu", menu_key, || {
            if !self.target_menu(inst, target.as_deref()) {
                self.menu(inst, game.as_ref(), view.kind, st.layer == "submenu")
            }
        });
        // 1 for a menu, 2 for its submenu (`Actions.open-sub`), as the app sends it
        sg(
            "Actions",
            "menu-depth",
            n(if st.layer == "submenu" { 2.0 } else { 1.0 }),
        );
        sg(
            "Input",
            "hints",
            ApiSchema::model(self.hints(&st.route, &st.layer)),
        );
        sg("Reader", "open", b(st.route == "reader"));
        sg("Attract", "active", b(st.route == "attract"));
        sg(
            "Video",
            "active",
            b(self.case != MockCase::NoTrailer && !self.is_empty()),
        );
        sg("Video", "fade", n(1.0));
        let (status, slow, failed, message, elapsed, cancel) = match self.case {
            MockCase::SplashFailed => (
                "Failed",
                false,
                true,
                "The game closed before it opened. Check its launch options.",
                6,
                false,
            ),
            MockCase::SplashSlow => (
                "Starting",
                true,
                false,
                "Still starting, some games take a while the first time.",
                45,
                true,
            ),
            _ => ("Starting", false, false, "", 0, true),
        };
        let splash = self
            .sc("SplashInfo")
            .set("active", st.route == "splash")
            .set("name", "Mock Game")
            .set("status", status)
            .set("slow", slow)
            .set("failed", failed)
            .set("message", message)
            .set("elapsed-s", elapsed)
            .set("can-cancel", cancel)
            .set(
                "line",
                if message.is_empty() && slow {
                    "Still starting..."
                } else {
                    message
                },
            )
            .build();
        sg("Session", "splash", splash);
    }

    /// The rule editor for `rules:<id>` (6.10).
    fn rules(&self, inst: &ComponentInstance, params: &str) {
        let sg = |g: &str, p: &str, v: Value| self.set(inst, g, p, v);
        let new_rule = params == "rules:new";
        let editing = self.case == MockCase::FormDirty;
        sg(
            "Rules",
            "name",
            s(if new_rule { "" } else { "Short Wine games" }),
        );
        sg("Rules", "nodes", self.rule_nodes(params).into_value());
        sg(
            "Rules",
            "match-count",
            n(if self.counted() {
                if new_rule { self.len() as f64 } else { 7.0 }
            } else {
                -1.0
            }),
        );
        sg(
            "Rules",
            "sentence",
            s(if new_rule {
                "All games"
            } else {
                "All of: Runner is Wine or Linux; Play time is under 5 hours; none of: Tag has Backlog"
            }),
        );
        let fieldc = |id: &str, label: &str, ns: &str| {
            self.sc("Choice")
                .set("id", id)
                .set("label", label)
                .set("detail", ns)
                .set("checked", false)
                .set("enabled", true)
                .build()
        };
        sg(
            "Rules",
            "fields",
            vec![
                fieldc("core.name", "Name", "core"),
                fieldc("core.runner", "Runner", "core"),
                fieldc("play.total_seconds", "Play time", "play"),
                fieldc("state.tag", "Tag", "state"),
                fieldc("custom.difficulty", "Difficulty", "custom"),
            ]
            .into_value(),
        );
        let sort = if self.case == MockCase::RuleMissing {
            "play.last_played"
        } else {
            ""
        };
        sg("Rules", "sort", s(sort));
        // 1.22: the words of the rule page
        sg(
            "Rules",
            "match-text",
            s(if new_rule {
                "All games"
            } else {
                "3 games match"
            }),
        );
        sg(
            "Rules",
            "title-text",
            s(if new_rule {
                "New playlist"
            } else {
                "Short Wine games"
            }),
        );
        sg(
            "Rules",
            "sort-text",
            s(if sort.is_empty() {
                "Default"
            } else {
                "Last played"
            }),
        );
        sg(
            "Rules",
            "limit-text",
            s(if self.case == MockCase::RuleMissing {
                "25"
            } else {
                "No limit"
            }),
        );
        sg(
            "Rules",
            "sorts",
            vec![
                self.choice("", "Default", sort.is_empty()),
                self.choice("core.name", "Name", false),
                self.choice("play.last_played", "Last played", !sort.is_empty()),
            ]
            .into_value(),
        );
        sg(
            "Rules",
            "limit",
            n(if self.case == MockCase::RuleMissing {
                25.0
            } else {
                0.0
            }),
        );
        sg("Rules", "dirty", b(editing));
        sg("Rules", "can-save", b(self.case != MockCase::ErrorText));
        sg(
            "Rules",
            "error",
            s(if self.case == MockCase::ErrorText {
                "Rule damaged: a value is too long. Save replaces it."
            } else {
                ""
            }),
        );
    }

    /// How many rows the context menu of `target` has when the target is not a game: the Undo menu
    /// (`""`, one row while an undo is pending), a built-in tab (none), a category or playlist (the
    /// collection menu). `None`: a game key or another 1.2 target, whose menu the mock always has.
    pub(super) fn menu_rows_for(&self, target: &str) -> Option<usize> {
        if target.is_empty() {
            return Some(usize::from(self.flags.get().undo));
        }
        self.collection_rows()
            .iter()
            .find(|c| c.id == target)
            .map(|c| if c.builtin { 0 } else { 4 })
    }

    /// The Undo menu (`""`) or the collection menu of a category or playlist (6.0, 6.1); false
    /// when the target is a game or the page set the layer (the menu is [`Self::menu`]).
    fn target_menu(&self, inst: &ComponentInstance, target: Option<&str>) -> bool {
        let sg = |g: &str, p: &str, v: Value| self.set(inst, g, p, v);
        let Some(target) = target else {
            return false;
        };
        if target.is_empty() {
            let rows = if self.flags.get().undo {
                vec![self.action("undo:t1", &self.undo_label(), "undo")]
            } else {
                vec![]
            };
            sg("Actions", "menu", ApiSchema::model(rows));
            sg("Actions", "menu-title", s("Undo"));
            sg("Actions", "menu-state", s("normal"));
            sg("Actions", "menu-target-kind", s("undo"));
            sg("Actions", "menu-target-id", s(""));
            return true;
        }
        let Some(c) = self.collection_rows().into_iter().find(|c| c.id == target) else {
            return false;
        };
        let rows = if c.builtin {
            vec![]
        } else {
            vec![
                self.action("collection.rename", "Rename", "organize"),
                self.action("collection.delete", "Delete", "organize"),
                self.action("collection.pin", "Show on tab strip", "organize"),
                self.action("nav.categories", "Manage categories", "organize"),
            ]
        };
        sg("Actions", "menu", ApiSchema::model(rows));
        sg("Actions", "menu-title", s(&c.name));
        sg("Actions", "menu-state", s("normal"));
        sg("Actions", "menu-target-kind", s("collection"));
        sg("Actions", "menu-target-id", s(&c.id));
        true
    }

    /// The context menu of `game` (6.1) in a view of `view_kind`, or its Status submenu, and
    /// its target.
    fn menu(&self, inst: &ComponentInstance, game: Option<&Value>, view_kind: &str, sub: bool) {
        let sg = |g: &str, p: &str, v: Value| self.set(inst, g, p, v);
        let field = |f: &str| match game {
            Some(Value::Struct(st)) => st.get_field(f).cloned(),
            _ => None,
        };
        let menu_state = if matches!(field("running"), Some(Value::Bool(true))) {
            "running"
        } else if matches!(field("hidden"), Some(Value::Bool(true))) {
            "hidden"
        } else {
            "normal"
        };
        let rows = if sub {
            self.status_menu(game)
        } else {
            self.game_menu(game, view_kind)
        };
        sg("Actions", "menu", ApiSchema::model(rows));
        let title = match field("name") {
            Some(Value::String(x)) => x.to_string(),
            _ => "Mock Game".into(),
        };
        sg("Actions", "menu-title", s(&title));
        sg("Actions", "menu-state", s(menu_state));
        sg("Actions", "menu-target-kind", s("game"));
        sg(
            "Actions",
            "menu-target-id",
            s(&game.and_then(Self::key_of).unwrap_or_default()),
        );
    }
}
