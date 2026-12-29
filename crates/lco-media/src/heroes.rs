//! The very wide pictures of games ("heroes"), which stand behind the horizon. They are SteamGridDB's, fetched by the
//! SteamGrid mod of Lutris with the key and the matches it has (`lutris-steamgrid-heroes`, its protocol is in the mod's
//! lutris_steamgrid/heroes.py); here they are asked for, kept in a folder and unpacked, all off the window's thread.
//! The games' logos, which lie on those pictures as they do in Steam, come the same way.
//! So do the large upright covers: Lutris keeps them at 264x352, a third of what a box is drawn with; and the wide
//! ones, into which the box in front turns. The square ones are the small pictures of the games in every theme, and the
//! covers in one that shows the games as squares.
//! SPDX-License-Identifier: GPL-3.0-only
use crate::data::{self, Art};
use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const PROGRAM: &str = "lutris-steamgrid-heroes";
/// no picture is wider: it is shown as wide as the window, and what is unpacked has to fit into a frame
pub const WIDTH: u32 = 2560;
/// "there is none" is asked again after this
const NONE_HOLDS: Duration = Duration::from_secs(14 * 24 * 3600);
/// a program that has ended, or an answer that was an error, is tried again after this
const REST: Duration = Duration::from_secs(60);
/// What the program is asked for at once. One that does not read must not fill the pipe: the window's thread waits for
/// the lock that the writing one has.
const ASKED: usize = 48;
const COVERS_ASKED: usize = 100;
/// no cover is wider
const COVER_WIDTH: u32 = 660;
/// no wide cover is wider (SteamGridDB has them so)
const WIDE_WIDTH: u32 = 920;
/// No logo is wider, or taller than it makes them.
pub const LOGO_WIDTH: u32 = 1280;
/// What a logo has to fit into: half as much again as it is usually drawn with at 2560x1440 (look.slint), for who makes it bigger; ...
const LOGO_BOX: (u32, u32) = (1140, 465);
/// ... and the room around it for its shadow (look.slint knows it, too).
const LOGO_EDGE: u32 = 60;
/// a small one is not blown up by more
const LOGO_GROWS: f64 = 2.25;
/// a logo that is darker (of 255) gets a light around it and not a shadow
const LOGO_DARK: u64 = 70;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Hero,
    Logo,
    /// All missing ones are asked for at the start, and the program ends when it has answered.
    Cover {
        /// where the mod keeps the covers that were chosen with it, in full size
        originals: PathBuf,
        /// they are shown as squares ([`data::square_cover`]): these are for the games that have no square one
        squares: bool,
    },
    /// Asked for as the covers are, but whatever Lutris has.
    Square,
    /// asked for with the banner that Lutris has (Ask.cover)
    Wide {
        originals: PathBuf,
    },
}

/// Lutris' own cover or banner, when a large one is asked for. Another mark: it has changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Cover {
    pub file: Option<PathBuf>,
    pub mark: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub service: String,
    pub appid: String,
    pub cover: Option<Cover>,
}

pub enum Said {
    /// a logo's colours are weighed by its opacity
    Picture(SharedPixelBuffer<Rgba8Pixel>),
    Cover(Art),
    /// there is none, or not now
    Nothing,
    /// no SteamGridDB key, or a wrong one
    NoKey,
}

/// The large cover of a game in `dir`, if it is there.
pub fn cover_file(dir: &Path, id: i64, slug: &str, mark: &str) -> Option<PathBuf> {
    let p = dir.join(format!("{}-{mark}.jpg", name(id, slug)));
    p.is_file().then_some(p)
}

/// The square cover of a game in `dir`, if it is there.
pub fn square_file(dir: &Path, id: i64, slug: &str) -> Option<PathBuf> {
    let p = dir.join(format!("{}.jpg", name(id, slug)));
    p.is_file().then_some(p)
}

/// `<id>-<slug>` and, of a cover, `-<mark>`: the names of a game's files, as the program makes them.
fn stem(a: &Ask) -> String {
    let n = name(a.id, &a.slug);
    match &a.cover {
        Some(c) => format!("{n}-{}", c.mark),
        None => n,
    }
}

fn name(id: i64, of: &str) -> String {
    let mut slug = String::new();
    let mut bad = false;
    for c in of.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            slug.push(c);
            bad = false;
        } else if !bad {
            slug.push('-');
            bad = true;
        }
    }
    slug.truncate(80);
    format!("{id}-{slug}")
}

