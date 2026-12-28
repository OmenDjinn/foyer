//! The action registry: core and extension actions in one ordered list per scope. A new action
//! therefore appears in every theme's menus with no theme change. Which actions exist and
//! whether they are enabled is decided here from the game's state; the theme only draws them.

use super::mirror::ActionItem;

/// Where an action is offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scope {
    /// Buttons of the selected game (`Actions.game`) and its context menu (`Actions.menu`).
    Game,
    /// The main menu (`Actions.main`).
    Main,
    /// The power menu (`Actions.power`).
    Power,
    /// The pause overlay (`Actions.pause`).
    Pause,
}

/// What an action needs from the selected game to be offered. Extension actions use it to say
/// "only for installed games" and so on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Needs {
    /// Hidden unless a game is selected (always true for `Scope::Game`).
    pub installed: bool,
    /// Hidden while the game runs.
    pub not_running: bool,
    /// Hidden unless the game runs.
    pub running: bool,
}

/// One registered action.
#[derive(Debug, Clone)]
pub struct Registered {
    /// The template (label, icon, group, glyph).
    pub item: ActionItem,
    /// Where it appears.
    pub scope: Scope,
    /// Sort key inside its group; lower first.
    pub order: i32,
    /// Offer conditions.
    pub needs: Needs,
    /// `"core"` or the extension id.
    pub source: String,
    /// The app asks before running it (a dangerous action always does).
    pub confirm: bool,
    /// Id of the action whose sub-list this one belongs to (empty for a top-level action).
    pub parent: String,
}

/// State the registry needs to resolve a list.
#[derive(Debug, Clone, Default)]
pub struct Ctx {
    /// A game is selected.
    pub has_game: bool,
    /// The selected game is installed.
    pub installed: bool,
    /// The selected game runs.
    pub running: bool,
    /// The running game can be stopped by us.
    pub can_stop: bool,
    /// The game is a favourite.
    pub favourite: bool,
    /// The game is hidden.
    pub hidden: bool,
    /// Number of categories the game is in (for the hint); `None` hides the hint.
    pub categories: Option<usize>,
    /// Something runs (Playing Now is offered in the main menu).
    pub any_running: bool,
    /// Name of the primary running game, for the Playing Now label.
    pub playing_name: String,
    /// A launch of the selected game is on its way: "Starting..." or "Still starting"; empty
    /// when none. Play shows it, disabled.
    pub starting: String,
    /// Hidden games in the library (the main menu row "Hidden games (n)", 6.6).
    pub hidden_count: usize,
    /// The game is a Lutris game (D28): Favourite, Add to category and Hide write Lutris's data,
    /// so a game that is not in Lutris shows them greyed with the reason.
    pub lutris: bool,
    /// The game's old Lutris rows are being checked (`cats_stale`, D39, D64): Favourite, Add to
    /// category and Hide are greyed with the reason.
    pub stale: bool,
    /// The view is a category (`Library.view-kind = category`, a tab or a collection page): the
    /// menu offers "Remove from category" (6.1).
    pub category_view: bool,
    /// The console's data file is open: tags, statuses and custom fields can be written (6.9).
    pub organizing: bool,
}

/// Why an action could not be registered.
#[derive(Debug, PartialEq, Eq)]
#[allow(dead_code)] // planned entry point for extension actions, test-only today
pub enum RegisterError {
    /// The id is already taken.
    Duplicate(String),
    /// Extension ids must look like `<extension>/<action>`.
    BadExtensionId(String),
    /// An extension used a core id.
    CoreIdReserved(String),
}

impl std::fmt::Display for RegisterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RegisterError::Duplicate(id) => write!(f, "action '{id}' is already registered"),
            RegisterError::BadExtensionId(id) => write!(
                f,
                "extension action id '{id}' must be '<extension-id>/<action-id>'"
            ),
            RegisterError::CoreIdReserved(id) => write!(f, "'{id}' is a core action id"),
        }
    }
}

