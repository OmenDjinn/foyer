//! The strip of recent captures and the picture-in-picture preview of the Share tab (Theme API 1.34, `Captures`),
//! as one state machine for both hosts: the console and the in-game overlay feed it the theme's words
//! ([`ShareTab::nudge`], [`ShareTab::act`], [`ShareTab::share_drop`]), call [`ShareTab::tick`] as often as
//! [`ShareTab::every`] says, and turn [`ShareTab::view`] into `CapturesState`. No GUI type is here.
//!
//! * Everything slow runs on threads and comes back in `tick`: the scan, one thumbnail at a time, the decoding of a
//!   screenshot, the start and the end of the player, the move to the trash.
//! * A player that arrives after its preview was closed is ended at once: it never plays on unseen.
//! * A clip pauses while the delete question is up and goes on when the answer is no.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use crate::captures::{self, Capture, Kind};
use crate::guide_pictures::{self, Shape, Size};
use crate::preview::{self, Event, Frames, State};
use crate::share;
use crate::trim::{Cut, Fail, Save};
use crate::ui_words::tr;

/// The captures the strip holds at most.
pub const MAX: usize = 30;

/// Thumbnails are kept this many cards around the cursor.
const KEEP: usize = 4;
/// The cards that get a thumbnail, by their distance from the cursor, nearest first.
const WANT: [i64; 6] = [0, 1, -1, 2, -2, 3];
/// How long to wait when another program makes the same thumbnail.
const BUSY: Duration = Duration::from_millis(500);
/// No new picture for this long is a pause and no slow one.
const STILL: Duration = Duration::from_millis(250);
/// `act("rewind")` and `act("forward")` go this far, in seconds.
pub const SKIP_S: f64 = 5.0;
/// A skip forward stops this far before the end: the clip loops, so the end itself would be the start again.
const TAIL_S: f64 = 0.5;
/// A time this near to where a skip went is told from there; an older one, still on its way, is not.
const NEAR_S: f64 = 1.5;
/// A skip shorter than this goes nowhere, in seconds.
const NO_SKIP_S: f64 = 0.05;
/// Left or Right this soon after it went to another capture is the same hold, or the same row of presses (a held key
/// repeats after 0.4 s first, then faster): it goes on through the captures.
const BROWSE: Duration = Duration::from_millis(500);
/// How long a skip waits for the player at most.
const LANDING: Duration = Duration::from_millis(1500);

/// Straight RGBA pixels, `w * h * 4` bytes.
#[derive(PartialEq, Eq)]
pub struct Pixels {
    /// the width
    pub w: u32,
    /// the height
    pub h: u32,
    /// the bytes
    pub rgba: Vec<u8>,
}

impl std::fmt::Debug for Pixels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pixels({}x{})", self.w, self.h)
    }
}

/// A started player.
pub type Playing = Box<dyn Frames + Send>;

/// Starts a player: the clip, the size of a picture, with sound. Runs on a thread of its own.
pub type Starter = Arc<dyn Fn(&Path, (u32, u32), bool) -> Result<Playing, String> + Send + Sync>;

/// The [`Starter`] of the real program: [`preview::start`].
pub fn starter() -> Starter {
    Arc::new(|path, size, sound| preview::start(path, size, sound).map(|p| Box::new(p) as Playing))
}

/// The size of the grown preview's frames for a 16:9 window of this height: three quarters of it, never more than a
/// 1080 clip has (even numbers). 1080 gives 1440 x 810, 1440 gives 1920 x 1080.
pub fn pip_size(window_height: u32) -> (u32, u32) {
    let h = (window_height.saturating_mul(3) / 4).clamp(360, 1080) & !1;
    ((h * 16 / 9) & !1, h)
}

/// What the host has to do after [`ShareTab::act`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Nothing more than showing [`ShareTab::view`].
    None,
    /// Open this folder in the file manager.
    Folder(PathBuf),
    /// Ask before deleting; the answer comes back as `act("confirm")` or `act("cancel")`.
    AskDelete {
        /// the question
        title: String,
        /// the line under it
        line: String,
    },
}

/// What [`ShareTab::tick`] found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tick {
    /// There is a new picture: read [`ShareTab::picture`] now, before the next tick.
    pub frame: bool,
    /// [`ShareTab::view`] may be different.
    pub changed: bool,
    /// A toast and whether it is good news.
    pub said: Option<(String, bool)>,
}

/// One card of the strip.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// the id ([`captures::id`])
    pub id: String,
    /// "clip" or "shot"
    pub kind: &'static str,
    /// the game
    pub title: String,
    /// "Today 23:57 · 0:30"
    pub line: String,
    /// "0:30", "" for a screenshot or an unmeasured clip
    pub length_text: String,
    /// "Today 23:57"
    pub when_text: String,
    /// the thumbnail; the same `Arc` as long as the picture is the same
    pub thumb: Option<Arc<Pixels>>,
}

/// One row of the preview's menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuRow {
    /// the id: `act("menu:<id>")` runs it
    pub id: &'static str,
    /// the label
    pub label: &'static str,
    /// a line under it, "" for none
    pub hint: &'static str,
}

