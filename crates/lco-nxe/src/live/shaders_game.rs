//! A game's own page of the Shaders page (Theme API 1.28, `Shaders.game-*`): one game of SCSKiller with three tabs, Overview,
//! Last play and Settings. The page's state (open, tab, the rows in front, a clear that waits for its answer) and its words are
//! here; `shaders.rs` keeps SCSKiller's processes, the list and the queue. Every word the page shows is made here, so a theme
//! only lays it out.
//! SPDX-License-Identifier: GPL-3.0-only
use super::shaders::{card, id_ok, local_offset, st, st_switch};
use super::shaders_words::{self as w, Game, Kind, QItem};
use super::*;

/// The page's state. The list's cursor cannot move while it is open, so the game is the one the list stands on; its id is kept
/// so that a status read that loses the game closes the page.
#[derive(Default)]
pub(super) struct GamePage {
    pub open: Cell<bool>,
    pub id: RefCell<String>,
    pub tab: Cell<i32>,
    /// the row in front on Overview (an action) and on Settings (a setting)
    pub over: Cell<i32>,
    pub set: Cell<i32>,
    /// the ids of the rows of the tab in front, as last pushed
    pub row_ids: RefCell<Vec<String>>,
    /// a clear that waits for the answer of the question: (game id, what)
    pub clearing: RefCell<Option<(String, &'static str)>>,
    /// the prompts of the page as last made (`shaders_prompts` reads them on every poll)
    pub prompts: RefCell<Vec<(String, String)>>,
    /// what `game <id> --json` said of the game of the page, with the id it was read for (stage 2 of 1.28: the chart, the sessions,
    /// the sources and the settings; None until it arrives, and for good with a SCSKiller that does not have the verb)
    pub detail: RefCell<Option<(String, w::GameDetail)>>,
    /// a read of the detail or of another session is running
    pub reading: Cell<bool>,
    /// 0 = fine so far, 1 = SCSKiller does not have the verb, 2 = the read failed
    pub failed: Cell<u8>,
    /// counts the reads, so that the answer of an older one is dropped
    pub read_gen: Cell<u64>,
    /// the session on show (an index of `detail.sessions`, newest first)
    pub shown: Cell<i32>,
    /// a `set` waits for its answer
    pub setting_busy: Cell<bool>,
}

const TABS: [&str; 3] = ["Overview", "Last play", "Settings"];

/// What the queue says of a game
#[derive(Clone, Copy)]
pub(super) struct InQueue {
    pub working: bool,
    pub paused: bool,
    pub fraction: Option<f32>,
    pub eta: Option<f64>,
}

pub(super) fn in_queue(items: &[QItem], id: &str) -> Option<InQueue> {
    items
        .iter()
        .find(|i| i.game == id && !i.finished())
        .map(|i| InQueue {
            working: i.working(),
            paused: i.paused(),
            fraction: i.fraction(),
            eta: i.eta_seconds,
        })
}

impl Live {
    /// The game of the page: the one the page was opened on, as the status has it now
    pub(super) fn shaders_page_game(&self) -> Option<Game> {
        let id = self.shaders.game.id.borrow().clone();
        let st = self.shaders.status.borrow();
        st.as_ref()?.games.iter().find(|g| g.id == id).cloned()
    }

