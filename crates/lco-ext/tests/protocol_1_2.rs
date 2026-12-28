//! Protocol 1.2 on the host (the Nexus Mods work, slice 4): the kind "mods" with `mods.summary` and
//! `mods.open`, the services `host.downloads.*`, `host.nexus.*` and `host.mods.update` through the
//! console's [`WorkBridge`], the permissions `downloads` and `nexus`, and the event `downloads.done`.
//! The fake extension is `extensions/tests/fake/main.py`.

mod common;
use common::*;
use lco_ext::host::{WorkBridge, WorkError, mods_summary_clean};
use lco_ext::manifest::{self, Severity, check_str};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A console that records what it is asked and answers in kind.
#[derive(Default)]
struct Bridge {
    calls: Mutex<Vec<(String, String, Value)>>,
}

impl Bridge {
    fn note(&self, ext: &str, what: &str, p: &Value) {
        self.calls
            .lock()
            .unwrap()
            .push((ext.to_string(), what.to_string(), p.clone()));
    }
}

impl WorkBridge for Bridge {
    fn downloads_add(&self, ext_id: &str, req: &Value) -> Result<Value, WorkError> {
        self.note(ext_id, "downloads.add", req);
        Ok(json!({"url": req["url"]}))
    }
    fn downloads_list(&self, ext_id: &str) -> Result<Value, WorkError> {
        self.note(ext_id, "downloads.list", &json!({}));
        Ok(json!({"downloads": [{"url": "https://files.example/a.zip", "state": "done"}]}))
    }
    fn downloads_cancel(&self, ext_id: &str, url: &str) -> Result<Value, WorkError> {
        self.note(ext_id, "downloads.cancel", &json!({"url": url}));
        Ok(json!({}))
    }
    fn nexus(&self, ext_id: &str, what: &str, params: &Value) -> Result<Value, WorkError> {
        self.note(ext_id, &format!("nexus.{what}"), params);
        match what {
            "search" => Ok(json!({"mods": [], "next": null, "total": 0})),
            _ => Err(WorkError::Unavailable("no key".into())),
        }
    }
    fn mods_update(&self, ext_id: &str, params: &Value) -> Result<Value, WorkError> {
        self.note(ext_id, "mods.update", params);
        Ok(json!({}))
    }
}

fn open_raw(e: &Env, id: &str, game_name: &str) -> Value {
    e.host
        .call(
            id,
            "mods.open",
            json!({"game": game(game_name).wire(false)}),
            None,
            None,
        )
        .unwrap()
}

#[test]
fn a_mods_extension_answers_the_slot_and_its_page() {
    let e = env();
    fake("t.mods")
        .kinds(&["mods"])
        .tail("[[panel]]\nid = \"mods\"\ntitle = \"Mods\"\nscope = \"page\"\n")
        .activate(&e);
    let (v, stale) = e
        .host
        .mods_summary("t.mods", &game("Tetris"), true)
        .unwrap();
    assert!(!stale);
    assert_eq!(v["state"], "count");
    assert_eq!(v["text"], "3 mods");
    assert_eq!(v["detail"], "from the fake");
    assert_eq!(v["count"], 3);
    let o = e.host.mods_open("t.mods", &game("Tetris")).unwrap();
    assert_eq!(o["panel"], "mods");
    assert_eq!(o["toast"]["text"], "opening");
    assert!(o.get("raw").is_none(), "an action's answer is cleaned: {o}");
    // a panel the manifest did not declare (or an id the schema refuses) is dropped; the rest of the answer stays
    let o = e.host.mods_open("t.mods", &game("__badpanel__")).unwrap();
    assert!(o.get("panel").is_none(), "{o}");
    assert_eq!(o["toast"]["text"], "bad panel");
    // the mods extensions are listed
    let ids: Vec<String> = e
        .host
        .mods_extensions()
        .iter()
        .map(|i| i.id.clone())
        .collect();
    assert_eq!(ids, vec!["t.mods".to_string()]);
    // the extension was told the protocol and the new services
    let init: Value = serde_json::from_str(&read_data(&e, "t.mods", "init.json")).unwrap();
    assert_eq!(init["protocol"], lco_ext::PROTOCOL);
    let methods = init["host_methods"].as_array().unwrap();
    for m in [
        "host.downloads.add",
        "host.nexus.search",
        "host.mods.update",
    ] {
        assert!(
            methods.iter().any(|x| x == m),
            "{m} missing from {methods:?}"
        );
    }
}

