//! The PresentMon page of the launch options: the layer's variables as rows. Each row writes through `var_put` and
//! `var_back`, so Save (a game) and the autosave (the global ones) work as for any variable. SPDX-License-Identifier: GPL-3.0-only

use super::*;

pub const LAYER: &str = "PRESENTMON_LAYER";
pub const CAP: &str = "PRESENTMON_FPS_CAP";
pub const PLACE: &str = "PRESENTMON_CAP_PLACEMENT";
pub const REFLEX: &str = "PRESENTMON_CAP_REFLEX";
pub const GAP: &str = "PRESENTMON_CAP_COMPOSITOR_GAP_US";
pub const FG: &str = "PRESENTMON_CAP_FG";
pub const FG_LAYER: &str = "PRESENTMON_CAP_FG_LAYOUT";
pub const OVERLAY: &str = "PRESENTMON_OVERLAY";
pub const CORNER: &str = "PRESENTMON_OVERLAY_POSITION";
pub const SCALE: &str = "PRESENTMON_OVERLAY_SCALE";
pub const RECORD: &str = "LCO_PRESENTMON_RECORD";
/// every variable of the page
pub const PM_VARS: [&str; 11] = [
    LAYER, CAP, PLACE, REFLEX, GAP, FG, FG_LAYER, OVERLAY, CORNER, SCALE, RECORD,
];
/// what left and right step through for a fixed frame limit
pub const PRESETS: [u32; 22] = [
    30, 40, 45, 48, 50, 60, 72, 75, 90, 100, 117, 120, 138, 141, 144, 157, 165, 175, 200, 237, 240,
    360,
];
pub const GAP_MAX: u32 = 3000;
pub const GAP_STEP: u32 = 100;
pub const SCALE_MIN: f64 = 0.5;
pub const SCALE_MAX: f64 = 3.0;
/// the sync methods: value of the variable (empty: the default) and label
pub const SYNCS: [(&str, &str); 4] = [
    ("", "Async (lowest latency)"),
    ("back", "Back edge (on a clock)"),
    ("front", "Front edge (most even frame times)"),
    ("predictive", "Predictive (even, less latency)"),
];
/// Frame generation: the index is the multiplier (0: the layer counts it itself, 1: none), as in the layer's cap control
pub const FGS: [(&str, &str); 7] = [
    ("", "Auto (from Reflex)"),
    ("off", "Off"),
    ("2", "2\u{d7}"),
    ("3", "3\u{d7}"),
    ("4", "4\u{d7}"),
    ("5", "5\u{d7}"),
    ("6", "6\u{d7}"),
];
/// where the frame generator runs, seen from the layer (the layer's above, below-sync, below-async)
pub const FG_LAYERS: [(&str, &str); 4] = [
    ("", "Auto"),
    ("above", "After PresentMon"),
    ("below-sync", "Before, on the game's thread"),
    ("below-async", "Before, on its own thread"),
];
pub const CORNERS: [(&str, &str); 4] = [
    ("", "Top left"),
    ("top-right", "Top right"),
    ("bottom-left", "Bottom left"),
    ("bottom-right", "Bottom right"),
];
pub const CAPS: [&str; 3] = [
    "Off",
    "Fixed frame rate",
    "Auto (just under the VRR maximum)",
];

/// The limit a fixed rate starts at: just under the refresh rate, floor(r - r*r/3600) (138 for 144 Hz); 141 when the refresh rate is not known.
pub fn default_fps(refresh: Option<f64>) -> u32 {
    match refresh {
        Some(r) if r >= 20.0 => (r - r * r / 3600.0).floor().max(1.0) as u32,
        _ => 141,
    }
}

/// The refresh rate of the screen the game will run on. No screen-info accessor is reachable from the launch page
/// (lco-media's VRR readout only exists for a running game), so it is not known: `default_fps` then gives 141.
pub fn refresh_hz() -> Option<f64> {
    None
}
thread_local! {
    /// the last fixed limit the page showed or wrote, for when a row is stepped or chosen while Off or Auto
    static LAST_FPS: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
}
pub fn remember(n: u32) {
    LAST_FPS.with(|c| c.set(Some(n)));
}
/// The number a fixed limit starts at: the one the row has, else the last one it had, else just under the refresh rate.
pub fn start_fps(l: &[Var]) -> u32 {
    fps(l)
        .or_else(|| LAST_FPS.with(|c| c.get()))
        .unwrap_or_else(|| default_fps(refresh_hz()))
}

