//! Cutting a clip of the Share tab ([`save`]) and the filmstrip its trimming is drawn over ([`strip`]).
//!
//! A clip has a full picture about every two seconds and in between only what changed, so a copy can begin at a full
//! picture and nowhere else. The cut is exact all the same: the pictures from the chosen one up to the next full one
//! (less than two seconds) are encoded again, all others are copied bit for bit, and the two parts are joined. That
//! only plays right when both carry the same headers, so they are compared first; where they differ, or where the
//! encoder does not work, the clip starts at the full picture before the chosen one and [`Cut::early`] says by how
//! much. The end can be any picture: nothing in a clip of the recorder refers to a later one.
//!
//! * Pictures are counted, not timed: [`Index`] knows the time of every one, and the result must have as many as were
//!   asked for.
//! * The sound is encoded in the last step, straight into the file: through a file of its own it came 6.5 ms late.
//! * Everything is made in a hidden folder next to the clip and takes a visible name only when it is whole and on the
//!   disk ([`publish`]). The name of the clip that is replaced is never without a file.
//! * A host saves with [`save_apart`]: a process of its own ([`main`]) does it, so the guide can close, the console end or
//!   change its theme meanwhile, and nobody waits for it.

use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use crate::captures::{Capture, Kind};
use crate::share_tab::Pixels;

/// The pictures of the filmstrip and the size of one.
pub const STRIP: (u32, u32, u32) = (12, 160, 90);
/// How the hidden folders are called: this, the process, a number.
const TMP: &str = ".trim-";
/// The clip in such a folder.
const CLIP: &str = "clip";
/// The most bytes of a name before its extension, so that a number still fits.
const STEM_BYTES: usize = 230;
/// What has to stay free on the disk besides the new clip.
const SPARE: u64 = 200 << 20;

/// What happens to the clip that was trimmed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Save {
    /// it stays; the part becomes a clip of its own next to it
    New,
    /// the part takes its place and its date; it goes to the trash
    Replace,
}

/// A saved part.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    /// the file
    pub path: PathBuf,
    /// how many seconds before the chosen picture it starts; 0 when the cut is exact
    pub early: f64,
}

/// Why nothing was saved. The clip is as it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fail {
    /// there is not enough room on the disk
    Space,
    /// the clip changed or went away while it was cut
    Changed,
    /// anything else, for the log
    Other(String),
}

impl From<String> for Fail {
    fn from(s: String) -> Fail {
        Fail::Other(s)
    }
}

impl From<std::io::Error> for Fail {
    fn from(e: std::io::Error) -> Fail {
        if e.raw_os_error() == Some(libc::ENOSPC) {
            Fail::Space
        } else {
            Fail::Other(e.to_string())
        }
    }
}

/// Runs a program and gives back what it wrote. Its output is read while it runs (more than a pipe holds would stop it
/// for good otherwise); it is ended when it takes longer than `limit`.
pub fn run(cmd: &mut Command, limit: Duration) -> Result<Vec<u8>, String> {
    fn reader(from: Option<impl Read + Send + 'static>) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut v = Vec::new();
            if let Some(mut f) = from {
                let _ = f.read_to_end(&mut v);
            }
            v
        })
    }
    let name = cmd.get_program().to_string_lossy().into_owned();
    // whoever waits for it is this thread: a tool alone would fill the disk for nobody
    // SAFETY: only an async-signal-safe call between fork and exec.
    unsafe {
        cmd.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{name}: {e}"))?;
    let (out, err) = (reader(child.stdout.take()), reader(child.stderr.take()));
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Ok(s),
            Ok(None) if start.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(format!("{name} timed out"));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
            Err(e) => break Err(format!("{name}: {e}")),
        }
    };
    let (out, err) = (
        out.join().unwrap_or_default(),
        err.join().unwrap_or_default(),
    );
    if status?.success() {
        Ok(out)
    } else {
        let err = String::from_utf8_lossy(&err);
        let last: Vec<&str> = err.trim().lines().rev().take(3).collect();
        Err(format!("{name} failed: {}", last.join(" / ")))
    }
}

