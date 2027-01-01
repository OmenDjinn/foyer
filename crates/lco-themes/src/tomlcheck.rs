//! API 1.9 checks of what a theme's `theme.toml` and its `.slint` files say about each other:
//! the `[overlay]` entry and the files the overlay needs to draw the theme's own guide, `[[tip]]` pictures,
//! `[[slot]]` declarations and the slot ids the sources use,
//! the `[[entrance.picture]]` files, the names in `[tokens]`, and the keys the sources read through `Params.*-of`. Text searches over the
//! theme's own files (comments and string contents blanked), like the `Nav.zone` scan: a use that is
//! not a string literal (`Lco.asset(root.name)`) is skipped, a false negative is harmless.

use crate::analyze::{MAX_WALK_FILES, blank_trivia, scan_import_paths, scan_slint_files};
use crate::chain::Chain;
use crate::diag::{Diagnostic, code};
use crate::loader;
use crate::manifest::{Manifest, line_col};
use crate::schema::ApiSchema;
use crate::vocab::{CONSOLE_SETTINGS, GUIDE_VIEW, OVERLAY_GUIDE_FILES};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// One call `Name(...)` found in a `.slint` text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// byte offset of the name
    pub at: usize,
    /// the first argument when it is a plain string literal (None: a computed one, or none)
    pub arg: Option<String>,
}

/// Every call of `name` (`Lco.asset`, `Params.color-of`) in a text: `name` not part of a longer name,
/// then `(`. The first argument is read when it is a string literal without a `\{}` template.
pub fn calls(text: &str, name: &str) -> Vec<Call> {
    let t = blank_trivia(text);
    let b = t.as_bytes();
    let is_id = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'-' || c == b'.';
    let mut out = vec![];
    let mut from = 0;
    while let Some(p) = t[from..].find(name) {
        let at = from + p;
        from = at + name.len();
        if at > 0 && is_id(b[at - 1]) {
            continue;
        }
        let mut j = from;
        while j < b.len() && b[j].is_ascii_whitespace() {
            j += 1;
        }
        if b.get(j) != Some(&b'(') {
            continue;
        }
        j += 1;
        while j < b.len() && b[j].is_ascii_whitespace() {
            j += 1;
        }
        // a literal is the whole argument only when `)` or `,` follows it (`"x" + "y"` is computed)
        let arg = (b.get(j) == Some(&b'"'))
            .then(|| t[j + 1..].find('"').map(|c| (j + 1, j + 1 + c)))
            .flatten()
            .filter(|&(s, e)| {
                let rest = t[e + 1..].trim_start();
                !text[s..e].contains('\\') && (rest.starts_with(')') || rest.starts_with(','))
            })
            .map(|(s, e)| text[s..e].to_string());
        out.push(Call { at, arg });
    }
    out
}

/// The `Params.*` accessors and what they read, for [`param_reads`] and the `*-of` check.
const PARAM_CALLS: &[&str] = &[
    "Params.color",
    "Params.num",
    "Params.flag",
    "Params.text",
    "Params.color-of",
    "Params.num-of",
    "Params.flag-of",
    "Params.text-of",
    "Params.options",
    "Params.options-of",
    "Params.preview",
];

/// `[[param]]` keys the Rust host reads itself, so a theme that declares them is not told they are unread.
const HOST_READ_KEYS: &[&str] = &[
    "motto",
    "fact",
    "welcome",
    "game-art",
    "category-deck",
    "category-wall",
    "online-info",
    "xbox-trailers",
    "attract-wait",
    "attract-style",
    "attract-change",
    "attract-oled",
];

/// The `[[param]]` keys the sources of a chain read through `Params.*(...)` with a literal key, and
/// whether some read is not a literal (`Params.color(root.key)`, or `Params.items` itself): then any
/// key may be read and nothing is reported as unread.
#[derive(Debug, Clone, Default)]
pub struct ParamReads {
    pub keys: BTreeSet<String>,
    pub dynamic: bool,
}

impl ParamReads {
    /// Whether `key` may be read through `Params.*`.
    pub fn reads(&self, key: &str) -> bool {
        self.dynamic || self.keys.contains(key)
    }
}

/// The reads of every theme folder of the chain (an ancestor's screens read its own params).
pub fn param_reads(chain: &Chain) -> ParamReads {
    let mut out = ParamReads::default();
    // the keys the Rust host itself reads (the NXE host: speech bubble, welcome, cover art, deck and
    // wall of a category, online info, attract mode); no `.slint` file names them any more
    out.keys
        .extend(HOST_READ_KEYS.iter().map(|k| (*k).to_string()));
    for t in &chain.themes {
        for (_, text) in slint_texts(&t.dir) {
            let clean = blank_trivia(&text);
            out.dynamic |= clean.contains("Params.items");
            for name in PARAM_CALLS {
                for c in calls(&text, name) {
                    match c.arg {
                        Some(k) => {
                            out.keys.insert(k);
                        }
                        None => out.dynamic = true,
                    }
                }
            }
        }
    }
    out
}

