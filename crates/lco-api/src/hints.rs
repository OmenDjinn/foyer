//! `Input.hints`: the button prompts of the current zone and layer, built here so labels always
//! match the active key map (spec 5.4). Glyph ids: a b x y lb rb lt rt start select guide dpad
//! dpad-v dpad-h stick l3 r3 key-<name>, and `lb+rb` (one hint for the shoulder pair: the theme
//! draws both glyphs). The list is ordered by importance (the A and B prompts first): a bar with
//! too little room drops hints from the end.

use super::mirror::Hint;
use super::zone_keys::{self as zk, ZONE_KEYS};

fn h(glyph: &str, label: &str) -> Hint {
    Hint {
        glyph: glyph.into(),
        label: label.into(),
        enabled: true,
        // the Hub fills no letters (the face is the host's word for a disc, 1.21)
        face: String::new(),
    }
}

/// The hints a theme of the given `api` can draw. `lb+rb` is new in API 1.1: a theme that declares
/// 1.0 may draw `h.glyph` with its own code and would print the raw text, so it gets the two
/// shoulder prompts as separate hints with the same label. An empty or unreadable `api` (no theme
/// listed yet) counts as current.
pub fn for_api(hints: Vec<Hint>, api: &str) -> Vec<Hint> {
    let mut it = api.split('.').map(|x| x.parse::<u32>());
    let old = match (it.next(), it.next()) {
        (Some(Ok(maj)), Some(Ok(min))) => (maj, min) < (1, 1),
        _ => false,
    };
    if !old {
        return hints;
    }
    hints
        .into_iter()
        .flat_map(|x| {
            if x.glyph == "lb+rb" {
                let mut a = x.clone();
                a.glyph = "lb".into();
                let mut b = x;
                b.glyph = "rb".into();
                vec![a, b]
            } else {
                vec![x]
            }
        })
        .collect()
}

/// Facts of the hub the prompts need and the API state does not hold (6.0 rule 2).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HubFacts {
    /// the focused tab's menu has rows
    pub menu_tab: bool,
    /// an Undo is pending
    pub undo_pending: bool,
    /// the loaded look drives `Nav.roots` with LB/RB
    pub lb_rb_roots: bool,
}

/// Facts about the selected game that change the prompts.
#[derive(Clone, Debug, Default)]
pub struct GameFacts {
    /// a game is selected
    pub has_game: bool,
    /// it is running
    pub running: bool,
    /// it is a favourite (the X prompt reads Unfavourite)
    pub favourite: bool,
    /// it can be played (a not-installed game has no Play prompt)
    pub installed: bool,
    /// The label of the first game action (`Actions.game[0]`): what A does on the game's own
    /// buttons. Empty: worked out from the flags above.
    pub a_label: String,
    /// Is that first action enabled?
    pub a_enabled: bool,
    /// the active theme has more than one variant (the theme page shows the Y prompt)
    pub variants: bool,
    /// the focused tab's menu has rows (6.0 rule 1: Menu is inert on All, Favourites and Recent
    /// unless an Undo is pending)
    pub menu_tab: bool,
    /// an Undo is pending (the `empty` zone's and the Presets pane's Menu)
    pub undo_pending: bool,
    /// the loaded look drives `Nav.roots` with LB/RB (`[nav] lb_rb = "roots"`, 6.0, 7.4)
    pub lb_rb_roots: bool,
    /// `Library.empty-action` ("" none: A does nothing in zone `empty`)
    pub empty_action: String,
    /// the Categories page (A opens a row) rather than an organizer page (A opens its menu)
    pub manage_open: bool,
    /// the open picker toggles rows
    pub picker_multi: bool,
    /// the open picker hands its set back (a form-owned picker or a rule editor value): Menu is
    /// Done and B discards; the pickers that write at once close on either
    pub picker_returns: bool,
    /// Save can run (the Menu key of Properties, D42)
    pub can_save: bool,
}

impl GameFacts {
    /// A selected game that is installed, not running and not a favourite.
    #[cfg(any(test, feature = "test-support"))]
    pub fn plain() -> GameFacts {
        GameFacts {
            has_game: true,
            installed: true,
            ..Default::default()
        }
    }
}

/// What A does on a game's own buttons and in what state, from the first action of the
/// registry (Play, or Stop for a running game, or a disabled Stop).
fn primary(g: &GameFacts) -> (String, bool) {
    if !g.a_label.is_empty() {
        (g.a_label.clone(), g.a_enabled)
    } else if g.running {
        ("Stop".into(), true)
    } else {
        ("Play".into(), g.installed)
    }
}

