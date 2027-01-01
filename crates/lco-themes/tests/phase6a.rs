//! The `theme_*` tests of docs/phase6a-spec.md section 5 (host part): `lco-theme check` on `[sounds]`
//! and `[audio]`, the look-id lint over every crate, the conformance check `ambient-endless`, the API
//! 1.4 golden theme and the mock's `Motion.idle`.
mod common;
use common::*;
use lco_themes::analyze::{CheckOptions, analyze, api_gate};
use lco_themes::diag::{Level, code};
use lco_themes::discovery::ThemeRoots;
use lco_themes::headless;
use lco_themes::members;
use lco_themes::mock::{MockCase, MockFlags, MockRig};
use slint_interpreter::Value;
use std::path::{Path, PathBuf};

fn audio_data(name: &str) -> PathBuf {
    repo().join("crates/lco-audio/tests/data").join(name)
}

// ---------------------------------------------------------------- theme_check_audio

/// A user theme `id` extending the fixture base with `toml` appended to its manifest and the
/// files `(rel, source file in crates/lco-audio/tests/data, "text" or "cut")` copied in ("cut": an mp3 that
/// ends inside its first frames, whose decoder panics).
fn audio_theme(fx: &Fx, id: &str, toml: &str, files: &[(&str, &str)]) -> PathBuf {
    let d = fx.child(id, "base");
    let t = std::fs::read_to_string(d.join("theme.toml")).unwrap();
    fx.file(&d, "theme.toml", &format!("{t}{toml}"));
    for (rel, from) in files {
        let p = d.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        if *from == "text" {
            std::fs::write(&p, "not a sound\n").unwrap();
        } else if *from == "cut" {
            let whole = std::fs::read(audio_data("tone.mp3")).unwrap();
            std::fs::write(&p, &whole[..300]).unwrap();
        } else if from.is_empty() {
            std::fs::create_dir_all(&p).unwrap();
        } else {
            std::fs::copy(audio_data(from), &p).unwrap();
        }
    }
    d
}

const GOOD_TOML: &str = r#"
[sounds]
move = "sounds/move.ogg"
open = "sounds/open.wav"
close = "sounds/close.flac"
accept = "sounds/accept.mp3"

[audio]
ui_synth = "pop"
fade_in_ms = 800
fade_out_ms = 400

[audio.music]
default = "music"
home = "music/home.flac"
library = "lib.mp3"
splash = ""
"#;

const GOOD_FILES: &[(&str, &str)] = &[
    ("sounds/move.ogg", "tone.ogg"),
    ("sounds/open.wav", "tone.wav"),
    ("sounds/close.flac", "tone.flac"),
    ("sounds/accept.mp3", "tone.mp3"),
    ("music/a.ogg", "long.ogg"),
    ("music/home.flac", "tone.flac"),
    ("lib.mp3", "tone.mp3"),
];

fn audio_codes(a: &lco_themes::analyze::Analysis) -> Vec<(String, Level, String)> {
    a.report
        .diagnostics
        .iter()
        .filter(|d| {
            d.code.starts_with("audio-")
                || d.code == code::SOUND_LONG
                || d.code == code::ASSET_ESCAPE
                || d.code == code::MANIFEST_INVALID
        })
        .map(|d| (d.code.clone(), d.level, d.message.clone()))
        .collect()
}

