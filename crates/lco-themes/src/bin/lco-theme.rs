//! `lco-theme`: check, pack, install, new, list, screens, schema, dev (spec 3.10).

use lco_themes::analyze::{CheckOptions, Report, analyze};
use lco_themes::diag::{Diagnostic, Level, code};
use lco_themes::discovery::ThemeRoots;
use lco_themes::mock::MockCase;
use lco_themes::{headless, pack, scaffold, vocab};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

struct Args {
    pos: Vec<String>,
    flags: Vec<(String, Option<String>)>,
}

const VALUE_FLAGS: &[&str] = &[
    "--mock",
    "--timeout",
    "--budget",
    "--builtin",
    "--user",
    "--extra",
    "--lib",
    "--base",
    "--config",
    "-o",
    "--extends",
    "--into",
    "--require",
];

const BOOL_FLAGS: &[&str] = &[
    "--strict",
    "--no-instantiate",
    "--json",
    "--quick",
    "--standalone",
];

/// The most positional words (command included) each command takes; `check` takes any number.
fn max_pos(cmd: &str) -> usize {
    match cmd {
        "check" | "screens" => usize::MAX,
        "list" | "schema" => 1,
        _ => 2,
    }
}

/// The theme folders every command may be pointed at.
const ROOT_FLAGS: &[&str] = &[
    "--builtin",
    "--user",
    "--extra",
    "--lib",
    "--base",
    "--config",
];

/// The options each command reads (besides `ROOT_FLAGS`): one it does not read is a usage error,
/// not silently ignored (r22-CC-7).
fn own_flags(cmd: &str) -> &'static [&'static str] {
    match cmd {
        "check" => &[
            "--json",
            "--strict",
            "--mock",
            "--timeout",
            "--no-instantiate",
            "--quick",
            "--budget",
        ],
        "pack" => &["-o", "--timeout"],
        "install" => &["--into", "--timeout"],
        "new" => &["--into", "--extends", "--standalone"],
        "list" => &["--timeout"],
        "screens" => &["--require"],
        _ => &[],
    }
}

/// The longest `--timeout` in seconds (an hour); more would be a typo, and a huge number used to
/// panic in `Duration::from_secs_f64`.
const MAX_TIMEOUT_S: f64 = 3600.0;

impl Args {
    /// Parse and validate; the error is a usage problem (exit 2).
    fn parse(raw: Vec<String>) -> Result<Args, String> {
        let (mut pos, mut flags) = (vec![], vec![]);
        let mut it = raw.into_iter();
        while let Some(a) = it.next() {
            if a.starts_with('-') && a.len() > 1 {
                let v = if VALUE_FLAGS.contains(&a.as_str()) {
                    Some(it.next().ok_or(format!("{a} needs a value"))?)
                } else if BOOL_FLAGS.contains(&a.as_str()) {
                    None
                } else {
                    return Err(format!("unknown option {a}"));
                };
                flags.push((a, v));
            } else {
                pos.push(a);
            }
        }
        let args = Args { pos, flags };
        if let Some(c) = args.pos.first() {
            for (f, _) in &args.flags {
                if !ROOT_FLAGS.contains(&f.as_str()) && !own_flags(c).contains(&f.as_str()) {
                    return Err(format!("{c} does not take {f}"));
                }
            }
        }
        if let Some(c) = args.pos.first()
            && args.pos.len() > max_pos(c)
        {
            return Err(format!(
                "{c} takes at most {} argument(s); got {}",
                max_pos(c) - 1,
                args.pos.len() - 1
            ));
        }
        if let Some(v) = args.get("--mock") {
            MockCase::parse(v).map_err(|e| format!("--mock: {e}"))?;
        }
        for (f, kind) in [("--timeout", 1), ("--budget", 1)] {
            if let Some(v) = args.get(f) {
                let ok = if kind == 0 {
                    v.parse::<u64>().is_ok()
                } else {
                    v.parse::<f64>().is_ok_and(|x| {
                        x.is_finite() && x > 0.0 && (f != "--timeout" || x <= MAX_TIMEOUT_S)
                    })
                };
                if !ok {
                    return Err(format!(
                        "{f} needs {} (got '{v}')",
                        if kind == 0 {
                            "a whole number"
                        } else {
                            "a positive number (a --timeout of at most 3600)"
                        }
                    ));
                }
            }
        }
        Ok(args)
    }
    fn has(&self, f: &str) -> bool {
        self.flags.iter().any(|(k, _)| k == f)
    }
    fn get(&self, f: &str) -> Option<&str> {
        self.flags
            .iter()
            .find(|(k, _)| k == f)
            .and_then(|(_, v)| v.as_deref())
    }
    fn all(&self, f: &str) -> Vec<&str> {
        self.flags
            .iter()
            .filter(|(k, _)| k == f)
            .filter_map(|(_, v)| v.as_deref())
            .collect()
    }
}

