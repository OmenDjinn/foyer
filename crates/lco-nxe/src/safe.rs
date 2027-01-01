// SPDX-License-Identifier: GPL-3.0-only
//! The safe screen (9a): what the console shows when NXE cannot start (no files, a start that failed twice in a row, no
//! renderer, a theme that does not compile) and when the safe-mode chord is held. It is compiled into this crate, so it
//! needs no theme file and shows even when the `nxe/` folder is broken or missing.
//!
//! It costs nothing until it is shown: the little Slint source below is compiled on the first `show`. The decisions (which
//! row does what, what a key does, the tail of the log) are Rust's; the Slint only draws the lines it is given.

use lco_themes::loader::block_on;
use slint::winit_030::{WinitWindowAccessor, winit};
use slint_interpreter::{Compiler, ComponentHandle, Value};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

/// What the person chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SafeAct {
    /// start the same theme again (NXE, or the theme the screen is about)
    Retry,
    /// 9b.2: write NXE down as the theme and start again (rows of a theme that is not NXE)
    Nxe,
    /// put NXE's settings file aside, then start NXE again
    Reset,
    /// use the parts that came with Foyer instead of their updates (docs/components.md), then start the same theme again
    Parts,
    /// show the end of the log on the screen (the screen stays)
    Log,
    Quit,
}

/// The rows, top to bottom.
pub const ROWS: [(SafeAct, &str); 4] = [
    (SafeAct::Retry, "Try NXE again"),
    (SafeAct::Reset, "Reset NXE settings and try again"),
    (SafeAct::Log, "Show the log"),
    (SafeAct::Quit, "Quit"),
];

/// 9b.2: the rows when the screen is about a theme that is not NXE: the way back first, so a pad alone gets out.
pub const ROWS_OTHER: [(SafeAct, &str); 4] = [
    (SafeAct::Nxe, "Go back to NXE"),
    (SafeAct::Retry, "Try again"),
    (SafeAct::Log, "Show the log"),
    (SafeAct::Quit, "Quit"),
];

const PARTS: (SafeAct, &str) = (SafeAct::Parts, "Use the parts that came with Foyer");
/// The same two with a row for the parts, before the log: only where one of them was updated.
const WITH_PARTS: [(SafeAct, &str); 5] = [ROWS[0], ROWS[1], PARTS, ROWS[2], ROWS[3]];
const OTHER_WITH_PARTS: [(SafeAct, &str); 5] = [
    ROWS_OTHER[0],
    ROWS_OTHER[1],
    PARTS,
    ROWS_OTHER[2],
    ROWS_OTHER[3],
];

/// The rows of the screen for this theme (`None`: NXE). `parts`: one of the parts is not the one that came with Foyer.
pub fn rows_for(theme: Option<&str>, parts: bool) -> &'static [(SafeAct, &'static str)] {
    match (theme.is_some(), parts) {
        (false, false) => &ROWS,
        (true, false) => &ROWS_OTHER,
        (false, true) => &WITH_PARTS,
        (true, true) => &OTHER_WITH_PARTS,
    }
}

/// The title: NXE's own, or the name of the other theme, which either could not start or was left (the chord).
pub fn heading(s: &Safe) -> String {
    match &s.theme {
        None => "Foyer cannot show NXE".into(),
        Some(n) if s.reason == crate::SAFE_CHORD => format!("{n} was left"),
        Some(n) => format!("{n} could not start"),
    }
}

/// The reason line, with the theme's name when it is not NXE.
pub fn reason_line(s: &Safe) -> String {
    match &s.theme {
        None => s.reason.clone(),
        Some(n) => format!("{n}: {}", s.reason),
    }
}

/// Slint's key texts (`Key.UpArrow` and the like).
const UP: &str = "\u{f700}";
const DOWN: &str = "\u{f701}";
const RETURN: &str = "\n";
const ESCAPE: &str = "\u{1b}";

/// A key on the screen: Up and Down move, Return does the row, Escape tries again.
pub fn on_key(rows: &[(SafeAct, &str)], sel: &mut usize, key: &str) -> Option<SafeAct> {
    match key {
        UP => *sel = sel.saturating_sub(1),
        DOWN => *sel = (*sel + 1).min(rows.len() - 1),
        RETURN => return Some(rows[*sel].0),
        ESCAPE => return Some(SafeAct::Retry),
        _ => {}
    }
    None
}

