//! The Share tab's captures in the console: the host side of [`lco_core::share_tab`]. It feeds the
//! `Captures` global, runs the one timer and keeps music, sound and the delete question in step with the
//! preview. SPDX-License-Identifier: GPL-3.0-only

use super::*;
use lco_api::mirror::{ActionItem, CaptureItem, Hint};
use lco_api::services::{CapturesState, TrimState};
use lco_core::captures::clock;
use lco_core::share as sh;
use lco_core::share_tab::{self as tab, Effect, Pixels, ShareTab};
use lco_core::ui_words::{hint_face, tr};
use std::sync::Arc;

/// The id of the question before a capture goes to the trash.
pub(super) const ASK: &str = "capture-delete";

/// Thumbnails already made into pictures: the same `Arc` is the same picture.
pub(super) type Thumbs = RefCell<HashMap<usize, (Arc<Pixels>, Image)>>;

#[derive(Default)]
pub(super) struct Captures {
    /// made the first time the Share tab is there
    tab: RefCell<Option<ShareTab>>,
    /// runs only while `ShareTab::every` asks for it
    timer: Timer,
    /// what the timer runs at
    every: Cell<Option<Duration>>,
    thumbs: Thumbs,
    /// the newest picture of the preview
    picture: RefCell<Image>,
    /// the delete question is up and the tab waits for its answer
    pub(super) asking: Cell<bool>,
    /// `GuideMenu.share-open` as the theme has it
    dropped: Cell<bool>,
    /// a clip holds the music
    pub(super) holds: Cell<bool>,
    /// the height a preview is sized for
    height: Cell<u32>,
    /// the theme in front cannot show a clip being trimmed (its `api` is older than 1.46)
    pub(super) uncut: Cell<bool>,
    /// the folders the menu row opened (a test opens no file manager)
    #[cfg(test)]
    opened: RefCell<Vec<PathBuf>>,
}

pub(super) fn picture_of(rgba: &[u8], w: u32, h: u32) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        rgba, w, h,
    ))
}

/// The tab over the user's own folders.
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

impl Live {
    /// The guide is open and, or under its question, in front.
    fn captures_seen(&self) -> bool {
        // of the dialogs only the tab's own question: nothing plays on under another one (quit, a Steam page)
        matches!(
            self.layers.borrow().last(),
            Some((l, _)) if l == "main-menu" || (l == "dialog" && *self.dialog.borrow() == ASK)
        )
    }

    fn captures_guide_open(&self) -> bool {
        self.layers.borrow().iter().any(|l| l.0 == "main-menu")
    }

    /// The layers or the game changed: the tab is read when the guide opens and put to rest when it closes.
    pub(super) fn captures_gate(&self) {
        let c = &self.captures;
        if c.asking.get() && !self.layers.borrow().iter().any(|l| l.0 == "dialog") {
            // the question went away without an answer
            self.captures_answer(false);
        }
        let open = self.captures_guide_open() && !sh::menu(&self.share_state(false)).top.is_empty();
        if open && c.tab.borrow().is_none() {
            let made = own_tab().map(|t| self.captures_sized(t));
            *c.tab.borrow_mut() = made;
        }
        let seen = self.captures_seen();
        let game = self.share_game().map(|g| g.1);
        {
            let mut t = c.tab.borrow_mut();
            let Some(t) = t.as_mut() else { return };
            if open {
                // the tab is about the game that runs: only its captures (all of them in the picture walk)
                t.set_game(game.as_deref());
            }
            if open && !t.shown() {
                t.show();
            } else if !open && t.shown() {
                t.rest();
            } else if open && !seen {
                // something else lies over the guide: nothing plays unseen
                t.close_preview();
            } else if !open {
                return;
            }
        }
        self.captures_sync();
    }

    fn captures_sized(&self, mut t: ShareTab) -> ShareTab {
        t.set_size(tab::pip_size(self.captures.height.get()));
        t.set_trims(!self.captures.uncut.get());
        t
    }

    /// The theme in front knows no trimming: no menu of a clip offers it, here or on the page.
    pub(crate) fn captures_uncut(&self) {
        self.captures.uncut.set(true);
        for t in [&self.captures.tab, &self.gallery.tab] {
            if let Some(t) = t.borrow_mut().as_mut() {
                t.set_trims(false);
            }
        }
    }

    /// The window has `w` by `h` real pixels: a preview is made for the 16:9 part of it.
    pub(super) fn captures_size(&self, w: f64, h: f64) {
        let height = h.min(w * 9.0 / 16.0).round() as u32;
        self.captures.height.set(height);
        if let Some(t) = self.captures.tab.borrow_mut().as_mut() {
            t.set_size(tab::pip_size(height));
        }
    }