    /// Everything the page says: the `game-*` members, appended to the list of the Shaders global
    pub(super) fn shaders_game_members(&self, m: &mut Vec<(&'static str, Value, Option<String>)>) {
        let gp = &self.shaders.game;
        let mut put = |k: &'static str, v: Value| m.push((k, v, None));
        let open = gp.open.get();
        put("game-open", b(open));
        if !open {
            gp.prompts.borrow_mut().clear();
            return;
        }
        let Some(g) = self.shaders_page_game() else {
            gp.prompts.borrow_mut().clear();
            return;
        };
        let items = self.shaders_list();
        let q = in_queue(&items, &g.id);
        let paused = self.shaders.paused.get();
        let year = w::year_of(super::presentmon::unix_now());
        let tab = gp.tab.get();
        put(
            "game-tabs",
            strs(&TABS.iter().map(|t| t.to_string()).collect::<Vec<_>>()),
        );
        put("game-tab", n(f64::from(tab)));

        // ---- Overview
        let (verdict, tone) = match self.shaders_failed_why(&g.id).filter(|_| q.is_none()) {
            Some(why) => (w::failed_text(&why), "warn"),
            None => verdict(&g, q, paused),
        };
        put("game-verdict", s(&verdict));
        put("game-verdict-tone", s(tone));
        put(
            "game-progress",
            n(match q {
                Some(InQueue {
                    working: true,
                    fraction: Some(f),
                    ..
                }) => f64::from(f),
                _ => -1.0,
            }),
        );
        let (ring, ring_text, ring_note) = ring(&g);
        put("game-ring", n(ring));
        put("game-ring-text", s(&ring_text));
        put("game-ring-note", s(ring_note));
        put("game-cards", rows(cards(&g, year)));
        let (head, side, segments, text) = play_bar(&g);
        put("game-play-head", s(head));
        put("game-play-side", s(&side));
        put("game-play-segments", rows(segments));
        put("game-play-text", s(&text));
        let detail = gp.detail.borrow();
        let detail = detail
            .as_ref()
            .filter(|(id, _)| *id == g.id)
            .map(|(_, d)| d);
        let mut note = note(&g, q.is_some());
        if note.is_empty()
            && g.last_play.as_ref().is_none_or(|l| l.requests == 0)
            && let Some(sn) = detail.and_then(|d| d.stutter.as_ref())
        {
            note = w::stutter_note(sn, year);
        }
        put("game-note", s(&note));
        let actions = actions(&g, q);
        let action_ids: Vec<String> = actions.iter().map(|a| a.0.clone()).collect();
        put("game-actions-head", s("WHAT YOU CAN DO"));
        put(
            "game-actions",
            rows(
                actions
                    .iter()
                    .map(|a| st_switch(&a.0, &a.1, &a.2, "", a.3))
                    .collect(),
            ),
        );
        let over = cursor_in(gp.over.get(), action_ids.len());
        put(
            "game-help",
            s(&match over {
                Some(i) => help(&g, &action_ids[i]),
                None => nothing_to_do(&g),
            }),
        );
        put("game-facts-head", s("WHERE THE SHADERS COME FROM"));
        put("game-facts", rows(facts(&g, detail)));

        // ---- Last play
        let (mut lhead, mut lside, mut ltext, mut lcards) = last_play(&g);
        let off = local_offset();
        let mut chart = None;
        let mut chart_note = String::new();
        let shown = gp.shown.get();
        let earlier = detail.and_then(|d| d.earlier(shown));
        if let Some(x) = earlier {
            // the status row tells about the last play: none of its words may stand under another one
            lhead = "AN EARLIER SESSION";
            lside = format!(
                "{} \u{b7} {}",
                w::clock_text(x.launch_unix_ms.div_euclid(1000), off, year),
                w::took_text(x.duration_s)
            );
            ltext = String::new();
            lcards = vec![];
        }
        match detail {
            Some(d) => {
                if let Some(f) = &d.frames {
                    lside = format!(
                        "{} \u{b7} {}",
                        w::clock_text(f.launch_unix_ms.div_euclid(1000), off, year),
                        w::took_text(f.duration_ms / 1000.0)
                    );
                    if !f.verdict.is_empty() {
                        ltext = f.verdict.clone();
                    }
                    lcards = last_cards(
                        f,
                        g.last_play
                            .as_ref()
                            .filter(|_| earlier.is_none())
                            .map(|l| l.worst_ms),
                    );
                    chart = w::chart(f);
                    if chart.is_none() {
                        chart_note = "SCSKiller kept no frame times of this play.".into();
                    }
                } else if gp.reading.get() {
                    // another session is being read: the pill moved, so show nothing of the old one
                    chart_note = "Reading that session\u{2026}".into();
                    ltext = String::new();
                    lcards = vec![];
                } else {
                    chart_note = match d.frames_note.as_deref() {
                        Some(w::NO_RECORD) => {
                            "SCSKiller has no record of that session.".to_string()
                        }
                        Some(_) => "It has not been played with a recording yet.".to_string(),
                        None if gp.failed.get() == 2 => {
                            "SCSKiller could not read that session.".to_string()
                        }
                        None => "SCSKiller has no frame times for this play.".to_string(),
                    };
                }
            }
            None if gp.reading.get() => {
                chart_note = "Reading the last play from SCSKiller\u{2026}".into();
            }
            None if gp.failed.get() == 2 => {
                chart_note = "SCSKiller did not answer, so there is no chart.".into();
            }
            None if g.last_play.is_some() => {
                chart_note = "This version of SCSKiller does not share the frame times of a play, so there is no chart yet.".into();
            }
            None => {}
        }
        put("game-last-head", s(lhead));
        put("game-last-side", s(&lside));
        put("game-last-text", s(&ltext));
        match &chart {
            Some(c) => {
                put("game-chart", s(&c.line));
                put("game-chart-area", s(&c.area));
                put(
                    "game-chart-x",
                    rows(c.x_ticks.iter().map(|t| tick(t.0, &t.1)).collect()),
                );
                put(
                    "game-chart-y",
                    rows(c.y_ticks.iter().map(|t| tick(t.0, &t.1)).collect()),
                );
                put(
                    "game-chart-marks",
                    rows(
                        c.marks
                            .iter()
                            .map(|k| {
                                st(&[
                                    ("at", n(k.0)),
                                    ("y", n(k.1)),
                                    ("kind", s(k.2)),
                                    ("width", n(k.3)),
                                ])
                            })
                            .collect(),
                    ),
                );
                put(
                    "game-chart-keys",
                    rows(vec![
                        seg(0.0, "warn", "shader compile"),
                        seg(0.0, "hitch", "other hitch"),
                        seg(0.0, "plain", "loading"),
                    ]),
                );
            }
            None => {
                put("game-chart", s(""));
                put("game-chart-area", s(""));
                put("game-chart-x", rows(vec![]));
                put("game-chart-y", rows(vec![]));
                put("game-chart-marks", rows(vec![]));
                put("game-chart-keys", rows(vec![]));
            }
        }
        put("game-chart-note", s(&chart_note));
        put("game-last-cards", rows(lcards));
        let sessions = detail.map_or(&[][..], |d| d.sessions.as_slice());
        put(
            "game-sessions-head",
            s(if sessions.is_empty() {
                ""
            } else {
                "EARLIER SESSIONS"
            }),
        );
        put(
            "game-sessions-side",
            s(&if sessions.is_empty() {
                String::new()
            } else {
                format!("{} kept", sessions.len())
            }),
        );
        put(
            "game-sessions",
            strs(
                &sessions
                    .iter()
                    .map(|x| w::session_line(x, off, year))
                    .collect::<Vec<_>>(),
            ),
        );
        put(
            "game-session",
            n(if sessions.is_empty() {
                -1.0
            } else {
                f64::from(shown.clamp(0, sessions.len() as i32 - 1))
            }),
        );

        // ---- Settings
        let settings = match detail.filter(|d| !d.settings.is_empty()) {
            Some(d) => detail_settings(d),
            None => settings(&g),
        };
        let setting_ids: Vec<String> = settings.iter().map(|a| a.0.clone()).collect();
        put("game-settings-head", s("SETTINGS FOR THIS GAME"));
        put(
            "game-settings",
            rows(
                settings
                    .iter()
                    .map(|a| st_switch(&a.0, &a.1, &a.2, &a.3, a.4))
                    .collect(),
            ),
        );
        let set = cursor_in(gp.set.get(), setting_ids.len());
        put(
            "game-settings-note",
            s(if settings.is_empty() {
                "SCSKiller cannot set this game up, so there is nothing to change here."
            } else {
                "Up and Down choose a row, A changes it. A row that says \u{2018}Follows Settings\u{2019} takes its value from SCSKiller\u{2019}s own settings."
            }),
        );
        let (title, text) = match set {
            Some(i) => match detail
                .filter(|d| !d.settings.is_empty())
                .and_then(|d| d.settings.iter().find(|x| x.key == setting_ids[i]))
            {
                Some(x) => match setting_words(&g, &x.key) {
                    (t, x2) if !t.is_empty() => (t, x2),
                    _ => (
                        w::setting_label(x).to_uppercase(),
                        w::setting_text(x).unwrap_or_default(),
                    ),
                },
                None => setting_words(&g, &setting_ids[i]),
            },
            None => (String::new(), String::new()),
        };
        put("game-settings-title", s(&title));
        put("game-settings-text", s(&text));
        let rfacts = recording_facts(&g);
        put(
            "game-record-head",
            s(if rfacts.is_empty() {
                ""
            } else {
                "THE RECORDING"
            }),
        );
        put("game-record-facts", rows(rfacts));
        let compile = last_compile(&g, year);
        put(
            "game-last-compile-head",
            s(if compile.is_empty() {
                ""
            } else {
                "LAST COMPILE"
            }),
        );
        put("game-last-compile-text", s(&compile));

        // the cursor of the tab in front, and the ids its rows have
        let (cursor, ids) = match tab {
            0 => (over, action_ids),
            2 => (set, setting_ids),
            _ => (None, Vec::new()),
        };
        put("game-cursor", n(cursor.map_or(-1.0, |i| i as f64)));
        *gp.row_ids.borrow_mut() = ids;

        // the prompts: what A, X and Y do here (the hints are host-made while the page is open)
        let (steam, names) = self.shaders_library();
        let can_play = q.is_none() && Self::shaders_key(&g, &steam, &names).is_some();
        let mut p = Vec::new();
        match tab {
            0 if over.is_some() => p.push(("a".to_string(), "Select".to_string())),
            2 if set.is_some() => p.push(("a".to_string(), "Change".to_string())),
            _ => {}
        }
        if tab == 1 && sessions.len() > 1 {
            p.push(("dpad-h".to_string(), "Sessions".to_string()));
        }
        if can_play {
            p.push(("x".to_string(), "Play".to_string()));
        }
        if q.is_none() && !w::compile_text(g.kind).is_empty() {
            p.push(("y".to_string(), "Add to queue".to_string()));
        }
        p.push(("b".to_string(), "Back".to_string()));
        *gp.prompts.borrow_mut() = p;
    }

    /// The prompts of the page (`Live::poll` puts them in `Input.hints`); None where the theme's zone says them
    pub(super) fn shaders_prompts(&self) -> Option<Vec<(String, String)>> {
        let gp = &self.shaders.game;
        if !gp.open.get() {
            // NXE alone: another theme has zones of its own
            if self.theme_id.is_some() {
                return None;
            }
            let p = self.shaders.list_prompts.borrow().clone();
            if !p.is_empty() {
                return Some(p);
            }
            // without SCSKiller nothing is pushed and the page only says so
            return (!super::shaders::available())
                .then(|| super::mods_menu::word_prompts(&[("b", "Back")]));
        }
        let p = gp.prompts.borrow().clone();
        if p.is_empty() { None } else { Some(p) }
    }

    /// The page's own acts; false when `what` is not one of them
    pub(super) fn shaders_game_act(self: &Rc<Live>, what: &str) -> bool {
        let gp = &self.shaders.game;
        match what {
            "open" => {
                if let Some(g) = self.shaders_game_in_front() {
                    // the list's cursor follows, so that closing the page lands on this game
                    *self.shaders.cursor_id.borrow_mut() = g.id.clone();
                    *gp.id.borrow_mut() = g.id;
                    gp.open.set(true);
                    gp.tab.set(0);
                    gp.over.set(0);
                    gp.set.set(0);
                    // what the last page of this game read does not stand for the next one
                    *gp.detail.borrow_mut() = None;
                    gp.failed.set(0);
                    gp.shown.set(0);
                    gp.setting_busy.set(false);
                    self.shaders_game_read(None);
                    self.shaders_push();
                    // fresh figures for the page
                    self.shaders_refresh();
                }
            }
            "close" => {
                gp.open.set(false);
                // an answer on its way finds the page shut
                gp.read_gen.set(gp.read_gen.get() + 1);
                gp.reading.set(false);
                self.shaders_push();
            }
            w if w.starts_with("game-tab:") => {
                let tab = gp.tab.get();
                let next = match &w["game-tab:".len()..] {
                    "next" => (tab + 1).rem_euclid(TABS.len() as i32),
                    "back" => (tab - 1).rem_euclid(TABS.len() as i32),
                    o => o.parse::<i32>().unwrap_or(tab),
                };
                gp.tab.set(next.clamp(0, TABS.len() as i32 - 1));
                self.shaders_push();
            }
            w if w.starts_with("row:") => self.shaders_game_row(&w["row:".len()..], 1),
            w if w.starts_with("step:") => {
                // "step:<id>:<n>"
                let rest = &w["step:".len()..];
                if let Some((id, n)) = rest.rsplit_once(':')
                    && let Ok(n) = n.parse::<i32>()
                {
                    self.shaders_game_row(id, n);
                }
            }
            w if w.starts_with("session:") => {
                if let Ok(step) = w["session:".len()..].parse::<i32>() {
                    self.shaders_game_session(step);
                }
            }
            _ => return false,
        }
        true
    }

    /// The row `id` of the page acts (A), or steps `n` (Left and Right on a setting)
    fn shaders_game_row(self: &Rc<Live>, id: &str, n: i32) {
        let Some(g) = self.shaders_page_game() else {
            return;
        };
        if !self.shaders.game.row_ids.borrow().iter().any(|r| r == id) {
            return;
        }
        // Settings, once SCSKiller has told them: every row goes through `game <id> set`
        if self.shaders.game.tab.get() == 2 && self.shaders_game_has_settings(&g.id) {
            self.shaders_game_set(&g.id, id, n);
            return;
        }
        let q = in_queue(&self.shaders_list(), &g.id);
        match id {
            "compile" if q.is_none() && !w::compile_text(g.kind).is_empty() => {
                self.shaders_compile(&[g.id.clone()]);
                self.shaders.paused.set(false);
                self.shaders_push();
                self.channels();
            }
            "stop" if q.is_some_and(|q| q.working) => self.shaders_act("stop"),
            "remove" if q.is_some_and(|q| !q.working) => self.shaders_take_out(&g.id),
            "clear-cache" | "clear-recording" if q.is_none() => {
                let what = if id == "clear-cache" {
                    "cache"
                } else {
                    "recording"
                };
                let (title, body) = clear_question(&g, what);
                *self.shaders.game.clearing.borrow_mut() = Some((g.id.clone(), what));
                let (steam, names) = self.shaders_library();
                let key = Self::shaders_key(&g, &steam, &names);
                let (art, has, _, _) = self.shaders_art(&g, key.as_deref());
                self.ask_with(
                    "shaders-clear",
                    &title,
                    &body,
                    &["Clear it", "Keep it"],
                    Some((&g.name, "game", has.then_some(art))),
                );
            }
            "record"
                if !matches!(g.kind, Kind::Unsupported | Kind::Other) && w::recorder_row(&g).2 =>
            {
                let verb = if g.recorder_installed {
                    "uninstall"
                } else {
                    "install"
                };
                self.shaders_change(vec!["record".into(), verb.into(), g.id.clone()]);
            }
            "shared" if !matches!(g.kind, Kind::Unsupported | Kind::Other) => {
                let next = if n < 0 {
                    w::shared_prev(&g)
                } else {
                    w::shared_next(&g)
                };
                self.shaders_change(vec!["shared".into(), g.id.clone(), next.into()]);
            }
            _ => {}
        }
    }

    fn shaders_game_has_settings(&self, id: &str) -> bool {
        self.shaders
            .game
            .detail
            .borrow()
            .as_ref()
            .is_some_and(|(i, d)| i == id && !d.settings.is_empty())
    }

    /// Reads `game <id> --json` for the page (with `--session <launch_unix_ms>` for another play). The answer comes back on the
    /// UI thread; one that finds the page shut, on another game or behind a newer read is dropped.
    fn shaders_game_read(self: &Rc<Live>, session: Option<i64>) {
        let gp = &self.shaders.game;
        let id = gp.id.borrow().clone();
        if !id_ok(&id) {
            return;
        }
        let gen_ = gp.read_gen.get() + 1;
        gp.read_gen.set(gen_);
        gp.reading.set(true);
        let mut args = vec!["game".to_string(), id.clone(), "--json".to_string()];
        if let Some(ms) = session {
            args.push("--session".into());
            args.push(ms.to_string());
        }
        self.shaders_ask(args, std::time::Duration::from_secs(20), move |h, r| {
            h.shaders_game_read_done(&id, gen_, session.is_some(), r);
        });
    }

    fn shaders_game_read_done(
        self: &Rc<Live>,
        id: &str,
        gen_: u64,
        session: bool,
        r: Result<(i32, String), String>,
    ) {
        let gp = &self.shaders.game;
        if !gp.open.get() || *gp.id.borrow() != id || gp.read_gen.get() != gen_ {
            return;
        }
        gp.reading.set(false);
        let parsed = match &r {
            Ok((0, t)) => w::parse_game(t).map_err(|_| 1u8),
            // exit 2 or an unknown command: this SCSKiller does not have the verb
            Ok((2, _)) => Err(1),
            // exit 1 (no such game), a crash, a time-out
            Ok(_) | Err(_) => Err(2),
        };
        match parsed {
            Ok(d) if session => {
                gp.failed.set(0);
                if let Some((_, old)) = gp.detail.borrow_mut().as_mut() {
                    old.frames = d.frames;
                    old.frames_note = d.frames_note;
                }
            }
            Ok(d) => {
                let at = match &d.frames {
                    Some(f) => d
                        .sessions
                        .iter()
                        .position(|x| x.launch_unix_ms == f.launch_unix_ms)
                        .unwrap_or(0),
                    None => 0,
                };
                gp.shown.set(at as i32);
                gp.failed.set(0);
                *gp.detail.borrow_mut() = Some((id.to_string(), d));
            }
            Err(code) if session => {
                gp.failed.set(code);
                if let Some((_, old)) = gp.detail.borrow_mut().as_mut() {
                    old.frames = None;
                    old.frames_note = None;
                }
            }
            Err(code) => gp.failed.set(code),
        }
        self.shaders_push();
    }

    /// Left and Right on Last play: `step` sessions on (the newest is first; the ends stop, so that Left on the newest
    /// does not jump to the oldest, which may stand off the end of the row)
    fn shaders_game_session(self: &Rc<Live>, step: i32) {
        let gp = &self.shaders.game;
        let ask = {
            let mut d = gp.detail.borrow_mut();
            let Some((_, d)) = d.as_mut().filter(|(i, _)| *i == *gp.id.borrow()) else {
                return;
            };
            let Some(to) = session_target(gp.shown.get(), step, d.sessions.len()) else {
                return;
            };
            gp.shown.set(to);
            d.turn_to(to as usize)
        };
        match ask {
            Some(ms) => self.shaders_game_read(Some(ms)),
            None => {
                // it is on the page: the answer of a read that still runs is not wanted any more
                gp.read_gen.set(gp.read_gen.get() + 1);
                gp.reading.set(false);
                gp.failed.set(0);
            }
        }
        self.shaders_push();
    }

    /// A or Left and Right on a setting: the value `step` places on goes to SCSKiller; the row shows it once SCSKiller has said it took it
    fn shaders_game_set(self: &Rc<Live>, game: &str, key: &str, step: i32) {
        let gp = &self.shaders.game;
        if gp.setting_busy.get() || !id_ok(game) {
            return;
        }
        let value = {
            let d = gp.detail.borrow();
            let Some((_, d)) = d.as_ref().filter(|(i, _)| i == game) else {
                return;
            };
            let Some(x) = d.settings.iter().find(|x| x.key == key && x.can_change) else {
                return;
            };
            match w::setting_step(x, step) {
                Some(v) => v,
                None => return,
            }
        };
        gp.setting_busy.set(true);
        let id = game.to_string();
        let args = vec![
            "game".to_string(),
            id.clone(),
            "set".to_string(),
            key.to_string(),
            value,
            "--json".to_string(),
        ];
        self.shaders_ask(args, std::time::Duration::from_secs(20), move |h, r| {
            h.shaders_game_set_done(&id, r);
        });
    }

    fn shaders_game_set_done(self: &Rc<Live>, id: &str, r: Result<(i32, String), String>) {
        let gp = &self.shaders.game;
        gp.setting_busy.set(false);
        let answer = match &r {
            Ok((_, t)) if !t.trim().is_empty() => w::parse_set(t),
            _ => Err("SCSKiller could not change that.".to_string()),
        };
        // an exit code of 0 with an answer that is not a `set` is no success either
        match answer {
            Ok(list) if !list.is_empty() && matches!(r, Ok((0, _))) => {
                if let Some((i, d)) = gp.detail.borrow_mut().as_mut()
                    && i == id
                {
                    d.settings = list;
                }
                self.shaders_push();
                // the status row may say something else now (a recorder, shared hashes)
                self.shaders_refresh();
            }
            Ok(_) => self.toast("SCSKiller could not change that."),
            Err(msg) => self.toast(&msg),
        }
    }

    /// The answer to "Clear the shader cache?" or "Clear the recording?"
    pub(super) fn shaders_clear_answered(self: &Rc<Live>, yes: bool) {
        let Some((id, what)) = self.shaders.game.clearing.borrow_mut().take() else {
            return;
        };
        if !yes {
            return;
        }
        let args: Vec<String> = match what {
            "cache" => vec!["cache".into(), "clear".into(), id],
            _ => vec!["record".into(), "clear".into(), id],
        };
        // SCSKiller asks once more on its own input; "y" answers it
        self.shaders_change_in(args, Some("y\n"));
    }

    /// The cursor of the page moved (`Shaders.select(i)` while it is open)
    pub(super) fn shaders_game_select(self: &Rc<Live>, i: i64) {
        let gp = &self.shaders.game;
        let count = gp.row_ids.borrow().len() as i64;
        let at = i.clamp(0, (count - 1).max(0)) as i32;
        match gp.tab.get() {
            0 => gp.over.set(at),
            2 => gp.set.set(at),
            _ => {}
        }
        self.shaders_push();
    }

    /// A status read: a game that is gone closes its page
    pub(super) fn shaders_game_check(self: &Rc<Live>) {
        let gp = &self.shaders.game;
        if gp.open.get() && self.shaders_page_game().is_none() {
            gp.open.set(false);
        }
    }
}

fn cursor_in(at: i32, count: usize) -> Option<usize> {
    if count == 0 {
        None
    } else {
        Some((at.max(0) as usize).min(count - 1))
    }
}

fn strs(v: &[String]) -> Value {
    rows(v.iter().map(|t| s(t)).collect())
}

fn tick(at: f64, text: &str) -> Value {
    st(&[("at", n(at)), ("text", s(text))])
}

/// The four figures under the chart, as the page's cards
fn last_cards(f: &w::Frames, worst_ms: Option<f64>) -> Vec<Value> {
    w::last_cards(f, worst_ms)
        .iter()
        .map(|c| card(&c.0, &c.1, &c.2))
        .collect()
}

/// The rows of the Settings tab from SCSKiller's list: (id, label, value, detail, enabled)
fn detail_settings(d: &w::GameDetail) -> Vec<(String, String, String, String, bool)> {
    d.settings
        .iter()
        .map(|x| {
            let why = match &x.why_not {
                Some(y) if !x.can_change => w::short_why(y),
                _ => String::new(),
            };
            (
                x.key.clone(),
                w::setting_label(x),
                w::setting_value(x),
                why,
                x.can_change,
            )
        })
        .collect()
}

fn seg(share: f64, tone: &str, label: &str) -> Value {
    st(&[("share", n(share)), ("tone", s(tone)), ("label", s(label))])
}

// ---- words

/// The strip under the name, and its tone
pub(super) fn verdict(g: &Game, q: Option<InQueue>, paused: bool) -> (String, &'static str) {
    if let Some(q) = q {
        let mut parts = vec![if q.working {
            "Compiling now".to_string()
        } else {
            "Waiting in the queue".to_string()
        }];
        if let (true, Some(f)) = (q.working, q.fraction) {
            parts.push(format!("{}%", (f * 100.0).floor() as u32));
        }
        if paused || q.paused {
            parts.push("paused".into());
        } else if let (true, Some(e)) = (q.working, q.eta) {
            parts.push(w::left_text(e));
        }
        return (parts.join(" \u{b7} "), "busy");
    }
    match g.kind {
        Kind::Warmed => {
            let mut t = "Ready to play \u{b7} compiled for your driver.".to_string();
            if let Some(l) = g.last_play.as_ref().filter(|l| l.requests > 0) {
                if l.compiles == 0 {
                    t += " Nothing had to compile last time you played.";
                } else {
                    t += &format!(
                        " {} {} to compile last time you played.",
                        w::thousands(l.compiles),
                        if l.compiles == 1 { "pipeline had" } else { "pipelines had" }
                    );
                }
            }
            (t, "good")
        }
        Kind::Stale if w::driver_changed(g) => (
            "Out of date \u{b7} the graphics driver changed, so the game would stutter until it is compiled again.".into(),
            "warn",
        ),
        Kind::Stale => (format!("More to compile \u{b7} {}", w::stale_text(g)), "warn"),
        Kind::Ready => {
            let mut t = "Not compiled yet \u{b7} compile it before you play, so the game does not stutter while it builds its shaders itself.".to_string();
            if let Some(e) = g.estimate_seconds {
                t += &format!(" It takes {}.", w::span_text(e));
            }
            (t, "warn")
        }
        Kind::NeedsRecording => (
            "Needs a recording \u{b7} play it for about 5 minutes with Record while I play on, so SCSKiller sees what it needs.".into(),
            "warn",
        ),
        Kind::NeedsOfflineSession => (
            "Needs you \u{b7} start the game once with a connection, so its files are complete.".into(),
            "warn",
        ),
        Kind::NeedsSteamStart => (
            "Needs you \u{b7} start Steam once, so it has the game\u{2019}s shader download.".into(),
            "warn",
        ),
        Kind::Unsupported | Kind::Other => (
            match &g.anti_cheat {
                Some(a) => format!("Not supported \u{b7} its anti-cheat ({a}) keeps SCSKiller out."),
                None => "Not supported \u{b7} SCSKiller cannot read this game\u{2019}s shaders yet.".into(),
            },
            "bad",
        ),
    }
}

/// The ring: SCSKiller's coverage of the game's pipelines
fn ring(g: &Game) -> (f64, String, &'static str) {
    match g.covered_percent {
        Some(p) => (
            (p as f64 / 100.0).clamp(0.0, 1.0),
            format!("{p}%"),
            "covered",
        ),
        None => (-1.0, String::new(), ""),
    }
}

/// The three figures beside the ring
fn cards(g: &Game, year: i32) -> Vec<Value> {
    let warm = matches!(g.kind, Kind::Warmed | Kind::Stale);
    let (time, tnote) = match (warm, g.warm_seconds, g.estimate_seconds) {
        (true, Some(t), _) => {
            let day = g
                .warmed_at
                .as_deref()
                .map(|a| w::date_text(a, year))
                .unwrap_or_default();
            (
                w::took_text(t),
                if day.is_empty() {
                    "last compile".to_string()
                } else {
                    format!("last compile, {day}")
                },
            )
        }
        (_, _, Some(e)) => (w::span_text(e), "estimated".to_string()),
        _ => (String::new(), String::new()),
    };
    let (disk, dnote) = match (g.cache_bytes, g.estimate_bytes) {
        (Some(c), _) if c > 0 => (w::bytes_text(c), "driver cache"),
        (_, Some(e)) if e > 0 => (w::bytes_text(e), "when compiled"),
        _ => (String::new(), ""),
    };
    let shaders = g.shaders.map(w::thousands).unwrap_or_default();
    let pnote = match g.pipelines {
        Some(p) => format!("{} pipelines", w::thousands(p)),
        None => String::new(),
    };
    vec![
        card("Compile time", &time, &tnote),
        card("On disk", &disk, dnote),
        card("Shaders", &shaders, &pnote),
    ]
}

/// The bar of the last play: head, side, parts, or one sentence in its place
fn play_bar(g: &Game) -> (&'static str, String, Vec<Value>, String) {
    let head = "LAST TIME YOU PLAYED";
    match g.last_play.as_ref().filter(|l| l.requests > 0) {
        Some(l) => {
            let share = |x: u64| (x as f64 / l.requests as f64).clamp(0.0, 1.0);
            // a part with nothing in it draws no bar and needs no key
            let segments = [
                (l.cache_hits, "good", "from the cache"),
                (l.compiles, "warn", "compiled as you played"),
                (l.from_library, "info", "from the game\u{2019}s files"),
            ]
            .into_iter()
            .filter(|(n, _, _)| *n > 0)
            .map(|(n, tone, what)| seg(share(n), tone, &format!("{} {what}", w::thousands(n))))
            .collect();
            (head, w::took_text(l.seconds), segments, String::new())
        }
        None => (
            head,
            String::new(),
            vec![],
            match g.kind {
                Kind::NeedsRecording => {
                    "Play it with Record while I play on, and what happened shows here.".into()
                }
                Kind::Unsupported | Kind::Other => String::new(),
                _ => "Not played since SCSKiller started watching it.".into(),
            },
        ),
    }
}

/// The note under the bar
fn note(g: &Game, busy: bool) -> String {
    if busy {
        return "Keep the game closed while it compiles.".into();
    }
    let short = g.covered_percent.is_some_and(|p| p < 100);
    if matches!(g.kind, Kind::Warmed | Kind::Stale) && g.recorder_installed && short {
        return "SCSKiller hasn\u{2019}t seen how the game sets the rest up yet. Keep playing with recording on: what it sees goes into the next compile.".into();
    }
    let refused = w::refused_note(g);
    if !refused.is_empty() {
        return refused;
    }
    if let Some(t) = g.no_stutter.as_deref().filter(|t| !t.trim().is_empty()) {
        return t.trim().to_string();
    }
    String::new()
}

/// The rows of what can be done: (id, label, value, enabled)
fn actions(g: &Game, q: Option<InQueue>) -> Vec<(String, String, String, bool)> {
    let mut out = Vec::new();
    let busy = q.is_some();
    match q {
        Some(q) if q.working => out.push((
            "stop".to_string(),
            "Stop compiling".to_string(),
            String::new(),
            true,
        )),
        Some(_) => out.push((
            "remove".to_string(),
            "Take out of the queue".to_string(),
            String::new(),
            true,
        )),
        None => {
            let label = w::compile_text(g.kind);
            if !label.is_empty() {
                out.push((
                    "compile".to_string(),
                    label.to_string(),
                    compile_span(g),
                    true,
                ));
            }
        }
    }
    if let Some(c) = g.cache_bytes.filter(|c| *c > 0) {
        out.push((
            "clear-cache".to_string(),
            "Clear shader cache".to_string(),
            w::bytes_text(c),
            !busy,
        ));
    }
    let recorded = g.recorded_pipelines.unwrap_or(0);
    if recorded > 0 || g.recording_bytes.is_some_and(|b| b > 0) {
        out.push((
            "clear-recording".to_string(),
            "Clear recording".to_string(),
            match g.recording_bytes {
                Some(b) if b > 0 => w::bytes_text(b),
                _ => format!("{} pipelines", w::thousands(recorded)),
            },
            !busy,
        ));
    }
    out
}

/// "about 2 s": how long the compile row's work takes
fn compile_span(g: &Game) -> String {
    match (g.kind, g.estimate_seconds, g.warm_seconds) {
        (Kind::Warmed, _, Some(t)) => w::span_text(t),
        (_, Some(e), _) => w::span_text(e),
        _ => String::new(),
    }
}

/// The sentence about an action row
fn help(g: &Game, id: &str) -> String {
    match id {
        "compile" => {
            let span = compile_span(g);
            let with = |lead: &str| {
                if span.is_empty() {
                    format!("{lead}.")
                } else {
                    format!("{lead}, {span}.")
                }
            };
            match g.kind {
                Kind::Warmed => {
                    if span.is_empty() {
                        "Compiles this game\u{2019}s shaders into the driver cache again.".into()
                    } else {
                        format!(
                            "Compiles this game\u{2019}s shaders into the driver cache again. Nothing new is waiting, so it takes {span}."
                        )
                    }
                }
                Kind::Stale if w::driver_changed(g) => {
                    with("Compiles everything again for the new driver")
                }
                Kind::Stale => match g.new_pipelines {
                    Some(p) => with(&format!(
                        "Compiles the {} pipelines SCSKiller found since the last compile",
                        w::thousands(p)
                    )),
                    None => with("Compiles what SCSKiller found since the last compile"),
                },
                _ => {
                    if span.is_empty() {
                        "Compiles the game\u{2019}s shaders into the driver cache before you play, so the game does not stutter while it builds them itself.".into()
                    } else {
                        format!(
                            "Compiles the game\u{2019}s shaders into the driver cache before you play, {span}, so the game does not stutter while it builds them itself."
                        )
                    }
                }
            }
        }
        "stop" => "Stops the compile. What is in the driver cache so far stays there.".into(),
        "remove" => "Takes the game out of the queue. Nothing on the disk changes.".into(),
        "clear-cache" => format!(
            "Deletes what SCSKiller compiled for this game from the driver cache ({}). The game stutters again until it is compiled.",
            g.cache_bytes.map(w::bytes_text).unwrap_or_default()
        ),
        "clear-recording" => format!(
            "Deletes what Record while I play saw of this game ({} pipelines). The next compile only knows what the game\u{2019}s files say.",
            w::thousands(g.recorded_pipelines.unwrap_or(0))
        ),
        _ => String::new(),
    }
}

/// The help line when the page has no action rows
fn nothing_to_do(g: &Game) -> String {
    match (g.kind, &g.anti_cheat) {
        (Kind::Unsupported | Kind::Other, Some(a)) => {
            format!("Its anti-cheat ({a}) keeps SCSKiller out, so there is nothing to do here.")
        }
        (Kind::Unsupported | Kind::Other, None) => {
            "SCSKiller cannot read this game\u{2019}s shaders yet, so there is nothing to do here."
                .into()
        }
        _ => "Nothing to do here until SCSKiller has what it needs.".into(),
    }
}

/// The facts under the rows
fn facts(g: &Game, detail: Option<&w::GameDetail>) -> Vec<Value> {
    // SCSKiller's own list, when it was read: the rows with something in them, the plan first, as many as fit
    if let Some(d) = detail {
        let rows: Vec<Value> = d
            .sources
            .iter()
            .filter(|r| r.count > 0)
            .take(5)
            .map(|r| {
                let (label, value, note) = w::source_row(r);
                card(&label, &value, &note)
            })
            .collect();
        if !rows.is_empty() {
            return rows;
        }
    }
    let mut out = Vec::new();
    // the pipelines stand in the Shaders figure above: this row keeps to the shaders, so that it fits beside its label
    if let Some(sh) = g.shaders {
        out.push(card(
            "In the game\u{2019}s files",
            &format!("{} shaders", w::thousands(sh)),
            "",
        ));
    }
    if !matches!(g.kind, Kind::Unsupported | Kind::Other) {
        out.push(match g.recorded_pipelines {
            Some(r) if r > 0 => card(
                "Your play recordings",
                &format!("{} pipelines", w::thousands(r)),
                "",
            ),
            _ if g.recorder_installed => card("Your play recordings", "none yet", "recording on"),
            _ => card("Your play recordings", "none", "recording off"),
        });
    }
    if let Some(l) = g.launch_line.as_deref().filter(|l| !l.trim().is_empty()) {
        out.push(card("Launch options", l.trim(), "added by SCSKiller"));
    }
    out
}

/// The Last play tab without SCSKiller's frames: head, side, sentence, figures
fn last_play(g: &Game) -> (&'static str, String, String, Vec<Value>) {
    let head = "LAST TIME YOU PLAYED";
    let Some(l) = g.last_play.as_ref().filter(|l| l.requests > 0) else {
        let text = match g.kind {
            Kind::NeedsRecording => {
                "Play it with Record while I play on, and what happened shows here.".to_string()
            }
            Kind::Unsupported | Kind::Other => String::new(),
            _ => "Not played since SCSKiller started watching it.".to_string(),
        };
        return (head, String::new(), text, vec![]);
    };
    let took = w::took_text(l.seconds);
    let mut text = if l.compiles == 0 {
        format!(
            "{took}: nothing had to compile while you played; {} pipelines came from the driver cache.",
            w::thousands(l.cache_hits)
        )
    } else {
        format!(
            "{took}: {} {} to compile while you played, the slowest took {} ms; {} came from the driver cache.",
            w::thousands(l.compiles),
            if l.compiles == 1 {
                "pipeline had"
            } else {
                "pipelines had"
            },
            l.worst_ms.round() as u64,
            w::thousands(l.cache_hits)
        )
    };
    if l.startup_compiles > 0 {
        text += &format!(
            " {} of {} compiled while the game started.",
            w::thousands(l.startup_compiles),
            if l.startup_compiles == 1 {
                "those"
            } else {
                "them"
            }
        );
    }
    let pct = w::cached_percent(l)
        .map(|p| format!("{p}% of what it asked for"))
        .unwrap_or_default();
    let cards = vec![
        card("From the cache", &w::thousands(l.cache_hits), &pct),
        card(
            "Compiled while playing",
            &w::thousands(l.compiles),
            &if l.compiles == 0 {
                "none".to_string()
            } else if l.startup_compiles > 0 {
                format!(
                    "slowest {} ms \u{b7} {} at start",
                    l.worst_ms.round() as u64,
                    w::thousands(l.startup_compiles)
                )
            } else {
                format!("slowest {} ms", l.worst_ms.round() as u64)
            },
        ),
        card(
            "From the game\u{2019}s files",
            &w::thousands(l.from_library),
            "its own library",
        ),
        card(
            "Asked for",
            &w::thousands(l.requests),
            &format!("pipelines in {took}"),
        ),
    ];
    (head, took, text, cards)
}

/// The rows of the Settings tab: (id, label, value, detail, enabled)
fn settings(g: &Game) -> Vec<(String, String, String, String, bool)> {
    if matches!(g.kind, Kind::Unsupported | Kind::Other) {
        return vec![];
    }
    let (value, detail, enabled) = w::recorder_row(g);
    vec![
        (
            "record".into(),
            "Record while I play".into(),
            value,
            detail,
            enabled,
        ),
        (
            "shared".into(),
            "Shared shader hashes".into(),
            w::shared_value(g).into(),
            String::new(),
            true,
        ),
    ]
}

/// The head and the explanation of a setting
fn setting_words(g: &Game, id: &str) -> (String, String) {
    match id {
        "record" => {
            let mut t = "Puts a small d3d12.dll beside the game that catches the shaders the plan missed and times them, so the next compile covers them and Last play can count what stuttered. Take it out any time.".to_string();
            if let Some(why) = g.recorder_off_why.as_deref().filter(|w| !g.recorder_installed && !w.trim().is_empty()) {
                t += &format!(" Off now: {}", why.trim().trim_end_matches('.'));
                t.push('.');
            } else if g.anti_cheat.is_none() {
                t += " If the game has anti-cheat that SCSKiller did not detect, leave this off.";
            }
            ("RECORD WHILE I PLAY".into(), t)
        }
        "shared" => (
            "SHARED SHADER HASHES".into(),
            "Shares the hashes of this game\u{2019}s pipelines with SCSKiller\u{2019}s community database, so other players\u{2019} recordings fill in what yours missed. \u{2018}Follows Settings\u{2019} takes SCSKiller\u{2019}s own choice.".into(),
        ),
        _ => (String::new(), String::new()),
    }
}

/// The facts of the recording; empty when there is none
fn recording_facts(g: &Game) -> Vec<Value> {
    let recorded = g.recorded_pipelines.unwrap_or(0);
    let bytes = g.recording_bytes.unwrap_or(0);
    if recorded == 0 && bytes == 0 {
        return vec![];
    }
    let mut out = Vec::new();
    if bytes > 0 {
        out.push(card("Size", &w::bytes_text(bytes), ""));
    }
    out.push(card("Pipelines recorded", &w::thousands(recorded), ""));
    if g.recording_paused {
        out.push(card("Recording", "paused", ""));
    }
    out
}

/// "Compiled Dec 18 in 2 s for driver 620.85.02. Nothing failed. It uses 377 MB of disk space."; "" before any compile
fn last_compile(g: &Game, year: i32) -> String {
    if !matches!(g.kind, Kind::Warmed | Kind::Stale) {
        return String::new();
    }
    let Some(at) = g.warmed_at.as_deref() else {
        return String::new();
    };
    let day = w::date_text(at, year);
    let mut t = "Compiled".to_string();
    if !day.is_empty() {
        t += &format!(" {day}");
    }
    if let Some(s) = g.warm_seconds {
        t += &format!(" in {}", w::took_text(s));
    }
    if let Some(d) = g.warmed_driver.as_deref() {
        t += &format!(" for driver {d}");
    }
    t.push('.');
    match g.warm_failed {
        Some(0) | None => t += " Nothing failed.",
        Some(1) => t += " 1 pipeline was refused by the driver.",
        Some(f) => t += &format!(" {} pipelines were refused by the driver.", w::thousands(f)),
    }
    if let Some(c) = g.cache_bytes.filter(|c| *c > 0) {
        t += &format!(" It uses {} of disk space.", w::bytes_text(c));
    }
    t
}

/// The question before a clear: (title, body)
fn clear_question(g: &Game, what: &str) -> (String, String) {
    if what == "cache" {
        (
            "Clear the shader cache?".into(),
            format!(
                "Deletes the {} SCSKiller compiled for {} from the driver cache. The game stutters again until it is compiled.",
                g.cache_bytes.map(w::bytes_text).unwrap_or_default(),
                g.name
            ),
        )
    } else {
        (
            "Clear the recording?".into(),
            format!(
                "Deletes what Record while I play saw of {} ({} pipelines). The next compile only knows what the game\u{2019}s files say.",
                g.name,
                w::thousands(g.recorded_pipelines.unwrap_or(0))
            ),
        )
    }
}

/// The session `step` places on from `shown`, among `len` sessions (the newest first); None when that is no move:
/// a step past either end stops at that end instead of wrapping round
fn session_target(shown: i32, step: i32, len: usize) -> Option<i32> {
    let last = i32::try_from(len.checked_sub(1)?).ok()?;
    let to = shown.saturating_add(step).clamp(0, last);
    (to != shown).then_some(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL: &str = include_str!("../../../../research/scskiller-frontend/status-real.json");

    fn game(id: &str) -> Game {
        w::parse_status(REAL)
            .unwrap()
            .games
            .into_iter()
            .find(|g| g.id == id)
            .unwrap()
    }
    fn label(v: &Value, k: &str) -> String {
        match v {
            Value::Struct(st) => match st.get_field(k) {
                Some(Value::String(t)) => t.to_string(),
                Some(Value::Number(x)) => x.to_string(),
                Some(Value::Bool(x)) => x.to_string(),
                _ => String::new(),
            },
            _ => String::new(),
        }
    }

    #[test]
    fn the_witcher_overview() {
        let g = game("steam:292030");
        let (v, tone) = verdict(&g, None, false);
        assert_eq!(tone, "good");
        assert!(v.starts_with("Ready to play"), "{v}");
        assert!(v.contains("17 pipelines had to compile"), "{v}");
        let (r, rt, rn) = ring(&g);
        assert_eq!((rt.as_str(), rn), ("96%", "covered"));
        assert!((r - 0.96).abs() < 0.001);
        let c = cards(&g, 2026);
        assert_eq!(label(&c[0], "label"), "Compile time");
        assert_eq!(label(&c[0], "value"), "2 s");
        assert_eq!(label(&c[0], "note"), "last compile, Dec 18");
        assert_eq!(label(&c[1], "value"), "377 MB");
        assert_eq!(label(&c[2], "value"), "30,018");
        assert_eq!(label(&c[2], "note"), "64,832 pipelines");
        let (head, side, segs, text) = play_bar(&g);
        assert_eq!(head, "LAST TIME YOU PLAYED");
        assert_eq!(side, "4 min");
        // the Witcher's play took nothing from the game's files: two parts, not three
        assert_eq!(segs.len(), 2);
        assert!(text.is_empty());
        assert_eq!(label(&segs[0], "label"), "491 from the cache");
        assert_eq!(label(&segs[1], "label"), "17 compiled as you played");
        assert_eq!(label(&segs[1], "tone"), "warn");
        let a = actions(&g, None);
        let ids: Vec<&str> = a.iter().map(|a| a.0.as_str()).collect();
        assert_eq!(ids, ["compile", "clear-cache", "clear-recording"]);
        assert_eq!(a[0].1, "Compile again");
        assert_eq!(a[0].2, "about 2 s");
        assert_eq!(a[1].2, "377 MB");
        assert_eq!(a[2].2, "627 KB");
        assert!(help(&g, "compile").contains("about 2 s"));
        // the recorder is on and 4% is not covered: the tip
        assert!(
            note(&g, false).contains("Keep playing"),
            "{}",
            note(&g, false)
        );
        assert!(note(&g, true).starts_with("Keep the game closed"));
    }

    #[test]
    fn busy_and_other_kinds() {
        let g = game("steam:292030");
        let q = InQueue {
            working: true,
            paused: false,
            fraction: Some(0.41),
            eta: Some(120.0),
        };
        let (v, tone) = verdict(&g, Some(q), false);
        assert_eq!(tone, "busy");
        assert_eq!(v, "Compiling now \u{b7} 41% \u{b7} about 2 min left");
        let (v, _) = verdict(&g, Some(q), true);
        assert_eq!(v, "Compiling now \u{b7} 41% \u{b7} paused");
        let a = actions(&g, Some(q));
        assert_eq!(a[0].0, "stop");
        assert!(!a[1].3, "the clears are off while it compiles");
        let waiting = InQueue {
            working: false,
            paused: false,
            fraction: None,
            eta: None,
        };
        assert_eq!(actions(&g, Some(waiting))[0].1, "Take out of the queue");
        assert_eq!(verdict(&g, Some(waiting), false).0, "Waiting in the queue");
        // DOOM: the driver changed
        let d = game("steam:782330");
        let (v, tone) = verdict(&d, None, false);
        assert_eq!(tone, "warn");
        assert!(v.starts_with("Out of date"), "{v}");
        assert!(help(&d, "compile").starts_with("Compiles everything again"));
        // DRAGON BALL needs a recording: no compile row, the bar's sentence, the recording verdict
        let db = game("steam-shortcut:3138108890");
        assert_eq!(db.kind, Kind::NeedsRecording);
        assert!(actions(&db, None).iter().all(|a| a.0 != "compile"));
        let (v, tone) = verdict(&db, None, false);
        assert!(v.starts_with("Needs a recording"), "{v}");
        assert_eq!(tone, "warn");
        let (_, _, segs, text) = play_bar(&db);
        assert!(segs.is_empty());
        assert!(!text.is_empty());
        // Monster Hunter Wilds: 16 refused at the last compile
        let mh = game("steam:2246340");
        assert!(
            last_compile(&mh, 2026).contains("16 pipelines were refused"),
            "{}",
            last_compile(&mh, 2026)
        );
    }

    #[test]
    fn settings_and_last_play() {
        let g = game("steam:292030");
        let s = settings(&g);
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].0.as_str(), s[0].2.as_str()), ("record", "On"));
        assert_eq!(s[1].2, "Follows Settings");
        let (title, text) = setting_words(&g, "record");
        assert_eq!(title, "RECORD WHILE I PLAY");
        assert!(text.contains("d3d12.dll"));
        let r = recording_facts(&g);
        assert_eq!(label(&r[0], "value"), "627 KB");
        assert_eq!(label(&r[1], "value"), "690");
        assert_eq!(
            last_compile(&g, 2026),
            "Compiled Dec 18 in 2 s for driver 620.85.02. Nothing failed. It uses 377 MB of disk space."
        );
        let (head, side, text, cards) = last_play(&g);
        assert_eq!(head, "LAST TIME YOU PLAYED");
        assert_eq!(side, "4 min");
        assert!(
            text.starts_with("4 min: 17 pipelines had to compile"),
            "{text}"
        );
        assert_eq!(cards.len(), 4);
        // 527 asked for, 17 compiled: 510 of 527 needed no compile
        assert_eq!(label(&cards[0], "note"), "96% of what it asked for");
        // Cyberpunk: 14 of its 144 compiles came while it started
        let (_, _, ctext, ccards) = last_play(&game("steam:1091500"));
        assert!(
            ctext.ends_with("14 of them compiled while the game started."),
            "{ctext}"
        );
        assert_eq!(
            label(&ccards[1], "note"),
            "slowest 169 ms \u{b7} 14 at start"
        );
        let (t, b) = clear_question(&g, "cache");
        assert_eq!(t, "Clear the shader cache?");
        assert!(b.contains("377 MB"));
        // a game that cannot be compiled has no settings and says why
        let blocked = w::parse_status(REAL)
            .unwrap()
            .games
            .into_iter()
            .find(|g| matches!(g.kind, Kind::Unsupported | Kind::Other));
        if let Some(bl) = blocked {
            assert!(settings(&bl).is_empty());
            assert_eq!(verdict(&bl, None, false).1, "bad");
            assert!(!nothing_to_do(&bl).is_empty());
        }
        assert_eq!(cursor_in(5, 3), Some(2));
        assert_eq!(cursor_in(-1, 3), Some(0));
        assert_eq!(cursor_in(0, 0), None);
    }

