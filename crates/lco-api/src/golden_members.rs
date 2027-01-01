//! The member list of the theme API and the two golden themes that reference every member.
//!
//! * `themes/_golden-api1/members-1.0.txt` is the frozen snapshot of the 1.0 surface (every struct
//!   field, global property, callback and function of api.slint at 1.0). A later edit that drops,
//!   renames or retypes one of them fails `the_1_0_surface_is_still_in_api_slint`.
//! * The tail of `themes/_golden-api1/theme.slint` is generated from that snapshot: a component that
//!   reads every property, calls every callback and function and reads every struct field. If a
//!   member goes away or changes type the golden theme stops compiling. The tail of
//!   `themes/_golden-api11/theme.slint` does the same for what 1.1 added.
//! * `themes/_golden-api11/members-1.1.txt` is the snapshot of the whole 1.1 surface (members plus
//!   the `struct` and `global` names). The tail of `themes/_golden-api12/theme.slint` reads every member added
//!   after it (1.2, phase 4 M0). The 1.0 and 1.1 files import only the names that existed in 1.1, so
//!   adding 1.2 changes neither of them: the two older themes compile unchanged against the 1.2 file.
//! * `themes/_golden-api12/members-1.2.txt` is the snapshot of the whole 1.2 surface (phase 4, taken from
//!   `a4cb2b7:themes/lco/api.slint`). The tail of `_golden-api12/theme.slint` reads only what 1.2 added
//!   and imports only the 1.2 names; the tail of `themes/_golden-api13/theme.slint` reads every member
//!   1.3 added (phase perf: the grouped view's two indices) and imports only the 1.3 names.
//! * `themes/_golden-api13/members-1.3.txt` is the snapshot of the whole 1.3 surface (phase perf, taken
//!   from `010e970:themes/lco/api.slint`); the tail of `themes/_golden-api14/theme.slint` reads every
//!   member added after it (1.4, phase 6a: `Motion.idle`, `Params.aspect`). 1.3 and 1.4 add no struct
//!   or global, so the older files keep their imports.
//! * `themes/_golden-api14/members-1.4.txt` is the snapshot of the whole 1.4 surface; the tail of
//!   `themes/_golden-api16/theme.slint` reads every member added after it (1.6: news, pictures, logo
//!   places, decks). There is no 1.5: that was the number of the NXE theme's own copy of the library,
//!   which was never published; what it had and this file lacked arrived in 1.9.
//! * `themes/_golden-api16/members-1.6.txt` is the snapshot of the whole 1.6 surface (taken from
//!   `8f50f2d:themes/lco/api.slint`); the tail of `themes/_golden-api17/theme.slint` reads every member
//!   added after it (1.7: music, launch options).
//! * `themes/_golden-api17/members-1.7.txt` is the snapshot of the whole 1.7 surface (taken from the
//!   installed 1.7 `api.slint`); the tail of `themes/_golden-api18/theme.slint` reads every member
//!   added after it (1.8: channels, profile, the avatar, past creations).
//! * `themes/_golden-api18/members-1.8.txt` is the snapshot of the whole 1.8 surface (taken from the 1.8
//!   `api.slint` before the merge of the console's own library); the tail of `themes/_golden-api19/theme.slint`
//!   reads every member added after it (1.9: what NXE's copy of the library had and the public one lacked).
//! * `themes/_golden-api19/members-1.9.txt` is the snapshot of the whole 1.9 surface (`write_the_1_9_snapshot`).
//! * `themes/_golden-api110/members-1.10.txt` is the snapshot of the whole 1.10 surface (`write_the_1_10_snapshot`); the tail of
//!   `themes/_golden-api110/theme.slint` reads every member added after 1.9 (the NXE globals that became public:
//!   Intro, Intros, Pads, Decks.find and revision, Params.options-of and preview, LogoPlaces.set-at, DialogSpec.subject-*).
//!   The folder is `_golden-api110` (`_golden-api1` followed by 10), which `crates/lco-themes/build.rs` maps to `members-1.10.txt`.
//! * `themes/_golden-api111/members-1.11.txt` is the snapshot of the whole 1.11 surface (`write_the_1_11_snapshot`); the tail of
//!   `themes/_golden-api111/theme.slint` reads every member added after 1.10 (`Forms.choose-id` and `toggle-id`). The folder is
//!   `_golden-api111`, which `crates/lco-themes/build.rs` maps to `members-1.11.txt`.
//! * `themes/_golden-api112/members-1.12.txt` is the snapshot of the whole 1.12 surface (`write_the_1_12_snapshot`); the tail of
//!   `themes/_golden-api112/theme.slint` reads every member added after 1.11 (the global `Frames` and its structs, PresentMon).
//! * `themes/_golden-api113/members-1.13.txt` is the snapshot of the whole 1.13 surface (`write_the_1_13_snapshot`); the tail of
//!   `themes/_golden-api113/theme.slint` reads every member added after 1.12 (the global `Modes` and `GraphicsMode`).
//! * `themes/_golden-api114/members-1.14.txt` is the snapshot of the whole 1.14 surface (`write_the_1_14_snapshot`); the tail of
//!   `themes/_golden-api114/theme.slint` reads every member added after 1.13 (the globals `PadTest` and `GuidePages`, `GuideRow`,
//!   `FormFact`, the facts of `Forms`, `FormRow.glyph`, `Field.rank`).
//! * `themes/_golden-api115/members-1.15.txt` is the snapshot of the whole 1.15 surface (`write_the_1_15_snapshot`); the tail of
//!   `themes/_golden-api115/theme.slint` reads every member added after 1.14 (`DialogSpec.subject-kind`).
//! * `themes/_golden-api117/members-1.17.txt` is the snapshot of the whole 1.17 surface (`write_the_1_17_snapshot`, taken from
//!   the installed 1.17 `api.slint`); `themes/_golden-api117/theme.slint` reads every member added after 1.15 (the globals
//!   `GamePage`, `Scenery`, `WideCovers`, `LogoEditor` and `Blanks`, the struct `WideCover`; one host, stage 2a). 1.16 adds nothing.
//! * `themes/_golden-api118/members-1.18.txt` is the snapshot of the whole 1.18 surface (`write_the_1_18_snapshot`, taken from
//!   the installed 1.18 `api.slint`); `themes/_golden-api118/theme.slint` reads every member added after 1.17 (the global
//!   `Browser`, the struct `BrowserTab`, `ChannelItem.state`, `Blanks.browser-tab`: the web browser of the Apps channel).
//! * `themes/_golden-api119/members-1.19.txt` is the snapshot of the whole 1.19 surface (`write_the_1_19_snapshot`, taken from
//!   the installed 1.19 `api.slint`); `themes/_golden-api119/theme.slint` reads every member added after 1.18
//!   (`TextEntry.done-label`, `Browser.zoom` and `zoom-step`: the keyboard of a clicked field of a web page, and its zoom).
//! * `themes/_golden-api120/theme.slint` reads every member added after 1.19 (`Browser.strip` and `strip-held`: the
//!   browser's tab strip). It is the last group of `split()`.
//! * `themes/_golden-api121/theme.slint` reads every member added after 1.20 (the stage 3 words: `Choice.shown`, `Hint.face`,
//!   `DialogSpec.confirm`, the toast's `shown`, `serial` and `pinned`, `Actions.invoke-menu`, `Dialog.cancel`, ...). It is a group
//!   of `split()`; `themes/_golden-api120/members-1.20.txt` is the snapshot of the whole 1.20 surface.
//! * `themes/_golden-api122/theme.slint` reads every member added after 1.21 (the leftover words: `Rules.match-text`, `RuleNode.line`,
//!   `NewsItem.byline`, `Facet.chosen-text`, `Game.side-lines`, ...). It is a group of `split()`;
//!   `themes/_golden-api121/members-1.21.txt` is the snapshot of the whole 1.21 surface.
//! * `themes/_golden-api123/theme.slint` reads every member added after 1.22 (the global `Shaders`, `Avatar.notice` and
//!   `Avatar.gaze`). It is the last group of `split()`; `themes/_golden-api122/members-1.22.txt` is the snapshot of the whole
//!   1.22 surface (taken from the 1.22 `api.slint` of the last commit).
//! * `themes/_golden-api125/members-1.25.txt` is the snapshot of the whole 1.25 surface (`write_the_1_25_snapshot`, taken from
//!   the 1.25 `api.slint`); `themes/_golden-api126/theme.slint` reads every member added after 1.25 (the global `Calibration`,
//!   the stick calibration wizard, and `PadTest.highlight`). It is a group of `split()`.
//! * `themes/_golden-api126/members-1.26.txt` is the snapshot of the whole 1.26 surface (`write_the_1_26_snapshot`, taken from
//!   the 1.26 `api.slint`); `themes/_golden-api127/theme.slint` reads every member added after 1.26 (`GuideMenu.tab-list`,
//!   `tab-kinds` and `tab-empty`). It is a group of `split()`.
//! * `themes/_golden-api127/members-1.27.txt` is the snapshot of the whole 1.27 surface (`write_the_1_27_snapshot`, taken from
//!   the 1.27 `api.slint`); `themes/_golden-api128/theme.slint` reads every member added after 1.27 (the game page of `Shaders`:
//!   `game-open` and the `game-*` members, `ShaderSegment`, `ShaderMark`). It is a group of `split()`.
//! * `themes/_golden-api129/members-1.29.txt` is the snapshot of the 1.28 surface plus exactly the members 1.29 adds
//!   (`write_the_1_29_snapshot` names them: `GuideRow.profile`, `GuideRow.checked`, `GuideMenu.tab-start`), never the whole
//!   current surface, which would class the members of later minors as 1.29; `themes/_golden-api129/theme.slint` reads them.
//! * `themes/_golden-api151/theme.slint` reads the one member added after 1.49 (`Lco.arriving`). It is a group of `split()`;
//!   `themes/_golden-api151/members-1.51.txt` is the snapshot of the whole 1.51 surface (`write_the_1_51_snapshot`, taken from the
//!   1.51 `api.slint`).
//! * `themes/_golden-api152/theme.slint` reads every member added after 1.51 (`FrameSession.tile` and `FrameGame.tile`). It is a
//!   group of `split()`; `themes/_golden-api152/members-1.52.txt` is the snapshot of the whole 1.52 surface (`write_the_1_52_snapshot`,
//!   taken from the installed 1.52 `api.slint`).
//! * `themes/_golden-api153/theme.slint` reads every member added after 1.52 (the struct `SideGame` and `Library.side`, `GuideMenu.foot`,
//!   `ActionItem.sign`, and `logo`, `has-logo`, `line` and `covers` of `ChannelItem`). It is a group of `split()`;
//!   `themes/_golden-api153/members-1.53.txt` is the snapshot of the whole 1.53 surface (`write_the_1_53_snapshot`, taken from the installed
//!   1.53 `api.slint`).
//! * `themes/_golden-api154/theme.slint` reads every member added after 1.53 (the global `Backups` with its structs, `Lco.entering`). It is
//!   a group of `split()`; `themes/_golden-api154/members-1.54.txt` is the snapshot of the whole 1.54 surface (`write_the_1_54_snapshot`,
//!   taken from the installed 1.54 `api.slint`).
//! * `themes/_golden-api156/theme.slint` reads every member added after 1.54 (`Scenery.cover-key`, `cover` and `has-cover`; 1.55 was never
//!   published). It is a group of `split()`; `themes/_golden-api156/members-1.56.txt` is the snapshot of the whole 1.56 surface
//!   (`write_the_1_56_snapshot`).
//! * `themes/_golden-api157/theme.slint` reads every member added after 1.56 (`System.net-kind` and `net-level`);
//!   `themes/_golden-api157/members-1.57.txt` is the snapshot of the whole 1.57 surface (`write_the_1_57_snapshot`; 1.58 added no member).
//! * `themes/_golden-api159/theme.slint` reads every member added after 1.57 (the choices and the box of `DialogSpec`, `Dialog.tick`). From here
//!   on a version is no group of `split()` any more: `added()` gives what is in one snapshot and not in the one before.
//!   `themes/_golden-api159/members-1.59.txt` is the snapshot of the whole 1.59 surface (`write_the_1_59_snapshot`).
//! * `themes/_golden-api160/theme.slint` reads every member added after 1.59 (the global `Friends` with its two structs).
//!   `themes/_golden-api160/members-1.60.txt` is the snapshot of the whole 1.60 surface (`write_the_1_60_snapshot`).
//! * `themes/_golden-api161/theme.slint` reads every member added after 1.60 (the two layers of `Attract` and OLED mode).
//!   `themes/_golden-api161/members-1.61.txt` is the snapshot of the whole 1.61 surface (`write_the_1_61_snapshot`).
//! * `themes/_golden-api162/theme.slint` reads every member added after 1.61 (the official extensions).
//!   `themes/_golden-api162/members-1.62.txt` is the snapshot of the whole 1.62 surface (`write_the_1_62_snapshot`).
//! * `themes/_golden-api163/theme.slint` reads every member added after 1.62 (the card about playing with a friend).
//!   `themes/_golden-api163/members-1.63.txt` is the snapshot of the whole 1.63 surface (`write_the_1_63_snapshot`).
//! * `themes/_golden-api164/theme.slint` reads every member added after 1.63 (the page "updates").
//! * Bless after a deliberate additive change: `LCO_BLESS_GOLDEN=1 cargo test -p lco-api golden_members`.
//!   Snapshot of 1.0 from an old api.slint: `LCO_SNAPSHOT_FROM=<file> cargo test -p lco-api write_the_1_0_snapshot -- --ignored`.

