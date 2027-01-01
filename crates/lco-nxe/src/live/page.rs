//! The page of a game: what is known of it, and its trailer. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::facts::{self, Facts, Said as Told, Want, disk, news};
use crate::film::Film;
use lco_ext::metadata::GameMeta;
use std::collections::HashSet;

// What the page is made of is `lco_media::page`, which the Hub reads too (End 3, E3-2b.2): this host turns it into values.
use lco_media::page::stand_in;
use lco_media::page::{FieldData, Known, Mine};
pub(super) use lco_media::page::{Key, LARGE, NEWS, One, SMALL, WEEK, trailers};
#[cfg(test)]
use lco_media::page::{Typed, how, short, spoken, typed};

#[derive(Default)]
pub(super) struct Page {
    pub(super) facts: OnceCell<Facts>,
    now: RefCell<Now>,
    /// The game `GamePage` holds all of. While the cursor passes another one it holds what the library knows of that ([`Live::choose`]): ""
    /// then, and whoever comes back to the game of `now` gets its page anew.
    full: RefCell<String>,
    film: RefCell<Option<Film>>,
    /// the file that plays, and which time: pictures of an older one come late
    plays: RefCell<PathBuf>,
    time: Cell<u64>,
    /// 1.49, `GamePage.look`: the game a theme shows on Home without opening its page; "" = none
    rest: RefCell<String>,
    /// 1.49, `Video.request`: the slot and the game a theme wants a trailer in on Home
    asked: RefCell<Option<(String, String)>>,
}

/// the game whose page is open
#[derive(Default)]
struct Now {
    key: String,
    id: i64,
    online: bool,
    meta: GameMeta,
    busy: bool,
    players: Option<u64>,
    news: Vec<news::Item>,
    size: Option<disk::Size>,
    pictures: HashMap<Key, Image>,
    failed: HashSet<Key>,
    /// the screenshot that is looked at
    big: Option<usize>,
    /// the first screenshot, large: it stands in where the game has no wide picture
    back: Option<Image>,
    video: Option<PathBuf>,
}

/// A game as it is said to those who are asked about it.
pub(super) fn game_of(r: &Row) -> lco_ext::registry::GameRef {
    lco_ext::registry::GameRef {
        year: r.year,
        ..facts::game(&r.key, &r.name, &r.slug, &r.runner, &r.service, &r.appid)
    }
}
/// Where a game lies, for those who look at the disk.
pub(super) fn place(r: &Row) -> disk::Place {
    disk::Place {
        key: r.key.clone(),
        runner: r.runner.clone(),
        service: r.service.clone(),
        appid: r.appid.clone(),
        dir: r.dir.clone(),
        config: r.config.clone(),
    }
}
impl Now {
    /// What the page is made of, as `lco_media::page` reads it.
    fn known(&self) -> Known<'_> {
        Known {
            meta: &self.meta,
            players: self.players,
            size: self.size,
            failed: &self.failed,
        }
    }
    fn text(&self, k: &str) -> String {
        self.known().text(k)
    }
    fn media(&self, role: &str) -> Vec<String> {
        self.known().media(role)
    }
    fn shots(&self) -> Vec<String> {
        self.known().shots()
    }
    fn trailer(&self) -> Option<String> {
        self.known().trailer()
    }
    /// All that is known, the things that matter most first.
    fn all(&self, r: &Row) -> Vec<One> {
        self.known().all(&Mine::of_row(r))
    }
}

/// where the user's keys of IGDB are
pub(super) fn keys_file() -> PathBuf {
    let of = |k: &str| std::env::var_os(k).map(PathBuf::from);
    of("XDG_CONFIG_HOME")
        .unwrap_or_else(|| of("HOME").unwrap_or_default().join(".config"))
        .join("lutris-console/igdb.toml")
}

/// The rows of the settings that are keys, and what they are called in the file.
pub(super) const KEYS: [(&str, &str, &str); 2] = [
    ("igdb-id", "client_id", "IGDB Client ID"),
    ("igdb-secret", "client_secret", "IGDB Client Secret"),
];