/// Core ids (the contract's list).
#[allow(dead_code)] // planned entry point for extension actions, test-only today
pub const CORE_IDS: &[&str] = &[
    "game.play",
    "game.stop",
    "game.cancel-launch",
    "game.favourite",
    "game.hide",
    "game.unhide",
    "game.categories",
    "game.remove-from-category",
    "game.tags",
    "game.status",
    "game.properties",
    "game.details",
    "nav.home",
    "nav.library",
    "nav.categories",
    "nav.hidden",
    "nav.settings",
    "nav.power",
    "nav.playing",
    "nav.search",
    "nav.themes",
    "nav.extensions",
    "app.exit",
    "power.sleep",
    "power.restart",
    "power.shutdown",
    "power.logout",
    "pause.resume",
    "pause.quit",
];

fn rank(group: &str) -> i32 {
    match group {
        "primary" => 0,
        "game" => 1,
        "library" => 2,
        "category" => 3,
        "main" => 4,
        "extension" => 5,
        "power" => 6,
        _ => 7,
    }
}

/// The registry.
#[derive(Debug, Clone, Default)]
pub struct ActionRegistry {
    items: Vec<Registered>,
}

impl ActionRegistry {
    /// An empty registry.
    pub fn new() -> ActionRegistry {
        ActionRegistry::default()
    }

