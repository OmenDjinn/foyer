//! The field registry (spec 5.3): one table of every field a rule, a facet, a group or a sort can name.
//!
//! Built at start and whenever a custom field is defined, renamed or deleted, or the extension source's
//! generation changes ([`Registry::build`]); published through a [`RegistryHandle`]. A query keeps the
//! `Arc<Registry>` it started with for its whole run.
//!
//! Injection safety starts here: the only SQL text a field carries is a `&'static str` written in this
//! file ([`Source::Column`], [`Source::Func`]). Ids that come from users or extensions (custom field
//! keys, extension field ids, member values) only ever become bound parameters.

use crate::types::{FieldType, NO_OPS, Op};
use lco_base::{CustomFieldDef, CustomKind, ExtFieldSource};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

/// The namespace of a field id. The order of the variants is the order of [`Registry::fields`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ns {
    /// `core.*`: the Lutris game row.
    Core,
    /// `state.*`: the console's own per-game state.
    State,
    /// `play.*`: playtime, last played, sessions (5.5).
    Play,
    /// `meta.*`: metadata fields (phase 5; none in the phase 4 registry).
    Meta,
    /// `custom.<key>`: the user's custom fields.
    Custom,
    /// `x.<ext-id>.<name>`: fields of enabled extensions.
    Ext,
    /// `lutris.*`: Lutris's own categories, favourite and hidden.
    Lutris,
}

impl Ns {
    /// The id prefix of the namespace (`core`, `state`, `play`, `meta`, `custom`, `x`, `lutris`). Not shown
    /// to the user: the picker shows [`Ns::group_label`].
    pub fn as_str(self) -> &'static str {
        match self {
            Ns::Core => "core",
            Ns::State => "state",
            Ns::Play => "play",
            Ns::Meta => "meta",
            Ns::Custom => "custom",
            Ns::Ext => "x",
            Ns::Lutris => "lutris",
        }
    }

    /// The group word of the rule editor's field list (`Choice.detail`, 6.10): Game, Play, Metadata,
    /// Custom, Extension, Lutris. The console's own per-game state (`state.*`) is under Game.
    pub fn group_label(self) -> &'static str {
        match self {
            Ns::Core | Ns::State => "Game",
            Ns::Play => "Play",
            Ns::Meta => "Metadata",
            Ns::Custom => "Custom",
            Ns::Ext => "Extension",
            Ns::Lutris => "Lutris",
        }
    }
}

