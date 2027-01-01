//! The trailers of games: Steam's own stream, at 1080p; for games Steam does not have, the Xbox store's, or from
//! YouTube by yt-dlp. Of each a short piece without sound is kept.
//! SPDX-License-Identifier: GPL-3.0-only
use super::{files, net::Net, tube};
use lco_details::{Film, Set};
use std::io::BufRead;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};

/// no taller one is kept: it is drawn on a screen of 1440 at most, and a larger one is twice the file
const TALLEST: u32 = 1080;
/// where the piece starts, behind the names of those who made it, and how long it is
const START: u32 = 15;
const LONG: u32 = 20;
const LARGEST: u64 = 40 << 20;
/// a file that is smaller has nothing in it
const LEAST: u64 = 50 << 10;
const WAIT: Duration = Duration::from_secs(120);

/// The store it lies in, as the part `details` lists them.
fn store(url: &str) -> Option<Film> {
    Set::current().film(url).cloned()
}

/// A list of the sizes of a trailer: Steam's, or the Xbox store's.
pub fn streamed(url: &str) -> bool {
    let p = url.split('?').next().unwrap_or("");
    !p.contains("..") && p.ends_with(".m3u8") && store(url).is_some_and(|s| !s.tube)
}

/// Which is tried before which: a file that is a trailer already, or Steam's stream, the Xbox store's, then YouTube.
pub fn rank(url: &str) -> u8 {
    store(url).map_or(0, |s| s.rank)
}
/// Is it one of YouTube's?
pub fn of_tube(url: &str) -> bool {
    store(url).is_some_and(|s| s.tube)
}

/// Whether trailers still come from there: what was kept of a game may name a store that is no longer asked.
pub fn asked(url: &str) -> bool {
    of_tube(url) || Net::knows(url)
}

/// The address of something a list of sizes names: beside the list, or in full in the same store.
fn beside(name: &str, of: &str) -> Option<String> {
    let base = of.split('?').next()?.rsplit_once('/')?.0;
    let u = match name.starts_with("https:") {
        true => name.to_string(),
        false => format!("{base}/{name}"),
    };
    let rest = u.strip_prefix(&store(of)?.at)?;
    let ok = name.ends_with(".m3u8")
        && !name.contains("..")
        && rest
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"/._-".contains(&c));
    ok.then_some(u)
}

/// The size of a stream to keep: the tallest one up to TALLEST.
fn size(list: &str, of: &str) -> Option<String> {
    let mut best: Option<(u32, String)> = None;
    let mut lines = list.lines().map(str::trim);
    while let Some(l) = lines.next() {
        let Some(info) = l.strip_prefix("#EXT-X-STREAM-INF:") else {
            continue;
        };
        let h = info
            .split(',')
            .find_map(|k| k.strip_prefix("RESOLUTION="))
            .and_then(|r| r.split_once('x'))
            .and_then(|(_, h)| h.parse::<u32>().ok())
            .unwrap_or(0);
        let Some(name) = lines.next() else { break };
        if h <= TALLEST
            && best.as_ref().is_none_or(|b| h > b.0)
            && let Some(u) = beside(name, of)
        {
            best = Some((h, u));
        }
    }
    best.map(|b| b.1)
}

/// The sound of a stream, which lies apart from its pictures.
fn sound(list: &str, of: &str) -> Option<String> {
    list.lines()
        .filter_map(|l| l.trim().strip_prefix("#EXT-X-MEDIA:"))
        .filter(|l| l.split(',').any(|k| k == "TYPE=AUDIO"))
        .find_map(|l| beside(l.split_once("URI=\"")?.1.split('"').next()?, of))
}

/// The address of the sound of a trailer that is a stream.
pub(super) fn sound_of(net: &Net, url: &str, stop: &AtomicBool) -> Result<String, String> {
    if !streamed(url) {
        return Err("not a stream".into());
    }
    let list = net
        .text(url, &|| stop.load(SeqCst))
        .map_err(|e| format!("{e:?}"))?;
    sound(&list, url).ok_or("no sound of it".into())
}

