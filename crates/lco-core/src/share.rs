//! Share (Theme API 1.25): the recorder that keeps the last minutes of a running game, the screenshots and clips
//! it makes, and the words and rows the guide shows for them. Pure and unit-tested; the console (`lco-nxe`)
//! owns the process, the overlay talks to the same socket.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::config::Config;

/// The lengths of a "Save the last ..." row: seconds and the words after "Save the last ".
pub const LENGTHS: [(u32, &str); 7] = [
    (15, "15 seconds"),
    (30, "30 seconds"),
    (60, "minute"),
    (180, "3 minutes"),
    (300, "5 minutes"),
    (900, "15 minutes"),
    (1800, "30 minutes"),
];

/// The minutes the recorder may keep.
pub const KEEP_CHOICES: [u32; 5] = [1, 3, 5, 15, 30];

/// A recording of up to this many seconds is kept in memory (unless the ring is asked onto the disk), a longer one on
/// disk.
pub const RAM_LIMIT_S: u32 = 300;

/// The seconds a quick save (Guide + its chord button) takes when the setting names none of [`LENGTHS`].
pub const QUICK_DEFAULT_S: u32 = 30;

/// `share_quick_seconds` held to one of [`LENGTHS`] that fits into `kept` seconds: the nearest length not above the
/// asked one; 30 s when nothing was asked.
pub fn quick_seconds(asked: u32, kept: u32) -> u32 {
    let asked = if asked == 0 { QUICK_DEFAULT_S } else { asked };
    let fits = lengths_for(kept);
    fits.iter()
        .rev()
        .map(|l| l.0)
        .find(|s| *s <= asked)
        .or_else(|| fits.first().map(|l| l.0))
        .unwrap_or(QUICK_DEFAULT_S)
}

/// `share_keep_minutes` held to 1, 3, 5, 15 or 30 (anything else is 5).
pub fn keep_minutes(m: u32) -> u32 {
    if KEEP_CHOICES.contains(&m) { m } else { 5 }
}

/// The lengths that fit into `kept` seconds.
pub fn lengths_for(kept: u32) -> Vec<(u32, &'static str)> {
    LENGTHS.iter().copied().filter(|l| l.0 <= kept).collect()
}

/// The sound of a recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    /// everything that plays
    All,
    /// the game only
    Game,
    /// none
    None,
}

/// The picture size of a clip: the most it may have. The shape of the screen is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    /// 1920x1080
    P1080,
    /// 2560x1440
    P1440,
    /// 3840x2160
    P4k,
}

impl Size {
    /// `share_size` of the settings; anything unknown is 1080p.
    pub fn of(word: &str) -> Size {
        match word {
            "1440" => Size::P1440,
            "4k" => Size::P4k,
            _ => Size::P1080,
        }
    }

    /// The word `share_size` has for it.
    pub fn word(self) -> &'static str {
        match self {
            Size::P1080 => "1080",
            Size::P1440 => "1440",
            Size::P4k => "4k",
        }
    }

    /// The recorder's `-s`.
    pub fn limit(self) -> &'static str {
        match self {
            Size::P1080 => "1920x1080",
            Size::P1440 => "2560x1440",
            Size::P4k => "3840x2160",
        }
    }
}

/// What the settings say for one game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// the recorder runs for this game
    pub enabled: bool,
    /// minutes kept
    pub keep_minutes: u32,
    /// the bit rate is the high one
    pub high: bool,
    /// the picture size
    pub size: Size,
    /// the sound
    pub sound: Sound,
    /// the microphone is in
    pub mic: bool,
    /// the ring is kept on disk whatever its length (`share_ring = "disk"`); false: in memory up to [`RAM_LIMIT_S`]
    pub disk: bool,
    /// seconds a quick save takes (one of [`LENGTHS`], within what is kept)
    pub quick_seconds: u32,
}

impl Settings {
    /// Seconds kept.
    pub fn keep_seconds(&self) -> u32 {
        self.keep_minutes * 60
    }

    /// The ring is on disk: asked for, or longer than memory keeps.
    pub fn on_disk(&self) -> bool {
        self.disk || self.keep_seconds() > RAM_LIMIT_S
    }
}

/// The settings for the game with this key (`None`: no game): the game's own choice wins over `share_recording`.
pub fn settings(cfg: &Config, game_key: Option<&str>) -> Settings {
    let own = game_key
        .and_then(|k| cfg.share_for.get(k))
        .map(String::as_str);
    Settings {
        enabled: match own {
            Some("on") => true,
            Some("off") => false,
            _ => cfg.share_recording,
        },
        keep_minutes: keep_minutes(cfg.share_keep_minutes),
        high: cfg.share_quality != "standard",
        size: Size::of(&cfg.share_size),
        sound: match cfg.share_sound.as_str() {
            "game" => Sound::Game,
            "none" => Sound::None,
            _ => Sound::All,
        },
        mic: cfg.share_mic,
        disk: cfg.share_ring == "disk",
        quick_seconds: quick_seconds(
            cfg.share_quick_seconds,
            keep_minutes(cfg.share_keep_minutes) * 60,
        ),
    }
}

