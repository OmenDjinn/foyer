//! The first tile of Home (1.53): the game played last with its wide picture cut to the tile, its logo and one line.
//! A theme asks for it with `[pictures] last` in its theme.toml; without the table nothing here does anything.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::guide_pictures::{self as made, Shape, Size, Store};
use std::cell::OnceCell;
use std::collections::HashSet;
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct HomeTile {
    /// The made pictures, kept on the disk and not among the runtime files of the guide: they are there with the first
    /// frame of Home after a restart of the computer too.
    store: OnceCell<Store>,
    /// the game whose tile it is, and whether a file of it is still to come from the net
    game: Cell<i64>,
    short: Cell<bool>,
    /// the game whose files were asked for last
    asked: Cell<i64>,
    /// the pictures a worker is at, and those it could not make
    making: RefCell<HashSet<PathBuf>>,
    failed: RefCell<HashSet<PathBuf>>,
}

/// One picture of the tile to be had: where its small copy is kept, and what it is made of.
struct Part {
    src: PathBuf,
    size: Size,
    logo: bool,
    place: PathBuf,
}

impl Part {
    fn new(store: &Store, src: PathBuf, size: Size, logo: bool) -> Option<Part> {
        let place = if logo {
            store.logo_place(&src, size)
        } else {
            store.place(&src, Shape::Fill(size.0, size.1))
        }?;
        Some(Part {
            src,
            size,
            logo,
            place,
        })
    }

    /// For a worker.
    fn make(&self, store: &Store) -> bool {
        let made = if self.logo {
            store.make_logo(&self.src, self.size, || {
                lco_media::heroes::logo_rgba(&self.src)
            })
        } else {
            store.make(&self.src, Shape::Fill(self.size.0, self.size.1))
        };
        made.is_some()
    }
}

/// The most room a logo has on the tile: what `ChannelItem.logo` promises is no more than half as large again as drawn.
fn logo_box((w, h): Size) -> Size {
    (w * 5 / 8, h / 3)
}

/// The three games the panel of the library shows the covers of: the ones played last. `rows`: hidden, when last.
pub(super) fn last_three(rows: &[(bool, Option<i64>)]) -> Option<[usize; 3]> {
    let mut l: Vec<(usize, i64)> = rows
        .iter()
        .enumerate()
        .filter_map(|(i, &(hidden, last))| Some((i, last.filter(|_| !hidden)?)))
        .collect();
    l.sort_by_key(|&(_, t)| std::cmp::Reverse(t));
    Some([l.first()?.0, l.get(1)?.0, l.get(2)?.0])
}

impl Live {
    /// `covers` of the panel of the library (1.53): those of the three games played last, the pictures the rows have.
    /// Empty when fewer than three have a real one.
    pub(super) fn library_covers(&self, rows: &[Row]) -> Value {
        let l: Vec<(bool, Option<i64>)> = rows.iter().map(|r| (r.hidden, r.last)).collect();
        let art = self.art.borrow();
        let cover = |i: usize| art.get(&rows[i].id)?.0.clone().map(Value::Image);
        let three = last_three(&l).and_then(|t| t.iter().map(|&i| cover(i)).collect());
        super::rows(three.unwrap_or_default())
    }

    /// A size of `[pictures]`, in pixels of the window. None without the key, and before the window has its size.
    pub(super) fn picture_size(&self, key: &str) -> Option<Size> {
        let size = self
            .toml
            .get("pictures")?
            .get(key)
            .and_then(made::size_of)?;
        let scale = self.c().map_or(1.0, |c| c.window().scale_factor());
        let px = self.px() as f32 * scale;
        (px > 0.0).then(|| made::size_at(size, px))
    }

    /// The window has a size, or another one: a theme's pictures are made for it.
    pub(super) fn home_sized(self: &Rc<Live>) {
        if self.toml.contains_key("pictures") {
            self.channels();
            self.front_sized();
        }
    }

