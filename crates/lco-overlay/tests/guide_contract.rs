//! The contract between the overlay host and a theme's GuideView (API v4, `nxe/<theme>/guide/guide-view.slint`).
//!
//! The overlay draws the theme's GuideView through a generated wrapper (`OverlayGuide`, in `style.rs`) and calls
//! the wrapper by name. A GuideView that lacks a member the wrapper uses does not compile, and the overlay then
//! falls back to the v3 style with a WARN ("overlay: no guide view (..); drawing the v3 style"): the player sees a
//! plainer guide and nothing says why. This test fails first.
//!
//! * the real theme loads (`Preview::new` is Ok);
//! * every member of the list below is found in the real GuideView (and `PageRow`, the API's `GuideRow`, has all its fields);
//! * for every member the wrapper uses, a copy of the theme with that member renamed does NOT load (negative
//!   control), and an unchanged copy does (positive control, so the copy itself is not what fails).
//!
//! Slint's platform is one per thread: every load runs in a thread of its own.

use lco_core::guide::{GuideContext, GuideSnapshot, SnapRow};
use lco_overlay::preview::{Preview, PreviewData};
use std::path::{Path, PathBuf};

mod common;

/// One member of the contract: how it is declared in the GuideView, its name, and whether the wrapper (so the
/// overlay) uses it. The others are used by the console's own screen only (`GuideView` is shared).
struct Member {
    decl: &'static str,
    name: &'static str,
    overlay: bool,
}

const fn m(decl: &'static str, name: &'static str, overlay: bool) -> Member {
    Member {
        decl,
        name,
        overlay,
    }
}

const FN: &str = "public function ";
const PURE: &str = "public pure function ";

/// The members, by what the host does with them. Tabs: 0 favourites, 1 games, 2 the player's, 3 system
/// (`open-on(3, 0)` is the system tab: Settings, then the power rows).
const CONTRACT: &[Member] = &[
    // functions the host calls
    m(FN, "enter", true),
    m(FN, "open-on", true),
    m(PURE, "id-at", true),
    m(FN, "key-up", true),
    m(FN, "key-down", true),
    m(FN, "key-left", true),
    m(FN, "key-right", true),
    m(FN, "key-activate", true),
    m(FN, "key-secondary", true),
    m(FN, "key-tertiary", true),
    m(FN, "key-shoulder", true),
    m(FN, "key-back", true),
    m(FN, "key-options", true),
    // read back by the host
    m("out property <int> ", "tab", true),
    m("out property <int> ", "cur-row", true),
    m("out property <string> ", "cur-id", true),
    // the page of the panel (controllers, layout): rows in, activation out
    m("in property <string> ", "sub", true),
    m("in property <[PageRow]> ", "page-items", true),
    m("in property <int> ", "page-current", true),
    m("in property <int> ", "page-cell", true),
    m("in property <int> ", "page-pressed", true),
    m("in property <string> ", "page-family", true),
    m("in property <string> ", "page-heading", true),
    m("in property <string> ", "page-note", true),
    // the names of upright tabs, turned by the host
    m("out property <[string]> ", "names", true),
    m("in property <[image]> ", "word-images", true),
    m("in property <[image]> ", "side-words", true),
    m("callback ", "page-activate", true),
    m("callback ", "page-activate-cell", true),
    m("callback ", "page-pointed", true),
    m("in property <bool> ", "repeating", true),
    // 1.49: B is the view's own just now, Select, and the triggers
    m("out property <bool> ", "own-back", true),
    m(FN, "key-view", true),
    m(FN, "key-trigger", true),
    // the console's screen (shared view)
    m(PURE, "row-id", false),
    m("out property <string> ", "zone-name", false),
    m("out property <bool> ", "there", false),
    m("in property <bool> ", "on-top", false),
];

/// The fields of `PageRow` the host builds by name (all three levels of `Style::set_items` end in these).
const PAGE_ROW: [&str; 14] = [
    "id", "label", "detail", "enabled", "off", "pad", "wireless", "slot", "up", "down", "ident",
    "family", "profile", "checked",
];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn real_theme() -> PathBuf {
    repo().join("nxe/nxe")
}

