//! Ludusavi's own settings, its `config.yaml`: read, and changed only where the console's settings say so. Everything
//! else in the file is kept as it was; before the first change a copy of it is made beside it. SPDX-License-Identifier: GPL-3.0-only
use serde_yaml::{Mapping, Value};
use std::io::Write;
use std::path::{Path, PathBuf};

const FLATPAK: &str = "com.github.mtkennerly.ludusavi";
/// the copy of the file as it was before the console first changed it
pub const BEFORE: &str = "config.yaml.before-lutris-console";

/// The places Ludusavi knows, as its file names them, and how they are called.
pub const STORES: [(&str, &str); 18] = [
    ("steam", "Steam"),
    ("heroic", "Heroic"),
    ("lutris", "Lutris"),
    ("legendary", "Legendary"),
    ("gog", "GOG"),
    ("gogGalaxy", "GOG Galaxy"),
    ("epic", "Epic Games"),
    ("ea", "EA app"),
    ("origin", "Origin"),
    ("uplay", "Ubisoft Connect"),
    ("microsoft", "Microsoft Store"),
    ("prime", "Prime Gaming"),
    ("otherWine", "Other: a Wine prefix"),
    ("otherHome", "Other: a home folder"),
    ("otherLinux", "Other: Linux games"),
    ("otherWindows", "Other: Windows drive"),
    ("otherMac", "Other: Mac"),
    ("other", "Other"),
];
/// the stores whose own cloud Ludusavi can leave to them
pub const CLOUDS: [(&str, &str); 5] = [
    ("steam", "Steam"),
    ("epic", "Epic Games"),
    ("gog", "GOG"),
    ("origin", "Origin"),
    ("uplay", "Ubisoft Connect"),
];
pub const REDIRECTS: [(&str, &str); 3] = [
    ("backup", "When backing up"),
    ("restore", "When restoring"),
    ("bidirectional", "Both ways"),
];

