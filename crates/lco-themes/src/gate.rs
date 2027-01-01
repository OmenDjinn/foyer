//! Per-member gating of the theme API (API 1.9): which minor version added each member of `@lco`, and a
//! check of a theme's own `.slint` files against the `api = "1.N"` its theme.toml declares.
//!
//! `api_gate` (analyze.rs) only compares the declared number with the app's: a theme that says 1.5 and
//! reads `Lco.overlay` (1.9) loads on this app and breaks on an older one that believes the 1.5. This
//! module finds that by text, the way `Nav.zone` writes are found.
//!
//! The version of a member is the minor of the oldest golden snapshot that lists it
//! (`themes/_golden-api*/members-1.N.txt`, frozen by `LCO_BLESS_GOLDEN=1 cargo test -p lco-ui
//! golden_members`; `build.rs` includes every one that exists). There is no 1.5 snapshot (1.5 was never
//! published), so a member 1.6 added is 1.6. A member that is in the current `api.slint` but in no snapshot
//! is new: it has `vocab::API_MINOR`, the minor being built (so 1.10 needs no snapshot to gate). A member
//! that is in the oldest snapshot counts as that one's minor (1.0), the oldest there is.
//!
//! What counts as a use (a text search over the theme's own files, comments and string contents
//! blanked; a false negative is harmless, a false positive is not): `Global.member`; the name of a struct
//! or global added after the declared version; an `import` of a file of `@lco` added after it
//! ([`LIB_FILES`]); and a field name (`.has-art`) that only structs of a newer version have and that the
//! theme does not declare itself. The warning is `api-member-newer`.

use crate::analyze::blank_trivia;
use crate::chain::Chain;
use crate::diag::{Diagnostic, code};
use crate::members;
use crate::vocab;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

include!(concat!(env!("OUT_DIR"), "/member_snapshots.rs"));

/// Files of `@lco` (themes/lco) that a minor added: importing one in a theme that declares an older
/// minor is a use of that minor. (`api.slint`, the widgets and the other files of 1.0 are not listed.)
pub const LIB_FILES: &[(&str, u32)] = &[
    ("figure.slint", 8),
    ("mark.slint", 64),
    ("motion.slint", 9),
    ("page.slint", 9),
    ("shelf.slint", 9),
    ("style.slint", 9),
    ("text.slint", 9),
];

/// Properties of Slint's own elements and types: `.name` of these is never judged as an API field.
const BUILTIN: &[&str] = &[
    "x",
    "y",
    "z",
    "width",
    "height",
    "color",
    "text",
    "fill",
    "source",
    "opacity",
    "visible",
    "enabled",
    "checked",
    "value",
    "length",
    "red",
    "green",
    "blue",
    "alpha",
    "brighter",
    "darker",
    "mix",
    "transparentize",
    "with-alpha",
    "has-focus",
    "viewport-x",
    "viewport-y",
    "icon",
    "font-size",
    "background",
    "foreground",
    "padding",
    "spacing",
    "border-width",
    "border-radius",
    "border-color",
    "image-fit",
    "wrap",
    "overflow",
    "rotation-angle",
    "min",
    "max",
    "step",
    "title",
    "label",
    "key",
    "pressed",
    "has-hover",
    "mouse-x",
    "mouse-y",
];

/// Where each member of the API came from.
#[derive(Debug, Default, Clone)]
pub struct MemberVersions {
    /// (global, member) -> minor: properties, callbacks and functions
    members: BTreeMap<(String, String), u32>,
    /// struct and global names -> minor
    types: BTreeMap<String, u32>,
    /// (struct, field) -> minor
    fields: BTreeMap<(String, String), u32>,
    /// field names that are also the name of a global member (never judged from `.name` alone)
    shared_names: BTreeSet<String>,
}

/// One use of a member newer than the declared version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewerUse {
    /// the member as the API names it: `Lco.overlay`, `Tokens`, `DropSlot`, `ChannelItem.sub-count`,
    /// `@lco/page.slint`
    pub member: String,
    /// the minor that added it
    pub since: u32,
    /// byte offset in the file text
    pub at: usize,
}

fn key_of(line: &str) -> Option<(&str, &str)> {
    let (kw, rest) = line.split_once(' ')?;
    Some((kw, rest))
}

impl MemberVersions {
    /// The versions from the golden snapshots, plus the current `api.slint` text (members it has that no
    /// snapshot lists are `current_minor`).
    pub fn from_parts(snaps: &[(u32, &str)], api_text: &str, current_minor: u32) -> MemberVersions {
        let mut v = MemberVersions::default();
        let mut sorted: Vec<&(u32, &str)> = snaps.iter().collect();
        sorted.sort_by_key(|s| s.0);
        for (minor, text) in sorted {
            v.add_lines(members::read_list(text).iter().map(String::as_str), *minor);
        }
        let current = members::surface(api_text);
        v.add_lines(current.iter().map(String::as_str), current_minor);
        let global_members: BTreeSet<&String> = v.members.keys().map(|(_, m)| m).collect();
        v.shared_names = v
            .fields
            .keys()
            .map(|(_, f)| f)
            .filter(|f| global_members.contains(f))
            .cloned()
            .collect();
        v
    }

