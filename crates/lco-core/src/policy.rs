//! Where the console may write Lutris data: one value, [`WritePolicy`], resolved once at start
//! (spec 4.9, D70, R2-2, R2-3).
//!
//! * [`WritePolicy::Real`]: a normal run on the user's own Lutris data.
//! * [`WritePolicy::Fixture`]: a test run whose Lutris folder lies under a `.lco-fixture` marker
//!   ([`find_marker`]); only games with an id from [`FIXTURE_ID_MIN`] up are written, unless the marker
//!   says `mode=copy` (a disposable copy, `scripts/live-backup.sh`).
//! * [`WritePolicy::Off`]: everything else (test mode without a marker, the demo
//!   fallback). Nothing is written.
//!
//! A missing or wrong variable gives `Off`, never `Real`. "The real folder" is found from the passwd
//! home (`getpwuid`), never from `$HOME` or `XDG_DATA_HOME`, which a fixture run overrides.
//! The functions that decide are pure (every input is an argument) so the tables of 4.9 are unit tests.

use crate::paths::{ENV_DATA_DIR, LutrisPaths};
use crate::{Error, Result};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The marker file `tests/fixture/build_fixture.py` (and `scripts/live-backup.sh`) writes at the top
/// of a fixture or a scratch copy.
pub const MARKER: &str = ".lco-fixture";
/// Games with an id from here up are the synthetic fixture's (`tests/fixture/build_fixture.py`).
pub const FIXTURE_ID_MIN: i64 = 900_000;

/// A marker found by [`find_marker`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marker {
    /// The folder that holds the `.lco-fixture` file (canonical).
    pub dir: PathBuf,
    /// The marker has the line `mode=copy`: the whole folder is a disposable copy, any game id may be written.
    pub copy: bool,
}

/// A fixture root and the marker that allows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureRoot {
    /// The Lutris data folder of the fixture (canonical).
    pub root: PathBuf,
    /// The marker above (or in) it.
    pub marker: Marker,
}

/// Where the console may write Lutris data (pga.db flags and categories, the helper's yml writes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WritePolicy {
    /// The user's own Lutris data, written.
    Real,
    /// A fixture or scratch copy under a marker, written (game ids from [`FIXTURE_ID_MIN`] only, unless
    /// the marker says `mode=copy`).
    Fixture(FixtureRoot),
    /// Nothing is written; the text says why (for the log).
    Off(String),
}

impl WritePolicy {
    /// May a write go to the database at `pga`? `Real`: yes. `Fixture`: only a database inside the
    /// fixture root (after `canonicalize`; a `pga_path` from `lutris.conf` that points elsewhere is
    /// refused). `Off`: never. The error is [`Error::NotWritten`].
    pub fn check_db(&self, pga: &Path) -> Result<()> {
        match self {
            WritePolicy::Real => Ok(()),
            WritePolicy::Off(why) => Err(Error::NotWritten(why.clone())),
            WritePolicy::Fixture(f) => {
                let inside = pga
                    .canonicalize()
                    .ok()
                    .is_some_and(|p| p.starts_with(&f.root));
                if inside {
                    Ok(())
                } else {
                    Err(Error::NotWritten(format!(
                        "{} is not inside the fixture {}",
                        pga.display(),
                        f.root.display()
                    )))
                }
            }
        }
    }

    /// [`check_db`](Self::check_db), and under `Fixture` the game id rule: an id from
    /// [`FIXTURE_ID_MIN`] up, or any id when the marker says `mode=copy`.
    pub fn check_game(&self, pga: &Path, game_id: i64) -> Result<()> {
        self.check_db(pga)?;
        match self {
            WritePolicy::Fixture(f) if !f.marker.copy && game_id < FIXTURE_ID_MIN => {
                Err(Error::NotWritten(format!(
                    "game {game_id} is not a fixture game (ids from {FIXTURE_ID_MIN})"
                )))
            }
            _ => Ok(()),
        }
    }

