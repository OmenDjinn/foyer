//! lco-desktop: everything lutris-console asks of the desktop session.
//!
//! * [`activate`]: bring our window to the front (KWin scripting over D-Bus, with fallbacks).
//! * [`curtain`]: a black sheet over one screen, above a game in full screen, under which a window can change places.
//! * [`entrance`]: what the screen shows while the console starts again with another look: a curtain in a process of its own.
//! * [`power`]: sleep, restart, shut down, log out (logind and `org.kde.Shutdown`).
//! * [`inputplumber`]: the game controllers InputPlumber manages (player order, on/off, bluetooth power-off) and the choices kept across restarts.
//! * [`layer_shell`]: can this desktop draw the overlay over games (one read of the Wayland registry).
//! * [`lutris`]: is a Lutris window open (the read-only `NameHasOwner` of `net.lutris.Lutris`, D55).
//! * [`music`]: the music player (Spotify) over MPRIS: what plays, its keys, its playlists when it has them.
//! * [`gyro`]: the motion-sensor worker that feeds a pad's gyro to the patched InputPlumber.
//! * [`layout`], [`layout_apply`], [`layout_profile`]: controller layouts (the file, applying them, the InputPlumber profile built from one).
//! * [`pad_page`]: the controller order page (rows and what a press does), shared by the overlay and the console.
//! * [`pad_watch`]: read-only look at a pad's buttons, sticks and triggers (evdev, no grab) and the idle clock.
//! * [`pad_battery`]: the controllers that are really there (read from the kernel), their batteries, and what is worth a notice.
//! * [`pad_actions`]: what a Guide chord does (screenshot, volume, mute, turn the pad off) behind a `Runner`.
//! * [`hot`]: the hot settings of the guide (the PC's volume through `wpctl`, the brightness through Plasma's service, a game's own volume through `pactl`) behind a `Backend` with a fake.
//! * [`joycon`]: experimental Joy-Con pair support (what `scripts/joycon` installed, the InputPlumber restart).
//! * [`steam_hide`]: keep the Steam client's windows out of sight while a Steam game starts and runs.
//! * [`screens`]: is the screen that shows the console off or locked (DPMS, outputs, lock screen; read only).
//!
//! Rules for this crate:
//! * Every side effect sits behind a trait ([`activate::Activator`], [`power::PowerBackend`])
//!   that has a logging fake. [`power::select_backend`] builds the fake whenever test mode is
//!   on (`LCO_TEST_MODE=1`) or the process runs in the hidden sandbox (`LGUI_FIXTURE` set),
//!   and then never opens a D-Bus connection.
//! * Real D-Bus calls are blocking and must run on a worker thread, never on the Slint thread.
//! * Nothing here reads or writes Lutris data or touches KWin/KDE configuration. [`lutris`] only asks the
//!   session bus whether a name has an owner (a read, so it needs no fake). [`music`] talks only to a player on the
//!   session bus, and to none in test mode.
#![warn(missing_docs)]

pub mod activate;
pub(crate) mod atomic;
mod bus;
pub mod curtain;
pub mod entrance;
pub mod evdev_ioctl;
pub mod gyro;
pub mod hot;
pub mod inputplumber;
pub mod joycon;
pub mod layer_shell;
pub mod layout;
pub mod layout_apply;
pub mod layout_profile;
pub mod layout_sets;
pub mod lutris;
pub mod machine;
pub mod music;
pub mod notify;
pub mod pad_actions;
pub mod pad_battery;
pub mod pad_page;
pub mod pad_power;
pub mod pad_watch;
pub mod playing;
pub mod power;
pub mod profile_rows;
pub mod radial_client;
pub mod screens;
pub mod steam_hide;

/// Env var: `1` turns every desktop side effect into a logged no-op (fakes only).
pub const ENV_TEST_MODE: &str = "LCO_TEST_MODE";
/// Env var set by `tests/bench/isolate.sh` inside the hidden sandbox. Its presence also forces fakes
/// for power actions (belt and braces: the sandbox has no system bus anyway).
pub const ENV_SANDBOX_MARKER: &str = "LGUI_FIXTURE";

/// True when desktop side effects must be faked: test mode on, or the sandbox marker present.
pub fn fakes_required_with(get: &dyn Fn(&str) -> Option<String>) -> bool {
    get(ENV_TEST_MODE).is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        || get(ENV_SANDBOX_MARKER).is_some_and(|v| !v.is_empty())
}