/// The audio source text of `-a`, or none. The game's sound is its wine program's stream (`app:<exe>`) and the stream
/// named as PipeWire names it (`app:<name>`, the `application.name` of the game's processes), both in one track; the
/// recorder matches a stream's name against either (case blind). Neither known: all sound.
pub fn audio_source(
    sound: Sound,
    mic: bool,
    game_exe: Option<&str>,
    app_name: Option<&str>,
) -> Option<String> {
    let base = match sound {
        Sound::All => Some("default_output".to_string()),
        Sound::Game => {
            // `|` parts the sources of one track: a name may not carry one
            let mut apps: Vec<String> = Vec::new();
            for a in [game_exe, app_name].into_iter().flatten() {
                let a = a.replace('|', " ");
                let a = a.trim();
                if !a.is_empty() && !apps.iter().any(|x| x.eq_ignore_ascii_case(a)) {
                    apps.push(a.to_string());
                }
            }
            Some(if apps.is_empty() {
                "default_output".to_string()
            } else {
                apps.iter()
                    .map(|a| format!("app:{a}"))
                    .collect::<Vec<_>>()
                    .join("|")
            })
        }
        Sound::None => None,
    };
    match (base, mic) {
        (Some(b), true) => Some(format!("{b}|default_input")),
        (Some(b), false) => Some(b),
        (None, true) => Some("default_input".to_string()),
        (None, false) => None,
    }
}

/// The wine program name of a game from `/proc/<pid>/cmdline` text (NUL separated): the basename of argument 0,
/// only when it ends in `.exe` (case blind). Backslash paths count.
pub fn exe_from_cmdline(cmdline: &[u8]) -> Option<String> {
    let first = cmdline.split(|b| *b == 0).next()?;
    let text = String::from_utf8_lossy(first);
    let base = text.rsplit(['/', '\\']).next()?.trim();
    (base.to_lowercase().ends_with(".exe") && base.len() > 4).then(|| base.to_string())
}

/// The `application.name` PipeWire gives the sound of the processes `pids`, from the JSON of `pactl -f json list
/// clients` and `... list sink-inputs`: the name of a stream of one of those processes, or of a client that is one of
/// them (a stream's own name first). `None`: the game plays no sound yet, or the text is not JSON.
pub fn app_name_from_pactl(clients: &str, sink_inputs: &str, pids: &[u32]) -> Option<String> {
    let (Ok(c), Ok(s)) = (
        serde_json::from_str::<serde_json::Value>(clients),
        serde_json::from_str::<serde_json::Value>(sink_inputs),
    ) else {
        return None;
    };
    let num = |v: &serde_json::Value| v.as_u64().or_else(|| v.as_str()?.trim().parse().ok());
    let pid_of = |o: &serde_json::Value| num(&o["properties"]["application.process.id"]);
    let name_of = |o: &serde_json::Value| -> Option<String> {
        let n = o["properties"]["application.name"].as_str()?.trim();
        (!n.is_empty()).then(|| n.to_string())
    };
    let mine = |p: Option<u64>| p.is_some_and(|p| pids.iter().any(|q| u64::from(*q) == p));
    let clients: Vec<(u64, Option<String>)> = c
        .as_array()
        .into_iter()
        .flatten()
        .filter(|o| mine(pid_of(o)))
        .filter_map(|o| Some((num(&o["index"])?, name_of(o))))
        .collect();
    let streams = s.as_array().into_iter().flatten();
    for o in streams {
        let of_client = num(&o["client"]).and_then(|c| clients.iter().find(|(i, _)| *i == c));
        if of_client.is_none() && !mine(pid_of(o)) {
            continue;
        }
        if let Some(n) = name_of(o).or_else(|| of_client.and_then(|(_, n)| n.clone())) {
            return Some(n);
        }
    }
    None
}

/// Where the recorder puts what it saves before Foyer moves it.
pub fn incoming_dir(videos: &Path) -> PathBuf {
    videos.join("Foyer").join(".incoming")
}

/// Where the clips an earlier recorder left behind go: `<videos>/Foyer/Recovered`.
pub fn recovered_dir(videos: &Path) -> PathBuf {
    videos.join("Foyer").join("Recovered")
}

