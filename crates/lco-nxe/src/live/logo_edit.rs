//! The logo editor's draft: where the logo lies while the page is open, what a key or a drag does to it, and the words the
//! page shows (1.21). The theme only draws it: `LogoEditor.draft` and the rest are put here, synchronously, by each callback,
//! so a stick or a held D-pad moves at the pace the theme calls (every frame), with no timer of the host's own.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::logo_draft::{Draft, Frame, Place};

impl Live {
    /// the size of the logo picture the page shows: read from `Scenery.logo` itself, as the theme read it
    fn logo_picture(&self) -> Option<(i64, i64)> {
        let Value::Image(img) = self.get("Scenery", "logo") else {
            return None;
        };
        let size = img.size();
        (size.width > 0).then(|| (i64::from(size.width), i64::from(size.height)))
    }

    /// The page opens for this game: the draft is read from the places. Before `LogoEditor.open` is put.
    pub(super) fn logo_draft_open(&self, id: i64) {
        let all = self.logo_all();
        let mine = self.logo_own(id);
        let m = mine.unwrap_or(all);
        let d = Draft::open(
            mine.is_some(),
            (m.x, m.y, m.size),
            Place {
                pin: all.pin as i32,
                x: all.x,
                y: all.y,
                ax: all.ax,
                ay: all.ay,
                size: all.size,
            },
        );
        self.logo_draft.set(Some(d));
        self.logo_draft_put(&d);
    }

    /// Everything the page reads of the draft. Called with the draft already stored back: nothing here may hold it.
    fn logo_draft_put(&self, d: &Draft) {
        let p = d.now();
        let place = with(
            &self.get("LogoEditor", "draft"),
            &[
                ("x", n(p.x)),
                ("y", n(p.y)),
                ("size", n(p.size)),
                ("set", b(p.pin == 0)),
                ("own", b(d.own)),
                ("pin", n(f64::from(p.pin))),
                ("ax", n(p.ax)),
                ("ay", n(p.ay)),
            ],
        );
        let (lx, ly) = d.line();
        let name = text(&self.get("LogoEditor", "name"));
        let (heading, note) = lco_core::logo_places::draft_words(d, &name);
        self.put("LogoEditor", "draft", place);
        self.put("LogoEditor", "own", b(d.own));
        self.put("LogoEditor", "all", b(d.all));
        self.put("LogoEditor", "gliding", b(d.gliding()));
        self.put("LogoEditor", "line-x", n(lx));
        self.put("LogoEditor", "line-y", n(ly));
        self.put("LogoEditor", "heading", s(&heading));
        self.put("LogoEditor", "note", s(&note));
        self.logo_size_put(d);
    }

    /// `LogoEditor.size-text`: the size as it is drawn (empty until the frame and the picture are known)
    fn logo_size_put(&self, d: &Draft) {
        let words = lco_core::logo_places::size_text(
            d,
            self.logo_picture(),
            self.logo_frame.get().as_ref(),
        );
        self.put("LogoEditor", "size-text", s(&words));
    }

    /// The new logo picture is on the page: its size changes what is drawn
    pub(super) fn logo_draft_again(&self) {
        if let Some(d) = self.logo_draft.get() {
            self.logo_size_put(&d);
        }
    }

    /// The page is gone: it fades out on the game's place and words, with nothing gliding (as the theme's draft did)
    pub(super) fn logo_draft_end(&self) {
        if let Some(mut d) = self.logo_draft.take() {
            d.close();
            self.logo_draft_put(&d);
        }
    }

    /// `LogoEditor.frame`
    pub(super) fn logo_frame_is(&self, f: &Value) {
        let g = |k: &str| num(&field(f, k));
        self.logo_frame.set(Some(Frame {
            w: g("w"),
            h: g("h"),
            room: g("room"),
            left: g("left"),
            low: g("low"),
            unit: g("unit"),
            px: g("px"),
        }));
        self.logo_draft_again();
    }

    /// Work on the draft: it is taken out of its cell, changed, stored back, and only then put (a put can run another handler).
    fn logo_work<R>(&self, f: impl FnOnce(&mut Draft, i64, i64, &Frame) -> R) -> Option<R> {
        let fr = self.logo_frame.get()?;
        let (iw, ih) = self.logo_picture()?;
        let mut d = self.logo_draft.take()?;
        let r = f(&mut d, iw, ih, &fr);
        self.logo_draft.set(Some(d));
        self.logo_draft_put(&d);
        Some(r)
    }

    pub(super) fn logo_nudge(&self, dx: i32, dy: i32, repeating: bool) {
        self.logo_work(|d, iw, ih, f| d.pad(dx.signum(), dy.signum(), repeating, iw, ih, f));
    }
    pub(super) fn logo_glide(&self) {
        self.logo_work(|d, iw, ih, f| d.glide(iw, ih, f));
    }
    pub(super) fn logo_stick(&self, x: f64, y: f64) {
        self.logo_work(|d, iw, ih, f| d.stick(x, y, iw, ih, f));
    }
    pub(super) fn logo_drag(&self, dx: f64, dy: f64) {
        self.logo_work(|d, iw, ih, f| d.shift(dx, dy, iw, ih, f));
    }
    /// true when the size changed
    pub(super) fn logo_grow(&self, by: f64) -> bool {
        self.logo_work(|d, iw, ih, f| d.grow(by, iw, ih, f))
            .unwrap_or(false)
    }
    pub(super) fn logo_reset_place(&self) {
        self.logo_work(|d, _, _, _| d.reset());
    }
    pub(super) fn logo_toggle_all(&self) {
        self.logo_work(|d, _, _, _| d.toggle());
    }

    /// `LogoEditor.save`: the places are written, then the page finishes as `finish("save")` does
    pub(super) fn logo_save(self: &Rc<Live>) {
        let Some(d) = self.logo_draft.get() else {
            return;
        };
        let key = text(&self.get("LogoEditor", "key"));
        let plan = d.save_plan();
        match plan.own {
            Some((x, y, size)) => self.logo_set_at(&key, 0, x, y, 0.5, 0.5, size),
            None => self.logo_reset(&key),
        }
        let a = plan.all;
        self.logo_set_at("", i64::from(a.pin), a.x, a.y, a.ax, a.ay, a.size);
        self.logo_finish("save");
    }
}
