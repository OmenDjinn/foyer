//! Tests of the overwritten-edit watch (D55, 6.2). The game file is written the way Lutris 0.5.22's
//! `LutrisConfig.save()` writes it (PyYAML through `python3 -I`, no Lutris import), and the `schema`
//! reply is made from what the file holds, as the helper's `raw` values.

use super::*;
use serde_json::json;
use std::cell::Cell;

const KEY: &str = "g1-00000000000a0001";
const ID: i64 = 900_001;

fn python(code: &str, args: &[&str]) -> String {
    let out = std::process::Command::new("python3")
        .args(["-I", "-c", code])
        .args(args)
        .output()
        .expect("python3");
    assert!(
        out.status.success(),
        "python: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// `LutrisConfig.save()` (`lutris/config.py`) with `write_yaml_to_file` (`lutris/util/yaml.py`): the
/// top-level keys with an empty value dropped, `yaml.safe_dump(config, default_flow_style=False)` (keys
/// sorted) into `<file>.tmp`, then `os.rename` over the file.
fn lutris_save(path: &Path, doc: &Value) {
    let code = "import json, os, sys, yaml\n\
                config = {k: v for k, v in json.loads(sys.argv[2]).items() if v}\n\
                text = yaml.safe_dump(config, default_flow_style=False)\n\
                tmp = sys.argv[1] + '.tmp'\n\
                with open(tmp, 'w', encoding='utf-8') as handle:\n    handle.write(text)\n\
                os.rename(tmp, sys.argv[1])";
    python(code, &[path.to_str().unwrap(), &doc.to_string()]);
}

/// What Lutris loads from the file (`yaml.safe_load`).
fn read_doc(path: &Path) -> Value {
    let code = "import json, sys, yaml\nprint(json.dumps(yaml.safe_load(open(sys.argv[1], encoding='utf-8')) or {}))";
    serde_json::from_str(&python(code, &[path.to_str().unwrap()])).unwrap()
}

/// The helper's `schema` reply for the file now: every key it holds as an option with its `raw` value;
/// the runner's own section (`wine`) is `runner`.
fn fake_schema(s: &WatchedSave) -> Schema {
    let doc = read_doc(&s.path);
    let mut options = Vec::new();
    for (top, keys) in doc.as_object().unwrap() {
        let section = if top == "wine" {
            "runner"
        } else {
            top.as_str()
        };
        for (k, v) in keys.as_object().unwrap() {
            options.push(json!({"key": k, "section": section, "raw": v}));
        }
    }
    serde_json::from_value(json!({
        "lutris_id": s.lutris_id,
        "runner": "wine",
        "configpath": s.path.file_stem().unwrap().to_str().unwrap(),
        "file": {"path": s.path, "sha256": sha256_file(&s.path).unwrap()},
        "options": options,
        "helper_version": "test",
    }))
    .unwrap()
}

fn changes(v: Value) -> BTreeMap<String, BTreeMap<String, Value>> {
    serde_json::from_value(v).unwrap()
}

/// The `apply` reply for the file as the helper left it.
fn reply(path: &Path) -> ApplyReply {
    serde_json::from_value(json!({
        "status": "changed",
        "file": {"path": path, "sha256": sha256_file(path).unwrap()},
    }))
    .unwrap()
}

/// The console's save: Lutris's own save of the loaded document with `sent` applied (what the helper's
/// `apply` does), then `remember`.
fn console_save(w: &mut SaveWatch, path: &Path, sent: Value) {
    let sent = changes(sent);
    let mut doc = read_doc(path);
    for (section, keys) in &sent {
        let top = if section == "runner" { "wine" } else { section };
        if doc.get(top).is_none() {
            doc[top] = json!({});
        }
        for (k, v) in keys {
            if v.is_null() {
                doc[top].as_object_mut().unwrap().remove(k);
            } else {
                doc[top][k] = v.clone();
            }
        }
    }
    lutris_save(path, &doc);
    w.remember(KEY, ID, &sent, &reply(path));
}

/// The 2 s tick, at most twice, until it reports something.
fn within_two_ticks(
    w: &mut SaveWatch,
    schema: &mut dyn FnMut(&WatchedSave) -> Result<Schema, HelperError>,
) -> Option<Overwritten> {
    for _ in 0..2 {
        let mut o = w.tick(schema);
        assert!(o.len() <= 1, "{o:?}");
        if let Some(one) = o.pop() {
            return Some(one);
        }
    }
    None
}

fn row(
    section: &str,
    key: &str,
    saved: Value,
    now: Value,
    result: Compared,
    secret: bool,
) -> OverwrittenRow {
    OverwrittenRow {
        section: section.into(),
        key: key.into(),
        saved,
        now,
        result,
        had_secret: secret,
    }
}

#[test]
fn core_yaml_watch_tick() {
    let t = tempfile::tempdir().unwrap();
    let yml = t.path().join("alpha-strike-1795210000.yml");
    // what Lutris (and a Configure window) loaded before the console's save
    let loaded = json!({
        "game": {"args": "-windowed -lang en", "exe": "/x/alpha"},
        "system": {"gamemode": false, "env": {"DXVK_HUD": "fps"}},
        "wine": {"version": "lutris-ge"},
    });
    lutris_save(&yml, &loaded);
    let calls = Cell::new(0);
    let mut schema = |s: &WatchedSave| -> Result<Schema, HelperError> {
        calls.set(calls.get() + 1);
        Ok(fake_schema(s))
    };
    let mut w = SaveWatch::new();
    console_save(&mut w, &yml, json!({"game": {"args": "-console-edit"}}));

    // nothing happened since: the first tick hashes the file (its stat is new), no schema call
    assert!(w.tick(&mut schema).is_empty());
    assert!(w.tick(&mut schema).is_empty());
    assert_eq!(calls.get(), 0);

    // Lutris saves the game again from a fresh load (another key): our value is still there, so only the
    // remembered hash moves, and the same file is never judged twice
    let mut fresh = read_doc(&yml);
    fresh["system"]["mangohud"] = json!(true);
    lutris_save(&yml, &fresh);
    assert!(within_two_ticks(&mut w, &mut schema).is_none());
    assert_eq!(calls.get(), 1, "one schema call for the changed file");
    assert_eq!(w.get(KEY).unwrap().sha256, sha256_file(&yml).unwrap());
    assert!(w.tick(&mut schema).is_empty() && w.tick(&mut schema).is_empty());
    assert_eq!(calls.get(), 1);

    // the stale Configure window: it loaded before our save and saves after it, with its own edit
    let mut stale = loaded.clone();
    stale["system"]["mangohud"] = json!(true);
    lutris_save(&yml, &stale);
    let o = within_two_ticks(&mut w, &mut schema).expect("noticed within 2 ticks");
    assert_eq!(calls.get(), 2);
    assert_eq!(
        (o.game_key.as_str(), o.lutris_id, o.path.as_path()),
        (KEY, ID, yml.as_path())
    );
    assert_eq!(
        o.rows,
        [row(
            "game",
            "args",
            json!("-console-edit"),
            json!("-windowed -lang en"),
            Compared::Differs,
            false
        )]
    );
    assert_eq!(
        o.resend(),
        changes(json!({"game": {"args": "-console-edit"}}))
    );
    assert!(!o.only_secrets());
    // reported once: the key is no longer watched and the save is gone with it
    assert!(w.tick(&mut schema).is_empty() && w.tick(&mut schema).is_empty());
    assert!(w.get(KEY).is_none());

    // Save again remembers it anew; a reset key (null) that Lutris writes back is an overwrite too
    console_save(
        &mut w,
        &yml,
        json!({"game": {"args": "-console-edit"}, "system": {"gamemode": null}}),
    );
    assert!(w.tick(&mut schema).is_empty());
    let mut back = read_doc(&yml);
    back["system"]["gamemode"] = json!(true);
    lutris_save(&yml, &back);
    let o = within_two_ticks(&mut w, &mut schema).expect("the reset key came back");
    assert_eq!(
        o.rows,
        [row(
            "system",
            "gamemode",
            Value::Null,
            json!(true),
            Compared::Differs,
            false
        )]
    );
    assert_eq!(o.resend(), changes(json!({"system": {"gamemode": null}})));
    assert_eq!(
        w.get(KEY).unwrap().keys.len(),
        1,
        "game.args is still watched"
    );

    // the check when the page opens or before a launch: no change, no schema call; a change, judged
    let before = calls.get();
    assert!(w.check_now(KEY, &mut schema).is_none());
    assert_eq!(calls.get(), before);
    let mut stale = read_doc(&yml);
    stale["game"]["args"] = json!("-old");
    lutris_save(&yml, &stale);
    let o = w
        .check_now(KEY, &mut schema)
        .expect("checked without a tick");
    assert_eq!(o.rows[0].now, json!("-old"));
    assert_eq!(calls.get(), before + 1);
}

#[test]
fn yaml_watch_compares_secrets_by_masked_text() {
    let t = tempfile::tempdir().unwrap();
    let yml = t.path().join("bravo-1795210001.yml");
    lutris_save(
        &yml,
        &json!({"game": {"exe": "/x/b"}, "system": {"env": {"DXVK_HUD": "fps"}}}),
    );
    let mut schema = |s: &WatchedSave| -> Result<Schema, HelperError> { Ok(fake_schema(s)) };
    let mut w = SaveWatch::new();
    let env = json!({"DXVK_HUD": "fps", "STEAM_API_KEY": "s3cr3t-1"});
    console_save(
        &mut w,
        &yml,
        json!({"game": {"args": "--token=s3cr3t-1 --fast"}, "system": {"env": env, "gamemode": true}}),
    );
    // no secret value is kept: only masked text and the flag
    assert!(!format!("{w:?}").contains("s3cr3t"), "{w:?}");
    let keys = &w.get(KEY).unwrap().keys;
    assert!(
        keys.iter()
            .any(|k| k.key == "args" && k.had_secret && k.masked == json!("--token=*** --fast"))
    );
    assert!(keys.iter().any(|k| k.key == "gamemode" && !k.had_secret));
    assert!(w.tick(&mut schema).is_empty());

    // Lutris overwrites everything with an older load: other secrets and gamemode off. The plain row is
    // re-sent; the secret rows are listed as "cannot compare" and never re-sent
    let mut doc = read_doc(&yml);
    doc["game"]["args"] = json!("--token=s3cr3t-2 --fast");
    doc["system"]["env"]["STEAM_API_KEY"] = json!("s3cr3t-2");
    doc["system"]["gamemode"] = json!(false);
    lutris_save(&yml, &doc);
    let o = within_two_ticks(&mut w, &mut schema).expect("gamemode differs");
    assert_eq!(
        o.rows[0],
        row(
            "system",
            "gamemode",
            json!(true),
            json!(false),
            Compared::Differs,
            false
        )
    );
    let rest: Vec<(&str, Compared, bool)> = o.rows[1..]
        .iter()
        .map(|r| (r.key.as_str(), r.result, r.had_secret))
        .collect();
    assert_eq!(
        rest,
        [
            ("args", Compared::Unknown, true),
            ("env", Compared::Unknown, true)
        ]
    );
    assert_eq!(o.resend(), changes(json!({"system": {"gamemode": true}})));
    assert!(!format!("{o:?}").contains("s3cr3t"));

    // only a secret changed (same masked text): nothing is raised
    let mut doc = read_doc(&yml);
    doc["system"]["env"]["STEAM_API_KEY"] = json!("s3cr3t-3");
    lutris_save(&yml, &doc);
    assert!(within_two_ticks(&mut w, &mut schema).is_none());
    // a secret that is gone is a difference; with only secret rows there is no Save again
    let mut doc = read_doc(&yml);
    doc["system"]["env"]
        .as_object_mut()
        .unwrap()
        .remove("STEAM_API_KEY");
    lutris_save(&yml, &doc);
    let o = within_two_ticks(&mut w, &mut schema).expect("the secret is gone");
    assert_eq!(o.rows[0].key, "env");
    assert_eq!(o.rows[0].result, Compared::Differs);
    assert!(o.only_secrets());
    assert!(
        o.resend().is_empty(),
        "the masked text never reaches the file"
    );
}

#[test]
fn yaml_watch_merges_saves_and_keeps_fifty() {
    let t = tempfile::tempdir().unwrap();
    let yml = t.path().join("charlie-1795210002.yml");
    lutris_save(&yml, &json!({"game": {"exe": "/x/c"}}));
    let mut schema = |s: &WatchedSave| -> Result<Schema, HelperError> { Ok(fake_schema(s)) };
    let mut w = SaveWatch::new();
    // two saves of one game: the newer value of a key replaces the older one (no false prompt)
    console_save(&mut w, &yml, json!({"game": {"args": "-a"}}));
    console_save(
        &mut w,
        &yml,
        json!({"game": {"args": "-b"}, "system": {"gamemode": true}}),
    );
    assert_eq!(w.len(), 1);
    let mut fresh = read_doc(&yml);
    fresh["system"]["mangohud"] = json!(true);
    lutris_save(&yml, &fresh);
    assert!(within_two_ticks(&mut w, &mut schema).is_none());
    // a restore: forgotten
    w.forget(KEY);
    assert!(w.is_empty());
    // the last 50 saves, the oldest goes first
    let r = reply(&yml);
    for i in 0..=SAVES_WATCHED {
        w.remember(
            &format!("g1-{i:016x}"),
            i as i64,
            &changes(json!({"game": {"args": "-x"}})),
            &r,
        );
    }
    assert_eq!(w.len(), SAVES_WATCHED);
    assert!(w.get(&format!("g1-{:016x}", 0)).is_none());
    assert!(w.get(&format!("g1-{:016x}", SAVES_WATCHED)).is_some());
    // a file that is gone is reported once (the schema reply then tells what happened)
    let mut w = SaveWatch::new();
    w.remember(KEY, ID, &changes(json!({"game": {"args": "-x"}})), &r);
    std::fs::remove_file(&yml).unwrap();
    assert_eq!(w.changed(), [KEY.to_string()]);
    assert!(w.changed().is_empty());
}
