//! Everything the pages need to know about this PC. Gathering it changes nothing.
//!
//! SPDX-License-Identifier: GPL-3.0-only

mod distro;
pub mod packages;
mod parts;
mod programs;
pub(crate) mod registry;
mod system;

use crate::host::Host;
use crate::shell::Rights;
use lco_parts::parts::RECORDER;
use semver::Version;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub use distro::Distro;
pub use parts::Parts;
pub use programs::{Addon, Pads, Programs, Steam};
pub(crate) use programs::{game_running, processes};
pub use system::{Lock, Sudo, System, Tool, Updates};

/// What is on the PC. Keys are only "there or not": their values are never read into here.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub home: PathBuf,
    pub system: System,
    /// Installed packages and their versions.
    pub installed: BTreeMap<String, String>,
    /// Programs Foyer uses that nothing installed provides, by their names on Arch.
    pub unmet: Vec<String>,
    /// Foyer's own parts.
    pub parts: Parts,
    /// The mounted AppImage and its file; both `None` when the wizard is from a package.
    pub image: Option<PathBuf>,
    pub appimage: Option<PathBuf>,
    /// The games in the Lutris of the system, which is not Foyer's own; `None`: there is none, or it cannot be read.
    pub their_games: Option<usize>,
    pub steam: Steam,
    pub addon: Addon,
    pub pads: Pads,
    pub programs: Programs,
    /// A game runs: nothing that closes Steam or restarts the controller service is offered.
    pub game_running: bool,
    pub foyer_running: bool,
    /// A copy of this AppImage, or a newer one, sits in ~/Applications.
    pub kept: bool,
    /// Foyer's settings as the file holds them; `None`: there is no file.
    pub config_text: Option<String>,
    pub autostart: bool,
    /// Foyer ran here before.
    pub had_foyer: bool,
}

/// Did Foyer run here before? It leaves these files. (`lco_parts::store::had_foyer` asks the same for Foyer itself.)
pub fn had_foyer(host: &dyn Host) -> bool {
    let data = crate::settings::Paths::of(host).data.join("lutris-console");
    let left = ["app.lock", "state.db"];
    left.iter().any(|f| host.exists(&data.join(f)))
}

/// Where `AppRun --install` keeps the AppImage, below the home folder.
pub const KEPT: &str = "Applications/Foyer.AppImage";

/// What Foyer itself runs or links to, and its file does not bring.
pub const USES: [&str; 17] = [
    "alsa-lib",
    "bubblewrap",
    "fontconfig",
    "freetype2",
    "libgcc",
    "libstdc++",
    "glibc",
    "libglvnd",
    "libpipewire",
    "libpulse",
    "libxkbcommon",
    "pipewire",
    "systemd",
    "vulkan-icd-loader",
    "wayland",
    "wireplumber",
    "xdg-utils",
];

/// `pacman -T` names what is not there, and knows that another package may provide it.
fn unmet(host: &dyn Host, installed: &BTreeMap<String, String>) -> Vec<String> {
    let mut args = vec!["-T"];
    args.extend(USES);
    match host.run("pacman", &args, Duration::from_secs(8)) {
        Some((0 | 127, out)) => out
            .lines()
            .map(str::trim)
            .filter(|l| args.contains(l))
            .map(str::to_owned)
            .collect(),
        _ => args[1..]
            .iter()
            .filter(|p| !installed.contains_key(**p))
            .map(|p| (*p).to_owned())
            .collect(),
    }
}

/// The same where no list of packages can be asked: by what can be started.
fn not_found(host: &dyn Host) -> Vec<String> {
    let of = [("bwrap", "bubblewrap"), ("wpctl", "wireplumber")];
    let missing = of
        .iter()
        .filter(|(program, _)| host.which(program).is_none());
    missing.map(|(_, package)| (*package).to_owned()).collect()
}

