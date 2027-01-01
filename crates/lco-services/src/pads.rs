//! The controller settings in Settings: the pages "pads" (the connected controllers), "pads-adv" (the
//! settings of all of them), "pads-chords" (what Guide plus a button does), "pad-detail" (one controller),
//! and the stands of "pad-test" and "pad-calib" that the live view and the calibration fill in.
//!
//! The pages are made of the usual form rows. What they say comes from [`Env`] (what InputPlumber, the
//! saved choices and the layouts file say), read off the UI thread; [`rows`], [`press`], [`flag`] and
//! [`choose`] are pure functions of it, and [`apply`] writes a [`Change`] (blocking: for a worker thread).
//! Only the thin glue at the bottom touches the window. SPDX-License-Identifier: GPL-3.0-only

use crate::calib::PadCal;
use lco_core::guide_chord::{self, ChordAction, ChordButton};
use lco_desktop::inputplumber::{
    self, Fake, PS_DS5, PS_DS5_EDGE, PS_OFF, Pad, Plumber, Saved, prompt_family, short_pad_name,
};
use lco_desktop::joycon;
use lco_desktop::layout::{Deadzone, Layouts, PadOpts, PlayerLayout, StickCals, StickMode};
use lco_desktop::pad_battery::{self, Battery};
pub use lco_desktop::profile_rows::AS_XBOX;
use lco_desktop::profile_rows::AS_XBOX_LABEL;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, mpsc};
use std::time::Instant;

/// The pages of the controller settings, in FORMS.
pub const PAGES: [&str; 7] = [
    "pads",
    "pads-adv",
    "pads-chords",
    "pad-detail",
    "pad-test",
    "pad-calib",
    "pad-zones",
];

/// Is `id` a page of the controller settings? These stand in no list of Settings: a button opens each of
/// them and B goes back to the page it was opened from.
pub fn is_page(id: &str) -> bool {
    PAGES.contains(&id)
}

/// Is `id` a page about one pad that the controller tester reads live? The live view, the Calibration page (and its
/// wizard) and the hand-set zones.
pub fn is_live_page(id: &str) -> bool {
    matches!(id, "pad-test" | "pad-calib" | "pad-zones")
}

/// The longest name a controller is given.
pub const NAME_MAX: usize = 24;
/// Minutes of no input before a Bluetooth controller is turned off when nothing was chosen.
pub const IDLE_DEFAULT: u32 = 15;
/// The choices of the idle shutdown, in minutes (0 is never).
pub const IDLE_CHOICES: [u32; 8] = [0, 5, 10, 15, 20, 30, 45, 60];

// ---------------------------------------------------------------------------------------------
// What the pages are made from

/// What the pages know. Read by [`read`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Env {
    /// InputPlumber answered.
    pub ip: bool,
    /// The pads, in player order, also one that dropped out of a game ([`Pad::empty`]).
    pub pads: Vec<Pad>,
    /// The updated InputPlumber (it publishes `DevNodes`): dead zones, idle shutdown and the live view.
    pub devnodes: bool,
    /// The gamepad target ids it can make; empty when unknown.
    pub ps_ids: Vec<String>,
    /// controllers.json.
    pub saved: Saved,
    /// Per pad key: the Nintendo button layout is on.
    pub nintendo: BTreeMap<String, bool>,
    /// The Joy-Con files.
    pub joycon: joycon::State,
    /// Per pad key: the stick and trigger calibration it has (a pad with none is not in it).
    pub zones: BTreeMap<String, Deadzone>,
    /// Per pad key: the corrections of its sticks' centre and range (a pad with none is not in it).
    pub sticks: BTreeMap<String, StickCals>,
    /// The running InputPlumber can correct a stick's centre and range: the calibration makes a correction, else it
    /// makes a dead zone and an outer limit.
    pub corrects: bool,
    /// What the first Sony pad that is on really is, while no PlayStation choice was saved: "off", "ds5" or
    /// "ds5-edge" (None: no such pad, or the choice is saved).
    pub ps_live: Option<String>,
    /// Per pad key: what the pad's usual layout (the global one) makes of its left and right stick when that is
    /// not a stick, "the mouse" or "keys": the calibration does not reach it (a pad whose sticks stay sticks is not in it).
    pub sticks_away: BTreeMap<String, [Option<&'static str>; 2]>,
    /// Per pad key: its battery (a pad with none known is not in it).
    pub batteries: BTreeMap<String, Battery>,
    /// The running InputPlumber can give a game Xbox controllers only.
    pub changes_types: bool,
    /// The fix for games that take a controller only from Steam is switched on. `None`: it is not on this PC. Filled in by the host.
    pub steam_fix: Option<bool>,
}

impl Env {
    /// Whether every game sees the PlayStation controllers as Xbox ones: what was chosen, else what InputPlumber
    /// makes of them by itself.
    fn is_playstation_off(&self) -> bool {
        self.playstation_support() == Some(PS_OFF)
    }

    fn playstation_support(&self) -> Option<&str> {
        let chosen = self.saved.ps_global.as_deref();
        chosen.or(self.ps_live.as_deref())
    }

    /// The look of the prompts of `p`: what `Input.pad-family` says for it.
    pub fn family(&self, p: &Pad) -> String {
        let opts = PadOpts {
            nintendo: self.nintendo.get(&p.key).copied().unwrap_or(false),
            ..PadOpts::default()
        };
        prompt_family(
            p,
            Some(&opts).filter(|o| o.nintendo),
            self.saved.pad(&p.key),
        )
        .to_owned()
    }

    /// The calibration of the pad with this key (the identity when it has none).
    pub fn zone(&self, key: &str) -> Deadzone {
        self.zones.get(key).copied().unwrap_or_default()
    }

    /// The whole calibration of the pad with this key: its zones and the corrections of its sticks.
    pub fn cal(&self, key: &str) -> PadCal {
        PadCal {
            zones: self.zone(key),
            sticks: self.sticks.get(key).copied().unwrap_or_default(),
        }
    }

