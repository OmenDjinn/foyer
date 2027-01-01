// SPDX-License-Identifier: GPL-3.0-only
//! 9b.1: a theme of the Theme API shown by Live. NXE keeps its own scene (`scene.slint` with `@nxe`); an API theme is
//! compiled the way the theme system compiled it: the entry named by its `theme.toml`, the component `Theme`, edition 1.19, and
//! the one library `lco` (the shared `lib/lco`). Live answers the API's globals either way; a member the theme does not have is
//! skipped by the sink (`e3spike.rs`).

use slint_interpreter::Compiler;
use std::path::{Path, PathBuf};

/// The component an API theme exports.
pub const ROOT: &str = "Theme";

/// An API theme to show in place of NXE.
#[derive(Clone, Debug)]
pub struct ApiTheme {
    /// the theme's folder (it has `theme.toml`)
    pub dir: PathBuf,
}

/// The `api` of a `theme.toml` as (major, minor); 1.0 when it names none.
pub(crate) fn api_of(toml: &toml::Table) -> (u32, u32) {
    let api = toml.get("api").and_then(|v| v.as_str()).unwrap_or("1.0");
    let mut it = api.split('.').map(|x| x.parse::<u32>().unwrap_or(0));
    (it.next().unwrap_or(0), it.next().unwrap_or(0))
}

/// The theme is written for this version of the Theme API or a later one.
pub fn api_at_least(t: &ApiTheme, major: u32, minor: u32) -> bool {
    std::fs::read_to_string(t.dir.join("theme.toml"))
        .ok()
        .and_then(|x| toml::from_str::<toml::Table>(&x).ok())
        .is_some_and(|x| api_of(&x) >= (major, minor))
}

/// The entry file of the theme, after the checks: `theme.toml` reads, its `api` is not newer than this app's (the reason
/// says so, for the safe screen), the entry file is there.
pub fn entry(t: &ApiTheme) -> Result<PathBuf, String> {
    let text = std::fs::read_to_string(t.dir.join("theme.toml"))
        .map_err(|e| format!("{}: {e}", t.dir.join("theme.toml").display()))?;
    let toml: toml::Table = toml::from_str(&text).map_err(|e| format!("theme.toml: {e}"))?;
    let pair = api_of(&toml);
    let host = (lco_themes::vocab::API_MAJOR, lco_themes::vocab::API_MINOR);
    if lco_themes::analyze::api_gate(pair, host).is_some() {
        return Err(format!(
            "this theme needs theme API {}.{}; this app has {}.{}",
            pair.0, pair.1, host.0, host.1
        ));
    }
    let entry = toml
        .get("entry")
        .and_then(|v| v.as_str())
        .unwrap_or("theme.slint");
    let f = t.dir.join(entry);
    if !f.is_file() {
        return Err(format!("{}: no such file", f.display()));
    }
    Ok(f)
}

/// The compiler of an API theme: edition 1.19 and the library `lco` only, and the Hub's own file loader, so the theme reads
/// nothing outside its folder and `lib/lco` (no `import-escape`, no symbolic links). `files` is the folder with `lib/lco`.
pub fn compiler(files: &Path, t: &ApiTheme) -> Compiler {
    let lib = files.join("lib/lco");
    let id = t
        .dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ctx = lco_themes::loader::LoaderCtx::new(&[t.dir.clone()], &[id], &lib);
    lco_themes::loader::new_compiler(&ctx, &lib)
}

