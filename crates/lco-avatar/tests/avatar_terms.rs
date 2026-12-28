//! No file name and no text in this crate, in its assets or in its scripts names a games console or
//! its maker.
use std::path::{Path, PathBuf};

/// the words, in halves, so that this file does not hold them itself
fn words() -> Vec<String> {
    [
        ("x", "box"),
        ("x ", "box"),
        ("micro", "soft"),
        ("kin", "ect"),
        ("play", "station"),
        ("nin", "tendo"),
        ("so", "ny"),
        ("se", "ga"),
        ("dream", "cast"),
        ("game", "cube"),
        ("gamer", "score"),
        ("gamer", "tag"),
        ("gamer", "pic"),
        ("n", "xe"),
        ("w", "ii"),
        ("m", "ii"),
    ]
    .map(|(a, b)| format!("{a}{b}"))
    .to_vec()
}

/// the first of the words that stands in a text, as a part of a word or, if it is short, as a whole
/// one
fn found(text: &str) -> Option<String> {
    let t = text.to_lowercase();
    words().into_iter().find(|w| {
        let whole = w.len() <= 4;
        t.match_indices(w.as_str()).any(|(i, m)| {
            let edge = |c: Option<char>| !c.is_some_and(|c| c.is_alphabetic());
            !whole || edge(t[..i].chars().next_back()) && edge(t[i + m.len()..].chars().next())
        })
    })
}

fn files(d: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        match p.is_dir() {
            // what a build leaves behind (the figure's own .gitignore names these) is no script
            true if p.file_name().is_some_and(|n| {
                [
                    "target",
                    "__pycache__",
                    "cache",
                    "home",
                    "build",
                    "tex",
                    "stills",
                    "sheets",
                ]
                .iter()
                .any(|x| n == *x)
            }) => {}
            true => files(&p, out),
            false => out.push(p),
        }
    }
}

/// what a person could read in a file
fn text(p: &Path) -> String {
    let d = std::fs::read(p).expect("a file that is there");
    if d.starts_with(b"glTF") {
        // the numbers behind the JSON are no text
        let n = u32::from_le_bytes(d[12..16].try_into().expect("four bytes")) as usize;
        return String::from_utf8_lossy(&d[20..20 + n]).into_owned();
    }
    String::from_utf8_lossy(&d).into_owned()
}

#[test]
fn avatar_terms() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut list = vec![];
    files(here, &mut list);
    let scripts = here.join("../../scripts/avatar");
    files(&scripts, &mut list);
    assert!(
        list.len() > 40
            && list
                .iter()
                .any(|p| p.extension().is_some_and(|x| x == "glb"))
            // the scripts that build the figure come with the theme's own phase; without their folder there is nothing to read
            && (!scripts.is_dir()
                || list
                    .iter()
                    .any(|p| p.extension().is_some_and(|x| x == "py"))),
        "{}",
        list.len()
    );
    for p in list {
        let name = p
            .strip_prefix(here)
            .or_else(|_| p.strip_prefix(&scripts))
            .unwrap_or(&p);
        assert_eq!(
            found(&name.to_string_lossy()),
            None,
            "the name {}",
            name.display()
        );
        assert_eq!(found(&text(&p)), None, "in {}", name.display());
    }
}

#[test]
fn avatar_terms_are_found() {
    for (a, b) in [
        ("X", "box 360"),
        ("the X ", "box"),
        ("a Micro", "soft file"),
        ("KIN", "ECT"),
        ("(w", "ii)"),
        ("m", "ii-like"),
        ("n", "xe_row"),
    ] {
        assert!(found(&format!("{a}{b}")).is_some(), "{a}{b}");
    }
    for s in [
        "a box",
        "extbox",
        "the console",
        "minimii",
        "wiith",
        "skinny sonya",
        "segaholic",
        "anxeity",
    ] {
        assert_eq!(found(s), None, "{s}");
    }
}

/// what stands in the crate's words for the user: sentences, labels
#[test]
fn avatar_terms_sentences() {
    let all: Vec<&str> = lco_avatar::refused::Refused::ALL
        .iter()
        .map(|r| r.sentence())
        .collect();
    assert!(all.iter().all(|s| found(s).is_none()));
    let rows = lco_avatar::builtin::rows();
    for r in &rows.rows {
        assert_eq!(found(&r.label), None);
        for c in &r.choices {
            assert_eq!(found(&c.label), None);
            assert!(
                !c.label.is_empty() && c.label.chars().count() <= 24,
                "{}",
                c.label
            );
        }
    }
}
