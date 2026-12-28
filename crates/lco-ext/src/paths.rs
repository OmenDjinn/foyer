//! Where the host keeps things. Everything derives from a few roots so tests can put the whole
//! host under a temp folder and never touch the real home.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct HostPaths {
    /// `/usr/share/lutris-console/extensions`, dev builds: `extensions/` in the repo. Read-only.
    pub bundled: Vec<PathBuf>,
    /// `~/.local/share/lutris-console/extensions`
    pub user: PathBuf,
    /// `$LCO_EXTENSIONS_DIR`, colon separated (development and tests)
    pub extra: Vec<PathBuf>,
    /// `$XDG_DATA_HOME/lutris-console` (state.db, ext-data/)
    pub data_root: PathBuf,
    /// `$XDG_CACHE_HOME/lutris-console` (cache.db, ext-cache/, media/)
    pub cache_root: PathBuf,
    /// `$XDG_CONFIG_HOME/lutris-console` (extensions/<id>.toml, secrets/<id>.toml)
    pub config_root: PathBuf,
    /// `$XDG_STATE_HOME/lutris-console` (ext-logs/)
    pub state_root: PathBuf,
    /// `$XDG_RUNTIME_DIR/lutris-console` (ext-pids/)
    pub runtime_root: PathBuf,
}

impl HostPaths {
    /// From the real environment.
    pub fn from_env() -> HostPaths {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/"));
        let abs = |k: &str, d: PathBuf| match std::env::var_os(k).map(PathBuf::from) {
            Some(p) if p.is_absolute() => p,
            _ => d,
        };
        let data = abs("XDG_DATA_HOME", home.join(".local/share")).join("lutris-console");
        let cache = abs("XDG_CACHE_HOME", home.join(".cache")).join("lutris-console");
        let config = abs("XDG_CONFIG_HOME", home.join(".config")).join("lutris-console");
        let state = abs("XDG_STATE_HOME", home.join(".local/state")).join("lutris-console");
        let runtime = abs(
            "XDG_RUNTIME_DIR",
            std::env::temp_dir().join(format!("lco-run-{}", nix::unistd::getuid())),
        )
        .join("lutris-console");
        let extra = std::env::var("LCO_EXTENSIONS_DIR")
            .map(|v| {
                v.split(':')
                    .filter(|s| !s.is_empty())
                    .map(PathBuf::from)
                    .collect()
            })
            .unwrap_or_default();
        // a package's, and the ones scripts/install.sh put beside the shipped themes
        let mut bundled: Vec<PathBuf> = lco_base::installed::share("extensions")
            .into_iter()
            .chain([data.join("shipped-extensions")])
            .collect();
        if let Some(d) = std::env::var_os("LCO_BUNDLED_EXTENSIONS_DIR") {
            bundled = vec![PathBuf::from(d)];
        }
        HostPaths {
            bundled,
            user: data.join("extensions"),
            extra,
            data_root: data,
            cache_root: cache,
            config_root: config,
            state_root: state,
            runtime_root: runtime,
        }
    }

    /// Everything under one folder (tests, hidden runs).
    pub fn under(root: &Path) -> HostPaths {
        HostPaths {
            bundled: vec![root.join("bundled")],
            user: root.join("data/extensions"),
            extra: vec![],
            data_root: root.join("data"),
            cache_root: root.join("cache"),
            config_root: root.join("config"),
            state_root: root.join("state"),
            runtime_root: root.join("run"),
        }
    }

