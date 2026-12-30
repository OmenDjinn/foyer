//! The pictures of one game, to choose from: SteamGridDB's, listed, fetched and put in place by the SteamGrid mod of
//! Lutris (`lutris-steamgrid-heroes --kind choose`; its protocol is in the mod's lutris_steamgrid/choose.py).
//! SPDX-License-Identifier: GPL-3.0-only
use crate::heroes::{LOGO_WIDTH, Program, WIDTH, decode};
use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};

/// The sections of the page: the program's name for one, and ours ([`label`]). What lies over the hero is SteamGridDB's "logo".
pub const KINDS: [(&str, &str); 5] = [
    ("hero", "Hero"),
    ("wide", "Wide cover"),
    ("logo", "Icon"),
    ("cover", "Cover"),
    ("square", "Square cover"),
];

/// Which covers of the games a theme shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Covers {
    /// those of Lutris, upright and wide; the square ones are its small pictures
    Lutris,
    /// the square ones, and no others
    Square,
    /// the square ones, and an upright one of the game in front (1.56): both are the theme's own
    SquareAndUpright,
}

impl Covers {
    fn has(self, kind: &str) -> bool {
        match self {
            Covers::Lutris => true,
            Covers::Square => !matches!(kind, "wide" | "cover"),
            Covers::SquareAndUpright => kind != "wide",
        }
    }
}

/// The sections there are, each with its place in [`KINDS`] and its name. A theme that shows the games as squares does not have the two
/// covers of Lutris, which it does not show. Any other one has all: the square ones are its small pictures.
pub fn kinds(covers: Covers) -> impl Iterator<Item = (usize, (&'static str, &'static str))> {
    KINDS
        .into_iter()
        .enumerate()
        .filter(move |(_, k)| covers.has(k.0))
        .map(move |(i, k)| (i, (k.0, label(k.0, covers))))
}

/// What a section is called in a theme that shows these covers: where there are two it says which one.
pub fn label(kind: &str, covers: Covers) -> &str {
    match (covers, kind) {
        (Covers::Square, "square") => "Cover",
        (Covers::SquareAndUpright, "cover") => "Portrait cover",
        _ => KINDS.iter().find(|k| k.0 == kind).map_or(kind, |k| k.1),
    }
}

#[derive(Clone, Debug)]
pub struct Dirs {
    /// the small pictures
    pub thumbs: PathBuf,
    pub heroes: PathBuf,
    pub logos: PathBuf,
    /// the square covers
    pub squares: PathBuf,
    /// the upright covers, where the theme has its own ([`Covers::SquareAndUpright`])
    pub uprights: PathBuf,
    /// what the theme shows of them
    pub covers: Covers,
    /// where the mod keeps what it downloads in full size
    pub originals: PathBuf,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub service: String,
    pub appid: String,
    /// the word in the names of its upright covers ([`crate::heroes::Cover`])
    pub mark: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    List {
        kind: &'static str,
        page: u32,
    },
    Use {
        kind: &'static str,
        pick: i64,
    },
    /// the highest rated ones, of all kinds there are
    Auto,
    /// back to what it was before anybody chose; none: all of them
    Reset(Option<&'static str>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: i64,
    pub by: String,
    pub style: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug)]
pub enum Said {
    List {
        items: Vec<Item>,
        /// the one that is shown, and whether somebody chose it
        now: Option<i64>,
        chosen: bool,
        more: bool,
    },
    /// the small picture of one that was listed
    Small(i64, SharedPixelBuffer<Rgba8Pixel>),
    /// a change is made; for these SteamGridDB has no picture
    Done(Vec<String>),
    /// no SteamGridDB key, or a wrong one
    NoKey,
    /// SteamGridDB does not know the game
    NoGame,
    /// the mod does not know what was asked for: it is older than that
    NotKnown,
    Failed(String),
}

#[derive(Default)]
struct State {
    stdin: Option<ChildStdin>,
    /// which start of the program that is
    run: u64,
    last: u64,
    /// what has not been answered
    open: HashSet<u64>,
}

