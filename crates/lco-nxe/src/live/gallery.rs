//! The page "Captures" (`page:gallery`, 1.42): a wall of every video and screenshot, and its panel on the
//! dashboard. A second [`ShareTab`] beside the guide's (`live/captures.rs`), which shares with it how
//! `Captures` and `Gallery` are filled. SPDX-License-Identifier: GPL-3.0-only

use super::captures::{Thumbs, picture_of};
use super::*;
use lco_api::services::{CapturesState, GalleryState};
use lco_core::captures::clock;
use lco_core::guide_pictures::{Size, size_at, size_of};
use lco_core::share as sh;
use lco_core::share_tab::wall::Tally;
use lco_core::share_tab::{self as tab, Effect, Item, ShareTab};
use lco_core::ui_words::tr;
use std::collections::HashSet;

/// The id of the question before a capture goes to the trash.
pub(super) const ASK: &str = "gallery-delete";
/// The wall is this many cards across and down where the theme says nothing of it.
const WALL: (usize, usize) = (4, 2);
/// A page is at most so many cards across, and so many down: the pictures of this one and the next are held.
const WALL_MOST: i64 = 8;

/// So many of the newest captures are in `Gallery.latest`.
const LATEST: usize = 6;

/// What the panel on Home shows: its detail line and the file of its picture.
type Tile = (String, Option<PathBuf>);

#[derive(Default)]
pub(super) struct Gallery {
    /// made with the first tick of the loop
    pub(super) tab: RefCell<Option<ShareTab>>,
    /// runs only while `ShareTab::every` asks for it
    timer: Timer,
    /// what the timer runs at
    every: Cell<Option<Duration>>,
    thumbs: Thumbs,
    /// the newest picture of the preview
    picture: RefCell<Image>,
    /// the delete question is up and the tab waits for its answer
    pub(super) asking: Cell<bool>,
    /// a clip holds the music
    pub(super) holds: Cell<bool>,
    /// the height a preview is sized for
    height: Cell<u32>,
    /// the page is on the stack of places (also under another one)
    entered: Cell<bool>,
    /// the page was opened for the one capture that is large now (`act("show:<id>")`): closing that leads back
    lent: Cell<bool>,
    /// the panel as Home has it
    tile: RefCell<Option<Tile>>,
    /// the pictures of `Gallery.latest`, and what was sent last
    latest: Thumbs,
    told: RefCell<Vec<Item>>,
    /// the folders the menu row opened (a test opens no file manager)
    #[cfg(test)]
    opened: RefCell<Vec<PathBuf>>,
}

/// The user's own folders.
#[cfg(not(test))]
fn own_tab() -> Option<ShareTab> {
    let (pictures, videos) = sh::user_dirs();
    Some(ShareTab::new(pictures, videos, tab::starter()))
}

/// A test brings its own folders and player: it never reads the user's captures.
#[cfg(test)]
fn own_tab() -> Option<ShareTab> {
    None
}

/// The wall as a theme draws it (1.49, the table `[gallery]` of its theme.toml): the cards across and down, and how large it draws the
/// picture of one, in pixels of its design.
fn wall_of(l: &toml::Table) -> ((usize, usize), Option<Size>) {
    let n = |k: &str, or: usize| {
        let n = l.get(k).and_then(|v| v.as_integer());
        n.map_or(or, |n| n.clamp(1, WALL_MOST) as usize)
    };
    let shape = (n("columns", WALL.0), n("rows", WALL.1));
    (shape, l.get("picture").and_then(size_of))
}

fn is_page(p: &Place) -> bool {
    p.route == "home" && p.page == "gallery"
}

impl Live {
    /// The page is in front, with nothing but its own question over it.
    fn gallery_seen(&self) -> bool {
        is_page(&self.top())
            && match self.layers.borrow().last() {
                None => true,
                Some((l, _)) => l == "dialog" && *self.dialog.borrow() == ASK,
            }
    }

