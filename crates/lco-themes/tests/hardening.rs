//! Engine hardening (phase 3 review round 1): reserved ids, scaffold names, archive limits,
//! settings and manifest limits, CLI argument checks.

mod common;
use common::*;
use lco_themes::discovery::Origin;
use lco_themes::{pack, params, scaffold};
use std::io::Write;
use std::process::Command;

fn exe() -> Command {
    let mut c = cli();
    // hermetic: nothing from the caller's environment decides where themes are searched
    c.env_remove("LCO_THEMES_DIR")
        .env_remove("LCO_BUILTIN_THEMES")
        .env_remove("LCO_TEST_MODE");
    c
}

fn zip_with(entries: &[(&str, Vec<u8>)], path: &std::path::Path) {
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let o = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (n, d) in entries {
        z.start_file(*n, o).unwrap();
        z.write_all(d).unwrap();
    }
    z.finish().unwrap();
}

#[test]
fn scaffold_titles_do_not_panic_and_bad_ids_leave_nothing() {
    let fx = Fx::new();
    let lib = fx.themes.join("lco");
    for id in ["my-theme-", "my--theme", "a-", "-ab"] {
        assert!(
            scaffold::write_new(&fx.user, id, None, &lib).is_err(),
            "{id}"
        );
        assert!(!fx.user.join(id).exists(), "{id} left a folder");
    }
    let d = scaffold::write_new(&fx.user, "my-theme", None, &lib).unwrap();
    assert!(d.join("theme.toml").is_file());
}

#[test]
fn a_built_in_id_cannot_be_created_installed_or_shadowed() {
    let fx = Fx::new();
    let lib = fx.themes.join("lco");
    // new
    let e = scaffold::write_new(&fx.user, "base", None, &lib).unwrap_err();
    assert!(e.to_string().contains("built-in"), "{e}");
    // a user folder named base is ignored by locate and list
    fx.file(&fx.user_dir("base"), "theme.toml", BASE_TOML);
    fx.file(&fx.user_dir("base"), "theme.slint", "x");
    let r = fx.roots();
    assert_eq!(r.locate("base").unwrap().origin, Origin::Builtin);
    let (list, diags) = r.list();
    assert_eq!(
        list.iter().filter(|l| l.id == "base").count(),
        1,
        "{list:?}"
    );
    assert!(
        list.iter()
            .all(|l| l.id != "base" || l.origin == Origin::Builtin)
    );
    assert!(diags.iter().any(|d| d.message.contains("built-in")));
    // install of an archive whose id is base
    let pkg = fx.tmp.path().join("base.lcotheme");
    zip_with(&[("theme.toml", BASE_TOML.as_bytes().to_vec())], &pkg);
    let dest = fx.tmp.path().join("dest");
    let e = pack::install_checked(&pkg, &dest, |id| r.is_reserved(id), |_| vec![]).unwrap_err();
    assert!(e.to_string().contains("built-in"), "{e}");
    assert!(!dest.join("base").exists());
}

#[test]
fn unpack_does_not_trust_the_declared_size() {
    let tmp = tempfile::tempdir().unwrap();
    let pkg = tmp.path().join("liar.lcotheme");
    zip_with(
        &[
            ("theme.toml", b"id = \"x\"".to_vec()),
            ("big.bin", vec![b'a'; 3 * 1024 * 1024]),
        ],
        &pkg,
    );
    // patch the central directory entry of big.bin: uncompressed size (offset 24) = 10
    let mut bytes = std::fs::read(&pkg).unwrap();
    let sig = [0x50, 0x4b, 0x01, 0x02];
    let mut pos = 0;
    let mut patched = false;
    while let Some(i) = bytes[pos..].windows(4).position(|w| w == sig) {
        let at = pos + i;
        let name_len = u16::from_le_bytes([bytes[at + 28], bytes[at + 29]]) as usize;
        if &bytes[at + 46..at + 46 + name_len] == b"big.bin" {
            bytes[at + 24..at + 28].copy_from_slice(&10u32.to_le_bytes());
            patched = true;
        }
        pos = at + 4;
    }
    assert!(patched);
    std::fs::write(&pkg, bytes).unwrap();
    let e = pack::unpack(&pkg, &tmp.path().join("out")).unwrap_err();
    assert!(e.to_string().contains("larger than its header"), "{e:#}");
}

