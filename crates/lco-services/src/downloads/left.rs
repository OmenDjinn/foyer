//! What an engine leaves of an unfinished file, and where the next one finds how far it came. aria2 1.37 writes notes
//! beside the file (`FILE.aria2`) and lets it grow. aria2-next keeps a small database in a folder of its own, by the id
//! of the download, and gives the file its whole length at once: only the ending says that there are holes in it
//! (`FILE.part`). SPDX-License-Identifier: GPL-3.0-only

use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The ending of a file that aria2-next has not finished (aria2 1.37 knows no such option and passes it by).
pub const PART: &str = ".part";

fn with(p: &Path, ending: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(ending);
    s.into()
}

/// aria2 1.37's own notes on an unfinished file, beside it from the first byte until the file is whole.
pub fn notes_of(p: &Path) -> PathBuf {
    with(p, ".aria2")
}

/// Where the bytes of `p` are until it is whole, with aria2-next.
pub fn part_of(p: &Path) -> PathBuf {
    with(p, PART)
}

pub fn is_there(p: &Path) -> bool {
    p.symlink_metadata().is_ok()
}

/// Something unfinished has this name, whichever engine began it.
pub fn is_begun(p: &Path) -> bool {
    is_there(&notes_of(p)) || is_there(&part_of(p))
}

/// The file that has the bytes of `p`: the unfinished one while there is one.
pub fn bytes_of(p: &Path) -> PathBuf {
    let part = part_of(p);
    if is_there(&part) { part } else { p.into() }
}

/// Does an engine of this version keep its progress in a database? "1.37.0" does not, "3.1.5" (aria2-next) does.
pub fn keeps_state(version: &str) -> bool {
    let major = version.split('.').next().unwrap_or_default();
    major.parse::<u32>().is_ok_and(|m| m > 1)
}

/// How long the whole file is, as the notes have it. None: there are none, or none that can be read (aria2 leaves empty
/// ones on a full disk). Their form 1: two bytes for the form, four of flags, how long the hash of a torrent is and that
/// hash (none here), the length of a piece, the length of the file, what was sent, how long the map of the pieces is and
/// that map, a bit for each from the left.
pub fn notes_total(p: &Path) -> Option<u64> {
    use std::io::Read;
    let mut b = [0u8; 22];
    let mut f = std::fs::File::open(notes_of(p)).ok()?;
    f.read_exact(&mut b).ok()?;
    let total = u64::from_be_bytes(b[14..].try_into().ok()?);
    (b[..2] == [0, 1] && b[6..10] == [0; 4]).then_some(total)
}

/// Bytes that are there, from the first to behind the last.
type Span = (u64, u64);

/// The map at `at`: how many bytes it is long, then a bit for each `step` bytes, from the left. Its spans, moved by `from`
/// and ended at `end`, and where the notes go on behind it.
fn map_at(b: &[u8], at: usize, step: u64, from: u64, end: u64) -> Option<(Vec<Span>, usize)> {
    let long = u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize;
    let behind = (at + 4).checked_add(long)?;
    let map = b.get(at + 4..behind)?;
    let steps = end.checked_sub(from)?.div_ceil(step);
    if (long as u64) < steps.div_ceil(8) {
        return None;
    }
    let has = |n: &u64| map[(n / 8) as usize] & (128 >> (n % 8)) != 0;
    let span = |n: u64| (from + n * step, (from + (n + 1) * step).min(end));
    Some(((0..steps).filter(has).map(span).collect(), behind))
}

/// The same notes as aria2-next would have them: the whole pieces, and of the ones under way the blocks that came.
pub fn from_notes(p: &Path, url: &str) -> Option<Progress> {
    /// aria2 1.37 fetches a piece in blocks of 16 KiB
    const BLOCK: u64 = 16 << 10;
    let total = notes_total(p)?;
    let b = std::fs::read(notes_of(p)).ok()?;
    let word = |at: usize| Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?));
    let piece = word(10).filter(|n| *n > 0)? as u64;
    let (mut have, mut at) = map_at(&b, 30, piece, 0, total)?;
    // behind them: how many are under way, and for each its number, its length and its own map
    for _ in 0..word(at)? {
        let from = word(at + 4)? as u64 * piece;
        let end = (from + word(at + 8)? as u64).min(total);
        let (blocks, behind) = map_at(&b, at + 12, BLOCK, from, end)?;
        have.extend(blocks);
        at = behind - 4;
    }
    have.sort_unstable();
    let mut joined: Vec<Span> = vec![];
    for (a, z) in have {
        match joined.last_mut() {
            Some(l) if a <= l.1 => l.1 = l.1.max(z),
            _ => joined.push((a, z)),
        }
    }
    let words: Vec<String> = joined.iter().map(|(a, z)| format!("{a}-{z}")).collect();
    Some(Progress {
        url: url.into(),
        path: p.into(),
        total,
        done: joined.iter().map(|(a, z)| z - a).sum(),
        ranges: words.join(","),
        ..Default::default()
    })
}

