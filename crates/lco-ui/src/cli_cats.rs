//! The command-line entries that run before the config, the library and the window (spec 12.1, 4.8, 4.9):
//! `lutris-console cats ...`, `--check-helper`, `--identity-probe <pga.db> [--state-db <file>]` and
//! `--helper-path`.
//!
//! `main()` calls [`dispatch`] right after the `--version` early return and before
//! `Config::load_read_only`, `select_backend` and `slint::set_xdg_app_id`: nothing here touches Slint, a
//! backend, the user's config or the library. Each entry prints to stdout or stderr and gives the exit code.
//! This file is the lutris row's (spec 12.1); the ui agent does not edit the dispatch lines in `main.rs`.
//!
//! `cats restore` and `--identity-probe` read what they need from the process once ([`CliEnv`]) and write
//! to the two streams they are given, so the tests run them on their own folders and environment.

use lco_core::categories::{
    CatsRestored, IdentityRow, RestoreOpts, RestorePlan, Writer, restore_plan,
};
use lco_core::paths::LutrisPaths;
use lco_core::policy::{self, WritePolicy};
use lco_state::identity::{IdState, LUTRIS};
use std::io::Write;
use std::path::{Path, PathBuf};

/// One of the four entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// `lutris-console cats <subcommand> ...` (the first argument): `cats restore`, spec 4.8.
    Cats,
    /// `--check-helper`: is the Python helper installed and does it import Lutris (spec 4.4).
    CheckHelper,
    /// `--identity-probe <pga.db> [--state-db <file>]`: the identity plan, test mode only (spec 4.9, 11).
    IdentityProbe,
    /// `--helper-path`: the one path of the installed helper (spec 4.4).
    HelperPath,
    /// `--components ...` (the first argument): the parts that are updated on their own (docs/components.md).
    Components,
}

/// Which entry `args` (without the program name) asks for, if any. `cats` counts only as the first
/// argument (a subcommand); the three flags count wherever they are, like `--version`, and the first
/// one given wins.
pub fn entry_of(args: &[String]) -> Option<Entry> {
    if args.first().is_some_and(|a| a == "cats") {
        return Some(Entry::Cats);
    }
    if args.first().is_some_and(|a| a == "--components") {
        return Some(Entry::Components);
    }
    args.iter().find_map(|a| match a.as_str() {
        "--check-helper" => Some(Entry::CheckHelper),
        "--identity-probe" => Some(Entry::IdentityProbe),
        "--helper-path" => Some(Entry::HelperPath),
        _ => None,
    })
}

/// Run the entry `args` asks for and return its exit code, or `None` when `args` names none of the four
/// (the app then starts as before).
pub fn dispatch(args: &[String]) -> Option<i32> {
    let entry = entry_of(args)?;
    Some(run(entry, args))
}

fn run(entry: Entry, args: &[String]) -> i32 {
    match entry {
        Entry::HelperPath => {
            println!("{}", lco_core::lutris_helper::helper_path().display());
            0
        }
        Entry::Components => crate::parts::cli(&args[1..]),
        Entry::CheckHelper => match python_arg(args) {
            Ok(python) => {
                // a test run outside a fixture starts no helper (spec 4.9): the cause line, exit 1
                let test = policy::is_test_mode(args, lco_desktop::fakes_required());
                let cmd = crate::installed_helper(python.as_deref(), test);
                let (line, code) = check_helper_line(&cmd);
                println!("{line}");
                code
            }
            Err(msg) => {
                eprintln!("lutris-console --check-helper: {msg}");
                2
            }
        },
        Entry::Cats => {
            let env = CliEnv::from_process(args);
            cats(
                &args[1..],
                &env,
                &mut std::io::stdout().lock(),
                &mut std::io::stderr().lock(),
            )
        }
        Entry::IdentityProbe => {
            let env = CliEnv::from_process(args);
            identity_probe(
                args,
                &env,
                &mut std::io::stdout().lock(),
                &mut std::io::stderr().lock(),
            )
        }
    }
}

