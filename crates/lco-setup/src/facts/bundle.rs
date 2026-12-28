//! The packages that came with the wizard, the ones installed, and which version is newer.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use crate::host::Host;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// One of our packages in the image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    /// `version-release`
    pub version: String,
    /// The file's name, safe to put on a command line as it is.
    pub file: String,
    pub path: PathBuf,
}

/// May this file name stand unquoted on a command line?
pub fn plain(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
}

/// `name-version-release-arch.pkg.tar.zst`
fn package(dir: &Path, file: &str) -> Option<Package> {
    let stem = file.strip_suffix(".pkg.tar.zst")?;
    if !plain(file) {
        return None;
    }
    let mut parts = stem.rsplitn(4, '-');
    let (_arch, release, version, name) =
        (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    Some(Package {
        name: name.to_owned(),
        version: format!("{version}-{release}"),
        file: file.to_owned(),
        path: dir.join(file),
    })
}

/// The newest of each name in the folder.
pub fn packages(host: &dyn Host, dir: &Path) -> BTreeMap<String, Package> {
    let mut found: BTreeMap<String, Package> = BTreeMap::new();
    for p in host.list(dir).iter().filter_map(|f| package(dir, f)) {
        if found
            .get(&p.name)
            .is_none_or(|old| vercmp(&p.version, &old.version) == Ordering::Greater)
        {
            found.insert(p.name.clone(), p);
        }
    }
    found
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

/// pacman's way of comparing versions.
pub fn vercmp(a: &str, b: &str) -> Ordering {
    fn epoch(v: &str) -> (u64, &str) {
        match v.split_once(':') {
            Some((e, rest)) => (e.parse().unwrap_or(0), rest),
            None => (0, v),
        }
    }
    fn runs(v: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut rest = v;
        while let Some(start) = rest.find(|c: char| c.is_ascii_alphanumeric()) {
            rest = &rest[start..];
            let digits = rest.starts_with(|c: char| c.is_ascii_digit());
            let end = rest
                .find(|c: char| !c.is_ascii_alphanumeric() || c.is_ascii_digit() != digits)
                .unwrap_or(rest.len());
            out.push(&rest[..end]);
            rest = &rest[end..];
        }
        out
    }
    fn part(a: &str, b: &str) -> Ordering {
        let (a, b) = (runs(a), runs(b));
        for (x, y) in a.iter().zip(&b) {
            let number = |s: &str| s.starts_with(|c: char| c.is_ascii_digit());
            let order = match (number(x), number(y)) {
                (true, true) => {
                    let (x, y) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
                    x.len().cmp(&y.len()).then_with(|| x.cmp(y))
                }
                (false, false) => x.cmp(y),
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
            };
            if order != Ordering::Equal {
                return order;
            }
        }
        // 1.0 is older than 1.0.1, and newer than 1.0rc
        let letters = |v: &[&str], from: usize| {
            v.get(from)
                .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_alphabetic()))
        };
        match a.len().cmp(&b.len()) {
            Ordering::Greater if letters(&a, b.len()) => Ordering::Less,
            Ordering::Less if letters(&b, a.len()) => Ordering::Greater,
            order => order,
        }
    }
    let ((ea, a), (eb, b)) = (epoch(a), epoch(b));
    let split = |v: &'_ str| -> (String, Option<String>) {
        match v.rsplit_once('-') {
            Some((v, r)) => (v.to_owned(), Some(r.to_owned())),
            None => (v.to_owned(), None),
        }
    };
    let ((va, ra), (vb, rb)) = (split(a), split(b));
    ea.cmp(&eb)
        .then_with(|| part(&va, &vb))
        .then_with(|| match (ra, rb) {
            (Some(x), Some(y)) => part(&x, &y),
            _ => Ordering::Equal,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_like_pacman_does() {
        let older = [
            ("0.5.23-1", "0.5.23-2"),
            ("0.5.9-1", "0.5.23-1"),
            ("1.0rc1-1", "1.0-1"),
            ("1.0-1", "1.0.1-1"),
            ("2.0-1", "1:1.0-1"),
        ];
        for (a, b) in older {
            assert_eq!(vercmp(a, b), Ordering::Less, "{a} {b}");
            assert_eq!(vercmp(b, a), Ordering::Greater, "{b} {a}");
        }
        assert_eq!(vercmp("6.2.2-2", "6.2.2-2"), Ordering::Equal);
    }

    #[test]
    fn a_package_is_read_from_its_file_name() {
        let dir = Path::new("/p");
        let p = package(dir, "foyer-lutris-0.5.23-1-any.pkg.tar.zst").expect("read");
        assert_eq!(
            (p.name.as_str(), p.version.as_str()),
            ("foyer-lutris", "0.5.23-1")
        );
        assert_eq!(package(dir, "bad name-1-1-any.pkg.tar.zst"), None);
        assert_eq!(package(dir, "x;rm-1-1-any.pkg.tar.zst"), None);
        assert_eq!(package(dir, "notes.txt"), None);
    }
}