fn roots(a: &Args, theme_dir: Option<&Path>) -> ThemeRoots {
    let mut r = ThemeRoots::from_env();
    let b = a.all("--builtin");
    if !b.is_empty() {
        r.builtin = b.into_iter().map(PathBuf::from).collect();
        r.lib_dir = r.builtin[0].join("lco");
    }
    if let Some(u) = a.get("--user") {
        r.user = Some(PathBuf::from(u));
    }
    for e in a.all("--extra") {
        r.extra.push(PathBuf::from(e));
    }
    if let Some(l) = a.get("--lib") {
        r.lib_dir = PathBuf::from(l);
    }
    if let Some(b) = a.get("--base") {
        r.base_id = b.to_string();
    }
    if let Some(c) = a.get("--config") {
        r.config_dir = Some(PathBuf::from(c));
    }
    if let Some(p) = theme_dir
        .and_then(|d| d.canonicalize().ok())
        .and_then(|d| d.parent().map(Path::to_path_buf))
        && !r.builtin.contains(&p)
        && r.user.as_ref() != Some(&p)
    {
        r = r.with_extra(p);
    }
    r
}

fn print_report(r: &Report, json: bool) {
    if json {
        println!("{}", serde_json::to_string(r).unwrap());
        return;
    }
    for d in &r.diagnostics {
        println!("{d}");
    }
    let (e, w, i) = (
        r.count(Level::Error),
        r.count(Level::Warning),
        r.count(Level::Info),
    );
    println!(
        "{}: {} ({e} error{}, {w} warning{}, {i} info; compile {} ms; chain {})",
        r.theme_id,
        if r.ok { "ok" } else { "FAILED" },
        if e == 1 { "" } else { "s" },
        if w == 1 { "" } else { "s" },
        r.compile_ms,
        r.chain.join(" > ")
    );
}

fn timeout_report(dir: &Path, secs: f64) -> Report {
    let id = dir
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    Report {
        theme_id: id.clone(),
        dir: dir.to_string_lossy().to_string(),
        name: id.clone(),
        version: String::new(),
        ok: false,
        diagnostics: vec![Diagnostic::error(
            code::VALIDATOR_TIMEOUT,
            &id,
            format!("validation did not finish in {secs} s; the theme may hang"),
        )],
        screens: vec![],
        chain: vec![],
        compile_ms: 0,
        folder_hash: String::new(),
        has_params: false,
        variants: vec![],
        palettes: vec![],
    }
}

/// Why a validator run produced no report.
enum Fail {
    Timeout,
    Died,
}