    /// May the Properties page write the yml of `game_id` in the Lutris folder `root` (the helper's
    /// `apply` and `restore`, spec 4.4)? [`check_game`](Self::check_game) on `root` (under `Fixture` the
    /// folder must be inside the fixture), then the live-round guard `live` (spec 11, L0): with
    /// `LCO_LIVE_GAME_ID` set only that game, and with `none` no game, is written, under every policy.
    pub fn check_yml_save(&self, root: &Path, game_id: i64, live: &LiveGuard) -> Result<()> {
        self.check_game(root, game_id)?;
        live.check(game_id)
    }

    /// True for [`WritePolicy::Off`].
    pub fn is_off(&self) -> bool {
        matches!(self, WritePolicy::Off(_))
    }

    // `backup_dir` (the policy's backup folder) is in `categories/backup.rs`, beside the backup code
}

/// The variable `scripts/live-run.sh` sets for the console of the live round (spec 11, L0; review 3,
/// safety-9): a Lutris game id, or `none`.
pub const ENV_LIVE_GAME_ID: &str = "LCO_LIVE_GAME_ID";

/// The live-round guard on Properties saves: which game's yml the console may write in this run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveGuard {
    /// [`ENV_LIVE_GAME_ID`] is not set: an ordinary run, no extra rule.
    Unset,
    /// `none`: no game's Properties may be saved (L1 needs none).
    NoGame,
    /// Only this Lutris game id may be saved.
    Game(i64),
    /// Set to anything else (empty, not a number): every save is refused, the value is kept for the
    /// message.
    Invalid(String),
}

impl LiveGuard {
    /// The guard of a value of [`ENV_LIVE_GAME_ID`] (`None`: not set).
    pub fn parse(value: Option<&str>) -> LiveGuard {
        match value {
            None => LiveGuard::Unset,
            Some("none") => LiveGuard::NoGame,
            Some(v) => match v.parse::<i64>() {
                Ok(id) if id > 0 && !v.starts_with('+') => LiveGuard::Game(id),
                _ => LiveGuard::Invalid(v.to_string()),
            },
        }
    }

    /// The guard of this process ([`ENV_LIVE_GAME_ID`]; a value that is not UTF-8 is `Invalid`).
    pub fn from_env() -> LiveGuard {
        match std::env::var_os(ENV_LIVE_GAME_ID) {
            None => LiveGuard::Unset,
            Some(v) => match v.to_str() {
                Some(t) => LiveGuard::parse(Some(t)),
                None => LiveGuard::Invalid(v.to_string_lossy().into_owned()),
            },
        }
    }

    /// May the yml of `game_id` be written under this guard? The error is [`Error::NotWritten`] with the
    /// reason the console logs and shows.
    pub fn check(&self, game_id: i64) -> Result<()> {
        match self {
            LiveGuard::Unset => Ok(()),
            LiveGuard::Game(id) if *id == game_id => Ok(()),
            LiveGuard::Game(id) => Err(Error::NotWritten(format!(
                "live round: {ENV_LIVE_GAME_ID}={id}, so game {game_id} is not saved"
            ))),
            LiveGuard::NoGame => Err(Error::NotWritten(format!(
                "live round: {ENV_LIVE_GAME_ID}=none, so no game's Properties are saved"
            ))),
            LiveGuard::Invalid(v) => Err(Error::NotWritten(format!(
                "live round: {ENV_LIVE_GAME_ID}={v:?} is not a game id or none, so nothing is saved"
            ))),
        }
    }
}

/// "Test mode", one predicate for all of 4.9 (r28-LD-6): the environment says so (`LCO_TEST_MODE` or
/// the sandbox marker `LGUI_FIXTURE`; the caller passes `lco_desktop::fakes_required()`), or the
/// arguments hold `--test-mode` (`--script` and `--fake` are gone from the app and decide nothing).
pub fn is_test_mode(args: &[String], env_says_test: bool) -> bool {
    env_says_test || args.iter().any(|a| a == "--test-mode")
}

/// The login home from the passwd database (`getpwuid`), never `$HOME`.
pub fn passwd_home() -> Option<PathBuf> {
    nix::unistd::User::from_uid(nix::unistd::getuid())
        .ok()
        .flatten()
        .map(|u| u.dir)
}

