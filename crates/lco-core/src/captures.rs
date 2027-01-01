//! The captures of the Share tab: the clips and screenshots Foyer made, found, worded and given thumbnails; one
//! module for the console and the in-game overlay (the hosts decide and word everything, a theme only shows it).
//!
//! * Where they live: `<Pictures>/Foyer/<Game>/*.png|jpg` and `<Videos>/Foyer/<Game>/*.mp4|mkv` (see `share.rs`
//!   `target_path`). Never a dot folder (`.incoming`, `.recovered`), never a dot file, never a symlink.
//! * [`scan`] is cheap: two directory levels and a `stat` each, no ffprobe. The length of a clip is read from the
//!   `<id>.len` file next to its thumbnail, which [`make_thumb`] writes when it makes the thumbnail.
//! * The thumbnail cache is `$XDG_CACHE_HOME/lutris-console/captures/<id>.jpg` (320 px wide); [`id`] is a hash of
//!   path, mtime and size, so an edited or replaced file gets a new thumbnail.
//! * Words go through `ui_words::tr`; the day names follow the local clock.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

use crate::ui_words::tr;

/// What a capture is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A video (`.mp4`, `.mkv`).
    Clip,
    /// A screenshot (`.png`, `.jpg`).
    Shot,
}

/// One capture of the Share tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capture {
    /// The file.
    pub path: PathBuf,
    /// A clip or a screenshot.
    pub kind: Kind,
    /// The name of the game: the folder the file is in.
    pub game: String,
    /// The modification time.
    pub when: SystemTime,
    /// The length of a clip, when the thumbnail maker has measured it before.
    pub len: Option<Duration>,
    /// The size of the file in bytes.
    pub size: u64,
}

/// Whether this file is a clip, by its name.
pub(crate) fn is_clip(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| kind_of(&n.to_string_lossy()))
        .is_some_and(|k| matches!(k, Kind::Clip))
}

/// The kind of a file name by its extension (case-insensitive), `None` for anything else.
fn kind_of(name: &str) -> Option<Kind> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" => Some(Kind::Shot),
        "mp4" | "mkv" => Some(Kind::Clip),
        _ => None,
    }
}

/// `dir` as a folder of the captures that may be opened: it exists and lies in `<pictures>/Foyer` or
/// `<videos>/Foyer` (or is one of the two), with every link and `..` resolved. `None` for anything else.
pub fn folder(dir: &Path, pictures: &Path, videos: &Path) -> Option<PathBuf> {
    let dir = std::fs::canonicalize(dir).ok().filter(|d| d.is_dir())?;
    [pictures, videos]
        .iter()
        .filter_map(|r| std::fs::canonicalize(r.join("Foyer")).ok())
        .any(|r| dir.starts_with(r))
        .then_some(dir)
}

/// The captures under the two roots, newest first (mtime, then path), at most `max`. The thumbnail cache is
/// [`thumb_dir`].
pub fn scan(pictures: &Path, videos: &Path, max: usize) -> Vec<Capture> {
    scan_with(pictures, videos, None, max, &thumb_dir())
}

/// [`scan`] with the thumbnail cache folder given (where the `<id>.len` files are read), of every game or of `only`
/// this one: the name of its folder, as `share::sanitize` makes it.
pub fn scan_with(
    pictures: &Path,
    videos: &Path,
    only: Option<&str>,
    max: usize,
    cache: &Path,
) -> Vec<Capture> {
    let mut all: Vec<Capture> = Vec::new();
    for (root, want) in [(pictures, Kind::Shot), (videos, Kind::Clip)] {
        let Ok(games) = std::fs::read_dir(root.join("Foyer")) else {
            continue;
        };
        for game in games.flatten() {
            let gname = game.file_name().to_string_lossy().into_owned();
            if gname.starts_with('.') || only.is_some_and(|o| o != gname) {
                continue;
            }
            let gpath = game.path();
            match std::fs::symlink_metadata(&gpath) {
                Ok(m) if m.is_dir() => {}
                _ => continue,
            }
            let Ok(files) = std::fs::read_dir(&gpath) else {
                continue;
            };
            for f in files.flatten() {
                let fname = f.file_name().to_string_lossy().into_owned();
                crate::trim::sweep(&f);
                if fname.starts_with('.') || kind_of(&fname) != Some(want) {
                    continue;
                }
                let Ok(meta) = std::fs::symlink_metadata(f.path()) else {
                    continue;
                };
                if !meta.is_file() {
                    continue;
                }
                all.push(Capture {
                    path: f.path(),
                    kind: want,
                    game: gname.clone(),
                    when: meta.modified().unwrap_or(UNIX_EPOCH),
                    len: None,
                    size: meta.len(),
                });
            }
        }
    }
    all.sort_by(|a, b| b.when.cmp(&a.when).then_with(|| b.path.cmp(&a.path)));
    all.truncate(max);
    for c in &mut all {
        if c.kind == Kind::Clip {
            c.len = read_len(cache, &id(c));
        }
    }
    all
}