#[test]
fn without_a_bridge_the_console_work_is_unavailable() {
    let e = env();
    fake("t.nob")
        .kinds(&["mods"])
        .tail("[permissions]\ndownloads = true\nnexus = true\nnetwork = [\"files.example\"]\n")
        .activate(&e);
    for name in ["__dl__", "__nexus__", "__update__"] {
        let o = open_raw(&e, "t.nob", name);
        assert_eq!(o["raw"]["error"]["code"], -32004, "{name}: {o}");
    }
}

#[test]
fn the_console_work_needs_its_permission_then_reaches_the_bridge() {
    let b = Arc::new(Bridge::default());
    let bb = b.clone();
    let e = env_with(move |c| c.work = Some(bb));
    // no permission: denied, and the console never hears of it
    fake("t.perm").kinds(&["mods"]).activate(&e);
    for name in ["__dl__", "__list__", "__cancel__", "__nexus__"] {
        let o = open_raw(&e, "t.perm", name);
        assert_eq!(o["raw"]["error"]["code"], -32005, "{name}: {o}");
    }
    assert!(b.calls.lock().unwrap().is_empty());
    // not of kind mods: the slot is not its to update
    fake("t.meta").kinds(&["metadata"]).activate(&e);
    let o = open_raw(&e, "t.meta", "__update__");
    assert_eq!(o["raw"]["error"]["code"], -32005, "{o}");
    // a name the host does not serve
    fake("t.ok")
        .kinds(&["mods"])
        .tail("[permissions]\ndownloads = true\nnexus = true\nnetwork = [\"files.example\"]\n")
        .activate(&e);
    let o = open_raw(&e, "t.ok", "__nexus_bad__");
    assert_eq!(o["raw"]["error"]["code"], -32601, "{o}");
    // a cancel needs the address
    let o = open_raw(&e, "t.ok", "__cancel_nourl__");
    assert_eq!(o["raw"]["error"]["code"], -32602, "{o}");
    // an address outside the extension's network list never reaches the console
    fake("t.far")
        .kinds(&["mods"])
        .tail("[permissions]\ndownloads = true\nnetwork = [\"other.example\"]\n")
        .activate(&e);
    let o = open_raw(&e, "t.far", "__dl__");
    assert_eq!(o["raw"]["error"]["code"], -32005, "{o}");
    // with the permissions: the bridge gets each call and its answer comes back
    let o = open_raw(&e, "t.ok", "__dl__");
    assert_eq!(
        o["raw"]["result"]["url"], "https://files.example/a.zip",
        "{o}"
    );
    let o = open_raw(&e, "t.ok", "__list__");
    assert_eq!(o["raw"]["result"]["downloads"][0]["state"], "done", "{o}");
    let o = open_raw(&e, "t.ok", "__cancel__");
    assert_eq!(o["raw"]["result"], json!({}), "{o}");
    let o = open_raw(&e, "t.ok", "__nexus__");
    assert_eq!(o["raw"]["result"]["total"], 0, "{o}");
    let o = open_raw(&e, "t.ok", "__update__");
    assert_eq!(o["raw"]["result"], json!({}), "{o}");
    let calls = b.calls.lock().unwrap();
    let has = |what: &str, f: &dyn Fn(&Value) -> bool| {
        calls
            .iter()
            .any(|(ext, w, p)| ext == "t.ok" && w == what && f(p))
    };
    assert!(
        has("downloads.add", &|p| p["url"]
            == "https://files.example/a.zip"
            && p["name"] == "A"),
        "{calls:?}"
    );
    assert!(has("downloads.list", &|_| true));
    assert!(has("downloads.cancel", &|p| p["url"]
        == "https://files.example/a.zip"));
    assert!(has("nexus.search", &|p| p["domain"] == "cyberpunk2077"
        && p["text"] == "cet"));
    assert!(has("mods.update", &|p| p["state"] == "count"
        && p["text"] == "4 mods"));
    assert!(!calls.iter().any(|(ext, _, _)| ext == "t.far"), "{calls:?}");
}

#[test]
fn host_nexus_calls_are_rate_limited_per_extension() {
    let b = Arc::new(Bridge::default());
    let bb = b.clone();
    let e = env_with(move |c| c.work = Some(bb));
    fake("t.fast")
        .kinds(&["mods"])
        .tail("[permissions]\nnexus = true\n")
        .activate(&e);
    // a burst of four passes, the fifth within the same second is -32003
    let mut codes = vec![];
    for _ in 0..5 {
        let o = open_raw(&e, "t.fast", "__nexus__");
        codes.push(o["raw"]["error"]["code"].as_i64().unwrap_or(0));
    }
    assert_eq!(codes[..4], [0, 0, 0, 0], "{codes:?}");
    assert_eq!(codes[4], -32003, "{codes:?}");
}

