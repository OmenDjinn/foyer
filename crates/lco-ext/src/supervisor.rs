//! Processes: spawn in their own session and process group with a parent-death signal, kill
//! the whole group, keep the stderr log, sweep groups left behind by a killed host.

use crate::rpc::{Incoming, Rpc};
use crate::secrets::Redactor;
use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const LOG_ROTATE_BYTES: u64 = 1024 * 1024;
pub const LOG_FILES: usize = 3;
const TAIL_LINES: usize = 200;

/// Runs closures on one long-lived thread. `PR_SET_PDEATHSIG` fires when the *thread* that
/// forked the child exits, so every extension is spawned from this thread, which lives as
/// long as the host.
pub struct Spawner {
    tx: Mutex<Sender<Box<dyn FnOnce() + Send>>>,
}

impl Spawner {
    pub fn new() -> Spawner {
        let (tx, rx) = channel::<Box<dyn FnOnce() + Send>>();
        std::thread::Builder::new()
            .name("ext-spawner".into())
            .spawn(move || {
                while let Ok(f) = rx.recv() {
                    f();
                }
            })
            .expect("spawn spawner thread");
        Spawner { tx: Mutex::new(tx) }
    }

    pub fn run<T: Send + 'static>(&self, f: impl FnOnce() -> T + Send + 'static) -> T {
        let (rtx, rrx) = channel();
        let job: Box<dyn FnOnce() + Send> = Box::new(move || {
            let _ = rtx.send(f());
        });
        self.tx
            .lock()
            .unwrap()
            .send(job)
            .expect("spawner thread is alive");
        rrx.recv().expect("spawner answered")
    }
}

impl Default for Spawner {
    fn default() -> Self {
        Self::new()
    }
}

/// Everything needed to start one extension process.
pub struct SpawnSpec {
    pub id: String,
    pub dir: PathBuf,
    pub command: Vec<String>,
    pub env: Vec<(String, String)>,
    pub log_file: PathBuf,
    pub pid_file: PathBuf,
    pub redactor: Arc<Redactor>,
    /// Run under bubblewrap with this plan. `None`: run as a plain process.
    pub sandbox: Option<SandboxPlan>,
}

/// What the sandbox shows an extension (protocol.md section 3a).
#[derive(Debug, Clone, Default)]
pub struct SandboxPlan {
    /// the extension folder, read-only
    pub dir: PathBuf,
    /// its own data and cache folders, read-write
    pub rw: Vec<PathBuf>,
    /// extra read-only folders (fs_read, game folders)
    pub ro: Vec<PathBuf>,
    /// extra read-write folders (fs_write)
    pub rw_extra: Vec<PathBuf>,
    /// the other games beside a game the extension may change: empty and read-only inside
    pub hide: Vec<PathBuf>,
    /// folders inside a bound folder that are hidden again (an empty in-memory folder over them)
    pub mask: Vec<PathBuf>,
    /// HOME as the extension sees it (an empty folder)
    pub home: Option<PathBuf>,
}

/// The bubblewrap program, when it exists and works here (it needs user namespaces; inside
/// another sandbox or with them turned off it does not). Probed once.
pub fn bwrap_path() -> Option<&'static Path> {
    static P: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        // never from the user's PATH: a program planted there would run with the host's rights
        let p = PathBuf::from("/usr/bin/bwrap");
        if !p.is_file() {
            return None;
        }
        let mut cmd = Command::new(&p);
        cmd.args(base_args());
        cmd.args(["--", "/usr/bin/true"]);
        let ok = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        ok.then_some(p)
    })
    .as_deref()
}

/// Is a sandbox available (the setting is checked by the caller)?
pub fn sandbox_available() -> bool {
    bwrap_path().is_some()
}