/// What aria2-next has written down about one download.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub url: String,
    /// the name it gets when it is whole
    pub path: PathBuf,
    pub etag: String,
    pub modified: String,
    pub total: u64,
    pub done: u64,
    /// the bytes that are there: "0-1048576,2097152-3145728", without the last one each
    pub ranges: String,
}

impl Progress {
    /// Its bytes lie where it says, in a file that has the whole length from the beginning.
    fn holds(&self) -> bool {
        let m = bytes_of(&self.path).symlink_metadata();
        self.total > 0
            && self.done < self.total
            && m.is_ok_and(|m| m.is_file() && m.len() == self.total)
    }
}

/// The database of an aria2-next, by its folder (`--state-dir`). Its form has been the same since its first releases, which
/// it says itself ("Schema shared with earlier releases"). One that cannot be read is as good as none: what it knew is
/// fetched again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Store(pub PathBuf);

impl Store {
    fn file(&self) -> PathBuf {
        self.0.join("stream/state.db")
    }

    fn open(&self, more: OpenFlags) -> rusqlite::Result<Connection> {
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX | more;
        let c = Connection::open_with_flags(self.file(), flags)?;
        // the engine writes it at the same time
        c.busy_timeout(Duration::from_secs(2))?;
        Ok(c)
    }

    /// What it knows of the download `id`, as long as its bytes are there.
    pub fn of(&self, id: &str) -> Option<Progress> {
        if !self.file().is_file() {
            return None;
        }
        let ask = "SELECT uri,path,etag,last_modified,total_length,completed_length,completed_ranges \
                   FROM downloads WHERE gid=?1";
        let read = || {
            self.open(OpenFlags::empty())?
                .query_row(ask, [id], |r| {
                    Ok(Progress {
                        url: r.get(0)?,
                        path: r.get::<_, String>(1)?.into(),
                        etag: r.get(2)?,
                        modified: r.get(3)?,
                        total: r.get::<_, i64>(4)?.max(0) as u64,
                        done: r.get::<_, i64>(5)?.max(0) as u64,
                        ranges: r.get(6)?,
                    })
                })
                .optional()
        };
        match read() {
            Ok(p) => p.filter(Progress::holds),
            Err(e) => {
                tracing::warn!("downloads: what the engine wrote down cannot be read: {e}");
                None
            }
        }
    }

    /// Let it know of a download that another engine began. False: it does not.
    pub fn learn(&self, id: &str, p: &Progress) -> bool {
        let write = || {
            let dir = self.0.join("stream");
            std::fs::create_dir_all(dir)
                .map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))?;
            let mut c = self.open(OpenFlags::SQLITE_OPEN_CREATE)?;
            let t = c.transaction()?;
            t.execute_batch(
                "CREATE TABLE IF NOT EXISTS downloads(gid TEXT PRIMARY KEY, uri TEXT NOT NULL, path TEXT NOT NULL, \
                 etag TEXT NOT NULL, last_modified TEXT NOT NULL, total_length INTEGER NOT NULL, \
                 completed_length INTEGER NOT NULL, completed_ranges TEXT NOT NULL, \
                 updated_at INTEGER NOT NULL DEFAULT (unixepoch()));",
            )?;
            let path = p.path.to_string_lossy();
            t.execute(
                "DELETE FROM downloads WHERE gid=?1 OR path=?2",
                params![id, path],
            )?;
            t.execute(
                "INSERT INTO downloads(gid,uri,path,etag,last_modified,total_length,completed_length,completed_ranges) \
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                params![id, p.url, path, p.etag, p.modified, p.total as i64, p.done as i64, p.ranges],
            )?;
            t.commit()
        };
        let told: rusqlite::Result<()> = write();
        if let Err(e) = &told {
            tracing::warn!("downloads: the engine was not told what is there: {e}");
        }
        told.is_ok()
    }
}