    /// [`Env::cal`] from now on (what a read would find after [`save_cal`]).
    pub fn set_cal(&mut self, key: &str, c: PadCal) {
        if c.zones.is_identity() {
            self.zones.remove(key);
        } else {
            self.zones.insert(key.to_owned(), c.zones);
        }
        if c.sticks.is_identity() {
            self.sticks.remove(key);
        } else {
            self.sticks.insert(key.to_owned(), c.sticks);
        }
    }

    /// How a pad is connected and its battery: "Bluetooth", "Bluetooth \u{b7} 95 %".
    pub fn state_text(&self, p: &Pad) -> String {
        match self.batteries.get(&p.key) {
            Some(b) => format!("{} \u{b7} {}", tag(p), b.text()),
            None => tag(p).to_owned(),
        }
    }

    /// The pad with this key.
    pub fn pad(&self, key: &str) -> Option<&Pad> {
        self.pads.iter().find(|p| p.key == key)
    }
}

/// Looks at everything. Blocking: for a worker thread.
pub fn read(p: &dyn Plumber, saved: Saved, lay: &Layouts, joy: joycon::State) -> Env {
    let nintendo = |pads: &[Pad]| {
        pads.iter()
            .map(|d| {
                (
                    d.key.clone(),
                    lay.global.opts_for(&d.key).is_some_and(|o| o.nintendo),
                )
            })
            .collect()
    };
    match p.state() {
        Err(_) => Env {
            saved,
            joycon: joy,
            ..Env::default()
        },
        Ok(st) => Env {
            ps_live: if saved.ps_global.is_none() {
                live_ps(p, &st.pads)
            } else {
                None
            },
            ip: true,
            devnodes: p.supports_devnodes(),
            ps_ids: p.supported_target_ids().unwrap_or_default(),
            nintendo: nintendo(&st.pads),
            zones: st
                .pads
                .iter()
                .filter_map(|d| Some((d.key.clone(), lay.global.opts_for(&d.key)?.deadzone?)))
                .collect(),
            sticks: st
                .pads
                .iter()
                .filter_map(|d| Some((d.key.clone(), lay.global.opts_for(&d.key)?.sticks?)))
                .collect(),
            corrects: p.probe_features().stick_calibration,
            sticks_away: st
                .pads
                .iter()
                .enumerate()
                // the layout of the pad's player slot (its place in the controller order), as the apply chain
                // picks it, not the old table keyed by the pad
                .filter_map(|(slot, d)| {
                    let away = sticks_away(lay.usual_for(slot as u32, &d.key)?);
                    away.iter()
                        .any(Option::is_some)
                        .then(|| (d.key.clone(), away))
                })
                .collect(),
            batteries: batteries(&pad_battery::now()),
            changes_types: p.changes_types(),
            steam_fix: None,
            pads: st.pads,
            saved,
            joycon: joy,
        },
    }
}

/// [`Env::batteries`] of the pads that were seen.
pub fn batteries(seen: &[pad_battery::PadSeen]) -> BTreeMap<String, Battery> {
    seen.iter()
        .filter_map(|p| Some((p.key.clone(), p.battery?)))
        .collect()
}

/// What a layout makes of the left and right stick when the calibration does not reach it (see
/// [`StickMode::calibration_applies`]): "the mouse" or "keys"; None for a stick that stays a stick.
pub fn sticks_away(l: &PlayerLayout) -> [Option<&'static str>; 2] {
    let what = |m: &StickMode| match m {
        _ if m.calibration_applies() => None,
        StickMode::Mouse { .. } => Some("the mouse"),
        _ => Some("keys"),
    };
    [what(&l.left), what(&l.right)]
}

/// The name to save for the pad `key` from what was typed: trimmed and cut; one that is the pad's own short
/// name is none, so the pad keeps its own.
pub fn named(env: Option<&Env>, key: &str, typed: &str) -> String {
    let name: String = typed.trim().chars().take(NAME_MAX).collect();
    let own = env
        .and_then(|e| e.pads.iter().find(|p| p.key == key))
        .is_some_and(|p| name == short_pad_name(&p.name));
    if own { String::new() } else { name }
}

/// The PlayStation setting the first Sony pad that is on shows (its gamepad target), for a console that
/// never saved one: InputPlumber's own default is what the pad is, not "Off".
pub fn live_ps(p: &dyn Plumber, pads: &[Pad]) -> Option<String> {
    let pad = pads.iter().find(|x| x.on && !x.empty && x.is_sony())?;
    let types = p.target_types(&pad.path).ok()?;
    Some(
        if types.iter().any(|t| t == "ds5-edge") {
            PS_DS5_EDGE
        } else if types.iter().any(|t| t == "ds5") {
            PS_DS5
        } else {
            PS_OFF
        }
        .to_owned(),
    )
}

/// The idle shutdown choice nearest to `minutes` (what the row shows and the idle thread keeps, when a hand
/// edited file holds a value the row does not offer).
pub fn idle_snap(minutes: u32) -> u32 {
    // 0 is Never: only an exact 0 stays there, a small value is not turned into "off"
    let from = usize::from(minutes > 0 && IDLE_CHOICES.first() == Some(&0));
    IDLE_CHOICES[from..]
        .iter()
        .copied()
        .min_by_key(|m| m.abs_diff(minutes))
        .unwrap_or(IDLE_DEFAULT)
}

/// One row of a page, before it is a value of the window.
#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    pub id: String,
    pub kind: &'static str,
    pub label: String,
    pub help: String,
    pub text: String,
    pub flag: bool,
    pub choices: Vec<(String, String)>,
    pub selected: i64,
    pub enabled: bool,
    /// A slider: its value, its ends, its step and its unit.
    pub num: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub unit: &'static str,
}