/// How the compiler makes SQL for a field (the table of 5.3).
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// A fixed column or expression of the temp view `v_game` (alias `v`).
    Column(&'static str),
    /// A fixed membership template; its one placeholder [`MEMBER_ID`] becomes the bound member id of the
    /// leaf (`state.tag`, `lutris.category`).
    Func(&'static str),
    /// The best value of a metadata or extension field in `t_field_best` (scalar types). The field id is
    /// a bound parameter.
    FieldValue(String),
    /// A custom field: `custom_field_val`, or `custom_field_multi` for a multi_enum. The definition id is
    /// a bound parameter.
    Custom(i64),
    /// A set field of metadata or an extension (`t_field_member`, D76): the path exists and is tested
    /// with a test registry; no phase 4 field uses it.
    Members(String),
}

/// The placeholder of a [`Source::Func`] template; the compiler puts a numbered `?N` there.
pub const MEMBER_ID: &str = "?ID";

/// `state.tag has <tag id>`.
pub const TAG_MEMBER: &str =
    "EXISTS (SELECT 1 FROM game_tag gt WHERE gt.game_key = v.game_key AND gt.tag_id = ?ID)";
/// `lutris.category has <registry id>` (revision 3, fix 2; F3): the bound value is the registry id
/// (`console_category.id`); the join maps it to the current pga id when the query runs, so a new pga
/// id after a reconcile or an Undo never leaves a rule pointing at the old one. A registry row with no
/// `lutris_id` matches no game. Reserved names have no registry row.
pub const CATEGORY_MEMBER: &str = "EXISTS (SELECT 1 FROM t_link l JOIN console_category cc ON cc.lutris_id = l.cat_id WHERE l.game_id = v.lutris_id AND cc.id = ?ID)";
/// The registry rows that stand for a pga category now (alias `cc`): not in their Undo window and not gone
/// from Lutris, whose `lutris_id` may name another category by now (decision RU-25). A tab, its count,
/// group-by-category and the category facet use it, so they agree. A rule leaf needs no such filter: the
/// compiler makes a leaf on such an id `missing` ([`crate::Ids`], RU-6), and a live id is a row of its own.
pub const CATEGORY_LIVE: &str = "cc.attention NOT IN ('deleted', 'gone-in-lutris')";
/// The status key of a game (`state.status` as a group or facet value, 5.7); a rule compares the id.
pub const STATUS_KEY: &str = "(SELECT cs.key FROM game_state gs JOIN completion_status cs ON cs.id = gs.completion_id WHERE gs.game_key = v.game_key)";
/// The place of a game's status in the user's status list (`completion_status.sort`, then id): the sort key
/// of `state.status` (5.7).
pub const STATUS_ORDER: &str = "(SELECT cs.sort * 1000000 + cs.id FROM game_state gs JOIN completion_status cs ON cs.id = gs.completion_id WHERE gs.game_key = v.game_key)";
/// `lutris.uncategorized`: no link except to `favorite` or `all`, as Lutris computes it (by name, so a
/// game linked only to `.hidden` counts as categorised; review 3, code-3).
pub const UNCATEGORIZED: &str = "(NOT EXISTS (SELECT 1 FROM t_link l WHERE l.game_id = v.lutris_id AND l.cat_id NOT IN (SELECT cat_id FROM t_cat_reserved)))";

/// Which control the filter panel draws for a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FacetKind {
    None,
    /// A list of values with counts.
    Values,
    /// A min, max and step.
    Range,
    /// On, off, unknown.
    Flag,
}

/// One fixed group of a known core field (5.7): `lo <= value < hi`, a missing end is open.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bucket {
    pub lo: Option<f64>,
    pub hi: Option<f64>,
    pub title: &'static str,
}

/// The fixed groups of the known core fields (5.7, D54); `None` in [`FieldDef::buckets`] means automatic
/// ranges for a number, duration or rating field and one group per year for a date.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Buckets {
    Fixed(&'static [Bucket]),
    /// Ten-year groups (`core.year`).
    Decade,
    /// One group per whole point (`state.rating`, 0 to 10).
    WholePoint,
}

const H: f64 = 3600.0;
/// `play.total_seconds`: under 1 h, 1 to 5 h, 5 to 20 h, 20 to 50 h, over 50 h. A game with no play record
/// is unknown and goes to "No value", never "Under 1 h".
pub const PLAYTIME_BUCKETS: &[Bucket] = &[
    Bucket {
        lo: None,
        hi: Some(H),
        title: "Under 1 h",
    },
    Bucket {
        lo: Some(H),
        hi: Some(5.0 * H),
        title: "1 to 5 h",
    },
    Bucket {
        lo: Some(5.0 * H),
        hi: Some(20.0 * H),
        title: "5 to 20 h",
    },
    Bucket {
        lo: Some(20.0 * H),
        hi: Some(50.0 * H),
        title: "20 to 50 h",
    },
    Bucket {
        lo: Some(50.0 * H),
        hi: None,
        title: "Over 50 h",
    },
];
/// `play.sessions`: 1, 2 to 5, 6 to 20, over 20 (no console session is unknown, never a group "0").
pub const SESSION_BUCKETS: &[Bucket] = &[
    Bucket {
        lo: Some(1.0),
        hi: Some(2.0),
        title: "1",
    },
    Bucket {
        lo: Some(2.0),
        hi: Some(6.0),
        title: "2 to 5",
    },
    Bucket {
        lo: Some(6.0),
        hi: Some(21.0),
        title: "6 to 20",
    },
    Bucket {
        lo: Some(21.0),
        hi: None,
        title: "Over 20",
    },
];