/// `--check-helper [--python <path>]`: the interpreter to use (None: the default, /usr/bin/python3). The
/// setting `lutris_python` is not read here: the entries run before the config is loaded.
fn python_arg(args: &[String]) -> Result<Option<std::path::PathBuf>, String> {
    match args.iter().position(|a| a == "--python") {
        None => Ok(None),
        Some(i) => match args.get(i + 1) {
            Some(p) if !p.is_empty() && !p.starts_with("--") => Ok(Some(p.into())),
            _ => Err("--python needs a path".to_string()),
        },
    }
}

/// The line `--check-helper` prints and its exit code: the ok line and 0, or the cause and 1 (D73).
fn check_helper_line(cmd: &lco_core::lutris_helper::HelperCmd) -> (String, i32) {
    match lco_core::lutris_helper::check_helper(cmd) {
        Ok(line) => (line, 0),
        Err(cause) => (cause, 1),
    }
}

// ---------------------------------------------------------------------------------------------------
// What the entries read from the process

/// Everything `cats restore` and `--identity-probe` read from the process, read once (spec 4.9 "The two
/// command-line entries"). The tests build their own.
#[derive(Debug, Clone)]
pub struct CliEnv {
    /// Test mode: `lco_core::policy::is_test_mode` of the arguments and `lco_desktop::fakes_required()`.
    pub test_mode: bool,
    /// `LCO_LUTRIS_DATA_DIR`, read in test mode only (4.9 F7): `None` outside test mode.
    pub data_dir_var: Option<PathBuf>,
    /// The login home from the passwd database.
    pub passwd_home: Option<PathBuf>,
    /// Lutris's paths from `lco_core::policy::discover_paths_with` (the variable ignored outside test
    /// mode); `None` in test mode without the variable and a marker (the restore is then refused).
    pub paths: Option<LutrisPaths>,
    /// The console's data folder (`<data home>/lutris-console`): the real `state.db` and `backups/`.
    pub console_dir: PathBuf,
    /// Seconds since the epoch (the identity scan's clock).
    pub now: i64,
}

impl CliEnv {
    /// The process's own values.
    pub fn from_process(args: &[String]) -> CliEnv {
        CliEnv::with(
            args,
            lco_desktop::fakes_required(),
            &|k| std::env::var_os(k),
            policy::passwd_home(),
            lco_state::now(),
        )
    }

    /// The values from the environment lookup `get` (tests give their own): test mode by
    /// `lco_core::policy::is_test_mode`; `LCO_LUTRIS_DATA_DIR` read only in test mode and Lutris's
    /// folder from `lco_core::policy::discover_paths_with`, the one resolver of 4.9 (F7).
    pub fn with(
        args: &[String],
        env_says_test: bool,
        get: &dyn Fn(&str) -> Option<std::ffi::OsString>,
        passwd_home: Option<PathBuf>,
        now: i64,
    ) -> CliEnv {
        let test_mode = policy::is_test_mode(args, env_says_test);
        CliEnv {
            test_mode,
            data_dir_var: get(lco_core::paths::ENV_DATA_DIR)
                .filter(|v| test_mode && !v.is_empty())
                .map(PathBuf::from),
            paths: policy::discover_paths_with(test_mode, get, passwd_home.as_deref()).ok(),
            passwd_home,
            console_dir: lco_core::lutris_helper::data_home_with(get)
                .join(lco_core::lutris_helper::CONSOLE_REL),
            now,
        }
    }

