use super::*;

/// A made-up data folder of icons, gone when dropped.
struct Fake(PathBuf);

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Fake {
    fn new(test: &str) -> Self {
        let d = std::env::temp_dir().join(format!("lco-icons-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("a scratch folder");
        Fake(d)
    }
    fn write(&self, file: &str, text: &str) -> PathBuf {
        let f = self.0.join(file);
        std::fs::create_dir_all(f.parent().expect("a parent")).expect("folders");
        std::fs::write(&f, text).expect("a file");
        f
    }
    fn theme(&self, name: &str, inherits: &str, sizes: &[(&str, u32)]) {
        let folders: Vec<&str> = sizes.iter().map(|s| s.0).collect();
        let mut t = format!(
            "[Icon Theme]\nName={name}\nInherits={inherits}\nDirectories={}\n",
            folders.join(",")
        );
        for (folder, size) in sizes {
            t += &format!("\n[{folder}]\nSize={size}\n");
        }
        self.write(&format!("icons/{name}/index.theme"), &t);
    }
    fn dirs(&self) -> Dirs {
        Dirs {
            icons: vec![self.0.join("icons")],
            pixmaps: vec![self.0.join("pixmaps")],
        }
    }
}

const APPS: &[(&str, u32)] = &[("48x48/apps", 48), ("scalable/apps", 64)];

#[test]
fn the_theme_comes_before_its_parent_and_the_parent_before_hicolor() {
    let f = Fake::new("order");
    f.theme("mine", "base", APPS);
    f.theme("base", "", APPS);
    f.theme("hicolor", "", APPS);
    let hi = f.write("icons/hicolor/scalable/apps/spotify.svg", "h");
    let find_it = |f: &Fake| find(&f.dirs(), Some("mine"), &["spotify", "spotify-client"]);
    assert_eq!(find_it(&f), Some(hi));
    let base = f.write("icons/base/48x48/apps/spotify-client.png", "b");
    assert_eq!(find_it(&f), Some(base), "a later name of an earlier theme");
    let own = f.write("icons/mine/48x48/apps/spotify.png", "m");
    assert_eq!(find_it(&f), Some(own));
}

#[test]
fn a_vector_picture_wins_and_else_the_size_nearest_to_256_from_above() {
    let f = Fake::new("size");
    f.theme(
        "hicolor",
        "",
        &[
            ("48/apps", 48),
            ("128/apps", 128),
            ("256/apps", 256),
            ("512/apps", 512),
            ("scalable/apps", 64),
        ],
    );
    let find_it = || find(&f.dirs(), None, &["brave"]);
    let small = f.write("icons/hicolor/48/apps/brave.png", "");
    assert_eq!(find_it(), Some(small));
    let near = f.write("icons/hicolor/128/apps/brave.png", "");
    assert_eq!(find_it(), Some(near));
    let big = f.write("icons/hicolor/512/apps/brave.png", "");
    assert_eq!(find_it(), Some(big));
    let right = f.write("icons/hicolor/256/apps/brave.png", "");
    assert_eq!(find_it(), Some(right));
    let vector = f.write("icons/hicolor/scalable/apps/brave.svg", "");
    assert_eq!(find_it(), Some(vector));
}

#[test]
fn a_theme_without_an_index_is_passed_over() {
    let f = Fake::new("noindex");
    f.write("icons/mine/scalable/apps/youtube.svg", "");
    f.theme("hicolor", "", APPS);
    let hi = f.write("icons/hicolor/scalable/apps/youtube.svg", "");
    assert_eq!(find(&f.dirs(), Some("mine"), &["youtube"]), Some(hi));
}

#[test]
fn a_folder_and_a_broken_link_are_no_pictures() {
    let f = Fake::new("broken");
    f.theme("hicolor", "", APPS);
    std::fs::create_dir_all(f.0.join("icons/hicolor/scalable/apps/youtube.svg")).expect("folder");
    std::fs::create_dir_all(f.0.join("icons/hicolor/48x48/apps")).expect("folder");
    std::os::unix::fs::symlink(
        f.0.join("nowhere"),
        f.0.join("icons/hicolor/48x48/apps/youtube.png"),
    )
    .expect("link");
    assert_eq!(find(&f.dirs(), None, &["youtube"]), None);
    let pix = f.write("pixmaps/youtube.png", "");
    assert_eq!(find(&f.dirs(), None, &["youtube"]), Some(pix));
}

#[test]
fn no_icons_at_all_and_themes_that_inherit_each_other() {
    let f = Fake::new("none");
    assert_eq!(find(&f.dirs(), Some("mine"), &["spotify"]), None);
    f.theme("mine", "base,hicolor", APPS);
    f.theme("base", "mine", APPS);
    assert_eq!(find(&f.dirs(), Some("mine"), &["spotify"]), None);
    assert_eq!(find(&f.dirs(), Some("mine"), &[]), None);
    assert_eq!(find(&Dirs::default(), None, &["spotify"]), None);
}

#[test]
fn a_parents_parent_comes_before_the_next_parent() {
    let f = Fake::new("depth");
    f.theme("mine", "a,b", APPS);
    f.theme("a", "c", APPS);
    f.theme("b", "", APPS);
    f.theme("c", "", APPS);
    f.write("icons/b/scalable/apps/spotify.svg", "");
    let grand = f.write("icons/c/scalable/apps/spotify.svg", "");
    assert_eq!(find(&f.dirs(), Some("mine"), &["spotify"]), Some(grand));
}

#[test]
fn a_folder_of_a_theme_never_leads_out_of_it_and_a_shut_file_is_passed_over() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fake::new("out");
    let away = f.write("away/spotify.svg", "");
    let absolute = away
        .parent()
        .expect("a folder")
        .to_string_lossy()
        .into_owned();
    f.theme(
        "hicolor",
        "",
        &[
            ("../../away", 64),
            (&absolute, 64),
            ("48x48/apps", 48),
            ("scalable/apps", 64),
        ],
    );
    assert_eq!(find(&f.dirs(), None, &["spotify"]), None);
    let shut = f.write("icons/hicolor/scalable/apps/spotify.svg", "");
    let open = f.write("icons/hicolor/48x48/apps/spotify.png", "");
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o000)).expect("shut");
    // root opens it all the same
    if std::fs::File::open(&shut).is_err() {
        assert_eq!(find(&f.dirs(), None, &["spotify"]), Some(open));
    }
}

