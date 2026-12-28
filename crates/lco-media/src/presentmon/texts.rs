//! The texts and views of the Captures page: `Fmt.qml` (en-US) and the page's own QML strings, so a
//! capture reads the same here as in the desktop app. No Slint types: the host maps these onto its
//! models. SPDX-License-Identifier: GPL-3.0-only

use super::Analysis;
use super::chart::{self, ChartRange};

const NA: &str = "\u{2013}";

// ---------------------------------------------------------------- number formatting

/// `v` with `d` decimals the way Qt prints it (`QLocale::toString(v, 'f', d)` without grouping): the
/// same as Rust's `{:.d}` except for exact ties, which Qt rounds half away from zero (2.5 -> "3",
/// 0.125 -> "0.13") and Rust rounds to even.
pub fn fixed(v: f64, d: usize) -> String {
    let s = format!("{:.*}", d, v);
    if !v.is_finite() {
        return s;
    }
    // A tie needs v to be exactly a decimal ending in 5 at digit d+1: then its exact expansion is that
    // decimal followed by zeros only.
    let long = format!("{:.*}", d + 80, v);
    let dot = match long.find('.') {
        Some(i) => i,
        None => return s,
    };
    let tail = &long[dot + 1 + d..];
    if !(tail.starts_with('5') && tail[1..].bytes().all(|b| b == b'0')) {
        return s;
    }
    let cut = if d == 0 { dot } else { dot + 1 + d };
    let (neg, digits) = match long[..cut].strip_prefix('-') {
        Some(rest) => (true, rest.to_string()),
        None => (false, long[..cut].to_string()),
    };
    // add one unit in the last place, carrying over the digits (the dot stays where it is)
    let mut bytes: Vec<u8> = digits.into_bytes();
    let mut i = bytes.len();
    loop {
        if i == 0 {
            bytes.insert(0, b'1');
            break;
        }
        i -= 1;
        match bytes[i] {
            b'.' => continue,
            b'9' => bytes[i] = b'0',
            c => {
                bytes[i] = c + 1;
                break;
            }
        }
    }
    let out = String::from_utf8(bytes).unwrap_or_default();
    if neg { format!("-{out}") } else { out }
}

/// `fixed` with the en-US thousands separator in the integer part ("1,234.5").
fn locale_f(v: f64, d: usize) -> String {
    let s = fixed(v, d);
    let (sign, rest) = match s.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", s.as_str()),
    };
    let (int, frac) = match rest.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (rest, None),
    };
    let mut grouped = String::new();
    for (n, c) in int.chars().enumerate() {
        if n > 0 && (int.len() - n) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    match frac {
        Some(f) => format!("{sign}{grouped}.{f}"),
        None => format!("{sign}{grouped}"),
    }
}

/// JavaScript's `toExponential(1)` with the "e+" shortened to "e" (Fmt.sci).
fn sci(v: f64) -> String {
    let mut e = v.abs().log10().floor() as i32;
    let mut m = v / 10f64.powf(f64::from(e));
    let mut ms = fixed(m, 1);
    if ms.starts_with("10.") || ms.starts_with("-10.") {
        e += 1;
        m = v / 10f64.powf(f64::from(e));
        ms = fixed(m, 1);
    }
    format!("{}e{}{}", ms, if e < 0 { "-" } else { "" }, e.abs())
}

/// Fmt.num: NaN is a dash, 10 million and up scientific, else `d` decimals with grouping.
fn num(v: f64, d: usize) -> String {
    if !v.is_finite() {
        return NA.to_string();
    }
    if v.abs() >= 1e7 {
        return sci(v);
    }
    locale_f(v, d)
}

pub fn fps_text(v: f64) -> String {
    num(v, if v >= 100.0 { 0 } else { 1 })
}

pub fn ms_text(v: f64) -> String {
    num(
        v,
        if v >= 100.0 {
            0
        } else if v >= 10.0 {
            1
        } else {
            2
        },
    )
}

pub fn pct_text(v: f64) -> String {
    num(v, if v >= 10.0 { 0 } else { 1 })
}

/// "m:ss", "h:mm:ss"; a dash for NaN or negative.
pub fn duration_text(s: f64) -> String {
    if s.is_nan() || s < 0.0 {
        return NA.to_string();
    }
    let t = s.floor() as i64;
    let (h, m, sec) = (t / 3600, (t % 3600) / 60, t % 60);
    if h > 0 {
        format!("{h}:{m:02}:{sec:02}")
    } else {
        format!("{m}:{sec:02}")
    }
}

