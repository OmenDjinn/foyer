//! Protocol 1.1 on the host (phase 4 spec section 8, 3.7, 4.4, 4.6, 5.3, 5.4): the `ext_*` test
//! ids of the spec, named exactly, plus the host pieces they rest on (`ext_prio_gen`, the
//! `field_value` writer, `SharedState`). Fake extensions are `extensions/tests/fake/main.py`.

mod common;
use common::*;
use lco_base::ExtFieldSource;
use lco_ext::host::{ExtHost, ExtStatus, HostConfig};
use lco_ext::manifest::{self, LIST_NOT_FILTERABLE, Severity, check_str};
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

const HEAD: &str =
    "id = \"dev.example.thing\"\nname = \"Thing\"\nversion = \"1.0.0\"\napi = \"1\"\n";
const RUN: &str = "[run]\ncommand = [\"python3\", \"main.py\"]\n";

/// The ten kinds a rule field may have (spec 8.1).
const RULE_KINDS: [&str; 10] = [
    "text", "url", "tier", "chip", "bool", "date", "number", "progress", "duration", "rating",
];

/// Error lines of a manifest made of `top` (top-level keys), kinds, `[run]` and `tail`.
fn errors_of(top: &str, kinds: &str, tail: &str) -> Vec<String> {
    let text = format!("{HEAD}{top}kinds = [{kinds}]\n{RUN}{tail}");
    check_str(&text, None)
        .diags
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.to_string())
        .collect()
}

fn meta_errors(tail: &str) -> Vec<String> {
    errors_of("", "\"metadata\"", tail)
}

/// `[metadata] fields` for the given short names of `dev.example.thing`.
fn meta_fields(names: &[String]) -> String {
    let ids: Vec<String> = names
        .iter()
        .map(|n| format!("\"x.dev.example.thing.{n}\""))
        .collect();
    format!("[metadata]\nfields = [{}]\n", ids.join(", "))
}

fn field(id: &str, kind: &str, extra: &str) -> String {
    format!("[[field]]\nid = \"{id}\"\nlabel = \"{id}\"\nkind = \"{kind}\"\n{extra}")
}

/// A source folder with this manifest (and the fake program), for `lco-ext check`.
fn folder_with(manifest: &str) -> tempfile::TempDir {
    let d = tempfile::tempdir_in(scratch()).unwrap();
    std::fs::write(d.path().join("extension.toml"), manifest).unwrap();
    std::fs::copy(fake_main(), d.path().join("main.py")).unwrap();
    d
}

fn decls_of(h: &ExtHost, ext: &str) -> Vec<lco_base::ExtFieldDecl> {
    h.ext_fields()
        .into_iter()
        .filter(|d| d.ext_id == ext)
        .collect()
}

/// A `game_identity` row, so `field_value` rows for this key can exist (foreign key).
fn identity(e: &Env, key: &str) {
    e.host.with_state(|s| {
        s.conn
            .execute(
                "INSERT OR IGNORE INTO game_identity (game_key, source, source_id, fingerprint, first_seen, last_seen)
                 VALUES (?1, 'lutris', ?1, 'test', 0, 0)",
                [key],
            )
            .unwrap();
    });
}

/// `(field, source, v_text, v_num)` of the stored rows of one game.
fn stored(e: &Env, key: &str) -> Vec<(String, String, Option<String>, Option<f64>)> {
    e.host.with_state(|s| {
        s.field_rows(key)
            .unwrap()
            .into_iter()
            .map(|r| (r.field, r.source, r.v_text, r.v_num))
            .collect()
    })
}

// ---- 8.1 fields and rule fields --------------------------------------------------------------

#[test]
fn ext_field_filterable() {
    let names: Vec<String> = RULE_KINDS.iter().map(|k| format!("f_{k}")).collect();
    let mut tail = meta_fields(&names);
    for k in RULE_KINDS {
        tail += &field(&format!("f_{k}"), k, "filterable = true\n");
    }
    tail += &field("plain", "text", "");
    assert!(meta_errors(&tail).is_empty(), "{:?}", meta_errors(&tail));
    // the rule type of each kind (spec 8.1)
    let want = [
        ("text", "text"),
        ("url", "text"),
        ("number", "number"),
        ("progress", "number"),
        ("duration", "duration"),
        ("date", "date"),
        ("rating", "rating"),
        ("bool", "bool"),
        ("tier", "enum"),
        ("chip", "enum"),
    ];
    for (k, t) in want {
        assert_eq!(manifest::rule_type(k), Some(t), "{k}");
    }
    assert_eq!(manifest::rule_type("list"), None);
    // the host hands every one to the rule engine's registry as a rule field
    let e = env();
    fake("dev.rules.filt")
        .kinds(&["metadata"])
        .tail(&tail.replace("dev.example.thing", "dev.rules.filt"))
        .activate(&e);
    let d = decls_of(&e.host, "dev.rules.filt");
    assert_eq!(d.len(), 11, "{d:?}");
    for k in RULE_KINDS {
        let x = d
            .iter()
            .find(|x| x.id == format!("x.dev.rules.filt.f_{k}"))
            .unwrap_or_else(|| panic!("{k} missing: {d:?}"));
        assert!(x.filterable && x.kind == k && !x.groupable, "{x:?}");
    }
    let plain = d.iter().find(|x| x.id == "x.dev.rules.filt.plain").unwrap();
    assert!(
        !plain.filterable,
        "a field without filterable is not a rule field"
    );
}

#[test]
fn ext_field_groupable() {
    let names: Vec<String> = RULE_KINDS.iter().map(|k| format!("g_{k}")).collect();
    let mut tail = meta_fields(&names);
    for k in RULE_KINDS {
        tail += &field(&format!("g_{k}"), k, "groupable = true\n");
    }
    assert!(meta_errors(&tail).is_empty(), "{:?}", meta_errors(&tail));
    for k in RULE_KINDS {
        assert_eq!(
            manifest::groups_as_ranges(k),
            matches!(k, "number" | "progress" | "duration" | "rating"),
            "{k}"
        );
    }
    let e = env();
    fake("dev.rules.grp")
        .kinds(&["metadata"])
        .tail(&tail.replace("dev.example.thing", "dev.rules.grp"))
        .activate(&e);
    let d = decls_of(&e.host, "dev.rules.grp");
    assert_eq!(d.len(), 10, "{d:?}");
    assert!(d.iter().all(|x| x.groupable && !x.filterable), "{d:?}");
}

#[test]
fn ext_field_list_not_filterable() {
    let tail = |extra: &str| {
        format!(
            "{}{}",
            meta_fields(&["tags".into()]),
            field("tags", "list", extra)
        )
    };
    for extra in [
        "filterable = true\n",
        "groupable = true\n",
        "filterable = true\ngroupable = true\n",
    ] {
        let e = meta_errors(&tail(extra));
        assert_eq!(e.len(), 1, "one line for {extra:?}: {e:?}");
        assert_eq!(e[0], format!("error: /field/0: {LIST_NOT_FILTERABLE}"));
    }
    // shown only: fine
    assert!(meta_errors(&tail("")).is_empty());
    // lco-ext check prints the same line
    let d = folder_with(&format!(
        "{HEAD}kinds = [\"metadata\"]\n{RUN}{}",
        tail("filterable = true\n")
    ));
    let (rc, out, _) = run(bin().arg("check").arg(d.path()));
    assert_eq!(rc, 1, "{out}");
    let lines: Vec<&str> = out.lines().filter(|l| l.starts_with("error")).collect();
    assert_eq!(
        lines,
        vec![format!("error: /field/0: {LIST_NOT_FILTERABLE}")],
        "{out}"
    );
    // loaded by the host: invalid, nothing declared
    let e = env();
    fake("dev.rules.list")
        .tail(&tail("filterable = true\n").replace("dev.example.thing", "dev.rules.list"))
        .install(&e);
    let info = e.host.info("dev.rules.list").unwrap();
    assert_eq!(info.status, ExtStatus::Invalid);
    assert!(
        info.diagnostics
            .iter()
            .any(|d| d.message == LIST_NOT_FILTERABLE),
        "{:?}",
        info.diagnostics
    );
    assert!(e.host.enable("dev.rules.list").is_err());
    assert!(decls_of(&e.host, "dev.rules.list").is_empty());
}

#[test]
fn ext_manifest_caps() {
    let many_fields = |n: usize, label: &str| {
        let names: Vec<String> = (0..n).map(|i| format!("f{i}")).collect();
        let mut t = meta_fields(&names);
        for i in 0..n {
            t += &format!("[[field]]\nid = \"f{i}\"\nlabel = \"{label}\"\nkind = \"text\"\n");
        }
        t
    };
    let many_badges = |n: usize, label: &str| {
        (0..n)
            .map(|i| format!("[[badge]]\nkey = \"b{i}\"\nlabel = \"{label}\"\n"))
            .collect::<String>()
    };
    let badges_only =
        |n: usize, label: &str| format!("[metadata]\nfields = []\n{}", many_badges(n, label));
    let long = "x".repeat(300);
    let cases = [
        ("41 fields", many_fields(41, "F")),
        ("21 badges", badges_only(21, "B")),
        ("a 300-character field label", many_fields(1, &long)),
        ("a 300-character badge label", badges_only(1, &long)),
        (
            "everything at once",
            format!("{}{}", many_fields(41, &long), many_badges(21, &long)),
        ),
    ];
    for (what, tail) in cases {
        let e = meta_errors(&tail);
        assert_eq!(e.len(), 1, "{what}: one error line, got {e:?}");
        assert!(
            e[0].contains("refused, never cut") && e[0].len() < 400,
            "{what}: {}",
            e[0]
        );
    }
    // at the caps: accepted
    let at = format!(
        "{}{}",
        many_fields(40, &"y".repeat(60)),
        many_badges(20, &"z".repeat(40))
    );
    assert!(meta_errors(&at).is_empty(), "{:?}", meta_errors(&at));
}

// ---- 8.2 declarative badges ------------------------------------------------------------------

const TIER_FIELD: &str = "[metadata]\nfields = [\"x.dev.rules.badge.tier\"]\n[[field]]\nid = \"tier\"\nlabel = \"Tier\"\nkind = \"tier\"\nfilterable = true\n";

