//! `latest.json`: which version is the newest and where its package lies. SPDX-License-Identifier: GPL-3.0-only

use semver::Version;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The only format of the index, and of a package's `release.json`, this version knows.
pub const FORMAT: u32 = 1;
/// An index is not larger (PS5 Upload's limit).
pub const INDEX_MOST: u64 = 64 * 1024;
/// The notes shown are not longer.
pub const NOTES_MOST: usize = 6000;
/// A package is not larger, packed and unpacked.
pub const PACKED_MOST: u64 = 1 << 30;
pub const UNPACKED_MOST: u64 = 2 << 30;
/// The package of a home install on this kind of PC, as the index names it.
pub const HOME: &str = "home-x86_64";
/// The AppImage for this kind of PC.
pub const IMAGE: &str = "image-x86_64";

/// One package of a release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Package {
    /// whole, or relative to the index
    pub url: String,
    pub size: u64,
    /// what it takes on the disk once it is unpacked
    pub unpacked: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Index {
    pub format: u32,
    #[serde(with = "as_text")]
    pub version: Version,
    /// when the release was made, unix seconds (0: it does not say)
    #[serde(default)]
    pub time: u64,
    #[serde(default)]
    pub notes: String,
    /// the schema of `state.db` it writes. A home install reads it in its package; an AppImage cannot be asked
    #[serde(default)]
    pub db: i64,
    #[serde(default)]
    pub files: BTreeMap<String, Package>,
}

/// A version as text (the crate's own serde feature is not in the lock file).
pub(crate) mod as_text {
    use semver::Version;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};
    pub fn serialize<S: Serializer>(v: &Version, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(v)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Version, D::Error> {
        Version::parse(&String::deserialize(d)?).map_err(D::Error::custom)
    }
}

/// The same for a version that may be missing.
pub(crate) mod as_text_or_none {
    use semver::Version;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};
    pub fn serialize<S: Serializer>(v: &Option<Version>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(v) => s.collect_str(v),
            None => s.serialize_none(),
        }
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Version>, D::Error> {
        let t = Option::<String>::deserialize(d)?;
        t.map(|t| Version::parse(&t).map_err(D::Error::custom))
            .transpose()
    }
}

/// Why an index cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    Broken(String),
    /// it has this format, which only a later version of Foyer knows
    Newer(u32),
}

impl Index {
    /// The package for an AppImage, or for a home install.
    pub fn package(&self, image: bool) -> Option<&Package> {
        self.files.get(if image { IMAGE } else { HOME })
    }

    /// Read an index and check everything in it.
    pub fn parse(bytes: &[u8]) -> Result<Index, Unread> {
        let broken = |e: serde_json::Error| Unread::Broken(e.to_string());
        if bytes.len() as u64 > INDEX_MOST {
            return Err(Unread::Broken("the index is too large".into()));
        }
        // the format first: a later one may have other fields
        #[derive(Deserialize)]
        struct Only {
            format: u32,
        }
        let only: Only = serde_json::from_slice(bytes).map_err(broken)?;
        if only.format != FORMAT {
            return Err(Unread::Newer(only.format));
        }
        let mut i: Index = serde_json::from_slice(bytes).map_err(broken)?;
        i.notes = clean_notes(&i.notes);
        for (k, p) in &i.files {
            p.check().map_err(|e| Unread::Broken(format!("{k}: {e}")))?;
        }
        Ok(i)
    }
}

impl Package {
    /// Is what it says possible?
    pub fn check(&self) -> Result<(), String> {
        if !is_sha256(&self.sha256) {
            return Err("no SHA-256".into());
        }
        if self.size == 0 || self.size > PACKED_MOST {
            return Err(format!("a size of {}", self.size));
        }
        if self.unpacked == 0 || self.unpacked > UNPACKED_MOST {
            return Err(format!("an unpacked size of {}", self.unpacked));
        }
        Ok(())
    }
}