#[test]
fn theme_check_audio() {
    let fx = Fx::new();
    // a theme with a music entry, a music folder and sounds in the four formats passes, with no
    // audio diagnostic at all
    let good = audio_theme(&fx, "sound-good", GOOD_TOML, GOOD_FILES);
    let a = fx.check(&good);
    assert!(a.report.ok, "{:#?}", a.report.diagnostics);
    assert_eq!(audio_codes(&a), vec![], "the good theme");
    let m = a.manifest.as_ref().unwrap();
    assert_eq!(m.sounds.len(), 4);
    assert_eq!(m.audio.music.len(), 4);
    assert_eq!(m.audio.ui_synth.as_deref(), Some("pop"));

    // each bad variant: (what, manifest change, extra files, code, level)
    type Case = (
        &'static str,
        (&'static str, &'static str),
        &'static [(&'static str, &'static str)],
        &'static str,
        Level,
    );
    let cases: &[Case] = &[
        (
            "a missing sound",
            ("sounds/move.ogg", "sounds/nope.ogg"),
            &[],
            code::AUDIO_MISSING,
            Level::Error,
        ),
        (
            "an opus sound",
            ("sounds/move.ogg", "sounds/move.opus"),
            &[("sounds/move.opus", "tone.opus")],
            code::AUDIO_FORMAT,
            Level::Error,
        ),
        (
            "opus inside an .ogg file",
            ("sounds/move.ogg", "sounds/opus.ogg"),
            &[("sounds/opus.ogg", "tone-opus.ogg")],
            code::AUDIO_FORMAT,
            Level::Error,
        ),
        (
            "a text file named .ogg",
            ("sounds/move.ogg", "sounds/text.ogg"),
            &[("sounds/text.ogg", "text")],
            code::AUDIO_FORMAT,
            Level::Error,
        ),
        (
            "a cut-off mp3 as a sound",
            ("sounds/accept.mp3", "sounds/cut.mp3"),
            &[("sounds/cut.mp3", "cut")],
            code::AUDIO_FORMAT,
            Level::Error,
        ),
        (
            "a cut-off mp3 in the music folder",
            ("ui_synth", "ui_synth"),
            &[("music/b.mp3", "cut")],
            code::AUDIO_FORMAT,
            Level::Error,
        ),
        (
            "a 5 s UI sound",
            ("sounds/move.ogg", "sounds/long.ogg"),
            &[("sounds/long.ogg", "long.ogg")],
            code::SOUND_LONG,
            Level::Warning,
        ),
        (
            "a music key that is not a route",
            ("home = ", "homepage = "),
            &[],
            code::AUDIO_ROUTE,
            Level::Error,
        ),
        (
            "a place on a page that is not a route",
            ("home = ", "\"homepage/primary\" = "),
            &[],
            code::AUDIO_ROUTE,
            Level::Error,
        ),
        (
            "a place nobody knows",
            ("home = ", "\"home/nowhere\" = "),
            &[],
            code::AUDIO_ROUTE,
            Level::Warning,
        ),
        (
            "an unknown synth preset",
            ("ui_synth = \"pop\"", "ui_synth = \"beep\""),
            &[],
            code::MANIFEST_INVALID,
            Level::Error,
        ),
        (
            "a missing music file",
            ("lib.mp3", "gone.mp3"),
            &[],
            code::AUDIO_MISSING,
            Level::Error,
        ),
        (
            "an opus song in the music folder",
            ("ui_synth", "ui_synth"),
            &[("music/b.opus", "tone.opus")],
            code::AUDIO_FORMAT,
            Level::Error,
        ),
        (
            "a music folder with no songs",
            ("default = \"music\"", "default = \"empty\""),
            &[("empty", "")],
            code::AUDIO_MISSING,
            Level::Error,
        ),
        (
            "a sound outside the theme folder",
            ("sounds/move.ogg", "../sound-good/sounds/move.ogg"),
            &[],
            // the schema's no-`..` pattern refuses it before the file is looked at
            code::MANIFEST_INVALID,
            Level::Error,
        ),
    ];
    for (i, (what, (from, to), extra, want, level)) in cases.iter().enumerate() {
        assert!(GOOD_TOML.contains(from), "{what}: the case edits nothing");
        let toml = GOOD_TOML.replacen(from, to, 1);
        let files: Vec<(&str, &str)> = GOOD_FILES.iter().chain(extra.iter()).copied().collect();
        let d = audio_theme(&fx, &format!("sound-bad{i}"), &toml, &files);
        let a = fx.check(&d);
        let got = audio_codes(&a);
        assert!(
            got.iter().any(|(c, l, _)| c == want && l == level),
            "{what}: want {want} ({level:?}), got {got:#?}"
        );
        // an error fails the check; the long-sound warning does not
        assert_eq!(a.report.ok, *level == Level::Warning, "{what}: {got:#?}");
        // and the diagnostic points at theme.toml
        let d = a.report.first(want).unwrap();
        assert_eq!(d.file, "theme.toml", "{what}: {d}");
    }
}