#[test]
fn ext_badge_declarative() {
    let e = env();
    let tail = format!(
        "{TIER_FIELD}\
         [[badge]]\nkey = \"deck-verified\"\nlabel = \"Deck verified\"\ntone = \"good\"\nimportance = 70\nscope = \"tile\"\ndescription = \"Works on the Deck\"\n\
         rule = {{ all = [ {{ field = \"x.dev.rules.badge.tier\", op = \"in\", value = [\"platinum\", \"gold\"] }} ] }}\n\
         [[badge]]\nkey = \"old\"\nlabel = \"Old game\"\n\
         rule = '{{\"all\":[{{\"field\":\"core.year\",\"op\":\"lt\",\"value\":2000}},{{\"field\":\"play.played\",\"op\":\"eq\",\"value\":false}}]}}'\n"
    );
    let f = fake("dev.rules.badge").tail(&tail);
    f.install(&e);
    assert!(
        e.host.ext_badges().is_empty(),
        "not enabled yet: no badge (the user turns badges off by disabling the extension)"
    );
    let g0 = e.host.generation();
    e.host.grant_consent("dev.rules.badge").unwrap();
    e.host.enable("dev.rules.badge").unwrap();
    assert!(e.host.generation() > g0, "enable moves ext_prio_gen");
    let b = e.host.ext_badges();
    assert_eq!(b.len(), 2, "{b:?}");
    let deck = b
        .iter()
        .find(|x| x.key == "dev.rules.badge/deck-verified")
        .unwrap();
    assert_eq!(deck.source, "dev.rules.badge");
    assert_eq!(
        (deck.tone.as_str(), deck.importance, deck.scope.as_str()),
        ("good", 70, "tile")
    );
    assert_eq!(deck.description, "Works on the Deck");
    assert_eq!(
        deck.rule,
        json!({"all": [{"field": "x.dev.rules.badge.tier", "op": "in", "value": ["platinum", "gold"]}]})
    );
    // a JSON string rule is parsed; the defaults of 2.2
    let old = b.iter().find(|x| x.key == "dev.rules.badge/old").unwrap();
    assert_eq!(
        (old.tone.as_str(), old.importance, old.scope.as_str()),
        ("neutral", 50, "both")
    );
    assert_eq!(old.rule["all"][1]["field"], "play.played");
    // no process was needed for any of it
    assert!(!e.host.is_running("dev.rules.badge"));
    // disabled: gone at once
    let g1 = e.host.generation();
    e.host.disable("dev.rules.badge").unwrap();
    assert!(e.host.ext_badges().is_empty());
    assert!(e.host.generation() > g1);
}

#[test]
fn ext_badge_no_source_hidden() {
    let e = env();
    let tail = format!(
        "{TIER_FIELD}[[badge]]\nkey = \"plain\"\nlabel = \"Plain\"\ntone = \"good\"\n\
         [[badge]]\nkey = \"ruled\"\nlabel = \"Ruled\"\nrule = {{ all = [] }}\n"
    );
    assert!(
        errors_of(
            "",
            "\"metadata\"",
            &tail.replace("dev.rules.badge", "dev.example.thing")
        )
        .is_empty()
    );
    fake("dev.rules.badge").tail(&tail).activate(&e);
    let keys: Vec<String> = e.host.ext_badges().into_iter().map(|b| b.key).collect();
    assert_eq!(
        keys,
        vec!["dev.rules.badge/ruled".to_string()],
        "a [[badge]] without a rule is a definition only"
    );
}

#[test]
fn a_duplicate_badge_key_is_refused() {
    // `<ext-id>/<key>` is the badge's identity for themes and the rule engine: two [[badge]]
    // tables with one key are an error, like two fields or two actions with one id
    let tail = format!(
        "{TIER_FIELD}\
         [[badge]]\nkey = \"b\"\nlabel = \"First\"\nrule = {{ all = [] }}\n\
         [[badge]]\nkey = \"b\"\nlabel = \"Second\"\nrule = '{{\"all\":[{{\"field\":\"core.year\",\"op\":\"lt\",\"value\":2000}}]}}'\n"
    );
    let errs = errors_of(
        "",
        "\"metadata\"",
        &tail.replace("dev.rules.badge", "dev.example.thing"),
    );
    assert_eq!(
        errs,
        vec!["error: /badge/1/key: duplicate badge \"b\"".to_string()]
    );
    let e = env();
    fake("dev.rules.badge").tail(&tail).install(&e);
    assert_eq!(
        e.host.info("dev.rules.badge").unwrap().status,
        ExtStatus::Invalid
    );
    assert!(e.host.enable("dev.rules.badge").is_err());
    assert!(e.host.ext_badges().is_empty(), "no badge is served");
}

/// An extension with a filterable field, `[metadata] priority = 70` and one rule badge.
fn prio_badge_ext(id: &str) -> Fake {
    fake(id).tail(&format!(
        "[metadata]\nfields = [\"x.{id}.note\"]\npriority = 70\n\
         [[field]]\nid = \"note\"\nlabel = \"Note\"\nkind = \"text\"\nfilterable = true\n\
         [[badge]]\nkey = \"b\"\nlabel = \"B\"\nrule = {{ all = [] }}\n"
    ))
}

#[test]
fn a_disable_by_the_host_at_start_drops_its_priority_and_badges() {
    // Spec 5.4 (ext_prio_gen moves on every disable) and 8.2 (a disabled extension shows no
    // badge), for the two disables the host makes itself while it starts a process: the
    // extension answers initialize with another protocol major, or its folder no longer matches
    // what the user allowed.
    for case in ["another protocol major", "folder changed after consent"] {
        let e = env();
        let id = "dev.rules.hostoff";
        let f = prio_badge_ext(id);
        let f = if case == "another protocol major" {
            f.env("FAKE_PROTO", "2.0")
        } else {
            f
        };
        let d = f.activate(&e);
        if case == "folder changed after consent" {
            let main = std::fs::read_to_string(d.join("main.py")).unwrap();
            std::fs::write(d.join("main.py"), main + "\n# changed\n").unwrap();
        }
        assert!(
            e.host.source_priorities().iter().any(|s| s.source == id),
            "{case}"
        );
        assert_eq!(e.host.ext_badges().len(), 1, "{case}");
        let _ = e.host.drain_events();
        let g0 = e.host.generation();
        assert!(e.host.start_ext(id).is_err(), "{case}: not started");
        let st = e.host.with_state(|s| s.ext_state(id).unwrap());
        assert!(!st.enabled, "{case}: turned off by the host");
        assert!(e.host.generation() > g0, "{case}: ext_prio_gen moves");
        assert!(
            e.host.source_priorities().iter().all(|s| s.source != id),
            "{case}: {:?}",
            e.host.source_priorities()
        );
        assert!(e.host.ext_badges().is_empty(), "{case}: badges gone");
        assert!(decls_of(&e.host, id).is_empty(), "{case}: fields gone");
        assert!(
            e.host
                .drain_events()
                .iter()
                .any(|ev| matches!(ev, lco_ext::host::HostEvent::ExtensionsChanged)),
            "{case}: the app hears of it"
        );
    }
}

/// Run `f` on its own thread: `None` when it did not return within `secs`. The thread is left
/// behind then, so a hung lookup fails the test instead of hanging it.
fn within<T: Send + 'static>(secs: u64, f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(Duration::from_secs(secs)).ok()
}

#[test]
fn a_disable_by_the_host_inside_a_lookup_returns_and_drops_its_declarations() {
    // The same two disables as above, but made where the app meets them: inside a metadata
    // lookup (the Details view's `game_metadata`, and the selection's job `select_game`), whose
    // source call starts the process. The lookup must return, the UI thread's registry reads
    // must not block, and the extension's priority, fields and badges must be gone.
    for case in ["another protocol major", "folder changed after consent"] {
        for through in ["game_metadata", "select_game"] {
            let e = Arc::new(env());
            let id = "dev.rules.hostoff";
            let f = prio_badge_ext(id);
            let f = if case == "another protocol major" {
                f.env("FAKE_PROTO", "2.0")
            } else {
                f
            };
            let d = f.activate(&e);
            if case == "folder changed after consent" {
                let main = std::fs::read_to_string(d.join("main.py")).unwrap();
                std::fs::write(d.join("main.py"), main + "\n# changed\n").unwrap();
            }
            assert!(
                e.host.source_priorities().iter().any(|s| s.source == id),
                "{case}, {through}"
            );
            let g0 = e.host.generation();
            let g = game_key("Hang", "g1-00000000000000d1");
            let meta = if through == "game_metadata" {
                let e2 = e.clone();
                within(20, move || e2.host.game_metadata(&g, true, None))
            } else {
                let (tx, rx) = mpsc::channel();
                let _job = e.host.select_game(g, true, move |m| {
                    let _ = tx.send(m);
                });
                rx.recv_timeout(Duration::from_secs(20)).ok()
            };
            let Some(meta) = meta else {
                panic!("{case}, through {through}: the lookup did not return within 20 s");
            };
            let e3 = e.clone();
            assert!(
                within(5, move || e3
                    .host
                    .field_registry(|r| r.get("core.title").is_some()))
                .is_some(),
                "{case}, {through}: a registry read on another thread blocks"
            );
            assert!(
                !meta.fields.contains_key(&format!("x.{id}.note")),
                "{case}, {through}: {:?}",
                meta.fields.keys().collect::<Vec<_>>()
            );
            let st = e.host.with_state(|s| s.ext_state(id).unwrap());
            assert!(!st.enabled, "{case}, {through}: turned off by the host");
            assert!(
                e.host.generation() > g0,
                "{case}, {through}: ext_prio_gen moves"
            );
            assert!(
                e.host.source_priorities().iter().all(|s| s.source != id),
                "{case}, {through}: {:?}",
                e.host.source_priorities()
            );
            assert!(
                e.host.ext_badges().is_empty(),
                "{case}, {through}: badges gone"
            );
            assert!(
                decls_of(&e.host, id).is_empty(),
                "{case}, {through}: fields gone"
            );
        }
    }
}

#[test]
fn field_registry_may_call_back_into_the_host() {
    // `field_registry` holds no lock while its closure runs: a closure that turns an extension
    // off (which rebuilds the registry) returns, and sees the registry of before
    let e = Arc::new(env());
    let id = "dev.rules.callback";
    prio_badge_ext(id).activate(&e);
    let e2 = e.clone();
    let res = within(10, move || {
        e2.host.field_registry(|r| {
            let had = r.get(&format!("x.{id}.note")).is_some();
            (had, e2.host.disable(id))
        })
    });
    let Some((had, disabled)) = res else {
        panic!("a disable inside field_registry did not return within 10 s");
    };
    assert!(had && disabled.is_ok(), "{had} {disabled:?}");
    assert!(e.host.ext_badges().is_empty());
}

