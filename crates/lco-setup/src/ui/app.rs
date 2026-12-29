//! What ties the window, the wizard and the terminal together: every press goes to the wizard, and what it asks for
//! is done here. SPDX-License-Identifier: GPL-3.0-only

use super::terminal::{Event, Terminal};
use super::window::Window;
use gtk4::prelude::*;
use gtk4::{gdk, glib};
use lco_setup::facts::Facts;
use lco_setup::host::Host;
use lco_setup::model::{Action, Effect};
use lco_setup::pads::{self, Listening};
use lco_setup::shell;
use lco_setup::wizard::Wizard;
use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The last few kilobytes of a file.
fn read_end(path: &std::path::Path) -> String {
    let bytes = std::fs::read(path).unwrap_or_default();
    String::from_utf8_lossy(&bytes[bytes.len().saturating_sub(8192)..]).into_owned()
}

/// The wizard and the PC it looks at.
pub struct Made {
    pub wizard: Wizard,
    pub host: Arc<dyn Host>,
    /// A made-up PC. Commands are only shown then, nothing is started and no address is opened.
    pub demo: bool,
}

/// What happened, for the dump of a test run.
#[derive(Default)]
pub struct Record {
    pub ended: Vec<(i32, bool)>,
    pub toasts: Vec<String>,
    pub opened: Vec<String>,
    pub started: Vec<Vec<String>>,
    pub copied: Vec<String>,
}

pub struct App {
    pub window: Window,
    pub term: Terminal,
    pub wizard: RefCell<Wizard>,
    pub record: RefCell<Record>,
    host: Arc<dyn Host>,
    demo: bool,
    /// The user's own session, without what the program set for itself.
    env: Vec<(OsString, OsString)>,
    pub looking: Cell<bool>,
    again: Cell<bool>,
    /// Foyer was started and is being watched: the window takes no press.
    starting: Cell<bool>,
    pads: RefCell<Option<Listening>>,
}

impl App {
    pub fn new(
        application: &gtk4::Application,
        made: Made,
        env: Vec<(OsString, OsString)>,
    ) -> std::io::Result<Rc<App>> {
        let weak: Rc<RefCell<Weak<App>>> = Rc::new(RefCell::new(Weak::new()));
        let to = weak.clone();
        let term = Terminal::new(&env, move |event| {
            let to = to.clone();
            // Later, so nothing is heard in the middle of what caused it.
            glib::idle_add_local_once(move || {
                let app = to.borrow().upgrade();
                if let Some(app) = app {
                    app.heard(event);
                }
            });
        })?;
        let to = weak.clone();
        let act: Rc<dyn Fn(Action)> = Rc::new(move |action| {
            let to = to.clone();
            // Later: a press may redraw the very button that was pressed.
            glib::idle_add_local_once(move || {
                let app = to.borrow().upgrade();
                if let Some(app) = app {
                    app.act(action);
                }
            });
        });
        let window = Window::new(application, term.widget().upcast_ref(), act);
        let app = Rc::new(App {
            window,
            term,
            wizard: RefCell::new(made.wizard),
            record: RefCell::default(),
            host: made.host,
            demo: made.demo,
            env,
            looking: Cell::new(false),
            again: Cell::new(false),
            starting: Cell::new(false),
            pads: RefCell::new(None),
        });
        *weak.borrow_mut() = Rc::downgrade(&app);
        app.connect();
        Ok(app)
    }

    pub fn set_text_scale(&self, scale: f64) {
        self.term.set_text_scale(scale);
        self.window.columns.set_text_scale(scale);
    }

    /// Shows the window and takes the first look.
    pub fn start(self: &Rc<Self>) {
        self.term.start();
        self.refresh();
        self.window.window.present();
        self.focus_primary();
        self.perform(vec![Effect::Look]);
    }

    fn focus_primary(&self) {
        super::widgets::walk(self.window.doc.root.upcast_ref(), &mut |w| {
            if w.widget_name() == "k:foot:primary" {
                w.grab_focus();
            }
        });
    }

