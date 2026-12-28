//! The parity test of End 3: the typed layer (the Hub) must put every member the live host (NXE) puts.
//!
//! It reads the source, not the running programs:
//! * `crates/lco-nxe/src`: every literal `put("Global", "member"`;
//! * `crates/lco-api/src` and `crates/lco-ui/src`: every literal `set*("Global", "member"`, leaving out the lines between
//!   `// parity: blanks` and `// parity: end` (a fill that only writes the blank, the default of the member, is not a fill).
//!
//! A Live key the Hub does not fill must be in `parity.exempt` (key, the slice that will close it, a few words why). The
//! list only shrinks: a key the Hub fills now but is still listed fails the test too. `cargo test -p lco-api parity --
//! --nocapture` prints both lists.

use regex::Regex;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const EXEMPT: &str = include_str!("parity.exempt");

fn crate_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(name)
        .join("src")
}

fn rs_files(dir: &Path, into: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n != "tests") {
                rs_files(&p, into);
            }
        } else if p.extension().is_some_and(|x| x == "rs") {
            into.push(p);
        }
    }
}

/// The source of a file as the scan reads it: no comment lines, no inline `mod tests { .. }` (they sit at the end of a
/// file), and no blank fence. `None` for a file of tests, mocks or test kits.
fn code_of(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    let skip = name.ends_with("_tests.rs")
        || name.ends_with("_tests_props.rs")
        || name == "tests.rs"
        || matches!(
            name,
            "mock.rs"
                | "hub_lite.rs"
                | "golden_members.rs"
                | "parity_tests.rs"
                | "scene_names.rs"
                | "testkit.rs"
                | "bench.rs"
                | "demo.rs"
        );
    if skip {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    let lines: Vec<&str> = text.lines().collect();
    let mut out = String::new();
    let mut fenced = false;
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i].trim_start();
        if l.starts_with("#[cfg(test)]")
            && lines.get(i + 1..i + 3).is_some_and(|n| {
                n.iter()
                    .any(|x| x.trim_start().starts_with("mod ") && x.trim_end().ends_with('{'))
            })
        {
            break;
        }
        if l.starts_with("// parity: blanks") {
            fenced = true;
        } else if l.starts_with("// parity: end") {
            fenced = false;
        } else if !fenced && !l.starts_with("//") {
            out.push_str(lines[i]);
            out.push('\n');
        }
        i += 1;
    }
    Some(out)
}

fn keys_in(dir: &Path, call: &Regex) -> BTreeSet<String> {
    let mut files = vec![];
    rs_files(dir, &mut files);
    let mut keys = BTreeSet::new();
    for f in files {
        if let Some(code) = code_of(&f) {
            for c in call.captures_iter(&code) {
                keys.insert(format!("{}.{}", &c[1], &c[2]));
            }
        }
    }
    keys
}

