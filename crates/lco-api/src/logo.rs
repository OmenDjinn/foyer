//! The logo editor of the typed host (End 3, E3-2b.1): the draft the page edits, held in Rust, and the `LogoEditor` members
//! that show it. The moves are `lco_core::logo_draft::Draft`'s, the words `lco_core::logo_places`'s: the same ones the NXE
//! host calls, so both hosts say the same thing for the same draft.
//!
//! Pure logic, no Slint.

use super::host::ApiHost;
use super::mirror::LogoPlace;
use lco_core::logo_draft::{Draft, Frame, SavePlan};
use lco_core::logo_places::{LogoBox, draft_words, same, saved_words, size_text};

/// The editor's state: the draft while the page is open, and what the page told (its frame, the logo's size).
#[derive(Default)]
pub struct LogoWork {
    draft: Option<Draft>,
    /// the page is open (a closed draft stays for the fade-out, and takes no moves)
    open: bool,
    frame: Option<Frame>,
    picture: Option<(i64, i64)>,
    key: String,
    name: String,
    alone: bool,
    /// the own place of the game and the place of all games when the page opened
    was: Option<(Option<LogoBox>, LogoBox)>,
    /// something changed that no queued event pushed (`frame`, `grow` are answered at once)
    dirty: bool,
}

/// Everything the page reads of the editor.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LogoView {
    /// `LogoEditor.open`
    pub open: bool,
    /// `LogoEditor.key`
    pub key: String,
    /// `LogoEditor.name`
    pub name: String,
    /// `LogoEditor.alone`
    pub alone: bool,
    /// `LogoEditor.draft`
    pub draft: LogoPlace,
    /// `LogoEditor.own`
    pub own: bool,
    /// `LogoEditor.all`
    pub all: bool,
    /// `LogoEditor.gliding`
    pub gliding: bool,
    /// `LogoEditor.line-x`
    pub line_x: f32,
    /// `LogoEditor.line-y`
    pub line_y: f32,
    /// `LogoEditor.heading`
    pub heading: String,
    /// `LogoEditor.note`
    pub note: String,
    /// `LogoEditor.size-text`
    pub size_text: String,
}

impl LogoWork {
    /// The page opens for the game `key` (called `name`): the draft is read from its places. False: one is open already
    /// (a second open would lose what the first edited), as the NXE host's `logo_open` refuses.
    pub fn open(
        &mut self,
        key: &str,
        name: &str,
        alone: bool,
        mine: Option<LogoBox>,
        all: LogoBox,
    ) -> bool {
        if self.open {
            return false;
        }
        let m = mine.unwrap_or(all);
        self.draft = Some(Draft::open(mine.is_some(), (m.x, m.y, m.size), all.into()));
        self.open = true;
        self.key = key.into();
        self.name = name.into();
        self.alone = alone;
        self.was = Some((mine, all));
        self.dirty = true;
        true
    }

    /// The page is gone, saved or not: the draft closes (it fades out on the game's place, with nothing gliding).
    pub fn end(&mut self) {
        if !self.open {
            return;
        }
        self.open = false;
        self.was = None;
        if let Some(d) = self.draft.as_mut() {
            d.close();
        }
        self.dirty = true;
    }

    /// Is the page open?
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The game the page is open for.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// `LogoEditor.frame`
    pub fn set_frame(&mut self, f: Frame) {
        if self.frame != Some(f) {
            self.frame = Some(f);
            self.dirty = true;
        }
    }

    /// The size of the logo picture the page shows (`None`: there is none).
    pub fn set_picture(&mut self, p: Option<(i64, i64)>) {
        if self.picture != p {
            self.picture = p;
            self.dirty = true;
        }
    }

    /// Work on the draft: needs the page open, its frame and the picture.
    fn work<R>(&mut self, f: impl FnOnce(&mut Draft, i64, i64, &Frame) -> R) -> Option<R> {
        if !self.open {
            return None;
        }
        let fr = self.frame?;
        let (iw, ih) = self.picture?;
        let r = f(self.draft.as_mut()?, iw, ih, &fr);
        self.dirty = true;
        Some(r)
    }

    /// `LogoEditor.nudge`
    pub fn nudge(&mut self, dx: i32, dy: i32, repeating: bool) {
        self.work(|d, iw, ih, f| d.pad(dx.signum(), dy.signum(), repeating, iw, ih, f));
    }
    /// `LogoEditor.glide`
    pub fn glide(&mut self) {
        self.work(|d, iw, ih, f| d.glide(iw, ih, f));
    }
    /// `LogoEditor.stick`
    pub fn stick(&mut self, x: f64, y: f64) {
        self.work(|d, iw, ih, f| d.stick(x, y, iw, ih, f));
    }
    /// `LogoEditor.drag`
    pub fn drag(&mut self, dx: f64, dy: f64) {
        self.work(|d, iw, ih, f| d.shift(dx, dy, iw, ih, f));
    }
    /// `LogoEditor.grow`: true when the size changed
    pub fn grow(&mut self, by: f64) -> bool {
        self.work(|d, iw, ih, f| d.grow(by, iw, ih, f))
            .unwrap_or(false)
    }
    /// `LogoEditor.reset-place`
    pub fn reset_place(&mut self) {
        self.work(|d, _, _, _| d.reset());
    }
    /// `LogoEditor.toggle-all`
    pub fn toggle_all(&mut self) {
        self.work(|d, _, _, _| d.toggle());
    }

