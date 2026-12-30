//! Steam's own questions answered in the console: the agreement of a game, the way to start one that has
//! more than one (regular or VR), and the "Processing Vulkan shaders" wait are pages of the console, and
//! the Steam client stays out of sight while a Steam game starts and runs. The Millennium plugin
//! `lutris-console` tells what Steam waits for (`lco_core::steam_bridge`); the console answers. The
//! agreement is never accepted by itself: only the Accept button writes `eula-accept`, every time.
//! SPDX-License-Identifier: GPL-3.0-only

use std::borrow::Cow;

use lco_core::steam_bridge::{self as bridge, Answer, BridgeState, Prompt};
use lco_core::steam_starts::{self, Way};
use lco_core::tracker::RunningGame;

/// How long an answer may take to have its effect before Steam's own dialog is shown instead.
pub const TAKE_MS: u64 = 10_000;
/// Longest agreement text put into the page (the rest is read in Steam).
pub const BODY_CAP: usize = 30_000;

/// The id of the page "How do you want to start it?".
pub const START: &str = "steam-start";
/// The box of the page "How do you want to start it?", in Steam's own words, and what it says under it.
pub const ALWAYS: &str = "Always use this option";
pub const ALWAYS_NOTE: &str = "You can change it later in the game's options";

/// What the splash says while the console starts Steam for a Steam game.
pub const STARTING_STEAM: &str = "Starting Steam...";
/// What it says while that Steam waits for the user to sign in.
pub const SIGN_IN_TEXT: &str = "Steam is waiting for you to sign in.";

/// The splash's next message when Steam starts or stops asking for a sign-in (`waiting`); `None`:
/// leave it (it says something else).
pub fn sign_in_message(now: &str, waiting: bool) -> Option<&'static str> {
    let (from, to) = if waiting {
        (STARTING_STEAM, SIGN_IN_TEXT)
    } else {
        (SIGN_IN_TEXT, STARTING_STEAM)
    };
    (now == from).then_some(to)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Eula,
    Shaders,
    Start,
}

impl Kind {
    /// The id of the dialog (what `Live::dialog` holds while it is open).
    pub fn dialog_id(self) -> &'static str {
        match self {
            Kind::Eula => "steam-eula",
            Kind::Shaders => "steam-shaders",
            Kind::Start => START,
        }
    }
    /// Whether this is the id of one of these dialogs.
    pub fn is_dialog(id: &str) -> bool {
        [Kind::Eula, Kind::Shaders, Kind::Start]
            .iter()
            .any(|k| k.dialog_id() == id)
    }
}

/// What the page says.
#[derive(Clone, PartialEq, Debug)]
pub struct View {
    pub kind: Kind,
    pub action_id: String,
    pub title: String,
    pub body: String,
    pub buttons: Vec<Cow<'static, str>>,
    /// 0..1, or -1 when the amount is not known
    pub progress: f64,
    pub default_index: usize,
    pub cancel_index: usize,
    /// the ways to start the game: the first buttons are these, in this order (none on the other pages)
    pub starts: Vec<Way>,
    /// they are few and their words are short: a theme may show them as large tiles
    pub tiles: bool,
    /// "Always use this option": ticked or not (`None`: the page has no such box)
    pub always: Option<bool>,
    /// the game Steam asks about: its name as the console knows it (may be empty), and its appid
    pub game: String,
    pub appid: u32,
}

/// What the console does after a look at the bridge or a press.
#[derive(Debug, PartialEq)]
pub enum Fx {
    Show(View),
    Update(View),
    Close,
    /// a prompt came: the console comes to the front when the user is elsewhere
    Raise,
    /// Steam is hidden (`on`) or not; `alive` is whether the plugin beats
    Hide {
        on: bool,
        alive: bool,
    },
    /// Steam's own windows are brought forward, hiding stops
    ShowSteam,
    Answer {
        action_id: String,
        answer: Answer,
    },
    /// the splash of the launch goes away
    CancelLaunch,
    /// an answer the plugin has not taken must not be applied later: the file is removed
    ClearAnswer,
}

