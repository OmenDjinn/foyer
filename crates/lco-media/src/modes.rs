//! Graphics modes: the player keeps a game's graphics settings under a name ("Performance", "Fidelity") and puts them
//! back later, as a console game offers its modes.
//!
//! Where a game keeps its settings says a manifest in Ludusavi's form (`modes/manifest.yaml`): single files, and single
//! keys of the Wine registry. A mode is a copy of those files and of the keys' values in a folder of the console's own;
//! to use it is to write them back. Nothing of this is done while the game's Wine server lives: the game writes its
//! settings when it ends, and so does Wine its registry. SPDX-License-Identifier: GPL-3.0-only
pub mod reg;

use crate::facts::disk::{Place, Roots, game_part, program};
use crate::saves::{Game, folder_of, steam_libs};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const SHIPPED: &str = include_str!("modes/manifest.yaml");
/// What stood before the last mode was used.
pub const UNDO: &str = ".undo";
pub const NAME_MOST: usize = 24;
pub const BUSY: &str = "Wine is still closing. Try again in a moment.";
pub const UNWRITTEN: &str = "This game has not written its settings yet. Start it once.";

/// A game of the manifest.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    pub name: String,
    pub slug: String,
    pub steam: Option<u64>,
    /// its folder's name in a Steam library
    pub dirs: Vec<String>,
    /// as the manifest writes them: `<base>/config.ini`
    pub files: Vec<String>,
    /// under HKEY_CURRENT_USER, with backslashes
    pub keys: Vec<String>,
}

pub fn entries_of(text: &str) -> Vec<Entry> {
    let Ok(serde_yaml::Value::Mapping(all)) = serde_yaml::from_str(text) else {
        return vec![];
    };
    let names = |v: &serde_yaml::Value, part: &str| -> Vec<String> {
        let m = v.get(part).and_then(|x| x.as_mapping());
        m.map(|m| {
            m.keys()
                .filter_map(|k| k.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
    };
    all.iter()
        .filter_map(|(k, v)| {
            let slug = v.get("id").and_then(|i| i.get("lutris"));
            let keys = names(v, "registry")
                .iter()
                .filter_map(|k| key_of(k))
                .collect();
            Some(Entry {
                name: k.as_str()?.to_string(),
                slug: slug.and_then(|s| s.as_str()).unwrap_or_default().into(),
                steam: v
                    .get("steam")
                    .and_then(|s| s.get("id"))
                    .and_then(|i| i.as_u64()),
                dirs: names(v, "installDir"),
                files: names(v, "files"),
                keys,
            })
        })
        .filter(|e| !e.files.is_empty() || !e.keys.is_empty())
        .collect()
}

/// Only the user's own part of the registry is written.
fn key_of(k: &str) -> Option<String> {
    let k = k.replace('\\', "/");
    let (hive, rest) = k.split_once('/')?;
    let mine = hive.eq_ignore_ascii_case("HKEY_CURRENT_USER") || hive.eq_ignore_ascii_case("HKCU");
    (mine && !rest.is_empty()).then(|| rest.trim_matches('/').replace('/', "\\"))
}

/// The shipped games, and those of the user's own file (which wins by the name).
pub fn book(extra: Option<&Path>) -> Vec<Entry> {
    let mut all = entries_of(SHIPPED);
    let own = extra.and_then(|p| std::fs::read_to_string(p).ok());
    for e in own.map(|t| entries_of(&t)).unwrap_or_default() {
        match all.iter_mut().find(|x| x.name == e.name) {
            Some(x) => *x = e,
            None => all.push(e),
        }
    }
    all
}

fn number(t: &str) -> Option<u64> {
    t.trim()
        .trim_matches(['\'', '"'])
        .parse()
        .ok()
        .filter(|n| *n > 0)
}

/// The values of the `game:` part of Lutris' file of the game.
fn lutris_part(p: &Place, r: &Roots) -> Vec<(String, String)> {
    if p.config.is_empty() || p.config.contains(['/', '\\']) {
        return vec![];
    }
    let t = std::fs::read_to_string(r.configs.join(format!("{}.yml", p.config)));
    game_part(&t.unwrap_or_default())
}

/// Steam's number of the game; a game Steam only starts (a non-Steam game of it) has a long one in Lutris' file.
fn steam_number(p: &Place, r: &Roots) -> Option<u64> {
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

/// The entry of a game: by Lutris' name of it, by Steam's number, by its name.
pub fn entry<'a>(all: &'a [Entry], g: &Game, r: &Roots) -> Option<&'a Entry> {
    let by_slug = || all.iter().find(|e| !g.slug.is_empty() && e.slug == g.slug);
    let by_steam = || {
        let n = steam_number(&g.place, r)?;
        all.iter().find(|e| e.steam == Some(n))
    };
    let by_name = || {
        all.iter()
            .find(|e| e.name.eq_ignore_ascii_case(g.name.trim()))
    };
    by_slug().or_else(by_steam).or_else(by_name)
}

/// The folder a Windows game believes to be its computer; also that of a non-Steam game of Steam, which Steam keeps
/// under the upper half of the game's long number.
pub fn prefix_of(p: &Place, r: &Roots) -> Option<PathBuf> {
    if let Some(d) = crate::saves::prefix(p, r) {
        return Some(d);
    }
    let n = steam_number(p, r)?;
    let id = if n > u64::from(u32::MAX) { n >> 32 } else { n };
    steam_libs(&r.home)
        .into_iter()
        .map(|l| l.join(format!("steamapps/compatdata/{id}/pfx")))
        .find(|d| d.is_dir())
}

/// Where a game's settings are on this computer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Spot {
    /// the name of the folder of its modes
    pub id: String,
    /// the manifest's path, and the file (there or not); none when its place is not known
    pub files: Vec<(String, Option<PathBuf>)>,
    pub prefix: Option<PathBuf>,
    pub keys: Vec<String>,
}

struct Where {
    bases: Vec<PathBuf>,
    steam: Option<PathBuf>,
    /// the user's folder in the prefix
    user: Option<PathBuf>,
    home: PathBuf,
    xdg: PathBuf,
}

fn user_of(prefix: &Path, home: &Path) -> Option<PathBuf> {
    let users = prefix.join("drive_c/users");
    let own = home.file_name().map(|n| users.join(n));
    let known = [Some(users.join("steamuser")), own];
    if let Some(d) = known.into_iter().flatten().find(|d| d.is_dir()) {
        return Some(d);
    }
    let mut all: Vec<PathBuf> = std::fs::read_dir(&users)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && p.file_name().is_some_and(|n| n != "Public"))
        .collect();
    all.sort();
    all.into_iter().next()
}