/// A golden theme of the repository compiled the way Live compiles an API theme (tests only).
#[cfg(test)]
pub(crate) fn golden(
    id: &str,
) -> (
    slint_interpreter::ComponentDefinition,
    slint_interpreter::ComponentInstance,
) {
    lco_api::testing::init_platform();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let theme = ApiTheme {
        dir: root.join("themes").join(id),
    };
    let entry = entry(&theme).unwrap();
    let r =
        lco_themes::loader::block_on(compiler(&root.join("nxe"), &theme).build_from_path(entry));
    assert!(!r.has_errors(), "{:?}", r.diagnostics().collect::<Vec<_>>());
    let def = r.component(ROOT).expect("a component Theme");
    let c = def.create().unwrap();
    (def, c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint_interpreter::Value;

    #[test]
    fn the_api_of_a_theme_is_read_from_its_toml() {
        let t = |id: &str| ApiTheme {
            dir: Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../themes")
                .join(id),
        };
        assert!(!api_at_least(&t("_golden-api125"), 1, 34));
        assert!(!api_at_least(&t("_golden-api14"), 1, 34), "1.4 is not 1.40");
        assert!(api_at_least(&t("_golden-api134"), 1, 34));
        assert!(api_at_least(&t("_golden-api135"), 1, 34));
        assert!(api_at_least(&t("_golden-api137"), 1, 34));
        assert!(api_at_least(&t("_golden-api138"), 1, 34));
        assert!(!api_at_least(&t("_golden-api138"), 1, 39));
        assert!(api_at_least(&t("_golden-api139"), 1, 39));
        assert!(!api_at_least(&t("_golden-api139"), 1, 40));
        assert!(api_at_least(&t("_golden-api140"), 1, 40));
        assert!(!api_at_least(&t("_golden-api140"), 1, 41));
        assert!(api_at_least(&t("_golden-api141"), 1, 41));
        assert!(!api_at_least(&t("_golden-api141"), 1, 42));
        assert!(api_at_least(&t("_golden-api142"), 1, 42));
        assert!(!api_at_least(&t("_golden-api142"), 1, 43));
        assert!(api_at_least(&t("_golden-api143"), 1, 43));
        assert!(!api_at_least(&t("_golden-api143"), 1, 44));
        assert!(api_at_least(&t("_golden-api144"), 1, 44));
        assert!(!api_at_least(&t("_golden-api144"), 1, 46));
        assert!(api_at_least(&t("_golden-api146"), 1, 46));
        assert!(!api_at_least(&t("_no-such-theme"), 1, 0));
    }

    #[test]
    fn the_golden_themes_load_on_live_and_attach() {
        for id in [
            "_golden-api125",
            "_golden-api124",
            "_golden-api123",
            "_golden-api1",
        ] {
            let (def, c) = golden(id);
            let globals: Vec<(String, Vec<String>)> = def
                .globals()
                .map(|g| {
                    let cb = def
                        .global_callbacks(&g)
                        .map(|l| l.collect())
                        .unwrap_or_default();
                    (g, cb)
                })
                .collect();
            let tmp = tempfile::tempdir().unwrap();
            let d = |n: &str| tmp.path().join(n);
            let live = crate::live::Live::attach(
                &c,
                &globals,
                &crate::live::Start {
                    home: d("home"),
                    files: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe"),
                    themes: vec![crate::ThemeRow {
                        id: "other-api".into(),
                        name: "Other".into(),
                        author: String::new(),
                        version: "1".into(),
                        license: String::new(),
                        user: true,
                        preview: None,
                    }],
                    nxe: None,
                    theme_id: Some(id.to_string()),
                    theme_dir: Some(
                        Path::new(env!("CARGO_MANIFEST_DIR"))
                            .join("../../themes")
                            .join(id),
                    ),
                    version: "0".into(),
                    trial: true,
                    writer: None,
                    heroes: d("heroes"),
                    covers: d("covers"),
                    logos: d("logos"),
                    wide: d("wide"),
                    choose: d("choose"),
                    helper_cache: d("helper"),
                    facts: d("facts"),
                    config: d("config.toml"),
                    launch: None,
                },
                1280.0,
                720.0,
            );
            // the answers are bound: a call on each of the three globals comes back, and a theme that is not there is refused
            let s = |t: &str| Value::String(t.into());
            assert!(
                c.invoke_global("Nav", "go", &[s("settings"), s("")])
                    .is_ok(),
                "{id}"
            );
            assert!(
                c.invoke_global("Library", "select", &[Value::Number(0.0)])
                    .is_ok(),
                "{id}"
            );
            assert!(
                c.invoke_global("Themes", "apply", &[s("no-such-theme")])
                    .is_ok(),
                "{id}"
            );
            assert_eq!(
                live.wanted(),
                None,
                "{id}: a missing theme is not asked for"
            );
            // the theme that is shown is already chosen: accepted, nothing ends
            assert!(c.invoke_global("Themes", "apply", &[s(id)]).is_ok(), "{id}");
            assert_eq!(
                live.wanted(),
                None,
                "{id}: the running theme is not switched to"
            );
            // 9b.2: a theme of the list is taken: Live ends with `Switch(id)` (`run` turns `wanted` into it), no matter which
            // theme is shown. The chord's condition is the console's own, with no lookup of an NXE-only member.
            assert!(live.safe_ok(), "{id}");
            assert!(
                c.invoke_global("Themes", "apply", &[s("other-api")])
                    .is_ok(),
                "{id}"
            );
            assert_eq!(live.wanted().as_deref(), Some("other-api"), "{id}");
            // two quick presses: the second one changes the choice, and picking NXE from an API theme switches to it
            assert!(
                c.invoke_global("Themes", "apply", &[s("nxe")]).is_ok(),
                "{id}"
            );
            assert_eq!(live.wanted().as_deref(), Some("nxe"), "{id}");
            // a pick that is waiting for its timer is cancelled by choosing what is shown: the timer then does not end the loop
            // (a cleared choice would end the run as a plain quit, the console closing)
            assert!(c.invoke_global("Themes", "apply", &[s(id)]).is_ok(), "{id}");
            assert_eq!(live.wanted(), None, "{id}: the pick is cancelled");
            assert!(
                !live.switch_timer_fired(),
                "{id}: nothing is wanted, nothing ends"
            );
            // the same for a theme that is gone, and a pick that stands is taken by the timer
            assert!(
                c.invoke_global("Themes", "apply", &[s("other-api")])
                    .is_ok()
            );
            assert!(
                c.invoke_global("Themes", "apply", &[s("no-such-theme")])
                    .is_ok()
            );
            assert_eq!(
                live.wanted(),
                None,
                "{id}: a missing theme cancels the pick"
            );
            assert!(!live.switch_timer_fired(), "{id}");
            assert!(
                c.invoke_global("Themes", "apply", &[s("other-api")])
                    .is_ok()
            );
            assert!(
                live.switch_timer_fired(),
                "{id}: a standing pick ends the loop"
            );
            // the loop is ending: a late press changes nothing, so `wanted` stays and the run is a switch
            assert!(c.invoke_global("Themes", "apply", &[s(id)]).is_ok());
            assert_eq!(live.wanted().as_deref(), Some("other-api"), "{id}");
        }
    }

    #[test]
    fn the_scene_of_nxe_has_no_theme_component_and_a_golden_has_no_scene() {
        let (def, _c) = golden("_golden-api1");
        assert!(def.globals().any(|g| g == "Nav"));
        assert!(!def.globals().any(|g| g == "Behind" || g == "Test"));
    }

    fn dir(name: &str, toml: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lco-apitheme-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("theme.toml"), toml).unwrap();
        std::fs::write(d.join("theme.slint"), "").unwrap();
        d
    }

    #[test]
    fn a_theme_newer_than_the_app_is_refused_with_a_reason() {
        let d = dir("newer", "api = \"1.99\"\nentry = \"theme.slint\"\n");
        let e = entry(&ApiTheme { dir: d.clone() }).unwrap_err();
        assert!(e.contains("1.99") && e.contains("this app has"), "{e}");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_theme_of_an_older_or_the_same_api_gives_its_entry() {
        let d = dir("older", "api = \"1.0\"\nentry = \"theme.slint\"\n");
        assert_eq!(
            entry(&ApiTheme { dir: d.clone() }).unwrap(),
            d.join("theme.slint")
        );
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn another_major_or_a_missing_entry_is_refused() {
        let d = dir("major", "api = \"2.0\"\n");
        assert!(entry(&ApiTheme { dir: d.clone() }).is_err());
        std::fs::write(
            d.join("theme.toml"),
            "api = \"1.1\"\nentry = \"gone.slint\"\n",
        )
        .unwrap();
        assert!(
            entry(&ApiTheme { dir: d.clone() })
                .unwrap_err()
                .contains("no such file")
        );
        let _ = std::fs::remove_dir_all(d);
    }

    fn options(files: &Path, home: &Path, theme: ApiTheme) -> crate::Options {
        let d = |n: &str| home.join(n);
        crate::Options {
            files: files.to_path_buf(),
            nxe: None,
            home: d("home"),
            output: String::new(),
            windowed: Some((640, 360)),
            themes: vec![],
            app_version: "0".into(),
            notice: None,
            config: d("config.toml"),
            trial: true,
            writer: None,
            heroes: d("heroes"),
            covers: d("covers"),
            logos: d("logos"),
            wide: d("wide"),
            choose: d("choose"),
            helper_cache: d("helper"),
            facts: d("facts"),
            launch: None,
            theme: Some(theme),
            good: Box::new(|| {}),
        }
    }

    #[test]
    fn a_theme_that_cannot_start_ends_the_run_with_the_reason() {
        let files = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe");
        let home = tempfile::tempdir().unwrap();
        // a compile error: the reason carries the first diagnostic (file and line), not only "does not compile"
        let d = dir("broken", "api = \"1.0\"\nentry = \"theme.slint\"\n");
        std::fs::write(
            d.join("theme.slint"),
            "export component Theme { oops oops }\n",
        )
        .unwrap();
        let e = crate::run(options(&files, home.path(), ApiTheme { dir: d.clone() }))
            .unwrap_err()
            .to_string();
        assert!(e.contains("does not compile"), "{e}");
        assert!(e.contains("theme.slint"), "{e}");
        // an api newer than the app, and a missing entry file
        std::fs::write(
            d.join("theme.toml"),
            "api = \"1.99\"\nentry = \"theme.slint\"\n",
        )
        .unwrap();
        let e = crate::run(options(&files, home.path(), ApiTheme { dir: d.clone() }))
            .unwrap_err()
            .to_string();
        assert!(e.contains("1.99") && e.contains("this app has"), "{e}");
        std::fs::write(
            d.join("theme.toml"),
            "api = \"1.0\"\nentry = \"gone.slint\"\n",
        )
        .unwrap();
        let e = crate::run(options(&files, home.path(), ApiTheme { dir: d.clone() }))
            .unwrap_err()
            .to_string();
        assert!(e.contains("no such file"), "{e}");
        let _ = std::fs::remove_dir_all(d);
    }

    /// A console in a window (`--windowed`) has the size it was given: no element of a look passes a limit on to the window, at
    /// no moment (one that goes again leaves the window as narrow as it was). An element with a position of its own passes none.
    #[test]
    fn a_window_of_a_look_takes_any_size() {
        use i_slint_core::{item_tree::ItemTreeRc, layout::Orientation, window::WindowInner};
        use slint_interpreter::{ComponentHandle, SharedString, Value};
        let word = |s: &str| Value::String(SharedString::from(s));
        for look in ["lumen", "iris"] {
            let (_, c) = golden(look);
            let set = |g: &str, p: &str, v: Value| c.set_global_property(g, p, v).unwrap();
            let free = |when: &str| {
                let tree = WindowInner::from_pub(c.window()).component();
                let tree = ItemTreeRc::borrow_pin(&tree);
                for (side, small) in [
                    (Orientation::Horizontal, 640.0),
                    (Orientation::Vertical, 480.0),
                ] {
                    let l = tree.as_ref().layout_info(side);
                    assert!(
                        l.min <= small && l.max > 100_000.0,
                        "{look}, {when}, {side:?}: {l:?}"
                    );
                }
            };
            free("nothing told yet");
            set("Lco", "starting", Value::Bool(true));
            free("it starts");
            for page in ["home", "library", "settings", "splash"] {
                set("Nav", "route", word(page));
                set("Nav", "page", word(page));
                free(page);
            }
        }
    }

    #[test]
    fn a_theme_reads_nothing_outside_its_folder_and_the_library() {
        let files = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nxe");
        let home = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        std::fs::write(
            other.path().join("x.slint"),
            "export global X { in property <int> n; }\n",
        )
        .unwrap();
        let d = dir("escape", "api = \"1.0\"\nentry = \"theme.slint\"\n");
        std::fs::write(
            d.join("theme.slint"),
            format!(
                "import {{ X }} from \"{}\";\nexport component Theme {{ }}\n",
                other.path().join("x.slint").display()
            ),
        )
        .unwrap();
        let e = crate::run(options(&files, home.path(), ApiTheme { dir: d.clone() }))
            .unwrap_err()
            .to_string();
        assert!(e.contains("import-escape"), "{e}");
        let _ = std::fs::remove_dir_all(d);
    }
}
