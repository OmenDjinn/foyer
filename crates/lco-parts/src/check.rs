//! Is a part there, and is it the right one? Four questions: is all of it there, is it the one the list knows, does it work on this
//! PC, and is it the one that is used (docs/components.md). Foyer and its setup ask the same. It reads files and starts programs:
//! not on the thread of a window. SPDX-License-Identifier: GPL-3.0-only

use crate::card::Card;
use crate::fits::Facts;
use crate::links;
use crate::outside::{Origin, is_program};
use crate::parts::{
    BROWSER, CONTROLLERS, DETAILS, DOWNLOADS, Known, LUDUSAVI, LUTRIS, LUTRIS_BASE, MPV, PICTURES,
    PRESENTMON, RECORDER, SCSKILLER, SPOTIFY, STEAM_ADDON, STEAMINPUT, YT_DLP, commands, is_addon,
    is_theme,
};
use crate::store::Store;
use crate::{upstream, vercmp};
use lco_base::parts::TREE;
use lco_update::job::answer;
use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Word {
    /// all four answers are yes
    Ready,
    Missing,
    /// something of this name that is not ours and cannot do what Foyer needs. It is left alone
    Other,
    /// ours, and it works; this version is newer and fits
    Older(String),
    /// ours, but a file is missing or was changed
    Damaged(String),
    /// it does not work on this PC
    Broken(String),
    /// right, but what runs was started before it was installed
    StillOld,
    /// right, but it is not where it is read from yet, and why
    Later(String),
    /// no list knows it, but it can do what Foyer needs
    Own,
    /// the normal one of the distribution. Foyer works with it until ours is there
    Spare,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub word: Word,
    pub version: Option<String>,
    pub based_on: String,
    pub path: Option<PathBuf>,
    /// where it came from; `None`: it was fetched as a part
    pub origin: Option<Origin>,
}

impl Report {
    /// Can Foyer work with it?
    pub fn usable(&self) -> bool {
        matches!(
            self.word,
            Word::Ready
                | Word::Older(_)
                | Word::StillOld
                | Word::Later(_)
                | Word::Own
                | Word::Spare
        )
    }
}

/// Foyer's helper in a version of Lutris.
const HELPER: &str = "helper/lco_lutris_helper.py";

/// What the text of the program must have in it: a build without these cannot do what Foyer asks of it.
fn abilities(k: &Known, program: &Path) -> &'static [&'static str] {
    match k.id {
        RECORDER => &["set-paused", "settle"],
        // (the normal one has none of these; Foyer works with it as far as it goes)
        CONTROLLERS if !program.ends_with("usr/bin/inputplumber") => {
            &["LcoFeatures", "SetGyroGate", "StickCalibration"]
        }
        // what Foyer asks of it goes through these
        DOWNLOADS => &["aria2.addUri", "aria2.tellStatus", "rpc-secret"],
        // (the normal one, a spare, has it not, and Foyer works with that one too)
        LUDUSAVI
            if program
                .file_name()
                .is_some_and(|n| n == "ludusavi-smartsync") =>
        {
            &["ludusavi-smart-sync-"]
        }
        _ => &[],
    }
}

fn has(program: &Path, words: &[&str]) -> bool {
    if words.is_empty() {
        return true;
    }
    let Ok(t) = std::fs::read(program) else {
        return false;
    };
    let there = |w: &&str| t.windows(w.len()).any(|x| x == w.as_bytes());
    words.iter().all(|w| there(&w))
}

/// The same for a program that is packed: its own help has to name what Foyer asks of it.
fn tells(k: &Known, program: &Path) -> bool {
    let words: &[&str] = match k.id {
        // the normal one has none of these
        SCSKILLER => &["status --json", "game <game> --json", "schema 1"],
        _ => return true,
    };
    let mut c = Command::new(program);
    c.args(commands(k, program)).arg("--help");
    answer(&mut c, Duration::from_secs(10)).is_ok_and(|t| words.iter().all(|w| t.contains(w)))
}