/// One option of an enum field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumOption {
    /// What a rule stores.
    pub key: String,
    pub label: String,
}

/// One field (spec 5.3).
#[derive(Debug, Clone, PartialEq)]
pub struct FieldDef {
    /// `core.runner`, `custom.difficulty`, `x.lco.protondb.tier`.
    pub id: String,
    pub label: String,
    pub ns: Ns,
    pub ty: FieldType,
    /// How SQL is made.
    pub source: Source,
    /// The operators a rule may use: the type's list, or none for a field that is only sortable or
    /// groupable (an extension field without `filterable`).
    pub ops: &'static [Op],
    pub facet: FacetKind,
    pub sortable: bool,
    pub groupable: bool,
    /// True only for `state.tag` and `lutris.category` (5.5, D77): "none" is a known state, so
    /// `is_null` is never true.
    pub known_empty: bool,
    /// True for `lutris.category` and `lutris.uncategorized` (5.4, D77): unknown while `cats_stale = 1`.
    pub stale_gate: bool,
    pub buckets: Option<Buckets>,
    /// The options of an enum or set field whose options are fixed (custom fields). Core enums take
    /// their options from the library and `state.status` from the editable status list.
    pub options: Vec<EnumOption>,
    /// The theme API version that has the field.
    pub since_api: (u8, u8),
}

impl FieldDef {
    /// A rule leaf on this field reads `t_play` (5.4: built lazily).
    pub fn reads_play(&self) -> bool {
        self.ns == Ns::Play
    }

    /// A rule leaf on this field reads `t_field_best` (5.4: built lazily).
    pub fn reads_field_best(&self) -> bool {
        matches!(self.source, Source::FieldValue(_) | Source::Members(_))
    }

    /// A date stored as unix seconds (`[t, t+1)`), not as partial ISO text.
    pub fn is_timestamp(&self) -> bool {
        self.ty == FieldType::Date && matches!(self.source, Source::Column(_))
    }

    /// May a rule leaf name this field at all?
    pub fn is_rule_field(&self) -> bool {
        !self.ops.is_empty()
    }
}

/// What the registry reads besides its built-in fields (5.3, M0 contract).
pub struct RegistryInputs<'a> {
    pub custom: &'a [CustomFieldDef],
    pub ext: &'a dyn ExtFieldSource,
}

/// The table of fields. Immutable; rebuilt as a whole and swapped through a [`RegistryHandle`].
#[derive(Debug)]
pub struct Registry {
    fields: Vec<FieldDef>,
    by_id: HashMap<String, usize>,
    /// The extension id of each extension field, for the "<extension name>: " label prefix (5.3).
    ext_of: HashMap<String, String>,
    skipped: Vec<(String, String)>,
    generation: u64,
    ext_generation: u64,
}

static GENERATION: AtomicU64 = AtomicU64::new(0);

/// The longest label a list shows, the extension prefix included (5.3 "Labels").
pub const LABEL_MAX_CHARS: usize = 60;

/// Why an extension field was left out (`Registry::skipped`).
pub const SKIP_NAMESPACE: &str = "not in the extension's own namespace x.<extension id>.<name>";
pub const SKIP_DUPLICATE: &str = "another field has this id";
pub const SKIP_LIST: &str = "list fields cannot be filtered yet";
pub const SKIP_KIND: &str = "unknown kind";

impl Registry {
    /// Build the table. Never fails: an extension field that cannot be used is skipped and listed in
    /// [`Registry::skipped`].
    pub fn build(inputs: &RegistryInputs) -> Registry {
        Self::assemble(inputs, Vec::new())
    }

    /// [`Registry::build`] plus fields that no phase 4 source declares (the `meta.*` and set-field
    /// tests of 5.4: `rules_set_field_genre`, `rules_field_best_priority`).
    #[cfg(test)]
    pub(crate) fn build_with_extra(inputs: &RegistryInputs, extra: Vec<FieldDef>) -> Registry {
        Self::assemble(inputs, extra)
    }

