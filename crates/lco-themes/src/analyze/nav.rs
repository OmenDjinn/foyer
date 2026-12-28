//! Phase 4 of the pipeline: `Nav.zone` (spec 7.1), the `[screens]` params (D65) and
//! `lco-theme screens --require 1.2` (10.4), with the files a theme's compiled entry uses.

use super::*;

/// The zone names the app builds hints for (spec 6.0 and 7.1 "New zones"): the twelve new zones,
/// `empty`, the game page's buttons, and the 1.1 zones the shipped themes write. `lco-theme check`
/// warns about a `Nav.zone` write of any other name (the hint bar would show generic keys there).
pub const KNOWN_ZONES: &[&str] = &[
    // 1.1, written by the shipped themes
    "shelf",
    "top",
    "tabs",
    "grid",
    "buttons",
    "form",
    "list",
    "page",
    "picker",
    "osk-keys",
    // the game page (6.0): the focused button is the zone
    "primary",
    "details",
    "gear",
    "properties",
    "more",
    // new in API 1.2 (7.1), and `empty`
    "filter-sections",
    "filter-oneof",
    "filter-range",
    "filter-values",
    "presets",
    "group-header",
    "manage-list",
    "rule-tree",
    "props-pages",
    "props-rows",
    "picker-multi",
    "osk-suggestions",
    "empty",
    // a console look's own zone that the app has hints for (phase 6a spec 3.1, the blades part's
    // text): Silver Blades' blade strip. `roots`, `hub` and `strip` have no hints of their own yet
    "blades",
    // 1.9, the zones of the NXE look that its hint tables key on (`settings/rows`, and the main menu
    // that the guide draws: `guide`, `quick`, `quick-none`); the other zones a theme names for its
    // own pages count as known when the theme's `[hints]` have a table for them ([`hint_zones`])
    "rows",
    "guide",
    "quick",
    "quick-none",
];