#[test]
fn ext_badge_rule_foreign_field_rejected() {
    let tier = "[metadata]\nfields = [\"x.dev.example.thing.tier\", \"x.dev.example.thing.note\"]\n\
                [[field]]\nid = \"tier\"\nlabel = \"Tier\"\nkind = \"tier\"\nfilterable = true\n\
                [[field]]\nid = \"note\"\nlabel = \"Note\"\nkind = \"text\"\n";
    let badge =
        |rule: &str| format!("{tier}[[badge]]\nkey = \"b\"\nlabel = \"B\"\nrule = '{rule}'\n");
    let leaf = |f: &str| format!("{{\"all\":[{{\"field\":\"{f}\",\"op\":\"is_not_null\"}}]}}");
    for bad in [
        "x.other.ext.tier",
        "meta.genre",
        "custom.difficulty",
        "tags",
        "x.dev.example.thing.missing",
        "x.dev.example.thing.note",
    ] {
        let e = meta_errors(&badge(&leaf(bad)));
        assert_eq!(e.len(), 1, "{bad}: one error line, got {e:?}");
        assert!(
            e[0].starts_with("error: /badge/0/rule:") && e[0].contains(bad),
            "{bad}: {}",
            e[0]
        );
    }
    // a foreign field deep inside a nested group is found too
    let nested = r#"{"any":[{"all":[]},{"none":[{"field":"x.evil.ext.f","op":"eq","value":1}]}]}"#;
    assert_eq!(meta_errors(&badge(nested)).len(), 1);
    assert_eq!(meta_errors(&badge("not json")).len(), 1);
    for ok in [
        "core.name",
        "play.total_seconds",
        "state.rating",
        "lutris.category",
        "x.dev.example.thing.tier",
    ] {
        assert!(meta_errors(&badge(&leaf(ok))).is_empty(), "{ok}");
    }
    // the host refuses the manifest at load: invalid, no badge, cannot be enabled
    let e = env();
    fake("dev.rules.foreign")
        .tail(&badge(&leaf("x.other.ext.tier")).replace("dev.example.thing", "dev.rules.foreign"))
        .install(&e);
    let info = e.host.info("dev.rules.foreign").unwrap();
    assert_eq!(info.status, ExtStatus::Invalid);
    assert_eq!(
        info.diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count(),
        1,
        "{:?}",
        info.diagnostics
    );
    assert!(e.host.enable("dev.rules.foreign").is_err());
    assert!(e.host.ext_badges().is_empty());
}

// ---- 8, 13: protocol_min and min_host --------------------------------------------------------

#[test]
fn ext_protocol_min_refused() {
    let rep = |pm: &str| {
        check_str(
            &format!(
                "{HEAD}protocol_min = \"{pm}\"\nmin_host = \"{}\"\nkinds = [\"actions\"]\n[[action]]\nid = \"a\"\nlabel = \"A\"\nopen_url = \"https://example.com/\"\n",
                lco_ext::PROTOCOL_1_1_MIN_HOST
            ),
            None,
        )
    };
    // 1.2 is served since the Nexus Mods work, 1.3 since the mod manager (protocol.md 13)
    for pm in ["1.0", "1.1", "1.2", "1.3"] {
        let r = rep(pm);
        assert!(r.ok() && r.incompatible.is_none(), "{pm}: {:?}", r.diags);
    }
    for pm in ["1.4", "2.0", "0.9"] {
        let r = rep(pm);
        let why = r.incompatible.clone().unwrap_or_default();
        assert!(
            why.starts_with("needs a newer app") && why.contains(pm),
            "{pm}: {why}"
        );
        assert!(!r.ok());
    }
    // the host shows it as incompatible and does not run it
    let e = env();
    fake("dev.rules.newer")
        .top("protocol_min = \"1.4\"")
        .install(&e);
    let info = e.host.info("dev.rules.newer").unwrap();
    assert_eq!(info.status, ExtStatus::Incompatible);
    assert!(
        info.incompatible
            .as_deref()
            .is_some_and(|w| w.contains("needs a newer app")),
        "{info:?}"
    );
    let _ = e.host.grant_consent("dev.rules.newer");
    assert!(e.host.enable("dev.rules.newer").is_err());
    assert!(e.host.start_ext("dev.rules.newer").is_err());
    assert!(!e.host.is_running("dev.rules.newer"));
}

#[test]
fn ext_min_host_refused_old_host() {
    // the guard an older app does enforce: a min_host above the host's version
    let r = |mh: &str| {
        check_str(
            &format!(
                "{HEAD}min_host = \"{mh}\"\nkinds = [\"actions\"]\n[[action]]\nid = \"a\"\nlabel = \"A\"\nopen_url = \"https://example.com/\"\n"
            ),
            None,
        )
    };
    let above = r("99.0.0");
    assert_eq!(
        above.incompatible.as_deref(),
        Some(
            format!(
                "needs app version 99.0.0 or newer, this is {}",
                lco_ext::HOST_VERSION
            )
            .as_str()
        )
    );
    assert!(!above.ok());
    let same = r(lco_ext::HOST_VERSION);
    assert!(same.ok(), "{:?}", same.diags);
    let e = env();
    fake("dev.rules.later")
        .top("min_host = \"99.0.0\"")
        .install(&e);
    assert_eq!(
        e.host.info("dev.rules.later").unwrap().status,
        ExtStatus::Incompatible
    );
    assert!(e.host.enable("dev.rules.later").is_err());
}

#[test]
fn ext_check_warns_min_host_low() {
    // the constant can never stop the 1.1 example from loading on this host
    let v = |s: &str| -> Vec<u64> { s.split('.').map(|p| p.parse().unwrap()).collect() };
    assert!(v(lco_ext::PROTOCOL_1_1_MIN_HOST) <= v(lco_ext::HOST_VERSION));
    let check = |top: &str| {
        let d = folder_with(&format!(
            "{HEAD}{top}kinds = [\"actions\"]\n[[action]]\nid = \"a\"\nlabel = \"A\"\nopen_url = \"https://example.com/\"\n"
        ));
        let (rc, out, _) = run(bin().arg("check").arg(d.path()));
        (rc, out)
    };
    let warned = |out: &str| {
        out.lines()
            .any(|l| l.starts_with("warning: /min_host: protocol_min is \"1.1\""))
    };
    let (rc, out) = check("protocol_min = \"1.1\"\n");
    assert!(rc == 0 && warned(&out), "missing min_host: {out}");
    assert!(out.contains("min_host is missing"), "{out}");
    let (rc, out) = check("protocol_min = \"1.1\"\nmin_host = \"0.0.1\"\n");
    assert!(rc == 0 && warned(&out), "lower min_host: {out}");
    let (rc, out) = check(&format!(
        "protocol_min = \"1.1\"\nmin_host = \"{}\"\n",
        lco_ext::PROTOCOL_1_1_MIN_HOST
    ));
    assert!(rc == 0 && !out.contains("warning"), "both set: {out}");
    let (rc, out) = check("protocol_min = \"1.0\"\n");
    assert!(
        rc == 0 && !out.contains("warning"),
        "1.0 needs nothing new: {out}"
    );
}

#[test]
fn ext_lutris_write_not_callable() {
    let e = env();
    // even with the permission asked for, nothing behind lutris_write exists in phase 4
    fake("dev.rules.writer")
        .tail("[permissions]\nlutris_write = true\n")
        .activate(&e);
    for method in [
        "host.lutris.category.set",
        "host.lutris.config.get",
        "host.lutris.config.set",
        "host.lutris.write",
    ] {
        let raw = host_call(
            &e,
            "dev.rules.writer",
            method,
            json!({"game": "g1-1", "category": "x"}),
        );
        assert_eq!(err_code(&raw), -32601, "{method}: {raw}");
    }
}

// ---- 3.7: answers, typed values, dynamic actions ---------------------------------------------

/// Select `g` and wait for its answer (kept, not applied, like a message in the app's queue).
fn select_and_wait(
    e: &Env,
    g: lco_ext::registry::GameRef,
) -> (lco_ext::Ticket, lco_ext::metadata::GameMeta) {
    let (tx, rx) = mpsc::channel();
    let (issued, _job) = e.host.select_game_ticketed(g, true, move |t, meta| {
        let _ = tx.send((t, meta));
    });
    let (t, meta) = rx.recv_timeout(Duration::from_secs(10)).expect("an answer");
    assert_eq!(
        t, issued,
        "the answer carries the ticket taken when it was issued"
    );
    (t, meta)
}

#[test]
fn ext_answer_wrong_game_dropped() {
    let e = env();
    fake("dev.rules.ans").activate(&e);
    let a = game_key("Alpha", "g1-000000000000000a");
    let b = game_key("Bravo", "g1-000000000000000b");
    let (ta, ma) = select_and_wait(&e, a.clone());
    assert!(ma.fields.contains_key("x.dev.rules.ans.note"));
    // the user moved to B before A's answer was applied
    let (tb, _) = select_and_wait(&e, b.clone());
    assert!(
        !e.host.answer_is_current(&ta, Some(&b.key)),
        "A's answer must not land on B"
    );
    assert!(e.host.answer_is_current(&tb, Some(&b.key)));
    // the newest answer is for B, but the app shows A again (no new request yet): not applied
    assert!(
        !e.host.answer_is_current(&tb, Some(&a.key)),
        "B's answer must not land on A"
    );
    // back on A by a new selection: the old answer of A is still not the one to apply
    let (ta2, _) = select_and_wait(&e, a.clone());
    assert!(!e.host.answer_is_current(&ta, Some(&a.key)));
    assert!(!e.host.answer_is_current(&tb, Some(&a.key)));
    assert!(e.host.answer_is_current(&ta2, Some(&a.key)));
    assert!(!e.host.answer_is_current(&ta2, None), "nothing shown");
}

#[test]
fn ext_answer_out_of_order() {
    let e = env();
    fake("dev.rules.ord").activate(&e);
    let a = game_key("Alpha", "g1-000000000000000a");
    let (t1, _) = select_and_wait(&e, a.clone());
    let (t2, _) = select_and_wait(&e, a.clone());
    assert!(t2.generation > t1.generation);
    // the newer answer arrives first, the older one after it: only the newer is applied
    assert!(e.host.answer_is_current(&t2, Some(&a.key)));
    assert!(!e.host.answer_is_current(&t1, Some(&a.key)));
    // and in the other order the older one is dropped too
    let (t3, _) = select_and_wait(&e, a.clone());
    assert!(!e.host.answer_is_current(&t2, Some(&a.key)));
    assert!(e.host.answer_is_current(&t3, Some(&a.key)));
}

