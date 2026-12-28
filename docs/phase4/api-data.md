> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 4 data API (`lco-state`), for the ui agent

Settled by the lead at 1fb53ba (the M1 exit of spec 12.1, at the M4 rules merge, label p4-merge-rules: every item checked
again against the merged code byte for byte, no drift; first settled at 52f045c at the M4 data merge).

Every signature below is copied from the code of branch `phase4-data` (made by
`~/Dev/sandbox/lco-p4/p4-data-fix3/gen_api.py`, which reads the files at `HEAD`; nothing is typed by hand).
Doc comments are the code's own. `lint_api_sigs_match` compares each whole item of the `rust` blocks (a fn up to its
`{` or `;`, a struct, enum or const whole, an impl header with the items inside it) with the source of `lco-state`
(12.1 M1 exit; sentence changed at the data merge).

## Rules for the caller

* **One writer connection (D71).** The ui owns one `StateDb` (behind `Arc<Mutex<StateDb>>`, as lco-ext's
  `SharedState`) for every write; the query thread reads with its own connection from `connect_more()` and keys
  its caches on `epochs()` of that connection. Every write below opens its own `BEGIN IMMEDIATE` transaction.
* **Names (D19).** Each `check_*` function is the live check of a text entry and returns the normalised name or
  `Error::Name { kind, error }`; `error.text(kind)` is the message of spec 6.3. The write function runs the same
  check, so a call without the live check is still safe. Tabs (categories, smart playlists) also refuse a
  leading dot and a built-in tab title; pass the built-in titles in the user's language as `builtin`.
* **Undo (D35, D78).** Each delete returns a value that its `undo_*` function takes within the 10 s window. Tags
  and categories always come back with their id (`AUTOINCREMENT`). Statuses, custom fields, presets and
  playlists come back with their id when it is still free, else with a new one (a status or field made after
  the delete may hold it; rules hold status and field keys, D46); the returned id says which (DA-19, DA-45).
  An Undo whose name (or status or field key) was taken meanwhile is refused with `NameError::Duplicate` and
  changes nothing. After a field's Undo rebuild the registry (5.3).
* **Rules hold ids (D46).** Tag ids, status keys, category ids and custom field keys never change on a rename;
  `rule_users` counts the saved filters, smart playlists and badge rules that name an item, for the delete window.
  A respelled option of a custom field (`rpg` to `RPG`) is rewritten in those rules in the same write, and back
  by its Undo (`OptionsUndo.rules` counts them; DA-46).
* **The identity epoch (5.4).** `identity::scan` returns a `Plan`; when `plan.wrote` is true, `lco-library` bumps
  `identity_gen` after the plan is applied (with `scan_plan` and `apply_ops` in slices: after the last slice).
  `wrote` is false for a scan that only touched known games, counted a first miss or changed an uninstalled
  mark, so a normal load rebuilds no table (DA-47).
* **Categories (4.3, 4.5).** After each Library load the ui calls `reconcile_console_categories` with the pga
  categories (`None` when the read failed), `accepted` (the root guard, `identity::check_signature`) and
  `identity::mass_reuse(&plan)`, and shows `Reconcile.toast` when it is `Some`. The pga half of each category
  write is `lco_core::categories` (lutris row); the registry half is here and runs after it.
* **Unknown is not 0 (D64).** `LutrisFacts::read` with the game's `cats_stale` mark gives `None` for favourite,
  hidden and categories while the mark is set; `stale_keys` lists the marked keys.

## Opening, the app lock, errors

```rust
/// The name of the lock file inside the console's data folder.
pub const LOCK_FILE: &str = "app.lock";

/// Proof that this process holds the app lock. Dropping it releases the lock.
#[derive(Debug)]
pub struct AppLock {
    // the open file holds the flock; closing it releases the lock
    _file: File,
    path: PathBuf,
}
impl AppLock {
    /// Take the lock on `<data_dir>/app.lock`, creating the folder and the file when needed.
    /// `Ok(None)` when another holder has it (another process, or another `AppLock` of this
    /// one): the caller says "Lutris Console is already running." and exits. The file holds the
    /// holder's process id, for people; nothing reads it.
    pub fn take(data_dir: &Path) -> std::io::Result<Option<AppLock>> {

    /// The lock file.
    pub fn path(&self) -> &Path {
}

/// True while this process holds the app lock (or a test called [`test_owner`]).
pub fn held() -> bool {

/// Switch the owner check of [`crate::StateDb::open`] on or off for this process (off by
/// default until the ui agent's start-up takes the lock, spec 12.1).
pub fn enforce(on: bool) {

/// Whether the owner check is on.
pub fn enforced() -> bool {

/// May this process migrate, recover or create state.db? True when the check is off or the lock
/// is held.
pub fn may_own_schema() -> bool {

/// Make this process an owner for the rest of its life, without a lock file (tests only: a test
/// binary that switches [`enforce`] on and needs a migrating open).
pub fn test_owner() {

/// Errors of this crate.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error(
        "the database was written by a newer version (schema {found}, this app knows {known}); it is open read-only"
    )]
    ReadOnly { found: i64, known: i64 },
    /// The file is older than this app (or missing, `found` 0) and this process may not migrate
    /// or create it: only the holder of the app lock does (phase 4 spec 4.6).
    #[error(
        "state.db is at version {found}, this app needs {needs}; it is upgraded when the console starts"
    )]
    NeedsOwner { found: i64, needs: i64 },
    /// A migration failed and was rolled back: the file keeps version `at` (the entries before
    /// `failed` that committed stay) and `backup` is the copy made before the update. The console
    /// runs with state unavailable and tries again at the next start (phase 4 spec 4.8, R1-10).
    #[error(
        "state.db could not be updated: migration {failed} failed ({reason}); the file stays at version {at}{}",
        .backup.as_ref().map(|b| format!(", a copy from before is {}", b.display())).unwrap_or_default()
    )]
    MigrationFailed {
        failed: i64,
        at: i64,
        backup: Option<std::path::PathBuf>,
        reason: String,
    },
    /// A name broke a D19 rule; the text is the line of spec 6.3.
    #[error("{}", .error.text(*.kind))]
    Name {
        kind: names::NameKind,
        error: names::NameError,
    },
    /// The options of an enum or multi_enum field were refused (6.12).
    #[error("{0}")]
    Options(organize::OptionsError),
    #[error("{0}")]
    Invalid(String),
    #[error("limit exceeded: {0}")]
    Limit(String),
}
```