impl Spec {
    pub fn new(id: &str, kind: &'static str, label: &str) -> Spec {
        Spec {
            id: id.into(),
            kind,
            label: label.into(),
            help: String::new(),
            text: String::new(),
            flag: false,
            choices: vec![],
            selected: -1,
            enabled: true,
            num: 0.0,
            min: 0.0,
            max: 0.0,
            step: 0.0,
            unit: "",
        }
    }
    pub fn slider(id: &str, label: &str, num: f64, (min, max): (f64, f64)) -> Spec {
        Spec {
            num,
            min,
            max,
            step: 1.0,
            unit: " %",
            ..Spec::new(id, "slider", label)
        }
    }
    pub fn section(id: &str, label: &str) -> Spec {
        Spec::new(id, "section", label)
    }
    pub fn info(id: &str, label: &str, text: &str) -> Spec {
        Spec::new(id, "info", label).text(text)
    }
    pub fn button(id: &str, label: &str, text: &str) -> Spec {
        Spec::new(id, "button", label).text(text)
    }
    pub fn toggle(id: &str, label: &str, on: bool) -> Spec {
        let mut x = Spec::new(id, "toggle", label);
        x.flag = on;
        x
    }
    pub fn choice(
        id: &str,
        label: &str,
        choices: Vec<(String, String)>,
        selected: Option<usize>,
    ) -> Spec {
        let mut x = Spec::new(id, "choice", label);
        x.text = selected
            .and_then(|i| choices.get(i))
            .map(|c| c.1.clone())
            .unwrap_or_default();
        x.selected = selected.map_or(-1, |i| i as i64);
        x.choices = choices;
        x
    }
    pub fn text(mut self, t: &str) -> Spec {
        self.text = t.into();
        self
    }
    pub fn help(mut self, t: &str) -> Spec {
        self.help = t.into();
        self
    }
    pub fn enabled(mut self, on: bool) -> Spec {
        self.enabled = on;
        self
    }
}

/// "Bluetooth" or "USB": what the list says beside a pad (a USB dongle reads USB).
pub fn tag(p: &Pad) -> &'static str {
    if p.wireless { "Bluetooth" } else { "USB" }
}

/// The idle shutdown choices as the row lists them.
pub fn idle_choices() -> Vec<(String, String)> {
    IDLE_CHOICES
        .iter()
        .map(|m| {
            let t = match m {
                0 => "Never".to_owned(),
                m => format!("{m} minutes"),
            };
            (m.to_string(), t)
        })
        .collect()
}

/// The PlayStation choices: those InputPlumber can make (all of them when it does not say).
pub fn ps_choices(env: &Env) -> Vec<(String, String)> {
    [
        (PS_OFF, "Off"),
        (PS_DS5, "DualSense"),
        (PS_DS5_EDGE, "DualSense Edge"),
    ]
    .iter()
    .filter(|(id, _)| *id == PS_OFF || env.ps_ids.is_empty() || env.ps_ids.iter().any(|i| i == id))
    .map(|(i, t)| ((*i).to_owned(), (*t).to_owned()))
    .collect()
}

pub fn chord_choices() -> Vec<(String, String)> {
    ChordAction::ALL
        .iter()
        .map(|a| (a.token().to_owned(), a.label().to_owned()))
        .collect()
}

/// Is the Guide button chords switch on (the default)?
pub fn chords_on(s: &Saved) -> bool {
    s.chords_enabled.unwrap_or(true)
}

/// The rows of a page. `key` is the pad the detail pages are about.
pub fn rows(page: &str, env: &Env, key: &str) -> Vec<Spec> {
    // the switches stand under the other rows, as on every page of the settings
    lco_core::form_order::switches_last(page_rows(page, env, key), |x| x.kind.to_string())
}

fn page_rows(page: &str, env: &Env, key: &str) -> Vec<Spec> {
    match page {
        "pads" => pads_rows(env),
        "pads-adv" => adv_rows(env),
        "pads-chords" => chord_rows(env),
        "pad-detail" | "pad-test" | "pad-calib" | "pad-zones" => match env.pad(key) {
            None => vec![Spec::info(
                "pad-gone",
                "This controller is not connected",
                if env.ip {
                    ""
                } else {
                    lco_core::guide::IP_OFF_HINT
                },
            )],
            Some(p) => match page {
                "pad-detail" => detail_rows(env, p),
                "pad-test" => vec![Spec::info(
                    "pad-test-note",
                    &p.display_name(),
                    if p.dev_nodes.is_empty() {
                        LIVE_NEEDS_IP
                    } else {
                        "Live view"
                    },
                )],
                "pad-zones" => zone_rows(env, p),
                _ => calib_rows(env, p),
            },
        },
        _ => vec![],
    }
}

pub fn pads_rows(env: &Env) -> Vec<Spec> {
    let mut l = vec![];
    if !env.ip {
        l.push(Spec::info(
            "pads-off",
            "Controllers cannot be read",
            lco_core::guide::IP_OFF_HINT,
        ));
    }
    l.push(Spec::section("pads-heading", "Connected Controllers"));
    // only a list that was read can be empty: with InputPlumber down the row above says so
    if env.ip && env.pads.iter().all(|p| p.empty) {
        l.push(Spec::info("pads-none", "No controllers connected", ""));
    }
    for (i, p) in env.pads.iter().enumerate().filter(|(_, p)| !p.empty) {
        // a theme may draw only the description: the battery stands there too
        let battery = env.batteries.get(&p.key);
        let battery = battery.map_or(String::new(), |b| {
            format!(" Battery: {}.", b.text().to_lowercase())
        });
        l.push(
            Spec::button(
                &format!("pad-open:{i}"),
                &p.display_name(),
                &env.state_text(p),
            )
            .help(&format!(
                "Connected by {}.{battery} Its name, rumble, button layout, input test and calibration.",
                tag(p)
            )),
        );
    }
    l.push(
        Spec::button("pads-adv", "Advanced Settings", "Open")
            .help("Settings for every controller: idle shutdown, Joy-Con pairs, PlayStation support and Guide button chords."),
    );
    l
}

