//! `lco-ext`: check, run, pack, install, remove, list, enable, disable (protocol.md section 15).
//!
//! Global flag `--root <dir>` puts every folder (extensions, data, cache, config, state) under
//! one directory instead of the user's real ones; use it for tests and experiments.

use lco_ext::broker::{Transport, WireReq, WireResp};
use lco_ext::consent;
use lco_ext::discover;
use lco_ext::host::{ExtHost, ExtStatus, HostConfig, Policy};
use lco_ext::manifest::{self, Severity};
use lco_ext::paths::HostPaths;
use lco_ext::secrets::MemorySecrets;
use serde_json::{Value, json};
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

const USAGE: &str = "lco-ext: tools for Foyer extensions

usage: lco-ext [--root DIR] <command> [args]

  check <dir> [--json]          validate extension.toml and print every problem with its field
  run <dir> --call METHOD [--params JSON] [--fixture FILE] [--setting K=V]... [--secret K=V]... [--secret-env K=VAR]... [--yes]
                                start the extension like the app does, run the handshake, make
                                one call and print the result and what it logged. HTTP answers
                                come from the fixture file ({\"https://host/path\": {\"status\":200,\"body\":\"...\"}});
                                nothing touches the network. The program runs as you, in the bubblewrap
                                sandbox when bwrap works (LCO_EXT_SANDBOX=off: plain), and host.exec runs real programs: it asks first (--yes skips)
                                Secrets: --secret-env K=VAR reads the value from the environment variable VAR; --secret K=-
                                reads one line from stdin. --secret K=VALUE puts the value on the command line, where ps and the
                                shell history show it: use it for throwaway test values only.
  pack <dir> [-o FILE]          make FILE.lcox (a zip with extension.toml at the top)
  install <dir|file.lcox> [--yes]   unpack, validate, show the consent screen, install and enable
  remove <id> [--purge]         remove an installed extension (--purge also deletes its data)
  list [--json]                 installed and shipped extensions with their state
  enable <id> [--yes]           ask for consent when needed, then turn the extension on
  disable <id>                  turn it off
";

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut root: Option<PathBuf> = None;
    if let Some(i) = args.iter().position(|a| a == "--root") {
        if i + 1 >= args.len() {
            eprintln!("--root needs a folder");
            return ExitCode::from(2);
        }
        root = Some(PathBuf::from(args.remove(i + 1)));
        args.remove(i);
    }
    let Some(cmd) = args.first().cloned() else {
        print!("{USAGE}");
        return ExitCode::from(2);
    };
    let rest = &args[1..];
    let paths = match &root {
        Some(r) => HostPaths::under(r),
        None => HostPaths::from_env(),
    };
    let r = match cmd.as_str() {
        "check" => cmd_check(rest),
        "run" => cmd_run(rest),
        "pack" => cmd_pack(rest),
        "install" => cmd_install(rest, paths),
        "remove" => cmd_remove(rest, paths, root.is_none()),
        "list" => cmd_list(rest, paths),
        "enable" => cmd_enable(rest, paths),
        "disable" => cmd_disable(rest, paths),
        "-h" | "--help" | "help" => {
            print!("{USAGE}");
            Ok(0)
        }
        other => {
            eprintln!("unknown command {other}\n\n{USAGE}");
            Ok(2)
        }
    };
    match r {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("lco-ext: {e}");
            ExitCode::from(1)
        }
    }
}

fn flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