fn data() -> PreviewData {
    let row = |i: &str, l: &str| SnapRow {
        id: i.into(),
        label: l.into(),
        enabled: true,
        hint: String::new(),
    };
    PreviewData {
        game: Some(("Halo Infinite".to_string(), true)),
        snapshot: Some(GuideSnapshot {
            version: lco_core::guide::FORMAT_VERSION,
            profile_name: "Sam".into(),
            user_rows: vec![row("nav.library", "Game library")],
            settings_rows: vec![row("nav.settings", "Settings")],
            favourites: vec![],
            recent: vec![],
            running: None,
            context: GuideContext::InGame,
            portrait: None,
            running_thumbnail: None,
            running_wide: None,
            power_rows: None,
            motion: Default::default(),
            page: String::new(),
            share: None,
        }),
        pads: 1,
        family: "xbox".into(),
    }
}

/// Load the theme whose overlay style is `style` in a thread of its own; `Ok` or the reason it did not load.
fn load(style: PathBuf) -> Result<(), String> {
    std::thread::spawn(move || Preview::new(&style, 1280, 720, data()).map(|_| ()))
        .join()
        .unwrap_or_else(|_| Err("the loading thread panicked".to_string()))
}

/// A copy of the theme at `at` (symlinks to the real files, the layout `ThemeCfg::find` wants: the theme folder
/// with `../lib/lco` beside it), its `guide/guide-view.slint` replaced by `view`. Returns the style path.
fn copy_with(at: &Path, view: &str) -> PathBuf {
    let _ = std::fs::remove_dir_all(at);
    let theme = at.join("nxe");
    std::fs::create_dir_all(&theme).unwrap();
    std::os::unix::fs::symlink(
        repo().join("nxe/lib").canonicalize().unwrap(),
        at.join("lib"),
    )
    .unwrap();
    let real = real_theme();
    for e in std::fs::read_dir(&real).unwrap() {
        let e = e.unwrap();
        if e.file_name() != "guide" {
            std::os::unix::fs::symlink(e.path().canonicalize().unwrap(), theme.join(e.file_name()))
                .unwrap();
        }
    }
    let guide = theme.join("guide");
    std::fs::create_dir_all(&guide).unwrap();
    // the guide's other files (its pages, the web browser's bar) as they are
    for e in std::fs::read_dir(real.join("guide")).unwrap() {
        let e = e.unwrap();
        if e.file_name() != "guide-view.slint" {
            std::os::unix::fs::symlink(e.path().canonicalize().unwrap(), guide.join(e.file_name()))
                .unwrap();
        }
    }
    std::fs::write(guide.join("guide-view.slint"), view).unwrap();
    // the style file is only asked for its place: the theme folder is the nearest one above with a theme.toml
    theme.join("overlay/overlay.slint")
}

/// Where `member` is declared in `view`: the byte offset of its name.
fn find(view: &str, m: &Member) -> Option<usize> {
    let decl = format!("{}{}", m.decl, m.name);
    let mut from = 0;
    while let Some(i) = view[from..].find(&decl) {
        let at = from + i;
        let end = at + decl.len();
        // the whole name: followed by `(`, `:`, `;` or a space, never by more of a name
        if matches!(view.as_bytes().get(end), Some(b'(' | b':' | b';' | b' ')) {
            return Some(at + m.decl.len());
        }
        from = end;
    }
    None
}

