//! Reading the index and fetching a package, from the web or from a folder of this PC.
//! SPDX-License-Identifier: GPL-3.0-only

use crate::index::{INDEX_MOST, Index, Package, Unread};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use url::Url;

/// The index of the newest release of the project.
pub const RELEASES: &str =
    "https://github.com/OmenDjinn/foyer/releases/latest/download/latest.json";
/// The name of the index in a folder.
pub const INDEX: &str = "latest.json";
/// So long without a byte ends a try.
const SILENCE: Duration = Duration::from_secs(30);
/// The waits before the next try of a download that was cut; they begin again when bytes came.
const AGAIN: [Duration; 5] = [
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(15),
    Duration::from_secs(30),
    Duration::from_secs(60),
];

/// Where versions come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// the address of an index
    Web(Url),
    /// a folder with an index and its package
    Folder(PathBuf),
}

/// Why nothing was read or fetched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// no answer at all
    Offline,
    /// a server that cannot prove what it is, or that leads to an unsafe address
    Unsafe,
    /// there is no index: nothing was published
    Nothing,
    /// the package is not there any more
    Gone,
    /// the server says no
    Status(u16),
    /// the connection was cut, or nothing came for a while
    Cut,
    /// what came is not an index, or not the package the index names
    Broken(String),
    /// the index has a format this version does not know
    Newer(u32),
    /// a file of this PC
    Disk(String),
    /// so many bytes have to be free
    Room(u64),
    /// the program of this version does not run here
    Unfit(String),
    /// the person stopped it
    Stopped,
    /// it was right, but was not put into use, for this reason
    Unused(String),
}

fn disk(what: &Path) -> impl Fn(std::io::Error) -> Trouble + '_ {
    move |e| Trouble::Disk(format!("{}: {e}", what.display()))
}

/// Does this address lead to this PC itself?
fn is_here(u: &Url) -> bool {
    match u.host() {
        Some(url::Host::Domain(d)) => d == "localhost",
        Some(url::Host::Ipv4(a)) => a.is_loopback(),
        Some(url::Host::Ipv6(a)) => a.is_loopback(),
        None => false,
    }
}

impl Source {
    /// `update_from` of the settings: "" is the project's releases, else an https address of an index or a folder.
    pub fn parse(t: &str) -> Result<Source, String> {
        let t = t.trim();
        let t = if t.is_empty() { RELEASES } else { t };
        if let Some(rest) = t.strip_prefix("~/") {
            let home = std::env::var_os("HOME").ok_or("there is no home folder")?;
            return Ok(Source::Folder(PathBuf::from(home).join(rest)));
        }
        if t.starts_with('/') {
            return Ok(Source::Folder(PathBuf::from(t)));
        }
        let u = Url::parse(t).map_err(|e| format!("update_from: {e}"))?;
        let fine = u.scheme() == "https" || (u.scheme() == "http" && is_here(&u));
        if !fine || !u.username().is_empty() || u.password().is_some() {
            return Err("update_from has to be an https address or a folder.".into());
        }
        Ok(Source::Web(u))
    }

    /// Where the versions come from, for the page.
    pub fn label(&self) -> String {
        match self {
            Source::Web(u) => u.host_str().unwrap_or_default().to_string(),
            Source::Folder(p) => p.display().to_string(),
        }
    }

    /// Where the package of an index lies: on the same server, or in the same folder (then only the file name counts, so
    /// that the index of a release works there too).
    fn package(&self, url: &str) -> Result<Source, String> {
        let foreign = || format!("the index names a package elsewhere: {url}");
        match self {
            Source::Folder(dir) => {
                let name = url.rsplit('/').next().unwrap_or_default();
                let plain = !name.is_empty() && !name.contains('\0') && name != "." && name != "..";
                plain
                    .then(|| Source::Folder(dir.join(name)))
                    .ok_or_else(foreign)
            }
            Source::Web(base) => {
                let u = base.join(url).map_err(|e| format!("{url}: {e}"))?;
                let same = u.scheme() == base.scheme()
                    && u.host() == base.host()
                    && u.port_or_known_default() == base.port_or_known_default()
                    && u.username().is_empty()
                    && u.password().is_none();
                same.then_some(Source::Web(u)).ok_or_else(foreign)
            }
        }
    }
}

