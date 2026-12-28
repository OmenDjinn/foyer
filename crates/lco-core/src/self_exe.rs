//! Starting another copy of this program (the in-game overlay, the radial menu, the second try with
//! another renderer), and the name such a copy carries.
//!
//! An install while the console runs replaces its program file. The running process keeps its own
//! file (the kernel holds it open), but the path now names the new file or nothing:
//! `std::env::current_exe()` then reads `<path> (deleted)`. A copy started from that path fails
//! ("No such file or directory"), or is a newer build than the process it talks to. So when the
//! path no longer holds the running program, [`command`] starts the copy from `/proc/self/exe`,
//! the file the kernel kept. The kernel names a process after the file it was started from, which
//! makes such a copy `exe`; [`restore_name`] gives it its own name back (the tracker trusts the
//! launch mark of a `lutris-console` process only).

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The running program's own file, as the kernel keeps it.
const KEPT: &str = "/proc/self/exe";

/// A command that starts another copy of this very program: from its path while the path still
/// holds it, else from the file the kernel kept, with the path as `argv[0]`.
pub fn command() -> std::io::Result<Command> {
    use std::os::unix::process::CommandExt;
    let exe = std::env::current_exe()?;
    let (file, arg0) = pick(&exe, holds_this(&exe));
    let mut c = Command::new(file);
    if let Some(a) = arg0 {
        c.arg0(a);
    }
    Ok(c)
}

/// What to start and the `argv[0]` to give it: `exe` (the path this program was started from) when
/// it still holds this program, else the kept file named after `exe` (without the kernel's
/// ` (deleted)`).
fn pick(exe: &Path, holds: bool) -> (PathBuf, Option<OsString>) {
    if holds {
        return (exe.to_path_buf(), None);
    }
    (PathBuf::from(KEPT), Some(without_deleted(exe).into()))
}

/// The path this program was started from, also when another file lies there by now, or none.
pub fn path() -> Option<PathBuf> {
    let p = std::env::current_exe().ok()?;
    Some(without_deleted(&p).to_path_buf())
}

/// Does `exe` still name the file this process runs? Yes too when `/proc` cannot tell (nothing
/// better to start then).
pub fn holds_this(exe: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(me) = std::fs::metadata(KEPT) else {
        return true;
    };
    std::fs::metadata(exe).is_ok_and(|m| m.dev() == me.dev() && m.ino() == me.ino())
}

/// `p` without the ` (deleted)` the kernel appends to the path of a removed program file.
fn without_deleted(p: &Path) -> &Path {
    let b = p.as_os_str().as_bytes();
    b.strip_suffix(b" (deleted)")
        .map_or(p, |s| Path::new(OsStr::from_bytes(s)))
}

/// When this process was started from `/proc/self/exe` (its name is then `exe`), take back the
/// name of its program file, as `argv[0]` gives it. Call it first thing in `main`: threads started
/// before keep the old name.
pub fn restore_name() {
    let Ok(comm) = std::fs::read_to_string("/proc/self/comm") else {
        return;
    };
    if let Some(name) = name_to_restore(comm.trim_end(), std::env::args_os().next().as_deref()) {
        // the process name, whichever thread writes it; the kernel cuts it to 15 bytes
        let _ = std::fs::write("/proc/self/comm", name.as_bytes());
    }
}

/// The name to take back: the file name of `arg0` when the process is named `exe`.
fn name_to_restore<'a>(comm: &str, arg0: Option<&'a OsStr>) -> Option<&'a OsStr> {
    if comm != "exe" {
        return None;
    }
    Path::new(arg0?).file_name().filter(|n| *n != "exe")
}

#[cfg(test)]
#[path = "self_exe_tests.rs"]
mod tests;
