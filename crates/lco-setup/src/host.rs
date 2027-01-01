//! The PC as the wizard sees it, so tests can stand in a made-up one.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{self, Read, Seek, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Everything the wizard reads and writes goes through here.
pub trait Host: Send + Sync {
    fn home(&self) -> PathBuf;
    /// A variable of the user's own session: the AppImage's are never seen here.
    fn env(&self, key: &str) -> Option<String>;
    fn read(&self, path: &Path) -> Option<String>;
    /// The end of a file that only grows, such as a log.
    fn read_end(&self, path: &Path) -> Option<String> {
        self.read(path)
    }
    fn exists(&self, path: &Path) -> bool;
    /// The names in a folder (empty when there is none).
    fn list(&self, dir: &Path) -> Vec<String>;
    fn which(&self, program: &str) -> Option<PathBuf>;
    /// Runs a program that only looks, never one that changes something. Code and output; `None`: it is not there or
    /// took too long.
    fn run(&self, program: &str, args: &[&str], at_most: Duration) -> Option<(i32, String)>;
    fn size(&self, path: &Path) -> Option<u64>;
    /// Are both files there, with the same bytes?
    fn same(&self, a: &Path, b: &Path) -> bool;
    /// Does some process hold a lock on this file? Never takes it.
    fn locked(&self, path: &Path) -> bool;
    /// The permissions of a file that is there, following a link.
    fn mode(&self, path: &Path) -> Option<u32>;
    /// The interfaces the compositor offers; `None`: it could not be asked.
    fn wayland_globals(&self) -> Option<Vec<String>>;
    /// The folder the AppImage is mounted on.
    fn image(&self) -> Option<PathBuf>;
    /// The AppImage file itself.
    fn appimage(&self) -> Option<PathBuf>;
    /// Writes a whole file beside and renames it over, making its folder.
    fn write(&self, path: &Path, bytes: &[u8], mode: u32) -> io::Result<()>;
    /// The same, from another file. Nothing is done when both hold the same bytes.
    fn copy(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// Removes one file of the wizard's own.
    fn remove(&self, path: &Path) -> io::Result<()>;
    /// How many games are in the library of the system's Lutris; `None`: it is not there or cannot be read.
    fn their_games(&self) -> Option<usize>;
    /// May the recorder read the screen? `recorder`: the one that is used.
    fn screen_helper(&self, recorder: Option<&Path>) -> bool;
    /// Each part of Foyer: is it there, is it the right one, and what is there to install (`lco_parts::page`)?
    fn parts(&self) -> std::collections::BTreeMap<&'static str, lco_parts::page::View>;
    /// Seconds since 1970.
    fn now(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }
}

/// The real PC.
pub struct Pc {
    env: HashMap<OsString, OsString>,
    image: Option<PathBuf>,
    appimage: Option<PathBuf>,
}

/// More than any listing the wizard reads.
const MOST: u64 = 1 << 20;

impl Pc {
    /// `env` is what every program started from here gets: the user's own, without the AppImage's additions.
    pub fn new(env: Vec<(OsString, OsString)>) -> Pc {
        let own = |k| {
            std::env::var_os(k)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
        };
        Pc {
            env: env.into_iter().collect(),
            image: own("FOYER_SETUP_IMAGE"),
            appimage: own("FOYER_SETUP_APPIMAGE"),
        }
    }

    fn var(&self, key: &str) -> Option<&OsString> {
        self.env.get(&OsString::from(key)).filter(|v| !v.is_empty())
    }
}

/// The text of a file, [`MOST`] of it at most, starting where `from` says for its length.
fn some_of(path: &Path, from: impl FnOnce(u64) -> u64) -> Option<String> {
    // only plain files and /proc: a pipe or a device would never end
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let mut file = std::fs::File::open(path).ok()?;
    let start = from(meta.len());
    if start > 0 {
        file.seek(io::SeekFrom::Start(start)).ok()?;
    }
    let mut bytes = Vec::new();
    file.take(MOST).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn beside(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".new-{}", std::process::id()));
    path.with_file_name(name)
}

