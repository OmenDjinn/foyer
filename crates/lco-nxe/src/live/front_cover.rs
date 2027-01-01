//! The upright cover of the game in front, or of the one whose page is open (1.56): `Scenery.cover`. A theme asks for it with
//! `[pictures] front` in its theme.toml, which also says how high it draws it; without that nothing here does anything.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;

/// So many are kept unpacked, less than a megabyte each: the one in front, its neighbours and the last ones.
const KEPT: usize = 5;

#[derive(Default)]
pub(super) struct FrontCover {
    /// gets them one by one, as high as the theme draws them
    pub(super) from: OnceCell<Heroes>,
    /// how high that is in this window, in pixels; 0 until it has its size
    high: Cell<u32>,
    /// the game whose cover is wanted; 0: none
    id: Cell<i64>,
    timer: Timer,
    /// those that are unpacked; without a picture: the game has none
    kept: RefCell<Vec<(i64, Option<Image>)>>,
}

/// The theme has a place for it.
pub(super) fn wanted(theme: &toml::Table) -> bool {
    let size = theme.get("pictures").and_then(|p| p.get("front"));
    size.and_then(lco_core::guide_pictures::size_of).is_some()
}

impl Live {
    pub(super) fn front_from(&self, from: Heroes) {
        let _ = self.front_cover.from.set(from);
    }
    /// The window has a size, or another one: the covers are made for it.
    pub(super) fn front_sized(&self) {
        let f = &self.front_cover;
        let Some(from) = f.from.get() else { return };
        let high = self.picture_size("front").map_or(0, |s| s.1);
        if high == 0 || f.high.replace(high) == high {
            return;
        }
        from.set_high(high);
        f.kept.borrow_mut().clear();
        self.front_rest();
        self.front_look();
    }
    /// The game in front on Home (0: something else is), or the one whose page is open. None: any other page, and what there is stays.
    fn front_game(&self) -> Option<i64> {
        let p = self.top();
        if matches!(p.route.as_str(), "game" | "details") {
            return p.params.parse().ok();
        }
        let (_, it, i) = self.front_row()?;
        Some(Live::hero_of(&it, i).unwrap_or(0))
    }
    /// Is another game in front?
    pub(super) fn front_look(&self) {
        let f = &self.front_cover;
        if f.high.get() == 0 {
            return;
        }
        let Some(id) = self.front_game() else { return };
        if f.id.replace(id) == id {
            return;
        }
        f.timer.stop();
        if id == 0 {
            return;
        }
        // a neighbour's is unpacked already
        self.front_show(id);
        // who runs along the row unpacks nothing
        f.timer
            .start(TimerMode::SingleShot, Duration::from_millis(140), || {
                if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) {
                    h.front_rest();
                }
            });
    }
    /// The row stands: the cover of the game in front, and those beside it for the next step (the last wish is served first).
    pub(super) fn front_rest(&self) {
        let id = self.front_cover.id.get();
        if id == 0 {
            return;
        }
        if let Some((_, it, i)) = self.front_row() {
            for (d, unpack) in [(3, false), (2, false), (1, true)] {
                for j in [i.checked_sub(d), i.checked_add(d)].into_iter().flatten() {
                    if let Some(n) = Live::hero_of(&it, j) {
                        self.front_ask(n, unpack);
                    }
                }
            }
        }
        self.front_ask(id, true);
    }
    fn front_ask(&self, id: i64, unpack: bool) {
        let there = |k: &(i64, Option<Image>)| k.0 == id && k.1.is_some();
        if unpack && self.front_cover.kept.borrow().iter().any(there) {
            return;
        }
        let ask = {
            let rows = self.rows.borrow();
            rows.iter().find(|r| r.id == id).map(ask_of)
        };
        if let (Some(a), Some(from)) = (ask, self.front_cover.from.get()) {
            let cover = Some(self.own_cover(id));
            from.ask(Ask { cover, ..a }, unpack);
        }
    }
    pub(super) fn front_said(&self, id: i64, said: Said) {
        let img = match said {
            Said::Picture(p) => Some(Image::from_rgba8(p)),
            _ => None,
        };
        let f = &self.front_cover;
        {
            let mut kept = f.kept.borrow_mut();
            kept.retain(|k| k.0 != id);
            kept.push((id, img));
            if kept.len() > KEPT
                && let Some(i) = kept.iter().position(|k| k.0 != f.id.get())
            {
                kept.remove(i);
            }
        }
        if id == f.id.get() {
            self.front_show(id);
        }
    }
    /// It goes to the theme, if it is unpacked, or if it is known that there is none.
    fn front_show(&self, id: i64) {
        let img = {
            let kept = self.front_cover.kept.borrow();
            kept.iter().find(|k| k.0 == id).map(|k| k.1.clone())
        };
        let Some(img) = img else { return };
        // the key is last: it says whose the others are
        self.put("Scenery", "has-cover", b(img.is_some()));
        if let Some(img) = img {
            self.put("Scenery", "cover", Value::Image(img));
        }
        self.put("Scenery", "cover-key", s(&format!("game:{id}")));
    }
    /// The pictures of this game are other ones now.
    pub(super) fn front_forget(&self, id: i64) {
        let f = &self.front_cover;
        f.kept.borrow_mut().retain(|k| k.0 != id);
        if let Some(from) = f.from.get() {
            from.reached();
        }
        if f.id.get() == id {
            self.front_ask(id, true);
        }
    }
    /// Nobody looks: only the one in front stays.
    pub(super) fn front_prune(&self) {
        let f = &self.front_cover;
        f.kept.borrow_mut().retain(|k| k.0 == f.id.get());
    }
}

#[cfg(test)]
#[path = "front_cover_tests.rs"]
mod tests;
