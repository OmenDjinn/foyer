> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 4 rules API (`lco-rules`), for the ui agent

Settled by the lead at 1fb53ba (the M4 rules merge, label p4-merge-rules; spec 12.1 "M1 exit").

Every signature below is copied from the code of branch `phase4` at 1fb53ba (made by
`~/Dev/sandbox/lco-p4/p4-merge-rules/gen_api.py`, the rules row's generator pointed at the merged tree,
which reads the files at `HEAD`; nothing is typed by hand). Doc comments are the code's own.
`lint_api_sigs_match` (`tests/lint/api_sigs.sh`) compares each whole item of the `rust` blocks (a fn up to its
`{` or `;`, a struct, enum or const whole, an impl header with the items inside it) with the source of
`lco-rules` and of `lco-core`'s `sort.rs` and `search.rs`. Bodies are left out: a block shows the signature
line up to its `{`; a struct whose fields are all private shows `// private fields`.

Every public item of `crates/lco-rules/src` (test modules left out) is in a block below, except these, which
the ui never uses: the SQL fragments `MEMBER_ID`, `TAG_MEMBER`, `CATEGORY_MEMBER`, `CATEGORY_LIVE`, `STATUS_KEY`, `STATUS_ORDER`, `UNCATEGORIZED` (the ui writes no SQL, 12.1) and the bucket lists `PLAYTIME_BUCKETS`, `SESSION_BUCKETS` (read through `FieldDef.buckets`). The generator exits 1 when any other public item is missing.

## Rules for the caller

* **One query thread, one connection (5.4, D71).** `lco-query` owns one `QueryConn` (`QueryConn::open` with
  state.db, pga.db and `Zone::system()`), never shared. It holds an `Arc<Registry>` from `RegistryHandle::current`.
  The ui rebuilds the registry (`Registry::build`) when the custom field definitions or the extension host's
  `generation()` change and swaps it with `RegistryHandle::publish`.
* **One request.** `prepare(rule, ..)` (ids, compile, `refresh`, the lazy tables the rule and the sort need),
  then `run`, `count` or `groups` with the returned `Compiled` and the same `ListOpts`. Facets compile the rule
  themselves (`facets(rule, ..)`, one query per facet with its own filter removed); call `refresh` first.
  `collection_counts` and `known_counts` read the tables as they are: call `refresh` first.
* **The 250 ms budget (5.4 step 5).** `Outcome::TooSlow` and `Timed::TooSlow` mean: keep the previous result and
  show `text::TOO_SLOW`; for the rule editor, `mark_too_slow(&mut view)`. A table build is never under the
  budget. A request that arrives during a build waits; after the build only the newest request runs (the
  bench case `play_build_with_queries_arriving` models this loop; the real one is the ui's `lco-query`).
* **The 2 s build limit (9, r28-RQ-10).** A build of `t_play` or of the field tables that runs over
  `BUILD_LIMIT` is stopped and rolled back (the old tables stay, one log line); the call that built (`prepare`,
  `smart_playlist`, `ensure`, `groups`, `facets`, `known_counts`, `run_hidden_sorted`,
  `steam_without_playtime`) returns `Error::BuildTooSlow`. Answer it as `TooSlow` (keep the previous result,
  show `text::TOO_SLOW` once); the next request builds again. `badges` never returns it (RU-50): an extension
  badge whose table fails to build or runs over the limit is absent for that call (one log line, one try per
  call) and every other badge of the window is answered; the next call builds again.
* **Cache (9).** `cache_key(&compiled, &opts, ext_prio_gen)` after `refresh` and after `set_search` or
  `clear_search` (the set of search keys is part of the key), then a `ResultCache<T>` of 16 per kind of result.
  For groups add the field: `cache_key(..)?.with_part(field)`. A `TooSlow` answer is never stored.
* **Search (r28-RQ-5).** The matcher stays `lco_core::search::filter` (phase 2, D44). Fill the accepted keys with
  `set_search(&keys)` before the query and `clear_search()` when the text is empty; the list predicate, counts
  and facets then include only those games. Rank by the matcher's order in Rust.
* **Sort (5.7).** `Sort::parse(stored)` reads the stored sort of a preset or playlist (and the old keys `name`,
  `recent`, `last_played`, `playtime`, `installed`), `to_json()` writes it, `next_x()` is X (Name, Last played,
  Playtime, Installed on), `resolve(&reg)` gives the `SortKey` for `ListOpts.sort`. Unknown is last both ways.
* **The old path (5.7, review 1).** Until the registry sort is wired, `hub.rs` must call
  `lco_core::sort::sort_games_in(&mut v, mode, self.sort_desc)` instead of `sort_games` plus `reverse()`: a
  reversed list puts the unknown games first.
* **Field lists (5.3, 5.7).** `known_counts(&reg, ext, show_hidden)` once per Library load or field change, then
  `rule_fields`, `group_fields`, `sort_fields` and `facet_fields` with `ext_name` (the extension's display name
  by id). Only `rule_fields` keeps fields with no value (count 0 is "no data yet"). The rule editor's field
  list is grouped by `FieldChoice.ns.group_label()` (`Choice.detail`: Game, Play, Metadata, Custom, Extension,
  Lutris, 6.10; `state.*` is under Game); `Ns::as_str` is the id prefix and is never shown. The order is the
  registry's: namespace, then label; custom fields in `custom_field_def.sort` order, then id (6.12, Move up and
  Move down), so the ui never sorts these lists again; after a move, rebuild the registry and publish it.
