//! Where Lutris keeps its files. Resolution only: this module never creates anything.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Environment variable that points the whole crate at a different Lutris data dir
/// (tests and hidden runs). The cache dir and icon dir are then derived from it.
/// It counts only in test mode: the app and the command-line entries find their folder with
/// `crate::policy::discover_paths`, which ignores it outside test mode (spec 4.9, F7).
pub const ENV_DATA_DIR: &str = "LCO_LUTRIS_DATA_DIR";

/// Resolved Lutris locations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LutrisPaths {
    /// Lutris data dir: that of Foyer's own Lutris when it is in use (`lco_base::parts::own_lutris`), else
    /// `$XDG_DATA_HOME/lutris` (default `~/.local/share/lutris`), or the value of [`ENV_DATA_DIR`]. Holds `coverart/`, `banners/`, `pga.db`.
    pub data_dir: PathBuf,
    /// `~/.config/lutris` only if it already exists, else `None`. Never created.
    pub config_dir: Option<PathBuf>,
    /// Lutris cache dir: `cache_dir` from lutris.conf, else `$XDG_CACHE_HOME/lutris`.
    pub cache_dir: PathBuf,
    /// The games database: `pga_path` from lutris.conf, else `<data_dir>/pga.db`.
    pub pga_path: PathBuf,
    /// Icon dir for `lutris_<slug>.png`: `$XDG_DATA_HOME/icons/hicolor/128x128/apps`.
    pub icons_dir: PathBuf,
}

impl LutrisPaths {
    /// Resolve from the real process environment, [`ENV_DATA_DIR`] included whatever the mode. Code
    /// that may run outside test mode uses `crate::policy::discover_paths` instead (spec 4.9, F7).
    pub fn discover() -> Self {
        Self::discover_with(&|k| std::env::var_os(k))
    }

    /// The folders of the system's own Lutris, whichever Foyer uses: the library is brought over from there and kept in step.
    pub fn of_the_system(get: &dyn Fn(&str) -> Option<OsString>) -> Self {
        let home = get("HOME").map(PathBuf::from).unwrap_or_default();
        let abs = |k: &str, d: &str| match get(k).map(PathBuf::from) {
            Some(p) if p.is_absolute() => p,
            _ => home.join(d),
        };
        let data = abs("XDG_DATA_HOME", ".local/share");
        let icons = data.join("icons/hicolor/128x128/apps");
        let (config, cache) = (
            abs("XDG_CONFIG_HOME", ".config"),
            abs("XDG_CACHE_HOME", ".cache"),
        );
        Self::in_folders(
            data.join("lutris"),
            config.join("lutris"),
            cache.join("lutris"),
            icons,
        )
    }

    /// The folders of a Lutris from Flathub, which keeps its own below `~/.var/app`.
    pub fn of_the_flatpak(home: &Path) -> Self {
        let app = home.join(".var/app/net.lutris.Lutris");
        Self::in_folders(
            app.join("data/lutris"),
            app.join("config/lutris"),
            app.join("cache/lutris"),
            app.join("data/icons/hicolor/128x128/apps"),
        )
    }

    fn in_folders(data_dir: PathBuf, config: PathBuf, cache: PathBuf, icons_dir: PathBuf) -> Self {
        let config_dir = config.is_dir().then_some(config);
        let conf = config_dir.as_deref().unwrap_or(&data_dir);
        let (pga, cache_dir) = read_lutris_conf(&conf.join("lutris.conf"));
        LutrisPaths {
            pga_path: pga.unwrap_or_else(|| data_dir.join("pga.db")),
            cache_dir: cache_dir.unwrap_or(cache),
            icons_dir,
            config_dir,
            data_dir,
        }
    }

    /// Resolve with an injectable environment lookup (for tests). Reads `lutris.conf`
    /// (`[lutris]` keys `pga_path` and `cache_dir`) if it exists; creates nothing.
    pub fn discover_with(get: &dyn Fn(&str) -> Option<OsString>) -> Self {
        let home = get("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/"));
        let abs = |k: &str, default: PathBuf| match get(k).map(PathBuf::from) {
            Some(p) if p.is_absolute() => p,
            _ => default,
        };
        let xdg_data = abs("XDG_DATA_HOME", home.join(".local/share"));
        let xdg_cache = abs("XDG_CACHE_HOME", home.join(".cache"));
        let xdg_config = abs("XDG_CONFIG_HOME", home.join(".config"));