`StateDb::open`, `open_memory`, `open_no_migrate` and `connect_more` are unchanged from phase 3 (`crates/lco-state/src/db.rs`).

## Names, rule users, migration notices

```rust
/// The most characters a name may have (D19, `TextEntry.max-length`), counted on the name, never on
/// its fold.
pub const NAME_MAX_CHARS: usize = 60;

/// What a name belongs to; the duplicate check is within one kind (6.3), and only the two kinds that
/// become tabs refuse a leading dot and a built-in tab name (D19; DA-15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameKind {
    Tag,
    Status,
    Field,
    /// An option of an enum or multi_enum custom field (unique within its field).
    FieldOption,
    Preset,
    Playlist,
    Category,
}
impl NameKind {
    /// The word of the duplicate line ("A tag with that name exists").
    pub fn word(self) -> &'static str {
}

/// Why a name is refused (D19, 6.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    Empty,
    LeadingDot,
    Builtin,
    Duplicate,
    TooLong,
}
impl NameError {
    /// The line of spec 6.3 for this kind (the same texts as `lco_core::categories::NameError`).
    pub fn text(self, kind: NameKind) -> String {
}

/// D19's normalisation: [`clean_name`], then NFC.
pub fn normalize_name(raw: &str) -> String {

/// Check `raw` against the D19 rules for `kind` and return it normalised. `taken` are the folds that
/// count as duplicates (the names of the same kind, without the item's own name for a rename).
/// `builtin` are the built-in tab titles in the user's language (tabs only).
pub fn check_name<'a>(
    raw: &str,
    kind: NameKind,
    taken: impl IntoIterator<Item = &'a str>,
    builtin: &[&str],
) -> std::result::Result<String, NameError> {

/// One thing a stored rule can name (5.1, D46): a tag id, a status key, a `console_category` id or a
/// custom field key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleTarget {
    Tag(i64),
    Status(String),
    Category(i64),
    CustomField(String),
}

/// Does this stored rule name `target` anywhere (any depth, a single value or a list)? A rule that
/// does not parse names nothing.
pub fn rule_names(json: &str, target: &RuleTarget) -> bool {

/// The saved filters, smart playlists and badge rules whose rule names one item (4.4: "Every delete
/// window names who uses the item").
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RuleUsers {
    pub presets: usize,
    pub playlists: usize,
    pub badges: usize,
}
impl RuleUsers {
    pub fn total(&self) -> usize {
}
impl StateDb {
    /// Count the stored rules that name `target` ([`RuleUsers`]).
    pub fn rule_users(&self, target: &RuleTarget) -> Result<RuleUsers> {

    /// What migration 0005's name step merged, once: the kv row is removed (the console shows
    /// one toast). `None` when nothing was merged or it was already taken.
    pub fn take_name_merge(&self) -> Result<Option<NameMerge>> {

    /// The notice of the last fold re-run, once: the kv row is removed. `None` when there is none.
    pub fn take_fold_notice(&self) -> Result<Option<FoldNotice>> {
}

/// What a name step merged: twin tags and statuses removed, stored rules rewritten, and rules that
/// did not parse (left byte-identical).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameMerge {
    pub tags: usize,
    pub statuses: usize,
    pub rules: usize,
    pub rules_skipped: usize,
}

/// What a fold re-run (spec 4.2) tells the user: one toast or notice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum FoldNotice {
    /// Names were compared with the new fold: tag and status twins merged (rules rewritten),
    /// category twins kept and marked `twin-name`. Written only when something changed.
    Compared {
        from: String,
        to: String,
        tags: usize,
        statuses: usize,
        categories: usize,
        rules: usize,
        rules_skipped: usize,
        /// The copy taken first (`state.db.bak-fold-<old>-<new>`).
        backup: String,
    },
    /// The re-run failed and was rolled back: the old folds and `fold.version` stay, the start
    /// goes on, and the next start tries again.
    Failed {
        from: String,
        to: String,
        error: String,
    },
}
impl FoldNotice {
    /// The text of the toast or notice.
    pub fn text(&self) -> String {
}
```

## Tags

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tag {
    pub id: i64,
    pub name: String,
    pub color_token: String,
}