/// The folder's item of this name, whatever its letters' case: Windows does not tell them apart.
fn in_any_case(dir: &Path, name: &str) -> Option<PathBuf> {
    let want = name.to_lowercase();
    let mut hits: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().to_lowercase() == want)
        .map(|e| e.path())
        .collect();
    hits.sort();
    hits.into_iter().next()
}

fn walk(at: PathBuf, parts: &[&str], loose: bool, out: &mut Vec<PathBuf>) {
    let Some((first, rest)) = parts.split_first() else {
        out.push(at);
        return;
    };
    if *first == "<storeUserId>" {
        let mut ids: Vec<PathBuf> = std::fs::read_dir(&at)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| number(&e.file_name().to_string_lossy()).is_some())
            .map(|e| e.path())
            .collect();
        ids.sort();
        for id in ids {
            walk(id, rest, loose, out);
        }
        return;
    }
    if first.contains(['<', '>']) {
        return;
    }
    let plain = at.join(first);
    let next = if loose && !plain.exists() {
        in_any_case(&at, first).unwrap_or(plain)
    } else {
        plain
    };
    walk(next, rest, loose, out);
}

/// The file a path of the manifest means: the one that is there, else where it would be.
fn resolve(path: &str, w: &Where) -> Option<PathBuf> {
    let rest = path.strip_prefix('<')?;
    let (what, rest) = rest.split_once('>')?;
    let parts: Vec<&str> = rest.split('/').filter(|p| !p.is_empty()).collect();
    if parts.is_empty() || parts.iter().any(|p| *p == ".." || *p == ".") {
        return None;
    }
    let under = |d: &Option<PathBuf>, more: &str| d.as_ref().map(|d| vec![d.join(more)]);
    let roots = match what {
        "base" => w.bases.clone(),
        "root" => w.steam.clone().into_iter().collect(),
        "home" => vec![w.user.clone().unwrap_or_else(|| w.home.clone())],
        "winDocuments" => under(&w.user, "Documents")?,
        "winAppData" => under(&w.user, "AppData/Roaming")?,
        "winLocalAppData" => under(&w.user, "AppData/Local")?,
        "winLocalAppDataLow" => under(&w.user, "AppData/LocalLow")?,
        "xdgConfig" => vec![w.xdg.clone()],
        "xdgData" => vec![w.home.join(".local/share")],
        _ => return None,
    };
    let mut all = vec![];
    for root in roots {
        walk(root, &parts, w.user.is_some(), &mut all);
    }
    let there = all.iter().find(|p| p.is_file()).cloned();
    there.or_else(|| all.into_iter().next())
}

