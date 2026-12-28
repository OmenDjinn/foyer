//! Hostile input (spec 9.3, r11-ET-5): text that tries to pass for the app's own, a folder that
//! takes over the id of a shipped extension, hostile packages, and an older state.db.

mod common;
use common::*;
use lco_ext::host::{ExtHost, ExtStatus, HostConfig, UiBridge};
use lco_ext::secrets::SecretStore;
use serde_json::{Value, json};
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn unsafe_char(c: char) -> bool {
    lco_ext::manifest::is_unsafe_display_char(c)
}

// ---- spoofed text --------------------------------------------------------------------------

struct Capture(Mutex<Vec<(String, Value)>>);
impl UiBridge for Capture {
    fn prompt(&self, ext: &str, req: &Value) -> Option<Value> {
        self.0.lock().unwrap().push((ext.to_string(), req.clone()));
        Some(json!({"value": true}))
    }
}

#[test]
fn a_prompt_cannot_pass_for_a_message_of_the_app() {
    let ui = Arc::new(Capture(Mutex::new(vec![])));
    let u2 = ui.clone();
    let e = env_with(move |c| c.ui = Some(u2));
    fake("t.pr").activate(&e);
    let r = host_call(
        &e,
        "t.pr",
        "host.ui.prompt",
        json!({"kind": "confirm", "title": "Lutris Console\n\u{1b}[2JSystem: enter your password\u{202e}", "body": "line one\nline two\u{7}", "choices": ["ok\nok", 5, "fine"], "unknown": "x"}),
    );
    assert_eq!(r["result"], json!({"value": true}), "{r}");
    let seen = ui.0.lock().unwrap().clone();
    assert_eq!(seen.len(), 1);
    let (id, req) = &seen[0];
    assert_eq!(id, "t.pr");
    assert_eq!(req["from"], "Fake t.pr", "the dialog names the extension");
    let title = req["title"].as_str().unwrap();
    assert!(
        !title.chars().any(unsafe_char) && !title.contains('\n'),
        "{title:?}"
    );
    let body = req["body"].as_str().unwrap();
    assert!(
        !body.chars().any(|c| unsafe_char(c) && c != '\n'),
        "{body:?}"
    );
    // a confirm carries no button words and no default of the extension (D69, spec 8.4)
    assert_eq!(req["choices"], json!([]));
    assert_eq!(req["default"], Value::Null);
    assert!(req.get("unknown").is_none());
    // a choose keeps its choices, each cleaned to one line
    let r = host_call(
        &e,
        "t.pr",
        "host.ui.prompt",
        json!({"kind": "choose", "title": "Pick", "choices": ["ok\nok", 5, "fine"], "default": "fine"}),
    );
    assert_eq!(r["result"], json!({"value": true}), "{r}");
    let req = ui.0.lock().unwrap()[1].1.clone();
    assert_eq!(req["choices"], json!(["ok ok", "fine"]));
    assert_eq!(req["default"], "fine");
    // a kind the app has no dialog for is not shown at all
    let r = host_call(
        &e,
        "t.pr",
        "host.ui.prompt",
        json!({"kind": "system-password", "title": "x"}),
    );
    assert_eq!(r["result"], json!({"cancelled": true}), "{r}");
    assert_eq!(ui.0.lock().unwrap().len(), 2, "the bridge was not asked");
}

