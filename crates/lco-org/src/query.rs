//! The `lco-query` thread (phase 4 spec 5.4, 9, D71): one `lco_rules::QueryConn` on state.db and
//! pga.db, never shared, that answers what the organizing screens ask: the Library list under a
//! filter, group-by and sort, the facets of the filter panel, the field lists, the badges of the
//! visible games, the counts of presets and smart playlists, the rows of the tag, status and field
//! managers, and the rule editor's view. The UI thread never runs a query: the hub sends a [`Req`]
//! and takes the [`Out`] on its queue; a newer request makes an older one stale (only the newest
//! queued one runs). Tests run the engine on the calling thread (`Deps::inline_bg`), without the
//! query budget ([`Engine::without_budget`]).
//!
//! The rows that are not rule queries (the tag, status and field lists, presets, playlists, the
//! badge definitions) are read through the one state.db connection of the process (D71) under its
//! mutex, on this thread.

use crate::org_rule::Shape;
use lco_base::ExtFieldSource;
use lco_rules::{
    BadgeSpec, Clock, FieldChoice, FieldType, Grouped, ListOpts, Names, Op, Outcome, QueryConn,
    Registry, Scope, Sort, SystemClock, Timed,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The one state.db connection of the process (D71), shared with the host's writer threads.
pub type SharedState = Arc<Mutex<lco_state::StateDb>>;

/// The extensions as the engine sees them: their fields and declarative badges (8.1, 8.2).
pub struct NoExt;

impl ExtFieldSource for NoExt {
    fn ext_fields(&self) -> Vec<lco_base::ExtFieldDecl> {
        vec![]
    }
    fn source_priorities(&self) -> Vec<lco_base::SourcePriority> {
        vec![]
    }
    fn generation(&self) -> u64 {
        0
    }
}

/// Where a list's games come from besides its rule (5.7).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ScopeReq {
    All,
    Favourites,
    Category(i64),
}

impl ScopeReq {
    fn scope(&self) -> Scope {
        match self {
            ScopeReq::All => Scope::All,
            ScopeReq::Favourites => Scope::Favourites,
            ScopeReq::Category(id) => Scope::Category(*id),
        }
    }
}

/// One list of the Library (a tab or a collection page) under the filter.
#[derive(Clone, Debug, PartialEq)]
pub struct ListReq {
    /// the whole rule (a playlist's rule and the panel's filter as one)
    pub rule: String,
    pub scope: ScopeReq,
    pub sort: Sort,
    pub group: Option<String>,
    /// a playlist's `limit_n`
    pub limit: Option<i64>,
}

/// The rule editor's view of a rule (6.10).
#[derive(Clone, Debug, PartialEq)]
pub struct RulesReq {
    pub rule: String,
    pub sort: String,
    pub limit: Option<i64>,
}

/// What the hub asks. Everything is optional; the answer carries what was asked.
#[derive(Clone, Default)]
pub struct Req {
    pub seq: u64,
    /// the hub's data generation: moves after every organize write and library reload, so the
    /// registry and the field lists are read again
    pub data_gen: u64,
    pub identity_gen: u64,
    pub now: i64,
    pub show_hidden: bool,
    pub list: Option<ListReq>,
    /// the rule the facets count over (the list's rule) and its scope
    pub facets: Option<(String, ScopeReq)>,
    /// (field, text): the facet whose values are searched (`Library.search-facet`)
    pub facet_search: Option<(String, String)>,
    /// the field lists (Sort, Group, the editor's field picker)
    pub fields: bool,
    /// the games whose badges are wanted (the visible window, 5.8)
    pub badges: Vec<String>,
    /// with `list`: the badges of the first `badges_head` games of the answered list too, so a
    /// new list comes with the badges of its window in one answer, not a second request
    pub badges_head: usize,
    pub running: Vec<String>,
    pub presets: bool,
    pub playlists: bool,
    pub manage: bool,
    pub rules: Option<RulesReq>,
    /// the values of one field (the editor's value picker over a field with no fixed options)
    pub values_of: Option<String>,
    pub ext: Option<Arc<dyn ExtFieldSource>>,
}