/// The stable id of a capture: 32 hex digits of a hash of path, mtime and size. It names the thumbnail too.
pub fn id(c: &Capture) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut h = Sha256::new();
    h.update(c.path.as_os_str().as_bytes());
    h.update([0]);
    let d = c.when.duration_since(UNIX_EPOCH).unwrap_or_default();
    h.update(d.as_secs().to_le_bytes());
    h.update(d.subsec_nanos().to_le_bytes());
    h.update(c.size.to_le_bytes());
    h.finalize()[..16]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The capture with this id.
pub fn find<'a>(list: &'a [Capture], id_: &str) -> Option<&'a Capture> {
    list.iter().find(|c| id(c) == id_)
}

// ---------------------------------------------------------------- words

fn local_tm(t: SystemTime) -> nix::libc::tm {
    let secs = match t.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    };
    // SAFETY: localtime_r writes only into the zeroed tm owned here
    unsafe {
        let t = secs as nix::libc::time_t;
        let mut tm: nix::libc::tm = std::mem::zeroed();
        nix::libc::localtime_r(&t, &mut tm);
        tm
    }
}

/// Days since 1970-01-01 of a civil date (proleptic Gregorian), to tell today from yesterday across month ends.
fn day_number(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// "21 Dec" (this year) or "21 Dec 2025" (another year); local clock.
pub fn day_text(when: SystemTime, now: SystemTime) -> String {
    let (a, n) = (local_tm(when), local_tm(now));
    let month = tr(MONTHS[(a.tm_mon.clamp(0, 11)) as usize]);
    if a.tm_year == n.tm_year {
        format!("{} {month}", a.tm_mday)
    } else {
        format!("{} {month} {}", a.tm_mday, a.tm_year as i64 + 1900)
    }
}

/// "Today 23:57", "Yesterday 18:02", "21 Dec 23:57" (this year) or "21 Dec 2025" (another year); local clock.
pub fn when_text(when: SystemTime, now: SystemTime) -> String {
    let a = local_tm(when);
    let n = local_tm(now);
    let (ay, am, ad) = (
        a.tm_year as i64 + 1900,
        a.tm_mon as i64 + 1,
        a.tm_mday as i64,
    );
    let (ny, nm, nd) = (
        n.tm_year as i64 + 1900,
        n.tm_mon as i64 + 1,
        n.tm_mday as i64,
    );
    let clock = format!("{:02}:{:02}", a.tm_hour, a.tm_min);
    let ago = day_number(ny, nm, nd) - day_number(ay, am, ad);
    if ago == 0 {
        format!("{} {clock}", tr("Today"))
    } else if ago == 1 {
        format!("{} {clock}", tr("Yesterday"))
    } else if ay == ny {
        format!("{} {clock}", day_text(when, now))
    } else {
        day_text(when, now)
    }
}

/// "0:30", "12:04", "1:02:10" (rounded to the second).
pub fn length_text(len: Duration) -> String {
    let s = (len.as_secs_f64().round()) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// "Today 23:57 · 0:30" for a clip with a known length, "Today 23:57" otherwise.
pub fn line(c: &Capture, now: SystemTime) -> String {
    let w = when_text(c.when, now);
    match (c.kind, c.len) {
        (Kind::Clip, Some(l)) => format!("{w} \u{b7} {}", length_text(l)),
        _ => w,
    }
}

/// `Captures.empty-text`: the words when there is nothing (of this game, when only one game's are shown), "" when there
/// are `n` captures.
pub fn empty_text(n: usize, one_game: bool) -> String {
    match (n, one_game) {
        (0, true) => tr("This game's clips and screenshots show up here."),
        (0, false) => tr("Your clips and screenshots show up here."),
        _ => String::new(),
    }
}

/// The clock the day names are worded by: `lco_base::clock`, so the picture net's frozen second counts here too.
pub fn clock() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(lco_base::clock::now().max(0) as u64)
}

/// The legend of a grown preview, `(glyph, label)` as it is drawn, left to right (untranslated: the host runs `tr`).
/// The glyphs are names of the theme API (`Hint.glyph`), so a host passes them on as they are.
/// `state` is `Captures.preview-state` ("poster", "playing", "paused", "ended", "failed").
pub fn hints(kind: Kind, state: &str) -> Vec<(&'static str, &'static str)> {
    let mut v = Vec::new();
    if kind == Kind::Clip {
        match state {
            "playing" | "poster" => v.push(("a", "Pause")),
            "paused" | "ended" => v.push(("a", "Play")),
            _ => {}
        }
    }
    if kind == Kind::Clip && state != "failed" {
        v.push(("dpad-h", "Skip 5 s"));
        v.push(("lb+rb", "Previous / next"));
    } else {
        v.push(("dpad-h", "Previous / next"));
    }
    v.push(("start", "Options"));
    v.push(("b", "Back"));
    v
}

/// The legend while the small menu is open over the preview: A and B work the menu then.
pub fn menu_hints() -> Vec<(&'static str, &'static str)> {
    vec![("a", "Select"), ("b", "Back")]
}

// ---------------------------------------------------------------- thumbnails

/// The thumbnail cache: `$XDG_CACHE_HOME/lutris-console/captures` (an absolute path), else `~/.cache/…`.
pub fn thumb_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/"))
                .join(".cache")
        });
    base.join("lutris-console/captures")
}

