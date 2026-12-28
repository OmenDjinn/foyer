//! The app lock: one console per data folder, and the one owner of state.db's schema (phase 4
//! spec 4.6).
//!
//! At start the console takes [`AppLock::take`] on `<data folder>/app.lock` (`flock(LOCK_EX |
//! LOCK_NB)` through [`std::fs::File::try_lock`]) and keeps the value for the life of the
//! process; the kernel drops the lock when the process ends, a crash included. While a lock is
//! held [`held`] is true. Only the holder migrates, recovers or creates `state.db`:
//! [`crate::StateDb::open`] checks [`may_own_schema`] and, without the lock, behaves as
//! [`crate::StateDb::open_no_migrate`] (an older file gives [`crate::Error::NeedsOwner`]).
//!
//! The check is off by default ([`enforce`]): the data merge ships it switched off so the gates
//! stay green until the ui agent's first commit takes the lock and calls `enforce(true)` in
//! `main.rs` (spec 12.1). Tests that need an owner call [`test_owner`].

use std::fs::{File, OpenOptions, TryLockError};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// The name of the lock file inside the console's data folder.
pub const LOCK_FILE: &str = "app.lock";

/// How many owners this process has: live [`AppLock`] values plus [`test_owner`] calls.
static OWNERS: AtomicUsize = AtomicUsize::new(0);
/// Whether [`crate::StateDb::open`] refuses to migrate without the lock.
static ENFORCE: AtomicBool = AtomicBool::new(false);

/// Proof that this process holds the app lock. Dropping it releases the lock.
#[derive(Debug)]
pub struct AppLock {
    // the open file holds the flock; closing it releases the lock
    _file: File,
    path: PathBuf,
}

impl AppLock {
    /// Take the lock on `<data_dir>/app.lock`, creating the folder and the file when needed.
    /// `Ok(None)` when another holder has it (another process, or another `AppLock` of this
    /// one): the caller says "Foyer is already running." and exits. The file holds the
    /// holder's process id, for people; nothing reads it.
    pub fn take(data_dir: &Path) -> std::io::Result<Option<AppLock>> {
        std::fs::create_dir_all(data_dir)?;
        let path = data_dir.join(LOCK_FILE);
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&path)?;
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Ok(None),
            Err(TryLockError::Error(e)) => return Err(e),
        }
        OWNERS.fetch_add(1, Ordering::SeqCst);
        let lock = AppLock { _file: file, path };
        // best effort: the pid is a hint for people, the lock is what counts
        let mut f = &lock._file;
        if f.set_len(0).is_ok() {
            let _ = writeln!(f, "{}", std::process::id());
        }
        Ok(Some(lock))
    }

    /// The lock file.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for AppLock {
    fn drop(&mut self) {
        OWNERS.fetch_sub(1, Ordering::SeqCst);
    }
}

/// True while this process holds the app lock (or a test called [`test_owner`]).
pub fn held() -> bool {
    OWNERS.load(Ordering::SeqCst) > 0
}

/// Switch the owner check of [`crate::StateDb::open`] on or off for this process (off by
/// default until the ui agent's start-up takes the lock, spec 12.1).
pub fn enforce(on: bool) {
    ENFORCE.store(on, Ordering::SeqCst);
}

/// Whether the owner check is on.
pub fn enforced() -> bool {
    ENFORCE.load(Ordering::SeqCst)
}

/// May this process migrate, recover or create state.db? True when the check is off or the lock
/// is held.
pub fn may_own_schema() -> bool {
    !enforced() || held()
}

/// Make this process an owner for the rest of its life, without a lock file (tests only: a test
/// binary that switches [`enforce`] on and needs a migrating open).
pub fn test_owner() {
    OWNERS.fetch_add(1, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The two tests never run at once: a child that one of them spawns holds a copy of every
    /// open file of this process between its fork and its exec (close-on-exec closes them only
    /// at the exec), the other test's lock included, so a lock dropped in that moment is still
    /// held and the next take is refused.
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn a_second_take_waits_until_the_first_is_dropped() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let first = AppLock::take(dir.path()).unwrap().expect("free at first");
        assert!(held());
        assert_eq!(first.path(), dir.path().join(LOCK_FILE));
        let pid = std::fs::read_to_string(first.path()).unwrap();
        assert_eq!(pid.trim(), std::process::id().to_string());
        // flock is per open file: a second open in the same process is refused too
        assert!(AppLock::take(dir.path()).unwrap().is_none());
        drop(first);
        let again = AppLock::take(dir.path()).unwrap();
        assert!(again.is_some(), "free again after the drop");
    }

    #[test]
    fn another_process_holding_the_file_is_seen() {
        // the util-linux flock(1) holds the same kind of lock in a child process; it says so on
        // stdout once it has the lock and lets go when its stdin closes
        use std::io::BufRead;
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(LOCK_FILE);
        std::fs::write(&file, b"").unwrap();
        let mut child = std::process::Command::new("flock")
            .arg("-x")
            .arg(&file)
            .args(["-c", "echo locked; read -r _ || true"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("flock(1) runs");
        let mut line = String::new();
        std::io::BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        assert_eq!(line.trim(), "locked");
        assert!(AppLock::take(dir.path()).unwrap().is_none());
        drop(child.stdin.take()); // EOF: the child's `read` returns and it exits
        assert!(child.wait().unwrap().success());
        assert!(AppLock::take(dir.path()).unwrap().is_some());
    }
}