fn ffmpeg() -> Command {
    let mut c = lco_base::parts::video("ffmpeg");
    c.args(["-nostdin", "-hide_banner", "-v", "error", "-y"]);
    c
}

/// Seconds as the tools take them: whole microseconds, so a picture's own time comes back as it was read.
fn sec(s: f64) -> String {
    format!("{s:.6}")
}

// ---------------------------------------------------------------- the pictures of a clip

/// The time of every picture of a clip, and what the cut has to know of it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Index {
    /// the times, in the order of the file
    pts: Vec<f64>,
    /// the places of the full pictures
    keys: Vec<usize>,
    /// where the file's own time begins
    start: f64,
    codec: String,
    pix_fmt: String,
    /// bits a second
    rate: u64,
    /// the clip has sound
    sound: bool,
}

/// The lines `packet,<time>,<flags>` of ffprobe.
fn packets(csv: &str) -> (Vec<f64>, Vec<usize>) {
    let (mut pts, mut keys) = (Vec::new(), Vec::new());
    for l in csv.lines() {
        let mut w = l.trim().split(',');
        let Some(t) = w.next().and_then(|t| t.parse::<f64>().ok()) else {
            continue;
        };
        if w.next().is_some_and(|f| f.contains('K')) {
            keys.push(pts.len());
        }
        pts.push(t);
    }
    (pts, keys)
}

fn probe_packets(path: &Path) -> Result<(Vec<f64>, Vec<usize>), String> {
    let mut c = lco_base::parts::video("ffprobe");
    c.args(["-v", "error", "-select_streams", "v:0"]);
    c.args(["-show_entries", "packet=pts_time,flags"]);
    c.args(["-of", "csv=p=0"]).arg(path);
    let out = run(&mut c, Duration::from_secs(120))?;
    Ok(packets(&String::from_utf8_lossy(&out)))
}

impl Index {
    fn read(path: &Path) -> Result<Index, String> {
        let mut c = lco_base::parts::video("ffprobe");
        c.args(["-v", "error", "-show_entries"]);
        c.arg(
            "stream=codec_type,codec_name,pix_fmt,bit_rate:format=start_time,bit_rate:format_tags",
        );
        c.args(["-of", "json"]).arg(path);
        let out = run(&mut c, Duration::from_secs(20))?;
        let j: serde_json::Value = serde_json::from_slice(&out).map_err(|e| e.to_string())?;
        let first = |kind: &str| {
            let all = j["streams"].as_array()?;
            all.iter().find(|s| s["codec_type"] == kind)
        };
        let f = &j["format"];
        let s = first("video").ok_or_else(|| format!("{}: no pictures", path.display()))?;
        let word = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
        let num = |v: &serde_json::Value| v.as_str().and_then(|s| s.parse::<u64>().ok());
        // the recorder writes down what it was told to use; the measured rate is near it, and an mkv has only its own
        let rate = num(&f["tags"]["gsr_video_bitrate"])
            .or_else(|| num(&f["tags"]["GSR_VIDEO_BITRATE"]))
            .or_else(|| num(&s["bit_rate"]).map(round_rate))
            .or_else(|| num(&f["bit_rate"]).map(round_rate))
            .unwrap_or(20_000_000)
            .clamp(1_000_000, 200_000_000);
        let (pts, keys) = probe_packets(path)?;
        if pts.is_empty() || keys.first() != Some(&0) {
            return Err(format!("{}: no pictures", path.display()));
        }
        Ok(Index {
            pts,
            keys,
            start: f["start_time"]
                .as_str()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0.0),
            codec: word(&s["codec_name"]),
            pix_fmt: word(&s["pix_fmt"]),
            rate,
            sound: first("audio").is_some(),
        })
    }

    /// The pictures come in the order they are shown in: a part can end at any of them.
    fn in_order(&self) -> bool {
        self.pts.is_sorted_by(|a, b| a < b)
    }

    /// The picture that is shown at `t` seconds of the clip: the one with the nearest time.
    fn at(&self, t: f64) -> usize {
        let t = t + self.start;
        let n = self.pts.partition_point(|p| *p < t);
        if n == 0 {
            return 0;
        }
        if n == self.pts.len() || t - self.pts[n - 1] <= self.pts[n] - t {
            n - 1
        } else {
            n
        }
    }

    /// When picture `n` begins; for the one after the last: when the last one ends.
    fn time(&self, n: usize) -> f64 {
        let p = &self.pts;
        p.get(n).copied().unwrap_or_else(|| {
            let last = p.len() - 1;
            let step = if last > 0 {
                (p[last] - p[0]) / last as f64
            } else {
                1.0 / 60.0
            };
            p[last] + step
        })
    }

    /// The first full picture from `n` on, at most `end`.
    fn key_from(&self, n: usize, end: usize) -> usize {
        let i = self.keys.partition_point(|k| *k < n);
        self.keys.get(i).copied().unwrap_or(end).min(end)
    }

    /// The last full picture up to `n`.
    fn key_before(&self, n: usize) -> usize {
        let i = self.keys.partition_point(|k| *k <= n);
        self.keys[i.max(1) - 1]
    }
}