/// What a sweep of `.incoming` did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Swept {
    /// clips moved to `Foyer/Recovered`
    pub recovered: usize,
    /// empty files removed
    pub removed: usize,
    /// ring folders of a recorder that did not end well (`gsr-replay-*.gsr/`) removed
    pub rings: usize,
}

impl Swept {
    /// Anything was done.
    pub fn any(&self) -> bool {
        self.recovered + self.removed + self.rings > 0
    }
}

/// The one owner of `.incoming`: a console holds it (an advisory lock on `.incoming/.lock`) while its recorder runs,
/// so the sweep of another console leaves the recorder's live ring and half-written clips alone. A crash lets go of it
/// with the process; dropped, it is let go.
pub struct IncomingHold(#[allow(dead_code)] std::fs::File);

/// Take the `.incoming` hold: `None` when another console's recorder holds it (or the folder cannot be made).
pub fn hold_incoming(videos: &Path) -> Option<IncomingHold> {
    use std::os::fd::AsRawFd;
    let inc = incoming_dir(videos);
    std::fs::create_dir_all(&inc).ok()?;
    let f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(inc.join(".lock"))
        .ok()?;
    // SAFETY: flock(2) on a descriptor this process owns; LOCK_NB answers at once instead of waiting
    let r = unsafe { nix::libc::flock(f.as_raw_fd(), nix::libc::LOCK_EX | nix::libc::LOCK_NB) };
    (r == 0).then_some(IncomingHold(f))
}

/// The recorders of this socket whose Foyer is gone, each with the time of its start (a number that is used again is
/// another program). A recorder ends with its Foyer; one that hangs does not hear it and stays for ever.
pub fn left_behind(socket: &Path) -> Vec<(u32, u64)> {
    use std::os::unix::ffi::OsStrExt;
    let of = |pid: u32| -> Option<(u32, u64)> {
        let dir = PathBuf::from(format!("/proc/{pid}"));
        let line = std::fs::read(dir.join("cmdline")).ok()?;
        let args: Vec<&[u8]> = line.split(|b| *b == 0).collect();
        let ours = Path::new(std::ffi::OsStr::from_bytes(args[0])).file_name()?
            == "gpu-screen-recorder"
            && (args.windows(2)).any(|w| w[0] == b"-ipc" && w[1] == socket.as_os_str().as_bytes());
        if !ours {
            return None;
        }
        // behind the name, which may hold anything: the state, the parent (4th), ... the start (22nd)
        let stat = std::fs::read_to_string(dir.join("stat")).ok()?;
        let l: Vec<&str> = stat.rsplit_once(") ")?.1.split(' ').collect();
        let (parent, start) = (l.get(1)?, l.get(19)?.parse().ok()?);
        let parent = std::fs::read_link(format!("/proc/{parent}/exe")).unwrap_or_default();
        // (a Foyer that was replaced while it runs: "lutris-console (deleted)")
        let lives = (parent.file_name()).is_some_and(|n| {
            n.to_string_lossy().trim_end_matches(" (deleted)") == "lutris-console"
        });
        (!lives && l[0] != "Z").then_some((pid, start))
    };
    let all = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    all.filter_map(|e| of(e.file_name().to_str()?.parse().ok()?))
        .collect()
}

/// End the recorders that an earlier Foyer left behind, if they do not end by themselves within `wait` (one that was told
/// to stop may still write its last clip). Returns how many it were. It waits: only on a thread.
pub fn end_left_behind(socket: &Path, wait: Duration) -> usize {
    let before = left_behind(socket);
    if before.is_empty() {
        return 0;
    }
    std::thread::sleep(wait);
    let still = left_behind(socket);
    (still.iter().filter(|p| before.contains(p)))
        // SAFETY: kill(2) takes plain integers.
        .filter(|(pid, _)| unsafe { nix::libc::kill(*pid as i32, nix::libc::SIGKILL) } == 0)
        .count()
}

/// Put in order what an earlier recorder left in `.incoming`, older than `before`: a clip (`Replay_*.mp4`,
/// `Video_*.mp4`) with something in it is moved to `Foyer/Recovered` (a save whose move failed, a recording cut by the
/// end of the console: never deleted), an empty one is removed, and a ring folder of a disk recording
/// (`gsr-replay-<time>.gsr/`, hundreds of MB, left when the recorder was killed) is removed. Nothing outside
/// `.incoming` is touched, nor a link or anything else that is not a plain file or folder. Only for the holder of
/// [`hold_incoming`]: another console's recorder may be writing there.
pub fn sweep_incoming(videos: &Path, before: std::time::SystemTime) -> Swept {
    let mut done = Swept::default();
    let Ok(rd) = std::fs::read_dir(incoming_dir(videos)) else {
        return done;
    };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Ok(meta) = e.metadata() else {
            continue;
        };
        let old = meta.modified().is_ok_and(|t| t < before);
        if !old {
            continue;
        }
        let clip =
            (name.starts_with("Replay_") || name.starts_with("Video_")) && name.ends_with(".mp4");
        let ring = meta.is_dir() && name.starts_with("gsr-replay-") && name.ends_with(".gsr");
        if clip && meta.is_file() {
            if meta.len() == 0 {
                if std::fs::remove_file(e.path()).is_ok() {
                    done.removed += 1;
                }
            } else if recover(&e.path(), &recovered_dir(videos), &name) {
                done.recovered += 1;
            }
        } else if ring && std::fs::remove_dir_all(e.path()).is_ok() {
            done.rings += 1;
        }
    }
    done
}

