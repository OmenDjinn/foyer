//! The console's download queue (Theme API 1.30 `Downloads`): the manager of `lco_services::downloads` behind the
//! Downloads page, the System blade, the Settings page "downloads" and the toasts. The words are made here from the
//! manager's records; the engine (aria2) and the files are the manager's. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::downloads as dl;
use lco_core::guide_cards::OPEN_DOWNLOADS;
use lco_core::notices::{self as nt, Told};
use lco_parts::parts::DOWNLOADS;
use lco_services::downloads::{
    AddRequest, Cmd, Engine, EngineState, Manager, Settings, Snapshot, engine,
};
use std::collections::HashMap;

#[derive(Default)]
pub struct Downloads {
    manager: RefCell<Option<Manager>>,
    snap: RefCell<Snapshot>,
    /// the two settings and the folder as the manager has them
    settings: RefCell<Option<Settings>>,
    /// the id of the row in front; "" = none yet
    cursor_id: RefCell<String>,
    /// where that row stood in the list last pushed (a removed row's neighbour takes its place)
    cursor_at: Cell<i32>,
    /// the rows as last pushed: index -> id ("" for a head)
    row_ids: RefCell<Vec<String>>,
    pushed: RefCell<HashMap<&'static str, String>>,
    /// the keys of the row in front, made with its words (`downloads_prompts`)
    prompts: RefCell<Vec<(String, String)>>,
    /// the state each record was last seen in (a change to finished is a toast)
    seen: RefCell<HashMap<String, dl::State>>,
    /// the first snapshot came (what it holds is from before: no toasts for it)
    primed: Cell<bool>,
    /// aria2c is there (looked up on the first push and on `refresh`)
    found: Cell<Option<bool>>,
    blade_line: RefCell<String>,
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

/// Did the copy of the engine that is used now do its work, or fail? `None`: neither, or it was another one: Varia's, or the
/// one from before an update, which goes on until it has nothing to do. `one`: a download ended well.
fn engine_did(
    before: EngineState,
    e: &Engine,
    one: bool,
    used: impl FnOnce() -> Option<PathBuf>,
) -> Option<Result<(), String>> {
    let did = match e.state {
        EngineState::Ok if one => Ok(()),
        EngineState::Failed if before != EngineState::Failed => Err(e.note.clone()),
        _ => return None,
    };
    let ran = e.program.as_ref()?;
    (used().as_ref() == Some(ran)).then_some(did)
}

/// Every download that is under way is paused (and there is one): the one key for all of them resumes.
fn all_paused(rs: &[dl::Record]) -> bool {
    let mut any = false;
    for r in rs.iter().filter(|r| !r.state.finished()) {
        if r.state != dl::State::Paused {
            return false;
        }
        any = true;
    }
    any
}

/// A folder as the pages write it: from the home folder on.
pub(super) fn dir_text(p: &Path) -> String {
    dl::folder_text(p, &home())
}

/// The name a record is shown under: the one its source gave, else the file's name from its url.
pub(super) fn shown_name(r: &dl::Record) -> String {
    if !r.name.is_empty() {
        return r.name.clone();
    }
    // the file's name, never the address (a signed link carries a key in its query)
    dl::file_of_url(&r.url)
}

/// `~/.local/share/lutris-console/downloads.json`: the console's records of what it added
fn registry_path() -> PathBuf {
    lco_core::apps::apps_dir()
        .and_then(|d| d.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| home().join(".local/share/lutris-console"))
        .join("downloads.json")
}

impl Live {
    fn downloads_settings(&self) -> Settings {
        let c = self.shared.share_config();
        Settings {
            simultaneous: dl::simultaneous(c.downloads_simultaneous),
            speed_kbps: c.downloads_speed_kbps,
            folder: dl::folder(&home(), lco_core::apps::downloads_dir().as_deref()),
        }
    }

