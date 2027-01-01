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

/// The look somebody new begins with.
pub const FIRST: &str = "lumen";

/// The first start on a PC: the console begins with [`FIRST`], and the file says so. Who used Foyer before keeps their look,
/// also where they never chose one: that is NXE, which stays what is shown when nothing is saved. `there`: the look is installed.
/// True: it was written.
pub fn first_theme(config_dir: &Path, had_foyer: bool, there: bool) -> std::io::Result<bool> {
    // (a dangling link of somebody's dotfiles is theirs to fill)
    if had_foyer || !there || std::fs::symlink_metadata(config_dir.join("ui.toml")).is_ok() {
        return Ok(false);
    }
    save_theme(config_dir, FIRST)?;
    Ok(true)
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

    #[test]
    fn only_somebody_new_begins_with_the_first_look() {
        use super::{FIRST, first_theme, load_theme, save_theme};
        let d = tempfile::tempdir().unwrap();
        let c = d.path().join("lutris-console");
        // Foyer ran here before and no look was ever chosen; the look is not installed
        assert!(!first_theme(&c, true, true).unwrap());
        assert!(!first_theme(&c, false, false).unwrap());
        assert_eq!(load_theme(&c), None);
        assert!(first_theme(&c, false, true).unwrap());
        assert_eq!(load_theme(&c).as_deref(), Some(FIRST));
        // a choice that is there stays
        save_theme(&c, "nxe").unwrap();
        assert!(!first_theme(&c, false, true).unwrap());
        assert_eq!(load_theme(&c).as_deref(), Some("nxe"));
    }
}
