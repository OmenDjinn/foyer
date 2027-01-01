//! The list of the parts: which versions there are, what they need, where they lie. One file: a line with the signature, then
//! JSON. The signature is over every byte of the JSON. SPDX-License-Identifier: GPL-3.0-only

use crate::vercmp;
use lco_update::index::{Package, clean_notes, is_sha256};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const FORMAT: u32 = 1;
/// A list is not larger.
pub const LIST_MOST: u64 = 1 << 20;
/// The name of the public list, and of the one with versions that are still tried out.
pub const LIST: &str = "components.list";
pub const TEST_LIST: &str = "components-test.list";
/// The plain list in the folder that comes with Foyer: it is a file of Foyer, checked with it.
pub const SHIPPED: &str = "components.json";
const HEAD: &str = "foyer-components 1";

/// Which list of the page a part stands in. One of a later Foyer is not shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    /// comes with Foyer, cannot be removed
    Core,
    Extension,
    Theme,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct List {
    pub format: u32,
    /// goes up with every list; one with a lower number than the last is old and refused
    pub serial: u64,
    #[serde(default)]
    pub time: u64,
    #[serde(default)]
    pub components: BTreeMap<String, Part>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub name: String,
    pub section: Section,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub licence: String,
    #[serde(default)]
    pub releases: Vec<Release>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    /// as pacman has them: `6.2.2-5`
    pub version: String,
    /// `gpu-screen-recorder 6.2.2`
    #[serde(default)]
    pub based_on: String,
    #[serde(default)]
    pub time: u64,
    #[serde(default)]
    pub notes: String,
    /// where its source code lies
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub needs: Needs,
    /// the SHA-256 of its main files: tells an unknown copy of it apart
    #[serde(default)]
    pub marks: BTreeMap<String, String>,
    /// it turned out not to work: not offered, and not used where it is installed
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked: Option<Blocked>,
    /// one for each kind of system
    #[serde(default)]
    pub builds: Vec<Build>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blocked {
    /// with this version of Foyer and later ones; "": with all
    #[serde(default)]
    pub from_foyer: String,
    #[serde(default)]
    pub why: String,
}

/// What a version needs, whatever the build.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Needs {
    /// the first Foyer it works with
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub foyer: String,
    /// the interface it speaks: `recorder 1.2`
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub api: String,
    /// other parts, each with the first version that will do
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<String, String>,
    /// something this Foyer does not know: it does not fit
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// What a build needs of the system.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct System {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub glibc: String,
    /// `libavcodec.so.63`
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub libs: Vec<String>,
    /// the protocols it speaks with the recorder's helper, which only the system can bring
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kms: Vec<u32>,
    /// programs that have to be there: `fusermount3`, or one of several: `fusermount3|fusermount`
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub programs: Vec<String>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Build {
    /// as `std::env::consts::ARCH` has it
    pub arch: String,
    #[serde(default)]
    pub system: System,
    /// the SHA-256 of its `component.json`, which has that of every file
    pub card: String,
    #[serde(flatten)]
    pub package: Package,
}

/// Why a list cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    Broken(String),
    /// it is not signed with a key of ours
    Unsigned,
    /// it has this format, which only a later Foyer knows
    Newer(u32),
}

/// Is this a name of a part, or a version? Both end up in paths.
pub fn plain(t: &str) -> bool {
    !t.is_empty()
        && t.len() <= 80
        && t.starts_with(|c: char| c.is_ascii_alphanumeric())
        && !t.contains("..")
        && t.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._+-:~".contains(&b))
}

impl List {
    /// Read a list and check all that can be checked in it. What it says about itself has been proved, or comes with Foyer.
    pub fn parse(json: &[u8]) -> Result<List, Unread> {
        let broken = |e: serde_json::Error| Unread::Broken(e.to_string());
        #[derive(Deserialize)]
        struct Only {
            format: u32,
        }
        let only: Only = serde_json::from_slice(json).map_err(broken)?;
        if only.format != FORMAT {
            return Err(Unread::Newer(only.format));
        }
        let mut l: List = serde_json::from_slice(json).map_err(broken)?;
        for (id, p) in &mut l.components {
            let bad = |e: &str| Unread::Broken(format!("{id}: {e}"));
            if !plain(id) {
                return Err(bad("not a name"));
            }
            for r in &mut p.releases {
                if !plain(&r.version) {
                    return Err(bad("not a version"));
                }
                r.notes = clean_notes(&r.notes);
                for b in &r.builds {
                    b.package.check().map_err(|e| bad(&e))?;
                    if !is_sha256(&b.card) {
                        return Err(bad("no SHA-256 of its card"));
                    }
                }
            }
            // the newest first
            p.releases.sort_by(|a, b| vercmp(&b.version, &a.version));
        }
        Ok(l)
    }

