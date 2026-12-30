//! The web browser app's helper (phase 2 of the Apps channel's plan, choice C).
//!
//! The browser app is a kiosk Brave Origin like every app, plus a small extension of ours (the
//! "helper", `browser/ext/`) loaded with `--load-extension`. The helper reports the tabs and carries
//! out what the console asks: go to an address, back, forward, reload, tabs, typing, scrolling,
//! zoom. It uses `tabs`, `scripting` and `webNavigation` only, never `chrome.debugger`.
//!
//! The helper reaches the console through Chromium native messaging: Brave starts the native host
//! named [`HOST_NAME`], which is this very program started with the helper's origin as its first
//! argument ([`host_origin`]). In that mode it opens no window: [`relay`] passes each message between
//! Brave (4-byte length + JSON on stdin and stdout) and the console's socket ([`sock_path`], one
//! JSON object per line). The console's side of the socket is [`link`].
//!
//! Brave Origin reads native host manifests from `~/.config/BraveSoftware/Brave-Origin/NativeMessagingHosts/`
//! only: not from the profile nor from the regular Brave's folder, and it ignores `CHROME_CONFIG_HOME`
//! (phase 0, fact 6). So the manifest is written there ([`write_host_manifest`]) before each start of the browser app; it names this
//! program and lets no other extension than the helper start it.
//! SPDX-License-Identifier: GPL-3.0-only

pub mod bar;
pub mod link;

