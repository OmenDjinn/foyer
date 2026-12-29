//! Where a game's logo lies on its picture: a place of its own, or the one of all games.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;

#[cfg(test)]
pub(super) use lco_core::logo_places::ALL;
pub(super) use lco_core::logo_places::{LogoBox, all, own, put_all, put_own, same};

/// where a theme of the Theme API has its places, in `[themes.<id>]`
const PLACES: &str = "places";

impl Live {
    /// The table the places are in: NXE's at the top of settings.toml, as ever; since 1.49 each other theme has a table of its own, for
    /// each lays its pages out in its own way.
    fn logo_table<R>(&self, read: impl FnOnce(&toml::Table) -> R) -> R {
        let Some(id) = &self.theme_id else {
            return read(&self.set.borrow());
        };
        let own = self.kept_in(&["themes".into(), id.clone()], PLACES);
        read(
            own.as_ref()
                .and_then(|t| t.as_table())
                .unwrap_or(&toml::Table::new()),
        )
    }
    /// Changes that table, and saves.
    fn logo_table_mut(&self, change: impl FnOnce(&mut toml::Table)) {
        let Some(id) = &self.theme_id else {
            change(&mut self.set.borrow_mut());
            self.save();
            return;
        };
        let mut own = self.logo_table(|t| t.clone());
        change(&mut own);
        let own = (!own.is_empty()).then_some(toml::Value::Table(own));
        self.keep_in(&["themes".into(), id.clone()], PLACES, own);
    }
    pub(super) fn logo_all(&self) -> LogoBox {
        self.logo_table(all)
    }
    fn logo_slug(&self, id: i64) -> Option<String> {
        let rows = self.rows.borrow();
        rows.iter().find(|r| r.id == id).map(|r| r.slug.clone())
    }
    pub(super) fn logo_own(&self, id: i64) -> Option<LogoBox> {
        let slug = self.logo_slug(id)?;
        self.logo_table(|t| own(t, id, &slug))
    }
    /// a place as the theme reads it
    fn logo_place_value(&self, p: LogoBox, own: bool) -> Value {
        with(
            &self.get("Scenery", "logo-place"),
            &[
                ("x", n(p.x)),
                ("y", n(p.y)),
                ("size", n(p.size)),
                ("set", b(p.pin == 0)),
                ("own", b(own)),
                ("pin", n(p.pin as f64)),
                ("ax", n(p.ax)),
                ("ay", n(p.ay)),
            ],
        )
    }
    /// before its logo is shown
    pub(super) fn logo_put(&self, id: i64) {
        let mine = self.logo_own(id);
        let place = self.logo_place_of_id(mine, mine.is_some());
        self.put("Scenery", "logo-place", place);
    }
    fn logo_place_of_id(&self, mine: Option<LogoBox>, own: bool) -> Value {
        self.logo_place_value(mine.unwrap_or_else(|| self.logo_all()), own)
    }
    /// `LogoPlaces.place-of`: the own place of the game with this key, else the one of all games; "" = the one of all games
    pub(super) fn logo_place_of(&self, key: &str) -> Value {
        let id = self
            .rows
            .borrow()
            .iter()
            .find(|r| r.key == key)
            .map(|r| r.id);
        let mine = if key.is_empty() {
            None
        } else {
            id.and_then(|i| self.logo_own(i))
        };
        self.logo_place_of_id(mine, mine.is_some())
    }
    /// `LogoPlaces.reset`: forget the own place of the game with this key; "" = the place of all games is the usual one again
    pub(super) fn logo_reset(&self, key: &str) {
        if key.is_empty() {
            let usual = LogoBox {
                pin: 1,
                x: 0.5,
                y: 0.5,
                ax: 0.5,
                ay: 0.5,
                size: 1.0,
            };
            self.logo_table_mut(|t| put_all(t, usual));
        } else {
            let id = self
                .rows
                .borrow()
                .iter()
                .find(|r| r.key == key)
                .map(|r| r.id);
            if let Some(id) = id {
                self.logo_forget(id);
            }
        }
        self.logo_refresh();
    }
    /// a place has changed
    fn logo_refresh(&self) {
        let id = self.logo_shown.get();
        if id != 0 && self.logo_edit.get() == 0 {
            self.logo_put(id);
        }
    }
    /// A place from `LogoPlaces.set-at`: the one of the game with this key, "" = of all games.
    /// The place of all games keeps pin and anchor; a game's own place is always held by its
    /// middle (the store has no anchor for it), so pin, ax and ay do not count there.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn logo_set_at(
        &self,
        key: &str,
        pin: i64,
        x: f64,
        y: f64,
        ax: f64,
        ay: f64,
        size: f64,
    ) {
        let place = LogoBox {
            pin: usize::from(pin != 0),
            x,
            y,
            ax: ax.clamp(0.0, 1.0),
            ay: ay.clamp(0.0, 1.0),
            size,
        };
        let place = if key.is_empty() {
            place
        } else {
            LogoBox {
                pin: 0,
                ax: 0.5,
                ay: 0.5,
                ..place
            }
        };
        if key.is_empty() {
            self.logo_table_mut(|t| put_all(t, place));
        } else {
            let found = self
                .rows
                .borrow()
                .iter()
                .find(|r| r.key == key)
                .map(|r| (r.id, r.slug.clone()));
            let Some((id, slug)) = found else {
                return;
            };
            self.logo_table_mut(|t| put_own(t, id, &slug, Some(place)));
        }
        self.logo_refresh();
    }
    pub(super) fn logo_forget(&self, id: i64) {
        if let Some(slug) = self.logo_slug(id) {
            self.logo_table_mut(|t| put_own(t, id, &slug, None));
        }
    }
    /// The layer is about to open for this game. Is there one?
    pub(super) fn logo_open(self: &Rc<Live>, key: &str) -> bool {
        let game = {
            let rows = self.rows.borrow();
            rows.iter()
                .find(|r| r.key == key)
                .map(|r| (r.id, r.name.clone()))
        };
        let Some((id, name)) = game else {
            return false;
        };
        if self.logo_edit.get() != 0 || self.art_busy() {
            return false;
        }
        let top = self.top();
        let alone = lco_core::logo_places::opens_alone(
            top.route == "home",
            top.page == "editor",
            self.hero_bare.get(),
            self.hero_seen(id),
        );
        let seen = !alone;
        self.logo_edit.set(id);
        let all = self.logo_all();
        let mine = self.logo_own(id);
        self.logo_was.set(Some((mine, all)));
        self.put("LogoEditor", "key", s(key));
        self.put("LogoEditor", "name", s(&name));
        self.put("LogoEditor", "alone", b(!seen));
        // 1.21: the draft is read from the places before the page is told it is open
        self.logo_draft_open(id);
        self.put("LogoEditor", "open", b(true));
        if !seen {
            self.hero_timer.stop();
            self.hero_late.stop();
            self.hero.set(id);
            self.hero_bare.set(false);
            let kept = self.hero_kept.borrow().iter().find(|k| k.0 == id).cloned();
            match kept {
                Some((_, img)) => self.hero_show(id, img),
                None => {
                    self.put("Scenery", "has-art", b(false));
                    self.put("Scenery", "has-logo", b(false));
                }
            }
        }
        self.hero_ask(id, true);
        true
    }
    /// there is no picture to show while it is open
    pub(super) fn logo_none(self: &Rc<Live>, id: i64, why: &str) {
        if self.logo_edit.get() == id && id != 0 {
            self.close_layers();
            self.refuse(why);
        }
    }
    /// the layer is gone, saved or not
    pub(super) fn logo_end(&self) {
        if self.logo_edit.replace(0) == 0 {
            return;
        }
        self.put("LogoEditor", "open", b(false));
        self.logo_was.set(None);
        if self.get("LogoEditor", "alone") == b(true) {
            self.put("Scenery", "has-art", b(false));
            self.put("Scenery", "has-logo", b(false));
            self.hero.set(0);
            self.hero_shown.set(0);
            self.logo_shown.set(0);
            self.hero_look();
        }
        self.logo_refresh();
        // last, as the theme's draft reset when `open` went false: after the scenery is back
        self.logo_draft_end();
    }
    /// `LogoEditor.finish`: the theme has written its places through `LogoPlaces`; say so, and close the page.
    /// Anything but "save" is a cancel: nothing was written, the page just closes.
    pub(super) fn logo_finish(self: &Rc<Live>, what: &str) {
        let id = self.logo_edit.get();
        if id == 0 {
            return;
        }
        if what != "save" {
            self.close_layer();
            return;
        }
        let Some((was, was_all)) = self.logo_was.get() else {
            return;
        };
        let mine = self.logo_own(id);
        let all_new = !same(self.logo_all(), was_all);
        let name = self.name_of(
            &self
                .rows
                .borrow()
                .iter()
                .find(|r| r.id == id)
                .map(|r| r.key.clone())
                .unwrap_or_default(),
        );
        self.close_layer();
        self.sound("accept");
        self.toast(&lco_core::logo_places::saved_words(
            all_new,
            mine.is_some(),
            was.is_some(),
            &name,
        ));
    }
    pub(super) fn logo_show(&self, id: i64) {
        if self.hero_bare.get() {
            self.put("Scenery", "has-logo", b(false));
            return;
        }
        let kept = self.logo_kept.borrow().iter().find(|k| k.0 == id).cloned();
        let on = kept.is_some();
        if let Some((_, img)) = kept
            && self.logo_shown.replace(id) != id
        {
            self.logo_put(id);
            self.put("Scenery", "logo", Value::Image(img));
            let gen_ = self.count_of("Scenery", "logo-revision") + 1.0;
            self.put("Scenery", "logo-revision", n(gen_));
            self.logo_draft_again();
        }
        self.put("Scenery", "has-logo", b(on));
    }
    pub(super) fn logo_said(self: &Rc<Live>, id: i64, said: Said) {
        let Said::Picture(p) = said else {
            self.attract_art(id, "logo", true);
            return self.logo_none(id, "There is no logo for this game.");
        };
        {
            let mut kept = self.logo_kept.borrow_mut();
            kept.retain(|k| k.0 != id);
            kept.push((id, Image::from_rgba8_premultiplied(p)));
            // 3 MB each at the most
            if kept.len() > 12
                && let Some(i) = kept.iter().position(|k| k.0 != self.hero.get())
            {
                kept.remove(i);
            }
        }
        self.page_art(id);
        self.start_art(id);
        self.home_came(id);
        self.attract_art(id, "logo", false);
        // on its own picture, never on that of another game
        if self.hero_seen(id) {
            self.logo_show(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_kept_for_its_game_only() {
        let p = LogoBox {
            pin: 0,
            x: 0.25,
            y: 0.4,
            ax: 0.5,
            ay: 0.5,
            size: 1.3,
        };
        let mut set = toml::Table::new();
        set.insert("sound".into(), toml::Value::Boolean(true));
        put_own(&mut set, 33, "army", Some(p));
        // as it is after a restart
        let text = toml::to_string(&set).expect("text");
        let mut set: toml::Table = text.parse().expect("a table");
        assert_eq!(own(&set, 33, "army"), Some(p));
        assert_eq!(own(&set, 34, "army"), None);
        assert_eq!(own(&set, 33, "another"), None);
        put_own(&mut set, 33, "army", None);
        assert_eq!(own(&set, 33, "army"), None);
        assert!(!set.contains_key("logos") && set.contains_key("sound"));
    }
    #[test]
    fn a_place_from_a_file_stays_on_the_screen() {
        let set: toml::Table = "[logos.5]\nslug = \"a\"\nx = 7\ny = -1.0\nsize = 90.0\n[logos.6]\nslug = \"a\"\nx = nan\ny = 0.5\nsize = 1.0\n"
            .parse()
            .expect("a table");
        let p = own(&set, 5, "a").expect("a place");
        assert_eq!((p.x, p.y, p.size), (1.0, 0.0, 2.0));
        assert_eq!(own(&set, 6, "a"), None);
    }
    #[test]
    fn all_games_have_a_free_place() {
        let mut set = toml::Table::new();
        let usual = all(&set);
        assert_eq!((usual.pin, usual.size), (1, 1.0));
        let p = LogoBox {
            pin: 0,
            x: 0.31234,
            y: 0.4,
            ax: 0.0,
            ay: 1.0,
            size: 1.3,
        };
        put_all(&mut set, p);
        let text = toml::to_string(&set).expect("text");
        let mut set: toml::Table = text.parse().expect("a table");
        assert!(same(all(&set), p) && !same(usual, p));
        // the usual place again, bigger
        put_all(
            &mut set,
            LogoBox {
                pin: 1,
                size: 1.5,
                ..p
            },
        );
        assert_eq!((all(&set).pin, all(&set).size), (1, 1.5));
    }
    #[test]
    fn the_size_that_was_a_setting_stays() {
        let mut set: toml::Table =
            "[params]\nlogo-pin = \"bottom-left\"\nlogo-size = \"50\"\nother = \"x\"\n"
                .parse()
                .expect("a table");
        let p = all(&set);
        assert_eq!((p.pin, p.size), (1, 0.5));
        // and does not come back once a place is saved
        put_all(&mut set, LogoBox { size: 1.0, ..p });
        assert_eq!(all(&set).size, 1.0);
        assert!(!set.contains_key(ALL));
        assert_eq!(set["params"].as_table().expect("params").len(), 1);
    }
    #[test]
    fn odd_numbers_for_all_games_do_no_harm() {
        let set: toml::Table = "[logo-all]\nx = nan\ny = 0.1\nax = 0\nay = 0\nsize = 9\n"
            .parse()
            .expect("a table");
        assert_eq!((all(&set).pin, all(&set).size), (1, 2.0));
        let set: toml::Table = "[logo-all]\nx = 4\ny = -1\nax = 3\nay = 0\nsize = 0\n"
            .parse()
            .expect("a table");
        let p = all(&set);
        assert_eq!((p.x, p.y, p.ax, p.size), (1.0, 0.0, 1.0, 0.3));
    }
}