/// The one other monitor the recorder named when the one asked for was not connected (its log says `display "X" not
/// found, expected one of:` and lists them, after words of its own: `"screen"`, `"screen-direct"`): the one to record
/// instead, or `None` when the log says something else or several could be meant. The last complaint counts: the log
/// holds earlier starts.
pub fn other_monitor(log_tail: &str, asked: &str) -> Option<String> {
    let (_, rest) = log_tail.rsplit_once("not found, expected one of:")?;
    let mut names: Vec<&str> = Vec::new();
    let mut parts = rest.split('"');
    parts.next();
    while let Some(q) = parts.next() {
        if !q.starts_with("screen") && !q.is_empty() && !names.contains(&q) {
            names.push(q);
        }
        parts.next();
    }
    match names.as_slice() {
        [one] if *one != asked => Some((*one).to_string()),
        _ => None,
    }
}

/// The recorder's log says the monitor asked for is not connected.
pub fn monitor_missing(log_tail: &str) -> bool {
    log_tail.contains("not found, expected one of:")
}

/// The recorder's log says the system's `gsr-kms-server`, which reads the screen for it, is of a version it can't talk to.
/// That one comes from the system's own gpu-screen-recorder, so a system update can bring it: another start fails the same way.
pub fn helper_unknown(log_tail: &str) -> bool {
    log_tail.contains("gsr-kms-server speaks no protocol version")
}

/// Move `from` into `dir` under `name` (with " (2)", " (3)" ... before the extension while taken). True: moved.
fn recover(from: &Path, dir: &Path, name: &str) -> bool {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) => (s.to_string(), format!(".{e}")),
        None => (name.to_string(), String::new()),
    };
    let mut to = dir.join(name);
    let mut n = 2;
    while to.exists() {
        to = dir.join(format!("{stem} ({n}){ext}"));
        n += 1;
    }
    move_file(from, &to).is_ok()
}

/// What the recorder is started with.
#[derive(Debug, Clone)]
pub struct Plan {
    /// the output (monitor) name
    pub output: String,
    /// the settings
    pub settings: Settings,
    /// the game's wine program, for "game only" sound
    pub game_exe: Option<String>,
    /// the name PipeWire gives the game's sound, for "game only" sound
    pub app_name: Option<String>,
    /// the videos folder
    pub videos: PathBuf,
    /// the IPC socket
    pub socket: PathBuf,
    /// `hevc_vulkan` first; `hevc` for the retry
    pub vulkan: bool,
}

/// The arguments of the recorder (after the program name).
pub fn args(p: &Plan) -> Vec<String> {
    let keep = p.settings.keep_seconds();
    let inc = incoming_dir(&p.videos).to_string_lossy().into_owned();
    let mut a: Vec<String> = vec![
        "-w".into(),
        p.output.clone(),
        "-f".into(),
        "60".into(),
        "-c".into(),
        "mp4".into(),
        "-k".into(),
        if p.vulkan { "hevc_vulkan" } else { "hevc" }.into(),
        "-bm".into(),
        "cbr".into(),
        "-q".into(),
        if p.settings.high { "20000" } else { "12000" }.into(),
        "-s".into(),
        p.settings.size.limit().into(),
        "-r".into(),
        keep.to_string(),
        "-replay-storage".into(),
        if p.settings.on_disk() { "disk" } else { "ram" }.into(),
    ];
    if let Some(src) = audio_source(
        p.settings.sound,
        p.settings.mic,
        p.game_exe.as_deref(),
        p.app_name.as_deref(),
    ) {
        a.push("-a".into());
        a.push(src);
    }
    for x in [
        "-o".to_string(),
        inc.clone(),
        "-ro".to_string(),
        inc,
        "-ipc".to_string(),
        p.socket.to_string_lossy().into_owned(),
    ] {
        a.push(x);
    }
    a
}

