//! The middle column (the page and its footer) and the spine at the left. A redraw keeps the scroll position, the
//! keyboard focus. SPDX-License-Identifier: GPL-3.0-only

use super::icons::{Glyph, icon};
use super::items::build;
use super::widgets::{button, clear, column, key_of, label, row, walk};
use gtk4::glib;
use gtk4::prelude::*;
use lco_setup::model::*;
use std::cell::RefCell;
use std::rc::Rc;

pub struct Doc {
    pub root: gtk4::Box,
    pub scroll: gtk4::ScrolledWindow,
    body: gtk4::Box,
    foot: gtk4::Box,
    shown: RefCell<Option<PageView>>,
    /// A focused thing that was switched off, to go back to when it returns.
    lost: RefCell<Option<String>>,
    act: Rc<dyn Fn(Action)>,
}

impl Doc {
    pub fn new(act: Rc<dyn Fn(Action)>) -> Doc {
        let root = column(0, &["section"]);
        let body = column(0, &["doc"]);
        let scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .overlay_scrolling(false)
            .vexpand(true)
            .hexpand(true)
            .child(&body)
            .build();
        root.append(&scroll);
        let foot = row(10, &["foot"]);
        root.append(&foot);
        Doc {
            root,
            scroll,
            body,
            foot,
            shown: RefCell::new(None),
            lost: RefCell::default(),
            act,
        }
    }

    pub fn show(&self, view: &PageView) {
        if self.shown.borrow().as_ref() == Some(view) {
            return;
        }
        self.draw(view);
    }

    /// Draws `view` again even if it has not changed.
    pub fn draw(&self, view: &PageView) {
        let same_page = self
            .shown
            .borrow()
            .as_ref()
            .is_some_and(|v| v.id == view.id);
        let window = self.root.root().and_downcast::<gtk4::Window>();
        let anywhere = window.as_ref().and_then(gtk4::prelude::GtkWindowExt::focus);
        let idle = anywhere.is_none();
        let focused = anywhere.filter(|f| f.is_ancestor(&self.root));
        let lost = self.lost.borrow_mut().take().filter(|_| idle);
        let kept = focused.as_ref().and_then(key_of).or(lost);
        let at = self.scroll.vadjustment().value();
        // The focus must not jump to a neighbour while its widget is away.
        if kept.is_some()
            && let Some(w) = &window
        {
            gtk4::prelude::GtkWindowExt::set_focus(w, None::<&gtk4::Widget>);
        }

        self.draw_body(view);
        self.draw_foot(&view.footer);
        *self.shown.borrow_mut() = Some(view.clone());

        let adjustment = self.scroll.vadjustment();
        if same_page {
            if let Some(key) = kept
                && !restore_focus(self.root.upcast_ref(), &key)
            {
                *self.lost.borrow_mut() = Some(key);
            }
            // Again after the new content has its height.
            adjustment.set_value(at);
            glib::idle_add_local_once(move || adjustment.set_value(at));
        } else {
            adjustment.set_value(0.0);
            if kept.is_some()
                && let Some(primary) = self.foot.last_child().and_then(|e| e.last_child())
            {
                primary.grab_focus();
            }
        }
    }