use super::contract_tests::themes_dir;
use std::collections::BTreeSet;

const MARK: &str =
    "// ---- GENERATED MEMBERS (do not edit; see crates/lco-api/src/golden_members.rs) ----";
const END: &str = "// ---- END OF GENERATED MEMBERS ----\n";

pub use lco_themes::members::{Member, parse};

fn default_for(t: &str) -> &'static str {
    match t {
        "string" => "\"\"",
        "int" => "0",
        "float" => "0.0",
        "bool" => "false",
        "length" => "0px",
        // 1.21: the one struct a callback takes
        "LogoFrame" => "{ w: 0.0, h: 0.0, room: 0.0, left: 0.0, low: 0.0, unit: 0.0, px: 0.0 }",
        _ => "\"\"",
    }
}

fn alias(t: &str, structs: &[String]) -> String {
    let mut out = String::new();
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if structs.contains(word) {
            out.push_str("T_");
        }
        out.push_str(word);
        word.clear();
    };
    for c in t.chars() {
        if c.is_alphanumeric() || c == '-' || c == '_' {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// The generated component text for the given members.
pub fn generate(structs: &[String], globals: &[String], members: &[Member], comp: &str) -> String {
    let mut o = String::new();
    o.push_str(MARK);
    o.push('\n');
    // only the structs and the globals these members touch: an import alone counts as a use to the version gate, and an
    // older golden theme must not name a struct or a global a later API added (1.28 added the first structs after 1.23)
    let mentions = |t: &str, name: &str| {
        t.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_'))
            .any(|w| w == name)
    };
    let used_structs: Vec<&String> = structs
        .iter()
        .filter(|s| {
            members.iter().any(|m| match m {
                Member::Field(owner, _, t) => owner == *s || mentions(t, s),
                Member::Prop(_, _, t) => mentions(t, s),
                Member::Callback(_, _, a, r, _) | Member::Func(_, _, a, r) => {
                    mentions(r, s) || a.iter().any(|t| mentions(t, s))
                }
            })
        })
        .collect();
    let used_globals: Vec<&String> = globals
        .iter()
        .filter(|g| {
            members.iter().any(|m| match m {
                Member::Field(..) => false,
                Member::Prop(mg, ..) | Member::Callback(mg, ..) | Member::Func(mg, ..) => mg == *g,
            })
        })
        .collect();
    let imp: Vec<String> = used_structs
        .iter()
        .map(|s| format!("{s} as T_{s}"))
        .chain(used_globals.iter().map(|g| format!("{g} as G_{g}")))
        .collect();
    // a minor that added words and no member (1.24) imports nothing: an empty import list does not compile
    if !imp.is_empty() {
        o.push_str(&format!(
            "import {{ {} }} from \"@lco/api.slint\";\n",
            imp.join(", ")
        ));
    }
    o.push_str(&format!("component {comp} inherits Rectangle {{\n"));
    let mut calls = String::new();
    let mut seen_structs = BTreeSet::new();
    for (i, m) in members.iter().enumerate() {
        match m {
            Member::Field(s, f, t) => {
                if seen_structs.insert(s.clone()) {
                    o.push_str(&format!("    property <T_{s}> s-{s};\n"));
                }
                o.push_str(&format!(
                    "    property <{}> f{i}: s-{s}.{f};\n",
                    alias(t, structs)
                ));
            }
            Member::Prop(g, p, t) => {
                o.push_str(&format!(
                    "    property <{}> p{i}: G_{g}.{p};\n",
                    alias(t, structs)
                ));
            }
            Member::Callback(g, c, a, r, pure) => {
                let args: Vec<&str> = a.iter().map(|t| default_for(t)).collect();
                if *pure {
                    o.push_str(&format!(
                        "    property <{}> c{i}: G_{g}.{c}({});\n",
                        alias(r, structs),
                        args.join(", ")
                    ));
                } else {
                    calls.push_str(&format!("        G_{g}.{c}({});\n", args.join(", ")));
                }
            }
            Member::Func(g, c, a, r) => {
                let args: Vec<&str> = a.iter().map(|t| default_for(t)).collect();
                o.push_str(&format!(
                    "    property <{}> n{i}: G_{g}.{c}({});\n",
                    alias(r, structs),
                    args.join(", ")
                ));
            }
        }
    }
    o.push_str(
        "    // calling a callback makes sure it exists with these parameters; nothing runs it\n",
    );
    o.push_str(&format!(
        "    public function call-all() {{\n{calls}    }}\n}}\n"
    ));
    o.push_str(END);
    o
}

fn api_src() -> String {
    std::fs::read_to_string(themes_dir().join("lco/api.slint")).unwrap()
}

fn snapshot_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api1/members-1.0.txt")
}

fn snapshot_lines() -> BTreeSet<String> {
    std::fs::read_to_string(snapshot_path())
        .unwrap()
        .lines()
        .map(str::to_string)
        .filter(|l| !l.is_empty())
        .collect()
}

#[test]
#[ignore = "run by hand to (re)write the 1.0 snapshot from an old api.slint"]
fn write_the_1_0_snapshot() {
    let from = std::env::var("LCO_SNAPSHOT_FROM").expect("LCO_SNAPSHOT_FROM");
    let (_, _, ms) = parse(&std::fs::read_to_string(from).unwrap());
    let lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    std::fs::write(
        snapshot_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_0_surface_is_still_in_api_slint() {
    let (_, _, now) = parse(&api_src());
    let now: BTreeSet<String> = now.iter().map(Member::line).collect();
    let snap = snapshot_lines();
    assert!(
        snap.len() > 500,
        "the snapshot is empty or short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.0 members that were removed, renamed or retyped in api.slint (an edit inside major version 1 is not allowed): {gone:#?}"
    );
}

fn snapshot_11_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api11/members-1.1.txt")
}

fn snapshot_11_lines() -> BTreeSet<String> {
    std::fs::read_to_string(snapshot_11_path())
        .unwrap()
        .lines()
        .map(str::to_string)
        .filter(|l| !l.is_empty())
        .collect()
}

#[test]
#[ignore = "run by hand to (re)write the 1.1 snapshot from the api.slint of phase 3 (git show de0bbb8:themes/lco/api.slint)"]
fn write_the_1_1_snapshot() {
    let from = std::env::var("LCO_SNAPSHOT_FROM").expect("LCO_SNAPSHOT_FROM");
    let (structs, globals, ms) = parse(&std::fs::read_to_string(from).unwrap());
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_11_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_1_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_11_lines();
    assert!(
        snap.len() > 600,
        "the 1.1 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.1 members that were removed, renamed or retyped in api.slint (an edit inside major version 1 is not allowed): {gone:#?}"
    );
}

/// (structs, globals) of the current api.slint that are in a snapshot, in api.slint order: the names a
/// golden file of that version imports.
fn names_in(snap: &BTreeSet<String>) -> (Vec<String>, Vec<String>) {
    let (structs, globals, _) = parse(&api_src());
    (
        structs
            .into_iter()
            .filter(|s| snap.contains(&format!("struct {s}")))
            .collect(),
        globals
            .into_iter()
            .filter(|g| snap.contains(&format!("global {g}")))
            .collect(),
    )
}

/// (structs, globals) that existed in 1.0, from the members of its snapshot (it has no `struct X`
/// lines): the names the 1.0 golden file imports. A 1.0 theme may not import MediaItem or StatRank (1.1).
fn names_10() -> (Vec<String>, Vec<String>) {
    let (structs, globals, _) = parse(&api_src());
    let snap = snapshot_lines();
    let has = |kinds: &[&str], n: &String| {
        snap.iter()
            .any(|l| kinds.iter().any(|k| l.starts_with(&format!("{k} {n}."))))
    };
    (
        structs.into_iter().filter(|s| has(&["field"], s)).collect(),
        globals
            .into_iter()
            .filter(|g| has(&["prop", "callback", "pure-callback", "fn"], g))
            .collect(),
    )
}

/// (structs, globals) that existed in 1.1: the names the 1.1 golden file imports.
fn names_11() -> (Vec<String>, Vec<String>) {
    names_in(&snapshot_11_lines())
}

fn snapshot_12_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api12/members-1.2.txt")
}

fn snapshot_12_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_12_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.2 snapshot from the api.slint of phase 4 (git show a4cb2b7:themes/lco/api.slint)"]
fn write_the_1_2_snapshot() {
    let from = std::env::var("LCO_SNAPSHOT_FROM").expect("LCO_SNAPSHOT_FROM");
    let lines = lco_themes::members::surface(&std::fs::read_to_string(from).unwrap());
    std::fs::write(
        snapshot_12_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_2_surface_is_still_in_api_slint() {
    let now = lco_themes::members::surface(&api_src());
    let snap = snapshot_12_lines();
    assert!(
        snap.len() > 800,
        "the 1.2 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.2 members that were removed, renamed or retyped in api.slint (an edit inside major version 1 is not allowed): {gone:#?}"
    );
}

fn snapshot_13_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api13/members-1.3.txt")
}

fn snapshot_13_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_13_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.3 snapshot from the api.slint of phase perf (git show 010e970:themes/lco/api.slint)"]
fn write_the_1_3_snapshot() {
    let from = std::env::var("LCO_SNAPSHOT_FROM").expect("LCO_SNAPSHOT_FROM");
    let lines = lco_themes::members::surface(&std::fs::read_to_string(from).unwrap());
    std::fs::write(
        snapshot_13_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_3_surface_is_still_in_api_slint() {
    let now = lco_themes::members::surface(&api_src());
    let snap = snapshot_13_lines();
    assert!(
        snap.len() > snapshot_12_lines().len(),
        "the 1.3 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.3 members that were removed, renamed or retyped in api.slint (an edit inside major version 1 is not allowed): {gone:#?}"
    );
}

/// members of the current api.slint split into 1.0, added in 1.1 to 1.4, added in 1.6, added in
/// 1.7, added in 1.8, added in 1.9, added in 1.10, added in 1.11, added in 1.12, added in 1.13, added in 1.14, added in 1.15,
/// added in 1.17 (1.16 adds nothing), added in 1.18, added in 1.19, added in 1.20, added in 1.21, added in 1.22, added in 1.23, added in 1.24, added in 1.25, added in 1.26, added in 1.27, added in 1.28, added in 1.29, added in 1.30 ... 1.35, 1.37 ... 1.44, 1.46, 1.49, 1.51 ... 1.54, 1.56 (one group each) and added since (1.57 and later: `added`)
fn split() -> [Vec<Member>; 50] {
    let (_, _, ms) = parse(&api_src());
    let snaps = [
        snapshot_lines(),
        snapshot_11_lines(),
        snapshot_12_lines(),
        snapshot_13_lines(),
        snapshot_14_lines(),
        snapshot_16_lines(),
        snapshot_17_lines(),
        snapshot_18_lines(),
        snapshot_19_lines(),
        snapshot_110_lines(),
        snapshot_111_lines(),
        snapshot_112_lines(),
        snapshot_113_lines(),
        snapshot_114_lines(),
        snapshot_115_lines(),
        snapshot_117_lines(),
        snapshot_118_lines(),
        snapshot_119_lines(),
        snapshot_120_lines(),
        snapshot_121_lines(),
        snapshot_122_lines(),
        snapshot_123_lines(),
        snapshot_124_lines(),
        snapshot_125_lines(),
        snapshot_126_lines(),
        snapshot_127_lines(),
        snapshot_128_lines(),
        snapshot_129_lines(),
        snapshot_130_lines(),
        snapshot_131_lines(),
        snapshot_132_lines(),
        snapshot_133_lines(),
        snapshot_134_lines(),
        snapshot_135_lines(),
        snapshot_137_lines(),
        snapshot_138_lines(),
        snapshot_139_lines(),
        snapshot_140_lines(),
        snapshot_141_lines(),
        snapshot_142_lines(),
        snapshot_143_lines(),
        // (1.45 added no member)
        snapshot_144_lines(),
        // (1.47 and 1.48 added none)
        snapshot_146_lines(),
        // (1.50 added none)
        snapshot_149_lines(),
        snapshot_151_lines(),
        snapshot_152_lines(),
        snapshot_153_lines(),
        snapshot_154_lines(),
        snapshot_156_lines(),
    ];
    let mut out: [Vec<Member>; 50] = std::array::from_fn(|_| Vec::new());
    for m in ms {
        let l = m.line();
        let i = snaps
            .iter()
            .position(|s| s.contains(&l))
            .unwrap_or(snaps.len());
        out[i].push(m);
    }
    out
}

/// the generated block of a file (it comes first: a component must be declared before it is used)
fn current_block(file: &str) -> String {
    let t = std::fs::read_to_string(themes_dir().join(file)).unwrap();
    match (t.find(MARK), t.find(END)) {
        (Some(a), Some(b)) => t[a..b + END.len()].to_string(),
        _ => String::new(),
    }
}

fn check_or_bless(file: &str, want: String) {
    let p = themes_dir().join(file);
    if std::env::var("LCO_BLESS_GOLDEN").is_ok() {
        let t = std::fs::read_to_string(&p).unwrap();
        let rest = match (t.find(MARK), t.find(END)) {
            (Some(a), Some(b)) => format!("{}{}", &t[..a], &t[b + END.len()..]),
            _ => t,
        };
        // after the leading comment lines, before the first import
        let at = rest.find("import ").unwrap();
        std::fs::write(&p, format!("{}{want}{}", &rest[..at], &rest[at..])).unwrap();
        return;
    }
    assert_eq!(
        current_block(file),
        want,
        "{file} does not reference every member of api.slint: bless it with LCO_BLESS_GOLDEN=1 cargo test -p lco-api golden_members"
    );
}

#[test]
fn golden_members_1_0_references_every_1_0_member() {
    let (structs, globals) = names_10();
    let [
        old,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    check_or_bless(
        "_golden-api1/theme.slint",
        generate(&structs, &globals, &old, "GoldenMembers10"),
    );
}

#[test]
fn golden_members_1_1_references_what_1_1_added() {
    let (structs, globals) = names_11();
    let [
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    assert!(new.len() > 10, "1.1 added members: {}", new.len());
    check_or_bless(
        "_golden-api11/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers11"),
    );
}

#[test]
fn golden_members_1_2_references_what_1_2_added() {
    let (structs, globals) = names_in(&snapshot_12_lines());
    let [
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    assert!(new.len() > 100, "1.2 added members: {}", new.len());
    check_or_bless(
        "_golden-api12/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers12"),
    );
}

#[test]
fn golden_members_1_3_references_what_1_3_added() {
    let (structs, globals) = names_in(&snapshot_13_lines());
    let [
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    // phase perf: `Library.selected-section-index` and `Library.selected-in-section`
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    assert_eq!(
        lines,
        vec![
            "prop Library.selected-section-index: int".to_string(),
            "prop Library.selected-in-section: int".to_string(),
        ],
        "1.3 added members"
    );
    check_or_bless(
        "_golden-api13/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers13"),
    );
}

#[test]
fn golden_members_1_6_references_what_1_6_added() {
    let (structs, globals) = names_in(&snapshot_16_lines());
    let [
        _,
        _,
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    let of = |g: &str| new.iter().any(|m| m.line().contains(&format!(" {g}.")));
    for g in ["Online", "Artwork", "LogoPlaces", "Decks", "Saves"] {
        assert!(of(g), "1.6 added {g}");
    }
    check_or_bless(
        "_golden-api16/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers16"),
    );
}

#[test]
fn golden_members_1_7_references_what_1_7_added() {
    let (structs, globals) = names_in(&snapshot_17_lines());
    let [
        _,
        _,
        _,
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    let of = |g: &str| new.iter().any(|m| m.line().contains(&format!(" {g}.")));
    for g in ["Music"] {
        assert!(of(g), "1.7 added {g}");
    }
    check_or_bless(
        "_golden-api17/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers17"),
    );
}

#[test]
fn golden_members_1_8_references_what_1_8_added() {
    let (structs, globals) = names_in(&snapshot_18_lines());
    let [
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    let of = |g: &str| new.iter().any(|m| m.line().contains(&format!(" {g}.")));
    for g in ["Channels", "Profile", "Avatar", "Creations"] {
        assert!(of(g), "1.8 added {g}");
    }
    check_or_bless(
        "_golden-api18/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers18"),
    );
}

#[test]
fn golden_members_1_9_references_what_1_9_added() {
    let (structs, globals) = names_in(&snapshot_19_lines());
    let [
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    let of = |g: &str| new.iter().any(|m| m.line().contains(&format!(" {g}.")));
    // 1.9: the shared library of the console's own theme (motion, page, shelf, style, text)
    for g in ["Motion", "Lco", "Params"] {
        assert!(of(g), "1.9 added {g}");
    }
    check_or_bless(
        "_golden-api19/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers19"),
    );
}

fn snapshot_19_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api19/members-1.9.txt")
}

fn snapshot_19_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_19_path()).unwrap())
}

/// Freezes the 1.9 surface (so the member gate of `lco-theme check` can tell a 1.9 member from a 1.10
/// one). `split()` uses it: the tail of `_golden-api19/theme.slint` is "what 1.9 added".
#[test]
#[ignore = "run by hand to (re)write the 1.9 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_9_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_19_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

fn snapshot_110_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api110/members-1.10.txt")
}