#[test]
fn forgetting_a_game_makes_the_next_summary_ask_the_extension_again() {
    let e = env();
    fake("t.cache").kinds(&["mods"]).activate(&e);
    let g = game("Tetris");
    let (v, _) = e.host.mods_summary("t.cache", &g, true).unwrap();
    assert_eq!(v["text"], "3 mods");
    write_data(&e, "t.cache", "mods_text", "4 mods");
    // within the ttl the saved answer stands
    let (v, _) = e.host.mods_summary("t.cache", &g, true).unwrap();
    assert_eq!(v["text"], "3 mods");
    // after host.mods.update (or a pressed row) the host forgets what it saved about the game
    e.host.forget_game("t.cache", &g.key);
    let (v, _) = e.host.mods_summary("t.cache", &g, true).unwrap();
    assert_eq!(v["text"], "4 mods");
}

#[test]
fn a_finished_download_reaches_the_extension_that_listed_the_event() {
    let e = env();
    fake("t.ev")
        .kinds(&["mods"])
        .tail("[permissions]\ndownloads = true\nevents = [\"downloads.done\"]\n")
        .activate(&e);
    // one that did not list it hears nothing, and neither does one that listed it but did not add the file
    fake("t.deaf")
        .kinds(&["mods"])
        .tail("[permissions]\ndownloads = true\n")
        .activate(&e);
    fake("t.other")
        .kinds(&["mods"])
        .tail("[permissions]\ndownloads = true\nevents = [\"downloads.done\"]\n")
        .activate(&e);
    e.host.emit_download_done(
        "t.ev",
        json!({
            "url": "https://files.example/a.zip", "name": "A", "state": "done", "path": "/tmp/a.zip"
        }),
    );
    let log = |id: &str| {
        std::fs::read_to_string(data_dir(&e, id).join("downloads.log")).unwrap_or_default()
    };
    assert!(
        wait_until(Duration::from_secs(5), || log("t.ev").contains("a.zip")),
        "{}",
        log("t.ev")
    );
    std::thread::sleep(Duration::from_millis(300));
    assert!(log("t.deaf").is_empty());
    assert!(log("t.other").is_empty());
}

#[test]
fn the_manifest_knows_the_kind_the_permissions_and_the_event() {
    let head = "id = \"t.m\"\nname = \"M\"\nversion = \"1.0.0\"\napi = \"1\"\nkinds = [\"mods\"]\n";
    let perms = "[permissions]\ndownloads = true\nnexus = true\nevents = [\"downloads.done\"]\n";
    let errors = |text: &str| -> Vec<String> {
        check_str(text, None)
            .diags
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .map(|d| d.to_string())
            .collect()
    };
    let ok = format!("{head}[run]\ncommand = [\"python3\", \"main.py\"]\n{perms}");
    assert!(errors(&ok).is_empty(), "{:?}", errors(&ok));
    // a mods extension is a process: [run] is required
    let no_run = format!("{head}{perms}");
    assert!(!errors(&no_run).is_empty());
    // a permission the schema does not know is still an error
    let odd =
        format!("{head}[run]\ncommand = [\"python3\", \"main.py\"]\n[permissions]\nmods = true\n");
    assert!(!errors(&odd).is_empty());
}

#[test]
fn a_summary_is_cleaned_before_the_slot_shows_it() {
    let v = mods_summary_clean(&json!({
        "state": "weird", "text": "x".repeat(100), "detail": "d\u{7}e", "count": -3
    }));
    assert_eq!(v["state"], "none");
    assert_eq!(v["text"].as_str().unwrap().len(), 40);
    assert_eq!(v["detail"], "de");
    assert_eq!(v["count"], 0);
    assert_eq!(
        mods_summary_clean(&json!({"state": "count", "text": " 3 mods ", "count": 3})),
        json!({"state": "count", "text": "3 mods", "detail": "", "count": 3})
    );
    assert_eq!(mods_summary_clean(&json!("nonsense"))["state"], "none");
    // bidi overrides and zero-width characters go; a ready slot without words gets one
    assert_eq!(
        mods_summary_clean(&json!({"state": "ready", "text": "a\u{202e}b\u{200b}c"}))["text"],
        "abc"
    );
    assert_eq!(
        mods_summary_clean(&json!({"state": "ready"}))["text"],
        "Ready"
    );
}

