//! The sheet of a version, and which version is in use. SPDX-License-Identifier: GPL-3.0-only

use serde::Deserialize;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// The part's name.
pub const ID: &str = "details";
/// The files of a version.
pub const SHEET: &str = "details.json";
pub const PROGRAM: &str = "bin/foyer-details";
/// The interface: the major number, and the highest minor one this program knows.
pub const INTERFACE: (u32, u32) = (1, 0);

const BUILT_IN: &str = include_str!("../details.json");
/// What a source may need before it is asked. A new word needs a new minor number of the interface.
const NEEDS: [&str; 7] = [
    // Steam's number is known, or is not
    "steam",
    "no-steam",
    // it runs on this computer, not on a console of old
    "pc",
    "name",
    "slug",
    // the user's own key
    "key:igdb",
    // the user lets the store be asked
    "allowed:xbox",
];
/// What `yt-dlp` is never told from here: where a file goes, what else is run, and whose settings it takes.
const NOT_FOR_TUBE: [&str; 14] = [
    "-o",
    "-P",
    "-a",
    "--output",
    "--path",
    "--exec",
    "--config",
    "--plugin",
    "--batch",
    "--cookies",
    "--netrc",
    "--downloader",
    "--external",
    "--load-info",
];

/// A page that knows games.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Source {
    pub id: String,
    /// who is believed when two say different things
    pub priority: i64,
    /// for how long an answer counts
    pub ttl_s: i64,
    /// what it knows
    pub fields: Vec<String>,
    /// [`NEEDS`], all of them
    pub needs: Vec<String>,
    /// the numbers it finds
    #[serde(default)]
    pub ids: Vec<String>,
    /// the numbers its answer depends on
    #[serde(default, rename = "match")]
    pub by: Vec<String>,
    #[serde(default)]
    pub media: Vec<String>,
    /// the others are told before it is asked
    #[serde(default)]
    pub slow: bool,
}

/// Where trailers lie.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Film {
    /// the beginning of their addresses
    pub at: String,
    /// which is tried first
    pub rank: u8,
    /// `yt-dlp` gets it; the others are lists of sizes
    #[serde(default)]
    pub tube: bool,
}

/// What `yt-dlp` is told. Foyer adds which piece, where to, and the address.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Tube {
    pub args: Vec<String>,
    /// for a trailer
    pub film: Vec<String>,
    /// for the theme of a game
    pub theme: Vec<String>,
    /// how it is looked for: `{game}` is its name
    pub search: String,
    /// words that mean that it does not want us now, in small letters
    pub refusals: Vec<String>,
}

/// Where the startup intros lie.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Shelf {
    pub videos: String,
    pub pictures: String,
    pub pages: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Sheet {
    pub version: String,
    pub interface: String,
    /// the hosts, how many questions a second, and how many in a row
    pub hosts: Vec<(String, f64, f64)>,
    /// the most trusted first
    pub sources: Vec<Source>,
    pub films: Vec<Film>,
    pub intros: Shelf,
    pub tube: Tube,
}

/// One version.
#[derive(Debug, Clone, PartialEq)]
pub struct Set {
    sheet: Sheet,
    /// its program; `None`: what is built in answers
    pub program: Option<PathBuf>,
}

impl Deref for Set {
    type Target = Sheet;
    fn deref(&self) -> &Sheet {
        &self.sheet
    }
}

impl Set {
    pub fn built_in() -> Arc<Set> {
        static ONE: OnceLock<Arc<Set>> = OnceLock::new();
        let make = || Set {
            sheet: read(BUILT_IN).expect("the built-in sheet (a test reads it)"),
            program: None,
        };
        ONE.get_or_init(|| Arc::new(make())).clone()
    }

    /// What the program `foyer-details` is: the version whose folder it lies in.
    pub fn mine() -> Arc<Set> {
        let exe = std::env::current_exe().ok();
        let dir = exe.as_ref().and_then(|e| e.ancestors().nth(2));
        let here = dir.and_then(|d| std::fs::read_to_string(d.join(SHEET)).ok());
        let sheet = here.and_then(|t| read(&t).ok());
        sheet.map_or_else(Set::built_in, |sheet| {
            Arc::new(Set {
                sheet,
                program: None,
            })
        })
    }

    /// The version in use. One that cannot be read is not used: then it is the built-in one.
    pub fn current() -> Arc<Set> {
        static READ: Mutex<Option<(PathBuf, Arc<Set>)>> = Mutex::new(None);
        let Some(dir) = lco_base::parts::folder(ID, "") else {
            return Set::built_in();
        };
        let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
        // (the folder of a version never changes)
        if let Some((_, s)) = read.as_ref().filter(|(d, _)| *d == dir) {
            return s.clone();
        }
        let s = Set::read(&dir).map_or_else(|_| Set::built_in(), Arc::new);
        *read = Some((dir, s.clone()));
        s
    }

    /// The version in this folder.
    pub fn read(dir: &Path) -> Result<Set, String> {
        let p = dir.join(SHEET);
        let t = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        let program = dir.join(PROGRAM);
        if !program.is_file() {
            return Err(format!("{PROGRAM} is missing"));
        }
        Ok(Set {
            sheet: read(&t)?,
            program: Some(program),
        })
    }

