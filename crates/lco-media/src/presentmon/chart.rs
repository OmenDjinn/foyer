//! The frame-time chart: the axis range and ticks of the desktop app's `framechart.cpp` (static view,
//! not following) and the polyline as an SVG path. Pure std. SPDX-License-Identifier: GPL-3.0-only

use serde::{Deserialize, Serialize};

use super::nanf;

/// At most this many points per series are kept (min and max of each stretch, so spikes survive).
pub const MAX_POINTS: usize = 2000;
/// The y range is estimated from at most this many values (like the desktop app).
pub const MAX_Y_SAMPLES: usize = 16384;
/// A line breaks at gaps longer than this many seconds (or 10 x the typical spacing) ...
const MIN_GAP_SECONDS: f64 = 0.5;

/// One line of the chart: what is kept of a capture's frame times (or display times) over time.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SeriesData {
    /// (seconds, ms), decimated to at most `MAX_POINTS`, first and last point always kept.
    pub points: Vec<(f64, f32)>,
    /// The finite y values >= 0 of the whole series (every n-th when it has more than `MAX_Y_SAMPLES`):
    /// the chart's top is the 99.5th percentile of these.
    pub y_sample: Vec<f32>,
    /// x of the first and last point of the undecimated series (NaN when empty).
    #[serde(with = "nanf")]
    pub x_first: f64,
    #[serde(with = "nanf")]
    pub x_last: f64,
    /// Number of points before decimation.
    pub count: usize,
}

impl SeriesData {
    /// From (x, y) points in time order; non-finite ones must already be left out.
    pub fn from_points(all: &[(f64, f32)]) -> SeriesData {
        let n = all.len();
        let stride = (n / MAX_Y_SAMPLES).max(1);
        let y_sample = all
            .iter()
            .step_by(stride)
            .map(|p| p.1)
            .filter(|y| y.is_finite() && *y >= 0.0)
            .collect();
        SeriesData {
            points: decimate(all),
            y_sample,
            x_first: all.first().map_or(f64::NAN, |p| p.0),
            x_last: all.last().map_or(f64::NAN, |p| p.0),
            count: n,
        }
    }
}

/// Keeps the first and last point and, of each stretch in between, the lowest and the highest.
fn decimate(all: &[(f64, f32)]) -> Vec<(f64, f32)> {
    let n = all.len();
    if n <= MAX_POINTS {
        return all.to_vec();
    }
    let buckets = (MAX_POINTS - 2) / 2;
    let inner = &all[1..n - 1];
    let mut out = Vec::with_capacity(MAX_POINTS);
    out.push(all[0]);
    for b in 0..buckets {
        let lo = b * inner.len() / buckets;
        let hi = (b + 1) * inner.len() / buckets;
        if lo >= hi {
            continue;
        }
        let (mut imin, mut imax) = (lo, lo);
        for i in lo..hi {
            if inner[i].1 < inner[imin].1 {
                imin = i;
            }
            if inner[i].1 > inner[imax].1 {
                imax = i;
            }
        }
        if imin == imax {
            out.push(inner[imin]);
        } else if imin < imax {
            out.push(inner[imin]);
            out.push(inner[imax]);
        } else {
            out.push(inner[imax]);
            out.push(inner[imin]);
        }
    }
    out.push(all[n - 1]);
    out
}

/// A "nice" number (1, 2, 2.5, 5 x 10^n) at or above v (the desktop app's steps).
pub fn nice_above(v: f64) -> f64 {
    nice_from(v, &[1.0, 2.0, 2.5, 5.0])
}

/// The same with 3 and 4 as steps too: a steady 60 fps session (16.7 ms) tops at 25, 33 ms at 40, not both at 50.
pub fn nice_above_fine(v: f64) -> f64 {
    nice_from(v, &[1.0, 2.0, 2.5, 3.0, 4.0, 5.0])
}

fn nice_from(v: f64, steps: &[f64]) -> f64 {
    if !(v > 0.0) {
        return 1.0;
    }
    let e = v.log10().floor() - 1.0;
    for k in 0..4 {
        for &m in steps {
            let c = m * 10f64.powf(e + f64::from(k));
            if c >= v * (1.0 - 1e-12) {
                return c;
            }
        }
    }
    10f64.powf(e + 4.0)
}

