//! Installing, updating and removing with the host running, `.lcox` packages and hostile ones,
//! the folder watch, and the minimal example end to end.

mod common;
use common::*;
use lco_ext::CallError;
use lco_ext::discover::{self, PackError};
use lco_ext::host::ExtStatus;
use lco_ext::secrets::SecretStore;
use serde_json::json;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

#[test]
fn install_update_remove_reinstall_with_the_host_running() {
    let e = env();
    let src = e.tmp.path().join("src");
    let f = fake("t.life");
    f.write_into(&src);
    // install from a folder
    let staged = e.host.stage_install(&src.join("t.life")).unwrap();
    assert!(staged.report.ok());
    assert!(
        !e.paths.user.join("t.life").exists(),
        "nothing is in place before the user agreed"
    );
    let id = e.host.finish_install(staged).unwrap();
    assert_eq!(id, "t.life");
    assert_eq!(
        e.host.info("t.life").unwrap().status,
        ExtStatus::NeedsConsent
    );
    assert!(e.paths.user.join("t.life/main.py").exists());
    e.host.grant_consent("t.life").unwrap();
    e.host.enable("t.life").unwrap();
    assert!(call_meta(&e, "t.life", "A").is_ok());
    assert!(e.host.is_running("t.life"));
    // update: the new manifest and program replace the old ones and the running process is restarted
    let mut v2 = fake("t.life");
    v2 = v2.tail("# v2");
    let d2 = v2.write_into(&src.join("v2"));
    let m = std::fs::read_to_string(d2.join("extension.toml"))
        .unwrap()
        .replace("version = \"1.0.0\"", "version = \"1.1.0\"");
    std::fs::write(d2.join("extension.toml"), m).unwrap();
    let staged = e.host.stage_install(&d2).unwrap();
    e.host.finish_install(staged).unwrap();
    assert!(
        !e.host.is_running("t.life"),
        "an updated extension is stopped"
    );
    assert_eq!(e.host.info("t.life").unwrap().version, "1.1.0");
    // the folder content changed, so the user is asked again (even with the same permissions)
    assert_eq!(
        e.host.info("t.life").unwrap().status,
        ExtStatus::NeedsConsent,
        "an update that changes files asks again"
    );
    assert!(call_meta(&e, "t.life", "B").is_err());
    e.host.grant_consent("t.life").unwrap();
    e.host.enable("t.life").unwrap();
    assert!(call_meta(&e, "t.life", "B").is_ok());
    assert_eq!(read_data(&e, "t.life", "starts.log").lines().count(), 2);
    // settings and a secret exist, then remove
    e.host.remove("t.life", false).unwrap();
    assert!(e.host.info("t.life").is_none());
    assert!(!e.paths.user.join("t.life").exists());
    assert!(!e.host.is_running("t.life"));
    assert!(
        e.paths.ext_data_dir("t.life").exists(),
        "data kept unless purged"
    );
    assert!(matches!(
        e.host.call("t.life", "metadata.get", json!({}), None, None),
        Err(CallError::UnknownExtension)
    ));
    // reinstall: consent is asked again (it was removed with the extension)
    let staged = e.host.stage_install(&src.join("t.life")).unwrap();
    e.host.finish_install(staged).unwrap();
    assert_eq!(
        e.host.info("t.life").unwrap().status,
        ExtStatus::NeedsConsent
    );
    e.host.grant_consent("t.life").unwrap();
    e.host.enable("t.life").unwrap();
    assert!(call_meta(&e, "t.life", "C").is_ok());
    e.host.remove("t.life", true).unwrap();
    assert!(!e.paths.ext_data_dir("t.life").exists());
    // no staging folders are left behind
    let left: Vec<_> = std::fs::read_dir(&e.paths.user)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().into_string().unwrap())
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn a_package_round_trips_and_a_cancelled_install_leaves_nothing() {
    let e = env();
    let src = e.tmp.path().join("src");
    let dir = fake("t.pk2").write_into(&src);
    std::fs::create_dir_all(dir.join("sub/__pycache__")).unwrap();
    std::fs::write(dir.join("sub/data.txt"), "d").unwrap();
    std::fs::write(dir.join("sub/__pycache__/x.pyc"), "junk").unwrap();
    std::fs::write(dir.join(".hidden"), "h").unwrap();
    let out = e.tmp.path().join("t.pk2.lcox");
    std::os::unix::fs::symlink("main.py", dir.join("alias.py")).unwrap();
    let (n, skipped) = discover::pack_report(&dir, &out).unwrap();
    assert_eq!(n, 3, "extension.toml, main.py, sub/data.txt");
    assert_eq!(
        skipped,
        vec![
            ".hidden (hidden)".to_string(),
            "alias.py (link)".to_string()
        ],
        "what was left out is reported (r24-DX-22)"
    );
    let staged = e.host.stage_install(&out).unwrap();
    assert!(staged.report.ok(), "{:?}", staged.report.diags);
    drop(staged); // the user pressed Cancel
    assert!(
        std::fs::read_dir(&e.paths.user).unwrap().next().is_none(),
        "staging folder removed"
    );
    let staged = e.host.stage_install(&out).unwrap();
    e.host.finish_install(staged).unwrap();
    assert!(e.paths.user.join("t.pk2/sub/data.txt").exists());
    assert!(!e.paths.user.join("t.pk2/.hidden").exists());
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        std::fs::metadata(e.paths.user.join("t.pk2/extension.toml"))
            .unwrap()
            .permissions()
            .mode()
            & 0o111,
        0
    );
    // a package with one top folder is accepted too
    let out2 = e.tmp.path().join("top.lcox");
    zip_with(
        &out2,
        &[
            ("t.pkg/extension.toml", MANIFEST.as_bytes()),
            ("t.pkg/readme.txt", b"x"),
        ],
    );
    let s = e.host.stage_install(&out2).unwrap();
    assert!(s.report.ok(), "{:?}", s.report.diags);
    assert_eq!(s.id(), Some("t.pkg"));
}

