//! Shared by the D-Bus tests of lco-desktop: a private `dbus-daemon` (no service directories, so nothing
//! can be bus-activated) on a socket in a temp dir, killed when its guard drops and when the test
//! process dies.
#![allow(dead_code)]

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

/// Kills the private daemon even when an assertion panics.
pub struct Daemon(pub Child);
impl Drop for Daemon {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

/// Start a private bus. The child is inside its kill-on-drop guard before anything can fail, and
/// it gets SIGKILL when this test process dies (r21-TP-6). `sabotage` makes the start fail after
/// the spawn (the test of the guard); the error carries the pid so the test can look for it.
pub fn start_bus(dir: &std::path::Path, sabotage: bool) -> Result<(Daemon, String), (u32, String)> {
    use std::os::unix::process::CommandExt;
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
    .map_err(|e| (0, e.to_string()))?;
    let mut cmd = Command::new("dbus-daemon");
    cmd.arg("--nofork")
        .arg(format!("--config-file={}", conf.display()))
        .arg("--print-address=1")
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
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
    let child = cmd.spawn().expect("dbus-daemon");
    let pid = child.id();
    let mut daemon = Daemon(child);
    let fail = |m: String| (pid, m);
    let mut line = String::new();
    BufReader::new(
        daemon
            .0
            .stdout
            .take()
            .ok_or_else(|| fail("no stdout".into()))?,
    )
    .read_line(&mut line)
    .map_err(|e| fail(e.to_string()))?;
    if sabotage {
        return Err(fail("sabotaged after the spawn".into()));
    }
    let addr = line.trim().to_owned();
    if !addr.contains(&sock.display().to_string()) {
        return Err(fail(format!("unexpected address {addr}")));
    }
    Ok((daemon, addr))
}