    fn draw_body(&self, view: &PageView) {
        clear(&self.body);
        if let Some(welcome) = &view.welcome {
            let bar = row(14, &["welcome"]);
            let words = column(0, &[]);
            words.set_hexpand(true);
            words.append(&label(&welcome.hello, &["hello"]));
            if let Some(more) = &welcome.more {
                words.append(&label(more, &["more"]));
            }
            bar.append(&words);
            let out = button(&welcome.out.label, &["plain"]);
            out.set_widget_name("k:welcome:");
            out.set_valign(gtk4::Align::Center);
            let act = self.act.clone();
            let action = welcome.out.action.clone();
            out.connect_clicked(move |_| act(action.clone()));
            bar.append(&out);
            self.body.append(&bar);
        }

        let head = column(0, &[]);
        head.append(&label(&view.kicker, &["kicker"]));
        let title = gtk4::Label::builder()
            .label(&view.title)
            .xalign(0.0)
            .wrap(true)
            .accessible_role(gtk4::AccessibleRole::Heading)
            .build();
        title.add_css_class("h1");
        head.append(&title);
        head.append(&label(&view.lead, &["lead"]));
        self.body.append(&head);

        if !view.notes.is_empty() {
            let grid = gtk4::Grid::builder()
                .column_spacing(12)
                .row_spacing(8)
                .build();
            grid.add_css_class("notes");
            for (i, (what, text)) in view.notes.iter().enumerate() {
                let dt = label(what, &["dt"]);
                dt.set_width_request(112);
                dt.set_valign(gtk4::Align::Start);
                let dd = label(text, &["dd"]);
                dd.set_hexpand(true);
                grid.attach(&dt, 0, i as i32, 1, 1);
                grid.attach(&dd, 1, i as i32, 1, 1);
            }
            self.body.append(&grid);
        }

        for block in &view.blocks {
            if let Some(heading) = &block.heading {
                let h = gtk4::Label::builder()
                    .label(heading)
                    .xalign(0.0)
                    .accessible_role(gtk4::AccessibleRole::Heading)
                    .build();
                h.add_css_class("h2");
                self.body.append(&h);
            }
            for item in &block.items {
                self.body.append(&build(item, &self.act));
            }
        }
    }

    fn draw_foot(&self, footer: &Footer) {
        clear(&self.foot);
        let add = |text: &str, classes: &[&str], key: &str, action: Action| {
            let b = button(text, classes);
            b.set_widget_name(&format!("k:foot:{key}"));
            b.set_valign(gtk4::Align::Center);
            let act = self.act.clone();
            b.connect_clicked(move |_| act(action.clone()));
            b
        };
        if footer.back {
            let back = add("Back", &["plain", "tall", "back"], "back", Action::Back);
            self.foot.append(&back);
        }
        if let Some(c) = &footer.commands {
            let link = add(&c.label, &["link"], "commands", c.action.clone());
            self.foot.append(&link);
        }
        let note = label(&footer.note, &["note"]);
        note.set_hexpand(true);
        note.set_xalign(1.0);
        note.set_valign(gtk4::Align::Center);
        note.set_max_width_chars(40);
        self.foot.append(&note);
        let end = row(10, &[]);
        if let Some(o) = &footer.other {
            end.append(&add(
                &o.label,
                &["plain", "tall"],
                "other",
                o.action.clone(),
            ));
        }
        let primary = add(
            &footer.primary.label,
            &["primary"],
            "primary",
            footer.primary.action.clone(),
        );
        primary.set_sensitive(footer.primary_enabled);
        end.append(&primary);
        self.foot.append(&end);
    }
}

/// The control with this name again, or else another one for the same thing.
fn restore_focus(root: &gtk4::Widget, key: &str) -> bool {
    let about = key.splitn(3, ':').nth(2).unwrap_or("");
    let mut exact = None;
    let mut near = None;
    walk(root, &mut |w| {
        let name = w.widget_name();
        if name == key {
            exact = Some(w.clone());
        } else if near.is_none()
            && !about.is_empty()
            && name.starts_with("k:")
            && name.splitn(3, ':').nth(2) == Some(about)
        {
            near = Some(w.clone());
        }
    });
    let Some(found) = exact
        .filter(gtk4::prelude::WidgetExt::is_sensitive)
        .or(near)
    else {
        return false;
    };
    found.grab_focus();
    true
}

pub struct Spine {
    pub root: gtk4::ScrolledWindow,
    list: gtk4::Box,
    lines: gtk4::DrawingArea,
    shown: RefCell<Vec<SpineEntry>>,
    act: Rc<dyn Fn(Action)>,
}

