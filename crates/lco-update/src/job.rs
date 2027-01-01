//! What runs beside the window: getting a version ready to go in. SPDX-License-Identifier: GPL-3.0-only

use crate::fetch::{Net, Source, Trouble};
use crate::index::Index;
use crate::place::Places;
use crate::set::{self, Refused};
use crate::state::Named;
use semver::Version;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// so many bytes are there
    Fetching(u64),
    /// all are there: unpacking and checking
    Checking,
}

/// Fetch the version of `index` and make a set of it that is ready to go in.
pub fn get(
    net: &Net,
    from: &Source,
    index: &Index,
    p: &Places,
    stop: &AtomicBool,
    tell: &mut dyn FnMut(Step),
) -> Result<Named, Trouble> {
    let package = index.package(p.image.is_some()).ok_or(Trouble::Gone)?;
    let dir = p.updates();
    std::fs::create_dir_all(&dir).map_err(|e| Trouble::Disk(format!("{}: {e}", dir.display())))?;
    let name = format!("{}.part", package.sha256);
    drop_parts(p, Some(&name));
    let part = dir.join(name);
    let have = std::fs::metadata(&part).map_or(0, |m| m.len());
    // the rest of the download, the new version, a copy of the old one and the files in their places
    let need = package.size.saturating_sub(have) + 2 * package.unpacked + (64 << 20);
    if room(&dir).is_some_and(|r| r < need) {
        return Err(Trouble::Room(need));
    }
    net.package(from, package, &part, stop, &mut |n| tell(Step::Fetching(n)))?;
    tell(Step::Checking);
    let set = match p.image {
        // its checksum was the right one, and there is nothing to unpack
        Some(_) => set::adopt(&part, &p.sets(), index, package),
        None => set::unpack(
            &part,
            &p.sets(),
            &index.version,
            package.unpacked,
            stop,
            &|f| ask(f, "--version", p).map(|_| ()),
        ),
    }
    .map_err(|e| match e {
        _ if stop.load(Ordering::Relaxed) => Trouble::Stopped,
        Refused::Disk(e) => Trouble::Disk(e),
        Refused::Package(e) => {
            let _ = std::fs::remove_file(&part);
            Trouble::Broken(e)
        }
    })?;
    probe(&set.program(), &index.version, p).map_err(Trouble::Unfit)?;
    let _ = std::fs::remove_file(&part);
    Ok(Named::of(&set))
}

/// Remove the downloads, but not this one.
pub(crate) fn drop_parts(p: &Places, but: Option<&str>) {
    for e in std::fs::read_dir(p.updates())
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = e.file_name();
        let name = name.to_string_lossy();
        if name.ends_with(".part") && Some(name.as_ref()) != but {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// The bytes that can still be written to the filesystem of `dir`.
pub fn room(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let dir = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    // SAFETY: a zeroed struct of numbers that the call fills
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: a path that ends with a zero and a struct we own
    (unsafe { libc::statvfs(dir.as_ptr(), &mut s) } == 0).then(|| s.f_bavail * s.f_frsize)
}

/// The version a program says it is.
pub fn version_of(program: &Path, p: &Places) -> Result<Version, String> {
    let said = ask(program, "--version", p)?;
    let v = said.trim_end().strip_prefix("lutris-console ");
    v.and_then(|v| Version::parse(v).ok())
        .ok_or_else(|| format!("{}: no version in {said:?}", program.display()))
}

/// Does this program start on this PC, is it the version it should be, and does it look for its files where they will be?
pub fn probe(program: &Path, version: &Version, p: &Places) -> Result<(), String> {
    let helper = p.data.join("lutris-console/helper/lco_lutris_helper.py");
    let mut asks = vec![("--version", format!("lutris-console {version}"))];
    // an AppImage has its files with it, at another path in every run
    if p.image.is_none() {
        asks.push(("--helper-path", helper.display().to_string()));
    }
    for (arg, want) in asks {
        let got = ask(program, arg, p)?;
        if got.trim_end() != want {
            return Err(format!("{arg}: {got:?} instead of {want:?}"));
        }
    }
    Ok(())
}

/// What the program prints for this argument, within ten seconds; an AppImage that has to unpack itself first gets a minute.
fn ask(program: &Path, arg: &str, p: &Places) -> Result<String, String> {
    let unpack = p.image.as_ref().and_then(|i| i.unpack());
    let mut c = Command::new(program);
    c.args(unpack).arg(arg).env("XDG_DATA_HOME", &p.data);
    let most = if unpack.is_some() { 60 } else { 10 };
    answer(&mut c, Duration::from_secs(most)).map_err(|e| format!("{} {arg}: {e}", program.display()))
}

/// Run a program and take what it prints (at most 4 KiB). An error: it did not start, did not end well, or took longer than `most`.
/// It gets none of our own variables.
pub fn answer(c: &mut Command, most: Duration) -> Result<String, String> {
    let failed = |e: &dyn std::fmt::Display| e.to_string();
    c.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        // the log goes to stdout
        .env_remove("RUST_LOG");
    for (k, _) in std::env::vars_os() {
        if k.as_encoded_bytes().starts_with(b"LCO_") {
            c.env_remove(k);
        }
    }
    let end = Instant::now() + most;
    let mut child = loop {
        match c.spawn() {
            // a program somebody else started while the file was written still holds it for a moment
            Err(e)
                if e.kind() == std::io::ErrorKind::ExecutableFileBusy && Instant::now() < end =>
            {
                std::thread::sleep(Duration::from_millis(50));
            }
            c => break c.map_err(|e| failed(&e))?,
        }
    };
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(5)),
            other => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(match other {
                    Err(e) => failed(&e),
                    _ => failed(&"no answer"),
                });
            }
        }
    };
    if !status.success() {
        return Err(failed(&status));
    }
    let mut out = String::new();
    if let Some(o) = child.stdout.take() {
        o.take(4096)
            .read_to_string(&mut out)
            .map_err(|e| failed(&e))?;
    }
    Ok(out)
}

#[cfg(test)]
#[path = "job_tests.rs"]
mod tests;
