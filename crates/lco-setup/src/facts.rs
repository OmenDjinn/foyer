//! Everything the pages need to know about this PC. Gathering it changes nothing.
//!
//! SPDX-License-Identifier: GPL-3.0-only

pub mod bundle;
mod distro;
mod programs;
pub(crate) mod registry;
mod system;

use crate::host::Host;
use crate::shell::Rights;
use semver::Version;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub use distro::Distro;
pub use programs::{Addon, Lutris, Pads, Programs, Scsk, Steam};
pub(crate) use programs::{controllers, game_running, processes};
pub use system::{Gpu, Lock, Sudo, System, Updates};

/// The oldest Lutris that Foyer works with.
pub(crate) const LUTRIS_MIN: &str = "0.5.17";

/// What is on the PC. Keys are only "there or not": their values are never read into here.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub home: PathBuf,
    pub system: System,
    /// Installed packages and their versions.
    pub installed: BTreeMap<String, String>,
    /// Programs Foyer uses that nothing installed provides.
    pub unmet: Vec<String>,
    /// Our packages that came with the wizard.
    pub bundle: BTreeMap<String, bundle::Package>,
    /// The SCSKiller AppImage that came with the wizard.
    pub scskiller_image: Option<PathBuf>,
    /// The mounted AppImage and its file; both `None` when the wizard is from a package.
    pub image: Option<PathBuf>,
    pub appimage: Option<PathBuf>,
    pub lutris: Lutris,
    pub steam: Steam,
    pub addon: Addon,
    pub pads: Pads,
    pub programs: Programs,
    pub scsk: Scsk,
    /// A game runs: nothing that closes Steam or restarts the controller service is offered.
    pub game_running: bool,
    pub foyer_running: bool,
    /// A copy of this AppImage, or a newer one, sits in ~/Applications.
    pub kept: bool,
    /// Foyer's settings as the file holds them; `None`: there is no file.
    pub config_text: Option<String>,
    pub nxe_text: Option<String>,
    pub autostart: bool,
    pub steamgrid_key: bool,
    pub igdb_key: bool,
    /// Outputs with a screen plugged in.
    pub screens: Vec<String>,
}

/// Where `AppRun --install` keeps the AppImage, below the home folder.
pub const KEPT: &str = "Applications/Foyer.AppImage";

/// What Foyer itself runs or links to.
pub const USES: [&str; 23] = [
    "alsa-lib",
    "bubblewrap",
    "ffmpeg",
    "fontconfig",
    "freetype2",
    "libgcc",
    "libstdc++",
    "glibc",
    "hicolor-icon-theme",
    "libglvnd",
    "libpipewire",
    "libpulse",
    "libxkbcommon",
    "mpv",
    "pipewire",
    "python",
    "python-gobject",
    "python-yaml",
    "sdl3",
    "systemd",
    "vulkan-icd-loader",
    "wayland",
    "xdg-utils",
];

