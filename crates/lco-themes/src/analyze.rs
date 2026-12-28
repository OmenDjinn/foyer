//! The validation pipeline (spec 3.7). One function, `analyze`, runs steps 1 to 8 (and 9 when
//! asked): the same code in the CLI (`lco-theme check`), in the child process the app spawns, and
//! in the app when it compiles the theme it is about to show.

use crate::chain::{self, Chain, ChainTheme};
use crate::diag::{Diagnostic, Level, code};
use crate::discovery::ThemeRoots;
use crate::loader::{self, LoaderCtx, block_on, new_compiler};
use crate::manifest::{self, Manifest};
use crate::mock::{MockApp, MockCase};
use crate::params::{self, UserSettings};
use crate::schema::ApiSchema;
use crate::vocab;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use slint_interpreter::{CompilationResult, ComponentDefinition, DiagnosticLevel, ValueType};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

mod assets;
mod nav;
mod scan;

pub(crate) use assets::image_file_too_big;
use assets::{
    AssetCtx, LitKind, PixelBudget, check_asset_ref, classify_literal, report_pixel_budget,
    scan_assets,
};
pub use nav::{
    EntryFiles, KNOWN_ZONES, NO_ZONE_WARNING, ParamsPages, REQUEST_1_SCREENS, SCREENS_1_2,
    ScreenSource, ScreensCheck, UsedFile, draws_screen_inline, entry_files, hint_zones,
    nav_zone_diags, params_pages, screens_check,
};
pub(crate) use scan::{blank_trivia, scan_import_paths, scan_slint_files};
pub use scan::{
    scan_asset_refs, scan_export_aliases, scan_global_decls, scan_zone_bindings,
    scan_zone_bindings_skipping, scan_zone_writes, zone_owners,
};

/// The compile budget of the app's own checks (the theme list, a switch). `lco-theme check` keeps
/// 150 ms for theme authors (1500 in a debug build), but the app checks a theme at any moment,
/// also while the machine is busy with something else, and keeps the report until the theme
/// changes: with the author's budget every shipped theme then showed "warnings (1)" in the list
/// for good (the 6a gate: 213 to 312 ms with a load of 20).
pub const APP_COMPILE_BUDGET_MS: u64 = if cfg!(debug_assertions) {
    10_000
} else {
    1_000
};

#[derive(Debug, Clone)]
pub struct CheckOptions {
    /// `--strict`: warnings count as failures (the CLI decides the exit code from the report)
    pub strict: bool,
    /// step 9: instantiate with mock data (needs a platform: the CLI uses the headless backend)
    pub instantiate: bool,
    pub mock_cases: Vec<MockCase>,
    /// compile time above which `slow-compile` is reported
    pub compile_budget_ms: u64,
    pub app_version: String,
    pub features: Vec<String>,
    /// test hook: pretend the compile took this long (only with `LCO_TEST_MODE=1`)
    pub fake_compile_ms: Option<u64>,
}

