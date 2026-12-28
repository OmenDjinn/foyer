fn main() {
    member_snapshots();
}

/// `OUT_DIR/member_snapshots.rs`: the frozen member lists of the golden themes
/// (`themes/_golden-api*/members-1.N.txt`), as `(N, text)` pairs in `crate::gate`. A snapshot that is
/// blessed later (`LCO_BLESS_GOLDEN=1 cargo test -p lco-api golden_members`) is picked up by the next
/// build without a line of code: the per-member version gate learns the new minor from it.
fn member_snapshots() {
    use std::fmt::Write as _;
    let root =
        std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../themes");
    let mut found: Vec<(u32, std::path::PathBuf)> = vec![];
    if let Ok(rd) = std::fs::read_dir(&root) {
        for e in rd.flatten() {
            let name = e.path();
            let Ok(files) = std::fs::read_dir(&name) else {
                continue;
            };
            if !e.file_name().to_string_lossy().starts_with("_golden-api") {
                continue;
            }
            for f in files.flatten() {
                let n = f.file_name().to_string_lossy().to_string();
                if let Some(m) = n
                    .strip_prefix("members-1.")
                    .and_then(|r| r.strip_suffix(".txt"))
                    .and_then(|m| m.parse::<u32>().ok())
                {
                    found.push((m, f.path()));
                }
            }
        }
    }
    found.sort();
    let mut out = String::from("pub(crate) const SNAPSHOTS: &[(u32, &str)] = &[\n");
    for (m, p) in &found {
        let p = std::fs::canonicalize(p).unwrap_or(p.clone());
        println!("cargo:rerun-if-changed={}", p.display());
        let _ = writeln!(out, "    ({m}, include_str!({:?})),", p.to_string_lossy());
    }
    out.push_str("];\n");
    // a snapshot that does not exist yet starts a rebuild when it appears
    for m in 0..=51 {
        let dir = if m == 0 {
            "1".to_string()
        } else {
            format!("1{m}")
        };
        println!(
            "cargo:rerun-if-changed={}",
            root.join(format!("_golden-api{dir}/members-1.{m}.txt"))
                .display()
        );
    }
    let dest =
        std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("member_snapshots.rs");
    std::fs::write(dest, out).unwrap();
}
