//! The organizing state both hosts share (phase 4 spec 6.7 to 6.12): the filter, group-by, sort,
//! preset, the engine and what it answered, and the Manage and Rules editor state of E3-5e.4.

use crate::org_rule;
use crate::query::{self, Fields, ListOut, ManageOut, Out, RulesOut};
use lco_rules::{FilterState, Sort};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};

/// The badge window (5.8): the badges of the first 200 listed games are asked for.
pub const BADGE_WINDOW: usize = 200;

/// The text entry of a new preset (6.7).
pub const OWNER_PRESET_NEW: &str = "create:preset";
/// The text entry of a preset rename: `rename:preset:<id>`.
pub const OWNER_PRESET_RENAME: &str = "rename:preset:";
/// The search of one facet's values: `facet-search:<field>` (7.1 `Library.search-facet`).
pub const OWNER_FACET_SEARCH: &str = "facet-search:";

/// The tab id of a smart playlist: `pl:<playlist id>`.
pub fn pl_tab_id(id: i64) -> String {
    format!("pl:{id}")
}

/// The playlist id of a `pl:<id>` tab.
pub fn parse_pl_tab_id(tab: &str) -> Option<i64> {
    tab.strip_prefix("pl:")?.parse().ok()
}

/// The mark of a playlist whose rule names a deleted tag, status, category or field (a `missing`
/// node, 5.6, r28-RQ-11): in `Collection.summary` of its tab and its Categories page row.
pub const NEEDS_ATTENTION: &str = "Needs attention";

/// The words of a filter cleared on the way out of the Library (6.5, v2-6).
pub const FILTER_CLEARED: &str = "Filter cleared";

/// What a filter, group-by and sort are, together (a preset applies all three, 5.8).
#[derive(Clone, Debug, PartialEq)]
pub struct OrgView {
    pub filter: String,
    pub group: String,
    pub sort: Option<Sort>,
    pub preset: Option<(i64, FilterState)>,
}

/// The answers of the `lco-query` thread waiting for the host's UI thread.
pub type Inbox = Arc<Mutex<VecDeque<Out>>>;

/// The organizing state (6.7 to 6.12) that does not depend on a host.
pub struct Org {
    /// the Library's filter (5.8): a rule whose root is an `all` group
    pub filter: Value,
    /// the group-by field id of the registry ("" = no grouping)
    pub group: String,
    /// a registry sort the phase 3 cycle has not (None: `cfg.library_sort` and `sort_desc`)
    pub sort: Option<Sort>,
    /// the applied preset and its state as applied ("Modified" = the current state differs)
    pub preset: Option<(i64, FilterState)>,
    /// collapsed sections by view id (6.8)
    pub collapsed: HashMap<String, HashSet<String>>,
    /// the section of the last `Library.select-in` (6.8)
    pub section: String,
    /// the facet whose values are searched, and the text
    pub facet_search: Option<(String, String)>,
    /// the engine of a test or snapshot run (`World::inline`)
    pub engine: Option<query::Engine>,
    /// the `lco-query` thread of the app
    pub worker: Option<query::Worker>,
    /// where the thread's answers wait for the host (see [`crate::engine::drain`])
    pub inbox: Inbox,
    /// the engine could not be opened (logged once; the phase 3 list stays)
    pub failed: bool,
    pub seq: u64,
    /// what was last asked (a request equal to it is not sent again)
    pub sent: String,
    /// the list part of the request whose answer `list` holds
    pub list_sig: String,
    /// moves after every organize write and reload: the engine reads the registry again
    pub data_gen: u64,
    pub list: Option<Arc<ListOut>>,
    pub list_error: Option<String>,
    pub fields: Option<Fields>,
    pub facets: Vec<lco_rules::Facet>,
    pub badges: Arc<BTreeMap<String, Vec<lco_rules::Badge>>>,
    pub presets: Vec<(lco_state::organize::Preset, Option<u64>)>,
    pub playlists: Vec<(lco_state::organize::Playlist, Option<u64>)>,
    /// the playlists whose rule has a `missing` node: "Needs attention" (r28-RQ-11)
    pub playlists_missing: HashSet<i64>,
    pub playlists_read: bool,
    pub manage: ManageOut,
    pub rules_out: Option<RulesOut>,
    /// the rule `rules_out` is the verdict of (Save trusts the verdict only for the rule in the editor now)
    pub rules_out_for: Option<crate::query::RulesReq>,
    /// the editor's requests still on their way, by `seq` (the last few)
    pub rules_asked: Vec<(u64, crate::query::RulesReq)>,
    /// the Rules editor of the open playlist (E3-5e.4)
    pub rules: Option<crate::rules::Editor>,
    /// a playlist being made, until its name is accepted
    pub new_playlist: Option<crate::rules::NewPlaylist>,
    /// a custom field on its way through the chain (nothing is written until the last step)
    pub field_new: Option<crate::manage::FieldNew>,
    /// the question of the Rules editor that waits for its answer
    pub rules_ask: Option<crate::rules::RulesAsk>,
    pub values: Option<(String, Vec<lco_rules::FacetValue>)>,
    pub names: lco_rules::Names,
    /// the route of the last rebuild (the filter is cleared on the way out of the family)
    pub last_route: String,
    /// a write of the organizer is on its way (one at a time from the UI, spec 9)
    pub busy: bool,
    /// the list part of the request on its way to the `lco-query` thread
    pub list_sig_pending: String,
}

