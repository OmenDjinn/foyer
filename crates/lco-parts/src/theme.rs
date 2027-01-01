//! The themes that come with Foyer, as parts: a folder of files that Foyer reads when it starts (docs/components.md).
//! SPDX-License-Identifier: GPL-3.0-only

use crate::fits::theme_api;
use crate::parts::{Known, NXE};
use lco_update::job::answer;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// Foyer's own checker of themes. It lies beside the program.
const CHECKER: &str = "lco-theme";

/// What a `theme.toml` says of its theme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Says {
    pub id: String,
    pub version: String,
    pub api: (u32, u32),
    pub entry: String,
}

/// `toml`: the `theme.toml`.
pub fn read(toml: &Path) -> Result<Says, String> {
    let t = std::fs::read_to_string(toml).map_err(|e| format!("{}: {e}", toml.display()))?;
    let t: toml::Table = t.parse().map_err(|e| format!("theme.toml: {e}"))?;
    let word = |k: &str| t.get(k).and_then(|v| v.as_str()).map(String::from);
    let api = word("api").unwrap_or_default();
    let api = api
        .split_once('.')
        .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
    Ok(Says {
        id: word("id").ok_or("it does not say its name")?,
        version: word("version").ok_or("it does not say which version it is")?,
        api: api.ok_or("it does not say which Theme API it needs")?,
        entry: word("entry").unwrap_or_else(|| "theme.slint".into()),
    })
}

/// Is it this theme, in this version, for this Foyer, with what Foyer opens first?
pub fn whole(k: &Known, toml: &Path, version: Option<&str>) -> Result<String, String> {
    let t = read(toml)?;
    if t.id != k.id {
        return Err(format!("it is the theme {:?}", t.id));
    }
    if let Some(want) = version.filter(|v| *v != t.version) {
        return Err(format!("it says {:?} instead of {want}", t.version));
    }
    if !theme_api(t.api) {
        return Err(format!("it needs Theme API {}.{}", t.api.0, t.api.1));
    }
    let dir = toml.parent().unwrap_or(toml);
    // (Foyer's own scene of NXE reads this one as well)
    let more = (k.id == NXE).then_some("components/look.slint");
    for f in [t.entry.as_str()].into_iter().chain(more) {
        if !dir.join(f).is_file() {
            return Err(format!("{f} is missing"));
        }
    }
    Ok(t.version)
}

/// Compile it for a try, in a program of its own. `path`: where the checker is looked for besides the folder of this program.
pub fn compiles(toml: &Path, path: &[PathBuf]) -> Result<(), String> {
    let beside = std::env::current_exe().ok();
    let beside = beside.as_deref().and_then(Path::parent).map(PathBuf::from);
    let checker = beside.iter().chain(path).map(|d| d.join(CHECKER));
    let Some(checker) = checker.into_iter().find(|p| crate::outside::is_program(p)) else {
        return Ok(());
    };
    // (it says more than fits into a pipe that nobody empties)
    let mut c = Command::new("sh");
    c.args(["-c", "exec \"$1\" check \"$2\" >/dev/null", "sh"]);
    c.arg(checker).arg(toml.parent().unwrap_or(toml));
    match answer(&mut c, Duration::from_secs(120)) {
        Ok(_) => Ok(()),
        Err(_) => Err("it does not compile with this Foyer".into()),
    }
}
