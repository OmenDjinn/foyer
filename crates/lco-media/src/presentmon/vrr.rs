//! The VRR readout of a capture: a port of presentmon-linux' `metrics/src/vrr.cpp` (`analyzeVrr`) and of
//! `vrrDetailText` (`gui/backend/format.cpp`). Pure std. A recording does not say whether VRR was on, so
//! the capture path judges the pacing as if it were, over every frame.
//!
//! The whole model is ported (driver state, panel re-scan model, live options) although a capture only
//! uses the defaults: no refresh rate known, no VRR floor, no driver state, every frame judged.
//! SPDX-License-Identifier: GPL-3.0-only

use super::texts::fixed;

#[derive(Debug, Clone, Copy, Default)]
pub struct VrrFrame {
    /// The game's frame interval (MsBetweenPresents); <= 0 or NaN = unknown.
    pub present_ms: f32,
    /// Time since the previous screen update; <= 0 or NaN = not displayed.
    pub display_ms: f32,
    /// Presented in a mode that may tear (IMMEDIATE): during a scan-out it starts no refresh.
    pub tears: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DriverVrr {
    #[default]
    Unknown,
    On,
    Off,
}

/// What the source does when no new frame arrives within 1 / vrrMinHz (the panel cannot wait longer).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VrrFloor {
    #[default]
    Unknown,
    Rescan,
}

/// About the output the game is on.
#[derive(Debug, Clone, Copy, Default)]
pub struct VrrContext {
    /// Its current mode refresh (the VRR maximum); 0 = unknown.
    pub refresh_hz: f64,
    /// The panel's lowest VRR rate; 0 = unknown.
    pub vrr_min_hz: f64,
    pub driver: DriverVrr,
    pub floor: VrrFloor,
}

#[derive(Debug, Clone, Copy)]
pub struct VrrOptions {
    /// Judge the last recent_ms of screen time (at least 30 frames); 0 = every frame (a capture).
    pub recent_ms: f64,
    /// `hz` = the rate over the last now_ms of screen time.
    pub now_ms: f64,
    /// Live readouts only: how long ago the newest frame reached the screen. 0 = not live.
    pub since_last_ms: f64,
}