/// All words and numbers of `Captures`, except the moving picture ([`ShareTab::picture`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    /// the cards, newest first
    pub items: Vec<Item>,
    /// the words when there is nothing; "" until the folders were read
    pub empty_text: String,
    /// the card the strip is on
    pub cursor: usize,
    /// the grown capture, "" when none
    pub preview_id: String,
    /// "", "poster", "playing", "paused", "ended" or "failed"
    pub preview_state: &'static str,
    /// there is a picture to show in place of the thumbnail
    pub preview_has_image: bool,
    /// 0 to 1
    pub preview_progress: f32,
    /// "0:12 / 0:30", "" for a screenshot
    pub preview_time_text: String,
    /// a step back in the clip has nowhere to go (1.49); not said of a screenshot
    pub preview_at_start: bool,
    /// a step on has nowhere to go (1.49)
    pub preview_at_end: bool,
    /// what went wrong, else ""
    pub preview_note: String,
    /// the legend: glyph and label
    pub preview_hints: Vec<(&'static str, String)>,
    /// the menu is open
    pub menu_open: bool,
    /// its title
    pub menu_title: String,
    /// its rows (labels not translated yet)
    pub menu: Vec<MenuRow>,
    /// a clip is being trimmed (1.46)
    pub trim: trim::TrimView,
}

/// The rows of every capture's menu; that of a clip begins with "Trim" where the theme can show it.
pub const MENU: [MenuRow; 2] = [
    MenuRow {
        id: "folder",
        label: "Open folder",
        hint: "",
    },
    MenuRow {
        id: "delete",
        label: "Delete",
        hint: "",
    },
];

/// A capture grown out of its card.
struct Grown {
    id: String,
    cap: Capture,
    /// tells a late answer of a thread from one for this preview
    seq: u64,
    player: Option<Playing>,
    /// the slot of the newest picture
    slot: Option<usize>,
    /// the decoded screenshot
    shot: Option<Arc<Pixels>>,
    pos: f64,
    dur: f64,
    ended: bool,
    failed: bool,
    /// the user paused it
    hold: bool,
    /// a skip the player has not answered yet
    skip: Option<Skip>,
    /// it is being trimmed
    trim: Option<trim::Trim>,
    pace: Shown,
}

/// A skip on its way. The bar and the time stand where it goes from the press on.
struct Skip {
    /// the first look at the player after it
    since: Option<Instant>,
    /// the player told a time from there
    told: bool,
    /// a picture came after it
    drawn: bool,
}

/// The seconds between two places of a clip that loops: its end is next to its start.
fn apart(a: f64, b: f64, dur: f64) -> f64 {
    let d = (a - b).abs();
    if dur > 0.0 { d.min((dur - d).abs()) } else { d }
}

impl Grown {
    /// There is something to skip in: a clip that plays (or stands).
    fn skips(&self) -> bool {
        self.cap.kind == Kind::Clip && !self.failed
    }

    /// Whether a step back in the clip, and one on, has nowhere to go.
    fn ends(&self) -> (bool, bool) {
        match &self.trim {
            Some(t) => self.trim_ends(t),
            // nothing it could seek in yet, as in `skip`
            None if self.player.is_none() || self.slot.is_none() => (true, true),
            None => {
                let last = self.dur - TAIL_S - NO_SKIP_S;
                (self.pos < NO_SKIP_S, self.dur > 0.0 && self.pos > last)
            }
        }
    }

    /// The clip goes this many seconds on (or back), and stays within itself. True when it went.
    fn skip(&mut self, by: f64) -> bool {
        // before the first picture the player has nothing it could seek in
        let (Some(p), Some(_)) = (&mut self.player, self.slot) else {
            return false;
        };
        let to = self.pos + by;
        let to = if by > 0.0 && self.dur > 0.0 {
            to.min(self.dur - TAIL_S).max(self.pos)
        } else {
            to.max(0.0)
        };
        if (to - self.pos).abs() < NO_SKIP_S {
            return false;
        }
        p.seek(to);
        self.pos = to;
        self.ended = false;
        self.skip = Some(Skip {
            since: None,
            told: false,
            drawn: false,
        });
        true
    }
}

/// How smoothly the clip was shown, for the log: the new pictures one tick after another found.
#[derive(Default)]
struct Shown {
    last: Option<Instant>,
    /// the time between pictures, how many, and the longest one
    all: (Duration, u32, Duration),
}

impl Shown {
    fn add(&mut self, now: Instant) {
        let gap = self.last.replace(now).map(|l| now.duration_since(l));
        // a longer one is a pause, or the clip starting over
        if let Some(gap) = gap.filter(|g| *g < STILL) {
            self.all = (self.all.0 + gap, self.all.1 + 1, self.all.2.max(gap));
        }
    }

    fn line(&self) -> Option<String> {
        let (sum, n, long) = self.all;
        (n > 0).then(|| {
            format!(
                "the clip was shown at {:.1} pictures a second ({n} pictures, the longest wait {:.0} ms)",
                f64::from(n) / sum.as_secs_f64(),
                long.as_secs_f64() * 1000.0
            )
        })
    }
}

/// Where a starting player is handed over. The lock makes the close and the arrival exclude each other.
#[derive(Default)]
struct Dock {
    seq: u64,
    arrived: Option<Result<Playing, String>>,
}

enum Thumb {
    Got(Arc<Pixels>, Option<Duration>),
    Busy,
    Failed,
}

enum Msg {
    Scanned(u64, Vec<Capture>),
    Thumb(String, Thumb),
    Shot(u64, Result<Arc<Pixels>, String>),
    Started,
    Trashed(String, Result<(), String>),
    Strip(u64, Result<Arc<Pixels>, String>),
    Trimmed(u64, Save, Result<(Cut, trim::Card), Fail>),
}