/// Start the program and hear which version it says it is. `version`: the one it has to be; `None`: any.
pub fn starts(k: &Known, program: &Path, version: Option<&str>) -> Result<String, String> {
    if k.id == PICTURES {
        return pictures(program, version);
    }
    if is_addon(k) {
        return addon(program, version);
    }
    if is_theme(k) {
        return crate::theme::whole(k, program, version);
    }
    if k.id == BROWSER {
        return web(program, version);
    }
    if k.id == DETAILS {
        return details(program, version);
    }
    if k.id == LUTRIS_BASE {
        return base(program, version);
    }
    if k.id == SPOTIFY {
        let v = greets(program, lco_spotify::INTERFACE)?;
        return match version.filter(|w| *w != v) {
            Some(want) => Err(format!("it says {v:?} instead of {want}")),
            None => Ok(v),
        };
    }
    let mut c = Command::new(program);
    c.args(commands(k, program)).arg(match k.id {
        STEAMINPUT => "version",
        _ => "--version",
    });
    if k.id == LUTRIS {
        // one that runs already would answer in its place, and it need not write into the log of the user's
        c.env_remove("DBUS_SESSION_BUS_ADDRESS")
            .env_remove("XDG_RUNTIME_DIR")
            .env("XDG_CACHE_HOME", helper_cache());
    }
    let said =
        answer(&mut c, Duration::from_secs(20)).map_err(|e| match missing_library(program) {
            Some(l) => format!("{l} is missing"),
            None => e,
        })?;
    let first = said.lines().next().unwrap_or_default().trim().to_string();
    // the last word of the line: `presentmon-linux 0.3.0`, `aria2 version 1.37.0`, `6.2.2`
    let v = first.split_whitespace().next_back().unwrap_or_default();
    // `lutris-0.5.23`, after warnings of the desktop's libraries
    let lutris = said.lines().find_map(|l| l.trim().strip_prefix("lutris-"));
    let v = match k.id {
        LUTRIS => lutris.unwrap_or(v),
        // `steaminput-shim 0.1.1; dll: /...`
        STEAMINPUT => {
            let v = first.split_whitespace().nth(1).unwrap_or_default();
            v.trim_end_matches(';')
        }
        // `mpv v0.42.0 Copyright ...`
        MPV => {
            let v = first.split_whitespace().nth(1).unwrap_or_default();
            v.trim_start_matches('v')
        }
        _ => v,
    };
    match version {
        Some(want) if v != upstream(want) => Err(format!("it says {first:?} instead of {want}")),
        _ if !has(program, abilities(k, program)) || !tells(k, program) => {
            Err("it cannot do what Foyer needs".into())
        }
        _ => Ok(v.to_string()),
    }
}

/// The files of the web browser: Foyer reads them itself, so it is asked whether it can. Any other program has the ones built in.
fn web(program: &Path, version: Option<&str>) -> Result<String, String> {
    let v = match program
        .parent()
        .filter(|_| program.ends_with(lco_web::SHEET))
    {
        Some(dir) => lco_web::Set::read(dir)?.sheet.version,
        None => lco_web::Set::built_in().sheet.version.clone(),
    };
    match version.filter(|w| *w != v) {
        Some(want) => Err(format!("it says {v:?} instead of {want}")),
        None => Ok(v),
    }
}

/// A program of ours that talks with Foyer (`lco_link`): does it speak what this Foyer knows? Gives its version.
fn greets(program: &Path, ours: (u32, u32)) -> Result<String, String> {
    lco_link::Proc::start(program, ours, |c| _ = c.env_clear(), |_| {}).map(|p| p.version.clone())
}

/// The game details: the sheet has to be one that Foyer can read, and the program has to greet. Any other program has them built in.
fn details(program: &Path, version: Option<&str>) -> Result<String, String> {
    let dir = program.ancestors().nth(2);
    let v = match dir.filter(|_| program.ends_with(lco_details::PROGRAM)) {
        Some(dir) => {
            let v = lco_details::Set::read(dir)?.version.clone();
            let says = greets(program, lco_details::INTERFACE)?;
            if says != v {
                return Err(format!("its program says {says:?} instead of {v}"));
            }
            v
        }
        None => lco_details::Set::built_in().version.clone(),
    };
    match version.filter(|w| *w != v) {
        Some(want) => Err(format!("it says {v:?} instead of {want}")),
        None => Ok(v),
    }
}