/// Test hooks exist only in builds made for the tests: a hang and a panic in a worker thread
/// (every command that reads a third-party theme runs one).
fn test_hooks() {
    #[cfg(debug_assertions)]
    if std::env::var_os("LCO_TEST_MODE").is_some() {
        if let Some(ms) = std::env::var("LCO_TEST_HANG_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
        {
            std::thread::sleep(Duration::from_millis(ms));
        }
        if std::env::var_os("LCO_TEST_PANIC").is_some() {
            panic!("test panic in the validator");
        }
    }
}

/// Analyse on a worker thread so a theme that hangs the compiler can be abandoned (the process
/// exits). Every command that reads a third-party theme goes through here.
fn run_analysis(r: &ThemeRoots, dir: &Path, o: &CheckOptions, secs: f64) -> Result<Report, Fail> {
    let (tx, rx) = std::sync::mpsc::channel();
    let (d2, r2, o2) = (dir.to_path_buf(), r.clone(), o.clone());
    std::thread::spawn(move || {
        headless::init();
        test_hooks();
        let _ = tx.send(analyze(&r2, &d2, &o2).report);
    });
    match rx.recv_timeout(Duration::from_secs_f64(secs)) {
        Ok(r) => Ok(r),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Err(Fail::Timeout),
        Err(_) => Err(Fail::Died),
    }
}

fn cmd_check(a: &Args) -> ExitCode {
    if a.pos.len() < 2 {
        eprintln!(
            "usage: lco-theme check <dir>... [--json] [--strict] [--mock N] [--timeout S] [--no-instantiate]"
        );
        return ExitCode::from(2);
    }
    let rank = |c: u8| match c {
        2 => 4,
        4 => 3,
        1 => 2,
        3 => 1,
        _ => 0,
    };
    let mut worst = 0u8;
    for d in &a.pos[1..] {
        let c = check_one(a, PathBuf::from(d));
        if rank(c) > rank(worst) {
            worst = c;
        }
    }
    ExitCode::from(worst)
}

/// The options of `check`: every mock case by default (5000 games included), `--quick` the normal
/// case only (the app's own validation), `--mock N` adds a case with N games.
fn check_options(a: &Args) -> CheckOptions {
    let mut opts = CheckOptions {
        strict: a.has("--strict"),
        instantiate: !a.has("--no-instantiate"),
        mock_cases: MockCase::all(),
        ..Default::default()
    };
    if a.has("--quick") {
        opts.mock_cases = vec![MockCase::Normal];
    }
    if let Some(c) = a.get("--mock").and_then(|v| MockCase::parse(v).ok()) {
        opts.mock_cases.push(c);
    }
    if let Some(b) = a.get("--budget").and_then(|v| v.parse().ok()) {
        opts.compile_budget_ms = b;
    }
    opts
}

fn check_one(a: &Args, dir: PathBuf) -> u8 {
    let roots = roots(a, Some(&dir));
    #[allow(unused_mut)] // assigned in debug builds only
    let mut opts = check_options(a);
    #[cfg(debug_assertions)]
    if std::env::var_os("LCO_TEST_MODE").is_some() {
        opts.fake_compile_ms = std::env::var("LCO_TEST_FAKE_COMPILE_MS")
            .ok()
            .and_then(|v| v.parse().ok());
    }
    let secs = timeout_of(a);
    let json = a.has("--json");
    let report = match run_analysis(&roots, &dir, &opts, secs) {
        Ok(r) => r,
        Err(f) => return fail_code(f, &dir, secs, json),
    };
    print_report(&report, json);
    if !report.ok {
        1
    } else if opts.strict
        && (report.count(Level::Warning) > 0
            || report.has_code(lco_themes::diag::code::UNKNOWN_KEY))
    {
        3
    } else {
        0
    }
}

fn timeout_of(a: &Args) -> f64 {
    a.get("--timeout")
        .and_then(|v| v.parse().ok())
        .unwrap_or(20.0)
}

/// Exit codes: 0 ok, 1 errors or timeout, 2 usage, 3 warnings under --strict, 4 validator died.
/// With several folders the worst code wins (usage 2 counts as worst, then 4, 1, 3).
fn fail_code(f: Fail, dir: &Path, secs: f64, json: bool) -> u8 {
    match f {
        Fail::Timeout => {
            print_report(&timeout_report(dir, secs), json);
            1
        }
        Fail::Died => {
            eprintln!("the validator thread died");
            4
        }
    }
}

/// What `pack` and `install` check before they let a theme through: every data case (empty, one
/// game, long names, 5000 games), as `check` does, so a theme that fails on an empty library is
/// not packed or installed (r22-CC-6). `--quick` exists for `check` only.
fn gate_options() -> CheckOptions {
    CheckOptions {
        instantiate: true,
        mock_cases: MockCase::all(),
        ..Default::default()
    }
}

fn cmd_pack(a: &Args) -> ExitCode {
    let Some(dir) = a.pos.get(1).map(PathBuf::from) else {
        eprintln!("usage: lco-theme pack <dir> [-o file.lcotheme]");
        return ExitCode::from(2);
    };
    let opts = gate_options();
    let report = match run_analysis(&roots(a, Some(&dir)), &dir, &opts, timeout_of(a)) {
        Ok(r) => r,
        Err(f) => return ExitCode::from(fail_code(f, &dir, timeout_of(a), false)),
    };
    if !report.ok {
        print_report(&report, false);
        eprintln!("not packing a theme with errors");
        return ExitCode::from(1);
    }
    let id = report.theme_id.clone();
    let out = a
        .get("-o")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("{id}.lcotheme")));
    match pack::pack(&dir, &out) {
        Ok(n) => {
            println!("{} ({} KB of files)", out.display(), n / 1024);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e:#}");
            ExitCode::from(1)
        }
    }
}

