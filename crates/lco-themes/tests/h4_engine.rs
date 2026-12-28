//! Hardening round 2, engine area: validator holes (r22-VL-*), cache key, SVG.
mod common;
use common::*;
use lco_themes::diag::{Level, code};

const ENTRY_WITH: &str = "export * from \"@lco/api.slint\";\nexport component Theme inherits Window { in property <string> theme-name: \"x\"; public function lco-focus() {} public function lco-clear-focus() {} Image { source: @image-url(\"IMG\"); } }\n";

fn has_error(a: &lco_themes::analyze::Analysis, c: &str) -> bool {
    a.report
        .diagnostics
        .iter()
        .any(|d| d.code == c && d.level == Level::Error)
}

fn png(path: &std::path::Path, w: u32, h: u32) {
    image::GrayImage::new(w, h).save(path).unwrap();
}

#[test]
fn a_backslash_path_is_read_like_slint_does_and_escapes() {
    // r22-VL-1: Slint treats `\` as a separator, so these leave the theme folder
    let fx = Fx::new();
    for (i, lit) in [
        "..\\\\..\\\\x.png",
        "\\\\etc\\\\x.png",
        "C:\\\\x.png",
        "file:///etc/x.png",
    ]
    .iter()
    .enumerate()
    {
        let d = fx.raw(
            &format!("bs-{i}"),
            "extends = \"base\"",
            &ENTRY_WITH.replace("IMG", lit),
        );
        let a = fx.check(&d);
        assert!(
            has_error(&a, code::ASSET_ESCAPE),
            "{lit}: {:#?}",
            a.report.diagnostics
        );
    }
}

#[test]
fn a_template_with_a_string_in_it_does_not_hide_later_references() {
    // r22-VL-3: the `}` inside the nested string used to close the template and flip the string
    // parity for the rest of the file
    let fx = Fx::new();
    let d = fx.raw(
        "tmpl",
        "extends = \"base\"",
        &ENTRY_WITH.replace("IMG", "ok.png"),
    );
    fx.file(
        &d,
        "x.slint",
        "export component X inherits Rectangle { property <string> t: \"a\\{ f(\"}\") } b\";\n Image { source: @image-url(\"/etc/passwd\"); } }\nexport global Actions { }\n",
    );
    let a = fx.check(&d);
    assert!(
        has_error(&a, code::ASSET_ESCAPE),
        "{:#?}",
        a.report.diagnostics
    );
    assert!(
        has_error(&a, code::WRONG_TYPE),
        "the redeclared global is found too: {:#?}",
        a.report.diagnostics
    );
}

#[test]
fn a_template_in_an_image_path_is_an_error() {
    let fx = Fx::new();
    let d = fx.raw(
        "tmpl2",
        "extends = \"base\"",
        &ENTRY_WITH.replace("IMG", "a\\{1}.png"),
    );
    let a = fx.check(&d);
    assert!(
        has_error(&a, code::ASSET_ESCAPE),
        "{:#?}",
        a.report.diagnostics
    );
}

#[test]
fn an_export_alias_cannot_give_a_contract_name_to_a_copy() {
    // r22-VL-5
    let fx = Fx::new();
    let d = fx.raw(
        "alias",
        "extends = \"base\"",
        &ENTRY_WITH.replace("IMG", "ok.png"),
    );
    fx.file(
        &d,
        "y.slint",
        "global MyActions { callback x(); }\nexport { MyActions as Actions }\n",
    );
    let a = fx.check(&d);
    assert!(
        has_error(&a, code::WRONG_TYPE),
        "{:#?}",
        a.report.diagnostics
    );
    // the shipped re-export is fine
    let d2 = fx.raw(
        "alias-ok",
        "extends = \"base\"",
        &ENTRY_WITH.replace("IMG", "ok.png"),
    );
    fx.file(
        &d2,
        "y.slint",
        "export { Actions as Actions } from \"@lco/api.slint\";\n",
    );
    let a = fx.check(&d2);
    assert!(
        !has_error(&a, code::WRONG_TYPE),
        "{:#?}",
        a.report.diagnostics
    );
}