/// The most bytes of a sanitized name: with the stamp, a number and the extension the file name stays under the 255
/// bytes a file system allows, whatever the script.
pub const NAME_BYTES: usize = 120;

/// A game's name made fit for a folder and a file name: no `/`, no control characters, trimmed, 100 characters and
/// [`NAME_BYTES`] bytes at most (cut on a character), no dots at either end, "Game" when nothing is left.
pub fn sanitize(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c == '/' || c == '\\' || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    let mut t: String = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > 100 {
        t = t.chars().take(100).collect();
    }
    while t.len() > NAME_BYTES {
        t.pop();
    }
    let t = t
        .trim_matches(|c: char| c == '.' || c.is_whitespace())
        .to_string();
    if t.is_empty() { "Game".to_string() } else { t }
}

/// The local time as `YYYY-MM-DD HH-MM-SS`.
pub fn stamp_now() -> String {
    // SAFETY: time and localtime_r write only into the zeroed tm owned here
    unsafe {
        let t = nix::libc::time(std::ptr::null_mut());
        let mut tm: nix::libc::tm = std::mem::zeroed();
        nix::libc::localtime_r(&t, &mut tm);
        format!(
            "{:04}-{:02}-{:02} {:02}-{:02}-{:02}",
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday,
            tm.tm_hour,
            tm.tm_min,
            tm.tm_sec
        )
    }
}

/// The path `<base>/Foyer/<Game>/<Game> <stamp>.<ext>`, with " (2)", " (3)" ... before the extension while the
/// file exists.
pub fn target_path(base: &Path, game: &str, stamp: &str, ext: &str) -> PathBuf {
    let g = sanitize(game);
    let dir = base.join("Foyer").join(&g);
    let mut p = dir.join(format!("{g} {stamp}.{ext}"));
    let mut n = 2;
    while p.exists() {
        p = dir.join(format!("{g} {stamp} ({n}).{ext}"));
        n += 1;
    }
    p
}

/// Move `from` (a file the recorder made) to `to`, making the folder; `rename`, or a copy when the two are on
/// other file systems. The copy goes to `<to>.part` first and takes the name only once whole, so a failure half-way
/// (a full disk) leaves no cut clip under the real name, and `from` as it was.
pub fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d)?;
    }
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {
            let part = to.with_extension("part");
            if let Err(e) = std::fs::copy(from, &part).and_then(|_| std::fs::rename(&part, to)) {
                let _ = std::fs::remove_file(&part);
                return Err(e);
            }
            std::fs::remove_file(from)
        }
        Err(e) => Err(e),
    }
}

fn user_dir_from(conf: &str, key: &str, home: &Path) -> Option<PathBuf> {
    for line in conf.lines() {
        let line = line.trim();
        if let Some(v) = line
            .strip_prefix(key)
            .and_then(|r| r.trim_start().strip_prefix('='))
        {
            let v = v.trim().trim_matches('"');
            let v = v.replace("$HOME", &home.to_string_lossy());
            let p = PathBuf::from(v);
            return p.is_absolute().then_some(p);
        }
    }
    None
}

/// The user's pictures folder and videos folder (`user-dirs.dirs`, else `~/Pictures` and `~/Videos`).
pub fn user_dirs() -> (PathBuf, PathBuf) {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let cfg = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".config"));
    let conf = std::fs::read_to_string(cfg.join("user-dirs.dirs")).unwrap_or_default();
    user_dirs_from(&conf, &home)
}

/// [`user_dirs`] for this file text.
pub fn user_dirs_from(conf: &str, home: &Path) -> (PathBuf, PathBuf) {
    (
        user_dir_from(conf, "XDG_PICTURES_DIR", home).unwrap_or_else(|| home.join("Pictures")),
        user_dir_from(conf, "XDG_VIDEOS_DIR", home).unwrap_or_else(|| home.join("Videos")),
    )
}

/// What `status` says.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Status {
    /// the recorder is paused
    pub paused: bool,
    /// a manual recording runs
    pub recording: bool,
    /// seconds of the manual recording
    pub recording_seconds: f64,
    /// seconds the replay holds (paused time not counted)
    pub recorded_seconds: f64,
    /// the replay length plus a little
    pub replay_seconds: f64,
}

/// Read the JSON text of a `status` reply.
pub fn parse_status(text: &str) -> Option<Status> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let f = |k: &str| v.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0);
    let b = |k: &str| v.get(k).and_then(|x| x.as_bool()).unwrap_or(false);
    v.as_object()?;
    Some(Status {
        paused: b("paused"),
        recording: b("recording"),
        recording_seconds: f("recording_seconds"),
        recorded_seconds: f("recorded_seconds"),
        replay_seconds: f("replay_seconds"),
    })
}

