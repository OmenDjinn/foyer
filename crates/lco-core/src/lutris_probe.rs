//! Is a Lutris window open? The detector of D55 (spec 6.2, 4.6): the console shows "Lutris is open.
//! Pressing Save in a Lutris Configure window can overwrite this change." on the four Lutris pages of
//! Properties while it says yes, and `scripts/live-backup.sh` and `live-restore.sh` refuse.
//!
//! Detection: the session bus name `net.lutris.Lutris` has an owner (read in `lco-desktop`,
//! `lco_desktop::lutris::lutris_on_session_bus`); when the bus cannot be reached (no bus, a test run) a
//! scan of this user's `/proc/<pid>/cmdline` ([`ProcScan`]). The probe is the trait [`LutrisProbe`], so a
//! test injects its own answer. Every probe is blocking (a bus call, a directory walk): run it on a worker
//! thread, every 5 s while a Lutris page is open, never on the UI thread.
//!
//! The console builds the real detector as
//! `BusThenProc::new(lco_desktop::lutris::lutris_on_session_bus)`; `lco-core` does not depend on
//! `lco-desktop`, so the bus half is passed in.

use crate::procinfo;
use std::path::PathBuf;

/// A way to tell whether a Lutris GUI of this user is running.
pub trait LutrisProbe: Send + Sync {
    /// True when a Lutris window (the GUI process) runs.
    fn lutris_open(&self) -> bool;
}

/// Is this command line a Lutris GUI? The program is `lutris` or `lutris-steamgrid`, or a Python
/// interpreter running one of them (`python3 /usr/bin/lutris`); `lutris-wrapper` and `lutris-console`
/// are not.
pub fn cmdline_is_lutris(args: &[String]) -> bool {
    procinfo::cmdline_is_lutris(args)
}

/// The `/proc` scan of D55: a process of this user, other than this one, whose command line is Lutris's
/// ([`cmdline_is_lutris`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcScan {
    /// `/proc`, or a fake tree in tests.
    pub proc_root: PathBuf,
    /// Only processes of this user count.
    pub uid: u32,
    /// This process, never counted.
    pub own_pid: u32,
    /// Only a Lutris below this folder counts: Foyer's own one, when that is in use. An open window of the system's Lutris works on
    /// another library then.
    pub below: Option<PathBuf>,
}

impl Default for ProcScan {
    fn default() -> Self {
        ProcScan::new()
    }
}

impl ProcScan {
    /// The real `/proc`, this user, this process.
    pub fn new() -> Self {
        ProcScan {
            proc_root: PathBuf::from("/proc"),
            uid: nix::unistd::getuid().as_raw(),
            own_pid: std::process::id(),
            below: lco_base::parts::own_lutris()
                .and_then(|_| Some(lco_base::parts::root()?.join("lutris"))),
        }
    }

    /// The pid of a running Lutris GUI, if any.
    pub fn find(&self) -> Option<u32> {
        procinfo::lutris_pid(
            &self.proc_root,
            self.uid,
            self.own_pid,
            self.below.as_deref(),
        )
    }
}

impl LutrisProbe for ProcScan {
    fn lutris_open(&self) -> bool {
        self.find().is_some()
    }
}

/// What [`BusThenProc::probe`] saw, and where.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// The session bus answered: the name has an owner (true) or not.
    Bus(bool),
    /// The bus could not be reached; the `/proc` scan answered.
    Proc(bool),
}

impl Seen {
    /// Lutris is open.
    pub fn is_open(self) -> bool {
        matches!(self, Seen::Bus(true) | Seen::Proc(true))
    }
}

/// The detector of D55: `bus` first (`Ok(owner)`), the `/proc` scan when it gives `Err` (no bus).
pub struct BusThenProc<F> {
    bus: F,
    proc: ProcScan,
}

impl<F> std::fmt::Debug for BusThenProc<F> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BusThenProc")
            .field("proc", &self.proc)
            .finish()
    }
}

