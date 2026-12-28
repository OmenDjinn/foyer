//! The plain types an extension's field declaration is reduced to (spec 5.3, 8.1).
//!
//! `lco-rules` builds its field registry from two inputs: the custom fields in `state.db` ([`CustomFieldDef`],
//! produced by `lco-state`) and the fields and metadata priorities that enabled extensions declare. The second input crosses a crate boundary the wrong way round
//! (`lco-ext` depends on `lco-state`; `lco-rules` must not depend on `lco-ext`), so it is these types:
//! `lco-ext` produces them from the manifest, `lco-rules` consumes them, and the app glue in `lco-ui`
//! hands the one to the other through [`ExtFieldSource`].

/// The kind of a custom field the user defined: the CHECK list of migration 0002 (`custom_field_def.type`).
/// Lives here, not in `lco-state`, so `lco-rules` can use it without depending on `lco-state`;
/// `StateDb::custom_field_defs()` (`lco-state`) returns it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CustomKind {
    Text,
    Number,
    Bool,
    Date,
    Enum,
    MultiEnum,
    Rating,
    Duration,
}

/// One custom field definition as the registry needs it (`custom.<key>`, spec 5.3).
#[derive(Debug, Clone, PartialEq)]
pub struct CustomFieldDef {
    pub id: i64,
    /// Slug of the label, unique, never changes after creation (rules refer to it).
    pub key: String,
    pub label: String,
    pub kind: CustomKind,
    /// Options of an `enum` or `multi_enum` field, in the user's order.
    pub options: Vec<String>,
    pub show_in_filters: bool,
    /// The `sort` column: the definition order.
    pub sort: i64,
}

/// One `[[field]]` of an enabled extension, as the registry needs it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExtFieldDecl {
    /// The extension's id (`lco.protondb`).
    pub ext_id: String,
    /// The field id as the manifest writes it, in the extension's own namespace (`x.lco.protondb.tier`) or a
    /// core id the extension lists in `[metadata] fields`.
    pub id: String,
    pub label: String,
    /// The manifest `kind`: text url number progress duration date rating bool tier chip list (open; an
    /// unknown kind is display-only).
    pub kind: String,
    pub group: String,
    pub filterable: bool,
    pub sortable: bool,
    /// New in protocol 1.1.
    pub groupable: bool,
}

/// An extension's `[metadata] priority` (default 50): the source ranking behind `t_source_prio`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcePriority {
    /// `field_value.source`: the extension id.
    pub source: String,
    pub priority: i64,
}

/// One declarative badge of an enabled extension as the query engine needs it (the plain form of
/// `lco-ext`'s `ExtBadge`; `rule` is the rule's JSON text).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtBadgeDecl {
    pub key: String,
    pub source: String,
    pub label: String,
    pub icon: String,
    pub kind: String,
    pub tone: String,
    pub importance: i64,
    pub scope: String,
    pub description: String,
    pub rule: String,
}

/// What `lco-ext` hands to the registry and the query threads. Implemented by the extension host (data it
/// already holds); `Send + Sync` because query threads read it.
pub trait ExtFieldSource: Send + Sync {
    /// The fields of every **enabled** extension whose manifest passed validation.
    fn ext_fields(&self) -> Vec<ExtFieldDecl>;
    /// The source priorities of every enabled extension (`t_source_prio`).
    fn source_priorities(&self) -> Vec<SourcePriority>;
    /// Changes whenever either list above changes (an extension enabled, disabled, removed, a manifest or a
    /// priority edited): the `ext_prio_gen` that the `t_field_best` and registry caches are keyed on (5.4).
    fn generation(&self) -> u64;
    /// The display name of an extension by id (the filter panel's source names). None when unknown.
    fn ext_name(&self, _id: &str) -> Option<String> {
        None
    }
    /// The declarative badges of the enabled extensions (spec 8.2).
    fn badge_decls(&self) -> Vec<ExtBadgeDecl> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoExt;
    impl ExtFieldSource for NoExt {
        fn ext_fields(&self) -> Vec<ExtFieldDecl> {
            vec![]
        }
        fn source_priorities(&self) -> Vec<SourcePriority> {
            vec![]
        }
        fn generation(&self) -> u64 {
            0
        }
    }

    #[test]
    fn a_custom_field_def_is_plain_data() {
        let d = CustomFieldDef {
            id: 1,
            key: "co-op".into(),
            label: "Co-op".into(),
            kind: CustomKind::MultiEnum,
            options: vec!["Local".into(), "Online".into()],
            show_in_filters: true,
            sort: 0,
        };
        assert_eq!(d.clone(), d);
        assert_ne!(CustomKind::Rating, CustomKind::Number);
    }

    #[test]
    fn the_trait_is_object_safe_and_shareable() {
        let s: std::sync::Arc<dyn ExtFieldSource> = std::sync::Arc::new(NoExt);
        assert!(s.ext_fields().is_empty() && s.source_priorities().is_empty());
        assert_eq!(s.generation(), 0);
    }

    #[test]
    fn a_default_declaration_is_inert() {
        let d = ExtFieldDecl::default();
        assert!(!d.filterable && !d.sortable && !d.groupable);
    }
}