/// What the editor and the facets need to know about a field.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldInfo {
    pub label: String,
    pub ty: FieldType,
    pub shape: Shape,
    /// the operators the editor's picker offers (`lco_rules::editor_ops`)
    pub ops: Vec<Op>,
    /// fixed options (custom enum and multi_enum fields): (key, label)
    pub options: Vec<(String, String)>,
    /// `Ns::group_label` (Choice.detail of the field picker)
    pub group: String,
    /// a custom field's definition id
    pub custom: Option<i64>,
}

/// The field lists of 5.3 and 5.7, with what each field is.
#[derive(Clone, Debug, Default)]
pub struct Fields {
    pub group: Vec<FieldChoice>,
    pub sort: Vec<FieldChoice>,
    pub facet: Vec<FieldChoice>,
    pub rule: Vec<FieldChoice>,
    pub info: HashMap<String, FieldInfo>,
}

/// One answered list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListOut {
    pub keys: Vec<String>,
    pub grouped: Option<Grouped>,
    pub more: bool,
    /// D81, 5.5: the rule has a `play.*` leaf and Steam games without playtime are left out:
    /// "N Steam games have no playtime yet and are not counted" (`Library.empty-note`)
    pub steam_note: Option<String>,
}

/// The rule editor's answer.
#[derive(Clone, Debug)]
pub struct RulesOut {
    pub view: lco_rules::RuleView,
    pub count: Option<u64>,
    pub can_save: bool,
    pub first_error: Option<String>,
}

/// The rows of the three managers (6.9, 6.12).
#[derive(Clone, Debug, Default)]
pub struct ManageOut {
    pub tags: Vec<(lco_state::organize::Tag, i64)>,
    pub statuses: Vec<(lco_state::organize::Status, i64)>,
    pub fields: Vec<(lco_base::CustomFieldDef, i64)>,
}

/// What the engine answered.
#[derive(Clone, Debug, Default)]
pub struct Out {
    pub seq: u64,
    /// `Err` is the text to show ("This rule is too slow", a failed read)
    pub list: Option<Result<ListOut, String>>,
    pub fields: Option<Fields>,
    pub facets: Option<Vec<lco_rules::Facet>>,
    pub badges: Option<BTreeMap<String, Vec<lco_rules::Badge>>>,
    pub presets: Option<Vec<(lco_state::organize::Preset, Option<u64>)>>,
    pub playlists: Option<Vec<(lco_state::organize::Playlist, Option<u64>)>>,
    /// the playlists whose rule has a `missing` node (5.6, r28-RQ-11: "Needs attention")
    pub playlists_missing: Vec<i64>,
    pub manage: Option<ManageOut>,
    pub rules: Option<RulesOut>,
    pub values: Option<(String, Vec<lco_rules::FacetValue>)>,
    pub names: Names,
    pub errors: Vec<String>,
}

/// The query connection and what it keeps between requests.
pub struct Engine {
    q: QueryConn,
    state: SharedState,
    reg: Arc<Registry>,
    reg_key: Option<(u64, u64)>,
    fields: Option<(u64, u64, Fields)>,
    clock: Arc<dyn Clock>,
    /// The counts of the stored rules by the key of what each reads (`lco_rules::CacheKey`: the
    /// rule, its view, state.db's epoch, the pga stamp, the extensions' generation, the day of an
    /// `age_*` bound). Every request of the Library asks for the playlist counts again, and only a
    /// change of the data a rule reads moves its key; each kind keeps the keys of its last answer
    /// (review 1 of the build, p4-rv1-code-2).
    preset_counts: HashMap<lco_rules::CacheKey, u64>,
    playlist_counts: HashMap<lco_rules::CacheKey, u64>,
    /// stored-rule counts run since the engine opened (the tests read it)
    #[doc(hidden)]
    pub counted: u64,
}

/// The clock of an engine without a query budget: it never moves.
struct StillClock;

impl Clock for StillClock {
    fn now(&self) -> std::time::Duration {
        std::time::Duration::ZERO
    }
}

impl Engine {
    /// Open the connection (read-only on both files, 5.4). Runs on the query thread.
    pub fn open(state_db: &Path, pga_db: &Path, state: SharedState) -> Result<Engine, String> {
        let q = QueryConn::open(state_db, pga_db, lco_rules::Zone::system())
            .map_err(|e| e.to_string())?;
        Ok(Engine {
            q,
            state,
            reg: Arc::new(Registry::build(&lco_rules::RegistryInputs {
                custom: &[],
                ext: &NoExt,
            })),
            reg_key: None,
            fields: None,
            clock: Arc::new(SystemClock::new()),
            preset_counts: HashMap::new(),
            playlist_counts: HashMap::new(),
            counted: 0,
        })
    }