struct Shared {
    dirs: Dirs,
    program: Program,
    state: Mutex<State>,
    said: Box<dyn Fn(u64, Said) + Send + Sync>,
}

/// The program runs from the first wish until this goes. Changes it was told to make it still makes then.
pub struct Chooser {
    shared: Arc<Shared>,
}

impl Chooser {
    /// `said` is called on another thread, with the number of the wish.
    pub fn new(
        dirs: Dirs,
        program: Program,
        said: impl Fn(u64, Said) + Send + Sync + 'static,
    ) -> Chooser {
        Chooser {
            shared: Arc::new(Shared {
                dirs,
                program,
                state: Mutex::default(),
                said: Box::new(said),
            }),
        }
    }
    /// The number of the wish, or none: the program can't be started.
    pub fn ask(&self, game: &Game, want: &Want) -> Option<u64> {
        let mut s = self.shared.lock();
        s.last += 1;
        let no = s.last;
        let line = line(no, game, want, &self.shared.dirs);
        // it may have ended since the last wish
        for _ in 0..2 {
            if s.stdin.is_none() {
                self.shared.start(&mut s)?;
            }
            let i = s.stdin.as_mut()?;
            if writeln!(i, "{line}").and_then(|()| i.flush()).is_ok() {
                s.open.insert(no);
                return Some(no);
            }
            s.stdin = None;
        }
        None
    }
}

impl Drop for Chooser {
    fn drop(&mut self) {
        let mut s = self.shared.lock();
        s.stdin = None;
        s.open.clear();
    }
}

/// Where the square covers are, the program learns with every wish of a theme that shows no others. For any other theme it is told of
/// them where the wish is about them, and with one word more where it is about all kinds there are. A theme that has upright ones of its own
/// beside them says where those are, and what their names end with.
fn line(no: u64, game: &Game, want: &Want, dirs: &Dirs) -> serde_json::Value {
    let mut v = serde_json::json!({"n": no, "game": {
        "id": game.id.to_string(), "slug": game.slug, "name": game.name, "service": game.service, "appid": game.appid,
    }});
    let word = match want {
        _ if dirs.covers != Covers::Lutris => Some("squares"),
        Want::List { kind, .. } | Want::Use { kind, .. } | Want::Reset(Some(kind)) => {
            (*kind == "square").then_some("squares")
        }
        // (a program from before the word does the four others; after a list of square covers it leaves out the other two)
        Want::Auto | Want::Reset(None) => Some("also_squares"),
    };
    if let Some(word) = word {
        v[word] = dirs.squares.to_string_lossy().into();
    }
    if dirs.covers == Covers::SquareAndUpright {
        v["uprights"] = dirs.uprights.to_string_lossy().into();
        v["game"]["mark"] = game.mark.clone().into();
        // the best one where none is like the square: the same as when they are fetched ([`crate::heroes::Kind::Cover`])
        v["game"]["any"] = true.into();
    }
    match want {
        Want::List { kind, page } => {
            v["do"] = "list".into();
            v["kind"] = (*kind).into();
            v["page"] = (*page).into();
        }
        Want::Use { kind, pick } => {
            v["do"] = "use".into();
            v["kind"] = (*kind).into();
            v["pick"] = (*pick).into();
        }
        Want::Auto => v["do"] = "auto".into(),
        Want::Reset(kind) => {
            v["do"] = "reset".into();
            if let Some(k) = kind {
                v["kind"] = (*k).into();
            }
        }
    }
    v
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn start(self: &Arc<Shared>, s: &mut State) -> Option<()> {
        let (mut child, stdin, out) = self.run()?;
        s.run += 1;
        s.stdin = Some(stdin);
        let (me, run) = (self.clone(), s.run);
        std::thread::Builder::new()
            .name("nxe-choose".into())
            .spawn(move || {
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    me.answer(&line);
                }
                // its answers have ended, so has it; nothing is killed, for it may be writing a picture
                me.gone(run);
                let _ = child.wait();
            })
            .map_err(|e| tracing::warn!("no pictures to choose from: {e}"))
            .ok()?;
        Some(())
    }
    fn run(&self) -> Option<(Child, ChildStdin, ChildStdout)> {
        let p = &self.program;
        let d = &self.dirs;
        let uprights = (d.covers == Covers::SquareAndUpright).then_some(&d.uprights);
        let all = [&d.thumbs, &d.heroes, &d.logos, &d.squares].into_iter();
        for d in all.chain(uprights) {
            std::fs::create_dir_all(d)
                .map_err(|e| tracing::warn!("{}: {e}", d.display()))
                .ok()?;
        }
        let mut c = p.command();
        c.args(["--kind", "choose", "--out"])
            .arg(&self.dirs.thumbs)
            .args(["--width", &WIDTH.to_string(), "--heroes"])
            .arg(&self.dirs.heroes)
            .arg("--logos")
            .arg(&self.dirs.logos)
            .args(["--logo-width", &LOGO_WIDTH.to_string(), "--originals"])
            .arg(&self.dirs.originals)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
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
        Some((child, i, o))
    }
    fn answer(&self, line: &str) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            return;
        };
        let Some(no) = v["n"].as_u64() else {
            return;
        };
        if let Some(pic) = v["pic"].as_i64() {
            let Some(p) = v["file"].as_str().map(Path::new) else {
                return;
            };
            // it names a file of the folder it was given, no other
            if self.lock().stdin.is_none() || p.parent() != Some(&self.dirs.thumbs) {
                return;
            }
            match small(p) {
                Ok(i) => (self.said)(no, Said::Small(pic, i)),
                Err(e) => tracing::warn!("{}: {e}", p.display()),
            }
            return;
        }
        if !self.lock().open.remove(&no) {
            return;
        }
        (self.said)(no, read(&v));
    }
    fn gone(&self, run: u64) {
        let mut s = self.lock();
        if s.run != run {
            return;
        }
        s.stdin = None;
        let left: Vec<u64> = s.open.drain().collect();
        drop(s);
        for no in left {
            (self.said)(no, Said::Failed("the program has ended".into()));
        }
    }
}

