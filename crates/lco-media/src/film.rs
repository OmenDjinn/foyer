//! A short trailer, decoded by ffmpeg, without sound, over and over until it is dropped,
//! or a startup intro played once.
//! SPDX-License-Identifier: GPL-3.0-only
use slint::{Rgb8Pixel, SharedPixelBuffer};
use std::io::{BufReader, Read};
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub struct Film {
    stop: Arc<AtomicBool>,
    child: Child,
}

/// One number of a PPM's head; blanks end it.
fn number(r: &mut impl Read) -> Option<u32> {
    let mut v: Option<u32> = None;
    for b in r.by_ref().bytes() {
        match b.ok()? {
            d @ b'0'..=b'9' => {
                v = Some(
                    v.unwrap_or(0)
                        .checked_mul(10)?
                        .checked_add(u32::from(d - b'0'))?,
                );
            }
            _ if v.is_some() => return v,
            _ => {}
        }
    }
    None
}

/// The next picture of a row of PPMs.
fn frame(r: &mut impl Read) -> Option<SharedPixelBuffer<Rgb8Pixel>> {
    let mut magic = [0; 2];
    r.read_exact(&mut magic).ok()?;
    if &magic != b"P6" {
        return None;
    }
    let (w, h) = (number(r)?, number(r)?);
    if number(r)? != 255 || w == 0 || h == 0 || w > 4096 || h > 4096 {
        return None;
    }
    let mut p = SharedPixelBuffer::<Rgb8Pixel>::new(w, h);
    r.read_exact(p.make_mut_bytes()).ok()?;
    Some(p)
}

/// How long a film is. `None`: ffprobe is not there or cannot say.
pub fn length(file: &Path) -> Option<Duration> {
    let o = lco_base::parts::video("ffprobe")
        .args(["-v", "error", "-protocol_whitelist", "file"])
        .args(["-show_entries", "format=duration", "-of", "csv=p=0"])
        .arg(file)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let secs: f64 = String::from_utf8_lossy(&o.stdout).trim().parse().ok()?;
    (o.status.success() && secs > 0.0)
        .then(|| Duration::try_from_secs_f64(secs).ok())
        .flatten()
}

impl Film {
    /// `shown` is called on another thread. While it has not called what it was given, the next pictures are left out.
    /// `wide`: no picture is wider than that.
    pub fn play(
        file: &Path,
        wide: u32,
        shown: impl FnMut(SharedPixelBuffer<Rgb8Pixel>, Box<dyn FnOnce() + Send>) + Send + 'static,
    ) -> std::io::Result<Film> {
        Film::run(file, wide, None, shown, || {})
    }

    /// So many times over, whole each time; `ended` as with `once`.
    pub fn times(
        file: &Path,
        wide: u32,
        times: u32,
        shown: impl FnMut(SharedPixelBuffer<Rgb8Pixel>, Box<dyn FnOnce() + Send>) + Send + 'static,
        ended: impl FnOnce() + Send + 'static,
    ) -> std::io::Result<Film> {
        Film::run(file, wide, Some(times), shown, ended)
    }

    /// Once through; `ended` is called on the film's thread when the last picture was read,
    /// or when ffmpeg could not go on. It is not called when the film is dropped before.
    pub fn once(
        file: &Path,
        wide: u32,
        shown: impl FnMut(SharedPixelBuffer<Rgb8Pixel>, Box<dyn FnOnce() + Send>) + Send + 'static,
        ended: impl FnOnce() + Send + 'static,
    ) -> std::io::Result<Film> {
        Film::run(file, wide, Some(1), shown, ended)
    }

