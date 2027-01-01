//! What the wizard writes: Foyer's settings, the keys and its own notes. Only what the user changed, keeping the rest
//! of each file as it is.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use crate::host::Host;
use crate::model::PageId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::PathBuf;
use toml_edit::{DocumentMut, Item, Value, value};

/// Where things are on this PC.
#[derive(Debug, Clone)]
pub struct Paths {
    pub config: PathBuf,
    pub data: PathBuf,
}

impl Paths {
    pub fn of(host: &dyn Host) -> Paths {
        let base = |key: &str, under: &str| {
            host.env(key)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| host.home().join(under))
        };
        Paths {
            config: base("XDG_CONFIG_HOME", ".config"),
            data: base("XDG_DATA_HOME", ".local/share"),
        }
    }
    pub fn config_toml(&self) -> PathBuf {
        self.config.join("lutris-console/config.toml")
    }
    pub fn nxe_toml(&self) -> PathBuf {
        self.data.join("lutris-console/nxe/settings.toml")
    }
    pub fn autostart(&self) -> PathBuf {
        self.config.join("autostart/foyer.desktop")
    }
    pub fn notes(&self) -> PathBuf {
        self.data.join("lutris-console/setup.json")
    }
    /// Tells the AppImage not to open the wizard by itself again.
    pub fn done(&self) -> PathBuf {
        self.data.join("lutris-console/setup-done")
    }
    /// There while a wizard that opened by itself has not reached its end; holds the page it was on. The AppImage's
    /// start file opens the wizard again while it is there.
    pub fn unfinished(&self) -> PathBuf {
        self.data.join("lutris-console/setup-open")
    }
    pub fn igdb_toml(&self) -> PathBuf {
        self.config.join("lutris-console/igdb.toml")
    }
    pub fn steamgrid_json(&self) -> PathBuf {
        self.data.join("lutris/steamgrid/config.json")
    }
}

/// What the wizard remembers between starts.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Notes {
    /// Pages the user skipped, by number, as they were noted until Foyer 0.2.4. Only read.
    #[serde(rename = "skipped", skip_serializing)]
    old: BTreeSet<usize>,
    /// The same by key.
    skips: BTreeSet<String>,
    /// What the wizard installed.
    pub installed: BTreeSet<String>,
    /// When the system was last updated from here, in seconds since 1970; 0 = never.
    pub updated_at: u64,
    /// The start of the PC on which something was installed: a restart is wanted while it is still this one.
    pub restart_boot: String,
}

impl Notes {
    pub fn load(host: &dyn Host) -> Notes {
        host.read(&Paths::of(host).notes())
            .and_then(|t| serde_json::from_str(&t).ok())
            .map(Notes::translated)
            .unwrap_or_default()
    }

    /// The pages of then in the names of now.
    fn translated(mut self) -> Notes {
        let old = std::mem::take(&mut self.old);
        self.skips.extend(
            old.iter()
                .filter_map(|n| PageId::noted(&n.to_string()))
                // each of its extensions has a switch now: there is nothing to skip
                .filter(|p| *p != PageId::Extensions)
                .map(|p| p.key().to_owned()),
        );
        self
    }

    pub fn save(&self, host: &dyn Host) -> std::io::Result<()> {
        let text = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        host.write(&Paths::of(host).notes(), &text, 0o644)
    }

    /// Was the system updated from here within the last day? That holds where updates cannot be checked, and where
    /// some stay in the list whatever is done.
    pub fn updated_lately(&self, now: u64) -> bool {
        self.updated_at != 0 && now.saturating_sub(self.updated_at) < 24 * 60 * 60
    }

    pub fn skips(&self, page: PageId) -> bool {
        self.skips.contains(page.key())
    }

    pub fn skip(&mut self, page: PageId, skip: bool) {
        match skip {
            true => self.skips.insert(page.key().into()),
            false => self.skips.remove(page.key()),
        };
    }
}