    /// The engine without the query budget, for the calls on the calling thread (`Deps::inline_bg`:
    /// tests and snapshots). The budget is 250 ms of wall time, which say nothing there: on a busy
    /// machine a query of a few ms can take longer, and a stopped one gives an empty panel, not a late
    /// one (the 6a gate: `ui_filter_panes_lb_rb` had no facets at a load of 55). The budget has its
    /// own tests in lco-rules, with a hand clock; the app's engine (`Worker`) keeps it.
    pub fn without_budget(mut self) -> Engine {
        self.clock = Arc::new(StillClock);
        self
    }

    /// Tests: what the clock of the query budget says.
    #[doc(hidden)]
    pub fn budget_clock(&self) -> std::time::Duration {
        self.clock.now()
    }

    fn ext_of(r: &Req) -> Arc<dyn ExtFieldSource> {
        match &r.ext {
            Some(h) => h.clone(),
            None => Arc::new(NoExt),
        }
    }

    /// The registry for this request: rebuilt when the hub's generation or the extensions'
    /// moved (5.3).
    fn registry(&mut self, r: &Req, ext: &dyn ExtFieldSource, out: &mut Out) {
        let key = (r.data_gen, ext.generation());
        if self.reg_key == Some(key) {
            return;
        }
        let defs = {
            let db = self.state.lock().unwrap_or_else(|p| p.into_inner());
            db.custom_field_defs()
        };
        let defs = defs.unwrap_or_else(|e| {
            out.errors.push(format!("custom fields: {e}"));
            vec![]
        });
        self.reg = Arc::new(Registry::build(&lco_rules::RegistryInputs {
            custom: &defs,
            ext,
        }));
        self.reg_key = Some(key);
        self.fields = None;
    }

    /// Answer one request (on the query thread).
    pub fn answer(&mut self, r: &Req) -> Out {
        let mut out = Out {
            seq: r.seq,
            ..Default::default()
        };
        let ext = Self::ext_of(r);
        self.registry(r, &*ext, &mut out);
        if let Err(e) = self.q.refresh(r.identity_gen) {
            out.errors.push(format!("refresh: {e}"));
        }
        out.names = Names::load(self.q.conn()).unwrap_or_default();
        let ext_name = |id: &str| -> Option<String> { r.ext.as_ref().and_then(|h| h.ext_name(id)) };
        if r.fields || r.rules.is_some() || r.facets.is_some() || r.list.is_some() {
            out.fields = Some(self.fields(r, &*ext, &ext_name, &mut out.errors));
        }
        if let Some(l) = &r.list {
            out.list = Some(self.list(r, l, &*ext));
        }
        if let Some((rule, scope)) = &r.facets {
            out.facets = self.facets(r, rule, scope, &*ext, out.fields.as_ref(), &mut out.errors);
        }
        let mut window = r.badges.clone();
        if let Some(Ok(l)) = &out.list {
            for k in l.keys.iter().take(r.badges_head) {
                if !window.contains(k) {
                    window.push(k.clone());
                }
            }
        }
        if !window.is_empty() {
            out.badges = Some(self.badges(r, &window, &*ext, &mut out.errors));
        }
        // every count runs here (the gate never stops one)
        self.counts_into(r, &*ext, &mut out, &mut || false);
        if r.manage {
            out.manage = Some(self.manage(&mut out.errors));
        }
        if let Some(rr) = &r.rules {
            out.rules = Some(self.rules(r, rr, &*ext, &ext_name, &out.names));
        }
        if let Some(f) = &r.values_of {
            let vals = self
                .q
                .facets(
                    crate::org_rule::EMPTY,
                    &[f.as_str()],
                    None,
                    &self.reg.clone(),
                    &*ext,
                    r.now,
                    &ListOpts {
                        show_hidden: true,
                        ..Default::default()
                    },
                    &self.clock,
                )
                .ok()
                .and_then(Timed::done)
                .and_then(|mut v| v.pop())
                .map(|f| f.values)
                .unwrap_or_default();
            out.values = Some((f.clone(), vals));
        }
        out
    }