fn folder_name(t: &str) -> String {
    let mut out = String::new();
    for c in t.trim().chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-');
    if out.is_empty() {
        "mode".into()
    } else {
        out.into()
    }
}

/// Where the entry's settings are for this game.
pub fn spot(e: &Entry, g: &Game, r: &Roots) -> Spot {
    let p = &g.place;
    let prefix = prefix_of(p, r);
    let libs = steam_libs(&r.home);
    let mut bases: Vec<PathBuf> = vec![];
    if steam_number(p, r).is_some() {
        for l in &libs {
            let d = e.dirs.iter().map(|d| l.join("steamapps/common").join(d));
            bases.extend(d.filter(|d| d.is_dir()));
        }
    }
    // a game of Lutris' own: the folder of its program, as Ludusavi takes it
    let part = lutris_part(p, r);
    let work = part.iter().find(|x| x.0 == "working_dir");
    let own = [
        program(p, r).and_then(|x| x.parent().map(Path::to_path_buf)),
        work.and_then(|x| folder_of(&x.1, &r.home)),
        folder_of(&p.dir, &r.home),
    ];
    bases.extend(own.into_iter().flatten());
    let mut seen: Vec<PathBuf> = vec![];
    bases.retain(|b| {
        let real = std::fs::canonicalize(b).unwrap_or_else(|_| b.clone());
        let new = !seen.contains(&real);
        seen.push(real);
        new
    });
    let steam = [".steam/steam", ".local/share/Steam"];
    let steam = steam.iter().map(|d| r.home.join(d)).find(|d| d.is_dir());
    let xdg = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
    let w = Where {
        bases,
        steam: steam.or_else(|| libs.last().cloned()),
        user: prefix.as_deref().and_then(|d| user_of(d, &r.home)),
        home: r.home.clone(),
        xdg: xdg
            .filter(|d| d.is_absolute() && d.starts_with(&r.home))
            .unwrap_or_else(|| r.home.join(".config")),
    };
    let id = if g.slug.is_empty() { &g.key } else { &g.slug };
    Spot {
        id: folder_name(id),
        files: e
            .files
            .iter()
            .map(|f| (f.clone(), resolve(f, &w)))
            .collect(),
        keys: if prefix.is_some() {
            e.keys.clone()
        } else {
            vec![]
        },
        prefix,
    }
}

impl Spot {
    fn registry(&self) -> Option<PathBuf> {
        let f = self.prefix.as_ref()?.join("user.reg");
        (!self.keys.is_empty() && f.is_file()).then_some(f)
    }
    fn registry_text(&self) -> Option<String> {
        std::fs::read(self.registry()?)
            .ok()
            .map(|b| reg::text_of(&b))
    }
    /// The files that are there.
    fn there(&self) -> impl Iterator<Item = (&String, &PathBuf)> {
        let all = self
            .files
            .iter()
            .filter_map(|(p, at)| Some((p, at.as_ref()?)));
        all.filter(|x| x.1.is_file())
    }
    /// The game has written settings one can keep.
    pub fn written(&self) -> bool {
        self.there().next().is_some()
            || self.registry_text().is_some_and(|t| {
                let has = |k: &String| reg::get(&t, k, true).iter().any(|x| !x.1.is_empty());
                self.keys.iter().any(has)
            })
    }
    /// The game's Wine server lives: neither is what is on the disk the last word, nor would a change stay.
    pub fn busy(&self) -> bool {
        self.prefix
            .as_ref()
            .is_some_and(|p| !reg::busy(p).is_empty())
    }
}

