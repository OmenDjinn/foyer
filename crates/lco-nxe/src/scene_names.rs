//! The live host fills the compiled scene by global and member name, and a name that is not there
//! only logs a warning ("no such property"). The library and the NXE files once shared two global
//! names (Decks, Creations) and the host filled the wrong ones without any test noticing. This
//! compiles the NXE scene the way `run` does and checks that every name the host spells out exists.

use lco_themes::loader::block_on;
use slint_interpreter::{Compiler, DiagnosticLevel};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe")
}

/// every `put("G", "p"`, `get("G", "p"` and `on("G", "p"` of the host, comments left out
fn spelled_out(src: &str) -> BTreeSet<(String, String)> {
    let code: String = src
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join(" ");
    let re = regex::Regex::new(
        r#"\b(?:put|get|on)\(\s*"([A-Z][A-Za-z0-9]*)"\s*,\s*"([a-z][a-z0-9-]*)""#,
    )
    .expect("pattern");
    re.captures_iter(&code)
        .map(|c| (c[1].to_string(), c[2].to_string()))
        .collect()
}

#[test]
fn the_pattern_reads_a_multi_line_call_and_skips_other_calls() {
    let src = "self.put(\n    \"Lco\",\n    \"x-y\",\n    n(1.0));\n// self.put(\"No\", \"c\", 1)\nkey(\"Space\", \"space\", 5.0)";
    let got: Vec<_> = spelled_out(src).into_iter().collect();
    assert_eq!(got, vec![("Lco".to_string(), "x-y".to_string())]);
}