#[test]
fn unpack_caps_bombs_entry_count_and_absolute_paths() {
    let tmp = tempfile::tempdir().unwrap();
    // an honest bomb: 30 MB of zeros compresses to a few KB
    let bomb = tmp.path().join("bomb.lcotheme");
    zip_with(
        &[
            ("theme.toml", b"id = \"x\"".to_vec()),
            ("z.bin", vec![0u8; 30 * 1024 * 1024]),
        ],
        &bomb,
    );
    assert!(std::fs::metadata(&bomb).unwrap().len() < 1024 * 1024);
    assert!(pack::unpack(&bomb, &tmp.path().join("o1")).is_err());
    // too many entries
    let many = tmp.path().join("many.lcotheme");
    let mut v: Vec<(String, Vec<u8>)> = vec![("theme.toml".into(), b"id = \"x\"".to_vec())];
    for i in 0..pack::MAX_ENTRIES {
        v.push((format!("f{i}.txt"), vec![]));
    }
    let refs: Vec<(&str, Vec<u8>)> = v.iter().map(|(n, d)| (n.as_str(), d.clone())).collect();
    zip_with(&refs, &many);
    let e = pack::unpack(&many, &tmp.path().join("o2")).unwrap_err();
    assert!(e.to_string().contains("entries"), "{e:#}");
    // absolute path
    let abs = tmp.path().join("abs.lcotheme");
    zip_with(
        &[
            ("theme.toml", b"id = \"x\"".to_vec()),
            ("/tmp/lco-abs-test", b"x".to_vec()),
        ],
        &abs,
    );
    assert!(pack::unpack(&abs, &tmp.path().join("o3")).is_err());
    assert!(!std::path::Path::new("/tmp/lco-abs-test").exists());
}

#[test]
fn pack_leaves_out_its_own_output_and_lcotheme_files() {
    let fx = Fx::new();
    let d = fx.child("packme", "base");
    // an older package inside the folder, and the output inside the folder
    std::fs::write(d.join("old.lcotheme"), b"old").unwrap();
    let out = d.join("packme.lcotheme");
    pack::pack(&d, &out).unwrap();
    pack::pack(&d, &out).unwrap(); // a second run must not include the first output
    let z = zip::ZipArchive::new(std::fs::File::open(&out).unwrap()).unwrap();
    let names: Vec<&str> = z.file_names().collect();
    assert!(names.iter().all(|n| !n.ends_with(".lcotheme")), "{names:?}");
    assert!(names.contains(&"theme.toml"));
}

#[test]
fn settings_ignore_non_finite_numbers_and_huge_files() {
    let fx = Fx::new();
    std::fs::create_dir_all(&fx.config).unwrap();
    std::fs::write(
        fx.config.join("t.toml"),
        "font_scale = nan\n[params]\ndensity = inf\nok = 2.5\n",
    )
    .unwrap();
    let u = params::UserSettings::load(Some(&fx.config), "t");
    assert_eq!(u.font_scale, None);
    assert!(!u.params.contains_key("density"));
    assert!(u.params.contains_key("ok"));
    std::fs::write(
        fx.config.join("big.toml"),
        "#".repeat(300 * 1024) + "\nfont_scale = 1.2\n",
    )
    .unwrap();
    assert_eq!(
        params::UserSettings::load(Some(&fx.config), "big").font_scale,
        None
    );
}

#[test]
fn a_manifest_with_100k_params_is_refused_by_size() {
    let fx = Fx::new();
    let mut t = String::from(BASE_TOML);
    t.truncate(t.find("[[param]]").unwrap());
    for i in 0..100_000 {
        t += &format!(
            "[[param]]\nkey = \"k{i}\"\nlabel = \"L\"\nkind = \"toggle\"\ndefault = false\n"
        );
    }
    let d = fx.user_dir("huge");
    fx.file(
        &d,
        "theme.toml",
        &t.replace("id = \"base\"", "id = \"huge\""),
    );
    let p = lco_themes::manifest::load(&d, "huge");
    assert!(p.manifest.is_none());
    assert!(p.diags[0].message.contains("limit"), "{:?}", p.diags);
}