    /// Start the manager, once. Cheap until something is downloaded: a thread that reads the records file.
    pub(super) fn downloads_start(self: &Rc<Live>) {
        if self.downloads.manager.borrow().is_some() {
            return;
        }
        let settings = self.downloads_settings();
        *self.downloads.settings.borrow_mut() = Some(settings.clone());
        let m = Manager::start(
            settings,
            registry_path(),
            // what the user left unfinished is not a trial run's to go on with
            !self.trial,
            Box::new(|snap| post(move |h| h.downloads_snapshot(snap))),
        );
        *self.downloads.manager.borrow_mut() = Some(m);
    }

    /// The console closes. The manager's thread ends: an engine with nothing to do goes with it, one that still loads
    /// something goes on, and the next run finds it.
    pub(crate) fn downloads_stop(&self) {
        self.downloads.manager.take();
    }

    /// Another version of the engine is used from now on.
    pub(super) fn downloads_other_engine(self: &Rc<Live>) {
        self.downloads.found.set(None);
        if self.downloads.manager.borrow().is_some() {
            self.downloads_send(Cmd::OtherEngine);
        }
        self.downloads_push();
    }

    pub(super) fn downloads_send(self: &Rc<Live>, c: Cmd) {
        self.downloads_start();
        if let Some(m) = self.downloads.manager.borrow().as_ref() {
            m.send(c);
        }
    }

    /// A download for the queue (the browser, Nexus Mods, an extension). The engine starts when none runs.
    #[allow(dead_code)]
    pub(super) fn downloads_add(self: &Rc<Live>, req: AddRequest) {
        // a name for the toast: the request's, else the file's from the address (never the whole address)
        let name = if req.name.is_empty() {
            dl::file_of_url(&req.url)
        } else {
            req.name.clone()
        };
        self.downloads_send(Cmd::Add(req));
        self.toast(&format!("Downloading {name}"));
    }

    /// 1.33: an extension's own records (also from earlier runs).
    pub(super) fn downloads_records_of(&self, owner: &str) -> Vec<dl::Record> {
        self.downloads
            .snap
            .borrow()
            .records
            .iter()
            .filter(|r| r.owner == owner)
            .cloned()
            .collect()
    }
    /// 1.33: a download for an extension, without the per-file toast (the bridge words one for the batch): false when
    /// no engine can be had (aria2c is neither installed with the console nor on the PATH).
    pub(super) fn downloads_add_for(self: &Rc<Live>, req: AddRequest) -> bool {
        if engine::find_binary().is_none() {
            return false;
        }
        self.downloads_send(Cmd::Add(req));
        true
    }
    /// 1.33: an extension cancels one of its own by its address (a finished one stays).
    pub(super) fn downloads_cancel_of(self: &Rc<Live>, owner: &str, url: &str) {
        let id = self
            .downloads
            .snap
            .borrow()
            .records
            .iter()
            .find(|r| r.url == url && r.owner == owner && !r.state.finished())
            .map(|r| r.id.clone());
        if let Some(id) = id {
            self.downloads_send(Cmd::Cancel(id));
        }
    }

