//! What lies in `vendor/` is what its lists say, and does what it is there for (phase nxe1, contract step vendor;
//! `vendor/README.md`). No network, nothing from `~/.cargo`.

use i_slint_backend_testing::{TestingBackend, TestingBackendOptions};
use lco_themes::headless::{self, Shown};
use lco_themes::loader::{self, LoaderCtx};
use sha2::{Digest, Sha256};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize};
use slint_interpreter::{ComponentInstance, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

fn vendor() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../vendor")
        .canonicalize()
        .expect("vendor/")
}

/// A thread keeps the headless platform it got first; the tests here need three kinds of it.
fn on_its_own_thread(test: fn()) {
    if let Err(e) = std::thread::spawn(test).join() {
        std::panic::resume_unwind(e);
    }
}

// ---------------------------------------------------------------- the files

type Sums = BTreeMap<String, String>;

fn sum(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `<sha256>  <path>` lines; lines that start with `#` are the head.
fn list(file: &Path) -> Sums {
    let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let (s, p) = l
                .split_once("  ")
                .unwrap_or_else(|| panic!("{}: {l}", file.display()));
            assert_eq!(s.len(), 64, "{}: {l}", file.display());
            (p.to_string(), s.to_string())
        })
        .collect()
}

/// Every file under `dir` with its content; a symbolic link or a special file is a problem, not a file.
fn files(dir: &Path, rel: &str, out: &mut BTreeMap<String, Vec<u8>>, bad: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        bad.push(format!("missing: {rel}/"));
        return;
    };
    for e in entries.flatten() {
        let name = format!("{rel}/{}", e.file_name().to_string_lossy());
        let kind = e.file_type().unwrap();
        if kind.is_dir() {
            files(&e.path(), &name, out, bad);
        } else if kind.is_file() {
            out.insert(name, std::fs::read(e.path()).unwrap());
        } else {
            bad.push(format!("no plain file: {name}"));
        }
    }
}

fn compare(want: &Sums, got: &BTreeMap<String, Vec<u8>>, bad: &mut Vec<String>) {
    for (p, s) in want {
        match got.get(p) {
            None => bad.push(format!("missing: {p}")),
            Some(bytes) if sum(bytes) != *s => bad.push(format!("changed: {p}")),
            _ => {}
        }
    }
    for p in got.keys().filter(|p| !want.contains_key(*p)) {
        bad.push(format!("not in the list: {p}"));
    }
}

const SLINT: [&str; 4] = [
    "i-slint-core",
    "i-slint-compiler",
    "i-slint-renderer-skia",
    "slint-interpreter",
];

/// The files a patch changes.
fn patched(patch: &str) -> Vec<&str> {
    patch
        .lines()
        .filter_map(|l| l.strip_prefix("+++ b/"))
        .collect()
}

/// What is wrong with a `vendor/`: its Slint crates, with the patch taken out of them again, must be the release.
fn slint_problems(vendor: &Path) -> Vec<String> {
    let (mut bad, mut got) = (vec![], BTreeMap::new());
    let want = list(&vendor.join("slint.sha256"));
    for e in std::fs::read_dir(vendor.join("slint")).unwrap().flatten() {
        if !SLINT.contains(&&*e.file_name().to_string_lossy()) {
            bad.push(format!("not in the list: {}", e.file_name().display()));
        }
    }
    for c in SLINT {
        files(&vendor.join("slint").join(c), c, &mut got, &mut bad);
    }
    // only the patched files go into the temporary folder: the others are looked at where they are
    let patch = std::fs::read_to_string(vendor.join("slint.patch")).unwrap();
    let patched = patched(&patch);
    assert!(patched.len() >= 29, "slint.patch changes {patched:?} only");
    let tmp = tempfile::tempdir().unwrap();
    for p in &patched {
        let Some(bytes) = got.get(*p) else {
            bad.push(format!("missing: {p}"));
            return bad;
        };
        let to = tmp.path().join(p);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(to, bytes).unwrap();
    }
    let out = Command::new("patch")
        .args([
            "-R",
            "-p1",
            "--force",
            "--fuzz=0",
            "--no-backup-if-mismatch",
        ])
        .args(["--reject-file=-", "-i"])
        .arg(vendor.join("slint.patch"))
        .current_dir(tmp.path())
        .output()
        .expect("the program `patch` (package patch) is needed for this test");
    if !out.status.success() {
        let said = String::from_utf8_lossy(&out.stdout);
        let failed: Vec<&str> = said.lines().filter(|l| l.contains("FAILED")).collect();
        bad.push(format!("slint.patch cannot be taken out again: {failed:?}"));
    }
    for p in &patched {
        match std::fs::read(tmp.path().join(p)) {
            Ok(bytes) => {
                got.insert(p.to_string(), bytes);
            }
            Err(_) => bad.push(format!("missing without the patch: {p}")),
        }
    }
    compare(&want, &got, &mut bad);
    bad
}

