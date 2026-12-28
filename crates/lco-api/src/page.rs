//! The game page's state and the wide covers on the typed host (End 3, E3-2b.2). What the page says is worked out by
//! `lco_media::page` (the NXE host reads the same), which this crate does not depend on: the Hub's app crate turns it into
//! these typed members and this module writes them into `GamePage` and `WideCovers`.
//! SPDX-License-Identifier: GPL-3.0-only

use crate::fill::ApiState;
use crate::host::ApiHost;
use crate::mirror::{Field, WideCover};
use lco_core::wide_slots::{Part, SLOTS, WideSlots};
use slint::Image;

/// `GamePage`: the page of the game in front (1.17).
#[derive(Clone, Default)]
pub struct GamePageState {
    pub game_key: String,
    pub tier: String,
    pub line: String,
    pub about: String,
    pub played_hours: f32,
    pub beat_main: f32,
    pub beat_extras: f32,
    pub beat_all: f32,
    pub beat_words: String,
    pub played_text: String,
    pub beat_main_text: String,
    pub beat_extras_text: String,
    pub beat_all_text: String,
    pub tiles: Vec<Field>,
    pub more: Vec<Field>,
    pub glance: Vec<Field>,
    pub strip: Vec<Field>,
    pub details: Vec<Field>,
    pub sub_lines: Vec<Field>,
    /// the news of this week
    pub fresh: i32,
}

/// `WideCovers`: the three slots (`lco_core::wide_slots` says which one a picture goes to). Only what the three slots show
/// is kept: a game's number and its make of the picture live as long as a slot holds it, so scrolling a long library
/// keeps no more than three pictures here (the hub's own cache keeps the rest, and lets go of them).
#[derive(Clone, Default)]
pub struct WideState {
    slots: WideSlots,
    items: Vec<WideCover>,
    /// the games a slot holds: the number the slots know it by, its key and which make of the picture is shown
    games: Vec<(i64, String, u32)>,
    /// the number the next game gets
    next: i64,
}

impl WideState {
    fn room(&mut self) {
        while self.items.len() < SLOTS {
            self.items.push(WideCover::default());
        }
    }
    /// The wide picture of the game with this key stands at place `at` of the row in front. A picture that is not the one
    /// shown before is another make of it (the hub has no marks of its own).
    pub fn front(&mut self, key: &str, image: &Image, at: usize) {
        self.room();
        let shown = self
            .items
            .iter()
            .find(|c| c.key == key && c.has_image)
            .map(|c| c.image.clone());
        let (id, make) = match self.games.iter_mut().find(|g| g.1 == key) {
            Some(g) => {
                if shown.is_some_and(|i| i != *image) {
                    g.2 += 1;
                }
                (g.0, g.2)
            }
            None => {
                self.next += 1;
                self.games.push((self.next, key.to_string(), 0));
                (self.next, 0)
            }
        };
        self.show(id, &make.to_string(), at, image);
        // a game no slot holds is let go of
        let slots = &self.slots;
        self.games.retain(|g| slots.holds(g.0, &g.2.to_string()));
    }
    /// The game with this key has other files: its slots are emptied (or two places would have the game).
    pub fn forget(&mut self, key: &str) {
        let Some(g) = self.games.iter().position(|g| g.1 == key) else {
            return;
        };
        let id = self.games.remove(g).0;
        for i in self.slots.forget(id) {
            if let Some(c) = self.items.get_mut(i) {
                *c = WideCover::default();
            }
        }
    }
    /// How many pictures are kept.
    #[cfg(test)]
    fn kept(&self) -> usize {
        self.items.iter().filter(|c| c.has_image).count()
    }
    fn show(&mut self, id: i64, mark: &str, at: usize, image: &Image) {
        self.room();
        for (i, parts) in self.slots.show(id, mark, at) {
            for p in parts {
                let key = |k: &str| match k.parse::<usize>() {
                    Ok(n) => self
                        .games
                        .iter()
                        .find(|g| g.0 == n as i64)
                        .map(|g| g.1.clone())
                        .unwrap_or_default(),
                    Err(_) => String::new(),
                };
                let c = &mut self.items[i];
                match p {
                    Part::Key(k) => c.key = key(&k),
                    Part::Image => {
                        c.image = image.clone();
                        c.has_image = true;
                    }
                    Part::At(a) => c.at = a as i32,
                }
            }
        }
    }
    /// The slots as `WideCovers.items`.
    pub fn items(&self) -> Vec<WideCover> {
        let mut l = self.items.clone();
        while l.len() < SLOTS {
            l.push(WideCover::default());
        }
        l
    }
}