    /// The manager's thread saw a change.
    pub(super) fn downloads_snapshot(self: &Rc<Live>, snap: Snapshot) {
        let mut toasts = vec![];
        let mut mods_done = vec![];
        // 1.33: an extension's download ended: it is told (`downloads.done`)
        let mut ended = vec![];
        let primed = self.downloads.primed.replace(true);
        let part = {
            let before = self.downloads.snap.borrow().engine.state;
            let seen = self.downloads.seen.borrow();
            let done = Some(&dl::State::Done);
            let new = |r: &dl::Record| Some(&r.state) == done && seen.get(&r.id) != done;
            let one = primed && snap.records.iter().any(new);
            let used = || engine::find_binary()?.canonicalize().ok();
            engine_did(before, &snap.engine, one, used)
        };
        match part {
            Some(Ok(())) => self.parts_worked(DOWNLOADS),
            Some(Err(why)) => self.parts_failed(DOWNLOADS, &why),
            None => {}
        }
        {
            let d = &self.downloads;
            let mut seen = d.seen.borrow_mut();
            for r in &snap.records {
                let was = seen.get(&r.id).copied();
                let fresh = match was {
                    Some(w) => !w.finished(),
                    None => primed,
                };
                if r.state.finished() && fresh {
                    let name = shown_name(r);
                    let done = r.state == dl::State::Done;
                    let (plain, t) = if done {
                        let t = Told::of(nt::DOWNLOAD, "Download complete", &name);
                        (format!("{name} finished downloading"), t)
                    } else {
                        let why = format!("{name}: {}", r.error);
                        let t = Told::of("error", "Download failed", &why);
                        let plain = format!("{name} could not be downloaded: {}", r.error);
                        (plain, t)
                    };
                    let picture = self.small_of(&r.art);
                    toasts.push((plain, Told { picture, ..t }));
                    if r.state == dl::State::Done {
                        mods_done.extend(r.nexus.clone());
                    }
                    if !r.owner.is_empty() {
                        ended.push(r.clone());
                    }
                }
                seen.insert(r.id.clone(), r.state);
            }
            seen.retain(|id, _| snap.records.iter().any(|r| r.id == *id));
            *d.snap.borrow_mut() = snap;
        }
        for (plain, t) in toasts {
            self.tell(&plain, t.opens(OPEN_DOWNLOADS, ""));
        }
        for f in mods_done {
            self.nexus_download_done(&f);
        }
        self.nexus_links_wanted();
        self.ext_downloads_ended(ended);
        if !primed {
            // a mod file that was downloaded in an earlier run still has to go into its game
            self.modman_due();
        }
        self.downloads_push();
        self.mods_menu_push();
        self.cards_moved();
    }
    /// Where the downloads go.
    pub(super) fn downloads_folder(&self) -> PathBuf {
        self.downloads_settings().folder
    }
    pub(super) fn downloads_records(&self) -> Vec<dl::Record> {
        self.downloads.snap.borrow().records.clone()
    }
    /// One download is told what to do (the Mods menu's Downloads tab): "pause", "resume", "retry", "cancel"
    /// or "remove" (off the list; the file stays).
    pub(super) fn downloads_do(self: &Rc<Live>, id: &str, what: &str) {
        let state = {
            let snap = self.downloads.snap.borrow();
            snap.records.iter().find(|r| r.id == id).map(|r| r.state)
        };
        let Some(state) = state else { return };
        let id = id.to_string();
        self.downloads_send(match what {
            "retry" if state == dl::State::Failed => return self.downloads_retry(id),
            "pause" if matches!(state, dl::State::Active | dl::State::Waiting) => Cmd::Pause(id),
            "resume" if state == dl::State::Paused => Cmd::Resume(id),
            "cancel" | "remove" if state.finished() => Cmd::Remove(id),
            "cancel" | "remove" => Cmd::Cancel(id),
            _ => return,
        });
    }

