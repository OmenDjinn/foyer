//! What Ludusavi is told so that it finds saves it would pass over: its list of games (`manifest.yaml`) is read here without
//! asking it, for a title that is written a little otherwise in the library, and for the folder a game is installed in.
//! SPDX-License-Identifier: GPL-3.0-only
use crate::facts::text::plain;
use serde_yaml::Value;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Its lists: the one it fetches, and those the user added.
fn lists(dir: &Path) -> Vec<String> {
    let mut l: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let n = e.file_name();
            let n = n.to_string_lossy();
            n.starts_with("manifest") && n.ends_with(".yaml")
        })
        .map(|e| e.path())
        .collect();
    l.sort();
    l.iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .collect()
}

/// Every game of a list: its title as it is written there, and the lines about it. (The list is large and one question asks for
/// a title or two: as YAML it would take a hundred times as long.)
fn games(t: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut rest = t;
    std::iter::from_fn(move || {
        loop {
            if rest.is_empty() {
                return None;
            }
            let (line, more) = rest.split_once('\n').unwrap_or((rest, ""));
            rest = more;
            let line = line.trim_end();
            let Some(title) = line.strip_suffix(':') else {
                continue;
            };
            if title.starts_with([' ', '#', '-', '\t']) || title.is_empty() {
                continue;
            }
            // up to the next line that is not further in
            let mut end = 0;
            for l in more.split_inclusive('\n') {
                if !l.starts_with([' ', '\n', '\r']) {
                    break;
                }
                end += l.len();
            }
            rest = &more[end..];
            return Some((title, &more[..end]));
        }
    })
}

/// A title as it is meant.
fn unquoted(t: &str) -> Cow<'_, str> {
    let q = t.len() > 1
        && ["\"", "'"]
            .iter()
            .any(|q| t.starts_with(q) && t.ends_with(q));
    match q {
        true if t.contains('\\') || t.starts_with('\'') => {
            serde_yaml::from_str::<String>(t).unwrap_or_default().into()
        }
        true => t[1..t.len() - 1].into(),
        false => t.into(),
    }
}

/// The titles of the lists in this folder that are one of these names but for their marks and spaces (`plain`), by that name.
pub fn alike(dir: &Path, want: &BTreeSet<String>) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let want: BTreeSet<&str> = want
        .iter()
        .map(String::as_str)
        .filter(|n| !n.is_empty())
        .collect();
    if want.is_empty() {
        return out;
    }
    for t in lists(dir) {
        for (title, _) in games(&t) {
            let title = unquoted(title);
            let p = plain(&title);
            if want.contains(p.as_str()) {
                let l = out.entry(p).or_default();
                if !l.iter().any(|x| *x == title) {
                    l.push(title.into());
                }
            }
        }
    }
    out
}

/// What a list says of one game.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    /// how the folder it is installed in is called
    pub folders: Vec<String>,
    /// it keeps something in that folder
    pub inside: bool,
    /// the stores that keep its saves in a cloud of their own, as Ludusavi's settings name them
    pub clouds: Vec<String>,
}

/// What the lists in this folder say of these games, by their titles.
pub fn entries(dir: &Path, titles: &BTreeSet<String>) -> BTreeMap<String, Entry> {
    let mut out = BTreeMap::new();
    for t in lists(dir) {
        for (title, about) in games(&t) {
            if out.len() == titles.len() {
                return out;
            }
            let title = unquoted(title);
            if !titles.contains(&*title) || out.contains_key(&*title) {
                continue;
            }
            let Ok(v) = serde_yaml::from_str::<Value>(about) else {
                continue;
            };
            let keys = |part: &str, on: fn(&Value) -> bool| -> Vec<String> {
                let m = v.get(part).and_then(Value::as_mapping);
                let l = m.into_iter().flatten().filter(|x| on(x.1));
                l.filter_map(|x| x.0.as_str().map(String::from)).collect()
            };
            let e = Entry {
                folders: keys("installDir", |_| true),
                inside: keys("files", |_| true).iter().any(|f| f.contains("<base>")),
                clouds: keys("cloud", |v| v.as_bool() == Some(true)),
            };
            out.insert(title.into(), e);
        }
    }
    out
}

