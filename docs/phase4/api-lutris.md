> Historical: describes the old Hub host and themes deleted 2026-12-19; copy in ~/Documents/Foyer-shelved-themes-reference

# Phase 4: the lutris row's public API (M1 exit)

Settled by the lead at 1fb53ba (the M1 exit of spec 12.1, at the M4 rules merge, label p4-merge-rules: every item checked
again against the merged code byte for byte, no drift; first settled at e7c8c79 at the M4 lutris merge).

The public Rust items the ui and data agents call from the lutris row: the typed category functions
(snapshot and the `cats restore` plan included), the Python helper calls, the Lutris-open detector
(`LutrisProbe`) and the write policy (`WritePolicy`, the live-round `LiveGuard`). Every code block below
is **copied from the source at commit `f30140b` of `phase4-lutris`, lines unchanged** (the
Verification 1 changes, `discover_paths_with`, `open_read_only_quiet`, `yaml_watch` and `mask`, from the
source at the commit that adds this sentence; the Verification 2 changes, `WritePolicy::backup_dir`,
`backup_dir_for`, the `Writer.backups` doc, `SkipReason::NoIdentity` and `CatsRestored::check_failed`, from
the source at `e02636c`; `WritePolicy::backup_dir` is an `impl` block in `categories.rs`; the Verification 3
changes, `check_failed` in `Added`, `Removed`, `Renamed::Done`, `Merged`, `Deleted` and `Restored`, and
`Removed` no longer `Copy`, from the source at `ab11588`; the changes of the installed-helper test leak fix of
2026-11-27, label pa-leak, `policy::fixture_env_with`, `HelperError::Off`, the `HelperCmd` field `off`, the
`test_mode` parameter of `HelperCmd::installed`, `HelperCmd::installed_with` and `HelperCmd::off`, from the
source at the commit that adds this sentence): the item, its first
`///` line (the rest of the doc is in the source), and for an `impl` block only its `pub fn` signatures
(the bodies are left out; the closing `}` of each block stands for the block's end). Private fields shown
in a struct are part of the copy, not of the API.

Rules for callers (the spec sections are the contract; this is the short form):

* Every write to Lutris data goes through a value of `WritePolicy`, resolved once at start (`resolve` for
  the app, `resolve_cli` for the command-line entries). `Off` writes nothing and says why.
* The category writes are `Writer` methods (one `Writer` per process: `Writer::new(paths,
  policy.backup_dir(), policy)`). The backup folder comes from the policy, never from
  `LCO_LUTRIS_DATA_DIR` (Verification 2): `Fixture` keeps it beside its fixture database, `Real` and `Off`
  use the console's own `backups/`. `backup_dir_for(&paths)` stays for the phase-3 callers that have no
  policy; it gives the same folder for paths from `discover_paths`. Each write does its own first-write
  backup; the destructive ones (delete, merge, rename into a merge, clear, `restore`) take a `pga-snap.`
  snapshot first (`snapshot`, 20 kept) and say where in their result. Errors are `lco_core::Error`;
  `error_kind` sorts them for the UI, `is_busy` is the lock timeout.
* **An `Err` from `add_game`, `remove_game`, `undo_add`, `rename`, `merge`, `delete`, `undo_delete` or
  `restore` means nothing was written** (Verification 3). Once the transaction is committed the result is
  `Ok`; when the check after the commit fails (pga.db locked past the busy timeout, not there, or a row
  written changed outside the console) its `check_failed` says why. The caller then
  does everything an ordinary result asks (keeps `Deleted` for the 10 s Undo, rewrites the rules of a
  merge, sets `lutris_id = NULL` and `last_count = 0` after a remove of the last member, stores the new
  name of a rename), shows "changed outside the console, reloaded" and reloads. Two writes keep an `Err`
  that can follow the commit, because running them again is safe and their result holds nothing to keep:
  `set_flag` (h3's flag read-back) and the id-reuse clear (`clear_game_categories`, the free function and
  the `Writer` method: a cleared link is back, `Refusal::Changed`, or the check could not read pga.db); the
  caller keeps the id's mark and the clear runs again at the next load. Under a `Fixture` policy without
  `mode=copy`, `delete`, `merge` and `undo_delete` also refuse (`NotWritten`) when a member game is below
  the fixture ids.
* `cats restore` is `restore_plan` (dry run, read-only) and `Writer::restore` (`--yes`). The identity rows
  are a plain argument (`IdentityRow`, read from `game_identity` by the caller: `crates/lco-ui/src/cli_cats.rs`
  reads them through `lco-state`, retired identities left out). A game is matched by the rules of 4.7: at
  its own id by fingerprint or config suffix, at another id by fingerprint only (Verification 2). An `Err`
  from `Writer::restore` means nothing was written; once the transaction is committed the result is `Ok`
  and a failed read-back is in `CatsRestored::check_failed` (`cats restore` then exits 3).
* The Properties page talks to the helper only through `HelperCmd` (`HelperCmd::installed(python, test_mode)`
  in the app, through `installed_helper` in `main.rs`). **A test run gets the installed helper only when its
  environment is a fixture's** (`policy::fixture_env_with`); otherwise the command starts no process
  (`HelperCmd::off`) and every call answers `HelperError::Off` (spec 4.9, pa-leak). `test_mode` is the run's
  test mode; a caller in another crate adds its own `cfg!(test)`, because `lco-core`'s is false in a test
  build of that crate. `apply` and `restore` take the `WritePolicy` and check it, with the live-round guard
  (`HelperCmd.live`, from `LCO_LIVE_GAME_ID`), **before** any process starts (`HelperError::NotWritten`).
  Every call blocks (a process, up to 10 s before `committing`, then up to 30 s more): run it on a
  worker thread, never on the UI thread.
* **The Lutris folder comes from `policy::discover_paths(test_mode)` only** (Verification 1): outside test
  mode it ignores `LCO_LUTRIS_DATA_DIR`, in test mode it needs the variable and a marker. `LutrisPaths::discover()`
  reads the variable in every mode and stays only for code that runs in test mode anyway; the app's
  `real_world` in `main.rs` (ui) moves to `discover_paths(test)`.
* The overwritten-edit watch of D55 is one `yaml_watch::SaveWatch` per process (in memory): `remember` after
  every `apply` reply, `changed` on the 2 s tick (no helper call), `judge` with a fresh `schema` reply of each
  game `changed` returned (on the worker), `check_now` when Properties or the game page opens and before a
  launch, `forget` after a `restore`. An `Overwritten` is the prompt of 6.2: `resend()` is the `changes` of
  "Save again" (never a row that had a secret), `only_secrets()` means no "Save again".
* The Lutris-open line of D55 is `BusThenProc::new(lco_desktop::lutris::lutris_on_session_bus)` as a
  `Box<dyn LutrisProbe>` (`FixedProbe` in tests and the fake world); `lutris_open()` blocks (a bus call,
  a `/proc` walk): poll it every 5 s on a worker thread while a Lutris page is open. `ProcScan`,
  `BusThenProc` and `FixedProbe` implement `LutrisProbe`.

## `lco_core::policy` (spec 4.9)

```rust
/// The marker file `tests/fixture/build_fixture.py` (and `scripts/live-backup.sh`) writes at the top
pub const MARKER: &str = ".lco-fixture";

/// Games with an id from here up are the synthetic fixture's (`tests/fixture/build_fixture.py`).
pub const FIXTURE_ID_MIN: i64 = 900_000;

/// A marker found by [`find_marker`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marker {
    /// The folder that holds the `.lco-fixture` file (canonical).
    pub dir: PathBuf,
    /// The marker has the line `mode=copy`: the whole folder is a disposable copy, any game id may be written.
    pub copy: bool,
}

/// A fixture root and the marker that allows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureRoot {
    /// The Lutris data folder of the fixture (canonical).
    pub root: PathBuf,
    /// The marker above (or in) it.
    pub marker: Marker,
}

/// Where the console may write Lutris data (pga.db flags and categories, the helper's yml writes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WritePolicy {
    /// The user's own Lutris data, written.
    Real,
    /// A fixture or scratch copy under a marker, written (game ids from [`FIXTURE_ID_MIN`] only, unless
    /// the marker says `mode=copy`).
    Fixture(FixtureRoot),
    /// Nothing is written; the text says why (for the log).
    Off(String),
}

impl WritePolicy {
    /// May a write go to the database at `pga`? `Real`: yes. `Fixture`: only a database inside the
    pub fn check_db(&self, pga: &Path) -> Result<()> {
    /// [`check_db`](Self::check_db), and under `Fixture` the game id rule: an id from
    pub fn check_game(&self, pga: &Path, game_id: i64) -> Result<()> {
    /// May the Properties page write the yml of `game_id` in the Lutris folder `root` (the helper's
    pub fn check_yml_save(&self, root: &Path, game_id: i64, live: &LiveGuard) -> Result<()> {
    /// True for [`WritePolicy::Off`].
    pub fn is_off(&self) -> bool {
}

/// The variable `scripts/live-run.sh` sets for the console of the live round (spec 11, L0; review 3,
pub const ENV_LIVE_GAME_ID: &str = "LCO_LIVE_GAME_ID";

/// The live-round guard on Properties saves: which game's yml the console may write in this run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveGuard {
    /// [`ENV_LIVE_GAME_ID`] is not set: an ordinary run, no extra rule.
    Unset,
    /// `none`: no game's Properties may be saved (L1 needs none).
    NoGame,
    /// Only this Lutris game id may be saved.
    Game(i64),
    /// Set to anything else (empty, not a number): every save is refused, the value is kept for the
    /// message.
    Invalid(String),
}

impl LiveGuard {
    /// The guard of a value of [`ENV_LIVE_GAME_ID`] (`None`: not set).
    pub fn parse(value: Option<&str>) -> LiveGuard {
    /// The guard of this process ([`ENV_LIVE_GAME_ID`]; a value that is not UTF-8 is `Invalid`).
    pub fn from_env() -> LiveGuard {
    /// May the yml of `game_id` be written under this guard? The error is [`Error::NotWritten`] with the
    pub fn check(&self, game_id: i64) -> Result<()> {
}

/// "Test mode", one predicate for all of 4.9 (r28-LD-6): the environment says so (`LCO_TEST_MODE` or
pub fn is_test_mode(args: &[String], env_says_test: bool) -> bool {

/// The login home from the passwd database (`getpwuid`), never `$HOME`.
pub fn passwd_home() -> Option<PathBuf> {

/// The user's real Lutris data folder: `<passwd home>/.local/share/lutris`, canonical when it exists.
pub fn real_lutris_dir(passwd_home: &Path) -> PathBuf {

/// The one marker lookup (R2-2), used by the policy, the helper (in Python, the same rule) and the
pub fn find_marker(root: &Path) -> Option<Marker> {

/// [`find_marker`] with the passwd home given (tests).
pub fn find_marker_with(root: &Path, passwd_home: Option<&Path>) -> Option<Marker> {

/// Is this process's own environment a fixture's (spec 4.9, "A test run never starts the installed
pub fn fixture_env_with(
    get: &dyn Fn(&str) -> Option<OsString>,
    passwd_home: Option<&Path>,
) -> std::result::Result<Marker, String> {

/// Everything [`resolve`] decides on, read once at start by the caller.
#[derive(Debug, Clone, Default)]
pub struct PolicyInput {
    /// [`is_test_mode`].
    pub test_mode: bool,
    /// `LCO_LUTRIS_DATA_DIR` (read only in test mode; outside test mode it is ignored).
    pub data_dir_var: Option<PathBuf>,
    /// The library was loaded from the real Lutris data (not the demo fallback, not `--fake`).
    pub loaded_real: bool,
    /// `LGUI_FIXTURE` is set (the hidden sandbox).
    pub sandbox_marker: bool,
    /// [`passwd_home`].
    pub passwd_home: Option<PathBuf>,
}

impl PolicyInput {
    /// The inputs from the process environment and the arguments: `env_says_test` is
    pub fn from_env(args: &[String], env_says_test: bool, loaded_real: bool) -> Self {
}

/// The app's policy (the table of 4.9). `Real`: not test mode, the library loaded from the real Lutris
pub fn resolve(i: &PolicyInput) -> WritePolicy {

/// The policy of the command-line entries (`cats restore`; R2-3), which run before the config and the
pub fn resolve_cli(
    test_mode: bool,
    root: &Path,
    data_dir_var: Option<&Path>,
    passwd_home: Option<&Path>,
    root_has_tables: bool,
) -> WritePolicy {

/// Does `pga` open read-write (never created) and hold the Lutris tables `games` and `categories`?
pub fn pga_has_lutris_tables(pga: &Path) -> bool {

/// The `--state-db <file>` rule (R2-3): accepted only under `Fixture`, and only for a file whose own
pub fn state_db_arg_allowed(
    policy: &WritePolicy,
    file: &Path,
    passwd_home: Option<&Path>,
) -> std::result::Result<PathBuf, String> {

/// Lutris's paths for this run: the one resolver of 4.9 (F7). Outside test mode `LCO_LUTRIS_DATA_DIR`
pub fn discover_paths(test_mode: bool) -> Result<LutrisPaths> {

/// [`discover_paths`] with the environment lookup and the passwd home given (tests).
pub fn discover_paths_with(
    test_mode: bool,
    get: &dyn Fn(&str) -> Option<OsString>,
    passwd_home: Option<&Path>,
) -> Result<LutrisPaths> {
```

## `lco_core::categories` (spec 4.3, 4.8)

```rust
/// Lutris category name for favourites.
pub const FAVORITE: &str = "favorite";

/// Lutris category name for hidden games.
pub const HIDDEN: &str = ".hidden";

/// Write lock wait. Longer than Lutris's own statements ever hold it.
pub const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// A backup newer than this is reused instead of making another.
pub const BACKUP_MAX_AGE: Duration = Duration::from_secs(24 * 3600);

/// The backup taken before a process's first write is reused only if younger than this, so it
pub const FIRST_WRITE_BACKUP_AGE: Duration = Duration::from_secs(3600);

/// How many dated backups are kept at least (the newest ones).
pub const BACKUPS_KEPT: usize = 5;

/// Besides those, one backup per day is kept for this many days.
pub const DAILY_DAYS: u64 = 7;

/// Which flag to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flag {
    /// The `favorite` category.
    Favorite,
    /// The `.hidden` category.
    Hidden,
}

impl Flags {
    /// Is `game` flagged with `flag`?
    pub fn has(&self, flag: Flag, game: i64) -> bool {
}

impl Flag {
    /// Category name in the database.
    pub fn category(self) -> &'static str {
}

/// Where backups go: `~/.local/share/lutris-console/backups` (ours). Only computes the path.
pub fn backup_dir() -> PathBuf {

impl crate::policy::WritePolicy {
    /// The folder for the pga.db backups and snapshots of writes under this policy (spec 4.8): `Fixture`
    pub fn backup_dir(&self) -> PathBuf {
}

/// The backup folder for writes to `paths` where no [`WritePolicy`](crate::policy::WritePolicy) is at hand
pub fn backup_dir_for(paths: &LutrisPaths) -> PathBuf {

/// Copy `pga_path` to `<dir>/pga.db.<hash>.<YYYYMMDD-HHMMSS>` (UTC, hash of the path) with `VACUUM INTO` on a read-only
pub fn backup_once(pga_path: &Path, dir: &Path) -> Result<PathBuf> {

/// How long a backup made by a clean-up delete stays good for the next delete (r21-LW-4).
pub const CLEAR_BACKUP_WINDOW: Duration = Duration::from_secs(300);

/// How many snapshots of one database are kept (D47, D74). They have their own prefix, so they never
pub const SNAPSHOTS_KEPT: usize = 20;

/// A fresh copy of `pga_path` in `dir` before a destructive write (D47, D74, spec 4.8): always, with no
pub fn snapshot(pga_path: &Path, dir: &Path, reason: &str) -> Result<PathBuf> {

/// Set or clear `flag` for `game_id`. When `backups` is `Some(dir)` and this process has not made a
pub fn set_flag(
    paths: &LutrisPaths,
    game_id: i64,
    flag: Flag,
    on: bool,
    backups: Option<&Path>,
) -> Result<()> {

/// The category ids `game_id` is linked to (favourite, hidden and the user's own), read-only.
pub fn game_links(paths: &LutrisPaths, game_id: i64) -> Result<Vec<i64>> {

/// Remove the `games_categories` rows of `game_id` (favourite, hidden and the user's own
pub fn clear_game_categories(
    paths: &LutrisPaths,
    game_id: i64,
    only: Option<&[i64]>,
    backups: Option<&Path>,
) -> Result<usize> {

/// True when `e` is SQLite's "database is locked/busy" (the UI shows "Lutris database is busy").
pub fn is_busy(e: &Error) -> bool {

/// Ids of favourite and hidden games, read-only. A reader never blocks a writer for long.
pub fn read_flags(paths: &LutrisPaths) -> Result<Flags> {

/// The two id sets. `Library::load` fills `Game::favorite/hidden` from the same query already;
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Flags {
    /// Favourite game ids.
    pub favorites: HashSet<i64>,
    /// Hidden game ids.
    pub hidden: HashSet<i64>,
}

/// The most characters a category name may have (D19, `TextEntry.max-length`).
pub const NAME_MAX_CHARS: usize = 60;

/// Names a category may not fold to (D19): Lutris's own `all` and `favorite`, the English and the
pub const RESERVED_FOLDS: [&str; 8] = [

/// The built-in tab titles as the user sees them (D19 "in the user's language"; the console has no
pub fn builtin_names() -> &'static [&'static str] {

/// Why a name is refused (D19); [`NameError::text`] is the exact line of spec 6.3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    /// Nothing left after trimming.
    Empty,
    /// Starts with `.` (Lutris keeps those for itself).
    LeadingDot,
    /// Folds to a built-in tab or a Lutris reserved name.
    Builtin,
    /// Another name of the same kind has the same fold.
    Duplicate,
    /// More than [`NAME_MAX_CHARS`] characters.
    TooLong,
}

impl NameError {
    /// The line shown in `TextEntry.error` (spec 6.3); `kind` is "category", "tag", "status", ... and
    pub fn text(self, kind: &str) -> String {
}

/// D19's normalisation: trim, every run of white space (spaces, tabs, no-break spaces) becomes one
pub fn normalize_name(raw: &str) -> String {

/// Check `raw` against the D19 rules and return it normalised. `taken` are the names that count as
pub fn check_name<'a>(
    raw: &str,
    taken: impl IntoIterator<Item = &'a str>,
) -> std::result::Result<String, NameError> {

/// One registry row as the create check sees it (`console_category`: id, name, attention).
#[derive(Debug, Clone, Copy)]
pub struct RegistryName<'a> {
    /// `console_category.id`.
    pub id: i64,
    /// `console_category.name`.
    pub name: &'a str,
    /// `console_category.attention`: '', `twin-name`, `gone-in-lutris`, `maybe-renamed` or `deleted`.
    pub attention: &'a str,
}

/// What creating a category means for the registry (spec 4.3 "Create", D61).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreatePlan {
    /// Insert a new row (`origin = 'console'`, `pinned = 1`).
    New,
    /// Revive this `gone-in-lutris` row in place: same id, `attention` cleared, `origin = 'console'`,
    /// `pinned = 1`, so rules that name it match again.
    Revive(i64),
    /// Purge this `deleted` row first (its Undo is cancelled), then insert a new row.
    ReplaceDeleted(i64),
}

/// The create check of 4.3 (pure): D19 against the registry rows that count (not `gone-in-lutris`, not
pub fn plan_create(
    raw: &str,
    registry: &[RegistryName],
    pga_names: &[&str],
) -> std::result::Result<(String, CreatePlan), NameError> {

/// The registry's view of one category, passed to every write (spec 4.3, D61).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CatRef {
    /// `console_category.name`: the display name (D19, NFC). A category created in pga.db gets this text.
    pub name: String,
    /// `console_category.lutris_id`: the `categories.id` last seen in pga.db, if any.
    pub lutris_id: Option<i64>,
    /// `console_category.lutris_name`: the exact `categories.name` text of that row (it may be NFD).
    /// Every precondition uses the id AND this text, never `name`.
    pub lutris_name: Option<String>,
}

impl CatRef {
    /// A category the registry has never seen in pga.db (a new one, or one whose pga row was removed).
    pub fn new(name: impl Into<String>) -> Self {
}

/// Why a category write changed nothing (spec 4.3 "Error mapping"; [`Error::Refused`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The precondition did not hold: the row was changed, removed or reused outside the console.
    Changed,
    /// The game is no longer in `games`.
    GameGone,
    /// Lutris removed the category again right after a second write (4.3 "Add", the second miss).
    Pruned,
    /// The name is taken (Undo after the name was used again).
    NameExists,
    /// `favorite`, `.hidden` or another reserved Lutris name: not a user category.
    Reserved,
    /// The new name breaks a D19 rule.
    Name(NameError),
}

/// The class of a write error, for the one toast table of the UI crate (spec 4.3 "Error mapping").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteErrorKind {
    /// Busy for more than the busy timeout: "Lutris is busy; try again".
    Busy,
    /// A UNIQUE failure or a taken name: "name exists".
    NameExists,
    /// A precondition failed: "changed outside the console, reloaded".
    Changed,
    /// The backup or snapshot failed: "Backup failed, nothing changed".
    Backup,
    /// A read-only file system or database: "Lutris data is read-only".
    ReadOnly,
    /// The policy does not allow the write (test and demo worlds): logged, no toast.
    NotWritten,
    /// Anything else (the refusal's own text, or the error text).
    Other,
}

/// Which line of the error table `e` belongs to.
pub fn error_kind(e: &Error) -> WriteErrorKind {

/// How [`Writer::add_game`] found the category in pga.db.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    /// The registry's id and exact name still matched.
    Kept,
    /// Another row with the same fold was taken over (Lutris pruned and re-made it, or someone else
    /// created it): the registry stores its id and exact text.
    Adopted,
    /// No row existed: the category was inserted with the display name.
    Created,
}

/// The result of [`Writer::add_game`]: the registry stores `lutris_id` and `lutris_name`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Added {
    /// `categories.id` of the category now.
    pub lutris_id: i64,
    /// Its exact `categories.name`.
    pub lutris_name: String,
    /// How it was found.
    pub found: Found,
    /// False when the game was already in the category (no row was added).
    pub linked: bool,
    /// The write was committed, but the check after it failed: why (pga.db could not be read again,
    /// or a row written was changed outside the console). The fields above are what was written: the
    /// caller keeps them, shows "changed outside the console, reloaded" and reloads. `None`: the check
    /// held (Verification 3).
    pub check_failed: Option<String>,
}

/// The result of [`Writer::remove_game`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removed {
    /// Link rows deleted (duplicates made by Lutris count each).
    pub unlinked: usize,
    /// It was the last member: the pga row was deleted in the same transaction. The registry row stays
    /// with `lutris_id = NULL`, `last_count = 0`, `member_keys = ''` and `attention = ''` (4.3, F2).
    pub category_deleted: bool,
    /// The write was committed, but the check after it failed: why (pga.db could not be read again,
    /// or a row written was changed outside the console). The fields above are what was written: the
    /// caller keeps them, shows "changed outside the console, reloaded" and reloads. `None`: the check
    /// held (Verification 3).
    pub check_failed: Option<String>,
}

/// The result of [`Writer::rename`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Renamed {
    /// Renamed. The registry stores `name` (and `lutris_name` = `name` when the category is in pga.db).
    Done {
        /// The new display name, normalised.
        name: String,
        /// The new exact pga text, or `None` for a category that is only in the registry.
        lutris_name: Option<String>,
        /// The rename was committed, but the check after it failed: why. The registry stores the new
        /// name all the same, and the caller shows "changed outside the console, reloaded" and
        /// reloads. `None`: the check held (Verification 3).
        check_failed: Option<String>,
    },
    /// The new name has the fold of another pga category: nothing was written; the caller asks
    /// "Merge into 'X'?" (D41) and calls [`Writer::merge`] with this target.
    Merge {
        /// The other category as pga.db has it.
        target: CatRef,
    },
}

/// The result of [`Writer::merge`]: the target's registry row stays (its `lutris_id` and
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    /// The snapshot taken before the merge (`None` when nothing changed in pga.db).
    pub snapshot: Option<PathBuf>,
    /// The target's pga id after the merge, if it has members in pga.db.
    pub lutris_id: Option<i64>,
    /// The target's exact pga text after the merge.
    pub lutris_name: Option<String>,
    /// Links added to the target (a game in both counts once).
    pub moved: usize,
    /// The write was committed, but the check after it failed: why (pga.db could not be read again,
    /// or a row written was changed outside the console). The fields above are what was written: the
    /// caller keeps them, shows "changed outside the console, reloaded" and reloads. `None`: the check
    /// held (Verification 3).
    pub check_failed: Option<String>,
}

/// The result of [`Writer::delete`]: everything [`Writer::undo_delete`] needs (the 10 s Undo, D35).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deleted {
    /// The snapshot taken before the delete (`None` for a category that had no pga row).
    pub snapshot: Option<PathBuf>,
    /// The pga id the category had (gone now).
    pub lutris_id: Option<i64>,
    /// Its exact pga text.
    pub lutris_name: Option<String>,
    /// The member game ids, for the Undo.
    pub members: Vec<i64>,
    /// The write was committed, but the check after it failed: why (pga.db could not be read again,
    /// or a row written was changed outside the console). The fields above are what was written: the
    /// caller keeps them, shows "changed outside the console, reloaded" and reloads. `None`: the check
    /// held (Verification 3).
    pub check_failed: Option<String>,
}

/// The result of [`Writer::undo_delete`]: the registry row gets this `lutris_id` back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restored {
    /// The id the re-created pga category got (`None` when it had no pga row).
    pub lutris_id: Option<i64>,
    /// Members linked again (a game deleted from Lutris meanwhile is skipped).
    pub relinked: usize,
    /// The write was committed, but the check after it failed: why (pga.db could not be read again,
    /// or a row written was changed outside the console). The fields above are what was written: the
    /// caller keeps them, shows "changed outside the console, reloaded" and reloads. `None`: the check
    /// held (Verification 3).
    pub check_failed: Option<String>,
}

/// A clock for snapshot and backup stamps (the real one, or a fixed one in tests).
pub type Clock = Arc<dyn Fn() -> SystemTime + Send + Sync>;

/// The category writer of one run (spec 4.3): the database, the folder for backups and snapshots, and
#[derive(Clone)]
pub struct Writer {
    /// Lutris's paths; `pga_path` is the database written.
    pub paths: LutrisPaths,
    /// Where backups and snapshots go (`WritePolicy::backup_dir` of the policy below).
    pub backups: PathBuf,
    /// Whether and where writes are allowed.
    pub policy: crate::policy::WritePolicy,
    /// The busy timeout ([`BUSY_TIMEOUT`]; tests shorten it).
    pub busy_timeout: Duration,
    /// The clock for stamps.
    pub clock: Clock,
}

impl Writer {
    /// A writer with the real clock and the 5 s busy timeout.
    pub fn new(paths: LutrisPaths, backups: PathBuf, policy: crate::policy::WritePolicy) -> Self {
    /// A fresh [`snapshot`] before a destructive write; refused under the policy like the write.
    pub fn snapshot(&self, reason: &str) -> Result<PathBuf> {
    /// Every category of pga.db as `(id, exact name)`, read-only (for the create and rename checks).
    pub fn pga_categories(&self) -> Result<Vec<(i64, String)>> {
    /// [`set_flag`] under the policy (a fixture game only under `Fixture`, nothing under `Off`).
    pub fn set_flag(&self, game_id: i64, flag: Flag, on: bool) -> Result<()> {
    /// [`clear_game_categories`] under the policy, with its backup and its `id-reuse` snapshot.
    pub fn clear_game_categories(&self, game_id: i64, only: Option<&[i64]>) -> Result<usize> {
    /// Add `game_id` to the category `cat` (spec 4.3 "Add game to category"). In one `BEGIN
    pub fn add_game(&self, game_id: i64, cat: &CatRef) -> Result<Added> {
    /// Remove `game_id` from `cat` (spec 4.3 "Remove game from category"). In one `BEGIN IMMEDIATE`:
    pub fn remove_game(&self, game_id: i64, cat: &CatRef) -> Result<Removed> {
    /// The Undo of [`Writer::add_game`] (D35; spec 6.4 "one Undo covers both"): remove the link the
    pub fn undo_add(&self, game_id: i64, added: &Added) -> Result<Removed> {
    /// Rename `cat` to `new_name` (spec 4.3 "Rename", D19, D41). The name is checked (D19 against the
    pub fn rename(&self, cat: &CatRef, new_name: &str) -> Result<Renamed> {
    /// Merge `from` into `into` (D41, spec 4.3): a [`snapshot`] first, then one transaction that
    pub fn merge(&self, from: &CatRef, into: &CatRef) -> Result<Merged> {
    /// Delete the category `cat` (spec 4.3 "Delete", D47): a [`snapshot`] first, then in **one**
    pub fn delete(&self, cat: &CatRef) -> Result<Deleted> {
    /// The Undo of [`Writer::delete`] (D35, spec 4.3): re-create the pga category with the exact old
    pub fn undo_delete(&self, d: &Deleted) -> Result<Restored> {
}

pub use restore::{
    CatsRestored, IdentityRow, RestoreCategory, RestoreLink, RestoreOpts, RestorePlan, SkipReason,
    SkippedGame, open_read_only_quiet, restore_plan,
};
```

### `lco_core::categories` restore types and `restore_plan` (`crates/lco-core/src/categories_restore.rs`, re-exported by the `pub use` above)

```rust
/// One identity of state.db as `cats restore` needs it (spec 4.8, F6): the Lutris id the identity is
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityRow {
    /// The Lutris `games.id` of the identity now.
    pub game_id: i64,
    /// `svc:<service>:<id>` or `slug:<slug>` (an older stored form with `:<runner>` after the slug, or
    /// `cfg:<config name>`, still matches).
    pub fingerprint: String,
    /// The config-name suffix (the whole stored detail is accepted too: it is cut here again).
    pub suffix: String,
}

/// What `cats restore` puts back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RestoreOpts {
    /// `--category NAME`: only the snapshot's category with this exact name (else the same fold). The
    /// flags `favorite` and `.hidden` are restored only when named here.
    pub category: Option<String>,
}

/// The plan of `cats restore`: per category of the snapshot, the links missing now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RestorePlan {
    /// The snapshot's categories that have links, in name order.
    pub categories: Vec<RestoreCategory>,
    /// Snapshot games that cannot be matched to one current game, each listed once.
    pub skipped: Vec<SkippedGame>,
}

impl RestorePlan {
    /// The links the restore would insert.
    pub fn missing_links(&self) -> usize {
}

/// One category of the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreCategory {
    /// The snapshot's exact name (the name a missing category is created with).
    pub name: String,
    /// The pga row it maps to now (id, exact name), or `None`: the category is gone and is created by
    /// name when a link comes back.
    pub current: Option<(i64, String)>,
    /// The links missing now, which the restore inserts.
    pub missing: Vec<RestoreLink>,
    /// Snapshot links whose game is in the category now.
    pub present: usize,
    /// Snapshot links whose game was skipped (see [`RestorePlan::skipped`]).
    pub skipped: usize,
}

/// One link to put back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreLink {
    /// The game's id in the snapshot.
    pub snapshot_game_id: i64,
    /// The id of the same game now (the link is inserted with this one).
    pub game_id: i64,
    /// The game's name now.
    pub name: String,
}

/// A snapshot game that is not restored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedGame {
    /// Its id in the snapshot.
    pub snapshot_game_id: i64,
    /// Its name in the snapshot.
    pub name: String,
    /// Why.
    pub why: SkipReason,
}

/// Why a snapshot game is skipped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkipReason {
    /// No identity at its id has its fingerprint or config suffix, and none at another id has its
    /// fingerprint (a game the console never saw, or one whose identity is retired).
    NoIdentity,
    /// More than one identity qualifies (the count); never guessed.
    Ambiguous(usize),
    /// Its identity points at an id that is no longer in `games`.
    GameGone(i64),
    /// The game at its identity's id now is another game (the id was reused).
    OtherGameAtId(i64),
}

/// The result of [`Writer::restore`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatsRestored {
    /// The snapshot taken before the write; `None` when nothing was missing (nothing was written).
    pub snapshot: Option<PathBuf>,
    /// The plan as made inside the write's transaction.
    pub plan: RestorePlan,
    /// Link rows inserted.
    pub linked: usize,
    /// Categories created by name (`(id, name)`).
    pub created: Vec<(i64, String)>,
    /// The links were committed, but the check after the commit failed: why (the read-back could not
    /// open or query pga.db, or a link or category written is gone again). The links, the categories
    /// and the snapshot above were written all the same. `None`: every link written was read back.
    pub check_failed: Option<String>,
}

/// The dry run of `cats restore` (spec 4.8): both databases are opened read-only and nothing is written.
pub fn restore_plan(
    snapshot: &Path,
    pga: &Path,
    ids: &[IdentityRow],
    opts: &RestoreOpts,
) -> Result<RestorePlan> {

impl Writer {
    /// `cats restore ... --yes` (spec 4.8): the policy, then (when anything is missing) the first-write
    pub fn restore(
        &self,
        snapshot: &Path,
        ids: &[IdentityRow],
        opts: &RestoreOpts,
    ) -> Result<CatsRestored> {
}
/// Open the SQLite file `path` read-only without writing anything beside it (the state.db `cats
pub fn open_read_only_quiet(path: &Path) -> rusqlite::Result<Connection> {
```

## `lco_core::lutris_helper` (spec 4.4)

```rust
/// Where the helper is installed, relative to the data home (`$XDG_DATA_HOME`, default
pub const HELPER_REL: &str = "lutris-console/helper/lco_lutris_helper.py";

/// The console's data folder, relative to the data home (the same rule as the category backups).
pub const CONSOLE_REL: &str = "lutris-console";

/// The helper's own `XDG_CACHE_HOME`, relative to the console's data folder (spec 4.4, 0700).
pub const HELPER_CACHE: &str = "helper-cache";

/// The interpreter when the setting `lutris_python` is not set.
pub const DEFAULT_PYTHON: &str = "/usr/bin/python3";

/// The prefix of every protocol line.
pub const PREFIX: &str = "LCO1 ";

/// The kill timeout before the helper says `committing` (spec 4.4 step 6, D56).
pub const KILL_BEFORE_COMMITTING: Duration = Duration::from_secs(10);

/// How long the console still waits after `committing`; it never kills the helper then.
pub const WAIT_AFTER_COMMITTING: Duration = Duration::from_secs(30);

/// The data home: `$XDG_DATA_HOME` when it is absolute, else `$HOME/.local/share` (the XDG rule; the
pub fn data_home_with(get: &dyn Fn(&str) -> Option<OsString>) -> PathBuf {

/// [`data_home_with`] on the process environment.
pub fn data_home() -> PathBuf {

/// `<data home>/lutris-console`.
pub fn console_data_dir() -> PathBuf {

/// The installed helper: `<data home>/` + [`HELPER_REL`].
pub fn helper_path() -> PathBuf {

/// The folder of the save journal under a data home (`backups/journal`, one `<game_key>.jsonl` each).
pub fn journal_dir_in(data_home: &Path) -> PathBuf {

/// A refusal of the helper: a reply with `code` and exit code 2 (spec 4.4 step 9, 6.2).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Refusal {
    /// One of the codes of 6.2 (`changed-outside`, `corrupt-config`, ..., `not-installed`) or one the
    /// helper adds (`import-failed`, `config-dir-appeared`).
    pub code: String,
    /// A plain sentence for the debug log; the UI shows its own line per code.
    #[serde(default)]
    pub error: String,
    /// The option (`section.key`) or request field a `bad-value` or `env-copy-inherited` names.
    #[serde(default)]
    pub key: Option<String>,
    /// What a `bad-value` expected.
    #[serde(default)]
    pub expected: Option<String>,
    /// The backup a late `changed-outside` already made (step 7).
    #[serde(default)]
    pub backup: Option<String>,
}

/// Why a helper call gave no usable reply. [`HelperError::cause`] is the line `--check-helper` prints and
#[derive(Debug, Clone, PartialEq)]
pub enum HelperError {
    /// The helper file is not there.
    Missing(PathBuf),
    /// The interpreter is not there.
    PythonMissing(PathBuf),
    /// The process could not be started for another reason, or its cache folder could not be made.
    Spawn(String),
    /// No reply in time. `committing` false: killed before the write began (nothing changed);
    /// true: the helper is still writing and was left to finish (the journal settles it).
    Timeout {
        /// The helper had printed `committing`.
        committing: bool,
    },
    /// The helper ended without a reply line.
    NoReply {
        /// Its exit code (None: killed by a signal).
        status: Option<i32>,
        /// The end of its stderr.
        stderr_tail: String,
    },
    /// The helper refused (exit 2).
    Refused(Refusal),
    /// The helper crashed (exit 1, code `internal`): a bug, the traceback is in the debug log.
    Internal(String),
    /// A reply that does not follow the protocol or does not have the expected fields.
    BadReply(String),
    /// The write was not started: the [`WritePolicy`] or the live-round guard does not allow it (spec 4.9,
    /// 11). No process ran and nothing changed; the text says why.
    NotWritten(String),
    /// The command starts no process ([`HelperCmd::off`]: a test run outside a fixture, spec 4.9). No
    /// process ran and nothing was created or read; the text says why.
    Off(String),
}

impl HelperError {
    /// The one cause line (spec 4.4, D73): `helper file missing at <path>`, `python <path> not found`,
    pub fn cause(&self) -> String {
    /// The refusal code, when the helper refused.
    pub fn code(&self) -> Option<&str> {
}

/// `info` (spec 4.4).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Info {
    /// The helper's own version.
    pub helper_version: String,
    /// `sys.executable` of the helper.
    #[serde(default)]
    pub python: String,
    /// False when `import lutris` failed; Properties is then unavailable.
    pub ok: bool,
    /// `lutris.__version__` (absent when the import failed).
    #[serde(default)]
    pub lutris_version: Option<String>,
    /// The version is in the helper's tested list; false shows the "Not tested" banner.
    #[serde(default)]
    pub tested: bool,
    /// `cache_dir` of the user's `lutris.conf`, when it sets one (shown once).
    #[serde(default)]
    pub cache_dir_custom: Option<String>,
    /// `import lutris failed: <text>` when `ok` is false.
    #[serde(default)]
    pub cause: Option<String>,
}

/// A file and its hash, as the helper read or wrote it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FileRef {
    /// The yml path.
    pub path: String,
    /// sha256 of the whole file, hex.
    pub sha256: String,
    /// mtime (schema only).
    #[serde(default)]
    pub mtime: Option<f64>,
}

/// Where an inherited value of a mapping comes from.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct InheritedValue {
    /// The value.
    pub value: Value,
    /// `system`, `runner` or `default`.
    pub source: String,
}

/// One choice of an option. Lutris writes a pair, a list or a plain value; the helper makes this of all three
/// (`choices_of` in `helper/lco_helper/lutris_side.py`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Choice {
    /// What the user reads.
    pub label: String,
    /// What the option is set to, of its own type: the helper keeps 2 and "2" apart.
    pub value: Value,
}

/// One option of a `schema` reply (spec 4.4): Lutris's own fields, evaluated by the helper.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct OptionInfo {
    /// The option key.
    pub key: String,
    /// `game`, `runner` or `system`.
    pub section: String,
    /// Lutris's own type name, unchanged (D68); None when Lutris gives none (then it is command-like).
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    /// Label.
    #[serde(default)]
    pub label: String,
    /// Help text.
    #[serde(default)]
    pub help: String,
    /// Lutris's section heading of the option (`section` in Lutris's option dict).
    #[serde(default)]
    pub group: String,
    /// The default, evaluated.
    #[serde(default)]
    pub default: Value,
    /// The choices, evaluated; None when the option has none.
    #[serde(default)]
    pub choices: Option<Vec<Choice>>,
    /// Lutris's `available` flag.
    #[serde(default)]
    pub available: Value,
    /// Lutris's `visible` flag.
    #[serde(default)]
    pub visible: Value,
    /// Lutris's `condition` flag.
    #[serde(default)]
    pub enabled: Value,
    /// Lutris marks it advanced.
    #[serde(default)]
    pub advanced: bool,
    /// The effective value.
    #[serde(default)]
    pub value: Value,
    /// What the game file holds: None when the key is not in the file (a present `null` is `Some(Null)`).
    #[serde(default, deserialize_with = "present")]
    pub raw: Option<Value>,
    /// `default`, `system`, `runner`, or None (the game file holds it).
    #[serde(default)]
    pub inherited_from: Option<String>,
    /// For a mapping (`system.env`, `runner.overrides`): the merged lower levels, per entry.
    #[serde(default)]
    pub inherited: Option<BTreeMap<String, InheritedValue>>,
    /// Lutris's `conditional_on`.
    #[serde(default)]
    pub conditional_on: Option<Value>,
    /// `range` bounds.
    #[serde(default)]
    pub min: Option<Value>,
    /// `range` bounds.
    #[serde(default)]
    pub max: Option<Value>,
}

/// `schema` (spec 4.4).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Schema {
    /// The Lutris game id.
    pub lutris_id: i64,
    /// The game name in pga.db.
    #[serde(default)]
    pub name: Option<String>,
    /// The runner slug.
    pub runner: String,
    /// The config name (looked up in pga.db for this call).
    pub configpath: String,
    /// The game file with its sha256: `apply` and `restore` send it back as `expect`.
    pub file: FileRef,
    /// Every option of the game, runner and system sections.
    pub options: Vec<OptionInfo>,
    /// The helper's version.
    pub helper_version: String,
    /// Lutris's version.
    #[serde(default)]
    pub lutris_version: String,
    /// The Lutris version is a tested one.
    #[serde(default)]
    pub tested: bool,
    /// `global-schema` only: the runner's own file (`runners/<slug>.yml`); `file` is then `system.yml`.
    #[serde(default)]
    pub runner_file: Option<FileRef>,
    /// `global-schema` only: the `system:` section of the runner's own file, which wins over the global
    /// options for every game of that runner.
    #[serde(default)]
    pub runner_system: Option<serde_json::Map<String, Value>>,
}

impl Schema {
    /// The option `section.key`.
    pub fn option(&self, section: &str, key: &str) -> Option<&OptionInfo> {
}

/// `apply` and `unchanged`/`changed`.
pub enum ApplyStatus {
    /// Written and verified.
    Changed,
    /// Every asked value was already in the file: no backup, no journal, no write.
    Unchanged,
}

/// The `apply` reply.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ApplyReply {
    /// Changed or unchanged.
    pub status: ApplyStatus,
    /// The backup taken before the write (changed only).
    #[serde(default)]
    pub backup: Option<String>,
    /// The file after the call.
    pub file: FileRef,
    /// The config name.
    #[serde(default)]
    pub configpath: Option<String>,
    /// `{section: {key: [old, new]}}`, masked (D40).
    #[serde(default)]
    pub changes: Option<Value>,
    /// The helper's version.
    #[serde(default)]
    pub helper_version: Option<String>,
    /// Lutris's version.
    #[serde(default)]
    pub lutris_version: Option<String>,
    /// A stale `<yml>.tmp` (older than 10 s) was removed (D56).
    #[serde(default)]
    pub stale_tmp_removed: bool,
}

/// The `restore` reply.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RestoreReply {
    /// The backup of the file just replaced.
    pub backup: String,
    /// The backup that was put back.
    pub restored: String,
    /// The file after the call.
    pub file: FileRef,
    /// The config name (the destination).
    pub configpath: String,
    /// The top-level differences, masked.
    #[serde(default)]
    pub changes: Option<Value>,
    /// The helper's version.
    #[serde(default)]
    pub helper_version: Option<String>,
    /// Lutris's version.
    #[serde(default)]
    pub lutris_version: Option<String>,
}

/// One backup of `list-backups`, newest first.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct BackupEntry {
    /// The file name.
    pub name: String,
    /// The UTC time in the name, seconds.
    #[serde(default)]
    pub at: Option<i64>,
    /// Size in bytes.
    #[serde(default)]
    pub size: u64,
    /// The config name in the file name.
    pub configpath_in_name: String,
    /// Same install as the game's current config (its timestamp suffix matches).
    pub restorable: bool,
    /// The oldest backup ("Original").
    #[serde(default)]
    pub original: bool,
}

/// What the journal reconcile decided for one open `begin` (spec 4.4 step 6, D56).
pub enum JournalResult {
    /// The file still has its old content: the save never happened, the line was dropped.
    Dropped,
    /// The file holds the asked values (or the restored backup): row `recovered`.
    Recovered,
    /// Anything else: row `interrupted`, notice "A save of <game> was interrupted. The backup is kept."
    Interrupted,
    /// A helper still holds the game's lock: left alone, looked at again when that game's Properties opens.
    Live,
}

/// One entry of the helper's `journal` reply.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct JournalEntry {
    /// The game key (also the journal file name).
    pub game_key: String,
    /// The `begin` id (the backup name).
    #[serde(default)]
    pub id: Option<String>,
    /// The decision.
    pub result: JournalResult,
    /// The Lutris game id at the time of the save.
    #[serde(default)]
    pub lutris_id: Option<i64>,
    /// The config name at the time of the save.
    #[serde(default)]
    pub configpath: Option<String>,
    /// The backup taken before the write.
    #[serde(default)]
    pub backup: Option<String>,
    /// `apply` or `restore`.
    #[serde(default)]
    pub kind: Option<String>,
    /// The masked changes of the `begin` line.
    #[serde(default)]
    pub changes: Option<Value>,
    /// The file's hash before.
    #[serde(default)]
    pub before_sha256: Option<String>,
    /// The file's hash now (None when it is missing).
    #[serde(default)]
    pub after_sha256: Option<String>,
    /// The helper version that wrote the `begin`.
    #[serde(default)]
    pub helper_version: Option<String>,
    /// The Lutris version at that time.
    #[serde(default)]
    pub lutris_version: Option<String>,
    /// When the save started, seconds.
    #[serde(default)]
    pub at: Option<i64>,
}

/// `properties_edit.result` (the CHECK list of `docs/state-db/0005_phase4.sql`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum EditResult {
    /// A save that the helper verified.
    Ok,
    /// A refusal.
    Refused,
    /// A `changed-outside` refusal.
    Conflict,
    /// The verify failed and the old file was put back.
    VerifyFailed,
    /// A restore.
    Restored,
    /// The console found its saved values gone (a stale Lutris Configure save).
    Overwritten,
    /// Found by the journal reconcile: the save landed.
    Recovered,
    /// Found by the journal reconcile: neither the old file nor the asked values.
    Interrupted,
}