fn opt(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn opts(args: &[String], name: &str) -> Vec<String> {
    args.iter()
        .enumerate()
        .filter(|(_, a)| *a == name)
        .filter_map(|(i, _)| args.get(i + 1).cloned())
        .collect()
}

/// The secrets of `run`: `--secret K=V` (on the command line), `--secret K=-` (one line from stdin) and
/// `--secret-env K=VAR` (the environment variable VAR).
fn secret_args(
    args: &[String],
    env: &dyn Fn(&str) -> Option<String>,
    stdin: &mut dyn std::io::BufRead,
) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for kv in opts(args, "--secret") {
        let (k, v) = kv.split_once('=').ok_or("--secret needs K=V")?;
        let v = if v == "-" {
            let mut line = String::new();
            stdin.read_line(&mut line).map_err(|e| e.to_string())?;
            line.trim_end_matches(['\n', '\r']).to_string()
        } else {
            v.to_string()
        };
        out.push((k.to_string(), v));
    }
    for kv in opts(args, "--secret-env") {
        let (k, var) = kv.split_once('=').ok_or("--secret-env needs K=VAR")?;
        let v = env(var).ok_or_else(|| format!("--secret-env: {var} is not set"))?;
        out.push((k.to_string(), v));
    }
    Ok(out)
}

fn positional(args: &[String]) -> Option<String> {
    let takes_value = [
        "--call",
        "--params",
        "--fixture",
        "--setting",
        "--secret",
        "--secret-env",
        "-o",
    ];
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
            continue;
        }
        if takes_value.contains(&a.as_str()) {
            skip = true;
            continue;
        }
        if !a.starts_with('-') {
            return Some(a.clone());
        }
    }
    None
}

fn cmd_check(args: &[String]) -> Result<u8, String> {
    let dir = PathBuf::from(positional(args).ok_or("check needs a folder")?);
    let rep = manifest::check_dir(&dir);
    if flag(args, "--json") {
        println!(
            "{}",
            json!({"ok": rep.ok(), "incompatible": rep.incompatible, "diagnostics": rep.diags, "id": rep.manifest.as_ref().map(|m| &m.id)})
        );
    } else {
        for d in &rep.diags {
            println!("{d}");
        }
        if let Some(i) = &rep.incompatible {
            println!("error: incompatible: {i}");
        }
        match (&rep.manifest, rep.ok()) {
            (Some(m), true) => println!("ok: {} {} ({})", m.id, m.version, m.kinds.join(", ")),
            _ => println!(
                "{} problem(s); the extension would be listed as invalid and left disabled",
                rep.errors().count()
            ),
        }
    }
    Ok(if rep.ok() { 0 } else { 1 })
}

/// HTTP answers from a fixture file; anything else is an error. The `run` command never touches the network.
struct FixtureTransport(serde_json::Map<String, Value>);

impl Transport for FixtureTransport {
    fn send(&self, r: &WireReq) -> Result<WireResp, String> {
        let url = r.url.as_str();
        let bare = url.split('?').next().unwrap_or(url);
        let hit = self
            .0
            .get(url)
            .or_else(|| self.0.get(bare))
            .ok_or_else(|| format!("no fixture for {url} (lco-ext run never uses the network)"))?;
        Ok(WireResp {
            status: hit.get("status").and_then(|s| s.as_u64()).unwrap_or(200) as u16,
            headers: hit
                .get("headers")
                .and_then(|h| h.as_object())
                .map(|h| {
                    h.iter()
                        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                        .collect()
                })
                .unwrap_or_default(),
            body: hit
                .get("body")
                .and_then(|b| b.as_str())
                .unwrap_or("")
                .as_bytes()
                .to_vec(),
        })
    }
}