    fn fields(
        &mut self,
        r: &Req,
        ext: &dyn ExtFieldSource,
        ext_name: &dyn Fn(&str) -> Option<String>,
        errors: &mut Vec<String>,
    ) -> Fields {
        let pga = self.q.stats().pga_builds;
        if let Some((g, p, f)) = &self.fields
            && *g == r.data_gen
            && *p == pga
        {
            return f.clone();
        }
        let reg = self.reg.clone();
        let counts = self
            .q
            .known_counts(&reg, ext, r.show_hidden)
            .unwrap_or_else(|e| {
                errors.push(format!("field counts: {e}"));
                Default::default()
            });
        let mut info = HashMap::new();
        for d in reg.fields() {
            let shape = match d.ty {
                FieldType::Bool => Shape::Bool,
                FieldType::Set => match d.source {
                    lco_rules::Source::Func(_) => Shape::SetId,
                    _ => Shape::SetText,
                },
                FieldType::Text | FieldType::Enum => Shape::Scalar,
                _ => Shape::Range,
            };
            info.insert(
                d.id.clone(),
                FieldInfo {
                    label: reg.display_label(&d.id, ext_name),
                    ty: d.ty,
                    shape,
                    ops: lco_rules::editor_ops(d),
                    options: d
                        .options
                        .iter()
                        .map(|o| (o.key.clone(), o.label.clone()))
                        .collect(),
                    group: d.ns.group_label().to_string(),
                    custom: match d.source {
                        lco_rules::Source::Custom(id) => Some(id),
                        _ => None,
                    },
                },
            );
        }
        let f = Fields {
            group: lco_rules::group_fields(&reg, &counts, ext_name),
            sort: lco_rules::sort_fields(&reg, &counts, ext_name),
            facet: lco_rules::facet_fields(&reg, &counts, ext_name),
            rule: lco_rules::rule_fields(&reg, &counts, ext_name),
            info,
        };
        self.fields = Some((r.data_gen, self.q.stats().pga_builds, f.clone()));
        f
    }

    fn list(&mut self, r: &Req, l: &ListReq, ext: &dyn ExtFieldSource) -> Result<ListOut, String> {
        let reg = self.reg.clone();
        let opts = ListOpts {
            show_hidden: r.show_hidden,
            limit: lco_rules::query::playlist_limit(l.limit),
            scope: l.scope.scope(),
            sort: Some(l.sort.resolve(&reg)),
        };
        let too_slow = || lco_rules::text::TOO_SLOW.to_string();
        let c = self
            .q
            .prepare(&l.rule, &reg, ext, r.identity_gen, r.now, &opts)
            .map_err(|e| match e {
                lco_rules::conn::Error::BuildTooSlow { .. } => too_slow(),
                e => e.to_string(),
            })?;
        let steam_note = if c.has_play_leaf {
            lco_rules::text::steam_hint(self.q.steam_without_playtime().unwrap_or(0))
        } else {
            None
        };
        if let Some(g) = &l.group {
            return match self.q.groups(&c, g, &reg, ext, &opts, &self.clock) {
                Ok(Timed::Done(gr)) => Ok(ListOut {
                    keys: gr.keys.clone(),
                    more: gr.more,
                    grouped: Some(gr),
                    steam_note,
                }),
                Ok(Timed::TooSlow) | Err(lco_rules::conn::Error::BuildTooSlow { .. }) => {
                    Err(too_slow())
                }
                Err(e) => Err(e.to_string()),
            };
        }
        match self.q.run(&c, &opts, &self.clock) {
            Ok(Outcome::Rows { keys, more }) => Ok(ListOut {
                keys,
                more,
                grouped: None,
                steam_note,
            }),
            Ok(Outcome::TooSlow) | Err(lco_rules::conn::Error::BuildTooSlow { .. }) => {
                Err(too_slow())
            }
            Err(e) => Err(e.to_string()),
        }
    }