/// A measured rate to a tenth of a megabit.
fn round_rate(r: u64) -> u64 {
    (r + 50_000) / 100_000 * 100_000
}

// ---------------------------------------------------------------- the headers

/// The parameter sets (video, sequence, picture) of an HEVC stream in the byte form, each once, sorted.
fn parameter_sets(stream: &[u8]) -> Vec<Vec<u8>> {
    let mut starts: Vec<usize> = Vec::new();
    let mut i = 0;
    while i + 3 <= stream.len() {
        if stream[i..i + 3] == [0, 0, 1] {
            starts.push(i + 3);
            i += 3;
        } else {
            i += 1;
        }
    }
    let mut sets: Vec<Vec<u8>> = Vec::new();
    for (n, &from) in starts.iter().enumerate() {
        let to = starts.get(n + 1).map_or(stream.len(), |t| t - 3);
        let mut unit = &stream[from..to];
        // the zero of a longer start code, and stuffing
        while let [rest @ .., 0] = unit {
            unit = rest;
        }
        if unit
            .first()
            .is_some_and(|b| (32..=34).contains(&((b >> 1) & 63)))
        {
            sets.push(unit.to_vec());
        }
    }
    sets.sort();
    sets.dedup();
    sets
}

/// The parameter sets a decoder has at the full picture at `at` seconds of the file's own time.
fn headers(path: &Path, at: f64) -> Result<Vec<Vec<u8>>, String> {
    let mut c = ffmpeg();
    c.args(["-ss", &sec(at), "-i"]).arg(path);
    c.args(["-map", "0:v:0", "-c", "copy", "-frames:v", "1"]);
    c.args(["-bsf:v", "hevc_mp4toannexb", "-f", "hevc", "pipe:1"]);
    Ok(parameter_sets(&run(&mut c, Duration::from_secs(20))?))
}

// ---------------------------------------------------------------- the hidden folder

/// The folder the parts are made in. It goes with everything in it when the cut is over.
struct Tmp(PathBuf);