fn scratch_root() -> Result<PathBuf, String> {
    let base = std::env::var_os("TMPDIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let p = base.join(format!("lco-ext-run-{}", std::process::id()));
    std::fs::create_dir_all(&p).map_err(|e| e.to_string())?;
    Ok(p)
}

fn cmd_run(args: &[String]) -> Result<u8, String> {
    let dir = PathBuf::from(positional(args).ok_or("run needs an extension folder")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let rep = manifest::check_dir(&dir);
    for d in rep.diags.iter().filter(|d| d.severity != Severity::Info) {
        eprintln!("{d}");
    }
    let m = rep
        .manifest
        .clone()
        .filter(|_| rep.ok())
        .ok_or("the manifest has errors; fix them first (lco-ext check)")?;
    let method = opt(args, "--call").ok_or("run needs --call METHOD")?;
    let params: Value = match opt(args, "--params") {
        Some(p) => serde_json::from_str(&p).map_err(|e| format!("--params is not JSON: {e}"))?,
        None => json!({}),
    };
    let fixture: serde_json::Map<String, Value> = match opt(args, "--fixture") {
        Some(f) => serde_json::from_str::<Value>(
            &std::fs::read_to_string(&f).map_err(|e| format!("{f}: {e}"))?,
        )
        .map_err(|e| format!("{f} is not JSON: {e}"))?
        .as_object()
        .cloned()
        .ok_or("the fixture must be a JSON object")?,
        None => Default::default(),
    };
    let root = scratch_root()?;
    let result = (|| -> Result<u8, String> {
        // the folder is shown to the host under its id, in a private extras folder
        let extras = root.join("extras");
        std::fs::create_dir_all(&extras).map_err(|e| e.to_string())?;
        std::os::unix::fs::symlink(&dir, extras.join(&m.id)).map_err(|e| e.to_string())?;
        let mut paths = HostPaths::under(&root);
        paths.bundled = vec![];
        paths.extra = vec![extras];
        let secrets = Arc::new(MemorySecrets::default());
        let mut cfg = host_config(paths);
        cfg.transport = Some(Arc::new(FixtureTransport(fixture)));
        cfg.secrets_primary = secrets.clone();
        cfg.policy = Policy::default();
        cfg.scheduler_workers = 1;
        let boxed = cfg.sandbox && lco_ext::supervisor::sandbox_available();
        for line in consent::lines_for(&m, boxed) {
            eprintln!(
                "permission ({:?}): {}",
                line.risk,
                consent::clean_display(&line.text)
            );
        }
        eprintln!(
            "note: run starts the extension on this machine as you, {}, with the permissions above granted for this run only. host.exec runs real programs, outside any sandbox; only the network is answered from --fixture.",
            if boxed {
                "in the bubblewrap sandbox (set LCO_EXT_SANDBOX=off to run it plain)"
            } else {
                "not in a sandbox"
            }
        );
        if !ask("Run it?", flag(args, "--yes")) {
            return Err(
                "not confirmed; nothing was started (pass --yes to run without asking)".into(),
            );
        }
        let host = ExtHost::new(cfg)?;
        host.grant_consent(&m.id)?;
        // settings first, so `required` ones are satisfied
        for kv in opts(args, "--setting") {
            let (k, v) = kv.split_once('=').ok_or("--setting needs K=V")?;
            let val = serde_json::from_str(v).unwrap_or(Value::String(v.to_string()));
            host.set_setting(&m.id, k, val)?;
        }
        let stdin = std::io::stdin();
        for (k, v) in secret_args(args, &|n| std::env::var(n).ok(), &mut stdin.lock())? {
            host.set_setting(&m.id, &k, Value::String(v))?;
        }
        host.enable(&m.id)?;
        let started = std::time::Instant::now();
        let res = host.call(&m.id, &method, params, None, None);
        let info = host.info(&m.id);
        let out = match &res {
            Ok(v) => json!({"result": v, "ms": started.elapsed().as_millis() as u64}),
            Err(e) => {
                json!({"error": {"message": e.to_string(), "rpc": e.to_rpc().0}, "ms": started.elapsed().as_millis() as u64})
            }
        };
        println!("{}", serde_json::to_string_pretty(&out).unwrap());
        if let Some(i) = &info {
            if !i.capabilities.is_empty() {
                eprintln!("capabilities: {}", i.capabilities.join(", "));
            }
            for w in &i.warnings {
                eprintln!("warning: {w}");
            }
            for l in &i.log_tail {
                eprintln!("log: {l}");
            }
        }
        for ev in host
            .drain_events()
            .into_iter()
            .filter(|e| !matches!(e, lco_ext::HostEvent::ExtensionsChanged))
        {
            eprintln!(
                "host event: {}",
                serde_json::to_string(&ev).unwrap_or_default()
            );
        }
        host.shutdown();
        Ok(if res.is_ok() { 0 } else { 1 })
    })();
    let _ = std::fs::remove_dir_all(&root);
    result
}

fn cmd_pack(args: &[String]) -> Result<u8, String> {
    let dir = PathBuf::from(positional(args).ok_or("pack needs a folder")?);
    let rep = manifest::check_dir(&dir);
    if !rep.ok() {
        for d in rep.errors() {
            eprintln!("{d}");
        }
        return Err("the manifest has errors; nothing was packed".into());
    }
    let m = rep.manifest.unwrap();
    let out = opt(args, "-o")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("{}-{}.lcox", m.id, m.version)));
    let (n, skipped) = discover::pack_report(&dir, &out).map_err(|e| e.to_string())?;
    for s in &skipped {
        eprintln!("left out: {s}");
    }
    println!("{}: {} files", out.display(), n);
    Ok(0)
}