pub fn inherited<'a>(l: &'a [Var], name: &str) -> Option<&'a str> {
    l.iter()
        .find(|v| v.name == name)
        .and_then(|v| v.inherited.as_deref())
        .filter(|t| !t.is_empty())
}
/// Back to the layer's own default. When a level above sets the variable, the default has to be written out (a
/// value that is empty would write nothing over it); else the variable simply goes.
pub fn put_default(l: &mut Vec<Var>, name: &str, neutral: &str) {
    let v = inherited(l, name).map(|_| neutral);
    var_put(l, name, v);
}
pub fn put(l: &mut Vec<Var>, name: &str, value: &str) {
    var_put(l, name, Some(value));
}
/// The layer's own spelling of "off" for a switch: "0" or "off", exactly (strcmp, so no case, no spaces).
pub fn off_text(t: Option<&str>) -> bool {
    matches!(t, Some("0" | "off"))
}
/// The overlay's switch also takes "OFF" (initialOverlayControl). Not set it is off as well, unlike the other switches.
pub fn overlay_off_text(t: Option<&str>) -> bool {
    off_text(t) || t == Some("OFF")
}

pub fn on(l: &[Var]) -> bool {
    var_on(l, LAYER).is_some_and(|t| t.trim() == "1")
}
pub fn on_set(l: &mut Vec<Var>, on: bool) {
    match on {
        true => put(l, LAYER, "1"),
        false => put_default(l, LAYER, "0"),
    }
}
/// 0 off, 1 fixed, 2 auto. As `parseCapValue` reads it: "auto" exactly, else a number from 1 to 10000; anything else is no cap.
pub fn cap(l: &[Var]) -> usize {
    match var_on(l, CAP) {
        Some("auto") => 2,
        Some(t) if fps_of(t).is_some() => 1,
        _ => 0,
    }
}
/// A frame limit as the layer reads it: a whole text that is a number from 1 to 10000 (fractions allowed, shown rounded;
/// strtod skips leading spaces, nothing may follow).
pub fn fps_of(t: &str) -> Option<u32> {
    let x: f64 = t.trim_start().parse().ok()?;
    (x.is_finite() && (1.0..=10000.0).contains(&x)).then(|| x.round() as u32)
}
pub fn fps(l: &[Var]) -> Option<u32> {
    var_on(l, CAP).and_then(fps_of)
}
pub fn cap_set(l: &mut Vec<Var>, i: usize, fixed: u32) {
    match i {
        1 => {
            let n = fps(l).unwrap_or(fixed);
            remember(n);
            put(l, CAP, &n.to_string());
        }
        2 => put(l, CAP, "auto"),
        _ => put_default(l, CAP, "off"),
    }
}
pub fn fps_set(l: &mut Vec<Var>, n: u32) {
    let n = n.clamp(1, 10000);
    remember(n);
    put(l, CAP, &n.to_string());
}
/// The next preset above or below, the ends staying.
pub fn fps_step(now: u32, d: f64) -> u32 {
    match d > 0.0 {
        true => PRESETS
            .iter()
            .copied()
            .find(|p| *p > now)
            .unwrap_or(now.max(PRESETS[21])),
        false => PRESETS
            .iter()
            .rev()
            .copied()
            .find(|p| *p < now)
            .unwrap_or(now.min(PRESETS[0])),
    }
}
pub fn sync(l: &[Var]) -> usize {
    // strcasecmp, no trimming; "async", "late" and anything unknown are the default
    let t = var_on(l, PLACE).map(|t| t.to_ascii_lowercase());
    match t.as_deref() {
        Some("back") => 1,
        Some("front" | "early") => 2,
        Some("predictive") => 3,
        _ => 0,
    }
}
pub fn sync_set(l: &mut Vec<Var>, i: usize) {
    match SYNCS.get(i).map(|x| x.0).filter(|t| !t.is_empty()) {
        Some(t) => put(l, PLACE, t),
        None => put_default(l, PLACE, "async"),
    }
}
pub fn reflex(l: &[Var]) -> bool {
    !off_text(var_on(l, REFLEX))
}
pub fn reflex_set(l: &mut Vec<Var>, on: bool) {
    match on {
        true => put_default(l, REFLEX, "1"),
        false => put(l, REFLEX, "0"),
    }
}
pub fn gap(l: &[Var]) -> Option<u32> {
    var_on(l, GAP)
        .and_then(|t| t.trim().parse::<u32>().ok())
        .filter(|n| *n > 0)
        .map(|n| n.min(GAP_MAX))
}
/// `None` and 0 are the same to the layer: the default
pub fn gap_set(l: &mut Vec<Var>, n: Option<u32>) {
    match n.filter(|n| *n > 0) {
        Some(n) => put(l, GAP, &n.min(GAP_MAX).to_string()),
        None => put_default(l, GAP, "0"),
    }
}
pub fn gap_step(now: Option<u32>, d: f64) -> Option<u32> {
    let at = now.unwrap_or(0);
    match d > 0.0 {
        true => Some((at / GAP_STEP * GAP_STEP + GAP_STEP).min(GAP_MAX)),
        false => match at.div_ceil(GAP_STEP) {
            0 | 1 => None,
            k => Some((k - 1) * GAP_STEP),
        },
    }
}
/// 0 automatic, 1 off, 2 to 6 the multiplier. As `parseFgMultiplier` reads it: "auto" and "off" in any case
/// (strcasecmp), or one digit from 1 to 6 with an x after it or not ("2", "2x"); no trimming. Anything else is not
/// known to the layer, which then counts by itself.
pub fn fg(l: &[Var]) -> usize {
    let Some(t) = var_on(l, FG) else { return 0 };
    if t.eq_ignore_ascii_case("off") {
        return 1;
    }
    match t.as_bytes() {
        [d @ b'1'..=b'6'] | [d @ b'1'..=b'6', b'x' | b'X'] => (d - b'0') as usize,
        _ => 0,
    }
}
pub fn fg_set(l: &mut Vec<Var>, i: usize) {
    match FGS.get(i).map(|x| x.0).filter(|t| !t.is_empty()) {
        Some(t) => put(l, FG, t),
        None => put_default(l, FG, "auto"),
    }
}
/// Index in `FG_LAYERS`. As `parseFgLayout` reads it: strcasecmp, no trimming; "auto" and anything unknown are automatic.
pub fn fg_layer(l: &[Var]) -> usize {
    let t = var_on(l, FG_LAYER).map(|t| t.to_ascii_lowercase());
    FG_LAYERS
        .iter()
        .skip(1)
        .position(|x| Some(x.0) == t.as_deref())
        .map_or(0, |i| i + 1)
}
pub fn fg_layer_set(l: &mut Vec<Var>, i: usize) {
    match FG_LAYERS.get(i).map(|x| x.0).filter(|t| !t.is_empty()) {
        Some(t) => put(l, FG_LAYER, t),
        None => put_default(l, FG_LAYER, "auto"),
    }
}
/// The overlay is drawn from the start of the game. Without the variable the layer starts with it hidden (since the layer of
/// 2026-12-29); the guide shows and hides it while the game runs either way.
pub fn overlay(l: &[Var]) -> bool {
    let t = var_on(l, OVERLAY);
    t.is_some() && !overlay_off_text(t)
}
pub fn overlay_set(l: &mut Vec<Var>, on: bool) {
    match on {
        true => put(l, OVERLAY, "1"),
        false => put_default(l, OVERLAY, "0"),
    }
}
pub fn corner(l: &[Var]) -> usize {
    // strcmp: the exact spelling
    let t = var_on(l, CORNER);
    CORNERS
        .iter()
        .skip(1)
        .position(|c| Some(c.0) == t)
        .map_or(0, |i| i + 1)
}
pub fn corner_set(l: &mut Vec<Var>, i: usize) {
    match CORNERS.get(i).map(|x| x.0).filter(|t| !t.is_empty()) {
        Some(t) => put(l, CORNER, t),
        None => put_default(l, CORNER, "top-left"),
    }
}
pub fn scale(l: &[Var]) -> Option<f64> {
    var_on(l, SCALE)
        .and_then(|t| t.trim().parse::<f64>().ok())
        .filter(|x| *x > 0.0 && *x < 64.0)
}
pub fn scale_set(l: &mut Vec<Var>, x: Option<f64>) {
    match x {
        Some(x) => put(l, SCALE, &format!("{x}")),
        None => put_default(l, SCALE, "0"),
    }
}
/// Quarter by quarter between 0.5 and 3; below 0.5 is Automatic, and Automatic steps up to 1.
pub fn scale_step(now: Option<f64>, d: f64) -> Option<f64> {
    let Some(x) = now else {
        return (d > 0.0).then_some(1.0);
    };
    match d > 0.0 {
        true => Some((((x * 4.0).floor() + 1.0) / 4.0).clamp(SCALE_MIN, SCALE_MAX)),
        false => {
            let y = ((x * 4.0).ceil() - 1.0) / 4.0;
            (y >= SCALE_MIN).then_some(y)
        }
    }
}
pub fn record(l: &[Var]) -> bool {
    // the recording is only off for "0" (as `wanted()` reads it)
    var_on(l, RECORD).is_none_or(|t| t.trim() != "0")
}
pub fn record_set(l: &mut Vec<Var>, on: bool) {
    match on {
        true => put_default(l, RECORD, "1"),
        false => put(l, RECORD, "0"),
    }
}
/// The variables of a row, for "back to what it was".
pub fn vars_of(id: &str) -> &'static [&'static str] {
    match id {
        "pm-on" => &[LAYER],
        "pm-cap" | "pm-fps" => &[CAP],
        "pm-sync" => &[PLACE],
        "pm-reflex" => &[REFLEX],
        "pm-gap" => &[GAP],
        "pm-fg" => &[FG],
        "pm-fg-layer" => &[FG_LAYER],
        "pm-overlay" => &[OVERLAY],
        "pm-corner" => &[CORNER],
        "pm-scale" => &[SCALE],
        "pm-record" => &[RECORD],
        _ => &[],
    }
}
/// A typed limit or gap: the number, or why not.
pub fn typed_number(id: &str, t: &str) -> Result<u32, String> {
    let (lo, hi) = match id {
        "pm-fps" => (1, 10000),
        _ => (0, GAP_MAX),
    };
    let n: u32 = t
        .trim()
        .parse()
        .map_err(|_| "Enter a whole number.".to_string())?;
    match (lo..=hi).contains(&n) {
        true => Ok(n),
        false => Err(format!("Enter a number from {lo} to {hi}.")),
    }
}
pub fn scale_text(x: Option<f64>) -> String {
    match x {
        Some(x) => format!("\u{d7}{x}"),
        None => "Automatic".into(),
    }
}

/// The ids of the rows the page shows for a state (the rows themselves are made in `launch_presentmon`).
pub fn row_ids(installed: bool, l: &[Var]) -> Vec<&'static str> {
    let mut v = vec![if installed { "pm-on" } else { "pm-missing" }];
    if installed && on(l) {
        v.extend(["pm-s-cap", "pm-cap"]);
        let c = cap(l);
        if c == 1 {
            v.push("pm-fps");
        }
        if c != 0 {
            v.extend(["pm-sync", "pm-reflex", "pm-gap", "pm-fg"]);
            // with frame generation switched off the layer does not read where the generator runs
            if fg(l) != 1 {
                v.push("pm-fg-layer");
            }
            v.push("pm-dxvk");
        }
        v.extend([
            "pm-s-overlay",
            "pm-overlay",
            "pm-corner",
            "pm-scale",
            "pm-s-record",
            "pm-record",
        ]);
    }
    v
}

#[cfg(test)]
#[path = "pm_tests.rs"]
mod tests;