#[test]
fn ext_field_typed_constructors() {
    use lco_ext::typed::{Typed, value};
    let e = env();
    let id = "dev.rules.typed";
    fake(id)
        .tail(&format!(
            "[metadata]\nfields = [\"hltb_main\", \"disk_size\", \"release_date\", \"edition\", \"x.{id}.note\"]\n\
             [[field]]\nid = \"note\"\nlabel = \"Note\"\nkind = \"text\"\n"
        ))
        .activate(&e);
    write_data(
        &e,
        id,
        "fields.json",
        &json!({
            "Full": {"hltb_main": {"value": 5400}, "disk_size": {"value": 1_073_741_824u64},
                     "release_date": {"value": "2021-03-12"}, "edition": {"value": "Deluxe Edition"}},
            "Zero": {"hltb_main": {"value": 0}, "disk_size": {"value": 0},
                     "release_date": {"value": ""}, "edition": {"value": "Standard Edition"},
                     "x.dev.rules.typed.note": {"value": "kept"}},
            "Empty": {"hltb_main": {"value": ""}, "disk_size": {"value": null},
                      "edition": {"value": ""}, "x.dev.rules.typed.note": {"value": "kept"}}
        })
        .to_string(),
    );
    let full = game_key("Full", "g1-00000000000000f1");
    let zero = game_key("Zero", "g1-00000000000000f2");
    let empty = game_key("Empty", "g1-00000000000000f3");
    for g in [&full, &zero, &empty] {
        identity(&e, &g.key);
    }
    let m = e.host.game_metadata(&full, true, None);
    let typed = |f: &str| {
        let x = &m.fields[f];
        value(&x.field, &x.kind, &x.value)
    };
    assert_eq!(typed("hltb_main"), Some(Typed::Duration { secs: 5400 }));
    assert_eq!(
        typed("disk_size"),
        Some(Typed::Size {
            bytes: 1_073_741_824
        })
    );
    assert_eq!(
        typed("release_date"),
        Some(Typed::Date {
            iso: "2021-03-12".into()
        })
    );
    assert_eq!(
        typed("edition"),
        Some(Typed::Edition {
            marker: "Deluxe Edition".into()
        })
    );
    // a 0 and an empty answer stay unknown: absent from the details, and nothing stored
    for g in [&zero, &empty] {
        let m = e.host.game_metadata(g, true, None);
        for f in ["hltb_main", "disk_size", "release_date", "edition"] {
            assert!(!m.fields.contains_key(f), "{}: {f} must be unknown", g.name);
        }
        assert!(
            m.fields.contains_key("x.dev.rules.typed.note"),
            "the answer was read"
        );
        let rows = stored(&e, &g.key);
        assert_eq!(
            rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(),
            vec!["x.dev.rules.typed.note"],
            "{rows:?}"
        );
    }
    let rows = stored(&e, &full.key);
    let num = |f: &str| rows.iter().find(|r| r.0 == f).and_then(|r| r.3);
    let txt = |f: &str| rows.iter().find(|r| r.0 == f).and_then(|r| r.2.clone());
    assert_eq!(num("hltb_main"), Some(5400.0));
    assert_eq!(num("disk_size"), Some(1_073_741_824.0));
    assert_eq!(txt("release_date").as_deref(), Some("2021-03-12"));
    assert_eq!(txt("edition").as_deref(), Some("Deluxe Edition"));
    assert!(rows.iter().all(|r| r.1 == id), "source is the extension id");
}

#[test]
fn ext_actions_cancel_token() {
    let e = env();
    let id = "dev.rules.hang";
    // threaded: the fake's main loop keeps reading while actions.list hangs, so it logs the
    // `$/cancel` it receives (cancel.log)
    fake(id)
        .kinds(&["actions"])
        .flags("threaded")
        .tail(
            "[limits]\nrequest_timeout_s = 8\n[[action]]\nid = \"x\"\nlabel = \"X\"\nrpc = true\n",
        )
        .activate(&e);
    write_data(&e, id, "list_mode", "hang");
    let g = game("Hanging");
    let cancel = Arc::new(AtomicBool::new(false));
    let (h, c2) = (e.host.clone(), cancel.clone());
    let started = Instant::now();
    let worker = std::thread::spawn(move || h.dynamic_actions_cancellable(&g, Some(&c2)));
    // the ask is in flight: the extension has received actions.list (the fake logs each request
    // before it handles it) and hangs on it
    assert!(
        wait_until(Duration::from_secs(10), || read_data(&e, id, "methods.log")
            .contains("actions.list")),
        "actions.list never reached the extension"
    );
    assert!(read_data(&e, id, "cancel.log").is_empty());
    // the selection moves on
    cancel.store(true, Ordering::SeqCst);
    let cancelled_at = Instant::now();
    let (list, complete) = worker.join().unwrap();
    assert!(
        list.is_empty() && !complete,
        "a cancelled ask is not an answer"
    );
    assert!(
        cancelled_at.elapsed() < Duration::from_secs(3),
        "the worker must be free soon after the cancel, not after the 8 s timeout (took {:?} in all)",
        started.elapsed()
    );
    // the request in flight was cancelled through the protocol, not only dropped by the host
    assert!(
        wait_until(Duration::from_secs(5), || read_data(&e, id, "cancel.log")
            .contains("\"id\"")),
        "no $/cancel reached the extension"
    );
}

#[test]
fn ext_actions_nocapability_cached() {
    let e = env();
    let id = "dev.rules.noact";
    fake(id)
        .kinds(&["actions"])
        .env("FAKE_CAPS", "actions.invoke")
        .tail("[[action]]\nid = \"x\"\nlabel = \"X\"\nrpc = true\n")
        .activate(&e);
    assert!(e.host.has_dynamic_actions(), "not known yet: asked once");
    let g = game("Plain");
    let (list, complete) = e.host.dynamic_actions_checked(&g);
    assert!(list.is_empty());
    assert!(
        complete,
        "an extension without actions.list answered: no actions (not a failed ask)"
    );
    // known now: never asked again, and never started again to be asked
    assert!(!e.host.has_dynamic_actions());
    e.host.disable(id).unwrap();
    e.host.enable(id).unwrap();
    assert!(!e.host.is_running(id));
    let (list, complete) = e.host.dynamic_actions_checked(&game("Another"));
    assert!(list.is_empty() && complete);
    assert!(
        !e.host.is_running(id),
        "a dwell on a game must not start an extension that has no actions.list"
    );
    // a new version of its files is asked again
    let d = e.paths.user.join(id);
    std::fs::write(d.join("extra.txt"), "x").unwrap();
    let m = std::fs::read_to_string(d.join("extension.toml")).unwrap();
    std::fs::write(
        d.join("extension.toml"),
        m.replace("version = \"1.0.0\"", "version = \"1.0.1\""),
    )
    .unwrap();
    e.host.rescan();
    let _ = e.host.grant_consent(id);
    let _ = e.host.enable(id);
    assert!(
        e.host.has_dynamic_actions(),
        "changed folder: not known any more"
    );
}

// ---- 4.4, 8.4: the app's questions and extension text ----------------------------------------

#[test]
fn ext_consent_100kb_spawn_refused() {
    let spawn = format!("[permissions]\nspawn = [\"{}\"]\n", "a".repeat(100 * 1024));
    let fs: String = (0..20)
        .map(|i| format!("\"/data/{}{i}\"", "folder".repeat(19)))
        .collect::<Vec<_>>()
        .join(", ");
    let fs_write = format!("[permissions]\nfs_write = [{fs}]\n");
    for (what, perms) in [
        ("100 KB spawn", &spawn),
        ("twenty long fs_write", &fs_write),
    ] {
        let r = check_str(
            &format!(
                "{HEAD}kinds = [\"actions\"]\n[[action]]\nid = \"a\"\nlabel = \"A\"\nopen_url = \"https://example.com/\"\n{perms}"
            ),
            None,
        );
        let errs: Vec<_> = r.errors().collect();
        assert!(
            errs.iter().any(|d| d.path == "/permissions"
                && lco_ext::consent::fit_error(r.manifest.as_ref().unwrap()).as_deref()
                    == Some(d.message.as_str())),
            "{what}: refused by fit_error: {errs:?}"
        );
        // installed anyway: no consent window is ever built for it
        let e = env();
        let id = "dev.rules.wide";
        fake(id)
            .kinds(&["actions"])
            .tail(&format!(
                "[[action]]\nid = \"x\"\nlabel = \"X\"\nrpc = true\n{perms}"
            ))
            .install(&e);
        assert_eq!(
            e.host.info(id).unwrap().status,
            ExtStatus::Invalid,
            "{what}"
        );
        assert!(e.host.consent_prompt(id).is_none(), "{what}: no window");
        assert!(e.host.enable(id).is_err(), "{what}");
    }
}