fn runnable(p: &Path) -> bool {
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// The program, if there is one: in a folder of PATH, or where the mod's own `lutris` (a small script it puts into a
/// folder of PATH) says that the mod lies.
pub fn find_program(path: &str) -> Option<PathBuf> {
    let dirs: Vec<PathBuf> = std::env::split_paths(path)
        .filter(|d| d.is_absolute())
        .collect();
    if let Some(p) = dirs.iter().map(|d| d.join(PROGRAM)).find(|p| runnable(p)) {
        return Some(p);
    }
    let lutris = dirs
        .iter()
        .map(|d| d.join("lutris"))
        .find(|p| runnable(p))?;
    let mut head = vec![];
    use std::io::Read;
    let f = std::fs::File::open(lutris).ok()?;
    f.take(4096).read_to_end(&mut head).ok()?;
    let head = String::from_utf8_lossy(&head);
    let mod_launcher = head
        .lines()
        .find_map(|l| l.strip_prefix("MOD_LAUNCHER='")?.strip_suffix('\''))?;
    let p = Path::new(mod_launcher).parent()?.join(PROGRAM);
    (p.is_absolute() && runnable(&p)).then_some(p)
}

/// The program as it is started: what Lutris' Python writes beside (a log) goes into the console's own folder.
#[derive(Clone)]
pub struct Program {
    pub path: PathBuf,
    pub cache: Option<PathBuf>,
    /// What is chosen is chosen for this name only, and what is chosen without one does not count. An older mod does not know
    /// that: it has the same pictures for all.
    pub look: Option<String>,
}

impl Program {
    pub(crate) fn command(&self) -> Command {
        let mut c = Command::new(&self.path);
        if let Some(d) = &self.cache {
            c.env("XDG_CACHE_HOME", d);
        }
        match &self.look {
            Some(l) => c.env("STEAMGRID_LOOK", l),
            None => c.env_remove("STEAMGRID_LOOK"),
        };
        c
    }
    /// It notes what was chosen until now for its name, if that is new, and ends: nothing is asked for.
    pub fn begin(&self, out: &Path) {
        let mut c = self.command();
        c.arg("--out").arg(out);
        c.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Err(e) = c.status() {
            tracing::warn!("{}: {e}", self.path.display());
        }
    }
}

impl Kind {
    fn covers(&self) -> bool {
        matches!(self, Kind::Cover { .. } | Kind::Square)
    }
    fn ending(&self) -> &'static str {
        if *self == Kind::Logo { "png" } else { "jpg" }
    }
}

struct Job {
    ask: Ask,
    unpack: bool,
}

#[derive(Default)]
struct State {
    /// the newest is first
    queue: VecDeque<Job>,
    /// what the program was asked for
    asked: HashMap<i64, Job>,
    child: Option<(Child, ChildStdin)>,
    /// which start of the program that is
    run: u64,
    /// nobody is asked before this
    not_before: Option<Instant>,
    no_key: bool,
    ended: bool,
}

struct Shared {
    kind: Kind,
    dir: PathBuf,
    program: Option<Program>,
    state: Mutex<State>,
    wake: Condvar,
    said: Box<dyn Fn(i64, Said) + Send + Sync>,
}

pub struct Heroes {
    shared: Arc<Shared>,
}

impl Heroes {
    /// `said` is called on other threads.
    pub fn new(
        kind: Kind,
        dir: PathBuf,
        program: Option<Program>,
        said: impl Fn(i64, Said) + Send + Sync + 'static,
    ) -> Heroes {
        let shared = Arc::new(Shared {
            kind,
            dir,
            program,
            state: Mutex::default(),
            wake: Condvar::new(),
            said: Box::new(said),
        });
        let s = shared.clone();
        std::thread::Builder::new()
            .name("nxe-heroes".into())
            .spawn(move || s.work())
            .map_err(|e| tracing::warn!("no wide pictures: {e}"))
            .ok();
        Heroes { shared }
    }
    /// The newest wish is served first. `unpack`: the picture itself is wanted, else it is only fetched for later.
    pub fn ask(&self, ask: Ask, unpack: bool) {
        let mut s = self.shared.lock();
        let unpack = unpack
            || s.queue
                .iter()
                .position(|j| j.ask.id == ask.id)
                .and_then(|i| s.queue.remove(i))
                .is_some_and(|j| j.unpack);
        s.queue.retain(|j| j.ask.id != ask.id);
        s.queue.push_front(Job { ask, unpack });
        // who steps through a thousand games does not want them all
        if !self.shared.kind.covers() {
            s.queue.truncate(24);
        }
        self.shared.wake.notify_one();
    }
    /// The file of a game's wide picture (or its logo), when it is there. Nobody is asked for it.
    pub fn kept(&self, id: i64, slug: &str) -> Option<PathBuf> {
        let s = &self.shared;
        let p = s
            .dir
            .join(format!("{}.{}", name(id, slug), s.kind.ending()));
        p.is_file().then_some(p)
    }
    /// SteamGridDB has just answered somebody else: it can be asked again, whatever there was before.
    pub fn reached(&self) {
        let mut s = self.shared.lock();
        s.not_before = None;
        s.no_key = false;
    }
}

