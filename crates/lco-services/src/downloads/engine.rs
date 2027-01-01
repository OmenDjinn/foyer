//! The download engine: the patched aria2 of the Varia fork (aria2-next since Varia 2026.11; 1.37 works too), installed beside the console
//! (`~/.local/lib/lutris-console/aria2c/aria2c`, or `/usr/lib/lutris-console/...` from a package), a newer one that was
//! fetched on its own (docs/components.md), or any `aria2c` on the PATH. The console starts it with Varia's own flags, on a port of its own and with a secret ([`Key`]); one that
//! Varia runs already is used instead (`dl::PORT`). SPDX-License-Identifier: GPL-3.0-only

use super::rpc::Rpc;
use lco_core::downloads as dl;
use serde_json::Value;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The place the installer puts the engine.
pub const INSTALLED: &str = ".local/lib/lutris-console/aria2c/aria2c";
/// The environment variable that names another one (tests, a build in a folder).
pub const ENV: &str = "LCO_ARIA2C";

fn is_exe(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// What is said when there is none.
pub const NOT_FOUND: &str =
    "Foyer's download engine is not there. Settings › Updates › Downloads installs it.";

/// The engine binary: `$LCO_ARIA2C`, then the version that was fetched on its own when that is the one to use, then the
/// system package's, then the one in the home, then `aria2c` on the PATH.
pub fn find_binary_in(
    env: Option<&str>,
    part: Option<&Path>,
    package: Option<&Path>,
    home: Option<&Path>,
    path_var: Option<&str>,
) -> Option<PathBuf> {
    if let Some(e) = env.filter(|e| !e.is_empty()) {
        let p = PathBuf::from(e);
        return if is_exe(&p) { Some(p) } else { None };
    }
    let installed = [part, package]
        .into_iter()
        .flatten()
        .map(Path::to_path_buf)
        .chain(home.map(|h| h.join(INSTALLED)))
        .find(|p| is_exe(p));
    if installed.is_some() {
        return installed;
    }
    for dir in path_var.unwrap_or("").split(':').filter(|d| !d.is_empty()) {
        let p = Path::new(dir).join("aria2c");
        if is_exe(&p) {
            return Some(p);
        }
    }
    None
}

pub fn find_binary() -> Option<PathBuf> {
    let env = std::env::var(ENV).ok();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let path = std::env::var("PATH").ok();
    let part = lco_base::parts::file("downloads", "bin/aria2c");
    let package = lco_base::installed::lib("aria2c/aria2c");
    find_binary_in(
        env.as_deref(),
        part.as_deref(),
        package.as_deref(),
        home.as_deref(),
        path.as_deref(),
    )
}

/// Where the console's own engine keeps its progress, when it is an aria2-next: beside its key `p`.
pub fn state_beside(p: &Path) -> PathBuf {
    let name = p.file_stem().unwrap_or_default().to_string_lossy();
    p.with_file_name(format!("{name}-state"))
}

/// How the console's own engine is reached: the port it listens on and the secret it wants with every call, both new at
/// each start. Without a secret any page in any browser on the PC could give the engine a download, a plain address is
/// enough for that, and so put a file anywhere in the home. The two lie in a file only the user can read. It is the
/// engine's own configuration file (`--conf-path`): what is on a command line, everyone on the PC can read. A console
/// that comes after a crash finds the engine by it.
#[derive(Clone, PartialEq, Eq)]
pub struct Key {
    port: u16,
    secret: String,
}

impl Key {
    /// A new secret, and a port nobody listens on.
    pub fn fresh() -> std::io::Result<Key> {
        let mut b = [0u8; 24];
        std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
        let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
            .local_addr()?
            .port();
        let secret = b.iter().map(|x| format!("{x:02x}")).collect();
        Ok(Key { port, secret })
    }

    pub fn write(&self, p: &Path) -> std::io::Result<()> {
        use std::os::unix::fs::OpenOptionsExt;
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        // made anew, then put in place: a file that is there keeps the permissions it has
        let new = p.with_extension("conf.new");
        let _ = std::fs::remove_file(&new);
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&new)?;
        writeln!(f, "# Foyer's download engine, written at each start")?;
        writeln!(f, "rpc-listen-port={}", self.port)?;
        writeln!(f, "rpc-secret={}", self.secret)?;
        // (aria2 1.37 has neither and passes them by.) The ending goes with every download too, but by this one the engine
        // looks for the files at its start, and forgets the ones it does not find
        writeln!(f, "state-dir={}", state_beside(p).display())?;
        writeln!(f, "incomplete-suffix={}", super::left::PART)?;
        std::fs::rename(&new, p)
    }

    pub fn read(p: &Path) -> Option<Key> {
        let text = std::fs::read_to_string(p).ok()?;
        let of = |name: &str| {
            text.lines()
                .filter_map(|l| l.split_once('='))
                .find(|(k, _)| *k == name)
                .map(|(_, v)| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        Some(Key {
            port: of("rpc-listen-port")?.parse().ok()?,
            secret: of("rpc-secret")?,
        })
    }

    pub fn rpc(&self) -> Rpc {
        Rpc::new(self.port).with_secret(&self.secret)
    }
}

/// The flags the console starts the engine with: Varia's (`varia/download/aria2_instance.py`) minus
/// `--rpc-allow-origin-all`, plus the file of its [`Key`], the two settings and the folder. No session
/// file: the console keeps its own records and gives the engine what a run left unfinished (`again`); a session would
/// start them a second time behind the records' back. No `--continue`: it takes any smaller file of the same name for
/// the beginning of this one.
pub fn args(key: &Path, dir: &Path, simultaneous: u32, kbps: u32) -> Vec<String> {
    let mut a: Vec<String> = [
        "--enable-rpc",
        "--rpc-listen-all=false",
        "--follow-torrent=false",
        "--allow-overwrite=false",
        "--auto-file-renaming=true",
        "--min-split-size=1M",
        "--http-accept-gzip=true",
        "--disk-cache=64M",
        "--bt-enable-lpd=true",
        "--bt-hash-check-seed=true",
        "--enable-peer-exchange=true",
        "--enable-dht=true",
        "--enable-dht6=true",
        "--peer-agent=Transmission/3.00",
        "--peer-id-prefix=-TR3000-",
        "--split=16",
        "--max-connection-per-server=16",
        "--bt-max-peers=250",
        "--bt-request-peer-speed-limit=5M",
        "--bt-tracker-connect-timeout=10",
        "--bt-tracker-interval=30",
        "--bt-save-metadata=true",
        "--file-allocation=none",
        "--content-disposition-default-utf8=true",
        "--quiet=true",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    a.push(format!("--conf-path={}", key.display()));
    a.push(format!(
        "--max-concurrent-downloads={}",
        dl::simultaneous(simultaneous)
    ));
    a.push(format!(
        "--max-overall-download-limit={}",
        dl::aria2_limit(kbps)
    ));
    a.push(format!("--dir={}", dir.display()));
    a
}

/// Start the engine. The folder is made first; the child's pipes go nowhere. The engine is in a session of its own
/// (`setsid`) and gets no death signal: one that still has downloads when the console closes is left running
/// (`stop_if_idle`). The next console finds it by its [`Key`], as it does after a crash, and stops it once it is idle.
pub fn spawn(
    bin: &Path,
    key: &Path,
    dir: &Path,
    simultaneous: u32,
    kbps: u32,
) -> std::io::Result<Child> {
    std::fs::create_dir_all(dir)?;
    let mut cmd = Command::new(bin);
    cmd.args(args(key, dir, simultaneous, kbps))
        // its messages are read (`dl::`), and the system's own may be a translated one
        .env("LC_ALL", "C.UTF-8")
        .env_remove("LANGUAGE")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: only setsid(2), which is safe between fork and exec.
    unsafe {
        use std::os::unix::process::CommandExt;
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    cmd.spawn()
}

/// The version of the aria2 that answers, if one does.
pub fn version(rpc: &Rpc) -> Option<String> {
    rpc.call("aria2.getVersion", vec![])
        .ok()
        .map(|v| version_of(&v))
}

pub fn version_of(v: &Value) -> String {
    v.get("version")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// What the pages call it: "aria2 1.37.0", "aria2-next 3.1.5".
pub fn name(version: &str) -> String {
    let next = super::left::keeps_state(version);
    format!("aria2{} {version}", if next { "-next" } else { "" })
}

/// What one quick `getVersion` says of the engine on the port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Probe {
    /// it answered, with its version
    Answered(String),
    /// something listens but did not answer in time (aria2 is one thread: a hash check or a disk flush holds it)
    Busy,
    /// one that wants another secret: somebody else's
    Closed,
    /// nothing listens
    Gone,
}

/// A quick look at the engine: 600 ms, and only a refused connection counts as gone.
pub fn probe(rpc: &Rpc) -> Probe {
    probe_for(rpc, Duration::from_millis(600))
}

/// The same with more time: aria2 answers whoever has not its secret a second late.
pub fn probe_for(rpc: &Rpc, limit: Duration) -> Probe {
    match rpc
        .clone()
        .with_timeout(limit)
        .call("aria2.getVersion", vec![])
    {
        Ok(v) => Probe::Answered(version_of(&v)),
        Err(super::rpc::RpcError::Connect(_)) => Probe::Gone,
        Err(super::rpc::RpcError::Aria2 { .. }) => Probe::Closed,
        Err(_) => Probe::Busy,
    }
}

/// Wait for a started engine to answer, up to `limit`.
pub fn wait_ready(rpc: &Rpc, limit: Duration) -> Option<String> {
    let quick = rpc.clone().with_timeout(Duration::from_millis(400));
    let end = Instant::now() + limit;
    loop {
        if let Some(v) = version(&quick) {
            return Some(v);
        }
        if Instant::now() >= end {
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_binary_is_looked_for_in_order() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path().join("home");
        let inst = home.join(INSTALLED);
        std::fs::create_dir_all(inst.parent().unwrap()).unwrap();
        let bindir = d.path().join("bin");
        std::fs::create_dir_all(&bindir).unwrap();
        let exe = |p: &Path| {
            use std::os::unix::fs::PermissionsExt;
            std::fs::write(p, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        let path = bindir.to_string_lossy().to_string();
        assert_eq!(
            find_binary_in(None, None, None, Some(&home), Some(&path)),
            None
        );
        exe(&bindir.join("aria2c"));
        assert_eq!(
            find_binary_in(None, None, None, Some(&home), Some(&path)),
            Some(bindir.join("aria2c"))
        );
        exe(&inst);
        assert_eq!(
            find_binary_in(None, None, None, Some(&home), Some(&path)),
            Some(inst.clone()),
            "the installed one before the PATH"
        );
        let pack = d.path().join("package-aria2c");
        assert_eq!(
            find_binary_in(None, None, Some(&pack), Some(&home), Some(&path)),
            Some(inst.clone()),
            "a package's that is not there is passed over"
        );
        exe(&pack);
        assert_eq!(
            find_binary_in(None, None, Some(&pack), Some(&home), Some(&path)),
            Some(pack.clone()),
            "the package's before the one in the home"
        );
        let part = d.path().join("part-aria2c");
        assert_eq!(
            find_binary_in(None, Some(&part), Some(&pack), Some(&home), Some(&path)),
            Some(pack.clone())
        );
        exe(&part);
        assert_eq!(
            find_binary_in(None, Some(&part), Some(&pack), Some(&home), Some(&path)),
            Some(part.clone()),
            "the version that was fetched on its own before all that came with Foyer"
        );
        let own = d.path().join("own");
        exe(&own);
        assert_eq!(
            find_binary_in(
                Some(own.to_str().unwrap()),
                Some(&part),
                None,
                Some(&home),
                Some(&path)
            ),
            Some(own)
        );
        assert_eq!(
            find_binary_in(
                Some("/nonexistent/aria2c"),
                None,
                None,
                Some(&home),
                Some(&path)
            ),
            None,
            "a named one that is not there is not replaced"
        );
        assert_eq!(find_binary_in(Some(""), None, None, None, None), None);
    }

    #[test]
    fn the_flags_are_varias_minus_the_web_origin() {
        let key = Path::new("/tmp/k/engine.conf");
        let a = args(key, Path::new("/tmp/x"), 3, 5120);
        assert!(a.contains(&"--enable-rpc".to_string()));
        assert!(a.contains(&"--conf-path=/tmp/k/engine.conf".to_string()));
        assert!(a.contains(&"--max-concurrent-downloads=3".to_string()));
        assert!(a.contains(&"--max-overall-download-limit=5120K".to_string()));
        assert!(a.contains(&"--dir=/tmp/x".to_string()));
        assert!(!a.iter().any(|f| f.contains("allow-origin")));
        assert!(
            !a.iter().any(|f| f.contains("rpc-secret")),
            "a command line is everyone's to read"
        );
        assert!(
            !a.iter().any(|f| f.contains("session")),
            "no session file: the records are the console's own"
        );
        let a = args(key, Path::new("/tmp/x"), 0, 0);
        assert!(a.contains(&"--max-concurrent-downloads=1".to_string()));
        assert!(a.contains(&"--max-overall-download-limit=0".to_string()));
    }

    #[test]
    fn the_key_is_new_each_time_and_only_the_users_to_read() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("state/engine.conf");
        assert!(Key::read(&p).is_none());
        let (a, b) = (Key::fresh().unwrap(), Key::fresh().unwrap());
        assert_eq!(a.secret.len(), 48);
        assert_ne!(a.secret, b.secret);
        assert!(a.port >= 1024);
        a.write(&p).unwrap();
        assert!(Key::read(&p) == Some(a));
        // over one that others may read
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        b.write(&p).unwrap();
        assert!(Key::read(&p) == Some(b));
        let mode = std::fs::metadata(&p).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        for broken in [
            "",
            "rpc-secret=x\n",
            "rpc-listen-port=99999\nrpc-secret=x\n",
            "rpc-listen-port=7000\nrpc-secret=\n",
        ] {
            std::fs::write(&p, broken).unwrap();
            assert!(Key::read(&p).is_none(), "{broken:?}");
        }
    }

    #[test]
    fn the_version_is_read_from_the_answer() {
        assert_eq!(
            version_of(&serde_json::json!({"version": "1.37.0"})),
            "1.37.0"
        );
        assert_eq!(name("1.37.0"), "aria2 1.37.0");
        assert_eq!(name("3.1.5"), "aria2-next 3.1.5");
        assert_eq!(version_of(&serde_json::json!({})), "");
    }
}