fn snapshot_110_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_110_path()).unwrap())
}

/// Freezes the 1.10 surface (the whole of api.slint at 1.10; 1.11 will split on it).
#[test]
#[ignore = "run by hand to (re)write the 1.10 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_10_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_110_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn golden_members_1_10_references_what_1_10_added() {
    let (structs, globals) = names_in(&snapshot_110_lines());
    let [
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    let of = |g: &str| new.iter().any(|m| m.line().contains(&format!(" {g}.")));
    // 1.10: the parts of NXE's private globals that became public (names as in api.slint)
    for g in ["Intros", "Pads", "Decks", "Params", "LogoPlaces", "Dialog"] {
        assert!(of(g) || g == "Dialog", "1.10 added to {g}");
    }
    check_or_bless(
        "_golden-api110/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers110"),
    );
}

fn snapshot_111_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api111/members-1.11.txt")
}

fn snapshot_111_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_111_path()).unwrap())
}

/// Freezes the 1.11 surface (the whole of api.slint at 1.11; 1.12 splits on it).
#[test]
#[ignore = "run by hand to (re)write the 1.11 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_11_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_111_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn golden_members_1_11_references_what_1_11_added() {
    let (structs, globals) = names_in(&snapshot_111_lines());
    let [
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    assert!(
        lines.iter().any(|l| l.contains("Forms.choose-id")),
        "1.11 added Forms.choose-id: {lines:#?}"
    );
    check_or_bless(
        "_golden-api111/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers111"),
    );
}

fn snapshot_112_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api112/members-1.12.txt")
}

fn snapshot_112_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_112_path()).unwrap())
}

/// Freezes the 1.12 surface (the whole of api.slint at 1.12; 1.13 splits on it).
#[test]
#[ignore = "run by hand to (re)write the 1.12 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_12_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_112_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn golden_members_1_12_references_what_1_12_added() {
    let (structs, globals) = names_in(&snapshot_112_lines());
    let [
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    assert!(
        lines.iter().any(|l| l.contains("Frames.select")),
        "1.12 added the global Frames: {lines:#?}"
    );
    check_or_bless(
        "_golden-api112/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers112"),
    );
}

fn snapshot_113_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api113/members-1.13.txt")
}

fn snapshot_113_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_113_path()).unwrap())
}

/// Freezes the 1.13 surface (the whole of api.slint at 1.13; 1.14 splits on it).
#[test]
#[ignore = "run by hand to (re)write the 1.13 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_13_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_113_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn golden_members_1_13_references_what_1_13_added() {
    let (structs, globals) = names_in(&snapshot_113_lines());
    let [
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    assert!(
        lines.iter().any(|l| l.contains("Modes.use")),
        "1.13 added the global Modes: {lines:#?}"
    );
    check_or_bless(
        "_golden-api113/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers113"),
    );
}

#[test]
fn golden_members_1_14_references_what_1_14_added() {
    let (structs, globals) = names_in(&snapshot_114_lines());
    let [
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    assert!(
        lines.iter().any(|l| l.contains("GuidePages.activate")),
        "1.14 added the global GuidePages: {lines:#?}"
    );
    check_or_bless(
        "_golden-api114/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers114"),
    );
}

fn snapshot_114_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api114/members-1.14.txt")
}

fn snapshot_114_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_114_path()).unwrap())
}

/// Freezes the 1.14 surface (the whole of api.slint at 1.14; 1.15 splits on it).
#[test]
#[ignore = "run by hand to (re)write the 1.14 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_14_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_114_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn golden_members_1_15_references_what_1_15_added() {
    let (structs, globals) = names_in(&snapshot_115_lines());
    let [
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    assert!(
        lines.iter().any(|l| l.contains("DialogSpec.subject-kind")),
        "1.15 added DialogSpec.subject-kind: {lines:#?}"
    );
    check_or_bless(
        "_golden-api115/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers115"),
    );
}

fn snapshot_115_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api115/members-1.15.txt")
}

fn snapshot_115_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_115_path()).unwrap())
}

/// Freezes the 1.15 surface (the whole of api.slint at 1.15; 1.17 splits on it).
#[test]
#[ignore = "run by hand to (re)write the 1.15 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_15_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_115_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_15_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_115_lines();
    assert!(
        snap.len() > 1000,
        "the 1.15 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.15 members gone from api.slint: {gone:#?}"
    );
}

#[test]
fn golden_members_1_17_references_what_1_17_added() {
    let (structs, globals) = names_in(&snapshot_117_lines());
    let [
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    assert!(
        lines.iter().any(|l| l.contains("GamePage.tiles")),
        "1.17 added the global GamePage: {lines:#?}"
    );
    check_or_bless(
        "_golden-api117/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers117"),
    );
}

fn snapshot_117_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api117/members-1.17.txt")
}

fn snapshot_117_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_117_path()).unwrap())
}

/// Freezes the 1.17 surface (the whole of api.slint at 1.17; 1.18 splits on it).
#[test]
#[ignore = "run by hand to (re)write the 1.17 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_17_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_117_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_17_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_117_lines();
    assert!(
        snap.len() > snapshot_115_lines().len(),
        "the 1.17 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.17 members gone from api.slint: {gone:#?}"
    );
}

#[test]
fn golden_members_1_18_references_what_1_18_added() {
    let (structs, globals) = names_in(&snapshot_118_lines());
    let [
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in [
        "Browser.go",
        "BrowserTab.audible",
        "ChannelItem.state",
        "Blanks.browser-tab",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.18 added {want}: {lines:#?}"
        );
    }
    check_or_bless(
        "_golden-api118/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers118"),
    );
}

fn snapshot_118_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api118/members-1.18.txt")
}

fn snapshot_118_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_118_path()).unwrap())
}

/// Freezes the 1.18 surface (the whole of api.slint at 1.18; 1.19 splits on it).
#[test]
#[ignore = "run by hand to (re)write the 1.18 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_18_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_118_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_18_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_118_lines();
    assert!(
        snap.len() > snapshot_117_lines().len(),
        "the 1.18 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.18 members gone from api.slint: {gone:#?}"
    );
}

#[test]
fn golden_members_1_19_references_what_1_19_added() {
    let (structs, globals) = names_in(&snapshot_119_lines());
    let [
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in ["TextEntry.done-label", "Browser.zoom:", "Browser.zoom-step"] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.19 added {want}: {lines:#?}"
        );
    }
    check_or_bless(
        "_golden-api119/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers119"),
    );
}

fn snapshot_119_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api119/members-1.19.txt")
}

fn snapshot_119_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_119_path()).unwrap())
}

/// Freezes the 1.19 surface (the whole of api.slint at 1.19; 1.20 splits on it).
#[test]
#[ignore = "run by hand to (re)write the 1.19 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_19_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_119_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_19_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_119_lines();
    assert!(
        snap.len() > snapshot_118_lines().len(),
        "the 1.19 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.19 members gone from api.slint: {gone:#?}"
    );
}

#[test]
fn golden_members_1_20_references_what_1_20_added() {
    let (structs, globals) = names_in(&snapshot_120_lines());
    let [
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in ["Browser.strip:", "Browser.strip-held"] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.20 added {want}: {lines:#?}"
        );
    }
    check_or_bless(
        "_golden-api120/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers120"),
    );
}

fn snapshot_120_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api120/members-1.20.txt")
}

fn snapshot_120_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_120_path()).unwrap())
}

/// Freezes the 1.20 surface (the whole of api.slint at 1.20; 1.21 splits on it).
#[test]
#[ignore = "run by hand to (re)write the 1.20 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_20_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_120_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_20_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_120_lines();
    assert!(
        snap.len() > snapshot_119_lines().len(),
        "the 1.20 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.20 members gone from api.slint: {gone:#?}"
    );
}

