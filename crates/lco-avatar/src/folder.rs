//! The user's folder: which figures lie in it, their bytes, and look.toml. Nothing else of the disk
//! is looked at, and look.toml is the only thing that is ever written (over a file beside it, so
//! that a crash never leaves half of one).
use crate::cast::{FILES, OwnFile};
use crate::choices::LOOK_FILE;
use crate::limits;
use crate::plan;
use crate::read::clean;
use crate::refused::Refused;
use std::fs::{File, Metadata, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

/// entries of the folder that are looked at
const ENTRIES: usize = 4096;
/// Opening a pipe must not wait for somebody at its other end (the number is that of x86-64,
/// AArch64 and RISC-V).
const O_NONBLOCK: i32 = 0o4000;

#[derive(Clone, Debug)]
pub struct Folder {
    dir: PathBuf,
}

struct Entry {
    path: PathBuf,
    name: Vec<u8>,
    meta: Metadata,
}

fn id(name: &[u8]) -> String {
    format!("{:016x}", plan::hash_bytes(name))
}

impl Folder {
    /// `<data folder>/avatars`
    pub fn new(dir: impl Into<PathBuf>) -> Folder {
        Folder { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Plain files with the right ending. Links are left out, wherever they lead: only what lies in
    /// this folder is ever opened.
    fn entries(&self) -> Vec<Entry> {
        let Ok(list) = std::fs::read_dir(&self.dir) else {
            return vec![];
        };
        let mut out = vec![];
        for e in list.take(ENTRIES).flatten() {
            let name = e.file_name().as_bytes().to_vec();
            let path = e.path();
            let ext = path.extension().map(|x| x.to_ascii_lowercase());
            if name.starts_with(b".") || !ext.is_some_and(|x| x == "glb" || x == "vrm") {
                continue;
            }
            // of the entry itself, not of what a link points at
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_file() {
                out.push(Entry { path, name, meta });
            }
        }
        out
    }

    /// The newest files, at most twelve.
    pub fn list(&self) -> Vec<OwnFile> {
        let mut v = self.entries();
        v.sort_by(|a, b| {
            (b.meta.mtime(), b.meta.mtime_nsec())
                .cmp(&(a.meta.mtime(), a.meta.mtime_nsec()))
                .then_with(|| a.name.cmp(&b.name))
        });
        let mut out: Vec<OwnFile> = vec![];
        for e in v {
            let id = id(&e.name);
            if out.len() == FILES {
                break;
            }
            if out.iter().any(|f| f.id == id) {
                continue;
            }
            let label = clean(
                &e.path.file_stem().unwrap_or_default().to_string_lossy(),
                limits::NAME,
            );
            let stamp = plan::mix(
                e.meta.len()
                    ^ plan::mix(e.meta.mtime() as u64 ^ plan::mix(e.meta.mtime_nsec() as u64)),
            );
            out.push(OwnFile { id, label, stamp });
        }
        out
    }

    /// A file of the list, by its id.
    pub fn read(&self, want: &str) -> Result<Vec<u8>, Refused> {
        let e = self
            .entries()
            .into_iter()
            .find(|e| id(&e.name) == want)
            .ok_or(Refused::Gone)?;
        let f = OpenOptions::new()
            .read(true)
            .custom_flags(O_NONBLOCK)
            .open(&e.path)
            .map_err(|_| Refused::Gone)?;
        let m = f.metadata().map_err(|_| Refused::Gone)?;
        // the very file that was looked at, and not what somebody has put in its place since
        if !m.is_file() || (m.dev(), m.ino()) != (e.meta.dev(), e.meta.ino()) {
            return Err(Refused::NotAFile);
        }
        if m.len() > limits::FILE as u64 {
            return Err(Refused::TooLarge);
        }
        let data = all(f, limits::FILE, m.len() as usize).map_err(|_| Refused::Gone)?;
        if data.len() > limits::FILE {
            return Err(Refused::TooLarge);
        }
        Ok(data)
    }

    /// what look.toml says
    pub fn look(&self) -> Option<String> {
        let path = self.dir.join("look.toml");
        if !std::fs::symlink_metadata(&path).ok()?.is_file() {
            return None;
        }
        let f = OpenOptions::new()
            .read(true)
            .custom_flags(O_NONBLOCK)
            .open(&path)
            .ok()?;
        let m = f.metadata().ok()?;
        if !m.is_file() || m.len() > LOOK_FILE as u64 {
            return None;
        }
        let data = all(f, LOOK_FILE, m.len() as usize).ok()?;
        String::from_utf8(data)
            .ok()
            .filter(|t| t.len() <= LOOK_FILE)
    }

    /// Writes look.toml, and makes the folder if it is not there yet.
    pub fn save(&self, text: &str) -> bool {
        if !self.make() {
            return false;
        }
        let new = self.dir.join(".look.toml.new");
        let write = || -> std::io::Result<()> {
            // a leftover of a crash, or a link that somebody has laid there: it is taken away,
            // never written through
            let _ = std::fs::remove_file(&new);
            let mut f = OpenOptions::new().write(true).create_new(true).open(&new)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
            std::fs::rename(&new, self.dir.join("look.toml"))
        };
        let ok = write().is_ok();
        if !ok {
            let _ = std::fs::remove_file(&new);
        }
        ok
    }

    /// Makes the folder, for saving and when the user asks to open it.
    pub fn make(&self) -> bool {
        std::fs::create_dir_all(&self.dir).is_ok()
    }
}

/// at most one byte more than `most`, so that the caller sees that it was too much
fn all(f: File, most: usize, len: usize) -> std::io::Result<Vec<u8>> {
    let mut data = Vec::with_capacity(len.min(most) + 1);
    f.take(most as u64 + 1).read_to_end(&mut data)?;
    Ok(data)
}