/// The part of a bubblewrap command line every extension gets.
fn base_args() -> Vec<String> {
    let mut a: Vec<String> = vec![
        "--die-with-parent".into(),
        "--unshare-all".into(),
        // a process inside cannot make a user namespace of its own (that would give it
        // capabilities over the box), and it has no controlling terminal to inject input into
        "--unshare-user".into(),
        "--disable-userns".into(),
        "--new-session".into(),
        "--ro-bind".into(),
        "/usr".into(),
        "/usr".into(),
        "--proc".into(),
        "/proc".into(),
        "--dev".into(),
        "/dev".into(),
        // the private /tmp is memory: cap it
        "--size".into(),
        "67108864".into(),
        "--tmpfs".into(),
        "/tmp".into(),
    ];
    // /bin, /lib... are links into /usr on merged-usr systems; copy what the host has
    for d in ["/bin", "/sbin", "/lib", "/lib64"] {
        match std::fs::read_link(d) {
            Ok(t) => a.extend([
                "--symlink".into(),
                t.to_string_lossy().into_owned(),
                d.into(),
            ]),
            Err(_) if Path::new(d).is_dir() => a.extend(["--ro-bind".into(), d.into(), d.into()]),
            Err(_) => {}
        }
    }
    // no network at all: `--unshare-all` gives an empty network namespace. A `network`
    // permission only widens what `host.http` may contact; the extension has no sockets
    let etc = [
        "/etc/ld.so.cache",
        "/etc/localtime",
        "/etc/alternatives",
        "/etc/ssl/certs",
        "/etc/ca-certificates",
        "/etc/pki",
    ];
    for f in etc {
        // a link such as resolv.conf may point outside /etc: bind what it resolves to
        if let Ok(real) = Path::new(f).canonicalize() {
            a.extend([
                "--ro-bind".into(),
                real.to_string_lossy().into_owned(),
                f.into(),
            ]);
        }
    }
    a
}

/// The full command line: `bwrap <args> -- program args...` (everything after `bwrap`).
pub fn bwrap_args(plan: &SandboxPlan, prog: &Path, args: &[String]) -> Vec<String> {
    let mut a = base_args();
    if let Some(h) = &plan.home {
        a.extend([
            "--size".into(),
            "16777216".into(),
            "--tmpfs".into(),
            h.to_string_lossy().into_owned(),
        ]);
    }
    let mut bind = |flag: &str, p: &Path| {
        if p.exists() {
            let s = p.to_string_lossy().into_owned();
            a.extend([flag.to_string(), s.clone(), s]);
        }
    };
    bind("--ro-bind", &plan.dir);
    for p in &plan.ro {
        bind("--ro-bind", p);
    }
    for p in plan.rw.iter().chain(plan.rw_extra.iter()) {
        bind("--bind", p);
    }
    for p in &plan.hide {
        let s = p.to_string_lossy().into_owned();
        a.extend(["--size", "4096", "--tmpfs", s.as_str(), "--remount-ro", s.as_str()].map(String::from));
    }
    for p in &plan.mask {
        a.extend(["--tmpfs".into(), p.to_string_lossy().into_owned()]);
    }
    a.push("--chdir".into());
    a.push(plan.dir.to_string_lossy().into_owned());
    a.push("--".into());
    a.push(prog.to_string_lossy().into_owned());
    a.extend(args.iter().cloned());
    a
}

/// A running extension process.
pub struct Process {
    pub rpc: Rpc,
    child: Arc<Mutex<Child>>,
    pub pgid: i32,
    /// Start time (clock ticks) of the leader when it was spawned; 0 when /proc could not be read.
    leader_start: u64,
    pub started: Instant,
    tail: Arc<Mutex<VecDeque<String>>>,
    pid_file: PathBuf,
}

/// The environment an extension gets: a short allow list of the host's, then the host's own
/// variables (protocol.md section 3). Everything else, display and bus variables included, is gone.
pub fn base_env(host_env: impl Iterator<Item = (String, String)>) -> Vec<(String, String)> {
    host_env
        .filter(|(k, _)| {
            matches!(k.as_str(), "PATH" | "HOME" | "LANG" | "TZ")
                || k.starts_with("LC_")
                || (k.starts_with("XDG_")
                    && !k.contains("SESSION")
                    && k != "XDG_VTNR"
                    && k != "XDG_RUNTIME_DIR")
        })
        .filter(|(k, _)| !k.starts_with("LCO_") && !k.starts_with("SLINT_"))
        .collect()
}