/// Review p6a-rv-safety-6: a theme's own sounds and music are inside its folder however the folder is
/// written (`check .` as an author runs it), and `pack` lets it through too.
#[test]
fn theme_check_audio_finds_the_sounds_of_a_relative_path() {
    let fx = Fx::new();
    let good = audio_theme(&fx, "sound-good", GOOD_TOML, GOOD_FILES);
    let deep = good.join("sounds/deep");
    std::fs::create_dir_all(&deep).unwrap();
    std::os::unix::fs::symlink(&good, fx.tmp.path().join("link")).unwrap();
    let run = |cwd: &Path, args: &[&str]| {
        let out = cli()
            .current_dir(cwd)
            .args(args)
            .arg("--builtin")
            .arg(&fx.themes)
            .arg("--user")
            .arg(&fx.user)
            .arg("--config")
            .arg(&fx.config)
            .output()
            .unwrap();
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        (out.status.success(), said)
    };
    let sounds = good.join("sounds");
    let cases: &[(&Path, &str)] = &[
        (&good, "."),
        (&good, "./"),
        (&good, "../sound-good"),
        (&sounds, ".."),
        (&deep, "../.."),
        (&fx.user, "sound-good"),
        (&fx.user, "./sound-good"),
        (&fx.user, "sound-good/../sound-good/"),
        (fx.tmp.path(), "link"),
        (Path::new("/"), good.to_str().unwrap()),
    ];
    for (cwd, dir) in cases {
        let (ok, said) = run(cwd, &["check", dir, "--quick"]);
        assert!(ok, "check {dir} in {}: {said}", cwd.display());
    }
    let (ok, said) = run(&good, &["pack", ".", "-o", "../good.lcotheme"]);
    assert!(
        ok && fx.user.join("good.lcotheme").is_file(),
        "pack .: {said}"
    );
    // a link that leaves the folder is still an escape, for every way to write it
    let out = fx.tmp.path().join("tone.wav");
    std::fs::copy(audio_data("tone.wav"), &out).unwrap();
    std::fs::remove_file(good.join("sounds/open.wav")).unwrap();
    std::os::unix::fs::symlink(&out, good.join("sounds/open.wav")).unwrap();
    for (cwd, dir) in cases {
        let (ok, said) = run(cwd, &["check", dir, "--quick"]);
        assert!(
            !ok && said.contains(code::ASSET_ESCAPE) && said.contains("sounds/open.wav"),
            "check {dir} in {}: {said}",
            cwd.display()
        );
    }
}

/// Review p6a-rv-safety-6: a theme plays the sounds of the themes it extends, so they are checked with it,
/// under the id of the theme they belong to. The parents' music is not the theme's: it is not looked at.
#[test]
fn theme_check_audio_looks_at_the_parents_sounds() {
    const SOUNDS: &str = "\n[sounds]\nmove = \"link.wav\"\naccept = \"gone.wav\"\nopen = \"notes.txt\"\nclose = \"long.ogg\"\n";
    let fx = Fx::new();
    let par = audio_theme(
        &fx,
        "par",
        SOUNDS,
        &[("notes.txt", "text"), ("long.ogg", "long.ogg")],
    );
    let out = fx.tmp.path().join("tone.wav");
    std::fs::copy(audio_data("tone.wav"), &out).unwrap();
    std::os::unix::fs::symlink(&out, par.join("link.wav")).unwrap();
    let want = [
        (code::ASSET_ESCAPE, "link.wav", Level::Error),
        (code::AUDIO_FORMAT, "notes.txt", Level::Error),
        (code::AUDIO_MISSING, "gone.wav", Level::Error),
        (code::SOUND_LONG, "long.ogg", Level::Warning),
    ];
    // the theme itself, a theme that extends it, and one that extends that one
    let kid = fx.child("kid", "par");
    let grandkid = fx.child("grandkid", "kid");
    for dir in [&par, &kid, &grandkid] {
        let a = fx.check(dir);
        assert!(!a.report.ok, "{}", dir.display());
        for (c, file, level) in want {
            let d: Vec<_> = a
                .report
                .diagnostics
                .iter()
                .filter(|d| d.code == c)
                .collect();
            assert_eq!(d.len(), 1, "{} {c}: {d:#?}", dir.display());
            assert_eq!(d[0].theme_id, "par");
            assert_eq!(d[0].level, level);
            assert!(d[0].message.contains(file), "{}", d[0]);
            assert_eq!(d[0].file, "theme.toml");
            assert!(d[0].line > 1, "{}", d[0]);
        }
    }
    // a parent whose sounds are fine: nothing is said of them; its broken music is its own
    audio_theme(
        &fx,
        "par2",
        "\n[sounds]\nmove = \"move.wav\"\n\n[audio.music]\ndefault = \"gone\"\n",
        &[("move.wav", "tone.wav")],
    );
    let a = fx.check(&fx.child("kid2", "par2"));
    assert!(a.report.ok, "{:#?}", a.report.diagnostics);
    assert_eq!(audio_codes(&a), vec![]);
    assert!(!fx.check(&fx.user_dir("par2")).report.ok);
}