    /// Where the made pictures of the tile are kept.
    pub(super) fn home_keeps(&self, dir: PathBuf) {
        let _ = self.home_tile.store.set(Store::new(dir));
    }

    /// `art`, `logo` and `line` of the panel of the game played last (`g`, a `Game`).
    pub(super) fn home_fields(&self, g: &Value) -> Vec<(&'static str, Value)> {
        let Some(size) = self.picture_size("last") else {
            return vec![];
        };
        let line = lco_core::ui_words::home_line(
            field(g, "running") == b(true),
            &text(&field(g, "last-played-text")),
            &text(&field(g, "playtime-text")),
        );
        let mut f = vec![("line", s(&line))];
        let key = text(&field(g, "key"));
        let found = {
            let rows = self.rows.borrow();
            let r = rows.iter().find(|r| r.key == key);
            r.map(|r| (r.id, r.slug.clone()))
        };
        let (Some((id, slug)), Some(store)) = (found, self.home_tile.store.get()) else {
            return f;
        };
        let wide = self.heroes.get().and_then(|h| h.kept(id, &slug));
        let logo = self.logos.get().and_then(|h| h.kept(id, &slug));
        let short = wide.is_none() || logo.is_none();
        self.home_tile.game.set(id);
        self.home_tile.short.set(short);
        // not on the disk yet: the green face stays until it comes
        if short && self.home_tile.asked.replace(id) != id {
            self.hero_ask(id, true);
        }
        let art = wide.and_then(|w| Part::new(store, w, size, false));
        let Some(art) = art else { return f };
        let logo = logo.and_then(|l| Part::new(store, l, logo_box(size), true));
        let parts: Vec<Part> = {
            let failed = self.home_tile.failed.borrow();
            let all = [Some(art), logo].into_iter().flatten();
            all.filter(|p| !failed.contains(&p.place)).collect()
        };
        // both at once, so that the tile changes once
        if parts.iter().any(|p| !p.place.is_file()) {
            self.home_make(store, parts);
            return f;
        }
        for p in parts {
            let Ok(img) = Image::load_from_path(&p.place) else {
                continue;
            };
            if p.logo {
                f.extend([("logo", Value::Image(img)), ("has-logo", b(true))]);
            } else {
                f.extend([
                    ("art", Value::Image(img)),
                    ("has-art", b(true)),
                    ("art-full", b(true)),
                ]);
            }
        }
        f
    }

    /// A worker makes what is not there, then the rows are said again.
    fn home_make(&self, store: &Store, mut parts: Vec<Part>) {
        parts.retain(|p| !p.place.is_file());
        let places: Vec<PathBuf> = parts.iter().map(|p| p.place.clone()).collect();
        {
            let mut making = self.home_tile.making.borrow_mut();
            if places.iter().all(|p| making.contains(p)) {
                return;
            }
            making.extend(places.iter().cloned());
        }
        let store = store.clone();
        let started = std::thread::Builder::new()
            .name("lco-home-tile".into())
            .spawn(move || {
                let failed = parts.iter().filter(|p| !p.make(&store));
                let failed: Vec<PathBuf> = failed.map(|p| p.place.clone()).collect();
                post(move |h| h.home_made(&places, failed));
            });
        if let Err(e) = started {
            tracing::warn!("the pictures of Home are not made: {e}");
        }
    }

    fn home_made(self: &Rc<Live>, places: &[PathBuf], failed: Vec<PathBuf>) {
        self.home_tile
            .making
            .borrow_mut()
            .retain(|p| !places.contains(p));
        self.home_tile.failed.borrow_mut().extend(failed);
        self.channels();
    }

    /// The wide picture or the logo of a game has come: is it one the tile waits for?
    pub(super) fn home_came(self: &Rc<Live>, id: i64) {
        if self.home_tile.short.get() && self.home_tile.game.get() == id {
            self.channels();
        }
    }
}

#[cfg(test)]
#[path = "home_tile_tests.rs"]
mod tests;