    fn add_lines<'a>(&mut self, lines: impl Iterator<Item = &'a str>, minor: u32) {
        for line in lines {
            let Some((kw, rest)) = key_of(line) else {
                continue;
            };
            let name = |s: &str| -> Option<(String, String)> {
                let head = s.split(['(', ':']).next()?;
                let (g, m) = head.split_once('.')?;
                Some((g.to_string(), m.to_string()))
            };
            // A snapshot may list only the members (the 1.0 one has no `struct`/`global` lines): the type
            // of a member is at least as old as the snapshot that lists the member.
            match kw {
                "struct" | "global" => {
                    self.types.entry(rest.trim().to_string()).or_insert(minor);
                }
                "field" => {
                    if let Some(k) = name(rest) {
                        self.types.entry(k.0.clone()).or_insert(minor);
                        self.fields.entry(k).or_insert(minor);
                    }
                }
                "prop" | "callback" | "pure-callback" | "fn" => {
                    if let Some(k) = name(rest) {
                        self.types.entry(k.0.clone()).or_insert(minor);
                        self.members.entry(k).or_insert(minor);
                    }
                }
                _ => {}
            }
        }
    }

    /// The versions of the shipped snapshots and the `api.slint` at `api_slint`. The table is kept
    /// per file and rebuilt when the file's text changes (`analyze` runs on every reload of `dev`).
    pub fn load(api_slint: &Path) -> Option<MemberVersions> {
        use std::sync::{Mutex, OnceLock};
        static CACHE: OnceLock<Mutex<BTreeMap<std::path::PathBuf, (String, MemberVersions)>>> =
            OnceLock::new();
        let text = std::fs::read_to_string(api_slint).ok()?;
        let mut cache = CACHE
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some((t, v)) = cache.get(api_slint)
            && *t == text
        {
            return Some(v.clone());
        }
        let v = MemberVersions::from_parts(SNAPSHOTS, &text, vocab::API_MINOR);
        cache.insert(api_slint.to_path_buf(), (text, v.clone()));
        Some(v)
    }

    /// The minor that added `global.member` (a property, callback or function), `None` for a name the
    /// API does not have.
    pub fn member(&self, global: &str, member: &str) -> Option<u32> {
        self.members
            .get(&(global.to_string(), member.to_string()))
            .copied()
    }

    /// The minor that added the struct or global `name`.
    pub fn type_version(&self, name: &str) -> Option<u32> {
        self.types.get(name).copied()
    }

    /// The minor that added `struct.field`.
    pub fn field(&self, strukt: &str, field: &str) -> Option<u32> {
        self.fields
            .get(&(strukt.to_string(), field.to_string()))
            .copied()
    }

    fn is_global(&self, name: &str) -> bool {
        self.members.keys().any(|(g, _)| g == name)
    }

    /// Every use in `text` of something added after minor `declared`.
    pub fn newer_uses(&self, text: &str, declared: u32) -> Vec<NewerUse> {
        let t = blank_trivia(text);
        let b = t.as_bytes();
        let is_id = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'-';
        let mut out: Vec<NewerUse> = vec![];
        // identifiers with their offsets
        let mut ids: Vec<(usize, usize)> = vec![];
        let mut i = 0;
        while i < b.len() {
            if (b[i].is_ascii_alphabetic() || b[i] == b'_') && (i == 0 || !is_id(b[i - 1])) {
                let s = i;
                while i < b.len() && is_id(b[i]) {
                    i += 1;
                }
                ids.push((s, i));
            } else {
                i += 1;
            }
        }
        // names the theme declares itself (a `property <T> name`, `callback name`, `function name`,
        // `component X`, `struct X`, `global X`)
        let mut own: BTreeSet<&str> = BTreeSet::new();
        for (k, &(s, e)) in ids.iter().enumerate() {
            let word = &t[s..e];
            if matches!(
                word,
                "component" | "struct" | "global" | "callback" | "function" | "enum"
            ) && let Some(&(ns, ne)) = ids.get(k + 1)
            {
                own.insert(&t[ns..ne]);
            }
            // `property <T> name`
            if let Some(p) = t[..s].trim_end().strip_suffix('>')
                && let Some(lt) = p.rfind('<')
                && t[..lt].trim_end().ends_with("property")
            {
                own.insert(word);
            }
            // the fields of a `struct X { a: T, b: U }`
            if word == "struct"
                && let Some(open) = t[e..].find('{').map(|o| e + o)
            {
                let mut depth = 0usize;
                let mut close = b.len();
                for (o, &c) in b.iter().enumerate().skip(open) {
                    match c {
                        b'{' => depth += 1,
                        b'}' => {
                            depth -= 1;
                            if depth == 0 {
                                close = o;
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                for &(fs, fe) in ids.iter().filter(|&&(fs, _)| fs > open && fs < close) {
                    if t[fe..close].trim_start().starts_with(':') {
                        own.insert(&t[fs..fe]);
                    }
                }
            }
        }
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut push = |out: &mut Vec<NewerUse>, member: String, since: u32, at: usize| {
            if seen.insert(member.clone()) {
                out.push(NewerUse { member, since, at });
            }
        };
        for (k, &(s, e)) in ids.iter().enumerate() {
            let word = &t[s..e];
            let dotted_before = s > 0 && b[s - 1] == b'.';
            if dotted_before {
                // `.field` of a value: a field only a newer struct has, that nothing else is named like
                if own.contains(word) || self.shared_names.contains(word) || BUILTIN.contains(&word)
                {
                    continue;
                }
                // `Own.member` of a global the theme declares in another file (or an enum's value): not a
                // field of a value; the API's own globals are judged above, by their member
                let holder = k
                    .checked_sub(1)
                    .map(|j| ids[j])
                    .filter(|&(_, pe)| pe + 1 == s)
                    .map(|(ps, pe)| &t[ps..pe]);
                if let Some(h) = holder
                    && h.starts_with(|c: char| c.is_ascii_uppercase())
                    && !self.is_global(h)
                {
                    continue;
                }
                let mut owners: Vec<(&String, u32)> = self
                    .fields
                    .iter()
                    .filter(|((_, f), _)| f == word)
                    .map(|((st, _), v)| (st, *v))
                    .collect();
                owners.sort_by_key(|o| o.1);
                if let Some(&(st, v)) = owners.first()
                    && v > declared
                    && !own.contains(st.as_str())
                {
                    push(&mut out, format!("{st}.{word}"), v, s);
                }
                continue;
            }
            if own.contains(word) {
                continue;
            }
            // `Global.member`
            if b.get(e) == Some(&b'.') && self.is_global(word) {
                let ms = e + 1;
                let mut me = ms;
                while me < b.len() && is_id(b[me]) {
                    me += 1;
                }
                let member = &t[ms..me];
                if let Some(v) = self.member(word, member).filter(|v| *v > declared) {
                    // a whole global added after the declared version is one finding, not one per member
                    match self.type_version(word) {
                        Some(gv) if gv > declared => {
                            push(&mut out, word.to_string(), gv, s);
                        }
                        _ => push(&mut out, format!("{word}.{member}"), v, s),
                    }
                }
                continue;
            }
            // a struct or global named on its own (`DropSlot`, `[ChannelItem]`)
            if let Some(v) = self.type_version(word).filter(|v| *v > declared)
                && ids.get(k.wrapping_sub(1)).is_none_or(|&(ps, pe)| {
                    !matches!(&t[ps..pe], "component" | "struct" | "global" | "enum")
                })
            {
                push(&mut out, word.to_string(), v, s);
            }
        }
        // `import { Page } from "@lco/page.slint"`
        for path in crate::analyze::scan_import_paths(text) {
            let at = text.find(&path).unwrap_or(0);
            if let Some(file) = path.strip_prefix("@lco/")
                && let Some(&(_, v)) = LIB_FILES.iter().find(|(f, _)| *f == file)
                && v > declared
            {
                push(&mut out, format!("@lco/{file}"), v, at);
            }
        }
        out.sort_by_key(|u| u.at);
        out
    }
}

/// `api-member-newer` warnings of a theme: its own `.slint` files against its declared `api`.
/// At most [`MAX_REPORTED`] are listed, then one line says how many more there are.
pub fn member_diags(
    chain: &Chain,
    tid: &str,
    declared: (u32, u32),
    versions: &MemberVersions,
) -> Vec<Diagnostic> {
    const MAX_REPORTED: usize = 12;
    let Some(t) = chain.themes.first() else {
        return vec![];
    };
    if declared.0 != vocab::API_MAJOR {
        return vec![];
    }
    let mut found: Vec<(String, NewerUse, (u32, u32))> = vec![];
    let mut once: BTreeSet<String> = BTreeSet::new();
    for (rel, text) in crate::tomlcheck::slint_texts(&t.dir) {
        for u in versions.newer_uses(&text, declared.1) {
            if once.insert(u.member.clone()) {
                let lc = crate::manifest::line_col(&text, u.at);
                found.push((rel.clone(), u, lc));
            }
        }
    }
    let mut out = vec![];
    for (rel, u, (l, c)) in found.iter().take(MAX_REPORTED) {
        out.push(
            Diagnostic::warning(
                code::API_MEMBER_NEWER,
                tid,
                format!(
                    "uses {}, which API {}.{} added, but the theme declares api = \"{}.{}\": an app with an older API does not have it (raise `api` in theme.toml, or leave it out)",
                    u.member,
                    vocab::API_MAJOR,
                    u.since,
                    declared.0,
                    declared.1
                ),
            )
            .at(rel.clone(), *l, *c),
        );
    }
    if found.len() > MAX_REPORTED {
        out.push(
            Diagnostic::warning(
                code::API_MEMBER_NEWER,
                tid,
                format!(
                    "and {} more members newer than api = \"{}.{}\"",
                    found.len() - MAX_REPORTED,
                    declared.0,
                    declared.1
                ),
            )
            .at("theme.toml", 1, 1),
        );
    }
    out
}
