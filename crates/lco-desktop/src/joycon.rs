//! Combining a pair of Joy-Cons into one pad (experimental).
//!
//! What this does and does not do. InputPlumber has no Joy-Con pair device config in the version
//! on this machine, `hid_nintendo` is not loaded and `joycond` is absent, so nothing here has run
//! against real Joy-Cons. The pieces are: a one-time install (`scripts/joycon/install.sh`, run by
//! the user with sudo, never by the app) that links a device config into InputPlumber's
//! `devices.d` folder and writes a marker file beside it; [`state`], which reads those files; and
//! [`restart_inputplumber`], which asks systemd to restart `inputplumber.service` so it reads the
//! drop-in (the toggle in the settings). There is no `sudo` or `pkexec` in the app: the restart
//! goes through the system bus with interactive authorization, and the polkit rule that the
//! install script writes lets the `wheel` group do it without a password. Without the rule the
//! restart asks for one ([`State::restart_ok`] is false, the row says so).

use std::path::{Path, PathBuf};

/// The folder InputPlumber reads local device configs from.
pub const DEVICES_DIR: &str = "/etc/inputplumber/devices.d";
/// The folder of polkit rules.
pub const RULES_DIR: &str = "/etc/polkit-1/rules.d";
/// The drop-in's file name: a symlink to the Joy-Con pair device config.
pub const DROPIN: &str = "61-lco-joycon.yaml";
/// The marker's file name, beside the drop-in: written by `install.sh` with one `key=value` line
/// per fact (`polkit=1` when the restart rule was installed).
pub const MARKER: &str = ".lco-joycon";
/// The polkit rule's file name.
pub const RULE: &str = "50-lco-inputplumber.rules";
/// The unit the restart acts on.
pub const UNIT: &str = "inputplumber.service";

/// Where the files live (the real folders, or a temp folder in a test).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    /// Where the drop-in and its marker sit.
    pub devices: PathBuf,
    /// Where the polkit rule sits.
    pub rules: PathBuf,
}

impl Default for Paths {
    fn default() -> Paths {
        Paths {
            devices: DEVICES_DIR.into(),
            rules: RULES_DIR.into(),
        }
    }
}

/// What is installed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct State {
    /// The drop-in exists and the marker says the install finished. The row is usable.
    pub installed: bool,
    /// The marker says the polkit rule is installed and its file is there: the restart does not
    /// ask for a password.
    pub restart_ok: bool,
}

/// Reads what is installed. Looks at files only.
pub fn state(p: &Paths) -> State {
    let dropin = p.devices.join(DROPIN);
    let linked = std::fs::symlink_metadata(&dropin).is_ok();
    let marker = std::fs::read_to_string(p.devices.join(MARKER)).unwrap_or_default();
    let installed = linked && marker.lines().any(|l| l.trim() == "installed=1");
    let rule = marker.lines().any(|l| l.trim() == "polkit=1") && p.rules.join(RULE).is_file();
    State {
        installed,
        restart_ok: installed && rule,
    }
}

/// [`state`] of the real folders.
pub fn joycon_state() -> State {
    state(&Paths::default())
}

/// Restarts the unit.
pub trait Restarter {
    /// Restart `inputplumber.service`. Blocking, may wait for a password prompt.
    fn restart(&self) -> Result<(), String>;
}

/// Why a restart did not go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// A game is running: the pads would drop in the middle of it.
    GameRunning,
    /// Nothing is installed.
    NotInstalled,
    /// The restart itself failed.
    Failed(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::GameRunning => f.write_str("Not while a game is running"),
            Refusal::NotInstalled => f.write_str("Not installed"),
            Refusal::Failed(e) => write!(f, "InputPlumber did not restart: {e}"),
        }
    }
}

/// Restarts InputPlumber so the drop-in is read (or forgotten), unless a game runs or nothing is
/// installed. The pads drop for a second or two.
pub fn restart_inputplumber(
    p: &Paths,
    game_running: bool,
    r: &dyn Restarter,
) -> Result<(), Refusal> {
    if game_running {
        return Err(Refusal::GameRunning);
    }
    if !state(p).installed {
        return Err(Refusal::NotInstalled);
    }
    r.restart().map_err(Refusal::Failed)
}

#[zbus::proxy(
    interface = "org.freedesktop.systemd1.Manager",
    default_service = "org.freedesktop.systemd1",
    default_path = "/org/freedesktop/systemd1"
)]
trait Systemd {
    #[zbus(allow_interactive_auth)]
    fn restart_unit(&self, name: &str, mode: &str)
    -> zbus::Result<zbus::zvariant::OwnedObjectPath>;
}

/// The real restart: `Manager.RestartUnit("inputplumber.service", "replace")` on the system bus,
/// with interactive authorization. Never constructed in a test.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemdRestarter;

