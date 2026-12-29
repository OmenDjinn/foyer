//! The updater at the start of the program (`lco_update::start`, docs/updates.md): what was downloaded goes in, a new version
//! that did not start goes out. And the way back from a terminal, `--undo-update`.

use crate::nxe;
use lco_base::installed;
use lco_themes::boot_guard::BootGuard;
use lco_update::Version;
use lco_update::job::version_of;
use lco_update::place::{Image, Kind, Places, same_file};
use lco_update::start::{Go, Me};
use std::os::fd::RawFd;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Set for the program the step starts: nothing is exchanged then, whatever waits, so this never goes round in circles.
const MARK: &str = "LCO_UPDATED";

/// Was this program started by the step of the process before it? Called from `main` before any thread of ours exists; what
/// this process starts does not inherit the mark.
pub fn take_mark() -> bool {
    let there = std::env::var_os(MARK).is_some();
    // SAFETY: single-threaded here; nothing else reads the environment meanwhile
    unsafe { std::env::remove_var(MARK) };
    there
}

/// The step, for the holder of the app lock in a real run, before the config and the themes are read. It returns when the start
/// goes on with this program; when another one is installed after it, that one starts instead.
pub fn step(again: bool, safe: bool, theme: Option<&str>) {
    let Some(p) = Places::from_env() else { return };
    let ours = lco_core::self_exe::path().is_some_and(|e| Kind::of(&e, Some(&p)).updates());
    let Some(version) = Version::parse(env!("CARGO_PKG_VERSION"))
        .ok()
        .filter(|_| ours)
    else {
        return;
    };
    let me = Me {
        version: &version,
        db: lco_state::db::LATEST,
        file: &installed::running(),
        safe,
        again,
    };
    // a fault of the updater must not keep the console from starting
    let step = std::panic::AssertUnwindSafe(|| lco_update::start::start(&p, &me));
    let go = std::panic::catch_unwind(step).unwrap_or_else(|_| {
        tracing::error!("updates: the step at the start failed");
        Go::On
    });
    if go == Go::On {
        return;
    }
    // the starts that were counted are those of the version that went out
    BootGuard::new(&crate::paths::state_dir()).finish_ok();
    tracing::error!("cannot start again: {}", nxe::restart_marked(MARK, theme));
}

/// After the step: the small program Steam starts games through is the one of this version.
pub fn renew_steam_env() {
    let bin = lco_core::self_exe::path();
    if let (Some(p), Some(bin)) = (Places::from_env(), bin.as_deref().and_then(Path::parent)) {
        lco_update::start::renew_steam_env(&p, bin);
    }
}

/// `--undo-update`: put the version of before the last update back. `may`: the app lock is held and this is no test run.
/// Gives the exit code.
pub fn undo(may: bool) -> i32 {
    match undo_at(Places::from_env().filter(|_| may)) {
        Ok(v) => {
            BootGuard::new(&crate::paths::state_dir()).finish_ok();
            println!("Foyer {v} is back.");
            0
        }
        Err(e) => {
            eprintln!("lutris-console --undo-update: {e}");
            1
        }
    }
}

fn undo_at(p: Option<Places>) -> Result<Version, String> {
    let p = p
        .filter(|p| Kind::of(&p.program(), Some(p)).updates())
        .ok_or("there is no installed copy that can be changed")?;
    lco_update::start::undo(&p)
}

/// Start again in the same process, with the same arguments and these variables. When another AppImage lies in the place of
/// this one by now that one starts, but only if it answers: somebody put it there, and it may be half a file or none for this
/// PC. Foyer has to come back in any case. Returns only when it cannot.
pub fn start_again(env: &[(&str, &str)]) -> std::io::Error {
    let answers = |f: &Path| {
        let said = Places::from_env().ok_or_else(|| "no home folder".to_string());
        let said = said.and_then(|p| version_of(f, &p));
        said.inspect_err(|e| tracing::error!("not started: {e}"))
            .is_ok()
    };
    if let Some(c) = instead(answers) {
        tracing::error!("cannot start the other AppImage: {}", hand_over(c, env));
    }
    go_on(env)
}

