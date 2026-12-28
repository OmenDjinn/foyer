//! The three columns: the spine (196), the page (624 and up) and the terminal (420, down to 300). On a narrow window
//! the terminal folds away and can be laid over the page. SPDX-License-Identifier: GPL-3.0-only

use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use gtk4::{glib, gsk};
use std::cell::{Cell, RefCell};

const SPINE: f64 = 196.0;
const PAGE: f64 = 624.0;
const PAGE_LEAST: f64 = 440.0;
const TERMINAL: f64 = 420.0;
const TERMINAL_LEAST: f64 = 300.0;

/// Where each column goes for a width: the spine's width, the page's, the terminal's, and whether it is folded.
pub fn split(width: i32, text: f64) -> (i32, i32, i32, bool) {
    let text = text.max(1.0);
    let w = f64::from(width);
    let spine = (SPINE * text).round().min(w * 0.3);
    let terminal = (w - spine - PAGE * text).clamp(TERMINAL_LEAST, TERMINAL);
    if w - spine - terminal < PAGE_LEAST * text {
        let over = (TERMINAL * 0.9).min(w - spine);
        (spine as i32, (w - spine) as i32, over as i32, true)
    } else {
        let page = w - spine - terminal;
        (spine as i32, page as i32, terminal as i32, false)
    }
}

mod imp {
    use super::*;

    type Heard = Box<dyn Fn(bool)>;

    #[derive(Default)]
    pub struct Columns {
        pub text: Cell<f64>,
        /// The folded terminal is laid over the page.
        pub open: Cell<bool>,
        pub folded: Cell<Option<bool>>,
        pub heard: RefCell<Option<Heard>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Columns {
        const NAME: &'static str = "FoyerSetupColumns";
        type Type = super::Columns;
        type ParentType = gtk4::LayoutManager;
    }

    impl ObjectImpl for Columns {}

    impl LayoutManagerImpl for Columns {
        fn measure(
            &self,
            widget: &gtk4::Widget,
            orientation: gtk4::Orientation,
            _for_size: i32,
        ) -> (i32, i32, i32, i32) {
            let mut child = widget.first_child();
            while let Some(c) = child {
                c.measure(orientation, -1);
                child = c.next_sibling();
            }
            match orientation {
                gtk4::Orientation::Horizontal => (720, 1240, -1, -1),
                _ => (420, 760, -1, -1),
            }
        }

        fn allocate(&self, widget: &gtk4::Widget, width: i32, height: i32, _baseline: i32) {
            let (Some(spine), Some(terminal)) = (widget.first_child(), widget.last_child()) else {
                return;
            };
            let Some(page) = spine.next_sibling() else {
                return;
            };
            let (spine_w, page_w, terminal_w, folded) = split(width, self.text.get());
            let place = |child: &gtk4::Widget, x: i32, w: i32| {
                child.measure(gtk4::Orientation::Horizontal, -1);
                child.measure(gtk4::Orientation::Vertical, w);
                let move_right =
                    gsk::Transform::new().translate(&gtk4::graphene::Point::new(x as f32, 0.0));
                child.allocate(w, height, -1, Some(move_right));
            };
            place(&spine, 0, spine_w);
            place(&page, spine_w, page_w);
            let shown = !folded || self.open.get();
            terminal.set_child_visible(shown);
            if shown {
                place(&terminal, width - terminal_w, terminal_w);
            }
            if self.folded.replace(Some(folded)) != Some(folded) {
                let layout = self.obj().clone();
                glib::idle_add_local_once(move || {
                    if let Some(heard) = layout.imp().heard.borrow().as_ref() {
                        heard(folded);
                    }
                });
            }
        }
    }
}

glib::wrapper! {
    pub struct Columns(ObjectSubclass<imp::Columns>) @extends gtk4::LayoutManager;
}

impl Columns {
    /// `heard` is told whenever the terminal folds away or comes back.
    pub fn new(heard: impl Fn(bool) + 'static) -> Columns {
        let columns: Columns = glib::Object::new();
        columns.imp().text.set(1.0);
        columns.imp().heard.replace(Some(Box::new(heard)));
        columns
    }

    pub fn set_text_scale(&self, text: f64) {
        self.imp().text.set(text);
        self.layout_changed();
    }

    pub fn folded(&self) -> bool {
        self.imp().folded.get() == Some(true)
    }

    pub fn open(&self) -> bool {
        self.imp().open.get()
    }

    pub fn set_open(&self, open: bool) {
        self.imp().open.set(open);
        self.layout_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn the_mockups_columns_and_narrower_windows() {
        assert_eq!(split(1240, 1.0), (196, 624, 420, false));
        assert_eq!(split(1600, 1.0), (196, 984, 420, false));
        assert_eq!(split(1000, 1.0), (196, 504, 300, false));
        assert!(split(900, 1.0).3);
        assert!(split(1000, 1.5).3);
    }
}
