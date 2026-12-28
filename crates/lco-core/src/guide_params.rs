//! What the user has set in the theme that is shown (its `[[param]]`s), for the overlay over a game (Theme API 1.49). The overlay is a
//! program of its own and has no settings: the console writes them whenever it writes the guide's snapshot, each as the word the
//! console itself goes by, so that `Params.text(key)` and its kin say the same in both.
//! SPDX-License-Identifier: GPL-3.0-only

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::guide;

/// The settings by their keys: "true", "white", "1.2", "#22a6d8".
pub type Params = BTreeMap<String, String>;

/// All that is set in the theme.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Set {
    /// [`guide::FORMAT_VERSION`].
    version: u32,
    /// Its own settings.
    pub values: Params,
    /// `Params.font-scale`: the text size, 1.0 as it was designed.
    pub font_scale: f64,
}

impl Default for Set {
    fn default() -> Set {
        Set::of(Params::new(), 1.0)
    }
}

impl Set {
    /// These settings and this text size.
    pub fn of(values: Params, font_scale: f64) -> Set {
        Set {
            version: guide::FORMAT_VERSION,
            values,
            font_scale,
        }
    }
}

/// The file they are in.
pub fn path() -> PathBuf {
    guide::runtime_dir().join("params.json")
}

/// Write atomically. A theme without settings has an empty file: those of the theme before it are gone.
pub fn write(path: &Path, set: &Set) -> crate::Result<()> {
    guide::write_json(path, set)
}

/// The settings; none when there is no file, or one of another version.
pub fn read(path: &Path) -> Set {
    guide::read_json(path).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_come_back_as_they_were_written() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("params.json");
        assert_eq!(read(&p), Set::default(), "no file: no settings");
        let set = Params::from([
            ("accent".to_string(), "ember".to_string()),
            ("contrast".to_string(), "true".to_string()),
        ]);
        let set = Set::of(set, 1.2);
        write(&p, &set).unwrap();
        assert_eq!(read(&p), set);
        write(&p, &Set::default()).unwrap();
        assert_eq!(read(&p), Set::default());
        std::fs::write(&p, r#"{"version":99,"values":{"accent":"ember"}}"#).unwrap();
        assert_eq!(read(&p), Set::default(), "of another version");
    }
}
