//! SCSKiller (the shader pre-compiler) in the console: finding it, reading what it says about each game, running its queue,
//! and everything the Shaders page and the System blade show (Theme API 1.23 `Shaders`). The words are in
//! `shaders_words.rs`; this file is the state and the processes. Nothing here runs when SCSKiller is not found.
//! SPDX-License-Identifier: GPL-3.0-only
use super::mods_menu::word_prompts;
use super::presentmon::NameKeys;
use super::shaders_words::{self as w, Ask, Game, Kind, Line, QItem, Status};
use super::*;
use lco_core::guide_cards::OPEN_GAME;
use lco_core::notices::Told;
use lco_parts::parts::SCSKILLER;
use std::collections::HashSet;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock, mpsc};

/// counts the covers that arrived: a picture that came later is a change for `sig`
static COVER_GEN: AtomicU64 = AtomicU64::new(0);

/// a status read that has not answered by then is killed
const STATUS_LIMIT: Duration = Duration::from_secs(60);
/// the first read after the start (the console has other things to do first)
const FIRST_READ: Duration = Duration::from_secs(20);
/// a queue that closed its output and is not gone by then is killed
const QUIT_LIMIT: Duration = Duration::from_secs(30);
/// The queue's process ends when nothing was left in it, and nothing said to it, for this long: SCSKiller says "idle" only
/// when it is asked, and would stay in memory.
const QUIET: Duration = Duration::from_secs(60);
/// The driver may write its cache for minutes after a compile was stopped, which SCSKiller bounds itself (15 min). One that
/// is still there after this is killed.
const END_LIMIT: Duration = Duration::from_secs(20 * 60);
/// a record/shared change
const CHANGE_LIMIT: Duration = Duration::from_secs(60);

/// the program to run, and whether it is an AppImage (called with `--cli` first)
#[derive(Clone, Debug)]
pub struct Prog {
    pub path: PathBuf,
    pub appimage: bool,
}

fn is_exe(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    p.metadata()
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

fn find_now() -> Option<Prog> {
    // tests: a program of their own, called as it is
    if let Some(p) = std::env::var_os("LCO_SCSKILLER") {
        let p = PathBuf::from(p);
        return is_exe(&p).then_some(Prog {
            path: p,
            appimage: false,
        });
    }
    // the extension (docs/components.md). It is in use only when there is none of the user's own, or the user wants ours
    if let Some(path) =
        lco_parts::parts::known(SCSKILLER).and_then(|k| lco_base::parts::file(SCSKILLER, k.program))
    {
        return Some(Prog {
            path,
            appimage: true,
        });
    }
    if let Some(path) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&path) {
            let p = d.join("scskiller");
            if is_exe(&p) {
                return Some(Prog {
                    path: p,
                    appimage: false,
                });
            }
        }
    }
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let one = home.join(".local/bin/SCSKiller-x86_64.AppImage");
    if is_exe(&one) {
        return Some(Prog {
            path: one,
            appimage: true,
        });
    }
    let mut found: Vec<PathBuf> = std::fs::read_dir(home.join("Applications"))
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            let n = p
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            n.contains("scskiller") && n.ends_with(".appimage") && is_exe(p)
        })
        .collect();
    found.sort_by_key(|p| {
        version_key(
            &p.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        )
    });
    found.pop().map(|path| Prog {
        path,
        appimage: true,
    })
}

/// The numbers of a file name as a version to sort by: "SCSKiller-1.4.10.AppImage" -> [1, 4, 10]
fn version_key(name: &str) -> Vec<u64> {
    name.split(|c: char| !c.is_ascii_digit())
        .filter_map(|t| t.parse().ok())
        .collect()
}

/// An id that may travel on a line of the queue's input or as an argument: no blanks, no control characters, no leading `-`
pub(super) fn id_ok(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && !id.chars().any(|c| c.is_whitespace() || c.is_control())
}

static FOUND: RwLock<Option<Option<Prog>>> = RwLock::new(None);

/// Where SCSKiller is. It is looked for once, and again when the extension was installed, updated or removed (`look_again`).
pub fn program() -> Option<Prog> {
    let known = FOUND.read().unwrap_or_else(|e| e.into_inner()).clone();
    known.unwrap_or_else(look_again)
}

fn look_again() -> Option<Prog> {
    let p = find_now();
    *FOUND.write().unwrap_or_else(|e| e.into_inner()) = Some(p.clone());
    p
}

/// SCSKiller is there (the feature word "shaders")
pub fn available() -> bool {
    program().is_some()
}

fn command(p: &Prog, args: &[&str]) -> Command {
    let mut c = Command::new(&p.path);
    if p.appimage {
        c.arg("--cli");
    }
    c.args(args);
    c.process_group(0);
    c
}

fn kill_group(pid: u32) {
    // SAFETY: a signal to the process group of a child we made; the group id is its pid
    unsafe {
        libc::kill(-(pid as i32), libc::SIGKILL);
    }
}

/// Runs a command to its end with a limit: (exit code, what it printed); the code is -1 when a signal ended it. A command
/// that does not end by the limit is killed (its whole group) and reaped.
fn capture(
    mut cmd: Command,
    input: Option<&str>,
    limit: Duration,
) -> Result<(i32, String), String> {
    cmd.stdin(if input.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    if let (Some(text), Some(mut i)) = (input, child.stdin.take()) {
        let _ = i.write_all(text.as_bytes());
    }
    let mut out = child.stdout.take().ok_or("no output")?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = out.read_to_end(&mut v);
        let _ = tx.send(String::from_utf8_lossy(&v).into_owned());
    });
    let end = Instant::now() + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) if Instant::now() >= end => {
                kill_group(child.id());
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(40)),
            Err(e) => return Err(e.to_string()),
        }
    };
    // a helper that kept the pipe open must not keep us
    let text = rx.recv_timeout(Duration::from_secs(3)).unwrap_or_default();
    match status {
        Some(st) => Ok((st.code().unwrap_or(-1), text)),
        None => Err("timed out".into()),
    }
}

/// what the queue child is
pub(super) struct Queue {
    stdin: Option<ChildStdin>,
    gn: u64,
    /// `quit` was sent: no new work goes to this one
    ending: bool,
    child: Arc<Mutex<std::process::Child>>,
    /// its `idle` event came: it ended on its own account
    idle_seen: bool,
}

/// a finished game of today
#[derive(Clone)]
pub(super) struct Done {
    id: String,
    name: String,
    secs: f64,
    /// why it failed, as a sentence ("": nobody knows); none: it is compiled
    failed: Option<String>,
}

#[derive(Default)]
pub struct Shaders {
    pub(super) started: Cell<bool>,
    pub(super) first_at: Cell<Option<Instant>>,
    pub(super) first_done: Cell<bool>,
    pub(super) status: RefCell<Option<Status>>,
    /// "" | "old" | "failed": why `status` is not (or no longer) read
    pub(super) bad: RefCell<String>,
    pub(super) status_gen: Cell<u64>,
    pub(super) busy: Cell<bool>,
    pub(super) again: Cell<bool>,
    pub(super) tab: Cell<i32>,
    pub(super) cursor_id: RefCell<String>,
    /// the games list as last pushed: row -> game id ("" for a head)
    pub(super) row_ids: RefCell<Vec<String>>,
    pub(super) qcursor_id: RefCell<String>,
    pub(super) waiting_ids: RefCell<Vec<String>>,
    pub(super) setting: Cell<usize>,
    pub(super) queue: RefCell<Option<Queue>>,
    pub(super) next_gen: Cell<u64>,
    pub(super) items: RefCell<Vec<QItem>>,
    pub(super) paused: Cell<bool>,
    pub(super) work_since: RefCell<HashMap<String, Instant>>,
    pub(super) done: RefCell<Vec<Done>>,
    pub(super) pushed: RefCell<HashMap<&'static str, String>>,
    /// the keys of the list in front where they are not the theme's zone's; empty: the zone's
    pub(super) list_prompts: RefCell<Vec<(String, String)>>,
    pub(super) blade_line: RefCell<String>,
    /// covers found on the disk, by game id; a miss is remembered for one status read only (`covers_miss`)
    pub(super) covers: RefCell<HashMap<String, Image>>,
    pub(super) covers_miss: RefCell<HashMap<String, u64>>,
    pub(super) covers_busy: RefCell<HashSet<String>>,
    pub(super) cover_want: RefCell<Vec<(String, u32)>>,
    /// the status is from a read of this run, not from the file of the last one
    pub(super) live: Cell<bool>,
    /// the status says a newer schema than this console knows
    pub(super) newer: Cell<bool>,
    /// the games the user asked for, until the queue is through with them
    pub(super) asked: RefCell<Vec<(String, Ask)>>,
    /// games the user took out of the queue (or stopped): they are not "done"
    pub(super) dropped: RefCell<HashSet<String>>,
    /// counts every word to the queue and every line from it, to tell whether it was quiet
    pub(super) talk: Cell<u64>,
    /// games a record/shared change is running for
    pub(super) changing: RefCell<HashSet<String>>,
    pub(super) done_day: Cell<i64>,
    /// 1.28: a game's own page over the list
    pub(super) game: super::shaders_game::GamePage,
}

const DRIVER_ASK: &str = "ask";
const DRIVER_NOW: &str = "now";
const DRIVER_NEVER: &str = "never";

pub(super) fn st(f: &[(&str, Value)]) -> Value {
    Value::Struct(Struct::from_iter(
        f.iter().map(|(k, v)| (k.to_string(), v.clone())),
    ))
}