/// The user's real Lutris data folder: `<passwd home>/.local/share/lutris`, canonical when it exists.
pub fn real_lutris_dir(passwd_home: &Path) -> PathBuf {
    let d = passwd_home.join(".local/share/lutris");
    d.canonicalize().unwrap_or(d)
}

/// The user's Lutris folders, both: the one of the system's Lutris and the one of Foyer's own. No test run works in either.
pub fn real_lutris_dirs(passwd_home: &Path) -> [PathBuf; 2] {
    let own = passwd_home
        .join(".local/share")
        .join(lco_base::parts::OWN_LUTRIS);
    [
        real_lutris_dir(passwd_home),
        own.canonicalize().unwrap_or(own),
    ]
}

/// Is `path` in one of [`real_lutris_dirs`]?
pub fn in_real_lutris(passwd_home: &Path, path: &Path) -> bool {
    (real_lutris_dirs(passwd_home).iter()).any(|d| path.starts_with(d))
}

/// The one marker lookup (R2-2), used by the policy, the helper (in Python, the same rule) and the
/// helper-test guard. `root` is made absolute with `canonicalize` (a missing root has no marker), then
/// `root` and each parent are tried, nearest first; the first folder that holds a regular file
/// `.lco-fixture` (not a link) is the marker folder. The walk stops before the passwd home and before
/// `/`: a marker in the real home, in a folder above it, or in `/` is never seen.
pub fn find_marker(root: &Path) -> Option<Marker> {
    find_marker_with(root, passwd_home().as_deref())
}

/// [`find_marker`] with the passwd home given (tests).
pub fn find_marker_with(root: &Path, passwd_home: Option<&Path>) -> Option<Marker> {
    let root = root.canonicalize().ok()?;
    let home = passwd_home.map(|h| h.canonicalize().unwrap_or_else(|_| h.to_path_buf()));
    for dir in root.ancestors() {
        if dir.parent().is_none() {
            break; // `/`
        }
        if home.as_deref().is_some_and(|h| h.starts_with(dir)) {
            break; // the passwd home or a folder above it
        }
        let f = dir.join(MARKER);
        let regular = std::fs::symlink_metadata(&f).is_ok_and(|m| m.file_type().is_file());
        if regular {
            let copy = std::fs::read_to_string(&f)
                .map(|t| t.split_whitespace().any(|w| w == "mode=copy"))
                .unwrap_or(false);
            return Some(Marker {
                dir: dir.to_path_buf(),
                copy,
            });
        }
    }
    None
}

/// The XDG folders [`fixture_env_with`] checks, with their default under `HOME`.
const XDG_HOMES: [(&str, &str); 4] = [
    ("XDG_DATA_HOME", ".local/share"),
    ("XDG_CONFIG_HOME", ".config"),
    ("XDG_CACHE_HOME", ".cache"),
    ("XDG_STATE_HOME", ".local/state"),
];