#[test]
fn a_file_the_child_ships_under_an_inherited_name_is_checked() {
    // r22-VL-4: the child's bg.png shadows the parent's; it was never looked at
    let fx = Fx::new();
    let parent = fx.raw(
        "shadow-par",
        "extends = \"base\"",
        &ENTRY_WITH.replace("IMG", "bg.png"),
    );
    png(&parent.join("bg.png"), 8, 8);
    let kid = fx.child("shadow-kid", "shadow-par");
    std::fs::remove_file(kid.join("theme.slint")).unwrap();
    // a link out of the folder
    std::os::unix::fs::symlink("/etc/hostname", kid.join("bg.png")).unwrap();
    let a = fx.check(&kid);
    assert!(
        has_error(&a, code::ASSET_ESCAPE),
        "{:#?}",
        a.report.diagnostics
    );
    // an oversized one
    std::fs::remove_file(kid.join("bg.png")).unwrap();
    png(&kid.join("bg.png"), 30000, 1);
    let a = fx.check(&kid);
    assert!(
        has_error(&a, code::ASSET_TOO_LARGE),
        "{:#?}",
        a.report.diagnostics
    );
    // a good one passes
    png(&kid.join("bg.png"), 16, 16);
    let a = fx.check(&kid);
    assert!(!has_error(&a, code::ASSET_TOO_LARGE) && !has_error(&a, code::ASSET_ESCAPE));
}

#[test]
fn the_pixel_budget_is_one_for_the_whole_chain() {
    // r22-VL-9: 4 x 35 Mpx over two folders is 140 Mpx; each folder alone is 70
    let fx = Fx::new();
    let par = fx.raw(
        "px-par",
        "extends = \"base\"",
        &ENTRY_WITH.replace("IMG", "a.png"),
    );
    png(&par.join("a.png"), 7000, 5000);
    fx.file(
        &par,
        "m.slint",
        "export component M inherits Rectangle { Image { source: @image-url(\"b.png\"); } }\n",
    );
    png(&par.join("b.png"), 7000, 4999);
    let kid = fx.child("px-kid", "px-par");
    for (f, n) in [("c.png", 5000), ("d.png", 4998)] {
        png(&kid.join(f), 7000, n);
    }
    fx.file(
        &kid,
        "n.slint",
        "export component N inherits Rectangle { Image { source: @image-url(\"c.png\"); } Image { source: @image-url(\"d.png\"); } }\n",
    );
    let a = fx.check(&kid);
    assert!(
        a.report
            .diagnostics
            .iter()
            .any(|d| d.code == code::ASSET_TOO_LARGE && d.message.contains("add up")),
        "{:#?}",
        a.report.diagnostics
    );
}

#[test]
fn the_cache_key_sees_dot_files_link_targets_and_big_file_content() {
    // r22-VL-6
    let fx = Fx::new();
    let d = fx.child("hash2", "base");
    let lib = fx.themes.join("lco");
    let h = || lco_themes::analyze::folder_hash(std::slice::from_ref(&d), &lib, "1");
    let h0 = h();
    std::fs::write(d.join(".note"), "a").unwrap();
    let h1 = h();
    assert_ne!(h0, h1, "a new dot file");
    std::fs::write(d.join(".note"), "b").unwrap();
    assert_ne!(h1, h(), "a changed dot file");
    std::os::unix::fs::symlink("/etc/hostname", d.join("lnk")).unwrap();
    let h2 = h();
    std::fs::remove_file(d.join("lnk")).unwrap();
    std::os::unix::fs::symlink("/etc/passwd", d.join("lnk")).unwrap();
    assert_ne!(h2, h(), "a link with another target");
    // a big file changed in place with its size and mtime put back
    let big = d.join("big.bin");
    std::fs::write(&big, vec![0u8; 400 * 1024]).unwrap();
    let mtime = std::fs::metadata(&big).unwrap().modified().unwrap();
    let h3 = h();
    let mut v = vec![0u8; 400 * 1024];
    v[1000] = 1;
    std::fs::write(&big, v).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&big)
        .unwrap()
        .set_modified(mtime)
        .unwrap();
    assert_ne!(h3, h(), "same size and mtime, other content");
}