// ---------------------------------------------------------------- theme_no_look_id_in_rust

/// The ids of the shipped looks and of the phase 3 console themes: no Rust source may name one (a
/// theme is chosen by its manifest, never by an id in the engine).
const LOOK_IDS: [&str; 8] = [
    "handheld",
    "orbit",
    "flow",
    "silver-blades",
    "switch",
    "ps5",
    "ps4",
    "xbox360",
];

/// Lines that hold one of the words for another reason: (file under the workspace root, the
/// trimmed line). None today: `reader.rs` matched SDL's gamepad type names with "switch" until the
/// host's merge, which matches them by "nintendo" (every SDL Nintendo type name has it).
const ALLOWED: &[(&str, &str)] = &[
    // an on/off row of the setup wizard, in the words of its test output
    (
        "crates/lco-setup/src/ui/runner.rs",
        "Item::Switch(s) => json!({\"id\": s.id, \"switch\": s.on, \"name\": s.name, \"why\": s.why}),",
    ),
];

fn rs_files(p: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(p) else {
        return;
    };
    let mut es: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    es.sort();
    for p in es {
        if p.is_dir() {
            rs_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// The code of a Rust file with strings, char literals and comments left out: each char with its
/// 0-based line. Enough to match brackets and find attributes; not a full lexer.
fn code_chars(text: &str) -> Vec<(char, usize)> {
    let cs: Vec<char> = text.chars().collect();
    let mut out = vec![];
    let (mut i, mut line) = (0, 0);
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    // step over `cs[i]`, counting lines
    let skip = |i: &mut usize, line: &mut usize| {
        if cs[*i] == '\n' {
            *line += 1;
        }
        *i += 1;
    };
    while i < cs.len() {
        let c = cs[i];
        let next = cs.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < cs.len() && cs[i] != '\n' {
                skip(&mut i, &mut line);
            }
        } else if c == '/' && next == Some('*') {
            let mut depth = 0;
            while i < cs.len() {
                if cs[i] == '/' && cs.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if cs[i] == '*' && cs.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    skip(&mut i, &mut line);
                }
            }
        } else if c == 'r'
            && (i == 0 || !ident(cs[i - 1]) || (cs[i - 1] == 'b' && (i < 2 || !ident(cs[i - 2]))))
            && matches!(next, Some('"') | Some('#'))
            && cs[i + 1..].iter().find(|&&x| x != '#') == Some(&'"')
        {
            // a raw string: r"..", r#".."#
            i += 1;
            let mut hashes = 0;
            while cs[i] == '#' {
                hashes += 1;
                i += 1;
            }
            i += 1;
            while i < cs.len() {
                if cs[i] == '"' && (1..=hashes).all(|k| cs.get(i + k) == Some(&'#')) {
                    i += 1 + hashes;
                    break;
                }
                skip(&mut i, &mut line);
            }
        } else if c == '"' {
            i += 1;
            while i < cs.len() && cs[i] != '"' {
                if cs[i] == '\\' {
                    i += 1;
                }
                if i < cs.len() {
                    skip(&mut i, &mut line);
                }
            }
            i += 1;
        } else if c == '\'' && next == Some('\\') {
            // an escaped char literal: '\n', '\'', '\u{7b}'
            i += 2;
            while i < cs.len() && cs[i] != '\'' {
                i += 1;
            }
            i += 1;
        } else if c == '\'' && cs.get(i + 2) == Some(&'\'') {
            // a one-char literal ('{'); a lifetime ('a) has no closing quote there
            i += 3;
        } else {
            out.push((c, line));
            skip(&mut i, &mut line);
        }
    }
    out
}

/// Which lines of a Rust file are test code: every item a `#[cfg(test)]` gates (the attribute, the
/// attributes after it and the item up to its closing brace or semicolon, at any indent), or the
/// whole file under `#![cfg(test)]`. Production code after a gated item is read.
fn test_lines(text: &str) -> Vec<bool> {
    let n = text.lines().count();
    let code = code_chars(text);
    let at = |i: usize, pat: &str| {
        pat.chars()
            .enumerate()
            .all(|(k, p)| code.get(i + k).is_some_and(|c| c.0 == p))
    };
    if (0..code.len()).any(|i| at(i, "#![cfg(test)]")) {
        return vec![true; n];
    }
    let mut test = vec![false; n];
    let pat = "#[cfg(test)]";
    let mut i = 0;
    while i < code.len() {
        if !at(i, pat) {
            i += 1;
            continue;
        }
        let first = code[i].1;
        let mut last = code.last().map_or(first, |c| c.1);
        let mut depth = 0i32;
        i += pat.chars().count();
        while i < code.len() {
            let (c, l) = code[i];
            i += 1;
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' => depth -= 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        last = l;
                        break;
                    }
                }
                ';' if depth == 0 => {
                    last = l;
                    break;
                }
                _ => {}
            }
        }
        for t in test.iter_mut().take(last + 1).skip(first) {
            *t = true;
        }
    }
    test
}

