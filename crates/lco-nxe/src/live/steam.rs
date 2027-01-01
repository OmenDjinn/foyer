//! Steam's own questions answered in the console: the agreement of a game, the way to start one that has
//! more than one (regular or VR) and the "Processing Vulkan shaders" wait are pages of the theme, and the
//! Steam client stays out of sight while a Steam game starts and runs. The Millennium plugin
//! `lutris-console` tells what Steam waits for (`lco_core::steam_bridge`); the console answers. The
//! agreement is never accepted by itself: only the Accept button writes `eula-accept`, every time.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::steam_bridge::{self as bridge};
use lco_desktop::steam_hide::SteamHide;
pub(super) use lco_services::steam::*;
use lco_services::steam::{Kind, View};
use std::sync::mpsc;

/// How often the bridge is looked at while a Steam game starts or runs.
const EVERY: Duration = Duration::from_millis(300);
/// A Steam group that went while its Steam is gone too: how long the launch may still wait for the
/// game (`Launching::since` is moved so that the 180 s launch timeout is at most this far away).
const STEAM_HANDOVER_LEFT: Duration = Duration::from_secs(150);

/// Why Steam cannot start lean: nothing would take that off again before a game.
const LEAN_NEEDS_PLUGIN: &str = "It needs the console's plugin in Steam (Millennium), which is off, out of date or \
                                 did not answer the last time.";

/// The splash's failure when that Steam never came.
const STEAM_DID_NOT_START: &str = "Steam did not start.";

/// What the hide worker is asked.
enum Job {
    Set(bool, bool),
    Show,
}

pub(super) struct Steam {
    m: RefCell<Machine>,
    /// the bridge's folder (the tracker reads it too)
    pub(super) dir: PathBuf,
    /// the same when it is not the bridge's: see [`own_dir`]
    pub(super) own: Option<PathBuf>,
    /// the worker that owns `SteamHide`: its calls block on D-Bus
    worker: RefCell<Option<mpsc::Sender<Job>>>,
    /// told when the worker has ended (its last call unhides Steam)
    done: RefCell<Option<mpsc::Receiver<()>>>,
    timer: Timer,
}

/// The folder that stands in for the bridge's where Steam's questions are only tried (`NXE_STEAM_DIR`). A test always has one, which is
/// not there until the test makes it: it never reads or answers the Steam of this computer.
fn own_dir() -> Option<PathBuf> {
    #[cfg(test)]
    {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Some(std::env::temp_dir().join(format!("lco-nxe-steam-{}-{n}", std::process::id())))
    }
    #[cfg(not(test))]
    std::env::var_os("NXE_STEAM_DIR").map(PathBuf::from)
}

impl Default for Steam {
    fn default() -> Self {
        let own = own_dir();
        Steam {
            m: Default::default(),
            dir: own.clone().unwrap_or_else(bridge::dir),
            own,
            worker: Default::default(),
            done: Default::default(),
            timer: Timer::default(),
        }
    }
}

impl Live {
    /// A launch of the console that Steam works on: kept while Steam prepares the game; when the
    /// Steam group goes without a game process the splash says so, at once when Steam still runs
    /// (the tracker found it idle: Steam dropped the launch), else after a short wait (a Steam
    /// that was running hands the launch over and the game shows up as its own group). `starting`
    /// and `started` are the tracker's new lists; `self.steam_starting` still holds the old one.
    pub(super) fn steam_wait(self: &Rc<Live>, starting: &[RunningGame], started: &[RunningGame]) {
        let key = match self.launching.borrow().as_ref() {
            Some(l) if !l.seen => l.key.clone(),
            _ => return,
        };
        let step = steam_step(
            &key,
            starting,
            started,
            &self.steam_starting.borrow(),
            |pid| Path::new("/proc").join(pid.to_string()).exists(),
        );
        if let Some(l) = self.launching.borrow_mut().as_mut() {
            match step {
                SteamStep::Nothing => {}
                SteamStep::Waiting => {
                    l.steam = true;
                    l.steamed = true;
                    if l.appid.is_none() {
                        l.appid = starting
                            .iter()
                            .find(|g| g.game_id.is_some_and(|i| i.to_string() == key))
                            .and_then(|g| g.steam_appid);
                    }
                }
                SteamStep::GaveUp => l.steam = false,
                SteamStep::HandedOver => {
                    l.steam = false;
                    // the usual launch timeout, but at most a short while from now
                    if let Some(f) = Instant::now().checked_sub(STEAM_HANDOVER_LEFT) {
                        l.since = l.since.max(f);
                    }
                }
            }
        }
        if step == SteamStep::GaveUp {
            tracing::info!("steam: the launch of {key} ended without the game");
            self.steam_gave_up();
        }
    }