/// A small copy of what is checked, to break it: the patched files and a few others, with a list of just these.
fn copy_slint(to: &Path, others: &[&str]) {
    let patch = std::fs::read_to_string(vendor().join("slint.patch")).unwrap();
    let keep = |p: &str| others.contains(&p) || patched(&patch).contains(&p);
    let mut text = String::new();
    for (p, s) in list(&vendor().join("slint.sha256")) {
        if keep(&p) {
            let file = to.join("slint").join(&p);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::copy(vendor().join("slint").join(&p), file).unwrap();
            text += &format!("{s}  {p}\n");
        }
    }
    std::fs::write(to.join("slint.patch"), patch).unwrap();
    std::fs::write(to.join("slint.sha256"), text).unwrap();
}

/// vendor/slint is the release with vendor/slint.patch and nothing else, and a change of one line is found.
#[test]
fn vendor_is_patch_of_release() {
    assert!(list(&vendor().join("slint.sha256")).len() > 500);
    assert_eq!(slint_problems(&vendor()), Vec::<String>::new());

    let lib = "i-slint-core/lib.rs";
    let logo = "i-slint-compiler/widgets/common/MadeWithSlint-logo-dark.svg";
    let licence = "i-slint-core/LICENSES/GPL-3.0-only.txt";
    let tmp = tempfile::tempdir().unwrap();
    copy_slint(tmp.path(), &[lib, logo, licence]);
    assert_eq!(slint_problems(tmp.path()), Vec::<String>::new(), "the copy");
    let edit = |file: &str, from: &str, to: &str| {
        let p = tmp.path().join(file);
        let before = std::fs::read_to_string(&p).unwrap();
        assert!(before.contains(from), "{file} has no {from:?}");
        std::fs::write(&p, before.replacen(from, to, 1)).unwrap();
        let bad = slint_problems(tmp.path());
        std::fs::write(&p, before).unwrap();
        bad
    };
    // a file the patch does not touch
    let bad = edit(&format!("slint/{lib}"), "#![", "#! [");
    assert_eq!(bad, [format!("changed: {lib}")]);
    // a line of a patched file that is not in the patch
    let copyright = "// Copyright © SixtyFPS GmbH <info@slint.dev>";
    let bad = edit("slint/i-slint-core/lengths.rs", copyright, "// Copyright");
    assert_eq!(bad, ["changed: i-slint-core/lengths.rs"]);
    // a line the patch brought
    let bad = edit("slint/i-slint-core/lengths.rs", "1. / 16384.", "1. / 8192.");
    assert!(
        bad.iter().any(|b| b.contains("cannot be taken out again"))
            && bad.contains(&"changed: i-slint-core/lengths.rs".to_string()),
        "{bad:?}"
    );
    // a line less in the patch itself
    let bad = edit("slint.patch", "+        / 1e6\n", "");
    assert!(
        bad.contains(&"changed: i-slint-core/animations.rs".to_string()),
        "{bad:?}"
    );
    // a picture that must stay as it is (CC-BY-ND-4.0)
    let bad = edit(&format!("slint/{logo}"), "<svg", "<svg ");
    assert_eq!(bad, [format!("changed: {logo}")]);
    // a licence that is gone, a link in place of it, a file more, a crate more
    let file = tmp.path().join("slint").join(licence);
    let text = std::fs::read(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert_eq!(slint_problems(tmp.path()), [format!("missing: {licence}")]);
    std::os::unix::fs::symlink(tmp.path().join("slint.patch"), &file).unwrap();
    assert_eq!(
        slint_problems(tmp.path()),
        [
            format!("no plain file: {licence}"),
            format!("missing: {licence}")
        ]
    );
    std::fs::remove_file(&file).unwrap();
    std::fs::write(&file, text).unwrap();
    let extra = tmp.path().join("slint/i-slint-core/extra.rs");
    std::fs::write(&extra, "").unwrap();
    assert_eq!(
        slint_problems(tmp.path()),
        ["not in the list: i-slint-core/extra.rs"]
    );
    std::fs::remove_file(extra).unwrap();
    std::fs::create_dir(tmp.path().join("slint/i-slint-common")).unwrap();
    assert_eq!(
        slint_problems(tmp.path()),
        ["not in the list: i-slint-common"]
    );
}

/// name of the crate, its licence files
const FIGURE: [(&str, &[&str]); 6] = [
    ("gltf", &["LICENSE-MIT", "LICENSE-APACHE"]),
    ("gltf-json", &["LICENSE-MIT", "LICENSE-APACHE"]),
    ("gltf-derive", &["LICENSE-MIT", "LICENSE-APACHE"]),
    ("glam", &["LICENSE-MIT", "LICENSE-APACHE", "ATTRIBUTION.md"]),
    ("byteorder", &["COPYING", "LICENSE-MIT", "UNLICENSE"]),
    ("inflections", &["LICENSE"]),
];

fn figure_problems(vendor: &Path, want: &Sums, crates: &[&str]) -> Vec<String> {
    let (mut bad, mut got) = (vec![], BTreeMap::new());
    for (name, licences) in FIGURE.iter().filter(|(n, _)| crates.contains(n)) {
        files(&vendor.join(name), name, &mut got, &mut bad);
        for l in *licences {
            if got
                .get(&format!("{name}/{l}"))
                .is_none_or(|b| b.len() < 100)
            {
                bad.push(format!("no licence: {name}/{l}"));
            }
        }
    }
    let of = |p: &String| crates.iter().any(|c| p.starts_with(&format!("{c}/")));
    let want: Sums = want.clone().into_iter().filter(|(p, _)| of(p)).collect();
    compare(&want, &got, &mut bad);
    bad
}

/// The six crates that read figures are as listed, with their licences, and a change of one byte is found.
#[test]
fn vendor_figure_crates_sums() {
    let want = list(&vendor().join("figure-crates.sha256"));
    let all = FIGURE.map(|(n, _)| n);
    assert!(
        want.keys()
            .all(|p| all.iter().any(|c| p.starts_with(&format!("{c}/")))),
        "the list has a file of another crate"
    );
    assert!(want.len() > 280);
    assert_eq!(
        figure_problems(&vendor(), &want, &all),
        Vec::<String>::new()
    );

    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("inflections/src");
    std::fs::create_dir_all(&dir).unwrap();
    for f in ["LICENSE", "Cargo.toml", "src/lib.rs"] {
        let of = |root: &Path| root.join("inflections").join(f);
        std::fs::copy(of(&vendor()), of(tmp.path())).unwrap();
    }
    for e in std::fs::read_dir(vendor().join("inflections/src")).unwrap() {
        let e = e.unwrap();
        std::fs::copy(e.path(), dir.join(e.file_name())).unwrap();
    }
    let broken = || figure_problems(tmp.path(), &want, &["inflections"]);
    assert_eq!(broken(), Vec::<String>::new(), "the copy");
    let lib = dir.join("lib.rs");
    let text = std::fs::read_to_string(&lib).unwrap();
    std::fs::write(&lib, format!("{text} ")).unwrap();
    assert_eq!(broken(), ["changed: inflections/src/lib.rs"]);
    std::fs::write(&lib, text).unwrap();
    std::fs::remove_file(tmp.path().join("inflections/LICENSE")).unwrap();
    assert_eq!(
        broken(),
        [
            "no licence: inflections/LICENSE",
            "missing: inflections/LICENSE"
        ]
    );
}

/// The figure crates are built from vendor/ (offline, as every build is) and read a figure's file: gltf (with
/// gltf-json, gltf-derive, byteorder and inflections under it) a GLB of one triangle, glam its place.
#[test]
fn vendor_figure_crates_read_a_glb() {
    let mut json = r#"{"asset":{"version":"2.0"},"extensionsUsed":["KHR_materials_unlit"],
        "buffers":[{"byteLength":36}],"bufferViews":[{"buffer":0,"byteLength":36}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],
        "materials":[{"name":"skin","extensions":{"KHR_materials_unlit":{}}}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0},"material":0}],"extras":{"targetNames":["smile"]}}],
        "nodes":[{"name":"head","mesh":0,"translation":[2,0,0],"rotation":[0,0,0.7071068,0.7071068]}],
        "scenes":[{"nodes":[0]}],"scene":0}"#
        .to_string();
    while !json.len().is_multiple_of(4) {
        json.push(' ');
    }
    let points = [[0f32, 0., 0.], [1., 0., 0.], [0., 1., 0.]];
    let bin: Vec<u8> = points
        .iter()
        .flatten()
        .flat_map(|f| f.to_le_bytes())
        .collect();
    let mut glb = b"glTF".to_vec();
    for n in [
        2,
        (12 + 8 + json.len() + 8 + bin.len()) as u32,
        json.len() as u32,
    ] {
        glb.extend(n.to_le_bytes());
    }
    glb.extend(b"JSON");
    glb.extend(json.as_bytes());
    glb.extend((bin.len() as u32).to_le_bytes());
    glb.extend(b"BIN\0");
    glb.extend(&bin);

    let file = gltf::Gltf::from_slice(&glb).expect("a GLB of one triangle");
    assert_eq!(file.blob.as_deref(), Some(&bin[..]));
    let node = file.document.nodes().next().unwrap();
    assert_eq!(node.name(), Some("head"));
    let mesh = node.mesh().unwrap();
    let extras = mesh.extras().as_ref().map(|e| e.get()).unwrap_or_default();
    assert!(extras.contains("smile"), "{extras:?}");
    let part = mesh.primitives().next().unwrap();
    assert_eq!(part.get(&gltf::Semantic::Positions).unwrap().count(), 3);
    assert!(part.material().unlit());
    let place = glam::Mat4::from_cols_array_2d(&node.transform().matrix());
    let moved = place.transform_point3(glam::Vec3::from_array(points[1]));
    assert!(moved.distance(glam::vec3(2., 1., 0.)) < 1e-5, "{moved}");
    // a damaged one is an error, not a panic
    assert!(gltf::Gltf::from_slice(&glb[..glb.len() - 8]).is_err());
}