    fn assemble(inputs: &RegistryInputs, extra: Vec<FieldDef>) -> Registry {
        let mut fields = core_fields();
        let mut skipped = Vec::new();
        let mut ext_of = HashMap::new();
        for def in inputs.custom {
            let id = format!("custom.{}", def.key);
            if def.key.is_empty() || fields.iter().any(|f| f.id == id) {
                skipped.push((id, SKIP_DUPLICATE.to_string()));
                continue;
            }
            fields.push(custom_field(id, def));
        }
        for decl in inputs.ext.ext_fields() {
            let prefix = format!("x.{}.", decl.ext_id);
            let name_ok = decl
                .id
                .strip_prefix(&prefix)
                .is_some_and(|n| !n.is_empty() && !decl.ext_id.is_empty());
            if !name_ok {
                skipped.push((decl.id.clone(), SKIP_NAMESPACE.to_string()));
                continue;
            }
            let wanted = decl.filterable || decl.sortable || decl.groupable;
            let ty = match decl.kind.as_str() {
                "text" | "url" => FieldType::Text,
                "number" | "progress" => FieldType::Number,
                "duration" => FieldType::Duration,
                "date" => FieldType::Date,
                "rating" => FieldType::Rating,
                "bool" => FieldType::Bool,
                "tier" | "chip" => FieldType::Enum,
                "list" => {
                    // display-only in phase 4 (D76): shown on the Details page, never a rule, facet,
                    // group or sort field
                    if decl.filterable || decl.groupable {
                        skipped.push((decl.id.clone(), SKIP_LIST.to_string()));
                    }
                    continue;
                }
                _ => {
                    if wanted {
                        skipped.push((decl.id.clone(), SKIP_KIND.to_string()));
                    }
                    continue;
                }
            };
            if !wanted {
                continue; // display-only
            }
            if fields.iter().any(|f| f.id == decl.id) {
                skipped.push((decl.id.clone(), SKIP_DUPLICATE.to_string()));
                continue;
            }
            ext_of.insert(decl.id.clone(), decl.ext_id.clone());
            fields.push(FieldDef {
                id: decl.id.clone(),
                label: decl.label.clone(),
                ns: Ns::Ext,
                ty,
                source: Source::FieldValue(decl.id.clone()),
                ops: if decl.filterable {
                    ty.default_ops()
                } else {
                    NO_OPS
                },
                facet: if decl.filterable {
                    facet_of(ty)
                } else {
                    FacetKind::None
                },
                sortable: decl.sortable,
                groupable: decl.groupable,
                known_empty: false,
                stale_gate: false,
                buckets: None,
                options: Vec::new(),
                since_api: (1, 2),
            });
        }
        for f in extra {
            if fields.iter().any(|g| g.id == f.id) {
                skipped.push((f.id.clone(), SKIP_DUPLICATE.to_string()));
            } else {
                fields.push(f);
            }
        }
        // within Custom the user's order (6.12: Move up and Move down set `custom_field_def.sort`), as
        // `custom_field_defs()` returns it: sort, then the definition id; every other namespace by label
        let custom_order: HashMap<String, (i64, i64)> = inputs
            .custom
            .iter()
            .map(|d| (format!("custom.{}", d.key), (d.sort, d.id)))
            .collect();
        fields.sort_by(|a, b| {
            a.ns.cmp(&b.ns)
                .then_with(|| match (a.ns, b.ns) {
                    (Ns::Custom, Ns::Custom) => {
                        custom_order.get(&a.id).cmp(&custom_order.get(&b.id))
                    }
                    _ => std::cmp::Ordering::Equal,
                })
                .then_with(|| lco_base::natural_cmp(&a.label, &b.label))
                .then_with(|| a.id.cmp(&b.id))
        });
        let by_id = fields
            .iter()
            .enumerate()
            .map(|(i, f)| (f.id.clone(), i))
            .collect();
        Registry {
            fields,
            by_id,
            ext_of,
            skipped,
            generation: GENERATION.fetch_add(1, Ordering::Relaxed) + 1,
            ext_generation: inputs.ext.generation(),
        }
    }

