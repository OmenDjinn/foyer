//! Protocol 1.3, a mod manager for a game (protocol.md 5.8): the game's own folder in the sandbox (`game_files`), the
//! list of mods (`mods.list`) and the calls that change it (`mods.act`, `mods.install`).

use super::*;
use crate::game_files::{GameFolder, find, prefix_busy};
use crate::manifest::game_files_appid;

/// The acts of `mods.act`.
pub const MOD_ACTS: &[&str] = &["enable", "disable", "up", "down", "move", "remove", "apply"];
/// Mods one `mods.list` answer may hold; the rest is cut.
pub const MAX_MODS: usize = 1000;

/// One mod of a game, as its manager tells it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ModRow {
    pub id: String,
    pub name: String,
    pub version: String,
    /// what it is or where it comes from, one line
    pub detail: String,
    pub on: bool,
    /// its place in the load order, 1 = first; 0 when it has none
    pub order: u32,
    /// the user may move it
    pub movable: bool,
    /// something the user should know about it
    pub note: String,
}

/// The mods of a game.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ModList {
    pub title: String,
    pub summary: String,
    /// a warning or a reason, shown over the list
    pub notice: String,
    /// the user may change the list now (not while the game runs)
    pub can_change: bool,
    pub rows: Vec<ModRow>,
}

/// A mod file for the manager to add.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModFile {
    pub path: PathBuf,
    pub name: String,
    pub version: String,
    /// Nexus Mods' numbers of the mod and the file, 0 when it came from elsewhere
    pub mod_id: u64,
    pub file_id: u64,
}

/// Plain text on one line.
fn one_line(s: &str, most: usize) -> String {
    plain_text(s, most)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The host's own no, before the extension is asked.
fn refused(why: &str) -> CallError {
    CallError::Remote {
        code: codes::UNAVAILABLE,
        message: why.into(),
        data: None,
    }
}

/// `mods.list` as the page may show it: plain text, bounded, ids unique.
pub fn mods_list_clean(v: &Value) -> ModList {
    let text = |v: &Value, k: &str, most: usize| -> String {
        one_line(v.get(k).and_then(|x| x.as_str()).unwrap_or(""), most)
    };
    let flag = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_bool()).unwrap_or(false);
    let mut seen = HashSet::new();
    let rows = v
        .get("rows")
        .and_then(|r| r.as_array())
        .into_iter()
        .flatten()
        .filter_map(|r| {
            // the id goes back to the extension as it came: refused, not cut, when it is too long
            let id = r.get("id")?.as_str()?;
            if id.is_empty()
                || id.len() > 300
                || id.chars().any(char::is_control)
                || !seen.insert(id.to_string())
            {
                return None;
            }
            let name = text(r, "name", 120);
            Some(ModRow {
                id: id.to_string(),
                name: if name.is_empty() {
                    one_line(id, 120)
                } else {
                    name
                },
                version: text(r, "version", 40),
                detail: text(r, "detail", 200),
                on: flag(r, "on"),
                order: r
                    .get("order")
                    .and_then(|o| o.as_u64())
                    .map_or(0, |o| o.min(99_999) as u32),
                movable: flag(r, "movable"),
                note: text(r, "note", 300),
            })
        })
        .take(MAX_MODS)
        .collect();
    ModList {
        title: text(v, "title", 80),
        summary: text(v, "summary", 120),
        notice: text(v, "notice", 300),
        can_change: flag(v, "can_change"),
        rows,
    }
}

impl ExtHost {
    /// The game `appid` as Steam has it installed.
    pub(super) fn game_folder(&self, appid: u32) -> Option<GameFolder> {
        let roots: Vec<PathBuf> = self
            .inner
            .cfg
            .known_paths
            .get("steam_root")
            .map(|v| v.iter().map(PathBuf::from).collect())
            .unwrap_or_default();
        find(&roots, appid)
    }

    /// The folders of the games in `game_files` that are installed.
    pub(super) fn game_folders(&self, m: &Manifest) -> Vec<GameFolder> {
        m.permissions
            .game_files
            .iter()
            .filter_map(|g| game_files_appid(g))
            .filter_map(|id| self.game_folder(id))
            .collect()
    }

    /// `game` as the extension of `m` sees it. The library keeps no folder for a Steam game, so with `game_paths` the
    /// folder comes from Steam's own files.
    pub(super) fn wire_game(&self, m: &Manifest, game: &GameRef) -> Value {
        let mut v = game.wire(m.permissions.game_paths);
        if m.permissions.game_paths
            && game.dir.is_none()
            && let Some(id) = game.ids.get("steam_appid").and_then(|a| a.parse().ok())
            && let Some(g) = self.game_folder(id)
            && let Some(dir) = g.dir.to_str()
        {
            v["dir"] = json!(dir);
        }
        v
    }

    /// The enabled mod manager of `game`: the first extension of kind mods whose `game_files` names it.
    pub fn mods_manager(&self, game: &GameRef) -> Option<String> {
        let appid: u32 = game.ids.get("steam_appid")?.parse().ok()?;
        // asked on every opening of a game's Options: not through `list()`, which reads settings files and the keyring
        let ids: Vec<String> = self.inner.exts.read().unwrap().keys().cloned().collect();
        ids.into_iter()
            .filter(|id| {
                self.manages(id, appid)
                    .and_then(|e| e.manifest())
                    .is_some_and(|m| m.has_kind("mods"))
            })
            .find(|id| {
                self.inner
                    .state
                    .lock()
                    .unwrap()
                    .ext_state(id)
                    .is_ok_and(|s| s.enabled)
            })
    }