/// Nothing can start the add-on but Steam: its files have to be those of this version, and know what Foyer asks.
fn addon(program: &Path, version: Option<&str>) -> Result<String, String> {
    let dir = program.ancestors().nth(3).ok_or("it is not whole")?;
    let v = crate::steam::version(dir).ok_or("it does not say which version it is")?;
    if let Some(want) = version.filter(|w| upstream(w) != v) {
        return Err(format!("it says {v:?} instead of {want}"));
    }
    let knows = has(
        &dir.join("backend/main.lua"),
        &["answer.json", "originals.json"],
    ) && has(program, &["ShowEula", "ShowLaunchOption"]);
    match knows {
        true => Ok(v),
        false => Err("it cannot do what Foyer needs".into()),
    }
}

/// Where Steam reads it from: is it there, and switched on?
fn at_steam(s: &Store) -> Result<(), Word> {
    match crate::steam::waits(&s.dirs, s.current(STEAM_ADDON).as_deref()) {
        Some(why) => Err(Word::Later(why)),
        None if !crate::steam::enabled(&s.dirs) => {
            Err(Word::Broken("it is switched off in Millennium".into()))
        }
        None => Ok(()),
    }
}

/// The console's own place for what Python writes beside.
fn helper_cache() -> PathBuf {
    let data = lco_base::parts::data_home().unwrap_or_else(std::env::temp_dir);
    data.join("lutris-console/helper-cache")
}

/// What Lutris runs on has to load all that Lutris imports of it: with nothing of the system's Python, and no window.
fn base(program: &Path, version: Option<&str>) -> Result<String, String> {
    const ALL: &str = "import own_base, gi\n\
        for n, v in (('Gtk', '3.0'), ('WebKit2', '4.1'), ('GnomeDesktop', '3.0'), ('Notify', '0.7')): gi.require_version(n, v)\n\
        from gi.repository import Gtk, WebKit2, GnomeDesktop, Notify, GdkPixbuf\n\
        import cairo, certifi, dbus, distro, evdev, lxml.etree, PIL.Image, requests, setproctitle, sqlite3, ssl, yaml\n\
        assert any(f.get_name() == 'svg' for f in GdkPixbuf.Pixbuf.get_formats())\n\
        print('lutris-base', own_base.VERSION)";
    let mut c = Command::new(program);
    c.args(["-I", "-c", ALL])
        .env("XDG_CACHE_HOME", helper_cache());
    let said =
        answer(&mut c, Duration::from_secs(30)).map_err(|e| match missing_library(program) {
            Some(l) => format!("{l} is missing"),
            None => e,
        })?;
    let v = said.lines().find_map(|l| l.strip_prefix("lutris-base "));
    let v = v.ok_or("it does not say which version it is")?;
    match version {
        Some(want) if v != want => Err(format!("it says {v:?} instead of {want}")),
        _ => Ok(v.to_string()),
    }
}

/// The picture program says no version; its help is written after it has loaded what it needs of Lutris.
fn pictures(program: &Path, version: Option<&str>) -> Result<String, String> {
    let at = program.canonicalize().map_err(|e| e.to_string())?;
    let module = at.ancestors().nth(2).map(|d| d.join("lutris_steamgrid"));
    let text = module.and_then(|d| std::fs::read_to_string(d.join("__init__.py")).ok());
    let v = text.as_deref().and_then(|t| {
        t.lines()
            .find_map(|l| l.strip_prefix("__version__ = \"")?.strip_suffix('"'))
    });
    let v = v.ok_or("it does not say which version it is")?;
    if let Some(want) = version.filter(|w| upstream(w) != v) {
        return Err(format!("it says {v:?} instead of {want}"));
    }
    let mut c = lco_base::parts::with_chosen_lutris(program);
    c.arg("--help").env("XDG_CACHE_HOME", helper_cache());
    let said = answer(&mut c, Duration::from_secs(20))
        .map_err(|_| "it does not work with the Lutris that is in use".to_string())?;
    match ["--kind", "--originals", "--squares"]
        .iter()
        .all(|w| said.contains(w))
    {
        true => Ok(v.to_string()),
        false => Err("it cannot do what Foyer needs".into()),
    }
}