/// A setting the wizard can change.
#[derive(Debug, Clone, PartialEq)]
pub enum Set {
    Bool(&'static str, bool),
    Text(&'static str, String),
}

/// Changes only these keys of a TOML file's text, comments and all. `None`: the file is not TOML, and is left alone.
fn edit(text: Option<&str>, changes: &[Set]) -> Option<String> {
    let mut doc: DocumentMut = text.unwrap_or_default().parse().ok()?;
    for change in changes {
        let (key, new) = match change {
            Set::Bool(k, v) => (*k, Value::from(*v)),
            Set::Text(k, v) => (*k, Value::from(v.as_str())),
        };
        match doc.get_mut(key) {
            // the comment after a value stays with it
            Some(Item::Value(old)) => {
                let decor = old.decor().clone();
                *old = new;
                *old.decor_mut() = decor;
            }
            _ => doc[key] = value(new),
        }
    }
    Some(doc.to_string())
}

/// A path as it is shown, with `~` for the home folder, so it can be found.
pub(crate) fn shown(host: &dyn Host, path: &std::path::Path) -> String {
    match path.strip_prefix(host.home()) {
        Ok(under) => format!("~/{}", under.display()),
        Err(_) => path.display().to_string(),
    }
}

/// The text of a file about to be changed; `None` when it is not there. A file that cannot be read, or not as text,
/// is never written over.
fn old(host: &dyn Host, path: &std::path::Path) -> Result<Option<String>, String> {
    if !host.exists(path) {
        return Ok(None);
    }
    // bytes that are not text arrive as U+FFFD, and would be written back as such
    match host.read(path) {
        Some(text) if !text.contains('\u{FFFD}') => Ok(Some(text)),
        _ => {
            let name = shown(host, path);
            Err(format!("{name} cannot be read. It was left as it is."))
        }
    }
}

/// Why a settings file was not written to.
fn left(name: &str, error: Option<String>) -> String {
    let at = error
        .map(|e| format!(" {}", where_it_breaks(&e)))
        .unwrap_or_default();
    format!("{name} cannot be read, so it was left as it is.{at}")
}

/// The parser's line and words, from an error that spans several lines.
pub(crate) fn where_it_breaks(error: &str) -> String {
    let line = error
        .split_once("at line ")
        .map(|(_, rest)| {
            rest.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
        })
        .filter(|n| !n.is_empty());
    let what = error
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or_default()
        .trim();
    match line {
        Some(n) => format!("Line {n}: {what}."),
        None => format!("{what}."),
    }
}

/// Writes the keys into Foyer's `config.toml`. The result must still be settings Foyer can read.
pub fn write_config(host: &dyn Host, changes: &[Set]) -> Result<(), String> {
    let path = Paths::of(host).config_toml();
    let text = old(host, &path)?;
    let new = edit(text.as_deref(), changes)
        .filter(|t| lco_core::config::Config::parse(t, "config.toml").is_ok())
        .ok_or_else(|| {
            let error = text
                .as_deref()
                .and_then(|t| lco_core::config::Config::parse(t, "config.toml").err());
            left(&shown(host, &path), error.map(|e| e.to_string()))
        })?;
    // who may read it stays the user's choice
    host.write(&path, new.as_bytes(), host.mode(&path).unwrap_or(0o644))
        .map_err(|e| format!("Could not save Foyer's settings: {e}"))
}

/// The same for the settings of Foyer's own screen.
pub fn write_nxe(host: &dyn Host, changes: &[Set]) -> Result<(), String> {
    let path = Paths::of(host).nxe_toml();
    let text = old(host, &path)?;
    let new = edit(text.as_deref(), changes).ok_or_else(|| {
        let error = text
            .as_deref()
            .and_then(|t| t.parse::<toml_edit::DocumentMut>().err());
        left(&shown(host, &path), error.map(|e| e.to_string()))
    })?;
    host.write(&path, new.as_bytes(), host.mode(&path).unwrap_or(0o644))
        .map_err(|e| format!("Could not save Foyer's settings: {e}"))
}

pub fn write_autostart(host: &dyn Host, on: bool) -> Result<(), String> {
    let path = Paths::of(host).autostart();
    let done = if on {
        let mut mark = "";
        let exec = match host.appimage() {
            Some(running) => {
                // the copy kept on this PC, when there is one: a download gets deleted
                let kept = host.home().join(crate::facts::KEPT);
                let a = if host.exists(&kept) { kept } else { running };
                // says the entry is ours, so keeping and removing Foyer may change it
                mark = "X-Foyer-AppImage=true\n";
                // the quoting of a desktop file's Exec line
                let a = a.to_string_lossy();
                if a.chars().any(char::is_control) {
                    return Err("Foyer's file has a name that cannot be started by itself.".into());
                }
                let mut q = String::new();
                for c in a.chars() {
                    match c {
                        '"' | '`' | '$' | '\\' => q.push_str(&format!("\\\\{c}")),
                        '%' => q.push_str("%%"),
                        _ => q.push(c),
                    }
                }
                format!("\"{q}\" --foyer")
            }
            None => "lutris-console".into(),
        };
        let text = format!(
            "[Desktop Entry]\nType=Application\nName=Foyer\nExec={exec}\nTerminal=false\n{mark}"
        );
        host.write(&path, text.as_bytes(), 0o644)
    } else if host.exists(&path) {
        host.remove(&path)
    } else {
        Ok(())
    };
    done.map_err(|e| format!("Could not change how Foyer starts: {e}"))
}

fn table(host: &dyn Host, path: &std::path::Path) -> Option<DocumentMut> {
    host.read(path)?.parse().ok()
}

pub fn has_igdb_key(host: &dyn Host, paths: &Paths) -> bool {
    table(host, &paths.igdb_toml()).is_some_and(|d| {
        ["client_id", "client_secret"].iter().all(|k| {
            d.get(k)
                .and_then(Item::as_str)
                .is_some_and(|v| !v.is_empty())
        })
    })
}

pub fn has_steamgrid_key(host: &dyn Host, paths: &Paths) -> bool {
    host.read(&paths.steamgrid_json())
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .is_some_and(|v| {
            v.get("api_key")
                .and_then(|k| k.as_str())
                .is_some_and(|k| !k.is_empty())
        })
}

/// Keys are letters and digits; anything else is a paste gone wrong.
pub fn is_key(text: &str) -> bool {
    (8..=128).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric())
}

pub fn write_igdb(host: &dyn Host, id: &str, secret: &str) -> Result<(), String> {
    let path = Paths::of(host).igdb_toml();
    let changes = [
        Set::Text("client_id", id.to_owned()),
        Set::Text("client_secret", secret.to_owned()),
    ];
    let new = edit(old(host, &path)?.as_deref(), &changes)
        .ok_or("igdb.toml is not readable as it is. It was left alone.")?;
    host.write(&path, new.as_bytes(), 0o600)
        .map_err(|e| format!("Could not save the keys: {e}"))
}

pub fn write_steamgrid(host: &dyn Host, key: &str) -> Result<(), String> {
    let path = Paths::of(host).steamgrid_json();
    let mut json = match old(host, &path)? {
        Some(t) => serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&t).map_err(
            |_| "The artwork settings file is not readable as it is. It was left alone.",
        )?,
        None => serde_json::Map::new(),
    };
    json.insert("api_key".into(), key.into());
    let text = serde_json::to_vec_pretty(&json).map_err(|e| e.to_string())?;
    host.write(&path, &text, 0o600)
        .map_err(|e| format!("Could not save the key: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_changed_key_moves_and_comments_stay() {
        let old = "# mine\nglyphs = \"xbox\" # keep\n\n[unknown]\nx = 1\n";
        let new = edit(
            Some(old),
            &[
                Set::Bool("welcome", false),
                Set::Text("glyphs", "auto".into()),
            ],
        )
        .expect("toml");
        assert!(new.contains("# mine") && new.contains("\"auto\" # keep"));
        assert!(new.contains("welcome = false") && new.contains("[unknown]\nx = 1"));
        // a new key must not land in the table
        assert!(new.find("welcome") < new.find("[unknown]"));
    }

    #[test]
    fn a_broken_file_is_left_alone() {
        assert_eq!(edit(Some("= ="), &[Set::Bool("welcome", false)]), None);
    }

    #[test]
    fn keys_are_letters_and_digits() {
        assert!(is_key("abc123def456"));
        for bad in [
            "",
            "short",
            "with space 123456",
            "a1b2c3d4\n",
            "a1b2c3d4;ls",
        ] {
            assert!(!is_key(bad), "{bad:?}");
        }
    }
}
