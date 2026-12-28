//! Backups of the games' saves: the page of the settings, the menu of a game, and the one made when a game closes. The
//! work is done by `lco_media::saves`, which asks Ludusavi. SPDX-License-Identifier: GPL-3.0-only

use std::path::{Path, PathBuf};

pub const PLACES: [(&str, &str, &str); 3] = [
    (
        "console",
        "The console's own folder",
        "In the console's data, apart from anything else.",
    ),
    (
        "ludusavi",
        "Where Ludusavi keeps its own",
        "With the backups you make in Ludusavi itself, as its own settings say: how many, how packed, its cloud.",
    ),
    (
        "own",
        "A folder of mine",
        "Any folder you type in, as on another drive.",
    ),
];
pub const MODES: [(&str, &str, &str); 3] = [
    (
        "off",
        "Off",
        "No backups are made, and the menu of a game has none.",
    ),
    (
        "ask",
        "Only when I ask",
        "A game's menu, Save backups, and Back up all games below.",
    ),
    (
        "after",
        "When a game closes",
        "The saves of a game are backed up each time you stop playing it, and when you ask.",
    ),
];
pub const COMPRESSIONS: [(&str, &str, &str); 4] = [
    (
        "none",
        "None",
        "Stored as they are: the fastest, and the biggest.",
    ),
    ("deflate", "Deflate", "The usual zip: any program opens it."),
    ("bzip2", "Bzip2", "Smaller, and slower."),
    (
        "zstd",
        "Zstandard",
        "Small and fast; older programs cannot open it.",
    ),
];
/// what is asked for in a text entry: who wants it, title, hint and what stands there first
pub type Ask = (String, String, String, String);
pub fn ask(o: &str, title: &str, hint: &str, v: &str) -> Ask {
    (o.into(), title.into(), hint.into(), v.into())
}
/// What is known of the backups folder: how many games have one, how big it is, and when the newest was made.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tally {
    pub games: usize,
    pub bytes: u64,
    /// seconds since 1970; 0: none
    pub newest: i64,
}
/// A folder of Ludusavi's backups counted: each game has a folder of its own, with a `mapping.yaml` in it.
/// At most `most` letters of a text, cut at a word, with "..." when it was longer (a message of Ludusavi's can be a whole log line).
pub fn clipped(t: &str, most: usize) -> String {
    let t = t.trim();
    if t.chars().count() <= most {
        return t.to_string();
    }
    let cut: String = t.chars().take(most).collect();
    let at = cut
        .rfind(' ')
        .filter(|&i| i > most / 2)
        .unwrap_or(cut.len());
    format!("{}...", cut[..at].trim_end())
}
pub fn tally(dir: &Path) -> Tally {
    fn size(d: &Path) -> u64 {
        let Ok(l) = std::fs::read_dir(d) else {
            return 0;
        };
        l.flatten()
            .map(|e| match e.file_type() {
                Ok(t) if t.is_dir() => size(&e.path()),
                Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()),
                _ => 0,
            })
            .sum()
    }
    let mut t = Tally::default();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let map = e.path().join("mapping.yaml");
        let Ok(m) = std::fs::metadata(&map) else {
            continue;
        };
        t.games += 1;
        t.bytes += size(&e.path());
        let at = m
            .modified()
            .ok()
            .and_then(|x| x.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs() as i64);
        t.newest = t.newest.max(at);
    }
    t
}
/// Ludusavi's own window, as a program and what it is given: the flatpak is run on its own, not as the command line.
pub fn gui_command(p: &lco_media::saves::Program) -> (PathBuf, Vec<std::ffi::OsString>) {
    const FLATPAK: &str = "com.github.mtkennerly.ludusavi";
    match p.first.iter().position(|a| a == FLATPAK) {
        Some(at) if p.first.first().is_some_and(|a| a == "run") => {
            let mut a: Vec<std::ffi::OsString> = vec!["run".into(), FLATPAK.into()];
            a.extend(p.first[at + 1..].iter().cloned());
            (p.path.clone(), a)
        }
        _ => (p.path.clone(), p.first.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lco_media::saves::Program;

    #[test]
    fn a_long_message_is_cut_at_a_word() {
        assert_eq!(clipped("  Backed up 3 games  ", 120), "Backed up 3 games");
        assert_eq!(clipped("one two three four", 12), "one two...");
        // one long word is cut where it must be, and letters are not split
        assert_eq!(clipped("ééééééééééééé", 5), "ééééé...");
    }

    #[test]
    fn the_backups_folder_is_counted_by_its_games() {
        let d = tempfile::tempdir().unwrap();
        for (g, bytes) in [("One", 10usize), ("Two", 5)] {
            let p = d.path().join(g);
            std::fs::create_dir_all(p.join("drive-0")).unwrap();
            std::fs::write(p.join("mapping.yaml"), "name: x").unwrap();
            std::fs::write(p.join("drive-0/save.dat"), vec![0u8; bytes]).unwrap();
        }
        // a folder with no mapping is not a game's
        std::fs::create_dir_all(d.path().join("other")).unwrap();
        std::fs::write(d.path().join("other/big"), vec![0u8; 100]).unwrap();
        let t = tally(d.path());
        assert_eq!(t.games, 2);
        assert_eq!(t.bytes, 15 + 2 * 7);
        assert!(t.newest > 0);
        assert_eq!(tally(&d.path().join("none")), Tally::default());
    }

    #[test]
    fn ludusavi_s_window_is_started_without_the_command_line() {
        let p = Program {
            path: "/usr/bin/flatpak".into(),
            first: vec![
                "run".into(),
                "--command=ludusavi".into(),
                "com.github.mtkennerly.ludusavi".into(),
                "--config".into(),
                "/tmp/c".into(),
            ],
        };
        let (exe, a) = gui_command(&p);
        assert_eq!(exe, PathBuf::from("/usr/bin/flatpak"));
        assert_eq!(
            a,
            [
                "run",
                "com.github.mtkennerly.ludusavi",
                "--config",
                "/tmp/c"
            ]
        );
        let q = Program {
            path: "/usr/bin/ludusavi".into(),
            first: vec![],
        };
        assert_eq!(gui_command(&q), ("/usr/bin/ludusavi".into(), vec![]));
    }
}