/// Every `.slint` file of a theme folder as (path relative to it, text), in a stable order.
pub(crate) fn slint_texts(dir: &Path) -> Vec<(String, String)> {
    let mut files = vec![];
    scan_slint_files(dir, &mut files, 0, &mut 0);
    files.sort();
    files
        .into_iter()
        .filter_map(|f| {
            let text = std::fs::read_to_string(&f).ok()?;
            let rel = f
                .strip_prefix(dir)
                .unwrap_or(&f)
                .to_string_lossy()
                .to_string();
            Some((rel, text))
        })
        .collect()
}

/// Line and column of the first `"value"` in a theme.toml text (1, 1 when it is not there).
fn toml_pos(toml: &str, value: &str) -> (u32, u32) {
    toml.find(&format!("\"{value}\""))
        .map(|at| line_col(toml, at))
        .unwrap_or((1, 1))
}

/// Whether the chain has a file at `rel` (relative to a theme folder, inside it).
fn in_chain(chain: &Chain, rel: &str) -> bool {
    !rel.is_empty()
        && !rel.starts_with('/')
        && !rel.split('/').any(|p| p == "..")
        && chain.themes.iter().any(|t| t.dir.join(rel).exists())
}

/// Whether some `assets/` folder of the chain has a file `id` or `id.<ext>`.
fn in_assets_folder(chain: &Chain, id: &str) -> bool {
    chain.themes.iter().any(|t| {
        std::fs::read_dir(t.dir.join("assets")).is_ok_and(|rd| {
            rd.flatten().any(|e| {
                let n = e.file_name().to_string_lossy().to_string();
                n == id || n.strip_prefix(id).is_some_and(|r| r.starts_with('.'))
            })
        })
    })
}

/// What the host resolves an asset or slot id to, as far as the checker can tell without the user's
/// files: a declared `[[slot]]`, an `[assets]` key, a file of an `assets/` folder, or a path (`x.png`).
fn id_resolves(chain: &Chain, id: &str) -> bool {
    chain
        .themes
        .iter()
        .any(|t| t.manifest.slot.iter().any(|s| s.id == id) || t.manifest.assets.contains_key(id))
        || id.contains('.')
        || in_assets_folder(chain, id)
}

fn slot_ids(chain: &Chain, kind: Option<&str>) -> BTreeSet<String> {
    chain
        .themes
        .iter()
        .flat_map(|t| t.manifest.slot.iter())
        .filter(|s| kind.is_none_or(|k| s.kind == k))
        .map(|s| s.id.clone())
        .collect()
}

/// The files the overlay reads from a theme's folder to draw its guide: the guide view, the files its own window
/// imports, and what these import in turn. Where the theme at the head of the chain lacks one, the file it would
/// inherit is read for its imports, so that all that is missing is found at once.
fn overlay_guide_files(chain: &Chain) -> BTreeSet<PathBuf> {
    let mut found = BTreeSet::new();
    let mut todo: Vec<PathBuf> = std::iter::once(&GUIDE_VIEW)
        .chain(OVERLAY_GUIDE_FILES)
        .map(PathBuf::from)
        .collect();
    while let Some(rel) = todo.pop() {
        if found.len() > MAX_WALK_FILES || !found.insert(rel.clone()) {
            continue;
        }
        let text = chain
            .themes
            .iter()
            .map(|t| t.dir.join(&rel))
            .find(|f| f.is_file())
            .and_then(|f| std::fs::read_to_string(f).ok());
        let dir = rel.parent().map(Path::to_path_buf).unwrap_or_default();
        for p in scan_import_paths(&text.unwrap_or_default()) {
            // `@lco`, the compiler's own widgets and what leaves the theme folder are not the theme's
            if p.starts_with(['@', '/']) || p == "std-widgets.slint" || !p.ends_with(".slint") {
                continue;
            }
            let target = loader::normalize(&dir.join(p));
            if !target.starts_with("..") {
                todo.push(target);
            }
        }
    }
    found
}