#[test]
fn the_manifest_id_rules_reject_double_and_trailing_dashes() {
    for id in ["my--theme", "my-theme-"] {
        let t = BASE_TOML.replace("id = \"base\"", &format!("id = \"{id}\""));
        let p = lco_themes::manifest::parse_text(&t, id, id);
        assert!(p.manifest.is_none(), "{id}");
    }
}

fn run(args: &[&str]) -> (Option<i32>, String) {
    let o = exe().args(args).output().unwrap();
    (
        o.status.code(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        ),
    )
}

#[test]
fn the_cli_rejects_bad_arguments_with_exit_2() {
    let fx = Fx::new();
    let d = fx.child("cli-a", "base");
    let (b, u) = (fx.themes.to_str().unwrap(), fx.user.to_str().unwrap());
    let ds = d.to_str().unwrap();
    for bad in [
        vec!["check", ds, "--bogus"],
        vec!["check", ds, "--timeout", "-1"],
        vec!["check", ds, "--timeout"],
        vec!["check", ds, "--mock", "x"],
        vec!["pack", ds, "extra"],
        vec!["list", "extra"],
    ] {
        let mut a: Vec<&str> = bad.clone();
        a.extend(["--builtin", b, "--user", u]);
        let (code, out) = run(&a);
        assert_eq!(code, Some(2), "{bad:?}: {out}");
    }
}

#[test]
fn check_takes_several_folders_and_the_worst_exit_code_wins() {
    let fx = Fx::new();
    let good = fx.child("cli-good", "base");
    let bad = fx.raw(
        "cli-bad",
        "",
        "export component Theme inherits Window { Text { text: } }",
    );
    let (b, u) = (fx.themes.to_str().unwrap(), fx.user.to_str().unwrap());
    let (code, out) = run(&[
        "check",
        good.to_str().unwrap(),
        bad.to_str().unwrap(),
        "--builtin",
        b,
        "--user",
        u,
    ]);
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("cli-good: ok") && out.contains("cli-bad: FAILED"),
        "{out}"
    );
    let (code, out) = run(&["check", good.to_str().unwrap(), "--builtin", b, "--user", u]);
    assert_eq!(code, Some(0), "{out}");
}

const ENTRY_WITH: &str = "export * from \"@lco/api.slint\";\nexport component Theme inherits Window { in property <string> theme-name: \"x\"; public function lco-focus() {} public function lco-clear-focus() {} Image { source: @image-url(\"IMG\"); } }\n";

#[test]
fn oversized_jpeg_and_webp_are_errors_not_only_png() {
    use lco_themes::diag::{Level, code};
    let fx = Fx::new();
    // a 9000 x 1 JPEG is tiny on disk but over the 8192 limit
    let d = fx.raw(
        "wide-jpeg",
        "extends = \"base\"",
        &ENTRY_WITH.replace("IMG", "wide.jpg"),
    );
    let img = image::RgbImage::new(9000, 1);
    img.save(d.join("wide.jpg")).unwrap();
    let a = fx.check(&d);
    assert!(
        a.report
            .diagnostics
            .iter()
            .any(|x| x.code == code::ASSET_TOO_LARGE && x.level == Level::Error),
        "{:#?}",
        a.report.diagnostics
    );
    assert!(!a.report.ok);
    // a small one is fine
    let d = fx.raw(
        "small-jpeg",
        "extends = \"base\"",
        &ENTRY_WITH.replace("IMG", "s.jpg"),
    );
    image::RgbImage::new(64, 64).save(d.join("s.jpg")).unwrap();
    let a = fx.check(&d);
    assert!(
        !a.report.has_code(code::ASSET_TOO_LARGE),
        "{:#?}",
        a.report.diagnostics
    );
}