#[test]
fn the_guide_view_has_every_member_the_overlay_host_calls() {
    let real = real_theme();
    let view = std::fs::read_to_string(real.join("guide/guide-view.slint")).unwrap();

    // 1. the real theme loads
    let style = real.join("overlay/overlay.slint");
    if let Err(e) = load(style) {
        panic!("the overlay cannot load the NXE guide view: {e}");
    }

    // 2. the members are all there (the console's screen too)
    let missing: Vec<&str> = CONTRACT
        .iter()
        .filter(|m| find(&view, m).is_none())
        .map(|m| m.name)
        .collect();
    assert!(
        missing.is_empty(),
        "guide-view.slint does not declare {missing:?} the way the contract says (update CONTRACT if it was renamed on purpose)"
    );
    // since theme API 1.14 `PageRow` is the API's `GuideRow`, under NXE's old name
    let pages = std::fs::read_to_string(real.join("guide/pages.slint")).unwrap();
    assert!(
        pages.contains("GuideRow as PageRow"),
        "pages.slint no longer takes PageRow from the theme API's GuideRow"
    );
    let api = std::fs::read_to_string(repo().join("themes/lco/api.slint")).unwrap();
    let body = api
        .split("export struct GuideRow {")
        .nth(1)
        .and_then(|s| s.split('}').next())
        .expect("GuideRow is not in themes/lco/api.slint");
    for f in PAGE_ROW {
        assert!(
            body.contains(&format!("{f}:")),
            "GuideRow has no field `{f}` (the host builds rows by name)"
        );
    }

    // 3. a copy of the theme loads, and one with a member renamed does not
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("guide_contract");
    let jobs: Vec<(String, PathBuf)> =
        std::iter::once(("(unchanged copy)".to_string(), view.clone()))
            .chain(CONTRACT.iter().filter(|m| m.overlay).map(|m| {
                let at = find(&view, m).unwrap();
                let mut v = view.clone();
                v.insert_str(at, "zz-");
                (m.name.to_string(), v)
            }))
            .enumerate()
            .map(|(i, (name, v))| (name, copy_with(&tmp.join(format!("c{i}")), &v)))
            .collect();
    // the loads are alike and apart: all at once
    let results: Vec<(String, Result<(), String>)> = std::thread::scope(|s| {
        let hs: Vec<_> = jobs
            .into_iter()
            .map(|(name, style)| s.spawn(move || (name, load(style))))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut bad = Vec::new();
    for (name, r) in &results {
        eprintln!(
            "{name}: {}",
            r.as_ref()
                .err()
                .map_or("loads".into(), |e| e.chars().take(110).collect::<String>())
        );
        match (name.as_str(), r) {
            ("(unchanged copy)", Ok(())) => {}
            ("(unchanged copy)", Err(e)) => bad.push(format!("the unchanged copy does not load: {e}")),
            (n, Ok(())) => bad.push(format!("`{n}` renamed and the overlay still loads: the wrapper does not use it, or the check is blind")),
            (n, Err(e)) if e.contains("slint platform") => bad.push(format!("`{n}`: {e}")),
            (_, Err(_)) => {}
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A theme of the Theme API may bring a guide of its own (`[overlay] file`, `guide/guide-view.slint` beside it, 1.49): each
/// one that ships loads with the library beside the themes, and declares every member the host calls.
#[test]
fn every_shipped_guide_keeps_the_contract() {
    let themes = repo().join("themes");
    let mut seen = 0;
    for e in std::fs::read_dir(&themes).unwrap() {
        let dir = e.unwrap().path();
        let Ok(view) = std::fs::read_to_string(dir.join("guide/guide-view.slint")) else {
            continue;
        };
        seen += 1;
        let missing: Vec<&str> = CONTRACT
            .iter()
            .filter(|m| find(&view, m).is_none())
            .map(|m| m.name)
            .collect();
        assert!(
            missing.is_empty(),
            "{} does not declare {missing:?} the way the contract says",
            dir.display()
        );
        let (style, lib) = (dir.join("overlay/overlay.slint"), themes.join("lco"));
        let r = std::thread::spawn(move || {
            Preview::with_lib(&style, Some(&lib), 1280, 720, data()).map(|_| ())
        })
        .join()
        .unwrap_or_else(|_| Err("the loading thread panicked".to_string()));
        assert_eq!(r, Ok(()), "{}", dir.display());
    }
    assert!(seen > 0, "no theme in {} has a guide", themes.display());
}

/// docs/themes/guide.md has the least a theme's guide over a game needs, as files to copy: they load as they stand there, the bar
/// goes over the rows, and A runs the one it is on.
#[test]
fn the_least_of_the_guide_is_enough() {
    let guide = std::fs::read_to_string(repo().join("docs/themes/guide.md")).unwrap();
    let part = guide
        .split_once("### The least a guide over a game needs")
        .expect("the guide has the part")
        .1;
    let part = part.split("\n## ").next().unwrap();
    let part = part.split("\n### ").next().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut files = vec![];
    for block in part.split("```slint\n// ").skip(1) {
        let block = block.split("\n```").next().unwrap();
        let (name, code) = block.split_once('\n').unwrap();
        let p = dir.path().join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, code).unwrap();
        files.push(name.to_string());
    }
    assert_eq!(files.len(), 8, "{files:?}");
    let toml = "id = \"least\"\nname = \"Least\"\nversion = \"1.0.0\"\napi = \"1.49\"\nentry = \"theme.slint\"\n[overlay]\nfile = \"overlay/overlay.slint\"\n";
    std::fs::write(dir.path().join("theme.toml"), toml).unwrap();
    let (style, lib) = (
        dir.path().join("overlay/overlay.slint"),
        repo().join("themes/lco"),
    );
    let got = std::thread::spawn(move || {
        let mut p = Preview::with_lib(&style, Some(&lib), 1280, 720, data())?;
        p.set_main(&[("nav.resume", "Return to game"), ("nav.library", "Library")]);
        p.settle();
        let mut at = vec![p.cursor().1];
        for k in ["down", "down", "up"] {
            p.key(k);
            p.settle();
            at.push(p.cursor().1);
        }
        p.take_events();
        p.key("activate");
        // the question before a game is stopped is there too
        p.quit_confirm();
        p.settle();
        let g = p.ask_geometry();
        let fits = g.slab_top < g.warn_top && g.rows_top < g.slab_bottom;
        Ok::<_, String>((at, p.take_events().join(" "), fits))
    })
    .join()
    .unwrap_or_else(|_| Err("the loading thread panicked".to_string()));
    let (at, events, fits) = got.expect("it loads");
    let ids = ["nav.resume", "nav.library", "nav.library", "nav.resume"];
    assert_eq!(at, ids);
    assert!(events.contains("nav.resume"), "{events}");
    assert!(fits);
}

/// The overlay fills what the contract says of `System` (api.slint): the name and the initial of the person, and
/// the flag of its 24-hour clock text. (The date and time come from `seed_guide`.)
#[test]
fn the_overlay_fills_the_system_fields() {
    use slint_interpreter::Value;
    let style = real_theme().join("overlay/overlay.slint");
    let got = std::thread::spawn(move || {
        let p = Preview::new(&style, 1280, 720, data()).map_err(|e| e.to_string())?;
        // a Value is not Send: read it as text here
        let g = |n: &str| match p.global_value("System", n) {
            Some(Value::String(s)) => s.to_string(),
            Some(Value::Bool(b)) => b.to_string(),
            other => format!("{other:?}"),
        };
        Ok::<_, String>((g("user-name"), g("user-initial"), g("clock-24h")))
    })
    .join()
    .expect("thread");
    let (name, initial, h24) = got.expect("loads");
    assert_eq!(name, "Sam");
    assert_eq!(initial, "S");
    // the console guide shows a 12-hour clock, so the overlay does too
    assert_eq!(h24, "false");
}

/// In the overlay the guide does not offer the row that ends the console, whichever place the host puts it at: it
/// is the row the host flags `quit` (api.slint, `ActionItem.quit`), not the last one. What is done to the computer stands in the
/// menu of NXE's one row "Power", and Quit is not in there either.
#[test]
fn the_system_tab_leaves_out_the_row_flagged_quit_wherever_it_is() {
    let style = real_theme().join("overlay/overlay.slint");
    let got = std::thread::spawn(move || {
        let mut p = Preview::new(&style, 1280, 720, data()).map_err(|e| e.to_string())?;
        let walk = |p: &mut Preview| {
            p.open_on(3, 0);
            p.settle();
            let mut ids = vec![p.cursor().1];
            for _ in 0..12 {
                p.key("down");
                p.settle();
                let id = p.cursor().1;
                if ids.contains(&id) {
                    break;
                }
                ids.push(id);
            }
            ids
        };
        let mut all = vec![];
        for rows in [
            vec![
                ("power.sleep", "Sleep", false),
                ("power.shutdown", "Shut down", false),
                ("power.quit", "Quit", true),
            ],
            vec![
                ("power.quit", "Quit", true),
                ("power.sleep", "Sleep", false),
                ("power.shutdown", "Shut down", false),
            ],
            vec![
                ("power.sleep", "Sleep", false),
                ("power.quit", "Quit", true),
                ("power.shutdown", "Shut down", false),
            ],
            vec![
                ("power.sleep", "Sleep", false),
                ("power.shutdown", "Shut down", false),
            ],
        ] {
            p.set_power(&rows);
            p.settle();
            let mut ids = walk(&mut p);
            assert!(p.small_menu("power.menu"));
            ids.extend(common::ids(&p, "menu-items"));
            p.small_menu("power.menu");
            all.push(ids);
        }
        Ok::<_, String>(all)
    })
    .join()
    .expect("thread");
    let all = got.expect("loads");
    for (i, ids) in all.iter().enumerate() {
        assert_eq!(
            ids,
            &[
                "nav.settings",
                "power.menu",
                // in its menu
                "power.sleep",
                "power.shutdown"
            ],
            "case {i}"
        );
    }
}