    pub fn state_db(&self) -> PathBuf {
        self.data_root.join("state.db")
    }
    pub fn cache_db(&self) -> PathBuf {
        self.cache_root.join("cache.db")
    }
    pub fn ext_data_dir(&self, id: &str) -> PathBuf {
        self.data_root.join("ext-data").join(id)
    }
    pub fn ext_cache_dir(&self, id: &str) -> PathBuf {
        self.cache_root.join("ext-cache").join(id)
    }
    pub fn media_dir(&self) -> PathBuf {
        self.cache_root.join("media")
    }
    pub fn log_file(&self, id: &str) -> PathBuf {
        self.state_root.join("ext-logs").join(format!("{id}.log"))
    }
    pub fn settings_file(&self, id: &str) -> PathBuf {
        self.config_root
            .join("extensions")
            .join(format!("{id}.toml"))
    }
    pub fn secrets_file(&self, id: &str) -> PathBuf {
        self.config_root.join("secrets").join(format!("{id}.toml"))
    }
    pub fn pid_dir(&self) -> PathBuf {
        self.runtime_root.join("ext-pids")
    }
}

/// The folders the host knows for `host.paths`, `$STEAM_ROOT`, `$LUTRIS_DATA` and `game_paths`
/// (r24-SB-5). `lutris_data` is the Lutris data folder the console uses. The Steam root is found
/// in the two usual places; `game_dirs` (what `game_paths` shows a sandboxed extension) holds
/// only its `steamapps` folder, never the whole root (that has logins and tokens).
/// Library folders on other drives (`libraryfolders.vdf`) come with the Steam extension.
pub fn discover_known_paths(
    home: Option<&Path>,
    lutris_data: Option<&Path>,
) -> HashMap<String, Vec<String>> {
    let mut m: HashMap<String, Vec<String>> = HashMap::new();
    let text = |p: &Path| p.to_string_lossy().into_owned();
    if let Some(d) = lutris_data {
        m.insert("lutris_data".into(), vec![text(d)]);
    }
    if let Some(h) = home.filter(|h| h.is_absolute()) {
        for rel in [".local/share/Steam", ".steam/steam"] {
            if let Ok(root) = h.join(rel).canonicalize()
                && root.join("steamapps").is_dir()
            {
                m.insert("game_dirs".into(), vec![text(&root.join("steamapps"))]);
                m.insert("steam_root".into(), vec![text(&root)]);
                break;
            }
        }
    }
    m
}

/// Variables permitted in `fs_read` / `fs_write` entries.
#[derive(Debug, Clone, Default)]
pub struct PathVars(pub HashMap<String, String>);

impl PathVars {
    pub fn from_env(extra: &HashMap<String, Vec<String>>) -> PathVars {
        let mut m = HashMap::new();
        let home = std::env::var("HOME").unwrap_or_else(|_| "/".into());
        m.insert("HOME".into(), home.clone());
        m.insert(
            "XDG_DATA_HOME".into(),
            std::env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{home}/.local/share")),
        );
        m.insert(
            "XDG_CACHE_HOME".into(),
            std::env::var("XDG_CACHE_HOME").unwrap_or_else(|_| format!("{home}/.cache")),
        );
        for (k, key) in [("STEAM_ROOT", "steam_root"), ("LUTRIS_DATA", "lutris_data")] {
            if let Some(v) = extra.get(key).and_then(|v| v.first()) {
                m.insert(k.into(), v.clone());
            }
        }
        PathVars(m)
    }

    /// Replace `$NAME` and `${NAME}` for the known names. Unknown names stay unexpanded
    /// (and so never match a real path).
    pub fn expand(&self, s: &str) -> String {
        let mut out = s.to_string();
        let mut names: Vec<&String> = self.0.keys().collect();
        names.sort_by_key(|n| std::cmp::Reverse(n.len()));
        for n in names {
            out = out
                .replace(&format!("${{{n}}}"), &self.0[n])
                .replace(&format!("${n}"), &self.0[n]);
        }
        out
    }

    /// Is `p` inside one of the permitted roots (after expansion, symlinks resolved)?
    pub fn inside(&self, roots: &[String], p: &Path) -> bool {
        let Ok(p) = p.canonicalize() else {
            return false;
        };
        roots.iter().any(|r| {
            let e = self.expand(r);
            !e.contains('$')
                && Path::new(&e)
                    .canonicalize()
                    .map(|root| p.starts_with(&root))
                    .unwrap_or(false)
        })
    }
}