/// Resolve `command[0]`: a file in the extension folder, or a program on PATH.
///
/// A path in the folder is checked by its name (no `..`, not absolute) and is then run as it is
/// written, not as its canonical target: a virtualenv's `venv/bin/python` is a link to the
/// system Python, which is outside the folder but is what the author meant. A link inside the
/// extension folder is trusted like the rest of the folder (packages cannot contain links).
pub fn resolve_program(dir: &Path, first: &str) -> Result<PathBuf, String> {
    resolve_program_in(dir, first, None)
}

/// The PATH inside the box: only what the box shows of the system.
pub const BOX_PATH: &str = "/usr/local/bin:/usr/bin:/bin";

/// Like [`resolve_program`]; with `search` a bare name is looked up only in those folders (the
/// box's, for a sandboxed run) and never on the host user's PATH, where a planted program
/// could stand in for `python3`.
pub fn resolve_program_in(
    dir: &Path,
    first: &str,
    search: Option<&[&str]>,
) -> Result<PathBuf, String> {
    if first.contains('/') {
        let rel = Path::new(first);
        if rel.is_absolute()
            || rel
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(format!("{first} is outside the extension folder"));
        }
        let p = dir.join(rel);
        // it must exist and be a file once links are followed
        if !p.is_file() {
            return Err(format!("{first}: no such file in the extension folder"));
        }
        Ok(p)
    } else {
        let found = match search {
            None => crate::manifest::which(first),
            Some(dirs) => dirs.iter().map(|d| Path::new(d).join(first)).find(|p| {
                use std::os::unix::fs::PermissionsExt;
                std::fs::metadata(p)
                    .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                    .unwrap_or(false)
            }),
        };
        found.ok_or_else(|| format!("program {first} not found on PATH"))
    }
}

