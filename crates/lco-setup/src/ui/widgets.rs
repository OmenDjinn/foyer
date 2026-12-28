//! The few plain widgets everything is made of. SPDX-License-Identifier: GPL-3.0-only

use gtk4::prelude::*;

/// Left-aligned text that wraps.
pub fn label(text: &str, classes: &[&str]) -> gtk4::Label {
    let l = gtk4::Label::builder()
        .label(text)
        .xalign(0.0)
        .wrap(true)
        .build();
    for c in classes {
        l.add_css_class(c);
    }
    l
}

pub fn button(text: &str, classes: &[&str]) -> gtk4::Button {
    let b = gtk4::Button::with_label(text);
    for c in classes {
        b.add_css_class(c);
    }
    b
}

pub fn row(spacing: i32, classes: &[&str]) -> gtk4::Box {
    boxed(gtk4::Orientation::Horizontal, spacing, classes)
}

pub fn column(spacing: i32, classes: &[&str]) -> gtk4::Box {
    boxed(gtk4::Orientation::Vertical, spacing, classes)
}

fn boxed(orientation: gtk4::Orientation, spacing: i32, classes: &[&str]) -> gtk4::Box {
    let b = gtk4::Box::new(orientation, spacing);
    for c in classes {
        b.add_css_class(c);
    }
    b
}

pub fn clear(b: &gtk4::Box) {
    while let Some(child) = b.first_child() {
        b.remove(&child);
    }
}

/// Every widget below `root`, itself included.
pub fn walk(root: &gtk4::Widget, each: &mut dyn FnMut(&gtk4::Widget)) {
    each(root);
    let mut next = root.first_child();
    while let Some(child) = next {
        walk(&child, each);
        next = child.next_sibling();
    }
}

/// The nearest name starting with `k:` at or above `widget`: how a control is found again.
pub fn key_of(widget: &gtk4::Widget) -> Option<String> {
    let mut at = Some(widget.clone());
    while let Some(w) = at {
        let name = w.widget_name();
        if name.starts_with("k:") {
            return Some(name.to_string());
        }
        at = w.parent();
    }
    None
}
