// SPDX-License-Identifier: GPL-3.0-only
//! What Steam itself knows of a game that is not in the Lutris library: its name (from the
//! `appmanifest_<appid>.acf` of the library folder it is installed in) and its picture (from
//! Steam's own `appcache/librarycache`). Read only; nothing here talks to Steam.

use std::path::{Path, PathBuf};

/// The name of a Steam game whose name is not known: never the appid.
pub const FALLBACK_NAME: &str = "Steam game";

/// Whether `name` is the stand-in of [`FALLBACK_NAME`], not a title.
pub fn is_placeholder(name: &str) -> bool {
    name == FALLBACK_NAME
}

/// The Steam folders under a home directory (the native one, the old symlink, the Flatpak one).
pub fn roots(home: &Path) -> Vec<PathBuf> {
    [
        ".local/share/Steam",
        ".steam/steam",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
    ]
    .iter()
    .map(|r| home.join(r))
    .collect()
}

/// The quoted values of the lines `"key" "value"` of a Valve text file (the key without case).
pub(crate) fn values<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = String> + 'a {
    text.lines().filter_map(move |l| {
        let mut p = l.split('"');
        p.next()?;
        let k = p.next()?;
        p.next()?;
        let v = p.next()?;
        k.eq_ignore_ascii_case(key).then(|| v.replace("\\\\", "\\"))
    })
}

/// Every library folder of the Steam folders `roots`: the folders themselves and the `path`
/// entries of their `steamapps/libraryfolders.vdf`.
pub(crate) fn libraries(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut libs = Vec::new();
    for base in roots {
        let t = std::fs::read_to_string(base.join("steamapps/libraryfolders.vdf"));
        libs.extend(values(&t.unwrap_or_default(), "path").map(PathBuf::from));
        libs.push(base.clone());
    }
    libs
}

/// The `name` of the game `appid` from its manifest, looked for in the libraries of `roots`.
pub fn app_name_in(roots: &[PathBuf], appid: u32) -> Option<String> {
    libraries(roots).iter().find_map(|l| {
        let t =
            std::fs::read_to_string(l.join(format!("steamapps/appmanifest_{appid}.acf"))).ok()?;
        let name = values(&t, "name").next()?;
        let name = name.trim();
        (!name.is_empty()).then(|| name.to_string())
    })
}

/// The Steam folders of `$HOME`.
pub fn home_roots() -> Vec<PathBuf> {
    std::env::var_os("HOME")
        .map(|h| roots(Path::new(&h)))
        .unwrap_or_default()
}

/// [`app_name_in`] for the Steam folders of `$HOME`.
pub fn app_name(appid: u32) -> Option<String> {
    app_name_in(&home_roots(), appid)
}

/// The pictures Steam keeps for a game, best first for a square picture box (the quit confirm
/// crops the middle): the wide header and capsule, then the portrait cover.
const COVER_FILES: [&str; 4] = [
    "header.jpg",
    "library_header.jpg",
    "library_capsule.jpg",
    "library_600x900.jpg",
];

/// The picture Steam cached for the game `appid`, in `roots`. Steam keeps them in
/// `appcache/librarycache/<appid>/`, either directly or one folder down (a hash); an old Steam
/// keeps them flat as `librarycache/<appid>_<file>`.
pub fn cover_in(roots: &[PathBuf], appid: u32) -> Option<PathBuf> {
    cached(roots, appid, &COVER_FILES)
}

/// The upright picture of a game that Steam cached, for a cover: never a wide one.
pub fn upright_in(roots: &[PathBuf], appid: u32) -> Option<PathBuf> {
    cached(roots, appid, &UPRIGHT_FILES)
}

/// The upright ones, the larger one first.
const UPRIGHT_FILES: [&str; 2] = ["library_600x900.jpg", "library_capsule.jpg"];

/// The first of these pictures that Steam has of the game.
fn cached(roots: &[PathBuf], appid: u32, files: &[&str]) -> Option<PathBuf> {
    for file in files {
        for base in roots {
            let cache = base.join("appcache/librarycache");
            let old = cache.join(format!("{appid}_{file}"));
            let dir = cache.join(appid.to_string());
            let direct = dir.join(file);
            if direct.is_file() {
                return Some(direct);
            }
            if old.is_file() {
                return Some(old);
            }
            let Ok(rd) = std::fs::read_dir(&dir) else {
                continue;
            };
            let mut subs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
            subs.sort();
            if let Some(p) = subs.into_iter().map(|d| d.join(file)).find(|p| p.is_file()) {
                return Some(p);
            }
        }
    }
    None
}

/// The appid of a tracker uuid `steam-app-<N>`, the id the tracker gives a Steam game it found
/// without a library entry.
pub fn appid_of_uuid(uuid: &str) -> Option<u32> {
    uuid.strip_prefix("steam-app-")?.parse().ok()
}

/// [`cover_in`] for the Steam folders of `$HOME`.
pub fn cover(appid: u32) -> Option<PathBuf> {
    cover_in(&home_roots(), appid)
}

/// The pictures a card of the guide is made of, from the Steam folders of `$HOME`: a tall one, and the wide one of the game's page.
pub fn card_pictures(appid: u32) -> (Option<PathBuf>, Option<PathBuf>) {
    card_pictures_in(&home_roots(), appid)
}