    fn facets(
        &mut self,
        r: &Req,
        rule: &str,
        scope: &ScopeReq,
        ext: &dyn ExtFieldSource,
        fields: Option<&Fields>,
        errors: &mut Vec<String>,
    ) -> Option<Vec<lco_rules::Facet>> {
        let reg = self.reg.clone();
        let ids: Vec<String> = fields
            .map(|f| f.facet.iter().map(|c| c.id.clone()).collect())
            .unwrap_or_default();
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        let search = r
            .facet_search
            .as_ref()
            .map(|(f, t)| (f.as_str(), t.as_str()));
        let opts = ListOpts {
            show_hidden: r.show_hidden,
            scope: scope.scope(),
            ..Default::default()
        };
        match self
            .q
            .facets(rule, &ids, search, &reg, ext, r.now, &opts, &self.clock)
        {
            Ok(Timed::Done(f)) => Some(f),
            Ok(Timed::TooSlow) => {
                errors.push(lco_rules::text::TOO_SLOW.into());
                None
            }
            Err(e) => {
                errors.push(format!("facets: {e}"));
                None
            }
        }
    }

    fn badges(
        &mut self,
        r: &Req,
        window: &[String],
        ext: &dyn ExtFieldSource,
        errors: &mut Vec<String>,
    ) -> BTreeMap<String, Vec<lco_rules::Badge>> {
        let defs = {
            let db = self.state.lock().unwrap_or_else(|p| p.into_inner());
            db.badge_defs()
        };
        let mut specs: Vec<BadgeSpec> = match defs {
            Ok(d) => d
                .into_iter()
                .map(|d| BadgeSpec {
                    key: d.key,
                    label: d.label,
                    icon: d.icon,
                    kind: d.kind,
                    tone: d.tone,
                    importance: d.importance,
                    scope: d.scope,
                    enabled: d.enabled,
                    description: d.description,
                    source: d.source,
                    rule: d.rule,
                })
                .collect(),
            Err(e) => {
                errors.push(format!("badge definitions: {e}"));
                vec![]
            }
        };
        if let Some(h) = &r.ext {
            specs.extend(h.badge_decls().into_iter().map(|b| BadgeSpec {
                key: b.key,
                label: b.label,
                icon: b.icon,
                kind: b.kind,
                tone: b.tone,
                importance: b.importance,
                scope: b.scope,
                enabled: true,
                description: b.description,
                source: b.source,
                rule: Some(b.rule),
            }));
        }
        let running: HashSet<String> = r.running.iter().cloned().collect();
        let reg = self.reg.clone();
        self.q
            .badges(window, &specs, &running, &reg, ext, r.now)
            .unwrap_or_else(|e| {
                errors.push(format!("badges: {e}"));
                Default::default()
            })
    }

    /// The counts of the presets and playlists `r` asks for, into `out`. `gate` is asked before each
    /// count that is not in the cache: when it says stop, nothing is put into `out`, `false` is
    /// returned, and what was counted so far is kept for the next answer (p4-rv1-code-2).
    fn counts_into(
        &mut self,
        r: &Req,
        ext: &dyn ExtFieldSource,
        out: &mut Out,
        gate: &mut dyn FnMut() -> bool,
    ) -> bool {
        let presets = if r.presets {
            match self.presets(r, ext, &mut out.errors, gate) {
                Some(p) => Some(p),
                None => return false,
            }
        } else {
            None
        };
        let mut missing = Vec::new();
        let playlists = if r.playlists {
            match self.playlists(r, ext, &mut out.errors, &mut missing, gate) {
                Some(p) => Some(p),
                None => return false,
            }
        } else {
            None
        };
        if presets.is_some() {
            out.presets = presets;
        }
        if playlists.is_some() {
            out.playlists = playlists;
            out.playlists_missing = missing;
        }
        true
    }

    /// The counts of presets and playlists alone (the second answer of a split request,
    /// [`Req::split_counts`]). `cached_only`: `None` at the first count that is not in the cache
    /// (nothing runs). Otherwise `stop` is asked before each count that runs: `None` when it says a
    /// newer request is waiting (p4-rv1-code-2).
    pub fn answer_counts(
        &mut self,
        r: &Req,
        cached_only: bool,
        stop: &mut dyn FnMut() -> bool,
    ) -> Option<Out> {
        let mut out = Out {
            seq: r.seq,
            ..Default::default()
        };
        let ext = Self::ext_of(r);
        self.registry(r, &*ext, &mut out);
        if let Err(e) = self.q.refresh(r.identity_gen) {
            out.errors.push(format!("refresh: {e}"));
        }
        out.names = Names::load(self.q.conn()).unwrap_or_default();
        let mut gate = || cached_only || stop();
        self.counts_into(r, &*ext, &mut out, &mut gate)
            .then_some(out)
    }

