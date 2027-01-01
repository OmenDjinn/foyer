//! Where the programs of the user's own are that the console runs. SPDX-License-Identifier: GPL-3.0-only

use std::path::{Path, PathBuf};

/// Is `p` a file that may be run?
pub fn is_executable_file(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

/// The one that is updated on its own (docs/components.md), else `~/.local/bin/presentmon`, else the first `presentmon` on PATH.
pub fn presentmon_bin() -> Option<PathBuf> {
    if let Some(p) = lco_base::parts::file("presentmon", "bin/presentmon") {
        return Some(p);
    }
    let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
    presentmon_bin_in(
        &home.join(".local/bin"),
        std::env::var_os("PATH").as_deref(),
    )
}

/// The first executable file called `presentmon` in `home_bin`, else in the `path` folders.
/// A file without the execute bit is skipped.
pub fn presentmon_bin_in(home_bin: &Path, path: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    let own = home_bin.join("presentmon");
    if is_executable_file(&own) {
        return Some(own);
    }
    std::env::split_paths(path?)
        .map(|d| d.join("presentmon"))
        .find(|p| is_executable_file(p))
}