/// The zone names a manifest has `[hints."route/zone"]` tables for: each key as written (a zone
/// may be named `game/view`, which the host finds as the whole name) and its last segment
/// (`home/collections/games` is the zone `games`). A zone with a table of the theme's own has its
/// prompts, wherever the host got the name from.
pub fn hint_zones(m: &Manifest) -> std::collections::BTreeSet<String> {
    m.raw
        .get("hints")
        .and_then(|h| h.as_object())
        .map(|o| {
            o.keys()
                .flat_map(|k| [k.as_str(), k.rsplit('/').next().unwrap_or(k)])
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// The warning text of spec 7.1 for a theme whose sources never assign `Nav.zone`.
pub const NO_ZONE_WARNING: &str = "writes no Nav.zone: the hint bar will show generic keys";

/// One `.slint` file the compiled entry of a theme uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsedFile {
    /// the chain index of the theme whose file is read
    pub owner: usize,
    /// the path inside that theme's folder (`theme.slint`, `screens/library.slint`)
    pub rel: PathBuf,
}

/// What the compiled entry of a theme reaches (spec 3.3, the per-file fallback of `loader.rs`).
#[derive(Debug, Clone, Default)]
pub struct EntryFiles {
    /// the entry first (the theme's own, else the first ancestor's, served at the theme's own
    /// path), then every file reached through relative imports, each resolved as the loader does:
    /// the file where the path points, else the same relative path in the next themes of the chain
    pub files: Vec<UsedFile>,
    /// imports no theme of the chain has (relative to the theme's folder)
    pub missing: Vec<PathBuf>,
}

impl EntryFiles {
    /// The file served at `rel` (`screens/categories.slint`), if the entry reaches it.
    pub fn get(&self, rel: &str) -> Option<&UsedFile> {
        self.files.iter().find(|u| u.rel == Path::new(rel))
    }
}

/// The files a theme's compiled entry uses: the entry and what it imports, transitively, with the
/// loader's per-file fallback. `@lco/` imports (the shipped library) and paths that leave the theme
/// folder are left out. Empty when no theme of the chain has the entry file.
pub fn entry_files(chain: &Chain) -> EntryFiles {
    let dirs: Vec<PathBuf> = chain
        .themes
        .iter()
        .map(|t| loader::normalize(&t.dir))
        .collect();
    let mut out = EntryFiles::default();
    let Some(first) = chain.themes.first() else {
        return out;
    };
    let entry = loader::normalize(Path::new(&first.manifest.entry));
    let Some(k) = dirs.iter().position(|d| d.join(&entry).is_file()) else {
        return out;
    };
    // (whose file, its path, the chain index its imports resolve from): an inherited entry is
    // mounted at the theme's own path, so its imports start at the theme itself
    let mut queue = vec![(k, entry, 0usize)];
    let mut seen = std::collections::HashSet::new();
    while let Some((owner, rel, from)) = queue.pop() {
        if !seen.insert((owner, rel.clone())) || out.files.len() > MAX_WALK_FILES {
            continue;
        }
        let text = std::fs::read_to_string(dirs[owner].join(&rel)).unwrap_or_default();
        out.files.push(UsedFile {
            owner,
            rel: rel.clone(),
        });
        let parent = rel.parent().map(Path::to_path_buf).unwrap_or_default();
        let mut next = vec![];
        for p in scan_import_paths(&text) {
            if p.starts_with('@') || p.starts_with('/') || !p.ends_with(".slint") {
                continue;
            }
            let target = loader::normalize(&parent.join(&p));
            if target.starts_with("..") {
                continue;
            }
            match (from..dirs.len()).find(|i| dirs[*i].join(&target).is_file()) {
                Some(i) => next.push((i, target, i)),
                None => {
                    if !out.missing.contains(&target) {
                        out.missing.push(target);
                    }
                }
            }
        }
        // depth first, in source order
        queue.extend(next.into_iter().rev());
    }
    out
}

/// A `.slint` text with its comments blanked (strings kept).
fn blank_comments(text: &str) -> String {
    let mut clean = String::with_capacity(text.len());
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        if c == '/' && it.peek() == Some(&'/') {
            for d in it.by_ref() {
                if d == '\n' {
                    clean.push('\n');
                    break;
                }
            }
        } else if c == '/' && it.peek() == Some(&'*') {
            it.next();
            let mut prev = ' ';
            for d in it.by_ref() {
                if prev == '*' && d == '/' {
                    break;
                }
                prev = d;
            }
            clean.push(' ');
        } else {
            clean.push(c);
        }
    }
    clean
}

/// Whether a `.slint` text draws screen `id` of 7.2 itself (a text search, comments skipped): it
/// compares `Nav.route` or `Nav.layer` with `"<id>"` (`if Nav.route == "library" : ...`), and for
/// the toast it reads `Toasts.items`.
pub fn draws_screen_inline(text: &str, id: &str) -> bool {
    let t: String = blank_comments(text)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if id == "toast" {
        return t.contains("Toasts.items");
    }
    let q = format!("\"{id}\"");
    ["Nav.route", "Nav.layer"]
        .iter()
        .any(|n| t.contains(&format!("{n}=={q}")) || t.contains(&format!("{q}=={n}")))
}

/// `lco-theme check` (spec 7.1): a warning when no `.slint` source the theme's compiled entry uses
/// ([`entry_files`]: its own files and the ancestors' files it falls back to) writes `Nav.zone` (a
/// text search; a false negative is harmless), and one for each zone name the theme's own files
/// write that is not in [`KNOWN_ZONES`]. Ancestors' names are their own check's.
pub fn nav_zone_diags(chain: &Chain, tid: &str) -> Vec<Diagnostic> {
    let mut diags = vec![];
    // a write counts when the compiled entry uses its file: base's screens serve a theme that falls
    // back to them, never one whose own entry imports none of them (verification 1, defects-3)
    let used = entry_files(chain);
    // the components of the chain with a `zone` property of their own: `zone:` on them is not `Nav.zone`
    let sources: Vec<Vec<(String, String)>> = chain
        .themes
        .iter()
        .map(|t| crate::tomlcheck::slint_texts(&t.dir))
        .collect();
    let mut owners = std::collections::BTreeSet::new();
    for (_, x) in sources.iter().flatten() {
        owners.extend(zone_owners(x));
    }
    let writes_zone = |x: &str| {
        !scan_zone_writes(x).is_empty() || !scan_zone_bindings_skipping(x, &owners).is_empty()
    };
    let mut any = used.files.is_empty() && sources.iter().flatten().any(|(_, x)| writes_zone(x));
    for u in &used.files {
        let text =
            std::fs::read_to_string(chain.themes[u.owner].dir.join(&u.rel)).unwrap_or_default();
        any |= writes_zone(&text);
    }
    if let Some(t) = chain.themes.first() {
        let hinted = hint_zones(&t.manifest);
        for (rel, text) in &sources[0] {
            let mut writes = scan_zone_writes(text);
            writes.extend(scan_zone_bindings_skipping(text, &owners));
            for (at, names) in writes {
                for n in names
                    .iter()
                    .filter(|n| !KNOWN_ZONES.contains(&n.as_str()) && !hinted.contains(*n))
                {
                    let (l, c) = manifest::line_col(text, at);
                    diags.push(
                        Diagnostic::warning(
                            code::NAV_ZONE,
                            tid,
                            format!(
                                "writes Nav.zone \"{n}\", a zone the app has no hints for: the hint bar will show generic keys there"
                            ),
                        )
                        .at(rel.clone(), l, c),
                    );
                }
            }
        }
    }
    if !any {
        diags.push(Diagnostic::warning(code::NAV_ZONE, tid, NO_ZONE_WARNING));
    }
    diags
}

/// Which theme of a chain serves `screens/categories.slint`, and whether it says it draws the
/// organizer pages and the rule editor (spec D65, 7.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamsPages {
    /// the id of the theme whose `categories` screen is shown: the theme that serves the
    /// `screens/categories.slint` the compiled entry reaches (per-file fallback), else the theme
    /// whose entry is compiled (that entry draws the page itself, or nothing)
    pub provider: String,
    /// that theme declares api 1.2 or newer and `[screens] params = ["organizer", "rules"]`
    pub ok: bool,
}