use std::io::{self, BufRead, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The native messaging host's name (what the helper connects to).
pub const HOST_NAME: &str = "org.lutrisconsole.browser";

/// The helper's extension id: the first 128 bits of the SHA-256 of the public key in its manifest,
/// written with the letters a to p. The private key was never kept: the helper is loaded unpacked,
/// so nothing is ever signed with it.
pub const EXT_ID: &str = "agimnlpjfejpajelnjmlbhjenopcbmal";

/// The helper's files, built into the program and written out by [`write_extension`].
pub const EXT_FILES: &[(&str, &str)] = &[
    ("manifest.json", include_str!("browser/ext/manifest.json")),
    ("bg.js", include_str!("browser/ext/bg.js")),
    ("page.js", include_str!("browser/ext/page.js")),
];

/// The longest message sent to the browser: Chromium's own limit for host → browser.
pub const MAX_TO_BROWSER: usize = 1024 * 1024;

/// The longest message taken from the browser (Chromium allows 64 MiB; the helper sends a few KB).
pub const MAX_FROM_BROWSER: usize = 4 * 1024 * 1024;

/// How often the host tries the console's socket again while it is not there.
pub const RETRY: Duration = Duration::from_secs(1);

/// The helper's folder under the apps folder ([`crate::apps::apps_dir`]).
pub fn ext_dir(apps_dir: &Path) -> PathBuf {
    apps_dir.join("helper-ext")
}

/// The helper's version as written into its manifest: the manifest's own "1.0" and two numbers
/// taken from the files, so the helper's "hello" tells which build's helper is running.
pub fn ext_version() -> String {
    version_of(EXT_FILES)
}

fn version_of(files: &[(&str, &str)]) -> String {
    let h = files_hash(files);
    format!("1.0.{}.{}", h >> 16, h & 0xffff)
}

/// The file name the helper's service worker is written under: "bg-" and a number taken from the
/// files. Brave keeps its own copy of the worker script and goes on running it after the files on
/// disk and the manifest's version changed (seen with Brave 1.101, Chromium 159); a script under a
/// new name is loaded at once.
pub fn ext_worker() -> String {
    worker_of(EXT_FILES)
}

fn worker_of(files: &[(&str, &str)]) -> String {
    format!("bg-{:08x}.js", files_hash(files))
}

fn files_hash(files: &[(&str, &str)]) -> u32 {
    // FNV-1a, 32 bits: the same on every build and Rust version
    let mut h: u32 = 0x811c_9dc5;
    for (name, text) in files {
        for b in name.bytes().chain([0]).chain(text.bytes()).chain([0]) {
            h ^= u32::from(b);
            h = h.wrapping_mul(0x0100_0193);
        }
    }
    h
}

/// The helper's files as written out, the manifest last: [`EXT_FILES`] with "bg.js" under the name
/// [`ext_worker`] gives, and the manifest naming that script and carrying [`ext_version`].
pub fn ext_files() -> Vec<(String, String)> {
    let worker = ext_worker();
    let mut out: Vec<(String, String)> = EXT_FILES
        .iter()
        .filter(|(name, _)| *name != "manifest.json")
        .map(|(name, text)| {
            let name = if *name == "bg.js" {
                worker.clone()
            } else {
                (*name).to_string()
            };
            (name, (*text).to_string())
        })
        .collect();
    if let Some((_, manifest)) = EXT_FILES.iter().find(|(name, _)| *name == "manifest.json") {
        out.push(("manifest.json".into(), stamp_manifest(manifest, &worker)));
    }
    out
}

fn stamp_manifest(manifest: &str, worker: &str) -> String {
    match serde_json::from_str::<serde_json::Value>(manifest) {
        Ok(mut v) if v.is_object() => {
            v["version"] = ext_version().into();
            v["background"]["service_worker"] = worker.into();
            serde_json::to_string_pretty(&v).unwrap_or_else(|_| manifest.to_string()) + "\n"
        }
        _ => manifest.to_string(),
    }
}

/// Writes the helper's files ([`ext_files`]) into `dir` (made when missing), then removes worker
/// scripts of other builds ("bg.js", "bg-*.js"). A file is written, through a temporary name and a
/// rename, only when it differs, so Brave sees no change between runs of the same build; the
/// manifest goes last, so it never names a script that is not there yet.
pub fn write_extension(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let worker = ext_worker();
    for (name, text) in ext_files() {
        write_if_changed(&dir.join(name), text.as_bytes())?;
    }
    for entry in std::fs::read_dir(dir)? {
        let name = entry?.file_name();
        let Some(name) = name.to_str() else { continue };
        let old = name == "bg.js" || (name.starts_with("bg-") && name.ends_with(".js"));
        if old && name != worker {
            std::fs::remove_file(dir.join(name))?;
        }
    }
    Ok(())
}

fn write_if_changed(path: &Path, bytes: &[u8]) -> io::Result<bool> {
    if std::fs::read(path).is_ok_and(|old| old == bytes) {
        return Ok(false);
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".lco-tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    Ok(true)
}

/// The native host manifest: this program (`exe`), started by the helper and nothing else.
pub fn host_manifest(exe: &Path) -> serde_json::Value {
    serde_json::json!({
        "name": HOST_NAME,
        "description": "Foyer: lets the console drive its web browser app",
        "path": exe.to_string_lossy(),
        "type": "stdio",
        "allowed_origins": [format!("chrome-extension://{EXT_ID}/")],
    })
}

/// Where Brave looks for native host manifests: `$XDG_CONFIG_HOME` (when absolute) or `~/.config`,
/// then `BraveSoftware/Brave-Origin/NativeMessagingHosts`.
pub fn host_manifest_dir() -> Option<PathBuf> {
    Some(config_home()?.join("BraveSoftware/Brave-Origin/NativeMessagingHosts"))
}

/// Takes away the manifest that was written for the regular Brave, which was the browser until 0.2.2. Only that file of
/// ours, and its folder when nothing else is in it.
pub fn remove_old_host_manifest() {
    if let Some(c) = config_home() {
        remove_old_manifest_in(&c);
    }
}

fn remove_old_manifest_in(config: &Path) {
    let dir = config.join("BraveSoftware/Brave-Browser/NativeMessagingHosts");
    if std::fs::remove_file(dir.join(format!("{HOST_NAME}.json"))).is_ok() {
        // fails, as it should, when it is not empty
        let _ = std::fs::remove_dir(&dir);
    }
}

/// `$XDG_CONFIG_HOME` when it is absolute, else `~/.config`.
pub(crate) fn config_home() -> Option<PathBuf> {
    match std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from) {
        Some(p) if p.is_absolute() => Some(p),
        _ => {
            Some(PathBuf::from(std::env::var_os("HOME").filter(|h| !h.is_empty())?).join(".config"))
        }
    }
}

/// Writes [`host_manifest`] for `exe` into `dir` as `<HOST_NAME>.json` (only when it changed) and
/// gives its path.
pub fn write_host_manifest(dir: &Path, exe: &Path) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("{HOST_NAME}.json"));
    let mut text = serde_json::to_string_pretty(&host_manifest(exe))?;
    text.push('\n');
    write_if_changed(&path, text.as_bytes())?;
    Ok(path)
}

/// The console's socket the host connects to (in [`crate::guide::runtime_dir`]). The host finds it
/// the same way: it runs with the browser's environment, which the console gave it.
pub fn sock_path() -> PathBuf {
    crate::guide::runtime_dir().join("browser.sock")
}

/// When this program was started as the native host: the origin Chromium passes as the first
/// argument (`args` without the program's own name).
pub fn host_origin(args: &[String]) -> Option<&str> {
    args.first()
        .map(String::as_str)
        .filter(|a| a.starts_with("chrome-extension://"))
}

/// The origin is the helper's (Brave also checks the manifest's `allowed_origins`).
pub fn origin_ok(origin: &str) -> bool {
    origin.trim_end_matches('/') == format!("chrome-extension://{EXT_ID}")
}

/// One native messaging frame from `r`: `None` at the end of the stream. A frame longer than `max`,
/// or a stream that ends inside one, is an error.
pub fn read_frame(r: &mut impl Read, max: usize) -> io::Result<Option<Vec<u8>>> {
    let mut len = [0u8; 4];
    let mut got = 0;
    while got < 4 {
        match r.read(&mut len[got..]) {
            Ok(0) if got == 0 => return Ok(None),
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => got += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    let n = u32::from_ne_bytes(len) as usize;
    if n > max {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("a frame of {n} bytes"),
        ));
    }
    let mut buf = vec![0u8; n];
    r.read_exact(&mut buf)?;
    Ok(Some(buf))
}

