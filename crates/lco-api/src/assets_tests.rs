use super::*;

fn write_png(path: &Path, w: u32, h: u32) {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([200, 10, 10, 255]));
    img.save(path).unwrap();
}

#[test]
fn slot_names_are_confined() {
    for ok in ["logo", "bg/home", "a-b_c.d"] {
        assert!(safe_slot(ok), "{ok}");
    }
    for bad in [
        "",
        "/etc/passwd",
        "../x",
        "a/../../x",
        ".hidden",
        "a\\b",
        "a b",
        "x/./y/..",
    ] {
        assert!(!safe_slot(bad), "{bad}");
    }
}

#[test]
fn lookup_order_user_assets_win_then_theme_then_placeholder() {
    let t = tempfile::tempdir().unwrap();
    let user = t.path().join("user");
    let theme = t.path().join("theme");
    std::fs::create_dir_all(&user).unwrap();
    std::fs::create_dir_all(&theme).unwrap();
    write_png(&theme.join("logo.png"), 10, 10);
    write_png(&theme.join("only-theme.png"), 8, 8);
    write_png(&user.join("logo.png"), 20, 20);
    let a = FsAssets::new(vec![user, theme], vec![]);
    assert_eq!(a.asset("logo").size().width, 20);
    assert_eq!(a.asset("only-theme").size().width, 8);
    assert_eq!(a.asset("missing").size().width, 16, "placeholder");
}

#[test]
fn assets_for_a_theme_chain_read_user_art_then_the_theme_then_its_parent() {
    let t = tempfile::tempdir().unwrap();
    let (user, child, base) = (
        t.path().join("ua"),
        t.path().join("child"),
        t.path().join("base"),
    );
    for d in [
        user.join("child"),
        child.join("assets"),
        base.join("assets"),
        base.join("icons"),
    ] {
        std::fs::create_dir_all(d).unwrap();
    }
    write_png(&user.join("child/bg.png"), 30, 30);
    write_png(&child.join("assets/bg.png"), 20, 20);
    write_png(&child.join("assets/logo.png"), 12, 12);
    write_png(&base.join("assets/logo.png"), 11, 11);
    write_png(&base.join("assets/only-base.png"), 9, 9);
    write_png(&base.join("icons/play.png"), 7, 7);
    let a = assets_for(Some(&user), "child", &[child.clone(), base.clone()], None);
    assert_eq!(a.asset("bg").size().width, 30, "the user's art wins");
    assert_eq!(
        a.asset("logo").size().width,
        12,
        "the theme before its parent"
    );
    assert_eq!(
        a.asset("only-base").size().width,
        9,
        "the parent fills the gaps"
    );
    assert_eq!(a.icon("play").size().width, 7);
    assert_eq!(a.asset("nothing").size().width, 16, "placeholder");
    // a theme id cannot point the user folder anywhere else
    let evil = assets_for(Some(&user), "../child", &[child, base], None);
    assert_eq!(
        evil.asset("bg").size().width,
        20,
        "the ../ id never reaches a user folder"
    );
}

#[test]
fn a_corrupt_user_file_falls_through_to_the_valid_theme_file() {
    let t = tempfile::tempdir().unwrap();
    let user = t.path().join("user");
    let theme = t.path().join("theme");
    std::fs::create_dir_all(&user).unwrap();
    std::fs::create_dir_all(&theme).unwrap();
    std::fs::write(user.join("logo.png"), b"not a png").unwrap();
    write_png(&theme.join("logo.png"), 10, 10);
    let a = FsAssets::new(vec![user.clone(), theme.clone()], vec![]);
    assert_eq!(
        a.asset("logo").size().width,
        10,
        "theme file, not the checkerboard"
    );
    // the same folder: a corrupt .png does not hide a valid .jpg of the same slot
    image::RgbImage::from_pixel(7, 7, image::Rgb([9, 9, 9]))
        .save(theme.join("bg.jpg"))
        .unwrap();
    std::fs::write(theme.join("bg.png"), b"junk").unwrap();
    assert_eq!(a.asset("bg").size().width, 7);
    // all corrupt: placeholder
    std::fs::write(user.join("x.png"), b"junk").unwrap();
    assert_eq!(a.asset("x").size().width, 16);
}

#[test]
fn escapes_return_the_placeholder_not_the_file() {
    let t = tempfile::tempdir().unwrap();
    let theme = t.path().join("theme");
    std::fs::create_dir_all(&theme).unwrap();
    write_png(&t.path().join("secret.png"), 33, 33);
    let a = FsAssets::new(vec![theme.clone()], vec![]);
    assert_eq!(a.asset("../secret").size().width, 16);
    assert_eq!(a.asset("/etc/hostname").size().width, 16);
    // a symlink inside the theme pointing out is refused too
    std::os::unix::fs::symlink(t.path().join("secret.png"), theme.join("link.png")).unwrap();
    assert_eq!(a.asset("link").size().width, 16);
}

#[test]
fn icons_use_their_own_folders_and_results_are_cached() {
    let t = tempfile::tempdir().unwrap();
    let icons = t.path().join("icons");
    std::fs::create_dir_all(&icons).unwrap();
    write_png(&icons.join("play.png"), 12, 12);
    let a = FsAssets::new(vec![], vec![icons.clone()]);
    assert_eq!(a.icon("play").size().width, 12);
    std::fs::remove_file(icons.join("play.png")).unwrap();
    assert_eq!(a.icon("play").size().width, 12, "served from the cache");
    a.clear();
    assert_eq!(a.icon("play").size().width, 16);
}

#[test]
fn a_source_icon_is_the_lutris_emblem_or_nothing() {
    let t = tempfile::tempdir().unwrap();
    let (icons, emblems) = (t.path().join("icons"), t.path().join("symbolic"));
    std::fs::create_dir_all(&icons).unwrap();
    std::fs::create_dir_all(&emblems).unwrap();
    std::fs::write(
        emblems.join("wine-symbolic.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><rect width="24" height="24"/></svg>"#,
    )
    .unwrap();
    write_png(&icons.join("source-steam.png"), 12, 12);
    let a = FsAssets::new(vec![], vec![icons]).with_emblems(Some(emblems));
    assert_eq!(a.icon("source-wine").size().width, 24, "Lutris' emblem");
    assert_eq!(
        a.icon("source-steam").size().width,
        12,
        "the theme's own wins"
    );
    assert_eq!(a.icon("source-dosbox").size().width, 0, "none: empty");
    assert_eq!(a.icon("source-../x").size().width, 0);
    assert_eq!(
        a.icon("nothing").size().width,
        16,
        "other names keep the placeholder"
    );
}