/// ffmpeg, reading a stream of a store and nothing else.
pub(super) fn stream_command() -> Command {
    let mut c = lco_base::parts::video("ffmpeg");
    c.args(["-nostdin", "-v", "error", "-y"])
        .args(["-tls_verify", "1", "-rw_timeout", "20000000"])
        .args(["-protocol_whitelist", "https,tls,tcp,hls"]);
    c
}

fn stream(d: &Path, net: &Net, url: &str, start: u32, stop: &AtomicBool) -> Result<(), String> {
    let list = net
        .text(url, &|| stop.load(SeqCst))
        .map_err(|e| format!("{e:?}"))?;
    let film = size(&list, url).ok_or("no size of it")?;
    // its pieces are pictures that stand alone already: they are only put together
    let mut c = stream_command();
    c.args(["-ss", &start.to_string(), "-i", &film])
        .args(["-t", &LONG.to_string(), "-map", "0:v:0"])
        .args(["-an", "-sn", "-dn", "-map_metadata", "-1"])
        .args(["-c", "copy", "-movflags", "+faststart", "-f", "mp4"])
        .arg(d.join("a.mp4"));
    run(&mut c, stop)
}

type Heard = Box<dyn Fn(Result<(), String>) + Send + Sync>;
static HEARD: std::sync::OnceLock<Heard> = std::sync::OnceLock::new();

/// Who hears whether our yt-dlp does its work, each time it was asked. On other threads.
pub fn listen(f: impl Fn(Result<(), String>) + Send + Sync + 'static) {
    let _ = HEARD.set(Box::new(f));
}

/// What a run of yt-dlp says of the program itself. `None`: nothing, as with a video that is gone, or no network. A refusal is an
/// answer of YouTube's, so the program works.
fn says(r: &Result<(), String>) -> Option<Result<(), String>> {
    // (a shell that finds no Python, a Python that cannot read it, and no program at all)
    const BROKEN: [&str; 5] = [
        "not found",
        "No such file",
        "Permission denied",
        "Error: ",
        "error while loading shared libraries",
    ];
    match r {
        Ok(()) => Some(Ok(())),
        Err(e) if tube::refusal(e) => Some(Ok(())),
        // (what it says itself of a video begins with this word)
        Err(e) if e.starts_with("ERROR:") => None,
        Err(e) if BROKEN.iter().any(|b| e.contains(b)) => Some(Err(e.clone())),
        Err(_) => None,
    }
}

/// [`run`] for yt-dlp.
pub(super) fn run_tube(c: &mut Command, stop: &AtomicBool) -> Result<(), String> {
    let r = run(c, stop);
    let ours = part().is_some_and(|p| p.as_os_str() == c.get_program());
    if let (true, Some(f), Some(said)) = (ours, HEARD.get(), says(&r)) {
        f(said);
    }
    r
}

fn part() -> Option<PathBuf> {
    lco_base::parts::file("yt-dlp", "bin/yt-dlp")
}

/// yt-dlp, and the folder that has what it needs: the part of Foyer, which has all of it, then the
/// one of the system.
fn tube_tool() -> Option<(PathBuf, Option<PathBuf>)> {
    if let Some(p) = part() {
        return Some((p, None));
    }
    let path = std::env::var_os("PATH")?;
    let home = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/bin"));
    let dirs: Vec<PathBuf> = std::env::split_paths(&path).chain(home).collect();
    let p = dirs.iter().map(|d| d.join("yt-dlp")).find(|p| p.is_file());
    p.map(|p| (p, None))
}

