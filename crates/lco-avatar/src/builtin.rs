//! The figure that comes with the program: its files, its rows and its ready-made looks. They lie
//! in `assets/` (one place, one macro) and are part of the program, so there is no file that could
//! be missing.
use crate::choices::{Look, Rows};
use crate::model::Clip;
use crate::presets::{self, Preset};
use std::sync::OnceLock;

/// The one place that names the folder. `scripts/avatar/take-figure.py` fills it and writes its
/// SHA256SUMS.
macro_rules! asset {
    ($name:literal) => {
        concat!(env!("CARGO_MANIFEST_DIR"), "/assets/", $name)
    };
}

/// the two bodies with everything they can wear
pub const A: &[u8] = include_bytes!(asset!("avatar-a.glb"));
pub const B: &[u8] = include_bytes!(asset!("avatar-b.glb"));
pub const SUMS: &str = include_str!(asset!("SHA256SUMS"));
const ROWS: &str = include_str!(asset!("rows.json"));
const PRESETS: &str = include_str!(asset!("presets.json"));

pub fn rows() -> &'static Rows {
    static R: OnceLock<Rows> = OnceLock::new();
    R.get_or_init(|| Rows::parse(ROWS).unwrap_or_default())
}

pub fn presets() -> &'static [Preset] {
    static P: OnceLock<Vec<Preset>> = OnceLock::new();
    P.get_or_init(|| presets::parse(PRESETS, rows()).unwrap_or_default())
}

/// the bytes of a body; an unknown name is the first one
pub fn file(body: &str) -> &'static [u8] {
    if body == "b" { B } else { A }
}

/// which body a look needs
pub fn body(look: Option<&Look>) -> &'static str {
    let usual;
    let l = match look {
        Some(l) => l,
        None => {
            usual = rows().usual();
            &usual
        }
    };
    if rows().worn(l).body == "b" { "b" } else { "a" }
}

/// the clip a standing figure plays when nothing else does
pub const STAND: &str = "idle";

/// The clip that is the standing one: ours, or the first that a file has.
pub fn stand(clips: &[Clip]) -> Option<usize> {
    clips
        .iter()
        .position(|c| c.name == STAND)
        .or((!clips.is_empty()).then_some(0))
}

/// a pose the figure was modelled in, kept in the file for the scripts; nobody plays it
pub const POSES: &[&str] = &["model"];