    /// The splash says Steam did not start the game; B goes back.
    pub(super) fn steam_gave_up(self: &Rc<Live>) {
        self.launch_ends();
        let sp = self.get("Session", "splash");
        if field(&sp, "active") != b(true) {
            return;
        }
        self.put(
            "Session",
            "splash",
            with(
                &sp,
                &[
                    ("failed", b(true)),
                    (
                        "message",
                        s("Steam did not start the game. Press B to go back."),
                    ),
                ],
            ),
        );
        if !self.focused.get() {
            self.to_console();
        }
    }

    /// Steam is closed and a Steam game is to start. Through Lutris, `steam steam://rungameid/N` would
    /// become Steam itself, with this game's variables for all of Steam (and Steam in this game's
    /// scope). So Steam is started clean here (or the console's own start that is still booting is
    /// waited for: `again`), and Lutris is called once the plugin answers ([`Live::steam_ready`]).
    /// False when no wait could be set up: Steam could not be started, or no thread. Then Lutris is
    /// called at once, as before.
    pub(super) fn steam_first(
        self: &Rc<Live>,
        l: &Launcher,
        key: &str,
        token: u64,
        again: Option<lco_core::steam_start::Started>,
    ) -> bool {
        let started = match again {
            Some(s) => s,
            None => {
                self.addon_before_steam();
                let state = lco_desktop::pad_power::state_dir();
                let lean = self.shared.steam_lean();
                match lco_core::steam_start::start_clean(&l.scope, lean, state.as_deref()) {
                    Ok(s) => s,
                    Err(e) => {
                        tracing::warn!("steam: not started clean ({e}); Lutris starts it");
                        return false;
                    }
                }
            }
        };
        let dir = self.steam.dir.clone();
        let k = key.to_string();
        let thread = std::thread::Builder::new()
            .name("lco-steam-wait".into())
            .spawn(move || {
                let state = lco_desktop::pad_power::state_dir();
                let sign_in = |waiting| {
                    let k = k.clone();
                    post(move |h| h.steam_sign_in(&k, token, waiting));
                };
                let ready = lco_core::steam_start::wait_ready_real(
                    &dir,
                    state.as_deref(),
                    started,
                    &sign_in,
                );
                post(move |h| h.steam_ready(&k, token, ready));
            });
        if let Err(e) = &thread {
            tracing::warn!("steam: no thread to wait for Steam ({e}); Lutris is called at once");
        }
        thread.is_ok()
    }

    /// Whether a Steam the console starts can be a lean one at all.
    fn lean_possible() -> bool {
        lco_core::steam_start::lean_possible(lco_desktop::pad_power::state_dir().as_deref())
    }

    /// The row "Lighter Steam" of the Overlay options page: does a Steam the console starts start lean?
    pub(super) fn lean_row(&self) -> Value {
        if !self.has_addon() {
            return self.needs_addon_row(
                "Lighter Steam",
                "Steam keeps less memory for itself. It needs the Steam add-on, an official extension that is not installed.",
            );
        }
        let can = Live::lean_possible();
        let help = if can {
            "When the console starts Steam, Steam keeps up to 350 MB less memory for itself. While you play the \
             difference is small, because its idle memory is moved away then anyway. Games start without it. \
             A change counts the next time the console starts Steam."
        } else {
            LEAN_NEEDS_PLUGIN
        };
        self.row(
            "steam-lean",
            "toggle",
            "Lighter Steam",
            &[
                ("flag", b(can && self.shared.steam_lean())),
                ("help", s(help)),
            ],
        )
    }

    /// [`Live::lean_row`] was switched.
    pub(super) fn lean_flag(self: &Rc<Live>, on: bool) {
        if !Live::lean_possible() {
            if on {
                self.toast(LEAN_NEEDS_PLUGIN);
            }
        } else if !self.shared.set_steam_lean(on) {
            self.toast("It could not be saved.");
        }
    }

