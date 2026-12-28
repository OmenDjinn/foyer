//! PresentMon for Linux: reading its captures, judging them, and running its recorder.
//!
//! This is a port of the desktop app's analysis (presentmon-linux `src/gui/backend` and
//! `src/metrics`), so a capture shows the same numbers and texts here as on its Captures page:
//!
//! * `csv`: the capture file reader, `stats`: frame-time statistics, `vrr`: the VRR readout,
//! * `texts`: Fmt.qml and the page's strings, `chart`: axis ranges and the polyline,
//! * `library`: the capture folder, the session index and the trash,
//! * `recorder`: the `presentmon capture` child process, `env`: the layer's environment variables.
//!
//! No Slint types in here. SPDX-License-Identifier: GPL-3.0-only

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

pub mod chart;
pub mod csv;
pub mod env;
pub mod library;
pub mod recorder;
pub mod stats;
pub mod texts;
pub mod vrr;

use chart::SeriesData;

/// serde for an f64 that may be NaN: JSON has no NaN, so it is written as null and read back as NaN.
pub(crate) mod nanf {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
        if v.is_finite() {
            s.serialize_f64(*v)
        } else {
            s.serialize_none()
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
        Ok(Option::<f64>::deserialize(d)?.unwrap_or(f64::NAN))
    }
}

/// Everything the views need from one capture, already reduced (and cheap to cache as JSON).
/// NaN means "not available", as in the desktop app.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Analysis {
    pub application: String,
    pub runtime: String,
    pub present_mode: String,
    pub frame_column: String,
    pub warnings: Vec<String>,

    pub frames: usize,
    #[serde(with = "nanf")]
    pub duration_s: f64,
    #[serde(with = "nanf")]
    pub avg_fps: f64,
    #[serde(with = "nanf")]
    pub avg_ms: f64,
    #[serde(with = "nanf")]
    pub min_ms: f64,
    #[serde(with = "nanf")]
    pub max_ms: f64,
    #[serde(with = "nanf")]
    pub median_ms: f64,
    #[serde(with = "nanf")]
    pub p95_ms: f64,
    #[serde(with = "nanf")]
    pub p99_ms: f64,
    #[serde(with = "nanf")]
    pub low1_fps: f64,
    #[serde(with = "nanf")]
    pub low01_fps: f64,
    #[serde(with = "nanf")]
    pub gqi: f64,
    pub has_display: bool,
    #[serde(with = "nanf")]
    pub display_fps: f64,
    #[serde(with = "nanf")]
    pub dropped_pct: f64,

    /// The VRR panel's inputs (a capture is judged as if VRR were on, over the whole recording).
    #[serde(with = "nanf")]
    pub vrr_hz: f64,
    #[serde(with = "nanf")]
    pub vrr_swing_hz: f64,
    #[serde(with = "nanf")]
    pub vrr_low_hz: f64,
    #[serde(with = "nanf")]
    pub vrr_high_hz: f64,
    /// The panel's lowest VRR rate: unknown for a capture.
    #[serde(with = "nanf")]
    pub vrr_min_hz: f64,
    /// The screen's refresh rate when the recording shows it (fixed refresh), else NaN.
    #[serde(with = "nanf")]
    pub vrr_max_hz: f64,
    #[serde(with = "nanf")]
    pub vrr_uneven_pct: f64,
    /// -1 none, 0 fine, 1 worth a look, 2 bad.
    pub vrr_severity: i32,
    pub vrr_state: String,
    pub vrr_verdict: String,
    pub vrr_cause: String,
    pub vrr_detail: String,

    /// Percent of the frames per bin, and the bin width.
    pub histogram: Vec<f64>,
    #[serde(with = "nanf")]
    pub histogram_bin_ms: f64,

    /// Frame times (between presents) and display times (between display changes) over time.
    pub frame_series: SeriesData,
    pub display_series: SeriesData,
}

/// Reads and judges a capture file.
pub fn analyse(path: &Path) -> Result<Analysis, String> {
    analyse_for(path, &[])
}