/// Does Foyer's helper that comes with Lutris answer, and does it use the Lutris of the same version?
fn helper(tree: &Path) -> Result<(), String> {
    let mut c = Command::new("sh");
    let ask = r#"printf '{"method":"info"}' | "$2" -I "$1""#;
    c.args(["-c", ask, "sh"])
        .arg(tree.join(HELPER))
        .arg(lco_base::parts::lutris_python_in(tree));
    let said = answer(&mut c, Duration::from_secs(20)).map_err(|e| format!("its helper: {e}"))?;
    let said = said.lines().find_map(|l| l.strip_prefix("LCO1 "));
    let v: serde_json::Value = said
        .and_then(|t| serde_json::from_str(t).ok())
        .ok_or("its helper gives no answer")?;
    let from = v["lutris_from"].as_str().unwrap_or_default();
    let real = tree.canonicalize().map_err(|e| e.to_string())?;
    match v["ok"].as_bool() {
        Some(true) if Path::new(from).starts_with(&real) => Ok(()),
        Some(true) => Err(format!("its helper uses the Lutris in {from}")),
        _ => Err(v["cause"].as_str().unwrap_or("its helper failed").into()),
    }
}

/// Does our Lutris run, or a game that it started? The one of the system works on another library.
pub fn lutris_runs() -> bool {
    let all = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    all.filter(|e| e.file_name().to_string_lossy().parse::<u32>().is_ok())
        .filter_map(|e| std::fs::read(e.path().join("cmdline")).ok())
        .any(|c| {
            let l: Vec<&[u8]> = c.split(|b| *b == 0).take(2).collect();
            let python = l.first().is_some_and(|a| {
                let name = a.rsplit(|b| *b == b'/').next().unwrap_or_default();
                name.starts_with(b"python")
            });
            let ours = |a: &&[u8]| {
                let a = String::from_utf8_lossy(a);
                a.ends_with("/lutris") && a.contains("/lutris-console/components/lutris/")
            };
            python && l.get(1).is_some_and(ours)
        })
}

/// The first library a program does not find, as `ldd` tells it. Only asked when it did not start.
fn missing_library(program: &Path) -> Option<String> {
    let said = answer(Command::new("ldd").arg(program), Duration::from_secs(5)).ok()?;
    let line = said.lines().find(|l| l.contains("not found"))?;
    Some(line.split_whitespace().next()?.to_string())
}

/// The unpacked version in `dir`: every file, and whether it starts.
pub fn version_in(k: &Known, dir: &Path, version: &str) -> Result<(), Word> {
    let (card, _) = Card::of(dir).map_err(Word::Damaged)?;
    card.check(dir).map_err(Word::Damaged)?;
    let program = dir.join(TREE).join(k.program);
    starts(k, &program, Some(version)).map_err(Word::Broken)?;
    if k.id == LUTRIS {
        helper(&dir.join(TREE)).map_err(Word::Broken)?;
    }
    if k.id == STEAMINPUT {
        // it looks through the games of Steam, and changes nothing. The file it would give them has to be its own
        let mut c = Command::new(&program);
        answer(c.arg("scan"), Duration::from_secs(30)).map_err(Word::Broken)?;
        let said = answer(
            Command::new(&program).arg("version"),
            Duration::from_secs(10),
        );
        let real = dir.canonicalize().unwrap_or_else(|_| dir.into());
        let own = said.is_ok_and(|t| {
            let dll = t
                .trim()
                .split_once("dll: ")
                .map(|d| Path::new(d.1).to_path_buf());
            dll.is_some_and(|d| d.starts_with(&real))
        });
        if !own {
            return Err(Word::Damaged("it has no file for the games".into()));
        }
    }
    // (the main program of these two does not start the ones beside it)
    let beside: &[(&str, &[&str])] = match k.id {
        MPV => &[("ffmpeg", &["-version"]), ("ffprobe", &["-version"])],
        YT_DLP => &[("qjs", &["-e", "1"])],
        _ => &[],
    };
    for (name, args) in beside {
        let p = program.with_file_name(name);
        answer(Command::new(&p).args(*args), Duration::from_secs(10))
            .map_err(|e| Word::Broken(format!("{name}: {e}")))?;
    }
    if k.id == PRESENTMON
        && !dir
            .join(TREE)
            .join("lib/libVkLayer_presentmon.so")
            .is_file()
    {
        return Err(Word::Damaged("it has no layer for the games".into()));
    }
    Ok(())
}