/// Every look-id string literal in `<root>/crates/*/src/**/*.rs` outside test code (a file named
/// `tests.rs` or `*_tests.rs`, or an item a `#[cfg(test)]` gates: see [`test_lines`]), as
/// `file:line: "id"`.
fn look_id_literals(root: &Path) -> Vec<String> {
    let mut found = vec![];
    let mut crates: Vec<PathBuf> = std::fs::read_dir(root.join("crates"))
        .unwrap()
        .flatten()
        .map(|e| e.path().join("src"))
        .filter(|p| p.is_dir())
        .collect();
    crates.sort();
    for src in crates {
        let mut files = vec![];
        rs_files(&src, &mut files);
        for f in files {
            let name = f.file_name().unwrap().to_string_lossy().to_string();
            if name == "tests.rs" || name.ends_with("_tests.rs") {
                continue;
            }
            let rel = f.strip_prefix(root).unwrap().to_string_lossy().to_string();
            let text = std::fs::read_to_string(&f).unwrap();
            let test = test_lines(&text);
            for (n, line) in text.lines().enumerate() {
                if test[n] {
                    continue;
                }
                for id in LOOK_IDS {
                    let lit = format!("\"{id}\"");
                    if line.contains(&lit)
                        && !ALLOWED
                            .iter()
                            .any(|(af, al)| *af == rel && line.trim() == *al)
                    {
                        found.push(format!("{rel}:{}: {lit}", n + 1));
                    }
                }
            }
        }
    }
    found
}