#[test]
fn a_screen_in_a_dot_folder_is_scanned_for_asset_escapes() {
    use lco_themes::diag::code;
    let fx = Fx::new();
    let d = fx.raw("dot-scan", "extends = \"base\"", "export * from \"@lco/api.slint\";\nexport component Theme inherits Window { in property <string> theme-name: \"x\"; public function lco-focus() {} public function lco-clear-focus() {} }\n");
    fx.file(&d, ".hidden/x.slint", "export component X inherits Rectangle { Image { source: @image-url(\"/etc/passwd\"); } }\n");
    let a = fx.check(&d);
    assert!(
        a.report.has_code(code::ASSET_ESCAPE),
        "{:#?}",
        a.report.diagnostics
    );
}

#[test]
fn folder_hash_does_not_follow_links() {
    let fx = Fx::new();
    let d = fx.child("linky", "base");
    // a link to / and a link to its own folder: following either would never end
    std::os::unix::fs::symlink("/", d.join("root")).unwrap();
    std::os::unix::fs::symlink(&d, d.join("self")).unwrap();
    let start = std::time::Instant::now();
    let h1 =
        lco_themes::analyze::folder_hash(std::slice::from_ref(&d), &fx.themes.join("lco"), "1");
    assert!(start.elapsed() < std::time::Duration::from_secs(5));
    let h2 =
        lco_themes::analyze::folder_hash(std::slice::from_ref(&d), &fx.themes.join("lco"), "1");
    assert_eq!(h1, h2);
    // and a full check finishes too
    let _ = fx.check(&d);
}

#[test]
fn the_cache_key_changes_with_the_validator_rules_version() {
    let fx = Fx::new();
    let d = fx.child("hashed", "base");
    let lib = fx.themes.join("lco");
    let h = |r| lco_themes::analyze::folder_hash_with_rules(std::slice::from_ref(&d), &lib, "1", r);
    assert_eq!(h(1), h(1));
    assert_ne!(h(1), h(2), "a rules bump must invalidate cached results");
    assert_eq!(
        lco_themes::analyze::folder_hash(std::slice::from_ref(&d), &lib, "1"),
        h(lco_themes::analyze::VALIDATOR_RULES)
    );
}

/// Paths of a packed copy of a good child theme: (builtin folder, package file).
fn packed_child(fx: &Fx, id: &str) -> (String, std::path::PathBuf) {
    let d = fx.child(id, "base");
    let out = fx.tmp.path().join(format!("{id}.lcotheme"));
    let b = fx.themes.to_str().unwrap().to_string();
    let (code, text) = run(&[
        "pack",
        d.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
        "--builtin",
        &b,
        "--user",
        fx.user.to_str().unwrap(),
    ]);
    assert_eq!(code, Some(0), "{text}");
    (b, out)
}

#[test]
fn the_cli_packs_a_good_theme_and_the_package_installs_and_lists_ok() {
    // r9-TC-5: the CLI path, not only the library `pack`
    let fx = Fx::new();
    let (b, pkg) = packed_child(&fx, "cli-pack");
    assert!(pkg.is_file());
    let into = fx.tmp.path().join("elsewhere");
    let (code, text) = run(&[
        "install",
        pkg.to_str().unwrap(),
        "--into",
        into.to_str().unwrap(),
        "--builtin",
        &b,
    ]);
    assert_eq!(code, Some(0), "{text}");
    assert!(into.join("cli-pack/theme.toml").is_file());
    let (code, text) = run(&["list", "--builtin", &b, "--user", into.to_str().unwrap()]);
    assert_eq!(code, Some(0), "{text}");
    let row = text
        .lines()
        .find(|l| l.starts_with("cli-pack"))
        .unwrap_or("");
    assert!(row.contains(" ok "), "not listed ok: {text}");
}

/// Run with the debug-only hang hook: the validation sleeps 6 s, the command must give up after 1.
fn run_hanging(args: &[&str]) -> (Option<i32>, String, std::time::Duration) {
    let t = std::time::Instant::now();
    let o = exe()
        .env("LCO_TEST_MODE", "1")
        .env("LCO_TEST_HANG_MS", "6000")
        .args(args)
        .args(["--timeout", "1"])
        .output()
        .unwrap();
    (
        o.status.code(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        ),
        t.elapsed(),
    )
}

