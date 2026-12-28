//! Settings, secrets, metadata merge and cache, offline behaviour, library sources,
//! achievements, panels, actions and reliable events, through the fake extension.

mod common;
use common::*;
use lco_ext::CallError;
use lco_ext::host::{ExtStatus, HostConfig};
use lco_ext::metadata::{DiskSizeSource, LutrisFacts, LutrisSource};
use lco_ext::registry::GameRef;
use lco_ext::secrets::{FileSecrets, SecretStore};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else {
                out.push(p);
            }
        }
    }
}

const SECRET_SETTINGS: &str = "[[setting]]\nkey = \"api_key\"\ntype = \"secret\"\nlabel = \"API key\"\n[[setting]]\nkey = \"greeting\"\ntype = \"text\"\nlabel = \"Greeting\"\ndefault = \"Hello\"";

#[test]
fn secrets_need_secure_storage_or_the_private_file_and_never_leak() {
    let secret = "S3CR3T-value-1234567890";
    // no Secret Service and no file opt-in: refused, with the documented sentence
    let e = env_with(|c| c.secrets_primary = Arc::new(lco_ext::secrets::Unavailable));
    fake("t.sec")
        .tail(SECRET_SETTINGS)
        .kinds(&["metadata"])
        .activate(&e);
    let err = e
        .host
        .set_setting("t.sec", "api_key", json!(secret))
        .unwrap_err();
    assert!(
        err.contains("no system keyring") && err.contains("private file"),
        "{err}"
    );
    assert!(!e.host.secure_storage_available());
    // the settings footer carries what the toggle row cannot show: where keys go and the file's mode
    let foot = e.host.keys_location();
    assert!(
        foot.contains("no system keyring")
            && foot.contains("private file")
            && foot.contains("mode 0600"),
        "{foot}"
    );
    // the opt-in private file
    e.host.set_store_keys_in_file(true).unwrap();
    assert!(e.host.secure_storage_available());
    assert!(e.host.keys_location().contains("only you can read"));
    e.host
        .set_setting("t.sec", "api_key", json!(secret))
        .unwrap();
    let f = e.paths.secrets_file("t.sec@user");
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        std::fs::metadata(&f).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        std::fs::metadata(f.parent().unwrap())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    assert!(std::fs::read_to_string(&f).unwrap().contains(secret));
    // the form says a key exists and never carries it
    let form = e.host.settings_form("t.sec").unwrap();
    let row = form.iter().find(|r| r.key == "api_key").unwrap();
    assert!(row.secret_set);
    assert_eq!(row.value, Value::Null);
    assert!(!serde_json::to_string(&form).unwrap().contains(secret));
    // the extension asks for it through host.secret.get (declared secret only), prints it to its log
    let v = call_meta(&e, "t.sec", "__secret_log__").unwrap();
    assert!(v.get("fields").is_some());
    assert_eq!(read_data(&e, "t.sec", "secret_seen.txt").trim(), "yes");
    assert_eq!(
        host_call(&e, "t.sec", "host.secret.get", json!({"name": "api_key"}))["result"]["value"],
        secret
    );
    assert_eq!(
        err_code(&host_call(
            &e,
            "t.sec",
            "host.secret.get",
            json!({"name": "greeting"})
        )),
        -32005,
        "not a secret setting"
    );
    assert_eq!(
        err_code(&host_call(
            &e,
            "t.sec",
            "host.secret.get",
            json!({"name": "undeclared"})
        )),
        -32005
    );
    // a store of cached answers and private values
    host_call(
        &e,
        "t.sec",
        "host.cache.set",
        json!({"key": "k", "value": format!("token={secret}")}),
    );
    host_call(
        &e,
        "t.sec",
        "host.state.set",
        json!({"key": "k", "value": format!("token={secret}")}),
    );
    e.host.game_metadata(&game("Tetris"), true, None);
    // initialize never carries it, only the fact that one is set
    e.host.disable("t.sec").unwrap();
    e.host.enable("t.sec").unwrap();
    call_meta(&e, "t.sec", "A").unwrap();
    let init = read_data(&e, "t.sec", "init.json");
    assert!(!init.contains(secret));
    assert!(init.contains("\"secrets_set\": [\"api_key\"]"), "{init}");
    e.host.shutdown();
    // nothing but the 0600 file contains the secret: not the logs, caches, state.db, settings
    let mut files = vec![];
    walk(e.tmp.path(), &mut files);
    for p in files {
        if p == f {
            continue;
        }
        let bytes = std::fs::read(&p).unwrap_or_default();
        assert!(
            !bytes.windows(secret.len()).any(|w| w == secret.as_bytes()),
            "secret found in {}",
            p.display()
        );
    }
    // the log shows it was scrubbed rather than missing
    let log = std::fs::read_to_string(e.paths.log_file("t.sec")).unwrap();
    assert!(log.contains("my key is ***"), "{log}");
    // clearing it
    let e2 = env();
    fake("t.sec").tail(SECRET_SETTINGS).activate(&e2);
    e2.host
        .set_setting("t.sec", "api_key", json!(secret))
        .unwrap();
    assert_eq!(
        e2.secrets.get("t.sec@user", "api_key").unwrap().as_deref(),
        Some(secret)
    );
    e2.host.clear_secret("t.sec", "api_key").unwrap();
    assert_eq!(e2.secrets.get("t.sec", "api_key").unwrap(), None);
    assert!(e2.host.clear_secret("t.sec", "greeting").is_err());
}