* **Groups and the limit (5.7).** `groups` holds the games of the list: the first `limit` games in list order
  (a playlist's `limit_n`, else `DEFAULT_LIMIT`), and `Grouped.more` is true when more games match, as
  `Outcome::Rows.more`. Facets are not cut by the limit: a facet counts the result with its own filter
  removed (5.7), which is another list.
* **Presets (D13).** `FilterState::from_preset(rules, group_by, sort)`, `to_preset()` for the three columns of
  data's `save_preset`/`update_preset`, `is_dirty(&applied)` for "Modified". Search text is not part of it.
* **Playlists (D37).** `smart_playlist(rule, sort, limit_n, ..)` with data's `Playlist` row; the diags of the
  returned `Compiled` mark missing nodes. Never stored as member rows. Its count is `count` with the same
  `ListOpts` (`limit: playlist_limit(limit_n)`): cut at `limit_n` like the list.
* **The Hidden view (5.7, 6.6).** `refresh`, then `run_hidden(clock)` in name order or
  `run_hidden_sorted(Some(&key), &reg, ext, clock)` for X; it builds what the sort reads (`t_play` for Playtime
  and Last played). Its n is `collection_counts(..).hidden`.
* **Badges (5.8).** `badges(&window_keys, &specs, &running, ..)` for the visible window only, after `refresh`.
  `BadgeSpec` is data's `BadgeDef` row (its `rule` is `None` for core) or an extension's `[[badge]]`; `running`
  holds the keys the launch tracker reports. Check an extension badge rule with `check_badge_rule` at load.
* **Rule editor (6.10).** `view(rule, &compiled, &reg, &Names::load(q.conn())?, q.steam_without_playtime()?,
  &ext_name)` gives the rows, with the same `ext_name` as `rule_fields`, so a row and the sentence name an
  extension field as the field picker does ("<extension name>: <label>", 5.3). `Compiled::can_save()` is
  `Rules.can-save`; `value_text` is display only and never read back; the ui shows it as it is (numbers with
  `.` as the decimal mark, as every number of the app: one display locale in phase 4, RU-49).
  The errors that block Save (`DiagKind::is_error`): `Reversed` ("From is after To"), `AgeRange`,
  `EmptyText` (an empty `contains` or `starts_with` text) and `EmptyList` (an empty `in`, `has_all` or
  `has_none` list: the multi-toggle picker needs at least one value, 6.10; the lead at the rules merge).
* **The editor's chain (6.10, 5.2, D44).** The operator picker lists `editor_ops(def)` (labels from `op_label`):
  `FieldDef.ops` without `in` on a text, number, duration or rating field, and only `contains` and
  `starts_with` on `core.name`. `FieldDef.ops` is the validator's list and never the picker's (a stored rule
  with any of its operators compiles). A stored leaf whose `op` is not in `editor_ops` (a text or number `in`,
  an `eq` on `core.name`) is shown read-only and changes only when the user picks another operator.
  `Op::takes_no_value` ends the chain after the operator; `Op::takes_list` among the offered operators (an
  enum `in`, `has_all`, `has_none`) opens the multi-toggle picker. Write a leaf's `op` with `Op::as_str`.
* **Number entry (5.2).** The typed text goes through `parse_number_text` (a typed `,` is the decimal mark;
  `None`: the entry refuses the text and shows its error) and is stored as `number_json(n)`; a duration is
  typed in hours and stored in seconds. The rule never holds a locale format (`rules_numbers_invariant`).
* **Date entry (5.2).** A typed date is stored only when `is_period(text)` (`YYYY`, `YYYY-MM`, `YYYY-MM-DD`)
  and `zone.period(text)` is `Some` (a real local day): `compile` only warns about a bad date (it does not
  block Save), so the editor never saves such text. `age_gt`/`age_lt` days are whole numbers from 0 to
  `AGE_MAX_DAYS`; a text value is at most `MAX_TEXT_CHARS` characters (D30). The other caps
  (`MAX_DEPTH`, `MAX_NODES`, `MAX_LIST`, `MAX_LIST_TOTAL`, `MAX_JSON_BYTES`) make a rule `Damaged`.
* **The Details page (5.4).** The value shown for an extension or metadata field is
  `best_value(&rows, &ext.source_priorities())` over that game's `field_value` rows of the field (one
  `FieldRow` each): the same order as `t_field_best`, so the page shows the value rules, facets and groups use.
* **Cache and the lazy tables (9).** The key holds what `t_play` and the field tables were built for when the
  query reads them, so a commit between `prepare` and `cache_key` gives a new key on the next request
  (verification 2). Take the key after `prepare`, as above.

## Registry

```rust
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

    /// The group word of the rule editor's field list (`Choice.detail`, 6.10): Game, Play, Metadata,
    /// Custom, Extension, Lutris. The console's own per-game state (`state.*`) is under Game.
    pub fn group_label(self) -> &'static str {
}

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

    /// A rule leaf on this field reads `t_field_best` (5.4: built lazily).
    pub fn reads_field_best(&self) -> bool {

    /// A date stored as unix seconds (`[t, t+1)`), not as partial ISO text.
    pub fn is_timestamp(&self) -> bool {

    /// May a rule leaf name this field at all?
    pub fn is_rule_field(&self) -> bool {
}

/// What the registry reads besides its built-in fields (5.3, M0 contract).
pub struct RegistryInputs<'a> {
    pub custom: &'a [CustomFieldDef],
    pub ext: &'a dyn ExtFieldSource,
}

/// The table of fields. Immutable; rebuilt as a whole and swapped through a [`RegistryHandle`].
#[derive(Debug)]
pub struct Registry {
    // private fields
}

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

    /// The field with this id. A leaf's `field` text is looked up here and never placed in SQL.
    pub fn get(&self, id: &str) -> Option<&FieldDef> {

    /// The extension that declared an extension field.
    pub fn ext_id(&self, id: &str) -> Option<&str> {

    /// The label a list shows (5.3 "Labels"): "<extension name>: <label>" for an extension field, cut to
    /// [`LABEL_MAX_CHARS`] characters in total; the field's label otherwise. `ext_name` gives the display
    /// name of an extension by its id (the extension id when it gives none).
    pub fn display_label(&self, id: &str, ext_name: &dyn Fn(&str) -> Option<String>) -> String {

    /// Every field, in a stable order: namespace, then label; custom fields in the user's order
    /// (`custom_field_def.sort`, then id, 6.12).
    pub fn fields(&self) -> &[FieldDef] {

    /// (field id, why) of the extension and custom fields that were left out.
    pub fn skipped(&self) -> &[(String, String)] {

    /// Changes with every rebuild.
    pub fn generation(&self) -> u64 {

    /// `ExtFieldSource::generation()` at the time of the build.
    pub fn ext_generation(&self) -> u64 {

    /// The ids of the set fields that read `t_field_member` (the rows of `t_set_field`, 5.4).
    pub fn member_fields(&self) -> Vec<&str> {
}

/// The published registry: a query thread calls [`RegistryHandle::current`] once and keeps that `Arc`
/// for the whole query (5.3, the snapshot rule). A `RwLock` around an `Arc` is the "ArcSwap-style cell":
/// a reader holds the lock only for the clone of the pointer.
#[derive(Debug)]
pub struct RegistryHandle {
    // private fields
}

impl RegistryHandle {
    pub fn new(r: Registry) -> RegistryHandle {

    /// The registry now. Holders of an older `Arc` keep theirs.
    pub fn current(&self) -> Arc<Registry> {

    /// Swap in a new registry.
    pub fn publish(&self, r: Registry) {
}
```

## Compiling a rule

