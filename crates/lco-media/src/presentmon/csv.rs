//! Reads a PresentMon capture CSV: a port of the desktop app's `csvreader.cpp`, with the same column
//! preferences, units, warnings and error texts. Pure std. SPDX-License-Identifier: GPL-3.0-only

/// Everything read from one capture file, for the swap chain that has the most rows.
#[derive(Debug, Clone, Default)]
pub struct CaptureData {
    /// The frame column as written in the file ("MsBetweenPresents", "FrameTime" or "MsBetweenAppStart").
    pub frame_column: String,
    /// The time column as written, empty when there is none or it is unusable (times are then cumulative).
    pub time_column: String,
    pub application: String,
    pub runtime: String,
    pub present_mode: String,
    /// Per frame; NaN = unknown. f32 like the desktop app (the numbers must match to the digit).
    pub frame_ms: Vec<f32>,
    /// Time since the previous screen update, per frame; NaN = not displayed.
    pub display_ms: Vec<f32>,
    /// Seconds since the first frame, per frame.
    pub time_sec: Vec<f64>,
    pub has_display: bool,
    pub dropped_frames: usize,
    pub process_count: usize,
    pub swapchain_count: usize,
    pub warnings: Vec<String>,
}

/// A frame or display time over an hour is not one: a damaged file, or one in another unit.
const MAX_FRAME_MS: f64 = 3600.0 * 1000.0;

/// Splits CSV text into records. Quoted fields may contain commas, doubled quotes and line breaks;
/// LF, CR and CRLF end a record. Blank lines are skipped.
struct CsvParser<'a> {
    s: &'a [u8],
    pos: usize,
}

impl<'a> CsvParser<'a> {
    fn new(s: &'a [u8]) -> Self {
        let pos = if s.starts_with(&[0xEF, 0xBB, 0xBF]) {
            3
        } else {
            0
        };
        CsvParser { s, pos }
    }

    /// False at the end of the text. `fields` is reused between calls.
    fn next(&mut self, fields: &mut Vec<Vec<u8>>) -> bool {
        loop {
            if self.pos >= self.s.len() {
                return false;
            }
            let mut n = 1usize;
            if fields.is_empty() {
                fields.push(Vec::new());
            }
            fields[0].clear();
            let mut quoted = false;
            let mut any = false;
            while self.pos < self.s.len() {
                let c = self.s[self.pos];
                self.pos += 1;
                if quoted {
                    if c == b'"' {
                        if self.pos < self.s.len() && self.s[self.pos] == b'"' {
                            fields[n - 1].push(b'"');
                            self.pos += 1;
                        } else {
                            quoted = false;
                        }
                    } else {
                        fields[n - 1].push(c);
                    }
                    continue;
                }
                // The terminator itself must not count, or a blank line would look like content.
                if c == b'\n' {
                    break;
                }
                if c == b'\r' {
                    if self.pos < self.s.len() && self.s[self.pos] == b'\n' {
                        self.pos += 1;
                    }
                    break;
                }
                any = true;
                if c == b'"' {
                    quoted = true;
                } else if c == b',' {
                    if n == fields.len() {
                        fields.push(Vec::new());
                    }
                    fields[n].clear();
                    n += 1;
                } else {
                    fields[n - 1].push(c);
                }
            }
            if !any && n == 1 && fields[0].is_empty() {
                continue; // blank line
            }
            fields.truncate(n);
            return true;
        }
    }
}

fn text(b: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(b)
}

fn is_na(s: &str) -> bool {
    s.is_empty() || s == "NA" || s == "N/A" || s == "na"
}

/// f64 -> f32 without an infinity: 1e50 is not a frame time.
fn to_float(v: f64) -> f32 {
    if !v.is_finite() || v.abs() > f64::from(f32::MAX) {
        f32::NAN
    } else {
        v as f32
    }
}

/// C `strtod` on its longest valid prefix (leading whitespace, sign, digits, fraction, exponent). Hex
/// floats, "inf" and "nan" are not read: the first never occurs in a capture and the others are NaN
/// here anyway.
fn strtod_prefix(s: &str) -> f64 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        i += 1;
    }
    let start = i;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let mut digits = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
        digits += 1;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return f64::NAN;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        let ds = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j > ds {
            i = j;
        }
    }
    s[start..i].parse::<f64>().unwrap_or(f64::NAN)
}