/// True when the sandbox marker is set AND the environment really is the fixture: HOME and every
/// XDG_*_HOME that is set start with the marker's value (the rule of `tests/bench/isolate.sh`).
/// A stale `LGUI_FIXTURE` left in a shell, with the real HOME, is not a sandbox: it would hand out
/// the real `state.db` paths (r22-AW-5). Only this answer may unlock real paths; the marker alone
/// still forces fakes.
pub fn sandboxed_with(get: &dyn Fn(&str) -> Option<String>) -> bool {
    sandboxed_with_real_home(get, passwd_home().as_deref())
}

/// The account that runs the app, as the passwd database has it (not `$HOME`, which a sandbox replaces).
pub struct Passwd {
    /// the login name
    pub login: String,
    /// the first part of the full name (the "gecos" field up to its first comma, trimmed)
    pub full_name: String,
    /// the login home; none when the entry has no directory
    pub home: Option<std::path::PathBuf>,
}

/// The passwd entry of the user id that runs the app.
pub fn passwd_entry() -> Option<Passwd> {
    let text = |p: *const libc::c_char| {
        if p.is_null() {
            String::new()
        } else {
            // SAFETY: a string in the buffer below, which is alive; it is copied at once.
            unsafe { std::ffi::CStr::from_ptr(p) }
                .to_string_lossy()
                .into_owned()
        }
    };
    // SAFETY: getpwuid_r with a buffer we own; the strings are copied before the buffer ends.
    unsafe {
        let mut pw: libc::passwd = std::mem::zeroed();
        let mut buf = vec![0 as libc::c_char; 4096];
        loop {
            let mut out: *mut libc::passwd = std::ptr::null_mut();
            let rc = libc::getpwuid_r(
                libc::getuid(),
                &mut pw,
                buf.as_mut_ptr(),
                buf.len(),
                &mut out,
            );
            if rc == libc::ERANGE && buf.len() < 1 << 20 {
                buf.resize(buf.len() * 2, 0);
                continue;
            }
            if rc != 0 || out.is_null() {
                return None;
            }
            break;
        }
        Some(Passwd {
            login: text(pw.pw_name),
            full_name: text(pw.pw_gecos)
                .split(',')
                .next()
                .unwrap_or("")
                .trim()
                .to_string(),
            home: (!pw.pw_dir.is_null()).then(|| std::path::PathBuf::from(text(pw.pw_dir))),
        })
    }
}

/// The login home from the passwd database (not from `$HOME`, which a sandbox replaces).
fn passwd_home() -> Option<std::path::PathBuf> {
    passwd_entry()?.home
}

/// The name of the account that runs the app: the first part of its full name, else its login.
pub fn account_name() -> Option<String> {
    let p = passwd_entry()?;
    [p.full_name, p.login].into_iter().find(|s| !s.is_empty())
}

/// [`sandboxed_with`] with the real home given. The marker must be an absolute path other than `/` and
/// not a parent of the real home; HOME and the XDG folders must sit inside it by path components, so
/// `/a/fx` does not accept `/a/fx2-real` (r2 final).
pub fn sandboxed_with_real_home(
    get: &dyn Fn(&str) -> Option<String>,
    real_home: Option<&std::path::Path>,
) -> bool {
    use std::path::Path;
    let Some(m) = get(ENV_SANDBOX_MARKER).filter(|v| !v.is_empty()) else {
        return false;
    };
    let marker = Path::new(&m);
    let marker_ok = marker.is_absolute()
        && marker.components().count() > 1
        && real_home.is_none_or(|h| !h.starts_with(marker));
    let inside = |v: Option<String>| v.is_some_and(|v| Path::new(&v).starts_with(marker));
    let ok = marker_ok
        && inside(get("HOME"))
        && [
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "XDG_CACHE_HOME",
            "XDG_STATE_HOME",
        ]
        .iter()
        .all(|k| get(k).is_none() || inside(get(k)));
    if !ok {
        tracing::warn!(
            "{ENV_SANDBOX_MARKER} is set but is not a usable folder, or HOME or an XDG folder is outside it: not a sandbox, marker ignored"
        );
    }
    ok
}

/// [`sandboxed_with`] on the real environment.
pub fn sandboxed() -> bool {
    sandboxed_with(&|k| std::env::var(k).ok())
}

