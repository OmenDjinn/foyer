//! Does a version of a part work with this Foyer, the other parts and this PC? What is not known counts as no.
//! SPDX-License-Identifier: GPL-3.0-only

use crate::list::{Blocked, Build, Needs, Release, System};
use crate::parts::{CONTROLLERS, Known, STEAM_ADDON, THEME_API, is_theme};
use crate::vercmp;
use semver::Version;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Why it does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unfit {
    /// it needs this Foyer or a later one
    Foyer(String),
    /// it speaks an interface this Foyer does not know (yet, or any more)
    Api(String),
    /// it needs this version of another part, or a later one
    Part(String, String),
    /// something of the system, in words
    System(String),
    /// it needs something this Foyer does not know
    Unknown(String),
    /// it was called back
    Blocked(String),
}

/// What there is to fit to.
#[derive(Debug, Clone)]
pub struct Facts {
    pub foyer: String,
    pub arch: String,
    pub glibc: String,
    /// the protocol of the recorder's helper; `None`: there is none, or nobody can say
    pub kms: Option<u32>,
    /// the folders the system's libraries lie in
    pub libs: Vec<PathBuf>,
    /// the folders the system's programs lie in
    pub bins: Vec<PathBuf>,
    /// our package of the controller service is there. Without it the rights and rules of the system come with the version
    pub service: bool,
    /// Millennium is there, which reads the add-on for Steam
    pub millennium: bool,
    /// the versions of the parts that are in use
    pub parts: BTreeMap<String, String>,
}

/// The protocol of the helper that our own recorder package brings (up to 6.2.2-4). What a gpu-screen-recorder of the distribution
/// speaks changes with its version (6.2.2: 6, 6.2.4: 7, 6.2.5: 8), and its helper does not say it: then the trial decides.
const KMS: u32 = 6;
/// Where that helper lies, from the top of the system: in our package, and where Foyer puts it without one (`helper.sh`).
const HELPERS: [&str; 2] = [
    "usr/lib/lutris-console/gsr/gsr-kms-server",
    "usr/local/lib/foyer-parts/recorder/bin/gsr-kms-server",
];

/// A helper of ours that has its right.
pub fn helper(system: &Path) -> Option<PathBuf> {
    HELPERS.iter().map(|h| system.join(h)).find(|p| p.is_file())
}

impl Facts {
    /// Of this PC. `system`: where its files are, `/`.
    pub fn gather(foyer: &str, system: &Path) -> Facts {
        // SAFETY: a text that lives as long as the program
        let glibc = unsafe { std::ffi::CStr::from_ptr(libc::gnu_get_libc_version()) };
        Facts {
            foyer: foyer.into(),
            arch: std::env::consts::ARCH.into(),
            glibc: glibc.to_string_lossy().into_owned(),
            kms: helper(system).map(|_| KMS),
            libs: [
                "usr/lib",
                "usr/lib64",
                "usr/lib/x86_64-linux-gnu",
                "lib/x86_64-linux-gnu",
            ]
            .iter()
            .map(|d| system.join(d))
            .collect(),
            bins: ["usr/bin", "usr/sbin", "bin", "sbin", "usr/local/bin"]
                .iter()
                .map(|d| system.join(d))
                .collect(),
            service: crate::root::packaged(system),
            millennium: crate::steam::millennium(system),
            parts: BTreeMap::new(),
        }
    }
}

/// Is the Foyer `have` at least `need`? A build on the way to a version (`0.3.0-dev`) has what that version has.
fn foyer_is(have: &str, need: &str) -> bool {
    let v = |t: &str| Version::parse(t).ok().map(|v| (v.major, v.minor, v.patch));
    matches!((v(have), v(need)), (Some(h), Some(n)) if h >= n)
}

