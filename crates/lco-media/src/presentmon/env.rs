//! The environment of PresentMon's Vulkan layer: a Lutris game's env (system, runner, game) and what it
//! asks for. Steam games get the same variables from the `lco-steam-env` launch wrapper, which reads the
//! same files (`lco_core::lutris_env`). SPDX-License-Identifier: GPL-3.0-only

use std::collections::BTreeMap;
use std::path::Path;

/// The env of a Lutris game: `system.yml` (`system: env:`), then `runners/<runner>.yml`
/// (`<runner>: env:` is not used by Lutris; its `system: env:` is), then `games/<configpath>.yml`
/// (`system: env:`). A later level always wins, an empty value included, exactly as Lutris's
/// `merge_to_system_config` does (`existing_env.update(config["env"])`): a game's `PRESENTMON_LAYER: ''`
/// switches off a global `1`. The result may hold empty values; [`wanted`] treats them as not set.
/// The merge itself is `lco_core::lutris_env::merged_env`.
///
/// Foyer's own Lutris has only its data folder.
pub fn merged_env(lutris_data: &Path, runner: &str, configpath: &str) -> BTreeMap<String, String> {
    if lco_base::parts::own_lutris().is_some_and(|d| d == lutris_data) {
        return lco_core::lutris_env::merged_env(&[lutris_data], runner, configpath);
    }
    merged_env_in(
        &super::config_home().join("lutris"),
        lutris_data,
        runner,
        configpath,
    )
}

/// [`merged_env`] with the config folder given. Lutris reads all these files from ONE folder:
/// `~/.config/lutris` when it is a directory, else its data folder (its `settings.py`), never both.
fn merged_env_in(
    config: &Path,
    data: &Path,
    runner: &str,
    configpath: &str,
) -> BTreeMap<String, String> {
    let dir = if config.is_dir() { config } else { data };
    lco_core::lutris_env::merged_env(&[dir], runner, configpath)
}

/// What a game's environment asks of PresentMon.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wanted {
    /// Load the Vulkan layer (`PRESENTMON_LAYER=1` and no `DISABLE_PRESENTMON_LAYER=1`).
    pub layer: bool,
    /// Record a capture (the layer is on and `LCO_PRESENTMON_RECORD` is not "0").
    pub record: bool,
    /// The frame limit asked for, as shown to the user: "141 fps, front edge", "Auto", or "" (none/off).
    pub limit_text: String,
}

/// "async" (default), "back", "front", "predictive"; the layer's aliases late = async, early = front.
fn placement_text(v: &str) -> Option<&'static str> {
    match v.trim().to_ascii_lowercase().as_str() {
        "" | "async" | "late" => None, // the default method: not mentioned
        "back" => Some("back edge"),
        "front" | "early" => Some("front edge"),
        "predictive" => Some("predictive"),
        _ => None,
    }
}

pub fn wanted(env: &BTreeMap<String, String>) -> Wanted {
    // an empty value is "not set" (it may have overridden a lower level in the merge)
    let get = |k: &str| env.get(k).map(String::as_str).unwrap_or("");
    let layer = get("PRESENTMON_LAYER") == "1" && get("DISABLE_PRESENTMON_LAYER") != "1";
    let record = layer && get("LCO_PRESENTMON_RECORD") != "0";
    let cap = get("PRESENTMON_FPS_CAP").trim().to_ascii_lowercase();
    let place = get("PRESENTMON_CAP_PLACEMENT");
    let limit_text = if cap.is_empty() || cap == "off" {
        String::new()
    } else {
        let head = if cap == "auto" {
            Some("Auto".to_string())
        } else {
            cap.parse::<u32>()
                .ok()
                .filter(|n| (1..=10000).contains(n))
                .map(|n| format!("{n} fps"))
        };
        match head {
            None => String::new(),
            Some(h) => match placement_text(place) {
                Some(p) => format!("{h}, {p}"),
                None => h,
            },
        }
    };
    Wanted {
        layer,
        record,
        limit_text,
    }
}

#[cfg(test)]
#[path = "env_tests.rs"]
mod tests;