/// The state of the strip, the preview and the dropdown.
pub struct ShareTab {
    pictures: PathBuf,
    videos: PathBuf,
    /// only the captures of this game: the name of its folder
    only: Option<String>,
    cache: PathBuf,
    trash: PathBuf,
    start: Starter,
    size: (u32, u32),
    /// 1.49: how large a card's picture is drawn
    thumb_size: Option<Size>,
    sound: bool,
    /// the Share tab is on the screen
    shown: bool,
    /// the folders were read at least once
    scanned: bool,
    scan_seq: u64,
    list: Vec<(String, Capture)>,
    cursor: usize,
    drop_open: bool,
    thumbs: HashMap<String, Arc<Pixels>>,
    no_thumb: HashSet<String>,
    thumb_job: Option<String>,
    /// thumbnails another maker holds, and when to look again
    busy: HashMap<String, Instant>,
    grown: Option<Grown>,
    /// when `act("rewind")` or `act("forward")` last went to another capture
    browsed: Option<Instant>,
    menu: bool,
    asking: bool,
    seq: u64,
    dock: Arc<Mutex<Dock>>,
    /// the Captures page's shape; `None` for the strip
    wall: Option<wall::Wall>,
    /// the capture the delete question is about
    doomed: String,
    /// the theme can show a clip being trimmed
    trims: bool,
    /// a part of a clip is being saved
    saving: bool,
    tools: trim::Tools,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    jobs: usize,
}

fn lock(d: &Mutex<Dock>) -> MutexGuard<'_, Dock> {
    d.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ends a player on a thread: it can take a third of a second.
fn end(mut p: Playing) {
    let (tx, rx) = channel::<Playing>();
    let spawned = std::thread::Builder::new()
        .name("lco-fpv-end".into())
        .spawn(move || {
            if let Ok(mut p) = rx.recv() {
                p.stop();
            }
        });
    match spawned {
        Ok(_) => {
            let _ = tx.send(p);
        }
        Err(_) => p.stop(),
    }
}

/// Opens a picture and cuts it down to fit into `size` (never up).
fn decode(path: &Path, size: (u32, u32)) -> Result<Arc<Pixels>, String> {
    let img = image::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let img = if img.width() > size.0 || img.height() > size.1 {
        img.thumbnail(size.0, size.1)
    } else {
        img
    };
    let img = img.into_rgba8();
    let (w, h) = img.dimensions();
    Ok(Arc::new(Pixels {
        w,
        h,
        rgba: img.into_raw(),
    }))
}

/// Removes the thumbnail, the large one and the length kept for a capture that is gone.
fn forget_thumb(cache: &Path, id: &str) {
    for ext in ["jpg", "large.jpg", "len"] {
        let _ = std::fs::remove_file(cache.join(format!("{id}.{ext}")));
    }
}

/// How large the kept thumbnails are, at most ([`captures::make_thumb`]).
const SMALL: Size = (320, 180);

/// The small picture in the file `path`: exactly `size` large, else all of it, at most [`SMALL`].
fn small(path: &Path, size: Option<Size>) -> Result<Arc<Pixels>, String> {
    let Some((w, h)) = size else {
        return decode(path, SMALL);
    };
    let img = guide_pictures::draw(path, Shape::Fill(w, h))?;
    let rgba = image::DynamicImage::from(img).into_rgba8().into_raw();
    Ok(Arc::new(Pixels { w, h, rgba }))
}

/// The picture of a card that is drawn larger than a thumbnail is: of the capture itself, and kept beside its thumbnail. One file for
/// each capture: a smaller card has its picture from the same one.
fn large(cache: &Path, id: &str, cap: &Capture, size: Option<Size>) -> Option<Arc<Pixels>> {
    let (w, h) = size.filter(|s| s.0 > SMALL.0 || s.1 > SMALL.1)?;
    let file = cache.join(format!("{id}.large.jpg"));
    if !image::image_dimensions(&file).is_ok_and(|(a, b)| a >= w && b >= h) {
        // both hosts may make it: each writes its own file, the last one stays
        let part = cache.join(format!("{id}.large.{}.part", std::process::id()));
        let made = guide_pictures::write(&cap.path, Shape::Fill(w, h), &part)
            .and_then(|()| std::fs::rename(&part, &file).map_err(|e| e.to_string()));
        if let Err(e) = made {
            tracing::debug!("no large picture of {}: {e}", cap.path.display());
            let _ = std::fs::remove_file(&part);
            return None;
        }
    }
    small(&file, size).ok()
}

/// The thumbnail of a capture: from the cache, else made now.
fn thumb_of(cache: &Path, id: &str, cap: &Capture, size: Option<Size>) -> Thumb {
    let file = cache.join(format!("{id}.jpg"));
    // (the small one is there first: a clip's length is written with it)
    let got = |p| {
        let p = large(cache, id, cap, size).unwrap_or(p);
        Thumb::Got(p, captures::read_len(cache, id))
    };
    if let Ok(p) = small(&file, size) {
        return got(p);
    }
    match captures::make_thumb(cap, &file) {
        Ok(()) => small(&file, size).map_or(Thumb::Failed, got),
        Err(e) if e == "busy" => Thumb::Busy,
        Err(e) => {
            tracing::warn!("no thumbnail: {e}");
            Thumb::Failed
        }
    }
}

impl ShareTab {
    /// For the captures under these two folders ([`share::user_dirs`], [`share::Facts`]).
    pub fn new(pictures: PathBuf, videos: PathBuf, start: Starter) -> ShareTab {
        let (tx, rx) = channel();
        ShareTab {
            pictures,
            videos,
            only: None,
            cache: captures::thumb_dir(),
            trash: crate::trash::trash_dir(),
            start,
            size: pip_size(0),
            thumb_size: None,
            sound: true,
            shown: false,
            scanned: false,
            scan_seq: 0,
            list: Vec::new(),
            cursor: 0,
            drop_open: false,
            thumbs: HashMap::new(),
            no_thumb: HashSet::new(),
            thumb_job: None,
            busy: HashMap::new(),
            grown: None,
            browsed: None,
            menu: false,
            asking: false,
            seq: 0,
            dock: Arc::default(),
            wall: None,
            doomed: String::new(),
            trims: false,
            saving: false,
            tools: trim::Tools::default(),
            tx,
            rx,
            jobs: 0,
        }
    }