    /// Music, the timer and `Captures` follow the tab. Called after every call into it.
    fn captures_sync(&self) {
        let c = &self.captures;
        // the tab gave up its question (a chord's screenshot, the game ended, the file left the list): the dialog
        // goes too, or its "Delete" would do nothing
        if c.asking.get() && c.tab.borrow().as_ref().is_some_and(|t| !t.asking()) {
            c.asking.set(false);
            if *self.dialog.borrow() == ASK {
                self.dialog.borrow_mut().clear();
                self.close_layer();
            }
        }
        let (view, holds, every, dropped) = {
            let t = c.tab.borrow();
            let Some(t) = t.as_ref() else { return };
            let now = clock();
            (t.view(now), t.holds_music(), t.every(), t.drop_is_open())
        };
        // the guide closing shuts the options without building the rows again
        if !dropped && c.dropped.replace(false) {
            self.guide_menu_put("share-options", rows(vec![]));
            self.guide_menu_put("share-open", b(false));
            self.small_menu(None);
        }
        if c.holds.replace(holds) != holds {
            self.music_held(holds || self.gallery.holds.get());
        }
        self.captures_timer(every);

        let state = self.captures_state_of(view, &c.thumbs, &c.picture);
        self.spike.captures_state(state);
    }

    /// The members `Captures` and `Gallery` have in common, from a view of a tab. `thumbs` and `picture` are
    /// the caller's: a thumbnail already made into a picture is not made again.
    pub(super) fn captures_state_of(
        &self,
        view: tab::View,
        thumbs: &Thumbs,
        picture: &RefCell<Image>,
    ) -> CapturesState {
        let mut used = HashMap::new();
        let mut film = None;
        let items: Vec<CaptureItem> = {
            let mut known = thumbs.borrow_mut();
            let mut image_of = |p: Arc<Pixels>| {
                let key = Arc::as_ptr(&p) as usize;
                let (p, img) = known.remove(&key).unwrap_or_else(|| {
                    let img = picture_of(&p.rgba, p.w, p.h);
                    (p, img)
                });
                used.insert(key, (p, img.clone()));
                img
            };
            if let Some(p) = view.trim.strip {
                film = Some(image_of(p));
            }
            let items = view
                .items
                .into_iter()
                .map(|i| {
                    let thumb = i.thumb.map(&mut image_of);
                    CaptureItem {
                        id: i.id,
                        kind: i.kind.into(),
                        title: i.title,
                        line: i.line,
                        has_thumb: thumb.is_some(),
                        thumb: thumb.unwrap_or_default(),
                        length_text: i.length_text,
                        when_text: i.when_text,
                        ..Default::default()
                    }
                })
                .collect();
            *known = std::mem::take(&mut used);
            items
        };
        // until there is a frame the poster stands in: the thumbnail of the grown card
        let grown = items.iter().find(|i| i.id == view.preview_id);
        let poster = grown.filter(|i| i.has_thumb).map(|i| i.thumb.clone());
        if !view.preview_has_image {
            *picture.borrow_mut() = poster.clone().unwrap_or_default();
        }
        let has_image = view.preview_has_image || poster.is_some();
        let family = text(&self.get("Input", "pad-family"));
        CapturesState {
            count: items.len() as i32,
            items,
            empty_text: view.empty_text,
            cursor: view.cursor as i32,
            preview_id: view.preview_id,
            preview_state: view.preview_state.into(),
            preview_image: picture.borrow().clone(),
            preview_has_image: has_image,
            preview_progress: view.preview_progress,
            preview_time_text: view.preview_time_text,
            preview_note: view.preview_note,
            preview_at_start: view.preview_at_start,
            preview_at_end: view.preview_at_end,
            preview_hints: view
                .preview_hints
                .into_iter()
                .map(|(glyph, label)| Hint {
                    face: hint_face(&family, glyph).into(),
                    glyph: glyph.into(),
                    label,
                    enabled: true,
                })
                .collect(),
            menu_open: view.menu_open,
            menu_title: view.menu_title,
            menu: view
                .menu
                .into_iter()
                .map(|r| ActionItem {
                    id: r.id.into(),
                    label: tr(r.label),
                    enabled: true,
                    danger: r.id == "delete",
                    hint: tr(r.hint),
                    ..Default::default()
                })
                .collect(),
            trim: TrimState {
                state: view.trim.state.into(),
                has_strip: film.is_some(),
                strip: film.unwrap_or_default(),
                from: view.trim.from,
                to: view.trim.to,
                start_text: view.trim.start_text,
                title: view.trim.title,
                end_text: view.trim.end_text,
            },
        }
    }