/// 64 small hex digits: also what makes it a safe file name.
pub fn is_sha256(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Notes as they can be shown: line breaks and plain characters, no more than one empty line, not too long.
pub fn clean_notes(t: &str) -> String {
    let mut out = String::new();
    let mut empty = 0;
    for line in t.replace("\r\n", "\n").split(['\n', '\r']) {
        let line: String = line
            .chars()
            .map(|c| if c == '\t' { ' ' } else { c })
            .filter(|c| !unshown(*c))
            .collect();
        let line = line.trim_end();
        if line.trim().is_empty() {
            empty += 1;
            continue;
        }
        if !out.is_empty() {
            out.push_str(if empty > 0 { "\n\n" } else { "\n" });
        }
        empty = 0;
        out.push_str(line);
    }
    if out.chars().count() > NOTES_MOST {
        out = out.chars().take(NOTES_MOST).collect::<String>();
        out.truncate(out.trim_end().len());
        out.push('\u{2026}');
    }
    out
}

/// Characters that show nothing or turn the text around (an index must not write a line that reads as another).
fn unshown(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

/// Is `there` a version to offer to someone who has `here`? Newer, and no test version unless one runs already.
pub fn newer(there: &Version, here: &Version) -> bool {
    // the build metadata (0.2.0+x) says nothing about the order
    there.cmp_precedence(here).is_gt() && (there.pre.is_empty() || !here.pre.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(t: &str) -> Version {
        Version::parse(t).unwrap()
    }

    fn text(version: &str) -> String {
        format!(
            r#"{{"format":1,"version":"{version}","time":1798985100,"notes":"New","files":{{"home-x86_64":{{"url":"a.zip","size":10,"unpacked":20,"sha256":"{}"}}}}}}"#,
            "a".repeat(64)
        )
    }

    #[test]
    fn a_good_index_is_read() {
        let i = Index::parse(text("0.2.0").as_bytes()).unwrap();
        assert_eq!(i.version, v("0.2.0"));
        assert_eq!((i.time, i.notes.as_str()), (1798985100, "New"));
        assert_eq!(i.files[HOME].size, 10);
        // a field of a later version does not hurt, a missing time or notes neither
        let i = Index::parse(br#"{"format":1,"version":"1.0.0","sig":"x"}"#).unwrap();
        assert!(i.files.is_empty() && i.time == 0);
    }

    #[test]
    fn each_kind_of_copy_has_its_own_package() {
        let mut i = Index::parse(text("0.2.0").as_bytes()).unwrap();
        assert_eq!(i.package(false).unwrap().url, "a.zip");
        assert_eq!(i.package(true), None);
        let image = Package {
            url: "a.AppImage".into(),
            ..i.files[HOME].clone()
        };
        i.files.insert(IMAGE.into(), image);
        assert_eq!(i.package(false).unwrap().url, "a.zip");
        assert_eq!(i.package(true).unwrap().url, "a.AppImage");
    }

    #[test]
    fn a_broken_index_says_why() {
        let good = text("0.2.0");
        for (bad, says) in [
            ("".to_string(), "EOF"),
            ("<html>".into(), "expected"),
            (good.replace("0.2.0", "two"), "unexpected"),
            (good.replace("0.2.0", "v0.2.0"), "unexpected"),
            (good.replace(&"a".repeat(64), "abc"), "SHA-256"),
            (good.replace(&"a".repeat(64), &"A".repeat(64)), "SHA-256"),
            (good.replace("\"size\":10", "\"size\":0"), "size"),
            (good.replace("\"size\":10", "\"size\":-1"), "invalid"),
            (
                good.replace("\"size\":10", "\"size\":99999999999"),
                "a size of",
            ),
            (
                good.replace("\"unpacked\":20", "\"unpacked\":99999999999"),
                "unpacked size",
            ),
        ] {
            match Index::parse(bad.as_bytes()) {
                Err(Unread::Broken(e)) => assert!(e.contains(says), "{bad}: {e}"),
                other => panic!("{bad}: {other:?}"),
            }
        }
        let big = vec![b' '; INDEX_MOST as usize + 1];
        assert!(matches!(Index::parse(&big), Err(Unread::Broken(_))));
        // one from the future says so, whatever else it holds
        let later = br#"{"format":2,"releases":[]}"#;
        assert_eq!(Index::parse(later), Err(Unread::Newer(2)));
    }

    #[test]
    fn the_newer_version_is_the_newer_one() {
        for (there, here, is) in [
            ("0.2.0", "0.1.0", true),
            ("0.10.0", "0.9.0", true),
            ("1.0.0", "0.99.99", true),
            ("0.1.0", "0.1.0", false),
            ("0.1.0+b", "0.1.0+a", false),
            ("0.1.0", "0.2.0", false),
            // the version after a release goes on as the next one's -dev
            ("0.2.0", "0.3.0-dev", false),
            ("0.3.0", "0.3.0-dev", true),
            // a test version is not offered to somebody who has a finished one
            ("0.3.0-beta.1", "0.2.0", false),
            ("0.3.0-beta.2", "0.3.0-beta.1", true),
        ] {
            assert_eq!(newer(&v(there), &v(here)), is, "{there} over {here}");
        }
    }

    #[test]
    fn notes_can_always_be_shown() {
        assert_eq!(
            clean_notes("\n\n One\r\ntwo\t2 \n\n\n\nthree\u{7}\u{202e}\n"),
            " One\ntwo 2\n\nthree"
        );
        let long = clean_notes(&"\u{e4}".repeat(NOTES_MOST + 5));
        assert_eq!(long.chars().count(), NOTES_MOST + 1);
        assert!(long.ends_with('\u{2026}'));
        assert_eq!(clean_notes(""), "");
    }
}
