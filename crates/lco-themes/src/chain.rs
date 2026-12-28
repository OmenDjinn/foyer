//! The `extends` chain (spec 3.3): the theme, its parents (at most 3 levels), then the base theme.

use crate::diag::{Diagnostic, code};
use crate::discovery::{Origin, ThemeRoots};
use crate::manifest::{self, Manifest};
use std::path::PathBuf;

pub const MAX_EXTENDS_DEPTH: usize = 3;

#[derive(Debug, Clone)]
pub struct ChainTheme {
    pub id: String,
    pub dir: PathBuf,
    pub manifest: Manifest,
    pub origin: Option<Origin>,
}

#[derive(Debug, Clone)]
pub struct Chain {
    /// `[theme, parent, grandparent, ..., base]`; base is last unless the theme is the base or no base exists
    pub themes: Vec<ChainTheme>,
}

impl Chain {
    pub fn dirs(&self) -> Vec<PathBuf> {
        self.themes.iter().map(|t| t.dir.clone()).collect()
    }
    pub fn ids(&self) -> Vec<String> {
        self.themes.iter().map(|t| t.id.clone()).collect()
    }
    pub fn theme(&self) -> &ChainTheme {
        &self.themes[0]
    }
    /// Index of the theme whose folder contains `path`.
    pub fn owner_of(&self, path: &std::path::Path) -> Option<usize> {
        self.themes.iter().position(|t| path.starts_with(&t.dir))
    }
}

/// Build the chain for an already parsed theme. All problems go to `diags`; `None` if the chain
/// cannot be used (missing parent, cycle, too deep, broken parent manifest).
pub fn resolve(
    roots: &ThemeRoots,
    start: ChainTheme,
    diags: &mut Vec<Diagnostic>,
) -> Option<Chain> {
    let mut themes = vec![start];
    let mut ids = vec![themes[0].id.clone()];
    loop {
        let cur = themes.last().unwrap();
        let Some(parent) = cur.manifest.extends.clone() else {
            break;
        };
        if ids.contains(&parent) {
            let mut path = ids.clone();
            path.push(parent);
            diags.push(
                Diagnostic::error(
                    code::EXTENDS_CYCLE,
                    &themes[0].id,
                    format!("extends chain loops: {}", path.join(" > ")),
                )
                .at("theme.toml", 1, 1),
            );
            return None;
        }
        if themes.len() > MAX_EXTENDS_DEPTH {
            diags.push(
                Diagnostic::error(
                    code::EXTENDS_DEPTH,
                    &themes[0].id,
                    format!("extends chain is longer than {MAX_EXTENDS_DEPTH}"),
                )
                .at("theme.toml", 1, 1),
            );
            return None;
        }
        let Some(loc) = roots.locate(&parent) else {
            diags.push(
                Diagnostic::error(
                    code::EXTENDS_MISSING,
                    &themes[0].id,
                    format!("extends '{parent}' not found"),
                )
                .at("theme.toml", 1, 1),
            );
            return None;
        };
        let p = manifest::load(&loc.dir, &loc.id);
        diags.extend(
            p.diags
                .iter()
                .filter(|d| d.is_error())
                .cloned()
                .map(|mut d| {
                    d.message = format!("(parent theme '{parent}') {}", d.message);
                    d
                }),
        );
        let m = p.manifest?;
        ids.push(parent);
        themes.push(ChainTheme {
            id: m.id.clone(),
            dir: loc.dir,
            manifest: m,
            origin: Some(loc.origin),
        });
    }
    // the implicit last link: the base theme, when `ThemeRoots::base_id` names one
    let base = roots.base_id.clone();
    if !base.is_empty()
        && !ids.contains(&base)
        && let Some(loc) = roots.locate(&base)
    {
        let p = manifest::load(&loc.dir, &loc.id);
        if let Some(m) = p.manifest {
            themes.push(ChainTheme {
                id: m.id.clone(),
                dir: loc.dir,
                manifest: m,
                origin: Some(loc.origin),
            });
        } else {
            diags.extend(p.diags.into_iter().filter(|d| d.is_error()));
        }
    }
    Some(Chain { themes })
}
