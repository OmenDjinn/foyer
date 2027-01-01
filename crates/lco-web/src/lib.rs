//! What the web browser of Foyer is made of, apart from the browser itself (docs/components.md, "The web browser"): the add-on that
//! lets the console drive it, the addresses, the start options and the settings of a profile. It is files, not code, so that it can be
//! replaced when a site or the browser changes: [`Set::current`] is the version that is in use, and without one the files that are
//! built into the program.
//!
//! What stays in Foyer is the other side of the interface `browser 1.0`: the socket, the messages (`lco_core::browser`), how the
//! window of the browser is found, and the bar over it.
//!
//! The settings of a profile are merged into it before each start:
//! - `profile`: no "Restore pages?" bubble after a stop; notifications blocked.
//! - `external_uninstalls`: KDE's Plasma Browser Integration puts itself into every new profile (docs/apps-channel-plan.md, phase 0).
//! - `prompt_for_download`: Brave asks where to save each file: a file dialog that a pad cannot use, and one that cannot open cancels
//!   the download. Saved by itself, the console tells the user.
//! - `p3a`: Brave's usage question and its answers off.
//! - `free_tier_accepted`: "Proceed with Origin for free on Linux". Without it Brave Origin shows its first screen in a new profile and
//!   opens no page (seen with 1.101), and that screen is not made for a controller.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// The part's name, and its folder in a version.
pub const ID: &str = "browser";
/// The file that has everything but the add-on.
pub const SHEET: &str = "browser.json";
/// The interface: the major number, and the highest minor one this program knows.
pub const INTERFACE: (u32, u32) = (1, 0);
/// The apps that have to have an address.
pub const PAGES: [&str; 2] = ["browser", "youtube"];

const BUILT_IN: &str = include_str!("../browser/browser.json");
const BUILT_IN_ADDON: [(&str, &str); 3] = [
    (
        "manifest.json",
        include_str!("../browser/ext/manifest.json"),
    ),
    ("bg.js", include_str!("../browser/ext/bg.js")),
    ("page.js", include_str!("../browser/ext/page.js")),
];

/// Start options that are Foyer's own: it finds the browser by them.
const OURS: [&str; 6] = [
    "--class",
    "--user-data-dir",
    "--load-extension",
    "--user-agent",
    "--type",
    "--remote-debugging",
];

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Page {
    pub url: String,
    /// what it says it is (empty: what the browser says)
    #[serde(default)]
    pub user_agent: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Sheet {
    pub version: String,
    pub interface: String,
    /// the names of the browser on `PATH`
    pub programs: Vec<String>,
    /// where it lies when it is not on `PATH`: its start script, which tells it how it was started
    pub places: Vec<String>,
    pub args: Vec<String>,
    #[serde(default)]
    pub args_wayland: Vec<String>,
    /// the address of a search; the words follow
    pub search: String,
    pub pages: BTreeMap<String, Page>,
    /// merged into `Default/Preferences` of a profile
    pub preferences: serde_json::Value,
    /// merged into `Local State` of a profile
    pub local_state: serde_json::Value,
}

/// One version of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Set {
    pub sheet: Sheet,
    /// the files of the add-on by their names, the manifest first
    pub addon: Vec<(String, String)>,
}

impl Set {
    pub fn built_in() -> Arc<Set> {
        static ONE: OnceLock<Arc<Set>> = OnceLock::new();
        let make = || {
            let addon = BUILT_IN_ADDON.map(|(n, t)| (n.to_string(), t.to_string()));
            Set::of(BUILT_IN, addon.into()).expect("the built-in files (a test reads them)")
        };
        ONE.get_or_init(|| Arc::new(make())).clone()
    }

    /// The version in use. One that cannot be read is not used: then it is the built-in one.
    pub fn current() -> Arc<Set> {
        static READ: Mutex<Option<(PathBuf, Arc<Set>)>> = Mutex::new(None);
        let Some(dir) = lco_base::parts::folder(ID, ID) else {
            return Set::built_in();
        };
        let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
        // (the folder of a version never changes)
        if let Some((_, s)) = read.as_ref().filter(|(d, _)| *d == dir) {
            return s.clone();
        }
        let s = Set::read(&dir).map_or_else(|_| Set::built_in(), Arc::new);
        *read = Some((dir, s.clone()));
        s
    }

    /// The files in this folder.
    pub fn read(dir: &Path) -> Result<Set, String> {
        let text =
            |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
        let ext = dir.join("ext");
        let all = std::fs::read_dir(&ext).map_err(|e| format!("{}: {e}", ext.display()))?;
        let mut addon = vec![];
        for e in all.flatten() {
            let name = e
                .file_name()
                .into_string()
                .map_err(|_| "a strange file name")?;
            addon.push((name, text(&e.path())?));
        }
        addon.sort_by_key(|(n, _)| (n != "manifest.json", n.clone()));
        Set::of(&text(&dir.join(SHEET))?, addon)
    }

    fn of(sheet: &str, addon: Vec<(String, String)>) -> Result<Set, String> {
        let sheet: Sheet = serde_json::from_str(sheet).map_err(|e| format!("{SHEET}: {e}"))?;
        let s = Set { sheet, addon };
        s.fits()?;
        Ok(s)
    }

