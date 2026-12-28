//! The window: its title bar, the three columns, the terminal's side, the toast and the question before closing.
//! SPDX-License-Identifier: GPL-3.0-only

use super::columns::Columns;
use super::icons::{Glyph, icon};
use super::page::{Doc, Spine};
use super::widgets::{button, column, label, row};
use gtk4::prelude::*;
use gtk4::{gdk, glib};
use lco_setup::model::{Action, TerminalView};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

pub struct Window {
    pub window: gtk4::ApplicationWindow,
    pub spine: Rc<Spine>,
    pub doc: Rc<Doc>,
    pub columns: Columns,
    body: gtk4::Box,
    status: gtk4::Label,
    dot: gtk4::Box,
    foot: gtk4::Box,
    foot_head: gtk4::Label,
    foot_text: gtk4::Label,
    toggle: gtk4::Button,
    toast: gtk4::Label,
    toasts: Rc<Cell<u32>>,
    pub dialog: Rc<RefCell<Option<gtk4::Box>>>,
    overlay: gtk4::Overlay,
}

impl Window {
    pub fn new(
        app: &gtk4::Application,
        terminal: &gtk4::Widget,
        act: Rc<dyn Fn(Action)>,
    ) -> Window {
        let window = gtk4::ApplicationWindow::builder()
            .application(app)
            .title("Foyer Setup")
            .default_width(1240)
            .default_height(800)
            .build();
        window.add_css_class("foyer");

        let (bar, toggle) = title_bar(&window);
        window.set_titlebar(Some(&bar));

        let spine = Rc::new(Spine::new(act.clone()));
        let doc = Rc::new(Doc::new(act));

        let aside = column(0, &["aside"]);
        let head = row(10, &["thead"]);
        let title = label("Terminal", &["title"]);
        title.set_hexpand(true);
        head.append(&title);
        let status = label("", &["status"]);
        status.set_wrap(false);
        status.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        head.append(&status);
        let dot = column(0, &["dot"]);
        dot.set_size_request(8, 8);
        dot.set_valign(gtk4::Align::Center);
        head.append(&dot);
        aside.append(&head);
        let screen = column(0, &["screen"]);
        screen.set_vexpand(true);
        terminal.set_vexpand(true);
        terminal.set_hexpand(true);
        screen.append(terminal);
        aside.append(&screen);
        let foot = column(0, &["tfoot"]);
        let foot_head = label("", &["head"]);
        let foot_text = label("", &[]);
        foot.append(&foot_head);
        foot.append(&foot_text);
        aside.append(&foot);

        let weak = toggle.downgrade();
        let columns = Columns::new(move |folded| {
            if let Some(t) = weak.upgrade() {
                t.set_visible(folded);
            }
        });
        let body = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        body.append(&spine.root);
        body.append(&doc.root);
        body.append(&aside);
        body.set_layout_manager(Some(columns.clone()));
        body.set_overflow(gtk4::Overflow::Hidden);

        let overlay = gtk4::Overlay::new();
        overlay.set_child(Some(&body));
        let toast = label("", &["toast"]);
        toast.set_halign(gtk4::Align::Start);
        toast.set_valign(gtk4::Align::End);
        toast.set_margin_start(212);
        toast.set_margin_bottom(96);
        toast.set_max_width_chars(60);
        toast.set_visible(false);
        toast.set_can_target(false);
        overlay.add_overlay(&toast);
        window.set_child(Some(&overlay));

        let layout = columns.clone();
        toggle.connect_clicked(move |_| layout.set_open(!layout.open()));

        Window {
            window,
            spine,
            doc,
            columns,
            body,
            status,
            dot,
            foot,
            foot_head,
            foot_text,
            toggle,
            toast,
            toasts: Rc::default(),
            dialog: Rc::default(),
            overlay,
        }
    }

    pub fn show_terminal_words(&self, view: &TerminalView) {
        let set = |l: &gtk4::Label, text: &str| {
            if l.text() != text {
                l.set_text(text);
            }
        };
        set(&self.status, &view.status);
        if view.live {
            self.status.add_css_class("live");
        } else {
            self.status.remove_css_class("live");
        }
        self.dot.set_visible(view.live);
        set(&self.foot_head, &view.head);
        self.foot_head.set_visible(!view.head.is_empty());
        set(&self.foot_text, &view.text);
        self.foot_text.set_visible(!view.text.is_empty());
        if view.ask && !self.foot.has_css_class("ask") {
            self.foot.add_css_class("ask");
            self.reveal_terminal();
            self.foot.announce(
                &format!("{} {}", view.head, view.text),
                gtk4::AccessibleAnnouncementPriority::Medium,
            );
        } else if !view.ask {
            self.foot.remove_css_class("ask");
        }
    }

    /// Opens the terminal if it is folded away.
    pub fn reveal_terminal(&self) {
        if self.columns.folded() {
            self.columns.set_open(true);
        }
    }