// ---------------------------------------------------------------- the scripts that make the files

fn write(file: PathBuf, text: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

fn read(file: PathBuf) -> String {
    std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
}

/// Run a program: whether it was content, and what it said.
fn run(program: &str, args: &[&str]) -> (bool, String) {
    let out = Command::new(program).args(args).output().unwrap();
    let said = [out.stdout, out.stderr].concat();
    (
        out.status.success(),
        String::from_utf8_lossy(&said).into_owned(),
    )
}

/// A copy of a script of the repository in a folder of its own: it works on the `vendor/` beside its `scripts/`.
fn script_in(root: &Path, name: &str) -> String {
    let text = read(vendor().join("../scripts").join(name));
    let file = root.join("scripts").join(name);
    write(file.clone(), &text);
    file.to_str().unwrap().to_string()
}

/// scripts/vendor-slint.sh on a small made-up release: take it with the patch on top, check it, write the patch again
/// after a change by hand; another release file and a patch that does not fit are refused.
#[test]
fn vendor_slint_script() {
    let tmp = tempfile::tempdir().unwrap();
    let at = |p: &str| tmp.path().join(p);
    let file = script_in(tmp.path(), "vendor-slint.sh");
    let sh = |args: &[&str]| run("bash", &[&[file.as_str()][..], args].concat());
    let cache = at("cache").to_str().unwrap().to_string();
    let release = |name: &str, code: &str| {
        let dir = format!("{name}-9.9.9");
        for (f, text) in [
            ("lib.rs", code),
            ("LICENSES/GPL-3.0-only.txt", "the licence"),
            ("tests/a.rs", "left out"),
            ("Cargo.lock", "left out"),
        ] {
            write(at("made").join(&dir).join(f), text);
        }
        std::fs::create_dir_all(at("cache")).unwrap();
        let to = format!("{cache}/{dir}.crate");
        let from = at("made");
        let (ok, said) = run("tar", &["-czf", &to, "-C", from.to_str().unwrap(), &dir]);
        assert!(ok, "{said}");
    };
    let code = "fn zero() {}\nfn one() {}\nfn two() {}\n";
    for c in SLINT {
        release(c, code);
    }
    let head = "Why it is there.\n\n";
    let hunk = "@@ -1,3 +1,3 @@\n fn zero() {}\n-fn one() {}\n+fn ours() {}\n fn two() {}\n";
    let core = "--- a/i-slint-core/lib.rs\n+++ b/i-slint-core/lib.rs\n";
    write(at("vendor/slint.patch"), &format!("{head}{core}{hunk}"));

    let (ok, said) = sh(&["take", "9.9.9", &cache]);
    assert!(ok, "{said}");
    let patched = code.replace("one", "ours");
    assert_eq!(read(at("vendor/slint/i-slint-core/lib.rs")), patched);
    assert_eq!(read(at("vendor/slint/i-slint-compiler/lib.rs")), code);
    assert!(!at("vendor/slint/i-slint-core/tests").exists());
    assert_eq!(list(&at("vendor/slint.sha256")).len(), 8);
    let (ok, said) = sh(&["check"]);
    assert!(ok, "{said}");
    assert!(
        !sh(&["take", "9.9.9", &cache]).0,
        "it wrote over vendor/slint"
    );

    // a change by hand: `check` sees it, `diff` puts it into the patch, `take` makes the same again
    let compiler = at("vendor/slint/i-slint-compiler/lib.rs");
    let by_hand = code.replace("two", "too");
    write(compiler.clone(), &by_hand);
    assert!(!sh(&["check"]).0, "the change is not seen");
    let (ok, said) = sh(&["diff", &cache]);
    assert!(ok, "{said}");
    assert!(said.contains("2 files, +2 -2 lines"), "{said}");
    let patch = read(at("vendor/slint.patch"));
    assert!(
        patch.starts_with(&format!("{head}--- a/i-slint-compiler/lib.rs\n")),
        "{patch}"
    );
    assert!(sh(&["check"]).0);
    std::fs::remove_dir_all(at("vendor/slint")).unwrap();
    let (ok, said) = sh(&["take", "", &cache]);
    assert!(ok, "{said}");
    assert_eq!(read(compiler), by_hand);
    assert_eq!(read(at("vendor/slint/i-slint-core/lib.rs")), patched);
    write(at("vendor/slint/i-slint-core/extra.rs"), "");
    assert!(!sh(&["check"]).0, "a file more is not seen");
    assert!(!sh(&["diff", &cache]).0, "a file more went into the patch");

    // another file under the name of the release
    std::fs::remove_dir_all(at("vendor/slint")).unwrap();
    release("i-slint-core", "// not the release\n");
    let (ok, said) = sh(&["take", "", &cache]);
    assert!(
        !ok && said.contains("is not the file vendor/slint.sha256 names"),
        "{said}"
    );
    assert!(!at("vendor/slint").exists());

    // a new release that the patch does not fit: what fits is there, the rest lies beside its file
    release("i-slint-core", &code.replace("zero", "null"));
    std::fs::rename(at("cache"), at("old")).unwrap();
    std::fs::create_dir(at("cache")).unwrap();
    for c in SLINT {
        std::fs::rename(
            at(&format!("made/{c}-9.9.9")),
            at(&format!("made/{c}-9.9.10")),
        )
        .unwrap();
        let (to, from) = (format!("{cache}/{c}-9.9.10.crate"), at("made"));
        run(
            "tar",
            &[
                "-czf",
                &to,
                "-C",
                from.to_str().unwrap(),
                &format!("{c}-9.9.10"),
            ],
        );
    }
    let (ok, said) = sh(&["take", "9.9.10", &cache]);
    assert!(!ok && said.contains("does not fit 9.9.10"), "{said}");
    assert!(at("vendor/slint/i-slint-core/lib.rs.rej").exists());
    assert_eq!(read(at("vendor/slint/i-slint-compiler/lib.rs")), by_hand);
    assert!(read(at("vendor/slint.sha256")).contains("# i-slint-core 9.9.10 GPL-3.0-only"));
}

/// scripts/vendor-figure.py on made-up clones: source, licences and a cut Cargo.toml, no more; another commit is refused,
/// and --check sees a change.
#[test]
fn vendor_figure_script() {
    const TOML: &str = "[package]\nname = \"x\"\nreadme = \"README.md\"\ninclude = [\n    \"src\",\n]\n\n\
        [workspace]\nmembers = [\"a\"]\n\n[dependencies]\ngltf-json = { path = \"gltf-json\" }\n\n\
        [dev-dependencies]\napprox = \"1\"\n\n[[example]]\nname = \"e\"\n\n[features]\na = []\n";
    let tmp = tempfile::tempdir().unwrap();
    let at = |p: &str| tmp.path().join(p);
    let file = script_in(tmp.path(), "vendor-figure.py");
    let py = |arg: &str| run("python3", &["-I", &file, arg]);
    let text = read(PathBuf::from(&file));
    for (clone, name) in [
        ("gltf-rs", "\nGLTF = \""),
        ("glam-rs", "\nGLAM = \""),
        ("byteorder", "\nBYTEORDER = \""),
        ("inflections", "\nINFLECTIONS = \""),
    ] {
        let commit = &text.split_once(name).unwrap().1[..40];
        let git = at(&format!("clones/{clone}/.git"));
        write(git.join("HEAD"), "ref: refs/heads/main\n");
        write(git.join("refs/heads/main"), commit);
    }
    let folders = [
        "gltf-rs",
        "gltf-rs/gltf-json",
        "gltf-rs/gltf-derive",
        "glam-rs",
        "byteorder",
        "inflections",
    ];
    for ((name, licences), folder) in FIGURE.iter().zip(folders) {
        let dir = at("clones").join(folder);
        write(dir.join("src/deep/lib.rs"), name);
        write(dir.join("Cargo.toml"), TOML);
        write(dir.join("examples/sample.glb"), "has a licence of its own");
        // gltf-json and gltf-derive have the licence of the workspace they lie in
        for l in licences.iter().filter(|_| !folder.contains('/')) {
            write(dir.join(l), &format!("{l} of {folder}"));
        }
    }
    let clones = at("clones").to_str().unwrap().to_string();
    let (ok, said) = py(&clones);
    assert!(ok, "{said}");
    let cut = "[package]\nname = \"x\"\n\n[dependencies]\ngltf-json = { path = \"gltf-json\" }\n\n[features]\na = []\n";
    assert_eq!(read(at("vendor/glam/Cargo.toml")), cut);
    let gltf = cut.replace("path = \"gltf-json\"", "path = \"../gltf-json\"");
    let gltf = gltf + "\n[lints.rust]\ndead_code = \"allow\"\n";
    assert_eq!(read(at("vendor/gltf/Cargo.toml")), gltf);
    assert_eq!(read(at("vendor/gltf-json/src/deep/lib.rs")), "gltf-json");
    assert_eq!(
        read(at("vendor/gltf-json/LICENSE-MIT")),
        "LICENSE-MIT of gltf-rs"
    );
    let list = list(&at("vendor/figure-crates.sha256"));
    // a Cargo.toml, a source file and the licences of each crate
    assert_eq!(
        list.len(),
        FIGURE.iter().map(|(_, l)| 2 + l.len()).sum::<usize>()
    );
    assert!(list.keys().all(|p| !p.contains("sample")), "{list:?}");
    let (ok, said) = py("--check");
    assert!(ok, "{said}");
    for (file, what) in [
        ("glam/src/deep/lib.rs", "changed"),
        ("gltf/more.rs", "not in the list"),
    ] {
        let file_at = at("vendor").join(file);
        let before = std::fs::read(&file_at).ok();
        write(file_at.clone(), "other");
        let (ok, said) = py("--check");
        assert!(!ok && said.contains(&format!("{what}: {file}")), "{said}");
        match before {
            Some(b) => std::fs::write(file_at, b).unwrap(),
            None => std::fs::remove_file(file_at).unwrap(),
        }
    }
    std::fs::remove_file(at("vendor/inflections/LICENSE")).unwrap();
    let (ok, said) = py("--check");
    assert!(
        !ok && said.contains("missing: inflections/LICENSE"),
        "{said}"
    );
    write(at("clones/glam-rs/.git/refs/heads/main"), &"0".repeat(40));
    let (ok, said) = py(&clones);
    assert!(
        !ok && said.contains("glam: the clone stands at 000"),
        "{said}"
    );
    assert!(
        at("vendor/gltf/Cargo.toml").exists(),
        "it took some of the crates"
    );
}

// ---------------------------------------------------------------- what the patch is for

/// Compile a scene the way a theme is compiled, for this thread's headless platform, and show it.
fn scene(source: &str, size: (u32, u32)) -> Shown<ComponentInstance> {
    let lib = vendor().join("../themes/lco");
    let compiler = loader::new_compiler(&LoaderCtx::new(&[], &[], &lib), &lib);
    let r = loader::block_on(compiler.build_from_source(source.into(), "scene.slint".into()));
    let said: Vec<String> = r.diagnostics().map(|d| d.to_string()).collect();
    assert_eq!(said, Vec::<String>::new(), "the scene does not compile");
    let c = r.components().last().unwrap().create().unwrap();
    c.window().set_size(PhysicalSize::new(size.0, size.1));
    Shown::new(c).unwrap()
}

fn number(c: &ComponentInstance, name: &str) -> f64 {
    match c.get_property(name) {
        Ok(Value::Number(n)) => n,
        other => panic!("{name}: {other:?}"),
    }
}

/// A thread's headless platform draws with Skia or draws nothing, for good; the one that draws serves who needs no
/// picture too.
#[test]
fn vendor_headless_draws_or_not() {
    const RED: &str = "export component Red inherits Window { background: red; }";
    on_its_own_thread(|| {
        headless::try_init().unwrap();
        let c = scene(RED, (64, 48));
        assert!(c.window().take_snapshot().is_err());
        let e = headless::try_init_skia().unwrap_err();
        assert!(e.contains("has to ask for Skia first"), "{e}");
        headless::try_init().unwrap();
    });
    on_its_own_thread(|| {
        headless::try_init_skia().unwrap();
        headless::try_init().unwrap();
        headless::try_init_skia().unwrap();
        let c = scene(RED, (64, 48));
        let px = c.window().take_snapshot().unwrap();
        assert_eq!((px.width(), px.height()), (64, 48));
        let all = px.as_slice().iter().all(|p| (p.r, p.g, p.b) == (255, 0, 0));
        assert!(all, "the red window is not red");
    });
    on_its_own_thread(|| {
        let other = TestingBackend::new(TestingBackendOptions::default());
        slint::platform::set_platform(Box::new(other)).unwrap();
        for _ in 0..2 {
            assert!(headless::try_init_skia().is_err());
            assert!(headless::try_init().is_err());
        }
    });
}

const W: u32 = 800;
const H: u32 = 600;
/// the card in the window, at rest
const CARD: (f64, f64, f64, f64) = (200., 120., 320., 240.);
const EYE: f64 = 1000.;
const VANISH: (f64, f64) = (400., 300.);
const GAP: f64 = 6.;
const MIRROR: f64 = 90.;
const MIRROR_OPACITY: f64 = 0.5;
/// the colours of its cells of 80 x 80, row by row
const CELLS: [[u32; 4]; 3] = [
    [0xff0000, 0x00ff00, 0x0000ff, 0xffffff],
    [0xffff00, 0x00ffff, 0xff00ff, 0xc0c0c0],
    [0xff8000, 0x0080ff, 0x80ff00, 0xffc0e0],
];

/// The cells: with them every pixel inside the card says which place of the card it shows.
fn cells() -> String {
    let mut out = String::new();
    for (r, row) in CELLS.iter().enumerate() {
        for (c, colour) in row.iter().enumerate() {
            out += &format!(
                "Rectangle {{ x: {}px; y: {}px; width: 80px; height: 80px; background: #{colour:06x}; }}\n",
                c * 80,
                r * 80
            );
        }
    }
    out
}

/// A card that is turned by 30 degrees around its left edge, with `what` on it and the properties `more`.
fn card(what: &str, more: &str) -> String {
    let (x, y, w, h) = CARD;
    let (vx, vy) = VANISH;
    format!(
        r#"export component Scene inherits Window {{
    background: black;
    out property <float> hit-x;
    out property <float> hit-y;
    out property <int> hits;
    Rectangle {{
        x: {x}px; y: {y}px; width: {w}px; height: {h}px;
        transform-origin: {{ x: 0px, y: 0px }};
        transform-perspective: {EYE}px;
        transform-perspective-origin: {{ x: {vx}px - self.x, y: {vy}px - self.y }};
        transform-rotation-y: 30deg;
        {more}
        {what}
        TouchArea {{
            pointer-event(e) => {{
                if e.kind == PointerEventKind.down {{
                    root.hit-x = self.mouse-x / 1px;
                    root.hit-y = self.mouse-y / 1px;
                    root.hits += 1;
                }}
            }}
        }}
    }}
}}"#
    )
}

