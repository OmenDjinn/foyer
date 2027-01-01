//! The one terminal of the window: a lasting bash in VTE. The wizard's lines are typed into it for real, and exit
//! codes come back over a fifo of its own, never from the screen. SPDX-License-Identifier: GPL-3.0-only

use super::channel::{self, Kind, Report, Splitter};
use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use lco_setup::shell;
use std::cell::{Cell, RefCell};
use std::ffi::{CString, OsString};
use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};
use vte4::prelude::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A line is done. `ours`: it was the wizard's; otherwise the user typed it.
    Ended { code: i32, ours: bool },
    /// Something waits for a password, or no longer does.
    Password(bool),
    /// A link was clicked.
    Link(String),
}

/// The wizard's line on its way.
enum Line {
    None,
    /// Waits for the shell to be free.
    Queued(String),
    Running(String),
}

struct Inner {
    term: vte4::Terminal,
    env: Vec<String>,
    home: String,
    /// Holds the shell's start file and the fifo.
    dir: PathBuf,
    fifo: RefCell<std::fs::File>,
    splitter: RefCell<Splitter>,
    history: Cell<Option<u64>>,
    pid: Cell<Option<i32>>,
    /// The shell has shown its first prompt.
    ready: Cell<bool>,
    ready_since: Cell<Option<Instant>>,
    /// Something else ran and the shell's next prompt has not been reported yet.
    owed: Cell<bool>,
    line: RefCell<Line>,
    said: RefCell<Vec<String>>,
    password: Cell<bool>,
    quick_exits: Cell<u32>,
    started: Cell<Instant>,
    events: Box<dyn Fn(Event)>,
}

/// Is one of the programs in this process group sudo?
fn sudo_in(group: i32) -> bool {
    let Ok(processes) = std::fs::read_dir("/proc") else {
        return false;
    };
    processes.flatten().any(|p| {
        let Ok(stat) = std::fs::read_to_string(p.path().join("stat")) else {
            return false;
        };
        // "pid (name) state parent group ..."
        let Some((head, rest)) = stat.rsplit_once(") ") else {
            return false;
        };
        head.split_once('(').is_some_and(|(_, name)| name == "sudo")
            && rest.split(' ').nth(2).and_then(|g| g.parse().ok()) == Some(group)
    })
}

#[derive(Clone)]
pub struct Terminal(Rc<Inner>);

/// VTE's own flag: take the environment as given instead of adding it to the window's.
const NO_PARENT_ENV: u32 = 1 << 25;
/// PCRE2_MULTILINE, which VTE insists on.
const MULTILINE: u32 = 0x400;
/// The file that says sudo is to be kept from asking again.
const HOLD: &str = "hold";

impl Terminal {
    pub fn new(
        env: &[(OsString, OsString)],
        events: impl Fn(Event) + 'static,
    ) -> std::io::Result<Terminal> {
        let dir = private_dir(env)?;
        let fifo_path = dir.join("done");
        let c = CString::new(fifo_path.as_os_str().as_encoded_bytes())?;
        // SAFETY: a NUL-terminated path that outlives the call.
        if unsafe { libc::mkfifo(c.as_ptr(), 0o600) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        // Read and write, so it never reads as closed between two prompts.
        let fifo = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&fifo_path)?;
        std::fs::write(
            dir.join("bashrc"),
            channel::rcfile(
                &fifo_path.to_string_lossy(),
                &dir.join(HOLD).to_string_lossy(),
            ),
        )?;

        let mut vars: Vec<String> = shell::environment(env)
            .iter()
            .filter(|(k, _)| k != "TERM")
            .map(|(k, v)| format!("{}={}", k.to_string_lossy(), v.to_string_lossy()))
            .collect();
        vars.push("TERM=xterm-256color".into());
        let home = env
            .iter()
            .find(|(k, _)| k == "HOME")
            .map(|(_, v)| v.to_string_lossy().into_owned())
            .unwrap_or_else(|| "/".into());

        let term = vte4::Terminal::new();
        term.set_scrollback_lines(10_000);
        term.set_audible_bell(false);
        term.set_allow_hyperlink(true);
        term.set_scroll_on_keystroke(true);
        term.set_scroll_on_output(false);
        term.set_hexpand(true);
        term.set_vexpand(true);
        colours(&term);
        term.update_property(&[gtk4::accessible::Property::Label("Terminal")]);

        let inner = Rc::new(Inner {
            term,
            env: vars,
            home,
            dir,
            fifo: RefCell::new(fifo),
            splitter: RefCell::new(Splitter::default()),
            history: Cell::new(None),
            pid: Cell::new(None),
            ready: Cell::new(false),
            ready_since: Cell::new(None),
            owed: Cell::new(false),
            line: RefCell::new(Line::None),
            said: RefCell::new(Vec::new()),
            password: Cell::new(false),
            quick_exits: Cell::new(0),
            started: Cell::new(Instant::now()),
            events: Box::new(events),
        });
        let terminal = Terminal(inner);
        terminal.connect();
        Ok(terminal)
    }

