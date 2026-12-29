//! Hot settings (Theme API 1.35): settings changed where they stand in the guide, without a page of their own. The System
//! tab has the PC's sound volume and the screens' brightness; the player's tab has the volume of the game that runs.
//!
//! A hot row is an `ActionItem` of the group [`GROUP`] with a `level` (0..1) and its value as words in `hint`. Left and
//! right on it call `GuideMenu.nudge(id, dir)`; A calls `Actions.invoke(id, "")` and switches the row whose `glyph` is
//! [`SWITCH_GLYPH`] off and on (the Volume row: mute).
//!
//! Since 1.39 the System tab has one row for both, [`LEVELS`], of the group [`MENU_GROUP`]: A on it opens a small menu
//! (`GuideMenu.menu-id`, `menu-items`) and the two hot rows stand in there. A theme older than that keeps them in the tab.
//!
//! Since 1.52 the player's tab also has a row for each frame rate overlay that is really in the game that runs, MangoHud and
//! PresentMon, of the group [`TOGGLE_GROUP`]: it says "Shown" or "Hidden" and A switches it. It has no steps.
//!
//! This file is the part without a system: the steps, the words, the rows and what the programs print. The programs
//! themselves (`wpctl`, `pactl`, Plasma's brightness service) are run by `lco_desktop::hot`.

use crate::game_halt;
pub use crate::mangohud::{Hud, Why};
use crate::ui_words::tr;

/// `ActionItem.group` of a hot row.
pub const GROUP: &str = "hot";
/// `ActionItem.group` of a row that opens a small menu of its own (1.39).
pub const MENU_GROUP: &str = "menu";
/// `ActionItem.group` of a row that A switches on and off where it stands (1.52): `checked` says that it is on, `hint` says it
/// in words.
pub const TOGGLE_GROUP: &str = "toggle";
/// The id of the row whose menu has the volume and the brightness (1.39).
pub const LEVELS: &str = "hot.levels";
/// The id of the row of the PC's sound volume.
pub const VOLUME: &str = "hot.volume";
/// The id of the row of the screens' brightness.
pub const BRIGHTNESS: &str = "hot.brightness";
/// The id of the row of the running game's own volume.
pub const GAME_VOLUME: &str = "hot.game-volume";
/// The id of the row that shows and hides MangoHud in the running game (1.52).
pub const MANGOHUD: &str = "hot.mangohud";
/// The id of the row that shows and hides PresentMon's overlay in the running game (1.52).
pub const PRESENTMON: &str = "hot.presentmon";
/// The id of the card at the foot of the guide (`GuideMenu.foot.action`, 1.53) in a theme that asks for its menu: the hot rows of
/// the game that runs stand in there (`guide_menu::card_menu`).
pub const CARD: &str = "hot.card";
/// `ActionItem.glyph` of a hot row that A switches off and on.
pub const SWITCH_GLYPH: &str = "a";
/// One step, in percent.
pub const STEP: u32 = 5;

/// A volume: how loud, and whether it is muted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level {
    /// 0 to 100
    pub pct: u32,
    /// muted
    pub muted: bool,
}

/// What is known of the sound of the game that runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameSound {
    /// no game runs: there is no row
    #[default]
    NoGame,
    /// a game runs and plays nothing yet: the row is there, dim
    Silent,
    /// its volume in percent
    Level(u32),
}

/// A frame rate overlay that can be in a game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    /// MangoHud
    MangoHud,
    /// PresentMon for Linux
    PresentMon,
}

impl Overlay {
    /// The one that the row `id` switches.
    pub fn of(id: &str) -> Option<Overlay> {
        match id {
            MANGOHUD => Some(Overlay::MangoHud),
            PRESENTMON => Some(Overlay::PresentMon),
            _ => None,
        }
    }
}

/// What is known of the hot settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// the PC's sound volume; `None`: nothing can read it (no row)
    pub volume: Option<Level>,
    /// the screens' brightness in percent; `None`: nothing can set it (no row)
    pub brightness: Option<u32>,
    /// the game that runs
    pub game: GameSound,
    /// MangoHud in that game
    pub mangohud: Hud,
    /// PresentMon's overlay in that game
    pub presentmon: Hud,
}