    const DETAIL: &str = include_str!("../../../../tests/nxe-net/fake/game-steam:292030.json");

    #[test]
    fn the_detail_replaces_the_stage_one_rows() {
        let g = game("steam:292030");
        let d = w::parse_game(DETAIL).unwrap();
        // without it: the stage-1 rows
        assert_eq!(settings(&g).len(), 2);
        let f = facts(&g, None);
        assert_eq!(label(&f[0], "label"), "In the game\u{2019}s files");
        // with it: SCSKiller's list, five rows at most, the plan first
        let f = facts(&g, Some(&d));
        assert_eq!(f.len(), 5);
        assert_eq!(label(&f[0], "label"), "In the plan");
        assert_eq!(label(&f[0], "value"), "64,832 pipelines");
        assert_eq!(label(&f[1], "label"), "Your play recordings");
        let rows = detail_settings(&d);
        assert_eq!(rows.len(), 8);
        assert_eq!(rows[0].2, "Default (on)");
        // a row that cannot be changed is off and says why
        assert!(!rows[2].4);
        assert_eq!(rows[2].3, "no mod's d3d12.dll in the game folder");
        assert!(rows[3].4);
        let c = last_cards(d.frames.as_ref().unwrap(), Some(48.0));
        assert_eq!(c.len(), 4);
        assert_eq!(label(&c[0], "label"), "From the cache");
    }

    #[test]
    fn a_session_step_stops_at_the_ends() {
        assert_eq!(session_target(0, 1, 3), Some(1));
        assert_eq!(session_target(0, -1, 3), None);
        assert_eq!(session_target(2, 1, 3), None);
        assert_eq!(session_target(1, 5, 3), Some(2));
        assert_eq!(session_target(0, 0, 3), None);
        assert_eq!(session_target(0, 1, 1), None);
        assert_eq!(session_target(0, 1, 0), None);
    }
}
