//! The environment variables of a Lutris game, read from Lutris's own files the way Lutris merges
//! them. Read only. SPDX-License-Identifier: GPL-3.0-only
//!
//! Lutris takes a game's env from three files, each one's `system: env:`: `system.yml` (every game),
//! `runners/<runner>.yml` (every game of the runner), then `games/<configpath>.yml`. A later level
//! always wins, an empty value included, exactly as Lutris's `merge_to_system_config` does
//! (`existing_env.update(config["env"])`): a game's `PRESENTMON_LAYER: ''` switches off a global `1`.
//! Lutris passes an empty value on as an empty variable (only a missing value, YAML null, is left out).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_yaml::Value;

/// The `<section>: env:` mapping of one YAML file (`section` `None`: the top-level `env:`). Empty when
/// the file is missing, unreadable or has none.
///
/// Lutris reads these files with PyYAML and turns a value into text with Python's `str()`. Matched here:
/// a boolean becomes `True` or `False` (not `true`/`false`), a null (a key with no value) is left out,
/// and an entry whose key is not a string (a bare `1`, a bare `true`) is left out. Not matched, because
/// the console writes quoted strings and only a hand-edited file can show them: PyYAML reads `010` as
/// 8, `0x10` as 16, `1e3` as the text `1e3`, an unquoted `yes`/`no`/`on`/`off` as a boolean, and applies
/// merge keys (`<<:`); this reader gives numbers as `serde_yaml` prints them and ignores merge keys.
pub fn yaml_env(path: &Path, section: Option<&str>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Ok(text) = std::fs::read_to_string(path) else {
        return out;
    };
    let Ok(doc) = serde_yaml::from_str::<Value>(&text) else {
        return out;
    };
    let node = match section {
        Some(s) => doc.get(s).and_then(|v| v.get("env")),
        None => doc.get("env"),
    };
    if let Some(Value::Mapping(m)) = node {
        for (k, v) in m {
            let Value::String(key) = k else { continue };
            let key = key.clone();
            let val = match v {
                Value::String(s) => s.clone(),
                Value::Bool(b) => if *b { "True" } else { "False" }.to_string(),
                Value::Number(n) => n.to_string(),
                _ => continue,
            };
            // what no environment can hold (Lutris drops empty names too)
            if key.is_empty() || key.contains(['=', '\0']) || val.contains('\0') {
                continue;
            }
            out.insert(key, val);
        }
    }
    out
}

/// The `system: env:` of the first of `paths` that is a file (empty when none is).
pub fn first_env(paths: &[PathBuf]) -> BTreeMap<String, String> {
    for p in paths {
        if p.is_file() {
            return yaml_env(p, Some("system"));
        }
    }
    BTreeMap::new()
}

/// The files of one level: `name` in each of `dirs`, in that order (Lutris's config folder first).
fn level(dirs: &[&Path], name: &Path) -> Vec<PathBuf> {
    dirs.iter().map(|d| d.join(name)).collect()
}

/// The `system.yml` level, the `runners/<runner>.yml` level and the `games/<configpath>.yml` level, as
/// file lists in lookup order. An empty `runner` or `configpath` has no level.
pub fn levels(dirs: &[&Path], runner: &str, configpath: &str) -> Vec<Vec<PathBuf>> {
    let mut out = vec![level(dirs, Path::new("system.yml"))];
    if !runner.is_empty() {
        out.push(level(
            dirs,
            &Path::new("runners").join(format!("{runner}.yml")),
        ));
    }
    if !configpath.is_empty() {
        out.push(level(
            dirs,
            &Path::new("games").join(format!("{configpath}.yml")),
        ));
    }
    out
}

/// The env Lutris gives a game: the system level, then the runner's, then the game's, a later one
/// winning. `dirs` are where Lutris keeps its files, looked up in order. Lutris itself reads ALL of
/// them from ONE folder (`~/.config/lutris` when that exists, else its data folder), so callers pass
/// exactly that one ([`crate::paths::LutrisPaths::settings_dir`]); with more than one, each file comes
/// from the first folder that has it. The result may hold empty values.
pub fn merged_env(dirs: &[&Path], runner: &str, configpath: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for files in levels(dirs, runner, configpath) {
        out.extend(first_env(&files));
    }
    out
}

/// The `game: appid:` of a Lutris game file (a Steam game's appid), `None` when it has none.
pub fn game_appid(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let doc = serde_yaml::from_str::<Value>(&text).ok()?;
    match doc.get("game")?.get("appid")? {
        Value::String(s) => Some(s.trim().to_string()).filter(|s| !s.is_empty()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Whether a YAML value is true the way Python's `if value:` sees it.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Sequence(s) => !s.is_empty(),
        Value::Mapping(m) => !m.is_empty(),
        _ => false,
    }
}

/// Whether the game file tells Lutris's Steam runner to start the game without Steam. Lutris's
/// `steam.py` `play()` does that when the game's `game:` section has `run_without_steam` true AND a
/// `steamless_binary` that is not empty (`if game_config.get("run_without_steam") and binary_path`);
/// both are game-level options, so no other level counts. A missing or unreadable file: `false`.
pub fn runs_without_steam(path: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    let Ok(doc) = serde_yaml::from_str::<Value>(&text) else {
        return false;
    };
    let Some(game) = doc.get("game") else {
        return false;
    };
    let on = |k: &str| game.get(k).is_some_and(truthy);
    on("run_without_steam") && on("steamless_binary")
}

#[cfg(test)]
#[path = "lutris_env_tests.rs"]
mod tests;