    /// The field with this id. A leaf's `field` text is looked up here and never placed in SQL.
    pub fn get(&self, id: &str) -> Option<&FieldDef> {
        self.by_id.get(id).map(|&i| &self.fields[i])
    }

    /// The extension that declared an extension field.
    pub fn ext_id(&self, id: &str) -> Option<&str> {
        self.ext_of.get(id).map(String::as_str)
    }

    /// The label a list shows (5.3 "Labels"): "<extension name>: <label>" for an extension field, cut to
    /// [`LABEL_MAX_CHARS`] characters in total; the field's label otherwise. `ext_name` gives the display
    /// name of an extension by its id (the extension id when it gives none).
    pub fn display_label(&self, id: &str, ext_name: &dyn Fn(&str) -> Option<String>) -> String {
        let Some(def) = self.get(id) else {
            return id.to_string();
        };
        match self.ext_id(id) {
            Some(ext) => {
                let name = ext_name(ext).unwrap_or_else(|| ext.to_string());
                format!("{name}: {}", def.label)
                    .chars()
                    .take(LABEL_MAX_CHARS)
                    .collect()
            }
            None => def.label.clone(),
        }
    }

    /// Every field, in a stable order: namespace, then label; custom fields in the user's order
    /// (`custom_field_def.sort`, then id, 6.12).
    pub fn fields(&self) -> &[FieldDef] {
        &self.fields
    }

    /// (field id, why) of the extension and custom fields that were left out.
    pub fn skipped(&self) -> &[(String, String)] {
        &self.skipped
    }

    /// Changes with every rebuild.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// `ExtFieldSource::generation()` at the time of the build.
    pub fn ext_generation(&self) -> u64 {
        self.ext_generation
    }

    /// The ids of the set fields that read `t_field_member` (the rows of `t_set_field`, 5.4).
    pub fn member_fields(&self) -> Vec<&str> {
        let mut ids: Vec<&str> = self
            .fields
            .iter()
            .filter_map(|f| match &f.source {
                Source::Members(id) => Some(id.as_str()),
                _ => None,
            })
            .collect();
        ids.sort_unstable();
        ids
    }
}

/// The published registry: a query thread calls [`RegistryHandle::current`] once and keeps that `Arc`
/// for the whole query (5.3, the snapshot rule). A `RwLock` around an `Arc` is the "ArcSwap-style cell":
/// a reader holds the lock only for the clone of the pointer.
#[derive(Debug)]
pub struct RegistryHandle {
    cell: RwLock<Arc<Registry>>,
}

impl RegistryHandle {
    pub fn new(r: Registry) -> RegistryHandle {
        RegistryHandle {
            cell: RwLock::new(Arc::new(r)),
        }
    }

    /// The registry now. Holders of an older `Arc` keep theirs.
    pub fn current(&self) -> Arc<Registry> {
        match self.cell.read() {
            Ok(g) => Arc::clone(&g),
            Err(poisoned) => Arc::clone(&poisoned.into_inner()),
        }
    }

    /// Swap in a new registry.
    pub fn publish(&self, r: Registry) {
        let new = Arc::new(r);
        match self.cell.write() {
            Ok(mut g) => *g = new,
            Err(poisoned) => *poisoned.into_inner() = new,
        }
    }
}

fn facet_of(ty: FieldType) -> FacetKind {
    match ty {
        FieldType::Text | FieldType::Enum | FieldType::Set => FacetKind::Values,
        FieldType::Number | FieldType::Duration | FieldType::Rating | FieldType::Date => {
            FacetKind::Range
        }
        FieldType::Bool => FacetKind::Flag,
    }
}