#[test]
fn theme_no_look_id_in_rust() {
    let hits = look_id_literals(&repo());
    assert!(
        hits.is_empty(),
        "Rust sources name a look or console theme (choose themes by manifest, not by id): {hits:#?}"
    );
    // the scan reads every crate: a planted literal of each id is found, in a nested module too
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let plant = |rel: &str, text: &str| {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    let mut want = vec![];
    for (i, id) in LOOK_IDS.iter().enumerate() {
        let rel = format!("crates/c{i}/src/deep/m.rs");
        plant(&rel, &format!("fn f() {{\n    let t = \"{id}\";\n}}\n"));
        want.push(format!("{rel}:2: \"{id}\""));
    }
    // no line is allowed since the host merge (ALLOWED is empty): the line reader.rs once had is
    // found in its own file as anywhere else
    plant(
        "crates/lco-input/src/reader.rs",
        "    } else if t.contains(\"nintendo\")\n        || t.contains(\"switch\")\n",
    );
    want.push("crates/lco-input/src/reader.rs:2: \"switch\"".into());
    plant(
        "crates/other/src/lib.rs",
        "        || t.contains(\"switch\")\n",
    );
    want.push("crates/other/src/lib.rs:1: \"switch\"".into());
    // test code is not read: tests/, *_tests.rs and the tail after #[cfg(test)]
    plant("crates/t/tests/look.rs", "const L: &str = \"orbit\";\n");
    plant("crates/t/src/hub_tests.rs", "const L: &str = \"flow\";\n");
    plant(
        "crates/t/src/lib.rs",
        "pub fn a() {}\n#[cfg(test)]\nmod t { const L: &str = \"ps5\"; }\n",
    );
    // only the item a #[cfg(test)] gates is skipped (a one-line module, a test-only fn with braces in
    // its strings, chars and comments, an indented one, one with a lifetime and a raw string); the
    // production code after each is read
    plant(
        "crates/g/src/main.rs",
        "#[cfg(test)] mod nested_guard;\nfn a() { let t = \"handheld\"; }\n",
    );
    want.push("crates/g/src/main.rs:2: \"handheld\"".into());
    plant(
        "crates/g/src/app.rs",
        concat!(
            "#[cfg(test)]\n",
            "#[allow(dead_code)]\n",
            "fn helper() -> [u8; 2] {\n",
            "    let s = \"{\"; // }\n",
            "    let c = '{';\n",
            "    /* } */\n",
            "    let o = \"orbit\";\n",
            "    [1, 2]\n",
            "}\n",
            "fn prod() { let t = \"flow\"; }\n",
            "impl X {\n",
            "    #[cfg(test)]\n",
            "    const T: [&str; 1] = [\"ps4\"];\n",
            "    fn p(&self) -> &str { \"xbox360\" }\n",
            "    #[cfg(test)]\n",
            "    fn t<'a>(&'a self) -> &'a str { let _ = r#\"}\"#; \"switch\" }\n",
            "}\n",
            "const LATE: &str = \"silver-blades\";\n",
        ),
    );
    want.push("crates/g/src/app.rs:10: \"flow\"".into());
    want.push("crates/g/src/app.rs:14: \"xbox360\"".into());
    want.push("crates/g/src/app.rs:18: \"silver-blades\"".into());
    // a file whose inner attribute gates all of it is test code
    plant(
        "crates/g/src/fx.rs",
        "#![cfg(test)]\nconst L: &str = \"ps5\";\n",
    );
    want.sort();
    let mut got = look_id_literals(root);
    got.sort();
    assert_eq!(got, want);
}

// ---------------------------------------------------------------- theme_conformance_ambient_stops

// ---------------------------------------------------------------- theme_api14_golden

#[test]
fn theme_api14_golden() {
    headless::init();
    let tmp = tempfile::tempdir().unwrap();
    let themes = {
        let dst = tmp.path().join("themes");
        copy_dir(&themes(), &dst);
        dst
    };
    let roots = ThemeRoots::new(vec![themes.clone()]);
    let a = analyze(
        &roots,
        &themes.join("_golden-api14"),
        &CheckOptions {
            instantiate: true,
            ..Default::default()
        },
    );
    assert!(a.report.ok, "{:#?}", a.report.diagnostics);
    assert_eq!(a.manifest.as_ref().unwrap().api_version(), (1, 4));
    assert_eq!(
        (lco_themes::vocab::API_MAJOR, lco_themes::vocab::API_MINOR),
        (1, 64)
    );
    // its generated block reads the two 1.4 members
    let src = std::fs::read_to_string(themes.join("_golden-api14/theme.slint")).unwrap();
    assert!(src.contains("G_Motion.idle") && src.contains("G_Params.aspect"));

    // a 1.4 theme is refused by a 1.3 app, and the older minors load on 1.4
    assert_eq!(api_gate((1, 4), (1, 3)), Some(code::API_MINOR_NEWER));
    assert_eq!(api_gate((1, 4), (1, 4)), None);
    for old in 0..4 {
        assert_eq!(api_gate((1, old), (1, 4)), None);
    }
    assert_eq!(api_gate((2, 0), (1, 4)), Some(code::API_MAJOR));

    // every member of the older members lists is still in api.slint, and 1.4 added its two
    let api = std::fs::read_to_string(themes.join("lco/api.slint")).unwrap();
    let now = members::surface(&api);
    assert!(now.contains("prop Motion.idle: bool"), "Motion.idle");
    assert!(now.contains("prop Params.aspect: float"), "Params.aspect");
    let lists = [
        "_golden-api1/members-1.0.txt",
        "_golden-api11/members-1.1.txt",
        "_golden-api12/members-1.2.txt",
        "_golden-api13/members-1.3.txt",
    ];
    for l in lists {
        let old = members::read_list(&std::fs::read_to_string(themes.join(l)).unwrap());
        assert!(old.len() > 500, "{l} is short: {}", old.len());
        let gone: Vec<&String> = old.difference(&now).collect();
        assert!(
            gone.is_empty(),
            "{l}: members gone from api.slint: {gone:#?}"
        );
    }
    // the 1.3 list has 1.3's two members and neither of 1.4's
    let l13 = members::read_list(
        &std::fs::read_to_string(themes.join("_golden-api13/members-1.3.txt")).unwrap(),
    );
    assert!(l13.contains("prop Library.selected-section-index: int"));
    assert!(!l13.contains("prop Motion.idle: bool") && !l13.contains("prop Params.aspect: float"));
    // negative controls: a retyped 1.2 member and a removed 1.3 member are found gone
    let broken = api.replacen(
        "in property <bool> reduced: false;",
        "in property <int> reduced: 0;",
        1,
    );
    assert_ne!(broken, api, "the control edits nothing");
    let old = members::read_list(
        &std::fs::read_to_string(themes.join("_golden-api12/members-1.2.txt")).unwrap(),
    );
    let gone: Vec<String> = old
        .difference(&members::surface(&broken))
        .cloned()
        .collect();
    assert_eq!(gone, vec!["prop Motion.reduced: bool".to_string()]);
    let broken = api.replacen(
        "in property <int> selected-in-section",
        "in property <int> selected-in-group",
        1,
    );
    assert_ne!(broken, api, "the 1.3 control edits nothing");
    let gone: Vec<String> = l13
        .difference(&members::surface(&broken))
        .cloned()
        .collect();
    assert_eq!(
        gone,
        vec!["prop Library.selected-in-section: int".to_string()]
    );
}

// ---------------------------------------------------------------- theme_mock_idle_flag

#[test]
fn theme_mock_idle_flag() {
    let fx = Fx::new();
    let d = fx.themes.join("idler");
    fx.file(&d, "theme.toml", "id = \"idler\"\nname = \"idler\"\nversion = \"1.0.0\"\napi = \"1.4\"\nentry = \"theme.slint\"\nextends = \"base\"\n\n[design]\naspects = [\"16:9\", \"21:9\"]\n\n[screens]\nimplemented = [\"home\"]\n");
    fx.file(&d, "theme.slint", &entry_src("idler"));
    fx.file(
        &d,
        "screens/home.slint",
        "import { Nav, Motion, Params } from \"@lco/api.slint\";\nexport component Screen inherits Rectangle {\n    width: 100%; height: 100%;\n    public function lco-focus() { fs.focus(); }\n    fs := FocusScope { }\n    Text { accessible-label: \"State: \" + (Motion.idle ? \"idle\" : \"busy\"); text: Motion.idle ? \"idle\" : \"busy\"; }\n}\n",
    );
    let rig = MockRig::open(&fx.themes, "idler", MockCase::Normal).unwrap();
    rig.app.set_route("home", "none");
    MockRig::settle();
    let idle = |r: &MockRig| r.inst.get_global_property("Motion", "idle").unwrap();
    assert_eq!(idle(&rig), Value::Bool(false));
    assert_eq!(rig.labelled("State: busy").len(), 1);
    rig.idle(true);
    assert_eq!(idle(&rig), Value::Bool(true));
    assert_eq!(rig.labelled("State: idle").len(), 1, "the theme draws it");
    rig.idle(false);
    assert_eq!(idle(&rig), Value::Bool(false));
    // `lco-theme dev --flag idle`: the flag parses and reaches the instance through set_flags, the
    // way the dev command hands its flags to the mock
    let mut f = MockFlags::default();
    f.set("idle").unwrap();
    assert!(f.idle);
    rig.app.set_flags(f);
    MockRig::settle();
    assert_eq!(idle(&rig), Value::Bool(true));
    rig.app.set_flags(MockFlags::default());
    MockRig::settle();
    assert_eq!(idle(&rig), Value::Bool(false));
    // and Params.aspect is the declared ratio nearest the window (1280x720: 16:9)
    let aspect = |r: &MockRig| match r.inst.get_global_property("Params", "aspect").unwrap() {
        Value::Number(n) => n,
        v => panic!("{v:?}"),
    };
    assert!((aspect(&rig) - 16.0 / 9.0).abs() < 1e-3, "{}", aspect(&rig));
    rig.app.set_screen(2560, 1080);
    rig.app.refresh();
    assert!((aspect(&rig) - 21.0 / 9.0).abs() < 1e-3, "{}", aspect(&rig));
}