    /// A failed one goes on from what it has. For a file of Nexus Mods whose link has run out that takes a new one: a
    /// Premium member's is asked for on the way (`nexus_links_wanted`), anybody else gets it from the site's button.
    fn downloads_retry(self: &Rc<Live>, id: String) {
        let r = self.downloads_records().into_iter().find(|r| r.id == id);
        if !r.is_some_and(|r| self.nexus_opens_site_for(&r)) {
            self.downloads_send(Cmd::Retry(id));
        }
    }
    /// Every member of `Downloads`, in words.
    fn downloads_members(&self) -> Vec<(&'static str, Value)> {
        let d = &self.downloads;
        let snap = d.snap.borrow();
        let rs = &snap.records;
        let found = match d.found.get() {
            Some(f) => f,
            None => {
                let f = engine::find_binary().is_some();
                d.found.set(Some(f));
                f
            }
        };
        let eng = &snap.engine;
        let trouble = matches!(eng.state, EngineState::NotFound | EngineState::Failed)
            || (eng.state == EngineState::Idle && !found);
        let note = if eng.state == EngineState::Idle {
            engine::NOT_FOUND
        } else {
            eng.note.as_str()
        };
        let state = if eng.state == EngineState::Starting {
            "starting"
        } else if trouble && rs.is_empty() {
            "failed"
        } else {
            "ok"
        };
        let state_text = if state == "failed" { note } else { "" };
        let engine_line = match eng.state {
            EngineState::Ok => format!(
                "{}{}",
                engine::name(&eng.version),
                if eng.shared {
                    " · Varia's, which sets the limits while it runs"
                } else {
                    ""
                }
            ),
            EngineState::Idle if found => "aria2 starts with the next download".into(),
            EngineState::Starting => "aria2 is starting".into(),
            _ if trouble => note.to_string(),
            _ => String::new(),
        };

        let secs = dl::sections(rs);
        let mut items = Vec::new();
        let mut ids: Vec<String> = Vec::new();
        // the records in the order shown
        let mut order: Vec<usize> = Vec::new();
        for sec in &secs {
            items.push(self.download_head(sec.head, sec.rows.len()));
            ids.push(String::new());
            for (k, &ri) in sec.rows.iter().enumerate() {
                let number = if sec.head == "Waiting" {
                    (k + 1).to_string()
                } else {
                    String::new()
                };
                items.push(self.download_item(&rs[ri], &number));
                ids.push(rs[ri].id.clone());
                order.push(ri);
            }
        }
        // the cursor: the row in front; when that row is gone (removed, cancelled), the row that now stands where it
        // stood, or the one before it (never a head), so clearing finished rows one by one does not jump to the top
        let mut cid = d.cursor_id.borrow().clone();
        if !cid.is_empty() && !ids.iter().any(|i| *i == cid) {
            cid.clear();
            if !ids.is_empty() {
                let was = d.cursor_at.get().clamp(0, ids.len() as i32 - 1) as usize;
                let before = (0..=was).rev().find(|&k| !ids[k].is_empty());
                let after = (was..ids.len()).find(|&k| !ids[k].is_empty());
                if let Some(k) = before.or(after) {
                    cid = ids[k].clone();
                }
            }
        }
        if cid.is_empty() {
            cid = ids
                .iter()
                .find(|i| !i.is_empty())
                .cloned()
                .unwrap_or_default();
        }
        *d.cursor_id.borrow_mut() = cid.clone();
        let cursor = ids
            .iter()
            .position(|i| !i.is_empty() && *i == cid)
            .map_or(-1, |p| p as i32);
        d.cursor_at.set(cursor);
        let front = rs.iter().find(|r| cursor >= 0 && r.id == cid);
        let position_text = front
            .map(|f| {
                let k = order.iter().position(|&ri| rs[ri].id == f.id).unwrap_or(0) + 1;
                format!("{k} of {}", order.len())
            })
            .unwrap_or_default();
        let (act, pause, remove) = match front.map(|f| f.state) {
            Some(dl::State::Active | dl::State::Waiting) => ("", "Pause", "Cancel"),
            Some(dl::State::Paused) => ("", "Resume", "Cancel"),
            Some(dl::State::Done) => ("", "", "Remove"),
            Some(dl::State::Failed) => ("Retry", "", "Remove"),
            None => ("", "", ""),
        };
        let unfinished = rs.iter().any(|r| !r.state.finished());
        let finished = rs.iter().any(|r| r.state.finished());
        let all_text = if unfinished {
            // everything under way stands still (paused all at once, or one by one): the one key resumes
            if snap.paused_all || all_paused(rs) {
                "Resume all"
            } else {
                "Pause all"
            }
        } else if finished {
            "Clear the done ones"
        } else {
            ""
        };
        *d.prompts.borrow_mut() = super::mods_menu::word_prompts(&[
            ("a", act),
            ("y", pause),
            ("x", remove),
            ("start", all_text),
            ("b", "Back"),
        ]);
        let settings = d
            .settings
            .borrow()
            .clone()
            .unwrap_or_else(|| self.downloads_settings());
        *d.row_ids.borrow_mut() = ids;
        let summary = dl::summary_line(rs);
        *d.blade_line.borrow_mut() = if summary.is_empty() {
            "No downloads".into()
        } else {
            summary.clone()
        };
        let empty = if rs.is_empty() && state == "ok" {
            "Nothing is downloading"
        } else {
            ""
        };
        vec![
            ("available", b(found || eng.state == EngineState::Ok)),
            ("state", s(state)),
            ("state-text", s(state_text)),
            ("engine-line", s(&engine_line)),
            ("items", rows(items)),
            ("cursor", n(f64::from(cursor))),
            ("position-text", s(&position_text)),
            ("empty-text", s(empty)),
            ("summary-line", s(&summary)),
            ("total-progress", n(f64::from(dl::total_progress(rs)))),
            ("act-text", s(act)),
            ("pause-text", s(pause)),
            ("remove-text", s(remove)),
            ("paused-all", b(snap.paused_all)),
            ("all-text", s(all_text)),
            ("simultaneous", n(f64::from(settings.simultaneous))),
            (
                "simultaneous-text",
                s(&dl::simultaneous_text(settings.simultaneous)),
            ),
            ("speed-limit", n(f64::from(settings.speed_kbps))),
            ("speed-limit-text", s(&dl::speed_text(settings.speed_kbps))),
            (
                "folder-text",
                s(&dl::folder_text(&settings.folder, &home())),
            ),
        ]
    }

