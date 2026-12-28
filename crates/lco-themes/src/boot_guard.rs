//! Boot guard (spec 3.8): `theme-boot.json` records `{theme, attempts}` before the console theme
//! starts and is cleared once it has run long enough with its focus delivered, or at a clean exit
//! (SIGTERM and SIGHUP end the app that way too). A record also names the process that wrote it: a
//! second console started while the first still runs neither counts an attempt nor deletes the
//! first one's record (r22-EM-3). Two unfinished attempts in a row end in the safe screen
//! (`BootDecision::Failed`). Since 2026-12-19 NXE is the only console theme, so there is no
//! fallback theme to start instead.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub enum BootDecision {
    Proceed,
    /// the theme failed `MAX_ATTEMPTS` times in a row: show the safe screen, do not start it
    Failed {
        failed: String,
    },
}

#[derive(Debug, Serialize, Deserialize)]
struct Record {
    theme: String,
    attempts: u32,
    /// the process that wrote the record, and its program name (0 and empty in old records)
    #[serde(default)]
    pid: u32,
    #[serde(default)]
    exe: String,
}

/// The program name of this process (the file name of its executable).
fn own_exe() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_default()
}

/// Whether `r` was written by another console that is still running: its pid is alive and is the
/// same program (a pid reused by something else after a reboot does not count).
fn written_by_a_live_peer(r: &Record) -> bool {
    if r.pid == 0 || r.pid == std::process::id() || r.exe.is_empty() {
        return false;
    }
    let exe = std::fs::read_link(format!("/proc/{}/exe", r.pid)).ok();
    exe.and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .is_some_and(|n| n == r.exe)
}

pub struct BootGuard {
    path: PathBuf,
}

pub const MAX_ATTEMPTS: u32 = 2;

impl BootGuard {
    /// `<dir>/theme-boot.json`, `dir` normally `$XDG_STATE_HOME/lutris-console`.
    pub fn new(dir: &Path) -> Self {
        BootGuard {
            path: dir.join("theme-boot.json"),
        }
    }

    fn read(&self) -> Option<Record> {
        serde_json::from_str(&std::fs::read_to_string(&self.path).ok()?).ok()
    }

    fn record(theme: &str, attempts: u32) -> Record {
        Record {
            theme: theme.to_string(),
            attempts,
            pid: std::process::id(),
            exe: own_exe(),
        }
    }

    fn write(&self, r: &Record) {
        if let Some(d) = self.path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let tmp = self.path.with_extension("tmp");
        if std::fs::write(&tmp, serde_json::to_vec(r).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(&tmp, &self.path);
        }
    }

    /// Call before a theme starts. Counts the attempt.
    pub fn begin(&self, theme: &str) -> BootDecision {
        let prev = self.read();
        // another console is running and owns the record: this start is not a failed attempt of
        // the theme, and it leaves the record alone
        if prev.as_ref().is_some_and(written_by_a_live_peer) {
            return BootDecision::Proceed;
        }
        let attempts = match &prev {
            Some(r) if r.theme == theme => r.attempts,
            _ => 0,
        };
        if attempts >= MAX_ATTEMPTS {
            return BootDecision::Failed {
                failed: theme.to_string(),
            };
        }
        self.write(&Self::record(theme, attempts + 1));
        BootDecision::Proceed
    }

    /// The theme reached a first frame and `lco-focus()` worked: forget the attempts.
    pub fn finish_ok(&self) {
        // a record that belongs to another running console is not ours to delete
        if self.read().as_ref().is_some_and(written_by_a_live_peer) {
            return;
        }
        let _ = std::fs::remove_file(&self.path);
    }

    pub fn attempts(&self) -> u32 {
        self.read().map(|r| r.attempts).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(g: &BootGuard, attempts: u32) -> std::process::Child {
        let c = std::process::Command::new("sleep")
            .arg("60")
            .spawn()
            .unwrap();
        g.write(&Record {
            theme: "t".into(),
            attempts,
            pid: c.id(),
            exe: "sleep".into(),
        });
        c
    }

    #[test]
    fn a_second_console_does_not_count_an_attempt_or_delete_the_first_ones_record() {
        // r22-EM-3
        let d = tempfile::tempdir().unwrap();
        let g = BootGuard::new(d.path());
        let mut c = peer(&g, 1);
        assert_eq!(g.begin("t"), BootDecision::Proceed);
        assert_eq!(g.attempts(), 1, "the live peer's record is untouched");
        g.finish_ok();
        assert_eq!(g.attempts(), 1, "and its clean exit does not delete it");
        // three more launches: still not counted, never counted
        for _ in 0..3 {
            assert_eq!(g.begin("t"), BootDecision::Proceed);
        }
        assert_eq!(g.attempts(), 1);
        // the peer is gone (it was killed): the record is a failed attempt now
        c.kill().unwrap();
        c.wait().unwrap();
        assert_eq!(g.begin("t"), BootDecision::Proceed);
        assert_eq!(g.attempts(), 2);
        assert_eq!(g.begin("t"), BootDecision::Failed { failed: "t".into() });
    }

    #[test]
    fn a_reused_pid_of_another_program_is_not_a_live_console() {
        let d = tempfile::tempdir().unwrap();
        let g = BootGuard::new(d.path());
        let mut c = std::process::Command::new("sleep")
            .arg("60")
            .spawn()
            .unwrap();
        g.write(&Record {
            theme: "t".into(),
            attempts: 1,
            pid: c.id(),
            exe: "lutris-console".into(),
        });
        assert_eq!(g.begin("t"), BootDecision::Proceed);
        assert_eq!(g.attempts(), 2, "counted: that pid is not a console");
        c.kill().unwrap();
        c.wait().unwrap();
    }

    #[test]
    fn an_old_record_without_a_pid_still_counts() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(
            d.path().join("theme-boot.json"),
            r#"{"theme":"t","attempts":1}"#,
        )
        .unwrap();
        let g = BootGuard::new(d.path());
        assert_eq!(g.begin("t"), BootDecision::Proceed);
        assert_eq!(g.attempts(), 2);
    }
}