/// The row of [`ZONE_KEYS`] for the top of the stack, if the 6.0 table has one.
pub fn zone_row(route: &str, layer: &str, zone: &str, picker_multi: bool) -> Option<usize> {
    Some(match (layer, route, zone) {
        ("osk" | "text-entry", _, "osk-suggestions") => zk::OSK_SUGGESTIONS,
        ("picker" | "add-to-category", _, _) if picker_multi || layer == "add-to-category" => {
            zk::PICKER_MULTI
        }
        ("filter", _, "filter-sections") => zk::FILTER_SECTIONS,
        ("filter", _, "filter-oneof") => zk::FILTER_ONEOF,
        ("filter", _, "filter-range") => zk::FILTER_RANGE,
        ("filter", _, "filter-values") => zk::FILTER_VALUES,
        ("filter", _, "presets") => zk::PRESETS,
        ("none" | "", "home", "top") => zk::TOP_HOME,
        ("none" | "", "home", _) => zk::SHELF_HOME,
        ("none" | "", "game", _) => zk::GAME,
        ("none" | "", "library" | "collection" | "search" | "hidden", "empty") => zk::EMPTY,
        ("none" | "", "library" | "collection", "group-header") => zk::GROUP_HEADER,
        ("none" | "", "library", "top") => zk::TOP_LIBRARY,
        // the grids; a zone name Rust does not know on these routes gets the grid's keys
        ("none" | "", "library", _) => zk::GRID_LIBRARY,
        ("none" | "", "collection", _) => zk::GRID_COLLECTION,
        ("none" | "", "search", "grid" | "results") => zk::GRID_SEARCH,
        ("none" | "", "hidden", _) => zk::GRID_HIDDEN,
        ("none" | "", "properties", "props-pages") => zk::PROPS_PAGES,
        ("none" | "", "properties", _) => zk::PROPS_ROWS,
        ("none" | "", "categories", "manage-list") => zk::MANAGE_LIST,
        ("none" | "", "categories", "rule-tree") => zk::RULE_TREE,
        _ => return None,
    })
}

/// The hint of one key of a table row, worked out from the state; None when the key does nothing
/// there now (6.0 rule 2: the Menu prompt only when the menu has rows, Select only where the
/// filter panel opens, LB/RB only with a strip or a look that drives roots).
fn row_hint(route: &str, zone: &str, row: usize, key: usize, g: &GameFacts) -> Option<Hint> {
    let label = ZONE_KEYS[row].hints[key];
    let roots_row = matches!(
        row,
        zk::SHELF_HOME
            | zk::TOP_LIBRARY
            | zk::GRID_LIBRARY
            | zk::GRID_COLLECTION
            | zk::GRID_SEARCH
            | zk::GRID_HIDDEN
            | zk::GROUP_HEADER
            | zk::EMPTY
            | zk::RULE_TREE
    );
    // LB/RB: with a look that drives roots they change the root on these rows (6.0, 7.4)
    if key == 7 && roots_row && g.lb_rb_roots {
        return Some(h("lb+rb", "Section"));
    }
    let label: String = match label {
        "" => return None,
        "{primary}" => {
            let (label, enabled) = match zone {
                "details" => ("Details".to_string(), true),
                "gear" | "properties" => ("Properties".to_string(), true),
                "more" => ("More".to_string(), true),
                _ => primary(g),
            };
            let mut a = h("a", &label);
            a.enabled = enabled;
            return Some(a);
        }
        "{favourite}" => if g.favourite {
            "Unfavourite"
        } else {
            "Favourite"
        }
        .into(),
        "{empty}" => match g.empty_action.as_str() {
            "" => return None,
            "library.clear-filters" => "Clear filters".into(),
            _ => "Continue".into(),
        },
        "{manage}" => if g.manage_open { "Open" } else { "Actions" }.into(),
        "{picker-b}" => if g.picker_returns { "Cancel" } else { "Close" }.into(),
        "{picker-menu}" => if g.picker_returns { "Done" } else { "Close" }.into(),
        // X Reset and Y Actions follow the focused row, which only the theme knows (no API
        // reports it): left out rather than drawn on a row where the key does nothing
        "{reset}" | "{pair}" => return None,
        other => other.into(),
    };
    let live = match key {
        // Menu: a menu with rows (rule 1), Save while it can run
        4 => match row {
            zk::SHELF_HOME
            | zk::GAME
            | zk::GRID_LIBRARY
            | zk::GRID_COLLECTION
            | zk::GRID_SEARCH
            | zk::GRID_HIDDEN => g.has_game,
            zk::TOP_LIBRARY => g.menu_tab,
            zk::EMPTY | zk::PRESETS => g.undo_pending,
            zk::PROPS_ROWS | zk::PROPS_PAGES => g.can_save,
            _ => true,
        },
        // Select: the filter panel opens on the library and its collections only
        5 => match row {
            zk::GRID_LIBRARY
            | zk::GRID_COLLECTION
            | zk::GROUP_HEADER
            | zk::TOP_LIBRARY
            | zk::EMPTY => matches!(route, "library" | "collection"),
            _ => true,
        },
        // LB/RB of the tab strip: only the library route has one
        7 => match row {
            zk::GRID_LIBRARY | zk::GROUP_HEADER | zk::TOP_LIBRARY | zk::EMPTY => route == "library",
            _ => true,
        },
        // Y in zone `empty`: search, except in the Hidden view (it ignores search text, 5.7)
        3 => !(row == zk::EMPTY && route == "hidden"),
        // A on a grid opens the focused game
        0 => {
            !matches!(
                row,
                zk::GRID_LIBRARY | zk::GRID_COLLECTION | zk::GRID_SEARCH | zk::GRID_HIDDEN
            ) || g.has_game
        }
        _ => true,
    };
    live.then(|| h(zk::GLYPHS[key], &label))
}