    pub fn toggle_shown(&self) -> bool {
        self.toggle.is_visible()
    }

    pub fn toast(&self, text: &str) {
        self.toast.set_text(text);
        self.toast.set_visible(true);
        self.toast
            .announce(text, gtk4::AccessibleAnnouncementPriority::Medium);
        let number = self.toasts.get() + 1;
        self.toasts.set(number);
        let (toast, toasts) = (self.toast.clone(), self.toasts.clone());
        glib::timeout_add_local_once(Duration::from_millis(2200), move || {
            if toasts.get() == number {
                toast.set_visible(false);
            }
        });
    }

    /// The question before closing, inside the window.
    pub fn ask_to_close(&self, question: &str, close: Rc<dyn Fn()>) {
        if self.dialog.borrow().is_some() {
            return;
        }
        let before = gtk4::prelude::GtkWindowExt::focus(&self.window);
        let scrim = column(0, &["scrim"]);
        let ask = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(16)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .vexpand(true)
            .accessible_role(gtk4::AccessibleRole::AlertDialog)
            .build();
        ask.add_css_class("ask-box");
        ask.update_property(&[gtk4::accessible::Property::Label(question)]);
        let words = label(question, &[]);
        words.set_max_width_chars(46);
        ask.append(&words);
        let buttons = row(10, &[]);
        buttons.set_halign(gtk4::Align::End);
        let keep = button("Keep it open", &["tall"]);
        let leave = button("Close anyway", &["primary"]);
        buttons.append(&keep);
        buttons.append(&leave);
        ask.append(&buttons);
        scrim.append(&ask);
        self.overlay.add_overlay(&scrim);
        self.body.set_sensitive(false);
        *self.dialog.borrow_mut() = Some(scrim);

        let (dialog, overlay, body) =
            (self.dialog.clone(), self.overlay.clone(), self.body.clone());
        keep.connect_clicked(move |_| {
            if let Some(scrim) = dialog.borrow_mut().take() {
                overlay.remove_overlay(&scrim);
            }
            body.set_sensitive(true);
            if let Some(w) = &before {
                w.grab_focus();
            }
        });
        leave.connect_clicked(move |_| close());
        keep.grab_focus();
    }

    /// Esc in the question means "keep it open".
    pub fn keep_open(&self) -> bool {
        let scrim = self.dialog.borrow().clone();
        let Some(scrim) = scrim else {
            return false;
        };
        let mut keep = None;
        super::widgets::walk(scrim.upcast_ref(), &mut |w| {
            if keep.is_none() {
                keep = w.clone().downcast::<gtk4::Button>().ok();
            }
        });
        if let Some(b) = keep {
            b.emit_clicked();
        }
        true
    }
}

fn title_bar(window: &gtk4::ApplicationWindow) -> (gtk4::WindowHandle, gtk4::Button) {
    let bar = row(2, &["top"]);
    let bytes = glib::Bytes::from_static(include_bytes!("../../assets/icon.png"));
    if let Ok(texture) = gdk::Texture::from_bytes(&bytes) {
        let image = gtk4::Image::from_paintable(Some(&texture));
        image.set_pixel_size(20);
        image.set_margin_end(7);
        image.set_accessible_role(gtk4::AccessibleRole::Presentation);
        bar.append(&image);
    }
    let title = label("Foyer Setup", &["title"]);
    title.set_wrap(false);
    title.set_hexpand(true);
    bar.append(&title);

    let toggle = button("Terminal", &["toggle"]);
    toggle.set_visible(false);
    toggle.set_valign(gtk4::Align::Center);
    bar.append(&toggle);

    let add = |glyph: Glyph, name: &str, class: &str| {
        let b = gtk4::Button::new();
        b.add_css_class("win");
        if !class.is_empty() {
            b.add_css_class(class);
        }
        b.set_child(Some(&icon(glyph, 14, None)));
        b.set_size_request(32, 28);
        b.set_valign(gtk4::Align::Center);
        b.set_tooltip_text(Some(name));
        b.update_property(&[gtk4::accessible::Property::Label(name)]);
        // Window buttons stay out of the Tab order, as in every title bar.
        b.set_focus_on_click(false);
        b.set_focusable(false);
        bar.append(&b);
        b
    };
    let w = window.clone();
    add(Glyph::Minimise, "Minimise", "").connect_clicked(move |_| w.minimize());
    let w = window.clone();
    add(Glyph::Maximise, "Maximise", "").connect_clicked(move |_| {
        if w.is_maximized() {
            w.unmaximize();
        } else {
            w.maximize();
        }
    });
    let w = window.clone();
    add(Glyph::Close, "Close", "close").connect_clicked(move |_| w.close());

    let handle = gtk4::WindowHandle::new();
    handle.set_child(Some(&bar));
    (handle, toggle)
}