```rust
/// Group depth (5.6): the root group is depth 1.
pub const MAX_DEPTH: usize = 6;

/// Nodes in one rule, the root group included.
pub const MAX_NODES: usize = 64;

/// Values in one `in`, `has_all` or `has_none` list.
pub const MAX_LIST: usize = 200;

/// Values in all lists of one rule (D30).
pub const MAX_LIST_TOTAL: usize = 400;

/// Characters of one text value.
pub const MAX_TEXT_CHARS: usize = 200;

/// Bytes of the rule JSON.
pub const MAX_JSON_BYTES: usize = 32 * 1024;

/// The rule format version this build writes (`v`).
pub const RULE_VERSION: i64 = 1;

/// What the compiler needs from the time and the database besides the registry.
pub struct CompileCtx<'a> {
    pub zone: &'a Zone,
    /// Unix seconds now: `age_*` bounds count from the local day of this.
    pub now: i64,
    /// The tag ids, category registry ids and status keys that exist (D46).
    pub ids: &'a Ids,
}

/// Validate and compile a stored rule (pipeline 5.4 steps 1 to 3). Never fails and never panics.
pub fn compile(rule: &str, registry: &Registry, ctx: &CompileCtx) -> Compiled {

/// The compiled rule.
#[derive(Debug, Clone)]
pub struct Compiled {
    /// One boolean expression over `v` (`v_game`); `NULL` for a damaged rule.
    pub expr: String,
    /// The bound values of `?1` to `?n` in `expr`.
    pub params: Vec<SqlValue>,
    pub diags: Vec<NodeDiag>,
    pub needs: Needs,
    /// The local day (`YYYY-MM-DD`) the `age_*` bounds were computed for, when the rule has an `age_*`
    /// leaf: part of the result-cache key (section 9), so such a result changes at local midnight and
    /// not before. `None` for every other rule.
    pub day_key: Option<String>,
    pub state: RuleState,
    /// The rule has a `play.*` leaf (the "N Steam games have no playtime yet" hint, 5.5).
    pub has_play_leaf: bool,
}

impl Compiled {
    /// May the editor save this rule? Hard errors stop a save (5.4 step 1): a damaged or newer rule, a
    /// reversed `between`, bad `age_*` days, an empty `contains` or `starts_with` text and an empty
    /// `in`, `has_all` or `has_none` list ([`DiagKind::is_error`]). A missing node and a wrong operator
    /// or value shape are warnings: the node never matches and the rule can still be saved (6.10 step 5,
    /// decision RU-17).
    pub fn can_save(&self) -> bool {

    /// The first diag that blocks a save (its message is the Save row's hint, 6.10).
    pub fn first_error(&self) -> Option<&NodeDiag> {

    /// The message of `Rules.error` for a damaged rule (5.6).
    pub fn error(&self) -> Option<&'static str> {
}

/// The state of the whole rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleState {
    Ok,
    /// `v` is not 1: read as far as understood; saving is blocked until the user converts (5.6).
    Newer,
    Damaged(Damage),
}

/// Why a rule is *Rule damaged* (5.6). Such a rule matches nothing and its stored text is not changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Damage {
    TooLarge,
    NotJson,
    /// `{}`, `[]`, a leaf, a string.
    NotAGroup,
    TooDeep,
    TooManyNodes,
    ListTooLong,
    TooManyValues,
    TextTooLong,
}

/// Why one node is NULL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagKind {
    /// Unknown field, or a tag, status or category id that does not exist.
    Missing,
    /// Unknown operator, or one the type does not allow.
    BadOp,
    /// Value of the wrong shape.
    BadValue,
    /// Neither a group nor a leaf.
    BadNode,
    /// `between [a, b]` with `a` after `b`.
    Reversed,
    /// `age_*` days that are not a whole number from 0 to 36500.
    AgeRange,
    /// An empty text for `contains` or `starts_with` (6.10): it would match every game with a known value.
    EmptyText,
    /// An empty list for `in`, `has_all` or `has_none` (6.10: the picker needs at least one value; the
    /// lead at the rules merge, RU-5 corrected).
    EmptyList,
}

impl DiagKind {
    /// An error blocks Save in the editor (`RuleNode.error`, 6.10): `between` with From after To,
    /// `age_*` days out of range, an empty text for `contains` or `starts_with`, and an empty list for
    /// `in`, `has_all` or `has_none`. The others are
    /// warnings (`RuleNode.warning`) or a missing node (`RuleNode.missing`): the node is NULL and the rule
    /// may be saved.
    pub fn is_error(self) -> bool {
}

/// A per-node message. `path` is the child indexes from the root (`[]` is the root).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeDiag {
    pub path: Vec<usize>,
    pub kind: DiagKind,
    pub message: &'static str,
}

/// Which lazily built tables the rule reads (5.4, D71).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Needs {
    /// `t_play`
    pub play: bool,
    /// `t_source_prio`, `t_set_field`, `t_field_best`, `t_field_member`
    pub field: bool,
}
```

## Values, operators and types

The editor's operator picker and value entry (6.10) and the Details page (5.4) use these; they are the code
the rules tests run (`rules_numbers_invariant`, `rules_date_ranges`, `rules_field_best_priority`).

```rust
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

    /// A number, a duration or a rating: compared as numbers.
    pub fn is_numeric(self) -> bool {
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

    /// The JSON spelling.
    pub fn as_str(self) -> &'static str {

    /// The operators whose value is a list that counts toward the list caps of 5.6.
    pub fn takes_list(self) -> bool {

    /// `is_null` and `is_not_null` have no value.
    pub fn takes_no_value(self) -> bool {
}

/// Parse a number the user typed (5.2): optional `-`, digits, optional `.` and digits. A `,` typed as
/// the decimal mark on a locale layout is taken as `.`, so `1,5` is 1.5 and the stored JSON never
/// carries a locale format. Anything else (a thousands mark, a space, an exponent, `+`, `.5`, `1.`)
/// is `None`, and the editor refuses it.
pub fn parse_number_text(typed: &str) -> Option<f64> {

/// The JSON value a number is stored as in a rule: an integer when it is whole, else a float. JSON
/// numbers have no locale.
pub fn number_json(n: f64) -> serde_json::Value {

/// One `field_value` row of a game and field, as the Details page reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldRow {
    pub source: String,
    pub v_text: Option<String>,
    pub v_num: Option<f64>,
    pub is_override: bool,
    pub as_of: Option<i64>,
    pub fetched_at: i64,
}

/// The row that `t_field_best` picks for a game and field (5.4): override first, then the source's
/// `[metadata]` priority (0 when it has none), then the newest `as_of` (none is oldest), then the
/// newest `fetched_at`, then the source name (decision RU-8). The Details page calls this, so it shows
/// the same value that rules, facets and groups use.
pub fn best_value<'a>(rows: &'a [FieldRow], prio: &[SourcePriority]) -> Option<&'a FieldRow> {

/// The most days an `age_*` leaf may name (5.2).
pub const AGE_MAX_DAYS: i64 = 36_500;

/// The user's time zone, fixed for the life of a query connection.
#[derive(Clone, Debug)]
pub struct Zone(TimeZone);

impl Zone {
    /// The local start of a calendar day, as unix seconds. Where a daylight-saving gap swallows local
    /// midnight, the day starts at the first instant after the gap.
    pub fn day_start(&self, d: Date) -> Option<i64> {

    /// The local calendar day of a unix time.
    pub fn date_of(&self, unix: i64) -> Option<Date> {

    /// The `[start, end)` of a `YYYY`, `YYYY-MM` or `YYYY-MM-DD` period; `None` for any other text
    /// (the node is then "wrong shape", or the stored value unknown).
    pub fn period(&self, iso: &str) -> Option<(i64, i64)> {

    /// `B` of `age_gt` and `age_lt` (5.2): the local midnight `days` calendar days before the local day of
    /// `now`. `None` when `days` is out of range.
    pub fn midnight_days_before(&self, now: i64, days: i64) -> Option<i64> {
}

/// Is this text one of the three ISO forms of a valid period?
pub fn is_period(iso: &str) -> bool {
```

## The query connection