        let override_dir = get(ENV_DATA_DIR)
            .map(PathBuf::from)
            .filter(|p| !p.as_os_str().is_empty());
        // Foyer's own Lutris keeps everything in one folder, and never looks into ~/.config/lutris
        let own = match &override_dir {
            Some(_) => None,
            None => lco_base::parts::own_lutris_in(&xdg_data),
        };
        let data_dir = override_dir
            .clone()
            .or_else(|| own.clone())
            .unwrap_or_else(|| xdg_data.join("lutris"));
        let cfg = xdg_config.join("lutris");
        let config_dir = (own.is_none() && cfg.is_dir()).then_some(cfg);
        // Lutris itself falls back to the data dir for lutris.conf when ~/.config/lutris is absent.
        let conf_file = config_dir
            .clone()
            .unwrap_or_else(|| data_dir.clone())
            .join("lutris.conf");
        let (conf_pga, conf_cache) = read_lutris_conf(&conf_file);

        let xdg_data_set = get("XDG_DATA_HOME")
            .map(PathBuf::from)
            .is_some_and(|p| p.is_absolute());
        // With a data-dir override and no explicit XDG_DATA_HOME, everything stays under the
        // override (tests); otherwise the icon theme lives under XDG_DATA_HOME as in Lutris.
        let keep_inside = override_dir.is_some() && !xdg_data_set;
        let icons_dir = match &override_dir {
            Some(d) if keep_inside => d.join("icons"),
            _ if own.is_some() => data_dir.join("icons"),
            _ => xdg_data.join("icons/hicolor/128x128/apps"),
        };
        let cache_dir = conf_cache.unwrap_or_else(|| match &override_dir {
            Some(d) if keep_inside => d.join("cache"),
            _ if own.is_some() => xdg_cache.join(lco_base::parts::OWN_LUTRIS),
            _ => xdg_cache.join("lutris"),
        });
        let pga_path = conf_pga.unwrap_or_else(|| data_dir.join("pga.db"));
        LutrisPaths {
            data_dir,
            config_dir,
            cache_dir,
            pga_path,
            icons_dir,
        }
    }

    /// Paths for a self-contained data dir (tests): `pga.db`, `coverart/`, `banners/`,
    /// `cache/` and `icons/` all live under `dir`. Does not touch the disk.
    pub fn for_data_dir(dir: impl Into<PathBuf>) -> Self {
        let d: PathBuf = dir.into();
        LutrisPaths {
            pga_path: d.join("pga.db"),
            cache_dir: d.join("cache"),
            icons_dir: d.join("icons"),
            config_dir: None,
            data_dir: d,
        }
    }

    /// The one folder Lutris reads `system.yml`, `runners/*.yml` and `games/*.yml` from: `~/.config/lutris`
    /// when it exists, else the data folder (Lutris's `settings.py` sets `CONFIG_DIR` that way). It never
    /// looks in both.
    pub fn settings_dir(&self) -> &Path {
        self.config_dir.as_deref().unwrap_or(&self.data_dir)
    }

    /// `<data_dir>/coverart`.
    pub fn coverart_dir(&self) -> PathBuf {
        self.data_dir.join("coverart")
    }

    /// `<data_dir>/banners`.
    pub fn banners_dir(&self) -> PathBuf {
        self.data_dir.join("banners")
    }
}