impl State {
    /// What is known of an overlay.
    pub fn overlay(&self, o: Overlay) -> Hud {
        match o {
            Overlay::MangoHud => self.mangohud,
            Overlay::PresentMon => self.presentmon,
        }
    }
}

/// One hot row, as the hosts make an `ActionItem` of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// [`VOLUME`], [`BRIGHTNESS`], [`GAME_VOLUME`], [`MANGOHUD`], [`PRESENTMON`] or [`LEVELS`]
    pub id: &'static str,
    /// what the row says
    pub label: String,
    /// the value as words ("65 %", "Muted", "No sound")
    pub hint: String,
    /// 0..1, what the meter shows (0 while muted)
    pub level: f32,
    /// false: drawn dim, a step does nothing
    pub enabled: bool,
    /// A switches it off and on
    pub switch: bool,
    /// it is switched off now (muted, hidden), see [`Row::checked`]
    pub off: bool,
}

impl Row {
    /// It opens a menu and has no value of its own.
    pub fn opens(&self) -> bool {
        self.id == LEVELS
    }

    /// `ActionItem.group`.
    pub fn group(&self) -> &'static str {
        if self.opens() {
            MENU_GROUP
        } else if self.switches() {
            TOGGLE_GROUP
        } else {
            GROUP
        }
    }

    fn switches(&self) -> bool {
        Overlay::of(self.id).is_some()
    }

    /// `ActionItem.checked`. A row of the group [`TOGGLE_GROUP`]: it is on. A hot row says with it that it is switched off, and
    /// only in the small menu (`in_menu`, 1.39): a theme of 1.35 would draw a check mark on its own row.
    pub fn checked(&self, in_menu: bool) -> bool {
        if self.switches() {
            !self.off
        } else {
            in_menu && self.off
        }
    }
}

/// A percent as the rows write it, with a space before the sign ("65 %").
pub fn percent_text(pct: u32) -> String {
    format!("{pct} %")
}

fn volume_row(id: &'static str, label: &str, l: Level, switch: bool) -> Row {
    Row {
        id,
        label: tr(label),
        hint: if l.muted {
            tr("Muted")
        } else {
            percent_text(l.pct)
        },
        level: if l.muted { 0.0 } else { l.pct as f32 / 100.0 },
        enabled: true,
        switch,
        off: l.muted,
    }
}

/// The row that opens the menu of [`system_rows`]: named after what is in there; `None` when nothing is.
pub fn levels_row(s: &State) -> Option<Row> {
    let label = match (s.volume, s.brightness) {
        (Some(_), Some(_)) => "Volume and brightness",
        (Some(_), None) => "Volume",
        (None, Some(_)) => "Brightness",
        (None, None) => return None,
    };
    Some(Row {
        id: LEVELS,
        label: tr(label),
        hint: String::new(),
        level: 0.0,
        enabled: true,
        switch: false,
        off: false,
    })
}

/// What stands on the System tab above Settings. `menus`: the theme draws the small menus (1.39), so it is the one row
/// that opens them; else the hot rows themselves.
pub fn system_top(s: &State, menus: bool) -> Vec<Row> {
    if menus {
        levels_row(s).into_iter().collect()
    } else {
        system_rows(s)
    }
}

/// The hot rows of the System tab (1.35), and of the menu of [`LEVELS`] (1.39), in order: Volume, then Brightness; only those that are known.
pub fn system_rows(s: &State) -> Vec<Row> {
    let mut v = Vec::new();
    if let Some(l) = s.volume {
        v.push(volume_row(VOLUME, "Volume", l, true));
    }
    if let Some(b) = s.brightness {
        v.push(Row {
            id: BRIGHTNESS,
            label: tr("Brightness"),
            hint: percent_text(b),
            level: b as f32 / 100.0,
            enabled: true,
            switch: false,
            off: false,
        });
    }
    v
}

/// The hot rows of the player's tab: the volume of the game that runs, then the overlays that are in it (none without a
/// game).
pub fn player_rows(s: &State) -> Vec<Row> {
    let mut v = game_volume_row(s);
    if !v.is_empty() {
        v.extend(overlay_row(MANGOHUD, "MangoHud", s.mangohud));
        v.extend(overlay_row(PRESENTMON, "PresentMon", s.presentmon));
    }
    v
}