pub fn adv_rows(env: &Env) -> Vec<Spec> {
    let s = &env.saved;
    let minutes = idle_snap(s.idle_minutes.unwrap_or(IDLE_DEFAULT));
    let idle = Spec::choice(
        "pads-idle",
        "Idle Gamepad Shutdown Timeout",
        idle_choices(),
        IDLE_CHOICES.iter().position(|m| *m == minutes),
    )
    .help(if env.devnodes {
        "Bluetooth controllers only. Not while a game runs."
    } else {
        "Needs the updated InputPlumber"
    })
    .enabled(env.devnodes);
    let ps = ps_choices(env);
    let shown = env.playstation_support().unwrap_or(PS_OFF);
    let at = ps.iter().position(|c| c.0 == shown);
    let ps = Spec::choice("pads-ps", "PlayStation Controller Support", ps, at)
        .help(if env.ip {
            "Controllers are made again with the new setting: 2 to 7 seconds."
        } else {
            "Needs InputPlumber running"
        })
        .enabled(env.ip);
    let joy = Spec::toggle(
        "pads-joycon",
        "Combine Joy-Con Pairs (experimental)",
        s.joycon_combine,
    )
    .help(if env.joycon.installed {
        "Experimental. Takes effect when InputPlumber starts again."
    } else {
        "Not installed"
    })
    .enabled(env.joycon.installed);
    let fix = env.steam_fix.map(|on| {
        Spec::toggle("pads-steam-fix", "Steam Input Fix", on)
            .help("Gives your controller to games that take one only from Steam, such as Monster Hunter Wilds.")
    });
    let mut all = vec![
        idle,
        ps,
        joy,
        Spec::toggle("pads-exit", "Turn off controllers when exiting", s.off_on_exit)
            .help("Bluetooth controllers only. Not while a game runs."),
        Spec::toggle("pads-chords-on", "Enable Guide Button Chords", chords_on(s)).help(
            "Guide plus a button. The game still sees both buttons, and so does a quick press of Guide.",
        ),
        Spec::button("pads-chords", "Guide Button Chords", "Open").enabled(chords_on(s)),
    ];
    if let Some(fix) = fix {
        all.insert(2, fix);
    }
    all
}

/// The switch of a game that only knows Xbox controllers ([`Layouts::is_playstation_as_xbox`]). It stands on the page
/// of the game's controller layouts. `env` is None until the pads were looked at.
pub fn as_xbox_row(env: Option<&Env>, is_on: bool) -> Spec {
    let row = |is_on| Spec::toggle(AS_XBOX, AS_XBOX_LABEL, is_on);
    let cannot = match env {
        Some(e) if !e.ip => "Needs InputPlumber running",
        Some(e) if e.is_playstation_off() => {
            let why = "All games see them as Xbox already: PlayStation Controller Support is off.";
            return row(true).help(why).enabled(false);
        }
        Some(e) if !e.changes_types => "Needs the updated InputPlumber",
        _ => {
            return row(is_on).help(
                "For games that only work with Xbox controllers. No adaptive triggers, fine vibration, touchpad \
or motion then.",
            );
        }
    };
    // it can always be turned off
    row(is_on).help(cannot).enabled(is_on)
}

pub fn chord_rows(env: &Env) -> Vec<Spec> {
    let table = guide_chord::table_from_pairs(&env.saved.chords);
    let on = chords_on(&env.saved);
    ChordButton::ALL
        .iter()
        .copied()
        .map(|b| {
            let action = guide_chord::action_for(&table, b);
            let at = ChordAction::ALL.iter().position(|a| *a == action);
            // a hold action runs after Guide and the partner stayed down: the row says so
            let label = if action.held() {
                format!("Hold Guide + {}", b.label())
            } else {
                format!("Guide + {}", b.label())
            };
            Spec::choice(&format!("chord:{}", b.token()), &label, chord_choices(), at).enabled(on)
        })
        .collect()
}

pub fn detail_rows(env: &Env, p: &Pad) -> Vec<Spec> {
    let prefs = env.saved.pad(&p.key);
    let ping = Spec::button("pad-ping", "Identify Controller", "Ping").enabled(p.rumble);
    let rumble = Spec::toggle(
        "pad-rumble",
        "Game rumble",
        !prefs.is_some_and(|x| x.rumble_off),
    )
    .enabled(p.rumble);
    let mut l = vec![
        Spec::new("pad-name", "text", "Controller Name")
            .text(&p.display_name())
            .help("Leave it empty to give back the name the controller came with."),
    ];
    l.extend([
        if p.rumble {
            ping.help("Makes this controller rumble for a moment, so you can tell which one it is.")
        } else {
            ping.help("This controller cannot rumble.")
        },
        if p.rumble {
            rumble
        } else {
            rumble.help("This controller cannot rumble.")
        },
        Spec::section("pad-adv-heading", "Advanced Settings"),
        Spec::toggle(
            "pad-nintendo",
            "Use Nintendo Button Layout",
            env.nintendo.get(&p.key).copied().unwrap_or(false),
        )
        .help("Swaps A/B and X/Y."),
        Spec::toggle(
            "pad-glyphs",
            "Universal Face Button Glyphs",
            prefs.is_some_and(|x| x.universal_glyphs),
        ),
        Spec::button("pad-test", "Test Device Inputs", "Begin Test")
            .help("Shows every button, stick and trigger as you press and move them."),
        Spec::button("pad-calib", "Calibration", "Open")
            .help("Recalibrate a thumbstick that drifts or falls short, set the dead zones by hand, and the gyro."),
    ]);
    // last: it comes and goes with what the pad says, and no other row may move under the cursor
    if let Some(b) = env.batteries.get(&p.key) {
        l.push(Spec::info("pad-battery", "Battery", &b.text()));
    }
    l
}

/// The note of the live view on an InputPlumber that does not publish the nodes of its pads.
pub const LIVE_NEEDS_IP: &str = "Updated InputPlumber needed for the live view";
/// The note of the calibration on the same.
pub const CALIB_NEEDS_IP: &str = "Needs the updated InputPlumber (not installed)";