/// Where the thumbnail of a capture is (or will be): `<thumb_dir>/<id>.jpg`.
pub fn thumb_path(c: &Capture) -> PathBuf {
    thumb_dir().join(format!("{}.jpg", id(c)))
}

/// The length a thumbnail maker wrote for the clip with this id into `cache` (`<id>.len`, text seconds).
pub fn read_len(cache: &Path, id_: &str) -> Option<Duration> {
    let s = std::fs::read_to_string(cache.join(format!("{id_}.len"))).ok()?;
    let secs: f64 = s.trim().parse().ok()?;
    (secs.is_finite() && secs >= 0.0).then(|| Duration::from_secs_f64(secs))
}

/// The length of a clip by ffprobe (a few ms to a second; never call it from a scan).
pub fn duration(path: &Path) -> Option<Duration> {
    let mut cmd = lco_base::parts::video("ffprobe");
    cmd.args([
        "-v",
        "error",
        "-show_entries",
        "format=duration",
        "-of",
        "csv=p=0",
    ])
    .arg(path);
    let out = run_limited(&mut cmd, Duration::from_secs(20)).ok()?;
    let secs: f64 = out.trim().lines().next()?.trim().parse().ok()?;
    (secs.is_finite() && secs >= 0.0).then(|| Duration::from_secs_f64(secs))
}

/// The second of a clip the thumbnail shows: a "save the last N" clip (up to 5 minutes) shows the moment that was
/// saved (2 s before the end), a long recording shows 15 % in.
pub fn thumb_second(len: Duration) -> f64 {
    let d = len.as_secs_f64();
    if d <= 300.0 {
        (d - 2.0).max(0.0)
    } else {
        d * 0.15
    }
}