fn overlay_row(id: &'static str, label: &str, h: Hud) -> Option<Row> {
    let (hint, shown) = match h {
        Hud::Absent => return None,
        Hud::Shown(true) => ("Shown", true),
        Hud::Shown(false) => ("Hidden", false),
        Hud::Fixed(Why::AtLaunch) => ("Fixed at launch", false),
        Hud::Fixed(Why::NoFile) => ("No settings file", false),
        Hud::Fixed(Why::Locked) => ("Settings locked", false),
        Hud::Fixed(Why::Unsafe) => ("Needs an update", false),
    };
    Some(Row {
        id,
        label: label.into(),
        hint: tr(hint),
        level: 0.0,
        enabled: matches!(h, Hud::Shown(_)),
        switch: false,
        off: !shown,
    })
}

fn game_volume_row(s: &State) -> Vec<Row> {
    match s.game {
        GameSound::NoGame => Vec::new(),
        GameSound::Silent => vec![Row {
            id: GAME_VOLUME,
            label: tr("Game volume"),
            hint: tr("No sound"),
            level: 0.0,
            enabled: false,
            switch: false,
            off: false,
        }],
        GameSound::Level(p) => vec![volume_row(
            GAME_VOLUME,
            "Game volume",
            Level {
                pct: p,
                muted: false,
            },
            false,
        )],
    }
}

/// `pct` after one step up (`dir` > 0) or down, on the grid of [`STEP`] and kept between 0 and 100. A value between two
/// marks goes to the next mark in that direction (63 goes to 65 or to 60). 0 is a place for the brightness too: Plasma's
/// 0 is the lowest level that can still be seen, never a dark screen.
pub fn stepped(pct: u32, dir: i32) -> u32 {
    let pct = pct.min(100);
    let to = if dir > 0 {
        (pct / STEP + 1) * STEP
    } else if dir < 0 {
        pct.saturating_sub(1) / STEP * STEP
    } else {
        pct
    };
    to.min(100)
}

/// What one step does to the state: the new state and what has to be told to the system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// the PC's volume is set; `wake`: and a muted one sounds again
    Volume {
        /// percent
        pct: u32,
        /// take the mute off as well
        wake: bool,
    },
    /// the PC's sound is muted or sounds again
    Mute(bool),
    /// the screens are set
    Brightness(u32),
    /// the game's streams are set
    Game(u32),
    /// an overlay in the game is shown, or hidden
    Overlay(Overlay, bool),
}

/// One step of the row `id`: the state after it and the change to make; `None` when the row is not there, cannot be
/// changed now, or is at its end already.
pub fn nudge(s: &State, id: &str, dir: i32) -> Option<(State, Change)> {
    let mut n = *s;
    match id {
        VOLUME => {
            let l = s.volume?;
            let to = stepped(l.pct, dir);
            // a step up makes a muted volume sound again, also at its top
            let wake = l.muted && dir > 0;
            if to == l.pct && !wake {
                return None;
            }
            n.volume = Some(Level {
                pct: to,
                muted: l.muted && !wake,
            });
            Some((n, Change::Volume { pct: to, wake }))
        }
        BRIGHTNESS => {
            let b = s.brightness?;
            let to = stepped(b, dir);
            (to != b).then(|| {
                n.brightness = Some(to);
                (n, Change::Brightness(to))
            })
        }
        GAME_VOLUME => {
            let GameSound::Level(p) = s.game else {
                return None;
            };
            let to = stepped(p, dir);
            (to != p).then(|| {
                n.game = GameSound::Level(to);
                (n, Change::Game(to))
            })
        }
        _ => None,
    }
}

/// A on the row `id`: the Volume row is muted or sounds again, an overlay is shown or hidden; the other rows have nothing
/// for A.
pub fn press(s: &State, id: &str) -> Option<(State, Change)> {
    let mut n = *s;
    if let Some(o) = Overlay::of(id) {
        let Hud::Shown(on) = s.overlay(o) else {
            return None;
        };
        *match o {
            Overlay::MangoHud => &mut n.mangohud,
            Overlay::PresentMon => &mut n.presentmon,
        } = Hud::Shown(!on);
        return Some((n, Change::Overlay(o, !on)));
    }
    if id != VOLUME {
        return None;
    }
    let l = s.volume?;
    n.volume = Some(Level {
        pct: l.pct,
        muted: !l.muted,
    });
    Some((n, Change::Mute(!l.muted)))
}