    fn connect(self: &Rc<Self>) {
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let app = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, mods| {
            let Some(app) = app.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if app.key(key, mods) {
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        self.window.window.add_controller(keys);

        let app = Rc::downgrade(self);
        self.window.window.connect_is_active_notify(move |window| {
            let Some(app) = app.upgrade() else { return };
            if window.is_active() {
                let effects = app.wizard.borrow_mut().returned();
                app.perform(effects);
            }
        });

        let app = Rc::downgrade(self);
        self.window.window.connect_close_request(move |_| {
            let Some(app) = app.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if app.may_close() {
                glib::Propagation::Proceed
            } else {
                glib::Propagation::Stop
            }
        });
    }

    /// The keys that work everywhere. `true`: taken.
    pub fn key(self: &Rc<Self>, key: gdk::Key, mods: gdk::ModifierType) -> bool {
        if key == gdk::Key::Escape {
            return self.window.keep_open();
        }
        if self.window.dialog.borrow().is_some() {
            return false;
        }
        if key == gdk::Key::F5 {
            self.act(Action::Check);
            return true;
        }
        let in_terminal = gtk4::prelude::GtkWindowExt::focus(&self.window.window)
            .is_some_and(|f| f == *self.term.widget() || f.is_ancestor(self.term.widget()));
        if !mods.contains(gdk::ModifierType::ALT_MASK) || in_terminal {
            return false;
        }
        let footer = self.wizard.borrow().view().footer;
        match key {
            gdk::Key::Left => {
                if footer.back {
                    self.act(Action::Back);
                }
                true
            }
            gdk::Key::Right => {
                // Only forwards: never a press that installs or opens something.
                if footer.primary_enabled && footer.primary.action == Action::Next {
                    self.act(Action::Next);
                }
                true
            }
            _ => false,
        }
    }

    fn may_close(self: &Rc<Self>) -> bool {
        // the wizard knows of its own line; one the user typed is known only to the terminal
        let question = self.wizard.borrow().closing().or_else(|| {
            self.term
                .busy()
                .then(|| "A command is still running. Closing now stops it.".to_string())
        });
        let Some(question) = question else {
            return true;
        };
        let window = self.window.window.clone();
        self.window
            .ask_to_close(&question, Rc::new(move || window.destroy()));
        false
    }

    pub fn act(self: &Rc<Self>, action: Action) {
        if self.starting.get() {
            return;
        }
        let effects = self.wizard.borrow_mut().act(action);
        self.perform(effects);
    }

    fn heard(self: &Rc<Self>, event: Event) {
        match event {
            Event::Ended { code, ours } => {
                self.record.borrow_mut().ended.push((code, ours));
                let effects = self.wizard.borrow_mut().ended(code);
                self.perform(effects);
            }
            Event::Password(waiting) => {
                self.wizard.borrow_mut().asking(waiting);
                self.refresh();
                if waiting {
                    self.window.reveal_terminal();
                    self.term.widget().grab_focus();
                }
            }
            Event::Link(address) => self.open(&address),
        }
    }

    pub fn refresh(&self) {
        let (spine, view, terminal) = {
            let wizard = self.wizard.borrow();
            (wizard.spine(), wizard.view(), wizard.terminal())
        };
        self.window.spine.show(&spine);
        self.window.doc.show(&view);
        self.window.show_terminal_words(&terminal);
    }

    pub fn perform(self: &Rc<Self>, effects: Vec<Effect>) {
        let mut effects = effects.into_iter().peekable();
        while let Some(effect) = effects.next() {
            match effect {
                Effect::Look => self.look(),
                Effect::Feed(line) if self.demo => {
                    self.term
                        .feed_line(format!("echo {}", super::channel::quote(&line)));
                }
                Effect::Feed(line) => self.term.feed_line(line),
                Effect::Interrupt => self.term.interrupt(),
                Effect::Say(text) => self.term.say(text),
                Effect::FocusTerminal => {
                    self.window.reveal_terminal();
                    let widget = self.term.widget().clone();
                    // Once it is on screen.
                    glib::timeout_add_local_once(Duration::from_millis(30), move || {
                        widget.grab_focus();
                    });
                }
                Effect::Copy(text) => {
                    self.window.window.clipboard().set_text(&text);
                    self.record.borrow_mut().copied.push(text);
                }
                Effect::OpenUrl(address) => self.open(&address),
                Effect::Start(command) => {
                    self.record.borrow_mut().started.push(command.clone());
                    // closing straight after: it is Foyer, and the window stays until it has held
                    if !self.demo && effects.next_if_eq(&Effect::Quit).is_some() {
                        self.start_foyer(&command);
                    } else {
                        self.spawn(&command);
                    }
                }
                Effect::Toast(text) => {
                    self.window.toast(&text);
                    self.record.borrow_mut().toasts.push(text);
                }
                Effect::Listen(on) => self.listen(on),
                Effect::Quit => self.window.window.close(),
            }
        }
        self.refresh();
    }

    /// Looks at the PC on a thread, one look at a time.
    fn look(self: &Rc<Self>) {
        if self.looking.replace(true) {
            self.again.set(true);
            return;
        }
        let (send, receive) = mpsc::channel();
        let host = self.host.clone();
        std::thread::spawn(move || {
            let _ = send.send(Facts::gather(host.as_ref()));
        });
        let app = Rc::downgrade(self);
        glib::timeout_add_local(Duration::from_millis(30), move || {
            let Some(app) = app.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let facts = match receive.try_recv() {
                Ok(facts) => Some(facts),
                Err(mpsc::TryRecvError::Empty) => return glib::ControlFlow::Continue,
                Err(mpsc::TryRecvError::Disconnected) => None,
            };
            app.looking.set(false);
            // Asked for again meanwhile (a command ended): these may be from before it, so the next look judges.
            if let Some(facts) = facts.filter(|_| !app.again.get()) {
                // By now the terminal has drawn all the command printed; a failure says why there.
                if app.wizard.borrow().judging() {
                    let said = app.term.text();
                    app.wizard.borrow_mut().printed(&said);
                }
                let effects = app.wizard.borrow_mut().facts(facts);
                app.perform(effects);
            }
            if app.again.replace(false) {
                app.look();
            }
            glib::ControlFlow::Break
        });
    }

    fn open(self: &Rc<Self>, address: &str) {
        if !(address.starts_with("https://") || address.starts_with("http://")) {
            return;
        }
        self.record.borrow_mut().opened.push(address.to_string());
        self.wizard.borrow_mut().went_out();
        self.spawn(&["xdg-open".to_string(), address.to_string()]);
    }

    /// A program in the user's own session, in a session of its own so it outlives the window.
    fn in_session(&self, program: &str, args: &[String]) -> Command {
        let mut c = Command::new(program);
        c.args(args)
            .env_clear()
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // SAFETY: setsid is safe to call between fork and exec.
        unsafe {
            c.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        c
    }

    /// Starts Foyer and closes the window once it has stayed for three seconds. One that ends sooner is reported,
    /// with what it printed: else the window is gone and nothing shows at all.
    fn start_foyer(self: &Rc<Self>, command: &[String]) {
        let Some((program, args)) = command.split_first() else {
            return;
        };
        // a file, not a pipe: Foyer goes on printing after the window has closed
        let log = self.host.home().join(".cache/foyer-setup/foyer-start.log");
        let mut c = self.in_session(program, args);
        if let Some(dir) = log.parent()
            && std::fs::create_dir_all(dir).is_ok()
            && let Ok(out) = std::fs::File::create(&log)
            && let Ok(errors) = out.try_clone()
        {
            c.stdout(out).stderr(errors);
        }
        let mut child = match c.spawn() {
            Ok(child) => child,
            Err(error) => {
                let said = format!("{program}: {error}");
                let effects = self.wizard.borrow_mut().foyer_ended(&said);
                self.perform(effects);
                return;
            }
        };
        self.starting.set(true);
        self.window.toast("Starting Foyer.");
        let app = Rc::downgrade(self);
        let since = Instant::now();
        glib::timeout_add_local(Duration::from_millis(100), move || {
            let Some(app) = app.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let ended = child.try_wait().ok().flatten();
            if ended.is_none() && since.elapsed() < Duration::from_secs(3) {
                return glib::ControlFlow::Continue;
            }
            app.starting.set(false);
            // ending well while another Foyer is open: it only handed over to that one
            match ended {
                Some(status) if !(status.success() && app.wizard.borrow().foyer_runs()) => {
                    let said = shell::last_lines(&read_end(&log));
                    let effects = app.wizard.borrow_mut().foyer_ended(&said);
                    app.perform(effects);
                }
                _ => app.window.window.close(),
            }
            glib::ControlFlow::Break
        });
    }

    /// Starts a program and leaves it be. A demo starts nothing.
    fn spawn(&self, command: &[String]) {
        let Some((program, args)) = command.split_first() else {
            return;
        };
        if self.demo {
            return;
        }
        match self.in_session(program, args).spawn() {
            Ok(mut child) => {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            }
            Err(error) => {
                self.window.toast(&format!("Could not start {program}."));
                eprintln!("foyer-setup: {program}: {error}");
            }
        }
    }

    fn listen(self: &Rc<Self>, on: bool) {
        *self.pads.borrow_mut() = None;
        if !on || self.demo {
            return;
        }
        let (send, receive) = mpsc::channel();
        *self.pads.borrow_mut() = Some(pads::listen(move |name, home| {
            let _ = send.send((name, home));
        }));
        let app = Rc::downgrade(self);
        glib::timeout_add_local(Duration::from_millis(50), move || {
            let Some(app) = app.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let mut heard = false;
            loop {
                match receive.try_recv() {
                    Ok((name, home)) => {
                        app.wizard.borrow_mut().pad(&name, home);
                        heard = true;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    // the listener was dropped
                    Err(mpsc::TryRecvError::Disconnected) => return glib::ControlFlow::Break,
                }
            }
            if heard {
                app.refresh();
            }
            glib::ControlFlow::Continue
        });
    }
}