/// After an exchange of the files: start what is installed now. Returns only when that failed.
pub fn start_installed(env: &[(&str, &str)]) -> std::io::Error {
    match instead(|_| true) {
        Some(c) => hand_over(c, env),
        None => go_on(env),
    }
}

fn instead(answers: impl Fn(&Path) -> bool) -> Option<Command> {
    another(Image::running().as_ref(), &installed::running(), answers)
}

fn go_on(env: &[(&str, &str)]) -> std::io::Error {
    let (image, exe) = (Image::running(), lco_core::self_exe::path());
    match this(image.as_ref(), &installed::running(), exe) {
        Some(c) => exec(c, env),
        None => std::io::ErrorKind::NotFound.into(),
    }
}

/// The runtime of an AppImage takes its mount away once nobody holds what it left open in here.
fn hand_over(c: Command, env: &[(&str, &str)]) -> std::io::Error {
    let held = let_go(&open_files());
    let e = exec(c, env);
    // this one goes on, inside of that mount
    held.iter().for_each(|f| close_on_exec(*f, false));
    e
}

fn exec(mut c: Command, env: &[(&str, &str)]) -> std::io::Error {
    use std::os::unix::process::CommandExt;
    c.args(std::env::args_os().skip(1));
    // what covers the screen meanwhile is taken away by that program
    lco_desktop::entrance::hand_on(&mut c);
    let e = c.envs(env.iter().copied()).exec();
    lco_desktop::entrance::hold_again();
    e
}

/// The AppImage that lies in the place of the one that runs, when it is another one by now and can be started.
fn another(
    image: Option<&Image>,
    running: &Path,
    answers: impl Fn(&Path) -> bool,
) -> Option<Command> {
    let i = image.filter(|i| i.starts() && !same_file(running, &i.file) && answers(&i.file))?;
    let mut c = Command::new(&i.file);
    c.args(i.arguments());
    Some(c)
}

/// This program, also when an update or an install replaced its file while it ran. In an AppImage it is the one inside of it,
/// and it is told where that lies, but not when something else lies there by now: it would take that for its own file.
fn this(image: Option<&Image>, running: &Path, exe: Option<PathBuf>) -> Option<Command> {
    let mut c = Command::new(exe?);
    let own = image.filter(|i| same_file(running, &i.file));
    c.envs(own.map(|i| (installed::IMAGE_ENV, &i.file)));
    Some(c)
}

/// What is open in here except for the first three.
fn open_files() -> Vec<RawFd> {
    std::fs::read_dir("/proc/self/fd")
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok())
        .filter(|f| *f > 2)
        .collect()
}

/// The next program does not get these files. Gives those it would have got.
fn let_go(files: &[RawFd]) -> Vec<RawFd> {
    let mut held = files.to_vec();
    // SAFETY: only reads the flag of a number that may also be no open file
    held.retain(|f| unsafe { libc::fcntl(*f, libc::F_GETFD) } == 0);
    held.iter().for_each(|f| close_on_exec(*f, true));
    held
}