/// The real environment as a console sees it: for a trial it says test mode, whatever is set. A unit test builds a
/// whole console with `trial` and no variable set, and must reach the user's bus no more than a hidden run does.
pub fn env_for(trial: bool) -> impl Fn(&str) -> Option<String> {
    move |k| {
        if trial && k == ENV_TEST_MODE {
            return Some("1".into());
        }
        std::env::var(k).ok()
    }
}

/// [`fakes_required_with`] on the real environment.
pub fn fakes_required() -> bool {
    fakes_required_with(&|k| std::env::var(k).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trial_is_test_mode_without_any_variable() {
        assert!(fakes_required_with(&env_for(true)));
        assert_eq!(env_for(false)("PATH"), std::env::var("PATH").ok());
        assert_eq!(env_for(true)("PATH"), std::env::var("PATH").ok());
        assert_eq!(
            env_for(false)(ENV_TEST_MODE),
            std::env::var(ENV_TEST_MODE).ok()
        );
    }

    #[test]
    fn the_passwd_entry_is_the_account_of_this_process() {
        let p = passwd_entry().expect("an entry for the user id of the tests");
        assert!(!p.login.is_empty());
        assert!(p.home.as_deref().is_some_and(|h| h.is_absolute()));
        assert_eq!(passwd_home(), p.home);
        assert!(account_name().is_some_and(|n| !n.is_empty()));
    }

    #[test]
    fn fakes_forced() {
        let none = |_: &str| None;
        assert!(!fakes_required_with(&none));
        assert!(fakes_required_with(
            &|k| (k == ENV_TEST_MODE).then(|| "1".into())
        ));
        assert!(fakes_required_with(
            &|k| (k == ENV_SANDBOX_MARKER).then(|| "/x".into())
        ));
        assert!(!fakes_required_with(
            &|k| (k == ENV_TEST_MODE).then(|| "0".into())
        ));
    }

    #[test]
    fn a_stale_marker_with_the_real_home_is_not_a_sandbox() {
        // r22-AW-5
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| {
                pairs
                    .iter()
                    .find(|(a, _)| *a == k)
                    .map(|(_, v)| v.to_string())
            }
        };
        let good = env(&[
            ("LGUI_FIXTURE", "/fx"),
            ("HOME", "/fx/home"),
            ("XDG_DATA_HOME", "/fx/data"),
        ]);
        assert!(sandboxed_with(&good));
        let stale = env(&[("LGUI_FIXTURE", "/fx"), ("HOME", "/home/u")]);
        assert!(!sandboxed_with(&stale));
        // fakes stay forced by the marker alone
        assert!(fakes_required_with(&|k| stale(k)));
        let one_out = env(&[
            ("LGUI_FIXTURE", "/fx"),
            ("HOME", "/fx/home"),
            ("XDG_STATE_HOME", "/home/u/.local/state"),
        ]);
        assert!(!sandboxed_with(&one_out));
        assert!(!sandboxed_with(&env(&[("HOME", "/fx/home")])));
    }

    #[test]
    fn the_marker_is_matched_by_path_components_and_must_not_cover_the_real_home() {
        // r2 final: a prefix of the string is not a parent folder
        let env = |pairs: Vec<(&'static str, &'static str)>| {
            move |k: &str| {
                pairs
                    .iter()
                    .find(|(a, _)| *a == k)
                    .map(|(_, v)| v.to_string())
            }
        };
        let real = std::path::Path::new("/home/u");
        let side = env(vec![("LGUI_FIXTURE", "/a/fx"), ("HOME", "/a/fx2-real")]);
        assert!(
            !sandboxed_with_real_home(&side, Some(real)),
            "/a/fx2-real is not inside /a/fx"
        );
        let inside = env(vec![("LGUI_FIXTURE", "/a/fx"), ("HOME", "/a/fx/home")]);
        assert!(sandboxed_with_real_home(&inside, Some(real)));
        let parent = env(vec![("LGUI_FIXTURE", "/home"), ("HOME", "/home/u")]);
        assert!(
            !sandboxed_with_real_home(&parent, Some(real)),
            "a marker above the real home"
        );
        let root = env(vec![("LGUI_FIXTURE", "/"), ("HOME", "/fx/home")]);
        assert!(
            !sandboxed_with_real_home(&root, Some(real)),
            "/ is not a fixture"
        );
        let rel = env(vec![("LGUI_FIXTURE", "fx"), ("HOME", "fx/home")]);
        assert!(
            !sandboxed_with_real_home(&rel, Some(real)),
            "a relative marker"
        );
    }
}