/// The same card in plain geometry, which shares nothing with the patch: a plane turned by `angle` around the line
/// x = CARD.0, seen from an eye `EYE` in front of `VANISH`.
#[derive(Clone, Copy)]
struct Model {
    angle: f64,
    masked: bool,
    mirrored: bool,
    /// the reflection stands on its head
    upside_down: bool,
}

const RIGHT: Model = Model {
    angle: 30.,
    masked: true,
    mirrored: true,
    upside_down: true,
};

impl Model {
    /// Where the point (a, b) of the card is drawn, b may be below its bottom edge.
    fn project(&self, a: f64, b: f64) -> (f64, f64) {
        let (sin, cos) = self.angle.to_radians().sin_cos();
        let w = 1. + a * sin / EYE;
        (
            VANISH.0 + (CARD.0 + a * cos - VANISH.0) / w,
            VANISH.1 + (CARD.1 + b - VANISH.1) / w,
        )
    }

    /// The point (a, b) of the card's plane that is seen at (x, y).
    fn under(&self, x: f64, y: f64) -> (f64, f64) {
        let (sin, cos) = self.angle.to_radians().sin_cos();
        let a = (x - CARD.0) / (cos - (x - VANISH.0) * sin / EYE);
        let w = 1. + a * sin / EYE;
        (a, (y - VANISH.1) * w + VANISH.1 - CARD.1)
    }