/// Is Foyer kept on this PC already, as this very file or as a newer one? An update changes the copy, not the download
/// it was made from.
fn kept(host: &dyn Host, this: &Path, copy: &Path) -> bool {
    let ask = |program: &str, args: &[&str], secs| {
        let (code, said) = host.run(program, args, Duration::from_secs(secs))?;
        newer(&said, env!("CARGO_PKG_VERSION")).filter(|_| code == 0)
    };
    let asked = || {
        let copy = copy.to_str()?;
        // where nothing can be mounted an AppImage has to unpack itself to say it
        let unpacks = ["APPIMAGE_EXTRACT_AND_RUN=1", copy, "--version"];
        ask(copy, &["--version"], 10).or_else(|| ask("env", &unpacks, 60))
    };
    host.same(this, copy) || (host.exists(copy) && asked().unwrap_or(false))
}

/// Is the Foyer that gave this answer to `--version` newer than `ours`? `None`: it is no answer.
fn newer(said: &str, ours: &str) -> Option<bool> {
    let there = Version::parse(said.strip_prefix("lutris-console ")?.trim()).ok()?;
    Some(there.cmp_precedence(&Version::parse(ours).ok()?).is_gt())
}

impl Facts {
    /// Takes up to a few seconds (pacman, Vulkan and D-Bus are asked). Changes nothing.
    pub fn gather(host: &dyn Host) -> Facts {
        let installed = packages::installed(host);
        let image = host.image();
        let procs = programs::processes(host);
        let (system, steam, pads, parts) = std::thread::scope(|s| {
            let parts = s.spawn(|| Parts(host.parts()));
            let system = s.spawn(|| system::gather(host, &installed, &procs));
            let steam = s.spawn(|| programs::steam(host, &installed, &procs));
            let pads = s.spawn(|| programs::pads(host, &installed, &procs));
            (
                system.join().unwrap_or_default(),
                steam.join().unwrap_or_default(),
                pads.join().unwrap_or_default(),
                parts.join().unwrap_or_default(),
            )
        });
        let home = host.home();
        let appimage = host.appimage();
        let mut unmet = match system.tool {
            Tool::Pacman => unmet(host, &installed),
            _ => not_found(host),
        };
        // (Plasma's own tool for pictures of the screen)
        if system.kde && host.which("spectacle").is_none() {
            unmet.push("spectacle".into());
        }
        let mut programs = programs::others(host);
        programs.screen_helper = host.screen_helper(parts.program(RECORDER));
        let kept = (appimage.as_deref()).is_some_and(|a| kept(host, a, &home.join(KEPT)));
        let paths = crate::settings::Paths::of(host);
        Facts {
            system,
            unmet,
            their_games: host.their_games(),
            addon: programs::addon(host, &installed),
            programs,
            steam,
            pads,
            parts,
            game_running: programs::game_running(&procs),
            foyer_running: host.locked(&paths.data.join("lutris-console/app.lock")),
            kept,
            config_text: host.read(&paths.config_toml()),
            autostart: host.exists(&paths.autostart()),
            had_foyer: had_foyer(host),
            installed,
            image,
            appimage,
            home,
        }
    }

    pub fn has(&self, package: &str) -> bool {
        self.installed.contains_key(package)
    }

    pub(crate) fn rights(&self) -> Rights<'_> {
        Rights {
            user: &self.system.user,
            tool: self.system.tool,
            in_group: self.system.in_group,
            nano: self.has("nano"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `packaging/appimage/AppRun` has to see it the same way: test-apprun.sh.
    #[test]
    fn which_of_two_versions_is_the_newer_one() {
        let is = |there: &str, ours: &str| newer(&format!("lutris-console {there}\n"), ours);
        for (old, new) in [
            ("0.2.0", "0.3.0"),
            ("0.9.0", "0.10.0"),
            ("0.3.0-rc.1", "0.3.0"),
            ("0.3.0-rc.1", "0.3.0-rc.2"),
            ("0.3.0-rc.2", "0.3.0-rc.10"),
        ] {
            assert_eq!(is(new, old), Some(true), "{new} {old}");
            assert_eq!(is(old, new), Some(false), "{old} {new}");
            assert_eq!(is(new, new), Some(false), "{new}");
        }
        for no in ["", "0.3", "x"] {
            assert_eq!(is(no, "0.2.0"), None, "{no}");
        }
        assert_eq!(newer("Cannot mount AppImage\n", "0.2.0"), None);
    }
}