pub fn size_text(bytes: u64) -> String {
    let n = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if n < 1048576.0 {
        format!("{} KiB", num(n / 1024.0, 0))
    } else if n < 1073741824.0 {
        format!("{} MiB", num(n / 1048576.0, 1))
    } else {
        format!("{} GiB", num(n / 1073741824.0, 2))
    }
}

/// Decimals an axis step needs (0.25 -> 2); 6 when it needs more than 5.
fn step_decimals(step: f64) -> usize {
    if !step.is_finite() || step <= 0.0 {
        return 0;
    }
    for d in 0..=5 {
        let s = step * 10f64.powi(d);
        if (s - s.round()).abs() < 1e-6 * s.max(1.0) {
            return d as usize;
        }
    }
    6
}

/// An axis label: the value with the decimals of its step; 1500 -> "1.5k" once both are in thousands.
pub fn tick_text(v: f64, step: f64) -> String {
    if v.is_nan() {
        return NA.to_string();
    }
    if step.abs() < 1e3 || v.abs() < 1e3 {
        return locale_f(v, step_decimals(step));
    }
    if v.abs() >= 1e12 {
        return sci(v);
    }
    let u = if v.abs() >= 1e9 {
        1e9
    } else if v.abs() >= 1e6 {
        1e6
    } else {
        1e3
    };
    let mut t = locale_f(v / u, step_decimals(step / u));
    if t.contains('.') {
        while t.ends_with('0') {
            t.pop();
        }
        if t.ends_with('.') {
            t.pop();
        }
    }
    t + if u == 1e9 {
        "G"
    } else if u == 1e6 {
        "M"
    } else {
        "k"
    }
}

/// "+4 %" / "\u{2212}3 %" of `b` against the base `a`; "" when it does not exist.
fn delta_text(a: f64, b: f64) -> String {
    if a.is_nan() || b.is_nan() || a == 0.0 {
        return String::new();
    }
    let d = (b - a) / a * 100.0;
    format!(
        "{}{} %",
        if d >= 0.0 { "+" } else { "\u{2212}" },
        num(d.abs(), if d.abs() >= 10.0 { 0 } else { 1 })
    )
}

/// Local calendar fields of a unix time.
pub(crate) fn local_tm(stamp: i64) -> libc::tm {
    let t: libc::time_t = stamp as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    tm
}

/// "Today 21:14", "Yesterday 21:14", "3 Dec 21:14", "3 Dec 2025 21:14" (another year); local time.
pub fn when_text(stamp: i64, now: i64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let a = local_tm(stamp);
    let n = local_tm(now);
    let day = |t: &libc::tm| {
        super::csv::days_from_civil(
            i64::from(t.tm_year) + 1900,
            (t.tm_mon + 1) as u32,
            t.tm_mday as u32,
        )
    };
    let clock = format!("{:02}:{:02}", a.tm_hour, a.tm_min);
    let diff = day(&n) - day(&a);
    if diff == 0 {
        format!("Today {clock}")
    } else if diff == 1 {
        format!("Yesterday {clock}")
    } else if a.tm_year == n.tm_year {
        format!(
            "{} {} {clock}",
            a.tm_mday,
            MONTHS[(a.tm_mon as usize).min(11)]
        )
    } else {
        format!(
            "{} {} {} {clock}",
            a.tm_mday,
            MONTHS[(a.tm_mon as usize).min(11)],
            i64::from(a.tm_year) + 1900
        )
    }
}