    pub fn widget(&self) -> &vte4::Terminal {
        &self.0.term
    }

    /// Sizes the text with the system's: `scale` is 1 at the usual size.
    pub fn set_text_scale(&self, scale: f64) {
        let mut font = gtk4::pango::FontDescription::from_string("Adwaita Mono, monospace");
        font.set_absolute_size(14.0 * scale * f64::from(gtk4::pango::SCALE));
        self.0.term.set_font(Some(&font));
        self.0.term.set_cell_height_scale(1.15);
    }

    pub fn start(&self) {
        let inner = &self.0;
        inner.ready.set(false);
        inner.ready_since.set(None);
        inner.owed.set(false);
        inner.history.set(None);
        inner.pid.set(None);
        inner.started.set(Instant::now());
        let rc = inner.dir.join("bashrc").to_string_lossy().into_owned();
        let env: Vec<&str> = inner.env.iter().map(String::as_str).collect();
        let weak = Rc::downgrade(inner);
        inner.term.spawn_async(
            vte4::PtyFlags::DEFAULT,
            Some(&inner.home),
            &["/bin/bash", "--noprofile", "--rcfile", &rc, "-i"],
            &env,
            glib::SpawnFlags::from_bits_retain(NO_PARENT_ENV),
            || {},
            -1,
            None::<&gio::Cancellable>,
            move |result| {
                let Some(inner) = weak.upgrade() else { return };
                match result {
                    Ok(pid) => inner.pid.set(Some(pid.0)),
                    Err(e) => inner
                        .term
                        .feed(format!("The shell did not start: {e}\r\n").as_bytes()),
                }
            },
        );
    }

    /// Types a line of the wizard's, now or as soon as the shell is free.
    pub fn feed_line(&self, line: String) {
        *self.0.line.borrow_mut() = Line::Queued(line.replace(['\n', '\r'], " "));
        let busy = self.0.ready.get() && !self.at_prompt();
        if busy {
            self.say("Waiting for your command to finish.".into());
        }
    }

    /// While several commands run one after another, sudo is told now and then that they are still at it, so that a long one does
    /// not make it ask again. The password itself is never here.
    pub fn hold(&self, on: bool) {
        let file = self.0.dir.join(HOLD);
        let done = match on {
            true => std::fs::write(&file, ""),
            false => std::fs::remove_file(&file).or_else(|e| match e.kind() {
                std::io::ErrorKind::NotFound => Ok(()),
                _ => Err(e),
            }),
        };
        if let Err(error) = done {
            eprintln!("foyer-setup: {}: {error}", file.display());
        }
    }

    /// Dim words in the terminal that nothing runs.
    pub fn say(&self, text: String) {
        self.0.said.borrow_mut().push(text);
    }