#[test]
fn golden_members_1_21_references_what_1_21_added() {
    // only the names 1.21 had: what 1.23 added later (the Shaders structs) is not a 1.21 name
    let (structs, globals) = names_in(&snapshot_121_lines());
    let [
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in [
        "Choice.shown:",
        "Hint.face:",
        "DialogSpec.confirm:",
        "ToastItem.shown:",
        "ToastItem.serial:",
        "ToastItem.pinned:",
        "Actions.menu-subtitle:",
        "Actions.invoke-menu(",
        "Dialog.cancel(",
        "Picker.empty-text:",
        "Toasts.press(",
        "Library.view-count-text:",
        "Library.filter-summary:",
        "Library.empty-text:",
        "Library.empty-action-label:",
        "Search.count-text:",
        "Search.empty-text:",
        "GamePage.played-text:",
        "GamePage.beat-main-text:",
        "GamePage.beat-extras-text:",
        "GamePage.beat-all-text:",
        "GamePage.empty-note:",
        "GamePage.sub-lines:",
        "Game.second-line:",
        "Game.hours-text:",
        "Game.last-text:",
        "GameDetail.about:",
        "GameDetail.about-label:",
        "GameDetail.size-text:",
        "GameDetail.source-text:",
        "Field.badge:",
        "Collection.enabled:",
        "Facet.chosen-count:",
        "Presets.active-name:",
        "Library.collection-list:",
        "Library.activate-collection(",
        "Library.rows:",
        "Library.selected-row:",
        "Library.select-row(",
        "LibraryRow.heading:",
        "Channel.count-text:",
        "Pair.shown:",
        "Pair.note:",
        "FormRow.shown:",
        "FormRow.note:",
        "FormRow.has-value:",
        "FormRow.side-text:",
        "FormRow.can-reset:",
        "FormRow.opens:",
        "Form.brief:",
        "Params.shown(",
        "Params.set(",
        "Themes.step-font-scale(",
        "Themes.step-motion-scale(",
        "Themes.font-scale-text:",
        "Themes.motion-scale-text:",
        "PadTest.l-mag:",
        "PadTest.r-mag:",
        "Music.nudge-volume(",
        "ChannelItem.badge:",
        "ChannelItem.title:",
        "ChannelItem.art-full:",
        "ChannelItem.face:",
        "ChannelItem.figure-id:",
        "ChannelItem.sign:",
        "Form.page-glyphs:",
        "Form.note:",
        "Form.ring:",
        "Form.style:",
        "Form.direct:",
        "Form.nested:",
        "Form.setting-count:",
        "Form.button-count:",
        "Form.up:",
        "FormRow.gear:",
        "FormRow.actions:",
        "FormRow.picker:",
        "FormRow.together:",
        "FormRow.own:",
        "FormRow.plain-count:",
        "FormRow.pad-mask:",
        "FormRow.plain-at:",
        "Choice.group:",
        "Choice.slot:",
        "Channel.empty-label:",
        "Channel.empty-detail:",
        "Channels.sub-empty:",
        "AvatarPreset.tone:",
        "Profile.games-line:",
        "Profile.last-line:",
        "Browser.zoom-text:",
        "Frames.empty-text:",
        "FrameGame.second:",
        "FrameGame.fps-text:",
        "FrameGame.header:",
        "FrameSession.second:",
        "FrameSession.fps-text:",
        "AchievementItem.shown-name:",
        "AchievementItem.shown-description:",
        "Achievements.summary:",
        "Achievements.empty-text:",
        "PanelRow.shown:",
        "PanelRow.pressable:",
        "Panel.byline:",
        "ExtensionInfo.state-text:",
        "ExtensionInfo.second-line:",
        "ExtensionInfo.details:",
        "ExtensionInfo.removable:",
        "Extensions.empty-text:",
        "SplashInfo.line:",
        "Game.played-line:",
        "Collection.count-text:",
        "Collection.kind-text:",
        "Section.count-text:",
        "ManagedItem.count-text:",
        "ManagedItem.flag-text:",
        "DialogSpec.progress-text:",
        "IntroItem.line:",
        "Music.volume-text:",
        "Music.empty-text:",
        "GamePage.start-line:",
        "GamePage.start-second:",
        "GuideMenu.player:",
        "GuideMenu.controllers:",
        "GuideMenu.system:",
        "GuideMenu.tabs:",
        "GuideMenu.empty:",
        "GuideMenu.quick-head:",
        "GuideMenu.shelves:",
        "GuideMenu.shelf-empty:",
        "TextEntry.pad-grid:",
        "TextEntry.side-keys:",
        "Profile.fact:",
        "Profile.fact-several:",
        "Profile.fact-next(",
        "Profile.says:",
        "Profile.bars:",
        "Profile.rows:",
        "Profile.activate(",
        "Themes.active-index:",
        "Themes.active-messages:",
        "Session.play(",
        "Avatar.cards:",
        "Avatar.activate-card(",
        "Avatar.edit-cards:",
        "Avatar.edit-start:",
        "Avatar.cycle-face(",
        "AvatarCard.action:",
        "AvatarEditCard.mirrored:",
        "FormRow.swatch:",
        "FormRow.camera:",
        "Choice.figure:",
        "Frames.open-game:",
        "Frames.cursor-row:",
        "Frames.enter(",
        "Frames.leave(",
        "Frames.cursor(",
        "Form.level:",
        "Form.sub-row:",
        "Form.own-back:",
        "Forms.press(",
        "Forms.back(",
        "Forms.nudge(",
        "Forms.look(",
        "LogoEditor.draft:",
        "LogoEditor.size-text:",
        "LogoEditor.frame(",
        "LogoEditor.grow(",
        "LogoEditor.save(",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.21 added {want}: {lines:#?}"
        );
    }
    check_or_bless(
        "_golden-api121/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers121"),
    );
}

fn snapshot_121_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api121/members-1.21.txt")
}

fn snapshot_121_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_121_path()).unwrap())
}

/// Freezes the 1.21 surface (the whole of api.slint at 1.21; 1.22 splits on it).
#[test]
#[ignore = "run by hand to (re)write the 1.21 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_21_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_121_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_21_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_121_lines();
    assert!(
        snap.len() > snapshot_120_lines().len(),
        "the 1.21 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.21 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_122_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api122/members-1.22.txt")
}

fn snapshot_122_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_122_path()).unwrap())
}

fn snapshot_123_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api123/members-1.23.txt")
}

fn snapshot_123_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_123_path()).unwrap())
}

fn snapshot_124_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api124/members-1.24.txt")
}

fn snapshot_124_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_124_path()).unwrap())
}

/// Freezes the 1.24 surface (the whole of api.slint at 1.24; 1.25 splits on it).
#[test]
#[ignore = "run by hand to (re)write the 1.24 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_24_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_124_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_24_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_124_lines();
    assert!(
        snap.len() >= snapshot_123_lines().len(),
        "the 1.24 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.24 members gone from api.slint: {gone:#?}"
    );
}

#[test]
fn golden_members_1_25_references_what_1_25_added() {
    // the names of its own version only: a struct a later version added must not be imported here
    let (structs, globals) = names_in(&snapshot_125_lines());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    // 1.29 sits between this version and the last two groups
    let _ = parts.pop().unwrap();
    // four groups before the last: what the 1.25 snapshot has and the 1.24 one has not
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in [
        "GuideMenu.share:",
        "GuideMenu.share-name:",
        "GuideMenu.all-tabs:",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.25 added {want}: {lines:#?}"
        );
    }
    check_or_bless(
        "_golden-api125/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers125"),
    );
}

fn snapshot_125_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api125/members-1.25.txt")
}

fn snapshot_125_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_125_path()).unwrap())
}

/// Freezes the 1.25 surface (the whole of api.slint at 1.25; 1.26 splits on it).
#[test]
#[ignore = "run by hand to (re)write the 1.25 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_25_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_125_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_25_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_125_lines();
    assert!(
        snap.len() >= snapshot_124_lines().len(),
        "the 1.25 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.25 members gone from api.slint: {gone:#?}"
    );
}

#[test]
fn golden_members_1_26_references_what_1_26_added() {
    // the names of its own version only: a struct a later version added must not be imported here
    let (structs, globals) = names_in(&snapshot_126_lines());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    // 1.29 sits between this version and the last two groups
    let _ = parts.pop().unwrap();
    // three groups before the last: what the 1.26 snapshot has and the 1.25 one has not
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in [
        "Calibration.step:",
        "Calibration.rim:",
        "Calibration.key(",
        "PadTest.highlight:",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.26 added {want}: {lines:#?}"
        );
    }
    assert!(
        globals.iter().any(|g| g == "Calibration"),
        "1.26 added the global Calibration: {globals:?}"
    );
    check_or_bless(
        "_golden-api126/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers126"),
    );
}

fn snapshot_126_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api126/members-1.26.txt")
}

fn snapshot_126_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_126_path()).unwrap())
}

/// Freezes the 1.26 surface (the whole of api.slint at 1.26; 1.27 splits on it).
#[test]
#[ignore = "run by hand to (re)write the 1.26 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_26_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_126_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_26_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_126_lines();
    assert!(
        snap.len() >= snapshot_125_lines().len(),
        "the 1.26 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.26 members gone from api.slint: {gone:#?}"
    );
}

#[test]
fn golden_members_1_27_references_what_1_27_added() {
    // the names of its own version only: a struct a later version added must not be imported here
    let (structs, globals) = names_in(&snapshot_127_lines());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    // 1.29 sits between this version and the last two groups
    let _ = parts.pop().unwrap();
    // two groups before the last: what the 1.27 snapshot has and the 1.26 one has not
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in [
        "GuideMenu.tab-list:",
        "GuideMenu.tab-kinds:",
        "GuideMenu.tab-empty:",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.27 added {want}: {lines:#?}"
        );
    }
    check_or_bless(
        "_golden-api127/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers127"),
    );
}

fn snapshot_127_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api127/members-1.27.txt")
}

fn snapshot_127_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_127_path()).unwrap())
}

/// Freezes the 1.27 surface (the whole of api.slint at 1.27; 1.28 and 1.30 split on it).
#[test]
#[ignore = "run by hand to (re)write the 1.27 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_27_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_127_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_27_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_127_lines();
    assert!(
        snap.len() >= snapshot_126_lines().len(),
        "the 1.27 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.27 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_128_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api128/members-1.28.txt")
}

/// Freezes the 1.28 surface (the whole of api.slint at 1.28; 1.30 splits on it).
fn snapshot_128_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_128_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.28 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_28_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_128_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_28_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_128_lines();
    assert!(
        snap.len() > snapshot_127_lines().len(),
        "the 1.28 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.28 members gone from api.slint: {gone:#?}"
    );
}

#[test]
fn golden_members_1_28_references_what_1_28_added() {
    // the names of its own version only: a struct a later version added must not be imported here
    let (structs, globals) = names_in(&snapshot_128_lines());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    // 1.29 sits between this version and the last two groups
    let _ = parts.pop().unwrap();
    // the group before the last: what the 1.28 snapshot has and the 1.27 one has not
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in [
        "Shaders.game-open:",
        "Shaders.game-tabs:",
        "Shaders.game-verdict:",
        "Shaders.game-actions:",
        "Shaders.game-chart-marks:",
        "Shaders.game-settings:",
        "Shaders.game-last-compile-text:",
        "ShaderSegment.share:",
        "ShaderMark.kind:",
        "Blanks.shader-segment:",
        "Blanks.shader-mark:",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.28 added {want}: {lines:#?}"
        );
    }
    assert!(
        structs.iter().any(|g| g == "ShaderSegment") && structs.iter().any(|g| g == "ShaderMark"),
        "1.28 added the structs ShaderSegment and ShaderMark: {structs:?}"
    );
    check_or_bless(
        "_golden-api128/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers128"),
    );
}

/// 1.29 (layout profiles in the guide): `GuideRow.profile` and `GuideRow.checked` (the profile a controller slot uses, and the
/// mark on a row of the profile pages) and `GuideMenu.tab-start` (the tab the guide opens on). It adds no struct or global.
#[test]
fn golden_members_1_29_references_what_1_29_added() {
    // the names of its own version only: a struct a later version added must not be imported here
    let (structs, globals) = names_in(&snapshot_129_lines());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    // the group before the last: what the 1.30 snapshot has and the 1.29 one has not
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in [
        "GuideRow.profile:",
        "GuideRow.checked:",
        "GuideMenu.tab-start:",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.29 added {want}: {lines:#?}"
        );
    }
    check_or_bless(
        "_golden-api129/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers129"),
    );
}

fn snapshot_129_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api129/members-1.29.txt")
}

