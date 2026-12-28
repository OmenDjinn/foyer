//! The layout profile pages of the controller order page: the rows of "Player N · layout profile" and of
//! "start from", and the text a player slot shows. Pure functions over [`Layouts`], shared by the console
//! (`lco-nxe` order page) and the in-game overlay so both draw the same pages with the same words, and tested
//! without a screen or a file.
//!
//! Slot numbers here are the keys of the layout tables: 0 is Player 1. A page row is a [`Row`] (only `id`,
//! `label`, `detail`, `enabled` and `checked` are used); the ids are the contract between a page and the host
//! that carries a press out:
//!
//! * `profile:inherit`, `profile:default`, `profile:g:<id>`, `profile:p:<id>`: pick what the slot uses
//!   ([`Pick`]); the one in use is `checked`;
//! * `new`, `edit`, `rename`, `delete`, `reset-default`: actions ([`Action`]);
//! * `template:default`, `template:g:<id>`, `template:p:<game key>:<id>`: what a new profile starts from.

use crate::layout::{Layouts, Profile, Scope, SlotRef, Template};
use crate::pad_page::Row;

/// The switch of a game that only knows Xbox controllers ([`Layouts::is_playstation_as_xbox`])
pub const AS_XBOX: &str = "lp-as-xbox";
/// Its label
pub const AS_XBOX_LABEL: &str = "PlayStation controllers as Xbox";

/// The longest profile name, in characters (what the layout ops cut to).
pub const NAME_MAX: usize = 24;

/// The heading of the page of one slot: "Player 1 · layout profile".
pub fn profiles_heading(slot: u32) -> String {
    format!("Player {} \u{b7} layout profile", slot + 1)
}

/// The heading of the page that picks what a new profile starts from.
pub const TEMPLATE_HEADING: &str = "New profile \u{b7} start from";

/// What a slot points at in one scope, never "inherit" in the global scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    /// The slot follows the global setting (only in a game's scope).
    Inherit,
    /// The slot uses this profile (`Default` = the Default profile).
    Slot(SlotRef),
}

/// What a press on an action row asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Make a profile (asks for the template, then the name).
    New,
    /// Open the profile in use in the layout editor.
    Edit,
    /// Rename the profile in use.
    Rename,
    /// Delete the profile in use.
    Delete,
    /// Put the Default profile back to the stock layout.
    ResetDefault,
}

impl Action {
    /// The row id of the action.
    pub fn id(self) -> &'static str {
        match self {
            Action::New => "new",
            Action::Edit => "edit",
            Action::Rename => "rename",
            Action::Delete => "delete",
            Action::ResetDefault => "reset-default",
        }
    }

    /// The action a row id names.
    pub fn from_id(id: &str) -> Option<Action> {
        Some(match id {
            "new" => Action::New,
            "edit" => Action::Edit,
            "rename" => Action::Rename,
            "delete" => Action::Delete,
            "reset-default" => Action::ResetDefault,
            _ => return None,
        })
    }
}

/// The row id that picks `p`.
pub fn pick_id(p: &Pick) -> String {
    match p {
        Pick::Inherit => "profile:inherit".to_owned(),
        Pick::Slot(r) => format!("profile:{}", slot_ref_tail(r)),
    }
}

fn slot_ref_tail(r: &SlotRef) -> String {
    match r {
        SlotRef::Default => "default".to_owned(),
        SlotRef::Global(id) => format!("g:{id}"),
        SlotRef::Game(id) => format!("p:{id}"),
    }
}

/// What a `profile:...` row id picks; `None` for any other id.
pub fn parse_pick(id: &str) -> Option<Pick> {
    let rest = id.strip_prefix("profile:")?;
    if rest == "inherit" {
        return Some(Pick::Inherit);
    }
    SlotRef::try_parse(rest).map(Pick::Slot)
}

/// The profile a `profile:g:<id>` or `profile:p:<id>` row is (the two kinds that can be renamed or deleted).
pub fn row_profile(id: &str) -> Option<SlotRef> {
    match parse_pick(id)? {
        Pick::Slot(r @ (SlotRef::Global(_) | SlotRef::Game(_))) => Some(r),
        _ => None,
    }
}

