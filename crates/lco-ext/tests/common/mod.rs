#![allow(dead_code)]
//! Shared helpers: a host under a temp folder with fast timings, and a builder that installs
//! the fake extension (extensions/tests/fake/main.py) with a manifest of the test's choosing.

use lco_ext::host::{ExtHost, HostConfig, Policy};
use lco_ext::paths::HostPaths;
use lco_ext::registry::GameRef;
use lco_ext::secrets::MemorySecrets;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct Env {
    pub tmp: tempfile::TempDir,
    pub host: ExtHost,
    pub paths: HostPaths,
    pub secrets: Arc<MemorySecrets>,
}

pub fn fast_policy() -> Policy {
    Policy {
        backoff: [
            Duration::from_millis(150),
            Duration::from_millis(250),
            Duration::from_millis(350),
            Duration::from_millis(450),
        ],
        window: Duration::from_secs(600),
        max_failures: 5,
        idle_tick: Duration::from_millis(50),
        kill_grace: Duration::from_millis(300),
        shutdown_wait: Duration::from_millis(600),
        rate_wait: Duration::from_millis(300),
        dwell: Duration::from_millis(50),
        watch: None,
        prompt_timeout: Duration::from_millis(400),
        long_idle: Duration::from_millis(500),
        starting_budget: Duration::from_millis(800),
        cancel_grace: Duration::from_millis(600),
        stable_up: Duration::from_secs(30),
        stable_min_up: Duration::from_millis(300),
    }
}

