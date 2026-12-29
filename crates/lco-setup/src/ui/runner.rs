//! Carries out a `--steps` file on the real window, so a whole run needs no mouse. SPDX-License-Identifier: GPL-3.0-only

use super::app::App;
use super::steps::Step;
use super::widgets::{key_of, walk};
use gtk4::prelude::*;
use gtk4::{gdk, glib, graphene};
use lco_setup::model::*;
use serde_json::{Value, json};
use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

async fn wait(ms: u64) {
    glib::timeout_future(Duration::from_millis(ms)).await;
}

/// Runs the steps and closes the window. `failed` is set when one of them could not be done.
pub fn start(app: Rc<App>, steps: Vec<Step>, failed: Rc<Cell<bool>>) {
    glib::spawn_future_local(async move {
        // The shell's first prompt and the first look.
        idle(&app, 5).await;
        wait(400).await;
        let mut tabbed = Vec::new();
        for step in steps {
            if step == Step::Quit {
                break;
            }
            if let Err(why) = one(&app, &step, &mut tabbed).await {
                eprintln!("foyer-setup: step {step:?}: {why}");
                failed.set(true);
            }
        }
        app.window.window.destroy();
    });
}

/// Until the shell is at its prompt and nothing of the wizard's is under way.
async fn idle(app: &App, seconds: u64) -> bool {
    let until = Instant::now() + Duration::from_secs(seconds);
    wait(250).await;
    loop {
        // Twice in a row: between two queued lines it is idle for a moment.
        if app.term.is_idle() && !app.looking.get() {
            wait(200).await;
            if app.term.is_idle() && !app.looking.get() {
                return true;
            }
        }
        if Instant::now() > until {
            return false;
        }
        wait(100).await;
    }
}

fn all(app: &App) -> Vec<gtk4::Widget> {
    let mut found = Vec::new();
    walk(app.window.window.upcast_ref(), &mut |w| {
        found.push(w.clone())
    });
    found
}

fn named(app: &App, name: &str) -> Option<gtk4::Widget> {
    all(app).into_iter().find(|w| w.widget_name() == name)
}

/// A button by its words, its tooltip or its name.
fn press(app: &App, what: &str) -> Result<(), String> {
    let found = all(app).into_iter().find(|w| {
        if !(w.is_mapped() && w.is_sensitive()) {
            return false;
        }
        if w.widget_name() == what {
            return true;
        }
        w.downcast_ref::<gtk4::Button>().is_some_and(|b| {
            b.label().as_deref() == Some(what) || b.tooltip_text().as_deref() == Some(what)
        })
    });
    let found = found.ok_or("no such button")?;
    match found.downcast_ref::<gtk4::Button>() {
        Some(b) => b.emit_clicked(),
        None => {
            found.activate();
        }
    }
    Ok(())
}

fn key(app: &Rc<App>, text: &str) -> Result<(), String> {
    let mut mods = gdk::ModifierType::empty();
    let mut name = text;
    while let Some((first, rest)) = name.split_once('+') {
        mods |= match first {
            "Alt" => gdk::ModifierType::ALT_MASK,
            "Ctrl" => gdk::ModifierType::CONTROL_MASK,
            "Shift" => gdk::ModifierType::SHIFT_MASK,
            _ => return Err("unknown modifier".into()),
        };
        name = rest;
    }
    let key = gdk::Key::from_name(name).ok_or("unknown key")?;
    app.key(key, mods);
    Ok(())
}

fn focus_name(app: &App) -> String {
    match GtkWindowExt::focus(&app.window.window) {
        Some(f) if f == *app.term.widget() => "terminal".into(),
        Some(f) => key_of(&f).unwrap_or_else(|| f.type_().name().to_string()),
        None => String::new(),
    }
}