/// `analyse` for the rows of the game's own `pids` (every row when empty).
pub fn analyse_for(path: &Path, pids: &[u32]) -> Result<Analysis, String> {
    analyse_data(&csv::read_capture_csv_for(path, pids)?)
}

/// What `analyse` does after reading: the numbers of `CaptureAnalysis::loadOrThrow`.
pub fn analyse_data(data: &csv::CaptureData) -> Result<Analysis, String> {
    let st = stats::compute_capture_stats(data);
    if st.times.count == 0 {
        return Err("The file has no usable frame times".to_string());
    }
    // The VRR readout needs display times; a capture without them keeps the "no data" readout.
    let readout = if data.has_display {
        let frames: Vec<vrr::VrrFrame> = data
            .frame_ms
            .iter()
            .zip(&data.display_ms)
            .map(|(&p, &d)| vrr::VrrFrame {
                present_ms: p,
                display_ms: d,
                tears: false,
            })
            .collect();
        vrr::analyze_vrr(
            &frames,
            &vrr::VrrContext::default(),
            &vrr::VrrOptions::default(),
        )
    } else {
        vrr::VrrReadout::default()
    };
    let (histogram, histogram_bin_ms) = stats::histogram_of(&st, &data.frame_ms);

    let mut frame_points: Vec<(f64, f32)> = data
        .frame_ms
        .iter()
        .zip(&data.time_sec)
        .filter(|(f, _)| f.is_finite())
        .map(|(&f, &t)| (t, f))
        .collect();
    let mut display_points: Vec<(f64, f32)> = if data.has_display {
        data.display_ms
            .iter()
            .zip(&data.time_sec)
            .filter(|(d, _)| d.is_finite())
            .map(|(&d, &t)| (t, d))
            .collect()
    } else {
        Vec::new()
    };

    // The chart sorts its points by time (stable), as the desktop app's FrameSeries does; a time that
    // is NaN has no place on the axis.
    for pts in [&mut frame_points, &mut display_points] {
        pts.retain(|p| !p.0.is_nan());
        if !pts.windows(2).all(|w| w[0].0 <= w[1].0) {
            pts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        }
    }

    let no_data = readout.state == vrr::VrrState::NoData;
    Ok(Analysis {
        application: data.application.clone(),
        runtime: data.runtime.clone(),
        present_mode: data.present_mode.clone(),
        frame_column: data.frame_column.clone(),
        warnings: data.warnings.clone(),
        frames: st.frames,
        duration_s: st.duration_sec,
        avg_fps: st.avg_fps,
        avg_ms: st.times.avg_ms,
        min_ms: st.times.min_ms,
        max_ms: st.times.max_ms,
        median_ms: st.times.p50_ms,
        p95_ms: st.times.p95_ms,
        p99_ms: st.times.p99_ms,
        low1_fps: st.times.low1_fps,
        low01_fps: st.times.low01_fps,
        gqi: st.times.gqi,
        has_display: data.has_display,
        display_fps: if data.has_display {
            st.display_fps
        } else {
            f64::NAN
        },
        dropped_pct: if data.has_display {
            st.dropped_pct
        } else {
            f64::NAN
        },
        vrr_hz: if readout.state == vrr::VrrState::Off {
            readout.hz
        } else {
            readout.median_hz
        },
        vrr_swing_hz: readout.swing_hz,
        vrr_low_hz: readout.low_hz,
        vrr_high_hz: readout.high_hz,
        vrr_min_hz: f64::NAN,
        vrr_max_hz: readout.refresh_hz,
        vrr_uneven_pct: if no_data {
            f64::NAN
        } else {
            readout.uneven_pct
        },
        vrr_severity: vrr::stability_severity(readout.stability),
        vrr_state: vrr::state_label(readout.state).to_string(),
        vrr_verdict: vrr::stability_label(readout.stability).to_string(),
        vrr_cause: vrr::cause_label(readout.cause).to_string(),
        vrr_detail: vrr::vrr_detail_text(&readout),
        histogram,
        histogram_bin_ms,
        frame_series: SeriesData::from_points(&frame_points),
        display_series: SeriesData::from_points(&display_points),
    })
}

