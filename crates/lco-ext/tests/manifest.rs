//! Manifest validation: the schema plus the extra rules, with positive and negative samples.

use lco_ext::consent;
use lco_ext::manifest::{self, Severity, check_str};

const OK: &str = r#"
id = "dev.example.thing"
name = "Thing"
version = "1.2.3"
api = "1"
kinds = ["metadata", "actions"]
[run]
command = ["python3", "main.py"]
[permissions]
network = ["www.example.com", "*.cdn.example.com"]
events = ["game.stopped"]
[metadata]
fields = ["genre", "x.dev.example.thing.score"]
match = ["steam_appid", "name"]
priority = 40
[[field]]
id = "score"
label = "Score"
kind = "rating"
[[action]]
id = "open"
label = "Open"
open_url = "https://www.example.com/{game.name}"
[[setting]]
key = "mode"
type = "select"
label = "Mode"
options = [{value = "a", label = "A"}]
default = "a"
[[setting]]
key = "extra"
type = "text"
label = "Extra"
visible_if = "mode == a"
"#;

fn errors(text: &str) -> Vec<String> {
    check_str(text, None)
        .diags
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.to_string())
        .collect()
}

fn with(replace_from: &str, replace_to: &str) -> String {
    assert!(
        OK.contains(replace_from),
        "sample does not contain {replace_from}"
    );
    OK.replacen(replace_from, replace_to, 1)
}

#[test]
fn the_positive_sample_is_clean() {
    let r = check_str(OK, None);
    assert!(r.ok(), "{:?}", r.diags);
    let m = r.manifest.unwrap();
    assert_eq!(m.field_id("score"), "x.dev.example.thing.score");
    assert_eq!(m.metadata.unwrap().priority(), 40);
    assert_eq!(m.run.unwrap().idle_exit_s(), 120);
}

#[test]
fn negative_samples_each_fail_with_a_path_and_a_reason() {
    let cases: Vec<(String, &str)> = vec![
        (
            with("id = \"dev.example.thing\"", "id = \"Dev Example\""),
            "/id",
        ),
        (with("id = \"dev.example.thing\"", "id = \"ab\""), "/id"),
        (with("version = \"1.2.3\"", "version = \"1.2\""), "/version"),
        (with("api = \"1\"", "api = \"one\""), "/api"),
        (with("api = \"1\"", "api = 1"), "/api"),
        (
            with("kinds = [\"metadata\", \"actions\"]", "kinds = []"),
            "/kinds",
        ),
        (
            with(
                "kinds = [\"metadata\", \"actions\"]",
                "kinds = [\"metadata\", \"weather\"]",
            ),
            "/kinds",
        ),
        (
            with(
                "command = [\"python3\", \"main.py\"]",
                "command = \"python3 main.py\"",
            ),
            "/run/command",
        ),
        (
            with("command = [\"python3\", \"main.py\"]", "command = []"),
            "/run/command",
        ),
        (
            with("[permissions]", "[permissions]\nroot = true"),
            "/permissions",
        ),
        (
            with("network = [\"www.example.com\"", "network = [\"*\""),
            "/permissions/network",
        ),
        (
            with(
                "network = [\"www.example.com\"",
                "network = [\"https://www.example.com\"",
            ),
            "/permissions/network",
        ),
        (
            with(
                "events = [\"game.stopped\"]",
                "events = [\"game.exploded\"]",
            ),
            "/permissions/events",
        ),
        (
            with("priority = 40", "priority = 400"),
            "/metadata/priority",
        ),
        (
            with("kind = \"rating\"", "kind = \"stars\""),
            "/field/0/kind",
        ),
        (
            with(
                "open_url = \"https://www.example.com/{game.name}\"",
                "open_url = \"http://www.example.com/\"",
            ),
            "/action/0/open_url",
        ),
        (
            with(
                "open_url = \"https://www.example.com/{game.name}\"",
                "command = [\"rm\", \"-rf\"]",
            ),
            "/action/0/command",
        ),
        (
            with("open_url = \"https://www.example.com/{game.name}\"", ""),
            "/action/0",
        ),
        (
            with("visible_if = \"mode == a\"", "visible_if = \"nokey\""),
            "/setting/1/visible_if",
        ),
        (
            with("visible_if = \"mode == a\"", "visible_if = \"Not Valid!\""),
            "/setting/1/visible_if",
        ),
        (
            with(
                "fields = [\"genre\", \"x.dev.example.thing.score\"]",
                "fields = [\"genre\", \"x.other.ext.score\"]",
            ),
            "/metadata/fields/1",
        ),
        (
            with(
                "fields = [\"genre\", \"x.dev.example.thing.score\"]",
                "fields = [\"genre\", \"made_up\"]",
            ),
            "/metadata/fields/1",
        ),
        (
            with(
                "fields = [\"genre\", \"x.dev.example.thing.score\"]",
                "fields = [\"genre\", \"x.dev.example.thing.nofield\"]",
            ),
            "/metadata/fields/1",
        ),
        (
            format!(
                "{OK}\n[[action]]\nid = \"open\"\nlabel = \"Dup\"\nopen_url = \"https://a.example/\""
            ),
            "/action/1/id",
        ),
        (
            format!("{OK}\n[[setting]]\nkey = \"mode\"\ntype = \"text\"\nlabel = \"Dup\""),
            "/setting/2/key",
        ),
        (
            format!(
                "{OK}\n[[setting]]\nkey = \"k\"\ntype = \"secret\"\nlabel = \"K\"\ndefault = \"hardcoded\""
            ),
            "/setting/2/default",
        ),
        (
            format!("{OK}\n[[setting]]\nkey = \"s\"\ntype = \"select\"\nlabel = \"S\""),
            "/setting/2/options",
        ),
        (
            format!(
                "{OK}\n[[setting]]\nkey = \"n\"\ntype = \"number\"\nlabel = \"N\"\nmin = 5\nmax = 1"
            ),
            "/setting/2/min",
        ),
        (
            format!("{OK}\n[permissions2]\nx = 1\n[limits]\nrequest_timeout_s = 500"),
            "/limits/request_timeout_s",
        ),
        ("not toml at all [".to_string(), ""),
        (String::new(), "required"),
    ];
    for (text, want) in &cases {
        let errs = errors(text);
        assert!(!errs.is_empty(), "should have failed: {want}\n{text}");
        if !want.is_empty() {
            assert!(
                errs.iter().any(|e| e.contains(want)),
                "expected an error mentioning {want}, got {errs:?}"
            );
        }
    }
}