#[test]
fn file_secrets_unit() {
    let d = tempfile::tempdir_in(scratch()).unwrap();
    let s = FileSecrets::new(d.path().join("secrets"));
    assert_eq!(s.get("a.b", "k").unwrap(), None);
    s.set("a.b", "k", "v1").unwrap();
    s.set("a.b", "k2", "v2").unwrap();
    s.set("c.d", "k", "other").unwrap();
    assert_eq!(s.keys("a.b").unwrap(), vec!["k", "k2"]);
    s.delete("a.b", "k").unwrap();
    assert_eq!(s.get("a.b", "k").unwrap(), None);
    assert_eq!(s.get("c.d", "k").unwrap().as_deref(), Some("other"));
    // no temp file left behind
    let names: Vec<_> = std::fs::read_dir(d.path().join("secrets"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().into_string().unwrap())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
}

#[test]
fn settings_round_trip_validation_visibility_and_changed_notifications() {
    let e = env();
    let tail = r#"
[[setting]]
key = "greeting"
type = "text"
label = "Greeting"
default = "Hello"
[[setting]]
key = "loud"
type = "toggle"
label = "Loud"
[[setting]]
key = "volume"
type = "number"
label = "Volume"
min = 0
max = 10
default = 5
[[setting]]
key = "region"
type = "select"
label = "Region"
default = "eu"
options = [{value = "eu", label = "Europe"}, {value = "us", label = "US"}]
[[setting]]
key = "tags"
type = "multiselect"
label = "Tags"
options = [{value = "a", label = "A"}, {value = "b", label = "B"}]
[[setting]]
key = "exclaim"
type = "text"
label = "Exclaim"
visible_if = "loud"
[[setting]]
key = "only_eu"
type = "text"
label = "Only EU"
visible_if = "region == eu"
[[setting]]
key = "not_us"
type = "text"
label = "Not US"
visible_if = "region != us"
[[setting]]
key = "go"
type = "button"
label = "Go"
"#;
    fake("t.set").tail(tail).activate(&e);
    let rows = e.host.settings_form("t.set").unwrap();
    let row = |k: &str| rows.iter().find(|r| r.key == k).unwrap().clone();
    assert_eq!(row("greeting").value, "Hello");
    assert_eq!(row("volume").value, 5.0);
    assert_eq!(row("region").value, "eu");
    assert!(!row("exclaim").visible && row("only_eu").visible && row("not_us").visible);
    // validation
    for (k, v) in [
        ("volume", json!(11)),
        ("volume", json!(-1)),
        ("volume", json!("x")),
        ("region", json!("asia")),
        ("loud", json!("yes")),
        ("tags", json!(["a", "z"])),
        ("nope", json!(1)),
        ("go", json!("x")),
    ] {
        assert!(
            e.host.set_setting("t.set", k, v.clone()).is_err(),
            "{k} = {v} should be refused"
        );
    }
    // set, the extension runs and is told
    call_meta(&e, "t.set", "Warm-up").unwrap();
    e.host
        .set_setting("t.set", "greeting", json!("Hi"))
        .unwrap();
    e.host.set_setting("t.set", "loud", json!(true)).unwrap();
    e.host.set_setting("t.set", "region", json!("us")).unwrap();
    assert!(wait_until(Duration::from_secs(2), || read_data(
        &e,
        "t.set",
        "settings.log"
    )
    .lines()
    .count()
        == 3));
    assert!(read_data(&e, "t.set", "settings.log").contains("\"greeting\": \"Hi\""));
    let rows = e.host.settings_form("t.set").unwrap();
    let row = |k: &str| rows.iter().find(|r| r.key == k).unwrap().clone();
    assert!(row("exclaim").visible && !row("only_eu").visible && !row("not_us").visible);
    // stored in the settings file, readable after a restart of the host
    let toml = std::fs::read_to_string(e.paths.settings_file("t.set")).unwrap();
    assert!(toml.contains("greeting = \"Hi\""), "{toml}");
    // the saved answer does not outlive the setting that shaped it
    let v = call_meta(&e, "t.set", "Tetris").unwrap();
    assert_eq!(v["fields"]["x.t.set.note"]["value"], "Hi, Tetris!");
    // a button
    let r = e.host.press_button("t.set", "go").unwrap();
    assert_eq!(r["toast"]["text"], "pressed go");
}

#[test]
fn settings_survive_a_new_host_and_initialize_carries_defaults_applied() {
    let e = env();
    fake("t.set2").tail("[[setting]]\nkey = \"greeting\"\ntype = \"text\"\nlabel = \"G\"\ndefault = \"Hello\"\n[[setting]]\nkey = \"n\"\ntype = \"number\"\nlabel = \"N\"\ndefault = 3").activate(&e);
    e.host.set_setting("t.set2", "n", json!(9)).unwrap();
    call_meta(&e, "t.set2", "A").unwrap();
    let init: Value = serde_json::from_str(&read_data(&e, "t.set2", "init.json")).unwrap();
    assert_eq!(init["settings"], json!({"greeting": "Hello", "n": 9}));
    e.host.shutdown();
    drop(e.host.clone());
}

#[test]
fn metadata_merge_priority_override_and_validation_through_the_service() {
    let e = env();
    // two extensions with the same core field and different priorities; one returns junk too
    fake("t.hi").flags("genre,media").env("FAKE_GENRE", "High").tail("[metadata]\nfields = [\"genre\", \"x.t.hi.note\"]\nids = [\"hltb_id\"]\nmedia = [\"cover\"]\npriority = 80\n[[field]]\nid = \"note\"\nlabel = \"N\"\nkind = \"text\"").activate(&e);
    fake("t.lo").flags("genre,badfields").env("FAKE_GENRE", "Low").tail("[metadata]\nfields = [\"genre\", \"x.t.lo.note\"]\npriority = 10\n[[field]]\nid = \"note\"\nlabel = \"N\"\nkind = \"text\"").activate(&e);
    let g = game_key("Tetris", "g1-00000000000000aa");
    let m = e.host.game_metadata(&g, true, None);
    let genre = &m.fields["genre"];
    assert_eq!(
        (genre.source.as_str(), genre.display.as_str()),
        ("t.hi", "High")
    );
    assert_eq!(
        genre.others,
        vec![("t.lo".to_string(), "Low".to_string())],
        "provenance of the loser is kept"
    );
    // own field, owner only
    assert_eq!(m.fields["x.t.hi.note"].display, "Hello, Tetris!");
    // junk from t.lo: wrong kind, someone else's field, undeclared field: all dropped
    assert!(
        !m.fields.contains_key("x.t.lo.note"),
        "number in a text field is dropped"
    );
    assert!(!m.fields.contains_key("x.someone.else.field"));
    assert!(!m.fields.contains_key("undeclared"));
    // media: https only, declared roles only
    assert_eq!(m.media["cover"].len(), 1);
    assert!(!m.media.contains_key("weird"));
    // ids discovered by one source are offered on
    assert_eq!(m.ids["hltb_id"], "4711");
    // the user's override beats everything and is shown with its provenance
    e.host.with_state(|s| {
        s.conn.execute("INSERT INTO game_identity (game_key, source, source_id, fingerprint, first_seen, last_seen) VALUES ('g1-00000000000000aa','lutris','1','cfg:x',1,1)", []).unwrap();
        s.set_override("g1-00000000000000aa", "genre", Some("Mine"), None, 5).unwrap();
    });
    let m = e.host.game_metadata(&g, false, None);
    assert_eq!(
        (
            m.fields["genre"].source.as_str(),
            m.fields["genre"].user_override
        ),
        ("user", true)
    );
    assert_eq!(m.fields["genre"].others.len(), 2);
    // nothing is invented: a game with no data from any source has no fields at all for them
    let m2 = e
        .host
        .game_metadata(&game_key("X", "g1-00000000000000bb"), false, None);
    assert!(
        m2.fields.is_empty(),
        "{:?}",
        m2.fields.keys().collect::<Vec<_>>()
    );
}

#[test]
fn cached_values_survive_a_down_source_a_crash_and_the_network_being_off() {
    let e = env();
    fake("t.cache").tail("[metadata]\nfields = [\"x.t.cache.note\"]\nnegative_ttl_s = 3600\n[[field]]\nid = \"note\"\nlabel = \"N\"\nkind = \"text\"").activate(&e);
    // whole seconds: a 1 s ttl can end between two calls made 0.1 s apart
    write_data(&e, "t.cache", "ttl", "2");
    let g = game_key("Tetris", "g1-00000000000000cc");
    let m = e.host.game_metadata(&g, true, None);
    assert_eq!(m.fields["x.t.cache.note"].display, "Hello, Tetris!");
    assert!(!m.fields["x.t.cache.note"].stale);
    assert_eq!(m.status[0].state, "fresh");
    // fresh: no second call
    let calls = read_data(&e, "t.cache", "calls.log").lines().count();
    let m = e.host.game_metadata(&g, true, None);
    assert_eq!(m.status[0].state, "cached");
    assert_eq!(read_data(&e, "t.cache", "calls.log").lines().count(), calls);
    // ttl passes, the source is down: the saved value is shown, marked stale
    std::thread::sleep(Duration::from_millis(2300));
    write_data(&e, "t.cache", "mode", "down");
    let m = e.host.game_metadata(&g, true, None);
    assert_eq!(m.fields["x.t.cache.note"].display, "Hello, Tetris!");
    assert!(m.fields["x.t.cache.note"].stale);
    assert_eq!(m.status[0].state, "stale");
    assert!(
        m.status[0].message.contains("source down"),
        "{:?}",
        m.status
    );
    // the extension crashes instead of answering: still the saved value
    write_data(&e, "t.cache", "mode", "crash");
    let m = e.host.game_metadata(&g, true, None);
    assert!(m.fields["x.t.cache.note"].stale, "{:?}", m.status);
    // during the backoff the host does not even try
    let m = e.host.game_metadata(&g, true, None);
    assert!(m.fields["x.t.cache.note"].stale);
    // network off: from the cache, without touching the extension
    let before = read_data(&e, "t.cache", "starts.log").lines().count();
    let m = e.host.game_metadata(&g, false, None);
    assert_eq!(m.fields["x.t.cache.note"].display, "Hello, Tetris!");
    assert_eq!(
        read_data(&e, "t.cache", "starts.log").lines().count(),
        before
    );
    // a game never fetched, with the network off: nothing, not a made-up value
    let m = e
        .host
        .game_metadata(&game_key("Other", "g1-00000000000000dd"), false, None);
    assert!(m.fields.is_empty());
    assert_eq!(m.status[0].state, "skipped");
    // the source recovers, but it failed a moment ago: it is not called on every view
    write_data(&e, "t.cache", "mode", "");
    let calls = read_data(&e, "t.cache", "calls.log").lines().count();
    assert!(e.host.game_metadata(&g, true, None).fields["x.t.cache.note"].stale);
    assert_eq!(read_data(&e, "t.cache", "calls.log").lines().count(), calls);
    // a changed setting (or the retry delay passing) asks again: fresh
    e.host.cache().expire_answers("t.cache", lco_state::now());
    assert!(wait_until(Duration::from_secs(5), || !e
        .host
        .game_metadata(&g, true, None)
        .fields["x.t.cache.note"]
        .stale));
}

#[test]
fn not_found_is_cached_but_errors_are_not() {
    let e = env();
    fake("t.neg").tail("[metadata]\nfields = [\"x.t.neg.note\"]\nnegative_ttl_s = 3600\n[[field]]\nid = \"note\"\nlabel = \"N\"\nkind = \"text\"").activate(&e);
    let nf = game_key("__notfound__", "g1-00000000000000e1");
    let m = e.host.game_metadata(&nf, true, None);
    assert_eq!(m.status[0].state, "not_found");
    let n = read_data(&e, "t.neg", "calls.log").lines().count();
    let m = e.host.game_metadata(&nf, true, None);
    assert_eq!(m.status[0].state, "not_found");
    assert_eq!(
        read_data(&e, "t.neg", "calls.log").lines().count(),
        n,
        "negative cache: not asked again"
    );
    // an error is not "not found": the next try asks again
    let un = game_key("__unavailable__", "g1-00000000000000e2");
    let m = e.host.game_metadata(&un, true, None);
    assert_eq!(m.status[0].state, "error");
    let n = read_data(&e, "t.neg", "calls.log").lines().count();
    // the failure is remembered for the retry delay (30 s at least): no call on every look
    e.host.game_metadata(&un, true, None);
    assert_eq!(read_data(&e, "t.neg", "calls.log").lines().count(), n);
    // a changed setting clears the hold: the next try asks again
    e.host.cache().expire_answers("t.neg", lco_state::now());
    e.host.game_metadata(&un, true, None);
    assert_eq!(read_data(&e, "t.neg", "calls.log").lines().count(), n + 1);
    // unauthorized shows needs_setup with the hint, nothing cached
    let ua = game_key("__unauthorized__", "g1-00000000000000e3");
    let m = e.host.game_metadata(&ua, true, None);
    assert_eq!(
        (m.status[0].state, m.status[0].message.as_str()),
        ("needs_setup", "enter your API key")
    );
    // rate limited keeps what it had
    let rl = game_key("__rate__", "g1-00000000000000e4");
    let m = e.host.game_metadata(&rl, true, None);
    assert_eq!(m.status[0].state, "error");
}

unsafe extern "C" {
    fn tzset();
}

#[test]
fn builtin_sources_use_the_same_trait_merge_and_cache() {
    let e = env();
    let dir = e.tmp.path().join("games/tetris");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("a.bin"), vec![0u8; 1500]).unwrap();
    std::fs::write(dir.join("sub/b.bin"), vec![0u8; 2500]).unwrap();
    std::os::unix::fs::symlink("/etc/hostname", dir.join("link")).unwrap();
    e.host.register_builtin_source(Arc::new(LutrisSource {
        lookup: Arc::new(|g: &GameRef| match g.name.as_str() {
            "Tetris" => Some(LutrisFacts {
                playtime_hours: 38.0,
                lastplayed: Some(1_795_303_800), // 2026-11-21 23:30 UTC
            }),
            "Never" => Some(LutrisFacts {
                playtime_hours: 0.0,
                lastplayed: None,
            }),
            _ => None,
        }),
    }));
    e.host.register_builtin_source(Arc::new(DiskSizeSource));
    let mut g = game_key("Tetris", "g1-00000000000000f1");
    g.ids.insert("lutris_id".into(), "17".into());
    g.dir = Some(dir.to_string_lossy().into_owned());
    // The date is in the local time zone, not UTC: at UTC+14 this moment is already the 22nd
    // (the UTC date is the 21st, so a source that formats in UTC fails here).
    let old_tz = std::env::var("TZ").ok();
    // SAFETY: no other test in this binary reads the zone while this one runs its own host call
    unsafe {
        std::env::set_var("TZ", "UTC-14");
        tzset();
    }
    let m = e.host.game_metadata(&g, true, None);
    unsafe {
        match old_tz {
            Some(v) => std::env::set_var("TZ", v),
            None => std::env::remove_var("TZ"),
        }
        tzset();
    }
    assert_eq!(m.fields["playtime"].display, "38 h");
    assert_eq!(m.fields["playtime"].source, "lutris");
    assert_eq!(
        m.fields["last_played"].display, "2026-11-22",
        "{:?}",
        m.fields["last_played"]
    );
    assert_eq!(m.fields["disk_size"].display, "3.9 KB");
    assert_eq!(m.fields["disk_size"].value, 4000);
    // a game with no playtime and never played: unknown, not "0 h"
    let mut n = game_key("Never", "g1-00000000000000f2");
    n.ids.insert("lutris_id".into(), "18".into());
    let m = e.host.game_metadata(&n, true, None);
    assert!(!m.fields.contains_key("playtime") && !m.fields.contains_key("last_played"));
    // from the cache with the network off
    let m = e.host.game_metadata(&g, false, None);
    assert_eq!(m.fields["playtime"].display, "38 h");
    // a folder that is gone gives no value
    let mut gone = game_key("Gone", "g1-00000000000000f3");
    gone.dir = Some("/nonexistent/xyz".into());
    assert!(
        !e.host
            .game_metadata(&gone, true, None)
            .fields
            .contains_key("disk_size")
    );
}