```rust
/// The query budget of 5.4 step 5 (D30). Table builds are outside it.
pub const QUERY_BUDGET: Duration = Duration::from_millis(250);

/// The limit of one build of `t_play` or of the field tables (9, the `lco-query` row, r28-RQ-10); the
/// bench measures a build at about 100 ms at 5000 games (`play_field_build`).
pub const BUILD_LIMIT: Duration = Duration::from_secs(2);

/// Rows kept when a rule has no `limit_n` (5.6), and the most it may keep.
pub const DEFAULT_LIMIT: u32 = 5000;

/// The time source of the query budget (`run(.., clock)`, revision 4, r28-TG-14): a test passes a fake
/// clock that jumps.
pub trait Clock: Send + Sync {
    /// Monotonic time since any fixed origin.
    fn now(&self) -> Duration;
}

/// The real clock.
#[derive(Debug, Clone, Copy)]
pub struct SystemClock {
    // private fields
}

impl SystemClock {
    pub fn new() -> SystemClock {
}

/// Errors of the query connection.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("state.db: {0}")]
    State(#[from] lco_state::Error),
    /// A group-by or a facet named a field the registry does not have, or that cannot group.
    #[error("no such field to group by: {0}")]
    UnknownField(String),
    /// A table build failed and was rolled back; the previous tables stay.
    #[error("building {table} failed at `{statement}`: {message}")]
    Build {
        table: &'static str,
        statement: String,
        message: String,
    },
    /// A table build ran over [`BUILD_LIMIT`] and was stopped; the previous tables stay. The caller
    /// answers this request as [`Outcome::TooSlow`]: it keeps the previous result and shows
    /// [`crate::text::TOO_SLOW`].
    #[error("building {table} took over 2 s and was stopped")]
    BuildTooSlow { table: &'static str },
}

pub type Result<T> = std::result::Result<T, Error>;

/// The one list predicate (5.7, D77) over `t_game` as `g`, shared by the list, group-by, facets and
/// counts, so a count and the cards of the same tab agree. Only installed games are listed (R3-1); a
/// stale game (`cats_stale = 1`) is in no list but the Hidden view (D64); with a search active the keys
/// of `temp.search` are one more condition (r28-RQ-5).
pub fn list_predicate(show_hidden: bool, search_active: bool) -> &'static str {

/// The Hidden view (5.7, 6.6): the installed hidden games and the installed games whose hidden state is
/// unknown (`hidden = 1 OR hidden IS NULL`, D64). It ignores the Library's filter, preset, search and tab.
pub const HIDDEN_VIEW_PREDICATE: &str = "g.installed = 1 AND (g.cats_stale = 1 OR EXISTS (SELECT 1 FROM t_hidden h WHERE h.game_id = g.id))";

/// Options of a list query, and of the groups, facets and counts of the same view (5.7: one list
/// predicate, so a count and the cards agree).
#[derive(Debug, Clone, Default)]
pub struct ListOpts {
    /// The Library setting "show hidden games".
    pub show_hidden: bool,
    /// `limit_n`; at most [`DEFAULT_LIMIT`].
    pub limit: Option<u32>,
    /// The tab the list is for (a category, Favourites) besides the rule.
    pub scope: Scope,
    /// The order; `None` is the name order (`v.sort_name COLLATE LCO_NAT`, then the key).
    pub sort: Option<crate::sort::SortKey>,
}

/// The tab a list, a group-by or a count is for, besides its rule (5.7). A category tab and its count
/// use the same join of `t_link` and `console_category` (the registry id), so they agree.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Scope {
    /// The whole Library.
    #[default]
    All,
    /// A category tab by its registry id (`console_category.id`).
    Category(i64),
    /// The built-in Favourites tab (the Lutris `favorite` link, `t_fav`).
    Favourites,
}

/// The answer of a list query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The game keys in list order; `more` when the limit cut the list.
    Rows { keys: Vec<String>, more: bool },
    /// The 250 ms budget ran out (5.4 step 5): the caller keeps the previous result and shows
    /// [`crate::text::TOO_SLOW`] on the rule.
    TooSlow,
}

/// The answer of a query that runs under the 250 ms budget: its value, or "too slow" (5.4 step 5); the
/// caller keeps the previous result and shows [`crate::text::TOO_SLOW`].
#[derive(Debug, Clone, PartialEq)]
pub enum Timed<T> {
    Done(T),
    TooSlow,
}

impl<T> Timed<T> {
    /// The value, `None` when the query was too slow.
    pub fn done(self) -> Option<T> {
}

/// What [`QueryConn::refresh`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refresh {
    /// Nothing changed.
    Fresh,
    /// The pga tables were copied again.
    Rebuilt,
    /// The copy failed and was rolled back; the previous tables stay and [`QueryConn::last_error`] is
    /// set. The next try is on the next stamp change (no retry loop).
    Failed,
}

/// What identifies one state of pga.db (5.4, D63): the mtime and size of `pga.db` and `-wal` and
/// `PRAGMA pga.data_version`. The file change counter (header offset 24) is in it through
/// `data_version`: SQLite reads the counter at the start of every read transaction and moves
/// `data_version` when another connection, of any process, committed. The header is never read through
/// a file handle of our own: closing one drops every POSIX lock this process holds on pga.db, the
/// console's own pga writer's included (SQLite "How To Corrupt", 2.2; verification 1, defects-1).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PgaStamp {
    // private fields
}

/// How many times each table was built, and `t_game_gen`: for tests, the benches and the log.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BuildStats {
    pub pga_builds: u64,
    pub play_builds: u64,
    pub field_builds: u64,
    /// Moves only when the sorted `(game_key, runner, store)` of `t_game` changed (r28-RQ-2); brought up to
    /// date when `t_play` or the field tables are checked.
    pub t_game_gen: u64,
}

/// One query connection. It belongs to one thread (`lco-query`); queries and builds never overlap.
pub struct QueryConn {
    // private fields
}

impl QueryConn {
    /// Open state.db read-only, attach pga.db read-only as `pga`, register the functions and the
    /// collation, and create the empty temp tables. Nothing is copied until [`QueryConn::refresh`].
    pub fn open(state_db: &Path, pga_db: &Path, zone: Zone) -> Result<QueryConn> {

    /// The zone of `lco_date_start`, `lco_date_end` and the compile context.
    pub fn zone(&self) -> &Zone {

    /// The connection, for reads that are not rule queries (the ids of [`crate::Ids::load`]).
    pub fn conn(&self) -> &Connection {

    pub fn stats(&self) -> BuildStats {

    /// The footer line and the failing statement of the last failed pga copy; cleared by a good copy.
    pub fn last_error(&self) -> Option<&str> {

    /// The state epoch (D71): `PRAGMA data_version` of state.db on this connection.
    pub fn state_epoch(&self) -> Result<i64> {

    /// The pga stamp now.
    pub fn pga_stamp(&self) -> Result<PgaStamp> {

    /// Copy the pga facts again when the pga stamp or the identity epoch (`identity_gen`, the in-process
    /// counter `lco-library` bumps after an identity scan that wrote) changed. The copy is one read
    /// transaction; the stamp is read before and after it, and a change during the copy makes one more
    /// copy (D63).
    pub fn refresh(&mut self, identity_gen: u64) -> Result<Refresh> {

    /// Build the lazily built tables a compiled rule needs, when their key changed (5.4, D71): `t_play` on
    /// (play epoch, `t_game_gen`), the field tables on (field epoch, `ext_prio_gen`, `t_game_gen`, the
    /// registry's set fields).
    pub fn ensure(
        &mut self,
        needs: Needs,
        registry: &Registry,
        ext: &dyn ExtFieldSource,
    ) -> Result<()> {

    /// The games for which a search is active (r28-RQ-5): the keys the Rust matcher accepted. They join
    /// the list predicate; [`QueryConn::clear_search`] ends it. The set of keys is part of
    /// [`QueryConn::cache_key`], so a new search text never gets the previous search's result.
    pub fn set_search(&mut self, keys: &[String]) -> Result<()> {

    pub fn clear_search(&mut self) -> Result<()> {

    /// The window of games the badges are asked for (5.8).
    pub fn set_visible(&mut self, keys: &[String]) -> Result<()> {

    /// Run a compiled rule over the Library list (5.4 steps 4 and 5): the list predicate, the scope, the
    /// rule, the sort of `opts` (5.7), `limit_n` or 5000 rows. The caller has called
    /// [`QueryConn::refresh`] and [`QueryConn::ensure`] for this rule (and for the sort field, which
    /// [`QueryConn::prepare`] does). The query is aborted when it runs over [`QUERY_BUDGET`] on `clock`;
    /// the connection stays usable.
    pub fn run(
        &mut self,
        c: &Compiled,
        opts: &ListOpts,
        clock: &Arc<dyn Clock>,
    ) -> Result<Outcome> {

    /// The Hidden view (5.7, 6.6): a flat list of the installed hidden games and the stale ones, with no
    /// rule, no scope and no search; only the sort applies. Call [`QueryConn::refresh`] first.
    pub fn run_hidden(&mut self, clock: &Arc<dyn Clock>) -> Result<Outcome> {

    /// [`QueryConn::run_hidden`] in the order of `sort` (X on the Hidden view, 6.6). It builds the lazy
    /// tables the sort reads (`t_play` for Playtime and Last played, the field tables for a metadata
    /// field) when their key changed, as [`QueryConn::prepare`] does for a list. Call
    /// [`QueryConn::refresh`] first.
    pub fn run_hidden_sorted(
        &mut self,
        sort: Option<&crate::sort::SortKey>,
        registry: &Registry,
        ext: &dyn ExtFieldSource,
        clock: &Arc<dyn Clock>,
    ) -> Result<Outcome> {

    /// N of the hint "N Steam games have no playtime yet and are not counted" (5.5): the Steam games
    /// (service or runner `steam`) of `t_game` whose total is unknown, an uninstalled one included
    /// (`rules_play_steam_uninstalled`; decision RU-10). Builds `t_play` when its key changed.
    pub fn steam_without_playtime(&mut self) -> Result<u64> {
}
```

