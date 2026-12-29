//! One widget per [`Item`] of a page, as mockup B draws it. SPDX-License-Identifier: GPL-3.0-only

use super::icons::{Glyph, icon, pill, state_name};
use super::widgets::{button, column, label, row};
use gtk4::prelude::*;
use lco_setup::model::*;
use std::collections::HashMap;
use std::rc::Rc;

/// What the items need from the page around them.
pub struct Ctx<'a> {
    pub act: Rc<dyn Fn(Action)>,
    /// Fields live as long as their page, so what is typed in one survives every redraw.
    pub fields: &'a mut HashMap<String, gtk4::Entry>,
}

pub fn build(item: &Item, ctx: &mut Ctx) -> gtk4::Widget {
    match item {
        Item::Row(r) => requirement(r, ctx),
        Item::Switch(s) => switch(s, ctx),
        Item::Pick(p) => pick(p, ctx),
        Item::Cards(p) => cards(p, ctx),
        Item::OverlayPicture => overlay_picture(),
        Item::PadTest(t) => pad_test(t, ctx),
        Item::Fold(f) => fold(f, ctx),
        Item::Text(t) => label(t, &["text"]).upcast(),
        Item::Names(n) => names(n),
    }
}

fn state_class(state: State) -> &'static str {
    match state {
        State::Ready => "ready",
        State::Missing => "missing",
        State::Running => "running",
        State::Waiting => "waiting",
        State::Hand => "hand",
        State::Skipped => "skipped",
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
    ctx: &Ctx,
) -> gtk4::Button {
    let b = button(text, classes);
    b.set_widget_name(&format!("k:{key}"));
    if !about.is_empty() {
        b.update_property(&[gtk4::accessible::Property::Description(about)]);
    }
    let act = ctx.act.clone();
    b.connect_clicked(move |_| act(action.clone()));
    b
}

fn requirement(r: &RowView, ctx: &mut Ctx) -> gtk4::Widget {
    let side = !r.buttons.is_empty() && r.command.is_none() && r.fields.is_empty();
    let grid = gtk4::Grid::builder()
        .column_spacing(if side { 10 } else { 12 })
        .build();
    grid.add_css_class("row");
    grid.add_css_class(state_class(r.state));

    // A row with no name is only the command of the entry it sits in.
    let named = !r.name.is_empty();
    if named {
        let mark = state_icon(r.state, 18);
        mark.set_valign(if side {
            gtk4::Align::Center
        } else {
            gtk4::Align::Start
        });
        mark.set_margin_top(if side { 0 } else { 2 });
        grid.attach(&mark, 0, 0, 1, if side { 2 } else { 1 });
    }

    let name = label(&r.name, &["name"]);
    name.set_hexpand(true);
    let why = label(&r.why, &["why"]);
    why.set_hexpand(true);
    let word = label(&r.word, &["state"]);
    word.set_xalign(1.0);
    word.set_wrap(false);
    word.set_valign(if side {
        gtk4::Align::Center
    } else {
        gtk4::Align::Start
    });

    if r.one_line {
        let line = row(12, &[]);
        name.set_hexpand(false);
        name.set_wrap(false);
        name.set_valign(gtk4::Align::Baseline);
        why.set_valign(gtk4::Align::Baseline);
        why.add_css_class("inline");
        line.set_hexpand(true);
        line.append(&name);
        line.append(&why);
        grid.attach(&line, 1, 0, 1, 1);
        grid.attach(&word, 2, 0, 1, 1);
    } else if side {
        let texts = column(0, &[]);
        texts.set_hexpand(true);
        texts.set_valign(gtk4::Align::Center);
        texts.append(&name);
        if !r.why.is_empty() {
            texts.append(&why);
        }
        grid.attach(&texts, 1, 0, 1, 2);
        word.set_width_request(56);
        grid.attach(&word, 2, 0, 1, 2);
        let buttons = column(6, &[]);
        buttons.set_valign(gtk4::Align::Center);
        for (i, b) in r.buttons.iter().enumerate() {
            let key = format!("button{i}:{}", r.id);
            let w = action_button(&b.label, &[], &key, &r.name, b.action.clone(), ctx);
            w.set_width_request(104);
            buttons.append(&w);
        }
        grid.attach(&buttons, 3, 0, 1, 2);
    } else {
        if named {
            grid.attach(&name, 1, 0, 1, 1);
            grid.attach(&word, 2, 0, 1, 1);
        }
        if !r.why.is_empty() {
            grid.attach(&why, 1, 1, 2, 1);
        }
    }

    let start = if named { 1 } else { 0 };
    if let Some(command) = &r.command {
        grid.attach(&command_line(r, command, ctx), start, 2, 3 - start, 1);
    } else if !side && !r.buttons.is_empty() {
        grid.attach(&own_buttons(r, ctx), start, 2, 3 - start, 1);
    }
    for (i, field) in r.fields.iter().enumerate() {
        grid.attach(&field_line(field, ctx), start, 3 + i as i32, 3 - start, 1);
    }
    grid.upcast()
}