/// Minimal INI reader for the two keys we need. Returns `(pga_path, cache_dir)`.
fn read_lutris_conf(file: &Path) -> (Option<PathBuf>, Option<PathBuf>) {
    let Ok(text) = std::fs::read_to_string(file) else {
        return (None, None);
    };
    let (mut pga, mut cache) = (None, None);
    let mut in_lutris = false;
    for line in text.lines() {
        let line = line.trim();
        if let Some(sec) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            in_lutris = sec == "lutris";
        } else if in_lutris && let Some((k, v)) = line.split_once('=') {
            let v = v.trim();
            if v.is_empty() {
                continue;
            }
            match k.trim() {
                "pga_path" => pga = Some(PathBuf::from(v)),
                "cache_dir" => cache = Some(PathBuf::from(v)),
                _ => {}
            }
        }
    }
    (pga, cache)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |k| {
            pairs
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| OsString::from(*v))
        }
    }

    #[test]
    fn defaults_follow_home() {
        let p = LutrisPaths::discover_with(&env(&[("HOME", "/nonexistent-home-lco")]));
        assert_eq!(
            p.data_dir,
            PathBuf::from("/nonexistent-home-lco/.local/share/lutris")
        );
        assert_eq!(p.pga_path, p.data_dir.join("pga.db"));
        assert_eq!(p.config_dir, None);
    }

    #[test]
    fn override_wins_and_nothing_is_created() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("data");
        let s = d.to_str().unwrap().to_owned();
        let p = LutrisPaths::discover_with(&env(&[
            ("HOME", "/nonexistent-home-lco"),
            (ENV_DATA_DIR, &s),
        ]));
        assert_eq!(p.data_dir, d);
        assert!(!d.exists(), "discover must not create the data dir");
    }

    #[test]
    fn override_with_xdg_keeps_the_icon_theme_under_xdg() {
        let p = LutrisPaths::discover_with(&env(&[
            ("HOME", "/nonexistent-home-lco"),
            ("XDG_DATA_HOME", "/nonexistent-xdg/data"),
            ("XDG_CACHE_HOME", "/nonexistent-xdg/cache"),
            (ENV_DATA_DIR, "/nonexistent-data/lutris"),
        ]));
        assert_eq!(p.data_dir, PathBuf::from("/nonexistent-data/lutris"));
        assert_eq!(p.cache_dir, PathBuf::from("/nonexistent-xdg/cache/lutris"));
        assert_eq!(
            p.icons_dir,
            PathBuf::from("/nonexistent-xdg/data/icons/hicolor/128x128/apps")
        );
    }

    #[test]
    fn xdg_data_home_and_cache_follow_the_environment() {
        let p = LutrisPaths::discover_with(&env(&[
            ("HOME", "/nonexistent-home-lco"),
            ("XDG_DATA_HOME", "/nonexistent-xdg/data"),
            ("XDG_CACHE_HOME", "/nonexistent-xdg/cache"),
        ]));
        assert_eq!(p.data_dir, PathBuf::from("/nonexistent-xdg/data/lutris"));
        assert_eq!(p.cache_dir, PathBuf::from("/nonexistent-xdg/cache/lutris"));
        assert_eq!(
            p.icons_dir,
            PathBuf::from("/nonexistent-xdg/data/icons/hicolor/128x128/apps")
        );
        // relative values are ignored, as the XDG spec says
        let p = LutrisPaths::discover_with(&env(&[
            ("HOME", "/nonexistent-home-lco"),
            ("XDG_DATA_HOME", "relative/dir"),
        ]));
        assert_eq!(
            p.data_dir,
            PathBuf::from("/nonexistent-home-lco/.local/share/lutris")
        );
    }

    #[test]
    fn lutris_conf_overrides_pga_path_and_cache_dir() {
        let t = tempfile::tempdir().unwrap();
        let data = t.path().join("data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(
            data.join("lutris.conf"),
            "[lutris]\nfoo = bar\npga_path = /custom/games.db\ncache_dir = /custom/cache\n[other]\npga_path = /wrong\n",
        )
        .unwrap();
        let s = data.to_str().unwrap().to_owned();
        let p = LutrisPaths::discover_with(&env(&[
            ("HOME", "/nonexistent-home-lco"),
            (ENV_DATA_DIR, &s),
        ]));
        assert_eq!(p.pga_path, PathBuf::from("/custom/games.db"));
        assert_eq!(p.cache_dir, PathBuf::from("/custom/cache"));
        assert_eq!(p.data_dir, data);
    }

    #[test]
    fn config_dir_only_when_it_exists() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().to_str().unwrap().to_owned();
        let p = LutrisPaths::discover_with(&env(&[("HOME", &home)]));
        assert_eq!(p.config_dir, None);
        assert!(
            !t.path().join(".config").exists(),
            "discover created ~/.config"
        );
        std::fs::create_dir_all(t.path().join(".config/lutris")).unwrap();
        std::fs::write(
            t.path().join(".config/lutris/lutris.conf"),
            "[lutris]\npga_path = /from/config/dir.db\n",
        )
        .unwrap();
        let p = LutrisPaths::discover_with(&env(&[("HOME", &home)]));
        assert_eq!(p.config_dir, Some(t.path().join(".config/lutris")));
        assert_eq!(p.pga_path, PathBuf::from("/from/config/dir.db"));
    }

    #[test]
    fn discover_and_use_create_no_lutris_directory() {
        // the whole read path (paths, library, media) against an empty fake home
        let t = tempfile::tempdir().unwrap();
        let home = t.path().to_str().unwrap().to_owned();
        let p = LutrisPaths::discover_with(&env(&[("HOME", &home)]));
        let _ = crate::library::Library::load(&p); // fails: no database, must not create one
        let m = crate::media::Media::new(p.clone());
        let _ = m.cover(&crate::library::Game::fake(1, "X"));
        let leftover: Vec<_> = std::fs::read_dir(t.path()).unwrap().collect();
        assert!(leftover.is_empty(), "something was created: {leftover:?}");
        assert!(!p.pga_path.exists());
    }
}