/// Is this process's own environment a fixture's (spec 4.9, "A test run never starts the installed
/// helper")? The rule of `helper/tests/_guard.py`: `HOME` lies under a folder that [`find_marker_with`]
/// finds (never the passwd home or a folder above it), and the data, config, cache and state folders
/// (`XDG_DATA_HOME`, `XDG_CONFIG_HOME`, `XDG_CACHE_HOME`, `XDG_STATE_HOME`, or their default under
/// `HOME`) resolve inside that folder, links followed. `Ok` is the marker; `Err` says why not.
pub fn fixture_env_with(
    get: &dyn Fn(&str) -> Option<OsString>,
    passwd_home: Option<&Path>,
) -> std::result::Result<Marker, String> {
    let home = get("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| "HOME is not set".to_string())?;
    let marker = find_marker_with(&home, passwd_home)
        .ok_or_else(|| format!("HOME {} is not inside a {MARKER} folder", home.display()))?;
    for (var, rel) in XDG_HOMES {
        let (shown, dir) = match get(var).filter(|v| !v.is_empty()) {
            Some(v) => (
                format!("{var}={}", Path::new(&v).display()),
                PathBuf::from(v),
            ),
            None => (format!("HOME/{rel}"), home.join(rel)),
        };
        if !resolves_inside(&dir, &marker.dir) {
            return Err(format!(
                "{shown} is not inside the fixture {}",
                marker.dir.display()
            ));
        }
    }
    Ok(marker)
}

/// Does the absolute path `p` resolve inside `dir` (canonical)? Its nearest existing folder is
/// canonicalized and the rest of the path added, as `realpath` does for a path that does not exist
/// yet; a `..` in that rest cannot be resolved, so it is refused.
fn resolves_inside(p: &Path, dir: &Path) -> bool {
    if !p.is_absolute() {
        return false;
    }
    for up in p.ancestors() {
        if let Ok(real) = up.canonicalize() {
            let rest = p.strip_prefix(up).unwrap_or(Path::new(""));
            if rest
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
            {
                return false;
            }
            return real.join(rest).starts_with(dir);
        }
    }
    false
}

/// Everything [`resolve`] decides on, read once at start by the caller.
#[derive(Debug, Clone, Default)]
pub struct PolicyInput {
    /// [`is_test_mode`].
    pub test_mode: bool,
    /// `LCO_LUTRIS_DATA_DIR` (read only in test mode; outside test mode it is ignored).
    pub data_dir_var: Option<PathBuf>,
    /// The library was loaded from the real Lutris data (not the demo fallback).
    pub loaded_real: bool,
    /// `LGUI_FIXTURE` is set (the hidden sandbox).
    pub sandbox_marker: bool,
    /// [`passwd_home`].
    pub passwd_home: Option<PathBuf>,
}

impl PolicyInput {
    /// The inputs from the process environment and the arguments: `env_says_test` is
    /// `lco_desktop::fakes_required()`, `loaded_real` whether the library came from the real data.
    pub fn from_env(args: &[String], env_says_test: bool, loaded_real: bool) -> Self {
        let test_mode = is_test_mode(args, env_says_test);
        PolicyInput {
            test_mode,
            // read only in test mode (F7)
            data_dir_var: std::env::var_os(ENV_DATA_DIR)
                .filter(|v| test_mode && !v.is_empty())
                .map(PathBuf::from),
            loaded_real,
            sandbox_marker: std::env::var_os("LGUI_FIXTURE").is_some_and(|v| !v.is_empty()),
            passwd_home: passwd_home(),
        }
    }
}

/// The fixture rule shared by the app and the command line: test mode, `LCO_LUTRIS_DATA_DIR` set, a
/// marker for it, and the root is not the real Lutris folder (or under it).
fn fixture_of(
    data_dir_var: Option<&Path>,
    passwd_home: Option<&Path>,
) -> std::result::Result<FixtureRoot, String> {
    let var = data_dir_var.ok_or_else(|| format!("test mode without {ENV_DATA_DIR}"))?;
    let root = var
        .canonicalize()
        .map_err(|e| format!("{ENV_DATA_DIR}={}: {e}", var.display()))?;
    if let Some(h) = passwd_home
        && in_real_lutris(h, &root)
    {
        return Err(format!("{} is the real Lutris data folder", root.display()));
    }
    let marker = find_marker_with(&root, passwd_home)
        .ok_or_else(|| format!("no {MARKER} marker for {}", root.display()))?;
    Ok(FixtureRoot { root, marker })
}

/// The app's policy (the table of 4.9). `Real`: not test mode, the library loaded from the real Lutris
/// data, no sandbox marker. `Fixture(root)`: test mode, `LCO_LUTRIS_DATA_DIR` set, a marker found for
/// it, and it is not the real folder. `Off`: everything else.
pub fn resolve(i: &PolicyInput) -> WritePolicy {
    if !i.test_mode {
        // LCO_LUTRIS_DATA_DIR is not read outside test mode (F7)
        return if i.loaded_real && !i.sandbox_marker {
            WritePolicy::Real
        } else if i.sandbox_marker {
            WritePolicy::Off("sandbox marker without test mode".into())
        } else {
            WritePolicy::Off("the library was not loaded from the real Lutris data".into())
        };
    }
    match fixture_of(i.data_dir_var.as_deref(), i.passwd_home.as_deref()) {
        Ok(f) => WritePolicy::Fixture(f),
        Err(why) => WritePolicy::Off(why),
    }
}

/// The policy of the command-line entries (`cats restore`; R2-3), which run before the config and the
/// library. `Real`: not test mode, `root` (from `LutrisPaths::discover()`) is the passwd home's Lutris
/// folder and its pga.db opens read-write with the tables `games` and `categories`
/// (`root_has_tables`, see [`pga_has_lutris_tables`]). In test mode: `Fixture` by the marker rule, else
/// `Off`. Never `Real` in test mode.
pub fn resolve_cli(
    test_mode: bool,
    root: &Path,
    data_dir_var: Option<&Path>,
    passwd_home: Option<&Path>,
    root_has_tables: bool,
) -> WritePolicy {
    if test_mode {
        return match fixture_of(data_dir_var, passwd_home) {
            Ok(f) => WritePolicy::Fixture(f),
            Err(why) => WritePolicy::Off(why),
        };
    }
    let Some(home) = passwd_home else {
        return WritePolicy::Off("no passwd home".into());
    };
    let canon = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    if !real_lutris_dirs(home).contains(&canon) {
        return WritePolicy::Off(format!(
            "{} is not the Lutris folder of the login home",
            root.display()
        ));
    }
    if !root_has_tables {
        return WritePolicy::Off(format!(
            "{}: no Lutris database with the tables games and categories",
            root.display()
        ));
    }
    WritePolicy::Real
}

/// Does `pga` open read-write (never created) and hold the Lutris tables `games` and `categories`?
/// Opening read-write writes nothing.
pub fn pga_has_lutris_tables(pga: &Path) -> bool {
    use rusqlite::{Connection, OpenFlags};
    let Ok(con) = Connection::open_with_flags(
        pga,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        return false;
    };
    let n: rusqlite::Result<i64> = con.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('games', 'categories')",
        [],
        |r| r.get(0),
    );
    n.is_ok_and(|n| n == 2)
}