/// Writes `msg` as one native messaging frame (refused when longer than [`MAX_TO_BROWSER`]).
pub fn write_frame(w: &mut impl Write, msg: &[u8]) -> io::Result<()> {
    if msg.len() > MAX_TO_BROWSER {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("a message of {} bytes", msg.len()),
        ));
    }
    w.write_all(&(msg.len() as u32).to_ne_bytes())?;
    w.write_all(msg)?;
    w.flush()
}

/// A message is passed on only as a JSON object, written again compactly: no line break can hide in
/// it, so one line of the socket is always one message.
pub fn one_line(msg: &[u8]) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(msg).ok()?;
    v.is_object().then(|| v.to_string())
}

/// Reads one line of at most `max` bytes (without its `\n`): `None` at the end of the stream; a
/// longer line is an error.
pub fn read_line(r: &mut impl BufRead, max: usize) -> io::Result<Option<Vec<u8>>> {
    let mut buf = Vec::new();
    let n = r
        .by_ref()
        .take(max as u64 + 1)
        .read_until(b'\n', &mut buf)?;
    if n == 0 {
        return Ok(None);
    }
    if buf.last() == Some(&b'\n') {
        buf.pop();
    } else if buf.len() > max {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "line too long"));
    }
    Ok(Some(buf))
}

/// The host: passes messages between Brave (`input`, `output`) and the console's socket at `sock`
/// until Brave closes `input`. While the console is not there, the browser's messages are dropped
/// (the console asks for a fresh state when it comes) and the socket is tried every `retry`.
pub fn relay<W: Write + Send + 'static>(
    mut input: impl Read,
    output: W,
    sock: &Path,
    retry: Duration,
) -> io::Result<()> {
    let output = Arc::new(Mutex::new(output));
    let to_console: Arc<Mutex<Option<UnixStream>>> = Arc::new(Mutex::new(None));
    let done = Arc::new(AtomicBool::new(false));
    {
        let (output, to_console, done) = (output.clone(), to_console.clone(), done.clone());
        let sock = sock.to_path_buf();
        std::thread::Builder::new()
            .name("lco-host-sock".into())
            .spawn(move || from_console(&sock, retry, &output, &to_console, &done))?;
    }
    let r = (|| {
        while let Some(msg) = read_frame(&mut input, MAX_FROM_BROWSER)? {
            let Some(line) = one_line(&msg) else {
                continue;
            };
            let mut g = to_console.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(s) = g.as_mut()
                && (s.write_all(line.as_bytes()).is_err() || s.write_all(b"\n").is_err())
            {
                let _ = s.shutdown(std::net::Shutdown::Both);
                *g = None;
            }
        }
        Ok(())
    })();
    done.store(true, Ordering::SeqCst);
    if let Some(s) = to_console.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = s.shutdown(std::net::Shutdown::Both);
    }
    r
}

/// The socket side of [`relay`]: connects (again and again), and writes each line the console sends
/// to Brave as a frame.
fn from_console<W: Write>(
    sock: &Path,
    retry: Duration,
    output: &Mutex<W>,
    to_console: &Mutex<Option<UnixStream>>,
    done: &AtomicBool,
) {
    while !done.load(Ordering::SeqCst) {
        let Ok(s) = UnixStream::connect(sock) else {
            std::thread::sleep(retry);
            continue;
        };
        let Ok(w) = s.try_clone() else {
            std::thread::sleep(retry);
            continue;
        };
        *to_console.lock().unwrap_or_else(|e| e.into_inner()) = Some(w);
        if done.load(Ordering::SeqCst) {
            let _ = s.shutdown(std::net::Shutdown::Both);
            return;
        }
        let mut r = io::BufReader::new(s);
        while let Ok(Some(line)) = read_line(&mut r, MAX_TO_BROWSER) {
            let Some(msg) = one_line(&line) else {
                continue;
            };
            let mut out = output.lock().unwrap_or_else(|e| e.into_inner());
            if write_frame(&mut *out, msg.as_bytes()).is_err() {
                // Brave is gone: the main side sees its input end too
                return;
            }
        }
        *to_console.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if !done.load(Ordering::SeqCst) {
            std::thread::sleep(retry);
        }
    }
}

/// The host mode's whole run (no window, no Slint): checks the origin, then relays until Brave closes
/// the pipe. Gives the process's exit code.
pub fn host_main(origin: &str) -> i32 {
    if !origin_ok(origin) {
        eprintln!("lutris-console: not the browser helper: {origin}");
        return 2;
    }
    match relay(io::stdin().lock(), io::stdout(), &sock_path(), RETRY) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("lutris-console: browser host: {e}");
            1
        }
    }
}

#[cfg(test)]
#[path = "browser_tests.rs"]
mod tests;