    /// The Steam of a waiting launch asks the user to sign in, or no longer does: the splash says
    /// so and Steam's window is shown. A launch that was given up gets neither.
    fn steam_sign_in(self: &Rc<Live>, key: &str, token: u64, waiting: bool) {
        let ours = self
            .launching
            .borrow()
            .as_ref()
            .is_some_and(|l| l.key == key && l.token == token && l.steam_wait);
        if !ours {
            return;
        }
        let sp = self.get("Session", "splash");
        if field(&sp, "active") == b(true)
            && field(&sp, "failed") != b(true)
            && let Some(m) = sign_in_message(&text(&field(&sp, "message")), waiting)
        {
            self.put("Session", "splash", with(&sp, &[("message", s(m))]));
        }
        let fx = self.steam.m.borrow_mut().sign_in(waiting.then_some(token));
        self.steam_apply(fx);
    }

    /// The Steam started by [`Live::steam_first`] answered, or the wait ended: the game goes to Lutris
    /// now, unless the launch was given up meanwhile. Without any Steam, Lutris is not called (it would
    /// start Steam with the game's variables): the splash says Steam did not start.
    pub(super) fn steam_ready(
        self: &Rc<Live>,
        key: &str,
        token: u64,
        ready: lco_core::steam_start::Ready,
    ) {
        let step = ready_step(
            self.is_launching(key, token),
            ready,
            self.launcher.borrow().is_ok(),
        );
        if step == ReadyStep::Ignore {
            tracing::info!("steam: started clean, but the launch of {key} was given up meanwhile");
            return;
        }
        tracing::info!("steam: started clean for {key}: {ready:?}");
        self.addon_did(ready);
        if step == ReadyStep::Fail {
            self.launch_fails(key, STEAM_DID_NOT_START);
        } else {
            self.ask_in_time(key, token);
        }
    }

    /// Whether the add-on answered from inside the Steam that Foyer started. A new version that does not goes back.
    fn addon_did(self: &Rc<Live>, ready: lco_core::steam_start::Ready) {
        use lco_core::steam_start::Ready;
        let id = lco_parts::parts::STEAM_ADDON;
        match ready {
            Ready::Plugin => self.parts_worked(id),
            Ready::SteamOnly if self.has_addon() => {
                self.parts_failed(id, "it did not answer from inside Steam");
            }
            _ => {}
        }
    }