    /// The colour at (a, b) and what it belongs to; `None` near an edge, where a pixel is a mix of two sides.
    fn colour(&self, a: f64, b: f64) -> Option<(&'static str, [f64; 3])> {
        let (_, _, w, h) = CARD;
        let near = |v: f64, edges: &[f64]| edges.iter().any(|e| (v - e).abs() < 2.);
        let outside = Some(("outside", [0.; 3]));
        if near(a, &[0., w]) || a < 0. || a > w {
            return if near(a, &[0., w]) { None } else { outside };
        }
        let mask = if self.masked {
            (1. - (a / w - 0.5) / 0.5).clamp(0., 1.)
        } else {
            1.
        };
        let cell = |b: f64| {
            if near(a, &[80., 160., 240.]) || near(b, &[80., 160.]) {
                return None;
            }
            let c = CELLS[(b / 80.) as usize][(a / 80.) as usize];
            Some([16, 8, 0].map(|s| f64::from((c >> s) & 255)))
        };
        if near(b, &[0., h, h + GAP, h + GAP + MIRROR]) {
            return None;
        }
        if b > 0. && b < h {
            return cell(b).map(|c| {
                let what = if a > w / 2. { "masked" } else { "card" };
                (what, c.map(|v| v * mask))
            });
        }
        if self.mirrored && b > h + GAP && b < h + GAP + MIRROR {
            let t = b - h - GAP;
            let alpha = MIRROR_OPACITY * (1. - t / MIRROR) * mask;
            let from = if self.upside_down {
                h - t
            } else {
                h - MIRROR + t
            };
            return cell(from).map(|c| ("mirror", c.map(|v| v * alpha)));
        }
        outside
    }