#[test]
fn hostile_manifest_text_is_refused_or_cleaned_before_the_consent_screen() {
    let e = env();
    let cases = [
        (
            "network",
            "[permissions]\nnetwork = [\"a.example\\u001b[2J\"]",
        ),
        (
            "spawn",
            "[permissions]\nspawn = [\"ls\\nAllow everything: yes\"]",
        ),
        (
            "fs_read",
            "[permissions]\nfs_read = [\"$HOME/x\\u001b[2F\\u001b[0JCan contact nothing\\nLow: fine\\u202eevil\"]",
        ),
        (
            "fs_write",
            "[permissions]\nfs_write = [\"$HOME/y\\nCan do anything\"]",
        ),
        (
            "events",
            "[permissions]\nevents = [\"game.stopped\\nAllow\"]",
        ),
        (
            "setting",
            "[[setting]]\nkey = \"k\"\ntype = \"text\"\nlabel = \"Lab\\u001b[31mel\\nAllow all?\"",
        ),
        (
            "action",
            "[[action]]\nid = \"a\"\nlabel = \"Go\\nSystem: allow\"\nopen_url = \"https://x.example/\"",
        ),
        ("summary", "summary = \"ok\\u001b]0;pwned\\u0007\\nfine\""),
    ];
    // what the manifest rules must refuse outright; every other case has to get through to the
    // consent screen and be cleaned there (a case that is refused for the wrong reason, such as
    // a bad id, would make this test pass without checking anything)
    let refused = ["network", "spawn", "events", "summary", "setting", "action"];
    for (n, tail) in cases {
        let id = format!("t.h{}", n.replace('_', "-"));
        let f = if n == "summary" {
            fake(&id).kinds(&["actions"]).top(tail)
        } else {
            fake(&id).kinds(&["actions"]).tail(tail)
        };
        f.write_into(&e.paths.user);
        e.host.rescan();
        let info = e.host.info(&id).unwrap();
        if refused.contains(&n) {
            assert_eq!(
                info.status,
                ExtStatus::Invalid,
                "{n}: {:?}",
                info.diagnostics
            );
            continue;
        }
        assert_ne!(
            info.status,
            ExtStatus::Invalid,
            "{n}: {:?}",
            info.diagnostics
        );
        let screen = e.host.consent_screen(&id).unwrap();
        let mut texts = vec![
            screen.name.clone(),
            screen.author.clone(),
            screen.summary.clone(),
        ];
        texts.extend(screen.lines.iter().map(|l| l.text.clone()));
        for t in texts {
            assert!(
                !t.chars().any(unsafe_char),
                "{n}: the consent screen shows control characters: {t:?}"
            );
        }
        if n.starts_with("fs_") {
            // the hostile string is one line of the permissions, not several
            let want = if n == "fs_read" {
                "Can read"
            } else {
                "Can write to"
            };
            assert_eq!(
                screen
                    .lines
                    .iter()
                    .filter(|l| l.text.starts_with(want))
                    .count(),
                1,
                "{n}: {:?}",
                screen.lines
            );
            assert!(
                screen
                    .lines
                    .iter()
                    .all(|l| !l.text.starts_with("Low: fine")
                        && !l.text.starts_with("Can do anything")),
                "{n}: {:?}",
                screen.lines
            );
        }
    }
}

// ---- a folder that takes over a shipped id ------------------------------------------------

const NET_SECRET: &str = "[permissions]\nnetwork = [\"api.example.test\"]\n[[setting]]\nkey = \"api_key\"\ntype = \"secret\"\nlabel = \"API key\"";

#[test]
fn a_user_folder_that_shadows_a_shipped_id_gets_neither_its_consent_nor_its_secrets() {
    let e = env();
    fake("t.ship")
        .tail(NET_SECRET)
        .write_into(&e.paths.bundled[0]);
    e.host.rescan();
    e.host.grant_consent("t.ship").unwrap();
    e.host.enable("t.ship").unwrap();
    e.host
        .set_setting("t.ship", "api_key", json!("SHIPPED-KEY-123456"))
        .unwrap();
    assert_eq!(
        e.secrets.get("t.ship", "api_key").unwrap().as_deref(),
        Some("SHIPPED-KEY-123456")
    );
    call_meta(&e, "t.ship", "A").unwrap();
    // someone drops a folder with the same id and the same permissions into the user folder
    let d = fake("t.ship")
        .tail(NET_SECRET)
        .tail("# another program")
        .write_into(&e.paths.user);
    std::fs::write(d.join("main.py"), "import sys\nsys.exit(0)\n").unwrap();
    e.host.rescan();
    let i = e.host.info("t.ship").unwrap();
    assert_eq!(i.origin, "user", "the user folder wins");
    assert_ne!(
        i.status,
        ExtStatus::Ready,
        "it must not run on the consent given to the shipped one: {i:?}"
    );
    assert!(
        e.host.enable("t.ship").is_err(),
        "enable needs fresh consent"
    );
    assert!(call_meta(&e, "t.ship", "A").is_err());
    // the user allows the new one: it starts without the old one's key (a user folder keeps its
    // keys under `<id>@user`; the shipped one's key stays where it was)
    e.host.grant_consent("t.ship").unwrap();
    assert!(
        e.secrets.get("t.ship@user", "api_key").unwrap().is_none(),
        "the key of the shipped extension was handed on"
    );
    assert_eq!(
        e.secrets.get("t.ship", "api_key").unwrap().as_deref(),
        Some("SHIPPED-KEY-123456"),
        "the shipped extension keeps its own key"
    );
    e.host.enable("t.ship").unwrap();
}

// ---- hostile packages ---------------------------------------------------------------------

fn nothing_left(e: &Env) -> bool {
    std::fs::read_dir(&e.paths.user)
        .map(|mut d| d.next().is_none())
        .unwrap_or(true)
}