/// A number cell: "", "NA", "N/A" and "na" are NaN, a full match parses as is, otherwise the longest
/// numeric prefix counts ("12abc" is 12). Never an infinity.
pub fn parse_number(s: &str) -> f64 {
    if is_na(s) {
        return f64::NAN;
    }
    let v = match s.parse::<f64>() {
        Ok(v) => v,
        Err(_) => strtod_prefix(s),
    };
    if v.is_finite() { v } else { f64::NAN }
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's algorithm).
pub(crate) fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u32;
    let mm = if m > 2 {
        m.wrapping_sub(3)
    } else {
        m.wrapping_add(9)
    };
    let doy = (153u32.wrapping_mul(mm).wrapping_add(2)) / 5 + d.wrapping_sub(1);
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + i64::from(doe) - 719468
}

/// `%u` of sscanf: leading whitespace, optional sign (a minus wraps like strtoul), digits.
fn scan_uint(b: &[u8], i: &mut usize) -> Option<u32> {
    while *i < b.len() && matches!(b[*i], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        *i += 1;
    }
    let mut neg = false;
    if *i < b.len() && (b[*i] == b'+' || b[*i] == b'-') {
        neg = b[*i] == b'-';
        *i += 1;
    }
    let ds = *i;
    let mut v: u64 = 0;
    while *i < b.len() && b[*i].is_ascii_digit() {
        v = v.saturating_mul(10).saturating_add(u64::from(b[*i] - b'0'));
        *i += 1;
    }
    if *i == ds {
        return None;
    }
    let v = v.min(u64::from(u32::MAX)) as u32;
    Some(if neg { v.wrapping_neg() } else { v })
}

fn expect(b: &[u8], i: &mut usize, c: u8) -> bool {
    if *i < b.len() && b[*i] == c {
        *i += 1;
        true
    } else {
        false
    }
}

/// "2024-5-3 14:05:09.123456789" (our writer) or the same with zero padding (Intel's), as seconds
/// since the epoch; NaN when it does not read as all six numbers.
fn parse_date_time(s: &str) -> f64 {
    let b = s.as_bytes();
    let mut i = 0;
    let Some(y) = scan_uint(b, &mut i) else {
        return f64::NAN;
    };
    if !expect(b, &mut i, b'-') {
        return f64::NAN;
    }
    let Some(mo) = scan_uint(b, &mut i) else {
        return f64::NAN;
    };
    if !expect(b, &mut i, b'-') {
        return f64::NAN;
    }
    let Some(d) = scan_uint(b, &mut i) else {
        return f64::NAN;
    };
    // A space in a scanf format matches any amount of white space, none included.
    while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        i += 1;
    }
    let Some(h) = scan_uint(b, &mut i) else {
        return f64::NAN;
    };
    if !expect(b, &mut i, b':') {
        return f64::NAN;
    }
    let Some(mi) = scan_uint(b, &mut i) else {
        return f64::NAN;
    };
    if !expect(b, &mut i, b':') {
        return f64::NAN;
    }
    let sec = strtod_prefix(&s[i..]);
    if sec.is_nan() {
        return f64::NAN;
    }
    days_from_civil(i64::from(y), mo, d) as f64 * 86400.0
        + f64::from(h) * 3600.0
        + f64::from(mi) * 60.0
        + sec
}

#[derive(Clone, Copy, PartialEq)]
enum TimeKind {
    Seconds,
    Millis,
    Ticks,
    DateTime,
}

/// In order of preference. Ticks: our writer emits CLOCK_MONOTONIC nanoseconds under the "QPC" names,
/// Intel's files hold QueryPerformanceCounter ticks (usually 10 MHz); both are resolved against the
/// frame times. The "...QPCTime" columns are milliseconds in our writer.
const TIME_COLUMNS: [(&str, TimeKind); 11] = [
    ("timeinseconds", TimeKind::Seconds),
    ("timeinms", TimeKind::Millis),
    ("cpustarttime", TimeKind::Millis),
    ("cpustarttimeinms", TimeKind::Millis),
    ("timeinqpc", TimeKind::Ticks),
    ("cpustartqpc", TimeKind::Ticks),
    ("cpustartqpctime", TimeKind::Millis),
    ("cpustartqpctimeinms", TimeKind::Millis),
    ("qpctime", TimeKind::Ticks),
    ("timeindatetime", TimeKind::DateTime),
    ("cpustartdatetime", TimeKind::DateTime),
];

fn nominal_units_per_second(k: TimeKind) -> f64 {
    match k {
        TimeKind::Seconds => 1.0,
        TimeKind::Millis => 1e3,
        TimeKind::Ticks => 1e9,
        TimeKind::DateTime => 1.0,
    }
}