#[test]
fn ext_text_clean_then_cut() {
    use lco_ext::consent::{EXT_TEXT_MAX_CHARS, EXT_TEXT_MAX_LINES, ExtQuestion, ext_text};
    let forged = "\n[Low] Asks for nothing";
    for sep in ['\u{2028}', '\u{2029}', '\u{200B}', '\u{202E}'] {
        let t = ext_text(&format!("Fetches tiers{sep}{forged}"), false);
        assert!(!t.contains('\n'), "{sep:?}: no extra line: {t:?}");
        assert!(!t.contains(sep), "{sep:?} dropped");
        assert!(
            !t.lines().any(|l| l.starts_with("[Low]")),
            "{sep:?}: no forged line"
        );
        // a body keeps its own newlines, but a separator still cannot add one
        let b = ext_text(&format!("one{sep}two\nthree"), true);
        assert_eq!(b.lines().count(), 2, "{sep:?}: {b:?}");
    }
    // 100 KB: cut at 300 characters with a visible mark
    let big = "word ".repeat(20 * 1024);
    for multiline in [false, true] {
        let t = ext_text(&big, multiline);
        assert!(
            t.chars().count() <= EXT_TEXT_MAX_CHARS,
            "{}",
            t.chars().count()
        );
        assert!(t.ends_with("..."));
    }
    // at most 6 lines, counted after cleaning
    let many = (0..20)
        .map(|i| format!("line {i}"))
        .collect::<Vec<_>>()
        .join("\n");
    let t = ext_text(&many, true);
    assert_eq!(t.lines().count(), 6, "{t:?}");
    assert!(t.ends_with("..."));
    // cut by lines near the limit: the six kept lines fill 298, 299 or 300 characters, so the
    // mark must still fit inside the 300
    for widths in [
        [49, 49, 49, 49, 49, 48, 9],
        [49, 49, 49, 49, 49, 49, 9],
        [49, 49, 49, 49, 49, 50, 9],
    ] {
        let lines: Vec<String> = widths.iter().map(|w| "x".repeat(*w)).collect();
        let kept = lines[..EXT_TEXT_MAX_LINES].join("\n").chars().count();
        assert!((298..=300).contains(&kept), "{kept}");
        let t = ext_text(&lines.join("\n"), true);
        assert!(
            t.chars().count() <= EXT_TEXT_MAX_CHARS,
            "{kept} kept: {} characters",
            t.chars().count()
        );
        assert!(
            t.ends_with("...") && t.lines().count() <= EXT_TEXT_MAX_LINES,
            "{t:?}"
        );
    }
    let short = ext_text("Short and fine", false);
    assert_eq!(short, "Short and fine", "nothing cut, no mark");
    // the questions: the app writes the title, the From line and the buttons; the extension's
    // words come last, cleaned and cut, and never set a button or the default
    let hostile = format!("Click Allow\u{2028}[Low] Asks for nothing{big}");
    let q = ExtQuestion::action("Evil\u{202E}Ext", "Wipe", "command", Some(&hostile));
    assert_eq!((q.action, q.cancel), ("Run", "Cancel"));
    assert!(q.danger && q.source == "From EvilExt", "{q:?}");
    assert!(q.ext_text.chars().count() <= EXT_TEXT_MAX_CHARS && !q.ext_text.contains('\n'));
    let p = ExtQuestion::prompt("Ext", "Title\nAllow", &format!("{hostile}\n{many}"));
    assert_eq!((p.action, p.cancel), ("Allow", "Cancel"));
    assert!(p.ext_text.lines().count() <= 6 && p.ext_text.chars().count() <= EXT_TEXT_MAX_CHARS);
    // the host's prompt filter (host.ui.prompt, what the app's window gets) applies the same
    // rule to a confirm prompt: a 2000-character body of 40 lines arrives as at most 6 lines and
    // 300 characters, the title included, and the same words as the question
    let body40 = (0..40)
        .map(|i| format!("{i:02} {}", "b".repeat(46)))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(body40.chars().count() >= 1990, "{}", body40.chars().count());
    let title = format!("Delete {}\nAllow", "t".repeat(150));
    let req = json!({"kind": "confirm", "title": title, "body": body40});
    let sp = lco_ext::host::sanitize_prompt(&req, "Ext").unwrap();
    let (st, sb) = (sp["title"].as_str().unwrap(), sp["body"].as_str().unwrap());
    assert!(!st.is_empty() && !st.contains('\n'), "{st:?}");
    let shown = format!("{st}\n{sb}");
    assert!(
        shown.chars().count() <= EXT_TEXT_MAX_CHARS && shown.lines().count() <= EXT_TEXT_MAX_LINES,
        "{} characters, {} lines: {shown:?}",
        shown.chars().count(),
        shown.lines().count()
    );
    assert!(shown.ends_with("..."), "{shown:?}");
    assert_eq!(
        shown,
        ExtQuestion::prompt("Ext", &title, &body40).ext_text,
        "the window and the question show the same words"
    );
    assert_eq!(sp["from"], "Ext");
    // a title alone, a body alone
    let only = |t: &str, b: &str| {
        let p = lco_ext::host::sanitize_prompt(
            &json!({"kind": "confirm", "title": t, "body": b}),
            "Ext",
        )
        .unwrap();
        (
            p["title"].as_str().unwrap().to_string(),
            p["body"].as_str().unwrap().to_string(),
        )
    };
    let (t1, b1) = only(&"t".repeat(400), "");
    assert!(t1.chars().count() <= EXT_TEXT_MAX_CHARS && t1.ends_with("...") && b1.is_empty());
    let (t2, b2) = only("", &body40);
    assert!(t2.is_empty() && b2.lines().count() <= 6 && b2.chars().count() <= EXT_TEXT_MAX_CHARS);
    // choose and input are not questions of the app's window: they keep the limits of
    // protocol.md 6 (title 100, body 2000)
    let c = lco_ext::host::sanitize_prompt(
        &json!({"kind": "choose", "title": title, "body": body40, "choices": ["a"]}),
        "Ext",
    )
    .unwrap();
    assert_eq!(c["body"].as_str().unwrap(), body40);
    // a confirm never carries the extension's default button or button words (D69; Cancel is
    // the default and the app writes the buttons); choose and input keep theirs
    for d in [json!(true), json!("Yes, delete everything"), json!(1)] {
        let sp = lco_ext::host::sanitize_prompt(
            &json!({"kind": "confirm", "title": "Delete saves?", "body": "Sure?",
                    "default": d, "choices": ["Yes, delete everything", "Keep"]}),
            "Ext",
        )
        .unwrap();
        assert_eq!(
            (&sp["default"], &sp["choices"]),
            (&serde_json::Value::Null, &json!([])),
            "{sp}"
        );
    }
    let ch = lco_ext::host::sanitize_prompt(
        &json!({"kind": "choose", "title": "Pick", "choices": ["a", "b"], "default": "b"}),
        "Ext",
    )
    .unwrap();
    assert_eq!(
        (&ch["default"], &ch["choices"]),
        (&json!("b"), &json!(["a", "b"]))
    );
    let r = ExtQuestion::remove("Ext");
    assert_eq!((r.action, r.ext_text.as_str()), ("Remove", ""));
    // consent: the permission lines are the app's and are never cut; the summary is
    let m = check_str(
        &format!("{HEAD}summary = \"{}\"\nkinds = [\"actions\"]\n[[action]]\nid = \"a\"\nlabel = \"A\"\nopen_url = \"https://example.com/\"\n[permissions]\nnetwork = [\"api.example.com\"]\n", "s".repeat(140)),
        None,
    )
    .manifest
    .unwrap();
    let mut screen =
        lco_ext::consent::screen_for(&m, lco_ext::discover::Origin::User, false, false);
    screen.summary = hostile.clone();
    // the author is extension text too (spec 4.4): its own line, first, so a long summary
    // cannot cut it away; a separator or a newline in it cannot add a line
    for (author, shown) in [
        (
            "Evil\u{2028}[Low] Asks for nothing",
            "by Evil[Low] Asks for nothing",
        ),
        (
            "Evil\n[Low] Asks for nothing",
            "by Evil [Low] Asks for nothing",
        ),
        ("\u{202E}An \u{200B}author", "by An author"),
    ] {
        screen.author = author.into();
        let c = ExtQuestion::consent(&screen);
        assert_eq!(c.app_lines, screen.lines, "permission lines whole");
        assert!(
            c.ext_text.chars().count() <= EXT_TEXT_MAX_CHARS && c.ext_text.ends_with("..."),
            "{:?}",
            c.ext_text
        );
        let lines: Vec<&str> = c.ext_text.lines().collect();
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!(lines[0], shown);
        assert!(lines[1].starts_with("Click Allow"), "{lines:?}");
        assert!(
            !lines.iter().any(|l| l.starts_with("[Low]")),
            "no forged line: {lines:?}"
        );
        assert_eq!((c.action, c.cancel), ("Allow", "Cancel"));
    }
    // no author: the summary alone; a short one is not cut
    screen.author = " \u{200B}".into();
    screen.summary = "Fetches tiers".into();
    assert_eq!(ExtQuestion::consent(&screen).ext_text, "Fetches tiers");
    screen.author = "An author".into();
    assert_eq!(
        ExtQuestion::consent(&screen).ext_text,
        "by An author\nFetches tiers"
    );
    screen.summary = String::new();
    assert_eq!(ExtQuestion::consent(&screen).ext_text, "by An author");
}

#[test]
fn ext_settings_command_like_by_kind() {
    use lco_ext::settings::asks_confirm;
    for t in [
        "toggle",
        "text",
        "number",
        "select",
        "multiselect",
        "secret",
        "button",
        "section",
        "info",
    ] {
        assert!(!asks_confirm(t), "{t}");
    }
    assert!(asks_confirm("path"));
    assert!(
        asks_confirm("color"),
        "a type this app does not know is gated"
    );
    // decided by the declared type, never by the key or the label: the spec's cases (a path
    // setting called description asks; a text setting called helper and a select called editor
    // do not), then names that sound like commands on plain types
    let e = env();
    let id = "dev.rules.set";
    fake(id)
        .tail(
            "[[setting]]\nkey = \"description\"\ntype = \"path\"\nlabel = \"Description\"\n\
             [[setting]]\nkey = \"helper\"\ntype = \"text\"\nlabel = \"Helper\"\n\
             [[setting]]\nkey = \"editor\"\ntype = \"select\"\nlabel = \"Editor\"\n\
             options = [{ value = \"vim\", label = \"Vim\" }, { value = \"nano\", label = \"Nano\" }]\n\
             [[setting]]\nkey = \"command\"\ntype = \"text\"\nlabel = \"Command to run\"\n\
             [[setting]]\nkey = \"exe_path\"\ntype = \"text\"\nlabel = \"Executable\"\n\
             [[setting]]\nkey = \"wrapper\"\ntype = \"toggle\"\nlabel = \"Wrapper\"\n\
             [[setting]]\nkey = \"folder\"\ntype = \"path\"\nlabel = \"Saves\"\n",
        )
        .activate(&e);
    let rows = e.host.settings_form(id).unwrap();
    let asks: Vec<(String, bool)> = rows
        .iter()
        .map(|r| (r.key.clone(), r.asks_confirm))
        .collect();
    assert_eq!(
        asks,
        vec![
            ("description".to_string(), true),
            ("helper".to_string(), false),
            ("editor".to_string(), false),
            ("command".to_string(), false),
            ("exe_path".to_string(), false),
            ("wrapper".to_string(), false),
            ("folder".to_string(), true),
        ]
    );
    // an unknown type opens it, also on the form's own path (a newer manifest's type: this app's
    // schema refuses it, but the form built from it still asks, whatever the key)
    let r = check_str(
        &format!(
            "{HEAD}kinds = [\"actions\"]\n[[action]]\nid = \"a\"\nlabel = \"A\"\nopen_url = \"https://example.com/\"\n\
             [[setting]]\nkey = \"description\"\ntype = \"color\"\nlabel = \"Description\"\n"
        ),
        None,
    );
    assert!(
        r.errors().any(|d| d.path.starts_with("/setting/0/type")),
        "{:?}",
        r.diags
    );
    let m = r.manifest.expect("the manifest parses");
    let rows = lco_ext::settings::form(&m, &Default::default(), &Default::default());
    assert_eq!(
        rows.iter()
            .map(|r| (r.key.as_str(), r.asks_confirm))
            .collect::<Vec<_>>(),
        vec![("description", true)]
    );
}