pub struct Input<'a> {
    pub now: u64,
    /// a Steam game is being started or runs
    pub active: bool,
    /// the game has its reaper: Steam's popups are not raised over it then
    pub playing: bool,
    pub name: &'a str,
    pub state: Option<&'a BridgeState>,
}

pub struct Sent {
    pub key: (Kind, String),
    pub at: u64,
}

/// The logic of it all, without a window or a file: tested on its own.
#[derive(Default)]
pub struct Machine {
    pub shown: Option<(Kind, String)>,
    pub last: Option<View>,
    pub sent: Option<Sent>,
    /// the page the user put aside (Open in Steam) is not shown again
    pub dismissed: Option<(Kind, String)>,
    /// the request Steam's own window was shown for
    pub other: Option<String>,
    /// Steam's own window is the way now
    pub fallback: bool,
    /// the launch whose Steam asks for a sign-in ([`Machine::sign_in`])
    pub signing_in: Option<u64>,
    /// the box the user ticked or unticked: the action it belongs to, and how it stands
    pub always: Option<(String, bool)>,
    /// what the hide worker was told last: (hiding, plugin alive)
    pub hide: Option<(bool, bool)>,
}

/// The button that accepts an agreement.
const ACCEPT: &str = "Accept";

pub fn key_of(p: &Prompt) -> Option<(Kind, String)> {
    match p {
        Prompt::Eula { action_id, .. } => Some((Kind::Eula, action_id.clone())),
        Prompt::Shaders { action_id, .. } => Some((Kind::Shaders, action_id.clone())),
        Prompt::Start { action_id, .. } => Some((Kind::Start, action_id.clone())),
        Prompt::Other { .. } => None,
    }
}

pub fn cut(t: &str, max: usize) -> (&str, bool) {
    if t.chars().count() <= max {
        return (t, false);
    }
    let end = t.char_indices().nth(max).map_or(t.len(), |(i, _)| i);
    (&t[..end], true)
}

pub fn build(p: &Prompt, name: &str) -> Option<View> {
    let game = name;
    let name = if name.is_empty() { "this game" } else { name };
    match p {
        Prompt::Eula {
            action_id,
            eulas,
            appid,
        } => {
            let mut text = String::new();
            for e in eulas {
                let t = e.text.trim();
                if !t.is_empty() {
                    if !text.is_empty() {
                        text.push_str("\n\n");
                    }
                    text.push_str(t);
                }
            }
            let body = if text.is_empty() {
                format!(
                    "Steam asks you to accept an agreement before {name} starts. Its text could not be read here. \
                     Open in Steam shows it there."
                )
            } else {
                let (t, more) = cut(&text, BODY_CAP);
                format!(
                    "Steam asks you to accept this agreement before {name} starts.\n\n{t}{}",
                    if more {
                        "\n\n[The rest is in Steam: Open in Steam.]"
                    } else {
                        ""
                    }
                )
            };
            // no text, no Accept: never offer to accept what cannot be read
            let buttons = if text.is_empty() {
                vec!["Decline".into(), "Open in Steam".into()]
            } else {
                vec![ACCEPT.into(), "Decline".into(), "Open in Steam".into()]
            };
            let (default_index, cancel_index) = if text.is_empty() { (0, 0) } else { (1, 1) };
            Some(View {
                kind: Kind::Eula,
                action_id: action_id.clone(),
                title: "Accept the agreement?".into(),
                body,
                buttons,
                progress: -1.0,
                default_index,
                cancel_index,
                starts: vec![],
                tiles: false,
                always: None,
                game: game.into(),
                appid: *appid,
            })
        }
        Prompt::Start {
            action_id,
            appid,
            starts,
            start,
        } => {
            let (ways, tiles) = steam_starts::question(starts, game);
            let kept = start.and_then(|i| ways.iter().position(|w| w.index == i));
            Some(View {
                kind: Kind::Start,
                action_id: action_id.clone(),
                title: "How do you want to start it?".into(),
                body: format!("{name} can be started in more than one way."),
                buttons: ways
                    .iter()
                    .map(|w| w.words().into())
                    .chain(["Cancel launch".into()])
                    .collect(),
                progress: -1.0,
                default_index: kept.unwrap_or(0),
                cancel_index: ways.len(),
                starts: ways,
                tiles,
                always: Some(kept.is_some()),
                game: game.into(),
                appid: *appid,
            })
        }
        Prompt::Shaders {
            action_id,
            done,
            total,
            appid,
        } => {
            let (progress, count) = if *total > 0 {
                let p = (*done as f64 / *total as f64).clamp(0.0, 1.0);
                (p, format!("\n\n{done} of {total} shaders"))
            } else {
                (-1.0, String::new())
            };
            Some(View {
                kind: Kind::Shaders,
                action_id: action_id.clone(),
                title: "Processing Vulkan shaders".into(),
                body: format!(
                    "Steam is getting the shaders of {name} ready. The first time this takes a few minutes. \
                     Skip starts the game now; it may stutter at first.{count}"
                ),
                buttons: vec!["Skip".into(), "Cancel launch".into()],
                progress,
                default_index: 0,
                // B does nothing: the page stays until Skip, Cancel launch or the shaders are done
                cancel_index: 2,
                starts: vec![],
                tiles: false,
                always: None,
                game: game.into(),
                appid: *appid,
            })
        }
        Prompt::Other { .. } => None,
    }
}