#[test]
fn hostile_packages_are_refused_and_nothing_is_written_outside() {
    let e = env();
    let d = e.tmp.path().join("pk");
    std::fs::create_dir_all(&d).unwrap();
    let try_zip = |name: &str, entries: &[(&str, &[u8])]| -> Result<(), String> {
        let p = d.join(name);
        zip_with(&p, entries);
        e.host.stage_install(&p).map(|_| ())
    };
    for (name, entries) in [
        (
            "dotdot.lcox",
            vec![
                ("extension.toml", MANIFEST.as_bytes()),
                ("../evil.txt", b"x" as &[u8]),
            ],
        ),
        (
            "deep.lcox",
            vec![
                ("extension.toml", MANIFEST.as_bytes()),
                ("a/../../evil.txt", b"x"),
            ],
        ),
        (
            "abs.lcox",
            vec![
                ("extension.toml", MANIFEST.as_bytes()),
                ("/tmp/evil.txt", b"x"),
            ],
        ),
        (
            "backslash.lcox",
            vec![
                ("extension.toml", MANIFEST.as_bytes()),
                ("a\\..\\evil.txt", b"x"),
            ],
        ),
        ("nomanifest.lcox", vec![("readme.txt", b"x")]),
        (
            "two-tops.lcox",
            vec![("a/extension.toml", MANIFEST.as_bytes()), ("b/x", b"x")],
        ),
        (
            "nested.lcox",
            vec![("a/b/extension.toml", MANIFEST.as_bytes())],
        ),
    ] {
        let r = try_zip(name, &entries);
        assert!(r.is_err(), "{name} should be refused");
    }
    // a link leaving the folder
    let p = d.join("link.lcox");
    {
        let f = std::fs::File::create(&p).unwrap();
        let mut z = zip::ZipWriter::new(f);
        z.start_file("extension.toml", zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(MANIFEST.as_bytes()).unwrap();
        z.add_symlink("evil", "/etc", zip::write::SimpleFileOptions::default())
            .unwrap();
        z.finish().unwrap();
    }
    let r = e.host.stage_install(&p);
    assert!(matches!(&r, Err(m) if m.contains("link")), "{:?}", r.err());
    // too many files
    let p = d.join("many.lcox");
    {
        let f = std::fs::File::create(&p).unwrap();
        let mut z = zip::ZipWriter::new(f);
        z.start_file("extension.toml", zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(MANIFEST.as_bytes()).unwrap();
        for i in 0..discover::MAX_PACKAGE_FILES + 1 {
            z.start_file(format!("f{i}"), zip::write::SimpleFileOptions::default())
                .unwrap();
        }
        z.finish().unwrap();
    }
    assert!(e.host.stage_install(&p).is_err());
    // not a zip at all
    std::fs::write(d.join("junk.lcox"), b"not a zip").unwrap();
    assert!(e.host.stage_install(&d.join("junk.lcox")).is_err());
    // nothing escaped
    assert!(
        !e.tmp.path().join("evil.txt").exists()
            && !d.join("evil.txt").exists()
            && !Path::new("/tmp/evil.txt").exists()
    );
    assert!(!e.paths.user.parent().unwrap().join("evil.txt").exists());
    // and nothing is left staged
    let left: Vec<_> = std::fs::read_dir(&e.paths.user)
        .map(|r| {
            r.flatten()
                .map(|e| e.file_name().into_string().unwrap())
                .collect()
        })
        .unwrap_or_default();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn a_package_with_manifest_errors_is_not_installed() {
    let e = env();
    let p = e.tmp.path().join("bad.lcox");
    zip_with(
        &p,
        &[(
            "extension.toml",
            b"id = \"Bad Id\"\nname = \"x\"\nversion = \"1\"\napi = \"1\"\nkinds = []\n",
        )],
    );
    let s = e.host.stage_install(&p).unwrap();
    assert!(!s.report.ok());
    assert!(matches!(s.commit(), Err(PackError::Refused(_))));
    assert!(std::fs::read_dir(&e.paths.user).unwrap().next().is_none());
}

#[test]
fn the_folder_watch_picks_up_add_update_and_remove_without_a_restart() {
    let e = env_with(|c| c.policy.watch = Some(Duration::from_millis(100)));
    assert!(e.host.list().is_empty());
    fake("t.w").install(&e);
    // install() already rescans; use a second one added behind the host's back
    let f2 = fake("t.w2");
    f2.write_into(&e.paths.user);
    assert!(
        wait_until(Duration::from_secs(3), || e.host.info("t.w2").is_some()),
        "added folder is noticed"
    );
    e.host.grant_consent("t.w2").unwrap();
    e.host.enable("t.w2").unwrap();
    call_meta(&e, "t.w2", "A").unwrap();
    // an edit of the program alone restarts it
    let main = e.paths.user.join("t.w2/main.py");
    let mut s = std::fs::read_to_string(&main).unwrap();
    s.push_str("\n# changed\n");
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(&main, s).unwrap();
    assert!(
        wait_until(Duration::from_secs(3), || !e.host.is_running("t.w2")),
        "updated program stops the old process"
    );
    assert!(
        call_meta(&e, "t.w2", "B").is_err(),
        "an edited program asks again"
    );
    e.host.grant_consent("t.w2").unwrap();
    e.host.enable("t.w2").unwrap();
    call_meta(&e, "t.w2", "B").unwrap();
    // removing the folder removes the extension and stops it
    std::fs::remove_dir_all(e.paths.user.join("t.w2")).unwrap();
    assert!(wait_until(Duration::from_secs(3), || e
        .host
        .info("t.w2")
        .is_none()));
    assert!(!e.host.is_running("t.w2"));
}

#[test]
fn user_folder_beats_the_shipped_one_and_duplicates_are_flagged() {
    let e = env();
    fake("t.dup")
        .tail("# shipped")
        .write_into(&e.paths.bundled[0]);
    let d = fake("t.dup").write_into(&e.paths.user);
    let m = std::fs::read_to_string(d.join("extension.toml"))
        .unwrap()
        .replace("1.0.0", "2.0.0");
    std::fs::write(d.join("extension.toml"), m).unwrap();
    e.host.rescan();
    let i = e.host.info("t.dup").unwrap();
    assert_eq!((i.origin.as_str(), i.version.as_str()), ("user", "2.0.0"));
    assert_eq!(e.host.shadowed().len(), 1);
    // a hidden folder and a folder without a manifest are ignored; a bad one is listed with its errors
    std::fs::create_dir_all(e.paths.user.join(".hidden")).unwrap();
    std::fs::write(e.paths.user.join(".hidden/extension.toml"), "x").unwrap();
    std::fs::create_dir_all(e.paths.user.join("empty")).unwrap();
    std::fs::create_dir_all(e.paths.user.join("t.broken")).unwrap();
    std::fs::write(
        e.paths.user.join("t.broken/extension.toml"),
        "this is = not [valid",
    )
    .unwrap();
    std::fs::create_dir_all(e.paths.user.join("t.wrongname")).unwrap();
    std::fs::write(e.paths.user.join("t.wrongname/extension.toml"), MANIFEST).unwrap();
    e.host.rescan();
    let ids: Vec<String> = e.host.list().into_iter().map(|i| i.id).collect();
    assert!(!ids.contains(&".hidden".to_string()) && !ids.contains(&"empty".to_string()));
    assert_eq!(e.host.info("t.broken").unwrap().status, ExtStatus::Invalid);
    assert!(
        e.host
            .info("t.broken")
            .unwrap()
            .diagnostics
            .iter()
            .any(|d| d.message.contains("not valid TOML"))
    );
    let w = e.host.info("t.wrongname").unwrap();
    assert_eq!(w.status, ExtStatus::Invalid);
    assert!(
        w.diagnostics
            .iter()
            .any(|d| d.message.contains("the folder is called")),
        "{:?}",
        w.diagnostics
    );
    assert!(e.host.enable("t.broken").is_err());
    assert!(matches!(
        e.host
            .call("t.broken", "metadata.get", json!({}), None, None),
        Err(CallError::NotEnabled(_))
    ));
    // a bad extension never stops the others
    fake("t.fine").activate(&e);
    assert!(call_meta(&e, "t.fine", "A").is_ok());
}

#[test]
fn the_example_extension_end_to_end() {
    let e = env();
    let example = repo_root().join("extensions/examples/hello-metadata");
    // the shipped checker is happy with it
    let rep = lco_ext::manifest::check_dir(&example);
    assert!(rep.ok(), "{:?}", rep.diags);
    // install -> consent screen -> enable, with the host running
    let staged = e.host.stage_install(&example).unwrap();
    let m = staged.report.manifest.clone().unwrap();
    assert_eq!(m.id, "dev.example.hello-metadata");
    let screen = lco_ext::consent::screen_for(&m, lco_ext::discover::Origin::User, false, false);
    assert!(
        screen
            .lines
            .iter()
            .any(|l| l.text.contains("store.steampowered.com"))
    );
    assert!(screen.lines.iter().any(|l| l.text.contains("Stores keys")));
    let id = e.host.finish_install(staged).unwrap();
    assert_eq!(e.host.info(&id).unwrap().status, ExtStatus::NeedsConsent);
    e.host.grant_consent(&id).unwrap();
    e.host.enable(&id).unwrap();
    // its field appears with the game's details
    let g = game_key("Tetris", "g1-000000000000e001");
    let meta = e.host.game_metadata(&g, true, None);
    let note = &meta.fields["x.dev.example.hello-metadata.note"];
    assert_eq!(
        (note.display.as_str(), note.source.as_str()),
        ("Hello, Tetris!", "dev.example.hello-metadata")
    );
    assert_eq!(
        e.host
            .field_registry(|r| r
                .get("x.dev.example.hello-metadata.note")
                .map(|f| f.label.clone()))
            .as_deref(),
        Some("Hello note")
    );
    // a setting changes the answer
    e.host.set_setting(&id, "greeting", json!("Hi")).unwrap();
    let meta = e.host.game_metadata(&g, true, None);
    assert_eq!(
        meta.fields["x.dev.example.hello-metadata.note"].display,
        "Hi, Tetris!"
    );
    // the context-menu action: a declarative one and an rpc one
    let acts: Vec<String> = e
        .host
        .actions_for("game", &g, vec![])
        .into_iter()
        .map(|a| a.id)
        .collect();
    assert!(
        acts.contains(&format!("{id}:say-hello")) && acts.contains(&format!("{id}:open-store"))
    );
    let r = e
        .host
        .invoke_action(&format!("{id}:say-hello"), &g, None, None)
        .unwrap();
    assert_eq!(r["toast"]["text"], "Hello from the example extension");
    let r = e
        .host
        .invoke_action(&format!("{id}:open-store"), &g, None, None)
        .unwrap();
    assert_eq!(
        r["open_url"],
        "https://store.steampowered.com/search/?term=Tetris"
    );
    // the event is acknowledged
    e.host.emit_game_stopped(
        &g,
        json!({"started_at": 1, "ended_at": 2, "active_s": 1, "paused_s": 0, "exit": "closed"}),
    );
    assert!(wait_until(Duration::from_secs(5), || e
        .host
        .with_state(|s| s.pending_events(&id, lco_state::now()))
        .unwrap()
        .is_empty()));
    // a game it knows nothing about is not invented
    let nameless = e
        .host
        .game_metadata(&game_key("", "g1-000000000000e002"), false, None);
    assert!(nameless.fields.is_empty());
    // remove and reinstall with the app running
    e.host.remove(&id, true).unwrap();
    assert!(e.host.info(&id).is_none());
    assert!(
        !e.host
            .game_metadata(&g, false, None)
            .fields
            .contains_key("x.dev.example.hello-metadata.note"),
        "removed extension has no field and its cache is gone"
    );
    let staged = e.host.stage_install(&example).unwrap();
    e.host.finish_install(staged).unwrap();
    e.host.grant_consent(&id).unwrap();
    e.host.enable(&id).unwrap();
    assert_eq!(
        e.host.game_metadata(&g, true, None).fields["x.dev.example.hello-metadata.note"].display,
        "Hello, Tetris!"
    );
}

fn net_perm() -> &'static str {
    "[permissions]\nnetwork = [\"api.example.com\"]\n"
}

#[test]
fn a_user_folder_replacing_a_bundled_one_does_not_inherit_consent_or_keys() {
    let e = env();
    fake("t.shadow")
        .tail(net_perm())
        .tail("[[setting]]\nkey = \"k\"\ntype = \"secret\"\nlabel = \"Key\"\n")
        .write_into(&e.paths.bundled[0]);
    e.host.rescan();
    e.host.grant_consent("t.shadow").unwrap();
    e.host.enable("t.shadow").unwrap();
    e.host
        .set_setting("t.shadow", "k", json!("bundled-key-123"))
        .unwrap();
    let before = e.host.info("t.shadow").unwrap();
    assert!(before.bundled && before.enabled);
    assert!(!e.host.consent_screen("t.shadow").unwrap().replaces_bundled);
    // the very same manifest and program in the user folder: a different origin
    fake("t.shadow")
        .tail(net_perm())
        .tail("[[setting]]\nkey = \"k\"\ntype = \"secret\"\nlabel = \"Key\"\n")
        .install(&e);
    let after = e.host.info("t.shadow").unwrap();
    assert_eq!(after.origin, "user");
    assert_eq!(
        after.status,
        ExtStatus::NeedsConsent,
        "consent is not inherited"
    );
    assert!(e.host.enable("t.shadow").is_err());
    let screen = e.host.consent_screen("t.shadow").unwrap();
    assert!(screen.replaces_bundled);
    assert_eq!(screen.origin, "user");
    assert!(
        screen.lines[0].text.contains("Replaces"),
        "{:?}",
        screen.lines
    );
    // and it does not see the bundled copy's key
    assert!(e.secrets.keys("t.shadow@user").unwrap().is_empty());
    assert_eq!(e.secrets.keys("t.shadow").unwrap(), vec!["k".to_string()]);
    assert!(
        !e.host
            .settings_form("t.shadow")
            .unwrap()
            .iter()
            .any(|r| r.secret_set)
    );
}

#[test]
fn saved_answers_do_not_cross_from_one_origin_to_another() {
    let e = env();
    fake("t.cross").write_into(&e.paths.bundled[0]);
    e.host.rescan();
    let c = e.host.cache();
    let now = lco_state::now();
    let put = || {
        c.put_ok(
            "t.cross",
            1,
            "metadata.get",
            "g",
            "r",
            &json!({"fields": {}}),
            3600,
            now,
        )
    };
    put();
    c.http_put(
        "t.cross",
        "k",
        &lco_ext::cache::HttpEntry {
            status: 200,
            headers: "{}".into(),
            body: b"x".to_vec(),
            fetched_at: now,
            expires_at: now + 100,
        },
    );
    e.host.rescan();
    assert!(matches!(
        c.get("t.cross", 1, "metadata.get", "g", "r", now),
        lco_ext::cache::Lookup::Fresh(_)
    ));
    // a user folder takes over the id: what the shipped one saved is gone
    fake("t.cross").install(&e);
    assert_eq!(e.host.info("t.cross").unwrap().origin, "user");
    assert_eq!(
        c.get("t.cross", 1, "metadata.get", "g", "r", now),
        lco_ext::cache::Lookup::Miss
    );
    assert!(c.http_get("t.cross", "k").is_none());
    // and what the user folder saves is gone when it is removed and the shipped one is back
    put();
    e.host.remove("t.cross", false).unwrap();
    e.host.rescan();
    assert_eq!(e.host.info("t.cross").unwrap().origin, "bundled");
    assert_eq!(
        c.get("t.cross", 1, "metadata.get", "g", "r", now),
        lco_ext::cache::Lookup::Miss
    );
}

#[test]
fn the_lco_prefix_is_for_shipped_extensions_only() {
    let e = env();
    fake("lco.fake").install(&e);
    let i = e.host.info("lco.fake").unwrap();
    assert_eq!(i.status, ExtStatus::Invalid);
    assert!(i.diagnostics.iter().any(|d| d.message.contains("reserved")));
    fake("lco.shipped").write_into(&e.paths.bundled[0]);
    e.host.rescan();
    assert_ne!(
        e.host.info("lco.shipped").unwrap().status,
        ExtStatus::Invalid
    );
}

#[test]
fn changing_the_command_script_env_or_settings_asks_again() {
    let e = env();
    let id = "t.rehash";
    let base = || fake(id).tail(net_perm()).env("MODE", "a");
    let dir = base().activate(&e);
    assert_eq!(e.host.info(id).unwrap().status, ExtStatus::Ready);
    // a changed script (same command) withdraws consent at the next scan
    let main = dir.join("main.py");
    let orig = std::fs::read_to_string(&main).unwrap();
    std::fs::write(&main, format!("{orig}\n# changed\n")).unwrap();
    e.host.rescan();
    assert_eq!(
        e.host.info(id).unwrap().status,
        ExtStatus::NeedsConsent,
        "script"
    );
    e.host.grant_consent(id).unwrap();
    e.host.enable(id).unwrap();
    // a changed [run] env
    fake(id).tail(net_perm()).env("MODE", "b").install(&e);
    std::fs::write(dir.join("main.py"), format!("{orig}\n# changed\n")).unwrap();
    e.host.rescan();
    assert_eq!(
        e.host.info(id).unwrap().status,
        ExtStatus::NeedsConsent,
        "env"
    );
    e.host.grant_consent(id).unwrap();
    e.host.enable(id).unwrap();
    // a new secret setting
    fake(id)
        .tail(net_perm())
        .tail("[[setting]]\nkey = \"k\"\ntype = \"secret\"\nlabel = \"Key\"\n")
        .env("MODE", "b")
        .install(&e);
    std::fs::write(dir.join("main.py"), format!("{orig}\n# changed\n")).unwrap();
    e.host.rescan();
    assert_eq!(
        e.host.info(id).unwrap().status,
        ExtStatus::NeedsConsent,
        "settings"
    );
}

#[test]
fn a_file_changed_after_the_scan_is_caught_when_the_program_starts() {
    let e = env();
    let dir = fake("t.spawn").tail(net_perm()).activate(&e);
    assert!(call_meta(&e, "t.spawn", "A").is_ok());
    // stop it, change the program behind the host's back (no rescan), call again
    e.host.disable("t.spawn").unwrap();
    e.host.enable("t.spawn").unwrap();
    let orig = std::fs::read_to_string(dir.join("main.py")).unwrap();
    std::fs::write(dir.join("main.py"), format!("{orig}\n# swapped\n")).unwrap();
    // the cached report still says all is well, but the start re-checks the disk
    let r = call_meta(&e, "t.spawn", "B");
    assert!(
        matches!(r, Err(CallError::NotEnabled(_))),
        "an edited program must not start: {r:?}"
    );
    assert_eq!(
        e.host.info("t.spawn").unwrap().status,
        ExtStatus::NeedsConsent
    );
}

fn fill_stores(e: &Env, id: &str, source: &str) {
    e.host.with_state(|st| {
        st.ext_kv_set(id, "k", "v").unwrap();
        st.queue_event(id, "game.stopped", "{}", 1_000_000).unwrap();
        st.upsert_library_record(source, "x1", None, "{}", 1)
            .unwrap();
    });
}

fn store_counts(e: &Env, id: &str, source: &str) -> (bool, usize, usize) {
    e.host.with_state(|st| {
        (
            st.ext_kv_get(id, "k").unwrap().is_some(),
            st.pending_events(id, 1_000_001).unwrap().len(),
            st.library_records(source).unwrap().len(),
        )
    })
}

#[test]
fn remove_forgets_kv_queue_and_library_rows_so_a_new_package_starts_from_zero() {
    let e = env();
    fake("t.zero")
        .kinds(&["library"])
        .tail("[library]\nsource_id = \"zero-lib\"\n")
        .activate(&e);
    fill_stores(&e, "t.zero", "zero-lib");
    assert_eq!(store_counts(&e, "t.zero", "zero-lib"), (true, 1, 1));
    e.host.remove("t.zero", false).unwrap();
    assert_eq!(
        store_counts(&e, "t.zero", "zero-lib"),
        (false, 0, 0),
        "kv, queued events and library records are gone"
    );
    // a new package with the same id starts from zero
    fake("t.zero")
        .kinds(&["library"])
        .tail("[library]\nsource_id = \"zero-lib\"\n")
        .install(&e);
    assert_eq!(store_counts(&e, "t.zero", "zero-lib"), (false, 0, 0));
    assert_eq!(
        e.host.info("t.zero").unwrap().status,
        ExtStatus::NeedsConsent
    );
}

#[test]
fn info_answers_while_a_start_reads_a_big_extension_folder() {
    let e = env();
    let id = "t.bigdir";
    let f = fake(id).flags("genre");
    let d = f.install(&e);
    // the most the content hash reads (4000 files, about 62 MiB): the start check takes a while
    let big = d.join("data");
    std::fs::create_dir_all(&big).unwrap();
    let block = vec![7u8; 16 * 1024];
    for i in 0..4000 {
        std::fs::write(big.join(format!("f{i:04}.bin")), &block).unwrap();
    }
    e.host.rescan();
    e.host.grant_consent(id).expect("consent");
    e.host.enable(id).expect("enable");
    // how long the check takes on this machine (the test means nothing if it is instant)
    let t = std::time::Instant::now();
    lco_ext::consent::content_hash(&d).unwrap();
    let hash_time = t.elapsed();
    assert!(
        hash_time > std::time::Duration::from_millis(20),
        "the folder is too small to make the start check slow: {hash_time:?}"
    );
    let h = e.host.clone();
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let d2 = done.clone();
    let call = std::thread::spawn(move || {
        let r = h.call(
            id,
            "metadata.get",
            json!({"game": {"name": "x"}}),
            None,
            None,
        );
        d2.store(true, std::sync::atomic::Ordering::SeqCst);
        r
    });
    let mut worst = std::time::Duration::ZERO;
    while !done.load(std::sync::atomic::Ordering::SeqCst) {
        let t = std::time::Instant::now();
        assert!(e.host.info(id).is_some());
        worst = worst.max(t.elapsed());
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    call.join().unwrap().ok();
    assert!(
        worst < hash_time / 3,
        "info() waited {worst:?} while the start read the folder (the check alone takes {hash_time:?})"
    );
}

#[test]
fn removing_an_extra_folder_extension_keeps_the_developers_folder() {
    let ex = tempfile::tempdir().unwrap();
    let extra = ex.path().to_path_buf();
    let e = env_with(|c| c.paths.extra = vec![extra.clone()]);
    let dir = fake("t.dev").write_into(&extra);
    e.host.rescan();
    e.host.grant_consent("t.dev").unwrap();
    e.host
        .with_state(|st| st.ext_kv_set("t.dev", "k", "v").unwrap());
    e.host.remove("t.dev", false).unwrap();
    assert!(dir.join("extension.toml").is_file(), "source folder kept");
    assert!(dir.join("main.py").is_file());
    assert_eq!(
        e.host.with_state(|st| st.ext_kv_get("t.dev", "k").unwrap()),
        None,
        "state is forgotten"
    );
}

/// Lower the declared (uncompressed) size of the entries of a stored zip, in both headers.
fn lie_about_size(path: &Path, declared: u32) {
    let mut b = std::fs::read(path).unwrap();
    let mut i = 0;
    while i + 30 < b.len() {
        if b[i..i + 4] == [0x50, 0x4b, 3, 4] {
            b[i + 22..i + 26].copy_from_slice(&declared.to_le_bytes());
        } else if b[i..i + 4] == [0x50, 0x4b, 1, 2] {
            b[i + 24..i + 28].copy_from_slice(&declared.to_le_bytes());
        }
        i += 1;
    }
    std::fs::write(path, b).unwrap();
}

#[test]
fn an_entry_whose_declared_size_lies_is_refused_and_leaves_nothing() {
    let e = env();
    let p = e.tmp.path().join("lie.lcox");
    let big = vec![b'a'; 100_000];
    zip_with(
        &p,
        &[("extension.toml", MANIFEST.as_bytes()), ("big.bin", &big)],
    );
    lie_about_size(&p, 10);
    let r = e.host.stage_install(&p);
    assert!(r.is_err(), "a lying size must not install");
    assert!(
        std::fs::read_dir(&e.paths.user)
            .map(|mut d| d.next().is_none())
            .unwrap_or(true),
        "no staging folder is left"
    );
}

#[test]
fn a_folder_changed_after_the_consent_screen_was_shown_is_not_granted() {
    // r24-BC-11: Allow must grant what the screen showed, not what is on disk a moment later
    let e = env();
    let dir = fake("t.shown").install(&e);
    let screen = e.host.consent_prompt("t.shown").expect("screen");
    assert!(screen.hash.starts_with("v3:"), "{}", screen.hash);
    let orig = std::fs::read_to_string(dir.join("main.py")).unwrap();
    std::fs::write(
        dir.join("main.py"),
        format!("{orig}\n# changed after the screen\n"),
    )
    .unwrap();
    let r = e.host.grant_consent("t.shown");
    assert!(r.is_err(), "granted a folder that was not shown: {r:?}");
    assert!(e.host.enable("t.shown").is_err());
    // shown again, then allowed: fine
    e.host.consent_prompt("t.shown").unwrap();
    e.host.grant_consent("t.shown").expect("consent");
    e.host.enable("t.shown").expect("enable");
    // the explicit form refuses a wrong hash too
    assert!(
        e.host
            .grant_consent_shown("t.shown", Some("v3:x:y:b"))
            .is_err()
    );
}

#[test]
fn consent_given_for_a_sandboxed_run_does_not_start_a_plain_one() {
    // r24-SB-2, r3-RF-10: the stored value says boxed or plain
    use lco_ext::consent;
    use lco_ext::discover::Origin;
    let e = env_with(|c| c.sandbox = false);
    let f = fake("t.box");
    let dir = f.install(&e);
    assert!(!e.host.sandboxed());
    let m = lco_ext::manifest::check_str(&f.manifest(), None)
        .manifest
        .expect("manifest");
    let version = m.version.clone();
    let store = |hash: String| {
        e.host
            .with_state(|st| st.consent_grant("t.box", &version, &hash, 1).unwrap());
    };
    store(consent::consent_hash(&m, Origin::User, Some(&dir), true).unwrap());
    assert!(
        e.host.enable("t.box").is_err(),
        "boxed consent, plain start"
    );
    assert_eq!(
        e.host.info("t.box").unwrap().status,
        ExtStatus::NeedsConsent
    );
    store(consent::consent_hash(&m, Origin::User, Some(&dir), false).unwrap());
    e.host.enable("t.box").expect("plain consent, plain start");
}

#[test]
fn removing_an_extension_forgets_keys_in_both_stores_and_its_media_references() {
    // r2a-xd1-6, r2a-mrg-4: the "private file" switch must not decide what survives a removal
    use lco_ext::secrets::FileSecrets;
    let e = env();
    fake("t.fk")
        .tail("[[setting]]\nkey = \"k\"\ntype = \"secret\"\nlabel = \"Key\"\n")
        .activate(&e);
    // one key in the keyring (switch off), one in the private file, and a leftover under @dev
    e.secrets.set("t.fk@user", "k", "ring").unwrap();
    let file = FileSecrets::new(e.paths.config_root.join("secrets"));
    file.set("t.fk@user", "k", "file").unwrap();
    file.set("t.fk@dev", "k", "dev").unwrap();
    let c = e.host.cache();
    c.media_ref_put(
        "g1",
        "poster",
        0,
        "t.fk",
        "https://x.example/p.png",
        None,
        "ok",
        1,
    );
    assert_eq!(c.media_refs("g1").len(), 1);
    e.host.remove("t.fk", false).unwrap();
    assert!(e.secrets.keys("t.fk@user").unwrap().is_empty(), "keyring");
    assert!(file.keys("t.fk@user").unwrap().is_empty(), "file");
    assert!(
        file.keys("t.fk@dev").unwrap().is_empty(),
        "file, dev namespace"
    );
    assert!(c.media_refs("g1").is_empty(), "media references");
}

#[test]
fn removing_the_loser_of_a_source_id_clash_keeps_the_owners_library_rows() {
    // r24-BC-10
    let e = env();
    let lib = "[library]\nsource_id = \"dup-lib\"\n";
    fake("t.own1").kinds(&["library"]).tail(lib).install(&e);
    fake("t.own2").kinds(&["library"]).tail(lib).install(&e);
    let ok1 = e.host.info("t.own1").unwrap().diagnostics.is_empty();
    let ok2 = e.host.info("t.own2").unwrap().diagnostics.is_empty();
    assert!(ok1 != ok2, "exactly one of them owns the source id");
    let (owner, loser) = if ok1 {
        ("t.own1", "t.own2")
    } else {
        ("t.own2", "t.own1")
    };
    let _ = owner;
    e.host.with_state(|st| {
        st.upsert_library_record("dup-lib", "x1", None, "{}", 1)
            .unwrap();
    });
    e.host.remove(loser, false).unwrap();
    let n = e
        .host
        .with_state(|st| st.library_records("dup-lib").unwrap().len());
    assert_eq!(n, 1, "the owner's rows stay");
    // removing the owner clears them
    e.host.remove(owner, false).unwrap();
    let n = e
        .host
        .with_state(|st| st.library_records("dup-lib").unwrap().len());
    assert_eq!(n, 0);
}

#[test]
fn another_origin_taking_over_an_id_starts_from_zero() {
    // r24-BC-9: kv, queued events, settings and data of the old one do not reach the new one
    let e = env();
    fake("t.take").write_into(&e.paths.bundled[0]);
    e.host.rescan();
    e.host.with_state(|st| {
        st.ext_kv_set("t.take", "k", "v").unwrap();
        st.queue_event("t.take", "game.stopped", "{}", 1_000_000)
            .unwrap();
    });
    let sf = e.paths.settings_file("t.take");
    std::fs::create_dir_all(sf.parent().unwrap()).unwrap();
    std::fs::write(&sf, "x = 1\n").unwrap();
    write_data(&e, "t.take", "mine.txt", "old data");
    fake("t.take").install(&e);
    assert_eq!(e.host.info("t.take").unwrap().origin, "user");
    e.host.with_state(|st| {
        assert!(st.ext_kv_get("t.take", "k").unwrap().is_none(), "kv");
        assert!(
            st.pending_events("t.take", 1_000_001).unwrap().is_empty(),
            "events"
        );
    });
    assert!(!e.paths.settings_file("t.take").exists(), "settings");
    assert!(!data_dir(&e, "t.take").join("mine.txt").exists(), "data");
}

#[test]
fn a_consent_screen_that_was_cancelled_does_not_judge_a_later_grant() {
    // NEW-shown-consent-stale: the hash of a screen nobody looks at any more stays in the host
    let e = env();
    let dir = fake("t.cancel").install(&e);
    e.host.consent_prompt("t.cancel").expect("screen");
    // the user presses Cancel
    e.host.consent_cancelled("t.cancel");
    let orig = std::fs::read_to_string(dir.join("main.py")).unwrap();
    std::fs::write(dir.join("main.py"), format!("{orig}\n# a new version\n")).unwrap();
    e.host.rescan();
    // a grant that did not come from a new screen (the command line install) is not refused
    e.host
        .grant_consent("t.cancel")
        .expect("compared with a cancelled screen");
    e.host.enable("t.cancel").expect("enable");
}

#[test]
fn a_user_folder_added_while_the_app_was_closed_still_starts_from_zero() {
    // r24-BC-9: the change of origin is seen at the first scan of the next start, when no
    // extension is known yet and the origin row is rewritten for good
    use lco_ext::host::{ExtHost, HostConfig};
    let e = env();
    fake("t.closed").write_into(&e.paths.bundled[0]);
    e.host.rescan();
    e.host.with_state(|st| {
        st.ext_kv_set("t.closed", "k", "v").unwrap();
        st.queue_event("t.closed", "game.stopped", "{}", 1_000_000)
            .unwrap();
    });
    let sf = e.paths.settings_file("t.closed");
    std::fs::create_dir_all(sf.parent().unwrap()).unwrap();
    std::fs::write(&sf, "x = 1\n").unwrap();
    write_data(&e, "t.closed", "mine.txt", "old data");
    let Env {
        tmp,
        host,
        paths,
        secrets,
    } = e;
    // the app is closed; a folder with the same id appears in the user's folder
    drop(host);
    fake("t.closed").write_into(&paths.user);
    let mut cfg = HostConfig::new(paths.clone());
    cfg.policy = fast_policy();
    cfg.net_override.clear();
    cfg.secrets_primary = secrets;
    cfg.scheduler_workers = 2;
    let host = ExtHost::new(cfg).expect("host starts again");
    assert_eq!(host.info("t.closed").unwrap().origin, "user");
    host.with_state(|st| {
        assert!(st.ext_kv_get("t.closed", "k").unwrap().is_none(), "kv");
        assert!(
            st.pending_events("t.closed", 1_000_001).unwrap().is_empty(),
            "events"
        );
    });
    assert!(!paths.settings_file("t.closed").exists(), "settings");
    assert!(
        !paths.ext_data_dir("t.closed").join("mine.txt").exists(),
        "data"
    );
    drop(host);
    drop(tmp);
}

#[test]
fn removing_a_folder_that_shadows_a_shipped_id_keeps_the_shipped_keys() {
    // NEW-remove-wipes-bundled-keys: the shipped copy's key lives under the plain id
    use lco_ext::secrets::FileSecrets;
    let e = env();
    let secret = "[[setting]]\nkey = \"k\"\ntype = \"secret\"\nlabel = \"Key\"\n";
    fake("t.shadow")
        .tail(secret)
        .write_into(&e.paths.bundled[0]);
    e.host.rescan();
    e.secrets.set("t.shadow", "k", "shipped").unwrap();
    let file = FileSecrets::new(e.paths.config_root.join("secrets"));
    file.set("t.shadow", "k", "shipped-file").unwrap();
    fake("t.shadow").tail(secret).install(&e);
    assert_eq!(e.host.info("t.shadow").unwrap().origin, "user");
    e.secrets.set("t.shadow@user", "k", "mine").unwrap();
    file.set("t.shadow@user", "k", "mine-file").unwrap();
    e.host.remove("t.shadow", false).unwrap();
    assert!(e.secrets.keys("t.shadow@user").unwrap().is_empty());
    assert!(file.keys("t.shadow@user").unwrap().is_empty());
    assert_eq!(e.host.info("t.shadow").unwrap().origin, "bundled");
    assert_eq!(
        e.secrets.get("t.shadow", "k").unwrap().as_deref(),
        Some("shipped"),
        "the shipped extension's key in the keyring"
    );
    assert_eq!(
        file.get("t.shadow", "k").unwrap().as_deref(),
        Some("shipped-file"),
        "the shipped extension's key in the private file"
    );
}

#[test]
fn the_install_screen_of_a_package_with_a_shipped_id_says_it_replaces_it() {
    let e = env();
    fake("t.repl").write_into(&e.paths.bundled[0]);
    e.host.rescan();
    // a staged copy: not scanned, not installed yet
    let staged = fake("t.repl").write_into(e.tmp.path());
    let m = lco_ext::manifest::check_installed(&staged)
        .manifest
        .unwrap();
    let screen = e.host.consent_screen_for(&m);
    assert!(screen.replaces_bundled);
    assert!(
        screen.lines[0].text.contains("Replaces"),
        "{:?}",
        screen.lines
    );
    // an unrelated id is a plain new extension
    let other = fake("t.fresh").write_into(e.tmp.path());
    let m2 = lco_ext::manifest::check_installed(&other).manifest.unwrap();
    assert!(!e.host.consent_screen_for(&m2).replaces_bundled);
}