/// `pacman -T` names what is not there, and knows that another package may provide it.
fn unmet(host: &dyn Host, installed: &BTreeMap<String, String>) -> Vec<String> {
    let mut args = vec!["-T"];
    args.extend(USES);
    args.push("yt-dlp");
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
        let installed = bundle::installed(host);
        let image = host.image();
        let share = image
            .clone()
            .map_or_else(|| PathBuf::from("/usr"), |i| i.join("usr"))
            .join("share");
        let brought = share.join("foyer-setup");
        let scsk_image = brought.join("SCSKiller-x86_64.AppImage");
        let procs = programs::processes(host);
        let (system, steam, pads) = std::thread::scope(|s| {
            let system = s.spawn(|| system::gather(host, &installed, &procs));
            let steam = s.spawn(|| programs::steam(host, &installed, &procs));
            let pads = s.spawn(|| programs::pads(host, &installed, &procs));
            (
                system.join().unwrap_or_default(),
                steam.join().unwrap_or_default(),
                pads.join().unwrap_or_default(),
            )
        });
        let home = host.home();
        let appimage = host.appimage();
        let unmet = if system.arch {
            unmet(host, &installed)
        } else {
            Vec::new()
        };
        let mut lutris = programs::lutris(host, &installed, &procs);
        if !system.arch {
            // no package database to read it from
            lutris.version = programs::lutris_version(host);
        }
        let mut programs = programs::others(host, &installed);
        // by program, not by package: however it came onto the PC
        let has = |p: &str| host.which(p).is_some();
        programs.yt_dlp = has("yt-dlp") || host.exists(&home.join(".local/bin/yt-dlp"));
        programs.wpctl = has("wpctl");
        programs.spectacle = has("spectacle");
        programs.bwrap = host.exists(Path::new("/usr/bin/bwrap"));
        let kept = (appimage.as_deref()).is_some_and(|a| kept(host, a, &home.join(KEPT)));
        let paths = crate::settings::Paths::of(host);
        Facts {
            system,
            unmet,
            bundle: bundle::packages(host, &brought.join("packages")),
            scsk: programs::scsk(host, Some(&scsk_image)),
            scskiller_image: host.exists(&scsk_image).then_some(scsk_image),
            lutris,
            addon: programs::addon(host, &installed, &share),
            programs,
            steam,
            pads,
            game_running: programs::game_running(&procs),
            foyer_running: host.locked(&paths.data.join("lutris-console/app.lock")),
            kept,
            config_text: host.read(&paths.config_toml()),
            nxe_text: host.read(&paths.nxe_toml()),
            autostart: host.exists(&paths.autostart()),
            steamgrid_key: crate::settings::has_steamgrid_key(host, &paths),
            igdb_key: crate::settings::has_igdb_key(host, &paths),
            screens: system::screens(host),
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
            in_wheel: self.system.in_wheel,
            nano: self.has("nano"),
        }
    }

    /// The installed Lutris is a newer one than ours is built from: it is never replaced by an older one.
    pub fn lutris_newer(&self) -> bool {
        self.newer(&["lutris", "lutris-git"], "foyer-lutris")
    }

    /// A Lutris is there that Foyer works with, ours or not.
    pub fn lutris_works(&self) -> bool {
        ["foyer-lutris", "lutris", "lutris-git"].iter().any(|p| {
            self.installed
                .get(*p)
                .is_some_and(|v| bundle::vercmp(v, LUTRIS_MIN) != std::cmp::Ordering::Less)
        })
    }

    /// The installed InputPlumber and the one ours is made from, where the installed one is newer. Ours is offered all the same: the
    /// distributions are ahead of it most of the time, and no version of theirs has what ours adds.
    pub fn inputplumber_newer(&self) -> Option<(&str, &str)> {
        let upstream = |v: &'_ str| v.rsplit_once('-').map_or(v.len(), |x| x.0.len());
        let have = self.installed.get("inputplumber")?;
        let ours = &self.bundle.get("foyer-inputplumber")?.version;
        self.newer(&["inputplumber"], "foyer-inputplumber")
            .then(|| (&have[..upstream(have)], &ours[..upstream(ours)]))
    }

    fn newer(&self, theirs: &[&str], ours: &str) -> bool {
        let upstream = |v: &str| v.rsplit_once('-').map_or(v, |x| x.0).to_owned();
        !self.ours_current(ours)
            && theirs.iter().any(|name| {
                self.installed.get(*name).is_some_and(|have| {
                    self.bundle.get(ours).is_some_and(|b| {
                        bundle::vercmp(&upstream(have), &upstream(&b.version))
                            == std::cmp::Ordering::Greater
                    })
                })
            })
    }

    /// Is this package of ours installed, at least as new as the one that came with the wizard?
    pub fn ours_current(&self, name: &str) -> bool {
        self.installed.get(name).is_some_and(|have| {
            self.bundle
                .get(name)
                .is_none_or(|b| bundle::vercmp(have, &b.version) != std::cmp::Ordering::Less)
        })
    }

    /// Is this program good as it is? Our package has to be as new as the one that came with the wizard: what is wrong with an older
    /// one is repaired in it, and nothing else brings it. Without our package, one from anywhere else will do if it is there.
    pub fn good(&self, ours: &str, there: bool) -> bool {
        match self.has(ours) {
            true => self.ours_current(ours),
            false => there,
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