/// The network of one look or download. A request says nothing about the user, the PC or the installed version.
pub struct Net {
    silence: Duration,
    again: Vec<Duration>,
}

impl Default for Net {
    fn default() -> Net {
        Net {
            silence: SILENCE,
            again: AGAIN.to_vec(),
        }
    }
}

impl Net {
    /// One that gives up soon: for the tests, also those of other crates.
    #[doc(hidden)]
    pub fn quick() -> Net {
        Net {
            silence: Duration::from_millis(300),
            again: vec![Duration::from_millis(10); 3],
        }
    }

    fn get(
        &self,
        u: &Url,
        whole: Option<Duration>,
        from: u64,
    ) -> Result<ureq::http::Response<ureq::Body>, Trouble> {
        let c = ureq::Agent::config_builder()
            .http_status_as_error(false)
            // a package is packed already, and its length has to be its own
            .accept_encoding("identity")
            .timeout_resolve(Some(SILENCE))
            .timeout_connect(Some(SILENCE))
            .timeout_recv_response(Some(SILENCE))
            .timeout_per_read(Some(self.silence))
            .timeout_global(whole);
        // an address of this PC (tests) may be plain, and leads nowhere else; all others are held to https at every
        // redirect
        let c = if is_here(u) {
            c.proxy(None).max_redirects(0)
        } else {
            c.https_only(true).max_redirects(5)
        };
        let agent: ureq::Agent = c.build().into();
        let mut r = agent.get(u.as_str());
        if from > 0 {
            r = r.header("Range", format!("bytes={from}-"));
        }
        r.call().map_err(trouble)
    }

    /// Read the index. `Nothing`: there is none.
    pub fn index(&self, from: &Source) -> Result<Index, Trouble> {
        let text = self.text(from, INDEX, INDEX_MOST)?;
        Index::parse(&text).map_err(|e| match e {
            Unread::Newer(n) => Trouble::Newer(n),
            Unread::Broken(e) => Trouble::Broken(e),
        })
    }