impl<F: Fn() -> Result<bool, String> + Send + Sync> BusThenProc<F> {
    /// The bus read `bus` (in the console `lco_desktop::lutris::lutris_on_session_bus`) with the real
    /// `/proc` scan behind it.
    pub fn new(bus: F) -> Self {
        BusThenProc::with_proc(bus, ProcScan::new())
    }

    /// The same with a given scan (tests: a fake proc tree).
    pub fn with_proc(bus: F, proc: ProcScan) -> Self {
        BusThenProc { bus, proc }
    }

    /// Ask the bus; scan `/proc` only when the bus cannot be reached.
    pub fn probe(&self) -> Seen {
        match (self.bus)() {
            Ok(owner) => Seen::Bus(owner),
            Err(e) => {
                tracing::debug!(
                    "session bus not reachable for the Lutris probe ({e}); scanning /proc"
                );
                Seen::Proc(self.proc.lutris_open())
            }
        }
    }
}

impl<F: Fn() -> Result<bool, String> + Send + Sync> LutrisProbe for BusThenProc<F> {
    fn lutris_open(&self) -> bool {
        self.probe().is_open()
    }
}

/// A fixed answer (tests, the fake world).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedProbe(pub bool);

impl LutrisProbe for FixedProbe {
    fn lutris_open(&self) -> bool {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_proc(cmdlines: &[(u32, &[u8])]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (pid, raw) in cmdlines {
            let d = dir.path().join(pid.to_string());
            std::fs::create_dir(&d).unwrap();
            std::fs::write(d.join("cmdline"), raw).unwrap();
        }
        dir
    }

    fn scan(dir: &tempfile::TempDir) -> ProcScan {
        ProcScan {
            proc_root: dir.path().to_path_buf(),
            uid: nix::unistd::getuid().as_raw(),
            own_pid: 1,
            below: None,
        }
    }

    #[test]
    fn lutris_probe_bus_answer_wins_over_the_proc_scan() {
        let with = fake_proc(&[(10, b"python3\0/usr/bin/lutris\0")]);
        let without = fake_proc(&[(10, b"/usr/bin/bash\0")]);
        // the bus says no: no, even with a Lutris-looking process (a Lutris on another bus is not asked)
        let p = BusThenProc::with_proc(|| Ok(false), scan(&with));
        assert_eq!(p.probe(), Seen::Bus(false));
        assert!(!p.lutris_open());
        let p = BusThenProc::with_proc(|| Ok(true), scan(&without));
        assert_eq!(p.probe(), Seen::Bus(true));
        assert!(p.lutris_open());
    }

    #[test]
    fn lutris_probe_falls_back_to_proc_when_the_bus_is_unreachable() {
        let with = fake_proc(&[(10, b"python3\0/usr/bin/lutris\0")]);
        let without = fake_proc(&[(10, b"/usr/bin/lutris-wrapper\0x\0")]);
        let p = BusThenProc::with_proc(|| Err("no bus".to_string()), scan(&with));
        assert_eq!(p.probe(), Seen::Proc(true));
        assert!(p.lutris_open());
        let p = BusThenProc::with_proc(|| Err("no bus".to_string()), scan(&without));
        assert_eq!(p.probe(), Seen::Proc(false));
        assert!(!p.lutris_open());
    }

    #[test]
    fn lutris_probe_is_a_trait_object() {
        let probes: Vec<Box<dyn LutrisProbe>> =
            vec![Box::new(FixedProbe(true)), Box::new(FixedProbe(false))];
        assert_eq!(
            probes.iter().map(|p| p.lutris_open()).collect::<Vec<_>>(),
            [true, false]
        );
        // the real scan of this machine runs and never counts this test process
        let me = ProcScan::new();
        assert_eq!(me.own_pid, std::process::id());
        assert_ne!(me.find(), Some(std::process::id()));
    }
}
