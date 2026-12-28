//! What the guide tests share.

use lco_core::guide::SnapRow;

/// Enabled rows from (id, label) pairs.
pub fn rows(v: &[(&str, &str)]) -> Vec<SnapRow> {
    v.iter()
        .map(|(i, l)| SnapRow {
            id: i.to_string(),
            label: l.to_string(),
            enabled: true,
        })
        .collect()
}