// ---- 4.6: who migrates state.db --------------------------------------------------------------

#[test]
fn ext_cli_never_migrates() {
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let paths = lco_ext::HostPaths::under(tmp.path());
    old_state_db(&paths.state_db());
    const { assert!(3 < lco_state::db::LATEST) };
    let before = std::fs::read(paths.state_db()).unwrap();
    for args in [
        vec!["list"],
        vec!["enable", "dev.example.hello-metadata"],
        vec!["disable", "dev.example.hello-metadata"],
        vec!["remove", "dev.example.hello-metadata"],
    ] {
        let (rc, out, err) = run(bin().arg("--root").arg(tmp.path()).args(&args));
        assert_eq!(rc, 1, "{args:?}: {out}{err}");
        assert!(
            err.contains("Start Foyer once to update its data file"),
            "{args:?}: {err}"
        );
        assert_eq!(
            std::fs::read(paths.state_db()).unwrap(),
            before,
            "{args:?}: untouched"
        );
    }
    assert_eq!(version_of(&paths.state_db()), 3);
    // the console, the schema owner, upgrades it
    let host = ExtHost::new(HostConfig::new(paths.clone())).unwrap();
    host.shutdown();
    assert_eq!(version_of(&paths.state_db()), lco_state::db::LATEST);
}

#[test]
fn the_schema_owner_migrates_while_another_process_holds_the_host_lock() {
    // the lco-ext half of app_migrates_while_host_lock_held (spec 4.6, R3-3)
    use std::os::fd::AsRawFd;
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let paths = lco_ext::HostPaths::under(tmp.path());
    old_state_db(&paths.state_db());
    std::fs::create_dir_all(&paths.runtime_root).unwrap();
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(paths.runtime_root.join("host.lock"))
        .unwrap();
    assert_eq!(
        unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) },
        0
    );
    let host = ExtHost::new(HostConfig::new(paths.clone())).expect("the owner opens it");
    assert!(!host.is_owner(), "another process runs the extensions");
    assert_eq!(version_of(&paths.state_db()), lco_state::db::LATEST);
    // the one writer exists: a write through the shared state works
    let st = host.shared_state();
    st.lock().unwrap().kv_set("p4.test", "yes").unwrap();
    assert_eq!(
        host.with_state(|s| s.kv_get("p4.test").unwrap()).as_deref(),
        Some("yes")
    );
    host.shutdown();
}

#[test]
fn a_shared_state_passed_in_is_the_hosts_one_connection() {
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let paths = lco_ext::HostPaths::under(tmp.path());
    let db = lco_state::StateDb::open(&paths.state_db()).unwrap();
    let shared: lco_ext::SharedState = Arc::new(std::sync::Mutex::new(db));
    let mut cfg = HostConfig::new(paths);
    cfg.shared_state = Some(shared.clone());
    let host = ExtHost::new(cfg).unwrap();
    assert!(Arc::ptr_eq(&host.shared_state(), &shared));
    shared.lock().unwrap().kv_set("p4.shared", "1").unwrap();
    assert_eq!(
        host.with_state(|s| s.kv_get("p4.shared").unwrap())
            .as_deref(),
        Some("1")
    );
    host.shutdown();
}

// ---- 5.3, 5.4: source priorities, ext_prio_gen, the field_value writer -----------------------

#[test]
fn source_priorities_follow_enable_disable_and_manifest_changes() {
    let e = env();
    let prio = |p: i64| {
        format!(
            "[metadata]\nfields = [\"x.ID.note\"]\npriority = {p}\n[[field]]\nid = \"note\"\nlabel = \"Note\"\nkind = \"text\"\n"
        )
    };
    fake("dev.rules.hi")
        .tail(&prio(70).replace("ID", "dev.rules.hi"))
        .activate(&e);
    fake("dev.rules.lo")
        .tail(&prio(30).replace("ID", "dev.rules.lo"))
        .activate(&e);
    let mut p: Vec<(String, i64)> = e
        .host
        .source_priorities()
        .into_iter()
        .map(|s| (s.source, s.priority))
        .collect();
    p.sort();
    assert_eq!(
        p,
        vec![
            ("dev.rules.hi".to_string(), 70),
            ("dev.rules.lo".to_string(), 30)
        ]
    );
    let g = e.host.generation();
    e.host.rescan();
    assert_eq!(e.host.generation(), g, "nothing changed: the counter stays");
    e.host.disable("dev.rules.hi").unwrap();
    assert!(e.host.generation() > g);
    assert!(
        e.host
            .source_priorities()
            .iter()
            .all(|s| s.source != "dev.rules.hi")
    );
    let g2 = e.host.generation();
    // a changed priority in the manifest moves it too
    let d = e.paths.user.join("dev.rules.lo");
    let m = std::fs::read_to_string(d.join("extension.toml")).unwrap();
    std::fs::write(
        d.join("extension.toml"),
        m.replace("priority = 30", "priority = 40"),
    )
    .unwrap();
    e.host.rescan();
    assert!(e.host.generation() > g2);
    // (a changed manifest is asked about again before it runs)
    let _ = e.host.grant_consent("dev.rules.lo");
    e.host.enable("dev.rules.lo").unwrap();
    assert!(
        e.host
            .source_priorities()
            .iter()
            .any(|s| s.source == "dev.rules.lo" && s.priority == 40),
        "{:?}",
        e.host.source_priorities()
    );
}

#[test]
fn a_fresh_answer_replaces_the_sources_rows_and_keeps_the_users() {
    let e = env();
    let id = "dev.rules.store";
    fake(id)
        .tail(&format!(
            "[metadata]\nfields = [\"x.{id}.n\", \"x.{id}.t\", \"x.{id}.b\", \"x.{id}.l\"]\n\
             [[field]]\nid = \"n\"\nlabel = \"N\"\nkind = \"number\"\nfilterable = true\n\
             [[field]]\nid = \"t\"\nlabel = \"T\"\nkind = \"tier\"\nfilterable = true\n\
             [[field]]\nid = \"b\"\nlabel = \"B\"\nkind = \"bool\"\nfilterable = true\n\
             [[field]]\nid = \"l\"\nlabel = \"L\"\nkind = \"list\"\n"
        ))
        .activate(&e);
    let g = game_key("Store", "g1-00000000000000a1");
    identity(&e, &g.key);
    e.host
        .with_state(|s| s.set_override(&g.key, "x.dev.rules.store.n", None, Some(1.0), 5))
        .unwrap();
    let x = |f: &str| format!("x.{id}.{f}");
    write_data(
        &e,
        id,
        "fields.json",
        &json!({"Store": {x("n"): {"value": 0}, x("t"): {"value": "Gold"}, x("b"): {"value": false},
                           x("l"): {"value": ["Cafe\u{301}", "Caf\u{e9}"]}}})
        .to_string(),
    );
    e.host.game_metadata(&g, true, None);
    let mut rows = stored(&e, &g.key);
    rows.sort_by_key(|a| (a.0.clone(), a.1.clone()));
    assert_eq!(
        rows,
        vec![
            (x("b"), id.to_string(), None, Some(0.0)),
            (x("l"), id.to_string(), Some("[\"Caf\u{e9}\"]".into()), None),
            (x("n"), id.to_string(), None, Some(0.0)),
            (x("n"), "user".to_string(), None, Some(1.0)),
            (x("t"), id.to_string(), Some("gold".into()), None),
        ]
    );
    // a later fresh answer without `t` and `l`: those rows of the source go, the user's stays
    write_data(
        &e,
        id,
        "fields.json",
        &json!({"Store": {x("n"): {"value": 7}, x("b"): {"value": true}}}).to_string(),
    );
    e.host.cache().forget_answers(id);
    e.host.game_metadata(&g, true, None);
    let mut rows = stored(&e, &g.key);
    rows.sort_by_key(|a| (a.0.clone(), a.1.clone()));
    assert_eq!(
        rows,
        vec![
            (x("b"), id.to_string(), None, Some(1.0)),
            (x("n"), id.to_string(), None, Some(7.0)),
            (x("n"), "user".to_string(), None, Some(1.0)),
        ]
    );
    // the UI thread's look reads the cache only (no network) and never writes; the worker's
    // look writes the cached answer back (a_cached_answer_reaches_field_value_when_it_is_behind)
    e.host
        .with_state(|s| s.delete_source_fields(&g.key, id))
        .unwrap();
    e.host.game_metadata(&g, false, None);
    assert_eq!(stored(&e, &g.key).len(), 1, "only the user's row");
}

/// `(field, source, v_text, fetched_at)` of the stored rows of one source for one game.
fn stored_at(e: &Env, key: &str, source: &str) -> Vec<(String, Option<String>, i64)> {
    e.host.with_state(|s| {
        s.field_rows(key)
            .unwrap()
            .into_iter()
            .filter(|r| r.source == source)
            .map(|r| (r.field, r.v_text, r.fetched_at))
            .collect()
    })
}

