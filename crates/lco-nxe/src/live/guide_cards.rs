//! The cards of the guide (Theme API 1.49, `GuideMenu.cards`), for a theme that asks for them (`cards = true` in the `[overlay]` table of
//! its theme.toml). What the console knows goes to the overlay in a file, written with the guide's snapshot and again while a download
//! moves under it; the console's own guide shows the same cards. The words and the order are `lco_core::guide_cards`'s.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::guide_cards::{self as gc, Card, CardsFile, Files, NewsFact};
use lco_core::guide_pictures::{Shape, Sizes, Store};
use lco_core::ui_words;
use lco_ext::registry::GameRef;
use lco_media::facts::{Kept, news, sources};
use std::collections::HashSet;

#[derive(Default)]
pub(super) struct GuideCards {
    /// what is kept of the news of a game: its key, and the newest of them
    news: RefCell<(String, Vec<NewsFact>)>,
    /// the made pictures, as both guides find them
    pub(super) store: OnceCell<Store>,
    /// the pictures that are being made, and the ones that cannot be made of what the source is now
    asked: RefCell<HashSet<PathBuf>>,
}

/// A news item in the words of a card, as the game's page has them.
fn fact(i: &news::Item, picture: Option<PathBuf>) -> NewsFact {
    let today = sources::now();
    let is_new = i.at > today - page::WEEK;
    NewsFact {
        key: i.key.clone(),
        title: i.title.clone(),
        text: i.text.clone(),
        byline: ui_words::news_byline(&news::day(i.at, today), &i.source),
        flag: ui_words::news_flag_text(i.hot, is_new),
        picture,
    }
}

impl Live {
    /// The theme's guide draws `GuideMenu.cards`.
    pub(super) fn cards_on(&self) -> bool {
        self.table("overlay").get("cards").and_then(|v| v.as_bool()) == Some(true)
    }

    /// How large the theme's guide draws its pictures, in pixels of this screen.
    pub(super) fn guide_sizes(&self) -> Sizes {
        let scale = self.c().map_or(1.0, |c| c.window().scale_factor());
        Sizes::of_theme(&self.toml).at(self.px() as f32 * scale)
    }

    /// The files the pictures of a game's card are made of: its large cover (a card is upright, so not first the square one), else
    /// Lutris' own (for a theme with square covers only if it has nothing else), and the wide picture of its page. A game that is only Steam's has Steam's.
    pub(super) fn game_files(&self, key: &str) -> Files {
        let l = self.rows.borrow();
        let Some(r) = l.iter().find(|r| r.key == key) else {
            return match self.steam_only_running() {
                Some((uuid, appid)) if uuid == key => lco_core::steam_names::card_pictures(appid),
                _ => (None, None),
            };
        };
        let own = self.own_cover(r.id);
        let there = |d: &Path| crate::heroes::cover_file(d, r.id, &r.slug, &own.mark);
        let square = || crate::heroes::square_file(self.squares_dir.as_deref()?, r.id, &r.slug);
        let large = there(&self.covers_dir).or_else(square);
        let wide = self.heroes.get().and_then(|h| h.kept(r.id, &r.slug));
        (large.or(own.file), wide)
    }

    /// The file for a small square place, as a notice has it: the square cover, for a theme that shows those.
    fn game_small(&self, key: &str) -> Option<PathBuf> {
        let square = || {
            let dir = self.squares_dir.as_deref()?;
            let l = self.rows.borrow();
            let r = l.iter().find(|r| r.key == key)?;
            crate::heroes::square_file(dir, r.id, &r.slug)
        };
        square().or_else(|| self.game_files(key).0)
    }

    /// The same for what a notice tells of: a game, or the address of a mod's picture.
    pub(super) fn small_of(&self, art: &str) -> Option<PathBuf> {
        if art.contains("://") {
            return nexus::kept_picture(art);
        }
        self.game_small(art)
    }

    /// The files for what a download names: a game, or the address of a mod's picture.
    pub(super) fn files_of(&self, art: &str) -> Files {
        if art.contains("://") {
            return (nexus::kept_picture(art), None);
        }
        self.game_files(art)
    }

    pub(super) fn card_store(&self) -> &Store {
        self.guide_cards.store.get_or_init(Store::default)
    }

    /// A made picture. One that is not made yet is made on a worker, and the cards and the notices come again.
    pub(super) fn made_picture(&self, src: &Path, shape: Shape) -> Option<Image> {
        match self.card_store().there(src, shape) {
            Some(p) => Image::load_from_path(&p).ok(),
            None => {
                self.cards_make(vec![(src.to_path_buf(), shape)]);
                None
            }
        }
    }