impl Default for VrrOptions {
    fn default() -> Self {
        VrrOptions {
            recent_ms: 0.0,
            now_ms: 250.0,
            since_last_ms: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VrrState {
    /// Fewer than 30 displayed frames.
    #[default]
    NoData,
    Unknown,
    Off,
    Idle,
    Active,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VrrStability {
    #[default]
    None,
    Fixed,
    Stable,
    Varying,
    AtMax,
    Jittery,
    Stutter,
    BelowRange,
    Unstable,
    NoFrames,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VrrCause {
    #[default]
    None,
    Display,
    Game,
    Floor,
}

#[derive(Debug, Clone, Copy)]
pub struct VrrReadout {
    pub state: VrrState,
    pub stability: VrrStability,
    pub cause: VrrCause,
    pub hz: f64,
    pub swing_hz: f64,
    pub low_hz: f64,
    pub high_hz: f64,
    pub median_hz: f64,
    pub mean_hz: f64,
    pub drift_pct: f64,
    pub frames: usize,
    pub judged_frames: usize,
    pub judged_seconds: f64,
    pub uneven_pct: f64,
    pub uneven_display_pct: f64,
    pub stutters: usize,
    pub lfc_crossings: f64,
    pub below_range_pct: f64,
    pub rescans: f64,
    pub on_grid_pct: f64,
    pub refresh_hz: f64,
}

impl Default for VrrReadout {
    fn default() -> Self {
        let na = f64::NAN;
        VrrReadout {
            state: VrrState::NoData,
            stability: VrrStability::None,
            cause: VrrCause::None,
            hz: na,
            swing_hz: na,
            low_hz: na,
            high_hz: na,
            median_hz: na,
            mean_hz: na,
            drift_pct: na,
            frames: 0,
            judged_frames: 0,
            judged_seconds: 0.0,
            uneven_pct: na,
            uneven_display_pct: na,
            stutters: 0,
            lfc_crossings: na,
            below_range_pct: na,
            rescans: na,
            on_grid_pct: na,
            refresh_hz: na,
        }
    }
}

const MIN_FRAMES: usize = 30;
const STALE_MS: f64 = 750.0;
const STALE_INTERVALS: f64 = 4.0;

/// Common refresh rates, tried when the output's is unknown. Lowest first: a 120 Hz grid is also a
/// 240 and a 480 Hz grid, and the lowest rate that explains the snap is the real one.
const COMMON_HZ: [f64; 26] = [
    48.0, 50.0, 59.94, 60.0, 72.0, 75.0, 85.0, 90.0, 100.0, 119.88, 120.0, 144.0, 155.0, 160.0,
    165.0, 170.0, 175.0, 180.0, 200.0, 240.0, 280.0, 300.0, 360.0, 390.0, 480.0, 500.0,
];
const UNEVEN_FLOOR_MS: f64 = 2.0; // a jump smaller than this is never "uneven"
const UNEVEN_SHARE: f64 = 0.25; // ... nor one under 25 % of the median interval
const STUTTER_FACTOR: f64 = 2.5; // on screen this many medians: a stutter
const UNSTABLE_PCT: f64 = 15.0;
const JITTERY_PCT: f64 = 5.0;
const BELOW_RANGE_PCT: f64 = 15.0;
const INSIDE_RANGE: f64 = 0.75;
const EVENTS_PER_SECOND: f64 = 0.5;
const VARYING_PCT: f64 = 15.0;
const SCAN_SHARE: f64 = 0.9;
const MAX_RESCAN_RATES: usize = 512;

fn usable(v: f32) -> bool {
    v > 0.0 && v.is_finite()
}

/// The element at index len / 2 of the sorted values (the upper median), NaN for none.
fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v[v.len() / 2]
}

/// q-quantile (0..1) of a sorted vector, nearest rank.
fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let i = (q * (sorted.len() - 1) as f64).round() as usize;
    sorted[i.min(sorted.len() - 1)]
}

/// Share (0-1) of the values that sit on a multiple of period_ms.
fn on_grid_share(values: &[f64], period_ms: f64) -> f64 {
    if values.is_empty() || !(period_ms > 0.0) {
        return 0.0;
    }
    let mut on = 0usize;
    for &x in values {
        let k = (x / period_ms).round();
        if k >= 1.0 && (x - k * period_ms).abs() < 0.12 {
            on += 1;
        }
    }
    on as f64 / values.len() as f64
}

/// Fixed refresh shows as screen updates snapping to the refresh grid while the game's own intervals
/// do not (under VRR, or with tearing, the screen follows the game).
fn snaps(display: &[f64], present: &[f64], period_ms: f64) -> bool {
    on_grid_share(display, period_ms) >= 0.8 && on_grid_share(present, period_ms) < 0.5
}

#[derive(Clone, Copy, Default)]
struct Refreshes {
    /// refreshes without a new frame before this frame came
    rescans: u32,
    /// the frame started a refresh (false: it tore into the running one)
    own: bool,
    /// ... this long after the previous refresh started
    own_ms: f64,
}

pub fn analyze_vrr(frames: &[VrrFrame], context: &VrrContext, options: &VrrOptions) -> VrrReadout {
    let mut out = VrrReadout::default();
    // Displayed frames only; the game's interval may be unknown on a few.
    let shown: Vec<VrrFrame> = frames
        .iter()
        .copied()
        .filter(|f| usable(f.display_ms))
        .collect();
    out.frames = shown.len();
    if shown.len() < MIN_FRAMES {
        return out;
    }

    // --- State, from every frame given ---
    let d: Vec<f64> = shown.iter().map(|f| f64::from(f.display_ms)).collect();
    // the game's intervals of the displayed frames that have one
    let p: Vec<f64> = shown
        .iter()
        .filter(|f| usable(f.present_ms))
        .map(|f| f64::from(f.present_ms))
        .collect();

    // Refresh grid: the output's period when known, else a common rate the screen updates snap to.
    let mut refresh_hz = if context.refresh_hz > 0.0 {
        context.refresh_hz
    } else {
        0.0
    };
    let mut period_ms = if refresh_hz > 0.0 {
        1000.0 / refresh_hz
    } else {
        0.0
    };
    let mut snapped = period_ms > 0.0 && snaps(&d, &p, period_ms);
    if period_ms <= 0.0 {
        for hz in COMMON_HZ {
            if snaps(&d, &p, 1000.0 / hz) {
                refresh_hz = hz;
                period_ms = 1000.0 / hz;
                snapped = true;
                break;
            }
        }
    }
    if period_ms > 0.0 {
        out.on_grid_pct = 100.0 * on_grid_share(&d, period_ms);
        out.refresh_hz = refresh_hz;
    }

    // At the cap: the game itself runs at or above the refresh rate (its median interval; the screen's
    // median is no good: at 90 fps on 120 Hz two of three updates are one refresh apart).
    let pace_ms = if p.len() >= d.len() / 2 {
        median(p.clone())
    } else {
        median(d.clone())
    };
    let at_cap = period_ms > 0.0 && pace_ms <= period_ms * 1.03;
    out.state = if context.driver == DriverVrr::Off {
        VrrState::Off
    } else if at_cap {
        VrrState::Idle
    } else if context.driver == DriverVrr::On {
        VrrState::Active
    } else if snapped {
        VrrState::Off
    } else if context.refresh_hz > 0.0 && on_grid_share(&p, period_ms) < 0.5 {
        VrrState::Active // the screen follows a game that is off the known grid
    } else {
        VrrState::Unknown
    };

    // --- The panel's refreshes behind the displayed frames ---
    let floor_ms = if context.vrr_min_hz > 0.0 {
        1000.0 / context.vrr_min_hz
    } else {
        0.0
    };
    let scan_ms = period_ms;
    let rescan_model = context.floor == VrrFloor::Rescan
        && context.driver == DriverVrr::On
        && context.refresh_hz > 0.0
        && floor_ms > 1.1 * scan_ms;
    let new_scan_ms = SCAN_SHARE * scan_ms; // 0 without a known rate: every frame starts a refresh
    let capped = |hz: f64| {
        if refresh_hz > 0.0 {
            hz.min(refresh_hz)
        } else {
            hz
        }
    };

    let mut panel = vec![Refreshes::default(); shown.len()];
    {
        let mut since = 0.0f64; // ms since the last refresh started
        for (i, f) in shown.iter().enumerate() {
            let mut t = since + f64::from(f.display_ms);
            let r = &mut panel[i];
            // A frame that cannot tear waited for a running re-scan to end, so it comes at least most of
            // a scan-out after it: nearer than half of one, it came just before the re-scan was due.
            let slack_ms = if f.tears { 0.0 } else { scan_ms / 2.0 };
            if rescan_model && t >= floor_ms + slack_ms {
                let k = ((t - slack_ms) / floor_ms).floor();
                r.rescans = k.min(1.0e6) as u32;
                t -= k * floor_ms;
            }
            r.own = t > 0.0 && (!f.tears || t >= new_scan_ms);
            r.own_ms = t;
            since = if r.own { 0.0 } else { t };
        }
    }
    let refreshes_of =
        |i: usize| -> usize { panel[i].rescans as usize + usize::from(panel[i].own) };

    // --- The judged frames: the last recent_ms of screen time, at least MIN_FRAMES ---
    let mut first = 0usize;
    if options.recent_ms > 0.0 {
        let mut span = 0.0;
        first = shown.len();
        while first > 0 && (span < options.recent_ms || shown.len() - first < MIN_FRAMES) {
            first -= 1;
            span += f64::from(shown[first].display_ms);
        }
    }
    let judged = &shown[first..];
    out.judged_frames = judged.len();

    // One rate per panel refresh: the re-scans at the floor rate, then the frame's own refresh.
    let mut rates: Vec<f64> = Vec::with_capacity(judged.len());
    let mut judged_ms = 0.0f64;
    let mut refreshes = 0usize;
    let mut rescans = 0usize;
    for i in first..shown.len() {
        judged_ms += f64::from(shown[i].display_ms);
        let listed = (panel[i].rescans as usize).min(MAX_RESCAN_RATES);
        rates.extend(std::iter::repeat(context.vrr_min_hz).take(listed));
        if panel[i].own {
            rates.push(capped(1000.0 / panel[i].own_ms));
        }
        refreshes += refreshes_of(i);
        rescans += panel[i].rescans as usize;
    }
    out.judged_seconds = judged_ms / 1000.0;
    rates.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    out.low_hz = quantile(&rates, 0.05);
    out.high_hz = quantile(&rates, 0.95);
    out.median_hz = quantile(&rates, 0.5);
    out.swing_hz = (out.high_hz - out.low_hz) / 2.0;
    out.mean_hz = capped(1000.0 * refreshes as f64 / judged_ms);
    if rescan_model {
        out.rescans = rescans as f64;
    }

    // Now: the refreshes of the frames of the last now_ms of screen time (at least one frame).
    {
        let mut span = 0.0f64;
        let mut n = 0usize;
        let mut used = 0usize;
        let mut i = shown.len();
        while i > 0 && (used == 0 || span < options.now_ms) {
            span += f64::from(shown[i - 1].display_ms);
            n += refreshes_of(i - 1);
            used += 1;
            i -= 1;
        }
        out.hz = capped(1000.0 * n as f64 / span);
    }

    // Drift: the rate of consecutive now_ms slices of the judged frames (an incomplete last slice is left out).
    {
        let slice_ms = if options.now_ms > 0.0 {
            options.now_ms
        } else {
            250.0
        };
        let (mut lo, mut hi, mut span) = (0.0f64, 0.0f64, 0.0f64);
        let (mut n, mut slices) = (0usize, 0usize);
        for i in first..shown.len() {
            span += f64::from(shown[i].display_ms);
            n += refreshes_of(i);
            if span >= slice_ms {
                let r = capped(1000.0 * n as f64 / span);
                lo = if slices > 0 { lo.min(r) } else { r };
                hi = if slices > 0 { hi.max(r) } else { r };
                slices += 1;
                span = 0.0;
                n = 0;
            }
        }
        out.drift_pct = if slices >= 2 && out.median_hz > 0.0 {
            100.0 * (hi - lo) / out.median_hz
        } else {
            0.0
        };
    }

    // Events over consecutive judged frames.
    let jd: Vec<f64> = judged.iter().map(|f| f64::from(f.display_ms)).collect();
    let med = median(jd);
    let threshold = UNEVEN_FLOOR_MS.max(UNEVEN_SHARE * med);
    // Below the floor: the panel refreshed without this frame before it came (Rescan), else the frame
    // just took longer than the floor allows.
    let below_floor = |i: usize| -> bool {
        if rescan_model {
            panel[first + i].rescans > 0
        } else {
            floor_ms > 0.0 && f64::from(judged[i].display_ms) > floor_ms
        }
    };
    // A game that runs well inside the range: a frame the panel refreshed without is a hitch there (a
    // stutter), not a frame rate under the floor.
    let inside_range = rescan_model && med <= INSIDE_RANGE * floor_ms;
    let (mut pairs, mut uneven, mut uneven_display, mut stutters, mut crossings, mut below) =
        (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    for i in 0..judged.len() {
        let di = f64::from(judged[i].display_ms);
        if below_floor(i) {
            below += 1;
        }
        if di > STUTTER_FACTOR * med || (inside_range && below_floor(i)) {
            stutters += 1;
        }
        if i == 0 {
            continue;
        }
        pairs += 1;
        let dp = f64::from(judged[i - 1].display_ms);
        if (di - dp).abs() > threshold {
            uneven += 1;
            let (pi, pp) = (judged[i].present_ms, judged[i - 1].present_ms);
            if usable(pi) && usable(pp) && (f64::from(pi) - f64::from(pp)).abs() <= threshold / 2.0
            {
                uneven_display += 1;
            }
        }
        if below_floor(i) != below_floor(i - 1) {
            crossings += 1;
        }
    }
    out.uneven_pct = if pairs > 0 {
        100.0 * uneven as f64 / pairs as f64
    } else {
        0.0
    };
    out.uneven_display_pct = if pairs > 0 {
        100.0 * uneven_display as f64 / pairs as f64
    } else {
        0.0
    };
    out.stutters = stutters;
    if floor_ms > 0.0 {
        out.lfc_crossings = crossings as f64;
        out.below_range_pct = 100.0 * below as f64 / judged.len() as f64;
    }

    if out.state == VrrState::Off {
        // What a monitor shows with VRR off: its fixed rate, still.
        if !out.refresh_hz.is_nan() {
            out.hz = out.refresh_hz;
            out.low_hz = out.refresh_hz;
            out.high_hz = out.refresh_hz;
            out.median_hz = out.refresh_hz;
            out.mean_hz = out.refresh_hz;
        }
        out.swing_hz = 0.0;
        out.rescans = f64::NAN;
        out.stability = VrrStability::Fixed;
        return out;
    }

    // Frames stopped coming (live): the numbers above describe the past.
    if options.since_last_ms > 0.0 {
        let mut recent_ms = 0.0f64; // the longest of the last three frame intervals
        let mut i = shown.len();
        while i > 0 && shown.len() - i < 3 {
            recent_ms = recent_ms.max(f64::from(shown[i - 1].display_ms));
            i -= 1;
        }
        if options.since_last_ms > STALE_MS.max(STALE_INTERVALS * recent_ms) {
            let hz = if rescan_model {
                context.vrr_min_hz
            } else {
                f64::NAN
            };
            out.hz = hz;
            out.low_hz = hz;
            out.high_hz = hz;
            out.median_hz = hz;
            out.mean_hz = hz;
            out.swing_hz = if rescan_model { 0.0 } else { f64::NAN };
            out.stability = VrrStability::NoFrames;
            return out;
        }
    }

    // Stutters and below-floor events count from EVENTS_PER_SECOND, at least one.
    let events = (EVENTS_PER_SECOND * out.judged_seconds).floor().max(1.0);
    let below_events = if inside_range {
        0.0
    } else if rescan_model {
        below as f64
    } else {
        crossings as f64
    };
    out.stability = if rescan_model && !inside_range && out.below_range_pct >= BELOW_RANGE_PCT {
        VrrStability::BelowRange
    } else if out.uneven_pct >= UNSTABLE_PCT {
        VrrStability::Unstable
    } else if stutters as f64 >= events {
        VrrStability::Stutter
    } else if floor_ms > 0.0 && below_events >= events {
        VrrStability::BelowRange
    } else if out.uneven_pct >= JITTERY_PCT {
        VrrStability::Jittery
    } else if out.state == VrrState::Idle {
        VrrStability::AtMax
    } else if out.drift_pct >= VARYING_PCT {
        VrrStability::Varying
    } else {
        VrrStability::Stable
    };
    if out.stability == VrrStability::Unstable || out.stability == VrrStability::Jittery {
        out.cause = if 2 * uneven_display > uneven {
            VrrCause::Display
        } else {
            VrrCause::Game
        };
    } else if out.stability == VrrStability::BelowRange {
        out.cause = VrrCause::Floor;
    }
    out
}

/// Short English labels for UIs: "stable", "jittery", ...; "" for None.
pub fn stability_label(s: VrrStability) -> &'static str {
    match s {
        VrrStability::None => "",
        VrrStability::Fixed => "fixed",
        VrrStability::Stable => "stable",
        VrrStability::Varying => "varying",
        VrrStability::AtMax => "at max",
        VrrStability::Jittery => "jittery",
        VrrStability::Stutter => "stutter",
        VrrStability::BelowRange => "below range",
        VrrStability::Unstable => "unstable",
        VrrStability::NoFrames => "no new frames",
    }
}

/// 0 fine (stable, varying, at max, fixed, no new frames), 1 worth a look (jittery, stutter, below
/// range), 2 bad (unstable), -1 none.
pub fn stability_severity(s: VrrStability) -> i32 {
    match s {
        VrrStability::None => -1,
        VrrStability::Fixed
        | VrrStability::Stable
        | VrrStability::Varying
        | VrrStability::AtMax
        | VrrStability::NoFrames => 0,
        VrrStability::Jittery | VrrStability::Stutter | VrrStability::BelowRange => 1,
        VrrStability::Unstable => 2,
    }
}

pub fn state_label(s: VrrState) -> &'static str {
    match s {
        VrrState::NoData => "no data",
        VrrState::Unknown => "unknown",
        VrrState::Off => "off",
        VrrState::Idle => "idle",
        VrrState::Active => "active",
    }
}

pub fn cause_label(c: VrrCause) -> &'static str {
    match c {
        VrrCause::None => "",
        VrrCause::Display => "uneven on screen, game steady",
        VrrCause::Game => "game frame times swing",
        VrrCause::Floor => "frame rate under the VRR floor",
    }
}

/// The one-line numbers under the VRR panel (`vrrDetailText`); "" without data.
pub fn vrr_detail_text(v: &VrrReadout) -> String {
    if v.state == VrrState::NoData {
        return String::new();
    }
    if v.state == VrrState::Off {
        if v.on_grid_pct.is_nan() {
            return format!("{} frames", v.frames);
        }
        return format!(
            "{} % of the screen updates on the {} Hz grid \u{b7} {} frames",
            fixed(v.on_grid_pct, 1),
            fixed(v.refresh_hz, 0),
            v.frames
        );
    }
    let mut detail = format!(
        "5th\u{2013}95th percentile {}\u{2013}{} Hz \u{b7} uneven {} % ({} % on screen only) \u{b7} {} {}",
        fixed(v.low_hz, 0),
        fixed(v.high_hz, 0),
        fixed(v.uneven_pct, 1),
        fixed(v.uneven_display_pct, 1),
        v.stutters,
        if v.stutters == 1 {
            "stutter"
        } else {
            "stutters"
        }
    );
    if !v.rescans.is_nan() {
        detail += &format!(
            " \u{b7} {} {} without a new frame (below the VRR floor)",
            v.rescans as u64,
            if v.rescans == 1.0 {
                "refresh"
            } else {
                "refreshes"
            }
        );
    } else if !v.lfc_crossings.is_nan() {
        detail += &format!(
            " \u{b7} {} crossings of the VRR floor",
            v.lfc_crossings as u64
        );
    }
    detail += &format!(
        " \u{b7} {} frames in {} s",
        v.judged_frames,
        fixed(v.judged_seconds, 1)
    );
    detail
}

#[cfg(test)]
#[path = "vrr_tests.rs"]
mod tests;