fn own_buttons(r: &RowView, ctx: &Ctx) -> gtk4::Box {
    let line = row(6, &["cmd"]);
    for (i, b) in r.buttons.iter().enumerate() {
        let key = format!("button{i}:{}", r.id);
        line.append(&action_button(
            &b.label,
            &[],
            &key,
            &r.name,
            b.action.clone(),
            ctx,
        ));
    }
    line
}

/// The exact command with what can be done with it. A long one gets the whole width, its buttons below.
fn command_line(r: &RowView, command: &str, ctx: &Ctx) -> gtk4::Box {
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
        let w = action_button(text, &[], &format!("{key}:{id}"), &r.name, action, ctx);
        w.set_valign(gtk4::Align::Center);
        buttons.append(&w);
    };
    // the line that opens this window again is only for later
    let later = id == "end.again";
    if !running && !later && !r.copy_only {
        add("Run", "run", Action::Run(id.clone()));
    }
    if !r.no_copy {
        add("Copy", "copy", Action::Copy(id.clone()));
    }
    if !running && !later {
        add("Check again", "check", Action::Check);
    }
    for (i, b) in r.buttons.iter().enumerate() {
        add(&b.label, &format!("button{i}"), b.action.clone());
    }
    outer
}

fn field_line(field: &FieldView, ctx: &mut Ctx) -> gtk4::Box {
    let line = row(8, &["cmd"]);
    let name = label(&field.label, &["field-name"]);
    name.set_wrap(false);
    name.set_width_request(104);
    line.append(&name);
    let act = ctx.act.clone();
    let id = field.id.clone();
    let entry = ctx.fields.entry(field.id.clone()).or_insert_with(|| {
        // What is typed here is a key: never shown.
        let entry = gtk4::Entry::builder()
            .visibility(false)
            .input_purpose(gtk4::InputPurpose::Password)
            .hexpand(true)
            .build();
        entry.set_widget_name(&format!("k:field:{id}"));
        entry.connect_activate(move |e| hand_over(e, &id, &act));
        entry
    });
    if let Some(parent) = entry.parent().and_downcast::<gtk4::Box>() {
        parent.remove(entry);
    }
    entry.update_property(&[gtk4::accessible::Property::Label(&field.label)]);
    line.append(entry);
    let entry = entry.clone();
    let save = button("Save", &[]);
    save.set_widget_name(&format!("k:save:{}", field.id));
    save.update_property(&[gtk4::accessible::Property::Description(&field.label)]);
    let act = ctx.act.clone();
    let id = field.id.clone();
    save.connect_clicked(move |_| hand_over(&entry, &id, &act));
    line.append(&save);
    line
}

/// The text goes to the wizard once, and the field is empty again.
fn hand_over(entry: &gtk4::Entry, id: &str, act: &Rc<dyn Fn(Action)>) {
    let text = entry.text().to_string();
    if text.is_empty() {
        return;
    }
    entry.set_text("");
    act(Action::Typed(id.to_string(), Secret(text)));
}