    /// A tab with the wall of the theme.
    pub(super) fn gallery_wall(&self, t: ShareTab) -> ShareTab {
        let (columns, rows) = wall_of(&self.table("gallery")).0;
        let latest = self
            .table("gallery")
            .get("latest")
            .and_then(|v| v.as_bool());
        let kept = if latest == Some(true) { LATEST } else { 0 };
        let mut t = t.with_wall(columns, rows).keep_newest(kept);
        t.set_thumb_size(self.gallery_picture());
        t.keep_quiet(self.quiet_games());
        t
    }

    /// The folders of the games the user hid: Home shows no capture of theirs. (A game that is not hidden may have the same name.)
    fn quiet_games(&self) -> HashSet<String> {
        let l = self.rows.borrow();
        let of = |hidden: bool| {
            let l = l.iter().filter(move |r| r.hidden == hidden);
            l.map(|r| sh::sanitize(&r.name)).collect::<HashSet<_>>()
        };
        &of(true) - &of(false)
    }

    /// The library was read again: a game may be hidden now, or shown again.
    pub(super) fn gallery_quiet(&self) {
        let quiet = self.quiet_games();
        let mut t = self.gallery.tab.borrow_mut();
        let changed = t.as_mut().is_some_and(|t| t.keep_quiet(quiet));
        drop(t);
        if changed {
            self.gallery_sync();
        }
    }

    /// 1.49: `Gallery.latest`, for a theme that asks for it (`[gallery] latest`): there whether the page is open or not.
    fn gallery_latest(&self) {
        let l = {
            let t = self.gallery.tab.borrow();
            t.as_ref().map(|t| t.newest(clock())).unwrap_or_default()
        };
        if l == *self.gallery.told.borrow() {
            return;
        }
        *self.gallery.told.borrow_mut() = l.clone();
        let view = tab::View {
            items: l,
            ..Default::default()
        };
        let mut l = self
            .captures_state_of(view, &self.gallery.latest, &RefCell::default())
            .items;
        let rows = self.rows.borrow();
        for i in &mut l {
            let game = rows.iter().find(|r| sh::sanitize(&r.name) == i.title);
            i.key = game.map(|r| r.key.clone()).unwrap_or_default();
        }
        self.spike.gallery_latest(l);
    }

    /// How large the theme draws the picture of a card, in pixels of this screen; `None`: it does not say.
    pub(super) fn gallery_picture(&self) -> Option<Size> {
        let size = wall_of(&self.table("gallery")).1?;
        let scale = self.c().map_or(1.0, |c| c.window().scale_factor());
        Some(size_at(size, self.px() as f32 * scale))
    }

    /// The first tick: the folders are read for the panel's counts.
    pub(super) fn gallery_start(&self) {
        if self.gallery.tab.borrow().is_some() {
            return;
        }
        let Some(t) = own_tab() else { return };
        let mut t = self.gallery_wall(t);
        t.set_size(tab::pip_size(self.gallery.height.get()));
        t.set_trims(!self.captures.uncut.get());
        t.peek();
        *self.gallery.tab.borrow_mut() = Some(t);
        self.gallery_sync();
    }

    /// The places or the layers changed: the page is read when it opens and put to rest when it is left.
    pub(super) fn gallery_gate(&self) {
        let g = &self.gallery;
        if g.asking.get() && !self.layers.borrow().iter().any(|l| l.0 == "dialog") {
            // the question went away without an answer
            self.gallery_answer(false);
        }
        let entered = self.stack.borrow().iter().any(is_page);
        let was = g.entered.replace(entered);
        if entered && !was {
            self.gallery_start();
        }
        let seen = self.gallery_seen();
        {
            let mut t = g.tab.borrow_mut();
            let Some(t) = t.as_mut() else { return };
            if entered && !was {
                t.open_wall();
            } else if !entered && was {
                t.rest();
            } else if entered && !seen {
                // the guide, a launch or another page lies over it: nothing plays unseen
                t.close_preview();
            } else {
                return;
            }
        }
        self.gallery_sync();
    }