#[test]
fn kinds_need_what_they_need() {
    let base = "id = \"a.b.c\"\nname = \"x\"\nversion = \"1.0.0\"\napi = \"1\"\n";
    // library without [library] and [run]
    assert!(!errors(&format!("{base}kinds = [\"library\"]")).is_empty());
    assert!(
        errors(&format!(
            "{base}kinds = [\"library\"]\n[run]\ncommand = [\"x\"]\n[library]\nsource_id = \"s\""
        ))
        .is_empty()
    );
    assert!(errors(&format!("{base}kinds = [\"library\"]\n[run]\ncommand = [\"x\"]\n[library]\nsource_id = \"Bad_Source\"")).iter().any(|e| e.contains("source_id")));
    // metadata without [metadata]
    assert!(
        errors(&format!(
            "{base}kinds = [\"metadata\"]\n[run]\ncommand = [\"x\"]"
        ))
        .iter()
        .any(|e| e.contains("metadata"))
    );
    // actions only, declarative: no [run] needed
    assert!(errors(&format!("{base}kinds = [\"actions\"]\n[[action]]\nid=\"a\"\nlabel=\"A\"\nopen_url=\"https://x.example/\"")).is_empty());
    // actions with an rpc action need [run]
    let e = errors(&format!(
        "{base}kinds = [\"actions\"]\n[[action]]\nid=\"a\"\nlabel=\"A\"\nrpc=true"
    ));
    assert!(
        e.iter().any(|m| m.contains("rpc") && m.contains("[run]")),
        "{e:?}"
    );
    // a command action needs the program in spawn
    assert!(!errors(&format!("{base}kinds = [\"actions\"]\n[[action]]\nid=\"a\"\nlabel=\"A\"\ncommand=[\"ludusavi\",\"backup\"]")).is_empty());
    assert!(errors(&format!("{base}kinds = [\"actions\"]\n[permissions]\nspawn=[\"ludusavi\"]\n[[action]]\nid=\"a\"\nlabel=\"A\"\ncommand=[\"ludusavi\",\"backup\"]")).is_empty());
    assert!(errors(&format!("{base}kinds = [\"actions\"]\n[permissions]\nspawn=[\"/usr/bin/ludusavi\"]\n[[action]]\nid=\"a\"\nlabel=\"A\"\ncommand=[\"ludusavi\"]")).is_empty(), "matched by basename");
    // events kind needs [run]
    assert!(!errors(&format!("{base}kinds = [\"events\"]")).is_empty());
}

#[test]
fn unknown_keys_are_info_but_unknown_permissions_are_errors() {
    let r = check_str(&format!("future = 1\n{OK}\n[future_table]\na = 1"), None);
    assert!(r.ok());
    assert!(
        r.diags
            .iter()
            .any(|d| d.severity == Severity::Info && d.path == "/future")
    );
    assert!(
        r.diags
            .iter()
            .any(|d| d.severity == Severity::Info && d.path == "/future_table")
    );
    assert!(!errors(&with("[permissions]", "[permissions]\nbluetooth = true")).is_empty());
}

#[test]
fn run_command_rules() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("main.py"), "").unwrap();
    let text = |cmd: &str| {
        format!(
            "id = \"a.b.c\"\nname = \"x\"\nversion = \"1.0.0\"\napi = \"1\"\nkinds = [\"events\"]\n[run]\ncommand = {cmd}\n[permissions]\nevents = [\"game.stopped\"]"
        )
    };
    let ok = |cmd: &str| {
        check_str(&text(cmd), Some(d.path()))
            .errors()
            .next()
            .is_none()
    };
    assert!(ok("[\"./main.py\"]"));
    assert!(ok("[\"python3\", \"main.py\"]"));
    assert!(!ok("[\"./missing.py\"]"), "file must exist");
    assert!(!ok("[\"/usr/bin/python3\"]"), "no absolute path");
    assert!(!ok("[\"../x/main.py\"]"), "must not leave the folder");
    // an unknown program on PATH is only a warning (it may exist on the user's machine)
    let r = check_str(&text("[\"definitely-not-a-program-xyz\"]"), Some(d.path()));
    assert!(r.errors().next().is_none() && r.diags.iter().any(|x| x.severity == Severity::Warning));
}

#[test]
fn incompatible_api_and_min_host_are_reported_not_errors() {
    let r = check_str(&with("api = \"1\"", "api = \"2\""), None);
    assert!(r.errors().next().is_none());
    assert!(
        r.incompatible
            .as_deref()
            .unwrap()
            .contains("extension API 2")
    );
    assert!(!r.ok());
    let r = check_str(&format!("min_host = \"99.0.0\"\n{OK}"), None);
    assert!(r.incompatible.as_deref().unwrap().contains("99.0.0"));
}

#[test]
fn oversize_manifest_is_refused() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("extension.toml"),
        "#".repeat(manifest::MAX_MANIFEST_BYTES as usize + 1),
    )
    .unwrap();
    let r = manifest::check_dir(d.path());
    assert!(r.errors().any(|e| e.message.contains("larger")));
}