#[test]
fn every_global_member_the_host_names_is_in_the_compiled_scene() {
    let home = root();
    let mut c = Compiler::default();
    c.set_library_paths(HashMap::from([
        ("lco".to_string(), home.join("lib/lco")),
        ("nxe".to_string(), home.join("nxe")),
    ]));
    let r = block_on(c.build_from_path(home.join("scene.slint")));
    let errors: Vec<String> = r
        .diagnostics()
        .filter(|d| d.level() == DiagnosticLevel::Error)
        .map(|d| d.to_string())
        .collect();
    assert!(errors.is_empty(), "the scene does not compile: {errors:?}");
    let shadowed: Vec<String> = r
        .diagnostics()
        .filter(|d| d.message().contains("xport")) // the words only: a folder may be called that
        .map(|d| d.to_string())
        .collect();
    assert!(
        shadowed.is_empty(),
        "a name is exported twice: {shadowed:?}"
    );
    let def = r.component("Scene").expect("component Scene");
    let globals: BTreeSet<String> = def.globals().collect();

    // live.rs and every file under live/, folders included
    fn rs_files(dir: &Path, into: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                rs_files(&p, into);
            } else if p.extension().is_some_and(|x| x == "rs") {
                into.push(p);
            }
        }
    }
    let mut sources = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src/live.rs")];
    rs_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src/live"),
        &mut sources,
    );
    let mut named = BTreeSet::new();
    for p in &sources {
        named.extend(spelled_out(&std::fs::read_to_string(p).unwrap()));
    }
    assert!(
        named.len() > 100,
        "the pattern found only {} names",
        named.len()
    );

    // every kind `made()` is called with names a member of `Blanks`
    for (kind, name) in crate::live::BLANK_KINDS {
        let there = def
            .global_properties("Blanks")
            .is_some_and(|mut p| p.any(|(n, _)| n == name));
        assert!(there, "made(\"{kind}\"): Blanks.{name} does not exist");
    }

    // every kind a `made("...")` call site names is in the table (a missing one would build from Value::Void)
    let made = regex::Regex::new(r#"made\(\s*"([a-z-]+)""#).unwrap();
    let mut seen = 0;
    for p in &sources {
        for c in made.captures_iter(&std::fs::read_to_string(p).unwrap()) {
            seen += 1;
            assert!(
                crate::live::BLANK_KINDS.iter().any(|(k, _)| *k == &c[1]),
                "made(\"{}\") is not in BLANK_KINDS",
                &c[1]
            );
        }
    }
    assert!(seen > 20, "the pattern found only {seen} made() calls");

    // every callback a NXE .slint file calls is bound by the host (an unbound one only logs a warning)
    let mut slint = Vec::new();
    fn slint_files(dir: &Path, into: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                slint_files(&p, into);
            } else if p.extension().is_some_and(|x| x == "slint") {
                into.push(p);
            }
        }
    }
    slint_files(&home.join("nxe"), &mut slint);
    // callbacks the theme calls and NXE answers only with the "not in NXE yet" stub (live.rs): this list only shrinks.
    // E3-5f.5 emptied it: the extension host (Extensions, Panels) answers them (`live/ext.rs`)
    const STUBBED: [&str; 0] = [];
    // a callback bound in a loop (`for (q, what) in [...] { on("G", q, ..) }`) names its global and its word as literals
    let answers =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/live/answers.rs"))
            .unwrap();
    // the callbacks the typed layer answers (E3-5d.2: the table `ANSWERED` of live/e3spike/events.rs, 188 pairs;
    // 191 with the three of Downloads, 1.30; 197 with the six of Nexus, 1.31; 198 with GamePage.open-mods, 1.33;
    // 201 with Captures.nudge and .act and GuideMenu.share-drop, 1.34; 202 with GuideMenu.nudge, 1.35;
    // 205 with the three of ModList, 1.38; 206 with GuideMenu.menu-close, 1.39;
    // 213 with the seven of ModsMenu, 1.40; 220 with the seven of Gallery, 1.42; 223 with GamePage.look and the two of Video, 1.49; 225 with the two of the library's tabs;
    // 231 with the three of Toasts and the three that arrange a channel; 235 with the four of Backups, 1.54; 236 with Dialog.tick, 1.59; 241 with the five of Friends, 1.60; 243 with activate and set-tab of Extensions, 1.62; 246 with the three of Updates, 1.64)
    let events = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/live/e3spike/events.rs"),
    )
    .unwrap();
    let table = &events[events.find("const ANSWERED").unwrap()..];
    let table = &table[..table.find("\n];").unwrap()];
    assert_eq!(
        table.matches("(\"").count(),
        246,
        "the ANSWERED table is 246 pairs"
    );
    // a global only the overlay host answers (its layer, "browser", is refused by the console): each callback the
    // theme calls must be named in the overlay's table instead (`CALLS` in lco-overlay's web.rs)
    const OVERLAY_ANSWERS: [(&str, &str); 1] = [("Browser", "../lco-overlay/src/web.rs")];
    let overlay: Vec<(&str, String)> = OVERLAY_ANSWERS
        .iter()
        .map(|(g, f)| {
            let p = Path::new(env!("CARGO_MANIFEST_DIR")).join(f);
            (*g, std::fs::read_to_string(p).unwrap())
        })
        .collect();
    let call = regex::Regex::new(r"\b([A-Z][A-Za-z0-9]*)\.([a-z][a-z0-9-]*)\(").unwrap();
    let mut unbound = BTreeSet::new();
    let mut stubbed_called = BTreeSet::new();
    for p in &slint {
        let text: String = std::fs::read_to_string(p)
            .unwrap()
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for c in call.captures_iter(&text) {
            let (g, m) = (c[1].to_string(), c[2].to_string());
            let is_cb = def
                .global_callbacks(&g)
                .is_some_and(|mut cb| cb.any(|n| n == m));
            let bound = named.contains(&(g.clone(), m.clone()))
                || (answers.contains(&format!("\"{g}\"")) && answers.contains(&format!("\"{m}\"")))
                || table.contains(&format!("(\"{g}\", \"{m}\")"))
                || overlay
                    .iter()
                    .any(|(og, text)| *og == g && text.contains(&format!("(\"{m}\",")));
            let key = format!("{g}.{m}");
            if is_cb && !bound && STUBBED.contains(&key.as_str()) {
                stubbed_called.insert(key);
            } else if is_cb && !bound {
                unbound.insert(key);
            }
        }
    }
    assert!(
        unbound.is_empty(),
        "the theme calls what the host never binds: {unbound:#?}"
    );
    // the stub list only names what the theme still calls and the host still does not answer (E3-5e.0: the two
    // Forms pair callbacks had no caller left)
    let stale: Vec<&&str> = STUBBED
        .iter()
        .filter(|k| !stubbed_called.contains(**k))
        .collect();
    assert!(
        stale.is_empty(),
        "stubs the theme no longer calls, or the host now answers: {stale:?}"
    );

    let mut missing = Vec::new();
    for (g, m) in &named {
        if !globals.contains(g) {
            missing.push(format!("{g}.{m}: no such global"));
            continue;
        }
        let there = def
            .global_properties(g)
            .is_some_and(|mut p| p.any(|(n, _)| &n == m))
            || def
                .global_callbacks(g)
                .is_some_and(|mut p| p.any(|n| &n == m))
            || def
                .global_functions(g)
                .is_some_and(|mut p| p.any(|n| &n == m));
        if !there {
            missing.push(format!("{g}.{m}: no such member"));
        }
    }
    assert!(
        missing.is_empty(),
        "the host names what the scene does not have: {missing:#?}"
    );
}