/// A file of a mode: the manifest's path, and the name of its copy in the mode's folder.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub path: String,
    pub copy: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    #[serde(skip)]
    pub id: String,
    pub name: String,
    /// seconds since 1970
    pub made: i64,
    #[serde(default)]
    pub registry: bool,
    #[serde(default, rename = "file")]
    pub files: Vec<Kept>,
}

/// The folder of a game's modes in the console's data.
pub fn dir_of(data: &Path, s: &Spot) -> PathBuf {
    data.join("modes").join(&s.id)
}

/// The name as it is kept, or why it will not do.
pub fn name_ok(typed: &str) -> Result<String, String> {
    let t = typed.split_whitespace().collect::<Vec<_>>().join(" ");
    match t.chars().count() {
        0 => Err("Type a name.".into()),
        n if n > NAME_MOST => Err(format!("At most {NAME_MOST} letters.")),
        _ => Ok(t),
    }
}
pub fn id_of(name: &str) -> String {
    folder_name(name)
}

pub fn read(dir: &Path, id: &str) -> Option<Preset> {
    if id.is_empty() || id.contains(['/', '\\']) || id == "." || id == ".." {
        return None;
    }
    let t = std::fs::read_to_string(dir.join(id).join("preset.toml")).ok()?;
    let mut p: Preset = toml::from_str(&t).ok()?;
    let plain = |k: &Kept| !k.copy.is_empty() && k.copy.bytes().all(|b| b.is_ascii_digit());
    p.files.retain(plain);
    p.id = id.into();
    Some(p)
}

/// The game's modes, the oldest first.
pub fn list(dir: &Path) -> Vec<Preset> {
    let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut out: Vec<Preset> = all
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.'))
        .filter_map(|n| read(dir, &n))
        .collect();
    out.sort_by(|a, b| (a.made, &a.id).cmp(&(b.made, &b.id)));
    out
}

fn keys_of(dir: &Path, p: &Preset) -> reg::Keys {
    if !p.registry {
        return vec![];
    }
    let t = std::fs::read(dir.join(&p.id).join("registry.reg"));
    t.map(|b| reg::load(&reg::text_of(&b))).unwrap_or_default()
}

fn keep(s: &Spot, dir: &Path, id: &str, name: &str, now: i64) -> Result<Preset, String> {
    let told = |e: std::io::Error| format!("The mode could not be kept: {e}");
    let new = dir.join(format!(".new-{id}"));
    let _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new).map_err(told)?;
    let made = (|| {
        let mut p = Preset {
            id: id.into(),
            name: name.into(),
            made: now,
            ..Default::default()
        };
        for (i, (path, at)) in s.there().enumerate() {
            std::fs::copy(at, new.join(i.to_string())).map_err(told)?;
            p.files.push(Kept {
                path: path.clone(),
                copy: i.to_string(),
            });
        }
        if let Some(t) = s.registry_text() {
            let keys: reg::Keys = s.keys.iter().flat_map(|k| reg::get(&t, k, true)).collect();
            if keys.iter().any(|k| !k.1.is_empty()) {
                let text = reg::bytes_of(&reg::dump(&keys));
                std::fs::write(new.join("registry.reg"), text).map_err(told)?;
                p.registry = true;
            }
        }
        if p.files.is_empty() && !p.registry {
            return Err(UNWRITTEN.to_string());
        }
        let t = toml::to_string(&p).map_err(|e| format!("The mode could not be kept: {e}"))?;
        std::fs::write(new.join("preset.toml"), t).map_err(told)?;
        let _ = std::fs::remove_dir_all(dir.join(id));
        std::fs::rename(&new, dir.join(id)).map_err(told)?;
        Ok(p)
    })();
    if made.is_err() {
        let _ = std::fs::remove_dir_all(&new);
    }
    made
}

/// The settings as they are now, kept under the name; a mode of that name is replaced.
pub fn save(s: &Spot, dir: &Path, name: &str, now: i64) -> Result<Preset, String> {
    let name = name_ok(name)?;
    if s.busy() {
        return Err(BUSY.into());
    }
    keep(s, dir, &id_of(&name), &name, now)
}

