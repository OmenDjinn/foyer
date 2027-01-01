//! The Lutris-open detector of D55 on a private session bus (spec 10.8 `lutris_probe_dbus_name`).
//!
//! A private `dbus-daemon` (no service folders, so nothing can be bus-activated) listens on a socket in a
//! temp folder. A small Python script claims `net.lutris.Lutris` the way Lutris does (a
//! `Gio.Application` with that id, `L/gui/application.py:71`), with the private bus as its only session
//! bus. The real session bus is never asked: every call names the private address, and no process
//! variable is changed.

mod common;
use common::wait_until;
use lco_core::lutris_probe::{BusThenProc, LutrisProbe, ProcScan, Seen};
use lco_desktop::lutris::{LUTRIS_BUS_NAME, name_has_owner_at};
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};

/// Kills a child even when an assertion panics (our own child, by its pid).
struct Guard(Child);
impl Drop for Guard {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

/// The child gets SIGKILL when this test process dies.
fn die_with_parent(cmd: &mut Command) {
    // SAFETY: only prctl(2), async-signal-safe, runs between fork and exec.
    unsafe {
        cmd.pre_exec(|| {
            if libc::prctl(
                libc::PR_SET_PDEATHSIG,
                libc::SIGKILL as libc::c_ulong,
                0,
                0,
                0,
            ) != 0
            {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

fn start_bus(dir: &std::path::Path) -> (Guard, String) {
    let conf = dir.join("bus.conf");
    let sock = dir.join("bus.sock");
    std::fs::write(
        &conf,
        format!(
            "<!DOCTYPE busconfig PUBLIC \"-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN\" \
\"http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd\"><busconfig><type>session</type>\
<listen>unix:path={}</listen><auth>EXTERNAL</auth><policy context=\"default\">\
<allow send_destination=\"*\" eavesdrop=\"true\"/><allow eavesdrop=\"true\"/><allow own=\"*\"/>\
</policy></busconfig>",
            sock.display()
        ),
    )
    .unwrap();
    let mut cmd = Command::new("dbus-daemon");
    cmd.arg("--nofork")
        .arg(format!("--config-file={}", conf.display()))
        .arg("--print-address=1")
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    die_with_parent(&mut cmd);
    let mut g = Guard(
        cmd.spawn()
            .expect("dbus-daemon is not installed; this test needs it (package: dbus)"),
    );
    let mut line = String::new();
    BufReader::new(g.0.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let addr = line.trim().to_owned();
    assert!(
        addr.contains(&sock.display().to_string()),
        "unexpected address {addr}"
    );
    (g, addr)
}

/// What Lutris does at start: a `Gio.Application` with the id `net.lutris.Lutris` registers on the
/// session bus. Prints `owned` once registered and holds the name until its stdin closes.
const CLAIM: &str = r#"
import sys
import gi
gi.require_version("Gio", "2.0")
from gi.repository import Gio
app = Gio.Application(application_id="net.lutris.Lutris", flags=Gio.ApplicationFlags.FLAGS_NONE)
if not app.register(None) or app.get_is_remote():
    sys.exit("could not own net.lutris.Lutris")
print("owned", flush=True)
sys.stdin.read()
"#;

fn claim(addr: &str) -> Guard {
    let mut cmd = Command::new("/usr/bin/python3");
    cmd.arg("-I")
        .arg("-c")
        .arg(CLAIM)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("DBUS_SESSION_BUS_ADDRESS", addr)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    die_with_parent(&mut cmd);
    let mut g = Guard(cmd.spawn().expect("python3"));
    let mut line = String::new();
    BufReader::new(g.0.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line.trim(), "owned", "the stand-in Lutris did not register");
    g
}

#[test]
fn lutris_probe_dbus_name() {
    let dir = tempfile::tempdir().unwrap();
    let (_daemon, addr) = start_bus(dir.path());
    // an empty proc tree: an answer can only come from the bus
    let empty_proc = tempfile::tempdir().unwrap();
    let probe = BusThenProc::with_proc(
        || name_has_owner_at(&addr, LUTRIS_BUS_NAME),
        ProcScan {
            proc_root: empty_proc.path().to_path_buf(),
            uid: 0,
            own_pid: std::process::id(),
            below: None,
        },
    );

    // nobody owns the name yet
    assert_eq!(name_has_owner_at(&addr, LUTRIS_BUS_NAME), Ok(false));
    assert_eq!(probe.probe(), Seen::Bus(false));
    assert!(!probe.lutris_open());

    // a stand-in Lutris claims it
    let mut lutris = claim(&addr);
    assert_eq!(name_has_owner_at(&addr, LUTRIS_BUS_NAME), Ok(true));
    assert_eq!(probe.probe(), Seen::Bus(true));
    assert!(probe.lutris_open());
    // another name is not Lutris
    assert_eq!(name_has_owner_at(&addr, "net.lutris.Other"), Ok(false));

    // it quits: the name is released and the probe says no again
    drop(lutris.0.stdin.take());
    lutris.0.wait().unwrap();
    wait_until("the name is released", || {
        name_has_owner_at(&addr, LUTRIS_BUS_NAME) == Ok(false)
    });
    assert_eq!(probe.probe(), Seen::Bus(false));
}