#[test]
fn a_cached_answer_reaches_field_value_when_it_is_behind() {
    // Spec 8.1: the stored values are the metadata.get results, so rules, facets and badges
    // see what the Details page shows. A shown answer that could not be stored when it was
    // fetched (the game had no identity row yet), or that was cached before this writer existed
    // (phase 3), is stored by the worker's next look, from the cache, with the time it was
    // fetched; once in step, later looks write nothing.
    let e = env();
    let id = "dev.rules.late";
    fake(id)
        .tail(&format!(
            "[metadata]\nfields = [\"x.{id}.t\"]\n\
             [[field]]\nid = \"t\"\nlabel = \"T\"\nkind = \"tier\"\nfilterable = true\n"
        ))
        .activate(&e);
    let t = format!("x.{id}.t");
    write_data(
        &e,
        id,
        "fields.json",
        &json!({"Late": {&t: {"value": "Gold"}}}).to_string(),
    );
    let asked = || {
        read_data(&e, id, "methods.log")
            .lines()
            .filter(|l| *l == "metadata.get")
            .count()
    };
    let g = game_key("Late", "g1-00000000000000e1");
    // the first look comes before the identity scan saw the game: shown, not stored
    let first = e.host.game_metadata(&g, true, None);
    let shown = first.fields[&t].clone();
    let fetched = shown.fetched_at.expect("fetched now");
    assert_eq!((shown.source.as_str(), asked()), (id, 1));
    assert!(stored(&e, &g.key).is_empty());
    // the clock moves on (whole seconds), so a row written now is told apart from the answer
    let secs = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
    };
    assert!(wait_until(Duration::from_secs(3), || secs() > fetched));
    identity(&e, &g.key);
    // the UI thread's look reads the cache only and writes nothing
    e.host.game_metadata(&g, false, None);
    assert!(stored(&e, &g.key).is_empty());
    // the worker's next look is a cache hit (the extension is not asked again): stored, with
    // the time the answer was fetched, and the Details page shows the same value
    let m = e.host.game_metadata(&g, true, None);
    assert_eq!(asked(), 1, "a cache hit");
    assert_eq!(
        m.status.iter().find(|s| s.source == id).unwrap().state,
        "cached"
    );
    assert_eq!(
        stored_at(&e, &g.key, id),
        vec![(t.clone(), Some("gold".into()), fetched)]
    );
    assert_eq!(
        (&m.fields[&t].value, &m.fields[&t].display),
        (&shown.value, &shown.display)
    );
    // in step: later looks write nothing (a row changed by hand stays as it is)
    e.host.with_state(|s| {
        s.conn
            .execute(
                "UPDATE field_value SET v_text='mark' WHERE game_key=?1 AND source=?2",
                [&g.key, id],
            )
            .unwrap();
    });
    e.host.game_metadata(&g, true, None);
    assert_eq!(
        stored_at(&e, &g.key, id),
        vec![(t.clone(), Some("mark".into()), fetched)]
    );
    // rows older than the cached answer are replaced, a field the answer no longer has too
    e.host.with_state(|s| {
        s.conn
            .execute(
                "UPDATE field_value SET fetched_at=?3 WHERE game_key=?1 AND source=?2",
                rusqlite::params![&g.key, id, fetched - 10],
            )
            .unwrap();
        s.conn
            .execute(
                "INSERT INTO field_value (game_key, field, source, v_text, override, fetched_at)
                 VALUES (?1, ?2, ?3, 'old', 0, ?4)",
                rusqlite::params![&g.key, format!("x.{id}.gone"), id, fetched - 10],
            )
            .unwrap();
    });
    assert_eq!(stored_at(&e, &g.key, id).len(), 2);
    e.host.game_metadata(&g, true, None);
    assert_eq!(
        stored_at(&e, &g.key, id),
        vec![(t.clone(), Some("gold".into()), fetched)]
    );
    // a cache filled before the writer existed (the upgrade from phase 3): no row of the
    // source, the answer in the cache; the first worker look stores it, the user's row stays
    e.host
        .with_state(|s| s.delete_source_fields(&g.key, id))
        .unwrap();
    e.host
        .with_state(|s| s.set_override(&g.key, &t, Some("Silver"), None, 5))
        .unwrap();
    e.host.game_metadata(&g, true, None);
    assert_eq!(asked(), 1, "still a cache hit");
    assert_eq!(
        stored_at(&e, &g.key, id),
        vec![(t.clone(), Some("gold".into()), fetched)]
    );
    assert_eq!(stored_at(&e, &g.key, "user").len(), 1);
}

/// A key store that can be locked (a keyring not unlocked yet): it then has no keys.
#[derive(Default)]
struct Lockable {
    keys: lco_ext::secrets::MemorySecrets,
    locked: AtomicBool,
}

impl lco_ext::secrets::SecretStore for Lockable {
    fn available(&self) -> bool {
        !self.locked.load(Ordering::SeqCst)
    }
    fn get(&self, ext: &str, key: &str) -> Result<Option<String>, lco_ext::secrets::SecretError> {
        if self.locked.load(Ordering::SeqCst) {
            return Err(lco_ext::secrets::SecretError::Unavailable);
        }
        self.keys.get(ext, key)
    }
    fn set(&self, ext: &str, key: &str, value: &str) -> Result<(), lco_ext::secrets::SecretError> {
        self.keys.set(ext, key, value)
    }
    fn delete(&self, ext: &str, key: &str) -> Result<(), lco_ext::secrets::SecretError> {
        self.keys.delete(ext, key)
    }
    fn keys(&self, ext: &str) -> Result<Vec<String>, lco_ext::secrets::SecretError> {
        if self.locked.load(Ordering::SeqCst) {
            return Err(lco_ext::secrets::SecretError::Unavailable);
        }
        self.keys.keys(ext)
    }
    fn name(&self) -> &'static str {
        "lockable"
    }
}

#[test]
fn a_cached_answer_of_an_extension_that_needs_setup_reaches_field_value() {
    // Spec 8.1, 5.4: an extension that is on but needs setup (a required setting or key is
    // missing; a keyring that is not unlocked counts as missing) is not asked, but its fields
    // stay declared and its priority listed, so the rules count its values. The saved answer the
    // Details page shows is stored too, like any other (X-11). Once it is off, nothing is.
    for case in ["a required setting is missing", "the key store is locked"] {
        let store = Arc::new(Lockable::default());
        let s2 = store.clone();
        let e = env_with(move |cfg| cfg.secrets_primary = s2);
        let id = "dev.rules.setup";
        let (key, kind) = if case == "a required setting is missing" {
            ("region", "text")
        } else {
            ("api_key", "secret")
        };
        fake(id)
            .tail(&format!(
                "[metadata]\nfields = [\"x.{id}.t\"]\n\
                 [[field]]\nid = \"t\"\nlabel = \"T\"\nkind = \"tier\"\nfilterable = true\n\
                 [[setting]]\nkey = \"{key}\"\ntype = \"{kind}\"\nlabel = \"K\"\nrequired = true\n"
            ))
            .activate(&e);
        e.host.set_setting(id, key, json!("eu-123")).unwrap();
        let t = format!("x.{id}.t");
        write_data(
            &e,
            id,
            "fields.json",
            &json!({"Setup": {&t: {"value": "Gold"}}}).to_string(),
        );
        let g = game_key("Setup", "g1-00000000000000c1");
        // the first look comes before the identity scan saw the game: shown, not stored
        let first = e.host.game_metadata(&g, true, None);
        let fetched = first.fields[&t].fetched_at.expect("fetched now");
        assert!(stored(&e, &g.key).is_empty(), "{case}");
        identity(&e, &g.key);
        // the setup is no longer complete
        if case == "a required setting is missing" {
            std::fs::write(e.paths.settings_file(id), "{}").unwrap();
        } else {
            store.locked.store(true, Ordering::SeqCst);
        }
        assert_eq!(
            e.host.info(id).unwrap().status,
            ExtStatus::NeedsSetup,
            "{case}"
        );
        assert!(
            e.host.source_priorities().iter().any(|p| p.source == id),
            "{case}: still listed"
        );
        assert_eq!(decls_of(&e.host, id).len(), 1, "{case}: still declared");
        // the UI thread's look writes nothing; the worker's look stores what Details shows
        e.host.game_metadata(&g, false, None);
        assert!(stored(&e, &g.key).is_empty(), "{case}");
        let m = e.host.game_metadata(&g, true, None);
        assert_eq!(
            m.status.iter().find(|s| s.source == id).unwrap().state,
            "stale",
            "{case}: not asked"
        );
        assert_eq!(
            (m.fields[&t].display.as_str(), m.fields[&t].stale),
            ("Gold", true),
            "{case}"
        );
        assert_eq!(
            stored_at(&e, &g.key, id),
            vec![(t.clone(), Some("gold".into()), fetched)],
            "{case}"
        );
        // switched off: still shown, but nothing is stored any more
        e.host.disable(id).unwrap();
        e.host
            .with_state(|s| s.delete_source_fields(&g.key, id))
            .unwrap();
        let m = e.host.game_metadata(&g, true, None);
        assert_eq!(m.fields[&t].display, "Gold", "{case}: still shown");
        assert!(
            stored_at(&e, &g.key, id).is_empty(),
            "{case}: an extension that is off stores nothing"
        );
    }
}

/// `(source, v_text)` of the stored row the rule engine picks for one game and field:
/// `lco_rules::best_value` (the Rust twin of `t_field_best`, spec 5.4) over the stored rows with
/// the host's `source_priorities()`. `lco-rules` is a dev-dependency only: `lco-ext` must not
/// depend on it (spec 5.3); the M4 ext merge put the real function here in place of a copy of its
/// order.
fn rules_best(e: &Env, key: &str, field: &str) -> Option<(String, Option<String>)> {
    let prio = e.host.source_priorities();
    let rows: Vec<lco_rules::value::FieldRow> = e
        .host
        .with_state(|s| s.field_rows(key).unwrap())
        .into_iter()
        .filter(|r| r.field == field)
        .map(|r| lco_rules::value::FieldRow {
            source: r.source,
            v_text: r.v_text,
            v_num: r.v_num,
            is_override: r.override_,
            as_of: r.as_of,
            fetched_at: r.fetched_at,
        })
        .collect();
    lco_rules::value::best_value(&rows, &prio).map(|r| (r.source.clone(), r.v_text.clone()))
}