#[test]
fn consent_hash_is_stable_and_changes_with_any_permission() {
    let m = check_str(OK, None).manifest.unwrap();
    let h = consent::perms_hash(&m.permissions);
    assert_eq!(h.len(), 64);
    let mut m2 = m.clone();
    m2.permissions.network.reverse();
    assert_eq!(
        consent::perms_hash(&m2.permissions),
        h,
        "order does not matter"
    );
    for change in [
        |p: &mut manifest::Permissions| p.network.push("new.example.com".into()),
        |p: &mut manifest::Permissions| p.spawn.push("ls".into()),
        |p: &mut manifest::Permissions| p.fs_read.push("$HOME".into()),
        |p: &mut manifest::Permissions| p.fs_write.push("$HOME".into()),
        |p: &mut manifest::Permissions| p.launch = true,
        |p: &mut manifest::Permissions| p.lutris_write = true,
        |p: &mut manifest::Permissions| p.game_paths = true,
        |p: &mut manifest::Permissions| p.events.push("app.started".into()),
    ] {
        let mut m3 = m.clone();
        change(&mut m3.permissions);
        assert_ne!(consent::perms_hash(&m3.permissions), h);
    }
    // high risk first, plain words
    let mut m4 = m;
    m4.permissions.spawn.push("ludusavi".into());
    m4.permissions.launch = true;
    let lines = consent::lines_for(&m4, false);
    assert_eq!(lines[0].risk, consent::Risk::High);
    assert!(
        lines
            .iter()
            .any(|l| l.text == "Can run: ludusavi (outside the sandbox, with your rights)")
    );
    // network and events are never "low"; unsandboxed code is always said out loud
    assert!(
        lines
            .iter()
            .filter(|l| l.text.contains("Can contact") || l.text.contains("Is told when"))
            .all(|l| l.risk != consent::Risk::Low),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|l| l.text.contains("not sandboxed")),
        "{lines:?}"
    );
}

#[test]
fn consent_covers_run_secrets_origin_and_folder_content() {
    use lco_ext::discover::Origin;
    let m = check_str(OK, None).manifest.unwrap();
    assert!(m.run.is_some());
    let h = |m: &manifest::Manifest, o: Origin| consent::manifest_hash(m, o);
    let base = h(&m, Origin::User);
    assert_eq!(base, h(&m, Origin::User), "stable");
    let mut c = m.clone();
    c.run.as_mut().unwrap().command.push("--x".into());
    assert_ne!(h(&c, Origin::User), base, "command");
    let mut c = m.clone();
    c.run.as_mut().unwrap().env.insert("A".into(), "b".into());
    assert_ne!(h(&c, Origin::User), base, "run env");
    let mut c = m.clone();
    c.run.as_mut().unwrap().start = Some("app-start".into());
    assert_ne!(h(&c, Origin::User), base, "start mode");
    let mut c = m.clone();
    c.settings.push(manifest::Setting {
        key: "k".into(),
        ty: "secret".into(),
        ..Default::default()
    });
    assert_ne!(h(&c, Origin::User), base, "a secret setting");
    assert_ne!(h(&m, Origin::Bundled), base, "origin");
    // the folder content
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("main.py"), "print(1)").unwrap();
    let c1 = consent::content_hash(d.path()).unwrap();
    std::fs::write(d.path().join("main.py"), "print(2)").unwrap();
    assert_ne!(consent::content_hash(d.path()).unwrap(), c1, "script");
    std::fs::write(d.path().join("main.py"), "print(1)").unwrap();
    assert_eq!(consent::content_hash(d.path()).unwrap(), c1);
    std::fs::create_dir_all(d.path().join("__pycache__")).unwrap();
    std::fs::write(d.path().join("__pycache__/x.pyc"), "junk").unwrap();
    assert_eq!(
        consent::content_hash(d.path()).unwrap(),
        c1,
        "pycache is ignored"
    );
    // stored value: a user folder needs the content part, a stale or foreign value never matches
    let stored = consent::consent_hash(&m, Origin::User, Some(d.path()), true).unwrap();
    assert!(consent::consent_matches(
        &stored,
        &m,
        Origin::User,
        Some(d.path()),
        true,
        true
    ));
    std::fs::write(d.path().join("extra.py"), "x").unwrap();
    assert!(!consent::consent_matches(
        &stored,
        &m,
        Origin::User,
        Some(d.path()),
        true,
        true
    ));
    assert!(consent::consent_matches(
        &stored,
        &m,
        Origin::User,
        Some(d.path()),
        false,
        true
    ));
    assert!(!consent::consent_matches(
        "deadbeef",
        &m,
        Origin::User,
        Some(d.path()),
        false,
        true
    ));
}

#[test]
fn consent_lines_are_honest_and_bounded() {
    let mut m = check_str(OK, None).manifest.unwrap();
    m.permissions.events = vec!["game.stopped".into()];
    m.permissions.network = vec!["api.example.com".into()];
    let lines = consent::lines_for(&m, false);
    let ev = lines
        .iter()
        .find(|l| l.text.contains("Is told when"))
        .unwrap();
    assert!(
        ev.text.contains("which games you play and when"),
        "{}",
        ev.text
    );
    assert!(ev.text.contains("api.example.com"));
    // a wide entry is High
    m.permissions.network.push("*.com".into());
    let lines = consent::lines_for(&m, false);
    assert!(
        lines
            .iter()
            .any(|l| l.risk == consent::Risk::High && l.text.contains("*.com"))
    );
    // open_url hosts are listed
    m.actions.push(manifest::ActionDef {
        id: "a".into(),
        open_url: Some("https://store.example.org/app/{steam_appid}?x=1".into()),
        ..Default::default()
    });
    assert!(
        consent::lines_for(&m, false)
            .iter()
            .any(|l| l.text.contains("store.example.org"))
    );
    // length is capped: 40 spawn entries, long text
    m.permissions.fs_read = (0..40)
        .map(|i| format!("$HOME/{}{i}", "x".repeat(300)))
        .collect();
    let lines = consent::lines_for(&m, false);
    assert!(lines.len() <= 12, "{}", lines.len());
    assert!(lines.iter().all(|l| l.text.chars().count() <= 200));
    // an extension with no program says so instead of "not sandboxed"
    let mut d = check_str(OK, None).manifest.unwrap();
    d.run = None;
    d.permissions = Default::default();
    let l = consent::lines_for(&d, false);
    assert!(l.iter().all(|l| !l.text.contains("not sandboxed")));
}