    /// A worker makes what is not there yet of these.
    fn cards_make(&self, mut l: Vec<(PathBuf, Shape)>) {
        let store = self.card_store().clone();
        let mut asked = self.guide_cards.asked.borrow_mut();
        l.retain(|w| {
            let place = store.place(&w.0, w.1);
            place.is_some_and(|p| !p.is_file() && asked.insert(p))
        });
        if l.is_empty() {
            return;
        }
        let started = std::thread::Builder::new()
            .name("lco-card-art".into())
            .spawn(move || {
                let made = l.iter().filter_map(|(p, s)| store.make(p, *s));
                let mut made: Vec<PathBuf> = made.collect();
                store.tidy();
                // one that had to go at once stays asked for: it would be made and thrown away for ever
                made.retain(|p| p.is_file());
                if !made.is_empty() {
                    post(move |h| h.cards_made(&made));
                }
            });
        if let Err(e) = started {
            asked.clear();
            tracing::warn!("the pictures of the cards are not made: {e}");
        }
    }

    /// The worker made these. One that goes later (`Store::tidy`) is made again.
    fn cards_made(&self, made: &[PathBuf]) {
        let asked = &self.guide_cards.asked;
        asked.borrow_mut().retain(|p| !made.contains(p));
        self.cards_put();
        self.notices_put();
    }

    /// How long the game `key` has been running.
    pub(super) fn running_for(&self, key: &str) -> Option<i64> {
        if self.trial {
            let l = self.trial_games.borrow();
            let g = l.iter().find(|g| g.0 == key)?;
            return Some(g.1.elapsed().as_secs() as i64);
        }
        let l = self.running.borrow();
        let g = l
            .iter()
            .find(|g| running_key(g).as_deref() == Some(key) || g.uuid == key)?;
        Some(g.running_for()?.as_secs() as i64)
    }

    /// How long it was played before this time, as Lutris counted it.
    fn played_before(&self, key: &str) -> Option<i64> {
        let l = self.rows.borrow();
        l.iter().find(|r| r.key == key).map(|r| r.seconds)
    }

    /// What only the console knows: the song that is loaded, the downloads that move, the news of the game `key`, and the games played
    /// before.
    fn cards_told(&self, key: &str) -> Vec<Card> {
        let mut l: Vec<Card> = self.song_card().into_iter().collect();
        l.extend(gc::downloads(&self.downloads_records(), |a| {
            self.files_of(a)
        }));
        let news = self.guide_cards.news.borrow();
        if !key.is_empty() && news.0 == key {
            l.extend(gc::news(key, news.1.clone(), &self.game_files(key)));
        }
        drop(news);
        let games = self.rows.borrow();
        let mut last: Vec<&Row> = games
            .iter()
            .filter(|r| r.last.is_some() && !r.hidden && r.key != key)
            .collect();
        last.sort_by_key(|r| std::cmp::Reverse(r.last));
        l.extend(last.into_iter().take(gc::GAMES_MOST).map(|r| {
            let words = ui_words::game_last_text(&data::played_text(r.last));
            gc::game(&r.key, &r.name, &words, self.game_files(&r.key).0)
        }));
        l
    }

    /// The overlay's part of it, on disk.
    pub(super) fn cards_write(&self) {
        if self.trial || !self.cards_on() {
            return;
        }
        let key = self
            .guide_facts()
            .running
            .map_or_else(String::new, |r| r.id);
        let (picture, wide) = self.game_files(&key);
        let file = CardsFile {
            played_s: self.played_before(&key),
            cards: self.cards_told(&key),
            song: self.song_time(),
            picture,
            wide,
            key,
            ..CardsFile::default()
        };
        if let Err(e) = file.write(&gc::path()) {
            tracing::warn!("overlay: the cards were not written: {e}");
        }
        // so that the overlay finds them made
        self.cards_make(file.pictures(self.guide_sizes()));
    }

    /// A download moved, or the music did: the guide that is up shows it, over a game or here.
    pub(super) fn cards_moved(&self) {
        if self.overlay_up() {
            self.cards_write();
        }
        self.cards_put();
    }

    /// The console's own guide shows its cards, while it is up.
    pub(super) fn cards_put(&self) {
        if !self.cards_on() || !self.layers.borrow().iter().any(|l| l.0 == "main-menu") {
            return;
        }
        let running = self.guide_facts().running;
        let key = running.as_ref().map_or("", |r| r.id.as_str()).to_string();
        let own = running.as_ref().map(|r| {
            let (picture, wide) = self.game_files(&r.id);
            let c = gc::playing(r, self.running_for(&r.id), self.played_before(&r.id));
            Card { picture, wide, ..c }
        });
        let l = gc::arrange(own, &self.cards_told(&key));
        let v = l.iter().map(|c| self.card_value(c)).collect();
        self.put("GuideMenu", "cards", rows(v));
    }