    /// A small file: the address itself, or `name` in a folder. One byte more than `most` is read, so that the reader can see
    /// that it is too long. `Nothing`: there is none.
    pub fn text(&self, from: &Source, name: &str, most: u64) -> Result<Vec<u8>, Trouble> {
        let mut text = Vec::new();
        match from {
            Source::Folder(dir) => {
                let p = dir.join(name);
                match plain(&p) {
                    Ok(f) => f
                        .take(most + 1)
                        .read_to_end(&mut text)
                        .map_err(disk(&p))?,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                        return Err(Trouble::Nothing);
                    }
                    Err(e) => return Err(disk(&p)(e)),
                };
            }
            Source::Web(u) => {
                let r = self.get(u, Some(Duration::from_secs(60)), 0)?;
                match r.status().as_u16() {
                    200 => {}
                    404 => return Err(Trouble::Nothing),
                    s => return Err(Trouble::Status(s)),
                }
                r.into_body()
                    .into_reader()
                    .take(most + 1)
                    .read_to_end(&mut text)
                    .map_err(|e| trouble(e.into()))?;
            }
        }
        Ok(text)
    }

    /// Fetch the package into `part`, going on where an earlier try stopped, and check it. `tell` gets the bytes that
    /// are there. A package that is not the one of the index is deleted; any other trouble leaves the part for the next
    /// try.
    pub fn package(
        &self,
        index_at: &Source,
        p: &Package,
        part: &Path,
        stop: &AtomicBool,
        tell: &mut dyn FnMut(u64),
    ) -> Result<(), Trouble> {
        let from = index_at.package(&p.url).map_err(Trouble::Broken)?;
        let mut tries = 0;
        loop {
            let before = length(part);
            match self.one_try(&from, p, part, stop, tell) {
                Ok(()) => break,
                Err(e @ (Trouble::Cut | Trouble::Offline)) => {
                    if length(part) > before {
                        tries = 0;
                    }
                    let Some(wait) = self.again.get(tries) else {
                        return Err(e);
                    };
                    tries += 1;
                    let until = Instant::now() + *wait;
                    while Instant::now() < until {
                        if stop.load(Ordering::Relaxed) {
                            return Err(Trouble::Stopped);
                        }
                        std::thread::sleep(Duration::from_millis(100).min(*wait));
                    }
                }
                Err(e) => return Err(e),
            }
        }
        let (sum, size) = crate::sums::of_file(part, Some(stop)).map_err(|e| {
            if stop.load(Ordering::Relaxed) {
                Trouble::Stopped
            } else {
                disk(part)(e)
            }
        })?;
        if size != p.size || sum != p.sha256 {
            let _ = std::fs::remove_file(part);
            return Err(Trouble::Broken(format!(
                "{size} bytes with the checksum {sum} instead of {} with {}",
                p.size, p.sha256
            )));
        }
        Ok(())
    }

    fn one_try(
        &self,
        from: &Source,
        p: &Package,
        part: &Path,
        stop: &AtomicBool,
        tell: &mut dyn FnMut(u64),
    ) -> Result<(), Trouble> {
        let mut out = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(part)
            .map_err(disk(part))?;
        let mut have = length(part);
        if have > p.size {
            have = 0;
        }
        if have == p.size {
            return Ok(());
        }
        let mut read: Box<dyn Read> = match from {
            Source::Folder(f) => {
                let mut f0 = plain(f).map_err(|e| match e.kind() {
                    std::io::ErrorKind::NotFound => Trouble::Gone,
                    _ => disk(f)(e),
                })?;
                f0.seek(SeekFrom::Start(have)).map_err(disk(f))?;
                Box::new(f0)
            }
            Source::Web(u) => {
                let mut r = self.get(u, None, have)?;
                if have > 0 && !goes_on(&r, have, p.size) {
                    // the server sends the whole again, or what is there does not fit: from the start
                    if matches!(r.status().as_u16(), 206 | 416) {
                        r = self.get(u, None, 0)?;
                    }
                    if r.status().as_u16() == 200 {
                        have = 0;
                    }
                }
                match r.status().as_u16() {
                    200 => {}
                    206 if have > 0 => {}
                    404 | 410 => return Err(Trouble::Gone),
                    s => return Err(Trouble::Status(s)),
                }
                Box::new(r.into_body().into_reader())
            }
        };
        out.set_len(have).map_err(disk(part))?;
        out.seek(SeekFrom::Start(have)).map_err(disk(part))?;
        tell(have);
        let mut buf = vec![0u8; 128 * 1024];
        while have < p.size {
            if stop.load(Ordering::Relaxed) {
                return Err(Trouble::Stopped);
            }
            let most = buf.len().min((p.size - have) as usize);
            let n = match read.read(&mut buf[..most]) {
                Ok(0) => return Err(Trouble::Cut),
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    return Err(match from {
                        Source::Folder(f) => disk(f)(e),
                        // whatever it was, it was in the middle
                        Source::Web(_) => Trouble::Cut,
                    });
                }
            };
            out.write_all(&buf[..n]).map_err(disk(part))?;
            have += n as u64;
            tell(have);
        }
        Ok(())
    }
}

/// Open a file that is one: a pipe or a device would never end.
fn plain(p: &Path) -> std::io::Result<File> {
    if !std::fs::metadata(p)?.is_file() {
        return Err(std::io::Error::other("it is not a file"));
    }
    File::open(p)
}

fn length(p: &Path) -> u64 {
    std::fs::metadata(p).map_or(0, |m| m.len())
}

/// Does this answer go on at `have`, with a file of this size?
fn goes_on(r: &ureq::http::Response<ureq::Body>, have: u64, size: u64) -> bool {
    r.status().as_u16() == 206
        && r.headers()
            .get("content-range")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.trim() == format!("bytes {have}-{}/{size}", size - 1))
}

fn trouble(e: ureq::Error) -> Trouble {
    use ureq::Error as E;
    // rustls tells of a certificate that is not good, and of an answer that is no TLS, with this kind
    let untrusted = |e: &std::io::Error| e.kind() == std::io::ErrorKind::InvalidData;
    match e {
        E::Timeout(ureq::Timeout::PerRead | ureq::Timeout::Global) => Trouble::Cut,
        E::Io(e) if !untrusted(&e) => Trouble::Offline,
        E::Timeout(_) | E::HostNotFound | E::ConnectionFailed | E::ConnectProxyFailed(_) => {
            Trouble::Offline
        }
        // the rest: also a redirect to a plain address
        e => {
            tracing::warn!("updates: {e}");
            Trouble::Unsafe
        }
    }
}

#[cfg(test)]
#[path = "fetch_tests.rs"]
mod tests;