fn card_pictures_in(roots: &[PathBuf], appid: u32) -> (Option<PathBuf>, Option<PathBuf>) {
    let wide = ["library_hero.jpg", "library_header.jpg", "header.jpg"];
    (
        upright_in(roots, appid).or_else(|| cover_in(roots, appid)),
        cached(roots, appid, &wide),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> (tempfile::TempDir, Vec<PathBuf>) {
        let d = tempfile::tempdir().unwrap();
        let steam = d.path().join("Steam");
        let other = d.path().join("games/SteamLibrary");
        std::fs::create_dir_all(steam.join("steamapps")).unwrap();
        std::fs::create_dir_all(other.join("steamapps")).unwrap();
        std::fs::write(
            steam.join("steamapps/libraryfolders.vdf"),
            format!(
                "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
                steam.display(),
                other.display()
            ),
        )
        .unwrap();
        std::fs::write(
            steam.join("steamapps/appmanifest_620.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"620\"\n\t\"name\"\t\t\"Portal 2\"\n\t\"installdir\"\t\t\"Portal 2\"\n}\n",
        )
        .unwrap();
        // the second library holds a game whose name has a quote-free punctuation and is empty in another
        std::fs::write(
            other.join("steamapps/appmanifest_1091500.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"1091500\"\n\t\"Name\"\t\t\"Cyberpunk 2077\"\n}\n",
        )
        .unwrap();
        std::fs::write(
            other.join("steamapps/appmanifest_7.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"7\"\n\t\"name\"\t\t\"  \"\n}\n",
        )
        .unwrap();
        (d, vec![steam])
    }

    #[test]
    fn the_name_comes_from_the_manifest_in_any_library_folder() {
        let (_d, roots) = world();
        assert_eq!(app_name_in(&roots, 620).as_deref(), Some("Portal 2"));
        assert_eq!(
            app_name_in(&roots, 1091500).as_deref(),
            Some("Cyberpunk 2077")
        );
    }

    #[test]
    fn no_manifest_or_an_empty_name_is_none() {
        let (_d, roots) = world();
        assert_eq!(app_name_in(&roots, 999), None);
        assert_eq!(app_name_in(&roots, 7), None);
        assert_eq!(app_name_in(&[], 620), None);
        assert_eq!(
            app_name_in(&[PathBuf::from("/nonexistent/steam")], 620),
            None
        );
    }

    #[test]
    fn the_cover_is_the_wide_header_then_the_portrait_in_any_layout() {
        let (_d, roots) = world();
        let lc = roots[0].join("appcache/librarycache");
        assert_eq!(cover_in(&roots, 620), None);
        std::fs::create_dir_all(lc.join("620")).unwrap();
        std::fs::write(lc.join("620/library_600x900.jpg"), b"p").unwrap();
        assert_eq!(
            cover_in(&roots, 620),
            Some(lc.join("620/library_600x900.jpg"))
        );
        std::fs::write(lc.join("620/header.jpg"), b"h").unwrap();
        assert_eq!(cover_in(&roots, 620), Some(lc.join("620/header.jpg")));
        // the newer layout: a hash folder, the wide picture before the portrait
        std::fs::create_dir_all(lc.join("10/abc123")).unwrap();
        std::fs::write(lc.join("10/abc123/library_header.jpg"), b"h").unwrap();
        std::fs::write(lc.join("10/library_600x900.jpg"), b"p").unwrap();
        assert_eq!(
            cover_in(&roots, 10),
            Some(lc.join("10/abc123/library_header.jpg"))
        );
        // only the portrait one folder down
        std::fs::create_dir_all(lc.join("11/f00")).unwrap();
        std::fs::write(lc.join("11/f00/library_600x900.jpg"), b"p").unwrap();
        assert_eq!(
            cover_in(&roots, 11),
            Some(lc.join("11/f00/library_600x900.jpg"))
        );
        // the old layout: flat files named by the appid
        std::fs::write(lc.join("12_library_600x900.jpg"), b"p").unwrap();
        assert_eq!(
            cover_in(&roots, 12),
            Some(lc.join("12_library_600x900.jpg"))
        );
        std::fs::write(lc.join("12_header.jpg"), b"h").unwrap();
        assert_eq!(cover_in(&roots, 12), Some(lc.join("12_header.jpg")));
        // another game's folder is not this one's
        assert_eq!(cover_in(&roots, 1), None);
        // a card has a tall one and a wide one
        std::fs::write(lc.join("10/library_hero.jpg"), b"w").unwrap();
        assert_eq!(
            card_pictures_in(&roots, 10),
            (
                Some(lc.join("10/library_600x900.jpg")),
                Some(lc.join("10/library_hero.jpg"))
            )
        );
        assert_eq!(card_pictures_in(&roots, 1), (None, None));
    }

    #[test]
    fn the_appid_comes_out_of_a_steam_uuid() {
        assert_eq!(appid_of_uuid("steam-app-620"), Some(620));
        assert_eq!(appid_of_uuid("steam-app-"), None);
        assert_eq!(appid_of_uuid("5b0a-uuid"), None);
        assert_eq!(appid_of_uuid("7"), None);
    }

    #[test]
    fn the_fallback_is_not_an_appid() {
        assert!(is_placeholder(FALLBACK_NAME));
        assert!(!is_placeholder("Portal 2"));
        assert!(!FALLBACK_NAME.chars().any(|c| c.is_ascii_digit()));
    }
}
