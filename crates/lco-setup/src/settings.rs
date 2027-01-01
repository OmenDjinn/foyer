//! What the wizard writes: Foyer's settings and its own notes. Only what the user changed, keeping the rest of each file
//! as it is.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use crate::host::Host;
use serde::{Deserialize, Serialize};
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
}

/// What the wizard remembers between starts.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Notes {
    /// When the system was last updated from here, in seconds since 1970; 0 = never.
    pub updated_at: u64,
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

    /// Was the system updated from here within the last day? That holds where updates cannot be checked, and where
    /// some stay in the list whatever is done.
    pub fn updated_lately(&self, now: u64) -> bool {
        self.updated_at != 0 && now.saturating_sub(self.updated_at) < 24 * 60 * 60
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

/// Writes the keys into Foyer's `config.toml`. The result must still be settings Foyer can read. For somebody new the first file says
/// too that games are looked up online, as Foyer's own first start does: its default is for who used it before that was so.
pub fn write_config(host: &dyn Host, changes: &[Set]) -> Result<(), String> {
    let path = Paths::of(host).config_toml();
    let text = old(host, &path)?;
    let mut all = changes.to_vec();
    if text.is_none() && !crate::facts::had_foyer(host) {
        all.push(Set::Bool("online_details", true));
    }
    let new = edit(text.as_deref(), &all)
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
}