    /// Other folders for the thumbnails and the trash (tests, fixtures).
    pub fn with_dirs(mut self, cache: PathBuf, trash: PathBuf) -> ShareTab {
        self.cache = cache;
        self.trash = trash;
        self
    }

    /// 1.49: the pictures of the cards come exactly so large, for a theme that says how large it draws them; `None`: at most 320 x 180.
    /// Those that are there stay as they are.
    pub fn set_thumb_size(&mut self, size: Option<Size>) {
        self.thumb_size = size;
    }

    /// Only the captures of the game with this name (`None`: of every game). Those of the game before go at once, with a
    /// preview of one of them.
    pub fn set_game(&mut self, name: Option<&str>) {
        let only = name.map(share::sanitize);
        if only == self.only {
            return;
        }
        self.only = only;
        self.close_preview();
        self.list.clear();
        self.cursor = 0;
        self.scanned = false;
        self.scan_seq += 1; // a scan under way is of the game before
        self.refresh();
    }

    /// The size of the next preview ([`pip_size`]).
    pub fn set_size(&mut self, size: (u32, u32)) {
        self.size = size;
    }

    /// Whether the next clip has sound (it does unless told otherwise).
    pub fn set_sound(&mut self, on: bool) {
        self.sound = on;
    }

    /// Runs `f` on a thread; `lost` is the answer when it panics.
    fn work(&mut self, lost: Msg, f: impl FnOnce() -> Msg + Send + 'static) {
        let tx = self.tx.clone();
        let spawned = std::thread::Builder::new()
            .name("lco-captures".into())
            .spawn(move || {
                let m = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or(lost);
                let _ = tx.send(m);
            });
        match spawned {
            Ok(_) => self.jobs += 1,
            Err(e) => tracing::warn!("no thread for the captures: {e}"),
        }
    }

    fn scan(&mut self) {
        self.scan_seq += 1;
        let max = if self.wall.is_some() { usize::MAX } else { MAX };
        let (seq, pictures, videos, only, cache) = (
            self.scan_seq,
            self.pictures.clone(),
            self.videos.clone(),
            self.only.clone(),
            self.cache.clone(),
        );
        // a scan that broke says nothing: the list stays as it is
        self.work(Msg::Started, move || {
            let list = captures::scan_with(&pictures, &videos, only.as_deref(), max, &cache);
            Msg::Scanned(seq, list)
        });
    }

    /// The Share tab came on the screen: read the folders again.
    pub fn show(&mut self) {
        self.shown = true;
        self.scan();
    }

    /// A row made a new capture: read the folders again.
    pub fn refresh(&mut self) {
        if self.shown {
            self.scan();
        }
    }

    /// Another tab was opened: the preview, its menu and the dropdown close; the cards stay for the way back.
    pub fn leave(&mut self) {
        self.close_preview();
        self.drop_open = false;
        self.shown = false;
    }

    /// The guide closed: as [`Self::leave`], the pictures are given back and the strip starts at the newest.
    pub fn rest(&mut self) {
        self.leave();
        let mut thumbs = std::mem::take(&mut self.thumbs);
        thumbs.retain(|id, _| self.kept().any(|(i, _)| i == id));
        self.thumbs = thumbs;
        self.no_thumb = HashSet::new();
        self.busy.clear();
        self.cursor = 0;
    }

    /// The Share tab is on the screen.
    pub fn shown(&self) -> bool {
        self.shown
    }

    // ------------------------------------------------------------ the dropdown

    /// `GuideMenu.share-drop`: "open", "close" or "toggle"; true when it changed.
    pub fn share_drop(&mut self, what: &str) -> bool {
        let open = match what {
            "open" => true,
            "close" => false,
            "toggle" => !self.drop_open,
            _ => return false,
        };
        if open {
            self.close_preview();
        }
        std::mem::replace(&mut self.drop_open, open) != open
    }