    /// A registry with the core actions (extension actions are meant to join the same registry).
    pub fn with_core() -> ActionRegistry {
        let mut r = ActionRegistry::new();
        let core = |id: &str,
                    label: &str,
                    icon: &str,
                    group: &str,
                    scope: Scope,
                    order: i32,
                    glyph: &str,
                    needs: Needs| Registered {
            item: ActionItem {
                id: id.into(),
                label: label.into(),
                icon: icon.into(),
                group: group.into(),
                enabled: true,
                glyph: glyph.into(),
                ..Default::default()
            },
            scope,
            order,
            needs,
            source: "core".into(),
            confirm: false,
            parent: String::new(),
        };
        let n = Needs::default();
        let regs = [
            core(
                "game.play",
                "Play",
                "play",
                "primary",
                Scope::Game,
                0,
                "a",
                n,
            ),
            core(
                "game.stop",
                "Stop",
                "stop",
                "primary",
                Scope::Game,
                1,
                "a",
                n,
            ),
            core(
                "game.cancel-launch",
                "Cancel launch",
                "stop",
                "primary",
                Scope::Game,
                2,
                "",
                n,
            ),
            core(
                "game.details",
                "Details",
                "info",
                "game",
                Scope::Game,
                70,
                "",
                n,
            ),
            core(
                "game.favourite",
                "Favourite",
                "star",
                "game",
                Scope::Game,
                20,
                "x",
                n,
            ),
            core(
                "game.hide",
                "Hide game",
                "eye-off",
                "game",
                Scope::Game,
                50,
                "",
                n,
            ),
            // the first row of a hidden game's menu, in every view (6.1, D16)
            core(
                "game.unhide",
                "Unhide game",
                "eye",
                "game",
                Scope::Game,
                -100,
                "",
                n,
            ),
            // the 6.1 order: Favourite, Add to category..., Remove from category, Hide game,
            // Properties, Details (Tags and Status join with the organizer pages, 6.9)
            core(
                "game.categories",
                "Add to category...",
                "folder-plus",
                "game",
                Scope::Game,
                30,
                "",
                n,
            ),
            core(
                "game.remove-from-category",
                "Remove from category",
                "folder-minus",
                "game",
                Scope::Game,
                35,
                "",
                n,
            ),
            // 6.9: Tags... (multi picker) and Status (submenu), after the category rows
            core(
                "game.tags",
                "Tags...",
                "tag",
                "game",
                Scope::Game,
                40,
                "",
                n,
            ),
            core(
                "game.status",
                "Status",
                "flag",
                "game",
                Scope::Game,
                45,
                "",
                n,
            ),
            core(
                "game.properties",
                "Properties",
                "settings",
                "game",
                Scope::Game,
                60,
                "",
                n,
            ),
            core(
                "nav.playing",
                "Playing Now",
                "play-circle",
                "main",
                Scope::Main,
                0,
                "",
                n,
            ),
            core("nav.home", "Home", "home", "main", Scope::Main, 10, "", n),
            core(
                "nav.library",
                "Library",
                "library",
                "main",
                Scope::Main,
                20,
                "",
                n,
            ),
            // the ways in to the Categories page and the Hidden view (6.6)
            core(
                "nav.categories",
                "Categories",
                "folder",
                "main",
                Scope::Main,
                21,
                "",
                n,
            ),
            core(
                "nav.hidden",
                "Hidden games",
                "eye-off",
                "main",
                Scope::Main,
                22,
                "",
                n,
            ),
            core(
                "nav.search",
                "Search",
                "search",
                "main",
                Scope::Main,
                25,
                "y",
                n,
            ),
            core(
                "nav.themes",
                "Themes",
                "palette",
                "main",
                Scope::Main,
                30,
                "",
                n,
            ),
            core(
                "nav.settings",
                "Settings",
                "settings",
                "main",
                Scope::Main,
                40,
                "",
                n,
            ),
            core(
                "nav.extensions",
                "Extensions",
                "puzzle",
                "main",
                Scope::Main,
                45,
                "",
                n,
            ),
            core(
                "nav.power",
                "Power",
                "power",
                "power",
                Scope::Main,
                90,
                "",
                n,
            ),
            core(
                "app.exit",
                "Exit console",
                "log-out",
                "power",
                Scope::Power,
                0,
                "",
                n,
            ),
            core(
                "power.sleep",
                "Sleep",
                "moon",
                "power",
                Scope::Power,
                10,
                "",
                n,
            ),
            core(
                "power.restart",
                "Restart",
                "refresh",
                "power",
                Scope::Power,
                20,
                "",
                n,
            ),
            core(
                "power.shutdown",
                "Shut down",
                "power",
                "power",
                Scope::Power,
                30,
                "",
                n,
            ),
            core(
                "power.logout",
                "Log out",
                "user-x",
                "power",
                Scope::Power,
                40,
                "",
                n,
            ),
            core(
                "pause.resume",
                "Resume",
                "play",
                "primary",
                Scope::Pause,
                0,
                "a",
                n,
            ),
            core(
                "pause.quit",
                "Quit game",
                "stop",
                "power",
                Scope::Pause,
                90,
                "",
                n,
            ),
        ];
        r.items.extend(regs);
        // power actions that end the session are dangerous: Rust still asks first
        for it in &mut r.items {
            if matches!(
                it.item.id.as_str(),
                "power.shutdown" | "power.restart" | "power.logout" | "pause.quit"
            ) {
                it.item.danger = true;
            }
            // 1.9: the one action that ends the console itself
            if it.item.id == "app.exit" {
                it.item.quit = true;
            }
        }
        // game.stop turns `danger` on while a game runs, so it is listed here by id
        for id in ["game.stop", "app.exit", "power.sleep"] {
            r.set_confirm(id);
        }
        r
    }

    /// Add an extension action. Ids must be `<extension-id>/<action-id>`; core ids and
    /// duplicates are refused.
    #[allow(dead_code)] // planned entry point for extension actions, test-only today
    pub fn register_extension(
        &mut self,
        ext_id: &str,
        mut item: ActionItem,
        scope: Scope,
        order: i32,
        needs: Needs,
    ) -> Result<(), RegisterError> {
        if CORE_IDS.contains(&item.id.as_str()) {
            return Err(RegisterError::CoreIdReserved(item.id));
        }
        let ok = item.id.split_once('/').is_some_and(|(a, b)| {
            !a.is_empty() && !b.is_empty() && !b.contains('/') && a == ext_id
        });
        if !ok {
            return Err(RegisterError::BadExtensionId(item.id));
        }
        if self.items.iter().any(|r| r.item.id == item.id) {
            return Err(RegisterError::Duplicate(item.id));
        }
        if item.group.is_empty() {
            item.group = "extension".into();
        }
        item.enabled = true;
        self.items.push(Registered {
            item,
            scope,
            order,
            needs,
            source: ext_id.into(),
            confirm: false,
            parent: String::new(),
        });
        Ok(())
    }