/// What a `template:...` row id starts a profile from; `None` for any other id.
pub fn parse_template(id: &str) -> Option<Template> {
    let rest = id.strip_prefix("template:")?;
    if rest == "default" {
        return Some(Template::Default);
    }
    if let Some(g) = rest.strip_prefix("g:") {
        return Some(Template::Global(g.to_owned()));
    }
    // the game key may hold colons ("steam:123"), the profile id never does
    let (key, pid) = rest.strip_prefix("p:")?.rsplit_once(':')?;
    Some(Template::Game {
        key: key.to_owned(),
        id: pid.to_owned(),
    })
}

/// What the slot is set to in the scope of `game` (none = the global table): the pin when it is there and
/// its profile exists, else inherit (a game) or the Default profile (global).
pub fn pick_of(l: &Layouts, game: Option<&str>, slot: u32) -> Pick {
    let ok = |g: Option<&str>, r: &SlotRef| match r {
        SlotRef::Default => true,
        SlotRef::Global(id) => l.global.profiles.contains_key(id),
        SlotRef::Game(id) => g
            .and_then(|k| l.games.get(k))
            .is_some_and(|g| g.profiles.contains_key(id)),
    };
    match game {
        Some(k) => match l.games.get(k).and_then(|g| g.slots.get(&slot)) {
            Some(r) if ok(Some(k), r) => Pick::Slot(r.clone()),
            _ => Pick::Inherit,
        },
        None => match l.global.slots.get(&slot) {
            Some(r @ SlotRef::Global(_)) if ok(None, r) => Pick::Slot(r.clone()),
            _ => Pick::Slot(SlotRef::Default),
        },
    }
}

/// The profile the slot really uses in `game` (a game that inherits gives the global table's answer): never
/// a dangling reference.
pub fn in_use(l: &Layouts, game: Option<&str>, slot: u32) -> SlotRef {
    match pick_of(l, game, slot) {
        Pick::Slot(r) => r,
        Pick::Inherit => match pick_of(l, None, slot) {
            Pick::Slot(r) => r,
            Pick::Inherit => SlotRef::Default,
        },
    }
}

/// The name of a profile reference as the pages say it.
pub fn name_of(l: &Layouts, game: Option<&str>, r: &SlotRef) -> String {
    match r {
        SlotRef::Default => "Default".to_owned(),
        SlotRef::Global(id) => l
            .global
            .profiles
            .get(id)
            .map_or_else(|| "Default".to_owned(), |p| p.name.clone()),
        SlotRef::Game(id) => game
            .and_then(|k| l.games.get(k))
            .and_then(|g| g.profiles.get(id))
            .map_or_else(|| "Default".to_owned(), |p| p.name.clone()),
    }
}

/// What the order row of a slot shows beside the player: the profile's name, with where it comes from only
/// when a game pins it ("Story \u{b7} this game", "Racing \u{b7} global"; a slot that follows the global
/// setting, or a pinned Default, shows the plain name).
pub fn slot_text(l: &Layouts, game: Option<&str>, slot: u32) -> String {
    use crate::layout::SlotSource::*;
    let lab = l.slot_label(game, slot);
    match (game, lab.source) {
        (Some(_), Game) => format!("{} \u{b7} this game", lab.name),
        (Some(_), Global) => format!("{} \u{b7} global", lab.name),
        _ => lab.name,
    }
}

/// [`slot_text`] of the first `n` slots, in slot order (what [`crate::pad_page::PadPage::set_profiles`] takes).
pub fn slot_texts(l: &Layouts, game: Option<&str>, n: usize) -> Vec<String> {
    (0..n as u32).map(|s| slot_text(l, game, s)).collect()
}

/// A page row with an id, a label and a detail.
fn row(id: String, label: String, detail: &str, checked: bool) -> Row {
    Row {
        id,
        label,
        detail: detail.to_owned(),
        enabled: true,
        checked,
        ..Row::default()
    }
}

