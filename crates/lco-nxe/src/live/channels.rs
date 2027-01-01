//! The channels of the dashboard: the rows of games, the groups under them and the choosing in them.
//! SPDX-License-Identifier: GPL-3.0-only
use super::shared::WELCOME;
use super::*;
use lco_core::arrange::Arranged;
use lco_core::ui_words::tr;

/// The channel of text cards that its last card hides (`[[channel]] id` in theme.toml).
pub(super) const WELCOME_CHANNEL: &str = "welcome";

impl Live {
    // ---- channels
    pub(super) fn second(&self) -> bool {
        self.top().page == "group"
    }
    pub(super) fn lists(&self) -> (&'static str, &'static str) {
        if self.second() {
            ("sub", "sub-current")
        } else {
            ("list", "current")
        }
    }
    pub(super) fn select(&self, c: i64, i: i64) {
        let (_, cur) = self.lists();
        self.put("Channels", cur, n(c as f64));
        if self.second() {
            self.group_detail();
        }
        if i >= 0 {
            self.at(c, i);
        }
    }
    /// 1.21: `Channels.group-detail`, the count line under the title of the open group: the games of the chosen channel
    /// ("1 game", "N games", also "0 games"); "" when the group has no channel
    pub(super) fn group_detail(&self) {
        let c = num(&self.get("Channels", "sub-current")).max(0.0) as usize;
        let count = match self.get("Channels", "sub") {
            Value::Model(m) if m.row_count() > 0 => {
                Some(m.row_data(c).map_or(0.0, |ch| num(&field(&ch, "count"))) as i64)
            }
            _ => None,
        };
        let words = lco_core::ui_words::group_detail_text(count);
        self.put("Channels", "group-detail", s(&words));
    }
    fn at(&self, c: i64, i: i64) {
        let (l, _) = self.lists();
        if c >= 0
            && let Value::Model(m) = self.get("Channels", l)
            && let Some(r) = m.row_data(c as usize)
            && num(&field(&r, "at")) as i64 != i
        {
            m.set_row_data(c as usize, with(&r, &[("at", n(i as f64))]));
            // the typed host's copy of `list` no longer equals the screen (`sub` is told by its own put)
            if l == "list" {
                self.spike.channels_edited();
            }
        }
    }
    /// The item `i` of the channel in front is in front: chosen when it is a game, then the pictures follow.
    pub(super) fn front(&self, i: i64) {
        let (l, cur) = self.lists();
        let c = num(&self.get("Channels", cur)) as i64;
        self.at(c, i);
        if let Value::Model(m) = self.get("Channels", l)
            && let Some(ch) = m.row_data(c.max(0) as usize)
            && let Value::Model(it) = field(&ch, "items")
            && let Some(x) = it.row_data(i.max(0) as usize)
            && field(&x, "has-game") == b(true)
        {
            let k = text(&field(&field(&x, "game"), "key"));
            self.choose(&k);
        }
        // the wide picture and the backdrop follow the item in front (here, not in the handler: the E3 spike's
        // typed handler calls `front` too)
        self.hero_look();
    }
    pub(super) fn item(&self, id: &str) -> Option<Value> {
        let (l, _) = self.lists();
        if let Value::Model(m) = self.get("Channels", l) {
            for ch in m.iter() {
                if let Value::Model(it) = field(&ch, "items")
                    && let Some(x) = it.iter().find(|x| text(&field(x, "id")) == id)
                {
                    return Some(x);
                }
            }
        }
        None
    }
    pub(super) fn box_of(&self, r: &Row) -> Option<Value> {
        let g = self.values.borrow().get(&r.key).cloned()?;
        Some(finish_item(&self.made(
            "item",
            &[
                ("id", s(&format!("game:{}", r.key))),
                ("kind", s("game")),
                ("label", s(&r.name)),
                ("detail", s(&r.runner_label)),
                ("game", g),
                ("has-game", b(true)),
                ("enabled", b(true)),
            ],
        )))
    }
    pub(super) fn panel(&self, id: &str, kind: &str, label: &str, more: &[(&str, Value)]) -> Value {
        finish_item(&with(
            &self.made(
                "item",
                &[
                    ("id", s(id)),
                    ("kind", s(kind)),
                    ("label", s(label)),
                    ("enabled", b(true)),
                ],
            ),
            more,
        ))
    }
    /// The collections of games: the favourites first, when there are any, then the categories of Lutris. Or the sources.
    pub(super) fn groups(&self, of: &str) -> Vec<(String, String, Vec<usize>)> {
        let l = self.rows.borrow();
        let shown: Vec<&Row> = l.iter().filter(|r| !r.hidden).collect();
        let at = |f: &dyn Fn(&Row) -> bool| {
            l.iter()
                .enumerate()
                .filter(|(_, r)| !r.hidden && f(r))
                .map(|(i, _)| i)
                .collect::<Vec<_>>()
        };
        if of == "sources" {
            self.sources(&shown)
                .into_iter()
                .map(|(id, label, _)| {
                    let v = at(&|r| r.source == id);
                    (id, label, v)
                })
                .collect()
        } else {
            let first = at(&|r| r.favourite);
            let first =
                (!first.is_empty()).then(|| (FAVOURITES.into(), "Favourites".into(), first));
            let rest = self.categories(&shown).into_iter().map(|(c, _)| {
                let v = at(&|r| r.categories.contains(&c));
                (c.clone(), c, v)
            });
            first.into_iter().chain(rest).collect()
        }
    }
    /// the rows of the dashboard, from theme.toml
    pub(super) fn channels(&self) {
        // where each stood: the place, and the id of the item there
        let old: BTreeMap<String, (f64, String)> = if let Value::Model(m) =
            self.get("Channels", "list")
        {
            m.iter()
                .map(|c| {
                    let at = num(&field(&c, "at"));
                    let front = match field(&c, "items") {
                        Value::Model(l) => l.row_data(at as usize).map(|i| text(&field(&i, "id"))),
                        _ => None,
                    };
                    (text(&field(&c, "id")), (at, front.unwrap_or_default()))
                })
                .collect()
        } else {
            Default::default()
        };
        let first = old.is_empty();
        media_icons::set(self.theme_id.is_some().then(|| self.made("action", &[])));
        // the channel in front, by its id: a channel that comes or goes moves the others
        let (old_ids, was) = self.channel_ids();
        let mut list = vec![];
        let mut start = 0;
        for t in self.list("channel") {
            let id = str_of(&t, "id");
            if id == WELCOME_CHANNEL && !self.welcome_shown() {
                continue;
            }
            let mut items: Vec<Value> = vec![];
            let mut kinds: BTreeSet<&str> = BTreeSet::new();
            let mut empty = "";
            // 1.60: a row of friends, and there are none to be had here
            let mut nobody = false;
            let limit = t.get("limit").and_then(|v| v.as_integer()).unwrap_or(500) as usize;
            for x in t
                .get("items")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default()
                .iter()
                .filter_map(|v| v.as_str())
            {
                let l = self.rows.borrow();
                let shown: Vec<&Row> = l.iter().filter(|r| !r.hidden).collect();
                match x.split_once(':').unwrap_or((x, "")) {
                    ("last", _) => {
                        kinds.insert("mixed");
                        items.push(if self.get("Profile", "has-last") == b(true) {
                            let g = self.get("Profile", "last");
                            let detail = if field(&g, "running") == b(true) {
                                "Playing now"
                            } else {
                                ""
                            };
                            let mut f = vec![
                                ("game", g.clone()),
                                ("has-game", b(true)),
                                ("detail", s(detail)),
                            ];
                            // 1.53: its picture, logo and line, where the theme names a size for them
                            f.extend(self.home_fields(&g));
                            self.panel(
                                &format!("last:{}", text(&field(&g, "key"))),
                                "last",
                                &text(&field(&g, "name")),
                                &f,
                            )
                        } else {
                            self.panel("last:", "last", "", &[])
                        });
                    }
                    ("profile", _) => {
                        kinds.insert("mixed");
                        items.push(self.panel(
                            "profile",
                            "profile",
                            &text(&self.get("Profile", "name")),
                            &[],
                        ));
                    }
                    // "Performance", the recorded play sessions of PresentMon: only when it can record or there is something to see
                    ("page", "presentmon") => {
                        if let Some(detail) = self.pm_tile() {
                            kinds.insert("mixed");
                            items.push(self.panel(
                                "page:presentmon",
                                "page",
                                "Performance",
                                &[("detail", s(&detail))],
                            ));
                        }
                    }
                    // SCSKiller: only when it is found
                    ("page", "shaders") => {
                        if let Some(detail) = self.shaders_blade() {
                            kinds.insert("mixed");
                            items.push(self.panel(
                                "page:shaders",
                                "page",
                                "Shaders",
                                &[("detail", s(&detail))],
                            ));
                        }
                    }
                    // the download queue (1.30): always, its line says what moves
                    ("page", "downloads") => {
                        kinds.insert("mixed");
                        items.push(self.panel(
                            "page:downloads",
                            "page",
                            "Downloads",
                            &[("detail", s(&self.downloads_blade()))],
                        ));
                    }
                    // the friends on Steam (1.60), where they are shown: the rest of what a tile says of them is in `Friends`
                    ("page", "friends") => {
                        if self.friends_there() {
                            kinds.insert("mixed");
                            items.push(self.panel(
                                "page:friends",
                                "page",
                                "Friends",
                                &[("detail", s(&tr("Your friends on Steam")))],
                            ));
                        }
                    }
                    // Nexus Mods (1.31), when a theme lists it (NXE does not: the way in is Mods on a game's page): its line says who is
                    // signed in or whose mods were looked at last
                    ("page", "nexus") => {
                        kinds.insert("mixed");
                        items.push(self.panel(
                            "page:nexus",
                            "page",
                            "Nexus Mods",
                            &[("detail", s(&self.nexus_blade()))],
                        ));
                    }
                    // every video and screenshot (1.42)
                    ("page", "gallery") => {
                        if let Some((detail, picture)) = self.gallery_tile() {
                            kinds.insert("mixed");
                            let mut more = vec![("detail", s(&detail))];
                            if let Some(p) = picture {
                                more.push(("has-art", b(true)));
                                more.push(("art", Value::Image(p)));
                                more.push(("art-full", b(true)));
                            }
                            items.push(self.panel("page:gallery", "page", "Captures", &more));
                        }
                    }
                    // the save backups (1.54), where Ludusavi is found: its line says what needs one
                    ("page", "saves") => {
                        if let Some(detail) = self.backups_tile() {
                            kinds.insert("mixed");
                            items.push(self.panel(
                                "page:saves",
                                "page",
                                "Save backups",
                                &[("detail", s(&detail))],
                            ));
                        }
                    }
                    // the Extensions page (1.47): always, its line says how many are installed
                    ("extensions", _) | ("page", "extensions") => {
                        kinds.insert("mixed");
                        items.push(self.panel(
                            "page:extensions",
                            "page",
                            "Extensions",
                            &[("detail", s(&self.ext_blade()))],
                        ));
                    }
                    // 1.49: the hidden games, only while there is one (`page:hidden` stands there always)
                    ("hidden", _) => {
                        let k = l.iter().filter(|r| r.hidden).count();
                        if k > 0 {
                            kinds.insert("mixed");
                            items.push(self.panel(
                                "page:hidden",
                                "page",
                                "Hidden games",
                                &[("detail", s(&games_text(k)))],
                            ));
                        }
                    }
                    ("page", p) => {
                        kinds.insert("mixed");
                        let label: String = match p {
                            "library" => "Game library".into(),
                            "hidden" => "Hidden games".into(),
                            _ => p.into(),
                        };
                        let mut more = vec![(
                            "detail",
                            s(&match p {
                                "library" => games_text(shown.len()),
                                "hidden" => games_text(l.iter().filter(|r| r.hidden).count()),
                                _ => String::new(),
                            }),
                        )];
                        if p == "library" {
                            more.push(("covers", self.library_covers(&l)));
                        }
                        items.push(self.panel(&format!("page:{p}"), "page", &label, &more));
                    }
                    ("group", g) => {
                        kinds.insert("mixed");
                        let k = self.groups(g).len();
                        items.push(self.panel(
                            &format!("group:{g}"),
                            "group",
                            if g == "sources" {
                                "Sources"
                            } else {
                                "Collections"
                            },
                            &[(
                                "detail",
                                s(&match (g, k) {
                                    ("sources", 1) => "1 source".into(),
                                    ("sources", k) => format!("{k} sources"),
                                    (_, 1) => "1 collection".into(),
                                    (_, k) => format!("{k} collections"),
                                }),
                            )],
                        ));
                    }
                    // only with the extension
                    ("spotify", _) if self.spotify_there() => {
                        kinds.insert("mixed");
                        items.push(self.spotify_panel());
                    }
                    ("search", _) => {
                        kinds.insert("mixed");
                        items.push(self.panel("search", "action", "Search", &[]));
                    }
                    ("themes", _) => {
                        kinds.insert("mixed");
                        items.push(self.panel("themes", "action", "Themes", &[]));
                    }
                    ("settings", _) => {
                        kinds.insert("mixed");
                        items.push(self.panel("settings", "action", "Settings", &[]));
                    }
                    ("power", _) => {
                        kinds.insert("mixed");
                        items.push(self.panel("power", "action", "Power", &[]));
                    }
                    // an app of the Apps channel ("app:browser", "app:youtube"): Brave in its own window, run and stopped like a game
                    ("app", a) => {
                        if let Some(app) = lco_core::apps::find(a) {
                            kinds.insert("mixed");
                            let key = lco_core::apps::key(app.id);
                            // 1.18: `state` says the same as `detail` in one word, for a theme that words or marks it its own way
                            let (state, detail) = if self.running_keys().contains(&key) {
                                ("running", "Running")
                            } else if lco_core::apps::browser().is_none() {
                                ("missing", lco_core::apps::MISSING_TEXT)
                            } else {
                                ("ready", app.detail)
                            };
                            let mut more = vec![
                                ("detail", s(detail)),
                                ("icon", s(app.icon)),
                                ("state", s(state)),
                            ];
                            // 1.49: what can be done with it, for a theme of its own. A running app's layout is changed over it, in
                            // the guide, so the console offers only one of the two
                            if self.theme_id.is_some() {
                                let list: &[_] = match state {
                                    "running" => &[("game.stop", "Quit", "close")],
                                    "ready" => {
                                        &[("game.controllers", "Controller layout", "gamepad")]
                                    }
                                    _ => &[],
                                };
                                more.push((
                                    "actions",
                                    media_icons::actions(&self.made("action", &[]), list),
                                ));
                            }
                            items.push(self.panel(&key, "app", app.label, &more));
                        }
                    }
                    ("running", _) => {
                        kinds.insert("games");
                        for k in self.running_keys() {
                            if let Some(r) = l.iter().find(|r| r.key == k) {
                                items.extend(self.box_of(r));
                            }
                        }
                    }
                    ("recent", k) => {
                        kinds.insert("games");
                        empty = "no-games";
                        let mut v: Vec<&Row> =
                            shown.iter().copied().filter(|r| r.last.is_some()).collect();
                        v.sort_by_key(|r| std::cmp::Reverse(r.last));
                        let run = self.running_keys();
                        items.extend(
                            v.iter()
                                .filter(|r| !run.contains(&r.key))
                                .take(k.parse().unwrap_or(20))
                                .filter_map(|r| self.box_of(r)),
                        );
                    }
                    // 1.49: the games played last, then those never played, by name: a row that is full from the first day on
                    ("latest", k) => {
                        kinds.insert("games");
                        empty = "no-games";
                        let run = self.running_keys();
                        let mut v = shown.clone();
                        v.retain(|r| !run.contains(&r.key));
                        v.sort_by_key(|r| std::cmp::Reverse(r.last));
                        v.truncate(k.parse().unwrap_or(20));
                        items.extend(v.into_iter().filter_map(|r| self.box_of(r)));
                    }
                    ("all", _) => {
                        kinds.insert("games");
                        empty = "no-games";
                        items.extend(shown.iter().take(limit).filter_map(|r| self.box_of(r)));
                    }
                    ("favourites", _) => {
                        kinds.insert("games");
                        empty = "no-favourites";
                        items.extend(
                            shown
                                .iter()
                                .filter(|r| r.favourite)
                                .filter_map(|r| self.box_of(r)),
                        );
                    }
                    ("categories" | "sources", _) => {
                        kinds.insert("groups");
                        empty = "no-categories";
                        for (id, label, v) in self.groups(x) {
                            let first = v
                                .first()
                                .map(|i| &l[*i])
                                .and_then(|r| self.values.borrow().get(&r.key).cloned());
                            let art = first.as_ref().map(|g| {
                                if field(g, "has-cover") == b(true) {
                                    field(g, "cover")
                                } else {
                                    field(g, "tile")
                                }
                            });
                            items.push(self.panel(
                                &format!(
                                    "{}:{id}",
                                    if x == "sources" { "source" } else { "category" }
                                ),
                                if x == "sources" { "source" } else { "category" },
                                &label,
                                &[
                                    ("count", n(v.len() as f64)),
                                    ("has-count", b(true)),
                                    ("art", art.clone().unwrap_or(Value::Image(clear()))),
                                    ("has-art", b(art.is_some())),
                                    (
                                        "icon",
                                        s(&if x == "sources" {
                                            format!("source-{id}")
                                        } else {
                                            String::new()
                                        }),
                                    ),
                                ],
                            ));
                        }
                    }
                    ("figures", _) => {
                        kinds.insert("figures");
                        if let Value::Model(m) = self.get("Avatar", "presets") {
                            for p in m.iter() {
                                items.push(self.panel(
                                    &format!("figure:{}", text(&field(&p, "id"))),
                                    "figure",
                                    &text(&field(&p, "label")),
                                    &[],
                                ));
                            }
                        }
                    }
                    // 1.60: who of the user's friends is there, those who play first
                    ("friends", _) => {
                        let l = self.friends_items();
                        kinds.insert(match l.first().map(|i| text(&field(i, "kind"))) {
                            Some(k) if k == "friend" => "friends",
                            _ => "mixed",
                        });
                        nobody = l.is_empty();
                        items.extend(l);
                    }
                    ("tip", k) => {
                        kinds.insert("tips");
                        if let Some(tip) = self.list("tip").iter().find(|t| str_of(t, "id") == k) {
                            let art =
                                self.picture(&format!("asset {}", str_of(tip, "picture")), || {
                                    self.slot_file(&str_of(tip, "picture"))
                                        .and_then(|p| load(&p))
                                });
                            items.push(self.panel(
                                &format!("tip:{k}"),
                                "tip",
                                &str_of(tip, "label"),
                                &[
                                    ("detail", s(&str_of(tip, "text"))),
                                    ("has-art", b(art.is_some())),
                                    ("art", Value::Image(art.unwrap_or_else(clear))),
                                ],
                            ));
                        }
                    }
                    _ => {}
                }
            }
            if nobody && items.is_empty() {
                continue;
            }
            if t.get("start").and_then(|v| v.as_bool()) == Some(true) {
                start = list.len();
            }
            let kind = if kinds.len() == 1 {
                kinds.first().copied().unwrap_or("mixed")
            } else {
                "mixed"
            };
            // 1.49: a channel the user may arrange comes in their order, without what they took out
            let arrange = self.arrangeable(&t);
            let mut left_out = vec![];
            if arrange {
                let named = items
                    .into_iter()
                    .map(|i| (text(&field(&i, "id")), i))
                    .collect();
                (items, left_out) = self.arranged(&id).sort(named);
            }
            let count = items.len();
            let words = empty_words(count == 0, empty);
            let (was_at, front) = old.get(&id).cloned().unwrap_or_default();
            // (friends come and go: the same one stays in front)
            let same = (kind == "friends")
                .then(|| items.iter().position(|i| text(&field(i, "id")) == front))
                .flatten();
            let at = same
                .map_or(was_at, |i| i as f64)
                .min(count.saturating_sub(1) as f64);
            list.push(self.made(
                "channel",
                &[
                    ("id", s(&id)),
                    ("label", s(&str_of(&t, "label"))),
                    ("kind", s(kind)),
                    ("count", n(count as f64)),
                    ("items", rows(items)),
                    ("at", n(at)),
                    ("empty-reason", s(if count == 0 { empty } else { "" })),
                    ("empty-label", s(&words.0)),
                    ("empty-detail", s(&words.1)),
                    ("arrange", b(arrange)),
                    ("left-out", rows(left_out)),
                ],
            ));
        }
        let ids: Vec<String> = list.iter().map(|c| text(&field(c, "id"))).collect();
        self.put("Channels", "list", rows(list));
        if first {
            self.put("Channels", "start", n(start as f64));
            self.put("Channels", "current", n(start as f64));
        } else if ids != old_ids {
            self.put("Channels", "start", n(start as f64));
            // the same channel stays in front; when it is the one that went, the start channel
            let c = was
                .and_then(|w| ids.iter().position(|i| *i == w))
                .unwrap_or(start);
            self.put("Channels", "current", n(c as f64));
        }
        self.decks_look();
    }
    /// 1.49: `[[channel]] arrange = true`, for a theme of its own (NXE's dashboard has rules of its own).
    pub(super) fn arrangeable(&self, channel: &toml::Table) -> bool {
        self.theme_id.is_some() && channel.get("arrange").and_then(|v| v.as_bool()) == Some(true)
    }
    /// Where settings.toml keeps what the user made of this theme's channels.
    fn arranged_at(&self) -> Vec<String> {
        let id = self.theme_id.clone().unwrap_or_default();
        vec!["themes".into(), id, "channels".into()]
    }
    pub(super) fn arranged(&self, channel: &str) -> Arranged {
        Arranged::of(self.kept_in(&self.arranged_at(), channel).as_ref())
    }
    /// 1.49: the user changes a channel they may arrange: `change` gets its items by id, in the order of the theme. The row is there anew
    /// at once.
    fn arrange_channel(
        &self,
        channel: &str,
        change: impl FnOnce(&mut Arranged, &[String]) -> bool,
    ) {
        let l = self.list("channel");
        if !l
            .iter()
            .any(|t| str_of(t, "id") == channel && self.arrangeable(t))
        {
            return;
        }
        let mut a = self.arranged(channel);
        if change(&mut a, &self.channel_all(channel)) {
            self.keep_in(&self.arranged_at(), channel, a.to_toml());
            self.channels();
        }
    }
    /// The ids of all items of a channel, those that were taken out too. (In which order does not matter to who asks: what the user has
    /// arranged keeps its order, and the rest comes as it stands.)
    fn channel_all(&self, channel: &str) -> Vec<String> {
        let Value::Model(m) = self.get("Channels", "list") else {
            return vec![];
        };
        let Some(ch) = m.iter().find(|c| text(&field(c, "id")) == channel) else {
            return vec![];
        };
        ["items", "left-out"]
            .into_iter()
            .filter_map(|k| match field(&ch, k) {
                Value::Model(l) => Some(l.iter().collect::<Vec<_>>()),
                _ => None,
            })
            .flatten()
            .map(|i| text(&field(&i, "id")))
            .collect()
    }
    pub(super) fn channel_place(&self, channel: &str, id: &str, to: i32) {
        self.arrange_channel(channel, |a, all| a.place(all, id, to.max(0) as usize));
    }
    pub(super) fn channel_leave_out(&self, channel: &str, id: &str) {
        self.arrange_channel(channel, |a, all| a.take_out(all, id));
    }
    pub(super) fn channel_put_back(&self, channel: &str) {
        self.arrange_channel(channel, |a, _| {
            *a = Arranged::default();
            true
        });
    }
    /// the ids of the channels as they stand, and the id of the one in front
    pub(super) fn channel_ids(&self) -> (Vec<String>, Option<String>) {
        let ids: Vec<String> = match self.get("Channels", "list") {
            Value::Model(m) => m.iter().map(|c| text(&field(&c, "id"))).collect(),
            _ => vec![],
        };
        let c = num(&self.get("Channels", "current"));
        let was = (c >= 0.0).then(|| ids.get(c as usize).cloned()).flatten();
        (ids, was)
    }
    /// the Welcome channel is on the dashboard (the setting "welcome", the console's `welcome`)
    pub(super) fn welcome_shown(&self) -> bool {
        self.value(WELCOME) != Some("false".into())
    }
    /// The last card of the Welcome channel: asked first; Settings, Customization, Dashboard has it back.
    pub(super) fn hide_welcome_ask(self: &Rc<Live>) {
        self.ask(
            "hide-welcome",
            "Hide the Welcome channel?",
            "Its cards go from the dashboard. To have them back, turn on Welcome channel in Settings, Customization, Dashboard.",
            &["Hide it", "Keep it"],
        );
    }
    /// Yes: the start channel comes to the front first and the Welcome channel goes a moment later, so
    /// the dashboard sees a change of channel (it follows that) and not only a shorter list under it.
    pub(super) fn hide_welcome(self: &Rc<Live>) {
        let (ids, was) = self.channel_ids();
        if was.as_deref() == Some(WELCOME_CHANNEL) && self.top().page != "group" {
            let start = num(&self.get("Channels", "start")).max(0.0) as i64;
            if (start as usize) < ids.len() {
                self.select(start, -1);
            }
        }
        let me = Rc::downgrade(self);
        slint::Timer::single_shot(Duration::from_millis(120), move || {
            if let Some(h) = me.upgrade() {
                h.set_param(WELCOME, "false");
            }
        });
    }
    #[allow(clippy::type_complexity)]
    pub(super) fn subs(&self, of: &str, g: &[(String, String, Vec<usize>)]) -> Vec<Value> {
        let l = self.rows.borrow();
        g.iter()
            .map(|(id, label, v)| {
                let items: Vec<Value> = self
                    .sorted(v.iter().map(|i| &l[*i]).collect())
                    .into_iter()
                    .filter_map(|r| self.box_of(r))
                    .collect();
                // a collection with no game says the plain words (it has no `empty-reason`: A does nothing there)
                let words = empty_words(items.is_empty(), "");
                self.made(
                    "channel",
                    &[
                        (
                            "id",
                            s(&format!(
                                "{}:{id}",
                                if of == "sources" {
                                    "source"
                                } else {
                                    "category"
                                }
                            )),
                        ),
                        ("label", s(label)),
                        ("kind", s("games")),
                        ("count", n(items.len() as f64)),
                        ("empty-label", s(&words.0)),
                        ("empty-detail", s(&words.1)),
                        (
                            "count-text",
                            s(&lco_core::ui_words::collection_count_text(
                                items.len() as i64
                            )),
                        ),
                        ("items", rows(items)),
                    ],
                )
            })
            .collect()
    }
    pub(super) fn open_group(self: &Rc<Live>, of: &str, first: &str) {
        let g = self.groups(of);
        let at = g.iter().position(|x| x.0 == first).unwrap_or(0);
        self.put("Channels", "sub", rows(self.subs(of, &g)));
        self.put("Channels", "sub-current", n(at as f64));
        self.put("Channels", "group", s(of));
        self.put(
            "Channels",
            "group-label",
            s(if of == "sources" {
                "Sources"
            } else {
                "Collections"
            }),
        );
        self.put_sub_empty(of, g.is_empty());
        self.group_detail();
        self.go("home", "", "group");
    }
    /// `Channels.sub-empty`: the words of a group with nothing in it (only while `sub` has no entry).
    pub(super) fn put_sub_empty(&self, of: &str, empty: bool) {
        let reason = if empty { sub_reason(of) } else { "" };
        let words = empty_words(empty, reason);
        self.put(
            "Channels",
            "sub-empty",
            self.made(
                "channel",
                &[
                    ("empty-reason", s(reason)),
                    ("empty-label", s(&words.0)),
                    ("empty-detail", s(&words.1)),
                ],
            ),
        );
    }
}