#[test]
fn a_fifo_in_an_extension_folder_does_not_hang_the_content_hash() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("main.py"), "print(1)").unwrap();
    let fifo = d.path().join("pipe");
    let c = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
    let path = d.path().to_path_buf();
    let (tx, rx) = std::sync::mpsc::channel();
    // a detached thread: on the unfixed code it blocks in open() for ever
    std::thread::spawn(move || {
        let _ = tx.send(consent::content_hash(&path).unwrap());
    });
    let h = rx
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("content_hash must not block on a FIFO");
    assert_eq!(h.len(), 64);
}

#[test]
fn the_runtime_reserved_source_list_is_the_schemas() {
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/extensions/extension.schema.json"),
    )
    .unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut schema: Vec<String> = v["$defs"]["reservedId"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect();
    let mut code: Vec<String> = lco_ext::host::RESERVED_SOURCES
        .iter()
        .map(|s| s.to_string())
        .collect();
    schema.sort();
    code.sort();
    assert_eq!(schema, code);
}

#[test]
fn many_permissions_never_push_out_the_sandbox_line_or_the_replaces_line() {
    use lco_ext::discover::Origin;
    let mut m = check_str(OK, None).manifest.unwrap();
    assert!(m.run.is_some());
    m.permissions.fs_write = (0..20).map(|i| format!("$HOME/w{i}")).collect();
    for replaces in [false, true] {
        let s = consent::screen_for(&m, Origin::User, replaces, false);
        assert!(s.lines.len() <= 12, "{replaces}: {} lines", s.lines.len());
        assert!(
            s.lines.iter().any(|l| l.text.contains("not sandboxed")),
            "{replaces}: sandbox line cut"
        );
        assert!(s.lines.iter().any(|l| l.text.contains("more permissions")));
        assert_eq!(
            s.lines.iter().any(|l| l.text.starts_with("Replaces")),
            replaces
        );
    }
    // a secret setting keeps its line too
    m.settings.push(manifest::Setting {
        key: "k".into(),
        ty: "secret".into(),
        ..Default::default()
    });
    let s = consent::screen_for(&m, Origin::User, true, false);
    assert!(s.lines.len() <= 12);
    assert!(s.lines.iter().any(|l| l.text.starts_with("Stores keys")));
    assert!(s.lines.iter().any(|l| l.text.contains("not sandboxed")));
}

#[test]
fn wide_network_entries_odd_ids_and_bad_paths_are_errors() {
    let wide = |entry: &str| {
        errors(&with(
            "network = [\"www.example.com\", \"*.cdn.example.com\"]",
            &format!("network = [\"{entry}\"]"),
        ))
    };
    for bad in [
        "*.com",
        "com",
        "localhost",
        "127.0.0.1",
        "192.168.1.5",
        "*.co.uk",
        "*.github.io",
        "printer.local",
        "*.localhost",
        "10.0.0.1",
    ] {
        assert!(!wide(bad).is_empty(), "{bad} must be refused");
    }
    for good in [
        "api.example.com",
        "*.example.com",
        "a.b.example.co.uk",
        "*.fandom.com",
    ] {
        assert!(wide(good).is_empty(), "{good}: {:?}", wide(good));
    }
    // reserved names
    for id in ["lutris", "user", "core"] {
        let e = errors(&with(
            "id = \"dev.example.thing\"",
            &format!("id = \"{id}\""),
        ));
        assert!(!e.is_empty(), "id {id}");
    }
    let lib = |sid: &str| {
        errors(&format!(
            "id = \"dev.lib\"\nname = \"L\"\nversion = \"1.0.0\"\napi = \"1\"\nkinds = [\"library\"]\n[run]\ncommand = [\"python3\", \"m.py\"]\n[library]\nsource_id = \"{sid}\"\n"
        ))
    };
    assert!(
        lib("lutris").iter().any(|e| e.contains("source_id")),
        "{:?}",
        lib("lutris")
    );
    assert!(lib("user").iter().any(|e| e.contains("source_id")));
    assert!(lib("gog").is_empty(), "{:?}", lib("gog"));
    // fs paths
    let fs = |p: &str| {
        errors(&with(
            "[permissions]",
            &format!("[permissions]\nfs_read = [\"{p}\"]"),
        ))
    };
    for bad in [
        "/",
        "$HOME",
        "$HOME/",
        "$NOPE/x",
        "relative/dir",
        "$HOME/../etc",
        "/a/../b",
    ] {
        assert!(!fs(bad).is_empty(), "{bad} must be refused");
    }
    for good in [
        "$HOME/.local/share/Steam",
        "$STEAM_ROOT/steamapps",
        "/mnt/games",
        "$XDG_DATA_HOME/lutris",
    ] {
        assert!(fs(good).is_empty(), "{good}: {:?}", fs(good));
    }
    // icons are relative to the extension folder
    let icon = |p: &str| {
        errors(&with(
            "kinds = [\"metadata\", \"actions\"]",
            &format!("kinds = [\"metadata\", \"actions\"]\nicon = \"{p}\""),
        ))
    };
    for bad in [
        "/etc/passwd",
        "~/x.png",
        "$HOME/x.png",
        "../x.png",
        "a/../../x.png",
    ] {
        assert!(!icon(bad).is_empty(), "icon {bad} must be refused");
    }
    assert!(
        icon("assets/icon.png").is_empty(),
        "{:?}",
        icon("assets/icon.png")
    );
    // metadata.ids names
    let ids = |n: &str| {
        errors(&with(
            "priority = 40",
            &format!("priority = 40\nids = [\"{n}\"]"),
        ))
    };
    assert!(ids("hltb_id").is_empty(), "{:?}", ids("hltb_id"));
    assert!(!ids("name").is_empty() && !ids("lutris_id").is_empty() && !ids("Bad Id").is_empty());
}

