//! Frame-time statistics of a capture: ports of `summary.cpp` (`summarizeFrameTimes`) and of the
//! `computeCaptureStats` / `frameTimeHistogram` of `csvreader.cpp`, plus the bin choice of
//! `captureanalysis.cpp`. Pure std. SPDX-License-Identifier: GPL-3.0-only

use super::csv::CaptureData;

/// Nearest-rank percentiles, averages and lows of a list of frame times.
#[derive(Debug, Clone, Copy)]
pub struct FrameTimeSummary {
    /// Frame times above zero.
    pub count: usize,
    pub avg_ms: f64,
    pub min_ms: f64,
    pub max_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    /// 1000 / the mean of the slowest 1 % (and 0.1 %) of the frames; NaN = none.
    pub low1_fps: f64,
    pub low01_fps: f64,
    /// 1000 / the frame at which the slowest frames cover 1 % of the total time.
    pub low1_time_fps: f64,
    /// Gaming Quality Index: low1_time_fps^2 / (60 * average fps).
    pub gqi: f64,
}

impl Default for FrameTimeSummary {
    fn default() -> Self {
        FrameTimeSummary {
            count: 0,
            avg_ms: 0.0,
            min_ms: 0.0,
            max_ms: 0.0,
            p50_ms: 0.0,
            p95_ms: 0.0,
            p99_ms: 0.0,
            low1_fps: f64::NAN,
            low01_fps: f64::NAN,
            low1_time_fps: f64::NAN,
            gqi: f64::NAN,
        }
    }
}

/// Index of the nearest-rank percentile p (0..1] in an ascending array of n > 0 values.
fn rank_index(n: usize, p: f64) -> usize {
    let k = (n as f64 * p).ceil();
    (n - 1).min(if k >= 1.0 { k as usize - 1 } else { 0 })
}

/// Mean of the largest max(1, ceil(n * fraction)) values of an ascending array.
fn mean_of_slowest(ascending: &[f32], fraction: f64) -> f64 {
    let n = ascending.len();
    let k = ((n as f64 * fraction).ceil() as usize).clamp(1, n);
    let sum: f64 = ascending[n - k..].iter().map(|&x| f64::from(x)).sum();
    sum / k as f64
}