fn cmd_install(a: &Args) -> ExitCode {
    let Some(file) = a.pos.get(1).map(PathBuf::from) else {
        eprintln!("usage: lco-theme install <file.lcotheme> [--into <user themes dir>]");
        return ExitCode::from(2);
    };
    let r = roots(a, None);
    let Some(user) = a
        .get("--into")
        .map(PathBuf::from)
        .or_else(|| r.user.clone())
    else {
        eprintln!("no user themes folder");
        return ExitCode::from(2);
    };
    let rr = r.clone().with_extra(user.clone());
    let opts = gate_options();
    let secs = timeout_of(a);
    match pack::install_checked(
        &file,
        &user,
        |id| r.is_reserved(id),
        |tmp| match run_analysis(&rr, tmp, &opts, secs) {
            Ok(rep) => rep.errors().map(|d| d.to_string()).collect(),
            Err(Fail::Timeout) => vec![format!(
                "validation did not finish in {secs} s; the theme may hang"
            )],
            Err(Fail::Died) => vec!["the validator died".to_string()],
        },
    ) {
        Ok(id) => {
            println!("installed {id} into {}", user.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e:#}");
            ExitCode::from(1)
        }
    }
}

fn cmd_new(a: &Args) -> ExitCode {
    let Some(id) = a.pos.get(1) else {
        eprintln!("usage: lco-theme new <id> [--extends <theme> | --standalone] [--into <folder>]");
        return ExitCode::from(2);
    };
    if a.has("--standalone") && a.get("--extends").is_some() {
        eprintln!("--standalone and --extends cannot be used together");
        return ExitCode::from(2);
    }
    let extends = if a.has("--standalone") {
        None
    } else {
        a.get("--extends")
    };
    let r = roots(a, None);
    let parent = a
        .get("--into")
        .map(PathBuf::from)
        .or_else(|| r.user.clone())
        .unwrap_or_else(|| PathBuf::from("."));
    match scaffold::write_new(&parent, id, extends, &r.lib_dir) {
        Ok(d) => {
            println!("{}", d.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e:#}");
            ExitCode::from(1)
        }
    }
}

fn cmd_list(a: &Args) -> ExitCode {
    let r = roots(a, None);
    let (found, diags) = r.list();
    for l in found {
        let rep = run_analysis(&r, &l.dir, &CheckOptions::default(), timeout_of(a));
        println!(
            "{:<20} {:<8} {:<8} {}",
            l.id,
            format!("{:?}", l.origin).to_lowercase(),
            match rep {
                Ok(r) if r.ok => "ok",
                Ok(_) => "FAILED",
                Err(Fail::Timeout) => "TIMEOUT",
                Err(Fail::Died) => "DIED",
            },
            l.dir.display()
        );
    }
    for d in diags {
        println!("{d}");
    }
    ExitCode::SUCCESS
}

/// `lco-theme screens`: the route and layer ids. `lco-theme screens --require 1.2 [<dir>...]`
/// (spec 7.3, 10.4): per theme, which screens of 7.2 its own files provide and which fall back to
/// a theme of its chain; exit 1 on a missing screen, on a probe (or a theme that lists a request-1
/// screen in `[screens] implemented`) that only falls back for a request-1 screen, and on a 1.2
/// theme whose `categories` screen has no `[screens] params` (D65); 2 on a usage error. Without a
/// folder it checks every theme of the built-in folder (a folder with a `theme.toml`) except the test
/// themes, whose names start with `_`.
fn cmd_screens(a: &Args) -> ExitCode {
    if let Some(v) = a.get("--require") {
        if v != "1.2" {
            eprintln!(
                "lco-theme screens: --require knows 1.2 only (the table of spec 7.2), got '{v}'"
            );
            return ExitCode::from(2);
        }
        return screens_require(a);
    }
    if a.pos.len() > 1 {
        eprintln!("usage: lco-theme screens [--require 1.2 [<dir>...]]");
        return ExitCode::from(2);
    }
    for r in vocab::ROUTES {
        println!("{r:<16} page");
    }
    for l in vocab::LAYERS {
        println!(
            "{l:<16} {}",
            if *l == "toast" { "always on" } else { "layer" }
        );
    }
    ExitCode::SUCCESS
}

fn screens_require(a: &Args) -> ExitCode {
    let r = roots(a, None);
    let dirs: Vec<PathBuf> = if a.pos.len() > 1 {
        a.pos[1..].iter().map(PathBuf::from).collect()
    } else {
        let mut v: Vec<PathBuf> = vec![];
        for b in &r.builtin {
            let mut found: Vec<PathBuf> = std::fs::read_dir(b)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name().is_some_and(|n| {
                        let n = n.to_string_lossy();
                        (!r.base_id.is_empty() && n == r.base_id) || !n.starts_with('_')
                    }) && p.join("theme.toml").is_file()
                })
                .collect();
            found.sort();
            v.extend(found);
        }
        if v.is_empty() {
            eprintln!(
                "lco-theme screens: no theme in the built-in folder (test themes, named _*, are skipped)"
            );
            return ExitCode::from(2);
        }
        v
    };
    let mut worst = 0u8;
    for d in dirs {
        let r = roots(a, Some(&d));
        match lco_themes::analyze::screens_check(&r, &d) {
            Err(diags) => {
                for x in &diags {
                    println!("{x}");
                }
                println!(
                    "{}: FAILED (the manifest or the extends chain is broken)",
                    d.display()
                );
                worst = 1;
            }
            Ok(c) => {
                println!(
                    "{} (api {}, chain {}{})",
                    c.theme_id,
                    c.api,
                    c.chain.join(" > "),
                    if c.probe { ", probe" } else { "" }
                );
                for s in &c.screens {
                    let how = match (&s.from, s.own, s.inline) {
                        (None, _, _) => "MISSING".to_string(),
                        (Some(_), true, true) => "own (drawn by the entry)".to_string(),
                        (Some(f), false, true) => format!("drawn by the entry of {f}"),
                        (Some(_), true, false) => "own file".to_string(),
                        (Some(f), false, false) => format!("falls back to {f}"),
                    };
                    let extra = if s.id == "categories" {
                        format!(
                            "; params pages {}",
                            if c.params.ok {
                                format!("drawn ({})", c.params.provider)
                            } else {
                                format!("not declared by {}", c.params.provider)
                            }
                        )
                    } else {
                        String::new()
                    };
                    println!("  {:<16} {how}{extra}", s.id);
                }
                for p in &c.problems {
                    println!("  error: {p}");
                }
                if c.problems.is_empty() {
                    println!("{}: screens ok for 1.2", c.theme_id);
                } else {
                    println!(
                        "{}: FAILED ({} problem{})",
                        c.theme_id,
                        c.problems.len(),
                        if c.problems.len() == 1 { "" } else { "s" }
                    );
                    worst = 1;
                }
            }
        }
    }
    ExitCode::from(worst)
}

fn main() -> ExitCode {
    lco_themes::loader::pin_experimental_features();
    let a = match Args::parse(std::env::args().skip(1).collect()) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("lco-theme: {e}");
            return ExitCode::from(2);
        }
    };
    match a.pos.first().map(String::as_str) {
        Some("check") => cmd_check(&a),
        Some("pack") => cmd_pack(&a),
        Some("install") => cmd_install(&a),
        Some("new") => cmd_new(&a),
        Some("list") => cmd_list(&a),
        Some("screens") => cmd_screens(&a),
        Some("schema") => {
            println!("{}", lco_themes::manifest::SCHEMA_JSON);
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!(
                "lco-theme <check|pack|install|new|list|screens|schema> ...  (spec docs/phase3-spec.md 3.10)"
            );
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
#[path = "lco_theme/tests.rs"]
mod tests;
