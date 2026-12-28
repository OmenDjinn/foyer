//! Writes that are on the disk when they are said to be. SPDX-License-Identifier: GPL-3.0-only

use std::fs::File;
use std::io::{Error, Result, Write};
use std::os::fd::AsRawFd;
use std::path::Path;

/// Write a file whole: a temp file beside it, flushed, renamed over it, its folder flushed. The temp file always has the
/// same name, so one that a crash left is written over the next time.
pub fn write(p: &Path, bytes: &[u8]) -> Result<()> {
    let mut name = p.file_name().unwrap_or_default().to_owned();
    name.push(".tmp");
    let tmp = p.with_file_name(name);
    let done = (|| {
        let mut f = File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::rename(&tmp, p)
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done.and_then(|()| folder(p.parent().unwrap_or(Path::new("."))))
}

/// The names in a folder are on the disk.
pub fn folder(p: &Path) -> Result<()> {
    File::open(p)?.sync_all()
}

/// Everything written so far to the filesystem of `p` is on the disk. One call for hundreds of files: flushing each of
/// them takes some milliseconds.
pub fn filesystem(p: &Path) -> Result<()> {
    let f = File::open(p)?;
    // SAFETY: a plain system call on a file that is open during it
    match unsafe { libc::syncfs(f.as_raw_fd()) } {
        0 => Ok(()),
        _ => Err(Error::last_os_error()),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_file_is_replaced_whole_and_nothing_is_left_beside_it() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("a.json");
        std::fs::write(t.path().join("a.json.tmp"), "left by a crash").unwrap();
        super::write(&f, b"one").unwrap();
        super::write(&f, b"two").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"two");
        assert_eq!(std::fs::read_dir(t.path()).unwrap().count(), 1);
        super::filesystem(t.path()).unwrap();
        // a folder in its place: an error, and still nothing beside it
        let d = t.path().join("d");
        std::fs::create_dir(&d).unwrap();
        assert!(super::write(&d, b"x").is_err());
        assert_eq!(std::fs::read_dir(t.path()).unwrap().count(), 2);
    }
}