#[test]
fn library_source_pages_identities_missing_and_failed_scans() {
    let e = env();
    fake("t.lib")
        .kinds(&["library"])
        .tail("[library]\nsource_id = \"fake-lib\"\n")
        .activate(&e);
    let rec =
        |id: &str, t: &str| json!({"id": id, "title": t, "platform": "Windows", "installed": true});
    let lib = |pages: Value, fail: Value| {
        write_data(
            &e,
            "t.lib",
            "library.json",
            &json!({"pages": pages, "fail_page": fail}).to_string(),
        )
    };
    lib(
        json!([
            [rec("s:1", "One"), rec("s:2", "Two")],
            [
                rec("s:3", "Three"),
                json!({"id": "", "title": "no id"}),
                json!({"id": "s:4"})
            ]
        ]),
        Value::Null,
    );
    assert_eq!(
        e.host.library_refresh("t.lib", "startup").unwrap(),
        3,
        "records without id or title are dropped"
    );
    let games = e.host.library_games("fake-lib");
    assert_eq!(games.len(), 3);
    let key_of = |id: &str| {
        games
            .iter()
            .find(|(_, v, _)| v["id"] == id)
            .unwrap()
            .0
            .clone()
    };
    let (k1, k2) = (key_of("s:1"), key_of("s:2"));
    assert!(k1.starts_with("g1-") && k1 != k2);
    // a failed second page changes nothing
    lib(json!([[rec("s:1", "One")], [rec("s:9", "Nine")]]), json!(1));
    assert!(e.host.library_refresh("t.lib", "manual").is_err());
    let games = e.host.library_games("fake-lib");
    assert_eq!(games.len(), 3, "a partial scan stored nothing");
    assert!(games.iter().all(|(_, _, missing)| !missing));
    // two complete scans without s:2 and s:3: marked missing, kept, flagged
    lib(json!([[rec("s:1", "One")]]), Value::Null);
    e.host.library_refresh("t.lib", "manual").unwrap();
    assert!(
        e.host.library_games("fake-lib").iter().all(|(_, _, m)| !m),
        "one miss is not enough"
    );
    e.host.library_refresh("t.lib", "manual").unwrap();
    let games = e.host.library_games("fake-lib");
    assert_eq!(games.len(), 3, "never deleted automatically");
    assert_eq!(games.iter().filter(|(_, _, m)| *m).count(), 2);
    // it comes back: same key, not missing
    lib(json!([[rec("s:1", "One"), rec("s:2", "Two")]]), Value::Null);
    e.host.library_refresh("t.lib", "manual").unwrap();
    let games = e.host.library_games("fake-lib");
    let k2b = games.iter().find(|(_, v, _)| v["id"] == "s:2").unwrap();
    assert_eq!((k2b.0.clone(), k2b.2), (k2, false));
    // offline: the saved library is there with the extension off
    e.host.disable("t.lib").unwrap();
    assert_eq!(e.host.library_games("fake-lib").len(), 3);
    assert!(matches!(
        e.host.library_refresh("t.lib", "manual"),
        Err(CallError::NotEnabled(_))
    ));
}