/// Runs a command with a time limit and returns its stdout; a failure, a non-zero exit or a timeout is an `Err`.
fn run_limited(cmd: &mut Command, limit: Duration) -> Result<String, String> {
    use std::io::Read;
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{:?}: {e}", cmd.get_program()))?;
    let start = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if start.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{:?} timed out", cmd.get_program()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(15)),
            Err(e) => return Err(e.to_string()),
        }
    };
    let mut out = String::new();
    if let Some(mut so) = child.stdout.take() {
        let _ = so.read_to_string(&mut out);
    }
    if status.success() {
        Ok(out)
    } else {
        let mut err = String::new();
        if let Some(mut se) = child.stderr.take() {
            let _ = se.read_to_string(&mut err);
        }
        Err(format!("{:?} failed: {}", cmd.get_program(), err.trim()))
    }
}

/// Makes the thumbnail of `c` at `out` (a `.jpg`, normally [`thumb_path`]): a shot is decoded and cut down to fit
/// 320x180; a clip gets one frame by ffmpeg (see [`thumb_second`]) and its length is written to `<out stem>.len`.
/// The file is written to `<out>.part` and renamed; a `.part` younger than 60 s means another maker is at work
/// (`Err("busy")`), an older one is a dead maker's and is taken over.
pub fn make_thumb(c: &Capture, out: &Path) -> Result<(), String> {
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let mut part_name = out.as_os_str().to_owned();
    part_name.push(".part");
    let part = PathBuf::from(part_name);
    if let Ok(m) = std::fs::symlink_metadata(&part) {
        let young = m
            .modified()
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_none_or(|age| age < Duration::from_secs(60));
        if young {
            return Err("busy".to_string());
        }
        let _ = std::fs::remove_file(&part);
    }
    // claim the name atomically; two makers that arrive together: one of them gets AlreadyExists
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&part)
    {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Err("busy".to_string()),
        Err(e) => return Err(e.to_string()),
    }
    let made = match c.kind {
        Kind::Shot => thumb_of_shot(&c.path, &part),
        Kind::Clip => thumb_of_clip(&c.path, &part, out),
    };
    match made {
        Ok(()) => std::fs::rename(&part, out).map_err(|e| {
            let _ = std::fs::remove_file(&part);
            e.to_string()
        }),
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            Err(e)
        }
    }
}

fn thumb_of_shot(src: &Path, part: &Path) -> Result<(), String> {
    let img = image::open(src).map_err(|e| format!("{}: {e}", src.display()))?;
    let rgb = img.thumbnail(320, 180).to_rgb8();
    let mut f = std::fs::File::create(part).map_err(|e| e.to_string())?;
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut f, 80)
        .encode_image(&rgb)
        .map_err(|e| e.to_string())?;
    f.flush().map_err(|e| e.to_string())
}

fn thumb_of_clip(src: &Path, part: &Path, out: &Path) -> Result<(), String> {
    let len = duration(src).ok_or_else(|| format!("{}: no duration", src.display()))?;
    still_of_clip(src, len, "scale=320:-2", 4, part)?;
    // the length next to the picture, so a scan never needs ffprobe (best effort: the picture is what counts)
    let _ = std::fs::write(
        out.with_extension("len"),
        format!("{:.3}\n", len.as_secs_f64()),
    );
    Ok(())
}

/// The picture of a clip that stands for it, as a jpeg: what ffmpeg makes of it with `filter`. `quality`: 2 is the best, 31 the worst.
pub(crate) fn still_of_clip(
    src: &Path,
    len: Duration,
    filter: &str,
    quality: u8,
    to: &Path,
) -> Result<(), String> {
    let t = thumb_second(len);
    let mut cmd = lco_base::parts::video("ffmpeg");
    cmd.args(["-y", "-v", "error", "-ss", &format!("{t:.3}"), "-i"])
        .arg(src)
        .args(["-frames:v", "1", "-vf", filter])
        .args(["-q:v", &quality.to_string()])
        .args(["-f", "image2", "-c:v", "mjpeg"])
        .arg(to);
    run_limited(&mut cmd, Duration::from_secs(60))?;
    if std::fs::metadata(to).map_or(true, |m| m.len() == 0) {
        return Err("ffmpeg made no picture".to_string());
    }
    Ok(())
}

#[cfg(test)]
#[path = "captures_tests.rs"]
mod tests;