impl Default for CheckOptions {
    fn default() -> Self {
        CheckOptions {
            strict: false,
            instantiate: false,
            mock_cases: vec![MockCase::Normal],
            // 150 ms is the release budget; a debug build compiles several times slower, and every
            // shipped theme would show "warnings (1)" in the picture of the theme list (r2b-ui-1-7)
            compile_budget_ms: if cfg!(debug_assertions) { 1500 } else { 150 },
            app_version: crate::APP_VERSION.to_string(),
            features: vocab::DEFAULT_FEATURES
                .iter()
                .map(|s| s.to_string())
                .collect(),
            fake_compile_ms: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScreenReport {
    pub id: String,
    /// id of the theme whose file serves this screen (`None`: nobody has it)
    pub from: Option<String>,
    /// themes whose own file for this screen failed and was replaced
    pub failed_in: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub theme_id: String,
    pub dir: String,
    pub name: String,
    pub version: String,
    pub ok: bool,
    pub diagnostics: Vec<Diagnostic>,
    pub screens: Vec<ScreenReport>,
    pub chain: Vec<String>,
    pub compile_ms: u64,
    pub folder_hash: String,
    pub has_params: bool,
    pub variants: Vec<(String, String)>,
    pub palettes: Vec<(String, String)>,
}

impl Report {
    pub fn errors(&self) -> impl Iterator<Item = &Diagnostic> {
        self.diagnostics.iter().filter(|d| d.is_error())
    }
    pub fn count(&self, l: Level) -> usize {
        self.diagnostics.iter().filter(|d| d.level == l).count()
    }
    pub fn has_code(&self, c: &str) -> bool {
        self.diagnostics.iter().any(|d| d.code == c)
    }
    pub fn first(&self, c: &str) -> Option<&Diagnostic> {
        self.diagnostics.iter().find(|d| d.code == c)
    }
}

pub struct Analysis {
    pub report: Report,
    /// the compiled result the definition came from (kept so a worker thread can hand it to the
    /// UI thread through `into_send`, see `Prepared`)
    pub result: Option<CompilationResult>,
    pub def: Option<ComponentDefinition>,
    pub chain: Option<Chain>,
    pub manifest: Option<Manifest>,
}

/// Deepest folder level and most entries the folder walks (hash, asset scan) look at.
const MAX_WALK_DEPTH: usize = 16;

pub(crate) const MAX_WALK_FILES: usize = 5000;

/// Most pixels all images of one theme may add up to.
const MAX_TOTAL_PIXELS: u64 = 120_000_000;

/// Content hash of everything the result depends on: the theme and its chain folders, the shipped
/// library, and the app version. Every entry counts, dot files and link targets too; files are hashed by content.
pub fn folder_hash(dirs: &[PathBuf], lib_dir: &Path, app_version: &str) -> String {
    folder_hash_with_rules(dirs, lib_dir, app_version, VALIDATOR_RULES)
}

/// Version of the checks themselves. Raise it whenever a rule is added or tightened, so a cached
/// "ok" from an older checker is not trusted (the app version alone does not change in a dev
/// build).
pub const VALIDATOR_RULES: u32 = 6;

/// [`folder_hash`] with an explicit rules version (tests).
pub fn folder_hash_with_rules(
    dirs: &[PathBuf],
    lib_dir: &Path,
    app_version: &str,
    rules: u32,
) -> String {
    let mut h = Sha256::new();
    h.update(app_version.as_bytes());
    h.update(rules.to_le_bytes());
    // never follows a link (a theme can hold `x -> /`); depth and file count are capped
    fn walk(dir: &Path, h: &mut Sha256, depth: usize, count: &mut usize) {
        if depth > MAX_WALK_DEPTH {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let p = e.path();
            let name = e.file_name();
            *count += 1;
            if *count > MAX_WALK_FILES {
                return;
            }
            h.update(name.as_encoded_bytes());
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                // the target text is part of the key, so a re-pointed link changes it
                h.update(b"->");
                if let Ok(t) = std::fs::read_link(&p) {
                    h.update(t.as_os_str().as_encoded_bytes());
                }
            } else if ft.is_dir() {
                walk(&p, h, depth + 1, count);
            } else if let Ok(md) = std::fs::symlink_metadata(&p) {
                h.update(md.len().to_le_bytes());
                // content, streamed: a large file changed in place keeps its size and may keep
                // its mtime, so size and time are no key (r22-VL-6)
                if let Ok(mut f) = std::fs::File::open(&p) {
                    let mut buf = [0u8; 64 * 1024];
                    while let Ok(n) = std::io::Read::read(&mut f, &mut buf) {
                        if n == 0 {
                            break;
                        }
                        h.update(&buf[..n]);
                    }
                }
            }
        }
    }
    for d in dirs.iter().chain(std::iter::once(&lib_dir.to_path_buf())) {
        h.update(d.as_os_str().as_encoded_bytes());
        walk(d, &mut h, 0, &mut 0);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Map a Slint diagnostic's path to (theme-relative file) for display.
/// Read the entry file. A symlink is never followed (r9-TL-7): its target could be any text on
/// the machine, and the compiler's messages quote tokens from it.
fn read_entry(ctx: &LoaderCtx, path: &Path) -> Result<String, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    match std::fs::symlink_metadata(path) {
        Ok(md) if md.file_type().is_symlink() => {
            return Err(format!(
                "import-escape: '{name}' is a symbolic link; theme files must be real files"
            ));
        }
        Ok(md) if !md.is_file() => return Err(format!("'{name}' is not a file")),
        Err(e) => return Err(format!("cannot read '{name}': {e}")),
        _ => {}
    }
    let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if !ctx.is_allowed(&real) {
        return Err(format!(
            "import-escape: '{name}' leaves the theme folder and its extends chain"
        ));
    }
    std::fs::read_to_string(&real).map_err(|e| format!("cannot read '{name}': {e}"))
}

/// Point the relative `@image-url` literals of an inherited entry file at the ancestor folder,
/// unless the child ships a file of that name itself (r9-TL-8).
fn rebase_entry_assets(text: &str, ancestor: &Path, child: &Path) -> String {
    let mut edits: Vec<(usize, usize, String)> = vec![];
    for (off, lit, is_font) in scan_asset_refs(text) {
        let LitKind::Relative(rel) = classify_literal(&lit) else {
            continue;
        };
        let lp = Path::new(&rel);
        if is_font || rel != lit {
            continue;
        }
        // only a plain literal (no escapes) can be replaced in place
        let Some(len) = text.get(off..).and_then(|t| t.find('"')) else {
            continue;
        };
        if text[off..off + len] != lit || shadowed_by_child(child, lp) {
            continue;
        }
        edits.push((off, len, ancestor.join(lp).to_string_lossy().into_owned()));
    }
    let mut out = text.to_string();
    for (off, len, rep) in edits.into_iter().rev() {
        out.replace_range(off..off + len, &rep);
    }
    out
}

/// The child ships something under that name (a link or a missing target counts too: it is
/// checked as the child's own reference, never skipped).
fn shadowed_by_child(child: &Path, rel: &Path) -> bool {
    std::fs::symlink_metadata(child.join(rel)).is_ok()
}

fn display_file(ctx: &LoaderCtx, path: &Path) -> String {
    let p = loader::normalize(path);
    if let Some((e, k)) = ctx.inherited_entry.borrow().as_ref()
        && *e == p
    {
        let rel = p
            .strip_prefix(&ctx.chain_dirs[0])
            .unwrap_or(&p)
            .to_string_lossy()
            .to_string();
        return format!("{}/{rel}", ctx.chain_ids[*k]);
    }
    let p = if p.exists() {
        std::fs::canonicalize(&p).unwrap_or(p)
    } else {
        p
    };
    if let Some(k) = ctx.owner(&p) {
        let rel = p
            .strip_prefix(&ctx.chain_dirs[k])
            .unwrap_or(&p)
            .to_string_lossy()
            .to_string();
        return if k == 0 {
            rel
        } else {
            format!("{}/{rel}", ctx.chain_ids[k])
        };
    }
    if let Ok(rel) = p.strip_prefix(&ctx.lib_dir) {
        return format!("lco/{}", rel.display());
    }
    p.to_string_lossy().to_string()
}

fn convert(
    ctx: &LoaderCtx,
    tid: &str,
    d: &slint_interpreter::Diagnostic,
    as_warning: bool,
) -> Option<Diagnostic> {
    let level = match d.level() {
        DiagnosticLevel::Error if as_warning => Level::Warning,
        DiagnosticLevel::Error => Level::Error,
        DiagnosticLevel::Warning => Level::Warning,
        _ => Level::Info,
    };
    let (line, col) = d.line_column();
    let file = d
        .source_file()
        .map(|p| display_file(ctx, p))
        .unwrap_or_default();
    let msg = d.message().to_string();
    if let Some(i) = msg.find("import-escape:") {
        let text = msg[i + "import-escape:".len()..].trim().to_string();
        return Some(
            Diagnostic::new(
                if as_warning {
                    Level::Warning
                } else {
                    Level::Error
                },
                code::IMPORT_ESCAPE,
                tid,
                format!("import {text}"),
            )
            .at(file, line as u32, col as u32),
        );
    }
    // Slint reports a missing file after the escape with a second error; keep the first only
    Some(Diagnostic::new(level, code::COMPILE_ERROR, tid, msg).at(file, line as u32, col as u32))
}

struct Compiled {
    res: Option<CompilationResult>,
    def: Option<ComponentDefinition>,
    diags: Vec<Diagnostic>,
    has_error: bool,
    /// every error is located in the entry file itself: no screen of the chain can fix it, so the
    /// per-screen probe is skipped (it compiles each screen of every chain member, about 10 s for a
    /// child of base in a debug build, over the 5 s of the child validator; M4 theme-base merge)
    errors_in_entry_only: bool,
}

fn compile_theme(
    ctx: &Rc<LoaderCtx>,
    roots: &ThemeRoots,
    entry: &Path,
    source: &str,
    tid: &str,
) -> Compiled {
    let c = new_compiler(ctx, &roots.lib_dir);
    let res = block_on(c.build_from_source(source.to_string(), entry.to_path_buf()));
    let mut diags = vec![];
    for d in res.diagnostics() {
        if let Some(x) = convert(ctx, tid, &d, false) {
            diags.push(x);
        }
    }
    let has_error = res.has_errors();
    let errors_in_entry_only = has_error
        && res
            .diagnostics()
            .filter(|d| d.level() == DiagnosticLevel::Error)
            .all(|d| d.source_file().is_some_and(|f| f == entry));
    let def = if has_error {
        None
    } else {
        res.component(vocab::ROOT_COMPONENT)
    };
    if !has_error && def.is_none() {
        let names: Vec<&str> = res.component_names().collect();
        diags.push(Diagnostic::error(code::COMPONENT_MISSING, tid, format!("the entry file must export 'component Theme inherits Window' (exported components: {names:?})")).at(entry.file_name().unwrap_or_default().to_string_lossy(), 1, 1));
        return Compiled {
            res: None,
            def: None,
            diags,
            has_error: true,
            errors_in_entry_only: false,
        };
    }
    Compiled {
        res: if has_error { None } else { Some(res) },
        def,
        diags,
        has_error,
        errors_in_entry_only,
    }
}

fn probe_screen(
    ctx: &Rc<LoaderCtx>,
    roots: &ThemeRoots,
    file: &Path,
    tid: &str,
) -> Vec<Diagnostic> {
    let src = format!(
        "import {{ Screen }} from {:?};\nexport component Probe inherits Window {{ Screen {{ }} }}\n",
        file.to_string_lossy()
    );
    let vpath = ctx.chain_dirs[0].join("__probe.slint");
    let c = new_compiler(ctx, &roots.lib_dir);
    let res = block_on(c.build_from_source(src, vpath));
    res.diagnostics()
        .filter(|d| d.level() == DiagnosticLevel::Error)
        .filter_map(|d| convert(ctx, tid, &d, true))
        .map(|mut d| {
            // a screen may fail and be replaced by the parent's, but an import that escapes the
            // theme folder is a security finding about the theme, never "a screen failed"
            if d.code == code::IMPORT_ESCAPE {
                d.level = Level::Error;
            }
            d
        })
        .collect()
}

/// Whether a theme written against API `theme` (major, minor) is refused by an app with API `app`: the
/// code of the error (`api-major-mismatch` for another major, `api-minor-newer` for a newer minor), or
/// `None` when it loads. A 1.3 theme on a 1.2 app is refused; a 1.2 theme on a 1.3 app loads.
pub fn api_gate(theme: (u32, u32), app: (u32, u32)) -> Option<&'static str> {
    if theme.0 != app.0 {
        Some(code::API_MAJOR)
    } else if theme.1 > app.1 {
        Some(code::API_MINOR_NEWER)
    } else {
        None
    }
}

/// Step 2 for one manifest: API version, `min_app`, `requires`. `who` is the id the problems
/// are reported under, `parent` the id of the ancestor when `m` is not the theme itself.
fn compat_checks(
    m: &Manifest,
    opts: &CheckOptions,
    tid: &str,
    parent: Option<&str>,
) -> Vec<Diagnostic> {
    let mut out: Vec<Diagnostic> = vec![];
    let (maj, min) = m.api_version();
    let gate = api_gate((maj, min), (vocab::API_MAJOR, vocab::API_MINOR));
    if gate == Some(code::API_MAJOR) {
        out.push(
            Diagnostic::error(
                code::API_MAJOR,
                tid,
                format!(
                    "theme API {}.{} is not supported (this app supports {}.x)",
                    maj,
                    min,
                    vocab::API_MAJOR
                ),
            )
            .at("theme.toml", 1, 1),
        );
    } else if gate == Some(code::API_MINOR_NEWER) {
        out.push(Diagnostic::error(code::API_MINOR_NEWER, tid, format!("this theme needs an app with theme API {maj}.{min}; this app has {}.{} (update the app, or lower `api` if the theme uses nothing newer)", vocab::API_MAJOR, vocab::API_MINOR)).at("theme.toml", 1, 1));
    }
    if let Some(need) = &m.min_app
        && vocab::version_cmp(&opts.app_version, need).is_lt()
    {
        out.push(
            Diagnostic::error(
                code::MIN_APP,
                tid,
                format!("needs app {need} or newer (this is {})", opts.app_version),
            )
            .at("theme.toml", 1, 1),
        );
    }
    for f in m
        .requires
        .as_ref()
        .map(|r| r.features.clone())
        .unwrap_or_default()
    {
        if !opts.features.contains(&f) {
            out.push(
                Diagnostic::error(
                    code::REQUIRES_MISSING,
                    tid,
                    format!("needs the feature '{f}', which this app does not have"),
                )
                .at("theme.toml", 1, 1),
            );
        }
    }
    if let Some(p) = parent {
        for d in &mut out {
            d.message = format!("(parent theme '{p}') {}", d.message);
        }
    }
    out
}

/// r16-TG-4: a .slint file of the theme that has the same relative path as a file of one of its
/// ancestors replaces it only when another file of the theme imports it. A file that nobody in the
/// theme imports is dead: the ancestor's file stays in use and nothing on screen changes.
fn dead_overrides(chain: &Chain, entry: &str, diags: &mut Vec<Diagnostic>) {
    let Some((own, parents)) = chain.themes.split_first() else {
        return;
    };
    if parents.is_empty() {
        return;
    }
    let mut files = vec![];
    scan_slint_files(&own.dir, &mut files, 0, &mut 0);
    files.sort();
    let texts: Vec<(PathBuf, String)> = files
        .iter()
        .filter_map(|f| Some((f.clone(), std::fs::read_to_string(f).ok()?)))
        .collect();
    // an entry file the theme does not have is the ancestor's, compiled at the theme's own path:
    // what it imports is looked up in the theme first
    let mut sources: Vec<(PathBuf, String)> = texts.clone();
    if !own.dir.join(entry).is_file()
        && let Some(t) = parents
            .iter()
            .find_map(|p| std::fs::read_to_string(p.dir.join(entry)).ok())
    {
        sources.push((own.dir.join(entry), t));
    }
    let imported: std::collections::HashSet<PathBuf> = sources
        .iter()
        .flat_map(|(f, t)| {
            let base = f.parent().unwrap_or(&own.dir).to_path_buf();
            scan_import_paths(t)
                .into_iter()
                .filter(|p| !p.starts_with('@'))
                .map(move |p| loader::normalize(&base.join(p)))
        })
        .collect();
    for (f, _) in &texts {
        let Ok(rel) = f.strip_prefix(&own.dir) else {
            continue;
        };
        if rel == Path::new(entry) {
            continue;
        }
        let Some(owner) = parents.iter().find(|p| p.dir.join(rel).is_file()) else {
            continue;
        };
        if !imported.contains(&loader::normalize(f)) {
            diags.push(
                Diagnostic::warning(
                    code::DEAD_OVERRIDE,
                    &own.id,
                    format!(
                        "{} replaces the file of '{}' only when a file of this theme imports it; nothing does, so it has no effect",
                        rel.display(),
                        owner.id
                    ),
                )
                .at(rel.to_string_lossy().to_string(), 1, 1),
            );
        }
    }
}

/// Check one theme folder. `dir` is the theme folder (any place; its parent need not be a root).
pub fn analyze(roots: &ThemeRoots, dir: &Path, opts: &CheckOptions) -> Analysis {
    let folder_id = dir
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut diags: Vec<Diagnostic> = vec![];
    let finish = |mut diags: Vec<Diagnostic>,
                  theme_id: String,
                  m: Option<&Manifest>,
                  chain: Option<&Chain>,
                  screens: Vec<ScreenReport>,
                  compile_ms: u64,
                  def: Option<ComponentDefinition>,
                  roots: &ThemeRoots| {
        diags.sort_by_key(|d| std::cmp::Reverse(d.level));
        let ok = !diags.iter().any(|d| d.is_error());
        let dirs: Vec<PathBuf> = chain
            .map(|c| c.dirs())
            .unwrap_or_else(|| vec![dir.to_path_buf()]);
        Report {
            theme_id,
            dir: dir.to_string_lossy().to_string(),
            name: m.map(|m| m.name.clone()).unwrap_or_default(),
            version: m.map(|m| m.version.clone()).unwrap_or_default(),
            ok,
            diagnostics: diags,
            screens,
            chain: chain.map(|c| c.ids()).unwrap_or_default(),
            compile_ms,
            folder_hash: folder_hash(&dirs, &roots.lib_dir, &opts.app_version),
            has_params: m.is_some_and(|m| {
                !m.param.is_empty() || !m.variant.is_empty() || !m.palette.is_empty()
            }),
            variants: m
                .map(|m| {
                    m.variant
                        .iter()
                        .map(|v| (v.id.clone(), v.label.clone()))
                        .collect()
                })
                .unwrap_or_default(),
            palettes: m
                .map(|m| {
                    m.palette
                        .iter()
                        .map(|v| (v.id.clone(), v.label.clone()))
                        .collect()
                })
                .unwrap_or_default(),
        }
        .pipe(|report| Analysis {
            report,
            result: None,
            def: if ok { def } else { None },
            chain: chain.cloned(),
            manifest: m.cloned(),
        })
    };

    // 1. manifest
    let parsed = manifest::load(dir, &folder_id);
    diags.extend(parsed.diags);
    let Some(m) = parsed.manifest else {
        return finish(diags, folder_id, None, None, vec![], 0, None, roots);
    };
    let tid = m.id.clone();

    // 2. api and app compatibility (the theme, then every parent in the chain, step 3)
    diags.extend(compat_checks(&m, opts, &tid, None));
    if diags.iter().any(|d| {
        d.is_error()
            && matches!(
                d.code.as_str(),
                code::API_MAJOR | code::MIN_APP | code::REQUIRES_MISSING
            )
    }) {
        return finish(diags, tid, Some(&m), None, vec![], 0, None, roots);
    }

    // 3. extends chain
    let start = ChainTheme {
        id: tid.clone(),
        dir: dir.to_path_buf(),
        manifest: m.clone(),
        origin: None,
    };
    let Some(chain) = chain::resolve(roots, start, &mut diags) else {
        return finish(diags, tid, Some(&m), None, vec![], 0, None, roots);
    };
    // a parent that needs a newer app, API or feature is as unusable as the theme itself
    for t in chain.themes.iter().skip(1) {
        diags.extend(compat_checks(&t.manifest, opts, &tid, Some(&t.id)));
    }
    if diags.iter().any(|d| {
        d.is_error()
            && matches!(
                d.code.as_str(),
                code::API_MAJOR | code::MIN_APP | code::REQUIRES_MISSING | code::API_MINOR_NEWER
            )
    }) {
        return finish(diags, tid, Some(&m), Some(&chain), vec![], 0, None, roots);
    }

    // schema of the shipped api (also the source of the contract global list)
    let schema = match ApiSchema::load(&roots.api_slint()) {
        Ok(s) => s,
        Err(e) => {
            diags.push(Diagnostic::error(
                code::COMPILE_ERROR,
                &tid,
                format!("cannot read the shipped API: {e}"),
            ));
            return finish(diags, tid, Some(&m), Some(&chain), vec![], 0, None, roots);
        }
    };

    // 5. static asset scan of the theme's own files
    // (every folder of the chain, the parents under their own id)
    let mut px = PixelBudget::default();
    let versions = crate::gate::MemberVersions::load(&roots.api_slint());
    for t in &chain.themes {
        // a global the API added after the minor this theme declares was not part of the contract
        // when it was written: its name may be the theme's own (a private `global Tokens` in an api 1.8
        // theme)
        let declared = match t.manifest.api_version() {
            (crate::vocab::API_MAJOR, minor) => minor,
            _ => crate::vocab::API_MINOR,
        };
        let contract: Vec<String> = schema
            .global_names()
            .into_iter()
            .filter(|g| {
                versions
                    .as_ref()
                    .and_then(|v| v.type_version(g))
                    .is_none_or(|since| since <= declared)
            })
            .collect();
        scan_assets(&t.dir, &t.id, &t.manifest, &contract, &mut px, &mut diags);
    }
    report_pixel_budget(&tid, &px, &mut diags);

    dead_overrides(&chain, &m.entry, &mut diags);
    // spec 7.1: the theme writes Nav.zone, with names the app has hints for
    diags.extend(nav_zone_diags(&chain, &tid));
    // phase 6a, spec 3.4: the theme's own [sounds] and [audio] files, and its parents' [sounds]
    diags.extend(crate::audio_check::audio_diags(&chain));
    // 1.9: members newer than the declared api, [overlay]/[[slot]]/[[tip]]/[tokens] against the folder,
    // and the slot ids and param keys the sources use
    if let Some(v) = &versions {
        diags.extend(crate::gate::member_diags(&chain, &tid, m.api_version(), v));
    }
    diags.extend(crate::tomlcheck::toml_diags(&chain, &tid, &schema));

    // 4/6/7. compile (fast path: one compile; probes only if it fails)
    let ctx = LoaderCtx::new(&chain.dirs(), &chain.ids(), &roots.lib_dir);
    let entry_rel = m.entry.clone();
    let entry_owner = chain
        .themes
        .iter()
        .position(|t| t.dir.join(&entry_rel).is_file());
    let (entry, entry_text) = match entry_owner {
        Some(k) => {
            // an inherited entry file is the ancestor's text mounted at the theme's own path, so the
            // theme's own screens and components are the ones it imports
            let src = chain.themes[k].dir.join(&entry_rel);
            let text = match read_entry(&ctx, &src) {
                Ok(t) => t,
                Err(msg) => {
                    diags.push(Diagnostic::error(code::IMPORT_ESCAPE, &tid, msg).at(
                        entry_rel.clone(),
                        1,
                        1,
                    ));
                    return finish(diags, tid, Some(&m), Some(&chain), vec![], 0, None, roots);
                }
            };
            let mounted = ctx.chain_dirs[0].join(&entry_rel);
            if k > 0 {
                // the text is compiled at the child's path (its own screens win), so its relative
                // images must still point into the ancestor, and its errors name the ancestor
                // a file the child ships under the same name is the child's own reference: the
                // rebase leaves it relative, so it gets every asset check here (r22-VL-4)
                let child = &ctx.chain_dirs[0];
                let croot = std::fs::canonicalize(child).unwrap_or(child.to_path_buf());
                for (off, lit, is_font) in scan_asset_refs(&text) {
                    if let LitKind::Relative(n) = classify_literal(&lit)
                        && !is_font
                        && shadowed_by_child(child, Path::new(&n))
                    {
                        let (l, c) = manifest::line_col(&text, off);
                        let cx = AssetCtx {
                            theme_dir: child,
                            root: &croot,
                            tid: &tid,
                            m: &m,
                            rel_file: &entry_rel,
                            at: (l, c),
                        };
                        let base = mounted.parent().unwrap_or(child);
                        check_asset_ref(&cx, base, &lit, false, &mut px, &mut diags);
                    }
                }
                report_pixel_budget(&tid, &px, &mut diags);
                let text = rebase_entry_assets(&text, &ctx.chain_dirs[k], &ctx.chain_dirs[0]);
                *ctx.inherited_entry.borrow_mut() = Some((loader::normalize(&mounted), k));
                (mounted, text)
            } else {
                (mounted, text)
            }
        }
        None => {
            diags.push(
                Diagnostic::error(
                    code::COMPILE_ERROR,
                    &tid,
                    format!("entry file '{entry_rel}' not found in the theme or its extends chain"),
                )
                .at("theme.toml", 1, 1),
            );
            return finish(diags, tid, Some(&m), Some(&chain), vec![], 0, None, roots);
        }
    };
    let t0 = Instant::now();
    let mut compiled = compile_theme(&ctx, roots, &entry, &entry_text, &tid);
    let mut screens_report: Vec<ScreenReport> = vec![];
    let mut screen_diags: Vec<Diagnostic> = vec![];
    if compiled.has_error && !compiled.errors_in_entry_only {
        // 6. probe every screen file of every chain member from the theme down; replace failing ones
        for id in vocab::screen_ids() {
            let cands: Vec<(usize, PathBuf)> = ctx
                .chain_dirs
                .iter()
                .enumerate()
                .map(|(k, d)| (k, d.join("screens").join(format!("{id}.slint"))))
                .filter(|(_, p)| p.is_file())
                .collect();
            if cands.is_empty() {
                continue;
            }
            let mut failed_in = vec![];
            let mut chosen: Option<(usize, PathBuf)> = None;
            let mut failed_files: Vec<PathBuf> = vec![];
            for (k, p) in &cands {
                let errs = probe_screen(&ctx, roots, p, &tid);
                if errs.is_empty() {
                    chosen = Some((*k, p.clone()));
                    break;
                }
                failed_in.push(ctx.chain_ids[*k].clone());
                failed_files.push(std::fs::canonicalize(p).unwrap_or(p.clone()));
                screen_diags.extend(errs);
            }
            if failed_files.is_empty() {
                continue;
            }
            match &chosen {
                Some((k, p)) => {
                    for f in &failed_files {
                        ctx.replace
                            .borrow_mut()
                            .insert(f.clone(), std::fs::canonicalize(p).unwrap_or(p.clone()));
                    }
                    let n_err = screen_diags
                        .iter()
                        .filter(|d| d.file.contains(&format!("screens/{id}.slint")))
                        .count()
                        .max(1);
                    screen_diags.push(
                        Diagnostic::warning(
                            code::SCREEN_FAILED,
                            &tid,
                            format!(
                                "screens/{id}.slint failed ({n_err} errors); using the one from {}",
                                ctx.chain_ids[*k]
                            ),
                        )
                        .at(format!("screens/{id}.slint"), 1, 1),
                    );
                }
                None => {
                    screen_diags.push(Diagnostic::error(code::SCREEN_FAILED, &tid, format!("screens/{id}.slint failed and no theme in the chain has a working one")).at(format!("screens/{id}.slint"), 1, 1));
                }
            }
            screens_report.push(ScreenReport {
                id: id.to_string(),
                from: chosen.map(|(k, _)| ctx.chain_ids[k].clone()),
                failed_in,
            });
        }
        if !ctx.replace.borrow().is_empty() {
            compiled = compile_theme(&ctx, roots, &entry, &entry_text, &tid);
        }
    }
    let compile_ms = t0.elapsed().as_millis() as u64
        + opts
            .fake_compile_ms
            .filter(|_| cfg!(debug_assertions) && std::env::var_os("LCO_TEST_MODE").is_some())
            .unwrap_or(0);
    if compile_ms > opts.compile_budget_ms {
        diags.push(Diagnostic::warning(
            code::SLOW_COMPILE,
            &tid,
            format!(
                "compile took {compile_ms} ms (budget {})",
                opts.compile_budget_ms
            ),
        ));
    }
    // a failed compile: report only the final diagnostics; screen probe errors stay as warnings
    diags.extend(screen_diags);
    // screens the theme declares but does not have
    for id in &m.screens.implemented {
        let own = ctx.chain_dirs[0]
            .join("screens")
            .join(format!("{id}.slint"));
        if !own.is_file() {
            let from = chain
                .themes
                .iter()
                .skip(1)
                .find(|t| t.dir.join("screens").join(format!("{id}.slint")).is_file())
                .map(|t| t.id.clone());
            diags.push(Diagnostic::info(
                code::SCREEN_MISSING,
                &tid,
                match &from {
                    Some(a) => format!("screen '{id}' is not implemented; using the one from {a}"),
                    None => {
                        format!("screen '{id}' is not implemented and no theme in the chain has it")
                    }
                },
            ));
        }
    }
    diags.extend(compiled.diags.clone());
    let def = compiled.def.clone();
    let result = compiled.res.clone();

    // 8. introspection of the contract
    if let Some(def) = &def {
        introspect(def, &schema, roots, &tid, &m, &mut diags);
    }

    // 9. mock instantiation
    let mut def_out = def.clone();
    if let Some(def) = &def {
        let resolved = {
            let mut d2 = vec![];
            let user = UserSettings::load(roots.config_dir.as_deref(), &tid);
            let r = params::resolve(&chain, &user, None, None, 0, &mut d2);
            diags.extend(d2);
            r
        };
        diags.extend(params::check_targets(
            def,
            &resolved,
            &tid,
            &crate::tomlcheck::param_reads(&chain),
        ));
        if opts.instantiate && !diags.iter().any(|d| d.is_error()) {
            let schema = Rc::new(schema.clone());
            for case in &opts.mock_cases {
                if let Some(d) = instantiate_check(def, schema.clone(), *case, &resolved, &tid) {
                    diags.push(d);
                    def_out = None;
                    break;
                }
            }
        }
    }
    screens_report.sort_by(|a, b| a.id.cmp(&b.id));
    let mut out = finish(
        diags,
        tid,
        Some(&m),
        Some(&chain),
        screens_report,
        compile_ms,
        def_out,
        roots,
    );
    if out.def.is_some() {
        out.result = result;
    }
    out
}

trait Pipe: Sized {
    fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R {
        f(self)
    }
}

impl<T> Pipe for T {}

fn introspect(
    def: &ComponentDefinition,
    schema: &ApiSchema,
    roots: &ThemeRoots,
    tid: &str,
    m: &Manifest,
    diags: &mut Vec<Diagnostic>,
) {
    let exported: Vec<String> = def.globals().collect();
    let missing: Vec<&str> = schema
        .globals
        .iter()
        .map(|g| g.name.as_str())
        .filter(|g| !exported.iter().any(|e| e == g))
        .collect();
    let hint = "add `export * from \"@lco/api.slint\";` to the entry file";
    if missing.len() > 3 {
        diags.push(Diagnostic::error(code::EXPORT_MISSING, tid, format!("the entry file does not export the globals {missing:?} ({hint}; exported globals: {exported:?})")).at(m.entry.clone(), 1, 1));
    } else {
        for g in &missing {
            diags.push(Diagnostic::error(code::EXPORT_MISSING, tid, format!("the entry file does not export the global '{g}' (exported globals: {exported:?})")).at(m.entry.clone(), 1, 1));
        }
    }
    // reference types: compile the shipped API alone
    let ctx = LoaderCtx::new(
        std::slice::from_ref(&roots.lib_dir),
        &["lco".into()],
        &roots.lib_dir,
    );
    let c = new_compiler(&ctx, &roots.lib_dir);
    let reference = block_on(c.build_from_source(
        "export * from \"@lco/api.slint\";\nexport component Ref inherits Window {}\n".into(),
        roots.lib_dir.join("__ref.slint"),
    ));
    if let Some(rdef) = reference.component("Ref") {
        for g in schema.globals.iter().filter(|g| exported.contains(&g.name)) {
            let want: BTreeMap<String, ValueType> = rdef
                .global_properties(&g.name)
                .map(|i| i.collect())
                .unwrap_or_default();
            let have: BTreeMap<String, ValueType> = def
                .global_properties(&g.name)
                .map(|i| i.collect())
                .unwrap_or_default();
            for (p, wt) in &want {
                match have.get(p) {
                    None => diags.push(Diagnostic::error(code::WRONG_TYPE, tid, format!("{}.{p} is missing (expected {wt:?}); the contract global was redeclared", g.name)).at(m.entry.clone(), 1, 1)),
                    Some(ht) if ht != wt => diags.push(Diagnostic::error(code::WRONG_TYPE, tid, format!("{}.{p} has type {ht:?}, expected {wt:?}", g.name)).at(m.entry.clone(), 1, 1)),
                    _ => {}
                }
            }
            let want_cb: Vec<String> = rdef
                .global_callbacks(&g.name)
                .map(|i| i.collect())
                .unwrap_or_default();
            let have_cb: Vec<String> = def
                .global_callbacks(&g.name)
                .map(|i| i.collect())
                .unwrap_or_default();
            for cb in want_cb.iter().filter(|c| !have_cb.contains(c)) {
                diags.push(
                    Diagnostic::error(
                        code::WRONG_TYPE,
                        tid,
                        format!(
                            "{}.{cb} callback is missing; the contract global was redeclared",
                            g.name
                        ),
                    )
                    .at(m.entry.clone(), 1, 1),
                );
            }
        }
    }
    // root contract
    let props: BTreeMap<String, ValueType> = def.properties().collect();
    match props.get("theme-name") {
        Some(ValueType::String) => {}
        Some(t) => diags.push(
            Diagnostic::error(
                code::WRONG_TYPE,
                tid,
                format!("Theme.theme-name has type {t:?}, expected String"),
            )
            .at(m.entry.clone(), 1, 1),
        ),
        None => diags.push(
            Diagnostic::error(
                code::WRONG_TYPE,
                tid,
                "Theme.theme-name is missing (expected `in property <string> theme-name`)"
                    .to_string(),
            )
            .at(m.entry.clone(), 1, 1),
        ),
    }
    let fns: Vec<String> = def.functions().collect();
    for f in vocab::REQUIRED_FUNCTIONS {
        if !fns.iter().any(|x| x == f) {
            diags.push(
                Diagnostic::error(
                    code::FUNCTION_MISSING,
                    tid,
                    format!("the root component must provide 'public function {f}()'"),
                )
                .at(m.entry.clone(), 1, 1),
            );
        }
    }
}

#[cfg(debug_assertions)]
thread_local! {
    static FAIL_CREATE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static FAIL_FOCUS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Test hook (debug builds, this thread only): make the first `lco-focus()` call count as failed.
#[cfg(debug_assertions)]
pub fn test_fail_focus(on: bool) {
    FAIL_FOCUS.with(|f| f.set(on));
}

/// Test hook (debug builds, this thread only): make `create()` count as failed, so a test can
/// see the INSTANTIATE_FAILED report that no real fixture makes (r9-TC-7).
#[cfg(debug_assertions)]
pub fn test_fail_create(on: bool) {
    FAIL_CREATE.with(|f| f.set(on));
}

/// Step 9 for one mock case. Needs a Slint platform (the headless one in the CLI).
fn instantiate_check(
    def: &ComponentDefinition,
    schema: Rc<ApiSchema>,
    case: MockCase,
    resolved: &params::Resolved,
    tid: &str,
) -> Option<Diagnostic> {
    #[cfg(debug_assertions)]
    if FAIL_CREATE.with(|f| f.get()) {
        return Some(Diagnostic::error(
            code::INSTANTIATE_FAILED,
            tid,
            "creating the theme with mock data failed: test hook",
        ));
    }
    let inst = match def.create() {
        Ok(i) => i,
        Err(e) => {
            return Some(Diagnostic::error(
                code::INSTANTIATE_FAILED,
                tid,
                format!("creating the theme with mock data failed: {e}"),
            ));
        }
    };
    let app = MockApp::new(schema.clone(), case);
    app.wire(&inst);
    params::apply(&inst, &schema, resolved);
    // a layout pass at a real size: a repeater is only built when its window is shown and laid
    // out, so a model of a billion rows shows up here, in the limited child, not in the app
    let inst = {
        use slint::ComponentHandle;
        inst.window().set_size(slint::PhysicalSize::new(1920, 1080));
        // hidden (and freed) when this check returns, so the next mock case starts without it
        match crate::headless::Shown::new(inst) {
            Ok(i) => i,
            Err(e) => {
                return Some(Diagnostic::error(
                    code::INSTANTIATE_FAILED,
                    tid,
                    format!("showing the theme with mock data failed: {e}"),
                ));
            }
        }
    };
    {
        slint::platform::update_timers_and_animations();
        // walking the elements builds every repeater row
        let _ =
            i_slint_backend_testing::ElementHandle::find_by_element_type_name(&*inst, "Rectangle")
                .count();
        // Slint refuses a model that is too big to build and says so only in its log
        if let Some(l) = crate::headless::take_logs()
            .into_iter()
            .find(|l| l.contains("too many to instantiate"))
        {
            return Some(Diagnostic::error(
                code::INSTANTIATE_FAILED,
                tid,
                format!("a repeater is too big: {}", l.trim()),
            ));
        }
    }
    #[cfg(debug_assertions)]
    let hook_fail = FAIL_FOCUS.with(|f| f.get());
    #[cfg(not(debug_assertions))]
    let hook_fail = false;
    let first = if hook_fail {
        Err(slint_interpreter::InvokeError::NoSuchCallable)
    } else {
        inst.invoke("lco-focus", &[])
    };
    if let Err(e) = first {
        return Some(Diagnostic::error(
            code::FOCUS_FAILED,
            tid,
            format!("lco-focus() failed: {e}"),
        ));
    }
    // every route and layer once, so a screen that fails at run time shows up here
    for r in vocab::ROUTES {
        app.set_route(r, "none");
        if inst.invoke("lco-focus", &[]).is_err() {
            return Some(Diagnostic::error(
                code::FOCUS_FAILED,
                tid,
                format!("lco-focus() failed on route '{r}'"),
            ));
        }
        slint::platform::update_timers_and_animations();
    }
    for l in vocab::LAYERS {
        app.set_route("home", l);
        if inst.invoke("lco-focus", &[]).is_err() {
            return Some(Diagnostic::error(
                code::FOCUS_FAILED,
                tid,
                format!("lco-focus() failed on layer '{l}'"),
            ));
        }
        slint::platform::update_timers_and_animations();
    }
    app.set_route("home", "none");
    let _ = inst.invoke("lco-clear-focus", &[]);
    None
}

#[cfg(test)]
mod scan_tests {
    use super::{rebase_entry_assets, scan_asset_refs};
    #[test]
    fn an_inherited_entry_points_its_relative_images_at_the_ancestor() {
        // r9-TL-8
        let t = tempfile::tempdir().unwrap();
        let (anc, child) = (t.path().join("anc"), t.path().join("child"));
        std::fs::create_dir_all(&child).unwrap();
        std::fs::create_dir_all(&anc).unwrap();
        std::fs::write(child.join("own.png"), b"x").unwrap();
        let src = r#"A { source: @image-url("bg.png"); } B { source: @image-url("own.png"); } C { source: @image-url("https://x/y.png"); }"#;
        let out = rebase_entry_assets(src, &anc, &child);
        assert!(
            out.contains(&format!("\"{}/bg.png\"", anc.display())),
            "{out}"
        );
        assert!(
            out.contains("\"own.png\""),
            "a file the child ships stays relative: {out}"
        );
        assert!(out.contains("https://x/y.png"));
    }
    fn lits(t: &str) -> Vec<String> {
        scan_asset_refs(t).into_iter().map(|r| r.1).collect()
    }
    #[test]
    fn finds_refs_after_a_url_string_and_with_spaces() {
        assert_eq!(
            lits(r#"property <string> n: "http://x"; Image { source: @image-url("/etc/a.png"); }"#),
            ["/etc/a.png"]
        );
        assert_eq!(lits(r#"x: @image-url ( "../b.png" );"#), ["../b.png"]);
        assert_eq!(lits("x: @image-url(\n  \"c.png\");"), ["c.png"]);
    }
    #[test]
    fn ignores_comments_and_strings() {
        assert!(
            lits(
                "// @image-url(\"/a.png\")\n/* @image-url(\"/b\") */ x: \"@image-url(\\\"/c\\\")\";"
            )
            .is_empty()
        );
    }
    #[test]
    fn reads_font_imports_only_when_bare() {
        assert_eq!(lits("import \"f.ttf\";"), ["f.ttf"]);
        assert!(lits("import { A } from \"x.slint\";").is_empty());
        assert!(lits("reimport \"f.ttf\";").is_empty());
    }
    #[test]
    fn literals_are_unescaped_like_slint_before_the_checks() {
        // r17-TS-2: \u{2e} is a dot, so this is "../x.png"
        assert_eq!(
            lits(r#"x: @image-url("\u{2e}\u{2e}/x.png");"#),
            ["../x.png"]
        );
        assert_eq!(lits(r#"x: @image-url("a\\b.png");"#), ["a\\b.png"]);
        assert_eq!(lits(r#"x: @image-url("a\"b.png");"#), ["a\"b.png"]);
        assert_eq!(lits(r#"x: @image-url("\u{2F}etc/a.png");"#), ["/etc/a.png"]);
    }
    #[test]
    fn block_comments_nest() {
        // the comment ends at the second */, so the second ref is code
        assert_eq!(
            lits("/* a /* b */ @image-url(\"/hidden.png\") */ x: @image-url(\"/seen.png\");"),
            ["/seen.png"]
        );
        // an unterminated nested comment swallows the rest, as in Slint
        assert!(lits("/* /* */ @image-url(\"/a.png\")").is_empty());
    }
}

#[cfg(test)]
mod h4_scan_tests {
    use super::scan::skip_template;
    use super::{scan_asset_refs, scan_export_aliases};
    fn lits(t: &str) -> Vec<String> {
        scan_asset_refs(t).into_iter().map(|r| r.1).collect()
    }
    #[test]
    fn at_image_url_is_found_in_every_spelling() {
        // r22-VL-2
        assert_eq!(lits(r#"x: @image_url("/a.png");"#), ["/a.png"]);
        assert_eq!(lits("x: @ image-url(\"/b.png\");"), ["/b.png"]);
        assert_eq!(lits("x: @/* c */image_url (\"/c.png\");"), ["/c.png"]);
        assert!(lits(r#"x: @image-urls("/d.png");"#).is_empty());
    }
    #[test]
    fn a_template_holding_a_string_with_a_brace_is_skipped_whole() {
        // r22-VL-3
        let src = "a: \"x\\{ f(\"}\") }y\"; b: @image-url(\"/after.png\");";
        assert_eq!(lits(src), ["/after.png"]);
        let t = "{ \"}\" } rest";
        assert_eq!(&t[skip_template(t.as_bytes(), 1)..], " rest");
    }
    #[test]
    fn export_aliases_are_listed_unless_they_come_from_the_shipped_api() {
        let a = scan_export_aliases("export { A as Actions, B as C }");
        assert_eq!(
            a.iter().map(|x| x.1.as_str()).collect::<Vec<_>>(),
            ["Actions", "C"]
        );
        assert!(scan_export_aliases("export { A as Actions } from \"@lco/api.slint\";").is_empty());
        assert!(
            scan_export_aliases("// export { A as Actions }\n x: \"export { A as B }\";")
                .is_empty()
        );
    }
}