/// The bar of a table row, most important first: a bar that is too narrow drops from the end
/// (A, B and Menu stay, r26-BS-1).
fn table_hints(route: &str, zone: &str, row: usize, g: &GameFacts) -> Vec<Hint> {
    // A, B, Menu, X, Y, Select, LB/RB, Guide (LT / RT has no hint)
    [0, 1, 4, 2, 3, 5, 7, 6]
        .into_iter()
        .filter_map(|k| row_hint(route, zone, row, k, g))
        .collect()
}

/// Hints for the top of the stack. `layer` is `none` or a layer id; `zone` is what the theme
/// reported in `Nav.zone` (may be empty). Where the 6.0 table has the zone, the bar is its row
/// ([`ZONE_KEYS`]) with the facts applied; the other pages and layers keep their own sets. The
/// labels are built from the state: the first game action (Play, Stop), Favourite or
/// Unfavourite; a prompt for a key that does nothing is left out. On the game page a theme may
/// report the focused button as the zone (`details`, `gear` or `properties`, `more`): A then
/// says what that button does.
pub fn hints_for(route: &str, layer: &str, zone: &str, g: GameFacts) -> Vec<Hint> {
    // phase 6a: the blade strip of a look whose roots are blades (Silver Blades): Left/Right (and
    // LB/RB) switch the blade, A and B go down into the blade's page, Guide opens the main menu; on
    // every page, before the zone table's rows for the route
    if zone == "blades" && matches!(layer, "none" | "") {
        return vec![
            h("a", "Open"),
            h("b", "Back"),
            h("dpad-h", "Switch"),
            h("guide", "Main menu"),
        ];
    }
    if let Some(row) = zone_row(route, layer, zone, g.picker_multi) {
        return table_hints(route, zone, row, &g);
    }
    match layer {
        "osk" | "text-entry" => {
            return vec![
                h("a", "Type"),
                h("x", "Backspace"),
                h("y", "Space"),
                h("start", "Done"),
                h("b", "Cancel"),
            ];
        }
        "dialog" => return vec![h("a", "Select"), h("b", "Cancel")],
        // a one-of picker: A picks and closes
        "picker" => return vec![h("a", "Select"), h("b", "Close")],
        "main-menu" | "context-menu" | "submenu" | "power" | "pause" => {
            return vec![h("a", "Select"), h("b", "Close")];
        }
        // the four panes of the filter panel (6.0 rule 4): LB/RB switch panes on the pane level;
        // the value lists are one level down, where B goes back and LB/RB do nothing
        "filter" => {
            return match zone {
                "filter-values" => vec![h("a", "Toggle"), h("b", "Back")],
                "filter-range" => vec![h("a", "Set"), h("b", "Back")],
                "filter-oneof" | "filter-sections" | "presets" => {
                    vec![h("a", "Select"), h("lb+rb", "Pane"), h("b", "Close")]
                }
                _ => vec![h("a", "Toggle"), h("x", "Clear"), h("b", "Close")],
            };
        }
        _ => {}
    }
    let mut v = Vec::new();
    match route {
        "details" => {
            // a read-only page: nothing to select
            v.push(h("b", "Back"));
        }
        "search" => {
            v.push(h("a", "Open"));
            v.push(h("b", "Back"));
            v.push(h("y", "Edit"));
        }
        "theme-picker" => {
            // the page's own keys: Return applies, F2 opens the parameters, F3 steps the
            // variants, Page up/down the palettes
            v.push(h("a", "Apply"));
            v.push(h("b", "Back"));
            v.push(h("x", "Params"));
            if g.variants {
                v.push(h("y", "Variant"));
            }
            v.push(h("lb+rb", "Palette"));
        }
        "extensions" => {
            v.push(h("a", "On/Off"));
            v.push(h("b", "Back"));
            v.push(h("x", "Settings"));
            v.push(h("y", "Remove"));
            v.push(h("select", "Rescan"));
        }
        "settings" | "theme-builder" => {
            v.push(h("a", if zone == "tabs" { "Open" } else { "Edit" }));
            v.push(h("b", "Back"));
            v.push(h("lb+rb", "Page"));
        }
        _ => {
            v.push(h("a", "Select"));
            v.push(h("b", "Back"));
        }
    }
    v
}

#[cfg(test)]
#[path = "hints_tests.rs"]
mod tests;
