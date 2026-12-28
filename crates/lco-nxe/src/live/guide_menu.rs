//! The guide's lists (`GuideMenu`, Theme API 1.21): `Actions.main` and `Actions.power` sorted into the guide's tabs, the
//! names of the tabs and their empty texts, written again whenever one of them or the profile's name or the library's
//! title is written. The sort is `lco_core::guide_menu`; the theme only draws the lists and keeps its cursor.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::guide_menu::{self as menu, Fact, Slot};
use slint::Model;

/// What was last written to each `GuideMenu` property, so that a list that did not change is not written again
/// (the theme keeps its cursor on a row when the list under it changes; a write of the same rows is no change).
#[derive(Default)]
pub(super) struct GuideMenu {
    last: RefCell<BTreeMap<&'static str, String>>,
}

fn items(v: &Value) -> Vec<Value> {
    match v {
        Value::Model(m) => m.iter().collect(),
        _ => Vec::new(),
    }
}

/// Is this layer a game's menu?
fn game_menu(layer: &(String, String)) -> bool {
    layer.0 == "context-menu" && !layer.1.starts_with("category:")
}

impl Live {
    /// Whether the write of `global.prop` changes what the guide shows.
    pub(super) fn guide_menu_watches(g: &str, p: &str) -> bool {
        matches!(
            (g, p),
            ("Actions", "main")
                | ("Actions", "power")
                | ("Profile", "name")
                | ("Library", "view-title")
        )
    }

    pub(super) fn guide_menu_put(&self, prop: &'static str, v: Value) {
        // a model is equal only to itself: what was written is compared by its text
        let key = format!("{v:?}");
        if self.guide_menu.last.borrow().get(prop) == Some(&key) {
            return;
        }
        self.guide_menu.last.borrow_mut().insert(prop, key);
        self.put("GuideMenu", prop, v);
    }

    /// The row of a place, as the theme draws it: the icon blank where the guide shows a place of the app without one.
    fn guide_menu_row(&self, slot: Slot, main: &[Value], power: &[Value]) -> Value {
        let row = match slot {
            Slot::Main(i) => main[i].clone(),
            Slot::Power(i) => power[i].clone(),
            Slot::Quick => {
                return self.made(
                    "action",
                    &[
                        ("id", s("quick")),
                        ("label", s(&menu::quick_label())),
                        ("group", s("quick")),
                        ("enabled", b(true)),
                    ],
                );
            }
            // 1.35: a hot row is the host's own (`hot.rs`); a place that is gone since the sort is an empty row
            Slot::HotPlayer(_) | Slot::HotSystem(_) => {
                return self
                    .hot_row(slot)
                    .unwrap_or_else(|| self.made("action", &[]));
            }
        };
        if menu::blank_icon(
            &text(&field(&row, "group")),
            &text(&field(&row, "id")),
            &text(&field(&row, "hint")),
        ) {
            with(&row, &[("icon", s(""))])
        } else {
            row
        }
    }

    /// `tab-list`, `tab-kinds` and `tab-empty` (1.27): the tabs by kind, with Share before System when `share`. `tab-start`
    /// (1.29): the index of the player's tab, the one the guide opens on.
    pub(super) fn tab_members(&self, share: bool) {
        let strings = |v: Vec<String>| rows(v.iter().map(|t| s(t)).collect());
        let kinds = menu::tab_kinds(share)
            .iter()
            .map(|k| k.to_string())
            .collect();
        self.guide_menu_put(
            "tab-list",
            strings(menu::tab_list(&text(&self.get("Profile", "name")), share)),
        );
        self.guide_menu_put("tab-kinds", strings(kinds));
        self.guide_menu_put("tab-empty", strings(menu::tab_empty(share)));
        let start = menu::tab_kinds(share)
            .iter()
            .position(|k| *k == "player")
            .unwrap_or(0);
        self.guide_menu_put("tab-start", n(start as f64));
    }

    /// `GuideMenu.menu-id` and `menu-items` (1.39): the small menu of a row. `share` are the lengths of Save gameplay
    /// while they are open; else the menu of "Volume and brightness" is looked at. "More options" of a game's menu comes
    /// before both, since that menu lies over the guide. The only place that writes the two.
    pub(super) fn small_menu(&self, share: Option<Vec<Value>>) {
        let more = self.more_menu();
        let id = menu::menu_id(more.is_some(), share.is_some(), self.hot_menu().is_some());
        let items = more
            .or(share)
            .or_else(|| self.hot_menu())
            .unwrap_or_default();
        self.guide_menu_put("menu-items", rows(items));
        self.guide_menu_put("menu-id", s(id));
        if id.is_empty() {
            self.menu_stick_rest();
        }
    }

    /// A small menu is open, in the guide or over a game's menu.
    pub(super) fn small_menu_open(&self) -> bool {
        !text(&self.get("GuideMenu", "menu-id")).is_empty()
    }

    /// `GuideMenu.menu-close` (1.39), and whatever else ends the open menu.
    pub(super) fn guide_menu_close(&self) {
        if self.more_menu().is_some() {
            self.menu_more.set(false);
            self.small_menu(None);
        }
        if self.hot_menu_close() {
            self.guide_menu();
        }
        self.captures_drop_close();
    }