/// A connection to the recorder's socket, waited for at most `timeout`. A recorder that hangs takes no calls: once a few
/// wait, the plain `UnixStream::connect` waits for ever, and the thread that was to end the recorder with it.
fn connect(socket: &Path, timeout: Duration) -> std::io::Result<UnixStream> {
    use nix::sys::socket as s;
    let fd = s::socket(
        s::AddressFamily::Unix,
        s::SockType::Stream,
        s::SockFlag::SOCK_CLOEXEC,
        None,
    )?;
    let wait = nix::sys::time::TimeVal::new(
        timeout.as_secs() as _,
        i64::from(timeout.subsec_micros().max(1)) as _,
    );
    s::setsockopt(&fd, s::sockopt::SendTimeout, &wait)?;
    s::connect(
        std::os::fd::AsRawFd::as_raw_fd(&fd),
        &s::UnixAddr::new(socket)?,
    )?;
    Ok(UnixStream::from(fd))
}

/// One request to the recorder's socket and its reply: `Ok(data)` or `Err(message)`. Both the connection and
/// the answer wait at most `timeout`.
pub fn call(
    socket: &Path,
    name: &str,
    data: Option<serde_json::Value>,
    timeout: Duration,
) -> Result<String, String> {
    let mut s = connect(socket, timeout).map_err(|e| format!("connect: {e}"))?;
    s.set_read_timeout(Some(timeout)).ok();
    s.set_write_timeout(Some(timeout)).ok();
    let mut req = serde_json::json!({"id": 1, "name": name});
    if let Some(d) = data {
        req["data"] = d;
    }
    let mut line = req.to_string();
    line.push('\n');
    s.write_all(line.as_bytes())
        .map_err(|e| format!("write: {e}"))?;
    let mut r = BufReader::new(s);
    let mut reply = String::new();
    let n = r.read_line(&mut reply).map_err(|e| format!("read: {e}"))?;
    if n == 0 {
        return Err("the recorder closed the socket".into());
    }
    let v: serde_json::Value =
        serde_json::from_str(reply.trim()).map_err(|e| format!("reply: {e}"))?;
    let data = match v.get("data") {
        Some(serde_json::Value::String(t)) => t.clone(),
        Some(serde_json::Value::Null) | None => String::new(),
        Some(o) => o.to_string(),
    };
    match v.get("result").and_then(|x| x.as_str()) {
        Some("ok") => Ok(data),
        _ => Err(data),
    }
}

/// The recorder answers "settle" within about a quarter of a second and "join" within half a second.
const STEP_WAIT: Duration = Duration::from_millis(700);

/// The two steps of a pause that leaves no trace in a clip, for a game that is stopped meanwhile. `out` true,
/// right after the game was stopped: the recorder still takes in the last pictures and the last sound that were on
/// their way, then it pauses and answers; from then on the screen can show something else. `out` false, before the
/// game goes on: the recorder waits until the screen shows the game as it was and nothing else is heard, then it
/// answers; the first new picture of the game goes on where the recording stood still. A recorder from before
/// this is paused and resumed plainly. The answer is a note for the log.
pub fn pause_step(socket: &Path, out: bool) -> Result<String, String> {
    let step = if out { "settle" } else { "join" };
    match call(socket, "set-paused", Some(step.into()), STEP_WAIT) {
        Err(e) if e.starts_with("expected 'data'") => {
            call(socket, "set-paused", Some(out.into()), STEP_WAIT).map(|_| "plainly".into())
        }
        r => r,
    }
}

/// `status`, read.
pub fn status(socket: &Path, timeout: Duration) -> Result<Status, String> {
    let t = call(socket, "status", None, timeout)?;
    parse_status(&t).ok_or_else(|| format!("status text: {t}"))
}

/// The state of the recorder as the guide sees it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Recorder {
    /// the program was not found
    NotInstalled,
    /// not running: switched off, or no game
    Off,
    /// started, not answering yet
    Starting,
    /// running, with its last status
    Running(Status),
    /// it would not start
    Failed,
    /// it ran, then stopped answering (whoever polls asks again and recovers)
    Silent,
}

/// Polls without an answer, in a row, before a running recorder counts as silent.
pub const MISSES: u32 = 3;
/// The same for a recorder that is still starting (it may take a while to answer the first time).
pub const MISSES_STARTING: u32 = 15;