/// The calibration sliders: id, label, the ends in percent.
pub const ZONES: [(&str, &str, (f64, f64)); 6] = [
    ("zone-l-inner", "Dead zone", (0.0, 40.0)),
    ("zone-l-outer", "Outer limit", (60.0, 100.0)),
    ("zone-r-inner", "Dead zone", (0.0, 40.0)),
    ("zone-r-outer", "Outer limit", (60.0, 100.0)),
    ("zone-lt", "Starts at", (0.0, 30.0)),
    ("zone-rt", "Starts at", (0.0, 30.0)),
];

pub fn zone_get(z: &Deadzone, id: &str) -> Option<f32> {
    Some(match id {
        "zone-l-inner" => z.left_inner,
        "zone-l-outer" => z.left_outer,
        "zone-r-inner" => z.right_inner,
        "zone-r-outer" => z.right_outer,
        "zone-lt" => z.lt_min,
        "zone-rt" => z.rt_min,
        _ => return None,
    })
}

pub fn zone_set(z: &mut Deadzone, id: &str, v: f32) {
    match id {
        "zone-l-inner" => z.left_inner = v,
        "zone-l-outer" => z.left_outer = v,
        "zone-r-inner" => z.right_inner = v,
        "zone-r-outer" => z.right_outer = v,
        "zone-lt" => z.lt_min = v,
        "zone-rt" => z.rt_min = v,
        _ => {}
    }
}

/// The slider `id` one percent left (`d` < 0) or right, inside its ends and the gap between a stick's two
/// limits. `None`: unknown, or already at its end.
pub fn zone_step(z: Deadzone, id: &str, d: f64) -> Option<Deadzone> {
    let (_, _, (lo, hi)) = ZONES.iter().find(|r| r.0 == id)?;
    let cur = f64::from(zone_get(&z, id)?) * 100.0;
    let to = (cur.round() + if d < 0.0 { -1.0 } else { 1.0 }).clamp(*lo, *hi);
    let mut next = z;
    zone_set(&mut next, id, (to / 100.0) as f32);
    let next = next.clamped();
    // the stick's other limit is not moved by this one: a step that only the gap undid is no step
    (next != z.clamped()).then_some(next)
}

/// The Calibration page: a thumbstick to recalibrate (the wizard of `calib.rs`, Theme API 1.26 `Calibration`), the
/// zones set by hand (`zone_rows`) and the gyro.
pub fn calib_rows(env: &Env, p: &Pad) -> Vec<Spec> {
    let on = env.devnodes;
    let mut l = vec![];
    if !on {
        l.push(Spec::info("calib-needs", CALIB_NEEDS_IP, ""));
    }
    let away = env.sticks_away.get(&p.key).copied().unwrap_or_default();
    for (i, (id, label)) in [
        ("calib-left", "Left thumbstick"),
        ("calib-right", "Right thumbstick"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut help = calib_help(env.corrects).to_owned();
        if !on {
            help = CALIB_NEEDS_IP.into();
        } else if let Some(what) = away[i] {
            help = format!(
                "{help} This pad's usual layout makes this stick {what}, which has its own dead zone: the setting only counts in games whose layout keeps it a stick."
            );
        }
        l.push(
            Spec::button(id, label, "Recalibrate")
                .help(&help)
                .enabled(on),
        );
    }
    l.push(
        Spec::button("calib-zones", "Advanced settings", "Open")
            .help("The dead zones, outer limits and trigger start points, set by hand."),
    );
    l.push(Spec::button("calib-gyro", "Gyro settings", "Open"));
    l
}

/// What the thumbstick rows of the Calibration page do, with an InputPlumber that can correct a stick or without.
pub fn calib_help(corrects: bool) -> &'static str {
    if corrects {
        CALIB_HELP_CORRECTS
    } else {
        CALIB_HELP
    }
}

/// [`calib_help`] when the calibration corrects the stick itself.
pub const CALIB_HELP_CORRECTS: &str = "Tests the stick against a chart, then measures where it rests and how far it reaches on every side, and corrects its centre and range from that, for every game.";

/// [`calib_help`] when the calibration sets zones.
pub const CALIB_HELP: &str = "Tests the stick against a chart, then measures where it rests and how far it reaches, and sets its dead zone and outer limit from that.";

/// The Advanced settings page: the six zones as sliders, and Reset.
pub fn zone_rows(env: &Env, p: &Pad) -> Vec<Spec> {
    let on = env.devnodes;
    let z = env.zone(&p.key);
    let mut l = vec![];
    if !on {
        l.push(Spec::info("calib-needs", CALIB_NEEDS_IP, ""));
    }
    for (i, (id, label, ends)) in ZONES.iter().enumerate() {
        match i {
            0 => l.push(Spec::section("zones-left", "Left stick")),
            2 => l.push(Spec::section("zones-right", "Right stick")),
            4 => l.push(Spec::section("zones-triggers", "Triggers")),
            _ => {}
        }
        let v = zone_get(&z, id).unwrap_or(0.0);
        let mut s = Spec::slider(id, label, (f64::from(v) * 100.0).round(), *ends);
        s.enabled = on;
        if !on {
            s.help = CALIB_NEEDS_IP.into();
        } else if let Some(what) = env.sticks_away.get(&p.key).and_then(|a| *a.get(i / 2)?) {
            s.help = format!(
                "This pad's usual layout makes this stick {what}, which has its own dead zone: this setting only counts in games whose layout keeps it a stick."
            );
        }
        l.push(s);
    }
    let mut reset = Spec::button("calib-reset", "Reset to defaults", "Reset");
    if env.sticks.contains_key(&p.key) {
        reset.help =
            "Also takes away the correction of the sticks' centre and range that Recalibrate made."
                .into();
    }
    reset.enabled = on;
    l.push(reset);
    l
}

// ---------------------------------------------------------------------------------------------
// What a press, a switch or a choice does