impl Machine {
    /// Which page is up.
    pub fn shown(&self) -> Option<Kind> {
        self.shown.as_ref().map(|k| k.0)
    }

    /// The page was taken down by something else: it is made again while Steam still waits.
    pub fn gone(&mut self) {
        self.shown = None;
        self.last = None;
    }

    /// Steam's own window is shown from now on (the user's choice, or nothing else worked).
    pub fn steam_way(&mut self, fx: &mut Vec<Fx>) {
        self.fallback = true;
        self.hide = self.hide.map(|h| (false, h.1));
        fx.push(Fx::ShowSteam);
    }

    /// The Steam of a waiting launch asks the user to sign in (`Some`: the launch's token), or no
    /// longer does. Its window is shown once per wait; after it the console comes back.
    pub fn sign_in(&mut self, launch: Option<u64>) -> Vec<Fx> {
        let mut fx = vec![];
        match launch {
            Some(t) if self.signing_in != Some(t) => {
                self.signing_in = Some(t);
                self.steam_way(&mut fx);
            }
            None if self.signing_in.take().is_some() => {
                self.fallback = false;
                fx.push(Fx::Raise);
            }
            _ => {}
        }
        fx
    }

    /// An answer could not be written.
    pub fn failed(&mut self) -> Vec<Fx> {
        let mut fx = vec![];
        self.sent = None;
        if !self.fallback {
            self.steam_way(&mut fx);
        }
        fx
    }