// ---------------------------------------------------------------- the cache

/// Bump when `Analysis` or what it holds changes meaning: old cache files are then never read.
const CACHE_VERSION: u32 = 1;

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

pub(crate) fn data_home() -> PathBuf {
    env_dir("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share"))
}

pub(crate) fn config_home() -> PathBuf {
    env_dir("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config"))
}

fn cache_home() -> PathBuf {
    env_dir("XDG_CACHE_HOME").unwrap_or_else(|| home().join(".cache"))
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// `analyse` through the cache `~/.cache/lutris-console/presentmon/<hash>.json`, keyed by the file's
/// path, size and modification time. A cache file that cannot be read is recomputed and rewritten.
pub fn analyse_cached(path: &Path) -> Result<Analysis, String> {
    analyse_cached_for(path, &[])
}

/// `analyse_cached` for the rows of the game's own `pids` (the pids are part of the cache key).
pub fn analyse_cached_for(path: &Path, pids: &[u32]) -> Result<Analysis, String> {
    analyse_cached_in_for(&cache_home().join("lutris-console/presentmon"), path, pids)
}

pub fn analyse_cached_in(cache_dir: &Path, path: &Path) -> Result<Analysis, String> {
    analyse_cached_in_for(cache_dir, path, &[])
}

pub fn analyse_cached_in_for(
    cache_dir: &Path,
    path: &Path,
    pids: &[u32],
) -> Result<Analysis, String> {
    let meta = std::fs::metadata(path).map_err(|_| format!("Cannot open {}", path.display()))?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    let mut key = format!(
        "{CACHE_VERSION}\0{}\0{}\0{}",
        path.display(),
        meta.len(),
        mtime
    );
    if !pids.is_empty() {
        key += &format!("\0{pids:?}");
    }
    let file = cache_dir.join(format!("{:016x}.json", fnv1a(key.as_bytes())));
    if let Ok(bytes) = std::fs::read(&file) {
        if let Ok(a) = serde_json::from_slice::<Analysis>(&bytes) {
            return Ok(a);
        }
    }
    let a = analyse_for(path, pids)?;
    if let Ok(json) = serde_json::to_vec(&a) {
        // best effort: a cache that cannot be written only costs the next open
        let _ = std::fs::create_dir_all(cache_dir);
        let tmp = file.with_extension(format!("json.{}.tmp", std::process::id()));
        if std::fs::write(&tmp, json).is_ok() && std::fs::rename(&tmp, &file).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
    Ok(a)
}

// ---------------------------------------------------------------- the tool and the folder

fn is_executable_file(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

/// `~/.local/bin/presentmon`, else the first `presentmon` on PATH.
pub fn presentmon_bin() -> Option<PathBuf> {
    presentmon_bin_in(
        &home().join(".local/bin"),
        std::env::var_os("PATH").as_deref(),
    )
}

/// The first executable file called `presentmon` in `home_bin`, else in the `path` folders.
/// A file without the execute bit is skipped.
pub fn presentmon_bin_in(home_bin: &Path, path: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    let own = home_bin.join("presentmon");
    if is_executable_file(&own) {
        return Some(own);
    }
    std::env::split_paths(path?)
        .map(|d| d.join("presentmon"))
        .find(|p| is_executable_file(p))
}

/// Does one of `dirs` hold the Vulkan layer's manifest?
pub fn layer_installed_in(dirs: &[PathBuf]) -> bool {
    dirs.iter()
        .any(|d| d.join("VkLayer_presentmon.json").is_file())
}

/// Is the layer's manifest in one of the implicit-layer folders the Vulkan loader reads?
pub fn layer_installed() -> bool {
    let mut dirs = vec![data_home().join("vulkan/implicit_layer.d")];
    let xdg = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
    let xdg = if xdg.is_empty() {
        "/usr/local/share:/usr/share".to_string()
    } else {
        xdg
    };
    for d in xdg.split(':').filter(|d| !d.is_empty()) {
        dirs.push(Path::new(d).join("vulkan/implicit_layer.d"));
    }
    dirs.push(PathBuf::from("/usr/share/vulkan/implicit_layer.d"));
    dirs.push(PathBuf::from("/etc/vulkan/implicit_layer.d"));
    layer_installed_in(&dirs)
}

/// The value of `key` in the `[General]` group of a Qt settings (INI) file.
/// Qt's INI escapes in a value: `\\`, `\n`, `\t`, `\xHHHH` (hex, UTF-16 unit).
fn qt_unescape(v: &str) -> String {
    let c: Vec<char> = v.chars().collect();
    let mut out = String::new();
    let mut units: Vec<u16> = Vec::new();
    let flush = |units: &mut Vec<u16>, out: &mut String| {
        if !units.is_empty() {
            out.push_str(&String::from_utf16_lossy(units));
            units.clear();
        }
    };
    let mut i = 0;
    while i < c.len() {
        if c[i] == '\\' && i + 1 < c.len() {
            match c[i + 1] {
                'x' => {
                    let mut j = i + 2;
                    let mut n: u32 = 0;
                    while j < c.len() && j < i + 6 && c[j].is_ascii_hexdigit() {
                        n = n * 16 + c[j].to_digit(16).unwrap();
                        j += 1;
                    }
                    if j > i + 2 {
                        units.push(n as u16);
                        i = j;
                        continue;
                    }
                }
                _ => {}
            }
            flush(&mut units, &mut out);
            match c[i + 1] {
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                '"' => out.push('"'),
                o => {
                    out.push('\\');
                    out.push(o);
                }
            }
            i += 2;
            continue;
        }
        flush(&mut units, &mut out);
        out.push(c[i]);
        i += 1;
    }
    flush(&mut units, &mut out);
    out
}

fn ini_general(text: &str, key: &str) -> Option<String> {
    let mut in_general = false;
    for line in text.lines() {
        let line = line.trim();
        if let Some(group) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            // Qt writes the General group as "%General"
            in_general = group == "General" || group == "%General";
            continue;
        }
        if !in_general {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == key {
                let v = v.trim();
                let v = v
                    .strip_prefix('"')
                    .and_then(|x| x.strip_suffix('"'))
                    .unwrap_or(v);
                return Some(qt_unescape(v));
            }
        }
    }
    None
}

/// The user's Documents folder (`XDG_DOCUMENTS_DIR` of user-dirs.dirs), else `~/Documents`.
fn documents_dir() -> PathBuf {
    let h = home();
    if let Ok(text) = std::fs::read_to_string(config_home().join("user-dirs.dirs")) {
        for line in text.lines() {
            if let Some(v) = line.trim().strip_prefix("XDG_DOCUMENTS_DIR=") {
                let v = v.trim().trim_matches('"');
                let v = match v.strip_prefix("$HOME") {
                    Some(rest) => format!("{}{}", h.display(), rest),
                    None => v.to_string(),
                };
                if v.starts_with('/') {
                    return PathBuf::from(v);
                }
            }
        }
    }
    h.join("Documents")
}

/// Where the desktop app keeps its captures (QSettings of organisation "presentmon-linux", application
/// "presentmon-gui", key `captureFolder`); empty or unset means `<Documents>/PresentMon`.
pub fn capture_folder() -> PathBuf {
    capture_folder_from(&config_home().join("presentmon-linux/presentmon-gui.conf"))
}

pub fn capture_folder_from(conf: &Path) -> PathBuf {
    if let Ok(text) = std::fs::read_to_string(conf) {
        if let Some(v) = ini_general(&text, "captureFolder") {
            if !v.is_empty() {
                return PathBuf::from(v);
            }
        }
    }
    documents_dir().join("PresentMon")
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