    fn download_item(&self, r: &dl::Record, number: &str) -> Value {
        let name = shown_name(r);
        let progress = r.progress();
        let initial = name
            .chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default();
        let speed = if r.state == dl::State::Active {
            dl::rate_text(r.speed)
        } else {
            String::new()
        };
        self.made(
            "download-item",
            &[
                ("id", s(&r.id)),
                ("state", s(r.state.word())),
                ("name", s(&name)),
                ("detail", s(&r.detail)),
                ("progress", n(f64::from(progress))),
                ("percent-text", s(&dl::percent_text(progress))),
                ("size-text", s(&dl::size_of_text(r.done, r.total))),
                ("speed-text", s(&speed)),
                (
                    "left-text",
                    s(&r.left().map(dl::left_text).unwrap_or_default()),
                ),
                ("side-text", s(&dl::side_text(r))),
                ("error", s(&r.error)),
                ("number-text", s(number)),
                ("has-art", b(false)),
                ("initial", s(&initial)),
                ("tile-generated", b(false)),
            ],
        )
    }

    fn download_head(&self, head: &str, count: usize) -> Value {
        self.made(
            "download-item",
            &[
                ("state", s("head")),
                ("name", s(head)),
                ("number-text", s(&count.to_string())),
            ],
        )
    }

    /// Put what changed since the last push (every member of `Downloads`); the System blade follows its line.
    pub(super) fn downloads_push(self: &Rc<Live>) {
        let before = self.downloads.blade_line.borrow().clone();
        let members = self.downloads_members();
        for (k, v) in members {
            let sg = super::shaders::sig(&v);
            let changed = self.downloads.pushed.borrow().get(k) != Some(&sg);
            if changed {
                self.downloads.pushed.borrow_mut().insert(k, sg);
                self.put("Downloads", k, v);
            }
        }
        if *self.downloads.blade_line.borrow() != before {
            self.channels();
        }
    }

    /// The System blade's line.
    pub(super) fn downloads_blade(&self) -> String {
        let l = self.downloads.blade_line.borrow().clone();
        if l.is_empty() {
            "No downloads".into()
        } else {
            l
        }
    }

    /// The prompts of NXE's page (`Live::poll` puts them in `Input.hints`); None in another theme, which has zones of its own.
    pub(super) fn downloads_prompts(&self) -> Option<Vec<(String, String)>> {
        let p = self.downloads.prompts.borrow().clone();
        (self.theme_id.is_none() && !p.is_empty()).then_some(p)
    }