    /// One look at the bridge.
    pub fn tick(&mut self, i: &Input) -> Vec<Fx> {
        let mut fx = vec![];
        if !i.active {
            if self.shown.is_some() {
                fx.push(Fx::Close);
            }
            if self.sent.is_some() {
                fx.push(Fx::ClearAnswer);
            }
            let hiding = self.hide.is_some_and(|h| h.0);
            *self = Machine::default();
            if hiding {
                fx.push(Fx::Hide {
                    on: false,
                    alive: false,
                });
            }
            return fx;
        }
        let alive = i.state.is_some_and(|s| bridge::alive(s, i.now));
        let prompt = i
            .state
            .filter(|_| alive)
            .and_then(|s| bridge::pending_prompt(s, None));
        let key = prompt.as_ref().and_then(key_of);
        if let Some(sent) = &self.sent {
            if key.as_ref() != Some(&sent.key) {
                self.sent = None;
                fx.push(Fx::ClearAnswer);
            } else if !self.fallback && i.now.saturating_sub(sent.at) >= TAKE_MS {
                tracing::warn!("steam: the answer had no effect in {TAKE_MS} ms; Steam is shown");
                self.steam_way(&mut fx);
            }
        }
        match (&prompt, key) {
            (
                Some(Prompt::Other {
                    action_id, request, ..
                }),
                _,
            ) => {
                if self.shown.take().is_some() {
                    self.last = None;
                    fx.push(Fx::Close);
                }
                if self.other.as_ref() != Some(action_id) {
                    tracing::info!("steam: {request} is not answered here; Steam is shown");
                    self.other = Some(action_id.clone());
                    self.steam_way(&mut fx);
                }
            }
            (Some(p), Some(k)) => {
                self.other = None;
                if !(self.fallback || self.sent.is_some() || self.dismissed.as_ref() == Some(&k))
                    && let Some(mut v) = build(p, i.name)
                {
                    if let (Some(on), Some((_, set))) = (
                        v.always.as_mut(),
                        self.always.as_ref().filter(|a| a.0 == k.1),
                    ) {
                        *on = *set;
                    }
                    if self.shown.as_ref() == Some(&k) {
                        if self.last.as_ref() != Some(&v) {
                            fx.push(Fx::Update(v.clone()));
                        }
                    } else {
                        fx.push(Fx::Show(v.clone()));
                        fx.push(Fx::Raise);
                        self.shown = Some(k);
                    }
                    self.last = Some(v);
                }
            }
            _ => {
                if self.shown.take().is_some() {
                    self.last = None;
                    fx.push(Fx::Close);
                }
                self.sent = None;
                self.dismissed = None;
                self.other = None;
                // Steam's window stays while it asks for a sign-in
                self.fallback = self.signing_in.is_some();
            }
        }
        // while the game plays a dead plugin must not raise unknown Steam windows over it: the
        // quiet mode (every Steam window hidden) is used then
        let want = (!self.fallback, alive || i.playing);
        if self.hide != Some(want) {
            if want.0 {
                fx.push(Fx::Hide {
                    on: true,
                    alive: want.1,
                });
            }
            self.hide = Some(want);
        }
        fx
    }

    /// Whether button `i` of the page starts the game in one of its ways.
    pub fn starts_at(&self, i: usize) -> bool {
        self.last.as_ref().is_some_and(|v| i < v.starts.len())
    }

    /// The user ticked or unticked "Always use this option" on the page.
    pub fn set_always(&mut self, on: bool) -> Vec<Fx> {
        match &mut self.last {
            Some(v) if self.shown.is_some() && v.always == Some(!on) => {
                v.always = Some(on);
                self.always = Some((v.action_id.clone(), on));
                vec![Fx::Update(v.clone())]
            }
            _ => vec![],
        }
    }

    /// The user chose a button of the page; the page closes itself.
    pub fn pick(&mut self, i: usize, now: u64) -> Vec<Fx> {
        let Some(k) = self.shown.take() else {
            return vec![];
        };
        let page = self.last.take();
        // an unreadable agreement has no Accept button: the others move up one place
        let i = if k.0 == Kind::Eula
            && page
                .as_ref()
                .is_some_and(|v| !v.buttons.iter().any(|b| b == ACCEPT))
        {
            i + 1
        } else {
            i
        };
        let mut fx = vec![];
        // (the answer, whether the launch is cancelled with it)
        let reply = match (k.0, i) {
            (Kind::Eula, 0) => Some((Answer::EulaAccept, false)),
            (Kind::Eula, 1) => Some((Answer::EulaDecline, true)),
            (Kind::Eula, _) => {
                self.dismissed = Some(k.clone());
                self.steam_way(&mut fx);
                None
            }
            (Kind::Start, i) => {
                let way = page
                    .as_ref()
                    .and_then(|v| Some((v.starts.get(i)?, v.always)));
                Some(match way {
                    Some((w, always)) => {
                        let (index, remember) = (w.index, always == Some(true));
                        (Answer::LaunchOption { index, remember }, false)
                    }
                    None => (Answer::Cancel, true),
                })
            }
            (Kind::Shaders, 0) => Some((Answer::SkipShaders, false)),
            (Kind::Shaders, 1) => Some((Answer::Cancel, true)),
            (Kind::Shaders, _) => {
                // not a button: the page stays
                self.shown = Some(k);
                self.last = page;
                return vec![];
            }
        };
        if let Some((answer, cancel)) = reply {
            fx.push(Fx::Answer {
                action_id: k.1.clone(),
                answer,
            });
            if cancel {
                fx.push(Fx::CancelLaunch);
            }
            self.sent = Some(Sent { key: k, at: now });
        }
        fx
    }
}

