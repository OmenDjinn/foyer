//! The work behind the rows of the Share tab: a screenshot, a clip of the last minutes, a manual recording. Blocking
//! (the socket and a rename), so a host runs it on a worker thread. The console and the overlay process both use it,
//! so a row does the same in either. SPDX-License-Identifier: GPL-3.0-only
use super::*;
use std::path::Path;
use std::time::{Duration, Instant};

/// How long the recorder may take to answer a row (a clip is cut and written before it replies).
const WAIT: Duration = Duration::from_secs(20);
/// The wait for a clip of `secs` seconds: 20 s and 0.1 s for each second asked, at most 3 minutes.
pub fn save_wait(secs: u32) -> Duration {
    (WAIT + Duration::from_millis(u64::from(secs) * 100)).min(Duration::from_secs(180))
}
/// How long the one-shot screenshot program may run.
const SHOT_WAIT: Duration = Duration::from_secs(3);
/// After the surface is hidden: about two frames.
const HIDE_WAIT: Duration = Duration::from_millis(60);

/// What a row needs to know.
pub struct Ctx<'a> {
    /// the recorder's socket
    pub socket: &'a Path,
    /// the game's name for the folders
    pub game: &'a str,
    /// the pictures folder (the files go to `Foyer/<game>` in it)
    pub pictures: &'a Path,
    /// the videos folder
    pub videos: &'a Path,
    /// the recorder program; empty when not installed
    pub program: &'a Path,
    /// the output (monitor); "" when not known
    pub output: &'a str,
}

/// Hides and shows the window that is in front of the game while the one-shot screenshot is taken (the overlay's
/// own surface); the console passes none.
pub struct Hooks<'a> {
    /// take the surface off the screen
    pub hide: &'a dyn Fn(),
    /// put it back
    pub show: &'a dyn Fn(),
}

/// What a row did: the notice to show and whether it worked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Done {
    /// the notice
    pub toast: String,
    /// it worked
    pub ok: bool,
    /// the screenshot or the clip it saved
    pub file: Option<PathBuf>,
}

fn ok(t: impl Into<String>) -> Done {
    Done {
        toast: t.into(),
        ok: true,
        file: None,
    }
}
fn saved(t: impl Into<String>, file: PathBuf) -> Done {
    Done {
        file: Some(file),
        ..ok(t)
    }
}
fn bad(t: &str, why: impl std::fmt::Display) -> Done {
    tracing::warn!("share: {t} ({why})");
    Done {
        toast: t.into(),
        ..Done::default()
    }
}

/// The folder of a game inside `Foyer` of `base`, made.
fn game_dir(base: &Path, game: &str) -> std::io::Result<PathBuf> {
    let d = base.join("Foyer").join(sanitize(game));
    std::fs::create_dir_all(&d)?;
    Ok(d)
}

/// Run the row `id` and say what to show.
pub fn run(id: &str, ctx: &Ctx, hooks: Option<&Hooks>) -> Done {
    match id {
        "share.shot" => shot(ctx, hooks),
        "share.record" => record(ctx),
        _ => match save_seconds(id) {
            Some(s) => save(ctx, s),
            None => bad("That does not work here.", format!("row {id}")),
        },
    }
}

fn shot(ctx: &Ctx, hooks: Option<&Hooks>) -> Done {
    if let Err(e) = game_dir(ctx.pictures, ctx.game) {
        return bad(TOAST_SHOT_FAILED, e);
    }
    let png = target_path(ctx.pictures, ctx.game, &stamp_now(), "png");
    // hooks mean the caller already found no running recorder: go straight to the one-shot, never wait on a socket
    // that may be hung
    match hooks {
        Some(_) => {
            if ctx.program.as_os_str().is_empty() || ctx.output.is_empty() {
                return bad(TOAST_SHOT_FAILED, "no recorder and no one-shot program");
            }
        }
        None => {
            return match call(
                ctx.socket,
                "screenshot",
                Some(serde_json::json!(png.to_string_lossy())),
                WAIT,
            ) {
                Ok(_) if png.is_file() => saved(TOAST_SHOT, png),
                Ok(_) => bad(TOAST_SHOT_FAILED, "no file"),
                Err(e) => bad(TOAST_SHOT_FAILED, e),
            };
        }
    }
    let h = hooks.expect("checked above");
    (h.hide)();
    std::thread::sleep(HIDE_WAIT);
    let r = one_shot(ctx.program, ctx.output, &png);
    (h.show)();
    match r {
        Ok(()) if png.is_file() => saved(TOAST_SHOT, png),
        Ok(()) => bad(TOAST_SHOT_FAILED, "no file"),
        Err(e) => bad(TOAST_SHOT_FAILED, e),
    }
}

