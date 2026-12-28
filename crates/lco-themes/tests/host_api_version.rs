//! Every host that gives `Lco.api-minor` a value takes it from `vocab::API_MINOR`: a number written into a
//! host (the NXE host said 5 and the overlay said 8 while the file said 8 and 9) would make a theme see
//! another API than the one the app implements. The test reads the sources of every crate of the workspace
//! and fails for each call that sets `api-minor` without naming the constant (the whole call is read, so a call that
//! rustfmt split over several lines is seen too), and for a
//! shipped file (`api.slint` default, the library header, NXE's `theme.toml`) that says another number.
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// The statements of `src` that give `"api-minor"` a value (a call of `set`, `put`, `sg` or
/// `set_global_property`, however many lines rustfmt made of it) without `API_MINOR` inside the
/// call: a number, or the major constant, would do for it. The whole call is read, not a line.
fn sets_it_by_hand(src: &str) -> Vec<String> {
    let text: String = src.chars().filter(|c| !c.is_whitespace()).collect();
    let b = text.as_bytes();
    let key = "\"api-minor\"";
    let mut bad = Vec::new();
    for (at, _) in text.match_indices(key) {
        // back to the `(` of the call this argument is in
        let (mut depth, mut open) = (0i32, None);
        for i in (0..at).rev() {
            match b[i] {
                b')' => depth += 1,
                b'(' if depth == 0 => {
                    open = Some(i);
                    break;
                }
                b'(' => depth -= 1,
                b';' | b'{' | b'}' if depth == 0 => break,
                _ => {}
            }
        }
        let Some(open) = open else { continue };
        let name: String = text[..open]
            .chars()
            .rev()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        if !matches!(name.as_str(), "set" | "put" | "sg" | "set_global_property") {
            continue;
        }
        // forward to its `)`
        let mut depth = 0i32;
        let mut close = text.len();
        for (i, c) in text.bytes().enumerate().skip(open) {
            match c {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = i + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        let call = &text[open..close];
        if !call.contains("API_MINOR") {
            bad.push(format!("{name}{call}"));
        }
    }
    bad
}

#[test]
fn the_scan_reads_the_whole_call_and_flags_a_number_or_the_major_constant() {
    // the overlay's form: rustfmt put the call on several lines
    let wrong = "set(\n    ui,\n    \"Lco\",\n    \"api-minor\",\n    num(5.0),\n);";
    let major = "set(ui, \"Lco\", \"api-minor\", num(vocab::API_MAJOR as f64));";
    let right = "set(\n    ui,\n    \"Lco\",\n    \"api-minor\",\n    num(lco_themes::vocab::API_MINOR as f64),\n);";
    let line = "self.put(\"Lco\", \"api-minor\", n(5.0));";
    let other = "inst.get_global_property(\"Lco\", \"api-minor\").unwrap();";
    assert_eq!(sets_it_by_hand(wrong).len(), 1);
    assert_eq!(sets_it_by_hand(major).len(), 1);
    assert_eq!(sets_it_by_hand(line).len(), 1);
    assert!(sets_it_by_hand(right).is_empty());
    assert!(sets_it_by_hand(other).is_empty());
    // the call before it is not read as part of it
    let two = format!("{right}\n{wrong}");
    assert_eq!(sets_it_by_hand(&two).len(), 1);
}

/// The widgets of the library take their style through `st`; its default is the one of the library
/// before NXE's copy was merged in (`WDefaults.dracula`), not the theme's tokens (`Style.st`).
#[test]
fn every_widget_defaults_its_style_to_the_library_one() {
    let lib = root().join("themes/lco");
    let mut seen = 0;
    for e in std::fs::read_dir(&lib).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !(name.starts_with("widgets-") || name == "glyphs.slint") {
            continue;
        }
        for (i, l) in std::fs::read_to_string(e.path())
            .unwrap()
            .lines()
            .enumerate()
        {
            if l.trim_start().starts_with("in property <WStyle> st:") {
                seen += 1;
                assert!(
                    l.trim() == "in property <WStyle> st: WDefaults.dracula;",
                    "{name}:{}: the default of `st` is not WDefaults.dracula: {}",
                    i + 1,
                    l.trim()
                );
            }
        }
    }
    assert!(seen > 30, "found only {seen} widget styles");
}

#[test]
fn hosts_set_the_api_version_from_vocab_and_the_files_agree() {
    let mut files = Vec::new();
    for c in std::fs::read_dir(root().join("crates")).unwrap().flatten() {
        rust_files(&c.path().join("src"), &mut files);
    }
    assert!(files.len() > 100, "found only {} sources", files.len());
    let mut bad = Vec::new();
    for f in &files {
        for b in sets_it_by_hand(&std::fs::read_to_string(f).unwrap()) {
            bad.push(format!("{}: {b}", f.display()));
        }
    }
    assert!(
        bad.is_empty(),
        "a host sets the API version by hand:\n{}",
        bad.join("\n")
    );

    let (maj, min) = (lco_themes::vocab::API_MAJOR, lco_themes::vocab::API_MINOR);
    let api = std::fs::read_to_string(root().join("themes/lco/api.slint")).unwrap();
    assert!(
        api.contains(&format!("in property <int> api-minor: {min};")),
        "api.slint: Lco.api-minor is not {min}"
    );
    assert!(
        api.contains(&format!("in property <int> api-major: {maj};")),
        "api.slint: Lco.api-major is not {maj}"
    );
    assert!(
        api.lines()
            .next()
            .unwrap()
            .contains(&format!("{maj}.{min}")),
        "api.slint: the header does not name {maj}.{min}"
    );
    // NXE ships in the app and says which API it was written for: the one the app implements
    let toml = std::fs::read_to_string(root().join("nxe/nxe/theme.toml")).unwrap();
    assert!(
        toml.lines()
            .any(|l| l.trim() == format!("api = \"{maj}.{min}\"")),
        "nxe/nxe/theme.toml does not say api = \"{maj}.{min}\""
    );
    // and its library is the one library of the app: a link, not a second copy
    let lib = root().join("nxe/lib/lco");
    assert!(
        std::fs::symlink_metadata(&lib)
            .unwrap()
            .file_type()
            .is_symlink(),
        "nxe/lib/lco must be a symlink to themes/lco"
    );
    assert_eq!(
        std::fs::canonicalize(&lib).unwrap(),
        std::fs::canonicalize(root().join("themes/lco")).unwrap()
    );
}