impl Drop for Heroes {
    fn drop(&mut self) {
        let mut s = self.shared.lock();
        s.ended = true;
        s.queue.clear();
        if let Some((mut c, stdin)) = s.child.take() {
            drop(stdin);
            let _ = c.kill();
            let _ = c.wait();
        }
        self.shared.wake.notify_one();
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn work(self: Arc<Shared>) {
        loop {
            let job = {
                let mut s = self.lock();
                loop {
                    if s.ended {
                        return;
                    }
                    let full = self.kind.covers() && s.asked.len() >= COVERS_ASKED;
                    if !full && let Some(j) = s.queue.pop_front() {
                        break j;
                    }
                    s = self.wake.wait(s).unwrap_or_else(|e| e.into_inner());
                }
            };
            self.one(job);
        }
    }
    fn one(self: &Arc<Shared>, job: Job) {
        let base = self.dir.join(stem(&job.ask));
        let file = self.file(&job.ask);
        if file.is_file() {
            if !job.unpack {
                return;
            }
            let made = match self.kind {
                Kind::Hero | Kind::Wide { .. } => unpack(&file).map(Said::Picture),
                Kind::Logo => logo(&file).map(Said::Picture),
                Kind::Cover { squares: false, .. } => data::cover(&file)
                    .map(Said::Cover)
                    .ok_or_else(|| "no picture".to_string()),
                Kind::Cover { .. } | Kind::Square => data::square_cover(&file)
                    .map(Said::Cover)
                    .ok_or_else(|| "no picture".to_string()),
            };
            match made {
                Ok(p) => (self.said)(job.ask.id, p),
                Err(e) => {
                    tracing::warn!("{}: {e}", file.display());
                    (self.said)(job.ask.id, Said::Nothing);
                }
            }
            return;
        }
        let none = base.with_file_name(format!("{}.none", stem(&job.ask)));
        let known_none = std::fs::metadata(none)
            .and_then(|m| m.modified())
            .is_ok_and(|t| t.elapsed().is_ok_and(|e| e < NONE_HOLDS));
        if known_none || !self.request(job.ask.clone(), job.unpack) {
            (self.said)(job.ask.id, Said::Nothing);
        }
    }
    /// false: nobody can be asked
    fn request(self: &Arc<Shared>, ask: Ask, unpack: bool) -> bool {
        let mut s = self.lock();
        if s.no_key
            || s.ended
            || (!self.kind.covers() && s.asked.len() >= ASKED)
            || s.not_before.is_some_and(|t| Instant::now() < t)
        {
            return false;
        }
        if s.child.is_none() {
            match self.start() {
                Some((c, i, o)) => {
                    s.run += 1;
                    let (me, run) = (self.clone(), s.run);
                    std::thread::spawn(move || {
                        for line in BufReader::new(o).lines().map_while(Result::ok) {
                            me.answer(&line);
                        }
                        me.gone(run);
                    });
                    s.child = Some((c, i));
                }
                None => {
                    s.not_before = Some(Instant::now() + REST);
                    return false;
                }
            }
        }
        let mut line = serde_json::json!({
            "id": ask.id.to_string(), "slug": ask.slug, "name": ask.name, "service": ask.service, "appid": ask.appid,
        });
        if let Some(c) = &ask.cover {
            line["mark"] = c.mark.clone().into();
            if let Some(f) = c.file.as_ref().and_then(|f| f.to_str()) {
                line["cover"] = f.into();
            }
        }
        let sent = s
            .child
            .as_mut()
            .is_some_and(|(_, i)| writeln!(i, "{line}").and_then(|()| i.flush()).is_ok());
        if sent {
            let unpack = unpack || s.asked.get(&ask.id).is_some_and(|j| j.unpack);
            s.asked.insert(ask.id, Job { ask, unpack });
        }
        sent
    }
    fn start(&self) -> Option<(Child, ChildStdin, ChildStdout)> {
        let p = self.program.as_ref()?;
        std::fs::create_dir_all(&self.dir)
            .map_err(|e| tracing::warn!("{}: {e}", self.dir.display()))
            .ok()?;
        let mut c = p.command();
        c.arg("--out")
            .arg(&self.dir)
            .arg("--width")
            .arg(match self.kind {
                Kind::Hero => WIDTH.to_string(),
                Kind::Logo => LOGO_WIDTH.to_string(),
                Kind::Wide { .. } => WIDE_WIDTH.to_string(),
                Kind::Cover { .. } => COVER_WIDTH.to_string(),
                Kind::Square => data::SQUARE.to_string(),
            })
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        match &self.kind {
            Kind::Hero => &mut c,
            Kind::Logo => c.args(["--kind", "logo"]),
            Kind::Square => c.args(["--kind", "square"]),
            Kind::Cover { originals, .. } => {
                c.args(["--kind", "cover", "--originals"]).arg(originals)
            }
            Kind::Wide { originals } => c.args(["--kind", "wide", "--originals"]).arg(originals),
        };
        // SAFETY: nice only changes this process' priority; it is called between fork and exec and allocates nothing
        unsafe {
            c.pre_exec(|| {
                libc::nice(10);
                Ok(())
            });
        }
        let mut child = c
            .spawn()
            .map_err(|e| tracing::warn!("{}: {e}", p.path.display()))
            .ok()?;
        let (i, o) = (child.stdin.take()?, child.stdout.take()?);
        tracing::info!("{} come from {}", self.what(), p.path.display());
        Some((child, i, o))
    }
    fn what(&self) -> &'static str {
        match self.kind {
            Kind::Hero => "wide pictures",
            Kind::Logo => "logos",
            Kind::Cover { .. } => "large covers",
            Kind::Square => "square covers",
            Kind::Wide { .. } => "wide covers",
        }
    }
    fn answer(&self, line: &str) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            return;
        };
        let Some(id) = v["id"].as_str().and_then(|t| t.parse::<i64>().ok()) else {
            return;
        };
        let mut s = self.lock();
        let Some(job) = s.asked.remove(&id) else {
            return;
        };
        if v["file"].is_string() {
            // its own name is made again from the game, the one in the answer is not used
            s.queue.push_front(job);
            self.wake.notify_one();
            self.rest(s);
            return;
        }
        match v["error"].as_str() {
            Some("key") => s.no_key = true,
            Some(e) => {
                tracing::warn!("{}, {}: {e}", self.what(), job.ask.name);
                s.not_before = Some(Instant::now() + REST);
            }
            None => {}
        }
        let key = s.no_key;
        self.wake.notify_one();
        self.rest(s);
        (self.said)(id, if key { Said::NoKey } else { Said::Nothing });
    }
    /// The covers' program has nothing left to do: it ends with its input.
    fn rest(&self, mut s: MutexGuard<'_, State>) {
        let waiting = !s.asked.is_empty() || s.queue.iter().any(|j| !self.there(&j.ask));
        if !self.kind.covers() || waiting {
            return;
        }
        let child = s.child.take();
        drop(s);
        if let Some((mut c, stdin)) = child {
            drop(stdin);
            let _ = c.wait();
        }
    }
    fn there(&self, a: &Ask) -> bool {
        self.file(a).is_file()
    }
    fn file(&self, a: &Ask) -> PathBuf {
        self.dir.join(format!("{}.{}", stem(a), self.kind.ending()))
    }
    fn gone(&self, run: u64) {
        let mut s = self.lock();
        // it has ended as it should, or another was started since
        if s.run != run || s.child.is_none() {
            return;
        }
        if let Some((mut c, _)) = s.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        if !s.ended {
            s.not_before = Some(Instant::now() + REST);
        }
        let left: Vec<i64> = s.asked.drain().map(|(id, _)| id).collect();
        drop(s);
        self.wake.notify_one();
        for id in left {
            (self.said)(id, Said::Nothing);
        }
    }
}