/// Freezes the 1.29 surface: the 1.28 one and the members 1.29 adds (not the whole of today's api.slint, which holds the
/// members of 1.30 and later; 1.30 splits on it).
fn snapshot_129_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_129_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.29 snapshot: the 1.28 snapshot and the members 1.29 adds"]
fn write_the_1_29_snapshot() {
    // exactly the members 1.29 adds; keep this list and the header paragraph of api.slint in step
    const ADDED: [&str; 3] = [
        "GuideRow.profile:",
        "GuideRow.checked:",
        "GuideMenu.tab-start:",
    ];
    let (_, _, ms) = parse(&api_src());
    let mut lines = snapshot_128_lines();
    let now: Vec<String> = ms.iter().map(Member::line).collect();
    for want in ADDED {
        let found: Vec<&String> = now.iter().filter(|l| l.contains(want)).collect();
        assert_eq!(
            found.len(),
            1,
            "{want} must be one member of api.slint: {found:?}"
        );
        lines.insert(found[0].clone());
    }
    std::fs::write(
        snapshot_129_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_29_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_129_lines();
    assert!(
        snap.len() > snapshot_128_lines().len(),
        "the 1.29 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.29 members gone from api.slint: {gone:#?}"
    );
}

/// 1.30 (the download queue): the struct `DownloadItem` and the global `Downloads`. Its group is what the 1.30 snapshot has and
/// the 1.29 one has not.
#[test]
fn golden_members_1_30_references_what_1_30_added() {
    // the names of its own version only: a struct a later version added must not be imported here
    let (structs, globals) = names_in(&snapshot_130_lines());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in [
        "Downloads.items:",
        "Downloads.cursor:",
        "Downloads.simultaneous:",
        "Downloads.speed-limit:",
        "Downloads.act(",
        "Downloads.select(",
        "Downloads.refresh(",
        "DownloadItem.progress:",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.30 added {want}: {lines:#?}"
        );
    }
    assert!(
        globals.iter().any(|g| g == "Downloads"),
        "1.30 added the global Downloads: {globals:?}"
    );
    assert!(
        structs.iter().any(|g| g == "DownloadItem"),
        "1.30 added the struct DownloadItem: {structs:?}"
    );
    check_or_bless(
        "_golden-api130/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers130"),
    );
}

fn snapshot_130_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api130/members-1.30.txt")
}

/// Freezes the 1.30 surface (the whole of api.slint at 1.30; 1.31 splits on it).
fn snapshot_130_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_130_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.30 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_30_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_130_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_30_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_130_lines();
    assert!(
        snap.len() > snapshot_127_lines().len(),
        "the 1.30 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.30 members gone from api.slint: {gone:#?}"
    );
}

/// 1.31 (Nexus Mods): the structs `NexusMod`, `NexusFile` and `NexusFact` and the global `Nexus`.
#[test]
fn golden_members_1_31_references_what_1_31_added() {
    let (structs, globals, _) = parse(&api_src());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in [
        "Nexus.mods:",
        "Nexus.cursor:",
        "Nexus.page:",
        "Nexus.files:",
        "Nexus.file-cursor:",
        "Nexus.act(",
        "Nexus.select(",
        "Nexus.select-file(",
        "Nexus.search(",
        "Nexus.set-tab(",
        "Nexus.refresh(",
        "NexusMod.art:",
        "NexusFile.state:",
        "NexusFact.label:",
        "Blanks.nexus-mod:",
        "Blanks.nexus-file:",
        "Blanks.nexus-fact:",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.31 added {want}: {lines:#?}"
        );
    }
    assert!(
        globals.iter().any(|g| g == "Nexus"),
        "1.31 added the global Nexus: {globals:?}"
    );
    for want in ["NexusMod", "NexusFile", "NexusFact"] {
        assert!(
            structs.iter().any(|g| g == want),
            "1.31 added the struct {want}: {structs:?}"
        );
    }
    check_or_bless(
        "_golden-api131/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers131"),
    );
}

fn snapshot_131_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api131/members-1.31.txt")
}

/// Freezes the 1.31 surface (the whole of api.slint at 1.31; 1.32 splits on it).
fn snapshot_131_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_131_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.31 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_31_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_131_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_31_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_131_lines();
    assert!(
        snap.len() > snapshot_130_lines().len(),
        "the 1.31 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.31 members gone from api.slint: {gone:#?}"
    );
}

/// 1.32 (Nexus Mods, slice 3): `Nexus.endorse-text`.
#[test]
fn golden_members_1_32_references_what_1_32_added() {
    let (structs, globals, _) = parse(&api_src());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in ["Nexus.endorse-text:"] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.32 added {want}: {lines:#?}"
        );
    }
    check_or_bless(
        "_golden-api132/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers132"),
    );
}

fn snapshot_132_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api132/members-1.32.txt")
}

/// Freezes the 1.32 surface (the whole of api.slint at 1.32; 1.33 splits on it).
fn snapshot_132_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_132_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.32 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_32_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_132_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_32_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_132_lines();
    assert!(
        snap.len() > snapshot_131_lines().len(),
        "the 1.32 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.32 members gone from api.slint: {gone:#?}"
    );
}

/// 1.33 (Nexus Mods, slice 4): the Mods slot of `GamePage`.
#[test]
fn golden_members_1_33_references_what_1_33_added() {
    // the names of its own version only: a struct a later version added must not be imported here
    let (structs, globals) = names_in(&snapshot_133_lines());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in [
        "GamePage.mods-state:",
        "GamePage.mods-text:",
        "GamePage.mods-detail:",
        "GamePage.mods-id:",
        "GamePage.open-mods(",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.33 added {want}: {lines:#?}"
        );
    }
    check_or_bless(
        "_golden-api133/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers133"),
    );
}

fn snapshot_133_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api133/members-1.33.txt")
}

/// Freezes the 1.33 surface (the whole of api.slint at 1.33; 1.34 splits on it).
fn snapshot_133_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_133_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.33 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_33_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_133_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_33_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_133_lines();
    assert!(
        snap.len() > snapshot_132_lines().len(),
        "the 1.33 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.33 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_134_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api134/members-1.34.txt")
}

/// Freezes the 1.34 surface (the whole of api.slint at 1.34; 1.35 splits on it).
fn snapshot_134_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_134_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.34 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_34_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_134_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_34_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_134_lines();
    assert!(
        snap.len() > snapshot_133_lines().len(),
        "the 1.34 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.34 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_135_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api135/members-1.35.txt")
}

/// Freezes the 1.35 surface (the whole of api.slint at 1.35; 1.37 splits on it).
fn snapshot_135_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_135_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.35 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_35_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_135_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_35_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_135_lines();
    assert!(
        snap.len() > snapshot_134_lines().len(),
        "the 1.35 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.35 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_137_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api137/members-1.37.txt")
}

/// Freezes the 1.37 surface (the whole of api.slint at 1.37; 1.38 splits on it).
fn snapshot_137_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_137_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.37 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_37_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_137_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_37_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_137_lines();
    assert!(
        snap.len() > snapshot_135_lines().len(),
        "the 1.37 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.37 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_138_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api138/members-1.38.txt")
}

/// Freezes the 1.38 surface (the whole of api.slint at 1.38; 1.39 splits on it).
fn snapshot_138_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_138_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.38 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_38_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_138_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_38_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_138_lines();
    assert!(
        snap.len() > snapshot_137_lines().len(),
        "the 1.38 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.38 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_139_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api139/members-1.39.txt")
}

/// Freezes the 1.39 surface (the whole of api.slint at 1.39; 1.40 splits on it).
fn snapshot_139_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_139_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.39 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_39_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_139_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_39_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_139_lines();
    assert!(
        snap.len() > snapshot_138_lines().len(),
        "the 1.39 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.39 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_153_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api153/members-1.53.txt")
}

/// Freezes the 1.53 surface (the whole of api.slint at 1.53; 1.54 splits on it).
fn snapshot_153_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_153_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.53 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_53_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_153_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_53_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_153_lines();
    assert!(
        snap.len() > snapshot_152_lines().len(),
        "the 1.53 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.53 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_152_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api152/members-1.52.txt")
}

/// Freezes the 1.52 surface (the whole of api.slint at 1.52; 1.53 splits on it).
fn snapshot_152_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_152_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.52 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_52_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_152_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_52_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_152_lines();
    assert!(
        snap.len() > snapshot_151_lines().len(),
        "the 1.52 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.52 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_151_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api151/members-1.51.txt")
}

/// Freezes the 1.51 surface (the whole of api.slint at 1.51; 1.52 splits on it).
fn snapshot_151_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_151_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.51 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_51_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_151_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_51_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_151_lines();
    assert!(
        snap.len() > snapshot_149_lines().len(),
        "the 1.51 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.51 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_149_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api149/members-1.49.txt")
}

/// Freezes the 1.49 surface (the whole of api.slint at 1.49; the next minor with members splits on it). 1.50 added words only.
fn snapshot_149_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_149_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.49 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_49_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_149_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_49_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_149_lines();
    assert!(
        snap.len() > snapshot_146_lines().len(),
        "the 1.49 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.49 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_146_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api146/members-1.46.txt")
}

/// Freezes the 1.46 surface (the whole of api.slint at 1.46; the next minor with members splits on it). 1.47 and 1.48 added words
/// and no member, so they have no golden theme and no part of their own in [`split`].
fn snapshot_146_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_146_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.46 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_46_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_146_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_46_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_146_lines();
    assert!(
        snap.len() > snapshot_144_lines().len(),
        "the 1.46 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.46 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_144_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api144/members-1.44.txt")
}

/// Freezes the 1.44 surface (the whole of api.slint at 1.44; 1.46 splits on it). 1.45 added two words and no member, so it has
/// no golden theme and no part of its own in [`split`].
fn snapshot_144_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_144_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.44 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_44_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_144_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_44_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_144_lines();
    assert!(
        snap.len() > snapshot_143_lines().len(),
        "the 1.44 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.44 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_143_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api143/members-1.43.txt")
}

/// Freezes the 1.43 surface (the whole of api.slint at 1.43; 1.44 splits on it).
fn snapshot_143_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_143_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.43 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_43_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_143_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_43_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_143_lines();
    assert!(
        snap.len() > snapshot_142_lines().len(),
        "the 1.43 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.43 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_142_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api142/members-1.42.txt")
}

/// Freezes the 1.42 surface (the whole of api.slint at 1.42; 1.43 splits on it).
fn snapshot_142_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_142_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.42 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_42_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_142_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_42_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_142_lines();
    assert!(
        snap.len() > snapshot_141_lines().len(),
        "the 1.42 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.42 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_141_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api141/members-1.41.txt")
}

/// Freezes the 1.41 surface (the whole of api.slint at 1.41; 1.42 splits on it).
fn snapshot_141_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_141_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.41 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_41_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_141_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_41_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_141_lines();
    assert!(
        snap.len() > snapshot_140_lines().len(),
        "the 1.41 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.41 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_140_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api140/members-1.40.txt")
}

/// Freezes the 1.40 surface (the whole of api.slint at 1.40; 1.41 splits on it).
fn snapshot_140_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_140_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.40 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_40_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_140_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_40_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_140_lines();
    assert!(
        snap.len() > snapshot_139_lines().len(),
        "the 1.40 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.40 members gone from api.slint: {gone:#?}"
    );
}

/// 1.34 (guide slice 3, the Share tab): `CaptureItem` and `Captures` (the newest captures, a preview grown inside the guide),
/// and `GuideMenu.share-open`, `share-options` and `share-drop()` (the Save gameplay dropdown).
#[test]
fn golden_members_1_34_references_what_1_34_added() {
    // the names of its own version only: a struct a later version added must not be imported here
    let (structs, globals) = names_in(&snapshot_134_lines());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in [
        "CaptureItem.thumb:",
        "CaptureItem.length-text:",
        "Captures.items:",
        "Captures.cursor:",
        "Captures.preview-state:",
        "Captures.preview-image:",
        "Captures.preview-hints:",
        "Captures.menu:",
        "Captures.nudge(",
        "Captures.act(",
        "GuideMenu.share-open:",
        "GuideMenu.share-options:",
        "GuideMenu.share-drop(",
        "Blanks.capture-item:",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.34 added {want}: {lines:#?}"
        );
    }
    let all: Vec<&String> = structs.iter().chain(globals.iter()).collect();
    assert!(all.iter().any(|n| n.as_str() == "Captures"));
    assert!(all.iter().any(|n| n.as_str() == "CaptureItem"));
    check_or_bless(
        "_golden-api134/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers134"),
    );
}

/// 1.35 (the hot settings of the guide): `ActionItem.level` and `GuideMenu.nudge`. No struct and no global is new.
#[test]
fn golden_members_1_35_references_what_1_35_added() {
    let (structs, globals) = names_in(&snapshot_135_lines());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in ["ActionItem.level:", "GuideMenu.nudge("] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.35 added {want}: {lines:#?}"
        );
    }
    assert_eq!(lines.len(), 2, "1.35 added two members: {lines:#?}");
    check_or_bless(
        "_golden-api135/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers135"),
    );
}