fn host_for(paths: HostPaths) -> Result<ExtHost, String> {
    let mut cfg = host_config(paths);
    cfg.scheduler_workers = 1;
    ExtHost::new(cfg)
}

fn ask(question: &str, yes: bool) -> bool {
    if yes {
        return true;
    }
    if !std::io::stdin().is_terminal() {
        eprintln!("{question} (not a terminal: pass --yes to agree)");
        return false;
    }
    eprint!("{question} [y/N] ");
    let _ = std::io::stderr().flush();
    let mut s = String::new();
    std::io::stdin().read_line(&mut s).is_ok()
        && matches!(s.trim().to_lowercase().as_str(), "y" | "yes")
}

fn print_consent(name: &str, screen: &consent::ConsentScreen) {
    let name = &consent::clean_display(name);
    println!(
        "{name} {} by {}",
        screen.version,
        if screen.author.is_empty() {
            "unknown author"
        } else {
            &screen.author
        }
    );
    if !screen.summary.is_empty() {
        println!("  {}", consent::clean_display(&screen.summary));
    }
    for l in &screen.lines {
        println!("  [{:?}] {}", l.risk, consent::clean_display(&l.text));
    }
    println!("  {}", screen.honesty);
}

fn cmd_install(args: &[String], paths: HostPaths) -> Result<u8, String> {
    let src = PathBuf::from(positional(args).ok_or("install needs a folder or a .lcox file")?);
    let host = host_for(paths)?;
    let staged = host.stage_install(&src)?;
    for d in &staged.report.diags {
        println!("{d}");
    }
    if !staged.report.ok() {
        return Err(staged
            .report
            .incompatible
            .clone()
            .unwrap_or_else(|| "the manifest has errors; nothing was installed".into()));
    }
    let m = staged.report.manifest.clone().unwrap();
    print_consent(&m.name, &host.consent_screen_for(&m));
    if !ask("Allow this extension and install it?", flag(args, "--yes")) {
        println!("cancelled; nothing was installed");
        return Ok(1);
    }
    let id = host.finish_install(staged)?;
    host.grant_consent(&id)?;
    host.enable(&id)?;
    println!("installed and enabled: {id}");
    Ok(0)
}

fn cmd_remove(args: &[String], paths: HostPaths, real_home: bool) -> Result<u8, String> {
    let id = positional(args).ok_or("remove needs an extension id")?;
    let mut cfg = host_config(paths);
    cfg.scheduler_workers = 1;
    if real_home {
        // the keys the console saved are in the user's keyring: reach it so they are deleted too
        cfg.secrets_primary = lco_ext::secret_service::SecretServiceStore::session();
    }
    let host = ExtHost::new(cfg)?;
    host.remove(&id, flag(args, "--purge"))?;
    println!("removed {id}");
    // what the host had to say (keys it could not delete): the console shows these as toasts
    for ev in host.drain_events() {
        if let lco_ext::HostEvent::Toast { text, .. } = ev {
            eprintln!("warning: {text}");
        }
    }
    Ok(0)
}