pub fn spawn(
    spec: SpawnSpec,
    handler: Arc<dyn Incoming>,
    on_dead: Box<dyn FnOnce(String) + Send>,
) -> Result<Process, String> {
    let boxed = spec.sandbox.is_some() && bwrap_path().is_some();
    let prog = if boxed {
        resolve_program_in(
            &spec.dir,
            &spec.command[0],
            Some(&["/usr/local/bin", "/usr/bin", "/bin"]),
        )?
    } else {
        resolve_program(&spec.dir, &spec.command[0])?
    };
    let mut cmd = match (&spec.sandbox, bwrap_path()) {
        (Some(plan), Some(bwrap)) => {
            let mut c = Command::new(bwrap);
            c.args(bwrap_args(plan, &prog, &spec.command[1..]));
            c
        }
        _ => {
            let mut c = Command::new(&prog);
            c.args(&spec.command[1..]);
            c
        }
    };
    cmd.current_dir(&spec.dir)
        .env_clear()
        .envs(
            spec.env
                .iter()
                .filter(|(k, _)| !(boxed && k == "PATH"))
                .map(|(k, v)| (k, v)),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if boxed {
        cmd.env("PATH", BOX_PATH);
    }
    // SAFETY: only async-signal-safe calls (setsid, prctl, getppid, _exit) between fork and exec.
    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() < 0 {
                return Err(std::io::Error::last_os_error());
            }
            libc::prctl(
                libc::PR_SET_PDEATHSIG,
                libc::SIGKILL as libc::c_ulong,
                0,
                0,
                0,
            );
            // the host may have died between fork and prctl
            if libc::getppid() == 1 {
                libc::_exit(1);
            }
            Ok(())
        });
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("cannot start {}: {e}", prog.display()))?;
    let pgid = child.id() as i32;
    let stdin = child.stdin.take().expect("piped stdin");
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");
    // pid file for the startup sweep
    if let Some(d) = spec.pid_file.parent() {
        private_dir(d);
    }
    let start = proc_starttime(pgid).unwrap_or(0);
    let _ = std::fs::write(&spec.pid_file, format!("{pgid} {start}\n"));
    // stderr is the log
    let tail = Arc::new(Mutex::new(VecDeque::new()));
    {
        let tail = tail.clone();
        let log = spec.log_file.clone();
        let red = spec.redactor.clone();
        std::thread::Builder::new()
            .name("ext-stderr".into())
            .spawn(move || stderr_loop(stderr, log, tail, red))
            .ok();
    }
    let rpc = Rpc::start(stdout, stdin, handler, on_dead);
    let child = Arc::new(Mutex::new(child));
    // The leader's exit ends the connection even when a grandchild still holds the pipe open
    // (then there is no end-of-file). A short delay lets the reader finish what was written.
    {
        let child = child.clone();
        let rpc = rpc.clone();
        std::thread::Builder::new()
            .name("ext-exit-watch".into())
            .spawn(move || {
                loop {
                    if rpc.is_dead() {
                        return;
                    }
                    let st = child.lock().unwrap().try_wait();
                    if let Ok(Some(status)) = st {
                        std::thread::sleep(Duration::from_millis(150));
                        rpc.close(&format!("the extension exited ({status})"));
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            })
            .ok();
    }
    Ok(Process {
        rpc,
        child,
        pgid,
        leader_start: start,
        started: Instant::now(),
        tail,
        pid_file: spec.pid_file,
    })
}

fn stderr_loop(
    stderr: std::process::ChildStderr,
    log: PathBuf,
    tail: Arc<Mutex<VecDeque<String>>>,
    red: Arc<Redactor>,
) {
    if let Some(d) = log.parent() {
        private_dir(d);
    }
    let mut file = open_log(&log);
    scrubbed_lines(BufReader::new(stderr), &red, |text| {
        {
            let mut t = tail.lock().unwrap();
            if t.len() == TAIL_LINES {
                t.pop_front();
            }
            t.push_back(text.clone());
        }
        if let Some(f) = file.as_mut() {
            if f.metadata()
                .map(|m| m.len() >= LOG_ROTATE_BYTES)
                .unwrap_or(false)
            {
                rotate(&log);
                file = open_log(&log);
            }
            if let Some(f) = file.as_mut() {
                let _ = writeln!(f, "{text}");
            }
        }
    });
}

/// Read lines, join the parts of a long line (read 64 KiB at a time) before scrubbing, so a secret that
/// straddles a read boundary is still replaced. A line over 1 MiB is cut there, keeping the last
/// (longest secret - 1) bytes for the next piece so no secret is split by the cut either.
fn scrubbed_lines<R: BufRead>(mut r: R, red: &Redactor, mut emit: impl FnMut(String)) {
    const CHUNK: u64 = 64 * 1024;
    const MAX: usize = 1 << 20;
    let mut acc: Vec<u8> = Vec::new();
    let text = |b: &[u8]| red.scrub(String::from_utf8_lossy(b).trim_end_matches(['\n', '\r']));
    loop {
        let mut buf = Vec::new();
        match r.by_ref().take(CHUNK).read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => {
                if !acc.is_empty() {
                    emit(text(&acc));
                }
                return;
            }
            Ok(_) => {}
        }
        let ended = buf.ends_with(b"\n");
        acc.extend_from_slice(&buf);
        if ended {
            emit(text(&acc));
            acc.clear();
        } else if acc.len() >= MAX {
            let keep = red.longest().saturating_sub(1).min(acc.len());
            let cut = acc.len() - keep;
            emit(text(&acc[..cut]));
            acc.drain(..cut);
        }
    }
}

/// Create a folder only the user can read (logs may hold what an extension printed).
pub fn private_dir(d: &Path) {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    let _ = std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(d);
    let _ = std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700));
}

fn open_log(p: &Path) -> Option<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(p)
        .ok()
}

/// Rotate a log file that has reached the size cap (used by host.log, which shares the stderr log).
pub fn rotate_if_big(p: &Path) {
    if std::fs::metadata(p)
        .map(|m| m.len() >= LOG_ROTATE_BYTES)
        .unwrap_or(false)
    {
        rotate(p);
    }
}

fn rotate(p: &Path) {
    let name = |i: usize| -> PathBuf {
        let mut s = p.as_os_str().to_owned();
        s.push(format!(".{i}"));
        PathBuf::from(s)
    };
    let _ = std::fs::remove_file(name(LOG_FILES - 1));
    for i in (1..LOG_FILES - 1).rev() {
        let _ = std::fs::rename(name(i), name(i + 1));
    }
    let _ = std::fs::rename(p, name(1));
}

