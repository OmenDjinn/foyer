//! Moving a file to the freedesktop trash of the user (`$XDG_DATA_HOME/Trash`: `files/` and `info/`), so it can be
//! restored from the file manager. Nothing is ever unlinked: the `.trashinfo` is claimed with `create_new`, the file
//! is renamed (or copied whole and only then removed when the trash is on another file system).
//!
//! This is the core of what lco-media's PresentMon library had; that crate keeps its own `.csv` rule and calls
//! [`trash_in`]. Which files may be trashed (the Foyer capture folders, the capture folder of PresentMon) is a
//! decision of the host, not of this module: any regular file is accepted here.

use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The most bytes of a name in the trash: 255 of a file system less `.trashinfo` and a `.10000`.
const NAME_BYTES: usize = 239;

/// The trash folder of the user: `$XDG_DATA_HOME/Trash` (an absolute path), else `~/.local/share/Trash`.
pub fn trash_dir() -> PathBuf {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/"))
                .join(".local/share")
        });
    data.join("Trash")
}

/// Percent-encodes a path for the `Path=` key of a `.trashinfo` (slashes and unreserved characters stay).
pub fn percent_encode_path(p: &str) -> String {
    percent_encode(p.as_bytes())
}

/// As [`percent_encode_path`], for a path that need not be UTF-8: the bytes are what brings the file back.
fn percent_encode(p: &[u8]) -> String {
    let mut s = String::new();
    for &b in p {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~') {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

/// Moves a regular file into the trash of the user ([`trash_dir`]).
pub fn trash(path: &Path) -> std::io::Result<()> {
    trash_in(&trash_dir(), path)
}

/// Moves a regular file into the trash folder `trash_dir`; a symlink, a folder or a missing path is an error.
pub fn trash_in(trash_dir: &Path, path: &Path) -> std::io::Result<()> {
    let place = claim(trash_dir, path)?;
    if std::fs::rename(path, &place.file).is_ok() {
        return Ok(());
    }
    // another file system: copy, then remove the original only once the copy is whole
    let copied = std::fs::copy(path, &place.file).and_then(|_| std::fs::remove_file(path));
    if copied.is_err() {
        place.give_back();
    }
    copied
}

/// Puts `with` (a file on the same file system) in the place of `path`, whose file goes to the trash folder `trash_dir`.
/// There is a whole file under the name `path` all the time: the old one until it is safe in the trash, then the new
/// one. After an error the old one is still there and `with` is where it was.
pub fn replace_in(trash_dir: &Path, path: &Path, with: &Path) -> std::io::Result<()> {
    let place = claim(trash_dir, path)?;
    // a second name for the same file; on another file system (or one without them) a copy
    let kept = std::fs::hard_link(path, &place.file).or_else(|_| {
        std::fs::copy(path, &place.file)?;
        let f = std::fs::File::options().write(true).open(&place.file)?;
        if let Ok(when) = std::fs::metadata(path).and_then(|m| m.modified()) {
            let _ = f.set_times(std::fs::FileTimes::new().set_modified(when));
        }
        f.sync_all()
    });
    let done = kept.and_then(|()| std::fs::rename(with, path));
    if done.is_err() {
        place.give_back();
    }
    done
}

/// A name that was claimed in the trash: the place of the file, and its `.trashinfo`, which is written.
struct Place {
    file: PathBuf,
    info: PathBuf,
}

impl Place {
    /// Nothing came: the trash is as it was.
    fn give_back(&self) {
        let _ = std::fs::remove_file(&self.file);
        let _ = std::fs::remove_file(&self.info);
    }
}

/// Finds a free name in the trash for the regular file `path` and writes its `.trashinfo`.
fn claim(trash_dir: &Path, path: &Path) -> std::io::Result<Place> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let meta = std::fs::symlink_metadata(path)?;
    if !meta.is_file() || name.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "only a regular file can be trashed",
        ));
    }
    let abs = std::fs::canonicalize(path.parent().unwrap_or(Path::new(".")))?
        .join(path.file_name().unwrap_or_default());
    let files = trash_dir.join("files");
    let info = trash_dir.join("info");
    std::fs::create_dir_all(&files)?;
    std::fs::create_dir_all(&info)?;
    // pick a name that is free in both folders; create_new on the .trashinfo claims it atomically
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (name[..i].to_string(), name[i..].to_string()),
        _ => (name.clone(), String::new()),
    };
    // a long name is cut in the trash only: `<name>.trashinfo`, with a number, must still be a file name
    let mut cut = stem.len().min(NAME_BYTES.saturating_sub(ext.len()));
    while !stem.is_char_boundary(cut) {
        cut -= 1;
    }
    let stem = &stem[..cut];
    let text = format!(
        "[Trash Info]\nPath={}\nDeletionDate={}\n",
        percent_encode(abs.as_os_str().as_bytes()),
        deletion_date(SystemTime::now())
    );
    let mut n = 0u32;
    loop {
        let candidate = if n == 0 {
            format!("{stem}{ext}")
        } else {
            format!("{stem}.{n}{ext}")
        };
        let info_file = info.join(format!("{candidate}.trashinfo"));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&info_file)
        {
            Ok(mut f) => {
                let place = Place {
                    file: files.join(&candidate),
                    info: info_file,
                };
                if std::fs::symlink_metadata(&place.file).is_ok() {
                    // (a file without a .trashinfo stays)
                    let _ = std::fs::remove_file(&place.info);
                } else if let Err(e) = f.write_all(text.as_bytes()) {
                    let _ = std::fs::remove_file(&place.info);
                    return Err(e);
                } else {
                    return Ok(place);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
        n += 1;
        if n > 10_000 {
            return Err(std::io::Error::other("no free name in the trash"));
        }
    }
}

/// The local time as `YYYY-MM-DDTHH:MM:SS` (the `DeletionDate` of a `.trashinfo`).
pub(crate) fn deletion_date(at: SystemTime) -> String {
    let secs = at
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    // SAFETY: localtime_r writes only into the zeroed tm owned here
    let tm = unsafe {
        let t = secs as nix::libc::time_t;
        let mut tm: nix::libc::tm = std::mem::zeroed();
        nix::libc::localtime_r(&t, &mut tm);
        tm
    };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec
    )
}

#[cfg(test)]
#[path = "trash_tests.rs"]
mod tests;