#[test]
fn pack_install_and_list_give_up_on_a_theme_that_hangs() {
    // r9-TC-1: the worker-thread wiring of every command that reads a third-party theme
    if !cfg!(debug_assertions) {
        return; // the hang hook exists in debug builds only
    }
    let fx = Fx::new();
    let (b, pkg) = packed_child(&fx, "cli-hang");
    let u = fx.user.to_str().unwrap();
    let d = fx.user_dir("cli-hang");
    let into = fx.tmp.path().join("hang-into");
    let (code, text, took) = run_hanging(&[
        "install",
        pkg.to_str().unwrap(),
        "--into",
        into.to_str().unwrap(),
        "--builtin",
        &b,
    ]);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("did not finish in 1 s"), "{text}");
    assert!(
        took.as_secs() < 5,
        "waited for the hanging validation: {took:?}"
    );
    let left: Vec<_> = std::fs::read_dir(&into)
        .map(|r| r.flatten().map(|e| e.file_name()).collect())
        .unwrap_or_default();
    assert!(left.is_empty(), "install left {left:?}");
    let out = fx.tmp.path().join("hang.lcotheme");
    let (code, text, took) = run_hanging(&[
        "pack",
        d.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
        "--builtin",
        &b,
        "--user",
        u,
    ]);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("did not finish in 1 s"), "{text}");
    assert!(took.as_secs() < 5, "{took:?}");
    assert!(
        !out.exists(),
        "a package was written for a theme that never validated"
    );
    let (code, text, took) = run_hanging(&["list", "--builtin", &b, "--user", u]);
    // list reports the row and carries on: exit 0, the status is TIMEOUT
    assert_eq!(code, Some(0), "{text}");
    let row = text
        .lines()
        .find(|l| l.starts_with("cli-hang"))
        .unwrap_or("");
    assert!(row.contains("TIMEOUT"), "{text}");
    assert!(took.as_secs() < 5 * 3, "{took:?}");
}

#[test]
fn a_child_file_that_nothing_imports_is_a_dead_override() {
    // r16-TG-4: base's screens use base's own components/tk.slint; a child file of that name
    // changes nothing unless a child file imports it, and the checker says so
    use lco_themes::diag::code;
    let fx = Fx::new();
    let tk = "export global Tk { out property <color> bg: #ff0000; out property <string> font: \"sans\"; }\n";
    let entry = "export * from \"@lco/api.slint\";\nexport component Theme inherits Window { in property <string> theme-name: \"x\"; public function lco-focus() {} public function lco-clear-focus() {} }\n";
    let d = fx.raw("dead-ov", "extends = \"base\"", entry);
    fx.file(&d, "components/tk.slint", tk);
    fx.file(
        &d,
        "components/new-only.slint",
        "export component N inherits Rectangle {}\n",
    );
    let a = fx.check(&d);
    let dead: Vec<_> = a
        .report
        .diagnostics
        .iter()
        .filter(|x| x.code == code::DEAD_OVERRIDE)
        .collect();
    assert_eq!(dead.len(), 1, "{:#?}", a.report.diagnostics);
    assert!(dead[0].message.contains("components/tk.slint") && dead[0].message.contains("'base'"));
    assert_eq!(dead[0].file, "components/tk.slint");
    // the same file imported by the child's entry is a real override: no warning
    let used = format!("import {{ Tk }} from \"components/tk.slint\";\n{entry}");
    let d = fx.raw("live-ov", "extends = \"base\"", &used);
    fx.file(&d, "components/tk.slint", tk);
    let a = fx.check(&d);
    assert!(
        !a.report.has_code(code::DEAD_OVERRIDE),
        "{:#?}",
        a.report.diagnostics
    );
    // imported from another child file, with a comment that mentions an import, counts too
    let d = fx.raw("live-ov2", "extends = \"base\"", entry);
    fx.file(&d, "components/tk.slint", tk);
    fx.file(&d, "screens/home.slint", "// import { Tk } from \"../nowhere.slint\";\nimport { Tk } from \"../components/tk.slint\";\nexport component Screen inherits Rectangle { public function lco-focus() {} }\n");
    let a = fx.check(&d);
    let msgs: Vec<_> = a
        .report
        .diagnostics
        .iter()
        .filter(|x| x.code == code::DEAD_OVERRIDE)
        .map(|x| x.file.clone())
        .collect();
    // tk.slint is imported by screens/home.slint; screens/home.slint itself is not imported
    assert_eq!(
        msgs,
        vec!["screens/home.slint".to_string()],
        "{:#?}",
        a.report.diagnostics
    );
    // a theme without an entry file of its own uses base's, which imports screens/home.slint:
    // the child's screen is live
    let d = fx.child("inherits-entry", "base");
    std::fs::remove_file(d.join("theme.slint")).unwrap();
    let a = fx.check(&d);
    assert!(
        !a.report.has_code(code::DEAD_OVERRIDE),
        "{:#?}",
        a.report.diagnostics
    );
}