/// Spec D65, 7.3: a theme that overrides `categories` draws the `organizer:*` and `rules:*` pages
/// only when the theme that serves the screen declares them; a theme whose entry falls back to
/// base's file gets base's pages (and base's declaration). A theme whose own entry draws the page
/// without importing `screens/categories.slint` (`_golden-api1`) is its own provider: base's
/// declaration does not make its entry draw the pages (verification 1, defects-1).
pub fn params_pages(chain: &Chain) -> ParamsPages {
    let used = entry_files(chain);
    let t = used
        .get("screens/categories.slint")
        .or(used.files.first())
        .map(|u| &chain.themes[u.owner])
        .or(chain.themes.first());
    match t {
        Some(t) => ParamsPages {
            provider: t.id.clone(),
            ok: t.manifest.declares_params_pages(),
        },
        None => ParamsPages {
            provider: String::new(),
            ok: false,
        },
    }
}

/// The screens of spec 7.2 (the routes and layers that draw a phase 4 screen; the confirmation
/// window is the app's and has none). `lco-theme screens --require 1.2` checks each.
pub const SCREENS_1_2: &[&str] = &[
    "library",
    "collection",
    "hidden",
    "game",
    "details",
    "properties",
    "categories",
    "context-menu",
    "submenu",
    "add-to-category",
    "picker",
    "filter",
    "text-entry",
    "toast",
];

/// The screens of request 1 (spec 1.2 rows 1a to 1h): the tab strip and the runner icon
/// (`library`), the categories page, its text entry and add to category (1c, 1d), the context menu
/// (1e, 1f), Properties (1g), the Hidden view and the toast that says where a hidden game went
/// (1h). A probe, and any theme that lists one in `[screens] implemented`, must draw it with its
/// own file: "falls back to base" does not count (7.3).
pub const REQUEST_1_SCREENS: &[&str] = &[
    "library",
    "categories",
    "text-entry",
    "add-to-category",
    "context-menu",
    "properties",
    "hidden",
    "toast",
];

/// Where one screen of a theme comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenSource {
    pub id: String,
    /// the theme whose file serves it (`None`: no theme of the chain has the file, or the entry
    /// does not import it)
    pub from: Option<String>,
    /// served by the theme's own file
    pub own: bool,
    /// the entry imports no screen file at all: it draws every page itself (an inline theme)
    pub inline: bool,
}

/// The result of `lco-theme screens --require 1.2` for one theme folder.
#[derive(Debug, Clone)]
pub struct ScreensCheck {
    pub theme_id: String,
    pub api: String,
    pub chain: Vec<String>,
    /// a probe theme (`themes/_probe-*`): every request-1 screen must be its own file
    pub probe: bool,
    pub screens: Vec<ScreenSource>,
    pub params: ParamsPages,
    /// what fails the check (exit 1); empty: it passes
    pub problems: Vec<String>,
}

