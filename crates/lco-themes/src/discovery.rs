//! Where themes live (spec 3.1) and finding one by id.

use crate::diag::{Diagnostic, code};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Origin {
    /// shipped, read-only (`/usr/share/lutris-console/themes`, or the repo `themes/` in development)
    Builtin,
    /// `~/.local/share/lutris-console/themes`
    User,
    /// `$LCO_THEMES_DIR` (a colon list), `--theme-dev`, tests
    Extra,
}

#[derive(Debug, Clone)]
pub struct Located {
    pub id: String,
    pub dir: PathBuf,
    pub origin: Origin,
}

#[derive(Debug, Clone)]
pub struct ThemeRoots {
    /// built-in folders; the shipped library `lco/` lives in one of them
    pub builtin: Vec<PathBuf>,
    pub user: Option<PathBuf>,
    pub extra: Vec<PathBuf>,
    /// the shipped library (`@lco/api.slint` ...); default `<builtin>/lco`
    pub lib_dir: PathBuf,
    /// a theme that backs every other one as the implicit last link of the `extends` chain. Empty (the
    /// default since the old themes were deleted 2026-12-19): there is none, a theme stands on its own
    /// and on the library `lco/`. `--base` of `lco-theme` sets one.
    pub base_id: String,
    /// `~/.config/lutris-console/themes` (per-theme user settings)
    pub config_dir: Option<PathBuf>,
}

impl ThemeRoots {
    /// Explicit roots (tests and `--root`). `lib_dir` defaults to `<first builtin>/lco`.
    pub fn new(builtin: Vec<PathBuf>) -> Self {
        let lib_dir = builtin.first().map(|b| b.join("lco")).unwrap_or_default();
        ThemeRoots {
            builtin,
            user: None,
            extra: vec![],
            lib_dir,
            base_id: String::new(),
            config_dir: None,
        }
    }

