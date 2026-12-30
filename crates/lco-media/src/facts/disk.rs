//! Where a game lies and how much room it takes. SPDX-License-Identifier: GPL-3.0-only
use super::sources::appid;
use lco_ext::metadata::{DISK_SCAN_MAX_ENTRIES, dir_size};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

/// What Lutris says of a game's place.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Place {
    pub key: String,
    pub runner: String,
    pub service: String,
    pub appid: String,
    pub dir: String,
    pub config: String,
}

/// The folders that are asked.
#[derive(Debug, Clone, Default)]
pub struct Roots {
    pub home: PathBuf,
    /// Lutris' own files of the games
    pub configs: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    pub bytes: u64,
    /// it is at least that much
    pub part: bool,
}

/// The values of the `game:` part of one of Lutris' files: what a console needs of YAML.
pub fn game_part(t: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    let mut inside = false;
    let mut depth = 0;
    for l in t.lines() {
        let l = l.trim_end();
        if l.is_empty() {
            continue;
        }
        let d = l.len() - l.trim_start().len();
        if d == 0 {
            inside = l == "game:";
            depth = 0;
            continue;
        }
        if !inside || l.trim_start().starts_with('#') {
            continue;
        }
        if depth == 0 {
            depth = d;
        }
        if d == depth {
            let Some((k, v)) = l.trim_start().split_once(':') else {
                continue;
            };
            // an item of a list is not a value of the part
            if !k.starts_with('-') && (v.is_empty() || v.starts_with(' ')) {
                out.push((k.trim().into(), v.trim_start().into()));
            }
        } else if d > depth
            && let Some((_, v)) = out.last_mut()
            && !v.is_empty()
        {
            // a long value goes on in the next line
            let more = l.trim_start();
            if v.starts_with('"') && v.ends_with('\\') {
                v.pop();
                v.push_str(more);
            } else {
                v.push(' ');
                v.push_str(more);
            }
        }
    }
    for (_, v) in &mut out {
        *v = scalar(v);
    }
    out
}

fn scalar(v: &str) -> String {
    if let Some(s) = v.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
        return s.replace("''", "'");
    }
    let Some(s) = v.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
        return v.to_string();
    };
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let hex = |it: &mut std::str::Chars, n: usize| {
            let h: String = it.take(n).collect();
            u32::from_str_radix(&h, 16).ok().and_then(char::from_u32)
        };
        match it.next() {
            Some('x') => out.extend(hex(&mut it, 2)),
            Some('u') => out.extend(hex(&mut it, 4)),
            Some('U') => out.extend(hex(&mut it, 8)),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(c) => out.push(c),
            None => {}
        }
    }
    out
}

/// The values of the `game:` part of Lutris' file of the game.
pub(crate) fn lutris_part(p: &Place, r: &Roots) -> Vec<(String, String)> {
    if p.config.is_empty() || p.config.contains(['/', '\\']) {
        return vec![];
    }
    let t = std::fs::read_to_string(r.configs.join(format!("{}.yml", p.config)));
    game_part(&t.unwrap_or_default())
}

pub(crate) fn number(t: &str) -> Option<u64> {
    t.trim()
        .trim_matches(['\'', '"'])
        .parse()
        .ok()
        .filter(|n| *n > 0)
}

/// Steam's number of the game; a game Steam only starts (it was added there by hand) has a long one in Lutris' file.
pub(crate) fn steam_number(p: &Place, r: &Roots) -> Option<u64> {
    if p.runner != "steam" && p.service != "steam" {
        return None;
    }
    number(&p.appid).or_else(|| {
        let part = lutris_part(p, r);
        part.iter()
            .find(|x| x.0 == "appid")
            .and_then(|x| number(&x.1))
    })
}

/// The number its folders in Steam go by: of a long one that is the upper half.
pub(crate) fn steam_short(p: &Place, r: &Roots) -> Option<u32> {
    let n = steam_number(p, r)?;
    u32::try_from(n).or_else(|_| u32::try_from(n >> 32)).ok()
}

/// The program (or the one file) of a game, as Lutris' file of it says.
pub fn program(p: &Place, r: &Roots) -> Option<PathBuf> {
    let part = lutris_part(p, r);
    let of = |k: &str| part.iter().find(|x| x.0 == k).map(|x| x.1.as_str());
    let home = |v: &str| match v.strip_prefix("~/") {
        Some(x) => r.home.join(x),
        None => PathBuf::from(v),
    };
    // what an installer left unfilled is no path
    let real = |v: &&str| !v.is_empty() && !v.contains('$') && !v.contains("_xXx_");
    let exe = of("exe")
        .filter(real)
        .or_else(|| of("main_file").filter(real))
        .map(home)?;
    let exe = if exe.is_absolute() {
        exe
    } else {
        let base = of("working_dir")
            .filter(real)
            .map(home)
            .or_else(|| (!p.dir.is_empty()).then(|| PathBuf::from(&p.dir)))?;
        base.join(exe)
    };
    (exe.is_absolute() && !exe.components().any(|c| c == Component::ParentDir)).then_some(exe)
}

