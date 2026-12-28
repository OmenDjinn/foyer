//! Sorting (spec 5.7): one code path for every sortable registry field.
//!
//! `ORDER BY <expr> IS NULL, <expr> <dir>, v.sort_name COLLATE LCO_NAT, v.game_key`: unknown is last in
//! both directions (D15), and the name and the key break ties, so the order is total and stable. Text is
//! compared with the `LCO_NAT` collation (`lco_base::natural_cmp`). The value expression is the one a rule
//! leaf reads ([`crate::compile`]), so a Steam game without Steam's playtime (unknown in `t_play`) sorts
//! last by Playtime in both directions, whatever Lutris's own hours say (review 1; requests-4).
//!
//! The stored form (`filter_preset.sort`, `playlist.sort`) is `{"field": "<id>", "dir": "asc"|"desc"}`;
//! `{}` and anything that cannot be read are the name order (decision RU-18). The phase 2 keys of
//! `SortMode` (`name`, `last_played`, `playtime`) and `recent` stay valid.

use crate::compile::{gated, value_sql};
use crate::registry::{FieldDef, Registry, STATUS_ORDER, Source};
use crate::types::FieldType;
use rusqlite::types::Value as SqlValue;
use serde_json::{Value, json};

/// The id of the name order.
pub const NAME: &str = "core.name";
/// X's short fixed cycle (revision 3, fix 2; v2-5): Name, Last played, Playtime, Installed on.
pub const X_CYCLE: [&str; 4] = [
    NAME,
    "play.last_played",
    "play.total_seconds",
    "core.installed_at",
];

/// A sort as the user chose it: a field id and a direction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sort {
    pub field: String,
    pub desc: bool,
}

impl Default for Sort {
    /// Name, ascending.
    fn default() -> Self {
        Sort {
            field: NAME.to_string(),
            desc: false,
        }
    }
}

impl Sort {
    pub fn new(field: &str, desc: bool) -> Sort {
        Sort {
            field: field.to_string(),
            desc,
        }
    }

    /// Read a stored sort: the JSON form, or a phase 2 key (`name`, `recent`, `last_played`, `playtime`,
    /// `installed`). `{}`, an empty text and anything else are the name order; never an error.
    pub fn parse(text: &str) -> Sort {
        if let Some(s) = Self::from_key(text.trim()) {
            return s;
        }
        let Ok(Value::Object(o)) = serde_json::from_str::<Value>(text) else {
            return Sort::default();
        };
        let Some(field) = o.get("field").and_then(Value::as_str) else {
            return Sort::default();
        };
        let field = Self::from_key(field).map_or_else(|| field.to_string(), |s| s.field);
        Sort {
            field,
            desc: o.get("dir").and_then(Value::as_str) == Some("desc"),
        }
    }

    /// The phase 2 keys (`SortMode::key`) and `recent`, with the direction each had.
    pub fn from_key(key: &str) -> Option<Sort> {
        match key {
            "name" => Some(Sort::new(NAME, false)),
            "recent" | "last_played" => Some(Sort::new("play.last_played", true)),
            "playtime" => Some(Sort::new("play.total_seconds", true)),
            "installed" => Some(Sort::new("core.installed_at", true)),
            _ => None,
        }
    }

    /// The stored form.
    pub fn to_json(&self) -> String {
        json!({"field": self.field, "dir": if self.desc { "desc" } else { "asc" }}).to_string()
    }

    /// What X does (5.7, review 2; ux-11): inside the four modes of [`X_CYCLE`] the next one, keeping the
    /// direction; from any other field, Name ascending.
    pub fn next_x(&self) -> Sort {
        match X_CYCLE.iter().position(|f| *f == self.field) {
            Some(i) => Sort::new(X_CYCLE[(i + 1) % X_CYCLE.len()], self.desc),
            None => Sort::default(),
        }
    }

