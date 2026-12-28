//! The 6.0 table "Keys per zone" as one const (phase 4 spec 6.0 rule 2, D82): every zone, what
//! each key does there, and the hint the bar shows for it. The table in `docs/phase4-spec.md` is
//! this const printed (`markdown`; the test `the_spec_table_is_zone_keys` compares them), so the
//! zones cannot drift. Made from the spec once by a script; edit both together.

/// The keys of a zone, in the column order of the table.
#[cfg(any(test, feature = "test-support"))]
pub const KEYS: [&str; 9] = [
    "A", "B", "X", "Y", "Menu", "Select", "Guide", "LB / RB", "LT / RT",
];

/// The glyph of each key column in `Input.hints` (LT / RT has no hint: the bar keeps the keys
/// that act on the focus, and first / last is a move, like the d-pad).
pub const GLYPHS: [&str; 9] = ["a", "b", "x", "y", "start", "select", "guide", "lb+rb", ""];

/// One row of the table.
#[derive(Debug, Clone, Copy)]
pub struct ZoneRow {
    /// the "Zone" cell as the spec writes it
    #[allow(dead_code)] // read by the spec-table test only
    pub zone: &'static str,
    /// the cells of the keys, in `KEYS` order ("none": the key does nothing there)
    #[allow(dead_code)] // read by the spec-table test only
    pub cells: [&'static str; 9],
    /// the hint of each key ("" none; `{name}` is worked out from the state by `hints_for`)
    pub hints: [&'static str; 9],
}

/// The table of 6.0, row by row.
pub const ZONE_KEYS: &[ZoneRow] = &[
    ZoneRow {
        zone: r#"`shelf` on `home` (the tiles)"#,
        cells: [
            r#"open the game's page"#,
            r#"none (Home is the root; the host's hold-B still works)"#,
            r#"none"#,
            r#"search"#,
            r#"game menu on a tile, **inert on a shelf header**"#,
            r#"none"#,
            r#"main menu"#,
            r#"back / forward 6 tiles"#,
            r#"first / last tile"#,
        ],
        hints: [
            "Open",
            "",
            "",
            "Search",
            "Menu",
            "",
            "Main menu",
            "6 tiles",
            "",
        ],
    },
    ZoneRow {
        zone: r#"`top` on `home` (the top bar)"#,
        cells: [
            r#"open the root"#,
            r#"down to the tiles"#,
            r#"none"#,
            r#"search"#,
            r#"none"#,
            r#"none"#,
            r#"main menu"#,
            r#"none"#,
            r#"none"#,
        ],
        hints: ["Open", "Tiles", "", "Search", "", "", "Main menu", "", ""],
    },
    ZoneRow {
        zone: r#"`details`, `gear`, `properties`, `more`, or the primary button (any other zone) on `game`"#,
        cells: [
            r#"the focused button"#,
            r#"back"#,
            r#"favourite on or off"#,
            r#"none"#,
            r#"game menu"#,
            r#"the Details page"#,
            r#"main menu"#,
            r#"none"#,
            r#"none"#,
        ],
        hints: [
            "{primary}",
            "Back",
            "{favourite}",
            "",
            "Menu",
            "Details",
            "Main menu",
            "",
            "",
        ],
    },
    ZoneRow {
        zone: r#"`grid` on `library`"#,
        cells: [
            r#"open game"#,
            r#"back (Home)"#,
            r#"sort"#,
            r#"search"#,
            r#"game menu"#,
            r#"filter panel"#,
            r#"main menu"#,
            r#"previous / next tab"#,
            r#"first / last game, or previous / next group when grouped"#,
        ],
        hints: [
            "Open",
            "Back",
            "Sort",
            "Search",
            "Menu",
            "Filter",
            "Main menu",
            "Tab",
            "",
        ],
    },
    ZoneRow {
        zone: r#"`grid` on `collection`"#,
        cells: [
            r#"open game"#,
            r#"back"#,
            r#"sort"#,
            r#"search"#,
            r#"game menu"#,
            r#"filter panel"#,
            r#"main menu"#,
            r#"**none** (no strip on this route; the hint is left out)"#,
            r#"first / last game"#,
        ],
        hints: [
            "Open",
            "Back",
            "Sort",
            "Search",
            "Menu",
            "Filter",
            "Main menu",
            "",
            "",
        ],
    },
    ZoneRow {
        zone: r#"`grid` on `search`"#,
        cells: [
            r#"open game"#,
            r#"back"#,
            r#"none (results keep the search order)"#,
            r#"search"#,
            r#"game menu"#,
            r#"none (search has its own bar)"#,
            r#"main menu"#,
            r#"**none**"#,
            r#"first / last game"#,
        ],
        hints: [
            "Open",
            "Back",
            "",
            "Search",
            "Menu",
            "",
            "Main menu",
            "",
            "",
        ],
    },
    ZoneRow {
        zone: r#"`grid` on `hidden`"#,
        cells: [
            r#"open game"#,
            r#"back"#,
            r#"sort"#,
            r#"**none** (review 3; requests-5: the Hidden view ignores search text, 5.7, and the global search leaves hidden games out unless "show hidden games" is on, so a Y hint there could not find a hidden game; a hidden game is found by sorting and scrolling)"#,
            r#"game menu"#,
            r#"none (a flat management list, D77)"#,
            r#"main menu"#,
            r#"**none**"#,
            r#"first / last game"#,
        ],
        hints: [
            "Open",
            "Back",
            "Sort",
            "",
            "Unhide",
            "",
            "Main menu",
            "",
            "",
        ],
    },
    ZoneRow {
        zone: r#"`group-header`"#,
        cells: [
            r#"collapse or expand"#,
            r#"back"#,
            r#"sort"#,
            r#"search"#,
            r#"none"#,
            r#"filter panel"#,
            r#"main menu"#,
            r#"previous / next tab"#,
            r#"previous / next group"#,
        ],
        hints: [
            "Collapse",
            "Back",
            "Sort",
            "Search",
            "",
            "Filter",
            "Main menu",
            "Tab",
            "",
        ],
    },
    ZoneRow {
        zone: r#"`filter-sections` (the Filter pane)"#,
        cells: [
            r#"a facet opens its values (zone `filter-values`, or `filter-range` for a ranged facet); on the row "Save as playlist" A runs it"#,
            r#"**close the panel**"#,
            r#"clear the facet"#,
            r#"none"#,
            r#"none"#,
            r#"close the panel"#,
            r#"none"#,
            r#"previous / next pane"#,
            r#"none"#,
        ],
        hints: ["Select", "Close", "Clear", "", "", "Close", "", "Pane", ""],
    },
    ZoneRow {
        zone: r#"`filter-oneof` (the Sort pane and the Group pane)"#,
        cells: [
            r#"select the row (Sort: the field; Group: the mode, "None" first); **Left / Right flips the direction on a Sort row** and does nothing on a Group row"#,
            r#"**close the panel**"#,
            r#"reset (Sort: the default sort; Group: None)"#,
            r#"none"#,
            r#"none"#,
            r#"close the panel"#,
            r#"none"#,
            r#"previous / next pane"#,
            r#"none"#,
        ],
        hints: ["Select", "Close", "Reset", "", "", "Close", "", "Pane", ""],
    },
    ZoneRow {
        zone: r#"`filter-range` (a ranged facet: the stepper)"#,
        cells: [
            r#"switch the active end (from, to)"#,
            r#"**back to `filter-sections`**, focus on the facet row"#,
            r#"clear the facet"#,
            r#"none"#,
            r#"none"#,
            r#"close the panel"#,
            r#"none"#,
            r#"none"#,
            r#"none"#,
        ],
        hints: ["From / to", "Back", "Clear", "", "", "Close", "", "", ""],
    },
    ZoneRow {
        zone: r#"`filter-values`"#,
        cells: [
            r#"cycle a value (off, include, exclude)"#,
            r#"**back to `filter-sections`**, focus on the facet row"#,
            r#"clear the facet"#,
            r#"search in the facet"#,
            r#"none"#,
            r#"close the panel"#,
            r#"none"#,
            r#"none"#,
            r#"none"#,
        ],
        hints: ["Toggle", "Back", "Clear", "Search", "", "Close", "", "", ""],
    },
    ZoneRow {
        zone: r#"`presets` (the Presets pane)"#,
        cells: [
            r#"apply (on "Save changes to <preset>": save it)"#,
            r#"close the panel"#,
            r#"rename"#,
            r#"delete (confirmation window)"#,
            r#"**Undo menu** (one row, only while an undo is pending; else inert)"#,
            r#"close the panel"#,
            r#"none"#,
            r#"previous / next pane"#,
            r#"none"#,
        ],
        hints: [
            "Apply", "Close", "Rename", "Delete", "Undo", "Close", "", "Pane", "",
        ],
    },
    ZoneRow {
        zone: r#"`props-rows`"#,
        cells: [
            r#"edit the row"#,
            r#"back (guard)"#,
            r#"**Reset** (one label for both kinds of row: a Lutris row goes back to inherited, an Organize row to unknown; the hint reads "X Reset" only while the focused row has something to reset, so the same key never has two labels in the zone)"#,
            r#"**row menu on a `pairs` row** (Override, Disable here, Remove, Rename variable; none on other rows; the hint "Y Actions" shows only on a focused pair)"#,
            r#"Save (the key only; a right-click is never Save, 6)"#,
            r#"none"#,
            r#"main menu (guard)"#,
            r#"previous / next page"#,
            r#"none"#,
        ],
        hints: [
            "Edit",
            "Back",
            "{reset}",
            "{pair}",
            "Save",
            "",
            "Main menu",
            "Page",
            "",
        ],
    },
    ZoneRow {
        zone: r#"`manage-list`"#,
        cells: [
            r#"**organizer page row (tags, statuses, fields): opens the row menu** (`Manage.edit(id)`, the same menu as Menu; 6.9); **Categories page row: opens the category or playlist, or runs the New row** (6.3); the hint reads "Actions" or "Open" from the route params"#,
            r#"back"#,
            r#"rename (text entry prefilled)"#,
            r#"none"#,
            r#"row menu (its last row is Undo while one is pending)"#,
            r#"none"#,
            r#"main menu"#,
            r#"none"#,
            r#"none"#,
        ],
        hints: [
            "{manage}",
            "Back",
            "Rename",
            "",
            "Menu",
            "",
            "Main menu",
            "",
            "",
        ],
    },
    ZoneRow {
        zone: r#"`rule-tree`"#,
        cells: [
            r#"edit the row: a leaf = field, operator, value in turn; a group = next mode; Name = text entry; Sort = picker; Limit = number entry; Save = save (6.10 item 4)"#,
            r#"back (guard)"#,
            r#"none"#,
            r#"none"#,
            r#"row menu"#,
            r#"none"#,
            r#"main menu (guard)"#,
            r#"none"#,
            r#"none"#,
        ],
        hints: ["Edit", "Back", "", "", "Menu", "", "Main menu", "", ""],
    },
    ZoneRow {
        zone: r#"`picker-multi`"#,
        cells: [
            r#"toggle a row"#,
            r#"close (for `add-to-category` and the game menu's tag, status and field pickers every A already wrote, so B only closes; **for a form-owned picker `form:organize:<row>` B discards the toggles**, the form keeps its old value)"#,
            r#"none"#,
            r#"none"#,
            r#"**done: accept the toggled set (rule editor values and a form-owned picker `form:organize:<row>`, which then returns the set to the form and writes nothing); for `add-to-category` and the game menu's tag, status and field pickers Menu only closes** (the hint text says which; test `ui_picker_form_owned_b_discards`)"#,
            r#"none"#,
            r#"none"#,
            r#"none"#,
            r#"first / last row"#,
        ],
        hints: [
            "Toggle",
            "{picker-b}",
            "",
            "",
            "{picker-menu}",
            "",
            "",
            "",
            "",
        ],
    },
    ZoneRow {
        zone: r#"`props-pages` (the page strip of Properties; Up from the first row)"#,
        cells: [
            r#"enter the page's rows"#,
            r#"back (guard)"#,
            r#"none"#,
            r#"none"#,
            r#"Save"#,
            r#"none"#,
            r#"main menu (guard)"#,
            r#"previous / next page (Left / Right too)"#,
            r#"none"#,
        ],
        hints: ["Open", "Back", "", "", "Save", "", "Main menu", "Page", ""],
    },
    ZoneRow {
        zone: r#"`osk-suggestions`"#,
        cells: [
            r#"pick the suggestion"#,
            r#"back to the keys"#,
            r#"none"#,
            r#"none"#,
            r#"done (commit)"#,
            r#"none"#,
            r#"none"#,
            r#"none"#,
            r#"none"#,
        ],
        hints: ["Pick", "Keys", "", "", "Done", "", "", "", ""],
    },
    ZoneRow {
        zone: r#"`top` on `library` (the tab strip, Up from the first grid row)"#,
        cells: [
            r#"enter the grid"#,
            r#"back"#,
            r#"none"#,
            r#"search"#,
            r#"tab menu (`menu-target-kind = collection`): Rename, Delete, Edit rules, Show on tab strip, Manage categories (`nav.categories`, 6.6) for a category or playlist tab; **on All, Favourites, Recent only the Undo row while an undo is pending, otherwise inert**"#,
            r#"filter panel"#,
            r#"main menu"#,
            r#"previous / next tab"#,
            r#"first / last tab"#,
        ],
        hints: [
            "Open",
            "Back",
            "",
            "Search",
            "Menu",
            "Filter",
            "Main menu",
            "Tab",
            "",
        ],
    },
    ZoneRow {
        zone: r#"`empty` (a list with no games; **Up on `library` enters `top`, the strip**, so an empty category's tab menu is reachable; test `ui_empty_up_enters_top`)"#,
        cells: [
            r#"run `Library.empty-action` (`library.clear-filters` when `filtered-out`); no action: nothing"#,
            r#"back"#,
            r#"none"#,
            r#"search"#,
            r#"**Undo menu** (one row "Undo: <what>", only while an undo is pending; else inert)"#,
            r#"filter panel on `library` and `collection`, none on `hidden` and `search`"#,
            r#"main menu"#,
            r#"previous / next tab (Library route only)"#,
            r#"none"#,
        ],
        hints: [
            "{empty}",
            "Back",
            "",
            "Search",
            "Undo",
            "Filter",
            "Main menu",
            "Tab",
            "",
        ],
    },
];

/// The table as markdown, as `docs/phase4-spec.md` 6.0 has it.
#[cfg(any(test, feature = "test-support"))]
pub fn markdown() -> String {
    let mut s = format!("| Zone | {} |\n", KEYS.join(" | "));
    s.push_str(&format!("|{}\n", "---|".repeat(KEYS.len() + 1)));
    for r in ZONE_KEYS {
        s.push_str(&format!("| {} | {} |\n", r.zone, r.cells.join(" | ")));
    }
    s
}

/// The row of a zone by its index name (the `ZONE_*` consts below).
pub const SHELF_HOME: usize = 0;
pub const TOP_HOME: usize = 1;
pub const GAME: usize = 2;
pub const GRID_LIBRARY: usize = 3;
pub const GRID_COLLECTION: usize = 4;
pub const GRID_SEARCH: usize = 5;
pub const GRID_HIDDEN: usize = 6;
pub const GROUP_HEADER: usize = 7;
pub const FILTER_SECTIONS: usize = 8;
pub const FILTER_ONEOF: usize = 9;
pub const FILTER_RANGE: usize = 10;
pub const FILTER_VALUES: usize = 11;
pub const PRESETS: usize = 12;
pub const PROPS_ROWS: usize = 13;
pub const MANAGE_LIST: usize = 14;
pub const RULE_TREE: usize = 15;
pub const PICKER_MULTI: usize = 16;
pub const PROPS_PAGES: usize = 17;
pub const OSK_SUGGESTIONS: usize = 18;
pub const TOP_LIBRARY: usize = 19;
pub const EMPTY: usize = 20;

#[cfg(test)]
mod tests {
    use super::*;

    /// 6.0 rule 2: the table of the spec is this const, cell for cell.
    #[test]
    fn the_spec_table_is_zone_keys() {
        let spec = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/phase4-spec.md"),
        )
        .unwrap();
        let at = spec.find("### 6.0 Keys per zone").expect("the 6.0 heading");
        let table: String = spec[at..]
            .lines()
            .skip_while(|l| !l.starts_with('|'))
            .take_while(|l| l.starts_with('|'))
            .map(|l| format!("{l}\n"))
            .collect();
        assert_eq!(table, markdown());
    }

    /// One meaning per key per zone, and a hint only for a key that does something there.
    #[test]
    fn a_hint_only_for_a_live_key() {
        for r in ZONE_KEYS {
            for (k, (c, h)) in KEYS.iter().zip(r.cells.iter().zip(r.hints)) {
                let none = c.starts_with("none") || c.starts_with("**none**");
                assert!(
                    !(none && !h.is_empty()),
                    "{} {k}: a hint for a dead key",
                    r.zone
                );
            }
        }
    }
}