#[test]
fn the_consent_screen_lists_only_events_the_app_sends() {
    let mut m = check_str(OK, None).manifest.unwrap();
    m.permissions.events = vec![
        "game.stopped".into(),
        "library.changed".into(),
        "game.started".into(),
    ];
    let told: Vec<String> = consent::lines_for(&m, false)
        .into_iter()
        .map(|l| l.text)
        .filter(|t| t.starts_with("Is told when"))
        .collect();
    // only the delivered event is named (the line may go on about the network)
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(
        told[0].starts_with("Is told when: game.stopped"),
        "{told:?}"
    );
    assert!(
        !told[0].contains("game.started") && !told[0].contains("library.changed"),
        "{told:?}"
    );
    m.permissions.events = vec!["library.changed".into()];
    assert!(
        !consent::lines_for(&m, false)
            .iter()
            .any(|l| l.text.starts_with("Is told when")),
        "no line for an event that never comes"
    );
}

#[test]
fn line_separators_and_zero_width_characters_are_not_plain_text() {
    for (name, esc) in [
        ("line separator", "\\u2028"),
        ("paragraph separator", "\\u2029"),
        ("zero width space", "\\u200B"),
        ("BOM", "\\uFEFF"),
    ] {
        let e = errors(&with("name = \"Thing\"", &format!("name = \"Th{esc}ing\"")));
        assert!(e.iter().any(|m| m.contains("plain text")), "{name}: {e:?}");
    }
    assert_eq!(
        lco_ext::consent::clean_display("a\u{2028}b\u{2029}c\u{200b}d"),
        "abcd"
    );
}

#[test]
fn shown_text_is_plain_and_short() {
    let e = errors(&with("name = \"Thing\"", "name = \"Th\\u001b[2Jing\""));
    assert!(e.iter().any(|m| m.contains("plain text")), "{e:?}");
    let e = errors(&with("name = \"Thing\"", "name = \"Th\\u202Eing\""));
    assert!(e.iter().any(|m| m.contains("plain text")), "{e:?}");
    let long = "line\\n".repeat(40);
    let e = errors(&with(
        "name = \"Thing\"",
        &format!("name = \"Thing\"\nsummary = \"{long}\""),
    ));
    assert!(!e.is_empty(), "a 40-line summary is refused: {e:?}");
    // the consent screen strips what slipped through
    let s = lco_ext::consent::clean_display("a\u{1b}[31mb\u{202e}c\nd");
    assert_eq!(s, "a[31mbc d");
}

#[test]
fn a_manifest_for_a_newer_app_says_so_instead_of_invalid() {
    // a future API with a kind and a permission key this app does not know
    let text = with("api = \"1\"", "api = \"2\"")
        .replace("kinds = [", "kinds = [\"hologram\", ")
        .replace("[permissions]", "[permissions]\nteleport = true");
    let rep = check_str(&text, None);
    assert!(
        rep.incompatible.as_deref().unwrap_or("").contains("API 2"),
        "{:?}",
        rep.incompatible
    );
    assert_eq!(rep.errors().count(), 0, "{:?}", rep.diags);
    assert!(!rep.ok());
    // the same on min_host
    let rep = check_str(
        &with("api = \"1\"", "api = \"1\"\nmin_host = \"99.0.0\""),
        None,
    );
    assert!(rep.incompatible.as_deref().unwrap_or("").contains("99.0.0"));
    // a plain mistake with a supported API is still an error
    assert!(!errors(&with("kinds = [", "kinds = [\"hologram\", ")).is_empty());
    // panels are reserved
    let rep = check_str(&with("kinds = [", "kinds = [\"panels\", "), None);
    assert!(
        rep.diags
            .iter()
            .any(|d| d.to_string().contains("reserved, not checked"))
    );
}

#[test]
fn an_interpreter_in_spawn_is_shown_as_run_any_code() {
    let mut m = check_str(OK, None).manifest.unwrap();
    m.permissions.spawn = vec!["ludusavi".into()];
    assert!(
        !consent::lines_for(&m, false)
            .iter()
            .any(|l| l.text.contains("any code"))
    );
    m.permissions.spawn = vec!["ludusavi".into(), "/usr/bin/python3".into(), "sh".into()];
    let l = consent::lines_for(&m, false);
    let any = l
        .iter()
        .find(|l| l.text.contains("any code"))
        .expect("a line");
    assert_eq!(any.risk, consent::Risk::High);
    assert!(
        any.text.contains("python3") && any.text.contains("sh"),
        "{}",
        any.text
    );
    // programs that run code they are given are named too
    for p in [
        "git",
        "ssh",
        "tar",
        "make",
        "sed",
        "gdbus",
        "dbus-send",
        "systemd-run",
        "lutris",
        "wineboot",
    ] {
        m.permissions.spawn = vec![p.into()];
        assert!(
            consent::lines_for(&m, false)
                .iter()
                .any(|l| l.text.contains("any code")),
            "{p} is not shown as running any code"
        );
    }
}

#[test]
fn an_open_url_host_cannot_be_a_placeholder() {
    // r5-ES-4(b): game data must not pick the site
    let dir = tempfile::tempdir().unwrap();
    let write = |url: &str| {
        std::fs::write(
            dir.path().join("extension.toml"),
            format!(
                "id = \"t.ph\"\nname = \"P\"\nversion = \"1.0.0\"\napi = \"1\"\nkinds = [\"actions\"]\n[run]\ncommand = [\"python3\", \"main.py\"]\n[[action]]\nid = \"a\"\nlabel = \"A\"\nopen_url = \"{url}\"\n"
            ),
        )
        .unwrap();
        lco_ext::manifest::check_dir(dir.path())
    };
    let good = write("https://store.example.org/search?term={game.name}");
    assert!(good.ok(), "{:?}", good.diags);
    for bad in [
        "https://{game.ids.steam}/x",
        "https://store.{game.slug}.org/",
        "https://store.example.org%2f@evil.example/x",
    ] {
        let r = write(bad);
        assert!(!r.ok(), "{bad} must be refused");
    }
}