    fn captures_timer(&self, every: Option<Duration>) {
        let c = &self.captures;
        if c.every.replace(every) == every {
            return;
        }
        match every {
            Some(d) => c.timer.start(slint::TimerMode::Repeated, d, || {
                if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade) {
                    h.captures_tick();
                }
            }),
            None => c.timer.stop(),
        }
    }

    /// The timer's beat: what the threads and the player did.
    pub(super) fn captures_tick(self: &Rc<Live>) {
        let c = &self.captures;
        let (tick, holds, every) = {
            let mut t = c.tab.borrow_mut();
            let Some(t) = t.as_mut() else {
                self.captures_timer(None);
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
            self.captures_sync();
        } else {
            if tick.frame {
                // a new video frame is one picture: nothing else is pushed for it
                self.spike.captures_frame(c.picture.borrow().clone());
            }
            self.captures_timer(every);
        }
        if let Some((text, _)) = tick.said {
            self.toast(&text);
            // a capture may have gone: the Home panel counts again
            self.gallery_refresh();
        }
    }

    /// Runs `f` on the tab and lets everything follow. `None`: there is no tab.
    fn captures_with<R>(&self, f: impl FnOnce(&mut ShareTab) -> R) -> Option<R> {
        let r = self.captures.tab.borrow_mut().as_mut().map(f);
        if r.is_some() {
            self.captures_sync();
        }
        r
    }

    /// `Captures.nudge`.
    pub(super) fn captures_nudge(&self, by: i32) {
        self.captures_with(|t| t.nudge(by));
    }

    /// `Captures.act`.
    pub(super) fn captures_act(self: &Rc<Live>, what: &str) {
        // a late press cannot start a player nobody sees
        if what == "open" && !self.captures_seen() {
            return;
        }
        match self.captures_with(|t| t.act(what, clock())) {
            Some(Effect::Folder(dir)) => self.captures_folder(&dir),
            Some(Effect::AskDelete { title, line }) => {
                self.ask(ASK, &title, &line, &[&tr("Delete"), &tr("Keep")]);
                self.captures.asking.set(true);
            }
            Some(Effect::None) | None => {}
        }
    }

    fn captures_folder(&self, dir: &Path) {
        #[cfg(not(test))]
        super::open(dir);
        #[cfg(test)]
        self.captures.opened.borrow_mut().push(dir.to_path_buf());
    }

    /// The delete question was answered, or went away (no).
    pub(super) fn captures_answer(&self, yes: bool) {
        if self.captures.asking.replace(false) {
            let what = if yes { "confirm" } else { "cancel" };
            self.captures_with(|t| t.act(what, clock()));
        }
    }

    /// `GuideMenu.share-drop`, and the row "Save gameplay".
    pub(super) fn captures_drop(&self, what: &str) {
        self.captures_with(|t| t.share_drop(what));
        self.share_menu();
    }

    /// The options close, when they are open.
    pub(super) fn captures_drop_close(&self) {
        if self.captures.dropped.get() {
            self.captures_drop("close");
        }
    }

    /// Another row of the Share tab runs: the preview and the options close, so neither is in a picture.
    pub(super) fn captures_row_runs(&self) {
        if self.captures_with(ShareTab::row_runs).is_some() {
            self.share_menu();
        }
    }

    /// A row made a capture: the folders are read again.
    pub(super) fn captures_refresh(&self) {
        self.captures_with(ShareTab::refresh);
        self.gallery_refresh();
    }

    /// `GuideMenu.share-options` and whether they are open.
    pub(super) fn captures_options(&self, m: &sh::Menu) -> (Vec<sh::Row>, bool) {
        match self.captures.tab.borrow_mut().as_mut() {
            Some(t) => {
                let rows = t.options(m).to_vec();
                self.captures.dropped.set(t.drop_is_open());
                (rows, t.drop_is_open())
            }
            None => (vec![], false),
        }
    }

    /// The window lost the focus: nothing keeps playing behind another one.
    pub(super) fn captures_unfocused(self: &Rc<Live>) {
        if self.captures.asking.get() && *self.dialog.borrow() == ASK {
            self.dialog.borrow_mut().clear();
            self.close_layer();
            self.captures_answer(false);
        }
        self.captures_with(ShareTab::close_preview);
    }

    /// The loop is over (a theme switch starts the program again): no player is left behind.
    pub(crate) fn captures_stop(&self) {
        self.captures.timer.stop();
        self.captures.every.set(None);
        if let Some(t) = self.captures.tab.borrow_mut().as_mut() {
            t.rest();
        }
    }
}

#[cfg(test)]
#[path = "captures_tests.rs"]
pub(super) mod tests;