/// What a channel with nothing in it says: its label and detail (`Channel.empty-label`, `empty-detail`).
fn empty_words(empty: bool, reason: &str) -> (String, String) {
    if !empty {
        return (String::new(), String::new());
    }
    lco_core::ui_words::channel_empty_words(false, reason)
}

/// Why a group has nothing to list: its sources hold no games, or there are no collections.
pub(super) fn sub_reason(of: &str) -> &'static str {
    if of == "sources" {
        "no-games"
    } else {
        "no-categories"
    }
}

/// The words a panel carries for its theme (`badge`, `title`, the detail of a group, `face`, `figure-id`), worked out from
/// the rest of it. Safe to run again after the panel has been changed.
pub(super) fn finish_item(v: &Value) -> Value {
    use lco_core::ui_words as w;
    let kind = text(&field(v, "kind"));
    let label = text(&field(v, "label"));
    let id = text(&field(v, "id"));
    let has_game = field(v, "has-game") == b(true);
    let game = field(v, "game");
    let has_art = field(v, "has-art") == b(true);
    let art_full = field(v, "art-full") == b(true);
    let detail = w::panel_detail(
        &kind,
        &text(&field(v, "detail")),
        field(v, "has-count") == b(true),
        num(&field(v, "count")) as i64,
    );
    media_icons::dress(with(
        v,
        &[
            ("detail", s(&detail)),
            (
                "badge",
                s(&w::panel_badge(
                    has_game,
                    field(&game, "running") == b(true),
                    &text(&field(&game, "runner-label")),
                )),
            ),
            ("title", s(&w::panel_title(&kind, has_game, &label))),
            (
                "face",
                s(w::panel_face(
                    &kind,
                    has_game,
                    field(&game, "has-cover") == b(true),
                    has_art,
                    art_full,
                )),
            ),
            (
                "sign",
                s(&lco_core::sign::panel_sign(
                    &kind,
                    &id,
                    has_game,
                    &text(&field(&game, "store")),
                    &text(&field(&game, "runner")),
                )),
            ),
            (
                "figure-id",
                s(&match &*kind {
                    "figure" => w::figure_id(&id),
                    // (1.60: a friend has one from the start)
                    "friend" => text(&field(v, "figure-id")),
                    _ => String::new(),
                }),
            ),
        ],
    ))
}
