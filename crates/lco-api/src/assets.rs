//! `Lco.asset(slot)` and `Lco.icon(name)`: art lookup for themes. Order for assets: the user's
//! `user-assets/<theme>/`, the theme's own `assets/`, the extends chain, then a placeholder. All
//! lookups are confined to those folders (no `..`, no absolute paths, no symlink out), so a
//! theme cannot read arbitrary files through this callback.

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

/// What the wiring asks for art.
pub trait AssetResolver {
    /// Theme art by slot name (`logo`, `backgrounds/home`). Never fails: a placeholder if absent.
    fn asset(&self, slot: &str) -> Image;
    /// Built-in or theme icon by name. Never fails.
    fn icon(&self, name: &str) -> Image;
    /// 1.9: whose file stands behind a slot: "user", "theme" or "" (there is none: `asset` gives the placeholder).
    fn source(&self, _slot: &str) -> &'static str {
        ""
    }
}

/// Extensions tried, in order.
const EXTS: &[&str] = &["png", "svg", "webp", "jpg", "jpeg"];

/// A neutral 16x16 checker so a missing slot is visible but harmless.
pub fn placeholder() -> Image {
    let mut b = SharedPixelBuffer::<Rgba8Pixel>::new(16, 16);
    for (i, p) in b.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (i % 16, i / 16);
        let on = (x / 4 + y / 4) % 2 == 0;
        *p = if on {
            Rgba8Pixel {
                r: 90,
                g: 90,
                b: 100,
                a: 255,
            }
        } else {
            Rgba8Pixel {
                r: 60,
                g: 60,
                b: 70,
                a: 255,
            }
        };
    }
    Image::from_rgba8(b)
}