/// The state after a poll of the recorder, for the console and the overlay alike. An answer makes it running and
/// clears the misses; one miss changes nothing; a miss while a row runs (the recorder is busy writing a clip) does
/// not count at all; [`MISSES`] misses make a running recorder silent, [`MISSES_STARTING`] a starting one.
pub fn after_poll(
    now: &Recorder,
    misses: u32,
    reply: Option<Status>,
    job_running: bool,
) -> (Recorder, u32) {
    if let Some(s) = reply {
        return (Recorder::Running(s), 0);
    }
    if job_running {
        return (now.clone(), misses);
    }
    let misses = misses + 1;
    let next = match now {
        Recorder::Running(_) if misses >= MISSES => Recorder::Silent,
        Recorder::Starting if misses >= MISSES_STARTING => Recorder::Silent,
        r => r.clone(),
    };
    (next, misses)
}

/// What the rows are made from.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    /// a game runs
    pub game: bool,
    /// the recorder
    pub recorder: Recorder,
    /// seconds the recorder keeps
    pub kept_seconds: u32,
    /// the guide is the overlay's (over the game)
    pub overlay: bool,
    /// the screenshot can be taken without the recorder (the overlay hides itself and asks the program once)
    pub fallback_shot: bool,
}

/// One row of the Share tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// the id: `share.shot`, `share.save.<seconds>`, `nav.captures`
    pub id: String,
    /// the label
    pub label: String,
    /// the words beside it
    pub hint: String,
    /// it can be chosen
    pub enabled: bool,
}

/// `m:ss` of whole seconds.
pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn unavailable(r: &Recorder) -> &'static str {
    match r {
        Recorder::NotInstalled => "The recorder is not installed",
        Recorder::Off => "Recording is off",
        Recorder::Starting => "Starting ...",
        Recorder::Failed => "Recording could not start",
        Recorder::Silent => "The recorder is not answering",
        Recorder::Running(_) => "",
    }
}

/// [`unavailable`] for a row that has its name, these words and a sign on one line: at most as long as
/// "Recording is off", or a theme cuts them.
fn unavailable_short(r: &Recorder) -> &'static str {
    match r {
        Recorder::NotInstalled => "Not installed",
        Recorder::Failed => "Could not start",
        Recorder::Silent => "Not answering",
        r => unavailable(r),
    }
}

/// The length that is in the list even when less is kept (then it cannot be chosen).
pub const ALWAYS_SHOWN_S: u32 = 900;

/// The words beside it then: how much is kept. No longer than this, or the name of the row (the longest there is) is
/// cut; "Keep the last" is the setting to change.
fn only_kept(seconds: u32) -> String {
    format!("Only {} min", seconds / 60)
}

/// The rows of the Share tab; none while no game runs.
pub fn rows(st: &State) -> Vec<Row> {
    if !st.game {
        return vec![];
    }
    let why = unavailable(&st.recorder);
    let up = matches!(st.recorder, Recorder::Running(_));
    let mut out = vec![];
    let shot_ok = up || (st.fallback_shot && !matches!(st.recorder, Recorder::NotInstalled));
    out.push(Row {
        id: "share.shot".into(),
        label: "Take screenshot".into(),
        hint: if shot_ok { String::new() } else { why.into() },
        enabled: shot_ok,
    });
    for (secs, words) in lengths_for(st.kept_seconds) {
        out.push(Row {
            id: format!("share.save.{secs}"),
            label: format!("Save the last {words}"),
            hint: why.into(),
            enabled: up,
        });
    }
    if st.kept_seconds < ALWAYS_SHOWN_S {
        // always there, so it is known to exist; the setting "Keep the last" makes it work
        out.push(Row {
            id: format!("share.save.{ALWAYS_SHOWN_S}"),
            label: "Save the last 15 minutes".into(),
            hint: if up {
                only_kept(st.kept_seconds)
            } else {
                why.into()
            },
            enabled: false,
        });
    }
    out.push(Row {
        id: "nav.captures".into(),
        label: "Capture settings".into(),
        hint: String::new(),
        enabled: true,
    });
    out
}

/// The rows as the guide shows them (Theme API 1.34): three rows, and the rows that open under the second.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Menu {
    /// `GuideMenu.share`: `share.shot`, `share.save` (opens the options), `nav.captures`
    pub top: Vec<Row>,
    /// `GuideMenu.share-options` while they are open: every `share.save.<seconds>`
    pub options: Vec<Row>,
}

/// The id of the row that opens the options.
pub const SAVE_ROW: &str = "share.save";