/// 1.37 (the stick calibration, slice 2): `Calibration.written` and `written-text`. No struct and no global is new.
#[test]
fn golden_members_1_37_references_what_1_37_added() {
    let (structs, globals) = names_in(&snapshot_137_lines());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in ["Calibration.written:", "Calibration.written-text:"] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.37 added {want}: {lines:#?}"
        );
    }
    assert_eq!(lines.len(), 2, "1.37 added two members: {lines:#?}");
    check_or_bless(
        "_golden-api137/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers137"),
    );
}

/// 1.38 (the mods of a game as a list): `ModItem`, `ModList` and `Blanks.mod-item`.
#[test]
fn golden_members_1_38_references_what_1_38_added() {
    let (structs, globals) = names_in(&snapshot_138_lines());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in [
        "ModItem.order-text:",
        "ModList.items:",
        "ModList.moving:",
        "ModList.progress:",
        "ModList.refresh(",
        "ModList.select(",
        "ModList.act(",
        "Blanks.mod-item:",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.38 added {want}: {lines:#?}"
        );
    }
    let all: Vec<&String> = structs.iter().chain(globals.iter()).collect();
    assert!(all.iter().any(|n| n.as_str() == "ModList"));
    assert!(all.iter().any(|n| n.as_str() == "ModItem"));
    check_or_bless(
        "_golden-api138/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers138"),
    );
}

/// 1.39 (the small menu of a row of the guide): `GuideMenu.menu-id`, `menu-items` and `menu-close()`.
#[test]
fn golden_members_1_39_references_what_1_39_added() {
    let (structs, globals) = names_in(&snapshot_139_lines());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in [
        "GuideMenu.menu-id:",
        "GuideMenu.menu-items:",
        "GuideMenu.menu-close(",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.39 added {want}: {lines:#?}"
        );
    }
    assert_eq!(lines.len(), 3, "1.39 added three members: {lines:#?}");
    check_or_bless(
        "_golden-api139/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers139"),
    );
}

/// 1.40 (the Mods menu of a game): `ModsRow`, `ModsMenu`, `GamePage.mods-button` and `Blanks.mods-row`.
#[test]
fn golden_members_1_40_references_what_1_40_added() {
    let (structs, globals) = names_in(&snapshot_140_lines());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in [
        "ModsRow.switched:",
        "ModsMenu.tabbed:",
        "ModsMenu.sub-tabs:",
        "ModsMenu.items:",
        "ModsMenu.locked:",
        "ModsMenu.step-tab(",
        "ModsMenu.step-sub(",
        "ModsMenu.act(",
        "GamePage.mods-button:",
        "Blanks.mods-row:",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.40 added {want}: {lines:#?}"
        );
    }
    check_or_bless(
        "_golden-api140/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers140"),
    );
}

/// 1.41 (the profile in words): `Profile.fact-line` and `Profile.card`.
#[test]
fn golden_members_1_41_references_what_1_41_added() {
    let (structs, globals) = names_in(&snapshot_141_lines());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in ["Profile.fact-line:", "Profile.card:"] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.41 added {want}: {lines:#?}"
        );
    }
    assert_eq!(lines.len(), 2, "1.41 added two members: {lines:#?}");
    check_or_bless(
        "_golden-api141/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers141"),
    );
}

/// 1.42 (the Captures page of the console): the global `Gallery`.
#[test]
fn golden_members_1_42_references_what_1_42_added() {
    let (structs, globals) = names_in(&snapshot_142_lines());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in [
        "Gallery.items:",
        "Gallery.count-text:",
        "Gallery.kinds:",
        "Gallery.game-text:",
        "Gallery.preview-image:",
        "Gallery.menu:",
        "Gallery.nudge(",
        "Gallery.act(",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.42 added {want}: {lines:#?}"
        );
    }
    check_or_bless(
        "_golden-api142/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers142"),
    );
}

/// 1.43 (the batteries of the controllers): members of `Input`, `PadItem` and `GuideRow`.
#[test]
fn golden_members_1_43_references_what_1_43_added() {
    let (structs, globals) = names_in(&snapshot_143_lines());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in [
        "Input.pad-battery-bars:",
        "Input.pad-battery-text:",
        "Input.pad-charging:",
        "PadItem.battery-bars:",
        "PadItem.battery-text:",
        "PadItem.charging:",
        "GuideRow.battery:",
        "GuideRow.battery-bars:",
        "GuideRow.battery-text:",
        "GuideRow.charging:",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.43 added {want}: {lines:#?}"
        );
    }
    assert_eq!(lines.len(), 10, "1.43 added ten members: {lines:#?}");
    check_or_bless(
        "_golden-api143/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers143"),
    );
}

/// 1.44 (the pictures of the controllers): members of `Input`, `GuideRow`, `FormRow` and `Form`.
#[test]
fn golden_members_1_44_references_what_1_44_added() {
    let (structs, globals) = names_in(&snapshot_144_lines());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in [
        "Input.pad-model:",
        "GuideRow.model:",
        "GuideRow.link:",
        "FormRow.pad-model:",
        "FormRow.pad-lit:",
        "Form.pad-model:",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.44 added {want}: {lines:#?}"
        );
    }
    assert_eq!(lines.len(), 6, "1.44 added six members: {lines:#?}");
    check_or_bless(
        "_golden-api144/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers144"),
    );
}

/// 1.46 (trimming a clip): members of `Captures` and `Gallery`.
#[test]
fn golden_members_1_46_references_what_1_46_added() {
    // the names of its own version only: a struct a later version added must not be imported here
    let (structs, globals) = names_in(&snapshot_146_lines());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let _ = parts.pop().unwrap();
    let new = parts.pop().unwrap();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for global in ["Captures", "Gallery"] {
        for want in [
            "trim-state:",
            "trim-strip:",
            "trim-has-strip:",
            "trim-from:",
            "trim-to:",
            "trim-start-text:",
            "trim-title:",
            "trim-end-text:",
        ] {
            assert!(
                lines
                    .iter()
                    .any(|l| l.contains(&format!("{global}.{want}"))),
                "1.46 added {global}.{want}: {lines:#?}"
            );
        }
    }
    assert_eq!(lines.len(), 16, "1.46 added sixteen members: {lines:#?}");
    check_or_bless(
        "_golden-api146/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers146"),
    );
}

/// 1.49: a theme whose Home shows the game in front as its page does (`GamePage.look`, `play-label`), whose guide has cards
/// (`GuideMenu.cards` and the struct it lists), that keeps what came by itself (`Toasts.history` and the fields a notice has for it),
/// whose user arranges a channel (`Channel.arrange`), and whose panels say what can be done with them (`ChannelItem.actions`). What else 1.49 changed is what the host answers, not what is declared.
#[test]
fn golden_members_1_49_references_what_1_49_added() {
    let (structs, globals, _) = parse(&api_src());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let new = parts.remove(43);
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    let of = |p: &str| lines.iter().filter(|l| l.contains(p)).count();
    assert_eq!(of("callback GamePage.look(string) -> "), 1);
    assert_eq!(of("GuideMenu.cards:"), 1);
    assert_eq!(of("GuideCard."), 16, "{lines:#?}");
    assert_eq!(of("Blanks.guide-card:"), 1);
    assert_eq!(of("GamePage.play-label:"), 1);
    assert_eq!(of("ToastItem."), 8, "{lines:#?}");
    for m in [
        "history:",
        "unseen:",
        "quiet:",
        "seen(",
        "forget(",
        "set-quiet(",
    ] {
        assert_eq!(of(&format!("Toasts.{m}")), 1, "Toasts.{m}");
    }
    assert_eq!(of("TextEntry.type-grid:"), 1);
    assert_eq!(of("Gallery.latest:"), 1);
    assert_eq!(of("CaptureItem.key:"), 1);
    for g in ["Captures", "Gallery"] {
        assert_eq!(of(&format!("{g}.preview-at-start:")), 1, "{g}");
        assert_eq!(of(&format!("{g}.preview-at-end:")), 1, "{g}");
    }
    assert_eq!(of("Channel."), 2, "{lines:#?}");
    assert_eq!(of("ChannelItem.actions:"), 1);
    for m in ["place(", "leave-out(", "put-back("] {
        assert_eq!(of(&format!("Channels.{m}")), 1, "Channels.{m}");
    }
    assert_eq!(lines.len(), 47, "1.49 added nothing else: {lines:#?}");
    check_or_bless(
        "_golden-api149/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers149"),
    );
}

/// 1.51: the way from a running game to the app (`Lco.arriving`). Its time and its sound are keys of the manifest.
#[test]
fn golden_members_1_51_references_what_1_51_added() {
    let (structs, globals, _) = parse(&api_src());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let new = parts.remove(44);
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    assert_eq!(lines, ["prop Lco.arriving: string"], "1.51 added members");
    check_or_bless(
        "_golden-api151/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers151"),
    );
}

/// 1.52: the small square picture of the game of a recorded session (`FrameSession.tile`, `FrameGame.tile`). What else 1.52 added are
/// words: the rows of the group "toggle" in the guide, and the kind "square" of `Artwork` in every theme.
#[test]
fn golden_members_1_52_references_what_1_52_added() {
    let (structs, globals, _) = parse(&api_src());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let new = parts.remove(45);
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    assert_eq!(
        lines,
        [
            "field FrameSession.tile: image",
            "field FrameGame.tile: image"
        ],
        "1.52 added members"
    );
    check_or_bless(
        "_golden-api152/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers152"),
    );
}

/// 1.53: what the pages of NXE draw of a game: the panel of the game played last with its picture, logo and one line, the panel of the library
/// with three covers, the panel beside a list (`Library.side`), the card at the foot of the guide and the signs of its rows. What else 1.53
/// added are words of a theme.toml: the table `[pictures]`, `[overlay.pictures] foot` and `motion` of an option of a `[[param]]`.
#[test]
fn golden_members_1_53_references_what_1_53_added() {
    let (structs, globals, _) = parse(&api_src());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let new = parts.remove(46);
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    assert_eq!(
        lines,
        [
            "field ActionItem.sign: string",
            "field ChannelItem.logo: image",
            "field ChannelItem.has-logo: bool",
            "field ChannelItem.line: string",
            "field ChannelItem.covers: [image]",
            "field SideGame.key: string",
            "field SideGame.name: string",
            "field SideGame.kind: string",
            "field SideGame.picture: image",
            "field SideGame.logo: image",
            "field SideGame.has-logo: bool",
            "field SideGame.facts: [FormFact]",
            "field SideGame.about: string",
            "prop Library.side: SideGame",
            "prop GuideMenu.foot: GuideCard",
            "prop Blanks.side-game: SideGame",
        ],
        "1.53 added members"
    );
    check_or_bless(
        "_golden-api153/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers153"),
    );
}

/// 1.54: the page "saves", the backups of all games' saves at a glance (`Backups` and its five structs), and `Lco.entering`, the moment the
/// entrance of a theme goes. What else 1.54 added are words of a theme.toml: the table `[entrance]`, `enabled = false` at a channel or a slot.
#[test]
fn golden_members_1_54_references_what_1_54_added() {
    let (structs, globals, _) = parse(&api_src());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let new = parts.remove(47);
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    assert_eq!(
        lines,
        [
            "field BackupRow.kind: string",
            "field BackupRow.id: string",
            "field BackupRow.name: string",
            "field BackupRow.side-text: string",
            "field BackupRow.note: string",
            "field BackupRow.state: string",
            "field BackupRow.sign: string",
            "field BackupRow.art: image",
            "field BackupRow.has-art: bool",
            "field BackupRow.initial: string",
            "field BackupRow.tile-generated: bool",
            "field BackupRow.dim: bool",
            "field BackupFact.label: string",
            "field BackupFact.value: string",
            "field BackupFact.note: string",
            "field BackupFact.tone: string",
            "field BackupDay.share: float",
            "field BackupDay.count: int",
            "field BackupDay.label: string",
            "field BackupDay.top: string",
            "field BackupPart.share: float",
            "field BackupPart.label: string",
            "field BackupPart.value: string",
            "field BackupPart.rest: bool",
            "field BackupCopy.kind: string",
            "field BackupCopy.id: string",
            "field BackupCopy.when-text: string",
            "field BackupCopy.size-text: string",
            "field BackupCopy.change-text: string",
            "field BackupCopy.comment: string",
            "field BackupCopy.locked: bool",
            "field BackupCopy.newest: bool",
            "prop Lco.entering: bool",
            "prop Backups.available: bool",
            "prop Backups.state: string",
            "prop Backups.line: string",
            "prop Backups.tab: int",
            "prop Backups.tabs: [string]",
            "prop Backups.ring: float",
            "prop Backups.ring-text: string",
            "prop Backups.ring-note: string",
            "prop Backups.verdict: string",
            "prop Backups.verdict-tone: string",
            "prop Backups.verdict-lines: [string]",
            "prop Backups.facts: [BackupFact]",
            "prop Backups.days: [BackupDay]",
            "prop Backups.days-head: string",
            "prop Backups.days-side: string",
            "prop Backups.parts: [BackupPart]",
            "prop Backups.parts-head: string",
            "prop Backups.parts-side: string",
            "prop Backups.note: string",
            "prop Backups.rows: [BackupRow]",
            "prop Backups.cursor: int",
            "prop Backups.position-text: string",
            "prop Backups.empty-text: string",
            "prop Backups.progress: float",
            "prop Backups.progress-text: string",
            "prop Backups.has-detail: bool",
            "prop Backups.detail-name: string",
            "prop Backups.detail-art: image",
            "prop Backups.detail-has-art: bool",
            "prop Backups.detail-initial: string",
            "prop Backups.detail-tile-generated: bool",
            "prop Backups.detail-lines: [string]",
            "prop Backups.detail-verdict: string",
            "prop Backups.detail-tone: string",
            "prop Backups.detail-facts: [BackupFact]",
            "prop Backups.detail-copies: [BackupCopy]",
            "prop Backups.detail-text: string",
            "prop Backups.game-open: bool",
            "prop Backups.copies: [BackupCopy]",
            "prop Backups.copy-cursor: int",
            "prop Backups.copies-empty-text: string",
            "prop Backups.copy-facts: [BackupFact]",
            "prop Backups.shot: image",
            "prop Backups.has-shot: bool",
            "prop Backups.shot-text: string",
            "callback Backups.refresh() -> ",
            "callback Backups.set-tab(int) -> ",
            "callback Backups.select(int) -> ",
            "callback Backups.act(string) -> ",
            "prop Blanks.backup-row: BackupRow",
            "prop Blanks.backup-fact: BackupFact",
            "prop Blanks.backup-day: BackupDay",
            "prop Blanks.backup-part: BackupPart",
            "prop Blanks.backup-copy: BackupCopy",
        ],
        "1.54 added members"
    );
    check_or_bless(
        "_golden-api154/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers154"),
    );
}