/// `lco-theme screens --require 1.2 <dir>` (spec 7.3, 10.4): for each screen of 7.2, the theme's
/// own file, a file of its chain (falls back), or missing; fails on a missing screen, on a probe
/// or a theme that lists a request-1 screen in `[screens] implemented` and only falls back for it,
/// and on a theme that declares api 1.2 and whose `categories` screen is served by a theme without
/// `[screens] params` (D65). `Err` holds the diagnostics when the manifest or the chain is broken.
pub fn screens_check(roots: &ThemeRoots, dir: &Path) -> Result<ScreensCheck, Vec<Diagnostic>> {
    let folder = dir
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let parsed = manifest::load(dir, &folder);
    let mut diags: Vec<Diagnostic> = parsed.diags;
    let Some(m) = parsed.manifest else {
        return Err(diags);
    };
    let start = ChainTheme {
        id: m.id.clone(),
        dir: dir.to_path_buf(),
        manifest: m.clone(),
        origin: None,
    };
    let Some(chain) = chain::resolve(roots, start, &mut diags) else {
        return Err(diags.into_iter().filter(|d| d.is_error()).collect());
    };
    // the files the compiled entry uses, its imports followed through other files (a screen
    // reached through a component file counts) with the loader's per-file fallback
    let used = entry_files(&chain);
    let inline = !used.files.iter().any(|u| u.rel.starts_with("screens"));
    let texts: Vec<(usize, String)> = used
        .files
        .iter()
        .map(|u| {
            let text =
                std::fs::read_to_string(chain.themes[u.owner].dir.join(&u.rel)).unwrap_or_default();
            (u.owner, text)
        })
        .collect();
    let probe = folder.starts_with("_probe-");
    let mut problems = vec![];
    let mut screens = vec![];
    for id in SCREENS_1_2 {
        let rel = format!("screens/{id}.slint");
        let src = if inline {
            // an entry with no screen files draws a screen only where it compares Nav.route or
            // Nav.layer with its id (verification 1, defects-6: not every screen by default)
            let by = texts
                .iter()
                .find(|(_, x)| draws_screen_inline(x, id))
                .map(|(k, _)| *k);
            ScreenSource {
                id: id.to_string(),
                from: by.map(|k| chain.themes[k].id.clone()),
                own: by == Some(0),
                inline: true,
            }
        } else {
            let from = used.get(&rel).map(|u| u.owner);
            ScreenSource {
                id: id.to_string(),
                from: from.map(|k| chain.themes[k].id.clone()),
                own: from == Some(0),
                inline: false,
            }
        };
        if src.from.is_none() {
            problems.push(if used.missing.iter().any(|p| p == Path::new(&rel)) {
                format!("screen '{id}': the entry imports {rel} and no theme of the chain has it")
            } else if inline {
                format!(
                    "screen '{id}' is missing: the entry imports no screen file and never compares Nav.route or Nav.layer with \"{id}\""
                )
            } else {
                format!("screen '{id}' is missing: the entry does not import {rel}")
            });
        } else if REQUEST_1_SCREENS.contains(id) && !(src.own && !src.inline) {
            let claimed = m.screens.implemented.iter().any(|s| s == id);
            if probe || (claimed && !src.own) {
                problems.push(format!(
                    "screen '{id}' (request 1) falls back to {}: {} must draw it with its own file (spec 7.3)",
                    src.from.as_deref().unwrap_or("?"),
                    if probe {
                        "a probe"
                    } else {
                        "a theme that lists it in [screens] implemented"
                    }
                ));
            }
        }
        screens.push(src);
    }
    let params = params_pages(&chain);
    if m.api_version() >= (1, 2) && !params.ok {
        problems.push(format!(
            "declares api {} and its categories screen ({}) does not list [screens] params = [\"organizer\", \"rules\"]: \
             the app treats it like a 1.1 theme for the organizer pages and the rule editor (spec D65)",
            m.api,
            if params.provider == m.id {
                "its own".to_string()
            } else {
                format!("from {}", params.provider)
            }
        ));
    }
    Ok(ScreensCheck {
        theme_id: m.id.clone(),
        api: m.api.clone(),
        chain: chain.ids(),
        probe,
        screens,
        params,
        problems,
    })
}
