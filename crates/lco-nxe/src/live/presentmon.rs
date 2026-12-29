//! PresentMon: recording a play session of a game that runs with the layer on, the Steam bridge that gets the layer's
//! variables onto a Steam launch, and the sessions page (`Frames`). SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_media::presentmon::{
    self, Analysis,
    env::{self, Wanted},
    library::{self, Index, IndexEntry, SessionFile},
    recorder::Recorder,
    texts::{self, Detail},
};
pub(super) use lco_services::presentmon::*;
use std::collections::HashSet;
use std::sync::atomic::Ordering;

impl Live {
    // ---- our index of sessions
    fn pm_index(&self) -> std::cell::RefMut<'_, Index> {
        std::cell::RefMut::map(self.presentmon.index.borrow_mut(), |i| {
            i.get_or_insert_with(Index::load)
        })
    }
    fn pm_save_index(&self) {
        if let Err(e) = self.pm_index().save() {
            tracing::warn!("presentmon: the index of sessions was not saved: {e}");
        }
        *self.presentmon.tile.borrow_mut() = None;
    }
    /// What the tile "Performance" says, or `None` when it is not shown (see `tile_shown`).
    pub(super) fn pm_tile(&self) -> Option<String> {
        let cached = self
            .presentmon
            .tile
            .borrow()
            .as_ref()
            .filter(|(at, ..)| at.elapsed() < TILE_FOR)
            .map(|(_, c, l)| (*c, l.clone()));
        let (count, last) = cached.unwrap_or_else(|| {
            let files = sessions_for(
                library::list_sessions(&presentmon::capture_folder()),
                &self.pm_index(),
                "",
            );
            let files = self.pm_open(files);
            // the newest one that is finished
            let last = files.iter().find(|f| !self.frames_live(f)).map(|f| {
                let e = self.pm_index().get(&f.file_name).cloned();
                (f.path.clone(), session_title(e.as_ref(), f))
            });
            *self.presentmon.tile.borrow_mut() = Some((Instant::now(), files.len(), last.clone()));
            (files.len(), last)
        });
        // the page open on it keeps its tile (the last session may be trashed on the page)
        let r = self.top();
        let open = r.route == "home" && r.page == "presentmon";
        if !tile_shown(available() || open, count) {
            return None;
        }
        let fps = last.as_ref().and_then(|(p, _)| {
            let known = self
                .presentmon
                .read
                .borrow()
                .get(p)
                .map(|r| r.1.clone())
                .or_else(|| self.presentmon.tile_fps.borrow().get(p).cloned());
            if known.is_none() && self.presentmon.tile_asked.borrow_mut().insert(p.clone()) {
                self.pm_tile_ask(p);
            }
            known
        });
        Some(tile_text(
            count,
            last.as_ref()
                .map(|(_, t)| (t.as_str(), fps.as_deref().unwrap_or(""))),
        ))
    }
    /// The average rate of the newest session is read in the background, for the tile.
    fn pm_tile_ask(&self, p: &Path) {
        let file_name = p
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default();
        let pids = self.pm_pids_of(&file_name);
        let p = p.to_path_buf();
        std::thread::spawn(move || {
            let fps = presentmon::analyse_cached_for(&p, &pids)
                .map(|a| texts::fps_text(a.avg_fps))
                .unwrap_or_else(|_| "\u{2013}".into());
            post(move |h| h.pm_tile_fps(p, fps));
        });
    }
    fn pm_tile_fps(&self, p: PathBuf, fps: String) {
        self.presentmon.tile_fps.borrow_mut().insert(p, fps);
        self.channels();
    }
    /// The sessions changed: the tile says it anew.
    fn pm_tile_changed(&self) {
        *self.presentmon.tile.borrow_mut() = None;
        self.channels();
    }

    // ---- what a game's environment asks of PresentMon
    /// (name, merged environment) of a game of the library.
    fn pm_env_of(&self, key: &str) -> Option<(String, std::collections::BTreeMap<String, String>)> {
        let id: i64 = key.parse().ok()?;
        let rows = self.rows.borrow();
        let r = rows.iter().find(|r| r.id == id)?;
        let data = self
            .paths
            .config_dir
            .clone()
            .unwrap_or_else(|| self.paths.data_dir.clone());
        let env = env::merged_env(&data, &r.runner, &r.config);
        Some((r.name.clone(), env))
    }

    // ---- recording
    /// The games that run changed: a game with the layer and recording on gets a recorder, one that left gets its recorder stopped.
    pub(super) fn pm_after(self: &Rc<Live>, now: &[String]) {
        if self.trial {
            return;
        }
        self.pm_note_pids(now);
        self.pm_reap_dead();
        let was = std::mem::replace(&mut *self.presentmon.ran.borrow_mut(), now.to_vec());
        for k in now.iter().filter(|k| !was.contains(k)) {
            self.pm_start(k);
        }
        for k in was.iter().filter(|k| !now.contains(k)) {
            self.pm_end(k);
        }
    }
    /// The pids of the running games' processes (the wrapper's group, the windows' processes) are
    /// remembered by game: a recording holds every layered process, and these are the game's rows.
    fn pm_note_pids(&self, now: &[String]) {
        let running = self.running.borrow();
        let mut pids = self.presentmon.pids.borrow_mut();
        for g in running.iter().filter(|g| g.is_running()) {
            let Some(id) = g.game_id else { continue };
            let key = id.to_string();
            if !now.contains(&key) {
                continue;
            }
            let set = pids.entry(key).or_default();
            set.extend(g.pids.iter().copied());
            set.extend(g.window_pids.iter().filter_map(|p| u32::try_from(*p).ok()));
        }
    }
    /// A recorder that exited by itself (an unwritable folder, a presentmon error) is finished, not "recording".
    fn pm_reap_dead(self: &Rc<Live>) {
        let dead: Vec<String> = self
            .presentmon
            .recorders
            .borrow_mut()
            .iter_mut()
            .filter_map(|(k, r)| (!r.running()).then(|| k.clone()))
            .collect();
        for k in dead {
            tracing::warn!("presentmon: the recorder of game {k} ended by itself");
            self.pm_end(&k);
        }
    }
    /// What this game's processes were while it ran (empty: unknown, all of a file's rows count).
    fn pm_pids_of(&self, file_name: &str) -> Vec<u32> {
        self.pm_index()
            .get(file_name)
            .map(|e| e.pids.clone())
            .unwrap_or_default()
    }
    fn pm_start(self: &Rc<Live>, key: &str) {
        if self.presentmon.recorders.borrow().contains_key(key) {
            return;
        }
        let Some((name, env)) = self.pm_env_of(key) else {
            return;
        };
        let w: Wanted = env::wanted(&env);
        if !(w.layer && w.record) {
            return;
        }
        let Some(bin) = presentmon::presentmon_bin() else {
            tracing::warn!(
                "presentmon: {name} asks for a recording and PresentMon is not installed"
            );
            return;
        };
        let mut now = unix_now();
        let folder = presentmon::capture_folder();
        // names run by the second: a relaunch in the same second must not take the file of the one before
        let mut tries = 0;
        let (file_name, path) = loop {
            let f = library::session_file_name(&name, now);
            let p = folder.join(&f);
            if tries >= 120
                || !(p.exists()
                    || self.presentmon.stopping.borrow().contains(&p)
                    || self.pm_index().get(&f).is_some())
            {
                break (f, p);
            }
            now += 1;
            tries += 1;
        };
        // from this thread, which stays: the recorder dies with the thread that started it
        match Recorder::start(&bin, &path, None) {
            Ok(r) => {
                tracing::info!("presentmon: recording {name} to {}", path.display());
                self.presentmon.recorders.borrow_mut().insert(key.into(), r);
                self.pm_index().put(
                    &file_name,
                    IndexEntry {
                        key: key.into(),
                        name,
                        limit: w.limit_text,
                        started: now,
                        ended: 0,
                        pids: vec![],
                    },
                );
                self.pm_save_index();
                self.frames_refresh();
                self.pm_tile_changed();
            }
            Err(e) => tracing::warn!("presentmon: the recorder did not start: {e}"),
        }
    }
    fn pm_end(self: &Rc<Live>, key: &str) {
        let Some(r) = self.presentmon.recorders.borrow_mut().remove(key) else {
            return;
        };
        let path = r.path().to_path_buf();
        let pids: Vec<u32> = self
            .presentmon
            .pids
            .borrow_mut()
            .remove(key)
            .map(|s| s.into_iter().collect())
            .unwrap_or_default();
        if !pids.is_empty() {
            let f = path
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default();
            let entry = self.pm_index().get(&f).cloned();
            if let Some(mut e) = entry {
                e.pids = pids;
                self.pm_index().put(&f, e);
                self.pm_save_index();
            }
        }
        self.presentmon.stopping.borrow_mut().insert(path.clone());
        // it can take seconds to finish its file
        let p = path.clone();
        let h = std::thread::spawn(move || {
            r.stop();
            post(move |h| h.pm_ended(&p));
        });
        let mut ending = self.presentmon.ending.borrow_mut();
        ending.retain(|(_, h)| !h.is_finished());
        ending.push((path, h));
    }
    fn pm_ended(self: &Rc<Live>, path: &Path) {
        self.presentmon.stopping.borrow_mut().remove(path);
        let file_name = path
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default();
        let entry = self.pm_index().get(&file_name).cloned();
        if !library::capture_has_rows(path) {
            // the game closed before it presented a frame (or the recorder never wrote): nothing to list
            let _ = std::fs::remove_file(path);
            if self.pm_index().remove(&file_name).is_some() {
                self.pm_save_index();
            }
        } else if let Some(mut e) = entry {
            e.ended = unix_now();
            self.pm_index().put(&file_name, e);
            self.pm_save_index();
        }
        self.presentmon.read.borrow_mut().remove(path);
        self.frames_refresh();
        self.pm_tile_changed();
    }
    /// The console ends: every recording is finished (all at once; each can take seconds).
    pub fn presentmon_stop_all(&self) {
        let all: Vec<Recorder> = self
            .presentmon
            .recorders
            .borrow_mut()
            .drain()
            .map(|(_, r)| r)
            .collect();
        let now = unix_now();
        let mut done = vec![];
        // the ones already finishing on their own threads are waited for too
        for (p, h) in self.presentmon.ending.borrow_mut().drain(..) {
            let _ = h.join();
            done.push(p);
        }
        let handles: Vec<_> = all
            .into_iter()
            .map(|r| {
                done.push(r.path().to_path_buf());
                std::thread::spawn(move || r.stop())
            })
            .collect();
        for h in handles {
            let _ = h.join();
        }
        for p in done {
            let f = p
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default();
            let entry = self.pm_index().get(&f).cloned();
            if let Some(mut e) = entry {
                e.ended = now;
                self.pm_index().put(&f, e);
                self.pm_save_index();
            }
        }
    }

    // ---- the sessions page
    /// The page is shown for `key` ("" all games).
    pub(super) fn frames_fill(self: &Rc<Live>, key: &str) {
        let pm = &self.presentmon;
        *pm.key.borrow_mut() = key.into();
        pm.ver.set(pm.ver.get() + 1);
        self.bump_cgen();
        // a page filled anew drops late answers of the reading ahead, too
        pm.rgen.set(pm.rgen.get() + 1);
        pm.picks.borrow_mut().clear();
        *pm.chosen.borrow_mut() = None;
        *pm.detail.borrow_mut() = None;
        pm.read.borrow_mut().clear();
        // the list of games, the cursor on the first, and nothing is shown for it until the theme reports its cursor
        pm.page.borrow_mut().reset();
        self.frames_put_cursor();
        self.pm_prune();
        self.put("Frames", "available", b(available()));
        self.frames_clear_detail();
        self.frames_list();
    }
    /// The picture net's `sessions DIR` step: DIR's capture files go into the capture folder and its
    /// `sessions.json` into the index's place; the index is read again and the page, when it is open, is
    /// filled anew.
    pub(crate) fn step_sessions(self: &Rc<Live>, dir: &std::path::Path) {
        let folder = presentmon::capture_folder();
        let _ = std::fs::create_dir_all(&folder);
        let Ok(rd) = std::fs::read_dir(dir) else {
            tracing::error!("step sessions: {} is not a folder", dir.display());
            return;
        };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let to = if name == "sessions.json" {
                let to = Index::default_path();
                if let Some(d) = to.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                to
            } else if name.ends_with(".csv") {
                folder.join(&name)
            } else {
                continue;
            };
            if let Err(e) = std::fs::copy(e.path(), &to) {
                tracing::error!("step sessions: {name}: {e}");
            }
        }
        *self.presentmon.index.borrow_mut() = None;
        *self.presentmon.tile.borrow_mut() = None;
        let r = self.top();
        if r.route == "home" && r.page == "presentmon" {
            let key = self.presentmon.key.borrow().clone();
            self.frames_fill(&key);
        }
    }
    /// The files changed (a recording began or ended): the list again, with what was picked kept.
    pub(super) fn frames_refresh(self: &Rc<Live>) {
        let r = self.top();
        if r.route == "home" && r.page == "presentmon" {
            self.frames_list();
        }
    }
    /// Entries of the index whose file never came to be (the game closed before its first frame) go;
    /// the ones whose recorder still runs or finishes stay.
    fn pm_prune(&self) {
        let pm = &self.presentmon;
        let folder = presentmon::capture_folder();
        let live: HashSet<String> = pm
            .recorders
            .borrow()
            .values()
            .map(|r| r.path().to_path_buf())
            .chain(pm.stopping.borrow().iter().cloned())
            .filter_map(|p| p.file_name().map(|f| f.to_string_lossy().into_owned()))
            .collect();
        if self.pm_index().prune_missing(&folder, |n| live.contains(n)) > 0 {
            self.pm_save_index();
        }
    }
    /// A comparison asked for from now on is the one that counts; the workers of older ones stop.
    fn bump_cgen(&self) -> u64 {
        let pm = &self.presentmon;
        let g = pm.cgen.get() + 1;
        pm.cgen.set(g);
        pm.cgen_now.store(g, Ordering::Relaxed);
        g
    }
    fn frames_clear_detail(&self) {
        // a read of the session in front that is still going must not put it back
        self.presentmon.ver.set(self.presentmon.ver.get() + 1);
        self.bump_cgen();
        self.put("Frames", "selected", n(-1.0));
        self.frames_track(-1);
        self.presentmon.sbusy.set(false);
        self.presentmon.cbusy.set(false);
        self.put("Frames", "loading", b(false));
        self.put("Frames", "comparing", b(false));
        for k in [
            "heading",
            "detail",
            "vrr-label",
            "vrr-rate",
            "vrr-unit",
            "vrr-swing",
            "vrr-verdict",
            "vrr-scale-low",
            "vrr-scale-high",
            "vrr-headline",
            "vrr-explanation",
            "vrr-detail",
            "vrr-source",
            "chart-title",
            "chart-frames",
            "chart-area",
            "chart-display",
            "histogram-title",
            "compare-title",
            "verdict",
        ] {
            self.put("Frames", k, s(""));
        }
        for k in [
            "tiles",
            "chart-legend",
            "chart-y",
            "chart-x",
            "histogram",
            "histogram-x",
            "warnings",
            "compare-heads",
            "compare",
            "compare-paths",
            "meta",
        ] {
            self.put("Frames", k, rows(vec![]));
        }
        self.put("Frames", "verdict-level", n(-1.0));
        self.put("Frames", "has-hero", b(false));
        self.put("Frames", "hero", Value::Image(clear()));
        self.presentmon.hero_for.borrow_mut().clear();
        self.put("Frames", "vrr-shown", b(false));
        self.put("Frames", "vrr-scale-shown", b(false));
        self.put("Frames", "vrr-level", n(-1.0));
    }
    fn frames_list(self: &Rc<Live>) {
        let pm = &self.presentmon;
        let key = pm.key.borrow().clone();
        let folder = presentmon::capture_folder();
        let mut files = sessions_for(library::list_sessions(&folder), &self.pm_index(), &key);
        if key.is_empty() {
            files = self.pm_open(files);
        }
        // a game's sessions sit together, the games by their newest session
        let files = {
            let ids = self.frames_ids(&files);
            let (order, _) = group_order(&ids);
            let mut slots: Vec<Option<SessionFile>> = files.into_iter().map(Some).collect();
            order
                .into_iter()
                .filter_map(|i| slots[i].take())
                .collect::<Vec<_>>()
        };
        // the page shows every game's sessions: its top-right line is the count
        let name = if files.is_empty() {
            String::new()
        } else {
            games_line(group_order(&self.frames_ids(&files)).1.len(), files.len())
        };
        let can = available();
        let note = match (files.is_empty(), can) {
            (_, false) if files.is_empty() => "PresentMon for Linux is not installed.",
            (true, _) => {
                "Turn on PresentMon and \"Record play sessions\" in a game's launch options, then play."
            }
            _ => "",
        };
        self.put("Frames", "title", s(&name));
        self.put(
            "Frames",
            "subtitle",
            s(&if files.is_empty() {
                format!("Recordings are kept in {}", tilde(&folder))
            } else {
                format!("{} in {}", sessions_line(files.len()), tilde(&folder))
            }),
        );
        self.frames_note(note);
        // what was in front or picked and is still here stays
        pm.picks
            .borrow_mut()
            .retain(|p| files.iter().any(|f| &f.path == p));
        let chosen_gone = pm
            .chosen
            .borrow()
            .as_ref()
            .is_some_and(|c| !files.iter().any(|f| &f.path == c));
        if chosen_gone {
            *pm.chosen.borrow_mut() = None;
            *pm.detail.borrow_mut() = None;
            self.frames_clear_detail();
            // the clear was looked at with the old list: the rebuild looks again
            pm.page.borrow_mut().forget();
        }
        *pm.shown.borrow_mut() = files;
        self.frames_put_sessions();
        self.frames_read_ahead();
        if chosen_gone {
            // the picks stay marked: their comparison is made anew (it was cleared with the detail)
            self.frames_compare();
        }
    }
    /// The library's games by name, for the sessions that our index does not know.
    fn pm_names(&self) -> NameKeys {
        NameKeys::of(self.rows.borrow().iter().map(|r| (r.id, r.name.as_str())))
    }
    /// The sessions without those of the games the user hid. (The page of such a game alone, opened with its key, has them.)
    fn pm_open(&self, files: Vec<SessionFile>) -> Vec<SessionFile> {
        let quiet = {
            let l = self.rows.borrow();
            Quiet::of(l.iter().map(|r| (r.id, r.name.as_str(), r.hidden)))
        };
        quiet.without(files, &self.pm_index(), &self.pm_names())
    }
    fn frames_live(&self, f: &SessionFile) -> bool {
        self.presentmon.stopping.borrow().contains(&f.path)
            || self
                .presentmon
                .recorders
                .borrow()
                .values()
                .any(|r| r.path() == f.path)
    }
    /// The group of each file (see `group_id`).
    fn frames_ids(&self, files: &[SessionFile]) -> Vec<String> {
        let names = self.pm_names();
        files
            .iter()
            .map(|f| {
                let entry = self.pm_index().get(&f.file_name).cloned();
                let title = session_title(entry.as_ref(), f);
                group_id(&session_key(entry.as_ref(), &title, &names), &title)
            })
            .collect()
    }
    /// `Frames.sessions` and `Frames.games` from what is shown (the sessions are already together by game).
    fn frames_put_sessions(self: &Rc<Live>) {
        let pm = &self.presentmon;
        let now = unix_now();
        let shown = pm.shown.borrow();
        let picks = pm.picks.borrow();
        let read = pm.read.borrow();
        let names = self.pm_names();
        // each session: its title, key and whether it is being recorded
        let info: Vec<(String, String, bool)> = shown
            .iter()
            .map(|f| {
                let entry = self.pm_index().get(&f.file_name).cloned();
                let title = session_title(entry.as_ref(), f);
                let key = session_key(entry.as_ref(), &title, &names);
                (title, key, self.frames_live(f))
            })
            .collect();
        let ids: Vec<String> = info.iter().map(|(t, k, _)| group_id(k, t)).collect();
        let groups = group_runs(&ids);
        let mut game_of = vec![0usize; shown.len()];
        for (g, (start, count)) in groups.iter().enumerate() {
            game_of[*start..start + count].fill(g);
        }
        let mut v = vec![];
        let mut at = -1.0;
        for (i, f) in shown.iter().enumerate() {
            let entry = self.pm_index().get(&f.file_name).cloned();
            let (length, fps, level) =
                read.get(&f.path)
                    .cloned()
                    .unwrap_or((String::new(), String::new(), -1));
            let (title, key, live) = &info[i];
            let (art, tile, has_art) = self.frames_art(key);
            if pm.chosen.borrow().as_ref() == Some(&f.path) {
                at = i as f64;
            }
            v.push(self.made(
                "frame-session",
                &[
                    ("title", s(title)),
                    ("when", s(&texts::when_text(f.stamp, now))),
                    ("length", s(&length)),
                    ("fps", s(&fps)),
                    ("limit", s(entry.as_ref().map_or("", |e| e.limit.as_str()))),
                    ("size", s(&texts::size_text(f.size))),
                    ("picked", b(picks.contains(&f.path))),
                    ("live", b(*live)),
                    ("art", art),
                    ("has-art", b(has_art)),
                    ("initial", s(&super::initial_of(title))),
                    ("level", n(level as f64)),
                    ("key", s(key)),
                    ("game", n(game_of[i] as f64)),
                    (
                        "second",
                        s(&lco_core::ui_words::frame_session_second(
                            *live,
                            &texts::when_text(f.stamp, now),
                            &length,
                        )),
                    ),
                    ("fps-text", s(&lco_core::ui_words::frame_fps_text(&fps))),
                    ("tile", tile),
                ],
            ));
        }
        let mut games = vec![];
        let mut drill = vec![];
        for (start, count) in &groups {
            let range = *start..start + count;
            let (title, key, _) = &info[*start];
            let (art, tile, has_art) = self.frames_art(key);
            // the session shown while the game is in front: its newest that is not being recorded
            let front = range.clone().find(|i| !info[*i].2);
            drill.push(lco_core::frames_page::Game {
                key: key.clone(),
                title: title.clone(),
                first: *start as i64,
                count: *count as i64,
                front: front.map_or(-1, |i| i as i64),
            });
            let (fps, level) = front
                .and_then(|i| read.get(&shown[i].path))
                .map_or((String::new(), -1), |r| (r.1.clone(), r.2));
            games.push(
                self.made(
                    "frame-game",
                    &[
                        ("title", s(title)),
                        ("key", s(key)),
                        ("art", art),
                        ("has-art", b(has_art)),
                        ("initial", s(&super::initial_of(title))),
                        ("count", n(*count as f64)),
                        ("first", n(*start as f64)),
                        ("front", n(front.map_or(-1.0, |i| i as f64))),
                        ("when", s(&texts::when_text(shown[*start].stamp, now))),
                        ("fps", s(&fps)),
                        ("level", n(level as f64)),
                        ("live", b(range.clone().any(|i| info[i].2))),
                        (
                            "picked",
                            n(range
                                .clone()
                                .filter(|i| picks.contains(&shown[*i].path))
                                .count() as f64),
                        ),
                        (
                            "second",
                            s(&lco_core::ui_words::frame_game_second(
                                range.clone().any(|i| info[i].2),
                                *count as i64,
                                &texts::when_text(shown[*start].stamp, now),
                            )),
                        ),
                        ("fps-text", s(&lco_core::ui_words::frame_fps_text(&fps))),
                        (
                            "header",
                            s(&lco_core::ui_words::frame_game_header(title, *count as i64)),
                        ),
                        ("tile", tile),
                    ],
                ),
            );
        }
        let (count, comparing) = (shown.len() as i64, picks.len() >= 2);
        drop((shown, picks, read));
        // the drill-down: the open game is found again, the cursor follows the session in front (API 1.21)
        let (show, open, cursor) = {
            let mut page = pm.page.borrow_mut();
            let show = page.rebuilt(drill, at as i64, count, comparing);
            (show, page.open, page.cursor)
        };
        self.put("Frames", "sessions", rows(v));
        self.put("Frames", "games", rows(games));
        self.put("Frames", "selected", n(at));
        self.put("Frames", "open-game", n(open as f64));
        self.put("Frames", "cursor-row", n(cursor as f64));
        // what the list stands on is in front (not again when it already is)
        if let Some(t) = show.filter(|t| *t != at as i64) {
            self.frames_select(t);
        }
    }
    /// `Frames.note`, and with it `Frames.empty-text`, what the page says when it has no session.
    fn frames_note(&self, note: &str) {
        self.put("Frames", "note", s(note));
        self.put(
            "Frames",
            "empty-text",
            s(&lco_core::ui_words::frames_empty_text(note)),
        );
    }
    /// The picture of a game for its sessions (its cover, else a tile that is not generated, else none), its small square one, and
    /// whether there are any.
    fn frames_art(&self, key: &str) -> (Value, Value, bool) {
        let none = (Value::Image(clear()), Value::Image(clear()), false);
        let Some(g) = self.values.borrow().get(key).cloned() else {
            return none;
        };
        if field(&g, "has-cover") == b(true) {
            (field(&g, "cover"), field(&g, "tile"), true)
        } else if field(&g, "tile-generated") != b(true) && !key.is_empty() {
            (field(&g, "tile"), field(&g, "tile"), true)
        } else {
            none
        }
    }
    /// The wide picture of the game of the session in front, once it is in (it is asked for, and looked for again a few times).
    fn frames_hero(&self, key: &str, tries: u32) {
        let id: i64 = key.parse().unwrap_or(0);
        // the picture of the same game stays while its wide one is looked for again; another game's does not
        let same = *self.presentmon.hero_for.borrow() == key;
        *self.presentmon.hero_for.borrow_mut() = key.into();
        let kept = self
            .hero_kept
            .borrow()
            .iter()
            .find(|k| k.0 == id)
            .map(|k| k.1.clone());
        match kept {
            Some(img) if id > 0 => {
                self.put("Frames", "hero", Value::Image(img));
                self.put("Frames", "has-hero", b(true));
            }
            _ => {
                if !(same && id > 0 && tries < HERO_TRIES) {
                    self.put("Frames", "has-hero", b(false));
                }
                if id > 0 && tries < HERO_TRIES {
                    self.hero_ask(id, true);
                    let key = key.to_string();
                    Timer::single_shot(Duration::from_millis(500), move || {
                        if let Some(h) = LIVE.with_borrow(std::rc::Weak::upgrade)
                            && *h.presentmon.hero_for.borrow() == key
                        {
                            h.frames_hero(&key, tries + 1);
                        }
                    });
                }
            }
        }
    }
    /// The first few sessions are read in the background, for their length and average rate.
    fn frames_read_ahead(self: &Rc<Live>) {
        let pm = &self.presentmon;
        // the session each game's row shows comes first, then the rest, newest first
        let todo: Vec<(PathBuf, Vec<u32>)> = {
            let shown = pm.shown.borrow();
            let groups = group_runs(&self.frames_ids(&shown));
            let fronts: Vec<usize> = groups
                .iter()
                .filter_map(|(start, count)| {
                    (*start..start + count).find(|i| !self.frames_live(&shown[*i]))
                })
                .collect();
            let rest = (0..shown.len()).filter(|i| !fronts.contains(i));
            fronts
                .iter()
                .copied()
                .chain(rest)
                .map(|i| &shown[i])
                .filter(|f| !self.frames_live(f) && !pm.read.borrow().contains_key(&f.path))
                .take(READ_AHEAD)
                .map(|f| (f.path.clone(), self.pm_pids_of(&f.file_name)))
                .collect()
        };
        if todo.is_empty() {
            return;
        }
        // the generation is moved by `frames_fill` only: a refresh must not drop the answers of a pass that is still going
        let ver = pm.rgen.get();
        std::thread::spawn(move || {
            for (p, pids) in todo {
                let r = presentmon::analyse_cached_for(&p, &pids).ok().map(|a| {
                    (
                        texts::duration_text(a.duration_s),
                        texts::fps_text(a.avg_fps),
                        verdict(a.avg_fps, a.low1_fps, a.dropped_pct).1,
                    )
                });
                post(move |h| h.frames_read(ver, p, r));
            }
        });
    }
    fn frames_read(self: &Rc<Live>, ver: u64, p: PathBuf, r: Option<(String, String, i32)>) {
        let pm = &self.presentmon;
        // a page that was filled anew since does not want it, and a file that could not be read is not asked again now
        if ver != pm.rgen.get() {
            return;
        }
        pm.read
            .borrow_mut()
            .insert(p, r.unwrap_or_else(|| ("–".into(), "–".into(), -1)));
        self.frames_put_sessions();
    }

    /// `Frames.open-game` and `Frames.cursor-row`, as the page state has them.
    fn frames_put_cursor(&self) {
        let (open, cursor) = {
            let page = self.presentmon.page.borrow();
            (page.open, page.cursor)
        };
        self.put("Frames", "open-game", n(open as f64));
        self.put("Frames", "cursor-row", n(cursor as f64));
    }
    /// `Frames.selected` was put as `at` outside a rebuild of the list: the cursor goes to its row, as it did
    /// when the theme watched `selected` (what the list shows for the row is not asked again).
    fn frames_track(&self, at: i64) {
        let pm = &self.presentmon;
        let (count, comparing) = (pm.shown.borrow().len() as i64, pm.picks.borrow().len() >= 2);
        let before = pm.page.borrow().cursor;
        pm.page.borrow_mut().selected(at, count, comparing);
        if pm.page.borrow().cursor != before {
            self.frames_put_cursor();
        }
    }
    /// A on row `i` (`Frames.enter`): a game is opened, or a session is shown.
    pub(super) fn frames_enter(self: &Rc<Live>, i: i64) {
        let show = self.presentmon.page.borrow_mut().enter(i);
        self.frames_put_cursor();
        self.frames_show(show);
    }
    /// B with a game open (`Frames.leave`): back to the list of games.
    pub(super) fn frames_leave(self: &Rc<Live>) {
        let show = self.presentmon.page.borrow_mut().leave();
        self.frames_put_cursor();
        self.frames_show(show);
    }
    /// The theme's cursor moved to row `i` (`Frames.cursor`).
    pub(super) fn frames_cursor(self: &Rc<Live>, i: i64) {
        let show = self.presentmon.page.borrow_mut().at(i);
        self.frames_put_cursor();
        self.frames_show(show);
    }
    /// The session the page decided to show, unless it is the one in front already.
    fn frames_show(self: &Rc<Live>, show: Option<i64>) {
        let now = self.presentmon.chosen.borrow().clone().and_then(|c| {
            self.presentmon
                .shown
                .borrow()
                .iter()
                .position(|f| f.path == c)
        });
        if let Some(t) = show.filter(|t| Some(*t) != now.map(|n| n as i64).or(Some(-1))) {
            self.frames_select(t);
        }
    }

    /// A session was picked to look at.
    pub(super) fn frames_select(self: &Rc<Live>, i: i64) {
        let pm = &self.presentmon;
        if i == -1 {
            // nothing to show (a game with no session that can be read): the figures go; a comparison stays
            if pm.chosen.borrow_mut().take().is_some() {
                *pm.detail.borrow_mut() = None;
                self.frames_clear_detail();
                self.frames_compare();
            }
            return;
        }
        let Some(f) = usize::try_from(i)
            .ok()
            .and_then(|i| pm.shown.borrow().get(i).cloned())
        else {
            return;
        };
        if self.frames_live(&f) {
            self.refuse("It is still recording.");
            return;
        }
        let entry = self.pm_index().get(&f.file_name).cloned();
        let title = session_title(entry.as_ref(), &f);
        let ver = pm.ver.get() + 1;
        pm.ver.set(ver);
        *pm.chosen.borrow_mut() = Some(f.path.clone());
        self.put("Frames", "selected", n(i as f64));
        self.frames_track(i);
        pm.sbusy.set(true);
        self.frames_busy();
        self.frames_note("");
        let name = f.file_name.clone();
        let pids = self.pm_pids_of(&f.file_name);
        let key = session_key(entry.as_ref(), &title, &self.pm_names());
        let lead = [
            texts::when_text(f.stamp, unix_now()),
            String::new(),
            entry.as_ref().map(|e| e.limit.clone()).unwrap_or_default(),
        ];
        self.frames_hero(&key, 0);
        std::thread::spawn(move || {
            let r = presentmon::analyse_cached_for(&f.path, &pids).map(|a| {
                let l = (
                    texts::duration_text(a.duration_s),
                    texts::fps_text(a.avg_fps),
                    verdict(a.avg_fps, a.low1_fps, a.dropped_pct).1,
                );
                let d = texts::detail(&a, &name);
                let x = extra_of(&a, &d);
                (d, x, l)
            });
            post(move |h| h.frames_shown(ver, f.path, title, lead, r));
        });
    }
    fn frames_shown(
        self: &Rc<Live>,
        ver: u64,
        path: PathBuf,
        title: String,
        lead: [String; 3],
        r: Result<(Detail, Extra, (String, String, i32)), String>,
    ) {
        let pm = &self.presentmon;
        // an answer for a session that is no longer the one in front (trashed, or another picked) is dropped
        if !shown_answer_wanted(ver, pm.ver.get(), pm.chosen.borrow().as_deref(), &path) {
            return;
        }
        pm.sbusy.set(false);
        self.frames_busy();
        match r {
            Err(e) => {
                *pm.detail.borrow_mut() = None;
                self.frames_note(&e);
                self.frames_put_detail(&Detail::default(), &Extra::default());
            }
            Ok((mut d, mut x, l)) => {
                // the chips: when, how long, the frame limit, the present mode
                let [when, _, limit] = lead;
                x.meta = [when, limit, mode_chip(&x.mode), x.gqi.clone()]
                    .into_iter()
                    .filter(|t| !t.is_empty() && t != "\u{2013}")
                    .collect();
                pm.read.borrow_mut().insert(path.clone(), l);
                self.frames_put_sessions();
                // the rebuilt list may have put another session in front: this answer is no longer the one shown
                if !shown_answer_wanted(ver, pm.ver.get(), pm.chosen.borrow().as_deref(), &path) {
                    return;
                }
                if !title.is_empty() {
                    d.heading = title;
                }
                if !self.get_bool("Frames", "comparing") {
                    self.frames_put_detail(&d, &x);
                }
                *pm.detail.borrow_mut() = Some((d, x));
            }
        }
    }
    /// The busy mark: on while a session is read or a comparison is made.
    fn frames_busy(&self) {
        let pm = &self.presentmon;
        self.put("Frames", "loading", b(pm.sbusy.get() || pm.cbusy.get()));
    }
    fn get_bool(&self, g: &str, p: &str) -> bool {
        self.get(g, p) == b(true)
    }
    /// The figures of one session (the chart axes too, which a comparison takes over while it lasts).
    fn frames_put_detail(&self, d: &Detail, x: &Extra) {
        self.put("Frames", "heading", s(&d.heading));
        self.put("Frames", "detail", s(&d.subtitle));
        self.put("Frames", "verdict", s(x.verdict));
        self.put("Frames", "verdict-level", n(x.level as f64));
        self.put(
            "Frames",
            "meta",
            rows(x.meta.iter().map(|t| s(t)).collect()),
        );
        self.put(
            "Frames",
            "tiles",
            rows(
                d.tiles
                    .iter()
                    .enumerate()
                    .map(|(i, t)| {
                        let (level, meter) = x.looks.get(i).copied().unwrap_or((t.level, -1.0));
                        self.made(
                            "frame-tile",
                            &[
                                ("id", s(&t.id)),
                                ("label", s(&short_label(&t.id, &t.label))),
                                ("value", s(&t.value)),
                                ("unit", s(&t.unit)),
                                ("sub", s(&short_sub(&t.id, &t.sub))),
                                ("level", n(level as f64)),
                                ("meter", n(meter as f64)),
                            ],
                        )
                    })
                    .collect(),
            ),
        );
        let v = &d.vrr;
        // "Stable (VRR state unknown)": the bracket is a caveat, it goes with the small print; the facts of the detail stand one to a line
        let (head, caveat) = match v.headline.split_once(" (") {
            Some((h, c)) => (h.to_string(), format!("({}", c)),
            None => (v.headline.clone(), String::new()),
        };
        let detail = vrr_facts(&v.detail);
        let source = vrr_note(&caveat, &v.source);
        for (k, x) in [
            ("vrr-label", &v.label),
            ("vrr-rate", &v.rate),
            ("vrr-unit", &v.unit),
            ("vrr-swing", &v.swing),
            ("vrr-verdict", &v.verdict),
            ("vrr-scale-low", &v.scale_low),
            ("vrr-scale-high", &v.scale_high),
            ("vrr-headline", &vrr_title(&head, &v.verdict)),
            ("vrr-explanation", &vrr_short(&v.explanation)),
            ("vrr-detail", &detail),
            ("vrr-source", &source),
        ] {
            self.put("Frames", k, s(x));
        }
        self.put("Frames", "vrr-shown", b(v.shown));
        self.put("Frames", "vrr-level", n(v.level as f64));
        self.put("Frames", "vrr-scale-shown", b(v.scale_shown));
        self.put("Frames", "vrr-low", n(v.low as f64));
        self.put("Frames", "vrr-high", n(v.high as f64));
        self.put("Frames", "vrr-at", n(v.at as f64));
        let c = &d.chart;
        self.put("Frames", "chart-title", s(&chart_title(&c.y_unit, &c.over)));
        self.put("Frames", "chart-frames", s(&squash(&c.frames, PLOT_ASPECT)));
        self.put(
            "Frames",
            "chart-area",
            s(&squash(&area_of(&c.frames), PLOT_ASPECT)),
        );
        self.put(
            "Frames",
            "chart-display",
            s(&squash(&c.display, PLOT_ASPECT)),
        );
        self.put(
            "Frames",
            "chart-legend",
            rows(c.legend.iter().map(|t| s(t)).collect()),
        );
        self.put("Frames", "chart-y", self.frame_ticks(&c.y));
        self.put("Frames", "chart-x", self.frame_ticks(&c.x));
        self.put("Frames", "histogram-title", s(&d.hist.label));
        self.put(
            "Frames",
            "histogram",
            rows(d.hist.bars.iter().map(|x| n(*x as f64)).collect()),
        );
        self.put("Frames", "histogram-x", self.frame_ticks(&d.hist.x));
        self.put(
            "Frames",
            "warnings",
            rows(d.warnings.iter().map(|t| s(t)).collect()),
        );
    }
    fn frame_ticks(&self, v: &[texts::Tick]) -> Value {
        rows(
            v.iter()
                .map(|t| {
                    self.made(
                        "frame-tick",
                        &[("at", n(t.at as f64)), ("text", s(&t.text))],
                    )
                })
                .collect(),
        )
    }

    /// A session goes into the comparison, or out of it.
    pub(super) fn frames_pick(self: &Rc<Live>, i: i64) {
        let pm = &self.presentmon;
        let Some(f) = usize::try_from(i)
            .ok()
            .and_then(|i| pm.shown.borrow().get(i).cloned())
        else {
            return;
        };
        if self.frames_live(&f) {
            self.refuse("It is still recording.");
            return;
        }
        {
            let mut picks = pm.picks.borrow_mut();
            if let Some(at) = picks.iter().position(|p| *p == f.path) {
                picks.remove(at);
            } else if picks.len() >= MOST {
                drop(picks);
                self.refuse("At most 6 sessions can be compared.");
                return;
            } else {
                picks.push(f.path.clone());
            }
        }
        self.frames_put_sessions();
        self.frames_compare();
    }
    pub(super) fn frames_clear_picks(self: &Rc<Live>) {
        self.presentmon.picks.borrow_mut().clear();
        self.frames_put_sessions();
        self.frames_compare();
    }
    /// The comparison of the picked sessions, in the order they were picked.
    fn frames_compare(self: &Rc<Live>) {
        let pm = &self.presentmon;
        let cgen = self.bump_cgen();
        let picked: Vec<(PathBuf, Vec<u32>, String)> = {
            let now = unix_now();
            let shown = pm.shown.borrow();
            pm.picks
                .borrow()
                .iter()
                .filter_map(|p| shown.iter().find(|f| &f.path == p))
                .map(|f| {
                    let e = self.pm_index().get(&f.file_name).cloned();
                    (
                        f.path.clone(),
                        e.as_ref().map(|e| e.pids.clone()).unwrap_or_default(),
                        format!(
                            "{} · {}",
                            session_title(e.as_ref(), f),
                            texts::when_text(f.stamp, now)
                        ),
                    )
                })
                .collect()
        };
        if picked.len() < 2 {
            self.put("Frames", "comparing", b(false));
            self.put("Frames", "compare-title", s(""));
            self.put("Frames", "compare-heads", rows(vec![]));
            self.put("Frames", "compare", rows(vec![]));
            self.put("Frames", "compare-paths", rows(vec![]));
            // the session in front gets its chart back
            pm.cbusy.set(false);
            self.frames_busy();
            let d = self.presentmon.detail.borrow().clone();
            match d {
                Some((d, x)) => self.frames_put_detail(&d, &x),
                // no session in front: the comparison's chart ticks go too
                None => self.frames_put_detail(&Detail::default(), &Extra::default()),
            }
            return;
        }
        self.put("Frames", "comparing", b(true));
        pm.cbusy.set(true);
        self.frames_busy();
        let current = pm.cgen_now.clone();
        std::thread::spawn(move || {
            let mut all: Vec<(String, Analysis)> = vec![];
            let mut bad = String::new();
            for (p, pids, name) in picked {
                // a newer pick has been made: nobody wants this answer, so no more files are read
                if current.load(Ordering::Relaxed) != cgen {
                    return;
                }
                match presentmon::analyse_cached_for(&p, &pids) {
                    Ok(a) => all.push((name, a)),
                    Err(e) => bad = e,
                }
            }
            let r = if !bad.is_empty() {
                Err(bad)
            } else {
                let list: Vec<(String, &Analysis)> =
                    all.iter().map(|(n, a)| (n.clone(), a)).collect();
                let c = texts::compare(&list);
                let bars = c
                    .rows
                    .iter()
                    .map(|r| {
                        let v: Vec<f64> = all.iter().map(|(_, a)| metric_of(&r.id, a)).collect();
                        bars_of(&v)
                    })
                    .collect();
                Ok((c, bars))
            };
            post(move |h| h.frames_compared(cgen, r));
        });
    }
    fn frames_compared(
        self: &Rc<Live>,
        cgen: u64,
        r: Result<(texts::Compare, Vec<Vec<f32>>), String>,
    ) {
        if cgen != self.presentmon.cgen.get() {
            return;
        }
        self.presentmon.cbusy.set(false);
        self.frames_busy();
        let (c, bars) = match r {
            Ok(c) => c,
            Err(e) => {
                self.frames_note(&e);
                return;
            }
        };
        self.put(
            "Frames",
            "compare-title",
            s(&c.title.replace("captures", "sessions")),
        );
        self.put(
            "Frames",
            "compare-heads",
            rows(c.heads.iter().map(|t| s(t)).collect()),
        );
        self.put(
            "Frames",
            "compare",
            rows(
                c.rows
                    .iter()
                    .enumerate()
                    .map(|(i, r)| {
                        self.made(
                            "frame-compare",
                            &[
                                ("id", s(&r.id)),
                                ("label", s(&r.label)),
                                ("values", rows(r.values.iter().map(|t| s(t)).collect())),
                                (
                                    "deltas",
                                    rows(r.deltas.iter().map(|t| s(&cap_delta(t))).collect()),
                                ),
                                (
                                    "better",
                                    rows(r.better.iter().map(|x| n(*x as f64)).collect()),
                                ),
                                (
                                    "bars",
                                    rows(
                                        bars.get(i)
                                            .map(|v| v.iter().map(|x| n(*x as f64)).collect())
                                            .unwrap_or_default(),
                                    ),
                                ),
                            ],
                        )
                    })
                    .collect(),
            ),
        );
        self.put(
            "Frames",
            "compare-paths",
            rows(c.paths.iter().map(|t| s(&squash(t, PLOT_ASPECT))).collect()),
        );
        self.put("Frames", "chart-y", self.frame_ticks(&c.y));
        self.put("Frames", "chart-x", self.frame_ticks(&c.x));
    }

    /// A session is asked to go to the trash.
    pub(super) fn frames_remove(self: &Rc<Live>, i: i64) {
        let pm = &self.presentmon;
        let Some(f) = usize::try_from(i)
            .ok()
            .and_then(|i| pm.shown.borrow().get(i).cloned())
        else {
            return;
        };
        if self.frames_live(&f) {
            self.refuse("It is still recording.");
            return;
        }
        let e = self.pm_index().get(&f.file_name).cloned();
        let body = format!(
            "{}, {}",
            session_title(e.as_ref(), &f),
            texts::when_text(f.stamp, unix_now())
        );
        *pm.removing.borrow_mut() = Some(f.path);
        self.ask(
            "presentmon-trash",
            "Move this session to the trash?",
            &body,
            &["Move to the trash", "Cancel"],
        );
    }
    pub(super) fn frames_trash(self: &Rc<Live>) {
        let pm = &self.presentmon;
        let Some(path) = pm.removing.borrow_mut().take() else {
            return;
        };
        if let Err(e) = library::trash(&path) {
            self.refuse(&format!(
                "The session could not be moved to the trash.\n{e}"
            ));
            return;
        }
        let name = path
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default();
        if self.pm_index().remove(&name).is_some() {
            self.pm_save_index();
        }
        pm.picks.borrow_mut().retain(|p| *p != path);
        pm.read.borrow_mut().remove(&path);
        self.frames_list();
        self.frames_compare();
        self.pm_tile_changed();
    }
}

#[cfg(test)]
#[path = "presentmon_tests.rs"]
mod tests;