fn snapshot_154_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api154/members-1.54.txt")
}

/// Freezes the 1.54 surface (the whole of api.slint at 1.54).
fn snapshot_154_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_154_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.54 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_54_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_154_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_54_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_154_lines();
    assert!(
        snap.len() > snapshot_153_lines().len(),
        "the 1.54 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.54 members that were removed, renamed or retyped in api.slint (an edit inside major version 1 is not allowed): {gone:#?}"
    );
}

fn snapshot_156_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api156/members-1.56.txt")
}

/// Freezes the 1.56 surface (the whole of api.slint at 1.56).
fn snapshot_156_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_156_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.56 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_56_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_156_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_56_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_156_lines();
    assert!(
        snap.len() > snapshot_154_lines().len(),
        "the 1.56 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.56 members that were removed, renamed or retyped in api.slint (an edit inside major version 1 is not allowed): {gone:#?}"
    );
}

/// 1.56: the upright cover of the game in front, for a theme that names a size for it. What else 1.56 added are words: `front` in the
/// table `[pictures]` of a theme.toml, the kind "cover" of `Artwork` in such a theme with square covers, and a `[[param]]` that begins with
/// what the theme kept under its key.
#[test]
fn golden_members_1_56_references_what_1_56_added() {
    let (structs, globals, _) = parse(&api_src());
    let mut parts: Vec<Vec<Member>> = split().into_iter().collect();
    let new = parts.remove(48);
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    assert_eq!(
        lines,
        [
            "prop Scenery.cover-key: string",
            "prop Scenery.cover: image",
            "prop Scenery.has-cover: bool",
        ],
        "1.56 added members"
    );
    check_or_bless(
        "_golden-api156/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers156"),
    );
}

fn snapshot_157_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api157/members-1.57.txt")
}

/// Freezes the 1.57 surface (the whole of api.slint at 1.57, and at 1.58).
fn snapshot_157_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_157_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.57 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_57_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_157_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_57_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_157_lines();
    assert!(
        snap.len() > snapshot_156_lines().len(),
        "the 1.57 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.57 members that were removed, renamed or retyped in api.slint (an edit inside major version 1 is not allowed): {gone:#?}"
    );
}

fn snapshot_159_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api159/members-1.59.txt")
}

/// Freezes the 1.59 surface (the whole of api.slint at 1.59).
fn snapshot_159_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_159_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.59 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_59_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_159_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_59_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_159_lines();
    assert!(
        snap.len() > snapshot_156_lines().len(),
        "the 1.59 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.59 members that were removed, renamed or retyped in api.slint (an edit inside major version 1 is not allowed): {gone:#?}"
    );
}

fn snapshot_160_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api160/members-1.60.txt")
}

/// Freezes the 1.60 surface (the whole of api.slint at 1.60).
fn snapshot_160_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_160_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.60 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_60_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_160_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_60_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_160_lines();
    assert!(
        snap.len() > snapshot_159_lines().len(),
        "the 1.60 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.60 members that were removed, renamed or retyped in api.slint (an edit inside major version 1 is not allowed): {gone:#?}"
    );
}

fn snapshot_161_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api161/members-1.61.txt")
}

/// Freezes the 1.61 surface (the whole of api.slint at 1.61).
fn snapshot_161_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_161_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.61 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_61_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_161_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_61_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_161_lines();
    assert!(
        snap.len() > snapshot_160_lines().len(),
        "the 1.61 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.61 members that were removed, renamed or retyped in api.slint (an edit inside major version 1 is not allowed): {gone:#?}"
    );
}

fn snapshot_162_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api162/members-1.62.txt")
}

/// Freezes the 1.62 surface (the whole of api.slint at 1.62).
fn snapshot_162_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_162_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.62 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_62_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_162_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_62_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_162_lines();
    assert!(
        snap.len() > snapshot_161_lines().len(),
        "the 1.62 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.62 members that were removed, renamed or retyped in api.slint (an edit inside major version 1 is not allowed): {gone:#?}"
    );
}

fn snapshot_163_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api163/members-1.63.txt")
}

/// Freezes the 1.63 surface (the whole of api.slint at 1.63).
fn snapshot_163_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_163_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.63 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_63_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_163_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_63_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_163_lines();
    assert!(
        snap.len() > snapshot_162_lines().len(),
        "the 1.63 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.63 members that were removed, renamed or retyped in api.slint (an edit inside major version 1 is not allowed): {gone:#?}"
    );
}

/// The members of the current api.slint that `before` has not and `with` has (`None`: that no snapshot has yet, the version being built).
fn added(before: &BTreeSet<String>, with: Option<&BTreeSet<String>>) -> Vec<Member> {
    let (_, _, all) = parse(&api_src());
    let new = |m: &Member| {
        let l = m.line();
        !before.contains(&l) && with.is_none_or(|w| w.contains(&l))
    };
    all.into_iter().filter(new).collect()
}

/// 1.57: the network in words and bars (`System.net-kind` and `net-level`). What else 1.57 added are words of a theme.toml and of the
/// settings: see `vocab::API_MINOR`.
#[test]
fn golden_members_1_57_references_what_1_57_added() {
    let (structs, globals, _) = parse(&api_src());
    let new = added(&snapshot_156_lines(), Some(&snapshot_157_lines()));
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    assert_eq!(
        lines,
        ["prop System.net-kind: string", "prop System.net-level: int"],
        "1.57 added members"
    );
    check_or_bless(
        "_golden-api157/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers157"),
    );
}

/// 1.59: a question with several equal answers and a box to tick (Steam's "which way to start this game"). 1.58 added only a word
/// (`Backups.act("delete")`).
#[test]
fn golden_members_1_59_references_what_1_59_added() {
    let (structs, globals, _) = parse(&api_src());
    let new = added(&snapshot_157_lines(), Some(&snapshot_159_lines()));
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    assert_eq!(
        lines,
        [
            "field DialogSpec.choices: [Choice]",
            "field DialogSpec.choices-short: bool",
            "field DialogSpec.tick-text: string",
            "field DialogSpec.tick-note: string",
            "field DialogSpec.ticked: bool",
            "callback Dialog.tick(bool) -> ",
        ],
        "1.59 added members"
    );
    check_or_bless(
        "_golden-api159/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers159"),
    );
}

/// 1.60: Steam's friends, their chats and who asks to be one (`Friends` with `Friend` and `ChatLine`).
#[test]
fn golden_members_1_60_references_what_1_60_added() {
    let (structs, globals, _) = parse(&api_src());
    let new = added(&snapshot_159_lines(), Some(&snapshot_160_lines()));
    let lines: BTreeSet<String> = new.iter().map(Member::line).collect();
    let want = [
        "field Friend.id: string",
        "field Friend.name: string",
        "field Friend.state: string",
        "field Friend.line: string",
        "field Friend.detail: string",
        "field Friend.picture: image",
        "field Friend.has-picture: bool",
        "field Friend.initial: string",
        "field Friend.figure-id: string",
        "field Friend.unread: int",
        "field Friend.typing: bool",
        "field Friend.joins: bool",
        "field Friend.invites: bool",
        "field Friend.favourite: bool",
        "field Friend.when-text: string",
        "field Friend.section: string",
        "field Friend.heading: string",
        "field ChatLine.id: string",
        "field ChatLine.mine: bool",
        "field ChatLine.text: string",
        "field ChatLine.clock: string",
        "field ChatLine.when-text: string",
        "field ChatLine.first: bool",
        "field ChatLine.state: string",
        "prop Blanks.friend: Friend",
        "prop Blanks.chat-line: ChatLine",
        "prop Friends.available: bool",
        "prop Friends.place: string",
        "prop Friends.state: string",
        "prop Friends.state-text: string",
        "prop Friends.state-action: string",
        "prop Friends.me: Friend",
        "prop Friends.online: int",
        "prop Friends.online-text: string",
        "prop Friends.unread: int",
        "prop Friends.requests: int",
        "prop Friends.tabs: [string]",
        "prop Friends.tab-notes: [string]",
        "prop Friends.tab-kinds: [string]",
        "prop Friends.tab: int",
        "prop Friends.items: [Friend]",
        "prop Friends.cursor: int",
        "prop Friends.columns: int",
        "prop Friends.position-text: string",
        "prop Friends.empty-text: string",
        "prop Friends.chat-open: bool",
        "prop Friends.chat: Friend",
        "prop Friends.lines: [ChatLine]",
        "prop Friends.chat-state: string",
        "prop Friends.chat-empty: string",
        "prop Friends.chat-more: bool",
        "prop Friends.chat-note: string",
        "prop Friends.chat-scroll: int",
        "prop Friends.draft: string",
        "prop Friends.write-text: string",
        "prop Friends.hints: [Hint]",
        "callback Friends.key(string) -> ",
        "callback Friends.select(int) -> ",
        "callback Friends.set-tab(int) -> ",
        "callback Friends.act(string) -> ",
        "callback Friends.chat-room(int) -> ",
    ];
    assert_eq!(
        lines,
        want.into_iter().map(String::from).collect(),
        "1.60 added members"
    );
    check_or_bless(
        "_golden-api160/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers160"),
    );
}

/// 1.61: attract mode in two layers, and what OLED mode leaves on the screen.
#[test]
fn golden_members_1_61_references_what_1_61_added() {
    let (structs, globals, _) = parse(&api_src());
    let new = added(&snapshot_160_lines(), Some(&snapshot_161_lines()));
    let lines: BTreeSet<String> = new.iter().map(Member::line).collect();
    let want = [
        "field AttractLayer.key: string",
        "field AttractLayer.film: bool",
        "field AttractLayer.media: MediaSet",
        "prop Blanks.attract-layer: AttractLayer",
        "prop Attract.lower: AttractLayer",
        "prop Attract.upper: AttractLayer",
        "prop Attract.lower-frame: image",
        "prop Attract.upper-frame: image",
        "prop Attract.upper-shown: bool",
        "prop Attract.blend-ms: int",
        "prop Attract.covered: bool",
        "prop Attract.name-shown: bool",
        "prop Attract.name-ms: int",
        "prop Attract.clock-shown: bool",
        "prop Attract.shade-shown: bool",
        "prop Attract.keys-shown: bool",
        "prop Attract.swapped: bool",
        "prop Attract.light: float",
        "prop Attract.drift-x: float",
        "prop Attract.drift-y: float",
        "prop Attract.drift-ms: int",
    ];
    assert_eq!(
        lines,
        want.into_iter().map(String::from).collect(),
        "1.61 added members"
    );
    check_or_bless(
        "_golden-api161/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers161"),
    );
}

