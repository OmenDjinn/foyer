//! The packages that are installed, and which version is newer.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use crate::host::Host;
use std::collections::BTreeMap;
use std::path::Path;

/// May this name stand unquoted on a command line?
pub fn plain(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
}

/// What pacman has installed, by the names of its folders (`name-version-release`). Nothing is run.
pub fn installed(host: &dyn Host) -> BTreeMap<String, String> {
    host.list(Path::new("/var/lib/pacman/local"))
        .iter()
        .filter_map(|d| {
            let mut parts = d.rsplitn(3, '-');
            let (release, version, name) = (parts.next()?, parts.next()?, parts.next()?);
            Some((name.to_owned(), format!("{version}-{release}")))
        })
        .collect()
}