/// Profiles sorted by name (then id), so the page does not jump when a map re-orders.
fn sorted(m: &std::collections::BTreeMap<String, Profile>) -> Vec<(&String, &Profile)> {
    let mut v: Vec<_> = m.iter().collect();
    v.sort_by(|a, b| {
        a.1.name
            .to_lowercase()
            .cmp(&b.1.name.to_lowercase())
            .then(a.0.cmp(b.0))
    });
    v
}

/// The rows of "Player N · layout profile" for `slot`: the profiles to pick (the one in use `checked`), then
/// the actions that apply to it. `game` is the game's key, or `None` for the global setting (no "Global
/// setting" row and no game profiles there).
pub fn profile_rows(l: &Layouts, game: Option<&str>, slot: u32) -> Vec<Row> {
    let pick = pick_of(l, game, slot);
    let mut v = Vec::new();
    if game.is_some() {
        let now = name_of(l, None, &in_use(l, None, slot));
        v.push(row(
            pick_id(&Pick::Inherit),
            "Global setting".into(),
            &now,
            pick == Pick::Inherit,
        ));
    }
    v.push(row(
        pick_id(&Pick::Slot(SlotRef::Default)),
        "Default".into(),
        "Global default",
        pick == Pick::Slot(SlotRef::Default),
    ));
    for (id, p) in sorted(&l.global.profiles) {
        let r = SlotRef::Global(id.clone());
        v.push(row(
            pick_id(&Pick::Slot(r.clone())),
            p.name.clone(),
            "Global",
            pick == Pick::Slot(r),
        ));
    }
    if let Some(g) = game.and_then(|k| l.games.get(k)) {
        for (id, p) in sorted(&g.profiles) {
            let r = SlotRef::Game(id.clone());
            v.push(row(
                pick_id(&Pick::Slot(r.clone())),
                p.name.clone(),
                "This game",
                pick == Pick::Slot(r),
            ));
        }
    }
    v.push(row(
        Action::New.id().into(),
        "New profile\u{2026}".into(),
        "",
        false,
    ));
    let used = in_use(l, game, slot);
    v.push(row(
        Action::Edit.id().into(),
        format!("Edit {}", name_of(l, game, &used)),
        "",
        false,
    ));
    if matches!(pick, Pick::Slot(SlotRef::Global(_) | SlotRef::Game(_))) {
        v.push(row(
            Action::Rename.id().into(),
            "Rename\u{2026}".into(),
            "",
            false,
        ));
        v.push(row(Action::Delete.id().into(), "Delete".into(), "", false));
    }
    if l.global.default.is_some() {
        v.push(row(
            Action::ResetDefault.id().into(),
            "Reset Default to stock".into(),
            "",
            false,
        ));
    }
    v
}

/// The rows of "New profile · start from": the Default profile, every global profile, every profile of any
/// game ("Name \u{b7} Game"). Nothing is `checked`: a press makes the profile.
pub fn template_rows(l: &Layouts) -> Vec<Row> {
    let mut v = vec![row(
        "template:default".into(),
        "Default".into(),
        "Global default",
        false,
    )];
    for (id, p) in sorted(&l.global.profiles) {
        v.push(row(
            format!("template:g:{id}"),
            p.name.clone(),
            "Global",
            false,
        ));
    }
    for (key, g) in &l.games {
        let shown = if g.name.is_empty() { key } else { &g.name };
        for (id, p) in sorted(&g.profiles) {
            v.push(row(
                format!("template:p:{key}:{id}"),
                format!("{} \u{b7} {shown}", p.name),
                "Game",
                false,
            ));
        }
    }
    v
}

/// The scope of a game page or the global page, for the layout ops.
pub fn scope_of(game: Option<(&str, &str)>) -> Scope {
    match game {
        Some((key, name)) => Scope::Game {
            key: key.to_owned(),
            name: name.to_owned(),
        },
        None => Scope::Global,
    }
}

