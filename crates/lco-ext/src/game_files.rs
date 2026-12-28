//! Protocol 1.3 `game_files` (protocol.md 3.1): the folders of an installed Steam game that a mod manager may change.
//!
//! The host looks the game up in Steam's own files (`libraryfolders.vdf`, `appmanifest_<id>.acf`); the extension never
//! names a path. Everything here reads; nothing is written.

use std::path::{Path, PathBuf};

/// One installed game and the folders around it.
#[derive(Debug, Clone, PartialEq)]
pub struct GameFolder {
    pub appid: u32,
    /// the library's `steamapps/common`: the game and its mods sit in it side by side, so one mount holds both (a hard
    /// link cannot cross two mounts, even of the same disk)
    pub common: PathBuf,
    /// the game's own folder
    pub dir: PathBuf,
    /// `<game folder> Mods`, beside the game; may not exist yet
    pub mods_dir: PathBuf,
    /// Proton's folder for the game (`compatdata/<appid>`), when it has run once
    pub compat: Option<PathBuf>,
    /// Steam's build number of the installed files
    pub build: String,
    /// Steam still has work to do on the files (an update waits or runs, files are missing)
    pub updating: bool,
}

impl GameFolder {
    /// The Windows drive inside [`GameFolder::compat`].
    pub fn prefix(&self) -> Option<PathBuf> {
        self.compat
            .as_ref()
            .map(|c| c.join("pfx"))
            .filter(|p| p.is_dir())
    }

    /// The other games of the library: what the sandbox hides.
    pub fn others(&self) -> Vec<PathBuf> {
        let Ok(rd) = std::fs::read_dir(&self.common) else {
            return Vec::new();
        };
        let mut v: Vec<PathBuf> = rd
            .flatten()
            // `file_type` does not follow links: a link to a folder elsewhere is not one here, and leads nowhere
            // inside the sandbox
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.path())
            .filter(|p| *p != self.dir && *p != self.mods_dir)
            .collect();
        v.sort();
        v
    }
}

/// The values of every `"key" "value"` line of a Steam text file.
fn values<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = String> + 'a {
    text.lines().filter_map(move |l| {
        let mut parts = l.trim().splitn(3, '"');
        parts.next()?;
        let k = parts.next()?;
        if !k.eq_ignore_ascii_case(key) {
            return None;
        }
        let rest = parts.next()?.trim();
        let v = rest.strip_prefix('"')?.strip_suffix('"')?;
        Some(v.replace("\\\\", "\\"))
    })
}

/// A folder name out of a manifest: one plain name, never a path.
fn plain_name(n: &str) -> bool {
    !n.is_empty() && n != "." && n != ".." && !n.contains(['/', '\\', '\0']) && n.trim() == n
}