/// Runs to the end, unless told to stop, it takes too long or YouTube refuses: then what it started ends with it.
pub(super) fn run(c: &mut Command, stop: &AtomicBool) -> Result<(), String> {
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .process_group(0);
    // SAFETY: nice only changes this process' priority; it is called between fork and exec and allocates nothing
    unsafe {
        c.pre_exec(|| {
            libc::nice(10);
            Ok(())
        });
    }
    let mut child = c
        .spawn()
        .map_err(|e| format!("{:?}: {e}", c.get_program()))?;
    let err = child.stderr.take();
    let refused = Arc::new(AtomicBool::new(false));
    let no = refused.clone();
    let said = std::thread::spawn(move || {
        let mut s = String::new();
        for l in err.into_iter().flat_map(|e| {
            let r = std::io::BufReader::new(e);
            r.split(b'\n').map_while(Result::ok)
        }) {
            let l = String::from_utf8_lossy(&l);
            if tube::refusal(&l) {
                no.store(true, SeqCst);
            }
            s.push_str(&l);
            s.push('\n');
        }
        s
    });
    let from = Instant::now();
    let end = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Ok(s),
            Err(e) => break Err(e.to_string()),
            Ok(None) if stop.load(SeqCst) => break Err("stopped".into()),
            // the videos after it would be refused too
            Ok(None) if refused.load(SeqCst) => break Err(tube::RESTS.into()),
            Ok(None) if from.elapsed() > WAIT => break Err("it took too long".into()),
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
        }
    };
    let s = match end {
        Ok(s) => s,
        Err(e) => {
            // SAFETY: a signal to the group the child was made the first of; it has not been waited for
            unsafe { libc::kill(-(child.id() as libc::pid_t), libc::SIGKILL) };
            let _ = child.wait();
            return Err(e);
        }
    };
    if s.success() {
        return Ok(());
    }
    let said = said.join().unwrap_or_default();
    let last = said.lines().rfind(|l| !l.trim().is_empty());
    Err(last.unwrap_or("it failed").chars().take(200).collect())
}

/// The folder a piece is made in, with nothing in it.
pub(super) fn bench(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let d = dir.join(name);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
        let _ = std::fs::remove_file(e.path());
    }
    Ok(d)
}

fn made(d: &Path) -> Option<PathBuf> {
    let l = std::fs::read_dir(d).ok()?.flatten().map(|e| e.path());
    l.filter(|p| p.extension().is_some_and(|e| e == "mp4" || e == "webm"))
        .find(|p| std::fs::metadata(p).is_ok_and(|m| (LEAST..=LARGEST).contains(&m.len())))
}

pub(super) fn tube_command() -> Result<Command, String> {
    let (tool, bin) = tube_tool().ok_or("no yt-dlp")?;
    let mut c = Command::new(tool);
    if let Some(b) = bin {
        // what reads the player of YouTube lies beside it
        let old = std::env::var_os("PATH").unwrap_or_default();
        let l = std::iter::once(b).chain(std::env::split_paths(&old));
        c.env("PATH", std::env::join_paths(l).map_err(|e| e.to_string())?);
    }
    // it has ffmpeg cut the piece out
    if let Some(ours) = lco_base::parts::folder("mpv", "bin") {
        c.arg("--ffmpeg-location").arg(ours);
    }
    Ok(c)
}

fn from_tube(d: &Path, url: &str, start: u32, stop: &AtomicBool) -> Result<(), String> {
    let mut c = tube_command()?;
    let told = Set::current();
    c.arg("--ignore-config")
        .args(&told.tube.args)
        .args(&told.tube.film)
        .arg("--download-sections")
        .arg(format!("*{start}-{}", start + LONG))
        .arg("-o")
        .arg(d.join("a.%(ext)s"))
        .args(["--", url]);
    run_tube(&mut c, stop)
}