    /// The policy of `cats restore` (4.9, R2-3): in test mode `Fixture` by the marker rule or `Off`; else
    /// `Real` only for the login home's Lutris folder with a database that has the Lutris tables.
    fn restore_policy(&self) -> WritePolicy {
        if self.test_mode {
            // the root is not read in test mode: the variable and its marker decide
            return policy::resolve_cli(
                true,
                Path::new(""),
                self.data_dir_var.as_deref(),
                self.passwd_home.as_deref(),
                false,
            );
        }
        let Some(paths) = &self.paths else {
            return WritePolicy::Off("no Lutris folder".into());
        };
        policy::resolve_cli(
            false,
            &paths.data_dir,
            None,
            self.passwd_home.as_deref(),
            policy::pga_has_lutris_tables(&paths.pga_path),
        )
    }
}

/// The value after `flag` in `args`, if the flag is there: `Err` when the value is missing.
fn flag_value<'a>(args: &'a [String], flag: &str) -> Result<Option<&'a str>, String> {
    match args.iter().position(|a| a == flag) {
        None => Ok(None),
        Some(i) => match args.get(i + 1) {
            Some(v) if !v.is_empty() && !v.starts_with("--") => Ok(Some(v.as_str())),
            _ => Err(format!("{flag} needs a value")),
        },
    }
}

/// The identities of the state.db at `path` (it exists) that `cats restore` may map to: active and
/// missing, never retired (r28-LD-7), and how many retired ones were left out. Read-only, never
/// migrated, nothing written beside the file (4.9; `lco_core::categories::open_read_only_quiet`); the
/// rows come through `lco-state`. A file older than this build gives `lco_state::Error::Invalid` with
/// the word "needs", as `StateDb::open_no_migrate` does.
fn read_state_identities(path: &Path) -> Result<(Vec<IdentityRow>, usize), lco_state::Error> {
    let conn = lco_core::categories::open_read_only_quiet(path)?;
    let ver = lco_state::db::schema_version(&conn)?;
    if ver < lco_state::db::LATEST {
        return Err(lco_state::Error::Invalid(format!(
            "state.db is at version {ver}, this app needs {}; it is upgraded when the console starts",
            lco_state::db::LATEST
        )));
    }
    let all = lco_state::identity::identities(&conn, LUTRIS)?;
    let retired = all.iter().filter(|i| i.state == IdState::Retired).count();
    let rows = all
        .into_iter()
        .filter(|i| i.state != IdState::Retired)
        .filter_map(|i| {
            Some(IdentityRow {
                game_id: i.source_id.parse().ok()?,
                // the stored detail as it is: lco-core cuts it to its suffix (lco_base::detail_suffix)
                suffix: i.detail,
                fingerprint: i.fingerprint,
            })
        })
        .collect();
    Ok((rows, retired))
}

// ---------------------------------------------------------------------------------------------------
// cats restore (spec 4.8)

const CATS_USAGE: &str =
    "usage: lutris-console cats restore <snapshot> [--category NAME] [--yes] [--state-db FILE]";

/// `lutris-console cats <args>` (`args` without `cats`). Exit 0: a dry run, or a restore that worked;
/// 1: refused or failed (nothing written); 2: a usage error; 3: the restore was written, but the check
/// after the write failed (Verification 2).
pub fn cats(args: &[String], env: &CliEnv, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match args.first().map(String::as_str) {
        Some("restore") => cats_restore(&args[1..], env, out, err),
        _ => {
            let _ = writeln!(err, "{CATS_USAGE}");
            2
        }
    }
}