fn put(
    to: &Path,
    mode: u32,
    fill: impl FnOnce(&mut std::fs::File) -> io::Result<()>,
) -> io::Result<()> {
    // a settings file that is a link stays one: the file it points to is replaced
    let to = std::fs::canonicalize(to).unwrap_or_else(|_| to.to_path_buf());
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = beside(&to);
    let done = (|| {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(mode)
            .open(&tmp)?;
        f.set_permissions(std::fs::Permissions::from_mode(mode))?;
        fill(&mut f)?;
        f.flush()?;
        f.sync_all()?;
        std::fs::rename(&tmp, &to)
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

fn same_bytes(a: &Path, b: &Path) -> bool {
    let (Ok(mut a), Ok(mut b)) = (std::fs::File::open(a), std::fs::File::open(b)) else {
        return false;
    };
    let len = |f: &std::fs::File| f.metadata().map(|m| m.len()).ok();
    if len(&a) != len(&b) {
        return false;
    }
    let (mut x, mut y) = (vec![0; 1 << 16], vec![0; 1 << 16]);
    loop {
        let Ok(n) = a.read(&mut x) else { return false };
        if n == 0 {
            return true;
        }
        if b.read_exact(&mut y[..n]).is_err() || x[..n] != y[..n] {
            return false;
        }
    }
}

impl Host for Pc {
    fn home(&self) -> PathBuf {
        self.var("HOME").map_or_else(|| "/".into(), PathBuf::from)
    }

    fn env(&self, key: &str) -> Option<String> {
        self.var(key).map(|v| v.to_string_lossy().into_owned())
    }

    fn read(&self, path: &Path) -> Option<String> {
        some_of(path, |_| 0)
    }

    fn read_end(&self, path: &Path) -> Option<String> {
        some_of(path, |len| len.saturating_sub(MOST))
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn list(&self, dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(|e| Some(e.ok()?.file_name().to_string_lossy().into_owned()))
            .collect();
        names.sort();
        names
    }

    fn which(&self, program: &str) -> Option<PathBuf> {
        std::env::split_paths(self.var("PATH")?)
            .filter(|d| d.is_absolute())
            .map(|d| d.join(program))
            .find(|p| {
                std::fs::metadata(p)
                    .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            })
    }

    fn run(&self, program: &str, args: &[&str], at_most: Duration) -> Option<(i32, String)> {
        let path = if program.starts_with('/') {
            PathBuf::from(program)
        } else {
            self.which(program)?
        };
        let mut child = Command::new(path)
            .args(args)
            .env_clear()
            .envs(&self.env)
            // the answers are read by the wizard, so they have to be in English
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            // its own group, so that what it started can be ended with it and nothing else
            .process_group(0)
            .spawn()
            .ok()?;
        let group = nix::unistd::Pid::from_raw(i32::try_from(child.id()).ok()?);
        let out = child.stdout.take()?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = out.take(MOST).read_to_end(&mut bytes);
            let _ = tx.send(bytes);
        });
        let end = Instant::now() + at_most;
        let bytes = rx.recv_timeout(at_most).ok();
        let code = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status.code(),
                Ok(None) if Instant::now() < end && bytes.is_some() => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                _ => {
                    let _ = nix::sys::signal::killpg(group, nix::sys::signal::Signal::SIGKILL);
                    let _ = child.wait();
                    break None;
                }
            }
        };
        Some((code?, String::from_utf8_lossy(&bytes?).into_owned()))
    }

    fn size(&self, path: &Path) -> Option<u64> {
        std::fs::metadata(path).ok().map(|m| m.len())
    }

    fn same(&self, a: &Path, b: &Path) -> bool {
        same_bytes(a, b)
    }

    fn mode(&self, path: &Path) -> Option<u32> {
        let meta = std::fs::metadata(path).ok()?;
        Some(meta.permissions().mode() & 0o777)
    }

    fn locked(&self, path: &Path) -> bool {
        let Ok(meta) = std::fs::metadata(path) else {
            return false;
        };
        // by inode alone: on btrfs the device in /proc/locks is not the one stat gives
        let inode = format!(":{}", meta.ino());
        std::fs::read_to_string("/proc/locks").is_ok_and(|all| {
            all.lines()
                .filter(|l| l.contains("FLOCK"))
                .any(|l| l.split_whitespace().any(|w| w.ends_with(&inode)))
        })
    }

    fn wayland_globals(&self) -> Option<Vec<String>> {
        if let Some((0, out)) = self.run("wayland-info", &[], Duration::from_secs(4)) {
            let found: Vec<String> = out
                .lines()
                .filter_map(|l| l.strip_prefix("interface: '")?.split('\'').next())
                .map(str::to_owned)
                .collect();
            if !found.is_empty() {
                return Some(found);
            }
        }
        let name = PathBuf::from(self.var("WAYLAND_DISPLAY")?);
        let socket = if name.is_absolute() {
            name
        } else {
            Path::new(self.var("XDG_RUNTIME_DIR")?).join(name)
        };
        let stream = UnixStream::connect(socket).ok()?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(crate::facts::registry::read(stream));
        });
        rx.recv_timeout(Duration::from_secs(4)).ok().flatten()
    }

    fn image(&self) -> Option<PathBuf> {
        self.image.clone()
    }

    fn appimage(&self) -> Option<PathBuf> {
        self.appimage.clone()
    }

    fn write(&self, path: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
        put(path, mode, |f| f.write_all(bytes))
    }

    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        if same_bytes(from, to) {
            return Ok(());
        }
        let mut source = std::fs::File::open(from)?;
        put(to, 0o644, |f| io::copy(&mut source, f).map(drop))?;
        if same_bytes(from, to) {
            Ok(())
        } else {
            Err(io::Error::other("the copy differs from the original"))
        }
    }

    fn their_games(&self) -> Option<usize> {
        use lco_core::paths::LutrisPaths;
        let native = LutrisPaths::of_the_system(&|k| self.var(k).cloned());
        let flatpak = LutrisPaths::of_the_flatpak(&self.home());
        let paths = [native, flatpak]
            .into_iter()
            .find(|p| p.pga_path.is_file())?;
        let library = lco_core::library::Library::load(&paths).ok()?;
        Some(library.games().len())
    }

    fn screen_helper(&self, recorder: Option<&Path>) -> bool {
        const NAME: &str = "gsr-kms-server";
        // in our package, where Foyer puts it, beside the recorder, or anywhere a program is looked for
        lco_parts::fits::helper(Path::new("/")).is_some()
            || recorder.is_some_and(|r| r.with_file_name(NAME).is_file())
            || self.which(NAME).is_some()
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }

    fn parts(&self) -> std::collections::BTreeMap<&'static str, lco_parts::page::View> {
        use lco_parts::page::View;
        use lco_parts::store::{Dirs, Store};
        let Some(dirs) = Dirs::from(|k| self.var(k).cloned()) else {
            return Default::default();
        };
        // the list that Foyer reads, also when somebody tries another one
        let config = crate::settings::Paths::of(self).config_toml();
        let c = lco_core::config::Config::load_read_only(&config).config;
        let from =
            lco_parts::job::From::new(&c.component_from, &c.component_key, c.component_test_list);
        let keys = from.map_or_else(|_| lco_parts::list::KEYS.to_vec(), |f| f.keys);
        let facts = lco_parts::fits::Facts::gather(env!("CARGO_PKG_VERSION"), &dirs.system);
        let store = Store::open(dirs, &keys);
        // side by side: some of them are started for it
        std::thread::scope(|s| {
            let all: Vec<_> = lco_parts::parts::KNOWN
                .iter()
                .map(|k| (k.id, s.spawn(|| View::of(&store, k, &facts))))
                .collect();
            all.into_iter()
                .filter_map(|(id, t)| Some((id, t.join().ok()?)))
                .collect()
        })
    }
}
