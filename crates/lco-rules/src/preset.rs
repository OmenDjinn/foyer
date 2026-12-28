//! Presets (spec 5.8, D13): a saved filter is `{rules, group_by, sort}`; applying one replaces the filter,
//! the group and the sort together; "dirty" is `current != preset`. Search text is not part of it. The
//! rows are data's (`StateDb::save_preset` and friends); this is the value they hold and the comparison.

use crate::sort::Sort;
use serde_json::Value;

/// The Library's filter state that a preset saves and applies.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FilterState {
    /// The rule JSON (stored as text in `filter_preset.rules`).
    pub rules: String,
    /// The group-by field id; `None` is no grouping.
    pub group_by: Option<String>,
    pub sort: Sort,
}

impl FilterState {
    /// The state a stored preset row applies (`filter_preset.rules`, `.group_by`, `.sort`). An empty or
    /// `none` group-by is no grouping; a sort that cannot be read is the name order.
    pub fn from_preset(rules: &str, group_by: Option<&str>, sort: &str) -> FilterState {
        FilterState {
            rules: rules.to_string(),
            group_by: group_by
                .map(str::trim)
                .filter(|g| !g.is_empty() && *g != "none")
                .map(str::to_string),
            sort: Sort::parse(sort),
        }
    }

    /// The three columns to store: `(rules, group_by, sort)`.
    pub fn to_preset(&self) -> (String, Option<String>, String) {
        (
            self.rules.clone(),
            self.group_by.clone(),
            self.sort.to_json(),
        )
    }

    /// "Modified" (6.7): this state differs from `preset`. Two rules that are the same JSON value are the
    /// same (key order and spaces do not count); a text that is not JSON is compared byte for byte.
    pub fn is_dirty(&self, preset: &FilterState) -> bool {
        let rules_equal = match (
            serde_json::from_str::<Value>(&self.rules),
            serde_json::from_str::<Value>(&preset.rules),
        ) {
            (Ok(a), Ok(b)) => a == b,
            _ => self.rules == preset.rules,
        };
        !(rules_equal && self.group_by == preset.group_by && self.sort == preset.sort)
    }
}