    /// The window has `w` by `h` real pixels: a preview is made for the 16:9 part of it.
    pub(super) fn gallery_size(&self, w: f64, h: f64) {
        let height = h.min(w * 9.0 / 16.0).round() as u32;
        self.gallery.height.set(height);
        if let Some(t) = self.gallery.tab.borrow_mut().as_mut() {
            t.set_size(tab::pip_size(height));
            t.set_thumb_size(self.gallery_picture());
        }
    }

    /// Music, the timer, `Gallery`, the panel on Home and the prompts follow the tab.
    fn gallery_sync(&self) {
        let c = &self.gallery;
        // the tab gave up its question (the file left the list): the dialog goes too
        if c.asking.get() && c.tab.borrow().as_ref().is_some_and(|t| !t.asking()) {
            c.asking.set(false);
            if *self.dialog.borrow() == ASK {
                self.dialog.borrow_mut().clear();
                self.close_layer();
            }
        }
        let (view, holds, every, shown) = {
            let t = c.tab.borrow();
            let Some(t) = t.as_ref() else { return };
            (t.wall_view(clock()), t.holds_music(), t.every(), t.shown())
        };
        let grown = !view.view.preview_id.is_empty();
        if c.holds.replace(holds) != holds {
            self.music_held(holds || self.captures.holds.get());
        }
        self.gallery_timer(every);
        if !grown {
            c.lent.set(false);
        }
        // while the page is closed `Gallery` keeps its last state (the page is still on its way out) and only
        // the panel is kept up
        if shown {
            let v = self.captures_state_of(view.view, &c.thumbs, &c.picture);
            self.spike.gallery_state(state_of(
                v,
                GalleryState {
                    count: view.count as i32,
                    count_text: view.count_text,
                    columns: view.columns as i32,
                    rows: view.rows as i32,
                    page: view.page as i32,
                    pages: view.pages as i32,
                    page_text: view.page_text,
                    kinds: view.kinds,
                    kind: view.kind as i32,
                    game_text: view.game_text,
                    ..Default::default()
                },
            ));
        } else {
            c.thumbs.borrow_mut().clear();
        }
        if self.gallery_tile_state() != *c.tile.borrow() {
            self.channels();
        }
        self.gallery_latest();
        self.poll();
    }

    /// What the panel on Home should show now; `None`: there is no panel (no recorder and nothing recorded).
    fn gallery_tile_state(&self) -> Option<Tile> {
        let (tally, newest) = {
            let t = self.gallery.tab.borrow();
            let t = t.as_ref()?;
            (t.tally(), t.newest_video().map(|id| t.thumb_file(id)))
        };
        let any = tally.is_some_and(|t| t != Tally::default());
        if !any && self.share_state(false).recorder == sh::Recorder::NotInstalled {
            return None;
        }
        let detail = match tally {
            None => String::new(),
            Some(t) if t == Tally::default() => tr("No captures yet"),
            Some(t) => t.text(),
        };
        Some((detail, newest.filter(|f| f.is_file())))
    }

    /// The page is gone from the screen: its pictures are given back.
    pub(super) fn gallery_left(&self) {
        if self.gallery.entered.get() {
            return;
        }
        *self.gallery.picture.borrow_mut() = Image::default();
        self.gallery.thumbs.borrow_mut().clear();
        self.spike.gallery_state(GalleryState::default());
    }

    /// The panel `page:gallery`: its detail line and picture.
    pub(super) fn gallery_tile(&self) -> Option<(String, Option<Image>)> {
        let tile = self.gallery_tile_state();
        *self.gallery.tile.borrow_mut() = tile.clone();
        tile.map(|(detail, file)| (detail, file.and_then(|f| Image::load_from_path(&f).ok())))
    }