/// Folders that hold more than one thing by what they are.
fn shared(d: &Path, home: &Path) -> bool {
    let n = d.components().count();
    if n <= 2 || home.starts_with(d) || d.parent() == Some(home) {
        return true;
    }
    if (d.starts_with("/mnt") || d.starts_with("/media") || d.starts_with("/run/media")) && n <= 3 {
        return true;
    }
    let name = d
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    matches!(
        name.as_str(),
        "games"
            | "downloads"
            | "desktop"
            | "documents"
            | "storage"
            | "roms"
            | "common"
            | "steamapps"
            | "prefixes"
            | "share"
            | ".local"
            | "drive_c"
            | "program files"
            | "program files (x86)"
    )
}

/// The folder that is the game's: the one nearest the top that holds no other game in another folder of it.
pub fn folder(exe: &Path, others: &[PathBuf], home: &Path) -> Option<PathBuf> {
    for sys in [
        "/usr", "/bin", "/sbin", "/lib", "/etc", "/var", "/app", "/proc", "/sys", "/dev",
    ] {
        if exe.starts_with(sys) {
            return None;
        }
    }
    let up: Vec<&Path> = exe.ancestors().skip(1).collect();
    for d in up.iter().rev() {
        let next = |p: &Path| {
            let mut c = p.strip_prefix(d).ok()?.components();
            let first = c.next()?.as_os_str().to_owned();
            // a file right in it belongs to whatever the folder is
            c.next().map(|_| first)
        };
        let mine = next(exe);
        let many = mine.is_some()
            && others
                .iter()
                .filter_map(|o| next(o))
                .any(|o| Some(&o) != mine.as_ref());
        if !many && !shared(d, home) {
            return Some(d.to_path_buf());
        }
    }
    None
}

pub(crate) fn quoted<'a>(t: &'a str, key: &str) -> impl Iterator<Item = &'a str> {
    let key = key.to_lowercase();
    t.lines().filter_map(move |l| {
        let mut p = l.split('"');
        p.next()?;
        let k = p.next()?;
        p.next()?;
        let v = p.next()?;
        (k.to_lowercase() == key).then_some(v)
    })
}

/// What Steam wrote of a game of its own.
fn steam(id: &str, home: &Path) -> Option<Size> {
    let mut libs: Vec<PathBuf> = vec![];
    for base in [
        ".steam/steam",
        ".local/share/Steam",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
    ] {
        let base = home.join(base);
        let t = std::fs::read_to_string(base.join("steamapps/libraryfolders.vdf"));
        libs.extend(
            quoted(&t.unwrap_or_default(), "path").map(|p| PathBuf::from(p.replace("\\\\", "\\"))),
        );
        libs.push(base);
    }
    libs.iter().find_map(|l| {
        let f = l.join(format!("steamapps/appmanifest_{id}.acf"));
        let t = std::fs::read_to_string(f).ok()?;
        let bytes = quoted(&t, "SizeOnDisk").next()?.parse().ok()?;
        (bytes > 0).then_some(Size { bytes, part: false })
    })
}

pub fn size(p: &Place, all: &[Place], r: &Roots) -> Option<Size> {
    if (p.runner == "steam" || p.service == "steam")
        && let Some(id) = appid(&p.appid)
    {
        return steam(&id, &r.home);
    }
    let count = |d: &Path| {
        let s = dir_size(
            d,
            DISK_SCAN_MAX_ENTRIES,
            Instant::now() + Duration::from_secs(30),
        )
        .ok()?;
        (s.bytes > 0).then_some(Size {
            bytes: s.bytes,
            part: s.partial.is_some(),
        })
    };
    let dir = Path::new(&p.dir);
    if dir.is_absolute() && dir.is_dir() && !shared(dir, &r.home) {
        return count(dir);
    }
    let exe = program(p, r)?;
    let file = std::fs::metadata(&exe).ok().filter(|m| m.is_file())?;
    // a game of a console is one file among those of the others
    if !matches!(p.runner.as_str(), "wine" | "linux") {
        return (file.len() > 0).then_some(Size {
            bytes: file.len(),
            part: false,
        });
    }
    let others: Vec<PathBuf> = all
        .iter()
        .filter(|o| o.key != p.key)
        .filter_map(|o| program(o, r))
        .collect();
    count(&folder(&exe, &others, &r.home)?)
}