/// The prompts while the bar is on the hot row `id`, as (glyph, label): left and right step it, the shoulders change the
/// tab, and A mutes the Volume row. On what opens a small menu ([`LEVELS`], "Power", the card at the foot) A does that. `None` for a row
/// that has no steps (an overlay's: A is the usual "Select" there). (NXE's own
/// tables for the zones `guide-level`, `guide-switch` and `guide-opens` say the same in the console.)
pub fn prompts(id: &str) -> Option<Vec<(&'static str, &'static str)>> {
    if crate::guide_menu::opens(id).is_some() {
        return Some(vec![("a", "Select"), ("lb+rb", "Tab"), ("b", "Back")]);
    }
    if !is_hot(id) || Overlay::of(id).is_some() {
        return None;
    }
    let mut v = Vec::new();
    if id == VOLUME {
        v.push(("a", "Mute"));
    }
    v.extend([("dpad-h", "Adjust"), ("lb+rb", "Tab"), ("b", "Back")]);
    Some(v)
}

/// The prompts while a small menu of the guide is open (1.39) and its cursor is on the row `id`, as (glyph, label). The
/// tabs do not turn there. (NXE's tables for the zones `guide-menu`, `guide-menu-level`, `guide-menu-switch` and
/// `guide-menu-unmute` say the same in the console.)
pub fn menu_prompts(s: &State, id: &str) -> Vec<(&'static str, &'static str)> {
    let mut rows = system_rows(s).into_iter().chain(player_rows(s));
    match rows.find(|r| r.id == id && r.group() == GROUP && r.enabled) {
        Some(r) => {
            let mut v = Vec::new();
            if r.switch {
                v.push(("a", if r.off { "Unmute" } else { "Mute" }));
            }
            v.extend([("dpad-h", "Adjust"), ("b", "Back")]);
            v
        }
        None => vec![("a", "Select"), ("b", "Back")],
    }
}

/// True for an id of a hot row or of the row that opens their menu (the hosts answer `Actions.invoke` of these
/// themselves).
pub fn is_hot(id: &str) -> bool {
    matches!(id, VOLUME | BRIGHTNESS | GAME_VOLUME | LEVELS) || Overlay::of(id).is_some()
}

// ---- what the programs print and take

/// The default output of PipeWire, as `wpctl` names it.
pub const SINK: &str = "@DEFAULT_AUDIO_SINK@";

/// `wpctl get-volume`: "Volume: 0.65" or "Volume: 0.65 [MUTED]".
pub fn parse_wpctl(out: &str) -> Option<Level> {
    let rest = out.trim().strip_prefix("Volume:")?.trim();
    let mut parts = rest.split_whitespace();
    let v: f32 = parts.next()?.parse().ok()?;
    if !v.is_finite() || v < 0.0 {
        return None;
    }
    Some(Level {
        pct: ((v * 100.0).round() as u32).min(100),
        muted: parts.any(|p| p == "[MUTED]"),
    })
}

/// The `wpctl` arguments that read the volume.
pub fn wpctl_get() -> Vec<String> {
    vec!["get-volume".into(), SINK.into()]
}

/// The `wpctl` arguments that set the volume to `pct` percent (never above 100).
pub fn wpctl_set(pct: u32) -> Vec<String> {
    vec![
        "set-volume".into(),
        "-l".into(),
        "1.0".into(),
        SINK.into(),
        format!("{:.2}", pct.min(100) as f32 / 100.0),
    ]
}

/// The `wpctl` arguments that mute the sound or let it sound again.
pub fn wpctl_mute(on: bool) -> Vec<String> {
    vec![
        "set-mute".into(),
        SINK.into(),
        if on { "1" } else { "0" }.into(),
    ]
}