/// `<gsr> -w <output> -o <png>`, killed after [`SHOT_WAIT`].
fn one_shot(program: &Path, output: &str, png: &Path) -> Result<(), String> {
    let mut c = std::process::Command::new(program)
        .args(["-w", output, "-o"])
        .arg(png)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let start = Instant::now();
    loop {
        match c.try_wait() {
            Ok(Some(s)) if s.success() => return Ok(()),
            Ok(Some(s)) => return Err(format!("exit {s}")),
            Ok(None) if start.elapsed() > SHOT_WAIT => {
                let _ = c.kill();
                let _ = c.wait();
                return Err("timeout".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => return Err(e.to_string()),
        }
    }
}

fn save(ctx: &Ctx, secs: u32) -> Done {
    let held = status(ctx.socket, Duration::from_secs(2))
        .map(|s| s.recorded_seconds)
        .unwrap_or(0.0);
    let path = match call(
        ctx.socket,
        "save-replay",
        Some(serde_json::json!({ "seconds": secs })),
        save_wait(secs),
    ) {
        Ok(p) if !p.is_empty() => PathBuf::from(p),
        Ok(_) => return bad(TOAST_CLIP_FAILED, "no path"),
        Err(e) => return bad(TOAST_CLIP_FAILED, e),
    };
    match put_away(ctx, &path) {
        Ok(clip) => saved(toast_clip(secs, held), clip),
        Err(e) => bad(TOAST_CLIP_FAILED, e),
    }
}

fn record(ctx: &Ctx) -> Done {
    let st = match status(ctx.socket, Duration::from_secs(2)) {
        Ok(s) => s,
        Err(e) => return bad(TOAST_FAILED, e),
    };
    if !st.recording {
        return match call(ctx.socket, "start-replay-recording", None, WAIT) {
            Ok(_) => ok(TOAST_REC_STARTED),
            Err(e) => bad(TOAST_FAILED, e),
        };
    }
    match call(ctx.socket, "stop-replay-recording", None, WAIT) {
        Ok(p) if !p.is_empty() => match put_away(ctx, Path::new(&p)) {
            Ok(clip) => saved(toast_recording(st.recording_seconds), clip),
            Err(e) => bad("The recording could not be saved.", e),
        },
        Ok(_) => bad("The recording could not be saved.", "no path"),
        Err(e) => bad("The recording could not be saved.", e),
    }
}

/// Move what the recorder wrote to `Videos/Foyer/<Game>/<Game> <stamp>.mp4`, and say where it is.
pub fn put_away(ctx: &Ctx, from: &Path) -> Result<PathBuf, String> {
    let to = target_path(ctx.videos, ctx.game, &stamp_now(), "mp4");
    match move_file(from, &to) {
        Ok(()) => Ok(to),
        Err(e) => Err(format!("{}: {e}", to.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;

    /// A recorder that is a thread: answers `status`, writes a file for `save-replay` / `screenshot` / stop, and keeps what it
    /// was asked.
    fn fake(dir: &Path, recording: bool) -> (PathBuf, std::thread::JoinHandle<Vec<String>>) {
        let sock = dir.join("gsr.sock");
        let l = UnixListener::bind(&sock).unwrap();
        let out = dir.join("incoming");
        std::fs::create_dir_all(&out).unwrap();
        let h = std::thread::spawn(move || {
            let mut seen = vec![];
            l.set_nonblocking(false).unwrap();
            while let Ok((s, _)) = l.accept() {
                let mut line = String::new();
                BufReader::new(&s).read_line(&mut line).unwrap();
                let v: serde_json::Value = serde_json::from_str(&line).unwrap();
                let name = v["name"].as_str().unwrap().to_string();
                seen.push(format!(
                    "{name} {}",
                    v.get("data").map_or(String::new(), |d| d.to_string())
                ));
                let data = match name.as_str() {
                    "status" => format!(
                        "{{\"paused\":true,\"recording\":{recording},\"recording_seconds\":75.0,\"recorded_seconds\":42.0,\"replay_seconds\":305.0}}"
                    ),
                    "save-replay" | "stop-replay-recording" => {
                        let f = out.join(format!("{}.mp4", seen.len()));
                        std::fs::write(&f, b"x").unwrap();
                        f.to_string_lossy().into_owned()
                    }
                    "screenshot" => {
                        std::fs::write(v["data"].as_str().unwrap(), b"png").unwrap();
                        String::new()
                    }
                    _ => String::new(),
                };
                let mut s = s;
                let _ = writeln!(
                    s,
                    "{}",
                    serde_json::json!({"id": 1, "result": "ok", "data": data})
                );
                if name == "stop" {
                    break;
                }
            }
            seen
        });
        (sock, h)
    }

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lco-share-act-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn ctx<'a>(sock: &'a Path, pics: &'a Path, vids: &'a Path, prog: &'a Path) -> Ctx<'a> {
        Ctx {
            socket: sock,
            game: "Half: Life/2",
            pictures: pics,
            videos: vids,
            program: prog,
            output: "",
        }
    }

    fn files(d: &Path) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(d)
            .map(|r| r.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        v.sort();
        v
    }

    #[test]
    fn a_screenshot_goes_to_pictures_foyer_game() {
        let d = tmp("shot");
        let (sock, h) = fake(&d, false);
        let (p, v) = (d.join("pics"), d.join("vids"));
        let none = PathBuf::new();
        let done = run("share.shot", &ctx(&sock, &p, &v, &none), None);
        let f = files(&p.join("Foyer").join(sanitize("Half: Life/2")));
        assert_eq!(f.len(), 1, "{f:?}");
        assert_eq!(
            done,
            Done {
                toast: TOAST_SHOT.into(),
                ok: true,
                file: Some(f[0].clone()),
            }
        );
        assert_eq!(f[0].extension().unwrap(), "png");
        assert!(
            f[0].file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(&sanitize("Half: Life/2"))
        );
        let _ = call(&sock, "stop", None, Duration::from_secs(1));
        h.join().unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_clip_is_cut_by_length_and_moved_to_videos() {
        let d = tmp("clip");
        let (sock, h) = fake(&d, false);
        let (p, v) = (d.join("pics"), d.join("vids"));
        let none = PathBuf::new();
        let done = run("share.save.180", &ctx(&sock, &p, &v, &none), None);
        assert!(done.ok, "{done:?}");
        let f = files(&v.join("Foyer").join(sanitize("Half: Life/2")));
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].extension().unwrap(), "mp4");
        assert_eq!(done.file.as_ref(), Some(&f[0]));
        assert!(
            !d.join("incoming").join("2.mp4").exists(),
            "moved, not copied"
        );
        // a second clip in the same second gets a number
        assert!(run("share.save.30", &ctx(&sock, &p, &v, &none), None).ok);
        assert_eq!(
            files(&v.join("Foyer").join(sanitize("Half: Life/2"))).len(),
            2
        );
        let _ = call(&sock, "stop", None, Duration::from_secs(1));
        let seen = h.join().unwrap();
        assert!(
            seen.iter()
                .any(|s| s.starts_with("save-replay") && s.contains("180")),
            "{seen:?}"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_record_row_starts_then_stops_and_saves() {
        let d = tmp("rec");
        let (p, v) = (d.join("pics"), d.join("vids"));
        let none = PathBuf::new();
        let (sock, h) = fake(&d, false);
        let done = run("share.record", &ctx(&sock, &p, &v, &none), None);
        assert_eq!(done.toast, TOAST_REC_STARTED);
        let _ = call(&sock, "stop", None, Duration::from_secs(1));
        let seen = h.join().unwrap();
        assert!(
            seen.iter().any(|s| s.starts_with("start-replay-recording")),
            "{seen:?}"
        );
        let _ = std::fs::remove_file(&sock);

        let (sock, h) = fake(&d, true);
        let done = run("share.record", &ctx(&sock, &p, &v, &none), None);
        assert!(done.ok, "{done:?}");
        assert_eq!(done.toast, toast_recording(75.0));
        assert_eq!(
            files(&v.join("Foyer").join(sanitize("Half: Life/2"))).len(),
            1
        );
        let _ = call(&sock, "stop", None, Duration::from_secs(1));
        h.join().unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn no_recorder_means_words_not_raw_errors() {
        let d = tmp("gone");
        let (p, v) = (d.join("pics"), d.join("vids"));
        let none = PathBuf::new();
        let sock = d.join("nope.sock");
        for id in ["share.save.30", "share.record", "share.shot", "share.bogus"] {
            let done = run(id, &ctx(&sock, &p, &v, &none), None);
            assert!(!done.ok);
            assert!(
                !done.toast.contains("connect") && !done.toast.contains("No such"),
                "{}",
                done.toast
            );
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_fallback_screenshot_hides_runs_the_program_and_shows() {
        let d = tmp("b4");
        let (p, v) = (d.join("pics"), d.join("vids"));
        // a program that writes the picture it is told to (`-w OUT -o PNG`)
        let prog = d.join("fake-gsr");
        std::fs::write(&prog, "#!/bin/sh\nwhile [ $# -gt 0 ]; do if [ \"$1\" = -o ]; then printf png > \"$2\"; fi; shift; done\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&prog, std::fs::Permissions::from_mode(0o755)).unwrap();
        let log = std::cell::RefCell::new(vec![]);
        let (hide, show) = (
            || log.borrow_mut().push("hide"),
            || log.borrow_mut().push("show"),
        );
        let hooks = Hooks {
            hide: &hide,
            show: &show,
        };
        let nope = d.join("nope.sock");
        let mut c = ctx(&nope, &p, &v, &prog);
        c.output = "DP-1";
        let done = run("share.shot", &c, Some(&hooks));
        assert!(done.ok, "{done:?}");
        assert_eq!(*log.borrow(), ["hide", "show"]);
        assert_eq!(
            files(&p.join("Foyer").join(sanitize("Half: Life/2"))).len(),
            1
        );
        // without the output name there is no fallback
        let mut c = ctx(&nope, &p, &v, &prog);
        c.output = "";
        assert!(!run("share.shot", &c, Some(&hooks)).ok);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A recorder that accepts and never answers must not stall the fallback screenshot (the surface is closed).
    #[test]
    fn the_fallback_shot_never_waits_on_a_hung_socket() {
        let d = tmp("hung");
        let sock = d.join("gsr.sock");
        let _l = UnixListener::bind(&sock).unwrap();
        let (p, v) = (d.join("pics"), d.join("vids"));
        let prog = d.join("fake-gsr");
        std::fs::write(&prog, "#!/bin/sh\nwhile [ $# -gt 0 ]; do if [ \"$1\" = -o ]; then printf png > \"$2\"; fi; shift; done\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&prog, std::fs::Permissions::from_mode(0o755)).unwrap();
        let nop = || {};
        let hooks = Hooks {
            hide: &nop,
            show: &nop,
        };
        let mut c = ctx(&sock, &p, &v, &prog);
        c.output = "DP-1";
        let t = Instant::now();
        let done = run("share.shot", &c, Some(&hooks));
        assert!(done.ok, "{done:?}");
        assert!(t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());
        let _ = std::fs::remove_dir_all(&d);
    }
}