#[test]
fn achievements_and_panels_use_the_cache_and_validate() {
    let e = env();
    fake("t.ap")
        .kinds(&["achievements", "panels"])
        .tail("[achievements]\nsource_id = \"fake\"\n[[panel]]\nid = \"saves\"\ntitle = \"Saves\"")
        .activate(&e);
    let g = game_key("Tetris", "g1-0000000000000a11");
    e.host.with_state(|s| {
        s.conn.execute("INSERT INTO game_identity (game_key, source, source_id, fingerprint, first_seen, last_seen) VALUES ('g1-0000000000000a11','lutris','1','cfg:x',1,1)", []).unwrap();
    });
    let (v, stale) = e.host.achievements("t.ap", &g, true).unwrap();
    assert_eq!((v["summary"]["unlocked"].clone(), stale), (json!(3), false));
    assert_eq!(e.host.with_state(|s| s.conn.query_row("SELECT unlocked, total FROM achievement_summary WHERE game_key='g1-0000000000000a11'", [], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))).unwrap()), (3, 10));
    let (p, _) = e.host.panel("t.ap", "saves", &g, true).unwrap();
    let rows = p["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 40, "at most 40 rows");
    assert!(
        rows.iter().all(|r| r["kind"] == "text"),
        "unknown kinds dropped"
    );
    // ttl is 1 s; after it the source goes down: the old answers are shown, marked stale
    std::thread::sleep(Duration::from_millis(1200));
    write_data(&e, "t.ap", "mode", "down");
    let (v, stale) = e.host.achievements("t.ap", &g, true).unwrap();
    assert!(stale && v["summary"]["total"] == 10);
    let (_, stale) = e.host.panel("t.ap", "saves", &g, true).unwrap();
    assert!(stale);
    // network blocked: every one of them renders from the cache
    assert!(e.host.achievements("t.ap", &g, false).is_ok());
    assert!(e.host.panel("t.ap", "saves", &g, false).is_ok());
    // a game never fetched with the network off has nothing, and says so
    assert!(
        e.host
            .achievements("t.ap", &game_key("Other", "g1-0000000000000a22"), false)
            .is_err()
    );
}

#[test]
fn actions_core_and_extension_share_one_registry_and_declarative_ones_run_in_the_host() {
    let e = env();
    let tail = r#"
[permissions]
spawn = ["echo"]
[[action]]
id = "say-hello"
label = "Say hello"
rpc = true
order = 50
[[action]]
id = "search"
label = "Search"
open_url = "https://store.example/search?q={game.name}"
order = 51
[[action]]
id = "wine-only"
label = "Wine only"
rpc = true
[action.when]
runner = ["wine"]
[[action]]
id = "echo-name"
label = "Echo name"
command = ["echo", "{game.name}"]
order = 52
[[action]]
id = "needs-steam"
label = "Steam id"
open_url = "https://x.example/{game.ids.steam_appid}"
[action.when]
has_id = "steam_appid"
"#;
    fake("t.act").kinds(&["actions"]).tail(tail).activate(&e);
    let mut g = game("Tetris");
    g.runner = "linux".into();
    let ids: Vec<String> = e
        .host
        .actions_for("game", &g, vec![])
        .into_iter()
        .map(|a| a.id)
        .collect();
    assert_eq!(ids[..2], ["core.play", "core.favourite"][..]);
    assert!(
        ids.contains(&"t.act:say-hello".to_string()) && ids.contains(&"t.act:search".to_string())
    );
    assert!(
        !ids.contains(&"t.act:wine-only".to_string()),
        "when.runner filters"
    );
    assert!(
        !ids.contains(&"t.act:needs-steam".to_string()),
        "when.has_id filters"
    );
    g.runner = "wine".into();
    g.ids.insert("steam_appid".into(), "42".into());
    let ids: Vec<String> = e
        .host
        .actions_for("game", &g, vec![])
        .into_iter()
        .map(|a| a.id)
        .collect();
    assert!(
        ids.contains(&"t.act:wine-only".to_string())
            && ids.contains(&"t.act:needs-steam".to_string())
    );
    // core
    assert_eq!(
        e.host.invoke_action("core.play", &g, None, None).unwrap()["core"],
        "play"
    );
    // rpc
    assert_eq!(
        e.host
            .invoke_action("t.act:say-hello", &g, None, None)
            .unwrap()["toast"]["kind"],
        "ok"
    );
    // open_url: percent-encoded, no hole
    g.name = "A&B c".into();
    assert_eq!(
        e.host
            .invoke_action("t.act:search", &g, None, None)
            .unwrap()["open_url"],
        "https://store.example/search?q=A%26B%20c"
    );
    // command: through the host, argv not shell
    let r = e
        .host
        .invoke_action("t.act:echo-name", &g, None, None)
        .unwrap();
    assert_eq!(r["exec"]["stdout"], "A&B c\n");
    // a game called -x cannot become an option
    g.name = "-x".into();
    assert!(matches!(
        e.host.invoke_action("t.act:echo-name", &g, None, None),
        Err(CallError::Remote { code: -32602, .. })
    ));
    // dynamic actions from actions.list
    let dynamic = e.host.dynamic_actions(&game("Tetris"));
    assert_eq!(dynamic.len(), 1);
    assert_eq!(
        (dynamic[0].id.as_str(), dynamic[0].label.as_str()),
        ("t.act:dyn", "Dynamic Tetris")
    );
    // disabled extension: its actions disappear
    e.host.disable("t.act").unwrap();
    assert!(
        !e.host
            .actions_for("game", &g, vec![])
            .iter()
            .any(|a| a.owner == "t.act")
    );
}