    // ---- what the theme asks
    pub(super) fn downloads_open(self: &Rc<Live>) {
        // the page itself asks `refresh()` once it has the focus: one look at the engine per opening
        self.downloads.found.set(None);
        self.downloads_start();
        self.downloads_push();
    }
    pub(super) fn downloads_refresh(self: &Rc<Live>) {
        self.downloads.found.set(None);
        self.downloads_send(Cmd::Refresh);
        self.downloads_push();
    }
    pub(super) fn downloads_select(self: &Rc<Live>, i: i64) {
        let d = &self.downloads;
        let ids = d.row_ids.borrow().clone();
        let from = ids
            .iter()
            .position(|x| !x.is_empty() && *x == *d.cursor_id.borrow())
            .map_or(-1, |p| p as i64);
        let step = if i >= from { 1 } else { -1 };
        let mut at = i;
        // a head is stepped over, in the direction of the move
        while at >= 0 && (at as usize) < ids.len() {
            if !ids[at as usize].is_empty() {
                *d.cursor_id.borrow_mut() = ids[at as usize].clone();
                break;
            }
            at += step;
        }
        self.downloads_push();
    }
    pub(super) fn downloads_act(self: &Rc<Live>, what: &str) {
        let id = self.downloads.cursor_id.borrow().clone();
        let (state, paused_all, unfinished, finished) = {
            let snap = self.downloads.snap.borrow();
            let front = snap.records.iter().find(|r| r.id == id);
            (
                front.map(|r| r.state),
                snap.paused_all || all_paused(&snap.records),
                snap.records.iter().any(|r| !r.state.finished()),
                snap.records.iter().any(|r| r.state.finished()),
            )
        };
        let cmd = match (what, state) {
            ("act" | "retry", Some(dl::State::Failed)) => return self.downloads_retry(id),
            ("pause", Some(dl::State::Active | dl::State::Waiting)) => Cmd::Pause(id),
            ("pause", Some(dl::State::Paused)) | ("resume", Some(_)) => Cmd::Resume(id),
            ("remove" | "cancel", Some(st)) if !st.finished() => Cmd::Cancel(id),
            ("remove", Some(_)) => Cmd::Remove(id),
            ("pause-all", _) => Cmd::PauseAll,
            ("resume-all", _) => Cmd::ResumeAll,
            ("clear-done", _) => Cmd::ClearDone,
            ("all", _) if unfinished => {
                if paused_all {
                    Cmd::ResumeAll
                } else {
                    Cmd::PauseAll
                }
            }
            ("all", _) if finished => Cmd::ClearDone,
            _ => return,
        };
        self.downloads_send(cmd);
    }