impl ApiState {
    /// Write `GamePage`, `WideCovers` and the preview of `Params`.
    pub(crate) fn push_page(&self, h: &mut ApiHost) {
        let p = &self.game_page;
        h.set("GamePage", "game-key", &p.game_key);
        h.set("GamePage", "tier", &p.tier);
        h.set("GamePage", "line", &p.line);
        h.set("GamePage", "about", &p.about);
        h.set("GamePage", "played-hours", &p.played_hours);
        h.set("GamePage", "beat-main", &p.beat_main);
        h.set("GamePage", "beat-extras", &p.beat_extras);
        h.set("GamePage", "beat-all", &p.beat_all);
        h.set("GamePage", "beat-words", &p.beat_words);
        h.set("GamePage", "played-text", &p.played_text);
        h.set("GamePage", "beat-main-text", &p.beat_main_text);
        h.set("GamePage", "beat-extras-text", &p.beat_extras_text);
        h.set("GamePage", "beat-all-text", &p.beat_all_text);
        h.set_list("GamePage", "tiles", &p.tiles);
        h.set_list("GamePage", "more", &p.more);
        h.set_list("GamePage", "glance", &p.glance);
        h.set_list("GamePage", "strip", &p.strip);
        h.set_list("GamePage", "details", &p.details);
        h.set_list("GamePage", "sub-lines", &p.sub_lines);
        h.set("GamePage", "fresh", &p.fresh);
        h.set(
            "GamePage",
            "fresh-text",
            &lco_core::ui_words::news_fresh_text(i64::from(p.fresh)),
        );
        h.set_list("WideCovers", "items", &self.wide.items());
        h.set("Params", "preview-key", &self.style.preview_key);
        h.set("Params", "preview-id", &self.style.preview_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::{Rgba8Pixel, SharedPixelBuffer};

    fn pic(w: u32) -> Image {
        Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::new(w, 4))
    }

    #[test]
    fn scrolling_many_games_keeps_three_pictures_and_three_numbers() {
        let mut w = WideState::default();
        for i in 0..500 {
            w.front(&format!("g{i}"), &pic(4 + i % 7), i as usize);
            assert!(w.kept() <= 3);
        }
        assert!(w.games.len() <= 3, "{} games kept", w.games.len());
        assert!(w.items().iter().filter(|c| c.has_image).count() <= 3);
        // the last three are the ones shown
        let l = w.items();
        for k in ["g497", "g498", "g499"] {
            assert!(l.iter().any(|c| c.key == k), "{k}");
        }
    }

    #[test]
    fn a_game_with_other_files_is_let_go_of() {
        let mut w = WideState::default();
        let a = pic(8);
        w.front("game-a", &a, 1);
        w.forget("game-a");
        assert!(w.items().iter().all(|c| c.key.is_empty() && !c.has_image));
        assert!(w.games.is_empty());
        w.front("game-a", &a, 1);
        assert!(w.items().iter().any(|c| c.key == "game-a" && c.has_image));
    }

    #[test]
    fn the_three_slots_start_empty_with_no_place() {
        let l = WideState::default().items();
        assert_eq!(l.len(), 3);
        assert!(
            l.iter()
                .all(|c| c.key.is_empty() && c.at == -1 && !c.has_image)
        );
    }

    #[test]
    fn the_game_in_front_takes_a_slot_by_its_key_and_follows_its_place() {
        let mut w = WideState::default();
        let (a, b) = (pic(8), pic(16));
        w.front("game-a", &a, 2);
        let l = w.items();
        let c = l
            .iter()
            .find(|c| c.key == "game-a")
            .expect("a slot has the key");
        assert!(c.has_image && c.at == 2 && c.image == a);
        // the same picture at another place only moves
        w.front("game-a", &a, 5);
        let l = w.items();
        assert_eq!(l.iter().filter(|c| c.key == "game-a").count(), 1);
        assert_eq!(l.iter().find(|c| c.key == "game-a").unwrap().at, 5);
        // another game takes another slot; the first keeps its own
        w.front("game-b", &b, 0);
        let l = w.items();
        assert!(l.iter().any(|c| c.key == "game-a") && l.iter().any(|c| c.key == "game-b"));
    }

    #[test]
    fn a_new_picture_of_the_same_game_goes_into_a_new_slot_and_the_old_one_is_let_go() {
        let mut w = WideState::default();
        let (a, b) = (pic(8), pic(12));
        w.front("game-a", &a, 1);
        w.front("game-a", &b, 1);
        let l = w.items();
        let mine: Vec<_> = l.iter().filter(|c| c.key == "game-a").collect();
        assert_eq!(mine.len(), 1, "two slots must not both have the game");
        assert!(mine[0].image == b);
    }
}