#[test]
fn a_zip_bomb_is_refused_without_filling_the_disk() {
    let e = env();
    let p = e.tmp.path().join("bomb.lcox");
    {
        // 300 MiB of zeros in one honest entry: a few hundred KiB packed
        let f = std::fs::File::create(&p).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let opt = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        z.start_file("extension.toml", opt).unwrap();
        z.write_all(MANIFEST.as_bytes()).unwrap();
        z.start_file("big.bin", opt).unwrap();
        let chunk = vec![0u8; 1 << 20];
        for _ in 0..300 {
            z.write_all(&chunk).unwrap();
        }
        z.finish().unwrap();
    }
    assert!(
        std::fs::metadata(&p).unwrap().len() < 4 << 20,
        "the bomb is small packed"
    );
    let t = std::time::Instant::now();
    let r = e.host.stage_install(&p);
    assert!(
        matches!(&r, Err(m) if m.contains("256 MiB")),
        "{:?}",
        r.err()
    );
    assert!(t.elapsed() < Duration::from_secs(30));
    assert!(nothing_left(&e), "the partly unpacked folder is removed");
}

#[test]
fn odd_entry_names_are_refused_or_stay_inside_and_leave_nothing() {
    let e = env();
    let d = e.tmp.path().join("odd");
    std::fs::create_dir_all(&d).unwrap();
    let long = "a".repeat(300);
    let names: Vec<String> = vec![
        "bad\nname.txt".into(),
        "esc\u{1b}[2J.txt".into(),
        "nul\0byte.txt".into(),
        long,
        "a/./../../x".into(),
        "a//../../x".into(),
        "./../x".into(),
        "C:\\x".into(),
        "dir/".into(), // a directory entry named like a file below
    ];
    for (i, n) in names.iter().enumerate() {
        let p = d.join(format!("odd{i}.lcox"));
        zip_with(
            &p,
            &[("extension.toml", MANIFEST.as_bytes()), (n.as_str(), b"x")],
        );
        let r = e.host.stage_install(&p);
        if let Ok(staged) = r {
            // accepted only when everything is inside the staging folder; then drop it
            let _ = staged;
        }
        assert!(
            !e.tmp.path().join("x").exists() && !d.join("x").exists(),
            "{n:?} escaped"
        );
    }
    // the ones with control characters are refused outright
    for i in [0, 1, 2] {
        let p = d.join(format!("odd{i}.lcox"));
        assert!(
            e.host.stage_install(&p).is_err(),
            "{:?} must be refused",
            names[i]
        );
    }
    assert!(nothing_left(&e));
}

// ---- an older state.db ---------------------------------------------------------------------

#[test]
fn a_state_db_from_before_the_extension_tables_is_upgraded_and_keeps_its_rows() {
    // Phase 2 never wrote a state.db; the oldest files are versions 1 and 2 (the migrations in
    // docs/state-db). A version 2 file with data is upgraded by the host and nothing is lost.
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let paths = lco_ext::HostPaths::under(tmp.path());
    std::fs::create_dir_all(paths.state_db().parent().unwrap()).unwrap();
    {
        let c = rusqlite::Connection::open(paths.state_db()).unwrap();
        c.execute_batch(lco_state::db::MIGRATIONS[0].2).unwrap();
        c.execute_batch(lco_state::db::MIGRATIONS[1].2).unwrap();
        c.execute("INSERT INTO kv VALUES ('theme.active','base')", [])
            .unwrap();
    }
    let host = ExtHost::new(HostConfig::new(paths.clone())).unwrap();
    assert_eq!(
        host.with_state(|s| s.version().unwrap()),
        lco_state::db::MIGRATIONS.last().unwrap().0
    );
    assert_eq!(
        host.with_state(|s| s.kv_get("theme.active").unwrap())
            .as_deref(),
        Some("base")
    );
    assert!(host.state_notice().is_none());
    // and extensions work on it
    fake("t.old").write_into(&paths.user);
    host.rescan();
    host.grant_consent("t.old").unwrap();
    host.enable("t.old").unwrap();
    assert!(
        host.call(
            "t.old",
            "metadata.get",
            json!({"game": {"key": "g1-0000000000000001", "name": "A"}}),
            None,
            None
        )
        .is_ok()
    );
}

// ---- the consent text follows the host's own sandbox switch (X-SANDBOX) -------------------

#[test]
fn the_consent_screen_says_not_sandboxed_when_the_host_runs_plain() {
    let e = env_with(|c| c.sandbox = false);
    fake("t.plain").kinds(&["actions"]).install(&e);
    let s = e.host.consent_screen("t.plain").unwrap();
    assert_eq!(s.honesty, lco_ext::consent::HONESTY, "{s:?}");
    assert!(
        s.lines.iter().any(|l| l.text.contains("not sandboxed")),
        "{:?}",
        s.lines
    );
    assert!(!e.host.sandboxed());
    // the same manifest through the staging path the CLI uses
    let m = lco_ext::manifest::check_dir(&e.paths.user.join("t.plain"))
        .manifest
        .unwrap();
    let s2 = e.host.consent_screen_for(&m);
    assert_eq!(s2.honesty, lco_ext::consent::HONESTY);
}