## Lists, counts, groups, facets, playlists

```rust
/// Groups shown at most (5.7); the rest fold into one group "More".
pub const MAX_GROUPS: usize = 500;

/// Values of one facet at most (5.7); a search box finds the others.
pub const MAX_FACET_VALUES: usize = 100;

/// The title of the group of games whose value is unknown (always the last group).
pub const NO_VALUE: &str = "No value";

/// The title of the group that holds the groups after the first [`MAX_GROUPS`].
pub const MORE: &str = "More";

/// The label of a facet's Unknown row.
pub const UNKNOWN: &str = "Unknown";

/// The label of an extension field's Unknown row (8.1: values exist only for games that were fetched).
pub const NO_DATA_YET: &str = "No data yet";

/// Fields that are in none of the group, sort and facet lists before phase 10, whatever their counts
/// (5.3: console sessions are empty until then).
pub const NOT_LISTED_BEFORE_PHASE_10: &[&str] = &["play.sessions"];

/// One group of a grouped view (`Section`, 7.1).
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// `<field id>:<value>`; the unknown group is `<field id>!none` and "More" is `<field id>!more`.
    pub id: String,
    pub title: String,
    /// The value as text (`Section.value`): an option or status key, a tag or category id, a member, the
    /// year, the lower end of a range; empty for "No value" and "More".
    pub value: String,
    /// The "No value" group.
    pub unknown: bool,
    /// The games of the group in list order. A game of a set field is in each of its groups (D14).
    pub keys: Vec<String>,
}

/// A grouped view: `Section.games` is authoritative and `keys` is the de-duplicated union in view order
/// (`Library.games`, 6.8).
#[derive(Debug, Clone, PartialEq)]
pub struct Grouped {
    pub field: String,
    /// The field groups as ranges (a number, duration or rating field, D54): `Choice.detail` "ranges".
    pub ranges: bool,
    pub groups: Vec<Group>,
    pub keys: Vec<String>,
    /// The list was cut at its limit (a playlist's `limit_n`, else [`crate::conn::DEFAULT_LIMIT`]), as
    /// `Outcome::Rows.more`: more games match than the sections hold. Not the "More" group.
    pub more: bool,
}

/// One row of a facet (`FacetValue`, 7.1).
#[derive(Debug, Clone, PartialEq)]
pub struct FacetValue {
    /// What a toggle stores: an option or status key, a tag or category id, `true` or `false`; empty for
    /// the Unknown row.
    pub value: String,
    pub label: String,
    /// Games of the current result with this facet's own filter removed (5.7).
    pub count: u64,
    /// The Unknown row (always the last row; absent for `state.tag` and `lutris.category`).
    pub unknown: bool,
}

/// The `min`, `max` and step of a ranged facet (numbers, durations, ratings and dates; dates as unix
/// seconds of their local start).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FacetRange {
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

/// One facet of the filter panel.
#[derive(Debug, Clone, PartialEq)]
pub struct Facet {
    pub field: String,
    pub kind: FacetKind,
    /// Values, then the Unknown row. A ranged facet holds exactly the Unknown row.
    pub values: Vec<FacetValue>,
    /// A ranged facet's known span; `None` when no game of the result has a value, or not ranged.
    pub range: Option<FacetRange>,
    /// More values than [`MAX_FACET_VALUES`] matched; the search box finds them.
    pub more: bool,
}

/// The counts of the tab strip and the Categories page (5.7): each one query, all with the list
/// predicate, so each equals the length of its list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CollectionCounts {
    pub all: u64,
    pub favourites: u64,
    /// The n of "Hidden games (n)": the Hidden view's length (installed hidden and stale games; no search).
    pub hidden: u64,
    /// By registry id (`console_category.id`). A category with no listed game has no entry (count 0).
    pub categories: BTreeMap<i64, u64>,
}

/// One field of a list (`Choice`, 7.1): the rule editor's field picker, the group modes, the sorts and
/// the facets.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldChoice {
    pub id: String,
    /// "<extension name>: <label>" for an extension field, cut to 60 characters (5.3 "Labels").
    pub label: String,
    /// The namespace; `ns.group_label()` is `Choice.detail` of the rule editor's field picker (6.10).
    pub ns: Ns,
    /// Games with a known value (the picker's `Choice.count`; 0 is "no data yet").
    pub count: u64,
    /// Groups as ranges (`Choice.detail` "ranges" of a group mode).
    pub ranges: bool,
}

impl QueryConn {
    /// Prepare one request (5.4 steps 1 to 3): read the ids that exist (D46), compile the rule, copy the
    /// pga facts when the stamp or `identity_gen` moved, and build the lazy tables the rule and the sort of
    /// `opts` read. [`QueryConn::run`], [`QueryConn::count`] and [`QueryConn::groups`] then take the
    /// returned rule. A failed pga copy keeps the previous tables ([`QueryConn::last_error`]).
    pub fn prepare(
        &mut self,
        rule: &str,
        reg: &Registry,
        ext: &dyn ExtFieldSource,
        identity_gen: u64,
        now: i64,
        opts: &ListOpts,
    ) -> Result<Compiled> {

    /// The number of games [`QueryConn::run`] would list for `c` and `opts`: a playlist's, a preset's and
    /// the rule editor's count (5.7, 6.10). A playlist's `limit_n` (`opts.limit`) cuts it as it cuts the
    /// list, so the tab and its count agree; without one, the 5000-row cap of the list does not apply
    /// (the list says `more`).
    pub fn count(
        &mut self,
        c: &Compiled,
        opts: &ListOpts,
        clock: &Arc<dyn Clock>,
    ) -> Result<Timed<u64>> {

    /// Group the result of `c` by `field` (5.7, D54): one group per value of a scalar field, one per year
    /// of a date, fixed buckets for the known core numbers and five equal ranges over the whole library
    /// for any other number, duration or rating; a game of a set field is in each of its groups; unknown
    /// is the last group "No value"; at most [`MAX_GROUPS`] groups, the rest in "More". Within a group the
    /// games keep the order of `opts.sort`. The Hidden view is never grouped (5.7).
    pub fn groups(
        &mut self,
        c: &Compiled,
        field: &str,
        reg: &Registry,
        ext: &dyn ExtFieldSource,
        opts: &ListOpts,
        clock: &Arc<dyn Clock>,
    ) -> Result<Timed<Grouped>> {

    /// The facets of the filter panel for `fields` (5.7): for each, the values with the number of games of
    /// the current result **with that facet's own filter removed** (the children of the root `all` group
    /// whose leaves all name the field), the list predicate, the scope and the search kept. One query per
    /// facet. Every facet ends with its Unknown row except `state.tag` and `lutris.category`; a ranged
    /// facet gives `min`, `max` and a step and holds only that row. `search` keeps the values of one facet
    /// whose label contains the text (folded, D44) before the cap of [`MAX_FACET_VALUES`].
    #[allow(clippy::too_many_arguments)]
    pub fn facets(
        &mut self,
        rule: &str,
        fields: &[&str],
        search: Option<(&str, &str)>,
        reg: &Registry,
        ext: &dyn ExtFieldSource,
        now: i64,
        opts: &ListOpts,
        clock: &Arc<dyn Clock>,
    ) -> Result<Timed<Vec<Facet>>> {

    /// The counts of the built-in tabs and of every category (5.7): one query each, the category counts
    /// one `GROUP BY` over `t_link` joined to the registry, all with the list predicate (and the search
    /// when one is active). The hidden count is the Hidden view's, which ignores the search (6.6).
    pub fn collection_counts(&mut self, show_hidden: bool) -> Result<CollectionCounts> {

    /// For every field of `reg`, the number of listed games (the list predicate without the search) with
    /// a known value (5.3 "Which lists a field appears in"): the picker's count and the filter of
    /// [`group_fields`], [`sort_fields`] and [`facet_fields`]. A set field counts the games with at least
    /// one member (an empty set is a known state, but it gives nothing to group or filter by). Builds
    /// `t_play` and the field tables when they are due; the caller has called [`QueryConn::refresh`].
    pub fn known_counts(
        &mut self,
        reg: &Registry,
        ext: &dyn ExtFieldSource,
        show_hidden: bool,
    ) -> Result<BTreeMap<String, u64>> {

    /// A smart playlist (5.8, D37): its rule, its stored sort and `limit_n` (`None` or 0: no limit, at most
    /// 5000 rows), evaluated now; never stored as member rows. The compiled rule carries the per-node
    /// diags (a deleted tag, status or category is a `missing` node, 5.6).
    #[allow(clippy::too_many_arguments)]
    pub fn smart_playlist(
        &mut self,
        rule: &str,
        sort: &str,
        limit_n: Option<i64>,
        reg: &Registry,
        ext: &dyn ExtFieldSource,
        identity_gen: u64,
        now: i64,
        show_hidden: bool,
        clock: &Arc<dyn Clock>,
    ) -> Result<(Compiled, crate::conn::Outcome)> {
}

/// `limit_n` of a playlist as a row limit: `None` and 0 are no limit (the 5000 rows of 5.6), larger values
/// are cut to 5000, a negative one is no limit.
pub fn playlist_limit(limit_n: Option<i64>) -> Option<u32> {

/// The rule with the facet's own filter removed (5.7): the children of the root `all` group that are a
/// leaf on `field`, or a group whose children are all leaves on `field` (a toggle's `none` group, 5.8).
/// `None` when the root is not an `all` group (nothing to remove: the rule is used as it is).
pub fn without_field(rule: &str, field: &str) -> Option<String> {

/// The rule editor's field picker (5.3 "Labels"): every rule field, in the registry's order, with its
/// count (0 is "no data yet"). `ext_name` gives an extension's display name by its id.
pub fn rule_fields(
    reg: &Registry,
    counts: &BTreeMap<String, u64>,
    ext_name: &dyn Fn(&str) -> Option<String>,
) -> Vec<FieldChoice> {

/// `Library.group-modes` (5.3, 5.7): the groupable fields with at least one known value ("None" is the
/// caller's first row).
pub fn group_fields(
    reg: &Registry,
    counts: &BTreeMap<String, u64>,
    ext_name: &dyn Fn(&str) -> Option<String>,
) -> Vec<FieldChoice> {

/// `Library.sorts` (5.7): the sortable fields with at least one known value.
pub fn sort_fields(
    reg: &Registry,
    counts: &BTreeMap<String, u64>,
    ext_name: &dyn Fn(&str) -> Option<String>,
) -> Vec<FieldChoice> {

/// The facets of the filter panel (5.7): the fields with a facet and at least one known value.
pub fn facet_fields(
    reg: &Registry,
    counts: &BTreeMap<String, u64>,
    ext_name: &dyn Fn(&str) -> Option<String>,
) -> Vec<FieldChoice> {
```