    // ---- Settings -> Downloads
    pub(super) fn downloads_page(&self) -> Vec<Value> {
        let st = self.downloads_settings();
        let mut out = Vec::new();
        let mut add =
            |me: &Live, id: &str, label: &str, l: Vec<(String, String)>, at: usize, help: &str| {
                out.push(me.row(
                    id,
                    "choice",
                    label,
                    &[
                        ("choices", me.choices(&l)),
                        ("selected", n(at as f64)),
                        ("text", s(&l[at].1)),
                        ("help", s(help)),
                    ],
                ));
            };
        let sim: Vec<(String, String)> = dl::SIMULTANEOUS
            .iter()
            .map(|v| (v.to_string(), dl::simultaneous_text(*v)))
            .collect();
        let at = dl::SIMULTANEOUS
            .iter()
            .position(|v| *v == st.simultaneous)
            .unwrap_or(2);
        add(
            self,
            "downloads-simultaneous",
            "Downloads at once",
            sim,
            at,
            "How many files are fetched at the same time. Fewer at once gives each more of the line.",
        );
        let sp: Vec<(String, String)> = dl::SPEEDS_KBPS
            .iter()
            .map(|v| (v.to_string(), dl::speed_text(*v)))
            .collect();
        let at = dl::SPEEDS_KBPS
            .iter()
            .position(|v| *v == st.speed_kbps)
            .unwrap_or(0);
        add(
            self,
            "downloads-speed",
            "Speed limit",
            sp,
            at,
            "All downloads together. A limit leaves room for a game that is being played online.",
        );
        {
            // not rows: the cursor goes over what does something, and these stand in the panel below the help
            let snap = self.downloads.snap.borrow();
            let eng = &snap.engine;
            let mut t = self.told.borrow_mut();
            t.fact("Files go to", &dl::folder_text(&st.folder, &home()));
            match eng.state {
                EngineState::Ok if eng.shared => {
                    t.fact(
                        "Engine",
                        &format!("{}, Varia's", engine::name(&eng.version)),
                    );
                    t.fact(
                        "While Varia runs",
                        "its own limits apply; these two are the console's own engine's",
                    );
                }
                EngineState::Ok => t.fact("Engine", &engine::name(&eng.version)),
                _ if engine::find_binary().is_some() => {
                    t.fact("Engine", "aria2, started with the first download")
                }
                _ => t.bad("Engine", "It is not there"),
            }
            if dl::varia_conf_path(&home()).exists() {
                t.fact(
                    "Varia",
                    if dl::varia_running() {
                        "running; it takes these settings at its next start"
                    } else {
                        "keeps the same two settings"
                    },
                );
            }
            t.foot = self.queue_where();
        }
        out
    }

    /// Where the queue is, for the foot of a page: NXE's Media channel, and in another look the first row of its Home that has it.
    pub(super) fn queue_where(&self) -> String {
        let row = self.row_with("downloads");
        if self.theme_id.is_none() {
            "The queue is on the Media channel, under Downloads.".into()
        } else if row.is_empty() {
            "The queue is on the page Downloads.".into()
        } else {
            format!("The queue is under {row}, Downloads.")
        }
    }
    /// The name of the first row of Home with the card of this page (`[[channel]]` in theme.toml); "" when none has it, or the
    /// user has taken it out.
    pub(super) fn row_with(&self, page: &str) -> String {
        let card = format!("page:{page}");
        let holds = |t: &toml::Table| {
            let named = t.get("items").and_then(|v| v.as_array());
            // (`hidden` is the card of that page while there is something on it)
            let has = |i: &str| i == card || (i == "hidden" && page == i);
            named.is_some_and(|l| l.iter().filter_map(|i| i.as_str()).any(has))
                && !(self.arrangeable(t) && self.arranged(&str_of(t, "id")).out.contains(&card))
        };
        (self.list("channel").iter())
            .find(|t| holds(t))
            .map(|t| str_of(t, "label"))
            .unwrap_or_default()
    }

    pub(super) fn downloads_choose(self: &Rc<Live>, id: &str, i: usize) {
        let ok = match id {
            "downloads-simultaneous" => match dl::SIMULTANEOUS.get(i) {
                Some(v) => self.shared.share_edit(|c| c.downloads_simultaneous = *v),
                None => return,
            },
            "downloads-speed" => match dl::SPEEDS_KBPS.get(i) {
                Some(v) => self.shared.share_edit(|c| c.downloads_speed_kbps = *v),
                None => return,
            },
            _ => return,
        };
        if !ok {
            self.toast("It could not be saved.");
            return;
        }
        let st = self.downloads_settings();
        *self.downloads.settings.borrow_mut() = Some(st.clone());
        self.downloads_varia_sync(&st);
        if self.downloads.manager.borrow().is_some() {
            self.downloads_send(Cmd::Settings(st));
        }
        self.downloads_push();
    }