/// All the 1.9 checks of this module for the theme at the head of the chain.
pub fn toml_diags(chain: &Chain, tid: &str, schema: &ApiSchema) -> Vec<Diagnostic> {
    let Some(me) = chain.themes.first() else {
        return vec![];
    };
    let m: &Manifest = &me.manifest;
    let toml = std::fs::read_to_string(me.dir.join("theme.toml")).unwrap_or_default();
    let at_toml = |d: Diagnostic, value: &str| {
        let (l, c) = toml_pos(&toml, value);
        d.at("theme.toml", l, c)
    };
    let mut out = vec![];

    // [overlay] file: the hosts read it from the theme's own folder only
    if let Some(f) = m.overlay.as_ref().and_then(|o| o.file.as_deref()) {
        let ok =
            !f.starts_with('/') && !f.split('/').any(|p| p == "..") && me.dir.join(f).is_file();
        if !ok {
            out.push(at_toml(
                Diagnostic::warning(
                    code::OVERLAY_FILE,
                    tid,
                    format!("[overlay] file \"{f}\" is not a file of the theme folder"),
                ),
                f,
            ));
        }
    }

    // a guide of its own: what the overlay needs to draw it. Like [overlay] file, from the theme's own folder only
    if me.dir.join(GUIDE_VIEW).is_file() {
        let no_guide = |why: String| {
            let msg = format!("the in-game overlay cannot draw this theme's own guide: {why}");
            Diagnostic::warning(code::OVERLAY_GUIDE, tid, msg)
        };
        let missing: Vec<String> = overlay_guide_files(chain)
            .iter()
            .filter(|f| !me.dir.join(f).is_file())
            .map(|f| format!("\"{}\"", f.display()))
            .collect();
        if !missing.is_empty() {
            let why = format!(
                "the theme folder has no {} (a file of a theme it extends does not count)",
                missing.join(", ")
            );
            out.push(no_guide(why).at(GUIDE_VIEW, 1, 1));
        }
        if m.overlay.as_ref().is_none_or(|o| o.file.is_none()) {
            let why = "theme.toml has no [overlay] file, by which the overlay finds the theme";
            out.push(no_guide(why.into()).at("theme.toml", 1, 1));
        }
    }

    // the other keys are about the guide of that file: without it the hosts draw NXE's, as NXE says it
    if let Some(o) = m.overlay.as_ref().filter(|o| o.file.is_none()) {
        for (key, said) in [
            ("dim", o.dim.is_some()),
            ("cards", o.cards.is_some()),
            ("close_ms", o.close_ms.is_some()),
            ("pictures", o.pictures.is_some()),
        ] {
            if said {
                out.push(at_toml(
                    Diagnostic::warning(
                        code::OVERLAY_FILE,
                        tid,
                        format!("[overlay] says `{key}` and names no file: nothing reads it, the in-game overlay will draw the app's own"),
                    ),
                    key,
                ));
            }
        }
    }

    // 1.53: the menu of the card at the foot needs the card, and the hosts make that for a theme that names its picture's size
    if m.guide
        .as_ref()
        .is_some_and(|g| g.card.as_deref() == Some("menu"))
        && !m
            .overlay
            .as_ref()
            .and_then(|o| o.pictures.as_ref())
            .is_some_and(|p| p.contains_key("foot"))
    {
        let msg = "[guide] card = \"menu\" and [overlay.pictures] names no `foot`: the guide has no card at its foot, so there is no such menu";
        out.push(at_toml(
            Diagnostic::warning(code::OVERLAY_GUIDE, tid, msg),
            "card",
        ));
    }

    // [[slot]]: a picture, sound or music fallback (or file) the theme folder has
    for s in &m.slot {
        if s.kind == "font" {
            continue;
        }
        for (what, p) in [("fallback", &s.fallback), ("file", &s.file)] {
            let Some(p) = p else { continue };
            if !in_chain(chain, p) {
                out.push(at_toml(
                    Diagnostic::warning(
                        code::SLOT_FILE,
                        tid,
                        format!(
                            "[[slot]] \"{}\": {what} \"{p}\" is not a file of the theme folder",
                            s.id
                        ),
                    ),
                    p,
                ));
            }
        }
    }

    // 1.54, [[entrance.picture]]: another console reads them, from the theme's own folder only
    let of_param = |p| {
        let p: &crate::manifest::ParamSpec = p;
        let of_options = p.options.iter().filter_map(|o| o.entrance.as_ref());
        of_options.chain(&p.entrance)
    };
    let entrances = m.entrance.iter().chain(m.param.iter().flat_map(of_param));
    for p in entrances.flat_map(|e| &e.picture) {
        let f = me.dir.join(&p.file);
        let size = image::ImageReader::open(&f)
            .and_then(|r| r.with_guessed_format())
            .map(|r| r.into_dimensions());
        let why = match size {
            Err(_) => "is not a file of the theme folder",
            Ok(Err(_)) => "is no png, jpeg or webp picture",
            Ok(Ok((w, h))) if w == 0 || h == 0 || w.max(h) > 8192 => "is larger than 8192 pixels",
            Ok(Ok(_)) => continue,
        };
        out.push(at_toml(
            Diagnostic::warning(
                code::ENTRANCE_PICTURE,
                tid,
                format!("[[entrance.picture]] \"{}\" {why}", p.file),
            ),
            &p.file,
        ));
    }

    // [[tip]] picture: a slot id, an [assets] key, an assets/ file or a path
    for tip in &m.tip {
        let Some(p) = tip.picture.as_deref().filter(|p| !p.is_empty()) else {
            continue;
        };
        if !(id_resolves(chain, p) && (!p.contains('.') || in_chain(chain, p))) {
            out.push(at_toml(
                Diagnostic::warning(
                    code::TIP_PICTURE,
                    tid,
                    format!("[[tip]] \"{}\": picture \"{p}\" is neither a declared [[slot]], an [assets] key nor a file of the theme", tip.id),
                ),
                p,
            ));
        }
    }

    // [tokens]: names the Tokens global has; a `slot:<id>` value names a declared slot
    if let Some(g) = schema.global("Tokens") {
        for k in m.tokens.keys() {
            if !g.props.iter().any(|p| &p.name == k) {
                out.push(at_toml(
                    Diagnostic::warning(
                        code::TOKEN_UNKNOWN,
                        tid,
                        format!(
                            "[tokens] \"{k}\" is not a token of the Tokens global of @lco; ignored"
                        ),
                    ),
                    k,
                ));
            }
        }
    }
    for (k, v) in &m.tokens {
        if let Some(id) = v.as_str().and_then(|s| s.strip_prefix("slot:"))
            && !slot_ids(chain, None).contains(id)
        {
            out.push(at_toml(
                Diagnostic::warning(
                    code::SLOT_UNDECLARED,
                    tid,
                    format!("[tokens] {k} = \"slot:{id}\": no [[slot]] has the id \"{id}\""),
                ),
                &format!("slot:{id}"),
            ));
        }
    }

    // 1.53: the hosts take the `motion` of a chosen option from a select only; 1.57: its `entrance` too, and that of the setting
    // itself from a toggle only
    for p in &m.param {
        let (select, toggle) = (p.kind == "select", p.kind == "toggle");
        for (what, wrong) in [
            (
                "`motion` of an option is read from a select only",
                !select && p.options.iter().any(|o| !o.motion.is_empty()),
            ),
            (
                "`entrance` of an option is read from a select only",
                !select && p.options.iter().any(|o| o.entrance.is_some()),
            ),
            (
                "`entrance` beside the kind is read from a toggle only",
                !toggle && p.entrance.is_some(),
            ),
        ] {
            if wrong {
                out.push(at_toml(
                    Diagnostic::warning(
                        code::PARAM_INVALID,
                        tid,
                        format!("[[param]] \"{}\": {what}", p.key),
                    ),
                    &p.key,
                ));
            }
        }
    }

    // the slot ids and param keys the sources use. The console's own settings are read by key as the theme's are, those the theme
    // leaves out aside
    let console = CONSOLE_SETTINGS
        .into_iter()
        .filter(|k| !m.settings.without.iter().any(|w| w == k));
    let params: BTreeSet<&str> = chain
        .themes
        .iter()
        .flat_map(|t| t.manifest.param.iter().map(|p| p.key.as_str()))
        .chain(console)
        .collect();
    let fonts = slot_ids(chain, Some("font"));
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    for (rel, text) in slint_texts(&me.dir) {
        for name in ["Lco.asset", "Lco.asset-source", "Lco.font"] {
            for c in calls(&text, name) {
                let Some(id) = c.arg.filter(|a| !a.is_empty()) else {
                    continue;
                };
                let ok = if name == "Lco.font" {
                    fonts.contains(&id)
                } else {
                    id_resolves(chain, &id)
                };
                if !ok && seen.insert((name.to_string(), id.clone())) {
                    let (l, col) = line_col(&text, c.at);
                    let what = if name == "Lco.font" {
                        "[[slot]] of kind \"font\""
                    } else {
                        "[[slot]], [assets] key or assets/ file"
                    };
                    out.push(
                        Diagnostic::warning(
                            code::SLOT_UNDECLARED,
                            tid,
                            format!("{name}(\"{id}\"): the theme has no {what} of that name"),
                        )
                        .at(rel.clone(), l, col),
                    );
                }
            }
        }
        for name in PARAM_CALLS {
            for c in calls(&text, name) {
                let Some(k) = c.arg else { continue };
                if !params.contains(k.as_str()) && seen.insert((name.to_string(), k.clone())) {
                    let (l, col) = line_col(&text, c.at);
                    out.push(
                        Diagnostic::warning(
                            code::PARAM_OF_UNDECLARED,
                            tid,
                            format!("{name}(\"{k}\"): no [[param]] has the key \"{k}\"; it reads as the default of its type"),
                        )
                        .at(rel.clone(), l, col),
                    );
                }
            }
        }
    }
    out
}