    /// The count of a stored rule over the whole Library (a preset or a playlist row), and whether
    /// the compiled rule has a `missing` node (a deleted tag, status, category or field, 5.6). A
    /// count whose key is in `old` (the last answer's) or `fresh` (this answer's) is not run again;
    /// every key used goes to `fresh`, and a count that ran out of time is never kept. `None` when
    /// `gate` stops a count that would run.
    #[allow(clippy::too_many_arguments)]
    fn count_and_missing(
        &mut self,
        r: &Req,
        rule: &str,
        sort: &str,
        limit: Option<i64>,
        ext: &dyn ExtFieldSource,
        old: &mut HashMap<lco_rules::CacheKey, u64>,
        fresh: &mut HashMap<lco_rules::CacheKey, u64>,
        gate: &mut dyn FnMut() -> bool,
    ) -> Option<(Option<u64>, bool)> {
        let reg = self.reg.clone();
        let opts = ListOpts {
            show_hidden: r.show_hidden,
            limit: lco_rules::query::playlist_limit(limit),
            scope: Scope::All,
            sort: Some(Sort::parse(sort).resolve(&reg)),
        };
        let Ok(c) = self
            .q
            .prepare(rule, &reg, ext, r.identity_gen, r.now, &opts)
        else {
            return Some((None, false));
        };
        let missing = c
            .diags
            .iter()
            .any(|d| d.kind == lco_rules::DiagKind::Missing);
        let key = self.q.cache_key(&c, &opts, ext.generation()).ok();
        if let Some(k) = &key
            && let Some(n) = old.remove(k).or_else(|| fresh.get(k).copied())
        {
            fresh.insert(k.clone(), n);
            return Some((Some(n), missing));
        }
        if gate() {
            return None;
        }
        self.counted += 1;
        let n = self
            .q
            .count(&c, &opts, &self.clock)
            .ok()
            .and_then(|t| t.done());
        if let (Some(k), Some(n)) = (key, n) {
            fresh.insert(k, n);
        }
        Some((n, missing))
    }

    fn presets(
        &mut self,
        r: &Req,
        ext: &dyn ExtFieldSource,
        errors: &mut Vec<String>,
        gate: &mut dyn FnMut() -> bool,
    ) -> Option<Vec<(lco_state::organize::Preset, Option<u64>)>> {
        let rows = {
            let db = self.state.lock().unwrap_or_else(|p| p.into_inner());
            db.presets()
        };
        let rows = rows.unwrap_or_else(|e| {
            errors.push(format!("presets: {e}"));
            vec![]
        });
        let (mut old, mut fresh) = (std::mem::take(&mut self.preset_counts), HashMap::new());
        let mut out = Vec::with_capacity(rows.len());
        for p in rows {
            match self
                .count_and_missing(r, &p.rules, &p.sort, None, ext, &mut old, &mut fresh, gate)
            {
                Some((n, _)) => out.push((p, n)),
                None => {
                    // stopped: both halves stay for the next answer
                    old.extend(fresh);
                    self.preset_counts = old;
                    return None;
                }
            }
        }
        self.preset_counts = fresh;
        Some(out)
    }

    fn playlists(
        &mut self,
        r: &Req,
        ext: &dyn ExtFieldSource,
        errors: &mut Vec<String>,
        missing: &mut Vec<i64>,
        gate: &mut dyn FnMut() -> bool,
    ) -> Option<Vec<(lco_state::organize::Playlist, Option<u64>)>> {
        let rows = {
            let db = self.state.lock().unwrap_or_else(|p| p.into_inner());
            db.playlists()
        };
        let rows = rows.unwrap_or_else(|e| {
            errors.push(format!("playlists: {e}"));
            vec![]
        });
        let (mut old, mut fresh) = (std::mem::take(&mut self.playlist_counts), HashMap::new());
        let mut out = Vec::with_capacity(rows.len());
        for p in rows {
            let counted = self.count_and_missing(
                r, &p.rules, &p.sort, p.limit_n, ext, &mut old, &mut fresh, gate,
            );
            match counted {
                Some((n, m)) => {
                    if m {
                        missing.push(p.id);
                    }
                    out.push((p, n));
                }
                None => {
                    // stopped: both halves stay for the next answer
                    old.extend(fresh);
                    self.playlist_counts = old;
                    return None;
                }
            }
        }
        self.playlist_counts = fresh;
        Some(out)
    }

