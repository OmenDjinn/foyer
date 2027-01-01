//! Apps: programs the console runs that are not Lutris games. Each one is a kiosk Brave Origin with a
//! profile of its own (the web browser and YouTube's TV site), started by
//! [`crate::launch::launch_app`], found by the tracker through its `--class=lco-app-<id>` argument
//! and stopped by [`crate::stop`] with a SIGTERM to its main process first.
//!
//! The console's keys for apps are `app:<id>` ([`key`]): the running list, the layouts file and the
//! theme's channel items all use the same string. Nothing here touches a system file: profiles live
//! under `~/.local/share/lutris-console/apps/<id>/profile`.
//!
//! An app with [`App::helper`] also gets the console's helper extension ([`crate::browser`]), which
//! talks to the console through Brave's native messaging.
//!
//! Until 0.2.2 the browser was the regular Brave: [`swap`] puts Brave Origin in its place on a PC that still has it.

use lco_web::{Set, Sheet};
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};

pub mod swap;

/// One app the console can run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct App {
    /// `[a-z0-9-]+`, unique: the `<id>` of `app:<id>`.
    pub id: &'static str,
    /// The name shown on its tile, the splash and the quit confirm.
    pub label: &'static str,
    /// The tile's second line.
    pub detail: &'static str,
    /// The sign its tile asks the theme for (`ChannelItem.icon`).
    pub icon: &'static str,
    /// Loads the helper extension ([`crate::browser`]): the console then sees its tabs and steers it.
    pub helper: bool,
}

/// Every app, in tile order. The page each opens, and what it says it is there, are in the files of [`lco_web`]: YouTube serves the
/// interface a TV gets, made for arrow keys, Enter and Escape, only to a TV (phase 0 of the Apps channel's plan).
pub const APPS: &[App] = &[
    App {
        id: "browser",
        label: "Web browser",
        detail: "Brave Origin",
        icon: "source-web",
        helper: true,
    },
    App {
        id: "youtube",
        label: "YouTube",
        detail: "TV app",
        icon: "tv",
        helper: false,
    },
];

/// The prefix of an app's key.
pub const KEY_PREFIX: &str = "app:";

/// The prefix of the `--class` (the Wayland app_id) an app's browser gets.
pub const CLASS_PREFIX: &str = "lco-app-";

/// `app:<id>`.
pub fn key(id: &str) -> String {
    format!("{KEY_PREFIX}{id}")
}

/// The `<id>` of `app:<id>`, `None` for any other key.
pub fn id_of(key: &str) -> Option<&str> {
    key.strip_prefix(KEY_PREFIX).filter(|id| !id.is_empty())
}

/// True for an `app:<id>` key (known app or not).
pub fn is_key(key: &str) -> bool {
    id_of(key).is_some()
}

/// The app called `id`.
pub fn find(id: &str) -> Option<&'static App> {
    APPS.iter().find(|a| a.id == id)
}

/// The app of an `app:<id>` key.
pub fn by_key(key: &str) -> Option<&'static App> {
    id_of(key).and_then(find)
}

/// `lco-app-<id>`: the app's `--class`, which Brave also uses as the Wayland app_id of its window.
pub fn class(id: &str) -> String {
    format!("{CLASS_PREFIX}{id}")
}

/// What the tile says when no browser is installed.
pub const MISSING_TEXT: &str = "Brave Origin is not installed";

/// The `comm` of a Brave or Chromium browser process (what the tracker reads a command line for).
pub const BROWSER_COMMS: &[&str] = &["brave", "chrome", "chromium"];

/// The browser apps run in, `None` when Brave Origin is not installed.
pub fn browser() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    browser_with(&Set::current().sheet, &path)
}

/// [`browser`] with an injectable `PATH` (tests).
pub fn browser_with(sheet: &Sheet, path: &OsStr) -> Option<PathBuf> {
    program(&sheet.programs, &sheet.places, path)
}

/// The first of `names` on `path`, else the first of `fallbacks` that can be run.
fn program(
    names: &[impl AsRef<str>],
    fallbacks: &[impl AsRef<str>],
    path: &OsStr,
) -> Option<PathBuf> {
    names
        .iter()
        .find_map(|n| crate::launch::search_path(n.as_ref(), path))
        .or_else(|| {
            fallbacks
                .iter()
                .map(|p| PathBuf::from(p.as_ref()))
                .find(|p| crate::launch::is_executable(p))
        })
}

/// `~/.local/share/lutris-console/apps` (`$XDG_DATA_HOME` when it is absolute).
pub fn apps_dir() -> Option<PathBuf> {
    let base = match std::env::var_os("XDG_DATA_HOME").map(PathBuf::from) {
        Some(p) if p.is_absolute() => p,
        _ => {
            PathBuf::from(std::env::var_os("HOME").filter(|h| !h.is_empty())?).join(".local/share")
        }
    };
    Some(base.join("lutris-console").join("apps"))
}

/// The browser profile of app `id` under `apps_dir`.
pub fn profile_dir(apps_dir: &Path, id: &str) -> PathBuf {
    apps_dir.join(id).join("profile")
}