    /// Keys as if the user typed them.
    pub fn type_text(&self, text: &str) {
        self.0.term.feed_child(text.as_bytes());
    }

    pub fn is_idle(&self) -> bool {
        matches!(*self.0.line.borrow(), Line::None) && self.at_prompt()
    }

    /// Something runs in the shell, whoever typed it.
    pub fn busy(&self) -> bool {
        self.0.ready.get() && !self.at_prompt()
    }

    pub fn password(&self) -> bool {
        self.0.password.get()
    }

    /// Everything in the scrollback and on screen.
    pub fn text(&self) -> String {
        let (_, row) = self.0.term.cursor_position();
        let (text, _) = self.0.term.text_range_format(
            vte4::Format::Text,
            0,
            0,
            row + self.0.term.row_count(),
            self.0.term.column_count(),
        );
        text.map(|t| t.trim_end().to_string()).unwrap_or_default()
    }

    /// The shell itself is in the foreground and has shown its prompt.
    fn at_prompt(&self) -> bool {
        let (Some(pty), Some(pid)) = (self.0.term.pty(), self.0.pid.get()) else {
            return false;
        };
        // SAFETY: the descriptor is VTE's and open while `pty` is held.
        self.0.ready.get() && unsafe { libc::tcgetpgrp(pty.fd().as_raw_fd()) } == pid
    }

    fn connect(&self) {
        let weak = Rc::downgrade(&self.0);
        glib::timeout_add_local(Duration::from_millis(40), move || {
            let Some(inner) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            Terminal(inner).tick();
            glib::ControlFlow::Continue
        });

        let weak = Rc::downgrade(&self.0);
        self.0.term.connect_child_exited(move |_, status| {
            if let Some(inner) = weak.upgrade() {
                Terminal(inner).exited(status);
            }
        });
        self.copy_and_paste();
        self.links();
    }