async fn one(app: &Rc<App>, step: &Step, tabbed: &mut Vec<String>) -> Result<(), String> {
    match step {
        Step::Page(page) => app.act(Action::Go(*page)),
        Step::Run(id) => app.act(Action::Run(id.clone())),
        Step::WaitIdle(seconds) => {
            if !idle(app, *seconds).await {
                return Err("still busy".into());
            }
        }
        Step::Wait(ms) => wait(*ms).await,
        Step::Type(text) => app.term.type_text(text),
        Step::Press(what) => press(app, what)?,
        Step::Picture(path) => {
            wait(400).await;
            // between two frames a window has nothing to show
            let mut tries = 20;
            loop {
                match picture(app, Path::new(path)) {
                    Err(why) if why == NOTHING && tries > 0 => tries -= 1,
                    done => break done?,
                }
                wait(50).await;
            }
        }
        Step::Dump(path) => {
            let text =
                serde_json::to_string_pretty(&dump(app, tabbed)).map_err(|e| e.to_string())?;
            std::fs::write(path, text + "\n").map_err(|e| e.to_string())?;
        }
        Step::Focus(name) => {
            let w = named(app, name).ok_or("no control with this name")?;
            w.grab_focus();
        }
        Step::Entry(id, text) => {
            let entry = app.window.doc.fields.borrow().get(id).cloned();
            entry.ok_or("no such field")?.set_text(text);
        }
        Step::Activate(id) => {
            let entry = app.window.doc.fields.borrow().get(id).cloned();
            entry.ok_or("no such field")?.emit_activate();
        }
        Step::Scroll(to) => app
            .window
            .doc
            .scroll
            .vadjustment()
            .set_value(f64::from(*to)),
        Step::Tab(times) => {
            tabbed.clear();
            for _ in 0..*times {
                app.window
                    .window
                    .child_focus(gtk4::DirectionType::TabForward);
                wait(30).await;
                tabbed.push(focus_name(app));
            }
        }
        Step::Key(text) => key(app, text)?,
        Step::Size(w, h) => {
            app.window.window.set_default_size(*w, *h);
            wait(500).await;
        }
        Step::Redraw => {
            let view = app.wizard.borrow().view();
            app.window.doc.draw(&view);
        }
        Step::Quit => {}
    }
    wait(150).await;
    Ok(())
}

const NOTHING: &str = "nothing was drawn";

/// The window as it is on screen.
fn picture(app: &App, path: &Path) -> Result<(), String> {
    let window = &app.window.window;
    let (w, h) = (window.width(), window.height());
    let scale = window.surface().map_or(1.0, |s| s.scale());
    let snapshot = gtk4::Snapshot::new();
    snapshot.scale(scale as f32, scale as f32);
    gtk4::WidgetPaintable::new(Some(window)).snapshot(&snapshot, f64::from(w), f64::from(h));
    let node = snapshot.to_node().ok_or(NOTHING)?;
    let renderer = window.renderer().ok_or("no renderer")?;
    let area = graphene::Rect::new(
        0.0,
        0.0,
        (f64::from(w) * scale) as f32,
        (f64::from(h) * scale) as f32,
    );
    renderer
        .render_texture(&node, Some(&area))
        .save_to_png(path)
        .map_err(|e| e.to_string())
}

fn rows(items: &[Item], into: &mut Vec<Value>) {
    for item in items {
        match item {
            Item::Row(r) => into.push(
                json!({"id": r.id, "state": format!("{:?}", r.state), "word": r.word, "name": r.name}),
            ),
            Item::Switch(s) => into.push(json!({"id": s.id, "switch": s.on, "name": s.name})),
            Item::Pick(p) | Item::Cards(p) => into.push(json!({"id": p.id, "picked": p.picked})),
            Item::PadTest(t) => into.push(json!({"padtest": t.running, "text": t.text})),
            Item::Fold(f) => {
                into.push(json!({"id": f.id, "open": f.open, "word": f.word, "name": f.name}));
                if f.open {
                    rows(&f.items, into);
                }
            }
            Item::OverlayPicture | Item::Text(_) | Item::Names(_) => {}
        }
    }
}

/// What the window shows, as JSON. Of a field only the length is told.
fn dump(app: &App, tabbed: &[String]) -> Value {
    let wizard = app.wizard.borrow();
    let view = wizard.view();
    let terminal = wizard.terminal();
    let mut found = Vec::new();
    for block in &view.blocks {
        rows(&block.items, &mut found);
    }
    let spine: Vec<Value> = wizard
        .spine()
        .iter()
        .map(|e| json!({"page": e.page.name(), "mark": format!("{:?}", e.mark), "current": e.current}))
        .collect();
    let fields: serde_json::Map<String, Value> = app
        .window
        .doc
        .fields
        .borrow()
        .iter()
        .map(|(id, e)| (id.clone(), json!(e.text().chars().count())))
        .collect();
    let record = app.record.borrow();
    let window = &app.window.window;
    json!({
        "page": view.id.name(),
        "kicker": view.kicker,
        "title": view.title,
        "spine": spine,
        "rows": found,
        "footer": {
            "back": view.footer.back,
            "skip": view.footer.skip,
            "note": view.footer.note,
            "primary": view.footer.primary.label,
            "enabled": view.footer.primary_enabled,
        },
        "terminal_view": {"status": terminal.status, "head": terminal.head, "ask": terminal.ask},
        "terminal_text": app.term.text(),
        "focus": focus_name(app),
        "tabbed": tabbed,
        "scroll": app.window.doc.scroll.vadjustment().value(),
        "fields": fields,
        "window": [window.width(), window.height()],
        "terminal_folded": app.window.columns.folded(),
        "toggle_shown": app.window.toggle_shown(),
        "dialog": app.window.dialog.borrow().is_some(),
        "toasts": record.toasts,
        "opened": record.opened,
        "started": record.started,
        "copied": record.copied,
        "ended": record.ended,
        "password": app.term.password(),
        "shell_idle": app.term.is_idle(),
    })
}