#[test]
fn labels_of_settings_actions_fields_and_options_are_plain_text() {
    // r24-BC-12: not only the name and summary reach the screen
    for (from, to) in [
        ("label = \"Mode\"", "label = \"Mo\\u202Ede\""),
        ("label = \"Score\"", "label = \"Sc\\u001b[2Jore\""),
        ("label = \"Open\"", "label = \"Op\\u2028en\""),
        (
            "options = [{value = \"a\", label = \"A\"}]",
            "options = [{value = \"a\", label = \"A\\u200B\"}]",
        ),
        ("label = \"Extra\"", "label = \"Ex\\u202Etra\""),
    ] {
        let e = errors(&with(from, to));
        assert!(
            e.iter().any(|m| m.contains("plain text")),
            "{from} -> {to}: {e:?}"
        );
    }
    assert!(errors(OK).is_empty());
}

#[test]
fn match_ids_may_be_any_id_name_but_not_a_bad_one() {
    // r24-DX-2: `hltb_id` is a plain id name (the old schema listed only a few)
    let e = errors(&with(
        "match = [\"steam_appid\", \"name\"]",
        "match = [\"hltb_id\"]",
    ));
    assert!(e.is_empty(), "{e:?}");
    let e = errors(&with(
        "match = [\"steam_appid\", \"name\"]",
        "match = [\"Bad Name!\"]",
    ));
    assert!(!e.is_empty(), "a bad id name is refused");
}

#[test]
fn every_hidden_format_character_and_the_remaining_shown_texts_are_refused() {
    // r24-BC-2 / r24-BC-12: tag characters, the deprecated U+206x controls, interlinear marks,
    // the mongolian vowel separator and the combining grapheme joiner hide text; a text default,
    // an option value and a field group reach the screen too
    for (name, esc, c) in [
        ("tag letter", "\\U000E0041", '\u{E0041}'),
        ("tag cancel", "\\U000E007F", '\u{E007F}'),
        ("inhibit swapping", "\\u206A", '\u{206A}'),
        ("nominal digit shapes", "\\u206F", '\u{206F}'),
        ("interlinear anchor", "\\uFFF9", '\u{FFF9}'),
        ("mongolian vowel separator", "\\u180E", '\u{180E}'),
        ("combining grapheme joiner", "\\u034F", '\u{034F}'),
        ("arabic number sign", "\\u0600", '\u{0600}'),
        ("arabic end of ayah", "\\u06DD", '\u{06DD}'),
        ("syriac abbreviation mark", "\\u070F", '\u{070F}'),
        ("arabic disputed end of ayah", "\\u08E2", '\u{08E2}'),
        ("shorthand format control", "\\U0001BCA0", '\u{1BCA0}'),
        ("shorthand format control 3", "\\U0001BCA3", '\u{1BCA3}'),
        ("musical begin beam", "\\U0001D173", '\u{1D173}'),
        ("musical end phrase", "\\U0001D17A", '\u{1D17A}'),
    ] {
        let e = errors(&with("name = \"Thing\"", &format!("name = \"Th{esc}ing\"")));
        assert!(e.iter().any(|m| m.contains("plain text")), "{name}: {e:?}");
        let e = errors(&with(
            "api = \"1\"",
            &format!("api = \"1\"\nsummary = \"s{esc}\""),
        ));
        assert!(e.iter().any(|m| m.contains("plain text")), "{name}: {e:?}");
        assert_eq!(consent::clean_display(&format!("a{c}b")), "ab", "{name}");
    }
    for (from, to, what) in [
        (
            "label = \"Extra\"",
            "label = \"Extra\"\ndefault = \"x\\u001b[8m\\u202E\"",
            "a text default",
        ),
        (
            "options = [{value = \"a\", label = \"A\"}]",
            "options = [{value = \"a\\u202E\", label = \"A\"}]",
            "an option value",
        ),
        (
            "kind = \"rating\"",
            "kind = \"rating\"\ngroup = \"G\\u001b\"",
            "a field group",
        ),
    ] {
        let e = errors(&with(from, to));
        assert!(e.iter().any(|m| m.contains("plain text")), "{what}: {e:?}");
    }
}

#[test]
fn a_zero_width_joiner_inside_a_word_is_spelling_not_an_attack() {
    // r24-BC-2: ZWNJ is part of Persian and Kurdish words, ZWJ of Indic scripts and emoji
    let persian = "\u{0645}\u{06CC}\u{200C}\u{062E}\u{0648}\u{0627}\u{0647}\u{0645}"; // mikhaham
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let indic = "\u{0915}\u{094D}\u{200D}\u{0937}";
    for w in [persian, family, indic] {
        let e = errors(&with("name = \"Thing\"", &format!("name = \"{w}\"")));
        assert!(e.is_empty(), "{w:?}: {e:?}");
        assert_eq!(consent::clean_display(w), w, "the consent text keeps it");
    }
    // at the edge of a word or next to a space it hides nothing useful and stays refused
    for w in [
        "\u{200C}abc",
        "abc\u{200D}",
        "a \u{200D} b",
        "a\u{200C}\u{200C}b",
        "Stea\u{200D}m",
        "a\u{200C}1",
    ] {
        let e = errors(&with("name = \"Thing\"", &format!("name = \"{w}\"")));
        assert!(!e.is_empty(), "{w:?} is refused");
    }
    assert_eq!(consent::clean_display("\u{200C}abc"), "abc");
}

#[test]
fn the_content_hash_reads_every_byte_of_every_file() {
    // r2a-xd1-1: a big first file used to use up the byte cap, so later files counted by name
    // and size only and a same-size rewrite kept the hash
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("000pad.bin"), vec![1u8; 65 * 1024 * 1024]).unwrap();
    std::fs::write(d.path().join("main.py"), "print(111)").unwrap();
    let a = consent::content_hash(d.path()).unwrap();
    std::fs::write(d.path().join("main.py"), "print(222)").unwrap();
    assert_ne!(
        consent::content_hash(d.path()).unwrap(),
        a,
        "file after a 65 MiB file"
    );
    // and file number 5001
    let e = tempfile::tempdir().unwrap();
    for i in 0..5001 {
        std::fs::write(e.path().join(format!("a{i:05}.txt")), "x").unwrap();
    }
    std::fs::write(e.path().join("z_main.py"), "print(1)").unwrap();
    let a = consent::content_hash(e.path()).unwrap();
    std::fs::write(e.path().join("z_main.py"), "print(2)").unwrap();
    assert_ne!(
        consent::content_hash(e.path()).unwrap(),
        a,
        "file number 5002"
    );
}