#[test]
fn an_image_param_refuses_absolute_dotdot_and_linked_paths_everywhere() {
    // r9-TL-2: defaults, variants, palettes and the user's settings file. The manager that loaded
    // the image went with the Hub; `params::resolve` is what judges the path, and a link that
    // leaves the folder is refused where the image is read (the unit test in params.rs).
    use lco_themes::diag::code;
    use lco_themes::params::{PVal, UserSettings};
    let fx = Fx::new();
    let outside = fx.tmp.path().join("outside.png");
    let abs = outside.to_str().unwrap().to_string();
    let mut n = 0;
    for bad in [abs.as_str(), "../outside.png", "a/../../outside.png"] {
        for place in ["default", "variant", "palette", "user"] {
            n += 1;
            let id = format!("img-{n}");
            let set = |p: &str| {
                if place == p {
                    format!("logo = \"{bad}\"")
                } else {
                    String::new()
                }
            };
            let default = if place == "default" { bad } else { "good.png" };
            let extra = format!(
                "extends = \"base\"\n\n[[param]]\nkey = \"logo\"\nlabel = \"Logo\"\nkind = \"image\"\ndefault = \"{default}\"\n\n[[variant]]\nid = \"v1\"\nlabel = \"V\"\ndefault = true\nparams = {{ {} }}\n\n[[palette]]\nid = \"p1\"\nlabel = \"P\"\ndefault = true\nvalues = {{ {} }}\n",
                set("variant"),
                set("palette")
            );
            let d = fx.raw(&id, &extra, &entry_src(&id));
            image::RgbImage::new(2, 2).save(d.join("good.png")).unwrap();
            let chain = fx.check(&d).chain.expect("a chain");
            let mut user = UserSettings::default();
            if place == "user" {
                user.params.insert("logo".into(), PVal::Str(bad.into()));
            }
            let mut diags = vec![];
            let r = params::resolve(&chain, &user, Some("v1"), Some("p1"), 1, &mut diags);
            if place == "default" {
                // the only default was refused: no value at all
                assert_eq!(r.get("logo"), None, "{place} {bad}");
            } else {
                assert_eq!(
                    r.get("logo"),
                    Some(&PVal::Str("good.png".into())),
                    "{place} {bad}"
                );
            }
            assert!(
                diags
                    .iter()
                    .any(|d| d.code == code::PARAM_INVALID && d.message.contains("relative path")),
                "{place} {bad}: no warning, {diags:?}"
            );
        }
    }
    // control: a plain relative file in the folder is accepted
    let d = fx.raw(
        "img-ok",
        "extends = \"base\"\n\n[[param]]\nkey = \"logo\"\nlabel = \"Logo\"\nkind = \"image\"\ndefault = \"sub/mine.png\"\n",
        &entry_src("img-ok"),
    );
    let chain = fx.check(&d).chain.expect("a chain");
    let mut diags = vec![];
    let r = params::resolve(&chain, &Default::default(), None, None, 1, &mut diags);
    assert_eq!(r.get("logo"), Some(&PVal::Str("sub/mine.png".into())));
    assert!(
        diags.iter().all(|d| !d.message.contains("relative path")),
        "{diags:?}"
    );
}