/// The example of 1.2 answers the slot and its page without a console behind the host (the CLI runner).
#[test]
fn the_1_2_example_carries_both_keys_and_runs() {
    let dir = repo_root().join("extensions/examples/hello-mods");
    let rep = manifest::check_dir(&dir);
    let m = rep.manifest.clone().expect("valid");
    assert!(rep.ok(), "{:?}", rep.diags);
    assert_eq!(m.protocol_min.as_deref(), Some("1.2"));
    assert_eq!(m.min_host.as_deref(), Some(lco_ext::PROTOCOL_1_2_MIN_HOST));
    assert!(m.has_kind("mods"));
    assert!(m.permissions.downloads && m.permissions.nexus && m.permissions.game_paths);
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let call = |method: &str, params: &str| -> Value {
        let (rc, out, err) = run(bin()
            .env("TMPDIR", tmp.path())
            .args(["run", "--yes"])
            .arg(&dir)
            .args(["--call", method, "--params", params]));
        assert_eq!(rc, 0, "{method}: {err}");
        // the runner wraps the answer: {"ms": .., "result": ..}
        let v: Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("{method}: {out}"));
        v.get("result").cloned().unwrap_or(v)
    };
    let g = r#"{"game":{"key":"g1-1","name":"Tetris Effect"}}"#;
    let v = call("mods.summary", g);
    assert_eq!(v["state"], "ready", "{v}");
    assert_eq!(v["text"], "No mods yet");
    let v = call("mods.open", g);
    assert_eq!(v["panel"], "mods", "{v}");
    // no console behind the runner: host.nexus.* is unavailable, and the page says the game has no known Nexus page
    let v = call(
        "panels.get",
        r#"{"panel_id":"mods","game":{"key":"g1-1","name":"Tetris Effect"}}"#,
    );
    let text = v.to_string();
    assert!(text.contains("Installed (0)"), "{v}");
    assert!(text.contains("no page on Nexus Mods"), "{v}");
}

/// The example installed in a host with a console behind it: the slot, the page, a pressed row, the queue.
#[test]
fn the_1_2_example_round_trip_through_the_bridge() {
    let b = Arc::new(Bridge::default());
    let bb = b.clone();
    let e = env_with(move |c| c.work = Some(bb));
    let src = repo_root().join("extensions/examples/hello-mods");
    let dst = e.paths.user.join("dev.example.hello-mods");
    std::fs::create_dir_all(&dst).unwrap();
    for f in ["extension.toml", "main.py"] {
        std::fs::copy(src.join(f), dst.join(f)).unwrap();
    }
    e.host.rescan();
    e.host
        .grant_consent("dev.example.hello-mods")
        .expect("consent");
    e.host.enable("dev.example.hello-mods").expect("enable");
    let id = "dev.example.hello-mods";
    let g = game("Tetris");
    let (v, _) = e.host.mods_summary(id, &g, true).unwrap();
    assert_eq!(v["state"], "ready", "{v}");
    let o = e.host.mods_open(id, &g).unwrap();
    assert_eq!(o["panel"], "mods");
    // the page: the bridge knows no Nexus game (game_of is not "search": Unavailable), so the page says so
    let (p, _) = e.host.panel(id, "mods", &g, true).unwrap();
    assert!(p.to_string().contains("no page on Nexus Mods"), "{p}");
    // a pressed row: the queue button lists the extension's downloads through the bridge
    let r = e
        .host
        .invoke_action(&format!("{id}:panel:mods:queue"), &g, None, None)
        .unwrap();
    assert!(
        r["toast"]["text"]
            .as_str()
            .unwrap_or("")
            .starts_with("1 download"),
        "{r}"
    );
    // forgetting all tells the slot through host.mods.update
    let r = e
        .host
        .invoke_action(&format!("{id}:panel:mods:clear"), &g, None, None)
        .unwrap();
    assert_eq!(r["toast"]["text"], "Forgotten.", "{r}");
    let calls = b.calls.lock().unwrap();
    assert!(
        calls
            .iter()
            .any(|(ext, w, _)| ext == id && w == "downloads.list"),
        "{calls:?}"
    );
    assert!(
        calls.iter().any(|(ext, w, p)| ext == id
            && w == "mods.update"
            && p["game_key"] == g.key
            && p["state"] == "ready"),
        "{calls:?}"
    );
}