impl EditResult {
    /// The text stored in `properties_edit.result`.
    pub fn as_str(self) -> &'static str {
}

/// One `properties_edit` row, ready for the state database (the caller inserts it; lco-core does not
#[derive(Debug, Clone, PartialEq)]
pub struct EditRow {
    /// `game_key`.
    pub game_key: String,
    /// The Lutris id at the time (for the notice's game name; not a column).
    pub lutris_id: Option<i64>,
    /// `configpath`.
    pub configpath: String,
    /// `at`, seconds.
    pub at: i64,
    /// `helper_version`.
    pub helper_version: String,
    /// `lutris_version`.
    pub lutris_version: String,
    /// `backup_path`: the full path of the backup taken before the write.
    pub backup_path: String,
    /// `changes`: JSON `{"game":{"args":["old","new"]}}`, masked by the helper.
    pub changes: String,
    /// `result`.
    pub result: EditResult,
}

/// What one helper process left behind, before it is read as a reply.
#[derive(Debug, Clone)]
pub struct RawOutput {
    /// Exit code (None: a signal).
    pub status: Option<i32>,
    /// The reply line's JSON, when there was exactly one.
    pub reply: Option<Value>,
    /// The stderr text (capped), for the debug log.
    pub stderr: String,
    /// The helper printed `committing`.
    pub committing: bool,
}

