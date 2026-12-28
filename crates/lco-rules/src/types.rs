//! Field types and operators (spec 5.2).

/// The type of a rule field. It decides the operators a leaf may use and the shape of its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FieldType {
    /// NFC text.
    Text,
    /// A plain number.
    Number,
    /// Seconds.
    Duration,
    /// A rating (`state.rating` is 0 to 10).
    Rating,
    /// 0 or 1.
    Bool,
    /// A local calendar period (5.2 "Dates").
    Date,
    /// One option key.
    Enum,
    /// Member rows: tags, categories, custom multi_enum, and (display-only in phase 4) metadata lists.
    Set,
}

impl FieldType {
    /// The operators of the type (the table of 5.2).
    pub fn default_ops(self) -> &'static [Op] {
        match self {
            FieldType::Text => TEXT_OPS,
            FieldType::Number | FieldType::Duration | FieldType::Rating => NUMBER_OPS,
            FieldType::Bool => BOOL_OPS,
            FieldType::Date => DATE_OPS,
            FieldType::Enum => ENUM_OPS,
            FieldType::Set => SET_OPS,
        }
    }

    /// A number, a duration or a rating: compared as numbers.
    pub fn is_numeric(self) -> bool {
        matches!(
            self,
            FieldType::Number | FieldType::Duration | FieldType::Rating
        )
    }
}

/// A rule operator, as written in the JSON form (`"op": "has_all"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Op {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Between,
    In,
    Contains,
    StartsWith,
    IsNull,
    IsNotNull,
    Has,
    HasAll,
    HasNone,
    AgeGt,
    AgeLt,
}

/// Every operator, in the order of 5.2.
pub const ALL_OPS: &[Op] = &[
    Op::Eq,
    Op::Ne,
    Op::Lt,
    Op::Le,
    Op::Gt,
    Op::Ge,
    Op::Between,
    Op::In,
    Op::Contains,
    Op::StartsWith,
    Op::IsNull,
    Op::IsNotNull,
    Op::Has,
    Op::HasAll,
    Op::HasNone,
    Op::AgeGt,
    Op::AgeLt,
];

pub const TEXT_OPS: &[Op] = &[
    Op::Eq,
    Op::Ne,
    Op::Contains,
    Op::StartsWith,
    Op::In,
    Op::IsNull,
    Op::IsNotNull,
];
pub const NUMBER_OPS: &[Op] = &[
    Op::Eq,
    Op::Ne,
    Op::Lt,
    Op::Le,
    Op::Gt,
    Op::Ge,
    Op::Between,
    Op::In,
    Op::IsNull,
    Op::IsNotNull,
];
pub const BOOL_OPS: &[Op] = &[Op::Eq, Op::IsNull, Op::IsNotNull];
/// The list of 5.2 plus `ne`, which the date table of 5.2 defines ("not eq; NULL when the stored value
/// is unknown"); decision RU-3 in docs/phase4/rules.md.
pub const DATE_OPS: &[Op] = &[
    Op::Eq,
    Op::Ne,
    Op::Lt,
    Op::Le,
    Op::Gt,
    Op::Ge,
    Op::Between,
    Op::AgeGt,
    Op::AgeLt,
    Op::IsNull,
    Op::IsNotNull,
];
pub const ENUM_OPS: &[Op] = &[Op::Eq, Op::Ne, Op::In, Op::IsNull, Op::IsNotNull];
pub const SET_OPS: &[Op] = &[Op::Has, Op::HasAll, Op::HasNone, Op::IsNull, Op::IsNotNull];
/// A field that is sortable or groupable but not a rule field (an extension field without
/// `filterable`).
pub const NO_OPS: &[Op] = &[];

impl Op {
    /// The operator of a JSON `op` string; `None` for an unknown one (the node is then NULL, 5.6).
    pub fn parse(s: &str) -> Option<Op> {
        ALL_OPS.iter().copied().find(|o| o.as_str() == s)
    }

    /// The JSON spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Op::Eq => "eq",
            Op::Ne => "ne",
            Op::Lt => "lt",
            Op::Le => "le",
            Op::Gt => "gt",
            Op::Ge => "ge",
            Op::Between => "between",
            Op::In => "in",
            Op::Contains => "contains",
            Op::StartsWith => "starts_with",
            Op::IsNull => "is_null",
            Op::IsNotNull => "is_not_null",
            Op::Has => "has",
            Op::HasAll => "has_all",
            Op::HasNone => "has_none",
            Op::AgeGt => "age_gt",
            Op::AgeLt => "age_lt",
        }
    }

    /// The operators whose value is a list that counts toward the list caps of 5.6.
    pub fn takes_list(self) -> bool {
        matches!(self, Op::In | Op::HasAll | Op::HasNone)
    }

    /// `is_null` and `is_not_null` have no value.
    pub fn takes_no_value(self) -> bool {
        matches!(self, Op::IsNull | Op::IsNotNull)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_op_round_trips_through_its_json_name() {
        for op in ALL_OPS {
            assert_eq!(Op::parse(op.as_str()), Some(*op));
        }
        assert_eq!(Op::parse("EQ"), None);
        assert_eq!(Op::parse("like"), None);
    }

    #[test]
    fn each_type_has_the_ops_of_the_table() {
        assert!(FieldType::Text.default_ops().contains(&Op::Contains));
        assert!(!FieldType::Number.default_ops().contains(&Op::Contains));
        assert!(FieldType::Date.default_ops().contains(&Op::AgeGt));
        assert!(!FieldType::Enum.default_ops().contains(&Op::Lt));
        assert_eq!(FieldType::Bool.default_ops(), BOOL_OPS);
        assert!(FieldType::Set.default_ops().contains(&Op::HasNone));
        assert!(!FieldType::Set.default_ops().contains(&Op::Eq));
    }
}