    /// Start Steam as before a game, in a place of its own.
    pub(super) fn steam_again(&self) -> Result<(), String> {
        if self.trial {
            return Err("a trial starts nothing".into());
        }
        self.addon_before_steam();
        let l = self.launcher.borrow().clone()?;
        let state = lco_desktop::pad_power::state_dir();
        let lean = self.shared.steam_lean();
        lco_core::steam_start::start_clean(&l.scope, lean, state.as_deref())
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn is_launching(&self, key: &str, token: u64) -> bool {
        let launching = self.launching.borrow();
        let mut launching = launching.iter();
        launching.any(|l| l.key == key && l.token == token)
    }

    /// Lutris gets a game that had to wait, for Steam or for the controllers.
    pub(super) fn ask_late(self: &Rc<Live>, key: &str, token: u64) {
        if !self.is_launching(key, token) {
            tracing::info!("the launch of {key} was given up before Lutris was asked");
            return;
        }
        let launcher = self.launcher.borrow().clone();
        let asked = launcher.and_then(|l| self.ask_lutris(&l, key));
        if let Err(e) = asked {
            return self.launch_fails(key, &e);
        }
        // every time limit of the launch counts from now: Lutris was just asked
        if let Some(l) = self.launching.borrow_mut().as_mut() {
            l.since = Instant::now();
            l.steam_wait = false;
            l.asked = true;
        }
        let sp = self.get("Session", "splash");
        if field(&sp, "failed") != b(true) && text(&field(&sp, "message")) == STARTING_STEAM {
            self.put("Session", "splash", with(&sp, &[("message", s(""))]));
        }
    }

    /// The splash says why Lutris was not asked for the game.
    pub(super) fn launch_fails(self: &Rc<Live>, key: &str, why: &str) {
        self.start_fails(key, why, true);
    }

    /// The same; `by_lutris`: it was Lutris' to start.
    pub(super) fn start_fails(self: &Rc<Live>, key: &str, why: &str, by_lutris: bool) {
        tracing::warn!("the launch of {key} stops: {why}");
        // the failed launch's usual end (the pads go back), then what went wrong
        self.start_ended(key, Some(1), by_lutris);
        let sp = self.get("Session", "splash");
        if field(&sp, "active") == b(true) {
            let message = format!("{why} Press B to go back.");
            self.put("Session", "splash", with(&sp, &[("message", s(&message))]));
        }
    }

    /// The game does not come, although nobody gave it up.
    fn launch_ends(&self) {
        if let Some(l) = self.launching.take() {
            self.game_does_not_come(&l.key);
        }
    }

    /// What a launch of this library game does about Steam ([`steam_game`] of its row): whether Lutris
    /// starts it through Steam, and its Steam appid for the splash's tracking. The game file is in
    /// Lutris's settings folder; only a Steam-runner row has it read.
    pub(super) fn steam_game_of(&self, key: &str) -> SteamGame {
        let Ok(id) = key.parse::<i64>() else {
            return SteamGame::default();
        };
        let rows = self.rows.borrow();
        let Some(r) = rows.iter().find(|r| r.id == id) else {
            return SteamGame::default();
        };
        let file = (r.runner == "steam" && !r.config.is_empty())
            .then(|| {
                self.paths
                    .settings_dir()
                    .join("games")
                    .join(format!("{}.yml", r.config))
            })
            .filter(|p| p.is_file());
        steam_game(&r.runner, &r.service, &r.appid, file.as_deref())
    }

    /// The first step of a launch of this game, and the console's own Steam start to wait for.
    pub(super) fn steam_plan(
        &self,
        game: &SteamGame,
    ) -> (FirstStep, Option<lco_core::steam_start::Started>) {
        let own = lco_core::steam_start::still_starting_real(&self.steam.dir);
        let step = first_step(
            game.through_steam,
            lco_core::steam_start::steam_running(),
            own.is_some(),
        );
        (step, own)
    }

    /// Once a second while a launch of the console waits: whether the Steam bridge shows Steam at
    /// work on the game (then the launch does not time out; when that work ends the game has a short
    /// while left to show up), and what the splash says while Steam prepares it.
    pub(super) fn steam_launch_tick(self: &Rc<Live>) {
        let (appid, group) = match self.launching.borrow().as_ref() {
            Some(l) if !l.seen && (l.appid.is_some() || l.steam) => (l.appid, l.steam),
            _ => return,
        };
        let state = bridge::read_state(&self.steam.dir);
        let now = bridge::now_ms();
        let busy = appid.is_some_and(|a| {
            state
                .as_ref()
                .is_some_and(|s| bridge::alive(s, now) && s.actions.iter().any(|x| x.appid == a))
        });
        if let Some(l) = self.launching.borrow_mut().as_mut() {
            if busy {
                l.steamed = true;
            } else if l.busy && !l.steam {
                // Steam's work is done: the game comes now, or not at all
                if let Some(f) = Instant::now().checked_sub(STEAM_HANDOVER_LEFT) {
                    l.since = l.since.max(f);
                }
            }
            l.busy = busy;
        }
        if !(group || busy) {
            return;
        }
        let msg = preparing_text(state.as_ref(), appid, now);
        let sp = self.get("Session", "splash");
        if field(&sp, "active") == b(true)
            && field(&sp, "failed") != b(true)
            && text(&field(&sp, "message")) != msg
        {
            self.put("Session", "splash", with(&sp, &[("message", s(&msg))]));
        }
    }

    /// Starts the look at the bridge, and removes what a crash left of the hide script.
    pub(super) fn steam_start(self: &Rc<Live>) {
        if !self.trial {
            std::thread::spawn(SteamHide::cleanup_leak);
        }
        let me = Rc::downgrade(self);
        self.steam.timer.start(TimerMode::Repeated, EVERY, move || {
            if let Some(h) = me.upgrade() {
                h.steam_tick();
            }
        });
    }

    /// The name of the game the console started through Steam (it has a launching row).
    fn steam_launching(&self) -> Option<String> {
        if self.trial {
            return None;
        }
        let l = self.launching.borrow();
        let l = l.as_ref()?;
        self.rows
            .borrow()
            .iter()
            .find(|r| r.key == l.key && r.runner == "steam")
            .map(|r| r.name.clone())
    }

    /// A Steam game starts or runs: its name, and whether it already plays (has its reaper).
    fn steam_active(&self) -> (bool, String, bool) {
        if self.trial {
            // only the drive of the page (NXE_STEAM_DIR) turns it on
            return (self.steam.own.is_some(), "Hades".into(), false);
        }
        use lco_core::tracker::SteamPhase;
        let running = self.running.borrow();
        if let Some(g) = running
            .iter()
            .rev()
            .find(|g| g.steam == Some(SteamPhase::Playing))
        {
            return (true, g.name.clone(), true);
        }
        if let Some(g) = self.steam_starting.borrow().last() {
            return (true, g.name.clone(), false);
        }
        // Steam was running: the wrapper is gone before the game has a reaper (and Steam may still
        // update the game, which the bridge shows)
        if let Some(l) = self.launching.borrow().as_ref()
            && !l.seen
            && (l.busy || l.steam_wait || l.since.elapsed() < Duration::from_secs(120))
            && let Some(n) = self.steam_launching()
        {
            return (true, n, false);
        }
        (false, String::new(), false)
    }

    pub(super) fn steam_tick(self: &Rc<Live>) {
        let (mut active, mut name, playing) = self.steam_active();
        let launching = self.steam_launching();
        let mut m = self.steam.m.borrow_mut();
        if !active && m.shown().is_none() && m.hide.is_none() && launching.is_none() {
            return;
        }
        // something else took the page's place
        if let Some(k) = m.shown()
            && *self.dialog.borrow() != k.dialog_id()
        {
            m.gone();
        }
        let state = bridge::read_state(&self.steam.dir);
        let now = bridge::now_ms();
        // Steam still asks or works for the game (agreement, shaders) though the wrapper is gone
        // and the reaper is not there yet: the launch goes on while the bridge shows its action
        if !active
            && (launching.is_some() || m.hide.is_some() || m.shown().is_some())
            && let Some(st) = state.as_ref()
            && bridge::alive(st, now)
            && st.actions.iter().any(|a| a.action == "LaunchApp")
        {
            active = true;
            name = launching.unwrap_or_default();
        }
        let fx = m.tick(&Input {
            now,
            active,
            playing,
            name: &name,
            state: active.then_some(state.as_ref()).flatten(),
        });
        drop(m);
        self.steam_apply(fx);
    }

    fn steam_apply(self: &Rc<Live>, fx: Vec<Fx>) {
        for f in fx {
            match f {
                Fx::Show(v) => {
                    self.steam_page(&v);
                    self.close_layers();
                    *self.dialog.borrow_mut() = v.kind.dialog_id().into();
                    self.open_layer("dialog", "");
                }
                Fx::Update(v) => self.steam_page(&v),
                Fx::ClearAnswer => bridge::clear_answer(&self.steam.dir),
                Fx::Close => {
                    bridge::clear_answer(&self.steam.dir);
                    if Kind::is_dialog(&self.dialog.borrow())
                        && self.layers.borrow().last().is_some_and(|l| l.0 == "dialog")
                    {
                        self.dialog.borrow_mut().clear();
                        self.close_layer();
                    }
                }
                Fx::Raise => {
                    if !self.focused.get() || self.trial {
                        self.to_console();
                    }
                }
                Fx::Hide { on, alive } => self.steam_job(Job::Set(on, alive)),
                Fx::ShowSteam => {
                    bridge::clear_answer(&self.steam.dir);
                    self.steam_job(Job::Show)
                }
                Fx::Answer { action_id, answer } => {
                    // every write is the user's press of a button
                    match bridge::answer(&self.steam.dir, &action_id, answer) {
                        Ok(nonce) => tracing::info!("steam: {} written ({nonce})", answer.name()),
                        Err(e) => {
                            tracing::warn!("steam: the answer was not written: {e}");
                            let more = self.steam.m.borrow_mut().failed();
                            self.steam_apply(more);
                        }
                    }
                }
                Fx::CancelLaunch => {
                    if let Some(l) = self.launching.take() {
                        self.call_off_launch(&l);
                    }
                    self.put("Session", "splash", self.made("splash", &[]));
                    self.leave_splash("none");
                }
            }
        }
    }

    fn steam_page(&self, v: &View) {
        let mut f = vec![
            ("id", s(v.kind.dialog_id())),
            (
                "kind",
                s(if v.kind == Kind::Shaders {
                    "progress"
                } else {
                    "confirm"
                }),
            ),
            ("title", s(&v.title)),
            ("body", s(&v.body)),
            ("buttons", rows(v.buttons.iter().map(|t| s(t)).collect())),
            ("default-index", n(v.default_index as f64)),
            ("danger-index", n(-1.0)),
            ("cancel-index", n(v.cancel_index as f64)),
            ("progress", n(v.progress)),
        ];
        if v.kind == Kind::Start {
            let (key, name) = self.steam_asked(v);
            let picture = self.game_picture(&key, || Some(v.appid));
            f.extend(self.subject(&name, lco_core::guide::SUBJECT_GAME, picture));
            let ways = v.starts.iter().enumerate();
            // (its place is what `Dialog.respond` takes)
            let ways = ways.map(|(i, w)| {
                self.made(
                    "choice",
                    &[
                        ("id", s(&i.to_string())),
                        ("label", s(&w.label)),
                        ("detail", s(&w.note)),
                        ("icon", s(w.sign)),
                        ("enabled", b(true)),
                    ],
                )
            });
            f.push(("choices", rows(ways.collect())));
            f.push(("choices-short", b(v.tiles)));
        }
        if let Some(on) = v.always {
            f.push(("tick-text", s(ALWAYS)));
            f.push(("tick-note", s(ALWAYS_NOTE)));
            f.push(("ticked", b(on)));
        }
        self.put("Dialog", "spec", self.made("dialog", &f));
    }

    /// The game Steam asks about: its key in the library and its name. A launch of the console knows its game; one that Steam was
    /// asked for elsewhere is found by its appid.
    fn steam_asked(&self, v: &View) -> (String, String) {
        let launching = self.launching.borrow();
        let ours = launching.as_ref();
        let ours = ours.filter(|l| l.appid.is_none_or(|a| a == v.appid));
        let rows = self.rows.borrow();
        let row = match ours {
            Some(l) => rows.iter().find(|r| r.key == l.key),
            None => {
                let appid = v.appid.to_string();
                rows.iter()
                    .find(|r| r.runner == "steam" && r.appid == appid)
            }
        };
        row.map_or_else(
            || (String::new(), v.game.clone()),
            |r| (r.key.clone(), r.name.clone()),
        )
    }

    /// Whether this button of the open question starts the game (and does not call the launch off).
    pub(super) fn steam_starts_at(&self, i: i64) -> bool {
        usize::try_from(i).is_ok_and(|i| self.steam.m.borrow().starts_at(i))
    }

    /// `Dialog.tick` (1.59): the box of the open question was ticked or unticked.
    pub(super) fn dialog_ticked(self: &Rc<Live>, on: bool) {
        if *self.dialog.borrow() != START {
            return;
        }
        let fx = self.steam.m.borrow_mut().set_always(on);
        if !fx.is_empty() {
            self.sound(if on { "accept" } else { "back" });
        }
        self.steam_apply(fx);
    }

    /// The page's button: Dialog.respond with the id of a Steam page.
    pub(super) fn steam_answered(self: &Rc<Live>, i: i64) {
        let fx = self
            .steam
            .m
            .borrow_mut()
            .pick(i.max(0) as usize, bridge::now_ms());
        self.steam_apply(fx);
    }

    /// The console ends: the hide script (it lives in KWin) is taken out and Steam's windows are
    /// let back before the process goes. Waits a few seconds for the worker at most.
    pub(crate) fn steam_stop(&self) {
        self.steam.timer.stop();
        let Some(tx) = self.steam.worker.borrow_mut().take() else {
            return;
        };
        let _ = tx.send(Job::Set(false, false));
        drop(tx);
        if let Some(rx) = self.steam.done.borrow_mut().take() {
            let _ = rx.recv_timeout(Duration::from_secs(4));
        }
    }

    fn steam_job(&self, j: Job) {
        // (a test hides nobody's Steam)
        if cfg!(test) {
            return;
        }
        let mut w = self.steam.worker.borrow_mut();
        if w.is_none() {
            let (tx, rx) = mpsc::channel::<Job>();
            let (done_tx, done_rx) = mpsc::channel::<()>();
            let spawned = std::thread::Builder::new()
                .name("steam-hide".into())
                .spawn(move || {
                    let mut hide = SteamHide::new();
                    for j in rx {
                        match j {
                            Job::Set(on, alive) => hide.set(on, alive),
                            Job::Show => hide.show_steam(),
                        }
                    }
                    hide.set(false, false);
                    let _ = done_tx.send(());
                });
            if spawned.is_err() {
                return;
            }
            *w = Some(tx);
            *self.steam.done.borrow_mut() = Some(done_rx);
        }
        if let Some(tx) = w.as_ref() {
            let _ = tx.send(j);
        }
    }
}