## Sort

```rust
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

impl Sort {
    pub fn new(field: &str, desc: bool) -> Sort {

    /// Read a stored sort: the JSON form, or a phase 2 key (`name`, `recent`, `last_played`, `playtime`,
    /// `installed`). `{}`, an empty text and anything else are the name order; never an error.
    pub fn parse(text: &str) -> Sort {

    /// The phase 2 keys (`SortMode::key`) and `recent`, with the direction each had.
    pub fn from_key(key: &str) -> Option<Sort> {

    /// The stored form.
    pub fn to_json(&self) -> String {

    /// What X does (5.7, review 2; ux-11): inside the four modes of [`X_CYCLE`] the next one, keeping the
    /// direction; from any other field, Name ascending.
    pub fn next_x(&self) -> Sort {

    /// The sort key for `registry`. A field that is not there or not sortable gives the name order
    /// (in the same direction), so a stored sort never breaks a list.
    pub fn resolve(&self, registry: &Registry) -> SortKey {
}

/// A [`Sort`] resolved against one registry snapshot (it holds the field's definition, so a list run
/// needs no registry).
#[derive(Debug, Clone, PartialEq)]
pub struct SortKey {
    // private fields
}

impl SortKey {
    /// The field id the list is sorted by.
    pub fn field(&self) -> &str {

    pub fn desc(&self) -> bool {

    /// The sort field reads `t_play` or `t_field_best` (to be built before the list runs).
    pub fn needs(&self) -> crate::compile::Needs {
}
```