impl Tmp {
    fn new(dir: &Path) -> std::io::Result<Tmp> {
        std::fs::read_dir(dir)?.flatten().for_each(|e| sweep(&e));
        for n in 0..1000 {
            let p = dir.join(format!("{TMP}{}-{n}", std::process::id()));
            match std::fs::create_dir(&p) {
                Ok(()) => return Ok(Tmp(p)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        }
        Err(std::io::Error::other("no free name for the parts"))
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The process a hidden folder belongs to; `None` when it is not one of ours.
fn owner(name: &str) -> Option<u32> {
    let (pid, n) = name.strip_prefix(TMP)?.split_once('-')?;
    n.parse::<u32>().ok()?;
    pid.parse().ok()
}

/// Removes `e` when it is what a program left that died in the middle of a cut (the computer was turned off).
pub(crate) fn sweep(e: &std::fs::DirEntry) {
    let name = e.file_name().to_string_lossy().into_owned();
    let Some(pid) = owner(&name) else { return };
    let real = e.file_type().is_ok_and(|t| t.is_dir());
    if real && !Path::new("/proc").join(pid.to_string()).exists() {
        tracing::info!("the parts of an interrupted trim are removed: {name}");
        let _ = std::fs::remove_dir_all(e.path());
    }
}

// ---------------------------------------------------------------- the cut

/// The size and the date by which a clip is known to be the one that was looked at.
fn same_file(c: &Capture) -> bool {
    std::fs::symlink_metadata(&c.path)
        .is_ok_and(|m| m.is_file() && m.len() == c.size && m.modified().is_ok_and(|w| w == c.when))
}

/// The clip under a name of our own in `tmp`, [`CLIP`], that needs no quoting. It stays the clip that was looked at when
/// another program (the console, while the guide saves) replaces or removes it meanwhile.
fn hold(src: &Capture, tmp: &Path) -> Result<PathBuf, Fail> {
    let to = tmp.join(CLIP);
    if std::fs::hard_link(&src.path, &to).is_err() {
        // a disk without second names
        std::os::unix::fs::symlink(&src.path, &to)?;
    }
    let real = std::fs::metadata(&to);
    let same = real.is_ok_and(|m| m.len() == src.size && m.modified().is_ok_and(|w| w == src.when));
    if same { Ok(to) } else { Err(Fail::Changed) }
}

/// The bytes a program may still write where `dir` is.
pub fn free(dir: &Path) -> Option<u64> {
    let p = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    // SAFETY: a zeroed struct of ours and a NUL-terminated path.
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(p.as_ptr(), &mut s) == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64)
    }
}

/// Encodes the pictures `from..to` into `out` the way the recorder does.
fn encode(src: &Path, ix: &Index, from: usize, to: usize, out: &Path) -> Result<(), String> {
    // the search ends a little before the picture: never at it, where rounding could skip it, nor at the one before
    let gap = if from > 0 {
        (ix.pts[from] - ix.pts[from - 1]) / 2.0
    } else {
        0.0
    };
    let at = (ix.pts[from] - ix.start - gap.min(0.004)).max(0.0);
    let rate = ix.rate.to_string();
    let mut c = ffmpeg();
    c.args(["-init_hw_device", "vulkan=vk", "-filter_hw_device", "vk"]);
    c.args(["-ss", &sec(at), "-i"]).arg(src);
    c.args(["-map", "0:v:0", "-frames:v", &(to - from).to_string()]);
    // every picture keeps its own time
    c.args(["-fps_mode", "passthrough", "-enc_time_base:v", "1:1000000"]);
    // the recorder says nothing about the place of the colour samples: with it the headers would differ
    c.args([
        "-vf",
        "setparams=chroma_location=unspecified,format=nv12,hwupload",
    ]);
    c.args(["-c:v", "hevc_vulkan", "-rc_mode", "cbr", "-b:v", &rate]);
    c.args(["-maxrate", &rate, "-bufsize", &rate]);
    c.args(["-g", "120", "-bf", "0"]);
    // the rate the recorder is told (`share::args`); a guess from uneven times would be in the headers
    c.args([
        "-bsf:v",
        "hevc_metadata=tick_rate=60:num_ticks_poc_diff_one=1",
    ]);
    c.args(["-video_track_timescale", "1000000", "-tag:v", "hvc1"]);
    c.arg(out);
    run(&mut c, Duration::from_secs(90)).map(|_| ())
}

/// Encodes what lies before the full picture `key` and makes sure that the two can be joined.
fn head(
    src: &Path,
    ix: &Index,
    from: usize,
    key: usize,
    end: usize,
    out: &Path,
) -> Result<(), String> {
    if ix.codec != "hevc" || ix.pix_fmt != "yuv420p" {
        return Err(format!("{} {} is not encoded here", ix.codec, ix.pix_fmt));
    }
    encode(src, ix, from, key, out)?;
    let made = probe_packets(out)?.0.len();
    if made != key - from {
        return Err(format!("{made} pictures instead of {}", key - from));
    }
    // (nothing is copied behind it when the part ends before the next full picture)
    if key < end {
        let (a, b) = (headers(out, 0.0)?, headers(src, ix.pts[key] - ix.start)?);
        if a.is_empty() || a != b {
            return Err("the headers are not those of the clip".into());
        }
    }
    Ok(())
}

/// Writes the pictures `from..to` and their sound to `out`; `tmp` is a folder for the parts, `src` its [`CLIP`].
fn cut(
    src: &Path,
    ix: &Index,
    from: usize,
    to: usize,
    tmp: &Path,
    out: &Path,
) -> Result<f64, String> {
    let mut from = from;
    let mut early = 0.0;
    let mut key = ix.key_from(from, to);
    let head_file = tmp.join("head.mp4");
    let exact = ix.in_order()
        && (key == from
            || match head(src, ix, from, key, to, &head_file) {
                Ok(()) => true,
                Err(e) => {
                    tracing::warn!("trim: no exact start: {e}");
                    false
                }
            });
    if !exact {
        let k = ix.key_before(from);
        early = ix.pts[from] - ix.pts[k];
        (from, key) = (k, k);
    }
    let (start, end) = (ix.time(from), ix.time(to));
    let mut c = ffmpeg();
    let joined = key > from;
    if joined {
        // the clip itself is the second part
        let mut list = format!(
            "ffconcat version 1.0\nfile head.mp4\nduration {}\n",
            sec(ix.time(key) - start)
        );
        if key < to {
            list += &format!("file {CLIP}\ninpoint {}\n", sec(ix.time(key)));
            if to < ix.pts.len() {
                list += &format!("outpoint {}\n", sec(end));
            }
        }
        std::fs::write(tmp.join("parts"), list).map_err(|e| e.to_string())?;
        // from inside the folder: the names in the list are looked for next to its own, and that is read as an address,
        // where a "?" or a "#" (in the name of a game) ends the path
        c.current_dir(tmp);
        c.args(["-f", "concat", "-safe", "0", "-i", "parts"]);
    }
    c.args(["-ss", &sec(start - ix.start), "-to", &sec(end - ix.start)]);
    c.arg("-i").arg(src);
    let clip = if joined { "1" } else { "0" };
    c.args(["-map", "0:v:0"]);
    if !joined && ix.in_order() {
        c.args(["-frames:v", &(to - from).to_string()]);
    }
    c.args(["-map_metadata", clip]);
    c.args(["-c:v", "copy"]);
    // (named without there being any, sound is an error)
    if ix.sound {
        c.args(["-map", &format!("{clip}:a")]);
        c.args(["-map_metadata:s:a", &format!("{clip}:s:a")]);
        c.args(["-c:a", "libopus", "-b:a", "128k"]);
    }
    if out
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("mkv"))
    {
        c.args(["-f", "matroska"]);
    } else {
        c.args(["-video_track_timescale", "1000000"]);
        c.args(["-movflags", "+use_metadata_tags", "-f", "mp4"]);
        if ix.codec == "hevc" {
            c.args(["-tag:v", "hvc1"]);
        }
    }
    c.arg(out);
    // (a disk that writes 20 MB in a second is slow)
    let size = std::fs::metadata(src).map_or(0, |m| m.len());
    run(&mut c, Duration::from_secs(60 + size / 20_000_000))?;
    let made = probe_packets(out)?.0.len();
    if ix.in_order() && made != to - from || made == 0 {
        return Err(format!("{made} pictures instead of {}", to - from));
    }
    Ok(early)
}

/// The name of a part of `path` that is number `n`: "<name> (trim).mp4", then "<name> (trim 2).mp4". A part of a part is
/// numbered on.
fn part_name(path: &Path, n: u32) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let mut stem = stem.as_ref();
    if let Some((s, t)) = stem.rsplit_once(" (trim")
        && !s.is_empty()
        && let Some(t) = t.strip_suffix(')')
        && (t.is_empty() || t.trim_start().parse::<u32>().is_ok())
    {
        stem = s;
    }
    let mut cut = stem.len().min(STEM_BYTES);
    while !stem.is_char_boundary(cut) {
        cut -= 1;
    }
    let ext = path.extension().unwrap_or_default().to_string_lossy();
    let mark = if n < 2 {
        "trim".to_string()
    } else {
        format!("trim {n}")
    };
    path.with_file_name(format!("{} ({mark}).{ext}", &stem[..cut]))
}

