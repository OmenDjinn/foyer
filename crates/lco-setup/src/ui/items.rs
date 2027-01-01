//! One widget per [`Item`] of a page. SPDX-License-Identifier: GPL-3.0-only

use super::icons::{Glyph, icon, pill, state_name};
use super::widgets::{button, column, label, row};
use gtk4::prelude::*;
use lco_setup::model::*;
use std::rc::Rc;

type Act = Rc<dyn Fn(Action)>;

pub fn build(item: &Item, act: &Act) -> gtk4::Widget {
    match item {
        Item::Row(r) => requirement(r, act),
        Item::Switch(s) => switch(s, act),
        Item::Pick(p) => pick(p, act),
        Item::Card(head, names) => card(head, names),
    }
}

fn state_class(state: State) -> &'static str {
    match state {
        State::Ready => "ready",
        State::Missing => "missing",
        State::Running => "running",
        State::Waiting => "waiting",
        State::Hand => "hand",
        State::Optional => "optional",
        State::Unavailable => "unavailable",
    }
}

fn state_icon(state: State, size: i32) -> gtk4::DrawingArea {
    let area = icon(Glyph::of(state), size, Some(state_name(state)));
    area.add_css_class("state-icon");
    area
}

/// A button whose focus name is `what:id`, so the focus finds it again after a redraw.
fn action_button(
    text: &str,
    classes: &[&str],
    key: &str,
    about: &str,
    action: Action,
    act: &Act,
) -> gtk4::Button {
    let b = button(text, classes);
    b.set_widget_name(&format!("k:{key}"));
    if !about.is_empty() {
        b.update_property(&[gtk4::accessible::Property::Description(about)]);
    }
    let act = act.clone();
    b.connect_clicked(move |_| act(action.clone()));
    b
}

fn requirement(r: &RowView, act: &Act) -> gtk4::Widget {
    let grid = gtk4::Grid::builder().column_spacing(12).build();
    grid.add_css_class("row");
    grid.add_css_class(state_class(r.state));

    let mark = state_icon(r.state, 19);
    mark.set_valign(gtk4::Align::Center);
    grid.attach(&mark, 0, 0, 1, 1);

    let texts = column(0, &[]);
    texts.set_hexpand(true);
    texts.set_valign(gtk4::Align::Center);
    texts.append(&label(&r.name, &["name"]));
    if !r.why.is_empty() {
        texts.append(&label(&r.why, &["why"]));
    }
    grid.attach(&texts, 1, 0, 1, 1);

    let word = label(&r.word, &["state"]);
    word.set_xalign(1.0);
    word.set_wrap(false);
    word.set_valign(gtk4::Align::Center);
    grid.attach(&word, 2, 0, 1, 1);

    if let Some(command) = &r.command {
        grid.attach(&command_line(r, command, act), 1, 1, 2, 1);
    } else if !r.buttons.is_empty() {
        let buttons = column(6, &[]);
        buttons.set_valign(gtk4::Align::Center);
        for (i, b) in r.buttons.iter().enumerate() {
            let key = format!("button{i}:{}", r.id);
            let w = action_button(&b.label, &[], &key, &r.name, b.action.clone(), act);
            w.set_width_request(104);
            buttons.append(&w);
        }
        grid.attach(&buttons, 3, 0, 1, 1);
    }
    grid.upcast()
}

/// The exact command with what can be done with it. A long one gets the whole width, its buttons below.
fn command_line(r: &RowView, command: &str, act: &Act) -> gtk4::Box {
    let long = command.chars().count() > 34;
    let outer = if long {
        column(6, &["cmd"])
    } else {
        row(6, &["cmd"])
    };
    let code = label(command, &["code"]);
    code.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
    code.set_natural_wrap_mode(gtk4::NaturalWrapMode::Word);
    code.set_hexpand(true);
    code.set_valign(gtk4::Align::Center);
    outer.append(&code);
    let buttons = if long {
        let line = row(6, &[]);
        outer.append(&line);
        line
    } else {
        outer.clone()
    };
    let running = r.state == State::Running;
    let id = &r.id;
    let add = |text: &str, key: &str, action: Action| {
        let w = action_button(text, &[], &format!("{key}:{id}"), &r.name, action, act);
        w.set_valign(gtk4::Align::Center);
        buttons.append(&w);
    };
    if !running && !r.copy_only {
        add("Run", "run", Action::Run(id.clone()));
    }
    if !r.no_copy {
        add("Copy", "copy", Action::Copy(id.clone()));
    }
    for (i, b) in r.buttons.iter().enumerate() {
        add(&b.label, &format!("button{i}"), b.action.clone());
    }
    outer
}