#[test]
fn an_svg_that_reads_a_file_is_refused() {
    // r22-VL-7
    let fx = Fx::new();
    let d = fx.raw(
        "svg-bad",
        "extends = \"base\"",
        &ENTRY_WITH.replace("IMG", "bg.svg"),
    );
    std::fs::write(
        d.join("bg.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"4\"><image href=\"/etc/passwd\" width=\"4\" height=\"4\"/></svg>",
    )
    .unwrap();
    let a = fx.check(&d);
    assert!(
        has_error(&a, code::ASSET_ESCAPE),
        "{:#?}",
        a.report.diagnostics
    );
    // an unreferenced icon svg is scanned as well, and a self-contained one passes
    std::fs::write(
        d.join("bg.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"4\" height=\"4\"><defs><linearGradient id=\"g\"/></defs><rect width=\"4\" height=\"4\" fill=\"url(#g)\"/><use xlink:href=\"#g\"/></svg>",
    )
    .unwrap();
    std::fs::write(
        d.join("icon.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><rect style=\"fill:url('file:///etc/x')\"/></svg>",
    )
    .unwrap();
    let a = fx.check(&d);
    assert!(
        has_error(&a, code::ASSET_ESCAPE),
        "{:#?}",
        a.report.diagnostics
    );
    std::fs::remove_file(d.join("icon.svg")).unwrap();
    let a = fx.check(&d);
    assert!(
        !has_error(&a, code::ASSET_ESCAPE),
        "{:#?}",
        a.report.diagnostics
    );
}

#[test]
fn an_experimental_construct_is_refused_in_process_too() {
    // r9-TH-10: `.cargo/config.toml` turns experimental features on for cargo runs; a theme that
    // uses one must fail here as it does in the installed app
    let fx = Fx::new();
    let d = fx.child("exp", "base");
    fx.file(
        &d,
        "screens/home.slint",
        "export component Screen inherits Rectangle { ComponentContainer { } }\n",
    );
    let a = fx.check(&d);
    let msgs: Vec<&str> = a
        .report
        .diagnostics
        .iter()
        .map(|d| d.message.as_str())
        .collect();
    // the broken screen is replaced by the parent's (a warning); it is not compiled with the feature
    assert!(
        msgs.iter().any(|m| m.contains("screens/home.slint failed")),
        "{msgs:?}"
    );
    assert!(
        !msgs.iter().any(|m| m.starts_with("Using experimental")),
        "{msgs:?}"
    );
}

#[test]
fn an_import_through_a_linked_folder_is_refused() {
    // r22-CC-11: the guide says links are never followed; only a linked final file was refused
    let fx = Fx::new();
    let d = fx.child("linkdir", "base");
    std::fs::create_dir_all(d.join("real_parts")).unwrap();
    std::fs::write(
        d.join("real_parts/part.slint"),
        "export component Part inherits Rectangle { }\n",
    )
    .unwrap();
    std::os::unix::fs::symlink(d.join("real_parts"), d.join("parts")).unwrap();
    fx.file(
        &d,
        "screens/home.slint",
        "import { Part } from \"../parts/part.slint\";\nexport component Screen inherits Rectangle { Part { } }\n",
    );
    let a = fx.check(&d);
    let txt = format!("{:?}", a.report.diagnostics);
    assert!(
        txt.contains("symbolic link") || txt.contains("import-escape"),
        "{txt}"
    );
}

#[test]
fn an_svg_that_nests_too_deep_is_refused_and_a_flat_one_with_many_siblings_is_not() {
    let deep = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\">{}<rect/>{}</svg>",
        "<g>".repeat(200),
        "</g>".repeat(200)
    );
    let flat = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\">{}</svg>",
        "<g><rect width=\"1\"/></g>".repeat(500)
    );
    let fx = Fx::new();
    let d = fx.child("svg-deep", "base");
    for (name, body, ok) in [("deep", deep, false), ("flat", flat, true)] {
        std::fs::write(d.join("icon.svg"), &body).unwrap();
        let a = fx.check(&d);
        let has = a.report.errors().any(|e| e.message.contains("nests"));
        assert_eq!(has, !ok, "{name}: {:#?}", a.report.diagnostics);
        // a depth problem is a size problem, not a path escape (r22-VL-7)
        assert!(!has_error(&a, code::ASSET_ESCAPE), "{name}");
        assert_eq!(has_error(&a, code::ASSET_TOO_LARGE), !ok, "{name}");
    }
}

#[test]
fn a_doctype_an_entity_and_a_huge_svg_are_refused_under_the_right_codes() {
    // r22-VL-7: each rule has its own case
    let fx = Fx::new();
    let d = fx.raw(
        "svg-rules",
        "extends = \"base\"",
        &ENTRY_WITH.replace("IMG", "bg.svg"),
    );
    let svg = |body: &str| {
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"4\">{body}</svg>")
    };
    std::fs::write(d.join("bg.svg"), svg("<rect/>")).unwrap();
    let a = fx.check(&d);
    assert!(a.report.ok, "control: {:#?}", a.report.diagnostics);
    // DOCTYPE with an ENTITY
    std::fs::write(
        d.join("bg.svg"),
        format!(
            "<!DOCTYPE svg [<!ENTITY x \"y\">]>{}",
            svg("<text>&x;</text>")
        ),
    )
    .unwrap();
    let a = fx.check(&d);
    assert!(
        has_error(&a, code::ASSET_ESCAPE),
        "{:#?}",
        a.report.diagnostics
    );
    // over 2 MB
    std::fs::write(
        d.join("bg.svg"),
        svg(&format!("<!--{}-->", "x".repeat(2 * 1024 * 1024 + 100))),
    )
    .unwrap();
    let a = fx.check(&d);
    assert!(
        has_error(&a, code::ASSET_TOO_LARGE),
        "{:#?}",
        a.report.diagnostics
    );
    assert!(!has_error(&a, code::ASSET_ESCAPE));
}