    /// Compare a picture with the model: what was compared, per kind, and how many pixels are wrong.
    fn check(
        &self,
        px: &slint::SharedPixelBuffer<slint::Rgba8Pixel>,
    ) -> (BTreeMap<&'static str, u32>, u32) {
        assert_eq!((px.width(), px.height()), (W, H));
        let (mut seen, mut wrong) = (BTreeMap::new(), 0);
        for (i, p) in px.as_slice().iter().enumerate() {
            let (x, y) = (i as u32 % W, i as u32 / W);
            let (a, b) = self.under(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let Some((what, want)) = self.colour(a, b) else {
                continue;
            };
            *seen.entry(what).or_insert(0) += 1;
            let got = [p.r, p.g, p.b].map(f64::from);
            if want.iter().zip(got).any(|(w, g)| (w - g).abs() > 4.) {
                wrong += 1;
            }
        }
        (seen, wrong)
    }
}

/// A card that is turned in space, masked and mirrored: every pixel of it is where the geometry puts it, the edges to a
/// seventh of a pixel, and a click on it arrives at the place of the card that is seen there. Without the patch the scene
/// does not compile.
#[test]
fn vendor_patch_draws_card() {
    on_its_own_thread(draws_card);
}

fn draws_card() {
    headless::init_skia();
    let mask = "opacity-mask: @linear-gradient(90deg, white 0%, white 50%, transparent 100%);";
    let mirror = format!(
        "reflection-height: {MIRROR}px; reflection-offset: {GAP}px; reflection-opacity: {MIRROR_OPACITY};"
    );
    let c = scene(&card(&cells(), &format!("{mask} {mirror}")), (W, H));
    let picture = c.window().take_snapshot().unwrap();
    let (seen, wrong) = RIGHT.check(&picture);
    assert_eq!(wrong, 0, "{seen:?}");
    for (what, least) in [
        ("card", 25_000),
        ("masked", 18_000),
        ("mirror", 12_000),
        ("outside", 300_000),
    ] {
        assert!(
            seen.get(what).is_some_and(|n| *n > least),
            "{what}: {seen:?}"
        );
    }
    // the check can fail: five other cards are not this one
    let turned = |angle| Model { angle, ..RIGHT };
    for (what, other) in [
        ("turned a little less", turned(29.)),
        ("turned the other way", turned(-30.)),
        (
            "not masked",
            Model {
                masked: false,
                ..RIGHT
            },
        ),
        (
            "not mirrored",
            Model {
                mirrored: false,
                ..RIGHT
            },
        ),
        (
            "mirrored upright",
            Model {
                upside_down: false,
                ..RIGHT
            },
        ),
    ] {
        let (_, wrong) = other.check(&picture);
        assert!(
            wrong > 500,
            "a card that is {what} passes: {wrong} wrong pixels"
        );
    }

    // a click arrives where the card is seen
    let click = |x: f64, y: f64| {
        let position = LogicalPosition::new(x as f32, y as f32);
        let button = PointerEventButton::Left;
        c.window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        c.window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        c.window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
    };
    let mut hits = 0.;
    for a in [4., 90., 170., 250., 316.] {
        for b in [4., 70., 120., 190., 236.] {
            let (x, y) = RIGHT.project(a, b);
            click(x, y);
            hits += 1.;
            assert_eq!(number(&c, "hits"), hits, "no click at ({a}, {b})");
            let (gx, gy) = (number(&c, "hit-x"), number(&c, "hit-y"));
            assert!(
                (gx - a).abs() < 0.05 && (gy - b).abs() < 0.05,
                "({a}, {b}) came as ({gx}, {gy})"
            );
        }
    }
    // inside the card as it lies flat, and in its reflection, there is nothing to click
    for (x, y) in [
        (500., 240.),
        (470., 130.),
        RIGHT.project(160., CARD.3 + GAP + 30.),
    ] {
        click(x, y);
        assert_eq!(number(&c, "hits"), hits, "a click at ({x}, {y}) arrived");
    }
    drop(c);

    // the edges, from the light of a white card: what a pixel has of it is how much of the pixel it covers
    let c = scene(&card("Rectangle { background: white; }", ""), (W, H));
    let px = c.window().take_snapshot().unwrap();
    let light = |x: u32, y: u32| f64::from(px.as_slice()[(y * W + x) as usize].g) / 255.;
    let (right, _) = RIGHT.project(CARD.2, 0.);
    let middle = H / 2;
    for x in CARD.0 as u32..right as u32 {
        let (a, _) = RIGHT.under(f64::from(x) + 0.5, 0.);
        let (top, bottom) = (RIGHT.project(a, 0.).1, RIGHT.project(a, CARD.3).1);
        let over: f64 = (0..middle).map(|y| light(x, y)).sum();
        let under: f64 = (middle..H).map(|y| light(x, y)).sum();
        let (over, under) = (f64::from(middle) - over, f64::from(middle) + under);
        assert!(
            (over - top).abs() < 0.15,
            "top edge at {x}: {over}, not {top}"
        );
        assert!(
            (under - bottom).abs() < 0.15,
            "bottom edge at {x}: {under}, not {bottom}"
        );
    }
    for y in 150..350 {
        let wide: f64 = (0..W).map(|x| light(x, y)).sum();
        let wide = CARD.0 + wide;
        assert!(
            (wide - right).abs() < 0.15,
            "right edge at {y}: {wide}, not {right}"
        );
    }
    assert_eq!(headless::take_logs(), Vec::<String>::new());
}

/// Slint's clock has fractions of a millisecond, for `animation-tick()` and for `animate`.
#[test]
fn vendor_clock_has_fractions() {
    on_its_own_thread(clock_has_fractions);
}

fn clock_has_fractions() {
    // the real clock, as the app has it
    let backend = TestingBackend::new(TestingBackendOptions {
        mock_time: false,
        threading: false,
        ..Default::default()
    });
    slint::platform::set_platform(Box::new(backend)).unwrap();
    let c = scene(CLOCK, (100, 100));
    assert_eq!(number(&c, "done"), 0.);
    c.set_property("goal", Value::Number(1.)).unwrap();
    let began = std::time::Instant::now();
    let (mut ticks, mut moves) = (vec![], vec![]);
    while ticks.len() < 50 {
        slint::platform::update_timers_and_animations();
        ticks.push(number(&c, "tick"));
        moves.push(number(&c, "done") * 1e6);
    }
    let parts = |v: &[f64]| v.iter().filter(|t| (*t - t.round()).abs() > 0.002).count();
    assert!(
        parts(&ticks) >= 25,
        "animation-tick() has whole milliseconds: {ticks:?}"
    );
    assert!(
        moves.iter().all(|m| *m < 1e6),
        "the move is over: {moves:?}"
    );
    assert!(
        parts(&moves) >= 25,
        "`animate` goes by whole milliseconds: {moves:?}"
    );
    assert!(ticks.windows(2).all(|t| t[0] <= t[1]), "{ticks:?}");
    let spent = began.elapsed().as_secs_f64() * 1e3;
    assert!(
        ticks[49] - ticks[0] <= spent + 1.,
        "{} ms in {spent} ms",
        ticks[49] - ticks[0]
    );
}

/// A move of 1000 s: `done` goes up by a millionth in a millisecond.
const CLOCK: &str = r#"export component Clock inherits Window {
    in property <float> goal;
    out property <duration> tick: animation-tick();
    out property <float> done: root.goal;
    animate done { duration: 1000s; easing: linear; }
}"#;

/// A clock that is stepped in whole milliseconds, as every golden and film steps it, moves things as it did before the
/// clock had fractions: bit by bit `elapsed as f32 / duration as f32`.
#[test]
fn vendor_clock_whole_steps_as_before() {
    on_its_own_thread(whole_steps_as_before);
}

fn whole_steps_as_before() {
    headless::init();
    for ms in [7u32, 160, 333, 400, 1000] {
        let c = scene(
            &format!(
                r#"export component Clock inherits Window {{
    in property <float> goal;
    out property <duration> tick: animation-tick();
    out property <float> done: root.goal;
    animate done {{ duration: {ms}ms; easing: linear; }}
}}"#
            ),
            (100, 100),
        );
        let start = number(&c, "tick");
        assert_eq!(number(&c, "done"), 0.);
        c.set_property("goal", Value::Number(1.)).unwrap();
        for t in 0..ms {
            assert_eq!(
                number(&c, "done") as f32,
                t as f32 / ms as f32,
                "{t} of {ms} ms"
            );
            headless::advance(1);
            assert_eq!(number(&c, "tick"), start + f64::from(t + 1));
        }
        assert_eq!(number(&c, "done"), 1., "{ms} ms are over");
    }
}