fn set_line(name: &str, why: &str) -> gtk4::Box {
    let line = row(20, &["set"]);
    let texts = column(0, &[]);
    texts.set_hexpand(true);
    texts.set_valign(gtk4::Align::Center);
    texts.append(&label(name, &["name"]));
    if !why.is_empty() {
        texts.append(&label(why, &["why"]));
    }
    line.append(&texts);
    line
}

fn switch(s: &SwitchView, act: &Act) -> gtk4::Widget {
    let line = set_line(&s.name, &s.why);
    let b = gtk4::Button::builder()
        .accessible_role(gtk4::AccessibleRole::Switch)
        .valign(gtk4::Align::Center)
        .build();
    b.add_css_class("sw");
    if s.on {
        b.add_css_class("on");
    }
    let inside = row(9, &[]);
    inside.set_halign(gtk4::Align::End);
    let word = label(if s.on { "On" } else { "Off" }, &[]);
    word.set_wrap(false);
    inside.append(&word);
    inside.append(&pill(s.on));
    b.set_child(Some(&inside));
    b.set_width_request(76);
    b.set_widget_name(&format!("k:switch:{}", s.id));
    b.update_property(&[
        gtk4::accessible::Property::Label(&s.name),
        gtk4::accessible::Property::Description(&s.why),
    ]);
    b.update_state(&[gtk4::accessible::State::Checked(checked(s.on))]);
    let (act, id, on) = (act.clone(), s.id.clone(), s.on);
    b.connect_clicked(move |_| act(Action::Switch(id.clone(), !on)));
    line.append(&b);
    line.upcast()
}

fn checked(on: bool) -> gtk4::AccessibleTristate {
    if on {
        gtk4::AccessibleTristate::True
    } else {
        gtk4::AccessibleTristate::False
    }
}

fn pick(p: &PickView, act: &Act) -> gtk4::Widget {
    let line = set_line(&p.name, &p.why);
    let seg = row(0, &["seg"]);
    seg.set_valign(gtk4::Align::Center);
    let count = p.options.len();
    for (i, option) in p.options.iter().enumerate() {
        let b = gtk4::Button::builder()
            .label(&option.1)
            .accessible_role(gtk4::AccessibleRole::Radio)
            .build();
        if i == 0 {
            b.add_css_class("first");
        }
        if i + 1 == count {
            b.add_css_class("last");
        }
        if i == p.picked {
            b.add_css_class("checked");
        }
        b.set_widget_name(&format!("k:pick{i}:{}", p.id));
        b.update_property(&[gtk4::accessible::Property::Description(&p.name)]);
        b.update_state(&[gtk4::accessible::State::Checked(checked(i == p.picked))]);
        let (act, id) = (act.clone(), p.id.clone());
        b.connect_clicked(move |_| act(Action::Pick(id.clone(), i)));
        seg.append(&b);
    }
    line.append(&seg);
    line.upcast()
}

fn card(head: &str, names: &[String]) -> gtk4::Widget {
    let all = column(6, &["card"]);
    all.append(&label(head, &["name"]));
    // as many beside each other as there is room for
    let list = gtk4::FlowBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .homogeneous(true)
        .column_spacing(12)
        .row_spacing(4)
        .min_children_per_line(2)
        .max_children_per_line(5)
        .focusable(false)
        .can_target(false)
        .build();
    for name in names {
        let line = row(7, &[]);
        line.append(&icon(Glyph::Tick, 12, None));
        let name = label(name, &[]);
        name.set_wrap(false);
        line.append(&name);
        let cell = gtk4::FlowBoxChild::builder()
            .child(&line)
            .focusable(false)
            .build();
        list.append(&cell);
    }
    all.append(&list);
    all.upcast()
}