/// The installed game `appid`, looked for in every library of the Steam folders `roots`.
pub fn find(roots: &[PathBuf], appid: u32) -> Option<GameFolder> {
    let mut libs: Vec<PathBuf> = Vec::new();
    for base in roots {
        libs.push(base.clone());
        let t =
            std::fs::read_to_string(base.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
        libs.extend(values(&t, "path").map(PathBuf::from));
    }
    libs.iter().filter(|l| l.is_absolute()).find_map(|l| {
        let apps = l.join("steamapps").canonicalize().ok()?;
        let t = std::fs::read_to_string(apps.join(format!("appmanifest_{appid}.acf"))).ok()?;
        let name = values(&t, "installdir").next().filter(|n| plain_name(n))?;
        let common = apps.join("common");
        let dir = common.join(&name);
        // a game folder that is a link lives somewhere the mount does not reach
        if !std::fs::symlink_metadata(&dir).ok()?.is_dir() {
            return None;
        }
        let flags: u64 = values(&t, "StateFlags")
            .next()
            .and_then(|f| f.parse().ok())
            .unwrap_or(4);
        let compat = apps.join("compatdata").join(appid.to_string());
        Some(GameFolder {
            appid,
            mods_dir: common.join(format!("{name} Mods")),
            common,
            dir,
            compat: std::fs::symlink_metadata(&compat)
                .is_ok_and(|m| m.is_dir())
                .then_some(compat),
            build: values(&t, "buildid")
                .next()
                .filter(|b| b.len() <= 20 && b.bytes().all(|c| c.is_ascii_digit()))
                .unwrap_or_default(),
            // 4 = fully installed, 64 = the app runs; any other bit is work Steam still has to do
            updating: flags & !(4 | 64) != 0 || flags & 4 == 0,
        })
    })
}

/// Whether a Windows program still runs in `prefix`: its wineserver lives as long as any of them does. The server's
/// working folder is named after the prefix folder's device and inode; its environment names the prefix itself.
pub fn prefix_busy(prefix: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(md) = std::fs::metadata(prefix) else {
        return false;
    };
    let server = format!("server-{:x}-{:x}", md.dev(), md.ino());
    let Ok(rd) = std::fs::read_dir("/proc") else {
        return false;
    };
    rd.flatten().any(|e| {
        let p = e.path();
        if !e
            .file_name()
            .to_string_lossy()
            .bytes()
            .all(|b| b.is_ascii_digit())
        {
            return false;
        }
        let wine =
            std::fs::read_to_string(p.join("comm")).is_ok_and(|c| c.starts_with("wineserver"));
        if !wine {
            return false;
        }
        if std::fs::read_link(p.join("cwd"))
            .is_ok_and(|c| c.file_name().is_some_and(|n| n.to_string_lossy() == server))
        {
            return true;
        }
        std::fs::read(p.join("environ")).is_ok_and(|env| {
            env.split(|b| *b == 0).any(|kv| {
                kv.strip_prefix(b"WINEPREFIX=").is_some_and(|v| {
                    use std::os::unix::ffi::OsStrExt;
                    let v = Path::new(std::ffi::OsStr::from_bytes(v));
                    std::fs::metadata(v).is_ok_and(|m| m.dev() == md.dev() && m.ino() == md.ino())
                })
            })
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acf(name: &str, flags: u32) -> String {
        format!(
            "\"AppState\"\n{{\n\t\"appid\"\t\t\"42\"\n\t\"name\"\t\t\"A Game\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"installdir\"\t\t\"{name}\"\n\t\"buildid\"\t\t\"777\"\n}}\n"
        )
    }

    /// A Steam folder whose library with the game is on "another drive".
    fn steam(root: &Path, name: &str, flags: u32) -> (PathBuf, PathBuf) {
        let (home, lib) = (root.join("steam"), root.join("drive/Steam Library"));
        std::fs::create_dir_all(home.join("steamapps")).unwrap();
        std::fs::create_dir_all(lib.join("steamapps/common")).unwrap();
        std::fs::write(
            home.join("steamapps/libraryfolders.vdf"),
            format!(
                "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
                lib.display()
            ),
        )
        .unwrap();
        std::fs::write(lib.join("steamapps/appmanifest_42.acf"), acf(name, flags)).unwrap();
        (home, lib)
    }

    #[test]
    fn finds_the_game_and_its_neighbours() {
        let t = tempfile::tempdir().unwrap();
        let (home, lib) = steam(t.path(), "A Game", 4);
        let common = lib.join("steamapps/common");
        for d in ["A Game", "A Game Mods", "Other", "Third"] {
            std::fs::create_dir(common.join(d)).unwrap();
        }
        std::os::unix::fs::symlink("/usr", common.join("link")).unwrap();
        std::fs::create_dir_all(lib.join("steamapps/compatdata/42/pfx")).unwrap();
        let g = find(&[home], 42).unwrap();
        let common = common.canonicalize().unwrap();
        assert_eq!(g.dir, common.join("A Game"));
        assert_eq!(g.mods_dir, common.join("A Game Mods"));
        assert_eq!(g.build, "777");
        assert!(!g.updating);
        assert!(g.prefix().unwrap().ends_with("compatdata/42/pfx"));
        assert_eq!(g.others(), vec![common.join("Other"), common.join("Third")]);
        assert!(!prefix_busy(&g.prefix().unwrap()));
    }

    #[test]
    fn a_waiting_update_shows() {
        let t = tempfile::tempdir().unwrap();
        for (flags, up) in [(4, false), (68, false), (6, true), (1026, true), (0, true)] {
            let (home, lib) = steam(t.path(), "G", flags);
            std::fs::create_dir_all(lib.join("steamapps/common/G")).unwrap();
            assert_eq!(find(&[home], 42).unwrap().updating, up, "{flags}");
        }
    }

    #[test]
    fn odd_names_and_missing_folders_are_not_a_game() {
        let t = tempfile::tempdir().unwrap();
        for name in ["..", "a/b", "", "Gone"] {
            let (home, _) = steam(t.path(), name, 4);
            assert_eq!(find(&[home], 42), None, "{name:?}");
        }
        // a link in place of the folder
        let (home, lib) = steam(t.path(), "L", 4);
        std::os::unix::fs::symlink("/usr", lib.join("steamapps/common/L")).unwrap();
        assert_eq!(find(&[home.clone()], 42), None);
        assert_eq!(find(&[home], 43), None);
    }
}
