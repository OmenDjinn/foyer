//! Pictures of a Slint scene with globals set, drawn by the headless Skia renderer (no window, no compositor):
//! the design check of NXE's controller tester (nxe/nxe/screens/pad-test.slint).
//!
//!   pad_shot SCENE.slint STATES OUT_DIR [--dir D]... [--size WxH]
//!
//! SCENE's last component is drawn; the globals it re-exports can be set. Each line of STATES is one picture,
//! `name Global.prop=value ...` (a value is a number, true/false, or text, in double quotes when it has spaces; `#` starts a comment line). Every
//! picture starts from the scene's defaults. `--dir` adds a folder the scene may import from (its own folder
//! always may), `--size` is the window in pixels (default 820x940).
//!
//! For the tester: a scene that imports `{ Lco }` from "@lco/api.slint" and `{ PadTester, PadTest }` from nxe/nxe/screens/pad-test.slint,
//! re-exports `Lco, PadTest` and draws a `PadTester` in a Window; run with `--dir nxe/nxe` and lines like
//! `ds4-idle Lco.screen-h=1440 PadTest.active=true PadTest.model=ds4 PadTest.family=playstation PadTest.buttons=3`.
//! Build: `cargo build --release --target-dir target/bench -p lco-themes --example pad_shot`.

use lco_themes::headless::{self, Shown};
use lco_themes::loader::{self, LoaderCtx};
use slint::{ComponentHandle, PhysicalSize, SharedString};
use slint_interpreter::Value;
use std::path::PathBuf;
use std::process::ExitCode;

fn value(s: &str) -> Value {
    match s {
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        _ => match s.parse::<f64>() {
            Ok(n) => Value::Number(n),
            Err(_) => Value::String(SharedString::from(s)),
        },
    }
}

/// The words of a line: split at spaces, except inside double quotes (which are dropped).
fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for ch in line.chars() {
        match ch {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn main() -> ExitCode {
    loader::pin_experimental_features();
    let mut pos = Vec::new();
    let mut dirs = Vec::new();
    let mut size = (820u32, 940u32);
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--dir" => dirs.push(PathBuf::from(it.next().unwrap_or_default())),
            "--size" => {
                let s = it.next().unwrap_or_default();
                let (w, h) = s.split_once('x').unwrap_or(("820", "940"));
                size = (w.parse().unwrap_or(820), h.parse().unwrap_or(940));
            }
            _ => pos.push(a),
        }
    }
    let [scene, states, out] = &pos[..] else {
        eprintln!("pad_shot SCENE.slint STATES OUT_DIR [--dir D]... [--size WxH]");
        return ExitCode::from(2);
    };
    let scene = std::fs::canonicalize(scene).expect("the scene");
    let lib = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../themes/lco");
    dirs.insert(0, scene.parent().unwrap().to_path_buf());
    headless::init_skia();
    let compiler = loader::new_compiler(&LoaderCtx::new(&dirs, &[], &lib), &lib);
    let r = loader::block_on(compiler.build_from_path(&scene));
    let mut bad = false;
    for d in r.diagnostics() {
        eprintln!("{d}");
        bad |= d.level() == slint_interpreter::DiagnosticLevel::Error;
    }
    if bad {
        return ExitCode::from(1);
    }
    let Some(def) = r.components().last() else {
        eprintln!("the scene has no component");
        return ExitCode::from(1);
    };
    let text = std::fs::read_to_string(states).expect("the states");
    std::fs::create_dir_all(out).expect("the out folder");
    let mut failed = false;
    for line in text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let words = words(line);
        let name = words[0].as_str();
        let c = def.create().expect("an instance");
        c.window().set_size(PhysicalSize::new(size.0, size.1));
        for w in &words[1..] {
            let Some((lhs, v)) = w.split_once('=') else {
                eprintln!("{name}: '{w}' is not Global.prop=value");
                failed = true;
                continue;
            };
            let Some((g, p)) = lhs.split_once('.') else {
                eprintln!("{name}: '{lhs}' is not Global.prop");
                failed = true;
                continue;
            };
            if let Err(e) = c.set_global_property(g, p, value(v)) {
                eprintln!("{name}: {lhs}: {e}");
                failed = true;
            }
        }
        let shown = Shown::new(c).expect("shown");
        for _ in 0..20 {
            headless::advance(100);
        }
        let px = shown.window().take_snapshot().expect("a picture");
        let file = PathBuf::from(out).join(format!("{name}.png"));
        image::save_buffer(
            &file,
            px.as_bytes(),
            px.width(),
            px.height(),
            image::ColorType::Rgba8,
        )
        .expect("the png");
        for l in headless::take_logs() {
            eprintln!("{name}: slint: {l}");
        }
        println!("{}", file.display());
    }
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
