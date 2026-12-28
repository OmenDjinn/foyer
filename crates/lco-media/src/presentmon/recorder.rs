//! The recorder: `presentmon capture` as a child process that writes one capture file while a game runs.
//! SPDX-License-Identifier: GPL-3.0-only

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// How long `stop` waits for the recorder to finish its file after SIGINT before it kills it.
const STOP_WAIT: Duration = Duration::from_secs(4);

pub struct Recorder {
    child: Child,
    out: PathBuf,
}

fn pids_file() -> Option<PathBuf> {
    let rt = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())?;
    Some(rt.join("lutris-console/presentmon-recorders.json"))
}

/// Start time of a process (field 22 of /proc/<pid>/stat), which tells a pid from a reused one.
fn start_time(pid: u32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // the command name is in parentheses and may hold spaces: count the fields after the last ')'
    let rest = &stat[stat.rfind(')')? + 1..];
    rest.split_whitespace().nth(19)?.parse().ok()
}

fn read_pids(path: &Path) -> serde_json::Map<String, serde_json::Value> {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

fn write_pids(path: &Path, map: &serde_json::Map<String, serde_json::Value>) {
    use std::os::unix::fs::DirBuilderExt;
    if let Some(dir) = path.parent() {
        let _ = std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir);
    }
    let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    if let Ok(bytes) = serde_json::to_vec(map) {
        if std::fs::write(&tmp, bytes).is_ok() && std::fs::rename(&tmp, path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

/// The pid file is read-modify-written from several threads (start on the UI thread, stop on a worker).
static PIDS_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn remember(pid: u32) {
    let Some(path) = pids_file() else { return };
    let _g = PIDS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut map = read_pids(&path);
    let me = std::process::id();
    map.insert(
        pid.to_string(),
        serde_json::json!({
            "start": start_time(pid).unwrap_or(0),
            "owner": me,
            "owner_start": start_time(me).unwrap_or(0),
        }),
    );
    write_pids(&path, &map);
}

fn forget(pid: u32) {
    let Some(path) = pids_file() else { return };
    let _g = PIDS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut map = read_pids(&path);
    if map.remove(&pid.to_string()).is_some() {
        write_pids(&path, &map);
    }
}

/// Recorders a crashed console left behind (they would run for ever and fill the disk): every pid in
/// the crash-safety file that is still the same `presentmon capture` process gets SIGINT, so it
/// closes its file. Returns how many were signalled. Call it once at start-up.
pub fn reap_stale_recorders() -> usize {
    let Some(path) = pids_file() else { return 0 };
    reap_in(&path)
}

/// The recorder's start time and its owning console (pid, start time) from one file entry. The old
/// format was a bare number (the recorder's start time) with no owner.
fn entry_parts(v: &serde_json::Value) -> (Option<u64>, Option<(u32, u64)>) {
    if let Some(o) = v.as_object() {
        let owner = o.get("owner").and_then(|x| x.as_u64()).map(|p| {
            (
                p as u32,
                o.get("owner_start").and_then(|x| x.as_u64()).unwrap_or(0),
            )
        });
        return (o.get("start").and_then(|x| x.as_u64()), owner);
    }
    (v.as_u64(), None)
}

/// Whether the console that started a recorder is still the same running process. An entry with no
/// owner (old file format) counts as stale.
fn owner_alive(owner: Option<(u32, u64)>) -> bool {
    let Some((pid, started)) = owner else {
        return false;
    };
    match start_time(pid) {
        Some(t) => started == 0 || t == started,
        None => false,
    }
}

pub(crate) fn reap_in(path: &Path) -> usize {
    let _g = PIDS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let map = read_pids(path);
    let mut kept = serde_json::Map::new();
    let mut n = 0;
    for (pid_s, v) in &map {
        let (started, owner) = entry_parts(v);
        if owner_alive(owner) {
            // another running console's recorder (or ours): not stale
            kept.insert(pid_s.clone(), v.clone());
            continue;
        }
        let Ok(pid) = pid_s.parse::<u32>() else {
            continue;
        };
        let cmdline = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
        let args: Vec<&[u8]> = cmdline
            .split(|&b| b == 0)
            .filter(|a| !a.is_empty())
            .collect();
        let is_capture = args
            .first()
            .is_some_and(|a| a.rsplit(|&b| b == b'/').next() == Some(b"presentmon"))
            && args.get(1).is_some_and(|a| *a == b"capture");
        let same = started.is_none_or(|s| s == 0 || start_time(pid) == Some(s));
        if is_capture && same {
            unsafe { libc::kill(pid as i32, libc::SIGINT) };
            n += 1;
        }
    }
    if kept.is_empty() {
        if path.exists() {
            let _ = std::fs::remove_file(path);
        }
    } else if kept.len() != map.len() {
        write_pids(path, &kept);
    }
    n
}

impl Recorder {
    /// `presentmon capture --output_file <out> --no_console_stats [--process_name N]` in its own
    /// process group, with no terminal, dying with us (SIGTERM when this process goes).
    ///
    /// Call it from a long-lived thread (the main/UI thread): `PR_SET_PDEATHSIG` fires when the
    /// *thread* that spawned the child exits, not only when the process does, so a recorder started
    /// from a short-lived worker thread would be sent SIGTERM as soon as that worker finishes.
    pub fn start(bin: &Path, out: &Path, process_name: Option<&str>) -> std::io::Result<Recorder> {
        if let Some(dir) = out.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut cmd = Command::new(bin);
        cmd.arg("capture")
            .arg("--output_file")
            .arg(out)
            .arg("--no_console_stats");
        if let Some(name) = process_name.filter(|n| !n.is_empty()) {
            cmd.arg("--process_name").arg(name);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0);
        unsafe {
            cmd.pre_exec(|| {
                // if the console dies the recorder gets SIGTERM instead of recording for ever
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM as libc::c_ulong);
                Ok(())
            });
        }
        let child = cmd.spawn()?;
        remember(child.id());
        Ok(Recorder {
            child,
            out: out.to_path_buf(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.out
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Is the recorder still running? (It ends by itself when the game's process ends.)
    pub fn running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Ends the recording: SIGINT (it closes the file), up to 4 s of waiting, then SIGKILL of the whole
    /// group. Returns within about 4.5 s whatever the child does.
    pub fn stop(mut self) {
        let pid = self.child.id() as i32;
        if matches!(self.child.try_wait(), Ok(None)) {
            unsafe { libc::kill(pid, libc::SIGINT) };
            let t0 = Instant::now();
            while t0.elapsed() < STOP_WAIT {
                if !matches!(self.child.try_wait(), Ok(None)) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            if matches!(self.child.try_wait(), Ok(None)) {
                unsafe { libc::kill(-pid, libc::SIGKILL) };
                let _ = self.child.kill();
                let _ = self.child.wait();
            }
        }
        forget(pid as u32);
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        // a recorder dropped without stop(): do not leave it running, nor its pid in the crash file.
        // stop() consumes self and has already forgotten the pid; forget() of an unknown pid is a no-op.
        let pid = self.child.id();
        if matches!(self.child.try_wait(), Ok(None)) {
            unsafe { libc::kill(pid as i32, libc::SIGINT) };
            // reap it (no zombie) and kill it if it ignores SIGINT, without blocking the dropper
            std::thread::spawn(move || {
                let t0 = Instant::now();
                loop {
                    let mut status = 0;
                    let r = unsafe { libc::waitpid(pid as i32, &mut status, libc::WNOHANG) };
                    if r != 0 {
                        break; // reaped (r == pid) or already gone (r < 0)
                    }
                    if t0.elapsed() >= STOP_WAIT {
                        unsafe { libc::kill(-(pid as i32), libc::SIGKILL) };
                        unsafe { libc::waitpid(pid as i32, &mut status, 0) };
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            });
        }
        forget(pid);
    }
}

#[cfg(test)]
#[path = "recorder_tests.rs"]
mod tests;