    /// The sort key for `registry`. A field that is not there or not sortable gives the name order
    /// (in the same direction), so a stored sort never breaks a list.
    pub fn resolve(&self, registry: &Registry) -> SortKey {
        let def = registry
            .get(&self.field)
            .filter(|d| d.sortable && d.ty != FieldType::Set)
            .or_else(|| registry.get(NAME))
            .cloned();
        SortKey {
            def,
            desc: self.desc,
        }
    }
}

/// A [`Sort`] resolved against one registry snapshot (it holds the field's definition, so a list run
/// needs no registry).
#[derive(Debug, Clone, PartialEq)]
pub struct SortKey {
    /// `None` only when the registry has no `core.name` (never in practice): the name order.
    def: Option<FieldDef>,
    desc: bool,
}

impl SortKey {
    /// The field id the list is sorted by.
    pub fn field(&self) -> &str {
        self.def.as_ref().map_or(NAME, |d| d.id.as_str())
    }

    pub fn desc(&self) -> bool {
        self.desc
    }

    /// The sort field reads `t_play` or `t_field_best` (to be built before the list runs).
    pub fn needs(&self) -> crate::compile::Needs {
        crate::compile::Needs {
            play: self.def.as_ref().is_some_and(FieldDef::reads_play),
            field: self.def.as_ref().is_some_and(FieldDef::reads_field_best),
        }
    }
}

/// The `ORDER BY` text (without the words) for a list over `v`; ids of the sort expression are bound to
/// `params`. `None` is the name order.
pub(crate) fn order_by(key: Option<&SortKey>, params: &mut Vec<SqlValue>) -> String {
    const TIE: &str = "v.sort_name COLLATE LCO_NAT, v.game_key";
    let Some(SortKey {
        def: Some(def),
        desc,
    }) = key
    else {
        return TIE.to_string();
    };
    let dir = if *desc { "DESC" } else { "ASC" };
    let (x, collate) = sort_expr(def, params);
    format!("({x}) IS NULL, ({x}){collate} {dir}, {TIE}")
}

/// The value a field sorts by, and the collation it needs.
fn sort_expr(def: &FieldDef, params: &mut Vec<SqlValue>) -> (String, &'static str) {
    if def.id == NAME {
        // Lutris's sort name, else the name (5.3 `core.sort_name`)
        return ("v.sort_name".to_string(), " COLLATE LCO_NAT");
    }
    if def.id == "state.status" {
        // the place in the user's status list, not the id or the key
        return (STATUS_ORDER.to_string(), "");
    }
    let x = gated(def, value_sql(def, params));
    match def.ty {
        FieldType::Text | FieldType::Enum => (x, " COLLATE LCO_NAT"),
        // a custom or extension date is partial ISO text: its local start
        FieldType::Date if !matches!(def.source, Source::Column(_)) => {
            (format!("lco_date_start({x})"), "")
        }
        _ => (x, ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_forms_and_old_keys() {
        assert_eq!(Sort::parse("{}"), Sort::default());
        assert_eq!(Sort::parse(""), Sort::default());
        assert_eq!(Sort::parse("not json"), Sort::default());
        assert_eq!(
            Sort::parse("playtime"),
            Sort::new("play.total_seconds", true)
        );
        assert_eq!(Sort::parse("recent"), Sort::new("play.last_played", true));
        let s = Sort::new("custom.difficulty", true);
        assert_eq!(Sort::parse(&s.to_json()), s);
        assert_eq!(
            Sort::parse(r#"{"field":"name","dir":"desc"}"#),
            Sort::new(NAME, true)
        );
    }

    #[test]
    fn x_cycles_four_modes_and_leaves_others_for_name() {
        let mut s = Sort::new(NAME, true);
        let mut seen = Vec::new();
        for _ in 0..4 {
            s = s.next_x();
            assert!(s.desc, "X keeps the direction inside the cycle");
            seen.push(s.field.clone());
        }
        assert_eq!(
            seen,
            [
                "play.last_played",
                "play.total_seconds",
                "core.installed_at",
                NAME
            ]
        );
        assert_eq!(Sort::new("state.rating", true).next_x(), Sort::default());
    }
}