/// Renames `from` to `to`; an error of the kind `AlreadyExists` when there is something under that name.
fn rename_new(from: &Path, to: &Path) -> std::io::Result<()> {
    let c = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes());
    let (a, b) = (c(from)?, c(to)?);
    // SAFETY: two NUL-terminated paths.
    let r = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            a.as_ptr(),
            libc::AT_FDCWD,
            b.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if r == 0 {
        return Ok(());
    }
    let e = std::io::Error::last_os_error();
    // a file system that cannot do it: the name is claimed first
    if matches!(e.raw_os_error(), Some(libc::EINVAL | libc::ENOSYS)) {
        std::fs::File::create_new(to)?;
        return std::fs::rename(from, to);
    }
    Err(e)
}

/// Gives the finished file its place.
fn publish(src: &Capture, made: &Path, how: Save, trash: &Path) -> Result<PathBuf, Fail> {
    let f = std::fs::File::options().write(true).open(made)?;
    if how == Save::Replace {
        f.set_times(std::fs::FileTimes::new().set_modified(src.when))?;
    }
    f.sync_all()?;
    drop(f);
    let path = match how {
        Save::Replace => {
            if !same_file(src) {
                return Err(Fail::Changed);
            }
            crate::trash::replace_in(trash, &src.path, made)?;
            src.path.clone()
        }
        Save::New => {
            let mut n = 1;
            loop {
                let to = part_name(&src.path, n);
                match rename_new(made, &to) {
                    Ok(()) => break to,
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 10_000 => n += 1,
                    Err(e) => return Err(e.into()),
                }
            }
        }
    };
    if let Some(d) = path.parent().and_then(|d| std::fs::File::open(d).ok()) {
        let _ = d.sync_all();
    }
    Ok(path)
}