/// A playing stream of the game with its volume.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameStream {
    /// the sink input's index
    pub index: u32,
    /// its volume in percent (the loudest channel), 100 at most
    pub pct: u32,
    /// the process that sets it itself ([`game_halt::Stream::native`])
    pub native: Option<u32>,
}

/// The streams of the processes `pids` with their volumes, from the JSON of `pactl -f json list clients` and
/// `... list sink-inputs`. Which stream is the game's is [`game_halt::parse_streams`]'s rule.
pub fn parse_game_streams(clients: &str, sink_inputs: &str, pids: &[u32]) -> Vec<GameStream> {
    let mine = game_halt::parse_streams(clients, sink_inputs, pids);
    if mine.is_empty() {
        return Vec::new();
    }
    let Ok(s) = serde_json::from_str::<serde_json::Value>(sink_inputs) else {
        return Vec::new();
    };
    let num = |v: &serde_json::Value| v.as_u64().or_else(|| v.as_str()?.trim().parse().ok());
    s.as_array()
        .into_iter()
        .flatten()
        .filter_map(|o| {
            let index = u32::try_from(num(&o["index"])?).ok()?;
            let of = mine.iter().find(|m| m.index == index)?;
            // a stream with no volume of its own (a passthrough) is left out: it cannot be set
            let loudest = o["volume"]
                .as_object()?
                .values()
                .filter_map(|c| num(&c["value"]))
                .max()?;
            Some(GameStream {
                index,
                pct: (((loudest as f64) * 100.0 / 65536.0).round() as u32).min(100),
                native: of.native,
            })
        })
        .collect()
}

/// The game's sound from its streams: the loudest one's volume; [`GameSound::Silent`] without a stream.
pub fn game_sound(streams: &[GameStream]) -> GameSound {
    match streams.iter().map(|s| s.pct).max() {
        Some(p) => GameSound::Level(p),
        None => GameSound::Silent,
    }
}

/// The `pactl` arguments that set a stream's volume.
pub fn pactl_set(index: u32, pct: u32) -> Vec<String> {
    vec![
        "set-sink-input-volume".into(),
        index.to_string(),
        format!("{}%", pct.min(100)),
    ]
}

/// `presentmon overlay status --process_id P`: "game.exe[123]: overlay hidden, top-left, scale auto, available".
/// [`Hud::Absent`] when the overlay is not loaded in the game ("not available"), or nothing is said.
pub fn parse_presentmon(out: &str) -> Hud {
    out.lines()
        .find_map(|l| {
            let says = l.rsplit_once("]: overlay ")?.1;
            let mut words = says.split(", ");
            let shown = match words.next()? {
                "visible" => true,
                "hidden" => false,
                _ => return None,
            };
            words
                .any(|w| w.trim() == "available")
                .then_some(Hud::Shown(shown))
        })
        .unwrap_or_default()
}

/// The `presentmon` arguments that read (`None`), show or hide the overlay in the process `pid`.
pub fn presentmon_args(pid: u32, on: Option<bool>) -> Vec<String> {
    let what = match on {
        None => "status",
        Some(true) => "show",
        Some(false) => "hide",
    };
    vec![
        "overlay".into(),
        what.into(),
        "--process_id".into(),
        pid.to_string(),
    ]
}

/// The brightness of the screens as one percent: the mean of `(now, max)` of each screen that can be set; `None`
/// without one.
pub fn brightness_percent(screens: &[(i32, i32)]) -> Option<u32> {
    let parts: Vec<f64> = screens
        .iter()
        .filter(|(_, max)| *max > 0)
        .map(|(now, max)| f64::from((*now).clamp(0, *max)) / f64::from(*max))
        .collect();
    if parts.is_empty() {
        return None;
    }
    let mean = parts.iter().sum::<f64>() / parts.len() as f64;
    Some(((mean * 100.0).round() as u32).min(100))
}

/// What a screen with the range `max` is set to for `pct` percent.
pub fn brightness_value(pct: u32, max: i32) -> i32 {
    let pct = pct.min(100);
    ((f64::from(max) * f64::from(pct) / 100.0).round() as i32).clamp(0, max.max(0))
}

#[cfg(test)]
#[path = "hot_tests.rs"]
mod tests;