fn custom_field(id: String, def: &CustomFieldDef) -> FieldDef {
    let ty = match def.kind {
        CustomKind::Text => FieldType::Text,
        CustomKind::Number => FieldType::Number,
        CustomKind::Bool => FieldType::Bool,
        CustomKind::Date => FieldType::Date,
        CustomKind::Enum => FieldType::Enum,
        CustomKind::MultiEnum => FieldType::Set,
        CustomKind::Rating => FieldType::Rating,
        CustomKind::Duration => FieldType::Duration,
    };
    FieldDef {
        id,
        label: def.label.clone(),
        ns: Ns::Custom,
        ty,
        source: Source::Custom(def.id),
        ops: ty.default_ops(),
        facet: if def.show_in_filters {
            facet_of(ty)
        } else {
            FacetKind::None
        },
        sortable: ty != FieldType::Set,
        groupable: true,
        known_empty: false,
        stale_gate: false,
        buckets: None,
        options: def
            .options
            .iter()
            .map(|o| EnumOption {
                key: o.clone(),
                label: o.clone(),
            })
            .collect(),
        since_api: (1, 2),
    }
}

struct Core {
    id: &'static str,
    label: &'static str,
    ns: Ns,
    ty: FieldType,
    source: Source,
    facet: FacetKind,
    sortable: bool,
    buckets: Option<Buckets>,
}