#[test]
fn an_svg_with_a_huge_intrinsic_size_is_refused_like_a_huge_png() {
    // r17-TS-4: the header of an SVG is its root element
    let fx = Fx::new();
    let d = fx.raw(
        "svg-size",
        "extends = \"base\"",
        &ENTRY_WITH.replace("IMG", "bg.svg"),
    );
    let cases = [
        ("width=\"100000\" height=\"100000\"", true),
        ("width=\"9000px\" height=\"10\"", true),
        ("viewBox=\"0 0 50000 50000\"", true),
        (
            "width=\"10\" height=\"10\" viewBox=\"0 0 50000 50000\"",
            false,
        ),
        (
            "width=\"100%\" height=\"100%\" viewBox=\"0 0 24 24\"",
            false,
        ),
        ("viewBox=\"0 0 24 24\"", false),
        ("", false),
        // r17-TS-4 refix: physical units are converted, an unknown unit is refused
        ("width=\"100000in\" height=\"1\"", true),
        ("width=\"900000pt\" height=\"1\"", true),
        ("width=\"99999em\" height=\"1\"", true),
        ("width=\"3000mm\" height=\"1\"", true),
        ("width=\"10in\" height=\"10pt\"", false),
        ("width=\"10furlong\" height=\"10\"", true),
        // r17-TS-4 refix 3: attributes are parsed, not searched for
        (
            "id=\"a width='1' height='1'\" width=\"100000\" height=\"100000\"",
            true,
        ),
        ("width=\"&#49;00000\" height=\"&#x31;00000\"", true),
        ("width=\"&bogus;1\" height=\"1\"", true),
        ("id=\"width='100000'\" width=\"4\" height=\"4\"", false),
        ("width=\"&#49;0\" height=\"1&#48;\"", false),
    ];
    for (attrs, bad) in cases {
        std::fs::write(
            d.join("bg.svg"),
            format!("<svg xmlns=\"http://www.w3.org/2000/svg\" {attrs}><rect/></svg>"),
        )
        .unwrap();
        let a = fx.check(&d);
        assert_eq!(
            has_error(&a, code::ASSET_TOO_LARGE),
            bad,
            "{attrs}: {:#?}",
            a.report.diagnostics
        );
    }
}

#[test]
fn an_svg_size_cannot_hide_behind_a_comment_padding_or_a_declaration() {
    // r17-TS-4 refix: the real root counts, wherever it starts
    let fx = Fx::new();
    let d = fx.raw(
        "svg-size-hide",
        "extends = \"base\"",
        &ENTRY_WITH.replace("IMG", "bg.svg"),
    );
    let root = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100000\" height=\"100000\"><rect/></svg>";
    let small = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"4\"><rect/></svg>";
    let cases = [
        (
            format!("<!-- <svg width=\"1\" height=\"1\"> -->{root}"),
            true,
        ),
        (format!("<!--{}-->{root}", "x".repeat(70 * 1024)), true),
        (format!("<?xml version=\"1.0\"?>\n<!-- c -->\n{root}"), true),
        (format!("<?xml version=\"1.0\"?><!DOCTYPE svg>{root}"), true),
        (format!("<!--{}-->{small}", "x".repeat(70 * 1024)), false),
        (
            format!("<!-- <svg width=\"100000\" height=\"100000\"> -->{small}"),
            false,
        ),
    ];
    for (body, bad) in cases {
        std::fs::write(d.join("bg.svg"), &body).unwrap();
        let a = fx.check(&d);
        assert_eq!(
            has_error(&a, code::ASSET_TOO_LARGE),
            bad,
            "{}: {:#?}",
            &body[..body.len().min(80)],
            a.report.diagnostics
        );
    }
}

#[test]
fn a_theme_that_cannot_be_created_or_focused_has_its_own_error_codes() {
    // r9-TC-7: both codes were only ever produced by the host-path tests
    let fx = Fx::new();
    let d = fx.child("inst-ok", "base");
    lco_themes::analyze::test_fail_create(true);
    let a = fx.check(&d);
    lco_themes::analyze::test_fail_create(false);
    assert!(
        has_error(&a, code::INSTANTIATE_FAILED),
        "{:#?}",
        a.report.diagnostics
    );
    assert!(!a.report.ok);
    lco_themes::analyze::test_fail_focus(true);
    let a = fx.check(&d);
    lco_themes::analyze::test_fail_focus(false);
    assert!(
        has_error(&a, code::FOCUS_FAILED),
        "{:#?}",
        a.report.diagnostics
    );
    assert!(!a.report.ok);
    let ok = fx.check(&fx.child("inst-ok2", "base"));
    assert!(ok.report.ok, "{:#?}", ok.report.diagnostics);
}
