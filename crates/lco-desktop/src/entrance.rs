//! The entrance of a look: what the screen shows while the console starts again with another one. The look that was there goes
//! dark, the sign of the new one stands there, and when the new console has drawn itself behind it, it goes.
//!
//! A console that changes its look starts itself again in its own place, and its window goes with it. So the curtain
//! ([`crate::curtain`]) hangs in a second process. The console that ends starts it ([`begin`]) and goes on once the screen is
//! covered; the program that takes its place gets the pipe to it ([`hand_on`], [`take`]) and says when it may go ([`lift`]). The
//! end of that program says the same, whatever ended it, and nothing hangs for longer than [`LIMIT`]. A desktop that cannot do it
//! says so, and the console changes without.

use crate::curtain::{Cloth, Curtain, Picture, Place, Told};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

/// The argument that makes the program this second process ([`main`]).
pub const ARG: &str = "--entrance";
/// How long it hangs before it goes by itself: a slow start, and the files of an update, go into it.
pub const LIMIT: Duration = Duration::from_secs(15);
/// `FILE:PROCESS`, for the program that starts in the place of this one.
const ENV: &str = "LCO_ENTRANCE";
/// What the process says when nothing of the old look is seen any more, and what it is told when it may go.
const COVERED: &str = "covered";
const GO: &str = "go";

/// A picture of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sign {
    /// nothing: the sign of the app
    pub file: Option<PathBuf>,
    /// its height on a screen 1080 high
    pub size: f32,
    /// how much of it comes and goes while it waits, 0 to 1
    #[serde(default)]
    pub breathes: f32,
    /// where it goes in the end; nothing: it goes where it stands
    #[serde(default)]
    pub to: Option<Place>,
}

/// The entrance of one look.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    /// the screen
    pub output: String,
    /// red, green and blue
    pub color: [u8; 3],
    /// from the back to the front
    pub signs: Vec<Sign>,
    /// how long it comes and goes, in milliseconds
    pub comes: u64,
    /// see `comes`
    pub goes: u64,
    /// nothing on it moves
    pub still: bool,
}

impl Scene {
    /// One picture that cannot be read is not there; the rest is.
    fn cloth(&self) -> Cloth {
        let picture = |s: &Sign| {
            let bytes = match &s.file {
                Some(f) => std::fs::read(f).map_err(|e| e.to_string()),
                None => Ok(include_bytes!("../assets/foyer.png").to_vec()),
            };
            match bytes.and_then(|b| Picture::read(&b, s.size)) {
                Ok(mut p) => {
                    p.breathes = s.breathes.clamp(0.0, 1.0);
                    p.to = s.to;
                    Some(p)
                }
                Err(e) => {
                    tracing::warn!("entrance: {:?}: {e}", s.file);
                    None
                }
            }
        };
        Cloth {
            color: self.color,
            pictures: self.signs.iter().filter_map(picture).collect(),
            limit: LIMIT,
            mouse: true,
            still: self.still,
        }
    }
}

/// The second process: one line of the scene comes in, "covered" goes out, and it goes when it is told or nobody is there any more
/// who could. Gives the exit code.
pub fn main() -> i32 {
    let mut orders = BufReader::new(std::io::stdin());
    let mut line = String::new();
    let scene: Scene = match orders
        .read_line(&mut line)
        .map_err(|e| e.to_string())
        .and_then(|_| serde_json::from_str(&line).map_err(|e| e.to_string()))
    {
        Ok(s) => s,
        Err(e) => {
            tracing::error!("entrance: {e}");
            return 2;
        }
    };
    enum Word {
        Go,
        Curtain(Told),
    }
    let (say, hear) = std::sync::mpsc::channel();
    let told = say.clone();
    let hangs = Curtain::lower_with(
        &scene.output,
        Duration::from_millis(scene.comes),
        scene.cloth(),
        move |t| {
            let _ = told.send(Word::Curtain(t));
        },
    );
    let Some(curtain) = hangs else { return 1 };
    let mut curtain = Some(curtain);
    std::thread::spawn(move || {
        // a word, or the end of everybody who could say one
        let _ = orders.read_line(&mut String::new());
        let _ = say.send(Word::Go);
    });
    while let Ok(w) = hear.recv() {
        match w {
            Word::Go => {
                if let Some(c) = curtain.take() {
                    c.lift(Duration::from_millis(scene.goes));
                }
            }
            Word::Curtain(Told::Black) => {
                let mut out = std::io::stdout();
                let _ = writeln!(out, "{COVERED}").and_then(|()| out.flush());
            }
            Word::Curtain(Told::Gone) => return 0,
            Word::Curtain(Told::Cannot) => return 1,
        }
    }
    0
}

