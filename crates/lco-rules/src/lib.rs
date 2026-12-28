//! `lco-rules`: the rule language of lutris-console (phase 4 spec section 5).
//!
//! One language for filters, presets, smart playlists and badges. No UI, no Slint; depends on
//! `rusqlite`, `lco-state` and `lco-base` and on no other `lco-*` crate (5, 12.1).
//!
//! * [`registry`]: the field registry (5.3): [`Registry::build`], [`RegistryHandle`].
//! * [`compile()`]: validation and compilation to fixed SQL templates with every value bound (5.4 to 5.6).
//! * [`conn`]: the query connection with the temp tables, the lazy `t_play` and field tables, the list
//!   predicate and the 250 ms budget (5.4, 5.7 `list_predicate`, 9).
//! * [`dates`]: local calendar periods and `age_*` bounds (5.2 "Dates").
//! * [`value`]: typed numbers in the invariant form and `best_value` (5.2, 5.4).
//!
//! A query thread does, per request: [`Ids::load`] (when the state epoch moved), [`compile()`] with the
//! `Arc<Registry>` it holds, [`QueryConn::refresh`], [`QueryConn::ensure`] for `Compiled::needs`, then
//! [`QueryConn::run`].

pub mod badges;
pub mod cache;
pub mod compile;
pub mod conn;
pub mod dates;
pub mod ids;
pub mod preset;
pub mod query;
pub mod registry;
pub mod sort;
pub mod text;
pub mod types;
pub mod value;
pub mod view;

#[cfg(test)]
mod tests;

pub use badges::{Badge, BadgeSpec, check_badge_rule};
pub use cache::{CacheKey, ResultCache};
pub use compile::{CompileCtx, Compiled, Damage, DiagKind, Needs, NodeDiag, RuleState, compile};
pub use conn::{
    BuildStats, Clock, HIDDEN_VIEW_PREDICATE, ListOpts, Outcome, PgaStamp, QueryConn, Refresh,
    Scope, SystemClock, Timed, list_predicate,
};
pub use dates::Zone;
pub use ids::{Ids, Names};
pub use preset::FilterState;
pub use query::{
    CollectionCounts, Facet, FacetRange, FacetValue, FieldChoice, Group, Grouped, facet_fields,
    group_fields, rule_fields, sort_fields, without_field,
};
pub use registry::{
    Bucket, Buckets, EnumOption, FacetKind, FieldDef, Ns, Registry, RegistryHandle, RegistryInputs,
    Source,
};
pub use sort::{Sort, SortKey};
pub use types::{FieldType, Op};
pub use value::{FieldRow, best_value, number_json, parse_number_text};
pub use view::{NodeView, RuleView, editor_ops, mark_too_slow, view};
