//! What enabled extensions declare for the rule engine (phase 4 spec 5.3, 5.4, 8.1, 8.2): their
//! fields ([`lco_base::ExtFieldDecl`]), their metadata priorities ([`lco_base::SourcePriority`],
//! the rows of `t_source_prio`) and their declarative badges ([`ExtBadge`]). The host keeps one
//! [`Decls`] snapshot and a counter, `ext_prio_gen`, that moves whenever the snapshot changes (an
//! extension enabled, disabled, removed, a manifest or a priority changed); `ExtHost` hands them
//! out through [`lco_base::ExtFieldSource`] and [`crate::ExtHost::ext_badges`].

use crate::manifest::Manifest;
use lco_base::{ExtFieldDecl, SourcePriority};
use serde::Serialize;

/// One declarative badge of an enabled extension (protocol.md 2.2). Only a `[[badge]]` with a
/// rule becomes one: a badge without a rule is a definition only and is never shown.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExtBadge {
    /// `<ext-id>/<key>`: the `Badge.key` themes see.
    pub key: String,
    /// The extension id (`Badge.source`).
    pub source: String,
    pub label: String,
    pub icon: String,
    pub kind: String,
    /// `neutral good warn bad accent`.
    pub tone: String,
    /// 0 to 100; orders this extension's badges only (core badges always come first).
    pub importance: i64,
    /// `tile`, `page` or `both`.
    pub scope: String,
    pub description: String,
    /// The rule, a JSON object of the rule language (spec section 5). It names only this
    /// extension's own filterable fields and core, play, state and lutris fields (checked when
    /// the manifest loaded). The rule engine evaluates it; a rule it cannot use shows no badge.
    pub rule: serde_json::Value,
}

/// The declarations of the enabled extensions, in extension id order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Decls {
    pub fields: Vec<ExtFieldDecl>,
    pub priorities: Vec<SourcePriority>,
    pub badges: Vec<ExtBadge>,
}

impl Decls {
    /// Add what one enabled extension with a valid manifest declares.
    pub fn add(&mut self, m: &Manifest) {
        for f in &m.fields {
            self.fields.push(ExtFieldDecl {
                ext_id: m.id.clone(),
                id: m.field_id(&f.id),
                label: f.label.clone(),
                kind: f.kind.clone(),
                group: f.group.clone(),
                filterable: f.filterable,
                sortable: f.sortable,
                groupable: f.groupable,
            });
        }
        if let Some(md) = &m.metadata
            && m.has_kind("metadata")
        {
            self.priorities.push(SourcePriority {
                source: m.id.clone(),
                priority: md.priority(),
            });
        }
        for b in &m.badges {
            let Some(rule) = b.rule_json() else { continue };
            self.badges.push(ExtBadge {
                key: format!("{}/{}", m.id, b.key),
                source: m.id.clone(),
                label: b.label.clone(),
                icon: b.icon.clone(),
                kind: b.kind.clone(),
                tone: b.tone().to_string(),
                importance: b.importance(),
                scope: b.scope().to_string(),
                description: b.description.clone(),
                rule,
            });
        }
    }

    /// A built-in metadata source (`register_builtin_source`): its priority only.
    pub fn add_source(&mut self, source: &str, priority: i64) {
        self.priorities.push(SourcePriority {
            source: source.to_string(),
            priority,
        });
    }
}