    /// What `save` writes, with the game it is for.
    pub fn save_plan(&self) -> Option<(String, SavePlan)> {
        if !self.open {
            return None;
        }
        Some((self.key.clone(), self.draft?.save_plan()))
    }

    /// The words after a save, from the places as they are now (`None`: the page was not open).
    pub fn saved_words(&self, now_own: Option<LogoBox>, now_all: LogoBox) -> Option<String> {
        let (was_own, was_all) = self.was?;
        Some(saved_words(
            !same(now_all, was_all),
            now_own.is_some(),
            was_own.is_some(),
            &self.name,
        ))
    }

    /// Did something change that a queued event did not already push? Asked once per change.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    /// What the page reads.
    pub fn view(&self) -> LogoView {
        let d = self.draft.unwrap_or_default();
        let p = d.now();
        let (lx, ly) = d.line();
        let (heading, note) = if self.draft.is_some() {
            draft_words(&d, &self.name)
        } else {
            Default::default()
        };
        LogoView {
            open: self.open,
            key: self.key.clone(),
            name: self.name.clone(),
            alone: self.alone,
            draft: LogoPlace {
                x: p.x as f32,
                y: p.y as f32,
                size: p.size as f32,
                set: p.pin == 0,
                own: d.own,
                pin: p.pin,
                ax: p.ax as f32,
                ay: p.ay as f32,
            },
            own: d.own,
            all: d.all,
            gliding: d.gliding(),
            line_x: lx as f32,
            line_y: ly as f32,
            heading,
            note,
            size_text: if self.draft.is_some() {
                size_text(&d, self.picture, self.frame.as_ref())
            } else {
                String::new()
            },
        }
    }
}

/// Push `LogoEditor` from the editor's state.
pub fn push_logo_editor(h: &mut ApiHost) {
    let v = h.logo_with(|w| w.view());
    // E3-5b.1: the push any host with this global makes (`page_family`)
    crate::page_family::push_logo_view(h, &v);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Frame {
        Frame {
            w: 1920.0,
            h: 1080.0,
            room: 1000.0,
            left: 100.0,
            low: 900.0,
            unit: 1.0,
            px: 1.0,
        }
    }

    fn usual() -> LogoBox {
        LogoBox {
            pin: 1,
            x: 0.5,
            y: 0.5,
            ax: 0.5,
            ay: 0.5,
            size: 1.0,
        }
    }

    #[test]
    fn the_page_reads_its_draft_and_says_whose_place_it_is() {
        let mut w = LogoWork::default();
        assert!(!w.view().open);
        w.open("g1", "Army", true, None, usual());
        let v = w.view();
        assert!(v.open && v.alone);
        assert_eq!((v.key.as_str(), v.name.as_str()), ("g1", "Army"));
        assert_eq!(v.heading, "Army");
        assert_eq!(v.note, "As in all games");
        // no frame and no picture yet: no size is said
        assert_eq!(v.size_text, "");
        w.set_frame(frame());
        w.set_picture(Some((800, 300)));
        assert!(w.view().size_text.ends_with(" %"));
        w.toggle_all();
        let v = w.view();
        assert!(v.all);
        assert_eq!(v.heading, "All games");
    }

    #[test]
    fn a_move_needs_the_frame_and_the_picture_and_the_page_open() {
        let mut w = LogoWork::default();
        w.open("g1", "Army", false, None, usual());
        w.nudge(1, 0, false);
        assert!(!w.grow(0.1), "no frame yet");
        w.set_frame(frame());
        w.set_picture(Some((800, 300)));
        w.nudge(1, 0, false);
        let moved = w.view().draft;
        assert!(moved.set, "a nudge frees the logo from the usual place");
        let _ = w.grow(0.1);
        w.end();
        let before = w.view().draft;
        w.nudge(-1, 0, false);
        assert_eq!(w.view().draft, before, "a closed page takes no moves");
        assert!(!w.view().open);
    }

    #[test]
    fn a_save_plan_and_its_words() {
        let mut w = LogoWork::default();
        let mine = LogoBox {
            pin: 0,
            x: 0.2,
            y: 0.3,
            ax: 0.5,
            ay: 0.5,
            size: 1.2,
        };
        w.open("g1", "Army", false, Some(mine), usual());
        let (key, plan) = w.save_plan().expect("a plan");
        assert_eq!(key, "g1");
        assert!(plan.own.is_some());
        assert_eq!(
            w.saved_words(Some(mine), usual()).as_deref(),
            Some("Logo position of Army saved")
        );
        let other = LogoBox {
            size: 1.5,
            ..usual()
        };
        assert_eq!(
            w.saved_words(Some(mine), other).as_deref(),
            Some("Logo position saved for all games")
        );
        w.end();
        assert!(w.save_plan().is_none());
        assert!(w.take_dirty());
        assert!(!w.take_dirty());
    }
}