/// Who loses a profile when it is deleted, as a sentence to ask and to tell: "Players that use it go back to
/// the global setting: Player 1, Player 3 in Hades." (or "No player uses it."). A global profile can be used
/// by the global table and by any game's table; a game profile only by its own game.
pub fn delete_note(l: &Layouts, scope: &Scope, id: &str) -> String {
    let mut copy = l.clone();
    let gone = copy.profile_delete(scope, id).unwrap_or_default();
    if gone.is_empty() {
        return "No player uses it.".to_owned();
    }
    let mut parts = Vec::new();
    for (game, slot) in gone {
        let who = format!("Player {}", slot + 1);
        parts.push(match game {
            None => format!("{who} (every game)"),
            Some(k) => {
                let name = l
                    .games
                    .get(&k)
                    .map(|g| g.name.clone())
                    .filter(|n| !n.is_empty())
                    .unwrap_or(k);
                format!("{who} in {name}")
            }
        });
    }
    format!(
        "Players that use it go back to the global setting: {}.",
        parts.join(", ")
    )
}

/// One change of the profiles, of the slot tables or of what else is stored for a game: what a page asks for,
/// applied the same way to a host's cached copy and (inside [`Layouts::save_locked`]) to the file, so both end up equal. The clock of a new
/// profile is part of the op, so the id it gets is the same in both places.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileOp {
    /// Make a profile from a template (none = the Default profile).
    New {
        /// where the profile lives
        scope: Scope,
        /// its name
        name: String,
        /// what it starts from
        template: Option<Template>,
        /// the clock the id comes from
        ms: u64,
    },
    /// Rename a profile.
    Rename {
        /// where the profile lives
        scope: Scope,
        /// the profile's id
        id: String,
        /// the new name
        name: String,
    },
    /// Delete a profile; the slots that used it go back to what they inherit.
    Delete {
        /// where the profile lives
        scope: Scope,
        /// the profile's id
        id: String,
    },
    /// Point a slot at a profile (`slot` is the table key, 0 = Player 1).
    SlotSet {
        /// whose table
        scope: Scope,
        /// the table key
        slot: u32,
        /// what it points at
        to: SlotRef,
    },
    /// Take a game's pin off a slot.
    SlotClear {
        /// the game's key
        game: String,
        /// the table key
        slot: u32,
    },
    /// Put the Default profile back to the stock layout.
    DefaultReset,
    /// Whether a game gets Xbox controllers only ([`crate::layout::GameLayouts::playstation_as_xbox`]).
    PlaystationAsXbox {
        /// the game's key
        game: String,
        /// its name
        name: String,
        /// on or off
        on: bool,
    },
}

/// What an applied [`ProfileOp`] reports.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Done {
    /// the id of the profile a `New` made
    pub id: Option<String>,
    /// the slots a `Delete` sent back to the global setting: (game key or none, slot)
    pub gone: Vec<(Option<String>, u32)>,
}

impl ProfileOp {
    /// A `New` stamped with the clock now.
    pub fn new_now(scope: Scope, name: &str, template: Option<Template>) -> ProfileOp {
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        ProfileOp::New {
            scope,
            name: name.to_owned(),
            template,
            ms,
        }
    }

    /// Does the change to `l`; the error is a sentence for the person.
    pub fn apply(&self, l: &mut Layouts) -> Result<Done, String> {
        let mut done = Done::default();
        match self {
            ProfileOp::New {
                scope,
                name,
                template,
                ms,
            } => done.id = Some(l.profile_new_at(scope, name, template.clone(), *ms)?),
            ProfileOp::Rename { scope, id, name } => l.profile_rename(scope, id, name)?,
            ProfileOp::Delete { scope, id } => done.gone = l.profile_delete(scope, id)?,
            ProfileOp::SlotSet { scope, slot, to } => l.slot_set(scope, *slot, to.clone())?,
            ProfileOp::SlotClear { game, slot } => {
                l.slot_clear(game, *slot)?;
            }
            ProfileOp::DefaultReset => {
                l.default_reset()?;
            }
            ProfileOp::PlaystationAsXbox { game, name, on } => {
                l.set_playstation_as_xbox(game, name, *on)
            }
        }
        Ok(done)
    }
}

#[cfg(test)]
#[path = "profile_rows_tests.rs"]
mod tests;