/// Keeps the pictures of `src` from the one shown at `from` to the one shown at `to` (both in seconds of the clip, both
/// kept) and saves them. Takes a second or two; a long clip as long as the disk needs to write it.
pub fn save(src: &Capture, from: f64, to: f64, how: Save, trash: &Path) -> Result<Cut, Fail> {
    if src.kind != Kind::Clip {
        return Err(Fail::Other("not a clip".into()));
    }
    if !same_file(src) {
        return Err(Fail::Changed);
    }
    let dir = src.path.parent().unwrap_or(Path::new("/"));
    let began = Instant::now();
    let tmp = Tmp::new(dir)?;
    let clip = hold(src, &tmp.0)?;
    let ix = Index::read(&clip)?;
    let (i, j) = (ix.at(from), ix.at(to) + 1);
    if i >= j {
        return Err(Fail::Other(format!("nothing between {from} and {to}")));
    }
    // the part, up to two seconds more when it cannot be exact, and the sound
    let part = (j - ix.key_before(i)) as f64 / ix.pts.len() as f64;
    let need = (src.size as f64 * part * 1.05) as u64 + SPARE;
    if free(dir).is_some_and(|f| f < need) {
        return Err(Fail::Space);
    }
    let mut out = tmp.0.join("whole");
    out.set_extension(src.path.extension().unwrap_or_default());
    let early = cut(&clip, &ix, i, j, &tmp.0, &out).map_err(|e| {
        // (the tools say it only in words)
        if free(dir).is_some_and(|f| f < SPARE / 4) {
            Fail::Space
        } else {
            Fail::Other(e)
        }
    })?;
    let path = publish(src, &out, how, trash)?;
    tracing::info!(
        "trimmed: {} of {} pictures in {:.1} s, {}",
        j - i,
        ix.pts.len(),
        began.elapsed().as_secs_f64(),
        if early > 0.0 {
            format!("starting {early:.2} s early")
        } else {
            "exact".into()
        }
    );
    Ok(Cut { path, early })
}