fn close_on_exec(file: RawFd, on: bool) {
    let flag = if on { libc::FD_CLOEXEC } else { 0 };
    // SAFETY: only sets the flag of a number that may also be no open file
    unsafe { libc::fcntl(file, libc::F_SETFD, flag) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::fd::AsRawFd;

    #[test]
    fn the_next_program_gets_no_open_file() {
        let (ours, runtimes) = std::io::pipe().unwrap();
        let (ours, runtimes) = (ours.as_raw_fd(), runtimes.as_raw_fd());
        close_on_exec(runtimes, false);
        let open = open_files();
        assert!(open.contains(&ours) && open.contains(&runtimes));
        assert!(open.iter().all(|f| *f > 2));
        // other tests have files of their own open
        assert_eq!(let_go(&[ours, runtimes]), [runtimes]);
        assert_eq!(let_go(&[ours, runtimes]), [0; 0]);
        close_on_exec(runtimes, false);
        assert_eq!(let_go(&[ours, runtimes]), [runtimes]);
    }

    /// The first bytes of an AppImage.
    const MAGIC: &[u8] = b"\x7fELF\x02\x01\x01\x00AI\x02 and more";

    /// A file from a browser cannot be started; one that was installed can.
    fn put(file: &Path, bytes: &[u8], mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(file, bytes).unwrap();
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    #[test]
    fn in_an_appimage_the_same_program_starts_unless_another_one_lies_there() {
        let d = tempfile::tempdir().unwrap();
        let (file, moved) = (d.path().join("F x.AppImage"), d.path().join("old"));
        put(&file, MAGIC, 0o755);
        let open = std::fs::File::open(&file).unwrap();
        let running = PathBuf::from(format!("/proc/self/fd/{}", open.as_raw_fd()));
        let image = |file: &Path, unpacked| Image {
            file: file.into(),
            unpacked,
        };
        // the program, its arguments, and the variable that names the AppImage
        type Next = (String, Vec<String>, Option<PathBuf>);
        let of = |c: Command| -> Next {
            let text = |t: &std::ffi::OsStr| t.to_str().unwrap().to_string();
            let named = c.get_envs().find(|(k, _)| *k == installed::IMAGE_ENV);
            (
                text(c.get_program()),
                c.get_args().map(text).collect(),
                named.and_then(|(_, v)| v).map(PathBuf::from),
            )
        };
        let go_on = |i: Option<&Image>| of(this(i, &running, Some("/m/lco".into())).unwrap());
        let inner = |named: Option<&Path>| ("/m/lco".to_string(), vec![], named.map(PathBuf::from));
        let other = |i: Option<&Image>| another(i, &running, |_| true).map(of);
        for unpacked in [false, true] {
            let i = image(&file, unpacked);
            assert_eq!(other(Some(&i)), None);
            assert_eq!(go_on(Some(&i)), inner(Some(&file)));
        }
        // no AppImage
        assert_eq!(other(None), None);
        assert_eq!(go_on(None), inner(None));
        assert!(this(None, &running, None).is_none());
        // it was moved: the program goes on from inside of it, and learns the new place
        std::fs::rename(&file, &moved).unwrap();
        assert_eq!(other(Some(&image(&moved, false))), None);
        assert_eq!(go_on(Some(&image(&moved, false))), inner(Some(&moved)));
        // it was deleted, or what lies there by now cannot be started: it goes on, and has no file
        let i = image(&file, false);
        assert_eq!(other(Some(&i)), None);
        assert_eq!(go_on(Some(&i)), inner(None));
        for (bytes, mode) in [(MAGIC, 0o644), (&MAGIC[..9], 0o755), (b"<html>", 0o755)] {
            put(&file, bytes, mode);
            assert_eq!(other(Some(&i)), None, "{bytes:?} {mode:o}");
            assert_eq!(go_on(Some(&i)), inner(None));
        }
        // another one that can; one that somebody put there has to say so
        put(&file, MAGIC, 0o755);
        for (unpacked, args) in [
            (false, &["--foyer"][..]),
            (true, &["--appimage-extract-and-run", "--foyer"]),
        ] {
            let i = image(&file, unpacked);
            assert!(another(Some(&i), &running, |f| f != file).is_none());
            let (program, a, named) = other(Some(&i)).unwrap();
            assert_eq!((Path::new(&program), named), (&*file, None));
            assert_eq!(a, args);
        }
    }

    #[test]
    fn a_terminal_can_take_the_update_of_an_appimage_back() {
        let none = "there is no installed copy that can be changed";
        assert_eq!(undo_at(None), Err(none.into()));
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("F.AppImage");
        let p = Places {
            image: Some(Image {
                file: file.clone(),
                unpacked: false,
            }),
            ..Places::new(d.path(), &d.path().join("data"))
        };
        assert_eq!(undo_at(Some(p.clone())), Err(none.into()));
        put(&file, MAGIC, 0o755);
        // it may: there is only nothing to go back to
        let e = undo_at(Some(p)).unwrap_err();
        assert_eq!(e, "there is no version before this one");
    }

    #[test]
    fn the_mark_is_read_once() {
        // SAFETY: no other test reads this name
        unsafe { std::env::set_var(MARK, "1") };
        assert!(take_mark());
        assert!(!take_mark());
    }
}
