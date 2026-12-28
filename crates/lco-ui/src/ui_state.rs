//! Small UI state that is not a setting of `lco-core`'s `Config`: the active theme id.
//! Stored as `<config dir>/ui.toml` (`theme = "base"`), written only after the user kept the theme.

use std::path::Path;

/// The saved theme id, if any.
pub fn load_theme(config_dir: &Path) -> Option<String> {
    let t = std::fs::read_to_string(config_dir.join("ui.toml")).ok()?;
    let v: toml::Table = toml::from_str(&t).ok()?;
    v.get("theme")?.as_str().map(String::from)
}

/// Save the theme id (atomically).
pub fn save_theme(config_dir: &Path, id: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(config_dir)?;
    let p = config_dir.join("ui.toml");
    let tmp = config_dir.join("ui.toml.tmp");
    std::fs::write(&tmp, format!("theme = {id:?}\n"))?;
    std::fs::rename(tmp, p)
}

#[cfg(test)]
mod tests {
    #[test]
    fn theme_id_round_trips() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(super::load_theme(d.path()), None);
        super::save_theme(d.path(), "base").unwrap();
        assert_eq!(super::load_theme(d.path()).as_deref(), Some("base"));
    }
}