/// At most 7 round tick values in [lo, hi].
pub fn nice_ticks(lo: f64, hi: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let span = hi - lo;
    if !(span > 0.0) || !span.is_finite() {
        return out;
    }
    let e0 = (span / 8.0).log10().floor();
    for k in 0..3 {
        for m in [1.0, 2.0, 2.5, 5.0] {
            let step = m * 10f64.powf(e0 + f64::from(k));
            let first = (lo / step - 1e-9).ceil();
            let last = (hi / step + 1e-9).floor();
            if last - first + 1.0 > 7.0 {
                continue;
            }
            let mut i = first;
            while i <= last {
                out.push((i * step * 1e9).round() / 1e9 + 0.0);
                i += 1.0;
            }
            return out;
        }
    }
    out
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartRange {
    pub x0: f64,
    pub x1: f64,
    /// The y axis runs from 0 to this.
    pub top: f64,
    pub x_ticks: Vec<f64>,
    pub y_ticks: Vec<f64>,
}

/// The visible range of a chart showing all of `series` (the desktop chart with follow off, no zoom).
pub fn range_of(series: &[&SeriesData]) -> ChartRange {
    range_with(series, false)
}

/// The range the page draws: as the desktop chart, but the top is closer to the line (finer steps, 1.4 x the median),
/// so a steady session does not sit in the bottom third of a tall empty chart. Spikes (the 99.5th percentile) still
/// set the top.
pub fn view_range_of(series: &[&SeriesData]) -> ChartRange {
    range_with(series, true)
}

fn range_with(series: &[&SeriesData], tight: bool) -> ChartRange {
    let (mut x0, mut x1) = (0.0, 1.0);
    let (mut dmin, mut dmax) = (f64::INFINITY, f64::NEG_INFINITY);
    for s in series.iter().filter(|s| s.count > 0) {
        dmin = dmin.min(s.x_first);
        dmax = dmax.max(s.x_last);
    }
    if dmin <= dmax {
        x0 = dmin;
        x1 = if dmax > dmin { dmax } else { dmin + 1.0 };
    }
    let mut sample: Vec<f32> = series
        .iter()
        .flat_map(|s| s.y_sample.iter().copied())
        .collect();
    let top = if sample.is_empty() {
        50.0
    } else {
        sample.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let n = sample.len();
        let mid = n / 2;
        let median = f64::from(sample[mid]);
        let hi_idx = mid.max((0.995 * (n - 1) as f64) as usize);
        let p995 = f64::from(sample[hi_idx]);
        if tight {
            nice_above_fine((p995 * 1.1).max(median * 1.4).max(1.0))
        } else {
            nice_above((p995 * 1.1).max(median * 1.5).max(1.0))
        }
    };
    ChartRange {
        x0,
        x1,
        top,
        x_ticks: nice_ticks(x0, x1),
        y_ticks: nice_ticks(0.0, top),
    }
}

/// The line as an SVG path in a 1000 x 1000 box (y = 0 at the top). It breaks where the data does:
/// a gap longer than 0.5 s, 10 x the typical spacing or 2.5 pixel columns, unless the frame's own
/// length explains it (a long frame is data, not a hole).
pub fn path_of(s: &SeriesData, r: &ChartRange) -> String {
    use std::fmt::Write;
    if s.points.is_empty() || !(r.x1 > r.x0) || !(r.top > 0.0) {
        return String::new();
    }
    let col_seconds = (r.x1 - r.x0) / 1000.0;
    let mut gap = MIN_GAP_SECONDS;
    {
        let stride = (s.points.len() / 256).max(1);
        let mut spacing: Vec<f64> = s
            .points
            .windows(2)
            .step_by(stride)
            .map(|w| w[1].0 - w[0].0)
            .collect();
        if !spacing.is_empty() {
            spacing.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            gap = gap.max(10.0 * spacing[spacing.len() / 2]);
        }
    }
    gap = gap.max(2.5 * col_seconds);
    let mut out = String::with_capacity(s.points.len() * 16);
    let mut prev_x = f64::NAN;
    let mut have = false;
    for &(x, y) in &s.points {
        let y = f64::from(y);
        let dx = x - prev_x;
        let brk = !have || (dx > gap && dx > y * 1.5e-3);
        let px = ((x - r.x0) / (r.x1 - r.x0) * 1000.0).clamp(0.0, 1000.0);
        let py = (1000.0 - y / r.top * 1000.0).clamp(0.0, 1000.0);
        let _ = write!(out, "{}{:.1} {:.1} ", if brk { "M" } else { "L" }, px, py);
        prev_x = x;
        have = true;
    }
    out.truncate(out.trim_end().len());
    out
}

#[cfg(test)]
#[path = "chart_tests.rs"]
mod tests;