/// What [`StateDb::delete_tag`] removed; [`StateDb::undo_delete_tag`] puts it back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TagUndo {
    pub tag: Tag,
    /// The games that had the tag.
    pub games: Vec<String>,
}
impl StateDb {
    /// The D19 check of a tag name (live text of the entry); `except` is the tag being renamed.
    pub fn check_tag_name(&self, raw: &str, except: Option<i64>) -> Result<String> {

    /// Create a tag; returns the existing id when a tag with the same fold exists (`Café`, `CAFÉ` and an
    /// NFD `Café` are one name, `cafe` another: [`crate::names::name_fold`], D78), so a twin is never
    /// made (6.9 offers the existing tag). The name is stored normalised (D19). Ids are never reused
    /// (`AUTOINCREMENT`, 0005).
    pub fn create_tag(&self, name: &str, color_token: &str) -> Result<i64> {

    /// Every tag, in name order.
    pub fn tags(&self) -> Result<Vec<Tag>> {

    /// Games per tag id (a tag no game has is absent).
    pub fn tag_counts(&self) -> Result<HashMap<i64, i64>> {

    /// Rename a tag (rules hold its id, so nothing else changes, D46). A name of another tag's fold is
    /// refused ([`NameError::Duplicate`]); a new spelling of its own name is a plain rename. Returns the
    /// stored name.
    pub fn rename_tag(&self, id: i64, name: &str) -> Result<String> {

    /// Delete a tag from every game (`ON DELETE CASCADE`); the returned value restores the same id and
    /// its `game_tag` rows ([`StateDb::undo_delete_tag`], D78).
    pub fn delete_tag(&self, id: i64) -> Result<TagUndo> {

    /// Put a deleted tag back with its id and links (a game whose identity is gone is skipped).
    /// Refused when a tag of the same fold exists now.
    pub fn undo_delete_tag(&self, undo: &TagUndo) -> Result<()> {

    pub fn tag_game(&self, key: &str, tag_id: i64) -> Result<()> {

    pub fn untag_game(&self, key: &str, tag_id: i64) -> Result<()> {

    pub fn game_tags(&self, key: &str) -> Result<Vec<Tag>> {

    pub fn games_with_tag(&self, tag_id: i64) -> Result<Vec<String>> {
}
```

## Statuses

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub id: i64,
    /// Stable; rules store it (D46). Never changes after creation.
    pub key: String,
    pub label: String,
    pub color_token: String,
    pub sort: i64,
    pub is_completed: bool,
    /// One of the seven of 0002: it can be renamed, not deleted (6.9).
    pub builtin: bool,
}

/// What [`StateDb::delete_status`] removed; [`StateDb::undo_delete_status`] puts it back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatusUndo {
    pub status: Status,
    /// The games that had the status (they have no status after the delete, 6.9).
    pub games: Vec<String>,
}
impl StateDb {
    /// The status list in the user's order (`sort`, then id). No game has a status until the user
    /// sets one (D23).
    pub fn statuses(&self) -> Result<Vec<Status>> {

    /// Games per status id.
    pub fn status_counts(&self) -> Result<HashMap<i64, i64>> {

    /// The D19 check of a status label; `except` is the status being renamed.
    pub fn check_status_label(&self, raw: &str, except: Option<i64>) -> Result<String> {

    /// A new status at the end of the list: the key is the slug of the label (made unique), not
    /// completed. A twin label is refused.
    pub fn create_status(&self, label: &str) -> Result<Status> {

    /// Rename a status (the label only; the key rules hold never changes, D23, D46).
    pub fn rename_status(&self, id: i64, label: &str) -> Result<()> {

    /// "Counts as finished" (`is_completed`, 6.9).
    pub fn set_status_completed(&self, id: i64, on: bool) -> Result<()> {

    /// Move a status `step` places (-1 up, 1 down); false when it is already at that end. The whole
    /// list is renumbered 10, 20, ... in its new order.
    pub fn move_status(&self, id: i64, step: i64) -> Result<bool> {

    /// Delete a status that is not built in: the games that had it get no status (6.9, one window, no
    /// picker). The returned value restores the status, its id and the games' links.
    pub fn delete_status(&self, id: i64) -> Result<StatusUndo> {

    /// Put a deleted status back (key, label, order and flag) and give its games the status again,
    /// unless the user set another status for a game meanwhile. The status gets its old id when that
    /// is still free; `completion_status.id` has no `AUTOINCREMENT`, so a status made after the delete
    /// may hold it, and then the status comes back under a new id (rules hold the key, D46; DA-45).
    /// Returns the id. Refused when a status with the same key or fold exists now.
    pub fn undo_delete_status(&self, undo: &StatusUndo) -> Result<i64> {

    /// Set the completion status of a game by status key; `None` clears it.
    pub fn set_status(&self, game: &str, status_key: Option<&str>) -> Result<()> {

    pub fn status_of(&self, game: &str) -> Result<Option<String>> {
}
```

## Custom fields and values

The definitions go to the field registry as `lco_base::CustomFieldDef` (M0-9; its fields and `CustomKind` are settled in `lco-base`).

```rust
/// The most options an enum or multi_enum field may have (6.12).
pub const FIELD_OPTIONS_MAX: usize = 50;

/// The most characters of a custom text value.
pub const CUSTOM_TEXT_MAX_CHARS: usize = 1000;

/// A custom field value. `Text` serves `text`, `date` (`YYYY`, `YYYY-MM` or `YYYY-MM-DD`) and `enum`
/// (one option); `Num` serves `number`, `rating` (0 to 10) and `duration` (seconds, 0 or more).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CustomValue {
    Text(String),
    Num(f64),
    Bool(bool),
    Multi(Vec<String>),
}

/// What [`StateDb::delete_custom_field`] removed; [`StateDb::undo_delete_custom_field`] puts it back.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldUndo {
    pub def: CustomFieldDef,
    /// `(game_key, v_text, v_num)` of `custom_field_val`.
    pub values: Vec<(String, Option<String>, Option<f64>)>,
    /// `(game_key, value)` of `custom_field_multi`.
    pub multi: Vec<(String, String)>,
}

/// What [`StateDb::set_custom_field_options`] changed; [`StateDb::undo_custom_field_options`] restores
/// the old options and the values the removal cleared (one Undo for both, 6.12).
#[derive(Debug, Clone, PartialEq)]
pub struct OptionsUndo {
    pub field_id: i64,
    pub old_options: Vec<String>,
    /// `(game_key, v_text)` of an enum field whose value was a removed option.
    pub values: Vec<(String, String)>,
    /// `(game_key, value)` of a multi_enum field.
    pub multi: Vec<(String, String)>,
    /// How many stored rules (saved filters, smart playlists, badge rules) took the new spelling of a
    /// respelled option (DA-46).
    pub rules: usize,
}

/// Why a list of enum options is refused (6.12, live in `TextEntry.error`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptionsError {
    /// No option left after trimming.
    None,
    /// Two options fold equal; the second one as typed.
    Twins(String),
    /// More than [`FIELD_OPTIONS_MAX`].
    TooMany,
    /// One option breaks D19 (empty lines are skipped, so this is a too long line).
    Name(NameError),
}
impl OptionsError {
    pub fn text(&self) -> String {
}

/// Check the options of an enum or multi_enum field (6.12 step 3): each line normalised by D19, empty
/// lines skipped, at least one, at most [`FIELD_OPTIONS_MAX`], none two that fold equal; the order
/// typed is kept.
pub fn check_field_options(lines: &[String]) -> std::result::Result<Vec<String>, OptionsError> {

/// The options of `old` that `new` removes (6.12): compared by fold (D19), so a respelling (`rpg` to
/// `RPG`) is no removal. In the order of `old`. The window "<option> is used" of 6.12 asks for these
/// only ([`StateDb::custom_option_users`]); [`StateDb::set_custom_field_options`] clears their values
/// and rewrites the values of a respelled option to its new spelling (DA-43).
pub fn removed_options(old: &[String], new: &[String]) -> Vec<String> {

/// Is `s` a date a custom `date` field may hold (`YYYY`, `YYYY-MM` or `YYYY-MM-DD`, a real day)?
pub fn is_partial_date(s: &str) -> bool {

/// The `custom_field_def.type` text of a kind (the CHECK list of 0002).
pub fn kind_text(k: CustomKind) -> &'static str {
impl StateDb {
    /// The custom field definitions for the field registry (5.3, M0-9), in the user's order.
    pub fn custom_field_defs(&self) -> Result<Vec<CustomFieldDef>> {

    /// Games with a value, per field id (a field no game has a value for is absent).
    pub fn custom_value_counts(&self) -> Result<HashMap<i64, i64>> {

    /// The D19 check of a field label: no fold twin among the labels, and no other field whose key is
    /// the label's slug ("A field with that name exists", 6.12).
    pub fn check_field_label(&self, raw: &str, except: Option<i64>) -> Result<String> {

    /// Define a custom field (6.12 step 4): the key is the slug of the label and never changes; the
    /// options (enum and multi_enum only, [`check_field_options`]) keep the order typed; the field goes
    /// last. Rebuild the registry afterwards (5.3).
    pub fn create_custom_field(
        &self,
        label: &str,
        kind: CustomKind,
        options: &[String],
    ) -> Result<CustomFieldDef> {

    /// Rename a field: the label only, the key never changes (rules keep working, 6.12).
    pub fn rename_custom_field(&self, id: i64, label: &str) -> Result<()> {

    /// "Show in filters" (`show_in_filters`, 6.9).
    pub fn set_custom_field_in_filters(&self, id: i64, on: bool) -> Result<()> {

    /// Move a field `step` places in the list (6.12); false at the end.
    pub fn move_custom_field(&self, id: i64, step: i64) -> Result<bool> {

    /// How many games hold `option` in this enum or multi_enum field, compared by fold (D19, DA-43;
    /// the window of 6.12 asks before an option in use is removed, [`removed_options`]).
    pub fn custom_option_users(&self, id: i64, option: &str) -> Result<i64> {

    /// Replace the options of an enum or multi_enum field ([`check_field_options`]). Options are
    /// compared by fold ([`removed_options`]): values that hold a removed option are cleared and the
    /// values of a respelled option take its new spelling, in the same transaction, and so do the stored
    /// rules that name it (DA-46); the returned value restores the old options, their spelling and the
    /// cleared values with one Undo (6.12, DA-43).
    pub fn set_custom_field_options(&self, id: i64, options: &[String]) -> Result<OptionsUndo> {

    /// Undo [`StateDb::set_custom_field_options`]: the old options, the old spelling of the values and
    /// stored rules of a respelled option, and the cleared values for games that have no value for the
    /// field now.
    pub fn undo_custom_field_options(&self, undo: &OptionsUndo) -> Result<()> {

    /// Delete a field and its values (`ON DELETE CASCADE`); the returned value restores both (D78).
    pub fn delete_custom_field(&self, id: i64) -> Result<FieldUndo> {

    /// Put a deleted field back with its key, place and values. The field gets its old id when that is
    /// still free; `custom_field_def.id` has no `AUTOINCREMENT`, so a field made after the delete may
    /// hold it, and then the field comes back under a new id (rules hold the key, D46; DA-45). Returns
    /// the id; rebuild the registry afterwards (5.3). Refused when its key or a label of the same fold
    /// is taken now.
    pub fn undo_delete_custom_field(&self, undo: &FieldUndo) -> Result<i64> {

    /// Set (or with `None` clear) a game's value of a custom field. **The write-time kind check**: the
    /// value must fit the field's kind before anything is touched ([`CustomValue`]; a text is
    /// normalised and at most [`CUSTOM_TEXT_MAX_CHARS`]; a date is `YYYY`, `YYYY-MM` or `YYYY-MM-DD`; an
    /// enum value is one of the options, a multi_enum value a list of them; numbers are finite, a
    /// rating 0 to 10, a duration 0 or more). An empty multi_enum list clears the field (unknown, 6.12).
    /// The delete and the insert are one transaction, so a refused call never erases a stored value.
    pub fn set_custom(
        &self,
        game: &str,
        field_key: &str,
        value: Option<CustomValue>,
    ) -> Result<()> {

    /// A game's value of a custom field; `None` when unknown (no value row, or no such field).
    pub fn custom_of(&self, game: &str, field_key: &str) -> Result<Option<CustomValue>> {
}
```

## Saved filters (presets)

```rust
/// The most bytes a stored rule may have (5.6: "Rule JSON size 32 KiB, at load and at save").
pub const RULE_MAX_BYTES: usize = 32 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub id: i64,
    pub name: String,
    pub rules: String,
    pub group_by: Option<String>,
    pub sort: String,
    /// Unused in phase 4 (D13, 1.3).
    pub quick: bool,
    pub position: i64,
    pub created_at: Option<i64>,
}

/// A deleted preset, for the Undo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PresetUndo {
    pub preset: Preset,
}
impl StateDb {
    pub fn check_preset_name(&self, raw: &str, except: Option<i64>) -> Result<String> {

    /// Save the current filter as a preset: rules, group-by and sort (search text is not stored, 5.8).
    pub fn save_preset(
        &self,
        name: &str,
        rules: &str,
        group_by: Option<&str>,
        sort: &str,
    ) -> Result<i64> {

    /// "Save changes": the preset's rules, group-by and sort become the current ones.
    pub fn update_preset(
        &self,
        id: i64,
        rules: &str,
        group_by: Option<&str>,
        sort: &str,
    ) -> Result<()> {

    pub fn rename_preset(&self, id: i64, name: &str) -> Result<()> {

    pub fn presets(&self) -> Result<Vec<Preset>> {

    pub fn delete_preset(&self, id: i64) -> Result<PresetUndo> {

    /// Put a deleted preset back, with its id when that is still free (a new preset may have taken
    /// it: `filter_preset.id` has no `AUTOINCREMENT`); returns the id. Refused when the name is taken.
    pub fn undo_delete_preset(&self, undo: &PresetUndo) -> Result<i64> {
}
```

## Playlists

```rust
/// The largest `limit_n` of a smart playlist (5.6, 6.10).
pub const PLAYLIST_LIMIT_MAX: i64 = 5000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    /// `smart` (the app makes only these, D37) or `manual` (listed read-only).
    pub kind: String,
    pub rules: String,
    pub sort: String,
    /// `None`: no limit (the 5000 rows of 5.6 still apply).
    pub limit_n: Option<i64>,
    pub hide_from_main: bool,
    /// On the tab strip (`collection.pin`, D80).
    pub pinned: bool,
    pub builtin: bool,
    pub position: i64,
    pub created_at: Option<i64>,
}

/// A deleted playlist (and its `playlist_item` rows, manual playlists only), for the Undo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaylistUndo {
    pub playlist: Playlist,
    pub items: Vec<(String, i64)>,
}
impl StateDb {
    /// The D19 check of a playlist name (a tab: no leading dot, no built-in tab name; `builtin` are the
    /// built-in tab titles in the user's language).
    pub fn check_playlist_name(
        &self,
        raw: &str,
        except: Option<i64>,
        builtin: &[&str],
    ) -> Result<String> {

    /// A smart playlist, pinned to the tab strip (D17: the code that creates a playlist in the app
    /// sets 1; the column default is 0). `limit_n` 0 or `None` is no limit, else 1 to 5000.
    pub fn create_smart_playlist(
        &self,
        name: &str,
        rules: &str,
        sort: &str,
        limit_n: Option<i64>,
        builtin: &[&str],
    ) -> Result<i64> {

    /// Save the rule editor: rules, sort and limit of a smart playlist.
    pub fn update_playlist(
        &self,
        id: i64,
        rules: &str,
        sort: &str,
        limit_n: Option<i64>,
    ) -> Result<()> {

    pub fn rename_playlist(&self, id: i64, name: &str, builtin: &[&str]) -> Result<()> {

    /// "Show on tab strip" of a playlist (`collection.pin`).
    pub fn set_playlist_pinned(&self, id: i64, on: bool) -> Result<()> {

    pub fn playlists(&self) -> Result<Vec<Playlist>> {

    pub fn delete_playlist(&self, id: i64) -> Result<PlaylistUndo> {

    /// Put a deleted playlist back (its id when still free, its pin, its items); returns the id.
    pub fn undo_delete_playlist(&self, undo: &PlaylistUndo) -> Result<i64> {

    pub fn playlist_add(&self, id: i64, game: &str) -> Result<()> {

    pub fn playlist_remove(&self, id: i64, game: &str) -> Result<()> {

    pub fn playlist_items(&self, id: i64) -> Result<Vec<String>> {
}
```

## Badges

The definitions only; evaluating a badge for the visible window is rules' (5.8).

```rust
/// One `badge_def` row (0002 and 0005, 5.8).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BadgeDef {
    pub id: i64,
    pub key: String,
    pub label: String,
    pub icon: String,
    /// The JSON rule; `None` for a badge a named source sets (the seven core badges).
    pub rule: Option<String>,
    /// `core`, `user` or an extension id.
    pub source: String,
    pub builtin: bool,
    pub kind: String,
    pub tone: String,
    pub importance: i64,
    /// `tile`, `page` or `both`.
    pub scope: String,
    pub enabled: bool,
    pub description: String,
}
impl StateDb {
    /// Every badge definition, highest `importance` first (the order a theme with few slots reads,
    /// D85). The seven core badges are the 0002 rows with 0005's values; no screen sets `enabled`.
    pub fn badge_defs(&self) -> Result<Vec<BadgeDef>> {
}
```

## Categories: the registry and `reconcile_categories`

```rust
/// `attention`: the name folds like another category's; `name_fold` carries a suffix.
pub const ATTN_TWIN: &str = "twin-name";

/// `attention`: the pga row is gone (deleted or emptied in Lutris, or its id now names another
/// category). No tab, ignored by the create check, deleted after [`GONE_LOADS`] loads and
/// [`GONE_SECS`], whichever is later.
pub const ATTN_GONE: &str = "gone-in-lutris";

/// `attention`: renamed in Lutris with few members in common ("Renamed or replaced in Lutris").
pub const ATTN_MAYBE_RENAMED: &str = "maybe-renamed";

/// `attention`: deleted in the console, inside its 10 s Undo (4.3). Reconcile skips the row.
pub const ATTN_DELETED: &str = "deleted";

/// Consecutive loads a gone row waits before it is deleted.
pub const GONE_LOADS: i64 = 2;

/// Seconds a gone row waits before it is deleted (7 days).
pub const GONE_SECS: i64 = 7 * 86_400;

/// Member overlap (Jaccard) from which a name change in Lutris is a rename.
pub const RENAME_OVERLAP: f64 = 0.5;

/// The mass-vanish guard: at least this many linked rows gone in one load ...
pub const MASS_VANISH_MIN: usize = 3;

/// The toast of the mass-vanish guard.
pub const MASS_VANISH_TOAST: &str =
    "Lutris shows far fewer categories than before. Nothing was changed.";

/// One `console_category` row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsoleCategory {
    pub id: i64,
    /// As shown: D19-normalised (NFC).
    pub name: String,
    /// The exact `categories.name` text in pga.db (may be NFD); `None` when not in pga.db.
    pub lutris_name: Option<String>,
    /// The duplicate check: `fold(name)`, or with a suffix for a twin (`cafe#12`, ` (<id>)`; then
    /// `-2`, `-3` when a real name already folds to that).
    pub name_fold: String,
    /// `categories.id` in pga.db, when linked.
    pub lutris_id: Option<i64>,
    /// `console` (made here) or `lutris` (found in pga.db).
    pub origin: String,
    /// On the tab strip; set when the row is made, then only by `collection.pin` (D80).
    pub pinned: bool,
    pub last_count: i64,
    /// The member game keys at the last load (the overlap test of 4.5).
    pub member_keys: Vec<String>,
    pub gone_loads: i64,
    pub gone_since: Option<i64>,
    /// '' or one of [`ATTN_TWIN`], [`ATTN_GONE`], [`ATTN_MAYBE_RENAMED`], [`ATTN_DELETED`].
    pub attention: String,
    pub created_at: i64,
}
impl ConsoleCategory {
    /// Gone in Lutris or deleted in its Undo window: no tab, no page, no duplicate check, and a rule
    /// that names it shows a `missing` node (5.6).
    pub fn is_gone(&self) -> bool {

    /// Has a tab: pinned and not gone (4.5: a `gone-in-lutris` row has no tab).
    pub fn on_strip(&self) -> bool {

    /// A rule that names this id matches through it (it is not a `missing` node).
    pub fn rule_target(&self) -> bool {
}

/// One category as pga.db has it in this load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PgaCategory {
    /// `categories.id`.
    pub id: i64,
    /// The exact `categories.name` text.
    pub name: String,
    /// The `game_key`s of its members (games without a key are left out by the caller).
    pub members: Vec<String>,
}

/// The input of [`reconcile_categories`].
#[derive(Debug, Clone, Copy)]
pub struct ReconcileInput<'a> {
    /// pga.db's categories; `None` when the read failed or pga.db has no `categories` table.
    pub pga: Option<&'a [PgaCategory]>,
    /// Every `console_category` row.
    pub registry: &'a [ConsoleCategory],
    /// D70: the world was loaded from a Lutris folder (not demo data) and the identity
    /// `check_signature` accepted this pga.db root in this load.
    pub accepted: bool,
    /// The identity scan of this load saw a mass reuse (4.7 (c): `identity::mass_reuse`).
    pub mass_reuse: bool,
    /// Unix seconds.
    pub now: i64,
}

/// One change of the registry.
#[derive(Debug, Clone, PartialEq)]
pub enum CategoryAction {
    /// A pga category with no registry row: `origin = 'lutris'`, pinned (D80).
    Create {
        name: String,
        lutris_name: String,
        name_fold: String,
        lutris_id: i64,
        members: Vec<String>,
        attention: String,
    },
    /// Same id and exact name: counts and members; a gone mark is cleared.
    Seen {
        id: i64,
        members: Vec<String>,
        clear_gone: bool,
    },
    /// Same id, another name: renamed in Lutris (`attention` '' or [`ATTN_TWIN`]) or unsure
    /// ([`ATTN_MAYBE_RENAMED`]); the row keeps its id, so rules keep matching.
    Rename {
        id: i64,
        name: String,
        lutris_name: String,
        name_fold: String,
        attention: String,
        members: Vec<String>,
    },
    /// The id now names another category: the old row lets go of it (`lutris_id = NULL`), is marked
    /// gone (`gone_loads = 1`, `gone_since` = now; a row already gone keeps both) and keeps
    /// `last_count`; a `Link` or a `Create` for the pga row follows.
    Detach { id: i64 },
    /// Lutris pruned an empty category: the row stays, pending, `lutris_id = NULL`.
    Pending { id: i64 },
    /// Gone in Lutris this load: marked, never deleted in one load.
    Gone {
        id: i64,
        gone_loads: i64,
        gone_since: i64,
    },
    /// Gone for [`GONE_LOADS`] loads and [`GONE_SECS`]: removed.
    Delete { id: i64, name: String },
    /// A registry row without a pga row meets a pga category of its fold: linked to it.
    Link {
        id: i64,
        lutris_id: i64,
        lutris_name: String,
        members: Vec<String>,
    },
}

/// Why a reconcile did nothing (4.5 guards, 4.7 (c)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skip {
    /// pga.db could not be read, or it has no `categories` table.
    ReadFailed,
    /// Not a real, accepted library (D70).
    NotAccepted,
    /// The identity scan saw a mass reuse (4.7 (c)).
    MassReuse,
    /// More than half of the linked rows, and at least [`MASS_VANISH_MIN`], vanished in this load.
    /// Both counts leave out rows already marked gone in an earlier load.
    MassVanish { vanished: usize, linked: usize },
}

/// The result of [`reconcile_categories`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reconcile {
    pub actions: Vec<CategoryAction>,
    pub skipped: Option<Skip>,
    /// At most one toast per load: the mass-vanish line, or the summary of deleted rows.
    pub toast: Option<String>,
}

/// Lutris's own reserved category names (`L/database/categories.py` `is_reserved_category`: empty,
/// a leading dot, `all`, `favorite`): never registry rows.
pub fn is_lutris_reserved(name: &str) -> bool {

/// Jaccard overlap of two member sets: shared members divided by all members; 0 when both are empty.
pub fn overlap(old: &[String], new: &[String]) -> f64 {

/// The summary toast of the rows deleted in one load.
pub fn deleted_toast(names: &[String]) -> Option<String> {

/// The 4.5 reconcile, a pure function: what to change in the registry after a load.
///
/// Guards first (nothing done, nothing said, except the mass-vanish toast): not accepted, the
/// read failed, a mass reuse, or a mass vanish (counted over the rows that were in pga.db at the
/// last load: linked and not already gone). Then per pga category (reserved names skipped): the
/// row with its id (same name: [`CategoryAction::Seen`]; another name: rename, unsure or reuse by
/// member overlap; one row per id, any other holder is detached), else (or after a reuse detached
/// the holder) a registry row of the same name with no live pga row ([`CategoryAction::Link`], most
/// members in common first), else a new row ([`CategoryAction::Create`], a fold twin gets
/// `#<lutris id>`, or the first free `-2`, `-3` after it). Then per registry row whose pga row is
/// gone: pending when it was empty, else marked gone and deleted only after two loads and 7 days,
/// whichever is later. Rows in their delete Undo window are never touched; `pinned` is never
/// changed.
pub fn reconcile_categories(input: &ReconcileInput) -> Reconcile {

/// What [`StateDb::create_console_category`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategoryCreated {
    /// A new row.
    New(i64),
    /// A `gone-in-lutris` row of the same fold came back in place (same id, so rules match again).
    Revived(i64),
    /// A `deleted` row of the same fold was purged (its Undo is cancelled) and a new row made.
    ReplacedDeleted { purged: i64, id: i64 },
    /// A `deleted` row of the same fold was purged (its Undo is cancelled) and a `gone-in-lutris` row
    /// of the fold came back in place.
    RevivedAfterPurge { purged: i64, id: i64 },
}
impl CategoryCreated {
    pub fn id(self) -> i64 {
}

/// A category deleted in the console, for its 10 s Undo (4.3): the whole row as it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryUndo {
    pub row: ConsoleCategory,
}
impl StateDb {
    /// Every registry row, by name (gone and deleted ones too: the Categories page lists a gone row
    /// as "gone in Lutris"; [`ConsoleCategory::on_strip`] says which have a tab).
    pub fn console_categories(&self) -> Result<Vec<ConsoleCategory>> {

    pub fn console_category(&self, id: i64) -> Result<Option<ConsoleCategory>> {

    /// Apply a [`Reconcile`] in one transaction. Nothing is written for a skipped one.
    pub fn apply_reconcile(&self, rec: &Reconcile, now: i64) -> Result<()> {

    /// Read the registry, reconcile it with `pga` ([`reconcile_categories`]) and apply the result.
    /// Returns it for the toast.
    pub fn reconcile_console_categories(
        &self,
        pga: Option<&[PgaCategory]>,
        accepted: bool,
        mass_reuse: bool,
        now: i64,
    ) -> Result<Reconcile> {

    /// The registry half of "Create (empty)" (4.3): a new row (`origin = 'console'`, pinned). The name
    /// goes through D19 against the live rows (`gone-in-lutris` and `deleted` rows are ignored);
    /// `builtin` are the built-in tab titles. The pga half of the check (no fold twin among
    /// `categories.name`) is `lco_core::categories::plan_create`, which the caller runs first. A
    /// `deleted` row of the same fold is purged first (its Undo is cancelled); then a `gone-in-lutris`
    /// row of the same fold is revived in place (the one that holds the plain fold first, else the
    /// lowest id). Any other row that holds the fold (a gone twin, or a twin whose suffix is this very
    /// name, `x#5`) moves to its next free suffix (DA-41).
    pub fn create_console_category(
        &self,
        name: &str,
        builtin: &[&str],
        now: i64,
    ) -> Result<CategoryCreated> {

    /// After a pga write found or made the category (`lco_core::categories::Added`, a merge target):
    /// store its id and exact text (D61). A gone mark is cleared. Another row that still holds the id
    /// with another text, or is gone, lets go of it and is marked gone (Lutris reuses the id of a
    /// deleted category). A live row that holds the id with this very text is that category's own row
    /// (a fold twin found by the fold, 4.5: twins are never merged): refused with
    /// `Error::Invalid("Lutris category <lutris id> is held by category <id>")`, nothing written
    /// (DA-44).
    pub fn set_category_lutris(&self, id: i64, lutris_id: i64, lutris_name: &str) -> Result<()> {

    /// After the last member was removed (the pga row was deleted with it, 4.3 "Remove"): the row stays,
    /// pending and pinned, with `lutris_id = NULL`, `last_count = 0`, no members and no mark (F2), so
    /// the next reconcile keeps it.
    pub fn category_emptied(&self, id: i64) -> Result<()> {

    /// The registry half of a rename (after `lco_core::categories::Renamed::Done`): the name, its fold,
    /// and the exact pga text when the category is in pga.db. A fold of another live row is refused
    /// (that is the merge of D41), and so is the fold a deleted row holds in its 10 s Undo. A gone row
    /// of the new name is ignored by the check (4.3): it moves to a suffixed fold and keeps its mark
    /// (DA-41). A twin whose plain fold this rename frees takes it back (DA-42).
    pub fn rename_console_category(
        &self,
        id: i64,
        name: &str,
        lutris_name: Option<&str>,
        builtin: &[&str],
    ) -> Result<()> {

    /// The registry half of the merge of D41 (after `lco_core::categories::Writer::merge`): in one
    /// transaction every stored rule that names `from` is rewritten to `into` (D46), the `from` row is
    /// deleted and `into` stores the pga id and text the merge left (any other row that still held
    /// that id lets go of it and is marked gone). Returns the rules rewritten.
    pub fn merge_console_category(
        &self,
        from: i64,
        into: i64,
        lutris_id: Option<i64>,
        lutris_name: Option<&str>,
    ) -> Result<usize> {

    /// The registry half of "Delete" (4.3): the row is marked `deleted` (`gone_since` = now) and lets
    /// go of its `lutris_id`, so the reload right after never takes it for a Lutris-side deletion.
    /// The row as it was is returned for the Undo.
    pub fn mark_category_deleted(&self, id: i64, now: i64) -> Result<CategoryUndo> {

    /// The registry half of the Undo of a delete: the same row (id, pin, origin) loses the mark and
    /// gets the pga id the re-created category got (`lco_core::categories::Restored`) and its exact
    /// text (any other row that still held that id lets go of it and is marked gone). Refused when
    /// the row was purged meanwhile.
    pub fn undo_category_delete(
        &self,
        undo: &CategoryUndo,
        lutris_id: Option<i64>,
        lutris_name: Option<&str>,
    ) -> Result<()> {

    /// Remove for good the rows deleted at or before `before` (the end of their 10 s Undo, or at the
    /// next start). Returns how many.
    pub fn purge_deleted_categories(&self, before: i64) -> Result<usize> {

    /// "Show on tab strip" (`collection.pin`, D80): the only writer of `pinned` after creation.
    pub fn set_category_pinned(&self, id: i64, on: bool) -> Result<()> {
}
```

## Epochs

```rust
/// The three epochs a cached result is keyed on (9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Epochs {
    /// `PRAGMA data_version` of this connection.
    pub state: i64,
    /// `epoch.n` of `play`.
    pub play: i64,
    /// `epoch.n` of `field`.
    pub field: i64,
}
impl StateDb {
    /// `PRAGMA data_version` of this connection (the state epoch).
    pub fn data_version(&self) -> Result<i64> {

    /// The state, play and field epochs, read in one read transaction.
    pub fn epochs(&self) -> Result<Epochs> {
}
```

## Identity scan, Lutris facts while an id is checked (D64), mass reuse (4.7)

```rust
/// Result of a scan.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Plan {
    /// source_id to key for every row of this scan.
    pub keys: HashMap<String, String>,
    pub ops: Vec<Op>,
    /// The scan was ignored (failed read, or empty result while identities were active).
    pub skipped: bool,
    /// Many ids changed owner at once (see [`mass_reuse`]): nothing was flagged `cats_stale` and
    /// the replaced identities were marked `missing`, not retired.
    pub mass_reuse: bool,
    /// The source ids whose row is [`clearly_another_game`] than the identity that held the id
    /// (sorted), whether or not they count as a mass reuse: the caller tells the user about them.
    pub replaced: Vec<String>,
    /// The plan changes an identity row that `t_game` reads (spec 5.4, the identity epoch): a key
    /// minted, retired or moved to another id (`Mint`, `Retire`, `Rebind`), an identity that becomes
    /// `missing` (a `Miss` with `now_missing`), or a `missing` identity that is active again at its
    /// own id (that `Touch`). A `Touch` of an active identity, a `Miss` that only counts and
    /// `Uninstalled` change nothing `t_game` reads. `lco-library` bumps `identity_gen` when this is
    /// true, after the whole plan is applied ([`scan`], or every slice of [`apply_ops`]). False
    /// when `skipped`.
    pub wrote: bool,
}

/// Run one scan for `source` (call each time the library loads). `read_ok` is false when the
/// source could not be read; nothing changes then. Returns the plan (keys per source id, and
/// [`Plan::wrote`]: bump the identity epoch when it is true, spec 5.4).
pub fn scan(
    db: &StateDb,
    source: &str,
    rows: &[SourceRow],
    read_ok: bool,
    now: i64,
) -> Result<Plan> {

/// The note of the Hidden view for a game whose Lutris facts are unknown (D64, 6.6).
pub const STALE_NOTE: &str = "Status unknown";

/// A game's Lutris facts as the console may show them (D64). While its identity has
/// `cats_stale = 1` the link rows of its Lutris id may belong to the game that had the id before,
/// so favourite, hidden and the category links are unknown (`None`): never false, and never the
/// old game's true. The SQL lists get the same rule from `lco-rules` (`v_game`, `list_predicate`,
/// test `rules_stale_cats_unknown`); this is the rule for Rust callers (the game page, the menu).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LutrisFacts {
    pub favourite: Option<bool>,
    pub hidden: Option<bool>,
    /// The game's pga category ids.
    pub categories: Option<Vec<i64>>,
}
impl LutrisFacts {
    /// The facts pga.db reports for a game, through its `cats_stale` mark.
    pub fn read(cats_stale: bool, favourite: bool, hidden: bool, categories: Vec<i64>) -> Self {

    /// The default view lists a game known not to be hidden (an unknown is not 0, D64).
    pub fn in_default_view(&self) -> bool {

    /// The Hidden view lists a hidden game and a game whose hidden fact is unknown.
    pub fn in_hidden_view(&self) -> bool {

    /// The note beside the game in the Hidden view and on its page: [`STALE_NOTE`] when unknown.
    pub fn note(&self) -> Option<&'static str> {
}

/// The active keys of `source` whose Lutris facts are unknown (`cats_stale = 1`).
pub fn stale_keys(db: &StateDb, source: &str) -> Result<HashSet<String>> {

/// The content guard against a replaced or restored pga.db (spec 4.7, r28-LD-1): true when, in
/// this scan, at least [`MASS_REUSE_MIN_IDS`] ids and at least [`MASS_REUSE_MIN_PERCENT`] percent
/// of the active identities were taken over by clearly another game. Such a plan flags nothing
/// `cats_stale` (no clean-up, no hidden-by-stale state), still mints keys for the new rows, and
/// marks the replaced identities `missing` instead of retiring them. The caller skips the
/// category reconcile of this load and shows one notice.
pub fn mass_reuse(plan: &Plan) -> bool {
```