    /// Varia keeps the same two settings in its file. It reads them once at its start and writes the whole file on a
    /// change of its own, so the file is only written while Varia is not running.
    fn downloads_varia_sync(&self, st: &Settings) {
        if self.trial {
            // a trial run (tests, a check of a build) leaves the user's Varia settings alone
            return;
        }
        let p = dl::varia_conf_path(&home());
        let Ok(text) = std::fs::read_to_string(&p) else {
            return;
        };
        if dl::varia_running() {
            tracing::info!("downloads: Varia runs; its settings file is left to it");
            return;
        }
        match dl::varia_conf_patch(&text, st.simultaneous, st.speed_kbps) {
            Ok(Some(new)) => {
                if let Err(e) = std::fs::write(&p, new) {
                    tracing::warn!("downloads: Varia's settings were not written: {e}");
                }
            }
            Ok(None) => {}
            Err(e) => tracing::warn!("downloads: Varia's settings were not read: {e}"),
        }
    }
}

impl Live {
    /// The walk's "download URL NAME" step: the queue gets a download as a source would give it.
    pub(crate) fn step_download(self: &Rc<Live>, url: &str, name: &str) {
        if url.is_empty() {
            return;
        }
        self.downloads_add(AddRequest {
            url: url.to_string(),
            name: name.to_string(),
            detail: "test walk".into(),
            ..Default::default()
        });
    }
}

#[cfg(test)]
mod prompt_tests {
    use super::*;
    use crate::live::own_theme_tests::rig;

    #[test]
    fn the_prompts_are_the_words_of_the_row_in_front() {
        let r = rig(false);
        let l = &r.live;
        let said = |states: &[dl::State]| {
            let records = states.iter().enumerate().map(|(i, &state)| dl::Record {
                id: i.to_string(),
                state,
                ..Default::default()
            });
            l.downloads.snap.borrow_mut().records = records.collect();
            l.downloads.cursor_id.borrow_mut().clear();
            l.downloads_members();
            let p = l.downloads_prompts().unwrap_or_default();
            let p: Vec<String> = p.iter().map(|(k, w)| format!("{k} {w}")).collect();
            p.join(", ")
        };
        assert_eq!(said(&[]), "b Back");
        assert_eq!(
            said(&[dl::State::Active]),
            "y Pause, x Cancel, start Pause all, b Back"
        );
        assert_eq!(
            said(&[dl::State::Paused]),
            "y Resume, x Cancel, start Resume all, b Back"
        );
        assert_eq!(
            said(&[dl::State::Failed]),
            "a Retry, x Remove, start Clear the done ones, b Back"
        );
        // another theme keeps its own zones
        assert_eq!(rig(true).live.downloads_prompts(), None);
    }

    #[test]
    fn only_the_engine_that_is_used_now_did_well_or_failed() {
        use EngineState as S;
        let new = || Some(PathBuf::from("/parts/downloads/versions/2/tree/bin/aria2c"));
        let old = Some(PathBuf::from("/parts/downloads/versions/1/tree/bin/aria2c"));
        let e = |state, program: Option<PathBuf>| Engine {
            state,
            program,
            note: "why".into(),
            ..Default::default()
        };
        let fail = Some(Err("why".into()));
        // it did its work when a download ended well, not when it only answers
        assert_eq!(engine_did(S::Starting, &e(S::Ok, new()), false, new), None);
        assert_eq!(engine_did(S::Ok, &e(S::Ok, new()), true, new), Some(Ok(())));
        // a failure counts once
        assert_eq!(
            engine_did(S::Starting, &e(S::Failed, new()), false, new),
            fail
        );
        assert_eq!(
            engine_did(S::Failed, &e(S::Failed, new()), false, new),
            None
        );
        // the one from before the update goes on, and says nothing about the new one
        assert_eq!(engine_did(S::Ok, &e(S::Ok, old.clone()), true, new), None);
        assert_eq!(engine_did(S::Ok, &e(S::Failed, old), false, new), None);
        // Varia's, or one from an earlier run
        assert_eq!(engine_did(S::Ok, &e(S::Ok, None), true, new), None);
        // none there at all is not the fault of a version
        assert_eq!(
            engine_did(S::Idle, &e(S::NotFound, None), false, || None),
            None
        );
    }
}