pub fn store_name(id: &str) -> &str {
    STORES.iter().find(|s| s.0 == id).map_or(id, |s| s.1)
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Root {
    pub store: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Redirect {
    /// backup | restore | bidirectional
    pub kind: String,
    pub source: String,
    pub target: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Custom {
    pub name: String,
    pub files: Vec<String>,
    pub ignore: bool,
}

/// The cloud as Ludusavi has it; never changed from here.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cloud {
    /// the kind of the remote, as "Google Drive"; empty: none is set up
    pub remote: String,
    pub path: String,
    pub synchronize: bool,
}

/// Where Ludusavi keeps its settings: the one of its Flatpak, else the usual one.
pub fn find_dir(home: &Path, flatpak: bool) -> PathBuf {
    let own = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".config"))
        .join("ludusavi");
    let boxed = home.join(".var/app").join(FLATPAK).join("config/ludusavi");
    match (
        flatpak,
        boxed.join("config.yaml").is_file(),
        own.join("config.yaml").is_file(),
    ) {
        (true, _, _) | (_, true, false) => boxed,
        _ => own,
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    file: PathBuf,
    doc: Value,
}

fn key(k: &str) -> Value {
    Value::String(k.into())
}

impl Config {
    /// The file of the folder; a missing one reads as empty, and is made at the first change.
    pub fn read(dir: &Path) -> Result<Config, String> {
        let file = dir.join("config.yaml");
        let doc = match std::fs::read_to_string(&file) {
            Ok(t) => serde_yaml::from_str(&t)
                .map_err(|e| format!("Ludusavi's settings could not be read: {e}"))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Value::Mapping(Mapping::new()),
            Err(e) => return Err(format!("Ludusavi's settings could not be read: {e}")),
        };
        if !doc.is_mapping() {
            return Err("Ludusavi's settings are not as expected.".into());
        }
        Ok(Config { file, doc })
    }
    pub fn file(&self) -> &Path {
        &self.file
    }
    fn get(&self, path: &[&str]) -> Option<&Value> {
        path.iter().try_fold(&self.doc, |v, k| v.get(*k))
    }
    /// the value at `path`, with every map on the way made
    fn put(&mut self, path: &[&str], v: Value) {
        let mut at = &mut self.doc;
        for k in &path[..path.len() - 1] {
            if !at.is_mapping() {
                *at = Value::Mapping(Mapping::new());
            }
            let Value::Mapping(m) = at else { return };
            at = m
                .entry(key(k))
                .or_insert_with(|| Value::Mapping(Mapping::new()));
        }
        if !at.is_mapping() {
            *at = Value::Mapping(Mapping::new());
        }
        if let Value::Mapping(m) = at {
            m.insert(key(path[path.len() - 1]), v);
        }
    }
    fn flag(&self, path: &[&str]) -> bool {
        self.get(path).and_then(Value::as_bool).unwrap_or(false)
    }
    fn word(&self, path: &[&str]) -> String {
        self.get(path).and_then(Value::as_str).unwrap_or("").into()
    }
    fn words(&self, path: &[&str]) -> Vec<String> {
        self.get(path)
            .and_then(Value::as_sequence)
            .map(|l| {
                l.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    }
    fn put_words(&mut self, path: &[&str], l: &[String]) {
        self.put(path, Value::Sequence(l.iter().map(|t| key(t)).collect()));
    }

    // ---- where games are looked for
    pub fn roots(&self) -> Vec<Root> {
        let l = self.get(&["roots"]).and_then(Value::as_sequence);
        l.into_iter()
            .flatten()
            .map(|r| Root {
                store: r
                    .get("store")
                    .and_then(Value::as_str)
                    .unwrap_or("other")
                    .into(),
                path: r.get("path").and_then(Value::as_str).unwrap_or("").into(),
            })
            .collect()
    }
    /// The roots, each with what else it had (Lutris' database) where it stays the same one.
    pub fn set_roots(&mut self, l: &[Root]) {
        let old: Vec<Value> = self
            .get(&["roots"])
            .and_then(Value::as_sequence)
            .cloned()
            .unwrap_or_default();
        let new = l
            .iter()
            .map(|r| {
                let mut m = old
                    .iter()
                    .find(|o| {
                        o.get("store").and_then(Value::as_str) == Some(&r.store)
                            && o.get("path").and_then(Value::as_str) == Some(&r.path)
                    })
                    .and_then(Value::as_mapping)
                    .cloned()
                    .unwrap_or_default();
                m.insert(key("store"), key(&r.store));
                m.insert(key("path"), key(&r.path));
                if r.store != "lutris" {
                    m.remove(key("database"));
                }
                Value::Mapping(m)
            })
            .collect();
        self.put(&["roots"], Value::Sequence(new));
    }

    // ---- what is left out
    pub fn ignored_games(&self) -> Vec<String> {
        self.words(&["backup", "ignoredGames"])
    }
    pub fn set_ignored_games(&mut self, l: &[String]) {
        self.put_words(&["backup", "ignoredGames"], l);
    }
    pub fn ignored_paths(&self) -> Vec<String> {
        self.words(&["backup", "filter", "ignoredPaths"])
    }
    pub fn set_ignored_paths(&mut self, l: &[String]) {
        self.put_words(&["backup", "filter", "ignoredPaths"], l);
    }
    pub fn ignored_registry(&self) -> Vec<String> {
        self.words(&["backup", "filter", "ignoredRegistry"])
    }
    pub fn set_ignored_registry(&mut self, l: &[String]) {
        self.put_words(&["backup", "filter", "ignoredRegistry"], l);
    }
    pub fn no_screenshots(&self) -> bool {
        self.flag(&["backup", "filter", "excludeStoreScreenshots"])
    }
    pub fn set_no_screenshots(&mut self, on: bool) {
        self.put(
            &["backup", "filter", "excludeStoreScreenshots"],
            Value::Bool(on),
        );
    }
    /// Saves a store's own cloud keeps are left to it: whether, and of which stores.
    pub fn cloud_left(&self) -> (bool, Vec<String>) {
        let on = self.flag(&["backup", "filter", "cloud", "exclude"]);
        let l = CLOUDS
            .iter()
            .filter(|c| self.flag(&["backup", "filter", "cloud", c.0]))
            .map(|c| c.0.to_string())
            .collect();
        (on, l)
    }
    pub fn set_cloud_left(&mut self, on: bool, stores: &[String]) {
        self.put(&["backup", "filter", "cloud", "exclude"], Value::Bool(on));
        for c in CLOUDS {
            let v = stores.iter().any(|s| s == c.0);
            self.put(&["backup", "filter", "cloud", c.0], Value::Bool(v));
        }
    }

    // ---- other places
    pub fn redirects(&self) -> Vec<Redirect> {
        let l = self.get(&["redirects"]).and_then(Value::as_sequence);
        let w = |r: &Value, k: &str| r.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        l.into_iter()
            .flatten()
            .map(|r| Redirect {
                kind: Some(w(r, "kind"))
                    .filter(|k| !k.is_empty())
                    .unwrap_or("restore".into()),
                source: w(r, "source"),
                target: w(r, "target"),
            })
            .collect()
    }
    pub fn set_redirects(&mut self, l: &[Redirect]) {
        let v = l
            .iter()
            .map(|r| {
                let mut m = Mapping::new();
                m.insert(key("kind"), key(&r.kind));
                m.insert(key("source"), key(&r.source));
                m.insert(key("target"), key(&r.target));
                Value::Mapping(m)
            })
            .collect();
        self.put(&["redirects"], Value::Sequence(v));
    }
    pub fn reverse_redirects(&self) -> bool {
        self.flag(&["restore", "reverseRedirects"])
    }
    pub fn set_reverse_redirects(&mut self, on: bool) {
        self.put(&["restore", "reverseRedirects"], Value::Bool(on));
    }

    // ---- games of one's own
    pub fn customs(&self) -> Vec<Custom> {
        let l = self.get(&["customGames"]).and_then(Value::as_sequence);
        l.into_iter()
            .flatten()
            .map(|g| Custom {
                name: g.get("name").and_then(Value::as_str).unwrap_or("").into(),
                files: g
                    .get("files")
                    .and_then(Value::as_sequence)
                    .map(|l| {
                        l.iter()
                            .filter_map(|v| v.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default(),
                ignore: g.get("ignore").and_then(Value::as_bool).unwrap_or(false),
            })
            .collect()
    }
    /// The games of one's own, each with what else it had (registry, prefixes) where it keeps its name.
    pub fn set_customs(&mut self, l: &[Custom]) {
        let old: Vec<Value> = self
            .get(&["customGames"])
            .and_then(Value::as_sequence)
            .cloned()
            .unwrap_or_default();
        let new = l
            .iter()
            .map(|g| {
                let mut m = old
                    .iter()
                    .find(|o| o.get("name").and_then(Value::as_str) == Some(&g.name))
                    .and_then(Value::as_mapping)
                    .cloned()
                    .unwrap_or_else(|| {
                        let mut m = Mapping::new();
                        m.insert(key("integration"), key("override"));
                        m
                    });
                m.insert(key("name"), key(&g.name));
                let files = g.files.iter().map(|f| key(f)).collect();
                m.insert(key("files"), Value::Sequence(files));
                if g.ignore {
                    m.insert(key("ignore"), Value::Bool(true));
                } else {
                    m.remove(key("ignore"));
                }
                Value::Mapping(m)
            })
            .collect();
        self.put(&["customGames"], Value::Sequence(new));
    }

    // ---- told, never changed
    pub fn cloud(&self) -> Cloud {
        let remote = match self.get(&["cloud", "remote"]) {
            Some(Value::Mapping(m)) => m.keys().next().and_then(Value::as_str).map(remote_name),
            Some(Value::String(s)) => Some(remote_name(s)),
            _ => None,
        };
        Cloud {
            remote: remote.unwrap_or_default(),
            path: self.word(&["cloud", "path"]),
            synchronize: self
                .get(&["cloud", "synchronize"])
                .and_then(Value::as_bool)
                .unwrap_or(true),
        }
    }
    pub fn backup_path(&self) -> String {
        self.word(&["backup", "path"])
    }
    pub fn retention(&self) -> (u64, u64) {
        let n = |k| {
            self.get(&["backup", "retention", k])
                .and_then(Value::as_u64)
        };
        (n("full").unwrap_or(1), n("differential").unwrap_or(0))
    }
    pub fn format(&self) -> String {
        self.word(&["backup", "format", "chosen"])
    }

    /// These settings with more places to look in, in another folder, for a Ludusavi that is started with it. Its lists of
    /// games are links to the ones it has; the settings themselves are not touched.
    pub fn lend(&self, to: &Path, more: &[Root]) -> Result<(), String> {
        let say = |e: std::io::Error| format!("{}: {e}", to.display());
        std::fs::create_dir_all(to).map_err(say)?;
        let mut c = self.clone();
        let mut l = c.roots();
        l.extend(more.iter().cloned());
        c.set_roots(&l);
        let t = serde_yaml::to_string(&c.doc).map_err(|e| e.to_string())?;
        let file = to.join("config.yaml");
        if std::fs::read_to_string(&file).ok().as_ref() != Some(&t) {
            std::fs::write(&file, t).map_err(say)?;
        }
        let from = self.file.parent().unwrap_or(Path::new("/"));
        for e in std::fs::read_dir(from).map_err(say)?.flatten() {
            let n = e.file_name();
            let list = n.to_string_lossy();
            if !(list.starts_with("manifest") && list.ends_with(".yaml")) {
                continue;
            }
            let l = to.join(&n);
            if std::fs::read_link(&l).ok() != Some(e.path()) {
                let _ = std::fs::remove_file(&l);
                std::os::unix::fs::symlink(e.path(), &l).map_err(say)?;
            }
        }
        Ok(())
    }

    /// Written whole, in place of the old; the first time the old one is copied beside it.
    pub fn write(&self) -> Result<(), String> {
        let bad = |e: std::io::Error| format!("Ludusavi's settings could not be saved: {e}");
        let dir = self.file.parent().ok_or("no folder")?;
        std::fs::create_dir_all(dir).map_err(bad)?;
        let before = dir.join(BEFORE);
        if self.file.is_file() && !before.exists() {
            std::fs::copy(&self.file, &before).map_err(bad)?;
        }
        let t = serde_yaml::to_string(&self.doc).map_err(|e| e.to_string())?;
        let new = self.file.with_extension("yaml.new");
        let _ = std::fs::remove_file(&new);
        let mut o = std::fs::File::create(&new).map_err(bad)?;
        o.write_all(t.as_bytes()).map_err(bad)?;
        o.sync_all().map_err(bad)?;
        std::fs::rename(&new, &self.file).map_err(bad)
    }
}

fn remote_name(k: &str) -> String {
    // Ludusavi writes them as GoogleDrive and such; older files as googleDrive
    let mut c = k.chars();
    let k = &c
        .next()
        .map(|f| f.to_lowercase().chain(c).collect::<String>())
        .unwrap_or_default();
    match k.as_str() {
        "googleDrive" => "Google Drive".into(),
        "oneDrive" => "OneDrive".into(),
        "dropbox" => "Dropbox".into(),
        "box" => "Box".into(),
        "ftp" => "FTP".into(),
        "smb" => "SMB".into(),
        "webDav" => "WebDAV".into(),
        "custom" => "A remote of Rclone's".into(),
        _ => k.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOME: &str = "---
manifest:
  enable: true
roots:
  - store: lutris
    path: /home/u/Games
    database: /home/u/.local/share/lutris/pga.db
  - store: steam
    path: /home/u/.steam/steam
redirects: []
backup:
  path: /home/u/ludusavi-backup
  ignoredGames: [Old Game]
  filter:
    excludeStoreScreenshots: false
    cloud:
      exclude: true
      steam: true
    ignoredPaths: []
  retention:
    full: 3
    differential: 1
cloud:
  remote:
    googleDrive:
      id: secret-id
  path: ludusavi-backup
  synchronize: true
customGames:
  - name: Mine
    integration: extend
    files: [/a]
    registry: [HKCU/x]
";

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lco-ludu-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("a folder");
        d
    }

    #[test]
    fn reads_what_is_there() {
        let d = dir("read");
        std::fs::write(d.join("config.yaml"), SOME).expect("written");
        let c = Config::read(&d).expect("read");
        assert_eq!(c.roots().len(), 2);
        assert_eq!(c.roots()[1].store, "steam");
        assert_eq!(c.ignored_games(), vec!["Old Game".to_string()]);
        assert_eq!(c.cloud_left(), (true, vec!["steam".to_string()]));
        assert_eq!(c.cloud().remote, "Google Drive");
        assert!(c.cloud().synchronize);
        assert_eq!(c.retention(), (3, 1));
        assert_eq!(c.customs()[0].files, vec!["/a".to_string()]);
    }

    #[test]
    fn changes_only_what_it_changes_and_keeps_a_copy() {
        let d = dir("write");
        std::fs::write(d.join("config.yaml"), SOME).expect("written");
        let mut c = Config::read(&d).expect("read");
        let mut r = c.roots();
        r.remove(1);
        r.push(Root {
            store: "heroic".into(),
            path: "/h".into(),
        });
        c.set_roots(&r);
        c.set_ignored_paths(&["/x/y".into()]);
        c.set_no_screenshots(true);
        c.set_cloud_left(false, &["gog".into()]);
        c.set_redirects(&[Redirect {
            kind: "bidirectional".into(),
            source: "/a".into(),
            target: "/b".into(),
        }]);
        let mut g = c.customs();
        g[0].ignore = true;
        g.push(Custom {
            name: "New".into(),
            files: vec!["/n".into()],
            ignore: false,
        });
        c.set_customs(&g);
        c.write().expect("written");
        assert_eq!(std::fs::read_to_string(d.join(BEFORE)).expect("copy"), SOME);
        let c = Config::read(&d).expect("again");
        let t = std::fs::read_to_string(d.join("config.yaml")).expect("file");
        // what was not touched stays
        assert!(t.contains("secret-id") && t.contains("enable: true"), "{t}");
        assert!(
            t.contains("database: /home/u/.local/share/lutris/pga.db"),
            "{t}"
        );
        assert!(
            t.contains("HKCU/x") && t.contains("integration: extend"),
            "{t}"
        );
        assert_eq!(c.roots()[1].store, "heroic");
        assert_eq!(c.ignored_paths(), vec!["/x/y".to_string()]);
        assert!(c.no_screenshots());
        assert_eq!(c.cloud_left(), (false, vec!["gog".to_string()]));
        assert_eq!(c.redirects()[0].kind, "bidirectional");
        assert!(c.customs()[0].ignore && !c.customs()[1].ignore);
        assert!(t.contains("integration: override"), "{t}");
        // a second change keeps the first copy
        c.write().expect("again");
        assert_eq!(std::fs::read_to_string(d.join(BEFORE)).expect("copy"), SOME);
    }

    #[test]
    fn a_missing_file_is_empty() {
        let d = dir("none");
        let c = Config::read(&d).expect("read");
        assert!(c.roots().is_empty());
        assert!(c.cloud().remote.is_empty());
    }
}
