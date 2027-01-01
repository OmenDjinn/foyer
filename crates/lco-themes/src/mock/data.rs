//! The mock's data: the games and their rows, badges, fields and details, the collections, presets,
//! organizer pages and rule trees, the menus, hints and toasts.

use super::*;

impl MockApp {
    pub(super) fn sc(&self, name: &str) -> crate::schema::Row<'_> {
        self.schema.row(name)
    }

    pub(super) fn runner_of(&self, i: usize) -> (&'static str, &'static str) {
        if self.case == MockCase::RunnerUnknown && i == 0 {
            // an open runner id with no glyph anywhere (spec 6.5: the chip alone, never a blank)
            return ("mystery-runner", "Mystery Runner");
        }
        [("wine", "Wine"), ("linux", "Linux"), ("steam", "Steam")][i % 3]
    }

    /// The chip text of a runner id (`runner_of`'s labels).
    pub(super) fn runner_label_of(&self, runner: &str) -> String {
        match runner {
            "mystery-runner" => "Mystery Runner",
            "wine" => "Wine",
            "linux" => "Linux",
            "steam" => "Steam",
            _ => "",
        }
        .to_string()
    }

    #[allow(clippy::too_many_arguments)]
    fn badge(
        &self,
        key: &str,
        label: &str,
        kind: &str,
        tone: &str,
        importance: i32,
        scope: &str,
        source: &str,
        description: &str,
    ) -> crate::schema::Row<'_> {
        self.sc("Badge")
            .set("key", key)
            .set("label", label)
            .set("kind", kind)
            .set("tone", tone)
            .set("progress", -1.0f32)
            .set("importance", importance)
            .set("scope", scope)
            .set("color-token", "")
            .set("source", source)
            .set("description", description)
    }

    fn badges(&self, i: usize, fav: bool, running: bool) -> Vec<Value> {
        let core = "core";
        if self.case == MockCase::Badges12 && i == 0 {
            // 12 badges in one slot, an unknown key among them (spec 10.3 `badges-tile`, 7.5)
            return vec![
                self.badge(
                    "running",
                    "Running",
                    "status",
                    "good",
                    100,
                    "both",
                    core,
                    "The game is running",
                )
                .build(),
                self.badge(
                    "favourite",
                    "Favourite",
                    "flag",
                    "accent",
                    90,
                    "tile",
                    core,
                    "In your favourites",
                )
                .build(),
                self.badge(
                    "status",
                    "Playing",
                    "status",
                    "info",
                    70,
                    "both",
                    core,
                    "Your status for this game",
                )
                .build(),
                self.badge(
                    "new",
                    "New",
                    "flag",
                    "info",
                    60,
                    "tile",
                    core,
                    "Added this week",
                )
                .build(),
                self.badge(
                    "rating",
                    "Rated 8",
                    "rating",
                    "neutral",
                    55,
                    "both",
                    core,
                    "Your rating, 8 of 10",
                )
                .set("value", "8")
                .build(),
                self.badge(
                    "tag",
                    "Co-op",
                    "tag",
                    "neutral",
                    50,
                    "both",
                    core,
                    "Tag: Co-op",
                )
                .set("color-token", "teal")
                .build(),
                self.badge(
                    "installed",
                    "Installed",
                    "status",
                    "good",
                    10,
                    "page",
                    core,
                    "Installed in Lutris",
                )
                .build(),
                self.badge(
                    "protondb",
                    "Gold",
                    "tier",
                    "warn",
                    45,
                    "both",
                    "dev.example.protondb",
                    "ProtonDB: Gold",
                )
                .build(),
                self.badge(
                    "controller",
                    "Pad",
                    "feature",
                    "good",
                    40,
                    "tile",
                    "dev.example.protondb",
                    "Full controller support",
                )
                .build(),
                self.badge(
                    "achievements",
                    "12/40",
                    "progress",
                    "info",
                    35,
                    "page",
                    "dev.example.achievements",
                    "12 of 40 achievements",
                )
                .set("progress", 0.3f32)
                .build(),
                self.badge(
                    "hltb",
                    "12 h",
                    "duration",
                    "neutral",
                    30,
                    "page",
                    "dev.example.hltb",
                    "Main story: 12 hours",
                )
                .build(),
                self.badge(
                    "x.mock.never-heard-of",
                    "Mystery",
                    "mystery",
                    "neutral",
                    20,
                    "tile",
                    "dev.example.mystery",
                    "A badge no theme knows: drawn as a pill",
                )
                .set("color-token", "purple")
                .build(),
            ];
        }
        let mut v = vec![];
        if running {
            v.push(
                self.badge(
                    "running",
                    "Running",
                    "status",
                    "good",
                    100,
                    "both",
                    core,
                    "The game is running",
                )
                .build(),
            );
        }
        if fav {
            v.push(
                self.badge(
                    "favourite",
                    "Favourite",
                    "flag",
                    "accent",
                    90,
                    "tile",
                    core,
                    "In your favourites",
                )
                .build(),
            );
        }
        if self.case == MockCase::StaleGame && i == 9 {
            // D64: the facts of this game are unknown while its old entries are checked
            v.push(
                self.badge(
                    "status-unknown",
                    "Status unknown",
                    "status",
                    "warn",
                    80,
                    "both",
                    core,
                    "Checking this game's old entries",
                )
                .build(),
            );
        }
        v.push(
            self.badge(
                "installed",
                "Installed",
                "status",
                "good",
                10,
                "page",
                core,
                "Installed in Lutris",
            )
            .build(),
        );
        v
    }

    pub(super) fn game_row(&self, i: usize, tile: &Image, flip_fav: bool) -> Value {
        let running = self.case == MockCase::Running && i == 0;
        let stale = self.case == MockCase::StaleGame && i == 9;
        // a stale game's favourite is unknown, never shown as one (D64)
        let fav = (i.is_multiple_of(7) != flip_fav) && !stale;
        let art = self.case != MockCase::NoArt;
        let name = self.names.get(i).cloned().unwrap_or_default();
        let playtime = (i as i64 * 5417) % 400_000;
        let (runner, runner_label) = self.runner_of(i);
        // a Steam game's time comes from Steam (phase 5), never from Lutris (5.5, D76, R1-6, the
        // user's rule): the 1.1 sentinel -1, "Playtime unknown", no playtime in the subtitle, and
        // the Lutris start as a labelled fact or "Unknown" (verification 3, spec-5)
        let steam = Self::steam_time_unknown(runner);
        let (playtime_s, playtime_text, last_s, last_text, subtitle) = if steam {
            (
                -1,
                "Playtime unknown".to_string(),
                -1,
                match Self::lutris_start_of(i) {
                    Some(d) => format!("Last started in Lutris: {d}"),
                    None => "Unknown".to_string(),
                },
                runner_label.to_string(),
            )
        } else {
            (
                playtime as i32,
                format!("{} h", playtime / 3600),
                1_700_000_000 + i as i32,
                "2 days ago".to_string(),
                format!("{runner_label}, {} h played", playtime / 3600),
            )
        };
        // 1.21: what a theme used to work out of the row
        let second_line = if playtime_s >= 0 && !runner_label.is_empty() {
            runner_label.to_string()
        } else {
            subtitle.clone()
        };
        let hours_text = if playtime_s < 0 {
            String::new()
        } else {
            format!("{} h", playtime / 3600)
        };
        let played_line = if !playtime_text.is_empty() {
            playtime_text.clone()
        } else if !hours_text.is_empty() {
            format!("{hours_text} played")
        } else {
            String::new()
        };
        let last_line = if last_text.is_empty() || last_text == "Unknown" {
            "Last played \u{2014}".to_string()
        } else {
            last_text.clone()
        };
        self.sc("Game")
            .set("key", format!("g1-{i:016x}"))
            .set("name", name.clone())
            .set("sort-name", name.to_lowercase())
            .set("slug", format!("mock-game-{i}"))
            .set("runner", runner)
            .set(
                "runner-label",
                if self.flags.get().no_runner_label {
                    ""
                } else {
                    runner_label
                },
            )
            .set("platform", "PC")
            .set("store", "lutris")
            .set("state", if running { "running" } else { "ready" })
            .set("installed", true)
            .set("running", running)
            .set("favourite", fav)
            .set("hidden", Self::is_hidden_in(self.case, i))
            .set("is-new", i % 11 == 3)
            .set("playtime-s", playtime_s)
            .set("last-played-s", last_s)
            .set("playtime-text", playtime_text)
            .set("last-played-text", last_text)
            .set("second-line", second_line)
            .set("hours-text", hours_text)
            .set("last-text", last_line)
            .set("played-line", played_line)
            // 1.22: the lines under the cover
            .set("side-lines", "Wine\n24 hours\nPlayed yesterday")
            // 1.21: the bars of the profile page: against the longest game, and against all time
            .set("playtime-part", 0.5f32)
            .set("playtime-share", 0.25f32)
            .set("playtime-share-text", "25 %")
            .set("tile-generated", !art)
            .set("tile", tile.clone())
            .set("cover", if art { tile.clone() } else { Image::default() })
            .set("has-cover", art)
            .set("accent", Color::from_rgb_u8(120, 80, 200))
            .set("has-accent", art)
            .set("progress", -1.0f32)
            .set(
                "subtitle",
                if stale {
                    "Status unknown".to_string()
                } else {
                    subtitle
                },
            )
            .set("badges", self.badges(i, fav, running))
            .build()
    }

    pub(super) fn game_at(&self, i: usize) -> Option<Value> {
        self.games.row_data(i)
    }

    /// The list of `route` with `params` (6.5, 6.6): the hidden games on `hidden` (and on
    /// `collection` with the id `hidden`); on `collection` with a collection id, that collection:
    /// Favourites lists the favourites, Recent the first ten games, a category or a playlist as
    /// many games as its count (so a count of 0 is an empty view); anything else is All.
    pub(super) fn view(&self, route: &str, params: &str) -> View {
        let all = || View {
            id: "all".into(),
            title: "All games".into(),
            kind: "all",
            idx: None,
        };
        let hidden = || View {
            id: "hidden".into(),
            title: "Hidden games".into(),
            kind: "hidden",
            idx: Some(self.hidden_idx.clone()),
        };
        match route {
            "hidden" => hidden(),
            "collection" if params == "hidden" => hidden(),
            "collection" => {
                let Some(c) = self.collection_rows().into_iter().find(|c| c.id == params) else {
                    return all();
                };
                let idx = match c.kind {
                    "all" => None,
                    "favourites" => Some(
                        (0..self.len())
                            .filter(|i| {
                                matches!(
                                    self.game_at(*i).and_then(|g| match g {
                                        Value::Struct(s) => s.get_field("favourite").cloned(),
                                        _ => None,
                                    }),
                                    Some(Value::Bool(true))
                                )
                            })
                            .collect(),
                    ),
                    _ => Some((0..(c.count.max(0) as usize).min(self.len())).collect()),
                };
                View {
                    id: c.id,
                    title: c.name,
                    kind: c.kind,
                    idx,
                }
            }
            _ => all(),
        }
    }

    /// The list the current page shows ([`Self::view`] of the route and its params).
    pub(super) fn current_view(&self) -> View {
        let st = self.state.borrow();
        let (r, p) = (st.route.clone(), st.route_params.clone());
        drop(st);
        self.view(&r, &p)
    }

    /// How many games the current view lists.
    pub(super) fn view_len(&self) -> usize {
        self.current_view().len(self.len())
    }

    /// The library index of the game at `i` in the current view.
    pub(super) fn view_global(&self, i: usize) -> Option<usize> {
        match self.current_view().idx {
            Some(v) => v.get(i).copied(),
            None => (i < self.len()).then_some(i),
        }
    }

    pub(super) fn key_of(v: &Value) -> Option<String> {
        match v {
            Value::Struct(st) => match st.get_field("key") {
                Some(Value::String(k)) => Some(k.to_string()),
                _ => None,
            },
            _ => None,
        }
    }

    /// The view index of the game with `key`.
    pub(super) fn view_find(&self, key: &str) -> Option<usize> {
        let g = self.index_of_key(key)?;
        match self.current_view().idx {
            Some(v) => v.iter().position(|i| *i == g),
            None => Some(g),
        }
    }

    /// The library index of a game key (`g1-` and 16 hex digits, as `game_row` writes them).
    pub(super) fn index_of_key(&self, key: &str) -> Option<usize> {
        let hex = key.strip_prefix("g1-").filter(|h| h.len() == 16)?;
        let i = usize::from_str_radix(hex, 16).ok()?;
        (i < self.len()).then_some(i)
    }

    /// The game a status belongs to (`STATUSES` id): Playing, Finished, none, Completed 100%,
    /// Abandoned, in turn (a game with no status shows none, D23).
    pub(super) fn status_of(i: usize) -> Option<&'static str> {
        [Some("s1"), Some("s2"), None, Some("s3"), Some("s4")][i % 5]
    }

    /// A game whose playtime the mock cannot know: a Steam game has no Steam time in phase 4
    /// (5.5, D76: only the source `steam` makes it known, and that reader is phase 5).
    fn steam_time_unknown(runner: &str) -> bool {
        runner == "steam"
    }

    /// The date Lutris recorded for the last start of game `i` (the mock's date text), or `None`:
    /// a few Steam games were never started through Lutris (8, 17, 26, 35), so the tile shows
    /// "Unknown" and the page has no "Last started in Lutris" field.
    fn lutris_start_of(i: usize) -> Option<&'static str> {
        (i % 9 != 8).then_some("2 days ago")
    }

    /// The page fields of game `i`. A Steam game (5.5): play time and last played unknown (the em
    /// dash state; play time says "Playtime unknown"), and the Lutris start as its own field
    /// "Last started in Lutris" (source "Lutris, live") when Lutris holds one.
    fn fields(&self, i: usize) -> Vec<Value> {
        let unknown = self.case == MockCase::Unknown;
        let steam = Self::steam_time_unknown(self.runner_of(i).0);
        let row = |key: &str, label: &str, kind: &str, state: &str, text: &str, group: &str| {
            self.sc("Field")
                .set("key", key)
                .set("label", label)
                .set("kind", kind)
                .set("state", state)
                .set("text", if state == "value" { text } else { "" })
                .set("progress", -1.0f32)
                // 1.14: the few that matter most, higher first, as NXE ranks them
                .set(
                    "rank",
                    match key {
                        "protondb_tier" => 5,
                        "playtime" => 2,
                        "disk_size" => 1,
                        _ => 0,
                    },
                )
                // unknown (-1) unless a value was read from a source
                .set("as-of-s", if state == "value" { 1_700_000_000 } else { -1 })
                .set("group", group)
                .set("source", "lutris")
                // 1.21: the badge words of the four facts a page shows as badges
                .set(
                    "badge",
                    match key {
                        "protondb_tier" | "runner" if state == "value" => text.to_string(),
                        "reviews" | "deck" if state == "value" => format!("{label} {text}"),
                        _ => String::new(),
                    },
                )
                .set(
                    "provenance",
                    if state == "value" {
                        "Lutris, today"
                    } else {
                        ""
                    },
                )
        };
        let mk = |key: &str, label: &str, kind: &str, state: &str, text: &str, group: &str| {
            row(key, label, kind, state, text, group).build()
        };
        let st = if unknown { "unknown" } else { "value" };
        let mut v = if steam {
            let mut v = vec![
                row("playtime", "Play time", "duration", "unknown", "", "stats")
                    .set("text", "Playtime unknown")
                    .build(),
                mk("last_played", "Last played", "date", "unknown", "", "stats"),
            ];
            if Self::lutris_start_of(i).is_some() {
                v.push(
                    row(
                        "last_started_lutris",
                        "Last started in Lutris",
                        "date",
                        "value",
                        "12 Mar 2026",
                        "stats",
                    )
                    .set("provenance", "Lutris, live")
                    .build(),
                );
            }
            v
        } else {
            vec![
                mk(
                    "playtime",
                    "Play time",
                    "duration",
                    "value",
                    "38 h",
                    "stats",
                ),
                mk(
                    "last_played",
                    "Last played",
                    "date",
                    "value",
                    "12 Mar 2026",
                    "stats",
                ),
            ]
        };
        v.extend([
            mk("protondb_tier", "ProtonDB", "tier", st, "Gold", "badges"),
            mk(
                "hltb_main",
                "Main story",
                "duration",
                if unknown { "unknown" } else { "loading" },
                "",
                "stats",
            ),
            mk("genre", "Genre", "list", st, "Action, Adventure", "details"),
            mk(
                "x.mock.extra",
                "Extension field",
                "text",
                st,
                "something a theme does not know",
                "mock-group",
            ),
        ]);
        v
    }

    /// the pictures of the game at this place
    pub(super) fn media(&self, i: usize) -> Value {
        let tile = px(i as u32 % 6, 64, 36);
        let art = self.case != MockCase::NoArt;
        self.sc("MediaSet")
            .set("tile", tile.clone())
            .set("cover", if art { tile.clone() } else { Image::default() })
            .set(
                "hero",
                if art {
                    px(9, 128, 72)
                } else {
                    Image::default()
                },
            )
            .set(
                "hero-blur",
                if art { px(8, 16, 9) } else { Image::default() },
            )
            .set("has-cover", art)
            .set("has-hero", art)
            .set("cover-aspect", if art { 0.667f32 } else { 0.0 })
            .set("accent", Color::from_rgb_u8(120, 80, 200))
            .set("has-accent", art)
            .set("has-hero-blur", art)
            .set("tile-generated", !art)
            .set("has-video", self.case != MockCase::NoTrailer)
            .build()
    }

    pub(super) fn detail(&self, i: usize) -> Value {
        let g = self.game_at(i);
        let media = self.media(i);
        self.sc("GameDetail")
            .set("game", g.unwrap_or_else(|| self.sc("Game").build()))
            // 1.22: the lines under the cover, with the source in place of how it is started
            .set("side-lines", "Wine, 24.5 GB\n24 hours\nPlayed yesterday")
            .set("media", media)
            .set(
                "description",
                if self.case == MockCase::Unknown {
                    ""
                } else {
                    "A mock game used to preview a theme. Nothing here is real data."
                },
            )
            .set("fields", self.fields(i))
            .set("screenshots", vec![px(1, 64, 36), px(2, 64, 36)])
            .set("loading", self.case == MockCase::Loading)
            .set(
                "about",
                if self.case == MockCase::Unknown {
                    ""
                } else {
                    "A mock game used to preview a theme."
                },
            )
            .set("about-label", "About")
            .set(
                "size-text",
                if self.case == MockCase::Unknown {
                    ""
                } else {
                    "24.5 GB"
                },
            )
            .set(
                "source-text",
                if self.case == MockCase::Unknown {
                    ""
                } else {
                    "Wine, 24.5 GB"
                },
            )
            .build()
    }

    pub(super) fn category_rows(&self) -> Vec<Coll> {
        let cat = |id: String, name: String, count: i32, summary: &'static str| Coll {
            id,
            name,
            kind: "category",
            count,
            builtin: false,
            smart: false,
            summary,
            token: "",
            pinned: true,
        };
        match self.case {
            MockCase::Categories(k) => (0..k)
                .map(|i| {
                    if i == 1 {
                        cat(
                            "cat-lm".into(),
                            "Local Multiplayer".into(),
                            12,
                            "From Lutris",
                        )
                    } else {
                        cat(
                            format!("cat{i}"),
                            format!("Category {:03}", i + 1),
                            (i % 13) as i32,
                            "",
                        )
                    }
                })
                .collect(),
            MockCase::Tabs40 => (0..37)
                .map(|i| {
                    if i == 0 {
                        cat(
                            "cat-lm".into(),
                            "Local Multiplayer".into(),
                            12,
                            "From Lutris",
                        )
                    } else {
                        cat(
                            format!("cat{i}"),
                            format!("Category {:02}", i + 1),
                            i % 9,
                            "",
                        )
                    }
                })
                .collect(),
            _ => vec![
                cat("cat1".into(), "Shooters".into(), 4, ""),
                cat(
                    "cat-lm".into(),
                    "Local Multiplayer".into(),
                    12,
                    "From Lutris",
                ),
                cat("cat3".into(), "Unfinished".into(), 0, ""),
            ],
        }
    }

    fn playlist_rows(&self) -> Vec<Coll> {
        if matches!(self.case, MockCase::Tabs40 | MockCase::Categories(_)) {
            return vec![];
        }
        vec![
            Coll {
                id: "pl1".into(),
                name: "Short Wine games".into(),
                kind: "playlist",
                count: 7,
                builtin: false,
                smart: true,
                summary: "All of: Runner is Wine; Play time is under 5 hours",
                token: "orange",
                pinned: true,
            },
            // a playlist no game matches, taken off the tab strip (`playlist-empty`, 6.5)
            Coll {
                id: "pl2".into(),
                name: "Linux co-op".into(),
                kind: "playlist",
                count: 0,
                builtin: false,
                smart: true,
                summary: "All of: Runner is Linux; Tag is Co-op",
                token: "",
                pinned: false,
            },
        ]
    }

    fn builtin_rows(&self, with_hidden: bool) -> Vec<Coll> {
        let bi = |id: &str, name: &str, kind: &'static str, count: usize| Coll {
            id: id.into(),
            name: name.into(),
            kind,
            count: count as i32,
            builtin: true,
            smart: false,
            summary: "",
            token: "",
            pinned: kind != "hidden",
        };
        let mut v = vec![
            bi("all", "All", "all", self.len()),
            bi("favourites", "Favourites", "favourites", 6),
            bi("recent", "Recent", "recent", 10),
        ];
        if with_hidden {
            v.push(bi(
                "hidden",
                "Hidden games",
                "hidden",
                self.hidden_idx.len(),
            ));
        }
        v
    }

    /// The tab strip: the built-in tabs, then every pinned category and playlist (D17, D80).
    pub(super) fn tab_rows(&self) -> Vec<Coll> {
        let mut v = self.builtin_rows(false);
        v.extend(self.category_rows());
        v.extend(self.playlist_rows().into_iter().filter(|c| c.pinned));
        v
    }

    /// The Categories page: built-in (Hidden games included), categories, smart playlists.
    pub(super) fn collection_rows(&self) -> Vec<Coll> {
        let mut v = self.builtin_rows(true);
        v.extend(self.category_rows());
        v.extend(self.playlist_rows());
        v
    }

    pub(super) fn collection(&self, c: &Coll, active: bool) -> Value {
        let name = if c.id == "all" && self.flags.get().hint_label {
            "Everything".to_string()
        } else {
            c.name.clone()
        };
        self.sc("Collection")
            .set("id", c.id.clone())
            .set("name", name)
            .set("kind", c.kind)
            .set("count", c.count)
            // 1.22: the side panel's text
            .set("side-text", "Collection\n3 games\n\nMock summary")
            .set("active", active)
            .set("pinned", c.pinned)
            .set("builtin", c.builtin)
            .set("smart", c.smart)
            .set("summary", c.summary)
            .set("color-token", c.token)
            .set("has-count", self.counted())
            .set("count-text", self.count_words(c.count, self.counted()))
            .set(
                "kind-text",
                if c.kind == "playlist" {
                    "Smart playlist"
                } else if c.builtin {
                    "Built in"
                } else {
                    "Collection"
                },
            )
            .set("enabled", true)
            .set("can-rename", !c.builtin)
            .set("can-delete", !c.builtin)
            .build()
    }

    /// Rewrite the two tabs whose `active` changed (the model is shared; Categories(500) has 503).
    pub(super) fn set_active_tab(&self, i: usize) {
        let old = std::mem::replace(&mut self.state.borrow_mut().active_tab, i);
        let rows = self.tab_rows();
        for k in [old, i] {
            if let Some(c) = rows.get(k) {
                self.tabs.set_row_data(k, self.collection(c, k == i));
            }
        }
    }

    pub(super) fn presets(&self) -> Vec<Value> {
        let p = |id: &str, name: &str, summary: &str, count: i32, active: bool| {
            self.sc("Preset")
                .set("id", id)
                .set("name", name)
                .set("summary", summary)
                .set("count", count)
                .set("has-count", self.counted())
                // 1.22: the bare count, "—" while unknown
                .set(
                    "count-text",
                    if self.counted() {
                        count.to_string()
                    } else {
                        "\u{2014}".to_string()
                    },
                )
                .set("builtin", false)
                .set("active", active)
                .build()
        };
        vec![
            p("p1", "Wine only", "Runner: Wine", 14, true),
            p("p2", "Co-op tonight", "Tag: Co-op; not Finished", 5, false),
            p(
                "p3",
                "Never played",
                "Never played (Steam games skipped until phase 5)",
                9,
                false,
            ),
        ]
    }

    #[allow(clippy::too_many_arguments)]
    fn managed(
        &self,
        id: &str,
        label: &str,
        detail: &str,
        count: i32,
        token: &str,
        builtin: bool,
        can_move: bool,
        flag: Option<(&str, bool)>,
        summary: &str,
    ) -> Value {
        let error = if self.case == MockCase::ErrorText && id == "t2" {
            "A tag with that name exists"
        } else {
            ""
        };
        self.sc("ManagedItem")
            .set("id", id)
            .set("label", label)
            .set("detail", detail)
            .set("count", count)
            .set("has-count", self.counted())
            .set("color-token", token)
            .set("builtin", builtin)
            .set("can-rename", true)
            .set("can-delete", !builtin)
            .set("can-move", can_move)
            .set("flag", flag.is_some_and(|f| f.1))
            .set("flag-label", flag.map(|f| f.0).unwrap_or(""))
            // 1.22: the side panel's text
            .set("side-text", "3 games\nMock detail\n\nMock summary")
            .set("summary", summary)
            .set("error", error)
            .set("count-text", self.count_words(count, self.counted()))
            .set(
                "flag-text",
                match flag {
                    Some((label, on)) if !label.is_empty() => {
                        format!("{label}: {}", if on { "On" } else { "Off" })
                    }
                    _ => String::new(),
                },
            )
            .build()
    }

    /// 1.21: "—", "1 game" or "N games" (what `ui_words::count_or_dash` says in the real hosts).
    pub(super) fn count_words(&self, count: i32, has: bool) -> String {
        if !has {
            "\u{2014}".to_string()
        } else if count == 1 {
            "1 game".to_string()
        } else {
            format!("{count} games")
        }
    }

    /// The organizer page's rows for `organizer:<kind>` (tags by default).
    pub(super) fn managed_rows(&self, params: &str) -> Vec<Value> {
        match params.strip_prefix("organizer:").unwrap_or("tags") {
            "statuses" => vec![
                self.managed(
                    STATUSES[0].0,
                    STATUSES[0].1,
                    "",
                    6,
                    "blue",
                    true,
                    true,
                    Some(("Counts as finished", false)),
                    "",
                ),
                self.managed(
                    STATUSES[1].0,
                    STATUSES[1].1,
                    "",
                    11,
                    "green",
                    true,
                    true,
                    Some(("Counts as finished", true)),
                    "",
                ),
                self.managed(
                    STATUSES[2].0,
                    STATUSES[2].1,
                    "",
                    2,
                    "green",
                    false,
                    true,
                    Some(("Counts as finished", true)),
                    "",
                ),
                self.managed(
                    STATUSES[3].0,
                    STATUSES[3].1,
                    "",
                    4,
                    "grey",
                    false,
                    true,
                    Some(("Counts as finished", false)),
                    "",
                ),
            ],
            "fields" => vec![
                self.managed(
                    "f1",
                    "Notes on mods",
                    "Text",
                    3,
                    "",
                    false,
                    true,
                    Some(("Show in filters", false)),
                    "",
                ),
                self.managed(
                    "f2",
                    "Difficulty",
                    "One of a list",
                    8,
                    "",
                    false,
                    true,
                    Some(("Show in filters", true)),
                    "Easy, Normal, Hard",
                ),
                self.managed(
                    "f3",
                    "Mood",
                    "One of a list",
                    0,
                    "",
                    false,
                    true,
                    Some(("Show in filters", false)),
                    "Calm, Tense",
                ),
                self.managed(
                    "f4",
                    "Hours to beat",
                    "Number",
                    5,
                    "",
                    false,
                    true,
                    Some(("Show in filters", true)),
                    "",
                ),
            ],
            _ => vec![
                self.managed("t1", "Co-op", "", 12, "teal", false, false, None, ""),
                self.managed("t2", "Couch", "", 5, "orange", false, false, None, ""),
                self.managed("t3", "Backlog", "", 30, "", false, false, None, ""),
                self.managed("t4", "Speedrun", "", 0, "red", false, false, None, ""),
            ],
        }
    }

    pub(super) fn manage_meta(params: &str) -> (&'static str, &'static str, &'static str) {
        match params.strip_prefix("organizer:").unwrap_or("tags") {
            "statuses" => ("statuses", "Statuses", "New status"),
            "fields" => ("fields", "Custom fields", "New field"),
            _ => ("tags", "Tags", "New tag"),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn rule_node(
        &self,
        id: &str,
        depth: i32,
        kind: &str,
        mode: &str,
        field: (&str, &str),
        op: (&str, &str),
        value: (&str, &str, f32),
    ) -> crate::schema::Row<'_> {
        self.sc("RuleNode")
            .set("id", id)
            .set("depth", depth)
            .set("kind", kind)
            .set("mode", mode)
            .set("field", field.0)
            .set("field-label", field.1)
            .set("op", op.0)
            .set("op-label", op.1)
            .set("value-kind", value.0)
            .set("value-text", value.1)
            .set("value-num", value.2)
            .set("error", "")
            .set("missing", false)
            .set("warning", "")
            .set("hint", "")
            // 1.22: the words of the row
            .set("mode-text", if kind == "group" { "All of" } else { "" })
            .set("next-mode", if mode == "all" { "any" } else { "all" })
            .set(
                "line",
                if kind == "group" {
                    "All of".to_string()
                } else {
                    format!("{} {}", field.1, op.1)
                },
            )
    }

    /// The rule editor's tree for `rules:<id>` (`rules:new` is the root alone, 6.10 item 1).
    pub(super) fn rule_nodes(&self, params: &str) -> Vec<Value> {
        let root = |hint: &str| {
            self.rule_node(
                "root",
                0,
                "group",
                "all",
                ("", ""),
                ("", ""),
                ("none", "", 0.0),
            )
            .set("hint", hint)
            .build()
        };
        if params == "rules:new" {
            return vec![root("No rules yet. Press Menu, then Add rule here.")];
        }
        let mut v = vec![
            root(""),
            self.rule_node(
                "n1",
                1,
                "leaf",
                "",
                ("core.runner", "Runner"),
                ("in", "is one of"),
                ("enum", "Wine, Linux", 0.0),
            )
            .build(),
            self.rule_node(
                "n2",
                1,
                "leaf",
                "",
                ("play.total_seconds", "Play time"),
                ("lt", "is under"),
                ("duration", "5 hours", 18000.0),
            )
            .set(
                "hint",
                "Steam games are skipped until phase 5 (their play time comes from Steam)",
            )
            .build(),
            self.rule_node(
                "n3",
                1,
                "group",
                "none",
                ("", ""),
                ("", ""),
                ("none", "", 0.0),
            )
            .set(
                "hint",
                "Games with an unknown value are left out of \"none of\"",
            )
            .build(),
            self.rule_node(
                "n4",
                2,
                "leaf",
                "",
                ("state.tag", "Tag"),
                ("has", "has"),
                ("tag", "Backlog", 0.0),
            )
            .build(),
        ];
        if self.case == MockCase::RuleMissing {
            v.push(
                self.rule_node(
                    "n5",
                    1,
                    "leaf",
                    "",
                    ("x.gone.rating", "Field not available (extension missing?)"),
                    ("ge", "is at least"),
                    ("number", "4", 4.0),
                )
                .set("missing", true)
                .build(),
            );
            v.push(
                self.rule_node(
                    "n6",
                    1,
                    "leaf",
                    "",
                    ("core.name", "Name"),
                    ("gt", "is after"),
                    ("text", "Doom", 0.0),
                )
                .set(
                    "warning",
                    "This operator does not fit the field: the rule never matches",
                )
                .build(),
            );
        }
        if self.case == MockCase::ErrorText {
            v.push(
                self.rule_node(
                    "n7",
                    1,
                    "leaf",
                    "",
                    ("lutris.year", "Year"),
                    ("between", "is between"),
                    ("range", "2020 to 2010", 0.0),
                )
                .set("error", "From is after To")
                .build(),
            );
        }
        v
    }

    /// The context menu for the selected game (spec 6.1), Undo last while one is pending.
    /// The game a hide toast and its Undo row are about: the last hidden game of the case (none
    /// in a case without hidden games).
    fn hidden_name(&self) -> Option<String> {
        self.hidden_idx
            .last()
            .and_then(|i| self.names.get(*i).cloned())
    }

    /// The pending undo of the `undo` flag (6.0 rule 5, D35): the hide of the last hidden game
    /// in a case that has one, else a preset saved over (6.7); never a hide of a game that is
    /// still in the Library.
    pub(super) fn undo_label(&self) -> String {
        match self.hidden_name() {
            Some(n) => format!("Undo: {n} hidden"),
            None => "Undo: Preset Wine only saved".into(),
        }
    }

    /// The game menu of 6.1 for `game` in a view of `view_kind` (Remove from category only in a
    /// category view, not in a playlist).
    pub(super) fn game_menu(&self, game: Option<&Value>, view_kind: &str) -> Vec<Value> {
        let field = |f: &str| match game {
            Some(Value::Struct(st)) => st.get_field(f).cloned(),
            _ => None,
        };
        let hidden = matches!(field("hidden"), Some(Value::Bool(true)));
        let fav = matches!(field("favourite"), Some(Value::Bool(true)));
        let running = matches!(field("running"), Some(Value::Bool(true)));
        let mut v = vec![];
        if hidden {
            v.push(self.action("game.unhide", "Unhide game", "organize"));
        }
        v.push(if running {
            self.action("game.stop", "Stop", "primary")
        } else {
            self.action("game.play", "Play", "primary")
        });
        v.push(
            self.action_row("game.favourite", "Favourite", "game")
                .set("checked", fav)
                .build(),
        );
        v.push(
            self.action_row("game.categories", "Add to category...", "organize")
                .set("hint", "3 categories")
                .build(),
        );
        if view_kind == "category" {
            v.push(self.action(
                "game.remove-from-category",
                "Remove from category",
                "organize",
            ));
        }
        v.push(self.action("game.tags", "Tags...", "organize"));
        v.push(
            self.action_row("game.status", "Status", "organize")
                .set("has-submenu", true)
                .build(),
        );
        if !hidden {
            v.push(self.action("game.hide", "Hide game", "organize"));
        }
        v.push(self.action("game.properties", "Properties", "game"));
        v.push(self.action("game.details", "Details", "game"));
        if self.flags.get().undo {
            v.push(self.action("undo:t1", &self.undo_label(), "undo"));
        }
        v
    }

    /// The Status submenu of `game` (6.1: layer `submenu` from the Status row): the statuses
    /// of the organizer, the radio mark (`checked`) on the game's own, then Clear.
    pub(super) fn status_menu(&self, game: Option<&Value>) -> Vec<Value> {
        let own = game
            .and_then(Self::key_of)
            .and_then(|k| self.index_of_key(&k))
            .and_then(Self::status_of);
        let mut v: Vec<Value> = STATUSES
            .iter()
            .map(|(id, label)| {
                self.action_row(&format!("status.{id}"), label, "organize")
                    .set("checked", own == Some(*id))
                    .build()
            })
            .collect();
        v.push(self.action("status.clear", "Clear", "organize"));
        v
    }

    pub(super) fn hints(&self, route: &str, layer: &str) -> Vec<Value> {
        let hint = |g: &str, l: &str| {
            self.sc("Hint")
                .set("glyph", g)
                .set("label", l)
                .set("enabled", true)
                .set("face", g.to_uppercase())
                .build()
        };
        let mut v: Vec<(&str, String)> = match (route, layer) {
            (_, "none") if route == "hidden" => vec![
                ("a", "Open".into()),
                ("x", "Sort".into()),
                ("start", "Unhide".into()),
                ("b", "Back".into()),
            ],
            ("library", "none") => vec![
                ("a", "Open".into()),
                ("x", "Sort".into()),
                ("y", "Search".into()),
                ("select", "Filter".into()),
                ("start", "Options".into()),
                ("b", "Back".into()),
            ],
            _ => vec![
                ("a", "Select".into()),
                ("b", "Back".into()),
                ("y", "Search".into()),
            ],
        };
        if self.flags.get().hint_label {
            if let Some(h) = v.iter_mut().find(|h| h.1 == "Unhide") {
                h.1 = "Hide".into();
            } else if let Some(h) = v.first_mut() {
                h.1 = format!("{} now", h.1);
            }
        }
        v.iter().map(|(g, l)| hint(g, l)).collect()
    }

    /// `Toasts.items`: the case's toast, the hide toast of 6.6 (`hide-toast`), or none
    /// (`no-toast`).
    pub(super) fn toasts(&self) -> Value {
        let f = self.flags.get();
        // spec 6.6: the toast says where the game went, with Undo (D35, 10 s); it names a game
        // that is hidden (the last one of the case)
        let hide = |name: &str| {
            self.sc("ToastItem")
                .set("id", "t1")
                .set(
                    "text",
                    format!("{name} hidden. Find it in Main menu > Hidden games"),
                )
                .set("kind", "ok")
                .set("ms", 10000)
                .set("progress", -1.0f32)
                .set("action-label", "Undo")
                .set(
                    "shown",
                    format!("{name} hidden. Find it in Main menu > Hidden games"),
                )
                .set("serial", 1)
                .set("pinned", false)
                .build()
        };
        let hidden = self.hidden_name();
        // a case without hidden games has no game to name (`MockFlags::fit` refuses the flag)
        if f.hide_toast
            && let Some(name) = &hidden
        {
            return ApiSchema::model(vec![hide(name)]);
        }
        let toast = match (self.case, &hidden) {
            // the case with hidden games carries the hide toast (an action label in `check`)
            (MockCase::Hidden, Some(name)) => hide(name),
            (MockCase::Busy, _) => self
                .sc("ToastItem")
                .set("id", "t1")
                .set("text", "Saving...")
                .set("kind", "progress")
                .set("ms", 0)
                .set("progress", 0.4f32)
                .set("shown", "Saving...  40%")
                .set("serial", 1)
                .set("pinned", false)
                .build(),
            (MockCase::ErrorText, _) => self
                .sc("ToastItem")
                .set("id", "t1")
                .set("text", "Could not save: the disk is full")
                .set("kind", "error")
                .set("ms", 6000)
                .set("progress", -1.0f32)
                .set("shown", "Could not save: the disk is full")
                .set("serial", 1)
                .set("pinned", false)
                .build(),
            // 1.49: a controller comes while a game runs, with its battery
            (MockCase::Running, _) => self
                .sc("ToastItem")
                .set("id", "t1")
                .set("text", "Mock controller connected")
                .set("kind", "pad")
                .set("ms", 3000)
                .set("progress", -1.0f32)
                .set("shown", "Mock controller connected")
                .set("serial", 1)
                .set("pinned", false)
                .set("head", "Controller")
                .set("battery-bars", 2)
                .set("charging", true)
                .build(),
            _ => self
                .sc("ToastItem")
                .set("id", "t1")
                .set("text", "Mock toast")
                .set("kind", "info")
                .set("ms", 3000)
                .set("progress", -1.0f32)
                .set("shown", "Mock toast")
                .set("serial", 1)
                .set("pinned", false)
                .build(),
        };
        ApiSchema::model(if f.no_toast { vec![] } else { vec![toast] })
    }
}
