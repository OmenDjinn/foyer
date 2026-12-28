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
    /// Pages the user skipped, by number.
    pub skipped: BTreeSet<usize>,
    /// What the wizard installed.
    pub installed: BTreeSet<String>,
    /// The system was updated from here (when updates cannot be checked).
    pub updated: bool,
    /// The start of the PC on which something was installed: a restart is wanted while it is still this one.
    pub restart_boot: String,
}

impl Notes {
    pub fn load(host: &dyn Host) -> Notes {
        host.read(&Paths::of(host).notes())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, host: &dyn Host) -> std::io::Result<()> {
        let text = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        host.write(&Paths::of(host).notes(), &text, 0o644)
    }

    pub fn skips(&self, page: PageId) -> bool {
        self.skipped.contains(&page.number())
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
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            Err(format!("{name} cannot be read. It was left as it is."))
        }
    }
}

/// Writes the keys into Foyer's `config.toml`. The result must still be settings Foyer can read.
pub fn write_config(host: &dyn Host, changes: &[Set]) -> Result<(), String> {
    let path = Paths::of(host).config_toml();
    let new = edit(old(host, &path)?.as_deref(), changes)
        .filter(|t| lco_core::config::Config::parse(t, "config.toml").is_ok())
        .ok_or("Foyer's settings file is not one the wizard can change. It was left as it is.")?;
    // who may read it stays the user's choice
    host.write(&path, new.as_bytes(), host.mode(&path).unwrap_or(0o644))
        .map_err(|e| format!("Could not save Foyer's settings: {e}"))
}

/// The same for the settings of Foyer's own screen.
pub fn write_nxe(host: &dyn Host, changes: &[Set]) -> Result<(), String> {
    let path = Paths::of(host).nxe_toml();
    let new = edit(old(host, &path)?.as_deref(), changes)
        .ok_or("Foyer's screen settings cannot be read. They were left as they are.")?;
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