/// What a press on a row does.
#[derive(Debug, Clone, PartialEq)]
pub enum Do {
    /// Open this page of the controller settings.
    Go(&'static str),
    /// Open the detail page of the pad with this key.
    Pad(String),
    /// Ask for the name of the pad (the text it has now).
    Name(String),
    /// Ping the pad at this path.
    Ping(String),
    /// Put the calibration of the pad back to the identity.
    ResetZones,
    /// Open the calibration wizard on this thumbstick (Theme API 1.26 `Calibration`).
    Calibrate(crate::calib::Stick),
    Nothing,
}

/// A press on row `id` of `page`.
pub fn press(page: &str, env: &Env, key: &str, id: &str) -> Do {
    match (page, id) {
        ("pads", "pads-adv") => Do::Go("pads-adv"),
        ("pads", i) => i
            .strip_prefix("pad-open:")
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|n| env.pads.get(n))
            .map_or(Do::Nothing, |p| Do::Pad(p.key.clone())),
        ("pads-adv", "pads-chords") if chords_on(&env.saved) => Do::Go("pads-chords"),
        ("pad-detail", "pad-test") => Do::Go("pad-test"),
        ("pad-detail", "pad-calib") => Do::Go("pad-calib"),
        ("pad-calib", "calib-left") if env.devnodes => Do::Calibrate(crate::calib::Stick::Left),
        ("pad-calib", "calib-right") if env.devnodes => Do::Calibrate(crate::calib::Stick::Right),
        ("pad-calib", "calib-zones") => Do::Go("pad-zones"),
        ("pad-zones", "calib-reset") if env.devnodes => Do::ResetZones,
        ("pad-calib", "calib-gyro") => Do::Go("controllers-gyro"),
        ("pad-detail", "pad-name") => env.pad(key).map_or(Do::Nothing, |p| {
            Do::Name(p.custom_name.clone().unwrap_or_default())
        }),
        ("pad-detail", "pad-ping") => env
            .pad(key)
            .filter(|p| p.rumble)
            .map_or(Do::Nothing, |p| Do::Ping(p.path.clone())),
        _ => Do::Nothing,
    }
}

/// A change of what the user chose, or a call on a pad.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Names a pad; empty gives its own name back.
    Name {
        key: String,
        name: String,
    },
    Rumble {
        key: String,
        path: String,
        on: bool,
    },
    Ping {
        path: String,
    },
    Nintendo {
        key: String,
        on: bool,
    },
    Glyphs {
        key: String,
        on: bool,
    },
    /// Minutes; 0 is never.
    Idle(u32),
    /// "off", "ds5" or "ds5-edge".
    Ps(String),
    Joycon(bool),
    ExitOff(bool),
    ChordsOn(bool),
    /// The fix for games that take a controller only from Steam. The host does it, [`apply`] does not.
    SteamFix(bool),
    /// A partner button token and an action token.
    Chord {
        button: String,
        action: String,
    },
}

/// A switch of row `id` turned `on`.
pub fn flag(page: &str, env: &Env, key: &str, id: &str, on: bool) -> Option<Change> {
    let pad = || env.pad(key);
    match (page, id) {
        ("pad-detail", "pad-rumble") => pad().filter(|p| p.rumble).map(|p| Change::Rumble {
            key: p.key.clone(),
            path: p.path.clone(),
            on,
        }),
        ("pad-detail", "pad-nintendo") => pad().map(|p| Change::Nintendo {
            key: p.key.clone(),
            on,
        }),
        ("pad-detail", "pad-glyphs") => pad().map(|p| Change::Glyphs {
            key: p.key.clone(),
            on,
        }),
        ("pads-adv", "pads-joycon") if env.joycon.installed => Some(Change::Joycon(on)),
        ("pads-adv", "pads-exit") => Some(Change::ExitOff(on)),
        ("pads-adv", "pads-steam-fix") => env.steam_fix.map(|_| Change::SteamFix(on)),
        ("pads-adv", "pads-chords-on") => Some(Change::ChordsOn(on)),
        _ => None,
    }
}

/// Choice `i` of row `id`.
pub fn choose(page: &str, env: &Env, id: &str, i: usize) -> Option<Change> {
    match (page, id) {
        ("pads-adv", "pads-idle") if env.devnodes => IDLE_CHOICES.get(i).map(|m| Change::Idle(*m)),
        ("pads-adv", "pads-ps") if env.ip => {
            ps_choices(env).get(i).map(|c| Change::Ps(c.0.clone()))
        }
        ("pads-chords", c) if chords_on(&env.saved) => {
            let button = c.strip_prefix("chord:")?;
            ChordButton::from_token(button)?;
            ChordAction::ALL.get(i).map(|a| Change::Chord {
                button: button.to_owned(),
                action: a.token().to_owned(),
            })
        }
        _ => None,
    }
}

/// Puts `c` into controllers.json's values.
pub fn saved_change(s: &mut Saved, c: &Change) {
    match c {
        Change::Name { key, name } => {
            s.pad_mut(key).name = Some(name.trim().to_owned()).filter(|n| !n.is_empty());
        }
        Change::Rumble { key, on, .. } => s.pad_mut(key).rumble_off = !on,
        Change::Glyphs { key, on } => s.pad_mut(key).universal_glyphs = *on,
        Change::Idle(m) => s.idle_minutes = Some(*m).filter(|m| *m != IDLE_DEFAULT),
        Change::Ps(m) => s.ps_global = Some(m.clone()),
        Change::Joycon(on) => s.joycon_combine = *on,
        Change::ExitOff(on) => s.off_on_exit = *on,
        Change::ChordsOn(on) => s.chords_enabled = Some(*on).filter(|on| !on),
        Change::Chord { button, action } => set_chord(&mut s.chords, button, action),
        Change::Ping { .. } | Change::Nintendo { .. } | Change::SteamFix(_) => {}
    }
    s.tidy();
}

/// Sets what a partner does; what the defaults already say is not kept.
pub fn set_chord(pairs: &mut Vec<(String, String)>, button: &str, action: &str) {
    pairs.retain(|(b, _)| b != button);
    let (Some(b), Some(a)) = (
        ChordButton::from_token(button),
        ChordAction::from_token(action),
    ) else {
        return;
    };
    if guide_chord::action_for(&guide_chord::default_table(), b) != a {
        pairs.push((button.to_owned(), action.to_owned()));
    }
}