    /// `times`: `None` = over and over
    fn run(
        file: &Path,
        wide: u32,
        times: Option<u32>,
        mut shown: impl FnMut(SharedPixelBuffer<Rgb8Pixel>, Box<dyn FnOnce() + Send>) + Send + 'static,
        ended: impl FnOnce() + Send + 'static,
    ) -> std::io::Result<Film> {
        let mut c = lco_base::parts::video("ffmpeg");
        c.args(["-nostdin", "-v", "error", "-threads", "2"]);
        match times {
            None => {
                c.args(["-stream_loop", "-1"]);
            }
            Some(n) if n > 1 => {
                c.args(["-stream_loop", &(n - 1).to_string()]);
            }
            Some(_) => {}
        }
        let mut child = c
            .args([
                "-re",
                // only the file itself is read
                "-protocol_whitelist",
                "file",
                "-i",
            ])
            .arg(file)
            .args(["-an", "-sn", "-dn", "-vf"])
            .arg(format!("scale='min({},iw)':-2", wide.clamp(64, 4096)))
            .args(["-c:v", "ppm", "-f", "image2pipe", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let out = child.stdout.take();
        let stop = Arc::new(AtomicBool::new(false));
        let end = stop.clone();
        std::thread::Builder::new()
            .name("nxe-film".into())
            .spawn(move || {
                let Some(out) = out else { return };
                let mut r = BufReader::with_capacity(1 << 20, out);
                let free = Arc::new(AtomicBool::new(true));
                while !end.load(Ordering::Relaxed)
                    && let Some(p) = frame(&mut r)
                {
                    if free.swap(false, Ordering::AcqRel) {
                        let f = free.clone();
                        shown(p, Box::new(move || f.store(true, Ordering::Release)));
                    }
                }
                if !end.load(Ordering::Relaxed) {
                    ended();
                }
            })?;
        Ok(Film { stop, child })
    }
}

impl Drop for Film {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn pictures_come_one_after_the_other() {
        let mut b = b"P6\n2 1\n255\nabcdef".to_vec();
        b.extend(b"P6\n1 2\n255\nuvwxyz");
        let mut r = &b[..];
        let a = frame(&mut r).expect("the first");
        assert_eq!(
            (a.width(), a.height(), a.as_bytes()),
            (2, 1, &b"abcdef"[..])
        );
        let a = frame(&mut r).expect("the second");
        assert_eq!(
            (a.width(), a.height(), a.as_bytes()),
            (1, 2, &b"uvwxyz"[..])
        );
        assert!(frame(&mut r).is_none());
        assert!(frame(&mut &b"P6\n99999 99999\n255\n"[..]).is_none());
        assert!(frame(&mut &b"P6\n2 2\n255\nabc"[..]).is_none());
        assert!(frame(&mut &b"GIF89a"[..]).is_none());
    }

    #[test]
    fn it_plays_and_stops() {
        if Command::new("ffmpeg")
            .arg("-version")
            .stdout(Stdio::null())
            .status()
            .is_err()
        {
            return;
        }
        let f = std::env::temp_dir().join(format!("nxe-film-{}.mp4", std::process::id()));
        let made = Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "color=red:s=64x36:d=0.2:r=20",
            ])
            .arg(&f)
            .status();
        assert!(made.is_ok_and(|s| s.success()));
        let (tx, rx) = std::sync::mpsc::channel();
        let film = Film::play(&f, 1280, move |p, free| {
            let _ = tx.send((p.width(), p.height(), p.as_bytes()[0]));
            free();
        })
        .expect("ffmpeg");
        // more than the file has: it begins again
        for _ in 0..10 {
            let (w, h, red) = rx
                .recv_timeout(std::time::Duration::from_secs(10))
                .expect("a picture");
            assert_eq!((w, h), (64, 36));
            assert!(red > 200);
        }
        drop(film);
        // the thread ends with it
        while rx.recv_timeout(std::time::Duration::from_secs(5)).is_ok() {}
        // once: a few pictures, then the end is told
        let (tx, rx) = std::sync::mpsc::channel();
        let done = tx.clone();
        let film = Film::once(
            &f,
            1280,
            move |_, free| {
                let _ = tx.send(false);
                free();
            },
            move || {
                let _ = done.send(true);
            },
        )
        .expect("ffmpeg");
        let mut seen = 0;
        loop {
            match rx.recv_timeout(std::time::Duration::from_secs(10)) {
                Ok(false) => seen += 1,
                Ok(true) => break,
                Err(e) => panic!("no end: {e}"),
            }
        }
        assert!((1..=4).contains(&seen), "{seen} pictures");
        drop(film);
        // its length, and eight times over: it takes about as long (ffmpeg hands out the first half second at once),
        // and then the end is told
        let long = length(&f).expect("ffprobe");
        assert!((0.15..0.25).contains(&long.as_secs_f64()), "{long:?}");
        assert_eq!(length(Path::new("/nowhere.mp4")), None);
        let (tx, rx) = std::sync::mpsc::channel();
        let began = std::time::Instant::now();
        let film = Film::times(
            &f,
            1280,
            8,
            |_, free| free(),
            move || {
                let _ = tx.send(());
            },
        )
        .expect("ffmpeg");
        rx.recv_timeout(std::time::Duration::from_secs(10))
            .expect("the end");
        assert!(began.elapsed() > long * 4, "{:?}", began.elapsed());
        drop(film);
        let _ = std::fs::remove_file(&f);
    }
}