/// What the splash says while Steam works on a launch the console asked for: Steam still loads (the
/// plugin does not beat yet), updates the game, syncs its saves, or prepares it. `appid` is the
/// game's, `None` when the launch did not name it (any action of Steam counts then).
pub fn preparing_text(state: Option<&BridgeState>, appid: Option<u32>, now: u64) -> String {
    let Some(s) = state.filter(|s| bridge::alive(s, now)) else {
        return "Steam is starting...".into();
    };
    let Some(a) = s
        .actions
        .iter()
        .find(|a| appid.is_none_or(|id| a.appid == id))
    else {
        return "Waiting for Steam...".into();
    };
    let t = a.task.to_ascii_lowercase();
    let what = if t.contains("download") || t.contains("update") || t.contains("depot") {
        "Steam is updating the game..."
    } else if t.contains("cloud") {
        "Steam is syncing the saves..."
    } else if t.contains("shader") {
        "Steam is processing shaders..."
    } else {
        "Steam is getting the game ready..."
    };
    if a.total > 0 && a.done <= a.total {
        format!("{what} {}%", a.done * 100 / a.total)
    } else {
        what.into()
    }
}

/// What became of a launch of the console that Steam may work on, from the tracker's new lists.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SteamStep {
    /// nothing for this launch: it is not Steam's, or its game runs (`games_changed` takes it)
    Nothing,
    /// Steam prepares it: no game process yet
    Waiting,
    /// its Steam group went while the wrapper still runs: the tracker found Steam idle, the launch
    /// was dropped
    GaveUp,
    /// its Steam group went with its wrapper: a Steam that ran already took the launch over (the
    /// game comes as its own group soon), or Steam quit
    HandedOver,
}

/// `key` is the launch's game id; `starting` and `started` are the tracker's new lists, `before`
/// the Steam groups that waited until now; `alive` says whether a wrapper pid still runs.
pub fn steam_step(
    key: &str,
    starting: &[RunningGame],
    started: &[RunningGame],
    before: &[RunningGame],
    alive: impl Fn(u32) -> bool,
) -> SteamStep {
    let is = |g: &&RunningGame| g.game_id.is_some_and(|i| i.to_string() == key);
    if started.iter().any(|g| is(&g)) {
        SteamStep::Nothing
    } else if starting.iter().any(|g| is(&g)) {
        SteamStep::Waiting
    } else {
        match before.iter().find(is) {
            Some(g) if alive(g.wrapper_pid) => SteamStep::GaveUp,
            Some(_) => SteamStep::HandedOver,
            None => SteamStep::Nothing,
        }
    }
}

/// The Steam appid of a game, for the splash's "Steam is updating..." tracking: the game file's
/// `game: appid` when it has one (that is what Lutris puts in the Steam URL, and what the launch
/// wrapper goes by; a non-Steam shortcut holds the 64-bit shortcut id there, which
/// [`lco_core::steam_env::short_appid`] cuts to the appid), else the library row's service id.
pub fn appid_of(service_id: &str, yml_appid: Option<&str>) -> Option<u32> {
    yml_appid
        .and_then(|id| lco_core::steam_env::short_appid(id).parse().ok())
        .or_else(|| service_id.trim().parse().ok())
}

/// What the console knows about a library game and Steam ([`steam_game`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct SteamGame {
    /// Lutris starts it through Steam: its Steam client must be the console's clean one
    pub through_steam: bool,
    /// its Steam appid
    pub appid: Option<u32>,
}