pub fn summarize_frame_times(frame_times_ms: &[f32]) -> FrameTimeSummary {
    let mut s = FrameTimeSummary::default();
    let mut v: Vec<f32> = Vec::with_capacity(frame_times_ms.len());
    let mut sum = 0.0f64;
    for &x in frame_times_ms {
        if x > 0.0 {
            // also drops NaN
            v.push(x);
            sum += f64::from(x);
        }
    }
    if v.is_empty() {
        return s;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = v.len();
    s.count = n;
    s.avg_ms = sum / n as f64;
    s.min_ms = f64::from(v[0]);
    s.max_ms = f64::from(v[n - 1]);
    s.p50_ms = f64::from(v[rank_index(n, 0.50)]);
    s.p95_ms = f64::from(v[rank_index(n, 0.95)]);
    s.p99_ms = f64::from(v[rank_index(n, 0.99)]);
    let w1 = mean_of_slowest(&v, 0.01);
    let w01 = mean_of_slowest(&v, 0.001);
    s.low1_fps = if w1 > 0.0 { 1000.0 / w1 } else { f64::NAN };
    s.low01_fps = if w01 > 0.0 { 1000.0 / w01 } else { f64::NAN };
    // GQI's time-weighted 1% low: slowest first, until 1 % of the total time is covered.
    let target = sum * 0.01;
    let mut acc = 0.0f64;
    for i in (0..n).rev() {
        acc += f64::from(v[i]);
        if acc >= target || i == 0 {
            s.low1_time_fps = 1000.0 / f64::from(v[i]);
            break;
        }
    }
    let avg_fps = 1000.0 / s.avg_ms;
    if s.low1_time_fps.is_finite() && avg_fps > 0.0 {
        s.gqi = s.low1_time_fps * s.low1_time_fps / (60.0 * avg_fps);
    }
    s
}

/// What the Captures page shows besides the frame-time summary.
#[derive(Debug, Clone, Copy, Default)]
pub struct CaptureStats {
    pub frames: usize,
    pub duration_sec: f64,
    pub avg_fps: f64,
    pub display_fps: f64,
    pub dropped_pct: f64,
    pub times: FrameTimeSummary,
}

pub fn compute_capture_stats(data: &CaptureData) -> CaptureStats {
    let mut s = CaptureStats {
        frames: data.frame_ms.len(),
        times: summarize_frame_times(&data.frame_ms),
        ..Default::default()
    };
    if s.frames == 0 {
        return s;
    }
    if data.time_column.is_empty() {
        for &v in &data.frame_ms {
            if v.is_finite() && v > 0.0 {
                s.duration_sec += f64::from(v) / 1000.0;
            }
        }
    } else {
        s.duration_sec = data.time_sec[data.time_sec.len() - 1] - data.time_sec[0];
    }
    if s.times.count > 0 && s.times.avg_ms > 0.0 {
        s.avg_fps = 1000.0 / s.times.avg_ms;
    }
    if data.has_display {
        let shown = s.frames.saturating_sub(data.dropped_frames);
        if s.duration_sec > 0.0 {
            s.display_fps = shown as f64 / s.duration_sec;
        }
        s.dropped_pct = 100.0 * data.dropped_frames as f64 / s.frames as f64;
    }
    s
}

/// Percent of the frames per bin of `bin_ms`, `max_ms` wide in all; the last bin holds everything above.
pub fn frame_time_histogram(frame_ms: &[f32], bin_ms: f64, max_ms: f64) -> Vec<f64> {
    if !(bin_ms > 0.0) || !(max_ms > 0.0) || !(max_ms / bin_ms).is_finite() {
        return Vec::new();
    }
    const MAX_BINS: f64 = 1000.0;
    let bins = (max_ms / bin_ms - 1e-9).ceil().clamp(1.0, MAX_BINS) as usize;
    let mut h = vec![0.0f64; bins];
    let mut total = 0usize;
    for &v in frame_ms {
        if !v.is_finite() || !(v > 0.0) {
            continue;
        }
        let at = f64::from(v) / bin_ms;
        let i = if at >= (bins - 1) as f64 {
            bins - 1
        } else {
            at as usize
        };
        h[i] += 1.0;
        total += 1;
    }
    if total > 0 {
        for x in h.iter_mut() {
            *x = 100.0 * *x / total as f64;
        }
    }
    h
}

/// Round bin widths (0.25, 0.5, 1, 2, ...): the smallest one that keeps the histogram at 80 bins or
/// fewer over `range_ms`. The steps are at most a factor of two apart, so it ends up with 40-80 bins.
pub fn choose_bin_ms(range_ms: f64) -> f64 {
    if !range_ms.is_finite() || !(range_ms > 0.0) {
        return 1.0;
    }
    const WIDTHS: [f64; 18] = [
        0.01, 0.02, 0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0,
        1000.0, 2000.0, 5000.0,
    ];
    for w in WIDTHS {
        if range_ms / w <= 80.0 {
            return w;
        }
    }
    // Absurd ranges (a corrupt file, or one in the wrong unit): keep going in decades.
    let mut w = 10000.0;
    while range_ms / w > 80.0 {
        w *= 10.0;
    }
    w
}

/// The histogram of a capture: (percent per bin, bin width in ms).
pub fn histogram_of(stats: &CaptureStats, frame_ms: &[f32]) -> (Vec<f64>, f64) {
    // Cover the usual frames: up to 1.5 x p99 (at least 2 x the median), but no further than 4 x the
    // median, so a capture with hitches does not squeeze its normal frames into a few bars at the left
    // (the last bin holds everything above; the page labels it "N+ ms").
    let p50 = stats.times.p50_ms;
    let mut range = (stats.times.p99_ms * 1.5).max(p50 * 2.0);
    if p50 > 0.0 {
        range = range.min(p50 * 4.0);
    }
    let bin = choose_bin_ms(range);
    let bins = (range / bin - 1e-9).ceil().max(1.0);
    (frame_time_histogram(frame_ms, bin, bins * bin), bin)
}

#[cfg(test)]
#[path = "stats_tests.rs"]
mod tests;