/// Is `name` a safe relative slot name (letters, digits, `-_./`, no `..`, not absolute)?
pub fn safe_slot(name: &str) -> bool {
    if name.is_empty() || name.len() > 128 || name.starts_with('/') || name.starts_with('.') {
        return false;
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/'))
    {
        return false;
    }
    Path::new(name)
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
}

/// The resolver for one shown theme: `user-assets/<id>/` first (the user's own art), then the
/// `assets/` folder of the theme and of each theme it extends, in chain order. Icons: the
/// `icons/` folders of the chain, then the built-in set in `builtin_icons`.
pub fn assets_for(
    user_assets: Option<&Path>,
    theme_id: &str,
    chain_dirs: &[PathBuf],
    builtin_icons: Option<&Path>,
) -> FsAssets {
    let mut assets: Vec<PathBuf> = Vec::new();
    let mut user = 0;
    if safe_slot(theme_id)
        && let Some(u) = user_assets
    {
        assets.push(u.join(theme_id));
        user = 1;
    }
    assets.extend(chain_dirs.iter().map(|d| d.join("assets")));
    let mut icons: Vec<PathBuf> = chain_dirs.iter().map(|d| d.join("icons")).collect();
    icons.extend(builtin_icons.map(Path::to_path_buf));
    FsAssets::new(assets, icons).with_user_dirs(user)
}

/// Resolves from folders on disk.
pub struct FsAssets {
    asset_dirs: Vec<PathBuf>,
    /// how many of the first `asset_dirs` are the user's own
    user_dirs: usize,
    icon_dirs: Vec<PathBuf>,
    /// 1.7: where Lutris keeps the one-colour emblems of its runners (`<id>-symbolic.svg`)
    emblems: Option<PathBuf>,
    cache: RefCell<HashMap<(bool, String), Image>>,
}

impl FsAssets {
    /// `asset_dirs` in lookup order (user-assets first), `icon_dirs` likewise (theme icons, then
    /// the built-in set).
    pub fn new(asset_dirs: Vec<PathBuf>, icon_dirs: Vec<PathBuf>) -> FsAssets {
        FsAssets {
            asset_dirs,
            user_dirs: 0,
            icon_dirs,
            emblems: None,
            cache: RefCell::new(HashMap::new()),
        }
    }

    /// The first `n` asset folders are the user's own (`Lco.asset-source` says "user" for a file found there).
    pub fn with_user_dirs(mut self, n: usize) -> FsAssets {
        self.user_dirs = n;
        self
    }

    /// 1.7: `icon("source-<runner>")` that no icon folder has is the runner's one-colour emblem
    /// from this folder (Lutris' `runtime/icons/hicolor/symbolic/apps`), else an empty image.
    pub fn with_emblems(mut self, dir: Option<PathBuf>) -> FsAssets {
        self.emblems = dir;
        self
    }

    /// The runner's emblem, read from the user's own Lutris (never shipped).
    fn emblem(&self, name: &str) -> Option<Image> {
        let id = name.strip_prefix("source-")?;
        if id.is_empty()
            || id.len() > 64
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return None;
        }
        let p = self.emblems.as_ref()?.join(format!("{id}-symbolic.svg"));
        p.is_file()
            .then(|| Image::load_from_path(&p).ok())
            .flatten()
    }

    /// Every existing, confined file for `slot`, in lookup order.
    fn candidates(dirs: &[PathBuf], slot: &str) -> Vec<PathBuf> {
        let mut out = Vec::new();
        if !safe_slot(slot) {
            return out;
        }
        for dir in dirs {
            let Ok(root) = dir.canonicalize() else {
                continue;
            };
            for ext in EXTS {
                let cand = root.join(format!("{slot}.{ext}"));
                // canonicalising also resolves symlinks: the result must still be inside root
                if let Ok(real) = cand.canonicalize()
                    && real.starts_with(&root)
                    && real.is_file()
                {
                    out.push(real);
                }
            }
        }
        out
    }

    fn lookup(&self, icon: bool, name: &str) -> Image {
        if let Some(i) = self.cache.borrow().get(&(icon, name.to_string())) {
            return i.clone();
        }
        let dirs = if icon {
            &self.icon_dirs
        } else {
            &self.asset_dirs
        };
        // a file that does not decode is logged and skipped: the next candidate (another
        // extension, the theme's own file under a broken user file) still gets its turn
        let img = Self::candidates(dirs, name)
            .into_iter()
            .find_map(|p| match Image::load_from_path(&p) {
                Ok(i) => Some(i),
                Err(_) => {
                    tracing::warn!("asset {} does not decode, trying the next one", p.display());
                    None
                }
            })
            .or_else(|| icon.then(|| self.emblem(name)).flatten())
            .unwrap_or_else(|| {
                // 1.7: a source without an emblem is no image, so a theme can draw its name
                if icon && name.starts_with("source-") {
                    Image::default()
                } else {
                    placeholder()
                }
            });
        let mut c = self.cache.borrow_mut();
        if c.len() > 512 {
            c.clear();
        }
        c.insert((icon, name.to_string()), img.clone());
        img
    }

    /// Forget cached images (live reload).
    #[cfg(any(test, feature = "test-support"))]
    pub fn clear(&self) {
        self.cache.borrow_mut().clear();
    }
}

impl AssetResolver for FsAssets {
    fn asset(&self, slot: &str) -> Image {
        self.lookup(false, slot)
    }
    fn icon(&self, name: &str) -> Image {
        self.lookup(true, name)
    }
    fn source(&self, slot: &str) -> &'static str {
        for (i, dir) in self.asset_dirs.iter().enumerate() {
            if !Self::candidates(std::slice::from_ref(dir), slot).is_empty() {
                return if i < self.user_dirs { "user" } else { "theme" };
            }
        }
        ""
    }
}

/// Always the placeholder (tests, safe mode).
pub struct NoAssets;
impl AssetResolver for NoAssets {
    fn asset(&self, _: &str) -> Image {
        placeholder()
    }
    fn icon(&self, _: &str) -> Image {
        placeholder()
    }
}

#[cfg(test)]
#[path = "assets_tests.rs"]
mod tests;