/// What the page shows once `c` is done, before the worker has done it.
pub fn preview(env: &mut Env, c: &Change) {
    saved_change(&mut env.saved, c);
    match c {
        Change::Name { key, name } => {
            for p in env.pads.iter_mut().filter(|p| p.key == *key) {
                p.custom_name = Some(name.trim().to_owned()).filter(|n| !n.is_empty());
            }
        }
        Change::Nintendo { key, on } => {
            env.nintendo.insert(key.clone(), *on);
        }
        Change::SteamFix(on) => env.steam_fix = Some(*on),
        _ => {}
    }
}

/// Where the choices are written; None writes none (a demo).
#[derive(Debug, Clone)]
pub struct Files {
    pub saved: PathBuf,
    pub layouts: PathBuf,
}

impl Files {
    /// The real files.
    pub fn real() -> Option<Files> {
        Some(Files {
            saved: Saved::default_path()?,
            layouts: Layouts::default_path()?,
        })
    }
}

/// Does `c`: calls on the pad, and the writes. Blocking.
pub fn apply(p: &dyn Plumber, f: Option<&Files>, c: &Change) -> Result<(), String> {
    let save = |c: &Change| -> Result<(), String> {
        match f {
            Some(f) => Saved::update_at(&f.saved, |s| saved_change(s, c))
                .map_err(|e| format!("Not saved: {e}")),
            None => Ok(()),
        }
    };
    match c {
        Change::Ping { path } => p.identify(path),
        Change::SteamFix(_) => Ok(()),
        // these two save themselves
        Change::Name { key, name } => p.rename(key, name),
        Change::Ps(mode) => p.set_ps_support(mode),
        Change::Rumble { path, on, .. } => {
            p.set_rumble(path, *on)?;
            save(c)
        }
        Change::Nintendo { key, on } => match f {
            Some(f) => Layouts::save_locked_at(&f.layouts, |l| {
                let mut o = l.global.pad_opts.get(key).cloned().unwrap_or_default();
                o.nintendo = *on;
                l.global.set_opts(key, o);
            })
            .map_err(|e| format!("Not saved: {e}")),
            None => Ok(()),
        },
        _ => save(c),
    }
}

/// Writes the calibration of the pad `key` to `layouts.json`, its zones and the corrections of its sticks (an identity
/// removes them), under the lock the overlay takes.
pub fn save_cal(path: &std::path::Path, key: &str, c: &PadCal) -> Result<(), String> {
    Layouts::save_locked_at(path, |l| {
        let mut o = l.global.pad_opts.get(key).cloned().unwrap_or_default();
        put_cal(&mut o, c);
        l.global.set_opts(key, o);
    })
    .map_err(|e| format!("Not saved: {e}"))
}

fn put_cal(o: &mut PadOpts, c: &PadCal) {
    o.deadzone = (!c.zones.is_identity()).then_some(c.zones);
    o.sticks = (!c.sticks.is_identity()).then_some(c.sticks);
}

/// Marks that a stick calibration of `key` measures the raw stick, with the pad's calibration from before (`Some`), or
/// clears the mark (`None`): Foyer puts it back at its next start when it stopped before the calibration ended
/// (`restore_calibrating`).
pub fn save_calibrating(
    path: &std::path::Path,
    key: &str,
    before: Option<PadCal>,
) -> Result<(), String> {
    Layouts::save_locked_at(path, |l| {
        let mut o = l.global.pad_opts.get(key).cloned().unwrap_or_default();
        o.calibrating = before.map(|c| c.zones);
        o.calibrating_sticks = before.map(|c| c.sticks);
        l.global.set_opts(key, o);
    })
    .map_err(|e| format!("Not saved: {e}"))
}

/// Puts back the zones and the corrections of every pad whose calibration was left measuring (Foyer stopped during it) and clears the
/// marks; answers how many pads. Nothing is written when there is none.
pub fn restore_calibrating(path: &std::path::Path) -> Result<usize, String> {
    if !path.is_file()
        || Layouts::load_from(path)
            .global
            .pad_opts
            .values()
            .all(|o| o.calibrating.is_none())
    {
        return Ok(0);
    }
    Layouts::save_locked_at(path, |l| {
        let keys: Vec<String> = l
            .global
            .pad_opts
            .iter()
            .filter(|(_, o)| o.calibrating.is_some())
            .map(|(k, _)| k.clone())
            .collect();
        for k in &keys {
            let mut o = l.global.pad_opts.get(k).cloned().unwrap_or_default();
            let before = PadCal {
                zones: o.calibrating.take().unwrap_or_default(),
                sticks: o.calibrating_sticks.take().unwrap_or_default(),
            };
            put_cal(&mut o, &before);
            l.global.set_opts(k, o);
        }
        keys.len()
    })
    .map_err(|e| format!("Not restored: {e}"))
}

// ---------------------------------------------------------------------------------------------
// What the prompts look like

/// `Input.pad-family`: the look of the pad that came last, else of the first pad with a choice of its
/// own (the Nintendo layout, universal glyphs), else `fallback`. `last` is a path or a key.
pub fn family_for(
    pads: &[Pad],
    lay: &Layouts,
    saved: &Saved,
    last: Option<&str>,
    fallback: &str,
) -> String {
    let choice = |p: &Pad| {
        lay.global.opts_for(&p.key).is_some()
            || saved.pad(&p.key).is_some_and(|x| x.universal_glyphs)
    };
    match inputplumber::family_pad(pads, last, choice) {
        Some(p) => prompt_family(p, lay.global.opts_for(&p.key), saved.pad(&p.key)).to_owned(),
        None => fallback.to_owned(),
    }
}

/// What the family is made from.
#[derive(Default)]
pub struct Family {
    pub pads: Vec<Pad>,
    pub lay: Layouts,
    pub saved: Saved,
    /// the path or key of the pad that produced input last (not known to the console yet)
    pub last: Option<String>,
}