    /// Put an action into the sub-list of another one (`open-sub`): same scope, one level deep.
    /// The parent becomes a submenu entry. False when either id is unknown, the scopes differ,
    /// or the parent is itself a child.
    #[allow(dead_code)] // planned entry point for extension actions, test-only today
    pub fn set_parent(&mut self, id: &str, parent: &str) -> bool {
        let Some(p) = self.items.iter().find(|r| r.item.id == parent) else {
            return false;
        };
        let (pscope, pparent) = (p.scope, p.parent.clone());
        let Some(c) = self.items.iter_mut().find(|r| r.item.id == id) else {
            return false;
        };
        if c.scope != pscope || !pparent.is_empty() || id == parent {
            return false;
        }
        c.parent = parent.to_string();
        if let Some(p) = self.items.iter_mut().find(|r| r.item.id == parent) {
            p.item.has_submenu = true;
        }
        true
    }

    /// Mark an action as one the app asks about before running it.
    pub fn set_confirm(&mut self, id: &str) {
        if let Some(r) = self.items.iter_mut().find(|r| r.item.id == id) {
            r.confirm = true;
        }
    }

    /// Does the app ask before running this action? A dangerous action always does.
    #[cfg(any(test, feature = "test-support"))]
    pub fn needs_confirm(&self, id: &str) -> bool {
        self.items
            .iter()
            .any(|r| r.item.id == id && (r.confirm || r.item.danger))
    }

    /// Remove every action of an extension (it was disabled or uninstalled).
    #[allow(dead_code)] // planned entry point for extension actions, test-only today
    pub fn unregister_extension(&mut self, ext_id: &str) {
        self.items.retain(|r| r.source != ext_id);
    }

    /// The ids of every registered action, in registration order.
    #[allow(dead_code)] // planned entry point for extension actions, test-only today
    pub fn ids(&self) -> Vec<String> {
        self.items.iter().map(|r| r.item.id.clone()).collect()
    }

    /// Number of registered actions.
    #[allow(dead_code)] // planned entry point for extension actions, test-only today
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Is the registry empty?
    #[allow(dead_code)] // planned entry point for extension actions, test-only today
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The ordered list for a scope with every dynamic detail resolved from `ctx`.
    pub fn resolve(&self, scope: Scope, ctx: &Ctx) -> Vec<ActionItem> {
        self.resolve_where(scope, ctx, |r| r.parent.is_empty())
    }

    /// The sub-list of an action (`Actions.open-sub`), filtered and ordered like `resolve`.
    pub fn resolve_sub(&self, parent: &str, ctx: &Ctx) -> Vec<ActionItem> {
        let Some(scope) = self
            .items
            .iter()
            .find(|r| r.item.id == parent)
            .map(|r| r.scope)
        else {
            return Vec::new();
        };
        self.resolve_where(scope, ctx, |r| r.parent == parent)
    }

    fn resolve_where(
        &self,
        scope: Scope,
        ctx: &Ctx,
        pick: impl Fn(&Registered) -> bool,
    ) -> Vec<ActionItem> {
        let mut out: Vec<(i32, i32, String, ActionItem)> = Vec::new();
        for r in self.items.iter().filter(|r| r.scope == scope && pick(r)) {
            if scope == Scope::Game && !ctx.has_game {
                continue;
            }
            if r.needs.installed && !ctx.installed {
                continue;
            }
            if r.needs.not_running && ctx.running {
                continue;
            }
            if r.needs.running && !ctx.running {
                continue;
            }
            let mut it = r.item.clone();
            if r.source == "core" && !adjust_core(&mut it, ctx) {
                continue;
            }
            // Unhide is the first row of a hidden game's menu, before Play (6.1, D16)
            let rk = if it.id == "game.unhide" {
                -1
            } else {
                rank(&it.group)
            };
            out.push((rk, r.order, it.id.clone(), it));
        }
        out.sort_by(|a, b| (a.0, a.1, &a.2).cmp(&(b.0, b.1, &b.2)));
        out.into_iter().map(|t| t.3).collect()
    }
}