    fn manage(&mut self, errors: &mut Vec<String>) -> ManageOut {
        let db = self.state.lock().unwrap_or_else(|p| p.into_inner());
        let mut out = ManageOut::default();
        let mut err = |what: &str, e: lco_state::Error| errors.push(format!("{what}: {e}"));
        let tc = db.tag_counts().unwrap_or_default();
        match db.tags() {
            Ok(t) => {
                out.tags = t
                    .into_iter()
                    .map(|t| {
                        let n = tc.get(&t.id).copied().unwrap_or(0);
                        (t, n)
                    })
                    .collect()
            }
            Err(e) => err("tags", e),
        }
        let sc = db.status_counts().unwrap_or_default();
        match db.statuses() {
            Ok(s) => {
                out.statuses = s
                    .into_iter()
                    .map(|s| {
                        let n = sc.get(&s.id).copied().unwrap_or(0);
                        (s, n)
                    })
                    .collect()
            }
            Err(e) => err("statuses", e),
        }
        let fc = db.custom_value_counts().unwrap_or_default();
        match db.custom_field_defs() {
            Ok(f) => {
                out.fields = f
                    .into_iter()
                    .map(|f| {
                        let n = fc.get(&f.id).copied().unwrap_or(0);
                        (f, n)
                    })
                    .collect()
            }
            Err(e) => err("custom fields", e),
        }
        out
    }

    fn rules(
        &mut self,
        r: &Req,
        rr: &RulesReq,
        ext: &dyn ExtFieldSource,
        ext_name: &dyn Fn(&str) -> Option<String>,
        names: &Names,
    ) -> RulesOut {
        let reg = self.reg.clone();
        let opts = ListOpts {
            show_hidden: r.show_hidden,
            limit: lco_rules::query::playlist_limit(rr.limit),
            scope: Scope::All,
            sort: Some(Sort::parse(&rr.sort).resolve(&reg)),
        };
        let c = self
            .q
            .prepare(&rr.rule, &reg, ext, r.identity_gen, r.now, &opts);
        let steam_n = self.q.steam_without_playtime().unwrap_or(0);
        match c {
            Ok(c) => {
                let mut view = lco_rules::view(&rr.rule, &c, &reg, names, steam_n, ext_name);
                let count = match self.q.count(&c, &opts, &self.clock) {
                    Ok(Timed::Done(n)) => Some(n),
                    Ok(Timed::TooSlow) => {
                        lco_rules::mark_too_slow(&mut view);
                        None
                    }
                    Err(_) => None,
                };
                RulesOut {
                    can_save: c.can_save(),
                    first_error: c.first_error().map(|d| d.message.to_string()),
                    view,
                    count,
                }
            }
            Err(e) => {
                let ids = lco_rules::Ids::load(self.q.conn()).unwrap_or_default();
                let zone = self.q.zone().clone();
                let c = lco_rules::compile(
                    &rr.rule,
                    &reg,
                    &lco_rules::CompileCtx {
                        zone: &zone,
                        now: r.now,
                        ids: &ids,
                    },
                );
                let mut view = lco_rules::view(&rr.rule, &c, &reg, names, steam_n, ext_name);
                if matches!(e, lco_rules::conn::Error::BuildTooSlow { .. }) {
                    lco_rules::mark_too_slow(&mut view);
                }
                RulesOut {
                    can_save: c.can_save(),
                    first_error: c.first_error().map(|d| d.message.to_string()),
                    view,
                    count: None,
                }
            }
        }
    }
}

/// [`Engine::answer`], with a panic turned into an answer that says so.
fn answer_caught(eng: &mut Engine, r: &Req) -> Out {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| eng.answer(r))).unwrap_or_else(|_| {
        Out {
            seq: r.seq,
            errors: vec!["the query thread stopped a request that panicked".into()],
            ..Default::default()
        }
    })
}