impl Process {
    /// The last stderr lines (secrets scrubbed), for the extension's page.
    pub fn log_tail(&self) -> Vec<String> {
        self.tail.lock().unwrap().iter().cloned().collect()
    }

    pub fn has_exited(&self) -> bool {
        matches!(self.child.lock().unwrap().try_wait(), Ok(Some(_)))
    }

    /// SIGTERM the group, wait `grace`, then SIGKILL whatever is left, and reap.
    pub fn kill_group(&self, grace: Duration) {
        self.rpc.close_silently("stopped by the host");
        if group_is_ours(self.pgid, self.leader_start) {
            kill_group(self.pgid, grace, Some(&self.child));
        }
        remove_pid_file_if_mine(&self.pid_file, self.pgid);
    }

    /// Wait for the leader to exit on its own (after `exit`), up to `wait`.
    pub fn wait_exit(&self, wait: Duration) -> bool {
        let end = Instant::now() + wait;
        while Instant::now() < end {
            if self.has_exited() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        self.has_exited()
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // never leave a group behind
        if group_alive(self.pgid) && group_is_ours(self.pgid, self.leader_start) {
            kill_group(self.pgid, Duration::from_millis(200), Some(&self.child));
        }
        remove_pid_file_if_mine(&self.pid_file, self.pgid);
    }
}

/// The pid file is shared by the generations of one extension: a stop that finishes late must
/// not delete the file of the process that replaced it, so only a file that still names this
/// group is removed.
pub fn remove_pid_file_if_mine(path: &Path, pgid: i32) {
    let mine = std::fs::read_to_string(path).ok().and_then(|t| {
        t.split_whitespace()
            .next()
            .and_then(|v| v.parse::<i32>().ok())
    }) == Some(pgid);
    if mine {
        let _ = std::fs::remove_file(path);
    }
}

/// Is the group `pgid` still the one we started? A leader that was reaped and whose pid number was taken by an
/// unrelated process that became a group leader (a game started through setsid) has another start time: then
/// nothing is signalled (r24-HL-8). `recorded` 0 means the start time was never known.
pub fn group_is_ours(pgid: i32, recorded: u64) -> bool {
    if recorded == 0 {
        return true;
    }
    match proc_starttime(pgid) {
        Some(now) => now == recorded,
        None => true, // the leader is gone: only members of our old group can still hold the number
    }
}

pub fn group_alive(pgid: i32) -> bool {
    // signal 0 to the group: Ok when any member exists
    killpg(Pid::from_raw(pgid), None).is_ok()
}

fn reap(child: Option<&Arc<Mutex<Child>>>) {
    if let Some(c) = child {
        let _ = c.lock().unwrap().try_wait();
    }
}

fn kill_group(pgid: i32, grace: Duration, child: Option<&Arc<Mutex<Child>>>) {
    let _ = killpg(Pid::from_raw(pgid), Signal::SIGTERM);
    let end = Instant::now() + grace;
    while Instant::now() < end {
        reap(child);
        if !group_alive(pgid) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = killpg(Pid::from_raw(pgid), Signal::SIGKILL);
    let end = Instant::now() + Duration::from_secs(2);
    while Instant::now() < end {
        reap(child);
        if !group_alive(pgid) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    if let Some(c) = child {
        let _ = c.lock().unwrap().wait();
    }
}

/// Field 22 of /proc/<pid>/stat: start time in clock ticks since boot.
pub fn proc_starttime(pid: i32) -> Option<u64> {
    let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // the command name may contain spaces and parentheses; fields continue after the last ')'
    let rest = &s[s.rfind(')')? + 2..];
    rest.split(' ').nth(19)?.parse().ok()
}

/// At startup: kill process groups left by a host that was killed without cleaning up.
/// Returns the groups that were killed.
pub fn sweep_stale(pid_dir: &Path) -> Vec<i32> {
    let mut killed = vec![];
    let Ok(rd) = std::fs::read_dir(pid_dir) else {
        return killed;
    };
    for e in rd.flatten() {
        let path = e.path();
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let mut it = text.split_whitespace();
        let (Some(pg), Some(st)) = (
            it.next().and_then(|v| v.parse::<i32>().ok()),
            it.next().and_then(|v| v.parse::<u64>().ok()),
        ) else {
            let _ = std::fs::remove_file(&path);
            continue;
        };
        // a damaged or truncated file must never make us signal a group that is not an extension's:
        // 0 is our own group, 1 and below are init or a negative number (which `kill` reads as a
        // process id), our own group is never a stale one, and a start time of 0 never existed
        if pg <= 1 || st == 0 || pg == nix::unistd::getpgrp().as_raw() {
            tracing::warn!(
                "pid file {} names group {pg} (start {st}): removed, nothing signalled",
                path.display()
            );
            let _ = std::fs::remove_file(&path);
            continue;
        }
        // is the recorded leader a different process now? then the pgid number is not ours
        let leader_start = proc_starttime(pg);
        let ours = match leader_start {
            Some(s) => s == st,
            None => group_alive(pg), // leader gone but members left: the group is still the old one
        };
        if ours && group_alive(pg) {
            kill_group(pg, Duration::from_millis(300), None);
            killed.push(pg);
        }
        let _ = std::fs::remove_file(&path);
    }
    killed
}

#[cfg(test)]
mod scrub_tests {
    use super::*;

    fn lines(input: &[u8], red: &Redactor) -> Vec<String> {
        let mut v = Vec::new();
        scrubbed_lines(std::io::Cursor::new(input.to_vec()), red, |t| v.push(t));
        v
    }

    #[test]
    fn a_secret_across_the_64_kib_read_boundary_is_still_replaced() {
        let red = Redactor::default();
        red.add("hunter2-secret");
        let mut line = vec![b'a'; 64 * 1024 - 5];
        line.extend_from_slice(b"hunter2-secret");
        line.extend_from_slice(b" tail\n");
        let out = lines(&line, &red);
        assert_eq!(out.len(), 1, "one logical line");
        assert!(!out[0].contains("hunter2"), "no part of the secret is left");
        assert!(out[0].ends_with("*** tail"));
    }

    #[test]
    fn a_secret_across_the_1_mib_cut_is_replaced() {
        let red = Redactor::default();
        red.add("hunter2-secret");
        let mut line = vec![b'a'; (1 << 20) - 6];
        line.extend_from_slice(b"hunter2-secret");
        line.extend_from_slice(&vec![b'b'; 70_000]);
        line.push(b'\n');
        let all = lines(&line, &red).join("|");
        assert!(
            !all.contains("hunter2") && !all.contains("-secret"),
            "{}",
            all.len()
        );
        assert!(all.contains("***"));
    }

    #[test]
    fn the_percent_encoded_form_is_replaced_too() {
        let red = Redactor::default();
        red.add("p@ss word&1");
        let out = lines(b"GET /?k=p%40ss%20word%261 and p@ss word&1\n", &red);
        assert_eq!(out, vec!["GET /?k=*** and ***".to_string()]);
    }
}

#[cfg(test)]
mod pid_reuse_tests {
    use super::*;
    use std::os::unix::process::CommandExt;

    #[test]
    fn a_group_whose_leader_has_another_start_time_is_not_ours() {
        // a stand-in for a reused pid number: a live group leader of someone else
        let mut c = std::process::Command::new("sleep");
        c.arg("30").process_group(0);
        let mut child = c.spawn().unwrap();
        let pgid = child.id() as i32;
        let real = proc_starttime(pgid).unwrap();
        assert!(group_is_ours(pgid, real), "the recorded start time matches");
        assert!(
            !group_is_ours(pgid, real + 1000),
            "another start time: a different process"
        );
        assert!(
            group_is_ours(pgid, 0),
            "unknown start time: the old behaviour"
        );
        // the real kill path leaves it alone when the start time differs
        let proc_wrong = !group_is_ours(pgid, real + 1000);
        assert!(proc_wrong && group_alive(pgid), "it is still running");
        child.kill().unwrap();
        child.wait().unwrap();
    }
}