pub fn decode(p: &Path) -> Result<image::DynamicImage, String> {
    let mut r = image::ImageReader::open(p)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut l = image::Limits::default();
    l.max_image_width = Some(8192);
    l.max_image_height = Some(8192);
    l.max_alloc = Some(256 << 20);
    r.limits(l);
    r.decode().map_err(|e| e.to_string())
}

/// How much of the ring around a logo is kept for a small copy: its shadow is faint further out, and the room is for the
/// logo itself.
const SMALL_EDGE: u32 = 20;

/// A logo as [`Heroes`] hands it on (light or shadow around it, colours weighed by their opacity), for a place where it is
/// drawn small (`guide_pictures::Store::make_logo`).
pub fn logo_rgba(p: &Path) -> Result<image::RgbaImage, String> {
    let l = logo(p)?;
    let (w, h) = (l.width(), l.height());
    let full = image::RgbaImage::from_raw(w, h, l.as_bytes().to_vec()).ok_or("no picture")?;
    let cut = LOGO_EDGE - SMALL_EDGE;
    Ok(image::imageops::crop_imm(&full, cut, cut, w - 2 * cut, h - 2 * cut).to_image())
}

/// The logo on a shadow: there are white ones on white pictures.
fn logo(p: &Path) -> Result<SharedPixelBuffer<Rgba8Pixel>, String> {
    let mut i = decode(p)?.into_rgba8();
    // the colours are weighed first, or the unseen ones come in when it is made smaller
    let (mut light, mut all) = (0u64, 0u64);
    for px in i.pixels_mut() {
        let [r, g, b, a] = px.0;
        light += (r as u64 * 54 + g as u64 * 183 + b as u64 * 19) * a as u64;
        all += a as u64;
        let by = |c: u8| ((c as u32 * a as u32 + 127) / 255) as u8;
        px.0 = [by(r), by(g), by(b), a];
    }
    if all == 0 {
        return Err("nothing is on it".into());
    }
    let dark = light / 256 / all < LOGO_DARK;
    let (w, h) = (i.width() as f64, i.height() as f64);
    let by = (LOGO_BOX.0 as f64 / w)
        .min(LOGO_BOX.1 as f64 / h)
        .min(LOGO_GROWS);
    let (w, h) = (
        ((w * by).round() as u32).clamp(1, LOGO_BOX.0),
        ((h * by).round() as u32).clamp(1, LOGO_BOX.1),
    );
    let i = image::imageops::resize(&i, w, h, image::imageops::FilterType::CatmullRom);
    let (full_w, full_h) = (w + 2 * LOGO_EDGE, h + 2 * LOGO_EDGE);
    let (left, top) = (LOGO_EDGE, LOGO_EDGE);
    let mut shade = image::GrayImage::new(full_w, full_h);
    for (x, y, px) in i.enumerate_pixels() {
        shade.put_pixel(x + left, y + top, image::Luma([px.0[3]]));
    }
    let shade = image::imageops::fast_blur(&shade, LOGO_EDGE as f32 / 3.2);
    let (of, strength) = if dark { (255, 150) } else { (0, 190) };
    let mut out = SharedPixelBuffer::<Rgba8Pixel>::new(full_w, full_h);
    for (o, s) in out.make_mut_slice().iter_mut().zip(shade.pixels()) {
        let a = s.0[0] as u32 * strength / 255;
        let c = (a * of / 255) as u8;
        *o = Rgba8Pixel::new(c, c, c, a as u8);
    }
    let pixels = out.make_mut_slice();
    for (x, y, px) in i.enumerate_pixels() {
        let [r, g, b, a] = px.0;
        let o = &mut pixels[((y + top) * full_w + x + left) as usize];
        // the sharpening of the filter may leave a colour above its opacity
        let on = |c: u8, under: u8| {
            let v = c.min(a) as u32 + (under as u32 * (255 - a as u32) + 127) / 255;
            v.min(255) as u8
        };
        *o = Rgba8Pixel::new(on(r, o.r), on(g, o.g), on(b, o.b), on(a, o.a));
    }
    Ok(out)
}

fn unpack(p: &Path) -> Result<SharedPixelBuffer<Rgba8Pixel>, String> {
    let i = decode(p)?;
    let i = if i.width() > WIDTH {
        let h = (i.height() as u64 * WIDTH as u64 / i.width() as u64).max(1) as u32;
        i.resize_exact(WIDTH, h, image::imageops::FilterType::Triangle)
    } else {
        i
    }
    .into_rgba8();
    let (w, h) = i.dimensions();
    Ok(SharedPixelBuffer::clone_from_slice(i.as_raw(), w, h))
}

#[cfg(test)]
#[path = "heroes_tests.rs"]
mod tests;