/// The `--state-db <file>` rule (R2-3): accepted only under `Fixture`, and only for a file whose own
/// folder has a marker by [`find_marker`]. Returns the file or why it is refused.
pub fn state_db_arg_allowed(
    policy: &WritePolicy,
    file: &Path,
    passwd_home: Option<&Path>,
) -> std::result::Result<PathBuf, String> {
    if !matches!(policy, WritePolicy::Fixture(_)) {
        return Err("--state-db is accepted only in a test run on a fixture".into());
    }
    let dir = file
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if find_marker_with(dir, passwd_home).is_none() {
        return Err(format!(
            "--state-db {}: its folder has no {MARKER} marker",
            file.display()
        ));
    }
    Ok(file.to_path_buf())
}

/// Lutris's paths for this run: the one resolver of 4.9 (F7). Outside test mode `LCO_LUTRIS_DATA_DIR`
/// is ignored and the folders are the ones Lutris itself uses (the XDG rules of
/// [`LutrisPaths::discover_with`] without the variable), so a variable exported by mistake never aims a
/// read or a write at another folder. In test mode, and always in this crate's own unit tests
/// (`cfg(test)`), the variable must be set and a marker found for it ([`find_marker`]), else
/// [`Error::NotWritten`]: a test run never resolves the user's real Lutris folder. `test_mode` is
/// [`is_test_mode`]. The app and the command-line entries find the folder only through this.
pub fn discover_paths(test_mode: bool) -> Result<LutrisPaths> {
    discover_paths_with(
        test_mode || cfg!(test),
        &|k| std::env::var_os(k),
        passwd_home().as_deref(),
    )
}

/// [`discover_paths`] with the environment lookup and the passwd home given (tests).
pub fn discover_paths_with(
    test_mode: bool,
    get: &dyn Fn(&str) -> Option<OsString>,
    passwd_home: Option<&Path>,
) -> Result<LutrisPaths> {
    if !test_mode {
        return Ok(LutrisPaths::discover_with(&|k| {
            if k == ENV_DATA_DIR { None } else { get(k) }
        }));
    }
    let var = get(ENV_DATA_DIR).filter(|v| !v.is_empty());
    fixture_of(var.as_deref().map(Path::new), passwd_home).map_err(Error::NotWritten)?;
    Ok(LutrisPaths::discover_with(get))
}

#[cfg(test)]
#[path = "policy_tests.rs"]
mod tests;
