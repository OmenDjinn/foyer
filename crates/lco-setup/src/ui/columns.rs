//! The columns: the spine (174), the page, and the terminal (420, down to 300) while it is shown. On a narrow window the terminal
//! goes under the page. SPDX-License-Identifier: GPL-3.0-only

use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use gtk4::{glib, gsk};
use std::cell::Cell;

const SPINE: f64 = 174.0;
const PAGE: f64 = 600.0;
const PAGE_LEAST: f64 = 440.0;
const TERMINAL: f64 = 420.0;
const TERMINAL_LEAST: f64 = 300.0;

/// Where the terminal stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Place {
    #[default]
    Away,
    Beside,
    Under,
}

/// Where each column goes for a width: the spine's width, the page's, the terminal's, and where the terminal stands. One that is away
/// has the width it will have, so that what it says meanwhile is not broken anew when it comes.
pub fn split(width: i32, text: f64, shown: bool) -> (i32, i32, i32, Place) {
    let text = text.max(1.0);
    let w = f64::from(width);
    let spine = (SPINE * text).round().min(w * 0.3);
    let rest = w - spine;
    let terminal = (rest - PAGE * text).clamp(TERMINAL_LEAST, TERMINAL);
    let under = rest - terminal < PAGE_LEAST * text;
    let (page, terminal, place) = match (shown, under) {
        (true, true) => (rest, rest, Place::Under),
        (true, false) => (rest - terminal, terminal, Place::Beside),
        (false, true) => (rest, rest, Place::Away),
        (false, false) => (rest, terminal, Place::Away),
    };
    (spine as i32, page as i32, terminal as i32, place)
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Columns {
        pub text: Cell<f64>,
        /// There is something to see or to do in the terminal.
        pub shown: Cell<bool>,
        pub place: Cell<Place>,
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
                gtk4::Orientation::Horizontal => (720, 1100, -1, -1),
                _ => (420, 730, -1, -1),
            }
        }

        fn allocate(&self, widget: &gtk4::Widget, width: i32, height: i32, _baseline: i32) {
            let (Some(spine), Some(terminal)) = (widget.first_child(), widget.last_child()) else {
                return;
            };
            let Some(page) = spine.next_sibling() else {
                return;
            };
            let (spine_w, page_w, terminal_w, place) =
                split(width, self.text.get(), self.shown.get());
            self.place.set(place);
            let put = |child: &gtk4::Widget, (x, y): (i32, i32), (w, h): (i32, i32)| {
                child.measure(gtk4::Orientation::Horizontal, -1);
                child.measure(gtk4::Orientation::Vertical, w);
                let at = gtk4::graphene::Point::new(x as f32, y as f32);
                child.allocate(w, h, -1, Some(gsk::Transform::new().translate(&at)));
            };
            let upper = match place {
                Place::Under => height * 11 / 20,
                _ => height,
            };
            put(&spine, (0, 0), (spine_w, height));
            put(&page, (spine_w, 0), (page_w, upper));
            terminal.set_child_visible(place != Place::Away);
            match place {
                Place::Away => put(&terminal, (width, 0), (terminal_w, height)),
                Place::Beside => put(&terminal, (spine_w + page_w, 0), (terminal_w, height)),
                Place::Under => put(&terminal, (spine_w, upper), (terminal_w, height - upper)),
            }
        }
    }
}

glib::wrapper! {
    pub struct Columns(ObjectSubclass<imp::Columns>) @extends gtk4::LayoutManager;
}

impl Default for Columns {
    fn default() -> Columns {
        let columns: Columns = glib::Object::new();
        columns.imp().text.set(1.0);
        columns
    }
}

impl Columns {
    pub fn set_text_scale(&self, text: f64) {
        self.imp().text.set(text);
        self.layout_changed();
    }

    /// Where the terminal stands now.
    pub fn place(&self) -> Place {
        self.imp().place.get()
    }

    pub fn show_terminal(&self, shown: bool) {
        if self.imp().shown.replace(shown) != shown {
            self.layout_changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Place, split};

    #[test]
    fn the_mockups_columns_and_narrower_windows() {
        assert_eq!(split(1100, 1.0, false), (174, 926, 326, Place::Away));
        assert_eq!(split(1100, 1.0, true), (174, 600, 326, Place::Beside));
        assert_eq!(split(1600, 1.0, true), (174, 1006, 420, Place::Beside));
        assert_eq!(split(900, 1.0, true), (174, 726, 726, Place::Under));
        assert_eq!(split(1000, 1.5, true).3, Place::Under);
    }
}