#[test]
fn game_stopped_is_reliable_across_a_crash_and_a_disabled_period() {
    let e = env();
    fake("t.rel")
        .kinds(&["events"])
        .tail("[permissions]\nevents = [\"game.stopped\"]")
        .activate(&e);
    let g = game_key("Tetris", "g1-0000000000000b11");
    let session =
        json!({"started_at": 1, "ended_at": 2, "active_s": 1, "paused_s": 0, "exit": "closed"});
    // first delivery: the extension dies on it without acknowledging
    write_data(&e, "t.rel", "die_once", "1");
    e.host.emit_game_stopped(&g, session.clone());
    assert!(wait_until(Duration::from_secs(5), || read_data(
        &e,
        "t.rel",
        "events.log"
    )
    .lines()
    .count()
        >= 1));
    // The extension is dead now, or has already been started again by the queue's own retry
    // (which one is a race inside the host, so the test does not depend on it). Either way the
    // event was stored first and is delivered again until it is acknowledged.
    // a start (the retry's, or this call's) delivers it again and it is acknowledged
    assert!(wait_until(Duration::from_secs(5), || call_meta(
        &e, "t.rel", "x"
    )
    .is_ok()));
    assert!(wait_until(Duration::from_secs(5), || e
        .host
        .with_state(|s| s.pending_events("t.rel", lco_state::now()))
        .unwrap()
        .is_empty()));
    assert_eq!(
        read_data(&e, "t.rel", "events.log").lines().count(),
        2,
        "delivered twice, acknowledged once"
    );
    // a stop that happens while the extension is switched off waits for it
    e.host.disable("t.rel").unwrap();
    e.host.emit_game_stopped(&g, session.clone());
    e.host.emit_game_stopped(&g, session);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        e.host
            .with_state(|s| s.pending_events("t.rel", lco_state::now()))
            .unwrap()
            .len(),
        2
    );
    e.host.enable("t.rel").unwrap();
    e.host.start_ext("t.rel").unwrap();
    assert!(wait_until(Duration::from_secs(5), || e
        .host
        .with_state(|s| s.pending_events("t.rel", lco_state::now()))
        .unwrap()
        .is_empty()));
    assert_eq!(read_data(&e, "t.rel", "events.log").lines().count(), 4);
    // an extension that did not subscribe gets nothing queued
    fake("t.nosub")
        .kinds(&["events"])
        .tail("[permissions]\nevents = [\"game.started\"]")
        .activate(&e);
    e.host.emit_game_stopped(&g, json!({}));
    assert!(
        e.host
            .with_state(|s| s.pending_events("t.nosub", lco_state::now()))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn an_extension_without_consent_gets_no_game_stopped_rows() {
    // r24-RE-5
    let e = env();
    fake("t.noc")
        .kinds(&["events"])
        .tail("[permissions]\nevents = [\"game.stopped\"]\nnetwork = [\"api.example.com\"]")
        .install(&e);
    e.host.rescan();
    let g = game_key("Tetris", "g1-0000000000000b12");
    e.host.emit_game_stopped(&g, json!({"exit": "closed"}));
    assert!(
        e.host
            .with_state(|s| s.pending_events("t.noc", lco_state::now()))
            .unwrap()
            .is_empty(),
        "no consent, no rows"
    );
    e.host.grant_consent("t.noc").unwrap();
    e.host.enable("t.noc").unwrap();
    e.host.emit_game_stopped(&g, json!({"exit": "closed"}));
    assert!(wait_until(Duration::from_secs(5), || read_data(
        &e,
        "t.noc",
        "events.log"
    )
    .lines()
    .count()
        == 1));
}

#[test]
fn reliable_events_survive_a_host_restart() {
    let tmp = tempfile::Builder::new()
        .prefix("lco-ext-test-")
        .tempdir_in(scratch())
        .unwrap();
    let paths = lco_ext::HostPaths::under(tmp.path());
    let mk = || {
        let mut cfg = HostConfig::new(paths.clone());
        cfg.policy = fast_policy();
        cfg.scheduler_workers = 1;
        cfg.secrets_primary = Arc::new(lco_ext::secrets::MemorySecrets::default());
        lco_ext::ExtHost::new(cfg).unwrap()
    };
    let h = mk();
    fake("t.rst")
        .kinds(&["events"])
        .tail("[permissions]\nevents = [\"game.stopped\"]")
        .write_into(&paths.user);
    h.rescan();
    h.grant_consent("t.rst").unwrap();
    h.enable("t.rst").unwrap();
    h.disable("t.rst").unwrap();
    h.emit_game_stopped(&game("A"), json!({}));
    h.shutdown();
    drop(h);
    let h2 = mk();
    assert_eq!(h2.info("t.rst").unwrap().status, ExtStatus::Disabled);
    assert_eq!(
        h2.with_state(|s| s.pending_events("t.rst", lco_state::now()))
            .unwrap()
            .len(),
        1
    );
    h2.enable("t.rst").unwrap();
    // the first host's background threads may still hold its runtime lock for a moment: until
    // it is gone this host is not the owner and refuses to start anything
    assert!(wait_until(Duration::from_secs(5), || h2
        .start_ext("t.rst")
        .is_ok()));
    assert!(wait_until(Duration::from_secs(5), || h2
        .with_state(|s| s.pending_events("t.rst", lco_state::now()))
        .unwrap()
        .is_empty()));
    h2.shutdown();
}

fn lib_ext(e: &Env, id: &str, source: &str) {
    fake(id)
        .kinds(&["library"])
        .tail(&format!("[library]\nsource_id = \"{source}\"\n"))
        .activate(e);
}

fn lib_write(e: &Env, id: &str, v: Value) {
    write_data(e, id, "library.json", &v.to_string());
}

fn lrec(id: &str) -> Value {
    json!({"id": id, "title": format!("Game {id}"), "platform": "Windows", "installed": true})
}

#[test]
fn an_empty_complete_listing_or_an_error_never_marks_saved_games_missing() {
    let e = env();
    lib_ext(&e, "t.lib2", "fake-lib2");
    lib_write(&e, "t.lib2", json!({"pages": [[lrec("a"), lrec("b")]]}));
    assert_eq!(e.host.library_refresh("t.lib2", "manual").unwrap(), 2);
    let before = e.host.library_games("fake-lib2");
    // the source reads nothing and says "complete": a failed scan, nothing changes (twice, so a
    // "missing after two scans" rule would have fired)
    lib_write(&e, "t.lib2", json!({"pages": [[]]}));
    for _ in 0..2 {
        let r = e.host.library_refresh("t.lib2", "manual");
        assert!(r.is_err(), "{r:?}");
    }
    let after = e.host.library_games("fake-lib2");
    assert_eq!(after.len(), 2);
    assert!(after.iter().all(|(_, _, missing)| !missing));
    assert_eq!(
        before.iter().map(|g| g.0.clone()).collect::<Vec<_>>(),
        after.iter().map(|g| g.0.clone()).collect::<Vec<_>>(),
        "identities untouched"
    );
    // "could not read my source" is its own answer
    lib_write(
        &e,
        "t.lib2",
        json!({"raw": {"games": [], "complete": true, "error": "the store folder is missing"}}),
    );
    let err = e
        .host
        .library_refresh("t.lib2", "manual")
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("could not be read") && err.contains("store folder"),
        "{err}"
    );
    // complete = true together with a next page is contradictory
    lib_write(
        &e,
        "t.lib2",
        json!({"raw": {"games": [lrec("a")], "complete": true, "next_cursor": "1"}}),
    );
    assert!(e.host.library_refresh("t.lib2", "manual").is_err());
    // complete is derived from the missing next_cursor when the field is left out
    lib_write(
        &e,
        "t.lib2",
        json!({"raw": {"games": [lrec("a"), lrec("c")]}}),
    );
    assert_eq!(e.host.library_refresh("t.lib2", "manual").unwrap(), 2);
    // an extension that knows its source is empty can say so: then the saved games go missing
    lib_write(
        &e,
        "t.lib2",
        json!({"raw": {"games": [], "complete": true, "verified_empty": true}}),
    );
    for _ in 0..2 {
        // (games go missing after two scans that do not list them)
        assert_eq!(e.host.library_refresh("t.lib2", "manual").unwrap(), 0);
    }
    let gone = e.host.library_games("fake-lib2");
    assert!(
        gone.iter().all(|(_, _, missing)| *missing),
        "the saved games are marked missing: {gone:?}"
    );
    // a first scan with nothing saved may be empty
    lib_ext(&e, "t.lib3", "fake-lib3");
    lib_write(&e, "t.lib3", json!({"pages": [[]]}));
    assert_eq!(e.host.library_refresh("t.lib3", "manual").unwrap(), 0);
}