/// what a value says, to tell whether a member changed (a picture counts for its tag)
pub(super) fn sig(v: &Value) -> String {
    use slint::Model;
    match v {
        Value::String(t) => format!("s{t};"),
        Value::Number(x) => format!("n{x};"),
        Value::Bool(x) => format!("b{x};"),
        Value::Image(i) => format!(
            "i{}x{}g{};",
            i.size().width,
            i.size().height,
            COVER_GEN.load(Ordering::Relaxed)
        ),
        Value::Model(m) => {
            let mut o = String::from("[");
            for i in 0..m.row_count() {
                if let Some(r) = m.row_data(i) {
                    o += &sig(&r);
                }
            }
            o + "]"
        }
        Value::Struct(t) => {
            let mut o = String::from("{");
            for (k, v) in t.iter() {
                o += &format!("{k}={}", sig(v));
            }
            o + "}"
        }
        _ => "?;".into(),
    }
}

fn strs(v: &[String]) -> Value {
    rows(v.iter().map(|t| s(t)).collect())
}

impl Live {
    // ---- settings kept by NXE
    fn shaders_policy(&self) -> &'static str {
        match self
            .set
            .borrow()
            .get("shaders-driver-update")
            .and_then(|v| v.as_str())
        {
            Some(DRIVER_NOW) => DRIVER_NOW,
            Some(DRIVER_NEVER) => DRIVER_NEVER,
            _ => DRIVER_ASK,
        }
    }
    fn shaders_asked_driver(&self) -> String {
        self.set
            .borrow()
            .get("shaders-asked-driver")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    }

    /// The extension was installed, updated or removed: the page and its tile come, go, or show what the new one says.
    pub(super) fn shaders_look_again(self: &Rc<Live>) {
        let before = program().map(|p| p.path);
        let now = look_again().map(|p| p.path);
        let sh = &self.shaders;
        if now.is_some() {
            // (a new version may lie behind the same path)
            if sh.first_done.get() {
                self.shaders_refresh();
            }
            return;
        }
        if before.is_none() && !sh.started.get() {
            return;
        }
        sh.started.set(false);
        sh.first_done.set(false);
        sh.first_at.set(None);
        sh.live.set(false);
        *sh.status.borrow_mut() = None;
        sh.pushed.borrow_mut().clear();
        self.put("Shaders", "available", b(false));
    }

    /// Something is made ready, or waits to be: no other version of it now.
    pub(super) fn shaders_at_work(&self) -> bool {
        self.shaders.queue.borrow().is_some() || !self.shaders.changing.borrow().is_empty()
    }

    // ---- the once-a-second tick
    pub(super) fn shaders_tick(self: &Rc<Live>) {
        let sh = &self.shaders;
        if !available() {
            return;
        }
        if !sh.started.get() {
            sh.started.set(true);
            self.put("Shaders", "available", b(true));
            self.shaders_load_cache();
            // tests do not wait twenty seconds
            let wait = if std::env::var_os("LCO_SCSKILLER").is_some() {
                Duration::from_secs(1)
            } else {
                FIRST_READ
            };
            sh.first_at.set(Some(Instant::now() + wait));
            self.shaders_push();
            self.channels();
        }
        if !sh.first_done.get()
            && let Some(at) = sh.first_at.get()
            && Instant::now() >= at
        {
            sh.first_done.set(true);
            self.shaders_refresh();
        }
        self.shaders_driver_check();
    }

    // ---- reading `status --json`
    fn shaders_load_cache(&self) {
        // the file of the last run is read off the event loop; a read that came first is not overwritten
        std::thread::spawn(|| {
            let s = std::fs::read_to_string(cache_file())
                .ok()
                .and_then(|t| w::parse_status(&t).ok());
            if let Some(s) = s {
                post(move |h| {
                    let sh = &h.shaders;
                    if sh.status.borrow().is_none() {
                        *sh.status.borrow_mut() = Some(s);
                        sh.status_gen.set(sh.status_gen.get() + 1);
                        h.shaders_push();
                        h.channels();
                    }
                });
            }
        });
    }
    /// The page opened, a game ended, a compile ended: SCSKiller is asked again (one read at a time).
    pub(super) fn shaders_refresh(self: &Rc<Live>) {
        let Some(prog) = program() else {
            return;
        };
        let sh = &self.shaders;
        if sh.busy.get() {
            sh.again.set(true);
            return;
        }
        sh.busy.set(true);
        std::thread::spawn(move || {
            // whatever happens in here, the answer is posted: a panic must not leave the page waiting for ever
            let r = std::panic::catch_unwind(|| {
                let r = match capture(command(&prog, &["status", "--json"]), None, STATUS_LIMIT) {
                    Ok((0, t)) => match w::parse_status(&t) {
                        Ok(s) => Ok((t, s)),
                        Err(_) => Err("old"),
                    },
                    // exit 2: the program does not know `--json`
                    Ok((2, _)) => Err("old"),
                    // a crash, a missing FUSE, a lock: not a reason to say it needs updating
                    Ok(_) | Err(_) => Err("failed"),
                };
                if let Ok((t, _)) = &r {
                    let p = cache_file();
                    if let Some(d) = p.parent() {
                        let _ = std::fs::create_dir_all(d);
                    }
                    let _ = std::fs::write(&p, t);
                }
                r.map(|(_, s)| s)
            })
            .unwrap_or(Err("failed"));
            post(move |h| h.shaders_read_done(r));
        });
    }
    fn shaders_read_done(self: &Rc<Live>, r: Result<Status, &'static str>) {
        let sh = &self.shaders;
        sh.busy.set(false);
        match r {
            Ok(s) => {
                sh.newer.set(s.schema > 1);
                *sh.status.borrow_mut() = Some(s);
                sh.bad.borrow_mut().clear();
                sh.live.set(true);
                sh.status_gen.set(sh.status_gen.get() + 1);
                self.parts_worked(SCSKILLER);
                self.shaders_game_check();
            }
            Err(why) => {
                tracing::warn!("shaders: SCSKiller's status could not be read ({why})");
                *sh.bad.borrow_mut() = why.into();
                self.parts_failed(SCSKILLER, "it did not say what it knows of the games");
            }
        }
        self.shaders_push();
        self.channels();
        if sh.again.replace(false) {
            self.shaders_refresh();
        }
    }

    // ---- what a game of SCSKiller is in the library
    pub(super) fn shaders_library(&self) -> (HashMap<u32, String>, NameKeys) {
        let rows = self.rows.borrow();
        let mut steam = HashMap::new();
        for r in rows.iter() {
            if (r.runner == "steam" || r.service == "steam")
                && let Ok(a) = r.appid.trim().parse::<u32>()
            {
                steam.entry(a).or_insert_with(|| r.id.to_string());
            }
        }
        (
            steam,
            NameKeys::of(rows.iter().map(|r| (r.id, r.name.as_str()))),
        )
    }
    pub(super) fn shaders_key(
        g: &Game,
        steam: &HashMap<u32, String>,
        names: &NameKeys,
    ) -> Option<String> {
        let by_name = || names.key_of(&g.name);
        if let Some(rest) = g.id.strip_prefix("steam:") {
            let mut parts = rest.split(':');
            let appid = parts.next().and_then(|a| a.parse::<u32>().ok());
            let suffixed = parts.next().is_some();
            let by_id = || appid.and_then(|a| steam.get(&a).cloned());
            return if suffixed {
                by_name().or_else(by_id)
            } else {
                by_id().or_else(by_name)
            };
        }
        if let Some(n) = g.id.strip_prefix("lutris:")
            && names.has(n)
        {
            return Some(n.to_string());
        }
        by_name()
    }
    fn shaders_key_of(&self, id: &str) -> Option<String> {
        let (steam, names) = self.shaders_library();
        let status = self.shaders.status.borrow();
        let g = status.as_ref()?.games.iter().find(|g| g.id == id)?;
        Self::shaders_key(g, &steam, &names)
    }
    /// (picture, has art, generated tile, initial) of a game of SCSKiller
    pub(super) fn shaders_art(&self, g: &Game, key: Option<&str>) -> (Value, bool, bool, String) {
        let initial = lco_core::guide::initial(&g.name);
        if let Some(k) = key
            && let Some(v) = self.values.borrow().get(k)
        {
            let gn = field(v, "tile-generated") == b(true);
            return (field(v, "tile"), true, gn, initial);
        }
        // not in the library: the Steam cover, when it is on the disk (a worker looks and decodes; see `shaders_fetch_covers`)
        let sh = &self.shaders;
        if let Some(i) = sh.covers.borrow().get(&g.id) {
            return (Value::Image(i.clone()), true, false, initial);
        }
        let appid =
            g.id.strip_prefix("steam:")
                .and_then(|r| r.split(':').next())
                .and_then(|a| a.parse::<u32>().ok());
        if let Some(a) = appid {
            let missed = sh.covers_miss.borrow().get(&g.id) == Some(&sh.status_gen.get());
            if !missed
                && !sh.covers_busy.borrow().contains(&g.id)
                && !sh.cover_want.borrow().iter().any(|(i, _)| *i == g.id)
            {
                sh.cover_want.borrow_mut().push((g.id.clone(), a));
            }
        }
        (Value::Image(clear()), false, false, initial)
    }
    /// Covers that were asked for while the members were made are looked up and decoded on a thread of their own, and
    /// put in when they are ready. A game without one is looked for again at the next status read.
    fn shaders_fetch_covers(&self) {
        let sh = &self.shaders;
        let want = std::mem::take(&mut *sh.cover_want.borrow_mut());
        if want.is_empty() {
            return;
        }
        let gen_at = sh.status_gen.get();
        for (id, _) in &want {
            sh.covers_busy.borrow_mut().insert(id.clone());
        }
        std::thread::spawn(move || {
            let home = std::env::var_os("HOME").map(PathBuf::from);
            let roots = home
                .as_deref()
                .map(lco_core::steam_names::roots)
                .unwrap_or_default();
            let found: Vec<(String, Option<(u32, u32, Vec<u8>)>)> = want
                .into_iter()
                .map(|(id, a)| {
                    let px = lco_core::steam_names::cover_in(&roots, a)
                        .filter(|p| p.is_file())
                        .and_then(|p| image::open(p).ok())
                        .map(|i| {
                            let i = i.to_rgba8();
                            let (w, h) = i.dimensions();
                            (w, h, i.into_raw())
                        });
                    (id, px)
                })
                .collect();
            post(move |h| {
                let sh = &h.shaders;
                let mut any = false;
                for (id, px) in found {
                    sh.covers_busy.borrow_mut().remove(&id);
                    match px {
                        Some((w, hh, raw)) => {
                            let img = Image::from_rgba8(
                                SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&raw, w, hh),
                            );
                            sh.covers.borrow_mut().insert(id, img);
                            any = true;
                        }
                        None => {
                            sh.covers_miss.borrow_mut().insert(id, gen_at);
                        }
                    }
                }
                if any {
                    COVER_GEN.fetch_add(1, Ordering::Relaxed);
                    h.shaders_push();
                }
            });
        });
    }

    // ---- the words of the page
    fn shaders_policy_words(p: &str) -> &'static str {
        match p {
            DRIVER_NOW => "Compile them at once",
            DRIVER_NEVER => "Do nothing",
            _ => "Ask me",
        }
    }

    /// Everything the Shaders global says right now.
    fn shaders_members(&self) -> Vec<(&'static str, Value, Option<String>)> {
        let sh = &self.shaders;
        let status = sh.status.borrow();
        let bad = sh.bad.borrow().clone();
        let tab = sh.tab.get();
        let mut m: Vec<(&'static str, Value, Option<String>)> = Vec::new();
        let mut put = |k: &'static str, v: Value| m.push((k, v, None));
        let state = match (&*status, bad.as_str()) {
            (_, "old") => "old",
            (_, "failed") => "failed",
            (Some(_), _) => "ok",
            (None, _) => "",
        };
        let state_text = match state {
            _ if sh.newer.get() && state == "ok" => {
                "Foyer is older than this SCSKiller, so some of what it shows may be missing."
            }
            "old" => "SCSKiller needs updating before Foyer can show your games here.",
            "failed" => "SCSKiller did not answer. Try again in a moment.",
            _ => "",
        };
        put("state", s(state));
        put("state-text", s(state_text));
        put("tab", n(f64::from(tab)));
        put(
            "tabs",
            strs(&["Games".into(), "Queue".into(), "Settings".into()]),
        );
        let now_secs = super::presentmon::unix_now();
        let year = w::year_of(now_secs);
        let (steam, names) = self.shaders_library();

        // the top line and the settings tab
        let gpu_line = match &*status {
            Some(st) => {
                let mut parts = Vec::new();
                if !st.gpu_name.is_empty() {
                    parts.push(w::gpu_short(&st.gpu_name));
                }
                if !st.driver.is_empty() {
                    parts.push(format!("driver {}", st.driver));
                }
                let total: u64 = st.games.iter().filter_map(|g| g.cache_bytes).sum();
                if total > 0 {
                    parts.push(format!("{} compiled", w::bytes_text(total)));
                }
                parts.join(" \u{b7} ")
            }
            None => String::new(),
        };
        put("gpu-line", s(&gpu_line));
        let program_line = program()
            .map(|p| p.path.display().to_string())
            .unwrap_or_default();
        let version = status
            .as_ref()
            .map(|s| s.version.clone())
            .filter(|v| !v.is_empty() && !v.starts_with("0.0.0"));
        put(
            "version-line",
            s(&match version {
                Some(v) => format!("SCSKiller {v} \u{b7} {program_line}"),
                None => format!("SCSKiller \u{b7} {program_line}"),
            }),
        );
        let policy = self.shaders_policy();
        put(
            "settings",
            rows(vec![st_switch(
                "driver",
                "After a graphics driver update",
                Self::shaders_policy_words(policy),
                "",
                true,
            )]),
        );

        // ---- games tab
        let mut games: Vec<&Game> = status
            .as_ref()
            .map(|s| s.games.iter().collect())
            .unwrap_or_default();
        games.sort_by(|a, b| {
            (w::section(a.kind).0, a.name.to_lowercase())
                .cmp(&(w::section(b.kind).0, b.name.to_lowercase()))
        });
        let mut list: Vec<Value> = Vec::new();
        let mut ids: Vec<String> = Vec::new();
        let mut last_head = 255u8;
        for g in &games {
            let (order, head) = w::section(g.kind);
            if order != last_head {
                last_head = order;
                let count = games
                    .iter()
                    .filter(|o| w::section(o.kind).0 == order)
                    .count();
                list.push(st(&[
                    ("kind", s("head")),
                    ("id", s("")),
                    ("name", s(head)),
                    ("side-text", s(&count.to_string())),
                    ("state", s("")),
                    ("art", Value::Image(clear())),
                    ("has-art", b(false)),
                    ("initial", s("")),
                    ("tile-generated", b(false)),
                    ("dim", b(false)),
                ]));
                ids.push(String::new());
            }
            let key = Self::shaders_key(g, &steam, &names);
            let (art, has, gn, initial) = self.shaders_art(g, key.as_deref());
            list.push(st(&[
                ("kind", s("game")),
                ("id", s(&g.id)),
                ("name", s(&g.name)),
                ("side-text", s(&w::side_text(g))),
                ("state", s(w::dot(g.kind))),
                ("art", art),
                ("has-art", b(has)),
                ("initial", s(&initial)),
                ("tile-generated", b(gn)),
                ("dim", b(matches!(g.kind, Kind::Unsupported | Kind::Other))),
            ]));
            ids.push(g.id.clone());
        }
        // the cursor: the game it stood on, else the first game
        let mut cur = ids
            .iter()
            .position(|i| !i.is_empty() && *i == *sh.cursor_id.borrow());
        if cur.is_none() {
            cur = ids.iter().position(|i| !i.is_empty());
        }
        let cur_game = cur.and_then(|i| games.iter().find(|g| g.id == ids[i]).copied());
        let game_total = ids.iter().filter(|i| !i.is_empty()).count();
        *sh.row_ids.borrow_mut() = ids.clone();
        put("rows", rows(list));
        put(
            "cursor",
            n(if tab == 0 {
                cur.map_or(-1.0, |i| i as f64)
            } else {
                -1.0
            }),
        );
        put(
            "position-text",
            s(&match cur {
                Some(i) if tab == 0 => format!(
                    "{} of {}",
                    ids[..=i].iter().filter(|x| !x.is_empty()).count(),
                    game_total
                ),
                _ => String::new(),
            }),
        );
        put(
            "empty-text",
            s(&if game_total > 0 {
                String::new()
            } else if !state_text.is_empty() {
                state_text.to_string()
            } else if status.is_some() {
                "SCSKiller found no games to compile yet.".to_string()
            } else {
                "Looking at your games\u{2026}".to_string()
            }),
        );

        // the game in front
        let mut dtag = None;
        if let Some(g) = cur_game {
            let key = Self::shaders_key(g, &steam, &names);
            let (art, has, gn, initial) = self.shaders_art(g, key.as_deref());
            dtag = Some(format!("{}:{has}", g.id));
            m_push(&mut m, "detail-art", art, dtag.clone());
            let mut put = |k: &'static str, v: Value| m.push((k, v, None));
            put("has-detail", b(true));
            put("detail-name", s(&g.name));
            put("detail-has-art", b(has));
            put("detail-initial", s(&initial));
            put("detail-tile-generated", b(gn));
            put("detail-lines", strs(&detail_lines(g, year)));
            put("detail-chips", rows(detail_chips(g)));
            put("detail-cards", rows(detail_cards(g)));
            put("detail-text", s(&w::paragraph(g)));
            let failed = self.shaders_failed_why(&g.id);
            put(
                "detail-note",
                s(&failed.map_or_else(|| w::refused_note(g), |why| w::failed_text(&why))),
            );
            put("detail-switches", rows(detail_switches(g)));
            let queued = (self.shaders_list().iter())
                .find(|i| i.game == g.id && !i.finished())
                .map(|i| i.working());
            let can = key.is_some() && queued.is_none();
            put("can-play", b(can));
            put("play-text", s(if can { "Play" } else { "" }));
            if let Some(working) = queued {
                put(
                    "detail-note",
                    s(if working {
                        "Compiling now: play it when it's done."
                    } else {
                        "Waiting in the queue: play it when it's compiled."
                    }),
                );
            }
            // Y does nothing while the game waits in the queue or compiles
            put(
                "compile-text",
                s(if queued.is_some() {
                    ""
                } else {
                    w::compile_text(g.kind)
                }),
            );
        } else {
            let mut put = |k: &'static str, v: Value| m.push((k, v, None));
            put("has-detail", b(false));
            put("detail-name", s(""));
            put("detail-has-art", b(false));
            put("detail-initial", s(""));
            put("detail-tile-generated", b(false));
            put("detail-lines", rows(vec![]));
            put("detail-chips", rows(vec![]));
            put("detail-cards", rows(vec![]));
            put("detail-text", s(""));
            put("detail-note", s(""));
            put("detail-switches", rows(vec![]));
            put("can-play", b(false));
            put("play-text", s(""));
            put("compile-text", s(""));
            m_push(
                &mut m,
                "detail-art",
                Value::Image(clear()),
                Some("none".into()),
            );
        }
        let _ = dtag;

        // ---- queue tab
        let items = self.shaders_list();
        let paused = sh.paused.get();
        let pending: Vec<&QItem> = items.iter().filter(|i| !i.finished()).collect();
        let now = items.iter().find(|i| i.working());
        let game_of = |id: &str| {
            status
                .as_ref()
                .and_then(|s| s.games.iter().find(|g| g.id == id))
        };
        let mut put = |k: &'static str, v: Value| m.push((k, v, None));
        put("paused", b(paused));
        let mut now_art = None;
        if let Some(it) = now {
            let g = game_of(&it.game);
            let name = g.map(|g| g.name.clone()).unwrap_or_else(|| it.game.clone());
            let pos = pending.iter().position(|p| p.game == it.game).unwrap_or(0) + 1;
            put("has-now", b(true));
            put("now-head", s("NOW COMPILING"));
            put("now-count", s(&format!("{pos} of {}", pending.len())));
            put("now-name", s(&name));
            let frac = it.fraction();
            put("now-progress", n(frac.map_or(-1.0, f64::from)));
            put(
                "now-percent-text",
                s(&frac
                    .map(|f| format!("{}%", (f * 100.0).floor() as u32))
                    .unwrap_or_default()),
            );
            put(
                "now-left-text",
                s(&if paused || it.paused() {
                    "paused".to_string()
                } else {
                    it.eta_seconds.map(w::left_text).unwrap_or_default()
                }),
            );
            put("now-cards", rows(now_cards(it, g)));
            let why = it.why();
            put(
                "now-note",
                s(why
                    .as_deref()
                    .unwrap_or("Keep the game closed while it compiles.")),
            );
            let art = match g {
                Some(g) => {
                    let key = Self::shaders_key(g, &steam, &names);
                    self.shaders_art(g, key.as_deref())
                }
                None => (
                    Value::Image(clear()),
                    false,
                    false,
                    lco_core::guide::initial(&name),
                ),
            };
            put("now-has-art", b(art.1));
            put("now-initial", s(&art.3));
            put("now-tile-generated", b(art.2));
            now_art = Some((art.0, format!("{}:{}", it.game, art.1)));
        } else {
            put("has-now", b(false));
            put("now-head", s(""));
            put("now-count", s(""));
            put("now-name", s(""));
            put("now-progress", n(-1.0));
            put("now-percent-text", s(""));
            put("now-left-text", s(""));
            put("now-cards", rows(vec![]));
            put("now-note", s(""));
            put("now-has-art", b(false));
            put("now-initial", s(""));
            put("now-tile-generated", b(false));
        }
        let (nart, ntag) = now_art.unwrap_or((Value::Image(clear()), "none".into()));
        m_push(&mut m, "now-art", nart, Some(ntag));
        // the waiting ones (A, X act on the one in front)
        let waiting: Vec<&QItem> = items.iter().filter(|i| i.waiting()).collect();
        let first_number = if now.is_some() { 2 } else { 1 };
        let mut wrows = Vec::new();
        let mut planned = false;
        for (i, it) in waiting.iter().enumerate() {
            let g = game_of(&it.game);
            let name = g.map(|g| g.name.clone()).unwrap_or_else(|| it.game.clone());
            let (art, has, gn, initial) = match g {
                Some(g) => {
                    let key = Self::shaders_key(g, &steam, &names);
                    self.shaders_art(g, key.as_deref())
                }
                None => (
                    Value::Image(clear()),
                    false,
                    false,
                    lco_core::guide::initial(&name),
                ),
            };
            let first = it.eta_seconds.is_none();
            planned |= first;
            wrows.push(st(&[
                ("id", s(&it.game)),
                ("name", s(&name)),
                ("art", art),
                ("has-art", b(has)),
                ("initial", s(&initial)),
                ("tile-generated", b(gn)),
                ("number-text", s(&(first_number + i).to_string())),
                (
                    "side-text",
                    s(&it
                        .eta_seconds
                        .map(w::span_text)
                        .unwrap_or_else(|| "planned first".into())),
                ),
                ("state", s(if first { "first" } else { "waiting" })),
            ]));
        }
        let wids: Vec<String> = waiting.iter().map(|i| i.game.clone()).collect();
        let qcur = wids
            .iter()
            .position(|i| *i == *sh.qcursor_id.borrow())
            .or(if wids.is_empty() { None } else { Some(0) });
        *sh.waiting_ids.borrow_mut() = wids;
        let mut put = |k: &'static str, v: Value| m.push((k, v, None));
        put(
            "waiting-head",
            s(if waiting.is_empty() { "" } else { "WAITING" }),
        );
        put(
            "waiting-count",
            s(&if waiting.is_empty() {
                String::new()
            } else {
                waiting.len().to_string()
            }),
        );
        put("waiting", rows(wrows));
        let done = sh.done.borrow().clone();
        let drows: Vec<Value> = done
            .iter()
            .map(|d| {
                let g = game_of(&d.id);
                let (art, has, gn, initial) = match g {
                    Some(g) => {
                        let key = Self::shaders_key(g, &steam, &names);
                        self.shaders_art(g, key.as_deref())
                    }
                    None => (
                        Value::Image(clear()),
                        false,
                        false,
                        lco_core::guide::initial(&d.name),
                    ),
                };
                let failed = d.failed.is_some();
                let mut side = if failed {
                    "failed".to_string()
                } else {
                    w::took_text(d.secs)
                };
                if let (false, Some(b)) = (failed, g.and_then(|g| g.cache_bytes)) {
                    side += &format!(" \u{b7} {}", w::bytes_text(b));
                }
                st(&[
                    ("id", s(&d.id)),
                    ("name", s(&d.name)),
                    ("art", art),
                    ("has-art", b(has)),
                    ("initial", s(&initial)),
                    ("tile-generated", b(gn)),
                    ("number-text", s("")),
                    ("side-text", s(&side)),
                    ("state", s(if failed { "failed" } else { "done" })),
                ])
            })
            .collect();
        put(
            "done-head",
            s(if done.is_empty() { "" } else { "DONE TODAY" }),
        );
        put(
            "done-count",
            s(&if done.is_empty() {
                String::new()
            } else {
                done.len().to_string()
            }),
        );
        put("done", rows(drows));
        put(
            "queue-note",
            s(if planned {
                "\u{2018}Planned first\u{2019}: SCSKiller works out these games\u{2019} pipelines before it can say how long they take."
            } else {
                ""
            }),
        );
        // SCSKiller takes seconds to start, and minutes to end when the driver still writes what a stopped compile left
        let ask = |k: Ask| now.is_none() && sh.asked.borrow().iter().any(|a| a.1 == k);
        put(
            "queue-empty-text",
            s(if items.is_empty() && done.is_empty() {
                "Nothing is being compiled. Choose a game on the Games tab to compile it."
            } else if ask(Ask::Kept) {
                "SCSKiller is still saving the last compile. The next game starts after that."
            } else if ask(Ask::Told) {
                "SCSKiller is getting ready."
            } else {
                ""
            }),
        );
        let move_text = if waiting.is_empty() {
            ""
        } else {
            "Compile next"
        };
        let pause_text = if paused {
            "Resume"
        } else if items.iter().any(|i| !i.finished()) {
            "Pause"
        } else {
            ""
        };
        let remove_text = if waiting.is_empty() { "" } else { "Remove" };
        put("move-text", s(move_text));
        put("pause-text", s(pause_text));
        put("remove-text", s(remove_text));
        // the queue's keys change with what is in it; an unread page and an empty games list have B alone
        *sh.list_prompts.borrow_mut() = match tab {
            _ if state != "ok" => word_prompts(&[("b", "Back")]),
            0 if game_total == 0 => word_prompts(&[("b", "Back")]),
            1 => word_prompts(&[
                ("a", move_text),
                ("y", pause_text),
                ("x", remove_text),
                ("b", "Back"),
            ]),
            _ => Vec::new(),
        };
        if tab == 1 {
            put("cursor", n(qcur.map_or(-1.0, |i| i as f64)));
        }
        // the cursor member is one: the tab says which list it is in
        m.retain(|(k, _, _)| *k != "cursor");
        let cursor = match tab {
            0 => cur.map_or(-1.0, |i| i as f64),
            1 => qcur.map_or(-1.0, |i| i as f64),
            _ => sh.setting.get() as f64,
        };
        m.push(("cursor", n(cursor), None));

        // ---- the game's own page (1.28)
        self.shaders_game_members(&mut m);

        // ---- the blade
        let (line, progress, alert, count, detail) =
            self.shaders_blade_words(&status, &items, paused, policy, state);
        *sh.blade_line.borrow_mut() = line.clone();
        let mut put = |k: &'static str, v: Value| m.push((k, v, None));
        put("blade-line", s(&line));
        put("blade-progress", n(progress));
        put("blade-alert", b(alert));
        put("blade-count", n(f64::from(count)));
        put("blade-detail", s(&detail));
        m
    }

    /// (line, ring, alert, count, detail) of the System blade
    fn shaders_blade_words(
        &self,
        status: &Option<Status>,
        items: &[QItem],
        paused: bool,
        policy: &str,
        state: &str,
    ) -> (String, f64, bool, i32, String) {
        let game_name = |id: &str| {
            status
                .as_ref()
                .and_then(|s| s.games.iter().find(|g| g.id == id))
                .map(|g| g.name.clone())
                .unwrap_or_else(|| id.to_string())
        };
        if let Some(it) = items.iter().find(|i| i.working()) {
            let more = items.iter().filter(|i| i.waiting()).count();
            let frac = it.fraction();
            let mut d = Vec::new();
            if let Some(f) = frac {
                d.push(format!("{}%", (f * 100.0).floor() as u32));
            }
            if paused || it.paused() {
                d.push("paused".into());
            } else if let Some(e) = it.eta_seconds {
                d.push(w::left_text(e));
            }
            if more > 0 {
                d.push(format!("then {more} more"));
            }
            return (
                format!("Compiling {}", game_name(&it.game)),
                frac.map_or(-1.0, f64::from),
                false,
                0,
                d.join(" \u{b7} "),
            );
        }
        if items.iter().any(|i| i.waiting()) {
            let n = items.iter().filter(|i| i.waiting()).count();
            return (
                format!("{} waiting to compile", w::games_count(n)),
                -1.0,
                false,
                0,
                if paused {
                    "paused".into()
                } else {
                    String::new()
                },
            );
        }
        if state == "old" || state == "failed" {
            let line = if state == "old" {
                "SCSKiller needs updating"
            } else {
                "SCSKiller did not answer"
            };
            return (line.into(), -1.0, false, 0, String::new());
        }
        if let Some(st) = status {
            let changed: Vec<&Game> = st.games.iter().filter(|g| w::driver_changed(g)).collect();
            if !changed.is_empty() && policy != DRIVER_NEVER {
                return (
                    "Driver changed".into(),
                    -1.0,
                    true,
                    changed.len() as i32,
                    format!("{} to compile", w::games_count(changed.len())),
                );
            }
            let kinds: Vec<Kind> = st.games.iter().map(|g| g.kind).collect();
            return (w::compiled_line(&kinds), -1.0, false, 0, String::new());
        }
        let line = match state {
            "old" => "SCSKiller needs updating",
            "failed" => "SCSKiller did not answer",
            _ => "Looking at your games",
        };
        (line.into(), -1.0, false, 0, String::new())
    }

    /// Sends what changed.
    pub(super) fn shaders_push(&self) {
        if !available() || !self.shaders.started.get() {
            return;
        }
        // "done today" is cleared at local midnight
        let day = w::day_number(super::presentmon::unix_now(), local_offset());
        if self.shaders.done_day.replace(day) != day {
            self.shaders.done.borrow_mut().clear();
        }
        let before = self.shaders.blade_line.borrow().clone();
        let members = self.shaders_members();
        self.shaders_fetch_covers();
        for (k, v, tag) in members {
            let sg = tag.unwrap_or_else(|| sig(&v));
            let changed = self.shaders.pushed.borrow().get(k) != Some(&sg);
            if changed {
                self.shaders.pushed.borrow_mut().insert(k, sg);
                self.put("Shaders", k, v);
            }
        }
        let _ = before;
    }
    /// the System blade's line, for the panel (`None`: no blade)
    pub(super) fn shaders_blade(&self) -> Option<String> {
        if !available() {
            return None;
        }
        // the first words before the first push
        let l = self.shaders.blade_line.borrow().clone();
        Some(if l.is_empty() {
            "Looking at your games".into()
        } else {
            l
        })
    }

    // ---- what the theme asks
    pub(super) fn shaders_open(self: &Rc<Live>) {
        if !available() {
            return;
        }
        self.shaders.tab.set(0);
        self.shaders.game.open.set(false);
        self.shaders_push();
        self.shaders_refresh();
    }
    pub(super) fn shaders_set_tab(self: &Rc<Live>, i: i64) {
        self.shaders.tab.set(i.clamp(0, 2) as i32);
        self.shaders_push();
    }
    pub(super) fn shaders_select(self: &Rc<Live>, i: i64) {
        let sh = &self.shaders;
        if sh.game.open.get() {
            self.shaders_game_select(i);
            return;
        }
        match sh.tab.get() {
            0 => {
                let ids = sh.row_ids.borrow().clone();
                let from = ids
                    .iter()
                    .position(|x| !x.is_empty() && *x == *sh.cursor_id.borrow())
                    .map_or(-1, |p| p as i64);
                let step = if i >= from { 1 } else { -1 };
                let mut at = i;
                // a head is stepped over, in the direction of the move
                while at >= 0 && (at as usize) < ids.len() {
                    if !ids[at as usize].is_empty() {
                        *sh.cursor_id.borrow_mut() = ids[at as usize].clone();
                        break;
                    }
                    at += step;
                }
            }
            1 => {
                let w = sh.waiting_ids.borrow().clone();
                if let Some(id) = w.get(i.max(0) as usize) {
                    *sh.qcursor_id.borrow_mut() = id.clone();
                }
            }
            _ => sh.setting.set(0),
        }
        self.shaders_push();
    }

    pub(super) fn shaders_game_in_front(&self) -> Option<Game> {
        // a game's page in front names its own game, whatever the list's cursor says
        if self.shaders.game.open.get()
            && let Some(g) = self.shaders_page_game()
        {
            return Some(g);
        }
        let id = self.shaders.cursor_id.borrow().clone();
        let st = self.shaders.status.borrow();
        let st = st.as_ref()?;
        st.games
            .iter()
            .find(|g| g.id == id)
            .or_else(|| {
                let ids = self.shaders.row_ids.borrow();
                let first = ids.iter().find(|i| !i.is_empty())?;
                st.games.iter().find(|g| g.id == *first)
            })
            .cloned()
    }

    pub(super) fn shaders_act(self: &Rc<Live>, what: &str) {
        if self.shaders_game_act(what) {
            return;
        }
        match what {
            "refresh" => self.shaders_refresh(),
            "compile" => {
                // not again while it waits in the queue or compiles (the hint hides Y then; the key still arrives)
                let queued =
                    |id: &str| super::shaders_game::in_queue(&self.shaders_list(), id).is_some();
                if let Some(g) = self.shaders_game_in_front()
                    && !w::compile_text(g.kind).is_empty()
                    && !queued(&g.id)
                {
                    if self.shaders_compile(&[g.id]) {
                        // from the list the Queue tab shows the work; a game's page stays and its strip shows it
                        if !self.shaders.game.open.get() {
                            self.shaders.tab.set(1);
                        }
                        self.shaders.paused.set(false);
                        self.shaders_push();
                        self.channels();
                    }
                }
            }
            "play" => {
                if let Some(g) = self.shaders_game_in_front() {
                    let (steam, names) = self.shaders_library();
                    // not while it compiles or waits in the queue
                    let list = self.shaders_list();
                    let in_queue = super::shaders_game::in_queue(&list, &g.id).is_some();
                    match Self::shaders_key(&g, &steam, &names) {
                        _ if in_queue => self.toast("It is in the queue: play it when it is compiled."),
                        Some(key) => self.launch(&key),
                        None => self.toast(&format!(
                            "{} is not in Foyer\u{2019}s library, so it cannot be started from here.",
                            g.name
                        )),
                    }
                }
            }
            "toggle:record" => {
                if let Some(g) = self.shaders_game_in_front()
                    && !matches!(g.kind, Kind::Unsupported | Kind::Other)
                    && w::recorder_row(&g).2
                {
                    let verb = if g.recorder_installed {
                        "uninstall"
                    } else {
                        "install"
                    };
                    self.shaders_change(vec!["record".into(), verb.into(), g.id.clone()]);
                }
            }
            "toggle:shared" => {
                if let Some(g) = self.shaders_game_in_front()
                    && !matches!(g.kind, Kind::Unsupported | Kind::Other)
                {
                    let next = w::shared_next(&g);
                    self.shaders_change(vec!["shared".into(), g.id.clone(), next.into()]);
                }
            }
            "pause" => {
                if self.shaders_send(&["pause"], false) {
                    self.shaders.paused.set(true);
                }
                self.shaders_push();
                self.channels();
            }
            "resume" => {
                if self.shaders_send(&["resume"], false) {
                    self.shaders.paused.set(false);
                }
                self.shaders_push();
                self.channels();
            }
            "next" => {
                let id = self.shaders.qcursor_id.borrow().clone();
                let items = self.shaders_list();
                let ids = self.shaders.waiting_ids.borrow().clone();
                let id = if ids.contains(&id) {
                    id
                } else {
                    ids.first().cloned().unwrap_or_default()
                };
                // the index counts the waiting items only, from 0: "next" is the front of them
                if items.iter().any(|i| i.waiting() && i.game == id) && id_ok(&id) {
                    self.shaders_send(&["move", &id, "0"], false);
                }
            }
            "remove" => {
                let id = self.shaders.qcursor_id.borrow().clone();
                let ids = self.shaders.waiting_ids.borrow().clone();
                let id = if ids.contains(&id) {
                    id
                } else {
                    ids.first().cloned().unwrap_or_default()
                };
                if id_ok(&id) {
                    self.shaders_take_out(&id);
                }
            }
            "stop" => {
                // one game's page asks for it, so that game goes and the next one starts. SCSKiller's own "stop" holds the
                // whole queue, and its next "start" takes the stopped game up again before any other
                let items = self.shaders.items.borrow().clone();
                for i in items.iter().filter(|i| i.working() && id_ok(&i.game)) {
                    self.shaders_take_out(&i.game);
                }
            }
            "setting:driver" => {
                let next = match self.shaders_policy() {
                    DRIVER_ASK => DRIVER_NOW,
                    DRIVER_NOW => DRIVER_NEVER,
                    _ => DRIVER_ASK,
                };
                self.keep("shaders-driver-update", toml::Value::String(next.into()));
                self.shaders_push();
                self.channels();
            }
            o => tracing::debug!("shaders: act {o} is not known"),
        }
    }

    // ---- one-shot changes (record, shared hashes, a clear)
    pub(super) fn shaders_change(self: &Rc<Live>, args: Vec<String>) {
        self.shaders_change_in(args, None);
    }
    /// `shaders_change` with `input` typed into SCSKiller: `cache clear` and `record clear` ask once more and take a "y"
    pub(super) fn shaders_change_in(
        self: &Rc<Live>,
        args: Vec<String>,
        input: Option<&'static str>,
    ) {
        let Some(prog) = program() else {
            return;
        };
        // the game id is the word before the last one for `shared`, the last for `record`
        let id = args
            .iter()
            .find(|a| a.contains(':'))
            .cloned()
            .unwrap_or_default();
        if !id_ok(&id) || !self.shaders.changing.borrow_mut().insert(id.clone()) {
            return;
        }
        std::thread::spawn(move || {
            let a: Vec<&str> = args.iter().map(String::as_str).collect();
            // `record` and `shared` ask nothing; a clear asks once and gets its "y"
            let ok = matches!(capture(command(&prog, &a), input, CHANGE_LIMIT), Ok((0, _)));
            post(move |h| {
                h.shaders.changing.borrow_mut().remove(&id);
                if !ok {
                    h.toast("SCSKiller could not change that.");
                }
                h.shaders_refresh();
            });
        });
    }

    /// Runs one SCSKiller command off the UI thread and hands its answer back on it (the game page's `game <id> --json` and
    /// `set`). A panic in here still posts an answer, so the page never waits for ever.
    pub(super) fn shaders_ask(
        self: &Rc<Live>,
        args: Vec<String>,
        limit: Duration,
        then: impl FnOnce(&Rc<Live>, Result<(i32, String), String>) + Send + 'static,
    ) {
        let Some(prog) = program() else {
            return;
        };
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(|| {
                let a: Vec<&str> = args.iter().map(String::as_str).collect();
                capture(command(&prog, &a), None, limit)
            })
            .unwrap_or_else(|_| Err("failed".into()));
            post(move |h| then(h, r));
        });
    }

    // ---- the queue
    fn shaders_ensure_queue(self: &Rc<Live>) -> bool {
        let Some(prog) = program() else {
            return false;
        };
        {
            let q = self.shaders.queue.borrow();
            if let Some(q) = &*q {
                // one that is still ending (or whose input is closed) is alive: no second one beside it
                return !q.ending && q.stdin.is_some();
            }
        }
        let gn = self.shaders.next_gen.get() + 1;
        self.shaders.next_gen.set(gn);
        // SIGPIPE is ignored for the child: when the console ends first, SCSKiller finishes its item and does not
        // die on the first line it prints
        let mut cmd = Command::new("sh");
        cmd.arg("-c")
            .arg(r#"trap '' PIPE; exec "$0" "$@""#)
            .arg(&prog.path);
        if prog.appimage {
            cmd.arg("--cli");
        }
        cmd.args(["queue", "--json"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0);
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("shaders: the queue did not start: {e}");
                self.toast("SCSKiller could not be started.");
                return false;
            }
        };
        let stdin = child.stdin.take();
        let out = child.stdout.take();
        let child = Arc::new(Mutex::new(child));
        *self.shaders.queue.borrow_mut() = Some(Queue {
            stdin,
            gn,
            ending: false,
            child: child.clone(),
            idle_seen: false,
        });
        let reader_child = child.clone();
        std::thread::spawn(move || {
            if let Some(out) = out {
                use std::io::BufRead;
                let mut r = std::io::BufReader::new(out);
                let mut buf = Vec::new();
                loop {
                    buf.clear();
                    // a line that is not UTF-8 is read as far as it can be; only the end or a real error stops
                    match r.read_until(b'\n', &mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {}
                    }
                    let line = String::from_utf8_lossy(&buf).trim_end().to_string();
                    post(move |h| h.shaders_line(gn, &line));
                }
            }
            // the process is over (or closed its output): it is reaped here
            let end = Instant::now() + QUIT_LIMIT;
            loop {
                let done = reader_child
                    .lock()
                    .map(|mut c| matches!(c.try_wait(), Ok(Some(_)) | Err(_)))
                    .unwrap_or(true);
                if done {
                    break;
                }
                if Instant::now() >= end {
                    if let Ok(mut c) = reader_child.lock() {
                        kill_group(c.id());
                        let _ = c.wait();
                    }
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            post(move |h| h.shaders_exited(gn));
        });
        true
    }
    /// Sends one line to the queue; true when it was written. Only `spawn` (adding work) may start a queue; any other
    /// word with no queue running does nothing, and nothing goes to one that is ending.
    fn shaders_send(self: &Rc<Live>, words: &[&str], spawn: bool) -> bool {
        let sh = &self.shaders;
        let exists = sh.queue.borrow().is_some();
        if !exists && !spawn || !self.shaders_ensure_queue() {
            return false;
        }
        let mut q = sh.queue.borrow_mut();
        if let Some(i) = q.as_mut().and_then(|q| q.stdin.as_mut()) {
            let line = words.join(" ") + "\n";
            if i.write_all(line.as_bytes())
                .and_then(|_| i.flush())
                .is_err()
            {
                tracing::warn!("shaders: the queue does not read any more");
                return false;
            }
            sh.talk.set(sh.talk.get() + 1);
            return true;
        }
        false
    }
    /// Adds the games to the queue, starts it and lets it go on when it was paused; true when they are in it. Games that come
    /// while the old queue's process is ending wait for the next one.
    pub(super) fn shaders_compile(self: &Rc<Live>, ids: &[String]) -> bool {
        let ending = (self.shaders.queue.borrow().as_ref()).is_some_and(|q| q.stdin.is_none());
        let mut ok = false;
        for id in ids.iter().filter(|i| id_ok(i)) {
            if !ending && !self.shaders_send(&["add", id], true) {
                continue;
            }
            ok = true;
            // it is tried again: how the last try ended is of no use any more
            (self.shaders.done.borrow_mut()).retain(|d| d.id != *id || d.failed.is_none());
            let mut asked = self.shaders.asked.borrow_mut();
            asked.retain(|a| a.0 != *id);
            asked.push((id.clone(), if ending { Ask::Kept } else { Ask::Told }));
        }
        if ok && !ending {
            // "resume" lifts a pause and nothing more: it does not start a queue that has come to its end
            self.shaders_send(&["resume"], false);
            self.shaders_send(&["start"], false);
        }
        ok
    }
    /// The user takes a game out: SCSKiller stops it if it is at work on it, and goes on with the next one.
    pub(super) fn shaders_take_out(self: &Rc<Live>, id: &str) {
        self.shaders.work_since.borrow_mut().remove(id);
        self.shaders.asked.borrow_mut().retain(|a| a.0 != id);
        if self.shaders_send(&["remove", id], false) {
            self.shaders.dropped.borrow_mut().insert(id.to_string());
        }
        self.shaders_push();
        self.channels();
    }
    /// The queue as the pages show it: with the games that were asked for and that SCSKiller does not list yet.
    pub(super) fn shaders_list(&self) -> Vec<QItem> {
        let mut l = self.shaders.items.borrow().clone();
        let st = self.shaders.status.borrow();
        let estimate = |id: &str| {
            let g = st.as_ref()?.games.iter().find(|g| g.id == id)?;
            g.estimate_seconds
        };
        for (id, _) in (self.shaders.asked.borrow().iter()).filter(|a| a.1 != Ask::Listed) {
            if l.iter().any(|i| i.game == *id && !i.finished()) {
                continue;
            }
            l.push(QItem {
                game: id.clone(),
                stage: "Waiting".into(),
                eta_seconds: estimate(id),
                ..Default::default()
            });
        }
        l
    }
    fn shaders_line(self: &Rc<Live>, gn: u64, line: &str) {
        if self.shaders.queue.borrow().as_ref().map(|q| q.gn) != Some(gn) {
            return;
        }
        match w::parse_queue_line(line) {
            Some(Line::Queue { mut items, .. }) => {
                let again = w::asked(
                    &mut items,
                    &mut self.shaders.asked.borrow_mut(),
                    &self.shaders.dropped.borrow(),
                );
                if again {
                    self.shaders_send(&["start"], false);
                }
                let paused = w::user_holds(self.shaders.paused.get(), &items);
                self.shaders.paused.set(paused);
                self.shaders_items(items);
                let over = self.shaders.items.borrow().iter().all(QItem::finished);
                let talk = self.shaders.talk.get() + 1;
                self.shaders.talk.set(talk);
                if over {
                    let live = Rc::downgrade(self);
                    slint::Timer::single_shot(QUIET, move || {
                        if let Some(h) = live.upgrade()
                            && h.shaders.talk.get() == talk
                        {
                            h.shaders_quiet();
                        }
                    });
                }
            }
            Some(Line::Error(m)) => {
                tracing::warn!("shaders: SCSKiller said: {m}");
                self.toast("SCSKiller reported a problem.");
                // a game it refused is never listed; the line after this one has those it took
                (self.shaders.asked.borrow_mut()).retain(|a| a.1 != Ask::Told);
            }
            Some(Line::Idle) => {
                self.shaders_items(Vec::new());
                self.shaders.paused.set(false);
                if let Some(q) = self.shaders.queue.borrow_mut().as_mut() {
                    q.idle_seen = true;
                }
                self.shaders_end_queue();
            }
            None => {}
        }
    }
    /// Nothing is left to do and nobody has said a word for a while. What was asked for and is not listed even now,
    /// SCSKiller did not take: it says so in its own window only.
    fn shaders_quiet(self: &Rc<Live>) {
        let told: Vec<String> = {
            let mut asked = self.shaders.asked.borrow_mut();
            let l = asked.extract_if(.., |a| a.1 == Ask::Told);
            l.map(|a| a.0).collect()
        };
        for id in &told {
            self.shaders_ended(
                id,
                Some("SCSKiller did not take it. Open SCSKiller to see why.".into()),
            );
        }
        if !told.is_empty() {
            self.shaders_push();
            self.channels();
        }
        self.shaders_end_queue();
    }
    /// A game came to its end: it goes to what was done today. That one failed is told here, and why on its pages.
    fn shaders_ended(self: &Rc<Live>, id: &str, failed: Option<String>) {
        let sh = &self.shaders;
        let name = (sh.status.borrow().as_ref())
            .and_then(|s| s.games.iter().find(|g| g.id == id).map(|g| g.name.clone()))
            .unwrap_or_else(|| id.to_string());
        let since = sh.work_since.borrow_mut().remove(id);
        if failed.is_some() {
            let t = format!("{name} was not compiled");
            let told = Told::of("error", "Shaders", &t);
            let told = match self.shaders_key_of(id) {
                Some(key) => told.opens(OPEN_GAME, &key),
                None => told,
            };
            self.tell_as(&t, "error", told);
        }
        let mut done = sh.done.borrow_mut();
        done.retain(|d| d.id != id);
        done.push(Done {
            id: id.into(),
            name,
            secs: since.map_or(0.0, |t| t.elapsed().as_secs_f64()),
            failed,
        });
    }
    /// Why the last compile of a game failed, when it did since this morning.
    pub(super) fn shaders_failed_why(&self, id: &str) -> Option<String> {
        let done = self.shaders.done.borrow();
        done.iter().find(|d| d.id == id)?.failed.clone()
    }
    /// Nothing is left to compile: the queue's process ends, once the driver has written its cache. What is added until then
    /// waits for a new one (`Ask::Kept`).
    fn shaders_end_queue(&self) {
        let mut q = self.shaders.queue.borrow_mut();
        if let Some(q) = q.as_mut()
            && !std::mem::replace(&mut q.ending, true)
            && let Some(mut i) = q.stdin.take()
        {
            let _ = i.write_all(b"quit\n");
            let _ = i.flush();
            // stdin closes here: the end of the input also ends it
            let child = q.child.clone();
            std::thread::spawn(move || {
                let end = Instant::now() + END_LIMIT;
                loop {
                    std::thread::sleep(Duration::from_secs(1));
                    let Ok(mut c) = child.lock() else { break };
                    if !matches!(c.try_wait(), Ok(None)) {
                        break;
                    }
                    if Instant::now() >= end {
                        kill_group(c.id());
                        let _ = c.wait();
                        break;
                    }
                }
            });
        }
    }
    /// The queue's own report: who is working, who waits; a game that left it after work is done.
    fn shaders_items(self: &Rc<Live>, items: Vec<QItem>) {
        let sh = &self.shaders;
        let old = std::mem::take(&mut *sh.items.borrow_mut());
        let now = Instant::now();
        {
            let mut since = sh.work_since.borrow_mut();
            for i in items.iter().filter(|i| i.working()) {
                // a game that starts again replaces its old row in "done today"
                if !old.iter().any(|o| o.game == i.game && o.working()) {
                    sh.done.borrow_mut().retain(|d| d.id != i.game);
                }
                since.entry(i.game.clone()).or_insert(now);
            }
        }
        let finished = w::ended(&old, &items, &mut sh.dropped.borrow_mut());
        let any_finished = !finished.is_empty();
        for (id, failed) in finished {
            self.shaders_ended(&id, failed);
        }
        *sh.items.borrow_mut() = items;
        self.shaders_push();
        self.channels();
        // each game that was done is in SCSKiller's account of the games now
        if any_finished {
            self.shaders_refresh();
        }
    }
    fn shaders_exited(self: &Rc<Live>, gn: u64) {
        let same = self.shaders.queue.borrow().as_ref().map(|q| q.gn) == Some(gn);
        if !same {
            return;
        }
        let idle_seen = self
            .shaders
            .queue
            .borrow()
            .as_ref()
            .is_some_and(|q| q.idle_seen);
        *self.shaders.queue.borrow_mut() = None;
        let (kept, asked): (Vec<_>, Vec<_>) =
            (self.shaders.asked.take().into_iter()).partition(|a| a.1 == Ask::Kept);
        if !idle_seen {
            // it went without saying it was done: whoever was working, or was not even listed yet, did not finish. (They are
            // taken: to the empty list below they would have come to a good end.)
            let items = self.shaders.items.take();
            let working = items.into_iter().filter(QItem::working).map(|i| i.game);
            let told = asked.into_iter().filter(|a| a.1 == Ask::Told).map(|a| a.0);
            let took_out = self.shaders.dropped.borrow().clone();
            for id in (working.filter(|i| !took_out.contains(i))).chain(told) {
                self.shaders_ended(&id, Some("SCSKiller stopped before it was done.".into()));
            }
        }
        self.shaders_items(Vec::new());
        self.shaders.paused.set(false);
        // what was compiled shows in SCSKiller's own account of the games
        self.shaders_refresh();
        // what was asked for while it was ending
        let kept: Vec<String> = kept.into_iter().map(|a| a.0).collect();
        if self.shaders_compile(&kept) {
            self.shaders_push();
            self.channels();
        }
    }
    /// The console ends: the queue's input closes; the item it started is not cut short. One the user paused would stay in
    /// memory for good, as nobody could let it go on: it stops, and goes on from there the next time.
    pub fn shaders_stop_all(self: &Rc<Live>) {
        let paused = self.shaders.paused.get();
        let stdin = (self.shaders.queue.borrow_mut().as_mut()).and_then(|q| q.stdin.take());
        if let Some(mut i) = stdin
            && paused
        {
            let _ = i.write_all(b"quit\n");
        }
        // what waited for the old process to end is told to a new one now. SCSKiller itself sees to it that no game is
        // compiled twice at once
        let asked = self.shaders.asked.take().into_iter();
        let kept: Vec<String> = asked.filter(|a| a.1 == Ask::Kept).map(|a| a.0).collect();
        if !kept.is_empty() {
            *self.shaders.queue.borrow_mut() = None;
            self.shaders_compile(&kept);
            *self.shaders.queue.borrow_mut() = None;
        }
    }
    /// A game ended: what it recorded or compiled for itself shows in SCSKiller's account
    pub(super) fn shaders_after_game(self: &Rc<Live>) {
        if available() && self.shaders.started.get() {
            self.shaders_refresh();
        }
    }

    // ---- the question after a driver update
    fn shaders_driver_games(&self) -> Vec<Game> {
        self.shaders
            .status
            .borrow()
            .as_ref()
            .map(|s| {
                s.games
                    .iter()
                    .filter(|g| w::driver_changed(g))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }
    fn shaders_driver_check(self: &Rc<Live>) {
        let sh = &self.shaders;
        // the disk copy of the last run is not enough to start work on: a live read of this run is
        if !sh.started.get() || !sh.live.get() || !sh.bad.borrow().is_empty() {
            return;
        }
        let policy = self.shaders_policy();
        if policy == DRIVER_NEVER {
            return;
        }
        let games = self.shaders_driver_games();
        let Some(driver) = games.iter().find_map(w::driver_after) else {
            return;
        };
        if driver == self.shaders_asked_driver() {
            return;
        }
        // nothing is queued or compiling already for them
        let list = self.shaders_list();
        if list.iter().any(|i| games.iter().any(|g| g.id == i.game)) {
            return;
        }
        // the console is in front and nothing else is going on (the same for the question and for "now")
        let free = self.focused.get()
            && self.running_keys().is_empty()
            && !self.attract_on()
            && self.launching.borrow().is_none()
            && self.layers.borrow().is_empty()
            && self.top().route != "splash";
        if !free {
            return;
        }
        if policy == DRIVER_NOW {
            let ids: Vec<String> = games.iter().map(|g| g.id.clone()).collect();
            // asked is marked when the work was queued
            if self.shaders_compile(&ids) {
                self.keep("shaders-asked-driver", toml::Value::String(driver));
            }
            return;
        }
        self.keep("shaders-asked-driver", toml::Value::String(driver));
        let total: f64 = games.iter().filter_map(|g| g.estimate_seconds).sum();
        let mut body = format!(
            "A new graphics driver starts with an empty shader cache, so {} would stutter again until {} compiled",
            w::games_count(games.len()),
            if games.len() == 1 {
                "it is"
            } else {
                "they are"
            }
        );
        if total > 0.0 {
            body += &format!(" ({} in all):", w::span_text(total));
        } else {
            body += ":";
        }
        let mut sorted: Vec<&Game> = games.iter().collect();
        sorted.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        for g in sorted.iter().take(6) {
            body += &format!(
                "\n\u{2022} {}{}",
                g.name,
                g.estimate_seconds
                    .map(|e| format!(", {}", w::span_text(e)))
                    .unwrap_or_default()
            );
        }
        if sorted.len() > 6 {
            body += &format!("\nand {} more", sorted.len() - 6);
        }
        self.ask(
            "shaders-driver",
            "Your graphics driver changed",
            &body,
            &["Compile them now", "Later"],
        );
    }
    pub(super) fn shaders_driver_answered(self: &Rc<Live>) {
        let ids: Vec<String> = self
            .shaders_driver_games()
            .iter()
            .map(|g| g.id.clone())
            .collect();
        if !ids.is_empty() && self.shaders_compile(&ids) {
            self.shaders.tab.set(1);
            self.shaders_push();
        }
    }
}

/// Seconds the local time is ahead of UTC now
pub(super) fn local_offset() -> i64 {
    // SAFETY: localtime_r writes into a zeroed tm we own
    unsafe {
        let t: libc::time_t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return 0;
        }
        tm.tm_gmtoff as i64
    }
}

fn cache_file() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    base.join("lutris-console/shaders/status.json")
}

fn m_push(
    m: &mut Vec<(&'static str, Value, Option<String>)>,
    k: &'static str,
    v: Value,
    tag: Option<String>,
) {
    m.push((k, v, tag));
}

pub(super) fn st_switch(id: &str, label: &str, value: &str, detail: &str, enabled: bool) -> Value {
    st(&[
        ("id", s(id)),
        ("label", s(label)),
        ("value", s(value)),
        ("detail", s(detail)),
        ("enabled", b(enabled)),
    ])
}

fn detail_lines(g: &Game, year: i32) -> Vec<String> {
    let mut first = vec![w::store_label(&g.store)];
    if let Some(e) = g.engine.as_deref().and_then(w::engine_name) {
        first.push(e);
    }
    if let Some(a) = g.api.as_deref() {
        first.push(w::api_name(a));
    }
    first.retain(|t| !t.is_empty());
    let mut out = Vec::new();
    if !first.is_empty() {
        out.push(first.join(" \u{b7} "));
    }
    if let Some(at) = g.warmed_at.as_deref() {
        let day = w::date_text(at, year);
        let lead = if g.kind == Kind::Warmed {
            "Compiled"
        } else {
            "Last compiled"
        };
        let mut l = format!("{lead} {day}");
        if let Some(d) = g.warmed_driver.as_deref() {
            l += &format!(" for driver {d}");
        }
        if !day.is_empty() {
            out.push(l);
        }
    }
    out
}

fn detail_chips(g: &Game) -> Vec<Value> {
    let mut out = Vec::new();
    if let Some(k) = g.known_stutter.as_deref() {
        out.push(st(&[("text", s(&w::stutter_text(k))), ("warn", b(true))]));
    }
    if let Some(a) = g.anti_cheat.as_deref() {
        out.push(st(&[
            ("text", s(&format!("Anti-cheat: {a}"))),
            ("warn", b(true)),
        ]));
    }
    for m in &g.middleware {
        out.push(st(&[("text", s(m)), ("warn", b(false))]));
    }
    out
}

pub(super) fn card(label: &str, value: &str, note: &str) -> Value {
    st(&[("label", s(label)), ("value", s(value)), ("note", s(note))])
}

fn detail_cards(g: &Game) -> Vec<Value> {
    let warm = matches!(g.kind, Kind::Warmed | Kind::Stale);
    let shaders = g.shaders.map(w::thousands).unwrap_or_default();
    let pipelines = g.pipelines.map(w::thousands).unwrap_or_default();
    let pnote = match (warm, g.warm_seconds, g.estimate_seconds) {
        (true, Some(t), _) => format!("compiled in {}", w::took_text(t)),
        (_, _, Some(e)) if g.pipelines.is_some() => format!("{} to compile", w::span_text(e)),
        _ => String::new(),
    };
    let (disk, dnote) = match (g.cache_bytes, g.estimate_bytes) {
        (Some(c), _) if c > 0 => (w::bytes_text(c), "driver cache"),
        (_, Some(e)) if e > 0 => (w::bytes_text(e), "when compiled"),
        _ => (String::new(), ""),
    };
    let last = g.last_play.as_ref().and_then(w::cached_percent);
    vec![
        card(
            "Shaders",
            &shaders,
            if shaders.is_empty() {
                ""
            } else {
                "in its files"
            },
        ),
        card("Pipelines", &pipelines, &pnote),
        card("On disk", &disk, dnote),
        card(
            "Last play",
            &last.map_or("\u{2014}".to_string(), |p| format!("{p}%")),
            &g.last_play
                .as_ref()
                .filter(|_| last.is_some())
                .map_or("not played since".to_string(), w::last_play_note),
        ),
    ]
}

fn detail_switches(g: &Game) -> Vec<Value> {
    if matches!(g.kind, Kind::Unsupported | Kind::Other) {
        return vec![];
    }
    let (value, detail, enabled) = w::recorder_row(g);
    vec![
        st_switch("record", "Record while I play", &value, &detail, enabled),
        st_switch(
            "shared",
            "Shared shader hashes",
            w::shared_value(g),
            "",
            true,
        ),
    ]
}

fn now_cards(it: &QItem, g: Option<&Game>) -> Vec<Value> {
    let (pipes, pnote) = match (it.done, it.total) {
        (Some(d), Some(t)) => (w::thousands(d), format!("of {} this time", w::thousands(t))),
        _ => (
            g.and_then(|g| g.pipelines)
                .map(w::thousands)
                .unwrap_or_default(),
            "this time".to_string(),
        ),
    };
    let disk = g
        .and_then(|g| g.estimate_bytes)
        .map(w::bytes_text)
        .unwrap_or_default();
    let speed = it.per_second.map(w::speed_text).unwrap_or_default();
    let failed = it.failed.map(w::thousands).unwrap_or_default();
    vec![
        card("Pipelines", &pipes, &pnote),
        card(
            "When done",
            &disk,
            if disk.is_empty() { "" } else { "on disk" },
        ),
        card("Speed", &speed, ""),
        card(
            "Refused",
            &failed,
            if failed.is_empty() {
                ""
            } else {
                "by the driver"
            },
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_appimage_sorts_by_version() {
        assert!(version_key("SCSKiller-1.4.10.AppImage") > version_key("SCSKiller-1.4.9.AppImage"));
        assert!(version_key("SCSKiller-2.0.0.AppImage") > version_key("SCSKiller-1.9.9.AppImage"));
    }
    #[test]
    fn ids_for_the_queue_are_plain() {
        assert!(id_ok("steam:123"));
        assert!(id_ok("lutris:900002"));
        assert!(!id_ok(""));
        assert!(!id_ok("-x"));
        assert!(!id_ok("a b"));
        assert!(!id_ok("a\nb"));
    }

    /// The queue's process went without a word while it compiled one game, had not listed another one, and a third waited.
    #[test]
    fn a_game_fails_when_scskiller_dies_at_it() {
        let r = crate::live::captures::tests::rig_on("_golden-api144");
        let sh = &r.live.shaders;
        // a status is "being read" already: no test asks the real SCSKiller
        sh.busy.set(true);
        let mut child = Command::new("true").spawn().unwrap();
        child.wait().unwrap();
        *sh.queue.borrow_mut() = Some(Queue {
            stdin: None,
            gn: 7,
            ending: false,
            child: Arc::new(Mutex::new(child)),
            idle_seen: false,
        });
        let line = r#"{"event":"queue","running":true,"items":[{"game":"steam:1","stage":"Warming"},{"game":"steam:3","stage":"Waiting"}]}"#;
        let Some(Line::Queue { items, .. }) = w::parse_queue_line(line) else {
            panic!("not a queue");
        };
        *sh.items.borrow_mut() = items;
        *sh.asked.borrow_mut() = vec![
            ("steam:1".into(), Ask::Listed),
            ("steam:2".into(), Ask::Told),
        ];
        r.live.shaders_exited(6);
        assert!(sh.queue.borrow().is_some(), "that was an older one");
        r.live.shaders_exited(7);
        assert!(sh.queue.borrow().is_none() && r.live.shaders_list().is_empty());
        let why = |id: &str| r.live.shaders_failed_why(id);
        let stopped = Some("SCSKiller stopped before it was done.".to_string());
        assert_eq!(why("steam:1"), stopped);
        assert_eq!(why("steam:2"), stopped);
        assert_eq!(why("steam:3"), None, "nobody had begun it");
        assert_eq!(sh.done.borrow().len(), 2);
    }

    /// NXE's prompts on the queue name what works on what is in it.
    #[test]
    fn the_queues_prompts_follow_what_is_in_it() {
        use crate::live::own_theme_tests::rig;
        let r = rig(false);
        let l = &r.live;
        *l.shaders.status.borrow_mut() = Some(w::parse_status(r#"{"games":[]}"#).unwrap());
        let said = |tab: i32, line: &str| {
            let items = match w::parse_queue_line(line) {
                Some(Line::Queue { items, .. }) => items,
                _ => Vec::new(),
            };
            *l.shaders.items.borrow_mut() = items;
            l.shaders.tab.set(tab);
            l.shaders_members();
            let p = l.shaders_prompts().unwrap_or_default();
            let p: Vec<String> = p.iter().map(|(k, w)| format!("{k} {w}")).collect();
            p.join(", ")
        };
        assert_eq!(said(1, ""), "b Back");
        let running =
            r#"{"event":"queue","running":true,"items":[{"game":"steam:1","stage":"Warming"}]}"#;
        assert_eq!(said(1, running), "y Pause, b Back");
        let both = r#"{"event":"queue","running":true,"items":[{"game":"steam:1","stage":"Warming"},{"game":"steam:3","stage":"Waiting"}]}"#;
        assert_eq!(said(1, both), "a Compile next, y Pause, x Remove, b Back");
        // a games tab with no game has nothing to open or add
        assert_eq!(said(0, ""), "b Back");
    }

    /// In a theme with a list of notices, that a compile failed leads to the game when the library has it.
    #[test]
    fn a_failed_compile_is_told_with_its_game() {
        use crate::live::own_theme_tests::{Rig, rig, rig_with};
        let told = |r: &Rig, id: &str, list: &str| {
            let games =
                r#"{"games":[{"id":"lutris:7","name":"Blue"},{"id":"steam:1","name":"Green"}]}"#;
            *r.live.rows.borrow_mut() = vec![crate::live::unlocks::tests::game(7, 0, false, false)];
            *r.live.shaders.status.borrow_mut() = Some(w::parse_status(games).unwrap());
            r.live.shaders_ended(id, Some("no driver".into()));
            let Value::Model(m) = r.get("Toasts", list) else {
                panic!("no {list}");
            };
            let t = m.row_data(0).unwrap();
            ["kind", "head", "text", "action", "key"].map(|k| text(&field(&t, k)))
        };
        let r = rig_with(true, "[notices]\nover_games = true");
        let blue = ["error", "Shaders", "Blue was not compiled", OPEN_GAME, "7"];
        assert_eq!(told(&r, "lutris:7", "history"), blue);
        let green = ["error", "Shaders", "Green was not compiled", "", ""];
        assert_eq!(told(&r, "steam:1", "history"), green);
        // everywhere else the words stand alone, as an error
        let plain = ["error", "", "Blue was not compiled", "", ""];
        assert_eq!(told(&rig(false), "lutris:7", "items"), plain);
    }
}