impl Default for Org {
    fn default() -> Org {
        Org {
            filter: org_rule::parse(org_rule::EMPTY),
            group: String::new(),
            sort: None,
            preset: None,
            collapsed: HashMap::new(),
            section: String::new(),
            facet_search: None,
            engine: None,
            worker: None,
            inbox: Inbox::default(),
            failed: false,
            seq: 0,
            sent: String::new(),
            list_sig: String::new(),
            data_gen: 1,
            list: None,
            list_error: None,
            fields: None,
            facets: vec![],
            badges: Arc::default(),
            presets: vec![],
            playlists: vec![],
            playlists_missing: HashSet::new(),
            playlists_read: false,
            manage: ManageOut::default(),
            rules_out: None,
            rules_out_for: None,
            rules_asked: Vec::new(),
            rules: None,
            new_playlist: None,
            field_new: None,
            rules_ask: None,
            values: None,
            names: Default::default(),
            last_route: String::new(),
            busy: false,
            list_sig_pending: String::new(),
        }
    }
}

/// The routes of the Library family: the filter survives a visit to these (6.5, ux-6).
pub fn library_family(route: &str, params: &str) -> bool {
    matches!(
        route,
        "library" | "collection" | "hidden" | "search" | "game" | "details" | "properties"
    ) || (route == "categories" && params.starts_with("rules:"))
}

/// A field's own direction in the X cycle (5.7): newest and most first, names A to Z.
pub fn natural_desc(field: &str) -> bool {
    matches!(
        field,
        "play.last_played" | "play.total_seconds" | "core.installed_at"
    )
}

/// The phase 3 sort mode a registry sort field stands for (kept in `cfg.library_sort`), if any.
pub fn legacy_sort(field: &str) -> Option<lco_core::sort::SortMode> {
    use lco_core::sort::SortMode;
    match field {
        "core.name" => Some(SortMode::Name),
        "play.last_played" => Some(SortMode::LastPlayed),
        "play.total_seconds" => Some(SortMode::Playtime),
        _ => None,
    }
}

/// What the request asks, without its number (two equal requests are one).
pub fn org_sig(r: &query::Req) -> String {
    format!(
        "{}|{}|{}|{}|{:?}|{:?}|{:?}|{}|{:?}|{}|{:?}|{}|{}|{}|{:?}|{:?}|{}",
        r.data_gen,
        r.identity_gen,
        r.now / 60,
        r.show_hidden,
        r.list,
        r.facets,
        r.facet_search,
        r.fields,
        r.badges,
        r.badges_head,
        r.running,
        r.presets,
        r.playlists,
        r.manage,
        r.rules,
        r.values_of,
        r.ext.as_ref().map(|h| h.generation()).unwrap_or(0)
    )
}

/// A core or extension badge as `Game.badges` carries it (7.1, 7.5).
pub fn badge_row(b: &lco_rules::Badge) -> lco_api::mirror::Badge {
    lco_api::mirror::Badge {
        key: b.key.clone(),
        label: b.label.clone(),
        icon: b.icon.clone(),
        kind: b.kind.clone(),
        tone: b.tone.clone(),
        importance: b.importance as i32,
        scope: b.scope.clone(),
        source: b.source.clone(),
        description: b.description.clone(),
        ..Default::default()
    }
}