fn set_line(name: &str, why: &str) -> (gtk4::Box, gtk4::Box) {
    let line = row(20, &["set"]);
    let texts = column(0, &[]);
    texts.set_hexpand(true);
    texts.set_valign(gtk4::Align::Center);
    texts.append(&label(name, &["name"]));
    if !why.is_empty() {
        texts.append(&label(why, &["why"]));
    }
    line.append(&texts);
    (line, texts)
}

fn switch(s: &SwitchView, ctx: &Ctx) -> gtk4::Widget {
    let (line, _) = set_line(&s.name, &s.why);
    let b = gtk4::Button::builder()
        .accessible_role(gtk4::AccessibleRole::Switch)
        .valign(gtk4::Align::Center)
        .sensitive(s.enabled)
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
    let (act, id, on) = (ctx.act.clone(), s.id.clone(), s.on);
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

fn pick(p: &PickView, ctx: &Ctx) -> gtk4::Widget {
    let (line, texts) = set_line(&p.name, &p.why);
    if p.list {
        let labels: Vec<&str> = p.options.iter().map(|o| o.1.as_str()).collect();
        let drop = gtk4::DropDown::from_strings(&labels);
        drop.set_selected(p.picked as u32);
        drop.set_valign(gtk4::Align::Center);
        drop.set_width_request(190);
        drop.set_widget_name(&format!("k:pick:{}", p.id));
        drop.update_property(&[gtk4::accessible::Property::Label(&p.name)]);
        let (act, id) = (ctx.act.clone(), p.id.clone());
        drop.connect_selected_notify(move |d| {
            act(Action::Pick(id.clone(), d.selected() as usize));
        });
        line.append(&drop);
        return line.upcast();
    }
    let seg = row(0, &["seg"]);
    seg.set_valign(gtk4::Align::Center);
    let count = p.options.len();
    // Many or long choices get their own line instead of squeezing the words beside them.
    let letters: usize = p.options.iter().map(|o| o.1.chars().count()).sum();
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
        let (act, id) = (ctx.act.clone(), p.id.clone());
        b.connect_clicked(move |_| act(Action::Pick(id.clone(), i)));
        seg.append(&b);
    }
    if letters > 30 {
        line.set_orientation(gtk4::Orientation::Vertical);
        line.set_spacing(6);
        texts.set_hexpand(true);
        seg.set_halign(gtk4::Align::Start);
    }
    line.append(&seg);
    line.upcast()
}

fn cards(p: &PickView, ctx: &Ctx) -> gtk4::Widget {
    let all = column(8, &["cards"]);
    all.update_property(&[gtk4::accessible::Property::Label(&p.name)]);
    for (i, (_, name, under)) in p.options.iter().enumerate() {
        let b = gtk4::Button::builder()
            .accessible_role(gtk4::AccessibleRole::Radio)
            .build();
        b.add_css_class("choice");
        let inside = row(12, &[]);
        let radio = column(0, &["radio"]);
        radio.set_size_request(18, 18);
        radio.set_valign(gtk4::Align::Start);
        radio.set_margin_top(2);
        inside.append(&radio);
        let texts = column(0, &[]);
        texts.set_hexpand(true);
        texts.append(&label(name, &["name"]));
        texts.append(&label(under, &["why"]));
        inside.append(&texts);
        b.set_child(Some(&inside));
        if i == p.picked {
            b.add_css_class("checked");
        }
        b.set_widget_name(&format!("k:pick{i}:{}", p.id));
        b.update_property(&[
            gtk4::accessible::Property::Label(name),
            gtk4::accessible::Property::Description(under),
        ]);
        b.update_state(&[gtk4::accessible::State::Checked(checked(i == p.picked))]);
        let (act, id) = (ctx.act.clone(), p.id.clone());
        b.connect_clicked(move |_| act(Action::Pick(id.clone(), i)));
        all.append(&b);
    }
    all.upcast()
}