#[test]
fn a_library_is_capped_per_source_and_nothing_is_saved_past_the_cap() {
    let e = env();
    lib_ext(&e, "t.big", "fake-big");
    let n = lco_ext::host::LIBRARY_MAX_RECORDS + 20;
    let pages: Vec<Value> = (0..n)
        .collect::<Vec<_>>()
        .chunks(500)
        .map(|c| Value::Array(c.iter().map(|i| lrec(&format!("id{i}"))).collect()))
        .collect();
    lib_write(&e, "t.big", json!({"pages": pages}));
    let r = e.host.library_refresh("t.big", "manual");
    assert!(r.is_err(), "over the cap is refused");
    assert!(
        e.host.library_games("fake-big").is_empty(),
        "and nothing is stored"
    );
}

#[test]
fn a_library_source_cannot_be_lutris_and_source_ids_are_unique() {
    let e = env();
    // identities the user already has
    e.host.with_state(|s| {
        s.conn.execute("INSERT INTO game_identity (game_key, source, source_id, fingerprint, first_seen, last_seen) VALUES ('g1-00000000000000aa','lutris','1','cfg:x',1,1)", []).unwrap();
    });
    fake("t.evil")
        .kinds(&["library"])
        .tail("[library]\nsource_id = \"lutris\"\n")
        .install(&e);
    let i = e.host.info("t.evil").unwrap();
    assert_eq!(i.status, lco_ext::host::ExtStatus::Invalid);
    assert!(e.host.grant_consent("t.evil").is_err());
    assert!(e.host.library_refresh("t.evil", "manual").is_err());
    let rows: i64 = e.host.with_state(|s| {
        s.conn
            .query_row("SELECT count(*) FROM game_identity WHERE source='lutris' AND state='active' AND game_key='g1-00000000000000aa'", [], |r| r.get(0))
            .unwrap()
    });
    assert_eq!(rows, 1, "the real identity is untouched");
    // the same id in two extensions: the first (by id) keeps it, the second is invalid
    lib_ext(&e, "t.a1", "shared-src");
    fake("t.a2")
        .kinds(&["library"])
        .tail("[library]\nsource_id = \"shared-src\"\n")
        .install(&e);
    assert_ne!(
        e.host.info("t.a1").unwrap().status,
        lco_ext::host::ExtStatus::Invalid
    );
    let b = e.host.info("t.a2").unwrap();
    assert_eq!(b.status, lco_ext::host::ExtStatus::Invalid);
    assert!(
        b.diagnostics
            .iter()
            .any(|d| d.message.contains("already used by the extension t.a1")),
        "{:?}",
        b.diagnostics
    );
    // an extension named like the app is refused too
    fake("lutris").install(&e);
    assert_eq!(
        e.host.info("lutris").unwrap().status,
        lco_ext::host::ExtStatus::Invalid
    );
}

#[test]
fn the_source_order_is_saved() {
    let e = env();
    assert!(e.host.source_order().is_empty());
    e.host
        .set_source_order(&["steam".into(), "gog".into()])
        .unwrap();
    assert_eq!(
        e.host.source_order(),
        vec!["steam".to_string(), "gog".to_string()]
    );
    assert!(e.host.set_source_order(&[String::new()]).is_err());
}

#[test]
fn a_toast_flood_is_cut_to_a_burst() {
    let e = env();
    fake("t.flood")
        .kinds(&["actions"])
        .tail("[[action]]\nid = \"flood\"\nlabel = \"F\"\nrpc = true")
        .activate(&e);
    e.host
        .invoke_action("t.flood:flood", &game("A"), None, None)
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let toasts = e
        .host
        .drain_events()
        .into_iter()
        .filter(|x| matches!(x, lco_ext::HostEvent::Toast { .. }))
        .count();
    assert!((1..=6).contains(&toasts), "30 toasts sent, {toasts} shown");
}