/// The file of a trailer, made or fetched when it is not there yet and `net` is given. `tools`: other programs may ask for it.
pub fn get(
    dir: &Path,
    net: Option<&Net>,
    tools: bool,
    url: &str,
    stop: &AtomicBool,
) -> Result<PathBuf, String> {
    let tubed = of_tube(url);
    if !(streamed(url) || tubed) || files::have(dir, url).is_some() {
        return files::get(dir, net, "trailer", url);
    }
    let net = net.filter(|_| tools).ok_or("not here")?;
    if tubed && tube::left(dir) > 0 {
        return Err(tube::RESTS.into());
    }
    let d = bench(dir, "trailer-made")?;
    let mut r = Err(String::new());
    // a film may be shorter than that
    for start in [START, 0] {
        r = match tubed {
            true => from_tube(&d, url, start, stop),
            false => stream(&d, net, url, start, stop),
        };
        if made(&d).is_some() || r.is_err() {
            break;
        }
    }
    if tubed {
        match &r {
            Ok(()) => tube::gave(dir),
            Err(e) if tube::refusal(e) => tube::refused(dir),
            Err(_) => {}
        }
    }
    r?;
    let f = made(&d).ok_or("nothing came")?;
    if stop.load(SeqCst) {
        return Err("stopped".into());
    }
    files::take(dir, url, &f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_yt_dlp_that_does_not_start_is_told_apart_from_a_video_that_is_gone() {
        let said = |e: &str| says(&Err(e.into())).map(|r| r.is_ok());
        assert_eq!(says(&Ok(())), Some(Ok(())));
        // YouTube's answer came through it
        let no = "ERROR: [youtube] x: Sign in to confirm you're not a bot.";
        assert!(tube::refusal(no));
        assert_eq!(said(no), Some(true));
        for e in [
            "ERROR: [youtube] x: Video unavailable",
            "ERROR: unable to download webpage: [Errno 2] No such file or directory",
            "it took too long",
            "stopped",
            "it failed",
        ] {
            assert_eq!(said(e), None, "{e}");
        }
        for e in [
            "/x/bin/yt-dlp: 8: exec: python3: not found",
            "python3: can't open file '/x/lib/yt-dlp': [Errno 2] No such file or directory",
            "ModuleNotFoundError: No module named 'yt_dlp'",
        ] {
            assert_eq!(said(e), Some(false), "{e}");
        }
    }

    use lco_details::films::{tube_page, xbox_stream};
    const TUBE: &str = "https://www.youtube.com/watch?v=";
    const STEAM: &str = "https://video.akamai.steamstatic.com/store_trailers/";
    const XBOX: &str = "https://cdn.trailers.xboxservices.com/trailers/";
    const XBOX_OLD: &str = "https://cdn-dynmedia-1.microsoft.com/";
    const XBOX_MOVED: &str =
        "https://cdn.trailers.xboxservices.com/trailers/00000000-0000-0000-0000-000000000000/";

    #[test]
    fn steam_is_asked_before_the_xbox_store_and_youtube_last() {
        let mut l = [
            format!("{TUBE}WShCN-AYHqA"),
            format!("{XBOX}7/a/manifest.m3u8"),
            "https://video.akamai.steamstatic.com/7/m.webm".into(),
        ];
        l.sort_by_key(|u| rank(u));
        assert_eq!(l.each_ref().map(|u| rank(u)), [0, 1, 2]);
        assert!(l.iter().all(|u| asked(u)));
        // kept by an earlier version, which asked there
        assert!(!asked("https://store.playstation.com/en-us/concept/201930"));
    }
    #[test]
    fn of_steam_s_stream_the_tallest_size_up_to_1080_is_kept() {
        let of = format!("{STEAM}7/1/a/hls_264_master.m3u8?t=9");
        assert!(streamed(&of) && rank(&of) == 0);
        assert!(!streamed(&format!("{STEAM}7/1/a/microtrailer.webm")));
        assert!(!streamed("https://example.com/store_trailers/a.m3u8"));
        let list = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=9,RESOLUTION=3840x2160\nhls_264_9_video.m3u8\n\
            #EXT-X-STREAM-INF:BANDWIDTH=5,RESOLUTION=1280x720\nhls_264_1_video.m3u8\n\
            #EXT-X-STREAM-INF:BANDWIDTH=8,CODECS=\"avc1.640029,mp4a.40.2\",RESOLUTION=1920x1080\nhls_264_0_video.m3u8\n";
        assert_eq!(
            size(list, &of),
            Some(format!("{STEAM}7/1/a/hls_264_0_video.m3u8"))
        );
        for bad in ["../x.m3u8", "https://example.com/x.m3u8", "x.mp4", ""] {
            let l = format!("#EXT-X-STREAM-INF:RESOLUTION=1920x1080\n{bad}\n");
            assert_eq!(size(&l, &of), None, "{bad}");
        }
    }
    #[test]
    fn the_xbox_store_s_lists_name_things_beside_them_or_in_full() {
        let new = xbox_stream(&format!("{XBOX}0/xbox/1/manifest.m3u8")).expect("a new one");
        let old = xbox_stream(&format!(
            "{XBOX_OLD}is/content/microsoftassets/4d-AVS.m3u8?packagedStreaming=true"
        ));
        let old = old.expect("an older one, where it went");
        assert_eq!(
            old,
            format!("{XBOX_MOVED}is/content/microsoftassets/4d-AVS.m3u8?packagedStreaming=true")
        );
        assert!(streamed(&old) && rank(&old) == 1 && asked(&old));
        // the smallest comes first there
        let list = "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,URI=\"Audio/0/manifest.m3u8\",GROUP-ID=\"audio\"\n\
            #EXT-X-STREAM-INF:BANDWIDTH=2,RESOLUTION=320x180\nVideo/0/manifest.m3u8\n\
            #EXT-X-STREAM-INF:BANDWIDTH=5,RESOLUTION=1920x1080,AUDIO=\"audio\"\nVideo/5/manifest.m3u8\n";
        let at = |p: &str| Some(format!("{XBOX}0/xbox/1/{p}"));
        assert_eq!(size(list, &new), at("Video/5/manifest.m3u8"));
        assert_eq!(sound(list, &new), at("Audio/0/manifest.m3u8"));
        let full = |u: &str| {
            format!(
                "#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"audio\",NAME=\"[Original]\",URI=\"{u}\"\n\
                 #EXT-X-STREAM-INF:RESOLUTION=1920x1080\n{u}\n"
            )
        };
        let u = format!("{XBOX_MOVED}is/content/microsoftassets/_media_/d06/d0.mp4.m3u8");
        assert_eq!(size(&full(&u), &old), Some(u.clone()));
        assert_eq!(sound(&full(&u), &old), Some(u));
        for bad in [
            "https://example.com/x.m3u8",
            "http://cdn.trailers.xboxservices.com/trailers/x.m3u8",
            // Steam's is no part of it
            "https://video.akamai.steamstatic.com/store_trailers/x.m3u8",
            "https://cdn.trailers.xboxservices.com/trailers/../x.m3u8",
            "x.mp4",
        ] {
            assert_eq!(size(&full(bad), &old), None, "{bad}");
            assert_eq!(sound(&full(bad), &old), None, "{bad}");
        }
        assert_eq!(
            sound("#EXT-X-MEDIA:TYPE=SUBTITLES,URI=\"a.m3u8\"\n", &new),
            None
        );
    }
    #[test]
    fn a_refusal_ends_it_at_once() {
        let go = AtomicBool::new(false);
        let t = Instant::now();
        let mut c = Command::new("sh");
        c.args([
            "-c",
            "echo 'ERROR: Sign in to confirm you’re not a bot.' >&2; sleep 30",
        ]);
        let e = run(&mut c, &go).expect_err("a no");
        assert!(tube::refusal(&e) && t.elapsed() < Duration::from_secs(5));
    }
    #[test]
    fn while_youtube_rests_it_is_not_asked() {
        struct Nobody;
        impl lco_ext::broker::Transport for Nobody {
            fn send(
                &self,
                _: &lco_ext::broker::WireReq,
            ) -> Result<lco_ext::broker::WireResp, String> {
                panic!("nobody is asked")
            }
        }
        let d = std::env::temp_dir().join(format!("lco-rests-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        tube::refused(&d);
        let net = Net::new(Arc::new(Nobody));
        let u = tube_page("WShCN-AYHqA").expect("a page");
        let r = get(&d, Some(&net), true, &u, &AtomicBool::new(false));
        assert_eq!(r, Err(tube::RESTS.into()));
        assert!(!d.join("trailer-made").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn what_takes_too_long_is_ended() {
        let stop = AtomicBool::new(true);
        let t = Instant::now();
        let r = run(Command::new("sh").args(["-c", "sleep 30 & wait"]), &stop);
        assert_eq!(r, Err("stopped".into()));
        assert!(t.elapsed() < Duration::from_secs(5));
        let go = AtomicBool::new(false);
        let r = run(Command::new("sh").args(["-c", "echo no >&2; exit 1"]), &go);
        assert_eq!(r, Err("no".into()));
    }
}