fn cats_restore(args: &[String], env: &CliEnv, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let fail = |err: &mut dyn Write, code: i32, msg: &str| {
        let _ = writeln!(err, "lutris-console cats restore: {msg}");
        code
    };
    // the arguments: one snapshot, --category NAME, --yes, --state-db FILE
    let (category, state_arg) = match (
        flag_value(args, "--category"),
        flag_value(args, "--state-db"),
    ) {
        (Ok(c), Ok(s)) => (c, s),
        (Err(e), _) | (_, Err(e)) => return fail(err, 2, &format!("{e}\n{CATS_USAGE}")),
    };
    let yes = args.iter().any(|a| a == "--yes");
    let mut positional = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--category" | "--state-db" => i += 2,
            "--yes" => i += 1,
            a if a.starts_with("--") => {
                return fail(err, 2, &format!("unknown option {a}\n{CATS_USAGE}"));
            }
            _ => {
                positional.push(PathBuf::from(&args[i]));
                i += 1;
            }
        }
    }
    let [snapshot] = positional.as_slice() else {
        return fail(err, 2, CATS_USAGE);
    };

    // the policy, and which state.db (4.9)
    let policy = env.restore_policy();
    if env.test_mode
        && let WritePolicy::Off(why) = &policy
    {
        // a test run never resolves the user's real Lutris folder (4.9)
        return fail(err, 1, &format!("not written: {why}"));
    }
    let Some(paths) = env.paths.as_ref() else {
        return fail(err, 1, "not written: no Lutris folder");
    };
    let state_path = match (state_arg, &policy) {
        (Some(f), _) => {
            match policy::state_db_arg_allowed(&policy, Path::new(f), env.passwd_home.as_deref()) {
                Ok(p) => p,
                Err(why) => return fail(err, 2, &why),
            }
        }
        (None, WritePolicy::Fixture(fx)) => fx.root.join("state.db"),
        (None, _) => env.console_dir.join("state.db"),
    };
    if !state_path.is_file() {
        return fail(
            err,
            1,
            &format!(
                "no state.db: links cannot be matched ({} does not exist)",
                state_path.display()
            ),
        );
    }
    // read-only, never migrated, never created, nothing made beside it (4.6, 4.9)
    let (ids, retired) = match read_state_identities(&state_path) {
        Ok(v) => v,
        Err(lco_state::Error::Invalid(m)) if m.contains("needs") => {
            return fail(
                err,
                1,
                &format!(
                    "Start Foyer once to update its data file ({}: {m})",
                    state_path.display()
                ),
            );
        }
        // lco-state names an older file `NeedsOwner` since the data row (DA-3, same text); this arm was
        // added at the data merge (data verification 2)
        Err(e @ lco_state::Error::NeedsOwner { .. }) => {
            return fail(
                err,
                1,
                &format!(
                    "Start Foyer once to update its data file ({}: {e})",
                    state_path.display()
                ),
            );
        }
        Err(e) => return fail(err, 1, &format!("{}: {e}", state_path.display())),
    };
    let _ = writeln!(
        out,
        "state.db: {} ({} identities)",
        state_path.display(),
        ids.len()
    );
    if retired > 0 {
        let _ = writeln!(out, "retired identities left out: {retired}");
    }
    let _ = writeln!(out, "pga.db: {}", paths.pga_path.display());
    let _ = writeln!(out, "snapshot: {}", snapshot.display());
    let opts = RestoreOpts {
        category: category.map(str::to_string),
    };
    let plan = match restore_plan(snapshot, &paths.pga_path, &ids, &opts) {
        Ok(p) => p,
        Err(e) => return fail(err, 1, &e.to_string()),
    };
    print_plan(out, &plan);
    if !yes {
        let _ = writeln!(out, "dry run: nothing written (add --yes to restore)");
        return 0;
    }
    let backups = match &policy {
        WritePolicy::Fixture(fx) => fx.root.join("backups"),
        _ => env.console_dir.join("backups"),
    };
    if let WritePolicy::Off(why) = &policy {
        return fail(err, 1, &format!("not written: {why}"));
    }
    let writer = Writer::new(paths.clone(), backups, policy);
    report_restored(out, err, writer.restore(snapshot, &ids, &opts))
}