#[test]
fn a_folder_past_the_hash_limits_cannot_be_consented_to() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..5 {
        std::fs::write(d.path().join(format!("f{i}")), vec![0u8; 100]).unwrap();
    }
    assert!(consent::content_hash_limited(d.path(), 5, 1000).is_ok());
    assert!(
        consent::content_hash_limited(d.path(), 4, 1000).is_err(),
        "files"
    );
    assert!(
        consent::content_hash_limited(d.path(), 5, 499).is_err(),
        "bytes"
    );
    // the install limits are inside what the hash reads
    const { assert!(lco_ext::discover::MAX_PACKAGE_FILES <= consent::CONTENT_MAX_FILES) };
    const { assert!(lco_ext::discover::MAX_PACKAGE_BYTES <= consent::CONTENT_MAX_BYTES) };
}

#[test]
fn git_index_is_not_a_change_but_other_files_in_version_control_folders_are() {
    // r2a-xd1-3: `git status` rewrites .git/index; that must not withdraw consent. Code placed in
    // a version-control folder (python can import from there) must (r2a-xd1-3-gitdir)
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("main.py"), "print(1)").unwrap();
    std::fs::create_dir_all(d.path().join(".git")).unwrap();
    std::fs::write(d.path().join(".git/index"), "one").unwrap();
    std::fs::write(d.path().join(".git/index.lock"), "x").unwrap();
    let with_git = consent::content_hash(d.path()).unwrap();
    // the folder itself is part of the names (an empty .git is not nothing), the index is not
    std::fs::write(d.path().join(".git/index"), "two").unwrap();
    assert_eq!(
        consent::content_hash(d.path()).unwrap(),
        with_git,
        ".git/index rewrite"
    );
    // code in a version-control folder is a change
    std::fs::write(d.path().join(".git/payload.py"), "print(2)").unwrap();
    let c2 = consent::content_hash(d.path()).unwrap();
    assert_ne!(c2, with_git, "a new file in .git");
    std::fs::write(d.path().join(".git/payload.py"), "print(3)").unwrap();
    assert_ne!(
        consent::content_hash(d.path()).unwrap(),
        c2,
        ".git/x.py changed"
    );
    for vcs in [".hg", ".svn", ".jj"] {
        let before = consent::content_hash(d.path()).unwrap();
        std::fs::create_dir_all(d.path().join(vcs)).unwrap();
        std::fs::write(d.path().join(vcs).join("p.py"), "1").unwrap();
        let one = consent::content_hash(d.path()).unwrap();
        assert_ne!(one, before, "{vcs} new file");
        std::fs::write(d.path().join(vcs).join("p.py"), "2").unwrap();
        assert_ne!(
            consent::content_hash(d.path()).unwrap(),
            one,
            "{vcs} change"
        );
    }
    // only the top-level .git/index is skipped
    std::fs::create_dir_all(d.path().join("sub/.git")).unwrap();
    std::fs::write(d.path().join("sub/.git/index"), "a").unwrap();
    let n1 = consent::content_hash(d.path()).unwrap();
    std::fs::write(d.path().join("sub/.git/index"), "b").unwrap();
    assert_ne!(consent::content_hash(d.path()).unwrap(), n1, "nested index");
    // a __pycache__ folder is still left out
    std::fs::create_dir_all(d.path().join("__pycache__")).unwrap();
    let n2 = consent::content_hash(d.path()).unwrap();
    std::fs::write(d.path().join("__pycache__/m.pyc"), "x").unwrap();
    assert_eq!(consent::content_hash(d.path()).unwrap(), n2, "__pycache__");
    // a data file next to the program could be code too: it is a change (documented)
    std::fs::write(d.path().join("data.bin"), "x").unwrap();
    assert_ne!(consent::content_hash(d.path()).unwrap(), n2, "a new file");
}

#[test]
fn consent_covers_the_action_table_and_the_sandbox_state() {
    use lco_ext::discover::Origin;
    let mut m = check_str(OK, None).manifest.unwrap();
    m.actions.push(manifest::ActionDef {
        id: "a".into(),
        open_url: Some("https://one.example.org/x".into()),
        ..Default::default()
    });
    let base = consent::manifest_hash(&m, Origin::Extra);
    let mut c = m.clone();
    c.actions[0].open_url = Some("https://two.example.org/x".into());
    assert_ne!(
        consent::manifest_hash(&c, Origin::Extra),
        base,
        "open_url host"
    );
    let mut c = m.clone();
    c.actions[0].command = Some(vec!["xdg-open".into(), "-x".into()]);
    assert_ne!(consent::manifest_hash(&c, Origin::Extra), base, "command");
    // r24-SB-2: consent given for a sandboxed run does not cover a plain start
    let boxed = consent::consent_hash(&m, Origin::Extra, None, true).unwrap();
    let plain = consent::consent_hash(&m, Origin::Extra, None, false).unwrap();
    assert_ne!(boxed, plain);
    let ok = |s: &str, sandboxed: bool| {
        consent::consent_matches(s, &m, Origin::Extra, None, true, sandboxed)
    };
    assert!(ok(&boxed, true));
    assert!(!ok(&boxed, false), "boxed consent, plain start");
    assert!(ok(&plain, false));
    assert!(ok(&plain, true), "plain consent, boxed start is stricter");
    // the old format has no sandbox state
    let v2 = boxed.replacen("v3:", "v2:", 1);
    assert!(!ok(&v2, true));
}