/// A pad button: the d-pad moves, A does the row, B tries again.
pub fn on_pad(
    rows: &[(SafeAct, &str)],
    sel: &mut usize,
    e: &lco_input::PadEvent,
) -> Option<SafeAct> {
    use lco_input::{Dir, PadEvent};
    match e {
        PadEvent::NavPress(Dir::Up) => on_key(rows, sel, UP),
        PadEvent::NavPress(Dir::Down) => on_key(rows, sel, DOWN),
        PadEvent::Accept => on_key(rows, sel, RETURN),
        PadEvent::Back => on_key(rows, sel, ESCAPE),
        _ => None,
    }
}

/// The last `n` lines of a text.
pub fn tail(text: &str, n: usize) -> String {
    let l: Vec<&str> = text.lines().collect();
    l[l.len().saturating_sub(n)..].join("\n")
}

/// The Slint of the screen. Plain elements only: no standard widgets, no file, no import.
pub const SOURCE: &str = r#"
export component SafeScreen inherits Window {
    in property <string> heading;
    in property <string> intro;
    in property <[string]> lines;
    in property <[string]> rows;
    in property <int> sel;
    in property <string> log;
    callback key(string) -> bool;
    callback pick(int);
    background: #1b1c26;
    title: "Foyer";
    forward-focus: fs;
    fs := FocusScope {
        key-pressed(e) => { if (root.key(e.text)) { accept } else { reject } }
        VerticalLayout {
            padding: 72px;
            spacing: 14px;
            alignment: start;
            Text { text: root.heading; color: #f8f8f2; font-size: 40px; font-weight: 700; }
            Text { text: root.intro; color: #bfc3d9; font-size: 22px; wrap: word-wrap; }
            for l in root.lines : Text { text: l; color: #ff8a8a; font-size: 18px; wrap: word-wrap; }
            Rectangle { height: 8px; }
            for r[i] in root.rows : Rectangle {
                height: 52px;
                background: i == root.sel ? #3a3d55 : transparent;
                border-radius: 6px;
                Text {
                    x: 18px;
                    text: r;
                    color: i == root.sel ? #ffffff : #bfc3d9;
                    font-size: 24px;
                    vertical-alignment: center;
                }
                TouchArea { clicked => { root.pick(i); } }
            }
            Text { text: root.log; color: #8a8fa8; font-size: 14px; wrap: word-wrap; }
        }
    }
}
"#;

/// What the screen is told.
pub struct Safe {
    /// 9b.2: the name of the theme the screen is about when it is not NXE; `None`: NXE
    pub theme: Option<String>,
    /// why the theme is not shown (one line)
    pub reason: String,
    /// one of the parts of Foyer is not the one that came with it
    pub parts: bool,
    /// the log file, whose end "Show the log" shows
    pub log: PathBuf,
    /// window instead of fullscreen
    pub windowed: bool,
    /// the screen to fill (the console's output); empty: where the desktop puts the window
    pub output: String,
}

/// The pad chord (Select and Start held 3 s), kept as a pure state machine so it can be driven in a test. A hold counts
/// only if it began while `ok` (no game running or starting, the console window focused) and it ends when `ok` fails.
#[derive(Default)]
pub struct Chord {
    tracker: lco_themes::panic::PanicTracker,
    select: bool,
    start: bool,
    held: bool,
    began_ok: bool,
}

impl Chord {
    /// The raw state of the two buttons changed.
    pub fn buttons(&mut self, select: bool, start: bool, ok: bool) {
        self.select = select;
        self.start = start;
        let held = select && start;
        if held && !self.held {
            self.began_ok = ok;
        }
        self.held = held;
    }
    /// The pad went away or the reader closed: nothing is held any more.
    pub fn reset(&mut self) {
        self.select = false;
        self.start = false;
        self.held = false;
        self.began_ok = false;
        self.tracker.pad(false, false, std::time::Instant::now());
    }
    /// True once when the hold has lasted 3 s and it counts.
    pub fn tick(&mut self, ok: bool, now: std::time::Instant) -> bool {
        if self.held && !ok {
            self.began_ok = false;
        }
        let on = self.held && self.began_ok && ok;
        self.tracker.pad(on, on, now)
    }
}

/// Keep a log line short and mask what looks like a secret. Keys are found on an ASCII-lowercased copy (same byte length, so
/// its offsets are the line's), and the copy is made again after each mask, so a second secret is found at its true place.
/// After a key blanks and one optional opening quote are skipped; the value then runs to the matching quote (an escaped
/// `\"` does not close it; an unterminated one runs to the end of the line) when one opened, else to whitespace or `&`.
/// After `authorization:` the scheme word and the token after it are masked (the scheme stays visible when it is Bearer,
/// Basic, Token or Digest; a quoted token is masked to its closing quote). A value that already reads `***` is masked again:
/// a real secret can start with `***`.
pub fn clean_line(l: &str) -> String {
    let mut out = l.to_string();
    for k in [
        "token=",
        "token\":",
        "token:",
        "key=",
        "key\":",
        "_key=",
        "_key:",
        "password=",
        "password\":",
        "password:",
        "secret=",
        "secret\":",
        "secret:",
        "authorization:",
        "authorization\":",
        "bearer ",
    ] {
        let mut from = 0;
        loop {
            let low = out.to_ascii_lowercase();
            let Some(i) = low.get(from..).and_then(|t| t.find(k)) else {
                break;
            };
            let after = from + i + k.len();
            let (at, end) = if k.starts_with("authorization") {
                auth_span(&out, after)
            } else {
                value_span(&out, after)
            };
            if end > at {
                out.replace_range(at..end, "***");
                from = at + 3;
            } else {
                from = after.max(end);
            }
        }
    }
    if out.chars().count() > 160 {
        out = out.chars().take(160).collect::<String>() + "...";
    }
    out
}

/// The value after a key at `at`: past blanks and one opening quote, to the matching quote (not an escaped one), or to
/// whitespace or `&` when none opened.
fn value_span(t: &str, mut at: usize) -> (usize, usize) {
    at += t[at..].len() - t[at..].trim_start().len();
    let quote = t[at..].chars().next().filter(|c| *c == '"' || *c == '\'');
    if let Some(q) = quote {
        at += 1;
        let mut chars = t[at..].char_indices();
        while let Some((i, c)) = chars.next() {
            if c == '\\' {
                chars.next();
            } else if c == q {
                return (at, at + i);
            }
        }
        return (at, t.len());
    }
    let end = t[at..]
        .find(|c: char| c.is_whitespace() || c == '&')
        .map_or(t.len(), |e| at + e);
    (at, end)
}

/// The secret after `authorization:`: the token after a known scheme, else the scheme word and the word after it.
fn auth_span(t: &str, after: usize) -> (usize, usize) {
    let w1 = after + (t[after..].len() - t[after..].trim_start().len());
    let e1 = t[w1..]
        .find(char::is_whitespace)
        .map_or(t.len(), |e| w1 + e);
    let w2 = e1 + (t[e1..].len() - t[e1..].trim_start().len());
    let e2 = t[w2..]
        .find(char::is_whitespace)
        .map_or(t.len(), |e| w2 + e);
    let scheme = t[w1..e1].to_ascii_lowercase();
    let known = ["bearer", "basic", "token", "digest"].contains(&scheme.as_str());
    let quoted = |at: usize| t[at..].starts_with(['"', '\'']);
    if known && quoted(w2) {
        value_span(t, w2)
    } else if known {
        (w2, e2)
    } else if quoted(w1) {
        // `"authorization": "Bearer x"`: the whole quoted value
        value_span(t, w1)
    } else if w2 < e2 {
        (w1, e2)
    } else {
        (w1, e1)
    }
}

/// Put the window fullscreen on `output` as soon as its winit window exists (the console's own loop, for this screen).
fn pin_output(
    weak: slint::Weak<slint_interpreter::ComponentInstance>,
    o: String,
) -> Rc<slint::Timer> {
    let tries = Cell::new(0);
    let timer = Rc::new(slint::Timer::default());
    let hold = timer.clone();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(20),
        move || {
            let Some(c) = weak.upgrade() else { return };
            tries.set(tries.get() + 1);
            let found = c.window().with_winit_window(|w: &winit::window::Window| {
                let m = w
                    .available_monitors()
                    .find(|m| m.name().as_deref() == Some(o.as_str()));
                if let Some(m) = m {
                    if w.current_monitor().and_then(|m| m.name()).as_deref() != Some(o.as_str()) {
                        w.set_fullscreen(None);
                        w.set_fullscreen(Some(winit::window::Fullscreen::Borderless(Some(m))));
                    }
                    true
                } else {
                    false
                }
            });
            if found.is_some() || tries.get() > 250 {
                hold.stop();
            }
        },
    );
    timer
}

/// Compile the screen. Errors come back as text (the source is fixed, so only a broken build gets one).
pub fn compile() -> Result<slint_interpreter::ComponentDefinition, String> {
    let r =
        block_on(Compiler::default().build_from_source(SOURCE.into(), PathBuf::from("safe.slint")));
    if r.has_errors() {
        let e: Vec<String> = r.diagnostics().map(|d| d.to_string()).collect();
        return Err(e.join("; "));
    }
    r.component("SafeScreen")
        .ok_or_else(|| "no component SafeScreen".to_string())
}

fn lines_value(l: &[String]) -> Value {
    Value::Model(slint::ModelRc::new(slint::VecModel::from(
        l.iter()
            .map(|t| Value::String(t.as_str().into()))
            .collect::<Vec<_>>(),
    )))
}

/// How long the window may take to be drawn, and to grow or fade in as the desktop lets a new one.
const STANDS: Duration = Duration::from_millis(450);

/// Show the screen and wait for a choice other than "Show the log". The backend is chosen here when nobody did (the console
/// may not have got as far as selecting one).
pub fn show(s: &Safe) -> Result<SafeAct, String> {
    let _ = slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("skia".into())
        .select();
    let def = compile()?;
    let c = match def.create() {
        Ok(c) => c,
        Err(e) => {
            // no Skia window: the software renderer is the last try before quitting
            tracing::error!("safe screen: {e}; trying the software renderer");
            let _ = slint::BackendSelector::new()
                .backend_name("winit".into())
                .renderer_name("software".into())
                .select();
            def.create().map_err(|e| e.to_string())?
        }
    };
    let set = |k: &str, v: Value| {
        let _ = c.set_property(k, v);
    };
    let rows = rows_for(s.theme.as_deref(), s.parts);
    set("heading", Value::String(heading(s).into()));
    set(
        "intro",
        Value::String(
            "Arrows and A to choose, B to try again. Nothing was changed: your settings and games are as they were.".into(),
        ),
    );
    set("lines", lines_value(&[reason_line(s)]));
    set(
        "rows",
        lines_value(&rows.iter().map(|r| r.1.to_string()).collect::<Vec<_>>()),
    );
    set("sel", Value::Number(0.0));
    let chosen: Rc<Cell<Option<SafeAct>>> = Rc::new(Cell::new(None));
    let sel = Rc::new(Cell::new(0usize));
    // one step: what the choice does here (Log shows the end of the log, the rest ends the screen)
    let apply = {
        let weak = c.as_weak();
        let chosen = chosen.clone();
        let log = s.log.clone();
        move |a: SafeAct| {
            if a == SafeAct::Log {
                if let Some(c) = weak.upgrade() {
                    let _ = c.set_property("log", Value::String(log_text(&log, said).into()));
                }
            } else {
                chosen.set(Some(a));
                let _ = slint::quit_event_loop();
            }
        }
    };
    let apply = Rc::new(apply);
    let mark = {
        let weak = c.as_weak();
        let sel = sel.clone();
        move || {
            if let Some(c) = weak.upgrade() {
                let _ = c.set_property("sel", Value::Number(sel.get() as f64));
            }
        }
    };
    let mark = Rc::new(mark);
    {
        let (apply, sel, mark) = (apply.clone(), sel.clone(), mark.clone());
        c.set_callback("key", move |a| {
            let key = match a.first() {
                Some(Value::String(k)) => k.to_string(),
                _ => String::new(),
            };
            let mut at = sel.get();
            let act = on_key(rows, &mut at, &key);
            sel.set(at);
            mark();
            if let Some(act) = act {
                apply(act);
            }
            Value::Bool(act.is_some() || key == UP || key == DOWN)
        })
        .map_err(|e| e.to_string())?;
    }
    {
        let (apply, sel, mark) = (apply.clone(), sel.clone(), mark.clone());
        c.set_callback("pick", move |a| {
            if let Some(Value::Number(i)) = a.first()
                && let Some(r) = rows.get(*i as usize)
            {
                sel.set(*i as usize);
                mark();
                apply(r.0);
            }
            Value::Void
        })
        .map_err(|e| e.to_string())?;
    }
    // the pad: read on its own thread, heard here every 50 ms
    let (tx, rx) = std::sync::mpsc::channel();
    let _reader = lco_input::reader::spawn_with(
        lco_input::reader::ReaderConfig {
            mapping_file: None,
            enumerate_only: false,
            right_stick: None,
            buttons: false,
        },
        tx,
    )
    .map_err(|e| tracing::warn!("safe screen: no controller: {e:?}"))
    .ok();
    let rx = RefCell::new(rx);
    let timer = slint::Timer::default();
    {
        let (apply, sel, mark) = (apply.clone(), sel.clone(), mark.clone());
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(50),
            move || {
                let events: Vec<_> = rx.borrow().try_iter().collect();
                for e in events {
                    let mut at = sel.get();
                    let act = on_pad(rows, &mut at, &e);
                    sel.set(at);
                    mark();
                    if let Some(a) = act {
                        apply(a);
                    }
                }
            },
        );
    }
    let mut _pin = None;
    if s.windowed {
        c.window().set_size(slint::PhysicalSize::new(1280, 720));
    } else {
        c.window().set_fullscreen(true);
        if !s.output.is_empty() {
            _pin = Some(pin_output(c.as_weak(), s.output.clone()));
        }
    }
    c.show().map_err(|e| e.to_string())?;
    // the console before this one may have covered the screen for a look that did not come: that goes once this stands behind it
    slint::Timer::single_shot(STANDS, lco_desktop::entrance::lift);
    slint::run_event_loop().map_err(|e| e.to_string())?;
    let _ = c.hide();
    // the window closed without a choice: the safest thing is to leave
    Ok(chosen.get().unwrap_or(SafeAct::Quit))
}

/// The system's own log of this program, since the PC was started.
const SAID: &str = "journalctl --user -b _COMM=lutris-console";

fn said() -> Result<Vec<u8>, String> {
    let mut words = SAID.split(' ');
    let mut c = std::process::Command::new(words.next().unwrap_or_default());
    c.args(words).args(["-o", "cat", "-n", "40", "--no-pager"]);
    lco_core::trim::run(&mut c, Duration::from_secs(3))
}

/// What "Show the log" shows: the end of the log file when somebody writes one, else of what `said` finds.
fn log_text(p: &Path, said: impl FnOnce() -> Result<Vec<u8>, String>) -> String {
    let (from, text) = match std::fs::read(p) {
        Ok(t) => (p.display().to_string(), t),
        Err(e) => match said() {
            Ok(t) if !t.is_empty() => (SAID.to_string(), t),
            _ => return format!("{}: {e}", p.display()),
        },
    };
    let end: Vec<String> = tail(&String::from_utf8_lossy(&text), 14)
        .lines()
        .map(clean_line)
        .collect();
    format!("{from}\n{}", end.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_compiles_with_no_theme_file_at_all() {
        // no library path, no theme folder: the source stands alone
        let d = compile().expect("compiles");
        assert_eq!(d.name(), "SafeScreen");
        let props: Vec<String> = d.properties().map(|p| p.0).collect();
        for p in ["heading", "intro", "lines", "rows", "sel", "log"] {
            assert!(props.iter().any(|x| x == p), "{p}");
        }
    }

    #[test]
    fn keys_move_the_row_and_do_what_the_row_says() {
        let mut sel = 0;
        assert_eq!(on_key(&ROWS, &mut sel, UP), None);
        assert_eq!(sel, 0, "the top stays");
        assert_eq!(on_key(&ROWS, &mut sel, RETURN), Some(SafeAct::Retry));
        on_key(&ROWS, &mut sel, DOWN);
        assert_eq!(on_key(&ROWS, &mut sel, RETURN), Some(SafeAct::Reset));
        on_key(&ROWS, &mut sel, DOWN);
        assert_eq!(on_key(&ROWS, &mut sel, RETURN), Some(SafeAct::Log));
        for _ in 0..9 {
            on_key(&ROWS, &mut sel, DOWN);
        }
        assert_eq!(on_key(&ROWS, &mut sel, RETURN), Some(SafeAct::Quit));
        assert_eq!(
            on_key(&ROWS, &mut sel, ESCAPE),
            Some(SafeAct::Retry),
            "Escape tries again"
        );
        assert_eq!(on_key(&ROWS, &mut sel, "x"), None);
    }

    fn about(theme: Option<&str>, reason: &str) -> Safe {
        Safe {
            theme: theme.map(String::from),
            reason: reason.into(),
            parts: false,
            log: PathBuf::new(),
            windowed: true,
            output: String::new(),
        }
    }

    #[test]
    fn a_theme_that_is_not_nxe_gets_the_way_back_first_and_its_name() {
        assert_eq!(rows_for(None, false)[0].0, SafeAct::Retry);
        // the row for the parts comes and goes, and the others keep their order
        for theme in [None, Some("Silver")] {
            let mut with: Vec<_> = rows_for(theme, true).to_vec();
            assert_eq!(with.remove(2).0, SafeAct::Parts);
            assert_eq!(with, rows_for(theme, false));
        }
        let r = rows_for(Some("Silver"), false);
        assert_eq!((r[0].0, r[0].1), (SafeAct::Nxe, "Go back to NXE"));
        assert_eq!((r[1].0, r[1].1), (SafeAct::Retry, "Try again"));
        assert!(
            r.iter().all(|x| x.0 != SafeAct::Reset),
            "NXE's reset is not there"
        );
        // the way back is focused first: Return on the first row, B / Escape tries the same theme again
        let mut sel = 0;
        assert_eq!(on_key(r, &mut sel, RETURN), Some(SafeAct::Nxe));
        assert_eq!(on_key(r, &mut sel, ESCAPE), Some(SafeAct::Retry));
        on_key(r, &mut sel, DOWN);
        assert_eq!(on_key(r, &mut sel, RETURN), Some(SafeAct::Retry));
        let mut sel = 0;
        assert_eq!(
            on_pad(r, &mut sel, &lco_input::PadEvent::Accept),
            Some(SafeAct::Nxe)
        );
        let fail = about(Some("Silver"), "it did not compile");
        assert_eq!(heading(&fail), "Silver could not start");
        assert_eq!(reason_line(&fail), "Silver: it did not compile");
        assert_eq!(
            heading(&about(Some("Silver"), crate::SAFE_CHORD)),
            "Silver was left"
        );
        assert_eq!(heading(&about(None, "x")), "Foyer cannot show NXE");
        assert_eq!(reason_line(&about(None, "x")), "x");
    }

    #[test]
    fn the_pad_does_the_same() {
        use lco_input::{Dir, PadEvent};
        let mut sel = 0;
        assert_eq!(
            on_pad(&ROWS, &mut sel, &PadEvent::NavPress(Dir::Down)),
            None
        );
        assert_eq!(
            on_pad(&ROWS, &mut sel, &PadEvent::Accept),
            Some(SafeAct::Reset)
        );
        assert_eq!(
            on_pad(&ROWS, &mut sel, &PadEvent::Back),
            Some(SafeAct::Retry)
        );
        assert_eq!(on_pad(&ROWS, &mut sel, &PadEvent::Guide), None);
    }

    #[test]
    fn the_chord_counts_only_a_hold_that_began_in_a_good_moment() {
        use std::time::{Duration, Instant};
        let t0 = Instant::now();
        let hold = Duration::from_secs(3);
        // began while ok: fires once after 3 s
        let mut c = Chord::default();
        c.buttons(true, true, true);
        assert!(!c.tick(true, t0));
        assert!(c.tick(true, t0 + hold));
        assert!(!c.tick(true, t0 + hold * 2), "once");
        // began while a game ran (not ok), the game ends, the hold goes on: never fires
        let mut c = Chord::default();
        c.buttons(true, true, false);
        assert!(!c.tick(false, t0));
        assert!(!c.tick(true, t0 + hold * 2));
        // began ok, then the window lost focus (not ok), then came back: the hold is void
        let mut c = Chord::default();
        c.buttons(true, true, true);
        assert!(!c.tick(true, t0));
        assert!(!c.tick(false, t0 + Duration::from_secs(1)));
        assert!(!c.tick(true, t0 + hold * 2));
        // a pad that went away mid-hold: reset, nothing fires
        let mut c = Chord::default();
        c.buttons(true, true, true);
        assert!(!c.tick(true, t0));
        c.reset();
        assert!(!c.tick(true, t0 + hold * 2));
        // one button let go and pressed again starts a new hold
        let mut c = Chord::default();
        c.buttons(true, true, true);
        c.tick(true, t0);
        c.buttons(true, false, true);
        c.tick(true, t0 + Duration::from_secs(1));
        c.buttons(true, true, true);
        assert!(!c.tick(true, t0 + Duration::from_secs(2)));
        assert!(c.tick(true, t0 + Duration::from_secs(5)));
    }

    #[test]
    fn log_lines_are_short_and_secrets_are_masked() {
        assert_eq!(clean_line("get ?token=abc123&x=1"), "get ?token=***&x=1");
        assert_eq!(
            clean_line("Authorization: Bearer abcdef ok"),
            "Authorization: Bearer *** ok"
        );
        assert_eq!(clean_line("password=hunter2"), "password=***");
        assert!(
            !clean_line("secret=a key=b").contains('a')
                || clean_line("secret=a key=b") == "secret=*** key=***"
        );
        let long = "x".repeat(400);
        assert_eq!(clean_line(&long).chars().count(), 163);
        assert_eq!(clean_line("plain line"), "plain line");
    }

    #[test]
    fn two_secrets_in_a_line_are_both_masked_and_nothing_panics() {
        // the same key twice, and two keys, the first value shorter than its mask? no: longer
        assert_eq!(
            clean_line("token=abcdefghij&x token=zzz"),
            "token=***&x token=***"
        );
        assert_eq!(
            clean_line("key=a1 token=b2 key=c3"),
            "key=*** token=*** key=***"
        );
        // non-ASCII before and after a key (a lowercase that changes the byte length must not shift anything)
        assert_eq!(
            clean_line("\u{130}stanbul token=s3cret \u{e9}t\u{e9} key=k2 \u{1f600}"),
            "\u{130}stanbul token=*** \u{e9}t\u{e9} key=*** \u{1f600}"
        );
        assert_eq!(clean_line("\u{1f600}key=\u{1f600}x"), "\u{1f600}key=***");
        // odd spacing after the header
        assert_eq!(
            clean_line("Authorization:    BEARER   abc def"),
            "Authorization:    BEARER   *** def"
        );
        assert_eq!(
            clean_line("authorization:\tbearer abc"),
            "authorization:\tbearer ***"
        );
        // a key at the very end of a line
        assert_eq!(clean_line("token="), "token=");
        assert_eq!(clean_line("a key="), "a key=");
        assert_eq!(clean_line("Authorization:"), "Authorization:");
        assert_eq!(
            clean_line("Authorization: bearer "),
            "Authorization: bearer "
        );
    }

    #[test]
    fn generated_lines_never_panic_and_never_keep_a_secret() {
        let parts = [
            "token=",
            "KEY=",
            "Password=",
            "secret=",
            "Authorization:",
            " ",
            "  ",
            "\t",
            "bearer ",
            "Bearer ",
            "&",
            "\"",
            "'",
            "\u{130}",
            "\u{e9}",
            "\u{1f600}",
            "ab",
            "SECRETVALUE",
            "=",
            ":",
            "k",
            "\u{a0}",
        ];
        let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
        for _ in 0..4000 {
            let mut line = String::new();
            for _ in 0..(1 + x % 14) {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                line.push_str(parts[(x % parts.len() as u64) as usize]);
            }
            let c = clean_line(&line);
            assert!(c.chars().count() <= 163, "{line:?}");
        }
        // every form of key with a planted marker as its value: the marker never survives
        let forms = [
            "token=M",
            "token=\"M\"",
            "token='M'",
            "token=\"M with space\"",
            "{\"token\":\"M\"}",
            "{\"token\": \"M\"}",
            "token: M",
            "key=M",
            "{\"key\":\"M\"}",
            "password=M",
            "password=\"M\"",
            "{\"password\":\"M\"}",
            "password: M",
            "secret=M",
            "secret: M",
            "Authorization: Bearer M",
            "Authorization: Basic M",
            "authorization: token M",
            "Authorization: Weird M",
            "Authorization: M",
            "?a=1&token=M&b=2",
            "{\"api_key\":\"M\"}",
            "{\"client_secret\":\"M\"}",
            "{\"secret\":\"M\"}",
            "{\"authorization\":\"Bearer M\"}",
            "api_key=M",
            "api_key: M",
            "token= M",
            "key= M",
            "token=\"a\\\"M\"",
            "{\"token\":\"x\\\"M\"}",
            "Authorization: Bearer \"M with space\"",
            "Bearer \"M with space\"",
            "token=\"M unterminated",
            "token=\u{e9}\u{1f600}M",
            "\u{1f600} key=M",
            "token=***M",
        ];
        for (n, f) in forms.iter().enumerate() {
            for pre in ["", "\u{130}", "x ", "token=a "] {
                let m = format!("MARK{n}X");
                let line = format!("{pre}{} and tail", f.replace('M', &m));
                let c = clean_line(&line);
                assert!(!c.contains(&m), "{line:?} -> {c:?}");
                assert!(c.contains("***"), "{line:?} -> {c:?}");
            }
        }
        assert_eq!(
            clean_line("{\"password\":\"a b\",\"x\":1}"),
            "{\"password\":\"***\",\"x\":1}"
        );
        assert_eq!(
            clean_line("Authorization: Basic dXNlcjpw ok"),
            "Authorization: Basic *** ok"
        );
        // the closing quote is not an escaped one, and what follows the secret stays
        assert_eq!(
            clean_line("{\"token\":\"a\\\"b\",\"x\":1}"),
            "{\"token\":\"***\",\"x\":1}"
        );
        assert_eq!(clean_line("token= abc ok"), "token= *** ok");
        assert_eq!(
            clean_line("Authorization: Bearer \"x y\" ok"),
            "Authorization: Bearer \"***\" ok"
        );
        // a value that starts with *** is a secret too
        assert_eq!(clean_line("token=***real"), "token=***");
        // an unterminated quote masks to the end; multibyte text next to a key survives around it
        assert_eq!(clean_line("token=\"abc def"), "token=\"***");
        assert_eq!(
            clean_line("\u{e9}\u{e9} \"api_key\": \"k\u{e9}y\" \u{1f600}"),
            "\u{e9}\u{e9} \"api_key\": \"***\" \u{1f600}"
        );
    }

    #[test]
    fn the_log_shows_its_end() {
        assert_eq!(tail("a\nb\nc\nd", 2), "c\nd");
        assert_eq!(tail("a", 5), "a");
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("x.log");
        std::fs::write(&f, "one\ntwo\n").unwrap();
        let nothing = || Ok(vec![]);
        assert!(log_text(&f, nothing).ends_with("one\ntwo"));
        let none = t.path().join("none.log");
        assert!(log_text(&none, nothing).contains("none.log"));
        assert!(log_text(&none, || Err("no journal".into())).contains("none.log"));
        // nobody writes a file: the system's log
        let text = log_text(&none, || Ok(b"said\ntoken=abc\n".to_vec()));
        assert_eq!(text, format!("{SAID}\nsaid\ntoken=***"));
    }
}