/// The titles of the games that have one of these numbers at Steam. (As YAML the whole list would take seconds: it is gone through by
/// its lines, as Ludusavi writes them.)
pub fn of_steam(dir: &Path, ids: &BTreeSet<u32>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for t in lists(dir) {
        for (title, about) in games(&t) {
            // "  steam:" and "    id: 10"; "  id:" and "    steamExtra:" with a list
            let (mut part, mut more) = ("", false);
            let has = about.lines().any(|l| {
                let deep = l.len() - l.trim_start().len();
                let l = l.trim();
                if deep <= 2 && !l.starts_with('-') {
                    (part, more) = (l, false);
                    return false;
                }
                if part == "id:" && !l.starts_with('-') {
                    more = l == "steamExtra:";
                }
                let n = match part {
                    "steam:" => l.strip_prefix("id:"),
                    "id:" if more => l.strip_prefix('-'),
                    _ => None,
                };
                n.and_then(|n| n.trim().parse().ok())
                    .is_some_and(|n| ids.contains(&n))
            });
            if has {
                out.insert(unquoted(title).into());
            }
        }
    }
    out
}

/// The folder a game is installed in, seen from its program: on the way up from it a folder that is called like the game is taken
/// for that. There can be two, one in the other: then it is both.
pub fn folders(program: &Path, names: &[String]) -> Vec<PathBuf> {
    let names: Vec<String> = names
        .iter()
        .map(|n| plain(n))
        .filter(|n| !n.is_empty())
        .collect();
    let name = |d: &Path| d.file_name().map(|n| n.to_string_lossy().into_owned());
    program
        .ancestors()
        .skip(1)
        // (what is above it holds a whole Windows, and more than one game)
        .take_while(|d| name(d).is_some_and(|n| n != "drive_c"))
        .filter(|d| name(d).is_some_and(|n| names.contains(&plain(&n))))
        .map(Path::to_path_buf)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"---
"! Go \"Home\" !":
  installDir:
    Go Home: {}
100:
  installDir:
    "100": {}
# a word
Moon Riders:
  alias: Something
"Moon Riders: Zero!":
  cloud:
    epic: false
    steam: true
  files:
    <base>/Save:
      when:
        - os: windows
  installDir:
    "MOON RIDERS Zero!": {}
    Moon: {}
Klaus:
  files: {}
KLAUS:
  files: {}
'It''s':
  files: {}
"#;
    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lco-finds-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("a folder");
        std::fs::write(d.join("manifest.yaml"), LIST).expect("a file");
        d
    }

    #[test]
    fn a_title_is_known_without_its_marks() {
        let d = dir("alike");
        let of = |n: &str| -> Vec<String> {
            let want = [plain(n)].into();
            alike(&d, &want).remove(&plain(n)).unwrap_or_default()
        };
        assert_eq!(of("MOON RIDERS zero"), ["Moon Riders: Zero!"]);
        assert_eq!(of("Go Home"), ["! Go \"Home\" !"]);
        assert_eq!(of("Its"), ["It's"]);
        assert_eq!(of("100"), ["100"]);
        // two games: which one is meant cannot be said
        assert_eq!(of("klaus").len(), 2);
        for none in ["Moon", "installDir", "files", "", "!!!", "a word"] {
            assert_eq!(of(none), [""; 0], "{none}");
        }
        // a list the user added counts too, and a title that is in both is one
        std::fs::write(
            d.join("manifest-mine.yaml"),
            "Sun:\n  files: {}\nIt's:\n  files: {}\n",
        )
        .expect("a file");
        assert_eq!(of("SUN!"), ["Sun"]);
        assert_eq!(of("Its"), ["It's"]);
        assert!(alike(&d.join("no"), &["sun".to_string()].into()).is_empty());
    }

    #[test]
    fn what_the_list_says_of_a_game() {
        let d = dir("entry");
        let of = |l: &[&str]| entries(&d, &l.iter().map(|t| t.to_string()).collect());
        let names = [
            "Moon Riders: Zero!",
            "! Go \"Home\" !",
            "It's",
            "moon riders",
        ];
        let l = of(&names);
        let e = &l[names[0]];
        assert_eq!(e.folders, ["MOON RIDERS Zero!", "Moon"]);
        assert_eq!(e.clouds, ["steam"]);
        assert!(e.inside);
        assert_eq!(l[names[1]].folders, ["Go Home"]);
        assert!(!l[names[1]].inside);
        assert_eq!(l[names[2]], Entry::default());
        assert!(!l.contains_key(names[3]));
        assert_eq!(of(&["Moon Riders"])["Moon Riders"], Entry::default());
        assert!(of(&[]).is_empty());
        // of two lists the first one counts
        std::fs::write(
            d.join("manifest-mine.yaml"),
            "It's:\n  installDir:\n    Its: {}\n",
        )
        .expect("a file");
        assert_eq!(of(&["It's"])["It's"].folders, ["Its"]);
    }

    #[test]
    fn the_folder_of_a_game_is_found_from_its_program() {
        let of = |p: &str, names: &[&str]| -> Vec<String> {
            let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
            let l = folders(Path::new(p), &names).into_iter();
            l.map(|d| d.display().to_string()).collect()
        };
        let deep = "/m/Games/MOON RIDERS Zero/Moon/Binaries/Win64/Moon.exe";
        let own = "/m/Games/MOON RIDERS Zero";
        assert_eq!(of(deep, &["Moon Riders: Zero!"]), [own]);
        // one in the other
        assert_eq!(
            of(deep, &["Moon", "Moon Riders: Zero!"]),
            ["/m/Games/MOON RIDERS Zero/Moon", own]
        );
        // nothing is called like it; and the program is no folder
        assert_eq!(of(deep, &["Sun", "Moon.exe", "", "!"]), [""; 0]);
        // not beyond the disk of a Windows folder
        let pfx = "/p/Moon/drive_c/Games/Moon/moon.exe";
        assert_eq!(of(pfx, &["Moon"]), ["/p/Moon/drive_c/Games/Moon"]);
    }

    #[test]
    fn a_game_is_found_by_any_of_its_numbers_at_steam() {
        let d = std::env::temp_dir().join(format!("lco-finds-steam-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("a folder");
        let list = "---\n\"Moon: Zero!\":\n  id:\n    gogExtra:\n      - 30\n    steamExtra:\n      - 11\n      - 12\n    lutris: moon\n  steam:\n    id: 10\n\
                    Sun:\n  gog:\n    id: 40\n  steam:\n    id: 20\nStar:\n  launch:\n    <base>/s.exe:\n      - when:\n          - store: steam\n            id: 50\n\
                    Tight:\n  id:\n    steamExtra:\n    - 61\n    - 62\n";
        std::fs::write(d.join("manifest.yaml"), list).expect("a file");
        let of = |l: &[u32]| -> Vec<String> {
            let l = l.iter().copied().collect();
            of_steam(&d, &l).into_iter().collect()
        };
        assert_eq!(of(&[10]), ["Moon: Zero!"]);
        assert_eq!(of(&[12, 20]), ["Moon: Zero!", "Sun"]);
        assert_eq!(of(&[62]), ["Tight"]);
        // the numbers of other stores, and what is no number of a game
        assert_eq!(of(&[30, 40, 50, 1]), [""; 0]);
        assert_eq!(of(&[]), [""; 0]);
    }
}