impl Spine {
    pub fn new(act: Rc<dyn Fn(Action)>) -> Spine {
        let list = column(0, &[]);
        list.set_valign(gtk4::Align::Start);
        // The short lines between the marks, drawn over the buttons.
        let lines = gtk4::DrawingArea::builder()
            .can_target(false)
            .accessible_role(gtk4::AccessibleRole::Presentation)
            .build();
        let over = gtk4::Overlay::new();
        over.set_child(Some(&list));
        over.add_overlay(&lines);
        over.set_valign(gtk4::Align::Start);
        let holder = column(0, &["spine"]);
        holder.append(&over);
        let root = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .child(&holder)
            .build();
        root.add_css_class("nav");
        root.update_property(&[gtk4::accessible::Property::Label("Pages")]);
        let marks = list.clone();
        lines.set_draw_func(move |area, cr, _, _| {
            cr.set_source_rgb(0.278, 0.298, 0.322);
            let mut next = marks.first_child();
            while let Some(button) = next {
                next = button.next_sibling();
                if next.is_none() {
                    break;
                }
                if let Some(at) = button.compute_bounds(area) {
                    cr.rectangle(21.0, f64::from(at.y() + at.height()) - 8.0, 1.0, 16.0);
                    let _ = cr.fill();
                }
            }
        });
        Spine {
            root,
            list,
            lines,
            shown: RefCell::default(),
            act,
        }
    }

    pub fn show(&self, entries: &[SpineEntry]) {
        if *self.shown.borrow() == entries {
            return;
        }
        let window = self.list.root().and_downcast::<gtk4::Window>();
        let kept = window
            .as_ref()
            .and_then(gtk4::prelude::GtkWindowExt::focus)
            .filter(|f| f.is_ancestor(&self.list))
            .and_then(|f| key_of(&f));
        clear(&self.list);
        for entry in entries {
            self.list.append(&self.entry(entry));
        }
        if let Some(key) = kept {
            restore_focus(self.list.upcast_ref(), &key);
        }
        self.lines.queue_draw();
        *self.shown.borrow_mut() = entries.to_vec();
    }

    fn entry(&self, e: &SpineEntry) -> gtk4::Button {
        let b = gtk4::Button::new();
        b.add_css_class("page");
        let inside = row(10, &[]);
        let number = e.page.number().to_string();
        let mark: gtk4::Widget = if e.current {
            label(&number, &["mk", "now"]).upcast()
        } else if e.done {
            let ring = column(0, &["mk", "done"]);
            let tick = icon(Glyph::Tick, 12, None);
            tick.set_vexpand(true);
            tick.set_hexpand(true);
            ring.append(&tick);
            ring.upcast()
        } else {
            label(&number, &["mk"]).upcast()
        };
        if let Some(l) = mark.downcast_ref::<gtk4::Label>() {
            l.set_xalign(0.5);
            l.set_wrap(false);
        }
        mark.set_size_request(24, 24);
        mark.set_valign(gtk4::Align::Center);
        mark.set_halign(gtk4::Align::Center);
        // The tick fills its ring; that must not widen the column.
        mark.set_hexpand(false);
        inside.append(&mark);
        let words = column(0, &["lbl"]);
        words.set_valign(gtk4::Align::Center);
        words.set_hexpand(true);
        let name = label(e.page.name(), &[]);
        name.set_hexpand(true);
        words.append(&name);
        inside.append(&words);
        b.set_child(Some(&inside));
        b.set_widget_name(&format!("k:go:{}", e.page.number()));
        let mut said = format!("Page {number}, {}", e.page.name());
        if e.done {
            said.push_str(", done");
        }
        if e.current {
            b.add_css_class("current");
            said.push_str(", current page");
        }
        b.update_property(&[gtk4::accessible::Property::Label(&said)]);
        let (act, page) = (self.act.clone(), e.page);
        b.connect_clicked(move |_| act(Action::Go(page)));
        b
    }
}