/// 41.2 GB
pub fn spoken(s: Size) -> String {
    let t = lco_ext::metadata::human_bytes(s.bytes);
    if s.part { format!("over {t}") } else { t }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_part_of_a_file_is_read() {
        let t = "game:\n  args: ''\n  exe: \"/g/Vampire\\u2122 \\\n    \\ Blood/x.exe\"\n  launch_configs:\n  - exe: /no/other.exe\n    name: z\n  prefix: /p/a very long name of a\n    folder\nsystem:\n  exe: /no/way\nwine: {}\n";
        let p = game_part(t);
        let of = |k: &str| p.iter().find(|x| x.0 == k).map(|x| x.1.clone());
        assert_eq!(of("exe").as_deref(), Some("/g/Vampire™  Blood/x.exe"));
        assert_eq!(
            of("prefix").as_deref(),
            Some("/p/a very long name of a folder")
        );
        assert_eq!(of("args").as_deref(), Some(""));
        assert_eq!(scalar("'it''s'"), "it's");
    }

    #[test]
    fn a_game_s_folder_is_below_those_of_many() {
        let home = Path::new("/home/me");
        let o = |v: &[&str]| v.iter().map(PathBuf::from).collect::<Vec<_>>();
        let others = o(&[
            "/mnt/a/Storage/Games/Two/bin/two.exe",
            "/mnt/a/Storage/Games/Pes/settings.exe",
            "/home/me/.wine/drive_c/Program Files/Other/o.exe",
        ]);
        let f = |e: &str| folder(Path::new(e), &others, home).map(|p| p.display().to_string());
        assert_eq!(
            f("/mnt/a/Storage/Games/One/Bin/x64/one.exe").as_deref(),
            Some("/mnt/a/Storage/Games/One")
        );
        // two entries of one game share its folder
        assert_eq!(
            f("/mnt/a/Storage/Games/Pes/pes.exe").as_deref(),
            Some("/mnt/a/Storage/Games/Pes")
        );
        assert_eq!(
            f("/mnt/a/Storage/Games/Cs/drive_c/Games/cs.exe").as_deref(),
            Some("/mnt/a/Storage/Games/Cs")
        );
        assert_eq!(
            f("/home/me/.wine/drive_c/Program Files/Mine/bin/m.exe").as_deref(),
            Some("/home/me/.wine/drive_c/Program Files/Mine")
        );
        assert_eq!(f("/usr/bin/game"), None);
        assert_eq!(f("/home/me/game.exe"), None);
        assert_eq!(f("/home/me/Downloads/game.exe"), None);
    }

    #[test]
    fn steam_s_own_word_and_a_count_of_the_files() {
        let d = std::env::temp_dir().join(format!("lco-nxe-disk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let home = d.join("home");
        let lib = d.join("lib");
        let sa = home.join(".steam/steam/steamapps");
        std::fs::create_dir_all(&sa).expect("a folder");
        std::fs::create_dir_all(lib.join("steamapps")).expect("a folder");
        std::fs::write(
            sa.join("libraryfolders.vdf"),
            format!(
                "\"libraryfolders\"\n{{\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n",
                lib.display()
            ),
        )
        .expect("a file");
        std::fs::write(
            lib.join("steamapps/appmanifest_42.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"42\"\n\t\"SizeOnDisk\"\t\t\"5000\"\n}",
        )
        .expect("a file");
        let r = Roots {
            home,
            configs: d.join("games"),
        };
        std::fs::create_dir_all(&r.configs).expect("a folder");
        let g = |key: &str| Place {
            key: key.into(),
            runner: "wine".into(),
            config: key.into(),
            ..Place::default()
        };
        let s = Place {
            runner: "steam".into(),
            appid: "42".into(),
            ..g("s")
        };
        let exact = |bytes| Some(Size { bytes, part: false });
        assert_eq!(size(&s, &[], &r), exact(5000));
        assert_eq!(
            size(
                &Place {
                    appid: "43".into(),
                    ..s
                },
                &[],
                &r
            ),
            None
        );
        for (k, n) in [("one", 700), ("two", 300)] {
            let f = d.join("all").join(k).join("bin");
            std::fs::create_dir_all(&f).expect("a folder");
            std::fs::write(f.join("x.exe"), vec![0; n]).expect("a file");
            std::fs::write(f.parent().expect("it").join("data"), vec![0; 10]).expect("a file");
            std::fs::write(
                r.configs.join(format!("{k}.yml")),
                format!("game:\n  exe: {}/x.exe\n  prefix: /p\n", f.display()),
            )
            .expect("a file");
        }
        let all = [g("one"), g("two")];
        assert_eq!(size(&all[0], &all, &r), exact(710));
        assert_eq!(size(&all[1], &all, &r), exact(310));
        assert_eq!(size(&g("none"), &all, &r), None);
        let _ = std::fs::remove_dir_all(&d);
    }
}
