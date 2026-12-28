//! The organizing brain that both hosts (the Hub in `lco-ui` and the NXE host) share: the query
//! engine ([`query`]: the Library list under a filter, group-by and sort, facets, badges, counts)
//! and the rule helpers it reads ([`org_rule`]). The Org state, the filter panel's handlers and its view-model fill are here too, behind
//! [`host::OrgHost`] (E3-5e.2).
//!
//! No UI code, no Slint, no `lco-ext`: the extensions reach the engine through
//! `lco_base::ExtFieldSource`.

pub mod engine;
pub mod handlers;
pub mod host;
pub mod manage;
pub mod org;
pub mod org_rule;
pub mod panel;
pub mod query;
pub mod rules;
pub mod scan;

pub use engine::{
    active, answered, changed, drain, drain_one, engine_failed, engine_ok, make_req,
    playlist_of_view, recent_view, request, sort, state,
};
pub use handlers::*;
pub use host::*;
pub use manage::*;
pub use org::*;
pub use panel::{chips, facets, field, fill, summary, value_label};
pub use rules::*;

#[cfg(test)]
mod tests;