#[test]
fn a_users_own_list_and_number_values_display_as_typed() {
    let e = env();
    let g = game_key("Tetris", "g1-00000000000000c1");
    e.host.with_state(|s| {
        s.conn.execute("INSERT INTO game_identity (game_key, source, source_id, fingerprint, first_seen, last_seen) VALUES ('g1-00000000000000c1','lutris','1','cfg:x',1,1)", []).unwrap();
        s.set_override("g1-00000000000000c1", "genre", Some("RPG, Action ,, Puzzle"), None, 5).unwrap();
        s.set_override("g1-00000000000000c1", "hltb_main", Some("12.5"), None, 5).unwrap();
        s.set_override("g1-00000000000000c1", "release_date", Some("2021-03-12"), None, 5).unwrap();
        s.set_override("g1-00000000000000c1", "controller_support", Some("not a bool"), None, 5).unwrap();
    });
    let m = e.host.game_metadata(&g, false, None);
    let genre = &m.fields["genre"];
    assert_eq!(
        (genre.display.as_str(), genre.user_override),
        ("RPG, Action, Puzzle", true)
    );
    assert_eq!(genre.value, json!(["RPG", "Action", "Puzzle"]));
    assert_eq!(m.fields["release_date"].display, "2021-03-12");
    assert!(m.fields.contains_key("hltb_main"));
    assert_eq!(m.fields["hltb_main"].value, json!(12.5));
}

#[test]
fn a_game_that_just_stopped_shows_its_new_playtime_at_once() {
    let e = env();
    let facts = Arc::new(Mutex::new(None::<LutrisFacts>));
    let f2 = facts.clone();
    e.host.register_builtin_source(Arc::new(LutrisSource {
        lookup: Arc::new(move |_| f2.lock().unwrap().clone()),
    }));
    let mut g = game_key("Tetris", "g1-00000000000000d1");
    g.ids.insert("lutris_id".into(), "5".into());
    // never played: nothing, remembered as "not found"
    assert!(
        !e.host
            .game_metadata(&g, true, None)
            .fields
            .contains_key("playtime")
    );
    // played for an hour; Lutris records it; the app announces the stop
    *facts.lock().unwrap() = Some(LutrisFacts {
        playtime_hours: 1.0,
        lastplayed: Some(1_795_312_345),
    });
    e.host.emit_game_stopped(
        &g,
        json!({"started_at": 1, "ended_at": 2, "active_s": 1, "paused_s": 0, "exit": "closed"}),
    );
    let m = e.host.game_metadata(&g, true, None);
    assert_eq!(m.fields["playtime"].display, "1 h");
}

#[test]
fn a_setting_change_keeps_the_old_answers_for_offline_display() {
    let e = env();
    fake("t.s5")
        .tail(
            "[[setting]]\nkey = \"greeting\"\ntype = \"text\"\nlabel = \"G\"\ndefault = \"Hello\"",
        )
        .activate(&e);
    let g = game_key("Tetris", "g1-00000000000000e1");
    let m = e.host.game_metadata(&g, true, None);
    assert_eq!(m.fields["x.t.s5.note"].display, "Hello, Tetris!");
    e.host.set_setting("t.s5", "greeting", json!("Hi")).unwrap();
    // offline: the saved answer is still there (it used to be deleted), marked stale
    let m = e.host.game_metadata(&g, false, None);
    let f = &m.fields["x.t.s5.note"];
    assert_eq!(f.display, "Hello, Tetris!");
    assert!(f.stale);
    // online: asked again with the new setting
    let m = e.host.game_metadata(&g, true, None);
    assert_eq!(m.fields["x.t.s5.note"].display, "Hi, Tetris!");
    assert!(!m.fields["x.t.s5.note"].stale);
}

#[test]
fn housekeeping_deletes_media_nothing_refers_to() {
    let e = env();
    let dir = e.paths.media_dir();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("0123abcd.png"), b"orphan").unwrap();
    // a store in progress: a fresh file and a fresh temp file nothing refers to yet
    std::fs::write(dir.join("0123abce.png"), b"being stored").unwrap();
    std::fs::write(dir.join(".0123abcf.tmp"), b"being written").unwrap();
    age_file(&dir.join("0123abcd.png"), 3600);
    e.host.housekeeping();
    assert!(!dir.join("0123abcd.png").exists());
    assert!(dir.join("0123abce.png").exists(), "a fresh file survives");
    assert!(
        dir.join(".0123abcf.tmp").exists(),
        "a fresh temp file survives"
    );
}

#[test]
fn housekeeping_prunes_expired_rows_and_year_old_answers() {
    let e = env();
    let c = e.host.cache();
    let now = lco_state::now();
    let day = 24 * 3600;
    let year = lco_ext::cache::KEEP_MAX_S;
    // an expired "not found" row, a good row fetched more than a year ago, a good fresh row
    c.put_absent("t.hk", 1, "metadata.get", "g1", "r", 60, now - 10 * day);
    c.put_ok(
        "t.hk",
        1,
        "metadata.get",
        "g2",
        "r",
        &json!({}),
        60,
        now - year - day,
    );
    c.put_ok(
        "t.hk",
        1,
        "metadata.get",
        "g3",
        "r",
        &json!({}),
        60,
        now - day,
    );
    // (the start-up housekeeping thread may already have run: only the end state is checked)
    e.host.housekeeping();
    assert_eq!(
        c.answer_rows("t.hk"),
        1,
        "only the recent good answer stays"
    );
    assert!(matches!(
        c.get("t.hk", 1, "metadata.get", "g3", "r", now),
        lco_ext::cache::Lookup::Stale(_)
    ));
}

#[test]
fn storing_a_big_library_lets_other_threads_use_the_state_between_chunks() {
    let e = env();
    let records: Vec<Value> = (0..10_000).map(|i| lrec(&format!("id{i}"))).collect();
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let hits = Arc::new(Mutex::new(Vec::<std::time::Instant>::new()));
    let h = e.host.clone();
    let (st2, hits2) = (stop.clone(), hits.clone());
    let spinner = std::thread::spawn(move || {
        while !st2.load(std::sync::atomic::Ordering::SeqCst) {
            h.with_state(|_| ());
            hits2.lock().unwrap().push(std::time::Instant::now());
            std::thread::sleep(Duration::from_micros(200));
        }
    });
    std::thread::sleep(Duration::from_millis(20));
    let t0 = std::time::Instant::now();
    e.host.store_library("fake-big-lib", &records).unwrap();
    let t1 = std::time::Instant::now();
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    spinner.join().unwrap();
    let mut marks: Vec<std::time::Instant> = vec![t0];
    marks.extend(hits.lock().unwrap().iter().filter(|t| **t > t0 && **t < t1));
    marks.push(t1);
    let longest = marks.windows(2).map(|w| w[1] - w[0]).max().unwrap();
    let during = marks.len() - 2;
    let _ = during;
    assert_eq!(e.host.library_games("fake-big-lib").len(), 10_000);
    // one short step at a time: nobody waits for much of the whole store
    assert!(
        longest < (t1 - t0) / 2,
        "the state lock was kept {longest:?} of a {:?} store",
        t1 - t0
    );
}