/// How to run the helper. [`HelperCmd::installed`] is the console's; tests build one with their own
#[derive(Debug, Clone)]
pub struct HelperCmd {
    /// The interpreter (`/usr/bin/python3`, or the setting `lutris_python`).
    pub python: PathBuf,
    /// The helper script.
    pub script: PathBuf,
    /// The data home the helper's cache folder and the backups live under.
    pub data_home: PathBuf,
    /// Variables set for the child on top of the session environment (tests).
    pub env: Vec<(OsString, OsString)>,
    /// Variables removed from the child's environment (tests).
    pub env_remove: Vec<OsString>,
    /// [`KILL_BEFORE_COMMITTING`] (tests shorten it).
    pub kill_after: Duration,
    /// [`WAIT_AFTER_COMMITTING`] (tests shorten it).
    pub wait_after_commit: Duration,
    /// The live-round guard of the yml writes ([`LiveGuard::from_env`] when built; spec 11).
    pub live: LiveGuard,
    /// Set when this command starts no process ([`HelperCmd::off`]): every call fails with
    /// [`HelperError::Off`] before anything is created, read or run. The text says why.
    pub off: Option<String>,
}

impl HelperCmd {
    /// The installed helper at [`helper_path`], run with `python` (None: [`DEFAULT_PYTHON`]).
    pub fn installed(python: Option<&Path>, test_mode: bool) -> Self {
    /// [`HelperCmd::installed`] with the environment lookup and the passwd home given (tests).
    pub fn installed_with(
        python: Option<&Path>,
        test_mode: bool,
        get: &dyn Fn(&str) -> Option<OsString>,
        passwd_home: Option<&Path>,
    ) -> Self {
    /// A command for `script` with `python`, the cache under `data_home`, the default timeouts.
    pub fn new(python: PathBuf, script: PathBuf, data_home: PathBuf) -> Self {
    /// A command that starts no process (spec 4.9): every call fails with [`HelperError::Off`] and
    pub fn off(python: PathBuf, why: String) -> Self {
    /// The helper's `XDG_CACHE_HOME`.
    pub fn cache_dir(&self) -> PathBuf {
    /// The journal folder the helper writes under this data home.
    pub fn journal_dir(&self) -> PathBuf {
    /// Run one call and return what the process left: the reply line (if exactly one), the exit code and
    pub fn run(&self, request: &Value) -> Result<RawOutput, HelperError> {
    /// Run one call and read the reply by the exit-code rules: exit 0 and a reply without `code` is the
    pub fn call(&self, request: &Value) -> Result<Value, HelperError> {
    /// `info`: the call `--check-helper` and the Properties page make.
    pub fn info(&self) -> Result<Info, HelperError> {
    /// `schema` of one game; `root` is the Lutris data folder the console resolved.
    pub fn schema(&self, root: &Path, lutris_id: i64) -> Result<Schema, HelperError> {
    /// `apply` (spec 4.4 steps 0 to 8), after `policy` and the live-round guard allow a write of this
    pub fn apply(
        &self,
        policy: &WritePolicy,
        req: &ApplyRequest,
    ) -> Result<ApplyReply, HelperError> {
    /// `restore` of the backup `backup` (a plain file name from [`HelperCmd::list_backups`]), after the
    pub fn restore(
        &self,
        policy: &WritePolicy,
        root: &Path,
        lutris_id: i64,
        game_key: &str,
        backup: &str,
        expect_sha256: &str,
    ) -> Result<RestoreReply, HelperError> {
    /// `list-backups`, newest first (the last is the Original).
    pub fn list_backups(
        &self,
        root: &Path,
        lutris_id: i64,
        game_key: &str,
    ) -> Result<Vec<BackupEntry>, HelperError> {
    /// `journal`: decide and close every open `begin` (or only those of `game_key`).
    pub fn journal(
        &self,
        root: &Path,
        game_key: Option<&str>,
    ) -> Result<Vec<JournalEntry>, HelperError> {
}

/// An `apply` request (spec 4.4).
#[derive(Debug, Clone)]
pub struct ApplyRequest<'a> {
    /// The Lutris data folder the console resolved.
    pub root: &'a Path,
    /// The Lutris game id.
    pub lutris_id: i64,
    /// The game key (`g1-<16 hex>`).
    pub game_key: &'a str,
    /// The sha256 of the file from this form's last `schema` reply.
    pub expect_sha256: &'a str,
    /// `{section: {key: value or null}}`; null removes the key (reset to inherited).
    pub changes: BTreeMap<String, BTreeMap<String, Value>>,
    /// Env names the user asked to copy (Override, Disable here).
    pub explicit_env: Vec<String>,
}

/// `lutris-console --check-helper` (spec 4.4, D73): `Ok("ok helper <version> lutris <version> python
pub fn check_helper(cmd: &HelperCmd) -> Result<String, String> {

/// True when a journal file under `journal_dir` has a `begin` with no `done` of the same id. A cheap
pub fn journal_has_open_begins(journal_dir: &Path) -> bool {

/// `^g1-[0-9a-f]{16}$`.
pub fn is_game_key(s: &str) -> bool {

/// What the start-up reconcile found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reconciled {
    /// The `properties_edit` rows to write (`recovered`, `interrupted`), one per closed `begin`.
    pub rows: Vec<EditRow>,
    /// Game keys whose save is still running: look again when that game's Properties opens.
    pub live: Vec<String>,
    /// How many `begin` lines were dropped (the save never happened).
    pub dropped: usize,
}

impl Reconciled {
    /// The rows that need the notice "A save of <game> was interrupted. The backup is kept."
    pub fn interrupted(&self) -> impl Iterator<Item = &EditRow> {
}

/// Turn the helper's journal entries into rows (pure; [`reconcile_journal`] calls it).
pub fn rows_of_entries(entries: Vec<JournalEntry>, data_home: &Path) -> Reconciled {

/// The journal reconcile (spec 4.4 step 6, D56): when a journal file has an open `begin`, the helper's
pub fn reconcile_journal(
    cmd: &HelperCmd,
    root: &Path,
    game_key: Option<&str>,
) -> Result<Reconciled, HelperError> {

impl EditRow {
    /// The row of a successful `apply` (result `ok`); None for `unchanged` (nothing was written).
    pub fn from_apply(
        reply: &ApplyReply,
        game_key: &str,
        lutris_id: i64,
        at: i64,
        data_home: &Path,
    ) -> Option<EditRow> {
    /// The row of a `restore` (result `restored`).
    pub fn from_restore(
        reply: &RestoreReply,
        game_key: &str,
        lutris_id: i64,
        at: i64,
        data_home: &Path,
    ) -> EditRow {
}

/// The interpreter a setting names, or the default.
pub fn python_or_default(setting: Option<&OsStr>) -> PathBuf {
```

## `lco_core::yaml_watch` (spec 6.2, 4.5, D55: the overwritten-edit watch; Verification 1)

```rust
/// How many saves are remembered (D55); the oldest goes first.
pub const SAVES_WATCHED: usize = 50;

/// One key of a remembered save.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedKey {
    /// `game`, `runner` or `system`.
    pub section: String,
    /// The option key.
    pub key: String,
    /// What the save wrote, masked (D40): the real text when masking changed nothing in it; null for a
    pub masked: Value,
    /// Masking changed the value: it held a secret, and only "set" or "not set" can be told.
    pub had_secret: bool,
}

/// The sha256 of the whole file, lower-case hex (the helper's form).
pub fn sha256_file(path: &Path) -> std::io::Result<String> {

/// One remembered save: the game, its file and the keys the console wrote.
#[derive(Debug, Clone, PartialEq)]
pub struct WatchedSave {
    /// The game key (`g1-<16 hex>`).
    pub game_key: String,
    /// The Lutris game id (for the `schema` call).
    pub lutris_id: i64,
    /// The game file.
    pub path: PathBuf,
    /// The sha256 of the file when the console last knew it to hold the saved values.
    pub sha256: String,
    /// The keys written, the newest save's value of each.
    pub keys: Vec<SavedKey>,
    /// The stat of the file when it was last hashed and found to be `sha256` (None: hash next tick).
    seen: Option<Seen>,
    /// The file was gone at a tick and that was reported once.
    gone: bool,
}

/// A key of a save the file no longer holds.
#[derive(Debug, Clone, PartialEq)]
pub struct OverwrittenRow {
    /// `game`, `runner` or `system`.
    pub section: String,
    /// The option key.
    pub key: String,
    /// What the save wrote, masked.
    pub saved: Value,
    /// What the file holds now, masked (null: not set).
    pub now: Value,
    /// [`Compared::Differs`], or [`Compared::Unknown`] for a secret whose value cannot be compared
    pub result: Compared,
    /// The saved value held a secret: the console does not have it, the row is never re-sent ("set,
    pub had_secret: bool,
}

impl OverwrittenRow {
    /// Save again may re-send this row: it changed and its remembered text is the real text.
    pub fn can_resend(&self) -> bool {
}

/// A remembered save whose values the file no longer holds: the prompt of 6.2.
#[derive(Debug, Clone, PartialEq)]
pub struct Overwritten {
    /// The game key.
    pub game_key: String,
    /// The Lutris game id.
    pub lutris_id: i64,
    /// The game file.
    pub path: PathBuf,
    /// Every key that differs, then the secret keys that cannot be compared.
    pub rows: Vec<OverwrittenRow>,
}

impl Overwritten {
    /// The `changes` of the `apply` that "Save again" sends: only the rows whose remembered text is the
    pub fn resend(&self) -> BTreeMap<String, BTreeMap<String, Value>> {
    /// Every changed row had a secret: "Save again" is not offered ("Enter the secret values again").
    pub fn only_secrets(&self) -> bool {
}

/// The remembered saves of this run (in memory only).
#[derive(Debug, Clone, Default)]
pub struct SaveWatch {
    /// Oldest first.
    saves: Vec<WatchedSave>,
}

impl SaveWatch {
    /// An empty watch.
    pub fn new() -> SaveWatch {
    /// How many saves are remembered.
    pub fn len(&self) -> usize {
    /// No save is remembered.
    pub fn is_empty(&self) -> bool {
    /// The remembered save of a game.
    pub fn get(&self, game_key: &str) -> Option<&WatchedSave> {
    /// After an `apply` reply (changed or unchanged): remember the file and the keys of `sent` (the
    pub fn remember(
        &mut self,
        game_key: &str,
        lutris_id: i64,
        sent: &BTreeMap<String, BTreeMap<String, Value>>,
        reply: &ApplyReply,
    ) {
    /// Stop watching a game (after a `restore` put an older file back: the saved values are no longer
    pub fn forget(&mut self, game_key: &str) {
    /// The cheap half of the 2 s tick: one `stat` per remembered file; a file whose stat moved is
    pub fn changed(&mut self) -> Vec<String> {
    /// Compare a game's saved keys with a fresh `schema` reply. When every key still holds (a rewrite
    pub fn judge(&mut self, game_key: &str, schema: &Schema) -> Option<Overwritten> {
    /// The check when Properties or the game page of `game_key` opens, and just before the console
    pub fn check_now(
        &mut self,
        game_key: &str,
        schema_of: &mut dyn FnMut(&WatchedSave) -> Result<Schema, HelperError>,
    ) -> Option<Overwritten> {
    /// [`SaveWatch::changed`], then [`SaveWatch::judge`] with `schema_of` for each game it returned.
    pub fn tick(
        &mut self,
        schema_of: &mut dyn FnMut(&WatchedSave) -> Result<Schema, HelperError>,
    ) -> Vec<Overwritten> {
}
```

## `lco_core::mask` (D40 in Rust, a port of `helper/lco_helper/mask.py`; Verification 1)

```rust
/// The words that make a name secret (any case).
pub const SECRET_WORDS: [&str; 5] = ["KEY", "TOKEN", "SECRET", "PASSWORD", "PASSWD"];
/// What a secret value becomes.
pub const MASK: &str = "***";

/// Does `name` hold one of [`SECRET_WORDS`] (any case)?
pub fn is_secret_name(name: &str) -> bool {

/// Free text with the value part of every secret `NAME=value`, `--NAME=value` and `--NAME value` token
pub fn mask_text(text: &str) -> String {

/// The masked form of `value` for the option or variable `name` (`mask_value` of the helper): null and
pub fn mask_value(name: &str, value: &Value) -> Value {

/// How a value saved as masked text compares with what the file holds now (`compare` of the helper).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compared {
    /// The file holds the saved text, and nothing in it is secret.
    Equal,
    /// The masked texts differ: the value changed (a secret that was set and is now gone counts).
    Differs,
    /// The texts are equal only after masking: a secret is set, but whether it is the saved one cannot
    Unknown,
}

/// Does the file still hold a value that was saved as `saved_masked` (masked text) for `name`, now that
pub fn compare(name: &str, saved_masked: &Value, current: &Value) -> Compared {
```

## `lco_core::lutris_probe` (spec 6.2, D55)

```rust
/// A way to tell whether a Lutris GUI of this user is running.
pub trait LutrisProbe: Send + Sync {
    /// True when a Lutris window (the GUI process) runs.
    fn lutris_open(&self) -> bool;
}

/// Is this command line a Lutris GUI? The program is `lutris` or `lutris-steamgrid`, or a Python
pub fn cmdline_is_lutris(args: &[String]) -> bool {

/// The `/proc` scan of D55: a process of this user, other than this one, whose command line is Lutris's
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcScan {
    /// `/proc`, or a fake tree in tests.
    pub proc_root: PathBuf,
    /// Only processes of this user count.
    pub uid: u32,
    /// This process, never counted.
    pub own_pid: u32,
}

impl ProcScan {
    /// The real `/proc`, this user, this process.
    pub fn new() -> Self {
    /// The pid of a running Lutris GUI, if any.
    pub fn find(&self) -> Option<u32> {
}

/// What [`BusThenProc::probe`] saw, and where.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// The session bus answered: the name has an owner (true) or not.
    Bus(bool),
    /// The bus could not be reached; the `/proc` scan answered.
    Proc(bool),
}

impl Seen {
    /// Lutris is open.
    pub fn is_open(self) -> bool {
}

/// The detector of D55: `bus` first (`Ok(owner)`), the `/proc` scan when it gives `Err` (no bus).
pub struct BusThenProc<F> {
    bus: F,
    proc: ProcScan,
}

impl<F: Fn() -> Result<bool, String> + Send + Sync> BusThenProc<F> {
    /// The bus read `bus` (in the console `lco_desktop::lutris::lutris_on_session_bus`) with the real
    pub fn new(bus: F) -> Self {
    /// The same with a given scan (tests: a fake proc tree).
    pub fn with_proc(bus: F, proc: ProcScan) -> Self {
    /// Ask the bus; scan `/proc` only when the bus cannot be reached.
    pub fn probe(&self) -> Seen {
}

/// A fixed answer (tests, the fake world).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedProbe(pub bool);
```

## `lco_desktop::lutris` (the bus half of D55)

```rust
/// The bus name a running Lutris GUI owns.
pub const LUTRIS_BUS_NAME: &str = "net.lutris.Lutris";

/// Limit for one probe. The bus answers in milliseconds; a dead bus must not hold the 5 s probe tick.
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(2);

/// Does `net.lutris.Lutris` have an owner on the session bus of this process (`DBUS_SESSION_BUS_ADDRESS`,
pub fn lutris_on_session_bus() -> Result<bool, String> {

/// Does `name` have an owner on the bus at `address` (a `unix:path=...` address)? `Err` when the bus
pub fn name_has_owner_at(address: &str, name: &str) -> Result<bool, String> {
```

## The command-line entries (`lutris-console`, dispatched in `main.rs` before the config and the backend)

| Entry | What it does | Exit |
|---|---|---|
| `cats restore <snapshot> [--category NAME] [--yes] [--state-db FILE]` | prints `state.db: <path> (<n> identities)`, the plan per category (`+ game <id> "<name>" (snapshot id <sid>)`), `missing links: N`; without `--yes` `dry run: nothing written (add --yes to restore)`; with it `snapshot before the restore: <path>` and `restored N links in M categories (K created)`, or `nothing missing: nothing written` | 0 done or dry run; 1 refused (policy `Off` in test mode: `not written: ...`; no state.db; an old state.db; a snapshot that is no Lutris database); 2 usage, or `--state-db` not allowed |
| `--identity-probe <pga.db> [--state-db FILE]` | test mode only; applies the identity scan of 4.7 to the state.db of `--state-db` (a file under a `.lco-fixture` folder, made on the first run) or to an in-memory one, prints `game <id> <key> <kept or minted or rebound or revived> cats_stale=<0 or 1> installed=<0 or 1> "<name>"`, `retired <key> (was game <id>)` or `missing ...`, `stale category ids: N (blocked M)`; writes nothing to the Lutris data | 0; 1 a failed read or scan; 2 not test mode, usage, or a `--state-db` outside a marker folder |
| `--check-helper [--python PATH]` | `ok helper <v> lutris <v> python <path>` or the cause | 0 or 1 |
| `--helper-path` | the one path the binary looks for the helper at (`scripts/install.sh --helper-path` prints the same) | 0 |

## The live-round scripts (spec 11, L0 to L5; run by the user, never by a test on real data)

`scripts/live-backup.sh <folder>`, `scripts/live-restore.sh <folder> [--yes]`, `scripts/live-check.sh
<folder> [--throwaway NAME] [--expect-category NAME]...`, `scripts/live-run.sh <folder> [--game-id ID]
[--binary PATH] [-- args]`, `tests/live/throwaway.sh`, `scripts/check-real-ymls.sh` (M1). Each script's
header has its usage and exit codes; `tests/live/selftest.sh` tests them on fixtures inside
`tests/bench/isolate.sh`.