    /// Can this program work with it?
    fn fits(&self) -> Result<(), String> {
        let s = &self.sheet;
        let numbers = s.interface.split_once('.');
        let numbers =
            numbers.and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?)));
        match numbers {
            Some((a, b)) if a == INTERFACE.0 && b <= INTERFACE.1 => {}
            _ => return Err(format!("it speaks the interface {}", s.interface)),
        }
        let web = |u: &str| u.starts_with("https://") && !u.contains(char::is_whitespace);
        for p in PAGES {
            let page = s.pages.get(p).ok_or(format!("it has no address for {p}"))?;
            if !web(&page.url) {
                return Err(format!("{} is no address", page.url));
            }
        }
        if !web(&s.search) {
            return Err(format!("{} is no address", s.search));
        }
        if s.programs.is_empty() || !s.preferences.is_object() || !s.local_state.is_object() {
            return Err(format!("{SHEET} is not whole"));
        }
        let own = |a: &&String| !a.starts_with("--") || OURS.iter().any(|o| a.starts_with(o));
        if let Some(a) = s.args.iter().chain(&s.args_wayland).find(own) {
            return Err(format!("{a} is no start option for it"));
        }
        self.addon_fits()
    }

    fn addon_fits(&self) -> Result<(), String> {
        let there = |n: &str| match self.addon.iter().any(|(f, _)| f == n) {
            true => Ok(()),
            false => Err(format!("ext/{n} is missing")),
        };
        for n in ["manifest.json", "bg.js"] {
            there(n)?;
        }
        let m: serde_json::Value = serde_json::from_str(&self.addon[0].1)
            .map_err(|e| format!("ext/manifest.json: {e}"))?;
        // the browser's name for the add-on comes from it, and Foyer lets no other one talk to it
        let ours: serde_json::Value = serde_json::from_str(BUILT_IN_ADDON[0].1).unwrap_or_default();
        if m["key"] != ours["key"] {
            return Err("its add-on is another one".into());
        }
        if m["background"]["service_worker"] != "bg.js" {
            return Err("its add-on does not start bg.js".into());
        }
        let scripts = m["content_scripts"].as_array().into_iter().flatten();
        let scripts = scripts.flat_map(|c| c["js"].as_array().into_iter().flatten());
        for n in scripts.filter_map(|j| j.as_str()) {
            there(n)?;
        }
        Ok(())
    }

    /// The page an app opens.
    pub fn page(&self, id: &str) -> Page {
        let of = |s: &Set| s.sheet.pages.get(id).cloned();
        of(self).or_else(|| of(&Set::built_in())).unwrap_or(Page {
            url: self.home().to_string(),
            user_agent: String::new(),
        })
    }

    /// The page the web browser opens: Brave's own search, which has no sign-in and no sponsored pictures (Brave's page for a new
    /// tab has both).
    pub fn home(&self) -> &str {
        self.sheet.pages.get(ID).map_or("", |p| p.url.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The built-in files in a folder, one of them changed.
    fn with(file: &str, change: impl Fn(&str) -> String) -> Result<Set, String> {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir(t.path().join("ext")).unwrap();
        std::fs::write(t.path().join(SHEET), BUILT_IN).unwrap();
        for (n, text) in BUILT_IN_ADDON {
            std::fs::write(t.path().join("ext").join(n), text).unwrap();
        }
        let p = t.path().join(file);
        let was = std::fs::read_to_string(&p).unwrap();
        let now = change(&was);
        assert!(file == "ext/bg.js" || now != was, "nothing was changed");
        match now.is_empty() {
            true => std::fs::remove_file(&p).unwrap(),
            false => std::fs::write(&p, now).unwrap(),
        }
        Set::read(t.path())
    }

    #[test]
    fn the_built_in_files_are_whole_and_a_folder_with_them_is_the_same() {
        let b = Set::built_in();
        assert_eq!(b.home(), "https://search.brave.com/");
        assert_eq!(b.page("youtube").url, "https://www.youtube.com/tv");
        assert!(b.page("youtube").user_agent.contains("Leanback Shell"));
        assert_eq!(with("ext/bg.js", str::to_string).as_ref(), Ok(&*b));
        assert!(b.sheet.search.starts_with(b.home()));
    }

    #[test]
    fn one_that_this_program_cannot_work_with_is_refused() {
        let no = |file: &str, a: &str, b: &str, says: &str| {
            let e = with(file, |t| t.replacen(a, b, 1)).unwrap_err();
            assert!(e.contains(says), "{e}");
        };
        no(SHEET, "\"1.0\"", "\"1.1\"", "interface");
        no(SHEET, "\"1.0\"", "\"2.0\"", "interface");
        no(SHEET, "\"youtube\"", "\"other\"", "no address for youtube");
        no(SHEET, "https://www", "http://www", "is no address");
        no(SHEET, "--no-first-run", "--class=mine", "--class=mine");
        no(
            SHEET,
            "--no-first-run",
            "--remote-debugging-port=1",
            "no start option",
        );
        no(SHEET, "--no-first-run", "/etc/passwd", "no start option");
        no("ext/manifest.json", "MIIBIjAN", "MIIBIjAO", "another one");
        no(
            "ext/manifest.json",
            "page.js",
            "other.js",
            "ext/other.js is missing",
        );
        assert!(
            with("ext/bg.js", |_| String::new())
                .unwrap_err()
                .contains("bg.js is missing")
        );
        // a new address, a new option, another text of the add-on: that is what it is for
        let s = with(SHEET, |t| t.replace("youtube.com/tv", "youtube.com/tv2")).unwrap();
        assert_eq!(s.page("youtube").url, "https://www.youtube.com/tv2");
    }
}