// ---------------------------------------------------------------- a process of its own

/// The argument that makes this program save a part and end ([`main`]).
pub const ARG: &str = "--trim-clip";

/// [`save`] in a process of its own: it is finished whatever becomes of this one. Waits for it.
pub fn save_apart(src: &Capture, from: f64, to: f64, how: Save, trash: &Path) -> Result<Cut, Fail> {
    match crate::self_exe::command() {
        Ok(cmd) => save_through(cmd, src, from, to, how, trash),
        Err(e) => {
            tracing::warn!("trim: no process of its own: {e}");
            save(src, from, to, how, trash)
        }
    }
}

/// [`save`] by the program `cmd` starts, which gives its arguments to [`main`].
fn save_through(
    mut cmd: Command,
    src: &Capture,
    from: f64,
    to: f64,
    how: Save,
    trash: &Path,
) -> Result<Cut, Fail> {
    let when = src.when.duration_since(SystemTime::UNIX_EPOCH);
    let when = when.map_err(|e| Fail::Other(e.to_string()))?;
    cmd.arg(ARG)
        .arg(if how == Save::New { "new" } else { "replace" })
        .args([from.to_string(), to.to_string(), src.size.to_string()])
        .args([when.as_secs().to_string(), when.subsec_nanos().to_string()])
        .args([trash, &src.path])
        .stdin(Stdio::null())
        .stdout(Stdio::piped());
    // SAFETY: only an async-signal-safe call between fork and exec.
    unsafe {
        // what is sent to this process and all of its own is not meant for it
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let out = cmd.spawn()?.wait_with_output()?;
    said(&out.stdout)
}

/// What [`main`] answers: a word, and what belongs to it.
fn answer(r: &Result<Cut, Fail>) -> Vec<u8> {
    match r {
        Ok(c) => {
            let mut v = format!("saved {}\n", c.early).into_bytes();
            v.extend_from_slice(c.path.as_os_str().as_bytes());
            v
        }
        Err(Fail::Space) => b"space\n".to_vec(),
        Err(Fail::Changed) => b"changed\n".to_vec(),
        Err(Fail::Other(e)) => format!("other\n{e}").into_bytes(),
    }
}

/// [`answer`] read again.
fn said(a: &[u8]) -> Result<Cut, Fail> {
    let end = a.iter().position(|b| *b == b'\n').unwrap_or(a.len());
    let (word, rest) = (String::from_utf8_lossy(&a[..end]), a.get(end + 1..));
    let rest = rest.unwrap_or_default();
    match word.as_ref() {
        "space" => Err(Fail::Space),
        "changed" => Err(Fail::Changed),
        "other" => Err(Fail::Other(String::from_utf8_lossy(rest).into_owned())),
        w => match w.strip_prefix("saved ").and_then(|e| e.parse().ok()) {
            Some(early) if !rest.is_empty() => Ok(Cut {
                path: PathBuf::from(OsStr::from_bytes(rest)),
                early,
            }),
            _ => Err(Fail::Other("it ended without an answer".into())),
        },
    }
}

/// What a person is told of it.
pub fn words(r: &Result<Cut, Fail>, how: Save) -> String {
    use crate::ui_words::tr;
    if let Ok(c) = r
        && c.early >= 0.1
    {
        // (always less than the time between two full pictures)
        let (it, why) = (
            tr("Saved. It starts"),
            tr("earlier: this clip cannot be cut at every picture."),
        );
        return format!("{it} {:.1} s {why}", c.early);
    }
    tr(match (r, how) {
        (Ok(_), Save::New) => "Saved as a new clip",
        (Ok(_), Save::Replace) => "Saved. The old clip is in the trash.",
        (Err(Fail::Space), _) => "There is not enough room on the disk.",
        (Err(Fail::Changed), _) => "The clip was changed meanwhile. Nothing was saved.",
        (Err(Fail::Other(_)), _) => "The clip could not be trimmed.",
    })
}

/// The arguments after [`ARG`].
fn job(args: &[OsString]) -> Option<(Capture, f64, f64, Save, PathBuf)> {
    let [how, from, to, size, secs, nanos, trash, path] = args else {
        return None;
    };
    let how = match how.to_str()? {
        "new" => Save::New,
        "replace" => Save::Replace,
        _ => return None,
    };
    let time = |t: &OsString| t.to_str()?.parse().ok().filter(|t: &f64| t.is_finite());
    let whole = |t: &OsString| t.to_str()?.parse::<u64>().ok();
    let when = Duration::new(whole(secs)?, u32::try_from(whole(nanos)?).ok()?);
    let src = Capture {
        path: path.into(),
        kind: Kind::Clip,
        game: String::new(),
        when: SystemTime::UNIX_EPOCH + when,
        len: None,
        size: whole(size)?,
    };
    Some((src, time(from)?, time(to)?, how, trash.into()))
}

/// The program started with [`ARG`]: saves the part, says so on its output and gives the exit code. When nobody reads
/// that any more, `tell` gets the words for the person.
pub fn main(args: &[OsString], tell: impl FnOnce(&str)) -> i32 {
    let Some((src, from, to, how, trash)) = job(args) else {
        eprintln!("usage: {ARG} new|replace FROM TO SIZE SECS NANOS TRASH CLIP");
        return 2;
    };
    let r = save(&src, from, to, how, &trash);
    if let Err(e) = &r {
        tracing::warn!("trim: {e:?}");
    }
    let mut out = std::io::stdout();
    if out
        .write_all(&answer(&r))
        .and_then(|()| out.flush())
        .is_err()
    {
        tell(&words(&r, how));
    }
    i32::from(r.is_err())
}

/// The capture a saved part is now.
pub fn capture_of(cut: &Cut, src: &Capture) -> Option<Capture> {
    let m = std::fs::symlink_metadata(&cut.path).ok()?;
    Some(Capture {
        path: cut.path.clone(),
        kind: Kind::Clip,
        game: src.game.clone(),
        when: m.modified().unwrap_or(SystemTime::UNIX_EPOCH),
        len: None,
        size: m.len(),
    })
}

// ---------------------------------------------------------------- the filmstrip

/// Pictures from all over the clip side by side ([`STRIP`]), as one. About a third of a second, whatever the length.
pub fn strip(path: &Path, len: f64) -> Result<Pixels, String> {
    let (n, w, h) = STRIP;
    if len <= 0.0 {
        return Err("no length".into());
    }
    let mut c = ffmpeg();
    let (mut chain, mut row) = (String::new(), String::new());
    for i in 0..n {
        let t = (f64::from(i) + 0.5) * len / f64::from(n);
        // one thread each: twelve decoders with sixteen would hold hundreds of megabytes
        c.args(["-threads", "1"]);
        if len > 30.0 {
            // the nearest full picture will do
            c.args(["-skip_frame", "nokey", "-noaccurate_seek"]);
        }
        c.args(["-ss", &sec(t), "-an", "-i"]).arg(path);
        chain += &format!(
            "[{i}:v:0]trim=end_frame=1,setpts=0,scale={w}:{h}:force_original_aspect_ratio=increase:flags=area,crop={w}:{h}[p{i}];"
        );
        row += &format!("[p{i}]");
    }
    c.args(["-filter_complex", &format!("{chain}{row}hstack=inputs={n}")]);
    c.args([
        "-frames:v",
        "1",
        "-pix_fmt",
        "rgba",
        "-f",
        "rawvideo",
        "pipe:1",
    ]);
    let rgba = run(&mut c, Duration::from_secs(20))?;
    if rgba.len() != (n * w * h * 4) as usize {
        return Err(format!("a filmstrip of {} bytes", rgba.len()));
    }
    Ok(Pixels { w: n * w, h, rgba })
}

#[cfg(test)]
#[path = "trim_tests.rs"]
pub(crate) mod tests;
