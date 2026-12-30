// SPDX-License-Identifier: GPL-3.0-only
//! The games a user adds to Steam by hand ("non-Steam games"). Steam keeps them for each account in
//! `userdata/<account>/config/shortcuts.vdf`, a binary form of its key-value files: a byte that says what follows, a name
//! that ends with a zero, and the value. That file is read here and never written.

use std::path::{Path, PathBuf};

/// The numbers Steam gives such games begin here; those of its shop are smaller.
pub const FIRST: u32 = 0x8000_0000;

/// A game of the list: its number, and its program (as Steam starts it, so of a Windows game the `.exe`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortcut {
    /// Steam's number of it
    pub appid: u32,
    /// the program, without what is given to it
    pub program: PathBuf,
}

/// Takes `n` bytes off the front.
fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (a, rest) = b.split_at_checked(n)?;
    *b = rest;
    Some(a)
}

/// Takes a text off the front, and the zero that ends it.
fn word(b: &mut &[u8]) -> Option<String> {
    let n = b.iter().position(|c| *c == 0)?;
    let t = String::from_utf8_lossy(take(b, n)?).into_owned();
    take(b, 1)?;
    Some(t)
}

/// The program of a command line: Steam puts it in quotes.
fn program_of(line: &str) -> PathBuf {
    let t = line.trim();
    match t.strip_prefix('"') {
        Some(t) => t.split('"').next().unwrap_or(t).into(),
        None => t.into(),
    }
}

/// The games of a `shortcuts.vdf`. `None`: the file is not what it was, and nothing is to be made of it.
fn games_of(mut b: &[u8]) -> Option<Vec<Shortcut>> {
    let mut out = vec![];
    // how deep it is: 1 in `shortcuts`, 2 in a game, 3 in a list of its own (its tags)
    let mut deep = 0;
    let (mut appid, mut program) = (0, None);
    while let Some(kind) = take(&mut b, 1) {
        if kind[0] == 8 {
            if deep == 2
                && let Some(program) = program.take()
            {
                out.push(Shortcut { appid, program });
            }
            if deep == 0 {
                break;
            }
            deep -= 1;
            continue;
        }
        let name = word(&mut b)?;
        match kind[0] {
            0 => {
                deep += 1;
                if deep == 2 {
                    (appid, program) = (0, None);
                }
            }
            1 => {
                let v = word(&mut b)?;
                // (its letters were small in older files)
                if deep == 2 && name.eq_ignore_ascii_case("exe") && !v.trim().is_empty() {
                    program = Some(program_of(&v));
                }
            }
            2 => {
                let v = take(&mut b, 4)?.try_into().ok()?;
                if deep == 2 && name.eq_ignore_ascii_case("appid") {
                    appid = u32::from_le_bytes(v);
                }
            }
            3 | 4 | 6 => {
                take(&mut b, 4)?;
            }
            7 | 10 => {
                take(&mut b, 8)?;
            }
            _ => return None,
        }
    }
    (deep == 0).then_some(out)
}

/// The program of the game with this number, whichever account added it. `roots`: the folders of Steam.
pub fn program(roots: &[PathBuf], appid: u32) -> Option<PathBuf> {
    let all = |root: &PathBuf| -> Option<PathBuf> {
        let accounts = std::fs::read_dir(root.join("userdata")).ok()?.flatten();
        let mut l = accounts.map(|a| a.path().join("config/shortcuts.vdf"));
        l.find_map(|f| of_file(&f, appid))
    };
    roots.iter().find_map(all)
}

fn of_file(file: &Path, appid: u32) -> Option<PathBuf> {
    let l = games_of(&std::fs::read(file).ok()?)?;
    let g = l.into_iter().find(|g| g.appid == appid)?;
    Some(g.program).filter(|p| p.is_absolute())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(name: &str, v: &str) -> Vec<u8> {
        [b"\x01", name.as_bytes(), b"\0", v.as_bytes(), b"\0"].concat()
    }
    fn number(name: &str, v: u32) -> Vec<u8> {
        [b"\x02", name.as_bytes(), b"\0", &v.to_le_bytes()[..]].concat()
    }
    fn part(name: &str, v: &[Vec<u8>]) -> Vec<u8> {
        [b"\0", name.as_bytes(), b"\0", &v.concat()[..], b"\x08"].concat()
    }
    fn list() -> Vec<u8> {
        let one = [
            number("appid", FIRST + 7),
            text("AppName", "Moon Riders"),
            text("Exe", "\"/g/Moon Riders/Bin/Win64/moon.exe\""),
            text("StartDir", "/g/Moon Riders/Bin/Win64"),
            number("LastPlayTime", 5),
            part("tags", &[text("0", "a"), text("exe", "/not/this")]),
        ];
        let two = [
            text("appname", "Old"),
            text("exe", "/usr/bin/old"),
            number("appid", FIRST + 8),
        ];
        let none = [number("appid", FIRST + 9), text("Exe", "")];
        let l = [part("0", &one), part("1", &two), part("2", &none)];
        [part("shortcuts", &l), b"\x08".to_vec()].concat()
    }

    #[test]
    fn the_games_of_the_list_are_read_with_their_programs() {
        let l = games_of(&list()).expect("a list");
        let of = |n: u32, p: &str| Shortcut {
            appid: FIRST + n,
            program: p.into(),
        };
        assert_eq!(
            l,
            [
                of(7, "/g/Moon Riders/Bin/Win64/moon.exe"),
                of(8, "/usr/bin/old")
            ]
        );
        assert_eq!(games_of(b"\0shortcuts\0\x08\x08"), Some(vec![]));
        assert_eq!(games_of(b""), Some(vec![]));
    }

    /// Whatever is in the file: no panic, and nothing is made up.
    #[test]
    fn a_broken_list_is_no_list() {
        let l = list();
        for n in 1..l.len() - 1 {
            assert_eq!(games_of(&l[..n]), None, "cut at {n}");
        }
        assert_eq!(games_of(b"\x05shortcuts\0"), None);
        assert_eq!(games_of(b"\"shortcuts\"\n{\n}\n"), None);
    }

    #[test]
    fn a_program_is_found_whichever_account_added_it() {
        let d = tempfile::tempdir().expect("a folder");
        let root = d.path().join("Steam");
        for (account, bytes) in [("1", vec![]), ("2", b"?".to_vec()), ("3", list())] {
            let c = root.join("userdata").join(account).join("config");
            std::fs::create_dir_all(&c).expect("a folder");
            std::fs::write(c.join("shortcuts.vdf"), bytes).expect("a file");
        }
        let roots = [d.path().join("no"), root];
        let want = Some(PathBuf::from("/g/Moon Riders/Bin/Win64/moon.exe"));
        assert_eq!(program(&roots, FIRST + 7), want);
        assert_eq!(program(&roots, FIRST + 9), None);
        assert_eq!(program(&roots, 7), None);
    }
}