/// What the host keeps for these pages.
#[derive(Default)]
pub struct Host {
    pub key: RefCell<String>,
    pub env: RefCell<Option<Env>>,
    pub env_at: Cell<Option<Instant>>,
    pub reading: Cell<bool>,
    pub family: RefCell<Family>,
    pub ps: Cell<bool>,
    /// counts every edit made here: a read that began before an edit must not replace it
    pub epoch: Cell<u64>,
    /// a refresh was asked for while a read ran: read again when it is done
    pub again: Cell<bool>,
    /// counts the looks at the family: only the newest one is shown
    pub fam_gen: Cell<u64>,
    /// the inbox of the one thread that does the changes, in order (made at the first change)
    pub changes: RefCell<Option<(mpsc::Sender<Change>, Arc<AtomicUsize>)>>,
    /// the row the cursor stood on in the pages that were left for a page on top of them
    pub mem: RefCell<RowMemory>,
    /// what the window is told with the next form: the page key and the row to start on
    pub meta: RefCell<(String, i64)>,
    /// the ids of the rows of the page that is shown, and the row the cursor stands on (1.26: the Calibration page
    /// marks the stick of that row on the pad)
    pub row_ids: RefCell<Vec<String>>,
    pub cursor: Cell<usize>,
}

/// The rows the cursor stood on when a page of these opened another on top of it, deepest last, so that
/// B puts the cursor back on the row that was opened.
#[derive(Debug, Default)]
pub struct RowMemory {
    /// (page, row id)
    pub stack: Vec<(String, String)>,
    /// the row id to stand on in the page that came back
    pub restore: Option<String>,
}

impl RowMemory {
    /// `row` of `page` was pressed: another page opens on top.
    pub fn left(&mut self, page: &str, row: &str) {
        self.stack.push((page.to_owned(), row.to_owned()));
    }
    /// A page opens (forwards): nothing is to be put back.
    pub fn opened(&mut self) {
        self.restore = None;
    }
    /// `page` came back: its row is the one to stand on, and what was left above it is forgotten.
    pub fn back_to(&mut self, page: &str) {
        self.restore = None;
        while let Some((p, row)) = self.stack.pop() {
            if p == page {
                self.restore = Some(row);
                break;
            }
        }
    }
    /// The pages were left for good.
    pub fn clear(&mut self) {
        self.stack.clear();
        self.restore = None;
    }
    pub fn restore(&self) -> Option<&str> {
        self.restore.as_deref()
    }
}

/// The row a page opens on: the one that was opened from when the page comes back, else the first row that
/// can be used (not a heading, a note or a greyed row), else the first that is not a heading.
/// `rows` are (id, kind, enabled).
pub fn start_row(rows: &[(String, String, bool)], restore: Option<&str>) -> usize {
    restore
        .and_then(|r| rows.iter().position(|x| x.0 == r))
        .or_else(|| {
            rows.iter()
                .position(|(_, k, on)| *on && k != "section" && k != "info")
        })
        .or_else(|| rows.iter().position(|(_, k, _)| k != "section"))
        .unwrap_or(0)
}

/// The key of a page of these: it changes with the page and with the pad the page is about, and while the
/// first look is awaited. The window puts the cursor on the start row when it changes.
pub fn page_key(page: &str, pad: &str, waiting: bool) -> String {
    let k = match page {
        "pad-detail" | "pad-test" | "pad-calib" | "pad-zones" => format!("{page}:{pad}"),
        _ => page.to_owned(),
    };
    if waiting { format!("{k}:wait") } else { k }
}

impl Host {
    /// The pad the detail pages are about, with the look of its prompts.
    pub fn open_pad(&self) -> Option<(Pad, String)> {
        let key = self.key.borrow();
        let env = self.env.borrow();
        let e = env.as_ref()?;
        let p = e.pad(&key)?;
        Some((p.clone(), e.family(p)))
    }

    /// The calibration of the pad the detail pages are about (the identity when it has none).
    pub fn open_zone(&self) -> Deadzone {
        let key = self.key.borrow();
        self.env
            .borrow()
            .as_ref()
            .map(|e| e.zone(&key))
            .unwrap_or_default()
    }

    /// The chord table and whether the chords are on.
    pub fn chords_view(&self) -> (guide_chord::ChordTable, bool) {
        let f = self.family.borrow();
        (
            guide_chord::table_from_pairs(&f.saved.chords),
            chords_on(&f.saved),
        )
    }

    /// The pad that gave input last, when it is known and still there.
    pub fn last_pad(&self) -> Option<Pad> {
        let f = self.family.borrow();
        let k = f.last.as_ref()?;
        let mut pads = f.pads.iter().filter(|p| !p.empty);
        pads.find(|p| &p.path == k || &p.key == k).cloned()
    }

    /// Remember the pad that gave input last (a path or a key).
    pub fn set_last(&self, k: Option<String>) {
        self.family.borrow_mut().last = k;
    }

    /// The `Input.pad-family` now.
    pub fn family(&self, fallback: &str) -> String {
        let f = self.family.borrow();
        family_for(&f.pads, &f.lay, &f.saved, f.last.as_deref(), fallback)
    }
}

/// The plumber a worker uses: the stand-in in a demo.
pub fn plumber(demo: bool) -> Box<dyn Plumber> {
    if demo {
        // the demo stands for the updated InputPlumber: the zones and the calibration can be tried (nothing is saved)
        let f = Fake::new(Fake::demo());
        f.set_devnodes(true);
        // (and what a stock one looks like, when asked: `live/layout/model.rs` reads the same word)
        if std::env::var_os("LCO_NXE_STOCK_IP").is_none() {
            f.set_features(lco_desktop::layout_profile::LcoFeatures::ALL);
            f.set_changes_types(true);
        }
        Box::new(f)
    } else {
        inputplumber::select()
    }
}

#[cfg(test)]
#[path = "pads_tests.rs"]
mod tests;
