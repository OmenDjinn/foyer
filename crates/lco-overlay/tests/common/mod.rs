//! What the guide tests share.

use lco_core::guide::SnapRow;
use lco_overlay::preview::Preview;
use slint::Model;
use slint_interpreter::Value;

/// Enabled rows from (id, label) pairs.
#[allow(dead_code)]
pub fn rows(v: &[(&str, &str)]) -> Vec<SnapRow> {
    v.iter()
        .map(|(i, l)| SnapRow {
            id: i.to_string(),
            label: l.to_string(),
            enabled: true,
        })
        .collect()
}

/// The ids of a list of `GuideMenu`, as the host wrote it.
#[allow(dead_code)]
pub fn ids(p: &Preview, list: &str) -> Vec<String> {
    let Some(Value::Model(m)) = p.global_value("GuideMenu", list) else {
        panic!("GuideMenu.{list} is no list");
    };
    m.iter().map(|r| word(&r, "id")).collect()
}

/// A text of a struct, "" without it.
#[allow(dead_code)]
pub fn word(v: &Value, field: &str) -> String {
    let Value::Struct(s) = v else {
        return String::new();
    };
    match s.get_field(field) {
        Some(Value::String(t)) => t.to_string(),
        _ => String::new(),
    }
}