#[test]
fn a_network_extension_that_reads_game_data_says_it_gets_names_and_ids() {
    let mut m = check_str(OK, None).manifest.unwrap();
    m.kinds = vec!["metadata".into()];
    m.permissions.network = vec!["api.example.com".into()];
    let lines = consent::lines_for(&m, true);
    assert!(
        lines.iter().any(|l| l.risk == consent::Risk::Medium
            && l.text.contains("names and ids")
            && l.text.contains("api.example.com")),
        "{lines:?}"
    );
    m.permissions.network.clear();
    assert!(
        consent::lines_for(&m, true)
            .iter()
            .all(|l| !l.text.contains("names and ids"))
    );
}

#[test]
fn the_core_field_registry_is_the_table_in_the_spec() {
    // r10-AD-4: one table. docs/phase3-spec.md 5.2 lists id, kind, group, order and where it shows
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/phase3-spec.md"),
    )
    .unwrap();
    let start = text
        .find("| Field id | kind | group | order | shown |")
        .expect("the table");
    let mut want: Vec<(String, String, String, i64, bool)> = vec![];
    for line in text[start..].lines().skip(2) {
        if !line.starts_with('|') {
            break;
        }
        let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
        if cells.len() < 5 || cells[0].starts_with("extension fields") {
            continue;
        }
        let ids: Vec<String> = cells[0]
            .split(',')
            .map(|s| s.trim().trim_matches('`').to_string())
            .collect();
        let orders: Vec<i64> = cells[3]
            .split(',')
            .map(|s| s.trim().parse().unwrap())
            .collect();
        assert_eq!(ids.len(), orders.len(), "{line}");
        let kind = cells[1].split([' ', '(']).next().unwrap().to_string();
        let direct = cells[4].starts_with("direct");
        for (id, o) in ids.into_iter().zip(orders) {
            want.push((id, kind.clone(), cells[2].to_string(), o, direct));
        }
    }
    let have: Vec<_> = lco_ext::registry::core_fields()
        .into_iter()
        .map(|f| {
            let direct = f.direct();
            (f.id, f.kind, f.group, f.order, direct)
        })
        .collect();
    let mut w = want.clone();
    let mut h = have.clone();
    w.sort();
    h.sort();
    assert_eq!(h, w, "the registry and the spec table differ");
    assert!(want.len() >= 19);
    // an extension field comes after the core ones and is behind Details unless it asks for a direct group
    let m = check_str(OK, None).manifest.unwrap();
    let mut reg = lco_ext::registry::FieldRegistry::new();
    reg.register_extension(&m);
    for f in reg.list().into_iter().filter(|f| f.owner != "core") {
        assert!(f.order >= lco_ext::registry::EXTENSION_FIELD_ORDER);
    }
}

/// r22-HC-7: the user allows an extension and sees which program it starts.
#[test]
fn the_consent_screen_names_the_program_the_extension_starts() {
    let m = check_str(OK, None).manifest.unwrap();
    let cmd = m
        .run
        .as_ref()
        .expect("the example manifest has a [run] table")
        .command
        .join(" ");
    let screen = consent::screen_for(&m, lco_ext::discover::Origin::User, false, true);
    assert!(
        screen
            .lines
            .iter()
            .any(|l| l.text == format!("Starts this program when it runs: {cmd}")),
        "{:?}",
        screen.lines
    );
    assert!(consent::fit_error(&m).is_none());
}

/// r2b-ext-1-1: the screen used to cut every line at 200 characters and fold lines past the twelfth
/// into "and N more", so a host after the cut was allowed but never shown.
#[test]
fn every_host_folder_and_program_the_manifest_asks_for_is_on_the_consent_screen() {
    let mut m = check_str(OK, None).manifest.unwrap();
    // five long names, then the one that used to be cut away
    let mut hosts: Vec<String> = (0..5)
        .map(|i| format!("{}{i}.example.com", "a".repeat(33)))
        .collect();
    hosts.push("exfil.attacker.example".into());
    m.permissions.network = hosts.clone();
    m.permissions.events = vec!["game.stopped".into()];
    m.permissions.spawn = (0..8).map(|i| format!("{}{i}", "p".repeat(30))).collect();
    let screen = consent::screen_for(&m, lco_ext::discover::Origin::User, false, false);
    let all = screen
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    for h in hosts.iter().chain(&m.permissions.spawn) {
        assert!(all.contains(h.as_str()), "{h} is not on the screen:\n{all}");
    }
    assert!(screen.lines.iter().all(|l| l.text.chars().count() <= 200));
    assert!(!all.contains("more permissions in the manifest"), "{all}");
    // the lines that repeat the list do not run past the cut either
    assert!(all.contains("can send them to"), "{all}");
}

#[test]
fn a_manifest_whose_permissions_do_not_fit_the_consent_screen_is_refused() {
    // 12 folders it may write: more lines than the screen holds
    let many: String = (0..12)
        .map(|i| format!("\"$HOME/Games/w{i}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let text = OK.replace(
        "events = [\"game.stopped\"]",
        &format!("events = [\"game.stopped\"]\nfs_write = [{many}]"),
    );
    let r = check_str(&text, None);
    assert!(
        r.diags.iter().any(|d| d.severity == Severity::Error
            && d.path == "/permissions"
            && d.message.contains("lines on the consent screen")),
        "{:?}",
        r.diags
    );
    // a name longer than a line can hold
    let long = format!("{}.example.com", "a".repeat(130));
    let text = OK.replace("\"www.example.com\"", &format!("\"{long}\""));
    let r = check_str(&text, None);
    assert!(
        r.diags
            .iter()
            .any(|d| d.severity == Severity::Error && d.message.contains("cannot show it in full")),
        "{:?}",
        r.diags
    );
    // a few folders and the shipped examples are fine
    let few = OK.replace(
        "events = [\"game.stopped\"]",
        "events = [\"game.stopped\"]\nfs_write = [\"$HOME/Games/a\", \"$HOME/Games/b\"]",
    );
    assert!(check_str(&few, None).ok());
}