impl Restarter for SystemdRestarter {
    fn restart(&self) -> Result<(), String> {
        crate::bus::block_interactive(crate::bus::INTERACTIVE_TIMEOUT, async {
            let c = zbus::Connection::system()
                .await
                .map_err(|e| e.to_string())?;
            let m = SystemdProxy::new(&c).await.map_err(|e| e.to_string())?;
            m.restart_unit(UNIT, "replace")
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
    }
}

/// The text of the polkit rule `install.sh` writes: members of `wheel` may restart this one unit
/// without a password.
pub fn polkit_rule() -> String {
    format!(
        "// lutris-console: let the wheel group restart {UNIT} (Joy-Con pairing toggle)\n\
polkit.addRule(function(action, subject) {{\n\
    if (action.id == \"org.freedesktop.systemd1.manage-units\" &&\n\
        action.lookup(\"unit\") == \"{UNIT}\" &&\n\
        subject.isInGroup(\"wheel\")) {{\n\
        return polkit.Result.YES;\n\
    }}\n\
}});\n"
    )
}

/// The marker text for an install with (`polkit`) or without the rule.
pub fn marker_text(polkit: bool) -> String {
    format!("installed=1\npolkit={}\n", polkit as u8)
}

/// Whether `path` is a symlink (dangling or not).
pub fn is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct Count(Cell<u32>, bool);
    impl Restarter for Count {
        fn restart(&self) -> Result<(), String> {
            self.0.set(self.0.get() + 1);
            if self.1 { Err("denied".into()) } else { Ok(()) }
        }
    }

    fn dirs() -> (tempfile::TempDir, Paths) {
        let d = tempfile::tempdir().unwrap();
        let p = Paths {
            devices: d.path().join("devices.d"),
            rules: d.path().join("rules.d"),
        };
        std::fs::create_dir_all(&p.devices).unwrap();
        std::fs::create_dir_all(&p.rules).unwrap();
        (d, p)
    }

    fn install(p: &Paths, polkit: bool) {
        // a dangling link: the target does not have to exist for the drop-in to count
        std::os::unix::fs::symlink("/nonexistent/joycon.yaml", p.devices.join(DROPIN)).unwrap();
        std::fs::write(p.devices.join(MARKER), marker_text(polkit)).unwrap();
        if polkit {
            std::fs::write(p.rules.join(RULE), polkit_rule()).unwrap();
        }
    }

    #[test]
    fn nothing_installed() {
        let (_d, p) = dirs();
        assert_eq!(state(&p), State::default());
        let missing = Paths {
            devices: "/nonexistent/a".into(),
            rules: "/nonexistent/b".into(),
        };
        assert_eq!(state(&missing), State::default());
    }

    #[test]
    fn a_link_without_the_marker_is_not_installed() {
        let (_d, p) = dirs();
        std::os::unix::fs::symlink("/x", p.devices.join(DROPIN)).unwrap();
        assert!(!state(&p).installed);
        std::fs::write(p.devices.join(MARKER), "polkit=1\n").unwrap();
        assert!(!state(&p).installed);
    }

    #[test]
    fn installed_with_and_without_the_rule() {
        let (_d, p) = dirs();
        install(&p, false);
        assert_eq!(
            state(&p),
            State {
                installed: true,
                restart_ok: false
            }
        );
        std::fs::write(p.devices.join(MARKER), marker_text(true)).unwrap();
        assert!(
            !state(&p).restart_ok,
            "the marker says so but the rule file is gone"
        );
        std::fs::write(p.rules.join(RULE), polkit_rule()).unwrap();
        assert!(state(&p).restart_ok);
    }

    #[test]
    fn the_restart_is_refused_in_a_game_and_when_not_installed() {
        let (_d, p) = dirs();
        let r = Count(Cell::new(0), false);
        assert_eq!(
            restart_inputplumber(&p, false, &r),
            Err(Refusal::NotInstalled)
        );
        install(&p, true);
        assert_eq!(
            restart_inputplumber(&p, true, &r),
            Err(Refusal::GameRunning)
        );
        assert_eq!(r.0.get(), 0);
        assert_eq!(restart_inputplumber(&p, false, &r), Ok(()));
        assert_eq!(r.0.get(), 1);
        let bad = Count(Cell::new(0), true);
        assert_eq!(
            restart_inputplumber(&p, false, &bad),
            Err(Refusal::Failed("denied".into()))
        );
        assert_eq!(
            Refusal::GameRunning.to_string(),
            "Not while a game is running"
        );
    }

    #[test]
    fn the_rule_names_one_unit_and_the_wheel_group() {
        let r = polkit_rule();
        assert!(r.contains("org.freedesktop.systemd1.manage-units"));
        assert!(r.contains("inputplumber.service"));
        assert!(r.contains("isInGroup(\"wheel\")"));
        assert!(r.contains("polkit.Result.YES"));
        assert!(!is_link(Path::new("/nonexistent")));
    }
}