/// [`SteamGame`] of a library row: `runner`, `service` and `service_id` are the row's, `game_file` is
/// its Lutris game file when there is one. Lutris starts a game through Steam when its runner is
/// `steam` (also a non-Steam shortcut, whose service id is empty), unless the game file says it runs
/// without Steam; a row without a game file counts as started through Steam. A row of another
/// runner has an appid only when it is a row of the Steam service (a Steam game that is not
/// installed): the service id of a GOG or itch game is no Steam appid.
pub fn steam_game(
    runner: &str,
    service: &str,
    service_id: &str,
    game_file: Option<&std::path::Path>,
) -> SteamGame {
    if runner != "steam" {
        return SteamGame {
            through_steam: false,
            appid: (service == "steam")
                .then(|| appid_of(service_id, None))
                .flatten(),
        };
    }
    let yml_appid = game_file.and_then(lco_core::lutris_env::game_appid);
    SteamGame {
        through_steam: !game_file.is_some_and(lco_core::lutris_env::runs_without_steam),
        appid: appid_of(service_id, yml_appid.as_deref()),
    }
}

/// The library as the tracker needs it: it knows a running Steam game by its row's Steam service id.
/// A non-Steam shortcut has none there, its id is only in the game file; without it the running game
/// is nobody's, and its launch runs into the time limit while it is played. Only rows of the `steam`
/// runner without an appid of their own have their file read.
pub fn with_appids(
    mut games: Vec<lco_core::library::Game>,
    game_file: &dyn Fn(&str) -> Option<std::path::PathBuf>,
) -> Vec<lco_core::library::Game> {
    for g in &mut games {
        let has_own = g.service == "steam" && g.service_id.trim().parse::<u32>().is_ok();
        if g.runner != "steam" || has_own {
            continue;
        }
        let yml = game_file(&g.configpath).and_then(|p| lco_core::lutris_env::game_appid(&p));
        if let Some(a) = appid_of("", yml.as_deref()) {
            g.service = "steam".into();
            g.service_id = a.to_string();
        }
    }
    games
}

/// What a launch of a game that Lutris starts through Steam does first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FirstStep {
    /// call Lutris at once
    CallLutris,
    /// no Steam runs: start it clean, wait for its plugin, then call Lutris
    StartAndWait,
    /// the console's own Steam is still starting: start nothing, wait for that one
    WaitOnly,
}

/// `through_steam`: Lutris starts this game with Steam. `steam_runs`: a Steam client runs.
/// `own_starting`: it is the console's own start and its plugin has not answered yet.
pub fn first_step(through_steam: bool, steam_runs: bool, own_starting: bool) -> FirstStep {
    if !through_steam {
        FirstStep::CallLutris
    } else if !steam_runs {
        FirstStep::StartAndWait
    } else if own_starting {
        FirstStep::WaitOnly
    } else {
        FirstStep::CallLutris
    }
}

/// What the end of the wait for Steam means for the launch.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReadyStep {
    /// the launch was given up or is another one meanwhile
    Ignore,
    /// no Steam: the splash says "Steam did not start."
    Fail,
    /// there is no Lutris to call: its own error is shown
    NoLauncher,
    /// call Lutris now
    CallLutris,
}

/// `ours`: the launch of the same key and token still waits. `ready`: how the wait ended.
pub fn ready_step(
    ours: bool,
    ready: lco_core::steam_start::Ready,
    has_launcher: bool,
) -> ReadyStep {
    use lco_core::steam_start::Ready;
    match (ours, ready, has_launcher) {
        (false, _, _) => ReadyStep::Ignore,
        (true, Ready::NoSteam, _) => ReadyStep::Fail,
        (true, _, false) => ReadyStep::NoLauncher,
        (true, Ready::Plugin | Ready::SteamOnly, true) => ReadyStep::CallLutris,
    }
}

#[cfg(test)]
#[path = "steam_tests.rs"]
mod tests;
