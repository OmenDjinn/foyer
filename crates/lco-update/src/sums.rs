//! SHA-256 of files, in pieces. SPDX-License-Identifier: GPL-3.0-only

use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

fn hex(d: impl AsRef<[u8]>) -> String {
    d.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// The sum of a text.
pub fn of(bytes: &[u8]) -> String {
    hex(Sha256::digest(bytes))
}

/// The sum and the length of a file. `stop` ends it early (`Interrupted`).
pub fn of_file(p: &Path, stop: Option<&AtomicBool>) -> std::io::Result<(String, u64)> {
    copy(
        &mut std::fs::File::open(p)?,
        &mut std::io::sink(),
        u64::MAX,
        stop,
    )
}

/// Copy at most `most` bytes, with their sum. More than that is an error.
pub fn copy(
    from: &mut dyn Read,
    to: &mut dyn Write,
    most: u64,
    stop: Option<&AtomicBool>,
) -> std::io::Result<(String, u64)> {
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut all = 0u64;
    loop {
        if stop.is_some_and(|s| s.load(Ordering::Relaxed)) {
            return Err(std::io::Error::other("stopped"));
        }
        let n = match from.read(&mut buf) {
            Ok(0) => return Ok((hex(h.finalize()), all)),
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        all += n as u64;
        if all > most {
            return Err(std::io::Error::other("it is longer than it says"));
        }
        h.update(&buf[..n]);
        to.write_all(&buf[..n])?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sum_is_the_one_of_sha256sum_and_a_copy_has_a_limit() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("f");
        std::fs::write(&f, "abc").unwrap();
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(of_file(&f, None).unwrap(), (abc.to_string(), 3));
        let mut out = Vec::new();
        assert_eq!(copy(&mut &b"abc"[..], &mut out, 3, None).unwrap().0, abc);
        assert_eq!(out, b"abc");
        assert!(copy(&mut &b"abcd"[..], &mut out, 3, None).is_err());
        assert!(of_file(&f, Some(&AtomicBool::new(true))).is_err());
        assert!(of_file(&t.path().join("none"), None).is_err());
    }
}
