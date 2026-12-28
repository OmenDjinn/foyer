//! Ready-made figures, in sets of ten: first the ones that are made by hand (`assets/presets.json`),
//! ten after ten in the order of the file, then for ever more out of a seed.
use crate::builtin;
use crate::choices::{Look, Rows};
use crate::plan::{hash, mix};
use crate::still::Spec;

#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    /// what `frame()` and `choose()` take after "preset:"
    pub id: String,
    pub label: String,
    pub look: Look,
    /// degrees it stands turned by, to its left: the ten of a line-up do not all look the same way
    pub turn: i16,
    /// hundredths of a second into the clip it stands in: nor do they all stand in the same moment
    pub phase: u16,
}

impl Preset {
    pub fn spec(self) -> Spec {
        Spec {
            turn: self.turn,
            phase: self.phase,
            ..Spec::look(self.look)
        }
    }
}

/// most that a ready-made figure may be turned by
const TURN: i64 = 45;

/// figures in a set
pub const SET: usize = 10;

/// the latest moment, in seconds
const PHASE: f64 = 60.0;

/// Reads `presets.json`: `[{ "id", "label", "look": { row: choice }, "turn", "phase" }]`.
pub fn parse(json: &str, rows: &Rows) -> Option<Vec<Preset>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let mut out = vec![];
    for p in v["presets"].as_array()? {
        let look = Look(
            p["look"]
                .as_object()?
                .iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect(),
        );
        out.push(Preset {
            id: p["id"].as_str()?.into(),
            label: p["label"].as_str()?.into(),
            look: rows.clean(&look),
            turn: p["turn"].as_i64().unwrap_or(0).clamp(-TURN, TURN) as i16,
            phase: (p["phase"].as_f64().unwrap_or(0.0).clamp(0.0, PHASE) * 100.0).round() as u16,
        });
    }
    Some(out)
}

/// The figures of one set, always `SET` of them and always the same: the hand-made ones first (0 is the
/// first ten of them, 1 the next ten), then the ones that come out of the set's number.
pub fn set(rows: &Rows, n: u32) -> Vec<Preset> {
    set_of(builtin::presets(), rows, n)
}

/// `set` for any list of hand-made ones. Where the list ends in the middle of a set, made ones take the
/// places that are left; no other set has those.
pub fn set_of(hand: &[Preset], rows: &Rows, n: u32) -> Vec<Preset> {
    let first = n as usize * SET;
    (0..SET)
        .map(|i| {
            hand.get(first + i)
                .cloned()
                .unwrap_or_else(|| made(rows, n, i))
        })
        .collect()
}

/// The figure out of a seed at place `i` of set `n`, whether a hand-made one stands there today or not:
/// a look.toml may hold its id from the time when none did. Its number counts all places from the first
/// set on, so it goes on after the hand-made ones and no two have the same.
fn made(rows: &Rows, n: u32, i: usize) -> Preset {
    // both bodies in every set, one after the other
    let bodies = rows.row("body").map_or(&[][..], |b| &b.choices);
    let body = bodies.get(i % bodies.len().max(1)).map(|b| b.id.as_str());
    let seed = mix(hash("preset") ^ ((n as u64) << 8 | i as u64));
    let look = rows.random_as(seed, body);
    Preset {
        id: format!("r{n}-{i}"),
        label: format!("Figure {}", n as usize * SET + i + 1),
        look,
        turn: (mix(seed) % 25) as i16 - 12,
        phase: (mix(!seed) % 700) as u16,
    }
}

/// the look behind an id, whether its set is the one that is shown or not
pub fn find(rows: &Rows, id: &str) -> Option<Preset> {
    if let Some(p) = builtin::presets().iter().find(|p| p.id == id) {
        return Some(p.clone());
    }
    let (n, i) = id.strip_prefix('r')?.split_once('-')?;
    if n.len() > 9 || i.len() > 2 || !n.bytes().chain(i.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (n, i) = (n.parse().ok()?, i.parse().ok()?);
    // set 0 has made ones only where the hand-made ones do not fill it
    let shown = n > 0 || i >= builtin::presets().len();
    (shown && i < SET).then(|| made(rows, n, i))
}