struct Row {
    group: u32,
    runtime: u32,
    mode: u32,
    frame: f32,
    display: f32,
    /// -1 no Dropped column, else 0 / 1
    dropped_flag: i8,
    time: f64,
}

struct Group {
    key: String,
    application: String,
    pid: String,
    rows: usize,
}

/// Interns strings into small ints (runtime and present mode names), in order of first sight.
#[derive(Default)]
struct Interner {
    ids: std::collections::HashMap<String, u32>,
    names: Vec<String>,
}

impl Interner {
    fn get(&mut self, s: &str) -> u32 {
        if let Some(&id) = self.ids.get(s) {
            return id;
        }
        let id = self.names.len() as u32;
        self.ids.insert(s.to_string(), id);
        self.names.push(s.to_string());
        id
    }
}

/// Parses the text of a capture. The error texts are the desktop app's.
pub fn parse_capture_csv(data: &[u8]) -> Result<CaptureData, String> {
    parse_capture_csv_for(data, &[])
}

/// As `parse_capture_csv`, but only the rows of the processes in `pids` count (a recording holds every
/// layered process of the machine). No pids, or none of them in the file: every row, as before.
pub fn parse_capture_csv_for(data: &[u8], pids: &[u32]) -> Result<CaptureData, String> {
    use std::collections::{BTreeSet, HashMap};

    let mut out = CaptureData::default();
    let mut parser = CsvParser::new(data);
    let mut f: Vec<Vec<u8>> = Vec::new();
    if !parser.next(&mut f) {
        return Err("The file is empty".to_string());
    }
    let header_fields = f.len();
    // First occurrence wins, like `emplace`.
    let mut cols: HashMap<String, i64> = HashMap::new();
    let mut spelling: HashMap<String, String> = HashMap::new();
    for (i, cell) in f.iter().enumerate() {
        let raw = text(cell).into_owned();
        let l = raw.to_ascii_lowercase();
        cols.entry(l.clone()).or_insert(i as i64);
        spelling.entry(l).or_insert(raw);
    }
    let find = |name: &str| -> i64 { cols.get(name).copied().unwrap_or(-1) };

    // Frame time: MsBetweenPresents, then FrameTime, then MsBetweenAppStart.
    let mut frame_col = -1;
    for n in ["msbetweenpresents", "frametime", "msbetweenappstart"] {
        frame_col = find(n);
        if frame_col >= 0 {
            out.frame_column = spelling[n].clone();
            break;
        }
    }
    if frame_col < 0 {
        return Err(
            "No frame time column (MsBetweenPresents, FrameTime or MsBetweenAppStart) in this file"
                .to_string(),
        );
    }

    let mut time_col = -1;
    let mut time_kind = TimeKind::Seconds;
    for (name, kind) in TIME_COLUMNS {
        time_col = find(name);
        if time_col >= 0 {
            time_kind = kind;
            out.time_column = spelling[name].clone();
            break;
        }
    }

    // Display: MsBetweenDisplayChange, else derived from the v2 DisplayedTime.
    let mut display_col = find("msbetweendisplaychange");
    let mut display_is_v2 = false;
    if display_col < 0 {
        display_col = find("displayedtime");
        display_is_v2 = display_col >= 0;
    }
    let dropped_col = find("dropped");
    let pid_col = find("processid");
    let chain_col = find("swapchainaddress");
    let mut runtime_col = find("presentruntime");
    if runtime_col < 0 {
        runtime_col = find("runtime");
    }
    let mode_col = find("presentmode");
    let app_col = find("application");

    let mut groups: Vec<Group> = Vec::new();
    let mut group_ids: HashMap<String, u32> = HashMap::new();
    let mut rows: Vec<Row> = Vec::new();
    // rows of processes that are not the game's
    let mut foreign = 0usize;
    let mut runtimes = Interner::default();
    let mut modes = Interner::default();

    let cell = |f: &Vec<Vec<u8>>, col: i64| -> String {
        if col >= 0 && (col as usize) < f.len() {
            text(&f[col as usize]).into_owned()
        } else {
            String::new()
        }
    };

    while parser.next(&mut f) {
        if f.len() < header_fields {
            continue; // truncated row (e.g. a capture cut mid-line): not a frame, and no swap chain of its own
        }
        let pid = cell(&f, pid_col);
        if !pids.is_empty() && pid_col >= 0 {
            match pid.trim().parse::<u32>() {
                Ok(p) if pids.contains(&p) => {}
                _ => {
                    foreign += 1;
                    continue;
                }
            }
        }
        let key = format!("{}/{}", pid, cell(&f, chain_col));
        let gid = match group_ids.get(&key) {
            Some(&g) => g,
            None => {
                let g = groups.len() as u32;
                group_ids.insert(key.clone(), g);
                groups.push(Group {
                    key,
                    application: cell(&f, app_col),
                    pid,
                    rows: 0,
                });
                g
            }
        };
        groups[gid as usize].rows += 1;

        let runtime = if runtime_col >= 0 {
            runtimes.get(&cell(&f, runtime_col))
        } else {
            0
        };
        let mode = if mode_col >= 0 {
            modes.get(&cell(&f, mode_col))
        } else {
            0
        };
        let frame = to_float(parse_number(&cell(&f, frame_col)));
        let display = if display_col >= 0 {
            to_float(parse_number(&cell(&f, display_col)))
        } else {
            f32::NAN
        };
        let dropped_flag = if dropped_col >= 0 {
            if parse_number(&cell(&f, dropped_col)) > 0.5 {
                1
            } else {
                0
            }
        } else {
            -1
        };
        let time = if time_col >= 0 {
            let c = cell(&f, time_col);
            if time_kind == TimeKind::DateTime {
                parse_date_time(&c)
            } else {
                parse_number(&c)
            }
        } else {
            f64::NAN
        };
        rows.push(Row {
            group: gid,
            runtime,
            mode,
            frame,
            display,
            dropped_flag,
            time,
        });
    }
    if rows.is_empty() && foreign > 0 {
        // none of the pids we knew appears: they were wrong (a helper's, or reused), the file is still the game's
        return parse_capture_csv_for(data, &[]);
    }
    if rows.is_empty() {
        return Err("The file has no data rows".to_string());
    }

    // The group with the most rows (the first one on a tie).
    let mut best = 0usize;
    for i in 1..groups.len() {
        if groups[i].rows > groups[best].rows {
            best = i;
        }
    }
    {
        let pids: BTreeSet<&str> = groups.iter().map(|g| g.pid.as_str()).collect();
        out.process_count = pids.len();
        out.swapchain_count = groups.len();
        if groups.len() > 1 {
            let b = &groups[best];
            let mut w = format!("The file has {} swap chains", groups.len());
            if pids.len() > 1 {
                w += &format!(" from {} processes", pids.len());
            }
            let chain = b.key.split_once('/').map(|(_, c)| c).unwrap_or("");
            w += &format!(
                "; only {} (PID {}, swap chain {}, {} rows) is shown. Skipped:",
                if b.application.is_empty() {
                    format!("process {}", b.pid)
                } else {
                    b.application.clone()
                },
                b.pid,
                chain,
                b.rows
            );
            let mut listed = 0;
            for (i, g) in groups.iter().enumerate() {
                if i == best {
                    continue;
                }
                if listed < 5 {
                    w += &format!(
                        " {} (PID {}, {} rows);",
                        if g.application.is_empty() {
                            "?"
                        } else {
                            g.application.as_str()
                        },
                        g.pid,
                        g.rows
                    );
                }
                listed += 1;
            }
            if groups.len() - 1 > 5 {
                w += &format!(" and {} more.", groups.len() - 6);
            }
            out.warnings.push(w);
        }
    }
    out.application = groups[best].application.clone();

    rows.retain(|r| r.group as usize == best);
    let n = rows.len();

    {
        let mut absurd = 0usize;
        for r in rows.iter_mut() {
            for v in [&mut r.frame, &mut r.display] {
                if v.is_finite() && f64::from(*v).abs() > MAX_FRAME_MS {
                    *v = f32::NAN;
                    absurd += 1;
                }
            }
        }
        if absurd > 0 {
            out.warnings.push(format!(
                "{}{} over one hour {} ignored: the file may be damaged, or not in milliseconds.",
                absurd,
                if absurd == 1 {
                    " frame or display time"
                } else {
                    " frame or display times"
                },
                if absurd == 1 { "was" } else { "were" }
            ));
        }
    }

    // Most common runtime / present mode (the first one on a tie).
    let most_common = |use_runtime: bool, names: &[String]| -> String {
        if names.is_empty() {
            return String::new();
        }
        let mut counts = vec![0usize; names.len()];
        for r in &rows {
            counts[if use_runtime { r.runtime } else { r.mode } as usize] += 1;
        }
        let mut best_id = 0;
        for (i, &c) in counts.iter().enumerate() {
            if c > counts[best_id] {
                best_id = i;
            }
        }
        names[best_id].clone()
    };
    out.runtime = most_common(true, &runtimes.names);
    out.present_mode = most_common(false, &modes.names);

    out.frame_ms = rows.iter().map(|r| r.frame).collect();
    let frame_sum_ms: f64 = rows
        .iter()
        .filter(|r| r.frame.is_finite() && r.frame > 0.0)
        .map(|r| f64::from(r.frame))
        .sum();

    // ---- Time axis ----
    out.time_sec = vec![0.0; n];
    let mut have_time = time_col >= 0;
    if have_time {
        let valid = rows.iter().filter(|r| r.time.is_finite()).count();
        have_time = valid >= (n / 2).max(2);
    }
    if have_time {
        let mut units_per_sec = nominal_units_per_second(time_kind);
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for r in &rows {
            if r.time.is_finite() {
                lo = lo.min(r.time);
                hi = hi.max(r.time);
            }
        }
        // The unit of a time column is not always what its name says: QPC ticks are nanoseconds in
        // our files but 10 MHz in Intel's, and our writer labels some millisecond columns "seconds".
        // The frame times give the real duration, so when the nominal unit is far off, take the
        // unit whose span fits them best.
        let expected_sec = frame_sum_ms / 1000.0;
        if time_kind != TimeKind::DateTime && n >= 10 && expected_sec > 0.0 && hi > lo {
            let off = |ups: f64| ((hi - lo) / ups / expected_sec).ln().abs();
            if off(units_per_sec) > 3.0f64.ln() {
                let mut best_ups = units_per_sec;
                for ups in [1.0, 1e3, 1e6, 1e7, 1e9] {
                    if off(ups) < off(best_ups) {
                        best_ups = ups;
                    }
                }
                units_per_sec = best_ups;
            }
        }
        let mut prev = f64::NAN;
        let mut prev_frame_ms = 0.0;
        for (i, r) in rows.iter().enumerate() {
            let mut t = if r.time.is_finite() {
                (r.time - lo) / units_per_sec
            } else {
                f64::NAN
            };
            if !t.is_finite() {
                // NA in the time column: continue from the previous row
                t = if prev.is_finite() {
                    prev + prev_frame_ms / 1000.0
                } else {
                    0.0
                };
            }
            out.time_sec[i] = t;
            prev = t;
            prev_frame_ms = if r.frame.is_finite() {
                f64::from(r.frame)
            } else {
                0.0
            };
        }
    } else {
        out.time_column.clear(); // cumulative frame times
        let mut t = 0.0;
        for (i, r) in rows.iter().enumerate() {
            out.time_sec[i] = t;
            if r.frame.is_finite() && r.frame > 0.0 {
                t += f64::from(r.frame) / 1000.0;
            }
        }
    }

    // ---- Display ----
    out.display_ms = vec![f32::NAN; n];
    let shown = |r: &Row| r.display.is_finite() && r.display > 0.0;
    if display_col >= 0 {
        if !display_is_v2 {
            for (i, r) in rows.iter().enumerate() {
                if shown(r) {
                    out.display_ms[i] = r.display;
                }
            }
        } else {
            // v2 DisplayedTime(i) is how long frame i stayed on screen, i.e. the time from its
            // display change to the next one. MsBetweenDisplayChange(i) is the time since the
            // previous displayed frame changed the screen: the previous displayed row's DisplayedTime.
            let mut prev_shown = f32::NAN;
            for (i, r) in rows.iter().enumerate() {
                if !shown(r) {
                    continue; // not displayed
                }
                out.display_ms[i] = prev_shown;
                prev_shown = r.display;
            }
        }
        out.has_display = rows.iter().any(|r| shown(r));
    }
    if out.has_display {
        for r in &rows {
            let dropped = if r.dropped_flag >= 0 {
                r.dropped_flag == 1
            } else {
                !shown(r)
            };
            out.dropped_frames += usize::from(dropped);
        }
    } else if dropped_col >= 0 {
        // No display values at all, but an explicit Dropped column.
        out.dropped_frames = rows.iter().filter(|r| r.dropped_flag == 1).count();
        out.has_display = out.dropped_frames > 0;
    }
    Ok(out)
}

/// Reads and parses a capture file.
pub fn read_capture_csv(path: &std::path::Path) -> Result<CaptureData, String> {
    read_capture_csv_for(path, &[])
}

/// `read_capture_csv` for the rows of `pids` (all rows when empty).
pub fn read_capture_csv_for(path: &std::path::Path, pids: &[u32]) -> Result<CaptureData, String> {
    let bytes = std::fs::read(path).map_err(|_| format!("Cannot open {}", path.display()))?;
    parse_capture_csv_for(&bytes, pids)
}

#[cfg(test)]
#[path = "csv_tests.rs"]
mod tests;