/// Favourite, Add to category and Hide write Lutris's own data: greyed with the reason for a game
/// that is not in Lutris (D28) and while its old rows are checked (`cats_stale`, D39, D64).
fn lutris_write_row(it: &mut ActionItem, ctx: &Ctx) {
    if !ctx.lutris {
        it.enabled = false;
        it.hint = "This game is not in Lutris".into();
    } else if ctx.stale {
        it.enabled = false;
        it.hint = "Checking this game's old entries".into();
    }
}

/// Dynamic labels and enabled flags of the core actions. Returns false to drop the action.
fn adjust_core(it: &mut ActionItem, ctx: &Ctx) -> bool {
    match it.id.as_str() {
        "game.play" => {
            if ctx.running {
                return false;
            }
            it.enabled = ctx.installed;
            if !ctx.installed {
                it.hint = "Not installed".into();
            }
            if !ctx.starting.is_empty() {
                it.label = ctx.starting.clone();
                it.enabled = false;
                it.hint = "Waiting for the game".into();
            }
        }
        // while a launch is guarded ("Starting...", slow, Steam): the way to forget it
        "game.cancel-launch" => {
            if ctx.starting.is_empty() || ctx.running {
                return false;
            }
            it.hint = "Forget this launch so Play works again".into();
        }
        "game.stop" => {
            if !ctx.running {
                return false;
            }
            if !ctx.can_stop {
                it.enabled = false;
                it.hint = "Cannot stop".into();
            }
            it.danger = true;
        }
        "game.favourite" => {
            it.checked = ctx.favourite;
            it.label = if ctx.favourite {
                "Remove from favourites".into()
            } else {
                "Add to favourites".into()
            };
            lutris_write_row(it, ctx);
        }
        // Hide and Unhide follow `Game.hidden` (6.1): one of the two, never both
        "game.hide" => {
            if ctx.hidden {
                return false;
            }
            lutris_write_row(it, ctx);
        }
        // only in a category view, a tab and a collection page alike; never in a smart playlist,
        // whose members come from its rules (6.1)
        "game.remove-from-category" => {
            if !ctx.category_view || !ctx.lutris {
                return false;
            }
        }
        "game.unhide" => {
            if !ctx.hidden {
                return false;
            }
            // a game whose hidden fact is unknown (D64) is in the Hidden view: its Unhide is a
            // Lutris write like Hide, greyed while its old rows are checked (v2 defects-7)
            lutris_write_row(it, ctx);
        }
        // "Hidden games (n)", greyed at 0 (6.6)
        "nav.hidden" => {
            it.label = format!("Hidden games ({})", ctx.hidden_count);
            it.enabled = ctx.hidden_count > 0;
            if ctx.hidden_count == 0 {
                it.hint = "No games are hidden".into();
            }
        }
        // opens the `add-to-category` layer (6.4), not a sub-list
        "game.categories" => {
            lutris_write_row(it, ctx);
            if let Some(n) = ctx.categories
                && it.enabled
            {
                it.hint = match n {
                    0 => String::new(),
                    1 => "1 category".into(),
                    n => format!("{n} categories"),
                };
            }
        }
        "nav.playing" => {
            if !ctx.any_running {
                return false;
            }
            if !ctx.playing_name.is_empty() {
                it.hint = ctx.playing_name.clone();
            }
        }
        "nav.power" => it.has_submenu = true,
        // the organizer's rows (6.9): only with the console's own data file
        "game.tags" => {
            if !ctx.organizing {
                return false;
            }
        }
        "game.status" => {
            if !ctx.organizing {
                return false;
            }
            it.has_submenu = true;
        }
        _ => {}
    }
    true
}

#[cfg(test)]
#[path = "actions_tests.rs"]
mod tests;