/// The end of the pipe that says "go", and the process at the other one.
struct Held {
    pipe: OwnedFd,
    process: i32,
}

impl Held {
    /// It may go. The process is waited for, so that nothing is left of it.
    fn go(self) {
        let gone = move || {
            let Held { pipe, process } = self;
            let _ = std::fs::File::from(pipe).write_all(format!("{GO}\n").as_bytes());
            // SAFETY: waits for a process number; one that is not (or no longer) a child of this one is an error at once
            unsafe { libc::waitpid(process, std::ptr::null_mut(), 0) };
        };
        // (without a thread the pipe closes with the closure, which says the same)
        let _ = std::thread::Builder::new()
            .name("lco-entrance".into())
            .spawn(gone);
    }
}

static HELD: Mutex<Option<Held>> = Mutex::new(None);

fn held() -> MutexGuard<'static, Option<Held>> {
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

/// Cover the screen. `program` is this program; `told` hears once, on another thread, whether nothing of the old look is seen any
/// more (`false`: it cannot be covered). An entrance that is there already goes.
pub fn begin(
    program: &Path,
    scene: &Scene,
    told: impl FnOnce(bool) + Send + 'static,
) -> std::io::Result<()> {
    let mut line = serde_json::to_string(scene)?;
    line.push('\n');
    let mut child = Command::new(program)
        .arg(ARG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let none = || std::io::Error::from(std::io::ErrorKind::BrokenPipe);
    let (Some(mut orders), Some(says)) = (child.stdin.take(), child.stdout.take()) else {
        return Err(none());
    };
    // (far less than a pipe holds)
    orders.write_all(line.as_bytes())?;
    let new = Held {
        pipe: orders.into(),
        process: child.id() as i32,
    };
    if let Some(old) = held().replace(new) {
        old.go();
    }
    std::thread::Builder::new()
        .name("lco-entrance".into())
        .spawn(move || {
            let mut word = String::new();
            let _ = BufReader::new(says.take(64)).read_line(&mut word);
            told(word.trim() == COVERED);
        })?;
    Ok(())
}

/// Is the screen covered by an entrance that this program can take away?
pub fn is_held() -> bool {
    held().is_some()
}

/// Take it away softly, if there is one.
pub fn lift() {
    if let Some(h) = held().take() {
        h.go();
    }
}

/// The one the program before this one left. For the start of `main`, before anything is started that would get the variable.
pub fn take() {
    let v = std::env::var(ENV).ok();
    // SAFETY: single-threaded here; nothing else reads the environment meanwhile
    unsafe { std::env::remove_var(ENV) };
    let numbers = v.as_deref().and_then(|v| v.split_once(':'));
    let Some((Ok(file), Ok(process))) = numbers.map(|(f, p)| (f.parse(), p.parse())) else {
        return;
    };
    if is_pipe(file) {
        keep(file, true);
        // SAFETY: an open pipe that was left open for this program and that nothing here has yet
        let pipe = unsafe { OwnedFd::from_raw_fd(file) };
        *held() = Some(Held { pipe, process });
    }
}

/// `c` starts in the place of this program: it gets the entrance, when there is one.
pub fn hand_on(c: &mut Command) {
    if let Some(h) = held().as_ref() {
        keep(h.pipe.as_raw_fd(), false);
        c.env(ENV, format!("{}:{}", h.pipe.as_raw_fd(), h.process));
    }
}

/// That program did not start: what this one starts does not get the pipe.
pub fn hold_again() {
    if let Some(h) = held().as_ref() {
        keep(h.pipe.as_raw_fd(), true);
    }
}

/// Only for this program (`true`), or also for the one that takes its place.
fn keep(file: RawFd, here: bool) {
    let flag = if here { libc::FD_CLOEXEC } else { 0 };
    // SAFETY: only sets the flag of an open file
    unsafe { libc::fcntl(file, libc::F_SETFD, flag) };
}

/// (A number from outside: none of the first three, and really a pipe.)
fn is_pipe(file: RawFd) -> bool {
    // SAFETY: fstat fills our own struct, and fails for a number that is no open file
    unsafe {
        let mut s: libc::stat = std::mem::zeroed();
        file > 2 && libc::fstat(file, &mut s) == 0 && s.st_mode & libc::S_IFMT == libc::S_IFIFO
    }
}

#[cfg(test)]
#[path = "entrance_tests.rs"]
mod tests;