impl Live {
    /// The rows of the keys. What they are is never shown.
    pub(super) fn key_rows(&self) -> Vec<Value> {
        let t = facts::sources::key_table(&keys_file());
        let help = "For descriptions and pictures of games that Steam does not have. Make your own for free at dev.twitch.tv (it needs a Twitch account with two-step sign-in): they are kept on this computer and sent to IGDB and Twitch only. Ctrl+V pastes. Enter nothing to remove it.";
        KEYS.iter()
            .map(|(row, k, label)| {
                let has = t
                    .get(*k)
                    .and_then(|v| v.as_str())
                    .is_some_and(|v| !v.is_empty());
                let state = if has { "Entered" } else { "Not entered" };
                self.row(row, "text", label, &[("text", s(state)), ("help", s(help))])
            })
            .collect()
    }
    /// A key was typed in. Wrong: why.
    pub(super) fn key_set(self: &Rc<Live>, row: &str, typed: &str) -> Result<(), String> {
        let Some((_, k, label)) = KEYS.iter().find(|x| x.0 == row) else {
            return Ok(());
        };
        let v = typed.trim();
        if !v.bytes().all(|c| c.is_ascii_alphanumeric()) {
            return Err("It has only letters and numbers.".into());
        }
        // a try does not touch what is the user's
        if self.trial && std::env::var_os("LCO_EXT_NET_OVERRIDE").is_none() {
            return Err("Not in a try.".into());
        }
        let file = keys_file();
        facts::sources::keep_key(&file, k, v).map_err(|e| {
            tracing::warn!("the key of IGDB is not kept: {e}");
            "It could not be saved.".to_string()
        })?;
        let other = KEYS.iter().find(|x| x.0 != row).map_or("", |x| x.2);
        if v.is_empty() {
            self.toast(&format!("{label} removed."));
        } else if facts::sources::secrets(&file).is_none() {
            self.toast(&format!("Saved. The {other} is still missing."));
        } else if !self
            .page
            .facts
            .get()
            .is_some_and(|f| f.check_keys(self.page_online()))
        {
            self.toast("Saved. IGDB is asked once Online details are on.");
        } else {
            self.toast("Saved. Asking IGDB…");
        }
        Ok(())
    }
    /// where games and Lutris' files of them are
    pub(super) fn disk_roots(&self) -> disk::Roots {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        let configs = self
            .paths
            .config_dir
            .clone()
            .filter(|d| d.join("games").is_dir())
            .unwrap_or_else(|| self.paths.data_dir.clone())
            .join("games");
        disk::Roots { home, configs }
    }
    pub(super) fn page_set(&self, dir: PathBuf) {
        let keys = keys_file();
        let roots = self.disk_roots();
        let said = |t: Told| post(move |h| h.page_said(t));
        let _ = self
            .page
            .facts
            .set(Facts::new(dir, roots, keys, self.trial, said));
        // a newer version of what reads the pages is a program of its own (docs/components.md)
        lco_details::client::listen(|r| {
            post(move |h| match r {
                Ok(()) => h.parts_worked(lco_parts::parts::DETAILS),
                Err(why) => {
                    tracing::warn!("game details: {why}; what is built in answers");
                    h.parts_failed(lco_parts::parts::DETAILS, &why);
                }
            });
        });
        // the same of the programs that play, cut and fetch
        let heard = |id: &'static str, r: Result<(), String>| {
            post(move |h| match r {
                Ok(()) => h.parts_worked(id),
                Err(why) => {
                    tracing::warn!("{id}: {why}");
                    h.parts_failed(id, &why);
                }
            });
        };
        lco_core::preview::listen(move |r| heard(lco_parts::parts::MPV, r));
        lco_media::facts::trailer::listen(move |r| heard(lco_parts::parts::YT_DLP, r));
        self.page_stores();
    }
    /// Which stores may be asked.
    fn page_stores(&self) {
        if let Some(f) = self.page.facts.get() {
            f.xbox(self.shared.xbox.get());
        }
    }
    /// 1.33: the game whose page is open (or was open last); "" before any.
    pub(super) fn page_key(&self) -> String {
        self.page.now.borrow().key.clone()
    }
    pub(super) fn page_online(&self) -> bool {
        self.value("online-info").as_deref() == Some("true")
    }
    /// The game whose page the user sees: the one of the route, or on Home the one the theme looks at (1.49).
    pub(super) fn page_place(&self) -> Option<String> {
        let top = self.top();
        let key = match top.route.as_str() {
            "game" | "details" => top.params,
            "home" if top.page.is_empty() => self.page.rest.borrow().clone(),
            _ => return None,
        };
        (!key.is_empty()).then_some(key)
    }
    /// Is what is known of this game on the screen: on its page, or on Home (1.49)?
    pub(super) fn page_seen(&self, key: &str) -> bool {
        self.on_game() || self.page_place().as_deref() == Some(key)
    }
    /// 1.49, `GamePage.look(key)`: Home shows what is known of a game while the cursor rests on it, as its page would, and
    /// its page is not opened: no place, no sound. "" lets go.
    pub(super) fn page_rest(self: &Rc<Live>, key: &str) {
        let known = self.rows.borrow().iter().any(|r| r.key == key);
        let key = if known { key } else { "" };
        if self.page.rest.replace(key.into()) == key {
            return;
        }
        if key.is_empty() {
            self.page_left();
        } else {
            self.page_turn();
        }
        self.film_look();
    }
    /// 1.49, `Video.request(slot, key)`: a trailer for the game that is looked at on Home. A game's page has its own by itself.
    pub(super) fn film_ask(&self, slot: &str, key: &str) {
        *self.page.asked.borrow_mut() =
            (!slot.is_empty() && !key.is_empty()).then(|| (slot.into(), key.into()));
        self.page_want();
        self.film_look();
    }
    /// 1.49, `Video.release(slot)`
    pub(super) fn film_let(&self, slot: &str) {
        let mine = |a: &Option<(String, String)>| a.as_ref().is_some_and(|a| a.0 == slot);
        if mine(&self.page.asked.borrow()) {
            *self.page.asked.borrow_mut() = None;
        }
        self.film_look();
    }
    /// The slot a trailer of this game plays in where the user is, if any.
    pub(super) fn film_slot(&self, key: &str) -> Option<String> {
        let top = self.top();
        if key.is_empty() {
            return None;
        }
        if top.route == "game" && top.params == key {
            return Some("game".into());
        }
        let asked = self.page.asked.borrow();
        let (slot, of) = asked.as_ref()?;
        (top.route == "home" && of == key && self.page_place().as_deref() == Some(key))
            .then(|| slot.clone())
    }
    /// The place in front has changed.
    pub(super) fn page_turn(self: &Rc<Live>) {
        let Some(key) = self.page_place() else {
            return;
        };
        if self.page.now.borrow().key == key && self.page.now.borrow().online == self.page_online()
        {
            return;
        }
        self.page_open(&key);
    }
    /// Online.refresh: the game in front is looked up again.
    pub(super) fn page_refresh(self: &Rc<Live>) {
        let key = self.page.now.borrow().key.clone();
        if !key.is_empty() {
            self.page_open(&key);
        }
    }
    fn page_open(self: &Rc<Live>, key: &str) {
        let places: Vec<disk::Place> = self.rows.borrow().iter().map(place).collect();
        let Some((id, game)) = self
            .rows
            .borrow()
            .iter()
            .find(|r| r.key == key)
            .map(|r| (r.id, game_of(r)))
        else {
            return;
        };
        let Some(place) = places.iter().find(|p| p.key == key).cloned() else {
            return;
        };
        self.film_end();
        let online = self.page_online();
        let own = self.user_trailer(&game.slug);
        *self.page.now.borrow_mut() = Now {
            key: key.into(),
            id,
            online,
            busy: true,
            video: own,
            ..Default::default()
        };
        self.hero_ask(id, true);
        self.page_fill();
        self.mods_ask(key);
        self.page_art(id);
        if let Some(f) = self.page.facts.get() {
            f.ask(game, place, places, online);
        }
    }
    /// The user's own trailer of a game; without one what is known of the game is looked up on the disk, and `page_said` has it.
    pub(super) fn page_film_of(&self, key: &str) -> Option<PathBuf> {
        let rows = self.rows.borrow();
        let r = rows.iter().find(|r| r.key == key)?;
        let own = self.user_trailer(&r.slug);
        if own.is_none()
            && let Some(f) = self.page.facts.get()
        {
            f.look(game_of(r));
        }
        own
    }
    /// The user's own trailer of a game: my-files/trailers/, by the name Lutris has in its addresses.
    pub(super) fn user_trailer(&self, slug: &str) -> Option<PathBuf> {
        if slug.is_empty() || slug.contains('/') {
            return None;
        }
        let d = self.home.join("my-files/trailers");
        ["mp4", "webm", "mkv"]
            .iter()
            .map(|e| d.join(format!("{slug}.{e}")))
            .find(|p| p.is_file())
    }
    /// The page is off the screen.
    pub(super) fn page_left(&self) {
        let key = self.page.now.borrow().key.clone();
        if key.is_empty() || self.page_seen(&key) || self.top().route == "splash" {
            return;
        }
        if let Some(f) = self.page.facts.get() {
            f.stop();
        }
        self.film_end();
        *self.page.now.borrow_mut() = Now::default();
        self.page_selected();
        self.put("Online", "shot", Value::Image(clear()));
        self.put("Online", "has-shot", b(false));
        self.put("Online", "shot-index", n(-1.0));
        self.put("Online", "news", rows(vec![]));
        self.put("Online", "players", n(-1.0));
        self.put("Online", "players-text", s(""));
    }
    /// 1.21: `GamePage.empty-note`, again whenever `Online.busy` or `Online.allowed` changes
    pub(super) fn page_empty_note(&self) {
        let flag = |p: &str| matches!(self.get("Online", p), Value::Bool(true));
        let w = lco_core::ui_words::game_empty_note(flag("busy"), flag("allowed"));
        self.put("GamePage", "empty-note", s(&w));
    }
    /// A setting of the page was changed, maybe from the page itself.
    pub(super) fn page_settings(&self) {
        let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) else {
            return;
        };
        h.page_stores();
        h.put("Online", "allowed", b(h.page_online()));
        h.page_empty_note();
        h.page_turn();
        let key = h.page.now.borrow().key.clone();
        if !key.is_empty() && h.page_seen(&key) {
            h.choose(&key);
        }
        h.film_look();
    }
    /// The facts of the selected game, as data (the typed `Library.selected` takes them).
    pub(super) fn page_field_data(&self, key: &str) -> Vec<FieldData> {
        let now = self.page.now.borrow();
        if now.key != key {
            return vec![];
        }
        let all = self.rows.borrow();
        let Some(r) = all.iter().find(|r| r.key == key) else {
            return vec![];
        };
        // a fact with `text` and `secondary` as the page shows them
        let known = now.known();
        let f = |o: &One, t: &str| lco_media::page::field_data(&known, o, t, &o.note);
        let mut l = vec![];
        for o in now.all(r) {
            // they stand in the list already
            if matches!(o.key, "played" | "runner" | "store" | "categories") {
                continue;
            }
            let t = match (o.key, o.note.as_str()) {
                (_, "") => o.value.clone(),
                (_, note) => format!("{}, {note}", o.value),
            };
            l.push(f(&o, &t));
        }
        let about = now.text("short_description");
        if !about.is_empty() {
            let o = One {
                key: "short_description",
                label: "About",
                value: about.clone(),
                note: String::new(),
                kind: "",
            };
            l.push(f(&o, &about));
        }
        l
    }
    /// All but the pictures.
    fn page_fill(&self) {
        let now = self.page.now.borrow();
        let all = self.rows.borrow();
        let Some(r) = all.iter().find(|r| r.key == now.key) else {
            return;
        };
        // what the page shows is worked out by `lco_media::page`, as the Hub does it
        let v = lco_media::page::view(
            &now.known(),
            &Mine::of_row(r),
            &now.key,
            all.iter().map(|o| (o.key.as_str(), o.name.as_str())),
        );
        // the words and lists of the page are the typed layer's (sent after `now` and `all` are let go: the sets run
        // `changed` handlers)
        let typed = (now.key.clone(), v);
        self.put("Online", "game-key", s(&now.key));
        self.put("Online", "allowed", b(now.online));
        self.put("Online", "busy", b(now.online && now.busy));
        self.page_empty_note();
        self.put(
            "Online",
            "players",
            n(now.players.map_or(-1.0, |p| p as f64)),
        );
        self.put(
            "Online",
            "players-text",
            s(&now.players.map(facts::sources::grouped).unwrap_or_default()),
        );
        drop(all);
        drop(now);
        let (key, v) = typed;
        self.page.full.replace(key.clone());
        self.spike.page(&key, v);
        self.page_pictures();
    }
    /// The cursor is on the game `key`. `short`, what the library knows of it, stands in `GamePage` until its page is looked up; None: the
    /// page is of this game, and it goes back there when that of a neighbour took its place meanwhile (a step away and back at once: nothing
    /// is looked up again then).
    pub(super) fn page_chosen(&self, key: &str, short: Option<lco_media::page::PageView>) {
        match short {
            Some(v) => {
                self.page.full.borrow_mut().clear();
                self.spike.page(key, v);
            }
            None if *self.page.full.borrow() != key => self.page_fill(),
            None => {}
        }
    }
    /// The news and the screenshots, with those pictures that have come.
    fn page_pictures(&self) {
        let now = self.page.now.borrow();
        let of = |u: &str, at: (u32, u32)| now.pictures.get(&(u.to_string(), at)).cloned();
        let today = facts::sources::now();
        let fresh = lco_media::page::fresh_count(&now.news, today);
        let shots = now.shots();
        let news = now
            .news
            .iter()
            .take(NEWS)
            .enumerate()
            .map(|(at, i)| {
                let new = i.at > today - WEEK;
                let mut img = of(&i.image, SMALL);
                // the papers' own pictures are not taken: one of the game (NXE's rows of news begin with the first)
                if img.is_none() && facts::feeds::outside(i) {
                    let own = match self.theme_id {
                        Some(_) => stand_in(&shots, at),
                        None => shots.get(at % shots.len().max(1)),
                    };
                    img = own.and_then(|u| of(&facts::small(u), SMALL));
                }
                self.made(
                    "news",
                    &[
                        ("key", s(&i.key)),
                        ("title", s(&i.title)),
                        ("text", s(&i.text)),
                        ("date-text", s(&news::day(i.at, today))),
                        ("source", s(&i.source)),
                        ("has-image", b(img.is_some())),
                        ("image", Value::Image(img.unwrap_or_else(clear))),
                        ("is-new", b(new)),
                        ("hot", b(i.hot)),
                        // 1.22: the words of a news row
                        (
                            "byline",
                            s(&lco_core::ui_words::news_byline(
                                &news::day(i.at, today),
                                &i.source,
                            )),
                        ),
                        (
                            "second",
                            s(&lco_core::ui_words::news_second(
                                &news::day(i.at, today),
                                i.hot,
                                new,
                            )),
                        ),
                        (
                            "flag-text",
                            s(&lco_core::ui_words::news_flag_text(i.hot, new)),
                        ),
                    ],
                )
            })
            .collect();
        self.put("Online", "news", rows(news));
        self.put("GamePage", "fresh", n(fresh as f64));
        self.put(
            "GamePage",
            "fresh-text",
            s(&lco_core::ui_words::news_fresh_text(fresh as i64)),
        );
        self.page_big(&now);
        drop(now);
        self.page_selected();
    }
    fn page_big(&self, now: &Now) {
        let l: Vec<String> = now
            .shots()
            .into_iter()
            .filter(|u| !now.failed.contains(&(facts::small(u), SMALL)))
            .collect();
        let u = now.big.and_then(|i| l.get(i));
        let img = u.and_then(|u| now.pictures.get(&(u.clone(), LARGE)));
        // until it has come, the small one
        let img = img.or_else(|| u.and_then(|u| now.pictures.get(&(facts::small(u), SMALL))));
        self.put("Online", "has-shot", b(img.is_some()));
        self.put(
            "Online",
            "shot",
            Value::Image(img.cloned().unwrap_or_else(clear)),
        );
        self.put(
            "Online",
            "shot-index",
            n(now.big.filter(|_| u.is_some()).map_or(-1.0, |i| i as f64)),
        );
    }
    /// What is not here yet, the things that are seen first at the front.
    fn page_want(&self) {
        let now = self.page.now.borrow();
        let mut l: Vec<Key> = vec![];
        let shots = now.shots();
        if let Some(u) = now.big.and_then(|i| shots.get(i)) {
            l.push((u.clone(), LARGE));
        }
        l.extend(now.news.iter().take(NEWS).map(|i| (i.image.clone(), SMALL)));
        l.extend(shots.iter().map(|u| (facts::small(u), SMALL)));
        if now.back.is_none()
            && self.page_bare()
            && let Some(u) = shots.first()
        {
            l.insert(0, (u.clone(), LARGE));
        }
        l.retain(|k| !k.0.is_empty() && !now.pictures.contains_key(k) && !now.failed.contains(k));
        let mut w: Vec<Want> = l
            .into_iter()
            .map(|(url, (w, h))| Want::Picture { url, w, h })
            .collect();
        // on Home only once the theme asks for it (1.49)
        if now.video.is_none()
            && self.film_mode()
            && (self.on_game() || self.film_slot(&now.key).is_some())
            && let Some(url) = now.trailer()
            // YouTube only once nobody else can have one
            && !(now.busy && facts::trailer::of_tube(&url))
        {
            w.insert(0, Want::Video { url });
        }
        let online = now.online;
        drop(now);
        if let Some(f) = self.page.facts.get()
            && !w.is_empty()
        {
            f.fetch(w, online);
        }
    }
    /// The `i`th screenshot in full, or none.
    pub(super) fn page_look(&self, i: i32) {
        self.page.now.borrow_mut().big = usize::try_from(i).ok();
        self.page_big(&self.page.now.borrow());
        self.page_want();
    }
    fn page_said(self: &Rc<Live>, t: Told) {
        self.attract_told(&t);
        self.music_told(&t);
        let mine = |k: &str| !k.is_empty() && self.page.now.borrow().key == k;
        match t {
            Told::Meta { key, meta, done } if mine(&key) => {
                {
                    let mut now = self.page.now.borrow_mut();
                    now.meta = *meta;
                    now.busy = !done;
                }
                self.page_show(&key);
            }
            Told::Live { key, players, news } if mine(&key) => {
                {
                    let mut now = self.page.now.borrow_mut();
                    now.players = players.or(now.players);
                    if !news.is_empty() {
                        now.news = news;
                    }
                }
                self.page_show(&key);
            }
            Told::Size { key, size } if mine(&key) => {
                self.page.now.borrow_mut().size = size;
                self.page_show(&key);
            }
            Told::Done { key } if mine(&key) => {
                self.page.now.borrow_mut().busy = false;
                self.put("Online", "busy", b(false));
                self.page_empty_note();
            }
            Told::Picture { url, size, picture } => {
                {
                    let mut now = self.page.now.borrow_mut();
                    if now.key.is_empty() {
                        return;
                    }
                    match picture {
                        Some(p) => {
                            let img = Image::from_rgba8(p);
                            if size == LARGE && now.shots().first() == Some(&url) {
                                now.back = Some(img.clone());
                            }
                            // of the large ones only the last few: 8 MB each
                            if size == LARGE {
                                let large: Vec<Key> = now
                                    .pictures
                                    .keys()
                                    .filter(|k| k.1 == LARGE)
                                    .cloned()
                                    .collect();
                                if large.len() > 3 {
                                    for k in large {
                                        now.pictures.remove(&k);
                                    }
                                }
                            }
                            now.pictures.insert((url, size), img);
                        }
                        None => {
                            now.failed.insert((url, size));
                        }
                    }
                }
                self.page_pictures();
            }
            Told::Video { url, file } => {
                {
                    let mut now = self.page.now.borrow_mut();
                    if now.video.is_some() || !now.media("trailer").contains(&url) {
                        return;
                    }
                    match file {
                        Some(f) => now.video = Some(f),
                        None => {
                            now.failed.insert((url, (0, 0)));
                        }
                    }
                }
                // the next one, when that was none
                self.page_want();
                self.film_look();
            }
            Told::Keys(how) => {
                self.toast(match how {
                    Some(true) => "IGDB takes your keys.",
                    Some(false) => "IGDB does not take these keys. Check both of them.",
                    None => "Saved, but IGDB could not be reached.",
                });
                // what it knows of the open game
                let key = self.page.now.borrow().key.clone();
                if how == Some(true) && !key.is_empty() {
                    self.page_open(&key);
                }
            }
            _ => {}
        }
    }
    /// The page is of the game `key`, so `page_fill` has its full view (or is about to put it).
    pub(super) fn page_is_of(&self, key: &str) -> bool {
        self.page.now.borrow().key == key
    }
    /// All have answered, and no wide picture of the game has come.
    fn page_bare(&self) -> bool {
        let now = self.page.now.borrow();
        !now.busy && !self.hero_kept.borrow().iter().any(|x| x.0 == now.id)
    }
    fn page_show(&self, key: &str) {
        self.page_fill();
        if self.page_seen(key) && *self.selected.borrow() == key {
            self.choose(key);
        }
        self.page_want();
        self.film_look();
    }
    /// the background or the logo of a game has come
    pub(super) fn page_art(&self, id: i64) {
        if self.page.now.borrow().id != id || id == 0 {
            return;
        }
        self.page_selected();
    }
    /// `Library.selected` of the game the page is about, with its wide picture, logo and screenshots (and without them where
    /// the page is of another game or is off the screen).
    pub(super) fn page_selected(&self) {
        // E3-5b.2c.2b: the game in front is the typed one; it is dressed again the way `choose` dresses it (`dress`
        // makes new lists) and sent again only when it changed
        let sp = &self.spike;
        let Some(mut d) = sp.selected_held() else {
            return;
        };
        let key = self.selected.borrow().clone();
        let (hero, logo, shots) = self.page_media(&key);
        e3spike::dress(&mut d, hero, logo, shots);
        if sp.selected_held().as_ref() != Some(&d) {
            sp.selected(d);
        }
    }
    /// The wide picture, the logo and the small screenshots (each maybe not here yet) the page has of the game `key`;
    /// none where the page is of another game or is off the screen.
    pub(super) fn page_media(
        &self,
        key: &str,
    ) -> (Option<Image>, Option<Image>, Vec<Option<Image>>) {
        let now = self.page.now.borrow();
        let here = !key.is_empty() && now.key == key && now.id != 0;
        let (mut hero, mut logo) = (None, None);
        let mut l = vec![];
        if here {
            for (k, kept) in [("hero", &self.hero_kept), ("logo", &self.logo_kept)] {
                let img = kept
                    .borrow()
                    .iter()
                    .find(|x| x.0 == now.id)
                    .map(|x| x.1.clone());
                let img = match img {
                    None if k == "hero" && !now.busy => now.back.clone(),
                    img => img,
                };
                if k == "hero" {
                    hero = img;
                } else {
                    logo = img;
                }
            }
            let of = |u: &str, at: (u32, u32)| now.pictures.get(&(u.to_string(), at)).cloned();
            l = now
                .shots()
                .iter()
                .filter(|u| !now.failed.contains(&(facts::small(u), SMALL)))
                .map(|u| of(&facts::small(u), SMALL))
                .collect();
        }
        (hero, logo, l)
    }

    // ---- its trailer
    fn film_mode(&self) -> bool {
        self.value("trailer").is_some_and(|t| t != "off")
    }
    /// It plays while the page is in front and somebody looks.
    pub(super) fn film_look(&self) {
        let (file, key) = {
            let now = self.page.now.borrow();
            (now.video.clone(), now.key.clone())
        };
        let slot = self.film_slot(&key);
        let on = self.film_mode()
            && slot.is_some()
            && self.focused.get()
            && !self.attract_on()
            && self.running_keys().is_empty()
            && self.launching.borrow().is_none();
        let Some(file) = file.filter(|_| on) else {
            self.film_end();
            return;
        };
        let slot = slot.unwrap_or_default();
        if self.page.film.borrow().is_some() && *self.page.plays.borrow() == file {
            // from Home to its page, or back: it plays on in the other place
            if self.get("Video", "slot") != s(&slot) {
                self.put("Video", "slot", s(&slot));
            }
            return;
        }
        self.film_end();
        if !self.film_play(&file, &key, &slot, "micro-trailer") {
            // not once more on this page
            self.page.now.borrow_mut().video = None;
            if let Some(u) = self.page.now.borrow().trailer() {
                self.page.now.borrow_mut().failed.insert((u, (0, 0)));
            }
        }
    }
    fn film_play(&self, file: &Path, key: &str, slot: &str, kind: &str) -> bool {
        let time = self.page.time.get();
        let film = Film::play(file, 1280, move |p, free| {
            post(move |h| {
                h.film_frame(time, p);
                free();
            });
        });
        match film {
            Ok(f) => {
                *self.page.film.borrow_mut() = Some(f);
                *self.page.plays.borrow_mut() = file.into();
                self.put("Video", "game-key", s(key));
                self.put("Video", "slot", s(slot));
                self.put("Video", "kind", s(kind));
                true
            }
            Err(e) => {
                tracing::info!("no trailers: ffmpeg: {e}");
                false
            }
        }
    }
    fn film_frame(&self, time: u64, p: SharedPixelBuffer<slint::Rgb8Pixel>) {
        if self.page.time.get() != time || self.page.film.borrow().is_none() {
            return;
        }
        let aspect = f64::from(p.width()) / f64::from(p.height().max(1));
        self.put("Video", "frame", Value::Image(Image::from_rgb8(p)));
        if self.get("Video", "ready") != b(true) {
            self.put("Video", "aspect", n(aspect));
            self.put("Video", "active", b(true));
            self.put("Video", "ready", b(true));
            self.put("Video", "fade", n(1.0));
        }
    }
    pub(super) fn film_end(&self) {
        self.page.time.set(self.page.time.get() + 1);
        if self.page.film.borrow_mut().take().is_none() {
            return;
        }
        self.put("Video", "active", b(false));
        self.put("Video", "ready", b(false));
        self.put("Video", "fade", n(0.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Theme API 1.14: the facts of the game page are typed fields under the core ids, and the few that matter are ranked.
    #[test]
    fn the_facts_are_typed_and_ranked() {
        assert_eq!(
            typed("tier"),
            Typed {
                key: "protondb_tier",
                kind: "tier",
                group: "badges",
                rank: 5
            }
        );
        assert_eq!(typed("size").key, "disk_size");
        assert_eq!(typed("size").kind, "size");
        assert_eq!(typed("beat-a").key, "hltb_main");
        assert_eq!(typed("beat-c").kind, "duration");
        assert_eq!(typed("released").key, "release_date");
        assert_eq!(typed("released").kind, "date");
        assert_eq!(typed("pad").kind, "controller");
        assert_eq!(typed("developer").kind, "text");
        // NXE's own page: the tier, players, reviews, (the time played: 2, in live.rs) and the size; the rest none
        let ranked: Vec<(&str, i32)> = ["tier", "players", "reviews", "size", "genre", "deck"]
            .into_iter()
            .map(|k| (k, typed(k).rank))
            .collect();
        assert_eq!(
            ranked,
            [
                ("tier", 5),
                ("players", 4),
                ("reviews", 3),
                ("size", 1),
                ("genre", 0),
                ("deck", 0)
            ]
        );
    }

    /// A step to a neighbour and back within the wait before a page is looked up (a theme asks once the cursor rests): the page never
    /// left this game, so nothing is looked up again, and what was known of it has to come back.
    #[test]
    fn a_quick_step_away_and_back_keeps_what_is_known_of_a_game() {
        use super::super::own_theme_tests as own;
        let r = own::rig(true);
        let l = &r.live;
        *l.rows.borrow_mut() = own::games();
        l.remake();
        l.channels();
        let about = || text(&r.get("GamePage", "about"));
        l.choose("2");
        r.say("GamePage", "look", &["2"]);
        let words = lco_ext::merge::Merged {
            field: "short_description".into(),
            kind: "text".into(),
            value: serde_json::Value::Null,
            display: "A quiet harbour".into(),
            secondary: None,
            url: None,
            color: None,
            icon: None,
            source: "test".into(),
            as_of: None,
            fetched_at: None,
            stale: false,
            user_override: false,
            others: vec![],
        };
        let mut meta = GameMeta::default();
        meta.fields.insert("short_description".into(), words);
        l.page_said(Told::Meta {
            key: "2".into(),
            meta: Box::new(meta),
            done: true,
        });
        assert_eq!(about(), "A quiet harbour");
        l.choose("4");
        assert_eq!(about(), "", "the words of another game");
        l.choose("2");
        assert_eq!(about(), "A quiet harbour", "lost on the way back");
        // and with the page of the neighbour looked up in between it is that one's
        l.choose("4");
        r.say("GamePage", "look", &["4"]);
        assert_eq!(about(), "");
    }

    /// The papers' own pictures are not taken: one of the game stands in. In NXE that is the first for the first item, as ever; a theme of
    /// its own shows the first one on a card beside the news.
    #[test]
    fn a_picture_of_the_game_stands_in_for_that_of_a_paper() {
        use super::super::own_theme_tests as own;
        use lco_ext::metadata::MediaItem;
        for theme in [true, false] {
            let r = own::rig(theme);
            let l = &r.live;
            let url = |i: usize| format!("https://pictures.test/{i}.jpg");
            {
                let mut now = l.page.now.borrow_mut();
                now.key = "2".into();
                let media = (0..6).map(|i| MediaItem {
                    source: "test".into(),
                    media: serde_json::json!({ "url": url(i) }),
                });
                now.meta.media.insert("screenshot".into(), media.collect());
                now.news = vec![news::Item {
                    key: "press:1".into(),
                    title: "A paper writes".into(),
                    image: "https://paper.test/own.jpg".into(),
                    ..news::Item::default()
                }];
                assert!(facts::feeds::outside(&now.news[0]));
                // each picture is told by its width
                for i in 0..6 {
                    let p = SharedPixelBuffer::<slint::Rgba8Pixel>::new(i as u32 + 1, 1);
                    let key = (facts::small(&url(i)), SMALL);
                    now.pictures.insert(key, Image::from_rgba8(p));
                }
            }
            l.page_pictures();
            let Value::Model(m) = r.get("Online", "news") else {
                panic!("no news")
            };
            let Some(Value::Struct(item)) = m.row_data(0) else {
                panic!("no item")
            };
            let Some(Value::Image(i)) = item.get_field("image") else {
                panic!("no picture")
            };
            assert_eq!(item.get_field("has-image"), Some(&b(true)));
            assert_eq!(i.size().width, if theme { 4 } else { 1 }, "theme: {theme}");
        }
    }

    #[test]
    fn dates_are_spoken() {
        assert_eq!(spoken("2023-09-18"), "18 September 2023");
        assert_eq!(spoken("2022-02"), "February 2022");
        assert_eq!(spoken("2008"), "2008");
        assert_eq!(spoken(""), "");
        assert_eq!(spoken("2022-13-01"), "2022-13-01");
    }
    #[test]
    fn words_have_their_colour() {
        for (t, k) in [
            ("Platinum", "good"),
            ("Gold", "ok"),
            ("Borked", "bad"),
            ("Denied", "bad"),
            ("Native", "good"),
            ("x", ""),
        ] {
            assert_eq!(how(t), k, "{t}");
        }
        assert_eq!(
            short("Very Positive, 59,921 reviews"),
            "Very Positive, 59,921"
        );
    }
}