/// [`rows`] sorted into the three rows and the options; both empty while no game runs.
pub fn menu(st: &State) -> Menu {
    let (options, mut top): (Vec<Row>, Vec<Row>) = rows(st)
        .into_iter()
        .partition(|r| save_seconds(&r.id).is_some());
    if top.is_empty() {
        return Menu::default();
    }
    let hint = match &st.recorder {
        Recorder::Running(s) if s.recording => {
            // from 100 minutes on the clock takes a digit more
            let word = if s.recording_seconds < 6000.0 {
                "Recording"
            } else {
                "Rec"
            };
            format!("{word} \u{b7} {}", clock(s.recording_seconds))
        }
        r => unavailable_short(r).to_string(),
    };
    let save = Row {
        id: SAVE_ROW.into(),
        label: "Save gameplay".into(),
        hint,
        enabled: options.iter().any(|r| r.enabled),
    };
    if !top[0].enabled {
        top[0].hint = unavailable_short(&st.recorder).into();
    }
    // after the screenshot, before the settings
    top.insert(1, save);
    Menu { top, options }
}

/// [`menu`] for the theme that shows it. `dropdown` false: a theme older than 1.34, which cannot draw the options; it
/// gets every row in the tab itself, as 1.25 had them.
pub fn menu_for(st: &State, dropdown: bool) -> Menu {
    if dropdown {
        return menu(st);
    }
    Menu {
        top: rows(st),
        options: vec![],
    }
}

/// What the console tells the overlay about Share (a field of [`crate::guide::GuideSnapshot`]; none: no Share tab).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Facts {
    /// the recorder as the console last knew it
    pub recorder: Recorder,
    /// seconds the recorder keeps
    pub kept_seconds: u32,
    /// the recorder's socket
    pub socket: PathBuf,
    /// the game's name for the folders
    pub game_name: String,
    /// the pictures folder (screenshots go to `Foyer/<Game>` in it)
    pub pictures: PathBuf,
    /// the videos folder
    pub videos: PathBuf,
    /// the output (monitor) name; "" when not known
    pub output: String,
    /// the recorder program; empty when not installed
    pub program: PathBuf,
}

impl Facts {
    /// The state the rows are made from, for the overlay (over a game).
    pub fn state(&self) -> State {
        State {
            game: true,
            recorder: self.recorder.clone(),
            kept_seconds: self.kept_seconds,
            overlay: true,
            fallback_shot: !self.program.as_os_str().is_empty() && !self.output.is_empty(),
        }
    }
}

/// The name of the Share tab.
pub const TAB_NAME: &str = "Share";

/// `GuideMenu.all-tabs`: the tab names, then the Share tab when it is there.
pub fn all_tabs(tabs: &[String], share: bool) -> Vec<String> {
    let mut v = tabs.to_vec();
    if share {
        v.push(TAB_NAME.to_string());
    }
    v
}

/// The toast after a screenshot.
pub const TOAST_SHOT: &str = "Screenshot saved";
/// The toast when a screenshot failed.
pub const TOAST_SHOT_FAILED: &str = "The screenshot could not be saved.";
/// The toast when the monitor to record is not connected and no other one could be taken instead.
pub const TOAST_NO_MONITOR: &str = "The monitor to record is not connected: nothing is recorded.";
/// The toast when a clip failed.
pub const TOAST_CLIP_FAILED: &str = "The clip could not be saved.";
/// The toast when a manual recording began.
pub const TOAST_REC_STARTED: &str = "Recording started";
/// The toast when the system's part of the recorder is of a version ours can't talk to ([`helper_unknown`]).
pub const TOAST_HELPER: &str =
    "A system update does not fit Foyer's recorder: nothing is recorded.";
/// The toast when the recorder would not start.
pub const TOAST_FAILED: &str = "Recording could not start.";
/// The toast when the recorder ended in the middle of a game and could not be started again.
pub const TOAST_DIED: &str = "Recording stopped and could not be started again.";
/// The toast of a quick save with no recorder to save from.
pub const TOAST_NO_RECORDER: &str = "Nothing is recorded right now.";

/// The toast after a saved clip: the length asked for, the seconds the recorder really held.
pub fn toast_clip(asked: u32, recorded: f64) -> String {
    if recorded < 15.0 {
        return "Clip saved".into();
    }
    let got = (asked as f64).min(recorded);
    let (_, words) = LENGTHS
        .iter()
        .min_by(|a, b| {
            (a.0 as f64 - got)
                .abs()
                .partial_cmp(&(b.0 as f64 - got).abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .copied()
        .unwrap_or(LENGTHS[0]);
    format!("Saved the last {words}")
}

/// The toast after a manual recording ended.
pub fn toast_recording(seconds: f64) -> String {
    format!("Recording saved ({})", clock(seconds))
}

/// The seconds of a `share.save.<seconds>` id.
pub fn save_seconds(id: &str) -> Option<u32> {
    id.strip_prefix("share.save.")?.parse().ok()
}

#[path = "share_act.rs"]
pub mod act;

#[cfg(test)]
#[path = "share_tests.rs"]
mod tests;