    /// A card with its picture: a game's own is in memory here, a news item's comes from the disk.
    fn card_value(&self, c: &Card) -> Value {
        let of_game = || {
            let l = self.values.borrow();
            let g = l.get(&c.key)?;
            let is = |k: &str| field(g, k) == b(true);
            let k = match (is("has-cover"), is("tile-generated")) {
                (true, _) => "cover",
                (false, false) => "tile",
                _ => return None,
            };
            match field(g, k) {
                Value::Image(i) => Some(i),
                _ => None,
            }
        };
        let sizes = self.guide_sizes();
        let file = c.picture.as_deref();
        let of_file = || file.and_then(|p| self.made_picture(p, c.shape(sizes.card)));
        let art = match c.kind.as_str() {
            // (a square cover would lose its sides here)
            gc::PLAYING | gc::GAME if self.square_covers() => of_file().or_else(of_game),
            // (a game that is only Steam's is not among the values)
            gc::PLAYING | gc::GAME => of_game().or_else(of_file),
            _ => of_file(),
        };
        let wide = sizes
            .wide
            .filter(|_| c.has_wide())
            .and_then(|s| self.made_picture(c.wide.as_deref().or(file)?, Shape::of(Some(s))));
        let row = |r: &gc::CardRow| {
            self.made(
                "action",
                &[
                    ("id", s(&r.id)),
                    ("label", s(&r.label)),
                    ("icon", s(&r.icon)),
                    ("group", s("main")),
                    ("enabled", b(true)),
                ],
            )
        };
        Value::Struct(
            [
                ("id".to_string(), s(&c.id)),
                ("kind".into(), s(&c.kind)),
                ("head".into(), s(&c.head)),
                ("title".into(), s(&c.title)),
                ("line".into(), s(&c.line)),
                ("text".into(), s(&c.text)),
                ("icon".into(), s(&c.icon)),
                ("has-picture".into(), b(art.is_some())),
                ("picture".into(), Value::Image(art.unwrap_or_else(clear))),
                ("progress".into(), n(c.progress as f64)),
                ("action".into(), s(&c.action)),
                ("key".into(), s(&c.key)),
                ("rows".into(), rows(c.rows.iter().map(row).collect())),
                ("has-wide".into(), b(wide.is_some())),
                ("capture".into(), s(&c.capture)),
                ("wide".into(), Value::Image(wide.unwrap_or_else(clear))),
            ]
            .into_iter()
            .collect(),
        )
    }

    /// What a worker needs to read the news that are kept of the game that runs; none where online details are off, for an app,
    /// and for a game nobody knows.
    pub(super) fn cards_ask(&self) -> Option<(Kept, GameRef)> {
        if !self.cards_on() || !self.page_online() {
            return None;
        }
        let key = self.guide_facts().running?.id;
        let l = self.rows.borrow();
        let r = l.iter().find(|r| r.key == key)?;
        let game =
            lco_media::facts::game(&r.key, &r.name, &r.slug, &r.runner, &r.service, &r.appid);
        Some((self.page.facts.get()?.kept(), game))
    }

    /// The news a worker found ([`kept_news`]).
    pub(super) fn cards_news(&self, key: String, l: Vec<NewsFact>) {
        *self.guide_cards.news.borrow_mut() = (key, l);
        self.cards_write();
        self.cards_put();
    }

    /// The one of `Session.running` that `Session.primary` is: a guide of cards words its bar for the newest, the one
    /// its rows and cards act on (`guide_facts`); the others keep the first, as they had it.
    pub(super) fn primary_of<'a>(&self, list: &'a [Value]) -> Option<&'a Value> {
        if self.cards_on() {
            list.last()
        } else {
            list.first()
        }
    }

    /// The words for how long each game has been running, as they are when the guide opens.
    pub(super) fn running_times(&self) {
        let list = self.running_list();
        if let Some(primary) = self.primary_of(&list) {
            self.put("Session", "primary", primary.clone());
            self.put("Session", "running", rows(list));
        }
    }
}

/// On a worker: the news that are kept of a game, with the files of their pictures.
pub(super) fn kept_news(kept: &Kept, game: &GameRef) -> Vec<NewsFact> {
    kept.news(game, gc::NEWS_MOST)
        .into_iter()
        .map(|(i, p)| fact(&i, p))
        .collect()
}

/// The words of a game that runs in `RunningInfo.uptime-text`.
pub(super) fn uptime(secs: Option<i64>) -> String {
    secs.map_or_else(String::new, ui_words::uptime_text)
}

#[cfg(test)]
#[path = "guide_cards_tests.rs"]
mod tests;