## Presets

```rust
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

    /// The three columns to store: `(rules, group_by, sort)`.
    pub fn to_preset(&self) -> (String, Option<String>, String) {

    /// "Modified" (6.7): this state differs from `preset`. Two rules that are the same JSON value are the
    /// same (key order and spaces do not count); a text that is not JSON is compared byte for byte.
    pub fn is_dirty(&self, preset: &FilterState) -> bool {
}
```

## Badges

```rust
/// `Badge.source` of every core badge (D85).
pub const CORE_SOURCE: &str = "core";

/// The seven core badges of 0002 (5.8), in the order of the table.
pub const CORE_KEYS: [&str; 7] = [
    "installed",
    "favourite",
    "running",
    "hidden",
    "new",
    "completed",
    "achievements",
];

/// "Recently installed": `installed_at` within this many local calendar days (`age_lt`, 5.2). A constant in
/// code, not a setting.
pub const NEW_DAYS: i64 = 14;

/// Badges of one extension that are evaluated at most (5.8).
pub const MAX_EXT_BADGES: usize = 20;

/// One badge definition: a `badge_def` row (core) or an extension's `[[badge]]` (8.2).
#[derive(Debug, Clone, PartialEq)]
pub struct BadgeSpec {
    pub key: String,
    pub label: String,
    pub icon: String,
    pub kind: String,
    pub tone: String,
    pub importance: i64,
    /// `tile`, `page` or `both`.
    pub scope: String,
    pub enabled: bool,
    pub description: String,
    /// `core`, or the extension id. A `user` badge is Later (1.3) and is never shown.
    pub source: String,
    /// The declarative rule of an extension badge; core badges have none (their source is in code).
    pub rule: Option<String>,
}

/// A badge on one game (`Badge`, 7.1).
#[derive(Debug, Clone, PartialEq)]
pub struct Badge {
    /// The core key, or `<extension id>/<key>`.
    pub key: String,
    pub label: String,
    pub icon: String,
    pub kind: String,
    pub tone: String,
    pub importance: i64,
    pub scope: String,
    /// `core` or the extension id.
    pub source: String,
    pub description: String,
}

/// May an extension's badge rule name these fields (8.2)? Only the extension's own `x.<ext-id>.*`
/// fields and `core.*`, `play.*`, `state.*` and `lutris.*`. An extension field id splits at its last dot
/// (a field name has no dot, `docs/extensions/protocol.md`), so for the extension `acme` the field
/// `x.acme.tracker.score` is the extension `acme.tracker`'s and is refused. `Err` names the first field
/// that is not allowed (one error line in the extension list), or says the text is not a rule.
pub fn check_badge_rule(ext_id: &str, rule: &str) -> std::result::Result<(), String> {

impl QueryConn {
    /// The badges of the games of `window` (5.8): the enabled core badges whose source is known and true,
    /// then the enabled extension badges whose rule is a known true, at most [`MAX_EXT_BADGES`] per
    /// extension, a rule that names a field it may not use is never shown. Per game, core badges come first,
    /// then extension badges, each by `importance`, highest first (then the key). `running` holds the keys
    /// the launch tracker of this process reports as launching, running or stopping. The caller has called
    /// [`QueryConn::refresh`]. A game with no badge has no entry. An extension badge whose rule reads a
    /// lazy table that fails to build, or runs over [`crate::conn::BUILD_LIMIT`], is absent for this call
    /// (one log line; the build is tried once per call) and every other badge is answered: the call never
    /// returns [`crate::conn::Error::BuildTooSlow`]; the next call builds again.
    #[allow(clippy::too_many_arguments)]
    pub fn badges(
        &mut self,
        window: &[String],
        defs: &[BadgeSpec],
        running: &HashSet<String>,
        reg: &Registry,
        ext: &dyn ExtFieldSource,
        now: i64,
    ) -> Result<BTreeMap<String, Vec<Badge>>> {
}
```

## The rule editor's rows

```rust
/// The D38 hint of a `none` group of scalar leaves.
pub const NONE_HINT: &str =
    "Games with an unknown value are not included. Add 'is unknown' to include them.";

/// The hint of the empty root (6.10).
pub const EMPTY_HINT: &str = "No rules yet. Press Menu, then Add rule here.";

/// The hint of a leaf on `play.total_seconds` or `play.last_played` (6.10 step 5).
pub const NEVER_PLAYED_HINT: &str =
    "Games never played have no value here. Add 'Played is No' to include them.";

/// One row of the rule editor.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeView {
    /// `root`, or the child indexes from the root joined by `.` (`0`, `1.2`).
    pub id: String,
    /// 0 for the root group.
    pub depth: usize,
    /// `all`, `any` or `none` for a group; `None` for a leaf.
    pub mode: Option<&'static str>,
    pub field: String,
    pub field_label: String,
    pub op: String,
    pub op_label: String,
    /// text, number, date, bool, enum, tag, status, category, range, duration, list, days, none.
    pub value_kind: &'static str,
    /// The value in words ("Wine, Linux and 2 more", "5 to 20 hours", "365 days"). Display only.
    pub value_text: String,
    /// The single number of the value, if it has one.
    pub value_num: Option<f64>,
    /// Blocks Save (`RuleNode.error`).
    pub error: Option<&'static str>,
    /// The node never matches (`RuleNode.warning`); does not block Save.
    pub warning: Option<&'static str>,
    /// The field, tag, status or category no longer exists.
    pub missing: bool,
    pub hint: Option<String>,
}

/// The editor's view of one stored rule.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleView {
    /// Pre-order; `nodes[0]` is the root group (an empty `all` for a damaged rule).
    pub nodes: Vec<NodeView>,
    /// "All of: Runner is one of wine, linux; Tag has Co-op".
    pub sentence: String,
    /// `Rules.error` (a damaged or newer rule, 5.6).
    pub error: Option<&'static str>,
}

/// The view of `rule` with the diags of its compilation `c` (from [`crate::compile()`] with the same
/// registry). `steam_n` is N of the Steam note of a `play.*` leaf (5.5). `ext_name` gives an extension's
/// display name by its id, as for [`crate::rule_fields`], so a row and the sentence label an extension
/// field as the field picker does ("<extension name>: <label>", 5.3 "Labels").
pub fn view(
    rule: &str,
    c: &Compiled,
    reg: &Registry,
    names: &Names,
    steam_n: u64,
    ext_name: &dyn Fn(&str) -> Option<String>,
) -> RuleView {

/// The operators the rule editor's operator picker offers for a field (6.10, D44), in the order of
/// `def.ops`. `def.ops` is the validator's list and stays so: a stored rule with any of them compiles. The
/// editor offers less: no `in` on a text, number, duration or rating field (a typed list is Later, 6.10),
/// and only `contains` and `starts_with` on `core.name` (D44: `eq`, `ne` and `in` compare the name byte for
/// byte as Lutris stores it). A stored leaf whose operator is not offered here is shown read-only and
/// changes only when the user picks another operator. An `in` on an enum field (the multi-toggle picker)
/// is offered.
pub fn editor_ops(def: &FieldDef) -> Vec<Op> {

/// The words of an operator.
pub fn op_label(op: Op) -> &'static str {

/// Mark a view after its query ran out of the 250 ms budget (5.4 step 5): the root row's warning is
/// "This rule is too slow". The caller keeps its previous result and cache key.
pub fn mark_too_slow(v: &mut RuleView) {
```