    fn gallery_timer(&self, every: Option<Duration>) {
        let c = &self.gallery;
        if c.every.replace(every) == every {
            return;
        }
        match every {
            Some(d) => c.timer.start(slint::TimerMode::Repeated, d, || {
                if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) {
                    h.gallery_tick();
                }
            }),
            None => c.timer.stop(),
        }
    }

    /// The timer's beat: what the threads and the player did.
    pub(super) fn gallery_tick(self: &Rc<Live>) {
        let c = &self.gallery;
        let (tick, holds, every) = {
            let mut t = c.tab.borrow_mut();
            let Some(t) = t.as_mut() else {
                self.gallery_timer(None);
                return;
            };
            let tick = t.tick(Instant::now());
            if tick.frame
                && let Some((rgba, (w, h))) = t.picture()
            {
                *c.picture.borrow_mut() = picture_of(rgba, w, h);
            }
            (tick, t.holds_music(), t.every())
        };
        if tick.changed || holds != c.holds.get() {
            self.gallery_sync();
        } else {
            if tick.frame {
                // a new video frame is one picture: nothing else is pushed for it
                self.spike.gallery_frame(c.picture.borrow().clone());
            }
            self.gallery_timer(every);
        }
        if let Some((text, _)) = tick.said {
            self.toast(&text);
        }
    }

    /// Runs `f` on the tab; everything follows when it says something changed.
    fn gallery_with<R>(&self, f: impl FnOnce(&mut ShareTab) -> R) -> Option<R> {
        let r = self.gallery.tab.borrow_mut().as_mut().map(f);
        if r.is_some() {
            self.gallery_sync();
        }
        r
    }

    /// `Gallery.move-by`.
    pub(super) fn gallery_move(&self, x: i32, y: i32) {
        self.gallery_with(|t| t.move_by(x, y));
    }

    /// `Gallery.turn`.
    pub(super) fn gallery_turn(&self, by: i32) {
        self.gallery_with(|t| t.turn(by));
    }

    /// `Gallery.select`.
    pub(super) fn gallery_select(&self, index: i32) {
        if let Ok(i) = usize::try_from(index) {
            self.gallery_with(|t| t.select(i));
        }
    }

    /// `Gallery.set-kind`.
    pub(super) fn gallery_set_kind(&self, index: i32) {
        if let Ok(i) = usize::try_from(index) {
            self.gallery_with(|t| t.set_kind(i));
        }
    }

    /// `Gallery.next-game`.
    pub(super) fn gallery_next_game(&self) {
        self.gallery_with(ShareTab::next_game);
    }

    /// `Gallery.nudge`.
    pub(super) fn gallery_nudge(&self, by: i32) {
        self.gallery_with(|t| t.nudge(by));
    }

    /// `Gallery.act`.
    pub(super) fn gallery_act(self: &Rc<Live>, what: &str) {
        // a late press cannot start a player nobody sees
        if what == "open" && !self.gallery_seen() {
            return;
        }
        if let Some(id) = what.strip_prefix("show:") {
            return self.gallery_show(id);
        }
        if what == "close" && self.gallery.lent.get() {
            let plain = (self.gallery.tab.borrow().as_ref()).is_some_and(|t| t.is_plainly_grown());
            if plain {
                // the page goes with the capture still large in it: the wall, which nobody asked for, is never seen
                self.gallery.lent.set(false);
                return self.back();
            }
        }
        match self.gallery_with(|t| t.act(what, clock())) {
            Some(Effect::Folder(dir)) => self.gallery_folder(&dir),
            Some(Effect::AskDelete { title, line }) => {
                self.ask(ASK, &title, &line, &[&tr("Delete"), &tr("Keep")]);
                self.gallery.asking.set(true);
            }
            Some(Effect::None) | None => {}
        }
    }

    /// 1.57, `act("show:<id>")`: one of `Gallery.latest`, wherever the theme shows it, on the page of the captures and grown at once. From
    /// another page, closing it leads back there.
    fn gallery_show(self: &Rc<Live>, id: &str) {
        let there = (self.gallery.tab.borrow().as_ref()).is_some_and(|t| t.holds(id));
        if !there {
            return;
        }
        let from_elsewhere = !self.gallery_seen();
        if from_elsewhere {
            self.go("home", "", "gallery");
        }
        if self.gallery_with(|t| t.show_card(id)) == Some(true) {
            self.gallery_act("open");
            self.gallery.lent.set(from_elsewhere);
        }
    }

    fn gallery_folder(&self, dir: &Path) {
        #[cfg(not(test))]
        super::open(dir);
        #[cfg(test)]
        self.gallery.opened.borrow_mut().push(dir.to_path_buf());
    }

    /// The delete question was answered, or went away (no).
    pub(super) fn gallery_answer(&self, yes: bool) {
        if self.gallery.asking.replace(false) {
            let what = if yes { "confirm" } else { "cancel" };
            self.gallery_with(|t| t.act(what, clock()));
        }
    }

    /// The legend of the page while it is in front (`Live::poll` puts it in `Input.hints`).
    pub(super) fn gallery_prompts(&self, tabs: bool) -> Option<Vec<(String, String)>> {
        if !is_page(&self.top()) {
            return None;
        }
        let t = self.gallery.tab.borrow();
        let hints = t.as_ref()?.wall_hints(tabs);
        Some(
            hints
                .into_iter()
                .map(|(g, l)| (g.to_string(), tr(l)))
                .collect(),
        )
    }

    /// The walk's step `captures DIR`: every file below `from` moves to the same place beside `from`.
    pub(crate) fn step_captures(&self, from: &Path) {
        fn bring(from: &Path, to: &Path) -> std::io::Result<()> {
            for e in std::fs::read_dir(from)? {
                let e = e?;
                let target = to.join(e.file_name());
                if e.file_type()?.is_dir() {
                    bring(&e.path(), &target)?;
                } else {
                    std::fs::create_dir_all(to)?;
                    std::fs::rename(e.path(), target)?;
                }
            }
            Ok(())
        }
        let done = from.parent().map(|to| bring(from, to));
        if !matches!(done, Some(Ok(()))) {
            tracing::error!("step captures: {}: {done:?}", from.display());
        }
        self.gallery_refresh();
    }

    /// A capture was saved or deleted: the folders are read again.
    pub(super) fn gallery_refresh(&self) {
        self.gallery_with(|t| {
            if t.shown() {
                t.refresh();
            } else {
                t.peek();
            }
        });
    }

    /// The window lost the focus: nothing keeps playing behind another one.
    pub(super) fn gallery_unfocused(self: &Rc<Live>) {
        if self.gallery.asking.get() && *self.dialog.borrow() == ASK {
            self.dialog.borrow_mut().clear();
            self.close_layer();
            self.gallery_answer(false);
        }
        self.gallery_with(ShareTab::close_preview);
    }

    /// The loop is over: no player is left behind.
    pub(crate) fn gallery_stop(&self) {
        self.gallery.timer.stop();
        self.gallery.every.set(None);
        if let Some(t) = self.gallery.tab.borrow_mut().as_mut() {
            t.rest();
        }
    }
}

/// `Gallery`: what `Captures` has too, and the wall's own members in `own`.
fn state_of(v: CapturesState, own: GalleryState) -> GalleryState {
    // every member by its name: one that is added to `Captures` and forgotten here does not compile
    let CapturesState {
        items,
        count: _, // the page counts all its captures, not the ones in front
        empty_text,
        cursor,
        preview_id,
        preview_state,
        preview_image,
        preview_has_image,
        preview_progress,
        preview_time_text,
        preview_note,
        preview_hints,
        menu_open,
        menu_title,
        menu,
        trim,
        preview_at_start,
        preview_at_end,
    } = v;
    GalleryState {
        items,
        empty_text,
        cursor,
        preview_id,
        preview_state,
        preview_image,
        preview_has_image,
        preview_progress,
        preview_time_text,
        preview_note,
        preview_hints,
        menu_open,
        menu_title,
        menu,
        trim,
        preview_at_start,
        preview_at_end,
        ..own
    }
}

#[cfg(test)]
#[path = "gallery_tests.rs"]
mod tests;