fn cmd_list(args: &[String], paths: HostPaths) -> Result<u8, String> {
    // list only reads: state.db is opened read-only
    let mut cfg = host_config(paths);
    cfg.scheduler_workers = 1;
    cfg.state_read_only = true;
    let host = ExtHost::new(cfg)?;
    let list = host.list();
    if flag(args, "--json") {
        println!("{}", serde_json::to_string_pretty(&list).unwrap());
        return Ok(0);
    }
    if list.is_empty() {
        println!("no extensions found");
    }
    for i in list {
        let st = match i.status {
            ExtStatus::Ready => "ready",
            ExtStatus::NeedsConsent => "needs consent",
            ExtStatus::NeedsSetup => "needs setup",
            ExtStatus::Disabled => "off",
            ExtStatus::Crashed => "crashed (off)",
            ExtStatus::Incompatible => "incompatible",
            ExtStatus::Invalid => "invalid",
        };
        println!("{:<34} {:<8} {:<14} {}", i.id, i.version, st, i.origin);
        for d in i
            .diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
        {
            println!("    {d}");
        }
    }
    Ok(0)
}

fn cmd_enable(args: &[String], paths: HostPaths) -> Result<u8, String> {
    let id = positional(args).ok_or("enable needs an extension id")?;
    let host = host_for(paths)?;
    if host.enable(&id).is_ok() {
        println!("enabled {id}");
        return Ok(0);
    }
    let screen = host.consent_prompt(&id).ok_or("unknown extension")?;
    print_consent(&screen.name, &screen);
    if !ask("Allow this extension?", flag(args, "--yes")) {
        println!("cancelled");
        return Ok(1);
    }
    host.grant_consent(&id)?;
    host.enable(&id)?;
    println!("enabled {id}");
    Ok(0)
}

fn cmd_disable(args: &[String], paths: HostPaths) -> Result<u8, String> {
    let id = positional(args).ok_or("disable needs an extension id")?;
    let host = host_for(paths)?;
    host.disable(&id)?;
    println!("disabled {id}");
    Ok(0)
}

/// The host settings the CLI uses: known folders found as the console finds them. A command never
/// migrates, recovers or creates over an older state.db: only the console, which holds the app
/// lock, owns its schema (spec 4.6); an older file gets "Start Foyer once to update its
/// data file" and exit 1, the file untouched.
fn host_config(paths: HostPaths) -> HostConfig {
    let mut cfg = HostConfig::new(paths);
    cfg.schema_owner = false;
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let lutris = std::env::var_os("LCO_LUTRIS_DATA_DIR")
        .map(std::path::PathBuf::from)
        .or_else(lco_base::parts::own_lutris)
        .or_else(|| {
            std::env::var_os("XDG_DATA_HOME")
                .map(std::path::PathBuf::from)
                .or_else(|| home.as_ref().map(|h| h.join(".local/share")))
                .map(|d| d.join("lutris"))
        });
    cfg.known_paths = lco_ext::paths::discover_known_paths(home.as_deref(), lutris.as_deref());
    cfg
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_secret_can_come_from_the_environment_or_stdin_not_only_the_command_line() {
        let env = |n: &str| (n == "MY_KEY").then(|| "from-env".to_string());
        let mut stdin = std::io::Cursor::new(b"from-stdin\nrest".to_vec());
        let got = secret_args(
            &a(&[
                "--secret",
                "a=-",
                "--secret",
                "b=plain",
                "--secret-env",
                "c=MY_KEY",
            ]),
            &env,
            &mut stdin,
        )
        .unwrap();
        assert_eq!(
            got,
            vec![
                ("a".into(), "from-stdin".into()),
                ("b".into(), "plain".into()),
                ("c".into(), "from-env".into())
            ]
        );
        let none = |_: &str| None;
        let mut empty = std::io::Cursor::new(Vec::new());
        assert!(secret_args(&a(&["--secret-env", "c=NOPE"]), &none, &mut empty).is_err());
        assert_eq!(
            positional(&a(&["--secret-env", "c=V", "dir"])),
            Some("dir".into())
        );
    }
}