    /// The rows under "More options" of a game's menu while they are open as a small menu (1.39): only while that menu is
    /// the layer in front. A theme older than 1.39 gets them in the menu itself (`more_rows`).
    pub(super) fn more_menu(&self) -> Option<Vec<Value>> {
        let open = self.menu_more.get()
            && !self.hot_is_flat()
            && self.layers.borrow().last().is_some_and(game_menu);
        open.then(|| self.menu_under.borrow().clone())
            .filter(|l| !l.is_empty())
    }

    /// The layers changed: under another layer the small menu is put away, and is there again when its menu is in front
    /// again (B in "Save backups"); without its menu it is closed.
    pub(super) fn more_gate(&self) {
        if self.hot_is_flat() {
            return;
        }
        if !self.layers.borrow().iter().any(game_menu) {
            self.menu_more.set(false);
            self.menu_under.borrow_mut().clear();
        }
        let shown = text(&self.get("GuideMenu", "menu-id")) == menu::MORE_ROW;
        if shown != self.more_menu().is_some() {
            self.small_menu(None);
        }
    }

    /// B, or `Nav.close-layer`, over a game's menu (1.39): the small menu of "More options" closes first and the game's menu
    /// stays. False = it is not open.
    pub(super) fn more_back(&self) -> bool {
        let open = self.more_menu().is_some();
        if open {
            self.sound("back-layer");
            self.guide_menu_close();
        }
        open
    }

    /// The row "More options" was pressed (1.39): its small menu opens, or closes again.
    pub(super) fn more_press(&self) {
        let open = !self.menu_more.get();
        if open {
            // one small menu at a time: the guide under the game's menu may have one
            self.guide_menu_close();
        }
        self.accept();
        self.menu_more.set(open);
        self.small_menu(None);
    }

    pub(super) fn guide_menu(&self) {
        let main = items(&self.get("Actions", "main"));
        let power = items(&self.get("Actions", "power"));
        let texts: Vec<(String, String, String, bool)> = main
            .iter()
            .chain(power.iter())
            .map(|r| {
                (
                    text(&field(r, "id")),
                    text(&field(r, "group")),
                    text(&field(r, "hint")),
                    field(r, "quit") == b(true),
                )
            })
            .collect();
        fn fact(t: &(String, String, String, bool)) -> Fact<'_> {
            Fact {
                id: &t.0,
                group: &t.1,
                hint: &t.2,
                quit: t.3,
            }
        }
        let mf: Vec<Fact> = texts[..main.len()].iter().map(fact).collect();
        let pf: Vec<Fact> = texts[main.len()..].iter().map(fact).collect();
        // the console's guide has Quick launch and keeps every row
        let mut l = menu::sort(&mf, &pf, false);
        // 1.35: the hot rows (above Settings; the game's volume after the game's own rows)
        let (hot_player, hot_system) = self.hot_counts();
        menu::place_hot(&mut l, &mf, hot_player, hot_system);
        for (prop, list) in [
            ("player", &l.player),
            ("controllers", &l.controllers),
            ("system", &l.system),
        ] {
            let v: Vec<Value> = list
                .iter()
                .map(|sl| self.guide_menu_row(*sl, &main, &power))
                .collect();
            self.guide_menu_put(prop, rows(v));
        }
        let strings = |v: Vec<String>| rows(v.iter().map(|t| s(t)).collect());
        self.guide_menu_put(
            "tabs",
            strings(menu::tabs(&text(&self.get("Profile", "name")))),
        );
        self.guide_menu_put("empty", strings(menu::empty_texts()));
        let share = !text(&self.get("GuideMenu", "share-name")).is_empty();
        self.tab_members(share);
        self.guide_menu_put("quick-head", s(&menu::quick_label()));
        let shelves = menu::shelves(&text(&self.get("Library", "view-title")))
            .iter()
            .map(|(label, icon)| self.made("action", &[("label", s(label)), ("icon", s(icon))]))
            .collect();
        self.guide_menu_put("shelves", rows(shelves));
        self.guide_menu_put("shelf-empty", strings(menu::shelf_empty_texts()));
        // 1.25: the Share tab follows the game that runs and the recorder (share.rs)
        self.share_menu();
    }
}

#[cfg(test)]
mod tests {
    /// E3-5f.1: under Live `GuideMenu.tabs` has one sender. A new profile name reaches it through `guide_menu()` (the
    /// name is watched, and an equal write is dropped), never through the typed Profile push.
    #[test]
    fn the_guide_tabs_have_one_sender_under_live() {
        let me = include_str!("guide_menu.rs");
        let code = &me[..me.find("#[cfg(test)]").unwrap()];
        assert!(
            code.contains("(\"Profile\", \"name\")"),
            "the name is watched"
        );
        assert_eq!(code.matches("\"tabs\"").count(), 1);
        assert!(code.contains("if self.guide_menu.last.borrow().get(prop) == Some(&key)"));
        let services = include_str!("../../../lco-api/src/services.rs");
        let push = &services[services.find("pub fn push_profile(").unwrap()..];
        let push = &push[..push.find("\n}\n").unwrap()];
        assert!(
            !push.contains("GuideMenu"),
            "push_profile leaves the tabs alone"
        );
        let fill = include_str!("../../../lco-api/src/fill.rs");
        assert!(
            fill.contains("h.set(\"GuideMenu\", \"tabs\""),
            "the Hub's own line"
        );
    }
}