/// What `--yes` did, and the exit code of [`cats`]. `Writer::restore` returns `Err` only when nothing
/// was written; after the commit a failed check is `check_failed`, reported with what was written and
/// the snapshot (exit 3, Verification 2).
fn report_restored(
    out: &mut dyn Write,
    err: &mut dyn Write,
    result: lco_core::Result<CatsRestored>,
) -> i32 {
    let done = match result {
        Ok(d) => d,
        Err(e) => {
            let _ = writeln!(err, "lutris-console cats restore: nothing written: {e}");
            return 1;
        }
    };
    let Some(s) = &done.snapshot else {
        let _ = writeln!(out, "nothing missing: nothing written");
        return 0;
    };
    let _ = writeln!(out, "snapshot before the restore: {}", s.display());
    let _ = writeln!(
        out,
        "restored {} links in {} categories ({} created)",
        done.linked,
        done.plan
            .categories
            .iter()
            .filter(|c| !c.missing.is_empty())
            .count(),
        done.created.len()
    );
    match &done.check_failed {
        None => 0,
        Some(why) => {
            let _ = writeln!(
                err,
                "lutris-console cats restore: written, but the check after the write failed: {why}\n\
                 Run the same command without --yes to see what is missing now; the snapshot above \
                 holds pga.db as it was before this restore."
            );
            3
        }
    }
}

/// The plan, one block per category, then the skipped games and the count.
fn print_plan(out: &mut dyn Write, plan: &RestorePlan) {
    for c in &plan.categories {
        let at = match &c.current {
            Some((id, name)) if name == &c.name => format!("id {id}"),
            Some((id, name)) => format!("id {id}, now {name:?}"),
            None => "missing: created by name".to_string(),
        };
        let _ = writeln!(
            out,
            "category {:?} ({at}): {} missing, {} already there, {} skipped",
            c.name,
            c.missing.len(),
            c.present,
            c.skipped
        );
        for l in &c.missing {
            let _ = writeln!(
                out,
                "  + game {} {:?} (snapshot id {})",
                l.game_id, l.name, l.snapshot_game_id
            );
        }
    }
    if !plan.skipped.is_empty() {
        let _ = writeln!(out, "skipped games: {}", plan.skipped.len());
        for s in &plan.skipped {
            let _ = writeln!(
                out,
                "  - snapshot id {} {:?}: {}",
                s.snapshot_game_id, s.name, s.why
            );
        }
    }
    let _ = writeln!(out, "missing links: {}", plan.missing_links());
}

// ---------------------------------------------------------------------------------------------------
// --identity-probe (spec 4.9, 11)

const PROBE_USAGE: &str = "usage: lutris-console --identity-probe <pga.db> [--state-db FILE]";