use crate::dynamic_members::DYNAMIC;
fn live_keys() -> BTreeSet<String> {
    let re = Regex::new(r#"\bput\(\s*"([A-Z][A-Za-z0-9]*)"\s*,\s*"([a-z][a-z0-9-]*)""#).unwrap();
    let mut keys = keys_in(&crate_dir("lco-nxe"), &re);
    for (g, ms) in DYNAMIC {
        keys.extend(ms.iter().map(|m| format!("{g}.{m}")));
    }
    keys
}

/// The Hub's side of the same blind spot: members `fill.rs` sets in a loop, through a variable (real values, outside the
/// `parity: blanks` fences; loops inside a fence are blanks and stay uncounted on purpose). Written out by hand; the test
/// `the_hub_loop_list_is_not_stale` checks every name against the literals of `fill.rs` and every loop against this list.
/// `Tokens` is left out as on Live's side (the names are the theme's `[tokens]` table).
const HUB_DYNAMIC: &[(&str, &[&str])] = &[
    // fill.rs, the loop over `l.player`, `l.controllers`, `l.system`
    ("GuideMenu", &["player", "controllers", "system"]),
    // fill.rs, the two loops over `s.motion_ms` and `s.curves`
    (
        "Motion",
        &[
            "focus-ms",
            "move-ms",
            "panel-ms",
            "page-ms",
            "leave-ms",
            "stagger-ms",
            "hero-ms",
            "focus-curve",
            "panel-curve",
            "page-curve",
        ],
    ),
];

/// E3-5b.1: the members the Hub pushes through `page_family.rs` (the families it shares with the typed host: their
/// `set`/`set_list` calls sit inside a macro, so the literal scan cannot see them). Only these four globals count: the
/// other families of the file are for the typed host alone, the Hub's own literals cover them.
fn shared_family_keys() -> BTreeSet<String> {
    let code = std::fs::read_to_string(crate_dir("lco-api").join("page_family.rs")).unwrap();
    let entry = Regex::new(
        r#"^\s*[A-Z][A-Za-z]*\(.*\)\s+(?:set|list|games|owned)\s+[a-z_]+\s+"([a-z][a-z0-9-]*)""#,
    )
    .unwrap();
    let mut keys = BTreeSet::new();
    let mut global: Option<String> = None;
    for l in code.lines() {
        if l.starts_with("family!(") {
            global = l
                .rsplit('"')
                .nth(1)
                .filter(|g| ["Scenery", "LogoEditor", "Artwork", "Video"].contains(g))
                .map(str::to_string);
        } else if let (Some(g), Some(c)) = (&global, entry.captures(l)) {
            keys.insert(format!("{g}.{}", &c[1]));
        }
    }
    keys
}

fn hub_keys() -> BTreeSet<String> {
    let re = Regex::new(
        r#"\b(?:set|set_list|set_list_fresh|set_keyed_list|set_games|set_sections|set_game_list|set_theme_owned|set_property|set_global_property)\(\s*"([A-Z][A-Za-z0-9]*)"\s*,\s*"([a-z][a-z0-9-]*)""#,
    )
    .unwrap();
    let mut k = keys_in(&crate_dir("lco-api"), &re);
    k.extend(keys_in(&crate_dir("lco-ui"), &re));
    k.extend(shared_family_keys());
    for (g, ms) in HUB_DYNAMIC {
        k.extend(ms.iter().map(|m| format!("{g}.{m}")));
    }
    k
}

#[test]
fn the_hub_loop_list_is_not_stale() {
    let path = crate_dir("lco-api").join("fill.rs");
    let code = code_of(&path).expect("fill.rs is scanned");
    // every listed member is a string literal of fill.rs (or of the source the loop reads, a name list in a loop)
    for (g, ms) in HUB_DYNAMIC {
        for m in *ms {
            assert!(
                code.contains(&format!("\"{m}\"")),
                "{g}.{m} is in HUB_DYNAMIC but fill.rs has no \"{m}\""
            );
        }
    }
    // every loop of fill.rs outside the blank fences sets a global that the list names (or Tokens)
    let re =
        Regex::new(r#"\b(?:set|set_list)\(\s*"([A-Z][A-Za-z0-9]*)"\s*,\s*[&*]?[a-z_]+\s*[,)]"#)
            .unwrap();
    let known: BTreeSet<&str> = HUB_DYNAMIC.iter().map(|d| d.0).collect();
    let unknown: Vec<String> = re
        .captures_iter(&code)
        .map(|c| c[1].to_string())
        .filter(|g| g != "Tokens" && !known.contains(g.as_str()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    assert!(
        unknown.is_empty(),
        "fill.rs sets members of these globals through a variable: add them to HUB_DYNAMIC: {unknown:?}"
    );
}

/// `parity.exempt`: (key, slice, why) of every line.
fn exempt() -> Vec<(String, String, String)> {
    EXEMPT
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let mut p = l.splitn(3, char::is_whitespace);
            let key = p.next().unwrap_or_default().to_string();
            let slice = p.next().unwrap_or_default().trim().to_string();
            let why = p.next().unwrap_or_default().trim().to_string();
            (key, slice, why)
        })
        .collect()
}

#[test]
fn the_scan_reads_a_multi_line_call_and_the_fence() {
    let re = Regex::new(r#"\bput\(\s*"([A-Z][A-Za-z0-9]*)"\s*,\s*"([a-z][a-z0-9-]*)""#).unwrap();
    let src = "self.put(\n  \"Lco\",\n  \"x-y\",\n  n(1.0));\nkey(\"Space\", \"space\", 5.0)\ntester_put(\"No\", \"c\")";
    let got: Vec<String> = re
        .captures_iter(src)
        .map(|c| format!("{}.{}", &c[1], &c[2]))
        .collect();
    assert_eq!(got, vec!["Lco.x-y".to_string()]);
}

#[test]
fn the_lists_are_not_empty() {
    // a moved folder or a changed call spelling would make both lists empty and the parity test pass for nothing
    assert!(live_keys().len() > 250, "{}", live_keys().len());
    assert!(hub_keys().len() > 300, "{}", hub_keys().len());
}

#[test]
fn the_hub_puts_every_member_the_live_host_puts() {
    let hub = hub_keys();
    let ex = exempt();
    let listed: BTreeSet<&str> = ex.iter().map(|e| e.0.as_str()).collect();
    let missing: Vec<String> = live_keys()
        .into_iter()
        .filter(|k| !hub.contains(k) && !listed.contains(k.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "Live puts these members and the Hub does not: fill them from the same lco-core helper, or (if a later slice \
         closes them) list them in crates/lco-api/src/parity.exempt:\n{}",
        missing.join("\n")
    );
}

#[test]
fn no_exemption_is_stale() {
    let hub = hub_keys();
    let live = live_keys();
    let mut bad = vec![];
    let mut seen = BTreeSet::new();
    for (key, slice, why) in exempt() {
        if !seen.insert(key.clone()) {
            bad.push(format!("{key}: listed twice"));
        }
        if !["E3-2b", "E3-3", "E3-4", "E3-5"].contains(&slice.as_str()) {
            bad.push(format!(
                "{key}: the slice `{slice}` is not E3-2b, E3-3, E3-4 or E3-5"
            ));
        }
        if why.is_empty() {
            bad.push(format!("{key}: no reason"));
        }
        if hub.contains(&key) {
            bad.push(format!("{key}: the Hub fills it now, delete the line"));
        }
        if !live.contains(&key) {
            bad.push(format!("{key}: Live does not put it"));
        }
    }
    assert!(
        bad.is_empty(),
        "parity.exempt is out of date:\n{}",
        bad.join("\n")
    );
}

/// Report only (E3-5 reads it): what the Hub puts that Live never does.
#[test]
fn the_hub_only_members_are_reported() {
    let live = live_keys();
    let only: Vec<String> = hub_keys()
        .into_iter()
        .filter(|k| !live.contains(k))
        .collect();
    println!("{} members the Hub puts and Live never does:", only.len());
    for k in &only {
        println!("  {k}");
    }
    let ex = exempt();
    let mut per: std::collections::BTreeMap<&str, usize> = Default::default();
    for e in &ex {
        *per.entry(e.1.as_str()).or_default() += 1;
    }
    println!("{} exempt keys: {per:?}", ex.len());
}