fn read(v: &serde_json::Value) -> Said {
    let texts = |k: &str| -> Vec<String> {
        let l = v[k].as_array().into_iter().flatten();
        l.filter_map(|x| x.as_str().map(String::from)).collect()
    };
    match v["error"].as_str() {
        Some("key") => return Said::NoKey,
        Some("game") => return Said::NoGame,
        Some("What is asked for is not known") => return Said::NotKnown,
        Some(e) => return Said::Failed(e.into()),
        None => {}
    }
    if v["done"].as_bool() == Some(true) {
        return Said::Done(texts("none"));
    }
    let Some(l) = v["items"].as_array() else {
        return Said::Failed("no answer".into());
    };
    let items = l.iter().filter_map(|x| {
        let t = |k: &str| x[k].as_str().unwrap_or("").to_string();
        let u = |k: &str| {
            x[k].as_u64()
                .and_then(|u| u32::try_from(u).ok())
                .unwrap_or(0)
        };
        Some(Item {
            id: x["id"].as_i64()?,
            by: t("by"),
            style: t("style"),
            width: u("width"),
            height: u("height"),
        })
    });
    Said::List {
        items: items.collect(),
        now: v["now"].as_i64(),
        chosen: v["chosen"].as_bool() == Some(true),
        more: v["more"].as_bool() == Some(true),
    }
}

fn small(p: &Path) -> Result<SharedPixelBuffer<Rgba8Pixel>, String> {
    let i = decode(p)?;
    // the program makes them no larger; whatever else lies there must not fill the memory
    let i = if i.width() > 800 || i.height() > 800 {
        i.thumbnail(800, 800)
    } else {
        i
    }
    .into_rgba8();
    let (w, h) = i.dimensions();
    Ok(SharedPixelBuffer::clone_from_slice(i.as_raw(), w, h))
}

#[cfg(test)]
#[path = "choose_tests.rs"]
mod tests;
