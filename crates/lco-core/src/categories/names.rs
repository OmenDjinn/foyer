//! The rules for the name of a user category (D19) and the registry's view of a category ([`CatRef`]).

// ---------------------------------------------------------------------------------------------
// Phase 4: the user's categories (spec 4.3, D19, D41, D47, D61).
//
// The console's registry of categories (`console_category`) lives in state.db (lco-state, the data
// agent's store). lco-core does not depend on lco-state, so every function here takes the registry's
// view of a category as a plain [`CatRef`] and returns what the caller must write back into the
// registry; state.db is never opened here.
// ---------------------------------------------------------------------------------------------

/// The most characters a category name may have (D19, `TextEntry.max-length`).
pub const NAME_MAX_CHARS: usize = 60;

/// Names a category may not fold to (D19): Lutris's own `all` and `favorite`, the English and the
/// British spellings of the built-in tabs, and the Hidden view.
pub const RESERVED_FOLDS: [&str; 8] = [
    "all",
    "favorite",
    "favourite",
    "favourites",
    "favorites",
    "recent",
    "hidden",
    "hidden games",
];

/// The built-in tab titles as the user sees them (D19 "in the user's language"; the console has no
/// translations, so these are the English titles of `Library.tabs` and the Hidden view).
pub fn builtin_names() -> &'static [&'static str] {
    &["All", "Favourites", "Recent", "Hidden games"]
}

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
    /// is used by the duplicate line only.
    pub fn text(self, kind: &str) -> String {
        match self {
            NameError::Empty => "Type a name".into(),
            NameError::LeadingDot => "Names cannot start with a dot".into(),
            NameError::Builtin => "That name belongs to a built-in tab".into(),
            NameError::Duplicate => format!("A {kind} with that name exists"),
            NameError::TooLong => format!("{NAME_MAX_CHARS} characters at most"),
        }
    }
}

impl std::fmt::Display for NameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text("category"))
    }
}

/// D19's normalisation: trim, every run of white space (spaces, tabs, no-break spaces) becomes one
/// space, then NFC. (Lutris's own `strip_category_name` strips and collapses ASCII spaces only; a tab
/// or a no-break space inside a name would make a twin that looks the same, so the console folds them
/// into one space.)
pub fn normalize_name(raw: &str) -> String {
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    icu_normalizer::ComposingNormalizerBorrowed::new_nfc()
        .normalize(&collapsed)
        .into_owned()
}

/// Check `raw` against the D19 rules and return it normalised. `taken` are the names that count as
/// duplicates (the caller passes the live registry names of this kind and, for categories, the
/// `categories.name` of pga.db; for a rename, without the item's own name). Duplicates and reserved
/// names are compared with [`lco_base::fold`].
pub fn check_name<'a>(
    raw: &str,
    taken: impl IntoIterator<Item = &'a str>,
) -> std::result::Result<String, NameError> {
    let name = normalize_name(raw);
    if name.is_empty() {
        return Err(NameError::Empty);
    }
    if name.starts_with('.') {
        return Err(NameError::LeadingDot);
    }
    if name.chars().count() > NAME_MAX_CHARS {
        return Err(NameError::TooLong);
    }
    let f = lco_base::fold(&name);
    let builtin = RESERVED_FOLDS.contains(&f.as_str())
        || builtin_names().iter().any(|b| lco_base::fold(b) == f);
    if builtin {
        return Err(NameError::Builtin);
    }
    if taken
        .into_iter()
        .any(|t| lco_base::fold(&normalize_name(t)) == f)
    {
        return Err(NameError::Duplicate);
    }
    Ok(name)
}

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
/// `deleted`) and the pga.db names; then whether a `gone-in-lutris` row of the same fold is revived or
/// a `deleted` one replaced. Nothing is written in pga.db by a create.
pub fn plan_create(
    raw: &str,
    registry: &[RegistryName],
    pga_names: &[&str],
) -> std::result::Result<(String, CreatePlan), NameError> {
    let ignored = |a: &str| a == "gone-in-lutris" || a == "deleted";
    let taken = registry
        .iter()
        .filter(|r| !ignored(r.attention))
        .map(|r| r.name)
        .chain(pga_names.iter().copied());
    let name = check_name(raw, taken)?;
    let f = lco_base::fold(&name);
    let same = |a: &str| {
        registry
            .iter()
            .filter(|r| r.attention == a && lco_base::fold(&normalize_name(r.name)) == f)
            .map(|r| r.id)
            .min()
    };
    let plan = if let Some(id) = same("gone-in-lutris") {
        CreatePlan::Revive(id)
    } else if let Some(id) = same("deleted") {
        CreatePlan::ReplaceDeleted(id)
    } else {
        CreatePlan::New
    };
    Ok((name, plan))
}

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
        CatRef {
            name: name.into(),
            ..Default::default()
        }
    }

    /// The pga row this ref names: id and exact text, both or nothing.
    pub(super) fn pga(&self) -> Option<(i64, &str)> {
        Some((self.lutris_id?, self.lutris_name.as_deref()?))
    }
}