#[test]
fn details_and_rules_pick_the_same_value_after_a_disable() {
    // Spec 5.4: after an enable or a disable, rules, facets, groups and badges agree with the
    // Details page (`rules_field_best_after_ext_disable` is the rules' side). Two extensions give
    // one core field and the one with the higher priority is turned off: its value is still on
    // the Details page, but as the loser, and the other one's wins there as in the rules.
    let e = env();
    let (hi, lo) = ("dev.rules.hi", "dev.rules.lo");
    fake(hi)
        .tail("[metadata]\nfields = [\"protondb_tier\"]\npriority = 80\n")
        .activate(&e);
    fake(lo)
        .tail("[metadata]\nfields = [\"protondb_tier\"]\npriority = 20\n")
        .activate(&e);
    for (id, tier) in [(hi, "gold"), (lo, "borked")] {
        write_data(
            &e,
            id,
            "fields.json",
            &json!({"Two": {"protondb_tier": {"value": tier}}}).to_string(),
        );
    }
    let g = game_key("Two", "g1-00000000000000c2");
    identity(&e, &g.key);
    let details = |network: bool| {
        let m = e.host.game_metadata(&g, network, None);
        let f = &m.fields["protondb_tier"];
        (
            (f.source.clone(), f.value.as_str().map(str::to_lowercase)),
            f.others.clone(),
        )
    };
    let hi_wins = (hi.to_string(), Some("gold".to_string()));
    let lo_wins = (lo.to_string(), Some("borked".to_string()));
    let (shown, _) = details(true);
    assert_eq!(shown, hi_wins);
    assert_eq!(
        rules_best(&e, &g.key, "protondb_tier"),
        Some(hi_wins.clone())
    );
    e.host.disable(hi).unwrap();
    for network in [true, false] {
        let (shown, others) = details(network);
        assert_eq!(shown, lo_wins, "network {network}");
        assert_eq!(
            rules_best(&e, &g.key, "protondb_tier"),
            Some(shown),
            "network {network}"
        );
        assert_eq!(others, vec![(hi.to_string(), "Gold".to_string())]);
    }
    e.host.enable(hi).unwrap();
    for network in [true, false] {
        let (shown, _) = details(network);
        assert_eq!(shown, hi_wins, "network {network}");
        assert_eq!(rules_best(&e, &g.key, "protondb_tier"), Some(shown));
    }
}

#[test]
fn a_disable_or_enable_by_another_process_updates_the_declarations() {
    // Spec 5.4 (ext_prio_gen moves on every disable) and 8.2 (a disabled extension shows no
    // badge) for `lco-ext disable` and `lco-ext enable` while the console runs (tutorial.md):
    // the command writes state.db through its own connection. The console's host follows within
    // about a second, whether or not the extension runs: its priority, fields and badges go and
    // come back, ext_prio_gen moves and the app hears of it.
    let e = env();
    let id = "dev.rules.cli";
    prio_badge_ext(id).activate(&e);
    assert!(
        !e.host.is_running(id),
        "not running: the reaper has no process to look at"
    );
    let listed = || e.host.source_priorities().iter().any(|s| s.source == id);
    assert!(listed());
    assert_eq!(e.host.ext_badges().len(), 1);
    assert_eq!(decls_of(&e.host, id).len(), 1);
    for (cmd, on) in [("disable", false), ("enable", true)] {
        let _ = e.host.drain_events();
        let g0 = e.host.generation();
        let (rc, out, err) = run(bin()
            .env("HOME", e.tmp.path())
            .env_remove("XDG_DATA_HOME")
            .arg("--root")
            .arg(e.tmp.path())
            .args([cmd, id]));
        assert_eq!(rc, 0, "{cmd}: {out}{err}");
        assert_eq!(
            e.host.with_state(|s| s.ext_state(id).unwrap().enabled),
            on,
            "{cmd}: written by the command"
        );
        assert!(
            wait_until(Duration::from_secs(3), || listed() == on),
            "{cmd}: {:?}",
            e.host.source_priorities()
        );
        assert_eq!(e.host.ext_badges().len(), usize::from(on), "{cmd}");
        assert_eq!(decls_of(&e.host, id).len(), usize::from(on), "{cmd}");
        assert!(e.host.generation() > g0, "{cmd}: ext_prio_gen moves");
        assert!(
            e.host
                .drain_events()
                .iter()
                .any(|ev| matches!(ev, lco_ext::host::HostEvent::ExtensionsChanged)),
            "{cmd}: the app hears of it"
        );
    }
}

#[test]
fn remove_deletes_the_answers_it_stored_and_keeps_the_users() {
    // Removing an extension deletes its saved answers (the Remove dialog says so): the stored
    // `field_value` rows of its id go with the cache's, the user's own value for its field and
    // another extension's rows stay. Installed again under the same id, nothing old counts in
    // rules while the Details page shows nothing of it.
    let e = env();
    let (id, other) = ("dev.rules.rm", "dev.rules.keep");
    fake(id).activate(&e);
    fake(other).activate(&e);
    let g = game_key("Gone", "g1-00000000000000f1");
    identity(&e, &g.key);
    let note = format!("x.{id}.note");
    e.host.game_metadata(&g, true, None);
    e.host
        .with_state(|s| s.set_override(&g.key, &note, Some("Mine"), None, 5))
        .unwrap();
    assert_eq!(
        stored_at(&e, &g.key, id),
        vec![(
            note.clone(),
            Some("Hello, Gone!".into()),
            stored_at(&e, &g.key, id)[0].2
        )]
    );
    assert_eq!(stored_at(&e, &g.key, other).len(), 1);
    e.host.remove(id, true).unwrap();
    assert_eq!(stored_at(&e, &g.key, id), vec![], "its answers are gone");
    assert_eq!(
        stored_at(&e, &g.key, "user")
            .into_iter()
            .map(|r| (r.0, r.1))
            .collect::<Vec<_>>(),
        vec![(note.clone(), Some("Mine".into()))],
        "the user's own value stays"
    );
    assert_eq!(stored_at(&e, &g.key, other).len(), 1, "another's stay");
    // the same id again: back in t_source_prio, with no old value behind it
    fake(id).activate(&e);
    assert!(e.host.source_priorities().iter().any(|s| s.source == id));
    assert_eq!(stored_at(&e, &g.key, id), vec![]);
    let m = e.host.game_metadata(&g, false, None);
    assert_eq!(m.fields[&note].source, "user");
    assert!(m.fields[&note].others.is_empty(), "{:?}", m.fields[&note]);
}

#[test]
fn remove_says_so_when_its_answers_cannot_be_cleared() {
    // the delete of its stored answers is refused (a trigger): remove says so, and still clears
    // the rest (its private kv)
    let e = env();
    let id = "dev.rules.rmfail";
    fake(id).activate(&e);
    let g = game_key("Stuck", "g1-00000000000000f2");
    identity(&e, &g.key);
    e.host.game_metadata(&g, true, None);
    assert_eq!(stored_at(&e, &g.key, id).len(), 1);
    e.host.with_state(|s| s.ext_kv_set(id, "k", "v")).unwrap();
    {
        let db = rusqlite::Connection::open(e.paths.state_db()).unwrap();
        db.execute_batch(
            "CREATE TRIGGER no_delete_fv BEFORE DELETE ON field_value \
             BEGIN SELECT RAISE(ABORT, 'delete refused'); END;",
        )
        .unwrap();
    }
    let err = e
        .host
        .remove(id, true)
        .expect_err("the answers stayed, so remove must not say it worked");
    assert!(err.contains("saved answers could not be cleared"), "{err}");
    assert_eq!(
        e.host.with_state(|s| s.ext_kv_get(id, "k")).unwrap(),
        None,
        "the rest is cleared"
    );
}

// ---- 8.3: the example extension for protocol 1.1 ---------------------------------------------

fn examples() -> Vec<std::path::PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(repo_root().join("extensions/examples"))
        .unwrap()
        .flatten()
        .map(|d| d.path())
        .filter(|p| p.join("extension.toml").is_file())
        .collect();
    v.sort();
    v
}

#[test]
fn every_example_passes_lco_ext_check_with_no_warning() {
    let all = examples();
    assert!(all.len() >= 3, "{all:?}");
    for d in all {
        let (rc, out, err) = run(bin().arg("check").arg(&d));
        assert_eq!(rc, 0, "{}: {out}{err}", d.display());
        assert!(out.lines().any(|l| l.starts_with("ok: ")), "{out}");
        assert!(
            !out.contains("warning") && !out.contains("error"),
            "{}: {out}",
            d.display()
        );
    }
}

#[test]
fn the_1_1_example_carries_both_keys_runs_and_declares_its_fields_and_badges() {
    let dir = repo_root().join("extensions/examples/hello-rules");
    let rep = manifest::check_dir(&dir);
    let m = rep.manifest.clone().expect("valid");
    assert!(rep.ok(), "{:?}", rep.diags);
    assert_eq!(m.protocol_min.as_deref(), Some("1.1"));
    assert_eq!(m.min_host.as_deref(), Some(lco_ext::PROTOCOL_1_1_MIN_HOST));
    // the program answers from the name alone, offline
    let tmp = tempfile::tempdir_in(scratch()).unwrap();
    let (rc, out, err) = run(bin()
        .env("TMPDIR", tmp.path())
        .args(["run", "--yes"])
        .arg(&dir)
        .args([
            "--call",
            "metadata.get",
            "--params",
            r#"{"game":{"key":"g1-1","name":"Tetris Effect"}}"#,
        ]));
    assert_eq!(rc, 0, "{err}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let f = &v["result"]["fields"];
    assert_eq!(f["x.dev.example.hello-rules.letters"]["value"], 12, "{v}");
    assert_eq!(f["x.dev.example.hello-rules.size_class"]["value"], "medium");
    assert_eq!(f["x.dev.example.hello-rules.short_name"]["value"], false);
    assert_eq!(
        f["x.dev.example.hello-rules.words"]["value"],
        json!(["Tetris", "Effect"])
    );
    // installed and enabled: three rule fields, a shown-only list, two badges (the third has no rule)
    let e = env();
    let d = e.paths.user.join("dev.example.hello-rules");
    std::fs::create_dir_all(&d).unwrap();
    for f in ["extension.toml", "main.py"] {
        std::fs::copy(dir.join(f), d.join(f)).unwrap();
    }
    e.host.rescan();
    e.host.grant_consent("dev.example.hello-rules").unwrap();
    e.host.enable("dev.example.hello-rules").unwrap();
    let fields = decls_of(&e.host, "dev.example.hello-rules");
    let by = |n: &str| {
        fields
            .iter()
            .find(|x| x.id == format!("x.dev.example.hello-rules.{n}"))
            .unwrap()
            .clone()
    };
    assert!(by("letters").filterable && by("letters").groupable && by("letters").sortable);
    assert!(by("size_class").filterable && by("size_class").groupable);
    assert!(by("short_name").filterable && !by("short_name").groupable);
    assert!(!by("words").filterable && !by("words").groupable && by("words").kind == "list");
    let mut keys: Vec<String> = e.host.ext_badges().into_iter().map(|b| b.key).collect();
    keys.sort();
    assert_eq!(
        keys,
        vec![
            "dev.example.hello-rules/long-name".to_string(),
            "dev.example.hello-rules/short-name".to_string()
        ]
    );
    assert!(
        e.host
            .source_priorities()
            .iter()
            .any(|p| p.source == "dev.example.hello-rules" && p.priority == 10)
    );
}