/// [`Engine::answer_counts`], with a panic turned into an answer that says so.
fn counts_caught(
    eng: &mut Engine,
    r: &Req,
    cached_only: bool,
    stop: &mut dyn FnMut() -> bool,
) -> Option<Out> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        eng.answer_counts(r, cached_only, stop)
    }))
    .unwrap_or_else(|_| {
        Some(Out {
            seq: r.seq,
            errors: vec!["the query thread stopped a request that panicked".into()],
            ..Default::default()
        })
    })
}

impl Req {
    /// The request without the counts of presets and playlists, and the counts alone (same seq),
    /// when it asks for them besides something the screen waits for (a list, facets, badges, the
    /// rule editor). The counts run over every stored rule: a data change (a play session ends, a
    /// tag is set) makes all of them run again, and the list must not wait for that
    /// (p4-rv1-code-2).
    pub fn split_counts(self) -> (Req, Option<Req>) {
        let urgent = self.list.is_some()
            || self.facets.is_some()
            || !self.badges.is_empty()
            || self.rules.is_some()
            || self.values_of.is_some()
            || self.manage;
        if !urgent || !(self.presets || self.playlists) {
            return (self, None);
        }
        let counts = Req {
            seq: self.seq,
            data_gen: self.data_gen,
            identity_gen: self.identity_gen,
            now: self.now,
            show_hidden: self.show_hidden,
            presets: self.presets,
            playlists: self.playlists,
            ext: self.ext.clone(),
            ..Default::default()
        };
        (
            Req {
                presets: false,
                playlists: false,
                ..self
            },
            Some(counts),
        )
    }
}

/// The query thread: owns the engine, answers the newest request, posts each answer.
pub struct Worker {
    tx: std::sync::mpsc::Sender<Req>,
}

impl Worker {
    /// Start `lco-query`. The engine opens on the thread; `post` takes every answer (or the error of
    /// the open, as an `Out` with only `errors`).
    pub fn start(
        state_db: PathBuf,
        pga_db: PathBuf,
        state: SharedState,
        post: impl Fn(Out) + Send + 'static,
    ) -> std::io::Result<Worker> {
        let (tx, rx) = std::sync::mpsc::channel::<Req>();
        std::thread::Builder::new()
            .name("lco-query".into())
            .spawn(move || {
                let mut eng = match Engine::open(&state_db, &pga_db, state) {
                    Ok(e) => e,
                    Err(e) => {
                        tracing::warn!("the query connection cannot be opened: {e}");
                        post(Out {
                            errors: vec![format!("open: {e}")],
                            ..Default::default()
                        });
                        return;
                    }
                };
                let mut next = None;
                loop {
                    let Some(mut r) = next.take().or_else(|| rx.recv().ok()) else {
                        break;
                    };
                    // only the newest queued request runs (9: after a build only the newest)
                    while let Ok(n) = rx.try_recv() {
                        r = n;
                    }
                    // the list, the facets and the badges first. The counts of the stored rules go
                    // with them when the cache has every one; else they follow in a second answer
                    // of the same seq, stopped when a newer request comes (review 1 of the build,
                    // p4-rv1-code-2)
                    let (now, counts) = r.split_counts();
                    let mut out = answer_caught(&mut eng, &now);
                    let mut later = None;
                    if let Some(c) = counts {
                        match counts_caught(&mut eng, &c, true, &mut || false) {
                            Some(o) => {
                                out.presets = o.presets;
                                out.playlists = o.playlists;
                                out.playlists_missing = o.playlists_missing;
                                out.errors.extend(o.errors);
                            }
                            None => later = Some(c),
                        }
                    }
                    post(out);
                    if let Some(c) = later {
                        let mut stop = || {
                            if next.is_none()
                                && let Ok(n) = rx.try_recv()
                            {
                                next = Some(n);
                            }
                            next.is_some()
                        };
                        if let Some(o) = counts_caught(&mut eng, &c, false, &mut stop) {
                            post(o);
                        }
                    }
                }
            })?;
        Ok(Worker { tx })
    }

    /// Queue a request; false when the thread is gone.
    pub fn send(&self, r: Req) -> bool {
        self.tx.send(r).is_ok()
    }
}

#[cfg(test)]
#[path = "query_tests.rs"]
mod tests;
