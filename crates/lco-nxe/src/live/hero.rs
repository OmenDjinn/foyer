//! Which rows show the wide picture of the game in front.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::wide_slots::Part;

pub(super) use lco_core::logo_places::hero_shows as shows;

impl Live {
    // ---- the wide picture of the game in front, behind the horizon
    /// The items of the chosen channel and the place in front, if its games show their pictures.
    fn hero_row(&self) -> Option<(ModelRc<Value>, usize)> {
        let (id, it, i) = self.front_row()?;
        let group = text(&self.get("Channels", "group"));
        let art = self.value("game-art").unwrap_or_default();
        hero::shows(&art, &self.top().page, &group, &id).then_some((it, i))
    }
    /// The chosen channel of the dashboard or of a group: its id, its items, the place in front.
    pub(super) fn front_row(&self) -> Option<(String, ModelRc<Value>, usize)> {
        let p = self.top();
        if p.route != "home" || !matches!(p.page.as_str(), "" | "group") {
            return None;
        }
        let (l, cur) = self.lists();
        let Value::Model(m) = self.get("Channels", l) else {
            return None;
        };
        let ch = m.row_data(num(&self.get("Channels", cur)).max(0.0) as usize)?;
        let Value::Model(it) = field(&ch, "items") else {
            return None;
        };
        let at = num(&field(&ch, "at")).max(0.0) as usize;
        Some((text(&field(&ch, "id")), it, at))
    }
    pub(super) fn hero_of(it: &ModelRc<Value>, i: usize) -> Option<i64> {
        let x = it.row_data(i)?;
        (text(&field(&x, "kind")) == "game" && field(&x, "has-game") == b(true))
            .then(|| text(&field(&field(&x, "game"), "key")).parse().ok())
            .flatten()
    }
    /// The game whose picture an item shows, and whether its logo lies on it. A category shows a wall of its games' pictures (a number below 0), or the
    /// picture of the game in front once it is open, without the logo: that names one game.
    fn hero_at(&self, it: &ModelRc<Value>, i: usize) -> Option<(i64, bool)> {
        if let Some(id) = Live::hero_of(it, i) {
            return Some((id, true));
        }
        let x = it.row_data(i)?;
        if text(&field(&x, "kind")) != "category" {
            return None;
        }
        let id = text(&field(&x, "id"));
        let name = id.strip_prefix("category:")?;
        let groups = self.groups("categories");
        let (_, _, v) = groups.iter().find(|g| g.0 == name)?;
        if let Some(wall) = self.wall_of(name, v) {
            return Some((wall, false));
        }
        let l = self.rows.borrow();
        let sorted = self.sorted(v.iter().map(|i| &l[*i]).collect());
        sorted
            .into_iter()
            .find(|r| self.box_of(r).is_some())
            .map(|r| (r.id, false))
    }
    /// Is another game in front, or none? A game that starts takes the picture into the dark as it stands.
    pub(super) fn hero_look(&self) {
        if self.top().route == "splash" {
            return;
        }
        self.wide_look();
        self.front_look();
        self.decks_look();
        self.music_look();
        if self.logo_edit.get() != 0 {
            return;
        }
        let (want, logo) = self
            .hero_row()
            .and_then(|(it, i)| self.hero_at(&it, i))
            .unwrap_or((0, true));
        // a game's page has its picture over Home's: Home's stays under it until that one is in, and is there again on the way back
        if want == 0 && matches!(self.top().route.as_str(), "game" | "details") {
            return;
        }
        let turned = self.hero_bare.replace(!logo) == logo;
        if self.hero.replace(want) == want {
            // a category opens or closes: its picture stays
            if turned && want != 0 && self.hero_seen(want) {
                self.logo_show(want);
            }
            // its games have changed
            if want < 0 && !self.hero_timer.running() {
                self.wall_ask(want);
            }
            return;
        }
        self.hero_late.stop();
        if want == 0 {
            self.hero_timer.stop();
            self.put("Scenery", "has-art", b(false));
            return;
        }
        // The one that was up last is wanted again: Home comes back from the settings, say. A theme of its own has it with the first frame;
        // in NXE it comes up a moment later
        if self.theme_id.is_some() && self.hero_shown.get() == want {
            self.put("Scenery", "has-art", b(true));
        }
        // who runs along the row sees no flicker of pictures
        self.hero_timer
            .start(TimerMode::SingleShot, Duration::from_millis(140), || {
                if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) {
                    h.hero_rest();
                }
            });
    }
    pub(super) fn hero_ask(&self, id: i64, unpack: bool) {
        if id < 0 {
            // one that is not shown next is not made
            if unpack {
                self.wall_ask(id);
            }
            return;
        }
        for (from, kept) in [
            (&self.logos, &self.logo_kept),
            (&self.heroes, &self.hero_kept),
        ] {
            if unpack && kept.borrow().iter().any(|k| k.0 == id) {
                continue;
            }
            let ask = self.rows.borrow().iter().find(|r| r.id == id).map(ask_of);
            if let (Some(a), Some(h)) = (ask, from.get()) {
                h.ask(a, unpack);
            }
        }
    }
    /// the row stands: its picture, and those beside it for the next step (the last wish is served first)
    fn hero_rest(&self) {
        let id = self.hero.get();
        if let Some((it, i)) = self.hero_row() {
            for (d, unpack) in [(3, false), (2, false), (1, true)] {
                for j in [i.checked_sub(d), i.checked_add(d)].into_iter().flatten() {
                    if let Some((n, _)) = self.hero_at(&it, j) {
                        self.hero_ask(n, unpack);
                    }
                }
            }
        }
        // what is kept is not asked for
        self.hero_ask(id, true);
        if id < 0 {
            self.wall_rest(id);
        }
        let kept = self.hero_kept.borrow().iter().find(|k| k.0 == id).cloned();
        if let Some((_, img)) = kept {
            self.hero_show(id, img);
            return;
        }
        // the picture of another game does not stay until a slow one comes
        self.hero_late
            .start(TimerMode::SingleShot, Duration::from_millis(400), || {
                if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) {
                    h.put("Scenery", "has-art", b(false));
                }
            });
    }
    pub(super) fn hero_show(&self, id: i64, img: Image) {
        self.hero_late.stop();
        if self.hero_shown.replace(id) != id {
            self.put("Scenery", "key", s(&self.scenery_key(id)));
            self.put("Scenery", "art", Value::Image(img));
            self.put(
                "Scenery",
                "art-revision",
                n(self.count_of("Scenery", "art-revision") + 1.0),
            );
        }
        self.put("Scenery", "has-art", b(true));
        self.logo_show(id);
    }
    /// what `Scenery.art` is of: "game:<Game.key>" or "wall:<ChannelItem.id>" (a negative id is the wall of a category)
    fn scenery_key(&self, id: i64) -> String {
        if id < 0 {
            return match self.collage.wall(id) {
                Some((_, name)) => format!("wall:category:{name}"),
                None => String::new(),
            };
        }
        format!("game:{id}")
    }
    /// Is it on the screen, the picture of this game?
    pub(super) fn hero_seen(&self, id: i64) -> bool {
        id == self.hero.get()
            && id == self.hero_shown.get()
            && self.get("Scenery", "has-art") == b(true)
    }
    // ---- the wide cover of the game in front, into which its box turns
    fn wide_mark(&self, id: i64) -> Option<String> {
        let rows = self.rows.borrow();
        rows.iter()
            .find(|r| r.id == id)
            .map(|r| r.banner.mark.clone())
    }
    /// Is another game in front, or the same one at another place?
    fn wide_look(&self) {
        let row = self.front_row();
        let id = row
            .as_ref()
            .and_then(|(_, it, i)| Live::hero_of(it, *i))
            .unwrap_or(0);
        let new = self.wide.replace(id) != id;
        let Some((_, _, at)) = row.filter(|_| id != 0) else {
            self.wide_timer.stop();
            return;
        };
        self.wide_show(id, at);
        if new {
            self.wide_timer
                .start(TimerMode::SingleShot, Duration::from_millis(140), || {
                    if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) {
                        h.wide_rest();
                    }
                });
        }
    }
    /// Into a place that neither the game in front nor the one before it has, if it is unpacked.
    fn wide_show(&self, id: i64, at: usize) {
        let Some(mark) = self.wide_mark(id) else {
            return;
        };
        let img = {
            let kept = self.wide_kept.borrow();
            let one = kept.iter().find(|k| k.0 == id && k.1 == mark);
            one.map(|k| k.2.clone())
        };
        let Some(img) = img else { return };
        // the order of the writes is `lco_core::wide_slots`, which the Hub follows too
        let steps = self.wide_slots.borrow_mut().show(id, &mark, at);
        for (i, parts) in steps {
            let w: Vec<(&str, Value)> = parts
                .into_iter()
                .flat_map(|p| match p {
                    Part::Key(k) => vec![("key", s(&k))],
                    Part::Image => {
                        vec![("image", Value::Image(img.clone())), ("has-image", b(true))]
                    }
                    Part::At(a) => vec![("at", n(a as f64))],
                })
                .collect();
            self.wide_put(i, &w);
        }
    }
    /// one slot of `WideCovers.items`
    pub(super) fn wide_put(&self, i: usize, f: &[(&str, Value)]) {
        if let Value::Model(m) = self.get("WideCovers", "items")
            && let Some(v) = m.row_data(i)
        {
            // E3-5b.1: the host holds its own copy of the slots: the edited list goes in whole (the three rows)
            let mut all: Vec<Value> = m.iter().collect();
            all[i] = with(&v, f);
            self.put("WideCovers", "items", rows(all));
        }
    }
    pub(super) fn wide_ask(&self, id: i64, unpack: bool) {
        let ask = {
            let rows = self.rows.borrow();
            let r = rows.iter().find(|r| r.id == id);
            r.map(|r| Ask {
                cover: Some(r.banner.clone()),
                ..ask_of(r)
            })
        };
        let (Some(a), Some(h)) = (ask, self.wides.get()) else {
            return;
        };
        let mark = a.cover.as_ref().map(|c| c.mark.as_str());
        let kept = self.wide_kept.borrow();
        if !(unpack && kept.iter().any(|k| k.0 == id && Some(k.1.as_str()) == mark)) {
            h.ask(a, unpack);
        }
    }
    /// the row stands: its wide cover, and those beside it for the next steps (the last wish is served first)
    fn wide_rest(&self) {
        let Some((_, it, i)) = self.front_row() else {
            return;
        };
        for (d, unpack) in [(4, false), (3, false), (2, true), (1, true), (0, true)] {
            for j in [i.checked_sub(d), i.checked_add(d)].into_iter().flatten() {
                if let Some(n) = Live::hero_of(&it, j) {
                    self.wide_ask(n, unpack);
                }
            }
        }
    }
    pub(super) fn wide_said(&self, id: i64, said: Said) {
        let Said::Picture(p) = said else { return };
        let Some(mark) = self.wide_mark(id) else {
            return;
        };
        {
            let mut kept = self.wide_kept.borrow_mut();
            kept.retain(|k| k.0 != id);
            kept.push((id, mark, Image::from_rgba8(p)));
            // 1.6 MB each
            if kept.len() > 16
                && let Some(i) = kept.iter().position(|k| k.0 != self.wide.get())
            {
                kept.remove(i);
            }
        }
        if id == self.wide.get()
            && let Some((_, it, at)) = self.front_row()
            && Live::hero_of(&it, at) == Some(id)
        {
            self.wide_show(id, at);
        }
    }
    pub(super) fn cover_said(&self, id: i64, said: Said) {
        let Said::Cover(a) = said else { return };
        let (cover, mut tile, mut generated) = images(&a);
        if !self.square_covers() && self.has_square(id) {
            // the small picture is the square cover's
            if let Some((_, t, g)) = self.art.borrow().get(&id) {
                (tile, generated) = (t.clone(), *g);
            }
        }
        self.art_came(id, (cover, tile, generated));
    }
    /// The square cover of a game is there, in this theme's folder.
    fn has_square(&self, id: i64) -> bool {
        let l = self.rows.borrow();
        let r = l.iter().find(|r| r.id == id);
        r.is_some_and(|r| crate::heroes::square_file(&self.squares_dir, id, &r.slug).is_some())
    }
    /// Covers come one after the other at the first start: the rows are made anew for some at a time.
    fn art_came(&self, id: i64, art: (Option<Image>, Image, bool)) {
        self.art.borrow_mut().insert(id, art);
        self.unlocks_cover(id);
        if !self.covers_timer.running() {
            self.covers_timer
                .start(TimerMode::SingleShot, Duration::from_millis(1500), || {
                    if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) {
                        h.remake();
                        h.channels();
                        if h.second() {
                            h.group_again();
                        }
                        if h.on_game() {
                            h.behind_old.set(true);
                        }
                        h.hero_look();
                        h.gates();
                        h.overlay_covers();
                    }
                });
        }
    }
    /// A square cover came: it is the game's small picture, and its cover in a theme that shows squares. Where there is none, such a
    /// theme shows all of the upright one, and for that it is to be a large one.
    pub(super) fn square_said(&self, id: i64, said: Said) {
        match said {
            Said::Cover(a) if self.square_covers() => self.cover_said(id, Said::Cover(a)),
            Said::Cover(a) => {
                let had = self.art.borrow().get(&id).cloned();
                // (none: the game went meanwhile)
                if let Some((cover, ..)) = had {
                    self.art_came(id, (cover, image_of(&a.tile), false));
                }
            }
            _ if self.square_covers() => self.upright_wanted(id, true),
            _ => {}
        }
    }
    /// The large upright cover of a game, unless it is there. `shown`: it is shown when it comes, else it is only kept.
    pub(super) fn upright_wanted(&self, id: i64, shown: bool) {
        let rows = self.rows.borrow();
        let (Some(r), Some(covers)) = (rows.iter().find(|r| r.id == id), self.covers.get()) else {
            return;
        };
        let c = self.own_cover(id);
        if crate::heroes::cover_file(&self.covers_dir, id, &r.slug, &c.mark).is_none() {
            let cover = Some(c);
            covers.ask(Ask { cover, ..ask_of(r) }, shown);
        }
    }
    /// The pictures kept for the games beside the one in front go (see heap.rs): the one in front, the collage walls
    /// and the wide covers in their places stay.
    pub(super) fn hero_prune(&self) {
        let front = [self.hero.get(), self.hero_shown.get()];
        let (mut heroes, mut logos, mut wides) = (0, 0, 0);
        self.hero_kept.borrow_mut().retain(|k| {
            let stay = k.0 < 0 || front.contains(&k.0);
            heroes += usize::from(!stay);
            stay
        });
        let logo = [self.hero.get(), self.logo_shown.get()];
        self.logo_kept.borrow_mut().retain(|k| {
            let stay = logo.contains(&k.0);
            logos += usize::from(!stay);
            stay
        });
        let slots = self.wide_slots.borrow();
        self.wide_kept.borrow_mut().retain(|k| {
            let stay = k.0 == self.wide.get() || slots.holds(k.0, &k.1);
            wides += usize::from(!stay);
            stay
        });
        self.front_prune();
        tracing::info!(
            "pictures pruned while away: {heroes} heroes, {logos} logos, {wides} wide covers"
        );
    }
    /// The window is in front again after a pruning: the neighbours' pictures are asked for.
    pub(super) fn hero_back(&self) {
        self.hero_rest();
        self.wide_rest();
        self.front_rest();
    }
    // ---- the page of a start (1.49)
    /// The game `id` starts, or a picture of it has come: the page of the start has its wide picture and its logo, also
    /// where another game stood in front (a card of Welcome, a quick step).
    pub(super) fn start_art(&self, id: i64) {
        let page = self.get("Session", "splash");
        if field(&page, "active") != b(true) || text(&field(&page, "key")).parse() != Ok(id) {
            return;
        }
        let mut f = vec![];
        for (what, has, kept) in [
            ("art", "has-art", &self.hero_kept),
            ("logo", "has-logo", &self.logo_kept),
        ] {
            let kept = kept.borrow();
            if let Some((_, img)) = kept.iter().find(|k| k.0 == id)
                && field(&page, has) != b(true)
            {
                f.push((what, Value::Image(img.clone())));
                f.push((has, b(true)));
            }
        }
        if !f.is_empty() {
            self.put("Session", "splash", with(&page, &f));
        }
    }
    pub(super) fn hero_keep(&self, id: i64, img: &Image) {
        let mut kept = self.hero_kept.borrow_mut();
        kept.retain(|k| k.0 != id);
        kept.push((id, img.clone()));
        // the one in front, its neighbours and the last ones: 8 MB each
        if kept.len() > 6
            && let Some(i) = kept.iter().position(|k| k.0 != self.hero.get())
        {
            kept.remove(i);
        }
    }
    pub(super) fn hero_said(self: &Rc<Live>, id: i64, said: Said) {
        if matches!(said, Said::NoKey) && !self.hero_told.replace(true) {
            self.toast("SteamGridDB wants a key. In Lutris: right-click a game, SteamGrid, SteamGridDB API key.");
        }
        let Said::Picture(p) = said else {
            if id == self.hero.get() {
                self.hero_late.stop();
                self.put("Scenery", "has-art", b(false));
            }
            self.attract_art(id, "hero", true);
            return self.logo_none(id, "This game has no background to put its logo on.");
        };
        let img = Image::from_rgba8(p);
        self.hero_keep(id, &img);
        self.page_art(id);
        self.start_art(id);
        self.home_came(id);
        self.attract_art(id, "hero", false);
        if id == self.hero.get() && !self.hero_timer.running() {
            self.hero_show(id, img);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::shows;

    #[test]
    fn games_recent_favourites_and_categories() {
        for c in ["games", "recent", "favourites", "categories"] {
            assert!(shows("games", "", "", c), "{c}");
        }
        for c in ["welcome", "mine", "sources", "system"] {
            assert!(!shows("games", "", "", c), "{c}");
        }
        // the group that was open before says nothing about the dashboard
        assert!(!shows("games", "", "categories", "sources"));
    }

    #[test]
    fn inside_a_category_not_inside_a_source() {
        assert!(shows("games", "group", "categories", "category:RPG"));
        assert!(!shows("games", "group", "sources", "source:steam"));
        // a category that is named like a row
        assert!(!shows("games", "group", "sources", "games"));
    }

    #[test]
    fn the_other_settings() {
        assert!(shows("rows", "", "", "favourites"));
        assert!(shows("rows", "group", "sources", "source:steam"));
        for a in ["none", ""] {
            assert!(!shows(a, "", "", "games"), "{a}");
            assert!(!shows(a, "group", "categories", "category:RPG"), "{a}");
        }
    }
}