/// More than its files can say, asked once, before a version comes into use: a theme is compiled as Foyer compiles it. `beside`: the
/// folder of this program, where the checker of the themes lies too. Without one the first use decides.
pub fn tried(k: &Known, dir: &Path, path: &[PathBuf]) -> Result<(), Word> {
    match is_theme(k) {
        true => crate::theme::compiles(&dir.join(TREE).join(k.program), path).map_err(Word::Broken),
        false => Ok(()),
    }
}

/// The programs of this name that run from one of the places of the part, other than the one that is used.
fn old_ones(k: &Known, s: &Store, used: &Path) -> bool {
    let Some(name) = Path::new(k.program).file_name() else {
        return false;
    };
    let real = used.canonicalize().ok();
    let ours = s.dirs.part(k.id);
    let places = crate::outside::places(k, &s.dirs);
    std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().parse::<u32>().is_ok())
        .filter_map(|e| std::fs::read_link(e.path().join("exe")).ok())
        .any(|exe| {
            let t = exe.to_string_lossy();
            let gone = t.strip_suffix(" (deleted)");
            let at = Path::new(gone.unwrap_or(&t));
            at.file_name() == Some(name)
                && (at.starts_with(&ours)
                    || s.dirs.libs.iter().any(|l| at.starts_with(l))
                    || places.iter().any(|p| p == at))
                && (gone.is_some() || Some(at) != real.as_deref())
        })
}

/// The four questions for the copy of the part that Foyer uses.
pub fn check(s: &Store, k: &Known, f: &Facts) -> Report {
    let mut r = Report {
        word: Word::Missing,
        version: s.current(k.id),
        based_on: String::new(),
        path: None,
        origin: None,
    };
    let word = match &r.version {
        Some(v) => {
            let dir = s.dirs.version(k.id, v);
            r.path = Some(dir.join(TREE).join(k.program));
            // the card itself against the list: it has the checksum of every file
            let listed = (s.release(k.id, v)).filter(|r| !r.builds.is_empty());
            let right = match (Card::of(&dir), listed) {
                (Ok((_, sum)), Some(l)) => l.builds.iter().any(|b| b.card == sum),
                (Ok(_), None) => true,
                (Err(_), _) => false,
            };
            if !right {
                Err(Word::Damaged("its own list of files was changed".into()))
            } else {
                version_in(k, &dir, v)
                    .and_then(|()| links::check(k.id, &s.dirs).map_err(Word::Damaged))
            }
        }
        None => match s.outside(k) {
            None => return r,
            Some(o) => {
                r.path = Some(o.path.clone());
                r.origin = Some(o.origin);
                let said = starts(k, &o.path, o.version.as_deref());
                r.version = o.version.clone();
                match (o.origin, said) {
                    (Origin::Own, Ok(v)) => {
                        r.version = Some(v);
                        Err(Word::Own)
                    }
                    (Origin::Spare, Ok(v)) => {
                        r.version = Some(v);
                        Err(Word::Spare)
                    }
                    (Origin::Own, Err(e)) if is_program(&o.path) && e.contains("cannot do") => {
                        Err(Word::Other)
                    }
                    (_, Ok(_)) => Ok(()),
                    (_, Err(e)) => Err(Word::Broken(e)),
                }
            }
        },
    };
    let word = match k.id {
        STEAM_ADDON => word.and_then(|()| at_steam(s)),
        _ => word,
    };
    if let Some(l) = r.version.as_ref().and_then(|v| s.release(k.id, v)) {
        r.based_on = l.based_on.clone();
    }
    let newer = || {
        let n = s.offer(k, f).fits?.version;
        let u = r.version.as_ref()?;
        (vercmp(&n, u) == Ordering::Greater).then_some(n)
    };
    r.word = match word {
        Err(w) => w,
        Ok(()) => match (&r.path, newer()) {
            (Some(p), _) if old_ones(k, s, p) => Word::StillOld,
            (_, Some(n)) => Word::Older(n),
            _ => Word::Ready,
        },
    };
    r
}