/// `--identity-probe <pga.db> [--state-db FILE]`: the identity scan of the console on `pga.db` (read
/// only), applied to the scratch state.db of `--state-db` (a file under a `.lco-fixture` marker; without
/// it an in-memory one, where every game is a mint). Test mode only. Prints one line per game with its
/// key and what the scan did, then the identities it retired or missed. Writes nothing but that file.
/// Exit 0, 1 (the scan failed), 2 (usage, not test mode, a state.db outside a marker folder).
pub fn identity_probe(
    args: &[String],
    env: &CliEnv,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let fail = |err: &mut dyn Write, code: i32, msg: &str| {
        let _ = writeln!(err, "lutris-console --identity-probe: {msg}");
        code
    };
    if !env.test_mode {
        return fail(
            err,
            2,
            "for test runs only (LCO_TEST_MODE=1 or --test-mode)",
        );
    }
    let pga = match flag_value(args, "--identity-probe") {
        Ok(Some(p)) => PathBuf::from(p),
        _ => return fail(err, 2, PROBE_USAGE),
    };
    if !pga.is_file() {
        return fail(err, 2, &format!("{}: no such file", pga.display()));
    }
    let state = match flag_value(args, "--state-db") {
        Ok(v) => v.map(PathBuf::from),
        Err(e) => return fail(err, 2, &format!("{e}\n{PROBE_USAGE}")),
    };
    let db = match &state {
        Some(file) => {
            let dir = file
                .parent()
                .filter(|d| !d.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            if policy::find_marker_with(dir, env.passwd_home.as_deref()).is_none() {
                return fail(
                    err,
                    2,
                    &format!(
                        "--state-db {}: its folder has no {} marker",
                        file.display(),
                        policy::MARKER
                    ),
                );
            }
            // a scratch file of the test: made on the first run, at the current version, never migrated
            lco_state::StateDb::open_no_migrate(file, false)
        }
        None => lco_state::StateDb::open_memory(),
    };
    let db = match db {
        Ok(db) => db,
        Err(e) => return fail(err, 1, &format!("state.db: {e}")),
    };
    let before = match lco_state::identity::identities(&db.conn, LUTRIS) {
        Ok(v) => v,
        Err(e) => return fail(err, 1, &format!("state.db: {e}")),
    };
    let mut paths = LutrisPaths::for_data_dir(pga.parent().unwrap_or(Path::new("/")));
    paths.pga_path = pga.clone();
    let lib = match lco_core::library::Library::load(&paths) {
        Ok(l) => l,
        Err(e) => return fail(err, 1, &format!("{}: {e}", pga.display())),
    };
    let root = std::fs::canonicalize(&pga)
        .unwrap_or_else(|_| pga.clone())
        .to_string_lossy()
        .into_owned();
    let Some(scan) =
        crate::identity::Identity::scan_state(lib.games(), lib.uninstalled(), &root, &db, env.now)
    else {
        return fail(
            err,
            1,
            "the scan was refused (another library root, or a failed scan)",
        );
    };
    let after = match lco_state::identity::identities(&db.conn, LUTRIS) {
        Ok(v) => v,
        Err(e) => return fail(err, 1, &format!("state.db: {e}")),
    };
    let stale: std::collections::HashSet<String> = lco_state::identity::stale_category_ids(&db)
        .unwrap_or_default()
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    let _ = writeln!(
        out,
        "state.db: {} ({} identities before)",
        state
            .as_ref()
            .map_or_else(|| ":memory:".to_string(), |p| p.display().to_string()),
        before.len()
    );
    let mut rows: Vec<(&lco_core::library::Game, bool)> = lib
        .games()
        .iter()
        .map(|g| (g, true))
        .chain(lib.uninstalled().iter().map(|g| (g, false)))
        .collect();
    rows.sort_by_key(|(g, _)| g.id);
    for (g, installed) in rows {
        let Some(now) = after
            .iter()
            .find(|i| i.state == IdState::Active && i.source_id == g.id.to_string())
        else {
            let _ = writeln!(out, "game {} - unbound {:?}", g.id, g.name);
            continue;
        };
        let op = match before.iter().find(|i| i.game_key == now.game_key) {
            None => "minted",
            Some(b) if b.state != IdState::Active => "revived",
            Some(b) if b.source_id != now.source_id => "rebound",
            Some(_) => "kept",
        };
        let _ = writeln!(
            out,
            "game {} {} {op} cats_stale={} installed={} {:?}",
            g.id,
            now.game_key,
            u8::from(stale.contains(&now.game_key)),
            u8::from(installed),
            g.name
        );
    }
    for b in before.iter().filter(|b| b.state == IdState::Active) {
        if let Some(a) = after.iter().find(|a| a.game_key == b.game_key)
            && a.state != IdState::Active
        {
            let what = if a.state == IdState::Retired {
                "retired"
            } else {
                "missing"
            };
            let _ = writeln!(out, "{what} {} (was game {})", b.game_key, b.source_id);
        }
    }
    let _ = writeln!(
        out,
        "stale category ids: {} (blocked {})",
        scan.stale_categories.len(),
        scan.stale_blocked.len()
    );
    0
}
#[cfg(test)]
#[path = "cli_cats_tests.rs"]
mod tests;