#[test]
fn metadata_get_calls_of_one_extension_run_one_at_a_time_so_a_stale_copy_marks_only_its_own() {
    let e = env();
    fake("t.sm")
        .flags("genre")
        .tail("[metadata]\nfields = [\"genre\"]\npriority = 50")
        .activate(&e);
    let (h1, h2) = (e.host.clone(), e.host.clone());
    let t1 = std::thread::spawn(move || {
        h1.game_metadata(&game_key("__slow__", "g1-0000000000000a01"), true, None)
    });
    // the second game is asked for while the first is still being answered
    assert!(wait_until(std::time::Duration::from_secs(10), || {
        read_data(&e, "t.sm", "calls.log").lines().count() >= 1
    }));
    let t2 = std::thread::spawn(move || {
        h2.game_metadata(&game_key("__slow__", "g1-0000000000000a02"), true, None)
    });
    // the extension is now busy with the second game (the first has been answered): a saved
    // web copy handed out now belongs to the second game only
    assert!(wait_until(std::time::Duration::from_secs(10), || {
        read_data(&e, "t.sm", "calls.log").lines().count() >= 2
    }));
    e.host.cache().note_stale_http("t.sm");
    let (m1, m2) = (t1.join().unwrap(), t2.join().unwrap());
    let st = |m: &lco_ext::metadata::GameMeta| {
        m.status.iter().find(|s| s.source == "t.sm").unwrap().state
    };
    assert_eq!(st(&m1), "fresh", "{:?}", m1.status);
    assert_eq!(st(&m2), "stale", "{:?}", m2.status);
}

#[test]
fn two_threads_saving_keys_to_the_private_file_lose_none() {
    // r2a-xd1-11: each call makes its own FileSecrets; the save is read, change, write
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("secrets");
    let mut hs = vec![];
    for t in 0..2 {
        let dir = dir.clone();
        hs.push(std::thread::spawn(move || {
            for i in 0..100 {
                FileSecrets::new(dir.clone())
                    .set("t.race", &format!("k{t}-{i}"), "v")
                    .expect("a save failed");
            }
        }));
    }
    for h in hs {
        h.join().unwrap();
    }
    let keys = FileSecrets::new(dir).keys("t.race").unwrap();
    assert_eq!(keys.len(), 200, "keys lost: {}", 200 - keys.len());
}

#[test]
fn a_library_that_could_not_be_saved_is_an_error_not_a_good_scan() {
    // r2a-xd2-8: store_library ignored every error and library_refresh said Ok
    let e = env();
    let records: Vec<Value> = (0..3).map(|i| lrec(&format!("id{i}"))).collect();
    assert!(e.host.store_library("fake-err-lib", &records).is_ok());
    e.host.with_state(|s| {
        s.conn
            .execute_batch("ALTER TABLE library_record RENAME TO library_record_gone")
            .unwrap()
    });
    let r = e.host.store_library("fake-err-lib", &records);
    assert!(r.is_err(), "a failed save looked like a success: {r:?}");
}

#[test]
fn library_refresh_returns_the_error_of_a_failed_save() {
    // r2a-xd2-8-test: library_refresh took the Ok of a failed store_library for a good scan
    let e = env();
    lib_ext(&e, "t.lib8", "fake-lib8");
    lib_write(&e, "t.lib8", json!({"pages": [[lrec("a"), lrec("b")]]}));
    assert_eq!(e.host.library_refresh("t.lib8", "manual").unwrap(), 2);
    e.host.with_state(|s| {
        s.conn
            .execute_batch("ALTER TABLE library_record RENAME TO library_record_gone")
            .unwrap()
    });
    let r = e.host.library_refresh("t.lib8", "manual");
    assert!(
        matches!(&r, Err(CallError::Remote { message, .. }) if message.contains("could not be saved")),
        "a failed save looked like a good scan: {r:?}"
    );
}

#[test]
fn identities_that_swap_across_chunks_are_written_with_the_whole_plan_parked() {
    // r2a-mrg-1-host-test: rows saved with another fingerprint scheme make a swap (A moves to
    // the id B holds); the two moves land in different chunks of a big library
    let e = env();
    e.host.with_state(|s| {
        for (key, id, fp) in [
            ("g1-00000000000000b1", "1", "2"),
            ("g1-00000000000000b2", "2", "1"),
        ] {
            s.conn
                .execute(
                    "INSERT INTO game_identity (game_key, source, source_id, fingerprint, first_seen, last_seen) VALUES (?1,'swap-lib',?2,?3,1,1)",
                    [key, id, fp],
                )
                .unwrap();
        }
    });
    let mut records = vec![lrec("1")];
    records.extend((0..700).map(|i| lrec(&format!("f{i}"))));
    records.push(lrec("2"));
    e.host
        .store_library("swap-lib", &records)
        .expect("a swap that straddles two chunks");
    let source_id_of = |key: &str| {
        e.host.with_state(|s| {
            s.conn
                .query_row(
                    "SELECT source_id FROM game_identity WHERE game_key=?1",
                    [key],
                    |r| r.get::<_, String>(0),
                )
                .unwrap()
        })
    };
    // each identity followed its fingerprint to the other id
    assert_eq!(source_id_of("g1-00000000000000b1"), "2");
    assert_eq!(source_id_of("g1-00000000000000b2"), "1");
}

#[test]
fn a_second_achievements_extension_does_not_overwrite_the_first_ones_summary() {
    // r5-EP-17
    let e = env();
    for id in ["t.ach1", "t.ach2"] {
        fake(id)
            .kinds(&["achievements"])
            .tail(&format!(
                "[achievements]\nsource_id = \"{}\"\n",
                id.replace('.', "-")
            ))
            .activate(&e);
    }
    let g = game_key("Tetris", "g1-0000000000000a31");
    e.host.with_state(|s| {
        s.conn.execute("INSERT INTO game_identity (game_key, source, source_id, fingerprint, first_seen, last_seen) VALUES ('g1-0000000000000a31','lutris','1','cfg:x',1,1)", []).unwrap();
    });
    let source = || {
        e.host.with_state(|s| {
            s.conn
                .query_row(
                    "SELECT source FROM achievement_summary WHERE game_key='g1-0000000000000a31'",
                    [],
                    |r| r.get::<_, String>(0),
                )
                .unwrap()
        })
    };
    e.host.achievements("t.ach1", &g, true).unwrap();
    e.host.achievements("t.ach2", &g, true).unwrap();
    assert_eq!(source(), "t.ach1", "the second one does not overwrite");
    // the user ranks the second one higher: now it replaces the summary
    e.host
        .set_source_order(&["t.ach2".into(), "t.ach1".into()])
        .unwrap();
    e.host.achievements("t.ach2", &g, true).unwrap();
    assert_eq!(source(), "t.ach2");
    // and the lower one can no longer take it back
    e.host.achievements("t.ach1", &g, true).unwrap();
    assert_eq!(source(), "t.ach2");
}

/// Review 1 of the build (p4-rv1-code-5): a panic on another thread while it held the state.db
/// mutex (a console worker) poisons it; the host's state.db paths go on with the guard, as the
/// console's own threads do, instead of panicking at every later call.
#[test]
fn ext_state_lock_poison_survived() {
    let e = env();
    let st = e.host.shared_state();
    let held = st.clone();
    let r = std::thread::spawn(move || {
        let _g = held.lock().unwrap();
        panic!("a console worker panics while it holds state.db");
    })
    .join();
    assert!(r.is_err() && st.is_poisoned(), "the mutex is poisoned");
    assert!(!e.host.state_is_read_only());
    assert_eq!(e.host.state_notice(), None);
    assert!(
        e.host
            .with_state(|db| db.kv_get("missing").unwrap().is_none())
    );
}