    /// Read a signed list. `keys`: the public halves that count.
    pub fn open(bytes: &[u8], keys: &[Key]) -> Result<List, Unread> {
        if bytes.len() as u64 > LIST_MOST {
            return Err(Unread::Broken("the list is too large".into()));
        }
        let end = bytes.iter().position(|b| *b == b'\n');
        let (head, json) = match end {
            Some(i) => (&bytes[..i], &bytes[i + 1..]),
            None => return Err(Unread::Broken("the list has no signature".into())),
        };
        let sig = std::str::from_utf8(head)
            .ok()
            .and_then(|h| h.strip_prefix(HEAD)?.trim().split(' ').next_back())
            .and_then(unhex)
            .ok_or_else(|| Unread::Broken("the list has no signature".into()))?;
        let proved = keys.iter().any(|k| {
            ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, k)
                .verify(json, &sig)
                .is_ok()
        });
        if !proved {
            return Err(Unread::Unsigned);
        }
        List::parse(json)
    }

    pub fn release(&self, id: &str, version: &str) -> Option<&Release> {
        let p = self.components.get(id)?;
        p.releases.iter().find(|r| r.version == version)
    }
}

/// The public half of a key.
pub type Key = [u8; 32];

/// The keys that sign the lists of the project (docs/components.md). The secret half of each lies with the project's owner only.
/// A second one goes in beside the first for a change of keys: a Foyer takes a list that any of them signed.
pub const KEYS: &[Key] = &[
    // 6636d357b8260445875124f05a5d188344c2a962a9cecbb3793b5926b87316ca, 2027-01-01
    [
        0x66, 0x36, 0xd3, 0x57, 0xb8, 0x26, 0x04, 0x45, 0x87, 0x51, 0x24, 0xf0, 0x5a, 0x5d, 0x18,
        0x83, 0x44, 0xc2, 0xa9, 0x62, 0xa9, 0xce, 0xcb, 0xb3, 0x79, 0x3b, 0x59, 0x26, 0xb8, 0x73,
        0x16, 0xca,
    ],
];

/// Put the signature in front. `pkcs8`: the secret half.
pub fn sign(json: &[u8], pkcs8: &[u8]) -> Result<Vec<u8>, String> {
    use ring::signature::KeyPair;
    let k = ring::signature::Ed25519KeyPair::from_pkcs8(pkcs8).map_err(|e| e.to_string())?;
    let name = hex(&k.public_key().as_ref()[..4]);
    let mut out = format!("{HEAD} {name} {}\n", hex(k.sign(json).as_ref())).into_bytes();
    out.extend_from_slice(json);
    Ok(out)
}

/// A new key: the secret half and the public one.
pub fn new_key() -> Result<(Vec<u8>, Key), String> {
    use ring::signature::{Ed25519KeyPair, KeyPair};
    let r = ring::rand::SystemRandom::new();
    let secret = Ed25519KeyPair::generate_pkcs8(&r).map_err(|e| e.to_string())?;
    let k = Ed25519KeyPair::from_pkcs8(secret.as_ref()).map_err(|e| e.to_string())?;
    let public = k.public_key().as_ref().try_into().map_err(|_| "no key")?;
    Ok((secret.as_ref().to_vec(), public))
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(t: &str) -> Option<Vec<u8>> {
    if !t.is_ascii() || !t.len().is_multiple_of(2) {
        return None;
    }
    (0..t.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&t[i..i + 2], 16).ok())
        .collect()
}

/// A public key as the settings have it.
pub fn key(t: &str) -> Option<Key> {
    unhex(t.trim())?.try_into().ok()
}