    /// The store a trailer lies in.
    pub fn film(&self, url: &str) -> Option<&Film> {
        self.films.iter().find(|f| url.starts_with(&f.at))
    }
}

fn read(t: &str) -> Result<Sheet, String> {
    let s: Sheet = serde_json::from_str(t).map_err(|e| format!("{SHEET}: {e}"))?;
    if !lco_link::speaks(&s.interface, INTERFACE) {
        return Err(format!("it speaks the interface {}", s.interface));
    }
    if let Some(h) = s.hosts.iter().find(|h| !host_ok(&h.0) || !rate_ok(h)) {
        return Err(format!("{} is no host", h.0));
    }
    if s.sources.is_empty() {
        return Err("it has no sources".into());
    }
    for (i, x) in s.sources.iter().enumerate() {
        if x.id.is_empty() || s.sources[..i].iter().any(|y| y.id == x.id) {
            return Err(format!("the source {:?} is there twice", x.id));
        }
        if let Some(n) = x.needs.iter().find(|n| !NEEDS.contains(&n.as_str())) {
            return Err(format!("{} needs {n}, which nobody here knows", x.id));
        }
    }
    let there = |u: &str| {
        let host = u.strip_prefix("https://").and_then(|u| u.split('/').next());
        host.is_some_and(host_ok) && u.matches('/').count() > 2
    };
    let at = s.films.iter().map(|f| f.at.as_str());
    let shelf = [&s.intros.videos, &s.intros.pictures, &s.intros.pages];
    if let Some(u) = at.chain(shelf.map(String::as_str)).find(|u| !there(u)) {
        return Err(format!("{u} is no address"));
    }
    let t = &s.tube;
    let bad = |a: &&String| {
        let a = a.trim_start();
        NOT_FOR_TUBE.iter().any(|n| a.starts_with(n)) || a == "--"
    };
    if let Some(a) = t.args.iter().chain(&t.film).chain(&t.theme).find(bad) {
        return Err(format!("{a} is nothing to tell yt-dlp from here"));
    }
    if !t.search.starts_with("ytsearch") || !t.search.contains("{game}") {
        return Err("it does not say how a theme is looked for".into());
    }
    Ok(s)
}

/// The name of a host out there: no address of numbers, no port, nobody on this computer.
fn host_ok(h: &str) -> bool {
    let l: Vec<&str> = h.split('.').collect();
    l.len() >= 2
        && l.iter().all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
        && l.last()
            .is_some_and(|e| e.bytes().all(|c| c.is_ascii_lowercase()) && !NO_END.contains(e))
}
const NO_END: [&str; 4] = ["local", "localhost", "internal", "lan"];

/// Nobody is asked more often than that.
fn rate_ok((_, rate, burst): &(String, f64, f64)) -> bool {
    (0.001..=20.0).contains(rate) && (1.0..=100.0).contains(burst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_sheet_is_whole() {
        let s = Set::built_in();
        let l: Vec<&str> = s.sources.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            l,
            [
                "steam",
                "protondb",
                "anticheat",
                "igdb",
                "wikidata",
                "lutris",
                "storename",
                "xbox"
            ]
        );
        assert!(s.program.is_none());
        assert!(s.film("https://www.youtube.com/watch?v=x").unwrap().tube);
        assert_eq!(s.film("https://example.com/x"), None);
    }

    #[test]
    fn one_that_this_program_cannot_work_with_is_refused() {
        let no = |a: &str, b: &str, says: &str| {
            let t = BUILT_IN.replacen(a, b, 1);
            assert_ne!(t, BUILT_IN, "{a} is not there");
            let e = read(&t).unwrap_err();
            assert!(e.contains(says), "{e}");
        };
        no("\"1.0\"", "\"1.1\"", "interface");
        no("lutris.net", "localhost", "no host");
        no("lutris.net", "127.0.0.1", "no host");
        no("lutris.net", "nas.local", "no host");
        no("lutris.net", "lutris.net:80", "no host");
        no("[\"lutris.net\", 1,", "[\"lutris.net\", 1000,", "no host");
        no("\"id\": \"protondb\"", "\"id\": \"steam\"", "twice");
        no("\"allowed:xbox\"", "\"allowed:epic\"", "nobody here knows");
        no("https://www.youtube", "http://www.youtube", "no address");
        no("--no-mtime", "--exec=rm", "yt-dlp");
        no("--no-mtime", "-o/x", "yt-dlp");
        no("--no-mtime", "--config-locations", "yt-dlp");
        no("{game}", "game", "looked for");
        // a new host, another search: that is what it is for
        let t = BUILT_IN.replace("lutris.net", "api.lutris.example");
        assert!(
            read(&t)
                .unwrap()
                .hosts
                .iter()
                .any(|h| h.0 == "api.lutris.example")
        );
    }

    #[test]
    fn a_version_needs_its_program() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join(SHEET), BUILT_IN).unwrap();
        assert!(Set::read(t.path()).unwrap_err().contains("missing"));
        std::fs::create_dir(t.path().join("bin")).unwrap();
        std::fs::write(t.path().join(PROGRAM), "").unwrap();
        assert_eq!(*Set::read(t.path()).unwrap(), **Set::built_in());
    }
}