#[test]
fn the_chosen_theme_is_what_kde_has_set() {
    let f = Fake::new("kde");
    assert_eq!(chosen_theme(&f.0), None);
    f.write("kdedefaults/kdeglobals", "[Icons]\nTheme=breeze\n");
    assert_eq!(chosen_theme(&f.0).as_deref(), Some("breeze"));
    f.write("kdeglobals", "[General]\nx=1\n[Icons]\nTheme=candy-icons\n");
    assert_eq!(chosen_theme(&f.0).as_deref(), Some("candy-icons"));
}

#[test]
fn the_folders_of_a_session() {
    let d = dirs(Path::new("/h"), None, Some("/a:relative:/b"));
    assert_eq!(d.icons[0], Path::new("/h/.local/share/icons"));
    assert_eq!(d.icons[1], Path::new("/h/.icons"));
    assert_eq!(d.icons[2], Path::new("/a/icons"));
    assert_eq!(d.icons[3], Path::new("/b/icons"));
    assert_eq!(d.icons.len(), 6);
    assert!(d.pixmaps.contains(&PathBuf::from("/usr/share/pixmaps")));
    assert!(names("app:youtube").iter().all(|n| !n.contains("music")));
    assert!(names("page:gallery").is_empty());
}

/// What this computer has, printed: `cargo test -p lco-core app_icons -- --ignored --nocapture`.
#[test]
#[ignore]
fn what_this_computer_has() {
    let home = PathBuf::from(std::env::var("HOME").expect("HOME"));
    let var = |k: &str| std::env::var(k).ok();
    let config = var("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from);
    let started = std::time::Instant::now();
    let theme = chosen_theme(&config);
    let d = dirs(
        &home,
        var("XDG_DATA_HOME").as_deref(),
        var("XDG_DATA_DIRS").as_deref(),
    );
    for id in ["app:browser", "app:youtube", "spotify"] {
        println!(
            "{id}: {:?}",
            find(&d, theme.as_deref(), names(id))
                .map(|p| p.to_string_lossy().replace(&*home.to_string_lossy(), "~"))
        );
    }
    println!("theme {theme:?}, {:?}", started.elapsed());
}