pub fn scratch() -> PathBuf {
    let p = std::env::var_os("TMPDIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&p).unwrap();
    p
}

pub fn env() -> Env {
    env_with(|_| {})
}

pub fn env_with(f: impl FnOnce(&mut HostConfig)) -> Env {
    let tmp = tempfile::Builder::new()
        .prefix("lco-ext-test-")
        .tempdir_in(scratch())
        .unwrap();
    let paths = HostPaths::under(tmp.path());
    let mut cfg = HostConfig::new(paths.clone());
    cfg.policy = fast_policy();
    cfg.net_override.clear();
    let secrets = Arc::new(MemorySecrets::default());
    cfg.secrets_primary = secrets.clone();
    cfg.scheduler_workers = 2;
    f(&mut cfg);
    let host = ExtHost::new(cfg).expect("host starts");
    Env {
        tmp,
        host,
        paths,
        secrets,
    }
}

/// Make a file look `secs` seconds old (housekeeping leaves young unreferenced files alone).
pub fn age_file(p: &Path, secs: u64) {
    let f = std::fs::OpenOptions::new().write(true).open(p).unwrap();
    f.set_modified(std::time::SystemTime::now() - Duration::from_secs(secs))
        .unwrap();
}

pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

pub fn fake_main() -> PathBuf {
    repo_root().join("extensions/tests/fake/main.py")
}

/// Builds and installs a fake extension folder.
pub struct Fake {
    pub id: String,
    kinds: Vec<&'static str>,
    env: Vec<(String, String)>,
    run_extra: String,
    tail: String,
    top: String,
    api: String,
    no_run: bool,
    idle: u64,
}

pub fn fake(id: &str) -> Fake {
    Fake {
        id: id.into(),
        kinds: vec!["metadata"],
        env: vec![],
        run_extra: String::new(),
        tail: String::new(),
        top: String::new(),
        api: "1".into(),
        no_run: false,
        idle: 120,
    }
}

impl Fake {
    /// `idle_exit_s` of the [run] table (default 120)
    pub fn idle(mut self, s: u64) -> Self {
        self.idle = s;
        self
    }
    pub fn kinds(mut self, k: &[&'static str]) -> Self {
        self.kinds = k.to_vec();
        self
    }
    pub fn env(mut self, k: &str, v: &str) -> Self {
        self.env.push((k.into(), v.into()));
        self
    }
    pub fn flags(self, v: &str) -> Self {
        self.env("FAKE", v)
    }
    /// extra keys inside [run]
    pub fn run(mut self, s: &str) -> Self {
        self.run_extra.push_str(s);
        self.run_extra.push('\n');
        self
    }
    /// everything after [run]: permissions, settings, metadata, limits...
    pub fn tail(mut self, s: &str) -> Self {
        self.tail.push_str(s);
        self.tail.push('\n');
        self
    }
    /// top-level keys (before [run])
    pub fn top(mut self, s: &str) -> Self {
        self.top.push_str(s);
        self.top.push('\n');
        self
    }
    pub fn api(mut self, a: &str) -> Self {
        self.api = a.into();
        self
    }
    pub fn manifest(&self) -> String {
        let kinds = self
            .kinds
            .iter()
            .map(|k| format!("\"{k}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let mut s = format!(
            "id = \"{}\"\nname = \"Fake {}\"\nversion = \"1.0.0\"\napi = \"{}\"\nkinds = [{}]\n",
            self.id, self.id, self.api, kinds
        );
        s.push_str(&self.top);
        if !self.no_run {
            s.push_str(&format!(
                "[run]\ncommand = [\"python3\", \"main.py\"]\nidle_exit_s = {}\n",
                self.idle
            ));
            s.push_str(&self.run_extra);
            s.push_str("[run.env]\nPYTHONDONTWRITEBYTECODE = \"1\"\n");
            for (k, v) in &self.env {
                s.push_str(&format!("{k} = {v:?}\n"));
            }
        }
        s.push_str(&self.tail);
        if self.kinds.contains(&"metadata") && !self.tail.contains("[metadata]") {
            s.push_str(&format!("[metadata]\nfields = [\"x.{}.note\"]\n", self.id));
            if !self.tail.contains("[[field]]") {
                s.push_str("[[field]]\nid = \"note\"\nlabel = \"Note\"\nkind = \"text\"\n");
            }
        }
        s
    }
    /// Write the folder under `parent` (and return it).
    pub fn write_into(&self, parent: &Path) -> PathBuf {
        let d = parent.join(&self.id);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("extension.toml"), self.manifest()).unwrap();
        std::fs::copy(fake_main(), d.join("main.py")).unwrap();
        d
    }
    /// Install into the user folder and rescan.
    pub fn install(&self, e: &Env) -> PathBuf {
        let d = self.write_into(&e.paths.user);
        e.host.rescan();
        d
    }
    /// Install, give consent, enable.
    pub fn activate(&self, e: &Env) -> PathBuf {
        let d = self.install(e);
        e.host.grant_consent(&self.id).expect("consent");
        e.host.enable(&self.id).expect("enable");
        d
    }
}

pub fn game(name: &str) -> GameRef {
    GameRef {
        key: format!("g1-{:0>16}", name.len()),
        name: name.into(),
        slug: name.to_lowercase(),
        installed: true,
        ..Default::default()
    }
}

pub fn game_key(name: &str, key: &str) -> GameRef {
    GameRef {
        key: key.into(),
        ..game(name)
    }
}

pub fn wait_until(timeout: Duration, mut f: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + timeout;
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    f()
}

pub fn data_dir(e: &Env, id: &str) -> PathBuf {
    e.paths.ext_data_dir(id)
}

pub fn read_data(e: &Env, id: &str, name: &str) -> String {
    std::fs::read_to_string(data_dir(e, id).join(name)).unwrap_or_default()
}

pub fn write_data(e: &Env, id: &str, name: &str, text: &str) {
    std::fs::create_dir_all(data_dir(e, id)).unwrap();
    std::fs::write(data_dir(e, id).join(name), text).unwrap();
}

pub fn pid_alive(pid: i32) -> bool {
    // a zombie still has /proc/<pid>; treat state Z as dead
    match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(s) => s
            .rsplit(')')
            .next()
            .map(|r| !r.trim_start().starts_with('Z'))
            .unwrap_or(false),
        Err(_) => false,
    }
}

pub fn call_meta(e: &Env, id: &str, name: &str) -> Result<serde_json::Value, lco_ext::CallError> {
    e.host.call(
        id,
        "metadata.get",
        serde_json::json!({"game": {"key": "g1-0000000000000001", "name": name}}),
        None,
        None,
    )
}

pub mod mock;

/// Ask the fake to make a host call for us and return `{"result":..}` or `{"error":..}`.
pub fn host_call(e: &Env, id: &str, method: &str, params: serde_json::Value) -> serde_json::Value {
    let v = e
        .host
        .call(id, "metadata.get", serde_json::json!({"game": {"key": "g1-0000000000000001", "name": "__call__"}, "cmd": {"method": method, "params": params}}), None, None)
        .expect("the call itself works");
    v["raw"].clone()
}

pub fn err_code(raw: &serde_json::Value) -> i64 {
    raw["error"]["code"].as_i64().unwrap_or(0)
}

/// A missing sandbox or toolchain: skip (say so) unless `LCO_REQUIRE_SANDBOX=1`, which `make check` sets;
/// then the test fails, so the gate cannot go green with the sandbox untested (r2b-tests-1-5).
pub fn skip_or_fail(what: &str) -> bool {
    if std::env::var("LCO_REQUIRE_SANDBOX").as_deref() == Ok("1") {
        panic!("LCO_REQUIRE_SANDBOX=1 but {what}");
    }
    eprintln!("SKIPPED: {what}");
    true
}

// ---- helpers shared by several test files -------------------------------------------

/// A state.db at version 3 (built by the SQL files, so it does not depend on the runner).
pub fn old_state_db(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let c = rusqlite::Connection::open(path).unwrap();
    for f in [
        "0001_init.sql",
        "0002_organizing.sql",
        "0003_extensions.sql",
    ] {
        let sql = std::fs::read_to_string(repo_root().join("docs/state-db").join(f)).unwrap();
        c.execute_batch(&sql).unwrap();
    }
}

pub fn version_of(path: &Path) -> i64 {
    let c = rusqlite::Connection::open(path).unwrap();
    lco_state::db::schema_version(&c).unwrap()
}

pub fn zip_with(path: &Path, entries: &[(&str, &[u8])]) {
    let f = std::fs::File::create(path).unwrap();
    let mut z = zip::ZipWriter::new(f);
    for (name, data) in entries {
        z.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(data).unwrap();
    }
    z.finish().unwrap();
}

/// A minimal valid manifest of an actions extension (`t.pkg`), for the package tests.
pub const MANIFEST: &str = "id = \"t.pkg\"\nname = \"Pkg\"\nversion = \"1.0.0\"\napi = \"1\"\nkinds = [\"actions\"]\n[[action]]\nid = \"a\"\nlabel = \"A\"\nopen_url = \"https://x.example/\"\n";

/// The `lco-ext` binary with its scratch folder under [`scratch`].
pub fn bin() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_lco-ext"));
    c.env("TMPDIR", scratch());
    c
}

pub fn run(c: &mut Command) -> (i32, String, String) {
    let o = c.output().unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}
