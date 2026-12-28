//! Cover, banner and icon path resolution. Nothing is decoded here; each lookup returns
//! the first existing file or `None`.

use crate::library::Game;
use crate::paths::LutrisPaths;
use std::path::PathBuf;

/// Which kind of art to look for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    /// Portrait cover, `coverart/<slug>.{jpg,png,jpeg,webp}`.
    Cover,
    /// Wide banner, `banners/<slug>.{jpg,png}`.
    Banner,
    /// Icon, `icons/hicolor/128x128/apps/lutris_<slug>.png`.
    Icon,
}

/// Resolves art files for games.
#[derive(Debug, Clone)]
pub struct Media {
    paths: LutrisPaths,
}

impl Media {
    /// New resolver over the given Lutris locations.
    pub fn new(paths: LutrisPaths) -> Media {
        Media { paths }
    }

    /// Cover path for `game`, if any file exists.
    pub fn cover(&self, game: &Game) -> Option<PathBuf> {
        self.find(game, MediaKind::Cover)
    }

    /// Banner path for `game`, if any file exists.
    pub fn banner(&self, game: &Game) -> Option<PathBuf> {
        self.find(game, MediaKind::Banner)
    }

    /// Icon path for `game`, if the file exists.
    pub fn icon(&self, game: &Game) -> Option<PathBuf> {
        self.find(game, MediaKind::Icon)
    }

    /// Resolve one kind. Local art first (`coverart/<slug>`, `banners/<slug>`,
    /// `lutris_<slug>` icon; the lutris-steamgrid mod writes into the same two folders).
    /// For Steam games the Lutris service cache is the fallback, keyed by
    /// `service_games.slug` (`Game::service_slug`): covers from `steam/covers`, banners
    /// from `steam/header` (460x215) then `steam/banners` (184x69). Icons have no fallback.
    pub fn find(&self, game: &Game, kind: MediaKind) -> Option<PathBuf> {
        let (dir, stem, exts): (PathBuf, String, &[&str]) = match kind {
            MediaKind::Cover => (
                self.paths.coverart_dir(),
                game.slug.clone(),
                &["jpg", "png", "jpeg", "webp"],
            ),
            MediaKind::Banner => (self.paths.banners_dir(), game.slug.clone(), &["jpg", "png"]),
            MediaKind::Icon => (
                self.paths.icons_dir.clone(),
                format!("lutris_{}", game.slug),
                &["png"],
            ),
        };
        if !game.slug.is_empty()
            && let Some(p) = exts
                .iter()
                .map(|e| dir.join(format!("{stem}.{e}")))
                .find(|p| p.is_file())
        {
            return Some(p);
        }
        if game.service != "steam" || game.service_slug.is_empty() {
            return None;
        }
        let steam = self.paths.cache_dir.join("steam");
        let dirs: &[&str] = match kind {
            MediaKind::Cover => &["covers"],
            MediaKind::Banner => &["header", "banners"],
            MediaKind::Icon => &[],
        };
        dirs.iter()
            .map(|d| steam.join(d).join(format!("{}.jpg", game.service_slug)))
            .find(|p| p.is_file())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(p: &std::path::Path) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"x").unwrap();
    }

    fn steam_game() -> Game {
        let mut g = Game::fake(1, "Half Life");
        g.service = "steam".into();
        g.service_slug = "half-life-svc".into();
        g
    }

    #[test]
    fn local_art_wins_and_extension_order() {
        let t = tempfile::tempdir().unwrap();
        let paths = LutrisPaths::for_data_dir(t.path());
        let g = steam_game();
        touch(&paths.coverart_dir().join("half-life.png"));
        touch(&paths.coverart_dir().join("half-life.webp"));
        touch(&paths.cache_dir.join("steam/covers/half-life-svc.jpg"));
        let m = Media::new(paths.clone());
        assert_eq!(
            m.cover(&g),
            Some(paths.coverart_dir().join("half-life.png"))
        );
    }

    #[test]
    fn steam_fallbacks_use_service_slug() {
        let t = tempfile::tempdir().unwrap();
        let paths = LutrisPaths::for_data_dir(t.path());
        let g = steam_game();
        let m = Media::new(paths.clone());
        assert_eq!(m.cover(&g), None);
        // art cached under the game's own slug must not be picked up
        touch(&paths.cache_dir.join("steam/covers/half-life.jpg"));
        assert_eq!(m.cover(&g), None);
        touch(&paths.cache_dir.join("steam/covers/half-life-svc.jpg"));
        assert_eq!(
            m.cover(&g),
            Some(paths.cache_dir.join("steam/covers/half-life-svc.jpg"))
        );
        touch(&paths.cache_dir.join("steam/banners/half-life-svc.jpg"));
        assert_eq!(
            m.banner(&g),
            Some(paths.cache_dir.join("steam/banners/half-life-svc.jpg"))
        );
        touch(&paths.cache_dir.join("steam/header/half-life-svc.jpg"));
        assert_eq!(
            m.banner(&g),
            Some(paths.cache_dir.join("steam/header/half-life-svc.jpg"))
        );
        assert_eq!(m.icon(&g), None);
    }

    #[test]
    fn non_steam_games_get_no_steam_fallback() {
        let t = tempfile::tempdir().unwrap();
        let paths = LutrisPaths::for_data_dir(t.path());
        let mut g = steam_game();
        g.service = "gog".into();
        touch(&paths.cache_dir.join("steam/covers/half-life-svc.jpg"));
        assert_eq!(Media::new(paths).cover(&g), None);
    }

    #[test]
    fn icon_and_banner_rules() {
        let t = tempfile::tempdir().unwrap();
        let paths = LutrisPaths::for_data_dir(t.path());
        let g = Game::fake(2, "Some Game");
        touch(&paths.icons_dir.join("lutris_some-game.png"));
        touch(&paths.banners_dir().join("some-game.png"));
        let m = Media::new(paths.clone());
        assert_eq!(
            m.icon(&g),
            Some(paths.icons_dir.join("lutris_some-game.png"))
        );
        assert_eq!(
            m.banner(&g),
            Some(paths.banners_dir().join("some-game.png"))
        );
        let mut empty = g.clone();
        empty.slug.clear();
        assert_eq!(m.cover(&empty), None);
    }
}