/// The built-in fields of phase 4 (the table of 5.3). `meta.*` fields do not exist in phase 4 (phase 5
/// defines them); there is no `core.installed` (R3-1: only installed games are listed).
fn core_fields() -> Vec<FieldDef> {
    use FacetKind as F;
    use FieldType as T;
    let c = |id, label, ns, ty, source, facet, sortable, buckets| Core {
        id,
        label,
        ns,
        ty,
        source,
        facet,
        sortable,
        buckets,
    };
    let col = Source::Column;
    let list = [
        c(
            "core.name",
            "Name",
            Ns::Core,
            T::Text,
            col("v.name"),
            F::None,
            true,
            None,
        ),
        c(
            "core.sort_name",
            "Sort name",
            Ns::Core,
            T::Text,
            col("v.sort_name"),
            F::None,
            false,
            None,
        ),
        c(
            "core.runner",
            "Runner",
            Ns::Core,
            T::Enum,
            col("v.runner"),
            F::Values,
            true,
            None,
        ),
        c(
            "core.platform",
            "Platform",
            Ns::Core,
            T::Enum,
            col("v.platform"),
            F::Values,
            true,
            None,
        ),
        c(
            "core.store",
            "Store",
            Ns::Core,
            T::Enum,
            col("v.store"),
            F::Values,
            true,
            None,
        ),
        c(
            "core.year",
            "Year",
            Ns::Core,
            T::Number,
            col("v.year"),
            F::Range,
            true,
            Some(Buckets::Decade),
        ),
        c(
            "core.installed_at",
            "Installed on",
            Ns::Core,
            T::Date,
            col("v.installed_at"),
            F::Range,
            true,
            None,
        ),
        c(
            "lutris.favourite",
            "Favourite",
            Ns::Lutris,
            T::Bool,
            col("v.favourite"),
            F::Flag,
            false,
            None,
        ),
        c(
            "lutris.hidden",
            "Hidden",
            Ns::Lutris,
            T::Bool,
            col("v.hidden"),
            F::Flag,
            false,
            None,
        ),
        c(
            "lutris.category",
            "Category",
            Ns::Lutris,
            T::Set,
            Source::Func(CATEGORY_MEMBER),
            F::Values,
            false,
            None,
        ),
        c(
            "lutris.uncategorized",
            "Uncategorized",
            Ns::Lutris,
            T::Bool,
            col(UNCATEGORIZED),
            F::Flag,
            false,
            None,
        ),
        c(
            "play.total_seconds",
            "Playtime",
            Ns::Play,
            T::Duration,
            col("(SELECT p.total_seconds FROM t_play p WHERE p.game_key = v.game_key)"),
            F::Range,
            true,
            Some(Buckets::Fixed(PLAYTIME_BUCKETS)),
        ),
        c(
            "play.last_played",
            "Last played",
            Ns::Play,
            T::Date,
            col("(SELECT p.last_played FROM t_play p WHERE p.game_key = v.game_key)"),
            F::Range,
            true,
            None,
        ),
        c(
            "play.sessions",
            "Sessions",
            Ns::Play,
            T::Number,
            col("(SELECT p.sessions FROM t_play p WHERE p.game_key = v.game_key)"),
            F::Range,
            true,
            Some(Buckets::Fixed(SESSION_BUCKETS)),
        ),
        c(
            "play.played",
            "Played",
            Ns::Play,
            T::Bool,
            col("(SELECT p.played FROM t_play p WHERE p.game_key = v.game_key)"),
            F::Flag,
            false,
            None,
        ),
        c(
            "state.status",
            "Status",
            Ns::State,
            T::Enum,
            col("(SELECT gs.completion_id FROM game_state gs WHERE gs.game_key = v.game_key)"),
            F::Values,
            true,
            None,
        ),
        c(
            "state.completed",
            "Completed",
            Ns::State,
            T::Bool,
            col(
                "(SELECT cs.is_completed FROM game_state gs JOIN completion_status cs ON cs.id = gs.completion_id WHERE gs.game_key = v.game_key)",
            ),
            F::Flag,
            false,
            None,
        ),
        c(
            "state.rating",
            "Rating",
            Ns::State,
            T::Rating,
            col("(SELECT gs.user_rating FROM game_state gs WHERE gs.game_key = v.game_key)"),
            F::Range,
            true,
            Some(Buckets::WholePoint),
        ),
        c(
            "state.tag",
            "Tag",
            Ns::State,
            T::Set,
            Source::Func(TAG_MEMBER),
            F::Values,
            false,
            None,
        ),
    ];
    list.into_iter()
        .map(|c| FieldDef {
            id: c.id.to_string(),
            label: c.label.to_string(),
            ns: c.ns,
            ty: c.ty,
            ops: c.ty.default_ops(),
            known_empty: matches!(c.id, "state.tag" | "lutris.category"),
            stale_gate: matches!(c.id, "lutris.category" | "lutris.uncategorized"),
            source: c.source,
            facet: c.facet,
            sortable: c.sortable,
            groupable: true,
            buckets: c.buckets,
            options: Vec::new(),
            since_api: (1, 2),
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod testing {
    use lco_base::{ExtFieldDecl, ExtFieldSource, SourcePriority};
    use std::sync::Mutex;

    /// A fake extension host for tests: fields and priorities set by the test.
    #[derive(Default)]
    pub struct FakeExt {
        pub fields: Mutex<Vec<ExtFieldDecl>>,
        pub prio: Mutex<Vec<SourcePriority>>,
        pub generation: Mutex<u64>,
    }

    impl ExtFieldSource for FakeExt {
        fn ext_fields(&self) -> Vec<ExtFieldDecl> {
            self.fields.lock().unwrap().clone()
        }
        fn source_priorities(&self) -> Vec<SourcePriority> {
            self.prio.lock().unwrap().clone()
        }
        fn generation(&self) -> u64 {
            *self.generation.lock().unwrap()
        }
    }

    impl FakeExt {
        pub fn set_prio(&self, prio: &[(&str, i64)]) {
            *self.prio.lock().unwrap() = prio
                .iter()
                .map(|(s, p)| SourcePriority {
                    source: s.to_string(),
                    priority: *p,
                })
                .collect();
            *self.generation.lock().unwrap() += 1;
        }
    }

    pub fn decl(ext: &str, id: &str, kind: &str, filterable: bool) -> ExtFieldDecl {
        ExtFieldDecl {
            ext_id: ext.into(),
            id: id.into(),
            label: id.rsplit('.').next().unwrap_or(id).into(),
            kind: kind.into(),
            group: String::new(),
            filterable,
            sortable: false,
            groupable: false,
        }
    }
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;