fn overlay_picture() -> gtk4::Widget {
    let pic = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .accessible_role(gtk4::AccessibleRole::Img)
        .overflow(gtk4::Overflow::Hidden)
        .build();
    pic.add_css_class("pic");
    pic.update_property(&[gtk4::accessible::Property::Label(
        "Simple drawing of the overlay over a game",
    )]);
    let game = label("Your game", &["game"]);
    game.set_xalign(0.5);
    game.set_hexpand(true);
    pic.append(&game);
    let panel = column(0, &["panel"]);
    panel.set_width_request(190);
    panel.append(&label("Home", &["small"]));
    for (i, entry) in ["Volume", "Controllers", "Sharing", "Quit"]
        .iter()
        .enumerate()
    {
        panel.append(&label(
            entry,
            if i == 0 {
                &["entry", "sel"]
            } else {
                &["entry"]
            },
        ));
    }
    pic.append(&panel);
    pic.upcast()
}

fn pad_test(t: &PadTestView, ctx: &Ctx) -> gtk4::Widget {
    let line = row(14, &["test"]);
    if t.running {
        line.add_css_class("on");
    }
    let words = match (t.running, t.home) {
        (true, _) => "Stop test",
        (false, true) => "Test the Home button",
        (false, false) => "Test my controllers",
    };
    let action = Action::PadTest {
        home: t.home,
        on: !t.running,
    };
    let b = action_button(words, &["tall"], "padtest:", &t.text, action, ctx);
    b.set_valign(gtk4::Align::Center);
    line.append(&b);
    let text = label(&t.text, &[]);
    text.set_hexpand(true);
    line.append(&text);
    line.upcast()
}

fn fold(f: &FoldView, ctx: &mut Ctx) -> gtk4::Widget {
    let all = column(0, &["fold", state_class(f.state)]);
    let head = gtk4::Button::new();
    head.add_css_class("foldhead");
    let inside = row(12, &[]);
    inside.append(&state_icon(f.state, 18));
    let name = label(&f.name, &["fold-name"]);
    name.set_width_request(116);
    inside.append(&name);
    let why = label(&f.why, &["why"]);
    why.set_hexpand(true);
    inside.append(&why);
    let word = label(&f.word, &["state"]);
    word.set_wrap(false);
    inside.append(&word);
    let chevron = icon(Glyph::Chevron, 12, None);
    chevron.add_css_class("chevron");
    if f.open {
        chevron.add_css_class("open");
    }
    inside.append(&chevron);
    head.set_child(Some(&inside));
    head.set_widget_name(&format!("k:fold:{}", f.id));
    head.update_property(&[
        gtk4::accessible::Property::Label(&f.name),
        gtk4::accessible::Property::Description(&format!("{}. {}", f.why, f.word)),
    ]);
    head.update_state(&[gtk4::accessible::State::Expanded(Some(f.open))]);
    let (act, id) = (ctx.act.clone(), f.id.clone());
    head.connect_clicked(move |_| act(Action::Fold(id.clone())));
    all.append(&head);
    if f.open {
        let body = column(0, &["in"]);
        for item in &f.items {
            body.append(&build(item, ctx));
        }
        all.append(&body);
    }
    all.upcast()
}

fn names(names: &[String]) -> gtk4::Widget {
    let grid = gtk4::Grid::builder()
        .row_spacing(8)
        .column_spacing(12)
        .column_homogeneous(true)
        .build();
    grid.add_css_class("ons");
    for (i, name) in names.iter().enumerate() {
        let cell = row(10, &[]);
        let mark = icon(Glyph::Ready, 18, Some("Ready"));
        mark.add_css_class("lime");
        cell.append(&mark);
        cell.append(&label(name, &[]));
        grid.attach(&cell, (i % 3) as i32, (i / 3) as i32, 1, 1);
    }
    grid.upcast()
}