/// Where an aria2-next that is not the console's keeps its database when nobody told it: Varia's from Flathub, and any
/// other program's.
pub fn usual_stores() -> Vec<Store> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return vec![];
    };
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from);
    let state = state
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".local/state"));
    [
        home.join(".var/app/io.github.giantpinkrobots.varia/.local/state"),
        state,
    ]
    .map(|d| Store(d.join("aria2-next")))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_says_how_progress_is_kept() {
        for (v, is) in [
            ("1.37.0", false),
            ("1.36.0", false),
            ("2.0.0", true),
            ("3.1.5", true),
            ("10.1", true),
            ("", false),
            ("next", false),
        ] {
            assert_eq!(keeps_state(v), is, "{v}");
        }
    }

    /// The notes of a file of five pieces and a bit, of which the first two, the fourth and the last are there, and two
    /// blocks of the third.
    #[test]
    fn the_old_notes_are_read_as_ranges() {
        const K: u32 = 1024;
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("f.bin");
        let notes = |map: &[u8], more: &[u32]| {
            let mut b = vec![0u8, 1, 0, 0, 0, 0, 0, 0, 0, 0];
            b.extend((64 * K).to_be_bytes());
            b.extend((330 * K as u64).to_be_bytes());
            b.extend(0u64.to_be_bytes());
            b.extend((map.len() as u32).to_be_bytes());
            b.extend(map);
            b.extend(more.iter().flat_map(|w| w.to_be_bytes()));
            std::fs::write(notes_of(&p), b).unwrap();
        };
        let k = |a: u32, z: u32| format!("{}-{}", a * K, z * K);
        notes(&[0b1101_0100], &[0]);
        let got = from_notes(&p, "http://x/f").unwrap();
        assert_eq!(
            got.ranges,
            [k(0, 128), k(192, 256), k(320, 330)].join(","),
            "the last piece is a short one"
        );
        assert_eq!((got.done, got.total), (202 * K as u64, 330 * K as u64));
        // one piece under way: its map is one byte long, so what follows is not on a word's border
        let mut one = vec![0u8, 1, 0, 0, 0, 0, 0, 0, 0, 0];
        one.extend((64 * K).to_be_bytes());
        one.extend((330 * K as u64).to_be_bytes());
        one.extend(0u64.to_be_bytes());
        one.extend(1u32.to_be_bytes());
        one.push(0b1101_0100);
        one.extend(2u32.to_be_bytes());
        for (n, map) in [(2u32, 0b1001_0000u8), (4, 0b0100_0000)] {
            one.extend(n.to_be_bytes());
            one.extend((64 * K).to_be_bytes());
            one.extend(1u32.to_be_bytes());
            one.push(map);
        }
        std::fs::write(notes_of(&p), &one).unwrap();
        let got = from_notes(&p, "").unwrap();
        let all = [k(0, 144), k(176, 256), k(272, 288), k(320, 330)];
        assert_eq!(got.ranges, all.join(","));
        std::fs::write(notes_of(&p), &one[..one.len() - 1]).unwrap();
        assert_eq!(from_notes(&p, ""), None, "cut off");
        notes(&[0], &[0]);
        assert_eq!(from_notes(&p, "").unwrap().ranges, "");
        notes(&[], &[0]);
        assert_eq!(from_notes(&p, ""), None, "a map that is too short");
        std::fs::write(notes_of(&p), b"").unwrap();
        assert_eq!(from_notes(&p, ""), None);
    }

    #[test]
    fn what_is_learnt_is_known_while_its_bytes_are_there() {
        let d = tempfile::tempdir().unwrap();
        let (store, p) = (Store(d.path().join("state")), d.path().join("f.bin"));
        let it = Progress {
            url: "http://x/f?key=1".into(),
            path: p.clone(),
            etag: "\"e\"".into(),
            modified: "m".into(),
            total: 100,
            done: 10,
            ranges: "0-10".into(),
        };
        assert_eq!(store.of("00000000000000aa"), None);
        assert!(!store.0.exists(), "asking makes nothing");
        assert!(store.learn("00000000000000aa", &it));
        assert_eq!(store.of("00000000000000aa"), None, "no file");
        std::fs::write(part_of(&p), [0u8; 90]).unwrap();
        assert_eq!(store.of("00000000000000aa"), None, "somebody else's");
        std::fs::write(part_of(&p), [0u8; 100]).unwrap();
        assert_eq!(store.of("00000000000000aa"), Some(it.clone()));
        assert_eq!(store.of("00000000000000ab"), None);
        // one file is one download's
        assert!(store.learn("00000000000000ab", &it));
        assert_eq!(store.of("00000000000000aa"), None);
        let whole = Progress { done: 100, ..it };
        assert!(store.learn("00000000000000ab", &whole));
        assert_eq!(store.of("00000000000000ab"), None, "nothing is missing");
        std::fs::write(store.file(), b"no database").unwrap();
        assert_eq!(store.of("00000000000000ab"), None);
        assert!(!store.learn("00000000000000ab", &whole));
    }
}