/// `recorder 1.2` for the part of this name.
fn api_of(t: &str, id: &str) -> Option<(u32, u32)> {
    let (name, v) = t.split_once(' ')?;
    let (major, minor) = v.split_once('.')?;
    (name == id).then_some(())?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// A theme that was written for this Theme API runs here.
pub fn theme_api((major, minor): (u32, u32)) -> bool {
    major == THEME_API.0 && minor <= THEME_API.1
}

pub fn needs(n: &Needs, k: &Known, f: &Facts) -> Result<(), Unfit> {
    if let Some(what) = n.other.keys().next() {
        return Err(Unfit::Unknown(what.clone()));
    }
    if !n.foyer.is_empty() && !foyer_is(&f.foyer, &n.foyer) {
        return Err(Unfit::Foyer(n.foyer.clone()));
    }
    let spoken = match is_theme(k) {
        true => api_of(&n.api, "theme").is_some_and(theme_api),
        false => api_of(&n.api, k.id)
            .is_some_and(|(major, minor)| k.api.iter().any(|(a, b)| *a == major && minor >= *b)),
    };
    if !spoken {
        return Err(Unfit::Api(n.api.clone()));
    }
    for (id, need) in &n.parts {
        let there = f.parts.get(id);
        if there.is_none_or(|v| vercmp(v, need) == Ordering::Less) {
            return Err(Unfit::Part(id.clone(), need.clone()));
        }
    }
    Ok(())
}

fn system(s: &System, f: &Facts) -> Result<(), Unfit> {
    if let Some(what) = s.other.keys().next() {
        return Err(Unfit::Unknown(what.clone()));
    }
    if !s.glibc.is_empty() && vercmp(&f.glibc, &s.glibc) == Ordering::Less {
        return Err(Unfit::System(format!("glibc {} or newer", s.glibc)));
    }
    if let Some(l) = s
        .libs
        .iter()
        .find(|l| !f.libs.iter().any(|d| d.join(l).exists()))
    {
        return Err(Unfit::System(l.clone()));
    }
    let there = |p: &str| f.bins.iter().any(|d| d.join(p).exists());
    if let Some(p) = s.programs.iter().find(|p| !p.split('|').any(there)) {
        let first = p.split('|').next().unwrap_or(p);
        return Err(Unfit::System(match first {
            "fusermount3" => "the system package fuse3".into(),
            "steam" => "Steam".into(),
            other => other.into(),
        }));
    }
    // without a helper it records through the desktop's own question, and any protocol will do
    if let Some(have) = f.kms.filter(|k| !s.kms.is_empty() && !s.kms.contains(k)) {
        return Err(Unfit::System(format!(
            "another screen helper than protocol {have}"
        )));
    }
    Ok(())
}

pub fn blocked(b: Option<&Blocked>, f: &Facts) -> Result<(), Unfit> {
    match b {
        Some(b) if b.from_foyer.is_empty() || foyer_is(&f.foyer, &b.from_foyer) => {
            Err(Unfit::Blocked(b.why.clone()))
        }
        _ => Ok(()),
    }
}

/// The build of a version for this PC.
pub fn build<'a>(r: &'a Release, k: &Known, f: &Facts) -> Result<&'a Build, Unfit> {
    blocked(r.blocked.as_ref(), f)?;
    needs(&r.needs, k, f)?;
    if k.id == CONTROLLERS && !f.service && vercmp(&r.version, crate::root::ALONE) == Ordering::Less
    {
        return Err(Unfit::System(
            "Foyer's controller service, which Foyer Setup installs,".into(),
        ));
    }
    let mut why = Unfit::System(format!("a build for {}", f.arch));
    for b in r.builds.iter().filter(|b| b.arch == f.arch) {
        match system(&b.system, f) {
            Ok(()) if k.id == STEAM_ADDON && !f.millennium => {
                return Err(Unfit::System(
                    "Millennium, which Foyer Setup installs,".into(),
                ));
            }
            Ok(()) => return Ok(b),
            Err(e) => why = e,
        }
    }
    Err(why)
}

/// Is a version that is installed still right for this system? Its build is found by its card.
pub fn installed(r: &Release, card: &str, f: &Facts) -> Result<(), Unfit> {
    blocked(r.blocked.as_ref(), f)?;
    match r.builds.iter().find(|b| b.card == card) {
        Some(b) => system(&b.system, f),
        None => Ok(()),
    }
}