/// 1.62: the official extensions.
#[test]
fn golden_members_1_62_references_what_1_62_added() {
    let (structs, globals, _) = parse(&api_src());
    let new = added(&snapshot_161_lines(), Some(&snapshot_162_lines()));
    let lines: BTreeSet<String> = new.iter().map(Member::line).collect();
    let want = [
        "field ExtensionInfo.official: bool",
        "field ExtensionInfo.action: string",
        "field ExtensionInfo.action-text: string",
        "callback Extensions.activate(string) -> ",
        "prop Extensions.tabs: [string]",
        "prop Extensions.tab: int",
        "prop Extensions.shown: [ExtensionInfo]",
        "callback Extensions.set-tab(int) -> ",
    ];
    assert_eq!(
        lines,
        want.into_iter().map(String::from).collect(),
        "1.62 added members"
    );
    check_or_bless(
        "_golden-api162/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers162"),
    );
}

/// 1.63: the card with which the user asks a friend into their game.
#[test]
fn golden_members_1_63_references_what_1_63_added() {
    let (structs, globals, _) = parse(&api_src());
    let new = added(&snapshot_162_lines(), Some(&snapshot_163_lines()));
    let lines: BTreeSet<String> = new.iter().map(Member::line).collect();
    let want = [
        "field Friend.asked: string",
        "prop Friends.asking: bool",
        "prop Friends.ask-title: string",
        "prop Friends.ask-text: string",
        "prop Friends.ask-rows: [Choice]",
        "prop Friends.ask-cursor: int",
    ];
    assert_eq!(
        lines,
        want.into_iter().map(String::from).collect(),
        "1.63 added members"
    );
    check_or_bless(
        "_golden-api163/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers163"),
    );
}

/// 1.64: the page "updates": one update for Foyer and all its parts.
#[test]
fn golden_members_1_64_references_what_1_64_added() {
    let (structs, globals, _) = parse(&api_src());
    let new = added(&snapshot_163_lines(), None);
    let lines: BTreeSet<String> = new.iter().map(Member::line).collect();
    let want = [
        "field UpdateRow.id: string",
        "field UpdateRow.kind: string",
        "field UpdateRow.text: string",
        "field UpdateRow.help: string",
        "field UpdateRow.flag: bool",
        "field UpdateRow.enabled: bool",
        "field UpdateNews.kind: string",
        "field UpdateNews.lead: string",
        "field UpdateNews.text: string",
        "prop Blanks.update-row: UpdateRow",
        "prop Blanks.update-news: UpdateNews",
        "prop Updates.state: string",
        "prop Updates.title: string",
        "prop Updates.lines: [string]",
        "prop Updates.tone: string",
        "prop Updates.progress: float",
        "prop Updates.rows: [UpdateRow]",
        "prop Updates.buttons: int",
        "prop Updates.cursor: int",
        "prop Updates.news-title: string",
        "prop Updates.news-side: string",
        "prop Updates.news: [UpdateNews]",
        "prop Updates.news-empty: string",
        "prop Updates.reading: bool",
        "callback Updates.key(string) -> ",
        "callback Updates.select(int) -> ",
        "callback Updates.press(int) -> ",
    ];
    assert_eq!(
        lines,
        want.into_iter().map(String::from).collect(),
        "1.64 added members"
    );
    check_or_bless(
        "_golden-api164/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers164"),
    );
}

/// Freezes the 1.23 surface (the whole of api.slint at 1.23; 1.24 splits on it).
#[test]
#[ignore = "run by hand to (re)write the 1.23 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_23_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_123_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_23_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_123_lines();
    assert!(
        snap.len() > snapshot_122_lines().len(),
        "the 1.23 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.23 members gone from api.slint: {gone:#?}"
    );
}

/// 1.24 adds words only (the react vocabulary of `Avatar`, the faces sleepy and dizzy): no member, so the
/// generated part of its golden theme is empty and the file only has to load.
#[test]
fn the_1_24_golden_has_no_new_members() {
    let [
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    assert!(lines.is_empty(), "1.24 adds no member: {lines:#?}");
    // the names of its own version only: a struct a later version added must not be imported here
    let (structs, globals) = names_in(&snapshot_124_lines());
    check_or_bless(
        "_golden-api124/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers124"),
    );
}

/// Freezes the 1.22 surface (the whole of api.slint at 1.22; 1.23 splits on it).
#[test]
#[ignore = "run by hand to (re)write the 1.22 snapshot from the current api.slint (LCO_SNAPSHOT_FROM to take another file)"]
fn write_the_1_22_snapshot() {
    let text = match std::env::var("LCO_SNAPSHOT_FROM") {
        Ok(from) => std::fs::read_to_string(from).unwrap(),
        Err(_) => api_src(),
    };
    let (structs, globals, ms) = parse(&text);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_122_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_22_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_122_lines();
    assert!(
        snap.len() > snapshot_121_lines().len(),
        "the 1.22 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.22 members gone from api.slint: {gone:#?}"
    );
}

#[test]
fn golden_members_1_22_references_what_1_22_added() {
    // only the names 1.22 had: what 1.23 added later (the Shaders structs) is not a 1.22 name
    let (structs, globals) = names_in(&snapshot_122_lines());
    let [
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in [
        "Rules.match-text:",
        "Rules.title-text:",
        "Rules.sort-text:",
        "Rules.limit-text:",
        "RuleNode.mode-text:",
        "RuleNode.next-mode:",
        "RuleNode.line:",
        "ManagedItem.side-text:",
        "Collection.side-text:",
        "GamePage.fresh-text:",
        "NewsItem.byline:",
        "NewsItem.second:",
        "NewsItem.flag-text:",
        "Library.sort-dir-text:",
        "Library.sort-index:",
        "Library.group-index:",
        "Facet.chosen-text:",
        "Facet.from-text:",
        "Facet.to-text:",
        "Facet.min-down:",
        "Facet.min-up:",
        "Facet.max-down:",
        "Facet.max-up:",
        "FacetValue.shown-label:",
        "FacetValue.count-text:",
        "Preset.count-text:",
        "Presets.overwrite-text:",
        "ExtensionInfo.title-text:",
        "Music.byline:",
        "FormRow.head-text:",
        "Pair.line:",
        "Profile.first-fact-line:",
        "Diagnostic.line-text:",
        "Game.side-lines:",
        "GameDetail.side-lines:",
        "ArtItem.byline:",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.22 added {want}: {lines:#?}"
        );
    }
    check_or_bless(
        "_golden-api122/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers122"),
    );
}

#[test]
fn golden_members_1_23_references_what_1_23_added() {
    // the names of its own version only: a struct a later version added must not be imported here
    let (structs, globals) = names_in(&snapshot_123_lines());
    let [
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    for want in [
        "Avatar.notice(",
        "Avatar.gaze(",
        "Shaders.available:",
        "Shaders.refresh(",
        "ShaderRow.kind:",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(want)),
            "1.23 added {want}: {lines:#?}"
        );
    }
    check_or_bless(
        "_golden-api123/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers123"),
    );
}

#[test]
fn the_1_14_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_114_lines();
    assert!(
        snap.len() > 1000,
        "the 1.14 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.14 members gone from api.slint: {gone:#?}"
    );
}

#[test]
fn the_1_13_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_113_lines();
    assert!(
        snap.len() > 1000,
        "the 1.13 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.13 members gone from api.slint: {gone:#?}"
    );
}

#[test]
fn the_1_12_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_112_lines();
    assert!(
        snap.len() > 1000,
        "the 1.12 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.12 members gone from api.slint: {gone:#?}"
    );
}

#[test]
fn the_1_11_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_111_lines();
    assert!(
        snap.len() > 1000,
        "the 1.11 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.11 members gone from api.slint: {gone:#?}"
    );
}

#[test]
fn the_1_10_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_110_lines();
    assert!(
        snap.len() > 1000,
        "the 1.10 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.10 members gone from api.slint: {gone:#?}"
    );
}

#[test]
fn the_1_9_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_19_lines();
    assert!(
        snap.len() > 1000,
        "the 1.9 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.9 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_18_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api18/members-1.8.txt")
}

fn snapshot_18_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_18_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.8 snapshot from the 1.8 api.slint"]
fn write_the_1_8_snapshot() {
    let from = std::env::var("LCO_SNAPSHOT_FROM").expect("LCO_SNAPSHOT_FROM");
    let (structs, globals, ms) = parse(&std::fs::read_to_string(from).unwrap());
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_18_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_8_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_18_lines();
    assert!(
        snap.len() > 1000,
        "the 1.8 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.8 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_17_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api17/members-1.7.txt")
}

fn snapshot_17_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_17_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.7 snapshot from the 1.7 api.slint"]
fn write_the_1_7_snapshot() {
    let from = std::env::var("LCO_SNAPSHOT_FROM").expect("LCO_SNAPSHOT_FROM");
    let (structs, globals, ms) = parse(&std::fs::read_to_string(from).unwrap());
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_17_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_7_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_17_lines();
    assert!(
        snap.len() > 950,
        "the 1.7 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.7 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_16_path() -> std::path::PathBuf {
    themes_dir().join("_golden-api16/members-1.6.txt")
}

fn snapshot_16_lines() -> BTreeSet<String> {
    lco_themes::members::read_list(&std::fs::read_to_string(snapshot_16_path()).unwrap())
}

#[test]
#[ignore = "run by hand to (re)write the 1.6 snapshot (git show 8f50f2d:themes/lco/api.slint)"]
fn write_the_1_6_snapshot() {
    let from = std::env::var("LCO_SNAPSHOT_FROM").expect("LCO_SNAPSHOT_FROM");
    let (structs, globals, ms) = parse(&std::fs::read_to_string(from).unwrap());
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    std::fs::write(
        snapshot_16_path(),
        lines.into_iter().collect::<Vec<_>>().join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn the_1_6_surface_is_still_in_api_slint() {
    let (structs, globals, now) = parse(&api_src());
    let mut now: BTreeSet<String> = now.iter().map(Member::line).collect();
    now.extend(structs.iter().map(|s| format!("struct {s}")));
    now.extend(globals.iter().map(|g| format!("global {g}")));
    let snap = snapshot_16_lines();
    assert!(
        snap.len() > 900,
        "the 1.6 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.6 members gone from api.slint: {gone:#?}"
    );
}

fn snapshot_14_lines() -> BTreeSet<String> {
    let p = themes_dir().join("_golden-api14/members-1.4.txt");
    lco_themes::members::read_list(&std::fs::read_to_string(p).unwrap())
}

#[test]
fn the_1_4_surface_is_still_in_api_slint() {
    let now = lco_themes::members::surface(&api_src());
    let snap = snapshot_14_lines();
    assert!(
        snap.len() > 800,
        "the 1.4 snapshot is short: {}",
        snap.len()
    );
    let gone: Vec<&String> = snap.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "1.4 members gone from api.slint: {gone:#?}"
    );
}

#[test]
fn golden_members_1_4_references_what_1_4_added() {
    let (structs, globals) = names_in(&snapshot_14_lines());
    let [
        _,
        _,
        _,
        _,
        new,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
    ] = split();
    // phase 6a: `Motion.idle` and `Params.aspect`
    let lines: Vec<String> = new.iter().map(Member::line).collect();
    assert_eq!(
        lines,
        vec![
            "prop Motion.idle: bool".to_string(),
            "prop Params.aspect: float".to_string(),
        ],
        "1.4 added members"
    );
    check_or_bless(
        "_golden-api14/theme.slint",
        generate(&structs, &globals, &new, "GoldenMembers14"),
    );
}

#[test]
fn both_golden_themes_compile_and_run_against_the_current_api() {
    for t in [
        "_golden-api1",
        "_golden-api11",
        "_golden-api12",
        "_golden-api13",
        "_golden-api14",
        "_golden-api16",
        "_golden-api17",
        "_golden-api18",
        "_golden-api19",
        "_golden-api110",
        "_golden-api111",
        "_golden-api112",
        "_golden-api113",
        "_golden-api114",
        "_golden-api115",
        "_golden-api118",
        "_golden-api119",
        "_golden-api120",
        "_golden-api121",
        "_golden-api122",
        "_golden-api123",
        "_golden-api124",
        "_golden-api125",
        "_golden-api126",
        "_golden-api127",
        "_golden-api128",
        "_golden-api129",
        "_golden-api130",
        "_golden-api131",
        "_golden-api132",
        "_golden-api133",
        "_golden-api134",
        "_golden-api135",
        "_golden-api137",
        "_golden-api138",
        "_golden-api139",
        "_golden-api140",
        "_golden-api141",
        "_golden-api142",
        "_golden-api143",
        "_golden-api144",
        "_golden-api146",
        "_golden-api149",
        "_golden-api151",
        "_golden-api152",
        "_golden-api153",
        "_golden-api154",
        "_golden-api156",
        "_golden-api157",
        "_golden-api159",
        "_golden-api160",
        "_golden-api161",
        "_golden-api162",
        "_golden-api163",
        "_golden-api164",
    ] {
        let (inst, _) =
            super::contract_tests::instantiate(&themes_dir().join(t).join("theme.slint"));
        let inst = super::testing::Shown::new(inst).unwrap();
        inst.invoke("lco-focus", &[]).unwrap();
    }
}