    /// Defaults from the environment: `$LCO_BUILTIN_THEMES`, else the repo `themes/` when running
    /// from a source checkout, else the system package's `share/lutris-console/themes`; the user folder under
    /// `$XDG_DATA_HOME`; `$LCO_THEMES_DIR` as extra folders.
    pub fn from_env() -> Self {
        let mut builtin: Vec<PathBuf> = vec![];
        if let Some(p) = std::env::var_os("LCO_BUILTIN_THEMES") {
            builtin.push(PathBuf::from(p));
        } else {
            // the source checkout is only searched by debug builds or when asked for with
            // `LCO_USE_SOURCE_THEMES=1`; an installed binary reads its package's themes and shipped-themes
            if cfg!(debug_assertions) || std::env::var_os("LCO_USE_SOURCE_THEMES").is_some() {
                let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes");
                if repo.join("lco/api.slint").exists() {
                    builtin.push(repo.canonicalize().unwrap_or(repo));
                }
            }
            // a newer version of one that comes with Foyer, updated on its own (docs/components.md)
            if builtin.is_empty() {
                builtin.extend(["lumen", "iris"].into_iter().filter_map(|id| {
                    let dir = lco_base::parts::folder(id, id)?;
                    Some(dir.parent()?.to_path_buf())
                }));
            }
            // the package this program came with (none for a user install, which has its own library)
            builtin.extend(lco_base::installed::share("themes"));
            // `scripts/install.sh` puts the shipped themes here (a per-user install has no /usr/share)
            if let Some(d) = std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            {
                builtin.push(d.join("lutris-console/shipped-themes"));
            }
        }
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let data = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home.as_ref().map(|h| h.join(".local/share")));
        let conf = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| home.as_ref().map(|h| h.join(".config")));
        let extra = std::env::var("LCO_THEMES_DIR")
            .map(|v| {
                v.split(':')
                    .filter(|s| !s.is_empty())
                    .map(PathBuf::from)
                    .collect()
            })
            .unwrap_or_default();
        let lib_dir = builtin
            .iter()
            .map(|b| b.join("lco"))
            .find(|p| p.join("api.slint").exists())
            .unwrap_or_else(|| builtin.first().map(|b| b.join("lco")).unwrap_or_default());
        ThemeRoots {
            builtin,
            user: data.map(|d| d.join("lutris-console/themes")),
            extra,
            lib_dir,
            base_id: String::new(),
            config_dir: conf.map(|c| c.join("lutris-console/themes")),
        }
    }

    pub fn with_user(mut self, user: PathBuf) -> Self {
        self.user = Some(user);
        self
    }
    pub fn with_extra(mut self, dir: PathBuf) -> Self {
        if !self.extra.contains(&dir) {
            self.extra.push(dir);
        }
        self
    }
    pub fn with_config(mut self, dir: PathBuf) -> Self {
        self.config_dir = Some(dir);
        self
    }

    pub fn api_slint(&self) -> PathBuf {
        self.lib_dir.join("api.slint")
    }

    /// Search order for one id: extra folders, then the user folder, then built-in ones.
    fn search(&self) -> Vec<(PathBuf, Origin)> {
        let mut v: Vec<(PathBuf, Origin)> = self
            .extra
            .iter()
            .map(|p| (p.clone(), Origin::Extra))
            .collect();
        if let Some(u) = &self.user {
            v.push((u.clone(), Origin::User));
        }
        v.extend(self.builtin.iter().map(|p| (p.clone(), Origin::Builtin)));
        v
    }

    /// True for a set `base_id` and every id that ships in a built-in folder. Such an id is only ever
    /// resolved from the built-in folders: a user or extra folder with the same name is ignored,
    /// so start-up, "Use default" and `extends` always reach the read-only copy.
    pub fn is_reserved(&self, id: &str) -> bool {
        (!self.base_id.is_empty() && id == self.base_id)
            || self
                .builtin
                .iter()
                .any(|b| b.join(id).join("theme.toml").is_file())
    }

    /// The folder for `id` (first match wins) or `None`.
    pub fn locate(&self, id: &str) -> Option<Located> {
        if id.is_empty() || id.contains(['/', '\\']) || id.starts_with('.') {
            return None;
        }
        let reserved = self.is_reserved(id);
        for (root, origin) in self.search() {
            if reserved && origin != Origin::Builtin {
                continue;
            }
            let dir = root.join(id);
            if dir.join("theme.toml").is_file() {
                return Some(Located {
                    id: id.to_string(),
                    dir,
                    origin,
                });
            }
        }
        None
    }

    /// Every theme folder, one per id (the winner), with an `id-duplicate` warning for the losers.
    /// Folders without theme.toml and names starting with `_` or `.` are skipped.
    pub fn list(&self) -> (Vec<Located>, Vec<Diagnostic>) {
        let mut seen: Vec<Located> = vec![];
        let mut diags = vec![];
        for (root, origin) in self.search() {
            let Ok(rd) = std::fs::read_dir(&root) else {
                continue;
            };
            let mut names: Vec<String> = rd
                .flatten()
                .filter(|e| e.path().join("theme.toml").is_file())
                .filter_map(|e| e.file_name().into_string().ok())
                .collect();
            names.sort();
            for name in names {
                if name.starts_with('_') || name.starts_with('.') {
                    continue;
                }
                let dir = root.join(&name);
                if origin != Origin::Builtin && self.is_reserved(&name) {
                    diags.push(Diagnostic::warning(
                        code::ID_DUPLICATE,
                        &name,
                        format!(
                            "{} uses the id of a built-in theme and is ignored",
                            dir.display()
                        ),
                    ));
                    continue;
                }
                if let Some(w) = seen.iter().find(|l| l.id == name) {
                    // (its newer version, or the package and the home folder both have it: that is no mistake of the user's)
                    if w.origin == Origin::Builtin && origin == Origin::Builtin {
                        continue;
                    }
                    diags.push(Diagnostic::warning(
                        code::ID_DUPLICATE,
                        &name,
                        format!(
                            "{name} exists in {} and {}; {} wins",
                            w.dir.display(),
                            dir.display(),
                            w.dir.display()
                        ),
                    ));
                    continue;
                }
                seen.push(Located {
                    id: name,
                    dir,
                    origin,
                });
            }
        }
        (seen, diags)
    }
}