/// The browser's arguments (program not included). `ext`: the folder of the helper extension to
/// load (for an app with [`App::helper`]). `wayland`: the console runs on Wayland, so the browser is
/// told to as well (its `--class` is then the window's app_id).
pub fn argv(
    set: &Set,
    app: &App,
    profile: &Path,
    ext: Option<&Path>,
    wayland: bool,
) -> Vec<OsString> {
    argv_at(set, app, profile, ext, wayland, None)
}

/// [`argv`] with a page to open in place of the app's own (1.31: a page of Nexus Mods for a download).
pub fn argv_at(
    set: &Set,
    app: &App,
    profile: &Path,
    ext: Option<&Path>,
    wayland: bool,
    at: Option<&str>,
) -> Vec<OsString> {
    let page = set.page(app.id);
    let mut a: Vec<OsString> = set.sheet.args.iter().map(Into::into).collect();
    a.push(format!("--class={}", class(app.id)).into());
    if wayland {
        a.extend(set.sheet.args_wayland.iter().map(Into::into));
    }
    if !page.user_agent.is_empty() {
        a.push(format!("--user-agent={}", page.user_agent).into());
    }
    if let Some(e) = ext {
        let mut x = OsString::from("--load-extension=");
        x.push(e.as_os_str());
        a.push(x);
    }
    let mut dir = OsString::from("--user-data-dir=");
    dir.push(profile.as_os_str());
    a.push(dir);
    a.push(at.unwrap_or(&page.url).into());
    a
}

/// The app id of a browser main process the console started: its arguments hold
/// `--class=lco-app-<id>` and no `--type=` (Chromium's child processes, the zygote, renderers and
/// the GPU process, all carry one).
///
/// Chromium rewrites its process title once it runs: `/proc/<pid>/cmdline` then holds one string,
/// the arguments joined by spaces (Brave 159, seen 2026-12-15), so every argument is split again.
pub fn main_of(args: &[String]) -> Option<&str> {
    let words = || args.iter().flat_map(|a| a.split_whitespace());
    if words().any(|w| w.starts_with("--type=")) {
        return None;
    }
    words()
        .find_map(|w| w.strip_prefix("--class=")?.strip_prefix(CLASS_PREFIX))
        .filter(|id| !id.is_empty())
}

/// What [`seed_profile`] sets in `Default/Preferences`. Set on every launch, so a change in the
/// browser's own settings page lasts one run only for these keys.
fn preferences(set: &Set, downloads: Option<&Path>) -> serde_json::Value {
    let mut v = set.sheet.preferences.clone();
    if let Some(d) = downloads {
        v["download"]["default_directory"] = d.to_string_lossy().into();
    }
    v
}

/// Merge `add` into `into`: objects key by key, arrays as a union (existing entries kept first),
/// anything else replaced.
pub fn merge(into: &mut serde_json::Value, add: &serde_json::Value) {
    use serde_json::Value;
    match (into, add) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in b {
                match a.get_mut(k) {
                    Some(slot) => merge(slot, v),
                    None => {
                        a.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            for v in b {
                if !a.contains(v) {
                    a.push(v.clone());
                }
            }
        }
        (slot, v) => *slot = v.clone(),
    }
}

/// Merge `add` into the JSON file `path` (created when missing; a file that is not a JSON object is
/// kept as `<name>.broken` and started afresh). Written through a temporary file and a rename, and
/// only when something changed.
fn merge_file(path: &Path, add: &serde_json::Value) -> io::Result<()> {
    let old = match std::fs::read(path) {
        Ok(b) => Some(b),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    let mut v = match old
        .as_deref()
        .map(serde_json::from_slice::<serde_json::Value>)
    {
        None => serde_json::json!({}),
        Some(Ok(v)) if v.is_object() => v,
        Some(_) => {
            let mut broken = path.as_os_str().to_owned();
            broken.push(".broken");
            std::fs::rename(path, &broken)?;
            serde_json::json!({})
        }
    };
    let before = v.clone();
    merge(&mut v, add);
    if old.is_some() && v == before {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".lco-tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, serde_json::to_vec(&v)?)?;
    std::fs::rename(&tmp, path)
}

/// Prepare the browser profile `profile` before a launch (the browser must not be running on it):
/// password manager, translate and the default-browser question off, notifications blocked, KDE's
/// browser integration kept out, downloads to `downloads`, Brave's usage questions answered, and
/// the last run marked clean so no restore bubble shows. Keys the browser keeps itself are left as
/// they are.
pub fn seed_profile(set: &Set, profile: &Path, downloads: Option<&Path>) -> io::Result<()> {
    std::fs::create_dir_all(profile.join("Default"))?;
    merge_file(
        &profile.join("Default").join("Preferences"),
        &preferences(set, downloads),
    )?;
    merge_file(&profile.join("Local State"), &set.sheet.local_state)
}

/// `~/Downloads` when it exists (`$XDG_DOWNLOAD_DIR` is not read: it lives in a shell file).
pub fn downloads_dir() -> Option<PathBuf> {
    let d = PathBuf::from(std::env::var_os("HOME").filter(|h| !h.is_empty())?).join("Downloads");
    d.is_dir().then_some(d)
}

#[cfg(test)]
#[path = "apps_tests.rs"]
mod tests;