## Result cache

```rust
/// Entries kept.
pub const CACHE_ENTRIES: usize = 16;

/// What a cached list depends on.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CacheKey {
    // private fields
}

impl QueryConn {
    /// The cache key of a list of `c` with `opts`, now. Call it after [`QueryConn::refresh`] and after
    /// [`QueryConn::set_search`] or [`QueryConn::clear_search`]: the pga part is the stamp of the tables
    /// the query will read, and the set of search keys is part of the key. For groups add the field with
    /// [`CacheKey::with_part`].
    pub fn cache_key(&self, c: &Compiled, opts: &ListOpts, ext_prio_gen: u64) -> Result<CacheKey> {
}

impl CacheKey {
    /// The key of a result that also depends on `part`: the field of [`QueryConn::groups`] (or of a
    /// facet), so one [`ResultCache`] holds the groups of several fields and one field's groups never
    /// answer for another's.
    pub fn with_part(mut self, part: &str) -> CacheKey {
}

/// A small LRU of results by [`CacheKey`].
#[derive(Debug, Clone, Default)]
pub struct ResultCache<T> {
    // private fields
}

impl<T: Clone> ResultCache<T> {
    pub fn new() -> Self {

    /// The result for `key`, made the most recent.
    pub fn get(&mut self, key: &CacheKey) -> Option<T> {

    /// Store a result; the least recent entry goes when there are [`CACHE_ENTRIES`].
    pub fn put(&mut self, key: CacheKey, v: T) {

    pub fn len(&self) -> usize {

    pub fn is_empty(&self) -> bool {
}
```

## Ids, names, the zone, texts

```rust
/// A snapshot of the existing tag ids, category registry ids and status keys of state.db.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ids {
    pub tags: HashSet<i64>,
    /// Registry rows a rule may use. A row in its Undo window (`attention = 'deleted'`) or gone from
    /// Lutris (`'gone-in-lutris'`) is missing until it comes back (decision RU-6).
    pub categories: HashSet<i64>,
    /// Status key to `completion_status.id`.
    pub statuses: HashMap<String, i64>,
}

impl Ids {
    /// Read the three lists from state.db (the main schema of the query connection).
    pub fn load(conn: &Connection) -> rusqlite::Result<Ids> {
}

/// The names a user sees for the ids a rule, a group or a facet holds (D46: a rename changes the name
/// shown and nothing stored): tag names, category names, status labels with their place in the list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Names {
    pub tags: HashMap<i64, String>,
    /// Every registry row, by registry id.
    pub categories: HashMap<i64, String>,
    /// Status key to (label, place): the place orders statuses as the user's list does (`sort`, then id).
    pub statuses: HashMap<String, (String, i64)>,
}

impl Names {
    /// Read the three lists from state.db (the main schema of the query connection).
    pub fn load(conn: &Connection) -> rusqlite::Result<Names> {
}

impl Zone {
    /// The system zone (read at start). Falls back to UTC when the system has none.
    pub fn system() -> Zone {

    /// A zone of the system database by name (`Europe/Berlin`); `None` when the database has no such zone.
    pub fn named(name: &str) -> Option<Zone> {

    /// A fixed offset from UTC in whole hours (`3` is that many hours ahead of UTC).
    pub fn fixed_hours(h: i8) -> Zone {
}

/// A missing node: an unknown field, or a tag, status or category that no longer exists (5.6).
pub const MISSING: &str = "Field not available (extension missing?)";

/// An unknown operator, or one the field's type does not allow.
pub const BAD_OP: &str = "This operator does not work with this field";

/// A value of the wrong shape.
pub const BAD_VALUE: &str = "This value does not fit the field";

/// A node that is neither a group nor a leaf.
pub const BAD_NODE: &str = "This part of the rule is not understood";

/// `between [a, b]` with `a` after `b` (6.10).
pub const REVERSED: &str = "From is after To";

/// An empty text for `contains` or `starts_with` (6.10).
pub const EMPTY_TEXT: &str = "Type the text to look for";

/// An empty list for `in`, `has_all` or `has_none` (6.10).
pub const EMPTY_LIST: &str = "Pick at least one value";

/// `age_*` days that are not a whole number from 0 to 36500.
pub const AGE_RANGE: &str = "Days must be a whole number from 0 to 36500";

/// The 250 ms abort (5.4 step 5): the warning on the rule.
pub const TOO_SLOW: &str = "This rule is too slow";

/// `Rules.error` of a damaged rule (5.6).
pub const DAMAGED: &str = "This rule is damaged (too large or not a rule). Fix it or replace it.";

/// The banner of a rule whose `v` is not 1 (5.6).
pub const NEWER: &str = "This rule was made by a newer version. Convert it before you save.";

/// The footer line when the pga temp tables could not be refreshed (5.4).
pub const REFRESH_FAILED: &str = "Library data could not be refreshed";

/// The hint of a leaf on a `play.*` field (5.5): `None` when no Steam game lacks its playtime.
pub fn steam_hint(n: u64) -> Option<String> {
```

## `lco-core`: the old sort path and search

`sort.rs` and `search.rs` of `lco-core` are the rules row's (12.1). Search is unchanged from phase 2.

```rust
/// Sort in place in the mode's own direction (Name A to Z, most recently played first, most playtime
/// first). Same as [`sort_games_in`] with `reverse` false.
pub fn sort_games(games: &mut [&Game], mode: SortMode) {

/// Sort in place, stable; `reverse` flips the mode's own direction. Names compare with
/// `lco_base::natural_cmp` (the body of the `LCO_NAT` collation, so the list and the rule queries order
/// names alike), then by id.
///
/// **Unknown is last in both directions (phase 4 spec 5.7, D15; review 1, requests-4):** for Playtime a game
/// whose total is unknown by `lco_base::play_total_unknown` (a Steam game: Lutris's own hours are not
/// Steam's; a game with no time and no start), for Last played a game with no start or a Steam game (its
/// Lutris start is no Steam date, 5.5). They follow the known ones by name, so a Steam game with 40 Lutris
/// hours never ranks first while its tile says "Playtime unknown". A caller that wants the other direction
/// passes `reverse` instead of reversing the list, which would put the unknown games first.
pub fn sort_games_in(games: &mut [&Game], mode: SortMode, reverse: bool) {

/// Score `name` against `query`, or `None` if it does not match. Case-insensitive.
pub fn score(query: &str, name: &str) -> Option<Score> {

/// Games matching `query`, best score first, ties keep the input order (stable).
pub fn filter<'a>(query: &str, games: &[&'a Game]) -> Vec<&'a Game> {
```
