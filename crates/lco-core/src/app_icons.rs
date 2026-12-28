//! The icon the user's desktop has for a program, by the freedesktop Icon Theme Specification: the user's icon theme, the themes it
//! inherits, then hicolor, then the pixmaps folders. Of one name in one theme a vector picture wins, else the size nearest to 256
//! from above, else the largest below. Plain file reading with the folders passed in; no toolkit.

use std::collections::{HashSet, VecDeque};
use std::path::{Component, Path, PathBuf};

/// The picture size a tile is drawn from.
const WANTED: u32 = 256;

/// Where icons lie, most important first.
#[derive(Debug, Default, Clone)]
pub struct Dirs {
    /// folders that hold icon themes (`.../icons`)
    pub icons: Vec<PathBuf>,
    /// folders with pictures of no theme
    pub pixmaps: Vec<PathBuf>,
}

/// The folders of a session: `data_home` (`$XDG_DATA_HOME`), `~/.icons`, each of `data_dirs` (`$XDG_DATA_DIRS`) and what flatpak
/// exports.
pub fn dirs(home: &Path, data_home: Option<&str>, data_dirs: Option<&str>) -> Dirs {
    let data_home = data_home
        .filter(|d| d.starts_with('/'))
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share"));
    let mut system: Vec<PathBuf> = data_dirs
        .unwrap_or("")
        .split(':')
        .filter(|d| d.starts_with('/'))
        .map(PathBuf::from)
        .collect();
    if system.is_empty() {
        system = ["/usr/local/share", "/usr/share"].map(PathBuf::from).into();
    }
    let mut icons = vec![data_home.join("icons"), home.join(".icons")];
    icons.extend(system.iter().map(|d| d.join("icons")));
    icons.push("/var/lib/flatpak/exports/share/icons".into());
    icons.push(home.join(".local/share/flatpak/exports/share/icons"));
    let mut pixmaps: Vec<PathBuf> = system.iter().map(|d| d.join("pixmaps")).collect();
    pixmaps.push("/usr/share/pixmaps".into());
    let mut seen = HashSet::new();
    icons.retain(|d| seen.insert(d.clone()));
    pixmaps.retain(|d| seen.insert(d.clone()));
    Dirs { icons, pixmaps }
}

/// The names a program's icon goes by, best first, for the ids of channel items that are a program.
pub fn names(item: &str) -> &'static [&'static str] {
    match item {
        "app:browser" => &["brave-browser", "brave-desktop", "brave"],
        // never youtube-music or a downloader: another program
        "app:youtube" => &["youtube", "com.google.YouTube"],
        "spotify" => &["spotify", "com.spotify.Client", "spotify-client"],
        _ => &[],
    }
}

/// `key`'s value in `[section]` of an ini file.
fn ini<'a>(text: &'a str, section: &str, key: &str) -> Option<&'a str> {
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            inside = name == section;
        } else if inside
            && let Some((k, v)) = line.split_once('=')
            && k.trim() == key
        {
            return Some(v.trim()).filter(|v| !v.is_empty());
        }
    }
    None
}

/// The icon theme KDE has set in `config` (`~/.config`): what the user chose, else what their global theme brought. `None`: hicolor.
pub fn chosen_theme(config: &Path) -> Option<String> {
    ["kdeglobals", "kdedefaults/kdeglobals"]
        .iter()
        .find_map(|f| {
            let text = std::fs::read_to_string(config.join(f)).ok()?;
            ini(&text, "Icons", "Theme").map(str::to_owned)
        })
}

struct Folder {
    path: String,
    /// size times scale
    pixels: u32,
}

/// The icon folders and parents of one theme, from the first `index.theme` there is. `None`: no such theme.
fn index(dirs: &Dirs, theme: &str) -> Option<(Vec<Folder>, Vec<String>)> {
    let text = dirs
        .icons
        .iter()
        .find_map(|d| std::fs::read_to_string(d.join(theme).join("index.theme")).ok())?;
    let list = |key: &str| {
        ini(&text, "Icon Theme", key)
            .unwrap_or("")
            .split(',')
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let mut folders = list("Directories");
    folders.extend(list("ScaledDirectories"));
    let folders = folders
        .into_iter()
        // a folder of the theme, never a way out of it
        .filter(|p| {
            Path::new(p)
                .components()
                .all(|c| matches!(c, Component::Normal(_)))
        })
        .map(|path| {
            let number = |key: &str| ini(&text, &path, key).and_then(|v| v.parse::<u32>().ok());
            let pixels = number("Size").unwrap_or(0) * number("Scale").unwrap_or(1);
            Folder { path, pixels }
        })
        .collect();
    Some((folders, list("Inherits")))
}

/// Smaller is better: a vector picture, then a size from 256 up, then a smaller one.
fn rank(vector: bool, pixels: u32) -> (u8, u32) {
    if vector {
        (0, u32::MAX - pixels)
    } else if pixels >= WANTED {
        (1, pixels - WANTED)
    } else {
        (2, WANTED - pixels)
    }
}

/// A folder of that name, a link to nothing or a file that cannot be opened is no picture.
fn readable(file: &Path) -> bool {
    file.is_file() && std::fs::File::open(file).is_ok()
}

fn in_theme(dirs: &Dirs, theme: &str, folders: &[Folder], names: &[&str]) -> Option<PathBuf> {
    let roots: Vec<PathBuf> = dirs
        .icons
        .iter()
        .map(|d| d.join(theme))
        .filter(|d| d.is_dir())
        .collect();
    for name in names {
        let mut best: Option<((u8, u32), PathBuf)> = None;
        for f in folders {
            for root in &roots {
                let folder = root.join(&f.path);
                for (ext, vector) in [("svg", true), ("png", false)] {
                    let r = rank(vector, f.pixels);
                    if best.as_ref().is_some_and(|b| b.0 <= r) {
                        continue;
                    }
                    let file = folder.join(format!("{name}.{ext}"));
                    if readable(&file) {
                        best = Some((r, file));
                    }
                }
            }
        }
        if let Some((_, file)) = best {
            return Some(file);
        }
    }
    None
}

/// The picture of the first of `names` that the icon theme `theme` (or a theme it inherits, or hicolor, or a pixmaps folder) has.
pub fn find(dirs: &Dirs, theme: Option<&str>, names: &[&str]) -> Option<PathBuf> {
    if names.is_empty() {
        return None;
    }
    let mut queue: VecDeque<String> = theme.iter().map(|t| (*t).to_owned()).collect();
    let mut seen: HashSet<String> = HashSet::from(["hicolor".to_owned()]);
    let mut last = false;
    loop {
        let name = match queue.pop_front() {
            Some(t) if !seen.insert(t.clone()) && !(last && t == "hicolor") => continue,
            Some(t) => t,
            None if !last => {
                last = true;
                queue.push_back("hicolor".into());
                continue;
            }
            None => break,
        };
        // a theme's name is one folder, never a path
        if name.contains('/') || name.starts_with('.') {
            continue;
        }
        if let Some((folders, parents)) = index(dirs, &name) {
            if let Some(file) = in_theme(dirs, &name, &folders, names) {
                return Some(file);
            }
            // a parent's own parents come before the next parent
            if !last {
                for p in parents.into_iter().rev() {
                    queue.push_front(p);
                }
            }
        }
    }
    names.iter().find_map(|n| {
        dirs.pixmaps
            .iter()
            .flat_map(|d| ["svg", "png"].map(|e| d.join(format!("{n}.{e}"))))
            .find(|f| readable(f))
    })
}

#[cfg(test)]
#[path = "app_icons_tests.rs"]
mod tests;