/// `whole`: values of the keys the mode does not name are dropped (what stood before comes back as it was).
fn put(s: &Spot, dir: &Path, p: &Preset, whole: bool, now: i64) -> Result<(), String> {
    let keys = keys_of(dir, p);
    let registry = match keys.is_empty() {
        true => None,
        false => Some(
            s.registry()
                .ok_or("The game's Wine folder was not found.")?,
        ),
    };
    let mut done = registry.is_some();
    for k in &p.files {
        let at = s.files.iter().find(|f| f.0 == k.path);
        let Some(at) = at.and_then(|f| f.1.as_ref()) else {
            continue;
        };
        let told = |e: std::io::Error| format!("{} could not be written: {e}", at.display());
        let new = std::fs::read(dir.join(&p.id).join(&k.copy)).map_err(told)?;
        done = true;
        if std::fs::read(at).is_ok_and(|was| was == new) {
            continue;
        }
        if let Some(up) = at.parent() {
            std::fs::create_dir_all(up).map_err(told)?;
        }
        reg::replace_file(at, &new, false).map_err(told)?;
    }
    if let Some(file) = registry {
        reg::write(&file, &keys, whole, now.max(0) as u64)?;
    }
    match done {
        true => Ok(()),
        false => Err("This game's settings were not found.".into()),
    }
}

/// The mode's settings become the game's; what stood before is kept, to be put back.
pub fn apply(s: &Spot, dir: &Path, id: &str, now: i64) -> Result<Preset, String> {
    if s.busy() {
        return Err(BUSY.into());
    }
    let p = read(dir, id).ok_or("This mode is gone.")?;
    if same(s, dir, &p) {
        let _ = std::fs::write(dir.join(".last"), &p.id);
        return Ok(p);
    }
    let _ = keep(s, dir, UNDO, &p.name, now);
    put(s, dir, &p, false, now)?;
    let _ = std::fs::write(dir.join(".last"), &p.id);
    Ok(p)
}

/// What stood before the last mode was used is put back.
pub fn undo(s: &Spot, dir: &Path, now: i64) -> Result<(), String> {
    if s.busy() {
        return Err(BUSY.into());
    }
    let p = read(dir, UNDO).ok_or("There is nothing to put back.")?;
    put(s, dir, &p, true, now)?;
    let _ = std::fs::remove_dir_all(dir.join(UNDO));
    let _ = std::fs::remove_file(dir.join(".last"));
    Ok(())
}

pub fn remove(dir: &Path, id: &str) -> Result<(), String> {
    read(dir, id).ok_or("This mode is gone.")?;
    std::fs::remove_dir_all(dir.join(id)).map_err(|e| format!("It could not be removed: {e}"))?;
    if last(dir).as_deref() == Some(id) {
        let _ = std::fs::remove_file(dir.join(".last"));
    }
    Ok(())
}

/// The mode that was used last.
pub fn last(dir: &Path) -> Option<String> {
    let t = std::fs::read_to_string(dir.join(".last")).ok()?;
    Some(t.trim().to_string()).filter(|t| !t.is_empty())
}

fn same_with(s: &Spot, dir: &Path, p: &Preset, registry: Option<&str>) -> bool {
    let files = p.files.iter().all(|k| {
        let at = s.files.iter().find(|f| f.0 == k.path);
        let (Some(at), Ok(kept)) = (
            at.and_then(|f| f.1.as_ref()),
            std::fs::read(dir.join(&p.id).join(&k.copy)),
        ) else {
            return false;
        };
        std::fs::read(at).is_ok_and(|now| now == kept)
    });
    let keys = keys_of(dir, p);
    files
        && (!p.files.is_empty() || !keys.is_empty())
        && (keys.is_empty() || registry.is_some_and(|t| reg::holds(t, &keys)))
}

/// The game's settings are those of the mode.
pub fn same(s: &Spot, dir: &Path, p: &Preset) -> bool {
    let t = p.registry.then(|| s.registry_text()).flatten();
    same_with(s, dir, p, t.as_deref())
}

/// The modes whose settings the game has now.
pub fn on(s: &Spot, dir: &Path, all: &[Preset]) -> Vec<String> {
    let t = all.iter().any(|p| p.registry).then(|| s.registry_text());
    let t = t.flatten();
    let hit = all.iter().filter(|p| same_with(s, dir, p, t.as_deref()));
    hit.map(|p| p.id.clone()).collect()
}

/// There is something to put back, and it is not what stands.
pub fn undo_there(s: &Spot, dir: &Path) -> bool {
    read(dir, UNDO).is_some_and(|p| !same(s, dir, &p))
}

#[cfg(test)]
#[path = "modes_tests.rs"]
mod tests;