    fn tick(&self) {
        let inner = &self.0;
        let mut bytes = [0u8; 4096];
        loop {
            let got = inner.fifo.borrow_mut().read(&mut bytes);
            let Ok(n @ 1..) = got else { break };
            let reports = inner.splitter.borrow_mut().push(&bytes[..n]);
            for report in reports {
                self.report(&report);
            }
        }
        self.watch_echo();
        // A moment after a prompt's report: the prompt itself is then drawn and readline reads.
        let settled = inner.ready.get()
            && inner
                .ready_since
                .get()
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(80));
        if !settled {
            return;
        }
        self.speak();
        if !self.at_prompt() {
            inner.owed.set(true);
            return;
        }
        // bash has the terminal back before it reads again: type only after the prompt's report
        if inner.owed.get() {
            return;
        }
        let mut line = inner.line.borrow_mut();
        if let Line::Queued(text) = &*line {
            let text = text.clone();
            // End of line, then erase to its start: whatever was half typed goes.
            inner
                .term
                .feed_child(format!("\x05\x15{text}\r").as_bytes());
            *line = Line::Running(text);
            inner.ready_since.set(None);
        }
    }

    fn report(&self, report: &Report) {
        let inner = &self.0;
        let typed = match &*inner.line.borrow() {
            Line::Running(t) => Some(t.clone()),
            _ => None,
        };
        let mut last = inner.history.get();
        let kind = channel::classify(report, &mut last, typed.as_deref());
        inner.history.set(last);
        inner.ready.set(true);
        inner.ready_since.set(Some(Instant::now()));
        inner.owed.set(false);
        match kind {
            Kind::Ours(code) => {
                *inner.line.borrow_mut() = Line::None;
                (inner.events)(Event::Ended { code, ours: true });
            }
            // While the wizard's line is still on its way, what the user ran is not its business.
            Kind::Users(code) if matches!(*inner.line.borrow(), Line::None) => {
                (inner.events)(Event::Ended { code, ours: false });
            }
            // A prompt, but not from our line: a half typed quote or a `read` took it. It never ran.
            Kind::Users(_) | Kind::Nothing if typed.is_some() => {
                *inner.line.borrow_mut() = Line::None;
                (inner.events)(Event::Ended {
                    code: 130,
                    ours: true,
                });
            }
            Kind::Ready | Kind::Users(_) | Kind::Nothing => {}
        }
    }

    /// Nothing typed shows while a password is asked for: see [`shell::asks_password`].
    fn watch_echo(&self) {
        let shell_pid = self.0.pid.get();
        let now = self.0.term.pty().is_some_and(|pty| {
            let fd = pty.fd().as_raw_fd();
            // SAFETY: a zeroed termios is a valid value to be filled in, and the descriptor is open.
            let mut mode: libc::termios = unsafe { std::mem::zeroed() };
            // SAFETY: as above.
            if unsafe { libc::tcgetattr(fd, &mut mode) } != 0 {
                return false;
            }
            let flag = |f| mode.c_lflag & f != 0;
            shell::asks_password(
                flag(libc::ICANON),
                flag(libc::ECHO),
                flag(libc::ISIG),
                || {
                    // SAFETY: as above.
                    let front = unsafe { libc::tcgetpgrp(fd) };
                    Some(front) != shell_pid && sudo_in(front)
                },
            )
        });
        if now != self.0.password.replace(now) {
            (self.0.events)(Event::Password(now));
        }
    }

    fn speak(&self) {
        let said = std::mem::take(&mut *self.0.said.borrow_mut());
        if said.is_empty() {
            return;
        }
        let term = &self.0.term;
        let prompt =
            self.at_prompt() && matches!(*self.0.line.borrow(), Line::None | Line::Queued(_));
        if prompt {
            // Over the prompt's line, then have readline draw the prompt and what was typed again below.
            term.feed(b"\r\x1b[2K");
        } else if term.cursor_position().0 > 0 {
            term.feed(b"\r\n");
        }
        for text in said {
            let text: String = text
                .chars()
                .filter(|c| !c.is_control() || *c == '\n')
                .collect();
            term.feed(format!("\x1b[0;2m{}\x1b[0m\r\n", text.replace('\n', "\r\n")).as_bytes());
        }
        if prompt {
            term.feed_child(b"\x1b[99~");
        }
    }

    fn exited(&self, status: i32) {
        let inner = &self.0;
        let running = matches!(*inner.line.borrow(), Line::Running(_));
        if running {
            *inner.line.borrow_mut() = Line::None;
        }
        inner.ready.set(false);
        inner.ready_since.set(None);
        inner.pid.set(None);
        let quick = if inner.started.get().elapsed() < Duration::from_secs(1) {
            inner.quick_exits.get() + 1
        } else {
            0
        };
        inner.quick_exits.set(quick);
        if quick < 3 {
            inner
                .term
                .feed(b"\r\n\x1b[0;2mThe shell ended. A new one was started.\x1b[0m\r\n");
            let me = self.clone();
            glib::idle_add_local_once(move || me.start());
        } else {
            inner
                .term
                .feed(b"\r\nThe shell keeps ending. Close and open Foyer Setup.\r\n");
        }
        if running {
            // A wait status; a step cut off by the shell ending never counts as done.
            let code = (status >> 8) & 0xff;
            (inner.events)(Event::Ended {
                code: if code == 0 { 1 } else { code },
                ours: true,
            });
        }
    }

    fn copy_and_paste(&self) {
        let term = &self.0.term;
        let actions = gio::SimpleActionGroup::new();
        let add = |name: &str, run: fn(&vte4::Terminal)| {
            let action = gio::SimpleAction::new(name, None);
            let term = term.downgrade();
            action.connect_activate(move |_, _| {
                if let Some(t) = term.upgrade() {
                    run(&t);
                }
            });
            actions.add_action(&action);
        };
        add("copy", |t| t.copy_clipboard_format(vte4::Format::Text));
        add("paste", |t| t.paste_clipboard());
        add("all", |t| t.select_all());
        term.insert_action_group("term", Some(&actions));
        let menu = gio::Menu::new();
        menu.append(Some("Copy"), Some("term.copy"));
        menu.append(Some("Paste"), Some("term.paste"));
        menu.append(Some("Select all"), Some("term.all"));
        term.set_context_menu_model(Some(&menu));

        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let weak = term.downgrade();
        keys.connect_key_pressed(move |_, key, _, state| {
            let held = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK;
            let Some(term) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            match key {
                gdk::Key::C | gdk::Key::c if state.contains(held) => {
                    term.copy_clipboard_format(vte4::Format::Text);
                }
                gdk::Key::V | gdk::Key::v if state.contains(held) => term.paste_clipboard(),
                // Tab belongs to the shell; Ctrl+Tab leaves the terminal.
                gdk::Key::Tab | gdk::Key::ISO_Left_Tab
                    if state.contains(gdk::ModifierType::CONTROL_MASK) =>
                {
                    let back = state.contains(gdk::ModifierType::SHIFT_MASK);
                    if let Some(root) = term.root() {
                        root.child_focus(if back {
                            gtk4::DirectionType::TabBackward
                        } else {
                            gtk4::DirectionType::TabForward
                        });
                    }
                }
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
        term.add_controller(keys);
    }

    fn links(&self) {
        let term = &self.0.term;
        if let Ok(regex) =
            vte4::Regex::for_match(r#"https?://[^\s<>"'`]+[^\s<>"'`.,;:!?)\]]"#, MULTILINE)
        {
            let tag = term.match_add_regex(&regex, 0);
            term.match_set_cursor_name(tag, "pointer");
        }
        let click = gtk4::GestureClick::new();
        let weak = Rc::downgrade(&self.0);
        click.connect_released(move |_, presses, x, y| {
            let Some(inner) = weak.upgrade() else { return };
            if presses != 1 || inner.term.has_selection() {
                return;
            }
            let link = inner
                .term
                .check_hyperlink_at(x, y)
                .or_else(|| inner.term.check_match_at(x, y).0);
            if let Some(link) = link {
                (inner.events)(Event::Link(link.to_string()));
            }
        });
        term.add_controller(click);
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        // Only the files made above, then the then empty folder.
        let _ = std::fs::remove_file(self.dir.join(HOLD));
        let _ = std::fs::remove_file(self.dir.join("done"));
        let _ = std::fs::remove_file(self.dir.join("bashrc"));
        let _ = std::fs::remove_dir(&self.dir);
    }
}

/// A new folder that only this user can enter.
fn private_dir(env: &[(OsString, OsString)]) -> std::io::Result<PathBuf> {
    let base = env
        .iter()
        .find(|(k, _)| k == "XDG_RUNTIME_DIR")
        .map(|(_, v)| PathBuf::from(v))
        .filter(|p| p.is_dir())
        .unwrap_or_else(std::env::temp_dir);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let dir = base.join(format!("foyer-setup-{}-{stamp:x}", std::process::id()));
    std::fs::DirBuilder::new().mode(0o700).create(&dir)?;
    Ok(dir)
}

fn colours(term: &vte4::Terminal) {
    let c = |hex: &str| gdk::RGBA::parse(hex).unwrap_or(gdk::RGBA::WHITE);
    // Readable on the near-black of the column, the dull ones too.
    let palette = [
        "#3b4046", "#f08a8f", "#a4d636", "#e8b95a", "#7fb4ff", "#d49be8", "#6fd3d3", "#c9cdd1",
        "#7d848c", "#ffa8ac", "#b6e64c", "#ffd27a", "#a6ccff", "#e6b8f5", "#93e6e6", "#ffffff",
    ]
    .map(c);
    let refs: Vec<&gdk::RGBA> = palette.iter().collect();
    term.set_colors(Some(&c("#c9cdd1")), Some(&c("#101112")), &refs);
    term.set_color_cursor(Some(&c("#ffffff")));
}