    /// An installed extension is made for the mods of `game`, switched on or not. Asked as often as `mods_manager`.
    pub fn mods_managed(&self, game: &GameRef) -> bool {
        let Some(appid) = (game.ids.get("steam_appid")).and_then(|a| a.parse::<u32>().ok()) else {
            return false;
        };
        let ids: Vec<String> = self.inner.exts.read().unwrap().keys().cloned().collect();
        ids.iter().any(|id| {
            self.manages(id, appid)
                .and_then(|e| e.manifest())
                .is_some_and(|m| m.has_kind("mods"))
        })
    }

    /// The name of an extension that would look after the mods of `game` but is switched off.
    pub fn mods_manager_off(&self, game: &GameRef) -> Option<String> {
        let appid: u32 = game.ids.get("steam_appid")?.parse().ok()?;
        self.list()
            .into_iter()
            .filter(|i| !i.enabled && i.kinds.iter().any(|k| k == "mods"))
            .find(|i| self.manages(&i.id, appid).is_some())
            .map(|i| i.name)
    }

    fn manages(&self, ext_id: &str, appid: u32) -> Option<Arc<Ext>> {
        let e = self.ext(ext_id)?;
        e.manifest()?
            .permissions
            .game_files
            .iter()
            .any(|g| game_files_appid(g) == Some(appid))
            .then_some(e)
    }

    /// Where the files of `game` are and what stands in the way of changing them, for the calls below.
    fn files_param(&self, ext_id: &str, game: &GameRef) -> Result<(Arc<Ext>, Value), CallError> {
        let appid = game
            .ids
            .get("steam_appid")
            .and_then(|a| a.parse::<u32>().ok())
            .ok_or_else(|| refused("this game is not from Steam"))?;
        let e = self
            .manages(ext_id, appid)
            .ok_or_else(|| refused("this extension does not look after this game"))?;
        let g = self
            .game_folder(appid)
            .ok_or_else(|| refused("the game is not installed"))?;
        let prefix = g.prefix();
        let busy = prefix.as_deref().is_some_and(prefix_busy);
        Ok((
            e,
            json!({
                "dir": g.dir, "prefix": prefix, "mods_dir": g.mods_dir, "build": g.build, "updating": g.updating,
                "running": game.running, "prefix_busy": busy,
            }),
        ))
    }

    /// The folder the mods of `game` are kept in, on the game's own disk; `None` when it is not installed.
    pub fn mods_dir(&self, game: &GameRef) -> Option<PathBuf> {
        let appid = game.ids.get("steam_appid")?.parse().ok()?;
        self.game_folder(appid).map(|g| g.mods_dir)
    }

    /// `mods.list`: the mods of the game, first in the load order first.
    pub fn mods_list(&self, ext_id: &str, game: &GameRef) -> Result<ModList, CallError> {
        let (_, files) = self.files_param(ext_id, game)?;
        let v = self.call(
            ext_id,
            "mods.list",
            json!({"game": game.wire(false), "files": files}),
            None,
            None,
        )?;
        Ok(mods_list_clean(&v))
    }

    /// `mods.act`: one change to the list ([`MOD_ACTS`]); `to` is the new place (1 = first) for "move". The answer is
    /// `{ok, toast?}`, the toast plain. It may take minutes (files are copied); the extension keeps it alive with
    /// `host.progress`.
    pub fn mods_act(
        &self,
        ext_id: &str,
        game: &GameRef,
        act: &str,
        id: &str,
        to: Option<u32>,
        cancel: Option<&AtomicBool>,
    ) -> Result<Value, CallError> {
        if !MOD_ACTS.contains(&act) {
            return Err(refused("no such change"));
        }
        let mut p = json!({"act": act, "id": id});
        if let Some(t) = to {
            p["to"] = json!(t);
        }
        self.mods_change(ext_id, game, "mods.act", p, cancel)
    }

    /// `mods.install`: add a downloaded file to the mods of the game.
    pub fn mods_install(
        &self,
        ext_id: &str,
        game: &GameRef,
        file: &ModFile,
        cancel: Option<&AtomicBool>,
    ) -> Result<Value, CallError> {
        let p = json!({
            "path": file.path, "name": file.name, "version": file.version,
            "nexus": {"mod_id": file.mod_id, "file_id": file.file_id},
        });
        self.mods_change(ext_id, game, "mods.install", p, cancel)
    }

    fn mods_change(
        &self,
        ext_id: &str,
        game: &GameRef,
        method: &str,
        mut params: Value,
        cancel: Option<&AtomicBool>,
    ) -> Result<Value, CallError> {
        let (e, files) = self.files_param(ext_id, game)?;
        let job = e.manifest().map_or(3600, |m| m.limits.job());
        params["game"] = game.wire(false);
        params["files"] = files;
        let v = self.call_long(&e, method, params, Duration::from_secs(job), cancel)?;
        let mut out = json!({"ok": v.get("ok").and_then(|o| o.as_bool()).unwrap_or(false)});
        if let Some(t) = v.get("toast").and_then(|t| t.as_str()) {
            let t = one_line(t, 300);
            if !t.is_empty() {
                out["toast"] = json!(t);
            }
        }
        Ok(out)
    }
}