    /// `GuideMenu.share-options`: the rows while they are open. They close by themselves when none can be chosen.
    pub fn options<'a>(&mut self, m: &'a share::Menu) -> &'a [share::Row] {
        if !m.options.iter().any(|r| r.enabled) {
            self.drop_open = false;
        }
        if self.drop_open { &m.options } else { &[] }
    }

    /// The options are open.
    pub fn drop_is_open(&self) -> bool {
        self.drop_open
    }

    /// The delete question waits for its answer. It can end without one: whatever closes the preview ends it.
    pub fn asking(&self) -> bool {
        self.asking
    }

    /// A capture is large, with no menu, question or trimming over it: the next `act("close")` closes it.
    pub fn is_plainly_grown(&self) -> bool {
        self.grown.is_some() && !self.menu && !self.asking && self.trimming().is_none()
    }

    /// A row of the Share tab is about to run (not `share.save`, which is [`Self::share_drop`]): the preview and
    /// the options close, so neither is in a screenshot.
    pub fn row_runs(&mut self) {
        self.close_preview();
        self.drop_open = false;
    }

    // ------------------------------------------------------------ the strip and the preview

    /// `Captures.nudge`: the next older (+) or newer (-) capture; a grown preview goes along. True when it moved.
    pub fn nudge(&mut self, by: i32) -> bool {
        if self.trimming().is_some() {
            return self.trim_step(by);
        }
        if self.list.is_empty() || self.menu || self.asking {
            return false;
        }
        let last = self.list.len() as i64 - 1;
        let to = (self.cursor as i64 + i64::from(by)).clamp(0, last) as usize;
        if to == self.cursor {
            return false;
        }
        self.cursor = to;
        if self.grown.is_some() {
            self.grow();
        }
        true
    }

    /// `Captures.act`; `now` words the delete question.
    pub fn act(&mut self, what: &str, now: SystemTime) -> Effect {
        if what == "away" {
            // the theme shows something else now
            self.close_preview();
            return Effect::None;
        }
        if self.trimming().is_some() {
            self.trim_act(what, Instant::now());
            return Effect::None;
        }
        match what {
            "open" if self.grown.is_none() => self.grow(),
            "toggle" if !self.menu && !self.asking => {
                if let Some(g) = &mut self.grown
                    && g.cap.kind == Kind::Clip
                    && !g.failed
                {
                    g.hold = !g.hold;
                }
                self.sync();
            }
            "rewind" => self.skip(-1, Instant::now()),
            "forward" => self.skip(1, Instant::now()),
            "close" => {
                if self.asking {
                    self.asking = false;
                    self.sync();
                } else if self.menu {
                    self.menu = false;
                } else {
                    self.close_preview();
                }
            }
            // on the wall the small menu opens over a card too
            "menu" if !self.asking && self.target().is_some() => self.menu = true,
            "menu-close" => self.menu = false,
            "menu:trim" if self.menu => self.trim_begin(),
            "menu:folder" if self.menu => {
                let dir = self
                    .target()
                    .and_then(|(_, c)| c.path.parent())
                    .map(Path::to_path_buf);
                self.close_preview();
                return dir.map_or(Effect::None, Effect::Folder);
            }
            "menu:delete" if self.menu => {
                let Some((id, cap)) = self.target() else {
                    return Effect::None;
                };
                let title = match cap.kind {
                    Kind::Clip => tr("Delete this clip?"),
                    Kind::Shot => tr("Delete this screenshot?"),
                };
                let line = format!("{}, {}", cap.game, captures::line(cap, now));
                self.doomed = id.to_string();
                self.menu = false;
                self.asking = true;
                self.sync();
                return Effect::AskDelete { title, line };
            }
            "cancel" if self.asking => {
                self.asking = false;
                self.sync();
            }
            "confirm" if self.asking => self.delete(),
            _ => {}
        }
        Effect::None
    }

    /// `Captures.act("rewind")` (-1) and `act("forward")` (1): [`SKIP_S`] back or on in the clip, playing or paused. A
    /// screenshot, or a clip that cannot be played, has nothing to skip in: the capture before or after it then, and a
    /// direction held there goes on over the clips instead of skipping in the first one it meets.
    fn skip(&mut self, dir: i32, now: Instant) {
        if self.menu || self.asking {
            return;
        }
        let browsing = self
            .browsed
            .take()
            .is_some_and(|t| now.duration_since(t) < BROWSE);
        match &mut self.grown {
            Some(g) if g.skips() && !browsing => {
                g.skip(SKIP_S * f64::from(dir));
            }
            Some(_) => {
                self.browsed = Some(now);
                self.nudge(dir);
            }
            None => {}
        }
    }

    /// Whether `act("rewind")`, and `act("forward")`, changes nothing in the clip that is grown. Neither over a screenshot: the capture before
    /// or after it comes there, and a theme knows from the cursor whether there is one.
    fn ends(&self) -> (bool, bool) {
        let Some(g) = self.grown.as_ref().filter(|g| g.skips()) else {
            return (false, false);
        };
        // a direction that is held goes on over the captures, the clips among them too: [`ShareTab::skip`]
        if g.trim.is_none() && self.browsed.is_some_and(|t| t.elapsed() < BROWSE) {
            return (self.cursor == 0, self.cursor + 1 >= self.list.len());
        }
        g.ends()
    }

    /// What the menu and the question are about: the grown capture, else (on the wall) the card under the cursor.
    fn target(&self) -> Option<(&str, &Capture)> {
        match &self.grown {
            Some(g) => Some((&g.id, &g.cap)),
            None => self
                .wall
                .as_ref()
                .and_then(|_| self.list.get(self.cursor))
                .map(|(i, c)| (i.as_str(), c)),
        }
    }

    /// Closes the preview with its menu and its question.
    pub fn close_preview(&mut self) {
        self.menu = false;
        self.asking = false;
        let Some(g) = self.grown.take() else {
            return;
        };
        if let Some(line) = g.pace.line() {
            tracing::info!("{line}");
        }
        self.seq += 1;
        let arrived = {
            let mut d = lock(&self.dock);
            d.seq = self.seq;
            d.arrived.take()
        };
        if let Some(Ok(p)) = arrived {
            end(p);
        }
        if let Some(p) = g.player {
            end(p);
        }
    }

    /// Grows the card the strip is on (in place of the one that is grown).
    fn grow(&mut self) {
        self.close_preview();
        self.drop_open = false;
        let Some((id, cap)) = self.list.get(self.cursor).cloned() else {
            return;
        };
        self.seq += 1;
        let seq = self.seq;
        lock(&self.dock).seq = seq;
        let size = self.size;
        match cap.kind {
            Kind::Shot => {
                let path = cap.path.clone();
                self.work(Msg::Shot(seq, Err("panic".into())), move || {
                    Msg::Shot(seq, decode(&path, size))
                });
            }
            Kind::Clip => {
                let (start, dock, path, sound) = (
                    self.start.clone(),
                    self.dock.clone(),
                    cap.path.clone(),
                    self.sound,
                );
                self.work(Msg::Started, move || {
                    if lock(&dock).seq != seq {
                        return Msg::Started; // closed before it began
                    }
                    let got = start(&path, size, sound);
                    let mut d = lock(&dock);
                    if d.seq == seq {
                        d.arrived = Some(got);
                    } else {
                        drop(d);
                        if let Ok(mut p) = got {
                            p.stop();
                        }
                    }
                    Msg::Started
                });
            }
        }
        self.grown = Some(Grown {
            id,
            dur: cap.len.map_or(0.0, |l| l.as_secs_f64()),
            cap,
            seq,
            player: None,
            slot: None,
            shot: None,
            pos: 0.0,
            ended: false,
            failed: false,
            hold: false,
            skip: None,
            trim: None,
            pace: Shown::default(),
        });
    }

    /// Makes the player do what the user and the question ask for.
    fn sync(&mut self) {
        let asking = self.asking;
        // (while it is trimmed the player does what the trimming says)
        if let Some(g) = &mut self.grown
            && g.trim.is_none()
        {
            let hold = g.hold || asking;
            if let Some(p) = &mut g.player {
                match p.state() {
                    State::Playing if hold => p.pause(),
                    State::Paused if !hold => p.resume(),
                    _ => {}
                }
            }
        }
    }

    fn delete(&mut self) {
        let id = self.doomed.clone();
        let asked = match &self.grown {
            Some(g) if g.id == id => Some(&g.cap),
            _ => self.list.iter().find(|(i, _)| *i == id).map(|(_, c)| c),
        };
        let Some(path) = asked.map(|c| c.path.clone()) else {
            self.asking = false;
            return;
        };
        self.close_preview();
        let ours = self.is_ours(&path);
        let (trash, cache) = (self.trash.clone(), self.cache.clone());
        let lost = Msg::Trashed(id.clone(), Err("panic".into()));
        self.work(lost, move || {
            if !ours {
                return Msg::Trashed(id, Err("not a capture of Foyer".into()));
            }
            let r = crate::trash::trash_in(&trash, &path).map_err(|e| e.to_string());
            if r.is_ok() {
                forget_thumb(&cache, &id);
            }
            Msg::Trashed(id, r)
        });
    }

    /// Only what Foyer made is ever changed: the list comes from these two folders, and nothing else may get further.
    fn is_ours(&self, path: &Path) -> bool {
        [&self.pictures, &self.videos]
            .iter()
            .any(|r| path.starts_with(r.join("Foyer")))
    }

    // ------------------------------------------------------------ time

    /// When the host has to call [`Self::tick`] again; `None`: nothing moves. Ask after every other call too: any of
    /// them can start something.
    pub fn every(&self) -> Option<Duration> {
        // a frame of a 60 fps clip lasts 16.7 ms: looked for at 16 it would come one look late now and then, which shows
        const FRAME: Duration = Duration::from_millis(4);
        if let Some(g) = &self.grown
            && let Some(p) = &g.player
            && !g.failed
            // a paused clip still shows the place a skip or a move of the trimming went to
            && (p.state() != State::Paused
                || g.skip.is_some()
                || g.trim.as_ref().is_some_and(trim::Trim::busy))
        {
            return Some(FRAME);
        }
        // a card that wants its picture gets it from the next tick
        if self.jobs > 0 || self.wanted().is_some() {
            // a wall has eight cards to fill, one thread at a time: looked for sooner
            return Some(Duration::from_millis(if self.wall.is_some() {
                10
            } else {
                50
            }));
        }
        if !self.busy.is_empty() {
            return Some(BUSY);
        }
        // a paused player is still watched: it can die
        self.grown
            .as_ref()
            .is_some_and(|g| g.player.is_some() && !g.failed)
            .then_some(Duration::from_millis(250))
    }

    /// A clip is grown and its sound is, or will be, there: music pauses, the guide's own sounds are turned down.
    /// It stays true while the clip is paused, so the music does not start and stop with every press.
    pub fn holds_music(&self) -> bool {
        self.sound
            && self
                .grown
                .as_ref()
                .is_some_and(|g| g.cap.kind == Kind::Clip && !g.failed)
    }

    /// Takes in what the threads and the player did, and gives the next thumbnail to a thread.
    pub fn tick(&mut self, now: Instant) -> Tick {
        let mut t = Tick::default();
        while let Ok(m) = self.rx.try_recv() {
            self.jobs = self.jobs.saturating_sub(1);
            self.take(m, now, &mut t);
        }
        self.dock_arrival(&mut t);
        self.poll(now, &mut t);
        self.trim_failed();
        t.changed |= self.trim_look(now);
        self.sync();
        self.busy.retain(|_, again| now < *again);
        self.next_thumb();
        t
    }

    fn take(&mut self, m: Msg, now: Instant, t: &mut Tick) {
        match m {
            Msg::Scanned(seq, list) if seq == self.scan_seq => {
                let list = list.into_iter().map(|c| (captures::id(&c), c)).collect();
                self.take_all(list);
                self.scanned = true;
                t.changed = true;
            }
            Msg::Thumb(id, got) => {
                self.thumb_job = None;
                match got {
                    Thumb::Got(p, len) => {
                        let kept = self.kept().any(|(i, _)| *i == id);
                        let card = self.list.iter_mut().find(|(i, _)| *i == id);
                        if kept || card.is_some() {
                            if let Some((_, c)) = card {
                                c.len = c.len.or(len);
                            }
                            if self.shown || kept {
                                self.thumbs.insert(id, p);
                            } else if !self.thumb_file(&id).is_file() {
                                self.no_thumb.insert(id); // it cannot be kept: not made again and again
                            }
                            t.changed = true;
                        }
                    }
                    Thumb::Busy => {
                        self.busy.insert(id, now + BUSY);
                    }
                    Thumb::Failed => {
                        self.no_thumb.insert(id);
                    }
                }
            }
            Msg::Shot(seq, got) => {
                if let Some(g) = self.grown.as_mut().filter(|g| g.seq == seq) {
                    match got {
                        Ok(p) => {
                            g.shot = Some(p);
                            t.frame = true;
                        }
                        Err(e) => {
                            tracing::warn!("no preview: {e}");
                            g.failed = true;
                        }
                    }
                    t.changed = true;
                }
            }
            Msg::Trashed(id, r) => {
                t.changed = true;
                match r {
                    Ok(()) => {
                        self.drop_card(&id);
                        self.refresh();
                        t.said = Some((tr("Moved to the trash"), true));
                    }
                    Err(e) => {
                        tracing::warn!("not deleted: {e}");
                        // another program may have taken the file: its card goes
                        self.refresh();
                        t.said = Some((tr("It could not be deleted."), false));
                    }
                }
            }
            Msg::Strip(seq, got) => {
                self.trim_strip(seq, got);
                t.changed = true;
            }
            Msg::Trimmed(seq, how, got) => self.trimmed(seq, how, got, t),
            Msg::Scanned(..) | Msg::Started => {}
        }
    }

    /// A new list: the strip stays at the newest when it was there, else on its capture, else at its place.
    fn put_list(&mut self, list: Vec<(String, Capture)>) {
        let at = |id: &str| list.iter().position(|(i, _)| i == id);
        let grown = self.grown.as_ref().map(|g| at(&g.id));
        let to = match grown {
            Some(Some(i)) => i,
            _ if self.cursor == 0 => 0,
            _ => self
                .list
                .get(self.cursor)
                .and_then(|(id, _)| at(id))
                .unwrap_or(self.cursor),
        };
        self.cursor = to.min(list.len().saturating_sub(1));
        self.list = list;
        if grown == Some(None) {
            self.close_preview(); // its file is gone
        }
        // on the wall the question and the menu can stand over a card, without a preview
        if self.asking && !self.list.iter().any(|(i, _)| *i == self.doomed) {
            self.asking = false;
        }
        if self.list.is_empty() {
            self.menu = false;
        }
        self.trim_thumbs();
    }

    fn dock_arrival(&mut self, t: &mut Tick) {
        let Some(g) = &mut self.grown else { return };
        let arrived = {
            let mut d = lock(&self.dock);
            if d.seq == g.seq {
                d.arrived.take()
            } else {
                None
            }
        };
        match arrived {
            Some(Ok(p)) => {
                g.player = Some(p);
                t.changed = true;
                self.trim_docked();
            }
            Some(Err(e)) => {
                tracing::warn!("no preview: {e}");
                g.failed = true;
                t.changed = true;
            }
            None => {}
        }
    }

    fn poll(&mut self, now: Instant, t: &mut Tick) {
        let Some(g) = &mut self.grown else { return };
        let Some(p) = &mut g.player else { return };
        let mut new = false;
        if let Some(s) = &mut g.skip
            && now.duration_since(*s.since.get_or_insert(now)) > LANDING
        {
            g.skip = None;
        }
        for e in p.poll() {
            match e {
                Event::Frame(slot) => {
                    // the first picture takes the place of the thumbnail
                    t.changed |= g.slot.is_none();
                    g.slot = Some(slot);
                    if let Some(s) = &mut g.skip {
                        s.drawn = true;
                    }
                    t.frame = true;
                    new = true;
                }
                Event::Time { pos, dur } => {
                    if dur > 0.0 {
                        g.dur = dur;
                    }
                    if let Some(t) = &mut g.trim {
                        t.told(pos);
                    }
                    match &mut g.skip {
                        // told before the player heard of the skip: the bar would jump back for a moment
                        Some(s) if !s.told && apart(pos, g.pos, g.dur) > NEAR_S => {}
                        s => {
                            g.pos = pos;
                            if let Some(s) = s {
                                s.told = true;
                            }
                        }
                    }
                    t.changed = true;
                }
                Event::Ended => {
                    g.ended = true;
                    t.changed = true;
                }
                Event::Failed(e) => {
                    tracing::warn!("the preview failed: {e}");
                    g.failed = true;
                    t.changed = true;
                }
                Event::State(s) => {
                    g.ended = s == State::Ended;
                    g.failed |= s == State::Failed;
                    if let Some(t) = &mut g.trim {
                        t.stands(s != State::Playing);
                    }
                    t.changed = true;
                }
            }
        }
        g.skip.take_if(|s| s.told && s.drawn);
        if g.skip.is_some() {
            // a picture from before the skip may still come: the wait for the new place is no slow picture
            g.pace.last = None;
        } else if new {
            g.pace.add(now);
        }
        if g.failed
            && let Some(p) = g.player.take()
        {
            // the last picture goes with the player: the thumbnail comes back under the note
            g.slot = None;
            t.frame = false;
            end(p);
        }
    }

    /// Forgets the thumbnails far from the cursor.
    fn trim_thumbs(&mut self) {
        let (from, to) = match self.wall_span() {
            Some(r) => (r.start, r.end.saturating_sub(1)),
            None => (self.cursor.saturating_sub(KEEP), self.cursor + KEEP),
        };
        let kept = self.wall.iter().flat_map(wall::Wall::newest);
        let near: HashSet<&String> = self
            .list
            .iter()
            .enumerate()
            .filter(|(i, _)| (from..=to).contains(i))
            .map(|(_, (id, _))| id)
            .chain(kept.map(|(id, _)| id))
            .collect();
        self.thumbs.retain(|id, _| near.contains(id));
    }

    /// The card that gets its thumbnail next; `None` when all have one, one is being made, or it has to wait.
    fn wanted(&self) -> Option<&(String, Capture)> {
        if self.thumb_job.is_some() {
            return None;
        }
        if !self.shown {
            return self.face_wanted();
        }
        let mut near: Box<dyn Iterator<Item = usize> + '_> = match self.wall_span() {
            Some(r) => Box::new(r),
            None => Box::new(
                WANT.iter()
                    .filter_map(|d| usize::try_from(self.cursor as i64 + d).ok()),
            ),
        };
        near.find_map(|i| {
            let card = self.list.get(i)?;
            let id = &card.0;
            // one that is busy waits its turn and does not hold the others back
            (!self.thumbs.contains_key(id)
                && !self.no_thumb.contains(id)
                && !self.busy.contains_key(id))
            .then_some(card)
        })
        .or_else(|| self.face_wanted())
    }

    fn next_thumb(&mut self) {
        let Some((id, cap)) = self.wanted().cloned() else {
            return;
        };
        self.trim_thumbs();
        let (cache, size) = (self.cache.clone(), self.thumb_size);
        self.thumb_job = Some(id.clone());
        let jobs = self.jobs;
        let lost = Msg::Thumb(id.clone(), Thumb::Failed);
        self.work(lost, move || {
            let got = thumb_of(&cache, &id, &cap, size);
            Msg::Thumb(id, got)
        });
        if self.jobs == jobs {
            self.thumb_job = None; // no thread: another try at the next tick
        }
    }

    // ------------------------------------------------------------ what is shown

    fn item(&self, id: &str, c: &Capture, now: SystemTime) -> Item {
        Item {
            id: id.to_string(),
            kind: match c.kind {
                Kind::Clip => "clip",
                Kind::Shot => "shot",
            },
            title: c.game.clone(),
            line: captures::line(c, now),
            length_text: match (c.kind, c.len) {
                (Kind::Clip, Some(l)) => captures::length_text(l),
                _ => String::new(),
            },
            when_text: captures::when_text(c.when, now),
            thumb: self.thumbs.get(id).cloned(),
        }
    }

    /// The newest picture of the grown preview, RGBA, with its size; `None`: show the thumbnail.
    pub fn picture(&self) -> Option<(&[u8], (u32, u32))> {
        let g = self.grown.as_ref()?;
        if let Some(p) = &g.shot {
            return Some((&p.rgba, (p.w, p.h)));
        }
        let p = g.player.as_ref()?;
        let px = p.frame(g.slot?);
        (!px.is_empty()).then(|| (px, p.size()))
    }

    /// `Captures.preview-state`.
    fn state(&self) -> &'static str {
        match &self.grown {
            None => "",
            Some(g) if g.failed => "failed",
            Some(g) if g.cap.kind == Kind::Shot => "poster",
            Some(g) if g.trim.is_some() && g.slot.is_some() => {
                if g.trim.as_ref().is_some_and(trim::Trim::plays) {
                    "playing"
                } else {
                    "paused"
                }
            }
            Some(g) if g.hold || self.asking => "paused",
            Some(g) if g.ended => "ended",
            Some(g) if g.slot.is_some() => "playing",
            Some(_) => "poster",
        }
    }

    /// Everything `Captures` shows but the picture; `now` words the days.
    pub fn view(&self, now: SystemTime) -> View {
        // a wall shows one page; this runs on every step of a playing clip, so no more cards are worded than are seen
        let seen = match self.wall_span() {
            Some(r) => {
                let per = self.wall.as_ref().map_or(0, |w| w.columns * w.rows);
                r.start..(r.start + per).min(r.end)
            }
            None => 0..self.list.len(),
        };
        let items = self.list[seen].iter();
        let items = items.map(|(id, c)| self.item(id, c, now)).collect();
        let mut v = View {
            items,
            cursor: self.cursor,
            preview_state: self.state(),
            ..View::default()
        };
        if self.scanned {
            v.empty_text = self
                .wall_empty_text()
                .unwrap_or_else(|| captures::empty_text(self.list.len(), self.only.is_some()));
        }
        // the small menu over a card of the wall
        if self.menu
            && let Some((_, c)) = self.target()
        {
            v.menu_open = true;
            v.menu_title = self.menu_title(c);
            v.menu = self.menu_rows(c);
        }
        v.trim = self.trim_view();
        let Some(g) = &self.grown else { return v };
        v.preview_id.clone_from(&g.id);
        v.preview_has_image = self.picture().is_some();
        if g.cap.kind == Kind::Clip && !g.failed {
            if g.dur > 0.0 {
                v.preview_progress = (g.pos / g.dur).clamp(0.0, 1.0) as f32;
                v.preview_time_text = format!(
                    "{} / {}",
                    share::clock(g.pos.min(g.dur)),
                    captures::length_text(Duration::from_secs_f64(g.dur))
                );
            } else {
                v.preview_time_text = share::clock(g.pos);
            }
        }
        (v.preview_at_start, v.preview_at_end) = self.ends();
        if g.failed {
            v.preview_note = match g.cap.kind {
                Kind::Clip => tr("Could not play this clip"),
                Kind::Shot => tr("Could not open this screenshot"),
            };
        }
        v.preview_hints = self
            .grown_hints(g)
            .into_iter()
            .map(|(glyph, label)| (glyph, tr(label)))
            .collect();
        v
    }

    /// The legend over the grown capture `g`, not translated.
    fn grown_hints(&self, g: &Grown) -> Vec<(&'static str, &'static str)> {
        if let Some(v) = self.trim_hints() {
            v
        } else if self.menu {
            // while the small menu is open A and B work the menu, not the preview
            captures::menu_hints()
        } else {
            captures::hints(g.cap.kind, self.state())
        }
    }
}

impl Drop for ShareTab {
    fn drop(&mut self) {
        self.close_preview();
    }
}

#[path = "share_tab_script.rs"]
pub mod script;

#[path = "share_tab_wall.rs"]
pub mod wall;

#[path = "share_tab_trim.rs"]
pub mod trim;

#[cfg(test)]
#[path = "share_tab_tests.rs"]
mod tests;