// ---------------------------------------------------------------- views

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tile {
    pub id: String,
    pub label: String,
    pub value: String,
    pub unit: String,
    pub sub: String,
    pub level: i32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct VrrView {
    pub shown: bool,
    pub label: String,
    pub rate: String,
    pub unit: String,
    pub swing: String,
    pub verdict: String,
    pub level: i32,
    pub scale_shown: bool,
    pub low: f32,
    pub high: f32,
    pub at: f32,
    pub scale_low: String,
    pub scale_high: String,
    pub headline: String,
    pub explanation: String,
    pub detail: String,
    pub source: String,
}

/// A tick label. `at` runs 0..1 from the left of the plot (x axis) or from its bottom (y axis).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tick {
    pub at: f32,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartView {
    pub frames: String,
    pub display: String,
    pub y: Vec<Tick>,
    pub x: Vec<Tick>,
    pub y_unit: String,
    pub legend: Vec<String>,
    /// "55.2 ms": the slowest frame, when it is above the top of the chart (else empty).
    pub over: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct HistView {
    pub bars: Vec<f32>,
    pub x: Vec<Tick>,
    pub label: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Detail {
    pub heading: String,
    pub subtitle: String,
    pub tiles: Vec<Tile>,
    pub vrr: VrrView,
    pub chart: ChartView,
    pub hist: HistView,
    pub warnings: Vec<String>,
}

/// JavaScript's Math.round.
fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

fn round_text(x: f64) -> String {
    format!("{}", js_round(x) as i64)
}

/// std::min / std::max of C++ (the first argument wins unless the second is strictly better), which
/// differ from f64::min / max when a NaN is involved.
fn cmin(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

fn cmax(a: f64, b: f64) -> f64 {
    if a < b { b } else { a }
}

/// The paragraph under the VRR verdict (VrrPanel.qml).
fn vrr_explanation(
    verdict: &str,
    cause: &str,
    has_data: bool,
    fixed: bool,
    stalled: bool,
) -> String {
    if stalled {
        return "No new frame has reached the screen for a while (a loading screen, a paused or stalled game). With VRR on the screen keeps showing the last frame at its lowest VRR rate.".into();
    }
    if !has_data {
        return "The readout needs display times (VK_EXT_present_timing) and at least 30 displayed frames.".into();
    }
    if fixed {
        return "The screen refreshes at a fixed rate, so the refresh rate cannot swing. KWin turns VRR on only while a fullscreen game is the active window on a VRR screen.".into();
    }
    match verdict {
        "at max" => "The game runs at the screen's maximum refresh: VRR has nothing to vary. A frame cap a few fps lower keeps VRR in control.".into(),
        "stutter" => "Single frames stay on screen much longer than the rest (hitches): the refresh rate drops for that frame and jumps back.".into(),
        "below range" => "Frames come slower than the screen's lowest VRR rate. The screen cannot wait that long: it shows the previous frame again by itself, and a new frame that arrives meanwhile waits for that. So the screen refreshes more often than the game delivers frames (the rate above counts those refreshes, like the monitor's own counter), the rate jumps between the floor and far above it, and frames arrive unevenly. A common cause of VRR flicker.".into(),
        "jittery" | "unstable" => {
            let how = if verdict == "unstable" {
                "The refresh rate jumps between frames often (15 % of frames or more): uneven motion, and flicker on OLED and VA panels, whose brightness depends on the refresh rate. "
            } else {
                "The refresh rate jumps between some frames (5-15 %). "
            };
            if cause == "uneven on screen, game steady" {
                format!("{how}The game delivers frames evenly; the jumps are added after it (compositor, driver, or another screen's animation).")
            } else {
                format!("{how}The game's own frame times jump around and VRR follows them. A frame cap below the average frame rate smooths this.")
            }
        }
        "varying" => "The refresh rate follows the game's frame rate as it rises and falls, smoothly: VRR doing its job. A frame cap holds it still.".into(),
        _ => "The refresh rate holds steady from frame to frame.".into(),
    }
}

fn vrr_view(a: &Analysis) -> VrrView {
    let (hz, swing, lo, hi, max_hz) = (
        a.vrr_hz,
        a.vrr_swing_hz,
        a.vrr_low_hz,
        a.vrr_high_hz,
        a.vrr_max_hz,
    );
    let (state, verdict, cause) = (
        a.vrr_state.as_str(),
        a.vrr_verdict.as_str(),
        a.vrr_cause.as_str(),
    );
    let has_data = !hz.is_nan() && state != "no data" && !state.is_empty();
    let fixed_vrr = state == "off";
    let stalled = verdict == "no new frames";
    let rate_unknown = fixed_vrr && max_hz.is_nan();

    let headline = if stalled {
        "No new frames".to_string()
    } else if !has_data {
        "Not enough displayed frames yet".to_string()
    } else if fixed_vrr {
        "VRR is off".to_string()
    } else {
        let v = if verdict == "below range" {
            "Below the VRR range".to_string()
        } else {
            let mut c = verdict.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        };
        v + &if cause.is_empty() {
            String::new()
        } else {
            format!(" \u{2014} {cause}")
        } + if state == "unknown" {
            " (VRR state unknown)"
        } else {
            ""
        }
    };

    // The scale under the rate: from 80 % of the lowest rate to the maximum (or 110 % of the highest).
    let scale_lo = cmax(
        0.0,
        (cmin(hz, if lo.is_nan() { hz } else { lo }) * 0.8 / 10.0).floor() * 10.0,
    );
    let scale_hi = if !max_hz.is_nan() {
        cmax(max_hz, if hi.is_nan() { max_hz } else { hi })
    } else {
        (cmax(hz, if hi.is_nan() { hz } else { hi }) * 1.1 / 10.0).ceil() * 10.0
    };
    let frac = |v: f64| -> f32 {
        if v.is_nan() || scale_hi <= scale_lo {
            0.0
        } else {
            cmin(1.0, cmax(0.0, (v - scale_lo) / (scale_hi - scale_lo))) as f32
        }
    };
    VrrView {
        shown: a.has_display,
        label: "VRR REFRESH RATE (MEDIAN)".into(),
        rate: if !has_data {
            NA.to_string()
        } else if rate_unknown {
            "Off".to_string()
        } else {
            round_text(hz)
        },
        unit: if has_data && !rate_unknown { "Hz".into() } else { String::new() },
        swing: if !(has_data && !rate_unknown && (fixed_vrr || !swing.is_nan())) {
            String::new()
        } else if fixed_vrr {
            "fixed".into()
        } else {
            format!("\u{b1}{}", round_text(swing))
        },
        verdict: if has_data && !fixed_vrr { verdict.to_string() } else { String::new() },
        level: if a.vrr_severity >= 2 {
            2
        } else if a.vrr_severity == 1 {
            1
        } else {
            0
        },
        scale_shown: has_data && !rate_unknown,
        low: frac(lo),
        high: frac(hi),
        at: frac(hz),
        scale_low: round_text(scale_lo),
        scale_high: round_text(scale_hi) + if max_hz.is_nan() { "" } else { " (max)" },
        headline,
        explanation: vrr_explanation(verdict, cause, has_data, fixed_vrr, stalled),
        detail: a.vrr_detail.clone(),
        source: "A recording does not say whether VRR was on; judged as if it were, over the whole recording.".into(),
    }
}

fn ticks(values: &[f64], at: impl Fn(f64) -> f64, text: impl Fn(f64) -> String) -> Vec<Tick> {
    values
        .iter()
        .map(|&v| Tick {
            at: at(v) as f32,
            text: text(v),
        })
        .collect()
}

/// The axis labels of a chart: y in ms from the bottom, x in seconds (under a minute) or m:ss (the desktop app's).
pub(crate) fn axis_ticks(r: &ChartRange) -> (Vec<Tick>, Vec<Tick>) {
    let ystep = if r.y_ticks.len() > 1 {
        r.y_ticks[1] - r.y_ticks[0]
    } else {
        1.0
    };
    let y = ticks(
        &r.y_ticks,
        |v| if r.top > 0.0 { v / r.top } else { 0.0 },
        |v| tick_text(v, ystep),
    );
    let xstep = if r.x_ticks.len() > 1 {
        r.x_ticks[1] - r.x_ticks[0]
    } else {
        1.0
    };
    let short = r.x1 < 60.0;
    let x = ticks(
        &r.x_ticks,
        |v| (v - r.x0) / (r.x1 - r.x0),
        |v| {
            if short {
                tick_text(v, xstep) + " s"
            } else {
                duration_text(v)
            }
        },
    );
    (y, x)
}

/// The axis labels of the page's charts: like `axis_ticks`, but the time always as m:ss, so that two sessions read the same.
pub(crate) fn page_axis_ticks(r: &ChartRange) -> (Vec<Tick>, Vec<Tick>) {
    let (y, mut x) = axis_ticks(r);
    for (t, v) in x.iter_mut().zip(&r.x_ticks) {
        t.text = duration_text(*v);
    }
    (y, x)
}

/// The desktop app's distribution (bins from 0 up to a few times the median, five labels). `detail` shows `zoomed_histogram_view`
/// instead; this one is what the port is checked against.
pub(crate) fn histogram_view(a: &Analysis) -> HistView {
    let bins = &a.histogram;
    let mx = bins.iter().copied().fold(0.0f64, f64::max);
    let bars = bins
        .iter()
        .map(|&b| if mx > 0.0 { (b / mx) as f32 } else { 0.0 })
        .collect();
    let mut x = Vec::new();
    if !bins.is_empty() {
        for i in 0..5 {
            let bin = js_round(i as f64 * (bins.len() - 1) as f64 / 4.0);
            x.push(Tick {
                at: (bin / bins.len() as f64) as f32,
                text: tick_text(bin * a.histogram_bin_ms, a.histogram_bin_ms)
                    + if i == 4 { "+ ms" } else { "" },
            });
        }
    }
    HistView {
        bars,
        x,
        label: "Distribution".into(),
    }
}

/// A round bin width at or above `w`: 1, 2, 2.5 or 5 x 10^n.
fn round_width(w: f64) -> f64 {
    let e = w.log10().floor();
    for k in 0..3 {
        for m in [1.0, 2.0, 2.5, 5.0] {
            let c = m * 10f64.powf(e + f64::from(k));
            if c >= w * (1.0 - 1e-9) {
                return c;
            }
        }
    }
    10f64.powf(e + 3.0)
}

/// The distribution the page draws: the bins cover what the frames really did (the 0.5th to the 99.5th percentile, one bin
/// of padding each side, at least 6 % of the median wide), so a steady session is a bell that fills the card and not two
/// hair-thin bars. There are 12 to 20 regular bins of a round width, then one overflow bin (everything from there up). Three
/// labels sit on bin edges (first, middle, last: the last one "N+"), in ms; the card heading carries the unit.
pub(crate) fn zoomed_histogram_view(a: &Analysis) -> HistView {
    let mut v: Vec<f64> = a
        .frame_series
        .y_sample
        .iter()
        .filter(|y| y.is_finite() && **y > 0.0)
        .map(|y| f64::from(*y))
        .collect();
    if v.len() < 2 {
        return histogram_view(a);
    }
    v.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    let q = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
    let (mut lo, mut hi, med) = (q(0.005), q(0.995), q(0.5));
    let least = (med * 0.06).max(0.2);
    if hi - lo < least {
        let mid = (lo + hi) / 2.0;
        lo = mid - least / 2.0;
        hi = mid + least / 2.0;
    }
    // about 14 bins over the data, a round width; one bin of padding on both sides
    let w = round_width((hi - lo) / 14.0);
    let first = ((lo / w + 1e-9).floor() - 1.0).max(0.0);
    let cover = ((hi / w - 1e-9).ceil() + 1.0 - first).max(1.0);
    // an even count from 12 to 20, so that the middle label sits on an edge
    let mut regular = (cover as usize).clamp(12, 20);
    if regular % 2 == 1 {
        regular += 1;
    }
    let spare = regular as f64 - cover;
    let start = (first - (spare / 2.0).floor()).max(0.0) * w;
    let n = regular + 1;
    let mut count = vec![0.0f64; n];
    for &x in &v {
        let i = (((x - start) / w).floor().max(0.0) as usize).min(n - 1);
        count[i] += 1.0;
    }
    let mx = count.iter().copied().fold(0.0f64, f64::max);
    let bars = count
        .iter()
        .map(|&c| if mx > 0.0 { (c / mx) as f32 } else { 0.0 })
        .collect();
    let x = (0..3)
        .map(|i| {
            let j = i * regular / 2;
            let at = ((start + j as f64 * w) * 1e6).round() / 1e6;
            Tick {
                at: j as f32 / n as f32,
                text: tick_text(at, w) + if i == 2 { "+" } else { "" },
            }
        })
        .collect();
    HistView {
        bars,
        x,
        label: "Distribution in ms".into(),
    }
}

/// Everything the Captures page shows for one capture (`file_name` is the file's name with extension).
pub fn detail(a: &Analysis, file_name: &str) -> Detail {
    let base = file_name.rsplit('/').next().unwrap_or(file_name);
    let mut parts = vec![base.to_string()];
    if !a.runtime.is_empty() {
        parts.push(a.runtime.clone());
    }
    if !a.present_mode.is_empty() {
        parts.push(a.present_mode.clone());
    }
    parts.push(format!(
        "{} frames in {}",
        locale_f(a.frames as f64, 0),
        duration_text(a.duration_s)
    ));

    let tile = |id: &str, label: &str, value: String, unit: &str, sub: String| Tile {
        id: id.into(),
        label: label.into(),
        value,
        unit: unit.into(),
        sub,
        level: 0,
    };
    let tiles = vec![
        tile(
            "average",
            "AVERAGE",
            fps_text(a.avg_fps),
            "fps",
            format!("{} ms per frame", ms_text(a.avg_ms)),
        ),
        tile(
            "low",
            "1% LOW",
            fps_text(a.low1_fps),
            "fps",
            format!(
                "0.1% low {} fps, GQI {}",
                fps_text(a.low01_fps),
                num(a.gqi, 2)
            ),
        ),
        tile(
            "p99",
            "99TH PERCENTILE",
            ms_text(a.p99_ms),
            "ms",
            format!("95th {} ms", ms_text(a.p95_ms)),
        ),
        tile(
            "slowest",
            "SLOWEST FRAME",
            ms_text(a.max_ms),
            "ms",
            format!("median {} ms", ms_text(a.median_ms)),
        ),
        tile(
            "displayed",
            "DISPLAYED",
            if a.has_display {
                fps_text(a.display_fps)
            } else {
                NA.to_string()
            },
            "fps",
            if a.has_display {
                format!("{} % dropped", pct_text(a.dropped_pct))
            } else {
                "no display times".to_string()
            },
        ),
    ];

    let mut series = vec![&a.frame_series];
    if a.has_display {
        series.push(&a.display_series);
    }
    let range = chart::view_range_of(&series);
    let (y, x) = page_axis_ticks(&range);
    let mut legend = vec!["Between presents".to_string()];
    if a.has_display {
        legend.push("Between display changes".to_string());
    }
    let chart_view = ChartView {
        frames: chart::path_of(&a.frame_series, &range),
        display: if a.has_display {
            chart::path_of(&a.display_series, &range)
        } else {
            String::new()
        },
        y,
        x,
        y_unit: "ms".into(),
        legend,
        over: if a.max_ms.is_finite() && a.max_ms > range.top {
            format!("{} ms", ms_text(a.max_ms))
        } else {
            String::new()
        },
    };

    Detail {
        heading: if a.application.is_empty() {
            base.to_string()
        } else {
            a.application.clone()
        },
        subtitle: parts.join(" \u{b7} "),
        tiles,
        vrr: vrr_view(a),
        chart: chart_view,
        hist: zoomed_histogram_view(a),
        warnings: a.warnings.clone(),
    }
}

// ---------------------------------------------------------------- compare

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CompareRow {
    pub id: String,
    pub label: String,
    /// Per capture: the value and its unit ("141 fps").
    pub values: Vec<String>,
    /// Per capture: the change against the first ("+4 %"); "" for the first and where it does not apply.
    pub deltas: Vec<String>,
    /// Per capture: 1 better than the first, -1 worse, 0 same or unknown.
    pub better: Vec<i32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Compare {
    pub heads: Vec<String>,
    pub rows: Vec<CompareRow>,
    /// The frame-time line of each capture, all on one scale.
    pub paths: Vec<String>,
    pub y: Vec<Tick>,
    pub x: Vec<Tick>,
    pub title: String,
}

#[derive(Clone, Copy)]
enum Kind {
    Fps,
    Ms,
    Pct,
    Duration,
    Num2,
    Swing,
    Int,
}

struct Metric {
    id: &'static str,
    label: &'static str,
    unit: &'static str,
    higher_is_better: bool,
    kind: Kind,
    get: fn(&Analysis) -> f64,
}

const METRICS: [Metric; 14] = [
    Metric {
        id: "average",
        label: "Average frame rate",
        unit: "fps",
        higher_is_better: true,
        kind: Kind::Fps,
        get: |a| a.avg_fps,
    },
    Metric {
        id: "low1",
        label: "1% low",
        unit: "fps",
        higher_is_better: true,
        kind: Kind::Fps,
        get: |a| a.low1_fps,
    },
    Metric {
        id: "low01",
        label: "0.1% low",
        unit: "fps",
        higher_is_better: true,
        kind: Kind::Fps,
        get: |a| a.low01_fps,
    },
    Metric {
        id: "swing",
        label: "VRR refresh swing",
        unit: "Hz",
        higher_is_better: false,
        kind: Kind::Swing,
        get: |a| a.vrr_swing_hz,
    },
    Metric {
        id: "uneven",
        label: "Uneven screen updates",
        unit: "%",
        higher_is_better: false,
        kind: Kind::Pct,
        get: |a| a.vrr_uneven_pct,
    },
    Metric {
        id: "gqi",
        label: "Gaming Quality Index",
        unit: "",
        higher_is_better: true,
        kind: Kind::Num2,
        get: |a| a.gqi,
    },
    Metric {
        id: "avg_ms",
        label: "Average frame time",
        unit: "ms",
        higher_is_better: false,
        kind: Kind::Ms,
        get: |a| a.avg_ms,
    },
    Metric {
        id: "p95",
        label: "95th percentile",
        unit: "ms",
        higher_is_better: false,
        kind: Kind::Ms,
        get: |a| a.p95_ms,
    },
    Metric {
        id: "p99",
        label: "99th percentile",
        unit: "ms",
        higher_is_better: false,
        kind: Kind::Ms,
        get: |a| a.p99_ms,
    },
    Metric {
        id: "max",
        label: "Slowest frame",
        unit: "ms",
        higher_is_better: false,
        kind: Kind::Ms,
        get: |a| a.max_ms,
    },
    Metric {
        id: "displayed",
        label: "Displayed frame rate",
        unit: "fps",
        higher_is_better: true,
        kind: Kind::Fps,
        get: |a| a.display_fps,
    },
    Metric {
        id: "dropped",
        label: "Dropped",
        unit: "%",
        higher_is_better: false,
        kind: Kind::Pct,
        get: |a| a.dropped_pct,
    },
    Metric {
        id: "frames",
        label: "Frames",
        unit: "",
        higher_is_better: true,
        kind: Kind::Int,
        get: |a| a.frames as f64,
    },
    Metric {
        id: "duration",
        label: "Duration",
        unit: "",
        higher_is_better: true,
        kind: Kind::Duration,
        get: |a| a.duration_s,
    },
];

fn format_kind(kind: Kind, v: f64) -> String {
    match kind {
        Kind::Fps => fps_text(v),
        Kind::Ms => ms_text(v),
        Kind::Pct => pct_text(v),
        Kind::Duration => duration_text(v),
        Kind::Num2 => num(v, 2),
        Kind::Swing => {
            if v.is_nan() {
                NA.to_string()
            } else {
                format!("\u{b1}{}", num(v, 0))
            }
        }
        Kind::Int => {
            if v.is_nan() {
                NA.to_string()
            } else {
                locale_f(v, 0)
            }
        }
    }
}

/// The compare table and chart for up to six captures, the first one the baseline. Each entry is the
/// capture's file name (with or without folder) and its analysis.
pub fn compare(list: &[(String, &Analysis)]) -> Compare {
    let list = &list[..list.len().min(6)];
    let mut out = Compare {
        title: format!("Comparing {} captures", list.len()),
        ..Default::default()
    };
    for (i, (name, _)) in list.iter().enumerate() {
        let base = name.rsplit('/').next().unwrap_or(name);
        let base = base.strip_prefix("pmcap-").unwrap_or(base);
        let base = base.strip_suffix(".csv").unwrap_or(base);
        out.heads.push(format!(
            "{}{}",
            base,
            if i == 0 { " (baseline)" } else { "" }
        ));
    }
    for m in &METRICS {
        let base = list.first().map(|(_, a)| (m.get)(a)).unwrap_or(f64::NAN);
        let mut row = CompareRow {
            id: m.id.into(),
            label: m.label.into(),
            ..Default::default()
        };
        for (c, (_, a)) in list.iter().enumerate() {
            let v = (m.get)(a);
            let unit = if !m.unit.is_empty() && !v.is_nan() {
                format!(" {}", m.unit)
            } else {
                String::new()
            };
            row.values
                .push(format!("{}{}", format_kind(m.kind, v), unit));
            let delta = if c > 0 && !matches!(m.kind, Kind::Int | Kind::Duration) {
                delta_text(base, v)
            } else {
                String::new()
            };
            let better = if m.higher_is_better {
                v > base
            } else {
                v < base
            };
            row.better.push(if delta.is_empty() || v == base {
                0
            } else if better {
                1
            } else {
                -1
            });
            row.deltas.push(delta);
        }
        out.rows.push(row);
    }
    let series: Vec<_> = list.iter().map(|(_, a)| &a.frame_series).collect();
    let range = chart::view_range_of(&series);
    out.paths = series.iter().map(|s| chart::path_of(s, &range)).collect();
    let (y, x) = page_axis_ticks(&range);
    out.y = y;
    out.x = x;
    out
}

#[cfg(test)]
#[path = "texts_tests.rs"]
mod tests;
